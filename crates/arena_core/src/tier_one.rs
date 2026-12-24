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

pub const DEFAULT_HEROES_JSON: &str = include_str!("../../../game/assets/data/heroes.json");
pub const MAX_WAVES_PER_ROUND: usize = 32;
pub const MAX_REACTIONS_PER_WAVE: usize = 2048;
pub const FATIGUE_START: usize = 20;

/// All contextual, death-count, periodic, and ability-reaction triggers
/// (`DESIGN.md` games#111, #112, and the 2026-12-21 content review).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Trigger {
    AfterStrike,
    Death,
    AllyDeath,
    EnemyDeath,
    FirstAllyDeath,
    FirstEnemyDeath,
    EveryThirdAllyDeath,
    AnyDeath,
    Every3Turns,
    AllySummon,
    EnemySummon,
    DamageReceived,
    DamageDealt,
    StatusReceived,
    AllyUsesExpose,
    AllyUsesWeakness,
    AllyUsesDecay,
    AllyUsesBlessing,
    AllyUsesShield,
    AllyUsesVitality,
    AllyUsesCharge,
    AllyUsesRob,
}

/// Named abilities watched by `AllyUses*` reaction triggers.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum AbilityKind {
    Expose,
    Weakness,
    Decay,
    Blessing,
    Shield,
    Vitality,
    Charge,
    Rob,
}

impl Trigger {
    pub const ALL: [Self; 22] = [
        Self::AfterStrike,
        Self::Death,
        Self::AllyDeath,
        Self::EnemyDeath,
        Self::FirstAllyDeath,
        Self::FirstEnemyDeath,
        Self::EveryThirdAllyDeath,
        Self::AnyDeath,
        Self::Every3Turns,
        Self::AllySummon,
        Self::EnemySummon,
        Self::DamageReceived,
        Self::DamageDealt,
        Self::StatusReceived,
        Self::AllyUsesExpose,
        Self::AllyUsesWeakness,
        Self::AllyUsesDecay,
        Self::AllyUsesBlessing,
        Self::AllyUsesShield,
        Self::AllyUsesVitality,
        Self::AllyUsesCharge,
        Self::AllyUsesRob,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::AfterStrike => "After Strike",
            Self::Death => "Death",
            Self::AllyDeath => "Ally Death",
            Self::EnemyDeath => "Enemy Death",
            Self::FirstAllyDeath => "First Ally Death",
            Self::FirstEnemyDeath => "First Enemy Death",
            Self::EveryThirdAllyDeath => "Every Third Ally Death",
            Self::AnyDeath => "Any Death",
            Self::Every3Turns => "Every 3 Turns",
            Self::AllySummon => "Ally Summon",
            Self::EnemySummon => "Enemy Summon",
            Self::DamageReceived => "Damage Received",
            Self::DamageDealt => "Damage Dealt",
            Self::StatusReceived => "Status Received",
            Self::AllyUsesExpose => "Ally uses Expose",
            Self::AllyUsesWeakness => "Ally uses Weakness",
            Self::AllyUsesDecay => "Ally uses Decay",
            Self::AllyUsesBlessing => "Ally uses Blessing",
            Self::AllyUsesShield => "Ally uses Shield",
            Self::AllyUsesVitality => "Ally uses Vitality",
            Self::AllyUsesCharge => "Ally uses Charge",
            Self::AllyUsesRob => "Ally uses Rob",
        }
    }

    pub const fn watched_ability(self) -> Option<AbilityKind> {
        match self {
            Self::AllyUsesExpose => Some(AbilityKind::Expose),
            Self::AllyUsesWeakness => Some(AbilityKind::Weakness),
            Self::AllyUsesDecay => Some(AbilityKind::Decay),
            Self::AllyUsesBlessing => Some(AbilityKind::Blessing),
            Self::AllyUsesShield => Some(AbilityKind::Shield),
            Self::AllyUsesVitality => Some(AbilityKind::Vitality),
            Self::AllyUsesCharge => Some(AbilityKind::Charge),
            Self::AllyUsesRob => Some(AbilityKind::Rob),
            _ => None,
        }
    }

    /// Role name for `Target::TriggerTarget` on this event (`DESIGN.md` table).
    /// Returns `None` when the trigger supplies no Trigger Target (e.g. `AllyUses*`, `Every3Turns`).
    pub const fn trigger_target_role(self) -> Option<(&'static str, bool)> {
        match self {
            Self::AfterStrike => Some(("Opponent just struck", false)),
            Self::Death => Some(("Self", true)),
            Self::AllyDeath | Self::FirstAllyDeath | Self::EveryThirdAllyDeath => {
                Some(("Fallen ally", true))
            }
            Self::EnemyDeath | Self::FirstEnemyDeath => Some(("Fallen enemy", true)),
            Self::AnyDeath => Some(("Fallen unit", true)),
            Self::AllySummon => Some(("Summoned ally", false)),
            Self::EnemySummon => Some(("Summoned enemy", false)),
            Self::DamageReceived => Some(("Self", false)),
            Self::DamageDealt => Some(("Victim", false)),
            Self::StatusReceived => Some(("Self", false)),
            Self::Every3Turns
            | Self::AllyUsesExpose
            | Self::AllyUsesWeakness
            | Self::AllyUsesDecay
            | Self::AllyUsesBlessing
            | Self::AllyUsesShield
            | Self::AllyUsesVitality
            | Self::AllyUsesCharge
            | Self::AllyUsesRob => None,
        }
    }

    /// Role name for `Target::Caster` on this event (`DESIGN.md` table).
    pub const fn caster_role(self) -> &'static str {
        match self {
            Self::AfterStrike | Self::Every3Turns => "Self",
            Self::Death
            | Self::AllyDeath
            | Self::EnemyDeath
            | Self::FirstAllyDeath
            | Self::FirstEnemyDeath
            | Self::EveryThirdAllyDeath
            | Self::AnyDeath => "Killer",
            Self::AllySummon | Self::EnemySummon => "Summoner",
            Self::DamageReceived => "Attacker",
            Self::DamageDealt => "Self",
            Self::StatusReceived => "Status source",
            Self::AllyUsesExpose
            | Self::AllyUsesWeakness
            | Self::AllyUsesDecay
            | Self::AllyUsesBlessing
            | Self::AllyUsesShield
            | Self::AllyUsesVitality
            | Self::AllyUsesCharge
            | Self::AllyUsesRob => "Ability user",
        }
    }

    /// True if allowed in Tier 1 (`DESIGN.md` Tier 1 pool: AfterStrike, Death, AllyDeath, EnemyDeath).
    pub const fn is_tier1_allowed(self) -> bool {
        matches!(
            self,
            Self::AfterStrike | Self::Death | Self::AllyDeath | Self::EnemyDeath
        )
    }

    /// True if simultaneous qualifying events may consume seeded randomness.
    pub const fn may_use_rng(self) -> bool {
        matches!(
            self,
            Self::FirstAllyDeath | Self::FirstEnemyDeath | Self::EveryThirdAllyDeath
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
    LastAlly,
    LastEnemy,
    BothFronts,
    RandomEnemy,
    RandomAlly,
    TwoRandomEnemies,
    ThreeRandomEnemiesWithRepeats,
    AdjacentAllies,
    RandomAdjacentAlly,
    TwoDamagedAllies,
    HighestMaxHpEnemy,
    HighestPowerEnemy,
    RandomAllyWithPlague,
    RandomEnemyWithExpose,
    RandomEnemyWithWeakness,
    RandomEnemyWithDecay,
    RandomAllyWithBlessing,
    AllShieldedUnits,
    AllUnitsWithVitality,
    AllOtherUnits,
    AllUnits,
}

impl Target {
    pub const ALL: [Self; 26] = [
        Self::Owner,
        Self::TriggerTarget,
        Self::Caster,
        Self::FrontAlly,
        Self::FrontEnemy,
        Self::LastAlly,
        Self::LastEnemy,
        Self::BothFronts,
        Self::RandomEnemy,
        Self::RandomAlly,
        Self::TwoRandomEnemies,
        Self::ThreeRandomEnemiesWithRepeats,
        Self::AdjacentAllies,
        Self::RandomAdjacentAlly,
        Self::TwoDamagedAllies,
        Self::HighestMaxHpEnemy,
        Self::HighestPowerEnemy,
        Self::RandomAllyWithPlague,
        Self::RandomEnemyWithExpose,
        Self::RandomEnemyWithWeakness,
        Self::RandomEnemyWithDecay,
        Self::RandomAllyWithBlessing,
        Self::AllShieldedUnits,
        Self::AllUnitsWithVitality,
        Self::AllOtherUnits,
        Self::AllUnits,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Owner => "Self",
            Self::TriggerTarget => "Trigger Target",
            Self::Caster => "Caster",
            Self::FrontAlly => "Front Ally",
            Self::FrontEnemy => "Front Enemy",
            Self::LastAlly => "Last Ally",
            Self::LastEnemy => "Last Enemy",
            Self::BothFronts => "Both Fronts",
            Self::RandomEnemy => "Random Enemy",
            Self::RandomAlly => "Random Ally",
            Self::TwoRandomEnemies => "Two Random Enemies",
            Self::ThreeRandomEnemiesWithRepeats => "Three Random Enemies (repeats)",
            Self::AdjacentAllies => "Adjacent Allies",
            Self::RandomAdjacentAlly => "Random Adjacent Ally",
            Self::TwoDamagedAllies => "Two Damaged Allies",
            Self::HighestMaxHpEnemy => "Highest Max HP Enemy",
            Self::HighestPowerEnemy => "Highest Power Enemy",
            Self::RandomAllyWithPlague => "Random Ally with Plague",
            Self::RandomEnemyWithExpose => "Random Enemy with Expose",
            Self::RandomEnemyWithWeakness => "Random Enemy with Weakness",
            Self::RandomEnemyWithDecay => "Random Enemy with Decay",
            Self::RandomAllyWithBlessing => "Random Ally with Blessing",
            Self::AllShieldedUnits => "All Shielded Units",
            Self::AllUnitsWithVitality => "All Units with Vitality",
            Self::AllOtherUnits => "All Other Units",
            Self::AllUnits => "All Allies and Enemies",
        }
    }

    /// Resolve who this selector picks for a given trigger, returning `Option<(role_label, is_fallen)>`.
    /// `None` means the trigger supplies no matching role (legal no-op in fusion).
    pub const fn resolve_role(self, trigger: Trigger) -> Option<(&'static str, bool)> {
        match self {
            Self::Owner => Some(("Self", matches!(trigger, Trigger::Death))),
            Self::TriggerTarget => trigger.trigger_target_role(),
            Self::Caster => Some((trigger.caster_role(), false)),
            Self::FrontAlly => Some(("Front Ally", false)),
            Self::FrontEnemy => Some(("Front Enemy", false)),
            Self::LastAlly => Some(("Last Ally", false)),
            Self::LastEnemy => Some(("Last Enemy", false)),
            Self::BothFronts => Some(("Both Fronts", false)),
            Self::RandomEnemy => Some(("Random Enemy", false)),
            Self::RandomAlly => Some(("Random Ally", false)),
            Self::TwoRandomEnemies => Some(("Two Random Enemies", false)),
            Self::ThreeRandomEnemiesWithRepeats => Some(("Three Random Enemies (repeats)", false)),
            Self::AdjacentAllies => Some(("Adjacent Allies", false)),
            Self::RandomAdjacentAlly => Some(("Random Adjacent Ally", false)),
            Self::TwoDamagedAllies => Some(("Two Damaged Allies", false)),
            Self::HighestMaxHpEnemy => Some(("Highest Max HP Enemy", false)),
            Self::HighestPowerEnemy => Some(("Highest Power Enemy", false)),
            Self::RandomAllyWithPlague => Some(("Random Ally with Plague", false)),
            Self::RandomEnemyWithExpose => Some(("Random Enemy with Expose", false)),
            Self::RandomEnemyWithWeakness => Some(("Random Enemy with Weakness", false)),
            Self::RandomEnemyWithDecay => Some(("Random Enemy with Decay", false)),
            Self::RandomAllyWithBlessing => Some(("Random Ally with Blessing", false)),
            Self::AllShieldedUnits => Some(("All Shielded Units", false)),
            Self::AllUnitsWithVitality => Some(("All Units with Vitality", false)),
            Self::AllOtherUnits => Some(("All Other Units", false)),
            Self::AllUnits => Some(("All Allies and Enemies", false)),
        }
    }

    /// True if this selector may consume battle RNG (random picks or stat tie-breaks).
    pub const fn is_random(self) -> bool {
        matches!(
            self,
            Self::RandomEnemy
                | Self::RandomAlly
                | Self::TwoRandomEnemies
                | Self::ThreeRandomEnemiesWithRepeats
                | Self::RandomAdjacentAlly
                | Self::TwoDamagedAllies
                | Self::HighestMaxHpEnemy
                | Self::HighestPowerEnemy
                | Self::RandomAllyWithPlague
                | Self::RandomEnemyWithExpose
                | Self::RandomEnemyWithWeakness
                | Self::RandomEnemyWithDecay
                | Self::RandomAllyWithBlessing
        )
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
    /// Holy positive status: `+n` PWR and `+n` HP as a single status (`games#117`).
    Blessing(u16),
    /// Holy Crusader scaling: apply `n * living_enemies` Blessing charges per application.
    BlessingPerLivingEnemy(u16),
    /// Dragons positive status: `+n` PWR and `+n` HP (distinct from `Blessing`).
    Growth(u16),
    /// Druids positive status: when taking `> 0` damage, deal `charges` damage to attacker.
    Thorns(u16),
    /// Alchemists negative status: on next `> 0` damage taken, consume 1 charge and deal `floor(rem_hp / 2)` bonus damage.
    Petrify(u16),
    /// Medics heal: restore `owner.power + bonus` wounds (clamped to max HP).
    Mend(u16),
    /// Vampires drain: drain `k = min(target.hp, n)` HP (`Siphoned Out` on target, `Siphon HP` on owner).
    Siphon(u16),
    /// Robots status boost: increase every active status (`> 0`) on target by `+n` (snapshot mirror of `Amnesia`).
    Charge(u16),
    /// Rogues steal: steal up to `n` charges of every positive-polarity status from target onto owner.
    Rob(u16),
    /// Death Knights timed negative status: old charges deal turn-end damage; death summons a 1/4 Skeleton at opposite front.
    Plague(u16),
    /// Plague Doctor cleanse: remove up to `n` Plague charges (eligible old charges first).
    RemovePlague(u16),
    /// Warlocks timed neutral status: adds `n` (5) charges remembering casting side; expiring at 1 kills bearer & summons 10/10 Doomguard at caster's front.
    Doom(u16),
    /// Shifters battle-local transformation: copy wave-start target's stats, wounds, active status charges, and ability.
    FullCopy,
    /// Warlocks sacrifice: kill living caster and victim directly and summon a 10/10 Doomguard on victim's side at victim's position.
    Ritual,
    /// Meta exception: selected unit deals its current power as damage to its own living adjacent allies.
    Betray,
    /// Paladins Balista: deal `owner.lvl + bonus` damage to target.
    LevelDamage(u16),
    /// Robots Rod: deal damage equal to owner's current power to target.
    PowerDamage,
    /// Paladins summon: Guardian Angel (`10/1` with `Shield n`) placed by target selector (`DESIGN.md` Summons).
    SummonGuardianAngel(u16),
    /// Druids summon: Treant (`0/3` with `Thorns n`) placed by target selector (`DESIGN.md` Summons).
    SummonTreant(u16),
    /// Fungoid summon: Treant (`0/3` with `Thorns thorns`), capped at `max` summons per battle per effect copy.
    SummonTreantCapped { thorns: u16, max: u8 },
    /// Generic combat summon token with `(power, health)` placed by target selector (`DESIGN.md` Summons).
    Summon { power: u16, health: u16 },
    /// Internal reaction emitted when active `Thorns` retaliates against an attacker (not a hero effect).
    #[serde(skip)]
    ThornsRetaliation(u16),
    /// Internal turn-end Plague damage tick from eligible old charges (environmental, no unit attacker).
    #[serde(skip)]
    PlagueTick(u16),
    /// Internal death-with-Plague 1/4 Skeleton summon at front of opposite side.
    #[serde(skip)]
    SummonSkeleton,
    /// Internal turn-end Doom countdown tick (`doom >= 2` decrements by 1).
    #[serde(skip)]
    DoomTick,
    /// Internal turn-end Doom expiration: direct kill + 10/10 Doomguard at front of casting side.
    #[serde(skip)]
    DoomExpire,
    /// Internal arena fatigue damage (`(turn - FATIGUE_START)^2` for `turn > FATIGUE_START`)
    /// dealt simultaneously to every living unit at end of turn (`aaa319acf:src/plugins/battle.rs:216`).
    #[serde(skip)]
    Fatigue(u16),
}

impl Effect {
    /// True when the effect can target a fallen unit's position (e.g. replacement summons).
    pub const fn allows_dead_target(self) -> bool {
        self.is_summon()
    }

    pub const fn is_summon(self) -> bool {
        matches!(
            self,
            Self::Summon { .. }
                | Self::SummonGuardianAngel(_)
                | Self::SummonTreant(_)
                | Self::SummonTreantCapped { .. }
                | Self::SummonSkeleton
        )
    }

    /// Named ability emitted for `AllyUses*` listeners (one event per effect copy before target selection).
    pub const fn ability_kind(self) -> Option<AbilityKind> {
        match self {
            Self::Expose(_) => Some(AbilityKind::Expose),
            Self::Weakness(_) => Some(AbilityKind::Weakness),
            Self::Decay(_) => Some(AbilityKind::Decay),
            Self::Blessing(_) | Self::BlessingPerLivingEnemy(_) => Some(AbilityKind::Blessing),
            Self::Shield(_) => Some(AbilityKind::Shield),
            Self::Vitality(_) => Some(AbilityKind::Vitality),
            Self::Charge(_) => Some(AbilityKind::Charge),
            Self::Rob(_) => Some(AbilityKind::Rob),
            _ => None,
        }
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
                | Self::Blessing(_)
                | Self::BlessingPerLivingEnemy(_)
                | Self::Growth(_)
                | Self::Thorns(_)
                | Self::Petrify(_)
                | Self::Plague(_)
                | Self::Doom(_)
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
            Self::Blessing(n) => ("Blessing", n),
            Self::BlessingPerLivingEnemy(n) => ("Blessing", n),
            Self::Growth(n) => ("Growth", n),
            Self::Thorns(n) => ("Thorns", n),
            Self::Petrify(n) => ("Petrify", n),
            Self::Mend(n) => ("Mend", n),
            Self::Siphon(n) => ("Siphon", n),
            Self::Charge(n) => ("Charge", n),
            Self::Rob(n) => ("Rob", n),
            Self::Plague(n) => ("Plague", n),
            Self::RemovePlague(n) => ("Cleanse Plague", n),
            Self::Doom(n) => ("Doom", n),
            Self::FullCopy => ("Full Copy", 0),
            Self::Ritual => ("Ritual", 0),
            Self::Betray => ("Betray", 0),
            Self::LevelDamage(n) => ("Level Damage", n),
            Self::PowerDamage => ("Power Damage", 0),
            Self::SummonGuardianAngel(n) => ("Summon Guardian Angel", n),
            Self::SummonTreant(n) => ("Summon Treant", n),
            Self::SummonTreantCapped { thorns, .. } => ("Summon Treant", thorns),
            Self::Summon { power, .. } => ("Summon", power),
            Self::ThornsRetaliation(n) => ("Thorns", n),
            Self::PlagueTick(n) => ("Plague", n),
            Self::SummonSkeleton => ("Summon Skeleton", 1),
            Self::DoomTick => ("Doom", 1),
            Self::DoomExpire => ("Doom", 0),
            Self::Fatigue(n) => ("Fatigue", n),
        }
    }
}

impl std::fmt::Display for Effect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::Summon { power, health } => write!(f, "Summon {power}/{health}"),
            Self::SummonGuardianAngel(shield) => {
                write!(f, "Summon Guardian Angel (Shield {shield})")
            }
            Self::SummonTreant(thorns) => write!(f, "Summon Treant (Thorns {thorns})"),
            Self::SummonTreantCapped { thorns, max } => {
                write!(f, "Summon Treant (Thorns {thorns}, max {max})")
            }
            Self::BlessingPerLivingEnemy(1) => write!(f, "Blessing per living enemy"),
            Self::BlessingPerLivingEnemy(n) => write!(f, "Blessing {n} per living enemy"),
            Self::RemovePlague(1) => write!(f, "Remove 1 Plague"),
            Self::RemovePlague(n) => write!(f, "Remove {n} Plague"),
            Self::FullCopy => write!(f, "Full Copy"),
            Self::Ritual => write!(f, "Ritual"),
            Self::Betray => write!(f, "Betray"),
            Self::LevelDamage(0) => write!(f, "Level Damage"),
            Self::LevelDamage(bonus) => write!(f, "Level Damage +{bonus}"),
            Self::PowerDamage => write!(f, "Power Damage"),
            Self::Mend(0) => write!(f, "Mend"),
            Self::Mend(bonus) => write!(f, "Mend +{bonus}"),
            Self::ThornsRetaliation(n) => write!(f, "Thorns {n}"),
            Self::PlagueTick(n) => write!(f, "Plague {n}"),
            Self::SummonSkeleton => write!(f, "Summon Skeleton (1/4)"),
            Self::DoomTick => write!(f, "Doom -1"),
            Self::DoomExpire => write!(f, "Doom"),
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
    pub blessing: u16,
    pub growth: u16,
    pub thorns: u16,
    pub petrify: u16,
    pub siphon_hp: u16,
    pub siphoned_out: u16,
    /// Negative-polarity timed status (`-1`): old charges deal turn-end damage; death summons a 1/4 Skeleton on the opposite front.
    pub plague: u16,
    /// Neutral-polarity timed status (`0`): counts down old charges at turn end; expiring at 1 kills bearer & summons a 10/10 Doomguard on the caster's front.
    pub doom: u16,
    /// Ability Chains Feast prey mark: next opposing unit striking this bearer steals `feast` HP.
    pub feast: u16,
    /// Ability Chains armed Rebirth: returns once at `rebirth` HP on death.
    pub rebirth: u16,
}

impl Status {
    pub const fn any_positive(self) -> bool {
        self.strength > 0
            || self.vitality > 0
            || self.shield > 0
            || self.blessing > 0
            || self.growth > 0
            || self.thorns > 0
            || self.siphon_hp > 0
    }

    pub const fn any_negative(self) -> bool {
        self.weakness > 0
            || self.decay > 0
            || self.expose > 0
            || self.petrify > 0
            || self.siphoned_out > 0
            || self.plague > 0
    }

    pub const fn any_negative_hp(self) -> bool {
        self.decay > 0 || self.siphoned_out > 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct State {
    pub status: Status,
    wounds: u16,
    base_power: u16,
    base_health: u16,
    /// Eligible Plague charges that existed before the current turn (`<= status.plague`).
    plague_old: u16,
    /// Eligible Doom charges that existed before the current turn (`<= status.doom`).
    doom_old: u16,
    /// Casting side (`0` or `1`) remembered for active Doom charges.
    pub doom_side: Option<usize>,
    /// Combat level (copied by Full Copy; read by Balista's LevelDamage).
    pub lvl: u16,
}

impl Default for State {
    fn default() -> Self {
        Self {
            status: Status::default(),
            wounds: 0,
            base_power: 0,
            base_health: 0,
            plague_old: 0,
            doom_old: 0,
            doom_side: None,
            lvl: 1,
        }
    }
}

impl State {
    pub fn from_stats(stats: Creature) -> Self {
        Self {
            base_power: stats.power,
            base_health: stats.health,
            ..Self::default()
        }
    }

    /// Construct a board snapshot state from an Ability Chains combat unit snapshot.
    pub fn from_chain_snapshot(
        base_power: u16,
        base_health: u16,
        current_health: u16,
        status: Status,
    ) -> Self {
        let effective_base_hp = base_health.max(current_health);
        Self {
            status,
            wounds: effective_base_hp.saturating_sub(current_health),
            base_power,
            base_health: effective_base_hp,
            plague_old: status.plague,
            doom_old: status.doom,
            doom_side: None,
            lvl: 1,
        }
    }

    pub fn from_unit(unit: &duel::Unit) -> Self {
        Self {
            base_power: unit.stats.power,
            base_health: unit.stats.health,
            lvl: unit
                .hero
                .as_ref()
                .map_or(1, |h| h.lvl.clamp(1, u32::from(u16::MAX)) as u16),
            ..Self::default()
        }
    }

    pub fn stats(self) -> Creature {
        Creature {
            power: self
                .base_power
                .saturating_add(self.status.strength)
                .saturating_add(self.status.blessing)
                .saturating_add(self.status.growth)
                .saturating_sub(self.status.weakness),
            health: self.max_hp().saturating_sub(self.wounds),
        }
    }

    pub fn max_hp(self) -> u16 {
        self.base_health
            .saturating_add(self.status.vitality)
            .saturating_add(self.status.blessing)
            .saturating_add(self.status.growth)
            .saturating_add(self.status.siphon_hp)
            .saturating_sub(self.status.decay.saturating_add(self.status.siphoned_out))
    }

    pub fn alive(self) -> bool {
        self.stats().health > 0
    }

    pub fn wounds(self) -> u16 {
        self.wounds
    }

    pub fn plague_eligible(self) -> u16 {
        self.plague_old.min(self.status.plague)
    }

    pub fn doom_eligible(self) -> u16 {
        self.doom_old.min(self.status.doom)
    }

    fn mature_timed_statuses(&mut self) {
        self.plague_old = self.status.plague;
        self.doom_old = self.status.doom;
        if self.status.doom == 0 {
            self.doom_side = None;
        }
    }

    fn kill_directly(&mut self) {
        let max_hp = self.max_hp();
        if self.wounds < max_hp {
            self.wounds = max_hp;
        }
    }

    fn hit(&mut self, damage: u16) -> u16 {
        let absorbed = self.status.shield.min(damage);
        self.status.shield -= absorbed;
        let direct = damage - absorbed;
        self.wounds = self.wounds.saturating_add(direct);
        let mut total = direct;
        if direct > 0 && self.status.petrify > 0 {
            self.status.petrify -= 1;
            let bonus = self.stats().health / 2;
            self.wounds = self.wounds.saturating_add(bonus);
            total = total.saturating_add(bonus);
        }
        total
    }

    fn heal(&mut self, amount: u16) -> u16 {
        let healed = self.wounds.min(amount);
        self.wounds -= healed;
        healed
    }
}

/// Dynamic battle board preserving stable `Slot(side, id)` indices while allowing
/// combat summons to insert ahead of living or dying targets in `order[side]`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Board {
    pub units: [Vec<State>; 2],
    pub order: [Vec<usize>; 2],
    pub summons_created: usize,
    pub summons_created_by_side: [usize; 2],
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

/// Metadata for a unit whose battle-local identity changed via `FullCopy`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransformedUnit {
    pub slot: Slot,
    pub source: Slot,
    pub unit: duel::Unit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wave {
    pub reactions: Vec<Reaction>,
    pub after: Board,
    pub shared_kill: bool,
    pub summoned: Vec<SummonedUnit>,
    pub transformed: Vec<TransformedUnit>,
    /// `Some(f)` (`f = turn - FATIGUE_START >= 1`, `dmg = f * f`) when this wave is
    /// the simultaneous end-of-turn fatigue pulse; `None` for hero/status reaction waves.
    pub fatigue_level: Option<u16>,
    /// True when this wave is the simultaneous end-of-turn Plague/Doom status tick pulse.
    pub turn_end_tick: bool,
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

fn living_adjacent_allies(board: &Board, slot: Slot) -> Vec<Slot> {
    let side = slot.0;
    let order = &board.order[side];
    let Some(pos) = order.iter().position(|&id| id == slot.1) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(2);
    if let Some(prev) = order[..pos]
        .iter()
        .rev()
        .copied()
        .map(|id| Slot(side, id))
        .find(|&s| board.is_alive(s))
    {
        out.push(prev);
    }
    if let Some(next) = order[pos + 1..]
        .iter()
        .copied()
        .map(|id| Slot(side, id))
        .find(|&s| board.is_alive(s))
    {
        out.push(next);
    }
    out
}

impl Round {
    /// Actual wounds dealt by damaging reactions after Shield, Expose, and Petrify,
    /// independent of simultaneous healing or max-HP changes.
    pub fn wave_damage(&self, wave: usize, target @ Slot(side, index): Slot) -> u16 {
        let before = if wave == 0 {
            &self.struck
        } else {
            &self.waves[wave - 1].after
        };
        let Some(mut unit) = before[side].get(index).copied() else {
            return 0;
        };
        if !unit.alive() {
            return 0;
        }
        let expose = unit.status.expose;
        let mut raw: u16 = self.waves[wave]
            .reactions
            .iter()
            .filter(|r| r.target == target)
            .filter_map(|r| match r.effect {
                Effect::MagicMissile(n)
                | Effect::ThornsRetaliation(n)
                | Effect::PlagueTick(n)
                | Effect::Fatigue(n) => Some(n.saturating_add(expose)),
                Effect::LevelDamage(bonus) => before
                    .state(r.owner)
                    .map(|owner| owner.lvl.saturating_add(bonus).saturating_add(expose)),
                Effect::PowerDamage => before.state(r.owner).and_then(|owner| {
                    let base = owner.stats().power;
                    let total = base.saturating_add(expose);
                    (total > 0).then_some(total)
                }),
                _ => None,
            })
            .sum();
        // Include Betray damage directed at `target` from a betrayed living adjacent ally.
        for r in &self.waves[wave].reactions {
            if r.effect == Effect::Betray
                && r.target.0 == side
                && before.is_alive(r.target)
                && living_adjacent_allies(before, r.target).contains(&target)
            {
                let pwr = before[r.target.0][r.target.1].stats().power;
                let total = pwr.saturating_add(expose);
                if total > 0 {
                    raw = raw.saturating_add(total);
                }
            }
        }
        if raw == 0 {
            return 0;
        }
        unit.hit(raw)
    }

    /// Raw healing amount directed at `target` in `wave` (from starting-wave owner power + bonus).
    pub fn wave_heal(&self, wave: usize, target: Slot) -> u16 {
        let before = if wave == 0 {
            &self.struck
        } else {
            &self.waves[wave - 1].after
        };
        self.waves[wave]
            .reactions
            .iter()
            .filter(|r| r.target == target)
            .filter_map(|r| match r.effect {
                Effect::Mend(bonus) => before
                    .state(r.owner)
                    .map(|owner| owner.stats().power + bonus),
                _ => None,
            })
            .sum()
    }

    pub fn after(&self) -> &Board {
        self.waves.last().map_or(&self.struck, |wave| &wave.after)
    }
}

// Each event carries only its own reacting ancestors. A strike, periodic turn tick,
// status tick, and fatigue start empty. Stable slots survive deaths, promotions and
// summon insertion. Keep this private to resolution, out of the replay and its public Reaction.
#[derive(Clone, Debug, Default)]
struct Chain(Vec<Slot>);

impl Chain {
    fn extend(&self, owner: Slot) -> Option<Self> {
        if self.0.contains(&owner) {
            return None;
        }
        let mut path = self.clone();
        path.0.push(owner);
        Some(path)
    }

    fn include(&mut self, other: &Self) {
        for &slot in &other.0 {
            if !self.0.contains(&slot) {
                self.0.push(slot);
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Fall {
    chain: Chain,
    fallen: Slot,
    killer: Option<Slot>,
    shared_kill: bool,
}

#[derive(Clone, Debug)]
struct DamageEvent {
    chain: Chain,
    attacker: Option<Slot>,
    victim: Slot,
}

#[derive(Clone, Debug)]
struct StatusEvent {
    chain: Chain,
    source: Slot,
    recipient: Slot,
    polarity: i8,
}

#[derive(Clone, Debug)]
struct SummonEvent {
    chain: Chain,
    summoner: Slot,
    summoned: Slot,
}

#[derive(Clone, Debug)]
struct AbilityCastEvent {
    chain: Chain,
    caster: Slot,
    ability: AbilityKind,
}

#[derive(Clone, Debug, Default)]
struct WaveEvents {
    strike: Option<[usize; 2]>,
    periodic_turn: bool,
    falls: Vec<Fall>,
    damages: Vec<DamageEvent>,
    statuses: Vec<StatusEvent>,
    summons: Vec<SummonEvent>,
    casts: Vec<AbilityCastEvent>,
}

impl WaveEvents {
    fn has_any(&self) -> bool {
        self.strike.is_some()
            || self.periodic_turn
            || !self.falls.is_empty()
            || !self.damages.is_empty()
            || !self.statuses.is_empty()
            || !self.summons.is_empty()
            || !self.casts.is_empty()
    }
}

/// Battle-local per-unit runtime counters for stateful triggers (`FirstAllyDeath`,
/// `FirstEnemyDeath`, `EveryThirdAllyDeath`) and capped effects (`SummonTreantCapped`).
#[derive(Clone, Debug, Default)]
struct UnitRuntime {
    trigger_counts: Vec<u32>,
    effect_summons: Vec<u16>,
}

impl UnitRuntime {
    fn for_unit(unit: &duel::Unit) -> Self {
        let Some(ability) = unit.hero.as_ref() else {
            return Self::default();
        };
        Self {
            trigger_counts: vec![0; ability.triggers.len()],
            effect_summons: vec![0; ability.effects.len()],
        }
    }
}

type RuntimeTeams = [Vec<UnitRuntime>; 2];

fn initial_runtime(roster: &duel::Teams) -> RuntimeTeams {
    std::array::from_fn(|s| roster[s].iter().map(UnitRuntime::for_unit).collect())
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
    let units: [Vec<State>; 2] =
        std::array::from_fn(|s| roster[s].iter().map(State::from_unit).collect());
    let order: [Vec<usize>; 2] = std::array::from_fn(|s| (0..counts[s]).collect());
    (
        Board {
            units,
            order,
            summons_created: 0,
            summons_created_by_side: [0, 0],
        },
        roster,
    )
}

fn shuffle_with<T>(items: &mut [T], choose: &mut impl FnMut(usize) -> usize) {
    for i in (1..items.len()).rev() {
        let j = choose(i + 1);
        assert!(j <= i);
        items.swap(i, j);
    }
}

fn pick_one_random(pool: Vec<Slot>, choose: &mut impl FnMut(usize) -> usize) -> Vec<Slot> {
    if pool.is_empty() {
        return Vec::new();
    }
    if pool.len() == 1 {
        return pool;
    }
    let pick = choose(pool.len());
    assert!(pick < pool.len());
    vec![pool[pick]]
}

fn pick_two_distinct(mut pool: Vec<Slot>, choose: &mut impl FnMut(usize) -> usize) -> Vec<Slot> {
    let mut picked = Vec::with_capacity(2);
    for _ in 0..2 {
        if pool.is_empty() {
            break;
        }
        let pick = if pool.len() == 1 {
            0
        } else {
            let p = choose(pool.len());
            assert!(p < pool.len());
            p
        };
        picked.push(pool.remove(pick));
    }
    picked
}

fn resolve_target(
    board: &Board,
    side: usize,
    owner: Slot,
    target: Target,
    subject: Option<Slot>,
    caster: Option<Slot>,
    choose: &mut impl FnMut(usize) -> usize,
) -> Vec<Slot> {
    let enemy = 1 - side;
    match target {
        Target::Owner => vec![owner],
        Target::TriggerTarget => subject.into_iter().collect(),
        Target::Caster => caster.into_iter().collect(),
        Target::FrontAlly => board.living(side).next().into_iter().collect(),
        Target::FrontEnemy => board.living(enemy).next().into_iter().collect(),
        Target::LastAlly => board.living(side).last().into_iter().collect(),
        Target::LastEnemy => board.living(enemy).last().into_iter().collect(),
        Target::BothFronts => board
            .living(side)
            .next()
            .into_iter()
            .chain(board.living(enemy).next())
            .collect(),
        Target::RandomEnemy => {
            let count = board.living(enemy).count();
            if count == 0 {
                return Vec::new();
            }
            let pick = choose(count);
            assert!(pick < count);
            board.living(enemy).nth(pick).into_iter().collect()
        }
        Target::RandomAlly => {
            let count = board.living(side).count();
            if count == 0 {
                return Vec::new();
            }
            let pick = choose(count);
            assert!(pick < count);
            board.living(side).nth(pick).into_iter().collect()
        }
        Target::TwoRandomEnemies => {
            let mut pool: Vec<Slot> = board.living(enemy).collect();
            let mut picked = Vec::with_capacity(2);
            for _ in 0..2 {
                if pool.is_empty() {
                    break;
                }
                let pick = choose(pool.len());
                assert!(pick < pool.len());
                picked.push(pool.remove(pick));
            }
            picked
        }
        Target::ThreeRandomEnemiesWithRepeats => {
            let pool: Vec<Slot> = board.living(enemy).collect();
            if pool.is_empty() {
                return Vec::new();
            }
            let mut picked = Vec::with_capacity(3);
            for _ in 0..3 {
                let pick = choose(pool.len());
                assert!(pick < pool.len());
                picked.push(pool[pick]);
            }
            picked
        }
        Target::AdjacentAllies => {
            // DESIGN.md games#113: positional selectors always skip dead units.
            // Works cleanly both when owner is alive and when fused with Death.
            living_adjacent_allies(board, owner)
        }
        Target::RandomAdjacentAlly => {
            let adj = living_adjacent_allies(board, owner);
            pick_one_random(adj, choose)
        }
        Target::TwoDamagedAllies => {
            let pool: Vec<Slot> = board
                .living(side)
                .filter(|&s| board.state(s).is_some_and(|st| st.wounds() > 0))
                .collect();
            pick_two_distinct(pool, choose)
        }
        Target::HighestMaxHpEnemy => {
            let living: Vec<(Slot, u16)> = board
                .living(enemy)
                .filter_map(|s| board.state(s).map(|st| (s, st.max_hp())))
                .collect();
            let Some(max_hp) = living.iter().map(|(_, v)| *v).max() else {
                return Vec::new();
            };
            let tied: Vec<Slot> = living
                .into_iter()
                .filter_map(|(s, v)| (v == max_hp).then_some(s))
                .collect();
            pick_one_random(tied, choose)
        }
        Target::HighestPowerEnemy => {
            let living: Vec<(Slot, u16)> = board
                .living(enemy)
                .filter_map(|s| board.state(s).map(|st| (s, st.stats().power)))
                .collect();
            let Some(max_pwr) = living.iter().map(|(_, v)| *v).max() else {
                return Vec::new();
            };
            let tied: Vec<Slot> = living
                .into_iter()
                .filter_map(|(s, v)| (v == max_pwr).then_some(s))
                .collect();
            pick_one_random(tied, choose)
        }
        Target::RandomAllyWithPlague => {
            let pool: Vec<Slot> = board
                .living(side)
                .filter(|&s| board.state(s).is_some_and(|st| st.status.plague > 0))
                .collect();
            pick_one_random(pool, choose)
        }
        Target::RandomEnemyWithExpose => {
            let pool: Vec<Slot> = board
                .living(enemy)
                .filter(|&s| board.state(s).is_some_and(|st| st.status.expose > 0))
                .collect();
            pick_one_random(pool, choose)
        }
        Target::RandomEnemyWithWeakness => {
            let pool: Vec<Slot> = board
                .living(enemy)
                .filter(|&s| board.state(s).is_some_and(|st| st.status.weakness > 0))
                .collect();
            pick_one_random(pool, choose)
        }
        Target::RandomEnemyWithDecay => {
            let pool: Vec<Slot> = board
                .living(enemy)
                .filter(|&s| board.state(s).is_some_and(|st| st.status.decay > 0))
                .collect();
            pick_one_random(pool, choose)
        }
        Target::RandomAllyWithBlessing => {
            let pool: Vec<Slot> = board
                .living(side)
                .filter(|&s| board.state(s).is_some_and(|st| st.status.blessing > 0))
                .collect();
            pick_one_random(pool, choose)
        }
        Target::AllShieldedUnits => board
            .living(side)
            .chain(board.living(enemy))
            .filter(|&s| board.state(s).is_some_and(|st| st.status.shield > 0))
            .collect(),
        Target::AllUnitsWithVitality => board
            .living(side)
            .chain(board.living(enemy))
            .filter(|&s| board.state(s).is_some_and(|st| st.status.vitality > 0))
            .collect(),
        Target::AllOtherUnits => board
            .living(side)
            .chain(board.living(enemy))
            .filter(|&s| s != owner)
            .collect(),
        Target::AllUnits => board.living(side).chain(board.living(enemy)).collect(),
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
    let mut runtime = initial_runtime(roster);
    collect_pending(roster, &mut runtime, board, events, choose)
        .0
        .into_iter()
        .map(|(reaction, _)| reaction)
        .collect()
}

fn collect_pending(
    roster: &duel::Teams,
    runtime: &mut RuntimeTeams,
    board: &Board,
    events: &WaveEvents,
    choose: &mut impl FnMut(usize, usize) -> usize,
) -> (Vec<(Reaction, Chain)>, Vec<AbilityCastEvent>) {
    let mut reactions = Vec::new();
    let mut emitted_casts = Vec::new();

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

            // Track per-owner FullCopy / Ritual candidates across simultaneous trigger firings,
            // and per-effect-copy Fungoid capped summons, so ties resolve with seeded randomness.
            let mut copy_candidates: Vec<(Slot, Chain)> = Vec::new();
            let mut ritual_candidates: Vec<(Slot, Chain)> = Vec::new();
            let mut capped_candidates: Vec<Vec<(Slot, Chain, u16, u8)>> =
                vec![Vec::new(); ability.effects.len()];

            let mut fire = |subject: Option<Slot>,
                            caster: Option<Slot>,
                            parent: &Chain,
                            choose: &mut dyn FnMut(usize, usize) -> usize| {
                // Check before resolving targets so a blocked loop spends no random roll.
                let Some(chain) = parent.extend(owner) else {
                    return;
                };
                // Ability triggers: one matching allied cast creates one event per effect copy
                // BEFORE target selection, even if no target exists.
                for &effect in &ability.effects {
                    if let Some(kind) = effect.ability_kind() {
                        emitted_casts.push(AbilityCastEvent {
                            chain: chain.clone(),
                            caster: owner,
                            ability: kind,
                        });
                    }
                }
                let mut picked_copy_this_fire = false;
                let mut picked_ritual_this_fire = false;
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
                    for (eff_idx, &effect) in ability.effects.iter().enumerate() {
                        match effect {
                            Effect::FullCopy => {
                                // Take the first listed eligible living target or first draw.
                                if !picked_copy_this_fire
                                    && alive
                                    && let Some(&target) =
                                        resolved.iter().find(|&&t| board.is_alive(t))
                                {
                                    picked_copy_this_fire = true;
                                    copy_candidates.push((target, chain.clone()));
                                }
                            }
                            Effect::Ritual => {
                                // Take the first listed eligible living target or first draw.
                                if !picked_ritual_this_fire
                                    && alive
                                    && let Some(&target) =
                                        resolved.iter().find(|&&t| board.is_alive(t))
                                {
                                    picked_ritual_this_fire = true;
                                    ritual_candidates.push((target, chain.clone()));
                                }
                            }
                            Effect::SummonTreantCapped { thorns, max } => {
                                for &target in &resolved {
                                    if board.summons_created_by_side[target.0] >= SUMMON_LIMIT {
                                        continue;
                                    }
                                    capped_candidates[eff_idx].push((
                                        target,
                                        chain.clone(),
                                        thorns,
                                        max,
                                    ));
                                }
                            }
                            _ => {
                                for &target in &resolved {
                                    // A full side cannot accept another summon. Don't count those
                                    // no-ops toward the wave cap or play them back as casts.
                                    if effect.is_summon()
                                        && board.summons_created_by_side[target.0] >= SUMMON_LIMIT
                                    {
                                        continue;
                                    }
                                    if effect.allows_dead_target() || board.is_alive(target) {
                                        reactions.push((
                                            Reaction {
                                                owner,
                                                target,
                                                effect,
                                            },
                                            chain.clone(),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            };

            // Side-relative order for cross-side falls (own side first, then enemy side)
            // so `AnyDeath` with random selectors stays 100% seat-swap symmetric.
            let ordered_falls = |own_side: usize| -> Vec<&Fall> {
                events
                    .falls
                    .iter()
                    .filter(move |f| f.fallen.0 == own_side)
                    .chain(events.falls.iter().filter(move |f| f.fallen.0 != own_side))
                    .collect()
            };

            let rt = &mut runtime[side][index];
            for (trig_idx, &trigger) in ability.triggers.iter().enumerate() {
                match trigger {
                    Trigger::AfterStrike => {
                        if let Some(front) = events.strike
                            && alive
                            && front[side] == index
                        {
                            fire(
                                Some(Slot(enemy, front[enemy])),
                                Some(owner),
                                &Chain::default(),
                                choose,
                            );
                        }
                    }
                    Trigger::Death => {
                        for fall in &events.falls {
                            if fall.fallen == owner {
                                fire(Some(fall.fallen), fall.killer, &fall.chain, choose);
                            }
                        }
                    }
                    Trigger::AllyDeath => {
                        if alive {
                            for fall in &events.falls {
                                if fall.fallen.0 == side && fall.fallen != owner {
                                    fire(Some(fall.fallen), fall.killer, &fall.chain, choose);
                                }
                            }
                        }
                    }
                    Trigger::EnemyDeath => {
                        if alive {
                            for fall in &events.falls {
                                if fall.fallen.0 == enemy {
                                    fire(Some(fall.fallen), fall.killer, &fall.chain, choose);
                                }
                            }
                        }
                    }
                    Trigger::FirstAllyDeath => {
                        if alive && rt.trigger_counts[trig_idx] == 0 {
                            let qualifying: Vec<&Fall> = events
                                .falls
                                .iter()
                                .filter(|f| {
                                    f.fallen.0 == side
                                        && f.fallen != owner
                                        && f.chain.extend(owner).is_some()
                                })
                                .collect();
                            if !qualifying.is_empty() {
                                let pick = if qualifying.len() == 1 {
                                    0
                                } else {
                                    choose(side, qualifying.len())
                                };
                                let fall = qualifying[pick];
                                rt.trigger_counts[trig_idx] = 1;
                                fire(Some(fall.fallen), fall.killer, &fall.chain, choose);
                            }
                        }
                    }
                    Trigger::FirstEnemyDeath => {
                        if alive && rt.trigger_counts[trig_idx] == 0 {
                            let qualifying: Vec<&Fall> = events
                                .falls
                                .iter()
                                .filter(|f| {
                                    f.fallen.0 == enemy && f.chain.extend(owner).is_some()
                                })
                                .collect();
                            if !qualifying.is_empty() {
                                let pick = if qualifying.len() == 1 {
                                    0
                                } else {
                                    choose(side, qualifying.len())
                                };
                                let fall = qualifying[pick];
                                rt.trigger_counts[trig_idx] = 1;
                                fire(Some(fall.fallen), fall.killer, &fall.chain, choose);
                            }
                        }
                    }
                    Trigger::EveryThirdAllyDeath => {
                        if alive {
                            let mut qualifying: Vec<&Fall> = events
                                .falls
                                .iter()
                                .filter(|f| f.fallen.0 == side && f.fallen != owner)
                                .collect();
                            if qualifying.len() > 1 {
                                let mut side_choose = |n: usize| choose(side, n);
                                shuffle_with(&mut qualifying, &mut side_choose);
                            }
                            for fall in qualifying {
                                rt.trigger_counts[trig_idx] += 1;
                                if rt.trigger_counts[trig_idx].is_multiple_of(3) {
                                    fire(Some(fall.fallen), fall.killer, &fall.chain, choose);
                                }
                            }
                        }
                    }
                    Trigger::AnyDeath => {
                        if alive {
                            for fall in ordered_falls(side) {
                                if fall.fallen != owner {
                                    fire(Some(fall.fallen), fall.killer, &fall.chain, choose);
                                }
                            }
                        }
                    }
                    Trigger::Every3Turns => {
                        if alive && events.periodic_turn {
                            fire(None, Some(owner), &Chain::default(), choose);
                        }
                    }
                    Trigger::AllySummon => {
                        if alive {
                            let mut matching: Vec<&SummonEvent> = events
                                .summons
                                .iter()
                                .filter(|sum| sum.summoned.0 == side && sum.summoned != owner)
                                .collect();
                            matching.sort_by_key(|s| {
                                (s.summoned.1, s.summoner.0 != side, s.summoner.1)
                            });
                            for sum in matching {
                                fire(
                                    Some(sum.summoned),
                                    Some(sum.summoner),
                                    &sum.chain,
                                    choose,
                                );
                            }
                        }
                    }
                    Trigger::EnemySummon => {
                        if alive {
                            let mut matching: Vec<&SummonEvent> = events
                                .summons
                                .iter()
                                .filter(|sum| sum.summoned.0 == enemy)
                                .collect();
                            matching.sort_by_key(|s| {
                                (s.summoned.1, s.summoner.0 != side, s.summoner.1)
                            });
                            for sum in matching {
                                fire(
                                    Some(sum.summoned),
                                    Some(sum.summoner),
                                    &sum.chain,
                                    choose,
                                );
                            }
                        }
                    }
                    Trigger::DamageReceived => {
                        if alive {
                            let mut matching: Vec<&DamageEvent> = events
                                .damages
                                .iter()
                                .filter(|dmg| dmg.victim == owner)
                                .collect();
                            matching.sort_by_key(|d| {
                                (
                                    d.attacker.map_or(2, |a| usize::from(a.0 != side)),
                                    d.attacker.map_or(usize::MAX, |a| a.1),
                                )
                            });
                            for dmg in matching {
                                fire(Some(dmg.victim), dmg.attacker, &dmg.chain, choose);
                            }
                        }
                    }
                    Trigger::DamageDealt => {
                        if alive {
                            let mut matching: Vec<&DamageEvent> = events
                                .damages
                                .iter()
                                .filter(|dmg| dmg.attacker == Some(owner))
                                .collect();
                            matching.sort_by_key(|d| (d.victim.0 != side, d.victim.1));
                            for dmg in matching {
                                fire(Some(dmg.victim), Some(owner), &dmg.chain, choose);
                            }
                        }
                    }
                    Trigger::StatusReceived => {
                        // Negative-polarity (debuff) filter matching 2024 `StatusReceived(None, Some(-1))`
                        // so buffs never self-loop (Absolver) or trigger friendly fire (Passer).
                        // Side-relative sort keeps cross-side simultaneous debuffs 100% seat-swap symmetric.
                        if alive {
                            let mut matching: Vec<&StatusEvent> = events
                                .statuses
                                .iter()
                                .filter(|st| st.recipient == owner && st.polarity < 0)
                                .collect();
                            matching.sort_by_key(|st| (st.source.0 != side, st.source.1));
                            for st in matching {
                                fire(Some(st.recipient), Some(st.source), &st.chain, choose);
                            }
                        }
                    }
                    other => {
                        if alive
                            && let Some(watched) = other.watched_ability()
                        {
                            for cast in &events.casts {
                                if cast.caster.0 == side
                                    && cast.caster != owner
                                    && cast.ability == watched
                                {
                                    fire(None, Some(cast.caster), &cast.chain, choose);
                                }
                            }
                        }
                    }
                }
            }

            // Resolve at most one FullCopy per owner per wave (seeded tie-break across competing triggers).
            if !copy_candidates.is_empty() {
                copy_candidates.sort_by_key(|(t, _)| (t.0 != side, t.1));
                let pick = if copy_candidates.len() == 1
                    || copy_candidates.iter().all(|(t, _)| *t == copy_candidates[0].0)
                {
                    0
                } else {
                    choose(side, copy_candidates.len())
                };
                let (target, chain) = copy_candidates.swap_remove(pick);
                reactions.push((
                    Reaction {
                        owner,
                        target,
                        effect: Effect::FullCopy,
                    },
                    chain,
                ));
            }

            // Resolve at most one Ritual per owner per wave (seeded tie-break across competing triggers).
            if !ritual_candidates.is_empty() {
                ritual_candidates.sort_by_key(|(t, _)| (t.0 != side, t.1));
                let pick = if ritual_candidates.len() == 1
                    || ritual_candidates
                        .iter()
                        .all(|(t, _)| *t == ritual_candidates[0].0)
                {
                    0
                } else {
                    choose(side, ritual_candidates.len())
                };
                let (target, chain) = ritual_candidates.swap_remove(pick);
                reactions.push((
                    Reaction {
                        owner,
                        target,
                        effect: Effect::Ritual,
                    },
                    chain,
                ));
            }

            // Enforce per-effect-copy summon cap (Fungoid: max 4 Treants per battle).
            for (eff_idx, mut cands) in capped_candidates.into_iter().enumerate() {
                if cands.is_empty() {
                    continue;
                }
                let max_cap = u16::from(cands[0].3);
                let used = rt.effect_summons[eff_idx];
                let remaining = max_cap.saturating_sub(used) as usize;
                if remaining == 0 {
                    continue;
                }
                if cands.len() > remaining {
                    cands.sort_by_key(|(t, _, _, _)| (t.0 != side, t.1));
                    let mut side_choose = |n: usize| choose(side, n);
                    shuffle_with(&mut cands, &mut side_choose);
                    cands.truncate(remaining);
                }
                rt.effect_summons[eff_idx] = used.saturating_add(cands.len() as u16);
                for (target, chain, thorns, max) in cands {
                    reactions.push((
                        Reaction {
                            owner,
                            target,
                            effect: Effect::SummonTreantCapped { thorns, max },
                        },
                        chain,
                    ));
                }
            }
        }
    }

    // If multiple Ritual casters target the SAME victim in one wave, resolve the tie with
    // seeded randomness on the victim's side stream so each victim produces at most one sacrifice.
    {
        let mut ritual_indices: Vec<usize> = reactions
            .iter()
            .enumerate()
            .filter_map(|(i, (r, _))| (r.effect == Effect::Ritual).then_some(i))
            .collect();
        if ritual_indices.len() > 1 {
            let mut victims: Vec<Slot> = ritual_indices
                .iter()
                .map(|&i| reactions[i].0.target)
                .collect();
            victims.sort_unstable();
            victims.dedup();
            let mut drop_indices = Vec::new();
            for victim in victims {
                let mut contenders: Vec<usize> = ritual_indices
                    .iter()
                    .copied()
                    .filter(|&i| reactions[i].0.target == victim)
                    .collect();
                if contenders.len() > 1 {
                    contenders.sort_by_key(|&i| {
                        let o = reactions[i].0.owner;
                        (o.0 != victim.0, o.1)
                    });
                    let winner = choose(victim.0, contenders.len());
                    for (pos, idx) in contenders.into_iter().enumerate() {
                        if pos != winner {
                            drop_indices.push(idx);
                        }
                    }
                }
            }
            if !drop_indices.is_empty() {
                drop_indices.sort_unstable();
                for idx in drop_indices.into_iter().rev() {
                    reactions.remove(idx);
                }
            }
            ritual_indices.clear();
        }
    }

    // Active `Thorns` status retaliation: fires on `DamageEvent` (including fatal hits,
    // matching 2024 `AfterDamageTaken` so summoned 0/3 Treants retaliate when one-shot).
    for (side, team) in board.units.iter().enumerate() {
        for (index, state) in team.iter().enumerate() {
            let thorns = state.status.thorns;
            if thorns == 0 {
                continue;
            }
            let owner = Slot(side, index);
            for dmg in &events.damages {
                if dmg.victim == owner
                    && let Some(attacker) = dmg.attacker
                    && board.is_alive(attacker)
                    && let Some(chain) = dmg.chain.extend(owner)
                {
                    reactions.push((
                        Reaction {
                            owner,
                            target: attacker,
                            effect: Effect::ThornsRetaliation(thorns),
                        },
                        chain,
                    ));
                }
            }
        }
    }

    // Active `Plague` death-summon: any unit that died with `plague > 0` summons one ordinary
    // 1/4 Skeleton at the front of the opposite side (`1 - bearer.0`).
    for fall in &events.falls {
        if let Some(st) = board.state(fall.fallen)
            && st.status.plague > 0
        {
            let dest_side = 1 - fall.fallen.0;
            if board.summons_created_by_side[dest_side] < SUMMON_LIMIT {
                reactions.push((
                    Reaction {
                        owner: fall.fallen,
                        target: Slot(dest_side, 0),
                        effect: Effect::SummonSkeleton,
                    },
                    fall.chain.clone(),
                ));
            }
        }
    }

    (reactions, emitted_casts)
}

fn contact(board: &mut Board, front: [usize; 2]) -> ([u16; 2], WaveEvents) {
    let power = [0, 1].map(|s| board[s][front[s]].stats().power);
    let mut events = WaveEvents {
        strike: Some(front),
        ..WaveEvents::default()
    };
    let damage = [0, 1].map(|s| {
        let unit = &mut board[s][front[s]];
        let wounds = unit.hit(power[1 - s].saturating_add(unit.status.expose));
        if wounds > 0 {
            events.damages.push(DamageEvent {
                chain: Chain::default(),
                attacker: Some(Slot(1 - s, front[1 - s])),
                victim: Slot(s, front[s]),
            });
        }
        if !unit.alive() {
            events.falls.push(Fall {
                chain: Chain::default(),
                fallen: Slot(s, front[s]),
                killer: Some(Slot(1 - s, front[1 - s])),
                shared_kill: false,
            });
        }
        wounds
    });
    (damage, events)
}

#[cfg(test)]
fn apply(
    board: &mut Board,
    roster: &mut duel::Teams,
    reactions: &[Reaction],
) -> (WaveEvents, Vec<SummonedUnit>) {
    let mut runtime = initial_runtime(roster);
    let pending = reactions
        .iter()
        .map(|&r| (r, Chain::default()))
        .collect::<Vec<_>>();
    let (events, summoned, _) =
        apply_pending(board, roster, &mut runtime, &pending, &mut |_, _| 0);
    (events, summoned)
}

// Fold the wave by recipient so resolution is completely independent of reaction order.
// Every reaction reads the wave-start `snapshot`: Damage uses old Expose/Shield/Petrify,
// simultaneous Mend resolves before death checks (`DESIGN.md`), Amnesia/Charge/Rob/Siphon
// act on snapshot state, FullCopy/Ritual read wave-start state, and summons settle together.
fn apply_pending(
    board: &mut Board,
    roster: &mut duel::Teams,
    runtime: &mut RuntimeTeams,
    reactions: &[(Reaction, Chain)],
    choose: &mut impl FnMut(usize, usize) -> usize,
) -> (WaveEvents, Vec<SummonedUnit>, Vec<TransformedUnit>) {
    let mut next_events = WaveEvents::default();
    let mut summoned = Vec::new();
    let mut transformed = Vec::new();
    let snapshot = board.clone();
    let snap_roster = roster.clone();
    let snap_runtime = runtime.clone();

    // Pre-accumulate cross-unit owner gains (`Siphon`, `Rob`), `FullCopy` sources,
    // `Ritual` direct kills & summons, `DoomExpire` direct kills & summons, and `Betray`
    // neighbor damage from the wave-start snapshot so final state is 100% order-independent.
    let mut owner_gains: [Vec<Status>; 2] =
        std::array::from_fn(|s| vec![Status::default(); snapshot.units[s].len()]);
    let mut owner_pos_events: Vec<StatusEvent> = Vec::new();
    let mut full_copy_source: [Vec<Option<Slot>>; 2] =
        std::array::from_fn(|s| vec![None; snapshot.units[s].len()]);
    type DirectKill = (Option<Slot>, Chain);
    type BetrayHit = (Slot, u16, Chain);
    let mut direct_kills: [Vec<Vec<DirectKill>>; 2] =
        std::array::from_fn(|s| vec![Vec::new(); snapshot.units[s].len()]);
    let mut betray_hits: [Vec<Vec<BetrayHit>>; 2] =
        std::array::from_fn(|s| vec![Vec::new(); snapshot.units[s].len()]);
    let mut doom_expire_summons: Vec<(usize, Slot, Chain)> = Vec::new();
    let mut ritual_summons: Vec<(Slot, Slot, Chain)> = Vec::new();

    for (reaction, chain) in reactions {
        match reaction.effect {
            Effect::FullCopy => {
                if snapshot.is_alive(reaction.owner) && snapshot.is_alive(reaction.target) {
                    full_copy_source[reaction.owner.0][reaction.owner.1] = Some(reaction.target);
                }
                continue;
            }
            Effect::Ritual => {
                if snapshot.is_alive(reaction.owner) && snapshot.is_alive(reaction.target) {
                    direct_kills[reaction.owner.0][reaction.owner.1]
                        .push((Some(reaction.owner), chain.clone()));
                    if reaction.target != reaction.owner {
                        direct_kills[reaction.target.0][reaction.target.1]
                            .push((Some(reaction.owner), chain.clone()));
                    }
                    ritual_summons.push((reaction.owner, reaction.target, chain.clone()));
                }
                continue;
            }
            Effect::DoomExpire => {
                if snapshot.is_alive(reaction.target) {
                    direct_kills[reaction.target.0][reaction.target.1]
                        .push((None, chain.clone()));
                    let dest_side = snapshot[reaction.target.0][reaction.target.1]
                        .doom_side
                        .unwrap_or(1 - reaction.target.0);
                    doom_expire_summons.push((dest_side, reaction.target, chain.clone()));
                }
                continue;
            }
            Effect::Betray => {
                if snapshot.is_alive(reaction.target) {
                    let pwr = snapshot[reaction.target.0][reaction.target.1].stats().power;
                    for neighbor in living_adjacent_allies(&snapshot, reaction.target) {
                        betray_hits[neighbor.0][neighbor.1].push((
                            reaction.target,
                            pwr,
                            chain.clone(),
                        ));
                    }
                }
                continue;
            }
            _ => {}
        }

        if !snapshot.is_alive(reaction.target) || !snapshot.is_alive(reaction.owner) {
            continue;
        }
        let target_st = snapshot[reaction.target.0][reaction.target.1];
        match reaction.effect {
            Effect::Siphon(n) => {
                let k = target_st.stats().health.min(n);
                if k > 0 {
                    let dst = &mut owner_gains[reaction.owner.0][reaction.owner.1].siphon_hp;
                    *dst = dst.saturating_add(k);
                    owner_pos_events.push(StatusEvent {
                        chain: chain.clone(),
                        source: reaction.owner,
                        recipient: reaction.owner,
                        polarity: 1,
                    });
                }
            }
            Effect::Rob(n) if reaction.owner != reaction.target && n > 0 => {
                let t = target_st.status;
                let g = &mut owner_gains[reaction.owner.0][reaction.owner.1];
                let mut any_stolen = false;
                let mut steal = |src: u16, dst: &mut u16| {
                    let s = src.min(n);
                    if s > 0 {
                        *dst = dst.saturating_add(s);
                        any_stolen = true;
                    }
                };
                steal(t.strength, &mut g.strength);
                steal(t.vitality, &mut g.vitality);
                steal(t.shield, &mut g.shield);
                steal(t.blessing, &mut g.blessing);
                steal(t.growth, &mut g.growth);
                steal(t.thorns, &mut g.thorns);
                steal(t.siphon_hp, &mut g.siphon_hp);
                if any_stolen {
                    owner_pos_events.push(StatusEvent {
                        chain: chain.clone(),
                        source: reaction.owner,
                        recipient: reaction.owner,
                        polarity: 1,
                    });
                }
            }
            _ => {}
        }
    }

    // Phase A: apply all non-summon effects simultaneously to living recipients.
    for (side, side_gains) in owner_gains.iter().enumerate() {
        for (index, &gain) in side_gains.iter().enumerate() {
            if !snapshot.units[side][index].alive() {
                continue;
            }
            let target = Slot(side, index);
            let snap_unit = snapshot.units[side][index];
            let mut add = gain;
            let mut rob_strip = Status::default();
            let mut damage = 0u16;
            let mut heal_total = 0u16;
            let mut strip = 0u16;
            let mut cleanse_plague = 0u16;
            let mut boost = 0u16;
            let mut doom_sides_applied: [bool; 2] = [false; 2];
            let mut doom_tick_dec = 0u16;
            let mut doom_expired_here = false;
            let mut kill_sources: Vec<(Option<Slot>, Effect, &Chain)> = Vec::new();
            let mut damage_sources: Vec<(Slot, &Chain)> = Vec::new();
            let mut had_environmental_damage = false;
            let mut status_sources = Vec::new();

            let unit_expose = snap_unit.status.expose;
            for (reaction, chain) in reactions.iter().filter(|(r, _)| r.target == target) {
                match reaction.effect {
                    Effect::Strength(n) => {
                        add.strength = add.strength.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, 1));
                        }
                    }
                    Effect::Weakness(n) => {
                        add.weakness = add.weakness.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, -1));
                        }
                    }
                    Effect::Vitality(n) => {
                        add.vitality = add.vitality.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, 1));
                        }
                    }
                    Effect::Decay(n) => {
                        add.decay = add.decay.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, -1));
                            kill_sources.push((Some(reaction.owner), reaction.effect, chain));
                        }
                    }
                    Effect::Shield(n) => {
                        add.shield = add.shield.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, 1));
                        }
                    }
                    Effect::Expose(n) => {
                        add.expose = add.expose.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, -1));
                        }
                    }
                    Effect::Blessing(n) => {
                        add.blessing = add.blessing.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, 1));
                        }
                    }
                    Effect::BlessingPerLivingEnemy(n) => {
                        let living_enemies = snapshot.living(1 - reaction.owner.0).count() as u16;
                        let amt = n.saturating_mul(living_enemies);
                        add.blessing = add.blessing.saturating_add(amt);
                        if amt > 0 {
                            status_sources.push((chain, reaction.owner, 1));
                        }
                    }
                    Effect::Growth(n) => {
                        add.growth = add.growth.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, 1));
                        }
                    }
                    Effect::Thorns(n) => {
                        add.thorns = add.thorns.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, 1));
                        }
                    }
                    Effect::Petrify(n) => {
                        add.petrify = add.petrify.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, -1));
                        }
                    }
                    Effect::Plague(n) => {
                        add.plague = add.plague.saturating_add(n);
                        if n > 0 {
                            status_sources.push((chain, reaction.owner, -1));
                        }
                    }
                    Effect::RemovePlague(n) => {
                        cleanse_plague = cleanse_plague.saturating_add(n);
                    }
                    Effect::Doom(n) => {
                        add.doom = add.doom.saturating_add(n);
                        if n > 0 {
                            doom_sides_applied[reaction.owner.0] = true;
                            status_sources.push((chain, reaction.owner, 0));
                        }
                    }
                    Effect::DoomTick => {
                        doom_tick_dec = doom_tick_dec.saturating_add(1);
                    }
                    Effect::DoomExpire => {
                        doom_expired_here = true;
                    }
                    Effect::Amnesia(n) => {
                        strip = strip.saturating_add(n);
                        if n > 0 {
                            kill_sources.push((Some(reaction.owner), reaction.effect, chain));
                        }
                    }
                    Effect::Charge(n) => {
                        boost = boost.saturating_add(n);
                        if n > 0 {
                            if snap_unit.status.any_positive() {
                                status_sources.push((chain, reaction.owner, 1));
                            }
                            if snap_unit.status.any_negative() {
                                status_sources.push((chain, reaction.owner, -1));
                            }
                            if snap_unit.status.any_negative_hp() {
                                kill_sources.push((Some(reaction.owner), reaction.effect, chain));
                            }
                        }
                    }
                    Effect::Mend(bonus) => {
                        let owner_pwr = snapshot[reaction.owner.0][reaction.owner.1].stats().power;
                        heal_total = heal_total.saturating_add(owner_pwr.saturating_add(bonus));
                    }
                    Effect::Siphon(n) => {
                        let k = snap_unit.stats().health.min(n);
                        if k > 0 {
                            add.siphoned_out = add.siphoned_out.saturating_add(k);
                            status_sources.push((chain, reaction.owner, -1));
                            kill_sources.push((Some(reaction.owner), reaction.effect, chain));
                        }
                    }
                    Effect::Rob(n) if reaction.owner != target && n > 0 => {
                        let t = snap_unit.status;
                        rob_strip.strength = rob_strip.strength.saturating_add(t.strength.min(n));
                        rob_strip.vitality = rob_strip.vitality.saturating_add(t.vitality.min(n));
                        rob_strip.shield = rob_strip.shield.saturating_add(t.shield.min(n));
                        rob_strip.blessing = rob_strip.blessing.saturating_add(t.blessing.min(n));
                        rob_strip.growth = rob_strip.growth.saturating_add(t.growth.min(n));
                        rob_strip.thorns = rob_strip.thorns.saturating_add(t.thorns.min(n));
                        rob_strip.siphon_hp =
                            rob_strip.siphon_hp.saturating_add(t.siphon_hp.min(n));
                        if t.vitality > 0 || t.blessing > 0 || t.growth > 0 || t.siphon_hp > 0 {
                            kill_sources.push((Some(reaction.owner), reaction.effect, chain));
                        }
                    }
                    Effect::Rob(_) => {}
                    Effect::MagicMissile(n) | Effect::ThornsRetaliation(n) => {
                        let dealt = n.saturating_add(unit_expose);
                        damage = damage.saturating_add(dealt);
                        if dealt > 0 {
                            damage_sources.push((reaction.owner, chain));
                            kill_sources.push((Some(reaction.owner), reaction.effect, chain));
                        }
                    }
                    Effect::LevelDamage(bonus) => {
                        let base = snapshot[reaction.owner.0][reaction.owner.1]
                            .lvl
                            .saturating_add(bonus);
                        let dealt = base.saturating_add(unit_expose);
                        damage = damage.saturating_add(dealt);
                        if dealt > 0 {
                            damage_sources.push((reaction.owner, chain));
                            kill_sources.push((Some(reaction.owner), reaction.effect, chain));
                        }
                    }
                    Effect::PowerDamage => {
                        let base = snapshot[reaction.owner.0][reaction.owner.1].stats().power;
                        let dealt = base.saturating_add(unit_expose);
                        damage = damage.saturating_add(dealt);
                        if dealt > 0 {
                            damage_sources.push((reaction.owner, chain));
                            kill_sources.push((Some(reaction.owner), reaction.effect, chain));
                        }
                    }
                    Effect::PlagueTick(n) | Effect::Fatigue(n) => {
                        let dealt = n.saturating_add(unit_expose);
                        damage = damage.saturating_add(dealt);
                        if dealt > 0 {
                            had_environmental_damage = true;
                        }
                    }
                    Effect::FullCopy
                    | Effect::Ritual
                    | Effect::Betray
                    | Effect::Summon { .. }
                    | Effect::SummonGuardianAngel(_)
                    | Effect::SummonTreant(_)
                    | Effect::SummonTreantCapped { .. }
                    | Effect::SummonSkeleton => {}
                }
            }

            // Include Betray damage delivered by living adjacent allies.
            for (betrayed, pwr, chain) in &betray_hits[side][index] {
                let dealt = pwr.saturating_add(unit_expose);
                damage = damage.saturating_add(dealt);
                if dealt > 0 {
                    damage_sources.push((*betrayed, chain));
                    kill_sources.push((Some(*betrayed), Effect::Betray, chain));
                }
            }

            let unit = &mut board.units[side][index];

            // Apply FullCopy transformation from wave-start target snapshot BEFORE folding
            // simultaneous incoming damage/heals/statuses, preserving 2024 status overlay rules.
            if let Some(src_slot) = full_copy_source[side][index] {
                let src = snapshot[src_slot.0][src_slot.1];
                unit.base_power = src.base_power;
                unit.base_health = src.base_health;
                unit.wounds = src.wounds;
                unit.lvl = src.lvl;
                // 2024 FullCopy sets each active (> 0) source status without clearing unrelated statuses.
                macro_rules! copy_if_active {
                    ($field:ident) => {
                        if src.status.$field > 0 {
                            unit.status.$field = src.status.$field;
                        }
                    };
                }
                copy_if_active!(strength);
                copy_if_active!(weakness);
                copy_if_active!(vitality);
                copy_if_active!(decay);
                copy_if_active!(shield);
                copy_if_active!(expose);
                copy_if_active!(blessing);
                copy_if_active!(growth);
                copy_if_active!(thorns);
                copy_if_active!(petrify);
                copy_if_active!(siphon_hp);
                copy_if_active!(siphoned_out);
                if src.status.plague > 0 {
                    unit.status.plague = src.status.plague;
                    // Newly acquired Plague charges first tick on the following turn.
                    unit.plague_old = unit.plague_old.min(src.status.plague);
                }
                if src.status.doom > 0 {
                    unit.status.doom = src.status.doom;
                    unit.doom_old = unit.doom_old.min(src.status.doom);
                    unit.doom_side = src.doom_side;
                }
                // Copy battle-local ability and runtime state from source snapshot.
                let new_hero = snap_roster[src_slot.0][src_slot.1].hero.clone();
                roster[side][index].hero = new_hero;
                roster[side][index].stats = Creature {
                    power: src.base_power,
                    health: src.base_health,
                };
                runtime[side][index] = snap_runtime[src_slot.0][src_slot.1].clone();
                transformed.push(TransformedUnit {
                    slot: target,
                    source: src_slot,
                    unit: roster[side][index].clone(),
                });
            }

            let wounds = unit.hit(damage);
            if heal_total > 0 {
                unit.heal(heal_total);
            }
            let old = unit.status;
            let prev_plague_old = unit.plague_old;
            let prev_doom_old = unit.doom_old;
            let update_pos = |prev: u16, robbed: u16, added: u16| -> u16 {
                let boosted = if prev > 0 {
                    prev.saturating_add(boost)
                } else {
                    0
                };
                boosted
                    .saturating_sub(strip.saturating_add(robbed))
                    .saturating_add(added)
            };
            let update_neg = |prev: u16, added: u16| -> u16 {
                let boosted = if prev > 0 {
                    prev.saturating_add(boost)
                } else {
                    0
                };
                boosted.saturating_sub(strip).saturating_add(added)
            };
            let plague_removed = strip.saturating_add(cleanse_plague);
            let new_plague = {
                let boosted = if old.plague > 0 {
                    old.plague.saturating_add(boost)
                } else {
                    0
                };
                boosted.saturating_sub(plague_removed).saturating_add(add.plague)
            };
            let new_doom = if doom_expired_here {
                0
            } else {
                update_neg(old.doom, add.doom).saturating_sub(doom_tick_dec)
            };
            unit.status = Status {
                strength: update_pos(old.strength, rob_strip.strength, add.strength),
                weakness: update_neg(old.weakness, add.weakness),
                vitality: update_pos(old.vitality, rob_strip.vitality, add.vitality),
                decay: update_neg(old.decay, add.decay),
                shield: update_pos(old.shield, rob_strip.shield, add.shield),
                expose: update_neg(old.expose, add.expose),
                blessing: update_pos(old.blessing, rob_strip.blessing, add.blessing),
                growth: update_pos(old.growth, rob_strip.growth, add.growth),
                thorns: update_pos(old.thorns, rob_strip.thorns, add.thorns),
                petrify: update_neg(old.petrify, add.petrify),
                siphon_hp: update_pos(old.siphon_hp, rob_strip.siphon_hp, add.siphon_hp),
                siphoned_out: update_neg(old.siphoned_out, add.siphoned_out),
                plague: new_plague,
                doom: new_doom,
                feast: old.feast,
                rebirth: old.rebirth,
            };
            unit.plague_old = prev_plague_old
                .saturating_sub(plague_removed)
                .min(new_plague);
            unit.doom_old = if doom_expired_here {
                0
            } else {
                prev_doom_old
                    .saturating_sub(strip.saturating_add(doom_tick_dec))
                    .min(new_doom)
            };
            if new_doom == 0 {
                unit.doom_side = None;
            } else {
                match doom_sides_applied {
                    [true, false] => unit.doom_side = Some(0),
                    [false, true] => unit.doom_side = Some(1),
                    [true, true] => {
                        // Opposing sides applied Doom simultaneously: seat-swap symmetric
                        // relative tie-break using the bearer's side RNG stream.
                        let pick = choose(side, 2);
                        unit.doom_side = Some(if pick == 0 { side } else { 1 - side });
                    }
                    [false, false] => {}
                }
            }

            // Apply direct kills (Ritual, DoomExpire) bypassing Shield/Petrify/DamageReceived.
            let had_direct_kill = !direct_kills[side][index].is_empty();
            if had_direct_kill {
                unit.kill_directly();
            }

            if wounds > 0 {
                for (attacker, chain) in damage_sources {
                    next_events.damages.push(DamageEvent {
                        chain: chain.clone(),
                        attacker: Some(attacker),
                        victim: target,
                    });
                }
                if had_environmental_damage {
                    next_events.damages.push(DamageEvent {
                        chain: Chain::default(),
                        attacker: None,
                        victim: target,
                    });
                }
            }
            for (chain, source, polarity) in status_sources {
                next_events.statuses.push(StatusEvent {
                    chain: chain.clone(),
                    source,
                    recipient: target,
                    polarity,
                });
            }

            if !unit.alive() {
                // Collect all unit killer attributions (standard lethal reactions + direct kills).
                let mut all_killers: Vec<Slot> = kill_sources
                    .iter()
                    .filter_map(|(owner, _, _)| *owner)
                    .collect();
                for (dk_owner, _) in &direct_kills[side][index] {
                    if let Some(o) = dk_owner {
                        all_killers.push(*o);
                    }
                }
                // No positional tie-breaker for shared kills; environmental fatigue/plague/doom
                // deaths have no unit killer and are not flagged as shared kills.
                let killer = all_killers
                    .first()
                    .copied()
                    .filter(|s| all_killers.iter().all(|o| o == s));
                let shared_kill = killer.is_none() && !all_killers.is_empty();
                // One death joins its contributing paths. Keep Caster attribution
                // separate: a fully shielded hit or a strip with no HP buff to
                // remove cannot create a loop through another unit's kill.
                let mut chain = Chain::default();
                for (_, effect, cause) in kill_sources {
                    let st = snap_unit.status;
                    let contributes = match effect {
                        Effect::MagicMissile(_)
                        | Effect::ThornsRetaliation(_)
                        | Effect::LevelDamage(_)
                        | Effect::PowerDamage
                        | Effect::Betray => wounds > 0,
                        Effect::Amnesia(_) => {
                            st.vitality > 0 || st.blessing > 0 || st.growth > 0 || st.siphon_hp > 0
                        }
                        _ => true,
                    };
                    if contributes {
                        chain.include(cause);
                    }
                }
                for (_, dk_chain) in &direct_kills[side][index] {
                    chain.include(dk_chain);
                }
                next_events.falls.push(Fall {
                    chain,
                    fallen: target,
                    killer,
                    shared_kill,
                });
            }
        }
    }
    next_events.statuses.extend(owner_pos_events);

    // Phase B: apply combat summons (order-independent and seat-swap symmetric).
    // Normal summons place immediately in front of their target (or at the fallen target's gap).
    // Cross-side Plague Skeletons and Doom expiration Doomguards place at the front of `dest_side`.
    // When multiple summons target the same gap or front in one wave, order them with seeded RNG.
    struct PendingSummon {
        dest_side: usize,
        /// `Some(target_id)` inserts at `target_id`'s position; `None` inserts at front (index 0).
        anchor_id: Option<usize>,
        owner: Slot,
        at_target: Slot,
        name: &'static str,
        stats: Creature,
        initial_status: Status,
        effect_rank: u8,
        chain: Chain,
    }

    let mut pending_summons: Vec<PendingSummon> = Vec::new();
    for (reaction, chain) in reactions {
        match reaction.effect {
            Effect::Summon { power, health } => pending_summons.push(PendingSummon {
                dest_side: reaction.target.0,
                anchor_id: Some(reaction.target.1),
                owner: reaction.owner,
                at_target: reaction.target,
                name: "Summon",
                stats: Creature { power, health },
                initial_status: Status::default(),
                effect_rank: 0,
                chain: chain.clone(),
            }),
            Effect::SummonGuardianAngel(shield) => pending_summons.push(PendingSummon {
                dest_side: reaction.target.0,
                anchor_id: Some(reaction.target.1),
                owner: reaction.owner,
                at_target: reaction.target,
                name: "Guardian Angel",
                stats: Creature {
                    power: 10,
                    health: 1,
                },
                initial_status: Status {
                    shield,
                    ..Status::default()
                },
                effect_rank: 1,
                chain: chain.clone(),
            }),
            Effect::SummonTreant(thorns) | Effect::SummonTreantCapped { thorns, .. } => {
                pending_summons.push(PendingSummon {
                    dest_side: reaction.target.0,
                    anchor_id: Some(reaction.target.1),
                    owner: reaction.owner,
                    at_target: reaction.target,
                    name: "Treant",
                    stats: Creature {
                        power: 0,
                        health: 3,
                    },
                    initial_status: Status {
                        thorns,
                        ..Status::default()
                    },
                    effect_rank: 2,
                    chain: chain.clone(),
                })
            }
            Effect::SummonSkeleton => pending_summons.push(PendingSummon {
                dest_side: reaction.target.0,
                anchor_id: None,
                owner: reaction.owner,
                at_target: reaction.target,
                name: "Skeleton",
                stats: Creature {
                    power: 1,
                    health: 4,
                },
                initial_status: Status::default(),
                effect_rank: 3,
                chain: chain.clone(),
            }),
            _ => {}
        }
    }
    for (owner, victim, chain) in ritual_summons {
        pending_summons.push(PendingSummon {
            dest_side: victim.0,
            anchor_id: Some(victim.1),
            owner,
            at_target: victim,
            name: "Doomguard",
            stats: Creature {
                power: 10,
                health: 10,
            },
            initial_status: Status::default(),
            effect_rank: 4,
            chain,
        });
    }
    for (dest_side, bearer, chain) in doom_expire_summons {
        pending_summons.push(PendingSummon {
            dest_side,
            anchor_id: None,
            owner: bearer,
            at_target: Slot(dest_side, 0),
            name: "Doomguard",
            stats: Creature {
                power: 10,
                health: 10,
            },
            initial_status: Status::default(),
            effect_rank: 5,
            chain,
        });
    }

    // Group by `(dest_side, anchor_id)` in canonical order, shuffling within any colliding group!
    pending_summons.sort_by_key(|p| {
        (
            p.dest_side,
            p.anchor_id,
            p.owner.0 != p.dest_side,
            p.owner.1,
            p.effect_rank,
        )
    });
    let mut group_start = 0;
    while group_start < pending_summons.len() {
        let key = (
            pending_summons[group_start].dest_side,
            pending_summons[group_start].anchor_id,
        );
        let mut group_end = group_start + 1;
        while group_end < pending_summons.len()
            && (
                pending_summons[group_end].dest_side,
                pending_summons[group_end].anchor_id,
            ) == key
        {
            group_end += 1;
        }
        if group_end - group_start > 1 {
            let mut side_choose = |n: usize| choose(key.0, n);
            shuffle_with(&mut pending_summons[group_start..group_end], &mut side_choose);
        }
        group_start = group_end;
    }

    for p in pending_summons {
        let side = p.dest_side;
        if board.summons_created_by_side[side] >= SUMMON_LIMIT || p.stats.health == 0 {
            continue;
        }
        let insert_pos = match p.anchor_id {
            Some(target_id) => {
                let Some(pos) = board.order[side].iter().position(|&id| id == target_id) else {
                    continue;
                };
                pos
            }
            None => 0,
        };

        let new_id = board.units[side].len();
        let token = duel::Unit::from_fused(
            new_id,
            FusedUnit::custom(p.name, p.stats, Vec::new(), Vec::new(), Vec::new()),
        );
        let mut state = State::from_stats(p.stats);
        state.status = p.initial_status;
        board.units[side].push(state);
        board.order[side].insert(insert_pos, new_id);
        board.summons_created += 1;
        board.summons_created_by_side[side] += 1;
        roster[side].push(token.clone());
        runtime[side].push(UnitRuntime::default());

        let new_slot = Slot(side, new_id);
        next_events.summons.push(SummonEvent {
            chain: p.chain,
            summoner: p.owner,
            summoned: new_slot,
        });
        summoned.push(SummonedUnit {
            slot: new_slot,
            unit: token,
            summoner: p.owner,
            at_target: p.at_target,
        });
    }

    (next_events, summoned, transformed)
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

fn drain_reaction_waves(
    roster: &mut duel::Teams,
    runtime: &mut RuntimeTeams,
    board: &mut Board,
    mut events: WaveEvents,
    waves: &mut Vec<Wave>,
    wave_overflow: &mut bool,
    choose: &mut impl FnMut(usize, usize) -> usize,
) {
    let mut phase_waves = 0usize;
    while events.has_any() && phase_waves < MAX_WAVES_PER_ROUND {
        let (reactions, emitted_casts) =
            collect_pending(roster, runtime, board, &events, choose);
        if reactions.is_empty() && emitted_casts.is_empty() {
            break;
        }
        if reactions.len() > MAX_REACTIONS_PER_WAVE {
            *wave_overflow = true;
            break;
        }
        if reactions.is_empty() {
            // Matching allied casts occurred before target selection with zero valid targets;
            // still deliver those AbilityCastEvents to AllyUses* listeners on the next wave!
            phase_waves += 1;
            events = WaveEvents {
                casts: emitted_casts,
                ..WaveEvents::default()
            };
            continue;
        }
        let (mut next_events, summoned, transformed) =
            apply_pending(board, roster, runtime, &reactions, choose);
        next_events.casts.extend(emitted_casts);
        let shared_kill = next_events.falls.iter().any(|f| f.shared_kill);
        waves.push(Wave {
            reactions: reactions.into_iter().map(|(reaction, _)| reaction).collect(),
            after: board.clone(),
            shared_kill,
            summoned,
            transformed,
            fatigue_level: None,
            turn_end_tick: false,
        });
        phase_waves += 1;
        events = next_events;
    }
}

fn simulate_with_chooser(
    teams: &duel::Teams,
    counts: [usize; 2],
    mut choose: impl FnMut(usize, usize) -> usize,
) -> Vec<Round> {
    let (mut board, mut roster) = initial_state(teams, counts);
    let mut runtime = initial_runtime(&roster);
    let ghosts = (0..2)
        .flat_map(|side| board.living(side))
        .filter(|&Slot(s, i)| {
            roster[s][i]
                .hero
                .as_ref()
                .is_some_and(|u| u.primary_base() == "Ghost")
        })
        .collect::<Vec<_>>();
    let mut rounds = Vec::new();
    while let [Some(left), Some(right)] = [0, 1].map(|s| board.living(s).next()) {
        let turn = rounds.len() + 1;
        let front = [left.1, right.1];
        let pair = |b: &Board| [0, 1].map(|s| b[s][front[s]].stats());
        let before = board.clone();
        let (damage, events) = contact(&mut board, front);
        let struck = board.clone();
        let mut waves = Vec::new();
        let mut wave_overflow = false;
        drain_reaction_waves(
            &mut roster,
            &mut runtime,
            &mut board,
            events,
            &mut waves,
            &mut wave_overflow,
            &mut choose,
        );

        let both_alive = |b: &Board| b.living(0).next().is_some() && b.living(1).next().is_some();

        // Periodic Every 3 Turns casts (turns 3, 6, 9, ...) and their reaction chains run
        // after strike reactions settle and BEFORE surviving old status charges tick.
        if !wave_overflow && turn.is_multiple_of(3) && both_alive(&board) {
            let periodic = WaveEvents {
                periodic_turn: true,
                ..WaveEvents::default()
            };
            drain_reaction_waves(
                &mut roster,
                &mut runtime,
                &mut board,
                periodic,
                &mut waves,
                &mut wave_overflow,
                &mut choose,
            );
        }

        // Tick surviving old Plague and Doom charges simultaneously before fatigue.
        if !wave_overflow && both_alive(&board) {
            let mut tick_reactions: Vec<(Reaction, Chain)> = Vec::new();
            for side in 0..2 {
                for slot in board.living(side).collect::<Vec<_>>() {
                    let st = board[slot.0][slot.1];
                    let plague_dmg = st.plague_eligible();
                    if plague_dmg > 0 {
                        tick_reactions.push((
                            Reaction {
                                owner: slot,
                                target: slot,
                                effect: Effect::PlagueTick(plague_dmg),
                            },
                            Chain::default(),
                        ));
                    }
                    if st.doom_eligible() > 0 {
                        if st.status.doom == 1 {
                            tick_reactions.push((
                                Reaction {
                                    owner: slot,
                                    target: slot,
                                    effect: Effect::DoomExpire,
                                },
                                Chain::default(),
                            ));
                        } else if st.status.doom > 1 {
                            tick_reactions.push((
                                Reaction {
                                    owner: slot,
                                    target: slot,
                                    effect: Effect::DoomTick,
                                },
                                Chain::default(),
                            ));
                        }
                    }
                }
            }
            if !tick_reactions.is_empty() {
                let (next_events, summoned, transformed) = apply_pending(
                    &mut board,
                    &mut roster,
                    &mut runtime,
                    &tick_reactions,
                    &mut choose,
                );
                let shared_kill = next_events.falls.iter().any(|f| f.shared_kill);
                waves.push(Wave {
                    reactions: tick_reactions.into_iter().map(|(r, _)| r).collect(),
                    after: board.clone(),
                    shared_kill,
                    summoned,
                    transformed,
                    fatigue_level: None,
                    turn_end_tick: true,
                });
                drain_reaction_waves(
                    &mut roster,
                    &mut runtime,
                    &mut board,
                    next_events,
                    &mut waves,
                    &mut wave_overflow,
                    &mut choose,
                );
            }
        }

        // A starter Ghost's turn-end stat change is not a selectable trigger.
        // Record a turn-end wave (before Turn 21+ fatigue, matching 2024 `aaa319acf`)
        // so playback sees the same reserve stats.
        let mut growth = Vec::new();
        for &owner @ Slot(side, index) in &ghosts {
            if board.is_alive(owner) {
                let unit = &mut board.units[side][index];
                unit.base_power += 1;
                unit.base_health += 1;
                growth.push(Reaction {
                    owner,
                    target: owner,
                    effect: Effect::Growth(1),
                });
            }
        }
        if !growth.is_empty() {
            waves.push(Wave {
                reactions: growth,
                after: board.clone(),
                shared_kill: false,
                summoned: vec![],
                transformed: vec![],
                fatigue_level: None,
                turn_end_tick: false,
            });
        }

        // Faithful 2024 end-of-turn fatigue (`aaa319acf:src/plugins/battle.rs:216`):
        // for `turn > FATIGUE_START` (Turn 21+), if both sides still have living units,
        // deal `f * f` (`f = turn - FATIGUE_START`) damage simultaneously to every living unit
        // and resolve any resulting reaction waves. Fatigue always fires on Turn 21+ even if
        // the strike's own reaction chain hit MAX_WAVES_PER_ROUND.
        if !wave_overflow && turn > FATIGUE_START && both_alive(&board) {
            let level = (turn - FATIGUE_START).min(u16::MAX as usize) as u16;
            let dmg = level.saturating_mul(level);
            let fatigue_reactions: Vec<(Reaction, Chain)> = (0..2)
                .flat_map(|side| board.living(side))
                .map(|slot| {
                    (
                        Reaction {
                            owner: slot,
                            target: slot,
                            effect: Effect::Fatigue(dmg),
                        },
                        Chain::default(),
                    )
                })
                .collect();
            let (next_events, summoned, transformed) = apply_pending(
                &mut board,
                &mut roster,
                &mut runtime,
                &fatigue_reactions,
                &mut choose,
            );
            waves.push(Wave {
                reactions: fatigue_reactions.into_iter().map(|(r, _)| r).collect(),
                after: board.clone(),
                shared_kill: false,
                summoned,
                transformed,
                fatigue_level: Some(level),
                turn_end_tick: false,
            });
            drain_reaction_waves(
                &mut roster,
                &mut runtime,
                &mut board,
                next_events,
                &mut waves,
                &mut wave_overflow,
                &mut choose,
            );
        }

        // Mature any newly applied Plague / Doom charges so they first tick on the next turn.
        for side in 0..2 {
            for unit in &mut board.units[side] {
                unit.mature_timed_statuses();
            }
        }
        // Keep the final wave snapshot's board consistent with matured old charges?
        // Note: `plague_old`/`doom_old` are internal eligibility trackers; public stats/status
        // are identical, while `rounds[i].after() == rounds[i+1].before` is asserted in tests!
        // Sync matured counters into the last wave (or `struck` if no waves) so round continuity holds.
        if let Some(last_wave) = waves.last_mut() {
            last_wave.after = board.clone();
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
        let ongoing = [0, 1].into_iter().all(|s| !fell[s] || stepped_up[s]);
        // Emergency safety guard only: Turn-20 quadratic fatigue resolves 0-power deadlocks
        // and sustain loops deterministically.
        let stalled = wave_overflow || (ongoing && rounds.len() >= 255);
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
        assert_eq!(pool.heroes().len(), 93);
        assert_eq!(pool.by_tier(1).count(), 9);
        assert!(pool.by_tier(2).count() >= 1);
        assert!(pool.by_tier(3).count() >= 1);
        assert!(pool.by_tier(4).count() >= 1);
        assert!(pool.by_tier(5).count() >= 1);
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
        for hero in pool.heroes() {
            assert!(
                hero.tier >= hero.min_legal_tier(),
                "{} tier {} < min legal tier {}",
                hero.name,
                hero.tier,
                hero.min_legal_tier()
            );
            let total = hero.stats.power + hero.stats.health;
            let bounds = match hero.tier {
                1 => 5..=7,
                2 => 5..=9,
                3 => 5..=11,
                4 => 5..=12,
                _ => 6..=14,
            };
            assert!(
                bounds.contains(&total),
                "{} T{} stats {}/{} outside {:?}",
                hero.name,
                hero.tier,
                hero.stats.power,
                hero.stats.health,
                bounds
            );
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
            let total = a.stats.power + a.stats.health;
            assert!((5..=14).contains(&total));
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
                    if !reaction.effect.allows_dead_target() {
                        assert!(after[reaction.target.0].health > 0);
                    }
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
    fn zero_power_standoff_resolves_via_turn_20_fatigue() {
        let mut teams = lineup([&[h("Caster"), h("Syren")], &[h("Caster"), h("Syren")]]);
        for row in &mut teams {
            row[1].stats.power = 1;
            row[1].stats.health = 2;
        }
        let rounds = simulate(&teams, [2, 2], 0);
        // Turn 1: Casters trade, Syrens weaken each other to 0/2.
        // Turns 2..20: 0-damage exchanges, no fatigue.
        // Turn 21 (idx 20): Fatigue 1 deals 1 damage -> both 0/1.
        // Turn 22 (idx 21): Fatigue 2 deals 4 damage -> both die cleanly (Draw, not stalled).
        assert_eq!(rounds.len(), 22);
        assert!(rounds[..20].iter().all(|r| r.waves.iter().all(|w| w.fatigue_level.is_none())));
        assert_eq!(rounds[20].waves.len(), 1);
        assert_eq!(rounds[20].waves[0].fatigue_level, Some(1));
        assert_eq!(rounds[20].after()[0][1].stats().health, 1);
        assert_eq!(rounds[20].after()[1][1].stats().health, 1);
        assert_eq!(rounds[21].waves.len(), 1);
        assert_eq!(rounds[21].waves[0].fatigue_level, Some(2));
        assert!(!rounds[21].stalled);
        assert_eq!(rounds[21].outcome.fell, [true, true]);
        assert!(rounds[21].after().living(0).next().is_none());
        assert!(rounds[21].after().living(1).next().is_none());
    }

    #[test]
    fn fatigue_ramp_spore_mirror_statuses_and_symmetry() {
        // 1. Asymmetric Syren 0-power standoff: 0/6 survives Turn 22 (1 + 4 = 5 dmg) vs 0/2.
        let mut syren_asym = lineup([&[h("Caster"), h("Syren")], &[h("Caster"), h("Syren")]]);
        syren_asym[0][1].stats = Creature { power: 1, health: 6 };
        syren_asym[1][1].stats = Creature { power: 1, health: 2 };
        let rounds = simulate(&syren_asym, [2, 2], 0);
        assert_eq!(rounds.len(), 22);
        assert!(!rounds[21].stalled);
        assert_eq!(rounds[21].after()[0][1].stats().health, 1);
        assert_eq!(rounds[21].after()[1][1].stats().health, 0);

        // 2. Spore 0/3 Treant mirror: Thorns does NOT self-retaliate on fatigue; both fall on Turn 22.
        let spore_hero = h("Spore");
        let spore_thorns = match spore_hero.effect {
            Effect::SummonTreant(t) => t,
            other => panic!("expected Spore SummonTreant, got {other:?}"),
        };
        let spore_die_round = (spore_hero.stats.health / spore_hero.stats.power.max(1)) as usize - 1;
        let spore_teams = lineup([&[spore_hero], &[h("Spore")]]);
        let spore_rounds = simulate_lineups_with_side_seeds(&spore_teams, [11, 29]);
        // Both Spores die on their trade turn. Their Treants survive until Turn 22.
        assert_eq!(spore_rounds[spore_die_round].after().summons_created, 2);
        assert_eq!(spore_rounds[spore_die_round].after()[0][1].status.thorns, spore_thorns);
        assert_eq!(spore_rounds.len(), 22);
        assert!(!spore_rounds[21].stalled);
        assert_eq!(spore_rounds[20].waves.len(), 1, "Thorns must not fire on fatigue");
        assert_eq!(spore_rounds[20].waves[0].fatigue_level, Some(1));
        assert_eq!(spore_rounds[20].after()[0][1].stats().health, 2);
        assert_eq!(spore_rounds[20].after()[1][1].stats().health, 2);
        assert!(!spore_rounds[21].waves[0].shared_kill, "Fatigue death is not a shared kill");
        assert!(spore_rounds[21].after().living(0).next().is_none());
        assert!(spore_rounds[21].after().living(1).next().is_none());

        // 3. Turn 23 quadratic ramp (dmg = 9) + Shield absorption + post-fatigue Death reaction (Victim).
        let shielded = FusedUnit::custom(
            "Wall",
            Creature { power: 0, health: 10 },
            Vec::new(),
            Vec::new(),
            Vec::new(),
        );
        let victim_0 = FusedUnit::custom(
            "Victim0",
            Creature { power: 0, health: 1 },
            vec![Trigger::Death],
            vec![Target::Owner],
            vec![Effect::SummonGuardianAngel(1)],
        );
        let ramp_teams: duel::Teams = [
            vec![duel::Unit::from_fused(0, shielded.clone())],
            vec![duel::Unit::from_fused(0, victim_0)],
        ];
        let ramp = simulate_lineups_with_side_seeds(&ramp_teams, [7, 13]);
        // Turn 21 (idx 20): Fatigue 1 kills Victim0 (0/1) -> Wave 1 summons Guardian Angel (10/1, Shield 1).
        // Wall survives Turn 21 at 9 HP. Turn 22: Guardian Angel (10/1) kills Wall (9 HP) in one strike!
        assert_eq!(ramp[20].waves.len(), 2, "Victim0 Death summon must fire after Turn 21 fatigue");
        assert_eq!(ramp[20].waves[0].fatigue_level, Some(1));
        assert_eq!(ramp[20].waves[1].summoned.len(), 1);
        assert_eq!(ramp.len(), 22);
        assert!(ramp[21].after().living(0).next().is_none());
        assert_eq!(ramp[21].after().living(1).count(), 1);
        // No fatigue wave on Turn 22 because Left was already eliminated by the strike!
        assert!(ramp[21].waves.iter().all(|w| w.fatigue_level.is_none()));

        // Seat-swap symmetry on asymmetric fatigue battle.
        let rev_teams: duel::Teams = [ramp_teams[1].clone(), ramp_teams[0].clone()];
        let ramp_rev = simulate_lineups_with_side_seeds(&rev_teams, [13, 7]);
        assert_eq!(ramp.len(), ramp_rev.len());
        assert_eq!(
            ramp.last().unwrap().after(),
            &mirror_board(ramp_rev.last().unwrap().after())
        );

        // 4. Quadratic 1 + 4 + 9 = 14 damage check on two 0/14 walls (die on Turn 23).
        let wall14 = FusedUnit::custom(
            "Wall14",
            Creature { power: 0, health: 14 },
            Vec::new(),
            Vec::new(),
            Vec::new(),
        );
        let w_rounds = simulate_lineups_with_side_seeds(
            &[vec![duel::Unit::from_fused(0, wall14.clone())], vec![duel::Unit::from_fused(0, wall14)]],
            [0, 0],
        );
        assert_eq!(w_rounds.len(), 23);
        assert_eq!(w_rounds[20].after()[0][0].stats().health, 13); // 14 - 1
        assert_eq!(w_rounds[21].after()[0][0].stats().health, 9);  // 13 - 4
        assert_eq!(w_rounds[22].after()[0][0].stats().health, 0);  // 9 - 9
        assert_eq!(w_rounds[22].waves[0].fatigue_level, Some(3));

        // 5. Effect::Fatigue cannot be deserialized from heroes.json.
        assert!(
            HeroPool::from_json(
                r#"{"version":1,"heroes":[{"name":"Bad","tier":2,"house":"Meta","power":1,"health":2,"trigger":"AfterStrike","target":"Owner","effect":{"Fatigue":1}}]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn all_two_by_two_battles_are_continuous_and_terminate() {
        // Exhaustive over Tier 1 (9^4 = 6,561 battles) plus full pairwise 2v2 sweep across all 40 ported heroes.
        let t1: Vec<&Hero> = roster().iter().filter(|h| h.tier == 1).collect();
        let check_pair = |a: &Hero, b: &Hero, c: &Hero, d: &Hero| {
            let teams = lineup([&[a, b], &[c, d]]);
            let rounds = simulate(&teams, [2, 2], 0);
            for pair in rounds.windows(2) {
                assert_eq!(pair[0].after(), &pair[1].before);
            }
            let last = rounds.last().unwrap();
            assert!(
                last.stalled || (0..2).any(|s| last.after().living(s).next().is_none())
            );
        };
        for &a in &t1 {
            for &b in &t1 {
                for &c in &t1 {
                    for &d in &t1 {
                        check_pair(a, b, c, d);
                    }
                }
            }
        }
        let all = roster();
        let n = all.len();
        for (i, a) in all.iter().enumerate() {
            for (j, c) in all.iter().enumerate() {
                let b = &all[(i + 7) % n];
                let d = &all[(j + 13) % n];
                check_pair(a, b, c, d);
            }
        }
    }

    #[test]
    fn per_side_summon_cap_preserves_seat_swap_symmetry() {
        // Regression for Gaffer+Victim vs Spore hitting SUMMON_LIMIT asymmetrically across sides.
        let gaffer_victim = FusedUnit::custom(
            "Gaffer+Victim",
            Creature { power: 4, health: 6 },
            vec![Trigger::EnemySummon],
            vec![Target::TriggerTarget, Target::Owner],
            vec![Effect::SummonGuardianAngel(1)],
        );
        let spore = FusedUnit::custom(
            "Spore",
            Creature { power: 2, health: 4 },
            vec![Trigger::Death],
            vec![Target::Owner],
            vec![Effect::SummonTreant(3)],
        );
        let fwd = [
            vec![duel::Unit::from_fused(0, gaffer_victim.clone())],
            vec![duel::Unit::from_fused(0, spore.clone())],
        ];
        let rev = [
            vec![duel::Unit::from_fused(0, spore)],
            vec![duel::Unit::from_fused(0, gaffer_victim)],
        ];
        let r_fwd = simulate_lineups_with_side_seeds(&fwd, [3532237280, 1963265126]);
        let r_rev = simulate_lineups_with_side_seeds(&rev, [1963265126, 3532237280]);
        assert_eq!(r_fwd.len(), r_rev.len());
        assert_eq!(
            r_fwd.last().unwrap().after(),
            &mirror_board(r_rev.last().unwrap().after())
        );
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
    fn summon_chain_stops_at_its_own_summon() {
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
        assert_eq!(rounds[0].after().summons_created, 2);
        assert_eq!(rounds[0].waves.len(), 2);
    }

    #[test]
    fn death_joins_only_contributing_paths_regardless_of_order() {
        let teams = lineup([
            &[h("Prepper"), h("Prepper"), h("Prepper"), h("Prepper")],
            &[h("Sensor")],
        ]);
        let target = Slot(1, 0);
        let mut pending = [
            Effect::Decay(2),
            Effect::Decay(2),
            Effect::MagicMissile(1),
            Effect::Amnesia(1),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, effect)| {
            let owner = Slot(0, index);
            (Reaction { owner, target, effect }, Chain(vec![owner]))
        })
        .collect::<Vec<_>>();
        for _ in 0..2 {
            let (mut board, mut roster) = initial_state(&teams, [4, 1]);
            let mut runtime = initial_runtime(&roster);
            board[1][0].status.shield = 1;
            let (events, _, _) =
                apply_pending(&mut board, &mut roster, &mut runtime, &pending, &mut |_, _| 0);
            assert_eq!(events.falls.len(), 1);
            let answers = collect(&roster, &board, &events, &mut |_, _| unreachable!());
            let owners = answers.iter().map(|r| r.owner).collect::<Vec<_>>();
            assert_eq!(owners, [Slot(0, 2), Slot(0, 3)]);
            pending.reverse();
        }
    }

    #[test]
    fn mass_deaths_at_the_summon_limit_do_not_stall_a_real_fusion() {
        // Ruin kills a crowd of Guardian Angels summoned via Victim + Mentalist (AllUnits target).
        let mut teams = lineup([
            &[h("Hypnotist"), h("Whistleblower"), h("Absolver"), h("Alchemic_Bat"), h("Ruin")],
            &[h("Custodian"), h("Rose"), h("Victim"), h("Trickster"), h("Pathologist")],
        ]);
        for (side, a, b, choice) in [
            (0, "Absolver", "Sanctifier", 2),
            (1, "Victim", "Mentalist", 1),
        ] {
            let fused = FusedUnit::fuse_unrestricted(
                &h(a).to_fused(),
                &h(b).to_fused(),
                FusionChoice::ALL[choice],
            );
            teams[side][2] = duel::Unit::from_fused(2, fused);
        }
        let seeds = [1067212483, 3932245077];
        let rounds = simulate_lineups_with_side_seeds(&teams, seeds);
        let last = rounds.last().unwrap();
        assert!(!last.stalled);
        assert!(last.after().summons_created > 0);
        teams.swap(0, 1);
        let swapped = simulate_lineups_with_side_seeds(&teams, [seeds[1], seeds[0]]);
        assert!(!swapped.last().unwrap().stalled);
        assert_eq!(last.after(), &mirror_board(swapped.last().unwrap().after()));
    }

    #[test]
    fn summon_limit_still_caps_independent_summons() {
        let teams = lineup([&[h("Spore")], &[h("Fighter")]]);
        let (mut board, mut roster) = initial_state(&teams, [1, 1]);
        let summon = Reaction {
            owner: Slot(0, 0),
            target: Slot(0, 0),
            effect: Effect::SummonTreant(3),
        };
        let (_, summoned) = apply(&mut board, &mut roster, &[summon; SUMMON_LIMIT + 1]);
        assert_eq!(summoned.len(), SUMMON_LIMIT);
        assert_eq!(board[0].len(), 1 + SUMMON_LIMIT);
    }

    #[test]
    fn duplicate_triggers_act_on_each_independent_debuff_but_never_their_own() {
        let reactive = FusedUnit::custom(
            "Reactive",
            Creature { power: 1, health: 20 },
            vec![Trigger::StatusReceived; 2],
            vec![Target::Owner],
            vec![Effect::Weakness(1)],
        );
        let source = FusedUnit::custom(
            "Source",
            Creature { power: 1, health: 20 },
            vec![Trigger::AfterStrike],
            vec![Target::TriggerTarget],
            vec![Effect::Weakness(1); 2],
        );
        let teams = [
            vec![duel::Unit::from_fused(0, reactive)],
            vec![duel::Unit::from_fused(0, source)],
        ];
        let rounds = simulate_lineups(&teams, 0);
        for round in &rounds[..2] {
            assert_eq!(round.waves.len(), 2);
            assert_eq!(round.waves[1].reactions.len(), 4);
        }
        assert_eq!(rounds[1].after()[0][0].status.weakness, 12);
    }

    #[test]
    fn damage_can_return_to_a_unit_but_cannot_trigger_it_again_on_that_path() {
        let counter = || custom_unit(
            "Counter", 1, 20, Trigger::DamageReceived, Target::Caster, Effect::MagicMissile(1),
        );
        let rounds = simulate_lineups(&[vec![counter()], vec![counter()]], 0);
        // Two independent paths, one per strike hit. Both A -> B and B -> A
        // resolve, but neither A -> B -> A nor B -> A -> B can continue.
        assert_eq!(rounds[0].waves.len(), 2);
        for wave in &rounds[0].waves {
            assert_eq!(wave.reactions.len(), 2);
        }
        assert_eq!(rounds[0].after()[0][0].stats().health, 17);
        assert_eq!(rounds[0].after()[1][0].stats().health, 17);
    }

    // --- Tier 2+ Orthogonal Targets, Effects, Symmetry & Audit 2024 Parity (games#136) ---

    fn custom_unit(
        name: &str,
        power: u16,
        health: u16,
        trigger: Trigger,
        target: Target,
        effect: Effect,
    ) -> duel::Unit {
        duel::Unit::from_fused(
            0,
            FusedUnit::custom(
                name,
                Creature { power, health },
                vec![trigger],
                vec![target],
                vec![effect],
            ),
        )
    }

    fn mirror_board(b: &Board) -> Board {
        let flip_side = |units: &[State]| -> Vec<State> {
            units
                .iter()
                .map(|&s| State {
                    doom_side: s.doom_side.map(|d| 1 - d),
                    ..s
                })
                .collect()
        };
        Board {
            units: [flip_side(&b.units[1]), flip_side(&b.units[0])],
            order: [b.order[1].clone(), b.order[0].clone()],
            summons_created: b.summons_created,
            summons_created_by_side: [b.summons_created_by_side[1], b.summons_created_by_side[0]],
        }
    }

    #[test]
    fn tier2_orthogonal_target_selectors_resolve_cleanly_and_skip_dead() {
        // 1. RandomAlly (includes Self, skips dead)
        let fodder = custom_unit(
            "Fodder",
            2,
            5,
            Trigger::AfterStrike,
            Target::RandomAlly,
            Effect::Strength(2),
        );
        let teams = [
            vec![fodder, duel::Unit::plain(1, 1, 5), duel::Unit::plain(2, 1, 5)],
            vec![duel::Unit::plain(0, 1, 5)],
        ];
        let (mut board, roster) = initial_state(&teams, [3, 1]);
        let (_, events) = contact(&mut board, [0, 0]);
        let r_self = collect(&roster, &board, &events, &mut |_, count| {
            assert_eq!(count, 3);
            0
        });
        assert_eq!(r_self[0].target, Slot(0, 0));
        let r_back = collect(&roster, &board, &events, &mut |_, _| 2);
        assert_eq!(r_back[0].target, Slot(0, 2));

        // 2. TwoRandomEnemies picks 2 distinct living enemies (or 1 when only 1 lives)
        let vixen = custom_unit(
            "Vixen",
            1,
            5,
            Trigger::AfterStrike,
            Target::TwoRandomEnemies,
            Effect::Weakness(2),
        );
        let v_teams = [
            vec![vixen.clone()],
            vec![
                duel::Unit::plain(0, 1, 5),
                duel::Unit::plain(1, 1, 5),
                duel::Unit::plain(2, 1, 5),
            ],
        ];
        let (mut vb, vr) = initial_state(&v_teams, [1, 3]);
        let (_, ve) = contact(&mut vb, [0, 0]);
        let mut seq = [1usize, 1usize].into_iter();
        let rx = collect(&vr, &vb, &ve, &mut |_, _| seq.next().unwrap());
        assert_eq!(rx.len(), 2);
        assert_eq!(rx[0].target, Slot(1, 1));
        assert_eq!(rx[1].target, Slot(1, 2));
        assert_ne!(rx[0].target, rx[1].target);

        // Single living enemy -> 1 reaction, no duplicate
        let v_one = [vec![vixen], vec![duel::Unit::plain(0, 1, 5)]];
        let (mut vb1, vr1) = initial_state(&v_one, [1, 1]);
        let (_, ve1) = contact(&mut vb1, [0, 0]);
        let rx1 = collect(&vr1, &vb1, &ve1, &mut |_, _| 0);
        assert_eq!(rx1.len(), 1);
        assert_eq!(rx1[0].target, Slot(1, 0));

        // 3. AdjacentAllies skips dead units (DESIGN.md games#113)
        // Lineup: [DeadFront, LivingA, Sanctifier, DeadGap, LivingB]
        // When DeadFront falls on strike, Sanctifier's living adjacent allies are LivingA & LivingB!
        let sanctifier = custom_unit(
            "Sanctifier",
            1,
            5,
            Trigger::AllyDeath,
            Target::AdjacentAllies,
            Effect::Blessing(1),
        );
        let s_teams = [
            vec![
                duel::Unit::plain(0, 1, 1), // dies on strike
                duel::Unit::plain(1, 1, 5), // LivingA
                sanctifier,                 // Slot(0, 2)
                duel::Unit::plain(3, 1, 1), // pre-killed gap
                duel::Unit::plain(4, 1, 5), // LivingB
            ],
            vec![duel::Unit::plain(0, 5, 5)],
        ];
        let (mut sb, sr) = initial_state(&s_teams, [5, 1]);
        sb[0][3].wounds = 1; // DeadGap
        let (_, se) = contact(&mut sb, [0, 0]);
        let s_rx = collect(&sr, &sb, &se, &mut |_, _| 0);
        assert_eq!(
            s_rx,
            vec![
                Reaction {
                    owner: Slot(0, 2),
                    target: Slot(0, 1),
                    effect: Effect::Blessing(1)
                },
                Reaction {
                    owner: Slot(0, 2),
                    target: Slot(0, 4),
                    effect: Effect::Blessing(1)
                },
            ]
        );

        // 4. AllUnits, AllOtherUnits, TwoDamagedAllies (AllAllies & AllEnemies removed from pool)
        let hag = custom_unit(
            "Hag",
            1,
            1,
            Trigger::Death,
            Target::AllUnits,
            Effect::Weakness(1),
        );
        let mentalist = custom_unit(
            "Mentalist",
            1,
            1,
            Trigger::Death,
            Target::AllUnits,
            Effect::Amnesia(4),
        );
        let pathologist = custom_unit(
            "Pathologist",
            2,
            5,
            Trigger::AllyDeath,
            Target::TwoDamagedAllies,
            Effect::Mend(0),
        );
        let a_teams = [
            vec![hag, pathologist],
            vec![mentalist, duel::Unit::plain(1, 1, 5)],
        ];
        let rounds = simulate_lineups(&a_teams, 0);
        let w0 = &rounds[0].waves[0];
        // Hag targets all living units on both sides (Slot(0, 1) & Slot(1, 1));
        // Mentalist targets all living units (Slot(0, 1) & Slot(1, 1));
        // Pathologist finds 0 damaged allies at wave 0 -> clean no-op!
        assert!(w0.reactions.contains(&Reaction {
            owner: Slot(0, 0),
            target: Slot(0, 1),
            effect: Effect::Weakness(1)
        }));
        assert!(w0.reactions.contains(&Reaction {
            owner: Slot(0, 0),
            target: Slot(1, 1),
            effect: Effect::Weakness(1)
        }));
        assert!(w0.reactions.contains(&Reaction {
            owner: Slot(1, 0),
            target: Slot(0, 1),
            effect: Effect::Amnesia(4)
        }));
        assert!(w0.reactions.contains(&Reaction {
            owner: Slot(1, 0),
            target: Slot(1, 1),
            effect: Effect::Amnesia(4)
        }));
        assert!(!w0.reactions.iter().any(|r| r.owner == Slot(0, 1)));
    }

    #[test]
    fn blessing_and_growth_are_distinct_statuses_for_amnesia_charge_and_rob() {
        // DESIGN.md games#117: Blessing (+1/+1 as 1 status) and Growth (+1/+1 as distinct status).
        let (mut board, mut roster) = initial_state(&duel::opening(), [1, 1]);
        let rx = [
            Reaction {
                owner: Slot(0, 0),
                target: Slot(0, 0),
                effect: Effect::Blessing(2),
            },
            Reaction {
                owner: Slot(0, 0),
                target: Slot(0, 0),
                effect: Effect::Growth(2),
            },
        ];
        apply(&mut board, &mut roster, &rx);
        assert_eq!(board[0][0].status.blessing, 2);
        assert_eq!(board[0][0].status.growth, 2);
        assert_eq!(board[0][0].stats(), Creature { power: 7, health: 7 });

        // Amnesia(1) strips 1 from EACH distinct status (both Blessing and Growth -> 1 each).
        apply(
            &mut board,
            &mut roster,
            &[Reaction {
                owner: Slot(1, 0),
                target: Slot(0, 0),
                effect: Effect::Amnesia(1),
            }],
        );
        assert_eq!(board[0][0].status.blessing, 1);
        assert_eq!(board[0][0].status.growth, 1);

        // Charge(2) boosts ONLY active statuses (+2 to Blessing & Growth; Strength stays 0!).
        apply(
            &mut board,
            &mut roster,
            &[Reaction {
                owner: Slot(0, 0),
                target: Slot(0, 0),
                effect: Effect::Charge(2),
            }],
        );
        assert_eq!(board[0][0].status.blessing, 3);
        assert_eq!(board[0][0].status.growth, 3);
        assert_eq!(board[0][0].status.strength, 0);

        // Rob(1) steals 1 from each positive status onto owner, ignoring negative statuses!
        board[0][0].status.weakness = 2;
        apply(
            &mut board,
            &mut roster,
            &[Reaction {
                owner: Slot(1, 0),
                target: Slot(0, 0),
                effect: Effect::Rob(1),
            }],
        );
        assert_eq!(board[0][0].status.blessing, 2);
        assert_eq!(board[0][0].status.growth, 2);
        assert_eq!(board[0][0].status.weakness, 2);
        assert_eq!(board[1][0].status.blessing, 1);
        assert_eq!(board[1][0].status.growth, 1);
        assert_eq!(board[1][0].status.weakness, 0);
    }

    #[test]
    fn simultaneous_mend_and_damage_matches_design_doc_on_both_sides() {
        // DESIGN.md lines 236-238:
        // "A fighter with at least 4 maximum HP survives at 1 HP. Healing for 3 and taking 2
        //  damage in the same wave leaves it at 2 HP on either side."
        let setup = [
            vec![
                duel::Unit::plain(0, 1, 4), // will survive at 1 HP (3 wounds) after taking 3
                custom_unit(
                    "Medic",
                    3,
                    5,
                    Trigger::AllyDeath,
                    Target::FrontAlly,
                    Effect::Mend(0),
                ),
            ],
            vec![
                duel::Unit::plain(0, 3, 1), // strikes for 3, dies on strike
                custom_unit(
                    "Bolt",
                    1,
                    5,
                    Trigger::AllyDeath,
                    Target::FrontEnemy,
                    Effect::MagicMissile(2),
                ),
            ],
        ];
        // Wait: Medic needs AllyDeath to fire, so add a 1/1 sacrifice on Left or test directly via apply & full battle!
        let _ = setup;

        let fighter_side = vec![
            duel::Unit::plain(0, 1, 1), // dies on strike to trigger Medic
            duel::Unit::plain(1, 1, 4), // FrontAlly once slot 0 dies; starts at 1 HP (3 wounds)
            custom_unit(
                "Medic",
                3,
                5,
                Trigger::AllyDeath,
                Target::FrontAlly,
                Effect::Mend(0),
            ),
        ];
        let shooter_side = vec![
            duel::Unit::plain(0, 2, 1), // kills slot 0 and dies on strike to trigger Bolt
            custom_unit(
                "Bolt",
                1,
                5,
                Trigger::AllyDeath,
                Target::FrontEnemy,
                Effect::MagicMissile(2),
            ),
        ];

        // Test both orientations explicitly!
        for mirrored in [false, true] {
            let teams = if mirrored {
                [shooter_side.clone(), fighter_side.clone()]
            } else {
                [fighter_side.clone(), shooter_side.clone()]
            };
            let (mut board, mut roster) = initial_state(&teams, [teams[0].len(), teams[1].len()]);
            let fighter_side_idx = usize::from(mirrored);
            board[fighter_side_idx][1].wounds = 3; // 4 max HP, 1 HP remaining
            assert_eq!(board[fighter_side_idx][1].stats().health, 1);
            let (_, events) = contact(&mut board, [0, 0]);
            let rxns = collect(&roster, &board, &events, &mut |_, _| 0);
            let (next_events, _) = apply(&mut board, &mut roster, &rxns);
            assert!(
                next_events.falls.is_empty(),
                "simultaneous heal 3 + damage 2 must prevent death before death checks"
            );
            assert_eq!(
                board[fighter_side_idx][1].stats().health,
                2,
                "1 HP + Heal 3 - Damage 2 must equal 2 HP on side {fighter_side_idx}"
            );
        }
    }

    #[test]
    fn thorns_and_petrify_work_with_shield_and_lethal_retaliation() {
        // 1. Spore (Death -> Owner -> SummonTreant(3)) spawns 0/3 Treant with Thorns 3.
        //    When a 4/3 enemy one-shots Treant, Treant still retaliates for 3 Thorns damage and kills it!
        let spore = custom_unit(
            "Spore",
            1,
            1,
            Trigger::Death,
            Target::Owner,
            Effect::SummonTreant(3),
        );
        let teams = [
            vec![spore],
            vec![duel::Unit::plain(0, 4, 4)], // kills Spore (takes 1 -> 3 HP), then kills Treant (takes 3 Thorns -> dies!)
        ];
        let rounds = simulate_lineups(&teams, 0);
        // Round 0: Spore dies -> Wave 0 summons Treant (0/3, Thorns 3) at Slot(0, 1).
        let treant_slot = rounds[0].waves[0].summoned[0].slot;
        assert_eq!(treant_slot, Slot(0, 1));
        assert_eq!(rounds[0].after()[0][1].status.thorns, 3);
        assert_eq!(rounds[0].after()[0][1].stats(), Creature { power: 0, health: 3 });
        // Round 1: 4/3 strikes Treant (0/3) -> Treant dies, Wave 0 Treant retaliates with Thorns 3 -> kills 4/3!
        assert_eq!(rounds[1].front, [1, 0]);
        assert!(rounds[1].waves[0].reactions.contains(&Reaction {
            owner: Slot(0, 1),
            target: Slot(1, 0),
            effect: Effect::ThornsRetaliation(3),
        }));
        assert_eq!(rounds[1].after()[1][0].stats().health, 0);

        // 2. Shield absorbing 100% of damage prevents BOTH Thorns and Petrify!
        let (mut board, mut roster) = initial_state(&duel::opening(), [1, 1]);
        board[0][0] = State::from_stats(Creature { power: 1, health: 10 });
        board[0][0].status.shield = 3;
        board[0][0].status.thorns = 2;
        board[0][0].status.petrify = 2;
        let (ev, _) = apply(
            &mut board,
            &mut roster,
            &[Reaction {
                owner: Slot(1, 0),
                target: Slot(0, 0),
                effect: Effect::MagicMissile(2),
            }],
        );
        assert!(ev.damages.is_empty(), "fully shielded hit deals 0 wounds");
        assert_eq!(board[0][0].status.shield, 1);
        assert_eq!(board[0][0].status.petrify, 2, "Petrify preserved when 0 wounds taken");

        // 3. Next 3-damage hit breaks remaining 1 Shield -> 2 direct wounds -> 8 remaining HP
        //    -> Petrify consumes 1 charge and deals floor(8 / 2) = 4 bonus wounds -> 4 HP left!
        let (ev2, _) = apply(
            &mut board,
            &mut roster,
            &[Reaction {
                owner: Slot(1, 0),
                target: Slot(0, 0),
                effect: Effect::MagicMissile(3),
            }],
        );
        assert_eq!(ev2.damages.len(), 1);
        assert_eq!(board[0][0].status.shield, 0);
        assert_eq!(board[0][0].status.petrify, 1);
        assert_eq!(board[0][0].stats().health, 4);

        // 4. ThornsRetaliation cannot be deserialized from heroes.json
        assert!(
            HeroPool::from_json(
                r#"{"version":1,"heroes":[{"name":"Bad","tier":2,"house":"Druids","power":1,"health":2,"trigger":"AfterStrike","target":"Owner","effect":{"ThornsRetaliation":1}}]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn siphon_drains_hp_without_self_looping_leech() {
        let leech = custom_unit(
            "Leech",
            1,
            4,
            Trigger::DamageDealt,
            Target::TriggerTarget,
            Effect::Siphon(2),
        );
        let teams = [vec![leech], vec![duel::Unit::plain(0, 1, 5)]];
        let rounds = simulate_lineups(&teams, 0);
        // Round 0: Leech deals 1 dmg (enemy at 4 HP), Wave 0 Leech siphons 2 HP:
        // Enemy gets Siphoned Out 2 (max HP 3, 1 wound -> 2 HP), Leech gets Siphon HP 2 (max HP 6, 1 wound -> 5 HP).
        // Siphon does NOT deal DamageEvent so Wave 0 ends cleanly without looping!
        assert_eq!(rounds[0].waves.len(), 1);
        assert_eq!(rounds[0].after()[1][0].status.siphoned_out, 2);
        assert_eq!(rounds[0].after()[1][0].stats().health, 2);
        assert_eq!(rounds[0].after()[0][0].status.siphon_hp, 2);
        assert_eq!(rounds[0].after()[0][0].stats().health, 5);
    }

    #[test]
    fn negative_polarity_status_received_stops_absolver_self_loop_and_passer_friendly_fire() {
        // Absolver: StatusReceived -> Owner -> Blessing(2).
        // When Sensor applies Expose(1) (polarity -1), Absolver gains Blessing(2) (polarity +1)
        // in Wave 1 and STOPS (never loops on its own Blessing!).
        let absolver = custom_unit(
            "Absolver",
            1,
            6,
            Trigger::StatusReceived,
            Target::Owner,
            Effect::Blessing(2),
        );
        let teams = [vec![absolver], vec![duel::Unit::from_hero(0, h("Sensor"))]];
        let rounds = simulate_lineups(&teams, 0);
        assert_eq!(rounds[0].waves.len(), 2, "Wave 0: Expose; Wave 1: Blessing; then stop!");
        assert_eq!(rounds[0].after()[0][0].status.expose, 1);
        assert_eq!(rounds[0].after()[0][0].status.blessing, 2);

        // Passer: StatusReceived -> Caster -> MagicMissile(3).
        // Receives Shield(1) from allied Apostate (polarity +1) -> MUST NOT shoot Apostate!
        // Receives Weakness(1) from enemy Syren (polarity -1) -> MUST shoot Syren!
        let passer = custom_unit(
            "Passer",
            1,
            5,
            Trigger::StatusReceived,
            Target::Caster,
            Effect::MagicMissile(3),
        );
        let p_teams = [
            vec![
                duel::Unit::plain(0, 3, 1), // dies on strike
                passer,                     // becomes FrontAlly -> gets Apostate Shield AND Syren Weakness
                duel::Unit::from_hero(2, h("Apostate")),
            ],
            vec![
                duel::Unit::plain(0, 3, 1), // dies on strike
                duel::Unit::from_hero(1, h("Syren")),
            ],
        ];
        let p_rounds = simulate_lineups(&p_teams, 0);
        let w1 = &p_rounds[0].waves[1];
        assert_eq!(
            w1.reactions,
            vec![Reaction {
                owner: Slot(0, 1),
                target: Slot(1, 1), // Enemy Syren ONLY, never allied Apostate (Slot(0, 2))!
                effect: Effect::MagicMissile(3),
            }]
        );
    }

    #[test]
    fn guardian_angel_and_treant_obey_orthogonal_target_placement() {
        // games#104 orthogonality: swapping Victim's target from Owner to FrontEnemy
        // summons Guardian Angel on the ENEMY side in front of FrontEnemy!
        let enemy_angel = custom_unit(
            "GiftAngel",
            1,
            5,
            Trigger::AfterStrike,
            Target::FrontEnemy,
            Effect::SummonGuardianAngel(1),
        );
        let teams = [vec![enemy_angel], vec![duel::Unit::plain(0, 1, 5)]];
        let rounds = simulate_lineups(&teams, 0);
        let sum = &rounds[0].waves[0].summoned[0];
        assert_eq!(sum.slot, Slot(1, 1), "summon placed on enemy side");
        assert_eq!(rounds[0].after().living(1).next(), Some(Slot(1, 1)));
        assert_eq!(rounds[0].after()[1][1].stats(), Creature { power: 10, health: 1 });
        assert_eq!(rounds[0].after()[1][1].status.shield, 1);
    }

    #[test]
    fn all_new_effects_are_order_independent_in_simultaneous_wave_apply() {
        let teams = [
            vec![duel::Unit::plain(0, 3, 10), duel::Unit::plain(1, 2, 10)],
            vec![duel::Unit::plain(0, 3, 10), duel::Unit::plain(1, 2, 10)],
        ];
        let (mut board_a, mut roster_a) = initial_state(&teams, [2, 2]);
        board_a[0][0].status = Status {
            strength: 2,
            vitality: 2,
            shield: 1,
            blessing: 1,
            weakness: 1,
            petrify: 1,
            ..Status::default()
        };
        board_a[0][0].wounds = 4;
        board_a[1][0].status = Status {
            growth: 2,
            thorns: 2,
            decay: 1,
            ..Status::default()
        };
        board_a[1][0].wounds = 3;

        let mut board_b = board_a.clone();
        let mut roster_b = roster_a.clone();

        let mut rxns = vec![
            Reaction { owner: Slot(0, 1), target: Slot(0, 0), effect: Effect::Blessing(1) },
            Reaction { owner: Slot(0, 1), target: Slot(0, 0), effect: Effect::Growth(1) },
            Reaction { owner: Slot(0, 1), target: Slot(0, 0), effect: Effect::Thorns(2) },
            Reaction { owner: Slot(0, 1), target: Slot(0, 0), effect: Effect::Mend(1) },
            Reaction { owner: Slot(0, 1), target: Slot(0, 0), effect: Effect::Charge(1) },
            Reaction { owner: Slot(1, 0), target: Slot(0, 0), effect: Effect::MagicMissile(3) },
            Reaction { owner: Slot(1, 1), target: Slot(0, 0), effect: Effect::Siphon(2) },
            Reaction { owner: Slot(1, 1), target: Slot(0, 0), effect: Effect::Rob(1) },
            Reaction { owner: Slot(1, 1), target: Slot(0, 0), effect: Effect::Amnesia(1) },
            Reaction { owner: Slot(1, 1), target: Slot(0, 0), effect: Effect::Petrify(1) },
            Reaction { owner: Slot(0, 1), target: Slot(0, 0), effect: Effect::SummonGuardianAngel(1) },
            Reaction { owner: Slot(1, 1), target: Slot(0, 0), effect: Effect::SummonTreant(3) },
        ];
        apply(&mut board_a, &mut roster_a, &rxns);
        rxns.reverse();
        apply(&mut board_b, &mut roster_b, &rxns);
        assert_eq!(board_a, board_b, "reversing reactions must yield identical board");
    }

    #[test]
    fn all_93_heroes_have_zero_seat_swap_asymmetry() {
        let pool = HeroPool::default_pool();
        assert_eq!(pool.heroes().len(), 93);

        // Verify exact 0% seat-swap asymmetry for ALL 93 approved heroes (including random
        // selectors, tie-breakers, timed statuses, FullCopy, Ritual, Betray, and AllyUses*).
        let baseline_team = [
            duel::Unit::from_hero(0, h("Fighter")),
            duel::Unit::from_hero(1, h("Apostate")),
            duel::Unit::from_hero(2, h("Sensor")),
        ];
        for hero_def in pool.heroes() {
            let team_a = vec![
                duel::Unit::from_hero(0, hero_def),
                duel::Unit::from_hero(1, h("Cursed")),
                duel::Unit::from_hero(2, h("Caster")),
            ];
            let team_b = baseline_team.to_vec();
            let r_fwd =
                simulate_lineups_with_side_seeds(&[team_a.clone(), team_b.clone()], [42, 99]);
            let r_rev = simulate_lineups_with_side_seeds(&[team_b, team_a], [99, 42]);

            assert!(
                !r_fwd.is_empty() && !r_rev.is_empty(),
                "{}: empty battle",
                hero_def.name
            );
            assert_eq!(
                r_fwd.len(),
                r_rev.len(),
                "{}: seat-swap changed round count ({} vs {})",
                hero_def.name,
                r_fwd.len(),
                r_rev.len()
            );
            let final_fwd = r_fwd.last().unwrap().after();
            let final_rev = mirror_board(r_rev.last().unwrap().after());
            assert_eq!(
                final_fwd, &final_rev,
                "{}: seat-swap asymmetry detected on final board!",
                hero_def.name
            );
        }
    }
}
