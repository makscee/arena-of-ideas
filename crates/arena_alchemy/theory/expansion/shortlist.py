"""One record per development library. Preserve field-level variation.

This table supports a human choice and rejects a selected roster that
was never actually run. It does not rank or admit any library.
"""

import argparse
import csv
import sys
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.tune import BASE
from proposals import digest, expand, keep, read
from shop_pairs import save
from shop_test import hashfile

SCREEN = ("selection", "refinements", "carry", "trim")
METRICS = (
    "clear",
    "reach",
    "fixed",
    "turns",
    "budget",
    "draws",
    "opening",
    "outliers",
    "repeatUse",
    "leaders",
    "pairShare",
    "dominance",
    "strict_two",
    "strict_patterns",
    "strict_cycles",
)
ROUTES = (
    "independent",
    "independentIfCleared",
    "growthIfCleared",
    "growthFreeIfCleared",
    "noSourceNoListener9Contribution",
    "listenIfCleared",
    "away",
    "growthLink",
    "siphonLink",
)
PAIRS = [
    ("tuned", "raw"),
    ("dragons", "holy"),
    ("health", "healthHoly"),
    ("health", "noStart"),
    ("health", "bats"),
    ("health", "late"),
    ("health", "quarter"),
    ("health", "half"),
    ("Scavenger", "Scavenger7"),
    ("health", "health7"),
    ("late", "late7"),
    ("bats", "bats7"),
    ("health", "thin"),
    ("health7", "thin7"),
    ("half", "thinHalf"),
]


def load(path):
    d = {}
    with path.open() as f:
        for r in csv.DictReader(f):
            k = r["case"], int(r["block"])
            if k in d:
                raise ValueError(f"{path} repeats {k}")
            d[k] = r
    return d


def scan(out):
    original = {}
    seen = set()
    config = None
    for series in SCREEN:
        source = out / series
        receipt = read(source / "pool/index.json")
        common = {k: v for k, v in receipt.items() if k != "libraries"}
        if config is None:
            config = common
        if config != common or common["blocks"] != 3 or common["quick"] or common["runs"] != 256:
            raise ValueError(f"unmatched protocol in {series}")
        results = load(source / "comparison-0-1-2/fields.csv")
        routes = load(source / "routes/fields.csv")
        expected = {(r["case"], i) for r in receipt["libraries"] for i in range(3)}
        if results.keys() != expected or routes.keys() != expected:
            raise ValueError(f"missing or extra fields in {series}")
        for item in receipt["libraries"]:
            key = item["case"]
            if key != "current" and key in seen:
                raise ValueError("two different conditions have the same name")
            seen.add(key)
            overlay = read(source / "inputs" / (key + ".json")) if key != "current" else None
            wanted = expand(BASE, overlay)[0] if overlay else BASE
            if digest(wanted) != item["hash"]:
                raise ValueError("changed candidate")
            for i in range(3):
                root = source / "pool" / key / str(i)
                s = read(root / "settings.json")
                raw = results[key, i]
                paths = routes[key, i]
                if (
                    read(root / "library.json") != wanted
                    or s["sha"] != hashfile(root / "library.json")
                    or s["seed"] != common["seed"] + i * 10000
                    or s["tower_seed"] != common["tower"] + i * 7919
                    or s["runs"] != int(raw["runs"])
                    or s["runs"] != common["runs"]
                    or s["grow"] != common["grow"]
                    or s["quick"]
                    or s["skill"] != "skilled"
                    or int(raw["n9"]) != int(paths["reached9"])
                    or int(raw["wins"]) != int(paths["cleared"])
                    or abs(float(paths["fixed"]) - float(raw["fixed"])) > 0.011
                ):
                    raise ValueError(f"inconsistent replay for {series} / {key} / {i}")
                if key == "current":
                    check = [
                        hashfile(p)
                        for p in (
                            root / "sample.jsonl",
                            root / "tower.json",
                            source / "compare" / key / str(i) / "fixed.jsonl",
                        )
                    ]
                    if original.setdefault(i, check) != check:
                        raise ValueError("original control did not reproduce")
                    if series != SCREEN[0]:
                        continue
                yield {
                    "case": key,
                    "source": series,
                    "added": len(item["members"]),
                    "proposal": digest(overlay),
                    "block": i,
                    "starts": int(raw["runs"]),
                    **{k: float(raw[k]) for k in METRICS},
                    **{k: float(paths[k]) for k in ROUTES},
                }


def group(data):
    cases = {}
    for row in data:
        case = cases.setdefault(row["case"], {})
        b = row["block"]
        if b in case:
            raise ValueError("repeated block")
        case[b] = row
    if not cases or any(set(g) != {0, 1, 2} for g in cases.values()):
        raise ValueError("need exactly three development fields for every case")
    return cases


def compare(cases, first, second=None):
    rows = cases[first]
    out = {
        "case": first,
        "against": second or "",
        "starts": sum(v["starts"] for v in rows.values()),
        "added": rows[0]["added"],
        "source": rows[0]["source"],
    }
    for k in (*METRICS, *ROUTES):
        values = [a[k] - (cases[second][b][k] if second else 0) for b, a in rows.items()]
        out[k] = round(fmean(values), 4)
        out[k + "Min"] = min(values)
        out[k + "Max"] = max(values)
        out[k + "Above"] = sum(x > 0 for x in values)
    return out


def selected(cases, proposal):
    matches = [
        key
        for key, rows in cases.items()
        if key != "current" and all(d["proposal"] == digest(proposal) for d in rows.values())
    ]
    if len(matches) != 1:
        raise ValueError("the proposal must match exactly one tested overlay in all three fields")
    return matches[0]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--selected", type=Path)
    args = p.parse_args()
    data = list(scan(args.out))
    cases = group(data)
    root = args.out / "shortlist"
    root.mkdir(exist_ok=True, parents=True)
    save(root / "fields.csv", data)
    save(root / "overview.csv", [compare(cases, k) for k in cases])
    pairs = [(k, "current") for k in cases if k != "current"] + PAIRS
    save(root / "changes.csv", [compare(cases, *pair) for pair in pairs])
    print(len(cases) - 1, "proposal conditions and one shared control")
    if args.selected:
        proposal = read(args.selected)
        case = selected(cases, proposal)
        keep(
            root / "choice.json",
            {"case": case, "digest": digest(proposal), "table": hashfile(root / "fields.csv")},
        )
        print("Verified", case, "in all three development fields")


if __name__ == "__main__":
    main()
