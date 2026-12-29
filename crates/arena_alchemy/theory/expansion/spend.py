"""Which of two offers should I take with my last three gold? See SPEND.md."""

import argparse
import subprocess
import sys
import time
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import shop_context
import shop_features
from proposals import keep, read
from shop_pairs import save
from shop_stats import stats
from shop_test import CHOICE, DEFAULT, hashfile, stream

TRAIN = range(4)
TEST = range(4, 10)
SHOPPERS = ("ordinary", "neutral")
POLICIES = {"name": 0, "overlap": 2, "team": 3}
ARMS = ("buy", "blank", "hold", "holdBlank")


class Study:
    def __init__(self, original, out, case):
        old = case == "current"
        self.path = DEFAULT if old else out / "intake/trial.json"
        self.root = original if old else out / "intake/proposal"
        self.dest = out / "spend" / case
        self.frozen = self.dest / "frozen.json"
        self.content = read(self.path)
        self.sha = hashfile(self.path)
        self.new = {h["name"] for h in self.content["heroes"]} - {
            h["name"] for h in read(DEFAULT)["heroes"]
        }

    def plan(self, shopper, i):
        base = self.root / "fields" / str(i)
        panels = [base / f"{k}.json" for k in ("practice", "test", "check")]
        snap = self.root / shopper / f"{i}.jsonl"
        neutral = shopper == "neutral"
        info = read(snap.with_suffix(".settings"))
        if (
            info["quick"]
            or info["n"] != 480
            or info["neutral"] != neutral
            or info["practice"] != hashfile(panels[0])
            or info["config"] != self.sha
        ):
            raise ValueError(f"{snap} requires the original full 480 climbs")
        for p in panels:
            cfg = read(p.with_suffix(".settings"))
            if cfg["config"] != self.sha or cfg["scale"] != 0.5 or cfg["keep"] != 48:
                raise ValueError(f"{p} incompatible")
        seed = 351917048 + i * 100000 + (2000000 if neutral else 0)
        files = [self.path, *panels, snap]
        meta = {"climbs": info, "files": [hashfile(x) for x in [CHOICE, *files]], "seed": seed}
        return files, meta, self.dest / "raw" / shopper / f"{i}.jsonl"

    def replay(self, shopper, i, compute=False):
        files, meta, path = self.plan(shopper, i)
        stamp = path.with_suffix(".settings")
        if not path.exists() or not stamp.exists():
            if not compute:
                raise ValueError(f"missing field {path}")
            if i >= 4 and not self.frozen.exists():
                raise ValueError("learn and freeze before testing")
            start = time.monotonic()
            path.parent.mkdir(parents=True, exist_ok=True)
            tmp = path.with_suffix(".part")
            subprocess.run([CHOICE, "spend", *files, tmp, str(meta["seed"]), "1"], check=True)
            checked(list(stream(tmp)), meta)
            keep(stamp, meta)
            tmp.replace(path)
            print(shopper, i, path.name, round(time.monotonic() - start, 1), flush=True)
        if read(stamp) != meta:
            raise ValueError(f"changed inputs at {path}")
        data = checked(list(stream(path)), meta)
        return [s["shop"] for s in data if s["shop"]], meta["files"][2:5]


def checked(data, meta):
    n = meta["climbs"]["n"]
    if len(data) != n:
        raise ValueError("some starting climbs are missing")
    for j, d in enumerate(data):
        if d["seed"] != meta["climbs"]["seed"] + j:
            raise ValueError("run mismatch")
        if not d["shop"]:
            continue
        row = d["shop"]
        r = row["run"]
        if row["draw"] != meta["seed"] + j or r["seed"] != d["seed"]:
            raise ValueError("draw mismatch")
        if (
            r["gold"] not in (3, 4)
            or r["floor"] not in (5, 6)
            or r["fusion"]
            or r["opponent"]["team"]
        ):
            raise ValueError("ineligible row")
        if len(set(row["names"])) != 2 or len(row["replays"]) != 2:
            raise ValueError("incomplete pair")
    return data


def features(content, row):
    run = row["run"]
    # Nothing here can see the shopper, previous plan, continuations,
    # original state of the random generator or any private opponent.
    view = {k: run[k] for k in ("floor", "gold", "lives", "team", "bench", "offers")}
    columns = []
    linked = []
    for slot, h in zip(row["slots"], row["names"], strict=True):
        if view["offers"][slot]["unit"]["looks"] != [h]:
            raise ValueError("names do not match the offers")
        legal, x = shop_context.facts(content, view, slot)
        if legal:
            raise ValueError("a direct stack was available")
        cols = {f"{k}|{v}" for k, group in enumerate(x[:4]) for v in group}
        columns.append(cols)
        linked.append(bool({"links other in>=1", "links other out>=1"}.intersection(x[3])))
    left, right = columns
    diff = {k: 1 if k in left else -1 for k in sorted(left ^ right)}
    return diff, linked


def rate(turns):
    if not 1 <= len(turns) <= 3:
        raise ValueError("expected at most three floors")
    value = 0
    for t in turns:
        n = t["score"]["n"]
        win = t["score"]["wins"]
        if not 0 <= win <= n or n <= 0:
            raise ValueError("invalid combat count")
        value += win / n
    return value / 3


def advantages(row):
    # Return the left advantage for each arm, averaged over fresh continuations.
    edges = defaultdict(list)
    for rep in row["replays"]:
        if len(rep) != 2:
            raise ValueError("incomplete replay")
        for arm, left, right in zip(ARMS, *rep, strict=True):
            for name, turns in zip(row["names"], (left, right), strict=True):
                if turns[0]["buys"][0] != name:
                    raise ValueError("wrong recruit")
                if arm in ("blank", "holdBlank") and any(t["work"] for t in turns):
                    raise ValueError("a muted action worked")
                if arm in ("hold", "holdBlank") and not turns[0]["field"]:
                    raise ValueError("lost the protected purchase")
            edges[arm].append(rate(left) - rate(right))
    return {k: fmean(v) for k, v in edges.items()}


def ridge(records, step):
    index = defaultdict(list)
    residual = []
    for i, (diff, y) in enumerate(records):
        residual.append(y)
        for k, sign in diff.items():
            if int(k.split("|")[0]) <= step:
                index[k].append((i, sign))
    terms = []
    beta = {}
    for k, j in sorted(index.items()):
        if len(j) < 15:
            continue
        prior = 24 if k.startswith("0|") else 96 if "×" in k else 64
        terms.append((k, j, len(j) + prior))
        beta[k] = 0.0
    for _ in range(30):
        for k, j, den in terms:
            new = (sum(s * residual[i] for i, s in j) + beta[k] * len(j)) / den
            shift = new - beta[k]
            beta[k] = new
            for i, s in j:
                residual[i] -= s * shift
    return beta


def predict(diff, linked, models):
    out = {
        name: int(sum(diff[k] * weights.get(k, 0) for k in sorted(diff)) < 0)
        for name, weights in models.items()
    }
    out["link"] = int(linked[1]) if linked[0] != linked[1] else out["name"]
    return out


def versions(study):
    return [
        study.sha,
        *[
            hashfile(Path(p))
            for p in (shop_context.__file__, shop_features.__file__, __file__, CHOICE)
        ],
    ]


def learn(study):
    train = []
    panels = set()
    for block in TRAIN:
        rows, check = study.replay("ordinary", block)
        if panels.intersection(check) or len(set(check)) != 3:
            raise ValueError("duplicate training panel")
        panels.update(check)
        train.extend((features(study.content, r)[0], advantages(r)["buy"]) for r in rows)
    if not train:
        raise ValueError("no training shops")
    weights = {name: ridge(train, step) for name, step in POLICIES.items()}
    keep(
        study.frozen,
        {
            "inputs": versions(study),
            "train": list(TRAIN),
            "n": len(train),
            "panels": sorted(panels),
            "models": weights,
        },
    )
    print("locked", len(train), "shops", {k: len(v) for k, v in weights.items()})


def compare(picks, gap, method, baseline):
    # P(left) for a fixed decision or the exact expectation of a coin toss.
    def left(k):
        return 0.5 if k == "coin" else 1 - picks[k]

    sign = left(method) - left(baseline)
    delta = {k: 100 * sign * v for k, v in gap.items()}
    return {
        **delta,
        "diff": 100 * abs(sign),
        "identity": delta["buy"] - delta["blank"],
        "holdIdentity": delta["hold"] - delta["holdBlank"],
    }


def field(study, data, frozen, shopper, i):
    analyzed = []
    examples = {}
    for row in data:
        x, links = features(study.content, row)
        picks = predict(x, links, frozen["models"])
        count = sum(n in study.new for n in row["names"])
        gap = advantages(row)
        analyzed.append((picks, gap, count))
        for method in ("team", "link"):
            if picks[method] != picks["name"] and method not in examples:
                # Selection is by row order and policy disagreement, never victory.
                r = row["run"]
                show = {k: r[k] for k in ("floor", "gold", "lives", "team", "bench", "offers")}
                examples[method] = {
                    "before": show,
                    "names": row["names"],
                    "slots": row["slots"],
                    "picks": picks,
                    "seed": r["seed"],
                    "links": links,
                    "gap": gap,
                }
    findings = []
    for scope in ["all", "oneAdded"] if study.new else ["all"]:
        selected = [(p, g) for p, g, n in analyzed if scope == "all" or n == 1]
        for method, baseline in [
            ("team", "name"),
            ("link", "name"),
            ("team", "overlap"),
            ("name", "coin"),
            ("link", "coin"),
            ("team", "coin"),
        ]:
            effects = [compare(p, g, method, baseline) for p, g in selected]
            active = [e for e in effects if e["diff"] > 0]
            vals = {k: fmean(e[k] for e in effects) for k in effects[0]} if effects else {}
            findings.append(
                {
                    "shopper": shopper,
                    "block": i,
                    "scope": scope,
                    "method": method,
                    "baseline": baseline,
                    "shops": len(effects),
                    "changed": len(active) if baseline != "coin" else None,
                    "access": 100 * len(effects) / 480,
                    **vals,
                    "whenChanged": fmean(e["buy"] for e in active)
                    if active and baseline != "coin"
                    else None,
                }
            )
    return findings, examples


def aggregate(rows):
    by = defaultdict(list)
    for r in rows:
        by[tuple(r[k] for k in ("shopper", "scope", "method", "baseline"))].append(r)
    out = []
    for (shopper, scope, method, baseline), values in by.items():
        if sorted(v["block"] for v in values) != list(TEST):
            raise ValueError("missing or duplicate test block")
        q = {
            "shopper": shopper,
            "scope": scope,
            "method": method,
            "baseline": baseline,
            "shops": sum(v["shops"] for v in values),
            "changed": sum(v["changed"] for v in values) if baseline != "coin" else None,
        }
        for k in (
            "access",
            "buy",
            "blank",
            "hold",
            "holdBlank",
            "identity",
            "holdIdentity",
            "diff",
            "whenChanged",
        ):
            if baseline == "coin" and k in ("diff", "whenChanged"):
                continue
            summary = stats([v[k] for v in values if v.get(k) is not None])
            q[k] = summary["mean"]
            for field, suffix in (
                ("lo", "Lo"),
                ("hi", "Hi"),
                ("positive", "Above"),
                ("n", "N"),
                ("p", "P"),
            ):
                q[k + suffix] = summary[field]
        out.append(q)
    return out


def screen(data):
    for method in ("link", "team"):
        main = [
            v
            for v in data
            if v["scope"] == "all" and v["method"] == method and v["baseline"] == "name"
        ]
        if sorted(v["shopper"] for v in main) != sorted(SHOPPERS):
            raise ValueError("missing primary shopper")
        p = max(
            v[k + "P"] if v[k + "N"] == len(TEST) else 1.0
            for v in main
            for k in ("buy", "identity")
        )
        yield {"method": method, "weakestP": p, "threshold": 0.0125, "confirmed": int(p <= 0.0125)}


def score(study):
    frozen = read(study.frozen)
    if versions(study) != frozen["inputs"] or frozen["train"] != list(TRAIN):
        raise ValueError("training methods changed")
    result = []
    examples = {}
    for shopper in SHOPPERS:
        panels = set(frozen["panels"])
        for i in TEST:
            data, control = study.replay(shopper, i)
            if panels.intersection(control) or len(set(control)) != 3:
                raise ValueError("leaked scoring panel")
            panels.update(control)
            findings, stories = field(study, data, frozen, shopper, i)
            result.extend(findings)
            examples[f"{shopper}-{i}"] = stories
    agg = aggregate(result)
    save(study.dest / "fields.csv", result)
    save(study.dest / "effects.csv", agg)
    save(study.dest / "screen.csv", list(screen(agg)))
    keep(study.dest / "examples.json", examples)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("case", choices=("current", "expanded"))
    parser.add_argument("stage", choices=("train", "learn", "test", "score"))
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--shoppers", nargs="+", choices=SHOPPERS, default=list(SHOPPERS))
    a = parser.parse_args()
    obj = Study(a.original, a.out, a.case)
    if a.stage in ("train", "test"):
        if len(set(a.shoppers)) != len(a.shoppers):
            raise ValueError("duplicate shopper")
        tasks = (
            [("ordinary", i) for i in TRAIN]
            if a.stage == "train"
            else list(product(a.shoppers, TEST))
        )

        def task(pair):
            obj.replay(*pair, compute=True)

        with ThreadPoolExecutor(a.jobs) as ex:
            list(ex.map(task, tasks))
    elif a.stage == "learn":
        learn(obj)
    else:
        score(obj)


if __name__ == "__main__":
    main()
