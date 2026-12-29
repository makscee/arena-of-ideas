"""Discovery proposals for the private v2 trial. No combat or shopper imports.

The menus below are design hypotheses. Rank 32 variations by the availability
of mutually exclusive picks in the *same* shop and by what can be done with
the pieces after the fight. These are structural priors, never win estimates.
"""

import csv
import json
import random
from functools import lru_cache
from itertools import combinations
from pathlib import Path


_HERE = Path(__file__).resolve().parent
_RULES = json.loads((_HERE / "rules.json").read_text())
_TRIGGERS = _RULES["triggers"]
_ABILITIES = _RULES["abilities"]
_HOUSE = dict(blue="Mages", yellow="Rogues", grey="Robots", pink="Paladins",
              brown="Warriors", teal="Medics", dragon="Dragons", red="Vampires",
              orange="Druids", purple="Warlocks", green="Death")

# Identity, tier, power, HP, ability, level, then candidate trigger + direction.
# The first route is reserved until its owner chooses. In tier one, defend
# once or raise the stakes on the next exchange. The initial hypothesis that Random Ally could
# reach self in a duel failed in v2. Retain the rejected variants for replay.
_CORE = """
Passer         1 1  7 shot       1 strikeR
Wizard         1 2  8 shot       1 takenR
Taser          1 2  7 ricochet   1 strikeR
Rod            1 2  7 ricochet   5 startR
Sensor         1 2  8 expose     2 startR
Digger         1 2  8 split      5 startR
Detective      1 2  7 split      1 strikeR
Fighter        1 1  8 strength   1 takenU
Coach          1 2  7 strength   2 startL
Bolla          1 1  7 grow       4 startU
Keeper         1 2  7 shield     4 startU
Sexton         1 2  8 shield     3 startL
Physician      1 2  7 vitality   4 startL
Gardener       1 2  7 thorns     2 startU
Harvest        1 1  7 thorns     1 strikeU
Planter        1 2  6 treant     3 startU
Injector       1 2  7 plague     2 startR
Rat            1 1  6 plague     1 strikeR

Caster         2 2  7 shot       1 dealtU
Battle_Mage    2 3  9 shot       4 startR
Wire           2 3 10 ricochet   2 takenR
Robber         2 3 11 rob        3 dealtU
Saboteur       2 3  9 expose     2 dealtU takenR
Trickster      2 3 10 split      2 takenR
Fodder         2 2 10 strength   2 dealtL adeathU asummonU
Scavenger      2 2  9 grow       2 asummonU dealtL
Folla          2 2  9 grow       2 ahpR ahpU
Protector      2 3 11 break      4 eshieldU
Guardian       2 3  9 shield     2 ashieldL
Nurse          2 3 11 cleanse    3 takenU
Booster        2 2  9 vitality   2 apowerL apowerR
Surgeon        2 3  9 vitality   2 dealtL ahpU
Gnat           2 3 11 siphon     3 dealtU
Leech          2 4  9 siphon     3 strikeR
Rose           2 3  9 thorns     2 asummonU
Spore          2 1  7 treant     1 takenU ahpU apowerU
Famine         2 2  9 reanimate  1 adeathU
Virus          2 2  8 plague     1 takenR
Henchman       2 3  9 bomb       5 startR
Pit            2 3 10 bone       3 strikeR

Gaffer         3 4 12 shot       4 esummonU
Enhancer       3 3 10 shot       2 adeathR
Battery        3 4 12 ricochet   4 esummonR
Rogue_Bat      3 4 12 rob        4 takenR
Commander      3 3 10 strength   2 apowerL ahpR asummonR
Custodian      3 3 10 shield     2 apowerL ahpU asummonR
Victim         3 4 13 break      4 takenR strikeR
King           3 3 11 shield     2 ashieldR ashieldU
Doctor         3 3 10 vitality   2 ahpR edeathU asummonU
Pathologist    3 4 12 cleanse    4 adeathL dealtL apowerU
Bat            3 4 12 siphon     4 takenR
Bloodthinner   3 4 11 siphon     4 esummonU
Fertilizer     3 3 11 thorns     2 apowerU ahpR dealtL
Fruiter        3 2  9 treant     1 ahpR edeathU strikeU
Plague_Doctor  3 4 11 plague     3 esummonU
Morbid         3 3 10 reanimate  2 edeathU
Zombie_Bat     3 2  8 plague     1 dealtU
Ritualist      3 4 12 bomb       4 esummonU esummonR

Director       4 5 15 shot       6 esummonR
Lightning      4 4 11 ricochet   3 dealtU
Addict         4 5 14 rob        5 adeathR esummonU
Whistleblower  4 5 15 split      6 esummonR esummonU adeathR
Apostate       4 5 14 break      5 dealtU strikeR
Balista        4 4 13 shield     3 adeathL dealtL edeathU
Pediatrician   4 4 13 vitality   3 asummonR adeathU edeathR
Prepper        4 5 16 cleanse    6 ahpU apowerR asummonU
Lilith         4 5 15 siphon     6 adeathR
Fungoid        4 3 11 treant     2 adeathU dealtU
Master         4 4 13 reanimate  4 strikeU dealtL ahpU
Ruin           4 4 13 plague     3 adeathR
Rot            4 4 13 reanimate  4 asummonR apowerU ahpR
Harbinger      4 4 13 bone       4 takenR dealtU
"""

# Restore the other three originals before drawing on the reassignment list.
# Give the two opening Missiles different trade-offs. Ganger is a large stack
# on a fragile carrier, Battle Mage can stand in front after the opening shot.
_TO_90 = """
Ganger         4 2  7 shot       8 startR
Wither         4 5 14 plague     4 esummonR
Distractor     3 4 12 expose     3 esummonR adeathR
Crusader       1 2  7 strength   2 startU
Hand           1 1  7 strength   1 strikeU
Spy            1 2  9 expose     1 strikeR
Divinity       1 2  7 grow       3 startL
Hypnotist      2 3 11 rob        3 strikeR
Cursed         2 3 10 bomb       3 strikeR
Sanctifier     2 3  9 vitality   2 adeathL
Pleader        2 2  8 shield     1 strikeU
Equalizer      2 3 10 ricochet   3 adeathR
Inciter        3 3 11 strength   2 adeathL
Almsgiver      3 3 11 thorns     3 asummonU
Balancer       3 3 10 grow       2 ahpU ahpR
Mesmerist      4 4 13 bomb       4 dealtU
Doppelganger   4 3 11 treant     2 apowerL apowerU
Trimmer        4 5 15 siphon     6 esummonR
"""

# At 100, bring three original tier-two shots down a tier. This leaves the
# counter and sacrifice roles here out of the one-on-one shop.
_TO_100 = """
Vixen          2 2  9 split      2 dealtU
Mirror         2 3 10 ricochet   3 esummonU
Priest         2 3  9 shield     2 asummonU ahpR
Absolver       2 3 11 cleanse    3 apowerL dealtL
Alchemic_Bat   2 3 10 bone       3 adeathR
Deceptor       2 3 11 rob        3 esummonR
Mentalist      3 4 12 cleanse    5 asummonR apowerU
Syren          3 3 11 bomb       4 takenR
Hag            3 4 11 bomb       4 adeathR
Wane           4 5 15 siphon     7 startR
"""


def _menus(size):
    if size not in (72, 90, 100):
        raise ValueError("discovery sizes are 72, 90 and 100")
    tiers = _CORE + (_TO_90 if size >= 90 else "") + (_TO_100 if size == 100 else "")
    menus = []
    for row in tiers.splitlines():
        if not row:
            continue
        name, tier, p, hp, ability, level, *routes = row.split()
        if size >= 90:
            # Almsgiver's historical blessing was for the new arrival. Keep
            # that entry point in tier two and let Rose follow a heal instead.
            if name == "Almsgiver":
                tier, level = 2, 2
            elif name == "Rose":
                tier, level, routes = 3, 3, ["ahpU"]
        if size == 100 and name in ("Battle_Mage", "Wire", "Trickster"):
            tier, p, hp = 1, 2, 8
        hero = dict(name=name, tier=int(tier), p=int(p), hp=int(hp),
                    ability=ability, level=int(level))
        for route in routes:
            if not _legal(ability, route[:-1], route[-1]):
                raise ValueError(f"illegal starter {name} {route}")
        menus.append((hero, routes))
    return menus


def _affinity(trigger, target):
    # Ordinary events, as in content/trial.rs. The actual Source can die
    # or change teams. No target is substituted in the game.
    hostile = (target in ("front", "enemy")
               or target == "same" and trigger in ("strike", "dealt", "esummon", "eshield")
               or target == "source" and trigger in ("taken", "adeath", "esummon", "eshield"))
    return "foe" if hostile else "us"


def _legal(ability, trigger, side):
    a, t = _ABILITIES[ability], _TRIGGERS[trigger]
    return (side in t["sides"] and t.get("colour", a["colour"]) == a["colour"]
            and (trigger, ability) != ("start", "reanimate")
            and a["likes"] in ("any", _affinity(trigger, t["sides"][side])))


def _proposal(menus, rng):
    # A variable route cannot displace another hero's first choice. The
    # only reserved collision is the eighth Mage in the expanded rosters.
    used = {(h["ability"], routes[0]) for h, routes in menus}
    choices = {}
    flexible = [(h, routes) for h, routes in menus if len(routes) > 1]
    rng.shuffle(flexible)
    for h, routes in flexible:
        ability = h["ability"]
        used.remove((ability, routes[0]))
        pick = rng.choice([r for r in routes if (ability, r) not in used])
        choices[h["name"]] = pick
        used.add((ability, pick))
    heroes = []
    for h, routes in menus:
        route = choices.get(h["name"], routes[0])
        heroes.append(dict(h, trigger=route[:-1], side=route[-1]))
    return sorted(heroes, key=lambda h: h["tier"])


# Potential events added by an ability, beyond ordinary strikes and deaths.
# Count only direct suppliers. For example Cleanse restoring HP needs an
# earlier Siphon, so it cannot substitute for Vitality on an empty board.
_EVENTS = {
    "vitality": ("ahp",), "strength": ("apower",), "grow": ("ahp", "apower"),
    "shield": ("ashield",), "treant": ("asummon",), "reanimate": ("asummon",),
    "bone": ("adeath", "dealt"), "shot": ("dealt",), "split": ("dealt",),
    "ricochet": ("dealt",), "thorns": ("dealt",),
}


def _mixed_rows(needs, n, width):
    """Exact fraction of fresh rows with a separate answer for each context.

    Compare two held pieces. A row must contain an offer for A alone and
    another for B alone, with no universal answer. Run::roll draws uniformly
    with replacement. Inclusion-exclusion counts the rows without sampling.
    """
    count = pairs = 0
    for a, b in combinations(needs, 2):
        count += ((n - len(a & b)) ** width - (n - len(a)) ** width
                  - (n - len(b)) ** width + (n - len(a | b)) ** width)
        pairs += 1
    return count * 10000 // (pairs * n ** width)


@lru_cache(maxsize=None)
def _rewire(trigger, side, ability, child):
    """Can a different-colour purchase choose between a trigger fork and
    following this ability to a different target? Keep the printed parent.
    """
    a, b = _ABILITIES[ability], _ABILITIES[child]
    if a["colour"] == b["colour"] or child in ("treant", "reanimate"):
        return False  # These two summon on our side regardless of the arrow.
    root = _TRIGGERS[trigger]["sides"]
    # A Shield trigger still has its Paladin parent, so the second colour
    # may attach to the trigger directly even though it cannot start there.
    direct = {t for d, t in root.items() if d != side
              and b["likes"] in ("any", _affinity(trigger, t))}
    for d, target in a["sides"].items():
        if side + d in ("RL", "LR"):
            continue  # Child would overlap the trigger at (0, 0).
        if target == "source" and trigger == "start":
            continue
        if target == "same":
            target = "summon" if ability in ("treant", "reanimate") else root[side]
        if target == "source" and trigger == "strike":
            target = "self"
        if b["likes"] in ("any", _affinity(trigger, target)) and direct - {target}:
            return True
    return False


def _score(heroes):
    # Give the first tier-two shops twice the weight. A late answer cannot
    # recover an interesting decision missing before the third fight.
    mixed = links = rewires = 0
    for tier, weight in ((2, 2), (3, 1), (4, 1)):
        floor = _RULES["tiers"][tier - 1]
        width = _RULES["offers"][min(floor, len(_RULES["offers"])) - 1]
        pool = [h for h in heroes if h["tier"] <= tier]
        n = len(pool)
        events = ("ahp", "apower", "ashield", "asummon", "dealt", "adeath")
        listeners = {e: set() for e in events}
        suppliers = {e: set() for e in events}
        for i, h in enumerate(pool):
            if h["trigger"] in listeners:
                listeners[h["trigger"]].add(i)
            if h["trigger"] in ("start", "strike", "taken", "dealt"):
                for e in _EVENTS.get(h["ability"], ()):
                    suppliers[e].add(i)
        # A player holding a source wants a listener and vice versa.
        contexts = [listeners[e] for e in events if suppliers[e]]
        contexts += [suppliers[e] for e in events if listeners[e]]
        mixed += weight * _mixed_rows(contexts, n, width)
        links += weight * len({(pool[i]["ability"], e, pool[j]["ability"])
                               for e in events for i in suppliers[e] for j in listeners[e]
                               if i != j})
        flexible = sum(_rewire(h["trigger"], h["side"], h["ability"], c["ability"])
                       for h in pool for c in pool)
        rewires += weight * (10000 * flexible // (n * n))
    # Design weights only. A 1 percentage point gain in mixed rows counts
    # like 8 points in target choice or 40 extra distinct activation links.
    return dict(mixed=mixed, links=links, rewires=rewires,
                total=8 * mixed + 20 * links + rewires)


# The opening trigger and target depend on the proposal. Purchase and
# reuse hypotheses follow the ability and are shared across its carriers.
_JOBS = {
    "shot": "Buy for focus fire. Pass for spread against a wide field. Put it above Expose for the first doubled hit.",
    "split": "Buy to reach past the front. Pass for a lone high-HP target. Follow with Missile at full value.",
    "ricochet": "Buy for cleanup. Pass for one big hit. Use Up to keep hitting the first target even after the bounces.",
    "expose": "Buy ahead of a heavy hit. Pass if small hits spend the marks first. Wire Missile above it.",
    "shield": "Buy for a neighbour listening for Shield. Pass if HP is the missing signal. On Start Up, send a shot Right to the front.",
    "break": "Buy to strip protection. Pass if the trigger rarely fires and no partner is ready. On Strike, pass even an empty Break into Missile.",
    "strength": "Buy for a repeat striker. Pass if the recipient stays at the back. On Strike Up, follow with a shot Right to the front.",
    "vitality": "Buy to wake HP listeners. Pass for immediate damage. Put it Left of an upright Siphon to heal the caster.",
    "cleanse": "Buy to restore siphoned HP. Pass without a reliable event or partner. On Taken, send Missile Right to the attacker even with no debuff.",
    "grow": "Buy with both HP and power listeners. Pass for pure power. Put Shield above it to add a third signal.",
    "siphon": "Buy to convert overheal. Pass if no outlet is likely. Use Dealt Up, then Vitality Left and Missile Up even with zero excess.",
    "treant": "Buy for a new front or a sacrifice. Pass if it delays a striker. Put Shield above it to protect the arrival.",
    "thorns": "Buy for a target taking hits. Pass for a protected back line. On Taken, put a shot Right to retaliate against Source.",
    "bone": "Buy with an expendable youngest ally. Pass if it would eat the engine. Follow with Missile to spend the sacrificed HP again.",
    "bomb": "Buy for a marked unit likely to fall. Pass against a lone target. On Enemy Summoned Up, put Missile Right to reach the summoner.",
    "plague": "Buy for damage through Shield. Pass for immediate burst. Follow with a shot to hurry a Skeleton into play.",
    "reanimate": "Buy to recover an early loss. Pass before a casualty is likely. Add Shield above it or let a separate Cannon take the returnee.",
    "rob": "Buy to feed several gain listeners. Pass without a second job. On Strike put a shot above it even when nothing can be stolen.",
}


def build(size: int, seed: int) -> tuple[list[dict], dict]:
    menus = _menus(size)
    with (_HERE / "identities.csv").open(encoding="utf-8", newline="") as file:
        identities = {row["name"]: row for row in csv.DictReader(file)}
    for h, _ in menus:
        house = _HOUSE[_ABILITIES[h["ability"]]["colour"]]
        if identities[h["name"]]["house"] != house:
            raise ValueError(f"{h['name']} cannot carry {h['ability']}")

    rng = random.Random(seed)
    candidates = [_proposal(menus, rng) for _ in range(32)]
    scores = [_score(pool) for pool in candidates]
    best = max(range(32), key=lambda i: scores[i]["total"])
    heroes = candidates[best]
    first = {}
    for h in heroes:
        t = _TRIGGERS[h["trigger"]]
        target = t["sides"][h["side"]]
        first[h["name"]] = dict(identities[h["name"]], event=t["name"],
                                 target=target, job=h["ability"])

    omitted = {
        "Ganger": "Seven hostile routes for Missile are already occupied.",
        "Wither": "Keep Plague on the new arrival before adding a second answer aimed at its summoner.",
        "Distractor": "Keep opening and damage-triggered Expose before adding a conditional mark.",
        "Redirector": "Reserved for last because an eighth Robot would duplicate a hostile Ricochet route.",
    }
    return heroes, {
        "builder": "discovery", "size": size, "seed": seed,
        "proposal": best, "score": scores[best],
        "method": [
            "32 seeded route assignments. Maximize 8 × mixed + 20 × links + rewires, earliest proposal breaks ties.",
            "Use newly open shops on floors 3, 5 and 7 with weights 2, 1 and 1. No frozen slots.",
            "Mixed counts rows per 10000 with exclusive answers to two different held pieces and no common answer.",
            "Links count distinct potential supplier ability, event and listener ability triples.",
            "Rewires count ordered pairs per 10000 with distinct target choices on a fork versus a chain.",
            "These are structural opportunities. Combat timing, actual gains, survival, opponent and gold are unmeasured.",
        ],
        "first_fight": first, "jobs": _JOBS.copy(),
        "tradeoffs": [
            "On Dealt Up, Siphon can feed self Vitality Left and Missile Up. On Strike Right the trigger blocks Left.",
            "Give a counter a more reliable trigger by fusing, or stack its level directly onto another carrier.",
            "A summon can replace the ally the Cannon would have sacrificed. Reordering the opening line only settles the initial youngest.",
        ] + (["Wane's opening Siphon needs an earlier bonus to drain. Its seven levels can still fund a shot or stack."]
             if size == 100 else []),
        "exceptions": [] if size == 72 else [
            "All 75 originals include eight Mages and only seven ordinary hostile arrows. "
            "Battle_Mage and Ganger share start R Missile. The earlier body holds the line, "
            "the later fragile donor offers eight levels. Count this as one pairing.",
        ],
        "excluded": {name: omitted.get(name, "Reassignment beyond the size budget.")
                     for name in identities if name not in first},
        "rejected": [dict(proposal=i, score=score,
                          reason="lower total" if score["total"] < scores[best]["total"]
                          else "later tie") for i, score in enumerate(scores) if i != best],
    }
