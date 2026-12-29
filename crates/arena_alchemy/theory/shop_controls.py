"""Falsification report for plan 07. These are offline controls,
never selectable heroes or game content. The quick calibration is separate
from the ten full-strength fields.
"""

import argparse
import csv
from collections import defaultdict
from pathlib import Path
from statistics import fmean

from shop_pairs import save
from shop_results import measured
from shop_stats import pp


def calibration(root, blocks):
    grouped = defaultdict(list)
    for i in blocks:
        standard = measured(root, "checked", i)
        stronger = measured(root, "bulk", i)
        for v, w in zip(standard, stronger, strict=True):
            assert all(v[k] == w[k] for k in ("block", "index", "run", "seed", "hero", "slot"))
            base, bulk = v["data"], w["data"]
            assert all(base[k] == bulk[k] for k in ("buy", "pass", "blank"))
            grouped[v["hero"]].append((base, bulk))

    for name, pairs in grouped.items():

        def delta(arm, ref, metric="three", n=0, pairs=pairs):
            return pp(fmean(item[n][arm][metric] - item[n][ref][metric] for item in pairs))

        def rate(arm, metric, pairs=pairs):
            return pp(fmean(row[arm][metric] for row, _ in pairs))

        def duplicate(arm, ref, n, pairs=pairs):
            return sum(
                all(
                    row[n][arm][k] == row[n][ref][k]
                    for k in ("first", "later", "three", "wins", "clear", "active", "work")
                )
                for row in pairs
            )

        for arm, ref, n in (("buy", "twin", 0), ("stat", "stat_blank", 1)):
            assert duplicate(arm, ref, n) == len(pairs)
        assert not rate("no_trigger", "active") and not rate("no_ability", "work")
        yield {
            "hero": name,
            "shops": len(pairs),
            "twinIdentical": duplicate("buy", "twin", 0),
            "twinDifference": delta("buy", "twin"),
            "strongIdentical": duplicate("stat", "stat_blank", 1),
            "strongBenefit": delta("stat", "pass", n=1),
            "strongIdentity": delta("stat", "stat_blank", n=1),
            "strongBenefitFirst": delta("stat", "pass", "first", 1),
            "strongClear": delta("stat", "pass", "clear", 1),
            "doubleBenefit": delta("stat", "pass"),
            "liveBenefit": delta("buy", "pass"),
            "liveIdentity": delta("buy", "blank"),
            "vsUnforced": delta("buy", "free"),
            "triggerMutedActs": rate("no_trigger", "active"),
            "triggerMutedNodeActs": rate("no_trigger", "work"),
            "abilityMutedActs": rate("no_ability", "work"),
            "abilityMutedTriggerActs": rate("no_ability", "active"),
            "triggerGain": delta("buy", "no_trigger"),
            "abilityGain": delta("buy", "no_ability"),
            "single": rate("buy", "listener"),
            "joint": rate("buy", "together"),
        }


def check(directory):
    with (directory / "suppliers.csv").open() as f:
        rows = list(csv.DictReader(f))
    recovered = {
        (r["hero"], r["candidate"]) for r in rows if r["limited"] == "1" and r["required"] == "1"
    }
    assert recovered == {("Guardian", "Keeper"), ("Ritualist", "Planter")}, recovered
    for h, c in recovered:
        real = next(
            r for r in rows if r["hero"] == h and r["candidate"] == c and r["limited"] == "0"
        )
        assert int(real["withoutActive"]) > 0 and real["required"] == "0"


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("out", type=Path)
    a = p.parse_args()
    check(a.out)
    save(a.out / "calibration.csv", list(calibration(a.root, [0, 1])))
