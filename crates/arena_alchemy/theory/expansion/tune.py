"""An isolated seat comparison to pick numbers before regrowing actual pools.

No shop, no rerolling and no fusions here. All designs, targets and names
remain fixed. The order of the stored results never breaks a tie at random.
"""

import argparse
import csv
import json
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from field import ROOT
from proposals import expand, keep, read

BASE = read(HERE.parents[1] / "content.json")
DRAFT = read(HERE / "screen.json")

BODIES = {
    1: [(1, 3), (1, 4), (1, 5), (2, 3), (2, 5), (2, 7)],
    2: [(1, 3), (2, 4), (2, 6), (2, 8), (3, 6), (3, 8), (4, 9)],
    3: [(2, 5), (2, 7), (3, 6), (3, 8), (4, 8), (4, 10), (5, 11)],
    4: [(2, 7), (3, 8), (4, 8), (4, 10), (5, 10), (5, 12)],
}
LEVELS = {1: [1, 2, 3], 2: [1, 2, 4, 6], 3: [1, 3, 6, 9], 4: [2, 5, 8, 10]}


def variants():
    result = [{"hero": h, "den": 1} for h in BASE["heroes"]]
    for h in DRAFT["heroes"]:
        tiers = {
            "strike": [1, 2, 3],
            "adeath": [2, 3, 4],
            "asummon": [2, 3, 4],
            "arob": [3, 4],
            "anydeath": [2, 3, 4],
            "start": [1, 2, 3],
        }[h["trigger"]]
        dens = [1, 2, 3, 4] if h["ability"] in ("grow", "blessing") else [1]
        for t in tiers:
            levels = [1, 2, 3] if h["ability"] == "expose" else LEVELS[t]
            for p, hp in BODIES[t]:
                for level in levels:
                    for den in dens:
                        hero = dict(h, tier=t, p=p, hp=hp, level=level)
                        result.append({"hero": hero, "den": den})
    return result


def run(root, fields, blocks, boards):
    full, labels = expand(BASE, DRAFT)
    keep(root / "screen.json", full)
    requests = variants()
    keep(root / "variants.json", requests)
    print(len(labels), "candidates,", len(requests) - len(BASE["heroes"]), "variants", flush=True)
    for i in blocks:
        out = root / f"block{i}.csv"
        tmp = out.with_suffix(".tmp")
        cmd = [
            ROOT / "examples/calibrate",
            root / "screen.json",
            root / "variants.json",
            fields / str(i),
            str(3019726 + 1000003 * i),
            str(boards),
        ]
        with tmp.open("w") as f:
            subprocess.run(cmd, stdout=f, check=True)
        if sum(1 for _ in tmp.open()) != 3 * len(requests) + 1:
            raise ValueError(f"not all trials returned in {tmp}")
        tmp.replace(out)
        print(out, flush=True)


def summarize(root, blocks):
    requests = read(root / "variants.json")
    values = defaultdict(list)
    for i in blocks:
        with (root / f"block{i}.csv").open() as f:
            for r in csv.DictReader(f):
                n = int(r["fights"])
                v = {
                    k: float(r[k]) / n * 100
                    for k in (
                        "wins",
                        "draws",
                        "front",
                        "worked",
                        "fired",
                        "massive",
                        "blank",
                        "changes",
                        "spent",
                    )
                }
                v.update(turns=float(r["turns"]) / n, n=n, lift=v["wins"] - v["blank"])
                values[int(r["variant"]), int(r["floor"])].append(v)
    means = {
        k: {m: statistics.mean(row[m] for row in rows) for m in rows[0]}
        for k, rows in values.items()
    }
    center = defaultdict(list)
    for (i, f), v in means.items():
        if i < len(BASE["heroes"]):
            center[requests[i]["hero"]["tier"], f].append(v["wins"])
    # The median original in this tier is the target at entry and
    # at F9. Stay near it, prefer positive action and modest stats.
    ranked = []
    for i, item in enumerate(requests):
        h = item["hero"]
        t = h["tier"]
        entry = BASE["tiers"][t - 1]
        a, b, c = [means[i, f] for f in (entry, entry + 1, 9)]
        wa, wb, wc = (
            v["wins"] - statistics.median(center[t, f])
            for f, v in zip((entry, entry + 1, 9), (a, b, c))
        )
        lift = (a["lift"] + b["lift"] + c["lift"]) / 3
        activity = (a["worked"] + b["worked"] + c["worked"]) / 3
        cost = (
            0.38 * abs(wa)
            + 0.32 * abs(wb)
            + 0.30 * abs(wc)
            + max(0, 5 - lift) * 0.70
            + max(0, 25 - activity) * 0.12
            + max(0, (a["draws"] + b["draws"] + c["draws"]) / 3 - 3) * 0.10
        )
        ranked.append(
            {
                "hero": h["name"],
                "tier": t,
                "p": h["p"],
                "hp": h["hp"],
                "level": h["level"],
                "den": item["den"],
                "cost": cost,
                "start": wa,
                "second": wb,
                "late": wc,
                "lift": lift,
                "worked": activity,
                "earlyWork": a["worked"],
                "lateWork": c["worked"],
                "firstWin": a["wins"],
                "lateWin": c["wins"],
                "firstLift": a["lift"],
                "lateLift": c["lift"],
                "lateDraw": c["draws"],
                "lateSpent": c["spent"],
                "lateFront": c["front"],
                "lateTurns": c["turns"],
                "lateHuge": c["massive"],
                "variant": i,
            }
        )
    ranked.sort(key=lambda r: (r["hero"], r["tier"], r["den"], r["cost"], r["variant"]))
    with (root / "ranks.csv").open("w") as f:
        writer = csv.DictWriter(f, fieldnames=ranked[0].keys())
        writer.writeheader()
        seen = set()
        for row in ranked:
            rounded = {k: round(v, 3) if isinstance(v, float) else v for k, v in row.items()}
            writer.writerow(rounded)
            k = row["hero"], row["tier"], row["den"]
            if k not in seen and row["variant"] >= len(BASE["heroes"]):
                print(
                    *(
                        rounded[col]
                        for col in (
                            "hero",
                            "tier",
                            "p",
                            "hp",
                            "level",
                            "den",
                            "cost",
                            "start",
                            "second",
                            "late",
                            "lift",
                            "worked",
                        )
                    )
                )
                seen.add(k)
    if len(ranked) != len(requests):
        raise ValueError("incomplete table")


def assemble(root, ids):
    requests = read(root / "variants.json")
    chosen = [requests[i] for i in ids]
    abilities = {}
    triggers = {}
    heroes = []
    for item in chosen:
        h = item["hero"]
        heroes.append(h)
        a = h["ability"]
        if a in DRAFT["abilities"]:
            spec = dict(DRAFT["abilities"][a])
            if item["den"] != 1:
                spec["worth"] = [1, item["den"]]
            if a in abilities and abilities[a] != spec:
                raise ValueError("inconsistent conversion")
            abilities[a] = spec
        t = h["trigger"]
        if t in DRAFT["triggers"]:
            triggers[t] = DRAFT["triggers"][t]
    overlay = {"heroes": heroes, "abilities": abilities, "triggers": triggers}
    expand(BASE, overlay)
    return overlay


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("action", choices=["run", "summarize", "assemble"])
    p.add_argument("root", type=Path)
    p.add_argument("--fields", type=Path)
    p.add_argument("--blocks", nargs="+", type=int, default=[0, 1, 2, 3])
    p.add_argument("--boards", type=int, default=24)
    p.add_argument("--variants", nargs="+", type=int)
    args = p.parse_args()
    if args.action == "run":
        run(args.root, args.fields, args.blocks, args.boards)
    if args.action == "summarize":
        summarize(args.root, args.blocks)
    if args.action == "assemble":
        print(json.dumps(assemble(args.root, args.variants), indent=2))
