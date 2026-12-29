"""Private bookmarks for a new build, selected from visible shops only.

Save the first eligible snapshot of each type in seed / floor order. Pair the
purchase at each bookmarked shop on new opponents. These selections do not use outcomes.
Extra fusion examples from seals.py deliberately seek a crossover on two
practice panels and report independent rematches, including failures.
A link never carries a hidden opponent or overwrites a player's normal save.
"""

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion.neighbours import examples as reorder_cases
from expansion.seals import examples as seal_cases
from field import ROOT
from proposals import read
from shop_stories import condense, visible
from shop_test import CHOICE, DEFAULT, cached, hashfile, peers, stream, write_data


def units(r):
    return [*r["team"], *filter(None, r["bench"])]


def abilities(row):
    return {n["ability"] for u in row for n in u["nodes"]}


def offered(r):
    return [
        (i, o["unit"]["looks"][0], o["unit"]["nodes"][0]["ability"])
        for i, o in enumerate(r["offers"])
        if o
    ]


def real_cases(rows, content):
    old_names = {h["name"] for h in read(DEFAULT)["heroes"]}
    new_names = {h["name"] for h in content["heroes"]} - old_names
    seen = set()
    for entry in rows:
        k, r = entry["kind"], entry["run"]
        assert not r["opponent"]["team"] and not r["fusion"]
        team = r["team"]
        active = abilities(team)
        sources = bool({"treant", "plague"} & active)
        ears = {u["trigger"] for u in team}
        hands = {name for u in team for name in u["looks"]}
        if k == "shop" and r["floor"] <= 8 and r["gold"] >= content["cost"]:
            for slot, h, a in offered(r):
                if h not in new_names:
                    continue
                choices = []
                if r["floor"] == 1 and h == "Rose":
                    choices.append("opening")
                if 3 <= r["floor"] <= 5 and h in ("Folla", "Pleader") and len(team) < 5:
                    choices.append("growth")
                if 4 <= r["floor"] <= 7 and h in ("Folla", "Pleader") and ears & {"apower", "ahp"}:
                    choices.append("growth-listener")
                if a in abilities(units(r)) and r["floor"] >= 4 and len(team) >= 3:
                    choices.append("stack")
                if h in ("Custodian", "Pediatrician", "Almsgiver") and len(team) >= 3:
                    choices.append("summoner" if sources else "no-summoner")
                if h == "Scavenger":
                    choices.append("deaths" if sources else "ordinary-deaths")
                if h == "Rogue_Bat" and (sources or r["team"] and r["team"][0]["hp"] < 8):
                    choices.append("rob")
                if h == "Bat":
                    choices.append("siphon" if "ahp" in ears else "lone-bat")
                if h == "Whistleblower" and "ricochet" in active:
                    choices.append("expose")
                if h == "Zombie_Bat" and not sources:
                    choices.append("plague")
                if h == "Distractor" and "rob" in active:
                    choices.append("distractor")
                if h == "Saboteur" and 3 <= r["floor"] <= 4:
                    choices.append("saboteur")
                for key in choices:
                    if key not in seen:
                        seen.add(key)
                        yield {"key": key, "slot": slot, "hero": h, **entry}
                        break
                else:
                    continue
                break
        if k == "fusion" and 3 <= r["floor"] <= 8:
            f = entry["next"]["Fuse"]
            i, j = f["from"], f["into"]
            if max(i, j) >= 100:
                continue
            u, v = team[i], team[j]
            assert u["battles"] and v["battles"]
            if u["trigger"] == v["trigger"] or not (set(u["looks"] + v["looks"]) & new_names):
                continue
            key = "fusion"
            if key not in seen:
                seen.add(key)
                yield {"key": key, **entry}
        if k == "ready" and 3 <= r["floor"] <= 9 and hands & new_names:
            tags = {
                "fight-growth": bool(active & {"blessing", "grow"} and ears & {"apower", "ahp"}),
                "fight-rose": "thorns" in active and "thorns" in abilities(team[:1]),
                "fight-death": "anydeath" in ears and sources,
                "fight-shield": "Custodian" in hands and sources,
                "fight-bat": "siphon" in active and "ahp" in ears,
                "fight-rob": "rob" in active and "Rogue_Bat" in hands,
            }
            for key, yes in tags.items():
                if yes and key not in seen:
                    seen.add(key)
                    yield {"key": key, **entry}
                    break


def selection(root):
    content = read(root / "content.json")
    rows = list(real_cases(stream(root / "discovery.jsonl"), content))
    # Optional fusion illustrations chosen against separate practice fields.
    rows.extend(seal_cases(root))
    extra = {h["name"] for h in content["heroes"]} - {h["name"] for h in read(DEFAULT)["heroes"]}
    rows.extend(reorder_cases(stream(root / "discovery.jsonl"), extra))
    assert rows and len({r["key"] for r in rows}) == len(rows)
    write_data(root / "picks.jsonl", rows)
    # A companion export always replays the complete action list on the selected tower.
    out = root / "examples.tmp"
    subprocess.run(
        [
            ROOT / "examples/casebook",
            "save",
            root / "content.json",
            root / "tower.json",
            root / "picks.jsonl",
            out,
        ],
        check=True,
    )
    saves = read(out)
    for row in rows:
        saved = saves[row["key"]]
        assert visible(saved["run"]) == visible(row["run"])
        assert len(saved["path"]) + 1 == saved["run"]["floor"]
    out.replace(root / "examples.json")
    listing = [
        {
            "key": s["key"],
            "kind": s["kind"],
            "seed": s["run"]["seed"],
            "before": visible(s["run"]),
            **{k: s[k] for k in ("next", "slot", "hero", "switch") if k in s},
        }
        for s in rows
    ]
    (root / "index.json").write_text(json.dumps(listing, ensure_ascii=False, indent=2) + "\n")
    for e in listing:
        print(e["key"], e["seed"], e["before"]["floor"], e.get("hero", ""), flush=True)


def score(root, field, reps, jobs):
    c = root / "content.json"
    panels = [root / "tower.json", field / "test.json", field / "check.json"]
    assert len({hashfile(p) for p in panels}) == 3
    content = read(c)
    match = peers(content, read(DEFAULT))
    examples = [s for s in stream(root / "picks.jsonl") if s["kind"] == "shop"]
    checks = root / "branches"
    checks.mkdir(exist_ok=True)
    snaps = checks / "snaps.jsonl"
    write_data(snaps, ({k: s[k] for k in ("run", "bot", "bought")} for s in examples))

    def requests(story):
        for i, s in enumerate(examples):
            yield {
                "index": i,
                "slot": s["slot"],
                "peer": match[s["hero"]],
                "seed": int.from_bytes(
                    hashlib.sha256(("trial-choice-1:" + s["key"]).encode()).digest()[:4], "big"
                ),
                "arms": ["buy", "pass", "blank", "peer", "matched", "stack", "free", "hold"],
                "reps": 1 if story else reps,
                "panel": 20,
                "quick": False,
                "short": False,
                "story": story,
            }

    files = []
    for story in [False, True]:
        work = checks / ("first.jobs" if story else "many.jobs")
        write_data(work, requests(story))
        result = work.with_suffix(".jsonl")
        cached(
            result,
            {"digests": [hashfile(p) for p in [CHOICE, c, *panels, snaps, work]]},
            [CHOICE, "branch", c, *panels, snaps, work, result, jobs],
        )
        files.append(result)
    results = []
    for e, many, one in zip(examples, stream(files[0]), stream(files[1]), strict=True):
        report = condense(e["run"], one, many)
        assert e["hero"] == report["hero"] and len(many["futures"]) == reps
        results.append({"key": e["key"], "peer": match[e["hero"]], **report})
        print(
            e["key"],
            e["hero"],
            *(f"{k} {v['three']:.1f}" for k, v in report["arms"].items()),
            flush=True,
        )
    (root / "outcomes.json").write_text(json.dumps(results, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("stage", choices=["pick", "score"])
    p.add_argument("root", type=Path)
    p.add_argument("--field", type=Path)
    p.add_argument("--reps", type=int, default=24)
    p.add_argument("--jobs", type=int, default=1)
    args = p.parse_args()
    if args.stage == "pick":
        selection(args.root)
    else:
        score(args.root, args.field, args.reps, args.jobs)
