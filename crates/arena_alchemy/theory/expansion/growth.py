"""What does hearing Grow add beyond two amounts of stats? See GROW.md."""

import argparse
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import functools
import operator

from expansion.components import save
from field import ROOT
from proposals import keep, read
from shop_stats import stats
from shop_test import hashfile, stream

PROGRAM = ROOT / "examples/growth"
CASES = ("current", "six", "silent", "full")
CONTRASTS = (
    ("full", "silent"),
    ("full", "six"),
    ("silent", "six"),
    ("six", "current"),
    ("full", "current"),
)
EFFECTS = {
    "total": (4, 0),
    "direct": (1, 0),
    "signals": (4, 1),
    "hpFirst": (2, 1),
    "hpLast": (4, 3),
    "powerFirst": (3, 1),
    "powerLast": (4, 2),
    "hpAndSignal": (4, 5),
    "powerAndSignal": (4, 6),
}


def plan(root):
    c = read(root / "intake/trial.json")
    old = read(root / "intake/reference.json")
    if len(old["heroes"]) != 37 or c["heroes"][:37] != old["heroes"]:
        raise ValueError("the proposal must be appended to the current 37")
    six = {**c, "heroes": [h for h in c["heroes"] if h["ability"] != "grow"]}
    if len(six["heroes"]) != 43 or [h["name"] for h in c["heroes"] if h["ability"] == "grow"] != [
        "Folla",
        "Scavenger",
    ]:
        raise ValueError("wrong Grow carriers")
    return {"current": old, "six": six, "silent": c, "full": c}


def trial(root, fields, mode, block, case, compute):
    d = root / "growth"
    target = d / "raw" / case
    target.mkdir(exist_ok=True, parents=True)
    file = target / f"{block}.jsonl"
    record = file.with_suffix(".settings")
    ref = fields / str(block)
    check = ref / "check.json"
    n = 256 if mode == "rematch" else 384
    tmp = file.with_suffix(".part")
    if mode == "rematch":
        src = root / "intake/pool/expanded" / str(block)
        library, sample = src / "library.json", src / "sample.jsonl"
        assert read(library) == read(root / "intake/trial.json")
        args = [library, check, sample, tmp, 9039999 + 137 * block]
        inputs = [library, check, sample]
        seeds = [args[-1]]
    else:
        library = d / "inputs" / (case + ".json")
        practice = ref / "practice.json"
        assert hashfile(practice) != hashfile(check)
        tower = file.with_suffix(".tower")
        seeds = [316020100 + 10000 * block, 65001007 + 7919 * block]
        args = [library, practice, check, tmp, tower, seeds[0], n, seeds[1], case]
        inputs = [library, practice, check]
    program = PROGRAM.with_name("growth_targets") if case == "recipients" else PROGRAM
    manifest = {
        "mode": mode,
        "case": case,
        "block": block,
        "n": n,
        "seeds": seeds,
        "program": hashfile(program),
        "inputs": list(map(hashfile, inputs)),
    }
    if compute and not record.exists():
        prefix = [program] if case == "recipients" else [program, mode]
        subprocess.run(list(map(str, [*prefix, *args])), check=True)
        if sum(1 for _ in stream(tmp)) != n:
            raise ValueError("missing samples")
        tmp.replace(file)
        keep(
            record,
            {
                **manifest,
                "files": [hashfile(file)] + ([hashfile(tower)] if mode != "rematch" else []),
            },
        )
        print(case, block, n, flush=True)
    required = [hashfile(file)] + ([hashfile(tower)] if mode != "rematch" else [])
    if read(record) != {**manifest, "files": required}:
        raise ValueError(f"{case} {block} has different inputs")
    return file


def difference(record, first, second):
    def one(mask, k):
        return bool(mask & (1 << k))

    saved = lost = 0
    for mask, n in record["outcomes"]:
        if one(mask, first) and not one(mask, second):
            saved += n
        if one(mask, second) and not one(mask, first):
            lost += n
    return saved, lost


def validate(record, original, audit=None):
    if record["seed"] != original["seed"] or bool(record["n"]) != (
        "GrowthPower" in original.get("arms", {})
    ):
        raise ValueError("rematch coverage changed")
    if not record["n"]:
        return
    n = record["n"]
    assert n == original["tests"] == sum(v for _, v in record["outcomes"]) == 96
    assert len({k for k, _ in record["outcomes"]}) == len(record["outcomes"])
    assert all(0 <= k < 128 and v > 0 for k, v in record["outcomes"])
    assert record["board"]["grow"]
    assert record["board"]["old"] == bool(original["supply"] or original["summon"])
    for i in range(7):
        assert sum(d[i] for d in record["sides"]) == sum(
            v for k, v in record["outcomes"] if k & (1 << i)
        )
    if sum(d[4] for d in record["sides"]) != original["wins"]:
        raise ValueError("live wins did not reproduce")
    for i, k in ((5, "GrowthPower"), (6, "GrowthHp")):
        a, b, u, v = original["arms"][k][:4]
        if difference(record, 4, i) != (a + u, b + v):
            raise ValueError("the earlier component control failed")
        if [side[4] - side[i] for side in record["sides"]] != [a - b, u - v]:
            raise ValueError("initiatives disagree")
    if audit:
        if audit["seed"] != record["seed"] or audit["n"] != n:
            raise ValueError("different rematches in the recipient audit")
        masks = [0] * 16
        for mask, count in record["outcomes"]:
            masks[(mask >> 1) & 15] += count
        assert masks == audit["masks"]
        assert sum(audit["targets"]) == sum(x[0] for x in audit["possible"]) == n
        assert audit["hears"][0] == [record["signals"][k] for k in ("hp", "power")]
        assert audit["possible"][0][1:] == [0, 0]
        for j in (1, 2):
            assert sum(x[j] for x in audit["possible"]) == difference(record, 4, 1)[j - 1]
    for ear, i, j in [("hp", 2, 3), ("power", 3, 2)]:
        if not record["board"][ear]:
            assert not record["signals"][ear]
            # A node can target the other team. Every exception must be
            # reproduced with an actual enemy target and a matching ear.
            for a, b in [(i, 1), (4, j)]:
                events = (
                    []
                    if audit is None
                    else [e for e in audit["changes"] if e["on"] == a - 1 and e["off"] == b - 1]
                )
                assert difference(record, a, b) == (
                    sum(e["won"] for e in events),
                    sum(not e["won"] for e in events),
                )


def rematch(root, fields):
    out = []
    seen = []
    changes = []
    for i in range(10):
        file = trial(root, fields, "rematch", i, "boards", False)
        prior = root / f"intake/diagnosis/raw/expanded/{i}.jsonl"
        entries = []
        audit = trial(root, fields, "rematch", i, "recipients", False)
        for r, q, obs in zip(stream(file), stream(prior), stream(audit), strict=True):
            assert (obs["n"], obs["seed"]) == (r["n"], r["seed"])
            validate(r, q, obs)
            if r["n"]:
                entries.append(r)
                seen.append(
                    {
                        "block": i,
                        "seed": r["seed"],
                        **dict(
                            zip(
                                ("noGrant", "allied", "opposing", "both"),
                                obs["targets"],
                                strict=True,
                            )
                        ),
                        **dict(
                            zip(
                                ("ownHp", "ownPower", "enemyHp", "enemyPower"),
                                functools.reduce(operator.iadd, obs["hears"], []),
                                strict=True,
                            )
                        ),
                        "noHp": obs["neither"][0],
                        "noPower": obs["neither"][1],
                        **{
                            g + k: v
                            for g, part in zip(
                                ("neither", "us", "them", "each"), obs["possible"], strict=True
                            )
                            for k, v in zip(("Fights", "Saved", "Lost"), part, strict=True)
                        },
                    }
                )
                changes.extend({"block": i, "seed": r["seed"], **e} for e in obs["changes"])
        for group, choose in [
            ("all", lambda b: True),
            ("free", lambda b: not b["old"]),
            ("summons", lambda b: b["old"]),
            ("none", lambda b: not b["hp"] and not b["power"]),
            ("either", lambda b: b["hp"] or b["power"]),
            ("both", lambda b: b["hp"] and b["power"]),
            ("hp", lambda b: b["hp"] and not b["power"]),
            ("power", lambda b: b["power"] and not b["hp"]),
            ("freeEither", lambda b: not b["old"] and (b["power"] or b["hp"])),
            ("freeBoth", lambda b: not b["old"] and b["hp"] and b["power"]),
            ("folla", lambda b: b["folla"] and not b["scavenger"]),
            ("scavenger", lambda b: b["scavenger"] and not b["folla"]),
        ]:
            cohort = [r for r in entries if choose(r["board"])]
            for k, (a, b) in EFFECTS.items():
                impacts = [difference(r, a, b) for r in cohort]
                help_n = sum(h for h, _ in impacts)
                hurt_n = sum(h for _, h in impacts)
                m = sum(r["n"] for r in cohort)
                out.append(
                    {
                        "group": group,
                        "block": i,
                        "effect": k,
                        "teams": len(cohort),
                        "fights": m,
                        "saved": help_n,
                        "lost": hurt_n,
                        "points": 100 * (help_n - hurt_n) / m if m else None,
                        "perStart": 100 * (help_n - hurt_n) / (96 * 256),
                    }
                )
    assert sum(r["teams"] for r in out if r["group"] == "all" and r["effect"] == "signals") == 662
    save(root / "growth/rematches.csv", out)
    summaries = []
    for g, k in sorted({(r["group"], r["effect"]) for r in out}):
        rows = [r for r in out if r["group"] == g and r["effect"] == k]
        totals = {j: sum(r[j] for r in rows) for j in ("teams", "fights", "saved", "lost")}
        for m in ("points", "perStart"):
            summaries.append(
                {
                    "group": g,
                    "effect": k,
                    "metric": m,
                    **totals,
                    **stats(r[m] for r in rows if r[m] is not None),
                }
            )
    save(root / "growth/effects.csv", summaries)
    save(root / "growth/recipients.csv", seen)
    save(root / "growth/foreign.csv", changes)


def performance(rows, case, block):
    expected = 316020100 + 10000 * block
    if len(rows) != 384 or any(r["seed"] != expected + i for i, r in enumerate(rows)):
        raise ValueError("the growth cohort must include every new start")
    for r in rows:
        assert (r["fights"] >= 9) == (r["tests"] == 96) == bool(r["board"])
        assert r["tests"] in (0, 96) and 0 <= r["fixed"] <= r["tests"]
        assert not r["clear"] or r["fights"] == 10
        if case != "full":
            assert not r["last"]["hp"] and not r["last"]["power"]
        if case in ("current", "six"):
            assert not r["ever"] and not r["bought"] and not r["last"]["grow"]

    def pct(criterion):
        return 100 * fmean(bool(criterion(r)) for r in rows)

    def victories(predicate):
        return pct(lambda r: r["clear"] and predicate(r, r["last"]))

    def other(predicate):
        return victories(lambda r, a: not (a["supply"] or a["listener"]) and predicate(r, a))

    def linked(a):
        return a["hp"] or a["power"]

    def prior(a):
        return a["other_hp"] or a["other_power"]

    return {
        "case": case,
        "block": block,
        "starts": len(rows),
        "clear": pct(lambda r: r["clear"]),
        "fixed": 100 * fmean(r["fixed"] / 96 for r in rows),
        "reach": pct(lambda r: r["tests"]),
        "draws": 100 * sum(r["draws"] for r in rows) / sum(r["fights"] for r in rows),
        "opening": 100 * sum(r["fast"] for r in rows) / sum(r["early"] for r in rows),
        "purchased": pct(lambda r: r["bought"]),
        "fielded": pct(lambda r: r["ever"]),
        "stacked": pct(lambda r: r["stacked"]),
        "fused": pct(lambda r: r["fused"]),
        "rolled": pct(lambda r: r["rolled"]),
        "growth": victories(lambda r, a: a["grow"]),
        "link": victories(lambda r, a: linked(a)),
        "priorLink": victories(lambda r, a: prior(a)),
        "dual": victories(lambda r, a: r["final_hp"] and r["final_power"]),
        "away": other(lambda r, a: True),
        "awayGrowth": other(lambda r, a: a["grow"]),
        "awayLink": other(lambda r, a: linked(a)),
        "awayPriorLink": other(lambda r, a: prior(a)),
        "awayDual": other(lambda r, a: r["final_hp"] and r["final_power"]),
        "awayEither": other(lambda r, a: r["final_hp"] or r["final_power"]),
        "awayNoListener": other(lambda r, a: not r["final_hp"] and not r["final_power"]),
        "awayHp": other(lambda r, a: a["hp"]),
        "awayPower": other(lambda r, a: a["power"]),
        "awayBoth": other(lambda r, a: a["hp"] and a["power"]),
        "awayBothActive": other(lambda r, a: a["hp_ear"] and a["power_ear"]),
        "awayNewOnly": other(lambda r, a: linked(a) and not prior(a)),
        "awayGrowthEither": other(lambda r, a: a["grow"] and (r["final_hp"] or r["final_power"])),
    }


def worlds(root, fields):
    rows = []
    for i, case in product(range(10), CASES):
        p = trial(root, fields, "world", i, case, False)
        rows.append(performance(list(stream(p)), case, i))
    if (
        len(
            {
                hashfile(root / f"growth/raw/{case}/{i}.tower")
                for case, i in product(CASES, range(10))
            }
        )
        != 40
    ):
        raise ValueError("two worlds shared an identical opponent pool")
    save(root / "growth/worlds.csv", rows)
    estimates = []
    for k in rows[0]:
        if k in ("starts", "case", "block"):
            continue
        for a, b in [*((case, "level") for case in CASES), *CONTRASTS]:
            left = [r[k] for r in rows if r["case"] == a]
            right = [0] * 10 if b == "level" else [r[k] for r in rows if r["case"] == b]
            estimates.append(
                {
                    "case": a,
                    "against": b,
                    "metric": k,
                    **stats(x - y for x, y in zip(left, right, strict=True)),
                }
            )
    save(root / "growth/estimates.csv", estimates)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("fields", type=Path)
    parser.add_argument("mode", choices=("world", "rematch", "score"))
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    for case, c in plan(args.root).items():
        keep(args.root / f"growth/inputs/{case}.json", c)
    if args.mode == "score":
        rematch(args.root, args.fields)
        worlds(args.root, args.fields)
        return
    cases = CASES if args.mode == "world" else ("boards", "recipients")
    with ThreadPoolExecutor(args.jobs) as ex:
        jobs = [
            ex.submit(trial, args.root, args.fields, args.mode, i, case, True)
            for i in range(10)
            for case in cases
        ]
        for j in jobs:
            j.result()
    (rematch if args.mode == "rematch" else worlds)(args.root, args.fields)


if __name__ == "__main__":
    main()
