"""Refight the same ninth-floor teams under different fallback targets.

This is a fixed-board diagnostic. No retraining, purchasing, or changing tower
composition between target rules. For complete climbs see validation.targeting.
"""

import argparse
import copy
import json
import subprocess
from pathlib import Path

from field import ROOT
from observations import write
from options import summarize

ROUTES = {
    "random": ("random", "random"),
    "near": ("near", "random"),
    "opposite": ("random", "opposite"),
    "aim": ("near", "opposite"),
    "front": ("near", "front"),
    "back": ("near", "back"),
    "low": ("near", "weak"),
    "behind": ("behind", "opposite"),
    "nearest": ("front", "opposite"),
}
CHILDREN = {
    "step": ("near", "opposite", {"step": True}),
    "across": ("near", "opposite", {"across": True}),
    "both": ("near", "opposite", {"step": True, "across": True}),
    "behind-step": ("behind", "opposite", {"step": True}),
    "behind-both": ("behind", "opposite", {"step": True, "across": True}),
    "step-output": ("near", "opposite", {"step": True, "output": True}),
    "both-output": ("near", "opposite", {"across": True, "step": True, "output": True}),
    "converted": ("near", "opposite", {"output": True}),
    "strict": ("near", "opposite", {"require": True}),
}


def refight(root, out, roster, mode, a):
    source = root / roster
    target = out / (roster + "_" + mode)
    parts = sorted(p.parent for p in source.glob("*/settings.json"))
    assert parts and len({json.loads((p / "settings.json").read_text())["sha"] for p in parts}) == 1
    baseline = json.loads((parts[0] / "library.json").read_text())
    c = copy.deepcopy(baseline)
    if mode in CHILDREN:
        ally, foe, extra = CHILDREN[mode]
    else:
        ally, foe = ROUTES[mode]
        extra = {}
    c["law"].setdefault("probe", {}).update(ally=ally, foe=foe, **extra)
    lib = target / "library.json"
    if a.compute:
        target.mkdir(exist_ok=True, parents=True)
        lib.write_text(json.dumps(c, sort_keys=True, indent=2))
        subprocess.run(
            list(
                map(
                    str,
                    [
                        ROOT / "examples/options",
                        lib,
                        target / "options.json",
                        a.boards,
                        a.train,
                        a.test,
                        a.threads,
                        a.seed,
                        *[p / "sample.jsonl" for p in parts],
                    ],
                )
            ),
            check=True,
        )
    assert c == json.loads(lib.read_text())
    data = json.loads((target / "options.json").read_text())
    assert len(data["checks"]) == a.boards and data["train"] == a.train and data["test"] == a.test
    ids = ([b["seed"] for b in data["checks"]], data["foes"], data["test_seed"])
    return summarize(target), ids


def trials(a):
    for roster in a.cases:
        match = None
        for mode in a.modes:
            row, ids = refight(a.root, a.out, roster, mode, a)
            if match is None:
                match = ids
            assert ids == match
            yield row


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--cases", nargs="+", default=["usual", "aim", "usual-choice", "aim-choice"])
    p.add_argument("--modes", nargs="+", default=list(ROUTES))
    p.add_argument("--boards", type=int, default=160)
    p.add_argument("--train", type=int, default=24)
    p.add_argument("--test", type=int, default=72)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--seed", type=int, default=81247)
    write(trials(p.parse_args()))
