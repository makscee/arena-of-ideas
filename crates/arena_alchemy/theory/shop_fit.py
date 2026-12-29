"""Advisory search over bodies and levels for a validated proposal.

No offer is edited. Compare the original with potential alternatives in
existing formations first. Only the full shopping experiment tests the pool.
"""

import argparse
import csv
import subprocess
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path
from statistics import fmean, median

from expansion.tune import BODIES, LEVELS
from field import ROOT
from proposals import digest, experiment, keep, read
from shop_fields import grow
from shop_pairs import save
from shop_test import hashfile

SIM = ROOT / "examples/calibrate"
ROLES = ("practice", "test", "check")
BLOCKS = range(4)
WEIGHTS = (0.38, 0.32, 0.30)


def smallest(c, h, level):
    """Only collapse an exact immediate tie on a zero-input additive buff."""
    if h["trigger"] not in ("start", "anydeath", "arob") or h["ability"] not in (
        "grow",
        "blessing",
    ):
        return level
    num, den = c["abilities"][h["ability"]].get("worth", [1, 1])
    if min(num, den) <= 0:
        raise ValueError("fixed conversion needs positive integers")
    output = (level * num + den - 1) // den
    return (output - 1) * den // num + 1


def variants(base, trial):
    n = len(base["heroes"])
    if trial["heroes"][:n] != base["heroes"] or len(trial["heroes"]) <= n:
        raise ValueError("use an append-only proposal")
    rows = [{"hero": h, "role": "reference", "den": 1} for h in base["heroes"]]
    for h in trial["heroes"][n:]:
        t = h["tier"]
        if not any(r["tier"] == t for r in base["heroes"]):
            raise ValueError("no peers at this tier")
        rows.append({"hero": h, "role": "submitted", "den": 1})
        levels = (1, 2, 3) if h["ability"] == "expose" else LEVELS[t]
        levels = sorted({smallest(trial, h, v) for v in levels})
        for (p, hp), level in product(BODIES[t], levels):
            rows.append({"hero": dict(h, p=p, hp=hp, level=level), "role": "option", "den": 1})
    return rows


def block(root, cf, base_path, fields, b):
    folder = fields / str(b)
    for role in ROLES:
        meta = read(folder / (role + ".settings"))
        if (
            meta["config"] != hashfile(base_path)
            or meta["keep"] != 48
            or meta["scale"] != 0.5
            or meta["seed"] != 997993 + b * 30077 + ROLES.index(role) * 7919
        ):
            raise ValueError(f"{folder} has the wrong source or panel size")
    inputs = [SIM, cf, root / "options.json", *(folder / (k + ".json") for k in ROLES)]
    target = root / f"block{b}.csv"
    tag = target.with_suffix(".settings")
    seed = 46179521 + b * 1000003
    settings = {"inputs": [hashfile(f) for f in inputs], "seed": seed, "boards": 24}
    if tag.is_file():
        if read(tag) != {**settings, "output": hashfile(target)}:
            raise ValueError("training or measurement changed")
    else:
        temp = target.with_suffix(".part")
        with temp.open("w") as f:
            subprocess.run(
                [SIM, cf, root / "options.json", folder, str(seed), "24", "--fixed"],
                check=True,
                stdout=f,
            )
        temp.replace(target)
        keep(tag, {**settings, "output": hashfile(target)})
    with target.open() as f:
        return list(csv.DictReader(f))


def compare(base, requests, blocks):
    data = defaultdict(list)
    if len(blocks) != len(BLOCKS):
        raise ValueError("use all four training blocks")
    for rows in blocks:
        seen = set()
        for row in rows:
            idx = int(row["variant"])
            h = requests[idx]["hero"]
            t = h["tier"]
            start = base["tiers"][t - 1]
            floor = int(row["floor"])
            key = (idx, floor)
            if (
                key in seen
                or floor not in (start, start + 1, 9)
                or row["hero"] != h["name"]
                or any(int(row[k]) != h[k] for k in ("tier", "p", "hp", "level"))
            ):
                raise ValueError("duplicate or mislabelled evaluation")
            seen.add(key)
            fights = int(row["fights"])
            data[key].append(
                {
                    k: 100 * int(row[k]) / fights
                    for k in ("wins", "blank", "draws", "worked", "fired")
                }
            )
        if len(seen) != 3 * len(requests):
            raise ValueError("incomplete evaluation")
    centers = defaultdict(list)
    avg = {}
    for (i, floor), rows in data.items():
        avg[i, floor] = {k: fmean(r[k] for r in rows) for k in rows[0]}
        if requests[i]["role"] == "reference":
            centers[requests[i]["hero"]["tier"], floor].append(avg[i, floor]["wins"])
    for i, request in enumerate(requests):
        if request["role"] == "reference":
            continue
        h = request["hero"]
        t = h["tier"]
        first = base["tiers"][t - 1]
        floors = (first, first + 1, 9)
        panels = [avg[i, f] for f in floors]
        gaps = [avg[i, f]["wins"] - median(centers[t, f]) for f in floors]
        lift = [v["wins"] - v["blank"] for v in panels]
        work = fmean(v["worked"] for v in panels)
        draw = fmean(v["draws"] for v in panels)
        distance = sum(a * abs(b) for a, b in zip(WEIGHTS, gaps, strict=True))
        cost = (
            distance
            + 0.7 * max(0, 5 - fmean(lift))
            + 0.12 * max(0, 25 - work)
            + 0.1 * max(0, draw - 3)
        )
        yield {
            "hero": h["name"],
            "role": request["role"],
            "variant": i,
            **{k: h[k] for k in ("p", "hp", "tier", "level")},
            "gap": distance,
            "cost": cost,
            "lift": fmean(lift),
            "firstLift": lift[0],
            "lastLift": lift[-1],
            "fired": fmean(v["fired"] for v in panels),
            "worked": work,
            "draws": draw,
        }


def suggestions(scores):
    by = defaultdict(list)
    for row in scores:
        by[row["hero"]].append(row)
    for rows in by.values():
        [original] = [r for r in rows if r["role"] == "submitted"]
        yield {**original, "note": "Submitted"}
        candidates = [r for r in rows if r["role"] == "option"]
        rank = lambda r: (r["cost"], r["level"], r["p"] + r["hp"], r["variant"])
        best = min(candidates, key=rank)
        # A silent or ineffective trigger needs a mechanical check before
        # giving the carrier more power, HP or levels.
        if not any(r["fired"] for r in candidates):
            yield {**original, "note": "No observed activation. Check suppliers first."}
        elif best["lift"] < 1 or best["fired"] < 5:
            yield {**original, "note": "Weak or rare listener. Check it in real shops."}
        else:
            yield {**best, "note": "Compare in shops"}
            lighter = [
                r
                for r in candidates
                if r["level"] < best["level"] and r["lift"] >= 1 and r["fired"] >= 5
            ]
            if lighter:
                yield {**min(lighter, key=rank), "note": "Less value passed on"}


def evaluate(root, base_path, cf, fields, jobs):
    base, trial = read(base_path), read(cf)
    requests = variants(base, trial)
    keep(root / "options.json", requests)
    with ThreadPoolExecutor(jobs) as ex:
        blocks = list(ex.map(lambda i: block(root, cf, base_path, fields, i), BLOCKS))
    scored = list(compare(base, requests, blocks))
    options = list(suggestions(scored))
    save(root / "measurements.csv", scored)
    save(root / "numbers.csv", options)
    return options


def propose(out, jobs, fields=None):
    receipt = read(out / "request.json")
    base, submitted = read(out / "original.json"), read(out / "proposal.json")
    if (
        receipt["base"] != digest(base)
        or receipt["trial"] != digest(submitted)
        or read(out / "reference.json") != experiment(base)
        or read(out / "trial.json") != experiment(submitted)
    ):
        raise ValueError("proposal or parent changed")
    root = out / "fit"
    if fields is None and receipt["mode"] == "full":
        fields = out / "base/fields"
    if fields is not None:
        if not all(
            (fields / str(i) / (role + ".settings")).exists() for i, role in product(BLOCKS, ROLES)
        ):
            raise ValueError("finish the regular training fields first")
    else:
        fields = root / "fields"
        with ThreadPoolExecutor(jobs) as ex:
            list(ex.map(lambda q: grow(fields, out / "reference.json", *q), product(BLOCKS, ROLES)))
    options = evaluate(root, out / "reference.json", out / "trial.json", fields, jobs)
    for v in options:
        print(
            v["hero"],
            v["note"],
            v["p"],
            v["hp"],
            v["level"],
            "early",
            round(v["firstLift"], 2),
            "late",
            round(v["lastLift"], 2),
        )
    print("Inspect", root / "numbers.csv", "before considering a separate full trial.")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("assessment", type=Path)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument(
        "--fields", type=Path, help="existing full training panels from exactly this parent"
    )
    a = p.parse_args()
    if a.jobs < 1:
        p.error("use positive jobs")
    propose(a.assessment, a.jobs, a.fields)
