"""Separate early draws from the later game. Only the development set gets a dial sweep."""

import argparse
import collections
import itertools
import json
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.tune import BODIES, LEVELS
from field import ROOT
from proposals import read
from shop_pairs import save

PROGRAM = ROOT / "examples/openers"


def get(path, *args):
    out = subprocess.check_output([PROGRAM, path, *args], text=True)
    return [json.loads(row) for row in out.splitlines()]


def totals(games, picks, focus):
    counts = collections.Counter()
    pairs = collections.Counter()
    for game, pick in itertools.zip_longest(games, picks):
        if game is None or pick is None or game["seed"] != pick["seed"]:
            raise ValueError("the saved sample must match the draws in the tower")
        battles = game["battles"]
        b = battles[0]
        (own,) = b["buys"]
        enemy = pick["enemy"]
        if (own == enemy) != b["mirror"]:
            raise ValueError("inconsistent starter")
        pairs[own, enemy, b["won"]] += 1
        counts["starts"] += 1
        counts["battles"] += len(battles)
        counts["using"] += own == focus
        counts["either"] += focus in (own, enemy)
        for floor, fight in enumerate(battles, start=1):
            if fight["won"] != "draw":
                continue
            counts["draws"] += 1
            counts["fatigue"] += fight["last"] == "fatigue"
            if floor == 1:
                counts["first"] += 1
                counts["mirror"] += own == enemy
                counts["involved"] += focus in (own, enemy)
                counts["usingDraws"] += own == focus
                counts["focusMirror"] += own == enemy == focus
            elif floor == 2:
                counts["second"] += 1
            else:
                counts["later"] += 1
    return counts, pairs


def rates(c):
    if not c["battles"] or not c["starts"]:
        raise ValueError("empty sample")
    return {
        **{
            k: c[k]
            for k in (
                "starts",
                "battles",
                "draws",
                "first",
                "mirror",
                "second",
                "later",
                "fatigue",
                "using",
                "either",
                "involved",
                "usingDraws",
                "focusMirror",
            )
        },
        "drawPct": 100 * c["draws"] / c["battles"],
        "floorOnePct": 100 * c["first"] / c["starts"],
        "noInvolvedPct": 100 * (c["draws"] - c["involved"]) / c["battles"],
        "noFirstPct": 100 * (c["draws"] - c["first"]) / c["battles"],
    }


def matrix(library, samples):
    table = {(r["own"], r["enemy"]): r for r in get(library, "--pairs")}
    starters = [h["name"] for h in read(library)["heroes"] if h["tier"] == 1]
    if set(table) != set(itertools.product(starters, repeat=2)):
        raise ValueError("missing first tier pairing")
    for (own, enemy), row in table.items():
        row["count"] = sum(samples[own, enemy, k] for k in ("A", "B", "draw"))
        row["observedDraw"] = samples[own, enemy, "draw"]
        row["observedWin"] = samples[own, enemy, "A"]
    return table


def estimate(table, c, focus):
    # Reweight by observed *ordered pairs* throughout the grid. A fixed
    # purchase mix cannot model the effect of getting to keep a life.
    def expected(field, predicate):
        return sum(
            r["count"] * r[field] / r["battles"]
            for (own, enemy), r in table.items()
            if predicate(own, enemy)
        )

    both = lambda own, enemy: focus in (own, enemy)
    user = lambda own, enemy: own == focus
    if not c["using"]:
        raise ValueError("focus hero never bought")
    old = c["draws"] - c["involved"]
    return {
        "drawPct": 100 * (old + expected("draw", both)) / c["battles"],
        "starterWinPct": 100 * expected("win", user) / c["using"],
        "starterDrawPct": 100 * expected("draw", user) / c["using"],
        "starterWorkPct": 100 * expected("worked", user) / c["using"],
        "starterMeanTurns": expected("turns", user) / c["using"],
    }


def grid(library, samples, c, focus):
    heroes = [h for h in library["heroes"] if h["name"] == focus]
    (h,) = heroes
    original = h.copy()
    if h["tier"] != 1:
        raise ValueError("focus hero must be available on the first floor")
    with tempfile.TemporaryDirectory() as work:
        path = Path(work) / "scenario.json"
        for (p, hp), lv in itertools.product(BODIES[1], LEVELS[1]):
            h.update(p=p, hp=hp, level=lv)
            path.write_text(json.dumps(library))
            table = matrix(path, samples)
            yield {
                "power": p,
                "hp": hp,
                "level": lv,
                "printed": int(h == original),
                **estimate(table, c, focus),
            }
    h.update(original)


def run(root, out, cases, blocks, focus="Rose", dev=False):
    out.mkdir(parents=True, exist_ok=True)
    fields, pooled, matchups = [], [], []
    for case in cases:
        counts = collections.Counter()
        pairs = collections.Counter()
        src = root / case
        base = src / "0/library.json"
        for i in range(blocks):
            d = src / str(i)
            cfg = read(d / "settings.json")
            if read(base) != read(d / "library.json"):
                raise ValueError("content changed between panels")
            picks = get(base, "--picks", d / "tower.json", str(cfg["seed"]), str(cfg["runs"]))
            with (d / "sample.jsonl").open() as f:
                cnt, rows = totals(map(json.loads, f), picks, focus)
            fields.append({"case": case, "block": i, **rates(cnt)})
            counts.update(cnt)
            pairs.update(rows)
        pooled.append({"case": case, **rates(counts)})
        table = matrix(base, pairs)
        if sum(r["count"] for r in table.values()) != counts["starts"]:
            raise ValueError("unexpected starter")
        matchups.extend({"case": case, **r} for r in table.values())
        if dev and case == "health":
            save(out / "rose.csv", list(grid(read(base), pairs, counts, focus)))
    save(out / "fields.csv", fields)
    save(out / "summary.csv", pooled)
    save(out / "matchups.csv", matchups)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--intake", action="store_true")
    group.add_argument("--roses", action="store_true")
    a = parser.parse_args()
    if a.roses:
        run(
            a.out / "roses/pool",
            a.out / "roses/opening",
            ["current", "health", "level2", "level3", "power2", "both2"],
            3,
        )
    elif a.intake:
        run(
            a.out / "intake/pool",
            a.out / "intake/opening",
            ["current", "expanded", *[f"copies{i}" for i in range(4)]],
            10,
        )
    else:
        run(a.out / "refinements/pool", a.out / "opening", ["current", "health"], 3, dev=True)
