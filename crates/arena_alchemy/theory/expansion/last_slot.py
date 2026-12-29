"""Did one queued ally keep another from landing a decisive action?"""

import argparse
import collections
import itertools
import json
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from field import ROOT
from proposals import read
from shop_pairs import save
from shop_stats import stats
from shop_test import hashfile, stream

KERNEL = ROOT / "examples/last_slot"
COUNTERS = ("tests", "wins", "draws", "turns", "exhausted", "attacks")
CONDITIONS = ("capped_fights", "a_last", "ally_waiting", "enemy_waiting", "same_waiting")
RATES = (
    "present",
    "winChange",
    "ownValue",
    "waitingValue",
    "missed",
    "prevented",
    "pricePerStart",
    "changePerStart",
    "tieSensitivity",
)


def raw(pool, grading, fields, out, case, block, compute):
    path = pool / case / str(block)
    library = path / "library.json"
    sample = path / "sample.jsonl"
    fixed = grading / case / str(block) / "fixed.jsonl"
    check = fields / str(block) / "check.json"
    f = out / "raw" / case / f"{block}.jsonl"
    tag = f.with_suffix(".settings")
    info = read(path / "settings.json")
    if info["sha"] != hashfile(library):
        raise ValueError(f"{path} library changed")
    seed = 9039999 + 137 * block
    expected = [seed, *map(hashfile, [KERNEL, library, check, sample, fixed])]
    ready = tag.exists() and f.exists() and read(tag) == expected
    if not ready and compute:
        f.parent.mkdir(parents=True, exist_ok=True)
        temp = f.with_suffix(".part")
        tag.unlink(missing_ok=True)
        subprocess.run([KERNEL, library, check, sample, temp, str(seed)], check=True)
        temp.replace(f)
        tag.write_text(json.dumps(expected))
    elif not ready:
        raise ValueError(f"missing or stale last-slot results for {case} {block}")
    per = 2 * len(read(check)["floors"][8])
    records = list(stream(f))
    if len(records) != info["runs"]:
        raise ValueError("incomplete sample")
    for j, (row, stored) in enumerate(zip(records, stream(fixed), strict=True)):
        if not (
            row["seed"] == stored["seed"] == info["seed"] + j
            and row["tests"] in (0, per)
            and all(row[x] == stored[x] for x in COUNTERS)
        ):
            raise ValueError(f"live game disagrees with saved common-field score in row {j}")
        if len(row["contests"]) > row["capped_fights"] or row["a_last"] > row["exhausted"]:
            raise ValueError("inconsistent action counts")
        keys = {(q["foe"], q["seed"] % 2) for q in row["contests"]}
        if len(keys) != len(row["contests"]) or any(i >= per // 2 for i, _ in keys):
            raise ValueError("multiple contests from one battle")
    return records, per


def contrast(q):
    # A draw and a loss both cost one life. Keep the three original
    # statuses for reporting and a separate half-credit sensitivity.
    live, paid, given = (q[k] for k in ("live", "paid", "released"))
    w, p, g = (int(v == "A") for v in (live, paid, given))
    credit = {"A": 1, "draw": 0.5, "B": 0}
    if paid not in credit:
        raise ValueError(f"{paid} is not a battle outcome")
    return {
        "winChange": w - g,
        "ownValue": w - p,
        "waitingValue": g - p,
        "missed": int(not w and not p and g),
        "prevented": int(w and p and not g),
        "hurtByAction": int(not w and p and g),
        "savedByAction": int(w and not p and not g),
        "tieSensitivity": credit[live] - credit[given],
    }


def groups(q, added):
    if not q["actor"].startswith("A") or q["actor"] == q["next"]:
        raise ValueError("expected an original player action and a distinct waiting actor")
    who = "ally" if q["next"].startswith("A") else "enemy"
    yield "all"
    yield who
    yield f"{who} {'new' if set(q['holder']) & added else 'old'}"
    yield f"{who} acting {q['trigger']}"
    yield f"{who} waiting {q['waiting']}"
    yield f"{who} initiative {q['seed'] % 2}"


def result(part, n, fights, per):
    def pct(a, b):
        return 100 * a / b if b else None

    d = collections.Counter()
    for q in part:
        d.update(contrast(q))
    assert d["winChange"] == d["ownValue"] - d["waitingValue"]
    assert d["winChange"] == d["savedByAction"] + d["prevented"] - d["missed"] - d["hurtByAction"]
    return {
        "contests": len(part),
        "priceLosses": d["missed"],
        "otherLosses": d["hurtByAction"],
        "denials": d["prevented"],
        "ownWins": d["savedByAction"],
        "present": pct(len(part), fights),
        "pricePerStart": pct(d["missed"], per * n),
        "changePerStart": pct(d["winChange"], per * n),
        **{
            k: pct(d[k], len(part))
            for k in (
                "winChange",
                "ownValue",
                "waitingValue",
                "missed",
                "prevented",
                "tieSensitivity",
            )
        },
    }


def field(records, per, case, block, added):
    tally = {k: sum(r[k] for r in records) for k in (*COUNTERS, *CONDITIONS)}
    data = collections.defaultdict(list, {"all": [], "ally": [], "enemy": []})
    examples = {}
    transitions = collections.Counter()
    for r in records:
        for q in r["contests"]:
            for key in groups(q, added):
                data[key].append(q)
            who = "ally" if q["next"].startswith("A") else "enemy"
            transitions[who, q["live"], q["paid"], q["released"]] += 1
            effects = contrast(q)
            for name in ("missed", "prevented", "hurtByAction", "savedByAction"):
                if effects[name]:
                    examples.setdefault(
                        (who, name),
                        dict(case=case, block=block, run=r["seed"], kind=name, who=who, **q),
                    )
    base = {"case": case, "block": block}
    measurements = [
        dict(
            **base,
            scope=k,
            starts=len(records),
            **tally,
            **result(v, len(records), tally["tests"], per),
        )
        for k, v in sorted(data.items())
    ]
    counts = [
        dict(**base, scope=k, live=a, paid=b, released=c, n=n)
        for (k, a, b, c), n in sorted(transitions.items())
    ]
    return measurements, counts, list(examples.values())


def summarize(rows, blocks):
    grouped = collections.defaultdict(list)
    for r in rows:
        grouped[r["case"], r["scope"]].append(r)
    for (case, scope), part in grouped.items():
        whole = grouped[case, "all"]
        if len(whole) != blocks or len({r["block"] for r in whole}) != blocks:
            raise ValueError("one whole-field denominator is required for every block")
        out = {"case": case, "scope": scope, "blocks": len(part)}
        for k in ("starts", "tests"):
            out[k] = sum(r[k] for r in whole)
        for k in (
            "contests",
            "priceLosses",
            "otherLosses",
            "denials",
            "ownWins",
        ):
            out[k] = sum(r[k] for r in part)
        for k in RATES:
            vals = [r[k] for r in part if r[k] is not None]
            if k in ("pricePerStart", "changePerStart", "present"):
                vals.extend([0] * (blocks - len(part)))
            s = stats(vals)
            for label, field in [
                ("", "mean"),
                ("Lo", "lo"),
                ("Hi", "hi"),
                ("Above", "positive"),
                ("N", "n"),
            ]:
                out[k + label] = s[field]
        yield out


def evaluate(pool, grading, panels, out, cases, blocks, base, compute):
    out.mkdir(parents=True, exist_ok=True)
    data, counts, examples = [], [], []
    for case, block in itertools.product(cases, blocks):
        cfg = read(pool / case / str(block) / "library.json")
        additions = {h["name"] for h in cfg["heroes"]} - base
        records, per = raw(pool, grading, panels, out, case, block, compute)
        d, t, e = field(records, per, case, block, additions)
        data.extend(d)
        counts.extend(t)
        examples.extend(e)
        print(
            case,
            block,
            len(records),
            "runs",
            sum(len(q["contests"]) for q in records),
            "distinct contests",
            flush=True,
        )
    save(out / "fields.csv", data)
    save(out / "transitions.csv", counts)
    save(out / "effects.csv", list(summarize(data, len(blocks))))
    (out / "examples.json").write_text(json.dumps(examples, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("fields", type=Path)
    p.add_argument("--intake", action="store_true")
    p.add_argument("--compute", action="store_true")
    a = p.parse_args()
    root = a.out / ("intake" if a.intake else "refinements")
    panels = root / "base/fields" if a.intake else a.fields
    original = read(root / "pool/current/0/library.json")["heroes"]
    evaluate(
        root / "pool",
        root / ("duels" if a.intake else "compare"),
        panels,
        root / "last-slot",
        ["current", "expanded" if a.intake else "health"],
        range(10 if a.intake else 3),
        {h["name"] for h in original},
        a.compute,
    )
