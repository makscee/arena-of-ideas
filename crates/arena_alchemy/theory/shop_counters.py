"""Which actual teams could answer a top board, and what did its seal change?

Use only nominees made on the discovery matches. Both orientations have
fresh tests. The strength check and definition of a trigger family are the
same as in answers.py. Presence on the board never assigns causal credit.
"""

import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path
from statistics import fmean

import answers
from shop_pairs import save
from shop_stats import columns, stats
from shop_test import hashfile


def fmt(team):
    return [
        {
            "names": u["looks"],
            "trigger": u["trigger"],
            "hp": u["hp"],
            "power": u["p"],
            "nodes": [{k: n[k] for k in ("ability", "level", "parent", "dir")} for n in u["nodes"]],
        }
        for u in team
    ]


def cohort(pool, duels, name, block):
    part = pool / name / str(block)
    folder = duels / name / str(block)
    lib = part / "library.json"
    assert lib.read_bytes() == (folder / "0/library.json").read_bytes()
    record = json.loads((folder / "match.json").read_text())
    assert record["inputs"] == [hashfile(lib), hashfile(part / "sample.jsonl")]
    doc = json.loads((folder / "duels.json").read_text())
    c = json.loads(lib.read_text())
    rates, kinds, top, pairs = answers.planned(c, doc)
    options = argparse.Namespace(rounds=12, compute=False)
    edges = answers.read_edges(lib, folder / "duels.json", folder, options, doc, pairs)
    live = {p: r for p, r in edges.items() if answers.passed(r, "strict")}
    same = {p for p in live if abs(rates[p[0]] - rates[p[1]]) <= 0.100000001}
    boards = doc["boards"]
    linked = defaultdict(list)
    for i, j in live:
        if j in top and rates[i] <= rates[j]:
            linked[j].append(i)

    def brief(i):
        b = boards[i]
        return {
            "seed": b["seed"],
            "wins": b["base"]["wins"],
            "fights": b["base"]["fights"],
            "pivotal": b["pivotal"],
            "type": kinds[i],
            "team": fmt(b["board"]["team"]),
        }

    def duel(i, j):
        return {"from": i, "to": j, **live[i, j]}

    def quality(ring):
        gaps = [
            min(live[i, j]["live"]) - max(live[i, j]["quiet"])
            for i, j in zip(ring, ring[1:] + ring[:1], strict=True)
        ]
        return min(gaps), sum(gaps), min(rates[i] for i in ring), tuple(-i for i in ring)

    loop = max(answers.loops(same), key=quality, default=[])
    exhibit = {"block": block, "links": [], "teams": {}, "cycle": []}

    def add(i, j):
        exhibit["teams"][i] = brief(i)
        exhibit["teams"][j] = brief(j)
        return duel(i, j)

    if loop:
        for i, j in zip(loop, loop[1:] + loop[:1], strict=True):
            exhibit["cycle"].append(add(i, j))
    details = []
    for i, b in enumerate(boards):
        team = b["board"]["team"]
        answer = {kinds[j] for j in linked[i]}
        bodies = sorted({h for u in team for h in u["looks"]})
        pivotal = team[b["pivotal"]]
        for j in linked[i]:
            exhibit["links"].append(add(j, i))
        for hero in bodies:
            stats_row = Counter(
                boards=1,
                top=int(i in top),
                one=int(len(answer) > 0),
                two=int(len(answer) >= 2),
                pivot=int(i in top and bool(kinds[i]) and hero in pivotal["looks"]),
                answered=int(any(j == i and k in top and rates[j] <= rates[k] for j, k in live)),
            )
            details.append((hero, stats_row))
    changes = []
    for b in boards:
        for x in b["choices"]:
            if x["kind"] not in ("trigger", "wire"):
                continue
            idx = x["unit"]
            u = b["board"]["team"][idx]
            v = b["board"]["other"][idx]
            n = b["base"]["fights"]
            alt = (v or {}).get("trigger", "") if x["kind"] == "trigger" else ""
            changes.append(
                {
                    "block": block,
                    "seed": b["seed"],
                    "slot": idx,
                    "kind": x["kind"],
                    "carriers": "+".join(u["looks"]),
                    "names": u["looks"],
                    "trigger": u["trigger"],
                    "other": alt,
                    "options": x["count"],
                    "base": b["base"]["wins"],
                    "high": x["hi"],
                    "low": x["lo"],
                    "tests": n,
                    "trainingGap": x["train_high"] - x["train_low"],
                    "best": json.dumps(x["high"], separators=(",", ":")),
                    "worst": json.dumps(x["low"], separators=(",", ":")),
                    "gain": (x["hi"] - x["lo"]) / n,
                    "improve": (x["hi"] - b["base"]["wins"]) / n,
                }
            )
    return details, exhibit, changes


def summarize(offers, changes):
    for h in sorted(offers):
        totals = offers[h]
        result = {"hero": h, **totals}
        for kind in ("trigger", "wire"):
            subset = [r for r in changes if r["kind"] == kind and h in r["names"]]
            result[kind + "N"] = len(subset)
            for column in ("gain", "improve", "changed"):
                values = defaultdict(list)
                for r in subset:
                    values[r["block"]].append(
                        float(r["gain"] >= 0.1) if column == "changed" else r[column]
                    )
                columns(result, kind + column.title(), stats(fmean(row) for row in values.values()))
        yield result


def collect(pool, duels, out, name, blocks):
    totals = defaultdict(Counter)
    examples, changes = [], []
    for block in blocks:
        rows, exhibit, edits = cohort(pool, duels, name, block)
        for hero, m in rows:
            totals[hero].update(m)
        examples.append(exhibit)
        changes.extend(edits)
    out.mkdir(parents=True, exist_ok=True)
    save(out / (name + "-heroes.csv"), list(summarize(totals, changes)))
    save(
        out / (name + "-choices.csv"),
        [{k: v for k, v in x.items() if k != "names"} for x in changes],
    )
    (out / (name + "-examples.json")).write_text(json.dumps(examples, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("pool", type=Path)
    p.add_argument("duels", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--blocks", type=int, nargs="+")
    p.add_argument("--only", nargs="+", default=["current"])
    a = p.parse_args()
    blocks = a.blocks or range(json.loads((a.pool / "index.json").read_text())["blocks"])
    for case in a.only:
        collect(a.pool, a.duels, a.out, case, blocks)
