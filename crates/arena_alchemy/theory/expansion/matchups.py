"""One fixed schedule across the six libraries. See MATCHUPS.md."""

import argparse
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from field import ROOT
from proposals import keep, read
from shop_test import hashfile, stream

EXE = ROOT / "examples/matchups"
CASES = ("current", "expanded", "copies0", "copies1", "copies2", "copies3")
FIELDS = ("base", "proposal")
BLOCKS = range(10)
JOBS = list(product(FIELDS, BLOCKS, CASES))


def same_name(h):
    return re.sub(r"^copy[0-7]_", "", h)


def material(base, trial, lib, case, field):
    if trial["heroes"][: len(base["heroes"])] != base["heroes"]:
        raise ValueError("the proposal changed the parent")
    if len(trial["heroes"]) != len(base["heroes"]) + 8:
        raise ValueError("expected the eight test offers")
    if case not in CASES or field not in FIELDS:
        raise ValueError("unknown roster or panel")
    if case == "expanded":
        if lib != trial:
            raise ValueError("wrong proposed roster")
        return trial
    if {**lib, "heroes": base["heroes"]} != base:
        raise ValueError("the old definitions changed")
    old = {h["name"]: h for h in base["heroes"]}
    copies = lib["heroes"][len(old) :]
    if lib["heroes"][: len(old)] != base["heroes"] or len(copies) != (
        0 if case == "current" else 8
    ):
        raise ValueError("wrong comparison roster")
    for h in copies:
        n = same_name(h["name"])
        if n == h["name"] or old.get(n) != {**h, "name": n}:
            raise ValueError("copy changed the mechanics")
    if field == "base":
        return lib
    # Fights need the original and copied portraits and the opponents' new verbs.
    # No shop or roster is generated from this file.
    for k in ("abilities", "triggers"):
        if any(trial[k].get(name) != v for name, v in base[k].items()):
            raise ValueError("incompatible definition")
    return {**trial, "heroes": trial["heroes"] + copies}


def paths(out, field, b, case):
    i = out / "intake"
    d = out / "matchups"
    sample = i / "pool" / case / str(b)
    teams = sample / "sample.jsonl"
    lib = sample / "library.json"
    cfg = read(sample / "settings.json")
    assert hashfile(lib) == cfg["sha"] and cfg["runs"] == 256 and not cfg["quick"]
    grade = i / "duels" / case / str(b)
    anchor = i / "base/fields" / str(b) / "check.json"
    assert read(grade / "fixed.settings") == {
        "seed": 9039999 + b * 137,
        "files": list(map(hashfile, [lib, teams, anchor])),
    }
    panel = i / field / "fields" / str(b) / "check.json"
    c = material(read(i / "reference.json"), read(i / "trial.json"), read(lib), case, field)
    combined = d / "inputs" / field / f"{case}.json"
    keep(combined, c)
    f = d / "raw" / field / case / f"{b}.jsonl"
    ids = [b, *map(hashfile, [EXE, combined, panel, teams, grade / "fixed.jsonl"])]
    return f, ids, [combined, panel, teams], grade / "fixed.jsonl", cfg


def check(results, teams, grade, cfg, field):
    if [r["seed"] for r in results] != list(range(cfg["seed"], cfg["seed"] + cfg["runs"])):
        raise ValueError("climbs missing or reordered")
    for r, t, g in zip(results, teams, grade, strict=True):
        assert r["seed"] == t["seed"] == g["seed"]
        count = 48 if t["board"] else 0
        assert count * 2 == g["tests"]
        assert len(r["wins"]) == len(r["draws"]) == 4
        for w, d in zip(r["wins"], r["draws"], strict=True):
            assert len(w) == count and all(x in (0, 1, 2) for x in w)
            assert 0 <= d <= 2 * count - sum(w)
        if field == "base":
            assert (sum(r["wins"][0]), r["draws"][0]) == (g["wins"], g["draws"])


def load(out, job, compute=False):
    field, b, _case = job
    f, ids, args, grade, cfg = paths(out, *job)
    tag = f.with_suffix(".settings")
    if not f.exists() or not tag.exists() or read(tag) != ids:
        if not compute:
            raise ValueError(f"{job} needs a new replay")
        tag.unlink(missing_ok=True)
        f.parent.mkdir(exist_ok=True, parents=True)
        tmp = f.with_suffix(".part")
        subprocess.run([EXE, *args, tmp, str(b)], check=True)
        tmp.replace(f)
    data = list(stream(f))
    teams = list(stream(args[-1]))
    check(data, teams, stream(grade), cfg, field)
    keep(tag, ids)
    return data, teams


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("action", choices=("run", "score"))
    p.add_argument("--jobs", type=int, default=1)
    a = p.parse_args()
    if a.action == "run":
        # Write the small combined content files serially before starting the workers.
        for field, case in product(FIELDS, CASES):
            paths(a.out, field, 0, case)

        def run(job):
            load(a.out, job, True)
            print(*job, flush=True)

        with ThreadPoolExecutor(a.jobs) as ex:
            list(ex.map(run, JOBS))
    else:
        from expansion.matchup_stats import score

        score(a.out, JOBS, lambda job: load(a.out, job))


if __name__ == "__main__":
    main()
