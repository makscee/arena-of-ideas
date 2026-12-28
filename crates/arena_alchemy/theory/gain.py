"""Where does a relay start multiplying? Change either the room, the input
or the product of listener and gift. No trigger loss or branch splitting."""

import copy

from candidates import probe, profile, widen


def same_event(c, tag):
    """The original x2 listener reads Shield at 21/8 and y2 grants it at
    9/8. Multiplying the two gives 189/64 before rounding and node levels.
    The second column handles power (5/8) and overheal (8/8) separately.
    """
    t = c["triggers"]
    y = c["abilities"]
    if tag in ("ally", "both", "cycle", "mild", "safe", "flat"):
        t["x2"]["mult"] = [7, 8]
    if tag in ("both", "cycle", "mild", "safe", "flat"):
        t["x3"]["mult"] = [7, 8]
    if tag == "unit":
        y["y2"]["worth"] = [8, 8]
        for k in ("x2", "x3"):
            t[k]["mult"] = [8, 8]
    if tag in ("cycle", "mild", "safe", "flat"):
        t["x14"]["mult"] = [12, 8]
        t["x8"]["mult"] = [8, 8]
    if tag == "flat":
        for tr in t.values():
            if "hear" in tr:
                tr["mult"] = [min(tr["mult"][0], 8), 8]
        for d in y.values():
            d["worth"] = [min(d["worth"][0], 8), 8]
    if tag == "safe":
        for k in ("x2", "x3", "x14", "x8", "x12", "x6"):
            t[k]["mult"] = [6, 8]
    if tag == "mild":
        for k in ("x2", "x3", "x14", "x8"):
            t[k]["mult"][0] += 2
    if tag == "level":
        # An alternative using only stats already exposed to a content maker.
        # Bring the card's ordinary conversion down and its own level up.
        y["y2"]["worth"] = [3, 8]
        for h in c["heroes"]:
            if h["ability"] == "y2" and h["tier"] > 1:
                h["level"] *= 2
    if tag == "repeat":
        c["reaction"] = "half"
    return c


def base(kind):
    c = probe(profile("9-stats-2371-8"), safe=True)
    if kind == "plain":
        return c
    if kind not in ("narrow", "local"):
        widen(c)
    if kind != "random":
        probe(c, ally="near")
    if kind not in ("bare", "local"):
        probe(c, room=True)
    if kind not in ("pool", "bare"):
        probe(c, deposit=True)
    if kind in ("outside", "narrow", "random", "local"):
        probe(c, external=True)
    return c


def gain():
    trials = {}
    for k in ("plain", "pool", "both", "outside", "bare", "narrow", "random", "local"):
        levels = ["stock", "both", "cycle"]
        if k in ("outside", "both"):
            levels.extend(["ally", "unit", "mild", "safe", "flat", "repeat", "level"])
        for j in levels:
            trials[k + "-" + j] = same_event(base(k), j)
    for k in ("pool", "both", "outside"):
        for j in ("cycle", "both"):
            c = copy.deepcopy(trials[k + "-" + j])
            c["reaction"] = "half"
            trials[k + "-" + j + "-half"] = c
    return trials
