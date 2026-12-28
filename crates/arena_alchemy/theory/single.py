"""One-node moves are legal. How much does leaving them out of search cost?

Keep the original bot and contents as a control, then allow looking at
one-node arrow changes on the usual side or either side. A fourth arm
changes only the initial direction of friendly tier-one gifts. Generated
checks use the same eight libraries as the full authoring replication.
"""

import argparse
import copy
import json
from pathlib import Path

import authors
import base
import gain
import shelves
from candidates import probe
from mix import mixture
from observations import pct, rate, read, write


def aim(c):
    for h in c["heroes"]:
        if h["tier"] != 1 or h["side"] != "L":
            continue
        d = c["abilities"][h["ability"]]
        if not any(
            a["verb"] == "give"
            and a.get("thing") in {"power", "shield", "hp", "thorns"}
            and not a.get("me")
            for a in d["acts"]
        ):
            continue
        # The opening purchase is alone. Ally on its own and Up both
        # target the holder, with the same stats, nodes and level.
        assert c["triggers"][h["trigger"]]["sides"]["U"] == "self"
        h["side"] = "U"
    return c


def cases():
    sources = {
        "base": gain.gain()["plain-stock"],
        "relay": gain.gain()["outside-cycle"],
        "trio": mixture()["trio-route"],
        "share": shelves.shelves()["two-routes"],
        "current": copy.deepcopy(base.BASE),
    }
    result = {}
    for k, c in sources.items():
        c.setdefault("law", {})
        for mode in ("record", "usual", "free"):
            result[k + "-" + mode] = probe(copy.deepcopy(c), single=mode)
        if k != "current":
            result[k + "-self"] = probe(aim(copy.deepcopy(c)), single="record")
    return result


def offer(c):
    # A pure Take with no material to take cannot be the first payoff.
    # Swap it with an existing higher slot of the same colour. Keep both
    # effects, all stats and trigger identities in the same four-card kit.
    for i in range(0, len(c["heroes"]), 4):
        h = c["heroes"][i : i + 4]
        for j, t in enumerate(h):
            if t["trigger"] != f"x{i // 2}":
                continue
            acts = c["abilities"][t["ability"]]["acts"]
            if len(acts) != 1 or acts[0]["verb"] != "take":
                continue
            later = next((v for v in h[j + 1 :] if v["ability"] == f"y{i // 2}"), None)
            # One two-starter House has its two producing cards at tier 1.
            # Moving the cost there would make the opening worse. Leave it
            # untouched and count the gap in the outcome.
            if later is None:
                continue
            t["ability"], later["ability"] = later["ability"], t["ability"]
            for u in (t, later):
                sides = c["triggers"][u["trigger"]]["sides"]
                likes = c["abilities"][u["ability"]]["likes"]
                u["side"] = {"us": "L" if "L" in sides else "U", "foe": "R", "any": "U"}[likes]
            break
    return c


def generated():
    out = {}
    for seed in authors.FRESH:
        k = str(seed)
        c = authors.case(seed, "kit")
        out[k + "-free"] = probe(copy.deepcopy(c), single="free")
        out[k + "-self"] = aim(copy.deepcopy(c))
        if offer(copy.deepcopy(c)) != c:
            out[k + "-return"] = offer(aim(copy.deepcopy(c)))
    return out


def describe(c, rows):
    people = {h["name"]: h for h in c["heroes"]}

    def singles(b):
        for i, u in enumerate(b["lineup"]):
            if len(u["nodes"]) != 1:
                continue
            yield people[u["looks"][0]], u["nodes"][0], i

    def changed(b):
        return [(h, n, a) for h, n, a in singles(b) if n["dir"] != h["side"]]

    def reverse(b):
        for h, n, _ in changed(b):
            d = c["abilities"][h["ability"]]["likes"]
            target = c["triggers"][h["trigger"]]["sides"][n["dir"]]
            enemy = target in ("front", "enemy", "that-enemy", "other")
            if d != "any" and (d == "foe") != enemy:
                return True
        return False

    for start, end in ((2, 2), (3, 3), (4, 5), (6, 7), (8, 10)):
        b = [b for row in rows for b in row["battles"][start - 1 : end]]
        acts = [x for f in b for x in changed(f)]
        total = sum(1 for f in b for _ in singles(f))
        yield {
            "stage": start,
            "fights": len(b),
            "single": total,
            "turned": len(acts),
            "unit": pct(len(acts), total),
            "any": rate(bool(changed(f)) for f in b),
            "opposite": rate(reverse(f) for f in b),
            "first": rate(any(h["tier"] == 1 for h, _, _ in changed(f)) for f in b),
            "supply": rate(any(i in f["providers"] for _, _, i in changed(f)) for f in b),
        }


def rows(a):
    for d in sorted(a.src.iterdir()):
        parts = sorted(p.parent for p in d.glob("*/settings.json"))
        if not parts:
            continue
        c = json.loads((parts[0] / "library.json").read_text())
        if c.get("law", {}).get("probe", {}).get("single", "off") == "off":
            continue
        for group in [[p] for p in parts] if a.each else [parts]:
            for row in describe(c, list(read(group))):
                yield {"case": d.name, "block": group[0].name if a.each else "all", **row}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("--each", action="store_true")
    write(rows(p.parse_args()))
