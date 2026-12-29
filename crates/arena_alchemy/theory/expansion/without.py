"""An offer leaving the pool, disappearing from a row or being declined all climb."""

import argparse
import csv
import json
import subprocess
import sys
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.components import save
from field import ROOT
from proposals import keep, read
from shop_results import grade
from shop_stats import stats
from shop_test import hashfile, stream

ARMS = ["buy", "pass", "free", "hold", "blank"]
FLOORS = ("first", "later", "three", "clear")
LIBRARY = (
    "fixed",
    "clear",
    "strict_two",
    "repeatUse",
    "pairShare",
    "away",
    "outliers",
    "draws",
    "opening",
    "firstDraw",
    "secondDraw",
    "lateDraw",
    "floorOne",
    "earlyByStart",
)
PROGRAM = ROOT / "examples/avoid"


def sample_stats(groups, keys, blocks):
    for group, rows in groups.items():
        if sorted(r["block"] for r in rows) != list(blocks):
            raise ValueError(f"{group} has missing or repeated fields")
        for k in keys:
            yield {"case": group, "metric": k, **stats(float(r[k]) for r in rows)}


def decline(root, fields, block, compute=False):
    """Same opponent panels and no-preference shopper as avoid.py."""
    out = root / "leave/decline"
    out.mkdir(exist_ok=True, parents=True)
    file = out / f"{block}.jsonl"
    content = root / "intake/avoid/inputs/expanded.json"
    c = read(content)
    if c != read(root / "intake/trial.json") or [
        h["name"] for h in c["heroes"] if h["ability"] == "thorns"
    ] != ["Rose"]:
        raise ValueError("the policy must decline only Rose")
    paths = [fields / str(block) / (r + ".json") for r in ("practice", "test", "check")]
    seed, n = 93273013 + block * 150011, 192
    arms = [["open", False, 15], ["never", True, 15]]
    pair = ["thorns", "thorns"]
    # Regenerate the control too, verifying it matches the other study.
    config = {
        "seed": seed,
        "n": n,
        "content": hashfile(content),
        "kernel": hashfile(PROGRAM),
        "panels": list(map(hashfile, paths)),
        "arms": arms,
        "decline": pair,
    }
    assert len(set(config["panels"])) == 3
    if compute and not file.exists():
        temp = file.with_suffix(".part")
        cmd = [PROGRAM, content, *paths, temp, seed, n, 1, json.dumps(pair), json.dumps(arms)]
        subprocess.run(list(map(str, cmd)), check=True)
        keep(file.with_suffix(".settings"), config)
        temp.replace(file)
    if read(file.with_suffix(".settings")) != config:
        raise ValueError("different experiment on disk")
    if compute:
        print("declined Rose", block, flush=True)
        return
    prior = root / f"intake/avoid/raw/expanded/{block}.jsonl"
    normal = [r for k, r in stream(prior) if k == "open"]
    now = {k: [] for k, _, _ in arms}
    for k, r in stream(file):
        now[k].append(r)
    if normal != now["open"] or len(normal) != n:
        raise ValueError("the unrestricted policy must reproduce the existing study")
    panel = 2 * len(read(paths[-1])["floors"][8])
    assert panel > 0
    data = {"block": block, "starts": n}
    for k, runs in now.items():
        assert [r["seed"] for r in runs] == list(range(seed, seed + n))
        for r in runs:
            if k == "never":
                assert all(h != "Rose" for _, h in r["purchases"])
            assert r["tests"] == (panel if r["floors"] >= 9 else 0)
            assert 0 <= r["fixed"] <= r["tests"]
        data[k + "Clear"] = 100 * fmean(r["cleared"] for r in runs)
        data[k + "Fixed"] = 100 * fmean(r["fixed"] / panel for r in runs)
        data[k + "First"] = 100 * fmean(
            any(f == 1 and h == "Rose" for f, h in r["purchases"]) for r in runs
        )
        data[k + "Bought"] = 100 * fmean(any(h == "Rose" for _, h in r["purchases"]) for r in runs)
    for k in ["Fixed", "Clear"]:
        data["change" + k] = data["open" + k] - data["never" + k]
    return data


def decisions(rows):
    if not rows:
        raise ValueError("no offered shops")
    turns = [(r, t) for r in rows for t in r["futures"]]
    if any(len(r["futures"]) != 2 for r in rows):
        raise ValueError("two continuations needed")
    scores = {a: [] for a in ARMS}
    for _, t in turns:
        if [z["arm"] for z in t["arms"]] != ARMS:
            raise ValueError("unmatched actions")
        for z in t["arms"]:
            first = z["turns"][0]
            key = z["arm"]
            if key in ("buy", "hold", "blank") and first["buys"][0] != "Rose":
                raise ValueError("wrong recruit")
            if key == "hold" and not first["field"]:
                raise ValueError("forced first fight missing")
            scores[key].append({**grade(z), "bought": "Rose" in first["buys"]})
    data = {
        a + "_" + metric: 100 * fmean(v[metric] for v in group)
        for a, group in scores.items()
        for metric in (*FLOORS, "field", "bought")
    }
    for a, b in (("buy", "pass"), ("free", "pass"), ("hold", "pass"), ("buy", "blank")):
        for k in FLOORS:
            data[f"{a}_{b}_{k}"] = data[f"{a}_{k}"] - data[f"{b}_{k}"]
    return data


def offers(root, group, block):
    study = root / "intake/proposal"
    capture = study / group / f"{block}.jsonl"
    raw = study / f"first-{group}" / f"{block}.jsonl"
    spec = read(raw.with_suffix(".settings"))
    assert spec["snap"] == hashfile(capture) and spec["content"] == hashfile(
        root / "intake/trial.json"
    )
    assert spec["jobs"] == hashfile(raw.with_suffix(".jobs")) and spec["neutral"] == (
        group == "neutral"
    )
    panels = [study / "fields" / str(block) / (k + ".json") for k in ("practice", "test", "check")]
    assert spec["fields"] == list(map(hashfile, panels)) and len(set(spec["fields"])) == 3
    opener = {}
    seeds = set()
    for i, snap in enumerate(stream(capture)):
        r = snap["run"]
        if r["floor"] != 1:
            continue
        assert r["seed"] not in seeds and r["opponent"]["team"] == []
        seeds.add(r["seed"])
        names = [q["unit"]["looks"][0] if q else None for q in r["offers"]]
        if "Rose" in names:
            opener[i] = (
                r["seed"],
                names.index("Rose"),
                len(set(names)) == 1,
                "Rose" in snap["bought"],
            )
    assert len(seeds) == 480
    rows = list(stream(raw))
    jobs = list(stream(raw.with_suffix(".jobs")))
    if len(opener) != len(rows) or set(opener) != {r["index"] for r in rows}:
        raise ValueError("sample must include every offered start exactly once")
    for r, job in zip(rows, jobs, strict=True):
        assert all(r[k] == job[k] for k in ("index", "slot", "seed", "peer"))
        assert r["floor"] == 1 and r["hero"] == "Rose" and job["panel"] == 20
        assert (r["run"], r["slot"]) == opener[r["index"]][:2]
        assert len({q["draw"] for q in r["futures"]}) == 2
    return {
        "case": group,
        "block": block,
        "n": len(rows),
        "offered": 100 * len(rows) / len(seeds),
        "alone": sum(v[2] for v in opener.values()),
        "actual": 100 * fmean(v[3] for v in opener.values()),
        **decisions(rows),
    }


def first(root, fields):
    directory = root / "leave"
    groups = {g: [offers(root, g, i) for i in range(10)] for g in ("ordinary", "neutral")}
    metrics = [k for k in groups["ordinary"][0] if k not in ("case", "n", "block", "alone")]
    save(directory / "first.csv", [row for g in groups.values() for row in g])
    save(directory / "first-effects.csv", list(sample_stats(groups, metrics, range(10))))
    by = [decline(root, fields, i) for i in range(4, 10)]
    save(directory / "decline.csv", by)
    metrics = [k for k in by[0] if k not in ("block", "starts")]
    save(directory / "decline-effects.csv", list(sample_stats({"all": by}, metrics, range(4, 10))))


def table(path):
    with path.open() as f:
        rows = list(csv.DictReader(f))
    keyed = {(r["case"], int(r["block"])): r for r in rows}
    if len(keyed) != len(rows):
        raise ValueError(f"{path} repeats a field")
    return keyed


def draws(games):
    n = len(games)
    counts = [0, 0, 0]
    total = 0
    for g in games:
        for i, b in enumerate(g["battles"]):
            counts[min(i, 2)] += b["won"] == "draw"
            total += 1
    return {
        "firstDraw": 100 * counts[0] / total,
        "secondDraw": 100 * counts[1] / total,
        "lateDraw": 100 * counts[2] / total,
        "floorOne": 100 * counts[0] / n,
        "earlyByStart": 100 * (counts[0] + counts[1]) / n,
    }


def measurements(part, expected, row):
    file = part / "library.json"
    setting = read(part / "settings.json")
    if read(file) != expected or hashfile(file) != setting["sha"]:
        raise ValueError("the roster differs from the intended single withdrawal")
    games = list(stream(part / "sample.jsonl"))
    assert [r["seed"] for r in games] == list(range(setting["seed"], setting["seed"] + 256))
    assert len(games) == int(row["runs"]) == setting["runs"]
    assert sum(len(g["battles"]) for g in games) == int(row["fights"])
    values = {**row, **draws(games)}
    if (
        abs(sum(values[k] for k in ("firstDraw", "secondDraw", "lateDraw")) - float(row["draws"]))
        > 0.011
    ):
        raise ValueError("inconsistent draw counts")
    return {k: v for k, v in setting.items() if k != "sha"}, {k: float(values[k]) for k in LIBRARY}


def roster(root, whole, less):
    base = root / "intake"
    out = root / "leave"
    full, minus = table(whole), table(less)
    c = read(base / "trial.json")
    n = len(read(base / "reference.json")["heroes"])
    additions = [h["name"] for h in c["heroes"][n:]]
    if len(additions) != 8 or set(minus) != {
        ("hero-" + name, i) for name in additions for i in range(10)
    }:
        raise ValueError("expected all eight omissions, once per field")
    groups = {name: [] for name in additions}
    exports = []
    for i in range(10):
        control, all_cards = measurements(base / "pool/expanded" / str(i), c, full["expanded", i])
        exports.append(dict(case="expanded", block=i, **all_cards))
        for name in additions:
            case = "hero-" + name
            other = {**c, "heroes": [h for h in c["heroes"] if h["name"] != name]}
            cfg, values = measurements(out / "pool" / case / str(i), other, minus[case, i])
            if cfg != control:
                raise ValueError("unmatched starting or growth conditions")
            exports.append(dict(case=case, block=i, **values))
            groups[name].append(dict(block=i, **{k: all_cards[k] - values[k] for k in LIBRARY}))
    save(out / "fields.csv", exports)
    save(out / "effects.csv", list(sample_stats(groups, LIBRARY, range(10))))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("fields", type=Path)
    parser.add_argument("action", choices=("decline", "first", "roster"))
    parser.add_argument("--full", type=Path)
    parser.add_argument("--less", type=Path)
    a = parser.parse_args()
    if a.action == "decline":
        for i in range(4, 10):
            decline(a.root, a.fields, i, compute=True)
    if a.action == "first":
        first(a.root, a.fields)
    if a.action == "roster":
        roster(a.root, a.full or a.root / "intake/fields.csv", a.less or a.root / "leave/less.csv")


if __name__ == "__main__":
    main()
