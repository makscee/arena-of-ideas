"""One of *our* other allies changes. Does a different wire/trigger now win?

One panel selects the two setups. Two unseen panels check the sign independently.
Keep missing choices as misses. Never use an opponent's identity to make a pick.
"""

import argparse
import json
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import mean

from field import ROOT
from observations import rate, write


def differences(v):
    a, b, c, d = v
    return b - a, d - c


def score(r):
    a, b, c, d = r["train"]
    u, v = differences(r["train"])
    if u * v >= 0 or abs(max(a, b) - max(c, d)) * 10 > r["trained"]:
        return (0, 0, 0, 0)
    return (min(abs(u), abs(v)), -abs(max(a, b) - max(c, d)), max(a, b), max(c, d))


def measure(r):
    if not score(r)[0]:
        return 0, 0, 0, 0
    direction = 1 if differences(r["train"])[0] > 0 else -1
    n = r["tests"]
    data = [r["first"], r["second"]]
    margins = [(direction * (b - a), direction * (c - d)) for a, b, c, d in data]
    half = min(min(q) for q in margins)
    s = [(i + j) / (2 * n) for i, j in zip(*data, strict=True)]
    peak = abs(max(s[0:2]) - max(s[2:4]))
    combined = min(i + j for i, j in zip(*margins, strict=True)) / (2 * n)
    # Gain over always picking the same one of the two, when each setup is
    # equally likely. The better single choice here gets to see the test data.
    return combined, half / n, peak, combined / 2


def stats(name, kind, context, rows):
    # The chosen variant must win in its predicted direction on BOTH panels.
    v = [(r["seed"], *measure(r)) for r in rows]
    valid = lambda z: z[1] >= 0.05 and z[2] > 0 and z[3] <= 0.10000001
    winners = {z[0] for z in v if valid(z)}
    return {
        "case": name,
        "kind": kind,
        "context": context,
        "boards": len({z[0] for z in v}),
        "fusions": len(rows),
        "available": rate(r["action"] is not None for r in rows),
        "tested": rate(score(r)[0] > 0 for r in rows),
        "sign": rate(z[2] > 0 for z in v),
        "switch": rate(valid(z) for z in v),
        "count": sum(valid(z) for z in v),
        "boardCount": len(winners),
        "coverage": rate(s in winners for s in {z[0] for z in v}),
        "ten": rate(valid(z) and z[1] >= 0.10 for z in v),
        "both": rate(valid(z) and z[2] >= 0.05 for z in v),
        "value": round(mean(z[4] for z in v) * 100, 3),
    }


def summarize(name, out):
    groups = defaultdict(list)
    by_unit = defaultdict(list)
    for line in out.read_text().splitlines():
        r = json.loads(line)
        groups[r["kind"], r["context"]].append(r)
        by_unit[r["seed"], r["unit"]].append(r)
    for key, rows in groups.items():
        yield stats(name, *key, rows)
    best = []
    for group in by_unit.values():
        assert len(group) == 6
        best.append(max((r for r in group if r["context"] != "noise"), key=score))
    yield stats(name, "best", "either", best)


def run(a):
    for k in a.only:
        case, sep, _mode = k.partition("_")
        d = a.root / case
        target = a.out / (k + ".jsonl")
        parts = sorted(d.glob("*/settings.json"))
        if a.compute:
            cfg = a.fixed / k / "library.json" if sep else d / "0/library.json"
            assert len({json.loads(p.read_text())["sha"] for p in parts}) == 1
            if sep:
                before = json.loads((d / "0/library.json").read_text())
                after = json.loads(cfg.read_text())
                assert {k: v for k, v in before.items() if k != "law"} == {
                    k: v for k, v in after.items() if k != "law"
                }
            a.out.mkdir(exist_ok=True, parents=True)
            subprocess.run(
                list(
                    map(
                        str,
                        [
                            ROOT / "examples/visible",
                            cfg,
                            target,
                            a.boards,
                            a.train,
                            a.test,
                            a.threads,
                            a.seed,
                            *[p.parent / "sample.jsonl" for p in parts],
                        ],
                    )
                ),
                check=True,
            )
        yield from summarize(k, target)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--fixed", type=Path)
    p.add_argument("--only", nargs="+", required=True)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--boards", type=int, default=144)
    p.add_argument("--train", type=int, default=32)
    p.add_argument("--test", type=int, default=48)
    p.add_argument("--seed", type=int, default=963157)
    p.add_argument("--threads", type=int, default=1)
    write(run(p.parse_args()))
