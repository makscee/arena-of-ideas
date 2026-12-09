//! Pure-Rust, Bevy-free Queue Clash Combat Engine (`makscee/games#43`, Slice 1 `#44`).
//!
//! Implements the settled Queue Clash rules from `DESIGN.md`:
//! - 5 prep slots (`Slot 0 = Front/Leftmost .. Slot 4 = Back/Rightmost`), smoothly expanding up
//!   to 7 combat slots (`MAX_COMBAT_SLOTS = 7`) so summons (`Wolf`, `Dragon`, `Skeleton`) never
//!   fizzle on a full 5-unit board.
//! - Simultaneous Front-vs-Front Queue Clash at Slot 0 (`You Slot 1` vs `Enemy Slot 1`).
//! - Extra strikes (`Strikes twice` / `3 times`) hit one-way (no second counter-damage; if strike
//!   1 kills Enemy Slot 1, strike 2 spills onto the next enemy sliding into Slot 1).
//! - 3-step turn cadence: `Start of battle` (once, `Slot 1 → 5`) → loop `Start of turn`
//!   (backline shots, summons in front of summoner, buffs/debuffs) → `Front Clash` → `Deaths &
//!   Slide` (`On death` summons spawn in dying slot, survivors slide left).
//! - Tucked `◈` Unit Auras (`SHIELD`, `THORNS` = 2 dmg back on ANY hit taken including ranged &
//!   ability hits, `HEX` = `-2` dmg min 0) and `✦` Team Auras (`ARMOR`, `VENGEANCE`).
//! - Last Team Standing (drop per-battle 10 Battle HP); escalating anti-stall fatigue after
//!   Combat Turn 12.
//! - Emits a full deterministic `Vec<CombatEvent>` trace for Slice 3 animations and Slice 4 sims.

use serde::{Deserialize, Serialize};

use crate::cards::CardColor;
use crate::core_cards::{CoreAbility, CoreToken, TeamAuraKind, UnitAuraKind, UnitAuras};

pub const PREP_SLOTS: usize = 5;
pub const MAX_COMBAT_SLOTS: usize = 7;
pub const FATIGUE_START_TURN: u32 = 12;
pub const MAX_COMBAT_TURNS: u32 = 60;
pub const THORNS_DAMAGE: i32 = 2;
pub const HEX_REDUCTION: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CombatSide {
    You,
    Enemy,
}

impl CombatSide {
    pub fn opponent(self) -> Self {
        match self {
            Self::You => Self::Enemy,
            Self::Enemy => Self::You,
        }
    }

    pub fn idx(self) -> usize {
        match self {
            Self::You => 0,
            Self::Enemy => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CombatOutcome {
    Victory,
    Defeat,
    Draw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageSource {
    MeleeStrike,
    ExtraStrike,
    RangedAbility,
    ThornsReflect,
    LifeSteal,
    EntryAoe,
    Fatigue,
}

/// Input specification for one unit entering Queue Clash combat (either a single unit, a Golden
/// unit, a Grafted unified body `A + B`, or a Level-2 True Fusion).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatUnitSpec {
    /// Run-engine instance ID (`0` for ghosts/tokens/tests) used to route permanent post-combat
    /// rewards such as Vampire's on-kill `+1 HP`.
    pub source_id: u64,
    pub card_id: String,
    pub name: String,
    pub graft_card_id: Option<String>,
    pub graft_name: Option<String>,
    pub primary: CardColor,
    pub secondary: Option<CardColor>,
    pub golden: bool,
    pub pwr: i32,
    pub hp: i32,
    pub auras: UnitAuras,
    pub abilities: Vec<CoreAbility>,
    pub is_token: bool,
    pub is_skeleton: bool,
}

impl CombatUnitSpec {
    pub fn simple(
        card_id: impl Into<String>,
        name: impl Into<String>,
        primary: CardColor,
        pwr: i32,
        hp: i32,
        abilities: Vec<CoreAbility>,
    ) -> Self {
        Self {
            source_id: 0,
            card_id: card_id.into(),
            name: name.into(),
            graft_card_id: None,
            graft_name: None,
            primary,
            secondary: None,
            golden: false,
            pwr,
            hp,
            auras: UnitAuras::ZERO,
            abilities,
            is_token: false,
            is_skeleton: false,
        }
    }
}

/// Snapshot of a unit for events, UI playback, and post-combat summaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatUnitSnapshot {
    pub uid: u64,
    pub source_id: u64,
    pub card_id: String,
    pub name: String,
    pub graft_card_id: Option<String>,
    pub graft_name: Option<String>,
    pub primary: CardColor,
    pub secondary: Option<CardColor>,
    pub golden: bool,
    pub pwr: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub auras: UnitAuras,
    pub is_token: bool,
}

/// Deterministic structured combat event trace consumed by Bevy playback & Slice 3 animations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatEvent {
    BattleStart {
        you: Vec<CombatUnitSnapshot>,
        enemy: Vec<CombatUnitSnapshot>,
    },
    TurnStart {
        turn: u32,
    },
    IdeasCopied {
        side: CombatSide,
        copier_uid: u64,
        from_name: String,
        ability_count: usize,
        inherited_auras: UnitAuras,
    },
    AuraAdded {
        side: CombatSide,
        target_uid: u64,
        aura: UnitAuraKind,
        charges: u8,
        total_charges: u8,
    },
    AuraTriggered {
        side: CombatSide,
        target_uid: u64,
        aura: UnitAuraKind,
        remaining_charges: u8,
    },
    TeamAuraTriggered {
        side: CombatSide,
        aura: TeamAuraKind,
        amount: i32,
    },
    StatBuff {
        side: CombatSide,
        target_uid: u64,
        pwr_delta: i32,
        hp_delta: i32,
        new_pwr: i32,
        new_hp: i32,
    },
    FrontClash {
        turn: u32,
        you_uid: u64,
        enemy_uid: u64,
        you_raw_dmg: i32,
        enemy_raw_dmg: i32,
    },
    ExtraStrike {
        turn: u32,
        side: CombatSide,
        attacker_uid: u64,
        target_uid: u64,
        strike_number: u8,
        raw_dmg: i32,
        spilled: bool,
    },
    AbilityShot {
        side: CombatSide,
        source_uid: u64,
        target_side: CombatSide,
        target_uid: u64,
        damage: i32,
        label: String,
    },
    Damage {
        target_side: CombatSide,
        target_uid: u64,
        source_uid: Option<u64>,
        amount: i32,
        remaining_hp: i32,
        source: DamageSource,
    },
    Heal {
        side: CombatSide,
        target_uid: u64,
        amount: i32,
        new_hp: i32,
    },
    UnitSummoned {
        side: CombatSide,
        slot: usize,
        unit: CombatUnitSnapshot,
        board_len: usize,
    },
    UnitDied {
        side: CombatSide,
        slot: usize,
        uid: u64,
        name: String,
    },
    BoardSlide {
        side: CombatSide,
        order: Vec<u64>,
    },
    NextShopGoldBonus {
        side: CombatSide,
        amount: u32,
    },
    PermanentHpGained {
        side: CombatSide,
        source_id: u64,
        amount: i32,
    },
    Fatigue {
        turn: u32,
        damage: i32,
    },
    BattleEnd {
        outcome: CombatOutcome,
        turns: u32,
    },
}

/// Complete deterministic output of a Queue Clash battle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatReport {
    pub outcome: CombatOutcome,
    pub turns: u32,
    pub events: Vec<CombatEvent>,
    pub max_slots_reached: [usize; 2],
    pub survivors: [Vec<CombatUnitSnapshot>; 2],
    pub next_shop_bonus_gold: [u32; 2],
    /// Permanent HP gains earned by living run units during battle (e.g. Vampire on-kill), as
    /// `(side, source_instance_id, bonus_hp)`.
    pub permanent_hp_gains: Vec<(CombatSide, u64, i32)>,
}

// ---------------------------------------------------------------------------
// Internal Combat Runtime
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct LiveUnit {
    uid: u64,
    source_id: u64,
    card_id: String,
    name: String,
    graft_card_id: Option<String>,
    graft_name: Option<String>,
    primary: CardColor,
    secondary: Option<CardColor>,
    golden: bool,
    pwr: i32,
    hp: i32,
    max_hp: i32,
    auras: UnitAuras,
    abilities: Vec<CoreAbility>,
    is_token: bool,
    is_skeleton: bool,
    dead: bool,
}

impl LiveUnit {
    fn from_spec(uid: u64, spec: &CombatUnitSpec) -> Self {
        let hp = spec.hp.max(1);
        Self {
            uid,
            source_id: spec.source_id,
            card_id: spec.card_id.clone(),
            name: spec.name.clone(),
            graft_card_id: spec.graft_card_id.clone(),
            graft_name: spec.graft_name.clone(),
            primary: spec.primary,
            secondary: spec.secondary,
            golden: spec.golden,
            pwr: spec.pwr.max(0),
            hp,
            max_hp: hp,
            auras: spec.auras,
            abilities: spec.abilities.clone(),
            is_token: spec.is_token,
            is_skeleton: spec.is_skeleton,
            dead: false,
        }
    }

    fn snapshot(&self) -> CombatUnitSnapshot {
        CombatUnitSnapshot {
            uid: self.uid,
            source_id: self.source_id,
            card_id: self.card_id.clone(),
            name: self.name.clone(),
            graft_card_id: self.graft_card_id.clone(),
            graft_name: self.graft_name.clone(),
            primary: self.primary,
            secondary: self.secondary,
            golden: self.golden,
            pwr: self.pwr,
            hp: self.hp,
            max_hp: self.max_hp,
            auras: self.auras,
            is_token: self.is_token,
        }
    }

    fn strike_count(&self) -> u8 {
        let extra: u8 = self
            .abilities
            .iter()
            .filter_map(|a| match a {
                CoreAbility::ExtraStrikes { extra_strikes } => Some(*extra_strikes),
                _ => None,
            })
            .fold(0u8, u8::saturating_add);
        1u8.saturating_add(extra)
    }

    fn is_alive(&self) -> bool {
        !self.dead && self.hp > 0
    }
}

struct CombatEngine {
    boards: [Vec<LiveUnit>; 2],
    next_uid: u64,
    events: Vec<CombatEvent>,
    dead_count: [u32; 2],
    max_slots_reached: [usize; 2],
    next_shop_bonus_gold: [u32; 2],
    permanent_hp_gains: Vec<(CombatSide, u64, i32)>,
}

impl CombatEngine {
    fn new(you: &[CombatUnitSpec], enemy: &[CombatUnitSpec]) -> Self {
        let mut next_uid = 1u64;
        let build = |specs: &[CombatUnitSpec], next_uid: &mut u64| -> Vec<LiveUnit> {
            specs
                .iter()
                .take(MAX_COMBAT_SLOTS)
                .map(|s| {
                    let uid = *next_uid;
                    *next_uid += 1;
                    LiveUnit::from_spec(uid, s)
                })
                .collect()
        };
        let you_board = build(you, &mut next_uid);
        let enemy_board = build(enemy, &mut next_uid);
        let max_slots = [you_board.len(), enemy_board.len()];
        let mut engine = Self {
            boards: [you_board, enemy_board],
            next_uid,
            events: Vec::new(),
            dead_count: [0, 0],
            max_slots_reached: max_slots,
            next_shop_bonus_gold: [0, 0],
            permanent_hp_gains: Vec::new(),
        };
        engine.events.push(CombatEvent::BattleStart {
            you: engine.boards[0].iter().map(LiveUnit::snapshot).collect(),
            enemy: engine.boards[1].iter().map(LiveUnit::snapshot).collect(),
        });
        engine
    }

    fn find_unit(&self, side: CombatSide, uid: u64) -> Option<usize> {
        self.boards[side.idx()].iter().position(|u| u.uid == uid)
    }

    fn find_living_front(&self, side: CombatSide) -> Option<usize> {
        self.boards[side.idx()].iter().position(LiveUnit::is_alive)
    }

    fn find_living_back(&self, side: CombatSide) -> Option<usize> {
        self.boards[side.idx()].iter().rposition(LiveUnit::is_alive)
    }

    fn team_armor_amount(&self, side: CombatSide) -> i32 {
        self.boards[side.idx()]
            .iter()
            .filter(|u| u.is_alive())
            .flat_map(|u| u.abilities.iter())
            .filter_map(|a| match a {
                CoreAbility::TeamArmor { amount } => Some(i32::from(*amount)),
                _ => None,
            })
            .sum()
    }

    fn team_vengeance_amount(&self, side: CombatSide) -> i32 {
        self.boards[side.idx()]
            .iter()
            .filter(|u| u.is_alive())
            .flat_map(|u| u.abilities.iter())
            .filter_map(|a| match a {
                CoreAbility::TeamVengeance { amount } => Some(*amount),
                _ => None,
            })
            .sum()
    }

    fn record_slot_high_water(&mut self, side: CombatSide) {
        let len = self.boards[side.idx()].len();
        if len > self.max_slots_reached[side.idx()] {
            self.max_slots_reached[side.idx()] = len;
        }
    }

    fn add_aura(&mut self, side: CombatSide, target_uid: u64, aura: UnitAuraKind, charges: u8) {
        if charges == 0 {
            return;
        }
        if let Some(idx) = self.find_unit(side, target_uid)
            && self.boards[side.idx()][idx].is_alive()
        {
            self.boards[side.idx()][idx].auras.add(aura, charges);
            let total_charges = self.boards[side.idx()][idx].auras.charges(aura);
            self.events.push(CombatEvent::AuraAdded {
                side,
                target_uid,
                aura,
                charges,
                total_charges,
            });
        }
    }

    fn buff_unit(&mut self, side: CombatSide, target_uid: u64, pwr_delta: i32, hp_delta: i32) {
        if pwr_delta == 0 && hp_delta == 0 {
            return;
        }
        if let Some(idx) = self.find_unit(side, target_uid)
            && self.boards[side.idx()][idx].is_alive()
        {
            let u = &mut self.boards[side.idx()][idx];
            u.pwr = (u.pwr + pwr_delta).max(0);
            u.hp += hp_delta;
            if hp_delta > 0 {
                u.max_hp += hp_delta;
            }
            let (new_pwr, new_hp) = (u.pwr, u.hp);
            self.events.push(CombatEvent::StatBuff {
                side,
                target_uid,
                pwr_delta,
                hp_delta,
                new_pwr,
                new_hp,
            });
        }
    }

    fn heal_unit(&mut self, side: CombatSide, target_uid: u64, amount: i32) {
        if amount <= 0 {
            return;
        }
        if let Some(idx) = self.find_unit(side, target_uid)
            && self.boards[side.idx()][idx].is_alive()
        {
            let u = &mut self.boards[side.idx()][idx];
            u.hp += amount;
            if u.hp > u.max_hp {
                u.max_hp = u.hp;
            }
            let new_hp = u.hp;
            self.events.push(CombatEvent::Heal {
                side,
                target_uid,
                amount,
                new_hp,
            });
        }
    }

    /// Consumes 1 `◈ HEX` charge if the attacker has one and returns the adjusted strike damage.
    fn compute_strike_damage_with_hex(&mut self, side: CombatSide, attacker_uid: u64) -> i32 {
        let Some(idx) = self.find_unit(side, attacker_uid) else {
            return 0;
        };
        let base = self.boards[side.idx()][idx].pwr.max(0);
        if self.boards[side.idx()][idx].auras.consume(UnitAuraKind::Hex) {
            let rem = self.boards[side.idx()][idx].auras.charges(UnitAuraKind::Hex);
            self.events.push(CombatEvent::AuraTriggered {
                side,
                target_uid: attacker_uid,
                aura: UnitAuraKind::Hex,
                remaining_charges: rem,
            });
            (base - HEX_REDUCTION).max(0)
        } else {
            base
        }
    }

    /// Delivers a hit of `raw_dmg` from optional `(attacker_side, attacker_uid)` onto
    /// `(target_side, target_uid)`, resolving `◈ SHIELD`, `✦ ARMOR`, and `◈ THORNS` (which deals
    /// 2 damage back on ANY unblocked hit taken, including ranged/ability hits).
    /// Returns the actual damage dealt (0 if blocked or zero raw).
    #[allow(clippy::too_many_arguments)]
    fn deliver_hit(
        &mut self,
        attacker: Option<(CombatSide, u64)>,
        target_side: CombatSide,
        target_uid: u64,
        raw_dmg: i32,
        source: DamageSource,
        trigger_thorns: bool,
        depth: u8,
    ) -> i32 {
        if raw_dmg <= 0 || depth > 8 {
            return 0;
        }
        let Some(t_idx) = self.find_unit(target_side, target_uid) else {
            return 0;
        };
        if self.boards[target_side.idx()][t_idx].dead {
            return 0;
        }

        // 1. Check `◈ SHIELD` (blocks next hit/strike, 1 charge)
        if self.boards[target_side.idx()][t_idx]
            .auras
            .consume(UnitAuraKind::Shield)
        {
            let remaining = self.boards[target_side.idx()][t_idx]
                .auras
                .charges(UnitAuraKind::Shield);
            self.events.push(CombatEvent::AuraTriggered {
                side: target_side,
                target_uid,
                aura: UnitAuraKind::Shield,
                remaining_charges: remaining,
            });
            self.on_shield_broken(target_side, target_uid, depth + 1);
            return 0;
        }

        // 2. Apply `✦ ARMOR` (take `amount` less damage from hits, min 1)
        let armor = self.team_armor_amount(target_side);
        let dealt = if armor > 0 {
            self.events.push(CombatEvent::TeamAuraTriggered {
                side: target_side,
                aura: TeamAuraKind::Armor,
                amount: armor,
            });
            (raw_dmg - armor).max(1)
        } else {
            raw_dmg
        };

        // 3. Apply HP loss
        let Some(t_idx) = self.find_unit(target_side, target_uid) else {
            return 0;
        };
        self.boards[target_side.idx()][t_idx].hp -= dealt;
        let remaining_hp = self.boards[target_side.idx()][t_idx].hp;
        self.events.push(CombatEvent::Damage {
            target_side,
            target_uid,
            source_uid: attacker.map(|(_, uid)| uid),
            amount: dealt,
            remaining_hp,
            source,
        });

        // 4. `◈ THORNS`: deals 2 damage back on ANY unblocked hit taken (including ranged/ability!)
        if trigger_thorns
            && let Some((atk_side, atk_uid)) = attacker
            && let Some(t_idx_now) = self.find_unit(target_side, target_uid)
            && self.boards[target_side.idx()][t_idx_now]
                .auras
                .consume(UnitAuraKind::Thorns)
        {
            let rem = self.boards[target_side.idx()][t_idx_now]
                .auras
                .charges(UnitAuraKind::Thorns);
            self.events.push(CombatEvent::AuraTriggered {
                side: target_side,
                target_uid,
                aura: UnitAuraKind::Thorns,
                remaining_charges: rem,
            });
            self.deliver_hit(
                Some((target_side, target_uid)),
                atk_side,
                atk_uid,
                THORNS_DAMAGE,
                DamageSource::ThornsReflect,
                false, // Thorns never recursively procs Thorns
                depth + 1,
            );
        }

        dealt
    }

    fn on_shield_broken(&mut self, side: CombatSide, shielded_uid: u64, depth: u8) {
        if depth > 8 {
            return;
        }
        // Own `OnMyShieldBreak` triggers (Vanguard)
        if let Some(idx) = self.find_unit(side, shielded_uid) {
            let my_pwr = self.boards[side.idx()][idx].pwr;
            let abilities = self.boards[side.idx()][idx].abilities.clone();
            for ab in abilities {
                if let CoreAbility::OnMyShieldBreakDealMyPwr { multiplier } = ab {
                    let dmg = my_pwr.saturating_mul(multiplier);
                    if let Some(ef_idx) = self.find_living_front(side.opponent()) {
                        let target_uid = self.boards[side.opponent().idx()][ef_idx].uid;
                        self.events.push(CombatEvent::AbilityShot {
                            side,
                            source_uid: shielded_uid,
                            target_side: side.opponent(),
                            target_uid,
                            damage: dmg,
                            label: "Vanguard Riposte".into(),
                        });
                        self.deliver_hit(
                            Some((side, shielded_uid)),
                            side.opponent(),
                            target_uid,
                            dmg,
                            DamageSource::RangedAbility,
                            true,
                            depth + 1,
                        );
                    }
                }
            }
        }

        // Friendly `OnFriendlyShieldBreak` triggers while owner lives (Paladin, Soulwarden)
        let actors: Vec<(u64, Vec<CoreAbility>)> = self.boards[side.idx()]
            .iter()
            .filter(|u| u.is_alive())
            .map(|u| (u.uid, u.abilities.clone()))
            .collect();
        for (actor_uid, abilities) in actors {
            for ab in abilities {
                match ab {
                    CoreAbility::OnFriendlyShieldBreakBuffFront { pwr, hp } => {
                        if let Some(f_idx) = self.find_living_front(side) {
                            let f_uid = self.boards[side.idx()][f_idx].uid;
                            self.buff_unit(side, f_uid, pwr, hp);
                        }
                    }
                    CoreAbility::OnFriendlyShieldBreakStealAndBuffFront { steal_hp, pwr, hp } => {
                        if let Some(ef_idx) = self.find_living_front(side.opponent()) {
                            let ef_uid = self.boards[side.opponent().idx()][ef_idx].uid;
                            let dealt = self.deliver_hit(
                                Some((side, actor_uid)),
                                side.opponent(),
                                ef_uid,
                                steal_hp,
                                DamageSource::LifeSteal,
                                true,
                                depth + 1,
                            );
                            if dealt > 0 {
                                self.heal_unit(side, actor_uid, dealt);
                            }
                        }
                        if let Some(f_idx) = self.find_living_front(side) {
                            let f_uid = self.boards[side.idx()][f_idx].uid;
                            self.buff_unit(side, f_uid, pwr, hp);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn summon_token(
        &mut self,
        side: CombatSide,
        insert_idx: usize,
        token: CoreToken,
        pwr: i32,
        hp: i32,
        extra_strikes: u8,
        copied_abilities: Vec<CoreAbility>,
    ) -> Option<u64> {
        let living_or_pending = self.boards[side.idx()]
            .iter()
            .filter(|u| !u.dead)
            .count();
        if living_or_pending >= MAX_COMBAT_SLOTS {
            return None;
        }
        let uid = self.next_uid;
        self.next_uid += 1;
        let mut abilities = copied_abilities;
        if extra_strikes > 0 {
            abilities.push(CoreAbility::ExtraStrikes { extra_strikes });
        }
        let unit = LiveUnit {
            uid,
            source_id: 0,
            card_id: token.recipe_id().to_string(),
            name: token.name().to_string(),
            graft_card_id: None,
            graft_name: None,
            primary: token.color(),
            secondary: None,
            golden: false,
            pwr: pwr.max(0),
            hp: hp.max(1),
            max_hp: hp.max(1),
            auras: UnitAuras::ZERO,
            abilities,
            is_token: true,
            is_skeleton: token == CoreToken::Skeleton,
            dead: false,
        };
        let snap = unit.snapshot();
        let clamped = insert_idx.min(self.boards[side.idx()].len());
        self.boards[side.idx()].insert(clamped, unit);
        self.record_slot_high_water(side);
        let board_len = self.boards[side.idx()].iter().filter(|u| !u.dead).count();
        self.events.push(CombatEvent::UnitSummoned {
            side,
            slot: clamped,
            unit: snap,
            board_len,
        });
        Some(uid)
    }

    fn copyable_abilities(abilities: &[CoreAbility]) -> Vec<CoreAbility> {
        abilities
            .iter()
            .filter(|a| {
                !matches!(
                    a,
                    CoreAbility::StartOfBattleCopyEnemyFront
                        | CoreAbility::StartOfBattleCopyAllyAhead
                )
            })
            .cloned()
            .collect()
    }

    /// Start of battle (`Slot 0 → N-1`):
    /// Sub-phase 0: copy ideas (`Mimic`, `Battle Mage`);
    /// Sub-phase 1: shields, hex, buffs, Cultist sacrifice.
    fn run_start_of_battle(&mut self) {
        // Sub-phase 0: copy ideas before other Start of battle effects fire
        for side in [CombatSide::You, CombatSide::Enemy] {
            let actors: Vec<u64> = self.boards[side.idx()].iter().map(|u| u.uid).collect();
            for uid in actors {
                let Some(idx) = self.find_unit(side, uid) else {
                    continue;
                };
                let abilities = self.boards[side.idx()][idx].abilities.clone();
                for ab in abilities {
                    match ab {
                        CoreAbility::StartOfBattleCopyEnemyFront => {
                            if let Some(ef_idx) = self.find_living_front(side.opponent()) {
                                let ef = &self.boards[side.opponent().idx()][ef_idx];
                                let from_name = ef.name.clone();
                                let copied = Self::copyable_abilities(&ef.abilities);
                                let count = copied.len();
                                if count > 0 {
                                    self.boards[side.idx()][idx].abilities.extend(copied);
                                    self.events.push(CombatEvent::IdeasCopied {
                                        side,
                                        copier_uid: uid,
                                        from_name,
                                        ability_count: count,
                                        inherited_auras: UnitAuras::ZERO,
                                    });
                                }
                            }
                        }
                        CoreAbility::StartOfBattleCopyAllyAhead => {
                            if idx > 0 && self.boards[side.idx()][idx - 1].is_alive() {
                                let ahead = &self.boards[side.idx()][idx - 1];
                                let from_name = ahead.name.clone();
                                let copied = Self::copyable_abilities(&ahead.abilities);
                                let count = copied.len();
                                if count > 0 {
                                    self.boards[side.idx()][idx].abilities.extend(copied);
                                    self.events.push(CombatEvent::IdeasCopied {
                                        side,
                                        copier_uid: uid,
                                        from_name,
                                        ability_count: count,
                                        inherited_auras: UnitAuras::ZERO,
                                    });
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        // Sub-phase 1: remaining Start of battle triggers (Slot 1 → 5)
        for side in [CombatSide::You, CombatSide::Enemy] {
            let actors: Vec<u64> = self.boards[side.idx()].iter().map(|u| u.uid).collect();
            for uid in actors {
                let Some(idx) = self.find_unit(side, uid) else {
                    continue;
                };
                if !self.boards[side.idx()][idx].is_alive() {
                    continue;
                }
                let abilities = self.boards[side.idx()][idx].abilities.clone();
                for ab in abilities {
                    match ab {
                        CoreAbility::StartOfBattleSelfAura { aura, charges } => {
                            self.add_aura(side, uid, aura, charges);
                        }
                        CoreAbility::StartOfBattleEnemyFrontAura { aura, charges } => {
                            if let Some(ef_idx) = self.find_living_front(side.opponent()) {
                                let ef_uid = self.boards[side.opponent().idx()][ef_idx].uid;
                                self.add_aura(side.opponent(), ef_uid, aura, charges);
                            }
                        }
                        CoreAbility::StartOfBattleBuffAllAllies { pwr, hp } => {
                            let ally_uids: Vec<u64> = self.boards[side.idx()]
                                .iter()
                                .filter(|u| u.is_alive())
                                .map(|u| u.uid)
                                .collect();
                            for auid in ally_uids {
                                self.buff_unit(side, auid, pwr, hp);
                            }
                        }
                        CoreAbility::StartOfBattleSacrificeBuffAllies {
                            pwr,
                            hp,
                            next_shop_gold,
                        } => {
                            // Destroy myself
                            if let Some(cur) = self.find_unit(side, uid) {
                                self.boards[side.idx()][cur].hp = 0;
                            }
                            let ally_uids: Vec<u64> = self.boards[side.idx()]
                                .iter()
                                .filter(|u| u.uid != uid && u.is_alive())
                                .map(|u| u.uid)
                                .collect();
                            for auid in ally_uids {
                                self.buff_unit(side, auid, pwr, hp);
                            }
                            if next_shop_gold > 0 {
                                self.next_shop_bonus_gold[side.idx()] =
                                    self.next_shop_bonus_gold[side.idx()]
                                        .saturating_add(next_shop_gold);
                                self.events.push(CombatEvent::NextShopGoldBonus {
                                    side,
                                    amount: next_shop_gold,
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        self.resolve_deaths_and_slide();
    }

    /// `Start of turn` (`Slot 0 → N-1`): backline ranged shots, summons (in front of summoner up
    /// to 7 slots), and buffs/debuffs.
    fn run_start_of_turn(&mut self) {
        let actor_uids: [Vec<u64>; 2] = [
            self.boards[0]
                .iter()
                .filter(|u| u.is_alive())
                .map(|u| u.uid)
                .collect(),
            self.boards[1]
                .iter()
                .filter(|u| u.is_alive())
                .map(|u| u.uid)
                .collect(),
        ];

        for side in [CombatSide::You, CombatSide::Enemy] {
            for uid in &actor_uids[side.idx()] {
                let Some(idx) = self.find_unit(side, *uid) else {
                    continue;
                };
                if !self.boards[side.idx()][idx].is_alive() {
                    continue;
                }
                let abilities = self.boards[side.idx()][idx].abilities.clone();
                let source_name = self.boards[side.idx()][idx].name.clone();
                for ab in abilities {
                    // Actor may have died to Thorns from an earlier ability on the same body
                    let Some(cur_idx) = self.find_unit(side, *uid) else {
                        break;
                    };
                    if !self.boards[side.idx()][cur_idx].is_alive() {
                        break;
                    }
                    match ab {
                        CoreAbility::StartOfTurnDamageEnemyFront { damage } => {
                            if let Some(ef_idx) = self.find_living_front(side.opponent()) {
                                let ef_uid = self.boards[side.opponent().idx()][ef_idx].uid;
                                self.events.push(CombatEvent::AbilityShot {
                                    side,
                                    source_uid: *uid,
                                    target_side: side.opponent(),
                                    target_uid: ef_uid,
                                    damage,
                                    label: format!("{source_name} Shot"),
                                });
                                self.deliver_hit(
                                    Some((side, *uid)),
                                    side.opponent(),
                                    ef_uid,
                                    damage,
                                    DamageSource::RangedAbility,
                                    true,
                                    0,
                                );
                            }
                        }
                        CoreAbility::StartOfTurnEnemyFrontAura { aura, charges } => {
                            if let Some(ef_idx) = self.find_living_front(side.opponent()) {
                                let ef_uid = self.boards[side.opponent().idx()][ef_idx].uid;
                                self.add_aura(side.opponent(), ef_uid, aura, charges);
                            }
                        }
                        CoreAbility::StartOfTurnSummonInFront {
                            token,
                            pwr,
                            hp,
                            extra_strikes,
                        } => {
                            // Spawn directly in front of the summoner (`cur_idx`), expanding up to 7 slots!
                            self.summon_token(
                                side,
                                cur_idx,
                                token,
                                pwr,
                                hp,
                                extra_strikes,
                                Vec::new(),
                            );
                        }
                        _ => {}
                    }
                }
            }
        }

        self.resolve_deaths_and_slide();
    }

    fn fire_ally_ahead_pre_strike_buff(&mut self, side: CombatSide, front_uid: u64) {
        if self.boards[side.idx()].len() < 2 {
            return;
        }
        if self.boards[side.idx()][0].uid != front_uid || !self.boards[side.idx()][1].is_alive() {
            return;
        }
        let abilities = self.boards[side.idx()][1].abilities.clone();
        for ab in abilities {
            if let CoreAbility::WhenAllyAheadStrikesBuffPwr { pwr } = ab {
                self.buff_unit(side, front_uid, pwr, 0);
            }
        }
    }

    fn fire_ally_ahead_strike_shots(&mut self, side: CombatSide, front_uid: u64) {
        if self.boards[side.idx()].len() < 2 {
            return;
        }
        if self.boards[side.idx()][0].uid != front_uid || !self.boards[side.idx()][1].is_alive() {
            return;
        }
        let helper_uid = self.boards[side.idx()][1].uid;
        let abilities = self.boards[side.idx()][1].abilities.clone();
        for ab in abilities {
            if let CoreAbility::WhenAllyAheadStrikesDamageEnemyFront { damage } = ab
                && let Some(ef_idx) = self.find_living_front(side.opponent())
            {
                let ef_uid = self.boards[side.opponent().idx()][ef_idx].uid;
                self.events.push(CombatEvent::AbilityShot {
                    side,
                    source_uid: helper_uid,
                    target_side: side.opponent(),
                    target_uid: ef_uid,
                    damage,
                    label: "Battle Mage Bolt".into(),
                });
                self.deliver_hit(
                    Some((side, helper_uid)),
                    side.opponent(),
                    ef_uid,
                    damage,
                    DamageSource::RangedAbility,
                    true,
                    0,
                );
            }
        }
    }

    fn fire_on_strike_abilities(
        &mut self,
        side: CombatSide,
        attacker_uid: u64,
        target_uid: u64,
    ) -> i32 {
        let Some(idx) = self.find_unit(side, attacker_uid) else {
            return 0;
        };
        let abilities = self.boards[side.idx()][idx].abilities.clone();
        let mut perm_hp_on_kill_total = 0i32;

        for ab in abilities {
            match ab {
                CoreAbility::OnStrikeDamageEnemyBack { damage } => {
                    if let Some(eb_idx) = self.find_living_back(side.opponent()) {
                        let eb_uid = self.boards[side.opponent().idx()][eb_idx].uid;
                        self.events.push(CombatEvent::AbilityShot {
                            side,
                            source_uid: attacker_uid,
                            target_side: side.opponent(),
                            target_uid: eb_uid,
                            damage,
                            label: "Berserker Cleave".into(),
                        });
                        self.deliver_hit(
                            Some((side, attacker_uid)),
                            side.opponent(),
                            eb_uid,
                            damage,
                            DamageSource::RangedAbility,
                            true,
                            0,
                        );
                    }
                }
                CoreAbility::OnStrikeDamageEnemyBackPerDeadAlly { per_dead_ally } => {
                    let dmg = per_dead_ally.saturating_mul(self.dead_count[side.idx()] as i32);
                    if dmg > 0
                        && let Some(eb_idx) = self.find_living_back(side.opponent())
                    {
                        let eb_uid = self.boards[side.opponent().idx()][eb_idx].uid;
                        self.events.push(CombatEvent::AbilityShot {
                            side,
                            source_uid: attacker_uid,
                            target_side: side.opponent(),
                            target_uid: eb_uid,
                            damage: dmg,
                            label: "Doombringer Wrath".into(),
                        });
                        self.deliver_hit(
                            Some((side, attacker_uid)),
                            side.opponent(),
                            eb_uid,
                            dmg,
                            DamageSource::RangedAbility,
                            true,
                            0,
                        );
                    }
                }
                CoreAbility::OnStrikeStealHp {
                    steal_hp,
                    perm_hp_on_kill,
                } => {
                    let dealt = self.deliver_hit(
                        Some((side, attacker_uid)),
                        side.opponent(),
                        target_uid,
                        steal_hp,
                        DamageSource::LifeSteal,
                        true,
                        0,
                    );
                    if dealt > 0 {
                        self.heal_unit(side, attacker_uid, dealt);
                    }
                    perm_hp_on_kill_total += perm_hp_on_kill;
                }
                _ => {}
            }
        }
        perm_hp_on_kill_total
    }

    fn record_vampire_kill_if_dead(
        &mut self,
        attacker_side: CombatSide,
        attacker_uid: u64,
        target_side: CombatSide,
        target_uid: u64,
        perm_hp_on_kill: i32,
    ) {
        if perm_hp_on_kill <= 0 {
            return;
        }
        let target_died = self
            .find_unit(target_side, target_uid)
            .is_none_or(|i| self.boards[target_side.idx()][i].hp <= 0);
        if target_died
            && let Some(a_idx) = self.find_unit(attacker_side, attacker_uid)
        {
            let source_id = self.boards[attacker_side.idx()][a_idx].source_id;
            if source_id != 0 {
                self.permanent_hp_gains
                    .push((attacker_side, source_id, perm_hp_on_kill));
                self.events.push(CombatEvent::PermanentHpGained {
                    side: attacker_side,
                    source_id,
                    amount: perm_hp_on_kill,
                });
            }
        }
    }

    /// Simultaneous Front-vs-Front Queue Clash at Slot 0, followed by one-way extra strikes
    /// (`Strikes twice` / `3 times`) that spill onto the next enemy sliding into Slot 0.
    fn run_front_clash(&mut self, turn: u32) {
        if self.boards[0].is_empty() || self.boards[1].is_empty() {
            return;
        }
        let you_uid = self.boards[0][0].uid;
        let enemy_uid = self.boards[1][0].uid;
        let you_strikes = self.boards[0][0].strike_count();
        let enemy_strikes = self.boards[1][0].strike_count();

        // Pre-strike ally-ahead buffs (Bannerman at Slot 1)
        self.fire_ally_ahead_pre_strike_buff(CombatSide::You, you_uid);
        self.fire_ally_ahead_pre_strike_buff(CombatSide::Enemy, enemy_uid);

        // Simultaneous Strike 1: compute both damages BEFORE applying HP loss
        let you_raw = self.compute_strike_damage_with_hex(CombatSide::You, you_uid);
        let enemy_raw = self.compute_strike_damage_with_hex(CombatSide::Enemy, enemy_uid);

        self.events.push(CombatEvent::FrontClash {
            turn,
            you_uid,
            enemy_uid,
            you_raw_dmg: you_raw,
            enemy_raw_dmg: enemy_raw,
        });

        self.deliver_hit(
            Some((CombatSide::You, you_uid)),
            CombatSide::Enemy,
            enemy_uid,
            you_raw,
            DamageSource::MeleeStrike,
            true,
            0,
        );
        self.deliver_hit(
            Some((CombatSide::Enemy, enemy_uid)),
            CombatSide::You,
            you_uid,
            enemy_raw,
            DamageSource::MeleeStrike,
            true,
            0,
        );

        // Ally-ahead strike follow-ups (Battle Mage) & On-strike abilities (Berserker, Vampire, Doombringer)
        self.fire_ally_ahead_strike_shots(CombatSide::You, you_uid);
        self.fire_ally_ahead_strike_shots(CombatSide::Enemy, enemy_uid);

        let you_vamp = self.fire_on_strike_abilities(CombatSide::You, you_uid, enemy_uid);
        let enemy_vamp = self.fire_on_strike_abilities(CombatSide::Enemy, enemy_uid, you_uid);

        self.record_vampire_kill_if_dead(
            CombatSide::You,
            you_uid,
            CombatSide::Enemy,
            enemy_uid,
            you_vamp,
        );
        self.record_vampire_kill_if_dead(
            CombatSide::Enemy,
            enemy_uid,
            CombatSide::You,
            you_uid,
            enemy_vamp,
        );

        self.resolve_deaths_and_slide();

        // Extra strikes (`Strikes twice` / `3 times`): ONE-WAY, spilling to next unit sliding into Slot 0!
        self.run_extra_strikes(turn, CombatSide::You, you_uid, enemy_uid, you_strikes);
        self.run_extra_strikes(turn, CombatSide::Enemy, enemy_uid, you_uid, enemy_strikes);
    }

    fn run_extra_strikes(
        &mut self,
        turn: u32,
        side: CombatSide,
        attacker_uid: u64,
        original_target_uid: u64,
        total_strikes: u8,
    ) {
        if total_strikes <= 1 {
            return;
        }
        for strike_num in 2..=total_strikes {
            // Attacker must still be alive at Slot 0, and opponent must have a living Slot 0
            if self.boards[side.idx()]
                .first()
                .is_none_or(|u| u.uid != attacker_uid || !u.is_alive())
            {
                break;
            }
            let Some(target_uid) = self.boards[side.opponent().idx()]
                .first()
                .filter(|u| u.is_alive())
                .map(|u| u.uid)
            else {
                break;
            };

            self.fire_ally_ahead_pre_strike_buff(side, attacker_uid);
            let raw = self.compute_strike_damage_with_hex(side, attacker_uid);
            let spilled = target_uid != original_target_uid;

            self.events.push(CombatEvent::ExtraStrike {
                turn,
                side,
                attacker_uid,
                target_uid,
                strike_number: strike_num,
                raw_dmg: raw,
                spilled,
            });

            // One-way hit: defender does NOT counter-strike (though Shield/Armor/Thorns apply!)
            self.deliver_hit(
                Some((side, attacker_uid)),
                side.opponent(),
                target_uid,
                raw,
                DamageSource::ExtraStrike,
                true,
                0,
            );
            self.fire_ally_ahead_strike_shots(side, attacker_uid);
            let vamp = self.fire_on_strike_abilities(side, attacker_uid, target_uid);
            self.record_vampire_kill_if_dead(side, attacker_uid, side.opponent(), target_uid, vamp);

            self.resolve_deaths_and_slide();
        }
    }

    /// Resolves all units at `hp <= 0`:
    /// - `On death` summons spawn into the dying unit's slot (up to 7 combat slots) + optional entry AoE
    /// - `When ally ahead dies` (`Apprentice`) inherits ideas & `◈` Auras
    /// - `When non-Skeleton ally dies` (`Necromancer`) summons Skeleton in its place
    /// - `✦ VENGEANCE` buffs living allies `+amount PWR`
    /// - `When enemy dies` (`Lich`) summons Skeleton in front of Lich with dead enemy's ideas
    /// - Dead units clear and survivors slide left into Slot 0.
    fn resolve_deaths_and_slide(&mut self) {
        for _pass in 0..16 {
            let mut died_list: Vec<(CombatSide, usize, u64)> = Vec::new();
            for side in [CombatSide::You, CombatSide::Enemy] {
                for (slot, u) in self.boards[side.idx()].iter_mut().enumerate() {
                    if !u.dead && u.hp <= 0 {
                        u.dead = true;
                        died_list.push((side, slot, u.uid));
                    }
                }
            }
            if died_list.is_empty() {
                break;
            }

            // Collect per-death metadata & emit UnitDied events
            #[derive(Clone)]
            struct DeathRecord {
                side: CombatSide,
                uid: u64,
                name: String,
                is_skeleton: bool,
                auras: UnitAuras,
                abilities: Vec<CoreAbility>,
            }

            let mut records = Vec::with_capacity(died_list.len());
            for (side, slot, uid) in died_list {
                self.dead_count[side.idx()] += 1;
                let u = &self.boards[side.idx()][slot];
                let rec = DeathRecord {
                    side,
                    uid,
                    name: u.name.clone(),
                    is_skeleton: u.is_skeleton,
                    auras: u.auras,
                    abilities: u.abilities.clone(),
                };
                self.events.push(CombatEvent::UnitDied {
                    side,
                    slot,
                    uid,
                    name: rec.name.clone(),
                });
                records.push(rec);
            }

            // Track AoE entry damage to apply after summons spawn
            let mut pending_entry_aoe: Vec<(CombatSide, u64, i32)> = Vec::new();
            // Track Necromancer / OnDeath summons to insert at dying slot before dead removal
            let mut pending_slot_summons: Vec<(
                CombatSide,
                u64, // anchor dying uid
                CoreToken,
                i32,
                i32,
                i32, // entry_aoe
            )> = Vec::new();
            // Track Lich summons (in front of Lich with enemy's ideas)
            let mut pending_lich_summons: Vec<(CombatSide, u64, i32, i32, Vec<CoreAbility>)> =
                Vec::new();

            for rec in &records {
                let side = rec.side;

                // 1. Apprentice immediately behind dying unit inherits ideas & ◈ Auras
                if let Some(cur_slot) = self.find_unit(side, rec.uid) {
                    let behind_idx = cur_slot + 1;
                    if behind_idx < self.boards[side.idx()].len()
                        && self.boards[side.idx()][behind_idx].is_alive()
                    {
                        let has_inherit = self.boards[side.idx()][behind_idx]
                            .abilities
                            .iter()
                            .any(|a| matches!(a, CoreAbility::WhenAllyAheadDiesInherit));
                        if has_inherit {
                            let inherited = Self::copyable_abilities(&rec.abilities);
                            let count = inherited.len();
                            let inheritor_uid = self.boards[side.idx()][behind_idx].uid;
                            self.boards[side.idx()][behind_idx]
                                .abilities
                                .extend(inherited);
                            self.boards[side.idx()][behind_idx]
                                .auras
                                .merge_from(&rec.auras);
                            if count > 0 || rec.auras.has_any() {
                                self.events.push(CombatEvent::IdeasCopied {
                                    side,
                                    copier_uid: inheritor_uid,
                                    from_name: rec.name.clone(),
                                    ability_count: count,
                                    inherited_auras: rec.auras,
                                });
                            }
                        }
                    }
                }

                // 2. Own OnDeath summons (Dragon Egg, Plague Drake)
                for ab in &rec.abilities {
                    if let CoreAbility::OnDeathSummonHere {
                        token,
                        pwr,
                        hp,
                        entry_aoe,
                    } = *ab
                    {
                        pending_slot_summons.push((side, rec.uid, token, pwr, hp, entry_aoe));
                    }
                }

                // 3. Necromancer (When a non-Skeleton ally dies: summon Skeleton in its place)
                if !rec.is_skeleton {
                    let necro_summons: Vec<(i32, i32)> = self.boards[side.idx()]
                        .iter()
                        .filter(|u| u.is_alive())
                        .flat_map(|u| u.abilities.iter())
                        .filter_map(|a| match *a {
                            CoreAbility::WhenNonSkeletonAllyDiesSummonHere { pwr, hp } => {
                                Some((pwr, hp))
                            }
                            _ => None,
                        })
                        .collect();
                    for (pwr, hp) in necro_summons {
                        pending_slot_summons.push((side, rec.uid, CoreToken::Skeleton, pwr, hp, 0));
                    }
                }

                // 4. `✦ VENGEANCE` (when an ally dies, living allies gain +amount PWR)
                let veng = self.team_vengeance_amount(side);
                if veng > 0 {
                    self.events.push(CombatEvent::TeamAuraTriggered {
                        side,
                        aura: TeamAuraKind::Vengeance,
                        amount: veng,
                    });
                    let living: Vec<u64> = self.boards[side.idx()]
                        .iter()
                        .filter(|u| u.is_alive())
                        .map(|u| u.uid)
                        .collect();
                    for luid in living {
                        self.buff_unit(side, luid, veng, 0);
                    }
                }

                // 5. Lich on enemy side (When an enemy dies: summon Skeleton in front of me with enemy's ideas)
                let opp = side.opponent();
                let liches: Vec<(u64, i32, i32)> = self.boards[opp.idx()]
                    .iter()
                    .filter(|u| u.is_alive())
                    .flat_map(|u| {
                        let luid = u.uid;
                        u.abilities.iter().filter_map(move |a| match *a {
                            CoreAbility::WhenEnemyDiesSummonWithIdeas { pwr, hp } => {
                                Some((luid, pwr, hp))
                            }
                            _ => None,
                        })
                    })
                    .collect();
                let dead_enemy_ideas = Self::copyable_abilities(&rec.abilities);
                for (luid, pwr, hp) in liches {
                    pending_lich_summons.push((opp, luid, pwr, hp, dead_enemy_ideas.clone()));
                }
            }

            // Spawn OnDeath & Necromancer tokens into the dying unit's slot BEFORE removing dead units
            for (side, anchor_uid, token, pwr, hp, entry_aoe) in pending_slot_summons {
                let insert_at = self
                    .find_unit(side, anchor_uid)
                    .unwrap_or(self.boards[side.idx()].len());
                if let Some(new_uid) =
                    self.summon_token(side, insert_at, token, pwr, hp, 0, Vec::new())
                    && entry_aoe > 0
                {
                    pending_entry_aoe.push((side, new_uid, entry_aoe));
                }
            }

            // Spawn Lich tokens directly in front of each Lich
            for (side, lich_uid, pwr, hp, ideas) in pending_lich_summons {
                if let Some(l_idx) = self.find_unit(side, lich_uid) {
                    self.summon_token(side, l_idx, CoreToken::Skeleton, pwr, hp, 0, ideas);
                }
            }

            // Remove dead units and compact survivors left into Slot 0
            for side in [CombatSide::You, CombatSide::Enemy] {
                let before: Vec<u64> = self.boards[side.idx()].iter().map(|u| u.uid).collect();
                self.boards[side.idx()].retain(|u| !u.dead);
                let after: Vec<u64> = self.boards[side.idx()].iter().map(|u| u.uid).collect();
                if before != after {
                    self.events.push(CombatEvent::BoardSlide {
                        side,
                        order: after,
                    });
                }
            }

            // Apply Plague Drake entry AoE to all living enemies
            for (side, source_uid, aoe) in pending_entry_aoe {
                let enemy_uids: Vec<u64> = self.boards[side.opponent().idx()]
                    .iter()
                    .filter(|u| u.is_alive())
                    .map(|u| u.uid)
                    .collect();
                for euid in enemy_uids {
                    self.events.push(CombatEvent::AbilityShot {
                        side,
                        source_uid,
                        target_side: side.opponent(),
                        target_uid: euid,
                        damage: aoe,
                        label: "Plague Breath".into(),
                    });
                    self.deliver_hit(
                        Some((side, source_uid)),
                        side.opponent(),
                        euid,
                        aoe,
                        DamageSource::EntryAoe,
                        true,
                        0,
                    );
                }
            }
        }
    }

    fn apply_fatigue(&mut self, turn: u32, damage: i32) {
        self.events.push(CombatEvent::Fatigue { turn, damage });
        for side in [CombatSide::You, CombatSide::Enemy] {
            for u in &mut self.boards[side.idx()] {
                if u.is_alive() {
                    u.hp -= damage;
                    let remaining_hp = u.hp;
                    let target_uid = u.uid;
                    self.events.push(CombatEvent::Damage {
                        target_side: side,
                        target_uid,
                        source_uid: None,
                        amount: damage,
                        remaining_hp,
                        source: DamageSource::Fatigue,
                    });
                }
            }
        }
        self.resolve_deaths_and_slide();
    }

    fn check_outcome(&self) -> Option<CombatOutcome> {
        let you_alive = self.boards[0].iter().any(LiveUnit::is_alive);
        let enemy_alive = self.boards[1].iter().any(LiveUnit::is_alive);
        match (you_alive, enemy_alive) {
            (true, true) => None,
            (true, false) => Some(CombatOutcome::Victory),
            (false, true) => Some(CombatOutcome::Defeat),
            (false, false) => Some(CombatOutcome::Draw),
        }
    }

    fn run(mut self) -> CombatReport {
        self.run_start_of_battle();
        let mut turns = 0u32;

        if let Some(outcome) = self.check_outcome() {
            return self.finish(outcome, turns);
        }

        for turn in 1..=MAX_COMBAT_TURNS {
            turns = turn;
            self.events.push(CombatEvent::TurnStart { turn });

            // Step 1: Start of turn (Slot 1 → N)
            self.run_start_of_turn();
            if let Some(outcome) = self.check_outcome() {
                return self.finish(outcome, turns);
            }

            // Step 2: Simultaneous Front Clash at Slot 1 + one-way extra strikes + Deaths & Slide
            self.run_front_clash(turn);
            if let Some(outcome) = self.check_outcome() {
                return self.finish(outcome, turns);
            }

            // Step 3: Escalating anti-stall fatigue after Combat Turn 12
            if turn >= FATIGUE_START_TURN {
                let fatigue = (turn - FATIGUE_START_TURN + 1) as i32;
                self.apply_fatigue(turn, fatigue);
                if let Some(outcome) = self.check_outcome() {
                    return self.finish(outcome, turns);
                }
            }
        }

        let outcome = self.check_outcome().unwrap_or(CombatOutcome::Draw);
        self.finish(outcome, turns)
    }

    fn finish(mut self, outcome: CombatOutcome, turns: u32) -> CombatReport {
        self.events.push(CombatEvent::BattleEnd { outcome, turns });
        let survivors = [
            self.boards[0].iter().map(LiveUnit::snapshot).collect(),
            self.boards[1].iter().map(LiveUnit::snapshot).collect(),
        ];
        CombatReport {
            outcome,
            turns,
            events: self.events,
            max_slots_reached: self.max_slots_reached,
            survivors,
            next_shop_bonus_gold: self.next_shop_bonus_gold,
            permanent_hp_gains: self.permanent_hp_gains,
        }
    }
}

/// Runs a deterministic Queue Clash battle to completion (Last Team Standing).
pub fn fight_queue_clash(you: &[CombatUnitSpec], enemy: &[CombatUnitSpec]) -> CombatReport {
    CombatEngine::new(you, enemy).run()
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_cards::CoreCatalog;

    fn spec_from(cat: &CoreCatalog, id: &str) -> CombatUnitSpec {
        let def = cat.card(id).unwrap_or_else(|| panic!("missing card {id}"));
        CombatUnitSpec {
            source_id: 0,
            card_id: def.id.clone(),
            name: def.name.clone(),
            graft_card_id: None,
            graft_name: None,
            primary: def.primary,
            secondary: def.secondary,
            golden: false,
            pwr: def.base_pwr,
            hp: def.base_hp,
            auras: UnitAuras::ZERO,
            abilities: def.combat_abilities.clone(),
            is_token: false,
            is_skeleton: false,
        }
    }

    #[test]
    fn simultaneous_front_clash_and_draw() {
        let a = CombatUnitSpec::simple("a", "A", CardColor::Solar, 3, 3, vec![]);
        let b = CombatUnitSpec::simple("b", "B", CardColor::Crimson, 3, 3, vec![]);
        let rep = fight_queue_clash(&[a], &[b]);
        assert_eq!(rep.outcome, CombatOutcome::Draw);
        assert_eq!(rep.turns, 1);
        assert!(rep.survivors[0].is_empty() && rep.survivors[1].is_empty());
    }

    #[test]
    fn extra_strike_hits_one_way_and_spills_onto_next_enemy() {
        let cat = CoreCatalog::starter();
        let dw = spec_from(&cat, "dual_wielder"); // 2/2, Strikes twice
        let e1 = CombatUnitSpec::simple("e1", "Goblin 1", CardColor::Crimson, 1, 2, vec![]);
        let e2 = CombatUnitSpec::simple("e2", "Goblin 2", CardColor::Crimson, 1, 2, vec![]);
        // Turn 1:
        //   Strike 1 (simultaneous): DW (2/2) deals 2 -> e1 dies! e1 deals 1 -> DW at 2/1.
        //   e2 slides into Slot 0.
        //   Strike 2 (one-way spill): DW deals 2 -> e2 dies! DW takes NO counter-damage -> wins at 2/1!
        let rep = fight_queue_clash(&[dw], &[e1, e2]);
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert_eq!(rep.turns, 1);
        assert_eq!(rep.survivors[0].len(), 1);
        assert_eq!(rep.survivors[0][0].hp, 1);
        assert!(rep.events.iter().any(|e| matches!(
            e,
            CombatEvent::ExtraStrike {
                side: CombatSide::You,
                strike_number: 2,
                spilled: true,
                ..
            }
        )));
    }

    #[test]
    fn summons_expand_full_5_slot_board_to_7_combat_slots() {
        let cat = CoreCatalog::starter();
        let tank = || CombatUnitSpec::simple("t", "Tank", CardColor::Solar, 2, 12, vec![]);
        let bm = spec_from(&cat, "beastmaster"); // Start of turn: summon 2/1 Wolf in front of me
        let you = vec![tank(), tank(), tank(), tank(), bm];
        let enemy = vec![CombatUnitSpec::simple(
            "e",
            "Dummy",
            CardColor::Cobalt,
            0,
            10,
            vec![],
        )];
        let rep = fight_queue_clash(&you, &enemy);
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert_eq!(
            rep.max_slots_reached[0], MAX_COMBAT_SLOTS,
            "full 5-unit board must smoothly expand to 7 combat slots for Beastmaster summons"
        );
    }

    #[test]
    fn thorns_deals_2_damage_back_on_ranged_archer_shot() {
        let cat = CoreCatalog::starter();
        let archer = spec_from(&cat, "archer"); // 2/2, Start of turn: deal 1 to enemy front
        let mut target = CombatUnitSpec::simple("t", "Thorny", CardColor::Emerald, 0, 5, vec![]);
        target.auras.add(UnitAuraKind::Thorns, 1);
        // Turn 1 Start of turn: Archer shoots target for 1 -> Thorns deals 2 back -> Archer (2/2) dies!
        let rep = fight_queue_clash(&[archer], &[target]);
        assert_eq!(rep.outcome, CombatOutcome::Defeat);
        assert_eq!(rep.survivors[1][0].hp, 4);
        assert!(rep.events.iter().any(|e| matches!(
            e,
            CombatEvent::Damage {
                target_side: CombatSide::You,
                amount: 2,
                source: DamageSource::ThornsReflect,
                ..
            }
        )));
    }

    #[test]
    fn shield_blocks_hit_hex_reduces_damage_armor_and_vengeance_work() {
        let cat = CoreCatalog::starter();
        let knight = spec_from(&cat, "knight"); // 2/3, Shield x2
        let captain = spec_from(&cat, "captain"); // 2/5, Team Armor (1)
        let hexer = spec_from(&cat, "hexer"); // 2/3, Hex x2 on enemy front
        let reaper = spec_from(&cat, "reaper"); // 2/4, Team Vengeance (+1 PWR on ally death)
        let rep = fight_queue_clash(&[knight, captain], &[hexer, reaper]);
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert!(rep.events.iter().any(|e| matches!(
            e,
            CombatEvent::AuraTriggered {
                aura: UnitAuraKind::Shield,
                ..
            }
        )));
        assert!(rep.events.iter().any(|e| matches!(
            e,
            CombatEvent::AuraTriggered {
                aura: UnitAuraKind::Hex,
                ..
            }
        )));
        assert!(rep.events.iter().any(|e| matches!(
            e,
            CombatEvent::TeamAuraTriggered {
                aura: TeamAuraKind::Vengeance,
                ..
            }
        )));
    }

    #[test]
    fn anti_stall_fatigue_resolves_zero_pwr_stalemate_after_turn_12() {
        let wall_a = CombatUnitSpec::simple("wa", "Wall A", CardColor::Solar, 0, 5, vec![]);
        let wall_b = CombatUnitSpec::simple("wb", "Wall B", CardColor::Cobalt, 0, 8, vec![]);
        let rep = fight_queue_clash(&[wall_a], &[wall_b]);
        assert_eq!(rep.outcome, CombatOutcome::Defeat);
        assert!(rep.turns >= FATIGUE_START_TURN);
        assert!(rep
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::Fatigue { .. })));
    }

    #[test]
    fn grafted_body_runs_both_intact_ideas_without_guardrails() {
        let cat = CoreCatalog::starter();
        let knight = cat.card("knight").unwrap();
        let archer = cat.card("archer").unwrap();
        let mut combined_abilities = knight.combat_abilities.clone();
        combined_abilities.extend(archer.combat_abilities.clone());
        let grafted = CombatUnitSpec {
            source_id: 1,
            card_id: "knight".into(),
            name: "Knight".into(),
            graft_card_id: Some("archer".into()),
            graft_name: Some("Archer".into()),
            primary: CardColor::Solar,
            secondary: Some(CardColor::Crimson),
            golden: false,
            pwr: knight.base_pwr + archer.base_pwr,
            hp: knight.base_hp + archer.base_hp,
            auras: UnitAuras::ZERO,
            abilities: combined_abilities,
            is_token: false,
            is_skeleton: false,
        };
        let enemy = CombatUnitSpec::simple("e", "Ogre", CardColor::Crimson, 3, 6, vec![]);
        let rep = fight_queue_clash(&[grafted], &[enemy]);
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        // Must have fired BOTH Knight's Shield and Archer's Start-of-turn shot!
        assert!(rep.events.iter().any(|e| matches!(
            e,
            CombatEvent::AuraAdded {
                aura: UnitAuraKind::Shield,
                ..
            }
        )));
        assert!(rep
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::AbilityShot { .. })));
    }

    #[test]
    fn on_death_dragon_egg_spawns_into_dying_slot_and_cultist_grants_next_shop_gold() {
        let cat = CoreCatalog::starter();
        let egg = spec_from(&cat, "dragon_egg");
        let cultist = spec_from(&cat, "cultist");
        let enemy = CombatUnitSpec::simple("e", "Brute", CardColor::Crimson, 3, 4, vec![]);
        // Start of battle: Cultist sacrifices -> Egg becomes 2/4, +1 Gold next shop.
        // Turn 1: Egg (2/4) vs Brute (3/4) -> Egg 2/1, Brute 3/2.
        // Turn 2: Egg dies (spawns 4/3 Dragon in Slot 0) & Brute dies -> Dragon survives -> Victory!
        let rep = fight_queue_clash(&[egg, cultist], &[enemy]);
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert_eq!(rep.next_shop_bonus_gold[0], 1);
        assert!(rep.events.iter().any(|e| matches!(
            e,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                slot: 0,
                ..
            }
        )));
    }

    #[test]
    fn vampire_on_kill_records_permanent_hp_gain() {
        let cat = CoreCatalog::starter();
        let mut vamp = spec_from(&cat, "vampire");
        vamp.source_id = 42;
        let weak = CombatUnitSpec::simple("w", "Weakling", CardColor::Crimson, 1, 3, vec![]);
        let rep = fight_queue_clash(&[vamp], &[weak]);
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert_eq!(rep.permanent_hp_gains, vec![(CombatSide::You, 42, 1)]);
    }
}
