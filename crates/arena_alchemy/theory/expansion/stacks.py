"""Paired upgrades on the same captured team. See STACKS.md."""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from field import ROOT
from proposals import read
from shop_pairs import save
from shop_stats import columns, stats
from shop_test import DEFAULT, hashfile, stream

PROGRAM = ROOT / "examples/stack_targets"
PANELS = ("practice", "test", "check")
SEEDS = {"ordinary": 75000000, "neutral": 85000100}
SCOPES = (
    "all",
    "sameTrigger",
    "oneBelow",
    "twoBelow",
    "leaf",
    "strength",
    "shield",
    "expose",
    "plague",
    "treant",
)


def run(folder, config, captures, dest, b, seen):
    src = folder / captures / f"{b}.jsonl"
    panel = folder / "fields" / str(b)
    trace = dest / "raw" / captures / f"{b}.jsonl"
    tag = trace.with_suffix(".settings")
    seed = SEEDS[captures] + 100000 * b
    inputs = [PROGRAM, config, src, *[panel / (p + ".json") for p in PANELS]]
    keys = [hashfile(p) for p in inputs]
    if len(set(keys[-3:])) != 3 or seen.intersection(keys[-3:]):
        raise ValueError("the panels must be independent")
    seen.update(keys[-3:])
    if read(src.with_suffix(".settings")) != {
        "seed": seed,
        "n": 480,
        "neutral": captures == "neutral",
        "practice": keys[3],
        "config": keys[1],
        "quick": False,
    }:
        raise ValueError("wrong captures or panel")
    if not tag.exists() or not trace.exists() or read(tag) != keys:
        trace.parent.mkdir(parents=True, exist_ok=True)
        tmp = trace.with_suffix(".part")
        tag.unlink(missing_ok=True)
        subprocess.run([PROGRAM, config, src, panel, tmp], check=True)
        os.replace(tmp, trace)
        tag.write_text(json.dumps(keys))
    rows = list(stream(trace))
    if [r["seed"] for r in rows] != list(range(seed, seed + 480)):
        raise ValueError("missing or repeated starts")
    return rows


def wins(panel):
    before, more, fewer = (sum(x) for x in panel["won"])
    up, down = panel["changed"]
    n = panel["n"] * 2
    if more - fewer != up - down or max(before, more, fewer, up + down) > n:
        raise ValueError("wrong paired fight counts")
    return ((more - fewer) / n, (more - before) / n, (fewer - before) / n, (up + down) / n)


def grade(pick):
    a, b = pick["high"], pick["low"]
    if a["size"] != b["size"] or a["into"] == b["into"] or a["below"] <= b["below"]:
        raise ValueError("wrong target pair")
    trial, test, check = map(wins, pick["panels"])
    delta, high, low, changed = check

    def select(d):
        return delta / 2 * ((d > 0) - (d < 0))

    return {
        "moreMinusLess": delta,
        "moreMinusBase": high,
        "lessMinusBase": low,
        "vsRandom": delta / 2,
        "front": select(b["into"] - a["into"]),
        "level": select(a["level"] - b["level"]),
        "hp": select(a["hp"] - b["hp"]),
        "practice": select(trial[0]),
        "test": test[0],
        "changed": changed,
        "highAgain": int(min(test[0], delta) >= 0.05),
        "lowAgain": int(max(test[0], delta) <= -0.05),
    }


def scopes(pick):
    a, b = pick["high"], pick["low"]
    yield "all"
    if a["trigger"] == b["trigger"]:
        yield "sameTrigger"
    yield "oneBelow" if a["below"] == 1 else "twoBelow"
    if b["below"] == 0:
        yield "leaf"
    if pick["ability"] in SCOPES[5:]:
        yield pick["ability"]


def field(rows, b, captures, examples):
    sample = {scope: [] for scope in SCOPES}
    for r in rows:
        if not r["pairs"]:
            continue
        pick = r["picked"]
        g = grade(pick)
        for k in scopes(pick):
            sample[k].append(g)
        for direction in ("highAgain", "lowAgain"):
            if g[direction] and b >= 4:
                examples.setdefault(
                    captures + "-" + direction, {"block": b, "seed": r["seed"], **pick}
                )
    for k, data in sample.items():
        if not data:
            continue
        row = {
            "shopper": captures,
            "block": b,
            "scope": k,
            "starts": len(rows),
            "pairs": len(data),
            "available": len(data) / len(rows),
        }
        for key in data[0]:
            row[key] = fmean(v[key] for v in data)
        row["overAllStarts"] = row["vsRandom"] * row["available"]
        row["practiceOverAllStarts"] = row["practice"] * row["available"]
        yield row


def summary(data):
    for captures in SEEDS:
        for period, blocks in (("dev", range(4)), ("fresh", range(4, 10))):
            for scope in SCOPES:
                subset = [
                    r
                    for r in data
                    if r["shopper"] == captures and r["scope"] == scope and r["block"] in blocks
                ]
                if not subset:
                    continue
                count = sum(r["pairs"] for r in subset)
                row = {
                    "shopper": captures,
                    "scope": scope,
                    "period": period,
                    "fields": len(subset),
                    "starts": 480 * len(blocks),
                    "pairs": count,
                }
                if len(subset) == len(blocks) and count >= 50:
                    for k in subset[0]:
                        if k not in ("shopper", "block", "scope", "starts", "pairs"):
                            columns(row, k, stats(r[k] for r in subset))
                yield row


def main():
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("folder", type=Path)
    a.add_argument("output", type=Path)
    a.add_argument("--content", type=Path, default=DEFAULT)
    a.add_argument("--dev", action="store_true")
    args = a.parse_args()
    data = []
    examples = {}
    for captures in SEEDS:
        seen = set()
        for b in range(4 if args.dev else 10):
            rows = run(args.folder, args.content, captures, args.output, b, seen)
            data.extend(field(rows, b, captures, examples))
            print(captures, b, sum(bool(r["pairs"]) for r in rows), "eligible climbs", flush=True)
    save(args.output / "fields.csv", data)
    save(args.output / "effects.csv", list(summary(data)))
    (args.output / "examples.json").write_text(json.dumps(examples, indent=2) + "\n")


if __name__ == "__main__":
    main()
