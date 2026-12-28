"""Neon's fourth pass. The stock and proposed alternatives use the same
four visible ordinary heroes, complementary supplies and the same shop price.
These are experiments, not names or approved changes to existing units.
"""

import copy

from bridge import responses
from candidates import probe
from shelves import pair
from visitors import cast, listen


def offers():
    base = responses()["adjacent-rob"]
    v = {}

    def add(key, tr, num, *effects):
        c = copy.deepcopy(base)
        c["triggers"]["x20"] = tr
        c["abilities"]["y21"] = cast("R", num, *effects)[1]
        v[key] = c

    for n in (8, 12, 16, 20, 24):
        add(f"burn{n}", listen("strikes", "any", "ours", "hp", 8), n, "hit", "!give power")
        add(f"pop{n}", listen("hurt", "front", "theirs", "plague", 8), n, "hit", "!give shield")
        add(
            f"delayed{n}",
            listen("strikes", "front", "theirs", "plague", 8),
            n,
            "hit",
            "!give shield",
        )
        add(f"grow{n}", listen("hp", "any", "ours", num=8), n, "hit", "!give power")
        add(f"sick{n}", listen("plague", "any", "theirs", num=8), n, "hit", "!give shield")
    for n in range(3, 13):
        add(f"guard{n}", listen("wound", "near", num=6), n, "hit", "!advance")
        add(f"guard-all{n}", listen("hurt", "near", num=6), n, "hit", "!advance")
        add(f"eat{n}", listen("strikes", "near", num=4), n, "take body", "hit")
        add(f"spent{n}", listen("strikes", "near", num=2), n, "late")
        add(f"left{n}", listen("strikes", "near", num=2), n, "lean")
        add(f"spent-on-hit{n}", listen("hurt", "front", "theirs", num=2), n, "late")
    return v


CASES = {
    # A Strike spends added HP. The other follower consumes enemy Plague
    # after damage, before the end of turn tick. Move timing as a control.
    "cross": ("burn12", "pop12"),
    "timing": ("burn12", "delayed12"),
    "immediate": ("grow12", "sick12"),
    "cheap": ("burn8", "pop8"),
    "big": ("burn16", "pop16"),
    "larger": ("burn20", "pop20"),
    "extra": ("burn24", "pop24"),
    "heavy": ("burn12", "pop20"),
    "late": ("burn16", "delayed16"),
    "now": ("grow8", "sick8"),
    # Opposite uses of the same queue.
    "cost": ("left5", "spent8"),
    "price": ("left5", "spent9"),
    "timed": ("left5", "spent7"),
    "equal": ("left6", "spent6"),
    "ratio": ("left6", "spent9"),
    "end": ("left6", "spent10"),
    "after": ("left5", "spent-on-hit8"),
    "after-low": ("left5", "spent-on-hit6"),
    # Move ahead to cover a wound or give up a body for a shot?
    "bodies": ("guard7", "eat6"),
    "weak": ("guard7", "eat5"),
    "strong": ("guard9", "eat6"),
    "lean": ("guard6", "eat5"),
    "both": ("guard-all7", "eat6"),
    "both-big": ("guard-all10", "eat6"),
    "both-small": ("guard-all8", "eat5"),
}


def kits():
    choices = offers()
    data = {name: pair(choices[a], choices[b]) for name, (a, b) in CASES.items()}
    for k in ("cross", "timing", "big", "immediate", "now", "bodies", "cost"):
        data[k + "-aim"] = probe(copy.deepcopy(data[k]), ally="near")
    return data
