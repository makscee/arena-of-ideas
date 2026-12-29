"""Which part of early draws comes from encounters with an added offer? See FIRST_ROWS.md."""

import argparse
import subprocess
import sys
import time
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.opening import matrix
from field import ROOT
from proposals import keep, read
from shop_pairs import save
from shop_stats import stats
from shop_test import hashfile, stream

KERNEL = ROOT / "examples/first_rows"
COPIES = [f"copies{i}" for i in range(4)]
CASES = ["current", "expanded", *COPIES]


def inputs(root, case, i):
    src = root / "pool" / case / str(i)
    dest = root / "first-rows/raw" / case / f"{i}.jsonl"
    files = [src / f for f in ("library.json", "tower.json", "sample.jsonl")]
    settings = read(src / "settings.json")
    if settings["sha"] != hashfile(files[0]) or settings["quick"] or settings["skill"] != "skilled":
        raise ValueError(f"{src} must have full matching climbs")
    return settings, files, dest


def check_rows(rows, settings):
    if len(rows) != settings["runs"] or any(
        r["seed"] != settings["seed"] + i or [q["floor"] for q in r["battles"]] != [1, 2]
        for i, r in enumerate(rows)
    ):
        raise ValueError("incomplete or misaligned replay")
    return rows


def capture(root, case, i, compute):
    start = time.monotonic()
    settings, files, dest = inputs(root, case, i)
    stamp = dest.with_suffix(".settings")
    receipt = [hashfile(f) for f in (KERNEL, *files)]
    if not stamp.exists() or not dest.exists():
        if not compute:
            raise ValueError(f"missing replay for {case} {i}")
        dest.parent.mkdir(parents=True, exist_ok=True)
        tmp = dest.with_suffix(".part")
        subprocess.run([KERNEL, *files, tmp], check=True)
        check_rows(list(stream(tmp)), settings)
        keep(stamp, receipt)
        tmp.replace(dest)
        print(case, i, settings["runs"], round(time.monotonic() - start, 1), flush=True)
    if read(stamp) != receipt:
        raise ValueError(f"inputs changed for {case} {i}")
    return check_rows(list(stream(dest)), settings)


def pct(a, b):
    return 100 * a / b if b else None


def tags(row, heroes, added):
    def one(name, unit):
        card = heroes[name]
        return (
            card["p"],
            card["hp"],
            card["trigger"],
            card["ability"],
            unit["level"],
            unit["side"],
        )

    own, other = row["own"], row["enemy"]
    all_units = own + other
    if row["floor"] == 1 and (len(own) != 1 or len(other) != 1):
        raise ValueError("expected one starter on each side")
    extra = any(a["hero"] in added for a in all_units)
    stacked = any(u["level"] > heroes[u["hero"]]["level"] for u in all_units)
    if row["floor"] == 1 and stacked:
        raise ValueError("unexpected first fight stack")
    mirror = [one(a["hero"], a) for a in own] == [one(a["hero"], a) for a in other]
    return (row["floor"], extra, mirror, stacked)


def groups(games, heroes, added):
    grouped = defaultdict(Counter)
    for game in games:
        for r in game["battles"]:
            t = tags(r, heroes, added)
            draw = r["won"] == "draw"
            all_draw = sum(r["draws"]) == r["battles"]
            g = grouped[t]
            g["n"] += 1
            g["wins"] += r["won"] == "A"
            g["draw"] += draw
            g["repeat"] += draw and all_draw
            g["meanDraw"] += sum(r["draws"]) / r["battles"]
            g["fatigue"] += draw and r["last"] == "fatigue"
    return grouped


def totals(g, **match):
    out = Counter()
    for (floor, extra, mirror, stacked), c in g.items():
        key = {"floor": floor, "extra": extra, "mirror": mirror, "stacked": stacked}
        if all(key[k] == v for k, v in match.items()):
            out.update(c)
    return out


def group_rows(g, starts):
    for (floor, extra, mirror, stacked), c in sorted(g.items()):
        yield {
            "floor": floor,
            "added": extra,
            "mirror": mirror,
            "stacked": stacked,
            **c,
            "share": pct(c["n"], starts),
            "drawRate": pct(c["draw"], c["n"]),
            "winRate": pct(c["wins"], c["n"]),
            "drawAll": pct(c["draw"], starts),
        }


def standardize(g, old):
    # Second floor, incumbents at the original stack weights and the observed
    # fight mix within each of those two groups. No zero imputation.
    n = 0
    z = 0.0
    for b in (True, False):
        subset = {"floor": 2, "extra": False, "stacked": b}
        a = totals(g, **subset)
        w = totals(old, **subset)["n"]
        if not w:
            continue
        if not a["n"]:
            return None
        n += w
        z += w * a["meanDraw"] / a["n"]
    return pct(z, n)


def familiar(pairs, ref):
    # A card's name, body and actions are held fixed in this comparison.
    # An opponent that disappears from a particular tower remains in the
    # matrix of all ordered tier-one fights.
    for key, v in ref.items():
        if any(
            v[k] != pairs[key][k]
            for k in ("battles", "win", "draw", "first", "worked", "long", "turns")
        ):
            raise ValueError(f"old matchup changed at {key}")
    return pct(
        sum(v["count"] * pairs[key]["draw"] / pairs[key]["battles"] for key, v in ref.items()),
        sum(v["count"] for v in ref.values()),
    )


def expected(pairs, opponents):
    # Do not let the next enemy enter the choice. This panel has one row
    # per opponent on the first floor of the simulated tower.
    def chance(hero, field):
        return fmean(pairs[hero, k][field] / pairs[hero, k]["battles"] for k in opponents)

    return {h: (chance(h, "win"), chance(h, "draw")) for h in {x[0] for x in pairs}}


def alternatives(game, scores):
    # Both shop comparisons spend exactly one purchase on the same row.
    (own,) = game["battles"][0]["own"]
    hero = own["hero"]
    row = game["visible"]
    if hero not in row:
        raise ValueError("missing actual purchase")
    aw, ad = scores[hero]
    ok = [h for h in row if scores[h][0] >= aw]
    best = max(ok, key=lambda h: (scores[h][0], -scores[h][1], h == hero))
    low = min(ok, key=lambda h: (scores[h][1], -scores[h][0], h != hero))
    return {
        "actual": hero,
        "best": best,
        "low": low,
        "expectedWin": 100 * aw,
        "expectedDraw": 100 * ad,
        "bestDiff": 100 * (scores[best][0] - aw),
        "bestDrawDiff": 100 * (scores[best][1] - ad),
        "lowDiff": 100 * (scores[low][0] - aw),
        "lowDrawDiff": 100 * (scores[low][1] - ad),
        "change": 100 * int(best != hero),
        "less": 100 * int(scores[low][1] < ad),
    }


def descriptive(g, g0, traces, options):
    n = len(traces)
    all_fights = sum(len(q["battles"]) for q in traces)
    draws = sum(q["won"] == "draw" for r in traces for q in r["battles"])
    a, b = totals(g, floor=1), totals(g, floor=2)
    if a["n"] != n or b["n"] != n:
        raise ValueError("missing starts")
    extra = totals(g, extra=True)
    old = totals(g, extra=False)
    late = draws - a["draw"] - b["draw"]
    data = {
        "starts": n,
        "battles": all_fights,
        "draws": draws,
        "drawPct": pct(draws, all_fights),
        "oldEarlyAll": pct(old["draw"], all_fights),
        "withoutExtra": pct(draws - extra["draw"], all_fights),
        "lateRate": pct(late, all_fights - 2 * n),
        "lateCount": late,
        "extraEarly": extra["draw"],
        "familiarEarly": old["draw"],
        "fixedStack2": standardize(g, g0),
    }
    for floor in (1, 2):
        part = totals(g, floor=floor)
        data["repeat" + str(floor)] = pct(part["repeat"], part["draw"])
        data["fatigue" + str(floor)] = pct(part["fatigue"], n)
        for group, filters in [
            ("all", {}),
            ("extra", {"extra": True}),
            ("extraDiff", {"extra": True, "mirror": False}),
            ("old", {"extra": False}),
            ("mirror", {"mirror": True}),
            ("plain", {"extra": False, "mirror": False, "stacked": False}),
            ("stack", {"stacked": True}),
        ]:
            if floor == 1 and group == "stack":
                continue
            u = totals(g, floor=floor, **filters)
            for k, val in [
                ("freq", pct(u["n"], n)),
                ("draw", pct(u["draw"], n)),
                ("conditional", pct(u["draw"], u["n"])),
            ]:
                data[f"{group}{floor}_{k}"] = val
    for k in options[0]:
        if k not in ("actual", "best", "low"):
            data["first_" + k] = fmean(v[k] for v in options)
    return data


def contrasts(fields, blocks):
    vals = {(r["case"], r["block"]): r for r in fields}
    if len(vals) != len(fields) or set(vals) != set(product(CASES, blocks)):
        raise ValueError("missing or duplicate field")
    for k in fields[0]:
        if k in ("case", "block"):
            continue
        for a, b in (
            ("current", ""),
            ("expanded", ""),
            ("copies", ""),
            ("expanded", "current"),
            ("expanded", "copies"),
        ):

            def at(label, i, metric=k):
                if not label:
                    return 0
                cs = COPIES if label == "copies" else [label]
                nums = [vals[c, i][metric] for c in cs]
                return fmean(nums) if all(x is not None for x in nums) else None

            pairs = [(at(a, i), at(b, i)) for i in blocks]
            yield {
                "metric": k,
                "case": a,
                "against": b,
                **stats([x - y for x, y in pairs if x is not None and y is not None]),
            }


def score(root, blocks):
    original = read(root / "reference.json")["heroes"]
    dst = root / "first-rows"
    fields = []
    categories = []
    examples = []
    for i in blocks:
        g0 = p0 = None
        for case in CASES:
            settings, files, _ = inputs(root, case, i)
            config = read(files[0])
            if config["heroes"][: len(original)] != original:
                raise ValueError("old bodies changed")
            heroes = {h["name"]: h for h in config["heroes"]}
            added = {h["name"] for h in config["heroes"][len(original) :]}
            games = capture(root, case, i, False)
            g = groups(games, heroes, added)
            traces = list(stream(files[2]))
            if len(traces) != settings["runs"]:
                raise ValueError("missing traces")
            observed = Counter()
            for game, trace in zip(games, traces, strict=True):
                if trace["seed"] != game["seed"]:
                    raise ValueError("different starts")
                for t, r in zip(trace["battles"][:2], game["battles"], strict=True):
                    if any(t[k] != r[k] for k in ("won", "last", "turns")):
                        raise ValueError("fight mismatch")
                f = game["battles"][0]
                observed[f["own"][0]["hero"], f["enemy"][0]["hero"], f["won"]] += 1
            pairs = matrix(files[0], observed)
            if case == "current":
                g0, p0 = g, pairs
            opponents = []
            for e in read(files[1])["floors"][0]:
                (unit,) = e["team"]
                (name,) = unit["looks"]
                hero = heroes[name]
                (node,) = unit["nodes"]
                if (
                    node["level"] != hero["level"]
                    or node["dir"] != hero["side"]
                    or node["ability"] != hero["ability"]
                    or any(unit[k] != hero[k] for k in ("p", "hp", "trigger"))
                ):
                    raise ValueError("unexpected first opponent")
                opponents.append(name)
            scores = expected(pairs, opponents)
            opts = []
            for game in games:
                (unit,) = game["battles"][0]["own"]
                if unit["side"] != heroes[unit["hero"]]["side"]:
                    raise ValueError("re-aimed opening")
                opts.append(alternatives(game, scores))
            stamp = {"case": case, "block": i}
            fields.append(
                {**stamp, **descriptive(g, g0, traces, opts), "fixedPair1": familiar(pairs, p0)}
            )
            categories.extend({**stamp, **row} for row in group_rows(g, len(games)))
            seen = set()
            for r, o in zip(games, opts, strict=True):
                for kind in ("best", "low"):
                    if o[kind] != o["actual"] and kind not in seen:
                        seen.add(kind)
                        examples.append(
                            {
                                **stamp,
                                "seed": r["seed"],
                                "example": kind,
                                "row": " / ".join(r["visible"]),
                                **o,
                            }
                        )
    save(dst / "fields.csv", fields)
    save(dst / "groups.csv", categories)
    save(dst / "effects.csv", list(contrasts(fields, blocks)))
    save(dst / "examples.csv", examples)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("intake", type=Path)
    parser.add_argument("stage", choices=["replay", "score"])
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--cases", nargs="+", choices=CASES, default=CASES)
    parser.add_argument("--blocks", nargs="+", type=int, default=list(range(10)))
    a = parser.parse_args()
    if (
        len(set(a.cases)) != len(a.cases)
        or len(set(a.blocks)) != len(a.blocks)
        or min(a.blocks) < 0
    ):
        raise ValueError("check blocks and libraries")
    if a.stage == "replay":
        tasks = list(product(a.blocks, a.cases))

        def task(job):
            i, case = job
            capture(a.intake, case, i, True)

        with ThreadPoolExecutor(a.jobs) as executor:
            list(executor.map(task, tasks))
    else:
        if set(a.cases) != set(CASES):
            raise ValueError("score complete comparisons")
        score(a.intake, a.blocks)


if __name__ == "__main__":
    main()
