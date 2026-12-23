//! Ability Chains causal combat & continuation engine (`makscee/games#153`, `#154`, `#157`).
//!
//! Core invariants:
//! - Front pair strikes first from a simultaneous snapshot; `AfterStrike` requires survival.
//! - Every ability declares the actual [`ContinuationEvent`] (kind + [`Participants`] on both sides)
//!   that passes control to the next link in the chain — no pair-specific recipes.
//! - Every landed hit continues, even when lethal or fully absorbed by Shield. No hit means no
//!   impact continuation.
//! - `Plague` infection resolves on lethal contact in time for death so the marked enemy's death
//!   immediately raises a friendly `1/4 Skeleton` carrying any remaining delayed chain links.
//! - Reverse order matters: `Plague -> Magic Missile` does not fire the missile on infection; it
//!   waits for the resulting `Skeleton` to strike and then fires `Magic Missile` as a fresh chain.
//! - Fielded team-wide upgrades apply to all allied casts (including inside chains) while their
//!   donor unit is alive on the battlefield (and survive fusion even when another condition wins).
//! - Causal repeat protection blocks a unit from reacting twice on the same causal path.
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
use std::collections::HashSet;

pub const MAX_ROUNDS: usize = 256;
pub const MAX_WAVES_PER_ROUND: usize = 32;
pub const MAX_CHAIN_DEPTH: usize = 32;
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

/// Delayed continuation waiting for a future combat event (Plague Skeleton strike, Shield absorb, Feast prey strike).
#[derive(Clone, Debug)]
struct DelayedLinkChain {
    owner: Slot,
    chain_id: u64,
    next_link_index: usize,
    remaining: Vec<AbilityLink>,
    cause_prefix: String,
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
    shield: u16,
    plague: u16,
    plague_old: u16,
    /// Chains waiting for this Plague-marked unit to die and transfer onto its raised Skeleton.
    plague_chains: Vec<DelayedLinkChain>,
    /// Chains attached to a raised Skeleton that fire when the Skeleton strikes.
    skeleton_strike_chains: Vec<DelayedLinkChain>,
    /// Chains waiting for this unit's Shield to absorb damage.
    shield_chains: Vec<DelayedLinkChain>,
    /// Feast mark strength and delayed chains waiting for an enemy (ally of the Feast caster) to strike this unit.
    feast_mark: u16,
    feast_chains: Vec<DelayedLinkChain>,
    /// Pending Rebirth (at most once per life).
    rebirth_hp: u16,
    rebirth_used: bool,
    rebirth_chains: Vec<DelayedLinkChain>,
    is_skeleton: bool,
    is_summon: bool,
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
            shield: 0,
            plague: 0,
            plague_old: 0,
            plague_chains: Vec::new(),
            skeleton_strike_chains: Vec::new(),
            shield_chains: Vec::new(),
            feast_mark: 0,
            feast_chains: Vec::new(),
            rebirth_hp: 0,
            rebirth_used: false,
            rebirth_chains: Vec::new(),
            is_skeleton: false,
            is_summon: false,
            death_processed: false,
        }
    }

    fn skeleton(slot: Slot, on_strike_chains: Vec<DelayedLinkChain>) -> Self {
        Self {
            slot,
            name: "Skeleton".into(),
            portrait: "Famine".into(),
            portraits: vec!["Famine".into()],
            base_power: 1,
            base_health: 4,
            power: 1,
            health: 4,
            condition: None,
            chain: Vec::new(),
            upgrades: Vec::new(),
            shield: 0,
            plague: 0,
            plague_old: 0,
            plague_chains: Vec::new(),
            skeleton_strike_chains: on_strike_chains,
            shield_chains: Vec::new(),
            feast_mark: 0,
            feast_chains: Vec::new(),
            rebirth_hp: 0,
            rebirth_used: false,
            rebirth_chains: Vec::new(),
            is_skeleton: true,
            is_summon: true,
            death_processed: false,
        }
    }

    fn summoned_token(slot: Slot, hp: u16) -> Self {
        Self {
            slot,
            name: "Summon".into(),
            portrait: "Spore".into(),
            portraits: vec!["Spore".into()],
            base_power: 1,
            base_health: hp.max(1),
            power: 1,
            health: hp.max(1),
            condition: None,
            chain: Vec::new(),
            upgrades: Vec::new(),
            shield: 0,
            plague: 0,
            plague_old: 0,
            plague_chains: Vec::new(),
            skeleton_strike_chains: Vec::new(),
            shield_chains: Vec::new(),
            feast_mark: 0,
            feast_chains: Vec::new(),
            rebirth_hp: 0,
            rebirth_used: false,
            rebirth_chains: Vec::new(),
            is_skeleton: false,
            is_summon: true,
            death_processed: false,
        }
    }

    fn alive(&self) -> bool {
        self.health > 0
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
            shield: self.shield,
            plague: self.plague,
            feast_mark: self.feast_mark,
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
    rng: Rng,
    next_chain_id: u64,
    all_causal: Vec<CausalEventRecord>,
}

impl BattleState {
    fn new(teams: &[Vec<ChainUnit>; 2], seed: u32) -> Self {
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
        Self {
            units,
            order,
            summons_by_side: [0, 0],
            rng: Rng::new(u64::from(seed).wrapping_add(0x9E37_79B9_7F4A_7C15)),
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

    /// Team-wide fielded upgrade bonus for `ability` on `side` (active while donor is alive).
    fn upgrade_bonus(&self, side: usize, ability: AbilityColor) -> u16 {
        self.units[side]
            .iter()
            .filter(|u| u.alive())
            .flat_map(|u| u.upgrades.iter())
            .filter(|&&(ab, _)| ab == ability)
            .map(|&(_, bonus)| bonus)
            .fold(0u16, u16::saturating_add)
    }

    fn alloc_chain_id(&mut self) -> u64 {
        let id = self.next_chain_id;
        self.next_chain_id += 1;
        id
    }

    /// Apply damage through Shield; returns `(direct_damage, absorbed, became_lethal)`.
    fn apply_damage(&mut self, target: Slot, amount: u16) -> (u16, u16, bool) {
        let Some(u) = self.unit_mut(target) else {
            return (0, 0, false);
        };
        let was_alive = u.alive();
        let absorbed = u.shield.min(amount);
        u.shield -= absorbed;
        let direct = amount - absorbed;
        u.health = u.health.saturating_sub(direct);
        let lethal = was_alive && !u.alive();
        (direct, absorbed, lethal)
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
            portrait: "Famine".into(),
            power: 1,
            health: 4,
            summoner,
            cause,
            is_skeleton: true,
        });
        Some(slot)
    }

    fn spawn_front_token(
        &mut self,
        side: usize,
        hp: u16,
        summoner: Slot,
        cause: String,
        wave_summons: &mut Vec<ChainSummonRecord>,
    ) -> Option<Slot> {
        if self.summons_by_side[side] >= SUMMON_LIMIT {
            return None;
        }
        let id = self.units[side].len();
        let slot = Slot(side, id);
        let token = LiveUnit::summoned_token(slot, hp);
        self.units[side].push(token);
        self.order[side].insert(0, id);
        self.summons_by_side[side] += 1;
        wave_summons.push(ChainSummonRecord {
            slot,
            name: "Summon".into(),
            portrait: "Spore".into(),
            power: 1,
            health: hp.max(1),
            summoner,
            cause,
            is_skeleton: false,
        });
        Some(slot)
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
    target: Slot,
    carrier: Option<Slot>,
    cause_summary: String,
    causal_path: Vec<Slot>,
}

fn resolve_condition_target(
    state: &mut BattleState,
    owner: Slot,
    target: ConditionTarget,
    event: &BattleEvent,
) -> Option<Slot> {
    let enemy_side = 1 - owner.0;
    match target {
        ConditionTarget::SelfUnit => Some(owner),
        ConditionTarget::Opponent => match *event {
            BattleEvent::AfterStrike { opponent, .. } => Some(opponent),
            _ => state.front(enemy_side),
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
        ConditionTarget::FrontAlly => state.front(owner.0),
        ConditionTarget::FrontEnemy => state.front(enemy_side),
        ConditionTarget::LastAlly => state.living(owner.0).last().copied(),
        ConditionTarget::LastEnemy => state.living(enemy_side).last().copied(),
        ConditionTarget::RandomEnemy => {
            let living = state.living(enemy_side);
            if living.is_empty() {
                None
            } else {
                let idx = state.rng.gen_range(living.len());
                Some(living[idx])
            }
        }
        ConditionTarget::RandomAlly => {
            let living = state.living(owner.0);
            if living.is_empty() {
                None
            } else {
                let idx = state.rng.gen_range(living.len());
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
        ConditionTarget::HighestHpEnemy => state
            .living(enemy_side)
            .into_iter()
            .max_by_key(|&s| state.unit(s).map_or(0, |u| u.health)),
        ConditionTarget::HighestPowerEnemy => state
            .living(enemy_side)
            .into_iter()
            .max_by_key(|&s| state.unit(s).map_or(0, |u| u.power)),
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

#[allow(clippy::too_many_arguments)]
fn execute_link_chain(
    state: &mut BattleState,
    round_index: usize,
    wave_index: usize,
    act: QueuedActivation,
    depth: usize,
    wave_events: &mut Vec<CausalEventRecord>,
    wave_summons: &mut Vec<ChainSummonRecord>,
    new_deaths: &mut Vec<(Slot, Option<Slot>, Vec<Slot>)>,
    new_summons: &mut Vec<(Slot, Slot, Vec<Slot>)>,
    new_damages: &mut Vec<(Slot, Option<Slot>, Vec<Slot>)>,
    delayed_activations: &mut Vec<QueuedActivation>,
) {
    if depth >= MAX_CHAIN_DEPTH || act.links.is_empty() {
        return;
    }
    let link = act.links[0].clone();
    let remaining = act.links[1..].to_vec();
    let owner_side = act.owner.0;
    let bonus = state.upgrade_bonus(owner_side, link.ability);
    let strength = link.level.saturating_add(bonus);

    let mut path = act.causal_path.clone();
    if !path.contains(&act.owner) {
        path.push(act.owner);
    }

    match link.ability {
        AbilityColor::MagicMissile => {
            let Some(target_alive_before) = state.unit(act.target).map(LiveUnit::alive) else {
                return;
            };
            if !target_alive_before {
                return;
            }
            let (direct, absorbed, lethal) = state.apply_damage(act.target, strength);
            let cont = ContinuationEvent {
                kind: ContinuationKind::Hit {
                    damage_dealt: direct,
                    absorbed,
                    lethal,
                },
                participants: Participants {
                    primary: act.target,
                    secondary: Some(act.source),
                    carrier: act.carrier.or(Some(act.source)),
                },
            };
            let rec = CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: act.source,
                target: act.target,
                ability: AbilityColor::MagicMissile,
                strength,
                cause_summary: format!("{} -> Magic Missile {}", act.cause_summary, strength),
                continuation: Some(cont.kind),
                lethal_contact: lethal,
                absorbed_contact: absorbed > 0 && direct == 0,
                delayed: false,
                raised_skeleton: None,
            };
            state.all_causal.push(rec.clone());
            wave_events.push(rec);

            if direct > 0 {
                new_damages.push((act.target, Some(act.owner), path.clone()));
            }
            if absorbed > 0 {
                trigger_shield_absorptions(
                    state,
                    act.target,
                    act.owner,
                    absorbed,
                    &path,
                    delayed_activations,
                );
            }
            // Every landed hit continues immediately (including lethal or fully absorbed)
            // BEFORE death sweep runs so Plague takes hold on lethal contact in time for death!
            if !remaining.is_empty() {
                execute_link_chain(
                    state,
                    round_index,
                    wave_index,
                    QueuedActivation {
                        owner: act.owner,
                        chain_id: act.chain_id,
                        link_index: act.link_index + 1,
                        links: remaining,
                        source: act.target,
                        target: cont.participants.primary,
                        carrier: cont.participants.carrier,
                        cause_summary: if lethal {
                            format!("Magic Missile {} lethal hit", strength)
                        } else if absorbed > 0 && direct == 0 {
                            format!("Magic Missile {} absorbed hit", strength)
                        } else {
                            format!("Magic Missile {} hit", strength)
                        },
                        causal_path: path.clone(),
                    },
                    depth + 1,
                    wave_events,
                    wave_summons,
                    new_deaths,
                    new_summons,
                    new_damages,
                    delayed_activations,
                );
            }
            if lethal {
                new_deaths.push((act.target, Some(act.owner), path));
            }
        }
        AbilityColor::Ricochet => {
            let enemy_side = 1 - owner_side;
            for hit_i in 0..strength {
                let target = if hit_i == 0 && state.unit(act.target).is_some_and(LiveUnit::alive) {
                    act.target
                } else {
                    let living = state.living(enemy_side);
                    if living.is_empty() {
                        break;
                    }
                    let idx = state.rng.gen_range(living.len());
                    living[idx]
                };
                let (direct, absorbed, lethal) = state.apply_damage(target, 1);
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
                let rec = CausalEventRecord {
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
                };
                state.all_causal.push(rec.clone());
                wave_events.push(rec);
                if direct > 0 {
                    new_damages.push((target, Some(act.owner), path.clone()));
                }
                if absorbed > 0 {
                    trigger_shield_absorptions(
                        state,
                        target,
                        act.owner,
                        absorbed,
                        &path,
                        delayed_activations,
                    );
                }
                if !remaining.is_empty() {
                    execute_link_chain(
                        state,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining.clone(),
                            source: target,
                            target: cont.participants.primary,
                            carrier: cont.participants.carrier,
                            cause_summary: format!("Ricochet hit {}", hit_i + 1),
                            causal_path: path.clone(),
                        },
                        depth + 1,
                        wave_events,
                        wave_summons,
                        new_deaths,
                        new_summons,
                        new_damages,
                        delayed_activations,
                    );
                }
                if lethal {
                    new_deaths.push((target, Some(act.owner), path.clone()));
                }
            }
        }
        AbilityColor::Plague => {
            // Plague CAN take hold on a target that just took lethal contact in this link chain!
            let Some(u) = state.unit_mut(act.target) else {
                return;
            };
            if u.death_processed {
                return;
            }
            let was_lethal_contact = !u.alive();
            u.plague = u.plague.saturating_add(strength);
            let has_delayed = !remaining.is_empty();
            if has_delayed {
                u.plague_chains.push(DelayedLinkChain {
                    owner: act.owner,
                    chain_id: act.chain_id,
                    next_link_index: act.link_index + 1,
                    remaining,
                    cause_prefix: format!("Plague {} Skeleton strike", strength),
                });
            }
            let rec = CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: act.source,
                target: act.target,
                ability: AbilityColor::Plague,
                strength,
                cause_summary: format!("{} -> Plague {}", act.cause_summary, strength),
                continuation: has_delayed.then_some(ContinuationKind::PlagueSkeletonStrike),
                lethal_contact: was_lethal_contact,
                absorbed_contact: false,
                delayed: has_delayed,
                raised_skeleton: None,
            };
            state.all_causal.push(rec.clone());
            wave_events.push(rec);
        }
        AbilityColor::Shield => {
            let Some(u) = state.unit_mut(act.target) else {
                return;
            };
            if !u.alive() {
                return;
            }
            u.shield = u.shield.saturating_add(strength);
            let has_delayed = !remaining.is_empty();
            if has_delayed {
                u.shield_chains.push(DelayedLinkChain {
                    owner: act.owner,
                    chain_id: act.chain_id,
                    next_link_index: act.link_index + 1,
                    remaining,
                    cause_prefix: format!("Shield {} absorbed", strength),
                });
            }
            let rec = CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: act.source,
                target: act.target,
                ability: AbilityColor::Shield,
                strength,
                cause_summary: format!("{} -> Shield {}", act.cause_summary, strength),
                continuation: has_delayed.then_some(ContinuationKind::ShieldAbsorbed { absorbed: 0 }),
                lethal_contact: false,
                absorbed_contact: false,
                delayed: has_delayed,
                raised_skeleton: None,
            };
            state.all_causal.push(rec.clone());
            wave_events.push(rec);
        }
        AbilityColor::Summon => {
            let side = act.owner.0;
            if let Some(summoned) = state.spawn_front_token(
                side,
                strength,
                act.owner,
                format!("{} -> Summon 1/{}", act.cause_summary, strength),
                wave_summons,
            ) {
                let rec = CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.source,
                    target: summoned,
                    ability: AbilityColor::Summon,
                    strength,
                    cause_summary: format!("{} -> Summon 1/{}", act.cause_summary, strength),
                    continuation: Some(ContinuationKind::SummonArrived),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: false,
                    raised_skeleton: None,
                };
                state.all_causal.push(rec.clone());
                wave_events.push(rec);
                new_summons.push((summoned, act.owner, path.clone()));
                if !remaining.is_empty() {
                    execute_link_chain(
                        state,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining,
                            source: summoned,
                            target: summoned,
                            carrier: Some(summoned),
                            cause_summary: format!("Summon 1/{} arrived", strength),
                            causal_path: path,
                        },
                        depth + 1,
                        wave_events,
                        wave_summons,
                        new_deaths,
                        new_summons,
                        new_damages,
                        delayed_activations,
                    );
                }
            }
        }
        AbilityColor::BoneCannon => {
            // Sacrifices the friendly carrier of this branch (prioritizing a summon carrier).
            // Never sacrifices an enemy or substitutes an unrelated ally when absent.
            let candidate = act
                .carrier
                .filter(|&c| {
                    c.0 == owner_side
                        && state
                            .unit(c)
                            .is_some_and(|u| u.alive() && (u.is_summon || c == act.owner))
                })
                .or_else(|| {
                    act.carrier.filter(|&c| {
                        c.0 == owner_side && state.unit(c).is_some_and(LiveUnit::alive)
                    })
                });
            let Some(carrier) = candidate else {
                return;
            };
            let remaining_hp = state.unit(carrier).map_or(0, |u| u.health);
            if remaining_hp == 0 {
                return;
            }
            if let Some(u) = state.unit_mut(carrier) {
                u.health = 0;
            }
            let sacrifice_rec = CausalEventRecord {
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
                    act.cause_summary,
                    strength,
                    state.unit(carrier).map_or("carrier", |u| u.name.as_str()),
                    remaining_hp
                ),
                continuation: Some(ContinuationKind::BoneCannonSacrifice {
                    sacrificed_hp: remaining_hp,
                }),
                lethal_contact: true,
                absorbed_contact: false,
                delayed: false,
                raised_skeleton: None,
            };
            state.all_causal.push(sacrifice_rec.clone());
            wave_events.push(sacrifice_rec);

            // If next link is Rebirth, it catches the sacrificed carrier ONCE per life.
            let next_is_rebirth = remaining
                .first()
                .is_some_and(|l| l.ability == AbilityColor::Rebirth);
            if next_is_rebirth {
                execute_link_chain(
                    state,
                    round_index,
                    wave_index,
                    QueuedActivation {
                        owner: act.owner,
                        chain_id: act.chain_id,
                        link_index: act.link_index + 1,
                        links: remaining.clone(),
                        source: carrier,
                        target: carrier,
                        carrier: Some(carrier),
                        cause_summary: format!("Bone Cannon {} sacrifice", strength),
                        causal_path: path.clone(),
                    },
                    depth + 1,
                    wave_events,
                    wave_summons,
                    new_deaths,
                    new_summons,
                    new_damages,
                    delayed_activations,
                );
            } else {
                new_deaths.push((carrier, Some(act.owner), path.clone()));
            }

            // Fire one `strength`-damage shard per remaining HP at distinct living enemies.
            let enemy_side = 1 - owner_side;
            let mut pool = state.living(enemy_side);
            let mut chosen = Vec::new();
            let shard_count = usize::from(remaining_hp).min(pool.len());
            for _ in 0..shard_count {
                let idx = state.rng.gen_range(pool.len());
                chosen.push(pool.remove(idx));
            }
            for target in chosen {
                let (direct, absorbed, lethal) = state.apply_damage(target, strength);
                let rec = CausalEventRecord {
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
                    continuation: Some(ContinuationKind::BoneCannonShardHit {
                        damage_dealt: direct,
                        absorbed,
                        lethal,
                    }),
                    lethal_contact: lethal,
                    absorbed_contact: absorbed > 0 && direct == 0,
                    delayed: false,
                    raised_skeleton: None,
                };
                state.all_causal.push(rec.clone());
                wave_events.push(rec);
                if direct > 0 {
                    new_damages.push((target, Some(act.owner), path.clone()));
                }
                if absorbed > 0 {
                    trigger_shield_absorptions(
                        state,
                        target,
                        act.owner,
                        absorbed,
                        &path,
                        delayed_activations,
                    );
                }
                if !remaining.is_empty() && !next_is_rebirth {
                    execute_link_chain(
                        state,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining.clone(),
                            source: target,
                            target,
                            carrier: Some(act.owner),
                            cause_summary: format!("Bone Cannon {} shard hit", strength),
                            causal_path: path.clone(),
                        },
                        depth + 1,
                        wave_events,
                        wave_summons,
                        new_deaths,
                        new_summons,
                        new_damages,
                        delayed_activations,
                    );
                }
                if lethal {
                    new_deaths.push((target, Some(act.owner), path.clone()));
                }
            }
        }
        AbilityColor::Rebirth => {
            let Some(u) = state.unit_mut(act.target) else {
                return;
            };
            if u.rebirth_used {
                return;
            }
            if !u.alive() {
                // Immediate return (e.g. catching a unit just sacrificed by Bone Cannon or AllyDeath -> FallenAlly).
                u.rebirth_used = true;
                u.health = strength.max(1);
                u.death_processed = false;
                let rec = CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.source,
                    target: act.target,
                    ability: AbilityColor::Rebirth,
                    strength,
                    cause_summary: format!("{} -> Rebirth {} returned", act.cause_summary, strength),
                    continuation: Some(ContinuationKind::RebirthReturned { hp: strength.max(1) }),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: false,
                    raised_skeleton: None,
                };
                state.all_causal.push(rec.clone());
                wave_events.push(rec);
                if !remaining.is_empty() {
                    execute_link_chain(
                        state,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining,
                            source: act.target,
                            target: act.target,
                            carrier: Some(act.target),
                            cause_summary: format!("Rebirth {} return", strength),
                            causal_path: path,
                        },
                        depth + 1,
                        wave_events,
                        wave_summons,
                        new_deaths,
                        new_summons,
                        new_damages,
                        delayed_activations,
                    );
                }
            } else {
                // Arm Rebirth once for when the living recipient falls.
                u.rebirth_hp = u.rebirth_hp.max(strength);
                let has_delayed = !remaining.is_empty();
                if has_delayed {
                    u.rebirth_chains.push(DelayedLinkChain {
                        owner: act.owner,
                        chain_id: act.chain_id,
                        next_link_index: act.link_index + 1,
                        remaining,
                        cause_prefix: format!("Rebirth {} return", strength),
                    });
                }
                let rec = CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.source,
                    target: act.target,
                    ability: AbilityColor::Rebirth,
                    strength,
                    cause_summary: format!("{} -> Rebirth {} armed", act.cause_summary, strength),
                    continuation: has_delayed.then_some(ContinuationKind::RebirthReturned { hp: strength }),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: has_delayed,
                    raised_skeleton: None,
                };
                state.all_causal.push(rec.clone());
                wave_events.push(rec);
            }
        }
        AbilityColor::Betray => {
            let Some(betrayer_pwr) = state
                .unit(act.target)
                .filter(|u| u.alive())
                .map(|u| u.power)
            else {
                return;
            };
            let side = act.target.0;
            let living = state.living(side);
            let Some(pos) = living.iter().position(|&s| s == act.target) else {
                return;
            };
            let mut neighbors = Vec::new();
            if pos > 0 {
                neighbors.push(living[pos - 1]);
            }
            if pos + 1 < living.len() {
                neighbors.push(living[pos + 1]);
            }
            let dmg = betrayer_pwr.saturating_mul(strength.max(1));
            for neighbor in neighbors {
                let (direct, absorbed, lethal) = state.apply_damage(neighbor, dmg);
                let rec = CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.target,
                    target: neighbor,
                    ability: AbilityColor::Betray,
                    strength,
                    cause_summary: format!("{} -> Betray {}", act.cause_summary, strength),
                    continuation: Some(ContinuationKind::BetrayHit {
                        damage_dealt: direct,
                        absorbed,
                        lethal,
                    }),
                    lethal_contact: lethal,
                    absorbed_contact: absorbed > 0 && direct == 0,
                    delayed: false,
                    raised_skeleton: None,
                };
                state.all_causal.push(rec.clone());
                wave_events.push(rec);
                if direct > 0 {
                    new_damages.push((neighbor, Some(act.target), path.clone()));
                }
                if absorbed > 0 {
                    trigger_shield_absorptions(
                        state,
                        neighbor,
                        act.target,
                        absorbed,
                        &path,
                        delayed_activations,
                    );
                }
                if !remaining.is_empty() {
                    execute_link_chain(
                        state,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining.clone(),
                            source: act.target,
                            target: neighbor,
                            carrier: act.carrier,
                            cause_summary: format!("Betray {} hit", strength),
                            causal_path: path.clone(),
                        },
                        depth + 1,
                        wave_events,
                        wave_summons,
                        new_deaths,
                        new_summons,
                        new_damages,
                        delayed_activations,
                    );
                }
                if lethal {
                    new_deaths.push((neighbor, Some(act.target), path.clone()));
                }
            }
        }
        AbilityColor::Swap => {
            let side = act.target.0;
            let mut exchanged_with = Vec::new();
            for _ in 0..strength {
                let living = state.living(side);
                let Some(pos) = living.iter().position(|&s| s == act.target) else {
                    break;
                };
                let next_pos = if pos + 1 < living.len() {
                    pos + 1
                } else if pos > 0 {
                    pos - 1
                } else {
                    break;
                };
                let other = living[next_pos];
                let idx_a = state.order[side].iter().position(|&id| id == act.target.1);
                let idx_b = state.order[side].iter().position(|&id| id == other.1);
                if let (Some(ia), Some(ib)) = (idx_a, idx_b) {
                    state.order[side].swap(ia, ib);
                    exchanged_with.push(other);
                }
            }
            for other in exchanged_with {
                let rec = CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: act.chain_id,
                    link_index: act.link_index,
                    owner: act.owner,
                    source: act.target,
                    target: other,
                    ability: AbilityColor::Swap,
                    strength,
                    cause_summary: format!("{} -> Swap {}", act.cause_summary, strength),
                    continuation: Some(ContinuationKind::SwapExchange),
                    lethal_contact: false,
                    absorbed_contact: false,
                    delayed: false,
                    raised_skeleton: None,
                };
                state.all_causal.push(rec.clone());
                wave_events.push(rec);
                if !remaining.is_empty() {
                    execute_link_chain(
                        state,
                        round_index,
                        wave_index,
                        QueuedActivation {
                            owner: act.owner,
                            chain_id: act.chain_id,
                            link_index: act.link_index + 1,
                            links: remaining.clone(),
                            source: act.target,
                            target: other,
                            carrier: act.carrier,
                            cause_summary: format!("Swap {} exchange", strength),
                            causal_path: path.clone(),
                        },
                        depth + 1,
                        wave_events,
                        wave_summons,
                        new_deaths,
                        new_summons,
                        new_damages,
                        delayed_activations,
                    );
                }
            }
        }
        AbilityColor::Feast => {
            let Some(u) = state.unit_mut(act.target) else {
                return;
            };
            if !u.alive() {
                return;
            }
            u.feast_mark = u.feast_mark.saturating_add(strength);
            let has_delayed = !remaining.is_empty();
            if has_delayed {
                u.feast_chains.push(DelayedLinkChain {
                    owner: act.owner,
                    chain_id: act.chain_id,
                    next_link_index: act.link_index + 1,
                    remaining,
                    cause_prefix: format!("Feast {} stolen", strength),
                });
            }
            let rec = CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: act.chain_id,
                link_index: act.link_index,
                owner: act.owner,
                source: act.source,
                target: act.target,
                ability: AbilityColor::Feast,
                strength,
                cause_summary: format!("{} -> Feast {}", act.cause_summary, strength),
                continuation: has_delayed.then_some(ContinuationKind::FeastStolen { stolen: 0 }),
                lethal_contact: false,
                absorbed_contact: false,
                delayed: has_delayed,
                raised_skeleton: None,
            };
            state.all_causal.push(rec.clone());
            wave_events.push(rec);
        }
    }
}

fn trigger_shield_absorptions(
    state: &mut BattleState,
    bearer: Slot,
    attacker: Slot,
    absorbed: u16,
    causal_path: &[Slot],
    out: &mut Vec<QueuedActivation>,
) {
    let chains = match state.unit_mut(bearer) {
        Some(u) if !u.shield_chains.is_empty() => std::mem::take(&mut u.shield_chains),
        _ => return,
    };
    for delayed in chains {
        if causal_path.contains(&delayed.owner) {
            continue;
        }
        out.push(QueuedActivation {
            owner: delayed.owner,
            chain_id: delayed.chain_id,
            link_index: delayed.next_link_index,
            links: delayed.remaining,
            source: bearer,
            target: attacker,
            carrier: Some(bearer),
            cause_summary: format!("{} ({} dmg)", delayed.cause_prefix, absorbed),
            causal_path: causal_path.to_vec(),
        });
    }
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
    let mut handled = HashSet::new();
    for (fallen, killer, path) in deaths {
        if !handled.insert(*fallen) {
            continue;
        }
        let Some(u) = state.unit_mut(*fallen) else {
            continue;
        };
        if u.alive() || u.death_processed {
            continue;
        }
        // Check armed Rebirth (returns once at rebirth_hp instead of staying dead).
        if u.rebirth_hp > 0 && !u.rebirth_used {
            let hp = u.rebirth_hp;
            u.rebirth_hp = 0;
            u.rebirth_used = true;
            u.health = hp;
            let chains = std::mem::take(&mut u.rebirth_chains);
            let rec = CausalEventRecord {
                round: round_index,
                wave: wave_index,
                chain_id: state.alloc_chain_id(),
                link_index: 0,
                owner: *fallen,
                source: *fallen,
                target: *fallen,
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
                    delayed_activations.push(QueuedActivation {
                        owner: delayed.owner,
                        chain_id: delayed.chain_id,
                        link_index: delayed.next_link_index,
                        links: delayed.remaining,
                        source: *fallen,
                        target: killer.unwrap_or(*fallen),
                        carrier: Some(*fallen),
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
            fallen: *fallen,
            killer: *killer,
            causal_path: path.clone(),
        });

        // Plague-marked death raises a friendly 1/4 Skeleton on the opposite front!
        if had_plague {
            let dest_side = 1 - fallen.0;
            let cause = format!("Plague death ({}) -> Skeleton 1/4", fallen_name);
            if let Some(skel_slot) = state.spawn_front_skeleton(
                dest_side,
                plague_chains,
                *fallen,
                cause.clone(),
                wave_summons,
            ) {
                let rec = CausalEventRecord {
                    round: round_index,
                    wave: wave_index,
                    chain_id: state.alloc_chain_id(),
                    link_index: 0,
                    owner: skel_slot,
                    source: *fallen,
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
                    summoner: *fallen,
                    causal_path: path.clone(),
                });
            }
        }
    }
}

/// Simulate a complete deterministic Ability Chains battle between two lineups.
pub fn simulate_chains(teams: &[Vec<ChainUnit>; 2], seed: u32) -> ChainBattleLog {
    let mut state = BattleState::new(teams, seed);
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
        let (l_direct, l_abs, l_fell) = state.apply_damage(left_front, r_before.power);
        let (r_direct, r_abs, r_fell) = state.apply_damage(right_front, l_before.power);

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

        // Check Feast steals & Skeleton strike continuations from the front-pair strike.
        for (striker, target, direct, absorbed, fell) in [
            (left_front, right_front, r_direct, r_abs, l_fell),
            (right_front, left_front, l_direct, l_abs, r_fell),
        ] {
            // Skeleton strike launches its delayed Plague chain as a fresh chain!
            let skel_chains = std::mem::take(&mut state.unit_mut(striker).unwrap().skeleton_strike_chains);
            for delayed in skel_chains {
                pending_delayed.push(QueuedActivation {
                    owner: striker,
                    chain_id: state.alloc_chain_id(),
                    link_index: delayed.next_link_index,
                    links: delayed.remaining,
                    source: striker,
                    target,
                    carrier: Some(striker),
                    cause_summary: delayed.cause_prefix,
                    causal_path: Vec::new(),
                });
            }

            // Feast mark triggers when an opposing unit strikes marked prey.
            if state.unit(target).is_some_and(|u| u.feast_mark > 0) && !fell {
                let feast_amt = state.unit(target).unwrap().feast_mark;
                let feast_chains = std::mem::take(&mut state.unit_mut(target).unwrap().feast_chains);
                state.unit_mut(target).unwrap().feast_mark = 0;
                if let Some(u) = state.unit_mut(striker) {
                    u.health = u.health.saturating_add(feast_amt);
                    u.base_health = u.base_health.saturating_add(feast_amt);
                }
                for delayed in feast_chains {
                    pending_delayed.push(QueuedActivation {
                        owner: delayed.owner,
                        chain_id: delayed.chain_id,
                        link_index: delayed.next_link_index,
                        links: delayed.remaining,
                        source: striker,
                        target,
                        carrier: Some(striker),
                        cause_summary: format!("{} (+{} HP)", delayed.cause_prefix, feast_amt),
                        causal_path: Vec::new(),
                    });
                }
            }

            if absorbed > 0 {
                trigger_shield_absorptions(
                    &mut state,
                    target,
                    striker,
                    absorbed,
                    &[],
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
            if !fell {
                pending_events.push(BattleEvent::AfterStrike {
                    striker,
                    opponent: target,
                    causal_path: Vec::new(),
                });
            } else {
                strike_deaths.push((striker, Some(target), Vec::new()));
            }
        }

        // Process deaths from the strike itself (including Plague-marked deaths raising Skeletons).
        if !strike_deaths.is_empty() {
            let mut death_wave_events = Vec::new();
            let mut death_wave_summons = Vec::new();
            process_pending_deaths(
                &mut state,
                round_index,
                0,
                &strike_deaths,
                &mut death_wave_events,
                &mut death_wave_summons,
                &mut pending_events,
                &mut pending_delayed,
            );
            if !death_wave_events.is_empty() || !death_wave_summons.is_empty() {
                waves.push(ChainWave {
                    wave_index: waves.len(),
                    events: death_wave_events,
                    summons: death_wave_summons,
                    after: state.snapshot(),
                    turn_end_tick: false,
                    fatigue_level: None,
                });
            }
        }

        // 2. Simultaneous reaction waves.
        for _ in 0..MAX_WAVES_PER_ROUND {
            if pending_events.is_empty() && pending_delayed.is_empty() {
                break;
            }
            let wave_index = waves.len();
            let current_events = std::mem::take(&mut pending_events);
            let mut activations = std::mem::take(&mut pending_delayed);

            // Collect matching reactions from all units using wave-start snapshot.
            let mut unit_slots = Vec::new();
            for side in 0..2 {
                for &id in &state.order[side] {
                    unit_slots.push(Slot(side, id));
                }
            }
            for ev in &current_events {
                let ev_path = match ev {
                    BattleEvent::AfterStrike { causal_path, .. }
                    | BattleEvent::Death { causal_path, .. }
                    | BattleEvent::Summon { causal_path, .. }
                    | BattleEvent::Damage { causal_path, .. } => causal_path,
                };
                for &owner in &unit_slots {
                    if ev_path.contains(&owner) {
                        continue;
                    }
                    let (owner_alive, cond, chain) = match state.unit(owner) {
                        Some(u) if !u.chain.is_empty() => (u.alive(), u.condition, u.chain.clone()),
                        _ => continue,
                    };
                    let Some(cond) = cond else { continue };
                    if !condition_matches(owner, owner_alive, cond, ev) {
                        continue;
                    }
                    let Some(target) = resolve_condition_target(&mut state, owner, cond.target, ev) else {
                        continue;
                    };
                    let chain_id = state.alloc_chain_id();
                    let cause_summary = match ev {
                        BattleEvent::AfterStrike { .. } => "After Strike".to_owned(),
                        BattleEvent::Death { fallen, .. } => {
                            let fallen_name = state
                                .unit(*fallen)
                                .map_or("unit", |u| u.name.as_str());
                            format!("{} ({})", cond.trigger.name(), fallen_name)
                        }
                        BattleEvent::Summon { .. } => cond.trigger.name().to_owned(),
                        BattleEvent::Damage { .. } => cond.trigger.name().to_owned(),
                    };
                    activations.push(QueuedActivation {
                        owner,
                        chain_id,
                        link_index: 0,
                        links: chain,
                        source: owner,
                        target,
                        carrier: Some(owner),
                        cause_summary,
                        causal_path: ev_path.clone(),
                    });
                }
            }

            if activations.is_empty() {
                break;
            }

            let mut wave_events = Vec::new();
            let mut wave_summons = Vec::new();
            let mut wave_deaths = Vec::new();
            let mut wave_summon_events = Vec::new();
            let mut wave_damage_events = Vec::new();

            for act in activations {
                execute_link_chain(
                    &mut state,
                    round_index,
                    wave_index,
                    act,
                    0,
                    &mut wave_events,
                    &mut wave_summons,
                    &mut wave_deaths,
                    &mut wave_summon_events,
                    &mut wave_damage_events,
                    &mut pending_delayed,
                );
            }

            for (s, summoner, p) in wave_summon_events {
                pending_events.push(BattleEvent::Summon {
                    summoned: s,
                    summoner,
                    causal_path: p,
                });
            }
            for (v, a, p) in wave_damage_events {
                pending_events.push(BattleEvent::Damage {
                    victim: v,
                    attacker: a,
                    causal_path: p,
                });
            }

            // Process deaths from this wave (Plague-infected lethal hits raise Skeletons here!).
            process_pending_deaths(
                &mut state,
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

        // 3. End-of-turn Plague tick (old charges deal damage; new charges mature for next turn).
        let mut tick_deaths = Vec::new();
        let mut tick_events = Vec::new();
        let mut tick_summons = Vec::new();
        for side in 0..2 {
            let living = state.living(side);
            for slot in living {
                let old_plague = state.unit(slot).map_or(0, |u| u.plague_old);
                if old_plague > 0 {
                    let (direct, absorbed, lethal) = state.apply_damage(slot, old_plague);
                    let rec = CausalEventRecord {
                        round: round_index,
                        wave: waves.len(),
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
                    if lethal {
                        tick_deaths.push((slot, None, Vec::new()));
                    }
                }
            }
        }
        if !tick_events.is_empty() {
            let mut next_ev = Vec::new();
            let mut next_del = Vec::new();
            process_pending_deaths(
                &mut state,
                round_index,
                waves.len(),
                &tick_deaths,
                &mut tick_events,
                &mut tick_summons,
                &mut next_ev,
                &mut next_del,
            );
            waves.push(ChainWave {
                wave_index: waves.len(),
                events: tick_events,
                summons: tick_summons,
                after: state.snapshot(),
                turn_end_tick: true,
                fatigue_level: None,
            });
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
            for side in 0..2 {
                for slot in state.living(side) {
                    let (_, _, lethal) = state.apply_damage(slot, dmg);
                    if lethal {
                        fat_deaths.push((slot, None, Vec::new()));
                    }
                }
            }
            let mut next_ev = Vec::new();
            let mut next_del = Vec::new();
            process_pending_deaths(
                &mut state,
                round_index,
                waves.len(),
                &fat_deaths,
                &mut fat_events,
                &mut fat_summons,
                &mut next_ev,
                &mut next_del,
            );
            waves.push(ChainWave {
                wave_index: waves.len(),
                events: fat_events,
                summons: fat_summons,
                after: state.snapshot(),
                turn_end_tick: false,
                fatigue_level: Some(f),
            });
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
        seed,
        rounds,
        outcome,
        causal_trace: state.all_causal,
    }
}
