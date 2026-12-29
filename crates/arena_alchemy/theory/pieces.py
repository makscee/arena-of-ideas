"""Measure standalone value and two-piece interaction on the same naturally offered shops."""

import argparse
import json
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean, stdev

from field import ROOT
from observations import rate, write


def interval(xs):
    n = len(xs)
    delta = 1.96 * stdev(xs) / n**0.5 if n > 1 else 0
    return tuple(round(v * 100, 2) for v in (mean(xs), mean(xs) - delta, mean(xs) + delta))


def effects(records):
    # Arm bits: first slot, second slot. Neither, second only, first only, both.
    scores = [[a["won"] / a["fights"] for a in r["arms"]] for r in records]
    d = [w3 - w2 - w1 + w0 for w0, w1, w2, w3 in scores]
    v = [w3 - w2 for w0, w1, w2, w3 in scores]
    w = [w3 - w1 for w0, w1, w2, w3 in scores]
    result = {"shops": len(records)}
    for j, key in enumerate(("neither", "second", "first", "both")):
        result[key] = round(100 * mean(x[j] for x in scores), 2)
        result["real" + str(j)] = rate(r["arms"][j]["actual"] for r in records)
        if j in (1, 3):
            result["heard" + str(j)] = round(
                100 * mean(r["arms"][j]["heard"] / r["arms"][j]["fights"] for r in records), 2
            )
    for k, xs in [("interaction", d), ("adding", v), ("starter", w)]:
        result[k], result[k + "Lo"], result[k + "Hi"] = interval(xs)
    for j in (0, 1):
        for k in ("first", "second"):
            result[k + str(j + 1)] = rate(r[k][j] for r in records)
    return result


def compare(case, a):
    parts = sorted(p.parent for p in case.glob("*/settings.json"))
    assert (
        len(parts) >= 2
        and len({json.loads((p / "settings.json").read_text())["sha"] for p in parts}) == 1
    )
    rows = []
    for i, test in enumerate(parts):
        out = test / ("pieces-thin.jsonl" if a.thin else "pieces-full.jsonl")
        if a.compute:
            train = parts[(i + 1) % len(parts)]
            subprocess.run(
                [
                    ROOT / "examples/pieces",
                    test / "library.json",
                    train / "tower.json",
                    test / "tower.json",
                    out,
                    str(a.n),
                    str(a.seed + 2_000_000 * i),
                    "thin" if a.thin else "full",
                ],
                check=True,
            )
        with out.open() as f:
            rows.extend(json.loads(s) for s in f)
    return {"case": case.name, **effects(rows)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--n", type=int, default=320)
    p.add_argument("--seed", type=int, default=31_000_000)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--only", nargs="+")
    p.add_argument("--compute", action="store_true")
    p.add_argument("--thin", action="store_true")
    a = p.parse_args()
    cases = []
    for case in sorted(a.out.iterdir()):
        lib = case / "0/library.json"
        if not lib.exists() or a.only and case.name not in a.only:
            continue
        if any(h["name"] == "slot1" for h in json.loads(lib.read_text())["heroes"]):
            cases.append(case)
    with ThreadPoolExecutor(a.jobs) as ex:
        write(ex.map(lambda case: compare(case, a), cases))
