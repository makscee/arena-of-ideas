"""When both supplies are visible, what breaks the tie?

Freeze the rules below after the first seal studies, then test on new shops.
Never filter the sample on combat. The pooled result is primary. Rows where
both fired on the same enemy are descriptive only, as this is post-treatment.
"""

import argparse
from pathlib import Path
from statistics import mean

from menu import load_case
from observations import rate, write
from pieces import interval
from seals import kits
from shelves import stats

# Short names here refer to experiment cases, not to proposed card names.
RULES = {
    # With immediate response, favour a repeatable source of Plague.
    "immediate": ("Injector", "b"),
    "immediate-take": ("Injector", "b"),
    "cost8": ("Injector", "b"),
    "cost12": ("Injector", "b"),
    "free12": ("Injector", "b"),
    # A Bat starts with overheal on itself. Physician puts it on an ally.
    # This could matter more for a listener waiting on that ally's Strike.
    "cross": ("Bat", "a"),
    "big": ("Bat", "a"),
    "timing": ("Bat", "a"),
    "now": ("Injector", "b"),
}


def point(row, k, hero, yes):
    n = row["fights"]
    layout = row["layouts"]
    i, j = (1, 2) if k == 3 else (k, k)
    a, b = layout[i]["a"], layout[j]["b"]
    ma, mb = layout[i]["mute"], layout[j]["mute"]
    first = a["wins"]
    second = b["wins"]
    both = a["heard"] & b["heard"]
    assert n <= 64
    for v in (a, b, ma, mb):
        assert v["wins"] < 1 << n and v["heard"] < 1 << n
    assert not ma["heard"] and not mb["heard"]
    present = hero in row["allies"]
    choice = 0 if (yes == "a") == present else 1
    scores = [first.bit_count() / n, second.bit_count() / n]
    quiet = [ma["wins"].bit_count() / n, mb["wins"].bit_count() / n]
    return {
        "a": scores[0],
        "b": scores[1],
        "muteA": quiet[0],
        "muteB": quiet[1],
        "usesA": a["times"] / n,
        "usesB": b["times"] / n,
        "both": both.bit_count() / n,
        "reliable": min(a["heard"].bit_count(), b["heard"].bit_count()) >= 0.7 * n,
        "either": (a["heard"] | b["heard"]).bit_count() / n,
        "activeChoice": ((first, second)[choice] & both).bit_count() / n,
        "activeA": (first & both).bit_count() / n,
        "activeB": (second & both).bit_count() / n,
        "betterA": scores[0] - quiet[0],
        "betterB": scores[1] - quiet[1],
        "difference": scores[0] - scores[1],
        "policy": scores[choice],
        "present": present,
    }


def describe(rows, k, rule):
    v = [point(row, k, *rule) for row in rows]

    def pp(xs):
        return round(100 * mean(xs), 2) if xs else None

    def pct(key):
        return pp([x[key] for x in v])

    def mult(key):
        return round(mean(x[key] for x in v), 3)

    present = [x["difference"] for x in v if x["present"]]
    absent = [x["difference"] for x in v if not x["present"]]
    result = {
        "mode": ("same", "orderA", "orderB", "separate")[k],
        "shops": len(rows),
        "if": rule[0],
        "yes": rule[1],
        "present": len(present),
        "a": pct("a"),
        "b": pct("b"),
        "policy": pct("policy"),
        "aMinusBWhen": pp(present),
        "aMinusBElse": pp(absent),
        "bothFire": pct("both"),
        "bothOften": pct("reliable"),
        "anyFire": pct("either"),
        "timesA": mult("usesA"),
        "timesB": mult("usesB"),
        "bothHelp": rate(min(x["betterA"], x["betterB"]) >= 0.1 for x in v),
        "aHelps": pct("betterA"),
        "bHelps": pct("betterB"),
        "aheadA": rate(x["difference"] >= 0.1 for x in v),
        "aheadB": rate(x["difference"] <= -0.1 for x in v),
    }
    for key in ("a", "b"):
        col = "vs" + key.upper()
        result[col], result[col + "Lo"], result[col + "Hi"] = interval(
            [x["policy"] - x[key] for x in v]
        )
    for has, suffix in ((True, "When"), (False, "Else")):
        group = [x for x in v if x["present"] == has]
        reject = "betterA" if (rule[1] == "b") == has else "betterB"
        # A weak second choice can explain a large policy gain. Test it
        # against a muted twin with all its stats and both nodes intact.
        for key, name in (("difference", "gap"), (reject, "rejected")):
            col = name + suffix
            result[col], result[col + "Lo"], result[col + "Hi"] = (
                interval([x[key] for x in group]) if group else (None, None, None)
            )
        result["often" + suffix] = pp([x["difference"] for x in group if x["reliable"]])
    denom = sum(x["both"] for x in v)
    for name in ("activeA", "activeB", "activeChoice"):
        result[name] = round(100 * sum(x[name] for x in v) / denom, 2) if denom else None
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
            part = load_case(a, name, c, i, "dual")
            ids = [(r["seed"], r["allies"]) for r in part]
            assert common.setdefault(i, ids) == ids
            assert all(
                set(r["allies"]) & {"Bat", "Physician"} and set(r["allies"]) & {"Virus", "Injector"}
                for r in part
            )
            runs.extend(part)
            if a.each:
                for k in range(4):
                    yield {"case": name, "block": i, **describe(part, k, RULES[name])}
        if not a.each:
            for k in range(4):
                yield {"case": name, "block": "all", **describe(runs, k, RULES[name])}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument(
        "--only", nargs="+", choices=list(RULES), default=["immediate", "cross", "timing", "big"]
    )
    p.add_argument("--count", type=int, default=4)
    p.add_argument("--n", type=int, default=160)
    p.add_argument("--seed", type=int, default=464000000)
    p.add_argument("--adjusted", action="store_true")
    p.add_argument("--compute", action="store_true")
    p.add_argument("--each", action="store_true")
    write(compare(p.parse_args()))
