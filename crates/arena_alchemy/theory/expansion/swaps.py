"""Evaluate the fixed comparisons in SWAPS.md on historically available seals."""

import argparse
import csv
import json
import os
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from field import ROOT
from shop_stats import stats
from shop_test import hashfile, stream

KERNEL = ROOT / "examples/context_swaps"
PANELS = ("practice", "test", "check")
ARMS = ("new", "independent", "placebo")


def measure(pool, fields, out, block, compute):
    path = pool / str(block)
    library = path / "library.json"
    sample = path / "sample.jsonl"
    panel = fields / str(block)
    trials = out / "raw" / f"{block}.jsonl"
    tag = trials.with_suffix(".settings")
    info = json.loads((path / "settings.json").read_text())
    assert info["sha"] == hashfile(library)
    inputs = [KERNEL, library, sample] + [panel / f"{k}.json" for k in PANELS]
    fingerprint = [hashfile(v) for v in inputs]
    assert len(set(fingerprint[-3:])) == 3
    if compute and (
        not trials.is_file() or not tag.is_file() or json.loads(tag.read_text()) != fingerprint
    ):
        trials.parent.mkdir(parents=True, exist_ok=True)
        tmp = trials.with_suffix(".part")
        tag.unlink(missing_ok=True)
        subprocess.run([KERNEL, library, sample, panel, tmp], check=True)
        os.replace(tmp, trials)
        tag.write_text(json.dumps(fingerprint))
    if not tag.exists() or json.loads(tag.read_text()) != fingerprint:
        raise ValueError(f"no valid cache for field {block}")
    count = 0
    for data, trace in zip(stream(trials), stream(sample), strict=True):
        assert data["seed"] == trace["seed"] == info["seed"] + count
        assert data["reached"] == bool(trace["board"])
        assert min(data["sizes"]) > 0 and data["evaluated"] == len(data["options"])
        if trace["board"]:
            for opt in data["options"]:
                seat = opt["unit"]
                assert trace["board"]["team"][seat]["trigger"] == opt["a"]
                assert trace["board"]["other"][seat]["trigger"] == opt["b"]
        yield data, trace["board"]
        count += 1
    assert count == info["runs"]


def metric(seat, key, panel=0, arm="new", stat=False, initiative=None):
    raw = seat["panels"][panel]
    vals = raw["stat"][key] if stat else raw[arm if key else "old"]
    return sum(vals) if initiative is None else vals[initiative]


def score(seats, arm, stat=False):
    first = max(range(2), key=lambda t: metric(seats[0], t, arm=arm, stat=stat))
    seq = max(range(len(seats)), key=lambda j: metric(seats[j], first, arm=arm, stat=stat)), first
    joint = max(
        [(j, t) for j in range(len(seats)) for t in range(2)],
        key=lambda z: metric(seats[z[0]], z[1], arm=arm, stat=stat),
    )
    return seq, joint


def policy(opt, n, arm, index):
    seats = opt["seats"]
    seq, joint = score(seats, arm)
    _, blind = score(seats, arm, True)

    def rate(pair, panel=2, i=None):
        j, t = pair
        return metric(seats[j], t, panel, arm, initiative=i) / (
            n[panel] * (1 if i is not None else 2)
        )

    return {
        "training": rate(joint, 0) - rate(seq, 0),
        "joint": rate(joint) - rate(seq),
        "seatA": rate(joint, i=0) - rate(seq, i=0),
        "seatB": rate(joint, i=1) - rate(seq, i=1),
        "blind": rate(joint) - rate(blind),
        "original": rate(joint) - rate((0, 0)),
        "different": int(joint != seq),
        "option": index,
        "flip": int(joint[1] != seq[1]),
    }


def reversal(opt, denoms, arm, near=None):
    seats = opt["seats"]
    alternatives = [s for s in seats[1:] if near is None or s["near"] == near]
    if not alternatives:
        return None

    def delta(s, panel=0, i=None):
        return (metric(s, 1, panel, arm, initiative=i) - metric(s, 0, panel, arm, initiative=i)) / (
            denoms[panel] * (2 if i is None else 1)
        )

    direction = 1 if delta(seats[0]) >= 0 else -1

    def margin(s, panel=0, i=None):
        return min(direction * delta(seats[0], panel, i), -direction * delta(s, panel, i))

    swap = max(alternatives, key=lambda s: margin(s))
    train, test, check = [margin(swap, k) for k in range(3)]
    passed = train >= 0.05
    confirmed = passed and min(test, check) >= 0.05 and min(margin(swap, 2, i) for i in [0, 1]) > 0
    row = {
        "swap": swap["j"],
        "near": int(swap["near"]),
        "preferred": opt["b"] if direction == 1 else opt["a"],
        "changed": opt["a"] if direction == 1 else opt["b"],
        "passed": int(passed),
        "confirmed": int(confirmed),
        "train": train,
        "test": test,
        "check": check,
        "before": direction * delta(seats[0], 2),
        "after": -direction * delta(swap, 2),
    }
    for k in [0, 1]:
        row[f"before{k}"] = direction * delta(seats[0], 2, k)
        row[f"after{k}"] = -direction * delta(swap, 2, k)
    return row


def summarize(pool, fields, out, blocks, compute):
    summaries = []
    examples = []
    for block in blocks:
        groups = defaultdict(list)
        for data, board in measure(pool, fields, out, block, compute):
            for arm in ARMS:
                for limit in ["all", "original", "near", "far"]:
                    if arm != "new" and limit != "all":
                        continue
                    rows = []
                    choices = []
                    for index, opt in enumerate(data["options"]):
                        if limit == "original" and not opt["same"]:
                            continue
                        subset = {"near": True, "far": False}.get(limit)
                        r = reversal(opt, data["sizes"], arm, subset)
                        if r is None:
                            continue
                        rows.append(r)
                        if subset is None:
                            choices.append(policy(opt, data["sizes"], arm, index))
                        if r["confirmed"] and arm == "new" and limit == "all":
                            before = [u["looks"] for u in board["team"]]
                            examples.append(
                                {
                                    "block": block,
                                    "seed": data["seed"],
                                    "unit": opt["unit"],
                                    "beforeLine": before,
                                    "trigger": opt["a"],
                                    "other": opt["b"],
                                    "same": opt["same"],
                                    **r,
                                }
                            )
                    best = max(choices, key=lambda p: p["training"], default={})
                    record = {k: data[k] for k in ("reached", "different", "legal")}
                    record.update(
                        pairs=len(rows),
                        found=sum(r["passed"] for r in rows),
                        confirmed=sum(r["confirmed"] for r in rows),
                        boards=int(any(r["confirmed"] for r in rows)),
                        available=int(bool(rows)),
                    )
                    if limit not in ["near", "far"]:
                        for k in [
                            "training",
                            "joint",
                            "seatA",
                            "seatB",
                            "blind",
                            "original",
                            "flip",
                        ]:
                            record[k] = best.get(k, 0)
                    groups[arm, limit].append(record)
        for (arm, limit), rows in groups.items():
            totals = {k: sum(r[k] for r in rows) for k in rows[0]}
            percents = {
                k: totals[k] / len(rows)
                for k in ["training", "joint", "seatA", "seatB", "blind", "original", "flip"]
                if k in totals
            }
            fieldscores = dict(block=block, arm=arm, scope=limit, runs=len(rows), **totals)
            fieldscores.update(percents)
            fieldscores.update(
                perStart=totals["boards"] / len(rows),
                perPair=totals["confirmed"] / totals["pairs"] if totals["pairs"] else None,
            )
            summaries.append(fieldscores)
        print(f"field {block}, {len(examples)} replicated reversals so far", flush=True)
    save(out / "fields.csv", summaries)
    metrics = []
    for arm, scope in dict.fromkeys((r["arm"], r["scope"]) for r in summaries):
        group = [r for r in summaries if (r["arm"], r["scope"]) == (arm, scope)]
        for col in (
            "perStart",
            "perPair",
            "joint",
            "training",
            "seatA",
            "seatB",
            "blind",
            "original",
            "flip",
        ):
            vals = [r[col] for r in group if r.get(col) is not None]
            if vals:
                metrics.append(dict(arm=arm, scope=scope, metric=col, **stats(vals)))
    save(out / "effects.csv", metrics)
    (out / "examples.json").write_text(json.dumps(examples, ensure_ascii=False, indent=2) + "\n")


def save(path, rows):
    with path.open("w") as f:
        writer = csv.DictWriter(f, fieldnames=list(dict.fromkeys(k for r in rows for k in r)))
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for a in ("pool", "fields", "out"):
        p.add_argument(a, type=Path)
    p.add_argument("--blocks", nargs="+", type=int, default=list(range(10)))
    p.add_argument("--compute", action="store_true")
    args = p.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    summarize(args.pool, args.fields, args.out, args.blocks, args.compute)
