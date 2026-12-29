"""Leave the entire checked-in roster in place. Add four optional test
slots with a familiar action at the same price and stats. The control adds
the same slots as ordinary copies. Test each new reaction by itself, then
several at once. A second screen varies only which reaction a card hears.
No synthetic action is needed to supply one of the tested events.
"""

import argparse
import copy
from pathlib import Path

import base
from candidates import probe
from observations import pct, rate, read, write
from visitors import listen

ROLES = ("Wizard", "Guardian", "Fodder", "Cursed")
# Listed multipliers are in eighths. Strike itself always gets full power.
PARTS = (
    {
        "wound": ("wound", "near", "ours", 4),
        "hurt": ("hurt", "near", "ours", 4),
        "opposite": ("strikes", "opposite", "theirs", 4),
        "entry": ("lead", "any", "theirs", 3),
        "denied": ("denied", "any", "theirs", 8),
    },
    {
        "block": ("block", "me", "ours", 8),
        "near": ("block", "near", "ours", 8),
        "guard": ("wound", "me", "ours", 4),
        "join": ("inherit", "me", "ours", 4),
    },
    {
        "inherit": ("inherit", "me", "ours", 4),
        "pace": ("strikes", "near", "ours", 4),
        "witness": ("wound", "near", "ours", 4),
        "waiting": ("denied", "near", "ours", 8),
    },
    {
        "lead": ("lead", "any", "theirs", 3),
        "across": ("strikes", "opposite", "theirs", 3),
        "survive": ("wound", "front", "theirs", 3),
        "overrun": ("denied", "any", "theirs", 8),
    },
)
BUNDLES = {
    "double": (None, None, None, None),
    "pass": ("wound", "block", "inherit", "lead"),
    "brisk": ("hurt", "guard", "pace", "lead"),
    "face": ("opposite", "near", "witness", "across"),
    "reserve": ("denied", "join", "waiting", "overrun"),
    "move": ("entry", "join", "inherit", "survive"),
}


def expand(roles, *, additive=True, share=False, scale=1, allow=False):
    c = copy.deepcopy(base.BASE)
    c["law"] = {}
    probe(c, external=True, **{"pass": not allow})
    for j, (name, selection) in enumerate(zip(ROLES, roles, strict=True)):
        old = next(h for h in c["heroes"] if h["name"] == name)
        assert old["tier"] == 2
        if not additive and not selection:
            continue
        h = copy.deepcopy(old) if additive else old
        h["name"] = "slot" + str(20 + j)
        if selection:
            k = "x" + str(20 + j)
            on, who, side, n = PARTS[j][selection]
            tr = listen(on, who, side, num=max(1, int(n * scale)))
            tr["colour"] = c["abilities"][h["ability"]]["colour"]
            if share and j == 1:
                h["side"] = "L"
            h["trigger"] = k
            assert k not in c["triggers"] and h["side"] in tr["sides"]
            c["triggers"][k] = tr
        if additive:
            c["heroes"].append(h)
    return c


def cases():
    cases = {"current": copy.deepcopy(base.BASE)}
    for j, part in enumerate(PARTS):
        for name in part:
            roles = [None] * 4
            roles[j] = name
            cases[name] = expand(roles)
    for k, g in BUNDLES.items():
        cases[k] = expand(g)
        if k != "double":
            cases[k + "-replace"] = expand(g, additive=False)
    cases["brisk-low"] = expand(BUNDLES["brisk"], scale=0.5)
    cases["brisk-share"] = expand(BUNDLES["brisk"], share=True)
    cases["move-loop"] = expand(BUNDLES["move"], allow=True)
    return cases


def stats(c, runs):
    for j, role in enumerate(ROLES):
        k = "x" + str(20 + j)
        if k not in c["triggers"]:
            continue
        used = [
            any(a["trigger"] == k and a["fires"] for b in r["battles"][6:] for a in b["actors"])
            for r in runs
        ]
        on_board = [
            any(a["trigger"] == k for b in r["battles"][6:] for a in b["actors"]) for r in runs
        ]
        early = [
            any(a["trigger"] == k and a["fires"] for b in r["battles"][2:6] for a in b["actors"])
            for r in runs
        ]
        won = [u for r, u in zip(runs, used, strict=True) if r["cleared"]]
        actors = [
            a for r in runs for b in r["battles"][6:] for a in b["actors"] if a["trigger"] == k
        ]
        original = next(h["ability"] for h in c["heroes"] if h["trigger"] == k)
        yield {
            "role": role,
            "trigger": k,
            "event": c["triggers"][k]["hear"]["on"],
            "runs": len(runs),
            "early": rate(early),
            "equipped": rate(on_board),
            "used": rate(used),
            "ifChosen": pct(sum(used), sum(on_board)),
            "clears": len(won),
            "firedOnClear": rate(won),
            "seats": len(actors),
            "fire": rate(bool(a["fires"]) for a in actors),
            "repeat": rate(a["peak"] >= 3 for a in actors),
            "withCard": rate(original in a["abilities"] for a in actors),
        }


def rows(a):
    import json

    for case in sorted(a.src.iterdir()):
        parts = sorted(q.parent for q in case.glob("*/settings.json"))
        if parts:
            c = json.loads((parts[0] / "library.json").read_text())
            for g in [[p] for p in parts] if a.each else [parts]:
                for r in stats(c, list(read(g))):
                    yield {"case": case.name, "block": g[0].name if a.each else "all", **r}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("--each", action="store_true")
    write(rows(p.parse_args()))
