"""Which part of an offer lets a drafted team answer a top board?

Freeze both nominations and top teams. Alter only the responding formation.
A group is defined by the trigger given on purchase. See REPLIES.md.
"""

import argparse
import json
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import fmean

import answers
from field import ROOT
from proposals import keep, read
from shop_pairs import save
from shop_stats import stats
from shop_test import hashfile, stream

EXE = ROOT / "examples/reply_parts"
ARMS = ("live", "off", "nodes", "both", "noPivot")


def confirmed(score):
    live, quiet = score
    if not all(len(arm) == 2 and all(0 <= n <= 24 for n in arm) for arm in score):
        raise ValueError("two orientations of 24 fights required")
    return min(live) >= 18 and max(quiet) <= 12


def score(pairs, top, kinds, records, panel, group):
    candidates = {arm: set() for arm in ARMS}
    used = moved = kept = 0
    for (i, j), r in zip(pairs, records, strict=True):
        if j not in top or i == j or not kinds[i]:
            raise ValueError("invalid nomination")
        item = r[panel]
        [v] = [row for row in item["groups"] if row["trigger"] == group]
        if confirmed(item["live"]):
            candidates["live"].add((i, j))
            if not v["pivot"]:
                candidates["noPivot"].add((i, j))
            else:
                used += 1
                moved += int(v["sources"] > v["retained"])
                kept += int(v["originOnPivot"] > 0)
        for k in ("off", "nodes", "both"):
            if confirmed(v[k]):
                candidates[k].add((i, j))
        if v["pivot"] and any((i, j) in candidates[k] for k in ("off", "both")):
            raise ValueError("a silent listener could still satisfy the contrast")

    def covered(edges):
        out = defaultdict(set)
        for i, j in edges:
            out[j].add(kinds[i])
        return {j for j, letters in out.items() if len(letters) >= 2}

    base = covered(candidates["live"])

    def pct(s):
        return 100 * len(s) / len(top)

    out = {
        "nominated": len(pairs),
        "confirmed": len(candidates["live"]),
        "top": len(top),
        "pivots": used,
        "originOnPivot": kept,
        "alsoMoved": moved,
        "live": pct(base),
    }
    for arm in ARMS[1:]:
        these = covered(candidates[arm])
        out.update(
            {
                arm: pct(these),
                arm + "Loss": pct(base - these),
                arm + "Gain": pct(these - base),
                arm + "Effect": pct(base) - pct(these),
                arm + "Replies": len(candidates[arm]),
            }
        )
    return out, candidates


def field(root, target, out, case, block, groups):
    lib = root / case / str(block) / "library.json"
    folder = target / case / str(block)
    data = folder / "duels.json"
    doc = read(data)
    rates, kinds, top, pairs = answers.planned(read(lib), doc)
    old = answers.read_edges(
        lib, data, folder, argparse.Namespace(rounds=12, compute=False), doc, pairs
    )
    pairs = [p for p in pairs if p[1] in top and rates[p[0]] <= rates[p[1]]]
    if len(top) != 24 or not pairs:
        raise ValueError("incomplete comparison cohort")
    raw = out / "raw" / case / str(block)
    specs = raw / "requests.json"
    keep(specs, [list(p) for p in pairs])
    cfg = raw / "inputs.json"
    keep(cfg, {"checksums": [hashfile(f) for f in (lib, data, specs, EXE)], "groups": groups})
    path = raw / "results.jsonl"
    if not path.is_file():
        temp = path.with_suffix(".part")
        subprocess.run([EXE, lib, data, specs, temp, "12", json.dumps(groups)], check=True)
        temp.replace(path)
    records = list(stream(path))
    for p, r in zip(pairs, records, strict=True):
        ref = old[p]
        if any(ref[k] != r[k] for k in ("source", "target", "per_side")) or r["old"]["live"] != [
            ref["live"],
            ref["quiet"],
        ]:
            raise ValueError("failed to reproduce the answer on both sides")
        for panel in ("old", "fresh"):
            if [x["trigger"] for x in r[panel]["groups"]] != groups:
                raise ValueError("wrong trigger cohort")
    rows = []
    for group in groups:
        for panel in ("old", "fresh"):
            measure, _ = score(pairs, top, kinds, records, panel, group)
            rows.append({"case": case, "block": block, "group": group, "panel": panel, **measure})
    print(case, block, len(pairs), "nominations matched", flush=True)
    return rows


def summary(rows, combined):
    keys = list(rows[0])[4:]
    groups = defaultdict(lambda: defaultdict(list))
    for r in rows:
        k = (r["case"] if not combined else "combined", r["group"], r["panel"])
        groups[k][r["block"]].append(r)
    for (case, group, panel), fields in sorted(groups.items()):
        for metric in keys:
            # The different offer permutations in a field are dependent.
            s = stats(fmean(row[metric] for row in reps) for reps in fields.values())
            yield {"case": case, "group": group, "panel": panel, "metric": metric, **s}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for k in ("pool", "duels", "out"):
        parser.add_argument(k, type=Path)
    parser.add_argument("--cases", nargs="+", default=["current"])
    parser.add_argument("--blocks", nargs="+", type=int, default=list(range(10)))
    parser.add_argument("--groups", nargs="+", default=["start", "asummon", "esummon", "eshield"])
    parser.add_argument(
        "--combine", action="store_true", help="average permutations of the same pool"
    )
    a = parser.parse_args()
    for seq in (a.cases, a.blocks, a.groups):
        if len(set(seq)) != len(seq):
            parser.error("use distinct comparisons")
    rows = []
    for b in a.blocks:
        if a.combine:
            decks = []
            for name in a.cases:
                c = read(a.pool / name / str(b) / "library.json")
                c["heroes"].sort(key=lambda h: h["name"])
                decks.append(c)
            if any(c != decks[0] for c in decks):
                raise ValueError("can combine only shop order permutations")
        for case in a.cases:
            rows.extend(field(a.pool, a.duels, a.out, case, b, a.groups))
    save(a.out / "fields.csv", rows)
    save(a.out / "effects.csv", list(summary(rows, a.combine)))


if __name__ == "__main__":
    main()
