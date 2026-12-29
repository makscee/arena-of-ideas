"""One starter, frozen neighbours, fresh opening rows and battles. See ROSE.md."""

import argparse
import itertools
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.opening import get
from expansion.without import table
from field import batch
from proposals import keep, read
from shop_limits import final_teams, membership
from shop_pairs import save
from shop_starters import matrix, starters
from shop_stats import stats
from shop_test import hashfile, stream

SEED = 175610077
TOWER = 91737201
BLOCKS = 10
RUNS = 256
HERO = "Rose"


def materials(o):
    base = read(o / "intake/reference.json")
    full = read(o / "intake/trial.json")
    assert len(full["heroes"]) == 45 and full["heroes"][:37] == base["heroes"]
    assert starters(full) == starters(base) + [HERO] and len(starters(base)) == 10
    [h] = [q for q in full["heroes"] if q["name"] == HERO]
    assert (h["p"], h["hp"], h["level"], h["tier"], h["trigger"], h["ability"]) == (
        1,
        5,
        1,
        1,
        "strike",
        "thorns",
    )
    return base, full


def body(c, tier, p, hp, lvl):
    return {
        **c,
        "heroes": [
            dict(h, tier=tier, p=p, hp=hp, level=lvl) if h["name"] == HERO else h
            for h in c["heroes"]
        ],
    }


def eligible(k):
    return k["worked"] > 0 and k["better"] >= 2 and k["worse"] >= 2 and 2 * k["wins"] <= k["n"]


def order(k):
    p, hp, l = k["p"], k["hp"], k["level"]
    return k["draws"], k["instant"], abs(p - 1) + abs(hp - 5) + abs(l - 1), p, hp, l


def choose(results):
    return min((r for r in results if eligible(r)), key=order, default=None)


def group(p, hp, l, rows):
    n = sum(r["battles"] for r in rows)
    won = sum(r["win"] for r in rows)
    draws = sum(r["draw"] for r in rows)
    return {
        "p": p,
        "hp": hp,
        "level": l,
        "n": n,
        "wins": won,
        "draws": draws,
        "losses": n - draws - won,
        "better": sum(2 * r["win"] > r["battles"] for r in rows),
        "worse": sum(2 * (r["win"] + r["draw"]) < r["battles"] for r in rows),
        "instant": sum(r["first"] for r in rows),
        "worked": sum(r["worked"] for r in rows),
    }


def scan(o):
    base, full = materials(o)
    folder = o / "rose-tier"
    folder.mkdir(exist_ok=True, parents=True)
    old = starters(base)
    before = matrix(old, get(o / "intake/reference.json", "--pairs"))
    games = []
    tested = []
    with tempfile.TemporaryDirectory() as work:
        for p, h, l in itertools.product(range(1, 5), range(1, 11), range(1, 4)):
            f = Path(work) / f"{p}-{h}-{l}.json"
            keep(f, body(full, 1, p, h, l))
            pairs = matrix(starters(full), get(f, "--pairs"))
            if not all(pairs[k] == v for k, v in before.items()):
                raise ValueError("the incumbent matchup changed")
            rows = [pairs[HERO, name] for name in old]
            result = group(p, h, l, rows)
            assert result["n"] == 640
            tested.append({**result, "eligible": int(eligible(result))})
            games.extend({"p": p, "hp": h, "level": l, **r} for r in rows)
    best = choose(tested)
    keep(
        folder / "selection.json",
        {"n": len(tested), "passed": sum(v["eligible"] for v in tested), "best": best},
    )
    save(folder / "bodies.csv", tested)
    save(folder / "pairs.csv", games)
    print(read(folder / "selection.json"))


def cases(o):
    base, full = materials(o)
    selected = read(o / "rose-tier/selection.json")["best"]
    variants = {
        "current": base,
        "trial": full,
        "without": {**full, "heroes": [q for q in full["heroes"] if q["name"] != HERO]},
        "later": body(full, 2, 1, 5, 1),
        "stronger": body(full, 2, 2, 5, 2),
    }
    if selected:
        v = body(full, 1, selected["p"], selected["hp"], selected["level"])
        if v != full:
            variants["choice"] = v
    return variants


def grow(o, jobs):
    d = o / "rose-tier/pool"
    plans = cases(o)
    cfg = {
        "seed": SEED,
        "tower": TOWER,
        "blocks": BLOCKS,
        "runs": RUNS,
        "grow": 0.35,
        "quick": False,
    }
    keep(d / "index.json", {**cfg, "libraries": [{"case": k} for k in plans]})
    keep(d.parent / "inputs.json", plans)
    request = argparse.Namespace(
        **cfg,
        jobs=jobs,
        tower_seed=TOWER,
        full=True,
        threads=1,
        skill="skilled",
        redo=False,
        only=None,
    )
    batch(d, plans, request)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("action", choices=["scan", "grow", "score"])
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("need at least one worker")
    if args.action == "scan":
        scan(args.out)
    elif args.action == "grow":
        grow(args.out, args.jobs)
    else:
        score(args.out, args.jobs)


def outcomes(games):
    names = Counter()
    counts = Counter()
    for r in games:
        fights = r["battles"]
        assert len(fights) >= 2 and len(fights[0]["buys"]) == 1
        name = fights[0]["buys"][0]
        names[name] += 1
        counts["took"] += any(HERO in b["buys"] for b in fights)
        counts["rose1wins"] += name == HERO and fights[0]["won"] == "A"
        counts["mirror"] += fights[0]["mirror"] and fights[0]["won"] == "draw"
        for k, b in enumerate(fights):
            counts["fights"] += 1
            if k < 4:
                counts["opening"] += 1
                counts["fast"] += b["turns"] == 1
            if b["won"] == "draw":
                counts[("first", "second", "later")[min(k, 2)]] += 1
    n = len(games)
    total = counts["fights"]
    rose = names[HERO]
    return {
        "draw": 100 * (counts["first"] + counts["second"] + counts["later"]) / total,
        "first": 100 * counts["first"] / n,
        "second": 100 * counts["second"] / n,
        "later": 100 * counts["later"] / (total - 2 * n) if total > 2 * n else None,
        "cross": 100 * (counts["first"] - counts["mirror"]) / n,
        "mirror": 100 * counts["mirror"] / n,
        "quick": 100 * counts["fast"] / counts["opening"],
        "top": 100 * max(names.values()) / n,
        "concentration": 100 * sum(v * (v - 1) for v in names.values()) / (n * (n - 1)),
        "roseBuy": 100 * counts["took"] / n,
        "rose1": 100 * rose / n,
        "firstWin": 100 * counts["rose1wins"] / rose if rose else None,
        "clear": 100 * sum(r["cleared"] for r in games) / n,
    }, names


def measure(d, panels, plan, name, i, controls):
    src = d / "pool" / name / str(i)
    tests = d / "duels" / name / str(i)
    config = read(src / "settings.json")
    lib = src / "library.json"
    assert config == {
        "seed": SEED + 10000 * i,
        "tower_seed": TOWER + 7919 * i,
        "runs": RUNS,
        "grow": 0.35,
        "quick": False,
        "skill": "skilled",
        "sha": hashfile(lib),
    }
    assert read(lib) == plan
    assert read(tests / "fixed.settings") == {
        "seed": 9039999 + 137 * i,
        "files": list(map(hashfile, [lib, src / "sample.jsonl", panels / str(i) / "check.json"])),
    }
    traces = list(stream(src / "sample.jsonl"))
    assert [r["seed"] for r in traces] == list(range(config["seed"], config["seed"] + RUNS))
    results, purchases = outcomes(traces)
    assert set(purchases) <= set(starters(plan))
    expected = controls[name, i]
    for k, j in (("draw", "draws"), ("quick", "opening"), ("clear", "clear")):
        assert abs(results[k] - float(expected[j])) < 0.006, (k, j, results[k], expected[j])
    for k in ("pairShare", "strict_two", "fixed", "repeatUse"):
        results[k] = float(expected[k])
    if name not in ("without", "current"):
        teams = final_teams(src, d / "teams" / name / f"{i}.jsonl")
        roles = membership(plan, teams, traces)[HERO]
        results.update(
            rosePresent=roles["present"], roseActed=roles["acted"], roseTrigger=roles["heard"]
        )
    else:
        results.update(rosePresent=0, roseActed=0, roseTrigger=0)
    print(name, i, flush=True)
    return (
        {"case": name, "block": i, **results},
        [{"case": name, "block": i, "hero": h, "first": purchases[h]} for h in starters(plan)],
    )


def comparisons(rows, names):
    groups = {(q["case"], q["block"]): q for q in rows}
    full = {(name, i) for name in names for i in range(BLOCKS)}
    if set(groups) != full or len(groups) != len(rows):
        raise ValueError("need a complete trial")
    for a in names:
        for b in ("", "trial", "current", "without", "later"):
            if b == a:
                continue
            for key in rows[0]:
                if key in ("case", "block"):
                    continue
                vals = []
                for i in range(BLOCKS):
                    x = groups[a, i][key]
                    y = groups[b, i][key] if b else 0
                    if x is not None and y is not None:
                        vals.append(x - y)
                yield {
                    "case": a,
                    "against": b,
                    "metric": key,
                    **(stats(vals) if len(vals) == BLOCKS else {"n": len(vals)}),
                }


def score(o, jobs):
    d = o / "rose-tier"
    plans = cases(o)
    assert plans == read(d / "inputs.json")
    controls = table(d / "comparison.csv")
    work = [(name, i) for i in range(BLOCKS) for name in plans]

    def run(job):
        name, i = job
        return measure(d, o / "intake/base/fields", plans[name], name, i, controls)

    with ThreadPoolExecutor(jobs) as ex:
        results = list(ex.map(run, work))
    rows = [r for r, g in results]
    save(d / "fields.csv", rows)
    save(d / "first.csv", [q for r, g in results for q in g])
    save(d / "effects.csv", list(comparisons(rows, plans)))


if __name__ == "__main__":
    main()
