"""Experimental, descriptive probes only. Generated units are slots, never new hero names."""

import copy
import json
from pathlib import Path

from field import control, put, starters

# Columns match sorted opening names. Reproduce candidates with the openers example.
NAMES = [
    "Bat",
    "Digger",
    "Fighter",
    "Gaffer",
    "Injector",
    "Keeper",
    "Passer",
    "Physician",
    "Planter",
    "Ritualist",
    "Rose",
    "Sensor",
    "Virus",
]


def rights(c):
    # The translated library pointed the sacrifice shot up, into its own caster.
    for h in c["heroes"]:
        if h["ability"] == "y10":
            h["side"] = "R"
    return c


_profiles = json.loads(Path(__file__).with_name("profiles.json").read_text())
FITS = _profiles["opening"]


def fitted(name):
    c = control()
    if name.startswith("aim"):
        rights(c)
    return starters(c, dict(zip(NAMES, FITS[name], strict=True)))


def openings():
    return {"numbers": control(), "aim": rights(control()), **{k: fitted(k) for k in FITS}}


def suite(name):
    if name == "native":
        from native import cases

        return cases()
    if name in ("single", "orient"):
        import single

        return single.cases() if name == "single" else single.generated()
    if name in ("market", "distribution"):
        from market import cases, repeat

        return cases() if name == "market" else repeat()
    if name in ("authors", "further"):
        from authors import libraries

        return libraries(name == "further")
    if name == "reference":
        import base

        return {"current": copy.deepcopy(base.BASE), "control": control(), "side": verify()["side"]}
    if name == "gain":
        from gain import gain

        return gain()
    if name == "shelf":
        from shelves import shelves

        return shelves()
    if name in ("aiming", "shortlist"):
        from validation import finalists, targeting

        return targeting() if name == "aiming" else finalists()
    if name == "mix":
        from mix import mixture

        return mixture()
    if name == "verify":
        return verify()
    if name == "front":
        from front import selected

        return selected()
    if name == "dials":
        from cross import dials

        return dials()
    if name == "confirm":
        from pressure import confirmations

        return confirmations()
    if name == "balanced":
        return balanced()
    if name == "pipes":
        return pipes()
    if name == "visits":
        import visitors

        return visitors.visits()
    if name == "levers":
        return levers()
    if name == "open":
        return openings()
    raise ValueError(f"Unknown suite {name}")


def probe(c, **changes):
    c["law"].setdefault("probe", {}).update(changes)
    return c


def levers():
    variants = {"numbers": control()}
    for k in (
        "safe",
        "external",
        "defend",
        "deposit",
        "drain",
        "room",
        "alternate",
        "output",
        "require",
        "flat",
    ):
        variants[k] = probe(control(), **{k: True})
    for k in ("front", "near", "behind", "back", "weak"):
        variants["ally-" + k] = probe(control(), ally=k)
    for k in ("front", "opposite", "back", "weak"):
        variants["foe-" + k] = probe(control(), foe=k)
    for n in (3, 6, 10):
        variants[f"min{n}"] = probe(control(), minimum=n)
    for k in ("bank", "skip"):
        c = control()
        for t in ("x0", "x13"):
            c["triggers"][t]["hear"]["every"] = 2
        variants[k] = probe(c, bank=k == "bank")
    variants["frenzy"] = probe(control(), frenzy=3)
    variants["aim"] = rights(control())
    variants["both"] = probe(control(), ally="near", foe="opposite")
    variants["both-wide"] = probe(put(control(), max_abilities=4), ally="near", foe="opposite")
    variants["safe-near"] = probe(rights(control()), safe=True, ally="near")
    variants["safe-near-external"] = probe(rights(control()), safe=True, ally="near", external=True)
    variants["output-near"] = probe(control(), output=True, ally="near")
    variants["drain-near"] = probe(control(), drain=True, ally="near")
    variants["room-near"] = probe(control(), room=True, ally="near")
    for mode in ("near", "behind", "random"):
        c = control()
        for t, d in c["triggers"].items():
            if "hear" in d and d["hear"]["on"] not in ("hurt", "strikes", "dies"):
                d["hear"]["who"] = "any"
        variants["resources-" + mode] = probe(c, ally=mode)
    return variants


# Reproduce with openers AIM.json MAX_HP stats|levels SEED. The last index
# is the magnitude of the negative fairness coefficient. Each row is p,hp,level.
BALANCED = _profiles["balanced"]


def profile(name):
    c = rights(control())
    stats = dict(zip(NAMES, BALANCED[name], strict=True))
    for h in c["heroes"]:
        if h["tier"] == 1:
            h["p"], h["hp"], h["level"] = stats[h["name"]]
    return c


def balanced():
    return {
        "aim": rights(control()),
        "aim-11-4": fitted("aim-11-4"),
        **{name: profile(name) for name in BALANCED},
    }


def route(c, kind):
    # Don't count both a pool and a new deposit in the same activation.
    if kind in ("copy", "gift"):
        c["law"]["pipe"] = False
    if kind in ("safe", "gift", "keep"):
        probe(c, deposit=True)
    if kind == "keep":
        c["law"]["leave"] = 4
    if kind == "defend":
        probe(c, defend=True)
    if kind == "room":
        probe(c, room=True)
    if kind == "rescue":
        probe(c, room=True, deposit=True, defend=True)
    if kind == "witness":
        for d in c["triggers"].values():
            h = d.get("hear", {})
            if h.get("on") in ("power", "shield", "hp", "thorns"):
                h.pop("take", None)
    return c


def pipes():
    cases = {}
    for k in ("pool", "copy", "safe", "gift", "keep", "defend", "room", "rescue", "witness"):
        for aim in ("random", "near"):
            c = probe(rights(control()), safe=True, ally=aim)
            cases[f"{k}-{aim}"] = route(c, k)
            if k in ("pool", "gift", "keep", "rescue"):
                cases[f"{k}-{aim}-4"] = put(copy.deepcopy(c), max_abilities=4)
    return cases


def widen(c, events=("power", "shield", "hp", "thorns")):
    """Widen just the named resource listeners. Event sources never become listeners."""
    for d in c["triggers"].values():
        h = d.get("hear", {})
        if h.get("on") in events:
            h["who"] = "any"
    return c


def verify():
    """Fresh full-search comparisons, including a factorial on the adjusted opening."""

    def standard(**kwargs):
        return probe(profile("9-stats-2371-8"), safe=True, **kwargs)

    cases = {
        "numbers": control(),
        "aim": rights(control()),
        "stats": profile("9-stats-2371-8"),
        "side": standard(),
        "outside": standard(external=True),
        "only-room": standard(room=True),
        "only-latest": standard(deposit=True),
        "full-3": probe(control(), all_moves=True),
        "full-4": probe(put(control(), max_abilities=4), all_moves=True),
    }
    for k, args in [
        ("open", {}),
        ("room", {"room": True}),
        ("latest", {"deposit": True}),
        ("both", {"room": True, "deposit": True}),
    ]:
        cases["wide-" + k] = widen(standard(**args))
        cases["near-" + k] = widen(standard(ally="near", **args))
    cases["near-small"] = standard(ally="near")
    cases["local-both"] = standard(ally="near", room=True, deposit=True)
    cases["near-outside"] = widen(standard(ally="near", room=True, deposit=True, external=True))
    return cases
