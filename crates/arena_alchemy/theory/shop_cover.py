"""What a part of an already drafted team does against the same hidden opponents.

The carrier and every other unit stay where they were. A stat increase
on the muted version tests whether generic strength can also rescue a loss.
Use the paired shopping experiment to address the cost of getting this far.
"""

import argparse
import json
import subprocess
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import fmean

from field import ROOT
from paths import family
from shop_pairs import save
from shop_stats import bh, columns, stats
from shop_test import cached, hashfile, stream

EXE = ROOT / "examples/coverage"
TAGS = ("summons", "shields", "front")


def paths(pool, fields, out, case, i):
    lib = pool / case / str(i)
    p = fields / str(i)
    target = out / "raw" / case / f"{i}.jsonl"
    return (
        lib / "library.json",
        p / "practice.json",
        p / "check.json",
        lib / "sample.jsonl",
        target,
        9039999 + 137 * i,
    )


def simulate(pool, fields, out, case, i, compute):
    cmd = paths(pool, fields, out, case, i)
    target = cmd[4]
    tag = {
        "protocol": 1,
        "binary": hashfile(EXE),
        "files": list(map(hashfile, cmd[:4])),
        "round": cmd[5],
    }
    if compute:
        target.parent.mkdir(parents=True, exist_ok=True)
        cached(target, tag, [EXE, *cmd, 1])
    if json.loads(target.with_suffix(".settings").read_text()) != tag:
        raise ValueError(f"{target} does not match the program and field")
    return target


def mask(s, letter):
    # Bit j is always the jth match. Even and odd bits are the two
    # initiatives against the very same opponent in the fixed panel.
    return int("".join("1" if x == letter else "0" for x in reversed(s)), 2)


def labels(c, profiles):
    return [family(c, q["trigger"]) if q["confirmed"] else None for q in profiles]


def split(c, profiles):
    """Match within enemy strength and initiative. Unknown is never a family control."""
    families = labels(c, profiles)
    tags = {t: [r["habit"][i] for r in profiles] for i, t in enumerate(TAGS)}
    for f in sorted(set(families) - {None}):
        tags["family-" + f] = [None if v is None else v == f for v in families]
    for name, bits in tags.items():
        strata = defaultdict(lambda: [0, 0])
        for j, (r, v) in enumerate(zip(profiles, bits, strict=True)):
            if v is not None:
                for s in (0, 1):
                    strata[r["band"], s][int(v)] |= 1 << (2 * j + s)
        groups = [(yes, no) for no, yes in strata.values() if yes and no]
        if groups:
            yield name, groups


def contrast(groups, live, off, loss, boost):
    """Return matched gain, matched gain difference, extra rescue and the first example."""
    w = on = away = rw = r1 = r0 = b1 = b0 = 0.0
    example = 0
    for yes, no in groups:
        a, b = yes.bit_count(), no.bit_count()
        weight = a * b / (a + b)
        w += weight
        on += weight * ((yes & live).bit_count() - (yes & off).bit_count()) / a
        away += weight * ((no & live).bit_count() - (no & off).bit_count()) / b
        y, n = yes & loss, no & loss
        a, b = y.bit_count(), n.bit_count()
        if not (a and b):
            continue
        weight = a * b / (a + b)
        rw += weight
        r1 += weight * (y & live).bit_count() / a
        r0 += weight * (n & live).bit_count() / b
        b1 += weight * (y & boost).bit_count() / a
        b0 += weight * (n & boost).bit_count() / b
        example |= y & live & ~boost
    if not w:
        return {}, 0
    result = {"target": on / w, "other": away / w, "selectivity": (on - away) / w}
    if rw:
        result.update(
            rescue=r1 / rw,
            baseRescue=r0 / rw,
            boost=b1 / rw,
            baseBoost=b0 / rw,
            extra=(r1 - r0 - b1 + b0) / rw,
        )
    return result, example


def verify(raw, fixed, n):
    if raw["seed"] != fixed["seed"]:
        raise ValueError("fixed trial order changed")
    scores = raw.get("live", "")
    if (len(scores), scores.count("W"), scores.count("D")) != (
        fixed["tests"],
        fixed["wins"],
        fixed["draws"],
    ):
        raise ValueError("live games disagree with fixed field")
    if scores and (len(scores) != n or set(scores) - set("WLD")):
        raise ValueError("incomplete board")
    for x in raw.get("parts", []):
        for v in ("off", "boost"):
            if len(x[v]) != n or set(x[v]) - set("WLD"):
                raise ValueError("incomplete intervention")


def pool_samples(records):
    # One value per team and question, even if a named part is present twice.
    total = defaultdict(Counter)
    count = defaultdict(Counter)
    for record in records:
        for key, sub in record.items():
            total[key].update(sub)
            count[key].update(sub.keys())
    return {k: {col: v / count[k][col] for col, v in row.items()} for k, row in total.items()}


def analyze_field(pool, duels, fields, out, cases, i, compute):
    samples = defaultdict(lambda: defaultdict(list))
    starts = 0
    reached = 0
    exhibits = {}
    profile = None
    for case in cases:
        cfg = pool / case / str(i) / "library.json"
        c = json.loads(cfg.read_text())
        q = simulate(pool, fields, out, case, i, compute)
        source = stream(q)
        enemies = next(source)["profiles"]
        if profile is not None and enemies != profile:
            raise ValueError("opponents differ across orders")
        profile = enemies
        fixed = duels / case / str(i) / "fixed.jsonl"
        spec = json.loads(fixed.with_suffix(".settings").read_text())
        k = paths(pool, fields, out, case, i)
        if spec != {"files": list(map(hashfile, [k[0], k[3], k[2]])), "seed": k[5]}:
            raise ValueError("cannot compare different fixed fields")
        partitions = list(split(c, enemies))
        n = 2 * len(enemies)
        for rec, prev in zip(source, stream(fixed), strict=True):
            starts += 1
            verify(rec, prev, n)
            if not rec.get("live"):
                continue
            reached += 1
            live = mask(rec["live"], "W")
            data = []
            for x in rec["parts"]:
                h, kind = x["hero"], x["kind"]
                off = mask(x["off"], "W")
                loss = mask(x["off"], "L")
                boost = mask(x["boost"], "W")
                results = {
                    (h, kind, "all"): {
                        "gain": (live.bit_count() - off.bit_count()) / n,
                        "live": live.bit_count() / n,
                        "muted": off.bit_count() / n,
                        "boosted": boost.bit_count() / n,
                        "saved": (live & loss).bit_count() / n,
                        "lost": (off & ~live).bit_count() / n,
                    }
                }
                for tag, groups in partitions:
                    key = h, kind, tag
                    values, witness = contrast(groups, live, off, loss, boost)
                    results[key] = values
                    if witness and key not in exhibits:
                        j = (witness & -witness).bit_length() - 1
                        exhibits[key] = {
                            "hero": h,
                            "kind": kind,
                            "target": tag,
                            "case": case,
                            "block": i,
                            "seed": rec["seed"],
                            "slot": x["slot"],
                            "part": x.get("node", "trigger"),
                            "enemy": j // 2,
                            "side": j % 2,
                            "boost": x["boost"][j],
                        }
                data.append(results)
            for key, metrics in pool_samples(data).items():
                for label, v in metrics.items():
                    samples[key][label].append(v)
    return (starts, reached, samples, exhibits)


def summarize(fields):
    all_starts = sum(z[0] for z in fields)
    all_reached = sum(z[1] for z in fields)
    keys = sorted(set().union(*(z[2] for z in fields)))
    overall, selective, examples = [], [], []
    ps = {}
    for key in keys:
        h, kind, tag = key
        rows = [f[2].get(key, {}) for f in fields]
        row = {"hero": h, "kind": kind, "enemy": tag, "starts": all_starts, "reached": all_reached}
        tests = {}
        if tag == "all":
            for col in ("gain", "live", "muted", "boosted", "saved", "lost"):
                columns(
                    row, col, stats(fmean(m[col]) for m in rows if col in m), more=col == "gain"
                )
            counts = [len(m.get("gain", ())) for m in rows]
            row["teams"] = sum(counts)
            columns(row, "access", stats(a / z[0] for a, z in zip(counts, fields, strict=True)))
            columns(
                row,
                "perStart",
                stats(sum(m.get("gain", ())) / f[0] for m, f in zip(rows, fields, strict=True)),
            )
            overall.append(row)
            continue
        row["teams"] = sum(len(m.get("target", ())) for m in rows)
        row["rescueTeams"] = sum(len(m.get("extra", ())) for m in rows)
        for col in (
            "target",
            "other",
            "selectivity",
            "rescue",
            "baseRescue",
            "boost",
            "baseBoost",
            "extra",
        ):
            t = stats(fmean(m[col]) for m in rows if col in m)
            if col in ("target", "selectivity", "extra"):
                tests[col] = t
            columns(row, col, t, more=col in tests)
        eligible = (
            min(row["teams"], row["rescueTeams"]) >= 50 and min(v["n"] for v in tests.values()) >= 6
        )
        row["eligible"] = int(eligible)
        row["consistent"] = int(all(3 * v["positive"] >= 2 * v["n"] for v in tests.values()))
        if eligible:
            ps[len(selective)] = max(v["p"] for v in tests.values())
        selective.append(row)
        e = next((x[3][key] for x in fields if key in x[3]), None)
        if e:
            examples.append(e)
    q = bh(ps)
    for i, r in enumerate(selective):
        r.update(
            p=round(ps.get(i, 1.0), 8),
            q=round(q.get(i, 1.0), 8),
            flag=int(q.get(i, 1.0) <= 0.1 and r["consistent"]),
        )
    return overall, selective, examples


def replay(pool, fields, out, example, to):
    simulate(pool, fields, out, example["case"], int(example["block"]), False)
    cmd = list(paths(pool, fields, out, example["case"], int(example["block"])))
    cmd[4] = to
    k = ("seed", "slot", "part", "enemy", "side")
    subprocess.run(list(map(str, [EXE, *cmd, 1, *[example[x] for x in k]])), check=True)
    data = json.loads(to.read_text())
    if (
        data["live"]["winner"] != "A"
        or data["off"]["winner"] != "B"
        or data["boost"]["winner"] != {"L": "B", "D": "draw"}[example["boost"]]
    ):
        raise ValueError("match failed to reproduce")
    return data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ["pool", "duels", "fields", "out"]:
        p.add_argument(name, type=Path)
    p.add_argument("--cases", nargs="+", default=["current"])
    p.add_argument("--blocks", nargs="+", type=int)
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--compute", action="store_true")
    p.add_argument("--show", nargs=3, metavar=("HERO", "PART", "ENEMY"))
    a = p.parse_args()
    args = a.pool, a.duels, a.fields, a.out
    if a.show:
        import csv

        with (a.out / "examples.csv").open() as f:
            e = next(
                (
                    r
                    for r in csv.DictReader(f)
                    if [r[x] for x in ("hero", "kind", "target")] == a.show
                ),
                None,
            )
        if e is None:
            p.error("no such example in examples.csv")
        from urllib.parse import quote

        target = a.out / ("example-" + quote("-".join(a.show), safe="") + ".json")
        replay(a.pool, a.fields, a.out, e, target)
        print(target)
        return
    blocks = a.blocks or range(json.loads((a.pool / "index.json").read_text())["blocks"])
    if len(set(blocks)) != len(blocks) or len(set(a.cases)) != len(a.cases):
        raise ValueError("repeated group")
    a.out.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(a.jobs) as ex:
        data = list(ex.map(lambda i: analyze_field(*args, a.cases, i, a.compute), blocks))
    for name, rows in zip(("carriers", "targets", "examples"), summarize(data), strict=True):
        save(a.out / (name + ".csv"), rows)


if __name__ == "__main__":
    main()
