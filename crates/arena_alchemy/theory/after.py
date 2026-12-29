"""Follow four matched purchases past their early battle. Legal adaptive shops from floor 4."""

import argparse
import json
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from cross import motors
from field import ROOT
from front import leads
from observations import rate, write
from pieces import effects, interval

CASES = [
    "tax-any-start-5",
    "tax-any-strike-8",
    "wait-any-strike-8",
    "tax-any-keep-8",
    "push-shift",
    "push-lead",
    "still-lead",
    "still-hurt",
    "heir-power",
    "arrival-both",
    "launder",
    "loan-clean",
    "block-near-strike-8",
    "thorns-heal-strike-12",
]


def summarize(name, rows):
    result = {"case": name, **effects(rows)}
    for key in (
        "fifth",
        "beat_five",
        "ninth",
        "clear",
        "used_trigger",
        "fused_trigger",
        "kept_pair",
    ):
        for i in range(4):
            result[key + str(i)] = rate(r["arms"][i]["later"][key] for r in rows)
        diffs = [int(r["arms"][3]["later"][key]) - int(r["arms"][2]["later"][key]) for r in rows]
        result[key + "Delta"], result[key + "Lo"], result[key + "Hi"] = interval(diffs)
    return result


def compare(name, a, env, v):
    d = a.out / name
    d.mkdir(parents=True, exist_ok=True)
    lib = d / "library.json"
    if a.compute:
        lib.write_text(json.dumps(v[name], sort_keys=True))
    rows = []
    for i in range(2):
        test = a.field / str(i) / "tower.json"
        train = a.field / str(1 - i) / "tower.json"
        out = d / f"{i}.jsonl"
        if a.compute:
            subprocess.run(
                [
                    ROOT / "examples/pieces",
                    lib,
                    train,
                    test,
                    out,
                    str(a.n),
                    str(a.seed + 2_000_000 * i),
                    "follow",
                ],
                check=True,
                env=env,
            )
        rows.extend(json.loads(l) for l in out.read_text().splitlines())
    return summarize(name, rows)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("field", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--full", action="store_true")
    p.add_argument("--only", nargs="+")
    p.add_argument("--seed", type=int, default=76_000_000)
    p.add_argument("--n", type=int, default=96)
    p.add_argument("--jobs", type=int, default=1)
    a = p.parse_args()
    env = os.environ.copy()
    env.pop("ALCHEMY_QUICK", None)
    if not a.full:
        env["ALCHEMY_QUICK"] = "1"
    v = {**motors(), **leads()}
    with ThreadPoolExecutor(a.jobs) as ex:
        write(ex.map(lambda name: compare(name, a, env, v), a.only or CASES))
