"""What can players gain by changing the order of two listeners? See ORDER.md."""

import argparse
import collections
import itertools
import subprocess
import sys
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.neighbours import shared_summon
from field import ROOT
from proposals import keep, read
from shop_pairs import save
from shop_stats import stats
from shop_test import hashfile, stream, write_data

KERNEL = ROOT / "examples/row_order"
CONTROLS = [f"copies{i}" for i in range(4)]


def visible(r, j):
    return {"seed": r["seed"], "floor": r["floor"], "team": r["team"], "switch": j}


def panel(library, out, items, seed, fields):
    out.mkdir(parents=True, exist_ok=True)
    tag = out / "inputs.json"
    values = out / "results.jsonl"
    requests = out / "rows.jsonl"
    keep(
        tag,
        {"seed": seed, "files": [hashfile(p) for p in (KERNEL, library, *fields)], "rows": items},
    )
    if not values.exists():
        write_data(requests, items)
        tmp = values.with_suffix(".part")
        subprocess.run([KERNEL, library, requests, tmp, str(seed), *fields], check=True)
        tmp.replace(values)
    result = list(stream(values))
    if len(result) != len(items) or any(len(row) != len(fields) for row in result):
        raise ValueError(f"{out}: missing panel")
    return result


def checked(p):
    for k in ("keep", "swap", "repeat", "saved", "lost", "draw"):
        if len(p[k]) != 2 or p["n"] <= 0 or any(not 0 <= x <= p["n"] for x in p[k]):
            raise ValueError("invalid score")
    if any(p["keep"][i] + p["saved"][i] != p["swap"][i] + p["lost"][i] for i in range(2)):
        raise ValueError("switch counts do not reproduce the victories")


def edge(p, k, side=None):
    if side is None:
        return 100 * (fmean(p[k]) - fmean(p["keep"])) / p["n"]
    return 100 * (p[k][side] - p["keep"][side]) / p["n"]


def grade(values, k):
    check, practice, test = values
    for v in values:
        checked(v)
    predicted = edge(practice, k)
    actual = edge(check, k)
    chosen = 1 if predicted > 0 else 0
    direction = 2 * chosen - 1
    proof = all(direction * edge(p, k) >= 5 for p in values)
    return {
        "practice": predicted,
        "check": actual,
        "test": edge(test, k),
        "move": 100 * chosen,
        "vsBot": chosen * actual,
        "vsGuess": direction * actual / 2,
        "first": direction * edge(check, k, 0) / 2,
        "second": direction * edge(check, k, 1) / 2,
        "apparent": 100 * int(abs(predicted) >= 5),
        "repeat": 100 * int(proof),
        "strong": 100 * int(proof and all(direction * edge(check, k, i) > 0 for i in [0, 1])),
    }


def field(pool, duels, source, out, case, i):
    part = pool / case / str(i)
    config = part / "library.json"
    settings = read(part / "settings.json")
    if hashfile(config) != settings["sha"]:
        raise ValueError("changed library")
    panels = [source / str(i) / (k + ".json") for k in ("check", "practice", "test")]
    chosen = []
    yard = []
    fixed = duels / case / str(i) / "fixed.jsonl"
    starts = 0
    for row, locked in zip(stream(part / "sample.jsonl"), stream(fixed), strict=True):
        if row["seed"] != locked["seed"] or row["seed"] != settings["seed"] + starts:
            raise ValueError("mismatched climb")
        starts += 1
        if not row["board"]:
            continue
        team = row["board"]["team"]
        j = next(shared_summon(team), None)
        if j is not None:
            chosen.append(visible({"seed": row["seed"], "floor": 9, "team": team}, j))
            yard.append(locked)
    if starts != settings["runs"]:
        raise ValueError("missing climb")
    panels_out = panel(config, out / "raw" / case / str(i), chosen, 9039999 + 137 * i, panels)
    for k in ("swap", "repeat"):
        detail = []
        for item, record, v in zip(chosen, yard, panels_out, strict=True):
            check = v[0]
            if (2 * check["n"], sum(check["keep"]), sum(check["draw"])) != (
                record["tests"],
                record["wins"],
                record["draws"],
            ):
                raise ValueError("original layout did not reproduce")
            detail.append(grade(v, k))
        row = {
            "case": case,
            "block": i,
            "arm": k,
            "starts": starts,
            "eligible": len(detail),
            "access": 100 * len(detail) / starts,
        }
        for key in ("move", "vsBot", "vsGuess", "first", "second", "apparent", "repeat", "strong"):
            row[key] = fmean(d[key] for d in detail) if detail else None
            row[key + "All"] = sum(d[key] for d in detail) / starts
        yield row


def paired(rows, n):
    groups = collections.defaultdict(dict)
    for r in rows:
        key = r["case"], r["arm"]
        if r["block"] in groups[key]:
            raise ValueError("repeated field")
        groups[key][r["block"]] = r
    for key, g in groups.items():
        if set(g) != set(range(n)):
            raise ValueError(f"missing field for {key}")
    metric = [
        "access",
        "vsBot",
        "vsGuess",
        "first",
        "second",
        "strong",
        "vsBotAll",
        "vsGuessAll",
        "repeatAll",
        "strongAll",
    ]
    for k in metric:
        for a, b, arm, ref in [
            ("current", None, "swap", None),
            ("current", None, "repeat", None),
            ("expanded", None, "swap", None),
            ("expanded", None, "repeat", None),
            ("expanded", "current", "swap", "swap"),
            ("expanded", "expanded", "swap", "repeat"),
            ("expanded", "copies", "swap", "swap"),
        ]:
            vals = []
            for i in range(n):
                x = groups[a, arm][i][k]
                controls = (
                    [groups[c, ref][i][k] for c in (CONTROLS if b == "copies" else [b])]
                    if b
                    else [0]
                )
                if x is None or any(y is None for y in controls):
                    continue
                vals.append(x - fmean(controls))
            yield {
                "metric": k,
                "case": a,
                "arm": arm,
                "against": b or "",
                "reference": ref or "",
                **stats(vals),
            }


def run(root):
    out = root / "order"
    data = []
    for case, b in itertools.product(["current", "expanded", *CONTROLS], range(10)):
        data.extend(field(root / "pool", root / "duels", root / "base/fields", out, case, b))
        print(case, b, data[-1]["eligible"], "eligible", flush=True)
    save(out / "fields.csv", data)
    save(out / "effects.csv", list(paired(data, 10)))


def play(book, fields):
    selected = [r for r in stream(book / "picks.jsonl") if "switch" in r]
    if not selected:
        return
    cases = []
    for r in selected:
        s = r["run"]
        j = r["switch"]
        assert not s["opponent"]["team"] and j in list(shared_summon(s["team"]))
        cases.append(visible(s, j))
    files = [fields / str(i) / "check.json" for i in range(10)]
    results = panel(book / "content.json", book / "orders", cases, 29862101, files)
    scores = {}
    for entry, values in zip(selected, results, strict=True):
        for v in values:
            checked(v)
        stats_by_order = {
            k: 100 * fmean(fmean(v[k]) / v["n"] for v in values) for k in ("keep", "swap")
        }
        spread = stats(edge(v, "swap") for v in values)
        scores[entry["key"]] = {
            "switch": entry["switch"],
            "seed": entry["run"]["seed"],
            "trials": sum(2 * v["n"] for v in values),
            "fields": len(values),
            "gain": spread["mean"],
            "lo": spread["lo"],
            "hi": spread["hi"],
            "ahead": spread["positive"],
            "behind": sum(edge(v, "swap") < 0 for v in values),
            **stats_by_order,
        }
    keep(book / "orders/scores.json", scores)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--play", action="store_true")
    a = p.parse_args()
    if a.play:
        play(a.out / "playtest", a.out / "intake/proposal/fields")
    else:
        run(a.out / "intake")
