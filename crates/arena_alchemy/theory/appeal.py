"""One offered starter. All later offers, re-rolls and purchases are unconstrained.

Use 'common' for unchanged 9-colour opponents and the fitted kit in our shop.
Use a field directory for independent teams drafted with the same kit as ours.
"""

import argparse
import copy
import hashlib
import json
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean

from candidates import probe
from entry import comparisons
from field import ROOT
from observations import rate, write
from pieces import interval
from shelves import shelves

COMMON = {
    "take": "tax-any-strike-8",
    "observe": "tax-any-keep-8",
    "wait": "tax-any-strike-8-no-gift",
    "wait-observe": "tax-any-keep-8-no-gift",
    "share": "both-4_read",
    "share-own": "both-4_own",
    "share-any": "both-4_either",
    "only-own": "both-4_own-no-gift",
    "clean": "launder-strike-12",
    "push": "push-mark",
    "shift": "push-shift",
    "blocked": "block-near-strike-12",
    "thorn": "thorns-heal-strike-16",
}


def kits():
    v = comparisons()
    out = {k: v[u] for k, u in COMMON.items()}
    out["push-pass"] = probe(copy.deepcopy(out["push"]), **{"pass": True})
    # Two tier-two listeners use the exact same high-tier kit as the normal shelf.
    for k, c in shelves().items():
        if k.startswith("two-") and not k.endswith("route"):
            c["heroes"][:-4] = v["tax-any-keep-8"]["heroes"][:-4]
            out[k] = c
    return out


def metrics(rows):
    assert len({r["seed"] for r in rows}) == len(rows)
    out = {"shops": len(rows)}
    a, b = ([r["arms"][j] for r in rows] for j in (0, 1))
    for k in ("first", "win3", "win5", "ninth", "clear", "active", "kept", "end_pair"):
        out[k + "0"] = rate(z[k] for z in a)
        out[k + "1"] = rate(z[k] for z in b)
        diff = [y[k] - x[k] for x, y in zip(a, b, strict=True)]
        out[k + "Gain"], out[k + "Lo"], out[k + "Hi"] = interval(diff)
    for i, group in enumerate((a, b)):
        for f in ("offered", "bought", "pair"):
            for t in (3, 5, 10):
                out[f + str(t) + "_" + str(i)] = rate((z["first_" + f] or 11) <= t for z in group)
        out["main" + str(i)] = rate(z["paid"] for z in group)
        out["rival" + str(i)] = rate(z["rival"] for z in group)
        out["meanFights" + str(i)] = round(mean(z["pair_turns"] for z in group), 3)
    return out


def test(a, name, common, j):
    source = (a.src if a.common else a.src / name) / str(j)
    tower = source / "tower.json"
    assert (source / "settings.json").is_file()
    target = a.out / name
    lib = target / "library.json"
    c = common[name] if a.common else json.loads((source / "library.json").read_text())
    if a.blind:
        c = probe(copy.deepcopy(c), no_links=True)
    data = json.dumps(c, sort_keys=True)
    if a.compute and not lib.exists():
        target.mkdir(parents=True, exist_ok=True)
        lib.write_text(data)
    assert lib.read_text() == data
    seed = a.seed + j * 2_000_000
    meta = {
        "seed": seed,
        "runs": a.n,
        "quick": a.quick,
        "blind": a.blind,
        "tower": hashlib.sha256(tower.read_bytes()).hexdigest(),
        "lib": hashlib.sha256(data.encode()).hexdigest(),
    }
    path = target / f"{j}.jsonl"
    record = target / f"{j}.json"
    if a.compute and (
        not (path.exists() and record.exists()) or json.loads(record.read_text()) != meta
    ):
        record.unlink(missing_ok=True)
        env = os.environ.copy()
        env.pop("ALCHEMY_QUICK", None)
        if a.quick:
            env["ALCHEMY_QUICK"] = "1"
        subprocess.run(
            list(map(str, [ROOT / "examples/appeal", lib, tower, path, a.n, seed, a.threads])),
            check=True,
            env=env,
        )
        record.write_text(json.dumps(meta))
    assert json.loads(record.read_text()) == meta
    rows = list(map(json.loads, path.read_text().splitlines()))
    assert len(rows) == a.n
    assert min(x["seed"] for x in rows) >= seed and max(x["seed"] for x in rows) < seed + 2_000_000
    return rows


def run(a):
    common = kits() if a.common else {}
    names = a.only or (
        list(common)
        if a.common
        else sorted(p.name for p in a.src.iterdir() if (p / "0/settings.json").exists())
    )

    def one(case):
        samples = []
        for i in range(a.count):
            samples.extend(test(a, case, common, i))
        return {"case": case, **metrics(samples)}

    with ThreadPoolExecutor(a.jobs) as ex:
        yield from ex.map(one, names)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--common", action="store_true")
    p.add_argument("--blind", action="store_true")
    p.add_argument("--quick", action="store_true")
    p.add_argument("--compute", action="store_true")
    p.add_argument("--count", type=int, default=2)
    p.add_argument("--seed", type=int, default=206000000)
    p.add_argument("--n", type=int, default=128)
    p.add_argument("--only", nargs="+")
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--jobs", type=int, default=1)
    write(run(p.parse_args()))
