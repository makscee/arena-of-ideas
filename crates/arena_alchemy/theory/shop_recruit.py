"""What does an individual shopping rule add to knowing the name alone?

An exploratory decomposition of the frozen choices after inspecting the
original rule screen. Uses existing buys and passes, fits no new rule.
"""

import argparse
import csv
from collections import defaultdict
from pathlib import Path
from statistics import fmean

import shop_features
import shop_rules
from proposals import read
from shop_pairs import save
from shop_stats import columns, stats
from shop_test import DEFAULT, hashfile

BLOCKS = list(range(4, 10))


def quota(choices, values):
    """Expected advantage over shuffling exactly this many recruits."""
    if not choices or len(values) != len(choices):
        raise ValueError("one result per choice")
    rate = fmean(choices)
    return fmean((q - rate) * y for q, y in zip(choices, values, strict=True))


def split(choices, differences, always):
    base = fmean(differences)
    effect = fmean((q - always) * x for q, x in zip(choices, differences, strict=True))
    selection = quota(choices, differences)
    frequency = (fmean(choices) - always) * base
    if abs(effect - selection - frequency) > 1e-10:
        raise ValueError("frequency and choice do not account for the difference")
    return effect, selection, frequency


def one(rows, rule):
    choices = [shop_rules.take(r, rule) for r in rows]
    fixed = rule["baseline"] > 0
    candidate = rule["score"] > 0

    def difference(arm):
        return [r["data"][arm]["three"] - r["data"]["pass"]["three"] for r in rows]

    buy = difference("buy")
    effect, selection, frequency = split(choices, buy, fixed)
    blank = quota(choices, difference("blank"))
    matched = quota(choices, difference("matched"))
    return {
        "rate": fmean(choices),
        "always": float(fixed),
        "vsName": effect,
        "changeRate": frequency,
        "pickShop": selection,
        "overBlank": selection - blank,
        "overMatched": selection - matched,
        "vsNameIfPromising": effect if candidate else 0,
        "changes": fmean(x != fixed for x in choices),
        "vsBuy": fmean((x - 1) * v for x, v in zip(choices, buy, strict=True)),
        "vsPass": fmean(x * v for x, v in zip(choices, buy, strict=True)),
    }


def summarize(rules, fields, keep, scope):
    if not keep:
        return None
    out = {
        "scope": scope,
        "heroes": len(keep),
        "promising": sum(rules[h]["score"] > 0 for h in keep),
    }
    for k in fields[keep[0]][BLOCKS[0]]:
        vals = [fmean(fields[h][b][k] for h in keep) for b in BLOCKS]
        columns(out, k, stats(vals))
    return out


def verified_rows(root, name, path, doc, official):
    """Read the six evaluation fields and the frozen choices they must reproduce."""
    if doc["content"] != hashfile(path) or doc["features"] != hashfile(
        Path(shop_features.__file__)
    ):
        raise ValueError("the evaluation must use unchanged heroes and choices")
    data, panels = shop_rules.load(root, name, BLOCKS, path)
    if set(doc["dev"]) & set(BLOCKS) or panels.intersection(doc["fields"]):
        raise ValueError("repeated development fields")
    with official.open() as f:
        recorded = list(csv.DictReader(f))
        previous = {r["hero"]: r for r in recorded}
    if len(recorded) != len(previous):
        raise ValueError("duplicate hero in decision table")
    rules = doc["rules"]
    if set(data) != set(rules) or set(data) != set(previous):
        raise ValueError("incomplete set of measurements")
    return data, previous


def evaluate(root, name, path, doc, official):
    data, previous = verified_rows(root, name, path, doc, official)
    rules = doc["rules"]
    tables = {}
    for h, v in data.items():
        by = defaultdict(list)
        for sample in v:
            by[sample["block"]].append(sample)
        if set(by) != set(BLOCKS):
            raise ValueError("missing field")
        tables[h] = {b: one(by[b], rules[h]) for b in BLOCKS}
    names = sorted(data)
    plans = {
        "all": names,
        "promising": [h for h in names if rules[h]["score"] > 0],
        "team": [h for h in names if rules[h]["q"].partition("|")[0] in ("front", "team", "ally")],
    }
    groups = [("group", key, keep) for key, keep in plans.items()]
    for kind, scope, keep in [*groups, *(("hero", h, [h]) for h in names)]:
        row = summarize(rules, tables, keep, scope)
        if row is None:
            continue
        row.update(study=name, kind=kind)
        if kind == "hero":
            check = previous[scope]
            for k in ("vsPass", "vsBuy", "vsPassLo", "vsBuyLo", "vsPassHi", "vsBuyHi"):
                if abs(float(check[k]) - row[k]) > 0.0011:
                    raise ValueError("failed to reproduce the original decision table")
            row["overBetterObserved"] = min(row["vsPass"], row["vsBuy"])
            # Each upper endpoint has a 2.5% one-sided error. A union
            # bound covers the smaller of the two gains at least 95%
            # under the field-level t model, before multiplicity.
            row["overBetterUpper"] = min(row["vsPassHi"], row["vsBuyHi"])
        yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("study", choices=("middle", "unbiased"))
    parser.add_argument("--intake", action="store_true")
    args = parser.parse_args()
    if args.intake:
        base = args.root / "proposal"
        path = args.root / "trial.json"
        doc = read(base / "frozen.json")
        official = base / (args.study + "-rules.csv")
    else:
        base = args.root
        path = DEFAULT
        doc = read(base / "frozen-questions.json")
        official = base / ("fresh.csv" if args.study == "middle" else "second.csv")
    report = list(evaluate(base, args.study, path, doc, official))
    save(base / (args.study + "-recruit.csv"), report)


if __name__ == "__main__":
    main()
