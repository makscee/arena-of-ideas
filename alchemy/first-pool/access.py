"""First-pool access proposals. Import build(size, seed). No combat or tower input."""

import csv
import json
from collections import Counter
from math import prod
from pathlib import Path
from random import Random
from typing import NamedTuple

HERE = Path(__file__).resolve().parent
HOUSES = dict(blue="Mages", yellow="Rogues", grey="Robots", pink="Paladins",
              brown="Warriors", teal="Medics", dragon="Dragons", red="Vampires",
              orange="Druids", purple="Warlocks", green="Death")


class Offer(NamedTuple):
    name: str
    trigger: str
    side: str
    ability: str
    level: int


# The first eleven openers keep the small reference's starting kits. The other
# seven offer another timing for early purchases. Never use Random Ally solo.
# The two final columns on potential openers are provisional solo bodies.
OPENERS = """
Fighter       taken    U strength   1 1 7
Keeper        start    U shield     4 2 7
Passer        strike   R shot       1 1 7
Sensor        strike   R expose     1 2 9
Injector      strike   R plague     1 1 6
Physician     start    U vitality   4 2 7
Planter       start    U treant     4 2 6
Gardener      start    U thorns     2 2 7
Digger        start    R split      6 2 7
Taser         strike   R ricochet   2 2 7
Bolla         start    U grow       4 2 6
Folla         taken    U grow       1 1 7
Spore         taken    U treant     1 1 7
Battle_Mage   start    R shot       3 2 7
Virus         start    R plague     2 2 7
Detective     taken    R split      1 2 8
Rod           start    R ricochet   5 2 7
Fungoid       strike   U thorns     1 1 7
"""

EXTRA_OPENERS = """
Crusader      start    U strength   2 2 7
Vixen         strike   R split      1 2 7
Spy           start    R expose     2 2 8
Divinity      strike   U grow       1 1 7
Hand          strike   U strength   1 1 7
Wire          taken    R ricochet   1 2 8
Wizard        taken    R shot       1 1 8
Harvest       strike   U treant     1 1 6
Wither        taken    R plague     1 1 8
Fertilizer    taken    U thorns     1 2 8
Distractor    taken    R expose     2 2 9
"""

# Floor 3 opens every remaining ability and trigger. Keep the two units
# separate for same-colour listeners. Dealt U allows both children of Siphon.
EARLY = """
Coach         start    L strength   5
Caster        dealt    U shot       2
Rose          asummon  U thorns     2
Guardian      ashield  L shield     2
Protector     eshield  U break      3
Famine        adeath   U reanimate  2
Booster       ahp      U vitality   2
Commander     apower   L strength   2
Robber        taken    R rob        3
Nurse         taken    U cleanse    3
Gnat          dealt    U siphon     3
Henchman      start    R bomb       5
Pit           strike   R bone       2
Battery       esummon  U ricochet   3
Sexton        dealt    L shield     2
Fruiter       edeath   U treant     2
Surgeon       dealt    L vitality   2
"""

# Later roles can trade places with the remaining floor 3 slots. Keep Source
# separate from Same even on summons, where a Skeleton can lack a summoner.
RESERVE = """
Master        edeath   U reanimate  3
Morbid        taken    U reanimate  3
Plague_Doctor esummon  U plague     3
Rat           adeath   R plague     2
Rot           dealt    U plague     1
Ruin          strike   U reanimate  2
Zombie_Bat    esummon  R plague     3
Scavenger     apower   U grow       2
Balancer      ahp      U grow       2
Almsgiver     asummon  U thorns     2
Doppelganger  adeath   U treant     2
Director      esummon  R shot       4
Enhancer      dealt    U shot       5
Gaffer        adeath   R shot       2
Ganger        esummon  U shot       2
Doctor        asummon  U vitality   2
Pathologist   dealt    L cleanse    3
Pediatrician  apower   L vitality   2
Prepper       strike   U cleanse    3
Absolver      ahp      U cleanse    3
Sanctifier    adeath   L vitality   2
Mentalist     apower   L cleanse    3
Apostate      taken    R break      4
Balista       dealt    U break      3
Custodian     asummon  U shield     2
King          ashield  U shield     2
Victim        adeath   U shield     3
Pleader       strike   U shield     1
Priest        start    L shield     5
Lightning     dealt    U ricochet   2
Equalizer     adeath   R ricochet   3
Mirror        esummon  R ricochet   4
Addict        dealt    U expose     2
Rogue_Bat     adeath   R rob        3
Saboteur      esummon  U split      3
Trickster     dealt    U split      2
Whistleblower esummon  R expose     3
Deceptor      dealt    U rob        3
Hypnotist     strike   R rob        3
Bat           esummon  R siphon     4
Bloodthinner  taken    R siphon     3
Leech         strike   R siphon     3
Lilith        adeath   R siphon     4
Trimmer       start    R siphon     5
Wane          esummon  U siphon     4
Harbinger     taken    R bone       2
Ritualist     esummon  U bomb       4
Alchemic_Bat  adeath   R bone       2
Cursed        strike   R bomb       3
Hag           adeath   R bomb       2
Mesmerist     dealt    U bomb       3
Syren         taken    R bomb       3
Fodder        dealt    L strength   2
Inciter       adeath   L strength   3
"""

# Spend the first fifteen reassignments on scarce Houses, early alternative
# timings and reactions. Leave the eighth Robot out even at 100.
EXPANSION = set("""Absolver Alchemic_Bat Almsgiver Balancer Crusader Cursed
Divinity Equalizer Hag Hand Inciter Priest Sanctifier Spy Vixen""".split())
OMIT = {
    "Enhancer": "Seven other Mages already fill every legal Missile placement.",
    "Zombie_Bat": "The summoner can be absent. Keep Plague on the new body first.",
    "Lilith": "A killer can be absent or have no extra HP. Keep direct Siphon first.",
    "Redirector": "An eighth Robot would duplicate one of seven legal Ricochet placements.",
}
LATE = {
    "Enhancer": "Reserve the repeated Missile placement for a high-level stack.",
    "Trimmer": "At Battle Start the enemy must have added HP before this random pick.",
    "Wane": "A newborn usually has no bonus HP. Use its summon value for a child on Up or Left.",
}


def _catalogue(size, identities):
    def include(row):
        if row["status"] == "reused":
            return size >= 75 or row["name"] not in OMIT
        return (size == 90 and row["name"] in EXPANSION
                or size == 100 and row["name"] != "Redirector")

    excluded = {name: OMIT.get(name, "No reassignment needed for this size."
                               if size == 72 else "Held for the larger expansion.")
                for name, row in identities.items() if not include(row)}
    groups, bodies = [], {}
    for table in (OPENERS, EXTRA_OPENERS, EARLY, RESERVE):
        group = []
        for line in table.strip().splitlines():
            name, trigger, side, ability, level, *stats = line.split()
            if name in excluded:
                continue
            if stats:
                bodies[name] = tuple(map(int, stats))
            group.append(Offer(name, trigger, side, ability, int(level)))
        groups.append(group)
    if "Almsgiver" not in excluded:
        # Preserve its original blessing of a newborn and give Rose a different
        # recipient. This retains a direct answer to Treant in every size.
        early, reserve = groups[2:]
        i = next(i for i, h in enumerate(early) if h.name == "Rose")
        j = next(j for j, h in enumerate(reserve) if h.name == "Almsgiver")
        early[i], reserve[j] = reserve[j], early[i]._replace(trigger="ahp")
    return groups, bodies, excluded


def _proposal(groups, counts, rng):
    base, extra, early, reserve = groups
    promoted = rng.sample(extra, counts[0] - len(base))
    rest = [h for h in extra + reserve if h not in promoted and h.name not in LATE]
    rng.shuffle(rest)
    first = base + promoted
    second = early + rest[:counts[1] - len(early)]
    rest = rest[counts[1] - len(early):]
    # Give even the least common ability two distinct suppliers by floor 5.
    # Save the unavoidable repeat in larger pools for the last unlock.
    seen = Counter(h.ability for h in first + second)
    third, later = [], []
    for h in rest:
        if seen[h.ability] < 2:
            third.append(h)
            seen[h.ability] += 1
        else:
            later.append(h)
    cut = counts[2] - len(third)
    tiers = first, second, third + later[:cut], later[cut:] + [
        h for h in reserve if h.name in LATE]
    return {h: t for t, row in enumerate(tiers, 1) for h in sorted(row)}


def _access(tiers, rules):
    """Unrerolled shop reach, conditional on visiting each shop in a window."""
    # Each offer samples the unlocked pool independently (run.rs). For two
    # distinct roles, inclusion-exclusion counts finding both in either order.
    # At floor 1 buy one and freeze the other if both appear. From floor 2
    # onward a fresh allowance covers two purchases. Buying through floor 4
    # leaves a fight before a floor 5 fusion. No assumption of combat success.
    shops = []
    for floor in range(1, 7):
        opened = sum(floor >= unlock for unlock in rules["tiers"])
        slots = rules["offers"][min(floor, len(rules["offers"])) - 1]
        shops.append((slots, {h for h, t in tiers.items() if t <= opened}))

    def miss(group, start, end):
        return prod((1 - len(group & pool) / len(pool)) ** slots
                    for slots, pool in shops[start - 1:end])

    def both(a, b, end):
        assert a.isdisjoint(b)
        return 1 - miss(a, 1, end) - miss(b, 1, end) + miss(a | b, 1, end)

    ab = {k: {h for h in tiers if h.ability == k} for k in rules["abilities"]}
    tr = {k: {h for h in tiers if h.trigger == k} for k in rules["triggers"]}
    direct = tr["start"] | tr["strike"] | tr["taken"]
    shots = ab["shot"] | ab["ricochet"] | ab["split"]
    grow = ab["grow"] & direct
    siphon = {h for h in ab["siphon"] if h.side == "U"}
    pairs = {
        "Treant and newborn Thorns": (ab["treant"] & direct, tr["asummon"] & ab["thorns"]),
        "Plague and summon listener": (ab["plague"] & direct, tr["asummon"]),
        "Shield and adjacent listener": (ab["shield"] & (direct | tr["dealt"]), tr["ashield"]),
        "Break into a shot": (ab["break"], shots),
        "Grow and HP listener": (grow, tr["ahp"]),
        "Grow and power listener": (grow, tr["apower"]),
        "Strength and power listener": (ab["strength"] & (direct | tr["dealt"]), tr["apower"]),
        "Vitality and HP listener": (ab["vitality"] & (direct | tr["dealt"]), tr["ahp"]),
        "Revival and youngest sacrifice": (ab["reanimate"], ab["bone"]),
        "Siphon with room for self Vitality": (siphon, ab["vitality"]),
        "Cleanse and HP listener": (ab["cleanse"] - tr["ahp"], tr["ahp"]),
        "Early shot and adjacent damage listener": (shots & direct, tr["dealt"]),
        "Expose into a shot of another colour": (ab["expose"], shots - ab["split"]),
        "Treant and neighbour death listener": (ab["treant"] & direct, tr["adeath"]),
    }
    counters = {
        "remove debuffs": ab["cleanse"],
        "take Shield": ab["break"] | ab["rob"],
        "take bonus HP": ab["siphon"] | ab["rob"],
        "punish a new body": tr["esummon"] & (shots | ab["bomb"] | ab["plague"]),
        "punish a wide board": ab["bomb"] | ab["split"] | ab["ricochet"],
    }

    def window(end):
        metrics = {k: both(a, b, end) for k, (a, b) in pairs.items()}
        metrics.update({k: 1 - miss(g, 1, end) for k, g in counters.items()})
        # Withhold the first available identity. Another offer of that same
        # hero would still stack, so excluding it measures actual alternatives.
        for ability, pool in ab.items():
            first = min(pool, key=lambda h: (tiers[h], h.name))
            metrics["alternate " + ability] = 1 - miss(pool - {first}, 2, end)
        return metrics

    # Give the first four shops twice the weight. Squared miss rates favour
    # improving scarce pairs over adding another copy to abundant roles.
    def loss(metrics):
        return sum((1 - p) ** 2 for p in metrics.values()) / len(metrics)

    early, middle = window(4), window(6)
    return (2 * loss(early) + loss(middle)) / 3, {"through_4": early, "through_6": middle}


def _hero(offer, tier, bodies):
    if tier == 1:
        p, hp = bodies[offer.name]
        level = offer.level
    else:
        # Start near the reference's tier bodies. Survivors need time to
        # answer, and conditional counters still occupy a fighting place.
        p, hp = {2: (3, 9), 3: (3, 11), 4: (4, 13)}[tier]
        if offer.trigger == "taken":
            hp += 2
        if offer.ability in ("cleanse", "rob", "break", "siphon"):
            hp += 1
        elif offer.trigger == "dealt":
            p -= 1
        level = offer.level + (tier - 2)
        if offer.name == "Enhancer":
            level = offer.level
    return dict(name=offer.name, tier=tier, p=p, hp=hp, trigger=offer.trigger,
                side=offer.side, ability=offer.ability, level=level)


def _check(heroes, counts, rules, identities):
    assert [sum(h["tier"] == t for h in heroes) for t in range(1, 5)] == counts
    assert len({h["name"] for h in heroes}) == len(heroes)
    assert sum(identities[h["name"]]["status"] == "reused" for h in heroes) == min(75, len(heroes))
    for key, table in (("ability", "abilities"), ("trigger", "triggers")):
        assert {h[key] for h in heroes if h["tier"] <= 2} == set(rules[table])
    assert min(Counter(h["ability"] for h in heroes if h["tier"] <= 3).values()) >= 2
    repeated = Counter((h["trigger"], h["side"], h["ability"]) for h in heroes)
    assert {k: n for k, n in repeated.items() if n > 1} == (
        {("dealt", "U", "shot"): 2} if len(heroes) > 75 else {})
    assert any(h["ability"] == "siphon" and h["trigger"] == "dealt"
               and h["side"] == "U" and h["tier"] == 2 for h in heroes)
    for h in heroes:
        # content/trial.rs legal_starter and Trigger::target_side.
        t, a = h["trigger"], h["ability"]
        trigger, ability = rules["triggers"][t], rules["abilities"][a]
        target = trigger["sides"][h["side"]]
        foe = (target in ("front", "enemy")
               or target == "same" and t in ("strike", "dealt", "esummon", "eshield")
               or target == "source" and t in ("taken", "adeath", "esummon", "eshield"))
        assert ability["likes"] in ("any", "foe" if foe else "us"), h
        assert trigger.get("colour", ability["colour"]) == ability["colour"], h
        assert HOUSES[ability["colour"]] == identities[h["name"]]["house"], h
        assert h["name"].strip() and not (a == "reanimate" and t == "start"), h
        assert all(1 <= h[k] <= 10**9 for k in ("p", "hp", "level")), h
        if h["tier"] == 1:
            assert t in ("start", "strike", "taken") and target != "ally", h
            assert a not in ("siphon", "break", "rob", "reanimate", "bomb", "bone", "cleanse"), h
            assert t == "start" or a not in ("shield", "vitality"), h


# A first-use reason, a cost or failure case and a later use of the ability.
# The shop never reveals whether a conditional counter will find its target.
USES = {
    "shot": ("Focus damage", "You need to hit several foes", "Follow Expose on Up"),
    "ricochet": ("Reach the back line", "One large target needs a full hit", "Follow Break on Up"),
    "split": ("Hit two bodies", "You want Rob on the same unit", "Follow Missile on Up"),
    "expose": ("Double a follow-up hit", "No hit will follow", "Add Missile on Up"),
    "strength": ("Raise a striker's power", "You need HP first", "Add Shield on Up"),
    "grow": ("Wake HP and power listeners", "You need full power now", "Add Shield on Up"),
    "shield": ("Absorb hits or wake a neighbour", "You need to stop Plague", "Add Strength on Up"),
    "break": ("Convert opposing Shield", "No child and no Shield expected", "Add Missile on Up"),
    "vitality": ("Heal or raise max HP", "You need to clear debuffs", "Follow Siphon on a free Left"),
    "cleanse": ("Remove marks and restore siphoned HP", "No debuffs expected", "Add Grow on Up"),
    "rob": ("Take several bonuses", "No bonuses expected", "Steal before Siphon on Up"),
    "siphon": ("Take unspent bonus HP", "Fresh bodies usually have none", "Add a shot on Up or Right"),
    "treant": ("Add a front body", "You need the existing front to strike", "Add Shield on Up"),
    "thorns": ("Punish attackers", "The recipient rarely takes hits", "Add Vitality on Up"),
    "reanimate": ("Return a fallen ally", "No ally will have fallen yet", "Add Shield on Up"),
    "plague": ("Bypass Shield and raise a Skeleton", "You need immediate damage", "Add Bomb on Up"),
    "bone": ("Cash in the youngest ally's HP", "The youngest is essential", "Add Missile on Up"),
    "bomb": ("Punish a crowded team at death", "The target may die last", "Add Plague on Up"),
}


def _notes(heroes, rules, identities):
    notes = {}
    for h in heroes:
        name, ability = h["name"], h["ability"]
        trigger = rules["triggers"][h["trigger"]]
        buy, skip, fuse = USES[ability]
        notes[name] = dict(
            identity=identities[name],
            first_fight=[trigger["line"], trigger["sides"][h["side"]],
                         rules["abilities"][ability]["name"], h["level"]],
            buy=buy, pass_if=skip, fuse=fuse,
            alternate_donors=[d["name"] for d in heroes
                              if d["ability"] == ability and d["name"] != name],
        )
    return notes


def build(size: int, seed: int) -> tuple[list[dict], dict]:
    if size not in (72, 90, 100):
        raise ValueError("Access supports 72, 90 or 100 heroes")
    rules = json.loads((HERE / "rules.json").read_text(encoding="utf-8"))
    with (HERE / "identities.csv").open(newline="", encoding="utf-8") as file:
        identities = {row["name"]: row for row in csv.DictReader(file)}
    groups, bodies, excluded = _catalogue(size, identities)
    counts = [round(size * ratio) for ratio in (0.25, 0.30, 0.25)]
    counts.append(size - sum(counts))
    rng = Random(seed)
    proposals = []
    for index in range(32):
        tiers = _proposal(groups, counts, rng)
        loss, reach = _access(tiers, rules)
        proposals.append((loss, index, tiers, reach))
    loss, selected, tiers, reach = min(proposals, key=lambda x: (x[0], x[1]))
    heroes = [_hero(h, tier, bodies) for h, tier in tiers.items()]
    _check(heroes, counts, rules, identities)
    repeats = {}
    if size > 75:
        repeats["Caster / Enhancer"] = (
            "Eight required Mages have seven enemy arrows. Start R, Strike R, Taken R, "
            "Dealt U, Enemy Summoned U/R and Adjacent Ally Death R are all used. "
            "Enemy Shield is Paladin-only. Repeat Dealt U only at tier 4 for a "
            "level 5 stack after the tier 2 listener. Count one placement for variety.")
    report = {
        "builder": "access", "rules_version": rules["rules_version"], "size": size,
        "seed": seed, "tier_counts": counts, "proposals": len(proposals), "selected": selected,
        "rationale": [
            "Keep solo openers, all roles by floor 3 and two suppliers per ability by floor 5.",
            "Keep Gnat's Dealt U Siphon above the trigger for a shot Up and self Vitality Left.",
            "Leave same-House listeners separate. Put the Shield or power recipient beside the listener.",
            "Rank by mean squared shop miss rate, weighting shops through floor 4 twice as much as through 6.",
        ],
        "assumptions": [
            "Conditional on reaching the shop. Uniform independent offers, no rerolls, one goal at a time.",
            "Buy one on floor 1 and freeze a second match if needed. Later income covers two buys.",
            "Pair probabilities measure supply. Combat, survival, target availability and fusion are untested.",
            "Alternate donors exclude one earliest supplier and count shops from floor 2.",
            "Bodies are provisional before the common tier 1 search.",
        ],
        "loss": loss, "shop_reach": reach, "excluded": excluded,
        "reserved_for_tier_4": {k: v for k, v in LATE.items() if k not in excluded},
        "repeated_placements": repeats, "heroes": _notes(heroes, rules, identities),
        "rejections": [
            dict(proposal=i, loss=value,
                 reason="Higher weighted shop miss rate" if value > loss else "Later exact tie")
            for value, i, _, _ in proposals if i != selected
        ],
    }
    return heroes, report
