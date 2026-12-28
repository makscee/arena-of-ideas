"""Held-out opening recommendations over a stronger, starter-specific shop alternative.

Each test uses the same helpers and two independent training/validation towers.
A comparison can pick its own best T2 for its starting unit. Its early value
is measured over all 16 test opponents and both initiatives. Later choices are
legal adaptive play on the single actual run if continuation is requested.
"""

import argparse
import hashlib
import json
import os
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import mean

from after import summarize
from bridge import cases
from cross import motors
from field import ROOT
from front import leads
from observations import rate, write
from pieces import effects, interval

# Frozen from the first exploratory grid. Include counterexamples, narrow
# bets, a range of responses to a new front and two generic controls.
CHECK = [
    "adjacent-rob",
    "adjacent-tox",
    "wounded-thorn",
    "pass-rob",
    "pass-cash",
    "push-pass3",
    "push-mark-pass",
    "push-shift",
    "push-mark",
    "push-inherit",
    "near-death",
    "near-next",
    "shield-hit-keep-12",
    "thorns-heal-strike-16",
    "tax-any-strike-8",
    "block-near-strike-12",
    "launder-strike-12",
    "enemy-small",
    "guard-riposte",
]
HEROES = [
    "tax-any-strike-8",
    "wait-any-strike-8",
    "tax-any-keep-8",
    "push-mark",
    "push-mark-pass",
    "push-pass3",
    "push-shift",
    "launder-strike-12",
    "block-near-strike-12",
    "thorns-heal-strike-16",
    "shield-hit-keep-12",
]


def confirmed():
    from bridge import responses

    pool = {**motors(), **leads(), **responses()}
    return {k: pool[k] for k in HEROES}


def read(path):
    return [json.loads(x) for x in path.read_text().splitlines()]


def effects_on(rows):
    # The usual interaction formula applies to a fixed alternative. With a
    # starter-specific substitute it describes the two buying decisions instead.
    if rows[0]["arms"][0]["later"]:
        r = summarize("", rows)
        del r["case"]
    else:
        r = effects(rows)
    r["adjust"] = rate(r["other2"] != r.get("adjusted", r["other2"]) for r in rows)
    return r


def run(k, c, i, a):
    d = a.out / k
    d.mkdir(parents=True, exist_ok=True)
    lib = d / "library.json"
    blob = json.dumps(c, sort_keys=True)
    if a.compute and not lib.exists():
        lib.write_text(blob)
    assert lib.read_text() == blob
    towers = [a.field / str(j) / "tower.json" for j in (i ^ 1, i)]
    raw = d / f"{i}.jsonl"
    record = d / f"{i}.json"
    seed = a.seed + i * 2_000_000
    policy = {
        "mode": a.mode,
        "seed": seed,
        "n": a.n,
        "towers": [hashlib.sha256(p.read_bytes()).hexdigest() for p in towers],
    }
    if a.compute and (
        not record.is_file() or not raw.is_file() or json.loads(record.read_text()) != policy
    ):
        record.unlink(missing_ok=True)
        env = os.environ.copy()
        env.pop("ALCHEMY_QUICK", None)
        subprocess.run(
            list(map(str, [ROOT / "examples/pieces", lib, *towers, raw, a.n, seed, a.mode])),
            env=env,
            check=True,
        )
        record.write_text(json.dumps(policy))
    assert json.loads(record.read_text()) == policy
    r = read(raw)
    assert len({x["seed"] for x in r}) == len(r) == a.n
    assert min(x["seed"] for x in r) >= seed and max(x["seed"] for x in r) < seed + 2_000_000
    return r


def tests(a):
    if a.fit:
        from entry import comparisons, variants

        rows = comparisons() if a.matched else variants()
    elif a.guest:
        rows = confirmed()
    else:
        rows = cases(a.only or CHECK)
    anchor = {}
    for k, c in rows.items():
        if (
            (a.fit or a.guest)
            and a.only
            and k not in a.only
            or a.starters
            and k.split("_")[0] not in a.starters
        ):
            continue
        samples = []
        for i in range(a.count):
            part = run(k, c, i, a)
            ids = [(r["seed"], r["other1"], r["filler"]) for r in part]
            assert anchor.setdefault(i, ids) == ids
            samples += part
            if a.each:
                yield {"case": k, "block": i, **effects_on(part)}
        if not a.each:
            yield {"case": k, **effects_on(samples)}


def advise(a):
    # Train a one-line buy/pass rule on the 2 old screens. Never feed an
    # opponent, even a class label for it, to this decision.
    by_listener = defaultdict(list)
    for k in cases(a.only or CHECK):
        opener, listener = k.split("_")
        by_listener[listener].append(opener)
    for listener, openers in by_listener.items():
        choices = {}
        actual = {}
        truth = None
        for starter in openers:
            k = starter + "_" + listener
            dev = []
            for arm in ("forward", "reverse"):
                dev += read(a.development / arm / ("b-" + k) / "full.jsonl")

            def delta(r):
                base, plus = r["arms"][2:]
                assert base["fights"] == plus["fights"]
                return (plus["won"] - base["won"]) / plus["fights"]

            choices[starter] = mean(map(delta, dev))
            test = []
            for i in range(a.count):
                test += read(a.out / k / f"{i}.jsonl")
            ids = [r["seed"] for r in test]
            if truth is None:
                truth = ids
            assert truth == ids
            actual[starter] = list(map(delta, test))
        yes = [name for name in openers if choices[name] > 0]
        fixed = mean(choices.values()) > 0
        # Same seed gives the same helpers across all 12 donors. Keep it
        # together as one observation. Never count duel repetitions as shops.
        improvement = []
        adaptive = []
        common = []
        for j in range(len(truth)):
            u = mean((k in yes) * actual[k][j] for k in openers)
            v = mean(actual[k][j] for k in openers)
            improvement.append(u - fixed * v)
            adaptive.append(u)
            common.append(v)
        gain, lo, hi = interval(improvement)
        oracle = mean(adaptive) - max(0, mean(common))

        def pp(q):
            return round(100 * q, 2)

        yield {
            "case": listener,
            "tested": len(truth),
            "openers": len(openers),
            "buy": len(yes),
            "if": " ".join(yes),
            "fixed": "buy" if fixed else "pass",
            "always": pp(mean(common)),
            "tailored": pp(mean(adaptive)),
            "gain": gain,
            "lo": lo,
            "hi": hi,
            "vsBestFixed": pp(oracle),
            "newYes": " ".join(k for k in openers if mean(actual[k]) > 0.03),
            "newNo": " ".join(k for k in openers if mean(actual[k]) < -0.03),
        }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("field", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--development", type=Path)
    p.add_argument("--seed", type=int, default=167000000)
    p.add_argument("--n", type=int, default=120)
    p.add_argument("--count", type=int, default=2)
    p.add_argument("--only", nargs="+")
    p.add_argument("--starters", nargs="+")
    p.add_argument(
        "--mode", choices=["full", "adaptive", "all", "continue", "all-follow"], default="adaptive"
    )
    p.add_argument("--guest", action="store_true")
    p.add_argument("--fit", action="store_true")
    p.add_argument("--matched", action="store_true")
    p.add_argument("--compute", action="store_true")
    p.add_argument("--each", action="store_true")
    a = p.parse_args()
    write(advise(a) if a.development else tests(a))
