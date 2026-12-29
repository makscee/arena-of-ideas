"""One vocabulary across the checked-in game and experiments.

'family' ignores targeting, position, ownership and trigger order. For example
an adjacent ally being hurt, dealing damage, or blocking a hit are all Damage.
A repeated listener and the striker both count as Strike. This intentionally
understates variety in timing and placement. Also show the most common single
ability, as many visibly different triggers can carry the same payload.
"""

import argparse
import json
from collections import Counter
from pathlib import Path
from statistics import mean

from observations import diversity, pct, rate, read, write
from panels import matrix

FAMILIES = {
    "start": "start",
    "strikes": "strike",
    "strike": "strike",
    "hurt": "damage",
    "ehurt": "damage",
    "dealt": "damage",
    "taken": "damage",
    "wound": "damage",
    "block": "damage",
    "adeath": "death",
    "anydeath": "death",
    "arob": "rob",
    "edeath": "death",
    "dies": "death",
    "inherit": "death",
    "asummon": "summon",
    "esummon": "summon",
    "body": "summon",
    "ashield": "shield",
    "eshield": "shield",
    "ahp": "hp",
    "mend": "hp",
    "apower": "power",
    "emark": "marks",
    "eplague": "plague",
    "shift": "movement",
    "lead": "movement",
}
TYPES = (
    "start",
    "strike",
    "damage",
    "death",
    "summon",
    "shield",
    "hp",
    "power",
    "marks",
    "plague",
    "thorns",
    "movement",
    "denied",
    "rob",
)


def family(c, t):
    v = c["triggers"][t].get("hear", {}).get("on", t)
    return FAMILIES.get(v, v)


def distribute(totals, bag):
    peak = max(bag.values(), default=0)
    if peak:
        keys = [k for k in sorted(bag) if bag[k] == peak]
        totals.update({k: 1 / len(keys) for k in keys})


def detail(table, label):
    key = min(table, key=lambda k: (-table[k], k), default="")
    return {
        label: diversity(table),
        label + "Top": key,
        label + "Max": pct(table[key], sum(table.values())),
    }


def winners(c, paths):
    lead, tallies = Counter(), Counter()
    abilities, used, two = Counter(), Counter(), Counter()
    sizes = []
    common = []
    clears = 0
    for run in read(paths):
        if not run["cleared"]:
            continue
        clears += 1
        data = run["battles"][7:]
        acts = Counter()
        body = Counter()
        roster = set()
        rep = set()
        for b in data:
            for a in b["actors"]:
                key = family(c, a["trigger"])
                assert key in TYPES, key
                if a["fires"]:
                    acts[key] += a["fires"]
                    for y in set(a["useful"]):
                        roster.add(y)
                        rep.add((key, y))
                # Actor damage includes its strikes. This is the actor's
                # trigger family, not a causal attribution to that trigger.
                body[key] += a["damage"]
        distribute(lead, acts)
        distribute(tallies, body)
        used.update(sorted(roster))
        two.update(sorted(rep))
        equipped = {x for a in data[-1]["actors"] for x in a["abilities"]}
        abilities.update(sorted(equipped))
        sizes.append(len(acts))
        common.append(len(roster))
    return {
        "clears": clears,
        "decided": round(sum(lead.values())),
        **detail(lead, "leaders"),
        **detail(tallies, "attackers"),
        "families": sum(v >= 0.05 * clears for v in lead.values()),
        "onTeam": round(mean(sizes), 2) if sizes else None,
        "activeCards": round(mean(common), 2) if common else None,
        "payload": max(abilities, key=abilities.get, default=""),
        "equipped": pct(max(abilities.values(), default=0), clears),
        "mostUsed": max(used, key=used.get, default=""),
        "used": pct(max(used.values(), default=0), clears),
        "pair": "/".join(max(two, key=two.get, default=())),
        "pairShare": pct(max(two.values(), default=0), clears),
        **{k: pct(lead[k], clears) for k in TYPES},
    }


def pivotal(c, doc):
    scores = matrix(doc)
    boards = doc["boards"]
    n = len(boards)
    value = [mean(x for x in r if x is not None) for r in scores]
    # Choose the unit on the training opponents. Its value has to reproduce
    # on the separate evaluation panel before it counts as a counter.
    labels = []
    for b in boards:
        j = b["pivotal"]
        gain = (b["base"]["wins"] - b["blind"][j]) / b["base"]["fights"]
        labels.append(family(c, b["board"]["team"][j]["trigger"]) if gain >= 0.1 else None)
    all_roles = Counter(k for k in labels if k)
    defences = []
    different = []
    weaker = []
    for i in sorted(range(n), key=lambda j: -value[j])[: n // 4]:
        foils = {j for j in range(n) if i != j and scores[i][j] <= 0.25 and labels[j]}
        defences.append(len({labels[j] for j in foils}))
        different.append(len({labels[j] for j in foils if labels[j] != labels[i]}))
        weaker.append(len({labels[j] for j in foils if value[j] + 0.1 <= value[i]}))
    return {
        "boards": n,
        "pivotal": sum(all_roles.values()),
        **detail(all_roles, "critical"),
        "twoReplies": rate(x >= 2 for x in defences),
        "twoDifferent": rate(x >= 2 for x in different),
        "oneWeaker": rate(x >= 1 for x in weaker),
        "noAnswer": rate(x == 0 for x in defences),
    }


def rows(a):
    for case in sorted(a.src.iterdir()):
        parts = sorted(p.parent for p in case.glob("*/settings.json"))
        if not parts or (a.only and case.name not in a.only):
            continue
        c = json.loads((parts[0] / "library.json").read_text())
        if a.duels:
            path = case / "duels.json"
            if path.exists():
                yield {"case": case.name, **pivotal(c, json.loads(path.read_text()))}
        else:
            for group in [[x] for x in parts] if a.each else [parts]:
                yield {
                    "case": case.name,
                    "block": group[0].name if a.each else "all",
                    **winners(c, group),
                }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("src", type=Path)
    p.add_argument("--only", nargs="+")
    p.add_argument("--duels", action="store_true")
    p.add_argument("--each", action="store_true")
    write(rows(p.parse_args()))
