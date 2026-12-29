"""Observational check on how often the losing team got to act. See RESPONSE.md."""

import argparse
import subprocess
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path
from statistics import fmean

import paths
import pool
from field import ROOT
from proposals import digest, keep, read
from shop_pairs import save
from shop_stats import stats
from shop_test import hashfile, stream

EXE = ROOT / "examples/late_responses"
BATCHES = tuple(range(10))
COPIES = tuple(f"copies{i}" for i in range(4))
CASES = ("current", "expanded", *COPIES)
MILLION = 1_000_000
CAP = 1_000_000_000


def capture(root, case, b, lib, compute):
    base = root / "pool" / case / str(b)
    panels = "anchor" if (root / "anchor.json").exists() else "base"
    check = root / panels / "fields" / str(b) / "check.json"
    files = [base / "library.json", base / "tower.json", check, base / "sample.jsonl"]
    cfg = read(base / "settings.json")
    if (
        read(files[0]) != lib
        or cfg["sha"] != hashfile(files[0])
        or cfg["runs"] != 256
        or cfg["skill"] != "skilled"
        or cfg["quick"]
    ):
        raise ValueError(f"{case} {b}: different roster or run")
    stamp = [hashfile(f) for f in [EXE, *files]]
    raw = root / "responses" / "raw" / case / f"{b}.jsonl"
    tag = raw.with_suffix(".settings")
    raw.parent.mkdir(exist_ok=True, parents=True)
    if not (raw.exists() and tag.exists() and read(tag) == stamp):
        if not compute:
            raise ValueError(f"run --compute for {case} {b}")
        tag.unlink(missing_ok=True)
        tmp = raw.with_suffix(".part")
        subprocess.run([EXE, *files, tmp], check=True)
        tmp.replace(raw)
        keep(tag, stamp)
        print(case, b, flush=True)
    return raw


def prepare(root, cases, jobs, compute):
    req = read(root / "request.json")
    if req["mode"] != "full" or any(
        digest(read(root / p)) != req[k]
        for k, p in [("trial", "proposal.json"), ("base", "original.json")]
    ):
        raise ValueError("use a complete full assessment")
    c, _ = pool.study(read(root / "reference.json"), read(root / "trial.json"))
    with ThreadPoolExecutor(jobs) as ex:
        tasks = [
            ex.submit(capture, root, case, b, c[case], compute) for b in BATCHES for case in cases
        ]
        for j in tasks:
            j.result()
    return c


def dominant(f):
    """First occurrence of the biggest single part. A slam can hit several units."""
    events = f["events"]
    roster = {r["id"]: r for r in f["units"]}
    blows = [
        (min(CAP, p["a"] * p["c"]), e, h, p)
        for e in events
        if e["type"] == "slam"
        for h in e["hits"]
        for p in h["parts"]
    ]
    amount, event, hit, part = max(blows, key=lambda item: item[0])
    if amount != f["biggest_hit"] or amount < MILLION:
        raise ValueError("the blow did not reproduce")
    target = hit["unit"]
    state = event["after"][target]
    hp = state["hp"] + hit["lost"]
    shield = state["sh"] + hit["soak"] if event["kind"] != "plague" else 0
    source = part.get("src")
    action = part["node"]
    if isinstance(action, int):
        action = roster[source]["nodes"][action]["ability"]
    deaths = {
        e["i"]
        for e in events
        if e["type"] == "death" and e.get("cause") == event["i"] and e["unit"] == target
    }
    signals = [
        e for e in events if e["type"] == "trigger" and e.get("cause") in deaths | {event["i"]}
    ]
    return {
        "part": action,
        "source": source or "",
        "victim": target,
        "hp": hp,
        "shield": shield,
        "amount": amount,
        "a": part["a"],
        "c": part["c"],
        "turn": event["turn"],
        "multiple": int(len(event["hits"]) != 1 or len(hit["parts"]) != 1),
        "over": int(amount > hp + shield),
        "atLimit": int(amount == CAP),
        "side": source[0] if source else "",
        "died": int(bool(deaths)),
        "fired": int(bool(signals)),
        "heard": int(any(e["a"] >= MILLION for e in signals)),
        "lethalSignal": int(any(e["a"] >= MILLION and e["cause"] in deaths for e in signals)),
        "listeners": " ".join(e["trigger"] for e in signals),
    }


def judgement(r):
    win = r["winner"]
    assert win in ("A", "B", "draw") and r["reversed"] in ("A", "B", "draw")
    idx = int(win == "B")
    alive = win != "draw"
    other = r["acts"][1 - idx] if alive else None
    small = alive and other <= 1
    assert (r["repeat"] is not None) == small
    if small:
        assert len(r["repeat"]) == 2 and all(0 <= j <= i <= 8 for i, j in r["repeat"])
    stead = small and all(j >= 6 for _, j in r["repeat"])
    assert (r["panel"] is not None) == stead
    if stead:
        assert len(r["panel"]) == 2 and all(0 <= j <= i <= 48 for i, j in r["panel"])
    wide = stead and all(j >= 36 for _, j in r["panel"])
    single = stead and all(j >= 24 for _, j in r["panel"])
    strong = stead and all(i >= 36 for i, _ in r["panel"])
    large = r["hit"] >= MILLION
    return {
        k: int(v)
        for k, v in {
            "finished": alive,
            "draw": not alive,
            "oneTurn": r["turns"] == 1,
            "changed": win != r["reversed"],
            "reverse": alive and r["reversed"] != "draw" and r["reversed"] != win,
            "noAct": other == 0,
            "oneOrLess": small,
            "lostDrop": small and r["dropped"][1 - idx] > 0,
            "fast": small and r["turns"] == 1,
            "repeated": stead,
            "repeatA": stead and win == "A",
            "repeatB": stead and win == "B",
            "strong": strong,
            "half": single,
            "wide": wide,
            "million": large,
            "billion": r["hit"] == CAP,
            "millionFew": large and small,
            "millionRepeat": large and stead,
            "millionWide": large and wide,
        }.items()
    }


def field(root, c, case, b):
    folder = root / "pool" / case / str(b)
    seq = stream(folder / "sample.jsonl")
    expected = read(folder / "settings.json")["seed"]
    path = root / "responses" / "raw" / case / f"{b}.jsonl"
    info = {"case": case, "block": b}
    counts = Counter()
    climbs = Counter()
    pairs = Counter()
    extremes = []
    reruns = []
    n = 0
    for s, record in zip(seq, stream(path), strict=True):
        if record["seed"] != s["seed"] or s["seed"] != expected + n:
            raise ValueError(f"{case} {b}: replay order changed")
        n += 1
        present = set()
        for floor, (r, q) in enumerate(zip(record["late"], s["battles"][6:], strict=True), start=7):
            if (r["floor"], r["winner"], r["turns"], r["hit"], r["acts"][0], r["dropped"][0]) != (
                floor,
                q["won"],
                q["turns"],
                q["hit"],
                sum(a["fires"] for a in q["actors"]),
                q["dropped"],
            ):
                raise ValueError(f"{case} {b} {floor}: late result changed")
            summary = judgement(r)
            counts["fights"] += 1
            counts.update(summary)
            present.update(k for k, v in summary.items() if v)
            keys = {paths.family(c, t) + "/" + a for t, a in r["active"]}
            for k in ("finished", "oneOrLess", "repeated", "wide"):
                if summary[k]:
                    pairs.update((k, key) for key in keys)
            source = {
                **info,
                "start": s["seed"],
                "floor": floor,
                "fightSeed": r["seed"],
                "winner": r["winner"],
                "actsA": r["acts"][0],
                "actsB": r["acts"][1],
            }
            if summary["repeated"]:
                assert r["panel"] and r["looks"]
                reruns.append(
                    {
                        **source,
                        "first": r["panel"][0][0],
                        "second": r["panel"][1][0],
                        "fewFirst": r["panel"][0][1],
                        "fewSecond": r["panel"][1][1],
                        "order": r["reversed"],
                        "biggest": r["hit"],
                        "names": " / ".join("+".join(t) for t in r["looks"]),
                        "pairs": " ".join(sorted(keys)),
                    }
                )
            if summary["million"] != int(bool(r["fight"])):
                raise ValueError("the extreme hit sample is incomplete")
            if r["fight"]:
                f = r["fight"]
                assert (f["winner"], f["biggest_hit"], f["seed"]) == (
                    r["winner"],
                    r["hit"],
                    r["seed"],
                )
                extremes.append(
                    {
                        **source,
                        **dominant(f),
                        **{k: summary[k] for k in ("oneOrLess", "repeated", "wide")},
                    }
                )
        climbs.update(present)
    assert n == 256 and counts["fights"] >= 1
    total = counts["fights"]
    check = {"starts": n, **counts}
    freq = {}
    for k in sorted(counts):
        if k != "fights":
            freq[k] = 100 * counts[k] / total
            freq[k + "Start"] = 100 * climbs[k] / n
    pair_rows = [
        {
            **info,
            "pair": k,
            **{z: pairs[z, k] for z in ("finished", "oneOrLess", "repeated", "wide")},
        }
        for k in sorted({key for _, key in pairs})
    ]
    return ({**info, **check}, {**info, **freq}, pair_rows, extremes, reruns)


def contrasts(fields):
    d = {(r["case"], r["block"]): r for r in fields}
    for metric in fields[0]:
        if metric in ("case", "block"):
            continue

        def at(case, i, metric=metric):
            group = COPIES if case == "copies" else [case]
            return fmean(d[k, i][metric] for k in group)

        for a, b in [
            ("current", ""),
            ("expanded", ""),
            ("copies", ""),
            ("expanded", "current"),
            ("expanded", "copies"),
        ]:
            yield {
                "case": a,
                "against": b,
                "metric": metric,
                **stats(at(a, i) - (at(b, i) if b else 0) for i in BATCHES),
            }


def summary(root, c):
    out = root / "responses"
    num, values, pairs, extremes, reruns = [], [], [], [], []
    for name, i in product(CASES, BATCHES):
        n, v, p, e, r = field(root, c[name], name, i)
        num.append(n)
        values.append(v)
        pairs.extend(p)
        extremes.extend(e)
        reruns.extend(r)
    save(out / "counts.csv", num)
    save(out / "fields.csv", values)
    save(out / "effects.csv", list(contrasts(values)))
    save(out / "pairs.csv", pairs)
    save(out / "hits.csv", extremes)
    save(out / "repeated.csv", reruns)
    keep(out / "source.json", read(root / "request.json"))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--compute", action="store_true")
    args = p.parse_args()
    if not __debug__:
        p.error("keep assertions enabled for replays")
    summary(args.out, prepare(args.out, CASES, args.jobs, args.compute))
