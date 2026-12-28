"""Factorial rematches and enemy profiles for an already collected shop sample.

The diagnostic replays the Buy path. We compare every action summary and
every panel score to the parent study before using a single comparison.
"""

import argparse
import csv
import json
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from shop_stats import bh, columns, stats
from shop_test import CHOICE, DEFAULT, cached, hashfile, stream


def validate(parent, path, block):
    for a, r in zip(stream(parent), stream(path), strict=True):
        assert all(r[k] == a[k] for k in ("hero", "index", "slot", "run", "seed"))
        first = next(x for x in a["futures"][0]["arms"] if x["arm"] == "buy")
        for t, observed, m in zip(first["turns"][:3], r["turns"], r["trials"], strict=True):
            scores = t.pop("score")
            assert observed == t, (block, r["index"])
            assert all(scores[k] == m[k] for k in ("n", "wins", "node", "listener", "together"))
            assert sum(v[0] for v in m["strata"].values()) == scores["n"]
            assert sum(v[2] for v in m["strata"].values()) == scores["together"]
        yield r


def run(root, study, path, block, content, threads, compute):
    parent = root / study / f"{block}.jsonl"
    meta = json.loads(parent.with_suffix(".settings").read_text())
    src = root / ("neutral" if meta["neutral"] else "ordinary") / parent.name
    jobs = parent.with_suffix(".jobs")
    fields = [root / "fields" / str(block) / (s + ".json") for s in ("practice", "test", "check")]
    assert meta["protocol"] == 3 and hashfile(content) == meta["content"]
    assert meta["snap"] == hashfile(src) and meta["jobs"] == hashfile(jobs)
    assert meta["fields"] == list(map(hashfile, fields))
    dest = path / parent.name
    if compute:
        cached(
            dest,
            {**meta, "partners": 2},
            [CHOICE, "partners", content, *fields, src, jobs, dest, threads],
        )
    assert json.loads(dest.with_suffix(".settings").read_text()) == {**meta, "partners": 2}
    return parent, dest


def abilities(t):
    for e in t["edges"]:
        live = t["wins"]
        no_src, no_tr = e["no_source"], e["no_trigger"]
        side = "in" if e["incoming"] else "out"
        if e["same"]:
            side = "fused_" + side
        metrics = {
            "n": t["n"],
            "interaction": live - no_src - no_tr + e["neither"],
            "producer": live - no_src,
            "listener": live - no_tr,
            "both": live - e["neither"],
            "rescued": e["rescued"],
            "redundant": e["redundant"],
            "conflict": e["lost_both"],
            "woke": e["fired"],
            "actions": e["completed"],
            "crowdedLoss": e["cap_loss"],
        }
        if e["incoming"]:
            yield (side, "ability", e["ability"]), metrics
            yield (side, "hero", e["source"]), metrics
        else:
            yield (side, "trigger", e["trigger"]), metrics
            if e["receiver"]:
                yield (side, "hero", e["receiver"]), metrics


def habits(t):
    """Match both conditions on the exact same formation, floor and
    independent strength band. A one-sided band adds no observation.
    """
    for bit, label in enumerate(("summons", "shields", "front")):
        for band in range(3):
            sets = [Counter(), Counter()]
            for k, values in t["strata"].items():
                if int(k) // 8 != band:
                    continue
                sets[(int(k) >> bit) & 1].update(dict(enumerate(values)))
            negative, positive = sets
            if not negative[0] or not positive[0]:
                continue
            yield ("enemy", "tendency", label), contrast(positive, negative)


def contrast(on, off):
    v = {"n": 1}
    for i, k in enumerate(("score", "joint", "trigger", "ability"), start=1):
        a, b = on[i] / on[0], off[i] / off[0]
        v[k + "On"] = a
        v[k + "Off"] = b
        v[k + "Difference"] = a - b
    return v


def outcomes(r):
    # Multiple partners of the same kind or multiple relevant ages contribute
    # only one average per purchase to a given reported comparison.
    cells = defaultdict(Counter)
    position = Counter(n=3, gain=0, shift=0, field=0)
    for t in r["trials"]:
        n = t["n"]
        for items in (abilities(t), habits(t)):
            for name, metrics in items:
                cells[name].update({k: v / metrics["n"] for k, v in metrics.items()})
        if p := t["position"]:
            position.update(gain=p["gain"] / n, shift=int(p["from"] != p["to"]), field=1)
        if g := t["control"]:
            label = "with" if g["present"] else "without"
            cells[("control", label, g["supplier"])].update(
                n=1, active=g["fires"] / n, gain=g["gain"] / n, ordinary=t["listener"] / n
            )
    cells[("placement", "swap", "other slot")] = position
    for name, total in cells.items():
        yield name, {k: v / total["n"] for k, v in total.items() if k != "n"}


def summarize(data):
    for (hero, direction, kind, target), fields in sorted(data.items()):
        z = {
            "hero": hero,
            "direction": direction,
            "kind": kind,
            "target": target,
            "shops": sum(v["shops"] for v in fields.values()),
            "fields": len(fields),
        }
        effects = {}
        for k in sorted(next(iter(fields.values())).keys() - {"shops"}):
            result = stats(v[k] / v["shops"] for v in fields.values())
            columns(z, k, result)
            effects[k] = result
        if direction in ("in", "out"):
            z["p"] = max(
                effects[k]["p"] for k in ("producer", "listener", "interaction", "actions")
            )
        yield z


def external_names(r):
    # No access to which one the synthetic control permits. Infer necessity
    # from the observed responses of the retained listener, not from its label.
    for restricted in (False, True):
        stages = []
        for t in r["trials"]:
            if t["heard"] is None or (restricted and not t["control"]):
                continue
            sources = {e["source"] for e in t["edges"] if e["incoming"] and not e["same"]}
            fired = t["control"]["fires"] if restricted else t["heard"]
            stages.append((sources, fired, t["n"]))
        if stages:
            yield restricted, stages


def dependence(records):
    for (hero, gated), shops in sorted(records.items()):
        candidates = set().union(*(names for stages in shops for names, _, _ in stages))
        for name in sorted(candidates):
            groups = [Counter(), Counter()]
            for stages in shops:
                tally = [Counter(), Counter()]
                for sources, hits, n in stages:
                    tally[int(name in sources)].update(hits=hits, n=n)
                for g, t in zip(groups, tally, strict=True):
                    if t["n"]:
                        g.update(shops=1, fired=int(t["hits"] > 0), percent=t["hits"] / t["n"])
            a, b = groups
            if min(a["shops"], b["shops"]) < 1:
                continue
            yield {
                "hero": hero,
                "limited": int(gated),
                "candidate": name,
                "withoutN": a["shops"],
                "withoutActive": a["fired"],
                "withN": b["shops"],
                "withActive": b["fired"],
                "without": round(a["percent"] * 100 / a["shops"], 2),
                "with": round(b["percent"] * 100 / b["shops"], 2),
                "required": int(
                    min(a["shops"], b["shops"]) >= 20 and b["fired"] >= 10 and a["fired"] == 0
                ),
            }


def collected(parts, details=None):
    data = defaultdict(lambda: defaultdict(Counter))
    for block, (parent, path) in parts.items():
        for r in validate(parent, path, block):
            if details is not None:
                for limited, stages in external_names(r):
                    details[(r["hero"], limited)].append(stages)
            for name, metrics in outcomes(r):
                d = data[(r["hero"], *name)][block]
                d.update(metrics)
                d["shops"] += 1
    reports = list(summarize(data))
    # Correct across both directions and both resolutions. Ignore intracard
    # links here. A silenced trigger automatically stops its own payload.
    tests = {
        i: r["p"] if r["fields"] >= 6 and r["shops"] >= 50 else 1.0
        for i, r in enumerate(reports)
        if "p" in r
    }
    q = bh(tests)
    for i, r in enumerate(reports):
        if i not in q:
            continue
        r["p"] = round(r["p"], 7)
        r["q"] = round(q[i], 7)
        r["connected"] = int(q[i] <= 0.1)
    return reports


def save(path, rows):
    with path.open("w", newline="") as f:
        writer = csv.DictWriter(f, dict.fromkeys(k for r in rows for k in r), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("study")
    p.add_argument("out", type=Path)
    p.add_argument("--content", type=Path, default=DEFAULT)
    p.add_argument("--blocks", type=int, nargs="+", default=list(range(10)))
    p.add_argument("--compute", action="store_true")
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--cache", type=Path)
    a = p.parse_args()
    cache = a.cache or (a.root / (a.study + "-partners"))
    cache.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(a.jobs) as ex:

        def part(b):
            return run(a.root, a.study, cache, b, a.content, a.threads, a.compute)

        parts = dict(zip(a.blocks, ex.map(part, a.blocks), strict=True))
    details = defaultdict(list)
    rows = collected(parts, details)
    a.out.mkdir(parents=True, exist_ok=True)
    save(a.out / "suppliers.csv", list(dependence(details)))
    for group, types in {
        "links": ("in", "out"),
        "fused": ("fused_in", "fused_out"),
        "enemy": ("enemy",),
        "controls": ("control",),
        "position": ("placement",),
    }.items():
        save(a.out / (group + ".csv"), [r for r in rows if r["direction"] in types])


if __name__ == "__main__":
    main()
