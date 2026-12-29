"""Verify that the extra pairing observations changed no saved refusal outcome."""

import argparse
import csv
import sys
from itertools import product
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.avoid import COPIES, arms
from proposals import read
from shop_test import hashfile, stream

EXTRA = {"pair9", "pair_active"}


def same_run(old, new, heroes):
    if not EXTRA <= new.keys() or any(type(new[k]) is not bool for k in EXTRA):
        raise ValueError("the new run lacks pairing observations")
    if set(new) - set(old) != EXTRA or any(old[k] != new[k] for k in old):
        raise ValueError("the refusal replay changed")
    # Portraits prove which abilities are present, though they do not
    # generally identify which of several fused triggers was retained.
    possible = forced = False
    for team in old["team"]:
        if not team or not any(heroes[u]["ability"] == "shield" for u in team):
            continue
        options = {heroes[u]["trigger"] for u in team}
        possible |= "strike" in options
        forced |= options == {"strike"}
    if (new["pair9"] and not possible) or (not new["pair9"] and forced):
        raise ValueError("the ninth-floor pair disagrees with the visible formation")
    if new["pair_active"] and old["floors"] < 8:
        raise ValueError("early exit credited with a late activation")


def unchanged_tables(old, new):
    for name, keys in [
        ("fields.csv", ("case", "block", "arm")),
        ("effects.csv", ("case", "arm", "metric", "against")),
    ]:

        def index(root, name=name, keys=keys):
            with (root / name).open() as f:
                rows = list(csv.DictReader(f))
            by = {tuple(t[k] for k in keys): t for t in rows}
            if not rows or len(by) != len(rows):
                raise ValueError(f"{name} missing or duplicate rows")
            return by

        before, after = index(old), index(new)
        if name == "fields.csv" and before.keys() != after.keys():
            raise ValueError("changed field list")
        for key, row in before.items():
            if key not in after or not row.items() <= after[key].items():
                raise ValueError(f"{name} changed at {key}")


def verify(old, new):
    if old.resolve() == new.resolve():
        raise ValueError("provide the old and new study separately")
    total = 0
    for case, block in product(["current", "expanded", *COPIES], range(4, 10)):
        rel = Path("raw") / case / f"{block}.jsonl"
        metas = [read((base / rel).with_suffix(".settings")) for base in (old, new)]
        for base, meta in zip((old, new), metas, strict=True):
            meta.pop("kernel")
            source = base / "inputs" / (case + ".json")
            if meta["content"] != hashfile(source):
                raise ValueError(f"wrong roster for {case}")
        content = read(new / "inputs" / (case + ".json"))
        if metas[0] != metas[1] or metas[1]["arms"] != arms(content) or metas[1]["n"] != 192:
            raise ValueError(f"the policies or panels changed at {rel}")
        heroes = {h["name"]: h for h in content["heroes"]}
        seeds = range(metas[1]["seed"], metas[1]["seed"] + 192)
        jobs = product(seeds, [q[0] for q in metas[1]["arms"]])
        for (seed, arm), (prev, x), (now, y) in zip(
            jobs, stream(old / rel), stream(new / rel), strict=True
        ):
            if prev != arm or now != arm or x["seed"] != seed:
                raise ValueError(f"incorrect run at {rel}")
            same_run(x, y, heroes)
            total += 1
    unchanged_tables(old, new)
    return total


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("old", type=Path)
    cli.add_argument("new", type=Path)
    args = cli.parse_args()
    print(
        verify(args.old, args.new), "identical original climbs, all original comparisons unchanged"
    )
