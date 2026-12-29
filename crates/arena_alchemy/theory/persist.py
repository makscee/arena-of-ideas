"""Both paths from the same fusion. Pre-specify floor six for confirmation.

Losing or replacing either original trigger contributes zero to the share
of shops generating two opposite preferences. Never condition an earlier
win rate on which unit survives. Later diagnostic rematches only use
boards retaining the original two nodes and their chosen trigger.
"""

import argparse
import hashlib
import json
import os
import subprocess
from pathlib import Path
from statistics import mean

from field import ROOT
from horizon import policy
from observations import pct, rate, write
from pieces import interval


def retained(row, i):
    return all(len(a["floors"]) > i and a["floors"][i]["retained"] for a in row["arms"])


def select(r, i):
    return {
        "seed": r["seed"],
        "order": r["order"],
        "wins": [a["floors"][i]["wins"] for a in r["arms"]],
        "clear": [a["clear"] for a in r["arms"]],
    }


def margin(scores):
    a, b = scores
    return (a[0] - a[1]) / 32, (b[1] - b[0]) / 32


def counts(values, n):
    both = sum(min(x) > 0.1 for x in values)
    back = sum(max(x) < -0.1 for x in values)
    return {
        "shops": n,
        "kept": len(values),
        "keptPct": pct(len(values), n),
        "aGap": rate(x[0] for x in values),
        "bGap": rate(x[1] for x in values),
        "both": both,
        "bothPct": pct(both, n),
        "reverse": back,
        "reversePct": pct(back, n),
    }


def trajectory(name, rows):
    for group in ("all", "A", "B"):
        data = [r for r in rows if group == "all" or "AB"[policy(name, r)] == group]
        if not data:
            continue

        def gain(k, data=data):
            return interval([int(r["arms"][0][k]) - int(r["arms"][1][k]) for r in data])

        for i in range(5):
            vals = [margin(select(r, i)["wins"]) for r in data if retained(r, i)]
            row = {"case": name, "group": group, "floor": 4 + i, **counts(vals, len(data))}
            for k in ("fourth", "fifth", "clear"):
                row[k + "A"] = rate(r["arms"][0][k] for r in data)
                row[k + "B"] = rate(r["arms"][1][k] for r in data)
                row[k + "Diff"], row[k + "Lo"], row[k + "Hi"] = gain(k)
            yield row


def verify(a, name, i, raw):
    data = a.data / name
    out = a.out / name
    out.mkdir(parents=True, exist_ok=True)
    lib = data / "library.json"
    original = [a.field / str(j) / "tower.json" for j in (i ^ 1, i)]
    panel = [a.other / str((i + j) % 4) / "tower.json" for j in range(3)]

    def sha(p):
        return hashlib.sha256(p.read_bytes()).hexdigest()

    prior = json.loads((data / f"{i}.json").read_text())
    assert prior["mode"] == "resume" and prior["hashes"] == [sha(p) for p in (lib, *original)]
    assert len({sha(p) for p in (*original, *panel)}) == 5
    new = [select(r, 2) for r in raw if retained(r, 2)]
    if a.first:
        new = new[: a.first]
    x = out / f"{i}-inputs.jsonl"
    y = out / f"{i}.jsonl"
    signed = out / f"{i}.json"
    expected = "".join(json.dumps(r) + "\n" for r in new)
    stamp = [sha(p) for p in (lib, *original, *panel)]
    if a.compute and not (
        y.exists()
        and x.exists()
        and x.read_text() == expected
        and signed.exists()
        and json.loads(signed.read_text()) == stamp
    ):
        x.write_text(expected)
        signed.unlink(missing_ok=True)
        env = os.environ.copy()
        env.pop("ALCHEMY_QUICK", None)
        subprocess.run(
            [ROOT / "examples/pieces", lib, *original, y, x, "0", "persist", *panel],
            env=env,
            check=True,
        )
        signed.write_text(json.dumps(stamp))
    assert x.read_text() == expected and json.loads(signed.read_text()) == stamp
    result = [json.loads(line) for line in y.read_text().splitlines()]
    assert [r["seed"] for r in result] == [r["seed"] for r in new]
    return result


def compare(name, source, detail):
    def kind(r):
        return "AB"[policy(name, r)]

    groups = {r["seed"]: kind(r) for r in source}
    for group in ("all", "A", "B"):
        rows = [r for r in detail if group == "all" or groups[r["seed"]] == group]
        n = sum(group == "all" or g == group for g in groups.values())
        if not rows:
            continue

        def same(r, k):
            x, y = r["arms"]
            return x[k] == y[k]

        for board in ("actual", "original"):
            for mode in ("played", "common", "best", "a_order", "b_order"):
                values = []
                for r in rows:
                    first = [a[board]["tests"] for a in r["arms"]]
                    gaps = [margin([t[j][mode] for t in first]) for j in range(2)]
                    values.append(gaps)
                av = [tuple(map(mean, zip(*x, strict=True))) for x in values]
                passed = [
                    r for r, x in zip(rows, values, strict=True) if all(min(z) > 0.1 for z in x)
                ]
                reversed_count = sum(all(max(z) < -0.1 for z in x) for x in values)
                yield {
                    "case": name,
                    "group": group,
                    "board": board,
                    "mode": mode,
                    **counts(av, n),
                    "twice": len(passed),
                    "twicePct": pct(len(passed), n),
                    "opposite": reversed_count,
                    "sameOffers": sum(same(r, "shops") for r in rows),
                    "sameOffersAndTwice": sum(same(r, "shops") for r in passed),
                    "otherBuysAndTwice": sum(not same(r, "bought") for r in passed),
                    "example": next((r["seed"] for r in passed if same(r, "shops")), None),
                }


def run(a):
    for case in a.only:
        data, extended = [], []
        for i in range(a.count):
            part = [json.loads(l) for l in (a.data / case / f"{i}.jsonl").read_text().splitlines()]
            assert len(part) == json.loads((a.data / case / f"{i}.json").read_text())["n"]
            data += part
            if not a.path:
                extended += verify(a, case, i, part)
        yield from trajectory(case, data) if a.path else compare(case, data, extended)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("field", type=Path)
    p.add_argument("other", type=Path)
    p.add_argument("data", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--only", nargs="+", default=["race-24-2", "immediate", "timing"])
    p.add_argument("--compute", action="store_true")
    p.add_argument("--path", action="store_true")
    p.add_argument("--count", type=int, default=4)
    p.add_argument("--first", type=int, default=0, help="smoke test only")
    write(run(p.parse_args()))
