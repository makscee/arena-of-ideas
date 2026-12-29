"""One repeated trigger and ability. See SHIELD.md for the denominators."""

import argparse
import json
import subprocess
import sys
from copy import deepcopy
from itertools import combinations
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import field
from expansion.components import save
from expansion.without import table
from pool import study
from proposals import keep, read
from shop_stats import stats
from shop_test import hashfile, stream

ACTUAL = "expanded"
DIALS = {"level": (2, 2), "tier": (3, 6), "both": (3, 2)}
COPIES = [f"copies{i}" for i in range(4)]
ROOT = Path(__file__).resolve().parent


def library(original, t, l):
    [h] = [h for h in original["heroes"] if h["name"] == "Custodian"]
    if (h["ability"], h["trigger"], h["tier"], h["level"]) != ("shield", "asummon", 2, 6):
        raise ValueError("Custodian changed")
    return {
        **original,
        "heroes": [dict(x, tier=t, level=l) if x == h else x for x in original["heroes"]],
    }


def grow(o, jobs):
    d = o / "shield/pool"
    trial = read(o / "intake/trial.json")
    cases = {k: library(trial, *v) for k, v in DIALS.items()}
    plan = {
        "seed": 2100100,
        "tower": 723091,
        "grow": 0.35,
        "blocks": 10,
        "runs": 256,
        "quick": False,
    }
    keep(
        d / "index.json",
        {
            **plan,
            "libraries": [
                {"case": k, "members": ["Custodian"], "tier": t, "level": l}
                for k, (t, l) in DIALS.items()
            ],
        },
    )
    keep(d.parent / "inputs.json", cases)
    a = argparse.Namespace(
        **plan,
        jobs=jobs,
        tower_seed=plan["tower"],
        full=True,
        threads=1,
        skill="skilled",
        redo=False,
        only=None,
    )
    field.batch(d, cases, a)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("stage", choices=["grow", "trace", "score"])
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("specify at least one worker")
    if args.stage == "grow":
        grow(args.out, args.jobs)
    elif args.stage == "trace":
        trace(args.out)
    else:
        score(args.out)


def paired(u):
    return u["trigger"] == "strike" and any(n["ability"] == "shield" for n in u["nodes"])


def equipped(r):
    return r["board"] and any(paired(u) for u in r["board"]["team"])


def check_run(cmd):
    subprocess.run(list(map(str, cmd)), check=True)


def inputs(o, case, b):
    if case.startswith("hero-"):
        base = o / "leave"
    elif case in DIALS:
        base = o / "shield"
    else:
        base = o / "intake"
    part = base / "pool" / case / str(b)
    scores = base / "duels" / case / str(b)
    panel = o / "intake/base/fields" / str(b) / "check.json"
    lib, sample = part / "library.json", part / "sample.jsonl"
    seed = 9039999 + 137 * b
    info = read(part / "settings.json")
    if info != {
        "seed": 2100100 + 10000 * b,
        "tower_seed": 723091 + 7919 * b,
        "runs": 256,
        "grow": 0.35,
        "quick": False,
        "skill": "skilled",
        "sha": hashfile(lib),
    }:
        raise ValueError(f"{case} {b} growth mismatch")
    if read(scores / "fixed.settings") != {
        "seed": seed,
        "files": [hashfile(p) for p in (lib, sample, panel)],
    }:
        raise ValueError(f"{case} {b} stale fixed panels")
    rows = list(zip(stream(sample), stream(scores / "fixed.jsonl"), strict=True))
    assert len(rows) == 256
    for j, (r, s) in enumerate(rows):
        assert r["seed"] == s["seed"] == info["seed"] + j
        assert s["tests"] == (96 if r["board"] else 0)
        assert not r["cleared"] or r["board"]
    return lib, sample, panel, seed, rows


def reduce_stack(r, record):
    """Alter only the levels credited to the named stack on paired shields."""
    board = deepcopy(r["board"]["team"])
    assert r["seed"] == record["seed"]
    purchases = record["origins"]["purchases"]
    credits = record["origins"]["last"][1]
    stacks = 0
    carriers = 0
    for u, a in zip(board, credits, strict=True):
        assert u["trigger"] == a["trigger"]
        for n, m in zip(u["nodes"], a["nodes"], strict=True):
            keys = m["sources"]
            assert n["key"] == keys[0] and n["ability"] == m["ability"] and n["level"] == m["level"]
            if not paired(u) or n["ability"] != "shield":
                continue
            carriers += int(purchases[str(keys[0])] == "Custodian")
            qty = sum(purchases[str(x)] == "Custodian" for x in keys[1:])
            assert n["level"] >= 6 * qty + 1
            n["level"] -= 4 * qty
            stacks += qty
    return {"seed": r["seed"], "board": {"team": board}, "stacks": stacks, "carrier": carriers}


def trace_field(o, b, compute):
    lib, sample, panel, seed, rows = inputs(o, ACTUAL, b)
    if read(lib) != read(o / "intake/trial.json"):
        raise ValueError("unexpected library")
    d = o / "shield/origins" / str(b)
    d.mkdir(exist_ok=True, parents=True)
    teams, low, normal, lower = [
        d / name for name in ["teams.jsonl", "reduced.jsonl", "original.jsonl", "result.jsonl"]
    ]
    tower = sample.with_name("tower.json")
    trace_bin = field.ROOT / "examples/final_teams"
    check_bin = field.ROOT / "examples/yardstick"
    tag = d / "source.json"
    spec = {
        "files": [hashfile(path) for path in (lib, tower, sample, panel)],
        "seed": seed,
        "trigger": "strike",
        "ability": "shield",
        "donor": "Custodian",
        "level": 2,
    }
    keep(tag, spec)
    if compute and not (d / "done.json").exists():
        check_run([trace_bin, lib, tower, sample, teams, 1, "--ninth", "strike", "shield"])
        check_run([check_bin, lib, panel, sample, normal, seed, 1])
    selected = [(r, s) for r, s in rows if equipped(r)]
    assert list(stream(normal)) == [s for _, s in rows]
    altered = [reduce_stack(r, t) for (r, _), t in zip(selected, stream(teams), strict=True)]
    assert altered and any(r["stacks"] for r in altered)
    if compute and not (d / "done.json").exists():
        with low.open("w") as f:
            for a in altered:
                print(json.dumps(a), file=f)
        check_run([check_bin, lib, panel, low, lower, seed, 1])
    assert altered == list(stream(low))
    results = []
    for (_, s), a, z in zip(selected, altered, stream(lower), strict=True):
        assert z["seed"] == s["seed"] == a["seed"] and z["tests"] == s["tests"] == 96
        if not a["stacks"]:
            assert z == s
        results.append(
            {
                "seed": s["seed"],
                "block": b,
                "stacks": a["stacks"],
                "carrier": a["carrier"],
                "wins": s["wins"],
                "low": z["wins"],
                "change": (s["wins"] - z["wins"]) / 96,
            }
        )
    done = {p.name: hashfile(p) for p in [teams, normal, low, lower, tag]}
    if compute:
        keep(d / "done.json", done)
    assert done == read(d / "done.json")
    return results


def trace(o):
    for b in range(10):
        rs = trace_field(o, b, True)
        print(b, len(rs), sum(bool(q["stacks"]) for q in rs), flush=True)


def distance(sets):
    def j(a, b):
        return 1 - len(a & b) / len(a | b) if a or b else 0

    return fmean(j(a, b) for a, b in combinations(sets, 2)) if len(sets) > 1 else None


def residual(team):
    components = set()
    around = set()
    for u in team:
        if u["trigger"] != "strike":
            components.add(("when", u["trigger"]))
        for n in u["nodes"]:
            if n["ability"] == "shield":
                continue
            components.add(("what", n["ability"]))
            if paired(u):
                around.add(n["ability"])
    return components, around


def acted(r):
    return r["cleared"] and any(
        a["trigger"] == "strike" and a["fires"] and "shield" in a["useful"]
        for b in r["battles"][7:]
        for a in b["actors"]
    )


def vocabulary(c):
    return {t for h in c["heroes"] for t in (("when", h["trigger"]), ("what", h["ability"]))}


def field_summary(games, known):
    n = len(games)
    equipped_here = [(r, s) for r, s in games if equipped(r)]
    others = [(r, s) for r, s in games if r["board"] and not equipped(r)]
    winners = [r["board"]["team"] for r, s in equipped_here if r["cleared"]]
    rest = [residual(t) for t in winners]
    plain = sum(
        not any(n["ability"] in ("treant", "plague") for u in team for n in u["nodes"])
        for team in winners
    )

    def fixed(group):
        return sum(s["wins"] / s["tests"] for r, s in group)

    def won(group):
        return sum(r["cleared"] for r, s in group)

    def rate(a, b):
        return a / b if b else None

    assert won(equipped_here) + won(others) == won(games)
    return {
        "reach": (len(equipped_here) + len(others)) / n,
        "assembly": len(equipped_here) / n,
        "other": len(others) / n,
        "pairClear": won(equipped_here) / n,
        "otherClear": won(others) / n,
        "clear": won(games) / n,
        "actedClear": sum(acted(r) for r, s in games) / n,
        "pairFixed": fixed(equipped_here) / n,
        "otherFixed": fixed(others) / n,
        "fixed": (fixed(equipped_here) + fixed(others)) / n,
        "afterPair": rate(won(equipped_here), len(equipped_here)),
        "afterOther": rate(won(others), len(others)),
        "givenPair": rate(fixed(equipped_here), len(equipped_here)),
        "givenOther": rate(fixed(others), len(others)),
        "distance": distance([x for x, y in rest]),
        "nearby": distance([y for x, y in rest]),
        "oldDistance": distance([x & known for x, y in rest]),
        "oldNearby": distance([{tag for tag in y if ("what", tag) in known} for x, y in rest]),
        **{
            "paired_" + k: rate(sum(k in y for x, y in rest), len(rest))
            for k in (
                "grow",
                "thorns",
                "plague",
                "treant",
                "siphon",
                "bone",
                "bomb",
                "expose",
                "strength",
            )
        },
        "withoutSummon": rate(plain, len(winners)),
    }


def exposure(rows):
    stacks = [s for s in rows if s["stacks"]]
    no = [s for s in rows if not s["stacks"]]

    def rate(g, k="wins"):
        return fmean(s[k] / 96 for s in g) if g else None

    d = sum(s["change"] for s in rows)
    return {
        "stacked": len(stacks) / len(rows),
        "carrier": sum(bool(s["carrier"]) for s in rows) / len(rows),
        "fixedStack": rate(stacks),
        "fixedOther": rate(no),
        "limitedStack": rate(stacks, "low"),
        "bonus": d / len(stacks) if stacks else None,
        "bonusPerStart": d / 256,
    }


def effects(groups, comparisons):
    def avg(a):
        return fmean(a) if all(x is not None for x in a) else None

    copies = {
        k: [avg([groups[c][i][k] for c in COPIES]) for i in range(10)] for k in groups[ACTUAL][0]
    }
    groups = {**groups, "copies": [{k: v[i] for k, v in copies.items()} for i in range(10)]}
    for positive, negative in [*((case, "") for case in groups), *comparisons]:
        for k in groups[positive][0]:
            values = []
            for b in range(10):
                a = groups[positive][b][k]
                z = groups[negative][b][k] if negative else 0
                if a is not None and z is not None:
                    values.append(100 * (a - z))
            yield dict(
                case=positive,
                against=negative,
                metric=k,
                **(stats(values) if len(values) == 10 else {"n": len(values)}),
            )


def score(o):
    d = o / "shield"
    trial = read(o / "intake/trial.json")
    base = read(o / "intake/reference.json")
    cases, _ = study(base, trial)
    left, _ = study(trial)
    withdrawals = ["hero-" + h["name"] for h in trial["heroes"][len(base["heroes"]) :]]
    assert len(withdrawals) == 8
    for name in withdrawals:
        cases[name] = left[name]
    cases.update({k: library(trial, *v) for k, v in DIALS.items()})
    results = table(o / "intake/fields.csv") | table(o / "leave/less.csv") | table(d / "dials.csv")
    groups = {}
    for name, c in cases.items():
        data = []
        for i in range(10):
            lib, _, _, _, games = inputs(o, name, i)
            assert read(lib) == c
            r = field_summary(games, vocabulary(base))
            saved = results[name, i]
            for k in ("clear", "fixed"):
                assert abs(float(saved[k]) - r[k] * 100) < 0.006
            data.append(
                {**r, **{k: float(saved[k]) / 100 for k in ("strict_two", "draws", "pairShare")}}
            )
        groups[name] = data
        print(name, round(sum(x["assembly"] * 256 for x in data)), flush=True)
    save(
        d / "fields.csv",
        [dict(case=k, block=i, **q) for k, group in groups.items() for i, q in enumerate(group)],
    )
    comparison = [
        (ACTUAL, "current"),
        (ACTUAL, "copies"),
        *((ACTUAL, n) for n in withdrawals),
        ("level", ACTUAL),
        ("tier", ACTUAL),
        ("both", "tier"),
        ("both", "level"),
        ("both", ACTUAL),
    ]
    save(d / "effects.csv", list(effects(groups, comparison)))
    replay = [trace_field(o, b, False) for b in range(10)]
    assert sum(map(len, replay)) == sum(round(r["assembly"] * 256) for r in groups[ACTUAL])
    save(d / "donations.csv", [x for f in replay for x in f])
    data = [exposure(f) for f in replay]
    save(
        d / "stack.csv",
        [
            dict(metric=k, **stats(100 * x[k] for x in data))
            if all(x[k] is not None for x in data)
            else {"metric": k, "n": sum(x[k] is not None for x in data)}
            for k in data[0]
        ],
    )


if __name__ == "__main__":
    main()
