"""Repeat the counter test separately inside each independently grown tower.

The pooled comparison uses 160 boards. Here each cohort has 96 boards, 12
other practice opponents and 32 further strength-test opponents, all from
one block. No board crosses cohorts within one setting. Only compare at
the same cohort size. These are repeat analyses on the same climbs.
"""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

import answers
from field import ROOT
from observations import write
from panels import analyze


def execute(a, case, part):
    i = int(part.name)
    source = part / "sample.jsonl"
    lib = part / "library.json"
    seed = 11319871 + 5911 * i
    p = a.out / case.name / part.name
    p.mkdir(parents=True, exist_ok=True)
    metadata = p / "match.json"
    games = p / "duels.json"
    content = p / "0" / "library.json"
    args = [96, 12, 32, 1, seed]
    spec = {
        "args": args,
        "inputs": [hashlib.sha256(f.read_bytes()).hexdigest() for f in (lib, source)],
    }
    if a.compute and (
        not metadata.exists() or not games.exists() or json.loads(metadata.read_text()) != spec
    ):
        metadata.unlink(missing_ok=True)
        content.parent.mkdir(exist_ok=True)
        content.write_bytes(lib.read_bytes())
        subprocess.run(
            list(map(str, [ROOT / "examples/duels", lib, games, *args, source])), check=True
        )
        metadata.write_text(json.dumps(spec))
    assert json.loads(metadata.read_text()) == spec and content.read_bytes() == lib.read_bytes()
    doc = json.loads(games.read_text())
    assert len(doc["boards"]) == 96 and doc["train"] == 12 and doc["test"] == 32
    assert len({b["seed"] for b in doc["boards"]} | set(doc["test_foes"])) == 128
    rates, kinds, top, pairs = answers.planned(json.loads(lib.read_text()), doc)
    verified = answers.read_edges(lib, games, p, a, doc, pairs)
    base = analyze(games)
    for mode in ("both", "strict"):
        yield {
            "case": case.name,
            "block": i,
            **answers.summarize(doc["boards"], rates, kinds, top, verified, mode),
            "impact": base["impact"],
            "order": base["order"],
            "back": base["back"],
        }


def run(a):
    for case in sorted(a.src.iterdir()):
        if a.only and case.name not in a.only:
            continue
        parts = sorted(h.parent for h in case.glob("*/settings.json"))
        if not parts:
            continue
        seen = set()
        for p in parts:
            spec = json.loads((p / "settings.json").read_text())
            ids = set(range(spec["seed"], spec["seed"] + spec["runs"]))
            assert not seen.intersection(ids)
            seen.update(ids)
            yield from execute(a, case, p)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--rounds", type=int, default=12)
    p.add_argument("--only", nargs="+")
    p.add_argument("--compute", action="store_true")
    write(run(p.parse_args()))
