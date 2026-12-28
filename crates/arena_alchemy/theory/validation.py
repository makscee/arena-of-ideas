"""Fresh hidden towers for promising positional and resource changes."""

import copy

from bridge import responses
from candidates import probe, profile, widen
from cross import dials, flexibility, motors
from front import leads


def targeting():
    basic = dials()
    cases = {
        k: basic[k]
        for k in (
            "usual",
            "aim",
            "neighbour",
            "opposite",
            "usual-choice",
            "aim-choice",
            "aim-shield",
        )
    }
    for name in ("usual", "neighbour", "opposite", "aim"):
        c = probe(profile("9-stats-2371-8"), **basic[name]["law"]["probe"])
        cases[name + "-stats"] = c
        cases[name + "-stats-choice"] = flexibility(copy.deepcopy(c), [0, 2, 5, 8, 14])
    for name in ("usual", "aim"):
        c = probe(copy.deepcopy(cases[name + "-stats"]), room=True, deposit=True, external=True)
        cases[name + "-guard"] = c
        cases[name + "-guard-open"] = widen(copy.deepcopy(c))
        cases[name + "-guard-choice"] = flexibility(copy.deepcopy(c), [0, 2, 5, 8, 14])
    return cases


def finalists():
    v = {**motors(), **leads(), **responses()}
    return {
        k: v[k]
        for k in (
            "push-mark",
            "push-mark-pass",
            "push-pass3",
            "push-cost3",
            "push-lead",
            "push-cost2",
            "push-poison",
            "still-mark",
            "push-shift",
            "poison-front",
            "launder-strike-12",
            "launder-keep-12",
            "block-near-strike-12",
            "shield-hit-keep-12",
            "thorns-heal-strike-16",
            "tax-any-strike-8",
            "tax-any-keep-8",
            "wait-any-strike-8",
        )
    }
