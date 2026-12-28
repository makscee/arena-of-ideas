"""Neon's shop tests with two common events instead of a rare supplier.

Both arms keep the same two nodes in the same order. Only the trigger
changes. The matched no-move opponent check takes the Step off both arms
without changing order, bodies, targeting, damage or shield amounts.
"""

import argparse
import copy
from pathlib import Path
from statistics import mean

import dual
from menu import flags, load_case
from observations import write
from pieces import interval
from seals import kits as sources
from shelves import stats
from visitors import cast, listen


def pairs(tuned=False):
    c = sources()["immediate"]
    cases = {}

    def add(name, left, right, core, other):
        data = copy.deepcopy(c)
        for j, (hear, acts) in enumerate(((left, core), (right, other))):
            h, a = copy.deepcopy(hear), copy.deepcopy(acts[1])
            h["colour"] = a["colour"] = ("teal", "green")[j]
            # Both point at the same front foe even on an attacker's death.
            h["sides"]["R"] = "front"
            data["triggers"][f"x{20 + j}"] = h
            data["abilities"][f"y{21 + j}"] = a
        cases[name] = data

    early = listen("strikes", "near", num=6)
    shield = cast("R", 4, "hit", "!give shield")
    power = cast("R", 5, "hit", "!give power")
    if tuned:
        # A weak second option teaches little about what a player would do.
        # Bring its output closer on the development towers, then freeze it.
        for attack in (8, 12, 16, 20, 24):
            for fall in (2, 4):
                add(
                    f"race-{attack}-{fall}",
                    listen("strikes", "near", num=attack),
                    listen("dies", "near", num=fall),
                    shield,
                    power,
                )
        for event, pos, direction in (
            ("hurt", "near", "advance"),
            ("hurt", "front", "advance"),
            ("hurt", "me", "retreat"),
        ):
            for cost in (3, 5, 8, 12):
                add(
                    f"protect-{pos}-{cost}",
                    listen(event, pos, num=cost),
                    early,
                    cast("R", 8, "hit", "!give shield", "!" + direction),
                    cast("R", 6, "hit", "!give power"),
                )
        return cases
    for pos in ("near", "any"):
        for n in (4, 8, 12):
            add(f"fall-{pos}-{n}", early, listen("dies", pos, num=n), shield, power)
        add(f"wound-{pos}", early, listen("wound", pos, num=7), shield, power)
        add(f"late-{pos}", early, listen("hurt", pos, num=5), shield, cast("R", 4, "late"))
    for event, pos, direction in (
        ("wound", "near", "advance"),
        ("hurt", "near", "advance"),
        ("wound", "front", "advance"),
        ("hurt", "front", "advance"),
        ("wound", "me", "retreat"),
        ("hurt", "me", "retreat"),
    ):
        for k in (4, 8):
            # Two effects on the holder, one arrow to the other side. The
            # second node follows the first node's intended enemy.
            guard = cast("R", 7, "!give shield", "!" + direction)
            add(
                f"{direction}-{event}-{pos}-{k}",
                listen(event, pos, num=k),
                early,
                guard,
                cast("R", 6, "hit"),
            )
    return cases


def features(r, c):
    keys = flags(r, c, True)
    names = r["allies"]
    keys.update(names)
    if set(names) & {"Planter", "Ritualist"}:
        keys.add("bodies")
    if set(names) & {"Sensor", "Injector", "Passer"}:
        keys.add("ranged")
    if sum(name in ("Injector", "Passer", "Sensor", "Planter") for name in names) >= 2:
        keys.add("two-strike")
    if not set(names) & {"Planter", "Ritualist", "Fighter"}:
        keys.add("plain")
    return keys


def learn(rows, c):
    # A model limited to one visible, ordinary ally or to one type of ally.
    # Require the sign to hold both in the joint and independently best orders.
    tags = [features(r, c) for r in rows]
    m = [[dual.point(r, k, "", "a")["difference"] for k in (0, 3)] for r in rows]
    choices = []
    for key in sorted(set.union(*tags)):
        yes = [x for x, t in zip(m, tags, strict=True) if key in t]
        no = [x for x, t in zip(m, tags, strict=True) if key not in t]
        if min(len(yes), len(no)) < 0.2 * len(rows):
            continue
        for sign, label in [(1, "a"), (-1, "b")]:
            score = min(
                min(sum(sign * x[k] for x in yes), -sum(sign * x[k] for x in no)) / len(rows)
                for k in (0, 1)
            )
            choices.append((round(score * 100, 3), key, label))
    return max(choices)


def details(rows):
    n = rows[0]["fights"]
    out = {}
    for i, k in enumerate(("a", "b")):
        v = [r["layouts"][0] for r in rows]
        arms = [r[k] for r in v]
        for col in ("others", "dropped", "front_moves", "turn_damage", "turns", "first", "late"):
            out[k + col] = round(mean(x[col] / n for x in arms), 4)
        out[k + "frontLives"] = round(mean(x["front_lives"].bit_count() / n for x in arms) * 100, 2)
        for label in ("wins", "loses", "front", "others", "dmg", "turns"):
            out[k + "Movement" + label] = None
        if not v[0].get("stay"):
            continue
        pairs = [(r[k], r["stay"][i]) for r in v]
        for label, fn in [
            ("wins", lambda x, y: 100 * (x["wins"] & ~y["wins"]).bit_count()),
            ("loses", lambda x, y: 100 * (y["wins"] & ~x["wins"]).bit_count()),
            (
                "front",
                lambda x, y: 100 * (x["front_lives"].bit_count() - y["front_lives"].bit_count()),
            ),
            ("others", lambda x, y: x["others"] - y["others"]),
            ("dmg", lambda x, y: x["turn_damage"] - y["turn_damage"]),
            ("turns", lambda x, y: x["turns"] - y["turns"]),
        ]:
            out[k + "Movement" + label] = round(mean(fn(x, y) / n for x, y in pairs), 4)
        x = [(p["wins"].bit_count() - q["wins"].bit_count()) / n for p, q in pairs]
        assert abs(interval(x)[0] - out[k + "Movementwins"] + out[k + "Movementloses"]) < 0.011
    return out


def compare(a):
    configs = pairs(a.tuned)
    common = {}
    for name in a.only or list(configs):
        c = configs[name]
        if a.adjusted:
            stats(c)
        groups = []
        for i in range(a.count):
            part = load_case(a, name, c, i, "clash")
            ids = [(r["seed"], tuple(r["allies"])) for r in part]
            assert common.setdefault(i, ids) == ids
            groups.append(part)
        rows = [r for g in groups for r in g]
        if a.dev:
            from buy import data

            base = [r for chunk in data(a.dev / name) for r in chunk]
            assert base and {x["seed"] for x in base}.isdisjoint(x["seed"] for x in rows)
        else:
            base = rows
        fit, key, yes = learn(base, c)
        # Pass the previously learned tag to the same estimator as dual.py.
        for r in rows:
            if key in features(r, c):
                r["allies"].append("known")
        for idx, runs in enumerate(groups if a.each else [rows]):
            meta = details(runs)
            for k in range(4):
                result = dual.describe(runs, k, ("known", yes))
                result["if"] = key
                info = meta if k == 0 else {x: None for x in meta}
                yield {
                    "case": name,
                    "block": idx if a.each else "all",
                    "training": fit,
                    **result,
                    **info,
                }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--dev", type=Path)
    p.add_argument("--only", nargs="+")
    p.add_argument("--count", type=int, default=2)
    p.add_argument("--n", type=int, default=80)
    p.add_argument("--seed", type=int, default=514000000)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--adjusted", action="store_true")
    p.add_argument("--tuned", action="store_true")
    p.add_argument("--each", action="store_true")
    write(compare(p.parse_args()))
