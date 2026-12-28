"""Cross a fixed set of first purchases with different payoffs. No seeded hand-built shop."""

import argparse
import copy
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean

from candidates import probe, rights
from field import control, put
from observations import write
from pressure import evaluate, prepare, series, tune
from visitors import cast, invite, listen


def motors():
    v = series()
    for origin in ("push-shift", "still-shift"):
        for on in ("lead", "inherit", "dies"):
            c = copy.deepcopy(v[origin])
            c["triggers"]["x20"] = listen(on, "any", "theirs", num=8)
            v[origin.split("-")[0] + "-" + on] = c
    # One low-tier offer. The two higher-tier listeners receive the new front's power.
    # Aim at the newly promoted unit, not the unit that stepped out of the way.
    for cost in (4, 5, 6):
        v[f"shove-{cost}"] = tune(v["push-lead"], worth=cost)
    base = probe(rights(control()), safe=True)
    for k, motion in [("retire", ("!retreat",)), ("stay", ())]:
        v[k] = invite(
            base,
            listen("lead", "me", num=8),
            listen("wound", "me", num=4),
            cast("U", 7, "!give shield", *motion),
            cast("R", 5, "hit", "!give power"),
            "strike",
        )
    v["thorns-counter"] = invite(
        base,
        listen("block", num=6),
        listen("strikes", num=5),
        cast("U", 7, "!give shield"),
        cast("U", 6, "!give thorns"),
        "strike",
    )
    v["poison-front"] = invite(
        base,
        listen("lead", "any", "theirs", num=6),
        listen("dies", num=6),
        cast("R", 5, "give plague"),
        cast("R", 4, "give plague", "!give shield"),
        "strike",
    )
    # Same push, two trigger designs with a conditional response to an eligible target.
    for k in ("push-lead", "push-shift", "tax-any-strike-8", "block-near-strike-8", "scar"):
        c = copy.deepcopy(v[k])
        _, a = cast("U", 6, "adapt shield")
        c["abilities"]["y21"] = a
        for h in c["heroes"]:
            if h["ability"] == "y21":
                h["side"] = "R"
        v[k + "-choice"] = c
    return v


def flexibility(c, slots):
    for k in slots:
        a = c["abilities"][f"y{k}"]
        t = a["acts"][0].get("thing", "shield")
        a.update(
            acts=[{"verb": "adapt", "thing": t}],
            name=f"aid {t} or hit",
            likes="any",
            sides={"U": "same", "R": "enemy", "L": "ally"},
        )
    return c


def dials():
    cases = {}
    for k, options in [
        ("usual", {}),
        ("neighbour", {"ally": "near"}),
        ("opposite", {"foe": "opposite"}),
        ("aim", {"ally": "near", "foe": "opposite"}),
    ]:
        c = probe(rights(control()), safe=True, **options)
        cases[k] = c
        cases[k + "-shield"] = flexibility(copy.deepcopy(c), [2])
        cases[k + "-choice"] = flexibility(copy.deepcopy(c), [0, 2, 5, 8, 14])
    for n in (3, 4):
        cases[f"all-{n}"] = probe(put(control(), max_abilities=n), all_moves=True)
    offers = motors()
    for k in (
        "push-lead",
        "still-lead",
        "push-shift",
        "still-shift",
        "push-inherit",
        "shove-4",
        "shove-5",
        "retire",
        "stay",
        "poison-front",
        "thorns-counter",
        "push-lead-choice",
        "push-shift-choice",
        "block-near-strike-8-choice",
    ):
        cases[k] = offers[k]
    return cases


# First card and later listener enter the three trial slots separately. Other
# cards stay identical (including the independent second listener on slot 3).
SUPPLIERS = {
    "tax": "tax-any-strike-8",
    "push": "push-shift",
    "shot": "still-shift",
    "shield": "block-near-strike-8",
    "thorn": "thorns-heal-strike-12",
    "body": "arrival-hp",
    "heal": "heal-hp-strike-12",
    "loan": "loan-plague",
    "move": "retire",
    "plague": "poison-front",
}
RECEIVERS = {
    "tax": "tax-any-strike-8",
    "shift": "push-shift",
    "lead": "push-lead",
    "block": "block-near-strike-8",
    "thorn": "thorns-heal-strike-12",
    "heir": "heir-power",
    "near-death": "near-death",
    "overheal": "heal-hp-strike-12",
    "scar": "scar",
    "hurt": "still-hurt",
    "bodies": "arrival-both",
}


def pairings():
    v = motors()
    cases = {}
    for a, producer in SUPPLIERS.items():
        first = v[producer]
        for b, receiver in RECEIVERS.items():
            c = copy.deepcopy(v[receiver])
            c["heroes"][-4] = copy.deepcopy(first["heroes"][-4])
            c["abilities"]["y20"] = copy.deepcopy(first["abilities"]["y20"])
            # This control only enters the special test as the first two guest
            # slots. No guest cards occur among the three neutral teammates.
            cases[f"{a}_{b}"] = c
    return cases


def against(rows, name):
    out = {}
    for key in ("vs_shield", "no_shield", "vs_summon", "no_summon"):
        vals = []
        for r in rows:
            a, b = r["arms"][2][key], r["arms"][3][key]
            if b[1]:
                vals.append(100 * (b[0] - a[0]) / b[1])
        out[key] = round(mean(vals), 2) if vals else None
        out[key + "_n"] = rows[0]["arms"][3][key][1] // 2
    return {"case": name, **out}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--n", type=int, default=160)
    p.add_argument("--seed", type=int, default=56_000_000)
    p.add_argument("--reverse", action="store_true")
    p.add_argument("--matchups", action="store_true")
    p.add_argument("--only", nargs="+")
    a = p.parse_args()
    prepare(a.out)
    v = pairings()

    def one(name):
        row = evaluate(a.out, name, v[name], a.n, a.seed, a.reverse)
        if a.matchups:
            data = a.out / ("reverse" if a.reverse else "forward") / name / "full.jsonl"
            return against([json.loads(l) for l in data.read_text().splitlines()], name)
        return row

    with ThreadPoolExecutor(a.jobs) as ex:
        write(ex.map(one, a.only or v.keys()))
