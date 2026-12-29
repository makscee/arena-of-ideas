"""Portable examples of real decisions with new, paired hidden continuations.

Sampling sees only initial rows. Show what happened on the first new draw.
Never search for a fight that changes the winner. The estimate for that
one shop is the average across the stated number of continuations.
"""

import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path
from statistics import fmean

from shop_features import observe, questions
from shop_results import grade
from shop_rules import take
from shop_test import CHOICE, DEFAULT, cached, hashfile, stream, write_data


def compact(u):
    return {
        "names": u["looks"],
        "stats": [u["p"], u["hp"]],
        "trigger": u["trigger"],
        "fought": u["battles"] > 0,
        "nodes": [{k: n[k] for k in ("ability", "level", "dir", "parent")} for n in u["nodes"]],
    }


def visible(r):
    return {
        "floor": r["floor"],
        "gold": r["gold"],
        "lives": r["lives"],
        "team": list(map(compact, r["team"])),
        "bench": [compact(u) if u else None for u in r["bench"]],
        "offers": [
            {**compact(o["unit"]), "frozen": o["frozen"]} if o else None for o in r["offers"]
        ],
    }


def opportunities(rows, jobs, c, rules, only, per, seed, blocks_before=None, partner=None):
    counts = Counter()
    for j in jobs:
        s = rows[j["index"]]["run"]
        slot = j["slot"]
        h = s["offers"][slot]["unit"]["looks"][0]
        if only and h not in only:
            continue
        category = "example"
        if h in rules:
            features = questions(c, observe(s, slot))
            category = "recruit" if take({"features": features}, rules[h]) else "pass"
        if partner:
            prefix = "with " if any(partner in u["looks"] for u in s["team"]) else "without "
            category = prefix + partner
        key = h, category
        counts[key] += 1
        if counts[key] > per or (blocks_before is not None and blocks_before[key] >= per):
            continue
        if blocks_before is not None:
            blocks_before[key] += 1
        word = f"{seed}:{s['seed']}:{s['floor']}:{slot}:{h}"
        draw = int(hashlib.sha256(word.encode()).hexdigest()[:8], 16)
        yield category, {**j, "arms": ["buy", "pass", "stack"], "seed": draw}


def excerpt(story, key):
    f = story["fight"]
    event_list = f["events"]
    actors = {u["id"]: u for u in f["units"]}

    def own(e):
        u = actors.get(e.get("unit"))
        return (
            u
            and e.get("unit", "").startswith("A")
            and e["type"] == "node"
            and u["nodes"][e["node"]]["key"] == key
            and not e.get("fizzle")
        )

    focus = next((x for x in event_list if own(x)), None)
    events = []
    if focus:
        orig = focus
        # Walk the cause chain from a real effect, including the supplying ally.
        while True:
            if orig["type"] in ("trigger", "node", "strike", "death"):
                events.append(orig)
            if orig.get("cause") is None or len(events) >= 6:
                break
            nxt = event_list[orig["cause"]]
            assert nxt["i"] == orig["cause"] and nxt["i"] < orig["i"]
            orig = nxt
        events.reverse()
        follow = next(
            (
                e
                for e in event_list[focus["i"] + 1 :]
                if e.get("cause") == focus["i"]
                and e["type"] == "trigger"
                and e["unit"].startswith("A")
            ),
            None,
        )
        if follow:
            events.append(follow)
            act = next(
                (
                    e
                    for e in event_list[follow["i"] + 1 :]
                    if e.get("cause") == follow["i"] and e["type"] == "node"
                ),
                None,
            )
            if act:
                events.append(act)

    def clean(e):
        return {k: v for k, v in e.items() if k not in ("after", "queue", "hits")}

    return {
        "floor": story["floor"],
        "winner": f["winner"],
        "seed": story["seed"],
        "units": {k: u["looks"] for k, u in actors.items()},
        "chain": list(map(clean, events)),
        "triggers": f["triggers_per_turn"][:4],
    }


def shopping(before, actions, buys, final, size=5):
    """Translate the action list and verify it against the recorded first team."""
    team = [name(u) for u in before["team"]]
    bench = [name(u) if u else None for u in before["bench"]]
    purchases = iter(buys)

    def get(i):
        return team[i] if i < 100 else bench[i - 100]

    def put(i, x):
        if i < 100:
            team[i] = x
        else:
            bench[i - 100] = x

    def insert(i, x):
        if i < 100:
            team.insert(i, x)
        else:
            assert get(i) is None
            put(i, x)

    def lift(i):
        if i < 100:
            return team.pop(i)
        x = get(i)
        put(i, None)
        return x

    def place(i):
        return f"bench {i - 99}" if i >= 100 else f"position {i + 1}"

    lines = []
    for action in actions:
        k, v = (action, {}) if isinstance(action, str) else next(iter(action.items()))
        if k == "Buy":
            h = next(purchases).replace("_", " ")
            lines.append(f"Buy {h} for {place(v['place'])}")
            insert(v["place"], h)
        elif k == "BuyAndStack":
            h = next(purchases).replace("_", " ")
            lines.append(f"Stack {h} on {get(v['into'])}")
        elif k == "Sell":
            lines.append(f"Sell {lift(v['unit'])}")
        elif k in ("Stack", "Fuse"):
            a, b = v["from"], v["into"]
            body, target = get(a), get(b)
            if k == "Fuse":
                put(b, target + "+" + body)
                lines.append(f"Fuse {body} with {target}")
            else:
                lines.append(f"Stack {body} on {target}")
            lift(a)
        elif k == "Reorder":
            a, b = v["from"], v["to"]
            if a < 100 and b < 100 or b >= 100 and get(b) is None or b < 100 and len(team) < size:
                h = lift(a)
                insert(b, h)
                lines.append(f"Move {h} to {place(b)}")
            else:
                left, right = get(a), get(b)
                put(b, left)
                put(a, right)
                lines.append(f"Swap {left} and {right}")
        elif k == "MoveAbility":
            lines.append(f"Move an ability on {get(v['unit'])}")
        elif k == "Freeze":
            lines.append(f"Freeze offer {v['offer'] + 1}")
        elif k in ("Reroll", "SwapTrigger", "Seal"):
            lines.append(
                {
                    "Reroll": "Reroll",
                    "SwapTrigger": "Keep the other trigger",
                    "Seal": "Seal fusion",
                }[k]
            )
        else:
            assert k == "StartFight", k
    assert next(purchases, None) is None
    assert team == [name(u) for u in final], (team, [name(u) for u in final])
    return lines


def condense(r, trace, rep):
    assert all(trace[k] == rep[k] for k in ("index", "slot", "run", "seed", "hero", "floor"))
    assert trace["futures"][0]["draw"] == rep["futures"][0]["draw"]
    offered = r["offers"][trace["slot"]]["unit"]
    key = offered["id"]
    assert key == offered["nodes"][0]["key"]
    entry = {
        "before": visible(r),
        "hero": trace["hero"],
        "slot": trace["slot"],
        "index": trace["index"],
        "run": trace["run"],
        "seed": trace["seed"],
        "reps": len(rep["futures"]),
        "arms": {},
    }
    first = trace["futures"][0]["arms"][0]["stories"]
    for path in trace["futures"][0]["arms"]:
        arm = path["arm"]
        for a, b in zip(first, path["stories"]):
            assert (a["enemy"], a["seed"], a["floor"]) == (b["enemy"], b["seed"], b["floor"])
        branches = [next(a for a in ft["arms"] if a["arm"] == arm) for ft in rep["futures"]]
        assert path["turns"] == branches[0]["turns"]
        scores = list(map(grade, branches))
        obs = path["stories"][0]
        fights = [excerpt(s, key if arm == "buy" else None) for s in path["stories"][:3]]
        entry["arms"][arm] = {
            "firstBuys": path["turns"][0]["buys"],
            "actions": obs["actions"],
            "firstTeam": list(map(compact, obs["team"])),
            "score": [[t["score"]["wins"], t["score"]["n"]] for t in path["turns"][:3]],
            "actual": [t["win"] for t in path["turns"][:3]],
            "battle": next((v for v in fights if v["chain"]), fights[0]),
            **{
                metric: round(100 * fmean(s[metric] for s in scores), 3)
                for metric in (
                    "first",
                    "later",
                    "three",
                    "clear",
                    "wins",
                    "together",
                    "field",
                    "active",
                    "work",
                )
            },
        }
    for a in entry["arms"].values():
        a["moves"] = shopping(entry["before"], a["actions"], a["firstBuys"], a["firstTeam"])
    return entry


def name(x):
    return "+".join(t.replace("_", " ") for t in x["names"])


def roster(team):
    return ", ".join(name(u) for u in team if u) or "empty"


def hook(c, battle):
    def who(k):
        return "+".join(battle["units"].get(k, [k])).replace("_", " ")

    snippets = []
    for e in battle["chain"]:
        label = who(e["unit"]) if "unit" in e else "unit"
        if e["type"] == "node":
            ability = c["abilities"][e["ability"]]["name"]
            v = str(e["a"]) if e.get("c", 1) == 1 else f"{e['a']} × {e['c']}"
            targets = ", ".join(who(t["unit"]) for t in e.get("targets", []))
            snippets.append(f"{label} uses {ability} ({v})" + (f" on {targets}" if targets else ""))
        elif e["type"] == "trigger":
            title = c["triggers"][e["trigger"]]["name"]
            snippets.append(f"{label} hears {title} ({e['a']})")
        elif e["type"] == "strike":
            snippets.append(f"{label} strikes {who(e['target'])} for {e['a']}")
    return " → ".join(snippets)


def prose(c, items):
    yield "# Example shops"
    yield (
        "The examples are the first randomly sampled rows satisfying each visible condition. "
        "Each row is one decision. The table averages equal numbers of hidden continuations. "
        "The named opening purchases and battle are from the first draw. They can diverge from the average."
    )
    for r in items:
        s = r["before"]
        hero = r["hero"].replace("_", " ")
        suffix = r["side"] if r["side"] not in ("pass", "recruit") else "rule says " + r["side"]
        yield f"## {hero} · floor {s['floor']} · {suffix}"
        yield f"{s['gold']} gold, {s['lives']} lives. Fielded team ({roster(s['team'])}). Bench ({roster(s['bench'])})."
        offers = ", ".join(
            (f"**{name(u)}**" if i == r["slot"] else name(u)) + (" (frozen)" if u["frozen"] else "")
            for i, u in enumerate(s["offers"])
            if u
        )
        yield f"The shop offered {offers}. The next enemy was hidden."
        table = [
            "| First choice | This fight | Three fights | Finish tower | First draw actions |",
            "|---|---:|---:|---:|---|",
        ]
        for k, v in r["arms"].items():
            label = {"buy": "Recruit", "pass": "Pass", "stack": "Upgrade"}[k]
            bought = " → ".join(v["moves"]) or "none"
            table.append(
                f"| {label} | {v['first']:.1f}% | {v['three']:.1f}% | {v['clear']:.1f}% | {bought} |"
            )
        yield "\n".join(table)
        a = r["arms"]["buy"]
        b = a["battle"]
        chain = hook(c, b)
        yield f"First fight after recruiting ({roster(a['firstTeam'])})."
        if chain:
            yield f"Floor {b['floor']}, turn {b['chain'][-1]['turn']}. {chain}."
        else:
            yield "The purchased node produced no visible action in the first three fights of this draw."
        yield (
            f"{r['reps']} continuations of one shop. Field {r['block']}, initial run {r['run']}, "
            f"slot {r['slot'] + 1}, hidden stream {r['seed']}."
        )


def collect(a):
    config = json.loads(a.content.read_text())
    rules = json.loads(a.rules.read_text())["rules"] if a.rules else {}
    used = Counter()
    out = []
    a.out.mkdir(parents=True, exist_ok=True)
    for i in a.blocks:
        parent = a.root / a.study / f"{i}.jsonl"
        spec = json.loads(parent.with_suffix(".settings").read_text())
        source = a.root / ("neutral" if spec["neutral"] else "ordinary") / parent.name
        fields = [a.root / "fields" / str(i) / (k + ".json") for k in ("practice", "test", "check")]
        assert (
            spec["protocol"] == 3
            and hashfile(a.content) == spec["content"]
            and hashfile(source) == spec["snap"]
        )
        jobs = parent.with_suffix(".jobs")
        assert hashfile(jobs) == spec["jobs"] and list(map(hashfile, fields)) == spec["fields"]
        rows = list(stream(source))
        sample = list(
            opportunities(
                rows, stream(jobs), config, rules, a.only, a.count, a.seed, used, a.partner
            )
        )
        if not sample:
            continue
        files = []
        for prefix, print_log, reps in [("mean", False, a.reps), ("first", True, 1)]:
            work = a.out / f"{prefix}-{i}.jobs"
            write_data(work, ({**j, "reps": reps, "story": print_log} for _, j in sample))
            path = work.with_suffix(".jsonl")
            cached(
                path,
                {"prior": spec, "job": hashfile(work), "exe": hashfile(CHOICE)},
                [CHOICE, "branch", a.content, *fields, source, work, path, a.threads],
            )
            files.append(path)
        for (category, j), many, one in zip(
            sample, stream(files[0]), stream(files[1]), strict=True
        ):
            r = rows[j["index"]]["run"]
            entry = condense(r, one, many)
            out.append({"block": i, "study": a.study, "side": category, **entry})
    if not out:
        raise ValueError("no eligible examples")
    (a.out / "EXAMPLES.md").write_text("\n\n".join(prose(config, out)) + "\n")
    (a.out / "examples.json").write_text(
        json.dumps(out, ensure_ascii=False, separators=(",", ":")) + "\n"
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("study")
    p.add_argument("out", type=Path)
    p.add_argument("--content", type=Path, default=DEFAULT)
    p.add_argument("--blocks", nargs="+", type=int, default=[0, 1, 2, 3])
    group = p.add_mutually_exclusive_group()
    group.add_argument("--rules", type=Path)
    group.add_argument("--partner", help="split by a visible partner rather than a learned rule")
    p.add_argument("--only", nargs="+")
    p.add_argument("--count", type=int, default=1)
    p.add_argument("--reps", type=int, default=12)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--seed", type=int, default=970300)
    collect(p.parse_args())
