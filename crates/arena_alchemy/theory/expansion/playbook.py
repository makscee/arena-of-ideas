"""An offline companion for real shop, fusion and battle bookmarks.

Only visible shop entries and summary scores are embedded. The saved
game, hidden opponent, tower and action history stay in the game client.
"""

import argparse
import base64
import json
import sys
from pathlib import Path
from statistics import fmean
from urllib.parse import urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from proposals import read
from shop_results import grade
from shop_stats import columns, stats
from shop_test import stream

NAMES = {
    "opening": "First pick",
    "stack": "Stack or recruit",
    "ordinary-deaths": "No Treant or Plague",
    "deaths": "With a source of summons",
    "growth": "First growth",
    "growth-listener": "A listener in place",
    "summoner": "A summoner in place",
    "no-summoner": "No Treant or Plague",
    "rob": "Ally Death",
    "siphon": "An ear for overheal",
    "lone-bat": "No overheal listener",
    "expose": "Multiple hits",
    "plague": "A late supply of bodies",
    "distractor": "Rob in play",
    "saboteur": "Battle Start",
    "fusion": "Choose one trigger",
    "seal-new": "New fusion",
    "seal-ally": "New neighbour",
    "seal-original": "Original team",
    "fight-growth": "Two gains at once",
    "fight-rose": "Return a hit",
    "fight-death": "Listen for deaths",
    "fight-shield": "Shield after a summon",
    "fight-bat": "Siphon and overheal",
    "fight-rob": "Take a bonus or hit",
    "order-simple": "Two listeners",
    "order-fused": "Two fused listeners",
}
PROMPTS = {
    "opening": "Would you start with Thorns before you know what else will turn up?",
    "stack": "A stack adds only levels. Is another body more valuable here?",
    "ordinary-deaths": "Can the deaths of the starting units carry this build?",
    "deaths": "Would you spend a slot on another unit that listens for deaths?",
    "growth": "Can this unit survive long enough to grow?",
    "growth-listener": "Which of your allies can use the added power or HP?",
    "summoner": "Will this listener get enough turns before the ten actions run out?",
    "no-summoner": "Would you buy the body before securing the trigger?",
    "rob": "When an adjacent ally dies, will a bonus be available to steal?",
    "siphon": "Healing above full HP can wake a listener. Is that worth the slot?",
    "lone-bat": "How much is healing worth with no ally to hear it?",
    "expose": "Which hit will use the exposed target?",
    "plague": "Is there time to start making bodies on this floor?",
    "distractor": "Will an ally use Rob before this unit falls?",
    "saboteur": "Will the target have a bonus when the fight begins?",
    "fight-growth": "Start the battle and watch which listeners get an action from added power or HP.",
    "fight-rose": "Watch the front unit. Thorns can hit each attacker back once in a batch of hits.",
    "fight-death": "Watch Any Death. Which team supplies the first death it hears?",
    "fight-shield": "Which trigger is on Custodian now? Watch whether a summon gives an ally Shield.",
    "fight-bat": "Watch the caster’s HP. Only the part above full health wakes Ally Healed.",
    "fight-rob": "Watch whether Rob takes an added bonus or deals damage instead.",
}
FEATURED = ["stack", "ordinary-deaths", "deaths", "growth-listener", "rob", "opening"]


def comparison(arms, sample):
    """Validate labels against all paired futures, retaining no battle logs."""
    sets = [{v["arm"]: grade(v) for v in x["arms"]} for x in sample["futures"]]
    result = {}
    assert sets and all(s.keys() == arms.keys() for s in sets)
    for k, data in arms.items():
        out = {
            name: data[name]
            for name in ("three", "first", "clear", "active", "work", "field", "together", "moves")
        }
        for name, value in out.items():
            if name != "moves":
                assert abs(100 * fmean(s[k][name] for s in sets) - value) < 0.00051
        if k != "pass":
            xs = [s[k]["three"] - s["pass"]["three"] for s in sets]
            columns(out, "diff", stats(xs))
            out.update(better=sum(d > 1e-8 for d in xs), worse=sum(d < -1e-8 for d in xs))
        result[k] = out
    return result


def explain(entry, checked, summary):
    """Describe the first activation. Keep all views of opponents out of the page."""
    if checked["seed"] != entry["seed"] or len(entry["panels"]) != summary["fields"]:
        raise ValueError("wrong example or field set")
    trials = summary["n"]
    for states, panel in zip(entry["panels"], checked["panels"], strict=True):
        if len(states) != 4 or panel["n"] <= 0:
            raise ValueError("expected four choices per tower")
        for state, wins in zip(states, panel["wins"], strict=True):
            raw = state["normal"]
            if (
                raw["n"] != [panel["n"]] * 2
                or raw["wins"] != wins
                or sum(raw["first_from"].values()) != raw["fired"]
            ):
                raise ValueError("live activation audit did not reproduce")
    if 2 * sum(g["n"] for g in checked["panels"]) != trials:
        raise ValueError("missing battles")
    by_choice = list(zip(*entry["panels"], strict=True))
    for k, t in enumerate(checked["triggers"]):
        start, after = by_choice[k], by_choice[k + 2]
        fired = [sum(g["normal"]["fired"] for g in layout) for layout in [start, after]]
        if t == "asummon" and min(fired) > 0:
            own = [sum(g["normal"]["own_return"] for g in layout) for layout in [start, after]]
            if fired == own:
                # A return can be the summon the returning listener hears.
                nodes = [q for q in start[0]["without"] if q["ability"] == "reanimate"]
                if len(nodes) != 1:
                    continue
                node = nodes[0]

                def disabled(g, key=node["key"]):
                    (row,) = [x for x in g["without"] if x["key"] == key]
                    return sum(row["result"]["wins"])

                label = " + ".join(node["unit"]).replace("_", " ")
                return (
                    f"The fused hero heard its own return. {label} brought it back with Reanimate. "
                    f"That very event started Ally Summon in {fired[0]} fights before the swap and {fired[1]} afterwards. "
                    f"In the original order, turning off just Reanimate changed Ally Summon wins from {sum(sum(g['normal']['wins']) for g in start)} to {sum(disabled(g) for g in start)} out of {trials}."
                )
        if t == "edeath":
            # Only name allies which the saved shop already shows.
            sources = []
            for units in checked["team"]:
                name = "+".join(units) + " · kill"
                counts = [
                    sum(g["normal"]["first_from"].get(name, 0) for g in layout)
                    for layout in [start, after]
                ]
                sources.append(
                    (abs(counts[0] - counts[1]), counts, " + ".join(units).replace("_", " "))
                )
            gap, counts, label = max(sources)
            if gap >= trials / 4:
                return (
                    "Enemy Death listens for kills by this unit or a neighbour. "
                    f"Kills by {label} supplied its first activation in {counts[0]} fights before the swap and {counts[1]} afterwards, out of {trials} in each order."
                )
    return None


def explanations(path, scores):
    if not (path / "ablation.jsonl").exists():
        return {}
    result = {}
    for entry, checked in zip(
        stream(path / "ablation.jsonl"), stream(path / "check.jsonl"), strict=True
    ):
        key = entry["key"]
        if key in result:
            raise ValueError("repeated example")
        result[key] = explain(entry, checked, scores[key])
    if result.keys() != scores.keys():
        raise ValueError("incomplete set of examples")
    return result


def entries(root, play, shots=True):
    parsed = urlsplit(play)
    if parsed.scheme not in ("", "https", "file") or not parsed.path or parsed.fragment:
        raise ValueError("use a game link without a fragment")
    c = read(root / "content.json")
    index = read(root / "index.json")
    rows = read(root / "outcomes.json")
    outcomes = {}
    for s, r in zip(rows, stream(root / "branches/many.jsonl"), strict=True):
        assert s["hero"] == r["hero"] and s["slot"] == r["slot"] and s["run"] == r["run"]
        assert s["reps"] == len(r["futures"]) and s["key"] not in outcomes
        outcomes[s["key"]] = {
            "peer": s["peer"],
            "hero": s["hero"],
            "reps": s["reps"],
            "arms": comparison(s["arms"], r),
        }
    seals = root / "seals"
    choices = (
        {k["key"]: k["choice"] for k in read(seals / "selected.json")["picks"]}
        if seals.is_dir()
        else {}
    )
    scores = read(seals / "scores.json")["scores"] if choices else {}
    assert choices.keys() == scores.keys()
    mechanisms = explanations(seals, scores)
    orders = read(root / "orders/scores.json") if any("switch" in s for s in index) else {}
    book = []
    for s in index:
        key = s["key"]
        b = s["before"]
        assert key in NAMES and key.replace("-", "").isalnum() and "opponent" not in b
        entry = {
            "key": key,
            "kind": s["kind"],
            "title": NAMES[key],
            "prompt": PROMPTS.get(key),
            "before": b,
            "link": f"{play}#seed={s['seed']}&try={key}",
        }
        if s["kind"] == "shop":
            x = outcomes.pop(key)
            assert x["hero"] == s["hero"] and b["offers"][s["slot"]]["names"] == [s["hero"]]
            entry.update(x, slot=s["slot"])
        elif s["kind"] == "fusion":
            action = s["next"]["Fuse"]
            assert all(b["team"][i]["fought"] for i in action.values())
            entry["fuse"] = action
            if key in choices:
                sel = choices[key]
                assert all(sel[n] == i for n, i in action.items()) and s["seed"] == sel["seed"]
                entry["choice"] = {k: sel[k] for k in ("owner", "swap", "triggers", "team")}
                entry["scores"] = scores[key]
                entry["explanation"] = mechanisms.get(key)
            else:
                entry["triggers"] = [b["team"][action[k]]["trigger"] for k in ("into", "from")]
        else:
            assert s["kind"] == "ready"
            if "switch" in s:
                v = orders[key]
                i = s["switch"]
                assert v["switch"] == i and v["seed"] == s["seed"]
                assert all(b["team"][j]["trigger"] == "asummon" for j in (i, i + 1))
                entry["order"] = v
        if shots:
            png = (root / "shots" / (key + ".png")).read_bytes()
            assert png.startswith(b"\x89PNG")
            entry["photo"] = "data:image/png;base64," + base64.b64encode(png).decode()
        book.append(entry)
    assert not outcomes and book
    order = [
        *(
            k
            for k in ("seal-new", "seal-ally", "seal-original")
            if scores.get(k, {}).get("confirmed")
        ),
        "order-simple",
        *FEATURED,
    ]

    def rank(row):
        k = row["key"]
        return order.index(k) if k in order else len(order)

    book.sort(key=rank)
    return {
        "cases": book,
        "triggers": {k: v["name"] for k, v in c["triggers"].items()},
        "actions": {k: v["name"] for k, v in c["abilities"].items()},
    }


def fragment(data):
    payload = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    return Path(__file__).with_suffix(".html").read_text().replace("/*CASES*/null", payload)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--play", default="play.html")
    parser.add_argument("--no-shots", action="store_true")
    args = parser.parse_args()
    data = entries(args.root, args.play, not args.no_shots)
    args.output.write_text(
        """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Arena decisions</title><style>:root{color-scheme:light dark}
body{max-width:48rem;margin:auto;padding:12px 15px 3rem;font:17px/1.5 system-ui,sans-serif}
h1{font-size:1.55rem}</style><h1>What would you pick?</h1>"""
        + fragment(data)
        + "</html>\n"
    )
    print(len(data["cases"]), "saved setups")


if __name__ == "__main__":
    main()
