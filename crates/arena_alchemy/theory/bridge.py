"""Which cards would change the next purchase in multiple ways?

The two fixed development towers are used to find candidates. The final short
list receives new seeds, helpers and independently grown enemies.
"""

import argparse
import copy
from pathlib import Path

from candidates import probe
from cross import SUPPLIERS, motors
from front import leads
from observations import write
from pressure import evaluate, tune
from visitors import cast, listen


def responses():
    v = {**motors(), **leads()}
    choices = {}
    for name in (
        "push-cost2",
        "push-pass2",
        "push-pass3",
        "push-mark",
        "push-poison",
        "push-shift",
        "push-inherit",
        "tax-any-strike-8",
        "near-death",
        "heir-power",
        "scar",
        "launder-strike-12",
        "block-near-strike-12",
        "heal-hp-strike-12",
        "shield-hit-keep-12",
        "thorns-heal-strike-16",
    ):
        choices[name] = v[name]
    choices["push-mark-pass"] = probe(copy.deepcopy(v["push-mark"]), **{"pass": True})

    def add(key, tr, side, amount, *acts):
        c = copy.deepcopy(v["still-shift"])
        c["triggers"]["x20"] = tr
        c["abilities"]["y21"] = cast(side, amount, *acts)[1]
        for h in c["heroes"]:
            if h["ability"] == "y21":
                h["side"] = side
        choices[key] = c

    # Same reaction, different directions. Spend a common event on setup or
    # position. Compare activation with and without requiring a second piece.
    enemy = listen("hurt", "front", "theirs", num=3)
    front = listen("lead", "any", "theirs", num=6)
    own = listen("lead", "me", num=6)
    neighbour = listen("strikes", "near", num=6)
    lost = listen("dies", "near", num=6)
    their_fall = listen("dies", "any", "theirs", num=6)
    wound = listen("wound", "near", num=6)
    for k, t in [("hurt", enemy), ("front", front), ("adjacent", neighbour), ("death", lost)]:
        add(k + "-rob", t, "R", 5, "take", "hit")
        add(k + "-tox", t, "R", 5, "give plague", "!half shield")
        add(k + "-grow", t, "U", 6, "!give power", "!half hp")
        add(k + "-mark", t, "R", 6, "give marks", "!half shield")
    for k, t in [
        ("new", own),
        ("adjacent", neighbour),
        ("death", lost),
        ("wounded", wound),
        ("foe-fell", their_fall),
    ]:
        add(k + "-call", t, "U", 6, "!give body")
        add(k + "-thorn", t, "U", 6, "!give thorns", "!half hp")
        add(k + "-sustain", t, "R", 5, "hit", "!give hp")
    for k, t in [("near", lost), ("any", listen("dies", "any", num=5)), ("new", own)]:
        add(k + "-next", t, "R", 4, "give marks", "hit")
    for k, t in [("rearguard", neighbour), ("counter", wound), ("opening", lost)]:
        add(k + "-step", t, "R", 7, "hit", "!advance")
        add(k + "-swap", t, "L", 8, "give shield", "retreat")
    for k, t in [
        ("guard", listen("hurt", "near", num=6)),
        ("wound", wound),
        ("when-strike", neighbour),
    ]:
        add(k + "-debt", t, "L", 7, "give power", "half plague")
        add(k + "-riposte", t, "R", 6, "hit", "!give shield")
    for k, t in [
        ("mine", listen("wound", "me", num=6)),
        ("body", listen("body", "any", "ours", num=6)),
    ]:
        add(k + "-mark", t, "R", 6, "give marks", "hit")
    # Removing a hostile resource is the *bonus* on a reliable hit.
    for k, t in [("fall", lost), ("forward", front), ("wound", wound), ("cross", neighbour)]:
        add(k + "-cash", t, "R", 6, "take shield", "hit")
    choices["pass-rob"] = probe(copy.deepcopy(choices["front-rob"]), **{"pass": True})
    choices["pass-cash"] = probe(copy.deepcopy(choices["forward-cash"]), **{"pass": True})
    choices["pass-toxic"] = probe(copy.deepcopy(choices["front-tox"]), **{"pass": True})
    choices["enemy-small"] = tune(v["still-hurt"], worth=3)
    return choices


def select(c, first):
    c = copy.deepcopy(c)
    c["heroes"][-4] = copy.deepcopy(first["heroes"][-4])
    c["abilities"]["y20"] = copy.deepcopy(first["abilities"]["y20"])
    return c


def cases(only=None):
    v = motors()
    # The extras on this template don't enter the early probe.
    sources = dict(SUPPLIERS, clean="launder-strike-12", plain="loan-clean")
    options = responses()
    return {
        f"{a}_{b}": select(c, v[producer])
        for b, c in options.items()
        if not only or b in only
        for a, producer in sources.items()
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--n", type=int, default=80)
    p.add_argument("--seed", type=int, default=138000000)
    p.add_argument("--only", nargs="+")
    p.add_argument("--reverse", action="store_true")
    a = p.parse_args()
    v = cases(a.only)
    write(evaluate(a.out, "b-" + k, c, a.n, a.seed, a.reverse) for k, c in v.items())
