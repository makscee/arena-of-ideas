//! Pure-Rust, Bevy-free Outworld Extraction state machine (`makscee/games#35`, Slice 1 `#36`).
//!
//! Canonical rules: `DESIGN.md` → `## Outworld Extraction — Settled Vertical Slice Spec`.
//! Reuses the 5-lane tabletop battle engine (`src/battle.rs`), starter card catalog (`src/cards.rs`),
//! and `PlayerBoardSnapshot` (`src/async_pvp/protocol.rs`).

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::async_pvp::PlayerBoardSnapshot;
use crate::battle::{
    self, AuraScope, Battle, BattleEvent, InitialAura, LANES, Outcome, OutworldBattleSetup, Side,
    StackedTeam, UnitId, UnitSpec,
};
use crate::cards::{
    AuraId, AuraKind, CURATED_FUSIONS, CardColor, CardDef, Tier, aura, engine_aura, starter_cards,
};
use crate::run::SnapshotCard;

/// Where in a lane's stack (`bottom → top`) a card from Hand is placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackEdge {
    /// Front of the lane (strikes and tanks first).
    Above,
    /// Back/bottom of the lane (buried, still fires triggers).
    Below,
}

// ---------------------------------------------------------------------------
// Core Constants (DESIGN.md lines 187–234 & approved HTML mockup)
// ---------------------------------------------------------------------------

pub const MAX_EXPEDITION_HP: i32 = 20;
pub const MAX_HAND_SLOTS: usize = 10;
pub const MAX_DEPART_PACK: usize = 8;
pub const SAFE_SLOT_INDEX: usize = 0;
pub const MAX_AURA_BELT: usize = 3;
pub const MAX_DEPTH: u8 = 10;
pub const EXIT_DEPTHS: [u8; 3] = [3, 6, 9];
pub const SHRINE_HEAL_HP: i32 = 6;
pub const TRUE_FIGHTS_REQUIRED: u8 = 3;
pub const ELITE_TRUE_TICKS: u8 = 2;
pub const NORMAL_TRUE_TICKS: u8 = 1;
pub const RECRUIT_KIT_THRESHOLD: usize = 4;
pub const STARTING_INK: u32 = 14;
pub const MAX_STASH_DISPLAY: usize = 40;
/// Basis points (`12.00%`) chance that a dropped card rolls an aura-independent Print Mark.
pub const MARK_ROLL_BPS: u32 = 1200;

/// Rising Tier Budget across Depths 1–10: `3★ → 12★` (`+1★` per depth).
pub fn depth_tier_budget(depth: u8) -> u32 {
    u32::from(depth.clamp(1, MAX_DEPTH)) + 2
}

/// Ink Press price for each consumable Aura (1-fight duration, burned on Fight).
pub fn aura_ink_price(id: AuraId) -> u32 {
    match id {
        AuraId::Shield => 6,
        AuraId::Thorns => 6,
        AuraId::Hex => 8,
        AuraId::Armor => 16,
        AuraId::Vengeance => 18,
    }
}

/// Tier Budget cost of a persistent Aura card (`1★` Lane Aura, `2★` Team Aura).
pub fn aura_tier_cost(id: AuraId) -> u32 {
    match aura(id).kind {
        AuraKind::Lane => 1,
        AuraKind::Team => 2,
    }
}

/// Starting charges for a pressed consumable Aura (`Some(2)` for lane auras, `None` for team auras).
pub fn aura_default_charges(id: AuraId) -> Option<u32> {
    match aura(id).kind {
        AuraKind::Lane => Some(2),
        AuraKind::Team => None,
    }
}

/// Enemy fight Battle HP by encounter kind (player carries over `20 HP` across the expedition).
pub fn encounter_enemy_hp(kind: &NodeKind) -> i32 {
    match kind {
        NodeKind::Skirmish { .. } | NodeKind::Shadow { .. } => battle::STARTING_BATTLE_HP,
        NodeKind::Elite { .. } => 12,
        NodeKind::Champion { .. } => 16,
        NodeKind::Shrine { .. } | NodeKind::Exit => 0,
    }
}

// ---------------------------------------------------------------------------
// SplitMix64 PRNG (zero power-of-two modulo bias per wiki/arena.md)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Unbiased uniform integer in `0..upper` using rejection sampling.
    pub fn gen_range(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            return 0;
        }
        let u = upper as u64;
        let zone = u64::MAX - (u64::MAX % u);
        loop {
            let v = self.next_u64();
            if v < zone {
                return (v % u) as usize;
            }
        }
    }

    /// Unbiased basis-point roll in `0..10_000` (0.01% precision).
    pub fn gen_bps(&mut self) -> u32 {
        self.gen_range(10_000) as u32
    }
}

// ---------------------------------------------------------------------------
// Card Instances, Rarity, Print Marks, True Reveal & Curated Fusion
// ---------------------------------------------------------------------------

pub type CardInstanceId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    pub const ALL: [Rarity; 4] = [
        Rarity::Common,
        Rarity::Rare,
        Rarity::Epic,
        Rarity::Legendary,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Rarity::Common => "Common",
            Rarity::Rare => "Rare",
            Rarity::Epic => "Epic",
            Rarity::Legendary => "Legendary",
        }
    }

    pub fn next_tier(self) -> Rarity {
        match self {
            Rarity::Common => Rarity::Rare,
            Rarity::Rare => Rarity::Epic,
            Rarity::Epic | Rarity::Legendary => Rarity::Legendary,
        }
    }

    /// Salvage value in Ink (matches approved mockup `+3–12 Ink`).
    pub fn salvage_ink(self) -> u32 {
        match self {
            Rarity::Common => 3,
            Rarity::Rare => 5,
            Rarity::Epic => 8,
            Rarity::Legendary => 12,
        }
    }

    /// Deterministic Fusion rarity inheritance: `max(a, b)`, or `+1` tier if both parents match
    /// (`Common+Common→Rare`, `Rare+Rare→Epic`, `Epic+Epic→Legendary`, capped at `Legendary`).
    pub fn inherit_fusion(a: Rarity, b: Rarity) -> Rarity {
        if a == b { a.next_tier() } else { a.max(b) }
    }
}

/// Rare aura-independent Print Marks rolled on a small % of card drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardMark {
    /// `-1★` Tier Budget (min `1★`).
    Frugal,
    /// `+1` Expedition HP on kill.
    Leech,
    /// Survives lethal at `1 HP`, once per battle.
    Sturdy,
    /// On death: deal `1` damage to opposite enemy.
    Volatile,
    /// `+1` direct face damage to enemy Expedition HP.
    Honed,
}

impl CardMark {
    pub const ALL: [CardMark; 5] = [
        CardMark::Frugal,
        CardMark::Leech,
        CardMark::Sturdy,
        CardMark::Volatile,
        CardMark::Honed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CardMark::Frugal => "FRUGAL",
            CardMark::Leech => "LEECH",
            CardMark::Sturdy => "STURDY",
            CardMark::Volatile => "VOLATILE",
            CardMark::Honed => "HONED",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            CardMark::Frugal => "-1★ Tier Budget (min 1★).",
            CardMark::Leech => "+1 Expedition HP on kill.",
            CardMark::Sturdy => "Survives lethal at 1 HP, once per battle.",
            CardMark::Volatile => "On death: deal 1 damage to opposite enemy.",
            CardMark::Honed => "+1 face damage to enemy Expedition HP.",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardInstance {
    pub id: CardInstanceId,
    pub card_id: String,
    pub rarity: Rarity,
    pub mark: Option<CardMark>,
    pub fights_survived: u8,
    pub is_true: bool,
    pub print_seed: u64,
}

impl CardInstance {
    /// Deterministic `(pwr, hp)` accounting for `is_true` (reusing `AwokenSpec`) and `Rarity`.
    /// - Common: base stats
    /// - Rare: `+1` to card's highest stat (ties → PWR)
    /// - Epic: `+1 PWR / +1 HP`
    /// - Legendary: `+1 PWR / +1 HP` (+ primary idea bump in `to_unit_spec`)
    pub fn effective_stats(&self, def: &CardDef) -> (i32, i32) {
        let (pwr, hp) = def.stats_for(self.is_true);
        match self.rarity {
            Rarity::Common => (pwr, hp),
            Rarity::Rare => {
                if pwr >= hp {
                    (pwr + 1, hp)
                } else {
                    (pwr, hp + 1)
                }
            }
            Rarity::Epic | Rarity::Legendary => (pwr + 1, hp + 1),
        }
    }

    /// Effective Tier Budget cost (`★`) accounting for `CardMark::Frugal` (`-1★`, min `1★`).
    pub fn effective_tier_cost(&self, def: &CardDef) -> u32 {
        let base = u32::from(def.tier.num());
        if self.mark == Some(CardMark::Frugal) {
            base.saturating_sub(1).max(1)
        } else {
            base
        }
    }

    /// Converts this card instance into a deterministic battle `UnitSpec`, applying `is_true`,
    /// `Rarity` stat bonuses, and `Legendary` `+1` primary idea number / handcrafted bump.
    pub fn to_unit_spec(&self, def: &CardDef) -> UnitSpec {
        let mut spec = def.unit_spec_awoken(self.is_true);
        let (pwr, hp) = self.effective_stats(def);
        spec.pwr = pwr;
        spec.hp = hp;
        if self.is_true {
            spec.name = format!("★ {}", def.name);
        }
        if self.rarity == Rarity::Legendary {
            apply_legendary_idea_bump(def.name, &mut spec);
        }
        spec.print_marks = match self.mark {
            Some(CardMark::Leech) => battle::PrintMarks {
                leech: true,
                ..Default::default()
            },
            Some(CardMark::Sturdy) => battle::PrintMarks {
                sturdy: true,
                ..Default::default()
            },
            Some(CardMark::Volatile) => battle::PrintMarks {
                volatile: true,
                ..Default::default()
            },
            Some(CardMark::Honed) => battle::PrintMarks {
                honed: true,
                ..Default::default()
            },
            Some(CardMark::Frugal) | None => battle::PrintMarks::default(),
        };
        spec
    }

    /// Increments `fights_survived` by `ticks` (`1` normal, `2` Elite). Returns `true` if a base
    /// card just crossed `TRUE_FIGHTS_REQUIRED` and revealed its True form.
    pub fn record_survival(&mut self, def: &CardDef, ticks: u8) -> bool {
        self.fights_survived = self.fights_survived.saturating_add(ticks);
        if !def.is_combined() && !self.is_true && self.fights_survived >= TRUE_FIGHTS_REQUIRED {
            self.is_true = true;
            true
        } else {
            false
        }
    }
}

/// Applies the deterministic Legendary `+1` bump to a card's primary idea number
/// (or a handcrafted bump on non-numeric cards like Captain, Reaper, Mimic, Apprentice).
pub fn apply_legendary_idea_bump(card_name: &str, spec: &mut UnitSpec) {
    // Dual Wielder: Strikes twice -> Strikes 3 times (or True 3 -> 4).
    if spec.strikes >= 2 {
        spec.strikes = spec.strikes.saturating_add(1);
        return;
    }
    // Try bumping the primary numeric parameter on the first matching ability.
    for ability in &mut spec.abilities {
        match &mut ability.effect {
            battle::Effect::AddLaneAura { aura, .. } => {
                if let Some(ch) = aura.charges.as_mut() {
                    *ch = ch.saturating_add(1);
                    return;
                }
            }
            battle::Effect::Damage { amount, .. } => {
                *amount = amount.saturating_add(1);
                return;
            }
            battle::Effect::DamageOppositeAndBelow { front, .. } => {
                *front = front.saturating_add(1);
                return;
            }
            battle::Effect::Buff { pwr, hp, .. } => {
                if *pwr >= *hp {
                    *pwr = pwr.saturating_add(1);
                } else {
                    *hp = hp.saturating_add(1);
                }
                return;
            }
            battle::Effect::DamagePlayer { amount, .. } => {
                *amount = amount.saturating_add(1);
                return;
            }
            battle::Effect::DamagePlayerPerDeadAlly { max, .. } => {
                *max = max.saturating_add(1);
                return;
            }
            battle::Effect::HealPlayer { amount, .. } => {
                *amount = amount.saturating_add(1);
                return;
            }
            battle::Effect::DestroyAboveAndEmpower { pwr, .. } => {
                *pwr = pwr.saturating_add(1);
                return;
            }
            battle::Effect::BoundLeftStrikeDamageOpposite { amount } => {
                *amount = amount.saturating_add(1);
                return;
            }
            battle::Effect::Summon { unit, .. } => {
                unit.pwr = unit.pwr.saturating_add(1);
                unit.hp = unit.hp.saturating_add(1);
                return;
            }
            battle::Effect::ReduceEnemyFaceStrikes { by } => {
                *by = by.saturating_add(1);
                return;
            }
            battle::Effect::AddTeamAura { aura, .. } => {
                // Reaper's Vengeance: +1 -> +2 PWR on ally death; Captain's Armor: handcrafted +1 Shield here.
                let mut bumped_rally = false;
                for hook in &mut aura.hooks {
                    if let battle::AuraHook::Rally { pwr, .. } = hook {
                        *pwr = pwr.saturating_add(1);
                        bumped_rally = true;
                    }
                }
                if bumped_rally {
                    return;
                }
            }
            battle::Effect::CopyIdea {
                mode: battle::CopyMode::AppendPrinted { max_gained, .. },
                ..
            } => {
                *max_gained = max_gained.saturating_add(1);
                return;
            }
            _ => {}
        }
    }
    // Handcrafted bump for purely non-numeric cards (Captain, Mimic, Apprentice base):
    // Start of battle: Add Shield ×1 here (or +1/+0 if already maxed lines).
    let _ = card_name;
    if spec.abilities.len() < battle::MAX_LINES {
        spec.abilities.push(battle::Ability {
            trigger: battle::Trigger::StartOfBattle,
            effect: battle::Effect::AddLaneAura {
                aura: engine_aura(AuraId::Shield, Some(1), false),
                place: battle::LanePlace::Mine,
            },
            condition: battle::Condition::Always,
            inherited_from: None,
            rounds: None,
            specific_rounds: None,
            once_per_round: false,
            max_per_round: None,
        });
    } else {
        spec.pwr = spec.pwr.saturating_add(1);
    }
}

/// Short human-readable summary of a card's Legendary primary idea bump (for tooltips & Slice 2).
pub fn legendary_idea_note(card_name: &str) -> &'static str {
    match card_name {
        "Knight" | "Paladin" => "SHIELD +1 charge",
        "Dual Wielder" => "+1 strike per beat",
        "Lich" | "Necromancer" => "Skeleton +1/+1",
        "Beastmaster" | "Pack Leader" => "Wolf +1/+1",
        "Dragon Egg" | "Plague Drake" => "Dragon +1/+1",
        "Druid" | "Thornblade" | "Grovekeeper" => "THORNS +1 charge",
        "Hexer" | "Enchanter" => "HEX +1 charge",
        "Archer" | "Battle Mage" => "Ability damage +1",
        "Vanguard" | "Soulwarden" => "SHIELD +1 charge",
        "Captain" | "Mimic" => "Start of battle: SHIELD ×1",
        "Reaper" => "VENGEANCE +2 PWR",
        "Apprentice" => "+1 copied idea capacity",
        "Vampire" => "Steal +1 HP",
        "Berserker" => "Strike face damage +1",
        "Squire" | "Bannerman" | "Treant" | "Cultist" => "Buff +1",
        "Runeguard" => "Face strike reduction +1",
        "Doombringer" => "Dead-ally cap +1",
        _ => "Primary idea +1",
    }
}

/// Looks up a curated fusion result for two base card names (order-independent).
pub fn lookup_curated_fusion(a: &str, b: &str) -> Option<&'static str> {
    CURATED_FUSIONS.iter().find_map(|r| {
        if (r.parent_a == a && r.parent_b == b) || (r.parent_a == b && r.parent_b == a) {
            Some(r.result)
        } else {
            None
        }
    })
}

// ---------------------------------------------------------------------------
// Consumable Auras (3-Slot Aura Belt & Ink Press)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsumableAura {
    pub id: u64,
    pub aura: AuraId,
    pub charges: Option<u32>,
}

impl ConsumableAura {
    pub fn is_lane_aura(&self) -> bool {
        aura(self.aura).kind == AuraKind::Lane
    }

    pub fn short_label(&self) -> String {
        let def = aura(self.aura);
        match self.charges {
            Some(c) => format!("◈ {} ×{c}", def.name.to_uppercase()),
            None => format!("✦ {}", def.name.to_uppercase()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuraPlacement {
    Lane(usize),
    Team,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmedAura {
    pub aura: ConsumableAura,
    pub placement: AuraPlacement,
}

// ---------------------------------------------------------------------------
// Drop Odds (Exact DESIGN.md numbers in basis points, summing to 10,000)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropOdds {
    pub common_bps: u32,
    pub rare_bps: u32,
    pub epic_bps: u32,
    pub legendary_bps: u32,
}

impl DropOdds {
    pub const fn sum_bps(self) -> u32 {
        self.common_bps + self.rare_bps + self.epic_bps + self.legendary_bps
    }

    pub fn roll(self, rng: &mut SplitMix64) -> Rarity {
        let r = rng.gen_bps();
        if r < self.common_bps {
            Rarity::Common
        } else if r < self.common_bps + self.rare_bps {
            Rarity::Rare
        } else if r < self.common_bps + self.rare_bps + self.epic_bps {
            Rarity::Epic
        } else {
            Rarity::Legendary
        }
    }
}

/// Skirmish (Visible PvE): `88% Common / 10.5% Rare / 1.45% Epic / 0.05% Legendary`.
pub const SKIRMISH_DROP_ODDS: DropOdds = DropOdds {
    common_bps: 8800,
    rare_bps: 1050,
    epic_bps: 145,
    legendary_bps: 5,
};

/// Hidden PvP Shadow: `66% Common / 26% Rare / 7.7% Epic / 0.3% Legendary`.
pub const SHADOW_DROP_ODDS: DropOdds = DropOdds {
    common_bps: 6600,
    rare_bps: 2600,
    epic_bps: 770,
    legendary_bps: 30,
};

/// Elite PvE: `35% Common / 46% Rare / 18% Epic / 1.0% Legendary`.
pub const ELITE_DROP_ODDS: DropOdds = DropOdds {
    common_bps: 3500,
    rare_bps: 4600,
    epic_bps: 1800,
    legendary_bps: 100,
};

/// Outpost Champion (Depth 10): `10% Common / 35% Rare / 52% Epic / 3.0% Legendary`.
pub const CHAMPION_DROP_ODDS: DropOdds = DropOdds {
    common_bps: 1000,
    rare_bps: 3500,
    epic_bps: 5200,
    legendary_bps: 300,
};

// ---------------------------------------------------------------------------
// Encounters, Seeded Shadow & Champion Pools, and 10-Depth Map Graph
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterUnit {
    pub card_id: String,
    pub rarity: Rarity,
    pub mark: Option<CardMark>,
    pub is_true: bool,
}

impl EncounterUnit {
    pub fn plain(card_id: impl Into<String>) -> Self {
        Self {
            card_id: card_id.into(),
            rarity: Rarity::Common,
            mark: None,
            is_true: false,
        }
    }

    pub fn to_unit_spec(&self, def: &CardDef) -> UnitSpec {
        let tmp = CardInstance {
            id: 0,
            card_id: self.card_id.clone(),
            rarity: self.rarity,
            mark: self.mark,
            fights_survived: if self.is_true { TRUE_FIGHTS_REQUIRED } else { 0 },
            is_true: self.is_true,
            print_seed: 0,
        };
        tmp.to_unit_spec(def)
    }

    pub fn effective_tier_cost(&self, def: &CardDef) -> u32 {
        let base = u32::from(def.tier.num());
        if self.mark == Some(CardMark::Frugal) {
            base.saturating_sub(1).max(1)
        } else {
            base
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterAura {
    pub aura: AuraId,
    pub placement: AuraPlacement,
    pub charges: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterBoard {
    pub name: String,
    pub subtitle: String,
    /// Bottom → top stacks per lane.
    pub lanes: [Vec<EncounterUnit>; LANES],
    pub auras: Vec<EncounterAura>,
}

impl EncounterBoard {
    pub fn budget_used(&self, defs: &HashMap<&str, &CardDef>) -> u32 {
        self.lanes
            .iter()
            .flatten()
            .filter_map(|u| defs.get(u.card_id.as_str()).map(|d| u.effective_tier_cost(d)))
            .sum()
    }

    pub fn to_stacked_team(&self, defs: &HashMap<&str, &CardDef>) -> StackedTeam {
        std::array::from_fn(|l| {
            self.lanes[l]
                .iter()
                .filter_map(|u| defs.get(u.card_id.as_str()).map(|d| u.to_unit_spec(d)))
                .collect()
        })
    }

    pub fn to_initial_enemy_auras(&self) -> Vec<InitialAura> {
        self.auras
            .iter()
            .map(|a| {
                let scope = match a.placement {
                    AuraPlacement::Lane(lane) => AuraScope::Lane {
                        side: Side::Enemy,
                        lane: lane.min(LANES - 1),
                    },
                    AuraPlacement::Team => AuraScope::Team { side: Side::Enemy },
                };
                InitialAura {
                    scope,
                    owner_side: Side::Enemy,
                    spec: engine_aura(a.aura, a.charges, false),
                }
            })
            .collect()
    }

    pub fn to_player_snapshot(
        &self,
        depth: u8,
        defs: &HashMap<&str, &CardDef>,
        player_tag: impl Into<String>,
    ) -> PlayerBoardSnapshot {
        let lanes = std::array::from_fn(|l| {
            self.lanes[l]
                .iter()
                .map(|u| SnapshotCard {
                    card_id: u.card_id.clone(),
                    awoken: u.is_true,
                })
                .collect()
        });
        let tier_budget_sum = self.budget_used(defs);
        PlayerBoardSnapshot {
            round: u32::from(depth),
            lanes,
            tier_budget_sum,
            player_tag: player_tag.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChampionEncounter {
    pub id: String,
    pub name: String,
    pub title: String,
    pub board: EncounterBoard,
    pub snapshot: PlayerBoardSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShadowEntry {
    pub depth: u8,
    pub player_tag: String,
    pub snapshot: PlayerBoardSnapshot,
    pub board: EncounterBoard,
}

pub type NodeId = usize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    /// 100% visible color-themed PvE squad (`~1★` below budget).
    Skirmish {
        color: CardColor,
        encounter: EncounterBoard,
    },
    /// 100% visible opt-in challenge: Fusion or True leader, `0..+1★` above budget,
    /// guaranteed Aura + `2` True ticks.
    Elite {
        color: CardColor,
        encounter: EncounterBoard,
    },
    /// 100% hidden before Fight: same-depth `PlayerBoardSnapshot` from seeded local pool.
    Shadow {
        snapshot: PlayerBoardSnapshot,
        encounter: EncounterBoard,
    },
    /// Campfire / Shrine: optional `+6 HP` heal instead of fighting.
    Shrine { heal_hp: i32 },
    /// Exit gate at Depths 3, 6, 9: safely bank Board + Hand + Ink into Stash.
    Exit,
    /// Depth 10 Outpost Champion (100% visible from Outpost).
    Champion {
        champion_id: String,
        snapshot: PlayerBoardSnapshot,
        encounter: EncounterBoard,
    },
}

impl NodeKind {
    pub fn short_label(&self) -> &'static str {
        match self {
            NodeKind::Skirmish { .. } => "Skirmish",
            NodeKind::Elite { .. } => "Elite",
            NodeKind::Shadow { .. } => "Shadow ?",
            NodeKind::Shrine { .. } => "Shrine +6",
            NodeKind::Exit => "Exit Gate",
            NodeKind::Champion { .. } => "Champion",
        }
    }

    pub fn is_combat(&self) -> bool {
        matches!(
            self,
            NodeKind::Skirmish { .. }
                | NodeKind::Elite { .. }
                | NodeKind::Shadow { .. }
                | NodeKind::Champion { .. }
        )
    }

    pub fn is_hidden(&self) -> bool {
        matches!(self, NodeKind::Shadow { .. })
    }

    pub fn drop_odds(&self) -> Option<DropOdds> {
        match self {
            NodeKind::Skirmish { .. } => Some(SKIRMISH_DROP_ODDS),
            NodeKind::Shadow { .. } => Some(SHADOW_DROP_ODDS),
            NodeKind::Elite { .. } => Some(ELITE_DROP_ODDS),
            NodeKind::Champion { .. } => Some(CHAMPION_DROP_ODDS),
            NodeKind::Shrine { .. } | NodeKind::Exit => None,
        }
    }

    pub fn encounter(&self) -> Option<&EncounterBoard> {
        match self {
            NodeKind::Skirmish { encounter, .. }
            | NodeKind::Elite { encounter, .. }
            | NodeKind::Shadow { encounter, .. }
            | NodeKind::Champion { encounter, .. } => Some(encounter),
            NodeKind::Shrine { .. } | NodeKind::Exit => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapNode {
    pub id: NodeId,
    /// `1..=10` (`10` = Outpost Champion).
    pub depth: u8,
    /// Visual column `0..3` on the Parchment Map Overlay.
    pub col: u8,
    pub kind: NodeKind,
    pub next: Vec<NodeId>,
    pub visited: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapGraph {
    pub route_name: String,
    pub seed: u64,
    pub nodes: Vec<MapNode>,
    pub champion: ChampionEncounter,
}

impl MapGraph {
    pub fn node(&self, id: NodeId) -> Option<&MapNode> {
        self.nodes.get(id)
    }

    pub fn nodes_at_depth(&self, depth: u8) -> Vec<&MapNode> {
        self.nodes.iter().filter(|n| n.depth == depth).collect()
    }

    pub fn reachable_from(&self, current: Option<NodeId>) -> Vec<NodeId> {
        match current {
            None => self
                .nodes
                .iter()
                .filter(|n| n.depth == 1)
                .map(|n| n.id)
                .collect(),
            Some(id) => self
                .nodes
                .get(id)
                .map(|n| n.next.clone())
                .unwrap_or_default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Seeded Local Pools (~25 Shadows across Depths 1–9, 5 Depth-10 Champions)
// ---------------------------------------------------------------------------

fn defs_map(defs: &[CardDef]) -> HashMap<&str, &CardDef> {
    defs.iter().map(|d| (d.name, d)).collect()
}

fn eu(
    card_id: &str,
    rarity: Rarity,
    mark: Option<CardMark>,
    is_true: bool,
) -> EncounterUnit {
    EncounterUnit {
        card_id: card_id.to_string(),
        rarity,
        mark,
        is_true,
    }
}

/// Local seeded pool of 5 distinct 12★ Depth 10 Outpost Champions (Slice 1).
/// Index 0 is `Ilya · Ashen Warden`, matching the Council-approved HTML mockup.
pub fn seeded_champion_pool(defs: &[CardDef]) -> Vec<ChampionEncounter> {
    let map = defs_map(defs);
    type ChampionSpecRow = (
        &'static str,
        &'static str,
        &'static str,
        [Vec<EncounterUnit>; LANES],
        Vec<EncounterAura>,
    );
    let specs: Vec<ChampionSpecRow> = vec![
        (
            "champ-ilya",
            "Ilya · Ashen Warden",
            "12★ · Depth 10 Outpost Champion",
            [
                // L1: Squire (1★) buried below Paladin (3★) = 4★ + Shield x2
                vec![
                    eu("Squire", Rarity::Common, None, false),
                    eu("Paladin", Rarity::Rare, None, false),
                ],
                // L2: ★ Reaper FRUGAL (1★)
                vec![eu("Reaper", Rarity::Rare, Some(CardMark::Frugal), true)],
                // L3: Lich Legendary (3★)
                vec![eu("Lich", Rarity::Legendary, None, false)],
                // L4: Vampire LEECH (3★)
                vec![eu("Vampire", Rarity::Rare, Some(CardMark::Leech), false)],
                // L5: Hexer (1★) -> total 4+1+3+3+1 = 12★
                vec![eu("Hexer", Rarity::Common, None, false)],
            ],
            vec![
                EncounterAura {
                    aura: AuraId::Shield,
                    placement: AuraPlacement::Lane(0),
                    charges: Some(2),
                },
                EncounterAura {
                    aura: AuraId::Vengeance,
                    placement: AuraPlacement::Team,
                    charges: None,
                },
            ],
        ),
        (
            "champ-mira",
            "Archon Mira",
            "12★ · Radiant Shieldwall Champion",
            [
                // 1 + 3 = 4★
                vec![
                    eu("Squire", Rarity::Rare, None, true),
                    eu("Pack Leader", Rarity::Epic, None, false),
                ],
                // 3★
                vec![eu("Runeguard", Rarity::Rare, None, false)],
                // 1 + 4 = 5★ -> total 12★
                vec![
                    eu("Hexer", Rarity::Rare, None, true),
                    eu("Soulwarden", Rarity::Epic, None, false),
                ],
                vec![],
                vec![],
            ],
            vec![EncounterAura {
                aura: AuraId::Armor,
                placement: AuraPlacement::Team,
                charges: None,
            }],
        ),
        (
            "champ-vesper",
            "Vesper · Dread Choir",
            "12★ · Entropy & Sacrifice Champion",
            [
                // 1 + 4 = 5★
                vec![
                    eu("Cultist", Rarity::Rare, None, true),
                    eu("Doombringer", Rarity::Epic, None, false),
                ],
                // 2 + 2 = 4★ (Berserker FRUGAL = 2★)
                vec![
                    eu("Necromancer", Rarity::Rare, None, true),
                    eu("Berserker", Rarity::Rare, Some(CardMark::Frugal), false),
                ],
                // 2★ (Vampire FRUGAL) + 1★ Archer = 3★ -> total 12★
                vec![eu("Vampire", Rarity::Common, Some(CardMark::Frugal), false)],
                vec![eu("Archer", Rarity::Rare, Some(CardMark::Honed), false)],
                vec![],
            ],
            vec![EncounterAura {
                aura: AuraId::Vengeance,
                placement: AuraPlacement::Team,
                charges: None,
            }],
        ),
        (
            "champ-sylvanus",
            "Sylvanus · Briar Crown",
            "12★ · Thorns & Growth Champion",
            [
                // 1 + 4 = 5★
                vec![
                    eu("Druid", Rarity::Rare, None, true),
                    eu("Grovekeeper", Rarity::Epic, None, false),
                ],
                // 2 + 2 = 4★
                vec![
                    eu("Beastmaster", Rarity::Rare, None, true),
                    eu("Thornblade", Rarity::Rare, None, false),
                ],
                // 2★
                vec![eu("Mimic", Rarity::Rare, None, false)],
                // 1★ -> total 12★
                vec![eu("Hexer", Rarity::Common, None, false)],
                vec![],
            ],
            vec![EncounterAura {
                aura: AuraId::Thorns,
                placement: AuraPlacement::Lane(0),
                charges: Some(2),
            }],
        ),
        (
            "champ-kael",
            "Seraph Kael",
            "12★ · Sunblade Vanguard Champion",
            [
                // 1 + 2 = 3★
                vec![
                    eu("Knight", Rarity::Rare, None, true),
                    eu("Vanguard", Rarity::Epic, None, false),
                ],
                // 2 + 2 = 4★
                vec![
                    eu("Captain", Rarity::Rare, None, false),
                    eu("Bannerman", Rarity::Rare, None, false),
                ],
                // 1 + 3 = 4★
                vec![
                    eu("Dual Wielder", Rarity::Rare, None, true),
                    eu("Battle Mage", Rarity::Epic, None, false),
                ],
                // 1★ -> total 12★
                vec![eu("Squire", Rarity::Common, None, false)],
                vec![],
            ],
            vec![EncounterAura {
                aura: AuraId::Armor,
                placement: AuraPlacement::Team,
                charges: None,
            }],
        ),
    ];

    specs
        .into_iter()
        .map(|(id, name, subtitle, lanes, auras)| {
            let board = EncounterBoard {
                name: name.to_string(),
                subtitle: subtitle.to_string(),
                lanes,
                auras,
            };
            let snapshot = board.to_player_snapshot(MAX_DEPTH, &map, name);
            ChampionEncounter {
                id: id.to_string(),
                name: name.to_string(),
                title: subtitle.to_string(),
                board,
                snapshot,
            }
        })
        .collect()
}

/// Local seeded pool of 27 Hidden PvP `PlayerBoardSnapshot` Shadows across Depths 1–9
/// (3 distinct Shadows per depth, all obeying each depth's rising `3★ → 11★` Tier Budget).
pub fn seeded_shadow_pool(defs: &[CardDef]) -> Vec<ShadowEntry> {
    let map = defs_map(defs);
    type LaneRow = [Vec<(&'static str, bool, Rarity)>; LANES];
    let rows: Vec<(u8, &'static str, LaneRow)> = vec![
        // Depth 1 (3★)
        (1, "Orin", [vec![("Knight", false, Rarity::Common)], vec![], vec![("Archer", false, Rarity::Common)], vec![], vec![("Squire", false, Rarity::Common)]]),
        (1, "Vex", [vec![("Dual Wielder", false, Rarity::Common)], vec![("Druid", false, Rarity::Common)], vec![], vec![("Hexer", false, Rarity::Common)], vec![]]),
        (1, "Bram", [vec![("Dragon Egg", false, Rarity::Common), ("Cultist", false, Rarity::Common)], vec![], vec![("Knight", false, Rarity::Common)], vec![], vec![]]),
        // Depth 2 (4★)
        (2, "Talia", [vec![("Squire", false, Rarity::Common), ("Dual Wielder", false, Rarity::Rare)], vec![("Bannerman", false, Rarity::Common)], vec![], vec![], vec![]]),
        (2, "Korr", [vec![("Knight", false, Rarity::Common)], vec![("Captain", false, Rarity::Common)], vec![("Archer", false, Rarity::Common)], vec![], vec![]]),
        (2, "Nyx", [vec![("Cultist", false, Rarity::Common), ("Dragon Egg", false, Rarity::Common)], vec![("Reaper", false, Rarity::Common)], vec![], vec![], vec![]]),
        // Depth 3 (5★)
        (3, "Sable", [vec![("Druid", false, Rarity::Common), ("Beastmaster", false, Rarity::Common)], vec![("Archer", false, Rarity::Rare)], vec![("Hexer", false, Rarity::Common)], vec![], vec![]]),
        (3, "Maren", [vec![("Knight", false, Rarity::Rare)], vec![("Necromancer", false, Rarity::Common)], vec![("Reaper", false, Rarity::Common)], vec![], vec![]]),
        (3, "Juno", [vec![("Squire", false, Rarity::Common), ("Vanguard", false, Rarity::Common)], vec![("Mimic", false, Rarity::Common)], vec![], vec![], vec![]]),
        // Depth 4 (6★)
        (4, "Dax", [vec![("Knight", true, Rarity::Common), ("Archer", false, Rarity::Rare)], vec![("Bannerman", false, Rarity::Common)], vec![("Captain", false, Rarity::Common)], vec![], vec![]]),
        (4, "Cinder", [vec![("Dual Wielder", false, Rarity::Rare)], vec![("Berserker", false, Rarity::Common)], vec![("Squire", false, Rarity::Common)], vec![("Archer", false, Rarity::Common)], vec![]]),
        (4, "Lira", [vec![("Druid", false, Rarity::Common), ("Thornblade", false, Rarity::Common)], vec![("Beastmaster", false, Rarity::Common)], vec![("Hexer", false, Rarity::Common)], vec![], vec![]]),
        // Depth 5 (7★)
        (5, "Gideon", [vec![("Squire", true, Rarity::Common), ("Paladin", false, Rarity::Common)], vec![("Bannerman", false, Rarity::Common)], vec![("Hexer", false, Rarity::Common)], vec![], vec![]]),
        (5, "Morwen", [vec![("Cultist", false, Rarity::Common), ("Plague Drake", false, Rarity::Rare)], vec![("Necromancer", false, Rarity::Common)], vec![("Reaper", false, Rarity::Common)], vec![], vec![]]),
        (5, "Toren", [vec![("Apprentice", false, Rarity::Common)], vec![("Enchanter", false, Rarity::Common)], vec![("Mimic", false, Rarity::Rare)], vec![], vec![]]),
        // Depth 6 (8★)
        (6, "Kestrel", [vec![("Knight", true, Rarity::Rare), ("Pack Leader", false, Rarity::Common)], vec![("Bannerman", false, Rarity::Common)], vec![("Druid", false, Rarity::Common)], vec![("Archer", false, Rarity::Common)], vec![]]),
        (6, "Riven", [vec![("Squire", false, Rarity::Common), ("Berserker", false, Rarity::Rare)], vec![("Vampire", false, Rarity::Common)], vec![("Hexer", true, Rarity::Common)], vec![], vec![]]),
        (6, "Oakhart", [vec![("Druid", true, Rarity::Common), ("Treant", false, Rarity::Common)], vec![("Beastmaster", false, Rarity::Rare)], vec![("Thornblade", false, Rarity::Common)], vec![], vec![]]),
        // Depth 7 (9★)
        (7, "Valen", [vec![("Knight", true, Rarity::Rare), ("Paladin", false, Rarity::Rare)], vec![("Runeguard", false, Rarity::Common)], vec![("Mimic", false, Rarity::Common)], vec![], vec![]]),
        (7, "Ashka", [vec![("Dual Wielder", true, Rarity::Rare)], vec![("Battle Mage", false, Rarity::Common)], vec![("Berserker", false, Rarity::Common)], vec![("Captain", false, Rarity::Common)], vec![]]),
        (7, "Veyra", [vec![("Cultist", true, Rarity::Common), ("Lich", false, Rarity::Rare)], vec![("Vampire", false, Rarity::Common)], vec![("Reaper", false, Rarity::Common)], vec![], vec![]]),
        // Depth 8 (10★)
        (8, "Solis", [vec![("Squire", true, Rarity::Rare), ("Soulwarden", false, Rarity::Rare)], vec![("Captain", false, Rarity::Rare)], vec![("Enchanter", false, Rarity::Common)], vec![], vec![]]),
        (8, "Draven", [vec![("Dragon Egg", true, Rarity::Common), ("Doombringer", false, Rarity::Rare)], vec![("Necromancer", true, Rarity::Common)], vec![("Berserker", false, Rarity::Rare)], vec![], vec![]]),
        (8, "Rowan", [vec![("Druid", true, Rarity::Rare), ("Grovekeeper", false, Rarity::Rare)], vec![("Pack Leader", false, Rarity::Common)], vec![("Beastmaster", false, Rarity::Common)], vec![], vec![]]),
        // Depth 9 (11★)
        (9, "Aurelia", [vec![("Knight", true, Rarity::Rare), ("Soulwarden", false, Rarity::Epic)], vec![("Runeguard", false, Rarity::Rare)], vec![("Paladin", false, Rarity::Rare)], vec![], vec![]]),
        (9, "Malakor", [vec![("Cultist", true, Rarity::Rare), ("Doombringer", false, Rarity::Epic)], vec![("Lich", false, Rarity::Rare)], vec![("Vampire", false, Rarity::Rare)], vec![], vec![]]),
        (9, "Zephyr", [vec![("Dual Wielder", true, Rarity::Epic)], vec![("Battle Mage", false, Rarity::Rare)], vec![("Grovekeeper", false, Rarity::Rare)], vec![("Enchanter", false, Rarity::Rare)], vec![]]),
    ];

    rows.into_iter()
        .map(|(depth, tag, lanes)| {
            let board = EncounterBoard {
                name: format!("Shadow · {tag}"),
                subtitle: format!("Hidden Depth {depth} Shadow · {}★ Budget", depth_tier_budget(depth)),
                lanes: lanes.map(|lane| {
                    lane.into_iter()
                        .map(|(id, is_true, rarity)| eu(id, rarity, None, is_true))
                        .collect()
                }),
                auras: Vec::new(),
            };
            let snapshot = board.to_player_snapshot(depth, &map, tag);
            ShadowEntry {
                depth,
                player_tag: tag.to_string(),
                snapshot,
                board,
            }
        })
        .collect()
}

fn color_squad_name(color: CardColor, elite: bool) -> &'static str {
    match (color, elite) {
        (CardColor::Gold, false) => "Sunshield Patrol",
        (CardColor::Gold, true) => "Gilded Warden",
        (CardColor::Crimson, false) => "Crimson Vanguard",
        (CardColor::Crimson, true) => "Ember Warlord",
        (CardColor::Cobalt, false) => "Mirror Scouts",
        (CardColor::Cobalt, true) => "Cobalt Warden",
        (CardColor::Emerald, false) => "Briar Pack",
        (CardColor::Emerald, true) => "Elder Canopy",
        (CardColor::Violet, false) => "Ashen Choir",
        (CardColor::Violet, true) => "Dread Prelate",
    }
}

fn build_skirmish_encounter(
    defs: &[CardDef],
    color: CardColor,
    depth: u8,
    rng: &mut SplitMix64,
) -> EncounterBoard {
    let budget = depth_tier_budget(depth);
    // ~1★ below player budget (min 2★ at Depth 1).
    let target = budget.saturating_sub(1).max(2);
    let mut pool: Vec<&CardDef> = defs
        .iter()
        .filter(|d| !d.is_combined() && d.primary == color && u32::from(d.tier.num()) <= target)
        .collect();
    if pool.is_empty() {
        pool = defs.iter().filter(|d| !d.is_combined() && d.tier == Tier::One).collect();
    }
    let mut lanes: [Vec<EncounterUnit>; LANES] = Default::default();
    let mut spent = 0u32;
    let mut attempts = 0usize;
    while spent < target && attempts < 24 {
        attempts += 1;
        let rem = target - spent;
        let candidates: Vec<&CardDef> = pool
            .iter()
            .copied()
            .filter(|d| u32::from(d.tier.num()) <= rem)
            .collect();
        let Some(&picked) = candidates.get(rng.gen_range(candidates.len().max(1))) else {
            break;
        };
        // Leave at least one lane open on low depths for tactical readability.
        let lane_cap = if depth <= 4 { 4 } else { LANES };
        let lane = rng.gen_range(lane_cap);
        let rarity = if depth >= 6 && rng.gen_range(4) == 0 {
            Rarity::Rare
        } else {
            Rarity::Common
        };
        lanes[lane].push(eu(picked.name, rarity, None, false));
        spent += u32::from(picked.tier.num());
    }
    EncounterBoard {
        name: color_squad_name(color, false).to_string(),
        subtitle: format!("{} · {}★ · all shown", color.id(), spent),
        lanes,
        auras: Vec::new(),
    }
}

fn build_elite_encounter(
    defs: &[CardDef],
    color: CardColor,
    depth: u8,
    rng: &mut SplitMix64,
) -> EncounterBoard {
    let budget = depth_tier_budget(depth);
    // 0..+1★ above budget.
    let target = budget + (rng.gen_range(2) as u32);
    let mut lanes: [Vec<EncounterUnit>; LANES] = Default::default();
    let mut spent = 0u32;

    // Leader: Curated Fusion of this color (if budget allows) or a True base card of this color.
    let fusions: Vec<&CardDef> = defs
        .iter()
        .filter(|d| {
            d.is_combined()
                && (d.primary == color || d.secondary == Some(color))
                && u32::from(d.tier.num()) <= target
        })
        .collect();
    let leader_is_fusion = !fusions.is_empty() && (depth >= 4 || rng.gen_range(2) == 0);
    if leader_is_fusion {
        let leader = fusions[rng.gen_range(fusions.len())];
        lanes[0].push(eu(leader.name, Rarity::Rare, None, false));
        spent += u32::from(leader.tier.num());
    } else {
        let base_leaders: Vec<&CardDef> = defs
            .iter()
            .filter(|d| !d.is_combined() && d.primary == color && u32::from(d.tier.num()) <= target)
            .collect();
        let leader = base_leaders[rng.gen_range(base_leaders.len())];
        lanes[0].push(eu(leader.name, Rarity::Rare, None, true));
        spent += u32::from(leader.tier.num());
    }

    let supports: Vec<&CardDef> = defs
        .iter()
        .filter(|d| !d.is_combined() && d.primary == color)
        .collect();
    let mut attempts = 0usize;
    while spent < target && attempts < 24 {
        attempts += 1;
        let rem = target - spent;
        let candidates: Vec<&CardDef> = supports
            .iter()
            .copied()
            .filter(|d| u32::from(d.tier.num()) <= rem)
            .collect();
        let Some(&picked) = candidates.get(rng.gen_range(candidates.len().max(1))) else {
            break;
        };
        let lane = 1 + rng.gen_range(LANES - 1);
        lanes[lane].push(eu(picked.name, Rarity::Common, None, false));
        spent += u32::from(picked.tier.num());
    }

    let leader_aura = match color {
        CardColor::Gold => AuraId::Shield,
        CardColor::Emerald => AuraId::Thorns,
        CardColor::Cobalt => AuraId::Hex,
        CardColor::Crimson => AuraId::Shield,
        CardColor::Violet => AuraId::Hex,
    };
    let auras = vec![EncounterAura {
        aura: leader_aura,
        placement: AuraPlacement::Lane(0),
        charges: Some(1),
    }];
    let leader_tag = if leader_is_fusion {
        "Fusion leader"
    } else {
        "★ True leader"
    };
    EncounterBoard {
        name: color_squad_name(color, true).to_string(),
        subtitle: format!(
            "{} · {}★ · {leader_tag} · +1 Aura · +2 True",
            color.id(),
            spent
        ),
        lanes,
        auras,
    }
}

/// Generates a deterministic Slay-the-Spire–style 10-depth route graph (9 depths + Depth 10 Champion).
pub fn generate_map_graph(
    defs: &[CardDef],
    seed: u64,
    champion: ChampionEncounter,
) -> MapGraph {
    let mut rng = SplitMix64::new(seed ^ 0x4D41_505F_3031);
    let shadows = seeded_shadow_pool(defs);
    let colors = [
        CardColor::Gold,
        CardColor::Crimson,
        CardColor::Cobalt,
        CardColor::Emerald,
        CardColor::Violet,
    ];
    let pick_color = |rng: &mut SplitMix64| colors[rng.gen_range(colors.len())];
    let pick_shadow = |depth: u8, rng: &mut SplitMix64| -> NodeKind {
        let matching: Vec<&ShadowEntry> = shadows.iter().filter(|s| s.depth == depth).collect();
        let entry = matching[rng.gen_range(matching.len())];
        NodeKind::Shadow {
            snapshot: entry.snapshot.clone(),
            encounter: entry.board.clone(),
        }
    };

    let mut nodes: Vec<MapNode> = Vec::new();
    let mut depth_ids: Vec<Vec<NodeId>> = Vec::with_capacity(usize::from(MAX_DEPTH));

    for depth in 1..=MAX_DEPTH {
        let mut row = Vec::new();
        if depth == MAX_DEPTH {
            let id = nodes.len();
            nodes.push(MapNode {
                id,
                depth,
                col: 1,
                kind: NodeKind::Champion {
                    champion_id: champion.id.clone(),
                    snapshot: champion.snapshot.clone(),
                    encounter: champion.board.clone(),
                },
                next: Vec::new(),
                visited: false,
            });
            row.push(id);
        } else {
            // 3 columns per depth (0..3) with guaranteed structure:
            // - Depth 1: [Skirmish, Skirmish, Shadow] so D1 always has clean visible Skirmishes.
            // - Exit Depths (3, 6, 9): [Skirmish/Elite, Exit Gate, Shadow/Shrine] so Exit is always reachable!
            // - Other Depths (2, 4, 5, 7, 8): [Elite/Shrine, Skirmish, Shadow] mix.
            let kinds: [NodeKind; 3] = match depth {
                1 => {
                    let c0 = pick_color(&mut rng);
                    let c1 = pick_color(&mut rng);
                    [
                        NodeKind::Skirmish {
                            color: c0,
                            encounter: build_skirmish_encounter(defs, c0, depth, &mut rng),
                        },
                        NodeKind::Skirmish {
                            color: c1,
                            encounter: build_skirmish_encounter(defs, c1, depth, &mut rng),
                        },
                        pick_shadow(depth, &mut rng),
                    ]
                }
                3 | 6 | 9 => {
                    let c0 = pick_color(&mut rng);
                    let left = if depth == 3 {
                        NodeKind::Skirmish {
                            color: c0,
                            encounter: build_skirmish_encounter(defs, c0, depth, &mut rng),
                        }
                    } else {
                        NodeKind::Elite {
                            color: c0,
                            encounter: build_elite_encounter(defs, c0, depth, &mut rng),
                        }
                    };
                    let right = if depth == 6 {
                        NodeKind::Shrine {
                            heal_hp: SHRINE_HEAL_HP,
                        }
                    } else {
                        pick_shadow(depth, &mut rng)
                    };
                    [left, NodeKind::Exit, right]
                }
                2 | 5 | 8 => {
                    let c0 = pick_color(&mut rng);
                    let c1 = pick_color(&mut rng);
                    [
                        NodeKind::Shrine {
                            heal_hp: SHRINE_HEAL_HP,
                        },
                        NodeKind::Skirmish {
                            color: c1,
                            encounter: build_skirmish_encounter(defs, c1, depth, &mut rng),
                        },
                        if depth == 2 {
                            NodeKind::Skirmish {
                                color: c0,
                                encounter: build_skirmish_encounter(defs, c0, depth, &mut rng),
                            }
                        } else {
                            pick_shadow(depth, &mut rng)
                        },
                    ]
                }
                _ => {
                    // Depths 4, 7: Elite / Skirmish / Shadow fork (matches mockup View 3!)
                    let c0 = pick_color(&mut rng);
                    let c1 = pick_color(&mut rng);
                    [
                        NodeKind::Elite {
                            color: c0,
                            encounter: build_elite_encounter(defs, c0, depth, &mut rng),
                        },
                        NodeKind::Skirmish {
                            color: c1,
                            encounter: build_skirmish_encounter(defs, c1, depth, &mut rng),
                        },
                        pick_shadow(depth, &mut rng),
                    ]
                }
            };
            for (col, kind) in kinds.into_iter().enumerate() {
                let id = nodes.len();
                nodes.push(MapNode {
                    id,
                    depth,
                    col: col as u8,
                    kind,
                    next: Vec::new(),
                    visited: false,
                });
                row.push(id);
            }
        }
        depth_ids.push(row);
    }

    // Wire forward edges across Depths 1..10:
    // - Exit nodes are terminal (extracting ends the run).
    // - Every node at depth D connects to its adjacent columns at D+1; when D+1 is an Exit depth
    //   (3, 6, 9), EVERY node at D connects to the center Exit gate so you can always extract.
    // - Every non-Exit node at Depth 9 connects to the Depth 10 Champion.
    for d in 0..(depth_ids.len() - 1) {
        let cur_row = depth_ids[d].clone();
        let next_row = depth_ids[d + 1].clone();
        let next_depth = (d + 2) as u8;
        for &from_id in &cur_row {
            if matches!(nodes[from_id].kind, NodeKind::Exit) {
                continue;
            }
            if next_row.len() == 1 {
                nodes[from_id].next.push(next_row[0]);
                continue;
            }
            let from_col = nodes[from_id].col as isize;
            for &to_id in &next_row {
                let to_col = nodes[to_id].col as isize;
                let adjacent = (from_col - to_col).abs() <= 1;
                let is_exit_gate =
                    EXIT_DEPTHS.contains(&next_depth) && matches!(nodes[to_id].kind, NodeKind::Exit);
                if adjacent || is_exit_gate {
                    nodes[from_id].next.push(to_id);
                }
            }
        }
    }

    MapGraph {
        route_name: "Ashen Reach".to_string(),
        seed,
        nodes,
        champion,
    }
}

// ---------------------------------------------------------------------------
// Expedition & Outworld State Machine
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutworldError {
    AlreadyOnExpedition,
    NotOnExpedition,
    InvalidPhase(&'static str),
    CardNotFound(CardInstanceId),
    UnknownCard(String),
    PackFull { max: usize },
    EmptyPack,
    HandSlotEmpty(usize),
    HandFull,
    InvalidLane(usize),
    OverTierBudget { used: u32, add: u32, limit: u32 },
    EmptyBoard,
    InsufficientInk { have: u32, need: u32 },
    AuraBeltFull { max: usize },
    InvalidBeltIndex(usize),
    AuraNeedsLane,
    AuraIsTeamWide,
    RecruitKitNotAvailable { stash_len: usize },
    FusionRequiresDistinctCards,
    FusionRequiresTrueParents,
    FusionNoCuratedRecipe { a: String, b: String },
    NodeNotReachable(NodeId),
    NotAnExitNode,
}

impl fmt::Display for OutworldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyOnExpedition => write!(f, "already on an expedition"),
            Self::NotOnExpedition => write!(f, "no active expedition"),
            Self::InvalidPhase(msg) => write!(f, "invalid phase: {msg}"),
            Self::CardNotFound(id) => write!(f, "card instance {id} not found"),
            Self::UnknownCard(id) => write!(f, "unknown card '{id}'"),
            Self::PackFull { max } => write!(f, "pack is full (max {max} cards on depart)"),
            Self::EmptyPack => write!(f, "pack at least 1 card before departing"),
            Self::HandSlotEmpty(s) => write!(f, "hand slot {} is empty", s + 1),
            Self::HandFull => write!(f, "hand is full (10/10 slots)"),
            Self::InvalidLane(l) => write!(f, "invalid lane {}", l + 1),
            Self::OverTierBudget { used, add, limit } => {
                write!(f, "over tier budget: {used}★ + {add}★ > {limit}★")
            }
            Self::EmptyBoard => write!(f, "place at least 1 card on the board before fighting"),
            Self::InsufficientInk { have, need } => {
                write!(f, "need {need} Ink (have {have})")
            }
            Self::AuraBeltFull { max } => write!(f, "aura belt is full ({max}/{max})"),
            Self::InvalidBeltIndex(i) => write!(f, "no aura in belt slot {}", i + 1),
            Self::AuraNeedsLane => write!(f, "lane aura requires a target lane (1..=5)"),
            Self::AuraIsTeamWide => write!(f, "team aura does not target a single lane"),
            Self::RecruitKitNotAvailable { stash_len } => write!(
                f,
                "Recruit Kit is only available when Stash has < {RECRUIT_KIT_THRESHOLD} cards (have {stash_len})"
            ),
            Self::FusionRequiresDistinctCards => write!(f, "fusion requires two distinct cards"),
            Self::FusionRequiresTrueParents => write!(f, "both fusion parents must be ★ True"),
            Self::FusionNoCuratedRecipe { a, b } => {
                write!(f, "no curated fusion recipe for {a} × {b}")
            }
            Self::NodeNotReachable(id) => write!(f, "map node {id} is not reachable from here"),
            Self::NotAnExitNode => write!(f, "current node is not an Exit gate"),
        }
    }
}

impl std::error::Error for OutworldError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightReport {
    pub depth: u8,
    pub node_id: NodeId,
    pub encounter_name: String,
    pub outcome: Outcome,
    pub rounds: u32,
    pub hp_before: i32,
    pub hp_after: i32,
    pub enemy_hp_after: i32,
    pub survivors: Vec<CardInstanceId>,
    /// Post-fight snapshots of surviving board units (with updated `fights_survived` / `is_true`
    /// even when a Crown Champion victory banks the expedition immediately).
    #[serde(default)]
    pub survivor_cards: Vec<CardInstance>,
    pub destroyed: Vec<CardInstance>,
    pub newly_true: Vec<CardInstanceId>,
    pub loot_added: Vec<CardInstance>,
    pub loot_overflow: Vec<CardInstance>,
    pub bonus_ink: u32,
    pub bonus_aura: Option<ConsumableAura>,
    pub auras_burned: usize,
    pub wiped: bool,
    pub safe_slot_rescued: Option<CardInstance>,
    pub battle: Battle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractionSummary {
    pub depth: u8,
    pub champion_defeated: bool,
    pub cards_banked: usize,
    pub ink_banked: u32,
    pub hp_remaining: i32,
    pub fights_won: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WipeSummary {
    pub depth: u8,
    pub encounter_name: String,
    pub cards_lost: usize,
    pub safe_slot_rescued: Option<CardInstance>,
}

/// A sealed 5-card Booster Pack (`4 Units + 1 Aura`) opened on the walnut table at run start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoosterPack {
    pub pack_num: u8,
    pub cards: Vec<DraftOffer>,
}

/// One Pick-1-of-3 offering on the tabletop during the fresh-launch Starter Draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraftOffer {
    Unit(CardInstance),
    Aura(ConsumableAura),
}

/// 4-round opening Pick-1-of-3 tabletop draft (3 Units + 1 Aura) so a fresh player chooses and
/// bonds with every card in their opening hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarterDraft {
    /// 0..3 = Unit rounds (3 picks), 3 = Aura round (1 pick).
    pub round: u8,
    pub total_rounds: u8,
    pub offers: Vec<DraftOffer>,
}

impl StarterDraft {
    pub fn is_aura_round(&self) -> bool {
        self.round + 1 >= self.total_rounds
    }

    pub fn prompt_title(&self) -> String {
        if self.is_aura_round() {
            format!("Choose an Aura  ({} / {})", self.round + 1, self.total_rounds)
        } else {
            format!("Choose a Unit  ({} / {})", self.round + 1, self.total_rounds)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpeditionPhase {
    StarterDraft,
    MapChoice,
    BattlePrep,
    PostBattle(Box<FightReport>),
    ShrineResolved { healed: i32, hp_after: i32 },
}

impl ExpeditionPhase {
    /// Board, hand, and aura cards stay live and reorderable outside active combat resolution.
    pub fn allows_table_arrange(&self) -> bool {
        matches!(
            self,
            Self::StarterDraft | Self::MapChoice | Self::BattlePrep
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionState {
    pub hp: i32,
    pub max_hp: i32,
    pub depth: u8,
    /// Fixed 10-slot unified Hand; index `0` (`Slot #1`) is the brass-locked Safe Slot.
    pub hand: [Option<CardInstance>; MAX_HAND_SLOTS],
    /// Separate 3-slot consumable Aura Belt.
    pub aura_belt: Vec<ConsumableAura>,
    /// Consumable Auras spent from Belt for the current Battle Prep; burned when Fight runs.
    pub armed_auras: Vec<ArmedAura>,
    /// Persistent 5-lane board (bottom → top stacks). Survivors stay between nodes.
    pub board: [Vec<CardInstance>; LANES],
    pub map: MapGraph,
    pub current_node: Option<NodeId>,
    pub phase: ExpeditionPhase,
    #[serde(default)]
    pub starter_draft: Option<StarterDraft>,
    pub ink_earned: u32,
    pub nodes_cleared: u8,
    pub fights_won: u8,
}

impl ExpeditionState {
    pub fn tier_budget(&self) -> u32 {
        depth_tier_budget(self.depth.max(1))
    }

    pub fn board_budget_used(&self, defs: &[CardDef]) -> u32 {
        let map = defs_map(defs);
        self.board
            .iter()
            .flatten()
            .filter_map(|c| map.get(c.card_id.as_str()).map(|d| c.effective_tier_cost(d)))
            .sum()
    }

    /// Total Tier Budget used by both Units AND persistent Auras placed on the table.
    pub fn tabletop_budget_used(&self, defs: &[CardDef]) -> u32 {
        let unit_cost = self.board_budget_used(defs);
        let aura_cost: u32 = self
            .armed_auras
            .iter()
            .map(|a| aura_tier_cost(a.aura.aura))
            .sum();
        unit_cost + aura_cost
    }

    pub fn hand_count(&self) -> usize {
        self.hand.iter().filter(|s| s.is_some()).count()
    }

    pub fn open_hand_slots(&self) -> usize {
        MAX_HAND_SLOTS - self.hand_count()
    }

    pub fn board_card_count(&self) -> usize {
        self.board.iter().map(Vec::len).sum()
    }

    pub fn safe_slot(&self) -> Option<&CardInstance> {
        self.hand[SAFE_SLOT_INDEX].as_ref()
    }

    pub fn current_map_node(&self) -> Option<&MapNode> {
        self.current_node.and_then(|id| self.map.node(id))
    }

    pub fn reachable_nodes(&self) -> Vec<NodeId> {
        self.map.reachable_from(self.current_node)
    }

    /// Inserts a loot card into the first open Hand slot (slots `1..10` first, then `0` if empty)
    /// so loot respects the 10-slot cap without silently squatting in the Safe Slot while other
    /// slots remain free.
    fn push_loot_into_hand(&mut self, card: CardInstance) -> Result<usize, CardInstance> {
        for idx in (1..MAX_HAND_SLOTS).chain(std::iter::once(SAFE_SLOT_INDEX)) {
            if self.hand[idx].is_none() {
                self.hand[idx] = Some(card);
                return Ok(idx);
            }
        }
        Err(card)
    }
}

/// Complete pure-Rust Outworld Extraction session state (Outpost + active Expedition).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutworldState {
    pub stash: Vec<CardInstance>,
    /// Outpost staging Pack: slots `0..8` depart into Expedition (`0` = Safe Slot); `8..10` stay open for loot.
    pub pack: [Option<CardInstance>; MAX_HAND_SLOTS],
    pub aura_belt: Vec<ConsumableAura>,
    pub ink: u32,
    pub active_champion: ChampionEncounter,
    pub preview_map: MapGraph,
    pub expedition: Option<ExpeditionState>,
    pub last_extraction: Option<ExtractionSummary>,
    pub last_wipe: Option<WipeSummary>,
    pub expeditions_completed: u32,
    pub champions_defeated: u32,
    next_instance_id: u64,
    rng: SplitMix64,
}

impl OutworldState {
    /// Creates a fresh Outworld Extraction profile with a playable starter Stash, pre-packed
    /// 8/10 Pack (with Safe Slot #1 + 2 open loot slots), 14 Ink, 1 starter Shield Aura on Belt,
    /// visible Depth 10 Outpost Champion, and a 10-depth route chart.
    pub fn new(seed: u64) -> Self {
        let defs = starter_cards();
        let mut rng = SplitMix64::new(seed);
        let champs = seeded_champion_pool(&defs);
        let active_champion = champs[0].clone();
        let preview_map = generate_map_graph(&defs, rng.next_u64(), active_champion.clone());

        let mut state = Self {
            stash: Vec::new(),
            pack: Default::default(),
            aura_belt: Vec::new(),
            ink: STARTING_INK,
            active_champion,
            preview_map,
            expedition: None,
            last_extraction: None,
            last_wipe: None,
            expeditions_completed: 0,
            champions_defeated: 0,
            next_instance_id: 1,
            rng,
        };

        // Seed 8-card starter Pack (slots 0..8, leaving 8..10 open for loot; slot 0 = Safe Slot)
        // matching the approved Outpost mockup vibe!
        let starter_pack = [
            ("Necromancer", Rarity::Rare, None, true),
            ("Knight", Rarity::Rare, None, false),
            ("Squire", Rarity::Common, None, false),
            ("Archer", Rarity::Common, None, false),
            ("Dragon Egg", Rarity::Common, None, false),
            ("Druid", Rarity::Common, None, false),
            ("Beastmaster", Rarity::Common, None, false),
            ("Hexer", Rarity::Common, None, false),
        ];
        for (slot, (card_id, rarity, mark, is_true)) in starter_pack.into_iter().enumerate() {
            let inst = state.mint_card(card_id, rarity, mark, is_true);
            state.pack[slot] = Some(inst);
        }

        // Seed Outpost Stash (10 cards including a True fusion pair: Dual Wielder + Beastmaster -> Pack Leader).
        let starter_stash = [
            ("Mimic", Rarity::Rare, None, false),
            ("Captain", Rarity::Common, None, false),
            ("Treant", Rarity::Common, None, false),
            ("Vampire", Rarity::Common, Some(CardMark::Frugal), false),
            ("Berserker", Rarity::Rare, None, false),
            ("Enchanter", Rarity::Common, None, false),
            ("Reaper", Rarity::Common, None, false),
            ("Dual Wielder", Rarity::Rare, None, true),
            ("Beastmaster", Rarity::Rare, None, true),
            ("Bannerman", Rarity::Common, None, false),
        ];
        for (card_id, rarity, mark, is_true) in starter_stash {
            let inst = state.mint_card(card_id, rarity, mark, is_true);
            state.stash.push(inst);
        }

        // Start with 1 consumable Shield x2 on the Aura Belt.
        let starter_aura = state.mint_aura(AuraId::Shield);
        state.aura_belt.push(starter_aura);

        state
    }

    /// Creates a fresh-launch profile with an empty Hand/Board and 2 sealed Booster Packs
    /// (`4 Units + 1 Aura` each = 10 starter cards total).
    pub fn new_booster_opening(seed: u64) -> (Self, Vec<BoosterPack>) {
        let mut state = Self::empty(seed);
        let defs = starter_cards();
        let map = generate_map_graph(&defs, state.rng.next_u64(), state.active_champion.clone());
        state.preview_map = map.clone();
        state.expedition = Some(ExpeditionState {
            hp: MAX_EXPEDITION_HP,
            max_hp: MAX_EXPEDITION_HP,
            depth: 1,
            hand: Default::default(),
            aura_belt: Vec::new(),
            armed_auras: Vec::new(),
            board: Default::default(),
            map,
            current_node: None,
            phase: ExpeditionPhase::MapChoice,
            starter_draft: None,
            ink_earned: 0,
            nodes_cleared: 0,
            fights_won: 0,
        });
        let pack1 = state.roll_booster_pack(&defs, 1, &[]);
        let mut seen: Vec<String> = pack1
            .cards
            .iter()
            .filter_map(|c| match c {
                DraftOffer::Unit(u) => Some(u.card_id.clone()),
                DraftOffer::Aura(_) => None,
            })
            .collect();
        let pack2 = state.roll_booster_pack(&defs, 2, &seen);
        for c in &pack2.cards {
            if let DraftOffer::Unit(u) = c {
                seen.push(u.card_id.clone());
            }
        }
        (state, vec![pack1, pack2])
    }

    /// Rolls one 5-card Starter Booster Pack: 4 distinct Units (varied colors; Pack 1 has 3×T1 + 1×T2,
    /// Pack 2 has 2×T1 + 2×T2 with 1 guaranteed Rare) + 1 Aura card (Pack 1 = Lane Aura, Pack 2 = Team/Lane Aura).
    pub fn roll_booster_pack(
        &mut self,
        defs: &[CardDef],
        pack_num: u8,
        avoid_names: &[String],
    ) -> BoosterPack {
        let mut t1: Vec<&CardDef> = defs
            .iter()
            .filter(|d| !d.is_combined() && d.tier == Tier::One)
            .collect();
        let mut t2: Vec<&CardDef> = defs
            .iter()
            .filter(|d| !d.is_combined() && d.tier == Tier::Two)
            .collect();
        for pool in [&mut t1, &mut t2] {
            for i in (1..pool.len()).rev() {
                let j = self.rng.gen_range(i + 1);
                pool.swap(i, j);
            }
        }

        let want_t1 = if pack_num == 1 { 3 } else { 2 };
        let mut chosen_defs: Vec<&CardDef> = Vec::with_capacity(4);
        fn pick_from<'a>(
            pool: &[&'a CardDef],
            count: usize,
            avoid_names: &[String],
            chosen: &mut Vec<&'a CardDef>,
        ) {
            // Prefer unseen names and distinct colors first
            for pass in 0..3 {
                for &d in pool {
                    if chosen.len() >= count {
                        return;
                    }
                    if chosen.iter().any(|c| c.name == d.name) {
                        continue;
                    }
                    if pass == 0
                        && (avoid_names.iter().any(|n| n == d.name)
                            || chosen.iter().any(|c| c.primary == d.primary))
                    {
                        continue;
                    }
                    if pass == 1 && avoid_names.iter().any(|n| n == d.name) {
                        continue;
                    }
                    chosen.push(d);
                }
            }
        }

        pick_from(&t1, want_t1, avoid_names, &mut chosen_defs);
        pick_from(&t2, 4, avoid_names, &mut chosen_defs);
        if chosen_defs.len() < 4 {
            pick_from(&t1, 4, avoid_names, &mut chosen_defs);
        }

        let mut cards: Vec<DraftOffer> = chosen_defs
            .into_iter()
            .enumerate()
            .map(|(i, def)| {
                let rarity = if pack_num >= 2 && i == 3 {
                    Rarity::Rare
                } else {
                    Rarity::Common
                };
                DraftOffer::Unit(self.mint_card(def.name, rarity, None, false))
            })
            .collect();

        // Slot 5: 1 Aura card (Pack 1 = Lane Aura, Pack 2 = Team Aura so player sees both!)
        let aura_id = if pack_num == 1 {
            let lanes = [AuraId::Shield, AuraId::Thorns, AuraId::Hex];
            lanes[self.rng.gen_range(lanes.len())]
        } else {
            let teams = [AuraId::Armor, AuraId::Vengeance];
            teams[self.rng.gen_range(teams.len())]
        };
        cards.push(DraftOffer::Aura(self.mint_aura(aura_id)));

        BoosterPack { pack_num, cards }
    }

    /// Adds all cards from a revealed Booster Pack into the active expedition's Hand & Aura list.
    pub fn claim_booster_pack(&mut self, pack: BoosterPack) -> Result<Vec<CardInstanceId>, OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        let mut ids = Vec::with_capacity(pack.cards.len());
        for offer in pack.cards {
            match offer {
                DraftOffer::Unit(card) => {
                    let id = card.id;
                    let slot = (0..MAX_HAND_SLOTS)
                        .find(|&i| exp.hand[i].is_none())
                        .ok_or(OutworldError::HandFull)?;
                    exp.hand[slot] = Some(card);
                    ids.push(id);
                }
                DraftOffer::Aura(aura_card) => {
                    ids.push(aura_card.id);
                    exp.aura_belt.push(aura_card);
                }
            }
        }
        Ok(ids)
    }

    /// Creates a fresh-launch Outworld profile that skips the pre-seeded Outpost dump and opens
    /// directly onto the quiet walnut table with a 4-round Pick-1-of-3 Starter Draft (3 Units + 1 Aura).
    pub fn new_starter_draft(seed: u64) -> Self {
        let mut state = Self::empty(seed);
        let defs = starter_cards();
        let map = generate_map_graph(&defs, state.rng.next_u64(), state.active_champion.clone());
        state.preview_map = map.clone();
        let offers = state.roll_draft_offers(&defs, 0, &[]);
        state.expedition = Some(ExpeditionState {
            hp: MAX_EXPEDITION_HP,
            max_hp: MAX_EXPEDITION_HP,
            depth: 1,
            hand: Default::default(),
            aura_belt: Vec::new(),
            armed_auras: Vec::new(),
            board: Default::default(),
            map,
            current_node: None,
            phase: ExpeditionPhase::StarterDraft,
            starter_draft: Some(StarterDraft {
                round: 0,
                total_rounds: 4,
                offers,
            }),
            ink_earned: 0,
            nodes_cleared: 0,
            fights_won: 0,
        });
        state
    }

    fn roll_draft_offers(
        &mut self,
        defs: &[CardDef],
        round: u8,
        owned_names: &[String],
    ) -> Vec<DraftOffer> {
        if round >= 3 {
            // Round 4: 3 distinct Aura cards (always include 2 Lane Auras + 1 Team Aura).
            let lane_pool = [AuraId::Shield, AuraId::Thorns, AuraId::Hex];
            let team_pool = [AuraId::Armor, AuraId::Vengeance];
            let skip_lane = self.rng.gen_range(lane_pool.len());
            let mut chosen: Vec<AuraId> = lane_pool
                .iter()
                .enumerate()
                .filter(|&(i, _)| i != skip_lane)
                .map(|(_, &a)| a)
                .collect();
            chosen.push(team_pool[self.rng.gen_range(team_pool.len())]);
            return chosen
                .into_iter()
                .map(|id| DraftOffer::Aura(self.mint_aura(id)))
                .collect();
        }

        // Rounds 1-2: Tier I starters (distinct colors); Round 3: Tier I or II showcase cards.
        let allow_tier_two = round == 2;
        let mut candidates: Vec<&CardDef> = defs
            .iter()
            .filter(|d| {
                !d.is_combined()
                    && (d.tier == Tier::One || (allow_tier_two && d.tier == Tier::Two))
                    && !owned_names.iter().any(|n| n == d.name)
            })
            .collect();
        if candidates.len() < 3 {
            candidates = defs
                .iter()
                .filter(|d| !d.is_combined() && d.tier == Tier::One)
                .collect();
        }

        // Fisher-Yates shuffle with SplitMix64, then prefer 3 distinct colors.
        for i in (1..candidates.len()).rev() {
            let j = self.rng.gen_range(i + 1);
            candidates.swap(i, j);
        }
        let mut picked: Vec<&CardDef> = Vec::with_capacity(3);
        for c in &candidates {
            if picked.len() == 3 {
                break;
            }
            if !picked.iter().any(|p| p.primary == c.primary) {
                picked.push(*c);
            }
        }
        for c in &candidates {
            if picked.len() == 3 {
                break;
            }
            if !picked.iter().any(|p| p.name == c.name) {
                picked.push(*c);
            }
        }
        picked
            .into_iter()
            .map(|def| DraftOffer::Unit(self.mint_card(def.name, Rarity::Common, None, false)))
            .collect()
    }

    /// Commits choice `offer_idx` (`0..3`) of the active Pick-1-of-3 Starter Draft into Hand or Aura Stack
    /// (or directly onto a lane if `direct_lane` is provided and within Depth 1 Tier Budget).
    pub fn pick_starter_draft(
        &mut self,
        offer_idx: usize,
        direct_lane: Option<(usize, StackEdge)>,
        defs: &[CardDef],
    ) -> Result<DraftOffer, OutworldError> {
        let owned_names: Vec<String> = {
            let exp = self
                .expedition
                .as_ref()
                .ok_or(OutworldError::NotOnExpedition)?;
            if exp.phase != ExpeditionPhase::StarterDraft {
                return Err(OutworldError::InvalidPhase("must be in StarterDraft"));
            }
            exp.hand
                .iter()
                .flatten()
                .chain(exp.board.iter().flatten())
                .map(|c| c.card_id.clone())
                .collect()
        };

        let (chosen, next_round, total_rounds) = {
            let exp = self
                .expedition
                .as_mut()
                .ok_or(OutworldError::NotOnExpedition)?;
            let draft = exp
                .starter_draft
                .as_mut()
                .ok_or(OutworldError::InvalidPhase("no active starter draft"))?;
            if offer_idx >= draft.offers.len() {
                return Err(OutworldError::InvalidPhase("invalid draft choice"));
            }
            let chosen = draft.offers.remove(offer_idx);
            let next_round = draft.round + 1;
            let total_rounds = draft.total_rounds;
            match &chosen {
                DraftOffer::Unit(card) => {
                    let mut placed_direct = false;
                    if let Some((lane, edge)) = direct_lane
                        && lane < LANES
                    {
                        let map = defs_map(defs);
                        if let Some(def) = map.get(card.card_id.as_str()) {
                            let used = exp.board_budget_used(defs);
                            let add = card.effective_tier_cost(def);
                            if used + add <= exp.tier_budget() {
                                match edge {
                                    StackEdge::Above => exp.board[lane].push(card.clone()),
                                    StackEdge::Below => exp.board[lane].insert(0, card.clone()),
                                }
                                placed_direct = true;
                            }
                        }
                    }
                    if !placed_direct {
                        let slot = (0..MAX_HAND_SLOTS)
                            .find(|&i| exp.hand[i].is_none())
                            .ok_or(OutworldError::HandFull)?;
                        exp.hand[slot] = Some(card.clone());
                    }
                }
                DraftOffer::Aura(aura_card) => {
                    let mut armed_direct = false;
                    if let Some((lane, _)) = direct_lane {
                        if aura_card.is_lane_aura() && lane < LANES {
                            exp.armed_auras.push(ArmedAura {
                                aura: aura_card.clone(),
                                placement: AuraPlacement::Lane(lane),
                            });
                            armed_direct = true;
                        } else if !aura_card.is_lane_aura() {
                            exp.armed_auras.push(ArmedAura {
                                aura: aura_card.clone(),
                                placement: AuraPlacement::Team,
                            });
                            armed_direct = true;
                        }
                    }
                    if !armed_direct {
                        exp.aura_belt.push(aura_card.clone());
                    }
                }
            }
            (chosen, next_round, total_rounds)
        };

        let mut next_owned = owned_names;
        if let DraftOffer::Unit(c) = &chosen {
            next_owned.push(c.card_id.clone());
        }

        if next_round >= total_rounds {
            if let Some(exp) = self.expedition.as_mut() {
                exp.starter_draft = None;
                exp.phase = ExpeditionPhase::MapChoice;
            }
        } else {
            let offers = self.roll_draft_offers(defs, next_round, &next_owned);
            if let Some(exp) = self.expedition.as_mut() {
                exp.starter_draft = Some(StarterDraft {
                    round: next_round,
                    total_rounds,
                    offers,
                });
            }
        }

        Ok(chosen)
    }

    /// Creates an empty Outworld profile (for testing Recruit Kit `< 4` recovery & custom setups).
    pub fn empty(seed: u64) -> Self {
        let defs = starter_cards();
        let mut rng = SplitMix64::new(seed);
        let champs = seeded_champion_pool(&defs);
        let active_champion = champs[0].clone();
        let preview_map = generate_map_graph(&defs, rng.next_u64(), active_champion.clone());
        Self {
            stash: Vec::new(),
            pack: Default::default(),
            aura_belt: Vec::new(),
            ink: 0,
            active_champion,
            preview_map,
            expedition: None,
            last_extraction: None,
            last_wipe: None,
            expeditions_completed: 0,
            champions_defeated: 0,
            next_instance_id: 1,
            rng,
        }
    }

    pub fn mint_card(
        &mut self,
        card_id: impl Into<String>,
        rarity: Rarity,
        mark: Option<CardMark>,
        is_true: bool,
    ) -> CardInstance {
        let id = self.next_instance_id;
        self.next_instance_id += 1;
        let print_seed = self.rng.next_u64();
        CardInstance {
            id,
            card_id: card_id.into(),
            rarity,
            mark,
            fights_survived: if is_true { TRUE_FIGHTS_REQUIRED } else { 0 },
            is_true,
            print_seed,
        }
    }

    pub fn mint_aura(&mut self, aura_id: AuraId) -> ConsumableAura {
        let id = self.next_instance_id;
        self.next_instance_id += 1;
        ConsumableAura {
            id,
            aura: aura_id,
            charges: aura_default_charges(aura_id),
        }
    }

    pub fn pack_count(&self) -> usize {
        self.pack.iter().filter(|s| s.is_some()).count()
    }

    pub fn total_owned_cards_at_outpost(&self) -> usize {
        self.stash.len() + self.pack_count()
    }

    /// Free plain `Common` Recruit Kit is available whenever Stash has `< 4` cards at Outpost.
    pub fn recruit_kit_available(&self) -> bool {
        self.expedition.is_none() && self.stash.len() < RECRUIT_KIT_THRESHOLD
    }

    /// Claims a free plain `Common` Recruit Kit (4 Tier I starter cards) whenever Stash has `< 4`
    /// cards so a wipe can never soft-lock progression.
    pub fn claim_recruit_kit(&mut self) -> Result<Vec<CardInstance>, OutworldError> {
        if self.expedition.is_some() {
            return Err(OutworldError::AlreadyOnExpedition);
        }
        if self.stash.len() >= RECRUIT_KIT_THRESHOLD {
            return Err(OutworldError::RecruitKitNotAvailable {
                stash_len: self.stash.len(),
            });
        }
        let kit_names = ["Knight", "Squire", "Archer", "Druid"];
        let mut granted = Vec::with_capacity(kit_names.len());
        for name in kit_names {
            let c = self.mint_card(name, Rarity::Common, None, false);
            self.stash.push(c.clone());
            granted.push(c);
        }
        Ok(granted)
    }

    /// Moves a card from Stash into the first open Depart Pack slot (`0..8`, leaving `8..10` for loot).
    pub fn pack_from_stash(&mut self, id: CardInstanceId) -> Result<usize, OutworldError> {
        if self.expedition.is_some() {
            return Err(OutworldError::AlreadyOnExpedition);
        }
        let slot = (0..MAX_DEPART_PACK)
            .find(|&i| self.pack[i].is_none())
            .ok_or(OutworldError::PackFull {
                max: MAX_DEPART_PACK,
            })?;
        let pos = self
            .stash
            .iter()
            .position(|c| c.id == id)
            .ok_or(OutworldError::CardNotFound(id))?;
        let card = self.stash.remove(pos);
        self.pack[slot] = Some(card);
        Ok(slot)
    }

    /// Moves a card from Pack slot `slot` back into Stash.
    pub fn unpack_to_stash(&mut self, slot: usize) -> Result<CardInstance, OutworldError> {
        if self.expedition.is_some() {
            return Err(OutworldError::AlreadyOnExpedition);
        }
        if slot >= MAX_HAND_SLOTS {
            return Err(OutworldError::HandSlotEmpty(slot));
        }
        let card = self.pack[slot]
            .take()
            .ok_or(OutworldError::HandSlotEmpty(slot))?;
        self.stash.push(card.clone());
        Ok(card)
    }

    /// Swaps two Outpost Pack slots (e.g. moving a prized card into Safe Slot #1 `slot 0`).
    pub fn swap_pack_slots(&mut self, a: usize, b: usize) -> Result<(), OutworldError> {
        if self.expedition.is_some() {
            return Err(OutworldError::AlreadyOnExpedition);
        }
        if a >= MAX_DEPART_PACK || b >= MAX_DEPART_PACK {
            return Err(OutworldError::PackFull {
                max: MAX_DEPART_PACK,
            });
        }
        self.pack.swap(a, b);
        Ok(())
    }

    /// Salvages an unwanted Stash card into Ink (`+3 / +5 / +8 / +12` by Rarity).
    pub fn salvage_stash_card(&mut self, id: CardInstanceId) -> Result<u32, OutworldError> {
        if self.expedition.is_some() {
            return Err(OutworldError::AlreadyOnExpedition);
        }
        let pos = self
            .stash
            .iter()
            .position(|c| c.id == id)
            .ok_or(OutworldError::CardNotFound(id))?;
        let card = self.stash.remove(pos);
        let gain = card.rarity.salvage_ink();
        self.ink = self.ink.saturating_add(gain);
        Ok(gain)
    }

    /// Presses a consumable Aura at the Outpost Ink Press directly onto the 3-slot Aura Belt.
    pub fn buy_aura(&mut self, aura_id: AuraId) -> Result<ConsumableAura, OutworldError> {
        if self.expedition.is_some() {
            return Err(OutworldError::AlreadyOnExpedition);
        }
        if self.aura_belt.len() >= MAX_AURA_BELT {
            return Err(OutworldError::AuraBeltFull { max: MAX_AURA_BELT });
        }
        let price = aura_ink_price(aura_id);
        if self.ink < price {
            return Err(OutworldError::InsufficientInk {
                have: self.ink,
                need: price,
            });
        }
        self.ink -= price;
        let minted = self.mint_aura(aura_id);
        self.aura_belt.push(minted.clone());
        Ok(minted)
    }

    /// Checks whether two Stash cards can fuse (`2 True → 1 Curated Fusion`), returning
    /// `(result_card_name, inherited_rarity)` for UI drag-to-fuse preview chips.
    pub fn preview_stash_fusion(
        &self,
        a_id: CardInstanceId,
        b_id: CardInstanceId,
    ) -> Option<(&'static str, Rarity)> {
        if a_id == b_id {
            return None;
        }
        let a = self.stash.iter().find(|c| c.id == a_id)?;
        let b = self.stash.iter().find(|c| c.id == b_id)?;
        if !a.is_true || !b.is_true {
            return None;
        }
        let result = lookup_curated_fusion(&a.card_id, &b.card_id)?;
        Some((result, Rarity::inherit_fusion(a.rarity, b.rarity)))
    }

    /// Fuses 2 `★ True` cards in Stash into 1 Curated Fusion with deterministic Rarity inheritance.
    pub fn fuse_stash_cards(
        &mut self,
        a_id: CardInstanceId,
        b_id: CardInstanceId,
    ) -> Result<CardInstance, OutworldError> {
        if self.expedition.is_some() {
            return Err(OutworldError::AlreadyOnExpedition);
        }
        if a_id == b_id {
            return Err(OutworldError::FusionRequiresDistinctCards);
        }
        let pos_a = self
            .stash
            .iter()
            .position(|c| c.id == a_id)
            .ok_or(OutworldError::CardNotFound(a_id))?;
        let pos_b = self
            .stash
            .iter()
            .position(|c| c.id == b_id)
            .ok_or(OutworldError::CardNotFound(b_id))?;
        let a = &self.stash[pos_a];
        let b = &self.stash[pos_b];
        if !a.is_true || !b.is_true {
            return Err(OutworldError::FusionRequiresTrueParents);
        }
        let result_name = lookup_curated_fusion(&a.card_id, &b.card_id).ok_or_else(|| {
            OutworldError::FusionNoCuratedRecipe {
                a: a.card_id.clone(),
                b: b.card_id.clone(),
            }
        })?;
        let rarity = Rarity::inherit_fusion(a.rarity, b.rarity);
        let mark = a.mark.or(b.mark);

        // Remove higher index first so lower index stays valid.
        let (hi, lo) = if pos_a > pos_b {
            (pos_a, pos_b)
        } else {
            (pos_b, pos_a)
        };
        self.stash.remove(hi);
        self.stash.remove(lo);

        let fused = self.mint_card(result_name, rarity, mark, false);
        self.stash.push(fused.clone());
        Ok(fused)
    }

    /// Departs the Outpost onto the 10-depth route chart with `20 HP`, up to 8 packed cards in
    /// the 10-slot Hand (slots 9–10 open for loot, Slot #1 = Safe Slot), and the 3-slot Aura Belt.
    pub fn depart(&mut self) -> Result<&ExpeditionState, OutworldError> {
        if self.expedition.is_some() {
            return Err(OutworldError::AlreadyOnExpedition);
        }
        let count = self.pack_count();
        if count == 0 {
            return Err(OutworldError::EmptyPack);
        }
        if count > MAX_DEPART_PACK {
            return Err(OutworldError::PackFull {
                max: MAX_DEPART_PACK,
            });
        }
        let hand = std::mem::take(&mut self.pack);
        let belt = std::mem::take(&mut self.aura_belt);
        let map = self.preview_map.clone();
        self.last_extraction = None;
        self.last_wipe = None;
        self.expedition = Some(ExpeditionState {
            hp: MAX_EXPEDITION_HP,
            max_hp: MAX_EXPEDITION_HP,
            depth: 0,
            hand,
            aura_belt: belt,
            armed_auras: Vec::new(),
            board: Default::default(),
            map,
            current_node: None,
            phase: ExpeditionPhase::MapChoice,
            starter_draft: None,
            ink_earned: 0,
            nodes_cleared: 0,
            fights_won: 0,
        });
        Ok(self.expedition.as_ref().expect("just set"))
    }

    /// Selects and enters a reachable node on the 10-depth Parchment Map.
    /// - Combat node (`Skirmish` / `Elite` / `Shadow` / `Champion`) → `BattlePrep`.
    /// - `Shrine` → heals `+6 HP` (clamped at `20`) and moves to `ShrineResolved`.
    /// - `Exit` → immediately banks Board + Hand + Ink into Stash and ends expedition safely!
    pub fn choose_node(&mut self, node_id: NodeId) -> Result<(), OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if exp.phase != ExpeditionPhase::MapChoice {
            return Err(OutworldError::InvalidPhase("must be in MapChoice"));
        }
        let reachable = exp.reachable_nodes();
        if !reachable.contains(&node_id) {
            return Err(OutworldError::NodeNotReachable(node_id));
        }
        let (depth, is_exit, shrine_heal) = {
            let node = exp
                .map
                .nodes
                .get_mut(node_id)
                .ok_or(OutworldError::NodeNotReachable(node_id))?;
            node.visited = true;
            let shrine = match node.kind {
                NodeKind::Shrine { heal_hp } => Some(heal_hp),
                _ => None,
            };
            (node.depth, matches!(node.kind, NodeKind::Exit), shrine)
        };
        exp.current_node = Some(node_id);
        exp.depth = depth;

        if is_exit {
            self.complete_extraction(false)?;
            return Ok(());
        }
        if let Some(heal) = shrine_heal {
            let before = exp.hp;
            exp.hp = (exp.hp + heal).min(exp.max_hp);
            let healed = exp.hp - before;
            exp.nodes_cleared += 1;
            exp.phase = ExpeditionPhase::ShrineResolved {
                healed,
                hp_after: exp.hp,
            };
            return Ok(());
        }

        exp.phase = ExpeditionPhase::BattlePrep;
        Ok(())
    }

    /// Places a card from unified Hand slot `hand_slot` (`0..10`) onto `lane` (`0..5`)
    /// respecting the current depth's Tier Budget (`3★ → 12★`, accounting for `Frugal`).
    /// Frees that Hand slot for loot. Deploying Slot #1 (`hand_slot == 0`) puts it at risk!
    pub fn place_from_hand(
        &mut self,
        hand_slot: usize,
        lane: usize,
        insert: StackEdge,
        defs: &[CardDef],
    ) -> Result<CardInstanceId, OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        if lane >= LANES {
            return Err(OutworldError::InvalidLane(lane));
        }
        if hand_slot >= MAX_HAND_SLOTS {
            return Err(OutworldError::HandSlotEmpty(hand_slot));
        }
        let card_ref = exp.hand[hand_slot]
            .as_ref()
            .ok_or(OutworldError::HandSlotEmpty(hand_slot))?;
        let map = defs_map(defs);
        let def = map
            .get(card_ref.card_id.as_str())
            .ok_or_else(|| OutworldError::UnknownCard(card_ref.card_id.clone()))?;
        let used = exp.board_budget_used(defs);
        let add = card_ref.effective_tier_cost(def);
        let limit = exp.tier_budget();
        if used + add > limit {
            return Err(OutworldError::OverTierBudget { used, add, limit });
        }

        let card = exp.hand[hand_slot].take().expect("checked");
        let id = card.id;
        match insert {
            StackEdge::Above => exp.board[lane].push(card),
            StackEdge::Below => exp.board[lane].insert(0, card),
        }
        Ok(id)
    }

    /// Moves a board card in `lane` (`stack_idx`) back into the first open Hand slot (or Safe Slot
    /// if chosen explicitly).
    pub fn return_board_card_to_hand(
        &mut self,
        lane: usize,
        stack_idx: usize,
    ) -> Result<usize, OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        if lane >= LANES || stack_idx >= exp.board[lane].len() {
            return Err(OutworldError::InvalidLane(lane));
        }
        let slot = (0..MAX_HAND_SLOTS)
            .find(|&i| exp.hand[i].is_none())
            .ok_or(OutworldError::HandFull)?;
        let card = exp.board[lane].remove(stack_idx);
        exp.hand[slot] = Some(card);
        Ok(slot)
    }

    /// Spends a consumable Aura from the 3-slot Aura Belt during Battle Prep for the upcoming fight.
    /// Lane auras require `Some(lane)` (`0..5`); Team auras require `None`. Burned when Fight runs.
    pub fn arm_belt_aura(
        &mut self,
        belt_idx: usize,
        lane: Option<usize>,
    ) -> Result<ArmedAura, OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        if belt_idx >= exp.aura_belt.len() {
            return Err(OutworldError::InvalidBeltIndex(belt_idx));
        }
        let is_lane = exp.aura_belt[belt_idx].is_lane_aura();
        let placement = match (is_lane, lane) {
            (true, Some(l)) if l < LANES => AuraPlacement::Lane(l),
            (true, Some(l)) => return Err(OutworldError::InvalidLane(l)),
            (true, None) => return Err(OutworldError::AuraNeedsLane),
            (false, None) => AuraPlacement::Team,
            (false, Some(_)) => return Err(OutworldError::AuraIsTeamWide),
        };
        let aura = exp.aura_belt.remove(belt_idx);
        let armed = ArmedAura { aura, placement };
        exp.armed_auras.push(armed.clone());
        Ok(armed)
    }

    /// Returns an armed consumable Aura back to the 3-slot Aura Belt during Battle Prep.
    pub fn unarm_belt_aura(&mut self, armed_idx: usize) -> Result<ConsumableAura, OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        if armed_idx >= exp.armed_auras.len() {
            return Err(OutworldError::InvalidBeltIndex(armed_idx));
        }
        if exp.aura_belt.len() >= MAX_AURA_BELT {
            return Err(OutworldError::AuraBeltFull { max: MAX_AURA_BELT });
        }
        let armed = exp.armed_auras.remove(armed_idx);
        exp.aura_belt.push(armed.aura.clone());
        Ok(armed.aura)
    }

    /// Moves a placed board card from `(from_lane, stack_idx)` to `to_lane` (`Above` = front striker,
    /// `Below` = bottom/behind), preserving Tier Budget and survivor persistence.
    pub fn move_board_card(
        &mut self,
        from_lane: usize,
        stack_idx: usize,
        to_lane: usize,
        edge: StackEdge,
    ) -> Result<(), OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        if from_lane >= LANES || stack_idx >= exp.board[from_lane].len() {
            return Err(OutworldError::InvalidLane(from_lane));
        }
        if to_lane >= LANES {
            return Err(OutworldError::InvalidLane(to_lane));
        }
        let card = exp.board[from_lane].remove(stack_idx);
        match edge {
            StackEdge::Above => exp.board[to_lane].push(card),
            StackEdge::Below => exp.board[to_lane].insert(0, card),
        }
        Ok(())
    }

    /// Swaps the entire contents of two lanes during table arrangement (fluid drag-to-swap).
    pub fn swap_board_lanes(&mut self, lane_a: usize, lane_b: usize) -> Result<(), OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        if lane_a >= LANES || lane_b >= LANES {
            return Err(OutworldError::InvalidLane(lane_a.max(lane_b)));
        }
        if lane_a != lane_b {
            exp.board.swap(lane_a, lane_b);
        }
        Ok(())
    }

    /// Reorders an armed lane aura directly onto another lane (or swaps lanes smoothly).
    pub fn move_armed_aura(
        &mut self,
        armed_idx: usize,
        lane: usize,
    ) -> Result<(), OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        if lane >= LANES {
            return Err(OutworldError::InvalidLane(lane));
        }
        let Some(armed) = exp.armed_auras.get_mut(armed_idx) else {
            return Err(OutworldError::InvalidBeltIndex(armed_idx));
        };
        if !armed.aura.is_lane_aura() {
            return Err(OutworldError::AuraIsTeamWide);
        }
        armed.placement = AuraPlacement::Lane(lane);
        Ok(())
    }

    /// Compacts and reorders cards in the fanned Hand so `card_id` sits at visual index `target_pos`.
    pub fn reorder_hand_card(
        &mut self,
        card_id: CardInstanceId,
        target_pos: usize,
    ) -> Result<(), OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        let mut cards: Vec<CardInstance> = exp.hand.iter_mut().filter_map(Option::take).collect();
        let Some(pos) = cards.iter().position(|c| c.id == card_id) else {
            // Restore if not found
            for (i, c) in cards.into_iter().enumerate() {
                exp.hand[i] = Some(c);
            }
            return Err(OutworldError::CardNotFound(card_id));
        };
        let card = cards.remove(pos);
        let insert_at = target_pos.min(cards.len());
        cards.insert(insert_at, card);
        for (i, c) in cards.into_iter().enumerate() {
            exp.hand[i] = Some(c);
        }
        Ok(())
    }

    /// Returns a board card directly into visual index `target_pos` of the fanned Hand.
    pub fn return_board_card_at(
        &mut self,
        lane: usize,
        stack_idx: usize,
        target_pos: usize,
    ) -> Result<usize, OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        if !exp.phase.allows_table_arrange() {
            return Err(OutworldError::InvalidPhase("must be in BattlePrep or MapChoice"));
        }
        if lane >= LANES || stack_idx >= exp.board[lane].len() {
            return Err(OutworldError::InvalidLane(lane));
        }
        let mut cards: Vec<CardInstance> = exp.hand.iter_mut().filter_map(Option::take).collect();
        if cards.len() >= MAX_HAND_SLOTS {
            for (i, c) in cards.into_iter().enumerate() {
                exp.hand[i] = Some(c);
            }
            return Err(OutworldError::HandFull);
        }
        let card = exp.board[lane].remove(stack_idx);
        let insert_at = target_pos.min(cards.len());
        cards.insert(insert_at, card);
        for (i, c) in cards.into_iter().enumerate() {
            exp.hand[i] = Some(c);
        }
        Ok(insert_at)
    }

    /// Resolves deterministic combat for the current node:
    /// - Carry-over `20 HP` (`0 HP` = Instant Wipe, rescuing only unplayed Safe Slot #1)
    /// - Burns armed Belt Auras (1-fight duration)
    /// - Persistent survivors stay on board and tick `fights_survived` (`+1` normal, `+2` Elite → `★ True` at 3)
    /// - Dead units are permanently destroyed
    /// - Victory rolls loot with exact `DESIGN.md` odds into open Hand slots (respecting 10-slot cap)
    /// - Defeating Depth 10 Champion automatically banks Board + Hand + Ink into Stash!
    pub fn fight_current_node(&mut self, defs: &[CardDef]) -> Result<FightReport, OutworldError> {
        let map_defs = defs_map(defs);
        let (node_id, depth, encounter, kind_snapshot, hp_before, enemy_hp, you_team, initial_auras, auras_burned) = {
            let exp = self
                .expedition
                .as_mut()
                .ok_or(OutworldError::NotOnExpedition)?;
            if exp.phase != ExpeditionPhase::BattlePrep {
                return Err(OutworldError::InvalidPhase("must be in BattlePrep"));
            }
            if exp.board_card_count() == 0 {
                return Err(OutworldError::EmptyBoard);
            }
            let node_id = exp
                .current_node
                .ok_or(OutworldError::InvalidPhase("no active node"))?;
            let node = exp
                .map
                .node(node_id)
                .ok_or(OutworldError::NodeNotReachable(node_id))?
                .clone();
            let encounter = node
                .kind
                .encounter()
                .ok_or(OutworldError::InvalidPhase("node is not a combat encounter"))?
                .clone();
            let enemy_hp = encounter_enemy_hp(&node.kind);

            let you_team: StackedTeam = std::array::from_fn(|l| {
                exp.board[l]
                    .iter()
                    .filter_map(|c| map_defs.get(c.card_id.as_str()).map(|d| c.to_unit_spec(d)))
                    .collect()
            });

            // Burn armed consumable Belt auras for this fight + enemy pre-placed auras.
            let armed = std::mem::take(&mut exp.armed_auras);
            let auras_burned = armed.len();
            let mut initial_auras: Vec<InitialAura> = armed
                .into_iter()
                .map(|a| {
                    let scope = match a.placement {
                        AuraPlacement::Lane(l) => AuraScope::Lane {
                            side: Side::You,
                            lane: l,
                        },
                        AuraPlacement::Team => AuraScope::Team { side: Side::You },
                    };
                    InitialAura {
                        scope,
                        owner_side: Side::You,
                        spec: engine_aura(a.aura.aura, a.aura.charges, false),
                    }
                })
                .collect();
            initial_auras.extend(encounter.to_initial_enemy_auras());

            (
                node_id,
                node.depth,
                encounter,
                node.kind,
                exp.hp,
                enemy_hp,
                you_team,
                initial_auras,
                auras_burned,
            )
        };

        let enemy_team = encounter.to_stacked_team(&map_defs);
        let battle = battle::fight_pure_with_setup(
            &you_team,
            &enemy_team,
            OutworldBattleSetup {
                battle_hp: [hp_before, enemy_hp],
                max_battle_hp: [Some(MAX_EXPEDITION_HP), Some(enemy_hp)],
                initial_auras,
                ..OutworldBattleSetup::default()
            },
        );

        let hp_after = battle.battle_hp[0].clamp(0, MAX_EXPEDITION_HP);
        let enemy_hp_after = battle.battle_hp[1].max(0);

        // Map placed `Side::You` units 1-to-1 with `expedition.board` to partition survivors vs permanent deaths.
        let mut placed_you_ids: [Vec<UnitId>; LANES] = Default::default();
        let mut dead_you_ids: HashSet<UnitId> = HashSet::new();
        for ev in &battle.events {
            match ev {
                BattleEvent::Placed { unit, .. } if unit.side == Side::You => {
                    placed_you_ids[unit.lane].push(unit.id);
                }
                BattleEvent::Died { unit, .. } if unit.side == Side::You => {
                    dead_you_ids.insert(unit.id);
                }
                _ => {}
            }
        }

        let wiped = hp_after <= 0;

        // Apply post-battle survivor persistence, permanent death, True ticks, and loot drops.
        let mut survivors = Vec::new();
        let mut survivor_cards = Vec::new();
        let mut destroyed = Vec::new();
        let mut newly_true = Vec::new();
        let mut loot_added = Vec::new();
        let mut loot_overflow = Vec::new();
        let mut bonus_ink = 0u32;
        let mut bonus_aura = None;

        if wiped {
            let exp = self.expedition.take().expect("checked");
            let mut lost = 0usize;
            for lane in exp.board {
                for c in lane {
                    destroyed.push(c);
                    lost += 1;
                }
            }
            let mut safe_rescued = None;
            for (slot_idx, slot) in exp.hand.into_iter().enumerate() {
                if let Some(card) = slot {
                    if slot_idx == SAFE_SLOT_INDEX {
                        self.stash.push(card.clone());
                        safe_rescued = Some(card);
                    } else {
                        destroyed.push(card);
                        lost += 1;
                    }
                }
            }
            self.last_wipe = Some(WipeSummary {
                depth,
                encounter_name: encounter.name.clone(),
                cards_lost: lost,
                safe_slot_rescued: safe_rescued.clone(),
            });
            // Prepare a fresh route map for the next Outpost departure.
            let next_seed = self.rng.next_u64();
            self.preview_map = generate_map_graph(defs, next_seed, self.active_champion.clone());

            return Ok(FightReport {
                depth,
                node_id,
                encounter_name: encounter.name,
                outcome: battle.outcome,
                rounds: battle.rounds,
                hp_before,
                hp_after: 0,
                enemy_hp_after,
                survivors,
                survivor_cards,
                destroyed,
                newly_true,
                loot_added,
                loot_overflow,
                bonus_ink: 0,
                bonus_aura: None,
                auras_burned,
                wiped: true,
                safe_slot_rescued: safe_rescued,
                battle,
            });
        }

        // Survived the fight (`hp_after > 0`).
        let true_ticks = match kind_snapshot {
            NodeKind::Elite { .. } => ELITE_TRUE_TICKS,
            _ => NORMAL_TRUE_TICKS,
        };

        {
            let exp = self.expedition.as_mut().expect("checked");
            exp.hp = hp_after;
            for (lane, lane_ids) in placed_you_ids.iter().enumerate() {
                let prev = std::mem::take(&mut exp.board[lane]);
                for (idx, mut card) in prev.into_iter().enumerate() {
                    let unit_id = lane_ids.get(idx).copied();
                    let died = unit_id.is_some_and(|uid| dead_you_ids.contains(&uid));
                    if died {
                        destroyed.push(card);
                    } else {
                        if let Some(def) = map_defs.get(card.card_id.as_str())
                            && card.record_survival(def, true_ticks)
                        {
                            newly_true.push(card.id);
                        }
                        survivors.push(card.id);
                        survivor_cards.push(card.clone());
                        exp.board[lane].push(card);
                    }
                }
            }
            exp.nodes_cleared += 1;
            if battle.outcome == Outcome::Victory {
                exp.fights_won += 1;
            }
        }

        // Roll loot rewards on Victory (and partial loot even on a surviving round-30 Draw).
        if battle.outcome != Outcome::Defeat
            && let Some(odds) = kind_snapshot.drop_odds()
        {
            let (drop_count, preferred_color, ink_reward, guaranteed_aura) = match kind_snapshot {
                NodeKind::Skirmish { color, .. } => (1usize, Some(color), 0u32, false),
                NodeKind::Shadow { .. } => (2usize, None, 4u32, false),
                NodeKind::Elite { color, .. } => (2usize, Some(color), 2u32, true),
                NodeKind::Champion { .. } => (3usize, None, 25u32, false),
                NodeKind::Shrine { .. } | NodeKind::Exit => (0, None, 0, false),
            };
            bonus_ink = ink_reward;
            let mut rolled_cards = Vec::with_capacity(drop_count);
            for _ in 0..drop_count {
                let dropped = self.roll_card_drop(defs, odds, preferred_color);
                rolled_cards.push(dropped);
            }
            let rolled_aura = if guaranteed_aura {
                let all_auras = [
                    AuraId::Shield,
                    AuraId::Thorns,
                    AuraId::Hex,
                    AuraId::Armor,
                    AuraId::Vengeance,
                ];
                let picked = all_auras[self.rng.gen_range(all_auras.len())];
                Some(self.mint_aura(picked))
            } else {
                None
            };

            let exp = self.expedition.as_mut().expect("checked");
            exp.ink_earned = exp.ink_earned.saturating_add(bonus_ink);
            for card in rolled_cards {
                match exp.push_loot_into_hand(card) {
                    Ok(slot) => {
                        if let Some(added) = exp.hand[slot].clone() {
                            loot_added.push(added);
                        }
                    }
                    Err(overflow) => loot_overflow.push(overflow),
                }
            }
            if let Some(a) = rolled_aura {
                if exp.aura_belt.len() < MAX_AURA_BELT {
                    exp.aura_belt.push(a.clone());
                    bonus_aura = Some(a);
                } else {
                    // Belt full: convert guaranteed aura into +6 Ink so Elite value is never wasted.
                    exp.ink_earned = exp.ink_earned.saturating_add(6);
                    bonus_ink += 6;
                }
            }
        }

        let report = FightReport {
            depth,
            node_id,
            encounter_name: encounter.name,
            outcome: battle.outcome,
            rounds: battle.rounds,
            hp_before,
            hp_after,
            enemy_hp_after,
            survivors,
            survivor_cards,
            destroyed,
            newly_true,
            loot_added,
            loot_overflow,
            bonus_ink,
            bonus_aura,
            auras_burned,
            wiped: false,
            safe_slot_rescued: None,
            battle,
        };

        if matches!(kind_snapshot, NodeKind::Champion { .. }) && report.outcome == Outcome::Victory {
            self.complete_extraction(true)?;
            return Ok(report);
        }

        if let Some(exp) = self.expedition.as_mut() {
            exp.phase = ExpeditionPhase::PostBattle(Box::new(report.clone()));
        }
        Ok(report)
    }

    /// Advances from `PostBattle` or `ShrineResolved` back to `MapChoice` for the next depth.
    pub fn continue_to_map(&mut self) -> Result<(), OutworldError> {
        let exp = self
            .expedition
            .as_mut()
            .ok_or(OutworldError::NotOnExpedition)?;
        match exp.phase {
            ExpeditionPhase::PostBattle(_) | ExpeditionPhase::ShrineResolved { .. } => {
                exp.phase = ExpeditionPhase::MapChoice;
                Ok(())
            }
            _ => Err(OutworldError::InvalidPhase(
                "not in PostBattle or ShrineResolved",
            )),
        }
    }

    /// Banks every card currently on Board + Hand (plus earned Ink and remaining Belt Auras)
    /// safely into the Outpost Stash and finishes the expedition.
    fn complete_extraction(
        &mut self,
        champion_defeated: bool,
    ) -> Result<ExtractionSummary, OutworldError> {
        let exp = self
            .expedition
            .take()
            .ok_or(OutworldError::NotOnExpedition)?;
        let mut cards_banked = 0usize;
        for lane in exp.board {
            for card in lane {
                self.stash.push(card);
                cards_banked += 1;
            }
        }
        for card in exp.hand.into_iter().flatten() {
            self.stash.push(card);
            cards_banked += 1;
        }
        for aura in exp.aura_belt {
            if self.aura_belt.len() < MAX_AURA_BELT {
                self.aura_belt.push(aura);
            }
        }
        self.ink = self.ink.saturating_add(exp.ink_earned);
        self.expeditions_completed += 1;
        if champion_defeated {
            self.champions_defeated += 1;
        }

        let summary = ExtractionSummary {
            depth: exp.depth,
            champion_defeated,
            cards_banked,
            ink_banked: exp.ink_earned,
            hp_remaining: exp.hp,
            fights_won: exp.fights_won,
        };
        self.last_extraction = Some(summary.clone());

        // Rotate Outpost Champion if defeated, and generate the next fresh 10-depth route chart.
        let defs = starter_cards();
        if champion_defeated {
            let champs = seeded_champion_pool(&defs);
            let next_idx = (self.champions_defeated as usize) % champs.len();
            self.active_champion = champs[next_idx].clone();
        }
        let next_seed = self.rng.next_u64();
        self.preview_map = generate_map_graph(&defs, next_seed, self.active_champion.clone());
        Ok(summary)
    }

    /// Rolls one dropped `CardInstance` with exact `DropOdds` and rare aura-independent `CardMark`.
    pub fn roll_card_drop(
        &mut self,
        defs: &[CardDef],
        odds: DropOdds,
        preferred_color: Option<CardColor>,
    ) -> CardInstance {
        let rarity = odds.roll(&mut self.rng);
        let mark = if self.rng.gen_bps() < MARK_ROLL_BPS {
            Some(CardMark::ALL[self.rng.gen_range(CardMark::ALL.len())])
        } else {
            None
        };
        // Skirmishes bias toward their color for targeted counter-farming (70% matching color).
        let base_pool: Vec<&CardDef> = defs.iter().filter(|d| !d.is_combined()).collect();
        let chosen = if let Some(col) = preferred_color
            && self.rng.gen_range(10) < 7
        {
            let col_pool: Vec<&CardDef> = base_pool
                .iter()
                .copied()
                .filter(|d| d.primary == col)
                .collect();
            if col_pool.is_empty() {
                base_pool[self.rng.gen_range(base_pool.len())]
            } else {
                col_pool[self.rng.gen_range(col_pool.len())]
            }
        } else {
            base_pool[self.rng.gen_range(base_pool.len())]
        };
        self.mint_card(chosen.name, rarity, mark, false)
    }
}

// ---------------------------------------------------------------------------
// Comprehensive Pure-Rust Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn find_def<'a>(defs: &'a [CardDef], name: &str) -> &'a CardDef {
        defs.iter().find(|d| d.name == name).expect("card def")
    }

    #[test]
    fn rarity_stat_bonuses_and_legendary_primary_idea_bump() {
        let defs = starter_cards();
        // Knight: base 1/2, Shield x2.
        let knight = find_def(&defs, "Knight");
        let make = |r: Rarity, is_true: bool| CardInstance {
            id: 1,
            card_id: "Knight".into(),
            rarity: r,
            mark: None,
            fights_survived: 0,
            is_true,
            print_seed: 7,
        };
        assert_eq!(make(Rarity::Common, false).effective_stats(knight), (1, 2));
        // Rare: +1 to highest stat (HP=2 > PWR=1 -> 1/3).
        assert_eq!(make(Rarity::Rare, false).effective_stats(knight), (1, 3));
        // Epic: +1/+1 -> 2/3.
        assert_eq!(make(Rarity::Epic, false).effective_stats(knight), (2, 3));
        // Legendary: +1/+1 -> 2/3 AND Shield x2 -> x3.
        let leg_spec = make(Rarity::Legendary, false).to_unit_spec(knight);
        assert_eq!((leg_spec.pwr, leg_spec.hp), (2, 3));
        match &leg_spec.abilities[0].effect {
            battle::Effect::AddLaneAura { aura, .. } => assert_eq!(aura.charges, Some(3)),
            other => panic!("expected Shield x3, got {other:?}"),
        }

        // Tie on stats goes to PWR: Archer is 2/2 -> Rare becomes 3/2!
        let archer = find_def(&defs, "Archer");
        let rare_archer = CardInstance {
            id: 2,
            card_id: "Archer".into(),
            rarity: Rarity::Rare,
            mark: None,
            fights_survived: 0,
            is_true: false,
            print_seed: 9,
        };
        assert_eq!(rare_archer.effective_stats(archer), (3, 2));

        // Dual Wielder Legendary: +1/+1 and strikes 2 -> 3!
        let dw = find_def(&defs, "Dual Wielder");
        let leg_dw = CardInstance {
            id: 3,
            card_id: "Dual Wielder".into(),
            rarity: Rarity::Legendary,
            mark: None,
            fights_survived: 0,
            is_true: false,
            print_seed: 11,
        };
        let dw_spec = leg_dw.to_unit_spec(dw);
        assert_eq!((dw_spec.pwr, dw_spec.hp, dw_spec.strikes), (2, 3, 3));

        // Lich Legendary: summons 3/3 Skeleton instead of 2/2!
        let lich = find_def(&defs, "Lich");
        let leg_lich = CardInstance {
            id: 4,
            card_id: "Lich".into(),
            rarity: Rarity::Legendary,
            mark: None,
            fights_survived: 0,
            is_true: false,
            print_seed: 13,
        };
        let lich_spec = leg_lich.to_unit_spec(lich);
        match &lich_spec.abilities[0].effect {
            battle::Effect::Summon { unit, .. } => assert_eq!((unit.pwr, unit.hp), (3, 3)),
            other => panic!("expected 3/3 Skeleton, got {other:?}"),
        }

        // Every single starter card's Legendary spec builds cleanly without panics.
        for def in &defs {
            let inst = CardInstance {
                id: 99,
                card_id: def.name.into(),
                rarity: Rarity::Legendary,
                mark: None,
                fights_survived: 0,
                is_true: false,
                print_seed: 42,
            };
            let spec = inst.to_unit_spec(def);
            assert_eq!((spec.pwr, spec.hp), (def.pwr as i32 + 1, def.hp as i32 + 1));
        }
    }

    #[test]
    fn frugal_mark_reduces_tier_budget_min_one() {
        let defs = starter_cards();
        let knight = find_def(&defs, "Knight"); // Tier I
        let reaper = find_def(&defs, "Reaper"); // Tier II
        let vampire = find_def(&defs, "Vampire"); // Tier III
        let frugal = |name: &str| CardInstance {
            id: 1,
            card_id: name.into(),
            rarity: Rarity::Common,
            mark: Some(CardMark::Frugal),
            fights_survived: 0,
            is_true: false,
            print_seed: 1,
        };
        assert_eq!(frugal("Knight").effective_tier_cost(knight), 1);
        assert_eq!(frugal("Reaper").effective_tier_cost(reaper), 1);
        assert_eq!(frugal("Vampire").effective_tier_cost(vampire), 2);
    }

    #[test]
    fn true_reveal_survives_3_fights_and_elite_counts_as_2() {
        let defs = starter_cards();
        let knight = find_def(&defs, "Knight");
        let mut c = CardInstance {
            id: 1,
            card_id: "Knight".into(),
            rarity: Rarity::Common,
            mark: None,
            fights_survived: 0,
            is_true: false,
            print_seed: 1,
        };
        assert!(!c.record_survival(knight, NORMAL_TRUE_TICKS));
        assert_eq!(c.fights_survived, 1);
        assert!(!c.is_true);
        // Surviving an Elite adds 2 ticks -> reaches 3 -> reveals True!
        assert!(c.record_survival(knight, ELITE_TRUE_TICKS));
        assert_eq!(c.fights_survived, 3);
        assert!(c.is_true);
        // True form uses handcrafted AwokenSpec stats (2/4 for Knight).
        assert_eq!(c.effective_stats(knight), (2, 4));
        // Further survivals do not re-trigger newly_true.
        assert!(!c.record_survival(knight, NORMAL_TRUE_TICKS));
    }

    #[test]
    fn fusion_requires_two_true_parents_and_inherits_rarity_deterministically() {
        assert_eq!(Rarity::inherit_fusion(Rarity::Common, Rarity::Common), Rarity::Rare);
        assert_eq!(Rarity::inherit_fusion(Rarity::Rare, Rarity::Rare), Rarity::Epic);
        assert_eq!(Rarity::inherit_fusion(Rarity::Epic, Rarity::Epic), Rarity::Legendary);
        assert_eq!(Rarity::inherit_fusion(Rarity::Legendary, Rarity::Legendary), Rarity::Legendary);
        assert_eq!(Rarity::inherit_fusion(Rarity::Common, Rarity::Epic), Rarity::Epic);
        assert_eq!(Rarity::inherit_fusion(Rarity::Rare, Rarity::Legendary), Rarity::Legendary);

        let mut ow = OutworldState::empty(101);
        let a = ow.mint_card("Knight", Rarity::Rare, Some(CardMark::Sturdy), false);
        let b = ow.mint_card("Archer", Rarity::Rare, None, true);
        ow.stash.push(a.clone());
        ow.stash.push(b.clone());
        // Fails when one parent isn't True.
        assert_eq!(
            ow.fuse_stash_cards(a.id, b.id),
            Err(OutworldError::FusionRequiresTrueParents)
        );

        // Make both True -> Rare + Rare = Epic Vanguard!
        ow.stash[0].is_true = true;
        assert_eq!(
            ow.preview_stash_fusion(a.id, b.id),
            Some(("Vanguard", Rarity::Epic))
        );
        let fused = ow.fuse_stash_cards(a.id, b.id).unwrap();
        assert_eq!(fused.card_id, "Vanguard");
        assert_eq!(fused.rarity, Rarity::Epic);
        assert_eq!(fused.mark, Some(CardMark::Sturdy));
        assert!(!fused.is_true);
        assert_eq!(ow.stash.len(), 1);
    }

    #[test]
    fn salvage_ink_press_and_recruit_kit_prevent_soft_lock() {
        let mut ow = OutworldState::empty(202);
        // Empty stash (< 4 cards) unlocks Recruit Kit.
        assert!(ow.recruit_kit_available());
        let kit = ow.claim_recruit_kit().unwrap();
        assert_eq!(kit.len(), 4);
        assert!(kit.iter().all(|c| c.rarity == Rarity::Common && c.mark.is_none() && !c.is_true));
        assert_eq!(ow.stash.len(), 4);
        assert!(!ow.recruit_kit_available());

        // Salvaging 1 Common card -> +3 Ink, and stash drops to 3 (< 4) so Recruit Kit unlocks again!
        let salvage_id = ow.stash[0].id;
        assert_eq!(ow.salvage_stash_card(salvage_id).unwrap(), 3);
        assert_eq!(ow.ink, 3);
        assert!(ow.recruit_kit_available());

        // Salvage a Legendary card -> +12 Ink (total 15 Ink), buy Shield (6) + Hex (8) = 14 Ink.
        let leg = ow.mint_card("Paladin", Rarity::Legendary, None, false);
        ow.stash.push(leg.clone());
        assert_eq!(ow.salvage_stash_card(leg.id).unwrap(), 12);
        assert_eq!(ow.ink, 15);
        assert_eq!(aura_ink_price(AuraId::Shield), 6);
        assert_eq!(aura_ink_price(AuraId::Thorns), 6);
        assert_eq!(aura_ink_price(AuraId::Hex), 8);
        assert_eq!(aura_ink_price(AuraId::Armor), 16);
        assert_eq!(aura_ink_price(AuraId::Vengeance), 18);

        let a1 = ow.buy_aura(AuraId::Shield).unwrap();
        assert_eq!(a1.charges, Some(2));
        let a2 = ow.buy_aura(AuraId::Hex).unwrap();
        assert_eq!(a2.charges, Some(2));
        assert_eq!(ow.ink, 1);
        assert_eq!(ow.aura_belt.len(), 2);
        assert!(matches!(
            ow.buy_aura(AuraId::Thorns),
            Err(OutworldError::InsufficientInk { have: 1, need: 6 })
        ));
    }

    #[test]
    fn exact_drop_odds_sum_and_empirical_distribution_match_design() {
        for odds in [
            SKIRMISH_DROP_ODDS,
            SHADOW_DROP_ODDS,
            ELITE_DROP_ODDS,
            CHAMPION_DROP_ODDS,
        ] {
            assert_eq!(odds.sum_bps(), 10_000);
        }
        // Check empirical rates across 40,000 unbiased SplitMix64 rolls for Elite & Skirmish.
        let mut rng = SplitMix64::new(0x5EED_CAFE);
        let n = 40_000u32;
        let mut counts = [0u32; 4];
        for _ in 0..n {
            match ELITE_DROP_ODDS.roll(&mut rng) {
                Rarity::Common => counts[0] += 1,
                Rarity::Rare => counts[1] += 1,
                Rarity::Epic => counts[2] += 1,
                Rarity::Legendary => counts[3] += 1,
            }
        }
        let pct = |c: u32| (c as f64) * 100.0 / (n as f64);
        assert!((pct(counts[0]) - 35.0).abs() < 1.2, "common {:.2}%", pct(counts[0]));
        assert!((pct(counts[1]) - 46.0).abs() < 1.2, "rare {:.2}%", pct(counts[1]));
        assert!((pct(counts[2]) - 18.0).abs() < 1.0, "epic {:.2}%", pct(counts[2]));
        assert!((pct(counts[3]) - 1.0).abs() < 0.35, "legendary {:.2}%", pct(counts[3]));
    }

    #[test]
    fn map_graph_has_10_depths_rising_budget_exits_and_valid_pools() {
        let defs = starter_cards();
        let dmap = defs_map(&defs);

        // Rising Tier Budget 3★..12★.
        for d in 1..=10 {
            assert_eq!(depth_tier_budget(d), u32::from(d) + 2);
        }

        // Seeded Champion pool: 5 Champions, each <= 12★ with real cards.
        let champs = seeded_champion_pool(&defs);
        assert_eq!(champs.len(), 5);
        for c in &champs {
            let used = c.board.budget_used(&dmap);
            assert!((10..=12).contains(&used), "{} budget {used}", c.name);
            assert_eq!(c.snapshot.round, 10);
        }

        // Seeded Shadow pool: >= 25 Shadows covering all Depths 1..=9 within budget.
        let shadows = seeded_shadow_pool(&defs);
        assert!(shadows.len() >= 25);
        for depth in 1..=9 {
            let at_d: Vec<&ShadowEntry> = shadows.iter().filter(|s| s.depth == depth).collect();
            assert!(at_d.len() >= 2, "depth {depth} needs seeded shadows");
            for s in at_d {
                let used = s.board.budget_used(&dmap);
                assert!(
                    used <= depth_tier_budget(depth),
                    "shadow {} depth {depth} uses {used}★ > {}★",
                    s.player_tag,
                    depth_tier_budget(depth)
                );
            }
        }

        // Map graph: 10 depths, Exit gates at Depths 3, 6, 9, Champion at Depth 10.
        let map = generate_map_graph(&defs, 0xABCD, champs[0].clone());
        for d in 1..=10 {
            assert!(!map.nodes_at_depth(d).is_empty(), "depth {d}");
        }
        for exit_d in EXIT_DEPTHS {
            assert!(
                map.nodes_at_depth(exit_d)
                    .iter()
                    .any(|n| matches!(n.kind, NodeKind::Exit)),
                "missing Exit gate at Depth {exit_d}"
            );
            // Every node at exit_d - 1 can reach the Exit gate.
            let exit_id = map
                .nodes_at_depth(exit_d)
                .iter()
                .find(|n| matches!(n.kind, NodeKind::Exit))
                .unwrap()
                .id;
            for prev in map.nodes_at_depth(exit_d - 1) {
                assert!(
                    prev.next.contains(&exit_id),
                    "D{} node {} must reach D{} Exit",
                    exit_d - 1,
                    prev.id,
                    exit_d
                );
            }
        }
        assert!(matches!(
            map.nodes_at_depth(10)[0].kind,
            NodeKind::Champion { .. }
        ));
    }

    #[test]
    fn expedition_walk_survivors_aura_burn_loot_and_depth3_exit_banking() {
        let defs = starter_cards();
        let mut ow = OutworldState::new(0x1337_CAFE);
        let initial_stash_len = ow.stash.len();
        assert_eq!(ow.pack_count(), 8);
        assert_eq!(ow.aura_belt.len(), 1);

        ow.depart().unwrap();
        let exp = ow.expedition.as_ref().unwrap();
        assert_eq!(exp.hp, 20);
        assert_eq!(exp.open_hand_slots(), 2);

        // Choose Depth 1 Skirmish.
        let d1_node = exp
            .reachable_nodes()
            .into_iter()
            .find(|&id| matches!(exp.map.node(id).unwrap().kind, NodeKind::Skirmish { .. }))
            .unwrap();
        ow.choose_node(d1_node).unwrap();

        // Place 3 Tier I cards from Hand (slots 1, 2, 3 -> Knight, Squire, Archer) = 3★ budget.
        // Keep Slot #1 (index 0, ★ True Necromancer) safe in Hand!
        ow.place_from_hand(1, 0, StackEdge::Above, &defs).unwrap();
        ow.place_from_hand(2, 1, StackEdge::Above, &defs).unwrap();
        ow.place_from_hand(3, 2, StackEdge::Above, &defs).unwrap();
        assert_eq!(ow.expedition.as_ref().unwrap().board_budget_used(&defs), 3);
        assert_eq!(ow.expedition.as_ref().unwrap().open_hand_slots(), 5);
        // Exceeding 3★ budget is rejected.
        assert!(matches!(
            ow.place_from_hand(4, 3, StackEdge::Above, &defs),
            Err(OutworldError::OverTierBudget { used: 3, add: 1, limit: 3 })
        ));

        // Spend consumable Shield Aura from Belt onto Lane 0.
        ow.arm_belt_aura(0, Some(0)).unwrap();
        assert_eq!(ow.expedition.as_ref().unwrap().aura_belt.len(), 0);
        assert_eq!(ow.expedition.as_ref().unwrap().armed_auras.len(), 1);

        // Fight Depth 1!
        let report1 = ow.fight_current_node(&defs).unwrap();
        assert!(!report1.wiped);
        assert_eq!(report1.auras_burned, 1);
        assert!(ow.expedition.as_ref().unwrap().armed_auras.is_empty());
        assert_eq!(report1.loot_added.len(), 1, "skirmish drops 1 card into open Hand");
        assert!(report1.hp_after > 0 && report1.hp_after <= 20);

        // Continue to Depth 2 Shrine or Skirmish -> then Depth 3 Exit!
        ow.continue_to_map().unwrap();
        let d2_node = ow
            .expedition
            .as_ref()
            .unwrap()
            .reachable_nodes()
            .into_iter()
            .find(|&id| {
                matches!(
                    ow.expedition.as_ref().unwrap().map.node(id).unwrap().kind,
                    NodeKind::Shrine { .. } | NodeKind::Skirmish { .. }
                )
            })
            .unwrap();
        ow.choose_node(d2_node).unwrap();
        if matches!(
            ow.expedition.as_ref().unwrap().phase,
            ExpeditionPhase::BattlePrep
        ) {
            // If board emptied, place a card before fighting.
            if ow.expedition.as_ref().unwrap().board_card_count() == 0 {
                ow.place_from_hand(4, 0, StackEdge::Above, &defs).unwrap();
            }
            let r2 = ow.fight_current_node(&defs).unwrap();
            assert!(!r2.wiped);
        }
        ow.continue_to_map().unwrap();

        let pre_exit_cards = ow.expedition.as_ref().unwrap().board_card_count()
            + ow.expedition.as_ref().unwrap().hand_count();
        let d3_exit = ow
            .expedition
            .as_ref()
            .unwrap()
            .reachable_nodes()
            .into_iter()
            .find(|&id| matches!(ow.expedition.as_ref().unwrap().map.node(id).unwrap().kind, NodeKind::Exit))
            .unwrap();
        ow.choose_node(d3_exit).unwrap();

        // Back at Outpost with Board + Hand banked into Stash!
        assert!(ow.expedition.is_none());
        let summary = ow.last_extraction.as_ref().unwrap();
        assert_eq!(summary.depth, 3);
        assert_eq!(summary.cards_banked, pre_exit_cards);
        assert_eq!(ow.stash.len(), initial_stash_len + pre_exit_cards);
    }

    #[test]
    fn instant_wipe_saves_only_unplayed_safe_slot_one_and_destroys_deployed_safe_slot() {
        let defs = starter_cards();

        // Case A: Safe Slot #1 stays unplayed -> survives Instant Wipe!
        let mut ow = OutworldState::empty(505);
        let safe_card = ow.mint_card("Paladin", Rarity::Legendary, None, true);
        let expendable = ow.mint_card("Dragon Egg", Rarity::Common, None, false);
        let bench_card = ow.mint_card("Squire", Rarity::Common, None, false);
        ow.pack[0] = Some(safe_card.clone());
        ow.pack[1] = Some(expendable.clone());
        ow.pack[2] = Some(bench_card.clone());
        ow.depart().unwrap();

        let d1_node = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.choose_node(d1_node).unwrap();
        ow.place_from_hand(1, 0, StackEdge::Above, &defs).unwrap();
        // Drop HP to 1 and face a lethal opponent so wipe triggers deterministically.
        {
            let exp = ow.expedition.as_mut().unwrap();
            exp.hp = 1;
            let champ = seeded_champion_pool(&defs).remove(0);
            exp.map.nodes[d1_node].kind = NodeKind::Skirmish {
                color: CardColor::Violet,
                encounter: champ.board,
            };
        }
        let report = ow.fight_current_node(&defs).unwrap();
        assert!(report.wiped);
        assert_eq!(report.hp_after, 0);
        assert_eq!(
            report.safe_slot_rescued.as_ref().map(|c| c.id),
            Some(safe_card.id)
        );
        assert!(ow.expedition.is_none());
        assert_eq!(ow.stash.len(), 1);
        assert_eq!(ow.stash[0].id, safe_card.id);
        // Stash has < 4 cards -> Recruit Kit is immediately available!
        assert!(ow.recruit_kit_available());

        // Case B: Deploying Safe Slot #1 onto the board puts it at risk -> lost on Wipe!
        let mut ow2 = OutworldState::empty(606);
        let deployed_safe = ow2.mint_card("Dragon Egg", Rarity::Epic, None, false);
        ow2.pack[0] = Some(deployed_safe.clone());
        ow2.depart().unwrap();
        let n0 = ow2.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow2.choose_node(n0).unwrap();
        ow2.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        {
            let exp = ow2.expedition.as_mut().unwrap();
            exp.hp = 1;
            let champ = seeded_champion_pool(&defs).remove(0);
            exp.map.nodes[n0].kind = NodeKind::Skirmish {
                color: CardColor::Violet,
                encounter: champ.board,
            };
        }
        let r2 = ow2.fight_current_node(&defs).unwrap();
        assert!(r2.wiped);
        assert!(r2.safe_slot_rescued.is_none());
        assert!(ow2.stash.is_empty());
        assert!(ow2.recruit_kit_available());
    }

    #[test]
    fn loot_respects_10_slot_hand_cap() {
        let defs = starter_cards();
        let mut ow = OutworldState::new(707);
        ow.depart().unwrap();
        // Fill slots 8 and 9 so Hand is 10/10 full.
        let extra1 = ow.mint_card("Knight", Rarity::Common, None, false);
        let extra2 = ow.mint_card("Archer", Rarity::Common, None, false);
        let overflow = ow.mint_card("Squire", Rarity::Common, None, false);
        {
            let exp = ow.expedition.as_mut().unwrap();
            exp.hand[8] = Some(extra1);
            exp.hand[9] = Some(extra2);
            assert_eq!(exp.hand_count(), 10);
            assert_eq!(exp.open_hand_slots(), 0);
            assert!(exp.push_loot_into_hand(overflow).is_err());
            assert_eq!(exp.hand_count(), 10);
        }
        let _ = defs;
    }

    #[test]
    fn permanent_death_removes_dead_unit_while_survivor_persists_and_ticks() {
        let defs = starter_cards();
        let mut ow = OutworldState::empty(808);
        let tough = ow.mint_card("Paladin", Rarity::Epic, None, true); // 6/10 Shield x2
        let fragile = ow.mint_card("Archer", Rarity::Common, None, false); // 2/2
        ow.pack[0] = Some(tough.clone());
        ow.pack[1] = Some(fragile.clone());
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.choose_node(n0).unwrap();
        // Give enough budget (Depth 4 = 6★) and stage an enemy that kills Lane 1 Archer while Lane 0 Paladin wins.
        {
            let exp = ow.expedition.as_mut().unwrap();
            exp.depth = 4;
            exp.map.nodes[n0].kind = NodeKind::Skirmish {
                color: CardColor::Crimson,
                encounter: EncounterBoard {
                    name: "Test Split".into(),
                    subtitle: "test".into(),
                    lanes: [
                        vec![eu("Squire", Rarity::Common, None, false)],
                        vec![eu("Berserker", Rarity::Epic, None, false)],
                        vec![],
                        vec![],
                        vec![],
                    ],
                    auras: Vec::new(),
                },
            };
        }
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        ow.place_from_hand(1, 1, StackEdge::Above, &defs).unwrap();
        let report = ow.fight_current_node(&defs).unwrap();
        assert!(!report.wiped);
        assert!(report.survivors.contains(&tough.id), "Paladin must survive");
        assert!(
            report.destroyed.iter().any(|c| c.id == fragile.id),
            "Archer must be permanently destroyed"
        );
        let exp = ow.expedition.as_ref().unwrap();
        assert_eq!(exp.board[0].len(), 1);
        assert_eq!(exp.board[0][0].id, tough.id);
        assert_eq!(exp.board[0][0].fights_survived, TRUE_FIGHTS_REQUIRED + 1);
        assert!(exp.board[1].is_empty(), "destroyed unit never returns to board");
    }

    #[test]
    fn elite_grants_guaranteed_aura_and_two_true_ticks_and_shrine_heals_clamped() {
        let defs = starter_cards();
        let mut ow = OutworldState::empty(909);
        let mut veteran = ow.mint_card("Paladin", Rarity::Epic, None, false);
        veteran.fights_survived = 1; // 1 prior survival + 2 from Elite = 3 -> reveals ★ True!
        ow.pack[0] = Some(veteran.clone());
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.choose_node(n0).unwrap();
        {
            let exp = ow.expedition.as_mut().unwrap();
            exp.depth = 4;
            exp.hp = 16;
            exp.map.nodes[n0].kind = NodeKind::Elite {
                color: CardColor::Gold,
                encounter: EncounterBoard {
                    name: "Weakened Elite".into(),
                    subtitle: "test".into(),
                    lanes: [
                        vec![eu("Squire", Rarity::Common, None, true)],
                        vec![],
                        vec![],
                        vec![],
                        vec![],
                    ],
                    auras: Vec::new(),
                },
            };
        }
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        let report = ow.fight_current_node(&defs).unwrap();
        assert!(!report.wiped);
        assert!(report.bonus_aura.is_some(), "Elite grants guaranteed Aura");
        assert_eq!(ow.expedition.as_ref().unwrap().aura_belt.len(), 1);
        assert!(
            report.newly_true.contains(&veteran.id),
            "1 + 2 Elite ticks must reveal ★ True"
        );
        assert!(ow.expedition.as_ref().unwrap().board[0][0].is_true);

        // Now verify Shrine +6 HP heals clamped at 20.
        ow.continue_to_map().unwrap();
        let next_id = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        {
            let exp = ow.expedition.as_mut().unwrap();
            exp.hp = 17;
            exp.map.nodes[next_id].kind = NodeKind::Shrine {
                heal_hp: SHRINE_HEAL_HP,
            };
        }
        ow.choose_node(next_id).unwrap();
        assert_eq!(ow.expedition.as_ref().unwrap().hp, MAX_EXPEDITION_HP);
        assert_eq!(
            ow.expedition.as_ref().unwrap().phase,
            ExpeditionPhase::ShrineResolved {
                healed: 3,
                hp_after: 20
            }
        );
    }

    #[test]
    fn shadow_awards_bonus_ink_and_champion_victory_banks_and_rotates() {
        let defs = starter_cards();
        let mut ow = OutworldState::empty(1010);
        let champ_before = ow.active_champion.id.clone();
        let hero = ow.mint_card("Soulwarden", Rarity::Legendary, None, false);
        let hero2 = ow.mint_card("Pack Leader", Rarity::Legendary, None, false);
        ow.pack[0] = Some(hero);
        ow.pack[1] = Some(hero2);
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        ow.choose_node(n0).unwrap();

        // Test Hidden Shadow bonus Ink.
        let shadow = seeded_shadow_pool(&defs).remove(0);
        {
            let exp = ow.expedition.as_mut().unwrap();
            exp.depth = 10;
            exp.map.nodes[n0].kind = NodeKind::Shadow {
                snapshot: shadow.snapshot,
                encounter: shadow.board,
            };
        }
        assert!(ow.expedition.as_ref().unwrap().current_map_node().unwrap().kind.is_hidden());
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        ow.place_from_hand(1, 1, StackEdge::Above, &defs).unwrap();
        let r_shadow = ow.fight_current_node(&defs).unwrap();
        assert!(!r_shadow.wiped);
        assert!(r_shadow.bonus_ink > 0, "Shadow awards bonus Ink");
        assert_eq!(r_shadow.loot_added.len(), 2);

        // Test Depth 10 Outpost Champion victory banking + large Ink payout + rotation.
        ow.continue_to_map().unwrap();
        let champ_node = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        let weak_champ = EncounterBoard {
            name: "Champion Stand-in".into(),
            subtitle: "12★".into(),
            lanes: [
                vec![eu("Squire", Rarity::Common, None, false)],
                vec![],
                vec![],
                vec![],
                vec![],
            ],
            auras: Vec::new(),
        };
        let snap = weak_champ.to_player_snapshot(10, &defs_map(&defs), "Champ");
        ow.expedition.as_mut().unwrap().map.nodes[champ_node].kind = NodeKind::Champion {
            champion_id: champ_before.clone(),
            snapshot: snap,
            encounter: weak_champ,
        };
        ow.choose_node(champ_node).unwrap();
        let r_champ = ow.fight_current_node(&defs).unwrap();
        assert_eq!(r_champ.outcome, Outcome::Victory);
        assert_eq!(r_champ.bonus_ink, 25);
        assert!(ow.expedition.is_none());
        assert_eq!(ow.champions_defeated, 1);
        assert_ne!(ow.active_champion.id, champ_before);
        let summary = ow.last_extraction.as_ref().unwrap();
        assert!(summary.champion_defeated);
        assert!(summary.ink_banked >= 29);
        assert!(ow.stash.len() >= 5);
    }

    #[test]
    fn determinism_and_serde_roundtrip() {
        let a = OutworldState::new(0xDEAD_BEEF);
        let b = OutworldState::new(0xDEAD_BEEF);
        assert_eq!(a, b);
        let json = serde_json::to_string(&a).expect("serialize");
        let parsed: OutworldState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(a, parsed);
    }

    #[test]
    fn print_mark_leech_heals_expedition_hp_on_kill_capped_at_20() {
        let defs = starter_cards();
        let mut ow = OutworldState::empty(4001);
        // Berserker (3/4) with LEECH kills two weak enemies and heals Expedition HP (+1 per kill).
        let leech_killer = ow.mint_card("Berserker", Rarity::Rare, Some(CardMark::Leech), false);
        ow.pack[0] = Some(leech_killer);
        ow.depart().unwrap();
        let n0 = ow.expedition.as_ref().unwrap().reachable_nodes()[0];
        let enc = EncounterBoard {
            name: "Leech Target".into(),
            subtitle: "test".into(),
            lanes: [
                vec![
                    eu("Squire", Rarity::Common, None, false),
                    eu("Squire", Rarity::Common, None, false),
                ],
                vec![],
                vec![],
                vec![],
                vec![],
            ],
            auras: Vec::new(),
        };
        {
            let exp = ow.expedition.as_mut().unwrap();
            exp.hp = 15;
            exp.map.nodes[n0].kind = NodeKind::Skirmish {
                color: CardColor::Gold,
                encounter: enc,
            };
        }
        ow.choose_node(n0).unwrap();
        ow.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        let report = ow.fight_current_node(&defs).unwrap();
        assert_eq!(report.outcome, Outcome::Victory);
        assert!(
            report.battle.events.iter().any(|e| matches!(
                e,
                BattleEvent::PlayerHealed {
                    side: Side::You,
                    amount: 1,
                    ..
                }
            )),
            "LEECH must emit PlayerHealed on kill"
        );
        assert!(
            report.hp_after > 15 && report.hp_after <= MAX_EXPEDITION_HP,
            "LEECH heal must propagate to carry-over Expedition HP (got {})",
            report.hp_after
        );
        assert_eq!(ow.expedition.as_ref().unwrap().hp, report.hp_after);

        // Now verify cap at 20 HP when starting at 20 HP.
        let mut ow_cap = OutworldState::empty(4002);
        let killer2 = ow_cap.mint_card("Berserker", Rarity::Rare, Some(CardMark::Leech), false);
        ow_cap.pack[0] = Some(killer2);
        ow_cap.depart().unwrap();
        let n1 = ow_cap.expedition.as_ref().unwrap().reachable_nodes()[0];
        let enc2 = EncounterBoard {
            name: "Cap Target".into(),
            subtitle: "test".into(),
            lanes: [
                vec![eu("Squire", Rarity::Common, None, false)],
                vec![],
                vec![],
                vec![],
                vec![],
            ],
            auras: Vec::new(),
        };
        ow_cap.expedition.as_mut().unwrap().map.nodes[n1].kind = NodeKind::Skirmish {
            color: CardColor::Gold,
            encounter: enc2,
        };
        ow_cap.choose_node(n1).unwrap();
        ow_cap.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        let r_cap = ow_cap.fight_current_node(&defs).unwrap();
        assert_eq!(r_cap.hp_after, MAX_EXPEDITION_HP, "LEECH must cap at 20 HP");
    }

    #[test]
    fn print_mark_sturdy_survives_lethal_at_1_hp_once_and_logs_in_beat_log() {
        let defs = starter_cards();
        let map = defs_map(&defs);
        // Sturdy Squire (1/2) vs 5/10 enemy: first 5-dmg hit leaves Squire at 1 HP (STURDY),
        // second 5-dmg hit kills Squire.
        let sturdy_squire = CardInstance {
            id: 1,
            card_id: "Squire".into(),
            rarity: Rarity::Common,
            mark: Some(CardMark::Sturdy),
            fights_survived: 0,
            is_true: false,
            print_seed: 1,
        }
        .to_unit_spec(map["Squire"]);

        let mut crusher = battle::UnitSpec::new("Crusher", 5, 10);
        crusher.strikes = 1;

        let mut you: StackedTeam = Default::default();
        let mut enemy: StackedTeam = Default::default();
        you[0].push(sturdy_squire);
        enemy[0].push(crusher);

        let b = battle::fight_pure_with_setup(&you, &enemy, OutworldBattleSetup::default());

        let sturdy_events: Vec<_> = b
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    BattleEvent::SturdySurvived { unit, .. } if unit.side == Side::You
                )
            })
            .collect();
        assert_eq!(
            sturdy_events.len(),
            1,
            "STURDY must trigger exactly once per battle"
        );
        assert!(
            b.log()
                .iter()
                .any(|line| line.contains("STURDY") && line.contains("1 HP")),
            "STURDY must log cleanly in Beat Log"
        );
        // Verify it survived Round 1 at 1 HP and died on a subsequent hit.
        let r2_pos = b
            .events
            .iter()
            .position(|e| matches!(e, BattleEvent::RoundStart { round: 2, .. }))
            .expect("must reach Round 2 because Squire survived Round 1");
        let died_pos = b
            .events
            .iter()
            .position(|e| matches!(e, BattleEvent::Died { unit, .. } if unit.side == Side::You))
            .expect("must die on second lethal hit");
        assert!(
            died_pos > r2_pos,
            "STURDY unit must stay alive through first lethal hit and die on the second"
        );
    }

    #[test]
    fn print_mark_volatile_deals_1_to_opposite_enemy_on_death_and_fizzles_if_absent() {
        let defs = starter_cards();
        let map = defs_map(&defs);
        // Volatile Squire (1/2) in lane 0 dies to 5/6 foe -> deals 1 ability dmg to foe on death,
        // before AllyDeath/EnemyDeath reactions.
        let vol_squire = CardInstance {
            id: 1,
            card_id: "Squire".into(),
            rarity: Rarity::Common,
            mark: Some(CardMark::Volatile),
            fights_survived: 0,
            is_true: false,
            print_seed: 2,
        }
        .to_unit_spec(map["Squire"]);
        let foe = battle::UnitSpec::new("TargetDummy", 5, 6);

        let mut you: StackedTeam = Default::default();
        let mut enemy: StackedTeam = Default::default();
        you[0].push(vol_squire);
        enemy[0].push(foe);

        let b = battle::fight_pure_with_setup(&you, &enemy, OutworldBattleSetup::default());
        let die_pos = b
            .events
            .iter()
            .position(|e| matches!(e, BattleEvent::Died { unit, .. } if unit.side == Side::You))
            .expect("volatile unit dies");
        let burst_pos = b
            .events
            .iter()
            .position(|e| {
                matches!(
                    e,
                    BattleEvent::Damaged {
                        unit,
                        amount: 1,
                        cause: battle::Cause::Ability,
                        ..
                    } if unit.side == Side::Enemy && unit.lane == 0
                )
            })
            .expect("VOLATILE must deal 1 ability damage to opposite enemy");
        assert!(burst_pos > die_pos, "VOLATILE fires on death");

        // Now verify fizzle when opposite enemy lane is empty (no enemy in lane 1, enemy only in lane 0).
        let mut vol_self = CardInstance {
            id: 2,
            card_id: "Squire".into(),
            rarity: Rarity::Common,
            mark: Some(CardMark::Volatile),
            fights_survived: 0,
            is_true: false,
            print_seed: 3,
        }
        .to_unit_spec(map["Squire"]);
        vol_self = vol_self.with(battle::Trigger::StartOfBattle, battle::Effect::DestroySelf);
        let mut you2: StackedTeam = Default::default();
        let mut enemy2: StackedTeam = Default::default();
        you2[1].push(vol_self);
        enemy2[0].push(battle::UnitSpec::new("Bystander", 1, 5));

        let b2 = battle::fight_pure_with_setup(&you2, &enemy2, OutworldBattleSetup::default());
        assert!(
            !b2.events.iter().any(|e| matches!(
                e,
                BattleEvent::Damaged {
                    unit,
                    cause: battle::Cause::Ability,
                    ..
                } if unit.side == Side::Enemy
            )),
            "VOLATILE must fizzle cleanly when opposite enemy lane is empty"
        );
    }

    #[test]
    fn print_mark_honed_adds_1_direct_face_damage_only_on_unopposed_strikes() {
        let defs = starter_cards();
        let map = defs_map(&defs);
        // Honed Archer (2/2) in unopposed lane 0 deals 2 + 1 = 3 direct face damage!
        let honed_archer = CardInstance {
            id: 1,
            card_id: "Archer".into(),
            rarity: Rarity::Common,
            mark: Some(CardMark::Honed),
            fights_survived: 0,
            is_true: false,
            print_seed: 4,
        }
        .to_unit_spec(map["Archer"]);

        let mut you: StackedTeam = Default::default();
        let mut enemy: StackedTeam = Default::default();
        you[0].push(honed_archer.clone());
        // Enemy sits in lane 4 so lane 0 is strictly unopposed.
        enemy[4].push(battle::UnitSpec::new("Wall", 0, 20));

        let b = battle::fight_pure_with_setup(
            &you,
            &enemy,
            OutworldBattleSetup {
                battle_hp: [20, 10],
                max_battle_hp: [Some(20), Some(10)],
                ..Default::default()
            },
        );
        let first_face = b
            .events
            .iter()
            .find_map(|e| match e {
                BattleEvent::FaceStrike {
                    attacker, damage, ..
                } if attacker.side == Side::You => Some(*damage),
                _ => None,
            })
            .expect("unopposed HONED unit must land a FaceStrike");
        assert_eq!(first_face, 3, "HONED 2-PWR unit must deal 3 face damage");

        // Now verify HONED does NOT add +1 when striking an opposing unit.
        let mut you_opp: StackedTeam = Default::default();
        let mut enemy_opp: StackedTeam = Default::default();
        you_opp[0].push(honed_archer);
        enemy_opp[0].push(battle::UnitSpec::new("Blocker", 0, 10));
        let b_opp = battle::fight_pure_with_setup(&you_opp, &enemy_opp, OutworldBattleSetup::default());
        let first_strike = b_opp
            .events
            .iter()
            .find_map(|e| match e {
                BattleEvent::Strike {
                    attacker, damage, ..
                } if attacker.side == Side::You => Some(*damage),
                _ => None,
            })
            .expect("opposed HONED unit strikes blocker");
        assert_eq!(
            first_strike, 2,
            "HONED must not boost unit-to-unit strike damage"
        );
    }

    #[test]
    fn unarm_belt_aura_and_move_board_card_preserve_invariants() {
        let defs = starter_cards();
        let mut st = OutworldState::new(0xBEEF_0042);
        st.depart().unwrap();
        let node = st
            .expedition
            .as_ref()
            .unwrap()
            .reachable_nodes()
            .into_iter()
            .find(|&id| {
                matches!(
                    st.expedition.as_ref().unwrap().map.node(id).unwrap().kind,
                    NodeKind::Skirmish { .. }
                )
            })
            .unwrap();
        st.choose_node(node).unwrap();

        // Arm starter Shield aura on Lane 1, then unarm it cleanly back to Aura Belt.
        assert_eq!(st.expedition.as_ref().unwrap().aura_belt.len(), 1);
        st.arm_belt_aura(0, Some(0)).unwrap();
        assert_eq!(st.expedition.as_ref().unwrap().aura_belt.len(), 0);
        assert_eq!(st.expedition.as_ref().unwrap().armed_auras.len(), 1);
        let returned = st.unarm_belt_aura(0).unwrap();
        assert_eq!(returned.aura, AuraId::Shield);
        assert_eq!(st.expedition.as_ref().unwrap().aura_belt.len(), 1);
        assert!(st.expedition.as_ref().unwrap().armed_auras.is_empty());
        assert!(st.unarm_belt_aura(0).is_err());

        // Place two cards and move/restack across lanes (Above & Below).
        st.place_from_hand(1, 0, StackEdge::Above, &defs).unwrap();
        st.place_from_hand(2, 1, StackEdge::Above, &defs).unwrap();
        let lane0_id = st.expedition.as_ref().unwrap().board[0][0].id;
        let lane1_id = st.expedition.as_ref().unwrap().board[1][0].id;

        // Move lane 0 card Below lane 1 card -> lane 1 becomes [lane0_id, lane1_id].
        st.move_board_card(0, 0, 1, StackEdge::Below).unwrap();
        assert!(st.expedition.as_ref().unwrap().board[0].is_empty());
        assert_eq!(st.expedition.as_ref().unwrap().board[1].len(), 2);
        assert_eq!(st.expedition.as_ref().unwrap().board[1][0].id, lane0_id);
        assert_eq!(st.expedition.as_ref().unwrap().board[1][1].id, lane1_id);

        // Error reporting distinguishes bad from_lane vs bad to_lane.
        assert_eq!(
            st.move_board_card(9, 0, 1, StackEdge::Above),
            Err(OutworldError::InvalidLane(9))
        );
        assert_eq!(
            st.move_board_card(1, 0, 8, StackEdge::Above),
            Err(OutworldError::InvalidLane(8))
        );
    }

    #[test]
    fn starter_draft_and_map_choice_table_reordering() {
        let defs = starter_cards();
        let mut st = OutworldState::new_starter_draft(0x1234_5678);
        let exp = st.expedition.as_ref().unwrap();
        assert_eq!(exp.phase, ExpeditionPhase::StarterDraft);
        assert_eq!(exp.starter_draft.as_ref().unwrap().offers.len(), 3);
        assert_eq!(exp.hand_count(), 0);

        // Draft 3 units into hand, then 1 aura into aura stack
        for r in 0..3 {
            assert!(!st.expedition.as_ref().unwrap().starter_draft.as_ref().unwrap().is_aura_round());
            let picked = st.pick_starter_draft(0, None, &defs).unwrap();
            assert!(matches!(picked, DraftOffer::Unit(_)), "round {r} must be a unit");
        }
        assert!(st.expedition.as_ref().unwrap().starter_draft.as_ref().unwrap().is_aura_round());
        let picked_aura = st.pick_starter_draft(0, None, &defs).unwrap();
        assert!(matches!(picked_aura, DraftOffer::Aura(_)));

        // Draft complete -> transitions to MapChoice with board still arrangeable!
        let exp = st.expedition.as_ref().unwrap();
        assert_eq!(exp.phase, ExpeditionPhase::MapChoice);
        assert!(exp.starter_draft.is_none());
        assert_eq!(exp.hand_count(), 3);
        assert_eq!(exp.aura_belt.len(), 1);

        // Reorder hand & place/swap lanes directly during MapChoice!
        let first_id = exp.hand[0].as_ref().unwrap().id;
        let second_id = exp.hand[1].as_ref().unwrap().id;
        st.reorder_hand_card(first_id, 2).unwrap();
        assert_eq!(st.expedition.as_ref().unwrap().hand[2].as_ref().unwrap().id, first_id);
        assert_eq!(st.expedition.as_ref().unwrap().hand[0].as_ref().unwrap().id, second_id);

        st.place_from_hand(0, 0, StackEdge::Above, &defs).unwrap();
        st.place_from_hand(1, 2, StackEdge::Above, &defs).unwrap();
        let a_id = st.expedition.as_ref().unwrap().board[0][0].id;
        let b_id = st.expedition.as_ref().unwrap().board[2][0].id;
        st.swap_board_lanes(0, 2).unwrap();
        assert_eq!(st.expedition.as_ref().unwrap().board[0][0].id, b_id);
        assert_eq!(st.expedition.as_ref().unwrap().board[2][0].id, a_id);
    }

    #[test]
    fn booster_opening_deals_two_packs_of_four_units_and_one_aura_each() {
        let defs = starter_cards();
        let (mut st, packs) = OutworldState::new_booster_opening(0xCAFE_BABE);
        assert_eq!(packs.len(), 2);
        for p in &packs {
            assert_eq!(p.cards.len(), 5);
            let units = p.cards.iter().filter(|c| matches!(c, DraftOffer::Unit(_))).count();
            let auras = p.cards.iter().filter(|c| matches!(c, DraftOffer::Aura(_))).count();
            assert_eq!(units, 4);
            assert_eq!(auras, 1);
        }
        for p in packs {
            st.claim_booster_pack(p).unwrap();
        }
        let exp = st.expedition.as_ref().unwrap();
        assert_eq!(exp.hand_count(), 8);
        assert_eq!(exp.aura_belt.len(), 2);
        assert_eq!(exp.tabletop_budget_used(&defs), 0);
        // Arm a Lane Aura (1★) + Team Aura (2★) -> unified tabletop budget = 3★!
        let lane_idx = exp.aura_belt.iter().position(|a| a.is_lane_aura()).unwrap();
        st.arm_belt_aura(lane_idx, Some(2)).unwrap();
        let team_idx = st
            .expedition
            .as_ref()
            .unwrap()
            .aura_belt
            .iter()
            .position(|a| !a.is_lane_aura())
            .unwrap();
        st.arm_belt_aura(team_idx, None).unwrap();
        assert_eq!(st.expedition.as_ref().unwrap().tabletop_budget_used(&defs), 3);
    }
}
