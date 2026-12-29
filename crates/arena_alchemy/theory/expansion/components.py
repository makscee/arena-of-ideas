"""Audit what happens inside an activation, with identical opponents and seats.

The ordinary field score and the independent full event replay must agree
for each surviving board. Saved opponents used here were never seen in shops.
"""

import argparse
import csv
import json
import os
import subprocess
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from field import ROOT
from shop_stats import stats
from shop_test import hashfile, stream

KERNEL = ROOT / "examples/components"
ARMS = {
    "RobAsHit": "theft instead of hitting",
    "OnlyTheftWakes": "Distractor hears fallback hits",
    "SiphonAsHit": "healing from Siphon",
    "NoRetaliation": "Thorns retaliation",
    "IgnoreSummonedDeaths": "hearing deaths of summoned units",
    "GrowthPower": "HP half of growth",
    "GrowthHp": "power half of growth",
}


def measure(pool, compare, fields, out, case, block, compute):
    path = pool / case / str(block)
    library, sample = path / "library.json", path / "sample.jsonl"
    fixed = compare / case / str(block) / "fixed.jsonl"
    check = fields / str(block) / "check.json"
    runs = out / "raw" / case / f"{block}.jsonl"
    tag = runs.with_suffix(".settings")
    info = json.loads((path / "settings.json").read_text())
    assert info["sha"] == hashfile(library)
    inputs = [KERNEL, library, sample, check]
    seed = 9039999 + block * 137
    fingerprint = [seed, *(hashfile(f) for f in inputs)]
    if compute and (
        not tag.is_file() or not runs.is_file() or json.loads(tag.read_text()) != fingerprint
    ):
        tag.parent.mkdir(exist_ok=True, parents=True)
        tmp = runs.with_suffix(".part")
        tag.unlink(missing_ok=True)
        subprocess.run([KERNEL, library, check, sample, tmp, str(seed)], check=True)
        os.replace(tmp, runs)
        tag.write_text(json.dumps(fingerprint))
    if not tag.exists() or json.loads(tag.read_text()) != fingerprint:
        raise ValueError(f"no valid cache for {case} {block}")
    per = 2 * len(json.loads(check.read_text())["floors"][8])
    rows = []
    for row, base in zip(stream(runs), stream(fixed), strict=True):
        assert base["seed"] == info["seed"] + len(rows) == row["seed"]
        assert row["tests"] == base["tests"] and row["tests"] in (0, per)
        assert base["wins"] == row.get("wins", 0), (case, row["seed"], "score mismatch")
        if row["tests"]:
            e = Counter(row["events"])
            assert e["uses"] == e["steals"] + e["fallback"]
            assert e["uses"] == sum(
                e[k + "_uses"] for k in ("start", "death", "startMoved", "deathMoved")
            )
            assert e["linked"] <= e["steals"]
            assert e["tokenDeath"] <= e["deaths"]
            assert e["theftFights"] <= e["robFights"] <= per
            for k, (a, b, d, g, draw, muted_draw) in row["arms"].items():
                assert k in ARMS
                assert a + d <= row["wins"] and b + g <= per - row["wins"]
                assert all(0 <= n <= per for n in (draw, muted_draw))
        rows.append(row)
    assert len(rows) == info["runs"]
    return rows, per


def pct(a, b):
    return 100 * a / b if b else None


def summary(rows, per):
    reached = [r for r in rows if r["tests"]]
    e = Counter()
    for r in reached:
        e.update(r["events"])
    out = dict(starts=len(rows), reached=len(reached), **e)
    for donor in ["start", "startMoved", "death", "deathMoved", ""]:
        pre = donor + "_" if donor else ""
        out[pre + "theftRate"] = pct(e[pre + "steals"], e[pre + "uses"])
        out[pre + "linkRate"] = pct(e[pre + "linked"], e[pre + "uses"])
    out["hearsFallback"] = pct(e["heardFallback"], e["heardTheft"] + e["heardFallback"])
    out["fromTokens"] = pct(e["tokenDeath"], e["deaths"])
    out["fromOwn"] = pct(e["ownDeath"], e["deaths"])
    out["healOver"] = pct(e["overheals"], e["siphons"])
    for arm in ARMS:
        members = [r for r in reached if arm in r["arms"]]
        for group, part in (
            ("all", members),
            ("summoning", [r for r in members if r["supply"]]),
            ("other", [r for r in members if not r["supply"]]),
            ("noListen", [r for r in members if not r["supply"] and not r["summon"]]),
        ):
            n = per * len(part)
            a, b, d, g, draw, muted_draw = [sum(r["arms"][arm][k] for r in part) for k in range(6)]
            record = {
                "boards": len(part),
                "fights": n,
                "helped": a + d,
                "hurt": b + g,
                "gain": pct(a + d - b - g, n),
                "both": pct(a + d + b + g, n),
                "gainA": pct(a - b, n / 2),
                "gainB": pct(d - g, n / 2),
                "allStarts": pct(a + d - b - g, per * len(rows)),
                "draws": pct(draw - muted_draw, n),
            }
            if group == "all":
                if arm == "RobAsHit":
                    out["theftAccess"] = pct(e["theftFights"], n)
                    out["anyAccess"] = pct(e["robFights"], n)
                if arm == "NoRetaliation":
                    out["returnAccess"] = pct(e["returnFights"], n)
            yield {"arm": arm, "scope": group, **record}
    yield {"arm": "usage", "scope": "all", **out}


def save(path, rows):
    with path.open("w") as f:
        w = csv.DictWriter(f, fieldnames=list(dict.fromkeys(k for r in rows for k in r)))
        w.writeheader()
        w.writerows(rows)


def summarize(args):
    groups = []
    for case in args.cases:
        for i in args.blocks:
            trials, per = measure(
                args.pool, args.compare, args.fields, args.out, case, i, args.compute
            )
            groups.extend({"case": case, "block": i, **row} for row in summary(trials, per))
            print(case, i, "matched", len(trials), "runs", flush=True)
    save(args.out / "fields.csv", groups)
    effects = []
    for keys in dict.fromkeys((r["case"], r["arm"], r["scope"]) for r in groups):
        subset = [r for r in groups if (r["case"], r["arm"], r["scope"]) == keys]
        for k in dict.fromkeys(k for r in subset for k in r):
            if k in ("case", "arm", "scope", "block"):
                continue
            values = [r[k] for r in subset if r.get(k) is not None]
            if values:
                effects.append(
                    {
                        "case": keys[0],
                        "arm": keys[1],
                        "scope": keys[2],
                        "metric": k,
                        **stats(values),
                    }
                )
    save(args.out / "effects.csv", effects)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for a in ("pool", "compare", "fields", "out"):
        p.add_argument(a, type=Path)
    p.add_argument("--cases", nargs="+", required=True)
    p.add_argument("--blocks", nargs="+", type=int, default=list(range(10)))
    p.add_argument("--compute", action="store_true")
    args = p.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    summarize(args)
