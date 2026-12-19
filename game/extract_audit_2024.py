#!/usr/bin/env python3
"""Reproducible 2024 Arena 1.8.2 (aaa319acf) hero & house audit extractor.

Reads all 101 `assets/ron/heroes/*.unit.ron`, all 17 `assets/ron/houses/*.house.ron`,
and `assets/ron/_.global_settings.ron` directly from git revision `aaa319acf` via
`git archive` (no checkout switch required), audits every hero against `DESIGN.md`
Rebuild decisions, and deterministically generates:
  - `game/assets/data/audit_2024.json` (structured audit consumed by Slices 5 & 6)
  - an optional self-contained HTML visual review catalog (`--html PATH`)

Usage:
  python3 game/extract_audit_2024.py --check
  python3 game/extract_audit_2024.py --write
  python3 game/extract_audit_2024.py --write --html /tmp/arena-2024-audit.html
"""

from __future__ import annotations

import argparse
import ast
import html
import io
import json
import re
import subprocess
import sys
import tarfile
from collections import defaultdict
from pathlib import Path
from typing import Any

# Arena 1.8.2, 11 November 2024 — same revision used by game/import_visuals.py.
REVISION = "aaa319acf7fc1eed930d97959b9982d439a948b6"

GAME_DIR = Path(__file__).resolve().parent
REPO_ROOT = GAME_DIR.parent
VISUALS_DIR = GAME_DIR / "assets" / "visuals"
OUT_JSON = GAME_DIR / "assets" / "data" / "audit_2024.json"
HEROES_JSON = GAME_DIR / "assets" / "data" / "heroes.json"


# ---------------------------------------------------------------------------
# RON parser (reuses the safe AST-based transform from game/import_visuals.py)
# ---------------------------------------------------------------------------

def strip_ron_header(source: str) -> str:
    return re.sub(r"^#!\[[^\]]*\]\s*", "", source).strip()


def parse_ron_safe(source: str) -> ast.AST:
    """Parse RON (including string-keyed maps) into Python AST without touching string literals."""
    source = strip_ron_header(source)
    out: list[str] = []
    i, n = 0, len(source)
    while i < n:
        c = source[i]
        if c == '"':
            j = i + 1
            while j < n and source[j] != '"':
                if source[j] == "\\":
                    j += 1
                j += 1
            out.append(source[i : j + 1])
            i = j + 1
        elif c == "{":
            out.append("Dict(")
            i += 1
        elif c == "}":
            out.append(")")
            i += 1
        elif c == "(":
            prev = "".join(out).rstrip()
            if not prev or not (prev[-1].isalnum() or prev[-1] == "_"):
                out.append("Rec(")
            else:
                out.append("(")
            i += 1
        elif c == ":":
            out.append("=")
            i += 1
        else:
            out.append(c)
            i += 1
    text = "".join(out)
    text = re.sub(
        r'"([^"]+)"\s*=\s*',
        lambda m: f'k_{re.sub(r"[^A-Za-z0-9_]", "_", m.group(1))}=',
        text,
    )
    return ast.parse(text, mode="eval").body


def ron_fields(node: ast.AST) -> dict[str, ast.AST]:
    assert isinstance(node, ast.Call), f"Expected Call, got {type(node)}"
    return {kw.arg: kw.value for kw in node.keywords if kw.arg is not None}


def ron_unwrap_some(node: ast.AST) -> ast.AST | None:
    if isinstance(node, ast.Constant) and node.value is None:
        return None
    if isinstance(node, ast.Name) and node.id == "None":
        return None
    if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id == "Some":
        return node.args[0]
    return node


def ron_str_opt(node: ast.AST) -> str | None:
    inner = ron_unwrap_some(node)
    if inner is None:
        return None
    return str(ast.literal_eval(inner))


def ron_unparse(node: ast.AST) -> str:
    """Canonical readable RON-style string for an AST expression node."""
    s = ast.unparse(node)
    # Restore `Rec(...)` to `(...)` for clean display
    s = re.sub(r"\bRec\(", "(", s)
    return s


# ---------------------------------------------------------------------------
# Git archive reader (direct from aaa319acf)
# ---------------------------------------------------------------------------

def load_2024_archive() -> tuple[dict[str, str], dict[str, str], str]:
    archive = subprocess.check_output(
        [
            "git",
            "archive",
            REVISION,
            "assets/ron/heroes",
            "assets/ron/houses",
            "assets/ron/_.global_settings.ron",
        ],
        cwd=REPO_ROOT,
    )
    heroes: dict[str, str] = {}
    houses: dict[str, str] = {}
    global_settings = ""
    with tarfile.open(fileobj=io.BytesIO(archive)) as tf:
        for member in tf.getmembers():
            if not member.isfile():
                continue
            f = tf.extractfile(member)
            assert f is not None
            content = f.read().decode("utf-8")
            if member.name.startswith("assets/ron/heroes/") and member.name.endswith(".unit.ron"):
                heroes[member.name] = content
            elif member.name.startswith("assets/ron/houses/") and member.name.endswith(".house.ron"):
                houses[member.name] = content
            elif member.name == "assets/ron/_.global_settings.ron":
                global_settings = content
    return dict(sorted(heroes.items())), dict(sorted(houses.items())), global_settings


def parse_global_settings(source: str) -> dict[str, Any]:
    root = ron_fields(parse_ron_safe(source))
    settings = ron_fields(root["settings"])
    arena = ron_fields(settings["arena"])
    battle = ron_fields(settings["battle"])
    return {
        "season": ast.literal_eval(settings["season"]),
        "team_slots": ast.literal_eval(arena["team_slots"]),
        "lives_initial": ast.literal_eval(arena["lives_initial"]),
        "fatigue_start": ast.literal_eval(battle["fatigue_start"]),
        "summon_limit": ast.literal_eval(battle["summon_limit"]),
    }


def parse_house(path: str, source: str) -> dict[str, Any]:
    f = ron_fields(parse_ron_safe(source))
    name = ast.literal_eval(f["name"])
    color_node = f["color"]
    if isinstance(color_node, ast.Call) and color_node.args:
        color = ast.literal_eval(color_node.args[0])
    else:
        color = ast.literal_eval(color_node)

    statuses = []
    if "statuses" in f:
        for st in f["statuses"].elts:  # type: ignore[attr-defined]
            sf = ron_fields(st)
            statuses.append(
                {
                    "name": ast.literal_eval(sf["name"]),
                    "description": ast.literal_eval(sf["description"]).replace("\n", " "),
                    "polarity": ast.literal_eval(sf["polarity"]),
                    "trigger_raw": ron_unparse(sf["trigger"]),
                }
            )

    abilities = []
    if "abilities" in f:
        for ab in f["abilities"].elts:  # type: ignore[attr-defined]
            af = ron_fields(ab)
            abilities.append(
                {
                    "name": ast.literal_eval(af["name"]),
                    "description": ast.literal_eval(af["description"]).replace("\n", " "),
                    "effect_raw": ron_unparse(af["effect"]),
                }
            )

    summons = []
    if "summons" in f:
        for su in f["summons"].elts:  # type: ignore[attr-defined]
            uf = ron_fields(su)
            summon_rec: dict[str, Any] = {
                "name": ast.literal_eval(uf["name"]),
                "power_2024": ast.literal_eval(uf["pwr"]),
                "health_2024": ast.literal_eval(uf["hp"]),
                "houses": ast.literal_eval(uf["houses"]),
            }
            if "trigger" in uf:
                summon_rec["trigger_raw"] = ron_unparse(uf["trigger"])
            summons.append(summon_rec)

    return {
        "name": name,
        "file": path,
        "color": color,
        "statuses": statuses,
        "abilities": abilities,
        "summons": summons,
    }


# ---------------------------------------------------------------------------
# Rebuild rules & taxonomy (strictly derived from DESIGN.md + AGENTS.md)
# ---------------------------------------------------------------------------

# The 9 Tier 1 heroes already approved by Maks in DESIGN.md (games#119-#126).
APPROVED_TIER1: dict[str, dict[str, Any]] = {
    "Fighter": {
        "power": 2,
        "health": 5,
        "trigger": "AfterStrike",
        "target": "Owner",
        "effect": {"name": "Strength", "value": 1},
        "bucket": "B",
        "adaptation_diff": [
            "Trigger: BeforeStrike -> AfterStrike (no Before Strike in rebuild; requires survival, DESIGN.md).",
            "Approved Tier 1 roster (games#119, games#124, provisional stats 2/5).",
        ],
    },
    "Prepper": {
        "power": 3,
        "health": 2,
        "trigger": "EnemyDeath",
        "target": "Owner",
        "effect": {"name": "Vitality", "value": 1},
        "bucket": "B",
        "adaptation_diff": [
            "Maks-approved Tier 1 rebuild design (games#119, DESIGN.md): replaced BattleStart + FrontAlly + ally-count scaling with EnemyDeath + Owner + Vitality 1 (provisional stats 3/2).",
        ],
    },
    "Syren": {
        "power": 3,
        "health": 3,
        "trigger": "AllyDeath",
        "target": "FrontEnemy",
        "effect": {"name": "Weakness", "value": 1},
        "bucket": "B",
        "adaptation_diff": [
            "Maks-approved Tier 1 rebuild design (games#120, DESIGN.md): replaced BeforeStrike + TriggerTarget with AllyDeath + FrontEnemy + Weakness 1 (provisional stats 3/3).",
        ],
    },
    "Sensor": {
        "power": 2,
        "health": 4,
        "trigger": "AfterStrike",
        "target": "TriggerTarget",
        "effect": {"name": "Expose", "value": 1},
        "bucket": "A",
        "adaptation_diff": [],
    },
    "Hypnotist": {
        "power": 3,
        "health": 4,
        "trigger": "AfterStrike",
        "target": "TriggerTarget",
        "effect": {"name": "Amnesia", "value": 1},
        "bucket": "A",
        "adaptation_diff": [],
    },
    "Rot": {
        "power": 1,
        "health": 5,
        "trigger": "AfterStrike",
        "target": "RandomEnemy",
        "effect": {"name": "Decay", "value": 1},
        "bucket": "A",
        "adaptation_diff": [],
    },
    "Caster": {
        "power": 4,
        "health": 1,
        "trigger": "AllyDeath",
        "target": "Caster",
        "effect": {"name": "MagicMissile", "value": 2},
        "bucket": "B",
        "adaptation_diff": [
            "Target: TargetStateLast(LastAttacker) -> Caster (killer role on AllyDeath, DESIGN.md games#111/#112).",
            "Approved Tier 1 roster (games#119, games#124, provisional stats 4/1).",
        ],
    },
    "Apostate": {
        "power": 3,
        "health": 3,
        "trigger": "AllyDeath",
        "target": "FrontAlly",
        "effect": {"name": "Shield", "value": 1},
        "bucket": "A",
        "adaptation_diff": [],
    },
    "Cursed": {
        "power": 2,
        "health": 3,
        "trigger": "Death",
        "target": "Caster",
        "effect": {"name": "Weakness", "value": 2},
        "bucket": "B",
        "adaptation_diff": [
            "Trigger: BeforeDeath -> Death (canonical rebuild own-death trigger name).",
            "Target: OwnerStateLast(LastAttacker) -> Caster (killer role on Death, DESIGN.md games#111/#112).",
            "Effect value: Weakness 5 -> Weakness 2 per DESIGN.md Tier 1 first balance pass (games#124, provisional stats 2/3).",
        ],
    },
}

TIER1_TRIGGERS = {"AfterStrike", "Death", "AllyDeath", "EnemyDeath"}
TIER1_TARGETS = {"Owner", "TriggerTarget", "Caster", "FrontAlly", "FrontEnemy", "RandomEnemy"}
TIER1_EFFECTS = {"Strength", "Vitality", "Shield", "MagicMissile", "Weakness", "Expose", "Decay", "Amnesia"}

ENGINE_TRIGGERS = {
    "AfterStrike",
    "Death",
    "AllyDeath",
    "EnemyDeath",
    "AllySummon",
    "EnemySummon",
    "DamageReceived",
    "DamageDealt",
    "StatusReceived",
}
ENGINE_TARGETS = {"Owner", "TriggerTarget", "Caster", "FrontAlly", "FrontEnemy", "RandomEnemy"}
ENGINE_EFFECTS = {
    "Strength",
    "Vitality",
    "Shield",
    "MagicMissile",
    "Weakness",
    "Expose",
    "Decay",
    "Amnesia",
}

TRIGGER_METADATA: dict[str, dict[str, Any]] = {
    "AfterStrike": {
        "display": "After Strike",
        "tier_min": 1,
        "in_engine": True,
        "notes": "Requires survival; only strike trigger in rebuild (DESIGN.md).",
    },
    "Death": {
        "display": "Death",
        "tier_min": 1,
        "in_engine": True,
        "notes": "Owner dies (2024 name: BeforeDeath).",
    },
    "AllyDeath": {
        "display": "Ally Death",
        "tier_min": 1,
        "in_engine": True,
        "notes": "Another allied unit dies; TriggerTarget=fallen ally, Caster=killer.",
    },
    "EnemyDeath": {
        "display": "Enemy Death",
        "tier_min": 1,
        "in_engine": True,
        "notes": "An enemy unit dies; TriggerTarget=fallen enemy, Caster=killer (Prepper).",
    },
    "AllySummon": {
        "display": "Ally Summon",
        "tier_min": 2,
        "in_engine": True,
        "notes": "An allied unit is summoned; TriggerTarget=summoned ally, Caster=summoner.",
    },
    "EnemySummon": {
        "display": "Enemy Summon",
        "tier_min": 2,
        "in_engine": True,
        "notes": "An enemy unit is summoned; TriggerTarget=summoned enemy, Caster=summoner.",
    },
    "DamageReceived": {
        "display": "Damage Received",
        "tier_min": 2,
        "in_engine": True,
        "notes": "Owner takes >0 damage (2024: AfterDamageTaken); used by Thorns status. No Bucket A+B hero uses it directly yet (Virus is blocked only by Plague).",
    },
    "DamageDealt": {
        "display": "Damage Dealt",
        "tier_min": 2,
        "in_engine": True,
        "notes": "Owner deals >0 damage (2024: AfterDamageDealt); TriggerTarget=victim, Caster=Self.",
    },
    "StatusReceived": {
        "display": "Status Received (Debuff)",
        "tier_min": 2,
        "in_engine": True,
        "notes": "In 2024 all 3 StatusReceived heroes used StatusReceived(None, Some(-1)) (negative polarity / debuff only). Slice 5 must filter to negative-polarity statuses (or avoid self/ally buff triggers) so Absolver cannot self-loop and Passer never shoots buffing allies.",
    },
}

TARGET_METADATA: dict[str, dict[str, Any]] = {
    "Owner": {
        "display": "Self",
        "tier_min": 1,
        "in_engine": True,
        "multi_target": False,
        "stat_based": False,
        "notes": "The reacting unit itself (or its dying slot for Death replacement summons).",
    },
    "TriggerTarget": {
        "display": "Trigger Target",
        "tier_min": 1,
        "in_engine": True,
        "multi_target": False,
        "stat_based": False,
        "notes": "Contextual unit the triggering event happened to (DESIGN.md table).",
    },
    "Caster": {
        "display": "Caster",
        "tier_min": 1,
        "in_engine": True,
        "multi_target": False,
        "stat_based": False,
        "notes": "Contextual unit that caused the triggering event (killer, summoner, attacker, status source).",
    },
    "FrontAlly": {
        "display": "Front Ally",
        "tier_min": 1,
        "in_engine": True,
        "multi_target": False,
        "stat_based": False,
        "notes": "First living ally in lineup order (skips dead units, DESIGN.md games#113).",
    },
    "FrontEnemy": {
        "display": "Front Enemy",
        "tier_min": 1,
        "in_engine": True,
        "multi_target": False,
        "stat_based": False,
        "notes": "First living enemy in lineup order (skips dead units, DESIGN.md games#113).",
    },
    "RandomEnemy": {
        "display": "Random Enemy",
        "tier_min": 1,
        "in_engine": True,
        "multi_target": False,
        "stat_based": False,
        "notes": "One living enemy chosen uniformly via battle RNG.",
    },
    "RandomAlly": {
        "display": "Random Ally",
        "tier_min": 2,
        "in_engine": False,
        "multi_target": False,
        "stat_based": False,
        "notes": "One living ally (including Self, matching 2024 RandomUnit(AllAllyUnits)) chosen via battle RNG.",
    },
    "TwoRandomEnemies": {
        "display": "2 Random Enemies",
        "tier_min": 2,
        "in_engine": False,
        "multi_target": True,
        "stat_based": False,
        "notes": "Up to 2 distinct living enemies chosen via battle RNG (2024 RandomUnitSubset(2, AllEnemyUnits), Vixen).",
    },
    "AdjacentAllies": {
        "display": "Adjacent Allies",
        "tier_min": 2,
        "in_engine": False,
        "multi_target": True,
        "stat_based": False,
        "notes": "Immediate living neighbors on either side of owner in the living lineup (skips dead units, DESIGN.md games#113, Sanctifier).",
    },
    "AllAllies": {
        "display": "All Allies",
        "tier_min": 2,
        "in_engine": False,
        "multi_target": True,
        "stat_based": False,
        "notes": "All living allied units including Self (2024 AllAllyUnits, Pathologist).",
    },
    "AllEnemies": {
        "display": "All Enemies",
        "tier_min": 2,
        "in_engine": False,
        "multi_target": True,
        "stat_based": False,
        "notes": "All living enemy units (2024 AllEnemyUnits, Hag, Ruin).",
    },
    "AllUnits": {
        "display": "All Units",
        "tier_min": 2,
        "in_engine": False,
        "multi_target": True,
        "stat_based": False,
        "notes": "All living units on both teams (2024 AllUnits, Mentalist).",
    },
}

EFFECT_METADATA: dict[str, dict[str, Any]] = {
    "Strength": {
        "house": "Warriors",
        "kind": "status",
        "polarity": 1,
        "tier_min": 1,
        "in_engine": True,
        "description": "+{n} PWR status.",
    },
    "Vitality": {
        "house": "Medics",
        "kind": "status",
        "polarity": 1,
        "tier_min": 1,
        "in_engine": True,
        "description": "+{n} HP status.",
    },
    "Weakness": {
        "house": "Witches",
        "kind": "status",
        "polarity": -1,
        "tier_min": 1,
        "in_engine": True,
        "description": "-{n} PWR status.",
    },
    "Expose": {
        "house": "Rogues",
        "kind": "status",
        "polarity": -1,
        "tier_min": 1,
        "in_engine": True,
        "description": "+{n} incoming damage per hit status.",
    },
    "Amnesia": {
        "house": "Meta",
        "kind": "instant",
        "polarity": 0,
        "tier_min": 1,
        "in_engine": True,
        "description": "Reduce every active status on target (positive and negative) by up to {n} charges.",
    },
    "Decay": {
        "house": "Death Knights",
        "kind": "status",
        "polarity": -1,
        "tier_min": 1,
        "in_engine": True,
        "description": "-{n} HP status.",
    },
    "MagicMissile": {
        "house": "Mages",
        "kind": "damage",
        "polarity": 0,
        "tier_min": 1,
        "in_engine": True,
        "description": "Deal {n} direct damage to target.",
    },
    "Shield": {
        "house": "Paladins",
        "kind": "status",
        "polarity": 1,
        "tier_min": 1,
        "in_engine": True,
        "description": "Absorb up to {n} incoming damage (consumed as absorbed).",
    },
    "Blessing": {
        "house": "Holy",
        "kind": "status",
        "polarity": 1,
        "tier_min": 2,
        "in_engine": False,
        "description": "+{n} PWR and +{n} HP as a single positive status (DESIGN.md games#117).",
    },
    "Growth": {
        "house": "Dragons",
        "kind": "status",
        "polarity": 1,
        "tier_min": 2,
        "in_engine": False,
        "description": "+{n} PWR and +{n} HP Dragons status (same stat delta as Blessing with distinct status identity).",
    },
    "Thorns": {
        "house": "Druids",
        "kind": "status",
        "polarity": 1,
        "tier_min": 2,
        "in_engine": False,
        "description": "Positive status: when taking >0 damage, deal {charges} damage back to the attacker.",
    },
    "Petrify": {
        "house": "Alchemists",
        "kind": "status",
        "polarity": -1,
        "tier_min": 2,
        "in_engine": False,
        "description": "Negative status: on next incoming damage, deal floor(remaining_hp / 2) bonus damage and consume 1 charge.",
    },
    "Mend": {
        "house": "Medics",
        "kind": "heal",
        "polarity": 0,
        "tier_min": 2,
        "in_engine": False,
        "description": "Heal target for owner's current PWR + {bonus} missing HP (clamped to max HP; 2024 bonus = charges - 1).",
    },
    "Siphon": {
        "house": "Vampires",
        "kind": "drain",
        "polarity": -1,
        "tier_min": 2,
        "in_engine": False,
        "description": "Drain k = min(target.hp, {n}) HP from target (-k HP negative status 'Siphoned Out') and grant +k HP positive status ('Siphon HP') to owner.",
    },
    "Charge": {
        "house": "Robots",
        "kind": "instant",
        "polarity": 0,
        "tier_min": 2,
        "in_engine": False,
        "description": "Increase every active status on target by +{n} charges (mirror of Amnesia, snapshot-based).",
    },
    "Rob": {
        "house": "Rogues",
        "kind": "steal",
        "polarity": 0,
        "tier_min": 2,
        "in_engine": False,
        "description": "Steal up to {n} charges of every positive-polarity status from target onto owner (snapshot-based).",
    },
    "SummonGuardianAngel": {
        "house": "Paladins",
        "kind": "summon",
        "polarity": 0,
        "tier_min": 2,
        "in_engine": False,
        "description": "Summon Guardian Angel (2024 base 10/1 with Shield 1) in front of living target or at dying target's slot on target's side (DESIGN.md Summons).",
    },
    "SummonTreant": {
        "house": "Druids",
        "kind": "summon",
        "polarity": 0,
        "tier_min": 2,
        "in_engine": False,
        "description": "Summon Treant (2024 base 0/3 with Thorns 3) in front of living target or at dying target's slot on target's side (DESIGN.md Summons).",
    },
}

BUCKET_C_DEFERRED_SELECTORS = [
    {
        "name": "LastAlly",
        "raw_2024": "MaxUnit(Context(Slot), AllAllyUnits)",
        "tier_min": 2,
        "heroes": ["Booster"],
        "why_deferred": "Only appears on TurnEnd hero Booster in 2024.",
    },
    {
        "name": "LastEnemy",
        "raw_2024": "MaxUnit(Context(Slot), AllEnemyUnits)",
        "tier_min": 2,
        "heroes": ["Harbinger"],
        "why_deferred": "Only appears on OnceAfter + Doom hero Harbinger in 2024.",
    },
    {
        "name": "HighestHpEnemy",
        "raw_2024": "MaxUnit(OwnerState(Hp), AllEnemyUnits)",
        "tier_min": 2,
        "heroes": ["Trimmer"],
        "why_deferred": "Only appears on BattleStart hero Trimmer in 2024 (stat-based selector example in DESIGN.md games#115).",
    },
    {
        "name": "HighestPwrEnemy",
        "raw_2024": "MaxUnit(OwnerState(Pwr), AllEnemyUnits)",
        "tier_min": 2,
        "heroes": ["Balancer"],
        "why_deferred": "Only appears on BattleStart hero Balancer in 2024 (note: 2024 display label had typo 'enemy with max {Hp}' while code used OwnerState(Pwr)).",
    },
    {
        "name": "AllOtherUnits",
        "raw_2024": "AllOtherUnits",
        "tier_min": 2,
        "heroes": ["Lilith"],
        "why_deferred": "Only appears on BattleStart hero Lilith in 2024.",
    },
    {
        "name": "RandomAdjacentAlly",
        "raw_2024": "RandomUnit(AdjacentUnits)",
        "tier_min": 2,
        "heroes": ["Doppelganger", "Ritualist"],
        "why_deferred": "Only appears on BattleStart heroes Doppelganger (Full Copy) and Ritualist (Ritual) in 2024.",
    },
    {
        "name": "StatusFilteredSelectors",
        "raw_2024": "FilterStatusUnits(...) / FilterNoStatusUnits(...)",
        "tier_min": 2,
        "heroes": ["Balista", "Digger", "Divinity", "Guardian", "King", "Physician", "Plague_Doctor", "Wane", "Wither"],
        "why_deferred": "Only appear on TurnEnd / Period(TurnEnd) heroes in 2024 and couple target selection to a specific house status.",
    },
]


def parse_use_ability(expr_str: str) -> tuple[str, int] | None:
    m = re.fullmatch(r"UseAbility\('([^']+)',\s*(-?\d+)\)", expr_str)
    if not m:
        return None
    return m.group(1), int(m.group(2))


def audit_hero(
    name: str,
    slug: str,
    source_file: str,
    house: str,
    house_color: str,
    power: int,
    health: int,
    rarity: int,
    triggers_raw: list[str],
    targets_raw: list[str],
    target_labels: list[str | None],
    effects_raw: list[str],
    effect_labels: list[str | None],
    abilities_by_name: dict[str, dict[str, Any]],
) -> dict[str, Any]:
    ability_name = None
    ability_offset = None
    ability_lvl1_value = None
    ability_desc = None
    if len(effects_raw) == 1:
        parsed_ab = parse_use_ability(effects_raw[0])
        if parsed_ab is not None:
            ability_name, ability_offset = parsed_ab
            ability_lvl1_value = 1 + ability_offset
            if ability_name in abilities_by_name:
                ability_desc = abilities_by_name[ability_name]["description"]

    original_2024 = {
        "power": power,
        "health": health,
        "rarity": rarity,
        "triggers": triggers_raw,
        "targets": targets_raw,
        "target_labels": target_labels,
        "effects": effects_raw,
        "effect_labels": effect_labels,
        "ability_name": ability_name,
        "ability_base_offset": ability_offset,
        "ability_lvl1_value": ability_lvl1_value,
        "ability_description": ability_desc,
    }

    # Check approved Tier 1 heroes first (explicitly decided by Maks in DESIGN.md).
    if name in APPROVED_TIER1:
        spec = APPROVED_TIER1[name]
        return {
            "name": name,
            "slug": slug,
            "visual": f"{slug}.expr",
            "source_file": source_file,
            "house": house,
            "house_color": house_color,
            "approved_tier1": True,
            "original_2024": original_2024,
            "bucket": spec["bucket"],
            "min_tier": 1,
            "rebuild": {
                "trigger": spec["trigger"],
                "trigger_filter": None,
                "target": spec["target"],
                "effect": spec["effect"],
                "tier1_approved_stats": {"power": spec["power"], "health": spec["health"]},
            },
            "adaptation_diff": list(spec["adaptation_diff"]),
            "conflict_categories": [],
            "conflict_reason": None,
        }

    # Evaluate every component strictly against DESIGN.md Rebuild decisions.
    conflicts: list[str] = []
    conflict_notes: list[str] = []
    adaptations: list[str] = []

    # 1. Trigger audit
    assert len(triggers_raw) == 1, f"{name}: unexpected trigger list {triggers_raw}"
    trig_raw = triggers_raw[0]
    rebuild_trigger: str | None = None
    trigger_filter: str | None = None

    if trig_raw == "AfterStrike":
        rebuild_trigger = "AfterStrike"
    elif trig_raw == "BeforeDeath":
        rebuild_trigger = "Death"
    elif trig_raw == "AllyDeath":
        rebuild_trigger = "AllyDeath"
    elif trig_raw == "AllySummon":
        rebuild_trigger = "AllySummon"
    elif trig_raw == "EnemySummon":
        rebuild_trigger = "EnemySummon"
    elif trig_raw == "AfterDamageTaken":
        rebuild_trigger = "DamageReceived"
    elif trig_raw == "AfterDamageDealt":
        rebuild_trigger = "DamageDealt"
    elif trig_raw == "StatusReceived(None, Some(-1))":
        rebuild_trigger = "StatusReceived"
        trigger_filter = "negative_polarity"
        adaptations.append(
            "Trigger: StatusReceived(None, Some(-1)) -> StatusReceived (negative-polarity / debuff filter so buffs never self-loop or friendly-fire)."
        )
    elif trig_raw == "BeforeStrike":
        rebuild_trigger = "AfterStrike"
        adaptations.append(
            "Trigger: BeforeStrike -> AfterStrike (no Before Strike in rebuild; requires survival, DESIGN.md)."
        )
    elif trig_raw == "BattleStart":
        conflicts.append("forbidden_trigger:battle_start")
        conflict_notes.append(
            "Uses BattleStart trigger, forbidden by DESIGN.md ('No Battle Start or Before Strike'); no unambiguous replacement trigger without Maks's design."
        )
    elif trig_raw == "TurnEnd":
        conflicts.append("forbidden_trigger:turn_end")
        conflict_notes.append(
            "Uses automatic TurnEnd cast, forbidden by DESIGN.md ('React to something that happened. No automatic every-turn casts')."
        )
    elif trig_raw.startswith("Period("):
        conflicts.append("forbidden_trigger:periodic_timer")
        conflict_notes.append(
            f"Uses periodic counter trigger {trig_raw}, forbidden by DESIGN.md ('No automatic every-turn casts or periodic variants')."
        )
    elif trig_raw.startswith("OnceAfter("):
        conflicts.append("forbidden_trigger:once_after_timer")
        conflict_notes.append(
            f"Uses one-shot/turn countdown trigger {trig_raw}, outside rebuild orthogonal event triggers."
        )
    elif trig_raw == "AnyDeath":
        conflicts.append("covering_trigger:any_death")
        conflict_notes.append(
            "Uses AnyDeath, which strictly covers AllyDeath and EnemyDeath and fails trigger-pair independence (DESIGN.md Strike and triggers #4)."
        )
    elif trig_raw.startswith("AllyUsedAbility("):
        conflicts.append("ability_coupled_trigger")
        conflict_notes.append(
            f"Uses ability-specific trigger {trig_raw}, coupled to one named house ability rather than an orthogonal event trigger."
        )
    elif trig_raw.startswith("If("):
        conflicts.append("conditional_covering_trigger")
        conflict_notes.append(
            f"Uses conditional compound trigger {trig_raw} ('last ally died'), strictly covered by AllyDeath (fails trigger-pair independence)."
        )
    else:
        conflicts.append("unknown_trigger")
        conflict_notes.append(f"Unhandled 2024 trigger: {trig_raw}.")

    # 2. Target audit
    rebuild_target: str | None = None
    if len(targets_raw) == 0:
        # Special case: Spore (BeforeDeath, empty target, Summon Treant) mirrors Victim (BeforeDeath, Owner, Summon Guardian Angel).
        if name == "Spore":
            rebuild_target = "Owner"
            adaptations.append(
                "Target: empty targets [] -> Owner (Self) per DESIGN.md Summons ('A dying target leaves its position to the summon', matching Victim's explicit Owner target)."
            )
        else:
            conflicts.append("empty_target_slot")
            conflict_notes.append(
                "Has empty target slot targets: [], violating DESIGN.md Targeting (games#104: every hero must supply three interchangeable components)."
            )
    elif len(targets_raw) > 1:
        conflicts.append("multi_selector_slot")
        conflict_notes.append(
            f"Specifies {len(targets_raw)} separate target selectors ({', '.join(targets_raw)}) in one unfused hero slot."
        )
    else:
        targ_raw = targets_raw[0]
        target_map = {
            "Owner": "Owner",
            "Target": "TriggerTarget",
            "Caster": "Caster",
            "SlotUnit(I(0))": "FrontAlly",
            "WithVar(Faction, OppositeFaction, SlotUnit(I(0)))": "FrontEnemy",
            "RandomUnit(AllEnemyUnits)": "RandomEnemy",
            "RandomUnit(AllAllyUnits)": "RandomAlly",
            "RandomUnitSubset(I(2), AllEnemyUnits)": "TwoRandomEnemies",
            "AdjacentUnits": "AdjacentAllies",
            "AllAllyUnits": "AllAllies",
            "AllEnemyUnits": "AllEnemies",
            "AllUnits": "AllUnits",
        }
        if targ_raw in target_map:
            rebuild_target = target_map[targ_raw]
        elif targ_raw in ("TargetStateLast(LastAttacker)", "OwnerStateLast(LastAttacker)"):
            rebuild_target = "Caster"
            adaptations.append(
                f"Target: {targ_raw} -> Caster (killer role on death trigger, DESIGN.md games#111/#112)."
            )
        elif targ_raw == "MaxUnit(OwnerState(Hp), AllEnemyUnits)":
            rebuild_target = "HighestHpEnemy"
        elif targ_raw == "MaxUnit(OwnerState(Pwr), AllEnemyUnits)":
            rebuild_target = "HighestPwrEnemy"
            if target_labels and target_labels[0] and "Hp" in target_labels[0]:
                conflict_notes.append(
                    "Note: 2024 RON code selects MaxUnit(OwnerState(Pwr)) while its display text says 'enemy with max {Hp}'."
                )
        elif targ_raw == "MaxUnit(Context(Slot), AllAllyUnits)":
            rebuild_target = "LastAlly"
        elif targ_raw == "MaxUnit(Context(Slot), AllEnemyUnits)":
            rebuild_target = "LastEnemy"
        elif targ_raw == "AllOtherUnits":
            rebuild_target = "AllOtherUnits"
        elif targ_raw == "RandomUnit(AdjacentUnits)":
            rebuild_target = "RandomAdjacentAlly"
        elif "FilterStatusUnits(" in targ_raw or "FilterNoStatusUnits(" in targ_raw:
            conflicts.append("status_coupled_selector")
            conflict_notes.append(
                f"Uses status-filtered selector {targ_raw}, coupling targeting to a specific house status."
            )
        else:
            conflicts.append("unknown_target")
            conflict_notes.append(f"Unhandled 2024 target selector: {targ_raw}.")

    # 3. Effect audit (checking both the hero RON and the referenced house ability!)
    rebuild_effect: dict[str, Any] | None = None
    if len(effects_raw) != 1:
        conflicts.append("multi_effect_slot")
        if any("AbilityStateAddVar(" in e for e in effects_raw):
            conflicts.append("custom_effect:global_ability_modifier")
        conflict_notes.append(
            f"Specifies {len(effects_raw)} effects ({'; '.join(effects_raw)}) in one unfused hero."
        )
    else:
        eff_raw = effects_raw[0]
        if ability_name is not None and ability_offset is not None:
            lvl1_val = 1 + ability_offset
            clean_abilities = {
                "Strength": ("Strength", lvl1_val),
                "Vitality": ("Vitality", lvl1_val),
                "Weakness": ("Weakness", lvl1_val),
                "Expose": ("Expose", lvl1_val),
                "Amnesia": ("Amnesia", lvl1_val),
                "Decay": ("Decay", lvl1_val),
                "Magic Missile": ("MagicMissile", lvl1_val),
                "Shield": ("Shield", lvl1_val),
                "Blessing": ("Blessing", lvl1_val),
                "Grow": ("Growth", lvl1_val),
                "Thorns": ("Thorns", lvl1_val),
                "Petrify": ("Petrify", lvl1_val),
                "Siphon": ("Siphon", lvl1_val),
                "Charge": ("Charge", lvl1_val),
                "Rob": ("Rob", lvl1_val),
            }
            if ability_name in clean_abilities:
                ename, eval_n = clean_abilities[ability_name]
                rebuild_effect = {"name": ename, "value": eval_n}
            elif ability_name == "Mend":
                rebuild_effect = {"name": "Mend", "value": ability_offset}
            elif ability_name == "Summon Guardian Angel":
                rebuild_effect = {"name": "SummonGuardianAngel", "value": lvl1_val}
            elif ability_name == "Summon Treant":
                rebuild_effect = {"name": "SummonTreant", "value": 3}
            elif ability_name == "Betray":
                conflicts.append("internal_target_picking:betray")
                conflict_notes.append(
                    "House ability Betray internally selects AdjacentUnits of the target (WithOwner(Target, WithTarget(AdjacentUnits, Damage))), violating DESIGN.md Targeting (games#104)."
                )
            elif ability_name == "Plague":
                conflicts.append("deferred_mechanic:plague")
                conflict_notes.append(
                    "House status Plague relies on a forbidden TurnEnd periodic damage tick plus an OppositeFaction death-summon (Skeleton) that overrides target-based summon placement."
                )
            elif ability_name == "Doom":
                conflicts.append("deferred_mechanic:doom")
                conflict_notes.append(
                    "House status Doom relies on a 5-turn TurnEnd countdown timer then kills owner and summons Doomguard; DESIGN.md explicitly leaves how Doom counts down open for Maks."
                )
            elif ability_name == "Ritual":
                conflicts.append("deferred_mechanic:ritual")
                conflict_notes.append(
                    "House ability Ritual is a custom multi-step sacrifice (If Hp > Dmg: kill self + kill target + summon 10/10 Doomguard on target's faction) with unresolved multi-target fusion semantics."
                )
            elif ability_name == "Full Copy":
                conflicts.append("deferred_mechanic:full_copy")
                conflict_notes.append(
                    "House ability Full Copy overwrites owner's vars, statuses, and triggers with target's; simultaneous-wave mutual copy and multi-target fusion ordering remain open for Maks."
                )
            else:
                conflicts.append("unknown_ability")
                conflict_notes.append(f"Unhandled house ability: {ability_name}.")
        else:
            # Inline custom effect (not a single UseAbility)
            if "Repeat(" in eff_raw and "WithTarget(" in eff_raw:
                conflicts.append("internal_target_picking:repeat_random")
                conflict_notes.append(
                    "Effect internally rolls RandomUnit(AllEnemyUnits) 3 times inside Repeat(3, WithTarget(...)), violating DESIGN.md Targeting (games#104)."
                )
            elif "Repeat(" in eff_raw:
                conflicts.append("custom_effect:repeat_summon")
                conflict_notes.append(
                    f"Effect uses inline Repeat loop ({eff_raw}) rather than a single orthogonal component."
                )
            elif "AbilityStateAddVar(" in eff_raw:
                conflicts.append("custom_effect:global_ability_modifier")
                conflict_notes.append(
                    f"Mutates global team ability state ({eff_raw}) instead of acting on resolved targets (games#104)."
                )
            elif "StateAddVar(" in eff_raw:
                conflicts.append("custom_effect:stateful_counter")
                conflict_notes.append(
                    "Tracks mutable per-unit activation cap (max 4 charges) inside the effect to avoid infinite AllyDeath -> Summon Treant loops."
                )
            elif "ListCount(" in eff_raw:
                conflicts.append("custom_effect:dynamic_unit_count_scaling")
                conflict_notes.append(
                    f"Scales ability level dynamically by board count ({eff_raw}) inside the effect."
                )
            elif "StealStatus(" in eff_raw or "ClearStatus(" in eff_raw:
                conflicts.append("custom_effect:single_status_manipulation")
                conflict_notes.append(
                    f"Custom inline status manipulation ({eff_raw}) tied to one specific house status."
                )
            elif eff_raw in ("Damage", "WithVar(Value, Context(Lvl), Damage)"):
                conflicts.append("custom_effect:raw_damage")
                conflict_notes.append(
                    f"Inline raw damage expression ({eff_raw}) outside house ability catalog."
                )
            else:
                conflicts.append("custom_effect:inline")
                conflict_notes.append(f"Custom inline effect: {eff_raw}.")

    # Additional note for Mirror: BeforeStrike was essential to copying before striking.
    if name == "Mirror":
        conflict_notes.append(
            "Also used BeforeStrike so Mirror copied the opposing fighter before exchanging blows; moving to AfterStrike changes its identity."
        )

    # Decide bucket & min_tier
    if conflicts:
        bucket = "C"
        min_tier = None
        # Add helpful hint if ONLY BattleStart or Plague blocked an otherwise clean unit.
        hint = None
        if conflicts == ["forbidden_trigger:battle_start"]:
            hint = f"Target ({rebuild_target}) and effect ({rebuild_effect['name']} {rebuild_effect['value']}) are already clean orthogonal components; needs Maks's trigger choice."
        elif conflicts == ["deferred_mechanic:plague"]:
            hint = f"Trigger ({rebuild_trigger}) and target ({rebuild_target}) are already clean orthogonal components; unblocks once Maks designs rebuild Plague."
        reason = " ".join(conflict_notes)
        if hint:
            reason = f"{reason} {hint}"
        return {
            "name": name,
            "slug": slug,
            "visual": f"{slug}.expr",
            "source_file": source_file,
            "house": house,
            "house_color": house_color,
            "approved_tier1": False,
            "original_2024": original_2024,
            "bucket": bucket,
            "min_tier": min_tier,
            "rebuild": None,
            "adaptation_diff": [],
            "conflict_categories": conflicts,
            "conflict_reason": reason,
        }

    assert rebuild_trigger is not None
    assert rebuild_target is not None
    assert rebuild_effect is not None

    is_t1_eligible = (
        rebuild_trigger in TIER1_TRIGGERS
        and rebuild_target in TIER1_TARGETS
        and rebuild_effect["name"] in TIER1_EFFECTS
    )
    min_tier = 1 if is_t1_eligible else 2

    bucket = "B" if adaptations else "A"
    return {
        "name": name,
        "slug": slug,
        "visual": f"{slug}.expr",
        "source_file": source_file,
        "house": house,
        "house_color": house_color,
        "approved_tier1": False,
        "original_2024": original_2024,
        "bucket": bucket,
        "min_tier": min_tier,
        "rebuild": {
            "trigger": rebuild_trigger,
            "trigger_filter": trigger_filter,
            "target": rebuild_target,
            "effect": rebuild_effect,
            "tier1_approved_stats": None,
        },
        "adaptation_diff": adaptations,
        "conflict_categories": [],
        "conflict_reason": None,
    }


def build_audit() -> dict[str, Any]:
    hero_files, house_files, settings_src = load_2024_archive()
    assert len(hero_files) == 101, f"Expected 101 hero files, got {len(hero_files)}"
    assert len(house_files) == 17, f"Expected 17 house files, got {len(house_files)}"

    global_settings = parse_global_settings(settings_src)
    houses = [parse_house(path, src) for path, src in sorted(house_files.items())]
    houses.sort(key=lambda h: h["name"])

    house_colors = {h["name"]: h["color"] for h in houses}
    abilities_by_name: dict[str, dict[str, Any]] = {}
    for h in houses:
        for ab in h["abilities"]:
            abilities_by_name[ab["name"]] = ab

    heroes: list[dict[str, Any]] = []
    seen_names: set[str] = set()
    for path, src in sorted(hero_files.items()):
        f = ron_fields(parse_ron_safe(src))
        name = ast.literal_eval(f["name"])
        assert name not in seen_names, f"Duplicate hero name {name}"
        seen_names.add(name)

        slug = Path(path).name.removesuffix(".unit.ron")
        visual_path = VISUALS_DIR / f"{slug}.expr"
        assert visual_path.is_file(), f"Missing visual file {visual_path}"

        house = ast.literal_eval(f["houses"])[0]
        house_color = house_colors[house]
        power = ast.literal_eval(f["pwr"])
        health = ast.literal_eval(f["hp"])
        rarity = ast.literal_eval(f["rarity"]) if "rarity" in f else 0

        tf = ron_fields(f["trigger"])
        triggers_raw = [ron_unparse(el.args[0]) for el in tf["triggers"].elts]  # type: ignore[attr-defined]
        targets_raw = [ron_unparse(el.args[0]) for el in tf["targets"].elts]  # type: ignore[attr-defined]
        target_labels = [ron_str_opt(el.args[1]) for el in tf["targets"].elts]  # type: ignore[attr-defined]
        effects_raw = [ron_unparse(el.args[0]) for el in tf["effects"].elts]  # type: ignore[attr-defined]
        effect_labels = [ron_str_opt(el.args[1]) for el in tf["effects"].elts]  # type: ignore[attr-defined]

        heroes.append(
            audit_hero(
                name=name,
                slug=slug,
                source_file=path,
                house=house,
                house_color=house_color,
                power=power,
                health=health,
                rarity=rarity,
                triggers_raw=triggers_raw,
                targets_raw=targets_raw,
                target_labels=target_labels,
                effects_raw=effects_raw,
                effect_labels=effect_labels,
                abilities_by_name=abilities_by_name,
            )
        )

    heroes.sort(key=lambda h: h["name"].lower())

    # Aggregate required orthogonal components for Buckets A + B.
    trig_heroes: dict[str, list[str]] = defaultdict(list)
    targ_heroes: dict[str, list[str]] = defaultdict(list)
    eff_heroes: dict[str, list[str]] = defaultdict(list)

    bucket_counts = {"A": 0, "B": 0, "C": 0}
    for h in heroes:
        bucket_counts[h["bucket"]] += 1
        if h["bucket"] in ("A", "B"):
            rb = h["rebuild"]
            trig_heroes[rb["trigger"]].append(h["name"])
            targ_heroes[rb["target"]].append(h["name"])
            eff_heroes[rb["effect"]["name"]].append(h["name"])

    # Include all 9 agreed triggers (even DamageReceived which Thorns uses) for completeness.
    req_triggers = []
    for tname, meta in TRIGGER_METADATA.items():
        req_triggers.append(
            {
                "name": tname,
                **meta,
                "hero_count": len(trig_heroes[tname]),
                "heroes": sorted(trig_heroes[tname]),
            }
        )

    req_targets = []
    for gname, meta in TARGET_METADATA.items():
        assert gname in targ_heroes, f"Target metadata {gname} unused in A+B"
        req_targets.append(
            {
                "name": gname,
                **meta,
                "hero_count": len(targ_heroes[gname]),
                "heroes": sorted(targ_heroes[gname]),
            }
        )
    for gname in targ_heroes:
        assert gname in TARGET_METADATA, f"Target {gname} missing from TARGET_METADATA"

    req_effects = []
    for ename, meta in EFFECT_METADATA.items():
        assert ename in eff_heroes, f"Effect metadata {ename} unused in A+B"
        req_effects.append(
            {
                "name": ename,
                **meta,
                "hero_count": len(eff_heroes[ename]),
                "heroes": sorted(eff_heroes[ename]),
            }
        )
    for ename in eff_heroes:
        assert ename in EFFECT_METADATA, f"Effect {ename} missing from EFFECT_METADATA"

    summon_templates = [
        {
            "name": "Guardian Angel",
            "house": "Paladins",
            "power_2024": 10,
            "health_2024": 1,
            "initial_status": {"name": "Shield", "charges": 1},
            "summoned_by": ["Victim"],
            "source_file": "assets/ron/houses/paladins.house.ron",
        },
        {
            "name": "Treant",
            "house": "Druids",
            "power_2024": 0,
            "health_2024": 3,
            "initial_status": {"name": "Thorns", "charges": 3},
            "summoned_by": ["Spore"],
            "source_file": "assets/ron/houses/druids.house.ron",
        },
    ]

    conflict_summary: dict[str, int] = defaultdict(int)
    for h in heroes:
        for cat in h["conflict_categories"]:
            conflict_summary[cat] += 1

    return {
        "version": 1,
        "source_revision": REVISION,
        "source_label": "Arena 1.8.2 (2024-11-11)",
        "global_settings": global_settings,
        "summary": {
            "total_heroes": len(heroes),
            "total_houses": len(houses),
            "bucket_a": bucket_counts["A"],
            "bucket_b": bucket_counts["B"],
            "bucket_c": bucket_counts["C"],
            "portable_total": bucket_counts["A"] + bucket_counts["B"],
            "approved_tier1": sum(1 for h in heroes if h["approved_tier1"]),
            "new_targets_for_slice_5": sum(1 for t in req_targets if not t["in_engine"]),
            "new_effects_for_slice_5": sum(1 for e in req_effects if not e["in_engine"]),
            "conflict_category_counts": dict(sorted(conflict_summary.items())),
        },
        "houses": houses,
        "required_components": {
            "triggers": req_triggers,
            "targets": req_targets,
            "effects": req_effects,
            "summon_templates": summon_templates,
            "bucket_c_deferred_selectors": BUCKET_C_DEFERRED_SELECTORS,
        },
        "heroes": heroes,
    }


def verify_against_heroes_json(audit: dict[str, Any]) -> None:
    if not HEROES_JSON.is_file():
        return
    current = json.loads(HEROES_JSON.read_text(encoding="utf-8"))
    by_name = {h["name"]: h for h in audit["heroes"]}
    for rec in current["heroes"]:
        name = rec["name"]
        assert name in by_name, f"Ported hero {name} missing from audit"
        ah = by_name[name]
        if rec["tier"] == 1:
            assert ah["approved_tier1"], f"Tier 1 hero {name} not marked approved_tier1"
        assert ah["bucket"] in ("A", "B"), f"Ported hero {name} in Bucket C"
        assert rec["tier"] >= ah["min_tier"], f"{name} tier {rec['tier']} < min_tier {ah['min_tier']}"
        assert ah["rebuild"]["trigger"] == rec["trigger"], f"{name} trigger mismatch"
        assert ah["rebuild"]["target"] == rec["target"], f"{name} target mismatch"
        eff_key, eff_val = next(iter(rec["effect"].items()))
        assert ah["rebuild"]["effect"]["name"] == eff_key, f"{name} effect mismatch"
        assert ah["rebuild"]["effect"]["value"] == eff_val, f"{name} effect value mismatch"


# ---------------------------------------------------------------------------
# Self-contained HTML visual review catalog (live .expr Canvas2D renderer!)
# ---------------------------------------------------------------------------

def render_html_catalog(audit: dict[str, Any]) -> str:
    # Attach each hero's exact .expr source from game/assets/visuals/*.expr
    catalog_rows = []
    for h in audit["heroes"]:
        expr_path = VISUALS_DIR / h["visual"]
        expr_src = expr_path.read_text(encoding="utf-8").strip()
        catalog_rows.append({**h, "expr": expr_src})

    s = audit["summary"]
    rc = audit["required_components"]
    new_targets = [t["name"] for t in rc["targets"] if not t["in_engine"]]
    new_effects = [e["name"] for e in rc["effects"] if not e["in_engine"]]

    payload = json.dumps(
        {
            "summary": s,
            "required_components": rc,
            "heroes": catalog_rows,
        },
        ensure_ascii=False,
    ).replace("</", "<\\/")

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Arena 2024 101-Hero Audit &amp; Visual Review Catalog</title>
<style>
  :root {{
    --bg: #0c0e13;
    --surface: #141821;
    --surface2: #1c2230;
    --border: #2a3244;
    --text: #e6ebf4;
    --muted: #93a0b8;
    --a: #22c55e;
    --a-bg: rgba(34, 197, 94, 0.14);
    --b: #f59e0b;
    --b-bg: rgba(245, 158, 11, 0.14);
    --c: #ef4444;
    --c-bg: rgba(239, 68, 68, 0.14);
    --t1: #38bdf8;
    --t1-bg: rgba(56, 189, 248, 0.15);
    --pwr: #fbc02d;
    --hp: #ff3d00;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    background: var(--bg);
    color: var(--text);
    font: 14px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  }}
  .wrap {{ max-width: 1440px; margin: 0 auto; padding: 20px 18px 64px; }}
  header {{
    border-bottom: 1px solid var(--border);
    padding-bottom: 18px;
    margin-bottom: 20px;
  }}
  h1 {{ margin: 0 0 6px; font-size: 24px; line-height: 1.2; }}
  .meta-line {{ color: var(--muted); font-size: 13px; display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }}
  .chip {{
    display: inline-block; padding: 2px 8px; border-radius: 999px;
    font-size: 12px; font-weight: 600; border: 1px solid var(--border);
  }}
  .chip-done {{ background: var(--a-bg); color: var(--a); border-color: rgba(34,197,94,0.35); }}
  .chip-a {{ background: var(--a-bg); color: var(--a); border-color: rgba(34,197,94,0.35); }}
  .chip-b {{ background: var(--b-bg); color: var(--b); border-color: rgba(245,158,11,0.35); }}
  .chip-c {{ background: var(--c-bg); color: var(--c); border-color: rgba(239,68,68,0.35); }}
  .chip-t1 {{ background: var(--t1-bg); color: var(--t1); border-color: rgba(56,189,248,0.35); }}
  .summary-lead {{ margin: 12px 0; max-width: 820px; color: #d5deed; }}
  .you-line {{
    background: var(--surface); border-left: 3px solid var(--t1);
    padding: 8px 12px; border-radius: 6px; margin: 10px 0 14px; font-size: 13px;
  }}
  .kpi-row {{
    display: grid; grid-template-columns: repeat(auto-fit, minmax(155px, 1fr));
    gap: 10px; margin-top: 14px;
  }}
  .kpi {{
    background: var(--surface); border: 1px solid var(--border);
    border-radius: 10px; padding: 10px 12px;
  }}
  .kpi .num {{ font-size: 22px; font-weight: 700; line-height: 1.15; }}
  .kpi .lbl {{ font-size: 12px; color: var(--muted); margin-top: 2px; }}

  .components-box {{
    background: var(--surface); border: 1px solid var(--border);
    border-radius: 10px; padding: 14px 16px; margin: 18px 0;
  }}
  .components-box summary {{ cursor: pointer; font-weight: 600; }}
  .comp-grid {{
    display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 14px; margin-top: 12px;
  }}
  .comp-col h3 {{ margin: 0 0 8px; font-size: 13px; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); }}
  .comp-item {{
    display: flex; justify-content: space-between; gap: 8px;
    padding: 5px 8px; border-radius: 6px; background: var(--surface2);
    margin-bottom: 5px; font-size: 12px;
  }}
  .comp-new {{ border-left: 3px solid var(--b); }}
  .comp-ok {{ border-left: 3px solid var(--a); }}

  .controls {{
    position: sticky; top: 0; z-index: 20;
    background: rgba(12, 14, 19, 0.94); backdrop-filter: blur(8px);
    border: 1px solid var(--border); border-radius: 10px;
    padding: 10px 12px; margin-bottom: 16px;
    display: flex; flex-wrap: wrap; gap: 8px; align-items: center;
  }}
  .controls input, .controls select, .controls button {{
    background: var(--surface2); color: var(--text);
    border: 1px solid var(--border); border-radius: 7px;
    padding: 6px 10px; font-size: 13px;
  }}
  .controls button {{ cursor: pointer; font-weight: 600; }}
  .controls button.active {{ background: #263450; border-color: var(--t1); color: #fff; }}
  .controls .count {{ margin-left: auto; color: var(--muted); font-size: 12px; font-weight: 600; }}

  .grid {{
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: 12px;
  }}
  .card {{
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 9px;
  }}
  .card.bucket-A {{ border-top: 3px solid var(--a); }}
  .card.bucket-B {{ border-top: 3px solid var(--b); }}
  .card.bucket-C {{ border-top: 3px solid var(--c); }}

  .card-top {{ display: flex; gap: 12px; align-items: flex-start; }}
  .vis-wrap {{
    position: relative; width: 96px; height: 96px; flex: 0 0 96px;
  }}
  .vis-box {{
    width: 96px; height: 96px;
    background: #06070a; border-radius: 50%;
    border: 2px solid var(--border); overflow: hidden;
  }}
  .vis-box canvas {{ width: 96px; height: 96px; display: block; }}
  .stat-pwr, .stat-hp {{
    position: absolute; bottom: -2px; font-size: 12px; font-weight: 800;
    padding: 1px 5px; border-radius: 5px; background: #0c0e13;
    border: 1px solid var(--border); line-height: 1.25;
  }}
  .stat-pwr {{ left: -2px; color: var(--pwr); }}
  .stat-hp {{ right: -2px; color: var(--hp); }}

  .hero-head {{ flex: 1; min-width: 0; }}
  .hero-name {{ font-size: 16px; font-weight: 700; display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }}
  .house-dot {{ width: 9px; height: 9px; border-radius: 50%; display: inline-block; }}
  .hero-sub {{ font-size: 12px; color: var(--muted); margin-top: 2px; }}
  .badges {{ display: flex; flex-wrap: wrap; gap: 5px; margin-top: 6px; }}

  .sec {{ background: var(--surface2); border-radius: 8px; padding: 8px 10px; font-size: 12px; }}
  .sec-lbl {{ color: var(--muted); font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.04em; margin-bottom: 3px; }}
  .triple {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11.5px; color: #dbe6fa; word-break: break-word; }}
  .diff-list {{ margin: 4px 0 0; padding-left: 16px; color: #fde68a; }}
  .conflict-txt {{ color: #fecaca; margin-top: 2px; }}
  .rebuild-line {{ color: #bbf7d0; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11.5px; }}

  details.expr-fold {{ font-size: 11px; color: var(--muted); }}
  details.expr-fold summary {{ cursor: pointer; }}
  details.expr-fold pre {{
    margin: 5px 0 0; padding: 7px; border-radius: 6px;
    background: #0a0c11; color: #9ec5fe; overflow-x: auto;
    white-space: pre-wrap; word-break: break-all; font-size: 10.5px;
  }}
  a {{ color: var(--t1); text-decoration: none; }}
  a:hover {{ text-decoration: underline; }}

  @media (max-width: 520px) {{
    .grid {{ grid-template-columns: 1fr; }}
    .controls .count {{ margin-left: 0; width: 100%; }}
  }}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <h1>Arena 1.8.2 (2024) 101-Hero Audit &amp; Visual Review Catalog</h1>
    <div class="meta-line">
      <span class="chip chip-done">done</span>
      <span>2026-12-19</span>
      <span>Source: <code>aaa319acf</code> (101 heroes, 17 houses)</span>
      <a href="https://github.com/makscee/games/issues/133">Slice #133</a>
      <a href="https://github.com/makscee/games/issues/131">Mission #131</a>
    </div>
    <p class="summary-lead">
      Audited all 101 original 2024 heroes and all 17 house ability files directly from <code>aaa319acf</code> against <code>DESIGN.md</code> Rebuild decisions.
      <strong>{s["portable_total"]} heroes</strong> fit the orthogonal rebuild rules directly ({s["bucket_a"]} Bucket A) or with an explicit minimal adaptation ({s["bucket_b"]} Bucket B).
      <strong>{s["bucket_c"]} heroes</strong> are deferred to Bucket C for Maks without silent rewrites.
    </p>
    <div class="you-line">
      <strong>You:</strong> nothing needs you now — Slice 5 (#136) and Slice 6 (#137) consume <code>game/assets/data/audit_2024.json</code> directly; review Bucket C below when ready to redesign deferred archetypes.
    </div>
    <div class="kpi-row">
      <div class="kpi"><div class="num">{s["total_heroes"]}</div><div class="lbl">2024 heroes audited (0 missing)</div></div>
      <div class="kpi"><div class="num" style="color:var(--a)">{s["bucket_a"]}</div><div class="lbl">Bucket A · Direct faithful port</div></div>
      <div class="kpi"><div class="num" style="color:var(--b)">{s["bucket_b"]}</div><div class="lbl">Bucket B · Minimal adaptation</div></div>
      <div class="kpi"><div class="num" style="color:var(--c)">{s["bucket_c"]}</div><div class="lbl">Bucket C · Deferred for Maks</div></div>
      <div class="kpi"><div class="num" style="color:var(--t1)">+{len(new_targets)} / +{len(new_effects)}</div><div class="lbl">New selectors / effects for Slice 5</div></div>
    </div>
  </header>

  <details class="components-box">
    <summary>Slice 5 Engine Checklist: {len(rc["triggers"])} triggers, {len(rc["targets"])} targets ({len(new_targets)} new), {len(rc["effects"])} effects ({len(new_effects)} new) &amp; Bucket C conflict breakdown</summary>
    <div class="comp-grid" id="comp-grid"></div>
  </details>

  <div class="controls">
    <button class="active" data-bucket="ALL">All (101)</button>
    <button data-bucket="A">Bucket A ({s["bucket_a"]})</button>
    <button data-bucket="B">Bucket B ({s["bucket_b"]})</button>
    <button data-bucket="C">Bucket C ({s["bucket_c"]})</button>
    <button data-bucket="AB">Portable A+B ({s["portable_total"]})</button>
    <select id="house-filter"><option value="">All 17 houses</option></select>
    <select id="trigger-filter"><option value="">All 2024 triggers</option></select>
    <input id="search" type="search" placeholder="Filter hero, ability, conflict...">
    <button id="anim-toggle">Pause anim</button>
    <span class="count" id="shown-count">101 / 101 shown</span>
  </div>

  <div class="grid" id="hero-grid"></div>
</div>

<script>
const DATA = {payload};

// ---------------------------------------------------------------------------
// Compact faithful interpreter & Canvas2D renderer for game/assets/visuals/*.expr
// ---------------------------------------------------------------------------
function tokenize(src) {{
  const tokens = [];
  let i = 0;
  while (i < src.length) {{
    const c = src[i];
    if (/\\s/.test(c)) {{ i++; continue; }}
    if ('(),+-*/'.includes(c)) {{ tokens.push({{ t: c, v: c }}); i++; continue; }}
    if (/[0-9.]/.test(c)) {{
      let j = i;
      while (j < src.length && /[0-9.eE]/.test(src[j])) j++;
      tokens.push({{ t: 'num', v: parseFloat(src.slice(i, j)) }});
      i = j; continue;
    }}
    if (/[A-Za-z_]/.test(c)) {{
      let j = i;
      while (j < src.length && /[A-Za-z0-9_]/.test(src[j])) j++;
      tokens.push({{ t: 'id', v: src.slice(i, j) }});
      i = j; continue;
    }}
    i++;
  }}
  return tokens;
}}

function parseExpr(src) {{
  const toks = tokenize(src);
  let pos = 0;
  const peek = () => toks[pos];
  const next = () => toks[pos++];
  function parseAdd() {{
    let left = parseMul();
    while (peek() && (peek().t === '+' || peek().t === '-')) {{
      const op = next().t;
      left = {{ k: 'bin', op, a: left, b: parseMul() }};
    }}
    return left;
  }}
  function parseMul() {{
    let left = parseUnary();
    while (peek() && (peek().t === '*' || peek().t === '/')) {{
      const op = next().t;
      left = {{ k: 'bin', op, a: left, b: parseUnary() }};
    }}
    return left;
  }}
  function parseUnary() {{
    if (peek() && peek().t === '-') {{ next(); return {{ k: 'neg', a: parseUnary() }}; }}
    return parsePrimary();
  }}
  function parsePrimary() {{
    const tok = next();
    if (!tok) return {{ k: 'num', v: 0 }};
    if (tok.t === 'num') return {{ k: 'num', v: tok.v }};
    if (tok.t === '(') {{
      const inner = parseAdd();
      if (peek() && peek().t === ')') next();
      return inner;
    }}
    if (tok.t === 'id') {{
      if (peek() && peek().t === '(') {{
        next();
        const args = [];
        while (peek() && peek().t !== ')') {{
          args.push(parseAdd());
          if (peek() && peek().t === ',') next();
        }}
        if (peek() && peek().t === ')') next();
        return {{ k: 'call', fn: tok.v, args }};
      }}
      return {{ k: 'id', v: tok.v }};
    }}
    return {{ k: 'num', v: 0 }};
  }}
  return parseAdd();
}}

function hashRand(x) {{
  const s = Math.sin(x * 127.1 + 311.7) * 43758.5453123;
  return s - Math.floor(s);
}}

function evalNum(node, env) {{
  if (!node) return 0;
  if (node.k === 'num') return node.v;
  if (node.k === 'neg') return -evalNum(node.a, env);
  if (node.k === 'id') {{
    if (node.v === 'Time') return env.time;
    if (node.v === 'Index') return env.index;
    return 0;
  }}
  if (node.k === 'bin') {{
    const a = evalNum(node.a, env), b = evalNum(node.b, env);
    if (node.op === '+') return a + b;
    if (node.op === '-') return a - b;
    if (node.op === '*') return a * b;
    return b === 0 ? 0 : a / b;
  }}
  if (node.k === 'call') {{
    const a = node.args.map(x => evalNum(x, env));
    switch (node.fn) {{
      case 'sin': return Math.sin(a[0]);
      case 'cos': return Math.cos(a[0]);
      case 'abs': return Math.abs(a[0]);
      case 'max': return Math.max(a[0], a[1]);
      case 'floor': return Math.floor(a[0]);
      case 'even': return Math.round(a[0]) % 2 === 0 ? 1 : 0;
      case 'eq': return Math.abs(a[0] - a[1]) < 1e-4 ? 1 : 0;
      case 'If': return a[0] > 0.5 ? a[1] : a[2];
      case 'rand': return hashRand(a[0]);
      case 'vec2': return [a[0], a[1]];
    }}
  }}
  return 0;
}}

function hexToRgba(hex) {{
  const h = hex.replace('#', '');
  const r = parseInt(h.slice(0, 2), 16) || 200;
  const g = parseInt(h.slice(2, 4), 16) || 200;
  const b = parseInt(h.slice(4, 6), 16) || 200;
  return [r, g, b, 1];
}}

function evalColor(node, env) {{
  if (!node) return env.unitColor;
  if (node.k === 'id' && node.v === 'UnitColor') return env.unitColor;
  if (node.k === 'call' && node.fn === 'Rgba') {{
    const a = node.args.map(x => evalNum(x, env));
    return [Math.round(a[0]*255), Math.round(a[1]*255), Math.round(a[2]*255), a[3]];
  }}
  return env.unitColor;
}}

function rgbaStr(c, alphaMul = 1) {{
  const a = Math.max(0, Math.min(1, c[3] * alphaMul));
  return `rgba(${{c[0]}},${{c[1]}},${{c[2]}},${{a.toFixed(3)}})`;
}}

function drawNode(ctx, node, env, style) {{
  if (!node || node.k !== 'call') return;
  const fn = node.fn, args = node.args;
  if (fn === 'Combine') {{
    drawNode(ctx, args[0], env, style);
    drawNode(ctx, args[1], env, style);
    return;
  }}
  if (fn === 'Repeat') {{
    const count = Math.max(1, Math.min(32, Math.round(evalNum(args[1], env))));
    for (let i = 0; i < count; i++) {{
      drawNode(ctx, args[0], {{ ...env, index: i }}, style);
    }}
    return;
  }}
  if (fn === 'Color') {{
    drawNode(ctx, args[0], env, {{ ...style, color: evalColor(args[1], env), grad: null }});
    return;
  }}
  if (fn === 'LinearGradient') {{
    const x1 = evalNum(args[1], env), y1 = evalNum(args[2], env);
    const x2 = evalNum(args[3], env), y2 = evalNum(args[4], env);
    const s0 = evalNum(args[5], env), s1 = evalNum(args[6], env);
    const c0 = evalColor(args[7], env), c1 = evalColor(args[8], env);
    drawNode(ctx, args[0], env, {{ ...style, grad: {{ type: 'linear', x1, y1, x2, y2, s0, s1, c0, c1 }} }});
    return;
  }}
  if (fn === 'RadialGradient') {{
    const cx = evalNum(args[1], env), cy = evalNum(args[2], env), r = evalNum(args[3], env);
    const s0 = evalNum(args[4], env), s1 = evalNum(args[5], env);
    const c0 = evalColor(args[6], env), c1 = evalColor(args[7], env);
    drawNode(ctx, args[0], env, {{ ...style, grad: {{ type: 'radial', cx, cy, r, s0, s1, c0, c1 }} }});
    return;
  }}
  if (fn === 'Fbm') {{
    // Visual cue for simplex warp: slight organic jitter on copies while keeping crisp shape
    const strength = evalNum(args[4], env);
    drawNode(ctx, args[0], env, {{ ...style, fbm: Math.abs(strength) }});
    return;
  }}
  if (fn === 'Stroke') {{
    const thick = evalNum(args[1], env);
    const alpha = evalNum(args[3], env);
    drawNode(ctx, args[0], env, {{ ...style, mode: 'stroke', thick, alpha: style.alpha * alpha }});
    return;
  }}
  if (fn === 'Outline') {{
    const thick = evalNum(args[1], env);
    drawNode(ctx, args[0], env, {{ ...style, mode: 'stroke', thick }});
    return;
  }}
  if (fn === 'Fill') {{
    const alpha = evalNum(args[2], env);
    drawNode(ctx, args[0], env, {{ ...style, mode: 'fill', alpha: style.alpha * alpha }});
    return;
  }}
  if (fn === 'Shift') {{
    const dx = evalNum(args[1], env), dy = evalNum(args[2], env);
    ctx.save();
    ctx.translate(dx * env.R, -dy * env.R);
    drawNode(ctx, args[0], env, style);
    ctx.restore();
    return;
  }}
  if (fn === 'Translate') {{
    const v = evalNum(args[1], env);
    const dx = Array.isArray(v) ? v[0] * 0.28 : 0;
    const dy = Array.isArray(v) ? v[1] * 0.28 : 0;
    ctx.save();
    ctx.translate(dx * env.R, -dy * env.R);
    drawNode(ctx, args[0], env, style);
    ctx.restore();
    return;
  }}
  if (fn === 'Polar') {{
    const ang = evalNum(args[1], env), dist = evalNum(args[2], env);
    ctx.save();
    ctx.translate(Math.cos(ang) * dist * env.R, -Math.sin(ang) * dist * env.R);
    drawNode(ctx, args[0], env, style);
    ctx.restore();
    return;
  }}
  if (fn === 'Rotate') {{
    const rad = evalNum(args[1], env);
    ctx.save();
    ctx.rotate(-rad);
    drawNode(ctx, args[0], env, style);
    ctx.restore();
    return;
  }}

  // Paint helper for primitive shapes
  function paintStyle(scaleR) {{
    if (style.grad) {{
      const g = style.grad;
      let cg;
      if (g.type === 'linear') {{
        cg = ctx.createLinearGradient(g.x1 * scaleR, -g.y1 * scaleR, g.x2 * scaleR, -g.y2 * scaleR);
      }} else {{
        cg = ctx.createRadialGradient(g.cx * scaleR, -g.cy * scaleR, 0, g.cx * scaleR, -g.cy * scaleR, Math.max(0.05, g.r) * scaleR);
      }}
      const a0 = Math.max(0, Math.min(1, g.s0));
      const a1 = Math.max(0, Math.min(1, g.s1));
      if (a0 <= a1) {{
        cg.addColorStop(a0, rgbaStr(g.c0, style.alpha));
        cg.addColorStop(a1, rgbaStr(g.c1, style.alpha));
      }} else {{
        cg.addColorStop(a1, rgbaStr(g.c1, style.alpha));
        cg.addColorStop(a0, rgbaStr(g.c0, style.alpha));
      }}
      return cg;
    }}
    return rgbaStr(style.color, style.alpha);
  }}

  const R = env.R;
  ctx.beginPath();
  if (fn === 'Disk') {{
    const rad = Math.max(0.02, Math.abs(evalNum(args[0], env))) * R;
    ctx.arc(0, 0, rad, 0, Math.PI * 2);
  }} else if (fn === 'Square') {{
    const s = Math.max(0.02, Math.abs(evalNum(args[0], env))) * R;
    ctx.rect(-s / 2, -s / 2, s, s);
  }} else if (fn === 'Rectangle') {{
    const w = Math.max(0.02, Math.abs(evalNum(args[0], env))) * R;
    const h = Math.max(0.02, Math.abs(evalNum(args[1], env))) * R;
    ctx.rect(-w / 2, -h / 2, w, h);
  }} else if (fn === 'Curve') {{
    const dx = evalNum(args[0], env) * R;
    const dy = -evalNum(args[1], env) * R;
    const curv = evalNum(args[2], env) * R;
    const thick = Math.max(0.4, evalNum(args[3], env));
    const alpha = Math.max(0, Math.min(1, evalNum(args[5], env)));
    const len = Math.hypot(dx, dy) || 1;
    const nx = -dy / len, ny = dx / len;
    ctx.moveTo(0, 0);
    ctx.quadraticCurveTo(dx * 0.5 + nx * curv, dy * 0.5 + ny * curv, dx, dy);
    ctx.strokeStyle = rgbaStr(style.color, style.alpha * alpha);
    ctx.lineWidth = Math.max(1.0, thick * 1.4);
    ctx.lineCap = 'round';
    ctx.stroke();
    return;
  }} else {{
    return;
  }}

  const paint = paintStyle(R);
  if (style.mode === 'fill') {{
    ctx.fillStyle = paint;
    ctx.fill();
  }} else {{
    ctx.strokeStyle = paint;
    ctx.lineWidth = Math.max(1.1, (style.thick || 1.0) * 1.35);
    if (style.fbm > 0.1) ctx.setLineDash([4, 1.2]);
    ctx.stroke();
    ctx.setLineDash([]);
  }}
}}

// Pre-parse all 101 expressions once
const PARSED = DATA.heroes.map(h => ({{
  hero: h,
  ast: parseExpr(h.expr),
  color: hexToRgba(h.house_color),
}}));

// Build component checklist
const compGrid = document.getElementById('comp-grid');
function renderCompCol(title, items, fmt) {{
  const col = document.createElement('div');
  col.className = 'comp-col';
  col.innerHTML = `<h3>${{title}}</h3>` + items.map(fmt).join('');
  compGrid.appendChild(col);
}}
renderCompCol('Triggers (9 agreed)', DATA.required_components.triggers, t =>
  `<div class="comp-item comp-ok"><span><strong>${{t.name}}</strong> (T${{t.tier_min}}+)</span><span>${{t.hero_count}} heroes</span></div>`
);
renderCompCol('Targets (A+B: 6 in engine + 6 new)', DATA.required_components.targets, t =>
  `<div class="comp-item ${{t.in_engine ? 'comp-ok' : 'comp-new'}}"><span><strong>${{t.name}}</strong> ${{t.in_engine ? '' : '· NEW'}}</span><span>${{t.hero_count}} heroes</span></div>`
);
renderCompCol('Effects (A+B: 8 in engine + 10 new)', DATA.required_components.effects, e =>
  `<div class="comp-item ${{e.in_engine ? 'comp-ok' : 'comp-new'}}"><span><strong>${{e.name}}</strong> ${{e.in_engine ? '' : '· NEW'}}</span><span>${{e.hero_count}} heroes</span></div>`
);
renderCompCol('Bucket C Conflict Categories', Object.entries(DATA.summary.conflict_category_counts), ([k, v]) =>
  `<div class="comp-item" style="border-left:3px solid var(--c)"><span><code>${{k}}</code></span><span>${{v}}</span></div>`
);

// Populate dropdowns
const houses = [...new Set(DATA.heroes.map(h => h.house))].sort();
const houseSel = document.getElementById('house-filter');
houses.forEach(hs => {{
  const opt = document.createElement('option');
  opt.value = hs; opt.textContent = hs;
  houseSel.appendChild(opt);
}});

const triggers = [...new Set(DATA.heroes.map(h => h.original_2024.triggers[0]))].sort();
const trigSel = document.getElementById('trigger-filter');
triggers.forEach(tr => {{
  const opt = document.createElement('option');
  opt.value = tr; opt.textContent = tr;
  trigSel.appendChild(opt);
}});

// Render hero cards
const grid = document.getElementById('hero-grid');
const canvases = [];

function esc(s) {{
  return String(s ?? '').replace(/[&<>"]/g, c => ({{'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}})[c]);
}}

PARSED.forEach((entry, idx) => {{
  const h = entry.hero;
  const o = h.original_2024;
  const card = document.createElement('article');
  card.className = `card bucket-${{h.bucket}}`;
  card.dataset.bucket = h.bucket;
  card.dataset.house = h.house;
  card.dataset.trigger = o.triggers[0] || '';
  card.dataset.search = [
    h.name, h.house, h.bucket, o.triggers.join(' '), o.targets.join(' '),
    o.effects.join(' '), h.conflict_reason || '', h.adaptation_diff.join(' ')
  ].join(' ').toLowerCase();

  const bucketBadge = h.bucket === 'A'
    ? '<span class="chip chip-a">Bucket A · Direct</span>'
    : h.bucket === 'B'
      ? '<span class="chip chip-b">Bucket B · Minimal adapt</span>'
      : '<span class="chip chip-c">Bucket C · Deferred</span>';
  const tierBadge = h.approved_tier1
    ? '<span class="chip chip-t1">Approved Tier 1</span>'
    : h.min_tier
      ? `<span class="chip">Tier ≥ ${{h.min_tier}}</span>`
      : '';

  const targetDisp = o.targets.length ? o.targets.join(', ') : '<EMPTY>';
  let statusBlock = '';
  if (h.rebuild) {{
    const rb = h.rebuild;
    const filt = rb.trigger_filter ? ` [${{rb.trigger_filter}}]` : '';
    const effStr = `${{rb.effect.name}}(${{rb.effect.value}})`;
    const diffHtml = h.adaptation_diff.length
      ? `<ul class="diff-list">${{h.adaptation_diff.map(d => `<li>${{esc(d)}}</li>`).join('')}}</ul>`
      : '';
    statusBlock = `
      <div class="sec">
        <div class="sec-lbl">Rebuild Orthogonal Mapping</div>
        <div class="rebuild-line">${{esc(rb.trigger + filt)}} → ${{esc(rb.target)}} → ${{esc(effStr)}}</div>
        ${{diffHtml}}
      </div>`;
  }} else {{
    statusBlock = `
      <div class="sec">
        <div class="sec-lbl">Bucket C Conflict (Deferred for Maks)</div>
        <div class="conflict-txt">${{esc(h.conflict_reason)}}</div>
      </div>`;
  }}

  card.innerHTML = `
    <div class="card-top">
      <div class="vis-wrap">
        <div class="vis-box" style="border-color:${{esc(h.house_color)}}66">
          <canvas width="192" height="192"></canvas>
        </div>
        <span class="stat-pwr">${{o.power}}</span>
        <span class="stat-hp">${{o.health}}</span>
      </div>
      <div class="hero-head">
        <div class="hero-name">
          <span class="house-dot" style="background:${{esc(h.house_color)}}"></span>
          <span>${{esc(h.name)}}</span>
        </div>
        <div class="hero-sub">${{esc(h.house)}} · 2024: ${{o.power}}/${{o.health}} · rarity ${{o.rarity}}</div>
        <div class="badges">${{bucketBadge}}${{tierBadge}}</div>
      </div>
    </div>
    <div class="sec">
      <div class="sec-lbl">Original 2024 (aaa319acf)</div>
      <div class="triple">T: ${{esc(o.triggers.join(', '))}}<br>G: ${{esc(targetDisp)}}<br>E: ${{esc(o.effects.join(', '))}}</div>
      ${{o.ability_description ? `<div style="color:var(--muted);margin-top:3px">Ability: ${{esc(o.ability_description)}}</div>` : ''}}
    </div>
    ${{statusBlock}}
    <details class="expr-fold">
      <summary>.expr visual (${{esc(h.visual)}})</summary>
      <pre>${{esc(h.expr)}}</pre>
    </details>
  `;
  grid.appendChild(card);
  const canvas = card.querySelector('canvas');
  canvases.push({{ card, canvas, ctx: canvas.getContext('2d'), entry }});
}});

// Filter logic
let activeBucket = 'ALL';
const searchEl = document.getElementById('search');
const countEl = document.getElementById('shown-count');

function applyFilters() {{
  const q = searchEl.value.trim().toLowerCase();
  const hs = houseSel.value;
  const tr = trigSel.value;
  let shown = 0;
  for (const item of canvases) {{
    const c = item.card;
    const b = c.dataset.bucket;
    const okBucket = activeBucket === 'ALL' || (activeBucket === 'AB' ? (b === 'A' || b === 'B') : b === activeBucket);
    const okHouse = !hs || c.dataset.house === hs;
    const okTrig = !tr || c.dataset.trigger === tr;
    const okSearch = !q || c.dataset.search.includes(q);
    const vis = okBucket && okHouse && okTrig && okSearch;
    c.style.display = vis ? '' : 'none';
    if (vis) shown++;
  }}
  countEl.textContent = `${{shown}} / ${{canvases.length}} shown`;
}}

document.querySelectorAll('.controls button[data-bucket]').forEach(btn => {{
  btn.addEventListener('click', () => {{
    document.querySelectorAll('.controls button[data-bucket]').forEach(b => b.classList.remove('active'));
    btn.classList.add('active');
    activeBucket = btn.dataset.bucket;
    applyFilters();
  }});
}});
houseSel.addEventListener('change', applyFilters);
trigSel.addEventListener('change', applyFilters);
searchEl.addEventListener('input', applyFilters);

// Animate visible canvases smoothly
let playing = true;
let simTime = 1.1;
let lastTs = performance.now();
const animBtn = document.getElementById('anim-toggle');
animBtn.addEventListener('click', () => {{
  playing = !playing;
  animBtn.textContent = playing ? 'Pause anim' : 'Play anim';
}});

let firstPaint = true;
function renderFrame(ts) {{
  const dt = Math.min(0.05, (ts - lastTs) / 1000);
  lastTs = ts;
  if (playing) simTime += dt;

  const vh = window.innerHeight;
  for (const item of canvases) {{
    if (item.card.style.display === 'none') continue;
    if (!firstPaint) {{
      const rect = item.card.getBoundingClientRect();
      if (rect.bottom < -120 || rect.top > vh + 120) continue;
    }}
    const ctx = item.ctx;
    ctx.clearRect(0, 0, 192, 192);
    ctx.save();
    ctx.translate(96, 96);
    drawNode(
      ctx,
      item.entry.ast,
      {{ time: simTime, index: 0, R: 66, unitColor: item.entry.color }},
      {{ color: item.entry.color, alpha: 1, mode: 'stroke', thick: 1.0, grad: null, fbm: 0 }}
    );
    ctx.restore();
  }}
  firstPaint = false;
  requestAnimationFrame(renderFrame);
}}
requestAnimationFrame(renderFrame);
</script>
</body>
</html>
"""


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--write", action="store_true", help="Write game/assets/data/audit_2024.json")
    ap.add_argument("--check", action="store_true", help="Verify determinism against committed audit_2024.json")
    ap.add_argument("--html", type=Path, help="Write self-contained HTML visual review catalog to PATH")
    args = ap.parse_args()

    audit = build_audit()
    verify_against_heroes_json(audit)
    rendered_json = json.dumps(audit, indent=2, ensure_ascii=False) + "\n"

    if args.write:
        OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
        OUT_JSON.write_text(rendered_json, encoding="utf-8")
        print(
            f"Wrote {OUT_JSON} "
            f"(101 heroes: {audit['summary']['bucket_a']} A, "
            f"{audit['summary']['bucket_b']} B, {audit['summary']['bucket_c']} C)"
        )

    if args.check or not args.write:
        if not OUT_JSON.is_file():
            print(f"FAIL: {OUT_JSON} does not exist (run with --write first)", file=sys.stderr)
            return 1
        existing = OUT_JSON.read_text(encoding="utf-8")
        if existing != rendered_json:
            print(f"FAIL: {OUT_JSON} differs from deterministic extraction of {REVISION}", file=sys.stderr)
            return 1
        print(
            f"OK: {OUT_JSON} matches deterministic extraction of {REVISION[:9]} "
            f"(101 heroes: {audit['summary']['bucket_a']} A, "
            f"{audit['summary']['bucket_b']} B, {audit['summary']['bucket_c']} C)"
        )

    if args.html:
        html_doc = render_html_catalog(audit)
        args.html.parent.mkdir(parents=True, exist_ok=True)
        args.html.write_text(html_doc, encoding="utf-8")
        print(f"Wrote HTML catalog ({len(html_doc)} bytes) to {args.html}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
