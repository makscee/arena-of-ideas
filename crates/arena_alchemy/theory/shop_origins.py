"""Identify the purchases behind repeated late-game actions in a full trial.

Each win supplies at most one count per hero and role. A portrait, a
retained trigger and a stack are separate contributions. The breakdown is
descriptive. It never credits a stack with the donor's stats or trigger.
"""

import argparse
from collections import Counter, defaultdict
from pathlib import Path

from paths import family
from proposals import digest, read
from shop_limits import final_teams
from shop_pairs import save
from shop_test import stream


def explain(c, origin):
    purchases = origin["purchases"]

    def name(k):
        return purchases[str(k)]

    pairs = defaultdict(lambda: defaultdict(set))
    roles = defaultdict(set)
    last = origin["last"]
    assert len(last) == 3
    for i, board in enumerate(last):
        prefix = ["late", "final"] if i == 2 else ["late"]
        used = set()
        for actor in board:
            owners = actor["listeners"]
            assert owners and set(owners) <= {n["sources"][0] for n in actor["nodes"]}
            for n in actor["nodes"]:
                src = n["sources"]
                assert src and len(src) == len(set(src)) and not used.intersection(src)
                used.update(src)
                carrier = name(src[0])
                donors = {name(k) for k in src[1:]}
                for window in prefix:
                    roles[window, "present"].add(carrier)
                    roles[window, "stacked"].update(donors)
                    if n["active"]:
                        roles[window, "active"].add(carrier)
                        roles[window, "activeStack"].update(donors)
                    if actor["fired"] and src[0] in owners:
                        roles[window, "possible"].add(carrier)
                        if len(owners) == 1:
                            roles[window, "heard"].add(carrier)
                if n["active"] and actor["fired"]:
                    key = family(c, actor["trigger"]) + "/" + n["ability"]
                    p = pairs[key]
                    p["carrier"].add(carrier)
                    p["stack"].update(donors)
                    if len(owners) == 1:
                        p["listener"].add(name(owners[0]))
                    else:
                        p["ambiguous"].update(name(k) for k in owners)
    return roles, pairs


JOBS = (
    "present",
    "stacked",
    "active",
    "activeStack",
    "heard",
    "possible",
    "onlyStack",
    "onlyActiveStack",
    "onlyListener",
    "anyActive",
)
SOURCES = ("carrier", "stack", "listener", "ambiguous")


def count_teams(c, teams, additions):
    records = Counter()
    pairs = Counter()
    supply = Counter()
    for team in teams:
        roles, origins = explain(c, team["origins"])
        assert roles["final", "present"] == {k for unit in team["looks"] for k in unit}
        for window in ["late", "final"]:
            for a, b, out in [
                ("stacked", "present", "onlyStack"),
                ("activeStack", "present", "onlyActiveStack"),
                ("heard", "active", "onlyListener"),
            ]:
                roles[window, out] = roles[window, a] - roles[window, b]
            roles[window, "anyActive"] = (
                roles[window, "heard"] | roles[window, "active"] | roles[window, "activeStack"]
            )
            for job in JOBS:
                records.update((window, job, h) for h in roles[window, job])
        for pair, sides in origins.items():
            pairs[pair] += 1
            for role in SOURCES:
                supply.update((pair, role, h) for h in sides[role])
                if additions.intersection(sides[role]):
                    supply[pair, role, "@new"] += 1
                if sides[role]:
                    supply[pair, role, "@all"] += 1
            total = set().union(*sides.values())
            if additions.intersection(total):
                supply[pair, "any", "@new"] += 1
            for h in total:
                supply[pair, "any", h] += 1
    return records, pairs, supply


def field(out, case, b, additions):
    folder = out / "pool" / case / str(b)
    teams = final_teams(folder, out / "limits" / "teams" / case / f"{b}.jsonl")
    c = read(folder / "library.json")
    records, pairs, supply = count_teams(c, teams, additions)
    direct = Counter()
    for r in stream(folder / "sample.jsonl"):
        if r["cleared"]:
            direct.update(
                {
                    family(c, a["trigger"]) + "/" + y
                    for f in r["battles"][-3:]
                    for a in f["actors"]
                    if a["fires"]
                    for y in a["useful"]
                }
            )
    if not teams or pairs != direct:
        raise ValueError(f"{case} {b}: replay changed the active pairs")
    heroes = [h["name"] for h in c["heroes"]]
    base = case == "current"
    if c != read(out / ("reference.json" if base else "trial.json")):
        raise ValueError(f"{case} {b}: replay was for a different library")
    library = digest(read(out / ("original.json" if base else "proposal.json")))
    req = read(out / "request.json")
    if req["mode"] != "full" or library != req["base" if base else "trial"]:
        raise ValueError("the proposal or its parent changed")
    info = {"case": case, "block": b, "library": library, "clears": len(teams)}
    cards = [
        {**info, "window": window, "hero": h, **{j: records[window, j, h] for j in JOBS}}
        for window in ("late", "final")
        for h in heroes
    ]
    links = [
        {
            **info,
            "pair": k,
            "teams": pairs[k],
            "hero": h,
            "any": pairs[k] if h == "@all" else supply[k, "any", h],
            **{j: supply[k, j, h] for j in SOURCES},
        }
        for k in sorted(pairs)
        for h in ["@all", "@new", *heroes]
        if h.startswith("@") or supply[k, "any", h]
    ]
    return cards, links


def run(out):
    original = {h["name"] for h in read(out / "original.json")["heroes"]}
    additions = {h["name"] for h in read(out / "trial.json")["heroes"]} - original
    root = out / "limits"
    cards, pairs = [], []
    for b in range(10):
        for case in ("current", "expanded"):
            a, p = field(out, case, b, additions)
            cards.extend(a)
            pairs.extend(p)
            print(case, b, len(p), flush=True)
    save(root / "jobs.csv", cards)
    save(root / "suppliers.csv", pairs)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    run(p.parse_args().out)
