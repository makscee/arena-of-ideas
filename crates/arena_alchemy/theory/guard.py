"""Neon proposed moving the hit to another recipient or to a later turn.

Hold the visible shop and the ordinary allies fixed, then train formation
separately for every optional effect. Grade on an unrelated tower. Remove
the effect on the very same board and order as a second check. Count the
actual redirected or delayed points, as well as HP and Shield grants.
"""

import argparse
import copy
import hashlib
import json
import subprocess
from pathlib import Path
from statistics import mean

from candidates import probe, profile, rights
from field import ROOT, control
from observations import write
from pieces import interval
from visitors import cast, invite, listen

PROTECT = {
    "plain": (),
    "guard": ("!cover",),
    "guard1": ("!cover",),
    "pass": ("cover",),
    "pass1": ("cover",),
    "delay": ("defer",),
    "whole": ("defer",),
    "own": ("!defer",),
    "own-all": ("!defer",),
    "shield": ("give shield",),
    "half": ("half shield",),
    "twice": ("give shield", "give shield"),
    "hp": ("give hp",),
    "self-shield": ("!give shield",),
    "self-hp": ("!give hp",),
}
CASES = (
    "start-power-front",
    "strike-power-front",
    "strike-power-near",
    "strike-power-back",
    "start-thorns-front",
    "strike-thorns-front",
    "start-hp-front",
    "strike-hp-front",
    "hurt-power-front",
    "body-power-front",
)


def designs(name, adjusted):
    how, what, where = name.split("-")
    v = profile("9-stats-2371-8") if adjusted else rights(control())
    c = probe(v, safe=True, ally=where)
    on = {"start": "strikes", "strike": "strikes", "hurt": "hurt", "body": "body"}[how]
    near = "any" if on == "body" else "near"
    c = invite(
        c,
        listen(on, near, num=5),
        listen("hurt"),
        cast("R", 8, "give marks"),
        cast("L", 8, "give " + what),
    )
    if how == "start":
        for h in c["heroes"][-4:]:
            if h["trigger"] == "x20":
                h["trigger"] = "start"
    out = {}
    for tag, extra in PROTECT.items():
        b = copy.deepcopy(c)
        b["abilities"]["y21"] = cast("L", 8, "give " + what, *extra)[1]
        probe(b, cover_once=tag in ("guard1", "pass1"), defer_all=tag in ("whole", "own-all"))
        out[tag] = b
    return out


def load(a, case, i):
    out = a.out / case
    config = out / "inputs.json"
    cfg = json.dumps(list(designs(case, a.adjusted).items()), sort_keys=True)
    seed = a.seed + i * 2_000_000
    towers = [a.src / str(n) / "tower.json" for n in (i ^ 1, i)]
    raw = out / f"{i}.jsonl"
    record = out / f"{i}.json"
    meta = {
        "seed": seed,
        "n": a.n,
        "full": a.full,
        "hashes": [hashlib.sha256(p.read_bytes()).hexdigest() for p in towers],
    }
    assert meta["hashes"][0] != meta["hashes"][1]
    if a.compute and not (
        config.exists()
        and config.read_text() == cfg
        and record.exists()
        and raw.exists()
        and json.loads(record.read_text()) == meta
    ):
        out.mkdir(exist_ok=True, parents=True)
        if config.exists():
            assert config.read_text() == cfg
        config.write_text(cfg)
        record.unlink(missing_ok=True)
        subprocess.run(
            [
                ROOT / "examples/pieces",
                config,
                *towers,
                raw,
                str(a.n),
                str(seed),
                "guard-full" if a.full else "guard",
            ],
            check=True,
        )
        record.write_text(json.dumps(meta))
    assert json.loads(record.read_text()) == meta and config.read_text() == cfg
    records = [json.loads(line) for line in raw.read_text().splitlines()]
    assert len(records) == len({r["seed"] for r in records}) == a.n
    for r in records:
        assert r["fights"] == 32
        assert seed <= r["seed"] < seed + 2_000_000
        r["arms"] = {v["name"]: v for v in r["arms"]}
        assert list(r["arms"]) == ["ordinary", *PROTECT]
    return records


def tags(r):
    names = set(r["allies"])
    f = {"all"}
    if "Ritualist" in names:
        f.add("sacrifice")
    if "Planter" in names:
        f.add("bodies")
    if names & {"Physician", "Bat"}:
        f.add("healing")
    if names & {"Passer", "Sensor", "Injector"}:
        f.add("ranged")
    if not names & {"Ritualist", "Physician", "Bat", "Planter"}:
        f.add("other")
    return f


def measure(sample):
    for name in sample[0]["arms"]:

        def collect(metric, k=name, side="own", data=sample):
            return [r["arms"][k][side][metric] / r["fights"] for r in data]

        def gain(k, side="own", metric="won", fun=collect):
            return interval([x - y for x, y in zip(fun(metric), fun(metric, k, side), strict=True)])

        values = {"action": name, "shops": len(sample)}
        for k in ("won", "fired", "first", "work"):
            values[k] = round(mean(collect(k)) * 100, 2)
        for k in ("front", "live", "others", "redirects", "delay", "paid", "gift", "count"):
            values[k] = round(mean(collect(k)), 3)
        for k, title in (
            ("ordinary", "standard"),
            ("plain", "none"),
            ("shield", "shield"),
            ("hp", "hp"),
            ("half", "half"),
            ("self-shield", "own"),
            ("twice", "twice"),
        ):
            values[title], values[title + "Lo"], values[title + "Hi"] = gain(k)
        active = name not in ("plain", "ordinary")
        for k, title in (
            ("won", "direct"),
            ("first", "firstDelta"),
            ("front", "turnDelta"),
            ("live", "othersDelta"),
        ):
            result = gain(name, "stripped", k) if active else (0, 0, 0)
            if k in ("front", "live"):
                result = [round(v / 100, 4) for v in result]
            values[title], values[title + "Lo"], values[title + "Hi"] = result
        yield values


def run(a):
    anchor = {}
    for case in a.only:
        data = []
        for i in range(a.count):
            part = load(a, case, i)
            ids = [(v["seed"], v["allies"]) for v in part]
            # Target selection also affects the practice fights which rank
            # earlier teammates. The offer seeds, not the chosen allies, match.
            initial = [s for s, _ in ids]
            assert anchor.setdefault(i, initial) == initial
            data.append(part)
        for i, rs in enumerate(data if a.each else [[v for batch in data for v in batch]]):
            for tag in ("all", "ranged", "sacrifice", "bodies", "healing", "other"):
                subset = [r for r in rs if tag in tags(r)]
                if not subset:
                    continue
                for m in measure(subset):
                    yield {"case": case, "block": i if a.each else "all", "group": tag, **m}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--full", action="store_true")
    p.add_argument("--adjusted", action="store_true")
    p.add_argument("--compute", action="store_true")
    p.add_argument("--each", action="store_true")
    p.add_argument("--count", type=int, default=2)
    p.add_argument("--n", type=int, default=56)
    p.add_argument("--seed", type=int, default=718000000)
    p.add_argument("--only", nargs="+", default=CASES)
    write(run(p.parse_args()))
