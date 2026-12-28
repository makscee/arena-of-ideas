"""Follow resource connections after those cards leave the shop.

A connection persists when the very same ability key causes the same trigger
to fire on a unit still carrying at least one of the listener's original
keys. A stack into a similar card cannot count. Fusion may add abilities.
The team may reorder, bench the pieces, or rewire them. We count a later
activation only on a different floor, never a repetition in the same fight.
"""

import argparse
from collections import Counter
from pathlib import Path
from statistics import mean

from market import stats_for
from observations import diversity, rate, read, write


def survives(before, after):
    return (
        before["source"] == after["source"]
        and before["ability"] == after["ability"]
        and before["listener"] == after["listener"]
        and not set(before["keys"]).isdisjoint(after["keys"])
    )


def follow(run):
    records = [b["offers"] for b in run["battles"]]
    history = [o["history"] for o in records]
    # The original counters operate on whole actors, independently of the
    # node-key test below. Old vs new and initial row must agree exactly.
    for o, h in zip(records, history, strict=True):
        assert len(set(h["row"])) == o["distinct"]
        assert any(p["initial"] for p in h["links"]) == (o["heard"] or o["supplied"])
        assert any(p["new"] for p in h["links"]) == o["direct"]
        assert all(not p["initial"] or p["new"] for p in h["links"])
    fields = [h["links"] for h in history]
    result = {}
    for kind in ("initial", "new", "together", "all"):
        got = set()
        later = set()
        next_fight = set()
        for i in range(2, min(len(fields), 6)):
            for conn in fields[i]:
                if kind != "all" and not conn[kind]:
                    continue
                tag = (conn["event"], conn["ability"], conn["listener"])
                got.add(tag)
                if i + 1 < len(fields) and any(survives(conn, x) for x in fields[i + 1]):
                    next_fight.add(tag)
                if any(survives(conn, x) for field in fields[6:] for x in field):
                    later.add(tag)
        result[kind] = (got, next_fight, later)
    return result


def group(runs):
    data = stats_for(runs)
    history = [follow(run) for run in runs]
    for k in ("initial", "new", "together", "all"):
        trio = [d[k] for d in history]
        for j, s in enumerate(("Now", "Next", "Late")):
            data[k + s] = rate(bool(v[j]) for v in trio)
        data[k + "Two"] = rate(len({t[0] for t in v[0]}) >= 2 for v in trio)
    assert data["initialNow"] == data["ever"]
    assert data["newNow"] == data["everAll"]
    h = Counter()
    b = Counter()
    act = Counter()
    for r, reach in zip(runs, history, strict=True):
        for f in r["battles"][2:6]:
            h.update(f["offers"]["history"]["row"])
            b.update(f["buys"])
        links = reach["all"][0]
        if links:
            # One equal vote per run with links. Count event and actual parts.
            act.update({t: 1 / len(links) for t in sorted(links)})
    win = [s for r, s in zip(runs, history, strict=True) if r["cleared"]]
    return {
        **data,
        "rookie": diversity(h),
        "recruits": diversity(b),
        "popular": max(b, key=b.get),
        "pickShare": round(max(b.values()) * 100 / sum(b.values()), 2),
        "pairs": diversity(act),
        "nWon": len(win),
        "winLink": rate(bool(v["initial"][2]) for v in win),
        "winAll": rate(bool(v["all"][2]) for v in win),
        "bought": round(mean(sum(len(f["buys"]) for f in r["battles"][2:6]) for r in runs), 2),
    }


def rows(a):
    for case in sorted(a.src.iterdir()):
        parts = sorted(p.parent for p in case.glob("*/settings.json"))
        if not parts or (a.only and case.name not in a.only):
            continue
        for g in [[x] for x in parts] if a.each else [parts]:
            yield {
                "case": case.name,
                "block": g[0].name if a.each else "all",
                **group(list(read(g))),
            }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("--each", action="store_true")
    p.add_argument("--only", nargs="+")
    write(rows(p.parse_args()))
