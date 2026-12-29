"""Mechanic probes in the spare colour. These slot labels are not new Arena characters.

All cases add four offers at fixed tiers. A pilot is deliberately allowed to fail.
The offer, its ability surviving a fusion, and its own listener firing are distinct.
"""

import copy

from candidates import probe, rights
from dream import TIER, act
from field import control


def listen(on, who="near", side="ours", take=None, num=6, every=1):
    hear = {"on": on, "who": who, "whose": side, "every": every}
    if take:
        hear["take"] = take
    right = "front" if side == "ours" else "that-enemy"
    left = "ally"
    if on in ("hurt", "block", "wound", "dies", "strikes", "inherit") and side == "ours":
        right = "that-enemy"
    if on in ("power", "shield", "hp", "thorns", "body", "mend", "shift") and side == "ours":
        left = "that-ally"
    return {
        "name": f"{side} {who} {on}",
        "line": "Test this event",
        "source": None,
        "where": "any",
        "colour": "grey",
        "sides": {"U": "self", "R": right, "L": left},
        "mult": [num, 8],
        "hear": hear,
    }


def cast(side, amount, *verbs):
    # ! on a verb means affect the actor, even when the ability points elsewhere.
    # "half" affects only this part. The other actions keep the full input.
    acts = []
    for phrase in verbs:
        parts = phrase.strip("!").split()
        verb = parts[0]
        if verb == "half":
            verb = "givehalf"
        acts.append(act(verb, parts[1] if len(parts) > 1 else None, phrase.startswith("!")))
    likes = {"U": "any", "L": "us", "R": "foe"}[side]
    sides = {"U": "same", "R": "enemy", "L": "ally"}
    if likes == "foe":
        sides.pop("L")
    return side, {
        "name": " + ".join(verbs),
        "line": "Test this action",
        "colour": "grey",
        "likes": likes,
        "sides": sides,
        "acts": acts,
        "worth": [amount, 8],
    }


def invite(c, core, other, first, payoff, start="start"):
    c = copy.deepcopy(c)
    for i, trigger in enumerate([core, other]):
        c["triggers"][f"x{20 + i}"] = copy.deepcopy(trigger)
    for i, (_, a) in enumerate([first, payoff]):
        c["abilities"][f"y{20 + i}"] = copy.deepcopy(a)
    for tier, (t, j) in enumerate(((start, 0), ("x20", 1), ("x21", 0), ("x20", 1)), 1):
        p, hp, level = TIER[tier]
        if tier == 1:
            hp = 7
        side = [first, payoff][j][0]
        if side not in c["triggers"][t]["sides"]:
            side = "U"
        c["heroes"].append(
            {
                "name": f"slot{tier}",
                "p": p,
                "hp": hp,
                "tier": tier,
                "trigger": t,
                "side": side,
                "level": level,
                "ability": f"y{j + 20}",
            }
        )
    return c


def visits(base=None):
    if base is None:
        base = probe(rights(control()), safe=True)
    cases = {"none": base}

    def add(name, *args, **kwargs):
        cases[name] = invite(base, *args, **kwargs)

    hurt = listen("hurt", num=4)
    fall = listen("dies", num=5)
    swing = listen("strikes", "near", num=4)
    facing = listen("strikes", "opposite", "theirs", num=4)
    injured = listen("wound", "me", num=4)
    struck = listen("hurt", "me", num=4)
    enemy = listen("hurt", "front", "theirs", num=3)
    shield = cast("L", 8, "give shield")
    own = cast("U", 8, "!give shield")
    bolt = cast("R", 5, "hit")
    poison = cast("R", 4, "give plague")
    barrier = listen("shield", take="shield", num=8)
    power = listen("power", take="power", num=8)
    thorns = listen("thorns", take="thorns", num=8)

    # Matched ability-only and enemy-dependent contrasts.
    add("ordinary", hurt, swing, own, bolt)
    add("shield-hit", barrier, swing, own, bolt)
    add("shield-power", barrier, swing, own, cast("L", 5, "give power"))
    add("shield-thorns", barrier, swing, own, cast("L", 5, "give thorns"))
    add("thorns-heal", thorns, hurt, cast("U", 6, "!give thorns"), cast("L", 7, "give hp"))
    add("power-shield", power, fall, cast("U", 6, "!give power"), shield)
    add(
        "heal-mark",
        listen("hp", take="hp", num=8),
        hurt,
        cast("L", 7, "give hp"),
        cast("R", 7, "give marks"),
    )
    # Loan and its controls. Equal positive effects with a cost on the recipient.
    for name, debt in [("clean", ()), ("plague", ("half plague",)), ("marks", ("half marks",))]:
        add("loan-" + name, power, fall, cast("L", 8, "give power", *debt), bolt)
    add(
        "launder",
        listen("plague", "near", "ours", "plague", 8),
        fall,
        cast("L", 8, "give power", "half plague"),
        bolt,
    )
    add("shield-debt", barrier, fall, cast("L", 10, "give shield", "half plague"), bolt)
    # Can you supply the thing that a hostile reaction needs?
    for pos in ("front", "any", "opposite"):
        tax = listen("shield", pos, "theirs", "shield", 8)
        add("tax-" + pos, tax, facing, cast("R", 8, "half shield", "give marks"), bolt)
        add("wait-" + pos, tax, facing, cast("R", 8, "give marks"), bolt)
    add(
        "bait-power",
        listen("power", "front", "theirs", "power", 8),
        facing,
        cast("R", 5, "half power", "give plague"),
        bolt,
    )
    add(
        "bait-block",
        listen("block", "any", "theirs", num=8),
        facing,
        cast("R", 8, "half shield", "give marks"),
        bolt,
    )
    # The same damage can be heard before or after Shield. Overheal is separate.
    for event in ("hurt", "wound", "block"):
        for pos in ("near", "me"):
            add(f"{event}-{pos}", listen(event, pos, num=5), swing, own, bolt)
    for event in ("mend", "hp"):
        add("heal-" + event, listen(event, num=8), hurt, cast("L", 7, "give hp"), bolt)
    add(
        "scar",
        injured,
        swing,
        cast("U", 5, "!give thorns"),
        cast("U", 4, "!give power", "!give hp"),
    )
    add(
        "heal-injury",
        listen("wound", num=6),
        struck,
        cast("L", 6, "give hp"),
        cast("R", 4, "hit", "!give hp"),
    )
    # The new front, regardless of how its predecessor died. Works with or without summons.
    for source, tr in [
        ("heir", listen("inherit", "me", num=6)),
        ("near-death", fall),
        ("any-death", listen("dies", "any", num=5)),
    ]:
        add(source, tr, hurt, cast("U", 7, "!give body"), cast("R", 5, "hit", "!give shield"))
    add(
        "heir-power",
        listen("inherit", "me", num=8),
        struck,
        own,
        cast("U", 6, "!give power", "!half shield"),
    )
    add(
        "heir-plague",
        listen("inherit", "me", num=7),
        swing,
        poison,
        cast("R", 4, "give plague", "!give hp"),
    )
    # Shift is explicit. Merely making room for a summon is silent.
    for tag, move in [("push", ("retreat",)), ("still", ())]:
        add(
            tag + "-shift",
            listen("shift", "any", "theirs", num=8),
            facing,
            cast("R", 6, "hit", *move),
            cast("R", 6, "give marks", "hit"),
            "strike",
        )
        add(
            tag + "-hurt",
            enemy,
            facing,
            cast("R", 6, "hit", *move),
            cast("R", 6, "give marks", "hit"),
            "strike",
        )
    add(
        "relief",
        injured,
        fall,
        cast("U", 6, "!give thorns"),
        cast("U", 7, "!give shield", "!retreat"),
    )
    add("relief-still", injured, fall, cast("U", 6, "!give thorns"), own)
    add(
        "rotate",
        listen("shift", "near", num=8),
        struck,
        cast("U", 6, "!give shield", "!retreat"),
        cast("R", 6, "hit", "!advance"),
        "strike",
    )
    add("rescue", listen("shift", "me", num=8), hurt, cast("L", 7, "give shield", "retreat"), bolt)
    add("leap", listen("shift", "near", num=8), hurt, cast("U", 6, "!advance", "!give power"), bolt)
    # Delayed compensation always pays from the next turn's ten actions.
    for verb in ("hit", "lean", "late"):
        add("tempo-" + verb, hurt, swing, own, cast("R", 5, verb))
        add("missed-" + verb, listen("denied", "any", num=12), swing, own, cast("R", 5, verb))
    # Frequency without resource accumulation, same activation rate, bank or skip.
    for k in (1, 2, 3):
        add(f"count-{k}", listen("hurt", "front", "theirs", num=5, every=k), swing, own, bolt)
        if k > 1:
            cases[f"bank-{k}"] = probe(copy.deepcopy(cases[f"count-{k}"]), bank=True)
    # New bodies provide a renewable supply. HP and power are mutually distinct.
    for t in (None, "hp", "power"):
        add(
            "arrival-" + (t or "copy"),
            listen("body", "any", "ours", t, 6),
            fall,
            cast("U", 6, "!give body"),
            bolt,
            "strike",
        )
    add(
        "arrival-both",
        listen("body", "any", "both", "hp", 8),
        fall,
        cast("U", 6, "!give body"),
        cast("R", 4, "hit", "!give hp"),
        "strike",
    )
    add(
        "grave-shield",
        fall,
        hurt,
        cast("U", 7, "!give body"),
        cast("L", 6, "take body", "give shield"),
    )
    add(
        "steal-best",
        facing,
        enemy,
        cast("R", 5, "take", "hit"),
        cast("R", 5, "take", "!give shield"),
    )
    return cases
