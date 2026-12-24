//! Ability Chains unit & roster schema (`makscee/games#153`, `#154`, `#156`).
//!
//! Normal runs use the approved roster. The deterministic Walk has its own data.
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::LazyLock};

/// Production 4-tier hero quotas (`14 / 10 / 9 / 7`, total 40).
pub const TIER_QUOTAS: [usize; 4] = [14, 10, 9, 7];

/// Embedded minimal verification fixture roster (for Walk & unit tests only).
pub const WALK_FIXTURE_JSON: &str =
    include_str!("../../../../game/assets/data/chains_walk_fixture.json");

/// The ten Ability Chains prototype abilities / colors.
/// Each ability color stacks independently toward triples and cannot repeat in a chain.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum AbilityColor {
    MagicMissile,
    Ricochet,
    Plague,
    Shield,
    Betray,
    Swap,
    Feast,
    Summon,
    BoneCannon,
    Rebirth,
}

impl AbilityColor {
    pub const ALL: [Self; 10] = [
        Self::MagicMissile,
        Self::Ricochet,
        Self::Plague,
        Self::Shield,
        Self::Betray,
        Self::Swap,
        Self::Feast,
        Self::Summon,
        Self::BoneCannon,
        Self::Rebirth,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::MagicMissile => "Magic Missile",
            Self::Ricochet => "Ricochet",
            Self::Plague => "Plague",
            Self::Shield => "Shield",
            Self::Betray => "Betray",
            Self::Swap => "Swap",
            Self::Feast => "Feast",
            Self::Summon => "Summon",
            Self::BoneCannon => "Bone Cannon",
            Self::Rebirth => "Rebirth",
        }
    }

    pub const fn short_tag(self) -> &'static str {
        match self {
            Self::MagicMissile => "MM",
            Self::Ricochet => "Rc",
            Self::Plague => "Pl",
            Self::Shield => "Sh",
            Self::Betray => "Bt",
            Self::Swap => "Sw",
            Self::Feast => "Fe",
            Self::Summon => "Su",
            Self::BoneCannon => "BC",
            Self::Rebirth => "Rb",
        }
    }

    /// Canonical RGB accent color for cards, curves, and pills.
    pub const fn srgb(self) -> [u8; 3] {
        match self {
            Self::MagicMissile => [0x76, 0xC7, 0xFF],
            Self::Ricochet => [0x4D, 0xE6, 0xD8],
            Self::Plague => [0x88, 0xD6, 0x4E],
            Self::Shield => [0xF6, 0xC9, 0x4D],
            Self::Betray => [0xFF, 0x62, 0x7A],
            Self::Swap => [0xB3, 0x8A, 0xFF],
            Self::Feast => [0xE8, 0x54, 0x4B],
            Self::Summon => [0x58, 0xD4, 0x9C],
            Self::BoneCannon => [0xE6, 0xD7, 0xB8],
            Self::Rebirth => [0xFF, 0xB2, 0x6B],
        }
    }

    /// Concise human-readable continuation rule for fusion previews and tooltips.
    pub const fn continuation_summary(self) -> &'static str {
        match self {
            Self::MagicMissile => "on hit (even lethal or shielded) -> next link hits that target",
            Self::Ricochet => "on each 1-dmg hit -> next link fires on each struck target",
            Self::Plague => {
                "delayed -> when marked enemy dies, raised Skeleton's strike carries next link"
            }
            Self::Shield => {
                "delayed -> when Shield absorbs damage, bearer + attacker carry next link"
            }
            Self::Betray => "on each forced neighbor hit -> next link follows each struck neighbor",
            Self::Swap => "on each actual exchange -> next link follows the displaced pair",
            Self::Feast => {
                "delayed -> when an ally strikes prey and steals HP, that ally takes over"
            }
            Self::Summon => "on summon arrival -> summoned 1/X creature takes over as carrier",
            Self::BoneCannon => {
                "sacrifices friendly carrier -> fires shards (each hit continues; Rebirth can catch sacrifice)"
            }
            Self::Rebirth => "on actual return at X HP (once) -> returned unit carries next link",
        }
    }
}

/// Trigger half of a bound [`CastingCondition`].
/// Strike always resolves first; `AfterStrike` requires survival; no automatic opening cast.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum ConditionTrigger {
    AfterStrike,
    Death,
    AllyDeath,
    EnemyDeath,
    AllySummon,
    EnemySummon,
    DamageReceived,
    DamageDealt,
}

impl ConditionTrigger {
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
        }
    }
}

/// Target half of a bound [`CastingCondition`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum ConditionTarget {
    SelfUnit,
    Opponent,
    Killer,
    FallenAlly,
    FallenEnemy,
    FrontAlly,
    FrontEnemy,
    LastAlly,
    LastEnemy,
    RandomEnemy,
    RandomAlly,
    SummonedUnit,
    Summoner,
    Attacker,
    Victim,
    HighestHpEnemy,
    HighestPowerEnemy,
}

impl ConditionTarget {
    pub const fn name(self) -> &'static str {
        match self {
            Self::SelfUnit => "Self",
            Self::Opponent => "Opponent",
            Self::Killer => "Killer",
            Self::FallenAlly => "Fallen Ally",
            Self::FallenEnemy => "Fallen Enemy",
            Self::FrontAlly => "Front Ally",
            Self::FrontEnemy => "Front Enemy",
            Self::LastAlly => "Last Ally",
            Self::LastEnemy => "Last Enemy",
            Self::RandomEnemy => "Random Enemy",
            Self::RandomAlly => "Random Ally",
            Self::SummonedUnit => "Summoned Unit",
            Self::Summoner => "Summoner",
            Self::Attacker => "Attacker",
            Self::Victim => "Victim",
            Self::HighestHpEnemy => "Highest HP Enemy",
            Self::HighestPowerEnemy => "Highest Power Enemy",
        }
    }
}

/// One bound casting condition combining trigger and targeting.
/// Fusion keeps one parent's casting condition together with that parent's exact body.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct CastingCondition {
    pub trigger: ConditionTrigger,
    pub target: ConditionTarget,
}

impl CastingCondition {
    pub const fn new(trigger: ConditionTrigger, target: ConditionTarget) -> Self {
        Self { trigger, target }
    }

    pub fn label(self) -> String {
        format!("{} -> {}", self.trigger.name(), self.target.name())
    }
}

/// Optional fielded team-wide upgrade provided by a donor unit.
/// Remains active while the donor is fielded (including after fusion even when the other
/// parent's casting condition wins). Never transfers when a copy is consumed by stacking.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct TeamUpgrade {
    pub id: String,
    pub ability: AbilityColor,
    pub title: String,
    pub description: String,
    /// Additive strength bonus for the matching ability (Slices 2 & 3 may extend with richer modifiers).
    #[serde(default)]
    pub bonus_strength: u16,
}

/// Definition of one unfused hero in an Ability Chains roster.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainHero {
    pub name: String,
    /// Exact 2024 portrait visual name from `game/assets/visuals/`.
    pub portrait: String,
    /// Tier `1..=4`.
    pub tier: u8,
    pub power: u16,
    pub health: u16,
    pub condition: CastingCondition,
    pub ability: AbilityColor,
    pub strength: u16,
    #[serde(default)]
    pub upgrade: Option<TeamUpgrade>,
    #[serde(default)]
    pub standalone_note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct RosterFile {
    version: u32,
    #[serde(default)]
    kind: String,
    heroes: Vec<ChainHero>,
}

/// Loaded roster collection (either the verification Walk fixture or the production 40-hero pool).
#[derive(Clone, Debug)]
pub struct ChainRoster {
    pub kind: String,
    pub heroes: Vec<ChainHero>,
}

impl ChainRoster {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let parsed: RosterFile =
            serde_json::from_str(json).map_err(|e| format!("parse chains roster: {e}"))?;
        if parsed.heroes.is_empty() {
            return Err("chains roster must contain at least one hero".into());
        }
        let mut names = HashSet::new();
        for hero in &parsed.heroes {
            if !(1..=4).contains(&hero.tier) {
                return Err(format!(
                    "hero {} has invalid tier {} (expected 1..=4)",
                    hero.name, hero.tier
                ));
            }
            if hero.strength == 0 {
                return Err(format!("hero {} must have strength >= 1", hero.name));
            }
            if !names.insert(hero.name.as_str()) {
                return Err(format!("duplicate hero name {}", hero.name));
            }
            if let Some(ref up) = hero.upgrade
                && up.ability != hero.ability
            {
                return Err(format!(
                    "hero {} upgrade ability {:?} must match hero ability {:?}",
                    hero.name, up.ability, hero.ability
                ));
            }
        }
        Ok(Self {
            kind: parsed.kind,
            heroes: parsed.heroes,
        })
    }

    /// Strict validator for the production 40-hero roster (`14 / 10 / 9 / 7`, all 10 abilities in Tier 1).
    pub fn validate_production_40(&self) -> Result<(), String> {
        let mut counts = [0usize; 4];
        let mut tier1_abilities = HashSet::new();
        for h in &self.heroes {
            counts[(h.tier - 1) as usize] += 1;
            if h.tier == 1 {
                tier1_abilities.insert(h.ability);
            }
        }
        if counts != TIER_QUOTAS {
            return Err(format!(
                "expected 4-tier quotas {:?} (40 total), found {:?}",
                TIER_QUOTAS, counts
            ));
        }
        for ability in AbilityColor::ALL {
            if !tier1_abilities.contains(&ability) {
                return Err(format!(
                    "Tier 1 must include all 10 abilities; missing {:?}",
                    ability
                ));
            }
        }
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&ChainHero> {
        self.heroes.iter().find(|h| h.name == name)
    }

    pub fn by_tier(&self, tier: u8) -> impl Iterator<Item = &ChainHero> {
        self.heroes.iter().filter(move |h| h.tier == tier)
    }

    /// Return a tuned copy of this roster with per-hero printed strength overrides.
    /// Keeps individual hero strengths cleanly tunable without editing roster JSON.
    pub fn with_strength_overrides(
        &self,
        overrides: &std::collections::BTreeMap<String, u16>,
    ) -> Result<Self, String> {
        let mut tuned = self.clone();
        for (name, &strength) in overrides {
            if strength == 0 {
                return Err(format!("hero {name} must have strength >= 1"));
            }
            let Some(hero) = tuned.heroes.iter_mut().find(|h| h.name == *name) else {
                return Err(format!("unknown hero {name} in strength overrides"));
            };
            hero.strength = strength;
        }
        Ok(tuned)
    }
}

/// Approved Ability Chains roster for normal shops, bots and battles.
pub fn production_roster() -> &'static ChainRoster {
    static ROSTER: LazyLock<ChainRoster> = LazyLock::new(|| {
        let roster = ChainRoster::from_json(include_str!(
            "../../../../game/assets/data/chains_roster.json"
        ))
        .expect("valid embedded chains_roster.json");
        roster
            .validate_production_40()
            .expect("approved tier quotas and opening colors");
        roster
    });
    &ROSTER
}

static WALK_FIXTURE: LazyLock<ChainRoster> = LazyLock::new(|| {
    ChainRoster::from_json(WALK_FIXTURE_JSON).expect("valid embedded chains_walk_fixture.json")
});

/// Verification-only minimal roster for the Walk and unit tests.
pub fn walk_fixture_roster() -> &'static ChainRoster {
    &WALK_FIXTURE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chains::{ChainEconomy, ChainShop};

    #[test]
    fn production_pool_and_walk_have_separate_data() {
        let roster = production_roster();
        assert_eq!(roster.kind, "production");
        assert_eq!(walk_fixture_roster().kind, "walk_fixture");
        assert!(walk_fixture_roster().validate_production_40().is_err());
        assert_eq!(roster.get("Apostate").unwrap().health, 3);
        assert_eq!(walk_fixture_roster().get("Apostate").unwrap().health, 2);
        let mut shop = ChainShop::new(42, ChainEconomy::default(), roster);
        for size in [14, 14, 24, 24, 33, 33, 40] {
            assert_eq!(shop.eligible(roster).len(), size);
            assert!(!shop.is_walk_fixture);
            shop.advance(roster);
        }
    }

    #[test]
    fn approved_donors_boost_their_own_color() {
        use AbilityColor::*;
        let roster = production_roster();
        let mut donors = Vec::new();
        for hero in &roster.heroes {
            assert!(hero.health > 0 && hero.power > 0 && !hero.standalone_note.is_empty());
            if let Some(upgrade) = &hero.upgrade {
                assert_eq!(upgrade.bonus_strength, 1);
                assert_eq!(upgrade.ability, hero.ability);
                donors.push((hero.name.as_str(), hero.tier, hero.ability));
            }
        }
        assert_eq!(
            donors,
            [
                ("Fruiter", 2, Summon),
                ("Enhancer", 3, MagicMissile),
                ("Master", 4, Plague),
                ("Bloodthinner", 4, Feast),
            ]
        );
    }
}
