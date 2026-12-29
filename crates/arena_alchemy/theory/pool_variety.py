"""Additional check on what the winners actually do.

Unlike the four named abilities in repeatUse, this measure uses all
non-fizzled abilities and also reports the change on shared ability ids
alone. Compare two different clears within one roster and field at a time.
"""

import argparse
import json
from collections import Counter
from itertools import combinations
from pathlib import Path
from statistics import fmean

from observations import read
from shop_pairs import save
from shop_stats import bh, columns, stats


def set_distance(bag, mask):
    """Mean Jaccard distance. Two identical empty sets differ by zero."""
    n = sum(bag.values())
    if n < 2:
        return None
    profiles = Counter()
    for k, v in bag.items():
        profiles[k & mask] += v
    return sum(
        a * b * ((x ^ y).bit_count() / (x | y).bit_count())
        for (x, a), (y, b) in combinations(profiles.items(), 2)
    ) / (n * (n - 1) / 2)


def table(bag, mask):
    n = sum(bag.values())
    if n < 2:
        raise ValueError("too few clears for a composition comparison")
    return {
        "distance": set_distance(bag, mask),
        "empty": sum(v for k, v in bag.items() if not k & mask) / n,
        "size": sum((k & mask).bit_count() * v for k, v in bag.items()) / n,
    }


def population(path, code):
    c = json.loads((path / "library.json").read_text())
    bag = Counter()
    for r in read([path]):
        if not r["cleared"]:
            continue
        effects = {y for b in r["battles"][7:] for a in b["actors"] for y in a["useful"]}
        bag[sum(code(y) for y in effects)] += 1
    mask = sum(code(y) for y in {h["ability"] for h in c["heroes"]})
    return bag, mask


def pairs(cfg):
    cases = cfg["libraries"]
    refs = sorted(
        {x["case"] for x in cases if x["label"].startswith("shuffle") or x["label"] == "current"}
    )
    seen = set()
    # If the same extra offers are drawn twice, count the roster once.
    copies = sorted({x["case"] for x in cases if x["label"].startswith("copies")})
    for item in cases:
        k = item["case"]
        if k in seen:
            continue
        seen.add(k)
        if item["kind"] != "pool":
            yield k, "restore", refs, [k]
        elif k in refs and len(refs) > 1:
            yield k, "order", [k], [x for x in refs if x != k]
        elif k.startswith("copies") or k == "expanded":
            yield k, "change", [k], refs
    if copies:
        yield "copies", "change", copies, refs
        if "expanded" in seen:
            yield "expanded", "againstCopies", ["expanded"], copies


def one(folders, groups):
    codebook = {}

    def code(k):
        return 1 << codebook.setdefault(k, len(codebook))

    samples = {name: population(folder, code) for name, folder in folders.items()}
    full = (1 << len(codebook)) - 1
    cache = {}

    def get(group, mask):
        summaries = []
        for k in group:
            data, _ = samples[k]
            key = k, mask
            if key not in cache:
                cache[key] = table(data, mask)
            summaries.append(cache[key])
        return {k: fmean(s[k] for s in summaries) for k in summaries[0]}

    for case, kind, a, b in groups:
        if any(sum(samples[name][0].values()) < 2 for name in a + b):
            yield {"case": case, "comparison": kind, "common": None}
            continue
        shared = full
        for name in a + b:
            shared &= samples[name][1]
        yield {
            "case": case,
            "comparison": kind,
            "common": shared.bit_count(),
            "after": get(a, full),
            "before": get(b, full),
            "keptAfter": get(a, shared),
            "keptBefore": get(b, shared),
        }


def analyze(root, out, blocks=None):
    cfg = json.loads((root / "index.json").read_text())
    comparisons = list(pairs(cfg))
    names = sorted({k for _, _, a, b in comparisons for k in a + b})
    fields = {}
    for i in blocks or range(cfg["blocks"]):
        fields[i] = list(one({k: root / k / str(i) for k in names}, comparisons))
    rows = []
    tests = {}
    for idx, items in enumerate(zip(*fields.values(), strict=True)):
        row = {k: items[0][k] for k in ("case", "comparison", "common")}
        row["fieldsWithPairs"] = sum(it["common"] is not None for it in items)
        if row["fieldsWithPairs"] < len(items):
            row["common"] = None
            rows.append(row)
            continue
        for key, a, b, metric in [
            ("distance", "after", "before", "distance"),
            ("preserved", "keptAfter", "keptBefore", "distance"),
            ("empty", "keptAfter", "keptBefore", "empty"),
            ("members", "after", "before", "size"),
            ("sharedMembers", "keptAfter", "keptBefore", "size"),
        ]:
            after = [q[a][metric] for q in items]
            before = [q[b][metric] for q in items]
            x = [u - v for u, v in zip(after, before, strict=True)]
            if metric == "size":
                x = [v / 100 for v in x]
            scale = 1 if metric == "size" else 100
            row[key + "After"] = round(scale * fmean(after), 3)
            row[key + "Before"] = round(scale * fmean(before), 3)
            columns(row, key, stats(x), more=key == "preserved")
            if row["comparison"] == "restore" and key in ("preserved", "distance"):
                tests[idx, key] = min(1.0, 2 * min(stats(x)["p"], stats(-v for v in x)["p"]))
        rows.append(row)
    for (idx, k), q in bh(tests).items():
        rows[idx][k + "Q"] = round(q, 7)
    save(out, rows)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("pool", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--blocks", nargs="+", type=int)
    a = p.parse_args()
    analyze(a.pool, a.out, a.blocks)
