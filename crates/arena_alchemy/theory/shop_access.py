"""What can be assembled in order? Check initial rows without prescribing partners.

For each earlier hero, ability or retained trigger, ask how often the next
offer could be found on a later floor. Distinguish ideal fresh draws from
the offers real run prefixes reached and the pieces they still held.
"""

import argparse
import json
from collections import Counter
from pathlib import Path

from shop_pairs import save
from shop_test import hashfile, stream


def calendar(c):
    return {h["name"]: c["tiers"][h["tier"] - 1] for h in c["heroes"]}


def sources(c):
    return sorted({(k, h[k]) for h in c["heroes"] for k in ("name", "ability", "trigger")})


def tokens(c):
    return {h["name"]: {(k, h[k]) for k in ("name", "ability", "trigger")} for h in c["heroes"]}


def held(r):
    # A fused portrait can be present without its original trigger. A
    # consumed stack is a level upgrade, never a new portrait or trigger.
    parts = set()
    for u in r["team"] + list(filter(None, r["bench"])):
        parts.add(("trigger", u["trigger"]))
        parts.update(("ability", n["ability"]) for n in u["nodes"])
        parts.update(("name", h) for h in u["looks"])
    return parts


def rows(c):
    """Offer probabilities assuming independent uniform draws with replacement."""
    gate = calendar(c)
    raw = tokens(c)
    if c.get("law", {}).get("probe", {}).get("market", "off") not in ("off", "plain"):
        raise ValueError("the availability model assumes the ordinary shop")
    for f in range(1, c["floors"] + 1):
        pool = Counter(k for h, s in raw.items() if gate[h] <= f for k in s)
        total = sum(v <= f for v in gate.values())
        n = c["offers"][min(f, len(c["offers"])) - 1]
        yield {k: 1 - (1 - v / total) ** n for k, v in pool.items()}


def opportunity(priors, target):
    # A row offering both at once cannot complete an ordered route from
    # scratch. This recurrence also works for overlapping source/target sets.
    waiting, bought, done = 1.0, 0.0, 0.0
    for a, b in zip(priors, target, strict=True):
        done += bought * b
        bought = bought * (1 - b) + waiting * a
        waiting *= 1 - a
        yield done


def at_least_one(rates):
    p = 1.0
    for rate in rates:
        p *= 1 - rate
    return 1 - p


def fresh(c):
    draws = list(rows(c))
    table = {k: [r.get(k, 0.0) for r in draws] for k in sources(c)}
    cards = {}
    links = {}
    for h in c["heroes"]:
        target = h["name"]
        f = c["tiers"][h["tier"] - 1]
        one = table["name", target]
        cards[target] = {
            "unlock": f,
            "opening": at_least_one(one[f - 1 : f + 1]),
            "upgrade": at_least_one(table["ability", h["ability"]][f : f + 2]),
        }
        for key, source in table.items():
            ordered = list(opportunity(source, one))
            links[target, *key] = {
                "bySecond": ordered[min(f, 8)],
                "byNine": ordered[8],
                "nextTwo": at_least_one(source[f : f + 2]),
            }
    return cards, links


def observed(c, root, blocks, who="ordinary", config=None):
    printed = tokens(c)
    unlock = calendar(c)
    totals = Counter()
    n = 0
    for i in blocks:
        path = root / who / f"{i}.jsonl"
        spec = json.loads(path.with_suffix(".settings").read_text())
        if config is not None and spec["config"] != hashfile(config):
            raise ValueError("different offer library")
        seen = set()
        counted = set()
        for item in stream(path):
            r = item["run"]
            f = r["floor"]
            if f == 1:
                if r["seed"] in seen:
                    raise ValueError("repeated run")
                seen.add(r["seed"])
                counted.clear()
                opened = set()
                n += 1
                seed = r["seed"]
                previous = 0
            assert seed == r["seed"] and f == previous + 1
            previous = f
            if f > 9 or r["gold"] < c["cost"]:
                continue
            offers = {o["unit"]["looks"][0] for o in r["offers"] if o}
            have = held(r)
            new = set()
            for h in offers:
                first = f <= unlock[h] + 1
                if first:
                    new.add(("seen", h))
                for kind, values in (("ordered", opened), ("held", have)):
                    for k, v in values:
                        new.add((kind, h, k, v))
                        if first:
                            new.add((kind + "Early", h, k, v))
            totals.update(new - counted)
            counted.update(new)
            for h in offers:
                opened.update(printed[h])
        if len(seen) != spec["n"]:
            raise ValueError("incomplete run sample")
    return n, totals


def measure(config, root, blocks, out, anchor=None, previous=None, who="ordinary"):
    c = json.loads(config.read_text())
    cards, links = fresh(c)
    arrivals, actual = observed(c, root, blocks, who, config)
    out.mkdir(exist_ok=True, parents=True)
    records = []
    pairs = []
    for h, item in cards.items():
        records.append(
            {
                "hero": h,
                "unlock": item["unlock"],
                "starts": arrivals,
                "opening": round(100 * item["opening"], 4),
                "seen": round(100 * actual["seen", h] / arrivals, 4),
                "nextStack": round(100 * item["upgrade"], 4),
            }
        )
    for (h, k, v), data in links.items():
        pairs.append(
            {
                "hero": h,
                "firstKind": k,
                "first": v,
                "starts": arrivals,
                **{name: round(100 * p, 4) for name, p in data.items()},
                **{
                    name: round(100 * actual[name, h, k, v] / arrivals, 4)
                    for name in ("ordered", "orderedEarly", "held", "heldEarly")
                },
            }
        )
    save(out / "offers.csv", records)
    save(out / "routes.csv", pairs)
    if anchor and previous:
        changes = []
        for tag, path in (("first", anchor), ("previous", previous)):
            prior = json.loads(path.read_text())
            old_cards, old = fresh(prior)
            for k, original in old.items():
                h, kind, v = k
                changes.append(
                    {
                        "span": tag,
                        "hero": h,
                        "firstKind": kind,
                        "first": v,
                        "opening": round(100 * (cards[h]["opening"] - old_cards[h]["opening"]), 4),
                        **{
                            name: round(100 * (links[k][name] - p), 4)
                            for name, p in original.items()
                        },
                    }
                )
        save(out / "change.csv", changes)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("config", type=Path)
    p.add_argument("root", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--anchor", type=Path)
    p.add_argument("--previous", type=Path)
    p.add_argument("--neutral", action="store_true")
    p.add_argument("--blocks", nargs="+", type=int, default=list(range(10)))
    a = p.parse_args()
    if bool(a.anchor) != bool(a.previous) or len(set(a.blocks)) != len(a.blocks):
        p.error("use distinct fields and supply both comparison files or neither")
    measure(
        a.config,
        a.root,
        a.blocks,
        a.out,
        a.anchor,
        a.previous,
        "neutral" if a.neutral else "ordinary",
    )
