"""Withhold six existing designs to test numeric tuning in an actual shop."""

import argparse
import csv
import hashlib
import sys
from math import ceil
from pathlib import Path
from statistics import fmean, median
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import field
import shop_fit
from observations import fold, rate
from proposals import digest, keep, read
from shop_limits import final_teams, membership
from shop_origins import explain
from shop_pairs import save
from shop_stats import stats
from shop_test import DEFAULT, hashfile, stream

NUMBERS = ("p", "hp", "level")
CASES = ("printed", "median", "fit")
BLOCKS = 6
RUNS = 320
SEED = 120250000
TOWER = 3202915


def split(content):
    held = []
    for tier, count in enumerate((1, 2, 2, 1), 1):
        pool = [h["name"] for h in content["heroes"] if h["tier"] == tier]
        held.extend(
            sorted(
                pool,
                key=lambda name: hashlib.sha256(("offer-rating-v1:" + name).encode()).hexdigest(),
            )[:count]
        )
    if len(held) != 6 or len(content["heroes"]) != 37:
        raise ValueError("use the original 37-hero comparison")
    base = dict(content, heroes=[h for h in content["heroes"] if h["name"] not in held])
    return base, held


def prepare(root):
    content = read(DEFAULT)
    base, held = split(content)
    keep(root / "source.json", {"roster": digest(content), "held": held})
    keep(root / "base.json", base)
    print("Held out", held)


def median_body(base, tier):
    group = [h for h in base["heroes"] if h["tier"] == tier]
    return {k: ceil(median(h[k] for h in group)) for k in NUMBERS}


def replace(content, numbers):
    roster = []
    for h in content["heroes"]:
        if h["name"] in numbers:
            r = numbers[h["name"]]
            roster.append({**h, **{k: int(r[k]) for k in NUMBERS}})
        else:
            roster.append(h)
    if set(numbers) - {h["name"] for h in roster}:
        raise ValueError("unrecognized held hero")
    return dict(content, heroes=roster)


def fit(root, jobs):
    content = read(DEFAULT)
    base, held = split(content)
    if read(root / "base.json") != base:
        raise ValueError("incorrect training roster")
    extras = [h for h in content["heroes"] if h["name"] in held]
    cf = root / "all.json"
    keep(cf, dict(base, heroes=base["heroes"] + extras))
    options = shop_fit.evaluate(root / "fit", root / "base.json", cf, root / "fields", jobs)
    with (root / "fit/measurements.csv").open() as f:
        scores = list(csv.DictReader(f))
    chosen = {}
    for name in held:
        # Keep every best setting, even if a real offer would be sent back for review.
        choices = [v for v in scores if v["hero"] == name and v["role"] == "option"]
        r = min(
            choices,
            key=lambda v: (
                float(v["cost"]),
                int(v["level"]),
                int(v["hp"]) + int(v["p"]),
                int(v["variant"]),
            ),
        )
        flags = [v for v in options if v["hero"] == name and v["note"] != "Submitted"]
        assert flags and (
            flags[0]["role"] == "submitted" or int(r["variant"]) == flags[0]["variant"]
        )
        chosen[name] = {**r, "note": flags[0]["note"]}
    keep(root / "selection.json", chosen)
    decks = {
        "printed": content,
        "median": replace(content, {h["name"]: median_body(base, h["tier"]) for h in extras}),
        "fit": replace(content, chosen),
    }
    for k, v in decks.items():
        keep(root / (k + ".json"), v)


def play(root, jobs):
    decks = {k: read(root / (k + ".json")) for k in CASES}
    keep(
        root / "comparison.json",
        {
            "seed": SEED,
            "tower": TOWER,
            "runs": RUNS,
            "blocks": BLOCKS,
            "grow": 0.35,
            "decks": {k: digest(c) for k, c in decks.items()},
            "kernels": {
                p.name: hashfile(p) for p in (field.ROOT / "balance", field.ROOT / "examples/probe")
            },
        },
    )
    field.batch(
        root / "pool",
        decks,
        SimpleNamespace(
            seed=SEED,
            tower_seed=TOWER,
            runs=RUNS,
            blocks=BLOCKS,
            grow=0.35,
            skill="skilled",
            threads=1,
            full=True,
            redo=False,
            jobs=jobs,
            only=None,
        ),
    )


def measure(root, case, b, held):
    part = root / "pool" / case / str(b)
    c = read(part / "library.json")
    setup = read(part / "settings.json")
    if (
        digest(c) != read(root / "comparison.json")["decks"][case]
        or setup["seed"] != SEED + b * 10000
        or setup["tower_seed"] != TOWER + 7919 * b
        or setup["runs"] != RUNS
        or setup["grow"] != 0.35
        or setup["quick"]
    ):
        raise ValueError("incorrect trial")
    replay = final_teams(part, root / "teams" / case / f"{b}.jsonl")
    path = part / "sample.jsonl"
    traces = list(stream(path))
    assert [r["seed"] for r in traces] == list(range(SEED + 10000 * b, SEED + 10000 * b + RUNS))
    m = membership(c, replay, traces)
    tally = fold([part])
    assert len(replay) == tally["wins"]
    common = {"case": case, "block": b}
    meta = {
        **common,
        **{k: tally[k] for k in ("runs", "wins", "clear", "draws", "opening", "turns", "budget")},
        "outliers": rate(f["hit"] >= 1000000 for r in traces for f in r["battles"][6:]),
        "over": sum(v["present"] > 35 for v in m.values()),
        "absent": sum(v["present"] == 0 for v in m.values()),
    }
    details = []
    for h in c["heroes"]:
        name = h["name"]
        if name not in held:
            continue
        peers = [g["name"] for g in c["heroes"] if g["tier"] == h["tier"] and g["name"] not in held]
        target = median(m[g]["present"] for g in peers)
        details.append(
            {
                **common,
                "hero": name,
                **{k: h[k] for k in NUMBERS},
                **m[name],
                "target": target,
                "gap": abs(m[name]["present"] - target),
            }
        )
    meta["gap"] = fmean(r["gap"] for r in details)
    return meta, details


def compare(rows):
    by = {(r["case"], r["block"]): r for r in rows}
    if len(rows) != len(by) or set(by) != {(k, b) for k in CASES for b in range(BLOCKS)}:
        raise ValueError("incomplete or repeated field")
    return {
        k: stats(by[k, b]["gap"] - by["fit", b]["gap"] for b in range(BLOCKS)) for k in CASES[:2]
    }


def sensitivity(heroes, held):
    """Leave a hero out of the average, never out of these actual battles."""
    board = {(r["case"], r["block"], r["hero"]): r for r in heroes}
    expected = {(c, b, h) for c in CASES for b in range(BLOCKS) for h in held}
    if set(board) != expected or len(board) != len(heroes) or len(set(held)) < 2:
        raise ValueError("the sensitivity check needs every candidate in all fields")

    def gap(c, b, h, anchor):
        r = board[c, b, h]
        centre = board[anchor or c, b, h]["target"]
        return abs(r["present"] - centre)

    for skip in ["", *held]:
        for anchor in ["", *CASES]:
            for control in CASES[:2]:
                d = stats(
                    fmean(
                        gap(control, b, h, anchor) - gap("fit", b, h, anchor)
                        for h in held
                        if h != skip
                    )
                    for b in range(BLOCKS)
                )
                yield {"skip": skip, "reference": anchor or "own", "against": control, **d}


def final_roles(c, teams):
    heroes = {h["name"]: h for h in c["heroes"]}
    counters = {
        name: dict.fromkeys(
            (
                "present",
                "active",
                "own",
                "different",
                "donor",
                "donorOnly",
                "source",
                "named",
                "possible",
            ),
            0,
        )
        for name in heroes
    }
    if not teams:
        raise ValueError("no winners")
    for team in teams:
        origin = team["origins"]
        roles, _ = explain(c, origin)
        # Multiple copies can be on the same board. Record each job once per climb.
        original, changed, named = set(), set(), set()
        for u in origin["last"][-1]:
            if u["fired"]:
                owners = {origin["purchases"][str(k)] for k in u["listeners"]}
                if len(owners) == 1:
                    named.update(owners)
            for n in u["nodes"]:
                if not n["active"]:
                    continue
                name = origin["purchases"][str(n["sources"][0])]
                (original if heroes[name]["trigger"] == u["trigger"] else changed).add(name)
        present = roles["final", "present"]
        active = roles["final", "active"]
        donors = roles["final", "activeStack"]
        assert {k for unit in team["looks"] for k in unit} == present
        assert active == original | changed
        assert roles["final", "heard"] <= named <= roles["final", "possible"] <= present
        for key, names in (
            ("present", present),
            ("active", active),
            ("own", original),
            ("different", changed),
            ("donor", donors),
            ("donorOnly", donors - present),
            ("source", roles["final", "heard"]),
            ("named", named),
            ("possible", roles["final", "possible"]),
        ):
            for h in names:
                counters[h][key] += 1
    return {h: {k: 100 * v / len(teams) for k, v in row.items()} for h, row in counters.items()}


def roles(root):
    """Reuse complete ledgers. Reproduce earlier portrait-only trials separately."""
    held = read(root / "source.json")["held"]
    selected = read(root / "selection.json")
    with (root / "heroes.csv").open() as f:
        before = {(r["case"], int(r["block"]), r["hero"]): r for r in csv.DictReader(f)}
    data = []
    for b in range(BLOCKS):
        for case in CASES:
            part = root / "pool" / case / str(b)
            c = read(part / "library.json")
            if digest(c) != read(root / "comparison.json")["decks"][case]:
                raise ValueError("changed roster")
            legacy = root / "teams" / case / f"{b}.jsonl"
            sample = list(stream(legacy))
            if read(legacy.with_suffix(".settings"))[1:] != [
                hashfile(part / name) for name in ("library.json", "tower.json", "sample.jsonl")
            ]:
                raise ValueError("changed opponents or purchases")
            teams = (
                sample
                if all("origins" in t for t in sample)
                else final_teams(part, root / "credits" / case / f"{b}.jsonl")
            )
            for x, y in zip(sample, teams, strict=True):
                assert (x["looks"], x["seed"]) == (y["looks"], y["seed"])
            values = final_roles(c, teams)
            for name in held:
                r = before[case, b, name]
                v = values[name]
                assert abs(float(r["present"]) - v["present"]) < 1e-8
                assert abs(float(r["acted"]) - v["active"]) < 1e-8
                data.append(
                    {
                        "case": case,
                        "block": b,
                        "hero": name,
                        "notice": selected[name]["note"] if case == "fit" else "",
                        "signed": v["present"] - float(r["target"]),
                        "winners": len(teams),
                        **v,
                    }
                )
            print(case, b, len(teams), flush=True)
    save(root / "roles.csv", data)


def score(root):
    held = read(root / "source.json")["held"]
    fields = []
    heroes = []
    for b in range(BLOCKS):
        for case in CASES:
            row, hh = measure(root, case, b, held)
            fields.append(row)
            heroes.extend(hh)
            print(b, case, len(hh), flush=True)
    save(root / "fields.csv", fields)
    save(root / "heroes.csv", heroes)
    save(root / "sensitivity.csv", list(sensitivity(heroes, held)))
    aggregate = compare(fields)
    gains = {h: compare([r for r in heroes if r["hero"] == h]) for h in held}
    count = sum(
        all(effect["mean"] > 0 for effect in results.values()) for results in gains.values()
    )
    inside = count >= 4 and all(test["lo"] > 0 for test in aggregate.values())
    keep(
        root / "result.json",
        {"gains": gains, "aggregate": aggregate, "betterBoth": count, "transferred": inside},
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("action", choices=("prepare", "fit", "play", "score", "roles"))
    p.add_argument("--jobs", type=int, default=1)
    args = p.parse_args()
    if args.jobs < 1:
        p.error("need positive jobs")
    prepare(args.out)
    if args.action == "fit":
        fit(args.out, args.jobs)
    if args.action == "play":
        play(args.out, args.jobs)
    if args.action == "score":
        score(args.out)
    if args.action == "roles":
        roles(args.out)
