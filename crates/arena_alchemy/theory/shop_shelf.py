"""Paired counterfactuals for every House on the original tower.

The default population and the shopper without strategy/link preferences
each see the full roster, pass all offers of one colour, replace only those
slots (unrestricted or same tier), and keep their bodies with no signature.
"""

import argparse
import json
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import fmean

from shop_pairs import save
from shop_stats import bh, columns, stats
from shop_test import CHOICE, DEFAULT, cached, hashfile, stream, tower

CONTRASTS = {
    "use": ("all", "pass"),
    "identity": ("all", "shell"),
    "body": ("shell", "pass"),
    "moreOffers": ("refill", "pass"),
    "sameTierOffers": ("tier", "pass"),
    "net": ("all", "refill"),
    "netTier": ("all", "tier"),
}


def one(a, i):
    d = a.out / "shelf"
    d.mkdir(exist_ok=True, parents=True)
    file = d / f"{i}.jsonl"
    fields = [tower(a, i, k) for k in ("practice", "test", "check")]
    assert len(set(map(hashfile, fields))) == 3
    seed = a.seed + i * 100000
    params = {
        "version": 1,
        "seed": seed,
        "runs": a.runs,
        "colours": a.colours,
        "fields": list(map(hashfile, fields)),
        "config": hashfile(a.content),
    }
    if a.compute:
        cached(
            file,
            params,
            [
                CHOICE,
                "shelf",
                a.content,
                *fields,
                file,
                seed,
                a.runs,
                a.threads,
                json.dumps(a.colours),
            ],
        )
    assert params == json.loads(file.with_suffix(".settings").read_text())
    return collect(file, a.colours, seed, a.runs)


def summarize(rows, house):
    n = len(rows)
    faced = [x for x in rows if x["plays"]]
    if not faced:
        raise ValueError("no ninth-floor teams to compare")
    fights = {x["plays"] for x in faced}
    assert len(fights) == 1
    wins = sum(r["fixed"] for r in rows)
    won = sum(r["clear"] for r in rows)
    v = {
        "fixed": wins / (n * max(fights)),
        "reach": len(faced) / n,
        "conditional": wins / (len(faced) * max(fights)),
        "clear": won / n,
        "buy": fmean(r["purchases"].get(house, 0) > 0 for r in rows),
        "slots": fmean(r["offers"].get(house, 0) > 0 for r in rows),
        "join": fmean(r["joined"] for r in rows),
        "winNoJoin": fmean(r["clear"] and not r["joined"] for r in rows),
        "winJoin": fmean(r["clear"] and r["joined"] for r in rows),
        "budget": sum(x["used_budget"] for x in rows) / sum(x["late_fights"] for x in rows),
    }
    for i, tag in enumerate(["summon", "shield", "front"]):
        for j, part in enumerate(["Low", "High"]):
            count = next(iter(faced))["habits"][i][j][0]
            assert all(x["habits"][i][j][0] == count for x in faced)
            if count:
                v[tag + part] = sum(x["habits"][i][j][1] for x in rows) / (n * count)
    for k in ["plague", "bomb", "bone", "treant", "shield", "strength", "vitality", "reanimate"]:
        v["use_" + k] = fmean(k in x["late"] for x in rows)
    return v


def collect(file, colours, seed, runs):
    cases = defaultdict(list)
    for x in stream(file):
        cases[(x["neutral"], x["group"], x["mode"])].append(x)
    data = {}
    for neutral in (False, True):
        for h in colours:
            for m in ["all", "pass", "tier", "refill", "shell"]:
                parts = cases[(neutral, None if m == "all" else h, m)]
                assert [z["seed"] for z in parts] == list(range(seed, seed + runs))
                v = summarize(parts, h)
                if m in ("pass", "tier", "refill"):
                    assert v["buy"] == v["slots"] == 0
                data[h, neutral, m] = v
    return data


def aggregate(blocks, colours, runs):
    summary = []
    changes = []
    for h in colours:
        for bot in ("ordinary", "neutral"):
            for mode in ("all", "pass", "tier", "refill", "shell"):
                samples = [b[h, bot == "neutral", mode] for b in blocks]
                row = {"colour": h, "policy": bot, "mode": mode, "climbs": len(blocks) * runs}
                for key in sorted(set.intersection(*(set(s) for s in samples))):
                    columns(row, key, stats(s[key] for s in samples))
                summary.append(row)
        for k, (u, v) in CONTRASTS.items():
            for kind in ("ordinary", "neutral", "interaction"):
                row = {
                    "colour": h,
                    "policy": kind,
                    "comparison": k,
                    "a": u,
                    "b": v,
                    "fields": len(blocks),
                }
                by = defaultdict(list)
                for case in blocks:
                    regular, neutral = [(case[h, p, u], case[h, p, v]) for p in (False, True)]
                    for key in sorted(set.intersection(*(set(s) for s in (*regular, *neutral)))):
                        a = regular[0][key] - regular[1][key]
                        b = neutral[0][key] - neutral[1][key]
                        by[key].append({"ordinary": a, "neutral": b, "interaction": a - b}[kind])
                for name, xs in by.items():
                    s = stats(xs)
                    columns(row, name, s, more=name == "fixed")
                    if name == "fixed":
                        row["p"] = min(1.0, 2 * min(s["p"], stats(-x for x in xs)["p"]))
                changes.append(row)
    q = bh({i: r["p"] for i, r in enumerate(changes)})
    for i, r in enumerate(changes):
        r["p"] = round(r["p"], 8)
        r["q"] = round(q[i], 8)
    return summary, changes


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--content", type=Path, default=DEFAULT)
    p.add_argument("--runs", type=int, default=128)
    p.add_argument("--seed", type=int, default=91_700_100)
    p.add_argument("--colours", nargs="+")
    p.add_argument("--blocks", type=int, nargs="+", default=list(range(10)))
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--results", type=Path)
    args = p.parse_args()
    c = json.loads(args.content.read_text())
    if not args.colours:
        args.colours = sorted({c["abilities"][h["ability"]]["colour"] for h in c["heroes"]})
    with ThreadPoolExecutor(args.jobs) as ex:
        data = list(ex.map(lambda i: one(args, i), args.blocks))
    if args.results:
        args.results.mkdir(parents=True, exist_ok=True)
        a, b = aggregate(data, args.colours, args.runs)
        save(args.results / "shelf.csv", a)
        save(args.results / "shelf-effects.csv", b)


if __name__ == "__main__":
    main()
