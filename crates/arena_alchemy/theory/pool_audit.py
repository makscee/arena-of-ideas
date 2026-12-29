"""Paired roster comparisons. Score separately against their own and a fixed field.
The common field is grown only with the original content. A lost run can't
contribute a ninth-floor board, so also count it as a zero, with no filtering.
"""

import argparse
import json
import subprocess
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean

import cohorts
from field import ROOT
from observations import fold, pct, rate, read
from paths import winners
from shop_results import write
from shop_test import hashfile, stream


def fixed(part, target, panel, compute):
    path = target / "fixed.jsonl"
    meta = target / "fixed.settings"
    lib, sample = part / "library.json", part / "sample.jsonl"
    spec = {
        "seed": 9039999 + 137 * int(part.name),
        "files": [hashfile(p) for p in (lib, sample, panel)],
    }
    if compute and (
        not meta.is_file() or not path.is_file() or json.loads(meta.read_text()) != spec
    ):
        target.mkdir(parents=True, exist_ok=True)
        meta.unlink(missing_ok=True)
        subprocess.run(
            list(
                map(str, [ROOT / "examples/yardstick", lib, panel, sample, path, spec["seed"], 1])
            ),
            check=True,
        )
        meta.write_text(json.dumps(spec))
    assert json.loads(meta.read_text()) == spec
    data = list(stream(path))
    settings = json.loads((part / "settings.json").read_text())
    assert [r["seed"] for r in data] == list(
        range(settings["seed"], settings["seed"] + settings["runs"])
    )
    played = [r for r in data if r["tests"]]
    n = 2 * len(json.loads(panel.read_text())["floors"][8])
    assert n and all(r["tests"] == n for r in played)
    tally = Counter()
    for r in played:
        tally.update(r)
    return {
        "reach": pct(len(played), len(data)),
        "fixed": pct(tally["wins"], n * len(data)),
        "conditional": pct(tally["wins"], n * len(played)),
        "fixedFights": tally["tests"],
        "fixedDraws": pct(tally["draws"], tally["tests"]),
        "fixedGiant": pct(tally["giant"], tally["tests"]),
        "fixedEarly": pct(tally["early"], tally["tests"]),
    }


def activities(part):
    runs = list(read([part]))
    c = json.loads((part / "library.json").read_text())
    late = [a for r in runs for b in r["battles"][6:] for a in b["actors"]]
    wins = [r for r in runs if r["cleared"]]
    late_teams = [
        {y for b in r["battles"][7:] for a in b["actors"] for y in a["useful"]} for r in wins
    ]
    powers = {"bone", "plague", "bomb", "treant"}
    equipped = [{y for a in r["battles"][-1]["actors"] for y in a["abilities"]} for r in wins]
    prim = {y for h in c["heroes"] for y in (h["ability"],)}
    triggered = {a["trigger"] for a in late if a["fires"]}
    active = {y for s in late_teams for y in s}
    values = {
        "repeatTeam": rate(len(powers & s) >= 2 for s in equipped),
        "repeatUse": rate(len(powers & s) >= 2 for s in late_teams),
        "ordinary": rate(len(powers & s) < 2 for s in equipped),
        "noCore": pct(sum(not s & powers for s in late_teams), len(runs)),
        "away": pct(sum(len(powers & s) < 2 for s in late_teams), len(runs)),
        "activeT": len(triggered),
        "activeA": len(active),
        "idleA": len(prim - active),
        "outliers": rate(b["hit"] >= 1000000 for r in runs for b in r["battles"][6:]),
    }
    for k in sorted(prim | powers):
        values["win_" + k] = pct(sum(k in s for s in late_teams), len(runs))
    return values


def one(a, part):
    name = part.parent.name
    i = int(part.name)
    s = json.loads((part / "settings.json").read_text())
    assert hashfile(part / "library.json") == s["sha"]
    row = {"case": name, "block": i}
    row.update(fold([part]))
    assert row["runs"] == s["runs"]
    c = json.loads((part / "library.json").read_text())
    more = winners(c, [part])
    assert more["clears"] == row["wins"]
    row.update(more)
    row.update(activities(part))
    # The earlier survey calls the mean number of battles "reach".
    # This study needs the percentage arriving at the common ninth floor.
    row["meanFloors"] = row.pop("reach")
    row.update(fixed(part, a.out / name / part.name, a.fields / str(i) / "check.json", a.compute))
    assert row["reach"] == pct(row["n9"], row["runs"])
    if not a.no_duels:
        if row["n9"] < 140:
            raise ValueError(f"{name} block {i} has too few ninth-floor teams for equal cohorts")
        both, strict = cohorts.execute(a, part.parent, part)
        for k in (
            "two",
            "one",
            "patterns",
            "members",
            "impact",
            "order",
            "back",
            "cycles",
            "families",
            "topMembers",
        ):
            row["strict_" + k] = strict[k]
        row.update(anyTwo=both["two"], anyCycles=both["cycles"])
    return row


def tasks(a):
    config = json.loads((a.src / "index.json").read_text())
    cases = list(dict.fromkeys(r["case"] for r in config["libraries"]))
    for i in a.blocks or range(config["blocks"]):
        for name in cases:
            if a.only and name not in a.only:
                continue
            p = a.src / name / str(i)
            if not (p / "settings.json").is_file() and a.partial:
                continue
            s = json.loads((p / "settings.json").read_text())
            assert (s["runs"], s["seed"], s["tower_seed"], s["quick"], s["grow"]) == (
                config["runs"],
                config["seed"] + 10000 * i,
                config["tower"] + 7919 * i,
                config["quick"],
                config["grow"],
            )
            yield p


def summarize(rows):
    by = defaultdict(list)
    for r in rows:
        by[r["case"]].append(r)
    for k, z in by.items():
        data = {"case": k, "blocks": len(z), "total": sum(r["runs"] for r in z)}
        for col in z[0]:

            def num(v):
                return isinstance(v, (int, float))

            if col == "block" or not all(num(x[col]) for x in z):
                continue
            data[col] = round(mean(x[col] for x in z), 3)
        yield data


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("fields", type=Path)
    p.add_argument("--rounds", type=int, default=12)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--only", nargs="+")
    p.add_argument("--blocks", nargs="+", type=int)
    p.add_argument("--no-duels", action="store_true")
    p.add_argument("--each", action="store_true")
    p.add_argument("--partial", action="store_true")
    p.add_argument("--jobs", type=int, default=1)
    a = p.parse_args()
    with ThreadPoolExecutor(a.jobs) as ex:
        rows = list(ex.map(lambda t: one(a, t), tasks(a)))
    write(rows if a.each else summarize(rows))
