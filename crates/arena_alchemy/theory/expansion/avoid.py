"""What if I pass every offer carrying one of the two usual engines?

Run real shops with those offers declined. See DEATHS.md. Uses the same
practice, hidden and scoring panels for every library, all drawn from
the original game. No live rule or offer probability is changed.
"""

import argparse
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import pool
from expansion.components import save
from field import ROOT
from proposals import keep, read
from shop_stats import stats
from shop_test import hashfile, stream

KERNEL = ROOT / "examples/avoid"
PAIR = ["treant", "plague"]
DEV = ["current", "health", "healthHoly", "late"]
COPIES = [f"copies{i}" for i in range(4)]
CONTRASTS = {
    "skipCost": ("open", "pass"),
    "ownTokens": ("open", "noOwn"),
    "listenerWithout": ("pass", "passSilent"),
    "enemyTokensWithout": ("pass", "passOrdinary"),
    "ordinaryWithout": ("passOrdinary", "passSilent"),
}
METRICS = [
    "fixed",
    "clear",
    "reach",
    "vsBare",
    "vsSupply",
    "pairClear",
    "otherClear",
    "actedClear",
    "inactiveClear",
    "neitherClear",
    "growthClear",
    "anyClear",
    "buyEarly",
    "any9",
    "growth9",
]


def arms(c):
    settings = [["open", False, 15], ["pass", True, 15]]
    if any(h["trigger"] == "anydeath" for h in c["heroes"]):
        settings.extend([["noOwn", False, 11], ["passOrdinary", True, 3], ["passSilent", True, 0]])
    return settings


def score(rows, decline, mask, c, seed, n, panel):
    denied = {h["name"] for h in c["heroes"] if h["ability"] in PAIR}
    ears = {h["name"] for h in c["heroes"] if h["trigger"] == "anydeath"}
    supplies = lambda team: any(node["ability"] in PAIR for u in team for node in u["nodes"])
    counts = [2 * sum(supplies(o["team"]) == j for o in panel) for j in (0, 1)]
    per = sum(counts)
    assert len(rows) == n and per > 0
    early = 0
    for i, r in enumerate(rows):
        assert r["seed"] == seed + i and (r["floors"] >= 9) == bool(r["tests"])
        assert r["tests"] in (0, per) and 0 <= r["fixed"] <= r["tests"]
        assert not r["pair9"] or r["floors"] >= 9
        assert not r["pair_active"] or r["floors"] >= 8
        assert [x[0] for x in r["versus"]] == (counts if r["tests"] else [0, 0])
        assert sum(x[1] for x in r["versus"]) == r["fixed"]
        if decline:
            assert not r["supply"] and not any(h in denied for _, h in r["purchases"])
        if mask == 0 or not ears:
            assert r["heard"] == 0
        early += any(h in ears and floor <= 6 for floor, h in r["purchases"])

    def pct(f):
        return 100 * fmean(f(r) for r in rows)

    d = {
        "starts": n,
        "reach": pct(lambda r: bool(r["tests"])),
        "fixed": pct(lambda r: r["fixed"] / per),
        "clear": pct(lambda r: r["cleared"]),
        "pairClear": pct(lambda r: r["cleared"] and r["pair9"]),
        "otherClear": pct(lambda r: r["cleared"] and not r["pair9"]),
        "actedClear": pct(lambda r: r["cleared"] and r["pair_active"]),
        "inactiveClear": pct(lambda r: r["cleared"] and not r["pair_active"]),
        "neitherClear": pct(lambda r: r["cleared"] and not (r["pair9"] or r["pair_active"])),
        "growth9": pct(lambda r: r["grow"]),
        "any9": pct(lambda r: r["any"]),
        "growthClear": pct(lambda r: r["used"] and r["cleared"]),
        "buyEarly": 100 * early / n,
        "anyClear": pct(lambda r: r["heard"] > 0 and r["cleared"]),
        "natural": pct(lambda r: r["cleared"] and not (r["supply"] or r["listen"])),
        "returns": pct(lambda r: r["returned"]),
        "dropped": fmean(r["drops"] for r in rows),
        "initialDeclines": fmean(r["declined"] for r in rows),
    }
    for a, b in (("pairClear", "otherClear"), ("actedClear", "inactiveClear")):
        assert abs(d[a] + d[b] - d["clear"]) < 1e-10
        assert d["neitherClear"] <= d[b]
    for j, key in enumerate(["vsBare", "vsSupply"]):
        d[key] = pct(lambda r, j=j: r["versus"][j][1] / counts[j]) if counts[j] else None
        d[key + "Enemies"] = counts[j] // 2
    return d


def generate(job):
    out, fields, case, block, jobs, size, seed = job
    config = out / "inputs" / (case + ".json")
    c = read(config)
    paths = [fields / str(block) / (s + ".json") for s in ("practice", "test", "check")]
    assert len(set(map(hashfile, paths))) == 3
    runs = out / "raw" / case / f"{block}.jsonl"
    runs.parent.mkdir(exist_ok=True, parents=True)
    spec = arms(c)
    fingerprint = {
        "seed": seed,
        "n": size,
        "arms": spec,
        "decline": PAIR,
        "content": hashfile(config),
        "kernel": hashfile(KERNEL),
        "panels": list(map(hashfile, paths)),
    }
    tag = runs.with_suffix(".settings")
    if not (runs.exists() and tag.exists() and read(tag) == fingerprint):
        tmp = runs.with_suffix(".part")
        tag.unlink(missing_ok=True)
        cmd = [KERNEL, config, *paths, tmp, seed, size, jobs, json.dumps(PAIR), json.dumps(spec)]
        subprocess.run(list(map(str, cmd)), check=True)
        tmp.replace(runs)
        keep(tag, fingerprint)
    grouped = {k: [] for k, _, _ in spec}
    for key, r in stream(runs):
        grouped[key].append(r)
    panel = read(paths[-1])["floors"][8]
    rows = {key: score(grouped[key], skip, bits, c, seed, size, panel) for key, skip, bits in spec}
    print(case, block, size, "starts ×", len(rows), "policies", flush=True)
    return case, block, rows


def compare(records, groups):
    by = {(r["case"], r["block"], r["arm"]): r for r in records}
    blocks = sorted({b for _, b, _ in by})
    measurements = {}
    for (case, i, arm), r in by.items():
        for key in METRICS:
            measurements[case, arm, key, i] = r[key]
    if set(COPIES) <= set(groups):
        for i, k, a in product(blocks, METRICS, ["pass", "open"]):
            observed = [measurements[j, a, k, i] for j in COPIES]
            measurements["copies", a, k, i] = None if None in observed else fmean(observed)
    added = ["copies"] if set(COPIES) <= set(groups) else []
    for case, i, metric in product([*groups, *added], blocks, METRICS):
        for label, (a, b) in CONTRASTS.items():
            va = measurements.get((case, a, metric, i))
            vb = measurements.get((case, b, metric, i))
            if va is not None and vb is not None:
                measurements[case, label, metric, i] = va - vb
    for case, arm, metric in sorted({(x, y, k) for x, y, k, _ in measurements}):
        alternatives = ["current", "copies", "healthHoly"]
        for comparator in [
            "level",
            *[v for v in alternatives if v != case and v in groups + added],
        ]:
            vals = []
            for i in blocks:
                x = measurements.get((case, arm, metric, i))
                y = 0 if comparator == "level" else measurements.get((comparator, arm, metric, i))
                if x is not None and y is not None:
                    vals.append(x - y)
            if vals:
                yield dict(case=case, arm=arm, metric=metric, against=comparator, **stats(vals))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("fields", type=Path)
    parser.add_argument("--intake", action="store_true")
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    base = args.out
    if args.intake:
        base = base / "intake"
        cases, _ = pool.study(read(base / "reference.json"), read(base / "trial.json"))
        blocks = range(4, 10)
        size = 192
        start = 93273013
    else:
        cases = {
            k: read(base / "refinements/pool" / k / "0/library.json") for k in [*DEV, "quarter"]
        }
        cases.update(
            {k: read(base / "carry/pool" / k / "0/library.json") for k in ("health7", "half")}
        )
        blocks = range(3)
        size = 112
        start = 91475031
    out = base / "avoid"
    out.mkdir(exist_ok=True, parents=True)
    for k, c in cases.items():
        keep(out / "inputs" / (k + ".json"), c)
    tasks = [(out, args.fields, k, i, 1, size, start + 150011 * i) for i in blocks for k in cases]
    with ThreadPoolExecutor(args.jobs) as ex:
        results = list(ex.map(generate, tasks))
    rows = [dict(case=k, block=i, arm=arm, **r) for k, i, d in results for arm, r in d.items()]
    save(out / "fields.csv", rows)
    save(out / "effects.csv", list(compare(rows, list(cases))))


if __name__ == "__main__":
    main()
