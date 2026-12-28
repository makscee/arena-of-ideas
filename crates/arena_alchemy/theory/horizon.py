"""Follow a trigger choice through later purchases and new fusions.

A later rematch changes only the original trigger on the actual field. It
requires both original nodes and that trigger to have survived the shop.
Report separately the average over retained boards and the average over all
eligible shops, counting no effect after a loss or replacement.
"""

import argparse
from pathlib import Path
from statistics import mean

from clash import pairs
from menu import load_case
from observations import rate, write
from pieces import interval
from seals import kits
from shelves import stats


def policy(name, row):
    allies = set(row["allies"])
    if name.startswith("race-"):
        return int("Ritualist" in allies)
    if name == "timing":
        return int("Bat" not in allies and bool(allies & {"Virus", "Injector"}))
    return int(bool(allies & {"Virus", "Injector"}))


def grade(name, rows):
    assert all(r["gold"] == 5 for r in rows)
    decisions = [policy(name, r) for r in rows]

    def pp(v):
        return round(mean(v) * 100, 2) if v else None

    data = {"shops": len(rows), "chooseB": sum(decisions), "third": rate(r["third"] for r in rows)}
    for outcome in ("fourth", "fifth", "clear"):
        values = [[int(arm[outcome]) for arm in r["arms"]] for r in rows]
        choices = [v[j] for v, j in zip(values, decisions, strict=True)]
        data[outcome] = pp(choices)
        for k, letter in enumerate("AB"):
            f = outcome + letter
            data[f] = pp([v[k] for v in values])
            data[f + "Gain"], data[f + "Lo"], data[f + "Hi"] = interval(
                [q - v[k] for q, v in zip(choices, values, strict=True)]
            )
    for k in (0, 1):
        for label in ("fourth", "fifth", "clear"):
            delta = [
                int(row["arms"][0][label]) - int(row["arms"][1][label])
                for row, j in zip(rows, decisions, strict=True)
                if j == k
            ]
            data[label + "Gap" + "AB"[k]] = pp(delta)
    for key in ("picked", "other"):
        # In both arms define gains from the perspective of the frozen policy.
        boards = []
        for r, q in zip(rows, decisions, strict=True):
            i = q if key == "picked" else 1 - q
            boards.append((q, r["arms"][i]["floors"]))
        assert all(b for _, b in boards)
        data[key + "Fourth"] = rate(b[0]["heard"] for _, b in boards)
        outcomes = []
        keep = []
        for q, b in boards:
            rematches = b[2:5]
            total = 0
            for f in rematches:
                assert f["trials"] == 32
                gap = (f["wins"][q] - f["wins"][1 - q]) / f["trials"]
                total += gap
                if f["retained"]:
                    keep.append(gap)
                else:
                    assert gap == 0
            outcomes.append(total / 3)
        data[key + "N"] = len(keep)
        data[key + "Kept"] = round(100 * len(keep) / (3 * len(rows)), 2)
        data[key + "Conditional"] = pp(keep)
        data[key + "Gain"], data[key + "Lo"], data[key + "Hi"] = interval(outcomes)
    return data


def run(a):
    configs = {**kits(), **pairs(True)}
    common = {}
    for name in a.only:
        c = configs[name]
        if a.adjusted:
            stats(c)
        runs = []
        for i in range(a.count):
            part = load_case(a, name, c, i, a.mode)
            ids = [(r["seed"], tuple(r["allies"])) for r in part]
            assert common.setdefault(i, ids) == ids
            runs.extend(part)
            if a.each:
                yield {"case": name, "block": i, **grade(name, part)}
        if not a.each:
            yield {"case": name, "block": "all", **grade(name, runs)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--only", nargs="+", default=["race-24-2", "immediate", "timing"])
    p.add_argument("--count", type=int, default=4)
    p.add_argument("--n", type=int, default=200)
    p.add_argument("--mode", choices=("resume", "save"), default="resume")
    p.add_argument("--seed", type=int, default=610000000)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--adjusted", action="store_true")
    p.add_argument("--each", action="store_true")
    write(run(p.parse_args()))
