//! Starter Card Set & Seed Fusion Graph for Arena of Ideas v6 Pure Mode (games#28):
//! 20 base cards (4 per color across Tiers I–III) + 10 curated dual-color fusions
//! (all 10 color pairs across Tiers II–IV) + 5 auras + 3 tokens, settled with Maks
//! after a 4-round 3-provider council.
//!
//! Each card's `idea_text` (and each base card's `AwokenSpec::idea_text`) is what the card
//! prints in `rich_text` markup; its `abilities` describe the exact same idea as plain data
//! for the deterministic battle/run engine (`src/battle.rs`, `src/run.rs`, `src/pure_mode.rs`).
//! Full Pure Mode combat rulings live in `DESIGN.md` → "Pure Mode Starter Card Set".

use crate::{battle as engine, run};

/// The five philosophical colors of Arena of Ideas.
/// Regular cards belong to one color; curated fusion cards blend two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum CardColor {
    /// Order, Light, Resolve — protection, shields, buffs, formation.
    #[serde(alias = "Gold")]
    Solar,
    /// Fury, Spark, Momentum — aggression, burst, tempo, reckless power.
    Crimson,
    /// Mind, Mirror, Precision — copying, disruption, timing, rule-bending.
    Cobalt,
    /// Growth, Wild, Abundance — scaling, summoning, multiplying, evolution.
    Emerald,
    /// Void, Pact, Entropy — death triggers, sacrifice, drain, decay, power at a price.
    Violet,
}

impl CardColor {
    /// Rich gem accent used for aura tabs and banners (sRGB `[r, g, b]`).
    pub fn accent_srgb(self) -> [f32; 3] {
        match self {
            CardColor::Solar => [0.84, 0.66, 0.24],
            CardColor::Crimson => [0.82, 0.20, 0.18],
            CardColor::Cobalt => [0.22, 0.56, 0.88],
            CardColor::Emerald => [0.18, 0.68, 0.38],
            CardColor::Violet => [0.62, 0.26, 0.84],
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            CardColor::Solar => "solar",
            CardColor::Crimson => "crimson",
            CardColor::Cobalt => "cobalt",
            CardColor::Emerald => "emerald",
            CardColor::Violet => "violet",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    One,
    Two,
    Three,
    Four,
}

impl Tier {
    pub fn num(self) -> u8 {
        match self {
            Tier::One => 1,
            Tier::Two => 2,
            Tier::Three => 3,
            Tier::Four => 4,
        }
    }

    pub fn roman(self) -> &'static str {
        match self {
            Tier::One => "I",
            Tier::Two => "II",
            Tier::Three => "III",
            Tier::Four => "IV",
        }
    }
}

// ---------------------------------------------------------------------------
// Ideas as data
// ---------------------------------------------------------------------------

/// When an ability fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// Always on ("Strikes twice.", "Strikes 3 times.", "While I live: …").
    Passive,
    /// Once, before turn 1; copy/steal resolves in Sub-phase 0, other setup in Sub-phase 1.
    StartOfBattle,
    /// At the start of each combat turn from `first` to `last` (inclusive), also while buried.
    StartOfTurns { first: u32, last: u32 },
    /// At the start of two specific combat turns (e.g., Awoken Enchanter: turns 1 and 3).
    StartOfSpecificTurns { first: u32, second: u32 },
    /// When this unit strikes an opposing unit (positive landed strike damage).
    OnUnitStrike,
    /// When this unit kills an opposing unit with a strike.
    OnKill,
    /// When the unit immediately above me dies and I step up to the front of my lane.
    OnStepUp,
    /// When the front ally in the lane to my left strikes.
    LeftAllyStrikes,
    /// When the front ally in the lane to my right strikes.
    RightAllyStrikes,
    /// When this unit dies; resolves before external ally/enemy death triggers.
    OnDeath,
    /// When another unit on my side dies.
    AllyDies,
    /// When a unit on the enemy side dies.
    EnemyDies,
    /// When a `◈ SHIELD` in my lane (or any friendly lane if `team_wide`) blocks a strike.
    OnShieldBlock { team_wide: bool },
    /// When a `◈ THORNS` in my lane hits an attacker.
    OnThornsHit,
    /// When any friendly `◈` lane aura fires in my lane.
    OnFriendlyLaneAuraFired,
    /// When `✦ ARMOR` reduces positive strike damage on a friendly unit.
    OnArmorReduce,
}

/// How often an ability may fire per combat turn. Start of battle shares Turn 1's use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Unlimited,
    OncePerTurn,
    TwicePerTurn,
}

/// Spatial target scope for buffs, damage, and destruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Me,
    /// The unit immediately above me in my lane.
    AboveMe,
    /// Every unit above me in my lane.
    AllAboveMe,
    /// Every unit below me in my lane.
    AllBelowMe,
    /// The current front unit of my lane (includes me if I front the lane).
    FrontAllyHere,
    /// Every living ally on my side.
    MyTeam,
    /// The front enemy in the opposite lane.
    OppositeEnemy,
    /// The enemy immediately below the opposite front enemy.
    OppositeEnemyBelow,
}

/// Which lane(s) receive a lane aura or recharge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneTarget {
    /// My lane (`here`).
    Here,
    /// My lane and both adjacent friendly lanes (`left` and `right`).
    HereAndAdjacent,
    /// My lane and the friendly lane to my left.
    HereAndLeft,
    /// The opposite enemy lane.
    OppositeEnemy,
    /// The opposite enemy lane and the enemy lane to its right (`lane + 1`).
    OppositeAndRightEnemy,
    /// The lane of the attacking enemy that triggered the reaction.
    AttackerLane,
}

/// Where a summon drops (every summon lands on the front of the target lane's stack).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum Place {
    /// Front of my lane (`here`).
    Here,
    /// Front of my lane and the friendly lane to my right.
    HereAndRight,
    /// Front of the lane of the unit whose death fired the trigger.
    InItsLane,
}

/// Whose printed idea a copy/steal takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyFrom {
    /// The front enemy in my lane at Start of battle (Sub-phase 0).
    OppositeEnemy,
    /// The front ally in the lane to my left at Start of battle (Sub-phase 0).
    LeftAlly,
    /// The ally whose death fired the trigger.
    DeadAlly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Wolf,
    Dragon,
    Skeleton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AuraId {
    Shield,
    Thorns,
    Hex,
    Armor,
    Vengeance,
}

/// What an ability does, expressed as pure data for the engine and Slice 4 wiring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Uncopyable combat trait: unit strikes `times` per beat (2 or 3).
    MultiStrike { times: u8 },
    /// Add a `◈` lane aura with `charges` to `lane`.
    AddLaneAura {
        aura: AuraId,
        charges: u8,
        lane: LaneTarget,
    },
    /// Add `+charges` to existing active friendly `◈` auras in `lane` (never creates new auras).
    RechargeFriendlyAuras {
        charges: u8,
        lane: LaneTarget,
        all_lanes: bool,
    },
    /// Add a `✦` team aura to my row; `while_alive` ends it when I die.
    AddTeamAura { aura: AuraId, while_alive: bool },
    /// While I live, positive enemy face strikes deal `by` less damage (min 1).
    ReduceEnemyFaceStrikes { by: u8 },
    /// While I live, `◈ THORNS` in my lane deals damage equal to my live PWR.
    ThornsUsesMyPwr,
    /// Non-strike damage to `target` (fizzles if target is absent).
    Damage { target: Scope, amount: u8 },
    /// Buff `target` by `+pwr/+hp`.
    Buff { target: Scope, pwr: i8, hp: i8 },
    /// Deal `amount` damage directly to enemy Battle HP (subject to global 4/turn cap).
    DamageEnemyPlayer { amount: u8 },
    /// Deal `per_dead_ally` damage to enemy Battle HP per ally dead this battle, capped at `max`.
    DamageEnemyPlayerPerDeadAlly { per_dead_ally: u8, max: u8 },
    /// Restore `amount` Battle HP (clamped at 10).
    HealBattleHp { amount: u8 },
    /// Steal `amount` Battle HP from enemy player (deal `amount` + restore `amount`, max 10).
    StealBattleHp { amount: u8 },
    /// Destroy the ally immediately above me; if an ally was destroyed, gain `+pwr` and deal
    /// `enemy_hp_damage` to the enemy player.
    DestroyAboveAndEmpower { pwr: i8, enemy_hp_damage: u8 },
    /// Destroy myself (firing my own `OnDeath`).
    DestroySelf,
    /// Perform one extra strike immediately.
    StrikeAgain,
    /// Summon `count` token(s) with explicit stats and optional special traits.
    Summon {
        token: Token,
        pwr: u8,
        hp: u8,
        count: u8,
        place: Place,
        copy_idea: bool,
        strikes_twice: bool,
        kill_enemy_hp_damage: u8,
    },
    /// Copy or steal a copyable printed idea.
    /// - `steal`: removes the idea from the enemy source for this battle (Sub-phase 0).
    /// - `keep_mine`: appends instead of replacing (`max_gained` caps gained ideas).
    CopyIdea {
        from: CopyFrom,
        steal: bool,
        keep_mine: bool,
        max_gained: u8,
    },
    /// Battle Mage follow-up: if my Start-of-battle copy succeeded, when that left ally strikes,
    /// deal `amount` non-strike damage to the opposite enemy.
    BoundLeftStrikeDamageOpposite { amount: u8 },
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

const fn once_per_turn(trigger: Trigger, effect: Effect) -> Ability {
    Ability {
        trigger,
        limit: Limit::OncePerTurn,
        effect,
    }
}

const fn twice_per_turn(trigger: Trigger, effect: Effect) -> Ability {
    Ability {
        trigger,
        limit: Limit::TwicePerTurn,
        effect,
    }
}

// ---------------------------------------------------------------------------
// Auras (5 total: 3 Lane · 2 Team)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuraKind {
    /// `◈`, tucked under a lane; spends charges and lingers on empty lanes.
    Lane,
    /// `✦`, a banner on the left flank; covers your whole row.
    Team,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuraEffect {
    /// Blocks the next positive strike on a unit in this lane; uses 1 charge.
    BlockNextStrike,
    /// When an enemy strikes this lane (even if empty), deal `damage` to it; uses 1 charge.
    RetaliateOnStrike { damage: u8 },
    /// Next strike from this lane deals `by` less damage (min 0); uses 1 charge.
    WeakenOutgoingStrike { by: u8 },
    /// Strikes on your units deal `by` less, never below `min`.
    ReduceStrikes { by: u8, min: u8 },
    /// When one of your units dies, your team gains `pwr` PWR (limited as given).
    PwrWhenOneDies { pwr: u8, limit: Limit },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuraDef {
    pub id: AuraId,
    /// Shown uppercase with its glyph (`◈ SHIELD`, `◈ THORNS`, `◈ HEX`, `✦ ARMOR`, `✦ VENGEANCE`).
    pub name: &'static str,
    pub kind: AuraKind,
    pub effect: AuraEffect,
    /// Ink of its tab or banner: the color of the cards that make it.
    pub color: CardColor,
    /// Reminder copy (rich-text markup) for the aura's tab or banner.
    pub text: &'static str,
}

pub const AURAS: [AuraDef; 5] = [
    AuraDef {
        id: AuraId::Shield,
        name: "Shield",
        kind: AuraKind::Lane,
        effect: AuraEffect::BlockNextStrike,
        color: CardColor::Solar,
        text: "Blocks the next positive strike on a unit in this lane. Uses 1 charge.",
    },
    AuraDef {
        id: AuraId::Thorns,
        name: "Thorns",
        kind: AuraKind::Lane,
        effect: AuraEffect::RetaliateOnStrike { damage: 1 },
        color: CardColor::Emerald,
        text: "When an enemy strikes this lane (even if empty), deal [d:1 damage] to it. Uses 1 charge.",
    },
    AuraDef {
        id: AuraId::Hex,
        name: "Hex",
        kind: AuraKind::Lane,
        effect: AuraEffect::WeakenOutgoingStrike { by: 2 },
        color: CardColor::Cobalt,
        text: "The next strike from this lane deals [d:2 less damage] (min 0). Uses 1 charge.",
    },
    AuraDef {
        id: AuraId::Armor,
        name: "Armor",
        kind: AuraKind::Team,
        effect: AuraEffect::ReduceStrikes { by: 1, min: 1 },
        color: CardColor::Solar,
        text: "Strikes on your units deal [d:1 less damage] (min 1).",
    },
    AuraDef {
        id: AuraId::Vengeance,
        name: "Vengeance",
        kind: AuraKind::Team,
        effect: AuraEffect::PwrWhenOneDies {
            pwr: 1,
            limit: Limit::OncePerTurn,
        },
        color: CardColor::Violet,
        text: "[t:When one of your units dies (1/turn):] your team gains [p:+1 PWR].",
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
// Cards & Awoken Specs
// ---------------------------------------------------------------------------

/// Handcrafted Awoken upgrade for a base card (3 copies → 1 Awoken card at base Tier Budget).
/// Every base card gets a real mechanical upgrade, never a pure stat stick.
#[derive(Debug, Clone, Copy)]
pub struct AwokenSpec {
    pub pwr: u8,
    pub hp: u8,
    pub idea_text: &'static str,
    pub abilities: &'static [Ability],
}

#[derive(Debug, Clone)]
pub struct CardDef {
    pub name: &'static str,
    pub tier: Tier,
    pub primary: CardColor,
    /// Present for curated dual-color fusion cards (Fusion-only, never sold raw in Shop).
    pub secondary: Option<CardColor>,
    /// Parent names shown on the divider for combined cards (e.g. "MIMIC × NECROMANCER").
    pub lineage: Option<&'static str>,
    /// Signature fusion seam angle in degrees (`0°..360°`) for dual-color cards.
    pub seam_angle_deg: Option<f32>,
    /// Card copy in `rich_text` markup.
    pub idea_text: &'static str,
    /// The same idea as data, for the engine. Empty for plain tokens.
    pub abilities: &'static [Ability],
    /// Handcrafted Awoken form for every base card (`None` for fusions and tokens).
    pub awoken: Option<AwokenSpec>,
    pub pwr: u8,
    pub hp: u8,
    pub author: &'static str,
    pub recipe_id: &'static str,
    pub paper_seed: f32,
}

impl CardDef {
    pub fn is_combined(&self) -> bool {
        self.secondary.is_some()
    }

    /// `(pwr, hp)` for normal or Awoken form.
    pub fn stats_for(&self, awoken: bool) -> (i32, i32) {
        if awoken {
            if let Some(aw) = self.awoken {
                return (aw.pwr as i32, aw.hp as i32);
            }
            return (self.pwr as i32 * 2, self.hp as i32 * 2);
        }
        (self.pwr as i32, self.hp as i32)
    }

    /// Printed idea text (markup) for normal or Awoken form.
    pub fn idea_text_for(&self, awoken: bool) -> &'static str {
        if awoken
            && let Some(aw) = self.awoken
        {
            return aw.idea_text;
        }
        self.idea_text
    }

    /// Ability list for normal or Awoken form.
    pub fn abilities_for(&self, awoken: bool) -> &'static [Ability] {
        if awoken
            && let Some(aw) = self.awoken
        {
            return aw.abilities;
        }
        self.abilities
    }

    /// Only a printed idea that copies nothing itself and is not a MultiStrike trait can be
    /// copied or inherited, preventing copy chains and copied multi-strike OTKs.
    #[cfg(test)]
    pub fn is_copyable(&self) -> bool {
        !self.abilities.is_empty()
            && self.abilities.iter().all(|a| {
                !matches!(
                    a.effect,
                    Effect::CopyIdea { .. }
                        | Effect::MultiStrike { .. }
                        | Effect::Summon {
                            copy_idea: true,
                            ..
                        }
                )
            })
    }
}

// ---------------------------------------------------------------------------
// Curated Seed Fusion Graph (10 Fusions — all 10 dual-color pairs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FusionRecipe {
    pub parent_a: &'static str,
    pub parent_b: &'static str,
    pub result: &'static str,
    /// `max(parent_a.tier, parent_b.tier) + 1`.
    pub result_tier: u8,
}

/// Seed curated fusion graph covering all 10 dual-color pairs across Tiers II, III, and IV.
/// Every one of the 20 base cards has a known fusion partner; 150 dual-color pairs remain open
/// for the "Undiscovered pair — pitch this fusion!" community hook.
pub const CURATED_FUSIONS: [FusionRecipe; 10] = [
    // Tier II (I × I → II)
    FusionRecipe {
        parent_a: "Knight",
        parent_b: "Archer",
        result: "Vanguard",
        result_tier: 2,
    },
    FusionRecipe {
        parent_a: "Squire",
        parent_b: "Druid",
        result: "Thornblade",
        result_tier: 2,
    },
    FusionRecipe {
        parent_a: "Dragon Egg",
        parent_b: "Cultist",
        result: "Plague Drake",
        result_tier: 2,
    },
    // Tier III (I × II or II × II → III)
    FusionRecipe {
        parent_a: "Beastmaster",
        parent_b: "Dual Wielder",
        result: "Pack Leader",
        result_tier: 3,
    },
    FusionRecipe {
        parent_a: "Mimic",
        parent_b: "Necromancer",
        result: "Lich",
        result_tier: 3,
    },
    FusionRecipe {
        parent_a: "Captain",
        parent_b: "Hexer",
        result: "Runeguard",
        result_tier: 3,
    },
    FusionRecipe {
        parent_a: "Bannerman",
        parent_b: "Apprentice",
        result: "Battle Mage",
        result_tier: 3,
    },
    // Tier IV (II × III or III × III → IV)
    FusionRecipe {
        parent_a: "Paladin",
        parent_b: "Vampire",
        result: "Soulwarden",
        result_tier: 4,
    },
    FusionRecipe {
        parent_a: "Berserker",
        parent_b: "Reaper",
        result: "Doombringer",
        result_tier: 4,
    },
    FusionRecipe {
        parent_a: "Enchanter",
        parent_b: "Treant",
        result: "Grovekeeper",
        result_tier: 4,
    },
];

const BY: &str = "by @maks";

#[allow(clippy::too_many_arguments)]
const fn base_card(
    name: &'static str,
    tier: Tier,
    primary: CardColor,
    pwr: u8,
    hp: u8,
    idea_text: &'static str,
    abilities: &'static [Ability],
    awoken: AwokenSpec,
    recipe_id: &'static str,
    paper_seed: f32,
) -> CardDef {
    CardDef {
        name,
        tier,
        primary,
        secondary: None,
        lineage: None,
        seam_angle_deg: None,
        idea_text,
        abilities,
        awoken: Some(awoken),
        pwr,
        hp,
        author: BY,
        recipe_id,
        paper_seed,
    }
}

#[allow(clippy::too_many_arguments)]
const fn fusion_card(
    name: &'static str,
    tier: Tier,
    primary: CardColor,
    secondary: CardColor,
    lineage: &'static str,
    seam_angle_deg: f32,
    pwr: u8,
    hp: u8,
    idea_text: &'static str,
    abilities: &'static [Ability],
    recipe_id: &'static str,
    paper_seed: f32,
) -> CardDef {
    CardDef {
        name,
        tier,
        primary,
        secondary: Some(secondary),
        lineage: Some(lineage),
        seam_angle_deg: Some(seam_angle_deg),
        idea_text,
        abilities,
        awoken: None,
        pwr,
        hp,
        author: BY,
        recipe_id,
        paper_seed,
    }
}

const fn summon(token: Token, pwr: u8, hp: u8, place: Place) -> Effect {
    Effect::Summon {
        token,
        pwr,
        hp,
        count: 1,
        place,
        copy_idea: false,
        strikes_twice: false,
        kill_enemy_hp_damage: 0,
    }
}

const TURNS_1_TO_3: Trigger = Trigger::StartOfTurns { first: 1, last: 3 };
const TURN_1: Trigger = Trigger::StartOfTurns { first: 1, last: 1 };
const TURNS_1_TO_2: Trigger = Trigger::StartOfTurns { first: 1, last: 2 };
const TURN_3: Trigger = Trigger::StartOfTurns { first: 3, last: 3 };
const TURNS_1_AND_3: Trigger = Trigger::StartOfSpecificTurns {
    first: 1,
    second: 3,
};

/// The 12 revised Foundation cards in their original indices (`0..12`), keeping Milestone 1
/// presets, `ENEMY_TEAM`, and replay tests intact while adopting Pure Mode stats and copy.
pub fn foundation_cards() -> Vec<CardDef> {
    use CardColor::*;
    use Tier::*;
    vec![
        // 0: Knight (Gold · I)
        base_card(
            "Knight",
            One,
            Solar,
            1,
            2,
            "[t:Start of battle:] Add [la:Shield ×2] here.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::AddLaneAura {
                        aura: AuraId::Shield,
                        charges: 2,
                        lane: LaneTarget::Here,
                    },
                )]
            },
            AwokenSpec {
                pwr: 2,
                hp: 4,
                idea_text: "[t:Start of battle:] Add [la:Shield ×2] here and to adjacent lanes.",
                abilities: const {
                    &[ability(
                        Trigger::StartOfBattle,
                        Effect::AddLaneAura {
                            aura: AuraId::Shield,
                            charges: 2,
                            lane: LaneTarget::HereAndAdjacent,
                        },
                    )]
                },
            },
            "knight",
            1.7,
        ),
        // 1: Captain (Gold · II)
        base_card(
            "Captain",
            Two,
            Solar,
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
            AwokenSpec {
                pwr: 2,
                hp: 8,
                idea_text: "[t:Start of battle:] Add [ta:Armor] while I live. Positive enemy face strikes deal [d:1 less] (min 1).",
                abilities: const {
                    &[
                        ability(
                            Trigger::StartOfBattle,
                            Effect::AddTeamAura {
                                aura: AuraId::Armor,
                                while_alive: true,
                            },
                        ),
                        ability(Trigger::Passive, Effect::ReduceEnemyFaceStrikes { by: 1 }),
                    ]
                },
            },
            "captain",
            2.9,
        ),
        // 2: Reaper (Violet · II)
        base_card(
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
            AwokenSpec {
                pwr: 2,
                hp: 6,
                idea_text: "[t:Start of battle:] Add [ta:Vengeance] to your team. [t:On enemy death (1/turn):] Your team gains [p:+1 PWR].",
                abilities: const {
                    &[
                        ability(
                            Trigger::StartOfBattle,
                            Effect::AddTeamAura {
                                aura: AuraId::Vengeance,
                                while_alive: false,
                            },
                        ),
                        once_per_turn(
                            Trigger::EnemyDies,
                            Effect::Buff {
                                target: Scope::MyTeam,
                                pwr: 1,
                                hp: 0,
                            },
                        ),
                    ]
                },
            },
            "reaper",
            3.8,
        ),
        // 3: Beastmaster (Emerald · II)
        base_card(
            "Beastmaster",
            Two,
            Emerald,
            1,
            2,
            "[t:Start of turns 1–3:] Summon a 1/1 Wolf here.",
            const { &[ability(TURNS_1_TO_3, summon(Token::Wolf, 1, 1, Place::Here))] },
            AwokenSpec {
                pwr: 2,
                hp: 4,
                idea_text: "[t:Start of turns 1–3:] Summon a 1/1 Wolf here and in the right lane.",
                abilities: const {
                    &[ability(
                        TURNS_1_TO_3,
                        summon(Token::Wolf, 1, 1, Place::HereAndRight),
                    )]
                },
            },
            "beastmaster",
            5.1,
        ),
        // 4: Dragon Egg (Emerald · I)
        base_card(
            "Dragon Egg",
            One,
            Emerald,
            0,
            2,
            "[t:On death:] Summon a 3/2 Dragon here.",
            const { &[ability(Trigger::OnDeath, summon(Token::Dragon, 3, 2, Place::Here))] },
            AwokenSpec {
                pwr: 0,
                hp: 4,
                idea_text: "[t:Start of turn 3:] Destroy me. [t:On death:] Summon a 5/4 Dragon here.",
                abilities: const {
                    &[
                        ability(TURN_3, Effect::DestroySelf),
                        ability(Trigger::OnDeath, summon(Token::Dragon, 5, 4, Place::Here)),
                    ]
                },
            },
            "dragon_egg",
            6.4,
        ),
        // 5: Necromancer (Violet · II)
        base_card(
            "Necromancer",
            Two,
            Violet,
            2,
            3,
            "[t:When an ally dies (1/turn):] Summon a 1/1 Skeleton in its lane.",
            const {
                &[once_per_turn(
                    Trigger::AllyDies,
                    summon(Token::Skeleton, 1, 1, Place::InItsLane),
                )]
            },
            AwokenSpec {
                pwr: 3,
                hp: 6,
                idea_text: "[t:When an ally dies (1/turn):] Summon two 1/1 Skeletons in its lane.",
                abilities: const {
                    &[once_per_turn(
                        Trigger::AllyDies,
                        Effect::Summon {
                            token: Token::Skeleton,
                            pwr: 1,
                            hp: 1,
                            count: 2,
                            place: Place::InItsLane,
                            copy_idea: false,
                            strikes_twice: false,
                            kill_enemy_hp_damage: 0,
                        },
                    )]
                },
            },
            "necromancer",
            7.2,
        ),
        // 6: Mimic (Cobalt · II)
        base_card(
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
                        steal: false,
                        keep_mine: false,
                        max_gained: 1,
                    },
                )]
            },
            AwokenSpec {
                pwr: 4,
                hp: 6,
                idea_text: "[t:Start of battle:] Steal the opposite enemy's idea for this battle.",
                abilities: const {
                    &[ability(
                        Trigger::StartOfBattle,
                        Effect::CopyIdea {
                            from: CopyFrom::OppositeEnemy,
                            steal: true,
                            keep_mine: false,
                            max_gained: 1,
                        },
                    )]
                },
            },
            "mimic",
            7.9,
        ),
        // 7: Apprentice (Cobalt · II)
        base_card(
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
                        steal: false,
                        keep_mine: false,
                        max_gained: 1,
                    },
                )]
            },
            AwokenSpec {
                pwr: 4,
                hp: 7,
                idea_text: "[t:When an ally with an idea dies:] Gain its idea (up to 2 gained).",
                abilities: const {
                    &[ability(
                        Trigger::AllyDies,
                        Effect::CopyIdea {
                            from: CopyFrom::DeadAlly,
                            steal: false,
                            keep_mine: true,
                            max_gained: 2,
                        },
                    )]
                },
            },
            "apprentice",
            9.3,
        ),
        // 8: Dual Wielder (Crimson · I)
        base_card(
            "Dual Wielder",
            One,
            Crimson,
            1,
            2,
            "[t:Strikes twice.]",
            const { &[ability(Trigger::Passive, Effect::MultiStrike { times: 2 })] },
            AwokenSpec {
                pwr: 1,
                hp: 4,
                idea_text: "[t:Strikes 3 times.]",
                abilities: const { &[ability(Trigger::Passive, Effect::MultiStrike { times: 3 })] },
            },
            "dual_wielder",
            4.3,
        ),
        // 9: Archer (Crimson · I)
        base_card(
            "Archer",
            One,
            Crimson,
            2,
            2,
            "[t:Start of battle:] Deal [d:1 damage] to the opposite enemy.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::Damage {
                        target: Scope::OppositeEnemy,
                        amount: 1,
                    },
                )]
            },
            AwokenSpec {
                pwr: 3,
                hp: 4,
                idea_text: "[t:Start of battle:] Deal [d:2 damage] to the opposite enemy and [d:1] below it.",
                abilities: const {
                    &[
                        ability(
                            Trigger::StartOfBattle,
                            Effect::Damage {
                                target: Scope::OppositeEnemy,
                                amount: 2,
                            },
                        ),
                        ability(
                            Trigger::StartOfBattle,
                            Effect::Damage {
                                target: Scope::OppositeEnemyBelow,
                                amount: 1,
                            },
                        ),
                    ]
                },
            },
            "archer",
            10.6,
        ),
        // 10: Lich (Fusion · III · Cobalt/Violet · MIMIC × NECROMANCER)
        fusion_card(
            "Lich",
            Three,
            Cobalt,
            Violet,
            "MIMIC × NECROMANCER",
            0.0,
            4,
            7,
            "[t:When an enemy dies (1/turn):] Summon a 2/2 Skeleton here with its idea.",
            const {
                &[once_per_turn(
                    Trigger::EnemyDies,
                    Effect::Summon {
                        token: Token::Skeleton,
                        pwr: 2,
                        hp: 2,
                        count: 1,
                        place: Place::Here,
                        copy_idea: true,
                        strikes_twice: false,
                        kill_enemy_hp_damage: 0,
                    },
                )]
            },
            "lich",
            19.4,
        ),
        // 11: Pack Leader (Fusion · III · Emerald/Crimson · BEASTMASTER × DUAL WIELDER)
        fusion_card(
            "Pack Leader",
            Three,
            Emerald,
            Crimson,
            "BEASTMASTER × DUAL WIELDER",
            0.0,
            4,
            6,
            "[t:Start of turns 1–3:] Summon a 2/2 Wolf here. It strikes twice.",
            const {
                &[ability(
                    TURNS_1_TO_3,
                    Effect::Summon {
                        token: Token::Wolf,
                        pwr: 2,
                        hp: 2,
                        count: 1,
                        place: Place::Here,
                        copy_idea: false,
                        strikes_twice: true,
                        kill_enemy_hp_damage: 0,
                    },
                )]
            },
            "pack_leader",
            21.8,
        ),
    ]
}

/// Complete Pure Mode Starter Card Set: 30 curated cards (20 base cards across Tiers I–III
/// with 4 per color, plus 10 curated dual-color fusions across Tiers II–IV covering all 10
/// dual-color pairs). The first 12 entries are `foundation_cards()` in their original order.
pub fn starter_cards() -> Vec<CardDef> {
    use CardColor::*;
    use Tier::*;
    let mut cards = foundation_cards();
    cards.extend([
        // -----------------------------------------------------------------
        // 10 New Pure Mode Base Cards (2 per color)
        // -----------------------------------------------------------------
        // 12: Squire (Gold · I)
        base_card(
            "Squire",
            One,
            Solar,
            1,
            2,
            "[t:Start of battle:] Give the ally above me [p:+1/+2].",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::Buff {
                        target: Scope::AboveMe,
                        pwr: 1,
                        hp: 2,
                    },
                )]
            },
            AwokenSpec {
                pwr: 2,
                hp: 4,
                idea_text: "[t:Start of battle:] Allies above me gain [p:+1/+2]. [t:When I step up:] Add [la:Shield ×2] here.",
                abilities: const {
                    &[
                        ability(
                            Trigger::StartOfBattle,
                            Effect::Buff {
                                target: Scope::AllAboveMe,
                                pwr: 1,
                                hp: 2,
                            },
                        ),
                        ability(
                            Trigger::OnStepUp,
                            Effect::AddLaneAura {
                                aura: AuraId::Shield,
                                charges: 2,
                                lane: LaneTarget::Here,
                            },
                        ),
                    ]
                },
            },
            "squire",
            15.2,
        ),
        // 13: Paladin (Gold · III)
        base_card(
            "Paladin",
            Three,
            Solar,
            3,
            5,
            "[t:Start of battle:] Add [la:Shield ×2] here. Each [la:Shield] block here restores 1 Battle HP.",
            const {
                &[
                    ability(
                        Trigger::StartOfBattle,
                        Effect::AddLaneAura {
                            aura: AuraId::Shield,
                            charges: 2,
                            lane: LaneTarget::Here,
                        },
                    ),
                    ability(
                        Trigger::OnShieldBlock { team_wide: false },
                        Effect::HealBattleHp { amount: 1 },
                    ),
                ]
            },
            AwokenSpec {
                pwr: 5,
                hp: 9,
                idea_text: "[t:Start of battle:] Add [la:Shield ×2] here. Any friendly [la:Shield] block restores 1 Battle HP.",
                abilities: const {
                    &[
                        ability(
                            Trigger::StartOfBattle,
                            Effect::AddLaneAura {
                                aura: AuraId::Shield,
                                charges: 2,
                                lane: LaneTarget::Here,
                            },
                        ),
                        ability(
                            Trigger::OnShieldBlock { team_wide: true },
                            Effect::HealBattleHp { amount: 1 },
                        ),
                    ]
                },
            },
            "paladin",
            16.5,
        ),
        // 14: Bannerman (Crimson · II)
        base_card(
            "Bannerman",
            Two,
            Crimson,
            2,
            3,
            "[t:When the ally to my left strikes (1/turn):] Gain [p:+1 PWR].",
            const {
                &[once_per_turn(
                    Trigger::LeftAllyStrikes,
                    Effect::Buff {
                        target: Scope::Me,
                        pwr: 1,
                        hp: 0,
                    },
                )]
            },
            AwokenSpec {
                pwr: 3,
                hp: 6,
                idea_text: "[t:When the ally to my left or right strikes (1/turn each):] Gain [p:+1 PWR].",
                abilities: const {
                    &[
                        once_per_turn(
                            Trigger::LeftAllyStrikes,
                            Effect::Buff {
                                target: Scope::Me,
                                pwr: 1,
                                hp: 0,
                            },
                        ),
                        once_per_turn(
                            Trigger::RightAllyStrikes,
                            Effect::Buff {
                                target: Scope::Me,
                                pwr: 1,
                                hp: 0,
                            },
                        ),
                    ]
                },
            },
            "bannerman",
            17.8,
        ),
        // 15: Berserker (Crimson · III)
        base_card(
            "Berserker",
            Three,
            Crimson,
            3,
            4,
            "[t:When I strike a unit:] Deal [d:1 damage] to the enemy player.",
            const {
                &[ability(
                    Trigger::OnUnitStrike,
                    Effect::DamageEnemyPlayer { amount: 1 },
                )]
            },
            AwokenSpec {
                pwr: 5,
                hp: 7,
                idea_text: "[t:When I strike a unit:] Deal [d:1] to the enemy player. [t:On kill (1/turn):] Strike again.",
                abilities: const {
                    &[
                        ability(
                            Trigger::OnUnitStrike,
                            Effect::DamageEnemyPlayer { amount: 1 },
                        ),
                        once_per_turn(Trigger::OnKill, Effect::StrikeAgain),
                    ]
                },
            },
            "berserker",
            18.4,
        ),
        // 16: Hexer (Cobalt · I)
        base_card(
            "Hexer",
            One,
            Cobalt,
            1,
            3,
            "[t:Start of battle:] Add [la:Hex ×1] to the opposite enemy lane.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::AddLaneAura {
                        aura: AuraId::Hex,
                        charges: 1,
                        lane: LaneTarget::OppositeEnemy,
                    },
                )]
            },
            AwokenSpec {
                pwr: 2,
                hp: 4,
                idea_text: "[t:Start of battle:] Add [la:Hex ×1] to the opposite enemy lane and the lane to its right.",
                abilities: const {
                    &[ability(
                        Trigger::StartOfBattle,
                        Effect::AddLaneAura {
                            aura: AuraId::Hex,
                            charges: 1,
                            lane: LaneTarget::OppositeAndRightEnemy,
                        },
                    )]
                },
            },
            "hexer",
            22.7,
        ),
        // 17: Enchanter (Cobalt · III)
        base_card(
            "Enchanter",
            Three,
            Cobalt,
            2,
            5,
            "[t:Start of turn 1:] Add [la:Hex ×1] opposite. Give your lane auras here and left +2 charges.",
            const {
                &[
                    ability(
                        TURN_1,
                        Effect::AddLaneAura {
                            aura: AuraId::Hex,
                            charges: 1,
                            lane: LaneTarget::OppositeEnemy,
                        },
                    ),
                    ability(
                        TURN_1,
                        Effect::RechargeFriendlyAuras {
                            charges: 2,
                            lane: LaneTarget::HereAndLeft,
                            all_lanes: false,
                        },
                    ),
                ]
            },
            AwokenSpec {
                pwr: 4,
                hp: 8,
                idea_text: "[t:Start of turns 1 and 3:] Add [la:Hex ×1] opposite. Give all your lane auras +2 charges.",
                abilities: const {
                    &[
                        ability(
                            TURNS_1_AND_3,
                            Effect::AddLaneAura {
                                aura: AuraId::Hex,
                                charges: 1,
                                lane: LaneTarget::OppositeEnemy,
                            },
                        ),
                        ability(
                            TURNS_1_AND_3,
                            Effect::RechargeFriendlyAuras {
                                charges: 2,
                                lane: LaneTarget::HereAndAdjacent,
                                all_lanes: true,
                            },
                        ),
                    ]
                },
            },
            "enchanter",
            23.9,
        ),
        // 18: Druid (Emerald · I)
        base_card(
            "Druid",
            One,
            Emerald,
            1,
            3,
            "[t:Start of battle:] Add [la:Thorns ×2] here.",
            const {
                &[ability(
                    Trigger::StartOfBattle,
                    Effect::AddLaneAura {
                        aura: AuraId::Thorns,
                        charges: 2,
                        lane: LaneTarget::Here,
                    },
                )]
            },
            AwokenSpec {
                pwr: 2,
                hp: 5,
                idea_text: "[t:Start of battle:] Add [la:Thorns ×3] here. While I live, [la:Thorns] here deals my PWR.",
                abilities: const {
                    &[
                        ability(
                            Trigger::StartOfBattle,
                            Effect::AddLaneAura {
                                aura: AuraId::Thorns,
                                charges: 3,
                                lane: LaneTarget::Here,
                            },
                        ),
                        ability(Trigger::Passive, Effect::ThornsUsesMyPwr),
                    ]
                },
            },
            "druid",
            25.1,
        ),
        // 19: Treant (Emerald · III)
        base_card(
            "Treant",
            Three,
            Emerald,
            2,
            6,
            "[t:Start of turns 1–3:] Allies below me gain [p:+1/+1].",
            const {
                &[ability(
                    TURNS_1_TO_3,
                    Effect::Buff {
                        target: Scope::AllBelowMe,
                        pwr: 1,
                        hp: 1,
                    },
                )]
            },
            AwokenSpec {
                pwr: 4,
                hp: 10,
                idea_text: "[t:Start of turns 1–3:] Allies below me gain [p:+1/+2]. [t:On death:] Allies below me gain [p:+2 PWR].",
                abilities: const {
                    &[
                        ability(
                            TURNS_1_TO_3,
                            Effect::Buff {
                                target: Scope::AllBelowMe,
                                pwr: 1,
                                hp: 2,
                            },
                        ),
                        ability(
                            Trigger::OnDeath,
                            Effect::Buff {
                                target: Scope::AllBelowMe,
                                pwr: 2,
                                hp: 0,
                            },
                        ),
                    ]
                },
            },
            "treant",
            26.4,
        ),
        // 20: Cultist (Violet · I)
        base_card(
            "Cultist",
            One,
            Violet,
            1,
            3,
            "[t:Start of turn 1:] Destroy ally above me to gain [p:+2 PWR] and deal [d:1] to enemy player.",
            const {
                &[ability(
                    TURN_1,
                    Effect::DestroyAboveAndEmpower {
                        pwr: 2,
                        enemy_hp_damage: 1,
                    },
                )]
            },
            AwokenSpec {
                pwr: 2,
                hp: 5,
                idea_text: "[t:Start of turns 1–2:] Destroy ally above me to gain [p:+2 PWR] and deal [d:2] to enemy player.",
                abilities: const {
                    &[ability(
                        TURNS_1_TO_2,
                        Effect::DestroyAboveAndEmpower {
                            pwr: 2,
                            enemy_hp_damage: 2,
                        },
                    )]
                },
            },
            "cultist",
            27.6,
        ),
        // 21: Vampire (Violet · III)
        base_card(
            "Vampire",
            Three,
            Violet,
            3,
            4,
            "[t:When an ally dies (1/turn):] Steal [d:1 HP] from the enemy player.",
            const { &[once_per_turn(Trigger::AllyDies, Effect::StealBattleHp { amount: 1 })] },
            AwokenSpec {
                pwr: 5,
                hp: 7,
                idea_text: "[t:When any unit dies (1/turn):] Steal [d:2 HP] from the enemy player.",
                abilities: const {
                    &[
                        once_per_turn(Trigger::AllyDies, Effect::StealBattleHp { amount: 2 }),
                        once_per_turn(Trigger::EnemyDies, Effect::StealBattleHp { amount: 2 }),
                    ]
                },
            },
            "vampire",
            28.8,
        ),
        // -----------------------------------------------------------------
        // 8 New Curated Seed Fusions (+ Lich & Pack Leader = 10 total)
        // -----------------------------------------------------------------
        // 22: Vanguard (Fusion · II · Gold/Crimson · KNIGHT × ARCHER)
        fusion_card(
            "Vanguard",
            Two,
            Solar,
            Crimson,
            "KNIGHT × ARCHER",
            0.0,
            4,
            6,
            "[t:Start of battle:] Add [la:Shield ×3] here. Each [la:Shield] block here deals [d:2 damage] opposite.",
            const {
                &[
                    ability(
                        Trigger::StartOfBattle,
                        Effect::AddLaneAura {
                            aura: AuraId::Shield,
                            charges: 3,
                            lane: LaneTarget::Here,
                        },
                    ),
                    ability(
                        Trigger::OnShieldBlock { team_wide: false },
                        Effect::Damage {
                            target: Scope::OppositeEnemy,
                            amount: 2,
                        },
                    ),
                ]
            },
            "vanguard",
            31.1,
        ),
        // 23: Thornblade (Fusion · II · Gold/Emerald · SQUIRE × DRUID)
        fusion_card(
            "Thornblade",
            Two,
            Solar,
            Emerald,
            "SQUIRE × DRUID",
            0.0,
            4,
            6,
            "[t:Start of battle:] Add [la:Thorns ×4] here. Each [la:Thorns] hit here: Front ally gains [p:+2 PWR].",
            const {
                &[
                    ability(
                        Trigger::StartOfBattle,
                        Effect::AddLaneAura {
                            aura: AuraId::Thorns,
                            charges: 4,
                            lane: LaneTarget::Here,
                        },
                    ),
                    ability(
                        Trigger::OnThornsHit,
                        Effect::Buff {
                            target: Scope::FrontAllyHere,
                            pwr: 2,
                            hp: 0,
                        },
                    ),
                ]
            },
            "thornblade",
            32.4,
        ),
        // 24: Plague Drake (Fusion · II · Emerald/Violet · DRAGON EGG × CULTIST)
        fusion_card(
            "Plague Drake",
            Two,
            Emerald,
            Violet,
            "DRAGON EGG × CULTIST",
            0.0,
            4,
            5,
            "[t:On death:] Summon a 5/4 Dragon here. Its kills (1/turn) deal [d:2] to the enemy player.",
            const {
                &[ability(
                    Trigger::OnDeath,
                    Effect::Summon {
                        token: Token::Dragon,
                        pwr: 5,
                        hp: 4,
                        count: 1,
                        place: Place::Here,
                        copy_idea: false,
                        strikes_twice: false,
                        kill_enemy_hp_damage: 2,
                    },
                )]
            },
            "plague_drake",
            33.7,
        ),
        // 25: Runeguard (Fusion · III · Gold/Cobalt · CAPTAIN × HEXER)
        fusion_card(
            "Runeguard",
            Three,
            Solar,
            Cobalt,
            "CAPTAIN × HEXER",
            0.0,
            5,
            9,
            "[t:While I live:] [ta:Armor] and face hits deal [d:1 less]. [t:When ARMOR reduces (2/turn):] [la:Hex ×1].",
            const {
                &[
                    ability(
                        Trigger::StartOfBattle,
                        Effect::AddTeamAura {
                            aura: AuraId::Armor,
                            while_alive: true,
                        },
                    ),
                    ability(Trigger::Passive, Effect::ReduceEnemyFaceStrikes { by: 1 }),
                    twice_per_turn(
                        Trigger::OnArmorReduce,
                        Effect::AddLaneAura {
                            aura: AuraId::Hex,
                            charges: 1,
                            lane: LaneTarget::AttackerLane,
                        },
                    ),
                ]
            },
            "runeguard",
            34.9,
        ),
        // 26: Battle Mage (Fusion · III · Crimson/Cobalt · BANNERMAN × APPRENTICE)
        fusion_card(
            "Battle Mage",
            Three,
            Crimson,
            Cobalt,
            "BANNERMAN × APPRENTICE",
            0.0,
            4,
            6,
            "[t:Start of battle:] Copy left ally's idea, keeping mine. If copied, when it strikes (1/turn): Deal [d:2] opposite.",
            const {
                &[
                    ability(
                        Trigger::StartOfBattle,
                        Effect::CopyIdea {
                            from: CopyFrom::LeftAlly,
                            steal: false,
                            keep_mine: true,
                            max_gained: 1,
                        },
                    ),
                    once_per_turn(
                        Trigger::LeftAllyStrikes,
                        Effect::BoundLeftStrikeDamageOpposite { amount: 2 },
                    ),
                ]
            },
            "battle_mage",
            36.2,
        ),
        // 27: Soulwarden (Fusion · IV · Gold/Violet · PALADIN × VAMPIRE)
        fusion_card(
            "Soulwarden",
            Four,
            Solar,
            Violet,
            "PALADIN × VAMPIRE",
            0.0,
            6,
            10,
            "[t:Start of battle:] Add [la:Shield ×3] here. Any friendly [la:Shield] block (1/turn): Steal [d:2] enemy HP.",
            const {
                &[
                    ability(
                        Trigger::StartOfBattle,
                        Effect::AddLaneAura {
                            aura: AuraId::Shield,
                            charges: 3,
                            lane: LaneTarget::Here,
                        },
                    ),
                    once_per_turn(
                        Trigger::OnShieldBlock { team_wide: true },
                        Effect::StealBattleHp { amount: 2 },
                    ),
                ]
            },
            "soulwarden",
            37.5,
        ),
        // 28: Doombringer (Fusion · IV · Crimson/Violet · BERSERKER × REAPER)
        fusion_card(
            "Doombringer",
            Four,
            Crimson,
            Violet,
            "BERSERKER × REAPER",
            0.0,
            6,
            9,
            "[t:When I strike a unit (1/turn):] Deal [d:1] to the enemy player per dead ally (max 3).",
            const {
                &[once_per_turn(
                    Trigger::OnUnitStrike,
                    Effect::DamageEnemyPlayerPerDeadAlly {
                        per_dead_ally: 1,
                        max: 3,
                    },
                )]
            },
            "doombringer",
            38.8,
        ),
        // 29: Grovekeeper (Fusion · IV · Cobalt/Emerald · ENCHANTER × TREANT)
        fusion_card(
            "Grovekeeper",
            Four,
            Cobalt,
            Emerald,
            "ENCHANTER × TREANT",
            0.0,
            6,
            10,
            "[t:Start of turns 1–3:] Add [la:Thorns ×1] here. When your aura fires here, allies below gain [p:+1/+1].",
            const {
                &[
                    ability(
                        TURNS_1_TO_3,
                        Effect::AddLaneAura {
                            aura: AuraId::Thorns,
                            charges: 1,
                            lane: LaneTarget::Here,
                        },
                    ),
                    ability(
                        Trigger::OnFriendlyLaneAuraFired,
                        Effect::Buff {
                            target: Scope::AllBelowMe,
                            pwr: 1,
                            hp: 1,
                        },
                    ),
                ]
            },
            "grovekeeper",
            40.1,
        ),
    ]);
    cards
}

/// A token's card: no printed idea of its own, so nothing to copy or inherit.
pub fn token_card(token: Token) -> CardDef {
    let (name, color, pwr, hp, recipe_id, seed) = match token {
        Token::Wolf => ("Wolf", CardColor::Emerald, 1, 1, "wolf", 12.5),
        Token::Dragon => ("Dragon", CardColor::Emerald, 3, 2, "dragon", 13.7),
        Token::Skeleton => ("Skeleton", CardColor::Violet, 1, 1, "skeleton", 14.9),
    };
    CardDef {
        name,
        tier: Tier::One,
        primary: color,
        secondary: None,
        lineage: None,
        seam_angle_deg: None,
        idea_text: "",
        abilities: &[],
        awoken: None,
        pwr,
        hp,
        author: BY,
        recipe_id,
        paper_seed: seed,
    }
}

pub const TOKENS: [Token; 3] = [Token::Wolf, Token::Dragon, Token::Skeleton];

// ---------------------------------------------------------------------------
// The engine's view (`src/battle.rs` & `src/run.rs`)
// ---------------------------------------------------------------------------

pub fn engine_aura(id: AuraId, charges: Option<u32>, while_alive: bool) -> engine::AuraSpec {
    let def = aura(id);
    let (hooks, once) = match def.effect {
        AuraEffect::BlockNextStrike => (vec![engine::AuraHook::Absorb], false),
        AuraEffect::RetaliateOnStrike { damage } => {
            (vec![engine::AuraHook::Thorns(i32::from(damage))], false)
        }
        AuraEffect::WeakenOutgoingStrike { by } => {
            (vec![engine::AuraHook::Empower(-i32::from(by))], false)
        }
        AuraEffect::ReduceStrikes { by, min } => (
            vec![engine::AuraHook::Reduce {
                by: i32::from(by),
                min: i32::from(min),
            }],
            false,
        ),
        AuraEffect::PwrWhenOneDies { pwr, limit } => (
            vec![engine::AuraHook::Rally {
                when: engine::AuraWhen::AllyDeath,
                pwr: i32::from(pwr),
                hp: 0,
            }],
            limit == Limit::OncePerTurn,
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

fn engine_trigger(t: Trigger) -> engine::Trigger {
    match t {
        Trigger::Passive => engine::Trigger::Passive,
        Trigger::StartOfBattle => engine::Trigger::StartOfBattle,
        Trigger::StartOfTurns { .. } | Trigger::StartOfSpecificTurns { .. } => {
            engine::Trigger::StartOfRound
        }
        Trigger::OnUnitStrike => engine::Trigger::OnStrike,
        Trigger::OnKill => engine::Trigger::OnKill,
        Trigger::OnStepUp => engine::Trigger::OnStepUp,
        Trigger::LeftAllyStrikes => engine::Trigger::LeftStrikes,
        Trigger::RightAllyStrikes => engine::Trigger::RightStrikes,
        Trigger::OnDeath => engine::Trigger::OnDeath,
        Trigger::AllyDies => engine::Trigger::AllyDeath,
        Trigger::EnemyDies => engine::Trigger::EnemyDeath,
        Trigger::OnShieldBlock { team_wide } => engine::Trigger::OnShieldBlock { team_wide },
        Trigger::OnThornsHit => engine::Trigger::OnThornsHit,
        Trigger::OnFriendlyLaneAuraFired => engine::Trigger::OnFriendlyLaneAuraFired,
        Trigger::OnArmorReduce => engine::Trigger::OnArmorReduce,
    }
}

fn engine_target(scope: Scope) -> engine::Target {
    match scope {
        Scope::Me => engine::Target::Me,
        Scope::AboveMe => engine::Target::Above,
        Scope::AllAboveMe => engine::Target::AllAbove,
        Scope::AllBelowMe => engine::Target::AllBelow,
        Scope::FrontAllyHere => engine::Target::TopOfMyLane,
        Scope::MyTeam => engine::Target::MyTeam,
        Scope::OppositeEnemy => engine::Target::Opposite,
        Scope::OppositeEnemyBelow => engine::Target::OppositeBelow,
    }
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
    token_spec_with_stats(token, c.pwr, c.hp, strikes_twice, 0)
}

fn token_spec_with_stats(
    token: Token,
    pwr: u8,
    hp: u8,
    strikes_twice: bool,
    kill_enemy_hp_damage: u8,
) -> engine::UnitSpec {
    let c = token_card(token);
    let mut spec = engine::UnitSpec::new(c.name, i32::from(pwr), i32::from(hp)).strikes(
        if strikes_twice { 2 } else { 1 },
    );
    if kill_enemy_hp_damage > 0 {
        spec = spec
            .with(
                engine::Trigger::OnKill,
                engine::Effect::DamagePlayer {
                    to: engine::TeamPlace::Theirs,
                    amount: i32::from(kill_enemy_hp_damage),
                },
            )
            .once_per_round();
    }
    spec
}

fn push_with_meta(
    mut spec: engine::UnitSpec,
    trig: engine::Trigger,
    effect: engine::Effect,
    a: &Ability,
    condition: engine::Condition,
) -> engine::UnitSpec {
    spec = spec.with(trig, effect);
    if condition != engine::Condition::Always {
        spec = spec.when(condition);
    }
    match a.trigger {
        Trigger::StartOfTurns { first, last } => {
            spec = spec.rounds(first, last);
        }
        Trigger::StartOfSpecificTurns { first, second } => {
            spec = spec.specific_rounds(first, second);
        }
        _ => {}
    }
    match a.limit {
        Limit::Unlimited => {}
        Limit::OncePerTurn => {
            spec = spec.once_per_round();
        }
        Limit::TwicePerTurn => {
            spec = spec.max_per_round(2);
        }
    }
    spec
}

impl CardDef {
    /// Base card as the battle engine reads it.
    pub fn unit_spec(&self) -> engine::UnitSpec {
        self.unit_spec_awoken(false)
    }

    /// Card in base or handcrafted Awoken form as the battle engine reads it.
    /// Every Pure Mode trigger, target, passive, and reactive effect maps 1-to-1 into `battle.rs`.
    pub fn unit_spec_awoken(&self, awoken: bool) -> engine::UnitSpec {
        let (pwr, hp) = self.stats_for(awoken);
        let mut spec = engine::UnitSpec::new(self.name, pwr, hp);
        let abilities = self.abilities_for(awoken);
        let mut i = 0;
        while i < abilities.len() {
            let a = &abilities[i];
            if let Effect::MultiStrike { times } = a.effect {
                spec = spec.strikes(u32::from(times));
                i += 1;
                continue;
            }
            // Pair `Damage(OppositeEnemy)` + `Damage(OppositeEnemyBelow)` on the same trigger so
            // the unit below still takes damage even when the front enemy dies (Awoken Archer).
            if let Effect::Damage {
                target: Scope::OppositeEnemy,
                amount: front,
            } = a.effect
                && let Some(next) = abilities.get(i + 1)
                && next.trigger == a.trigger
                && let Effect::Damage {
                    target: Scope::OppositeEnemyBelow,
                    amount: below,
                } = next.effect
            {
                let trig = engine_trigger(a.trigger);
                spec = push_with_meta(
                    spec,
                    trig,
                    engine::Effect::DamageOppositeAndBelow {
                        front: i32::from(front),
                        below: i32::from(below),
                    },
                    a,
                    engine::Condition::Always,
                );
                i += 2;
                continue;
            }
            // Pair `AllyDies` + `EnemyDies` sharing identical `OncePerTurn` effect into a single
            // shared `AnyDeath (1/turn)` trigger (Awoken Vampire: "When any unit dies (1/turn)").
            if a.trigger == Trigger::AllyDies
                && a.limit == Limit::OncePerTurn
                && let Some(next) = abilities.get(i + 1)
                && next.trigger == Trigger::EnemyDies
                && next.limit == Limit::OncePerTurn
                && next.effect == a.effect
                && let Effect::StealBattleHp { amount } = a.effect
            {
                spec = push_with_meta(
                    spec,
                    engine::Trigger::AnyDeath,
                    engine::Effect::DamagePlayer {
                        to: engine::TeamPlace::Theirs,
                        amount: i32::from(amount),
                    },
                    a,
                    engine::Condition::Always,
                );
                spec = push_with_meta(
                    spec,
                    engine::Trigger::AnyDeath,
                    engine::Effect::HealPlayer {
                        to: engine::TeamPlace::Mine,
                        amount: i32::from(amount),
                    },
                    a,
                    engine::Condition::Always,
                );
                i += 2;
                continue;
            }

            let trig = engine_trigger(a.trigger);
            match a.effect {
                Effect::MultiStrike { .. } => unreachable!("handled above"),
                Effect::AddLaneAura {
                    aura,
                    charges,
                    lane,
                } => {
                    let aura_spec = engine_aura(aura, Some(u32::from(charges)), false);
                    let places: &[engine::LanePlace] = match lane {
                        LaneTarget::Here => &[engine::LanePlace::Mine],
                        LaneTarget::HereAndLeft => {
                            &[engine::LanePlace::Mine, engine::LanePlace::Left]
                        }
                        LaneTarget::HereAndAdjacent => {
                            &[engine::LanePlace::Mine, engine::LanePlace::Adjacent]
                        }
                        LaneTarget::OppositeEnemy => &[engine::LanePlace::Opposite],
                        LaneTarget::OppositeAndRightEnemy => {
                            &[engine::LanePlace::OppositeAndRight]
                        }
                        LaneTarget::AttackerLane => &[engine::LanePlace::AttackerLane],
                    };
                    for &place in places {
                        spec = push_with_meta(
                            spec,
                            trig,
                            engine::Effect::AddLaneAura {
                                aura: aura_spec.clone(),
                                place,
                            },
                            a,
                            engine::Condition::Always,
                        );
                    }
                }
                Effect::RechargeFriendlyAuras {
                    charges,
                    lane,
                    all_lanes,
                } => {
                    if all_lanes {
                        spec = push_with_meta(
                            spec,
                            trig,
                            engine::Effect::RechargeFriendlyAuras {
                                charges: u32::from(charges),
                                place: engine::LanePlace::Mine,
                                all_lanes: true,
                            },
                            a,
                            engine::Condition::Always,
                        );
                    } else {
                        let places: &[engine::LanePlace] = match lane {
                            LaneTarget::Here => &[engine::LanePlace::Mine],
                            LaneTarget::HereAndLeft => {
                                &[engine::LanePlace::Mine, engine::LanePlace::Left]
                            }
                            LaneTarget::HereAndAdjacent => {
                                &[engine::LanePlace::Mine, engine::LanePlace::Adjacent]
                            }
                            _ => &[engine::LanePlace::Mine],
                        };
                        for &place in places {
                            spec = push_with_meta(
                                spec,
                                trig,
                                engine::Effect::RechargeFriendlyAuras {
                                    charges: u32::from(charges),
                                    place,
                                    all_lanes: false,
                                },
                                a,
                                engine::Condition::Always,
                            );
                        }
                    }
                }
                Effect::AddTeamAura { aura, while_alive } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::AddTeamAura {
                            aura: engine_aura(aura, None, while_alive),
                            place: engine::TeamPlace::Mine,
                        },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::ReduceEnemyFaceStrikes { by } => {
                    spec = push_with_meta(
                        spec,
                        engine::Trigger::Passive,
                        engine::Effect::ReduceEnemyFaceStrikes { by: i32::from(by) },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::ThornsUsesMyPwr => {
                    spec = push_with_meta(
                        spec,
                        engine::Trigger::Passive,
                        engine::Effect::ThornsUsesMyPwr,
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::Damage { target, amount } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::Damage {
                            to: engine_target(target),
                            amount: i32::from(amount),
                        },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::Buff { target, pwr, hp } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::Buff {
                            to: engine_target(target),
                            pwr: i32::from(pwr),
                            hp: i32::from(hp),
                        },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::DamageEnemyPlayer { amount } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::DamagePlayer {
                            to: engine::TeamPlace::Theirs,
                            amount: i32::from(amount),
                        },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::DamageEnemyPlayerPerDeadAlly { per_dead_ally, max } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::DamagePlayerPerDeadAlly {
                            per_dead_ally: i32::from(per_dead_ally),
                            max: i32::from(max),
                        },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::HealBattleHp { amount } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::HealPlayer {
                            to: engine::TeamPlace::Mine,
                            amount: i32::from(amount),
                        },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::StealBattleHp { amount } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::DamagePlayer {
                            to: engine::TeamPlace::Theirs,
                            amount: i32::from(amount),
                        },
                        a,
                        engine::Condition::Always,
                    );
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::HealPlayer {
                            to: engine::TeamPlace::Mine,
                            amount: i32::from(amount),
                        },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::DestroyAboveAndEmpower {
                    pwr,
                    enemy_hp_damage,
                } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::DestroyAboveAndEmpower {
                            pwr: i32::from(pwr),
                            enemy_hp_damage: i32::from(enemy_hp_damage),
                        },
                        a,
                        engine::Condition::WhileBuried,
                    );
                }
                Effect::DestroySelf => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::DestroySelf,
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::StrikeAgain => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::StrikeAgain,
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::Summon {
                    token,
                    pwr,
                    hp,
                    count,
                    place,
                    copy_idea,
                    strikes_twice,
                    kill_enemy_hp_damage,
                } => {
                    let inherit = if copy_idea {
                        engine::Inherit::Printed
                    } else {
                        engine::Inherit::No
                    };
                    let targets: &[engine::SummonAt] = match place {
                        Place::Here => &[engine::SummonAt::MyLane],
                        Place::HereAndRight => {
                            &[engine::SummonAt::MyLane, engine::SummonAt::RightLane]
                        }
                        Place::InItsLane => &[engine::SummonAt::SubjectLane],
                    };
                    for &at in targets {
                        for _ in 0..count.max(1) {
                            spec = push_with_meta(
                                spec,
                                trig,
                                engine::Effect::Summon {
                                    unit: Box::new(token_spec_with_stats(
                                        token,
                                        pwr,
                                        hp,
                                        strikes_twice,
                                        kill_enemy_hp_damage,
                                    )),
                                    inherit,
                                    at,
                                },
                                a,
                                engine::Condition::Always,
                            );
                        }
                    }
                }
                Effect::CopyIdea {
                    from,
                    steal,
                    keep_mine,
                    max_gained,
                } => {
                    let target = match from {
                        CopyFrom::OppositeEnemy => engine::Target::Opposite,
                        CopyFrom::LeftAlly => engine::Target::Left,
                        CopyFrom::DeadAlly => engine::Target::Subject,
                    };
                    let mode = if steal {
                        engine::CopyMode::StealPrinted
                    } else if keep_mine {
                        engine::CopyMode::AppendPrinted {
                            max_gained,
                            bind_source: from == CopyFrom::LeftAlly,
                        }
                    } else {
                        engine::CopyMode::ReplacePrinted
                    };
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::CopyIdea { from: target, mode },
                        a,
                        engine::Condition::Always,
                    );
                }
                Effect::BoundLeftStrikeDamageOpposite { amount } => {
                    spec = push_with_meta(
                        spec,
                        trig,
                        engine::Effect::BoundLeftStrikeDamageOpposite {
                            amount: i32::from(amount),
                        },
                        a,
                        engine::Condition::Always,
                    );
                }
            }
            i += 1;
        }
        spec
    }
}

/// Converts the curated 30-card starter set + 10 seed fusions into a decoupled, Bevy-free
/// [`run::CardCatalog`] ready for `src/run.rs` and `src/async_pvp` (Slices 4 & 6).
#[allow(dead_code)] // exercised in unit tests & consumed by Slice 4 / Slice 6 wiring
pub fn starter_run_catalog() -> run::CardCatalog {
    let cards = starter_cards()
        .into_iter()
        .map(|def| {
            if def.is_combined() {
                run::CatalogCard::fusion(def.name, def.name, def.tier.num(), def.unit_spec())
            } else {
                let mut aw_spec = def.unit_spec_awoken(true);
                aw_spec.name = format!("★ {}", def.name);
                run::CatalogCard::base(def.name, def.name, def.tier.num(), def.unit_spec())
                    .with_awoken_spec(aw_spec)
            }
        })
        .collect();
    let fusions = CURATED_FUSIONS
        .iter()
        .map(|r| run::FusionRecipe::new(r.parent_a, r.parent_b, r.result))
        .collect();
    run::CardCatalog::new(cards, fusions)
}

/// The walk's fixed Milestone-1 enemy team, by index into `foundation_cards()`; lane 5 stays empty:
/// Dual Wielder, Lich, Necromancer, Knight.
#[allow(dead_code)] // verified by Milestone-1 preset & walk tests
pub const ENEMY_TEAM: [Option<usize>; 5] = [Some(8), Some(10), Some(5), Some(0), None];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn by_name(name: &str) -> CardDef {
        starter_cards()
            .into_iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("no card {name}"))
    }

    #[test]
    fn roman_numerals_are_clean() {
        assert_eq!(Tier::One.roman(), "I");
        assert_eq!(Tier::Two.roman(), "II");
        assert_eq!(Tier::Three.roman(), "III");
        assert_eq!(Tier::Four.roman(), "IV");
    }

    #[test]
    fn thirty_starter_cards_twenty_base_four_per_color_and_ten_distinct_color_pair_fusions() {
        let cards = starter_cards();
        assert_eq!(cards.len(), 30);

        let base: Vec<&CardDef> = cards.iter().filter(|c| !c.is_combined()).collect();
        let fusions: Vec<&CardDef> = cards.iter().filter(|c| c.is_combined()).collect();
        assert_eq!(base.len(), 20);
        assert_eq!(fusions.len(), 10);
        assert_eq!(CURATED_FUSIONS.len(), 10);

        // 4 base cards per color across all 5 colors.
        let mut per_color: HashMap<CardColor, usize> = HashMap::new();
        let mut per_tier: HashMap<Tier, usize> = HashMap::new();
        for c in &base {
            *per_color.entry(c.primary).or_default() += 1;
            *per_tier.entry(c.tier).or_default() += 1;
            assert!(c.awoken.is_some(), "{} must have handcrafted AwokenSpec", c.name);
        }
        assert_eq!(per_color.len(), 5);
        assert!(per_color.values().all(|&n| n == 4), "{per_color:?}");
        assert_eq!(per_tier.get(&Tier::One), Some(&8));
        assert_eq!(per_tier.get(&Tier::Two), Some(&7));
        assert_eq!(per_tier.get(&Tier::Three), Some(&5));

        // Every color is represented in every Shop Tier (I, II, III).
        for tier in [Tier::One, Tier::Two, Tier::Three] {
            let colors: HashSet<CardColor> = base
                .iter()
                .filter(|c| c.tier == tier)
                .map(|c| c.primary)
                .collect();
            assert_eq!(colors.len(), 5, "tier {tier:?} missing a color: {colors:?}");
        }

        // All 10 dual-color pairs represented, every base card has a partner, max(a,b)+1 tiers.
        let mut color_pairs: HashSet<(&str, &str)> = HashSet::new();
        let mut partnered: HashSet<&str> = HashSet::new();
        for r in CURATED_FUSIONS {
            let a = by_name(r.parent_a);
            let b = by_name(r.parent_b);
            let res = by_name(r.result);
            assert!(!a.is_combined() && !b.is_combined());
            assert!(res.is_combined());
            assert_eq!(r.result_tier, a.tier.num().max(b.tier.num()) + 1, "{}", res.name);
            assert_eq!(res.tier.num(), r.result_tier, "{}", res.name);
            assert_eq!(
                res.lineage,
                Some(format!("{} × {}", a.name.to_uppercase(), b.name.to_uppercase()).as_str())
                    .map(|_| res.lineage.unwrap()),
                "{}",
                res.name
            );
            let expected_lineage = format!("{} × {}", a.name.to_uppercase(), b.name.to_uppercase());
            assert_eq!(res.lineage, Some(expected_lineage.as_str()), "{}", res.name);
            assert_eq!((res.primary, res.secondary), (a.primary, Some(b.primary)), "{}", res.name);
            assert!(res.seam_angle_deg.is_some(), "{} needs seam angle", res.name);

            let (c1, c2) = if a.primary.id() < b.primary.id() {
                (a.primary.id(), b.primary.id())
            } else {
                (b.primary.id(), a.primary.id())
            };
            assert!(color_pairs.insert((c1, c2)), "duplicate color pair ({c1}, {c2})");
            partnered.insert(r.parent_a);
            partnered.insert(r.parent_b);
        }
        assert_eq!(color_pairs.len(), 10, "must cover all 10 dual-color pairs");
        assert_eq!(partnered.len(), 20, "every base card must have a fusion partner");
    }

    #[test]
    fn pure_mode_pillars_and_four_spatial_directions_are_covered() {
        let all: Vec<Ability> = starter_cards()
            .iter()
            .flat_map(|c| {
                c.abilities
                    .iter()
                    .chain(c.awoken.iter().flat_map(|aw| aw.abilities.iter()))
                    .copied()
            })
            .collect();
        let has = |f: &dyn Fn(&Ability) -> bool| all.iter().any(f);
        assert!(has(&|a| matches!(a.effect, Effect::AddLaneAura { aura: AuraId::Shield, .. })));
        assert!(has(&|a| matches!(a.effect, Effect::AddLaneAura { aura: AuraId::Thorns, .. })));
        assert!(has(&|a| matches!(a.effect, Effect::AddLaneAura { aura: AuraId::Hex, .. })));
        assert!(has(&|a| matches!(a.effect, Effect::AddTeamAura { .. })));
        assert!(has(&|a| matches!(a.effect, Effect::Buff { target: Scope::AboveMe | Scope::AllAboveMe, .. })));
        assert!(has(&|a| matches!(a.effect, Effect::Buff { target: Scope::AllBelowMe, .. })));
        assert!(has(&|a| a.trigger == Trigger::OnStepUp));
        assert!(has(&|a| a.trigger == Trigger::LeftAllyStrikes));
        assert!(has(&|a| a.trigger == Trigger::RightAllyStrikes));
        assert!(has(&|a| matches!(a.effect, Effect::DamageEnemyPlayer { .. } | Effect::StealBattleHp { .. })));
        assert!(has(&|a| matches!(a.effect, Effect::HealBattleHp { .. })));
        assert!(has(&|a| matches!(a.effect, Effect::MultiStrike { times: 3 })));
        assert!(has(&|a| matches!(a.effect, Effect::DestroyAboveAndEmpower { .. })));
    }

    #[test]
    fn awoken_dual_wielder_strikes_three_times_and_awoken_cards_have_real_upgrades() {
        let dw = by_name("Dual Wielder");
        assert_eq!((dw.pwr, dw.hp), (1, 2));
        assert_eq!(dw.unit_spec_awoken(false).strikes, 2);
        let aw_dw = dw.unit_spec_awoken(true);
        assert_eq!((aw_dw.pwr, aw_dw.hp, aw_dw.strikes), (1, 4, 3));

        // Every base card's Awoken text differs meaningfully from its base text.
        for c in starter_cards().into_iter().filter(|c| !c.is_combined()) {
            let aw = c.awoken.expect("base card has AwokenSpec");
            assert_ne!(aw.idea_text, c.idea_text, "{} Awoken text must upgrade idea", c.name);
        }
    }

    #[test]
    fn copy_ideas_multi_strike_and_tokens_cannot_be_copied() {
        for name in ["Mimic", "Apprentice", "Lich", "Battle Mage", "Dual Wielder"] {
            assert!(!by_name(name).is_copyable(), "{name}");
        }
        for t in TOKENS {
            let c = token_card(t);
            assert!(c.abilities.is_empty() && c.idea_text.is_empty() && !c.is_copyable());
        }
        for name in [
            "Knight",
            "Squire",
            "Archer",
            "Hexer",
            "Druid",
            "Dragon Egg",
            "Pack Leader",
            "Necromancer",
            "Vampire",
        ] {
            assert!(by_name(name).is_copyable(), "{name}");
        }
    }

    #[test]
    fn death_and_summon_loops_are_bounded() {
        for c in starter_cards() {
            for a in c
                .abilities
                .iter()
                .chain(c.awoken.iter().flat_map(|aw| aw.abilities.iter()))
            {
                if matches!(a.trigger, Trigger::AllyDies | Trigger::EnemyDies)
                    && matches!(a.effect, Effect::Summon { .. })
                {
                    assert_eq!(a.limit, Limit::OncePerTurn, "{}", c.name);
                }
                if let Trigger::StartOfTurns { first, last } = a.trigger {
                    assert!(first >= 1 && last - first < 3, "{}: bounded turns", c.name);
                }
            }
        }
    }

    #[test]
    fn every_aura_on_a_card_is_named_in_its_copy_with_the_right_glyph() {
        for c in starter_cards() {
            let variants: Vec<(&str, &[Ability])> = std::iter::once((c.idea_text, c.abilities))
                .chain(c.awoken.iter().map(|aw| (aw.idea_text, aw.abilities)))
                .collect();
            for (copy, abilities) in variants {
                for a in abilities {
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
                        copy.contains(&format!("[{tag}:{}", def.name)),
                        "{} names {} in its copy: {copy}",
                        c.name,
                        def.name
                    );
                }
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
    fn all_fifty_card_texts_are_valid_markup_short_and_plain_english() {
        let mut checked = 0usize;
        for c in starter_cards() {
            let variants: Vec<(&str, &str)> = std::iter::once(("base", c.idea_text))
                .chain(c.awoken.iter().map(|aw| ("awoken", aw.idea_text)))
                .collect();
            for (kind, raw) in variants {
                checked += 1;
                let text = crate::rich_text::plain_text(raw);
                assert!(
                    !text.contains('['),
                    "{} ({kind}): unparsed markup in {text:?}",
                    c.name
                );
                let words = text.split_whitespace().count();
                assert!(words <= 18, "{} ({kind}): {words} tokens -> {text}", c.name);
                assert!(
                    !text.to_lowercase().contains("top"),
                    "{} ({kind}): avoid 'top': {text}",
                    c.name
                );
            }
        }
        assert_eq!(checked, 50);
    }

    #[test]
    fn starter_run_catalog_validates_cleanly() {
        let cat = starter_run_catalog();
        assert_eq!(cat.cards.len(), 30);
        assert_eq!(cat.fusions.len(), 10);
        assert_eq!(cat.max_shop_tier(), 3);
        assert!(cat.validate().is_ok(), "{:?}", cat.validate());
    }

    #[test]
    fn every_starter_card_token_and_aura_has_a_linted_portrait_recipe() {
        #[derive(serde::Deserialize)]
        struct RecipeCatalogFile {
            cards: HashMap<String, arena_card_render::recipe::PortraitRecipe>,
            auras: HashMap<String, arena_card_render::recipe::PortraitRecipe>,
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/cards/recipes.json");
        let raw = std::fs::read_to_string(&path).expect("read assets/cards/recipes.json");
        let catalog: RecipeCatalogFile =
            serde_json::from_str(&raw).expect("parse assets/cards/recipes.json");
        let cards = starter_cards().into_iter().chain(TOKENS.map(token_card));
        for c in cards {
            let rec = catalog
                .cards
                .get(c.recipe_id)
                .unwrap_or_else(|| panic!("{}: missing recipe '{}'", c.name, c.recipe_id));
            arena_card_render::recipe::lint_recipe(rec)
                .unwrap_or_else(|errs| panic!("{}: lint failed: {}", c.name, errs.join("; ")));
        }
        for a in AURAS {
            let id = a.name.to_lowercase();
            let rec = catalog
                .auras
                .get(&id)
                .unwrap_or_else(|| panic!("missing aura recipe '{id}'"));
            arena_card_render::recipe::lint_recipe(rec)
                .unwrap_or_else(|errs| panic!("aura '{id}': lint failed: {}", errs.join("; ")));
        }
    }

    #[test]
    fn the_engine_reads_every_starter_card_and_teams_fight_to_an_end() {
        let cards = starter_cards();
        let spec = |n: &str| by_name(n).unit_spec();
        assert_eq!(spec("Dual Wielder").strikes, 2);
        assert_eq!(spec("Knight").abilities.len(), 1);
        let lich = spec("Lich");
        assert_eq!(lich.abilities[0].trigger, engine::Trigger::EnemyDeath);
        assert!(lich.abilities[0].once_per_round);
        assert_eq!(spec("Beastmaster").abilities[0].rounds, Some((1, 3)));
        match &spec("Pack Leader").abilities[0].effect {
            engine::Effect::Summon { unit, .. } => {
                assert_eq!((unit.name.as_str(), unit.pwr, unit.hp, unit.strikes), ("Wolf", 2, 2, 2))
            }
            other => panic!("Pack Leader summons, got {other:?}"),
        }

        let team = |idx: [usize; 5]| -> engine::Team { idx.map(|i| Some(cards[i].unit_spec())) };
        let lineups = [
            ([0, 1, 2, 3, 4], [5, 6, 7, 8, 9]),
            ([12, 14, 16, 18, 20], [13, 15, 17, 19, 21]),
            ([22, 23, 24, 25, 26], [27, 28, 29, 10, 11]),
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
