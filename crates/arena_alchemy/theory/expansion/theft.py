"""Paired comparisons of a theft and a hit. See THEFT.md."""

import argparse
import json
import os
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from field import ROOT
from proposals import read
from shop_pairs import save
from shop_stats import columns, stats
from shop_test import hashfile, stream

EXE = ROOT / "examples/theft"
TAGS = ["shield", "power", "hp"]
DEV = [
    ("selection", "Saboteur"),
    ("selection", "Rogue_Bat"),
    ("refinements", "health"),
    ("refinements", "late"),
    ("carry", "health7"),
    ("carry", "half"),
]


def measure(folder, case, panels, label, out, b):
    lib = folder / "pool" / case / str(b)
    sample, conf = lib / "sample.jsonl", lib / "library.json"
    files = [panels / str(b) / (role + ".json") for role in ("practice", "check")]
    info = read(lib / "settings.json")
    assert hashfile(conf) == info["sha"] and hashfile(files[0]) != hashfile(files[1])
    path = out / "raw" / case / label / f"{b}.jsonl"
    tag = path.with_suffix(".settings")
    seed = 9039999 + b * 137
    ids = [seed, *map(hashfile, [EXE, conf, *files, sample])]
    if not path.exists() or not tag.exists() or read(tag) != ids:
        path.parent.mkdir(exist_ok=True, parents=True)
        tmp = path.with_suffix(".part")
        tag.unlink(missing_ok=True)
        subprocess.run([EXE, conf, *files, sample, tmp, str(seed)], check=True)
        os.replace(tmp, path)
        tag.write_text(json.dumps(ids))
    trials = stream(path)
    opponents = next(trials)
    audit = folder / "diagnosis/raw" / case / f"{b}.jsonl"
    games = []
    for i, (r, a) in enumerate(zip(trials, stream(audit), strict=True)):
        assert r["seed"] == info["seed"] + i == a["seed"]
        has = "RobAsHit" in a.get("arms", {})
        assert has == ("games" in r)
        if not has:
            continue
        assert len(r["games"]) == len(opponents) * 2
        if label == "original":
            reference = a["arms"]["RobAsHit"]
            effects = [0] * 6
            wins = 0
            moved = 0
            for j, (s, w, v, t) in enumerate(r["games"]):
                assert s % 2 == j % 2
                d = int(w == "A") - int(v == "A")
                wins += int(w == "A")
                moved += int(t is not None)
                if d:
                    effects[2 * (s % 2) + (d < 0)] += 1
                effects[4] += int(w == "draw")
                effects[5] += int(v == "draw")
            assert effects == reference and wins == a["wins"]
            assert moved == a["events"].get("theftFights", 0)
        games.append(r)
    if i + 1 != info["runs"]:
        raise ValueError("wrong number of original starts")
    return opponents, games, info["runs"]


def matched(profiles, values, tag):
    """Match frequent and infrequent makers within strength thirds."""
    groups = defaultdict(lambda: [[], []])
    for foe, v in zip(profiles, values, strict=True):
        n = foe["tests"]
        made = 2 * foe["tags"][TAGS.index(tag)] >= n
        band = min(2, 3 * foe["won"] // n)
        groups[band][int(made)].append(v)
    weighted = []
    for rare, common in groups.values():
        overlap = min(len(rare), len(common))
        if overlap:
            weighted.extend([fmean(common) - fmean(rare)] * overlap)
    return (len(weighted), fmean(weighted) if weighted else None)


def first(tags):
    if tags is None:
        return ["no theft"]
    what, amount, total = tags[:3]
    assert what in TAGS and 0 < amount <= total
    part = "small" if 2 * amount < total else "large"
    return ["theft", what, part, what + " " + part]


def field(case, label, b, n, profiles, boards, examples):
    counts = defaultdict(Counter)
    paired = [[] for _ in profiles]
    for x in boards:
        for i, (seed, live, hit, tags) in enumerate(x["games"]):
            gain = int(live == "A") - int(hit == "A")
            if tags is None:
                assert live == hit
            foe = i // 2
            paired[foe].append(gain)
            scopes = ["all", *first(tags), "linked" if x["linked"] else "no link"]
            if x["death"]:
                scopes.append("ally death")
            if x["start"]:
                scopes.append("battle start")
            if not (x["start"] or x["death"]):
                scopes.append("moved")
            for k, tag in enumerate(TAGS):
                strong = profiles[foe]["tags"][k] * 2 >= profiles[foe]["tests"]
                scopes.append(("frequent " if strong else "rare ") + tag)
            for key in scopes:
                counts[key].update(
                    games=1,
                    steals=int(tags is not None),
                    rescued=int(gain > 0),
                    lost=int(gain < 0),
                    live=int(live == "A"),
                )
            if gain:
                k = (case, label, tags[0], "up" if gain > 0 else "down")
                examples.setdefault(
                    k,
                    {
                        "case": case,
                        "panel": label,
                        "block": b,
                        "run": x["seed"],
                        "foe": foe,
                        "fightSeed": seed,
                        "live": live,
                        "hit": hit,
                        "first": tags,
                    },
                )
    if not boards:
        return
    base = {"case": case, "panel": label, "block": b, "starts": n, "holders": len(boards)}
    for scope, v in counts.items():
        total = v["games"]
        diff = v["rescued"] - v["lost"]
        yield {
            **base,
            "scope": scope,
            **v,
            "stealRate": v["steals"] / total,
            "gain": diff / total,
            "changed": (v["rescued"] + v["lost"]) / total,
            "allStarts": diff / (n * 2 * len(profiles)),
        }
    for tag in TAGS:
        matched_n, delta = matched(profiles, [fmean(x) for x in paired], tag)
        yield {**base, "scope": "contrast " + tag, "matched": matched_n, "gain": delta}


def combined(data):
    groups = defaultdict(list)
    for row in data:
        groups[row["case"], row["panel"], row["scope"]].append(row)
    for (case, panel, scope), rows in groups.items():
        result = {"case": case, "panel": panel, "scope": scope}
        for key in ("starts", "holders", "games", "rescued", "lost", "steals", "matched"):
            if key in rows[0]:
                result[key] = sum(r[key] for r in rows)
        for key in ("gain", "allStarts", "changed", "stealRate"):
            if key not in rows[0]:
                continue
            values = [r[key] for r in rows if r[key] is not None]
            if key == "gain":
                result["fields"] = len(values)
            if values:
                columns(result, key, stats(values))
        yield result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("fields", type=Path)
    p.add_argument("--intake", action="store_true")
    p.add_argument("--blocks", nargs="+", type=int)
    args = p.parse_args()
    o = args.out
    sources = [(o / d, k, args.fields, "original") for d, k in DEV]
    if args.intake:
        base = o / "intake"
        sources = [
            (base, "expanded", panels, name)
            for name, panels in (
                ("original", base / "base/fields"),
                ("expanded", base / "proposal/fields"),
            )
        ]
    dest = o / ("intake" if args.intake else "") / "theft"
    dest.mkdir(exist_ok=True, parents=True)
    data = []
    examples = {}
    for folder, case, panels, label in sources:
        for b in args.blocks or range(10 if args.intake else 3):
            profiles, games, n = measure(folder, case, panels, label, dest, b)
            data.extend(field(case, label, b, n, profiles, games, examples))
            print(case, label, b, len(games), "Rob teams", flush=True)
    if data:
        save(dest / "fields.csv", data)
        save(dest / "effects.csv", list(combined(data)))
    (dest / "examples.json").write_text(json.dumps(list(examples.values()), indent=2) + "\n")


if __name__ == "__main__":
    main()
