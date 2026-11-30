//! The Foundation card set (games#18): 12 cards Maks picked after a 4-round council,
//! their auras and tokens, as plain data the battle engine (slice 3) reads.
//!
//! Each card's `idea_text` is what the card prints (in the `rich_text` markup); its
//! `abilities` say the same thing as data. Rulings that sit outside any one card live in
//! `DESIGN.md` → "Foundation cards".

use bevy::prelude::*;

use crate::battle as engine;

/// The five philosophical colors of Arena of Ideas.
/// Regular cards belong to one color; combined cards smoothly blend two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardColor {
    /// Order, Light, Resolve — protection, shields, buffs, formation.
    Gold,
    /// Fury, Spark, Momentum — aggression, burst, tempo, reckless power.
    Crimson,
    /// Mind, Mirror, Precision — copying, disruption, timing, rule-bending.
    Cobalt,
    /// Growth, Wild, Abundance — scaling, summoning, multiplying, evolution.
    Emerald,
    /// Void, Pact, Entropy — death triggers, sacrifice, drain, decay.
    Violet,
}

impl CardColor {
    /// Deep archival print ink for the card's marbled outer border (linear RGBA).
    pub fn ink_linear(self) -> Vec4 {
        let c = match self {
            CardColor::Gold => Color::srgb(0.45, 0.34, 0.14),
            CardColor::Crimson => Color::srgb(0.46, 0.11, 0.12),
            CardColor::Cobalt => Color::srgb(0.11, 0.22, 0.42),
            CardColor::Emerald => Color::srgb(0.08, 0.31, 0.20),
            CardColor::Violet => Color::srgb(0.28, 0.11, 0.39),
        };
        let lin = c.to_linear();
        Vec4::new(lin.red, lin.green, lin.blue, 1.0)
    }

    /// Rich gem accent used for the mono-color divider emblem (linear RGBA).
    pub fn accent_linear(self) -> Vec4 {
        let c = match self {
            CardColor::Gold => Color::srgb(0.84, 0.66, 0.24),
            CardColor::Crimson => Color::srgb(0.82, 0.20, 0.18),
            CardColor::Cobalt => Color::srgb(0.22, 0.56, 0.88),
            CardColor::Emerald => Color::srgb(0.18, 0.68, 0.38),
            CardColor::Violet => Color::srgb(0.62, 0.26, 0.84),
        };
        let lin = c.to_linear();
        Vec4::new(lin.red, lin.green, lin.blue, 1.0)
    }

    pub fn index(self) -> f32 {
        match self {
            CardColor::Gold => 0.0,
            CardColor::Crimson => 1.0,
            CardColor::Cobalt => 2.0,
            CardColor::Emerald => 3.0,
            CardColor::Violet => 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    One,
    Two,
    Three,
}

impl Tier {
    pub fn roman(self) -> &'static str {
        match self {
            Tier::One => "I",
            Tier::Two => "II",
            Tier::Three => "III",
        }
    }
}

// ---------------------------------------------------------------------------
// Ideas as data
// ---------------------------------------------------------------------------

/// When an ability fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// Always on ("Strikes twice.").
    Passive,
    /// Once, before round 1; resolves in lane order, yours first in each lane.
    StartOfBattle,
    /// At the start of each round from `first` to `last` (inclusive), also while covered.
    StartOfRounds { first: u32, last: u32 },
    /// This unit dies; resolves before other cards hear the death.
    OnDeath,
    /// Another of your units dies.
    AllyDies,
    /// One of the enemy's units dies.
    EnemyDies,
}

/// How often an ability may fire. Start of battle shares round 1's once-per-round use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Unlimited,
    OncePerRound,
}

/// Where a summon goes. Every summon covers whatever is already in that lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)] // they read like the card text
pub enum Place {
    /// On my own lane's stack, covering me: it fights, I keep my idea.
    InFrontOfMe,
    /// My lane (I just died there).
    InMyLane,
    /// The lane of the unit whose death fired the trigger.
    InItsLane,
}

/// Whose idea a copy takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyFrom {
    /// The front enemy in my lane at Start of battle.
    OppositeEnemy,
    /// The ally whose death fired the trigger.
    DeadAlly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Wolf,
    Dragon,
    Skeleton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuraId {
    Shield,
    Armor,
    Vengeance,
}

/// What an ability does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Each of my strikes happens twice, each with normal targeting.
    StrikesTwice,
    /// Add a lane aura with `charges` to my lane.
    AddLaneAura { aura: AuraId, charges: u8 },
    /// Add a team aura to my row; `while_alive` ends it when I die, else it lasts the battle.
    AddTeamAura { aura: AuraId, while_alive: bool },
    /// Damage (not a strike) to the front enemy in my lane, if any.
    DamageOppositeEnemy { amount: u8 },
    /// Summon a token. `copy_idea`: it takes the dead unit's copyable idea (a plain token
    /// if there is none). `strikes_twice`: the token strikes twice.
    Summon {
        token: Token,
        place: Place,
        copy_idea: bool,
        strikes_twice: bool,
    },
    /// Copy a copyable printed idea; mine is replaced. Nothing copyable: nothing happens
    /// and I keep my own. A copied Start of battle idea fires at once.
    CopyIdea { from: CopyFrom },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ability {
    pub trigger: Trigger,
    pub limit: Limit,
    pub effect: Effect,
}

const fn ability(trigger: Trigger, effect: Effect) -> Ability {
    Ability {
        trigger,
        limit: Limit::Unlimited,
        effect,
    }
}

const fn once_per_round(trigger: Trigger, effect: Effect) -> Ability {
    Ability {
        trigger,
        limit: Limit::OncePerRound,
        effect,
    }
}

// ---------------------------------------------------------------------------
// Auras
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuraKind {
    /// `◈`, tucked under a lane; spends charges and stays when the lane empties.
    Lane,
    /// `✦`, a banner on the left flank; covers your whole row.
    Team,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuraEffect {
    /// Blocks the next strike on a unit in this lane; uses 1 charge. Applies before Armor.
    /// Ability damage (Archer) is not a strike and goes past it.
    BlockNextStrike,
    /// Strikes on your units deal `by` less, never below `min`.
    ReduceStrikes { by: u8, min: u8 },
    /// When one of your units dies, your units gain `pwr` PWR (limited as given).
    PwrWhenOneDies { pwr: u8, limit: Limit },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuraDef {
    pub id: AuraId,
    /// Shown uppercase with its glyph (`◈ SHIELD`).
    pub name: &'static str,
    pub kind: AuraKind,
    pub effect: AuraEffect,
    /// Ink of its tab or banner: the color of the cards that make it.
    pub color: CardColor,
    /// Reminder copy (rich-text markup) for the aura's tab or banner.
    pub text: &'static str,
}

pub const AURAS: [AuraDef; 3] = [
    AuraDef {
        id: AuraId::Shield,
        name: "Shield",
        kind: AuraKind::Lane,
        effect: AuraEffect::BlockNextStrike,
        color: CardColor::Gold,
        text: "Blocks the next strike on a unit in this lane. Uses 1 charge.",
    },
    AuraDef {
        id: AuraId::Armor,
        name: "Armor",
        kind: AuraKind::Team,
        effect: AuraEffect::ReduceStrikes { by: 1, min: 1 },
        color: CardColor::Gold,
        text: "Strikes on your units deal [d:1 less damage] (min 1).",
    },
    AuraDef {
        id: AuraId::Vengeance,
        name: "Vengeance",
        kind: AuraKind::Team,
        effect: AuraEffect::PwrWhenOneDies {
            pwr: 1,
            limit: Limit::OncePerRound,
        },
        color: CardColor::Violet,
        text: "[t:When one of your units dies (once per round):] your units gain [p:+1 PWR].",
    },
];

/// An aura by the name the engine gives it.
pub fn aura_named(name: &str) -> Option<&'static AuraDef> {
    AURAS.iter().find(|a| a.name == name)
}

pub fn aura(id: AuraId) -> &'static AuraDef {
    AURAS
        .iter()
        .find(|a| a.id == id)
        .expect("every AuraId has a def")
}

// ---------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CardDef {
    pub name: &'static str,
    pub tier: Tier,
    pub primary: CardColor,
    /// Present for combined dual-color cards.
    pub secondary: Option<CardColor>,
    /// Parent names shown on the divider for combined cards (e.g. "MIMIC × NECROMANCER").
    pub lineage: Option<&'static str>,
    /// Card copy in the `rich_text` markup.
    pub idea_text: &'static str,
    /// The same idea as data, for the engine. Empty for tokens.
    pub abilities: &'static [Ability],
    pub pwr: u8,
    pub hp: u8,
    pub author: &'static str,
    pub shader_path: &'static str,
    pub paper_seed: f32,
}

impl CardDef {
    pub fn is_combined(&self) -> bool {
        self.secondary.is_some()
    }

    /// Only a printed idea that copies nothing itself can be copied or inherited, so copies
    /// never chain (no Lich-vs-Lich Skeleton trading). Tokens have no idea to pass on.
    #[cfg(test)]
    pub fn is_copyable(&self) -> bool {
        !self.abilities.is_empty()
            && self.abilities.iter().all(|a| {
                !matches!(
                    a.effect,
                    Effect::CopyIdea { .. }
                        | Effect::Summon {
                            copy_idea: true,
                            ..
                        }
                )
            })
    }
}

const BY: &str = "by @maks";

#[allow(clippy::too_many_arguments)] // one row of the card table
const fn card(
    name: &'static str,
    tier: Tier,
    primary: CardColor,
    pwr: u8,
    hp: u8,
    idea_text: &'static str,
    abilities: &'static [Ability],
    shader_path: &'static str,
    paper_seed: f32,
) -> CardDef {
    CardDef {
        name,
        tier,
        primary,
        secondary: None,
        lineage: None,
        idea_text,
        abilities,
        pwr,
        hp,
        author: BY,
        shader_path,
        paper_seed,
    }
}

const fn summon(token: Token, place: Place) -> Effect {
    Effect::Summon {
        token,
        place,
        copy_idea: false,
        strikes_twice: false,
    }
}

const ROUNDS_1_TO_3: Trigger = Trigger::StartOfRounds { first: 1, last: 3 };

/// The 12 Foundation cards, in tray order (grouped by the mechanic each one teaches).
pub fn foundation_cards() -> Vec<CardDef> {
    use CardColor::*;
    use Tier::*;
    vec![
        // Lane aura
        card(
            "Knight",
            One,
            Gold,
            1,
            2,
            "[t:Start of battle:] Add [la:Shield ×2] to my lane.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::AddLaneAura {
                        aura: AuraId::Shield,
                        charges: 2,
                    },
                )]
            },
            "shaders/portraits/knight.wgsl",
            1.7,
        ),
        // Team auras
        card(
            "Captain",
            Two,
            Gold,
            1,
            4,
            "[t:Start of battle:] Add [ta:Armor] to your team while I live.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::AddTeamAura {
                        aura: AuraId::Armor,
                        while_alive: true,
                    },
                )]
            },
            "shaders/portraits/captain.wgsl",
            2.9,
        ),
        card(
            "Reaper",
            Two,
            Violet,
            1,
            3,
            "[t:Start of battle:] Add [ta:Vengeance] to your team.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::AddTeamAura {
                        aura: AuraId::Vengeance,
                        while_alive: false,
                    },
                )]
            },
            "shaders/portraits/reaper.wgsl",
            3.8,
        ),
        // Summon onto a stack; works while covered
        card(
            "Beastmaster",
            Two,
            Emerald,
            1,
            2,
            "[t:Start of rounds 1–3:] Summon a 1/1 Wolf in front of me.",
            const {
                &[ability(
                    ROUNDS_1_TO_3,
                    summon(Token::Wolf, Place::InFrontOfMe),
                )]
            },
            "shaders/portraits/beastmaster.wgsl",
            5.1,
        ),
        // On death
        card(
            "Dragon Egg",
            One,
            Emerald,
            0,
            2,
            "[t:On death:] Summon a 3/2 Dragon in my lane.",
            const {
                &[ability(
                    Trigger::OnDeath,
                    summon(Token::Dragon, Place::InMyLane),
                )]
            },
            "shaders/portraits/dragon_egg.wgsl",
            6.4,
        ),
        // Ally death
        card(
            "Necromancer",
            Two,
            Violet,
            2,
            3,
            "[t:When an ally dies (once per round):] Summon a 1/1 Skeleton in its lane.",
            const {
                &[once_per_round(
                    Trigger::AllyDies,
                    summon(Token::Skeleton, Place::InItsLane),
                )]
            },
            "shaders/portraits/necromancer.wgsl",
            7.2,
        ),
        // Copy an idea
        card(
            "Mimic",
            Two,
            Cobalt,
            2,
            3,
            "[t:Start of battle:] Copy the opposite enemy's idea.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::CopyIdea {
                        from: CopyFrom::OppositeEnemy,
                    },
                )]
            },
            "shaders/portraits/mimic.wgsl",
            7.9,
        ),
        card(
            "Apprentice",
            Two,
            Cobalt,
            2,
            4,
            "[t:When an ally with an idea dies:] Copy its idea, replacing mine.",
            const {
                &[ability(
                    Trigger::AllyDies,
                    Effect::CopyIdea {
                        from: CopyFrom::DeadAlly,
                    },
                )]
            },
            "shaders/portraits/apprentice.wgsl",
            9.3,
        ),
        // Multi-strike / tempo
        card(
            "Dual Wielder",
            One,
            Crimson,
            2,
            2,
            "[t:Strikes twice.]",
            const { &[ability(Trigger::Passive, Effect::StrikesTwice)] },
            "shaders/portraits/dual_wielder.wgsl",
            4.3,
        ),
        card(
            "Archer",
            One,
            Crimson,
            2,
            2,
            "[t:Start of battle:] Deal [d:1 damage] to the opposite enemy.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::DamageOppositeEnemy { amount: 1 },
                )]
            },
            "shaders/portraits/archer.wgsl",
            10.6,
        ),
        // Fusions
        CardDef {
            secondary: Some(Violet),
            lineage: Some("MIMIC × NECROMANCER"),
            ..card(
                "Lich",
                Three,
                Cobalt,
                2,
                3,
                "[t:When an enemy dies (once per round):] Summon a 1/1 Skeleton in front of me with its idea.",
                const {
                    &[once_per_round(
                        Trigger::EnemyDies,
                        Effect::Summon {
                            token: Token::Skeleton,
                            place: Place::InFrontOfMe,
                            copy_idea: true,
                            strikes_twice: false,
                        },
                    )]
                },
                "shaders/portraits/lich.wgsl",
                19.4,
            )
        },
        CardDef {
            secondary: Some(Crimson),
            lineage: Some("BEASTMASTER × DUAL WIELDER"),
            ..card(
                "Pack Leader",
                Three,
                Emerald,
                1,
                3,
                "[t:Start of rounds 1–3:] Summon a 1/1 Wolf in front of me. It strikes twice.",
                const {
                    &[ability(
                        ROUNDS_1_TO_3,
                        Effect::Summon {
                            token: Token::Wolf,
                            place: Place::InFrontOfMe,
                            copy_idea: false,
                            strikes_twice: true,
                        },
                    )]
                },
                "shaders/portraits/pack_leader.wgsl",
                21.8,
            )
        },
    ]
}

/// A token's card: no idea of its own, so nothing to copy or inherit.
pub fn token_card(token: Token) -> CardDef {
    let (name, color, pwr, hp, shader, seed) = match token {
        Token::Wolf => (
            "Wolf",
            CardColor::Emerald,
            1,
            1,
            "shaders/portraits/wolf.wgsl",
            12.5,
        ),
        Token::Dragon => (
            "Dragon",
            CardColor::Emerald,
            3,
            2,
            "shaders/portraits/dragon.wgsl",
            13.7,
        ),
        Token::Skeleton => (
            "Skeleton",
            CardColor::Violet,
            1,
            1,
            "shaders/portraits/skeleton.wgsl",
            14.9,
        ),
    };
    card(name, Tier::One, color, pwr, hp, "", &[], shader, seed)
}

pub const TOKENS: [Token; 3] = [Token::Wolf, Token::Dragon, Token::Skeleton];

// ---------------------------------------------------------------------------
// The engine's view (src/battle.rs)
// ---------------------------------------------------------------------------

fn engine_aura(id: AuraId, charges: Option<u32>, while_alive: bool) -> engine::AuraSpec {
    let def = aura(id);
    let (hooks, once) = match def.effect {
        AuraEffect::BlockNextStrike => (vec![engine::AuraHook::Absorb], false),
        AuraEffect::ReduceStrikes { by, min } => (
            vec![engine::AuraHook::Reduce {
                by: by as i32,
                min: min as i32,
            }],
            false,
        ),
        AuraEffect::PwrWhenOneDies { pwr, limit } => (
            vec![engine::AuraHook::Rally {
                when: engine::AuraWhen::AllyDeath,
                pwr: pwr as i32,
                hp: 0,
            }],
            limit == Limit::OncePerRound,
        ),
    };
    let mut spec = engine::AuraSpec::new(def.name, charges, hooks);
    if while_alive {
        spec = spec.while_alive();
    }
    if once {
        spec = spec.once_per_round();
    }
    spec
}

fn engine_trigger(t: Trigger) -> Option<engine::Trigger> {
    Some(match t {
        Trigger::Passive => return None,
        Trigger::StartOfBattle => engine::Trigger::StartOfBattle,
        Trigger::StartOfRounds { .. } => engine::Trigger::StartOfRound,
        Trigger::OnDeath => engine::Trigger::OnDeath,
        Trigger::AllyDies => engine::Trigger::AllyDeath,
        Trigger::EnemyDies => engine::Trigger::EnemyDeath,
    })
}

/// The card a summoned unit shows: its token, saying "Strikes twice." when it does
/// (a Pack Leader's Wolf; a Beastmaster's stays blank).
pub fn summon_card(name: &str, strikes: u32) -> Option<CardDef> {
    let mut def = TOKENS.map(token_card).into_iter().find(|d| d.name == name)?;
    if strikes >= 2 {
        def.idea_text = "Strikes twice.";
    }
    Some(def)
}

pub fn token_spec(token: Token, strikes_twice: bool) -> engine::UnitSpec {
    let c = token_card(token);
    engine::UnitSpec::new(c.name, c.pwr as i32, c.hp as i32).strikes(if strikes_twice {
        2
    } else {
        1
    })
}

impl CardDef {
    /// The card as the battle engine reads it: every line of its idea, with its round
    /// window and once-per-round limit. Rulings that sit outside one card live in `DESIGN.md`.
    pub fn unit_spec(&self) -> engine::UnitSpec {
        let mut spec = engine::UnitSpec::new(self.name, self.pwr as i32, self.hp as i32);
        for a in self.abilities {
            if a.effect == Effect::StrikesTwice {
                spec = spec.strikes(2);
                continue;
            }
            let Some(trigger) = engine_trigger(a.trigger) else {
                continue;
            };
            let effect = match a.effect {
                Effect::StrikesTwice => unreachable!("handled above"),
                Effect::AddLaneAura { aura, charges } => engine::Effect::AddLaneAura {
                    aura: engine_aura(aura, Some(charges as u32), false),
                    place: engine::LanePlace::Mine,
                },
                Effect::AddTeamAura { aura, while_alive } => engine::Effect::AddTeamAura {
                    aura: engine_aura(aura, None, while_alive),
                    place: engine::TeamPlace::Mine,
                },
                Effect::DamageOppositeEnemy { amount } => engine::Effect::Damage {
                    to: engine::Target::Opposite,
                    amount: amount as i32,
                },
                Effect::Summon {
                    token,
                    place,
                    copy_idea,
                    strikes_twice,
                } => engine::Effect::Summon {
                    unit: Box::new(token_spec(token, strikes_twice)),
                    inherit: if copy_idea {
                        engine::Inherit::Printed
                    } else {
                        engine::Inherit::No
                    },
                    at: match place {
                        Place::InFrontOfMe | Place::InMyLane => engine::SummonAt::MyLane,
                        Place::InItsLane => engine::SummonAt::SubjectLane,
                    },
                },
                Effect::CopyIdea { from } => engine::Effect::CopyIdea {
                    from: match from {
                        CopyFrom::OppositeEnemy => engine::Target::Opposite,
                        CopyFrom::DeadAlly => engine::Target::Subject,
                    },
                    mode: engine::CopyMode::ReplacePrinted,
                },
            };
            spec = spec.with(trigger, effect);
            if let Trigger::StartOfRounds { first, last } = a.trigger {
                spec = spec.rounds(first, last);
            }
            if a.limit == Limit::OncePerRound {
                spec = spec.once_per_round();
            }
        }
        spec
    }
}

/// The walk's fixed enemy team, by index into `foundation_cards()`; lane 5 stays empty:
/// Dual Wielder, Lich, Necromancer, Knight.
pub const ENEMY_TEAM: [Option<usize>; 5] = [Some(8), Some(10), Some(5), Some(0), None];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn by_name(name: &str) -> CardDef {
        foundation_cards()
            .into_iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("no card {name}"))
    }

    #[test]
    fn roman_numerals_are_clean() {
        assert_eq!(Tier::One.roman(), "I");
        assert_eq!(Tier::Two.roman(), "II");
        assert_eq!(Tier::Three.roman(), "III");
    }

    #[test]
    fn twelve_cards_two_per_color_and_two_fusions_of_real_parents() {
        let cards = foundation_cards();
        assert_eq!(cards.len(), 12);
        let mut per_color: HashMap<CardColor, usize> = HashMap::new();
        for c in cards.iter().filter(|c| !c.is_combined()) {
            *per_color.entry(c.primary).or_default() += 1;
        }
        assert_eq!(per_color.len(), 5);
        assert!(per_color.values().all(|&n| n == 2), "{per_color:?}");

        let names: HashSet<String> = cards.iter().map(|c| c.name.to_uppercase()).collect();
        let fusions: Vec<&CardDef> = cards.iter().filter(|c| c.is_combined()).collect();
        assert_eq!(fusions.len(), 2);
        for f in fusions {
            assert_eq!(f.tier, Tier::Three, "{}", f.name);
            let (a, b) = f
                .lineage
                .unwrap()
                .split_once(" × ")
                .expect("PARENT × PARENT");
            assert!(
                names.contains(a) && names.contains(b),
                "{}: {a} × {b}",
                f.name
            );
            let colors = |n: &str| {
                cards
                    .iter()
                    .find(|c| c.name.to_uppercase() == n)
                    .unwrap()
                    .primary
            };
            assert_eq!(
                (f.primary, f.secondary),
                (colors(a), Some(colors(b))),
                "{}",
                f.name
            );
        }
    }

    #[test]
    fn the_set_covers_every_foundation_mechanic() {
        let all: Vec<Ability> = foundation_cards()
            .iter()
            .flat_map(|c| c.abilities.iter().copied())
            .collect();
        let has = |f: &dyn Fn(&Ability) -> bool| all.iter().any(f);
        assert!(
            has(&|a| matches!(a.effect, Effect::AddLaneAura { .. })),
            "lane aura"
        );
        assert!(
            has(&|a| matches!(a.effect, Effect::AddTeamAura { .. })),
            "team aura"
        );
        assert!(
            has(&|a| matches!(a.trigger, Trigger::StartOfRounds { .. })
                && matches!(
                    a.effect,
                    Effect::Summon {
                        place: Place::InFrontOfMe,
                        ..
                    }
                )),
            "summon onto a stack, working while covered"
        );
        assert!(has(&|a| a.trigger == Trigger::OnDeath), "on death");
        assert!(has(&|a| a.trigger == Trigger::AllyDies), "ally death");
        assert!(
            has(&|a| matches!(a.effect, Effect::CopyIdea { .. })),
            "idea copy"
        );
        assert!(
            has(&|a| matches!(
                a.effect,
                Effect::Summon {
                    copy_idea: true,
                    ..
                }
            )),
            "inherited idea"
        );
        assert!(has(&|a| a.effect == Effect::StrikesTwice), "multi-strike");
        assert!(
            has(&|a| matches!(a.effect, Effect::DamageOppositeEnemy { .. })),
            "tempo"
        );
    }

    #[test]
    fn copy_ideas_and_tokens_cannot_be_copied() {
        for name in ["Mimic", "Apprentice", "Lich"] {
            assert!(!by_name(name).is_copyable(), "{name}");
        }
        for t in TOKENS {
            let c = token_card(t);
            assert!(c.abilities.is_empty() && c.idea_text.is_empty() && !c.is_copyable());
        }
        for name in [
            "Knight",
            "Archer",
            "Dragon Egg",
            "Pack Leader",
            "Necromancer",
        ] {
            assert!(by_name(name).is_copyable(), "{name}");
        }
    }

    #[test]
    fn death_and_summon_loops_are_bounded() {
        // A summon that hears deaths must be once per round, and no token carries an idea,
        // so one death can never chain into endless summons.
        for c in foundation_cards() {
            for a in c.abilities {
                if matches!(a.trigger, Trigger::AllyDies | Trigger::EnemyDies)
                    && matches!(a.effect, Effect::Summon { .. })
                {
                    assert_eq!(a.limit, Limit::OncePerRound, "{}", c.name);
                }
                if let Trigger::StartOfRounds { first, last } = a.trigger {
                    assert!(
                        first >= 1 && last - first < 3,
                        "{}: bounded summons",
                        c.name
                    );
                }
            }
        }
    }

    #[test]
    fn every_aura_on_a_card_is_named_in_its_copy_with_the_right_glyph() {
        for c in foundation_cards() {
            for a in c.abilities {
                let (id, tag) = match a.effect {
                    Effect::AddLaneAura { aura, .. } => (aura, "la"),
                    Effect::AddTeamAura { aura, .. } => (aura, "ta"),
                    _ => continue,
                };
                let def = aura(id);
                let want_kind = if tag == "la" {
                    AuraKind::Lane
                } else {
                    AuraKind::Team
                };
                assert_eq!(def.kind, want_kind, "{}", c.name);
                assert!(
                    c.idea_text.contains(&format!("[{tag}:{}", def.name)),
                    "{} names {} in its copy",
                    c.name,
                    def.name
                );
            }
        }
        for a in AURAS {
            assert!(
                !crate::rich_text::plain_text(a.text).contains('['),
                "{:?}",
                a.id
            );
        }
    }

    #[test]
    fn card_copy_is_valid_markup_and_short() {
        for c in foundation_cards() {
            let text = crate::rich_text::plain_text(c.idea_text);
            assert!(
                !text.contains('['),
                "{}: unparsed markup in {text:?}",
                c.name
            );
            let words = text.split_whitespace().count();
            assert!(words <= 18, "{}: {words} words", c.name);
            assert!(
                !text.to_lowercase().contains("top"),
                "{}: say 'in front of'",
                c.name
            );
        }
    }

    #[test]
    fn every_card_and_token_has_a_portrait_shader() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let cards = foundation_cards().into_iter().chain(TOKENS.map(token_card));
        for c in cards {
            assert!(
                root.join(c.shader_path).is_file(),
                "{}: {}",
                c.name,
                c.shader_path
            );
        }
    }

    #[test]
    fn the_engine_reads_every_card_and_foundation_teams_fight_to_an_end() {
        let cards = foundation_cards();
        let spec = |n: &str| by_name(n).unit_spec();
        assert_eq!(spec("Dual Wielder").strikes, 2);
        assert_eq!(spec("Knight").abilities.len(), 1);
        let lich = spec("Lich");
        assert_eq!(lich.abilities[0].trigger, engine::Trigger::EnemyDeath);
        assert!(lich.abilities[0].once_per_round);
        assert_eq!(spec("Beastmaster").abilities[0].rounds, Some((1, 3)));
        match &spec("Pack Leader").abilities[0].effect {
            engine::Effect::Summon { unit, .. } => {
                assert_eq!((unit.name.as_str(), unit.strikes), ("Wolf", 2))
            }
            other => panic!("Pack Leader summons, got {other:?}"),
        }

        let team = |idx: [usize; 5]| -> engine::Team { idx.map(|i| Some(cards[i].unit_spec())) };
        let lineups = [
            ([0, 1, 2, 3, 4], [5, 6, 7, 8, 9]),
            ([8, 9, 10, 11, 0], [3, 4, 5, 6, 7]),
            ([11, 3, 5, 7, 2], [10, 1, 8, 4, 6]),
        ];
        for (you, enemy) in lineups {
            let b = engine::fight(&team(you), &team(enemy));
            assert!(b.rounds <= engine::MAX_ROUNDS, "{you:?} vs {enemy:?}");
        }
        let knight_alone: engine::Team = [Some(spec("Knight")), None, None, None, None];
        let b = engine::fight(&knight_alone, &team([8, 9, 10, 11, 0]));
        assert!(b.events.iter().any(|e| matches!(e,
            engine::BattleEvent::AuraAdded { aura, charges_after: Some(2), .. } if aura == "Shield")));
    }

    #[test]
    fn enemy_team_points_at_real_cards() {
        let n = foundation_cards().len();
        assert!(ENEMY_TEAM.iter().flatten().all(|&i| i < n));
        assert!(
            ENEMY_TEAM.iter().any(|s| s.is_none()),
            "one empty socket stays visible"
        );
        assert_eq!(foundation_cards()[ENEMY_TEAM[1].unwrap()].name, "Lich");
    }

    #[test]
    fn a_pack_leader_wolf_says_it_strikes_twice_and_a_beastmaster_wolf_stays_blank() {
        let spec = |n: &str| by_name(n).unit_spec();
        let summoned_wolf = |leader: &str| -> CardDef {
            let you: engine::Team = [Some(spec(leader)), None, None, None, None];
            let dummy = engine::UnitSpec::new("Dummy", 0, 99);
            let enemy: engine::Team = [Some(dummy), None, None, None, None];
            let b = engine::fight(&you, &enemy);
            b.events
                .iter()
                .find_map(|e| match e {
                    engine::BattleEvent::Summoned { unit, strikes, .. } if unit.name == "Wolf" => {
                        summon_card(&unit.name, *strikes)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{leader} summons a Wolf"))
        };
        assert_eq!(summoned_wolf("Pack Leader").idea_text, "Strikes twice.");
        assert_eq!(summoned_wolf("Beastmaster").idea_text, "");
    }
}
