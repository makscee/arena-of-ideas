//! Pure-Rust, Bevy-free 12-Round Sprint, Universal Grafting, Golden Triples & Level-2 True
//! Fusions Run Engine (`makscee/games#43`, Slice 1 `#44`).
//!
//! Owns the full Core Autobattler run loop per `DESIGN.md`:
//! - 12 Rounds, 3 Run Lives, units return intact after every fight.
//! - Gold `4g → 10g` (`+1g/round`, capped `10g` R7–R12). Buy `3g`, Sell `1g` (`2g` if grafted),
//!   Reroll `1g`, Freeze free.
//! - Auto-tier unlocks (`R1: T1`, `R3: T2`, `R6: T3`, `R9: T4`) with top-row Shop slot counts
//!   `3` (T1), `4` (T2), `5` (T3–T4) — Unit cards only, rolled with `SplitMix64`.
//! - 8-slot Hand + 5-slot Prep Board (flat 5-slot cap, no Tier Budget).
//! - Universal Grafting (zero guardrails, zero Fusion Points, `0g` cost, max 1 graft/unit),
//!   Hand → Board or Board → Board, + Free Ungraft (`0g`, needs 1 open Hand slot).
//! - Golden Triples (`3` identical ungrafted base copies across Hand + Board → Golden `★` + free
//!   `Tier+1` Discover Pick-1-of-3, keeping its 1 Graft slot open).
//! - Level-2 True Fusions (dormant crest on curated pair → lit after 1 battle together →
//!   irreversible evolution inheriting `max(base_fusion, grafted) + 2/+2` + permanent shop auras
//!   on Host A + Golden propagation + free same-tier Discover Pick + 1 fresh Graft slot).
//! - End-of-shop hook (permanent shop buffs/auras, next-shop bonus gold, Vampire permanent HP).
//! - Seeded Blind Async Ghosts (R1–11; never previewed before Fight) & 4 seeded Today's Visible
//!   Champions (inspectable from Round 1; fought on Round 12).

use std::collections::VecDeque;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::core_cards::{
    CoreAbility, CoreCardDef, CoreCatalog, ShopAbility, UnitAuraKind, UnitAuras,
};
use crate::core_combat::{
    CombatOutcome, CombatReport, CombatSide, CombatUnitSpec, PREP_SLOTS, fight_queue_clash,
};

pub const CORE_MAX_ROUNDS: u32 = 12;
pub const CORE_STARTING_LIVES: u8 = 3;
pub const CORE_HAND_SLOTS: usize = 8;
pub const CORE_BOARD_SLOTS: usize = PREP_SLOTS; // 5
pub const CORE_BUY_COST: u32 = 3;
pub const CORE_SELL_VALUE: u32 = 1;
pub const CORE_SELL_GRAFTED_VALUE: u32 = 2;
pub const CORE_REROLL_COST: u32 = 1;
pub const CORE_DISCOVER_CHOICES: usize = 3;

// ---------------------------------------------------------------------------
// SplitMix64 Deterministic RNG (zero power-of-two modulo bias)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `0..bound` using rejection-free Lemire multiply-high scaling.
    pub fn gen_range(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        let r = self.next_u64();
        (((u128::from(r)) * (bound as u128)) >> 64) as usize
    }

    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_range(i + 1);
            slice.swap(i, j);
        }
    }
}

// ---------------------------------------------------------------------------
// Core Run Curves
// ---------------------------------------------------------------------------

/// Gold granted at the start of `round`: `4g` R1, `+1g/round`, capped `10g` R7–R12.
pub fn core_round_gold(round: u32) -> u32 {
    (3 + round.clamp(1, CORE_MAX_ROUNDS)).min(10)
}

/// Auto-tier unlock schedule: `R1: T1`, `R3: T2`, `R6: T3`, `R9: T4`.
pub fn core_shop_tier(round: u32) -> u8 {
    match round.clamp(1, CORE_MAX_ROUNDS) {
        1..=2 => 1,
        3..=5 => 2,
        6..=8 => 3,
        _ => 4,
    }
}

/// Next `(tier, unlock_round)` milestone, if any remains.
pub fn core_next_tier_unlock(round: u32) -> Option<(u8, u32)> {
    match round {
        0..=2 => Some((2, 3)),
        3..=5 => Some((3, 6)),
        6..=8 => Some((4, 9)),
        _ => None,
    }
}

/// Top-row Shop visible card count: `3` (T1), `4` (T2), `5` (T3–T4).
pub fn core_shop_slot_count(round: u32) -> usize {
    match core_shop_tier(round) {
        1 => 3,
        2 => 4,
        _ => 5,
    }
}

// ---------------------------------------------------------------------------
// Core Unit, Graft, Fusion Crest, Discover & Shop State
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreUnit {
    pub id: u64,
    pub card_id: String,
    pub golden: bool,
    pub is_true_fusion: bool,
    /// Permanent shop buffs (Squire, Treant, Thornblade, Grovekeeper) & Vampire on-kill HP.
    pub bonus_pwr: i32,
    pub bonus_hp: i32,
    /// Permanent shop `◈` Auras (Druid, Enchanter, Thornblade, Grovekeeper).
    pub shop_auras: UnitAuras,
    /// Optional grafted partner (`max 1 graft/unit`). Stored intact so Free Ungraft (`0g`) splits
    /// Host `A` and Graft `B` back cleanly while preserving each unit's own stats & auras.
    pub graft: Option<Box<CoreUnit>>,
    /// Number of battles Host `A` and Graft `B` have fought together (`>= 1` lights up curated
    /// Level-2 True Fusion crest; resets to `0` on Ungraft).
    pub graft_battles_together: u8,
}

impl CoreUnit {
    pub fn new(id: u64, card_id: impl Into<String>, is_true_fusion: bool) -> Self {
        Self {
            id,
            card_id: card_id.into(),
            golden: false,
            is_true_fusion,
            bonus_pwr: 0,
            bonus_hp: 0,
            shop_auras: UnitAuras::ZERO,
            graft: None,
            graft_battles_together: 0,
        }
    }

    pub fn is_grafted(&self) -> bool {
        self.graft.is_some()
    }

    /// Own effective stats (excluding any grafted partner).
    pub fn own_stats(&self, catalog: &CoreCatalog) -> (i32, i32) {
        let (bp, bh) = catalog
            .card(&self.card_id)
            .map(|d| d.stats(self.golden))
            .unwrap_or((1, 1));
        ((bp + self.bonus_pwr).max(0), (bh + self.bonus_hp).max(1))
    }

    /// Total effective stats (`A + B` when grafted).
    pub fn total_stats(&self, catalog: &CoreCatalog) -> (i32, i32) {
        let (ap, ah) = self.own_stats(catalog);
        if let Some(g) = &self.graft {
            let (gp, gh) = g.own_stats(catalog);
            (ap + gp, ah + gh)
        } else {
            (ap, ah)
        }
    }

    /// Total starting `◈` Auras carried into combat (`A.shop_auras + B.shop_auras`).
    pub fn total_shop_auras(&self) -> UnitAuras {
        if let Some(g) = &self.graft {
            UnitAuras::combined(self.shop_auras, g.shop_auras)
        } else {
            self.shop_auras
        }
    }

    /// Recharges every `◈` Aura kind currently present on this unit (including any aura carried
    /// by its Graft partner `B`), crediting the permanent `+amount` charges onto Host `A`.
    /// Returns how many aura kinds were recharged.
    pub fn recharge_shop_auras(&mut self, amount: u8) -> u8 {
        let combined = self.total_shop_auras();
        let mut count = 0;
        if combined.shield > 0 {
            self.shop_auras.add(UnitAuraKind::Shield, amount);
            count += 1;
        }
        if combined.thorns > 0 {
            self.shop_auras.add(UnitAuraKind::Thorns, amount);
            count += 1;
        }
        if combined.hex > 0 {
            self.shop_auras.add(UnitAuraKind::Hex, amount);
            count += 1;
        }
        count
    }

    /// All intact combat abilities running on this body (`A ++ B` when grafted, zero guardrails).
    pub fn combat_abilities(&self, catalog: &CoreCatalog) -> Vec<CoreAbility> {
        let mut out = catalog
            .card(&self.card_id)
            .map(|d| d.combat_abilities_for(self.golden))
            .unwrap_or_default();
        if let Some(g) = &self.graft
            && let Some(gd) = catalog.card(&g.card_id)
        {
            out.extend(gd.combat_abilities_for(g.golden));
        }
        out
    }

    /// All intact end-of-shop abilities running on this body (`A ++ B` when grafted).
    pub fn shop_abilities(&self, catalog: &CoreCatalog) -> Vec<ShopAbility> {
        let mut out = catalog
            .card(&self.card_id)
            .map(|d| d.shop_abilities_for(self.golden))
            .unwrap_or_default();
        if let Some(g) = &self.graft
            && let Some(gd) = catalog.card(&g.card_id)
        {
            out.extend(gd.shop_abilities_for(g.golden));
        }
        out
    }

    /// Converts this run unit into a [`CombatUnitSpec`] for Queue Clash combat.
    pub fn to_combat_spec(&self, catalog: &CoreCatalog) -> CombatUnitSpec {
        let def = catalog
            .card(&self.card_id)
            .unwrap_or_else(|| panic!("unknown card_id '{}'", self.card_id));
        let (pwr, hp) = self.total_stats(catalog);
        let (graft_card_id, graft_name, secondary) = if let Some(g) = &self.graft {
            let gdef = catalog
                .card(&g.card_id)
                .unwrap_or_else(|| panic!("unknown graft card_id '{}'", g.card_id));
            (
                Some(gdef.id.clone()),
                Some(gdef.name.clone()),
                Some(gdef.primary),
            )
        } else {
            (None, None, def.secondary)
        };
        CombatUnitSpec {
            source_id: self.id,
            card_id: def.id.clone(),
            name: def.name.clone(),
            graft_card_id,
            graft_name,
            primary: def.primary,
            secondary,
            golden: self.golden,
            pwr,
            hp,
            auras: self.total_shop_auras(),
            abilities: self.combat_abilities(catalog),
            is_token: false,
            is_skeleton: false,
        }
    }
}

/// Level-2 True Fusion crest state on a grafted unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FusionCrest {
    /// Pair is not a curated resonant pair (or unit is not grafted).
    None,
    /// Curated resonant pair grafted together, needs 1 battle together to charge.
    Dormant { fusion_id: String },
    /// Curated resonant pair fought >= 1 battle together; clicking irreversibly evolves!
    Ready { fusion_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopOffer {
    pub card_id: String,
    pub frozen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoverSource {
    GoldenTriple { card_id: String },
    TrueFusion { fusion_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingDiscover {
    pub source: DiscoverSource,
    pub target_tier: u8,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopEvent {
    StatBuff {
        slot: usize,
        pwr: i32,
        hp: i32,
    },
    AuraAdded {
        slot: usize,
        aura: UnitAuraKind,
        charges: u8,
    },
    AuraRecharged {
        slot: usize,
        charges: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoreRunStatus {
    InProgress,
    ChampionVictory,
    Eliminated,
}

/// One of Today's Visible Champions (inspectable from Round 1 via slide-down overlay; fought R12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChampionLineup {
    pub id: String,
    pub title: String,
    pub tagline: String,
    pub units: Vec<CombatUnitSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundFightSummary {
    pub round: u32,
    pub opponent_label: String,
    pub is_champion: bool,
    pub shop_events: Vec<ShopEvent>,
    pub report: CombatReport,
    pub lives_after: u8,
    pub status_after: CoreRunStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreRunError {
    RunAlreadyOver,
    DiscoverPending,
    NoPendingDiscover,
    InvalidShopSlot(usize),
    InvalidHandSlot(usize),
    InvalidBoardSlot(usize),
    InsufficientGold { have: u32, need: u32 },
    HandFull,
    BoardFull,
    EmptyBoard,
    TargetAlreadyGrafted,
    SourceAlreadyGrafted,
    SameSlot,
    NotGrafted,
    FusionNotReady,
}

impl fmt::Display for CoreRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RunAlreadyOver => write!(f, "Run has already ended"),
            Self::DiscoverPending => write!(f, "Pick your Discover reward first"),
            Self::NoPendingDiscover => write!(f, "No Discover reward is pending"),
            Self::InvalidShopSlot(i) => write!(f, "Shop slot {i} is empty"),
            Self::InvalidHandSlot(i) => write!(f, "Hand slot {i} is empty"),
            Self::InvalidBoardSlot(i) => write!(f, "Board slot {i} is empty"),
            Self::InsufficientGold { have, need } => {
                write!(f, "Not enough gold ({have}g / {need}g)")
            }
            Self::HandFull => write!(f, "Hand is full (max {CORE_HAND_SLOTS})"),
            Self::BoardFull => write!(f, "Board is full (max {CORE_BOARD_SLOTS})"),
            Self::EmptyBoard => write!(f, "Place at least 1 unit on your board before Fight"),
            Self::TargetAlreadyGrafted => write!(f, "Host unit already has a graft (max 1)"),
            Self::SourceAlreadyGrafted => {
                write!(f, "Ungraft the dragged unit before grafting it onto another host")
            }
            Self::SameSlot => write!(f, "Cannot graft a unit onto itself"),
            Self::NotGrafted => write!(f, "Unit is not grafted"),
            Self::FusionNotReady => {
                write!(f, "Curated pair needs 1 battle together before True Fusion")
            }
        }
    }
}

impl std::error::Error for CoreRunError {}

// ---------------------------------------------------------------------------
// CoreRunState
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreRunState {
    pub catalog: CoreCatalog,
    pub seed: u64,
    pub rng: SplitMix64,
    pub next_unit_id: u64,
    pub round: u32,
    pub lives: u8,
    pub gold: u32,
    pub pending_bonus_gold: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub status: CoreRunStatus,
    pub shop: Vec<Option<ShopOffer>>,
    pub hand: Vec<CoreUnit>,
    /// Ordered 5-slot Prep lineup (`Slot 0 = Front/Leftmost .. Slot 4 = Back/Rightmost`).
    pub board: Vec<CoreUnit>,
    pub pending_discovers: VecDeque<PendingDiscover>,
    pub champions: Vec<ChampionLineup>,
    pub todays_champion_idx: usize,
    pub last_fight: Option<RoundFightSummary>,
}

impl CoreRunState {
    pub fn new(seed: u64) -> Self {
        Self::with_catalog(CoreCatalog::starter(), seed)
    }

    pub fn with_catalog(catalog: CoreCatalog, seed: u64) -> Self {
        let mut rng = SplitMix64::new(seed);
        let champions = seeded_champions(&catalog);
        let todays_champion_idx = rng.gen_range(champions.len().max(1));
        let mut state = Self {
            catalog,
            seed,
            rng,
            next_unit_id: 1,
            round: 1,
            lives: CORE_STARTING_LIVES,
            gold: core_round_gold(1),
            pending_bonus_gold: 0,
            wins: 0,
            draws: 0,
            losses: 0,
            status: CoreRunStatus::InProgress,
            shop: Vec::new(),
            hand: Vec::new(),
            board: Vec::new(),
            pending_discovers: VecDeque::new(),
            champions,
            todays_champion_idx,
            last_fight: None,
        };
        state.roll_shop(false);
        state
    }

    pub fn alloc_unit(&mut self, card_id: &str, is_true_fusion: bool) -> CoreUnit {
        let id = self.next_unit_id;
        self.next_unit_id += 1;
        CoreUnit::new(id, card_id, is_true_fusion)
    }

    pub fn unlocked_tier(&self) -> u8 {
        core_shop_tier(self.round)
    }

    pub fn shop_slot_count(&self) -> usize {
        core_shop_slot_count(self.round)
    }

    /// Today's Visible Champion — ALWAYS inspectable from Round 1 via the top slide-down overlay.
    pub fn todays_champion(&self) -> &ChampionLineup {
        &self.champions[self.todays_champion_idx % self.champions.len()]
    }

    /// Blind Async PvP invariant: R1–R11 next opponents are NEVER shown before Fight (`None`).
    /// Only Round 12 reveals Today's Visible Champion.
    pub fn preview_next_opponent(&self) -> Option<&ChampionLineup> {
        if self.round >= CORE_MAX_ROUNDS {
            Some(self.todays_champion())
        } else {
            None
        }
    }

    pub fn fusion_crest(&self, board_slot: usize) -> FusionCrest {
        let Some(unit) = self.board.get(board_slot) else {
            return FusionCrest::None;
        };
        let Some(graft) = unit.graft.as_deref() else {
            return FusionCrest::None;
        };
        let Some(fusion) = self.catalog.fusion_for_pair(&unit.card_id, &graft.card_id) else {
            return FusionCrest::None;
        };
        if unit.graft_battles_together >= 1 {
            FusionCrest::Ready {
                fusion_id: fusion.id.clone(),
            }
        } else {
            FusionCrest::Dormant {
                fusion_id: fusion.id.clone(),
            }
        }
    }

    /// Rolls the top-row Shop (`3` cards T1, `4` T2, `5` T3–T4; Unit cards only via SplitMix64).
    /// When `preserve_frozen` is true, any frozen slot stays untouched and unfreezes on new round.
    pub fn roll_shop(&mut self, preserve_frozen: bool) {
        let slots = self.shop_slot_count();
        let pool: Vec<String> = self
            .catalog
            .shop_pool(self.unlocked_tier())
            .into_iter()
            .map(|c| c.id.clone())
            .collect();
        if pool.is_empty() {
            self.shop = vec![None; slots];
            return;
        }

        let mut next = Vec::with_capacity(slots);
        for i in 0..slots {
            if preserve_frozen
                && let Some(Some(existing)) = self.shop.get(i)
                && existing.frozen
            {
                next.push(Some(ShopOffer {
                    card_id: existing.card_id.clone(),
                    frozen: false,
                }));
                continue;
            }
            let pick = pool[self.rng.gen_range(pool.len())].clone();
            next.push(Some(ShopOffer {
                card_id: pick,
                frozen: false,
            }));
        }
        self.shop = next;
    }

    fn ensure_prep_ready(&self) -> Result<(), CoreRunError> {
        if self.status != CoreRunStatus::InProgress {
            return Err(CoreRunError::RunAlreadyOver);
        }
        if !self.pending_discovers.is_empty() {
            return Err(CoreRunError::DiscoverPending);
        }
        Ok(())
    }

    /// Buys a Unit card from `shop_slot` (`3g`) into Hand, then checks for Golden Triples.
    pub fn buy(&mut self, shop_slot: usize) -> Result<u64, CoreRunError> {
        self.ensure_prep_ready()?;
        let Some(Some(offer)) = self.shop.get(shop_slot) else {
            return Err(CoreRunError::InvalidShopSlot(shop_slot));
        };
        if self.gold < CORE_BUY_COST {
            return Err(CoreRunError::InsufficientGold {
                have: self.gold,
                need: CORE_BUY_COST,
            });
        }
        // Allow buying a 3rd copy even on a full 8-slot hand if it immediately forms a Golden Triple!
        let will_triple = self.count_ungrafted_base_copies(&offer.card_id) >= 2;
        if self.hand.len() >= CORE_HAND_SLOTS && !will_triple {
            return Err(CoreRunError::HandFull);
        }

        let card_id = offer.card_id.clone();
        self.gold -= CORE_BUY_COST;
        self.shop[shop_slot] = None;
        let unit = self.alloc_unit(&card_id, false);
        let uid = unit.id;
        self.hand.push(unit);
        self.resolve_golden_triples();
        Ok(uid)
    }

    /// Rerolls the Shop (`1g`), clearing any freeze flags.
    pub fn reroll(&mut self) -> Result<(), CoreRunError> {
        self.ensure_prep_ready()?;
        if self.gold < CORE_REROLL_COST {
            return Err(CoreRunError::InsufficientGold {
                have: self.gold,
                need: CORE_REROLL_COST,
            });
        }
        self.gold -= CORE_REROLL_COST;
        self.roll_shop(false);
        Ok(())
    }

    /// Toggles Freeze on a Shop slot (free).
    pub fn toggle_freeze(&mut self, shop_slot: usize) -> Result<bool, CoreRunError> {
        self.ensure_prep_ready()?;
        let Some(Some(offer)) = self.shop.get_mut(shop_slot) else {
            return Err(CoreRunError::InvalidShopSlot(shop_slot));
        };
        offer.frozen = !offer.frozen;
        Ok(offer.frozen)
    }

    /// Freezes or unfreezes all non-empty Shop slots (free).
    pub fn toggle_freeze_all(&mut self) -> Result<bool, CoreRunError> {
        self.ensure_prep_ready()?;
        let any_unfrozen = self
            .shop
            .iter()
            .flatten()
            .any(|offer| !offer.frozen);
        for offer in self.shop.iter_mut().flatten() {
            offer.frozen = any_unfrozen;
        }
        Ok(any_unfrozen)
    }

    /// Deploys a unit from Hand onto the Prep Board (`Slot 0..5`, flat 5-slot cap).
    pub fn deploy_from_hand(
        &mut self,
        hand_idx: usize,
        board_insert_idx: Option<usize>,
    ) -> Result<usize, CoreRunError> {
        self.ensure_prep_ready()?;
        if hand_idx >= self.hand.len() {
            return Err(CoreRunError::InvalidHandSlot(hand_idx));
        }
        if self.board.len() >= CORE_BOARD_SLOTS {
            return Err(CoreRunError::BoardFull);
        }
        let unit = self.hand.remove(hand_idx);
        let idx = board_insert_idx.unwrap_or(self.board.len()).min(self.board.len());
        self.board.insert(idx, unit);
        Ok(idx)
    }

    /// Returns a board unit back to Hand (requires open Hand slot).
    pub fn return_to_hand(&mut self, board_idx: usize) -> Result<usize, CoreRunError> {
        self.ensure_prep_ready()?;
        if board_idx >= self.board.len() {
            return Err(CoreRunError::InvalidBoardSlot(board_idx));
        }
        if self.hand.len() >= CORE_HAND_SLOTS {
            return Err(CoreRunError::HandFull);
        }
        let unit = self.board.remove(board_idx);
        self.hand.push(unit);
        Ok(self.hand.len() - 1)
    }

    /// Reorders a unit on the 5-slot Prep Board (`from_idx` → `to_idx`).
    pub fn move_board_unit(&mut self, from_idx: usize, to_idx: usize) -> Result<(), CoreRunError> {
        self.ensure_prep_ready()?;
        if from_idx >= self.board.len() {
            return Err(CoreRunError::InvalidBoardSlot(from_idx));
        }
        if to_idx >= self.board.len() {
            return Err(CoreRunError::InvalidBoardSlot(to_idx));
        }
        if from_idx == to_idx {
            return Ok(());
        }
        let unit = self.board.remove(from_idx);
        self.board.insert(to_idx, unit);
        Ok(())
    }

    /// Sells a unit from Hand (`1g`, or `2g` if grafted).
    pub fn sell_hand(&mut self, hand_idx: usize) -> Result<u32, CoreRunError> {
        self.ensure_prep_ready()?;
        if hand_idx >= self.hand.len() {
            return Err(CoreRunError::InvalidHandSlot(hand_idx));
        }
        let unit = self.hand.remove(hand_idx);
        let value = if unit.is_grafted() {
            CORE_SELL_GRAFTED_VALUE
        } else {
            CORE_SELL_VALUE
        };
        self.gold += value;
        Ok(value)
    }

    /// Sells a unit from Board (`1g`, or `2g` if grafted).
    pub fn sell_board(&mut self, board_idx: usize) -> Result<u32, CoreRunError> {
        self.ensure_prep_ready()?;
        if board_idx >= self.board.len() {
            return Err(CoreRunError::InvalidBoardSlot(board_idx));
        }
        let unit = self.board.remove(board_idx);
        let value = if unit.is_grafted() {
            CORE_SELL_GRAFTED_VALUE
        } else {
            CORE_SELL_VALUE
        };
        self.gold += value;
        Ok(value)
    }

    /// Universal Grafting (`Hand → Board`): grafts Hand card `B` onto ungrafted Board Host `A`
    /// (`0g`, zero guardrails, max 1 graft/unit).
    pub fn graft_from_hand(
        &mut self,
        hand_idx: usize,
        host_board_idx: usize,
    ) -> Result<FusionCrest, CoreRunError> {
        self.ensure_prep_ready()?;
        if hand_idx >= self.hand.len() {
            return Err(CoreRunError::InvalidHandSlot(hand_idx));
        }
        if host_board_idx >= self.board.len() {
            return Err(CoreRunError::InvalidBoardSlot(host_board_idx));
        }
        if self.board[host_board_idx].is_grafted() {
            return Err(CoreRunError::TargetAlreadyGrafted);
        }
        if self.hand[hand_idx].is_grafted() {
            return Err(CoreRunError::SourceAlreadyGrafted);
        }
        let partner = self.hand.remove(hand_idx);
        self.board[host_board_idx].graft = Some(Box::new(partner));
        self.board[host_board_idx].graft_battles_together = 0;
        Ok(self.fusion_crest(host_board_idx))
    }

    /// Universal Grafting (`Board → Board`): grafts ungrafted Board unit `B` onto ungrafted Board
    /// Host `A` (`0g`, zero guardrails, max 1 graft/unit). Returns the Host's updated board index.
    pub fn graft_board_to_board(
        &mut self,
        src_board_idx: usize,
        host_board_idx: usize,
    ) -> Result<(usize, FusionCrest), CoreRunError> {
        self.ensure_prep_ready()?;
        if src_board_idx >= self.board.len() {
            return Err(CoreRunError::InvalidBoardSlot(src_board_idx));
        }
        if host_board_idx >= self.board.len() {
            return Err(CoreRunError::InvalidBoardSlot(host_board_idx));
        }
        if src_board_idx == host_board_idx {
            return Err(CoreRunError::SameSlot);
        }
        if self.board[host_board_idx].is_grafted() {
            return Err(CoreRunError::TargetAlreadyGrafted);
        }
        if self.board[src_board_idx].is_grafted() {
            return Err(CoreRunError::SourceAlreadyGrafted);
        }
        let partner = self.board.remove(src_board_idx);
        let new_host_idx = if src_board_idx < host_board_idx {
            host_board_idx - 1
        } else {
            host_board_idx
        };
        self.board[new_host_idx].graft = Some(Box::new(partner));
        self.board[new_host_idx].graft_battles_together = 0;
        let crest = self.fusion_crest(new_host_idx);
        Ok((new_host_idx, crest))
    }

    /// Free Ungraft (`0g`, needs 1 open Hand slot): splits Host `A` (stays on board with its stats,
    /// permanent shop buffs earned while grafted, and shop auras) and Graft `B` (returns to Hand
    /// with its own remembered stats/auras), resets 1-battle Fusion charge, and checks Triples.
    pub fn ungraft_board(&mut self, board_idx: usize) -> Result<u64, CoreRunError> {
        self.ensure_prep_ready()?;
        if board_idx >= self.board.len() {
            return Err(CoreRunError::InvalidBoardSlot(board_idx));
        }
        if !self.board[board_idx].is_grafted() {
            return Err(CoreRunError::NotGrafted);
        }
        if self.hand.len() >= CORE_HAND_SLOTS {
            return Err(CoreRunError::HandFull);
        }
        let partner = *self.board[board_idx]
            .graft
            .take()
            .expect("checked is_grafted");
        self.board[board_idx].graft_battles_together = 0;
        let partner_id = partner.id;
        self.hand.push(partner);
        // Now that Host A and Graft B are ungrafted again, check if 3 ungrafted base copies exist!
        self.resolve_golden_triples();
        Ok(partner_id)
    }

    /// Level-2 True Fusion Evolution: clicks the lit Fusion crest on `board_idx` (after fighting 1
    /// battle together) to irreversibly evolve into the bespoke Dual-Color True Fusion:
    /// - inherits `max(base_fusion_stats, grafted_stats) + 2/+2` + permanent shop auras on Host `A`
    /// - if `>= 1` parent was Golden → Golden True Fusion (`2×` Fusion numbers)
    /// - grants a free same-tier Discover Pick
    /// - opens 1 fresh Graft slot (`graft = None`).
    pub fn evolve_true_fusion(&mut self, board_idx: usize) -> Result<String, CoreRunError> {
        self.ensure_prep_ready()?;
        let FusionCrest::Ready { fusion_id } = self.fusion_crest(board_idx) else {
            return Err(CoreRunError::FusionNotReady);
        };
        let fusion_def = self
            .catalog
            .card(&fusion_id)
            .cloned()
            .expect("curated fusion must exist in catalog");

        let host = &self.board[board_idx];
        let graft = host.graft.as_deref().expect("crest Ready implies grafted");
        let golden = host.golden || graft.golden;
        let grafted_stats = host.total_stats(&self.catalog);
        let fusion_base = fusion_def.stats(golden);
        let target_pwr = fusion_base.0.max(grafted_stats.0) + 2;
        let target_hp = fusion_base.1.max(grafted_stats.1) + 2;
        let kept_auras = host.shop_auras;

        let mut evolved = self.alloc_unit(&fusion_def.id, true);
        evolved.golden = golden;
        evolved.bonus_pwr = target_pwr - fusion_base.0;
        evolved.bonus_hp = target_hp - fusion_base.1;
        evolved.shop_auras = kept_auras;
        evolved.graft = None; // Fresh Graft slot open!
        evolved.graft_battles_together = 0;

        self.board[board_idx] = evolved;
        self.queue_discover(
            DiscoverSource::TrueFusion {
                fusion_id: fusion_def.id.clone(),
            },
            fusion_def.tier,
        );
        Ok(fusion_def.id)
    }

    /// Picks 1 of the 3 offered Discover cards into Hand (or Board if Hand is full and Board has
    /// space), then checks Golden Triples.
    pub fn pick_discover(&mut self, option_idx: usize) -> Result<u64, CoreRunError> {
        let Some(front) = self.pending_discovers.front() else {
            return Err(CoreRunError::NoPendingDiscover);
        };
        if option_idx >= front.options.len() {
            return Err(CoreRunError::InvalidShopSlot(option_idx));
        }
        let chosen_id = front.options[option_idx].clone();
        let will_triple = self.count_ungrafted_base_copies(&chosen_id) >= 2;
        if self.hand.len() >= CORE_HAND_SLOTS
            && self.board.len() >= CORE_BOARD_SLOTS
            && !will_triple
        {
            return Err(CoreRunError::HandFull);
        }
        self.pending_discovers.pop_front();
        let unit = self.alloc_unit(&chosen_id, false);
        let uid = unit.id;
        if self.hand.len() < CORE_HAND_SLOTS || will_triple {
            self.hand.push(unit);
        } else {
            self.board.push(unit);
        }
        self.resolve_golden_triples();
        Ok(uid)
    }

    fn count_ungrafted_base_copies(&self, card_id: &str) -> usize {
        let pred = |u: &&CoreUnit| {
            u.card_id == card_id && !u.is_grafted() && !u.golden && !u.is_true_fusion
        };
        self.board.iter().filter(pred).count() + self.hand.iter().filter(pred).count()
    }

    /// Scans Board + Hand for 3 identical ungrafted non-Golden base copies and merges them into a
    /// Golden (`★`) unit + queues a free `Tier+1` Discover Pick-1-of-3. Grafted cards NEVER
    /// auto-pull into Triples.
    fn resolve_golden_triples(&mut self) {
        loop {
            // Find any card_id with >= 3 ungrafted non-golden base copies
            let mut triple_card_id: Option<String> = None;
            for u in self.board.iter().chain(self.hand.iter()) {
                if !u.is_grafted()
                    && !u.golden
                    && !u.is_true_fusion
                    && self.count_ungrafted_base_copies(&u.card_id) >= 3
                {
                    triple_card_id = Some(u.card_id.clone());
                    break;
                }
            }
            let Some(cid) = triple_card_id else {
                break;
            };

            let mut taken: Vec<CoreUnit> = Vec::with_capacity(3);
            let mut anchor_board_idx: Option<usize> = None;

            // Pull from Board first (recording the first board slot so the Golden unit stays there)
            let mut i = 0;
            while i < self.board.len() && taken.len() < 3 {
                let u = &self.board[i];
                if u.card_id == cid && !u.is_grafted() && !u.golden && !u.is_true_fusion {
                    if anchor_board_idx.is_none() {
                        anchor_board_idx = Some(i);
                    }
                    taken.push(self.board.remove(i));
                } else {
                    i += 1;
                }
            }
            // Pull remaining from Hand
            let mut j = 0;
            while j < self.hand.len() && taken.len() < 3 {
                let u = &self.hand[j];
                if u.card_id == cid && !u.is_grafted() && !u.golden && !u.is_true_fusion {
                    taken.push(self.hand.remove(j));
                } else {
                    j += 1;
                }
            }

            let mut golden_unit = self.alloc_unit(&cid, false);
            golden_unit.golden = true;
            for copy in &taken {
                golden_unit.bonus_pwr += copy.bonus_pwr;
                golden_unit.bonus_hp += copy.bonus_hp;
                golden_unit.shop_auras.merge_from(&copy.shop_auras);
            }

            if let Some(slot) = anchor_board_idx {
                let clamped = slot.min(self.board.len());
                self.board.insert(clamped, golden_unit);
            } else {
                self.hand.push(golden_unit);
            }

            let base_tier = self.catalog.card(&cid).map(|c| c.tier).unwrap_or(1);
            self.queue_discover(
                DiscoverSource::GoldenTriple { card_id: cid },
                base_tier.saturating_add(1),
            );
        }
    }

    fn queue_discover(&mut self, source: DiscoverSource, target_tier: u8) {
        let mut pool: Vec<String> = self
            .catalog
            .discover_pool(target_tier)
            .into_iter()
            .map(|c| c.id.clone())
            .collect();
        self.rng.shuffle(&mut pool);
        pool.truncate(CORE_DISCOVER_CHOICES);
        self.pending_discovers.push_back(PendingDiscover {
            source,
            target_tier: target_tier.clamp(1, self.catalog.max_base_tier()),
            options: pool,
        });
    }

    /// Evaluates all `End of shop` permanent scaling hooks across the player's board (`Slot 0 → 4`).
    /// Permanent shop buffs & shop auras earned while grafted stay on Host `A`.
    pub fn resolve_end_of_shop(&mut self) -> Vec<ShopEvent> {
        let mut events = Vec::new();
        let len = self.board.len();
        for slot in 0..len {
            let abilities = self.board[slot].shop_abilities(&self.catalog);
            for ab in abilities {
                match ab {
                    ShopAbility::BuffAllyAhead { pwr, hp } => {
                        if slot > 0 {
                            self.board[slot - 1].bonus_pwr += pwr;
                            self.board[slot - 1].bonus_hp += hp;
                            events.push(ShopEvent::StatBuff {
                                slot: slot - 1,
                                pwr,
                                hp,
                            });
                        }
                    }
                    ShopAbility::AddAuraToMeAndAhead { aura, charges } => {
                        self.board[slot].shop_auras.add(aura, charges);
                        events.push(ShopEvent::AuraAdded {
                            slot,
                            aura,
                            charges,
                        });
                        if slot > 0 {
                            self.board[slot - 1].shop_auras.add(aura, charges);
                            events.push(ShopEvent::AuraAdded {
                                slot: slot - 1,
                                aura,
                                charges,
                            });
                        }
                    }
                    ShopAbility::BuffAndAuraMeAndAhead {
                        pwr,
                        hp,
                        aura,
                        charges,
                    } => {
                        let targets: Vec<usize> = if slot > 0 {
                            vec![slot, slot - 1]
                        } else {
                            vec![slot]
                        };
                        for t in targets {
                            self.board[t].bonus_pwr += pwr;
                            self.board[t].bonus_hp += hp;
                            self.board[t].shop_auras.add(aura, charges);
                            events.push(ShopEvent::StatBuff { slot: t, pwr, hp });
                            events.push(ShopEvent::AuraAdded {
                                slot: t,
                                aura,
                                charges,
                            });
                        }
                    }
                    ShopAbility::RechargeAdjacentOrGain {
                        charges,
                        fallback_aura,
                        fallback_charges,
                    } => {
                        let mut targets = Vec::new();
                        if slot > 0 {
                            targets.push(slot - 1);
                        }
                        targets.push(slot);
                        if slot + 1 < len {
                            targets.push(slot + 1);
                        }
                        let mut recharged_any = false;
                        for t in targets {
                            if self.board[t].recharge_shop_auras(charges) > 0 {
                                recharged_any = true;
                                events.push(ShopEvent::AuraRecharged { slot: t, charges });
                            }
                        }
                        if !recharged_any {
                            self.board[slot]
                                .shop_auras
                                .add(fallback_aura, fallback_charges);
                            events.push(ShopEvent::AuraAdded {
                                slot,
                                aura: fallback_aura,
                                charges: fallback_charges,
                            });
                        }
                    }
                    ShopAbility::BuffAllAlliesDoubleGrafted { pwr, hp } => {
                        for t in 0..len {
                            let mult = if self.board[t].is_grafted() { 2 } else { 1 };
                            let dp = pwr * mult;
                            let dh = hp * mult;
                            self.board[t].bonus_pwr += dp;
                            self.board[t].bonus_hp += dh;
                            events.push(ShopEvent::StatBuff {
                                slot: t,
                                pwr: dp,
                                hp: dh,
                            });
                        }
                    }
                    ShopAbility::RechargeBoardAndBuffAuraAllies { charges, pwr, hp } => {
                        for t in 0..len {
                            if self.board[t].total_shop_auras().has_any() {
                                self.board[t].recharge_shop_auras(charges);
                                self.board[t].bonus_pwr += pwr;
                                self.board[t].bonus_hp += hp;
                                events.push(ShopEvent::AuraRecharged { slot: t, charges });
                                events.push(ShopEvent::StatBuff { slot: t, pwr, hp });
                            }
                        }
                    }
                }
            }
        }
        events
    }

    /// Generates the opponent lineup for `self.round` (blind async ghost for R1–11; Today's
    /// Visible Champion for R12).
    pub fn build_round_opponent(&self, round: u32) -> (String, bool, Vec<CombatUnitSpec>) {
        if round >= CORE_MAX_ROUNDS {
            let champ = self.todays_champion();
            return (champ.title.clone(), true, champ.units.clone());
        }
        let ghost = generate_blind_ghost(&self.catalog, self.seed, round);
        (format!("Round {round} Ghost"), false, ghost)
    }

    /// Ends Shop Prep, runs `End of shop` hooks, fights the Queue Clash battle (units return intact
    /// afterwards), updates Run Lives, 1-battle Fusion charges, permanent Vampire HP gains, and
    /// next-shop bonus gold, and advances to the next round (or concludes the run on R12 / 0 Lives).
    pub fn fight_round(&mut self) -> Result<RoundFightSummary, CoreRunError> {
        self.ensure_prep_ready()?;
        if self.board.is_empty() {
            return Err(CoreRunError::EmptyBoard);
        }

        let current_round = self.round;
        let shop_events = self.resolve_end_of_shop();
        let you_specs: Vec<CombatUnitSpec> = self
            .board
            .iter()
            .map(|u| u.to_combat_spec(&self.catalog))
            .collect();
        let (opponent_label, is_champion, enemy_specs) = self.build_round_opponent(current_round);

        let report = fight_queue_clash(&you_specs, &enemy_specs);

        // Apply permanent combat rewards (Cultist next-shop gold & Vampire permanent on-kill HP)
        self.pending_bonus_gold = self
            .pending_bonus_gold
            .saturating_add(report.next_shop_bonus_gold[CombatSide::You.idx()]);
        for &(side, source_id, hp_gain) in &report.permanent_hp_gains {
            if side == CombatSide::You
                && let Some(u) = self.board.iter_mut().find(|u| u.id == source_id)
            {
                u.bonus_hp += hp_gain;
            }
        }

        // Charge every grafted unit on the board (+1 battle fought together)
        for u in &mut self.board {
            if u.is_grafted() {
                u.graft_battles_together = u.graft_battles_together.saturating_add(1);
            }
        }

        // Update Run Lives & record W/L/D (Draw = 0 Lives lost)
        match report.outcome {
            CombatOutcome::Victory => self.wins += 1,
            CombatOutcome::Draw => self.draws += 1,
            CombatOutcome::Defeat => {
                self.losses += 1;
                self.lives = self.lives.saturating_sub(1);
            }
        }

        // Run progression
        if self.lives == 0 {
            self.status = CoreRunStatus::Eliminated;
        } else if current_round >= CORE_MAX_ROUNDS {
            match report.outcome {
                CombatOutcome::Victory => self.status = CoreRunStatus::ChampionVictory,
                CombatOutcome::Draw | CombatOutcome::Defeat => {
                    // On Round 12 with lives remaining, draw/loss lets you re-prep or if 0 lives ends
                    if self.lives == 0 {
                        self.status = CoreRunStatus::Eliminated;
                    } else {
                        self.gold = core_round_gold(CORE_MAX_ROUNDS) + self.pending_bonus_gold;
                        self.pending_bonus_gold = 0;
                        self.roll_shop(true);
                    }
                }
            }
        } else {
            self.round += 1;
            self.gold = core_round_gold(self.round) + self.pending_bonus_gold;
            self.pending_bonus_gold = 0;
            self.roll_shop(true);
        }

        let summary = RoundFightSummary {
            round: current_round,
            opponent_label,
            is_champion,
            shop_events,
            report,
            lives_after: self.lives,
            status_after: self.status,
        };
        self.last_fight = Some(summary.clone());
        Ok(summary)
    }

    /// Helper for tests & scripted walk: advances directly to `target_round` with matching gold & shop.
    pub fn jump_to_round(&mut self, target_round: u32) {
        self.round = target_round.clamp(1, CORE_MAX_ROUNDS);
        self.gold = core_round_gold(self.round);
        self.pending_bonus_gold = 0;
        self.roll_shop(false);
    }
}

// ---------------------------------------------------------------------------
// Seeded Blind Async Ghosts (R1–11) & Round 12 Today's Visible Champions
// ---------------------------------------------------------------------------

fn build_spec(
    catalog: &CoreCatalog,
    card_id: &str,
    graft_id: Option<&str>,
    golden: bool,
    bonus_pwr: i32,
    bonus_hp: i32,
    shop_auras: UnitAuras,
) -> CombatUnitSpec {
    let def = catalog
        .card(card_id)
        .unwrap_or_else(|| panic!("unknown card_id '{card_id}'"));
    let (mut pwr, mut hp) = def.stats(golden);
    pwr += bonus_pwr;
    hp += bonus_hp;
    let mut abilities = def.combat_abilities_for(golden);
    let mut graft_card_id = None;
    let mut graft_name = None;
    let mut secondary = def.secondary;
    if let Some(gid) = graft_id
        && let Some(gdef) = catalog.card(gid)
    {
        let (gp, gh) = gdef.stats(false);
        pwr += gp;
        hp += gh;
        abilities.extend(gdef.combat_abilities_for(false));
        graft_card_id = Some(gdef.id.clone());
        graft_name = Some(gdef.name.clone());
        secondary = Some(gdef.primary);
    }
    CombatUnitSpec {
        source_id: 0,
        card_id: def.id.clone(),
        name: def.name.clone(),
        graft_card_id,
        graft_name,
        primary: def.primary,
        secondary,
        golden,
        pwr,
        hp,
        auras: shop_auras,
        abilities,
        is_token: false,
        is_skeleton: false,
    }
}

/// Generates a deterministic blind async ghost lineup for Rounds 1–11.
pub fn generate_blind_ghost(
    catalog: &CoreCatalog,
    run_seed: u64,
    round: u32,
) -> Vec<CombatUnitSpec> {
    let r = round.clamp(1, CORE_MAX_ROUNDS - 1);
    let mut rng = SplitMix64::new(run_seed ^ (u64::from(r).wrapping_mul(0x517C_C1B7_2722_0A95)));
    let tier = core_shop_tier(r);
    let pool: Vec<&CoreCardDef> = catalog.shop_pool(tier);
    if pool.is_empty() {
        return Vec::new();
    }
    let unit_count = match r {
        1 => 1,
        2 => 2,
        3..=4 => 3,
        5..=7 => 4,
        _ => 5,
    };
    let graft_count = match r {
        1..=3 => 0,
        4..=6 => 1,
        7..=9 => 2,
        _ => 3,
    };
    let mut out = Vec::with_capacity(unit_count);
    for slot in 0..unit_count {
        let mut host = pool[rng.gen_range(pool.len())];
        // Avoid rolling a lone self-sacrificing Cultist on Round 1 (instant 0-turn forfeit).
        if unit_count == 1
            && host.id == "cultist"
            && let Some(alt) = pool.iter().find(|c| c.id != "cultist")
        {
            host = *alt;
        }
        let graft_id = if slot < graft_count {
            Some(pool[rng.gen_range(pool.len())].id.as_str())
        } else {
            None
        };
        let golden = r >= 9 && slot == 0;
        let scale = (r.saturating_sub(2) / 3) as i32;
        out.push(build_spec(
            catalog,
            &host.id,
            graft_id,
            golden,
            scale,
            scale,
            UnitAuras::ZERO,
        ));
    }
    out
}

/// 4 curated, distinct Today's Visible Champions inspectable from Round 1 and fought on Round 12.
pub fn seeded_champions(catalog: &CoreCatalog) -> Vec<ChampionLineup> {
    let thorns_2 = UnitAuras {
        shield: 0,
        thorns: 2,
        hex: 0,
    };
    let shield_2 = UnitAuras {
        shield: 2,
        thorns: 0,
        hex: 0,
    };
    vec![
        ChampionLineup {
            id: "sunforge_vanguard".into(),
            title: "Sunforge Vanguard".into(),
            tagline: "Shield-Break Riposte & Backline Artillery".into(),
            units: vec![
                build_spec(catalog, "vanguard", Some("knight"), false, 2, 3, shield_2),
                build_spec(catalog, "paladin", None, false, 2, 2, UnitAuras::ZERO),
                build_spec(catalog, "captain", Some("archer"), false, 1, 2, UnitAuras::ZERO),
                build_spec(catalog, "bannerman", None, false, 1, 2, UnitAuras::ZERO),
                build_spec(catalog, "berserker", None, false, 2, 2, UnitAuras::ZERO),
            ],
        },
        ChampionLineup {
            id: "briar_pack".into(),
            title: "Briar Pack Alpha".into(),
            tagline: "7-Slot Wolf Swarm & Thorns Counter-Wall".into(),
            units: vec![
                build_spec(catalog, "thornblade", Some("knight"), false, 2, 3, thorns_2),
                build_spec(catalog, "pack_leader", None, false, 2, 2, UnitAuras::ZERO),
                build_spec(catalog, "beastmaster", Some("dual_wielder"), false, 1, 2, UnitAuras::ZERO),
                build_spec(catalog, "druid", None, false, 2, 2, thorns_2),
                build_spec(catalog, "treant", None, false, 2, 3, UnitAuras::ZERO),
            ],
        },
        ChampionLineup {
            id: "ashen_coven".into(),
            title: "Ashen Coven".into(),
            tagline: "Lich Idea-Theft & Vengeance Skeleton Tide".into(),
            units: vec![
                build_spec(catalog, "plague_drake", None, false, 2, 3, UnitAuras::ZERO),
                build_spec(catalog, "doombringer", None, false, 2, 2, UnitAuras::ZERO),
                build_spec(catalog, "lich", Some("hexer"), false, 1, 2, UnitAuras::ZERO),
                build_spec(catalog, "necromancer", None, false, 1, 2, UnitAuras::ZERO),
                build_spec(catalog, "vampire", None, false, 2, 2, UnitAuras::ZERO),
            ],
        },
        ChampionLineup {
            id: "mirror_citadel".into(),
            title: "Mirror Citadel".into(),
            tagline: "Hex Lockdown, Copy Chains & Shield Drain".into(),
            units: vec![
                build_spec(catalog, "runeguard", None, false, 2, 3, shield_2),
                build_spec(catalog, "soulwarden", None, false, 2, 2, UnitAuras::ZERO),
                build_spec(catalog, "battle_mage", Some("archer"), false, 1, 2, UnitAuras::ZERO),
                build_spec(catalog, "apprentice", None, false, 2, 2, UnitAuras::ZERO),
                build_spec(catalog, "grovekeeper", None, false, 2, 2, thorns_2),
            ],
        },
    ]
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_combat::MAX_COMBAT_TURNS;

    #[test]
    fn economy_curves_tier_unlocks_and_shop_sizes_match_spec() {
        assert_eq!(core_round_gold(1), 4);
        assert_eq!(core_round_gold(2), 5);
        assert_eq!(core_round_gold(6), 9);
        assert_eq!(core_round_gold(7), 10);
        assert_eq!(core_round_gold(12), 10);

        assert_eq!(core_shop_tier(1), 1);
        assert_eq!(core_shop_tier(2), 1);
        assert_eq!(core_shop_tier(3), 2);
        assert_eq!(core_shop_tier(5), 2);
        assert_eq!(core_shop_tier(6), 3);
        assert_eq!(core_shop_tier(8), 3);
        assert_eq!(core_shop_tier(9), 4);
        assert_eq!(core_shop_tier(12), 4);

        assert_eq!(core_shop_slot_count(1), 3);
        assert_eq!(core_shop_slot_count(3), 4);
        assert_eq!(core_shop_slot_count(6), 5);
        assert_eq!(core_shop_slot_count(9), 5);
    }

    #[test]
    fn blind_ghosts_hidden_r1_to_r11_while_todays_champion_always_inspectable() {
        let mut run = CoreRunState::new(0x1234_5678);
        assert_eq!(run.todays_champion().units.len(), 5);
        for r in 1..=11 {
            run.jump_to_round(r);
            assert!(
                run.preview_next_opponent().is_none(),
                "R{r} blind ghost must never be revealed before Fight"
            );
        }
        run.jump_to_round(12);
        assert!(run.preview_next_opponent().is_some());
    }

    #[test]
    fn universal_grafting_free_ungraft_and_shop_buff_ownership() {
        let mut run = CoreRunState::new(0xCAFE_BABE);
        // Place Knight (Slot 0) and Squire (Slot 1), plus Archer in Hand
        let mut knight = run.alloc_unit("knight", false);
        knight.shop_auras.add(UnitAuraKind::Shield, 1);
        let squire = run.alloc_unit("squire", false);
        let mut archer = run.alloc_unit("archer", false);
        archer.bonus_pwr = 1;
        archer.shop_auras.add(UnitAuraKind::Thorns, 1);

        run.board.push(knight);
        run.board.push(squire);
        run.hand.push(archer);

        // Graft Archer onto Knight (0g, curated pair -> Dormant Vanguard crest!)
        let gold_before = run.gold;
        let crest = run.graft_from_hand(0, 0).expect("graft succeeds");
        assert_eq!(run.gold, gold_before);
        assert_eq!(
            crest,
            FusionCrest::Dormant {
                fusion_id: "vanguard".into()
            }
        );
        // Summed stats: Knight (2/3) + Archer (3/2 with +1 bonus) = 5/5
        assert_eq!(run.board[0].total_stats(&run.catalog), (5, 5));

        // End of shop: Squire gives ally ahead (Knight+Archer) +1/+2 permanently -> stays on Host A!
        let events = run.resolve_end_of_shop();
        assert!(!events.is_empty());
        assert_eq!(run.board[0].total_stats(&run.catalog), (6, 7));

        // Simulate 1 battle together, then Ungraft -> resets 1-battle Fusion charge, preserves
        // Host A's shop buff (+1/+2) and Graft B's remembered stats (+1 PWR) and Thorns aura!
        run.board[0].graft_battles_together = 1;
        assert!(matches!(run.fusion_crest(0), FusionCrest::Ready { .. }));

        run.ungraft_board(0).expect("free ungraft succeeds");
        assert_eq!(run.gold, gold_before);
        assert!(!run.board[0].is_grafted());
        assert_eq!(run.board[0].graft_battles_together, 0);
        // Host A (Knight 2/3 + Squire +1/+2 = 3/5) kept its Shield x1
        assert_eq!(run.board[0].own_stats(&run.catalog), (3, 5));
        assert_eq!(run.board[0].shop_auras.shield, 1);
        // Graft B (Archer 2/2 + remembered +1/0 = 3/2) kept its Thorns x1
        let returned_archer = &run.hand[0];
        assert_eq!(returned_archer.card_id, "archer");
        assert_eq!(returned_archer.own_stats(&run.catalog), (3, 2));
        assert_eq!(returned_archer.shop_auras.thorns, 1);

        // Re-grafting starts dormant again (charge reset on ungraft)
        let crest2 = run.graft_from_hand(0, 0).expect("re-graft");
        assert!(matches!(crest2, FusionCrest::Dormant { .. }));

        // Selling a grafted card directly pays 2g
        let sold = run.sell_board(0).expect("sell grafted");
        assert_eq!(sold, CORE_SELL_GRAFTED_VALUE);
    }

    #[test]
    fn grafted_cards_never_auto_pull_into_triples_and_golden_triple_triggers_discover() {
        let mut run = CoreRunState::new(0xBEEF_0001);
        let k1 = run.alloc_unit("knight", false);
        let k2 = run.alloc_unit("knight", false);
        let k3 = run.alloc_unit("knight", false);
        let archer = run.alloc_unit("archer", false);

        run.board.push(archer);
        run.hand.push(k1);
        // Graft k1 onto Archer
        run.graft_from_hand(0, 0).unwrap();

        // Add k2 and k3 ungrafted -> must NOT auto-pull grafted k1 into a Triple!
        run.hand.push(k2);
        run.hand.push(k3);
        run.resolve_golden_triples();
        assert!(run.pending_discovers.is_empty());
        assert_eq!(run.hand.len(), 2);

        // Ungraft k1 back to Hand -> NOW 3 ungrafted Knights exist -> Golden Triple + Tier II Discover!
        run.ungraft_board(0).unwrap();
        assert_eq!(run.hand.len(), 1);
        assert!(run.hand[0].golden);
        assert_eq!(run.hand[0].own_stats(&run.catalog), (4, 6));
        assert!(!run.hand[0].is_grafted(), "Golden unit keeps 1 Graft slot open");
        assert_eq!(run.pending_discovers.len(), 1);
        assert_eq!(run.pending_discovers[0].target_tier, 2);
        assert_eq!(run.pending_discovers[0].options.len(), 3);

        // Pick Discover card -> lands in Hand
        run.pick_discover(0).unwrap();
        assert!(run.pending_discovers.is_empty());
        assert_eq!(run.hand.len(), 2);
    }

    #[test]
    fn level2_true_fusion_charges_after_1_battle_inherits_stats_golden_and_fresh_graft_slot() {
        let mut run = CoreRunState::new(0xF00D_1234);
        let mut golden_knight = run.alloc_unit("knight", false);
        golden_knight.golden = true; // 4/6
        golden_knight.shop_auras.add(UnitAuraKind::Thorns, 2);
        let archer = run.alloc_unit("archer", false); // 2/2

        run.board.push(golden_knight);
        run.hand.push(archer);
        let crest = run.graft_from_hand(0, 0).unwrap();
        assert_eq!(
            crest,
            FusionCrest::Dormant {
                fusion_id: "vanguard".into()
            }
        );
        // Cannot evolve before 1 battle together
        assert_eq!(run.evolve_true_fusion(0), Err(CoreRunError::FusionNotReady));

        // Fight 1 round -> crest lights up!
        let _summary = run.fight_round().unwrap();
        assert_eq!(
            run.fusion_crest(0),
            FusionCrest::Ready {
                fusion_id: "vanguard".into()
            }
        );

        // Evolve -> Golden True Fusion (since >=1 parent was Golden), inherits max(10/12, 6/8) + 2/+2 = 12/14,
        // keeps Host A's Thorns x2, grants same-tier (T2) Discover Pick, and opens 1 fresh Graft slot!
        let fid = run.evolve_true_fusion(0).unwrap();
        assert_eq!(fid, "vanguard");
        let v = &run.board[0];
        assert!(v.is_true_fusion);
        assert!(v.golden);
        assert!(!v.is_grafted());
        assert_eq!(v.shop_auras.thorns, 2);
        // Golden Vanguard base is 10/12; grafted was 6/8 -> max(10/12, 6/8) + 2/+2 = 12/14
        assert_eq!(v.own_stats(&run.catalog), (12, 14));
        assert_eq!(run.pending_discovers.len(), 1);
        assert_eq!(run.pending_discovers[0].target_tier, 2);

        // Pick Discover card, then graft it onto the fresh Graft slot on the True Fusion!
        run.pick_discover(0).unwrap();
        run.graft_from_hand(0, 0)
            .expect("True Fusion opens 1 fresh Graft slot");
        assert!(run.board[0].is_grafted());
    }

    #[test]
    fn freeze_preserves_shop_slot_and_cultist_adds_next_shop_bonus_gold() {
        let mut run = CoreRunState::new(0xABCD_0099);
        let frozen_card = run.shop[0].as_ref().unwrap().card_id.clone();
        run.toggle_freeze(0).unwrap();

        let cultist = run.alloc_unit("cultist", false);
        let knight = run.alloc_unit("knight", false);
        run.board.push(knight);
        run.board.push(cultist);

        let summary = run.fight_round().unwrap();
        assert_eq!(summary.round, 1);
        assert_eq!(run.round, 2);
        // R2 base gold (5g) + Cultist bonus (+1g) = 6g
        assert_eq!(run.gold, 6);
        // Frozen shop slot 0 preserved across round advance (and unfreezes)
        assert_eq!(run.shop[0].as_ref().unwrap().card_id, frozen_card);
        assert!(!run.shop[0].as_ref().unwrap().frozen);
    }

    #[test]
    fn all_shop_phase_engines_and_golden_forms_plus_graft_ungraft_persistence() {
        // 1. Squire (+1/+2 ahead) & Golden Squire (+2/+4 ahead) on Grafted host survive Ungraft
        let mut run = CoreRunState::new(0x1001);
        let host = run.alloc_unit("knight", false); // 2/3
        let graft = run.alloc_unit("archer", false); // 2/2
        let mut gsquire = run.alloc_unit("squire", false);
        gsquire.golden = true;
        run.board.push(host);
        run.board.push(gsquire);
        run.hand.push(graft);
        run.graft_from_hand(0, 0).unwrap();
        run.resolve_end_of_shop();
        assert_eq!(run.board[0].total_stats(&run.catalog), (6, 9));
        run.ungraft_board(0).unwrap();
        assert_eq!(run.board[0].own_stats(&run.catalog), (4, 7), "Host A keeps Golden Squire's +2/+4");
        assert_eq!(run.hand[0].own_stats(&run.catalog), (2, 2), "Graft B stays at its own 2/2");

        // 2. Druid (+1 Thorns to me & ahead) & Golden Druid (+2 Thorns)
        let mut run = CoreRunState::new(0x1002);
        let front = run.alloc_unit("knight", false);
        let mut gdruid = run.alloc_unit("druid", false);
        gdruid.golden = true;
        run.board.push(front);
        run.board.push(gdruid);
        run.resolve_end_of_shop();
        assert_eq!(run.board[0].shop_auras.thorns, 2);
        assert_eq!(run.board[1].shop_auras.thorns, 2);

        // 3. Enchanter: fallback Shield x1 when me+adjacent have no auras; recharges +1 when any
        //    adjacent has an aura (INCLUDING an aura living on a Graft partner!), no fallback!
        let mut run = CoreRunState::new(0x1003);
        let enchanter = run.alloc_unit("enchanter", false);
        let knight = run.alloc_unit("knight", false);
        run.board.push(knight);
        run.board.push(enchanter);
        run.resolve_end_of_shop();
        assert_eq!(run.board[1].shop_auras.shield, 1, "fallback Shield x1 when no auras exist");
        // Next shop: Enchanter now has Shield x1 -> recharges own Shield (+1 -> 2)!
        run.resolve_end_of_shop();
        assert_eq!(run.board[1].shop_auras.shield, 2);

        // Enchanter beside a Grafted unit whose ONLY aura is on Graft B -> must recharge onto Host A!
        let mut run = CoreRunState::new(0x1004);
        let host = run.alloc_unit("knight", false);
        let mut graft = run.alloc_unit("archer", false);
        graft.shop_auras.add(UnitAuraKind::Thorns, 1);
        let mut genchanter = run.alloc_unit("enchanter", false);
        genchanter.golden = true; // +2 charges
        run.board.push(host);
        run.board.push(genchanter);
        run.hand.push(graft);
        run.graft_from_hand(0, 0).unwrap();
        run.resolve_end_of_shop();
        assert_eq!(
            run.board[0].total_shop_auras().thorns,
            3,
            "Golden Enchanter adds +2 Thorns to grafted ally carrying Thorns on Graft B"
        );
        assert_eq!(run.board[0].shop_auras.thorns, 2, "new charges land permanently on Host A");
        assert_eq!(run.board[1].shop_auras.shield, 0, "no fallback Shield when recharge happened");
        run.ungraft_board(0).unwrap();
        assert_eq!(run.board[0].shop_auras.thorns, 2, "Host A keeps +2 Thorns after Ungraft");
        assert_eq!(run.hand[0].shop_auras.thorns, 1, "Graft B remembers its 1 Thorns");

        // 4. Treant (+1/+1 all allies, +2/+2 Grafted) & Golden Treant (+2/+2 all, +4/+4 Grafted)
        let mut run = CoreRunState::new(0x1005);
        let solo = run.alloc_unit("knight", false); // 2/3
        let host = run.alloc_unit("archer", false); // 2/2
        let graft = run.alloc_unit("hexer", false); // 2/3 (no shop ability -> isolates Treant!)
        let treant = run.alloc_unit("treant", false); // 3/7
        run.board.push(solo);
        run.board.push(host);
        run.board.push(treant);
        run.hand.push(graft);
        run.graft_from_hand(0, 1).unwrap();
        run.resolve_end_of_shop();
        assert_eq!(run.board[0].own_stats(&run.catalog), (3, 4), "ungrafted Knight +1/+1");
        assert_eq!(run.board[1].total_stats(&run.catalog), (6, 7), "grafted Archer+Hexer +2/+2");
        assert_eq!(run.board[2].own_stats(&run.catalog), (4, 8), "ungrafted Treant +1/+1");
        run.ungraft_board(1).unwrap();
        assert_eq!(run.board[1].own_stats(&run.catalog), (4, 4), "Host A keeps Treant's +2/+2");
        assert_eq!(run.hand[0].own_stats(&run.catalog), (2, 3), "Graft B unchanged");

        // 5. Thornblade (True Fusion: +1/+2 & Thorns x2 to me & ahead; Golden: +2/+4 & Thorns x4)
        let mut run = CoreRunState::new(0x1006);
        let front = run.alloc_unit("knight", false);
        let mut gtb = run.alloc_unit("thornblade", true);
        gtb.golden = true;
        run.board.push(front);
        run.board.push(gtb);
        run.resolve_end_of_shop();
        assert_eq!(run.board[0].own_stats(&run.catalog), (4, 7));
        assert_eq!(run.board[0].shop_auras.thorns, 4);
        assert_eq!(run.board[1].own_stats(&run.catalog), (10, 18));
        assert_eq!(run.board[1].shop_auras.thorns, 4);

        // 6. Grovekeeper (True Fusion: +2 charges to all board auras & +2/+2 to every ally with an Aura)
        let mut run = CoreRunState::new(0x1007);
        let mut aura_ally = run.alloc_unit("knight", false); // 2/3
        aura_ally.shop_auras.add(UnitAuraKind::Shield, 1);
        let plain_ally = run.alloc_unit("archer", false); // 2/2, no auras
        let grafted_host = run.alloc_unit("hexer", false); // 2/3
        let mut grafted_part = run.alloc_unit("dual_wielder", false); // 2/2, carries Thorns x1
        grafted_part.shop_auras.add(UnitAuraKind::Thorns, 1);
        let mut ggrove = run.alloc_unit("grovekeeper", true); // Golden: +4 charges, +4/+4
        ggrove.golden = true;
        run.board.push(aura_ally);
        run.board.push(plain_ally);
        run.board.push(grafted_host);
        run.board.push(ggrove);
        run.hand.push(grafted_part);
        run.graft_from_hand(0, 2).unwrap();
        run.resolve_end_of_shop();
        assert_eq!(run.board[0].shop_auras.shield, 5);
        assert_eq!(run.board[0].own_stats(&run.catalog), (6, 7));
        assert_eq!(run.board[1].own_stats(&run.catalog), (2, 2), "aura-less ally untouched");
        assert_eq!(run.board[2].total_shop_auras().thorns, 5);
        assert_eq!(run.board[2].bonus_pwr, 4);
        assert_eq!(run.board[2].bonus_hp, 4);
    }

    #[test]
    fn all_10_curated_true_fusions_evolve_inherit_golden_and_open_fresh_graft_slot() {
        let pairs = [
            ("knight", "archer", "vanguard", 2u8),
            ("squire", "druid", "thornblade", 2u8),
            ("dragon_egg", "cultist", "plague_drake", 2u8),
            ("mimic", "necromancer", "lich", 3u8),
            ("beastmaster", "dual_wielder", "pack_leader", 3u8),
            ("captain", "hexer", "runeguard", 3u8),
            ("bannerman", "apprentice", "battle_mage", 3u8),
            ("paladin", "vampire", "soulwarden", 4u8),
            ("berserker", "reaper", "doombringer", 4u8),
            ("enchanter", "treant", "grovekeeper", 4u8),
        ];

        for (idx, &(pa, pb, fid, tier)) in pairs.iter().enumerate() {
            // Test both non-golden and Golden (with parent B golden on odd indices, A on even)
            for make_golden in [false, true] {
                let mut run = CoreRunState::new(0x5000 + idx as u64 * 17 + u64::from(make_golden));
                let mut u_a = run.alloc_unit(pa, false);
                let mut u_b = run.alloc_unit(pb, false);
                u_a.shop_auras.add(UnitAuraKind::Shield, 1);
                u_a.bonus_pwr = 1;
                if make_golden {
                    if idx % 2 == 0 {
                        u_a.golden = true;
                    } else {
                        u_b.golden = true;
                    }
                }
                run.board.push(u_a);
                run.hand.push(u_b);

                let crest = run.graft_from_hand(0, 0).expect("graft resonant pair");
                assert_eq!(
                    crest,
                    FusionCrest::Dormant {
                        fusion_id: fid.to_string()
                    }
                );
                let grafted_stats = run.board[0].total_stats(&run.catalog);
                // Charge 1 battle together
                run.board[0].graft_battles_together = 1;
                assert_eq!(
                    run.fusion_crest(0),
                    FusionCrest::Ready {
                        fusion_id: fid.to_string()
                    }
                );

                let evolved_id = run.evolve_true_fusion(0).expect("evolve true fusion");
                assert_eq!(evolved_id, fid);
                let fdef = run.catalog.card(fid).unwrap().clone();
                let fbase = fdef.stats(make_golden);
                let expected = (fbase.0.max(grafted_stats.0) + 2, fbase.1.max(grafted_stats.1) + 2);

                let fused = &run.board[0];
                assert!(fused.is_true_fusion);
                assert_eq!(fused.golden, make_golden);
                assert!(!fused.is_grafted(), "True Fusion opens 1 fresh Graft slot");
                assert_eq!(fused.shop_auras.shield, 1, "keeps Host A's permanent shop auras");
                assert_eq!(fused.own_stats(&run.catalog), expected);

                // Same-tier Discover queued (clamped to max base tier 3 for T4 fusions)
                assert_eq!(run.pending_discovers.len(), 1);
                assert_eq!(run.pending_discovers[0].target_tier, tier.min(3));
                run.pick_discover(0).unwrap();

                // Verify fresh Graft slot accepts a new partner!
                run.graft_from_hand(0, 0)
                    .expect("fresh Graft slot on True Fusion accepts graft");
                assert!(run.board[0].is_grafted());
            }
        }
    }

    #[test]
    fn vampire_permanent_hp_on_kill_persists_in_run_and_survives_ungraft() {
        let mut run = CoreRunState::new(0x7777);
        let host = run.alloc_unit("knight", false); // 2/3
        let vamp = run.alloc_unit("vampire", false); // 3/5 -> combined 5/8 vs R1 ghost (guaranteed kill!)
        run.board.push(host);
        run.hand.push(vamp);
        run.graft_from_hand(0, 0).unwrap();

        let summary = run.fight_round().unwrap();
        assert_eq!(summary.report.outcome, CombatOutcome::Victory);
        assert!(
            !summary.report.permanent_hp_gains.is_empty(),
            "grafted Knight+Vampire must record permanent HP gain on kill"
        );
        let gained: i32 = summary
            .report
            .permanent_hp_gains
            .iter()
            .map(|(_, _, h)| *h)
            .sum();
        assert!(gained >= 1);
        assert_eq!(run.board[0].bonus_hp, gained);

        // Free Ungraft keeps the permanent Vampire HP gain on Host A!
        run.ungraft_board(0).unwrap();
        assert_eq!(run.board[0].bonus_hp, gained);
        assert_eq!(run.hand[0].bonus_hp, 0);
    }

    #[test]
    fn round_1_to_11_ghosts_and_round_12_champions_use_reauthored_roster_and_resolve_cleanly() {
        use std::collections::HashSet;

        let cat = CoreCatalog::starter();

        // Check blind ghosts across Rounds 1..=11 and multiple seeds
        for seed in [1u64, 42, 0xDEAD_BEEF, 0xCAFE_1234] {
            for round in 1..=11 {
                let ghost = generate_blind_ghost(&cat, seed, round);
                assert!(!ghost.is_empty() && ghost.len() <= CORE_BOARD_SLOTS);
                let max_tier = core_shop_tier(round).min(cat.max_base_tier());
                for unit in &ghost {
                    let def = cat
                        .card(&unit.card_id)
                        .unwrap_or_else(|| panic!("ghost uses unknown card {}", unit.card_id));
                    assert!(!def.is_fusion);
                    assert!(def.tier <= max_tier, "R{round} ghost used T{} card {}", def.tier, def.id);
                    if let Some(gid) = &unit.graft_card_id {
                        let gdef = cat
                            .card(gid)
                            .unwrap_or_else(|| panic!("ghost uses unknown graft {gid}"));
                        assert!(gdef.tier <= max_tier);
                    }
                }
                if round == 1 {
                    assert_ne!(
                        ghost[0].card_id, "cultist",
                        "R1 single-unit ghost must not be a lone self-sacrificing Cultist"
                    );
                }
                // Deterministic combat resolution against a Knight
                let knight = CoreUnit::new(1, "knight", false).to_combat_spec(&cat);
                let rep = fight_queue_clash(&[knight], &ghost);
                assert!(rep.turns <= MAX_COMBAT_TURNS);
            }
        }

        // Check all 4 Round 12 Champions use valid re-authored cards and cover all 10 True Fusions
        let champs = seeded_champions(&cat);
        assert_eq!(champs.len(), 4);
        let mut seen_fusions = HashSet::new();
        for champ in &champs {
            assert_eq!(champ.units.len(), 5, "Champion {} must have 5 units", champ.id);
            for u in &champ.units {
                let def = cat
                    .card(&u.card_id)
                    .unwrap_or_else(|| panic!("Champion {} has unknown card {}", champ.id, u.card_id));
                if def.is_fusion {
                    seen_fusions.insert(def.id.clone());
                }
                if let Some(gid) = &u.graft_card_id {
                    assert!(cat.card(gid).is_some());
                }
            }
            // Champion vs Champion mirror resolves cleanly!
            let rep = fight_queue_clash(&champ.units, &champ.units);
            assert!(rep.turns > 0 && rep.turns <= MAX_COMBAT_TURNS);
        }
        assert_eq!(
            seen_fusions.len(),
            10,
            "all 10 curated True Fusions should be showcased across Today's Champions"
        );
    }
}
