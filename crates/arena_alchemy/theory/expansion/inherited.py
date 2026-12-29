"""Which part of Scavenger changes when level 9 becomes level 7?

Use development data and a separate output directory. Reproduce the
ordinary field score before using any modified replay.
"""

import argparse
import csv
import json
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from field import ROOT
from proposals import keep, read
from shop_pairs import save
from shop_test import hashfile, stream

KERNEL = ROOT / "examples/inherited"
PAIRS = {
    "Scavenger": "selection",
    "health": "refinements",
    "bats": "refinements",
    "late": "refinements",
}


def seats(out, fields):
    original = read(out / "selection/inputs/Scavenger.json")
    hero = original["heroes"][0]
    assert hero["level"] == 9 and original["abilities"]["grow"]["worth"] == [1, 3]
    inputs = [{"hero": dict(hero, level=lv), "den": 3} for lv in (7, 8, 9)]
    folder = out / "inherited"
    path = folder / "seats.json"
    keep(path, inputs)
    summary = []
    for b in range(4):
        proc = subprocess.run(
            [
                ROOT / "examples/calibrate",
                out / "calibration/screen.json",
                path,
                fields / str(b),
                str(3019726 + 1000003 * b),
                "24",
            ],
            capture_output=True,
            check=True,
            text=True,
        )
        rows = list(csv.DictReader(proc.stdout.splitlines()))
        assert len(rows) == 9
        for floor in (5, 6, 9):
            sample = [r for r in rows if int(r["floor"]) == floor]
            assert [r["level"] for r in sample] == ["7", "8", "9"]
            assert (
                len(
                    {
                        tuple((k, v) for k, v in r.items() if k not in ("variant", "level"))
                        for r in sample
                    }
                )
                == 1
            )
            summary.extend({"block": b, **r} for r in sample)
    save(folder / "seats.csv", summary)
    print(
        "Matching seat totals on",
        len(summary) // 3,
        "panels",
        sum(int(r["fights"]) for r in summary if r["level"] == "9"),
        "fights per level",
    )


def paired(folder, results, fields, out, case, b):
    p = folder / case / str(b)
    fixed = results / case / str(b) / "fixed.jsonl"
    content = p / "library.json"
    meta = read(p / "settings.json")
    assert hashfile(content) == meta["sha"]
    check = fields / str(b) / "check.json"
    sample = p / "sample.jsonl"
    dest = out / "raw" / case / f"{b}.jsonl"
    tag = dest.with_suffix(".settings")
    seed = 9039999 + b * 137
    keys = [seed, *map(hashfile, [KERNEL, content, check, sample])]
    if not tag.exists() or read(tag) != keys or not dest.exists():
        dest.parent.mkdir(parents=True, exist_ok=True)
        tag.unlink(missing_ok=True)
        tmp = dest.with_suffix(".part")
        subprocess.run([KERNEL, content, check, sample, tmp, str(seed)], check=True)
        tmp.replace(dest)
        keep(tag, keys)
    rows = []
    for i, (r, base, t) in enumerate(zip(stream(sample), stream(fixed), stream(dest), strict=True)):
        assert r["seed"] == t["seed"] == base["seed"] == meta["seed"] + i
        team = r["board"]["team"] if r["board"] else []
        ids = [j for j, u in enumerate(team) if "Scavenger" in u["looks"]]
        assert [x["unit"] for x in t["trials"]] == ids
        for x in t["trials"]:
            assert x["wins"] == base["wins"] and x["tests"] == base["tests"] > 0
            assert x["better"] <= x["wins"] and x["worse"] <= x["tests"] - x["wins"]
        rows.append(t)
    assert len(rows) == meta["runs"]
    return rows


def totals(rows):
    groups = defaultdict(Counter)
    examples = {}
    for t in rows:
        for x in t["trials"]:
            g = x["group"]
            if g == "leaf":
                assert not any(x[k] for k in ("active", "better", "worse", "traceDiff"))
            counter = groups[g]
            counter.update(
                {
                    k: x[k]
                    for k in (
                        "wins",
                        "tests",
                        "active",
                        "traceDiff",
                        "better",
                        "worse",
                        "drawChanges",
                    )
                }
            )
            counter["units"] += 1
            if g in ("leaf", "child"):
                for k in ("rescued", "spoiled"):
                    if x[k]:
                        examples.setdefault(
                            k,
                            {
                                "start": t["seed"],
                                "unit": x["unit"],
                                "chain": x["nodes"],
                                "heroes": x["names"],
                                **x[k],
                            },
                        )
    for g, c in groups.items():
        c["gain"] = 100 * (c["better"] - c["worse"]) / c["tests"]
        c["changed"] = 100 * (c["better"] + c["worse"]) / c["tests"]
        if g not in ("leaf", "child"):
            for k in ("traceDiff", "active", "drawChanges"):
                del c[k]
    return groups, examples


def compare(o, fields, cases, blocks, require_pairs):
    rows = []
    stories = []
    full = []
    out = o / "inherited"
    for case in cases:
        for b in blocks:
            root = o / PAIRS[case]
            raw = paired(root / "pool", root / "compare", fields, out, case, b)
            table, examples = totals(raw)
            rows.extend(
                {"case": case, "block": b, "group": g, **counts}
                for g, counts in sorted(table.items())
            )
            stories.extend(
                {"case": case, "block": b, "change": k, **r} for k, r in examples.items()
            )
            if not (o / "carry/pool" / (case + "7") / str(b) / "settings.json").exists():
                continue
            pair = []
            for study, key in [(root, case), (o / "carry", case + "7")]:
                p = study / "pool" / key / str(b)
                check = study / "compare" / key / str(b) / "fixed.jsonl"
                if not check.exists():
                    break
                config = read(p / "library.json")
                settings = read(p / "settings.json")
                level = next(h for h in config["heroes"] if h["name"] == "Scavenger")
                assert level["level"] == (9 if key == case else 7)
                level["level"] = 9
                scores = []
                for i, (r, f) in enumerate(
                    zip(stream(p / "sample.jsonl"), stream(check), strict=True)
                ):
                    assert r["seed"] == f["seed"] == settings["seed"] + i
                    score = f["wins"] / f["tests"] if f["tests"] else 0
                    scores.append(
                        {"clear": int(r["cleared"]), "fixed": score, "reach": int(bool(r["board"]))}
                    )
                assert len(scores) == settings["runs"]
                pair.append((config, {k: v for k, v in settings.items() if k != "sha"}, scores))
            if len(pair) == 2:
                high, low = pair
                assert high[:2] == low[:2]
                for metric in high[2][0]:
                    a, z = [100 * fmean(t[metric] for t in row[2]) for row in pair]
                    full.append(
                        {
                            "case": case,
                            "block": b,
                            "metric": metric,
                            "high": a,
                            "low": z,
                            "delta": a - z,
                        }
                    )
    if require_pairs and len(full) != 3 * len(cases) * len(blocks):
        raise ValueError("the comparison requires all control climbs and scores")
    save(out / "fields.csv", rows)
    (out / "examples.json").write_text(json.dumps(stories, indent=2) + "\n")
    save(out / "climbs.csv", full)
    print(len(rows), "groups", len(stories), "witnesses", len(full) // 3, "whole-pool pairs")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("fields", type=Path)
    p.add_argument("--cases", nargs="+", choices=list(PAIRS), default=list(PAIRS))
    p.add_argument("--blocks", nargs="+", type=int, default=[0, 1, 2])
    p.add_argument(
        "--partial",
        action="store_true",
        help="allow an exploratory replay before the level-7 climbs finish",
    )
    args = p.parse_args()
    seats(args.out, args.fields)
    compare(args.out, args.fields, args.cases, args.blocks, not args.partial)
