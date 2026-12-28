"""Both pieces were offered on floor three. How much to commit?

No filtering for a supplier, a fourth-shop helper, a win or any later offer.
Every continuation covers the remaining gold in the same shop. A new search
may replace pieces, make other fusions, move abilities, stack, sell or reroll.
"""

import argparse
from pathlib import Path
from statistics import mean

from menu import load_case
from observations import rate, write
from pieces import interval
from seals import kits
from shelves import stats


def policies(row):
    carried, now = row["on_board"], row["offered_now"]
    visible = carried if carried is not None else now
    choose = "b" if visible == 1 else "a"
    rule = "b" if carried == 1 else "a"
    return {
        # Start unrestricted play on the 3rd floor or only take ONE known fit.
        "free": row["free"],
        "pick": row["pick"],
        # The rest have bought both and played the third fight before intervening.
        "both": row["both"],
        "a": row["a"],
        "b": row["b"],
        "allies": row[rule],
        "shop": row[choose],
        "wait": row["both" if carried is None else rule],
        "visible": row["both" if visible is None else choose],
        "buy": row["both" if visible is None else "find"],
        "find": row["find"],
    }


def results(samples):
    for group, test in (
        ("all", lambda _: True),
        ("have", lambda r: r["on_board"] is not None),
        ("lack", lambda r: r["on_board"] is None),
        ("offered", lambda r: r["on_board"] is None and r["offered_now"] is not None),
        ("miss", lambda r: r["on_board"] is None and r["offered_now"] is None),
    ):
        rows = [r for r in samples if test(r)]
        if not rows:
            continue
        options = [policies(r) for r in rows]
        for k in options[0]:
            result = {
                "group": group,
                "action": k,
                "shops": len(rows),
                "thirdBoth": rate(r["third"] for r in rows),
                "searchSupplies": rate(r["added"] is not None for r in rows),
                "searchRolls": round(mean(r["rolls"] for r in rows), 3),
            }
            for key in options[0][k]:
                result[key] = rate(p[k][key] for p in options)
            for x in ("free", "both", "a", "b"):
                for key in ("fourth", "clear"):
                    base = key + "Vs" + x.title()
                    result[base], result[base + "Lo"], result[base + "Hi"] = interval(
                        [p[k][key] - p[x][key] for p in options]
                    )
            yield result


def compare(a):
    configs = kits()
    common = {}
    for name in a.only:
        c = configs[name]
        if a.adjusted:
            stats(c)
        runs = []
        for i in range(a.count):
            part = load_case(a, name, c, i, "recruit")
            ids = [(r["seed"], r["allies"], r["offers"]) for r in part]
            assert common.setdefault(i, ids) == ids
            assert all(0 <= r["rolls"] <= 2 and len(r["offers"]) == 5 for r in part)
            assert all(r["pick"] == r["free"] for r in part if r["on_board"] is None)
            assert all(
                r["find"] == policies(r)["allies"] for r in part if r["on_board"] is not None
            )
            runs.extend(part)
            if a.each:
                for row in results(part):
                    yield {"case": name, "block": i, **row}
        if not a.each:
            for row in results(runs):
                yield {"case": name, "block": "all", **row}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--only", nargs="+", default=["immediate", "cross"])
    p.add_argument("--count", type=int, default=4)
    p.add_argument("--n", type=int, default=160)
    p.add_argument("--seed", type=int, default=428000000)
    p.add_argument("--adjusted", action="store_true")
    p.add_argument("--compute", action="store_true")
    p.add_argument("--each", action="store_true")
    write(compare(p.parse_args()))
