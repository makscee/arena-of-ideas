"""One fixed-cost last purchase on unmodified four-unit prefixes. Compare
against a simple always-buy rule and a formation-aware purchase on hidden teams.
The stress test also replaces the fourth card, equally for each option."""

import argparse
import itertools
import json
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import mean

from field import ROOT
from observations import write
from pieces import interval
from visitors import cast, listen


def slot(tag, t, amount, *acts, id=22, side="R"):
    ability = cast(side, amount, *acts)[1]
    h = {
        "tier": 3,
        "name": "support-" + str(id),
        "p": 4,
        "hp": 9,
        "level": 8,
        "side": side,
        "ability": "y" + str(id),
        "trigger": t if isinstance(t, str) else "x" + str(id),
    }
    return {"tag": tag, "unit": h, "trigger": None if isinstance(t, str) else t, "ability": ability}


def options():
    hurt = listen("hurt", "front", "theirs", num=3)
    dies = listen("dies", num=5)
    ally = listen("strikes", num=6)
    new = listen("body", "any", "ours", num=6)
    gift = listen("shield", "any", "theirs", num=8)
    block = listen("block", num=5)
    denied = listen("denied", "any", num=12)
    lead = listen("lead", "any", "theirs", num=8)
    # Use a distinct hero in slot five so its base stats are identical
    # across every experiment, even when a listener never fires.
    items = [
        slot("no-trigger", listen("shift", "me"), 5, "hit"),
        slot("start", "start", 8, "hit"),
        slot("strike", "strike", 8, "hit"),
        slot("neighbour", ally, 5, "take", "hit"),
        slot("toxin", ally, 5, "give plague", "!half shield"),
        slot("death", dies, 5, "hit", "!give shield"),
        slot("far-death", listen("dies", "any", num=5), 5, "hit", "!give shield"),
        slot("dying", listen("dies", "any", "theirs", num=5), 5, "hit", "!give hp"),
        slot("body", new, 6, "hit"),
        slot("donor", listen("body", "any", "ours", "hp", 6), 6, "hit"),
        slot("entrant", listen("body", "any", "both", "hp", 6), 6, "hit"),
        slot("wound", listen("wound", num=6), 6, "hit", "!give hp"),
        slot("direct", hurt, 5, "hit"),
        slot("mark", lead, 6, "give marks"),
        slot("enemy-shield", gift, 8, "hit"),
        slot("block", block, 12, "hit"),
        slot("our-shield", listen("shield", num=8), 12, "hit"),
        slot("spikes", listen("thorns", take="thorns", num=8), 16, "give hp", side="L"),
        slot("self-plague", listen("plague", take="plague", num=8), 12, "hit"),
        slot("overheal", listen("hp", take="hp", num=8), 12, "hit"),
        slot("missed", denied, 5, "hit"),
        slot("early", denied, 5, "lean"),
        slot("late", denied, 5, "late"),
        slot("waste", listen("denied", "any", "theirs", num=12), 5, "lean"),
        slot("overflow", listen("denied", "any", "both", num=12), 8, "lean"),
    ]
    extra = []
    for k, t, acts in [
        ("speed", hurt, ("late",)),
        ("summons", new, ("!give body",)),
    ]:
        feeder = slot(k, t, 5, *acts, id=23, side="R" if k == "speed" else "U")
        for m in items:
            if m["tag"] in (
                "no-trigger",
                "start",
                "strike",
                "death",
                "direct",
                "early",
                "late",
                "overflow",
                "missed",
                "waste",
            ):
                extra.append(({**m, "tag": k + "/" + m["tag"]}, feeder))
    return [(m, None) for m in items] + extra


def evidence(d, out, a):
    parts = sorted(d.glob("*/settings.json"))
    assert parts and len({json.loads(p.read_text())["sha"] for p in parts}) == 1
    lib = parts[0].parent / "library.json"
    c = json.loads(lib.read_text())
    target = out / (d.name + ".jsonl")
    if a.compute:
        out.mkdir(exist_ok=True, parents=True)
        cards = out / "cards.json"
        cards.write_text(json.dumps(options()))
        subprocess.run(
            list(
                map(
                    str,
                    [
                        ROOT / "examples/support",
                        lib,
                        cards,
                        target,
                        a.boards,
                        a.train,
                        a.test,
                        a.seed,
                        a.threads,
                        *[p.parent / "sample.jsonl" for p in parts],
                    ],
                )
            ),
            check=True,
        )
    data = [json.loads(line) for line in target.read_text().splitlines()]
    assert len(data) == a.boards * 2 * len(options())
    lookup = defaultdict(dict)
    for r in data:
        lookup[r["seed"]][r["card"]] = r
    panels = [
        {k: v for k, v in lookup.items() if v["start"]["training"] == training}
        for training in (True, False)
    ]
    assert not set(panels[0]).intersection(panels[1])
    teams = {}
    for p in parts:
        for line in (p.parent / "sample.jsonl").read_text().splitlines():
            sample = json.loads(line)
            if sample["seed"] in lookup:
                teams[sample["seed"]] = sample["board"]["team"][:4]
    return c, teams, *panels


def stats(name, rows):
    for k in next(iter(rows.values())):
        m = [v[k] for v in rows.values()]
        idle = k.split("/")[0] + "/no-trigger" if "/" in k else "no-trigger"

        def pct(key, data=m):
            return round(100 * mean(x[key] / x["fights"] for x in data), 2)

        margin, lo, hi = interval(
            [(v[k]["wins"] - v[idle]["wins"]) / v[k]["fights"] for v in rows.values()]
        )
        yield {
            "case": name,
            "card": k,
            "teams": len(m),
            "fights": sum(x["fights"] for x in m),
            "win": pct("wins"),
            "fires": pct("fires"),
            "repeats": pct("repeated"),
            "budget": pct("budget"),
            "gain": margin,
            "lo": lo,
            "hi": hi,
        }


def tags(c, team):
    features = set()
    for i, u in enumerate(team):
        for n in u["nodes"]:
            for a in c["abilities"][n["ability"]].get("acts", []):
                if a["verb"] in ("give", "givehalf", "adapt") and "thing" in a:
                    features.add(a["thing"])
                    if i == 0:
                        features.add("front-" + a["thing"])
                if a["verb"] == "take" and a.get("thing") == "body":
                    features.add("sacrifice")
        if u["trigger"] == "start":
            features.add("start")
        if u["trigger"] == "strike":
            features.add("strike")
    if team[0]["trigger"] == "strike":
        features.add("front-strike")
    if team[-1]["trigger"] == "strike":
        features.add("beside-strike")
    if team[-1]["hp"] >= 18:
        features.add("strong-neighbour")
    if team[0]["hp"] >= 18:
        features.add("strong-front")
    if sum(u["trigger"] == "start" for u in team) >= 2:
        features.add("two-starts")
    return features


def menus(name, c, teams, train, test):
    flags = {i: tags(c, t) for i, t in teams.items()}
    keys = sorted(set.union(*(flags[i] for i in train)))
    names = [k for k in next(iter(train.values())) if "/" not in k and k != "no-trigger"]

    def score(i, k):
        v = (train if i in train else test)[i][k]
        return v["wins"] / v["fights"]

    # Show the same pair of equal-stat offers to everyone. Fit a single
    # visible yes/no question on training heroes and training opponents only.
    for a, b in itertools.combinations(names, 2):
        x = {i: score(i, a) - score(i, b) for i in train}
        sign = mean(x.values()) > 0
        rules = []
        for k in keys:
            has = [v for i, v in x.items() if k in flags[i]]
            rest = [v for i, v in x.items() if k not in flags[i]]
            if min(len(has), len(rest)) < len(x) * 0.15:
                continue
            if mean(has) * mean(rest) >= 0:
                continue
            use = mean(has) > 0
            benefit = mean(v * (int((k in flags[i]) == use) - int(sign)) for i, v in x.items())
            rules.append((benefit, k, use))
        if not rules:
            continue
        value, k, use = max(rules)
        pos, neg = (a, b) if use else (b, a)
        delta = {i: score(i, pos) - score(i, neg) for i in test}
        yes = [v for i, v in delta.items() if k in flags[i]]
        no = [v for i, v in delta.items() if k not in flags[i]]
        if not yes or not no:
            continue
        policy = [score(i, pos if k in flags[i] else neg) for i in test]
        base = a if sign else b
        gain, lo, hi = interval([q - score(i, base) for i, q in zip(test, policy, strict=True)])
        oracle = max(mean(score(i, j) for i in test) for j in (a, b))
        yield {
            "case": name,
            "if": k,
            "buy": pos,
            "else": neg,
            "fixed": base,
            "trainGain": round(value * 100, 2),
            "present": len(yes),
            "absent": len(no),
            "when": round(mean(yes) * 100, 2),
            "without": round(mean(no) * 100, 2),
            "testGain": gain,
            "lo": lo,
            "hi": hi,
            "vsBest": round(100 * (mean(policy) - oracle), 2),
        }


def run(a):
    for name in a.only:
        c, teams, train, test = evidence(a.root / name, a.out, a)
        if a.menus:
            yield from menus(name, c, teams, train, test)
        else:
            yield from stats(name, test)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--only", nargs="+", required=True)
    p.add_argument("--menus", action="store_true")
    p.add_argument("--boards", type=int, default=128)
    p.add_argument("--train", type=int, default=32)
    p.add_argument("--test", type=int, default=64)
    p.add_argument("--seed", type=int, default=137152)
    p.add_argument("--threads", type=int, default=1)
    write(run(p.parse_args()))
