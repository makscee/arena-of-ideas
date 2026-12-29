"""An inexpensive, advisory first-fight test. No tower or shop is grown here."""

import argparse
import json
import subprocess
from html import escape
from itertools import product
from pathlib import Path

from field import ROOT
from proposals import digest, keep, read
from shop_test import hashfile

PROGRAM = ROOT / "examples/openers"


def starters(content):
    return [h["name"] for h in content["heroes"] if h["tier"] == 1]


def matrix(names, results):
    wanted = set(product(names, repeat=2))
    if len(set(names)) != len(names) or not names:
        raise ValueError("the first tier needs distinct offer names")
    pairs = {}
    for r in results:
        key = r["own"], r["enemy"]
        if key not in wanted or key in pairs:
            raise ValueError("unexpected or repeated starter matchup")
        n = r["battles"]
        if (
            n != 64
            or any(
                type(r[k]) is not int or not 0 <= r[k] <= n
                for k in ("win", "draw", "first", "worked")
            )
            or r["win"] + r["draw"] > n
        ):
            raise ValueError("inconsistent results for a starter matchup")
        pairs[key] = r
    if set(pairs) != wanted:
        raise ValueError("missing starter matchup")
    return pairs


def card(h, opponents, results):
    # Each opponent gets equal weight. A tie costs a life on this floor.
    r = [results[h, foe] for foe in opponents if foe != h]
    n = sum(q["battles"] for q in r)
    won = sum(q["win"] for q in r)
    draws = sum(q["draw"] for q in r)
    return {
        "opponents": len(r),
        "n": n,
        "wins": won,
        "draws": draws,
        "losses": n - won - draws,
        "oneTurn": sum(q["first"] for q in r),
        "alwaysBeat": [q["enemy"] for q in r if q["win"] == q["battles"]],
        "neverBeat": [q["enemy"] for q in r if not q["win"]],
        "alwaysDraw": [q["enemy"] for q in r if q["draw"] == q["battles"]],
    }


def warnings(r):
    if not r["n"]:
        return ["No different opponent was available"]
    if r["wins"] == r["n"]:
        return ["Won every sampled fight against the previous starters"]
    if r["wins"] == 0:
        return ["Never saved a life against a previous starter"]
    return []


def summarize(original, trial, before, after):
    old, new = starters(original), starters(trial)
    if new[: len(old)] != old:
        raise ValueError("the earlier first tier must be preserved")
    prior = matrix(old, before)
    pairs = matrix(new, after)
    changed = [list(k) for k, v in prior.items() if pairs[k] != v]
    return {
        "previous": old,
        "incumbentChanges": changed,
        "cards": [
            {
                "hero": h,
                "old": card(h, old, pairs),
                "all": card(h, new, pairs),
                "mirror": pairs[h, h],
                "warnings": warnings(card(h, old, pairs)),
            }
            for h in new[len(old) :]
        ],
    }


def describe(row):
    r = row["old"]
    label = row["hero"].replace("_", " ")
    w, d, loss, n = (r[k] for k in ["wins", "draws", "losses", "n"])
    first = r["oneTurn"]
    s = (
        f"{label} won {w}, drew {d} and lost {loss} of {n} fights against the previous "
        f"starters. {first} ended on turn one."
    )
    if r["alwaysDraw"]:
        s += (
            " Every fight was a draw against "
            + ", ".join(h.replace("_", " ") for h in r["alwaysDraw"])
            + "."
        )
    if row["warnings"]:
        s += " " + ". ".join(row["warnings"]) + "."
    return s


def panel(folder):
    file = folder / "starters.json"
    if not file.exists():
        return ""
    record = read(file)
    if record["content"] != [digest(read(folder / f)) for f in ("reference.json", "trial.json")]:
        raise ValueError("starter report belongs to a different roster")
    info = record["summary"]
    rows = "".join("<li>" + escape(describe(r)) + "</li>" for r in info["cards"])
    if info["incumbentChanges"]:
        rows += "<li>Existing matchups changed. Inspect the prior and trial logs.</li>"
    if not rows:
        return ""
    return (
        '<details class="trial"><summary>What can beat the new starters?</summary>'
        "<p>Each earlier starter gets 32 draws of the battle seed with both starting sides. "
        "Losing or drawing costs one life. These are isolated first fights. "
        "The shops, future choices and later floors do not enter this table.</p>"
        f"<ul>{rows}</ul>"
        "<small>See starters.json for mirrors, other additions and all ordered pairs. "
        "Use the whole-library tests to judge pacing and repeated use.</small></details>"
    )


def run(folder):
    paths = [folder / f for f in ("reference.json", "trial.json")]
    tables = [
        [
            json.loads(row)
            for row in subprocess.check_output([PROGRAM, path, "--pairs"], text=True).splitlines()
        ]
        for path in paths
    ]
    content = [read(p) for p in paths]
    summary = summarize(*content, *tables)
    keep(
        folder / "starters.json",
        {
            "program": hashfile(PROGRAM),
            "content": list(map(digest, content)),
            "prior": tables[0],
            "trial": tables[1],
            "summary": summary,
        },
    )
    for row in summary["cards"]:
        print(describe(row))
    if summary["incumbentChanges"]:
        print("Existing matchups changed. Inspect starters.json.")
    print("First fights only. No admission decision.", folder / "starters.json")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("folder", type=Path)
    run(p.parse_args().folder)
