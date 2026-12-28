"""One offer, its alternative uses and its identity at different stages.

Nothing is filtered on later survival. A missed opportunity is distinct from
a bad purchase. A comparison involving an upgrade uses only rows where it
was legal at the start (including an occupied bench slot).
"""

import argparse
import json
from collections import defaultdict
from pathlib import Path

import pool
from shop_pairs import save
from shop_rules import load
from shop_stats import bh, columns, diff, effect, field_means, pp
from shop_test import DEFAULT, stream


def frequencies(root, blocks, content, neutral, window="middle"):
    gates = {h["name"]: content["tiers"][h["tier"] - 1] for h in content["heroes"]}
    if window == "middle":
        gates = {h: max(5, v) for h, v in gates.items()}
    seen, chosen, eligible = defaultdict(set), defaultdict(set), defaultdict(set)
    starts = set()
    for b in blocks:
        source = root / ("neutral" if neutral else "ordinary") / f"{b}.jsonl"
        spec = json.loads(source.with_suffix(".settings").read_text())
        previous = len(starts)
        for s in stream(source):
            r = s["run"]
            seed = r["seed"]
            if r["floor"] == 1:
                starts.add(seed)
            if r["gold"] < content["cost"]:
                continue
            for t in (r["floor"], r["floor"] - 1):
                eligible[t].add(seed)
            row = {o["unit"]["looks"][0] for o in r["offers"] if o}
            for h in row:
                if r["floor"] not in (gates[h], gates[h] + 1):
                    continue
                seen[h].add(seed)
                if h in s["bought"]:
                    chosen[h].add(seed)
        if len(starts) != previous + spec["n"]:
            raise ValueError("overlapping or incomplete captures")
    return {
        h: {
            "window": f"{t}-{t + 1}",
            "starts": len(starts),
            "reached": len(eligible[t]),
            "seen": len(seen[h]),
            "available": pp(len(seen[h]) / len(starts)),
            "offered": pp(len(seen[h]) / len(eligible[t])) if eligible[t] else None,
            "boughtByBot": pp(len(chosen[h]) / len(seen[h])) if seen[h] else None,
        }
        for h, t in gates.items()
    }


def card(rows):
    x = {
        "shops": len(rows),
        "fields": len({r["block"] for r in rows}),
        "uniqueClimbs": len({r["run"] for r in rows}),
    }
    z = {}

    def add(name, sample, measure):
        z[name] = m = effect(sample, measure)
        columns(x, name, m)
        x[name + "Positive"] = m["positive"]

    for k in (
        "three",
        "first",
        "later",
        "wins",
        "clear",
        "field",
        "work",
        "active",
        "fused",
        "donor",
        "retained",
        "parts",
        "stacked",
        "skipped",
        "node",
        "listener",
        "together",
        "levels",
        "crowded",
        "loss",
        "dropped",
        "ally",
        "helped",
    ):
        add(k, rows, lambda r, k=k: r["data"]["buy"][k])
    for arm in ("pass", "blank", "peer", "matched", "free", "no_trigger", "no_ability"):
        if not all(arm in r["data"] for r in rows):
            continue
        add(arm, rows, diff("buy", arm))
        for k in ("first", "later", "wins", "clear"):
            add(arm + k.title(), rows, diff("buy", arm, k))
    singles = [r for r in rows if r["single"]]
    x["singleN"] = len(singles)
    if singles:
        add("singlePass", singles, diff())
        add("singleBlank", singles, diff("buy", "blank"))
    reserves = [r for r in rows if "stack" in r["data"]]
    x["stackN"] = len(reserves)
    x["stackFields"] = len({r["block"] for r in reserves})
    if reserves:
        add("upgrade", reserves, diff("stack", "pass"))
        add("upgradeOverBuy", reserves, diff("stack", "buy"))
        add("upgradeNow", reserves, diff("stack", "pass", "first"))
        add("upgradeClear", reserves, diff("stack", "pass", "clear"))
        add("upgradeLevels", reserves, lambda r: r["data"]["stack"]["levels"])
        add("upgradeField", reserves, lambda r: r["data"]["stack"]["stacked"])
    x["pBuy"] = z["pass"]["p"]
    x["pCost"] = effect(rows, diff("pass", "buy"))["p"]
    x["pIdentity"] = max(z["blank"]["p"], z["together"]["p"])
    x["pUpgrade"] = (
        max(z["upgrade"]["p"], z["upgradeOverBuy"]["p"])
        if len(reserves) >= 50 and x["stackFields"] >= 6
        else 1.0
    )
    return x


def summaries(c, data, freq):
    by_name = {h["name"]: h for h in c["heroes"]}
    cards = []
    groups = []
    for kind, label, names in pool.groups(c):
        if not set(names).issubset(data):
            continue
        rows = [r for h in names for r in data[h]]
        if kind == "hero":
            hero = by_name[label]
            meta = {k: hero[k] for k in ("tier", "ability", "trigger", "p", "hp", "level")}
            out = {
                "hero": label,
                **meta,
                "colour": c["abilities"][hero["ability"]]["colour"],
                "peerName": rows[0]["peer"],
                **freq[label],
                **card(rows),
            }
            cards.append(out)
        else:
            groups.append({"kind": kind, "group": label, "members": " ".join(names), **card(rows)})
    for family in ("Buy", "Cost", "Identity", "Upgrade"):
        q = bh({x["hero"]: x["p" + family] for x in cards})
        for x in cards:
            x["q" + family] = round(q[x["hero"]], 8)
    for row in cards + groups:
        for name in ("pBuy", "pCost", "pIdentity", "pUpgrade"):
            row[name] = round(row[name], 8)
    return cards, groups


def compare_policy(a, b, key):
    """Match field means, never shop ids, across the two independent samples."""
    from shop_stats import stats

    one, two = field_means(a, key), field_means(b, key)
    return stats(two[i] - one[i] for i in sorted(one.keys() & two.keys()))


def compare(data, more):
    for h, rows in data.items():
        if h not in more:
            continue
        latter = more[h]
        result = {"hero": h, "firstN": len(rows), "secondN": len(latter)}
        for name, measure in (
            ("buy", diff()),
            ("identity", diff("buy", "blank")),
            ("mechanic", lambda r: r["data"]["buy"]["together"]),
        ):
            columns(result, name, compare_policy(rows, latter, measure))
        yield result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("study")
    p.add_argument("out", type=Path)
    p.add_argument("--content", type=Path, default=DEFAULT)
    p.add_argument("--window", choices=("middle", "opening"), default="middle")
    p.add_argument("--blocks", type=int, nargs="+", default=list(range(10)))
    p.add_argument("--compare", nargs="+", default=[])
    a = p.parse_args()
    c = json.loads(a.content.read_text())
    neutral = json.loads((a.root / a.study / f"{a.blocks[0]}.settings").read_text())["neutral"]
    data, _ = load(a.root, a.study, a.blocks, a.content)
    freq = frequencies(a.root, a.blocks, c, neutral, a.window)
    for h, rows in data.items():
        low, high = map(int, freq[h]["window"].split("-"))
        if not all(low <= r["floor"] <= high for r in rows):
            raise ValueError(f"{h} window")
    cards, groups = summaries(c, data, freq)
    a.out.mkdir(parents=True, exist_ok=True)
    save(a.out / "heroes.csv", cards)
    save(a.out / "groups.csv", groups)
    for study in a.compare:
        more, _ = load(a.root, study, a.blocks, a.content)
        save(a.out / (study + "-difference.csv"), list(compare(data, more)))
        del more


if __name__ == "__main__":
    main()
