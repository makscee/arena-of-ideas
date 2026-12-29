"""One-at-a-time tests of proposed guest changes against a common nine-House field.

This isolates mechanical differences before regenerating towers for selected inputs.
The guest never belongs to either field. All controls see the very same shops.
"""

import argparse
import copy
import json
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from candidates import probe, rights
from field import ROOT, control, run_trial
from observations import write
from pieces import effects
from visitors import visits


def tune(c, *, first=None, worth=None, mult=None, take=True, no_links=False):
    c = copy.deepcopy(c)
    if first:
        h = next(h for h in c["heroes"] if h["name"] == "slot1")
        h["trigger"] = first
        if h["side"] not in c["triggers"][first]["sides"]:
            h["side"] = "U"
    if worth:
        c["abilities"]["y21"]["worth"] = [worth, 8]
    if mult:
        c["triggers"]["x20"]["mult"] = [mult, 8]
    if not take:
        c["triggers"]["x20"]["hear"].pop("take", None)
    if no_links:
        probe(c, no_links=True)
    return c


def series():
    v = visits()
    cases = {k: c for k, c in v.items() if k != "none"}
    for k in (
        "tax-any",
        "wait-any",
        "tax-front",
        "tax-opposite",
        "loan-clean",
        "launder",
        "arrival-hp",
        "shield-hit",
        "heal-hp",
        "thorns-heal",
        "heir",
        "block-near",
        "push-shift",
    ):
        for t in ("start", "strike"):
            for n in (5, 8, 12, 16):
                cases[f"{k}-{t}-{n}"] = tune(v[k], first=t, worth=n)
    for k in ("tax-any", "wait-any", "tax-front", "launder", "shield-hit"):
        for n in (8, 12, 16):
            cases[f"{k}-keep-{n}"] = tune(v[k], first="strike", take=False, worth=n)
    return cases


def prepare(root):
    c = probe(rights(control()), safe=True)
    for b in range(2):
        run_trial(
            root / "field" / str(b), c, 910_000 + b * 10000, 153281 + b * 7919, 8, 1, 0.35, True
        )


def evaluate(root, name, c, n, seed, reverse=False, force=False):
    d = root / ("reverse" if reverse else "forward") / name
    d.mkdir(exist_ok=True, parents=True)
    lib = d / "library.json"
    cfg = d / "meta.json"
    raw = d / "full.jsonl"
    v = json.dumps(c, sort_keys=True)
    meta = {"seed": seed, "n": n}
    if (
        force
        or not cfg.is_file()
        or not lib.is_file()
        or not raw.is_file()
        or json.loads(cfg.read_text()) != meta
        or lib.read_text() != v
    ):
        cfg.unlink(missing_ok=True)
        lib.write_text(v)
        test = root / "field" / str(int(reverse)) / "tower.json"
        train = root / "field" / str(int(not reverse)) / "tower.json"
        subprocess.run(
            [ROOT / "examples/pieces", lib, train, test, raw, str(n), str(seed), "full"], check=True
        )
        cfg.write_text(json.dumps(meta))
    return dict(case=name, **effects([json.loads(l) for l in raw.read_text().splitlines()]))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--n", type=int, default=144)
    p.add_argument("--seed", type=int, default=40_000_000)
    p.add_argument("--reverse", action="store_true")
    p.add_argument("--force", action="store_true")
    p.add_argument("--only", nargs="+")
    a = p.parse_args()
    prepare(a.out)
    v = series()
    with ThreadPoolExecutor(a.jobs) as ex:

        def one(k):
            return evaluate(a.out, k, v[k], a.n, a.seed, a.reverse, a.force)

        write(ex.map(one, a.only or v.keys()))


def confirmations():
    # Selected on the early assembly screen. New towers under each version,
    # including the untreated and the less tempting negative controls.
    v = series()
    selected = [
        "tax-any-start-5",
        "tax-any-strike-5",
        "tax-any-strike-8",
        "tax-front-strike-8",
        "tax-any-keep-8",
        "wait-any-strike-8",
        "push-shift",
        "still-shift",
        "push-hurt",
        "still-hurt",
        "heir-power",
        "heir-start-8",
        "near-death",
        "block-near-strike-8",
        "thorns-heal-strike-12",
        "loan-plague",
        "launder",
        "scar",
        "missed-late",
        "arrival-both",
    ]
    cases = {k: v[k] for k in selected}
    for k in ("tax-any-strike-8", "wait-any-strike-8", "push-shift"):
        cases[k + "-blind"] = tune(v[k], no_links=True)
    return cases
