"""What reaches the late fights, and how often does it actually work?

Fights on floors 8 to 10 from cleared runs. 'Supply' means at least one
Treant or Plague node resolved. 'Listen' means Ally Summon fired. These
are observed actions. They do not prove that a Skeleton actually appeared
or attribute a win to a hero. The complete ninth-floor board is also scored
separately against the common field, including failed climbs.
"""

import argparse
import csv
import json
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from shop_stats import stats
from shop_test import DEFAULT, hashfile, stream

GROW = {"blessing", "grow"}
TOKENS = {"treant", "plague"}
CORE = TOKENS | {"bone", "bomb"}


def pct(a, b):
    if b:
        return 100 * a / b
    return None


def activity(r):
    active = set()
    listened = set()
    pairs = set()
    for b in r["battles"][7:]:
        for a in b["actors"]:
            active.update(a["useful"])
            if a["fires"]:
                listened.add(a["trigger"])
            for source in a["links"]:
                pairs.add((source, a["trigger"]))
    return active, listened, pairs


def hits(offers):
    return {h["name"]: h for h in offers}


def field(folder, fixed, known):
    info = json.loads((folder / "settings.json").read_text())
    assert info["sha"] == hashfile(folder / "library.json")
    c = json.loads((folder / "library.json").read_text())
    defs = hits(c["heroes"])
    additions = defs.keys() - known.keys()
    used = Counter()
    hero = Counter()
    n = 0
    k = None
    for r, grade in zip(stream(folder / "sample.jsonl"), stream(fixed), strict=True):
        assert r["seed"] == grade["seed"] == info["seed"] + n
        n += 1
        bought = set()
        earliest = None
        for b in r["battles"]:
            for name in b["buys"]:
                if earliest is None and (name in additions or defs[name]["ability"] in TOKENS):
                    earliest = "new" if name in additions else "source"
                bought.add(name)
        for h in bought:
            hero[h, "bought"] += 1
        if not r["board"]:
            assert not r["cleared"] and not grade["tests"]
            continue
        k = k or grade["tests"]
        assert k == grade["tests"] and k > 0
        units = r["board"]["team"]
        members = {h for u in units for h in u["looks"]}
        supplies = any(n["ability"] in TOKENS for u in units for n in u["nodes"])
        listener = any(u["trigger"] == "asummon" for u in units)
        used["boards"] += 1
        used["wins"] += grade["wins"]
        for flag, cond in {
            "sameSource": supplies,
            "noSource": not supplies,
            "noSourceNoListener": not supplies and not listener,
            "newOnBoard": bool(members & additions),
        }.items():
            if cond:
                used[flag + "9"] += 1
                used[flag + "9Wins"] += grade["wins"]
        for u, actor in zip(units, r["battles"][8]["actors"], strict=True):
            assert u["trigger"] == actor["trigger"]
            for h in set(u["looks"]):
                # Multiple copies can be on different units. Board presence
                # is deduplicated below, whereas this is a per-carrier metric.
                hero[h, "units"] += 1
                stays = u["trigger"] == defs[h]["trigger"]
                active = defs[h]["ability"] in actor["useful"]
                hero[h, "sameTrigger"] += stays
                hero[h, "used"] += active
                hero[h, "sameActive"] += stays and active
                hero[h, "heard"] += stays and actor["fires"] > 0
                hero[h, "keptActive"] += active and not stays
                hero[h, "carrierWin"] += r["cleared"]
        for h in members:
            hero[h, "boards"] += 1
            hero[h, "clears"] += r["cleared"]
            hero[h, "noTokens"] += not supplies and not listener
            hero[h, "fixedWins"] += grade["wins"]
        if not r["cleared"]:
            continue
        assert len(r["battles"]) == 10
        active, ears, pairs = activity(r)
        supply = bool(active & TOKENS)
        listen = "asummon" in ears
        grow = bool(active & GROW)
        independent = not supply and not listen
        for label, flag in {
            "clear": True,
            "firstNew": earliest == "new",
            "withoutSupply": not supply,
            "independent": independent,
            "twoCore": len(active & CORE) >= 2,
            "away": len(active & CORE) < 2,
            "listen": listen,
            "both": supply and listen,
            "growth": grow,
            "growthFree": grow and independent,
            "growthNoSupply": grow and not supply,
            "pairedBuff": any(a in GROW and t in ("ahp", "apower") for a, t in pairs),
            "freeBuff": independent and any(a in GROW and t in ("ahp", "apower") for a, t in pairs),
            "growthLink": any(a in GROW for a, _ in pairs),
            "thorns": "thorns" in active,
            "rob": "rob" in active,
            "siphon": "siphon" in active,
            "death": "anydeath" in ears,
            "deathFree": "anydeath" in ears and independent,
            "power": "apower" in ears,
            "heal": "ahp" in ears,
            "shield": bool({"ashield", "eshield"} & ears),
            "siphonLink": ("siphon", "ahp") in pairs,
        }.items():
            used[label] += flag
    assert n == info["runs"] and used["clear"] and k
    summary = {
        label: pct(v, n)
        for label, v in used.items()
        if not label.endswith("Wins") and label != "wins"
    }
    for label in ["sameSource", "noSource", "noSourceNoListener", "newOnBoard"]:
        summary[label + "9Contribution"] = pct(used[label + "9Wins"], n * k)
        summary[label + "9Conditional"] = pct(used[label + "9Wins"], used[label + "9"] * k)
    for label in ["listen", "both", "twoCore", "growth", "growthFree", "deathFree", "independent"]:
        summary[label + "IfCleared"] = pct(used[label], used["clear"])
    summary["linkedIfGrowth"] = pct(used["pairedBuff"], used["growth"])
    summary["freeIfGrowth"] = pct(used["growthFree"], used["growth"])
    summary["fixed"] = pct(used["wins"], n * k)
    summary.update(starts=n, reached9=used["boards"], cleared=used["clear"])
    entries = []
    for h in defs:

        def count(col, name=h):
            return hero[name, col]

        entries.append(
            {
                "hero": h,
                "added": int(h in additions),
                "buys": pct(count("bought"), n),
                "boards": count("boards"),
                "units": count("units"),
                "on9": pct(count("boards"), used["boards"]),
                "onWinning9": pct(count("clears"), used["clear"]),
                "sameTrigger": pct(count("sameTrigger"), count("units")),
                "active": pct(count("used"), count("units")),
                "activeOriginal": pct(count("sameActive"), count("units")),
                "activeDifferent": pct(count("keptActive"), count("units")),
                "listener": pct(count("heard"), count("units")),
                "noTokens": pct(count("noTokens"), count("boards")),
                "fixed": pct(count("fixedWins"), k * count("boards")),
            }
        )
    return summary, entries


def save(path, rows):
    if not rows:
        raise ValueError(f"No data for {path}")
    with path.open("w") as f:
        w = csv.DictWriter(f, fieldnames=list(dict.fromkeys(k for r in rows for k in r)))
        w.writeheader()
        w.writerows(rows)


def estimate(rows):
    for case in dict.fromkeys(r["case"] for r in rows):
        a = [r for r in rows if r["case"] == case]
        control = {r["block"]: r for r in rows if r["case"] == "current"}
        for label in a[0]:
            if label in ("block", "case"):
                continue
            values = [r[label] for r in a if r[label] is not None]
            pair = [
                r[label] - control[r["block"]][label]
                for r in a
                if r[label] is not None
                and r["block"] in control
                and control[r["block"]].get(label) is not None
            ]
            if values:
                yield {"case": case, "metric": label, "delta": 0, **stats(values)}
            if pair and case != "current":
                yield {"case": case, "metric": label, "delta": 1, **stats(pair)}


def run(args):
    groups = []
    hero = []
    known = hits(json.loads(DEFAULT.read_text())["heroes"])
    for case in args.cases:
        for i in args.blocks:
            item, details = field(
                args.pool / case / str(i), args.compare / case / str(i) / "fixed.jsonl", known
            )
            groups.append({"case": case, "block": i, **item})
            hero.extend({"case": case, "block": i, **s} for s in details)
    save(args.out / "fields.csv", groups)
    save(args.out / "effects.csv", list(estimate(groups)))
    save(args.out / "heroes.csv", hero)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for a in ("pool", "compare", "out"):
        p.add_argument(a, type=Path)
    p.add_argument("--cases", nargs="+", required=True)
    p.add_argument("--blocks", nargs="+", type=int, default=list(range(10)))
    args = p.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    run(args)
