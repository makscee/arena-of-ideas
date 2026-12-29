"""What makes Any Death valuable? Independent notification controls on real teams.

All figures except raw counts are points per hundred fights or starts.
See DEATHS.md for strata, missing boards and interactions.
"""

import argparse
import json
import subprocess
import sys
from collections import Counter, defaultdict
from functools import lru_cache
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.components import save
from field import ROOT
from proposals import read
from shop_stats import stats
from shop_test import hashfile, stream

KERNEL = ROOT / "examples/death_sources"
SOURCES = ["ally", "enemy", "ownToken", "enemyToken"]
CHANGES = {
    "full": (15, 0),
    "original": (3, 0),
    "tokens": (15, 3),
    "ownWith": (15, 11),
    "enemyWith": (15, 7),
    "ownFirst": (7, 3),
    "enemyFirst": (11, 3),
}
CASES = {
    "Scavenger": "selection",
    "dragons": "selection",
    "health": "refinements",
    "bats": "refinements",
    "late": "refinements",
    "health7": "carry",
    "bats7": "carry",
    "late7": "carry",
    "half": "carry",
    "quarter": "refinements",
}


@lru_cache(maxsize=65536)
def decompose(wins):
    # For each of the 24 orders, add one notification source at a time.
    # A subset containing k of the three other sources comes before i in
    # k!(3-k)! permutations. Preserve negative contributions.
    w = [(wins >> i) & 1 for i in range(16)]
    weight = [6, 2, 2, 6]
    v = {}
    for name, (on, off) in CHANGES.items():
        g = w[on] - w[off]
        v[name] = g
        v[name + "Better"] = int(g > 0)
        v[name + "Worse"] = int(g < 0)
    v["interaction"] = v["ownWith"] - v["ownFirst"]
    assert v["interaction"] == v["enemyWith"] - v["enemyFirst"]
    v["live"] = w[15]
    for j, key in enumerate(SOURCES):
        bit = 1 << j
        v[key] = (
            sum((w[i | bit] - w[i]) * weight[i.bit_count()] for i in range(16) if not i & bit) / 24
        )
    assert abs(sum(v[k] for k in SOURCES) - v["full"]) < 1e-10
    return v


def validate(row, base, comp, per):
    games = row["fights"]
    assert row["seed"] == base["seed"] == comp["seed"]
    arm = comp.get("arms", {}).get("IgnoreSummonedDeaths")
    if not games:
        assert arm is None
        return
    assert len(games) == per == base["tests"] and row["a"] == comp["supply"]
    assert row["listens"] == comp["summon"] and arm is not None
    signals = Counter()
    for i, f in enumerate(games):
        assert f["enemy"] == i // 2 and f["seed"] == games[i // 2 * 2]["seed"] + (i % 2)
        assert 0 <= f["wins"] < 65536 and 0 <= f["draws"] < 65536 and not f["wins"] & f["draws"]
        v = decompose(f["wins"])
        signals["wins"] += v["live"]
        signals["draws"] += (f["draws"] >> 15) & 1
        signals["muted"] += (f["draws"] >> 3) & 1
        signals["fired"] += sum(f["fired"])
        signals["fromTokens"] += sum(f["fired"][2:])
        signals["own"] += sum(f["fired"][::2])
        signals[i % 2, "b"] += v["tokensBetter"]
        signals[i % 2, "w"] += v["tokensWorse"]
        if not (row["a"] or f["b"]):
            assert f["fired"][2:] == [0, 0]
            for outcome in ("wins", "draws"):
                # Every combination of impossible token signals is a placebo.
                n = f[outcome]
                assert n == (n & 15) * 0x1111
    assert signals["wins"] == base["wins"] and signals["draws"] == base["draws"]
    assert [signals[j, k] for j in (0, 1) for k in ("b", "w")] + [
        signals["draws"],
        signals["muted"],
    ] == arm
    assert all(
        signals[k] == comp["events"].get(obs, 0)
        for k, obs in [("fired", "deaths"), ("own", "ownDeath"), ("fromTokens", "tokenDeath")]
    )


def groups(source, f):
    yield "all"
    yield ("first" if f["seed"] % 2 == 0 else "second")
    yield ("ownSupply" if source["a"] else "noSupply")
    yield ("enemySupply" if f["b"] else "enemyBare")
    yield ("with" if source["a"] else "without") + ("VsWith" if f["b"] else "VsWithout")
    if not (source["a"] or source["listens"]):
        yield "noListen"
        if not f["b"]:
            yield "noListenVsBare"
            if not (source["revive"] or f["revive"]):
                yield "noReturnEither"


def aggregate(rows, per, examples):
    counts = defaultdict(Counter)
    boards = defaultdict(set)
    for row in rows:
        for f in row["fights"]:
            v = decompose(f["wins"]).copy()
            for j, k in enumerate(SOURCES):
                v[k + "Actions"] = f["fired"][j]
            v["otherAllyLost"] = f["drops"][1] - f["silent"][1]
            v["enemyLost"] = f["drops"][2] - f["silent"][2]
            v["tokensOtherLost"] = f["drops"][1] - f["withoutTokens"][1]
            v["tokensEnemyLost"] = f["drops"][2] - f["withoutTokens"][2]
            v["moreDroppedAllyAndLoss"] = int(v["tokensOtherLost"] > 0 and v["tokens"] < 0)
            v["n"] = 1
            for k in groups(row, f):
                boards[k].add(row["seed"])
                counts[k].update(v)
            for k, flag in (
                ("original", not row["a"] and not row["listens"] and not f["b"]),
                ("ownWith", row["a"]),
                ("enemyWith", f["b"]),
            ):
                if flag and v[k]:
                    key = (k, "gain" if v[k] > 0 else "loss")
                    bucket = examples[key]
                    if len(bucket) < 2 and row["seed"] not in [b["start"] for b in bucket]:
                        bucket.append(
                            {
                                "source": k,
                                "sign": key[1],
                                "start": row["seed"],
                                "team": row["team"],
                                "fight": f,
                            }
                        )
    for k, data in counts.items():
        n = data.pop("n")
        yield dict(
            group=k,
            starts=len(rows),
            boards=len(boards[k]),
            fights=n,
            **{name: 100 * x / n for name, x in data.items()},
            **{
                name + "PerStart": 100 * data[name] / (len(rows) * per)
                for name in (*CHANGES, *SOURCES)
            },
        )


def run(root, fields, case, block, out, mode):
    p = root / "pool" / case / str(block)
    info = read(p / "settings.json")
    lib = p / "library.json"
    assert info["sha"] == hashfile(lib)
    fixed = root / ("duels" if mode == "intake" else "compare") / case / str(block) / "fixed.jsonl"
    earlier = root / "diagnosis/raw" / case / f"{block}.jsonl"
    panel = fields / str(block) / "check.json"
    per = 2 * len(read(panel)["floors"][8])
    cache = out / "raw" / case / f"{block}.jsonl"
    cache.parent.mkdir(exist_ok=True, parents=True)
    tag = cache.with_suffix(".settings")
    seed = 9039999 + 137 * block
    inputs = [lib, panel, p / "sample.jsonl"]
    identity = [seed, *map(hashfile, [KERNEL, *inputs])]
    if not (tag.exists() and cache.exists() and read(tag) == identity):
        temp = cache.with_suffix(".part")
        tag.unlink(missing_ok=True)
        subprocess.run([KERNEL, *inputs, temp, str(seed)], check=True)
        temp.replace(cache)
        tag.write_text(json.dumps(identity))
    rows = list(stream(cache))
    assert len(rows) == info["runs"]
    for row, base, comp in zip(rows, stream(fixed), stream(earlier), strict=True):
        validate(row, base, comp, per)
    return rows, per


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("fields", type=Path)
    parser.add_argument("--intake", action="store_true")
    parser.add_argument("--blocks", nargs="+", type=int)
    parser.add_argument("--cases", nargs="+", choices=list(CASES))
    a = parser.parse_args()
    base = a.out / "intake" if a.intake else a.out
    out = base / "death-sources"
    cases = ["expanded"] if a.intake else a.cases or list(CASES)
    blocks = a.blocks or range(10 if a.intake else 3)
    records = []
    examples = defaultdict(list)
    for key in cases:
        for i in blocks:
            root = base if a.intake else base / CASES[key]
            rows, per = run(root, a.fields, key, i, out, "intake" if a.intake else "development")
            local = defaultdict(list)
            summary = list(aggregate(rows, per, local))
            records.extend(dict(case=key, block=i, **v) for v in summary)
            print(
                key,
                i,
                len(rows),
                "starts",
                sum(bool(v["fights"]) for v in rows),
                "carriers",
                flush=True,
            )
            for label, items in local.items():
                dest = examples[key, *label]
                dest.extend([dict(case=key, block=i, **r) for r in items[: 2 - len(dest)]])
    if not records:
        print("No player Any Death listeners in the checked battles.")
        return
    save(out / "fields.csv", records)
    (out / "examples.json").write_text(
        json.dumps([r for cases in examples.values() for r in cases], indent=2) + "\n"
    )
    results = []
    for case, group in dict.fromkeys((r["case"], r["group"]) for r in records):
        part = [r for r in records if r["case"] == case and r["group"] == group]
        for metric in part[0]:
            if metric in ("case", "block", "group", "starts", "boards", "fights"):
                continue
            data = {r["block"]: r[metric] for r in part}
            if metric.endswith("PerStart"):
                for i in blocks:
                    data.setdefault(i, 0)
            results.append(
                dict(
                    case=case,
                    group=group,
                    metric=metric,
                    boards=sum(r["boards"] for r in part),
                    fights=sum(r["fights"] for r in part),
                    **stats(data.values()),
                )
            )
    save(out / "effects.csv", results)


if __name__ == "__main__":
    main()
