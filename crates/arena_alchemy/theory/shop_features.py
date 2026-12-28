"""Only facts visible before the first purchase. No scoring or bot input."""

from collections import Counter
from itertools import combinations

SPAWN = frozenset(("plague", "treant", "reanimate"))
CORE = frozenset(("plague", "treant", "bomb", "bone"))


def shown(u):
    # A pass-by-value view: an accidental later read of RNG, chosen way, etc.
    # will fail even if another feature is added.
    return {
        "names": tuple(u["looks"]),
        "trigger": u["trigger"],
        "abilities": tuple(n["ability"] for n in u["nodes"]),
        "p": u["p"],
        "hp": u["hp"],
        "fought": u["battles"] > 0,
    }


def observe(run, slot):
    return {
        **{k: run[k] for k in ("floor", "gold", "lives")},
        "team": [shown(u) for u in run["team"]],
        "bench": [shown(u) for u in run["bench"] if u],
        "others": [shown(o["unit"]) for i, o in enumerate(run["offers"]) if i != slot and o],
        "target": shown(run["offers"][slot]["unit"]),
    }


def questions(c, v):
    """Each key describes the TRUE half of a binary question, in plain text.
    Missing keys mean false. Names on merged cards are still visible.
    Sources here are possibilities, not a prediction that an effect will land.
    """
    team, others, res = v["team"], v["others"], v["bench"]
    subject = v["target"]
    target = subject["abilities"][0]
    tname = subject["names"][0]
    ability, trigger = c["abilities"], c["triggers"]
    tiers = {h["name"]: h["tier"] for h in c["heroes"]}

    def pieces(units):
        return Counter(a for u in units for a in u["abilities"])

    def colours(u):
        return {ability[a]["colour"] for a in u["abilities"]}

    def fuse(a, b):
        return (
            a["fought"]
            and b["fought"]
            and len(a["abilities"]) + len(b["abilities"]) <= c["max_abilities"]
            and colours(a).isdisjoint(colours(b))
        )

    def label(t, k):
        return t[k].get("name", k)

    out = set()

    def mark(kind, phrase, condition):
        if condition:
            out.add(kind + "|" + phrase)

    def tagged(kind, units, who):
        counts = pieces(units)
        for k, n in counts.items():
            mark(kind, who + " has " + label(ability, k), True)
            if kind == "team":
                mark(kind, who + " has two or more copies of " + label(ability, k), n >= 2)
        for k in {u["trigger"] for u in units}:
            mark(kind, who + " has " + label(trigger, k), True)
        mark(
            kind,
            who + " can summon through Treant, Plague or Reanimate",
            bool(SPAWN & counts.keys()),
        )
        mark(kind, who + " has Bomb or Bone Cannon", bool({"bomb", "bone"} & counts.keys()))
        mark(
            kind,
            who + " has at least two of Treant, Plague, Bomb and Bone Cannon",
            len(CORE & counts.keys()) >= 2,
        )
        return counts

    active = tagged("team", team, "your team")
    available = tagged("shop", others, "the rest of the shop")
    # Keep specific names and positional facts separate from broader families.
    for u in team:
        for name in u["names"]:
            mark("ally", name.replace("_", " ") + " is on your team", True)
    if team:
        front = team[0]
        mark("front", "the front unit is fused", len(front["abilities"]) > 1)
        mark("front", "the front unit has at least 12 HP", front["hp"] >= 12)
        for a in front["abilities"]:
            mark("front", "the front unit has " + label(ability, a), True)
        mark("front", "the front unit has " + label(trigger, front["trigger"]), True)
    mark(
        "team",
        "two or more units can summon through Treant, Plague or Reanimate",
        sum(bool(SPAWN.intersection(u["abilities"])) for u in team) >= 2,
    )
    mark(
        "team",
        "a summon source shares a unit with Bomb or Bone Cannon",
        any(
            SPAWN.intersection(u["abilities"]) and {"bomb", "bone"}.intersection(u["abilities"])
            for u in team
        ),
    )
    mark(
        "team",
        "two or more units have Battle Start",
        sum(u["trigger"] == "start" for u in team) >= 2,
    )
    mark(
        "team",
        "at least two units use Strike or Damage Taken",
        sum(u["trigger"] in ("taken", "strike") for u in team) >= 2,
    )
    mark(
        "team",
        "a fused unit can take this stack",
        any(len(u["abilities"]) > 1 and target in u["abilities"] for u in team),
    )
    mark(
        "team",
        "a unit with three abilities can take this stack",
        any(len(u["abilities"]) == 3 and target in u["abilities"] for u in team),
    )
    mark(
        "team",
        "this colour is already on two units",
        sum(bool(colours(subject) & colours(u)) for u in team) >= 2,
    )
    mark("space", "the team has a spare slot", len(team) < c["team_size"])
    mark("space", "there is a reserve on the bench", res)
    mark("space", "the bench is full", len(res) == c["bench"])
    mark(
        "space", "two fielded units can fuse now", any(fuse(a, b) for a, b in combinations(team, 2))
    )
    mark(
        "space",
        "two units already have three abilities",
        sum(len(u["abilities"]) == 3 for u in team) >= 2,
    )
    mark(
        "space", "one unit already has three abilities", any(len(u["abilities"]) == 3 for u in team)
    )
    mark(
        "space",
        "no unit has room for this colour after a fight",
        not any(
            colours(subject).isdisjoint(colours(u)) and len(u["abilities"]) < c["max_abilities"]
            for u in team
        ),
    )
    mark("shop", "another copy is for sale", any(tname in u["names"] for u in others))
    mark("shop", "another offer can stack on the team", bool(active.keys() & available.keys()))
    mark(
        "shop",
        "another offer is from a higher tier",
        any(tiers[u["names"][0]] > tiers[tname] for u in others),
    )
    mark(
        "shop",
        "another offer has more power and HP combined",
        any(u["p"] + u["hp"] > subject["p"] + subject["hp"] for u in others),
    )
    mark("shop", "another offer has at least 10 HP", any(u["hp"] >= 10 for u in others))
    mark(
        "shop",
        "two other offers can stack on the team",
        sum(u["abilities"][0] in active for u in others) >= 2,
    )
    for lives in [1, 2, 3]:
        mark("time", f"you have {lives} or fewer lives", v["lives"] <= lives)
    for limit in [6, 7, 8, 9]:
        mark("time", f"you have at least {limit} gold", v["gold"] >= limit)
    mark("time", "it is floor " + str(v["floor"]), True)
    return out
