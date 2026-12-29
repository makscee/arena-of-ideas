"""What does the team tell you beyond ordinary alternatives and upgrades?

One decision at a time. Fit only on development towers. Conditional regression
is a diagnostic, not a way to tune the proposed content or alter the bot.
"""

import argparse
import json
from collections import Counter, defaultdict
from itertools import combinations
from pathlib import Path
from statistics import fmean

from shop_features import observe, questions
from shop_pairs import save
from shop_results import measured
from shop_rules import freeze
from shop_stats import columns, stats
from shop_test import DEFAULT, hashfile

STEPS = ("name", "shop", "overlap", "links", "roster")
FOE = {"front", "enemy", "that-enemy", "other"}


def events(c, u):
    """Potential signals, not forecasts of hits. Follow the arrow to its team."""
    prior = []
    out = set()
    for n in u["nodes"]:
        parent = n["parent"]
        d = (
            c["triggers"][u["trigger"]]
            if parent < 0
            else c["abilities"][u["nodes"][parent]["ability"]]
        )
        side = d["sides"][n["dir"]]
        hostile = prior[parent] if side == "same" else side in FOE
        prior.append(hostile)
        k = n["ability"]
        if k in {"treant", "reanimate"} or k == "plague" and hostile:
            out.add("body")
        if k == "shield":
            out.add("foe-shield" if hostile else "shield")
        if k in ("vitality", "heal", "strength") and not hostile:
            out.add({"vitality": "hp", "heal": "mend", "strength": "power"}[k])
        # Reachability, including contingent effects. The paired fight test
        # separately checks which gain actually occurred and whom it woke.
        if k in ("blessing", "grow") and not hostile:
            out.update(("power", "hp"))
        if k == "siphon":
            out.add("hp")
            if hostile:
                out.add("damage")
        if k == "rob":
            out.update(("rob", "shield", "power", "hp"))
            if hostile:
                out.add("damage")
        if k == "thorns" and not hostile:
            out.add("damage")
        if k == "bone":
            out.update(("damage", "dies"))
        if k in ("shot", "split", "ricochet") and hostile:
            out.add("damage")
        if k in ("bomb", "plague") and hostile:
            out.add("foe-dies")
        for a in c["abilities"][k].get("acts", []):
            if a["verb"] in ("give", "givehalf", "adapt"):
                thing = a.get("thing")
                if not hostile or a.get("me") or thing == "body":
                    out.add(thing)
                elif thing == "shield":
                    out.add("foe-shield")
            if a["verb"] in ("hit", "lean", "late") and hostile:
                out.add("damage")
    return out


def listens(c, u):
    kind = u["trigger"]
    if h := c["triggers"][kind].get("hear"):
        if h["whose"] == "theirs" and h["on"] in ("hurt", "wound", "block"):
            return {"damage"}
        if h["whose"] != "theirs":
            return {h["on"]}
    return {
        "dealt": {"damage"},
        "ehurt": {"damage"},
        "edeath": {"damage", "foe-dies"},
        "asummon": {"body"},
        "adeath": {"dies"},
        "anydeath": {"dies", "foe-dies", "damage"},
        "arob": {"rob"},
        "ashield": {"shield"},
        "eshield": {"foe-shield"},
        "ahp": {"hp", "mend"},
        "apower": {"power"},
    }.get(kind, set())


def facts(c, r, slot):
    v = observe(r, slot)
    h = v["target"]["names"][0]
    target = r["offers"][slot]["unit"]
    team = r["team"]
    bench = list(filter(None, r["bench"]))
    held = team + bench
    a, t = target["nodes"][0]["ability"], target["trigger"]

    def colours(u):
        return {c["abilities"][n["ability"]]["colour"] for n in u["nodes"]}

    def fuse(p, q):
        return (
            p["battles"]
            and q["battles"]
            and len(p["nodes"]) + len(q["nodes"]) <= c["max_abilities"]
            and colours(p).isdisjoint(colours(q))
        )

    def stack(u):
        return any(n["ability"] == a for n in u["nodes"])

    eligible = [u for u in held if stack(u)]
    legal = r["gold"] >= c["stack"] and bool(eligible)
    x = [set() for _ in STEPS]

    def add(i, key):
        x[i].add(key)

    def cuts(i, key, value, limits):
        for limit in limits:
            if value >= limit:
                add(i, f"{key}>={limit}")

    add(0, "intercept")
    add(0, "which:" + h)
    if legal:
        add(0, "upgrade")
        add(0, "upgrade:" + h)
    for k in questions(c, v):
        scope = k.partition("|")[0]
        if scope in ("time", "space", "shop"):
            add(1, k)
        else:
            add(4, k)
    for other in v["others"]:
        add(1, "alternative:" + other["names"][0])
    cuts(1, "team", len(team), range(2, 6))
    cuts(1, "bench", len(bench), [1, 2])
    cuts(1, "levels", sum(n["level"] for u in team for n in u["nodes"]), [8, 14, 20, 28, 40])
    cuts(1, "fused", sum(len(u["nodes"]) > 1 for u in team), range(1, 5))
    cuts(1, "fusions", sum(bool(fuse(p, q)) for p, q in combinations(held, 2)), [1, 2, 4, 7])
    cuts(1, "stack targets", len(eligible), [1, 2, 3])
    cuts(1, "field stacks", sum(stack(u) for u in team), [1, 2])
    cuts(1, "trigger variety", len({u["trigger"] for u in team}), range(2, 6))
    for k, count in Counter(u["trigger"] for u in team).items():
        cuts(1, "triggers:" + k, count, [1, 2])
    for k in ("p", "hp"):
        cuts(1, "total " + k, sum(u[k] for u in team), [12, 20, 32, 45, 65, 90])
        cuts(1, "front " + k, team[0][k] if team else 0, [3, 6, 9, 13, 20, 30])
    for u in eligible:
        cuts(1, "upgrade size", len(u["nodes"]), [2, 3])
        cuts(1, "upgrade body", u["p"] + u["hp"], [10, 20, 30])
        cuts(
            1,
            "upgrade level",
            next(n["level"] for n in u["nodes"] if n["ability"] == a),
            [2, 4, 6, 9],
        )
    for label, check in [
        ("trigger", lambda u: u["trigger"] == t),
        ("ability", stack),
        ("name", lambda u: h in u["looks"]),
        ("colour", lambda u: not colours(u).isdisjoint(colours(target))),
    ]:
        cuts(2, "same " + label, sum(check(u) for u in held), [1, 2, 3])
    give, hear = events(c, target), listens(c, target)
    connects = Counter()
    for u in team:
        distinct = colours(target).isdisjoint(colours(u))
        sends, needs = events(c, u), listens(c, u)
        for direction, shared in [("in", sends & hear), ("out", give & needs)]:
            if shared:
                connects[direction] += 1
                if distinct:
                    connects["other " + direction] += 1
                for item in shared:
                    add(3, direction + ":" + item)
        # A sacrifice needs something expendable. Death itself is a separate signal.
        if ("body" in sends and a == "bone") or ("body" in give and "dies" in sends):
            add(3, "body for sacrifice")
        if ("body" in sends and t == "adeath") or ("body" in give and u["trigger"] == "adeath"):
            add(3, "body near death listener")
    for direction, n in connects.items():
        cuts(3, "links " + direction, n, [1, 2, 3])
    if connects["in"] and connects["out"]:
        add(3, "two-way")
    # Economic questions are shared and can affect each offer differently.
    for i in range(1, len(x)):
        for k in sorted(x[i]):
            x[i].add(h + "×" + k)
    return legal, [tuple(sorted(s)) for s in x]


def rows(root, study, blocks, path, with_free=False):
    c = json.loads(path.read_text())
    seen = set()
    for b in blocks:
        meta = json.loads((root / study / f"{b}.settings").read_text())
        if hashfile(path) != meta["content"]:
            raise ValueError("configuration mismatch")
        if with_free:
            from shop_free import unconditional

            free = unconditional(root, study, b)
        else:
            free = [None] * meta["n"]
        for r, y in zip(measured(root, study, b), free, strict=True):
            ident = r["hero"], r["run"]
            assert ident not in seen
            seen.add(ident)
            legal, x = facts(c, r["snap"]["run"], r["slot"])
            assert legal == ("stack" in r["data"])
            if y:
                assert all(y[k] == r[k] for k in ("hero", "index", "seed", "slot", "run"))
                r["data"]["free"] = y["grade"]
            yield {k: r[k] for k in ("hero", "block", "run", "index", "slot", "data")} | {
                "x": x,
                "legal": legal,
            }


def ridge(records, arm, step):
    """Sparse coordinate descent, fixed sweep count. Sorted keys give exact reproducibility."""
    ids = defaultdict(list)
    residual = []
    for r in records:
        if arm not in r["data"]:
            continue
        i = len(residual)
        residual.append(r["data"][arm]["three"] - r["data"]["pass"]["three"])
        for j, keys in enumerate(r["x"][: step + 1]):
            for k in keys:
                ids[f"{j}|{k}"].append(i)
    order = []
    coeff = {}
    for k, idx in sorted(ids.items()):
        prior = 0 if k == "0|intercept" else 24 if k.startswith("0|") else 96 if "×" in k else 64
        if not prior or len(idx) >= 15:
            order.append((k, idx, len(idx) + prior))
            coeff[k] = 0.0
    for _ in range(30):
        for k, idx, den in order:
            value = (sum(residual[i] for i in idx) + coeff[k] * len(idx)) / den
            shift = value - coeff[k]
            coeff[k] = value
            for i in idx:
                residual[i] -= shift
    return coeff


def scores(models, r):
    x = [f"{i}|{k}" for i, keys in enumerate(r["x"]) for k in keys]
    return {
        arm: sum(cf.get(k, 0.0) for k in x)
        for arm, cf in models.items()
        if arm != "stack" or r["legal"]
    }


def policy(models, r):
    pred = scores(models, r)
    return max(["pass", *pred], key=lambda a: pred.get(a, 0.0))


def compare(data, policy_names):
    records = []
    for key in ["name", "shop", "overlap", "links", "roster", "free"]:
        if key in policy_names:
            records.extend((key, baseline) for baseline in ("pass", "buy"))
    records.extend((x, y) for x, y in zip(STEPS[1:], STEPS[:-1], strict=True))
    records.extend([("roster", "name"), ("links", "name"), ("links", "shop")])
    if "free" in policy_names:
        records.extend((key, "free") for key in STEPS)
    for a, b in records:
        out = {"policy": a, "versus": b, "shops": len(data)}
        by = defaultdict(lambda: defaultdict(Counter))
        for r in data:
            x, y = r["pick"].get(a, a), r["pick"].get(b, b)
            d = r["data"]

            def replace(k, u, d=d):
                return d[u if k == "buy" else k]["three"]

            g = by[r["block"]][r["hero"]]
            g.update(
                n=1,
                different=int(x != y),
                recruit=int(x == "buy"),
                upgrade=int(x == "stack"),
                acts=int(x != "pass"),
                reverse=int(y == "buy"),
                score=d[x]["three"],
            )
            for m in ("three", "clear", "first", "later", "wins"):
                g[m] += d[x][m] - d[y][m]
            for z in ("blank", "matched"):
                g[z] += replace(x, z) - replace(y, z)
        means = []
        for cases in by.values():
            means.append(
                {
                    k: fmean(g[k] / g["n"] for g in cases.values())
                    for k in next(iter(cases.values()))
                }
            )
        for k in (
            "different",
            "recruit",
            "upgrade",
            "acts",
            "reverse",
            "score",
            "three",
            "clear",
            "first",
            "later",
            "wins",
            "blank",
            "matched",
        ):
            columns(out, k, stats(v[k] for v in means), more=(k == "three"))
        for k in ("blank", "matched"):
            columns(out, k + "Specific", stats(v["three"] - v[k] for v in means))
        yield out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("mode", choices=("learn", "test"))
    parser.add_argument("study")
    parser.add_argument("frozen", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--content", type=Path, default=DEFAULT)
    parser.add_argument("--free", action="store_true")
    parser.add_argument("--blocks", nargs="+", type=int)
    args = parser.parse_args()
    blocks = args.blocks or (list(range(4)) if args.mode == "learn" else list(range(4, 10)))
    source = hashfile(Path(__file__))
    config = hashfile(args.content)
    fields = set()
    for b in blocks:
        meta = json.loads((args.root / args.study / f"{b}.settings").read_text())
        if fields.intersection(meta["fields"]) or len(set(meta["fields"])) != 3:
            raise ValueError("repeated towers")
        fields.update(meta["fields"])
    if args.mode == "learn":
        data = list(rows(args.root, args.study, blocks, args.content))
        models = {
            name: {a: ridge(data, a, i) for a in ("buy", "stack")} for i, name in enumerate(STEPS)
        }
        freeze(
            args.frozen,
            {
                "profile": source,
                "config": config,
                "fields": sorted(fields),
                "dev": blocks,
                "models": models,
            },
        )
        return
    frozen = json.loads(args.frozen.read_text())
    assert frozen["profile"] == source and frozen["config"] == config
    if fields.intersection(frozen["fields"]) or set(blocks) & set(frozen["dev"]):
        raise ValueError("never test on development fields")
    if args.out is None:
        parser.error("test mode requires --out")
    data = list(rows(args.root, args.study, blocks, args.content, args.free))
    for r in data:
        r["pick"] = {k: policy(m, r) for k, m in frozen["models"].items()}
    keys = [*STEPS, *(["free"] if args.free else [])]
    save(args.out, list(compare(data, keys)))


if __name__ == "__main__":
    main()
