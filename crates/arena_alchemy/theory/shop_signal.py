"""Direct visible links on new fields. No learned weights or retrieval of future allies."""

import argparse
import json
from bisect import bisect_left, bisect_right
from collections import defaultdict
from pathlib import Path
from statistics import fmean

from shop_context import facts
from shop_pairs import save
from shop_results import measured
from shop_stats import columns, stats
from shop_test import DEFAULT, hashfile


def band(scores, value):
    """Use the tie group's midpoint, including a constant-strength field."""
    return ((bisect_left(scores, value) + bisect_right(scores, value)) * 3) // (2 * len(scores))


def visible(c, r, slot):
    legal, x = facts(c, r, slot)
    linked = bool({"links other in>=1", "links other out>=1"}.intersection(x[3]))
    strength = sum(u["p"] + u["hp"] + sum(n["level"] for n in u["nodes"]) for u in r["team"])
    return {
        "legal": legal,
        "linked": linked,
        "strength": strength,
        "full": len(r["team"]) == c["team_size"],
    }


def source(root, study, path, i):
    c = json.loads(path.read_text())
    meta = json.loads((root / study / f"{i}.settings").read_text())
    if meta["content"] != hashfile(path):
        raise ValueError("configuration mismatch")
    rows = []
    strengths = defaultdict(list)
    for r in measured(root, study, i):
        v = visible(c, r["snap"]["run"], r["slot"])
        assert v["legal"] == ("stack" in r["data"])
        strengths[r["floor"]].append(v["strength"])
        y = {k: x["three"] for k, x in r["data"].items()}
        rows.append({"hero": r["hero"], "floor": r["floor"], **v, "outcomes": y})
    for s in strengths.values():
        s.sort()
    for r in rows:
        r["band"] = band(strengths[r["floor"]], r["strength"])
    return rows


def compare(rows, a, b):
    values = defaultdict(lambda: ([], []))
    n = links = 0
    by_name = defaultdict(list)
    for r in rows:
        if a == "stack" and not r["legal"]:
            continue
        outcome = r["outcomes"][a] - r["outcomes"][b]
        l = r["linked"]
        n += 1
        links += int(l)
        by_name[r["hero"]].append((l, outcome))
        key = tuple(r[k] for k in ("hero", "floor", "band", "full", "legal"))
        values[key][l].append(outcome)
    cells = []
    for key, (off, on) in values.items():
        if not (off and on):
            continue
        weight = (len(off) * len(on)) / (len(off) + len(on))
        cells.append((weight, fmean(off), fmean(on), len(off) + len(on), key[0]))

    def weighted(k):
        return sum(x[0] * x[k] for x in cells) / sum(x[0] for x in cells)

    def policy(take):
        # Equal weight by offer only on the unconditioned recruit-vs-pass test.
        return fmean(fmean(v * (int(l) - take) for l, v in xs) for xs in by_name.values())

    result = {
        "all": n,
        "linked": links,
        "covered": sum(x[3] for x in cells),
        "heroes": len({x[4] for x in cells}),
        "cells": len(cells),
    }
    if a == "buy" and b == "pass" and n:
        result.update(vsBuy=policy(1), vsPass=policy(0))
    if cells:
        result.update(
            unlinked=weighted(1), linkedValue=weighted(2), difference=weighted(2) - weighted(1)
        )
    return result


def analyze(data):
    for a, b in (
        ("buy", "matched"),
        ("stack", "pass"),
        ("buy", "blank"),
        ("buy", "pass"),
        ("matched", "pass"),
        ("blank", "pass"),
    ):
        fields = [compare(x, a, b) for x in data]
        row = {"first": a, "second": b, "fields": len(fields)}
        for k in ("all", "linked", "covered", "cells"):
            row[k] = sum(x[k] for x in fields)
        row["minHeroes"] = min(x["heroes"] for x in fields)
        for k in ("unlinked", "linkedValue", "difference", "vsBuy", "vsPass"):
            if all(k in x for x in fields):
                columns(row, k, stats(x[k] for x in fields), more=k == "difference")
        yield row


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("study")
    p.add_argument("out", type=Path)
    p.add_argument("--content", type=Path, default=DEFAULT)
    p.add_argument("--blocks", nargs="+", type=int, default=list(range(4, 10)))
    a = p.parse_args()
    save(a.out, list(analyze([source(a.root, a.study, a.content, i) for i in a.blocks])))
