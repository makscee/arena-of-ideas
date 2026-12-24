//! Ability Chains causal combat & continuation engine (`makscee/games#153`, `#154`, `#157`).
//!
//! Core invariants:
//! - Front pair strikes first from a simultaneous snapshot; `AfterStrike` requires survival.
//! - Every ability declares the actual [`ContinuationEvent`] (kind + [`Participants`] on both sides)
//!   that passes control to the next link in the chain — zero pair-specific recipes.
//! - Every landed hit continues, even when lethal or fully absorbed by Shield. No hit means no
//!   impact continuation.
//! - `Plague` infection resolves on lethal contact in time for death so the marked enemy's death
//!   immediately raises a friendly `1/4 Skeleton` whose strikes carry any remaining delayed links.
//! - Reverse order matters: `Plague -> Magic Missile` does not fire the missile on infection; it
//!   waits for the resulting `Skeleton` to strike and starts a fresh chain on each strike.
//! - Fielded team-wide upgrades apply to all allied casts (including inside chains) while their
//!   donor unit is alive on the battlefield (and survive fusion even when another condition wins).
//! - Simultaneous reaction waves execute against a wave-start snapshot using per-side overlays and
//!   per-side RNG streams, preserving exact 0% seat-swap asymmetry across all ten abilities.
//! - Causal repeat protection blocks a unit from reacting twice on the same causal path, with
//!   symmetric per-side reaction budgets and quadratic Turn 21+ fatigue guaranteeing termination.
use crate::{
    chains::{
        fusion::{AbilityLink, ChainUnit},
        roster::{AbilityColor, CastingCondition, ConditionTarget, ConditionTrigger},
    },
    duel::{Creature, Outcome, SUMMON_LIMIT},
    rng::Rng,
    run::ResultKind,
    tier_one::Slot,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MAX_ROUNDS: usize = 256;
pub const MAX_WAVES_PER_ROUND: usize = 32;
pub const MAX_CHAIN_DEPTH: usize = 32;
pub const MAX_REACTIONS_PER_SIDE_PER_WAVE: usize = 1024;
pub const FATIGUE_START: usize = 20;

/// Both-sides participants declared by an ability's continuation event.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Participants {
    /// Primary recipient / focus of the continuation event (e.g. struck enemy, summoned creature, returned unit).
    pub primary: Slot,
    /// Secondary participant on the opposing or acting side (e.g. caster, attacker, swapped partner).
    pub secondary: Option<Slot>,
    /// Friendly carrier owning this branch (prioritized by `BoneCannon`; e.g. summoned creature or Skeleton).
    pub carrier: Option<Slot>,
}

impl Participants {
    /// Resolve the opposing-side participant from this continuation event for hostile links.
    pub fn opposing_for(self, owner_side: usize) -> Option<Slot> {
        if self.primary.0 != owner_side {
            Some(self.primary)
        } else {
            self.secondary.filter(|s| s.0 != owner_side)
        }
    }

    /// Resolve the friendly-side participant from this continuation event for friendly links.
    pub fn friendly_for(self, owner_side: usize) -> Option<Slot> {
        self.carrier
            .filter(|c| c.0 == owner_side)
            .or_else(|| (self.primary.0 == owner_side).then_some(self.primary))
            .or_else(|| self.secondary.filter(|s| s.0 == owner_side))
    }
}

/// The actual combat event passing control from one link in a chain to the next.
/// No pair-specific recipes: every ability emits one of these declared events.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContinuationKind {
    Hit {
        damage_dealt: u16,
        absorbed: u16,
        lethal: bool,
    },
    PlagueSkeletonStrike,
    ShieldAbsorbed {
        absorbed: u16,
    },
    BetrayHit {
        damage_dealt: u16,
        absorbed: u16,
        lethal: bool,
    },
    SwapExchange,
    FeastStolen {
        stolen: u16,
    },
    SummonArrived,
    BoneCannonSacrifice {
        sacrificed_hp: u16,
    },
    BoneCannonShardHit {
        damage_dealt: u16,
        absorbed: u16,
        lethal: bool,
    },
    RebirthReturned {
        hp: u16,
    },
}

/// Complete continuation handoff produced by executing a link.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ContinuationEvent {
    pub kind: ContinuationKind,
    pub participants: Participants,
}

/// General recipient role declared by each ability when receiving a [`ContinuationEvent`] (`link_index > 0`).
/// Eliminates all pair-specific recipes: each ability binds only to its own role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ContinuationRole {
    /// Targets the opposing-side participant (MagicMissile, Ricochet, Plague, Betray, Swap, Feast).
    Opposing,
    /// Targets the friendly-side participant (Shield, Rebirth).
    Friendly,
    /// Sacrifices the friendly branch carrier (BoneCannon).
    FriendlyCarrier,
    /// Spawns a new friendly creature on arrival/hit (Summon).
    SpawnFriendly,
}

fn ability_continuation_role(ability: AbilityColor) -> ContinuationRole {
    match ability {
        AbilityColor::MagicMissile
        | AbilityColor::Ricochet
        | AbilityColor::Plague
        | AbilityColor::Betray
        | AbilityColor::Swap
        | AbilityColor::Feast => ContinuationRole::Opposing,
        AbilityColor::Shield | AbilityColor::Rebirth => ContinuationRole::Friendly,
        AbilityColor::BoneCannon => ContinuationRole::FriendlyCarrier,
        AbilityColor::Summon => ContinuationRole::SpawnFriendly,
    }
}

/// Whether `ability` acts on a sacrifice-only continuation (when 0 shard hits landed).
/// Only dead-unit recovery (`Rebirth`) acts on a sacrifice-only event with no landed hit.
fn accepts_sacrifice_only(ability: AbilityColor) -> bool {
    matches!(ability, AbilityColor::Rebirth)
}

/// Structured causal record for playback, UI explanations, and automated Walk assertions.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CausalEventRecord {
    pub round: usize,
    pub wave: usize,
    pub chain_id: u64,
    pub link_index: usize,
    pub owner: Slot,
    pub source: Slot,
    pub target: Slot,
    pub ability: AbilityColor,
    pub strength: u16,
    pub cause_summary: String,
    pub continuation: Option<ContinuationKind>,
    pub lethal_contact: bool,
    pub absorbed_contact: bool,
    pub delayed: bool,
    pub raised_skeleton: Option<Slot>,
}

/// Snapshot of one unit on the battlefield for a wave / round.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CombatUnitSnapshot {
    pub slot: Slot,
    pub name: String,
    pub portrait: String,
    pub portraits: Vec<String>,
    pub base_power: u16,
    pub base_health: u16,
    pub power: u16,
    pub health: u16,
    pub shield: u16,
    pub plague: u16,
    pub feast_mark: u16,
    pub rebirth_hp: u16,
    pub alive: bool,
    pub is_skeleton: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainBoardSnapshot {
    pub units: [Vec<CombatUnitSnapshot>; 2],
    pub order: [Vec<usize>; 2],
}

impl ChainBoardSnapshot {
    pub fn living(&self, side: usize) -> impl Iterator<Item = Slot> + '_ {
        self.order[side]
            .iter()
            .copied()
            .filter(move |&id| self.units[side].get(id).is_some_and(|u| u.alive))
            .map(move |id| Slot(side, id))
    }

    pub fn get(&self, Slot(side, id): Slot) -> Option<&CombatUnitSnapshot> {
        self.units[side].get(id)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainSummonRecord {
    pub slot: Slot,
    pub name: String,
    pub portrait: String,
    pub power: u16,
    pub health: u16,
    pub summoner: Slot,
    pub cause: String,
    pub is_skeleton: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainWave {
    pub wave_index: usize,
    pub events: Vec<CausalEventRecord>,
    pub summons: Vec<ChainSummonRecord>,
    pub after: ChainBoardSnapshot,
    pub turn_end_tick: bool,
    pub fatigue_level: Option<u16>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainRound {
    pub round_index: usize,
    pub front: [usize; 2],
    pub outcome: ChainStrikeOutcome,
    pub before: ChainBoardSnapshot,
    pub struck: ChainBoardSnapshot,
    pub waves: Vec<ChainWave>,
    pub stalled: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainStrikeOutcome {
    pub before: [Creature; 2],
    pub after: [Creature; 2],
    pub damage: [u16; 2],
    pub absorbed: [u16; 2],
    pub fell: [bool; 2],
    pub stepped_up: [bool; 2],
}

impl ChainStrikeOutcome {
    pub fn to_duel_outcome(self) -> Outcome {
        Outcome {
            before: self.before,
            after: self.after,
            damage: self.damage,
            fell: self.fell,
            stepped_up: self.stepped_up,
        }
    }
}

/// Complete deterministic result of an Ability Chains battle.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainBattleLog {
    pub seed: u32,
    pub rounds: Vec<ChainRound>,
    pub outcome: ResultKind,
    pub causal_trace: Vec<CausalEventRecord>,
}

impl ChainBattleLog {
    pub fn final_board(&self) -> Option<&ChainBoardSnapshot> {
        self.rounds.last().map(|r| {
            r.waves
                .last()
                .map_or(&r.struck, |w| &w.after)
        })
    }
}

/// Delayed continuation waiting for a future combat event (Plague Skeleton strike, Shield absorb, Feast prey strike, Rebirth return).
#[derive(Clone, Debug)]
struct DelayedLinkChain {
    owner: Slot,
    chain_id: u64,
    next_link_index: usize,
    remaining: Vec<AbilityLink>,
    cause_prefix: String,
}

#[derive(Clone, Debug)]
struct ShieldGrant {
    remaining: u16,
    delayed: Option<DelayedLinkChain>,
}

#[derive(Clone, Debug)]
struct FeastMark {
    caster_side: usize,
    owner: Slot,
    chain_id: u64,
    link_index: usize,
    amount: u16,
    delayed: Option<DelayedLinkChain>,
}

#[derive(Clone, Debug)]
struct LiveUnit {
    slot: Slot,
    name: String,
    portrait: String,
    portraits: Vec<String>,
    base_power: u16,
    base_health: u16,
    power: u16,
    health: u16,
    condition: Option<CastingCondition>,
    chain: Vec<AbilityLink>,
    upgrades: Vec<(AbilityColor, u16)>,
    shield_grants: Vec<ShieldGrant>,
    plague: u16,
    plague_old: u16,
    /// Chains waiting for this Plague-marked unit to die and transfer onto its raised Skeleton.
    plague_chains: Vec<DelayedLinkChain>,
    /// Chains attached to a raised Skeleton that fire on each Skeleton strike.
    skeleton_strike_chains: Vec<DelayedLinkChain>,
    /// Feast marks waiting for an ally of the Feast caster to strike this prey.
    feast_marks: Vec<FeastMark>,
    /// Pending Rebirth (at most once per life).
    rebirth_hp: u16,
    rebirth_used: bool,
    rebirth_chains: Vec<DelayedLinkChain>,
    is_skeleton: bool,
    death_processed: bool,
}

impl LiveUnit {
    fn from_chain_unit(slot: Slot, u: &ChainUnit) -> Self {
        Self {
            slot,
            name: u.display_name(),
            portrait: u.primary_portrait().to_owned(),
            portraits: u.portraits.clone(),
            base_power: u.power,
            base_health: u.health,
            power: u.power,
            health: u.health,
            condition: Some(u.condition),
            chain: u.chain.clone(),
            upgrades: u
                .upgrades
                .iter()
                .map(|up| (up.ability, up.bonus_strength))
                .collect(),
            shield_grants: Vec::new(),
            plague: 0,
            plague_old: 0,
            plague_chains: Vec::new(),
            skeleton_strike_chains: Vec::new(),
            feast_marks: Vec::new(),
            rebirth_hp: 0,
            rebirth_used: false,
            rebirth_chains: Vec::new(),
            is_skeleton: false,
            death_processed: false,
        }
    }

    fn skeleton(slot: Slot, on_strike_chains: Vec<DelayedLinkChain>) -> Self {
        Self {
            slot,
            name: "Skeleton".into(),
            portrait: "Skeleton".into(),
            portraits: vec!["Skeleton".into()],
            base_power: 1,
            base_health: 4,
            power: 1,
            health: 4,
            condition: None,
            chain: Vec::new(),
            upgrades: Vec::new(),
            shield_grants: Vec::new(),
            plague: 0,
            plague_old: 0,
            plague_chains: Vec::new(),
            skeleton_strike_chains: on_strike_chains,
            feast_marks: Vec::new(),
            rebirth_hp: 0,
            rebirth_used: false,
            rebirth_chains: Vec::new(),
            is_skeleton: true,
            death_processed: false,
        }
    }

    fn summoned_token(slot: Slot, hp: u16) -> Self {
        Self {
            slot,
            name: "Treant".into(),
            portrait: "Treant".into(),
            portraits: vec!["Treant".into()],
            base_power: 1,
            base_health: hp.max(1),
            power: 1,
            health: hp.max(1),
            condition: None,
            chain: Vec::new(),
            upgrades: Vec::new(),
            shield_grants: Vec::new(),
            plague: 0,
            plague_old: 0,
            plague_chains: Vec::new(),
            skeleton_strike_chains: Vec::new(),
            feast_marks: Vec::new(),
            rebirth_hp: 0,
            rebirth_used: false,
            rebirth_chains: Vec::new(),
            is_skeleton: false,
            death_processed: false,
        }
    }

    fn alive(&self) -> bool {
        self.health > 0
    }

    fn total_shield(&self) -> u16 {
        self.shield_grants
            .iter()
            .map(|g| g.remaining)
            .fold(0u16, u16::saturating_add)
    }

    fn total_feast(&self) -> u16 {
        self.feast_marks
            .iter()
            .map(|m| m.amount)
            .fold(0u16, u16::saturating_add)
    }

    fn snapshot(&self) -> CombatUnitSnapshot {
        CombatUnitSnapshot {
            slot: self.slot,
            name: self.name.clone(),
            portrait: self.portrait.clone(),
            portraits: self.portraits.clone(),
            base_power: self.base_power,
            base_health: self.base_health,
            power: self.power,
            health: self.health,
            shield: self.total_shield(),
            plague: self.plague,
            feast_mark: self.total_feast(),
            rebirth_hp: self.rebirth_hp,
            alive: self.alive(),
            is_skeleton: self.is_skeleton,
        }
    }
}

struct BattleState {
    units: [Vec<LiveUnit>; 2],
    order: [Vec<usize>; 2],
    summons_by_side: [usize; 2],
    side_rng: [Rng; 2],
    next_chain_id: u64,
    all_causal: Vec<CausalEventRecord>,
}

impl BattleState {
    fn new(teams: &[Vec<ChainUnit>; 2], side_seeds: [u32; 2]) -> Self {
        let units = [0, 1].map(|side| {
            teams[side]
                .iter()
                .enumerate()
                .map(|(id, u)| LiveUnit::from_chain_unit(Slot(side, id), u))
                .collect::<Vec<_>>()
        });
        let order = [
            (0..units[0].len()).collect(),
            (0..units[1].len()).collect(),
        ];
        let side_rng = [
            Rng::new(u64::from(side_seeds[0]).wrapping_add(0x9E37_79B9_7F4A_7C15)),
            Rng::new(u64::from(side_seeds[1]).wrapping_add(0x9E37_79B9_7F4A_7C15)),
        ];
        Self {
            units,
            order,
            summons_by_side: [0, 0],
            side_rng,
            next_chain_id: 1,
            all_causal: Vec::new(),
        }
    }

    fn snapshot(&self) -> ChainBoardSnapshot {
        ChainBoardSnapshot {
            units: [
                self.units[0].iter().map(LiveUnit::snapshot).collect(),
                self.units[1].iter().map(LiveUnit::snapshot).collect(),
            ],
            order: self.order.clone(),
        }
    }

    fn unit(&self, slot: Slot) -> Option<&LiveUnit> {
        self.units[slot.0].get(slot.1)
    }

    fn unit_mut(&mut self, slot: Slot) -> Option<&mut LiveUnit> {
        self.units[slot.0].get_mut(slot.1)
    }

    fn living(&self, side: usize) -> Vec<Slot> {
        self.order[side]
            .iter()
            .copied()
            .filter(|&id| self.units[side].get(id).is_some_and(LiveUnit::alive))
            .map(|id| Slot(side, id))
            .collect()
    }

    fn front(&self, side: usize) -> Option<Slot> {
        self.order[side]
            .iter()
            .copied()
            .find(|&id| self.units[side].get(id).is_some_and(LiveUnit::alive))
            .map(|id| Slot(side, id))
    }

    fn alloc_chain_id(&mut self) -> u64 {
        let id = self.next_chain_id;
        self.next_chain_id += 1;
        id
    }

    /// Snapshot fielded team-wide upgrades per `(side, ability_index)` from living donors.
    fn wave_upgrades(&self) -> [[u16; 10]; 2] {
        let mut table = [[0u16; 10]; 2];
        for (side, row) in table.iter_mut().enumerate() {
            for u in &self.units[side] {
                if !u.alive() {
                    continue;
                }
                for &(ab, bonus) in &u.upgrades {
                    let idx = ability_index(ab);
                    row[idx] = row[idx].saturating_add(bonus);
                }
            }
        }
        table
    }

    /// Apply damage through FIFO `shield_grants`.
    /// Returns `(direct_damage, total_absorbed, became_lethal, triggered_grant_absorptions)`.
    fn apply_damage_with_grants(
        &mut self,
        target: Slot,
        amount: u16,
    ) -> (u16, u16, bool, Vec<(u16, Option<DelayedLinkChain>)>) {
        let Some(u) = self.unit_mut(target) else {
            return (0, 0, false, Vec::new());
        };
        let was_alive = u.alive();
        let mut left = amount;
        let mut total_absorbed = 0u16;
        let mut triggered = Vec::new();
        for grant in &mut u.shield_grants {
            if left == 0 {
                break;
            }
            if grant.remaining == 0 {
                continue;
            }
            let take = grant.remaining.min(left);
            grant.remaining -= take;
            left -= take;
            total_absorbed = total_absorbed.saturating_add(take);
            triggered.push((take, grant.delayed.clone()));
        }
        u.shield_grants.retain(|g| g.remaining > 0);
        let direct = left;
        u.health = u.health.saturating_sub(direct);
        let lethal = was_alive && !u.alive();
        (direct, total_absorbed, lethal, triggered)
    }

    fn spawn_front_skeleton(
        &mut self,
        side: usize,
        on_strike_chains: Vec<DelayedLinkChain>,
        summoner: Slot,
        cause: String,
        wave_summons: &mut Vec<ChainSummonRecord>,
    ) -> Option<Slot> {
        if self.summons_by_side[side] >= SUMMON_LIMIT {
            return None;
        }
        let id = self.units[side].len();
        let slot = Slot(side, id);
        let skel = LiveUnit::skeleton(slot, on_strike_chains);
        self.units[side].push(skel);
        self.order[side].insert(0, id);
        self.summons_by_side[side] += 1;
        wave_summons.push(ChainSummonRecord {
            slot,
            name: "Skeleton".into(),
            portrait: "Skeleton".into(),
            power: 1,
            health: 4,
            summoner,
            cause,
            is_skeleton: true,
        });
        Some(slot)
    }
}

fn ability_index(ab: AbilityColor) -> usize {
    match ab {
        AbilityColor::MagicMissile => 0,
        AbilityColor::Ricochet => 1,
        AbilityColor::Plague => 2,
        AbilityColor::Shield => 3,
        AbilityColor::Betray => 4,
        AbilityColor::Swap => 5,
        AbilityColor::Feast => 6,
        AbilityColor::Summon => 7,
        AbilityColor::BoneCannon => 8,
        AbilityColor::Rebirth => 9,
    }
}

#[derive(Clone, Debug)]
enum BattleEvent {
    AfterStrike {
        striker: Slot,
        opponent: Slot,
        causal_path: Vec<Slot>,
    },
    Death {
        fallen: Slot,
        killer: Option<Slot>,
        causal_path: Vec<Slot>,
    },
    Summon {
        summoned: Slot,
        summoner: Slot,
        causal_path: Vec<Slot>,
    },
    Damage {
        victim: Slot,
        attacker: Option<Slot>,
        causal_path: Vec<Slot>,
    },
}

#[derive(Clone, Debug)]
struct QueuedActivation {
    owner: Slot,
    chain_id: u64,
    link_index: usize,
    links: Vec<AbilityLink>,
    source: Slot,
    /// Explicit initial target (for `link_index == 0`) or continuation recipient (`link_index > 0`).
    target: Slot,
    /// Full continuation event when continuing from an earlier link (`link_index > 0`).
    incoming: Option<ContinuationEvent>,
    carrier: Option<Slot>,
    cause_summary: String,
    causal_path: Vec<Slot>,
}

/// Immutable board snapshot captured at the start of a simultaneous reaction wave.
struct WaveStartSnapshot {
    hp: [Vec<u16>; 2],
    power: [Vec<u16>; 2],
    shield: [Vec<u16>; 2],
    rebirth_used: [Vec<bool>; 2],
    death_processed: [Vec<bool>; 2],
    names: [Vec<String>; 2],
    order: [Vec<usize>; 2],
    living: [Vec<Slot>; 2],
    upgrades: [[u16; 10]; 2],
    unit_counts: [usize; 2],
    summons_by_side: [usize; 2],
}

impl WaveStartSnapshot {
    fn capture(state: &BattleState) -> Self {
        let hp = [0, 1].map(|s| state.units[s].iter().map(|u| u.health).collect());
        let power = [0, 1].map(|s| state.units[s].iter().map(|u| u.power).collect());
        let shield = [0, 1].map(|s| state.units[s].iter().map(LiveUnit::total_shield).collect());
        let rebirth_used = [0, 1].map(|s| state.units[s].iter().map(|u| u.rebirth_used).collect());
        let death_processed =
            [0, 1].map(|s| state.units[s].iter().map(|u| u.death_processed).collect());
        let names = [0, 1].map(|s| state.units[s].iter().map(|u| u.name.clone()).collect());
        let living = [state.living(0), state.living(1)];
        Self {
            hp,
            power,
            shield,
            rebirth_used,
            death_processed,
            names,
            order: state.order.clone(),
            living,
            upgrades: state.wave_upgrades(),
            unit_counts: [state.units[0].len(), state.units[1].len()],
            summons_by_side: state.summons_by_side,
        }
    }

    fn front(&self, side: usize) -> Option<Slot> {
        self.living[side].first().copied()
    }

    fn hp_of(&self, Slot(s, i): Slot) -> u16 {
        self.hp[s].get(i).copied().unwrap_or(0)
    }

    fn power_of(&self, Slot(s, i): Slot) -> u16 {
        self.power[s].get(i).copied().unwrap_or(0)
    }

    fn shield_of(&self, Slot(s, i): Slot) -> u16 {
        self.shield[s].get(i).copied().unwrap_or(0)
    }

    fn alive_at_start(&self, slot: Slot) -> bool {
        self.hp_of(slot) > 0
    }
}

/// One staged damage hit emitted by a side's overlay during a simultaneous wave.
#[derive(Clone, Debug)]
struct StagedHit {
    target: Slot,
    attacker: Option<Slot>,
    amount: u16,
    causal_path: Vec<Slot>,
}

/// Per-side wave overlay: reads `WaveStartSnapshot` + its own staged mutations,
/// completely isolated from the opposing side's concurrent wave execution.
struct SideOverlay {
    side: usize,
    overlay_order: [Vec<usize>; 2],
    damage_dealt: HashMap<Slot, u16>,
    shield_consumed: HashMap<Slot, u16>,
    sacrificed: HashSet<Slot>,
    reborn: HashMap<Slot, u16>,
    reborn_ever: HashSet<Slot>,
    rebirth_used: HashSet<Slot>,
    summons: Vec<LiveUnit>,
    summon_records: Vec<ChainSummonRecord>,
    staged_hits: Vec<StagedHit>,
    new_shield_grants: Vec<(Slot, ShieldGrant)>,
    new_plague: Vec<(Slot, u16, Option<DelayedLinkChain>)>,
    new_feast: Vec<(Slot, FeastMark)>,
    armed_rebirth: Vec<(Slot, u16, Option<DelayedLinkChain>)>,
    swaps: Vec<(usize, usize, usize)>,
    summon_events: Vec<(Slot, Slot, Vec<Slot>)>,
    sacrifice_deaths: Vec<(Slot, Option<Slot>, Vec<Slot>)>,
    events: Vec<CausalEventRecord>,
    reactions_executed: usize,
}

impl SideOverlay {
    fn new(side: usize, start: &WaveStartSnapshot) -> Self {
        Self {
            side,
            overlay_order: start.order.clone(),
            damage_dealt: HashMap::new(),
            shield_consumed: HashMap::new(),
            sacrificed: HashSet::new(),
            reborn: HashMap::new(),
            reborn_ever: HashSet::new(),
            rebirth_used: HashSet::new(),
            summons: Vec::new(),
            summon_records: Vec::new(),
            staged_hits: Vec::new(),
            new_shield_grants: Vec::new(),
            new_plague: Vec::new(),
            new_feast: Vec::new(),
            armed_rebirth: Vec::new(),
            swaps: Vec::new(),
            summon_events: Vec::new(),
            sacrifice_deaths: Vec::new(),
            events: Vec::new(),
            reactions_executed: 0,
        }
    }

    fn unit_exists(&self, start: &WaveStartSnapshot, Slot(s, i): Slot) -> bool {
        if i < start.unit_counts[s] {
            true
        } else {
            s == self.side && (i - start.unit_counts[s]) < self.summons.len()
        }
    }

    fn unit_name<'a>(&'a self, start: &'a WaveStartSnapshot, Slot(s, i): Slot) -> &'a str {
        if i < start.unit_counts[s] {
            start.names[s].get(i).map_or("unit", String::as_str)
        } else if s == self.side {
            self.summons
                .get(i - start.unit_counts[s])
                .map_or("Summon", |u| u.name.as_str())
        } else {
            "unit"
        }
    }

    fn unit_power(&self, start: &WaveStartSnapshot, Slot(s, i): Slot) -> u16 {
        if i < start.unit_counts[s] {
            start.power_of(Slot(s, i))
        } else if s == self.side {
            self.summons
                .get(i - start.unit_counts[s])
                .map_or(0, |u| u.power)
        } else {
            0
        }
    }

    fn base_hp(&self, start: &WaveStartSnapshot, Slot(s, i): Slot) -> u16 {
        if i < start.unit_counts[s] {
            start.hp_of(Slot(s, i))
        } else if s == self.side {
            self.summons
                .get(i - start.unit_counts[s])
                .map_or(0, |u| u.health)
        } else {
            0
        }
    }

    /// Current HP inside this side's overlay (accounts for own-side damage, sacrifice, and immediate Rebirth).
    fn overlay_hp(&self, start: &WaveStartSnapshot, slot: Slot) -> u16 {
        if self.sacrificed.contains(&slot) {
            return 0;
        }
        if let Some(&rhp) = self.reborn.get(&slot) {
            return rhp;
        }
        let base = self.base_hp(start, slot);
        let dmg = self.damage_dealt.get(&slot).copied().unwrap_or(0);
        base.saturating_sub(dmg)
    }

    fn overlay_alive(&self, start: &WaveStartSnapshot, slot: Slot) -> bool {
        self.overlay_hp(start, slot) > 0
    }

    /// Whether `slot` is eligible to be targeted as living by an initial/wave-start hit
    /// (alive at wave start, or summoned/reborn in this overlay).
    fn targetable_alive(&self, start: &WaveStartSnapshot, slot: Slot) -> bool {
        if self.sacrificed.contains(&slot) {
            return false;
        }
        if self.reborn.contains_key(&slot) {
            return true;
        }
        if slot.1 < start.unit_counts[slot.0] {
            start.alive_at_start(slot)
        } else {
            slot.0 == self.side && (slot.1 - start.unit_counts[slot.0]) < self.summons.len()
        }
    }

    fn is_death_processed(&self, start: &WaveStartSnapshot, slot: Slot) -> bool {
        if self.reborn_ever.contains(&slot) {
            return false;
        }
        if slot.1 < start.unit_counts[slot.0] {
            start.death_processed[slot.0][slot.1]
        } else {
            false
        }
    }

    fn is_rebirth_used(&self, start: &WaveStartSnapshot, slot: Slot) -> bool {
        if self.rebirth_used.contains(&slot) {
            return true;
        }
        if slot.1 < start.unit_counts[slot.0] {
            start.rebirth_used[slot.0][slot.1]
        } else {
            false
        }
    }

    fn remaining_wave_shield(&self, start: &WaveStartSnapshot, slot: Slot) -> u16 {
        let base = if slot.1 < start.unit_counts[slot.0] {
            start.shield_of(slot)
        } else {
            0
        };
        let used = self.shield_consumed.get(&slot).copied().unwrap_or(0);
        base.saturating_sub(used)
    }

    fn overlay_living(&self, start: &WaveStartSnapshot, side: usize) -> Vec<Slot> {
        self.overlay_order[side]
            .iter()
            .copied()
            .map(|id| Slot(side, id))
            .filter(|&s| self.overlay_alive(start, s))
            .collect()
    }

    /// Stage a hit against `target` in this overlay and return `(direct, absorbed, lethal)`.
    fn stage_hit(
        &mut self,
        start: &WaveStartSnapshot,
        target: Slot,
        attacker: Option<Slot>,
        amount: u16,
        causal_path: Vec<Slot>,
    ) -> (u16, u16, bool) {
        let hp_before = self.overlay_hp(start, target);
        let sh = self.remaining_wave_shield(start, target);
        let absorbed = sh.min(amount);
        if absorbed > 0 {
            *self.shield_consumed.entry(target).or_insert(0) += absorbed;
        }
        let direct = amount - absorbed;
        if direct > 0 {
            *self.damage_dealt.entry(target).or_insert(0) += direct;
        }
        self.staged_hits.push(StagedHit {
            target,
            attacker,
            amount,
            causal_path,
        });
        let lethal = hp_before > 0 && hp_before <= direct;
        (direct, absorbed, lethal)
    }

    fn spawn_summon(
        &mut self,
        start: &WaveStartSnapshot,
        hp: u16,
        summoner: Slot,
        cause: String,
    ) -> Option<Slot> {
        if start.summons_by_side[self.side] + self.summons.len() >= SUMMON_LIMIT {
            return None;
        }
        let id = start.unit_counts[self.side] + self.summons.len();
        let slot = Slot(self.side, id);
        self.summons.push(LiveUnit::summoned_token(slot, hp));
        self.overlay_order[self.side].insert(0, id);
        self.summon_records.push(ChainSummonRecord {
            slot,
            name: "Treant".into(),
            portrait: "Treant".into(),
            power: 1,
            health: hp.max(1),
            summoner,
            cause,
            is_skeleton: false,
        });
        Some(slot)
    }
}

fn resolve_condition_target(
    start: &WaveStartSnapshot,
    rng: &mut Rng,
    owner: Slot,
    target: ConditionTarget,
    event: &BattleEvent,
) -> Option<Slot> {
    let enemy_side = 1 - owner.0;
    match target {
        ConditionTarget::SelfUnit => Some(owner),
        ConditionTarget::Opponent => match *event {
            BattleEvent::AfterStrike { opponent, .. } => Some(opponent),
            _ => start.front(enemy_side),
        },
        ConditionTarget::Killer => match *event {
            BattleEvent::Death { killer, .. } => killer,
            _ => None,
        },
        ConditionTarget::FallenAlly => match *event {
            BattleEvent::Death { fallen, .. } if fallen.0 == owner.0 => Some(fallen),
            _ => None,
        },
        ConditionTarget::FallenEnemy => match *event {
            BattleEvent::Death { fallen, .. } if fallen.0 == enemy_side => Some(fallen),
            _ => None,
        },
        ConditionTarget::FrontAlly => start.front(owner.0),
        ConditionTarget::FrontEnemy => start.front(enemy_side),
        ConditionTarget::LastAlly => start.living[owner.0].last().copied(),
        ConditionTarget::LastEnemy => start.living[enemy_side].last().copied(),
        ConditionTarget::RandomEnemy => {
            let living = &start.living[enemy_side];
            if living.is_empty() {
                None
            } else {
                let idx = rng.gen_range(living.len());
                Some(living[idx])
            }
        }
        ConditionTarget::RandomAlly => {
            let living = &start.living[owner.0];
            if living.is_empty() {
                None
            } else {
                let idx = rng.gen_range(living.len());
                Some(living[idx])
            }
        }
        ConditionTarget::SummonedUnit => match *event {
            BattleEvent::Summon { summoned, .. } => Some(summoned),
            _ => None,
        },
        ConditionTarget::Summoner => match *event {
            BattleEvent::Summon { summoner, .. } => Some(summoner),
            _ => None,
        },
        ConditionTarget::Attacker => match *event {
            BattleEvent::Damage { attacker, .. } => attacker,
            _ => None,
        },
        ConditionTarget::Victim => match *event {
            BattleEvent::Damage { victim, .. } => Some(victim),
            _ => None,
        },
        ConditionTarget::HighestHpEnemy => {
            let mut best: Option<(Slot, u16)> = None;
            for &s in &start.living[enemy_side] {
                let hp = start.hp_of(s);
                if best.is_none_or(|(_, b)| hp > b) {
                    best = Some((s, hp));
                }
            }
            best.map(|(s, _)| s)
        }
        ConditionTarget::HighestPowerEnemy => {
            let mut best: Option<(Slot, u16)> = None;
            for &s in &start.living[enemy_side] {
                let pwr = start.power_of(s);
                if best.is_none_or(|(_, b)| pwr > b) {
                    best = Some((s, pwr));
                }
            }
            best.map(|(s, _)| s)
        }
    }
}

fn condition_matches(owner: Slot, owner_alive: bool, cond: CastingCondition, ev: &BattleEvent) -> bool {
    match (cond.trigger, ev) {
        (ConditionTrigger::AfterStrike, BattleEvent::AfterStrike { striker, .. }) => {
            owner_alive && *striker == owner
        }
        (ConditionTrigger::Death, BattleEvent::Death { fallen, .. }) => *fallen == owner,
        (ConditionTrigger::AllyDeath, BattleEvent::Death { fallen, .. }) => {
            owner_alive && fallen.0 == owner.0 && *fallen != owner
        }
        (ConditionTrigger::EnemyDeath, BattleEvent::Death { fallen, .. }) => {
            owner_alive && fallen.0 != owner.0
        }
        (ConditionTrigger::AllySummon, BattleEvent::Summon { summoned, .. }) => {
            owner_alive && summoned.0 == owner.0 && *summoned != owner
        }
        (ConditionTrigger::EnemySummon, BattleEvent::Summon { summoned, .. }) => {
            owner_alive && summoned.0 != owner.0
        }
        (ConditionTrigger::DamageReceived, BattleEvent::Damage { victim, .. }) => {
            owner_alive && *victim == owner
        }
        (ConditionTrigger::DamageDealt, BattleEvent::Damage { attacker: Some(a), .. }) => {
            owner_alive && *a == owner
        }
        _ => false,
    }
}

/// Resolve the recipient slot for `ability` in `act`, without any pair-specific logic.
fn resolve_link_recipient(ability: AbilityColor, act: &QueuedActivation) -> Option<Slot> {
    if let Some(incoming) = act.incoming {
        if matches!(incoming.kind, ContinuationKind::BoneCannonSacrifice { .. })
            && !accepts_sacrifice_only(ability)
        {
            return None;
        }
        let owner_side = act.owner.0;
        match ability_continuation_role(ability) {
            ContinuationRole::Opposing => incoming.participants.opposing_for(owner_side),
            ContinuationRole::Friendly => incoming.participants.friendly_for(owner_side),
            ContinuationRole::FriendlyCarrier => {
                incoming.participants.carrier.filter(|c| c.0 == owner_side)
            }
            ContinuationRole::SpawnFriendly => Some(act.owner),
        }
    } else {
        match ability_continuation_role(ability) {
            ContinuationRole::FriendlyCarrier => act.carrier.filter(|c| c.0 == act.owner.0),
            ContinuationRole::SpawnFriendly => Some(act.owner),
            ContinuationRole::Opposing | ContinuationRole::Friendly => Some(act.target),
        }
    }
}

/// Resolve an opposing-side context slot for abilities whose primary event is friendly (`Summon`, `Rebirth`),
/// so downstream hostile links in the same chain never misfire on the summoned/reborn ally.
fn opposing_context(
    start: &WaveStartSnapshot,
    overlay: &SideOverlay,
    act: &QueuedActivation,
) -> Option<Slot> {
    let owner_side = act.owner.0;
    let enemy_side = 1 - owner_side;
    if let Some(incoming) = act.incoming
        && let Some(opp) = incoming.participants.opposing_for(owner_side)
        && overlay.overlay_alive(start, opp)
    {
        return Some(opp);
    }
    if act.target.0 == enemy_side && overlay.overlay_alive(start, act.target) {
        return Some(act.target);
    }
    overlay.overlay_living(start, enemy_side).first().copied()
}

#[allow(clippy::too_many_arguments)]
fn execute_link_chain(
    start: &WaveStartSnapshot,
    overlay: &mut SideOverlay,
    rng: &mut Rng,
    round_index: usize,
    wave_index: usize,
    act: QueuedActivation,
    depth: usize,
) {
    if depth >= MAX_CHAIN_DEPTH
        || act.links.is_empty()
        || overlay.reactions_executed >= MAX_REACTIONS_PER_SIDE_PER_WAVE
    {
        return;
    }
    let link = act.links[0].clone();
    let remaining = act.links[1..].to_vec();
    let owner_side = act.owner.0;
    let enemy_side = 1 - owner_side;
    let bonus = start.upgrades[owner_side][ability_index(link.ability)];
    let strength = link.level.saturating_add(bonus);

    let mut path = act.causal_path.clone();
    if !path.contains(&act.owner) {
        path.push(act.owner);
    }

    let Some(recipient) = resolve_link_recipient(link.ability, &act) else {
        return;
    };

    overlay.reactions_executed += 1;

    match link.ability {
        AbilityColor::MagicMissile => {
            if !overlay.targetable_alive(start, recipient) {
                return;
            }
            let (direct, absorbed, lethal) =
                overlay.stage_hit(start, recipient, Some(act.owner), strength, path.clone());
            let cont = ContinuationEvent {
                kind: ContinuationKind::Hit {
                    damage_dealt: direct,
                    absorbed,
                    lethal,
                },
                participants: Participants {
                    primary: recipient,
                    secondary: Some(act.source),
                    carrier: act.carrier.or(Some(act.source)),
                },
            };
            overlay.events.push(CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: act.source,
                target: recipient,
                ability: AbilityColor::MagicMissile,
                strength,
                cause_summary: format!("{} -> Magic Missile {}", act.cause_summary, strength),
                continuation: Some(cont.kind),
                lethal_contact: lethal,
                absorbed_contact: absorbed > 0 && direct == 0,
                delayed: false,
                raised_skeleton: None,
            });
            // Every landed hit continues immediately (including lethal or fully absorbed)
            // BEFORE death sweep runs so Plague takes hold on lethal contact in time for death!
            if !remaining.is_empty() {
                execute_link_chain(
                    start,
                    overlay,
                    rng,
                    round_index,
                    wave_index,
                    QueuedActivation {
                        owner: act.owner,
                        chain_id: act.chain_id,
                        link_index: act.link_index + 1,
                        links: remaining,
                        source: recipient,
                        target: cont.participants.primary,
                        incoming: Some(cont),
                        carrier: cont.participants.carrier,
                        cause_summary: if lethal {
                            format!("Magic Missile {} lethal hit", strength)
                        } else if absorbed > 0 && direct == 0 {
                            format!("Magic Missile {} absorbed hit", strength)
                        } else {
                            format!("Magic Missile {} hit", strength)
                        },
                        causal_path: path,
                    },
                    depth + 1,
                );
            }
        }
        AbilityColor::Ricochet => {
            for hit_i in 0..strength {
                let target = if hit_i == 0
                    && recipient.0 == enemy_side
                    && overlay.overlay_alive(start, recipient)
                {
                    recipient
                } else {
                    let living = overlay.overlay_living(start, enemy_side);
                    if living.is_empty() {
                        break;
                    }
                    let idx = rng.gen_range(living.len());
                    living[idx]
                };
                let (direct, absorbed, lethal) =
                    overlay.stage_hit(start, target, Some(act.owner), 1, path.clone());
                let cont = ContinuationEvent {
                    kind: ContinuationKind::Hit {
                        damage_dealt: direct,
                        absorbed,
                        lethal,
                    },
                    participants: Participants {
                        primary: target,
                        secondary: Some(act.source),
                        carrier: act.carrier.or(Some(act.source)),
                    },
                };
                overlay.events.push(CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.source,
                    target,
                    ability: AbilityColor::Ricochet,
                    strength: 1,
                    cause_summary: format!("{} -> Ricochet hit {}", act.cause_summary, hit_i + 1),
                    continuation: Some(cont.kind),
                    lethal_contact: lethal,
                    absorbed_contact: absorbed > 0 && direct == 0,
                    delayed: false,
                    raised_skeleton: None,
                });
                if !remaining.is_empty() {
                    execute_link_chain(
                        start,
                        overlay,
                        rng,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining.clone(),
                            source: target,
                            target: cont.participants.primary,
                            incoming: Some(cont),
                            carrier: cont.participants.carrier,
                            cause_summary: if lethal {
                                format!("Ricochet hit {} lethal hit", hit_i + 1)
                            } else if absorbed > 0 && direct == 0 {
                                format!("Ricochet hit {} absorbed hit", hit_i + 1)
                            } else {
                                format!("Ricochet hit {}", hit_i + 1)
                            },
                            causal_path: path.clone(),
                        },
                        depth + 1,
                    );
                }
            }
        }
        AbilityColor::Plague => {
            // Plague CAN take hold on a target that just took lethal contact in this wave/chain!
            if !overlay.unit_exists(start, recipient) || overlay.is_death_processed(start, recipient) {
                return;
            }
            let was_lethal_contact = !overlay.overlay_alive(start, recipient);
            // If not alive at wave start AND not killed in this overlay, do not infect an already dead unit.
            if was_lethal_contact && !overlay.targetable_alive(start, recipient) {
                return;
            }
            let has_delayed = !remaining.is_empty();
            let delayed = has_delayed.then(|| DelayedLinkChain {
                owner: act.owner,
                chain_id: act.chain_id,
                next_link_index: act.link_index + 1,
                remaining,
                cause_prefix: format!("Plague {} Skeleton strike", strength),
            });
            overlay.new_plague.push((recipient, strength, delayed));
            overlay.events.push(CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: act.source,
                target: recipient,
                ability: AbilityColor::Plague,
                strength,
                cause_summary: format!("{} -> Plague {}", act.cause_summary, strength),
                continuation: has_delayed.then_some(ContinuationKind::PlagueSkeletonStrike),
                lethal_contact: was_lethal_contact,
                absorbed_contact: false,
                delayed: has_delayed,
                raised_skeleton: None,
            });
        }
        AbilityColor::Shield => {
            if !overlay.overlay_alive(start, recipient) {
                return;
            }
            let has_delayed = !remaining.is_empty();
            let delayed = has_delayed.then(|| DelayedLinkChain {
                owner: act.owner,
                chain_id: act.chain_id,
                next_link_index: act.link_index + 1,
                remaining,
                cause_prefix: format!("Shield {} absorbed", strength),
            });
            overlay.new_shield_grants.push((
                recipient,
                ShieldGrant {
                    remaining: strength,
                    delayed,
                },
            ));
            overlay.events.push(CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: act.source,
                target: recipient,
                ability: AbilityColor::Shield,
                strength,
                cause_summary: format!("{} -> Shield {}", act.cause_summary, strength),
                continuation: has_delayed.then_some(ContinuationKind::ShieldAbsorbed { absorbed: 0 }),
                lethal_contact: false,
                absorbed_contact: false,
                delayed: has_delayed,
                raised_skeleton: None,
            });
        }
        AbilityColor::Summon => {
            let cause = format!("{} -> Summon 1/{}", act.cause_summary, strength);
            if let Some(summoned) = overlay.spawn_summon(start, strength, act.owner, cause.clone()) {
                let opp_ctx = opposing_context(start, overlay, &act);
                let cont = ContinuationEvent {
                    kind: ContinuationKind::SummonArrived,
                    participants: Participants {
                        primary: summoned,
                        secondary: opp_ctx.or(Some(act.owner)),
                        carrier: Some(summoned),
                    },
                };
                overlay.events.push(CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.source,
                    target: summoned,
                    ability: AbilityColor::Summon,
                    strength,
                    cause_summary: cause,
                    continuation: Some(cont.kind),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: false,
                    raised_skeleton: None,
                });
                overlay.summon_events.push((summoned, act.owner, path.clone()));
                if !remaining.is_empty() {
                    execute_link_chain(
                        start,
                        overlay,
                        rng,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining,
                            source: summoned,
                            target: summoned,
                            incoming: Some(cont),
                            carrier: Some(summoned),
                            cause_summary: format!("Summon 1/{} arrived", strength),
                            causal_path: path,
                        },
                        depth + 1,
                    );
                }
            }
        }
        AbilityColor::BoneCannon => {
            // Sacrifices the friendly carrier of this branch (prioritizing the summon/Skeleton/Feast/Rebirth
            // unit when it took over). Never sacrifices an enemy or substitutes an unrelated ally.
            let carrier = recipient;
            if carrier.0 != owner_side || !overlay.overlay_alive(start, carrier) {
                return;
            }
            let remaining_hp = overlay.overlay_hp(start, carrier);
            if remaining_hp == 0 {
                return;
            }
            overlay.sacrificed.insert(carrier);
            overlay.reborn.remove(&carrier);
            let carrier_name = overlay.unit_name(start, carrier).to_owned();

            let sacrifice_cont = ContinuationEvent {
                kind: ContinuationKind::BoneCannonSacrifice {
                    sacrificed_hp: remaining_hp,
                },
                participants: Participants {
                    primary: carrier,
                    secondary: Some(act.owner),
                    carrier: Some(carrier),
                },
            };
            overlay.events.push(CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: carrier,
                target: carrier,
                ability: AbilityColor::BoneCannon,
                strength,
                cause_summary: format!(
                    "{} -> Bone Cannon {} sacrifices {} ({} HP)",
                    act.cause_summary, strength, carrier_name, remaining_hp
                ),
                continuation: Some(sacrifice_cont.kind),
                lethal_contact: true,
                absorbed_contact: false,
                delayed: false,
                raised_skeleton: None,
            });
            // Always register carrier for death processing; if a downstream Rebirth revives it
            // in this same chain, the merge sees `reborn` and skips death automatically.
            overlay
                .sacrifice_deaths
                .push((carrier, Some(act.owner), path.clone()));

            // Fire one `strength`-damage shard per remaining HP at distinct living enemies.
            let mut pool = overlay.overlay_living(start, enemy_side);
            let mut chosen = Vec::new();
            let shard_count = usize::from(remaining_hp).min(pool.len());
            for _ in 0..shard_count {
                let idx = rng.gen_range(pool.len());
                chosen.push(pool.remove(idx));
            }

            if chosen.is_empty() {
                // No enemies available for shards: still emit the sacrifice continuation
                // (only sacrifice-accepting links like Rebirth act on it).
                if !remaining.is_empty() {
                    execute_link_chain(
                        start,
                        overlay,
                        rng,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining,
                            source: carrier,
                            target: carrier,
                            incoming: Some(sacrifice_cont),
                            carrier: Some(carrier),
                            cause_summary: format!("Bone Cannon {} sacrifice", strength),
                            causal_path: path,
                        },
                        depth + 1,
                    );
                }
                return;
            }

            for target in chosen {
                let (direct, absorbed, lethal) =
                    overlay.stage_hit(start, target, Some(act.owner), strength, path.clone());
                let shard_cont = ContinuationEvent {
                    kind: ContinuationKind::BoneCannonShardHit {
                        damage_dealt: direct,
                        absorbed,
                        lethal,
                    },
                    participants: Participants {
                        primary: target,
                        secondary: Some(carrier),
                        carrier: Some(carrier),
                    },
                };
                overlay.events.push(CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: carrier,
                    target,
                    ability: AbilityColor::BoneCannon,
                    strength,
                    cause_summary: format!("Bone Cannon {} shard", strength),
                    continuation: Some(shard_cont.kind),
                    lethal_contact: lethal,
                    absorbed_contact: absorbed > 0 && direct == 0,
                    delayed: false,
                    raised_skeleton: None,
                });
                if !remaining.is_empty() {
                    execute_link_chain(
                        start,
                        overlay,
                        rng,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining.clone(),
                            source: target,
                            target,
                            incoming: Some(shard_cont),
                            carrier: Some(carrier),
                            cause_summary: if lethal {
                                format!("Bone Cannon {} lethal shard hit", strength)
                            } else if absorbed > 0 && direct == 0 {
                                format!("Bone Cannon {} absorbed shard hit", strength)
                            } else {
                                format!("Bone Cannon {} shard hit", strength)
                            },
                            causal_path: path.clone(),
                        },
                        depth + 1,
                    );
                }
            }
        }
        AbilityColor::Rebirth => {
            if !overlay.unit_exists(start, recipient) || overlay.is_rebirth_used(start, recipient) {
                return;
            }
            if !overlay.overlay_alive(start, recipient) {
                // Immediate return (catching a carrier just sacrificed in this chain, or FallenAlly / Death->Self).
                let return_hp = strength.max(1);
                overlay.rebirth_used.insert(recipient);
                overlay.reborn_ever.insert(recipient);
                overlay.sacrificed.remove(&recipient);
                overlay.damage_dealt.remove(&recipient);
                overlay.reborn.insert(recipient, return_hp);
                let opp_ctx = opposing_context(start, overlay, &act);
                let cont = ContinuationEvent {
                    kind: ContinuationKind::RebirthReturned { hp: return_hp },
                    participants: Participants {
                        primary: recipient,
                        secondary: opp_ctx.or(Some(act.source)),
                        carrier: (recipient.0 == owner_side)
                            .then_some(recipient)
                            .or(act.carrier),
                    },
                };
                overlay.events.push(CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.source,
                    target: recipient,
                    ability: AbilityColor::Rebirth,
                    strength: return_hp,
                    cause_summary: format!("{} -> Rebirth {} returned", act.cause_summary, return_hp),
                    continuation: Some(cont.kind),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: false,
                    raised_skeleton: None,
                });
                if !remaining.is_empty() {
                    execute_link_chain(
                        start,
                        overlay,
                        rng,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining,
                            source: recipient,
                            target: recipient,
                            incoming: Some(cont),
                            carrier: cont.participants.carrier,
                            cause_summary: format!("Rebirth {} return", return_hp),
                            causal_path: path,
                        },
                        depth + 1,
                    );
                }
            } else {
                // Arm Rebirth once for when the living recipient later falls.
                let has_delayed = !remaining.is_empty();
                let delayed = has_delayed.then(|| DelayedLinkChain {
                    owner: act.owner,
                    chain_id: act.chain_id,
                    next_link_index: act.link_index + 1,
                    remaining,
                    cause_prefix: format!("Rebirth {} return", strength),
                });
                overlay.armed_rebirth.push((recipient, strength.max(1), delayed));
                overlay.events.push(CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.source,
                    target: recipient,
                    ability: AbilityColor::Rebirth,
                    strength,
                    cause_summary: format!("{} -> Rebirth {} armed", act.cause_summary, strength),
                    continuation: has_delayed
                        .then_some(ContinuationKind::RebirthReturned { hp: strength.max(1) }),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: has_delayed,
                    raised_skeleton: None,
                });
            }
        }
        AbilityColor::Betray => {
            if !overlay.overlay_alive(start, recipient) {
                return;
            }
            let betrayer_pwr = overlay.unit_power(start, recipient);
            let side = recipient.0;
            let living = overlay.overlay_living(start, side);
            let Some(pos) = living.iter().position(|&s| s == recipient) else {
                return;
            };
            let mut neighbors = Vec::new();
            if pos > 0 {
                neighbors.push(living[pos - 1]);
            }
            if pos + 1 < living.len() {
                neighbors.push(living[pos + 1]);
            }
            if neighbors.is_empty() {
                return;
            }
            let dmg = betrayer_pwr.saturating_mul(strength.max(1));
            for neighbor in neighbors {
                let (direct, absorbed, lethal) =
                    overlay.stage_hit(start, neighbor, Some(recipient), dmg, path.clone());
                let cont = ContinuationEvent {
                    kind: ContinuationKind::BetrayHit {
                        damage_dealt: direct,
                        absorbed,
                        lethal,
                    },
                    participants: Participants {
                        primary: neighbor,
                        secondary: Some(recipient),
                        carrier: act.carrier,
                    },
                };
                overlay.events.push(CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: recipient,
                    target: neighbor,
                    ability: AbilityColor::Betray,
                    strength,
                    cause_summary: format!("{} -> Betray {}", act.cause_summary, strength),
                    continuation: Some(cont.kind),
                    lethal_contact: lethal,
                    absorbed_contact: absorbed > 0 && direct == 0,
                    delayed: false,
                    raised_skeleton: None,
                });
                if !remaining.is_empty() {
                    execute_link_chain(
                        start,
                        overlay,
                        rng,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining.clone(),
                            source: recipient,
                            target: neighbor,
                            incoming: Some(cont),
                            carrier: act.carrier,
                            cause_summary: if lethal {
                                format!("Betray {} lethal hit", strength)
                            } else if absorbed > 0 && direct == 0 {
                                format!("Betray {} absorbed hit", strength)
                            } else {
                                format!("Betray {} hit", strength)
                            },
                            causal_path: path.clone(),
                        },
                        depth + 1,
                    );
                }
            }
        }
        AbilityColor::Swap => {
            if !overlay.overlay_alive(start, recipient) {
                return;
            }
            let side = recipient.0;
            let initial_living = overlay.overlay_living(start, side);
            let Some(start_pos) = initial_living.iter().position(|&s| s == recipient) else {
                return;
            };
            // Displace in one consistent direction (toward back; or forward if already at back)
            // without oscillating back and forth at the edge of the lineup.
            let dir: isize = if start_pos + 1 < initial_living.len() {
                1
            } else if start_pos > 0 {
                -1
            } else {
                return;
            };

            for _ in 0..strength {
                let living = overlay.overlay_living(start, side);
                let Some(pos) = living.iter().position(|&s| s == recipient) else {
                    break;
                };
                let next_pos = pos as isize + dir;
                if next_pos < 0 || (next_pos as usize) >= living.len() {
                    break;
                }
                let other = living[next_pos as usize];
                let idx_a = overlay.overlay_order[side]
                    .iter()
                    .position(|&id| id == recipient.1);
                let idx_b = overlay.overlay_order[side]
                    .iter()
                    .position(|&id| id == other.1);
                let (Some(ia), Some(ib)) = (idx_a, idx_b) else {
                    break;
                };
                overlay.overlay_order[side].swap(ia, ib);
                overlay.swaps.push((side, recipient.1, other.1));

                let next_carrier = if recipient.0 == owner_side {
                    Some(recipient)
                } else {
                    act.carrier
                };
                let cont = ContinuationEvent {
                    kind: ContinuationKind::SwapExchange,
                    participants: Participants {
                        primary: other,
                        secondary: Some(recipient),
                        carrier: next_carrier,
                    },
                };
                overlay.events.push(CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: recipient,
                    target: other,
                    ability: AbilityColor::Swap,
                    strength,
                    cause_summary: format!("{} -> Swap {}", act.cause_summary, strength),
                    continuation: Some(cont.kind),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: false,
                    raised_skeleton: None,
                });
                if !remaining.is_empty() {
                    execute_link_chain(
                        start,
                        overlay,
                        rng,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining.clone(),
                            source: recipient,
                            target: other,
                            incoming: Some(cont),
                            carrier: next_carrier,
                            cause_summary: format!("Swap {} exchange", strength),
                            causal_path: path.clone(),
                        },
                        depth + 1,
                    );
                }
            }
        }
        AbilityColor::Feast => {
            if !overlay.overlay_alive(start, recipient) {
                return;
            }
            let has_delayed = !remaining.is_empty();
            let delayed = has_delayed.then(|| DelayedLinkChain {
                owner: act.owner,
                chain_id: act.chain_id,
                next_link_index: act.link_index + 1,
                remaining,
                cause_prefix: format!("Feast {} stolen", strength),
            });
            overlay.new_feast.push((
                recipient,
                FeastMark {
                    caster_side: owner_side,
                    owner: act.owner,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    amount: strength,
                    delayed,
                },
            ));
            overlay.events.push(CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: act.source,
                target: recipient,
                ability: AbilityColor::Feast,
                strength,
                cause_summary: format!("{} -> Feast {}", act.cause_summary, strength),
                continuation: has_delayed.then_some(ContinuationKind::FeastStolen { stolen: 0 }),
                lethal_contact: false,
                absorbed_contact: false,
                delayed: has_delayed,
                raised_skeleton: None,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn record_shield_absorptions(
    state: &mut BattleState,
    round_index: usize,
    wave_index: usize,
    bearer: Slot,
    attacker: Option<Slot>,
    triggered: Vec<(u16, Option<DelayedLinkChain>)>,
    causal_path: &[Slot],
    wave_events: &mut Vec<CausalEventRecord>,
    delayed_activations: &mut Vec<QueuedActivation>,
) {
    for (absorbed, delayed) in triggered {
        let Some(delayed) = delayed else {
            continue;
        };
        if causal_path.contains(&delayed.owner) {
            continue;
        }
        let carrier = (bearer.0 == delayed.owner.0).then_some(bearer);
        let cont = ContinuationEvent {
            kind: ContinuationKind::ShieldAbsorbed { absorbed },
            participants: Participants {
                primary: attacker.unwrap_or(bearer),
                secondary: Some(bearer),
                carrier,
            },
        };
        let rec = CausalEventRecord {
            round: round_index,
            wave: wave_index,
            chain_id: delayed.chain_id,
            link_index: delayed.next_link_index.saturating_sub(1),
            owner: delayed.owner,
            source: bearer,
            target: attacker.unwrap_or(bearer),
            ability: AbilityColor::Shield,
            strength: absorbed,
            cause_summary: format!("{} ({} dmg)", delayed.cause_prefix, absorbed),
            continuation: Some(cont.kind),
            lethal_contact: false,
            absorbed_contact: true,
            delayed: false,
            raised_skeleton: None,
        };
        state.all_causal.push(rec.clone());
        wave_events.push(rec);

        delayed_activations.push(QueuedActivation {
            owner: delayed.owner,
            chain_id: delayed.chain_id,
            link_index: delayed.next_link_index,
            links: delayed.remaining,
            source: bearer,
            target: attacker.unwrap_or(bearer),
            incoming: Some(cont),
            carrier,
            cause_summary: format!("{} ({} dmg)", delayed.cause_prefix, absorbed),
            causal_path: causal_path.to_vec(),
        });
    }
}

/// Consolidated death record for a fallen unit (merging multiple simultaneous contributors).
#[derive(Clone, Debug)]
struct PendingDeath {
    fallen: Slot,
    killer: Option<Slot>,
    causal_path: Vec<Slot>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum KillerState {
    Unset,
    Unique(Slot),
    NoneOrShared,
}

fn consolidate_deaths(raw: &[(Slot, Option<Slot>, Vec<Slot>)]) -> Vec<PendingDeath> {
    let mut order = Vec::new();
    let mut map: HashMap<Slot, (KillerState, Vec<Slot>)> = HashMap::new();
    for (fallen, killer, path) in raw {
        let entry = map.entry(*fallen).or_insert_with(|| {
            order.push(*fallen);
            (KillerState::Unset, Vec::new())
        });
        entry.0 = match (entry.0, *killer) {
            (KillerState::Unset, Some(k)) => KillerState::Unique(k),
            (KillerState::Unset, None) => KillerState::NoneOrShared,
            (KillerState::Unique(prev), Some(curr)) if prev == curr => KillerState::Unique(prev),
            (KillerState::Unique(_), _) => KillerState::NoneOrShared,
            (KillerState::NoneOrShared, _) => KillerState::NoneOrShared,
        };
        for &s in path {
            if !entry.1.contains(&s) {
                entry.1.push(s);
            }
        }
    }
    order.sort_by_key(|s| (s.0, s.1));
    order
        .into_iter()
        .map(|fallen| {
            let (killer_state, causal_path) = map.remove(&fallen).unwrap();
            let killer = match killer_state {
                KillerState::Unique(k) => Some(k),
                KillerState::Unset | KillerState::NoneOrShared => None,
            };
            PendingDeath {
                fallen,
                killer,
                causal_path,
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn process_pending_deaths(
    state: &mut BattleState,
    round_index: usize,
    wave_index: usize,
    deaths: &[(Slot, Option<Slot>, Vec<Slot>)],
    wave_events: &mut Vec<CausalEventRecord>,
    wave_summons: &mut Vec<ChainSummonRecord>,
    next_events: &mut Vec<BattleEvent>,
    delayed_activations: &mut Vec<QueuedActivation>,
) {
    let consolidated = consolidate_deaths(deaths);
    for PendingDeath {
        fallen,
        killer,
        causal_path: path,
    } in consolidated
    {
        let Some(u) = state.unit_mut(fallen) else {
            continue;
        };
        if u.alive() || u.death_processed {
            continue;
        }
        // Check armed Rebirth (returns once at rebirth_hp instead of staying dead).
        if u.rebirth_hp > 0 && !u.rebirth_used {
            let hp = u.rebirth_hp.max(1);
            u.rebirth_hp = 0;
            u.rebirth_used = true;
            u.health = hp;
            u.base_health = u.base_health.max(hp);
            let chains = std::mem::take(&mut u.rebirth_chains);
            let rec = CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: state.alloc_chain_id(),
                link_index: 0,
                owner: fallen,
                source: fallen,
                target: fallen,
                ability: AbilityColor::Rebirth,
                strength: hp,
                cause_summary: format!("Rebirth returned at {} HP", hp),
                continuation: Some(ContinuationKind::RebirthReturned { hp }),
                lethal_contact: false,
                absorbed_contact: false,
                delayed: false,
                raised_skeleton: None,
            };
            state.all_causal.push(rec.clone());
            wave_events.push(rec);
            for delayed in chains {
                if !path.contains(&delayed.owner) {
                    let opp_side = 1 - delayed.owner.0;
                    let opp_ctx = killer
                        .filter(|k| k.0 == opp_side && state.unit(*k).is_some_and(LiveUnit::alive))
                        .or_else(|| state.front(opp_side));
                    let carrier = (fallen.0 == delayed.owner.0).then_some(fallen);
                    let cont = ContinuationEvent {
                        kind: ContinuationKind::RebirthReturned { hp },
                        participants: Participants {
                            primary: fallen,
                            secondary: opp_ctx.or(killer),
                            carrier,
                        },
                    };
                    delayed_activations.push(QueuedActivation {
                        owner: delayed.owner,
                        chain_id: delayed.chain_id,
                        link_index: delayed.next_link_index,
                        links: delayed.remaining,
                        source: fallen,
                        target: opp_ctx.unwrap_or(fallen),
                        incoming: Some(cont),
                        carrier,
                        cause_summary: delayed.cause_prefix,
                        causal_path: path.clone(),
                    });
                }
            }
            continue;
        }

        u.death_processed = true;
        let had_plague = u.plague > 0;
        let plague_chains = std::mem::take(&mut u.plague_chains);
        let fallen_name = u.name.clone();

        next_events.push(BattleEvent::Death {
            fallen,
            killer,
            causal_path: path.clone(),
        });

        // Plague-marked death raises a friendly 1/4 Skeleton on the opposite front!
        if had_plague {
            let dest_side = 1 - fallen.0;
            let cause = format!("Plague death ({}) -> Skeleton 1/4", fallen_name);
            if let Some(skel_slot) = state.spawn_front_skeleton(
                dest_side,
                plague_chains,
                fallen,
                cause.clone(),
                wave_summons,
            ) {
                let rec = CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: state.alloc_chain_id(),
                    link_index: 0,
                    owner: skel_slot,
                    source: fallen,
                    target: skel_slot,
                    ability: AbilityColor::Plague,
                    strength: 1,
                    cause_summary: cause,
                    continuation: Some(ContinuationKind::PlagueSkeletonStrike),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: false,
                    raised_skeleton: Some(skel_slot),
                };
                state.all_causal.push(rec.clone());
                wave_events.push(rec);
                next_events.push(BattleEvent::Summon {
                    summoned: skel_slot,
                    summoner: fallen,
                    causal_path: path.clone(),
                });
            }
        }
    }
}

/// Drain simultaneous reaction waves until quiescent or `MAX_WAVES_PER_ROUND` is reached.
fn drain_reaction_waves(
    state: &mut BattleState,
    round_index: usize,
    mut pending_events: Vec<BattleEvent>,
    mut pending_delayed: Vec<QueuedActivation>,
    waves: &mut Vec<ChainWave>,
) {
    for _ in 0..MAX_WAVES_PER_ROUND {
        if pending_events.is_empty() && pending_delayed.is_empty() {
            break;
        }
        let wave_index = waves.len();
        let current_events = std::mem::take(&mut pending_events);
        let delayed_in = std::mem::take(&mut pending_delayed);

        let wave_start = WaveStartSnapshot::capture(state);

        // Collect triggered activations per side using only `wave_start` and `side_rng[owner.0]`.
        let mut side_acts: [Vec<QueuedActivation>; 2] = [Vec::new(), Vec::new()];
        for act in delayed_in {
            side_acts[act.owner.0].push(act);
        }

        for (side, side_queue) in side_acts.iter_mut().enumerate() {
            // Sort incoming events in canonical side-relative order so mirrored boards collect
            // identical reaction sequences regardless of which side is Left vs Right.
            let mut event_order: Vec<usize> = (0..current_events.len()).collect();
            event_order.sort_by_key(|&idx| event_sort_key(&current_events[idx], side));

            let slots: Vec<Slot> = wave_start.order[side]
                .iter()
                .copied()
                .map(|id| Slot(side, id))
                .collect();

            for idx in event_order {
                let ev = &current_events[idx];
                let ev_path = match ev {
                    BattleEvent::AfterStrike { causal_path, .. }
                    | BattleEvent::Death { causal_path, .. }
                    | BattleEvent::Summon { causal_path, .. }
                    | BattleEvent::Damage { causal_path, .. } => causal_path,
                };
                for &owner in &slots {
                    if ev_path.contains(&owner) {
                        continue;
                    }
                    let (cond, chain) = match state.unit(owner) {
                        Some(u) if !u.chain.is_empty() => (u.condition, u.chain.clone()),
                        _ => continue,
                    };
                    let Some(cond) = cond else { continue };
                    let owner_alive = wave_start.alive_at_start(owner);
                    if !condition_matches(owner, owner_alive, cond, ev) {
                        continue;
                    }
                    let Some(target) = resolve_condition_target(
                        &wave_start,
                        &mut state.side_rng[side],
                        owner,
                        cond.target,
                        ev,
                    ) else {
                        continue;
                    };
                    let chain_id = state.alloc_chain_id();
                    let cause_summary = match ev {
                        BattleEvent::AfterStrike { .. } => "After Strike".to_owned(),
                        BattleEvent::Death { fallen, .. } => {
                            let fallen_name = wave_start
                                .names[fallen.0]
                                .get(fallen.1)
                                .map_or("unit", String::as_str);
                            format!("{} ({})", cond.trigger.name(), fallen_name)
                        }
                        BattleEvent::Summon { .. } => cond.trigger.name().to_owned(),
                        BattleEvent::Damage { .. } => cond.trigger.name().to_owned(),
                    };
                    side_queue.push(QueuedActivation {
                        owner,
                        chain_id,
                        link_index: 0,
                        links: chain,
                        source: owner,
                        target,
                        incoming: None,
                        carrier: Some(owner),
                        cause_summary,
                        causal_path: ev_path.clone(),
                    });
                }
            }
        }

        if side_acts[0].is_empty() && side_acts[1].is_empty() {
            break;
        }

        // Execute Side 0 and Side 1 independently against `wave_start` using their own overlays & RNGs.
        let mut overlays = [
            SideOverlay::new(0, &wave_start),
            SideOverlay::new(1, &wave_start),
        ];
        for side in 0..2 {
            let acts = std::mem::take(&mut side_acts[side]);
            for act in acts {
                execute_link_chain(
                    &wave_start,
                    &mut overlays[side],
                    &mut state.side_rng[side],
                    round_index,
                    wave_index,
                    act,
                    0,
                );
            }
        }

        // --- Symmetric Merge of overlays[0] and overlays[1] into `state` ---
        let mut wave_events = Vec::new();
        let mut wave_summons = Vec::new();
        let mut wave_deaths: Vec<(Slot, Option<Slot>, Vec<Slot>)> = Vec::new();

        // 1. Append events and summons from both overlays.
        for (side, overlay) in overlays.iter_mut().enumerate() {
            for ev in overlay.events.drain(..) {
                state.all_causal.push(ev.clone());
                wave_events.push(ev);
            }
            wave_summons.append(&mut overlay.summon_records);
            for unit in overlay.summons.drain(..) {
                let id = unit.slot.1;
                state.units[side].push(unit);
                state.order[side].insert(0, id);
                state.summons_by_side[side] += 1;
            }
            for (s, summoner, p) in overlay.summon_events.drain(..) {
                pending_events.push(BattleEvent::Summon {
                    summoned: s,
                    summoner,
                    causal_path: p,
                });
            }
        }

        // 2. Apply swaps per target side in canonical side-relative order (own-side swaps, then cross-side swaps).
        for target_side in 0..2 {
            for &actor_side in &[target_side, 1 - target_side] {
                for &(s, id_a, id_b) in &overlays[actor_side].swaps {
                    if s != target_side {
                        continue;
                    }
                    let ia = state.order[s].iter().position(|&id| id == id_a);
                    let ib = state.order[s].iter().position(|&id| id == id_b);
                    if let (Some(ia), Some(ib)) = (ia, ib) {
                        state.order[s].swap(ia, ib);
                    }
                }
            }
        }

        // 3. Apply staged damage hits against wave-start shields per target side
        //    (canonical side-relative order: enemy hits first, then own-side hits).
        for target_side in 0..2 {
            for &actor_side in &[1 - target_side, target_side] {
                let hits: Vec<StagedHit> = overlays[actor_side]
                    .staged_hits
                    .iter()
                    .filter(|h| h.target.0 == target_side)
                    .cloned()
                    .collect();
                for hit in hits {
                    let (direct, _absorbed, _lethal, triggered) =
                        state.apply_damage_with_grants(hit.target, hit.amount);
                    if !triggered.is_empty() {
                        record_shield_absorptions(
                            state,
                            round_index,
                            wave_index,
                            hit.target,
                            hit.attacker,
                            triggered,
                            &hit.causal_path,
                            &mut wave_events,
                            &mut pending_delayed,
                        );
                    }
                    if direct > 0 {
                        pending_events.push(BattleEvent::Damage {
                            victim: hit.target,
                            attacker: hit.attacker,
                            causal_path: hit.causal_path.clone(),
                        });
                        wave_deaths.push((hit.target, hit.attacker, hit.causal_path));
                    }
                }
            }
        }

        // 4. Apply sacrifices and immediate Rebirth returns from each unit's own side overlay.
        for overlay in &mut overlays {
            for &slot in &overlay.reborn_ever {
                if let Some(u) = state.unit_mut(slot) {
                    u.death_processed = false;
                    u.rebirth_used = true;
                }
            }
            for &slot in &overlay.sacrificed {
                if !overlay.reborn.contains_key(&slot)
                    && let Some(u) = state.unit_mut(slot)
                {
                    u.health = 0;
                }
            }
            for &(slot, hp) in &overlay.reborn.iter().map(|(&k, &v)| (k, v)).collect::<Vec<_>>() {
                if let Some(u) = state.unit_mut(slot) {
                    u.health = hp;
                    u.base_health = u.base_health.max(hp);
                    u.rebirth_used = true;
                    u.rebirth_hp = 0;
                    u.death_processed = false;
                }
            }
            for &slot in &overlay.rebirth_used {
                if let Some(u) = state.unit_mut(slot) {
                    u.rebirth_used = true;
                }
            }
            wave_deaths.append(&mut overlay.sacrifice_deaths);
        }

        // 5. Apply newly granted Shields, Plague, Feast, and armed Rebirth in canonical side-relative order.
        for target_side in 0..2 {
            for &actor_side in &[1 - target_side, target_side] {
                for (slot, grant) in overlays[actor_side]
                    .new_shield_grants
                    .iter()
                    .filter(|(s, _)| s.0 == target_side)
                {
                    if let Some(u) = state.unit_mut(*slot)
                        && u.alive()
                    {
                        u.shield_grants.push(grant.clone());
                    }
                }
                for (slot, amt, delayed) in overlays[actor_side]
                    .new_plague
                    .iter()
                    .filter(|(s, _, _)| s.0 == target_side)
                {
                    if let Some(u) = state.unit_mut(*slot)
                        && !u.death_processed
                    {
                        u.plague = u.plague.saturating_add(*amt);
                        if let Some(d) = delayed {
                            u.plague_chains.push(d.clone());
                        }
                    }
                }
                for (slot, mark) in overlays[actor_side]
                    .new_feast
                    .iter()
                    .filter(|(s, _)| s.0 == target_side)
                {
                    if let Some(u) = state.unit_mut(*slot)
                        && u.alive()
                    {
                        u.feast_marks.push(mark.clone());
                    }
                }
                for (slot, hp, delayed) in overlays[actor_side]
                    .armed_rebirth
                    .iter()
                    .filter(|(s, _, _)| s.0 == target_side)
                {
                    if let Some(u) = state.unit_mut(*slot)
                        && !u.rebirth_used
                    {
                        u.rebirth_hp = u.rebirth_hp.max(*hp);
                        if let Some(d) = delayed {
                            u.rebirth_chains.push(d.clone());
                        }
                    }
                }
            }
        }

        // 6. Process all deaths from this wave (Plague-infected lethal hits raise Skeletons here,
        //    and armed Rebirth intercepts death once).
        process_pending_deaths(
            state,
            round_index,
            wave_index,
            &wave_deaths,
            &mut wave_events,
            &mut wave_summons,
            &mut pending_events,
            &mut pending_delayed,
        );

        if !wave_events.is_empty() || !wave_summons.is_empty() {
            waves.push(ChainWave {
                wave_index,
                events: wave_events,
                summons: wave_summons,
                after: state.snapshot(),
                turn_end_tick: false,
                fatigue_level: None,
            });
        }
    }
}

/// Side-relative canonical sort key for events so `[A, B]` and `[B, A]` process simultaneous events
/// in exact mirrored order.
fn event_sort_key(ev: &BattleEvent, viewer_side: usize) -> (u8, usize, usize, usize, usize) {
    match *ev {
        BattleEvent::AfterStrike {
            striker, opponent, ..
        } => (
            0,
            usize::from(striker.0 != viewer_side),
            striker.1,
            usize::from(opponent.0 != viewer_side),
            opponent.1,
        ),
        BattleEvent::Death { fallen, killer, .. } => (
            1,
            usize::from(fallen.0 != viewer_side),
            fallen.1,
            killer.map_or(2, |k| usize::from(k.0 != viewer_side)),
            killer.map_or(0, |k| k.1),
        ),
        BattleEvent::Summon {
            summoned, summoner, ..
        } => (
            2,
            usize::from(summoned.0 != viewer_side),
            summoned.1,
            usize::from(summoner.0 != viewer_side),
            summoner.1,
        ),
        BattleEvent::Damage {
            victim, attacker, ..
        } => (
            3,
            usize::from(victim.0 != viewer_side),
            victim.1,
            attacker.map_or(2, |a| usize::from(a.0 != viewer_side)),
            attacker.map_or(0, |a| a.1),
        ),
    }
}

/// Simulate a complete deterministic Ability Chains battle between two lineups.
pub fn simulate_chains(teams: &[Vec<ChainUnit>; 2], seed: u32) -> ChainBattleLog {
    let side_seeds = [
        seed,
        seed.wrapping_mul(0x9E37_79B1).wrapping_add(0x7F4A_7C15),
    ];
    let mut log = simulate_chains_with_side_seeds(teams, side_seeds);
    log.seed = seed;
    log
}

/// Paired-seat simulation entry point with independent per-side RNG streams so swapping
/// `([A, B], [s0, s1])` with `([B, A], [s1, s0])` proves exact 0% seat-swap asymmetry
/// even when both sides resolve random targets in the same wave.
pub fn simulate_chains_with_side_seeds(
    teams: &[Vec<ChainUnit>; 2],
    side_seeds: [u32; 2],
) -> ChainBattleLog {
    let mut state = BattleState::new(teams, side_seeds);
    let mut rounds = Vec::new();
    let mut stalled = false;

    for round_index in 0..MAX_ROUNDS {
        let (Some(left_front), Some(right_front)) = (state.front(0), state.front(1)) else {
            break;
        };
        let before = state.snapshot();
        let l_before = Creature {
            power: state.unit(left_front).unwrap().power,
            health: state.unit(left_front).unwrap().health,
        };
        let r_before = Creature {
            power: state.unit(right_front).unwrap().power,
            health: state.unit(right_front).unwrap().health,
        };

        // 1. Simultaneous front-pair strike from one snapshot.
        let (l_direct, l_abs, l_fell, l_shield_trig) =
            state.apply_damage_with_grants(left_front, r_before.power);
        let (r_direct, r_abs, r_fell, r_shield_trig) =
            state.apply_damage_with_grants(right_front, l_before.power);

        let l_after = Creature {
            power: state.unit(left_front).unwrap().power,
            health: state.unit(left_front).unwrap().health,
        };
        let r_after = Creature {
            power: state.unit(right_front).unwrap().power,
            health: state.unit(right_front).unwrap().health,
        };
        let stepped_up = [
            l_fell && state.living(0).iter().any(|&s| s != left_front),
            r_fell && state.living(1).iter().any(|&s| s != right_front),
        ];
        let outcome = ChainStrikeOutcome {
            before: [l_before, r_before],
            after: [l_after, r_after],
            damage: [l_direct, r_direct],
            absorbed: [l_abs, r_abs],
            fell: [l_fell, r_fell],
            stepped_up,
        };
        let struck = state.snapshot();

        let mut waves = Vec::new();
        let mut pending_events: Vec<BattleEvent> = Vec::new();
        let mut pending_delayed: Vec<QueuedActivation> = Vec::new();
        let mut strike_deaths: Vec<(Slot, Option<Slot>, Vec<Slot>)> = Vec::new();
        let mut strike_wave_events: Vec<CausalEventRecord> = Vec::new();
        let mut strike_wave_summons: Vec<ChainSummonRecord> = Vec::new();

        // 1a. Simultaneous Feast steals (for surviving strikers hitting Feast-marked prey).
        let mut feast_triggers: Vec<(Slot, Slot, Vec<FeastMark>)> = Vec::new();
        for (striker, target, fell) in [
            (left_front, right_front, l_fell),
            (right_front, left_front, r_fell),
        ] {
            if fell {
                continue;
            }
            if let Some(t_unit) = state.unit_mut(target) {
                let mut matching = Vec::new();
                let mut kept = Vec::new();
                for m in t_unit.feast_marks.drain(..) {
                    if m.caster_side == striker.0 {
                        matching.push(m);
                    } else {
                        kept.push(m);
                    }
                }
                t_unit.feast_marks = kept;
                if !matching.is_empty() {
                    feast_triggers.push((striker, target, matching));
                }
            }
        }
        // Compute simultaneous HP deltas from post-strike state before mutating HP so mutual Feast is symmetric.
        let mut feast_gain = [0u16; 2];
        let mut feast_drain = [0u16; 2];
        for (striker, target, marks) in &feast_triggers {
            let total: u16 = marks
                .iter()
                .map(|m| m.amount)
                .fold(0u16, u16::saturating_add);
            feast_gain[striker.0] = feast_gain[striker.0].saturating_add(total);
            feast_drain[target.0] = feast_drain[target.0].saturating_add(total);
        }
        for (side, front) in [(0usize, left_front), (1usize, right_front)] {
            if feast_gain[side] > 0 || feast_drain[side] > 0 {
                let u = state.unit_mut(front).unwrap();
                let was_alive = u.alive();
                let net_hp = u
                    .health
                    .saturating_add(feast_gain[side])
                    .saturating_sub(feast_drain[side]);
                u.health = net_hp;
                u.base_health = u.base_health.saturating_add(feast_gain[side]);
                if was_alive && !u.alive() {
                    let killer = if side == 0 { right_front } else { left_front };
                    strike_deaths.push((front, Some(killer), Vec::new()));
                }
            }
        }
        for (striker, target, marks) in feast_triggers {
            for m in marks {
                let cont = ContinuationEvent {
                    kind: ContinuationKind::FeastStolen { stolen: m.amount },
                    participants: Participants {
                        primary: target,
                        secondary: Some(striker),
                        carrier: Some(striker),
                    },
                };
                let rec = CausalEventRecord {
                    round: round_index,
                    wave: 0,
                    chain_id: m.chain_id,
                    link_index: m.link_index,
                    owner: m.owner,
                    source: striker,
                    target,
                    ability: AbilityColor::Feast,
                    strength: m.amount,
                    cause_summary: format!("Feast {} stolen (+{} HP)", m.amount, m.amount),
                    continuation: Some(cont.kind),
                    lethal_contact: !state.unit(target).is_some_and(LiveUnit::alive),
                    absorbed_contact: false,
                    delayed: false,
                    raised_skeleton: None,
                };
                state.all_causal.push(rec.clone());
                strike_wave_events.push(rec);
                if let Some(delayed) = m.delayed {
                    pending_delayed.push(QueuedActivation {
                        owner: delayed.owner,
                        chain_id: delayed.chain_id,
                        link_index: delayed.next_link_index,
                        links: delayed.remaining,
                        source: striker,
                        target,
                        incoming: Some(cont),
                        carrier: Some(striker),
                        cause_summary: format!("{} (+{} HP)", delayed.cause_prefix, m.amount),
                        causal_path: Vec::new(),
                    });
                }
            }
        }

        // 1b. Skeleton strike continuations, Shield absorptions, Damage, AfterStrike, and strike deaths.
        for (striker, target, direct, fell, shield_trig) in [
            (left_front, right_front, r_direct, l_fell, r_shield_trig),
            (right_front, left_front, l_direct, r_fell, l_shield_trig),
        ] {
            // Skeleton strike launches its delayed Plague chain as a fresh chain on EVERY strike!
            let skel_chains = state.unit(striker).unwrap().skeleton_strike_chains.clone();
            for delayed in skel_chains {
                let cont = ContinuationEvent {
                    kind: ContinuationKind::PlagueSkeletonStrike,
                    participants: Participants {
                        primary: target,
                        secondary: Some(striker),
                        carrier: Some(striker),
                    },
                };
                pending_delayed.push(QueuedActivation {
                    owner: striker,
                    chain_id: state.alloc_chain_id(),
                    link_index: delayed.next_link_index,
                    links: delayed.remaining,
                    source: striker,
                    target,
                    incoming: Some(cont),
                    carrier: Some(striker),
                    cause_summary: delayed.cause_prefix,
                    causal_path: Vec::new(),
                });
            }

            if !shield_trig.is_empty() {
                record_shield_absorptions(
                    &mut state,
                    round_index,
                    0,
                    target,
                    Some(striker),
                    shield_trig,
                    &[],
                    &mut strike_wave_events,
                    &mut pending_delayed,
                );
            }
            if direct > 0 {
                pending_events.push(BattleEvent::Damage {
                    victim: target,
                    attacker: Some(striker),
                    causal_path: Vec::new(),
                });
            }
            if !fell && state.unit(striker).is_some_and(LiveUnit::alive) {
                pending_events.push(BattleEvent::AfterStrike {
                    striker,
                    opponent: target,
                    causal_path: Vec::new(),
                });
            } else if fell {
                strike_deaths.push((striker, Some(target), Vec::new()));
            }
        }

        // Process deaths from the strike itself (including Plague-marked deaths raising Skeletons & armed Rebirth).
        if !strike_deaths.is_empty() || !strike_wave_events.is_empty() {
            process_pending_deaths(
                &mut state,
                round_index,
                0,
                &strike_deaths,
                &mut strike_wave_events,
                &mut strike_wave_summons,
                &mut pending_events,
                &mut pending_delayed,
            );
            if !strike_wave_events.is_empty() || !strike_wave_summons.is_empty() {
                waves.push(ChainWave {
                    wave_index: waves.len(),
                    events: strike_wave_events,
                    summons: strike_wave_summons,
                    after: state.snapshot(),
                    turn_end_tick: false,
                    fatigue_level: None,
                });
            }
        }

        // 2. Simultaneous reaction waves from strike.
        drain_reaction_waves(&mut state, round_index, pending_events, pending_delayed, &mut waves);

        // 3. End-of-turn Plague tick (old charges deal damage; new charges mature for next turn).
        let mut tick_deaths = Vec::new();
        let mut tick_events = Vec::new();
        let mut tick_summons = Vec::new();
        let mut tick_next_events = Vec::new();
        let mut tick_next_delayed = Vec::new();
        let tick_wave_idx = waves.len();
        let tick_targets: Vec<(Slot, u16)> = (0..2)
            .flat_map(|side| state.living(side))
            .filter_map(|slot| {
                let old = state.unit(slot).map_or(0, |u| u.plague_old);
                (old > 0).then_some((slot, old))
            })
            .collect();
        for (slot, old_plague) in tick_targets {
            let (direct, absorbed, lethal, shield_trig) =
                state.apply_damage_with_grants(slot, old_plague);
            let rec = CausalEventRecord {
                round: round_index,
                wave: tick_wave_idx,
                chain_id: state.alloc_chain_id(),
                link_index: 0,
                owner: slot,
                source: slot,
                target: slot,
                ability: AbilityColor::Plague,
                strength: old_plague,
                cause_summary: format!("Plague tick ({})", old_plague),
                continuation: None,
                lethal_contact: lethal,
                absorbed_contact: absorbed > 0 && direct == 0,
                delayed: false,
                raised_skeleton: None,
            };
            state.all_causal.push(rec.clone());
            tick_events.push(rec);
            if !shield_trig.is_empty() {
                record_shield_absorptions(
                    &mut state,
                    round_index,
                    tick_wave_idx,
                    slot,
                    None,
                    shield_trig,
                    &[],
                    &mut tick_events,
                    &mut tick_next_delayed,
                );
            }
            if direct > 0 {
                tick_next_events.push(BattleEvent::Damage {
                    victim: slot,
                    attacker: None,
                    causal_path: Vec::new(),
                });
            }
            if lethal {
                tick_deaths.push((slot, None, Vec::new()));
            }
        }
        if !tick_events.is_empty() {
            process_pending_deaths(
                &mut state,
                round_index,
                tick_wave_idx,
                &tick_deaths,
                &mut tick_events,
                &mut tick_summons,
                &mut tick_next_events,
                &mut tick_next_delayed,
            );
            waves.push(ChainWave {
                wave_index: waves.len(),
                events: tick_events,
                summons: tick_summons,
                after: state.snapshot(),
                turn_end_tick: true,
                fatigue_level: None,
            });
            drain_reaction_waves(
                &mut state,
                round_index,
                tick_next_events,
                tick_next_delayed,
                &mut waves,
            );
        }
        // Mature newly applied Plague charges so they tick on the following turn.
        for side in 0..2 {
            for u in &mut state.units[side] {
                if u.alive() {
                    u.plague_old = u.plague;
                }
            }
        }

        // 4. Turn 21+ quadratic fatigue if both sides still have living units.
        let turn_num = round_index + 1;
        if turn_num > FATIGUE_START && state.front(0).is_some() && state.front(1).is_some() {
            let f = (turn_num - FATIGUE_START) as u16;
            let dmg = f.saturating_mul(f);
            let mut fat_deaths = Vec::new();
            let mut fat_events = Vec::new();
            let mut fat_summons = Vec::new();
            let mut fat_next_events = Vec::new();
            let mut fat_next_delayed = Vec::new();
            let fat_wave_idx = waves.len();
            let fat_targets: Vec<Slot> = (0..2).flat_map(|side| state.living(side)).collect();
            for slot in fat_targets {
                let (direct, _absorbed, lethal, shield_trig) =
                    state.apply_damage_with_grants(slot, dmg);
                if !shield_trig.is_empty() {
                    record_shield_absorptions(
                        &mut state,
                        round_index,
                        fat_wave_idx,
                        slot,
                        None,
                        shield_trig,
                        &[],
                        &mut fat_events,
                        &mut fat_next_delayed,
                    );
                }
                if direct > 0 {
                    fat_next_events.push(BattleEvent::Damage {
                        victim: slot,
                        attacker: None,
                        causal_path: Vec::new(),
                    });
                }
                if lethal {
                    fat_deaths.push((slot, None, Vec::new()));
                }
            }
            process_pending_deaths(
                &mut state,
                round_index,
                fat_wave_idx,
                &fat_deaths,
                &mut fat_events,
                &mut fat_summons,
                &mut fat_next_events,
                &mut fat_next_delayed,
            );
            waves.push(ChainWave {
                wave_index: waves.len(),
                events: fat_events,
                summons: fat_summons,
                after: state.snapshot(),
                turn_end_tick: false,
                fatigue_level: Some(f),
            });
            drain_reaction_waves(
                &mut state,
                round_index,
                fat_next_events,
                fat_next_delayed,
                &mut waves,
            );
        }

        rounds.push(ChainRound {
            round_index,
            front: [left_front.1, right_front.1],
            outcome,
            before,
            struck,
            waves,
            stalled: false,
        });

        if state.front(0).is_none() || state.front(1).is_none() {
            break;
        }
        if round_index + 1 == MAX_ROUNDS {
            stalled = true;
            if let Some(last) = rounds.last_mut() {
                last.stalled = true;
            }
        }
    }

    let outcome = if stalled {
        ResultKind::Stalled
    } else {
        match (state.front(0).is_some(), state.front(1).is_some()) {
            (true, false) => ResultKind::Win,
            (false, true) => ResultKind::Loss,
            _ => ResultKind::Draw,
        }
    };

    ChainBattleLog {
        seed: side_seeds[0],
        rounds,
        outcome,
        causal_trace: state.all_causal,
    }
}
