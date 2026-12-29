"""One record per observed shop, regardless of rematches and continuations.
No selection on survival, subsequent purchases, or either branch's results.
"""

import argparse
import csv
import json
import sys
from collections import defaultdict
from pathlib import Path
from statistics import mean, stdev

from shop_test import hashfile, stream


def interval(samples):
    xs = list(samples)
    if not xs:
        return None, None, None
    m = 100 * mean(xs)
    err = 196 * stdev(xs) / len(xs) ** 0.5 if len(xs) > 1 else float("inf")
    return tuple(round(y, 2) for y in (m, m - err, m + err))


def grade(arm):
    turns = arm["turns"]
    scores = [x["score"] for x in turns if "score" in x]
    n = scores[0]["n"]
    assert len(scores) == min(len(turns), 3) and all(t["n"] > 0 for t in scores)
    first = turns[0]

    def by(key):
        # A future missed through elimination is worth zero in both arms.
        # Floor one has only ten opponents. Always weight floors equally.
        return sum(t[key] / t["n"] for t in scores) / 3

    return {
        "first": scores[0]["wins"] / n,
        "later": sum(t["wins"] / t["n"] for t in scores[1:]) / 2,
        "three": by("wins"),
        "clear": int(arm["clear"]),
        "field": first["field"],
        "stacked": any(t["stacked"] for t in turns),
        "earlyStack": first["stacked"],
        "early": first["work"],
        "active": any(t["active"] for t in turns),
        "work": any(t["work"] for t in turns),
        "fused": any(t["fused"] for t in turns),
        "donor": any(t["fused"] and not t["kept"] for t in turns),
        "retained": any(t["fused"] and t["active"] for t in turns),
        "parts": any(t["fused"] and t["work"] for t in turns),
        "asset": any(t["field"] for t in turns[2:]),
        "node": by("node"),
        "listener": by("listener"),
        "together": by("together"),
        "levels": by("levels"),
        "ally": by("other"),
        "helped": by("helped"),
        "crowded": by("crowded"),
        "loss": by("crowded_loss"),
        "dropped": any(t["dropped"] for t in turns[:3]),
        "earlyWin": first["win"],
        "reached": len(turns) >= 3,
        "skipped": not any(t["field"] for t in turns),
        "alive": first["alive"],
        "wins": sum(int(t["win"]) for t in turns[:3]) / 3,
        "spent": first["spent"],
        "rolled": first["rolls"] > 0,
    }


def audit(results):
    def norm(a):
        return {
            **a,
            "arm": None,
            "turns": [
                {**t, "score": (t["score"]["n"], t["score"]["wins"]) if "score" in t else None}
                for t in a["turns"]
            ],
        }

    for pair in [("buy", "twin"), ("stat", "stat_blank")]:
        if all(x in results for x in pair):
            assert norm(results[pair[0]]) == norm(results[pair[1]]), pair
    for name in ("blank", "stat", "stat_blank", "no_ability"):
        if name in results:
            assert all(not t["work"] for t in results[name]["turns"])
    for name in ("blank", "stat", "stat_blank", "no_trigger"):
        if name in results:
            assert all(not t["active"] for t in results[name]["turns"])


def measured(root, study, block):
    d = root / study
    path = d / f"{block}.jsonl"
    meta = json.loads(path.with_suffix(".settings").read_text())
    src = root / ("neutral" if meta["neutral"] else "ordinary") / path.name
    assert meta["protocol"] == 3, "regenerate with the stack and attribution fixes"
    assert hashfile(src) == meta["snap"] and hashfile(path.with_suffix(".jobs")) == meta["jobs"]
    snaps = list(stream(src))
    seen = set()
    count = 0
    for job, r in zip(stream(path.with_suffix(".jobs")), stream(path), strict=True):
        assert not job["short"] and len(r["futures"]) == job["reps"]
        assert all(job[k] == r[k] for k in ("index", "slot", "seed", "peer"))
        snap = snaps[r["index"]]
        origin = snap["run"]
        assert r["run"] == origin["seed"] and r["floor"] == origin["floor"]
        unit = origin["offers"][r["slot"]]["unit"]
        assert r["hero"] == unit["looks"][0]
        key = r["run"], r["hero"]
        assert key not in seen
        seen.add(key)
        count += 1
        series = defaultdict(list)
        for rep in r["futures"]:
            a = {x["arm"]: x for x in rep["arms"]}
            assert set(job["arms"]) - set(a) <= {"stack"}
            audit(a)
            for name, data in a.items():
                series[name].append(grade(data))
        assert all(len(v) == job["reps"] for v in series.values())
        grades = {
            arm: entries[0]
            if len(entries) == 1
            else {k: mean(m[k] for m in entries) for k in entries[0]}
            for arm, entries in series.items()
        }
        yield {
            "hero": r["hero"],
            "peer": r["peer"],
            "floor": r["floor"],
            "block": block,
            "run": r["run"],
            "seed": r["seed"],
            "snap": snap,
            "index": r["index"],
            "slot": r["slot"],
            "data": grades,
            "reps": job["reps"],
        }
    assert count == meta["n"]


def groups(root, study, blocks):
    grouped = defaultdict(list)
    for i in blocks:
        for r in measured(root, study, i):
            grouped[r["hero"]].append(r)
    return grouped


def summary(label, data):
    b = [r["data"]["buy"] for r in data]

    def val(z):
        return round(mean(z) * 100, 2)

    s = {
        "hero": label,
        "shops": len(b),
        "reps": sum(r["reps"] for r in data),
        "peer": data[0]["peer"],
        "bot": val(r["hero"] in r["snap"]["bought"] for r in data),
    }
    for k in b[0]:
        s[k] = val(o[k] for o in b)
    for comp in sorted({k for row in data for k in row["data"]} - {"buy"}):
        rows = [r["data"] for r in data if comp in r["data"]]
        s[comp + "N"] = len(rows)
        if comp == "stack":
            s["stackLevelGain"] = val(x["stack"]["levels"] for x in rows)
            s["stackField"] = val(x["stack"]["stacked"] for x in rows)
            for k in ("three", "clear", "first"):
                stem = "upgrade" + k.title()
                s[stem + "D"], s[stem + "Lo"], s[stem + "Hi"] = interval(
                    x["stack"][k] - x["pass"][k] for x in rows
                )

        for key in ["first", "later", "three", "wins", "clear"]:
            field = comp + key.title()
            s[field] = val(x[comp][key] for x in rows)
            s[field + "D"], s[field + "Lo"], s[field + "Hi"] = interval(
                x["buy"][key] - x[comp][key] for x in rows
            )
    return s


def write(rows):
    rows = list(rows)
    writer = csv.DictWriter(
        sys.stdout, dict.fromkeys(k for r in rows for k in r), lineterminator="\n"
    )
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("study")
    p.add_argument("--blocks", type=int, nargs="+", default=list(range(10)))
    a = p.parse_args()
    pairs = groups(a.root, a.study, a.blocks)
    write(summary(h, r) for h, r in pairs.items())
