"""Exploratory equal-cost pairs for the real-offer probe. Vary support
breadth and when it is paid for. All changes remain on the simulator branch."""

import copy

from bridge import responses
from entry import variants
from shelves import pair
from visitors import cast, listen


def offers():
    v = {**variants(), **responses()}

    def add(k, t, side, worth, *acts):
        c = copy.deepcopy(v["push-pass3"])
        c["triggers"]["x20"] = t
        c["abilities"]["y21"] = cast(side, worth, *acts)[1]
        for h in c["heroes"]:
            if h["ability"] == "y21":
                h["side"] = side
        v[k] = c

    for n in (1, 2):
        add(f"entry{n}", listen("lead", "any", "theirs", num=8), "R", n, "give marks", "hit")
    for n in (4, 6, 8):
        add(f"on-hit{n}", listen("strikes", "near", num=6), "R", n, "give plague", "!half shield")
    for item in ("shield", "thorns", "hp", "power"):
        add(item + "-watch", listen(item, "any", num=8), "R", 12, "hit", "!half hp")
        add(item + "-throw", listen(item, "any", take=item, num=8), "R", 16, "hit")
        add(
            item + "-swing", listen("strikes", "near", take=item, num=8), "R", 16, "hit", "!half hp"
        )
    for item in ("marks", "plague"):
        add(item + "-watch", listen(item, "any", "theirs", num=8), "R", 7, "hit", "!half hp")
        add(item + "-throw", listen(item, "any", "theirs", item, num=8), "R", 12, "hit")
    add("muster", listen("body", "any", num=6), "L", 7, "give hp", "give thorns")
    add("spend", listen("body", "any", "ours", "hp", 6), "R", 9, "hit")
    add("open", listen("body", "any", "ours", num=6), "R", 7, "hit", "!half shield")
    add("brood", listen("strikes", "near", num=4), "U", 4, "!give body")
    add("death-guard", listen("dies", "near", num=6), "R", 6, "hit", "!half shield")
    add("injured", listen("wound", "near", num=6), "R", 6, "give marks", "!half hp")
    add("spikes", listen("strikes", "near", num=6), "L", 6, "give thorns", "give hp")
    add("healer", listen("wound", "near", num=8), "L", 5, "give hp")
    add("scavenge", listen("dies", "any", "ours", num=3), "R", 4, "hit")
    return v


RETEST = {
    # Degree of front change pressure.
    "less": ("entry2", "adjacent-tox"),
    "least": ("entry1", "adjacent-tox"),
    "bigger": ("push-pass3", "on-hit6"),
    "rival": ("push-pass3", "on-hit8"),
    "balanced": ("entry2", "on-hit6"),
    "rush": ("entry2", "adjacent-rob"),
    # A rare event from your own team vs a frequent one.
    "ward": ("shield-watch", "adjacent-rob"),
    "supply": ("shield-throw", "adjacent-tox"),
    "spend-ward": ("shield-swing", "shield-watch"),
    "injury": ("hp-watch", "adjacent-tox"),
    "cuts": ("thorns-watch", "adjacent-tox"),
    "muscle": ("power-watch", "adjacent-tox"),
    "plague": ("plague-watch", "adjacent-tox"),
    "marks": ("marks-watch", "adjacent-rob"),
    "summon": ("open", "entry2"),
    "twins": ("muster", "adjacent-rob"),
    "drain": ("spend", "entry2"),
    # Two narrower bets, with a third ordinary offer as a possible default.
    "different": ("shield-watch", "thorns-watch"),
    "protection": ("hp-watch", "shield-watch"),
    "infection": ("plague-watch", "marks-watch"),
    "muscle-ward": ("power-watch", "shield-watch"),
    "sacrifice": ("open", "scavenge"),
    "burn": ("plague-watch", "open"),
    "rage": ("power-watch", "marks-watch"),
    # Which event matters when the action is useful in isolation?
    "handoff": ("death-guard", "adjacent-rob"),
    "scar": ("injured", "adjacent-tox"),
    "clash": ("scavenge", "adjacent-tox"),
    "sprout": ("brood", "adjacent-tox"),
    "wall": ("spikes", "adjacent-rob"),
    "recover": ("healer", "adjacent-rob"),
}


def kits():
    v = offers()
    return {k: pair(v[j], v[z]) for k, (j, z) in RETEST.items()}
