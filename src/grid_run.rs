//! Complete 8-Round 3×3 Flip-Reveal Chain Grid Run & Economy Engine (`makscee/games#50` §3).
//!
//! Implements:
//! - 8-round run structure (`R1–R7` blind same-round ghosts always advancing; `R8` Champion with
//!   hard max `3` total attempts, bounded by remaining Lives and at most `1` Draw replay)
//! - Gold allowances (`R1: 6g`, `R2: 7g`, `R3: 8g`, `R4: 9g`, `R5–R8: 10g`, `R8` retry: `6g`),
//!   carryover (`max 3g`), loss catch-up (`+1g`), and shared `+3g/visit` Shop-card bonus gold cap
//! - Finite bag (`9` T1, `7` T2, `6` T3) with SplitMix64 tier odds, offer reservation, free Freeze,
//!   and strict `bag_copies` vs `synthetic` provenance (`Apprentice`, `Soul Crucible`, `sell`)
//! - Start-of-Shop pass in slot order `0 → 8` over initial Grid identities (never Bench)
//! - Manual `Lv.2` stacking (`0` extra combat stats), instant 3-copy `Golden` collapse with exact
//!   slot priority, and the 4-copy `Lv.2 Apprentice` → `Lv.2` above collapse invariant
//! - Battle-is-a-copy execution via [`crate::grid_combat::simulate`]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::grid_cards::{
    Condition, GridCatalog, GridTier, Primitive, Scalar, SlotTarget, Target, Trigger,
};
use crate::grid_combat::{
    BattleOutcome, BattleTrace, GRID_SLOTS, GridBoardInput, GridSlotInput, neighbors, simulate,
};

pub const BENCH_SLOTS: usize = 2;
pub const SHOP_SLOTS_R1_R2: usize = 4;
pub const SHOP_SLOTS_R3_PLUS: usize = 5;
pub const BUY_COST: i32 = 3;
pub const REROLL_COST: i32 = 1;
pub const SELL_PER_COPY: i32 = 2;
pub const MAX_GOLD_CARRYOVER: i32 = 3;
pub const SHOP_BONUS_GOLD_CAP: i32 = 3;
pub const START_LIVES: i32 = 3;
pub const MAX_ROUNDS: u32 = 8;
pub const R8_RETRY_STIPEND: i32 = 6;
pub const R8_MAX_ATTEMPTS: u32 = 3;
pub const R8_MAX_DRAW_REPLAYS: u32 = 1;

pub const BAG_COPIES_T1: u32 = 9;
pub const BAG_COPIES_T2: u32 = 7;
pub const BAG_COPIES_T3: u32 = 6;

pub const fn initial_bag_copies(tier: GridTier) -> u32 {
    match tier {
        GridTier::I => BAG_COPIES_T1,
        GridTier::II => BAG_COPIES_T2,
        GridTier::III => BAG_COPIES_T3,
        GridTier::IV => 5,
    }
}

pub const fn base_allowance(round: u32) -> i32 {
    match round {
        1 => 6,
        2 => 7,
        3 => 8,
        4 => 9,
        _ => 10,
    }
}

pub const fn shop_slot_count(round: u32) -> usize {
    if round <= 2 {
        SHOP_SLOTS_R1_R2
    } else {
        SHOP_SLOTS_R3_PLUS
    }
}

pub const fn unlocked_shop_tier(round: u32) -> GridTier {
    match round {
        0..=2 => GridTier::I,
        3..=5 => GridTier::II,
        _ => GridTier::III,
    }
}

/// Tier roll percentages `(t1, t2, t3)` summing to 100 (`makscee/games#50` §3).
pub const fn tier_odds(round: u32) -> (u32, u32, u32) {
    match round {
        0..=2 => (100, 0, 0),
        3..=5 => (40, 60, 0),
        _ => (20, 35, 45),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RunStatus {
    InProgress,
    ChampionVictory,
    RunDefeat,
    FailedClear,
}

/// A card owned on the player's 3×3 Grid or 2-slot Reserve Bench.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedCard {
    pub card_id: String,
    /// `1` = Lv.1, `2` = Lv.2 (pure investment, 0 extra combat stats), `3` = Golden.
    pub copies: u8,
    /// Number of copies drawn from the finite bag (`synthetic` copies contribute `0`).
    pub bag_copies: u8,
    /// Persistent next-battle Ward (e.g., from Golden `Tax Shrine`).
    pub next_battle_ward: bool,
}

impl OwnedCard {
    pub fn new(card_id: impl Into<String>) -> Self {
        Self {
            card_id: card_id.into(),
            copies: 1,
            bag_copies: 1,
            next_battle_ward: false,
        }
    }

    pub fn synthetic(card_id: impl Into<String>, copies: u8) -> Self {
        Self {
            card_id: card_id.into(),
            copies,
            bag_copies: 0,
            next_battle_ward: false,
        }
    }

    pub const fn is_golden(&self) -> bool {
        self.copies >= 3
    }

    pub const fn level_label(&self) -> &'static str {
        match self.copies {
            0 | 1 => "◆",
            2 => "◆◆",
            _ => "★ GOLDEN",
        }
    }

    pub const fn sell_value(&self) -> i32 {
        let c = if self.copies > 3 { 3 } else { self.copies };
        (c as i32) * SELL_PER_COPY
    }
}

/// Location of an owned card on the player's board or bench.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OwnedSlot {
    Grid(usize),
    Bench(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopOffer {
    pub card_id: String,
    pub frozen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    InvalidSlot,
    EmptyOffer,
    InsufficientGold { need: i32, have: i32 },
    SlotOccupied,
    EmptySlot,
    CannotStackDifferentCard,
    AlreadyGolden,
    UnknownCard(String),
    RunEnded(RunStatus),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::InvalidSlot => write!(f, "invalid slot index"),
            RunError::EmptyOffer => write!(f, "shop offer slot is empty"),
            RunError::InsufficientGold { need, have } => {
                write!(f, "insufficient gold (need {need}g, have {have}g)")
            }
            RunError::SlotOccupied => write!(f, "target slot is already occupied"),
            RunError::EmptySlot => write!(f, "source slot is empty"),
            RunError::CannotStackDifferentCard => write!(f, "cannot stack different cards"),
            RunError::AlreadyGolden => write!(f, "Golden cards cannot stack further"),
            RunError::UnknownCard(id) => write!(f, "unknown card '{id}'"),
            RunError::RunEnded(st) => write!(f, "run already ended ({st:?})"),
        }
    }
}

impl std::error::Error for RunError {}

/// Complete 8-round 3×3 Flip-Reveal Chain Grid run state.
#[derive(Debug, Clone)]
pub struct GridRunState {
    pub seed: u64,
    pub final_round: u32,
    pub tier_four: Option<u32>,
    pub catalog: GridCatalog,
    pub round: u32,
    pub lives: i32,
    pub gold: i32,
    pub status: RunStatus,
    pub r8_attempts: u32,
    pub r8_draws: u32,
    pub shop_bonus_gold_earned: i32,
    pub rng_state: u64,
    /// Remaining copies in the finite shop bag (`9` T1, `7` T2, `6` T3; excludes tokens).
    pub bag: BTreeMap<String, u32>,
    pub grid: [Option<OwnedCard>; GRID_SLOTS],
    pub bench: [Option<OwnedCard>; BENCH_SLOTS],
    pub shop: Vec<Option<ShopOffer>>,
    pub shop_log: Vec<String>,
    pub last_battle: Option<BattleTrace>,
}

impl GridRunState {
    pub fn new(catalog: GridCatalog, seed: u64) -> Self {
        let mut bag = BTreeMap::new();
        for card in catalog.shop_cards() {
            bag.insert(card.id.clone(), initial_bag_copies(card.tier));
        }
        let mut run = Self {
            seed,
            final_round: MAX_ROUNDS,
            tier_four: None,
            catalog,
            round: 1,
            lives: START_LIVES,
            gold: base_allowance(1),
            status: RunStatus::InProgress,
            r8_attempts: 0,
            r8_draws: 0,
            shop_bonus_gold_earned: 0,
            rng_state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
            bag,
            grid: Default::default(),
            bench: Default::default(),
            shop: vec![None; SHOP_SLOTS_R1_R2],
            shop_log: Vec::new(),
            last_battle: None,
        };
        run.roll_shop();
        run
    }

    /// Deterministic SplitMix64 step (zero power-of-two modulo bias).
    fn next_u64(&mut self) -> u64 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns remaining copies of `card_id` currently in the finite bag.
    pub fn max_tier(&self) -> GridTier {
        if self.tier_four.is_some_and(|r| self.round >= r) {
            GridTier::IV
        } else {
            unlocked_shop_tier(self.round)
        }
    }

    /// Validate both halves before committing an occupied-slot purchase.
    pub fn buy_or_replace(
        &mut self,
        index: usize,
        target: OwnedSlot,
    ) -> Result<OwnedSlot, RunError> {
        if self.replacement(index, target).is_none() {
            return self.buy_to_slot(index, target);
        }
        let mut next = self.clone();
        next.sell(target)?;
        let dest = next.buy_to_slot(index, target)?;
        *self = next;
        Ok(dest)
    }

    pub fn replacement(&self, index: usize, target: OwnedSlot) -> Option<&OwnedCard> {
        let offer = self.shop.get(index)?.as_ref()?;
        self.get_owned(target)
            .filter(|old| old.card_id != offer.card_id)
    }

    pub fn bag_count(&self, card_id: &str) -> u32 {
        self.bag.get(card_id).copied().unwrap_or(0)
    }

    fn return_to_bag(&mut self, card_id: &str, copies: u32) {
        if copies == 0 {
            return;
        }
        if let Some(stock) = self.bag.get_mut(card_id) {
            *stock = stock.saturating_add(copies);
        }
    }

    fn draw_specific_from_bag(&mut self, card_id: &str) -> bool {
        if let Some(stock) = self.bag.get_mut(card_id)
            && *stock > 0
        {
            *stock -= 1;
            return true;
        }
        false
    }

    /// Draws one card from the finite bag respecting current round tier odds.
    fn draw_from_bag_for_round(&mut self, featured: bool) -> Option<String> {
        let (p1, p2, p3) = if self.max_tier() == GridTier::IV {
            (12, 23, 35)
        } else {
            tier_odds(self.round)
        };
        let roll = (self.next_u64() % 100) as u32;
        let preferred_tier = if featured {
            GridTier::IV
        } else if roll < p1 {
            GridTier::I
        } else if roll < p1 + p2 {
            GridTier::II
        } else if roll < p1 + p2 + p3 {
            GridTier::III
        } else {
            GridTier::IV
        };

        let max_tier = self.max_tier();
        let candidate_tiers = match preferred_tier {
            GridTier::I => [GridTier::I, GridTier::II, GridTier::III, GridTier::IV],
            GridTier::II => [GridTier::II, GridTier::I, GridTier::III, GridTier::IV],
            GridTier::III => [GridTier::III, GridTier::II, GridTier::I, GridTier::IV],
            GridTier::IV => [GridTier::IV, GridTier::III, GridTier::II, GridTier::I],
        };

        for tier in candidate_tiers {
            if tier > max_tier {
                continue;
            }
            let mut total_weight: u32 = 0;
            let mut choices: Vec<(String, u32)> = Vec::new();
            for card in self.catalog.shop_cards() {
                if card.tier == tier
                    && !(featured
                        && tier == GridTier::IV
                        && self.shop.iter().flatten().any(|o| o.card_id == card.id))
                {
                    let count = self.bag_count(&card.id);
                    if count > 0 {
                        total_weight += count;
                        choices.push((card.id.clone(), count));
                    }
                }
            }
            if total_weight == 0 {
                continue;
            }
            let mut pick = (self.next_u64() % u64::from(total_weight)) as u32;
            let mut chosen_id: Option<String> = None;
            for (id, weight) in choices {
                if pick < weight {
                    chosen_id = Some(id);
                    break;
                }
                pick -= weight;
            }
            if let Some(id) = chosen_id {
                self.draw_specific_from_bag(&id);
                return Some(id);
            }
        }
        None
    }

    /// Rolls non-frozen shop slots from the finite bag using current round tier odds.
    /// Unbought non-frozen offers are returned to the bag before drawing fresh offers;
    /// frozen offers stay locked and carry across Shop visits.
    pub fn roll_shop(&mut self) {
        self.deal_shop(true);
    }

    fn deal_shop(&mut self, fresh: bool) {
        let target_len = shop_slot_count(self.round);
        // Return unbought non-frozen offers to the bag first.
        let prev_shop = std::mem::take(&mut self.shop);
        let mut kept_frozen: Vec<Option<ShopOffer>> = vec![None; target_len];
        for (i, slot) in prev_shop.into_iter().enumerate() {
            if let Some(offer) = slot {
                if offer.frozen && i < target_len {
                    kept_frozen[i] = Some(offer);
                } else {
                    self.return_to_bag(&offer.card_id, 1);
                }
            }
        }
        self.shop = kept_frozen;

        for i in 0..target_len {
            if self.shop[i].is_some() {
                continue;
            }
            // Reserve the last available offer for a missing Tier IV. At
            // unlock, give a choice of two distinct capstones. Respect freezes.
            let feature = fresh && self.max_tier() == GridTier::IV && {
                let wanted = if self.tier_four == Some(self.round) {
                    2
                } else {
                    1
                };
                let seen = self
                    .shop
                    .iter()
                    .flatten()
                    .filter(|o| {
                        self.catalog
                            .card(&o.card_id)
                            .is_some_and(|c| c.tier == GridTier::IV)
                    })
                    .map(|o| &o.card_id)
                    .collect::<std::collections::BTreeSet<_>>();
                seen.len() + self.shop[i..].iter().filter(|x| x.is_none()).count() <= wanted
            };
            if let Some(card_id) = self.draw_from_bag_for_round(feature) {
                self.shop[i] = Some(ShopOffer {
                    card_id,
                    frozen: false,
                });
            }
        }
    }

    /// Backward-compatible alias used by earlier Slice 1 callers.
    pub fn roll_shop_walk_pool(&mut self) {
        self.roll_shop();
    }

    /// Pays `1g` to return all current shop offers to the bag and roll a fresh shop.
    pub fn reroll_shop(&mut self) -> Result<(), RunError> {
        if self.status != RunStatus::InProgress {
            return Err(RunError::RunEnded(self.status));
        }
        if self.gold < REROLL_COST {
            return Err(RunError::InsufficientGold {
                need: REROLL_COST,
                have: self.gold,
            });
        }
        self.gold -= REROLL_COST;
        for offer in self.shop.iter_mut().flatten() {
            offer.frozen = false;
        }
        self.deal_shop(false);
        Ok(())
    }

    /// Free toggle locking/unlocking an unsold shop offer into the next Shop visit.
    pub fn toggle_freeze(&mut self, shop_idx: usize) -> Result<bool, RunError> {
        let Some(Some(offer)) = self.shop.get_mut(shop_idx) else {
            return Err(RunError::EmptyOffer);
        };
        offer.frozen = !offer.frozen;
        Ok(offer.frozen)
    }

    /// Returns `true` if at least one unsold offer remains and every remaining offer is frozen.
    pub fn is_shop_frozen(&self) -> bool {
        let mut any = false;
        for offer in self.shop.iter().flatten() {
            any = true;
            if !offer.frozen {
                return false;
            }
        }
        any
    }

    /// Whole-shop freeze toggle (Blackletter shop contract): freezes or unfreezes all non-empty
    /// offers together; returns `Err(RunError::EmptyOffer)` when no offers remain.
    pub fn toggle_freeze_shop(&mut self) -> Result<bool, RunError> {
        if !self.shop.iter().any(Option::is_some) {
            return Err(RunError::EmptyOffer);
        }
        let target = !self.is_shop_frozen();
        for offer in self.shop.iter_mut().flatten() {
            offer.frozen = target;
        }
        Ok(target)
    }

    pub fn get_owned(&self, slot: OwnedSlot) -> Option<&OwnedCard> {
        match slot {
            OwnedSlot::Grid(i) => self.grid.get(i)?.as_ref(),
            OwnedSlot::Bench(i) => self.bench.get(i)?.as_ref(),
        }
    }

    fn take_owned(&mut self, slot: OwnedSlot) -> Option<OwnedCard> {
        match slot {
            OwnedSlot::Grid(i) => self.grid.get_mut(i)?.take(),
            OwnedSlot::Bench(i) => self.bench.get_mut(i)?.take(),
        }
    }

    fn set_owned(&mut self, slot: OwnedSlot, card: Option<OwnedCard>) -> Result<(), RunError> {
        match slot {
            OwnedSlot::Grid(i) if i < GRID_SLOTS => {
                self.grid[i] = card;
                Ok(())
            }
            OwnedSlot::Bench(i) if i < BENCH_SLOTS => {
                self.bench[i] = card;
                Ok(())
            }
            _ => Err(RunError::InvalidSlot),
        }
    }

    /// Buys a card from `shop_idx` (`3g`) and places or stacks it onto `target`.
    /// - Empty `target`: places `Lv.1` (`copies: 1, bag_copies: 1`).
    /// - Matching non-Golden `target`: stacks manually (`Lv.1 → Lv.2`, zero extra combat stats).
    /// - If total non-Golden owned copies of `card_id` reach `3`, instantly collapses into
    ///   `1` Golden card at `target` (priority 1: manual drop slot).
    pub fn buy_to_slot(
        &mut self,
        shop_idx: usize,
        target: OwnedSlot,
    ) -> Result<OwnedSlot, RunError> {
        if self.status != RunStatus::InProgress {
            return Err(RunError::RunEnded(self.status));
        }
        let Some(Some(offer)) = self.shop.get(shop_idx) else {
            return Err(RunError::EmptyOffer);
        };
        let card_id = offer.card_id.clone();
        if self.catalog.card(&card_id).is_none() {
            return Err(RunError::UnknownCard(card_id));
        }
        if self.gold < BUY_COST {
            return Err(RunError::InsufficientGold {
                need: BUY_COST,
                have: self.gold,
            });
        }

        // Validate target slot before spending gold.
        match self.get_owned(target) {
            None => {}
            Some(existing) if existing.card_id == card_id && !existing.is_golden() => {}
            Some(existing) if existing.card_id == card_id => return Err(RunError::AlreadyGolden),
            Some(_) => return Err(RunError::SlotOccupied),
        }

        self.gold -= BUY_COST;
        self.shop[shop_idx] = None;

        if let Some(existing) = self.take_owned(target) {
            let mut merged = existing;
            merged.copies = merged.copies.saturating_add(1);
            merged.bag_copies = merged.bag_copies.saturating_add(1);
            self.set_owned(target, Some(merged))?;
        } else {
            self.set_owned(target, Some(OwnedCard::new(&card_id)))?;
        }

        Ok(self.collapse_triples_if_ready(&card_id, Some(target)))
    }

    /// Manually stacks or moves an owned card from `from` onto `to`.
    /// - Empty `to`: moves card.
    /// - Same non-Golden `card_id`: stacks (`Lv.1 + Lv.1 → Lv.2`, or triggers 3-copy Golden collapse).
    /// - Different card (or Golden): swaps positions cleanly.
    pub fn move_or_stack(&mut self, from: OwnedSlot, to: OwnedSlot) -> Result<OwnedSlot, RunError> {
        if from == to {
            return Ok(to);
        }
        let Some(src) = self.take_owned(from) else {
            return Err(RunError::EmptySlot);
        };
        match self.take_owned(to) {
            None => {
                self.set_owned(to, Some(src))?;
                Ok(to)
            }
            Some(dst) if dst.card_id == src.card_id && !dst.is_golden() && !src.is_golden() => {
                let card_id = dst.card_id.clone();
                let total = dst.copies + src.copies;
                let ward = dst.next_battle_ward || src.next_battle_ward;
                let total_bag = dst.bag_copies + src.bag_copies;
                if total >= 3 {
                    let spare = total - 3;
                    let golden_bag = total_bag.min(3);
                    self.set_owned(
                        to,
                        Some(OwnedCard {
                            card_id: card_id.clone(),
                            copies: 3,
                            bag_copies: golden_bag,
                            next_battle_ward: ward,
                        }),
                    )?;
                    if spare > 0 {
                        self.set_owned(
                            from,
                            Some(OwnedCard {
                                card_id,
                                copies: spare,
                                bag_copies: total_bag.saturating_sub(golden_bag),
                                next_battle_ward: false,
                            }),
                        )?;
                    }
                    Ok(to)
                } else {
                    self.set_owned(
                        to,
                        Some(OwnedCard {
                            card_id: card_id.clone(),
                            copies: total,
                            bag_copies: total_bag,
                            next_battle_ward: ward,
                        }),
                    )?;
                    Ok(self.collapse_triples_if_ready(&card_id, Some(to)))
                }
            }
            Some(dst) => {
                // Swap positions
                self.set_owned(to, Some(src))?;
                self.set_owned(from, Some(dst))?;
                Ok(to)
            }
        }
    }

    /// Checks whether non-Golden owned copies of `card_id` across Grid + Bench total `>= 3`.
    /// Collapses exactly `3` copies into `1` `Golden` card into a participating-copy slot only:
    /// `preferred` if participating, else lowest-index Grid slot holding a copy (Grid before Bench).
    /// Handles the 4-copy case (`Lv.2 Apprentice` copying `Lv.2` above): consumes target's `Lv.2`
    /// plus `1` copy from `Apprentice` so `Golden` lands in target's slot, leaving `1` spare `Lv.1`
    /// (`synthetic`) in `Apprentice`'s slot.
    pub fn collapse_triples_if_ready(
        &mut self,
        card_id: &str,
        preferred: Option<OwnedSlot>,
    ) -> OwnedSlot {
        let mut participants: Vec<OwnedSlot> = Vec::new();
        for i in 0..GRID_SLOTS {
            if let Some(c) = &self.grid[i]
                && c.card_id == card_id
                && !c.is_golden()
            {
                participants.push(OwnedSlot::Grid(i));
            }
        }
        for i in 0..BENCH_SLOTS {
            if let Some(c) = &self.bench[i]
                && c.card_id == card_id
                && !c.is_golden()
            {
                participants.push(OwnedSlot::Bench(i));
            }
        }

        let total_copies: u8 = participants
            .iter()
            .filter_map(|&s| self.get_owned(s))
            .map(|c| c.copies)
            .sum();

        let dest = preferred
            .filter(|s| participants.contains(s))
            .or_else(|| participants.first().copied())
            .unwrap_or(OwnedSlot::Grid(0));

        if total_copies < 3 {
            return dest;
        }

        // Consume exactly 3 copies across participating slots (dest first, then Grid order, then Bench).
        let mut order = Vec::with_capacity(participants.len());
        order.push(dest);
        for s in participants {
            if s != dest {
                order.push(s);
            }
        }

        let mut needed: u8 = 3;
        let mut bag_sum: u8 = 0;
        let mut ward_carry = false;

        for slot in order {
            if needed == 0 {
                break;
            }
            if let Some(mut c) = self.take_owned(slot) {
                ward_carry |= c.next_battle_ward;
                let take = c.copies.min(needed);
                let bag_take = c.bag_copies.min(take);
                bag_sum = bag_sum.saturating_add(bag_take);
                c.copies -= take;
                c.bag_copies -= bag_take;
                c.next_battle_ward = false;
                needed -= take;
                if c.copies > 0 && slot != dest {
                    let _ = self.set_owned(slot, Some(c));
                }
            }
        }

        let _ = self.set_owned(
            dest,
            Some(OwnedCard {
                card_id: card_id.to_string(),
                copies: 3,
                bag_copies: bag_sum,
                next_battle_ward: ward_carry,
            }),
        );
        dest
    }

    /// Sells the card in `slot`, refunding `2g × copies` (`2g / 4g / 6g`), returning ONLY its
    /// `bag_copies` to the finite bag (`synthetic` copies vanish), and clearing the slot.
    pub fn sell(&mut self, slot: OwnedSlot) -> Result<i32, RunError> {
        let Some(card) = self.take_owned(slot) else {
            return Err(RunError::EmptySlot);
        };
        let refund = card.sell_value();
        self.return_to_bag(&card.card_id, u32::from(card.bag_copies));
        self.gold += refund;
        Ok(refund)
    }

    /// Runs the `StartOfShop` pass once in slot order `0 → 8` over identities present on the
    /// 3×3 Grid at Shop start (never Bench). Newly transformed/created cards do not trigger in
    /// the same Shop pass, and combined Shop-card bonus gold is capped at `+3g/visit`.
    pub fn run_start_of_shop_pass(&mut self) {
        self.shop_log.clear();
        let initial_identities: Vec<(usize, String, bool)> = (0..GRID_SLOTS)
            .filter_map(|i| {
                self.grid[i]
                    .as_ref()
                    .map(|c| (i, c.card_id.clone(), c.is_golden()))
            })
            .collect();

        for (slot, orig_id, orig_golden) in initial_identities {
            // Skip if destroyed or transformed/collapsed by an earlier slot in this same Shop pass.
            let still_present = self.grid[slot]
                .as_ref()
                .is_some_and(|c| c.card_id == orig_id && c.is_golden() == orig_golden);
            if !still_present {
                continue;
            }
            let Some(def) = self.catalog.card(&orig_id).cloned() else {
                continue;
            };
            let clauses: Vec<_> = def
                .clauses(orig_golden)
                .iter()
                .filter(|c| c.trigger == Trigger::StartOfShop)
                .cloned()
                .collect();
            if clauses.is_empty() {
                continue;
            }

            let mut prev_succeeded: Option<bool> = None;

            for clause in clauses {
                let cond_ok = match &clause.condition {
                    Condition::Always => true,
                    Condition::IfPreviousSucceeded => prev_succeeded.unwrap_or(false),
                    Condition::Not(inner)
                        if matches!(inner.as_ref(), Condition::IfPreviousSucceeded) =>
                    {
                        !prev_succeeded.unwrap_or(false)
                    }
                    _ => true,
                };
                if !cond_ok {
                    continue;
                }

                match clause.primitive {
                    Primitive::GainShopGold => {
                        let raw = match clause.scalar {
                            Scalar::Const(n) => n,
                            Scalar::PerEmptyAdjacent { base, step, cap } => {
                                let empty_adj = neighbors(slot)
                                    .into_iter()
                                    .filter(|&n| self.grid[n].is_none())
                                    .count() as i32;
                                (base + step * empty_adj).min(cap)
                            }
                            _ => 0,
                        };
                        let remaining_cap =
                            (SHOP_BONUS_GOLD_CAP - self.shop_bonus_gold_earned).max(0);
                        let grant = raw.max(0).min(remaining_cap);
                        if grant > 0 {
                            self.gold += grant;
                            self.shop_bonus_gold_earned += grant;
                            self.shop_log.push(format!(
                                "Shop slot {slot} ({orig_id}): +{grant}g (visit bonus {}/{SHOP_BONUS_GOLD_CAP}g).",
                                self.shop_bonus_gold_earned
                            ));
                        }
                        prev_succeeded = Some(grant > 0);
                    }
                    Primitive::GrantNextBattleWard => {
                        let targets = resolve_shop_slot_targets(slot, clause.target);
                        let mut granted = false;
                        for t in targets {
                            if let Some(c) = &mut self.grid[t] {
                                c.next_battle_ward = true;
                                granted = true;
                                self.shop_log.push(format!(
                                    "Shop slot {slot} ({orig_id}): granted next-battle Ward to slot {t}."
                                ));
                            }
                        }
                        prev_succeeded = Some(granted);
                    }
                    Primitive::DestroyNeighbor => {
                        let targets = resolve_shop_slot_targets(slot, clause.target);
                        let mut destroyed = false;
                        for t in targets {
                            if let Some(victim) = self.grid[t].take() {
                                self.return_to_bag(&victim.card_id, u32::from(victim.bag_copies));
                                destroyed = true;
                                self.shop_log.push(format!(
                                    "Shop slot {slot} ({orig_id}): destroyed {} at slot {t} (returned {} bag copies).",
                                    victim.card_id, victim.bag_copies
                                ));
                            }
                        }
                        prev_succeeded = Some(destroyed);
                    }
                    Primitive::AddCopyToNeighbor {
                        bag_sourced,
                        max_tier,
                    } => {
                        let targets = resolve_shop_slot_targets(slot, clause.target);
                        let mut added = false;
                        for t in targets {
                            let target_info = self.grid[t].as_ref().and_then(|c| {
                                if c.is_golden() {
                                    return None;
                                }
                                let t_def = self.catalog.card(&c.card_id)?;
                                if t_def.is_token || t_def.tier.num() > max_tier {
                                    return None;
                                }
                                Some(c.card_id.clone())
                            });
                            let Some(target_id) = target_info else {
                                continue;
                            };
                            if bag_sourced && !self.draw_specific_from_bag(&target_id) {
                                self.shop_log.push(format!(
                                    "Shop slot {slot} ({orig_id}): bag empty for {target_id} (fizzled)."
                                ));
                                continue;
                            }
                            if let Some(c) = &mut self.grid[t] {
                                c.copies = c.copies.saturating_add(1);
                                if bag_sourced {
                                    c.bag_copies = c.bag_copies.saturating_add(1);
                                }
                            }
                            // Priority (2): target card above's slot for Golden Soul Crucible.
                            self.collapse_triples_if_ready(&target_id, Some(OwnedSlot::Grid(t)));
                            added = true;
                            self.shop_log.push(format!(
                                "Shop slot {slot} ({orig_id}): added +1 copy to {target_id} at slot {t}."
                            ));
                        }
                        prev_succeeded = Some(added);
                    }
                    Primitive::TransformIntoAdjacent {
                        copies,
                        max_unlocked_tier,
                    } => {
                        let targets = resolve_shop_slot_targets(slot, clause.target);
                        let mut transformed = false;
                        if let Some(&t) = targets.first() {
                            let target_info = self.grid[t].as_ref().and_then(|c| {
                                let t_def = self.catalog.card(&c.card_id)?;
                                if t_def.is_token {
                                    return None;
                                }
                                if max_unlocked_tier && t_def.tier > self.max_tier() {
                                    return None;
                                }
                                Some(c.card_id.clone())
                            });
                            if let Some(target_id) = target_info
                                && let Some(self_card) = self.grid[slot].take()
                            {
                                // Return Apprentice's own bag_copies to bag under Apprentice's card_id.
                                self.return_to_bag(
                                    &self_card.card_id,
                                    u32::from(self_card.bag_copies),
                                );
                                let out_copies = if copies >= 3 {
                                    3
                                } else {
                                    self_card.copies.clamp(1, 2)
                                };
                                let mut created = OwnedCard::synthetic(&target_id, out_copies);
                                created.next_battle_ward = self_card.next_battle_ward;
                                self.grid[slot] = Some(created);
                                if out_copies < 3 {
                                    // Priority (3): card above's slot for Apprentice (else lowest Grid).
                                    self.collapse_triples_if_ready(
                                        &target_id,
                                        Some(OwnedSlot::Grid(t)),
                                    );
                                }
                                transformed = true;
                                self.shop_log.push(format!(
                                    "Shop slot {slot} ({orig_id}): transformed into {target_id} ({out_copies} synthetic)."
                                ));
                            }
                        }
                        prev_succeeded = Some(transformed);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Exports your current 3×3 Grid as a battle snapshot (battle-is-a-copy: never mutates `self.grid`).
    pub fn to_battle_input(&self) -> GridBoardInput {
        let mut out: GridBoardInput = Default::default();
        for (i, slot) in self.grid.iter().enumerate() {
            if let Some(c) = slot {
                out[i] = Some(GridSlotInput {
                    card_id: c.card_id.clone(),
                    golden: c.is_golden(),
                    warded: c.next_battle_ward,
                });
            }
        }
        out
    }

    /// Simulates a battle on cloned snapshots (`battle-is-a-copy` guaranteed: your grid & bench are untouched).
    pub fn fight(&mut self, enemy: &GridBoardInput) -> BattleTrace {
        let you = self.to_battle_input();
        let trace = simulate(&self.catalog, &you, enemy);
        self.last_battle = Some(trace.clone());
        trace
    }

    /// Advances to the next shop visit (or terminates the run) after a battle, preserving your
    /// intact Grid & Bench (`makscee/games#50` §3).
    pub fn finish_battle_to_next_shop(&mut self, outcome: BattleOutcome) {
        if self.status != RunStatus::InProgress {
            return;
        }

        // Next-battle Ward was consumed by the battle that just finished.
        for card in self.grid.iter_mut().flatten() {
            card.next_battle_ward = false;
        }
        for card in self.bench.iter_mut().flatten() {
            card.next_battle_ward = false;
        }

        if self.round < self.final_round {
            let loss_bonus = match outcome {
                BattleOutcome::EnemyWin => {
                    self.lives = (self.lives - 1).max(0);
                    1
                }
                BattleOutcome::YouWin | BattleOutcome::Draw => 0,
            };
            if self.lives == 0 {
                self.status = RunStatus::RunDefeat;
                return;
            }
            self.round += 1;
            let carryover = self.gold.min(MAX_GOLD_CARRYOVER);
            self.gold = carryover + base_allowance(self.round) + loss_bonus;
            self.shop_bonus_gold_earned = 0;
            self.roll_shop();
            self.run_start_of_shop_pass();
        } else {
            // Round 8 (Today's Visible Champion): hard max 3 attempts, at most 1 Draw replay.
            self.r8_attempts += 1;
            match outcome {
                BattleOutcome::YouWin => {
                    self.status = RunStatus::ChampionVictory;
                }
                BattleOutcome::EnemyWin => {
                    self.lives = (self.lives - 1).max(0);
                    if self.r8_attempts >= R8_MAX_ATTEMPTS {
                        self.status = RunStatus::FailedClear;
                        return;
                    }
                    if self.lives == 0 {
                        self.status = RunStatus::RunDefeat;
                        return;
                    }
                    let carryover = self.gold.min(MAX_GOLD_CARRYOVER);
                    self.gold = carryover + R8_RETRY_STIPEND + 1;
                    self.shop_bonus_gold_earned = 0;
                    self.roll_shop();
                    self.run_start_of_shop_pass();
                }
                BattleOutcome::Draw => {
                    self.r8_draws += 1;
                    if self.r8_attempts >= R8_MAX_ATTEMPTS || self.r8_draws > R8_MAX_DRAW_REPLAYS {
                        self.status = RunStatus::FailedClear;
                        return;
                    }
                    let carryover = self.gold.min(MAX_GOLD_CARRYOVER);
                    self.gold = carryover + R8_RETRY_STIPEND;
                    self.shop_bonus_gold_earned = 0;
                    self.roll_shop();
                    self.run_start_of_shop_pass();
                }
            }
        }
    }

    /// Diagnostic invariant helper: verifies that for every shop card `X`,
    /// `bag[X] + shop_offers(X) + sum(owned.bag_copies for X) == initial_bag_copies(X.tier)`.
    pub fn check_bag_conservation(&self) -> Result<(), String> {
        for card in self.catalog.shop_cards() {
            let expected = initial_bag_copies(card.tier);
            let in_bag = self.bag_count(&card.id);
            let in_shop = self
                .shop
                .iter()
                .flatten()
                .filter(|o| o.card_id == card.id)
                .count() as u32;
            let in_grid: u32 = self
                .grid
                .iter()
                .flatten()
                .filter(|c| c.card_id == card.id)
                .map(|c| u32::from(c.bag_copies))
                .sum();
            let in_bench: u32 = self
                .bench
                .iter()
                .flatten()
                .filter(|c| c.card_id == card.id)
                .map(|c| u32::from(c.bag_copies))
                .sum();
            let total = in_bag + in_shop + in_grid + in_bench;
            if total != expected {
                return Err(format!(
                    "bag conservation violated for '{}': bag({in_bag}) + shop({in_shop}) + grid({in_grid}) + bench({in_bench}) = {total} != {expected}",
                    card.id
                ));
            }
        }
        Ok(())
    }
}

fn resolve_shop_slot_targets(slot: usize, target: Target) -> Vec<usize> {
    let Target::Slot(st) = target else {
        return Vec::new();
    };
    let row = slot / 3;
    let col = slot % 3;
    match st {
        SlotTarget::SelfSlot => vec![slot],
        SlotTarget::Above => {
            if row > 0 {
                vec![slot - 3]
            } else {
                Vec::new()
            }
        }
        SlotTarget::Below => {
            if row < 2 {
                vec![slot + 3]
            } else {
                Vec::new()
            }
        }
        SlotTarget::Left => {
            if col > 0 {
                vec![slot - 1]
            } else {
                Vec::new()
            }
        }
        SlotTarget::AdjacentAllies => neighbors(slot),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_test_shop(run: &mut GridRunState, ids: &[&str]) {
        // Return existing shop offers to bag before injecting test offers so bag stays conserved.
        let prev = std::mem::take(&mut run.shop);
        for offer in prev.into_iter().flatten() {
            run.return_to_bag(&offer.card_id, 1);
        }
        for &id in ids {
            assert!(
                run.draw_specific_from_bag(id),
                "test shop failed to draw {id} from bag"
            );
            run.shop.push(Some(ShopOffer {
                card_id: id.to_string(),
                frozen: false,
            }));
        }
    }

    #[test]
    fn buy_stack_lv2_collapse_golden_sell_and_battle_is_a_copy() {
        let mut run = GridRunState::new(GridCatalog::starter(), 0x51);
        run.gold = 20;
        set_test_shop(
            &mut run,
            &["pyromancer", "pyromancer", "pyromancer", "sun_idol"],
        );
        run.check_bag_conservation().unwrap();

        // Buy 1st Pyromancer to TL (0) -> Lv.1
        run.buy_to_slot(0, OwnedSlot::Grid(0)).unwrap();
        assert_eq!(run.gold, 17);
        assert_eq!(run.grid[0].as_ref().unwrap().copies, 1);
        assert!(!run.grid[0].as_ref().unwrap().is_golden());

        // Buy 2nd Pyromancer directly onto TL (0) -> manual Lv.2 investment
        run.buy_to_slot(1, OwnedSlot::Grid(0)).unwrap();
        assert_eq!(run.gold, 14);
        assert_eq!(run.grid[0].as_ref().unwrap().copies, 2);
        assert!(!run.grid[0].as_ref().unwrap().is_golden());

        // Buy 3rd Pyromancer to Bench(0) -> instant 3-copy collapse into Golden at manual drop slot Bench(0)!
        let dest = run.buy_to_slot(2, OwnedSlot::Bench(0)).unwrap();
        assert_eq!(dest, OwnedSlot::Bench(0));
        assert!(run.bench[0].as_ref().unwrap().is_golden());
        assert!(run.grid[0].is_none(), "consumed Lv.2 slot cleared");
        run.check_bag_conservation().unwrap();

        // Move Golden Pyromancer back to Grid(0)
        run.move_or_stack(OwnedSlot::Bench(0), OwnedSlot::Grid(0))
            .unwrap();
        assert!(run.grid[0].as_ref().unwrap().is_golden());

        // Buy Sun Idol to Grid(4) and sell it (+2g)
        run.buy_to_slot(3, OwnedSlot::Grid(4)).unwrap();
        assert_eq!(run.gold, 8);
        let refund = run.sell(OwnedSlot::Grid(4)).unwrap();
        assert_eq!(refund, 2);
        assert_eq!(run.gold, 10);
        assert!(run.grid[4].is_none());
        run.check_bag_conservation().unwrap();

        // Fight & verify battle-is-a-copy restores grid intact + determinism!
        let snapshot_before = run.grid.clone();
        let mut enemy: GridBoardInput = Default::default();
        enemy[0] = Some(GridSlotInput::base("vampire"));
        let t1 = run.fight(&enemy);
        let t2 = run.fight(&enemy);
        assert_eq!(t1, t2, "battle simulation must be 100% deterministic");
        assert_eq!(
            run.grid, snapshot_before,
            "battle-is-a-copy must preserve player's grid intact"
        );

        // Selling Golden Pyromancer refunds 6g (2g * 3 copies) and returns 3 bag copies
        assert_eq!(run.sell(OwnedSlot::Grid(0)).unwrap(), 6);
        run.check_bag_conservation().unwrap();
    }

    #[test]
    fn finite_bag_freeze_reroll_and_tier_odds_hold() {
        let mut run = GridRunState::new(GridCatalog::starter(), 0x52);
        run.check_bag_conservation().unwrap();
        assert_eq!(run.shop.len(), SHOP_SLOTS_R1_R2);
        // R1 offers must all be Tier I
        for offer in run.shop.iter().flatten() {
            assert_eq!(run.catalog.card(&offer.card_id).unwrap().tier, GridTier::I);
        }

        // Freeze slot 0 and advance to R3 (5 shop slots, T1+T2 unlocked)
        let frozen_id = run.shop[0].as_ref().unwrap().card_id.clone();
        assert!(run.toggle_freeze(0).unwrap());
        run.finish_battle_to_next_shop(BattleOutcome::YouWin); // -> R2
        assert_eq!(run.round, 2);
        assert_eq!(run.shop[0].as_ref().unwrap().card_id, frozen_id);
        assert!(run.shop[0].as_ref().unwrap().frozen);
        run.check_bag_conservation().unwrap();

        run.finish_battle_to_next_shop(BattleOutcome::YouWin); // -> R3
        assert_eq!(run.round, 3);
        assert_eq!(run.shop.len(), SHOP_SLOTS_R3_PLUS);
        assert_eq!(run.shop[0].as_ref().unwrap().card_id, frozen_id);
        run.check_bag_conservation().unwrap();

        // Reroll costs 1g, unfreezes, returns offers to bag, draws fresh offers
        let g_before = run.gold;
        run.reroll_shop().unwrap();
        assert_eq!(run.gold, g_before - REROLL_COST);
        assert!(!run.shop[0].as_ref().unwrap().frozen);
        run.check_bag_conservation().unwrap();
    }

    #[test]
    fn shop_bonus_gold_cap_carryover_loss_bonus_and_tax_shrine_ward() {
        let mut run = GridRunState::new(GridCatalog::starter(), 0x101);
        run.gold = 20;
        // Place two Tax Shrines on Grid (slots 0 and 8, each has 2 empty adj = +2g each -> 4g raw, capped at +3g!)
        set_test_shop(
            &mut run,
            &["tax_shrine", "tax_shrine", "pyromancer", "sun_idol"],
        );
        run.buy_to_slot(0, OwnedSlot::Grid(0)).unwrap();
        run.buy_to_slot(1, OwnedSlot::Grid(8)).unwrap();
        run.gold = 9; // carryover capped at 3g!

        // Lose R1 -> R2: carryover 3g + R2 base 7g + 1g loss catch-up = 11g + 3g shop bonus cap = 14g!
        run.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
        assert_eq!(run.round, 2);
        assert_eq!(run.lives, 2);
        assert_eq!(run.shop_bonus_gold_earned, SHOP_BONUS_GOLD_CAP);
        assert_eq!(run.gold, 3 + 7 + 1 + 3);
        run.check_bag_conservation().unwrap();

        // Golden Tax Shrine at Grid(1) grants next-battle Ward to Grid(0) (Left).
        // We already hold 2 Tax Shrines (Grid 0 & Grid 8); buying a 3rd onto Grid(1) collapses
        // them instantly into Golden Tax Shrine at Grid(1)! Put Pyromancer at Grid(0) to receive Ward.
        run.gold = 20;
        set_test_shop(&mut run, &["tax_shrine", "pyromancer"]);
        let dest = run.buy_to_slot(0, OwnedSlot::Grid(1)).unwrap();
        assert_eq!(dest, OwnedSlot::Grid(1));
        assert!(run.grid[1].as_ref().unwrap().is_golden());
        run.buy_to_slot(1, OwnedSlot::Grid(0)).unwrap();
        run.finish_battle_to_next_shop(BattleOutcome::YouWin); // -> R3
        assert!(run.grid[0].as_ref().unwrap().next_battle_ward);
        let battle_in = run.to_battle_input();
        assert!(battle_in[0].as_ref().unwrap().warded);
        run.check_bag_conservation().unwrap();
    }

    #[test]
    fn soul_crucible_target_above_collapse_and_bag_conservation() {
        let mut run = GridRunState::new(GridCatalog::starter(), 0x202);
        run.round = 3; // T2 unlocked
        run.gold = 30;
        // Put Pyromancer Lv.2 at slot 1 (Above), Golden Soul Crucible at slot 4 (Center), Cinder Lv.1 at slot 7 (Below)
        set_test_shop(
            &mut run,
            &["pyromancer", "pyromancer", "cinder", "soul_crucible"],
        );
        run.buy_to_slot(0, OwnedSlot::Grid(1)).unwrap();
        run.buy_to_slot(1, OwnedSlot::Grid(1)).unwrap();
        run.buy_to_slot(2, OwnedSlot::Grid(7)).unwrap();
        run.buy_to_slot(3, OwnedSlot::Grid(4)).unwrap();
        set_test_shop(&mut run, &["soul_crucible", "soul_crucible"]);
        run.buy_to_slot(0, OwnedSlot::Grid(4)).unwrap();
        run.buy_to_slot(1, OwnedSlot::Grid(4)).unwrap();
        assert!(run.grid[4].as_ref().unwrap().is_golden());
        run.check_bag_conservation().unwrap();

        let pyro_bag_before = run.bag_count("pyromancer");
        let cinder_bag_before = run.bag_count("cinder");
        run.gold = 0;
        run.finish_battle_to_next_shop(BattleOutcome::YouWin); // -> R4 (9g base + 3g crucible = 12g)

        assert_eq!(
            run.gold,
            9 + 3,
            "Crucible gives +3g only (no extra sell gold for Cinder)"
        );
        assert!(run.grid[7].is_none(), "Cinder below was destroyed");
        // Cinder's bag_copy returned to bag (maybe rolled into shop, so check full conservation!)
        run.check_bag_conservation().unwrap();
        assert!(
            run.grid[1]
                .as_ref()
                .is_some_and(|c| c.card_id == "pyromancer" && c.is_golden() && c.bag_copies == 3),
            "Golden Crucible +1 copy pulled from bag and triggered Golden Pyromancer in target's slot (1)"
        );
        // Verify bag_count delta accounted for (conservation already proves exactness)
        let _ = (pyro_bag_before, cinder_bag_before);
    }

    #[test]
    fn apprentice_bag_conservation_and_4_copy_lv2_collapse() {
        let mut run = GridRunState::new(GridCatalog::starter(), 0x303);
        run.round = 3; // T2 unlocked
        run.gold = 30;

        // Place Pyromancer Lv.2 at slot 1 (Above) and Apprentice Lv.2 at slot 4 (Center).
        set_test_shop(
            &mut run,
            &["pyromancer", "pyromancer", "apprentice", "apprentice"],
        );
        run.buy_to_slot(0, OwnedSlot::Grid(1)).unwrap();
        run.buy_to_slot(1, OwnedSlot::Grid(1)).unwrap();
        run.buy_to_slot(2, OwnedSlot::Grid(4)).unwrap();
        run.buy_to_slot(3, OwnedSlot::Grid(4)).unwrap();
        run.check_bag_conservation().unwrap();

        // Advance to R4 -> Start-of-Shop fires Lv.2 Apprentice copying Lv.2 Pyromancer above!
        // 4-copy case: consumes target's Lv.2 + 1 copy from Apprentice -> Golden Pyromancer at slot 1
        // (bag_copies = 2), 1 spare Lv.1 synthetic Pyromancer (bag_copies = 0) stays at slot 4,
        // and Apprentice's 2 bag_copies return to the bag as Apprentice stock!
        run.finish_battle_to_next_shop(BattleOutcome::YouWin);
        run.check_bag_conservation().unwrap();

        let above = run.grid[1]
            .as_ref()
            .expect("Golden Pyromancer in target slot 1");
        assert_eq!(above.card_id, "pyromancer");
        assert_eq!(above.copies, 3);
        assert!(above.is_golden());
        assert_eq!(
            above.bag_copies, 2,
            "Golden retains target's 2 bag copies + 1 synthetic"
        );

        let spare = run.grid[4]
            .as_ref()
            .expect("Spare Lv.1 synthetic Pyromancer in Apprentice slot 4");
        assert_eq!(spare.card_id, "pyromancer");
        assert_eq!(spare.copies, 1);
        assert_eq!(spare.bag_copies, 0, "spare copy is purely synthetic");

        // Selling the spare synthetic copy gives 2g and returns 0 copies to bag (bag stays conserved!)
        let gold_before_sell = run.gold;
        assert_eq!(run.sell(OwnedSlot::Grid(4)).unwrap(), 2);
        assert_eq!(run.gold, gold_before_sell + 2);
        run.check_bag_conservation().unwrap();

        // Selling the Golden Pyromancer gives 6g and returns ONLY its 2 bag_copies!
        assert_eq!(run.sell(OwnedSlot::Grid(1)).unwrap(), 6);
        run.check_bag_conservation().unwrap();
    }

    #[test]
    fn round_8_hard_3_attempt_cap_loss_draw_and_retry_stipend() {
        // Case A: Draw (att 1 -> Counter-Tune Shop 6g + carryover) -> Loss (att 2 -> 6g + 1g + carryover) -> Draw (att 3 -> FailedClear despite 2 lives!)
        let mut run = GridRunState::new(GridCatalog::starter(), 0x401);
        run.round = MAX_ROUNDS;
        run.lives = 3;
        run.gold = 5; // carryover = 3

        run.finish_battle_to_next_shop(BattleOutcome::Draw);
        assert_eq!(run.status, RunStatus::InProgress);
        assert_eq!(run.r8_attempts, 1);
        assert_eq!(run.r8_draws, 1);
        assert_eq!(run.lives, 3);
        assert_eq!(run.gold, 3 + R8_RETRY_STIPEND);

        run.gold = 10; // carryover = 3
        run.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
        assert_eq!(run.status, RunStatus::InProgress);
        assert_eq!(run.r8_attempts, 2);
        assert_eq!(run.lives, 2);
        assert_eq!(run.gold, 3 + R8_RETRY_STIPEND + 1);

        // 3rd attempt Draw -> FailedClear even with 2 Lives left!
        run.finish_battle_to_next_shop(BattleOutcome::Draw);
        assert_eq!(run.status, RunStatus::FailedClear);
        assert_eq!(run.r8_attempts, 3);
        assert_eq!(run.lives, 2);

        // Case B: At most 1 Draw replay -> Draw on att 1, Draw on att 2 -> FailedClear!
        let mut run_draw2 = GridRunState::new(GridCatalog::starter(), 0x402);
        run_draw2.round = MAX_ROUNDS;
        run_draw2.lives = 3;
        run_draw2.finish_battle_to_next_shop(BattleOutcome::Draw);
        assert_eq!(run_draw2.status, RunStatus::InProgress);
        run_draw2.finish_battle_to_next_shop(BattleOutcome::Draw);
        assert_eq!(run_draw2.status, RunStatus::FailedClear);

        // Case C: Win on 3rd attempt -> ChampionVictory!
        let mut run_win3 = GridRunState::new(GridCatalog::starter(), 0x403);
        run_win3.round = MAX_ROUNDS;
        run_win3.lives = 3;
        run_win3.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
        run_win3.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
        assert_eq!(run_win3.status, RunStatus::InProgress);
        assert_eq!(run_win3.lives, 1);
        run_win3.finish_battle_to_next_shop(BattleOutcome::YouWin);
        assert_eq!(run_win3.status, RunStatus::ChampionVictory);

        // Case D: 0 Lives on R8 attempt 1 -> RunDefeat immediately!
        let mut run_dead = GridRunState::new(GridCatalog::starter(), 0x404);
        run_dead.round = MAX_ROUNDS;
        run_dead.lives = 1;
        run_dead.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
        assert_eq!(run_dead.status, RunStatus::RunDefeat);
        assert_eq!(run_dead.lives, 0);
    }

    #[test]
    fn whole_shop_freeze_toggle_and_reroll_clear() {
        let mut run = GridRunState::new(GridCatalog::starter(), 0x505);
        assert!(!run.is_shop_frozen());

        // Freeze all present offers
        assert!(run.toggle_freeze_shop().unwrap());
        assert!(run.is_shop_frozen());
        assert!(run.shop.iter().flatten().all(|o| o.frozen));

        // Toggle again unfreezes all offers
        assert!(!run.toggle_freeze_shop().unwrap());
        assert!(!run.is_shop_frozen());
        assert!(run.shop.iter().flatten().all(|o| !o.frozen));

        // Partial freeze (legacy per-slot) -> toggle_freeze_shop freezes the remaining offers
        run.toggle_freeze(0).unwrap();
        assert!(!run.is_shop_frozen());
        assert!(run.toggle_freeze_shop().unwrap());
        assert!(run.is_shop_frozen());

        // Reroll clears whole-shop freeze
        run.reroll_shop().unwrap();
        assert!(!run.is_shop_frozen());

        // Empty shop cannot be frozen
        for slot in &mut run.shop {
            *slot = None;
        }
        assert!(!run.is_shop_frozen());
        assert_eq!(run.toggle_freeze_shop(), Err(RunError::EmptyOffer));
    }
}
