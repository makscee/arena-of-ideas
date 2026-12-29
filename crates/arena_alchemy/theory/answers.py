"""Look for counters among comparably strong, independently drafted teams.

Discovery uses the duel table only. Select the most important member on
practice opponents, then require a loss of 10 points on another panel if
it does not fire. Compare ordinary win rates against the latter panel.
Nominate a counter on the original twelve games, then play 24 fresh games
in BOTH orientations, including equal initiative. In the strict version
also require the nominated trigger to explain this particular victory.
"""

import argparse
import hashlib
import json
import subprocess
from collections import Counter, defaultdict
from pathlib import Path

from field import ROOT
from observations import diversity, pct, write
from panels import matrix
from paths import family


def planned(c, doc):
    teams = doc["boards"]
    rates = []
    kinds = []
    for r in teams:
        j = r["pivotal"]
        s = r["base"]
        gap = s["wins"] - r["blind"][j]
        flag = gap * 10 >= s["fights"]
        rates.append(s["wins"] / s["fights"])
        kinds.append(family(c, r["board"]["team"][j]["trigger"]) if flag else None)
    hero = sorted(range(len(rates)), key=lambda i: -rates[i])[: len(rates) // 4]
    candidates = []
    for i, row in enumerate(matrix(doc)):
        if kinds[i] is None:
            continue
        for j, score in enumerate(row):
            if score is None or score < 0.75 or not kinds[j] or kinds[i] == kinds[j]:
                continue
            if (j in hero and rates[i] <= rates[j]) or abs(rates[i] - rates[j]) <= 0.100000001:
                candidates.append((i, j))
    return rates, kinds, hero, candidates


def read_edges(lib, duels, p, a, docs, pairs):
    p.mkdir(exist_ok=True, parents=True)
    spec = p / "edges.json"
    data = p / "results.jsonl"
    record = p / "metadata.json"
    q = json.dumps(pairs)
    expected = {
        "n": a.rounds,
        "pairs": hashlib.sha256(q.encode()).hexdigest(),
        "inputs": [hashlib.sha256(f.read_bytes()).hexdigest() for f in (lib, duels)],
    }
    if a.compute and (
        not record.exists() or not data.exists() or json.loads(record.read_text()) != expected
    ):
        record.unlink(missing_ok=True)
        spec.write_text(q)
        subprocess.run(
            [ROOT / "examples/answers", lib, duels, spec, data, str(a.rounds)], check=True
        )
        record.write_text(json.dumps(expected))
    assert json.loads(record.read_text()) == expected and spec.read_text() == q
    edges = {}
    for pair, line in zip(pairs, data.read_text().splitlines(), strict=True):
        w = json.loads(line)
        assert [w["source"], w["target"]] == [docs["boards"][i]["seed"] for i in pair]
        assert w["per_side"] == 2 * a.rounds
        edges[pair] = w
    return edges


def passed(r, mode):
    if mode == "discovery":
        return True
    if 4 * min(r["live"]) < 3 * r["per_side"]:
        return False
    return mode == "both" or 2 * max(r["quiet"]) <= r["per_side"]


def loops(edges):
    out = defaultdict(set)
    for i, j in edges:
        out[i].add(j)
    return [
        (i, j, k)
        for i in sorted(out)
        for j in sorted(out[i])
        if j > i
        for k in sorted(out[j])
        if k > i and i in out[k]
    ]


def summarize(teams, rates, kinds, top, edges, mode):
    live = {pair: r for pair, r in edges.items() if passed(r, mode)}
    # A reply to a very strong team must not itself be stronger on the
    # shared test field. Keep the denominator, even for an unclassified team.
    replies = {j: {i for i, k in live if k == j and rates[i] <= rates[j]} for j in top}

    def cov(pred):
        return pct(sum(pred(j, choices) for j, choices in replies.items()), len(top))

    types = Counter()
    for eligible in replies.values():
        options = sorted({kinds[i] for i in eligible})
        types.update({k: 1 / len(options) for k in options})
    same = {p for p in live if abs(rates[p[0]] - rates[p[1]]) <= 0.100000001}
    circles = loops(same)
    covered = {i for ring in circles for i in ring}
    patterns = {tuple(sorted(kinds[i] for i in ring)) for ring in circles}

    def quality(ring):
        gaps = [
            min(live[i, j]["live"]) - max(live[i, j]["quiet"])
            for i, j in zip(ring, ring[1:] + ring[:1], strict=True)
        ]
        return min(gaps), sum(gaps), min(rates[i] for i in ring), tuple(-i for i in ring)

    best = max(circles, key=quality, default=[])
    named = "/".join(kinds[i] for i in best)
    return {
        "mode": mode,
        "boards": len(teams),
        "classified": sum(bool(v) for v in kinds),
        "top": len(top),
        "tested": len(edges),
        "passed": len(live),
        "one": cov(lambda _, v: len(v) >= 1),
        "two": cov(lambda _, v: len({kinds[i] for i in v}) >= 2),
        "weaker": cov(lambda j, v: any(rates[i] + 0.1 <= rates[j] + 1e-8 for i in v)),
        "near": cov(lambda j, v: any(rates[i] + 0.1 >= rates[j] - 1e-8 for i in v)),
        "families": diversity(types),
        "balanced": len(same),
        "cycles": len(circles),
        "patterns": len(patterns),
        "members": len(covered),
        "participate": pct(len(covered), len(teams)),
        "topMembers": len(covered.intersection(top)),
        "example": named,
        "seeds": "/".join(str(teams[i]["seed"]) for i in best),
    }


def run(a):
    for case in sorted(a.src.iterdir()):
        duels = case / "duels.json"
        if not duels.exists() or (a.only and case.name not in a.only):
            continue
        lib = case / "0/library.json"
        doc = json.loads(duels.read_text())
        assert doc["pair_trials"] == 12 and doc["test"] == 72
        rates, kinds, top, pairs = planned(json.loads(lib.read_text()), doc)
        edges = read_edges(lib, duels, a.out / case.name, a, doc, pairs)
        for mode in ("discovery", "both", "strict"):
            yield {"case": case.name, **summarize(doc["boards"], rates, kinds, top, edges, mode)}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--rounds", type=int, default=12)
    p.add_argument("--only", nargs="+")
    p.add_argument("--compute", action="store_true")
    write(run(p.parse_args()))
