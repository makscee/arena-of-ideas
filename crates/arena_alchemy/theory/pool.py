"""Re-grow opponents and draft from a modified shop, with no change to the rules.

The built-in sweep removes offers, never a global mechanic. If all carriers
of a trigger/ability are withdrawn we also lose their other traits. The
separate shop intervention holds these fixed. Same roster => one simulation.
"""

import argparse
import copy
import hashlib
import json
import random
from pathlib import Path

import base
import field


def groups(c):
    for h in c["heroes"]:
        yield "hero", h["name"], [h["name"]]
    for kind in ("ability", "trigger", "colour"):

        def key(h, kind=kind):
            return c["abilities"][h["ability"]]["colour"] if kind == "colour" else h[kind]

        for value in sorted(set(map(key, c["heroes"]))):
            yield kind, value, [h["name"] for h in c["heroes"] if key(h) == value]


def clone_offers(c, tiers, seed):
    rng = random.Random(seed)
    q = copy.deepcopy(c)
    for i, t in enumerate(tiers):
        donor = rng.choice([h for h in c["heroes"] if h["tier"] == t])
        q["heroes"].append({**donor, "name": f"copy{i}_{donor['name']}"})
    return q


def study(c, extra=None):
    cases = {}
    seen = {}
    ledger = []

    def add(kind, label, content, members):
        key = hashlib.sha256(json.dumps(content, sort_keys=True).encode()).hexdigest()
        name = seen.setdefault(key, label if kind == "pool" else f"{kind}-{label}")
        cases.setdefault(name, content)
        ledger.append({"kind": kind, "label": label, "case": name, "members": members})

    add("pool", "current", c, [])
    if extra is None:
        for kind, label, members in groups(c):
            left = [h for h in c["heroes"] if h["name"] not in members]
            if any(h["tier"] == 1 for h in left):
                add(kind, label, {**c, "heroes": left}, members)
        # Reordering the same distribution estimates trial-to-trial noise.
        for j in range(3):
            heroes = list(c["heroes"])
            random.Random(790 + j).shuffle(heroes)
            add("pool", f"shuffle{j}", {**c, "heroes": heroes}, [])
        tiers = [1, 2, 3, 4] * 2
    else:
        n = len(c["heroes"])
        if extra["heroes"][:n] != c["heroes"] or len(extra["heroes"]) <= n:
            raise ValueError("append the candidate offers to the original roster")
        for table in ("triggers", "abilities"):
            if not all(extra[table].get(k) == v for k, v in c[table].items()):
                raise ValueError(f"changes existing {table}")
        for key in (c.keys() | extra.keys()) - {"triggers", "abilities", "heroes"}:
            if extra.get(key) != c.get(key):
                raise ValueError(f"pool test must keep {key} fixed")
        added = extra["heroes"][n:]
        tiers = [h["tier"] for h in added]
        add("pool", "expanded", extra, [h["name"] for h in added])
    for j in range(4):
        control = clone_offers(c, tiers, 9571 + j)
        add(
            "pool",
            f"copies{j}",
            control,
            [h["name"] for h in control["heroes"][len(c["heroes"]) :]],
        )
    return cases, ledger


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--base", type=Path)
    p.add_argument("--expanded", type=Path)
    p.add_argument("--jobs", type=int, default=5)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--blocks", type=int, default=4)
    p.add_argument("--runs", type=int, default=256)
    p.add_argument("--grow", type=float, default=0.35)
    p.add_argument("--tower-seed", type=int, default=723_091)
    p.add_argument("--seed", type=int, default=2_100_100)
    p.add_argument("--quick", action="store_true")
    p.add_argument("--redo", action="store_true")
    p.add_argument(
        "--extend",
        action="store_true",
        help="append independent fields to an existing sweep with unchanged inputs",
    )
    p.add_argument("--only", nargs="+")
    a = p.parse_args()
    c = json.loads(a.base.read_text()) if a.base else base.BASE
    conditions, ledger = study(c, json.loads(a.expanded.read_text()) if a.expanded else None)
    a.out.mkdir(parents=True, exist_ok=True)
    spec = a.out / "index.json"
    cfg = {
        "libraries": ledger,
        "blocks": a.blocks,
        "runs": a.runs,
        "grow": a.grow,
        "quick": a.quick,
        "seed": a.seed,
        "tower": a.tower_seed,
    }
    old = json.loads(spec.read_text()) if spec.exists() else cfg
    extending = a.extend and old["blocks"] < a.blocks and {**old, "blocks": a.blocks} == cfg
    if old != cfg and not extending:
        raise ValueError("use a new folder for different settings")
    spec.write_text(json.dumps(cfg, indent=2) + "\n")
    a.skill, a.full = "skilled", not a.quick
    field.batch(a.out, conditions, a)


if __name__ == "__main__":
    main()
