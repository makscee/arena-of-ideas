"""One ordinary offer is always visible alongside the two test pieces.

Compare a policy that knows the ordinary hero with one that can ALSO use
a single yes/no question about allies. Neither gets to see the next enemy.
Train the fallback on hypothetical wins from the development shops only.
"""

import argparse
import json
from collections import defaultdict
from pathlib import Path
from statistics import mean

from menu import flags, learn, view
from observations import rate, write
from pieces import interval


def point(row):
    return [s["won"] / s["fights"] for s in row["arms"]]


def practice(rows, c, extended):
    tag, y, n, fixed, fit = learn(view(rows, c, extended), (1, 2))
    by = defaultdict(list)
    gains = []
    for r in rows:
        scores = point(r)
        v = scores[0] - scores[fixed]
        by[r["other"]].append(v)
        gains.append(v)
    # Smooth a small sample per ordinary hero toward the average. Both policies
    # use the same exception list, so any improvement comes from visible allies.
    choose = {k for k, values in by.items() if sum(values) + 5 * mean(gains) > 0}
    return tag, y, n, fixed, fit, choose


def evaluate(rows, c, extended, rule):
    tag, y, n, fixed, fit, exceptions = rule
    calcs = []
    for r in rows:
        has = tag in flags(r, c, extended)
        ordinary = r["other"] in exceptions
        a = y if has else n
        calcs.append((point(r), has, a, 0 if ordinary else fixed, 0 if ordinary else a))

    def pp(v):
        return round(mean(v) * 100, 2) if v else None

    samples = [x[a] - x[fixed] for x, _, a, _, _ in calcs]
    all_gains = [x[j] - x[i] for x, _, _, i, j in calcs]
    lo, hi = [], []
    for condition in (True, False):
        subset = [x[y] - x[n] for x, has, _, _, _ in calcs if has == condition]
        lo.append(len(subset))
        hi.append(pp(subset))
    avg, bottom, top = interval(samples)
    target, lower, upper = interval(all_gains)
    g = [x[a] for x, _, a, _, _ in calcs]
    best = max(mean(s[k] for s, *_ in calcs) for k in (1, 2))
    p = [x[j] for x, _, _, _, j in calcs]
    b = max(mean(x[k if i else 0] for x, _, _, i, _ in calcs) for k in (1, 2))
    out = {
        "n": len(rows),
        "if": tag,
        "yes": y,
        "no": n,
        "fixed": fixed,
        "dev": fit,
        "ordinaryInstead": " ".join(sorted(exceptions)),
        "present": lo[0],
        "absent": lo[1],
        "when": hi[0],
        "without": hi[1],
        "offered": pp([x[0] for x, *_ in calcs]),
        "first": pp([x[1] for x, *_ in calcs]),
        "second": pp([x[2] for x, *_ in calcs]),
        "guests": pp(g),
        "guestGain": avg,
        "lo": bottom,
        "hi": top,
        "vsBest": round(100 * (mean(g) - best), 2),
        "ordinaryUse": rate(i == 0 for _, _, _, i, _ in calcs),
        "visibleOffer": pp([x[i] for x, _, _, i, _ in calcs]),
        "visibleBoth": pp(p),
        "gain": target,
        "low": lower,
        "high": upper,
        "vsBestWithOffer": round(100 * (mean(p) - b), 2),
    }
    for j in (1, 2):
        out["fires" + str(j)] = pp([r["arms"][j]["heard"] / r["arms"][j]["fights"] for r in rows])
    if rows[0]["arms"][0]["later"]:
        for label in ("beat_five", "clear"):
            delta = []
            fresh = []
            for row, (_, _, a, i, j) in zip(rows, calcs, strict=True):
                scores = [int(arm["later"][label]) for arm in row["arms"]]
                delta.append(scores[j] - scores[i])
                fresh.append(scores[a] - scores[fixed])
            out[label + "Pair"] = pp(fresh)
            out[label + "Gain"], out[label + "Low"], out[label + "High"] = interval(delta)
    return out


def data(path):
    return [
        [json.loads(s) for s in p.read_text().splitlines()]
        for p in sorted(path.glob("*.jsonl"))
        if p.with_suffix(".json").exists()
    ]


def read_cases(train, valid, only, extended, each=False):
    for case in sorted(train.iterdir()):
        if not case.is_dir() or only and case.name not in only:
            continue
        c = json.loads((case / "library.json").read_text())
        dev = data(case)
        if len(dev) != 2:
            continue
        training = [r for part in dev for r in part]
        if valid:
            src = valid / case.name
            if not src.is_dir():
                continue
            t = json.loads((src / "library.json").read_text())
            test = data(src)
            if not test:
                continue
            assert not (
                {x["seed"] for x in training} & {x["seed"] for block in test for x in block}
            )
            rule = practice(training, c, extended)
            for i, rs in enumerate(test if each else [[r for group in test for r in group]]):
                yield {
                    "case": case.name,
                    "block": i if each else "all",
                    **evaluate(rs, t, extended, rule),
                }
        else:
            for i in [0, 1]:
                rule = practice(dev[1 - i], c, extended)
                yield {"case": case.name, "block": i, **evaluate(dev[i], c, extended, rule)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("train", type=Path)
    p.add_argument("--valid", type=Path)
    p.add_argument("--only", nargs="+")
    p.add_argument("--tempo", action="store_true")
    p.add_argument("--each", action="store_true")
    a = p.parse_args()
    write(read_cases(a.train, a.valid, a.only, a.tempo, a.each))
