//! Shared library for Arena of Ideas (`arena-of-ideas` & `arena_server`).
//!
//! Exposes the 3×3 Flip-Reveal Chain Grid modules ([`grid_cards`], [`grid_combat`],
//! [`grid_lint`], [`grid_run`]) and the rewired [`async_pvp`] backend (`makscee/games#50`).

pub mod async_pvp;
pub mod grid_cards;
pub mod grid_combat;
pub mod grid_lint;
pub mod grid_run;

#[allow(dead_code)]
pub mod rich_text;

#[allow(dead_code)]
pub mod cards;

// Minimal transitional type shims strictly for untouched `src/cards.rs` (owned by Slice 3,
// which deletes `src/cards.rs` alongside these shims). Legacy `src/battle*` and `src/run*`
// engines have been deleted in Slice 2 (`makscee/games#52`).
#[allow(dead_code, clippy::enum_variant_names)]
mod battle {
    pub const MAX_ROUNDS: u32 = 30;
    pub type Team = [Option<UnitSpec>; 5];

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AuraWhen {
        AllyDeath,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum AuraHook {
        Absorb,
        Thorns(i32),
        Empower(i32),
        Reduce { by: i32, min: i32 },
        Rally { when: AuraWhen, pwr: i32, hp: i32 },
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AuraSpec {
        pub name: String,
        pub charges: Option<u32>,
        pub hooks: Vec<AuraHook>,
        pub while_alive: bool,
        pub once_per_round: bool,
    }

    impl AuraSpec {
        pub fn new(name: &str, charges: Option<u32>, hooks: Vec<AuraHook>) -> Self {
            Self {
                name: name.to_string(),
                charges,
                hooks,
                while_alive: false,
                once_per_round: false,
            }
        }
        pub fn while_alive(mut self) -> Self {
            self.while_alive = true;
            self
        }
        pub fn once_per_round(mut self) -> Self {
            self.once_per_round = true;
            self
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Trigger {
        Passive,
        StartOfBattle,
        StartOfRound,
        OnStrike,
        OnKill,
        OnStepUp,
        LeftStrikes,
        RightStrikes,
        OnDeath,
        AllyDeath,
        EnemyDeath,
        AnyDeath,
        OnShieldBlock { team_wide: bool },
        OnThornsHit,
        OnFriendlyLaneAuraFired,
        OnArmorReduce,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Condition {
        Always,
        WhileBuried,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Target {
        Me,
        Above,
        AllAbove,
        AllBelow,
        TopOfMyLane,
        MyTeam,
        Opposite,
        OppositeBelow,
        Left,
        Subject,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LanePlace {
        Mine,
        Left,
        Adjacent,
        Opposite,
        OppositeAndRight,
        AttackerLane,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TeamPlace {
        Mine,
        Theirs,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Inherit {
        No,
        Printed,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SummonAt {
        MyLane,
        RightLane,
        SubjectLane,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CopyMode {
        ReplacePrinted,
        StealPrinted,
        AppendPrinted { max_gained: u8, bind_source: bool },
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Effect {
        AddLaneAura { aura: AuraSpec, place: LanePlace },
        RechargeFriendlyAuras { charges: u32, place: LanePlace, all_lanes: bool },
        AddTeamAura { aura: AuraSpec, place: TeamPlace },
        ReduceEnemyFaceStrikes { by: i32 },
        ThornsUsesMyPwr,
        Damage { to: Target, amount: i32 },
        DamageOppositeAndBelow { front: i32, below: i32 },
        Buff { to: Target, pwr: i32, hp: i32 },
        DamagePlayer { to: TeamPlace, amount: i32 },
        DamagePlayerPerDeadAlly { per_dead_ally: i32, max: i32 },
        HealPlayer { to: TeamPlace, amount: i32 },
        DestroyAboveAndEmpower { pwr: i32, enemy_hp_damage: i32 },
        DestroySelf,
        StrikeAgain,
        Summon { unit: Box<UnitSpec>, inherit: Inherit, at: SummonAt },
        CopyIdea { from: Target, mode: CopyMode },
        BoundLeftStrikeDamageOpposite { amount: i32 },
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AbilitySpec {
        pub trigger: Trigger,
        pub effect: Effect,
        pub condition: Condition,
        pub once_per_round: bool,
        pub max_per_round: Option<u32>,
        pub rounds: Option<(u32, u32)>,
        pub specific_rounds: Option<(u32, u32)>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct UnitSpec {
        pub name: String,
        pub pwr: i32,
        pub hp: i32,
        pub strikes: u32,
        pub abilities: Vec<AbilitySpec>,
    }

    impl UnitSpec {
        pub fn new(name: &str, pwr: i32, hp: i32) -> Self {
            Self {
                name: name.to_string(),
                pwr,
                hp,
                strikes: 1,
                abilities: Vec::new(),
            }
        }
        pub fn strikes(mut self, n: u32) -> Self {
            self.strikes = n;
            self
        }
        pub fn with(mut self, trigger: Trigger, effect: Effect) -> Self {
            self.abilities.push(AbilitySpec {
                trigger,
                effect,
                condition: Condition::Always,
                once_per_round: false,
                max_per_round: None,
                rounds: None,
                specific_rounds: None,
            });
            self
        }
        pub fn when(mut self, condition: Condition) -> Self {
            if let Some(last) = self.abilities.last_mut() {
                last.condition = condition;
            }
            self
        }
        pub fn rounds(mut self, first: u32, last: u32) -> Self {
            if let Some(a) = self.abilities.last_mut() {
                a.rounds = Some((first, last));
            }
            self
        }
        pub fn specific_rounds(mut self, first: u32, second: u32) -> Self {
            if let Some(a) = self.abilities.last_mut() {
                a.specific_rounds = Some((first, second));
            }
            self
        }
        pub fn once_per_round(mut self) -> Self {
            if let Some(a) = self.abilities.last_mut() {
                a.once_per_round = true;
            }
            self
        }
        pub fn max_per_round(mut self, n: u32) -> Self {
            if let Some(a) = self.abilities.last_mut() {
                a.max_per_round = Some(n);
            }
            self
        }
    }

    #[derive(Debug, Clone)]
    pub struct SummonedUnit {
        pub name: String,
    }

    #[derive(Debug, Clone)]
    pub enum BattleEvent {
        AuraAdded { aura: String, charges_after: Option<u32> },
        Summoned { unit: SummonedUnit, strikes: u32 },
    }

    #[derive(Debug, Clone)]
    pub struct Battle {
        pub rounds: u32,
        pub events: Vec<BattleEvent>,
    }

    pub fn fight(you: &Team, enemy: &Team) -> Battle {
        let mut events = Vec::new();
        for u in you.iter().chain(enemy.iter()).flatten() {
            for a in &u.abilities {
                match &a.effect {
                    Effect::AddLaneAura { aura, .. } => {
                        events.push(BattleEvent::AuraAdded {
                            aura: aura.name.clone(),
                            charges_after: aura.charges,
                        });
                    }
                    Effect::Summon { unit, .. } => {
                        events.push(BattleEvent::Summoned {
                            unit: SummonedUnit {
                                name: unit.name.clone(),
                            },
                            strikes: unit.strikes,
                        });
                    }
                    _ => {}
                }
            }
        }
        Battle { rounds: 1, events }
    }
}

#[allow(dead_code)]
mod run {
    use super::battle::UnitSpec;

    #[derive(Debug, Clone)]
    pub struct CatalogCard {
        pub id: String,
        pub name: String,
        pub tier: u8,
        pub is_fusion: bool,
        pub spec: UnitSpec,
        pub awoken_spec: Option<UnitSpec>,
    }

    impl CatalogCard {
        pub fn base(id: &str, name: &str, tier: u8, spec: UnitSpec) -> Self {
            Self {
                id: id.to_string(),
                name: name.to_string(),
                tier,
                is_fusion: false,
                spec,
                awoken_spec: None,
            }
        }
        pub fn fusion(id: &str, name: &str, tier: u8, spec: UnitSpec) -> Self {
            Self {
                id: id.to_string(),
                name: name.to_string(),
                tier,
                is_fusion: true,
                spec,
                awoken_spec: None,
            }
        }
        pub fn with_awoken_spec(mut self, spec: UnitSpec) -> Self {
            self.awoken_spec = Some(spec);
            self
        }
    }

    #[derive(Debug, Clone)]
    pub struct FusionRecipe {
        pub parent_a: String,
        pub parent_b: String,
        pub result: String,
    }

    impl FusionRecipe {
        pub fn new(a: &str, b: &str, r: &str) -> Self {
            Self {
                parent_a: a.to_string(),
                parent_b: b.to_string(),
                result: r.to_string(),
            }
        }
    }

    #[derive(Debug, Clone)]
    pub struct CardCatalog {
        pub cards: Vec<CatalogCard>,
        pub fusions: Vec<FusionRecipe>,
    }

    impl CardCatalog {
        pub fn new(cards: Vec<CatalogCard>, fusions: Vec<FusionRecipe>) -> Self {
            Self { cards, fusions }
        }
        pub fn max_shop_tier(&self) -> u8 {
            self.cards
                .iter()
                .filter(|c| !c.is_fusion)
                .map(|c| c.tier)
                .max()
                .unwrap_or(1)
        }
        pub fn validate(&self) -> Result<(), Vec<String>> {
            if self.cards.is_empty() {
                return Err(vec!["empty catalog".into()]);
            }
            Ok(())
        }
    }
}
