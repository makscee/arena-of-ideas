"""Identify the different things that two allies can pass back and forth.

Rebuild the event ancestry for original ninth-floor rosters or change one
rule on the same pair of teams. An ambiguous hit never establishes a link.
"""

import argparse
import copy
import json
import subprocess
from collections import Counter
from pathlib import Path
from statistics import mean

from field import ROOT
from gain import same_event
from observations import diversity, quantile, rate, write

MODES = [
    "stock",
    "ally",
    "both",
    "cycle",
    "mild",
    "unit",
    "flat",
    "repeat",
    "level",
    "latest",
    "latest-cycle",
    "latest-both",
    "latest-lossless",
    "external",
]


def adjust(c, k):
    v = copy.deepcopy(c)
    if k.startswith("latest"):
        v["law"].setdefault("probe", {})["deposit"] = True
        if k == "latest-lossless":
            v["law"]["probe"]["external"] = True
        return same_event(v, k.removeprefix("latest-"))
    if k == "external":
        v["law"].setdefault("probe", {})["external"] = True
        return v
    return same_event(v, k)


def describe(c, rows):
    def kind(k):
        return c["triggers"][k].get("hear", {}).get("on", k)

    pairs = Counter()
    num = Counter()
    teams = set()
    diverse = set()
    for r in rows:
        e = r["e"]
        assert bool(e["paths"]) == (e["via_hit"] or e["direct"])
        events = set()
        for path in e["paths"]:
            assert len(path) >= 3 and path[-1] == path[0]
            events.add(tuple(sorted({kind(k) for k in path})))
        cross = {p for p in events if len(p) > 1}
        if cross:
            pairs.update({"+".join(p): 1 / len(cross) for p in cross})
            diverse.add(r["team"])
        if events:
            teams.add(r["team"])
        num.update(
            k
            for k, yes in {
                "return": events,
                "different": cross,
                "third": any(len(p) > 2 for p in events),
                "twice": any(len(p) == 1 for p in events),
                "shield": ("shield",) in events,
                "onlyShield": events == {("shield",)},
                "anyShield": any("shield" in p for p in events),
                "noShield": any("shield" not in p for p in events),
                "power": ("power",) in events,
                "life": ("hp",) in events,
                "summon": any("body" in p for p in events),
                "hit": e["via_hit"],
                "solo": e["solo"] or e["solo_hit"],
                "trade": e["mixed"],
            }.items()
            if yes
        )
    hits = [r["hit"] for r in rows]
    n = len(rows)

    def pct(k):
        return round(num[k] * 100 / n, 2)

    return {
        "teams": len({r["team"] for r in rows}),
        "fights": n,
        "wins": rate(r["win"] == "A" for r in rows),
        "draws": rate(r["win"] == "draw" for r in rows),
        "turns": round(mean(r["turns"] for r in rows), 2),
        "p50": quantile(hits, 0.5),
        "p99": quantile(hits, 0.99),
        "giant": rate(h >= 1_000_000 for h in hits),
        "cap": rate(h >= 10**9 for h in hits),
        **{
            k: pct(k)
            for k in (
                "return",
                "different",
                "third",
                "twice",
                "shield",
                "onlyShield",
                "anyShield",
                "noShield",
                "power",
                "life",
                "summon",
                "hit",
                "solo",
                "trade",
            )
        },
        "teamsReturning": len(teams),
        "teamsDifferent": len(diverse),
        "pairs": len(pairs),
        "spread": diversity(pairs),
        "common": max(pairs, key=pairs.get, default=""),
        "leadShare": round(max(pairs.values()) * 100 / sum(pairs.values()), 2) if pairs else None,
    }


def run(a):
    for case in a.only:
        folder = a.src / case
        parts = sorted(p.parent for p in folder.glob("*/settings.json"))
        if a.first:
            parts = parts[:1]
        assert (
            parts
            and len({json.loads((p / "settings.json").read_text())["sha"] for p in parts}) == 1
        )
        data = json.loads((parts[0] / "library.json").read_text())
        anchor = None
        for mode in a.modes:
            c = adjust(data, mode)
            output = a.out / case / mode
            cfg = output / "library.json"
            raw = output / "rallies.jsonl"
            if a.compute:
                output.mkdir(exist_ok=True, parents=True)
                cfg.write_text(json.dumps(c, sort_keys=True))
                subprocess.run(
                    list(
                        map(
                            str,
                            [
                                ROOT / "examples/rallies",
                                cfg,
                                raw,
                                a.boards,
                                a.foes,
                                a.threads,
                                a.seed,
                                *(p / "sample.jsonl" for p in parts),
                            ],
                        )
                    ),
                    check=True,
                )
            assert json.loads(cfg.read_text()) == c
            rows = list(map(json.loads, raw.read_text().splitlines()))
            ids = [(r["team"], r["foe"], r["seed"]) for r in rows]
            if anchor is None:
                anchor = ids
            assert ids == anchor
            yield {"case": case, "mode": mode, **describe(c, rows)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--only", nargs="+", required=True)
    p.add_argument("--modes", nargs="+", default=["stock"])
    p.add_argument("--compute", action="store_true")
    p.add_argument("--first", action="store_true")
    p.add_argument("--boards", type=int, default=160)
    p.add_argument("--foes", type=int, default=24)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--seed", type=int, default=81247)
    a = p.parse_args()
    if a.modes == ["all"]:
        a.modes = MODES
    write(run(a))
