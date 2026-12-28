"""When does a front change create one useful opportunity, or an entire free sweep?"""

import argparse
import copy
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from candidates import probe
from cross import motors
from observations import write
from pressure import evaluate, prepare, tune
from visitors import cast


def leads():
    v = motors()
    cases = {}
    for mover in ("push", "still"):
        for on in ("lead", "shift", "hurt", "inherit"):
            cases[f"{mover}-{on}"] = v[f"{mover}-{on}"]
        original = v[f"{mover}-lead"]
        for n in (2, 3, 4, 5, 6):
            cases[f"{mover}-cost{n}"] = tune(original, worth=n)
            cases[f"{mover}-pass{n}"] = probe(tune(original, worth=n), **{"pass": True})
        for name, acts in [
            ("mark", ("give marks",)),
            ("hit", ("hit",)),
            ("poison", ("give plague",)),
            ("lift", ("hit", "!give hp")),
            ("shield", ("!give shield",)),
        ]:
            c = copy.deepcopy(original)
            _, a = cast("R" if name != "shield" else "U", 6, *acts)
            c["abilities"]["y21"] = a
            if name == "shield":
                for h in c["heroes"]:
                    if h["ability"] == "y21":
                        h["side"] = "U"
            cases[f"{mover}-{name}"] = c
        c = copy.deepcopy(original)
        c["triggers"]["x20"]["hear"]["who"] = "opposite"
        cases[f"{mover}-opposite"] = c
        cases[f"{mover}-low"] = tune(original, mult=2)
    return cases


def selected():
    v = leads()
    return {
        f"{m}-{k}": v[f"{m}-{k}"]
        for k in ("pass3", "cost2", "mark", "pass2", "pass6", "pass4", "cost3", "hit", "poison", "opposite")
        for m in ("push", "still")
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--n", type=int, default=224)
    p.add_argument("--seed", type=int, default=87_000_000)
    p.add_argument("--reverse", action="store_true")
    a = p.parse_args()
    prepare(a.out)
    v = leads()

    def one(name):
        return evaluate(a.out, "front-" + name, v[name], a.n, a.seed, a.reverse)

    with ThreadPoolExecutor(a.jobs) as ex:
        write(ex.map(one, v.keys()))
