"""Fixed-size drafting environment. Four offers per kit change in place.

One existing slot per tier is exchanged. The slot keeps its own power, HP,
level, colour and draw weight. A fifth offer from its colour stays untouched.
This makes common shops possible without increasing a kit's frequency.
"""

import copy

from candidates import probe, profile, rights, widen
from cross import motors
from field import control
from front import leads

COLORS = ("pink", "brown", "red")
SUPPLY = "tax-any-strike-8"
MOTION = "push-mark"
CLEAN = "launder-strike-8"
GROUPS = {
    "original": (None, None, None),
    "supply": (SUPPLY, None, None),
    "clean": (None, CLEAN, None),
    "motion": (None, None, MOTION),
    "supply-clean": (SUPPLY, CLEAN, None),
    "supply-motion": (SUPPLY, None, MOTION),
    "clean-motion": (None, CLEAN, MOTION),
    "trio": (SUPPLY, CLEAN, MOTION),
    "no-offer": ("wait-any-strike-8", CLEAN, MOTION),
    "observe": ("tax-any-keep-8", CLEAN, MOTION),
    "no-push": (SUPPLY, CLEAN, "still-mark"),
    "shift": (SUPPLY, CLEAN, "push-shift"),
    "reduced": (SUPPLY, CLEAN, "push-cost2"),
    "once": (SUPPLY, CLEAN, "push-pass3"),
    "burst": (SUPPLY, CLEAN, "push-lead"),
    "scar": (SUPPLY, "scar", MOTION),
    "thorns": (SUPPLY, "thorns-heal-strike-12", MOTION),
    "guard": ("block-near-strike-8", "scar", "heir-power"),
    "bodies": ("shield-hit-keep-8", "thorns-heal-strike-12", "arrival-both"),
    "instruments": ("block-near-strike-8", "launder-strike-12", "push-pass3"),
    "generic": ("count-1", "any-death", "still-hurt"),
}


def kits():
    return {**motors(), **leads()}


def build(pool, group, adjusted=True):
    """No guest supplies global rules, except the pass-on-kill switch if requested."""
    c = probe(profile("9-stats-2371-8") if adjusted else rights(control()), safe=True)
    for i, (colour, k) in enumerate(zip(COLORS, group, strict=True)):
        if not k:
            continue
        v = pool[k]
        if v["law"]["probe"].get("pass"):
            probe(c, **{"pass": True})
        remap = {}
        for table, tag in (("triggers", "x"), ("abilities", "y")):
            for j in (0, 1):
                old = tag + str(20 + j)
                new = tag + str(18 + i * 2 + j)
                item = copy.deepcopy(v[table][old])
                item["colour"] = colour
                assert new not in c[table]
                c[table][new] = item
                remap[old] = new
        for source in v["heroes"][-4:]:
            h = next(
                h
                for h in c["heroes"]
                if h["tier"] == source["tier"] and c["abilities"][h["ability"]]["colour"] == colour
            )
            h.update(
                name=f"slot-{colour}-{h['tier']}",
                ability=remap[source["ability"]],
                trigger=remap.get(source["trigger"], source["trigger"]),
                side=source["side"],
            )
    # Dead definitions would make coverage look worse, despite being unobtainable.
    for field in ("trigger", "ability"):
        table = "triggers" if field == "trigger" else "abilities"
        valid = {h[field] for h in c["heroes"]}
        c[table] = {k: v for k, v in c[table].items() if k in valid or k in ("strike", "start")}
    return c


def mixture():
    pool = kits()
    cases = {k: build(pool, group) for k, group in GROUPS.items()}
    for k in ("original", "trio", "scar", "guard", "bodies", "instruments", "generic"):
        cases[k + "-plain"] = build(pool, GROUPS[k], False)
        c = probe(build(pool, GROUPS[k]), room=True, deposit=True, ally="near", external=True)
        cases[k + "-route"] = widen(c)
    cases["trio-blind"] = probe(build(pool, GROUPS["trio"]), no_links=True)
    return cases
