"""When can I change my second purchase because I changed the first?

Every trial has a real prefix and the ordinary four offers. Variants reuse
the same random draws to organise the row. Each pair gets the formation
that performed best on the practice tower. Validate the purchases twice,
against two other towers with both initiative orders. No pooling rematches
as independent samples.
"""

import argparse
import hashlib
import itertools
import json
import subprocess
from collections import Counter
from pathlib import Path
from statistics import mean

import market
import shelves
from field import ROOT
from observations import diversity, rate, write
from pieces import interval

RULES = ("plain", "larger", "team", "two", "pair", "pairs", "uniform", "uniform2")


def options():
    base = market.cases()
    v = {k: base[k + "-plain"] for k in ("base", "relay", "two")}
    cards = shelves.shelves()
    v.update({k: cards[k] for k in ("clean", "take", "push-pass", "share")})
    return v


def execute(a, case, c, i):
    base = a.out / case
    p = [(a.src / str(3 * i + j) / "tower.json") for j in range(3)]
    lib = base / "library.json"
    target = base / f"{i}.jsonl"
    record = base / f"{i}.json"
    seed = a.seed + i * 2_000_000
    text = json.dumps(c, sort_keys=True)
    spec = {
        "seed": seed,
        "n": a.n,
        "full": a.full,
        "inputs": [hashlib.sha256(f.read_bytes()).hexdigest() for f in p],
    }
    assert len(set(spec["inputs"])) == 3
    if a.compute:
        base.mkdir(parents=True, exist_ok=True)
        if i == 0:
            lib.write_text(text)
        record.unlink(missing_ok=True)
        subprocess.run(
            [
                ROOT / "examples/pieces",
                lib,
                *p[:2],
                target,
                str(a.n),
                str(seed),
                "rows-full" if a.full else "rows",
                p[2],
            ],
            check=True,
        )
        record.write_text(json.dumps(spec))
    assert json.loads(record.read_text()) == spec and lib.read_text() == text
    data = [json.loads(line) for line in target.read_text().splitlines()]
    assert len(data) == len({r["seed"] for r in data}) == a.n
    assert all(seed <= r["seed"] < seed + 2_000_000 for r in data)
    return data


def opportunity(rows):
    # Test all two-pair partitions of four distinct names. With A and H
    # bought together, replacing A with B must hurt. With I bought, the
    # same substitution must help. Never favour one set of test opponents.
    # Practice and each of two validation panels have 32 fights. Two
    # wins means a margin >=6.25 points. Use a 3-win tolerance for ties.
    keys = sorted({x for edge in rows for x in edge})
    top = [max(col) for col in zip(*rows.values(), strict=True)]
    close, changed, real = False, False, False
    for quartet in itertools.combinations(keys, 4):
        for a, b, h, i in itertools.permutations(quartet):
            if a > b:
                continue

            def values(x, y):
                return rows[tuple(sorted([x, y]))]

            matched = (values(a, h), values(b, i))
            if any(x[0] < top[0] - 3 for x in matched):
                continue
            valid = all(
                min(x[1:]) >= 4 and x[1] >= top[1] - 3 and x[2] >= top[2] - 3 for x in matched
            )
            close |= valid
            if all(
                x >= y + 2
                for v, w in zip(matched, (values(b, h), values(a, i)), strict=True)
                for x, y in zip(v, w, strict=True)
            ):
                changed = True
                real |= valid
                if real:
                    return close, changed, real, (a, b, h, i)
    return close, changed, real, None


def measure(sample, rule):
    offer = sample["offers"][rule]
    choices = list(dict.fromkeys(tuple(sorted(t)) for t in itertools.combinations(offer, 2)))
    source = {tuple(p["cards"]): p for p in sample["pairs"]}
    pair = max(choices, key=lambda x: source[x]["train"])
    selected = source[pair]
    scores = {k: [source[k]["train"], *[v["won"] for v in source[k]["test"]]] for k in choices}
    close, change, real, example = opportunity(scores)
    result = {
        "names": len(set(offer)),
        "pairs": len(choices),
        "practice": selected["train"] / 32,
        "available": close,
        "flip": change,
        "both": real,
        "repeat": pair[0] == pair[1],
    }
    for k in ("won", "active", "link", "inside"):
        result[k] = sum(x[k] for x in selected["test"]) / 64
    return result, pair, example


def results(case, block, records):
    comparisons = {}
    for rule in RULES:
        metrics, bought, how = zip(*(measure(r, rule) for r in records), strict=True)
        if not comparisons:
            comparisons = metrics
        heroes = Counter(i for b in bought for i in b)
        data = {"case": case, "block": block, "rule": rule, "shops": len(records)}
        for key in ("names", "pairs"):
            data[key] = round(mean(m[key] for m in metrics), 2)
        for key in (
            "practice",
            "won",
            "active",
            "link",
            "inside",
            "repeat",
            "available",
            "flip",
            "both",
        ):
            data[key] = rate(m[key] for m in metrics)
        for key in ("won", "link", "available", "both"):
            delta = [m[key] - s[key] for m, s in zip(metrics, comparisons, strict=True)]
            data[key + "Gain"], data[key + "Lo"], data[key + "Hi"] = interval(delta)
        data["heroes"] = diversity(heroes)
        data["duos"] = diversity(Counter(bought))
        top = min(heroes, key=lambda x: (-heroes[x], x))
        data["top"] = records[0]["names"][top]
        data["most"] = rate(top in p for p in bought)
        data["example"] = next((r["seed"] for r, v in zip(records, how, strict=True) if v), None)
        yield data


def run(a):
    configs = options()
    for name in a.only:
        data = []
        for i in range(a.count):
            part = execute(a, name, configs[name], i)
            data.extend(part)
            if a.each:
                yield from results(name, i, part)
        if not a.each:
            yield from results(name, "all", data)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--full", action="store_true")
    p.add_argument("--only", nargs="+", default=["base", "relay", "two"])
    p.add_argument("--n", type=int, default=144)
    p.add_argument("--count", type=int, default=1)
    p.add_argument("--seed", type=int, default=680000000)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--each", action="store_true")
    write(run(p.parse_args()))
