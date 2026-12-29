"""Paired changes on each independent field. No raw-fight pseudoreplication.

Removal tables report what restoring the offers adds (reference minus smaller
pool). Copies and expansions report the larger pool minus the reference.
The original roster is averaged across its four orders if available.
"""

import argparse
import csv
import json
from collections import defaultdict
from pathlib import Path
from statistics import fmean

from shop_pairs import save
from shop_stats import bh, stats

CORE = (
    "fixed",
    "away",
    "strict_two",
    "strict_patterns",
    "leaders",
    "repeatUse",
    "budget",
    "outliers",
)
MORE = (
    "clear",
    "conditional",
    "reach",
    "strict_cycles",
    "strict_families",
    "strict_impact",
    "strict_back",
    "strict_order",
    "strict_topMembers",
    "anyTwo",
    "fixedGiant",
    "fixedEarly",
    "fixedDraws",
    "turns",
    "p99",
    "fused",
    "fork",
    "used",
    "pairShare",
    "drop",
    "noCore",
)


def read(path):
    blocks = defaultdict(dict)
    with path.open() as f:
        for x in csv.DictReader(f):
            i = int(x.get("block") or 0)
            case = x["case"]
            if "n9" in x and "runs" in x:
                arrival = round(100 * int(x["n9"]) / int(x["runs"]), 2)
                if "meanFloors" not in x:
                    x["meanFloors"] = x.get("reach", "")
                    x["reach"] = str(arrival)
                elif float(x["reach"]) != arrival:
                    raise ValueError(f"{case} field {i} has inconsistent ninth-floor reach")
            if case in blocks[i]:
                raise ValueError(f"{case} repeated in field {i}")
            blocks[i][case] = x
    if not blocks or any(
        row.keys() != next(iter(blocks.values())).keys() for row in blocks.values()
    ):
        raise ValueError("use a complete rectangular sweep")
    return blocks


def references(blocks):
    first = next(iter(blocks.values()))
    return ["current"] + sorted(c for c in first if c.startswith("shuffle"))


def samples(blocks, group, column):
    def one(block):
        values = []
        for name in group:
            row = block[name]
            value = row.get(column)
            # If no carrier remains, this source is structurally absent.
            if not value and column.startswith("win_"):
                value = 0
            values.append(float(value))
        return fmean(values)

    return [one(b) for b in blocks.values()]


def raw(result):
    return round(result, 4) if result is not None else None


def comparison(blocks, added, other, column):
    a = samples(blocks, added, column)
    b = samples(blocks, other, column)
    changes = [x - y for x, y in zip(a, b, strict=True)]
    s = stats(changes)
    neg = stats(-x for x in changes)
    two = min(1.0, 2 * min(s["p"], neg["p"]))
    return {
        "value": raw(fmean(a)),
        "versus": raw(fmean(b)),
        "delta": raw(s["mean"]),
        "lo": raw(s["lo"]),
        "hi": raw(s["hi"]),
        "positive": s["positive"],
        "negative": neg["positive"],
        "fields": s["n"],
        "p": two,
    }


def detail(blocks, case, kind):
    default = references(blocks)
    if kind == "removal":
        return default, [case]
    if kind == "order":
        return [case], [n for n in default if n != case]
    if kind == "odds":
        return [case], default
    if kind == "againstCopies":
        return [case], [n for n in next(iter(blocks.values())) if n.startswith("copies")]
    raise ValueError(kind)


def effects(cfg, blocks):
    first = next(iter(blocks.values()))
    columns = list(CORE + MORE) + sorted(k for k in first["current"] if k.startswith("win_"))
    cases = {}
    for row in cfg["libraries"]:
        name = row["case"]
        if name not in first:
            continue
        if row["kind"] != "pool":
            cases[(name, "removal")] = row["members"]
        elif row["label"] == "current" or row["label"].startswith("shuffle"):
            if len(references(blocks)) >= 2:
                cases[(name, "order")] = []
        else:
            cases[(name, "odds")] = row["members"]
            if row["label"] == "expanded":
                cases[(name, "againstCopies")] = row["members"]
    rows = []
    for (case, kind), members in cases.items():
        a, b = detail(blocks, case, kind)
        for col in columns:
            if kind == "againstCopies" and (not b or case in b):
                continue
            if col not in first["current"] and not col.startswith("win_"):
                continue
            try:
                result = comparison(blocks, a, b, col)
            except (TypeError, ValueError):
                if col in CORE:
                    raise
                continue
            rows.append(
                {
                    "case": case,
                    "comparison": kind,
                    "members": " ".join(members),
                    "metric": col,
                    **result,
                }
            )
    tests = {
        (r["case"], r["metric"]): r["p"]
        for r in rows
        if r["comparison"] == "removal" and r["metric"] in CORE
    }
    q = bh(tests)
    each = {}
    for col in CORE:
        each.update(bh({key: p for key, p in tests.items() if key[1] == col}))
    for r in rows:
        key = (r["case"], r["metric"])
        if key in q and r["comparison"] == "removal":
            r["q"] = round(q[key], 7)
            r["qMetric"] = round(each[key], 7)
        r["p"] = round(r["p"], 7)
        yield r


def overview(cfg, rows):
    values = defaultdict(dict)
    for r in rows:
        if r["comparison"] != "removal":
            continue
        prefix = r["metric"]
        values[r["case"]][prefix] = r["delta"]
        if prefix in CORE:
            for field in ("lo", "hi", "q", "qMetric", "positive", "negative"):
                values[r["case"]][prefix + "_" + field] = r[field]
    for entry in cfg["libraries"]:
        if entry["kind"] == "pool" or entry["case"] not in values:
            continue
        yield {**entry, "members": " ".join(entry["members"]), **values[entry["case"]]}


def benchmark(cfg, blocks, *, no_duels=False):
    names = next(iter(blocks.values())).keys()
    distributions = {
        "original": references(blocks),
        "copies": [k for k in names if k.startswith("copies")],
    }
    if "expanded" in names:
        distributions["expanded"] = ["expanded"]
    for name, cases in distributions.items():
        if not cases:
            continue
        for metric in CORE + MORE:
            if no_duels and (metric.startswith("strict_") or metric == "anyTwo"):
                continue
            try:
                xs = samples(blocks, cases, metric)
            except (KeyError, ValueError, TypeError):
                if metric in CORE:
                    raise
                continue
            s = stats(xs)
            yield {
                "group": name,
                "metric": metric,
                "fields": s["n"],
                "cases": len(cases),
                "starts": len(cases) * s["n"] * cfg["runs"],
                "mean": raw(s["mean"]),
                "lo": raw(s["lo"]),
                "hi": raw(s["hi"]),
                "minOrder": raw(min(fmean(samples(blocks, [c], metric)) for c in cases)),
                "maxOrder": raw(max(fmean(samples(blocks, [c], metric)) for c in cases)),
            }


def analyze(index, path, out, *, no_duels=False):
    config = json.loads(index.read_text())
    blocks = read(path)
    rows = list(effects(config, blocks))
    out.mkdir(parents=True, exist_ok=True)
    save(out / "benchmark.csv", list(benchmark(config, blocks, no_duels=no_duels)))
    save(out / "effect-detail.csv", rows)
    summary = list(overview(config, rows))
    if summary:
        save(out / "withdrawals.csv", summary)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("index", type=Path)
    p.add_argument("each", type=Path)
    p.add_argument("out", type=Path)
    args = p.parse_args()
    analyze(args.index, args.each, args.out)
