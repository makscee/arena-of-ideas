"""Count independent fields, preserve misses, and report paired decisions separately."""

from collections import Counter, defaultdict
from statistics import mean, median, stdev
import argparse
import json
from study import ROOT, ROUNDS, FAMILIES, load, save


def interval(xs):
    n = len(xs)
    delta = {4: 3.182, 6: 2.571}[n] * stdev(xs) / n**0.5
    return [round(mean(xs) - delta, 2), round(mean(xs) + delta, 2)]


def assess(out):
    data = load(out / "report.json")
    fields, means = data["fields"], data["means"]
    base, count, n, policies = ROUNDS[out.name]
    detail = {}
    for name, value in means.items():
        if name not in fields[0]:
            continue
        xs = [f[name] for f in fields]
        detail[name] = dict(mean=value, interval=interval(xs), by_field=xs)
        if name in policies.split(","):
            detail[name]["wins"] = sum(round(r * 0.01 * n) for r in xs)
            detail[name]["leads10"] = sum(
                x - f["rollout"] > 10 for x, f in zip(xs, fields)
            )
    thresholds = {
        "rollout": (30, 50),
        "simple_floor": (4, 6),
        "careful_floor": (7, 9),
        "wake4": (25, 100),
        "wake5": (75, 100),
        "turns": (2, 6),
        "spent": (10, 40),
        "top": (0, 35),
        "used": (90, 90),
    }
    for family in FAMILIES.split(","):
        thresholds[family] = (25, 60)
    failures = [k for k, (lo, hi) in thresholds.items() if not lo <= means[k] <= hi]
    for k, lim in [("fast", 5), ("draw", 3)]:
        if means[k] >= lim:
            failures.append(k)
    for k in policies.split(","):
        if means[k] > 60 or detail[k]["leads10"] >= 4:
            failures.append(k + " dominance")
    for k in ["giant", "stats", "no_fuse", "no_stack"]:
        if k in means and means[k] >= means["rollout"]:
            failures.append(k + " viable")
    plays = Counter()
    peak = {}
    hits = defaultdict(list)
    top = Counter()
    order = 0
    fp = load(out.parent / "check.json")["fingerprint"]
    for i in range(count):
        results = defaultdict(dict)
        with (out / str(i) / "runs.jsonl").open() as f:
            for line in f:
                r = json.loads(line)
                assert r["fingerprint"] == fp and r["field"] == base + i
                p = r["policy"]
                results[p][r["index"]] = int(r["won"])
                if p != "rollout":
                    continue
                if r["won"]:
                    top.update(set(r["floors"][-1]["active"]))
                last = r["floors"][-1]
                if r["floor"] == 10 and last["biggest_hit"] > peak.get("peak", -1):
                    peak = {
                        k: r[k]
                        for k in (
                            "rules_version",
                            "fingerprint",
                            "field",
                            "index",
                            "seed",
                            "policy",
                            "team",
                        )
                    }
                    peak.update(
                        peak=last["biggest_hit"],
                        combat_seed=last["seed"],
                        opponent=r["opponents"][9],
                        result=last["result"],
                    )
                for fight in r["floors"]:
                    plays["fights"] += 1
                    if fight["result"] == "draw":
                        plays["draws"] += 1
                    hits[fight["floor"]].append(fight["biggest_hit"])
        assert all(len(results[p]) == n for p in policies.split(","))
        order += int(
            sum(results["simple"].values())
            < sum(results["careful"].values())
            < sum(results["rollout"].values())
        )
        for p in results:
            gap = mean(results[p][j] - results["rollout"][j] for j in range(n)) * 100
            detail[p].setdefault("gap", []).append(round(gap, 3))
    assert top == Counter(data["winning"])
    save(out / "peak.json", peak)
    for k, item in detail.items():
        if "gap" in item:
            item["gap95"] = interval(item["gap"])
    peaks = {
        k: dict(
            n=len(v),
            median=median(v),
            max=max(v),
            hundreds=sum(x >= 100 for x in v),
            thousands=sum(x >= 1000 for x in v),
        )
        for k, v in sorted(hits.items())
    }
    result = dict(
        fingerprint=fp,
        starts_per_policy=n * count,
        policy_count=len(policies.split(",")),
        ordered_fields=order,
        failures=failures,
        detail=detail,
        winning=top.most_common(),
        pooled=plays,
        peaks=peaks,
    )
    save(out / "outcomes.json", result)
    print(fp, "misses", failures, "order", order, "peak", peaks[10])


def pairs(out):
    build = Counter()
    verified = Counter()
    moves = defaultdict(list)
    shares = []
    wins = []
    fp = load(out.parent / "check.json")["fingerprint"]
    for i in range(ROUNDS[out.name][1]):
        d = load(out / str(i) / "pairs.json")
        assert d["starts"] == 64 and d["fingerprint"] == fp
        b = d["building"]
        build.update({k: v for k, v in b.items() if type(v) == int})
        v = b["sensible"]
        verified.update({k: x for k, x in v.items() if type(x) == int})
        shares.append(100 * v["swing10"] / b["fused_units"])
        for k, r in d["actions"].items():
            m = r["best_share_pct"]
            moves[k].append((m["mean_pp"], m["n"]))
    rates = {
        k: round(sum(x * n for x, n in v) / sum(n for _, n in v), 3)
        for k, v in moves.items()
    }
    for k, v in rates.items():
        if k != "pass" and v < 10:
            wins.append(k)
    fraction = lambda key: round(key * 100 / build["fused_units"], 3)
    sensible = fraction(verified["swing10"])
    if sensible < 50:
        wins.append("sensible")
    data = dict(
        fingerprint=fp,
        failures=wins,
        actions=rates,
        building=build,
        verified=verified,
        sensible=sensible,
        sensible_fields=shares,
        sensible_interval=interval(shares),
        unrestricted=fraction(build["swing10"]),
        aligned=fraction(build["aligned_swing10"]),
        aligned_verified=fraction(build["aligned_verified_swing10"]),
    )
    save(out / "edits.json", data)
    print(rates, "verified", sensible, "misses", wins)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("pool")
    p.add_argument("phase", choices=["dev", "confirm", "reserve"])
    p.add_argument("--pairs", action="store_true")
    a = p.parse_args()
    directory = ROOT / a.pool / a.phase
    assess(directory)
    if a.pairs:
        pairs(directory)
