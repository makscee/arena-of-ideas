"""How much did each half of a combo contribute to actual ninth-floor boards?"""

import argparse
import json
import subprocess
from pathlib import Path

from field import ROOT
from observations import pct, write
from pieces import interval


def tests(c):
    for k in (18, 20, 22):
        t = c["triggers"].get(f"x{k}")
        a = c["abilities"].get(f"y{k}")
        if not t or not a:
            continue
        op = "none"
        for act in a["acts"]:
            if act["verb"] == "retreat" and not act.get("me"):
                op = "push"
            if act["verb"] == "givehalf":
                op = {"shield": "offer", "plague": "debt"}.get(act.get("thing"), op)
        yield k, op, t["hear"]["on"]


def groups(rows):
    for name, category in (
        ("all", lambda r: True),
        ("trigger", lambda r: r["buyers"]),
        ("one-half", lambda r: r["buyers"] and not r["sources"]),
        ("source-only", lambda r: not r["buyers"] and r["sources"]),
        ("separate", lambda r: r["separate"]),
        ("hit", lambda r: r["armed"]),
        ("no-hit", lambda r: r["buyers"] and not r["armed"]),
    ):
        subset = [r for r in rows if category(r)]
        if subset:
            yield name, subset


def summarize(rows, n):
    # This is conditional on the actual build. Report the paired effects
    # inside each group. Different builds can have different underlying strengths.
    d = len(rows) * 2 * n
    cut = sum(r["no_ward"] for r in rows)
    out = {
        "teams": len(rows),
        "pairs": d,
        "repeat": pct(sum(r["repeated"] for r in rows), d),
        "sweep": pct(sum(r["sweep"] for r in rows), d),
    }
    for j in (1, 3):
        out[f"fire{j}"] = pct(sum(r["fires"][j] for r in rows), d)
        out[f"noWardFire{j}"] = pct(sum(r["no_ward_fires"][j] for r in rows), cut)
    out["noWard"] = cut
    for j in range(4):
        out[f"win{j}"] = pct(sum(r["wins"][j] for r in rows), d)
        out[f"noWardWin{j}"] = pct(sum(r["no_ward_wins"][j] for r in rows), cut)
    for k, contrast in [
        ("trigger", (0, 0, -1, 1)),
        ("source", (0, -1, 0, 1)),
        ("alone", (-1, 1, 0, 0)),
        ("combo", (1, -1, -1, 1)),
    ]:
        ds = [sum(w * a for w, a in zip(r["wins"], contrast, strict=True)) / (2 * n) for r in rows]
        out[k], out[k + "Lo"], out[k + "Hi"] = interval(ds)
        if len(ds) < 2:
            out[k + "Lo"] = out[k + "Hi"] = None
    out["unshared"] = sum(r["alone"] for r in rows)
    for k in ("ordinary", "pass"):
        for metric in ("wins", "rearmed", "repeated", "sweep"):
            out[k + "_" + metric] = pct(sum(r[k][metric] for r in rows), out["unshared"])
    return out


def evaluate(case, a):
    parts = sorted(p.parent for p in case.glob("*/settings.json"))
    assert len({json.loads((p / "settings.json").read_text())["sha"] for p in parts}) == 1
    lib = parts[0] / "library.json"
    c = json.loads(lib.read_text())
    for k, op, on in tests(c):
        out = case / f"edge-{k}.jsonl"
        if a.compute:
            subprocess.run(
                list(
                    map(
                        str,
                        [
                            ROOT / "examples/edges",
                            lib,
                            out,
                            k,
                            op,
                            a.foes,
                            a.seed,
                            a.threads,
                            *[p / "sample.jsonl" for p in parts],
                        ],
                    )
                ),
                check=True,
            )
        rows = [json.loads(l) for l in out.read_text().splitlines()]
        assert all(r["fights"] in (0, 2 * a.foes) and not any(r["fires"][::2]) for r in rows)
        assert len(rows) == len({r["seed"] for r in rows})
        assert all(
            (r["buyers"] or (r["wins"][0] == r["wins"][1] and r["wins"][2] == r["wins"][3]))
            for r in rows
        )
        assert all((r["sources"] and op != "none") or r["wins"][:2] == r["wins"][2:] for r in rows)
        if op == "offer":
            assert not any(r["no_ward_fires"][1] for r in rows)
        rows = [r for r in rows if r["fights"]]
        for tag, g in groups(rows):
            yield dict(case=case.name, slot=k, on=on, remove=op, group=tag, **summarize(g, a.foes))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--foes", type=int, default=64)
    p.add_argument("--seed", type=int, default=927164)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--only", nargs="+")
    a = p.parse_args()
    cases = [
        d
        for d in sorted(a.out.iterdir())
        if (d / "0/settings.json").exists() and (not a.only or d.name in a.only)
    ]
    write(row for case in cases for row in evaluate(case, a))
