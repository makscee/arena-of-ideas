"""Which alternatives remain competitive overall and win against different teams?"""

import argparse
import json
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from field import ROOT
from observations import rate, write
from panels import rounded


def summarize(case):
    d = json.loads((case / "options.json").read_text())
    fs = 2 * d["test_reps"] * d["test"]

    def cross(t):
        return min(t["better"], t["worse"]) * 10 >= d["test"] and abs(t["gain"]) * 10 <= fs

    checks = d["checks"]
    listing = [(b["seed"], v) for b in checks for v in b["choices"]]
    result = {
        "case": case.name,
        "boards": len(checks),
        "noise": rate(cross(b["noise"]) for b in checks),
    }
    for kind in ("wire", "trigger", "front", "back"):
        subset = [v for _, v in listing if v["kind"] == kind]
        result[kind + "N"] = len(subset)
        result[kind] = rate(cross(v["test"]) for v in subset)
        result[kind + "Swing"] = rounded(
            100 * min(v["test"]["better"], v["test"]["worse"]) / d["test"] for v in subset
        )
        for k in (2, 3, 4):
            if kind in ("wire", "trigger"):
                rows = [v for v in subset if v["size"] == k]
                result[kind + str(k) + "N"] = len(rows)
                result[kind + str(k)] = rate(cross(v["test"]) for v in rows)
    # Choose which contrast to test from the training opponents only.
    selected = {}
    for seed, v in listing:
        if v["kind"] not in ("wire", "trigger"):
            continue
        t = v["train"]
        rank = (min(t["better"], t["worse"]), -abs(t["gain"]), t["delta"])
        key = seed, v["unit"]
        if key not in selected or rank > selected[key][0]:
            selected[key] = (rank, v)
    result["fused"] = len(selected)
    result["cross"] = rate(cross(v["test"]) for _, v in selected.values())
    result["coverage"] = rate(
        any(cross(v["test"]) and v["kind"] in ("wire", "trigger") for v in b["choices"])
        for b in checks
    )
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--boards", type=int, default=160)
    p.add_argument("--train", type=int, default=24)
    p.add_argument("--test", type=int, default=72)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--seed", type=int, default=81247)
    p.add_argument("--only", nargs="+")
    a = p.parse_args()

    def one(case):
        samples = sorted(case.glob("*/sample.jsonl"))
        if a.compute:
            subprocess.run(
                [
                    ROOT / "examples/options",
                    case / "0/library.json",
                    case / "options.json",
                    str(a.boards),
                    str(a.train),
                    str(a.test),
                    str(a.threads),
                    str(a.seed),
                    *samples,
                ],
                check=True,
            )
        return summarize(case)

    cases = [
        p
        for p in sorted(a.out.iterdir())
        if (p / "0/settings.json").exists() and (not a.only or p.name in a.only)
    ]
    with ThreadPoolExecutor(a.jobs) as ex:
        write(ex.map(one, cases))
