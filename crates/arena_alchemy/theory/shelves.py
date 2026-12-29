"""Fresh shops with openers chosen exclusively on the individual duel matrix.

All offers on this shelf use the same common library. Turn on the proposed
resource rules separately. Test the new starter, the listener and a rival
listener in actual random shops, without assuming later offers exist.
"""

import copy

from bridge import responses
from candidates import probe, profile, widen
from entry import branches, comparisons
from visitors import cast


def route(c):
    return widen(probe(c, room=True, deposit=True, ally="near", external=True))


def stats(c):
    base = profile("9-stats-2371-8")["heroes"]
    assert [h["name"] for h in c["heroes"][:-4]] == [h["name"] for h in base]
    c["heroes"][:-4] = base
    return c


def pair(read, own, action=None):
    """Two competing second offers. Both can follow the same first card.
    Keep the total number and tier of the four offers identical between controls.
    """
    branch = copy.deepcopy(read)
    branch["triggers"]["x21"] = copy.deepcopy(own["triggers"]["x20"])
    branch["abilities"]["y22"] = copy.deepcopy(
        own["abilities"]["y21"] if action is None else action
    )
    h = copy.deepcopy(own["heroes"][-3])
    h.update(name="slot3", ability="y22", trigger="x21")
    branch["heroes"][-2] = h
    return branch


def shelves():
    v = comparisons()
    q = responses()
    cases = {}
    for k, kind in {
        "take": "tax-any-strike-8",
        "observe": "tax-any-keep-8",
        "wait": "tax-any-strike-8-no-gift",
        "wait-observe": "tax-any-keep-8-no-gift",
        "share": "both-4_read",
        "share-own": "both-4_own",
        "share-any": "both-4_either",
        "share-take": "both-4_take",
        "share-block": "both-4_soak",
        "share-local": "both-4_own-even",
        "only-own": "both-4_own-no-gift",
        "clean": "launder-strike-12",
        "thorn": "thorns-heal-strike-16",
        "blocked": "block-near-strike-12",
        "push": "push-mark",
        "shift": "push-shift",
    }.items():
        cases[k] = copy.deepcopy(v[kind])
    cases["push-pass"] = probe(copy.deepcopy(cases["push"]), **{"pass": True})
    for k, r in (
        ("rob", "adjacent-rob"),
        ("toxin", "adjacent-tox"),
        ("next", "push-pass3"),
        ("hear", "push-mark-pass"),
        ("wound", "wounded-thorn"),
    ):
        c = copy.deepcopy(q[r])
        c["heroes"][-4] = copy.deepcopy(cases["push"]["heroes"][-4])
        c["abilities"]["y20"] = copy.deepcopy(cases["push"]["abilities"]["y20"])
        cases["move-" + k] = c
    # Compare offering two distinct hooks, a duplicate, and an event on either
    # team. A slot on tier three becomes an equal tier-two option in every arm.
    a, b = cases["share"], cases["share-own"]
    dual = {
        "two-routes": pair(a, b),
        "two-a": pair(a, a),
        "two-b": pair(b, b),
        "two-any": pair(cases["share-any"], cases["share-any"]),
        "two-rob": pair(a, q["adjacent-rob"]),
        "two-toxic": pair(a, q["adjacent-tox"]),
        "two-block": pair(a, cases["share-block"]),
        "two-clean": pair(cases["clean"], q["adjacent-tox"]),
        "two-cost": pair(cases["observe"], q["adjacent-rob"]),
        "two-step": pair(cases["push-pass"], q["adjacent-rob"]),
        "two-guard": pair(a, b, cast("R", 8, "give marks", "!half hp")[1]),
    }
    dual.update({k: c for k, c in branches().items() if k.startswith("fork-")})
    cases.update(dual)
    # This duplicate is an internal check on selecting a kit by its effect.
    assert cases.pop("move-hear") == cases["push-pass"]
    cases = {k: stats(c) for k, c in cases.items()}
    for k in (
        "take",
        "observe",
        "share",
        "share-own",
        "share-any",
        "clean",
        "push-pass",
        "two-routes",
        "two-rob",
        "two-guard",
        "two-clean",
        "two-step",
        "two-toxic",
    ):
        cases[k + "-route"] = route(copy.deepcopy(cases[k]))
    return cases
