"""Re-fight unseen ninth-floor opponents and distinguish proven returns from rapid fire."""

import argparse
import json
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from field import ROOT
from observations import rate, write


def summarize(case):
    rows = [json.loads(l) for l in (case / "rallies.jsonl").read_text().splitlines()]
    chain = [r for r in rows if r["e"]["direct"] or r["e"]["via_hit"]]
    return {
        "case": case.name,
        "fights": len(rows),
        "chains": len(chain),
        "return": rate(r["e"]["direct"] or r["e"]["via_hit"] for r in rows),
        "gift": rate(r["e"]["direct"] for r in rows),
        "throughHit": rate(r["e"]["via_hit"] for r in rows),
        "solo": rate(r["e"]["solo"] or r["e"]["solo_hit"] for r in rows),
        "directSolo": rate(r["e"]["solo"] for r in rows),
        "mixed": rate(r["e"]["mixed"] for r in rows),
        "long": rate(len(r["e"]["chain"]) > 3 for r in rows),
        "won": rate(r["win"] == "A" for r in chain),
        "lost": rate(r["win"] == "B" for r in chain),
    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--boards", type=int, default=160)
    p.add_argument("--foes", type=int, default=24)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--seed", type=int, default=81247)
    p.add_argument("--only", nargs="+")
    a = p.parse_args()

    def one(case):
        samples = sorted(case.glob("*/sample.jsonl"))
        if a.compute:
            subprocess.run(
                [
                    ROOT / "examples/rallies",
                    case / "0/library.json",
                    case / "rallies.jsonl",
                    str(a.boards),
                    str(a.foes),
                    str(a.threads),
                    str(a.seed),
                    *samples,
                ],
                check=True,
            )
        return summarize(case)

    cases = [
        p
        for p in sorted(a.out.iterdir())
        if (p / "0/settings.json").exists() and (not a.only or p.name in a.only)
    ]
    with ThreadPoolExecutor(a.jobs) as ex:
        write(ex.map(one, cases))
