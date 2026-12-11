//! Minimal 3×3 Flip-Reveal Chain Grid Run Engine Shell (`makscee/games#50` §3, Slice 1 `makscee/games#51`).
//!
//! Supports the Slice 1 6-card vertical walk:
//! - Buy (`3g`) and place onto 3×3 Grid (`0..9`) or 2-slot Reserve Bench (`0..2`)
//! - Manual stack `Lv.1 → Lv.2` (zero extra combat stats)
//! - Instant 3-copy collapse to `Golden` into a participating-copy slot
//! - Sell (`2g × copies`: `Lv.1 = 2g`, `Lv.2 = 4g`, `Golden = 6g`)
//! - Battle from hidden backs via [`crate::grid_combat::simulate`] with battle-is-a-copy restore
//!
//! Slice 2 expands this module with the full 8-round economy, finite bag provenance,
//! Start-of-Shop pass, and Async PvP integration.

use serde::{Deserialize, Serialize};

use crate::grid_cards::GridCatalog;
use crate::grid_combat::{
    BattleOutcome, BattleTrace, GRID_SLOTS, GridBoardInput, GridSlotInput, simulate,
};

pub const BENCH_SLOTS: usize = 2;
pub const SHOP_SLOTS_R1_R2: usize = 4;
pub const SHOP_SLOTS_R3_PLUS: usize = 5;
pub const BUY_COST: i32 = 3;
pub const REROLL_COST: i32 = 1;
pub const SELL_PER_COPY: i32 = 2;
pub const MAX_GOLD_CARRYOVER: i32 = 3;
pub const START_LIVES: i32 = 3;
pub const MAX_ROUNDS: u32 = 8;

/// A card owned on the player's 3×3 Grid or 2-slot Reserve Bench.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedCard {
    pub card_id: String,
    /// `1` = Lv.1, `2` = Lv.2 (pure investment, 0 extra combat stats), `3` = Golden.
    pub copies: u8,
    /// Number of copies drawn from the finite bag (Slice 2 provenance; synthetic = 0).
    pub bag_copies: u8,
    /// Persistent next-battle Ward (e.g., from Golden Tax Shrine).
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
}

/// Minimal 3×3 Grid Run state exported in `lib.rs` for Slice 1 walk and Slice 2 expansion.
#[derive(Debug, Clone)]
pub struct GridRunState {
    pub catalog: GridCatalog,
    pub round: u32,
    pub lives: i32,
    pub gold: i32,
    pub rng_state: u64,
    pub grid: [Option<OwnedCard>; GRID_SLOTS],
    pub bench: [Option<OwnedCard>; BENCH_SLOTS],
    pub shop: Vec<Option<ShopOffer>>,
    pub last_battle: Option<BattleTrace>,
}

impl GridRunState {
    pub fn new(catalog: GridCatalog, seed: u64) -> Self {
        let mut run = Self {
            catalog,
            round: 1,
            lives: START_LIVES,
            gold: base_allowance(1),
            rng_state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
            grid: Default::default(),
            bench: Default::default(),
            shop: vec![None; SHOP_SLOTS_R1_R2],
            last_battle: None,
        };
        run.roll_shop_walk_pool();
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

    /// Rolls shop slots from the 6 wired Slice 1 walk cards (respecting frozen offers).
    pub fn roll_shop_walk_pool(&mut self) {
        let pool = GridCatalog::walk_card_ids();
        let target_len = if self.round <= 2 {
            SHOP_SLOTS_R1_R2
        } else {
            SHOP_SLOTS_R3_PLUS
        };
        self.shop.resize(target_len, None);
        for i in 0..target_len {
            if self.shop[i].as_ref().is_some_and(|o| o.frozen) {
                continue;
            }
            let idx = (self.next_u64() as usize) % pool.len();
            self.shop[i] = Some(ShopOffer {
                card_id: pool[idx].to_string(),
                frozen: false,
            });
        }
    }

    pub fn reroll_shop(&mut self) -> Result<(), RunError> {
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
        self.roll_shop_walk_pool();
        Ok(())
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
    /// If placing onto a matching non-Golden card, stacks manually (`Lv.1 → Lv.2`);
    /// if total owned non-Golden copies of that `card_id` reach `3`, instantly collapses
    /// them into `1` Golden card at `target` (or lowest Grid participating slot).
    pub fn buy_to_slot(&mut self, shop_idx: usize, target: OwnedSlot) -> Result<OwnedSlot, RunError> {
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
    /// - Different card: swaps positions cleanly.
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
    /// Collapses exactly `3` copies into `1` `Golden` card in a participating-copy slot only
    /// (`preferred` if participating, else lowest Grid slot holding a copy, else lowest Bench slot).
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

    /// Sells the card in `slot`, refunding `2g × copies` (`2g / 4g / 6g`) and clearing the slot.
    pub fn sell(&mut self, slot: OwnedSlot) -> Result<i32, RunError> {
        let Some(card) = self.take_owned(slot) else {
            return Err(RunError::EmptySlot);
        };
        let refund = card.sell_value();
        self.gold += refund;
        Ok(refund)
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

    /// Advances to the next shop visit after a battle, preserving your intact Grid & Bench.
    pub fn finish_battle_to_next_shop(&mut self, outcome: BattleOutcome) {
        let loss_bonus = match outcome {
            BattleOutcome::EnemyWin => {
                self.lives = (self.lives - 1).max(0);
                1
            }
            BattleOutcome::YouWin | BattleOutcome::Draw => 0,
        };
        if self.round < MAX_ROUNDS {
            self.round += 1;
        }
        let carryover = self.gold.min(MAX_GOLD_CARRYOVER);
        self.gold = carryover + base_allowance(self.round) + loss_bonus;
        self.roll_shop_walk_pool();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buy_stack_lv2_collapse_golden_sell_and_battle_is_a_copy() {
        let mut run = GridRunState::new(GridCatalog::starter(), 0x51);
        run.gold = 20;
        run.shop = vec![
            Some(ShopOffer { card_id: "pyromancer".into(), frozen: false }),
            Some(ShopOffer { card_id: "pyromancer".into(), frozen: false }),
            Some(ShopOffer { card_id: "pyromancer".into(), frozen: false }),
            Some(ShopOffer { card_id: "sun_idol".into(), frozen: false }),
        ];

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

        // Buy 3rd Pyromancer to Bench(0) -> instant 3-copy collapse into Golden at participating Grid(0)!
        let dest = run.buy_to_slot(2, OwnedSlot::Bench(0)).unwrap();
        assert_eq!(dest, OwnedSlot::Bench(0)); // preferred participating drop slot
        assert!(run.bench[0].as_ref().unwrap().is_golden());
        assert!(run.grid[0].is_none(), "consumed Lv.2 slot cleared");

        // Move Golden Pyromancer back to Grid(0)
        run.move_or_stack(OwnedSlot::Bench(0), OwnedSlot::Grid(0)).unwrap();
        assert!(run.grid[0].as_ref().unwrap().is_golden());

        // Buy Sun Idol to Grid(4) and sell it (+2g)
        run.buy_to_slot(3, OwnedSlot::Grid(4)).unwrap();
        assert_eq!(run.gold, 8);
        let refund = run.sell(OwnedSlot::Grid(4)).unwrap();
        assert_eq!(refund, 2);
        assert_eq!(run.gold, 10);
        assert!(run.grid[4].is_none());

        // Fight & verify battle-is-a-copy restores grid intact + determinism!
        let snapshot_before = run.grid.clone();
        let mut enemy: GridBoardInput = Default::default();
        enemy[0] = Some(GridSlotInput::base("vampire"));
        let t1 = run.fight(&enemy);
        let t2 = run.fight(&enemy);
        assert_eq!(t1, t2, "battle simulation must be 100% deterministic");
        assert_eq!(run.grid, snapshot_before, "battle-is-a-copy must preserve player's grid intact");

        // Selling Golden Pyromancer refunds 6g (2g * 3 copies)
        assert_eq!(run.sell(OwnedSlot::Grid(0)).unwrap(), 6);
    }
}
