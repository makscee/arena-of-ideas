"""How often can a real draft finish a link without being promised both parts?

Each policy starts a fresh tower for each library. Static matches are only
possible connections in the first visible row. Activation requires a causal
event from the very same offered unit and a teammate on the incoming field.
"""

import argparse
import copy
from collections import Counter
from pathlib import Path
from statistics import mean

from candidates import probe
from gain import gain
from mix import mixture
from observations import diversity, rate, read, write
from seals import kits
from shelves import stats


def cases():
    tunes = gain()
    data = {
        "base": tunes["plain-stock"],
        "relay": tunes["outside-cycle"],
        "mixed": mixture()["trio-route"],
        "two": stats(kits()["immediate"]),
    }
    opts = {}
    for field, c in data.items():
        for mode in (
            "plain",
            "unique",
            "colours",
            "tier",
            "listener",
            "provider",
            "either",
            "missing",
            "fresh",
            "larger",
        ):
            v = probe(copy.deepcopy(c), market="plain" if mode == "larger" else mode)
            if mode == "larger":
                v["offers"] = [3, 4, 5, 6]
            opts[field + "-" + mode] = v
    return opts


def repeat():
    base = cases()
    result = {}
    for lib in ("base", "relay", "two", "mixed"):
        for rule in ("plain", "either", "fresh", "early", "pair", "larger"):
            src = base[f"{lib}-" + ("larger" if rule == "larger" else "plain")]
            result[f"{lib}-{rule}"] = probe(
                copy.deepcopy(src), track=True, market="plain" if rule == "larger" else rule
            )
    return result


def stats_for(runs):
    # A new shop appears from f3. Include all pre-battle rows in f3-f6
    # even with a full team. Customers can merge, sell or use the bench.
    groups = [[b["offers"] for b in r["battles"][2:6]] for r in runs]
    offers = [o for g in groups for o in g]
    assert all(o["direct"] == (o["heard"] or o["supplied"] or o["fresh"]) for o in offers)
    events = Counter()
    for o in offers:
        kinds = set(o["events"])
        if kinds:
            events.update({k: 1 / len(kinds) for k in sorted(kinds)})
    return {
        "runs": len(runs),
        "rows": len(offers),
        "names": round(mean(o["distinct"] for o in offers), 3),
        "one": rate(o["choices"] > 0 for o in offers),
        "two": rate(o["choices"] >= 2 for o in offers),
        "missing": rate(o["missing"] > 0 for o in offers),
        "fielded": rate(o["fielded"] > 0 for o in offers),
        "heard": rate(o["heard"] for o in offers),
        "supplied": rate(o["supplied"] for o in offers),
        "fired": rate(o["heard"] or o["supplied"] for o in offers),
        "ever": rate(any(o["events"] for o in g) for g in groups),
        "rerolled": rate(o["fresh"] for o in offers),
        "all": rate(o["direct"] for o in offers),
        "everAll": rate(any(o["direct"] for o in g) for g in groups),
        "variety": diversity(events),
        "common": max(events, key=events.get, default=""),
        # Only interpret featured columns for 'two', the two-listener shelf.
        "second": rate(all(g[0]["featured"]) for g in groups if g),
        "both": rate(any(all(o["featured"]) for o in g) for g in groups),
        "possible": rate(any(all(o["possible"]) for o in g) for g in groups),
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
                **stats_for(list(read(g))),
            }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("--each", action="store_true")
    p.add_argument("--only", nargs="+")
    write(rows(p.parse_args()))
