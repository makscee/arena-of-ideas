"""One free move after drafting, nominated on a field of separate opponents.

All boards reaching the floor enter the denominator even if they have no
legal change, or if practice recommended doing nothing. Compare one click
with one adjacent swap. Two disjoint tests score the *same* nomination.
"""

import argparse
import hashlib
import json
import subprocess
from collections import Counter
from pathlib import Path
from statistics import mean

from field import ROOT
from observations import rate, write
from pieces import interval

CASES = ["base", "relay", "share", "trio", "current"]


def load(a, case):
    dirs = [a.src / f"{case}-record" / str(i) for i in range(3)]
    inputs = [dirs[0] / "library.json"] + [d / "sample.jsonl" for d in dirs]
    assert len({(d / "library.json").read_bytes() for d in dirs}) == 1
    assert all((d / "settings.json").exists() for d in dirs)
    a.out.mkdir(exist_ok=True, parents=True)
    file = a.out / f"{case}.jsonl"
    meta = a.out / f"{case}.json"
    expected = {"n": a.n, "inputs": [hashlib.sha256(p.read_bytes()).hexdigest() for p in inputs]}
    if a.compute and (
        not file.exists() or not meta.exists() or json.loads(meta.read_text()) != expected
    ):
        meta.unlink(missing_ok=True)
        subprocess.run(
            list(map(str, [ROOT / "examples/rotate", inputs[0], file, a.n, *inputs[1:]])),
            check=True,
        )
        meta.write_text(json.dumps(expected))
    assert json.loads(meta.read_text()) == expected
    rows = list(map(json.loads, file.read_text().splitlines()))
    wanted = {
        (i, r["seed"], f)
        for i, p in enumerate(inputs[1:])
        for r in map(json.loads, p.read_text().splitlines())
        for f in (2, 3, 4, 6, 9)
        if f <= len(r["battles"])
    }
    assert {(r["block"], r["seed"], r["floor"]) for r in rows} == wanted
    assert len(wanted) == len(rows)
    for r in rows:
        opts = r["choices"]
        assert opts["free"]["train"] >= opts["aligned"]["train"] >= r["original_train"]
        assert opts["either"]["train"] == max(opts["free"]["train"], opts["rank"]["train"])
        assert r["practice_fights"] == r["tests_per_panel"] == a.n * 2
        for o in opts.values():
            if o["action"] is None:
                assert o["wins"] == r["original"] and o["woke"] == o["new_link"] == 0
            else:
                assert o["train"] > r["original_train"]
    return rows


def summary(rows, mode):
    d = [r["choices"][mode] for r in rows]
    n = rows[0]["tests_per_panel"]
    t = rows[0]["practice_fights"]
    delta = [
        [a - b for a, b in zip(o["wins"], r["original"], strict=True)]
        for r, o in zip(rows, d, strict=True)
    ]
    diff, lo, hi = interval([sum(ds) / (n * 2) for ds in delta])
    moves = Counter((o["card"], o["from"], o["to"]) for o in d if o["card"])
    top, many = moves.most_common(1)[0] if moves else (("", "", ""), 0)
    ans = {
        "n": len(rows),
        "eligible": rate(o["options"] > 0 for o in d),
        "changed": rate(o["action"] is not None for o in d),
        "arrow": rate(o["card"] is not None for o in d),
        "reversed": rate(o["reversed"] for o in d),
        "train": round(
            100
            * mean((o["train"] - r["original_train"]) / t for r, o in zip(rows, d, strict=True)),
            2,
        ),
        "base": round(100 * mean(sum(r["original"]) / (2 * n) for r in rows), 2),
        "won": round(100 * mean(sum(o["wins"]) / (2 * n) for o in d), 2),
        "gain": diff,
        "lo": lo,
        "hi": hi,
        "helps": rate(min(ds) * 10 >= n for ds in delta),
        "hurts": rate(max(ds) * 10 <= -n for ds in delta),
        "newLink": rate(o["new_link"] / (2 * n) for o in d),
        "lostLink": rate(o["lost_link"] / (2 * n) for o in d),
        "woke": rate(o["woke"] / (2 * n) for o in d),
        "wokeAndWon": rate(
            o["woke"] * 2 >= n and min(ds) * 10 >= n for o, ds in zip(d, delta, strict=True)
        ),
        "most": " ".join(top).strip(),
        "times": many,
    }
    for k in ("rank", "aligned"):
        diffs = [
            (sum(o["wins"]) - sum(r["choices"][k]["wins"])) / (2 * n)
            for r, o in zip(rows, d, strict=True)
        ]
        ans["vs" + k], ans["vs" + k + "Lo"], ans["vs" + k + "Hi"] = interval(diffs)
    return ans


def main(a):
    for case in a.only:
        rows = load(a, case)
        for floor in (2, 3, 4, 6, 9):
            for block in range(3) if a.each else ["all"]:
                part = [r for r in rows if r["floor"] == floor and block in ("all", r["block"])]
                for mode in ("aligned", "free", "rank", "either"):
                    yield {
                        "case": case,
                        "floor": floor,
                        "block": block,
                        "mode": mode,
                        **summary(part, mode),
                    }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--n", type=int, default=24)
    p.add_argument("--only", nargs="+", default=CASES)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--each", action="store_true")
    write(main(p.parse_args()))
