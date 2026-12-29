"""Two offers in one real shop on floor three. The first four purchases are
ordinary heroes. Pick a one-question policy on two development towers and
apply it without any changes on a separate set of towers.
"""

import argparse
import hashlib
import json
import os
import subprocess
from collections import Counter
from pathlib import Path
from statistics import mean

from bridge import responses
from entry import variants
from field import ROOT
from observations import write
from pieces import interval
from shelves import pair

# Hold the starter constant inside each pair. The first four purchases always
# come from the regular T1 pool, independently of the offered pair.
TRIALS = {
    "entry-poison": ("push-pass3", "adjacent-tox"),
    "entry-rob": ("push-pass3", "adjacent-rob"),
    "rob-poison": ("adjacent-rob", "adjacent-tox"),
    "shield-poison": ("both-4_own", "adjacent-tox"),
    "shield-rob": ("both-4_own", "adjacent-rob"),
    "shield-entry": ("push-mark-pass", "both-4_own"),
    "two-shields": ("both-4_read", "both-4_own"),
    "thorns-poison": ("thorns-heal-strike-16", "adjacent-tox"),
    "poison-retort": ("adjacent-tox", "guard-riposte"),
    "wound-steal": ("wounded-thorn", "adjacent-rob"),
    "supply-shield": ("tax-any-strike-8", "both-4_own"),
    "entry-mark": ("push-mark-pass", "adjacent-tox"),
    "entry-step": ("push-mark-pass", "rearguard-step"),
    "body-step": ("arrival-both", "rearguard-step"),
    "cost-step": ("launder-strike-12", "rearguard-step"),
    "death-guard": ("near-death", "guard-riposte"),
}


def kits():
    v = {**variants(), **responses()}
    return {k: pair(v[j], v[z]) for k, (j, z) in TRIALS.items()}


def load_case(a, name, c, i, mode=None):
    path = a.out / name
    lib = path / "library.json"
    if a.compute and not lib.exists():
        path.mkdir(exist_ok=True, parents=True)
        lib.write_text(json.dumps(c, sort_keys=True))
    assert json.loads(lib.read_text()) == c
    test = [a.src / str(n) / "tower.json" for n in (i ^ 1, i)]
    raw = path / f"{i}.jsonl"
    record = path / f"{i}.json"
    n = a.n
    seed = a.seed + i * 2_000_000
    if mode is None:
        mode = "menu-follow" if a.follow else "menu"
        if a.rank:
            mode = mode.replace("menu", "rank")
    config = {
        "mode": mode,
        "seed": seed,
        "n": n,
        "hashes": [hashlib.sha256(p.read_bytes()).hexdigest() for p in (lib, *test)],
    }
    if a.compute and (
        not (record.exists() and raw.exists()) or json.loads(record.read_text()) != config
    ):
        record.unlink(missing_ok=True)
        env = os.environ.copy()
        env.pop("ALCHEMY_QUICK", None)
        subprocess.run(
            list(map(str, [ROOT / "examples/pieces", lib, *test, raw, n, seed, mode])),
            env=env,
            check=True,
        )
        record.write_text(json.dumps(config))
    assert json.loads(record.read_text()) == config
    rows = list(map(json.loads, raw.read_text().splitlines()))
    assert len({r["seed"] for r in rows}) == len(rows) == n
    assert min(r["seed"] for r in rows) >= seed and max(r["seed"] for r in rows) < seed + 2_000_000
    return rows


def flags(r, c, extended=False):
    roster = {h["name"]: h for h in c["heroes"]}
    heroes = [roster[n] for n in r["allies"]]
    result = set()
    counts = Counter()
    for h in heroes:
        counts[h["ability"]] += 1
        counts[h["trigger"]] += 1
        for act in c["abilities"][h["ability"]]["acts"]:
            if act["verb"] == "hit":
                counts["damage"] += 1
                counts["damage-" + h["trigger"]] += 1
            if act.get("thing") in ("body", "shield", "hp") and act["verb"] == "give":
                counts["defence"] += 1
    for k, n in counts.items():
        result.add(k)
        if n > 1:
            result.add("two-" + k)
    if extended:
        names = set(r["allies"])
        for flag, group in {
            "overheal": {"Physician", "Bat"},
            "plague": {"Injector", "Virus"},
            "keeps": {"Bat", "Physician", "Fighter"},
            "spent": {"Planter", "Ritualist"},
        }.items():
            if names.intersection(group):
                result.add(flag)
        if counts["start"] >= 3:
            result.add("three-start")
        if "Planter" in names or (counts["start"] >= 3 and "Ritualist" not in names):
            result.add("has-spare")
    return result


def view(rows, c, extended=False):
    return [
        (flags(r, c, extended), tuple(arm["won"] / arm["fights"] for arm in r["arms"]))
        for r in rows
    ]


def learn(dev, options):
    # No test data influences the cutoff, assignment, or reference policy.
    keys = sorted(set.union(*(values for values, _ in dev)))

    def best(s):
        return max((mean(x[j] for x in s), j) for j in options)

    base, fixed = best([x for _, x in dev])
    candidates = [(base, "", fixed, fixed)]
    for k in keys:
        yes = [x for f, x in dev if k in f]
        no = [x for f, x in dev if k not in f]
        if min(len(yes), len(no)) < 0.15 * len(dev):
            continue
        (hi, t), (lo, u) = best(yes), best(no)
        if t != u:
            candidates.append(((hi * len(yes) + lo * len(no)) / len(dev), k, t, u))
    gain, label, y, n = max(candidates)
    return label, y, n, fixed, round(100 * (gain - base), 2)


def assess(dev, rows, c, options, extended=False):
    label, y, n, fixed, fit = learn(dev, options)
    data = view(rows, c, extended)
    actions = [y if label in f else n for f, _ in data]
    values = [x for _, x in data]
    adaptive = [row[t] for t, row in zip(actions, values, strict=True)]
    retro = max(options, key=lambda j: mean(x[j] for x in values))

    def diff(j):
        return interval([q - x[j] for q, x in zip(adaptive, values, strict=True)])

    delta, lo, hi = diff(fixed)
    actual, bottom, top = diff(retro)

    def pp(v):
        return round(mean(v) * 100, 2) if v else None

    yes = [x[y] - x[n] for tags, x in data if label in tags]
    no = [x[y] - x[n] for tags, x in data if label not in tags]
    out = {
        "options": len(options),
        "shops": len(rows),
        "if": label,
        "yes": y,
        "no": n,
        "fixed": fixed,
        "training": fit,
        "present": len(yes),
        "absent": len(no),
        "when": pp(yes),
        "without": pp(no),
        **{"option" + str(k): pp([x[k] for x in values]) for k in range(3)},
        "policy": pp(adaptive),
        "gain": delta,
        "lo": lo,
        "hi": hi,
        "best": retro,
        "vsBest": actual,
        "low": bottom,
        "high": top,
    }
    if rows[0]["arms"][0]["later"]:
        for label in ("beat_five", "clear"):
            scores = [[int(arm["later"][label]) for arm in r["arms"]] for r in rows]
            choices = [s[j] for j, s in zip(actions, scores, strict=True)]
            out.update({label + str(i): pp([x[i] for x in scores]) for i in range(3)})
            out[label] = pp(choices)
            out[label + "Gain"], out[label + "Lo"], out[label + "Hi"] = interval(
                [q - s[fixed] for q, s in zip(choices, scores, strict=True)]
            )
    return out


def run(a):
    if a.tempo:
        from tempo import kits as clock

        dev = clock()
    elif a.more:
        from markets import kits as extra

        dev = extra()
    else:
        dev = kits()
    anchor = {}
    for name in a.only or list(dev):
        c = dev[name]
        if a.adjusted:
            from shelves import stats

            stats(c)
        rows = []
        for i in range(a.count):
            part = load_case(a, name, c, i)
            ids = [(r["seed"], r["allies"], r["other"]) for r in part]
            assert anchor.setdefault(i, ids) == ids
            rows.append(part)
        if a.dev:
            base = a.dev / name
            original = json.loads((base / "library.json").read_text())
            if a.adjusted:
                stats(original)
            assert original == c
            train = [
                json.loads(line)
                for p in sorted(base.glob("*.jsonl"))
                for line in p.read_text().splitlines()
            ]
            assert {r["seed"] for r in train}.isdisjoint(r["seed"] for block in rows for r in block)
            training = view(train, c, a.tempo)
            for i, rs in enumerate(rows if a.each else [[r for block in rows for r in block]]):
                for opts in ((1, 2), (0, 1, 2)):
                    yield {
                        "case": name,
                        "block": i if a.each else "all",
                        **assess(training, rs, c, opts, a.tempo),
                    }
        else:
            for opts in ((1, 2), (0, 1, 2)):
                out = {"case": name, "options": len(opts)}
                for i in range(2):
                    choice = learn(
                        view([r for block in rows for r in block], c, a.tempo)
                        if not i
                        else view(rows[0], c, a.tempo),
                        opts,
                    )
                    for k, v in zip(("if", "yes", "no", "fixed", "trainGain"), choice, strict=True):
                        out[k + str(i)] = v
                yield out


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--dev", type=Path)
    p.add_argument("--more", action="store_true")
    p.add_argument("--tempo", action="store_true")
    p.add_argument("--adjusted", action="store_true")
    p.add_argument("--rank", action="store_true")
    p.add_argument("--only", nargs="+")
    p.add_argument("--seed", type=int, default=228000000)
    p.add_argument("--n", type=int, default=160)
    p.add_argument("--count", type=int, default=2)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--follow", action="store_true")
    p.add_argument("--each", action="store_true")
    write(run(p.parse_args()))
