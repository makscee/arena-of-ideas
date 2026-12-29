"""Prespecified screening rosters. Real purchases, independently regrown towers.

These development runs are used to choose the private playtest, never for
confirmatory statements. Keep them out of the historical benchmark.
"""

import argparse
import csv
import subprocess
import sys
from copy import deepcopy
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import field
from expansion.tune import BASE, DRAFT, HERE, assemble, keep, read
from proposals import digest, expand
from shop_test import hashfile

# Compare numbers at a fixed tier. Do not repair a dependency by adding stats.
# The shared +n/+n conversion must be the same on every member of that House.
TARGETS = {
    "Rose": (1, 1),
    "Pleader": (2, 3),
    "Almsgiver": (3, 3),
    "Folla": (2, 3),
    "Scavenger": (3, 3),
    "Whistleblower": (2, 1),
    "Custodian": (2, 1),
    "Pediatrician": (3, 1),
    "Bat": (3, 1),
    "Saboteur": (2, 1),
    "Rogue_Bat": (3, 1),
    "Distractor": (3, 1),
    "Zombie_Bat": (4, 1),
}
# Compare bridges with responses, two different ways to deliver growth,
# a second summon listener and a listener tied to an exact ability.
CORE = ["Rose", "Saboteur", "Rogue_Bat", "Bat", "Whistleblower", "Custodian"]
HOLY = ["Pleader", "Almsgiver"]
DRAGONS = ["Folla", "Scavenger"]
GROUPS = {
    "holy": CORE + HOLY,
    "dragons": CORE + DRAGONS,
    "medic": CORE + HOLY + ["Pediatrician"],
    "plague": CORE + HOLY + ["Zombie_Bat"],
    "thieves": CORE + HOLY + ["Distractor"],
    "wide": CORE + HOLY + ["Pediatrician", "Zombie_Bat", "Distractor"],
    "starters": ["Rose", "Pleader", "Folla", "Scavenger"],
    "summons": ["Custodian", "Pediatrician", "Almsgiver"],
    "answers": ["Saboteur", "Rogue_Bat", "Whistleblower", "Bat"],
    "both": CORE + HOLY + DRAGONS,
}


def select(root):
    choices = {}
    with (root / "ranks.csv").open() as f:
        for record in csv.DictReader(f):
            name = record["hero"]
            if name in TARGETS and TARGETS[name] == (int(record["tier"]), int(record["den"])):
                choices.setdefault(name, int(record["variant"]))
    if choices.keys() != TARGETS.keys():
        raise ValueError("incomplete calibration table")
    return choices


def proposals(root):
    picked = select(root)

    def items(names):
        # A stock board has no source of Rob. A silent trigger cannot
        # justify tuning, so restore Distractor's original draft body even
        # if it falls between two points in the numerical grid.
        proposal = assemble(root, [picked[n] for n in names])
        original = {h["name"]: h for h in DRAFT["heroes"]}
        proposal["heroes"] = [
            original["Distractor"] if h["name"] == "Distractor" else h for h in proposal["heroes"]
        ]
        return proposal

    cases = {key: items(members) for key, members in GROUPS.items()}
    for key in TARGETS:
        cases[key] = items([key])
    cases["raw"] = DRAFT
    cases["tuned"] = items([h["name"] for h in DRAFT["heroes"]])
    return cases


def refinements(root):
    # Defined after the first field. Same draws as the initial comparisons.
    # Preserve the order of common additions. Check how much damage the
    # Battle Start Rob and the second summon listener do to the available seats.
    cases = {}
    choices = select(root)
    table = read(root / "variants.json")
    with (root / "ranks.csv").open() as f:
        for record in csv.DictReader(f):
            name = record["hero"]
            if name in DRAGONS and (int(record["tier"]), int(record["den"])) == (
                TARGETS[name][0],
                4,
            ):
                choices.setdefault(name + "_quarter", int(record["variant"]))
    spec = {
        "noStart": [h for h in CORE if h != "Saboteur"] + DRAGONS,
        "noShield": [h for h in CORE if h != "Custodian"] + DRAGONS,
        "narrow": [h for h in CORE if h not in ("Saboteur", "Custodian")] + DRAGONS,
        "bats": [h for h in CORE if h != "Saboteur"] + DRAGONS + ["Zombie_Bat"],
        "health": [h for h in CORE if h != "Saboteur"] + DRAGONS + ["Pediatrician"],
        "healthHoly": [h for h in CORE if h != "Saboteur"] + HOLY + ["Pediatrician"],
        "late": [h for h in CORE if h not in ("Saboteur", "Custodian")]
        + DRAGONS
        + ["Pediatrician", "Zombie_Bat"],
        "quarter": [h for h in CORE if h != "Saboteur"]
        + [h + "_quarter" for h in DRAGONS]
        + ["Pediatrician"],
    }
    for case, names in spec.items():
        ids = [choices[name] for name in names]
        assert [table[i]["hero"]["name"] for i in ids] == [
            n.removesuffix("_quarter") for n in names
        ]
        cases[case] = assemble(root, ids)
    return cases


def carry(root):
    """Same first activation, different contribution to a child's value."""
    original = {"Scavenger": proposals(root)["Scavenger"], **refinements(root)}
    cases = {}
    for key in ("Scavenger", "health", "bats", "late"):
        sub = original[key]
        owner = next(h for h in sub["heroes"] if h["name"] == "Scavenger")
        assert sub["abilities"]["grow"]["worth"] == [1, 3]
        assert owner["level"] == 9 and owner["trigger"] == "anydeath"
        # ceil(7/3) and ceil(9/3) both give +3/+3 on a zero input.
        cases[key + "7"] = {
            **sub,
            "heroes": [dict(h, level=7) if h is owner else h for h in sub["heroes"]],
        }
        expand(BASE, cases[key + "7"])
    # The midpoint between the original 1/1 and 1/3 conversions. Use
    # the identical House and shop tiers as health and quarter. Allow
    # both printed bodies and levels to be selected by the original grid.
    choices = select(root)
    with (root / "ranks.csv").open() as f:
        for record in csv.DictReader(f):
            name = record["hero"]
            if name in DRAGONS and (int(record["tier"]), int(record["den"])) == (
                TARGETS[name][0],
                2,
            ):
                choices.setdefault(name + "_half", int(record["variant"]))
    control = [h["name"] for h in original["health"]["heroes"]]
    cases["half"] = assemble(root, [choices[h + "_half" if h in DRAGONS else h] for h in control])
    assert [h["name"] for h in cases["half"]["heroes"]] == control
    return cases


def without_rob(sub):
    """Remove just the thief and Rob, preserving the order of the other offers."""
    rest = [h for h in sub["heroes"] if h["name"] != "Rogue_Bat"]
    if len(rest) + 1 != len(sub["heroes"]) or any(h["ability"] == "rob" for h in rest):
        raise ValueError("the comparison requires exactly one Rogue Bat and no other Rob")
    return {
        **sub,
        "heroes": rest,
        "abilities": {k: v for k, v in sub["abilities"].items() if k != "rob"},
    }


def trim(root):
    """Marginal shop slot check specified after the first two development fields."""
    other = carry(root)
    return {
        "thin": without_rob(refinements(root)["health"]),
        "thin7": without_rob(other["health7"]),
        "thinHalf": without_rob(other["half"]),
    }


def roses(root):
    """Secondary development study. This cannot replace the locked proposal."""
    base = refinements(root)["health"]
    result = {"health": base}
    for key, power, level in [
        ("level2", 1, 2),
        ("level3", 1, 3),
        ("power2", 2, 1),
        ("both2", 2, 2),
    ]:
        other = deepcopy(base)
        (rose,) = [h for h in other["heroes"] if h["name"] == "Rose"]
        assert (rose["p"], rose["hp"], rose["level"]) == (1, 5, 1)
        rose.update(p=power, level=level)
        result[key] = other
    return result


def screen(args):
    build = proposals
    if args.refine:
        build = refinements
    elif args.carry:
        build = carry
    elif args.trim:
        build = trim
    elif args.roses:
        build = roses
    inputs = build(args.calibration)
    root = args.out
    pool = root / "pool"
    cases = {"current": BASE}
    for key, submission in inputs.items():
        keep(root / "inputs" / f"{key}.json", submission)
        c, _ = expand(BASE, submission)
        cases[key] = c
    ordered = [
        "current",
        "raw",
        "tuned",
        "holy",
        "dragons",
        "medic",
        "plague",
        "thieves",
        "wide",
        "both",
        "answers",
        "summons",
        "starters",
        *TARGETS,
    ]
    if build != proposals:
        ordered = list(cases)
    assert set(ordered) == cases.keys()
    cfg = {
        "blocks": args.blocks,
        "seed": 8623100,
        "tower": 792161,
        "runs": args.runs,
        "grow": args.grow,
        "quick": False,
        "libraries": [
            {
                "kind": "pool",
                "label": name,
                "case": name,
                "members": [h["name"] for h in cases[name]["heroes"][len(BASE["heroes"]) :]],
                "hash": digest(cases[name]),
            }
            for name in ordered
        ],
        "executables": {
            p.name: hashfile(p) for p in (field.ROOT / "balance", field.ROOT / "examples/probe")
        },
        "calibration": hashfile(args.calibration / "ranks.csv"),
    }
    keep(pool / "index.json", cfg)
    field.batch(
        pool,
        {k: cases[k] for k in ordered},
        SimpleNamespace(
            seed=cfg["seed"],
            tower_seed=cfg["tower"],
            runs=args.runs,
            blocks=args.blocks,
            grow=args.grow,
            skill="skilled",
            threads=1,
            full=True,
            redo=False,
            jobs=args.jobs,
            only=args.only,
        ),
    )


def compare(args):
    root = args.out
    active = read(root / "pool/index.json")
    blocks = args.consider or list(range(active["blocks"]))
    out = root / ("comparison-" + "-".join(map(str, blocks)))
    out.mkdir(exist_ok=True, parents=True)
    for extra, path in [([], out / "averages.csv"), (["--each"], out / "fields.csv")]:
        with path.open("w") as f:
            cmd = [
                sys.executable,
                HERE.parent / "pool_audit.py",
                root / "pool",
                root / "compare",
                args.fields,
                "--blocks",
                *blocks,
                "--compute",
                "--jobs",
                args.jobs,
                *extra,
            ]
            if args.only:
                cmd += ["--only", *args.only]
            subprocess.run(list(map(str, cmd)), stdout=f, check=True)
    print(out)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("stage", choices=["screen", "compare"])
    p.add_argument("out", type=Path)
    p.add_argument("--calibration", type=Path)
    variants = p.add_mutually_exclusive_group()
    variants.add_argument("--refine", action="store_true")
    variants.add_argument("--carry", action="store_true")
    variants.add_argument("--trim", action="store_true")
    variants.add_argument("--roses", action="store_true")
    p.add_argument("--fields", type=Path)
    p.add_argument("--blocks", type=int, default=3)
    p.add_argument("--runs", type=int, default=256)
    p.add_argument("--grow", type=float, default=0.3)
    p.add_argument("--only", nargs="+")
    p.add_argument("--consider", type=int, nargs="+")
    p.add_argument("--jobs", type=int, default=2)
    a = p.parse_args()
    if a.stage == "screen":
        screen(a)
    if a.stage == "compare":
        compare(a)
