"""Measure build choices on separate ninth-floor teams and find counterexamples."""

import argparse
import concurrent.futures
import json
import subprocess
from collections import Counter
from pathlib import Path
from statistics import mean

from field import ROOT
from observations import diversity, pct, rate, write


def rounded(xs):
    xs = list(xs)
    return round(mean(xs), 2) if xs else None


def matrix(doc):
    b = doc["boards"]
    n = len(b)
    outcomes = [[None] * n for _ in b]
    for i, board in enumerate(b):
        for j, (wins, draws) in enumerate(board["pair"], start=i + 1):
            outcomes[i][j] = (wins + draws * 0.5) / doc["pair_trials"]
            outcomes[j][i] = 1 - outcomes[i][j]
    return outcomes


def family(c, b):
    t = b["board"]["team"][b["pivotal"]]["trigger"]
    return c["triggers"][t].get("hear", {}).get("on", t)


def analyze(path):
    doc = json.loads(path.read_text())
    c = json.loads((path.parent / "0/library.json").read_text())
    boards = doc["boards"]
    n = len(boards)
    scores = matrix(doc)
    leader = [family(c, b) for b in boards]
    avg = [mean(x for x in row if x is not None) for row in scores]
    ordered = sorted(range(n), key=lambda i: -avg[i])
    top = ordered[: max(1, n // 4)]
    upset = [{j for j in range(n) if i != j and scores[i][j] <= 0.25} for i in top]
    counters = [len({leader[j] for j in ids}) for ids in upset]
    hard = [(i, j) for i in range(n) for j in range(n) if i != j and avg[i] - avg[j] >= 0.15]
    # Enumerate unordered triples of teams. Only count loops with three decisive edges.
    beat = [{j for j in range(n) if i != j and scores[i][j] >= 0.75} for i in range(n)]
    lose = [{j for j in range(n) if i in beat[j]} for i in range(n)]
    cycles = sum(len(beat[j] & lose[i]) for i in range(n) for j in beat[i]) // 3
    total = cycles + sum(len(beat[j] & beat[i]) for i in range(n) for j in beat[i])
    pivotal = Counter()
    guest = {20: [], 21: []}
    for b in boards:
        blind = b["blind"]
        gain = (b["base"]["wins"] - blind[b["pivotal"]]) / b["base"]["fights"]
        if gain >= 0.1:
            pivotal[family(c, b)] += 1
        for k, w in enumerate(blind):
            tr = b["board"]["team"][k]["trigger"]
            if tr in ("x20", "x21"):
                guest[int(tr[1:])].append(100 * (b["base"]["wins"] - w) / b["base"]["fights"])
    result = {
        "case": path.parent.name,
        "boards": n,
        "matchups": n * (n - 1) // 2,
        "first": rounded(
            200 * (b["base"]["first"] - b["base"]["second"]) / b["base"]["fights"] for b in boards
        ),
        "flip": rounded(200 * b["base"]["flips"] / b["base"]["fights"] for b in boards),
        "best": round(max(avg) * 100, 2),
        "counters": rounded(counters),
        "answered": rate(v >= 2 for v in counters),
        "upsets": rate(scores[i][j] <= 0.25 for i, j in hard),
        "cycles": cycles,
        "triples": total,
        "cyclic": pct(cycles, total),
        "pivotal": pct(sum(pivotal.values()), n),
        "engines": diversity(pivotal),
        "lead": max(pivotal, key=pivotal.get, default="none"),
        "dominance": pct(max(pivotal.values(), default=0), sum(pivotal.values())),
    }
    for k in ["order", "back", "wire", "trigger"]:
        choices = [(b, x) for b in boards for x in b["choices"] if x["kind"] == k]
        gaps = [100 * (x["hi"] - x["lo"]) / b["base"]["fights"] for b, x in choices]
        result.update(
            {
                k: rounded(gaps),
                k + "n": len(gaps),
                k + "10": rate(g >= 10 for g in gaps),
                k + "up": rounded(
                    100 * (x["hi"] - b["base"]["wins"]) / b["base"]["fights"] for b, x in choices
                ),
            }
        )
    # Per fused unit choose the largest signed training contrast across the two
    # legal choices. Test only that contrast on the unseen boards. Include zeros.
    combined = []
    for b in boards:
        for i, u in enumerate(b["board"]["team"]):
            if len(u["nodes"]) == 1:
                continue
            best = max(
                (x for x in b["choices"] if x["kind"] in ("trigger", "wire") and x["unit"] == i),
                key=lambda x: x["train_high"] - x["train_low"],
                default=None,
            )
            combined.append(100 * (best["hi"] - best["lo"]) / b["base"]["fights"] if best else 0)
    result.update(
        fusions=len(combined), effect=rounded(combined), impact=rate(x >= 10 for x in combined)
    )
    for k, values in guest.items():
        result.update(
            {
                f"n{k}": len(values),
                f"net{k}": rounded(values),
                f"works{k}": rate(x >= 10 for x in values),
            }
        )
    return result


def compare(case, a):
    parts = sorted(p.parent for p in case.glob("*/settings.json"))
    assert len({json.loads((p / "settings.json").read_text())["sha"] for p in parts}) == 1
    out = case / "duels.json"
    if a.compute:
        params = [a.boards, a.train, a.test, a.threads, a.seed]
        cmd = [
            ROOT / "examples/duels",
            parts[0] / "library.json",
            out,
            *params,
            *[p / "sample.jsonl" for p in parts],
        ]
        subprocess.run(list(map(str, cmd)), check=True)
    return analyze(out)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--boards", type=int, default=80)
    p.add_argument("--train", type=int, default=16)
    p.add_argument("--test", type=int, default=36)
    p.add_argument("--seed", type=int, default=81247)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--only", nargs="+")
    p.add_argument("--threads", type=int, default=2)
    p.add_argument("--jobs", type=int, default=3)
    a = p.parse_args()
    cases = [
        p
        for p in sorted(a.out.iterdir())
        if (p / "0/settings.json").exists() and (not a.only or p.name in a.only)
    ]
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        write(ex.map(lambda case: compare(case, a), cases))
