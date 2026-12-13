//! Frozen Closed AST & Starter Card Registry for Arena of Ideas 3×3 Flip-Reveal Chain Grid
//! (`makscee/games#50` §4–§5, Slice 1 `makscee/games#51`).
//!
//! Every card (starter or community-pitched) is defined strictly through [`EffectClause`]
//! using only the closed enums in this module — zero card-name exceptions in the combat engine.

use serde::{Deserialize, Serialize};

pub use crate::grid_lint::{
    CardLintConfig, CardLintReport, GRID_CARD_WIDTH_PX, GRID_IDEA_MAX_WIDTH_PX, LINT_FONT_SIZE_PX,
    LINT_MAX_LINES, SHOP_CARD_WIDTH_PX, SHOP_IDEA_MAX_WIDTH_PX, lint_card, lint_catalog,
    run_golden_comparison_fixture, static_clause_budget, static_tier_budget_caps,
    wrap_line_count_pt_serif,
};

/// The five philosophical colors of Arena of Ideas (self-contained so Slice 3 can delete `cards.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GridColor {
    #[serde(alias = "Gold", alias = "gold")]
    Solar,
    #[serde(alias = "crimson")]
    Crimson,
    #[serde(alias = "cobalt")]
    Cobalt,
    #[serde(alias = "emerald")]
    Emerald,
    #[serde(alias = "violet")]
    Violet,
}

impl GridColor {
    pub const fn id(self) -> &'static str {
        match self {
            GridColor::Solar => "solar",
            GridColor::Crimson => "crimson",
            GridColor::Cobalt => "cobalt",
            GridColor::Emerald => "emerald",
            GridColor::Violet => "violet",
        }
    }

    pub const fn accent_srgb(self) -> [f32; 3] {
        match self {
            GridColor::Solar => [0.86, 0.68, 0.24],
            GridColor::Crimson => [0.84, 0.22, 0.20],
            GridColor::Cobalt => [0.24, 0.58, 0.90],
            GridColor::Emerald => [0.20, 0.70, 0.40],
            GridColor::Violet => [0.64, 0.28, 0.86],
        }
    }
}

/// Shop tier (`I`, `II`, `III`). Tokens use `GridTier::I` with `is_token = true`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GridTier {
    I,
    II,
    III,
    IV,
}

impl GridTier {
    pub const fn num(self) -> u8 {
        match self {
            GridTier::I => 1,
            GridTier::II => 2,
            GridTier::III => 3,
            GridTier::IV => 4,
        }
    }

    pub const fn roman(self) -> &'static str {
        match self {
            GridTier::I => "I",
            GridTier::II => "II",
            GridTier::III => "III",
            GridTier::IV => "IV",
        }
    }
}

/// Closed set of 2 card tags (zero named card exclusions).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CardTags {
    /// Excluded from `CopyRevealedOpposite` (`Mimic`).
    pub no_copy: bool,
    /// Excluded from `Resurrect` (`Lich`).
    pub no_resurrect: bool,
}

/// Closed set of 2 clause flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClauseFlags {
    /// Hostile action bypasses `Ward` (e.g., Golden `Plague Rat`, Golden `Witch`).
    pub pierces_ward: bool,
    /// Used by `OnHostileTargetWhileFaceDown` trap clauses to block the incoming hostile action.
    pub cancels_hostile_action: bool,
}

impl ClauseFlags {
    pub const fn pierces_ward() -> Self {
        Self {
            pierces_ward: true,
            cancels_hostile_action: false,
        }
    }

    pub const fn cancels_hostile() -> Self {
        Self {
            pierces_ward: false,
            cancels_hostile_action: true,
        }
    }
}

/// Closed set of 3 triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Trigger {
    OnReveal,
    OnHostileTargetWhileFaceDown,
    StartOfShop,
}

/// Closed set of 10 conditions + `Not(Box<Condition>)` (zero branch ambiguity).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Condition {
    Always,
    Not(Box<Condition>),
    InCenter,
    InCorner,
    IsOpeningPair,
    EnemyZeroShield,
    EnemyZeroPoison,
    OppositeRevealed,
    OppositeEmpty,
    FirstRevealOfCard,
    /// Conditional chaining (`→`): executes only if the preceding action succeeded.
    IfPreviousSucceeded,
}

impl Condition {
    #[allow(clippy::should_implement_trait)]
    pub fn not(inner: Condition) -> Self {
        Condition::Not(Box::new(inner))
    }
}

/// Closed set of 2 player targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayerTarget {
    Controller,
    Foe,
}

/// Closed set of 14 slot targets with deterministic `Above → Left → Right → Below` ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SlotTarget {
    SelfSlot,
    Opposite,
    Above,
    Below,
    Left,
    AdjacentAllies,
    RevealedAdjacent(u8),
    RowAndColumn,
    OppositeColumn,
    OppositePlusFirstAdjacent,
    EmptyAdjacent,
    FirstEmptyAdjacent,
    EmptySlotsGridOrder(u8),
    FriendlyTokens(u8),
}

/// Unified target enum for [`EffectClause`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    Player(PlayerTarget),
    Slot(SlotTarget),
}

/// Closed set of 7 scalars.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Scalar {
    Const(i32),
    PerEmptyAdjacent { base: i32, step: i32, cap: i32 },
    ControllerShield { ratio: f32, cap: i32, projected: bool },
    DestroyedCount(i32),
    CleansedPoison { base: i32, step: i32 },
    EnemyPoisonCapped(i32),
    HalfOrFullLastHit,
}

/// Atomic combat pair phases (`1..=6`), each combat primitive pinned to one exact phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CombatPhase {
    Phase1,
    Phase2,
    Phase3a,
    Phase3b,
    Phase3c,
    Phase4,
    Phase5,
    Phase6,
}

/// Complete closed primitive set:
/// - 1 Evaluation-Time Expansion (`CopyRevealedOpposite`)
/// - 24 Combat Primitives pinned to Phases 1–6
/// - 5 Shop Primitives (`StartOfShop`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Primitive {
    // Evaluation-time expansion (1)
    CopyRevealedOpposite { times: u8, base_only: bool },

    // Phase 1 — Self-Setup (4)
    GainShield,
    GrantWard,
    CleansePoison,
    GrantReflect { full: bool },

    // Phase 2 — Hostile Board & Traps (6)
    BreakWard,
    Destroy,
    Seal,
    StealWard,
    SwapOpposite,
    /// Starter-only (`Golden Mirror Trap`).
    RehideTrapOnce,

    // Phase 3a–3b — Shield Strip/Steal & Damage (3)
    StripShield,
    StealShield,
    DealDamage,

    // Phase 3c — Post-defense self-Shield debit (1)
    SpendHalfShield,

    // Phase 4 — Healing with 0 HP Lock (1)
    Heal,

    // Phase 5 — Halving Poison (4)
    ApplyPoison,
    DoublePoisonCapped,
    /// Starter-only (`Golden Venom Vial`).
    SkipNextPoisonDecay,
    /// Starter-only (`Golden Purifier`).
    TransferPoison,

    // Phase 6 — Summons, Resurrections, Flips & Queue (5)
    SummonToken { warded: bool },
    Resurrect,
    FlipFaceDown,
    ImmediateReveal,
    SetNextEcho,

    // Shop Primitives (5 bounded levers)
    GainShopGold,
    DestroyNeighbor,
    TransformIntoAdjacent { copies: u8, max_unlocked_tier: bool },
    AddCopyToNeighbor { bag_sourced: bool, max_tier: u8 },
    GrantNextBattleWard,
}

impl Primitive {
    /// Fixed Atomic Pair Phase for combat primitives (`None` for shop or expansion primitives).
    pub const fn combat_phase(self) -> Option<CombatPhase> {
        match self {
            Primitive::GainShield
            | Primitive::GrantWard
            | Primitive::CleansePoison
            | Primitive::GrantReflect { .. } => Some(CombatPhase::Phase1),

            Primitive::BreakWard
            | Primitive::Destroy
            | Primitive::Seal
            | Primitive::StealWard
            | Primitive::SwapOpposite
            | Primitive::RehideTrapOnce => Some(CombatPhase::Phase2),

            Primitive::StripShield | Primitive::StealShield => Some(CombatPhase::Phase3a),
            Primitive::DealDamage => Some(CombatPhase::Phase3b),
            Primitive::SpendHalfShield => Some(CombatPhase::Phase3c),

            Primitive::Heal => Some(CombatPhase::Phase4),

            Primitive::ApplyPoison
            | Primitive::DoublePoisonCapped
            | Primitive::SkipNextPoisonDecay
            | Primitive::TransferPoison => Some(CombatPhase::Phase5),

            Primitive::SummonToken { .. }
            | Primitive::Resurrect
            | Primitive::FlipFaceDown
            | Primitive::ImmediateReveal
            | Primitive::SetNextEcho => Some(CombatPhase::Phase6),

            Primitive::CopyRevealedOpposite { .. }
            | Primitive::GainShopGold
            | Primitive::DestroyNeighbor
            | Primitive::TransformIntoAdjacent { .. }
            | Primitive::AddCopyToNeighbor { .. }
            | Primitive::GrantNextBattleWard => None,
        }
    }

    pub const fn is_shop_primitive(self) -> bool {
        matches!(
            self,
            Primitive::GainShopGold
                | Primitive::DestroyNeighbor
                | Primitive::TransformIntoAdjacent { .. }
                | Primitive::AddCopyToNeighbor { .. }
                | Primitive::GrantNextBattleWard
        )
    }

    pub const fn is_starter_only(self) -> bool {
        matches!(
            self,
            Primitive::RehideTrapOnce | Primitive::SkipNextPoisonDecay | Primitive::TransferPoison
        )
    }
}

/// One atomic clause in a card's Base or Golden AST definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectClause {
    pub trigger: Trigger,
    pub condition: Condition,
    pub primitive: Primitive,
    pub target: Target,
    pub scalar: Scalar,
    pub flags: ClauseFlags,
}

impl EffectClause {
    pub fn new(
        trigger: Trigger,
        condition: Condition,
        primitive: Primitive,
        target: Target,
        scalar: Scalar,
    ) -> Self {
        Self {
            trigger,
            condition,
            primitive,
            target,
            scalar,
            flags: ClauseFlags::default(),
        }
    }

    pub fn with_flags(mut self, flags: ClauseFlags) -> Self {
        self.flags = flags;
        self
    }
}

/// Complete definition of one card in the 3×3 Flip-Reveal Chain Grid catalog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GridCardDef {
    pub id: String,
    pub name: String,
    pub tier: GridTier,
    pub color: GridColor,
    pub is_token: bool,
    pub is_shop_card: bool,
    /// Optional Portrait Forge v2 key in `assets/cards/forge_recipes.json`; `None` uses sigil fallback.
    pub portrait_recipe: Option<String>,
    pub tags: CardTags,
    pub base_copy: String,
    pub golden_copy: String,
    pub base_clauses: Vec<EffectClause>,
    pub golden_clauses: Vec<EffectClause>,
}

impl GridCardDef {
    pub fn clauses(&self, golden: bool) -> &[EffectClause] {
        if golden {
            &self.golden_clauses
        } else {
            &self.base_clauses
        }
    }

    pub fn printed_copy(&self, golden: bool) -> &str {
        if golden {
            &self.golden_copy
        } else {
            &self.base_copy
        }
    }
}

/// Immutable catalog of grid cards (27 starter cards + `skeleton` token).
#[derive(Debug, Clone)]
pub struct GridCatalog {
    pub cards: Vec<GridCardDef>,
}

impl GridCatalog {
    pub fn starter() -> Self {
        Self {
            cards: starter_grid_cards(),
        }
    }

    pub fn from_cards(cards: Vec<GridCardDef>) -> Self {
        Self { cards }
    }

    pub fn card(&self, id: &str) -> Option<&GridCardDef> {
        self.cards.iter().find(|c| c.id == id)
    }

    /// The 27 shop-eligible starter cards (excluding `skeleton` token).
    pub fn shop_cards(&self) -> Vec<&GridCardDef> {
        self.cards.iter().filter(|c| !c.is_token).collect()
    }

    /// The 6 fully wired Slice 1 walk cards (covering all 5 colors + sigil fallback).
    pub fn walk_card_ids() -> &'static [&'static str] {
        &[
            "sun_idol",
            "pyromancer",
            "cinder",
            "vampire",
            "venom_vial",
            "mirror_trap",
        ]
    }
}

impl GridCatalog {
    /// Reveal-based versions of the five gallery capstones. The legacy daily
    /// catalog stays fixed so existing match records remain reproducible.
    pub fn campaign() -> Self {
        use Condition::*;
        use GridColor::*;
        use PlayerTarget::*;
        use Primitive::*;
        use Scalar::*;
        use SlotTarget::*;
        use Target::*;
        use Trigger::*;
        let mut catalog = Self::starter();
        let clause = |p, t, s| EffectClause::new(OnReveal, Always, p, t, Const(s));
        let shield = |v| clause(GainShield, Player(Controller), v);
        let hit = |v| clause(DealDamage, Player(Foe), v);
        let heal = |v| clause(Heal, Player(Controller), v);
        let echo = || clause(SetNextEcho, Player(Controller), 1);
        for card in &mut catalog.cards {
            match card.id.as_str() {
                "cinder" => {
                    card.base_copy = "Deal 3. If first in battle, Echo your next card.".into();
                    card.golden_copy =
                        "Deal 7. If first, gain 5 Shield and Echo your next card.".into();
                    let opening = EffectClause::new(
                        OnReveal,
                        IsOpeningPair,
                        SetNextEcho,
                        Player(Controller),
                        Const(1),
                    );
                    card.base_clauses = vec![hit(3), opening.clone()];
                    card.golden_clauses = vec![
                        hit(7),
                        opening,
                        EffectClause::new(
                            OnReveal,
                            IsOpeningPair,
                            GainShield,
                            Player(Controller),
                            Const(5),
                        ),
                    ];
                }
                "thorn_wall" => {
                    card.base_copy = "Gain 5 Shield. Reflect half the next hit of 6+.".into();
                    card.golden_copy = "Gain 10 Shield. Reflect the next hit of 6+ in full.".into();
                    card.base_clauses = vec![
                        shield(5),
                        clause(GrantReflect { full: false }, Player(Controller), 1),
                    ];
                    card.golden_clauses = vec![
                        shield(10),
                        clause(GrantReflect { full: true }, Player(Controller), 1),
                    ];
                }
                "inquisitor" => {
                    card.base_copy = "Break column Wards. Strip 6 Shield. Deal 5.".into();
                    card.base_clauses = vec![
                        clause(BreakWard, Slot(OppositeColumn), 1),
                        clause(StripShield, Player(Foe), 6),
                        hit(5),
                    ];
                }
                _ => {}
            }
        }
        let mut add = |id: &str, name: &str, color, base: &str, gold: &str, b, g| {
            catalog.cards.push(grid_card(
                id,
                name,
                GridTier::IV,
                color,
                false,
                Some(id),
                CardTags::default(),
                base,
                gold,
                b,
                g,
            ))
        };
        add(
            "guardian_angel",
            "Guardian Angel",
            Solar,
            "Gain 8 Shield. Ward neighbors. Heal 5.",
            "Gain 13 Shield. Ward row and column. Heal 9.",
            vec![
                shield(8),
                clause(GrantWard, Slot(AdjacentAllies), 1),
                heal(5),
            ],
            vec![
                shield(13),
                clause(GrantWard, Slot(RowAndColumn), 1),
                heal(9),
            ],
        );
        add(
            "ragnarok",
            "Ragnarok",
            Crimson,
            "Strip 5 Shield. Deal 7. Echo your next card.",
            "Strip 10 Shield. Deal 12. Echo your next card.",
            vec![clause(StripShield, Player(Foe), 5), hit(7), echo()],
            vec![clause(StripShield, Player(Foe), 10), hit(12), echo()],
        );
        add(
            "time_spiral",
            "Time Spiral",
            Cobalt,
            "Turn 2 revealed neighbors face-down. Gain 7 Shield.",
            "Turn revealed neighbors face-down. Gain 12 Shield.",
            vec![
                clause(FlipFaceDown, Slot(RevealedAdjacent(2)), 1),
                shield(7),
            ],
            vec![
                clause(FlipFaceDown, Slot(RevealedAdjacent(4)), 1),
                shield(12),
            ],
        );
        let transfer = EffectClause::new(
            OnReveal,
            Always,
            TransferPoison,
            Player(Foe),
            CleansedPoison { base: 0, step: 1 },
        );
        let spring = |hp, n| {
            vec![
                heal(hp),
                clause(CleansePoison, Player(Controller), 99),
                transfer.clone(),
                clause(ApplyPoison, Player(Foe), n),
            ]
        };
        add(
            "eternal_spring",
            "Eternal Spring",
            Emerald,
            "Heal 7. Cleanse. Send half cleared Poison plus 4.",
            "Heal 12. Cleanse. Send half cleared Poison plus 7.",
            spring(7, 4),
            spring(12, 7),
        );
        let choir = |n, d| {
            vec![
                hit(d),
                clause(Resurrect, Slot(EmptySlotsGridOrder(n)), i32::from(n)),
                clause(SummonToken { warded: true }, Slot(EmptyAdjacent), 3),
            ]
        };
        add(
            "death_choir",
            "Death Choir",
            Violet,
            "Deal 6. Revive 2. Fill empty neighbors with Warded Skeletons.",
            "Deal 10. Revive 3. Fill empty neighbors with Warded Skeletons.",
            choir(2, 6),
            choir(3, 10),
        );
        catalog
    }
}

/// Token ID used by `SummonToken` (`Skeleton`).
pub const SKELETON_TOKEN_ID: &str = "skeleton";

#[allow(clippy::too_many_arguments)]
fn grid_card(
    id: &str,
    name: &str,
    tier: GridTier,
    color: GridColor,
    is_shop_card: bool,
    portrait_recipe: Option<&str>,
    tags: CardTags,
    base_copy: &str,
    golden_copy: &str,
    base_clauses: Vec<EffectClause>,
    golden_clauses: Vec<EffectClause>,
) -> GridCardDef {
    GridCardDef {
        id: id.to_string(),
        name: name.to_string(),
        tier,
        color,
        is_token: false,
        is_shop_card,
        portrait_recipe: portrait_recipe.map(str::to_string),
        tags,
        base_copy: base_copy.to_string(),
        golden_copy: golden_copy.to_string(),
        base_clauses,
        golden_clauses,
    }
}

/// Returns all 27 starter cards + `skeleton` token with complete Base and Golden closed-AST
/// definitions (`makscee/games#50` §4–§5, zero card-name exceptions).
pub fn starter_grid_cards() -> Vec<GridCardDef> {
    use Condition::*;
    use GridColor::*;
    use GridTier::*;
    use PlayerTarget::*;
    use Primitive::*;
    use Scalar::*;
    use SlotTarget::*;
    use Target::*;
    use Trigger::*;

    vec![
        // ================= Tier I — Foundations (9 cards) =================
        // 1. Sun Idol
        grid_card(
            "sun_idol",
            "Sun Idol",
            I,
            Solar,
            false,
            Some("knight"),
            CardTags::default(),
            "+5 Shield. In Center: +9 Shield instead.",
            "+10 Shield. In Center: +15 Shield & heal half Shield.",
            vec![
                EffectClause::new(OnReveal, Condition::not(InCenter), GainShield, Player(Controller), Const(5)),
                EffectClause::new(OnReveal, InCenter, GainShield, Player(Controller), Const(9)),
            ],
            vec![
                EffectClause::new(OnReveal, Condition::not(InCenter), GainShield, Player(Controller), Const(10)),
                EffectClause::new(OnReveal, InCenter, GainShield, Player(Controller), Const(15)),
                EffectClause::new(
                    OnReveal,
                    InCenter,
                    Heal,
                    Player(Controller),
                    ControllerShield { ratio: 0.5, cap: 99, projected: true },
                ),
            ],
        ),
        // 2. Purifier
        grid_card(
            "purifier",
            "Purifier",
            I,
            Solar,
            false,
            Some("purifier"),
            CardTags::default(),
            "Cleanse Poison. +4 Shield (+1/Poison) & deal 2 dmg.",
            "Cleanse Poison. +8 Shield (+2/Poison), send half & 5 dmg.",
            vec![
                EffectClause::new(OnReveal, Always, CleansePoison, Player(Controller), Const(99)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    GainShield,
                    Player(Controller),
                    CleansedPoison { base: 4, step: 1 },
                ),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(2)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, CleansePoison, Player(Controller), Const(99)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    GainShield,
                    Player(Controller),
                    CleansedPoison { base: 8, step: 2 },
                ),
                EffectClause::new(
                    OnReveal,
                    Always,
                    TransferPoison,
                    Player(Foe),
                    CleansedPoison { base: 0, step: 1 },
                ),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(5)),
            ],
        ),
        // 3. Tax Shrine (Shop)
        grid_card(
            "tax_shrine",
            "Tax Shrine",
            I,
            Solar,
            true,
            Some("tax_shrine"),
            CardTags::default(),
            "Shop: +1g per empty neighbor (max 2). Reveal: +5 Shield.",
            "Shop: +2g per empty neighbor & Ward left. Reveal: +10 Shield.",
            vec![
                EffectClause::new(
                    StartOfShop,
                    Always,
                    GainShopGold,
                    Player(Controller),
                    PerEmptyAdjacent { base: 0, step: 1, cap: 2 },
                ),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(5)),
            ],
            vec![
                EffectClause::new(
                    StartOfShop,
                    Always,
                    GainShopGold,
                    Player(Controller),
                    PerEmptyAdjacent { base: 0, step: 2, cap: 8 },
                ),
                EffectClause::new(StartOfShop, Always, GrantNextBattleWard, Slot(Left), Const(1)),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(10)),
            ],
        ),
        // 4. Pyromancer
        grid_card(
            "pyromancer",
            "Pyromancer",
            I,
            Crimson,
            false,
            Some("archer"),
            CardTags::default(),
            "Deal 4 damage, or 6 in a corner instead.",
            "9 damage. Corners deal 13 instead & grant Ward.",
            vec![
                EffectClause::new(OnReveal, Condition::not(InCorner), DealDamage, Player(Foe), Const(4)),
                EffectClause::new(OnReveal, InCorner, DealDamage, Player(Foe), Const(6)),
            ],
            vec![
                EffectClause::new(OnReveal, Condition::not(InCorner), DealDamage, Player(Foe), Const(9)),
                EffectClause::new(OnReveal, InCorner, DealDamage, Player(Foe), Const(13)),
                EffectClause::new(OnReveal, InCorner, GrantWard, Slot(SelfSlot), Const(1)),
            ],
        ),
        // 5. Cinder (sigil fallback)
        grid_card(
            "cinder",
            "Cinder",
            I,
            Crimson,
            false,
            Some("cinder"),
            CardTags::default(),
            "4 damage. On reveal 1 deal 6 instead.",
            "8 damage. On reveal 1 deal 12 instead & gain 5 Shield.",
            vec![
                EffectClause::new(OnReveal, Condition::not(IsOpeningPair), DealDamage, Player(Foe), Const(4)),
                EffectClause::new(OnReveal, IsOpeningPair, DealDamage, Player(Foe), Const(6)),
            ],
            vec![
                EffectClause::new(OnReveal, Condition::not(IsOpeningPair), DealDamage, Player(Foe), Const(8)),
                EffectClause::new(OnReveal, IsOpeningPair, DealDamage, Player(Foe), Const(12)),
                EffectClause::new(OnReveal, IsOpeningPair, GainShield, Player(Controller), Const(5)),
            ],
        ),
        // 6. Vampire
        grid_card(
            "vampire",
            "Vampire",
            I,
            Violet,
            false,
            Some("vampire"),
            CardTags::default(),
            "Deal 2 and heal 2. Foe starts unshielded: 3 each instead.",
            "Steal 4 Shield; deal 5 & heal 5 (0 Shield: 7 & 6 instead).",
            vec![
                EffectClause::new(OnReveal, Condition::not(EnemyZeroShield), DealDamage, Player(Foe), Const(2)),
                EffectClause::new(OnReveal, Condition::not(EnemyZeroShield), Heal, Player(Controller), Const(2)),
                EffectClause::new(OnReveal, EnemyZeroShield, DealDamage, Player(Foe), Const(3)),
                EffectClause::new(OnReveal, EnemyZeroShield, Heal, Player(Controller), Const(3)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, StealShield, Player(Foe), Const(4)),
                EffectClause::new(OnReveal, EnemyZeroShield, DealDamage, Player(Foe), Const(7)),
                EffectClause::new(OnReveal, EnemyZeroShield, Heal, Player(Controller), Const(6)),
                EffectClause::new(OnReveal, Condition::not(EnemyZeroShield), DealDamage, Player(Foe), Const(5)),
                EffectClause::new(OnReveal, Condition::not(EnemyZeroShield), Heal, Player(Controller), Const(5)),
            ],
        ),
        // 7. Venom Vial
        grid_card(
            "venom_vial",
            "Venom Vial",
            I,
            Emerald,
            false,
            Some("venom_vial"),
            CardTags::default(),
            "Give the enemy 3 Poison.",
            "Apply 6 Poison. No decay on the next tick.",
            vec![EffectClause::new(OnReveal, Always, ApplyPoison, Player(Foe), Const(3))],
            vec![
                EffectClause::new(OnReveal, Always, ApplyPoison, Player(Foe), Const(6)),
                EffectClause::new(OnReveal, Always, SkipNextPoisonDecay, Player(Foe), Const(1)),
            ],
        ),
        // 8. Hermit
        grid_card(
            "hermit",
            "Hermit",
            I,
            Emerald,
            false,
            Some("treant"),
            CardTags::default(),
            "3 damage +1 per empty neighbor.",
            "7 damage. Each empty neighbor adds 2 damage & 2 Shield.",
            vec![EffectClause::new(
                OnReveal,
                Always,
                DealDamage,
                Player(Foe),
                PerEmptyAdjacent { base: 3, step: 1, cap: 7 },
            )],
            vec![
                EffectClause::new(
                    OnReveal,
                    Always,
                    DealDamage,
                    Player(Foe),
                    PerEmptyAdjacent { base: 7, step: 2, cap: 15 },
                ),
                EffectClause::new(
                    OnReveal,
                    Always,
                    GainShield,
                    Player(Controller),
                    PerEmptyAdjacent { base: 0, step: 2, cap: 8 },
                ),
            ],
        ),
        // 9. Mirror Trap
        grid_card(
            "mirror_trap",
            "Mirror Trap",
            I,
            Cobalt,
            false,
            Some("hexer"),
            CardTags::default(),
            "Hidden: block enemy targeting. Hit 7. Reveal: +5 Shield, hit 2.",
            "Hidden: counter for 12. Re-hide once. Reveal: +9 Shield, hit 5.",
            vec![
                EffectClause::new(
                    OnHostileTargetWhileFaceDown,
                    Always,
                    DealDamage,
                    Player(Foe),
                    Const(7),
                )
                .with_flags(ClauseFlags::cancels_hostile()),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(5)),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(2)),
            ],
            vec![
                EffectClause::new(
                    OnHostileTargetWhileFaceDown,
                    Always,
                    DealDamage,
                    Player(Foe),
                    Const(12),
                )
                .with_flags(ClauseFlags::cancels_hostile()),
                EffectClause::new(
                    OnHostileTargetWhileFaceDown,
                    Always,
                    RehideTrapOnce,
                    Slot(SelfSlot),
                    Const(1),
                ),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(9)),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(5)),
            ],
        ),

        // ================= Tier II — Engine Drivers, Shop Engines & Counters (10 cards) =================
        // 10. Bastion
        grid_card(
            "bastion",
            "Bastion",
            II,
            Solar,
            false,
            Some("captain"),
            CardTags::default(),
            "+5 Shield. Give adjacent allies Ward.",
            "+11 Shield. Give your Row & Column Ward.",
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(5)),
                EffectClause::new(OnReveal, Always, GrantWard, Slot(AdjacentAllies), Const(1)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(11)),
                EffectClause::new(OnReveal, Always, GrantWard, Slot(RowAndColumn), Const(1)),
            ],
        ),
        // 11. Unbinder
        grid_card(
            "unbinder",
            "Unbinder",
            II,
            Solar,
            false,
            Some("squire"),
            CardTags::default(),
            "Turn the card above face-down. Gain 2 Shield.",
            "Turn 2 revealed neighbors face-down. +6 Shield.",
            vec![
                EffectClause::new(OnReveal, Always, FlipFaceDown, Slot(Above), Const(1)),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(2)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, FlipFaceDown, Slot(RevealedAdjacent(2)), Const(1)),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(6)),
            ],
        ),
        // 12. War Horn
        grid_card(
            "war_horn",
            "War Horn",
            II,
            Crimson,
            false,
            Some("bannerman"),
            CardTags::default(),
            "+3 Shield. Echo the next card’s base effect.",
            "+8 Shield & Ward. Echo the next card’s base effect.",
            vec![
                EffectClause::new(OnReveal, Always, SetNextEcho, Player(Controller), Const(1)),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(3)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, SetNextEcho, Player(Controller), Const(1)),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(8)),
                EffectClause::new(OnReveal, Always, GrantWard, Slot(SelfSlot), Const(1)),
            ],
        ),
        // 13. Blood Altar
        grid_card(
            "blood_altar",
            "Blood Altar",
            II,
            Crimson,
            false,
            Some("blood_altar"),
            CardTags::default(),
            "Sacrifice the ally below to deal 6 and heal 2.",
            "Destroy below → deal 12, heal 4 & flip above down.",
            vec![
                EffectClause::new(OnReveal, Always, Destroy, Slot(Below), Const(1)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, DealDamage, Player(Foe), Const(6)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, Heal, Player(Controller), Const(2)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, Destroy, Slot(Below), Const(1)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, DealDamage, Player(Foe), Const(12)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, Heal, Player(Controller), Const(4)),
                EffectClause::new(OnReveal, IfPreviousSucceeded, FlipFaceDown, Slot(Above), Const(1)),
            ],
        ),
        // 14. Necromancer
        grid_card(
            "necromancer",
            "Necromancer",
            II,
            Violet,
            false,
            Some("necromancer"),
            CardTags::default(),
            "6 damage. Fill empty neighbors with 2-damage Skeletons.",
            "9 damage. Fill empty neighbors with Warded 3-dmg Skeletons.",
            vec![
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(6)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    SummonToken { warded: false },
                    Slot(EmptyAdjacent),
                    Const(2),
                ),
            ],
            vec![
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(9)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    SummonToken { warded: true },
                    Slot(EmptyAdjacent),
                    Const(3),
                ),
            ],
        ),
        // 15. Soul Crucible (Shop)
        grid_card(
            "soul_crucible",
            "Soul Crucible",
            II,
            Violet,
            true,
            Some("cultist"),
            CardTags::default(),
            "Shop: Destroy below → +3g. Reveal: deal 5 dmg.",
            "Shop: Sacrifice below. +3g, copy above (I–II). Deal 9.",
            vec![
                EffectClause::new(StartOfShop, Always, DestroyNeighbor, Slot(Below), Const(1)),
                EffectClause::new(
                    StartOfShop,
                    IfPreviousSucceeded,
                    GainShopGold,
                    Player(Controller),
                    Const(3),
                ),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(5)),
            ],
            vec![
                EffectClause::new(StartOfShop, Always, DestroyNeighbor, Slot(Below), Const(1)),
                EffectClause::new(
                    StartOfShop,
                    IfPreviousSucceeded,
                    GainShopGold,
                    Player(Controller),
                    Const(3),
                ),
                EffectClause::new(
                    StartOfShop,
                    IfPreviousSucceeded,
                    AddCopyToNeighbor {
                        bag_sourced: true,
                        max_tier: 2,
                    },
                    Slot(Above),
                    Const(1),
                ),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(9)),
            ],
        ),
        // 16. Plague Rat
        grid_card(
            "plague_rat",
            "Plague Rat",
            II,
            Emerald,
            false,
            Some("wolf"),
            CardTags::default(),
            "First time: swap with opposite. Later: poison your side 1.",
            "Swap through Ward. Poison foe 1. Later: poison own side 3.",
            vec![
                EffectClause::new(OnReveal, FirstRevealOfCard, SwapOpposite, Slot(Opposite), Const(1)),
                EffectClause::new(
                    OnReveal,
                    Condition::not(FirstRevealOfCard),
                    ApplyPoison,
                    Player(Controller),
                    Const(1),
                ),
            ],
            vec![
                EffectClause::new(OnReveal, FirstRevealOfCard, SwapOpposite, Slot(Opposite), Const(1))
                    .with_flags(ClauseFlags::pierces_ward()),
                EffectClause::new(OnReveal, FirstRevealOfCard, ApplyPoison, Player(Foe), Const(1)),
                EffectClause::new(
                    OnReveal,
                    Condition::not(FirstRevealOfCard),
                    ApplyPoison,
                    Player(Controller),
                    Const(3),
                ),
            ],
        ),
        // 17. Thorn Wall
        grid_card(
            "thorn_wall",
            "Thorn Wall",
            II,
            Emerald,
            false,
            Some("beastmaster"),
            CardTags::default(),
            "+3 Shield, cleanse 2 Poison, Reflect ½ (6+ hit).",
            "+8 Shield, cleanse all Poison, Reflect Full (6+ hit).",
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(3)),
                EffectClause::new(OnReveal, Always, CleansePoison, Player(Controller), Const(2)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    GrantReflect { full: false },
                    Player(Controller),
                    HalfOrFullLastHit,
                ),
            ],
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(8)),
                EffectClause::new(OnReveal, Always, CleansePoison, Player(Controller), Const(99)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    GrantReflect { full: true },
                    Player(Controller),
                    HalfOrFullLastHit,
                ),
            ],
        ),
        // 18. Witch
        grid_card(
            "witch",
            "Witch",
            II,
            Cobalt,
            false,
            Some("witch"),
            CardTags::default(),
            "Gain 4 Shield. Seal opposite. Already revealed: deal 6.",
            "+7 Shield. Steal Ward. Seal opposite. Empty or revealed: deal 10.",
            vec![
                EffectClause::new(OnReveal, Always, Seal, Slot(Opposite), Const(1)),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(4)),
                EffectClause::new(OnReveal, OppositeRevealed, DealDamage, Player(Foe), Const(6)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, Seal, Slot(Opposite), Const(1))
                    .with_flags(ClauseFlags::pierces_ward()),
                EffectClause::new(OnReveal, Always, StealWard, Slot(Opposite), Const(1)),
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(7)),
                EffectClause::new(OnReveal, OppositeRevealed, DealDamage, Player(Foe), Const(10)),
                EffectClause::new(OnReveal, OppositeEmpty, DealDamage, Player(Foe), Const(10)),
            ],
        ),
        // 19. Apprentice (Shop)
        grid_card(
            "apprentice",
            "Apprentice",
            II,
            Cobalt,
            true,
            Some("apprentice"),
            CardTags::default(),
            "Next shop: Copy the card above. Reveal: deal 1 dmg.",
            "Shop: Become Golden copy of card above. Reveal: deal 4 dmg.",
            vec![
                EffectClause::new(
                    StartOfShop,
                    Always,
                    TransformIntoAdjacent {
                        copies: 1,
                        max_unlocked_tier: true,
                    },
                    Slot(Above),
                    Const(1),
                ),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(1)),
            ],
            vec![
                EffectClause::new(
                    StartOfShop,
                    Always,
                    TransformIntoAdjacent {
                        copies: 3,
                        max_unlocked_tier: true,
                    },
                    Slot(Above),
                    Const(3),
                ),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(4)),
            ],
        ),

        // ================= Tier III — Capstones & Payoffs (8 cards) =================
        // 20. Aegis Pulse
        grid_card(
            "aegis_pulse",
            "Aegis Pulse",
            III,
            Solar,
            false,
            Some("paladin"),
            CardTags::default(),
            "Deal Shield as damage (max 12). Lose half Shield.",
            "+4 Shield. Deal Shield as damage (max 18). Keep Shield.",
            vec![
                EffectClause::new(
                    OnReveal,
                    Always,
                    DealDamage,
                    Player(Foe),
                    ControllerShield {
                        ratio: 1.0,
                        cap: 12,
                        projected: false,
                    },
                ),
                EffectClause::new(OnReveal, Always, SpendHalfShield, Player(Controller), Const(1)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(4)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    DealDamage,
                    Player(Foe),
                    ControllerShield {
                        ratio: 1.0,
                        cap: 18,
                        projected: true,
                    },
                ),
            ],
        ),
        // 21. Clockmaker
        grid_card(
            "clockmaker",
            "Clockmaker",
            III,
            Crimson,
            false,
            Some("dual_wielder"),
            CardTags::default(),
            "Immediately reveal the card on your left again.",
            "Immediately reveal all neighbors again.",
            vec![EffectClause::new(
                OnReveal,
                Always,
                ImmediateReveal,
                Slot(Left),
                Const(1),
            )],
            vec![EffectClause::new(
                OnReveal,
                Always,
                ImmediateReveal,
                Slot(AdjacentAllies),
                Const(1),
            )],
        ),
        // 22. Soul Furnace
        grid_card(
            "soul_furnace",
            "Soul Furnace",
            III,
            Violet,
            false,
            Some("soul_furnace"),
            CardTags::default(),
            "Deal 5 dmg. Destroy up to 3 Skeletons → +4 dmg each.",
            "Deal 8 dmg. Destroy up to 4 Skeletons → +5 & heal 2 each.",
            vec![
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(5)),
                EffectClause::new(OnReveal, Always, Destroy, Slot(FriendlyTokens(3)), Const(1)),
                EffectClause::new(
                    OnReveal,
                    IfPreviousSucceeded,
                    DealDamage,
                    Player(Foe),
                    DestroyedCount(4),
                ),
            ],
            vec![
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(8)),
                EffectClause::new(OnReveal, Always, Destroy, Slot(FriendlyTokens(4)), Const(1)),
                EffectClause::new(
                    OnReveal,
                    IfPreviousSucceeded,
                    DealDamage,
                    Player(Foe),
                    DestroyedCount(5),
                ),
                EffectClause::new(
                    OnReveal,
                    IfPreviousSucceeded,
                    Heal,
                    Player(Controller),
                    DestroyedCount(2),
                ),
            ],
        ),
        // 23. Lich
        grid_card(
            "lich",
            "Lich",
            III,
            Violet,
            false,
            Some("lich"),
            CardTags {
                no_copy: false,
                no_resurrect: true,
            },
            "+5 Shield & 3 damage. Revive the last ally in an empty neighbor.",
            "+10 Shield & 6 dmg. Resurrect up to 3 destroyed cards.",
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(5)),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(3)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    Resurrect,
                    Slot(FirstEmptyAdjacent),
                    Const(1),
                ),
            ],
            vec![
                EffectClause::new(OnReveal, Always, GainShield, Player(Controller), Const(10)),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(6)),
                EffectClause::new(
                    OnReveal,
                    Always,
                    Resurrect,
                    Slot(EmptySlotsGridOrder(3)),
                    Const(3),
                ),
            ],
        ),
        // 24. Alchemist
        grid_card(
            "alchemist",
            "Alchemist",
            III,
            Emerald,
            false,
            Some("alchemist"),
            CardTags::default(),
            "Double enemy Poison (max +6; if 0, apply 3).",
            "Double enemy Poison (max +8; if 0, 5) & deal 6 dmg.",
            vec![
                EffectClause::new(
                    OnReveal,
                    Condition::not(EnemyZeroPoison),
                    DoublePoisonCapped,
                    Player(Foe),
                    EnemyPoisonCapped(6),
                ),
                EffectClause::new(OnReveal, EnemyZeroPoison, ApplyPoison, Player(Foe), Const(3)),
            ],
            vec![
                EffectClause::new(
                    OnReveal,
                    Condition::not(EnemyZeroPoison),
                    DoublePoisonCapped,
                    Player(Foe),
                    EnemyPoisonCapped(8),
                ),
                EffectClause::new(OnReveal, EnemyZeroPoison, ApplyPoison, Player(Foe), Const(5)),
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(6)),
            ],
        ),
        // 25. Assassin
        grid_card(
            "assassin",
            "Assassin",
            III,
            Cobalt,
            false,
            Some("assassin"),
            CardTags::default(),
            "Destroy opposite card & deal 5 dmg (empty: 8).",
            "Destroy opposite card & deal 9 (empty: 14).",
            vec![
                EffectClause::new(OnReveal, Condition::not(OppositeEmpty), Destroy, Slot(Opposite), Const(1)),
                EffectClause::new(OnReveal, Condition::not(OppositeEmpty), DealDamage, Player(Foe), Const(5)),
                EffectClause::new(OnReveal, OppositeEmpty, DealDamage, Player(Foe), Const(8)),
            ],
            vec![
                EffectClause::new(OnReveal, Condition::not(OppositeEmpty), Destroy, Slot(Opposite), Const(1)),
                EffectClause::new(OnReveal, Condition::not(OppositeEmpty), DealDamage, Player(Foe), Const(9)),
                EffectClause::new(OnReveal, OppositeEmpty, DealDamage, Player(Foe), Const(14)),
            ],
        ),
        // 26. Mimic
        grid_card(
            "mimic",
            "Mimic",
            III,
            Cobalt,
            false,
            Some("mimic"),
            CardTags {
                no_copy: true,
                no_resurrect: false,
            },
            "Copy Revealed opposite effect (else deal 6 dmg).",
            "Copy Revealed opposite base effect twice (else 10 dmg).",
            vec![
                EffectClause::new(
                    OnReveal,
                    Always,
                    CopyRevealedOpposite {
                        times: 1,
                        base_only: false,
                    },
                    Slot(Opposite),
                    Const(1),
                ),
                EffectClause::new(
                    OnReveal,
                    Condition::not(IfPreviousSucceeded),
                    DealDamage,
                    Player(Foe),
                    Const(6),
                ),
            ],
            vec![
                EffectClause::new(
                    OnReveal,
                    Always,
                    CopyRevealedOpposite {
                        times: 2,
                        base_only: true,
                    },
                    Slot(Opposite),
                    Const(1),
                ),
                EffectClause::new(
                    OnReveal,
                    Condition::not(IfPreviousSucceeded),
                    DealDamage,
                    Player(Foe),
                    Const(10),
                ),
            ],
        ),
        // 27. Inquisitor
        grid_card(
            "inquisitor",
            "Inquisitor",
            III,
            Cobalt,
            false,
            Some("enchanter"),
            CardTags::default(),
            "Break column Wards. Seal opposite. Strip 4 Shield. Deal 4.",
            "Break column Wards. Seal opposite + neighbor. Strip Shield. Hit 7.",
            vec![
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(4)),
                EffectClause::new(OnReveal, Always, StripShield, Player(Foe), Const(4)),
                EffectClause::new(OnReveal, Always, BreakWard, Slot(OppositeColumn), Const(1)),
                EffectClause::new(OnReveal, Always, Seal, Slot(Opposite), Const(1)),
            ],
            vec![
                EffectClause::new(OnReveal, Always, DealDamage, Player(Foe), Const(7)),
                EffectClause::new(OnReveal, Always, StripShield, Player(Foe), Const(99)),
                EffectClause::new(OnReveal, Always, BreakWard, Slot(OppositeColumn), Const(1)),
                EffectClause::new(OnReveal, Always, Seal, Slot(OppositePlusFirstAdjacent), Const(1)),
            ],
        ),

        // ================= Token (1) =================
        GridCardDef {
            id: SKELETON_TOKEN_ID.into(),
            name: "Skeleton".into(),
            tier: I,
            color: Violet,
            is_token: true,
            is_shop_card: false,
            portrait_recipe: Some("skeleton".into()),
            tags: CardTags {
                no_copy: false,
                no_resurrect: true,
            },
            base_copy: "Spawns face-down. Deal 2 dmg.".into(),
            golden_copy: "Spawns face-down with Ward. Deal 3 dmg.".into(),
            base_clauses: vec![EffectClause::new(
                OnReveal,
                Always,
                DealDamage,
                Player(Foe),
                Const(2),
            )],
            golden_clauses: vec![EffectClause::new(
                OnReveal,
                Always,
                DealDamage,
                Player(Foe),
                Const(3),
            )],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn starter_catalog_has_27_cards_plus_skeleton_token() {
        let cat = GridCatalog::starter();
        assert_eq!(cat.cards.len(), 28);
        assert_eq!(cat.shop_cards().len(), 27);
        assert!(cat.card(SKELETON_TOKEN_ID).is_some_and(|c| c.is_token));

        let ids: HashSet<&str> = cat.cards.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), 28, "all card IDs must be unique");

        let t1 = cat.shop_cards().iter().filter(|c| c.tier == GridTier::I).count();
        let t2 = cat.shop_cards().iter().filter(|c| c.tier == GridTier::II).count();
        let t3 = cat.shop_cards().iter().filter(|c| c.tier == GridTier::III).count();
        assert_eq!((t1, t2, t3), (9, 10, 8));

        for walk_id in GridCatalog::walk_card_ids() {
            let c = cat.card(walk_id).expect("walk card present");
            assert!(!c.base_clauses.is_empty(), "{walk_id} base clauses wired");
            assert!(!c.golden_clauses.is_empty(), "{walk_id} golden clauses wired");
        }
    }

    #[test]
    fn every_combat_primitive_is_pinned_to_a_phase() {
        let combat_primitives = [
            (Primitive::GainShield, CombatPhase::Phase1),
            (Primitive::GrantWard, CombatPhase::Phase1),
            (Primitive::CleansePoison, CombatPhase::Phase1),
            (Primitive::GrantReflect { full: false }, CombatPhase::Phase1),
            (Primitive::BreakWard, CombatPhase::Phase2),
            (Primitive::Destroy, CombatPhase::Phase2),
            (Primitive::Seal, CombatPhase::Phase2),
            (Primitive::StealWard, CombatPhase::Phase2),
            (Primitive::SwapOpposite, CombatPhase::Phase2),
            (Primitive::RehideTrapOnce, CombatPhase::Phase2),
            (Primitive::StripShield, CombatPhase::Phase3a),
            (Primitive::StealShield, CombatPhase::Phase3a),
            (Primitive::DealDamage, CombatPhase::Phase3b),
            (Primitive::SpendHalfShield, CombatPhase::Phase3c),
            (Primitive::Heal, CombatPhase::Phase4),
            (Primitive::ApplyPoison, CombatPhase::Phase5),
            (Primitive::DoublePoisonCapped, CombatPhase::Phase5),
            (Primitive::SkipNextPoisonDecay, CombatPhase::Phase5),
            (Primitive::TransferPoison, CombatPhase::Phase5),
            (Primitive::SummonToken { warded: false }, CombatPhase::Phase6),
            (Primitive::Resurrect, CombatPhase::Phase6),
            (Primitive::FlipFaceDown, CombatPhase::Phase6),
            (Primitive::ImmediateReveal, CombatPhase::Phase6),
            (Primitive::SetNextEcho, CombatPhase::Phase6),
        ];
        assert_eq!(combat_primitives.len(), 24);
        for (p, expected) in combat_primitives {
            assert_eq!(p.combat_phase(), Some(expected));
        }
    }
}
