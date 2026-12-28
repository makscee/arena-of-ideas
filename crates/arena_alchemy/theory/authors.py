"""Would a small checklist help authors outside our hand-picked library?

Use the original random House generator. A library keeps every slot, tier,
body, level, colour, two actions and four trigger roles. We can reorder the
roles, make the resource usable, or change its reach. No rerolling seeds.
"""

import argparse
from collections import Counter
from pathlib import Path

import dream
from candidates import probe
from observations import rate, read, write

NEW = tuple(3731 + 137 * i for i in range(12))
FRESH = tuple(7013 + 193 * i for i in range(8))


def arrange(c):
    """Put Start or Strike on the first producer. Give the first T2 the
    resource trigger. Preserve all four triggers, two actions and the draw.
    """
    for i in range(0, len(c["heroes"]), 4):
        h = c["heroes"][i : i + 4]
        j = next(k for k, u in enumerate(h) if u["tier"] == 2)
        s = next(k for k, u in enumerate(h) if u["trigger"] in ("start", "strike"))
        h[0]["trigger"], h[s]["trigger"] = h[s]["trigger"], h[0]["trigger"]
        s = next(k for k, u in enumerate(h) if u["trigger"] == "x" + str(i // 2))
        h[j]["trigger"], h[s]["trigger"] = h[s]["trigger"], h[j]["trigger"]
        if j == 2:
            for field in ("ability", "side"):
                h[1][field], h[j][field] = h[j][field], h[1][field]
        # Reapply the same direction rule as the generator. Strike has no
        # left port and uses Up for an ally-facing action.
        for u in h:
            likes = c["abilities"][u["ability"]]["likes"]
            sides = c["triggers"][u["trigger"]]["sides"]
            u["side"] = {"us": "L" if "L" in sides else "U", "foe": "R", "any": "U"}[likes]
    return c


def align(c, reach="near", side=True, spend=True):
    """Resource triggers in the four-card kit can actually hear its producer.
    Don't ask for an unrelated resource when the event occurs.
    """
    for i in range(0, len(c["heroes"]), 4):
        key = "x" + str(i // 2)
        d = c["triggers"][key]
        h = d["hear"]
        event = h["on"]
        friendly = event in dream.GOOD
        theirs = "ours" if friendly else "theirs"
        who = reach if friendly and event != "body" else "any"
        if not side:
            theirs, who = h["whose"], h["who"]
        thing = h.get("take")
        if spend and event != "body":
            thing = event
        c["triggers"][key] = dream.trigger(None, event, who, theirs, thing, d["colour"])
    return c


def case(seed, variant):
    c = probe(dream.dream(seed, []), safe=True)
    if variant in (
        "order",
        "kit",
        "near",
        "wide",
        "route",
        "room",
        "open",
        "aim",
        "source",
        "take",
    ):
        arrange(c)
    if variant in (
        "linked",
        "kit",
        "near",
        "wide",
        "route",
        "room",
        "open",
        "aim",
        "source",
        "take",
    ):
        align(
            c,
            "near" if variant in ("linked", "kit", "near", "source") else "any",
            side=variant != "take",
            spend=variant != "source",
        )
    if variant in ("aim", "near", "route", "open"):
        probe(c, ally="near")
    if variant in ("near", "route", "room", "open"):
        probe(c, room=True, deposit=True, external=True)
    if variant == "open":
        for d in c["triggers"].values():
            if "hear" in d:
                d["hear"]["who"] = "any"
    return c


def libraries(second=False):
    variants = (
        "base",
        "order",
        "linked",
        "kit",
        "source",
        "take",
        "wide",
        "aim",
        "near",
        "room",
        "route",
        "open",
    )
    if second:
        variants = ("base", "kit", "wide", "route", "open")
    return {f"{i}-{k}": case(i, k) for i in (FRESH if second else NEW) for k in variants}


def counts(paths):
    import json

    c = json.loads((paths[0] / "library.json").read_text())
    homes = {h["name"]: h for h in c["heroes"]}
    main = {f"x{2 * i}" for i in range(len(homes) // 4)}
    fired = Counter()
    touches = Counter()
    both = Counter()
    usable = Counter()
    useful = Counter()
    early = []
    first = []
    late = []
    total = 0
    for run in read(paths):
        total += 1
        b = run["battles"][0]
        u = b["actors"][0]
        first.append(bool(u["fires"]))
        for fight in run["battles"][2:6]:
            early.append(any(a["trigger"] in main and a["fires"] for a in fight["actors"]))
        late_team = set()
        cross = set()
        for b in run["battles"][6:]:
            for a in b["actors"]:
                key = a["trigger"]
                useful.update(a["useful"])
                if key not in main:
                    continue
                touches[key] += 1
                fired[key] += bool(a["fires"])
                if a["fires"]:
                    late_team.add(key)
                    for x in a["links"]:
                        if c["abilities"][x]["colour"] != c["triggers"][key]["colour"]:
                            cross.add(key)
        usable.update(late_team)
        both.update(cross)
        if len(run["battles"]) >= 7:
            late.append(bool(late_team))
    return {
        "runs": total,
        "firstActive": rate(first),
        "mid": rate(early),
        "late": rate(late),
        "reached": len(late),
        "fired": sum(bool(fired[k]) for k in main),
        "field": sum(touches.values()),
        "reactions": sum(fired.values()),
        "tenTeams": sum(usable[k] >= 10 for k in main),
        "threeTeams": sum(usable[k] >= 3 for k in main),
        "otherColour": sum(both[k] >= 3 for k in main),
        "abilities": len(useful),
    }


def rows(out):
    for p in sorted(out.iterdir()):
        parts = sorted(q.parent for q in p.glob("*/settings.json"))
        if parts:
            yield {"case": p.name, **counts(parts)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    write(rows(p.parse_args().out))
