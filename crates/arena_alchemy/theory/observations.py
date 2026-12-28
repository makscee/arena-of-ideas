"""Summarise the frozen JSONL runs. Count the same type of event once across Houses."""

import csv
import json
import sys
from collections import Counter
from pathlib import Path
from statistics import mean


def pct(n, d):
    return round(100 * n / d, 2) if d else None


def rate(xs):
    xs = list(xs)
    return pct(sum(xs), len(xs))


def quantile(xs, p):
    s = sorted(xs)
    return s[max(0, int(len(s) * p + 0.999999) - 1)] if s else None


def diversity(counts):
    """Inverse probability of drawing the same class twice with replacement."""
    d = sum(n * n for n in counts.values())
    return round(sum(counts.values()) ** 2 / d, 2) if d else 0


def lead(c, bs):
    # Activation frequency, irrespective of how much damage the hero dealt.
    # Combine renamed listeners even if their positions differ. Split tied leads.
    events = Counter()
    for b in bs:
        for actor in b["actors"]:
            t = actor["trigger"]
            events[c["triggers"][t].get("hear", {}).get("on", t)] += actor["fires"]
    top = max(events.values(), default=0)
    return sorted(k for k, n in events.items() if n == top and top) or ["none"]


def read(paths):
    for p in paths:
        s = json.loads((p / "settings.json").read_text())
        count = 0
        with (p / "sample.jsonl").open() as f:
            for line in f:
                x = json.loads(line)
                assert x["seed"] == s["seed"] + count
                count += 1
                yield x
        assert count == s["runs"]


def fold(paths):
    all_runs = list(read(paths))
    c = json.loads((paths[0] / "library.json").read_text())
    assert len({json.loads((p / "settings.json").read_text())["sha"] for p in paths}) == 1
    wins = [x for x in all_runs if x["cleared"]]
    battles = [b for x in all_runs for b in x["battles"]]
    early = [b for x in all_runs for b in x["battles"][:4]]
    start = [x["battles"][0] for x in all_runs]
    middle = [b for x in all_runs for b in x["battles"][4:]]
    late = [b for x in all_runs for b in x["battles"][6:]]
    actors = [a for b in late for a in b["actors"]]
    all_t = Counter(a["trigger"] for a in actors)
    all_a = Counter(k for a in actors for k in a["abilities"])
    winner_t = Counter()
    winner_a = Counter()
    engine = Counter()
    active_t = Counter()
    bodies = Counter()
    trigger_heroes = {h["name"] for h in c["heroes"] if h["trigger"] in ("x20", "x21")}
    bought = 0
    kept = 0
    fired = 0
    seats = 0
    for x in wins:
        bs = x["battles"][7:]
        who = lead(c, bs)
        for k in who:
            engine[k] += 1 / len(who)
        aa = [a for b in bs for a in b["actors"]]
        winner_t.update({a["trigger"] for a in aa if a["fires"]})
        winner_a.update({k for a in aa for k in a["useful"]})
        bodies.update({k for a in aa for k in a["abilities"]})
        active_t.update(
            {
                t
                for a in aa
                if a["fires"]
                for t in [c["triggers"][a["trigger"]].get("hear", {}).get("on", a["trigger"])]
            }
        )
        bought += bool(trigger_heroes.intersection(n for b in x["battles"] for n in b["buys"]))
        kept += any(a["trigger"] in ("x20", "x21") for a in aa)
        fired += any(a["trigger"] in ("x20", "x21") and a["fires"] for a in aa)
        seats += any(set(a["useful"]).intersection(("y20", "y21")) for a in aa)

    def is_draw(b):
        return b["won"] == "draw"

    draws = [b for b in battles if is_draw(b)]
    card_count = Counter(h["ability"] for h in c["heroes"])
    popular = max(engine, key=engine.get, default="none")
    all_keys = {h["trigger"] for h in c["heroes"]}
    result = {
        "blocks": len(paths),
        "runs": len(all_runs),
        "wins": len(wins),
        "fights": len(battles),
        "nlate": len(late),
        "n9": sum(x["board"] is not None for x in all_runs),
        "clear": pct(len(wins), len(all_runs)),
        "reach": round(len(battles) / len(all_runs), 2),
        "turns": round(mean(b["turns"] for b in battles), 2),
        "draws": pct(len(draws), len(battles)),
        "ndraw": len(draws),
        "d12": sum(is_draw(b) for x in all_runs for b in x["battles"][:2]),
        "dfat": sum(b["last"] == "fatigue" for b in draws),
        "mirror1": sum(is_draw(b) and b["mirror"] for b in start),
        "draw1": rate(is_draw(b) for b in start),
        "opening": rate(b["turns"] == 1 for b in early),
        "picks": diversity(Counter(b["buys"][0] for b in start if b["buys"])),
        "budget": pct(sum(b["spent"] for b in middle), sum(b["turns"] for b in middle)),
        "drop": rate(b["dropped"] > 0 for b in late),
        "repeat": rate(any(a["peak"] >= 3 for a in b["actors"]) for b in late),
        "closed": rate(any(a["returned"] for a in b["actors"]) for b in late),
        "self": rate(any(a["echoed"] for a in b["actors"]) for b in late),
        "twin": rate(b["twins"] for b in late),
        "reply": rate(b["opposing"] for b in late),
        "cap": rate(b["cap"] for b in late),
        "p50": quantile([b["hit"] for b in late], 0.5),
        "p99": quantile([b["hit"] for b in late], 0.99),
        "engines": diversity(engine),
        "lead": popular,
        "dominance": pct(engine[popular], len(wins)),
        "active": len(winner_t),
        "ts": len(all_keys),
        "useful": sum(v >= 0.05 * len(wins) for v in winner_t.values()),
        "partners": diversity(active_t),
        "inactive": len(card_count) - len(winner_a),
        "ability": diversity(winner_a),
        "idle": rate(not a["fires"] for a in actors),
        "fork": rate(a["fork"] for a in actors if len(a["abilities"]) >= 2),
        "fused": rate(len(a["abilities"]) >= 2 for a in actors),
        "guest_buy": bought,
        "guest_keep": kept,
        "guest_fire": fired,
        "guest_work": seats,
        "gskill": pct(seats, len(wins)),
        "gtrigger": pct(fired, len(wins)),
        "gretained": pct(fired, kept),
        "uptake": pct(all_a["y20"] + all_a["y21"], sum(all_a.values())),
    }
    for i in [20, 21]:
        key = f"x{i}"
        for label, count in (
            (key, winner_t[key]),
            (f"y{i}", winner_a[f"y{i}"]),
            (f"equip{i}", bodies[f"y{i}"]),
        ):
            result[label] = count
        result[f"rate{i}"] = rate(a["fires"] > 0 for a in actors if a["trigger"] == key)
        result[f"field{i}"] = all_t[key]
    return result


def rows(root, per_block=False):
    for case in sorted(root.iterdir()):
        parts = sorted(p.parent for p in case.glob("*/settings.json"))
        if parts:
            if per_block:
                for p in parts:
                    yield {"case": case.name, "block": p.name, **fold([p])}
            else:
                yield {"case": case.name, **fold(parts)}


def write(items, stream=sys.stdout):
    items = iter(items)
    first = next(items)
    w = csv.DictWriter(stream, fieldnames=first.keys(), lineterminator="\n")
    w.writeheader()
    w.writerow(first)
    w.writerows(items)


if __name__ == "__main__":
    write(rows(Path(sys.argv[1]), "--each" in sys.argv))
