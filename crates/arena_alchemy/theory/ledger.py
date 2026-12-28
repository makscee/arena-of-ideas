"""Reproduce the tower experiments, verify their inputs and count each climb once.

Run this after building all of the Rust examples and the balance binary. It
also verifies existing output without calling any binaries. Paired shops,
holdout rosters and rematches are separate experiments, never added here.
"""

import argparse
import hashlib
import json
from dataclasses import dataclass
from pathlib import Path
from types import SimpleNamespace

import candidates
import field
import observations


@dataclass(frozen=True)
class Trial:
    suite: str
    runs: int
    blocks: int
    seed: int
    tower: int
    grow: float = 0.25
    full: bool = False
    only: str = ""

    def cases(self):
        v = field.first_pass() if self.suite == "first" else candidates.suite(self.suite)
        if self.only:
            return {k: v[k] for k in self.only.split()}
        return v

    def params(self, j):
        return {
            "seed": self.seed + j * 10000,
            "tower_seed": self.tower + j * 7919,
            "runs": self.runs,
            "grow": self.grow,
            "quick": not self.full,
            "skill": "skilled",
        }


TRIALS = {
    "first": Trial("first", 240, 2, 41000, 5201),
    "start": Trial("open", 240, 2, 71000, 19321),
    "deep1": Trial(
        "first",
        320,
        3,
        111000,
        58231,
        0.35,
        True,
        "numbers frequency four self all-hear copy second",
    ),
    "levers": Trial("levers", 260, 2, 161000, 31211),
    "visits": Trial("visits", 200, 2, 191000, 39103, 0.18),
    "balanced": Trial("balanced", 240, 2, 221000, 41900),
    "pipes": Trial("pipes", 280, 2, 261000, 11673),
    "confirm": Trial("confirm", 200, 2, 371000, 95237, full=True),
    "dials": Trial("dials", 240, 2, 421000, 127013),
    "fronts": Trial("front", 240, 2, 421000, 127013),
    "verify": Trial("verify", 240, 3, 511000, 206741, 0.35, True),
    "mix": Trial("mix", 240, 2, 571000, 241003),
    "targeting": Trial("aiming", 200, 3, 621000, 304467, full=True),
    "finalists": Trial("shortlist", 200, 3, 681000, 329641, full=True),
    "shelf": Trial("shelf", 240, 2, 731000, 351687),
    "gain": Trial("gain", 240, 2, 771000, 380677),
    "authors": Trial("authors", 180, 1, 821000, 402391, 0.18),
    "reference": Trial("reference", 240, 3, 871000, 426281, 0.35, True),
    "gfull": Trial(
        "gain",
        220,
        3,
        921000,
        449331,
        0.35,
        True,
        "plain-stock pool-stock pool-cycle both-stock both-cycle both-flat outside-stock outside-cycle outside-safe outside-flat random-cycle narrow-cycle",
    ),
    "further": Trial("further", 180, 1, 971000, 471703, 0.22, True),
    "sfull": Trial(
        "shelf",
        200,
        2,
        1021000,
        492463,
        0.25,
        True,
        "take observe wait clean push-pass shift blocked thorn share two-routes two-a two-b two-any two-step",
    ),
    "market": Trial("market", 180, 2, 1101000, 529319, 0.21),
    "single": Trial("single", 160, 3, 1160000, 561481, 0.22),
    "orient": Trial("orient", 180, 1, 971000, 471703, 0.22, True),
    "distribution": Trial("distribution", 192, 3, 1210000, 598391, 0.25, True),
    "native": Trial("native", 192, 2, 1310000, 651973, 0.20),
}


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def inspect(base, names):
    previous = {}
    totals = []
    summaries = []
    blocks = []
    for name in names:
        trial = TRIALS[name]
        examples = trial.cases()
        runs, fights, repeats = 0, 0, 0
        for key in sorted(examples):
            blob = (json.dumps(examples[key], sort_keys=True, indent=2) + "\n").encode()
            parts = []
            for j in range(trial.blocks):
                folder = base / name / key / str(j)
                meta = json.loads((folder / "settings.json").read_text())
                expected = dict(trial.params(j), sha=digest(blob))
                assert meta == expected, (folder, meta, expected)
                assert (folder / "library.json").read_bytes() == blob, folder
                parts.append(folder)
                row = observations.fold([folder])
                assert row["runs"] == trial.runs
                hashes = tuple(
                    digest((folder / f).read_bytes()) for f in ("tower.json", "sample.jsonl")
                )
                # Intentionally identical controls and null changes can have
                # different labels. Keep both rows, count their seeds once.
                ident = json.dumps(meta, sort_keys=True)
                first = previous.get(ident)
                if first:
                    assert hashes == first[1], (first[0], folder)
                    repeats += trial.runs
                else:
                    previous[ident] = (f"{name}/{key}/{j}", hashes)
                    runs += trial.runs
                    fights += row["fights"]
                blocks.append(
                    {
                        "experiment": name,
                        "case": key,
                        "block": j,
                        **meta,
                        "same": first[0] if first else "",
                        "towerHash": hashes[0],
                        "sampleHash": hashes[1],
                        **row,
                    }
                )
            stats = observations.fold(parts) if len(parts) > 1 else row
            summaries.append({"experiment": name, "case": key, **stats})
        totals.append(
            {
                "experiment": name,
                "suite": trial.suite,
                "search": "full" if trial.full else "quick",
                "cases": len(examples),
                "blocks": trial.blocks,
                "perBlock": trial.runs,
                "seed": trial.seed,
                "tower": trial.tower,
                "grow": trial.grow,
                "duplicates": repeats,
                "climbs": runs,
                "battles": fights,
            }
        )
        print(
            f"{name} • {runs:,} climbs, {fights:,} battles, {repeats:,} duplicate climbs left out",
            flush=True,
        )
    return {"studies": totals, "conditions": summaries, "blocks": blocks}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--only", nargs="+", choices=list(TRIALS))
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--redo", action="store_true")
    a = p.parse_args()
    names = a.only or list(TRIALS)
    if a.compute:
        for name in names:
            t = TRIALS[name]
            config = SimpleNamespace(
                **vars(t), jobs=a.jobs, threads=1, skill="skilled", redo=a.redo, tower_seed=t.tower
            )
            config.only = None
            field.batch(a.root / name, t.cases(), config)
    data = inspect(a.root, names)
    if a.out:
        a.out.mkdir(parents=True, exist_ok=True)
        for k, rows in data.items():
            with (a.out / f"{k}.csv").open("w") as f:
                observations.write(rows, f)
    for k in ("climbs", "battles", "duplicates"):
        print(k, sum(r[k] for r in data["studies"]))


if __name__ == "__main__":
    main()
