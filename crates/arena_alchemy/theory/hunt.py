"""When both cards appear on floor three, isolate the choice of trigger.

Compare the binding decision to always keeping each of the two, including
the *same* extra purchase in all three strategies. Repeat against ordinary
play from before either purchase. The shop does not know which enemy comes
next. This is a rare conditional sample. Do not extrapolate to all starts.
"""

import argparse
from pathlib import Path
from statistics import mean

from menu import load_case
from observations import rate, write
from pieces import interval
from seals import kits
from shelves import stats


def validate(r):
    m = r["matched"]
    k = m["choice"]
    on = r["on_board"]
    now = r["offered_now"]
    if on is not None:
        assert k == on == max(i for i, v in enumerate(m["sources"]) if v)
        assert r["added"] is None and r["rolls"] == 0
        assert m["same"] == [r["a"], r["b"]]
    else:
        assert not any(m["sources"])
        assert (r["added"] is None) == (k is None)
        if now is not None:
            assert k == now and r["rolls"] == 0 and r["added"] in r["offers"]
        else:
            assert r["rolls"] in (1, 2)
        if k is None:
            assert r["rolls"] == 2 and m["same"][0] == m["same"][1]
    assert r["find"] == m["same"][k or 0]
    return k


def summarize(plays):
    modes = [
        ("all", lambda r: True),
        ("already", lambda r: r["on_board"] is not None),
        ("both", lambda r: all(r["matched"]["sources"])),
        ("lack", lambda r: r["on_board"] is None),
        ("available", lambda r: r["added"] is not None and r["rolls"] == 0),
        ("needRoll", lambda r: r["rolls"] > 0),
        ("pickA", lambda r: r["matched"]["choice"] == 0),
        ("pickB", lambda r: r["matched"]["choice"] == 1),
        ("miss", lambda r: r["matched"]["choice"] is None),
    ]
    for key, keep in modes:
        sample = [r for r in plays if keep(r)]
        if not sample:
            continue
        options = {
            "free": [r["free"] for r in sample],
            "both": [r["both"] for r in sample],
            "noRoll": [r["find"] if not r["rolls"] else r["both"] for r in sample],
            "fixedA": [r["matched"]["same"][0] for r in sample],
            "fixedB": [r["matched"]["same"][1] for r in sample],
            "choose": [r["find"] for r in sample],
        }
        for metric in ("fourth", "live_pair", "fifth", "clear"):
            actual = options["choose"]
            d = {
                "group": key,
                "shops": len(sample),
                "metric": metric,
                "chooseB": rate(r["matched"]["choice"] == 1 for r in sample),
                "added": rate(r["added"] is not None for r in sample),
                "rolls": round(mean(r["rolls"] for r in sample), 3),
            }
            for name, rows in options.items():
                d[name] = rate(r[metric] for r in rows)
                if name == "choose":
                    continue
                stem = "vs" + name[0].upper() + name[1:]
                d[stem], d[stem + "Lo"], d[stem + "Hi"] = interval(
                    [x[metric] - y[metric] for x, y in zip(actual, rows, strict=True)]
                )
            yield d


def compare(a):
    choices = kits()
    for name in a.only:
        c = choices[name]
        if a.adjusted:
            stats(c)
        samples = []
        for i in range(a.count):
            part = load_case(a, name, c, i, "hunt")
            for r in part:
                validate(r)
            samples.extend(part)
            if a.each:
                for row in summarize(part):
                    yield {"case": name, "block": i, **row}
        if not a.each:
            for row in summarize(samples):
                yield {"case": name, "block": "all", **row}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--only", nargs="+", default=["immediate"])
    p.add_argument("--count", type=int, default=4)
    p.add_argument("--n", type=int, default=208)
    p.add_argument("--seed", type=int, default=770000000)
    p.add_argument("--adjusted", action="store_true")
    p.add_argument("--compute", action="store_true")
    p.add_argument("--each", action="store_true")
    write(compare(p.parse_args()))
