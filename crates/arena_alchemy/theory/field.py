"""Issue 193 • reproducible counterfactuals on the simulator branch. No release data."""

import argparse
import concurrent.futures
import hashlib
import json
import os
import subprocess
import time
from pathlib import Path

from library import library

# Frozen after two passes of guest.py --home 2 [--number-only], seed 4127.
# Store the actual inputs. Changes to the engine must not silently retune the controls.
AMOUNTS = (
    [3, 10, 21, 20, 8, 10, 8, 13, 7, 8, 12, 3, 17, 14, 4],
    [5, 9, 6, 7, 5, 10, 5, 8, 13, 3, 4, 5, 4],
)
FREQUENCY = (
    [8, 11, 18, 13, 10, 8, 8, 13, 8, 7, 8, 8, 19, 13, 8],
    [5, 9, 6, 8, 5, 10, 4, 8, 13, 2, 4, 5, 4],
)
ROOT = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "release"


def control(freq=False):
    c = library({"leave": 0})
    tm, aw = FREQUENCY if freq else AMOUNTS
    t = {k: v for k, v in c["triggers"].items() if "hear" in v}
    for d, n in zip(t.values(), tm, strict=True):
        d["mult"] = [n, 8]
    if freq:
        for i, k in ((0, 3), (7, 2), (13, 3)):
            t[f"x{i}"]["hear"]["every"] = k
    for d, n in zip(c["abilities"].values(), aw, strict=True):
        d["worth"] = [n, 8]
    return c


def put(c, **changes):
    for k, v in changes.items():
        if isinstance(v, dict):
            c[k].update(v)
        else:
            c[k] = v
    return c


def starters(c, profile):
    for h in c["heroes"]:
        if h["tier"] == 1:
            h["p"], h["hp"] = profile[h["name"]]
    return c


def first_pass():
    variants = {"numbers": control(), "frequency": control(True), "raw": library()}
    for key, changes in {
        "half": {"law": {"leave": 4}},
        "copy": {"law": {"pipe": False}},
        "self": {"law": {"alone": True}},
        "summon-back": {"summon_at": "back"},
        "half-repeat": {"reaction": "half"},
        "two": {"max_abilities": 2},
        "four": {"max_abilities": 4},
        "early-fatigue": {"fatigue_turn": 5, "fatigue_percent": 10},
        "late-fatigue": {"fatigue_turn": 11},
        "raise": {"law": {"still": False}},
        "wide": {"team_size": 6},
        "compact": {"team_size": 4},
    }.items():
        variants[key] = put(control(), **changes)
    for hp in (6, 7, 8, 9, 11):
        c = control()
        for h in c["heroes"]:
            if h["tier"] == 1:
                h["hp"] = hp
        variants[f"hp{hp}"] = c
    for case in (
        "all-hear",
        "second",
        "rare",
        "unbound",
        "small",
        "same-bell",
        "honest",
        "linear",
        "no-summon-range",
        "thin",
        "close-hit",
    ):
        c = control()
        for k, d in c["triggers"].items():
            if "hear" not in d:
                continue
            h = d["hear"]
            if case == "all-hear":
                h["who"] = "any"
            if case == "second":
                h["every"] = 2
            if case == "rare" and k in ("x0", "x13"):
                h["every"] = 2
            if case == "unbound":
                d["mult"] = [8, 8]
            if case == "small":
                d["mult"] = [4, 8]
            if case == "same-bell" and h["on"] in ("power", "hp", "shield", "marks", "plague"):
                h.pop("take", None)
            if case == "honest":
                d["mult"][0] = min(8, d["mult"][0])
            if case == "linear":
                h.pop("take", None)
            if case == "no-summon-range" and h["on"] == "body":
                h.update(whose="ours", who="near")
            if case == "thin" and h["on"] in ("dies", "hurt", "strikes", "body"):
                d["mult"] = [2, 8]
            if case == "close-hit" and k == "x0":
                h["who"] = "opposite"
        variants[case] = c
    return variants


def run_trial(
    folder, c, seed, tower_seed, runs, threads, scale, quick, skill="skilled", recalc=False
):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    data, tower, sample, meta = [
        folder / x for x in ("library.json", "tower.json", "sample.jsonl", "settings.json")
    ]
    blob = json.dumps(c, sort_keys=True, indent=2) + "\n"
    config = {
        "seed": seed,
        "tower_seed": tower_seed,
        "runs": runs,
        "grow": scale,
        "quick": quick,
        "skill": skill,
        "sha": hashlib.sha256(blob.encode()).hexdigest(),
    }
    if not recalc and meta.exists() and sample.exists() and json.loads(meta.read_text()) == config:
        return
    meta.unlink(missing_ok=True)
    data.write_text(blob)
    env = os.environ.copy()
    env.pop("ALCHEMY_QUICK", None)
    if quick:
        env["ALCHEMY_QUICK"] = "1"

    def call(*args):
        subprocess.run(list(map(str, args)), stdout=subprocess.DEVNULL, check=True, env=env)

    call(
        ROOT / "balance",
        "--content",
        data,
        "--threads",
        threads,
        "tower",
        "--seed",
        tower_seed,
        "--keep",
        16,
        "--scale",
        scale,
        "--out",
        tower.resolve(),
    )
    call(ROOT / "examples/probe", data, tower, sample, runs, seed, threads, skill)
    meta.write_text(json.dumps(config, indent=2) + "\n")


def batch(out, cases, a):
    begin = time.monotonic()

    def one(name, c, block):
        target = out / name / str(block)
        run_trial(
            target,
            c,
            a.seed + block * 10000,
            a.tower_seed + 7919 * block,
            a.runs,
            a.threads,
            a.grow,
            not a.full,
            a.skill,
            a.redo,
        )
        print(f"{time.monotonic() - begin:6.1f}s  {name}  {block}", flush=True)

    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        jobs = [
            ex.submit(one, n, c, b)
            for b in range(a.blocks)
            for n, c in cases.items()
            if not a.only or n in a.only
        ]
        if not jobs:
            raise ValueError("No matching conditions")
        for task in concurrent.futures.as_completed(jobs):
            task.result()


def args():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--suite", default="first")
    p.add_argument("--only", nargs="+")
    p.add_argument("--runs", type=int, default=240)
    p.add_argument("--blocks", type=int, default=2)
    p.add_argument("--grow", type=float, default=0.25)
    p.add_argument("--seed", type=int, default=41000)
    p.add_argument("--tower-seed", type=int, default=5201)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--threads", type=int, default=2)
    p.add_argument("--full", action="store_true")
    p.add_argument("--redo", action="store_true")
    p.add_argument("--skill", default="skilled", choices=["skilled", "careful", "careless"])
    return p.parse_args()


if __name__ == "__main__":
    a = args()
    if a.suite == "first":
        cases = first_pass()
    else:
        import candidates

        cases = candidates.suite(a.suite)
    batch(a.out, cases, a)
