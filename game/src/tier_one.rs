//! Data-driven hero pool, dynamic lineup state, all 9 contextual triggers, and
//! simultaneous reaction waves — completely independent of playback.
use crate::{
    duel::{self, Creature, Pair, SUMMON_LIMIT},
    fusion::{FusedUnit, FusionChoice},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    ops::{Index, IndexMut},
    path::Path,
    sync::LazyLock,
};

pub const DEFAULT_HEROES_JSON: &str = include_str!("../assets/data/heroes.json");
pub const MAX_WAVES_PER_ROUND: usize = 32;
pub const FATIGUE_START: usize = 20;

/// All 9 agreed contextual event triggers from `DESIGN.md` (`games#111`, `games#112`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Trigger {
    AfterStrike,
    Death,
    AllyDeath,
    EnemyDeath,
    AllySummon,
    EnemySummon,
    DamageReceived,
    DamageDealt,
    StatusReceived,
}

impl Trigger {
    pub const ALL: [Self; 9] = [
        Self::AfterStrike,
        Self::Death,
        Self::AllyDeath,
        Self::EnemyDeath,
        Self::AllySummon,
        Self::EnemySummon,
        Self::DamageReceived,
        Self::DamageDealt,
        Self::StatusReceived,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::AfterStrike => "After Strike",
            Self::Death => "Death",
            Self::AllyDeath => "Ally Death",
            Self::EnemyDeath => "Enemy Death",
            Self::AllySummon => "Ally Summon",
            Self::EnemySummon => "Enemy Summon",
            Self::DamageReceived => "Damage Received",
            Self::DamageDealt => "Damage Dealt",
            Self::StatusReceived => "Status Received",
        }
    }

    /// Role name for `Target::TriggerTarget` on this event (`DESIGN.md` table).
    pub const fn trigger_target_role(self) -> (&'static str, bool) {
        match self {
            Self::AfterStrike => ("Opponent just struck", false),
            Self::Death => ("Self", true),
            Self::AllyDeath => ("Fallen ally", true),
            Self::EnemyDeath => ("Fallen enemy", true),
            Self::AllySummon => ("Summoned ally", false),
            Self::EnemySummon => ("Summoned enemy", false),
            Self::DamageReceived => ("Self", false),
            Self::DamageDealt => ("Victim", false),
            Self::StatusReceived => ("Self", false),
        }
    }

    /// Role name for `Target::Caster` on this event (`DESIGN.md` table).
    pub const fn caster_role(self) -> &'static str {
        match self {
            Self::AfterStrike => "Self",
            Self::Death | Self::AllyDeath | Self::EnemyDeath => "Killer",
            Self::AllySummon | Self::EnemySummon => "Summoner",
            Self::DamageReceived => "Attacker",
            Self::DamageDealt => "Self",
            Self::StatusReceived => "Status source",
        }
    }

    /// True if allowed in Tier 1 (`DESIGN.md` Tier 1 pool: AfterStrike, Death, AllyDeath, EnemyDeath).
    pub const fn is_tier1_allowed(self) -> bool {
        matches!(
            self,
            Self::AfterStrike | Self::Death | Self::AllyDeath | Self::EnemyDeath
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Target {
    Owner,
    TriggerTarget,
    Caster,
    FrontAlly,
    FrontEnemy,
    RandomEnemy,
}

impl Target {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Owner => "Self",
            Self::TriggerTarget => "Trigger Target",
            Self::Caster => "Caster",
            Self::FrontAlly => "Front Ally",
            Self::FrontEnemy => "Front Enemy",
            Self::RandomEnemy => "Random Enemy",
        }
    }

    /// Resolve who this selector picks for a given trigger, returning `(role_label, is_fallen)`.
    pub const fn resolve_role(self, trigger: Trigger) -> (&'static str, bool) {
        match self {
            Self::Owner => ("Self", matches!(trigger, Trigger::Death)),
            Self::TriggerTarget => trigger.trigger_target_role(),
            Self::Caster => (trigger.caster_role(), false),
            Self::FrontAlly => ("Front Ally", false),
            Self::FrontEnemy => ("Front Enemy", false),
            Self::RandomEnemy => ("Random Enemy", false),
        }
    }

    /// True if allowed in Tier 1 (`DESIGN.md` Tier 1 pool: single-target non-stat selectors only).
    pub const fn is_tier1_allowed(self) -> bool {
        matches!(
            self,
            Self::Owner
                | Self::TriggerTarget
                | Self::Caster
                | Self::FrontAlly
                | Self::FrontEnemy
                | Self::RandomEnemy
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Effect {
    Strength(u16),
    Vitality(u16),
    Weakness(u16),
    Expose(u16),
    Amnesia(u16),
    Decay(u16),
    MagicMissile(u16),
    Shield(u16),
    /// Summons a unit with `(power, health)` immediately in front of the target
    /// (or at a dying target's position) on the target's side (`DESIGN.md` Summons).
    Summon { power: u16, health: u16 },
}

impl Effect {
    /// True when the effect can target a fallen unit's position (e.g. replacement summons).
    pub const fn allows_dead_target(self) -> bool {
        matches!(self, Self::Summon { .. })
    }

    /// True if allowed in Tier 1 (`DESIGN.md` Tier 1 pool: no summons or Tier 2+ effects).
    pub const fn is_tier1_allowed(self) -> bool {
        matches!(
            self,
            Self::Strength(_)
                | Self::Vitality(_)
                | Self::Weakness(_)
                | Self::Expose(_)
                | Self::Amnesia(_)
                | Self::Decay(_)
                | Self::MagicMissile(_)
                | Self::Shield(_)
        )
    }

    pub const fn is_status_add(self) -> bool {
        matches!(
            self,
            Self::Strength(_)
                | Self::Vitality(_)
                | Self::Weakness(_)
                | Self::Expose(_)
                | Self::Decay(_)
                | Self::Shield(_)
        )
    }

    pub fn parts(self) -> (&'static str, u16) {
        match self {
            Self::Strength(n) => ("Strength", n),
            Self::Weakness(n) => ("Weakness", n),
            Self::Vitality(n) => ("Vitality", n),
            Self::Decay(n) => ("Decay", n),
            Self::Shield(n) => ("Shield", n),
            Self::Expose(n) => ("Expose", n),
            Self::MagicMissile(n) => ("Magic Missile", n),
            Self::Amnesia(n) => ("Amnesia", n),
            Self::Summon { power, .. } => ("Summon", power),
        }
    }
}

impl std::fmt::Display for Effect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::Summon { power, health } => write!(f, "Summon {power}/{health}"),
            other => {
                let (name, value) = other.parts();
                write!(f, "{name} {value}")
            }
        }
    }
}

/// Validated data-driven hero definition loaded from `game/assets/data/heroes.json`
/// (embedded for WASM, loadable/overridable from disk for simulation and hot-reload).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hero {
    pub name: String,
    pub tier: u8,
    pub house: String,
    pub stats: Creature,
    pub trigger: Trigger,
    pub target: Target,
    pub effect: Effect,
    pub visual: Option<String>,
}

impl Hero {
    pub fn visual_name(&self) -> &str {
        self.visual.as_deref().unwrap_or(&self.name)
    }

    pub fn to_fused(&self) -> FusedUnit {
        FusedUnit::from_hero(self)
    }

    /// Minimum legal tier permitted by `DESIGN.md` component constraints.
    /// Tier 1 permits only Tier-1 triggers, single-target non-stat selectors, and non-summon Tier-1 effects.
    pub fn min_legal_tier(&self) -> u8 {
        if self.trigger.is_tier1_allowed()
            && self.target.is_tier1_allowed()
            && self.effect.is_tier1_allowed()
        {
            1
        } else {
            2
        }
    }
}

/// Optional stat/tier override for one hero in a `HeroPool` (used by `arena_sim`).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HeroOverride {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<u8>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct HeroRecord {
    name: String,
    tier: u8,
    house: String,
    power: u16,
    health: u16,
    trigger: Trigger,
    target: Target,
    effect: Effect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    visual: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct HeroPoolFile {
    version: u32,
    heroes: Vec<HeroRecord>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeroPool {
    heroes: Vec<Hero>,
}

static DEFAULT_POOL: LazyLock<HeroPool> = LazyLock::new(|| {
    HeroPool::from_json(DEFAULT_HEROES_JSON).expect("built-in heroes.json must be valid")
});

impl HeroPool {
    pub fn default_pool() -> &'static Self {
        &DEFAULT_POOL
    }

    pub fn from_json(src: &str) -> Result<Self, String> {
        let parsed: HeroPoolFile =
            serde_json::from_str(src).map_err(|e| format!("invalid heroes data: {e}"))?;
        if parsed.version != 1 {
            return Err(format!(
                "unsupported heroes data version {}, expected 1",
                parsed.version
            ));
        }
        if parsed.heroes.is_empty() {
            return Err("heroes data cannot be empty".into());
        }
        let mut seen = HashSet::with_capacity(parsed.heroes.len());
        let mut heroes = Vec::with_capacity(parsed.heroes.len());
        for rec in parsed.heroes {
            if rec.name.trim().is_empty() {
                return Err("hero name cannot be empty".into());
            }
            if !seen.insert(rec.name.clone()) {
                return Err(format!("duplicate hero '{}'", rec.name));
            }
            if !(1..=5).contains(&rec.tier) {
                return Err(format!(
                    "hero '{}' has invalid tier {} (expected 1..=5)",
                    rec.name, rec.tier
                ));
            }
            if rec.health == 0 {
                return Err(format!("hero '{}' must have health >= 1", rec.name));
            }
            heroes.push(Hero {
                name: rec.name,
                tier: rec.tier,
                house: rec.house,
                stats: Creature {
                    power: rec.power,
                    health: rec.health,
                },
                trigger: rec.trigger,
                target: rec.target,
                effect: rec.effect,
                visual: rec.visual,
            });
        }
        Ok(Self { heroes })
    }

    pub fn from_file(path: &Path) -> Result<Self, String> {
        let src = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        Self::from_json(&src)
    }

    pub fn to_pretty_json(&self) -> String {
        let file = HeroPoolFile {
            version: 1,
            heroes: self
                .heroes
                .iter()
                .map(|h| HeroRecord {
                    name: h.name.clone(),
                    tier: h.tier,
                    house: h.house.clone(),
                    power: h.stats.power,
                    health: h.stats.health,
                    trigger: h.trigger,
                    target: h.target,
                    effect: h.effect,
                    visual: h.visual.clone(),
                })
                .collect(),
        };
        serde_json::to_string_pretty(&file).expect("HeroPool serializes")
    }

    pub fn heroes(&self) -> &[Hero] {
        &self.heroes
    }

    pub fn get(&self, name: &str) -> Option<&Hero> {
        self.heroes.iter().find(|h| h.name == name)
    }

    pub fn by_tier(&self, tier: u8) -> impl Iterator<Item = &Hero> {
        self.heroes.iter().filter(move |h| h.tier == tier)
    }

    pub fn instantiate(&self, name: &str) -> Option<FusedUnit> {
        self.get(name).map(FusedUnit::from_hero)
    }

    pub fn fuse(&self, a: &str, b: &str, choice: FusionChoice) -> Result<FusedUnit, String> {
        let ua = self
            .instantiate(a)
            .ok_or_else(|| format!("unknown hero '{a}'"))?;
        let ub = self
            .instantiate(b)
            .ok_or_else(|| format!("unknown hero '{b}'"))?;
        Ok(FusedUnit::fuse_unrestricted(&ua, &ub, choice))
    }

    /// Produce a derived pool with stat overrides (used by balance simulations).
    pub fn with_stat_overrides(&self, overrides: &[(String, Creature)]) -> Result<Self, String> {
        let converted: Vec<HeroOverride> = overrides
            .iter()
            .map(|(name, stats)| HeroOverride {
                name: name.clone(),
                power: Some(stats.power),
                health: Some(stats.health),
                tier: None,
            })
            .collect();
        self.with_overrides(&converted)
    }

    /// Produce a derived pool with stat and/or tier overrides (used by balance simulations).
    pub fn with_overrides(&self, overrides: &[HeroOverride]) -> Result<Self, String> {
        let mut next = self.clone();
        for ov in overrides {
            let hero = next
                .heroes
                .iter_mut()
                .find(|h| h.name == ov.name)
                .ok_or_else(|| format!("override references unknown hero '{}'", ov.name))?;
            if let Some(power) = ov.power {
                hero.stats.power = power;
            }
            if let Some(health) = ov.health {
                if health == 0 {
                    return Err(format!("override for '{}' must have health >= 1", ov.name));
                }
                hero.stats.health = health;
            }
            if let Some(tier) = ov.tier {
                if !(1..=5).contains(&tier) {
                    return Err(format!(
                        "override for '{}' has invalid tier {} (expected 1..=5)",
                        ov.name, tier
                    ));
                }
                hero.tier = tier;
            }
        }
        Ok(next)
    }

    /// Construct a validated pool directly from an in-memory hero list.
    pub fn from_heroes(heroes: Vec<Hero>) -> Result<Self, String> {
        if heroes.is_empty() {
            return Err("heroes data cannot be empty".into());
        }
        let mut seen = HashSet::with_capacity(heroes.len());
        for hero in &heroes {
            if hero.name.trim().is_empty() {
                return Err("hero name cannot be empty".into());
            }
            if !seen.insert(hero.name.clone()) {
                return Err(format!("duplicate hero '{}'", hero.name));
            }
            if !(1..=5).contains(&hero.tier) {
                return Err(format!(
                    "hero '{}' has invalid tier {} (expected 1..=5)",
                    hero.name, hero.tier
                ));
            }
            if hero.stats.health == 0 {
                return Err(format!("hero '{}' must have health >= 1", hero.name));
            }
        }
        Ok(Self { heroes })
    }
}

/// Default validated hero roster loaded from `game/assets/data/heroes.json`.
pub fn roster() -> &'static [Hero] {
    HeroPool::default_pool().heroes()
}

/// Look up a hero by exact name in the default validated pool.
pub fn hero(name: &str) -> &'static Hero {
    HeroPool::default_pool()
        .get(name)
        .unwrap_or_else(|| panic!("missing hero '{name}' in heroes.json"))
}

/// Stable unit identifier `(side, id)`.
/// Original lineup slots keep IDs `0..initial_count[side]` for the entire battle;
/// combat summons receive monotonically increasing IDs starting at `initial_count[side]`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct Slot(pub usize, pub usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reaction {
    pub owner: Slot,
    pub target: Slot,
    pub effect: Effect,
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub struct Status {
    pub strength: u16,
    pub weakness: u16,
    pub vitality: u16,
    pub decay: u16,
    pub shield: u16,
    pub expose: u16,
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub struct State {
    pub status: Status,
    wounds: u16,
    base_power: u16,
    base_health: u16,
}

impl State {
    pub fn from_stats(stats: Creature) -> Self {
        Self {
            base_power: stats.power,
            base_health: stats.health,
            ..Self::default()
        }
    }

    pub fn stats(self) -> Creature {
        Creature {
            power: (self.base_power + self.status.strength).saturating_sub(self.status.weakness),
            health: self.max_hp().saturating_sub(self.wounds),
        }
    }

    pub fn max_hp(self) -> u16 {
        (self.base_health + self.status.vitality).saturating_sub(self.status.decay)
    }

    pub fn alive(self) -> bool {
        self.stats().health > 0
    }

    fn hit(&mut self, damage: u16) -> u16 {
        let absorbed = self.status.shield.min(damage);
        self.status.shield -= absorbed;
        self.wounds += damage - absorbed;
        damage - absorbed
    }
}

/// Dynamic battle board preserving stable `Slot(side, id)` indices while allowing
/// combat summons to insert ahead of living or dying targets in `order[side]`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Board {
    pub units: [Vec<State>; 2],
    pub order: [Vec<usize>; 2],
    pub summons_created: usize,
}

impl Board {
    pub fn living(&self, side: usize) -> impl Iterator<Item = Slot> + '_ {
        self.order[side]
            .iter()
            .copied()
            .filter(move |&id| self.units[side].get(id).is_some_and(|u| u.alive()))
            .map(move |id| Slot(side, id))
    }

    pub fn is_alive(&self, Slot(side, id): Slot) -> bool {
        self.units[side].get(id).is_some_and(|u| u.alive())
    }

    pub fn state(&self, Slot(side, id): Slot) -> Option<State> {
        self.units[side].get(id).copied()
    }

    /// Map each `id` in `0..self.units[side].len()` to its current living front-to-back rank.
    pub fn living_ranks(&self, side: usize) -> Vec<Option<usize>> {
        let mut out = vec![None; self.units[side].len()];
        let mut rank = 0;
        for &id in &self.order[side] {
            if self.units[side].get(id).is_some_and(|u| u.alive()) {
                out[id] = Some(rank);
                rank += 1;
            }
        }
        out
    }
}

impl Index<usize> for Board {
    type Output = Vec<State>;

    fn index(&self, side: usize) -> &Self::Output {
        &self.units[side]
    }
}

impl IndexMut<usize> for Board {
    fn index_mut(&mut self, side: usize) -> &mut Self::Output {
        &mut self.units[side]
    }
}

/// Metadata for a unit summoned during a reaction wave.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SummonedUnit {
    pub slot: Slot,
    pub unit: duel::Unit,
    pub summoner: Slot,
    pub at_target: Slot,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wave {
    pub reactions: Vec<Reaction>,
    pub after: Board,
    pub shared_kill: bool,
    pub summoned: Vec<SummonedUnit>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Round {
    pub front: [usize; 2],
    pub outcome: duel::Outcome,
    pub before: Board,
    pub struck: Board,
    pub waves: Vec<Wave>,
    pub stalled: bool,
}

impl Round {
    /// Actual wounds after Shield and Expose, independent of max-HP changes.
    pub fn wave_damage(&self, wave: usize, Slot(side, index): Slot) -> u16 {
        let before = if wave == 0 {
            &self.struck
        } else {
            &self.waves[wave - 1].after
        };
        let prev = before[side].get(index).map_or(0, |u| u.wounds);
        self.waves[wave].after[side]
            .get(index)
            .map_or(0, |u| u.wounds.saturating_sub(prev))
    }

    pub fn after(&self) -> &Board {
        self.waves.last().map_or(&self.struck, |wave| &wave.after)
    }
}

#[derive(Clone, Copy, Debug)]
struct Fall {
    fallen: Slot,
    killer: Option<Slot>,
}

#[derive(Clone, Copy, Debug)]
struct DamageEvent {
    attacker: Slot,
    victim: Slot,
}

#[derive(Clone, Copy, Debug)]
struct StatusEvent {
    source: Slot,
    recipient: Slot,
}

#[derive(Clone, Copy, Debug)]
struct SummonEvent {
    summoner: Slot,
    summoned: Slot,
}

#[derive(Clone, Debug, Default)]
struct WaveEvents {
    strike: Option<[usize; 2]>,
    falls: Vec<Fall>,
    damages: Vec<DamageEvent>,
    statuses: Vec<StatusEvent>,
    summons: Vec<SummonEvent>,
}

impl WaveEvents {
    fn has_any(&self) -> bool {
        self.strike.is_some()
            || !self.falls.is_empty()
            || !self.damages.is_empty()
            || !self.statuses.is_empty()
            || !self.summons.is_empty()
    }
}

fn initial_state(teams: &duel::Teams, counts: [usize; 2]) -> (Board, duel::Teams) {
    assert!(
        counts
            .iter()
            .enumerate()
            .all(|(s, &n)| n >= 1 && n <= teams[s].len()),
        "counts {counts:?} out of bounds for team lengths [{}, {}]",
        teams[0].len(),
        teams[1].len()
    );
    let roster: duel::Teams = std::array::from_fn(|s| teams[s][..counts[s]].to_vec());
    let units: [Vec<State>; 2] = std::array::from_fn(|s| {
        roster[s]
            .iter()
            .map(|u| State::from_stats(u.stats))
            .collect()
    });
    let order: [Vec<usize>; 2] = std::array::from_fn(|s| (0..counts[s]).collect());
    (
        Board {
            units,
            order,
            summons_created: 0,
        },
        roster,
    )
}

fn resolve_target(
    board: &Board,
    side: usize,
    owner: Slot,
    target: Target,
    subject: Slot,
    caster: Option<Slot>,
    choose: &mut impl FnMut(usize) -> usize,
) -> Vec<Slot> {
    let enemy = 1 - side;
    match target {
        Target::Owner => vec![owner],
        Target::TriggerTarget => vec![subject],
        Target::Caster => caster.into_iter().collect(),
        Target::FrontAlly => board.living(side).next().into_iter().collect(),
        Target::FrontEnemy => board.living(enemy).next().into_iter().collect(),
        Target::RandomEnemy => {
            let count = board.living(enemy).count();
            if count == 0 {
                return Vec::new();
            }
            let pick = choose(count);
            assert!(pick < count);
            board.living(enemy).nth(pick).into_iter().collect()
        }
    }
}

// Simultaneous wave collection: every unit sees the exact same starting board snapshot
// (`board`) before any reaction in this wave applies. Duplicates stack freely (`games#106`),
// combined effects keep their exact values (`games#123`), and incompatible pairs stay legal
// no-ops when no valid target exists (`games#105`).
fn collect(
    roster: &duel::Teams,
    board: &Board,
    events: &WaveEvents,
    choose: &mut impl FnMut(usize, usize) -> usize,
) -> Vec<Reaction> {
    let mut reactions = Vec::new();
    for (side, team) in roster.iter().enumerate() {
        let enemy = 1 - side;
        for (index, unit) in team.iter().enumerate() {
            let Some(ability) = unit.hero.as_ref() else {
                continue;
            };
            if ability.triggers.is_empty()
                || ability.targets.is_empty()
                || ability.effects.is_empty()
            {
                continue;
            }
            let owner = Slot(side, index);
            let alive = board.is_alive(owner);

            let mut fire = |subject: Slot, caster: Option<Slot>| {
                for &target_sel in &ability.targets {
                    let mut side_choose = |count: usize| choose(side, count);
                    let resolved = resolve_target(
                        board,
                        side,
                        owner,
                        target_sel,
                        subject,
                        caster,
                        &mut side_choose,
                    );
                    for &effect in &ability.effects {
                        for &target in &resolved {
                            if effect.allows_dead_target() || board.is_alive(target) {
                                reactions.push(Reaction {
                                    owner,
                                    target,
                                    effect,
                                });
                            }
                        }
                    }
                }
            };

            for &trigger in &ability.triggers {
                match trigger {
                    Trigger::AfterStrike => {
                        if let Some(front) = events.strike
                            && alive
                            && front[side] == index
                        {
                            fire(Slot(enemy, front[enemy]), Some(owner));
                        }
                    }
                    Trigger::Death => {
                        for fall in &events.falls {
                            if fall.fallen == owner {
                                fire(fall.fallen, fall.killer);
                            }
                        }
                    }
                    Trigger::AllyDeath => {
                        if alive {
                            for fall in &events.falls {
                                if fall.fallen.0 == side && fall.fallen != owner {
                                    fire(fall.fallen, fall.killer);
                                }
                            }
                        }
                    }
                    Trigger::EnemyDeath => {
                        if alive {
                            for fall in &events.falls {
                                if fall.fallen.0 == enemy {
                                    fire(fall.fallen, fall.killer);
                                }
                            }
                        }
                    }
                    Trigger::AllySummon => {
                        if alive {
                            for sum in &events.summons {
                                if sum.summoned.0 == side && sum.summoned != owner {
                                    fire(sum.summoned, Some(sum.summoner));
                                }
                            }
                        }
                    }
                    Trigger::EnemySummon => {
                        if alive {
                            for sum in &events.summons {
                                if sum.summoned.0 == enemy {
                                    fire(sum.summoned, Some(sum.summoner));
                                }
                            }
                        }
                    }
                    Trigger::DamageReceived => {
                        if alive {
                            for dmg in &events.damages {
                                if dmg.victim == owner {
                                    fire(dmg.victim, Some(dmg.attacker));
                                }
                            }
                        }
                    }
                    Trigger::DamageDealt => {
                        if alive {
                            for dmg in &events.damages {
                                if dmg.attacker == owner {
                                    fire(dmg.victim, Some(owner));
                                }
                            }
                        }
                    }
                    Trigger::StatusReceived => {
                        if alive {
                            for st in &events.statuses {
                                if st.recipient == owner {
                                    fire(st.recipient, Some(st.source));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    reactions
}

fn contact(board: &mut Board, front: [usize; 2]) -> ([u16; 2], WaveEvents) {
    let power = [0, 1].map(|s| board[s][front[s]].stats().power);
    let mut events = WaveEvents {
        strike: Some(front),
        ..WaveEvents::default()
    };
    let damage = [0, 1].map(|s| {
        let unit = &mut board[s][front[s]];
        let wounds = unit.hit(power[1 - s] + unit.status.expose);
        if wounds > 0 {
            events.damages.push(DamageEvent {
                attacker: Slot(1 - s, front[1 - s]),
                victim: Slot(s, front[s]),
            });
        }
        if !unit.alive() {
            events.falls.push(Fall {
                fallen: Slot(s, front[s]),
                killer: Some(Slot(1 - s, front[1 - s])),
            });
        }
        wounds
    });
    (damage, events)
}

// Fold the wave by recipient so resolution is completely independent of reaction order.
// Damage uses old Expose and Shield. Amnesia removes existing charges only.
// Additions, wounds, and summons settle together.
fn apply(
    board: &mut Board,
    roster: &mut duel::Teams,
    reactions: &[Reaction],
) -> (WaveEvents, Vec<SummonedUnit>) {
    let mut next_events = WaveEvents::default();
    let mut summoned = Vec::new();

    // Phase A: apply all non-summon effects simultaneously to living recipients.
    for side in 0..2 {
        let count = board.units[side].len();
        for index in 0..count {
            if !board.units[side][index].alive() {
                continue;
            }
            let target = Slot(side, index);
            let mut add = Status::default();
            let mut damage = 0u16;
            let mut strip = 0u16;
            let mut kill_sources = Vec::new();
            let mut damage_sources = Vec::new();
            let mut status_sources = Vec::new();

            let unit_expose = board.units[side][index].status.expose;
            for reaction in reactions.iter().filter(|r| r.target == target) {
                match reaction.effect {
                    Effect::Strength(n) => {
                        add.strength += n;
                        if n > 0 {
                            status_sources.push(reaction.owner);
                        }
                    }
                    Effect::Weakness(n) => {
                        add.weakness += n;
                        if n > 0 {
                            status_sources.push(reaction.owner);
                        }
                    }
                    Effect::Vitality(n) => {
                        add.vitality += n;
                        if n > 0 {
                            status_sources.push(reaction.owner);
                        }
                    }
                    Effect::Decay(n) => {
                        add.decay += n;
                        if n > 0 {
                            status_sources.push(reaction.owner);
                        }
                    }
                    Effect::Shield(n) => {
                        add.shield += n;
                        if n > 0 {
                            status_sources.push(reaction.owner);
                        }
                    }
                    Effect::Expose(n) => {
                        add.expose += n;
                        if n > 0 {
                            status_sources.push(reaction.owner);
                        }
                    }
                    Effect::Amnesia(n) => strip += n,
                    Effect::MagicMissile(n) => {
                        damage += n + unit_expose;
                        if n + unit_expose > 0 {
                            damage_sources.push(reaction.owner);
                        }
                    }
                    Effect::Summon { .. } => {}
                }
                if matches!(
                    reaction.effect,
                    Effect::MagicMissile(_) | Effect::Decay(_) | Effect::Amnesia(_)
                ) {
                    kill_sources.push(reaction.owner);
                }
            }

            let unit = &mut board.units[side][index];
            let wounds = unit.hit(damage);
            let old = unit.status;
            unit.status = Status {
                strength: old.strength.saturating_sub(strip) + add.strength,
                weakness: old.weakness.saturating_sub(strip) + add.weakness,
                vitality: old.vitality.saturating_sub(strip) + add.vitality,
                decay: old.decay.saturating_sub(strip) + add.decay,
                shield: old.shield.saturating_sub(strip) + add.shield,
                expose: old.expose.saturating_sub(strip) + add.expose,
            };

            if wounds > 0 {
                for attacker in damage_sources {
                    next_events.damages.push(DamageEvent {
                        attacker,
                        victim: target,
                    });
                }
            }
            for source in status_sources {
                next_events.statuses.push(StatusEvent {
                    source,
                    recipient: target,
                });
            }

            if !unit.alive() {
                // No positional tie-breaker for shared kills.
                let killer = kill_sources
                    .first()
                    .copied()
                    .filter(|s| kill_sources.iter().all(|x| x == s));
                next_events.falls.push(Fall {
                    fallen: target,
                    killer,
                });
            }
        }
    }

    // Phase B: apply combat summons (order-independent by canonical target/owner sort).
    // Each target gets its summon immediately in front of it on its own side;
    // a dying target leaves its position to the summon (`DESIGN.md` Summons).
    let mut summon_reactions: Vec<Reaction> = reactions
        .iter()
        .copied()
        .filter(|r| matches!(r.effect, Effect::Summon { .. }))
        .collect();
    summon_reactions.sort_by_key(|r| (r.target.0, r.target.1, r.owner.0, r.owner.1));

    for reaction in summon_reactions {
        if board.summons_created >= SUMMON_LIMIT {
            break;
        }
        let Effect::Summon { power, health } = reaction.effect else {
            continue;
        };
        if health == 0 {
            continue;
        }
        let Slot(side, target_id) = reaction.target;
        let Some(insert_pos) = board.order[side].iter().position(|&id| id == target_id) else {
            continue;
        };

        let new_id = board.units[side].len();
        let stats = Creature { power, health };
        let token = duel::Unit::from_fused(
            new_id,
            FusedUnit::custom("Summon", stats, Vec::new(), Vec::new(), Vec::new()),
        );
        board.units[side].push(State::from_stats(stats));
        board.order[side].insert(insert_pos, new_id);
        board.summons_created += 1;
        roster[side].push(token.clone());

        let new_slot = Slot(side, new_id);
        next_events.summons.push(SummonEvent {
            summoner: reaction.owner,
            summoned: new_slot,
        });
        summoned.push(SummonedUnit {
            slot: new_slot,
            unit: token,
            summoner: reaction.owner,
            at_target: reaction.target,
        });
    }

    (next_events, summoned)
}

/// Keep the standalone opening probe on the exact same path as full battles.
pub fn opening_wave(
    teams: [&[&Hero]; 2],
    mut choose: impl FnMut(usize) -> usize,
) -> (Pair, Vec<Reaction>) {
    let setup: duel::Teams = teams.map(|heroes| {
        heroes
            .iter()
            .enumerate()
            .map(|(art, h)| duel::Unit::from_hero(art, h))
            .collect()
    });
    let (mut board, roster) = initial_state(&setup, teams.map(|t| t.len()));
    let (_, events) = contact(&mut board, [0, 0]);
    (
        [board[0][0].stats(), board[1][0].stats()],
        collect(&roster, &board, &events, &mut |_, count| choose(count)),
    )
}

/// Convenience simulation entry point where each `Vec<Unit>` length is the side's starting count.
pub fn simulate_lineups(teams: &duel::Teams, seed: u32) -> Vec<Round> {
    simulate(teams, [teams[0].len(), teams[1].len()], seed)
}

/// Paired-seat simulation entry point with independent per-side RNG streams so swapping
/// `([A, B], [s0, s1])` with `([B, A], [s1, s0])` tests exact 0% seat-swap symmetry even
/// when both sides resolve `Target::RandomEnemy` in the same wave.
pub fn simulate_lineups_with_side_seeds(teams: &duel::Teams, seeds: [u32; 2]) -> Vec<Round> {
    simulate_with_side_seeds(teams, [teams[0].len(), teams[1].len()], seeds)
}

/// Produce an immutable playback record using independent per-side RNG streams.
pub fn simulate_with_side_seeds(
    teams: &duel::Teams,
    counts: [usize; 2],
    mut seeds: [u32; 2],
) -> Vec<Round> {
    simulate_with_chooser(teams, counts, move |side, count| {
        seeds[side] = seeds[side].wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(seeds[side]) * count as u64) >> 32) as usize
    })
}

/// Produce an immutable playback record. Only active slots enter `board`; combat summons
/// append new stable slot IDs while inserting in front of their target in `board.order`.
pub fn simulate(teams: &duel::Teams, counts: [usize; 2], mut seed: u32) -> Vec<Round> {
    simulate_with_chooser(teams, counts, move |_side, count| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(seed) * count as u64) >> 32) as usize
    })
}

fn simulate_with_chooser(
    teams: &duel::Teams,
    counts: [usize; 2],
    mut choose: impl FnMut(usize, usize) -> usize,
) -> Vec<Round> {
    let (mut board, mut roster) = initial_state(teams, counts);
    let mut rounds = Vec::new();
    while let [Some(left), Some(right)] = [0, 1].map(|s| board.living(s).next()) {
        let front = [left.1, right.1];
        let pair = |b: &Board| [0, 1].map(|s| b[s][front[s]].stats());
        let before = board.clone();
        let (damage, mut events) = contact(&mut board, front);
        let struck = board.clone();
        let mut waves = Vec::new();
        while events.has_any() && waves.len() < MAX_WAVES_PER_ROUND {
            let reactions = collect(&roster, &board, &events, &mut choose);
            if reactions.is_empty() {
                break;
            }
            let (next_events, summoned) = apply(&mut board, &mut roster, &reactions);
            let shared_kill = next_events.falls.iter().any(|f| f.killer.is_none());
            waves.push(Wave {
                reactions,
                after: board.clone(),
                shared_kill,
                summoned,
            });
            events = next_events;
        }
        let after = pair(&board);
        let fell = after.map(|u| u.health == 0);
        let stepped_up = [0, 1].map(|s| fell[s] && board.living(s).next().is_some());
        let outcome = duel::Outcome {
            before: pair(&before),
            after,
            damage,
            fell,
            stepped_up,
        };
        // Sandbox guard only. Don't award a victory or introduce fatigue.
        let ongoing = [0, 1].into_iter().all(|s| !fell[s] || stepped_up[s]);
        let stalled = ongoing && (board == before || rounds.len() >= 255);
        rounds.push(Round {
            front,
            outcome,
            before,
            struck,
            waves,
            stalled,
        });
        if stalled {
            break;
        }
    }
    rounds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fusion::FusionPick;

    fn h(name: &str) -> &'static Hero {
        hero(name)
    }

    fn reactions(teams: [&[&Hero]; 2]) -> Vec<(Slot, Slot, Effect)> {
        opening_wave(teams, |_| 0)
            .1
            .into_iter()
            .map(|r| (r.owner, r.target, r.effect))
            .collect()
    }

    fn lineup(rows: [&[&Hero]; 2]) -> duel::Teams {
        rows.map(|heroes| {
            heroes
                .iter()
                .enumerate()
                .map(|(art, h)| duel::Unit::from_hero(art, h))
                .collect()
        })
    }

    #[test]
    fn heroes_json_loads_validates_and_supports_overrides() {
        let pool = HeroPool::default_pool();
        assert_eq!(pool.heroes().len(), 9);
        assert_eq!(pool.by_tier(1).count(), 9);
        for name in [
            "Fighter",
            "Prepper",
            "Syren",
            "Sensor",
            "Hypnotist",
            "Rot",
            "Caster",
            "Apostate",
            "Cursed",
        ] {
            let hero = pool.get(name).expect("hero present");
            assert_eq!(hero.tier, 1);
            assert!((5..=7).contains(&(hero.stats.power + hero.stats.health)));
        }

        // Round-trip JSON
        let round = HeroPool::from_json(&pool.to_pretty_json()).unwrap();
        assert_eq!(&round, pool);

        // Stat overrides
        let tuned = pool
            .with_stat_overrides(&[("Fighter".into(), Creature { power: 3, health: 4 })])
            .unwrap();
        assert_eq!(
            tuned.get("Fighter").unwrap().stats,
            Creature { power: 3, health: 4 }
        );
        assert!(
            pool.with_stat_overrides(&[("Fighter".into(), Creature { power: 1, health: 0 })])
                .is_err()
        );
        assert!(
            pool.with_stat_overrides(&[("Ghost".into(), Creature { power: 1, health: 1 })])
                .is_err()
        );

        // Validation rejects bad data
        assert!(HeroPool::from_json(r#"{"version":2,"heroes":[]}"#).is_err());
        assert!(HeroPool::from_json(r#"{"version":1,"heroes":[]}"#).is_err());
        assert!(
            HeroPool::from_json(
                r#"{"version":1,"heroes":[{"name":"A","tier":6,"house":"W","power":1,"health":1,"trigger":"Death","target":"Owner","effect":{"Strength":1}}]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn both_strikers_use_the_initial_snapshot() {
        let (after, wave) = opening_wave([&[h("Fighter")], &[h("Sensor")]], |_| 0);
        assert_eq!(after.map(|s| s.health), [3, 2]);
        assert_eq!(
            wave,
            [
                Reaction {
                    owner: Slot(0, 0),
                    target: Slot(0, 0),
                    effect: Effect::Strength(1)
                },
                Reaction {
                    owner: Slot(1, 0),
                    target: Slot(0, 0),
                    effect: Effect::Expose(1)
                },
            ]
        );
    }

    #[test]
    fn killer_stays_the_same_for_death_and_ally_death() {
        assert_eq!(
            reactions([&[h("Cursed"), h("Caster")], &[h("Hypnotist"), h("Prepper")]]),
            [
                (Slot(0, 0), Slot(1, 0), Effect::Weakness(2)),
                (Slot(0, 1), Slot(1, 0), Effect::MagicMissile(2)),
                (Slot(1, 1), Slot(1, 1), Effect::Vitality(1)),
            ]
        );
    }

    #[test]
    fn double_knockout_skips_fallen_fronts_without_redirecting_caster() {
        assert_eq!(
            reactions([
                &[h("Sensor"), h("Apostate"), h("Syren")],
                &[h("Caster"), h("Caster"), h("Prepper")]
            ]),
            [
                (Slot(0, 1), Slot(0, 1), Effect::Shield(1)),
                (Slot(0, 2), Slot(1, 1), Effect::Weakness(1)),
                (Slot(1, 2), Slot(1, 2), Effect::Vitality(1)),
            ]
        );
    }

    #[test]
    fn random_enemy_skips_dead_and_accepts_a_replay_choice() {
        let (_, wave) = opening_wave(
            [
                &[h("Rot")],
                &[h("Caster"), h("Syren"), h("Fighter"), h("Apostate")],
            ],
            |count| {
                assert_eq!(count, 3);
                1
            },
        );
        assert_eq!(
            wave[0],
            Reaction {
                owner: Slot(0, 0),
                target: Slot(1, 2),
                effect: Effect::Decay(1)
            }
        );
        assert!(
            opening_wave([&[h("Rot")], &[h("Caster")]], |_| panic!("empty pool"))
                .1
                .is_empty()
        );
    }

    #[test]
    fn all_openings_mirror_and_only_survivors_get_after_strike() {
        for a in roster() {
            assert!((5..=7).contains(&(a.stats.power + a.stats.health)));
            for b in roster() {
                let (after, wave) = opening_wave([&[a], &[b]], |_| 0);
                let (mut reversed, mut other) = opening_wave([&[b], &[a]], |_| 0);
                reversed.reverse();
                assert_eq!(after, reversed);
                other.reverse();
                for reaction in &mut other {
                    reaction.owner.0 = 1 - reaction.owner.0;
                    reaction.target.0 = 1 - reaction.target.0;
                }
                assert_eq!(wave, other);
                for reaction in wave {
                    assert!(after[reaction.target.0].health > 0);
                    if [a, b][reaction.owner.0].trigger == Trigger::AfterStrike {
                        assert!(after[reaction.owner.0].health > 0);
                    }
                }
            }
        }
    }

    #[test]
    fn missile_death_creates_a_new_wave_before_any_promotion() {
        let teams = lineup([
            &[h("Cursed"), h("Caster"), h("Prepper")],
            &[h("Hypnotist"), h("Caster"), h("Prepper")],
        ]);
        let rounds = simulate(&teams, [3, 3], 0);
        let first = &rounds[0];
        assert_eq!(first.struck[1][0].stats().health, 2);
        assert_eq!(first.waves.len(), 3);
        assert_eq!(first.waves[0].after[1][0].stats().health, 0);
        assert_eq!(first.waves[1].after[0][1].stats().health, 0);
        assert_eq!(first.after()[1][2].stats().health, 4);
        assert_eq!(first.after()[0][2].stats().health, 3);
        assert_eq!(rounds[1].front, [2, 1]);
        assert_eq!(rounds[1].before, *first.after());
    }

    #[test]
    fn old_charges_and_simultaneous_changes_are_order_independent() {
        let (mut board, mut roster_a) = initial_state(&duel::opening(), [1, 1]);
        board[0][0].status = Status {
            strength: 2,
            weakness: 1,
            shield: 1,
            expose: 1,
            ..Status::default()
        };
        board[0][0].wounds = 2;
        let mut other = board.clone();
        let mut roster_b = roster_a.clone();
        let mut wave = [
            Effect::Amnesia(1),
            Effect::MagicMissile(2),
            Effect::Shield(2),
            Effect::Vitality(2),
            Effect::Strength(1),
        ]
        .map(|effect| Reaction {
            owner: Slot(1, 0),
            target: Slot(0, 0),
            effect,
        });
        assert!(apply(&mut board, &mut roster_a, &wave).0.falls.is_empty());
        wave.reverse();
        assert!(apply(&mut other, &mut roster_b, &wave).0.falls.is_empty());
        assert_eq!(board, other);
        assert_eq!(
            board[0][0].stats(),
            Creature {
                power: 5,
                health: 1
            }
        );
        assert_eq!(board[0][0].status.shield, 2);
        assert_eq!(board[0][0].status.expose, 0);
        wave[0].effect = Effect::Decay(1);
        assert_eq!(apply(&mut board, &mut roster_a, &wave[..1]).0.falls.len(), 1);
        assert_eq!(board[0][0].status.shield, 2);
    }

    #[test]
    fn rot_can_kill_a_reserve_and_replay_the_same_pick() {
        let teams = lineup([&[h("Rot")], &[h("Fighter"), h("Caster"), h("Apostate")]]);
        let rounds = simulate(&teams, [1, 3], 512);
        assert_eq!(rounds, simulate(&teams, [1, 3], 512));
        assert_ne!(rounds, simulate(&teams, [1, 3], 0));
        assert_eq!(rounds[0].waves[0].after[1][1].stats().health, 0);
        assert_eq!(rounds[0].waves[1].after[1][0].status.shield, 1);
        assert_eq!(rounds[1].outcome.damage, [3, 0]);
        assert_eq!(rounds[1].after()[1][1].stats().health, 0);
    }

    #[test]
    fn shared_kill_never_picks_a_caster_by_lineup_order() {
        let teams = lineup([
            &[h("Cursed"), h("Caster"), h("Caster")],
            &[h("Hypnotist"), h("Caster")],
        ]);
        let rounds = simulate(&teams, [3, 2], 0);
        assert!(rounds[0].waves[0].shared_kill);
        assert_eq!(rounds[0].waves.len(), 1);
        assert_eq!(rounds[1].front, [1, 1]);
    }

    #[test]
    fn zero_power_standoff_stops_without_a_winner() {
        let mut teams = lineup([&[h("Caster"), h("Syren")], &[h("Caster"), h("Syren")]]);
        for row in &mut teams {
            row[1].stats.power = 1;
        }
        let rounds = simulate(&teams, [2, 2], 0);
        assert_eq!(rounds.len(), 2);
        assert!(rounds[1].stalled);
        assert_eq!(rounds[1].outcome.fell, [false, false]);
    }

    #[test]
    fn all_two_by_two_battles_are_continuous_and_terminate() {
        for a in roster() {
            for b in roster() {
                for c in roster() {
                    for d in roster() {
                        let teams = lineup([&[a, b], &[c, d]]);
                        let rounds = simulate(&teams, [2, 2], 0);
                        for pair in rounds.windows(2) {
                            assert_eq!(pair[0].after(), &pair[1].before);
                        }
                        let last = rounds.last().unwrap();
                        assert!(
                            last.stalled
                                || (0..2).any(|s| last.after().living(s).next().is_none())
                        );
                    }
                }
            }
        }
    }

    // --- DESIGN.md Fusion rules (games#102, #105, #106, #110, #123) ---

    #[test]
    fn fusion_combiner_has_exact_six_choices_max_stats_and_xp_hooks() {
        let mut syren = h("Syren").to_fused();
        let mut cursed = h("Cursed").to_fused();
        assert!(!FusedUnit::can_fuse(&syren, &cursed));
        assert!(FusedUnit::fuse_checked(&syren, &cursed, FusionChoice::ALL[0]).is_err());

        // Level both to lvl 2 via 2024 XP hooks
        syren.add_xp(1);
        cursed.add_xp(1);
        assert_eq!(syren.lvl, 2);
        assert_eq!(cursed.lvl, 2);
        assert!(FusedUnit::can_fuse(&syren, &cursed));

        // 2024 invalid choices rejected
        assert!(FusionChoice::from_i8(-1, -1, 1).is_err());
        assert!(FusionChoice::from_i8(0, 0, 0).is_err());
        assert!(FusionChoice::from_i8(-1, 1, 1).is_err());
        assert_eq!(FusionChoice::ALL.len(), 6);

        let opts = FusedUnit::fusion_options(&h("Syren").to_fused(), &h("Cursed").to_fused());
        assert_eq!(opts.len(), 6);
        for opt in &opts {
            assert_eq!(opt.unit.name(), "Syren+Cursed");
            assert_eq!(opt.unit.pwr, 3); // max(3, 2)
            assert_eq!(opt.unit.hp, 3); // max(3, 3)
            let (t, g, e) = opt.choice.as_i8();
            assert_eq!(t + g + e, 0);
            assert!(t != g && g != e && t != e);
        }

        // Checked fusion succeeds at lvl 2 and carries excess XP
        let fused = FusedUnit::fuse_checked(&syren, &cursed, FusionChoice::ALL[2]).unwrap();
        assert_eq!(fused.bases, ["Syren", "Cursed"]);
        assert_eq!(fused.pwr, 4); // max(4, 3)
        assert_eq!(fused.hp, 4); // max(4, 4)
        assert_eq!(fused.lvl, 2);
        assert!(!fused.fusible()); // lvl 2 <= 2 bases until leveled to 3
    }

    #[test]
    fn fusion_effect_source_preserves_values_and_double_targets_apply_twice() {
        // DESIGN.md games#123: Syren + Cursed, combine targets, Syren trigger (AllyDeath), Cursed effect (Weakness 2).
        let choice = FusionChoice::new(
            FusionPick::ParentA,
            FusionPick::Combine,
            FusionPick::ParentB,
        )
        .unwrap();
        let syren_cursed = HeroPool::default_pool()
            .fuse("Syren", "Cursed", choice)
            .unwrap();
        assert_eq!(syren_cursed.triggers, [Trigger::AllyDeath]);
        assert_eq!(syren_cursed.targets, [Target::FrontEnemy, Target::Caster]);
        assert_eq!(syren_cursed.effects, [Effect::Weakness(2)]);

        // When surviving front enemy (Fighter 2/5, boosted to 4/5) kills our front Cursed (2/3),
        // BOTH FrontEnemy and Caster select it, applying Cursed's Weakness 2 TWICE (-4 power)
        // on top of Cursed's own Death Weakness 2 = 6 total Weakness!
        let mut right_fighter = duel::Unit::from_hero(0, h("Fighter"));
        right_fighter.stats = Creature {
            power: 4,
            health: 5,
        };
        let teams = [
            vec![
                duel::Unit::from_hero(0, h("Cursed")),
                duel::Unit::from_fused(1, syren_cursed),
            ],
            vec![right_fighter],
        ];
        let rounds = simulate_lineups(&teams, 0);
        let w0 = &rounds[0].waves[0];
        let from_fused: Vec<_> = w0
            .reactions
            .iter()
            .filter(|r| r.owner == Slot(0, 1))
            .collect();
        assert_eq!(from_fused.len(), 2);
        assert!(from_fused
            .iter()
            .all(|r| r.target == Slot(1, 0) && r.effect == Effect::Weakness(2)));
        assert_eq!(w0.after[1][0].status.weakness, 6);

        // Combining effects preserves BOTH Syren's Weakness(1) and Cursed's Weakness(2)!
        let combine_eff = FusionChoice::new(
            FusionPick::ParentA,
            FusionPick::ParentB,
            FusionPick::Combine,
        )
        .unwrap();
        let dual_weak = HeroPool::default_pool()
            .fuse("Syren", "Cursed", combine_eff)
            .unwrap();
        assert_eq!(dual_weak.effects, [Effect::Weakness(1), Effect::Weakness(2)]);
    }

    #[test]
    fn duplicate_components_stack_freely_coach_and_custodian() {
        // DESIGN.md games#106: Coach and Custodian both react to AllySummon targeting TriggerTarget.
        let coach = FusedUnit::custom(
            "Coach",
            Creature {
                power: 2,
                health: 3,
            },
            vec![Trigger::AllySummon],
            vec![Target::TriggerTarget],
            vec![Effect::Strength(1)],
        );
        let custodian = FusedUnit::custom(
            "Custodian",
            Creature {
                power: 2,
                health: 4,
            },
            vec![Trigger::AllySummon],
            vec![Target::TriggerTarget],
            vec![Effect::Shield(1)],
        );
        // 1) Combine triggers -> [AllySummon, AllySummon], Target=Coach, Effect=Coach (Strength 1)
        let dup_trig = FusedUnit::fuse_unrestricted(
            &coach,
            &custodian,
            FusionChoice::new(
                FusionPick::Combine,
                FusionPick::ParentA,
                FusionPick::ParentB,
            )
            .unwrap(),
        );
        // ParentB effect is Shield(1); swap to take Strength(1):
        let dup_trig_str = FusedUnit::fuse_unrestricted(
            &coach,
            &custodian,
            FusionChoice::new(
                FusionPick::Combine,
                FusionPick::ParentB,
                FusionPick::ParentA,
            )
            .unwrap(),
        );
        assert_eq!(dup_trig.triggers, [Trigger::AllySummon, Trigger::AllySummon]);
        assert_eq!(
            dup_trig_str.triggers,
            [Trigger::AllySummon, Trigger::AllySummon]
        );
        assert_eq!(dup_trig_str.effects, [Effect::Strength(1)]);

        // 2) Combine targets -> [TriggerTarget, TriggerTarget]
        let dup_tgt_str = FusedUnit::fuse_unrestricted(
            &coach,
            &custodian,
            FusionChoice::new(
                FusionPick::ParentB,
                FusionPick::Combine,
                FusionPick::ParentA,
            )
            .unwrap(),
        );
        assert_eq!(
            dup_tgt_str.targets,
            [Target::TriggerTarget, Target::TriggerTarget]
        );

        // 3) Combine effects -> [Strength(1), Shield(1)]
        let both_eff = FusedUnit::fuse_unrestricted(
            &coach,
            &custodian,
            FusionChoice::new(
                FusionPick::ParentA,
                FusionPick::ParentB,
                FusionPick::Combine,
            )
            .unwrap(),
        );
        assert_eq!(both_eff.effects, [Effect::Strength(1), Effect::Shield(1)]);

        // Test all three in real combat triggered by an ally summon!
        let summoner = FusedUnit::custom(
            "Caller",
            Creature {
                power: 1,
                health: 5,
            },
            vec![Trigger::AfterStrike],
            vec![Target::Owner],
            vec![Effect::Summon {
                power: 1,
                health: 2,
            }],
        );
        for (fused, expected_str, expected_shd, expected_reactions) in [
            (dup_trig_str, 2, 0, 2),
            (dup_tgt_str, 2, 0, 2),
            (both_eff, 1, 1, 2),
        ] {
            let teams = [
                vec![
                    duel::Unit::from_fused(0, summoner.clone()),
                    duel::Unit::from_fused(1, fused),
                ],
                vec![duel::Unit::plain(0, 1, 9)],
            ];
            let rounds = simulate_lineups(&teams, 0);
            assert!(rounds[0].waves.len() >= 2);
            let w1 = &rounds[0].waves[1];
            assert_eq!(w1.reactions.len(), expected_reactions);
            let summoned_slot = rounds[0].waves[0].summoned[0].slot;
            assert_eq!(w1.after[0][summoned_slot.1].status.strength, expected_str);
            assert_eq!(w1.after[0][summoned_slot.1].status.shield, expected_shd);
        }
    }

    #[test]
    fn incompatible_pairs_stay_legal_and_preview_distinguishes_recipients() {
        // DESIGN.md games#105 & #110: combine AllyDeath + EnemySummon with Caster vs TriggerTarget.
        let caster_a = FusedUnit::custom(
            "A",
            Creature {
                power: 2,
                health: 3,
            },
            vec![Trigger::AllyDeath],
            vec![Target::Caster],
            vec![Effect::MagicMissile(2)],
        );
        let enemy_sum_b = FusedUnit::custom(
            "B",
            Creature {
                power: 2,
                health: 3,
            },
            vec![Trigger::EnemySummon],
            vec![Target::TriggerTarget],
            vec![Effect::Weakness(1)],
        );
        // Combined triggers + TriggerTarget + MagicMissile(2):
        // AllyDeath -> Fallen ally (fallen -> no-op for MagicMissile, legal!)
        // EnemySummon -> Summoned enemy (live!)
        let fused = FusedUnit::fuse_unrestricted(
            &caster_a,
            &enemy_sum_b,
            FusionChoice::new(
                FusionPick::Combine,
                FusionPick::ParentB,
                FusionPick::ParentA,
            )
            .unwrap(),
        );
        let map = fused.preview_mappings();
        assert_eq!(map.len(), 2);
        assert_eq!(map[0].trigger, Trigger::AllyDeath);
        assert_eq!(map[0].recipient, "Fallen ally");
        assert!(map[0].recipient_is_fallen);
        assert!(!map[0].has_live_effect);
        assert_eq!(map[1].trigger, Trigger::EnemySummon);
        assert_eq!(map[1].recipient, "Summoned enemy");
        assert!(!map[1].recipient_is_fallen);
        assert!(map[1].has_live_effect);

        // Same combined triggers with Caster + MagicMissile(2): both live (Killer & Summoner)!
        let with_caster = FusedUnit::custom(
            "A+B",
            Creature {
                power: 2,
                health: 3,
            },
            vec![Trigger::AllyDeath, Trigger::EnemySummon],
            vec![Target::Caster],
            vec![Effect::MagicMissile(2)],
        );
        let cmap = with_caster.preview_mappings();
        assert_eq!(cmap[0].recipient, "Killer");
        assert!(cmap[0].has_live_effect);
        assert_eq!(cmap[1].recipient, "Summoner");
        assert!(cmap[1].has_live_effect);
    }

    // --- DESIGN.md Simultaneous replacement & summon placement rules ---

    #[test]
    fn fighter_pleader_apostate_simultaneous_summon_replacement() {
        // DESIGN.md lines 307-312:
        // Fighter, Pleader and Apostate stand in that order from the front. Fighter dies.
        // In the same wave, Apostate shields Front Ally and another reaction summons at the
        // fallen ally's position via Trigger Target. Pleader gets the shield. The summon takes
        // Fighter's place and is Front Ally for the next wave. Reversing reaction order gives
        // the exact same result.
        let pleader = FusedUnit::custom(
            "Pleader",
            Creature {
                power: 2,
                health: 4,
            },
            vec![Trigger::AllyDeath],
            vec![Target::TriggerTarget],
            vec![Effect::Summon {
                power: 1,
                health: 2,
            }],
        );
        // Optional Wave-1 witness reacting to AllySummon -> FrontAlly -> Strength(1)
        // to prove the summon IS Front Ally in the very next wave!
        let witness = FusedUnit::custom(
            "Witness",
            Creature {
                power: 1,
                health: 4,
            },
            vec![Trigger::AllySummon],
            vec![Target::FrontAlly],
            vec![Effect::Strength(1)],
        );
        let killer = duel::Unit::plain(0, 6, 6); // Kills Fighter (2/5) on strike!
        let teams = [
            vec![
                duel::Unit::from_hero(0, h("Fighter")),
                duel::Unit::from_fused(1, pleader),
                duel::Unit::from_hero(2, h("Apostate")),
                duel::Unit::from_fused(3, witness),
            ],
            vec![killer],
        ];
        let rounds = simulate_lineups(&teams, 0);
        let r0 = &rounds[0];
        assert!(r0.struck[0][0].stats().health == 0, "Fighter dies on strike");
        assert_eq!(r0.waves.len(), 2, "Wave 0: Shield + Summon; Wave 1: AllySummon");

        // Wave 0: Pleader (Slot(0, 1)) gets the shield, Summon (Slot(0, 4)) replaces Fighter!
        let w0 = &r0.waves[0];
        assert_eq!(w0.after[0][1].status.shield, 1, "Pleader gets Shield");
        assert_eq!(w0.summoned.len(), 1);
        let summon_slot = w0.summoned[0].slot;
        assert_eq!(summon_slot, Slot(0, 4), "original slot IDs 0..3 preserved");
        assert_eq!(
            w0.after.living(0).collect::<Vec<_>>(),
            vec![Slot(0, 4), Slot(0, 1), Slot(0, 2), Slot(0, 3)],
            "summon took Fighter's front position"
        );

        // Wave 1: Witness targets FrontAlly -> picks the summon (Slot(0, 4)), NOT Pleader!
        let w1 = &r0.waves[1];
        assert_eq!(w1.reactions.len(), 1);
        assert_eq!(w1.reactions[0].target, Slot(0, 4));
        assert_eq!(w1.after[0][4].status.strength, 1);

        // Round 1: the summon is the new front striker on side 0!
        assert_eq!(rounds[1].front[0], 4);

        // Reversing reaction order inside `apply` produces the exact same board!
        let (mut board_a, mut roster_a) = initial_state(&teams, [4, 1]);
        let _ = contact(&mut board_a, [0, 0]);
        let mut board_b = board_a.clone();
        let mut roster_b = roster_a.clone();
        let mut rxns = w0.reactions.clone();
        let _ = apply(&mut board_a, &mut roster_a, &rxns);
        rxns.reverse();
        let _ = apply(&mut board_b, &mut roster_b, &rxns);
        assert_eq!(board_a, board_b);

        // Mirroring sides produces identical mirrored result (0% seat-swap asymmetry)!
        let mirrored = [teams[1].clone(), teams[0].clone()];
        let m_rounds = simulate_lineups(&mirrored, 0);
        assert_eq!(m_rounds[0].waves[0].after[1][1].status.shield, 1);
        assert_eq!(m_rounds[0].waves[0].summoned[0].slot, Slot(1, 4));
        assert_eq!(m_rounds[0].waves[1].reactions[0].target, Slot(1, 4));
        assert_eq!(m_rounds[1].front[1], 4);
    }

    #[test]
    fn middle_unit_death_summon_stays_in_middle_and_line_exceeds_five() {
        // DESIGN.md: middle unit in a line of three dies -> replacement stays in the middle.
        let replacer = FusedUnit::custom(
            "Replacer",
            Creature {
                power: 1,
                health: 6,
            },
            vec![Trigger::AllyDeath],
            vec![Target::TriggerTarget],
            vec![Effect::Summon {
                power: 2,
                health: 2,
            }],
        );
        let teams = [
            vec![duel::Unit::from_hero(0, h("Rot"))],
            vec![
                duel::Unit::from_hero(0, h("Fighter")),
                duel::Unit::from_hero(1, h("Caster")), // 4/1 middle unit killed by Rot (seed 512)
                duel::Unit::from_fused(2, replacer),
            ],
        ];
        let rounds = simulate_lineups(&teams, 512);
        // Rot kills middle Caster (Slot(1, 1)) in Wave 0; Replacer replaces it in Wave 1.
        assert_eq!(rounds[0].waves[0].after[1][1].stats().health, 0);
        let w1 = &rounds[0].waves[1];
        assert_eq!(w1.summoned.len(), 1);
        assert_eq!(
            w1.after.living(1).collect::<Vec<_>>(),
            vec![Slot(1, 0), Slot(1, 3), Slot(1, 2)],
            "replacement stays in the middle between Fighter and Replacer"
        );

        // Combat summons can take a 5-unit team beyond 5, capped at SUMMON_LIMIT (30).
        let spawner = FusedUnit::custom(
            "Spawner",
            Creature {
                power: 1,
                health: 40,
            },
            vec![Trigger::AfterStrike],
            vec![Target::Owner],
            vec![Effect::Summon {
                power: 0,
                health: 1,
            }],
        );
        let five_vs_one = [
            vec![
                duel::Unit::from_fused(0, spawner),
                duel::Unit::plain(1, 1, 5),
                duel::Unit::plain(2, 1, 5),
                duel::Unit::plain(3, 1, 5),
                duel::Unit::plain(4, 1, 5),
            ],
            vec![duel::Unit::plain(0, 1, 50)],
        ];
        let big = simulate_lineups(&five_vs_one, 0);
        assert_eq!(
            big[0].after().living(0).count(),
            6,
            "5-unit team grew to 6 living units via combat summon"
        );
        // Summon placed immediately in front of Self (Slot(0, 0)) protects Spawner!
        assert_eq!(big[0].after().living(0).next(), Some(Slot(0, 5)));
    }

    #[test]
    fn all_nine_contextual_triggers_fire_with_agreed_roles() {
        // 1. DamageReceived (Self / Attacker) & DamageDealt (Victim / Self) & StatusReceived (Self / Status source)
        let thorn_tank = FusedUnit::custom(
            "Tank",
            Creature {
                power: 1,
                health: 8,
            },
            vec![Trigger::DamageReceived],
            vec![Target::Caster], // Attacker
            vec![Effect::Weakness(1)],
        );
        let blood_mage = FusedUnit::custom(
            "Vamp",
            Creature {
                power: 2,
                health: 8,
            },
            vec![Trigger::DamageDealt],
            vec![Target::TriggerTarget], // Victim
            vec![Effect::Expose(1)],
        );
        let mirror_status = FusedUnit::custom(
            "Reactive",
            Creature {
                power: 1,
                health: 8,
            },
            vec![Trigger::StatusReceived],
            vec![Target::Caster], // Status source
            vec![Effect::Decay(1)],
        );

        let teams = [
            vec![duel::Unit::from_fused(0, thorn_tank)],
            vec![duel::Unit::from_fused(0, blood_mage)],
        ];
        let rounds = simulate_lineups(&teams, 0);
        // Round 0 Wave 0: Tank takes 2 dmg -> Weakens Vamp (Caster=Attacker);
        //                 Vamp deals 2 dmg -> Exposes Tank (TriggerTarget=Victim).
        let w0 = &rounds[0].waves[0];
        assert!(w0.reactions.contains(&Reaction {
            owner: Slot(0, 0),
            target: Slot(1, 0),
            effect: Effect::Weakness(1),
        }));
        assert!(w0.reactions.contains(&Reaction {
            owner: Slot(1, 0),
            target: Slot(0, 0),
            effect: Effect::Expose(1),
        }));

        // StatusReceived: Sensor exposes Reactive -> Wave 1 Reactive Decays Sensor (Status source).
        let status_teams = [
            vec![duel::Unit::from_hero(0, h("Sensor"))],
            vec![duel::Unit::from_fused(0, mirror_status)],
        ];
        let s_rounds = simulate_lineups(&status_teams, 0);
        assert_eq!(s_rounds[0].waves.len(), 2);
        assert_eq!(
            s_rounds[0].waves[1].reactions,
            vec![Reaction {
                owner: Slot(1, 0),
                target: Slot(0, 0),
                effect: Effect::Decay(1),
            }]
        );

        // EnemySummon: Gaffer shoots Summoned enemy (TriggerTarget), Ganger shoots Summoner (Caster).
        let summoner = FusedUnit::custom(
            "Summoner",
            Creature {
                power: 1,
                health: 6,
            },
            vec![Trigger::AfterStrike],
            vec![Target::Owner],
            vec![Effect::Summon {
                power: 1,
                health: 3,
            }],
        );
        let gaffer = FusedUnit::custom(
            "Gaffer",
            Creature {
                power: 1,
                health: 6,
            },
            vec![Trigger::EnemySummon],
            vec![Target::TriggerTarget],
            vec![Effect::MagicMissile(2)],
        );
        let ganger = FusedUnit::custom(
            "Ganger",
            Creature {
                power: 1,
                health: 6,
            },
            vec![Trigger::EnemySummon],
            vec![Target::Caster],
            vec![Effect::MagicMissile(1)],
        );
        let sum_teams = [
            vec![duel::Unit::from_fused(0, summoner)],
            vec![
                duel::Unit::from_fused(0, gaffer),
                duel::Unit::from_fused(1, ganger),
            ],
        ];
        let sum_rounds = simulate_lineups(&sum_teams, 0);
        let w1 = &sum_rounds[0].waves[1];
        assert!(w1.reactions.contains(&Reaction {
            owner: Slot(1, 0),
            target: Slot(0, 1), // Summoned enemy!
            effect: Effect::MagicMissile(2),
        }));
        assert!(w1.reactions.contains(&Reaction {
            owner: Slot(1, 1),
            target: Slot(0, 0), // Summoner!
            effect: Effect::MagicMissile(1),
        }));
    }

    #[test]
    fn summon_limit_caps_at_thirty() {
        // Recursive summoner: AllySummon -> Self -> Summon(0/1) hits SUMMON_LIMIT = 30 cleanly.
        let trigger_starter = FusedUnit::custom(
            "Starter",
            Creature {
                power: 1,
                health: 10,
            },
            vec![Trigger::AfterStrike],
            vec![Target::Owner],
            vec![Effect::Summon {
                power: 0,
                health: 1,
            }],
        );
        let chain_spawner = FusedUnit::custom(
            "Chain",
            Creature {
                power: 1,
                health: 10,
            },
            vec![Trigger::AllySummon],
            vec![Target::Owner],
            vec![Effect::Summon {
                power: 0,
                health: 1,
            }],
        );
        let teams = [
            vec![
                duel::Unit::from_fused(0, trigger_starter),
                duel::Unit::from_fused(1, chain_spawner),
            ],
            vec![duel::Unit::plain(0, 1, 10)],
        ];
        let rounds = simulate_lineups(&teams, 0);
        assert_eq!(rounds[0].after().summons_created, SUMMON_LIMIT);
        assert_eq!(rounds[0].after()[0].len(), 2 + SUMMON_LIMIT);
    }
}
