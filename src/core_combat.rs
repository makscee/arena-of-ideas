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
    /// Optional rich-text idea note shown on summoned tokens (e.g. Pack Leader's
    /// `"[t:Strikes twice.]"` Wolf, Lich's inherited-idea Skeleton, or Plague Drake's Dragon).
    #[serde(default)]
    pub token_note: Option<String>,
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
    token_note: Option<String>,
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
            is_token: spec.is_token || spec.is_skeleton,
            is_skeleton: spec.is_skeleton,
            token_note: None,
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
            token_note: self.token_note.clone(),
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
            .max()
            .unwrap_or(0)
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
        let len = self.boards[side.idx()].iter().filter(|u| !u.dead).count();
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

        // 2. Apply `✦ ARMOR` to Front Clash strikes (`MeleeStrike` / `ExtraStrike`) only, min 1.
        //    Ranged shots, Thorns reflects, Entry AoE, and LifeSteal bypass Armor so chip &
        //    counter-tech stay crisp against Armor walls.
        let is_strike = matches!(source, DamageSource::MeleeStrike | DamageSource::ExtraStrike);
        let armor = if is_strike {
            self.team_armor_amount(target_side)
        } else {
            0
        };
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
        // Own `OnMyShieldBreak` triggers (Vanguard: ceil(PWR * num / denom))
        if let Some(idx) = self.find_unit(side, shielded_uid) {
            let my_pwr = self.boards[side.idx()][idx].pwr;
            let abilities = self.boards[side.idx()][idx].abilities.clone();
            for ab in abilities {
                if let CoreAbility::OnMyShieldBreakDealMyPwr { num, denom } = ab {
                    let d = denom.max(1);
                    let dmg = (my_pwr.saturating_mul(num) + d - 1) / d;
                    if dmg > 0
                        && let Some(ef_idx) = self.find_living_front(side.opponent())
                    {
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
            // Re-check liveness: an earlier trigger (e.g. Soulwarden hitting enemy Thorns) could kill us.
            if self
                .find_unit(side, actor_uid)
                .is_none_or(|i| !self.boards[side.idx()][i].is_alive())
            {
                continue;
            }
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
        token_note: Option<String>,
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
        let resolved_note = token_note.or_else(|| match extra_strikes {
            0 => None,
            1 => Some("[t:Strikes twice.]".to_string()),
            n => Some(format!("[t:Strikes {} times.]", u16::from(n) + 1)),
        });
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
            token_note: resolved_note,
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
    /// Sub-phase 0a: `Mimic` copies enemy front unit's pre-copy ideas (prevents Mimic-vs-Mimic echo);
    /// Sub-phase 0b: `Battle Mage` copies ally ahead's ideas (left-to-right);
    /// Sub-phase 1: shields, hex, buffs, Cultist sacrifice.
    fn run_start_of_battle(&mut self) {
        // Snapshot each side's initial front unit before cross-side Mimic copying so Mimic vs Mimic
        // never echoes back ideas that were just copied in the same sub-phase.
        let initial_fronts: [Option<(String, Vec<CoreAbility>)>; 2] = [
            self.find_living_front(CombatSide::You).map(|i| {
                let u = &self.boards[0][i];
                (u.name.clone(), Self::copyable_abilities(&u.abilities))
            }),
            self.find_living_front(CombatSide::Enemy).map(|i| {
                let u = &self.boards[1][i];
                (u.name.clone(), Self::copyable_abilities(&u.abilities))
            }),
        ];

        // Sub-phase 0a: Mimic (StartOfBattleCopyEnemyFront)
        for side in [CombatSide::You, CombatSide::Enemy] {
            let actors: Vec<u64> = self.boards[side.idx()].iter().map(|u| u.uid).collect();
            for uid in actors {
                let Some(idx) = self.find_unit(side, uid) else {
                    continue;
                };
                let abilities = self.boards[side.idx()][idx].abilities.clone();
                for ab in abilities {
                    if matches!(ab, CoreAbility::StartOfBattleCopyEnemyFront)
                        && let Some((from_name, copied)) = &initial_fronts[side.opponent().idx()]
                    {
                        let count = copied.len();
                        if count > 0 {
                            self.boards[side.idx()][idx]
                                .abilities
                                .extend(copied.iter().cloned());
                            self.events.push(CombatEvent::IdeasCopied {
                                side,
                                copier_uid: uid,
                                from_name: from_name.clone(),
                                ability_count: count,
                                inherited_auras: UnitAuras::ZERO,
                            });
                        }
                    }
                }
            }
        }

        // Sub-phase 0b: Battle Mage (StartOfBattleCopyAllyAhead), left-to-right
        for side in [CombatSide::You, CombatSide::Enemy] {
            let actors: Vec<u64> = self.boards[side.idx()].iter().map(|u| u.uid).collect();
            for uid in actors {
                let Some(idx) = self.find_unit(side, uid) else {
                    continue;
                };
                let abilities = self.boards[side.idx()][idx].abilities.clone();
                for ab in abilities {
                    if matches!(ab, CoreAbility::StartOfBattleCopyAllyAhead)
                        && idx > 0
                        && self.boards[side.idx()][idx - 1].is_alive()
                    {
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
                    // Re-check liveness before each ability so a Cultist + Cultist graft cannot
                    // pay its life once and collect both sacrifice buffs & gold rewards!
                    if self
                        .find_unit(side, uid)
                        .is_none_or(|i| !self.boards[side.idx()][i].is_alive())
                    {
                        break;
                    }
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
                            let ally_uids: Vec<u64> = self.boards[side.idx()]
                                .iter()
                                .filter(|u| u.uid != uid && u.is_alive())
                                .map(|u| u.uid)
                                .collect();
                            // Solo Cultist never forfeits Round 1: only sacrifices when another living ally exists.
                            if ally_uids.is_empty() {
                                continue;
                            }
                            if let Some(cur) = self.find_unit(side, uid) {
                                self.boards[side.idx()][cur].hp = 0;
                            }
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

    /// `Start of turn` (`Slot 0 → N-1`): backline ranged shots, summons (behind summoner up
    /// to 7 slots), and buffs/debuffs. Resolves opposing slots from a shared pre-phase snapshot
    /// before clearing deaths so mirrored Start-of-Turn shots fire symmetrically with zero seat-1
    /// advantage!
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
        let front_uids: [Option<u64>; 2] = [
            self.find_living_front(CombatSide::You)
                .map(|i| self.boards[0][i].uid),
            self.find_living_front(CombatSide::Enemy)
                .map(|i| self.boards[1][i].uid),
        ];

        let max_slots = actor_uids[0].len().max(actor_uids[1].len());
        for slot_i in 0..max_slots {
            for side in [CombatSide::You, CombatSide::Enemy] {
                let Some(&uid) = actor_uids[side.idx()].get(slot_i) else {
                    continue;
                };
                let Some(idx) = self.find_unit(side, uid) else {
                    continue;
                };
                if self.boards[side.idx()][idx].dead {
                    continue;
                }
                let abilities = self.boards[side.idx()][idx].abilities.clone();
                let source_name = self.boards[side.idx()][idx].name.clone();
                for ab in abilities {
                    let Some(cur_idx) = self.find_unit(side, uid) else {
                        break;
                    };
                    if self.boards[side.idx()][cur_idx].dead {
                        break;
                    }
                    match ab {
                        CoreAbility::StartOfTurnDamageEnemyFront { damage } => {
                            let target_uid = self
                                .find_living_front(side.opponent())
                                .map(|i| self.boards[side.opponent().idx()][i].uid)
                                .or(front_uids[side.opponent().idx()]);
                            if let Some(ef_uid) = target_uid
                                && let Some(t_idx) = self.find_unit(side.opponent(), ef_uid)
                                && !self.boards[side.opponent().idx()][t_idx].dead
                            {
                                self.events.push(CombatEvent::AbilityShot {
                                    side,
                                    source_uid: uid,
                                    target_side: side.opponent(),
                                    target_uid: ef_uid,
                                    damage,
                                    label: format!("{source_name} Shot"),
                                });
                                self.deliver_hit(
                                    Some((side, uid)),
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
                            let target_uid = self
                                .find_living_front(side.opponent())
                                .map(|i| self.boards[side.opponent().idx()][i].uid)
                                .or(front_uids[side.opponent().idx()]);
                            if let Some(ef_uid) = target_uid {
                                self.add_aura(side.opponent(), ef_uid, aura, charges);
                            }
                        }
                        CoreAbility::StartOfTurnSummonInFront {
                            token,
                            pwr,
                            hp,
                            extra_strikes,
                        } => {
                            // If no living token of this kind is on board, summon one behind the
                            // summoner (`cur_idx + 1`), expanding cleanly up to 7 combat slots
                            // without stalling Queue Clash with chump-block streams!
                            let token_id = token.recipe_id();
                            let has_existing = self.boards[side.idx()]
                                .iter()
                                .any(|u| u.is_alive() && u.is_token && u.card_id == token_id);
                            if !has_existing
                                && let Some(ins_idx) = self.find_unit(side, uid)
                            {
                                self.summon_token(
                                    side,
                                    ins_idx + 1,
                                    token,
                                    pwr,
                                    hp,
                                    extra_strikes,
                                    Vec::new(),
                                    None,
                                );
                            }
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
            if self.boards[attacker_side.idx()][a_idx].is_alive() {
                self.buff_unit(attacker_side, attacker_uid, 0, perm_hp_on_kill);
            }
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

        // Extra strikes (`Strikes twice` / `3 times`): resolved SIMULTANEOUSLY per strike index
        // so identical multi-strikers (e.g. Dual Wielder vs Dual Wielder) have zero seat-1 bias!
        self.run_extra_strikes_simultaneous(
            turn,
            you_uid,
            enemy_uid,
            you_strikes,
            enemy_strikes,
        );
    }

    fn run_extra_strikes_simultaneous(
        &mut self,
        turn: u32,
        you_uid: u64,
        enemy_uid: u64,
        you_strikes: u8,
        enemy_strikes: u8,
    ) {
        let max_strikes = you_strikes.max(enemy_strikes);
        if max_strikes <= 1 {
            return;
        }
        for strike_num in 2..=max_strikes {
            let you_eligible = strike_num <= you_strikes
                && self.boards[0]
                    .first()
                    .is_some_and(|u| u.uid == you_uid && u.is_alive())
                && self.boards[1].first().is_some_and(LiveUnit::is_alive);
            let enemy_eligible = strike_num <= enemy_strikes
                && self.boards[1]
                    .first()
                    .is_some_and(|u| u.uid == enemy_uid && u.is_alive())
                && self.boards[0].first().is_some_and(LiveUnit::is_alive);

            if !you_eligible && !enemy_eligible {
                break;
            }

            let you_target = if you_eligible {
                self.boards[1].first().map(|u| u.uid)
            } else {
                None
            };
            let enemy_target = if enemy_eligible {
                self.boards[0].first().map(|u| u.uid)
            } else {
                None
            };

            if you_eligible {
                self.fire_ally_ahead_pre_strike_buff(CombatSide::You, you_uid);
            }
            if enemy_eligible {
                self.fire_ally_ahead_pre_strike_buff(CombatSide::Enemy, enemy_uid);
            }

            let you_raw = if you_eligible {
                self.compute_strike_damage_with_hex(CombatSide::You, you_uid)
            } else {
                0
            };
            let enemy_raw = if enemy_eligible {
                self.compute_strike_damage_with_hex(CombatSide::Enemy, enemy_uid)
            } else {
                0
            };

            if let Some(tid) = you_target {
                self.events.push(CombatEvent::ExtraStrike {
                    turn,
                    side: CombatSide::You,
                    attacker_uid: you_uid,
                    target_uid: tid,
                    strike_number: strike_num,
                    raw_dmg: you_raw,
                    spilled: tid != enemy_uid,
                });
            }
            if let Some(tid) = enemy_target {
                self.events.push(CombatEvent::ExtraStrike {
                    turn,
                    side: CombatSide::Enemy,
                    attacker_uid: enemy_uid,
                    target_uid: tid,
                    strike_number: strike_num,
                    raw_dmg: enemy_raw,
                    spilled: tid != you_uid,
                });
            }

            if let Some(tid) = you_target {
                self.deliver_hit(
                    Some((CombatSide::You, you_uid)),
                    CombatSide::Enemy,
                    tid,
                    you_raw,
                    DamageSource::ExtraStrike,
                    true,
                    0,
                );
            }
            if let Some(tid) = enemy_target {
                self.deliver_hit(
                    Some((CombatSide::Enemy, enemy_uid)),
                    CombatSide::You,
                    tid,
                    enemy_raw,
                    DamageSource::ExtraStrike,
                    true,
                    0,
                );
            }

            if you_eligible {
                self.fire_ally_ahead_strike_shots(CombatSide::You, you_uid);
            }
            if enemy_eligible {
                self.fire_ally_ahead_strike_shots(CombatSide::Enemy, enemy_uid);
            }

            let you_vamp = if let Some(tid) = you_target {
                self.fire_on_strike_abilities(CombatSide::You, you_uid, tid)
            } else {
                0
            };
            let enemy_vamp = if let Some(tid) = enemy_target {
                self.fire_on_strike_abilities(CombatSide::Enemy, enemy_uid, tid)
            } else {
                0
            };

            if let Some(tid) = you_target {
                self.record_vampire_kill_if_dead(
                    CombatSide::You,
                    you_uid,
                    CombatSide::Enemy,
                    tid,
                    you_vamp,
                );
            }
            if let Some(tid) = enemy_target {
                self.record_vampire_kill_if_dead(
                    CombatSide::Enemy,
                    enemy_uid,
                    CombatSide::You,
                    tid,
                    enemy_vamp,
                );
            }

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
                is_token: bool,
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
                    is_token: u.is_token,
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
            // Track Lich summons (in front of Lich with enemy's ideas & source name)
            let mut pending_lich_summons: Vec<(
                CombatSide,
                u64,
                i32,
                i32,
                Vec<CoreAbility>,
                String,
            )> = Vec::new();

            for rec in &records {
                let side = rec.side;

                // 1. Apprentice immediately behind dying unit inherits ideas & ◈ Auras
                //    Bonus (+pwr/+hp) lives directly on the ability so Golden Apprentice grafted
                //    onto a normal host (or copied) always preserves its printed +2/+2!
                if let Some(cur_slot) = self.find_unit(side, rec.uid) {
                    let behind_idx = cur_slot + 1;
                    if behind_idx < self.boards[side.idx()].len()
                        && self.boards[side.idx()][behind_idx].is_alive()
                    {
                        let mut has_inherit = false;
                        let mut inherit_pwr = 0i32;
                        let mut inherit_hp = 0i32;
                        for a in &self.boards[side.idx()][behind_idx].abilities {
                            if let CoreAbility::WhenAllyAheadDiesInherit { pwr, hp } = *a {
                                has_inherit = true;
                                inherit_pwr += pwr;
                                inherit_hp += hp;
                            }
                        }
                        if has_inherit {
                            let inherited: Vec<CoreAbility> =
                                Self::copyable_abilities(&rec.abilities)
                                    .into_iter()
                                    .filter(|a| {
                                        !matches!(a, CoreAbility::WhenAllyAheadDiesInherit { .. })
                                    })
                                    .collect();
                            let count = inherited.len();
                            let inheritor_uid = self.boards[side.idx()][behind_idx].uid;
                            self.boards[side.idx()][behind_idx]
                                .abilities
                                .extend(inherited);
                            self.boards[side.idx()][behind_idx]
                                .auras
                                .merge_from(&rec.auras);
                            self.buff_unit(side, inheritor_uid, inherit_pwr, inherit_hp);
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

                // 3. Necromancer (When a non-Skeleton ally dies: summon Skeleton in its place —
                //    triggers on Wolves & Dragons so DeathSwarm combos work, ignores Skeletons!)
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

                // 5. Lich on enemy side (When a non-Token enemy dies: summon Skeleton in front of me with enemy's ideas)
                if !rec.is_token {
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
                        pending_lich_summons.push((
                            opp,
                            luid,
                            pwr,
                            hp,
                            dead_enemy_ideas.clone(),
                            rec.name.clone(),
                        ));
                    }
                }
            }

            // Spawn OnDeath & Necromancer tokens into the dying unit's slot BEFORE removing dead units
            for (side, anchor_uid, token, pwr, hp, entry_aoe) in pending_slot_summons {
                let insert_at = self
                    .find_unit(side, anchor_uid)
                    .unwrap_or(self.boards[side.idx()].len());
                let note = (entry_aoe > 0)
                    .then(|| format!("[t:On entry:] Deal [d:{entry_aoe}] to all enemies."));
                if let Some(new_uid) =
                    self.summon_token(side, insert_at, token, pwr, hp, 0, Vec::new(), note)
                    && entry_aoe > 0
                {
                    pending_entry_aoe.push((side, new_uid, entry_aoe));
                }
            }

            // Spawn Lich tokens directly in front of each Lich
            for (side, lich_uid, pwr, hp, ideas, from_name) in pending_lich_summons {
                if let Some(l_idx) = self.find_unit(side, lich_uid) {
                    let note = (!ideas.is_empty()).then(|| format!("[c:↳ From {from_name}]"));
                    self.summon_token(side, l_idx, CoreToken::Skeleton, pwr, hp, 0, ideas, note);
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

    fn apply_fatigue(&mut self, turn: u32, step: i32) {
        self.events.push(CombatEvent::Fatigue { turn, damage: step });
        for side in [CombatSide::You, CombatSide::Enemy] {
            for u in &mut self.boards[side.idx()] {
                if u.is_alive() {
                    // Escalating fatigue ignores Armor, strips 1 Shield charge, and deals at least
                    // 25% of max HP × fatigue step so giant stall walls resolve briskly.
                    if u.auras.consume(UnitAuraKind::Shield) {
                        let rem = u.auras.charges(UnitAuraKind::Shield);
                        self.events.push(CombatEvent::AuraTriggered {
                            side,
                            target_uid: u.uid,
                            aura: UnitAuraKind::Shield,
                            remaining_charges: rem,
                        });
                    }
                    let dmg = step.max((u.max_hp.saturating_mul(step) + 3) / 4);
                    u.hp -= dmg;
                    let remaining_hp = u.hp;
                    let target_uid = u.uid;
                    self.events.push(CombatEvent::Damage {
                        target_side: side,
                        target_uid,
                        source_uid: None,
                        amount: dmg,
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
        let dw = spec_from(&cat, "dual_wielder"); // 2/4, Strikes twice
        let e1 = CombatUnitSpec::simple("e1", "Goblin 1", CardColor::Crimson, 1, 2, vec![]);
        let e2 = CombatUnitSpec::simple("e2", "Goblin 2", CardColor::Crimson, 1, 2, vec![]);
        // Turn 1:
        //   Strike 1 (simultaneous): DW (2/4) deals 2 -> e1 dies! e1 deals 1 -> DW at 2/3.
        //   e2 slides into Slot 0.
        //   Strike 2 (one-way spill): DW deals 2 -> e2 dies! DW takes NO counter-damage -> wins at 2/3!
        let rep = fight_queue_clash(&[dw], &[e1, e2]);
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert_eq!(rep.turns, 1);
        assert_eq!(rep.survivors[0].len(), 1);
        assert_eq!(rep.survivors[0][0].hp, 3);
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
        let bm = spec_from(&cat, "beastmaster"); // Start of turn: summon 4/2 Wolf behind me
        let mut egg = spec_from(&cat, "dragon_egg");
        egg.hp = 1;
        // 5-unit board: Beastmaster summons Wolf (slot 6) + second Beastmaster/Pack Leader reaches 7!
        let pl = spec_from(&cat, "pack_leader");
        let you = vec![tank(), tank(), tank(), bm, pl];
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
        assert!(
            rep.max_slots_reached[0] >= 6 && rep.max_slots_reached[0] <= MAX_COMBAT_SLOTS,
            "full 5-unit board must smoothly expand past 5 combat slots for Wolf summons (got {})",
            rep.max_slots_reached[0]
        );
        // Also verify 7-slot expansion directly when two independent summons fire (Beastmaster + Necromancer/Dragon)
        let you7 = vec![
            egg,
            tank(),
            tank(),
            spec_from(&cat, "necromancer"),
            spec_from(&cat, "beastmaster"),
        ];
        let enemy7 = vec![CombatUnitSpec::simple(
            "e",
            "Striker",
            CardColor::Crimson,
            2,
            12,
            vec![],
        )];
        let rep7 = fight_queue_clash(&you7, &enemy7);
        assert_eq!(
            rep7.max_slots_reached[0], MAX_COMBAT_SLOTS,
            "full 5-unit board with Wolf + Egg/Necromancer summons must reach 7 living combat slots"
        );
    }

    #[test]
    fn thorns_deals_2_damage_back_on_ranged_archer_shot() {
        let cat = CoreCatalog::starter();
        let mut archer = spec_from(&cat, "archer"); // 2/3, Start of turn: deal 1 to enemy front
        archer.hp = 2; // 2 HP so Thorns (2 dmg) kills Archer immediately on shot!
        let mut target = CombatUnitSpec::simple("t", "Thorny", CardColor::Emerald, 0, 5, vec![]);
        target.auras.add(UnitAuraKind::Thorns, 1);
        // Turn 1 Start of turn: Archer shoots target for 1 -> Thorns deals 2 back -> Archer dies!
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
        let knight = spec_from(&cat, "knight"); // 3/3, Shield x1
        let captain = spec_from(&cat, "captain"); // 3/5, Team Armor (1)
        let hexer = spec_from(&cat, "hexer"); // 3/3, Hex x2 on enemy front
        let reaper = spec_from(&cat, "reaper"); // 3/4, Team Vengeance (+1 PWR on ally death)
        let rep = fight_queue_clash(&[knight, captain], &[hexer, reaper]);
        assert!(matches!(rep.outcome, CombatOutcome::Victory | CombatOutcome::Draw));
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
        let enemy = CombatUnitSpec::simple("e", "Brute", CardColor::Crimson, 4, 6, vec![]);
        // Start of battle: Cultist sacrifices -> Egg becomes 5/4, +2 Gold next shop.
        // Turn 1: Egg (5/4) vs Brute (4/6) -> Egg dies (spawns 6/5 Dragon in Slot 0), Brute at 4/1.
        // Turn 2: Dragon (6/5) kills Brute -> Victory!
        let rep = fight_queue_clash(&[egg, cultist], &[enemy]);
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert_eq!(rep.next_shop_bonus_gold[0], 2);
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
        // 4 HP - 1 melee + 2 lifesteal + 1 permanent HP on kill = 6 HP
        assert_eq!(rep.survivors[0][0].hp, 6);
    }

    fn golden_spec_from(cat: &CoreCatalog, id: &str) -> CombatUnitSpec {
        let def = cat.card(id).unwrap_or_else(|| panic!("missing card {id}"));
        let (pwr, hp) = def.stats(true);
        CombatUnitSpec {
            source_id: 0,
            card_id: def.id.clone(),
            name: def.name.clone(),
            graft_card_id: None,
            graft_name: None,
            primary: def.primary,
            secondary: def.secondary,
            golden: true,
            pwr,
            hp,
            auras: UnitAuras::ZERO,
            abilities: def.combat_abilities_for(true),
            is_token: false,
            is_skeleton: false,
        }
    }

    fn grafted_spec(cat: &CoreCatalog, host_id: &str, graft_id: &str) -> CombatUnitSpec {
        let host = cat.card(host_id).unwrap();
        let graft = cat.card(graft_id).unwrap();
        let mut abilities = host.combat_abilities.clone();
        abilities.extend(graft.combat_abilities.clone());
        CombatUnitSpec {
            source_id: 0,
            card_id: host.id.clone(),
            name: host.name.clone(),
            graft_card_id: Some(graft.id.clone()),
            graft_name: Some(graft.name.clone()),
            primary: host.primary,
            secondary: Some(graft.primary),
            golden: false,
            pwr: host.base_pwr + graft.base_pwr,
            hp: host.base_hp + graft.base_hp,
            auras: UnitAuras::ZERO,
            abilities,
            is_token: false,
            is_skeleton: false,
        }
    }

    #[test]
    fn solar_base_cards_knight_captain_paladin_and_golden_forms() {
        let cat = CoreCatalog::starter();

        // Knight (2/4, Shield x1) vs 3/4 -> blocks 1 hit, kills in Turn 2 at 1 HP
        let rep = fight_queue_clash(
            &[spec_from(&cat, "knight")],
            &[CombatUnitSpec::simple("e", "Brute", CardColor::Crimson, 3, 4, vec![])],
        );
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert_eq!(rep.survivors[0][0].hp, 1);

        // Golden Knight (4/8, Shield x2) vs 5/8 -> blocks 2 hits, kills on turn 2 untouched at 8 HP
        let rep_gk = fight_queue_clash(
            &[golden_spec_from(&cat, "knight")],
            &[CombatUnitSpec::simple("e", "Boss", CardColor::Crimson, 5, 8, vec![])],
        );
        assert_eq!(rep_gk.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gk.survivors[0][0].hp, 8);

        // Captain (4/4, Team Armor 1 while alive): front ally takes 3-1=2 dmg; when Captain is in
        // front and dies, Armor stops protecting ally behind it.
        let front = CombatUnitSpec::simple("f", "Guard", CardColor::Solar, 1, 5, vec![]);
        let rep_cap = fight_queue_clash(
            &[front, spec_from(&cat, "captain")],
            &[CombatUnitSpec::simple("e", "Striker", CardColor::Crimson, 3, 2, vec![])],
        );
        assert_eq!(rep_cap.outcome, CombatOutcome::Victory);
        // 2 turns of 3-1=2 dmg -> Guard survives with 1 HP (would die without Captain)
        assert_eq!(rep_cap.survivors[0][0].hp, 1);

        // Golden Captain (8/8, Team Armor 2, min 1): enemy 2 PWR still deals min 1, 5 PWR deals 3
        let front2 = CombatUnitSpec::simple("f2", "Guard2", CardColor::Solar, 5, 4, vec![]);
        let rep_gcap = fight_queue_clash(
            &[front2, golden_spec_from(&cat, "captain")],
            &[CombatUnitSpec::simple("e", "Heavy", CardColor::Crimson, 5, 5, vec![])],
        );
        assert_eq!(rep_gcap.outcome, CombatOutcome::Victory);
        // 5 - 2 = 3 dmg -> Guard2 survives at 1 HP
        assert_eq!(rep_gcap.survivors[0][0].hp, 1);

        // Paladin (4/3, Shield x1; while alive, ANY friendly Shield break gives front ally +2 PWR)
        // Put Knight (2/4, Shield x1) in front of Paladin: Knight's Shield breaks -> Knight gets +2 PWR!
        let rep_pal = fight_queue_clash(
            &[spec_from(&cat, "knight"), spec_from(&cat, "paladin")],
            &[CombatUnitSpec::simple("e", "Ogre", CardColor::Crimson, 2, 6, vec![])],
        );
        assert_eq!(rep_pal.outcome, CombatOutcome::Victory);
        // Turn 1: Knight (2/4) deals 2 (Ogre 4 HP), Shield #1 breaks -> +2 PWR -> Knight 4/4!
        // Turn 2: Knight (4/4) kills Ogre (takes 2 -> 2 HP).
        assert_eq!(rep_pal.survivors[0][0].pwr, 4);
        assert_eq!(rep_pal.survivors[0][0].hp, 2);

        // Golden Paladin (10/6, Shield x2, +4 PWR on friendly Shield break)
        let rep_gpal = fight_queue_clash(
            &[golden_spec_from(&cat, "paladin")],
            &[CombatUnitSpec::simple("e", "Giant", CardColor::Crimson, 5, 24, vec![])],
        );
        assert_eq!(rep_gpal.outcome, CombatOutcome::Victory);
        // Turn 1: deals 10 (Giant 14), Shield #1 breaks -> 14/6.
        // Turn 2: simultaneous clash deals 14 (Giant dies) & Shield #2 breaks -> 18/6!
        assert_eq!(rep_gpal.survivors[0][0].pwr, 18);
        assert_eq!(rep_gpal.survivors[0][0].hp, 6);
    }

    #[test]
    fn crimson_base_cards_dual_wielder_archer_bannerman_berserker_and_golden() {
        let cat = CoreCatalog::starter();

        // Golden Dual Wielder (4/8, Strikes 3 times) spills across 3 enemies in Turn 1!
        let e = |n: &str| CombatUnitSpec::simple(n, n, CardColor::Solar, 1, 4, vec![]);
        let rep_gdw = fight_queue_clash(
            &[golden_spec_from(&cat, "dual_wielder")],
            &[e("e1"), e("e2"), e("e3")],
        );
        assert_eq!(rep_gdw.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gdw.turns, 1);
        assert_eq!(rep_gdw.survivors[0][0].hp, 7, "only Enemy 1 counters on Strike 1");

        // Golden Archer (4/6, Start of turn: deal 2 to enemy front) kills a 2-HP enemy before clash
        let rep_garch = fight_queue_clash(
            &[golden_spec_from(&cat, "archer")],
            &[CombatUnitSpec::simple("e", "Scout", CardColor::Cobalt, 9, 2, vec![])],
        );
        assert_eq!(rep_garch.outcome, CombatOutcome::Victory);
        assert_eq!(rep_garch.survivors[0][0].hp, 6, "killed at Start of turn before clash");

        // Bannerman (+2 PWR when ally ahead strikes) + Dual Wielder -> buffs on BOTH strikes!
        // Strike 1: DW becomes 4/2; Strike 2: DW becomes 6/2 -> total 10 damage in Turn 1!
        let rep_ban = fight_queue_clash(
            &[spec_from(&cat, "dual_wielder"), spec_from(&cat, "bannerman")],
            &[CombatUnitSpec::simple("e", "Wall", CardColor::Emerald, 1, 10, vec![])],
        );
        assert_eq!(rep_ban.outcome, CombatOutcome::Victory);
        assert_eq!(rep_ban.turns, 1);
        assert_eq!(rep_ban.survivors[0][0].pwr, 6);

        // Golden Bannerman (+4 PWR per strike)
        let rep_gban = fight_queue_clash(
            &[
                CombatUnitSpec::simple("f", "Striker", CardColor::Solar, 1, 5, vec![]),
                golden_spec_from(&cat, "bannerman"),
            ],
            &[CombatUnitSpec::simple("e", "Target", CardColor::Cobalt, 1, 5, vec![])],
        );
        assert_eq!(rep_gban.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gban.turns, 1);
        assert_eq!(rep_gban.survivors[0][0].pwr, 5);

        // Berserker (5/5, On strike: deal 3 to enemy back) & Golden Berserker (10/10, deal 6)
        let rep_berk = fight_queue_clash(
            &[spec_from(&cat, "berserker")],
            &[
                CombatUnitSpec::simple("f", "Tank", CardColor::Solar, 1, 10, vec![]),
                CombatUnitSpec::simple("b", "Backliner", CardColor::Cobalt, 1, 3, vec![]),
            ],
        );
        assert_eq!(rep_berk.outcome, CombatOutcome::Victory);
        assert!(rep_berk.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::AbilityShot { damage: 3, label, .. } if label == "Berserker Cleave"
        )));
        let rep_gberk = fight_queue_clash(
            &[golden_spec_from(&cat, "berserker")],
            &[
                CombatUnitSpec::simple("f", "Tank", CardColor::Solar, 1, 10, vec![]),
                CombatUnitSpec::simple("b", "Backliner", CardColor::Cobalt, 1, 6, vec![]),
            ],
        );
        assert_eq!(rep_gberk.outcome, CombatOutcome::Victory);
        assert!(rep_gberk.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::AbilityShot { damage: 6, label, .. } if label == "Berserker Cleave"
        )));
    }

    #[test]
    fn cobalt_base_cards_hexer_mimic_apprentice_copy_and_loop_guards() {
        let cat = CoreCatalog::starter();

        // Hexer (2/5, Hex x2 on enemy front): enemy 2 PWR is reduced to 0 for 2 strikes (takes 0 dmg!)
        let rep_hex = fight_queue_clash(
            &[spec_from(&cat, "hexer")],
            &[CombatUnitSpec::simple("e", "Foe", CardColor::Crimson, 2, 4, vec![])],
        );
        assert_eq!(rep_hex.outcome, CombatOutcome::Victory);
        assert_eq!(rep_hex.survivors[0][0].hp, 5, "Hex reduced both enemy strikes to 0");

        // Golden Hexer (4/10) applies Hex x3 (capped at MAX_UNIT_AURA_CHARGES)
        let rep_ghex = fight_queue_clash(
            &[golden_spec_from(&cat, "hexer")],
            &[CombatUnitSpec::simple("e", "Wall", CardColor::Crimson, 2, 12, vec![])],
        );
        assert_eq!(rep_ghex.outcome, CombatOutcome::Victory);
        assert_eq!(rep_ghex.survivors[0][0].hp, 10, "Hex x3 reduced all 3 strikes to 0");

        // Mimic copies enemy front's GRAFTED ideas (Knight + Archer -> Shield x1 AND Start-of-turn shot)
        let grafted_enemy = grafted_spec(&cat, "knight", "archer");
        let rep_mim = fight_queue_clash(&[spec_from(&cat, "mimic")], &[grafted_enemy]);
        assert!(rep_mim.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::IdeasCopied {
                side: CombatSide::You,
                ability_count: 2,
                ..
            }
        )));
        assert!(rep_mim.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::AuraAdded {
                side: CombatSide::You,
                aura: UnitAuraKind::Shield,
                charges: 1,
                ..
            }
        )));
        assert!(rep_mim.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::AbilityShot {
                side: CombatSide::You,
                damage: 1,
                ..
            }
        )));

        // Mimic vs Mimic (grafted with Knight vs grafted with Archer): NO infinite loop & NO echo!
        let m_you = grafted_spec(&cat, "mimic", "knight");
        let m_enemy = grafted_spec(&cat, "mimic", "archer");
        let rep_mm = fight_queue_clash(&[m_you], &[m_enemy]);
        let you_copies: Vec<usize> = rep_mm
            .events
            .iter()
            .filter_map(|ev| match ev {
                CombatEvent::IdeasCopied {
                    side: CombatSide::You,
                    ability_count,
                    ..
                } => Some(*ability_count),
                _ => None,
            })
            .collect();
        let enemy_copies: Vec<usize> = rep_mm
            .events
            .iter()
            .filter_map(|ev| match ev {
                CombatEvent::IdeasCopied {
                    side: CombatSide::Enemy,
                    ability_count,
                    ..
                } => Some(*ability_count),
                _ => None,
            })
            .collect();
        assert_eq!(you_copies, vec![1], "You Mimic copies only Enemy's Archer");
        assert_eq!(
            enemy_copies,
            vec![1],
            "Enemy Mimic copies only You's initial Knight (never echoes Archer back!)"
        );

        // Apprentice inherits grafted ally ahead's ideas (Dual Wielder + Berserker) AND ◈ Auras!
        let mut grafted_front = grafted_spec(&cat, "dual_wielder", "berserker");
        grafted_front.hp = 1; // dies on Turn 1
        grafted_front.auras.add(UnitAuraKind::Thorns, 3); // 1 consumed on clash -> 2 left on death!
        let rep_app = fight_queue_clash(
            &[grafted_front, spec_from(&cat, "apprentice")],
            &[
                CombatUnitSpec::simple("e1", "Killer", CardColor::Crimson, 2, 16, vec![]),
                CombatUnitSpec::simple("e2", "Back", CardColor::Cobalt, 1, 8, vec![]),
            ],
        );
        assert!(rep_app.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::IdeasCopied {
                side: CombatSide::You,
                ability_count: 2,
                inherited_auras,
                ..
            } if inherited_auras.thorns == 2
        )));
        // Apprentice (2/4, survives 2-PWR clash at 2 HP) must USE inherited ExtraStrikes on Turn 2!
        assert!(rep_app.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::ExtraStrike {
                side: CombatSide::You,
                turn: 2,
                ..
            }
        )));

        // Apprentice behind Apprentice behind Archer: clean finite chain without duplicate inherit
        let mut fragile_archer = spec_from(&cat, "archer");
        fragile_archer.hp = 1;
        let rep_chain = fight_queue_clash(
            &[
                fragile_archer,
                spec_from(&cat, "apprentice"),
                spec_from(&cat, "apprentice"),
            ],
            &[CombatUnitSpec::simple("e", "Boss", CardColor::Crimson, 5, 20, vec![])],
        );
        // Apprentice #1 inherits Archer (1 ability); when Apprentice #1 dies, Apprentice #2 inherits
        // ONLY Archer (1 ability), not duplicate WhenAllyAheadDiesInherit!
        let copy_counts: Vec<usize> = rep_chain
            .events
            .iter()
            .filter_map(|ev| match ev {
                CombatEvent::IdeasCopied {
                    side: CombatSide::You,
                    ability_count,
                    ..
                } => Some(*ability_count),
                _ => None,
            })
            .collect();
        assert_eq!(copy_counts, vec![1, 1]);
    }

    #[test]
    fn emerald_and_violet_base_cards_plus_golden_forms() {
        let cat = CoreCatalog::starter();

        // Golden Dragon Egg hatches 10/10 Dragon into dying slot
        let rep_gegg = fight_queue_clash(
            &[golden_spec_from(&cat, "dragon_egg")],
            &[CombatUnitSpec::simple("e", "Foe", CardColor::Crimson, 4, 10, vec![])],
        );
        assert_eq!(rep_gegg.outcome, CombatOutcome::Victory);
        assert!(rep_gegg.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                slot: 0,
                unit,
                ..
            } if unit.name == "Dragon" && unit.pwr == 10 && unit.hp == 10
        )));

        // Golden Beastmaster summons an 8/4 Wolf behind itself
        let rep_gbm = fight_queue_clash(
            &[golden_spec_from(&cat, "beastmaster")],
            &[CombatUnitSpec::simple("e", "Dummy", CardColor::Cobalt, 1, 4, vec![])],
        );
        assert_eq!(rep_gbm.outcome, CombatOutcome::Victory);
        assert!(rep_gbm.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                slot: 1,
                unit,
                ..
            } if unit.name == "Wolf" && unit.pwr == 8 && unit.hp == 4
        )));

        // Golden Cultist (+8/+4 and +4 Gold next shop) + Necromancer (summons 3/1 Skeleton on
        // Cultist death, ignores token deaths) + Golden Reaper (+2 PWR Vengeance)
        let rep_vio = fight_queue_clash(
            &[
                golden_spec_from(&cat, "cultist"),
                spec_from(&cat, "necromancer"),
                golden_spec_from(&cat, "reaper"),
            ],
            &[CombatUnitSpec::simple("e", "Bruiser", CardColor::Crimson, 5, 12, vec![])],
        );
        assert_eq!(rep_vio.outcome, CombatOutcome::Victory);
        assert_eq!(rep_vio.next_shop_bonus_gold[0], 4);
        let skel_summons = rep_vio
            .events
            .iter()
            .filter(|ev| {
                matches!(
                    ev,
                    CombatEvent::UnitSummoned {
                        side: CombatSide::You,
                        unit,
                        ..
                    } if unit.name == "Skeleton"
                )
            })
            .count();
        assert_eq!(skel_summons, 1, "Necromancer must ignore token deaths");
        assert!(rep_vio.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::TeamAuraTriggered {
                side: CombatSide::You,
                aura: TeamAuraKind::Vengeance,
                amount: 2,
            }
        )));

        // Golden Necromancer summons 8/2 Skeleton
        let rep_gnec = fight_queue_clash(
            &[
                CombatUnitSpec::simple("f", "Pawn", CardColor::Solar, 1, 1, vec![]),
                golden_spec_from(&cat, "necromancer"),
            ],
            &[CombatUnitSpec::simple("e", "Foe", CardColor::Crimson, 1, 5, vec![])],
        );
        assert_eq!(rep_gnec.outcome, CombatOutcome::Victory);
        assert!(rep_gnec.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                unit,
                ..
            } if unit.name == "Skeleton" && unit.pwr == 8 && unit.hp == 2
        )));

        // Golden Vampire (10/8, steals 4 HP, +2 permanent HP on kill)
        let mut gvamp = golden_spec_from(&cat, "vampire");
        gvamp.source_id = 77;
        let rep_gv = fight_queue_clash(
            &[gvamp],
            &[CombatUnitSpec::simple("e", "Foe", CardColor::Crimson, 2, 6, vec![])],
        );
        assert_eq!(rep_gv.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gv.permanent_hp_gains, vec![(CombatSide::You, 77, 2)]);
        // 8 - 2 melee + 4 steal + 2 perm HP = 12 HP
        assert_eq!(rep_gv.survivors[0][0].hp, 12);
    }

    #[test]
    fn all_combat_true_fusions_and_golden_forms_work_per_spec() {
        let cat = CoreCatalog::starter();

        // 1. Vanguard (4/3, Shield x2, shield break -> deal ceil(PWR/2) to enemy front) & Golden (8/6, full PWR)
        let rep_van = fight_queue_clash(
            &[spec_from(&cat, "vanguard")],
            &[CombatUnitSpec::simple("e", "Bruiser", CardColor::Crimson, 3, 6, vec![])],
        );
        assert_eq!(rep_van.outcome, CombatOutcome::Victory);
        assert_eq!(rep_van.turns, 1, "4 melee + 2 Shield-break riposte kills 6 HP in Turn 1!");
        assert_eq!(rep_van.survivors[0][0].hp, 3);

        let rep_gvan = fight_queue_clash(
            &[golden_spec_from(&cat, "vanguard")],
            &[CombatUnitSpec::simple("e", "Titan", CardColor::Crimson, 3, 16, vec![])],
        );
        assert_eq!(rep_gvan.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gvan.turns, 1, "8 melee + 8 Golden riposte kills 16 HP in Turn 1!");

        // 2. Plague Drake (5/5, Start of battle: +2/+2 all allies; On death: 6/4 Dragon deals 3 AoE)
        let rep_pd = fight_queue_clash(
            &[spec_from(&cat, "plague_drake")],
            &[
                CombatUnitSpec::simple("e1", "Killer", CardColor::Crimson, 7, 1, vec![]),
                CombatUnitSpec::simple("e2", "Back1", CardColor::Cobalt, 1, 3, vec![]),
                CombatUnitSpec::simple("e3", "Back2", CardColor::Cobalt, 1, 3, vec![]),
            ],
        );
        assert_eq!(rep_pd.outcome, CombatOutcome::Victory);
        assert_eq!(rep_pd.turns, 1, "6/4 Dragon entry 3 AoE sweeps both 3-HP backliners on Turn 1!");
        assert!(rep_pd.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned { unit, .. }
                if unit.name == "Dragon"
                    && unit.pwr == 6
                    && unit.hp == 4
                    && unit.token_note.as_deref() == Some("[t:On entry:] Deal [d:3] to all enemies.")
        )));

        // Golden Plague Drake: +4/+4, 12/8 Dragon deals 6 AoE
        let rep_gpd = fight_queue_clash(
            &[golden_spec_from(&cat, "plague_drake")],
            &[
                CombatUnitSpec::simple("e1", "Killer", CardColor::Crimson, 14, 1, vec![]),
                CombatUnitSpec::simple("e2", "Back", CardColor::Cobalt, 1, 6, vec![]),
            ],
        );
        assert_eq!(rep_gpd.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gpd.turns, 1);

        // 3. Lich (6/6, When non-Token enemy dies: summon 3/2 Skeleton in front with enemy's ideas)
        let rep_lich = fight_queue_clash(
            &[spec_from(&cat, "lich")],
            &[
                spec_from(&cat, "archer"), // 2/2 dies Turn 1 -> Lich summons 3/2 Skeleton with Archer shot!
                CombatUnitSpec::simple("e2", "Target", CardColor::Solar, 1, 5, vec![]),
            ],
        );
        assert_eq!(rep_lich.outcome, CombatOutcome::Victory);
        assert!(rep_lich.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                slot: 0,
                unit,
                ..
            } if unit.name == "Skeleton"
                && unit.pwr == 2
                && unit.hp == 2
                && unit.token_note.as_deref() == Some("[c:↳ From Archer]")
        )));
        // Skeleton must fire Archer's Start-of-turn shot on Turn 2!
        assert!(rep_lich.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::AbilityShot {
                side: CombatSide::You,
                damage: 1,
                label,
                ..
            } if label == "Skeleton Shot"
        )));

        // Golden Lich summons 4/4 Skeleton; Lich vs Lich terminates briskly without token loop
        let rep_ll = fight_queue_clash(
            &[golden_spec_from(&cat, "lich"), spec_from(&cat, "archer")],
            &[spec_from(&cat, "lich"), spec_from(&cat, "archer")],
        );
        assert!(rep_ll.turns > 0 && rep_ll.turns < FATIGUE_START_TURN);
        assert!(rep_ll.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                unit,
                ..
            } if unit.name == "Skeleton" && unit.pwr == 4 && unit.hp == 4
        )));

        // 4. Pack Leader (7/6, Strikes twice, Start of turn: if no Wolf, summon a 5/2 Wolf behind that Strikes twice)
        let rep_pl = fight_queue_clash(
            &[spec_from(&cat, "pack_leader")],
            &[
                CombatUnitSpec::simple("e1", "Imp 1", CardColor::Violet, 1, 7, vec![]),
                CombatUnitSpec::simple("e2", "Imp 2", CardColor::Violet, 1, 7, vec![]),
            ],
        );
        assert_eq!(rep_pl.outcome, CombatOutcome::Victory);
        assert_eq!(rep_pl.turns, 1, "7/6 Pack Leader kills Imp 1 AND spills Strike 2 onto Imp 2!");
        assert!(rep_pl.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                slot: 1,
                unit,
                ..
            } if unit.name == "Wolf"
                && unit.pwr == 5
                && unit.hp == 2
                && unit.token_note.as_deref() == Some("[t:Strikes twice.]")
        )));

        // Golden Pack Leader: summons a 10/4 Wolf with Strikes 3 times note & sweeps 3 enemies in Turn 1!
        let rep_gpl = fight_queue_clash(
            &[golden_spec_from(&cat, "pack_leader")],
            &[
                CombatUnitSpec::simple("e1", "E1", CardColor::Violet, 1, 10, vec![]),
                CombatUnitSpec::simple("e2", "E2", CardColor::Violet, 1, 10, vec![]),
                CombatUnitSpec::simple("e3", "E3", CardColor::Violet, 1, 10, vec![]),
            ],
        );
        assert_eq!(rep_gpl.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gpl.turns, 1);
        assert!(rep_gpl.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                unit,
                ..
            } if unit.name == "Wolf"
                && unit.pwr == 10
                && unit.hp == 4
                && unit.token_note.as_deref() == Some("[t:Strikes 3 times.]")
        )));

        // 5. Runeguard (9/7, Team Armor 1, Start of battle & turn: Hex x1 on enemy front) & Golden (18/14, Armor 2, Hex x2)
        let rep_rg = fight_queue_clash(
            &[spec_from(&cat, "runeguard")],
            &[CombatUnitSpec::simple("e", "Ogre", CardColor::Crimson, 4, 18, vec![])],
        );
        assert_eq!(rep_rg.outcome, CombatOutcome::Victory);
        // Each turn: Ogre 4 PWR - 2 Hex = 2, - 1 Armor = 1 dmg -> takes 2 dmg over 2 turns -> 5 HP left!
        assert_eq!(rep_rg.survivors[0][0].hp, 5);

        let rep_grg = fight_queue_clash(
            &[golden_spec_from(&cat, "runeguard")],
            &[CombatUnitSpec::simple("e", "Ogre", CardColor::Crimson, 5, 18, vec![])],
        );
        assert_eq!(rep_grg.outcome, CombatOutcome::Victory);
        // 5 PWR - 2 Hex = 3, - 2 Golden Armor = 1 dmg -> 13 HP left!
        assert_eq!(rep_grg.survivors[0][0].hp, 13);

        // 6. Battle Mage (5/4, Copy ally ahead's ideas; When ally ahead strikes: deal 2 to enemy front)
        // Behind Dual Wielder: Battle Mage copies Strikes twice AND fires TWO 2-dmg bolts on Turn 1!
        let rep_bm = fight_queue_clash(
            &[spec_from(&cat, "dual_wielder"), spec_from(&cat, "battle_mage")],
            &[CombatUnitSpec::simple("e", "Golem", CardColor::Solar, 1, 8, vec![])],
        );
        assert_eq!(rep_bm.outcome, CombatOutcome::Victory);
        // Strike 1: 2 + 2 bolt = 4; Strike 2: 2 + 2 bolt = 4 -> Golem (8 HP) dies on Turn 1!
        assert_eq!(rep_bm.turns, 1);

        // Golden Battle Mage deals 4 damage per ally-ahead strike
        let rep_gbm = fight_queue_clash(
            &[spec_from(&cat, "dual_wielder"), golden_spec_from(&cat, "battle_mage")],
            &[CombatUnitSpec::simple("e", "Colossus", CardColor::Solar, 1, 12, vec![])],
        );
        assert_eq!(rep_gbm.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gbm.turns, 1, "2*(2+4) = 12 dmg in Turn 1!");

        // 7. Soulwarden (7/4, Shield x2; friendly Shield break -> steal 1 HP + front +2 PWR)
        let rep_sw = fight_queue_clash(
            &[spec_from(&cat, "soulwarden")],
            &[CombatUnitSpec::simple("e", "Titan", CardColor::Crimson, 4, 17, vec![])],
        );
        assert_eq!(rep_sw.outcome, CombatOutcome::Victory);
        // Turn 1: 7 melee (Titan 10), Shield breaks -> steal 1 (Titan 9, SW 5 HP) + buff +2 PWR (SW 9/5)
        // Turn 2: 9 melee kills Titan!
        assert_eq!(rep_sw.turns, 2);
        assert!(rep_sw.survivors[0][0].hp >= 5);

        // Golden Soulwarden (14/8): Shield x2, steals 2 HP and buffs +4 PWR
        let rep_gsw = fight_queue_clash(
            &[golden_spec_from(&cat, "soulwarden")],
            &[CombatUnitSpec::simple("e", "Colossus", CardColor::Crimson, 4, 16, vec![])],
        );
        assert_eq!(rep_gsw.outcome, CombatOutcome::Victory);
        assert_eq!(rep_gsw.turns, 1, "14 melee + 2 Golden steal = 16 in Turn 1!");

        // 8. Doombringer (9/8, Team Vengeance; On strike: deal 3 to enemy back per dead ally)
        let rep_db = fight_queue_clash(
            &[
                CombatUnitSpec::simple("p1", "Pawn 1", CardColor::Violet, 1, 1, vec![]),
                CombatUnitSpec::simple("p2", "Pawn 2", CardColor::Violet, 1, 1, vec![]),
                spec_from(&cat, "doombringer"),
            ],
            &[
                CombatUnitSpec::simple("e1", "Tank", CardColor::Solar, 2, 20, vec![]),
                CombatUnitSpec::simple("e2", "Sniper", CardColor::Cobalt, 1, 6, vec![]),
            ],
        );
        assert_eq!(rep_db.outcome, CombatOutcome::Victory);
        // After Pawn 1 & Pawn 2 die (2 dead allies), Doombringer strikes and deals 3*2 = 6 to Sniper!
        assert!(rep_db.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::AbilityShot {
                side: CombatSide::You,
                damage: 6,
                label,
                ..
            } if label == "Doombringer Wrath"
        )));

        // Golden Doombringer: 6 per dead ally
        let rep_gdb = fight_queue_clash(
            &[
                CombatUnitSpec::simple("p1", "Pawn 1", CardColor::Violet, 1, 1, vec![]),
                golden_spec_from(&cat, "doombringer"),
            ],
            &[
                CombatUnitSpec::simple("e1", "Tank", CardColor::Solar, 2, 20, vec![]),
                CombatUnitSpec::simple("e2", "Sniper", CardColor::Cobalt, 1, 6, vec![]),
            ],
        );
        assert_eq!(rep_gdb.outcome, CombatOutcome::Victory);
        assert!(rep_gdb.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::AbilityShot {
                side: CombatSide::You,
                damage: 6,
                label,
                ..
            } if label == "Doombringer Wrath"
        )));
    }

    #[test]
    fn key_graft_pairings_dual_wielder_berserker_and_egg_cultist_and_vampire_multi_kill() {
        let cat = CoreCatalog::starter();

        // Dual Wielder + Berserker: strikes twice and fires Berserker Cleave (3 dmg to back) TWICE!
        let dw_berk = grafted_spec(&cat, "dual_wielder", "berserker"); // 7/8
        let rep_db = fight_queue_clash(
            &[dw_berk],
            &[
                CombatUnitSpec::simple("e1", "Front", CardColor::Solar, 1, 20, vec![]),
                CombatUnitSpec::simple("e2", "Back", CardColor::Cobalt, 1, 6, vec![]),
            ],
        );
        let cleave_shots = rep_db
            .events
            .iter()
            .filter(|ev| {
                matches!(
                    ev,
                    CombatEvent::AbilityShot {
                        side: CombatSide::You,
                        damage: 3,
                        label,
                        ..
                    } if label == "Berserker Cleave"
                )
            })
            .count();
        assert!(cleave_shots >= 2, "Dual Wielder + Berserker must cleave on both strikes");
        assert_eq!(rep_db.outcome, CombatOutcome::Victory);

        // Dragon Egg + Cultist: sacrifices at Start of battle, buffs allies +3/+2, +2 Gold, AND hatches 5/5 Dragon!
        let egg_cult = grafted_spec(&cat, "dragon_egg", "cultist");
        let rep_ec = fight_queue_clash(
            &[egg_cult, spec_from(&cat, "knight")],
            &[CombatUnitSpec::simple("e", "Foe", CardColor::Crimson, 3, 6, vec![])],
        );
        assert_eq!(rep_ec.outcome, CombatOutcome::Victory);
        assert_eq!(rep_ec.next_shop_bonus_gold[0], 2);
        assert!(rep_ec.events.iter().any(|ev| matches!(
            ev,
            CombatEvent::UnitSummoned {
                side: CombatSide::You,
                slot: 0,
                unit,
                ..
            } if unit.name == "Dragon" && unit.pwr == 5 && unit.hp == 5
        )));

        // Grafted Vampire + Dual Wielder kills 2 weak enemies in Turn 1 -> +2 permanent HP!
        let mut vamp_dw = grafted_spec(&cat, "vampire", "dual_wielder");
        vamp_dw.source_id = 99;
        let rep_vdw = fight_queue_clash(
            &[vamp_dw],
            &[
                CombatUnitSpec::simple("e1", "Imp1", CardColor::Violet, 1, 3, vec![]),
                CombatUnitSpec::simple("e2", "Imp2", CardColor::Violet, 1, 3, vec![]),
            ],
        );
        assert_eq!(rep_vdw.outcome, CombatOutcome::Victory);
        assert_eq!(rep_vdw.turns, 1);
        let total_perm: i32 = rep_vdw.permanent_hp_gains.iter().map(|(_, _, h)| *h).sum();
        assert_eq!(total_perm, 2);
    }

    #[test]
    fn mirrored_lich_does_not_loop_on_skeletons_and_solo_cultist_fights() {
        let cat = CoreCatalog::starter();

        // Mirrored Lich vs Lich must resolve cleanly without Skeletons re-triggering Lich forever.
        let rep_lich = fight_queue_clash(
            &[spec_from(&cat, "knight"), spec_from(&cat, "lich")],
            &[spec_from(&cat, "knight"), spec_from(&cat, "lich")],
        );
        assert!(
            rep_lich.turns < FATIGUE_START_TURN,
            "mirrored Lich must finish before fatigue (took {} turns)",
            rep_lich.turns
        );
        let total_skels = rep_lich
            .events
            .iter()
            .filter(|ev| {
                matches!(
                    ev,
                    CombatEvent::UnitSummoned { unit, .. } if unit.name == "Skeleton"
                )
            })
            .count();
        assert!(
            total_skels <= 4,
            "Lich must only trigger on non-Token enemy deaths (spawned {total_skels})"
        );

        // Solo Cultist on R1 never forfeits: fights as a normal 2/3 unit.
        let rep_solo = fight_queue_clash(
            &[spec_from(&cat, "cultist")],
            &[CombatUnitSpec::simple("e", "Imp", CardColor::Crimson, 1, 2, vec![])],
        );
        assert_eq!(rep_solo.outcome, CombatOutcome::Victory);
        assert_eq!(rep_solo.turns, 1);
        assert_eq!(rep_solo.next_shop_bonus_gold[0], 0);
    }

    #[test]
    fn cultist_plus_cultist_graft_pays_sacrifice_only_once_and_dual_wielder_mirror_draws() {
        let cat = CoreCatalog::starter();

        // Cultist + Cultist graft has TWO StartOfBattleSacrificeBuffAllies abilities, but only ONE
        // living body to sacrifice: it must pay +4/+2 and +2g ONCE, never twice!
        let double_cultist = grafted_spec(&cat, "cultist", "cultist");
        let knight = spec_from(&cat, "knight");
        let rep_cc = fight_queue_clash(
            &[double_cultist, knight],
            &[CombatUnitSpec::simple("e", "Dummy", CardColor::Cobalt, 1, 20, vec![])],
        );
        assert_eq!(
            rep_cc.next_shop_bonus_gold[0], 2,
            "Cultist+Cultist graft must only pay sacrifice once (+2g, not +4g)"
        );
        let sac_buffs = rep_cc
            .events
            .iter()
            .filter(|ev| matches!(ev, CombatEvent::StatBuff { pwr_delta: 3, hp_delta: 2, .. }))
            .count();
        assert_eq!(sac_buffs, 1, "Cultist+Cultist must only buff ally once");

        // Identical Dual Wielder mirror (2/4 vs 2/4) must resolve extra strikes simultaneously and Draw!
        let rep_dw = fight_queue_clash(
            &[spec_from(&cat, "dual_wielder")],
            &[spec_from(&cat, "dual_wielder")],
        );
        assert_eq!(
            rep_dw.outcome,
            CombatOutcome::Draw,
            "Identical Dual Wielder mirror must Draw with zero seat-1 bias"
        );
        assert_eq!(rep_dw.turns, 1);

        // Identical Archer+Captain mirror (6/8 vs 6/8 -> 1 HP after Turn 1 -> Start-of-Turn shots
        // fire from a shared pre-phase snapshot and MUST Draw with zero seat-1 bias!)
        let ac = grafted_spec(&cat, "archer", "captain");
        let mut ac_you = ac.clone();
        ac_you.hp = 7; // 6/7 -> T1: 1 shot (6) + 5 melee (Armor 1) = 1 HP left -> T2 Start-of-Turn simultaneous shots!
        let ac_enemy = ac_you.clone();
        let rep_ac = fight_queue_clash(&[ac_you], &[ac_enemy]);
        assert_eq!(
            rep_ac.outcome,
            CombatOutcome::Draw,
            "Archer+Captain mirror must Draw symmetrically on Start-of-Turn shots"
        );

        // Golden Apprentice grafted onto a NON-Golden host must still grant +2/+2 on inherit!
        let knight_def = cat.card("knight").unwrap();
        let app_def = cat.card("apprentice").unwrap();
        let mut abilities = knight_def.combat_abilities_for(false);
        abilities.extend(app_def.combat_abilities_for(true)); // Golden Apprentice -> +2/+2!
        let grafted_non_golden = CombatUnitSpec {
            source_id: 99,
            card_id: "knight".into(),
            name: "Knight".into(),
            graft_card_id: Some("apprentice".into()),
            graft_name: Some("Apprentice".into()),
            primary: CardColor::Solar,
            secondary: Some(CardColor::Cobalt),
            golden: false, // Host is NOT Golden!
            pwr: 12,
            hp: 12,
            auras: UnitAuras::ZERO,
            abilities,
            is_token: false,
            is_skeleton: false,
        };
        let pawn = CombatUnitSpec::simple("p", "Pawn", CardColor::Solar, 1, 1, vec![]);
        let rep_ga = fight_queue_clash(
            &[pawn, grafted_non_golden],
            &[CombatUnitSpec::simple("e", "Foe", CardColor::Crimson, 2, 10, vec![])],
        );
        assert_eq!(rep_ga.outcome, CombatOutcome::Victory);
        assert!(
            rep_ga.events.iter().any(|ev| matches!(
                ev,
                CombatEvent::StatBuff {
                    pwr_delta: 2,
                    hp_delta: 2,
                    ..
                }
            )),
            "Golden Apprentice grafted onto non-Golden host must grant +2/+2 on inherit"
        );
    }

    #[test]
    fn team_armor_takes_max_not_sum_and_aura_charges_cap_cleanly() {
        let cat = CoreCatalog::starter();

        // Two normal Captains provide Team Armor 1 (max, not sum 2): 4 PWR deals 3 dmg, not 2!
        let guard = CombatUnitSpec::simple("g", "Guard", CardColor::Solar, 10, 5, vec![]);
        let rep = fight_queue_clash(
            &[guard, spec_from(&cat, "captain"), spec_from(&cat, "captain")],
            &[CombatUnitSpec::simple("e", "Striker", CardColor::Crimson, 4, 4, vec![])],
        );
        assert_eq!(rep.outcome, CombatOutcome::Victory);
        assert_eq!(rep.survivors[0][0].hp, 2, "two Captains must reduce 4 dmg by 1 (to 3), leaving 2 HP");

        // UnitAuras caps Shield at 2 and Thorns/Hex at 3 cleanly.
        let mut a = UnitAuras::ZERO;
        a.add(UnitAuraKind::Shield, 10);
        a.add(UnitAuraKind::Thorns, 10);
        a.add(UnitAuraKind::Hex, 10);
        assert_eq!(a.shield, crate::core_cards::MAX_SHIELD_CHARGES);
        assert_eq!(a.thorns, crate::core_cards::MAX_UNIT_AURA_CHARGES);
        assert_eq!(a.hex, crate::core_cards::MAX_UNIT_AURA_CHARGES);
    }
}
