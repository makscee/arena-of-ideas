"""Both pieces have fought, are different colours and carry the same two
actions after fusion. Pick a trigger from the four visible allies only.
The diagnostic columns also lock the formation to each arm's chosen order.
"""

import argparse
import copy
from pathlib import Path
from statistics import mean

from candidates import probe
from menu import load_case
from observations import rate, write
from pieces import interval
from shelves import stats
from tempo import kits as timing


def kits():
    choices = timing()
    out = {}
    for k in (
        "immediate",
        "cross",
        "timing",
        "big",
        "extra",
        "heavy",
        "now",
        "immediate-aim",
        "cross-aim",
    ):
        c = choices[k]
        for j, colour in enumerate(("teal", "green")):
            c["abilities"]["y" + str(21 + j)]["colour"] = colour
            c["triggers"]["x" + str(20 + j)]["colour"] = colour
        out[k] = c
    for k in ("cross", "immediate", "big"):
        out[k + "-limit"] = probe(copy.deepcopy(out[k]), deposit=True)
        out[k + "-receipt"] = probe(copy.deepcopy(out[k]), receipt=True)
    for k in ("immediate", "now"):
        c = copy.deepcopy(out[k])
        for j in (20, 21):
            h = c["triggers"]["x" + str(j)]["hear"]
            h["take"] = h["on"]
        out[k + "-take"] = c
    # Neon suggested a more valuable response at the cost of the new HP.
    # Isolate that cost at the same multiplier, and its interaction with price.
    for k in ("cost8", "cost12", "free12"):
        c = copy.deepcopy(out["immediate"])
        h = c["triggers"]["x20"]
        if k != "free12":
            h["hear"]["take"] = "hp"
        h["mult"] = [8 if k == "cost8" else 12, 8]
        out[k] = c
    return out


def describe(rows):
    # This one question came from the initial shop screening, frozen before
    # looking at any of the fusions. Take Plague if we can apply it.
    def key(r):
        members = set(r["allies"])
        return (
            int(bool(members & {"Physician", "Bat"})),
            int(bool(members & {"Virus", "Injector"})),
        )

    visible = [key(r) for r in rows]
    yes = [v for _, v in visible]
    n = rows[0]["arms"][0]["fights"]
    assert all(x["fights"] == n for r in rows for x in r["arms"])
    scores = [[x["won"] / n for x in r["arms"]] for r in rows]

    def pp(xs):
        return round(mean(xs) * 100, 2) if xs else None

    def totals(s):
        a, b = [mean(x[k] for x in s) for k in (0, 1)]
        rule = [x[j] for x, j in zip(s, yes, strict=True)]
        return round(100 * (mean(rule) - max(a, b)), 2)

    decisions = [x[j] for x, j in zip(scores, yes, strict=True)]
    best = max((0, 1), key=lambda j: mean(x[j] for x in scores))
    diff = [q - s[best] for q, s in zip(decisions, scores, strict=True)]
    gain, lo, hi = interval(diff)
    result = {
        "shops": len(rows),
        "fights": len(rows) * n,
        "a": pp([x[0] for x in scores]),
        "b": pp([x[1] for x in scores]),
        "best": best,
        "rule": pp(decisions),
        "gain": gain,
        "lo": lo,
        "hi": hi,
        "distinct": rate(abs(x[1] - x[0]) >= 0.1 for x in scores),
        "ahead": rate(x[1] - x[0] >= 0.1 for x in scores),
        "behind": rate(x[0] - x[1] >= 0.1 for x in scores),
        "noFire": rate(r["arms"][j]["heard"] == 0 for r, j in zip(rows, yes, strict=True)),
        "fires": pp([r["arms"][j]["heard"] / n for r, j in zip(rows, yes, strict=True)]),
    }
    for j in (0, 1):
        alt = [row["swapped"][j] / n for row in rows]
        locked = [[x[0], z] if j == 0 else [z, x[1]] for x, z in zip(scores, alt, strict=True)]
        result["lock" + str(j)] = totals(locked)
        result["lockLarge" + str(j)] = rate(abs(x - y) >= 0.1 for x, y in locked)
    for name, pair in (("nothing", (0, 0)), ("hp", (1, 0)), ("plague", (0, 1)), ("both", (1, 1))):
        group = [q for q, w in zip(scores, visible, strict=True) if w == pair]
        result[name + "N"] = len(group)
        result[name + "A"] = pp([s[0] for s in group])
        result[name + "B"] = pp([s[1] for s in group])
    if rows[0]["arms"][0]["later"]:
        for label in ("beat_five", "clear"):
            actual = [[int(a["later"][label]) for a in r["arms"]] for r in rows]
            result[label + "A"] = pp([x[0] for x in actual])
            result[label + "B"] = pp([x[1] for x in actual])
            result[label] = pp([x[j] for x, j in zip(actual, yes, strict=True)])
            result[label + "Best"] = totals(actual)
            differences = [x[j] - x[best] for x, j in zip(actual, yes, strict=True)]
            result[label + "Gain"], result[label + "Lo"], result[label + "Hi"] = interval(
                differences
            )
    return result


def compare(a):
    configs = kits()
    common = {}
    for name in a.only:
        c = configs[name]
        if a.adjusted:
            stats(c)
        runs = []
        for i in range(a.count):
            part = load_case(a, name, c, i, a.mode)
            ids = [(row["seed"], row["allies"]) for row in part]
            assert common.setdefault(i, ids) == ids
            runs.extend(part)
            if a.each:
                yield {"case": name, "block": i, **describe(part)}
        if not a.each:
            yield {"case": name, "block": "all", **describe(runs)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--only", nargs="+", required=True)
    p.add_argument("--count", type=int, default=6)
    p.add_argument("--n", type=int, default=120)
    p.add_argument("--seed", type=int, default=321000000)
    p.add_argument("--mode", choices=("seal", "seal-rank", "seal-follow"), default="seal-rank")
    p.add_argument("--adjusted", action="store_true")
    p.add_argument("--compute", action="store_true")
    p.add_argument("--each", action="store_true")
    write(compare(p.parse_args()))
