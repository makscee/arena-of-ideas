//! Pure Mode 12-round Run Engine (mission games#26, slice #29):
//! pure Rust, Bevy-free, deterministic, serializable.
//!
//! Owns the complete Pure Mode run state machine:
//! - 12-round run progression (`R1–R11` normal fights, `R12` Crown Fight vs. Today's Champion),
//!   `3` Run Lives, and clean win/loss/draw transitions.
//! - HS BG-style Gold economy (`4g` R1, `+1g`/round up to `10g` R7–R12; Buy `3g`, Sell `1g`,
//!   Reroll `1g`, free Shop Freeze preserving frozen slots across round advance).
//! - 10-card Hand with free moves between Hand and arbitrary-depth `above`/`below` 5-lane stacks.
//! - Automatic Shop Tier unlocks by round (`T1` R1–R2, `T2` R3–R5, `T3` R6–R8, `T4` R9–R12,
//!   capped at the pool's highest non-fusion tier).
//! - Round-scaling Tier Budget (`2★` R1, `+1★`/round up to `12★` R11–R12), enforced on the
//!   active board sum; Awoken cards count at their base Tier Budget cost.
//! - 3-copy Awaken (doubling stats & effect numbers, keeping base Tier Budget cost, queuing a
//!   `T + 1` Discover-1-of-3 reward pick capped at available pool).
//! - Curated `Awoken + Awoken` Fusion (`max(parent_a.tier, parent_b.tier) + 1`, queuing a
//!   same-tier `F` Discover-1-of-3 reward pick, partner-hint queries, and a structured
//!   [`FusionOutcome::UndiscoveredPair`] signal — never auto-blending).
//! - Dual-color fusions excluded from raw shop rolls (Fusion-only).

use std::collections::{HashSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::battle::{
    Battle, LANES, Outcome, PureConfig, StackedTeam, UnitSpec, double_unit_spec,
    fight_pure_with_config,
};

pub const MAX_ROUNDS: u32 = 12;
pub const STARTING_RUN_LIVES: u8 = 3;
pub const MAX_HAND: usize = 10;
pub const SHOP_SLOTS: usize = 5;
pub const BUY_COST: u32 = 3;
pub const SELL_VALUE: u32 = 1;
pub const REROLL_COST: u32 = 1;
pub const DISCOVER_CHOICES: usize = 3;

// ---------------------------------------------------------------------------------------------
// Settled Pure Mode curves
// ---------------------------------------------------------------------------------------------

/// Gold granted at the start of `round`: `4g` on Round 1, `+1g`/round up to `10g` (Rounds 7–12).
pub fn round_gold(round: u32) -> u32 {
    (3 + round.clamp(1, MAX_ROUNDS)).min(10)
}

/// Active-board Tier Budget (`★`) on `round`: `2★` on Round 1, `+1★`/round up to `12★` (Rounds 11–12).
pub fn tier_budget(round: u32) -> u32 {
    (round.clamp(1, MAX_ROUNDS) + 1).min(12)
}

/// Automatic Shop Tier unlock schedule: T1 R1–R2, T2 R3–R5, T3 R6–R8, T4 R9–R12.
pub fn unlocked_shop_tier(round: u32) -> u8 {
    match round.clamp(1, MAX_ROUNDS) {
        1..=2 => 1,
        3..=5 => 2,
        6..=8 => 3,
        _ => 4,
    }
}

/// Next `(tier, unlock_round)` milestone, if any remains.
pub fn next_shop_tier_unlock(round: u32) -> Option<(u8, u32)> {
    match round {
        0..=2 => Some((2, 3)),
        3..=5 => Some((3, 6)),
        6..=8 => Some((4, 9)),
        _ => None,
    }
}

/// Curated Fusion tier formula: `max(parent_a.tier, parent_b.tier) + 1`.
pub fn fusion_tier(tier_a: u8, tier_b: u8) -> u8 {
    tier_a.max(tier_b).saturating_add(1)
}

// ---------------------------------------------------------------------------------------------
// Decoupled card catalog & curated fusion table
// ---------------------------------------------------------------------------------------------

/// A card entry in the decoupled, Bevy-free catalog consumed by the Run Engine and Async PvP.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogCard {
    /// Stable identifier (slug or canonical name).
    pub id: String,
    pub name: String,
    /// Card tier (`1` = Tier I / `1★`, `2` = Tier II / `2★`, `3` = Tier III / `3★`, `4` = Tier IV / `4★`).
    pub tier: u8,
    /// Dual-color curated fusions are Fusion-only and never rolled raw in the Shop or Discover pool.
    pub is_fusion: bool,
    /// Base combat specification.
    pub spec: UnitSpec,
    /// Optional handcrafted Awoken combat specification.
    /// When `None`, [`double_unit_spec`] doubles stats and effect numbers automatically.
    #[serde(default)]
    pub awoken_spec: Option<UnitSpec>,
}

impl CatalogCard {
    pub fn base(id: impl Into<String>, name: impl Into<String>, tier: u8, spec: UnitSpec) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            tier: tier.max(1),
            is_fusion: false,
            spec,
            awoken_spec: None,
        }
    }

    pub fn fusion(
        id: impl Into<String>,
        name: impl Into<String>,
        tier: u8,
        spec: UnitSpec,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            tier: tier.max(2),
            is_fusion: true,
            spec,
            awoken_spec: None,
        }
    }

    pub fn with_awoken_spec(mut self, spec: UnitSpec) -> Self {
        self.awoken_spec = Some(spec);
        self
    }

    /// Active-board Tier Budget cost (`★`). Awoken cards keep their base Tier cost.
    pub fn budget_cost(&self) -> u32 {
        u32::from(self.tier)
    }

    /// Combat [`UnitSpec`] for this card in normal or Awoken form.
    pub fn unit_spec(&self, awoken: bool) -> UnitSpec {
        if !awoken {
            return self.spec.clone();
        }
        if let Some(custom) = &self.awoken_spec {
            return custom.clone();
        }
        double_unit_spec(&self.spec)
    }
}

/// Curated recipe combining two Awoken cards into a bespoke dual-color Fusion card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FusionRecipe {
    pub parent_a: String,
    pub parent_b: String,
    pub result: String,
}

impl FusionRecipe {
    pub fn new(
        parent_a: impl Into<String>,
        parent_b: impl Into<String>,
        result: impl Into<String>,
    ) -> Self {
        Self {
            parent_a: parent_a.into(),
            parent_b: parent_b.into(),
            result: result.into(),
        }
    }

    pub fn matches(&self, a: &str, b: &str) -> bool {
        (self.parent_a == a && self.parent_b == b) || (self.parent_a == b && self.parent_b == a)
    }
}

/// A known curated fusion partner for an Awoken card (used for Shop/Hand hints).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FusionPartner {
    pub partner_id: String,
    pub result_id: String,
    pub result_tier: u8,
}

/// Pure-Rust card catalog and curated fusion graph.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CardCatalog {
    pub cards: Vec<CatalogCard>,
    pub fusions: Vec<FusionRecipe>,
}

impl CardCatalog {
    pub fn new(cards: Vec<CatalogCard>, fusions: Vec<FusionRecipe>) -> Self {
        Self { cards, fusions }
    }

    /// Validates catalog invariants: unique IDs, valid tiers, valid curated fusion recipes,
    /// `result.tier == max(parent_a.tier, parent_b.tier) + 1`, and no duplicate recipes.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errs = Vec::new();
        let mut seen_ids = HashSet::new();
        for c in &self.cards {
            if c.id.is_empty() {
                errs.push("card has empty id".into());
            }
            if !seen_ids.insert(c.id.as_str()) {
                errs.push(format!("duplicate card id '{}'", c.id));
            }
            if c.tier == 0 {
                errs.push(format!("card '{}' has tier 0", c.id));
            }
        }
        let mut seen_pairs: HashSet<(&str, &str)> = HashSet::new();
        for r in &self.fusions {
            let pair = if r.parent_a <= r.parent_b {
                (r.parent_a.as_str(), r.parent_b.as_str())
            } else {
                (r.parent_b.as_str(), r.parent_a.as_str())
            };
            if !seen_pairs.insert(pair) {
                errs.push(format!(
                    "duplicate fusion recipe for '{}' × '{}'",
                    r.parent_a, r.parent_b
                ));
            }
            let a = self.card(&r.parent_a);
            let b = self.card(&r.parent_b);
            let res = self.card(&r.result);
            if a.is_none() {
                errs.push(format!("fusion parent_a '{}' missing", r.parent_a));
            }
            if b.is_none() {
                errs.push(format!("fusion parent_b '{}' missing", r.parent_b));
            }
            if res.is_none() {
                errs.push(format!("fusion result '{}' missing", r.result));
            }
            if let (Some(a), Some(b), Some(res)) = (a, b, res) {
                if !res.is_fusion {
                    errs.push(format!(
                        "fusion result '{}' must have is_fusion = true",
                        res.id
                    ));
                }
                let expected = fusion_tier(a.tier, b.tier);
                if res.tier != expected {
                    errs.push(format!(
                        "fusion '{}' ({} × {}) has tier {}, expected {}",
                        res.id, a.id, b.id, res.tier, expected
                    ));
                }
            }
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }

    pub fn card(&self, id: &str) -> Option<&CatalogCard> {
        self.cards.iter().find(|c| c.id == id)
    }

    pub fn unit_spec(&self, card_id: &str, awoken: bool) -> Option<UnitSpec> {
        self.card(card_id).map(|c| c.unit_spec(awoken))
    }

    /// Highest non-fusion tier present in this catalog.
    pub fn max_shop_tier(&self) -> u8 {
        self.cards
            .iter()
            .filter(|c| !c.is_fusion)
            .map(|c| c.tier)
            .max()
            .unwrap_or(1)
    }

    /// Effective Shop Tier at `round`, capped at the pool's highest non-fusion tier.
    pub fn effective_shop_tier(&self, round: u32) -> u8 {
        unlocked_shop_tier(round).min(self.max_shop_tier())
    }

    /// Non-fusion cards eligible for the Shop at `round` (dual-color fusions are excluded).
    pub fn shop_pool(&self, round: u32) -> Vec<&CatalogCard> {
        let cap = self.effective_shop_tier(round);
        self.cards
            .iter()
            .filter(|c| !c.is_fusion && c.tier <= cap)
            .collect()
    }

    /// Non-fusion candidate tiers for a Discover-1-of-3 reward at `target_tier`.
    /// Returns `(rolled_tier, exact_tier_cards, fallback_cards)` where `rolled_tier` is capped
    /// to `[1, max_shop_tier]`, `exact_tier_cards` are all non-fusion cards at `rolled_tier`,
    /// and `fallback_cards` are other non-fusion cards ordered by nearest tier (used only when
    /// `exact_tier_cards.len() < 3`).
    pub fn discover_candidates(
        &self,
        target_tier: u8,
    ) -> (u8, Vec<&CatalogCard>, Vec<&CatalogCard>) {
        let cap = self.max_shop_tier();
        let mut rolled_tier = target_tier.clamp(1, cap);
        let mut exact: Vec<&CatalogCard> = self
            .cards
            .iter()
            .filter(|c| !c.is_fusion && c.tier == rolled_tier)
            .collect();
        while exact.is_empty() && rolled_tier > 1 {
            rolled_tier -= 1;
            exact = self
                .cards
                .iter()
                .filter(|c| !c.is_fusion && c.tier == rolled_tier)
                .collect();
        }
        let mut fallback: Vec<&CatalogCard> = self
            .cards
            .iter()
            .filter(|c| !c.is_fusion && c.tier != rolled_tier)
            .collect();
        fallback.sort_by_key(|c| (c.tier.abs_diff(rolled_tier), std::cmp::Reverse(c.tier)));
        (rolled_tier, exact, fallback)
    }

    /// Looks up a curated fusion recipe for `(a, b)` regardless of order.
    pub fn lookup_fusion(&self, a: &str, b: &str) -> Option<&FusionRecipe> {
        self.fusions.iter().find(|r| r.matches(a, b))
    }

    /// All known curated fusion partners for `card_id`.
    pub fn fusion_partners(&self, card_id: &str) -> Vec<FusionPartner> {
        self.fusions
            .iter()
            .filter_map(|r| {
                let partner_id = if r.parent_a == card_id {
                    r.parent_b.as_str()
                } else if r.parent_b == card_id {
                    r.parent_a.as_str()
                } else {
                    return None;
                };
                let result_tier = self.card(&r.result).map(|c| c.tier).unwrap_or_else(|| {
                    let ta = self.card(&r.parent_a).map_or(1, |c| c.tier);
                    let tb = self.card(&r.parent_b).map_or(1, |c| c.tier);
                    fusion_tier(ta, tb)
                });
                Some(FusionPartner {
                    partner_id: partner_id.to_string(),
                    result_id: r.result.clone(),
                    result_tier,
                })
            })
            .collect()
    }

    pub fn has_known_fusion(&self, card_id: &str) -> bool {
        self.fusions
            .iter()
            .any(|r| r.parent_a == card_id || r.parent_b == card_id)
    }
}

// ---------------------------------------------------------------------------------------------
// Serializable board snapshots (reused by Async PvP / ghosts / Layer #2)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotCard {
    pub card_id: String,
    pub awoken: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardSnapshot {
    pub round: u32,
    /// Bottom → top stacks per lane.
    pub lanes: [Vec<SnapshotCard>; LANES],
}

impl BoardSnapshot {
    pub fn budget_used(&self, catalog: &CardCatalog) -> Result<u32, RunError> {
        let mut sum = 0u32;
        for card in self.lanes.iter().flatten() {
            let def = catalog
                .card(&card.card_id)
                .ok_or_else(|| RunError::UnknownCard(card.card_id.clone()))?;
            sum += def.budget_cost();
        }
        Ok(sum)
    }

    pub fn to_stacked_team(&self, catalog: &CardCatalog) -> Result<StackedTeam, RunError> {
        let mut team: StackedTeam = Default::default();
        for (dst, src) in team.iter_mut().zip(self.lanes.iter()) {
            for card in src {
                let spec = catalog
                    .unit_spec(&card.card_id, card.awoken)
                    .ok_or_else(|| RunError::UnknownCard(card.card_id.clone()))?;
                dst.push(spec);
            }
        }
        Ok(team)
    }
}

// ---------------------------------------------------------------------------------------------
// Run state types
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunConfig {
    pub max_rounds: u32,
    pub starting_lives: u8,
    pub max_hand: usize,
    pub shop_slots: usize,
    pub buy_cost: u32,
    pub sell_value: u32,
    pub reroll_cost: u32,
    pub battle: PureConfig,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            max_rounds: MAX_ROUNDS,
            starting_lives: STARTING_RUN_LIVES,
            max_hand: MAX_HAND,
            shop_slots: SHOP_SLOTS,
            buy_cost: BUY_COST,
            sell_value: SELL_VALUE,
            reroll_cost: REROLL_COST,
            battle: PureConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct InstanceId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardInstance {
    pub id: InstanceId,
    pub card_id: String,
    pub awoken: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardLocation {
    Hand {
        index: usize,
    },
    /// `height = 0` is the bottom-most protected card; `stack.len() - 1` is the top striker.
    Board {
        lane: usize,
        height: usize,
    },
}

/// Where to insert a card into a lane's `bottom → top` stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackInsert {
    /// On top of the lane (front striker, above all existing cards).
    Top,
    /// At the bottom of the lane (deepest `below` position).
    Bottom,
    /// At exact `bottom → top` index `0..=stack.len()`.
    At(usize),
    /// Directly above the card currently at `height` (inserts at `height + 1`).
    Above(usize),
    /// Directly below the card currently at `height` (inserts at `height`).
    Below(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopSlot {
    pub card_id: String,
    pub sold: bool,
    pub frozen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoverReason {
    Awaken { card_id: String, from_tier: u8 },
    Fusion { card_id: String, fusion_tier: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoverPrompt {
    pub reason: DiscoverReason,
    /// Requested tier (`T + 1` on Awaken, `F` on Fusion).
    pub target_tier: u8,
    /// Actual pool-capped tier rolled from.
    pub rolled_tier: u8,
    /// Bonus gold granted on pick when target tier exceeds pool cap (Tier IV → 3 Tier III + 2g).
    #[serde(default)]
    pub bonus_gold: u32,
    /// Up to 3 distinct non-fusion card IDs to pick 1 from.
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwakenEvent {
    pub result_id: InstanceId,
    pub card_id: String,
    pub consumed_ids: [InstanceId; 3],
    pub location: CardLocation,
    pub discover: DiscoverPrompt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcquireOutcome {
    pub instance_id: InstanceId,
    pub location: CardLocation,
    pub awakened: Option<AwakenEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FusionOutcome {
    Fused {
        result_id: InstanceId,
        card_id: String,
        result_tier: u8,
        consumed_ids: [InstanceId; 2],
        location: CardLocation,
        discover: DiscoverPrompt,
    },
    /// No curated recipe exists for `(a, b)` — never auto-blends; surfaces the pitch hook.
    UndiscoveredPair { a: String, b: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunPhase {
    Prep,
    PostBattle(Outcome),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunStatus {
    InProgress,
    CrownVictory,
    Defeated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundBattleReport {
    pub round: u32,
    pub is_crown_fight: bool,
    pub battle: Battle,
    pub lives_before: u8,
    pub lives_after: u8,
    pub status_after: RunStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    NotInPrep,
    NotPostBattle,
    RunEnded,
    InvalidSlot(usize),
    SlotAlreadySold(usize),
    InsufficientGold { have: u32, need: u32 },
    HandFull { max: usize },
    InvalidLane(usize),
    OverTierBudget { used: u32, cost: u32, limit: u32 },
    InstanceNotFound(InstanceId),
    NotInHand(InstanceId),
    NotOnBoard(InstanceId),
    SameInstance,
    RequiresAwoken(InstanceId),
    UnknownCard(String),
    NoPendingDiscover,
    InvalidDiscoverChoice(usize),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::NotInPrep => write!(f, "action is only allowed during Prep"),
            RunError::NotPostBattle => write!(f, "action requires PostBattle phase"),
            RunError::RunEnded => write!(f, "run has already ended"),
            RunError::InvalidSlot(i) => write!(f, "invalid shop slot {i}"),
            RunError::SlotAlreadySold(i) => write!(f, "shop slot {i} is already sold"),
            RunError::InsufficientGold { have, need } => {
                write!(f, "insufficient gold: have {have}g, need {need}g")
            }
            RunError::HandFull { max } => write!(f, "hand is full ({max}/{max})"),
            RunError::InvalidLane(l) => write!(f, "invalid lane {l} (must be 0..{LANES})"),
            RunError::OverTierBudget { used, cost, limit } => {
                write!(f, "over tier budget: {used}★ + {cost}★ > {limit}★")
            }
            RunError::InstanceNotFound(id) => write!(f, "card instance #{} not found", id.0),
            RunError::NotInHand(id) => write!(f, "card instance #{} is not in hand", id.0),
            RunError::NotOnBoard(id) => write!(f, "card instance #{} is not on board", id.0),
            RunError::SameInstance => write!(f, "cannot combine a card instance with itself"),
            RunError::RequiresAwoken(id) => {
                write!(f, "card instance #{} must be Awoken to fuse", id.0)
            }
            RunError::UnknownCard(id) => write!(f, "unknown card '{id}'"),
            RunError::NoPendingDiscover => write!(f, "no pending Discover reward"),
            RunError::InvalidDiscoverChoice(i) => write!(f, "invalid Discover choice {i}"),
        }
    }
}

impl std::error::Error for RunError {}

// ---------------------------------------------------------------------------------------------
// Deterministic PRNG (SplitMix64)
// ---------------------------------------------------------------------------------------------

fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

// ---------------------------------------------------------------------------------------------
// RunState
// ---------------------------------------------------------------------------------------------

/// Deterministic Pure Mode 12-round run state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunState {
    catalog: CardCatalog,
    config: RunConfig,
    rng: u64,
    next_instance_id: u64,
    round: u32,
    crown_attempts: u32,
    gold: u32,
    lives: u8,
    wins: u32,
    losses: u32,
    draws: u32,
    phase: RunPhase,
    status: RunStatus,
    shop: Vec<ShopSlot>,
    hand: Vec<CardInstance>,
    /// Bottom → top stacks for each of the 5 lanes.
    board: [Vec<CardInstance>; LANES],
    pending_discovers: VecDeque<DiscoverPrompt>,
}

impl RunState {
    pub fn new(catalog: CardCatalog, seed: u64) -> Self {
        Self::with_config(catalog, seed, RunConfig::default())
    }

    pub fn with_config(catalog: CardCatalog, seed: u64, config: RunConfig) -> Self {
        let mut state = Self {
            catalog,
            config,
            rng: seed,
            next_instance_id: 1,
            round: 1,
            crown_attempts: 0,
            gold: round_gold(1),
            lives: config.starting_lives,
            wins: 0,
            losses: 0,
            draws: 0,
            phase: RunPhase::Prep,
            status: RunStatus::InProgress,
            shop: Vec::new(),
            hand: Vec::new(),
            board: Default::default(),
            pending_discovers: VecDeque::new(),
        };
        state.roll_full_shop();
        state
    }

    // --- Queries -----------------------------------------------------------------------------

    pub fn catalog(&self) -> &CardCatalog {
        &self.catalog
    }

    pub fn config(&self) -> &RunConfig {
        &self.config
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn is_crown_round(&self) -> bool {
        self.round >= self.config.max_rounds
    }

    pub fn crown_attempts(&self) -> u32 {
        self.crown_attempts
    }

    pub fn gold(&self) -> u32 {
        self.gold
    }

    pub fn lives(&self) -> u8 {
        self.lives
    }

    pub fn wins(&self) -> u32 {
        self.wins
    }

    pub fn losses(&self) -> u32 {
        self.losses
    }

    pub fn draws(&self) -> u32 {
        self.draws
    }

    pub fn phase(&self) -> RunPhase {
        self.phase
    }

    pub fn status(&self) -> RunStatus {
        self.status
    }

    pub fn tier_budget(&self) -> u32 {
        tier_budget(self.round)
    }

    /// Total Tier Budget (`★`) currently active on the 5-lane board.
    /// Awoken cards count at their base Tier Budget cost.
    pub fn board_budget_used(&self) -> u32 {
        self.board
            .iter()
            .flatten()
            .filter_map(|inst| self.catalog.card(&inst.card_id))
            .map(CatalogCard::budget_cost)
            .sum()
    }

    pub fn remaining_budget(&self) -> u32 {
        self.tier_budget().saturating_sub(self.board_budget_used())
    }

    pub fn unlocked_shop_tier(&self) -> u8 {
        unlocked_shop_tier(self.round)
    }

    pub fn effective_shop_tier(&self) -> u8 {
        self.catalog.effective_shop_tier(self.round)
    }

    pub fn shop(&self) -> &[ShopSlot] {
        &self.shop
    }

    /// True if any unsold shop slot is frozen.
    pub fn is_shop_frozen(&self) -> bool {
        self.shop.iter().any(|s| !s.sold && s.frozen)
    }

    pub fn hand(&self) -> &[CardInstance] {
        &self.hand
    }

    pub fn board(&self) -> &[Vec<CardInstance>; LANES] {
        &self.board
    }

    pub fn lane(&self, lane: usize) -> Option<&[CardInstance]> {
        self.board.get(lane).map(Vec::as_slice)
    }

    pub fn top_of_lane(&self, lane: usize) -> Option<&CardInstance> {
        self.board.get(lane).and_then(|s| s.last())
    }

    pub fn current_discover(&self) -> Option<&DiscoverPrompt> {
        self.pending_discovers.front()
    }

    pub fn pending_discovers(&self) -> &VecDeque<DiscoverPrompt> {
        &self.pending_discovers
    }

    pub fn find_instance(&self, id: InstanceId) -> Option<CardLocation> {
        if let Some(index) = self.hand.iter().position(|c| c.id == id) {
            return Some(CardLocation::Hand { index });
        }
        for (lane, stack) in self.board.iter().enumerate() {
            if let Some(height) = stack.iter().position(|c| c.id == id) {
                return Some(CardLocation::Board { lane, height });
            }
        }
        None
    }

    pub fn instance(&self, id: InstanceId) -> Option<&CardInstance> {
        match self.find_instance(id)? {
            CardLocation::Hand { index } => self.hand.get(index),
            CardLocation::Board { lane, height } => self.board[lane].get(height),
        }
    }

    /// Known curated fusion partners for `id` (empty if `id` is not Awoken).
    pub fn known_fusion_partners_for_instance(&self, id: InstanceId) -> Vec<FusionPartner> {
        let Some(inst) = self.instance(id) else {
            return Vec::new();
        };
        if !inst.awoken {
            return Vec::new();
        }
        self.catalog.fusion_partners(&inst.card_id)
    }

    /// Distinct card IDs of all Awoken cards currently owned in Hand or on Board.
    pub fn owned_awoken_card_ids(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for inst in self.hand.iter().chain(self.board.iter().flatten()) {
            if inst.awoken && seen.insert(inst.card_id.as_str()) {
                out.push(inst.card_id.as_str());
            }
        }
        out
    }

    /// For each unsold shop slot that is a known fusion partner of at least one owned Awoken card,
    /// returns `(slot_index, matching_owned_awoken_card_ids)`.
    pub fn shop_partner_hints(&self) -> Vec<(usize, Vec<String>)> {
        let awoken = self.owned_awoken_card_ids();
        if awoken.is_empty() {
            return Vec::new();
        }
        let mut hints = Vec::new();
        for (slot_idx, slot) in self.shop.iter().enumerate() {
            if slot.sold {
                continue;
            }
            let matching: Vec<String> = awoken
                .iter()
                .filter(|&&a| self.catalog.lookup_fusion(a, &slot.card_id).is_some())
                .map(|&a| a.to_string())
                .collect();
            if !matching.is_empty() {
                hints.push((slot_idx, matching));
            }
        }
        hints
    }

    /// Other owned Awoken instances that have a curated fusion recipe with Awoken instance `id`.
    pub fn ready_fusion_partners(&self, id: InstanceId) -> Vec<InstanceId> {
        let Some(inst) = self.instance(id) else {
            return Vec::new();
        };
        if !inst.awoken {
            return Vec::new();
        }
        self.hand
            .iter()
            .chain(self.board.iter().flatten())
            .filter(|other| {
                other.id != id
                    && other.awoken
                    && self
                        .catalog
                        .lookup_fusion(&inst.card_id, &other.card_id)
                        .is_some()
            })
            .map(|other| other.id)
            .collect()
    }

    /// Exports the active board as a serializable [`BoardSnapshot`].
    pub fn board_snapshot(&self) -> BoardSnapshot {
        BoardSnapshot {
            round: self.round,
            lanes: std::array::from_fn(|l| {
                self.board[l]
                    .iter()
                    .map(|c| SnapshotCard {
                        card_id: c.card_id.clone(),
                        awoken: c.awoken,
                    })
                    .collect()
            }),
        }
    }

    /// Builds a fresh [`StackedTeam`] clone for the battle engine without mutating the board.
    pub fn board_to_stacked_team(&self) -> Result<StackedTeam, RunError> {
        self.board_snapshot().to_stacked_team(&self.catalog)
    }

    // --- Shop & Economy ----------------------------------------------------------------------

    fn ensure_prep(&self) -> Result<(), RunError> {
        if self.status != RunStatus::InProgress {
            return Err(RunError::RunEnded);
        }
        if self.phase != RunPhase::Prep {
            return Err(RunError::NotInPrep);
        }
        Ok(())
    }

    fn alloc_id(&mut self) -> InstanceId {
        let id = InstanceId(self.next_instance_id);
        self.next_instance_id += 1;
        id
    }

    fn roll_one_shop_card(&mut self) -> Option<String> {
        let pool = self.catalog.shop_pool(self.round);
        if pool.is_empty() {
            return None;
        }
        // Weight unlocked shop tiers T1:1 / T2:2 / T3:3 (DESIGN.md §5).
        let total_weight: usize = pool
            .iter()
            .map(|c| usize::from(c.tier).clamp(1, 3))
            .sum();
        let mut roll = (next_u64(&mut self.rng) as usize) % total_weight.max(1);
        for c in &pool {
            let w = usize::from(c.tier).clamp(1, 3);
            if roll < w {
                return Some(c.id.clone());
            }
            roll -= w;
        }
        Some(pool[0].id.clone())
    }

    fn roll_full_shop(&mut self) {
        self.shop.clear();
        for _ in 0..self.config.shop_slots {
            if let Some(card_id) = self.roll_one_shop_card() {
                self.shop.push(ShopSlot {
                    card_id,
                    sold: false,
                    frozen: false,
                });
            }
        }
    }

    /// Refreshes the shop on round advance: preserves frozen unsold slots (unfreezing them
    /// for the new round) and rolls fresh offers into unfrozen or sold slots.
    fn refresh_shop_for_new_round(&mut self) {
        let mut next_shop = Vec::with_capacity(self.config.shop_slots);
        for slot in self.shop.clone() {
            if slot.frozen && !slot.sold {
                next_shop.push(ShopSlot {
                    card_id: slot.card_id,
                    sold: false,
                    frozen: false,
                });
            } else if let Some(card_id) = self.roll_one_shop_card() {
                next_shop.push(ShopSlot {
                    card_id,
                    sold: false,
                    frozen: false,
                });
            }
        }
        while next_shop.len() < self.config.shop_slots {
            let Some(card_id) = self.roll_one_shop_card() else {
                break;
            };
            next_shop.push(ShopSlot {
                card_id,
                sold: false,
                frozen: false,
            });
        }
        self.shop = next_shop;
    }

    /// Rerolls all shop slots for `REROLL_COST` (`1g`), clearing any freeze.
    pub fn reroll(&mut self) -> Result<(), RunError> {
        self.ensure_prep()?;
        if self.gold < self.config.reroll_cost {
            return Err(RunError::InsufficientGold {
                have: self.gold,
                need: self.config.reroll_cost,
            });
        }
        self.gold -= self.config.reroll_cost;
        self.roll_full_shop();
        Ok(())
    }

    /// Free shop-wide Freeze toggle: freezes all unsold slots if any is unfrozen, else unfreezes all.
    /// Returns the new frozen state.
    pub fn toggle_freeze_shop(&mut self) -> Result<bool, RunError> {
        self.ensure_prep()?;
        let freeze = self.shop.iter().any(|s| !s.sold && !s.frozen);
        for slot in &mut self.shop {
            if !slot.sold {
                slot.frozen = freeze;
            }
        }
        Ok(freeze)
    }

    /// Free per-slot Freeze toggle. Returns the slot's new frozen state.
    pub fn toggle_freeze_slot(&mut self, slot: usize) -> Result<bool, RunError> {
        self.ensure_prep()?;
        let entry = self.shop.get_mut(slot).ok_or(RunError::InvalidSlot(slot))?;
        if entry.sold {
            return Err(RunError::SlotAlreadySold(slot));
        }
        entry.frozen = !entry.frozen;
        Ok(entry.frozen)
    }

    /// Buys shop slot `slot` for `BUY_COST` (`3g`).
    /// Allowed even at full Hand (`10/10`) if buying this card immediately triggers a 3-copy Awaken.
    pub fn buy(&mut self, slot: usize) -> Result<AcquireOutcome, RunError> {
        self.ensure_prep()?;
        let entry = self.shop.get(slot).ok_or(RunError::InvalidSlot(slot))?;
        if entry.sold {
            return Err(RunError::SlotAlreadySold(slot));
        }
        if self.gold < self.config.buy_cost {
            return Err(RunError::InsufficientGold {
                have: self.gold,
                need: self.config.buy_cost,
            });
        }
        let card_id = entry.card_id.clone();
        if !self.can_acquire_into_hand(&card_id, false)? {
            return Err(RunError::HandFull {
                max: self.config.max_hand,
            });
        }
        self.gold -= self.config.buy_cost;
        self.shop[slot].sold = true;
        self.shop[slot].frozen = false;
        self.grant_card(&card_id, false)
    }

    /// Sells a card instance from Hand or Board for `SELL_VALUE` (`1g`). Returns new gold.
    pub fn sell(&mut self, id: InstanceId) -> Result<u32, RunError> {
        self.ensure_prep()?;
        let loc = self
            .find_instance(id)
            .ok_or(RunError::InstanceNotFound(id))?;
        self.remove_at(loc);
        self.gold += self.config.sell_value;
        Ok(self.gold)
    }

    // --- Hand ↔ Board & arbitrary above/below stacking ---------------------------------------

    fn remove_at(&mut self, loc: CardLocation) -> CardInstance {
        match loc {
            CardLocation::Hand { index } => self.hand.remove(index),
            CardLocation::Board { lane, height } => self.board[lane].remove(height),
        }
    }

    fn resolve_insert_index(stack_len: usize, pos: StackInsert) -> usize {
        match pos {
            StackInsert::Top => stack_len,
            StackInsert::Bottom => 0,
            StackInsert::At(i) => i.min(stack_len),
            StackInsert::Above(i) => i.saturating_add(1).min(stack_len),
            StackInsert::Below(i) => i.min(stack_len),
        }
    }

    /// Moves a card from Hand onto `lane` at `pos` (`above`/`below`, arbitrary stack depth).
    /// Enforces the round's Tier Budget (`Awoken` cards count at their base Tier cost).
    pub fn place_from_hand(
        &mut self,
        id: InstanceId,
        lane: usize,
        pos: StackInsert,
    ) -> Result<CardLocation, RunError> {
        self.ensure_prep()?;
        if lane >= LANES {
            return Err(RunError::InvalidLane(lane));
        }
        let hand_idx = self
            .hand
            .iter()
            .position(|c| c.id == id)
            .ok_or(RunError::NotInHand(id))?;
        let cost = self
            .catalog
            .card(&self.hand[hand_idx].card_id)
            .ok_or_else(|| RunError::UnknownCard(self.hand[hand_idx].card_id.clone()))?
            .budget_cost();
        let used = self.board_budget_used();
        let limit = self.tier_budget();
        if used + cost > limit {
            return Err(RunError::OverTierBudget { used, cost, limit });
        }
        let inst = self.hand.remove(hand_idx);
        let height = Self::resolve_insert_index(self.board[lane].len(), pos);
        self.board[lane].insert(height, inst);
        Ok(CardLocation::Board { lane, height })
    }

    /// Moves a card from the Board back to Hand (free during Prep).
    pub fn return_to_hand(&mut self, id: InstanceId) -> Result<CardLocation, RunError> {
        self.ensure_prep()?;
        let Some(loc) = self.find_instance(id) else {
            return Err(RunError::InstanceNotFound(id));
        };
        let CardLocation::Board { .. } = loc else {
            return Err(RunError::NotOnBoard(id));
        };
        if self.hand.len() >= self.config.max_hand {
            return Err(RunError::HandFull {
                max: self.config.max_hand,
            });
        }
        let inst = self.remove_at(loc);
        let index = self.hand.len();
        self.hand.push(inst);
        Ok(CardLocation::Hand { index })
    }

    /// Moves a card already on the Board to `to_lane` at `pos` (reordering within a lane or
    /// switching lanes freely without changing Tier Budget).
    pub fn move_on_board(
        &mut self,
        id: InstanceId,
        to_lane: usize,
        pos: StackInsert,
    ) -> Result<CardLocation, RunError> {
        self.ensure_prep()?;
        if to_lane >= LANES {
            return Err(RunError::InvalidLane(to_lane));
        }
        let Some(CardLocation::Board {
            lane: from_lane,
            height: old_idx,
        }) = self.find_instance(id)
        else {
            return Err(RunError::NotOnBoard(id));
        };
        let raw_idx = Self::resolve_insert_index(self.board[to_lane].len(), pos);
        let inst = self.board[from_lane].remove(old_idx);
        let height = if from_lane == to_lane && old_idx < raw_idx {
            raw_idx - 1
        } else {
            raw_idx
        }
        .min(self.board[to_lane].len());
        self.board[to_lane].insert(height, inst);
        Ok(CardLocation::Board {
            lane: to_lane,
            height,
        })
    }

    /// Places or moves `id` (from Hand or Board) directly `above` or `below` board card `anchor`.
    pub fn move_relative_to(
        &mut self,
        id: InstanceId,
        anchor: InstanceId,
        above: bool,
    ) -> Result<CardLocation, RunError> {
        self.ensure_prep()?;
        if id == anchor {
            return Err(RunError::SameInstance);
        }
        let Some(CardLocation::Board {
            lane: anchor_lane,
            height: anchor_height,
        }) = self.find_instance(anchor)
        else {
            return Err(RunError::NotOnBoard(anchor));
        };
        let pos = if above {
            StackInsert::Above(anchor_height)
        } else {
            StackInsert::Below(anchor_height)
        };
        match self.find_instance(id) {
            Some(CardLocation::Hand { .. }) => self.place_from_hand(id, anchor_lane, pos),
            Some(CardLocation::Board { .. }) => self.move_on_board(id, anchor_lane, pos),
            None => Err(RunError::InstanceNotFound(id)),
        }
    }

    // --- Awaken, Curated Fusion & Discover-1-of-3 --------------------------------------------

    fn base_copy_locations(&self, card_id: &str) -> Vec<(InstanceId, CardLocation)> {
        let mut out = Vec::new();
        // Board copies first (lanes 0..5, bottom → top) so Awaken anchors cleanly on board.
        for (lane, stack) in self.board.iter().enumerate() {
            for (height, inst) in stack.iter().enumerate() {
                if !inst.awoken && inst.card_id == card_id {
                    out.push((inst.id, CardLocation::Board { lane, height }));
                }
            }
        }
        for (index, inst) in self.hand.iter().enumerate() {
            if !inst.awoken && inst.card_id == card_id {
                out.push((inst.id, CardLocation::Hand { index }));
            }
        }
        out
    }

    fn can_acquire_into_hand(&self, card_id: &str, awoken: bool) -> Result<bool, RunError> {
        let card = self
            .catalog
            .card(card_id)
            .ok_or_else(|| RunError::UnknownCard(card_id.to_string()))?;
        if self.hand.len() < self.config.max_hand {
            return Ok(true);
        }
        // Full hand is still allowed if acquiring this base copy immediately triggers a 3-copy Awaken.
        Ok(!awoken && !card.is_fusion && self.base_copy_locations(card_id).len() >= 2)
    }

    fn build_discover(&mut self, reason: DiscoverReason, target_tier: u8) -> DiscoverPrompt {
        let (rolled_tier, mut exact, mut fallback): (u8, Vec<String>, Vec<String>) = {
            let (rt, ex, fb) = self.catalog.discover_candidates(target_tier);
            (
                rt,
                ex.into_iter().map(|c| c.id.clone()).collect(),
                fb.into_iter().map(|c| c.id.clone()).collect(),
            )
        };
        let mut choices = Vec::with_capacity(DISCOVER_CHOICES);
        let from_exact = DISCOVER_CHOICES.min(exact.len());
        for slot in 0..from_exact {
            let rem = exact.len() - slot;
            let pick = slot + (next_u64(&mut self.rng) as usize) % rem;
            exact.swap(slot, pick);
            choices.push(exact[slot].clone());
        }
        let need_more = DISCOVER_CHOICES.saturating_sub(choices.len());
        let from_fallback = need_more.min(fallback.len());
        for slot in 0..from_fallback {
            let rem = fallback.len() - slot;
            let pick = slot + (next_u64(&mut self.rng) as usize) % rem;
            fallback.swap(slot, pick);
            choices.push(fallback[slot].clone());
        }
        let bonus_gold = if target_tier >= 4 && rolled_tier < target_tier {
            2
        } else {
            0
        };
        DiscoverPrompt {
            reason,
            target_tier,
            rolled_tier,
            bonus_gold,
            choices,
        }
    }

    /// Acquires a card into Hand, automatically checking for 3-copy Awaken on base cards.
    pub fn grant_card(&mut self, card_id: &str, awoken: bool) -> Result<AcquireOutcome, RunError> {
        self.ensure_prep()?;
        let card = self
            .catalog
            .card(card_id)
            .ok_or_else(|| RunError::UnknownCard(card_id.to_string()))?
            .clone();
        if !self.can_acquire_into_hand(card_id, awoken)? {
            return Err(RunError::HandFull {
                max: self.config.max_hand,
            });
        }

        let new_id = self.alloc_id();
        let new_inst = CardInstance {
            id: new_id,
            card_id: card.id.clone(),
            awoken,
        };

        // Check 3-copy Awaken before inserting into Hand so a full hand never temporarily overflows.
        if !awoken && !card.is_fusion {
            let existing = self.base_copy_locations(&card.id);
            if existing.len() >= 2 {
                let c0 = existing[0];
                let c1 = existing[1];
                let consumed_ids = [c0.0, c1.0, new_id];

                // Determine anchor: first Board copy's (lane, height), else Hand.
                let anchor_board = match c0.1 {
                    CardLocation::Board { lane, height } => Some((lane, height)),
                    CardLocation::Hand { .. } => None,
                };

                // Remove the two existing copies safely (highest index first within same container).
                let mut to_remove = [c0.1, c1.1];
                to_remove.sort_by_key(|loc| match *loc {
                    CardLocation::Board { lane, height } => (0u8, lane, std::cmp::Reverse(height)),
                    CardLocation::Hand { index } => (1u8, 0, std::cmp::Reverse(index)),
                });
                for loc in to_remove {
                    self.remove_at(loc);
                }

                let awoken_id = self.alloc_id();
                let awoken_inst = CardInstance {
                    id: awoken_id,
                    card_id: card.id.clone(),
                    awoken: true,
                };
                let location = match anchor_board {
                    Some((lane, height)) => {
                        let h = height.min(self.board[lane].len());
                        self.board[lane].insert(h, awoken_inst);
                        CardLocation::Board { lane, height: h }
                    }
                    None => {
                        let index = self.hand.len();
                        self.hand.push(awoken_inst);
                        CardLocation::Hand { index }
                    }
                };

                let discover = self.build_discover(
                    DiscoverReason::Awaken {
                        card_id: card.id.clone(),
                        from_tier: card.tier,
                    },
                    card.tier.saturating_add(1),
                );
                self.pending_discovers.push_back(discover.clone());

                return Ok(AcquireOutcome {
                    instance_id: awoken_id,
                    location,
                    awakened: Some(AwakenEvent {
                        result_id: awoken_id,
                        card_id: card.id,
                        consumed_ids,
                        location,
                        discover,
                    }),
                });
            }
        }

        let index = self.hand.len();
        self.hand.push(new_inst);
        Ok(AcquireOutcome {
            instance_id: new_id,
            location: CardLocation::Hand { index },
            awakened: None,
        })
    }

    /// Resolves the front pending Discover-1-of-3 reward pick, adding the chosen card to Hand
    /// (and triggering Awaken if it completes a 3-copy set).
    pub fn pick_discover(&mut self, choice_idx: usize) -> Result<AcquireOutcome, RunError> {
        self.ensure_prep()?;
        let prompt = self
            .pending_discovers
            .front()
            .ok_or(RunError::NoPendingDiscover)?;
        let bonus_gold = prompt.bonus_gold;
        let card_id = prompt
            .choices
            .get(choice_idx)
            .ok_or(RunError::InvalidDiscoverChoice(choice_idx))?
            .clone();
        if !self.can_acquire_into_hand(&card_id, false)? {
            return Err(RunError::HandFull {
                max: self.config.max_hand,
            });
        }
        self.pending_discovers.pop_front();
        self.gold = self.gold.saturating_add(bonus_gold);
        self.grant_card(&card_id, false)
    }

    /// Combines two Awoken instances via the curated fusion graph.
    ///
    /// - If a curated recipe exists: consumes `a` and `b`, spawns the bespoke dual-color Fusion
    ///   card at tier `max(parent_a.tier, parent_b.tier) + 1`, respects Tier Budget (falling back
    ///   to Hand if placing on Board would exceed the round's budget), and queues a same-tier
    ///   (`F`) Discover-1-of-3 reward pick.
    /// - If no curated recipe exists: leaves both cards untouched and returns
    ///   [`FusionOutcome::UndiscoveredPair`] (never auto-blends).
    pub fn fuse(&mut self, a: InstanceId, b: InstanceId) -> Result<FusionOutcome, RunError> {
        self.ensure_prep()?;
        if a == b {
            return Err(RunError::SameInstance);
        }
        let loc_a = self.find_instance(a).ok_or(RunError::InstanceNotFound(a))?;
        let loc_b = self.find_instance(b).ok_or(RunError::InstanceNotFound(b))?;
        let inst_a = self.instance(a).expect("found").clone();
        let inst_b = self.instance(b).expect("found").clone();
        if !inst_a.awoken {
            return Err(RunError::RequiresAwoken(a));
        }
        if !inst_b.awoken {
            return Err(RunError::RequiresAwoken(b));
        }

        let Some(recipe) = self
            .catalog
            .lookup_fusion(&inst_a.card_id, &inst_b.card_id)
            .cloned()
        else {
            return Ok(FusionOutcome::UndiscoveredPair {
                a: inst_a.card_id,
                b: inst_b.card_id,
            });
        };

        let card_a = self
            .catalog
            .card(&inst_a.card_id)
            .ok_or_else(|| RunError::UnknownCard(inst_a.card_id.clone()))?;
        let card_b = self
            .catalog
            .card(&inst_b.card_id)
            .ok_or_else(|| RunError::UnknownCard(inst_b.card_id.clone()))?;
        let result_card = self
            .catalog
            .card(&recipe.result)
            .ok_or_else(|| RunError::UnknownCard(recipe.result.clone()))?
            .clone();
        let result_tier = fusion_tier(card_a.tier, card_b.tier);

        // Prefer placing the fused card at target `b`'s board spot (else `a`'s board spot)
        // if doing so fits within the round's Tier Budget after removing the consumed board parents.
        let preferred_board = match (loc_b, loc_a) {
            (CardLocation::Board { lane, height }, _) => Some((lane, height)),
            (_, CardLocation::Board { lane, height }) => Some((lane, height)),
            _ => None,
        };

        // Remove both parents safely (higher index first within the same container).
        let mut to_remove = [loc_a, loc_b];
        to_remove.sort_by_key(|loc| match *loc {
            CardLocation::Board { lane, height } => (0u8, lane, std::cmp::Reverse(height)),
            CardLocation::Hand { index } => (1u8, 0, std::cmp::Reverse(index)),
        });
        for loc in to_remove {
            self.remove_at(loc);
        }

        let result_id = self.alloc_id();
        let fused_inst = CardInstance {
            id: result_id,
            card_id: result_card.id.clone(),
            awoken: false,
        };

        let used_after_removal = self.board_budget_used();
        let fits_on_board = used_after_removal + result_card.budget_cost() <= self.tier_budget();

        let location = match (preferred_board, fits_on_board) {
            (Some((lane, height)), true) => {
                let h = height.min(self.board[lane].len());
                self.board[lane].insert(h, fused_inst);
                CardLocation::Board { lane, height: h }
            }
            _ => {
                let index = self.hand.len();
                self.hand.push(fused_inst);
                CardLocation::Hand { index }
            }
        };

        let discover = self.build_discover(
            DiscoverReason::Fusion {
                card_id: result_card.id.clone(),
                fusion_tier: result_tier,
            },
            result_tier,
        );
        self.pending_discovers.push_back(discover.clone());

        Ok(FusionOutcome::Fused {
            result_id,
            card_id: result_card.id,
            result_tier,
            consumed_ids: [a, b],
            location,
            discover,
        })
    }

    // --- Combat & 12-Round Progression -------------------------------------------------------

    /// Runs the current round's fight against `opponent` using the pure battle engine.
    /// The player's board is cloned cleanly and remains completely intact after the fight.
    pub fn fight_round(&mut self, opponent: &StackedTeam) -> Result<RoundBattleReport, RunError> {
        self.ensure_prep()?;
        let used = self.board_budget_used();
        let limit = self.tier_budget();
        if used > limit {
            return Err(RunError::OverTierBudget {
                used,
                cost: 0,
                limit,
            });
        }
        let you = self.board_to_stacked_team()?;
        let battle = fight_pure_with_config(&you, opponent, self.config.battle);
        let is_crown_fight = self.is_crown_round();
        let lives_before = self.lives;

        match battle.outcome {
            Outcome::Victory => {
                self.wins += 1;
                if is_crown_fight {
                    self.status = RunStatus::CrownVictory;
                }
            }
            Outcome::Defeat => {
                self.losses += 1;
                self.lives = self.lives.saturating_sub(1);
                if self.lives == 0 {
                    self.status = RunStatus::Defeated;
                }
            }
            Outcome::Draw => {
                self.draws += 1;
            }
        }
        self.phase = RunPhase::PostBattle(battle.outcome);

        Ok(RoundBattleReport {
            round: self.round,
            is_crown_fight,
            battle,
            lives_before,
            lives_after: self.lives,
            status_after: self.status,
        })
    }

    /// Convenience wrapper that resolves `opponent` from a serializable [`BoardSnapshot`].
    pub fn fight_snapshot(
        &mut self,
        opponent: &BoardSnapshot,
    ) -> Result<RoundBattleReport, RunError> {
        let team = opponent.to_stacked_team(&self.catalog)?;
        self.fight_round(&team)
    }

    /// Advances from `PostBattle` to the next round's `Prep` phase:
    /// climbs round (`R1 → … → R12`, or stays at `R12` for a Crown rematch while Run Lives > 0),
    /// refreshes Gold (`4g → 10g`), climbs Tier Budget (`2★ → 12★`), and refreshes the Shop
    /// while preserving frozen slots.
    pub fn advance_round(&mut self) -> Result<u32, RunError> {
        if self.status != RunStatus::InProgress {
            return Err(RunError::RunEnded);
        }
        if !matches!(self.phase, RunPhase::PostBattle(_)) {
            return Err(RunError::NotPostBattle);
        }
        if self.round < self.config.max_rounds {
            self.round += 1;
        } else {
            self.crown_attempts += 1;
        }
        self.gold = round_gold(self.round);
        self.refresh_shop_for_new_round();
        self.phase = RunPhase::Prep;
        Ok(self.round)
    }

    /// Jumps directly to `round` in Prep (used by CLI scripted verification & tabletop demos).
    pub fn jump_to_round(&mut self, round: u32) {
        self.round = round.clamp(1, self.config.max_rounds);
        self.gold = round_gold(self.round);
        self.phase = RunPhase::Prep;
        self.status = RunStatus::InProgress;
        self.roll_full_shop();
    }

    /// Overrides an unsold shop slot's card ID (for deterministic scripted tabletop demos).
    pub fn set_shop_slot(&mut self, slot: usize, card_id: &str) -> bool {
        if self.catalog.card(card_id).is_none() {
            return false;
        }
        if let Some(entry) = self.shop.get_mut(slot) {
            entry.card_id = card_id.to_string();
            entry.sold = false;
            entry.frozen = false;
            return true;
        }
        false
    }

    /// Returns to Prep on the same round without advancing (e.g., replay reset).
    pub fn return_to_prep(&mut self) {
        if self.status == RunStatus::InProgress {
            self.phase = RunPhase::Prep;
        }
    }
}
