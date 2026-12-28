"""Find viable first purchases before testing a combo. The selector sees only
one-on-one matchups in two fixed pools. No later shop, tower or second card."""

import argparse
import copy
import json
import subprocess
from pathlib import Path

from candidates import probe, profile, rights
from cross import motors
from field import ROOT, control
from front import leads
from observations import write
from visitors import cast

DIRECT = [
    "tax-any-strike-8",
    "wait-any-strike-8",
    "tax-any-keep-8",
    "push-mark",
    "push-shift",
    "thorns-heal-strike-16",
    "block-near-strike-12",
    "launder-strike-12",
    "heal-hp-strike-12",
    "arrival-both",
]
PAIRS = {
    "equal": ("give shield", "!give shield"),
    "both": ("half shield", "!give shield"),
    "bite": ("half shield", "hit"),
    "rot": ("half shield", "give plague"),
    "rise": ("half shield", "!give power"),
    "life": ("half shield", "!give hp"),
    "spike": ("half shield", "!give thorns"),
    "mark": ("half shield", "give marks"),
    "guarded": ("half shield", "give marks", "!half shield"),
    "sting": ("half shield", "give marks", "hit"),
    "blood": ("half shield", "give marks", "!half hp"),
    "hazard": ("half shield", "give plague", "!half shield"),
}
WORTHS = (2, 3, 4, 5, 6, 7, 8, 10, 12)


def designs():
    v = {**motors(), **leads()}
    choices = {k: v[k] for k in DIRECT}
    for name, effects in PAIRS.items():
        for n in WORTHS:
            c = copy.deepcopy(v["tax-any-keep-8"])
            c["abilities"]["y20"] = cast("R", n, *effects)[1]
            choices[f"{name}-{n}"] = c
    return choices


def losses(x):
    return min(min(v["good"], v["bad"]) for v in x["fields"])


def rank(x):
    # Prefer starts with several clear wins AND losses, low early draws and
    # few immediate kills, before matching average strength. No tower seen.
    f = x["fields"]
    return (
        max(0, 2 - losses(x)),
        sum(2 * i["fast"] + i["ties"] + max(0, abs(12 - i["wins"]) - 4) for i in f),
        max(abs(12 - i["wins"]) for i in f),
        abs(x["p"] - 2) * 2 + abs(x["hp"] - 7),
        sum(abs(12 - i["wins"]) for i in f),
    )


def choose(grid):
    return min(grid, key=rank)


def screen(out, v):
    out.mkdir(exist_ok=True, parents=True)
    lib = [out / n for n in ("base.json", "changed.json", "slots.jsonl", "matrix.jsonl")]
    for p, c in zip(lib[:2], [rights(control()), profile("9-stats-2371-8")], strict=True):
        p.write_text(json.dumps(probe(c, safe=True)))
    lib[2].write_text("".join(json.dumps(c) + "\n" for c in v.values()))
    subprocess.run([ROOT / "examples/entry", *lib], check=True)
    return dict(zip(v, map(json.loads, lib[3].read_text().splitlines()), strict=True))


def select(data):
    names = DIRECT[:]
    for k in PAIRS:
        names.append(
            min(
                [f"{k}-{i}" for i in WORTHS],
                key=lambda name: (rank(choose(data[name])), abs(int(name.split("-")[-1]) - 8)),
            )
        )
    return {k: [choose(data[k])["p"], choose(data[k])["hp"]] for k in names}


def rows(data, picks):
    for k, variants in data.items():
        for kind, g in [
            ("before", next(x for x in variants if x["p"] == 2 and x["hp"] == 7)),
            ("after", choose(variants)),
        ]:
            r = {"case": k, "picked": k in picks, "type": kind, "power": g["p"], "hp": g["hp"]}
            for i, f in enumerate(g["fields"]):
                for key in ["n", "wins", "ties", "fast", "good", "bad"]:
                    r[key + str(i)] = f[key]
            yield r


def fitted():
    pool = designs()
    picks = json.loads(Path(__file__).with_name("entry.json").read_text())
    out = {}
    for k, (p, hp) in picks.items():
        c = copy.deepcopy(pool[k])
        u = c["heroes"][-4]
        assert u["name"] == "slot1"
        u["p"], u["hp"] = p, hp
        out[k] = c
    return out


def variants():
    from bridge import select
    from visitors import listen

    pool = fitted()
    v = motors()
    replies = {
        "read": v["tax-any-keep-8"],
        "take": v["tax-any-strike-8"],
        "own": v["shield-hit-keep-12"],
        "soak": v["block-near-strike-12"],
        "either": copy.deepcopy(v["tax-any-keep-8"]),
    }
    replies["either"]["triggers"]["x20"] = listen("shield", "any", "both", num=4)
    out = {}
    for k, c in pool.items():
        if k in DIRECT:
            out[k] = c
        else:
            for name, r in replies.items():
                out[k + "_" + name] = select(r, c)
    return out


def comparisons():
    """Matched counterfactuals after selection. Do not refit after removing an effect."""
    v = variants()
    extra = {}
    for k in ("tax-any-keep-8", "tax-any-strike-8", "both-4_read", "both-4_own", "both-4_take"):
        c = copy.deepcopy(v[k])
        a = c["abilities"]["y20"]
        a["acts"] = [act for act in a["acts"] if act.get("me") or act["thing"] != "shield"]
        a["name"] = "Without the gift"
        extra[k + "-no-gift"] = c
    for k in ("both-4_read", "both-4_own", "both-4_either"):
        c = copy.deepcopy(v[k])
        a = c["abilities"]["y20"]
        a["acts"] = [act for act in a["acts"] if not act.get("me")]
        a["name"] = "Without own shield"
        extra[k + "-no-own"] = c
    # Hold the value of the hit steady while changing the listener's range.
    for k in ("both-4_own", "both-4_either"):
        c = copy.deepcopy(v[k])
        c["abilities"]["y21"]["worth"] = [8, 8]
        c["triggers"]["x20"]["mult"] = [8, 8]
        extra[k + "-even"] = c
    return {**v, **extra}


def retests():
    v = comparisons()
    extra = {}
    c = copy.deepcopy(v["push-mark"])
    extra["push-mark-pass"] = probe(c, **{"pass": True})
    for k in ("push-mark", "push-shift", "push-mark-pass", "launder-strike-12"):
        c = copy.deepcopy(v[k] if k in v else extra[k])
        a = c["abilities"]["y20"]
        a["acts"] = a["acts"][:1]
        a["name"] = "Single effect"
        extra[k + "-plain"] = c
    c = copy.deepcopy(v["launder-strike-12"])
    del c["triggers"]["x20"]["hear"]["take"]
    extra["debt-read"] = c
    c = copy.deepcopy(v["equal-3_own"])
    c["abilities"]["y21"]["worth"] = [8, 8]
    extra["equal-3_own-even"] = c
    return {**v, **extra}


def branches():
    from visitors import cast, listen

    v = variants()
    c = v["both-4_read"]
    out = {}
    for name in ("read", "take", "own", "soak", "either"):
        out["both-" + name] = v["both-4_" + name]
    # The same two event sources can support alternative T2 buys in one kit.
    # Its four offers keep their tiers 1/2/3/4 in other experiments.
    for name, r in [("soak", "soak"), ("own", "own"), ("take", "take")]:
        branch = copy.deepcopy(c)
        alt = v["both-4_" + r]
        branch["triggers"]["x21"] = copy.deepcopy(alt["triggers"]["x20"])
        if name == "take":
            branch["triggers"]["x21"] = listen("block", "any", "theirs", num=8)
        side, action = cast("R", 7, "give plague", "!half shield")
        branch["abilities"]["y22"] = action
        u = branch["heroes"][-2]
        u.update(ability="y22", trigger="x21", tier=2, side=side, p=3, hp=7, level=5)
        out["fork-" + ("enemy" if name == "take" else name)] = branch
    return out


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--save", type=Path)
    a = p.parse_args()
    data = screen(a.out, designs())
    picks = select(data)
    if a.save:
        a.save.write_text(json.dumps(picks, indent=2) + "\n")
    write(rows(data, picks))
