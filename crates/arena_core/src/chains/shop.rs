//! Ability Chains shop economy and verification-only Walk fixture (`makscee/games#153`, `#154`, `#158`).
//!
//! Normal shops draw uniformly with replacement across all eligible unlocked units:
//! no color weighting, no family slot, and no free rerolls (even on floor 1 opening).
use crate::{
    chains::{
        fusion::{ChainFusionChoice, ChainUnit},
        roster::{ChainHero, ChainRoster},
    },
    rng::Rng,
};
use serde::{Deserialize, Serialize};

const fn default_growth_interval() -> u32 {
    3
}

/// Tunable economy parameters for Ability Chains (`DESIGN.md#roster-shop-economy-and-tower-rules`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainEconomy {
    /// Buy price per tier (`[T1, T2, T3, T4]`).
    pub prices: [u32; 4],
    /// Cost to buy an offer directly as a stack onto a matching team unit.
    pub stack_prices: [u32; 4],
    /// First floor on which each tier becomes eligible (`[1, 3, 5, 7]`).
    pub tier_floors: [u32; 4],
    /// Opening floor gold.
    pub starting_gold: u32,
    /// Base gold income per floor advancement (scales up to `max_income`).
    pub base_income: u32,
    pub max_income: u32,
    /// Offer count on floor 1 (scales up to `max_offers`).
    pub base_offers: usize,
    pub max_offers: usize,
    /// Floors between each +1 step in income and offer count (default `3`: floors 4, 7, 10, ...).
    #[serde(default = "default_growth_interval")]
    pub growth_interval: u32,
    /// Paid reroll cost (always paid; no free rerolls even on floor 1).
    pub reroll_cost: u32,
    /// Gold returned when selling a unit.
    pub sell_refund: u32,
}

impl Default for ChainEconomy {
    fn default() -> Self {
        Self {
            prices: [3, 3, 3, 3],
            stack_prices: [2, 2, 2, 2],
            tier_floors: [1, 3, 5, 7],
            starting_gold: 6,
            base_income: 6,
            max_income: 7,
            base_offers: 4,
            max_offers: 6,
            growth_interval: default_growth_interval(),
            reroll_cost: 1,
            sell_refund: 1,
        }
    }
}

impl ChainEconomy {
    pub fn growth_steps(self, floor: u32) -> u32 {
        if self.growth_interval == 0 {
            0
        } else {
            floor.saturating_sub(1) / self.growth_interval
        }
    }

    pub fn income_for_floor(self, floor: u32) -> u32 {
        self.base_income
            .saturating_add(self.growth_steps(floor))
            .min(self.max_income)
    }

    pub fn offer_count_for_floor(self, floor: u32) -> usize {
        self.base_offers
            .saturating_add(self.growth_steps(floor) as usize)
            .min(self.max_offers)
    }

    pub fn is_tier_unlocked(self, tier: u8, floor: u32) -> bool {
        let Some(idx) = tier.checked_sub(1).map(|i| i as usize) else {
            return false;
        };
        self.tier_floors.get(idx).is_some_and(|&f| floor >= f)
    }

    pub fn unlocked_tier_max(self, floor: u32) -> u8 {
        (1..=4u8)
            .rev()
            .find(|&t| self.is_tier_unlocked(t, floor))
            .unwrap_or(0)
    }

    pub fn buy_price(self, tier: u8) -> u32 {
        self.prices[(tier.clamp(1, 4) - 1) as usize]
    }

    pub fn stack_price(self, tier: u8) -> u32 {
        self.stack_prices[(tier.clamp(1, 4) - 1) as usize]
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainOffer {
    pub hero: ChainHero,
    pub frozen: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChainShopAction {
    Buy {
        offer: usize,
        #[serde(default)]
        stack: Option<usize>,
    },
    Reroll,
    Freeze {
        offer: usize,
    },
    Sell {
        unit: usize,
    },
    Reorder {
        from: usize,
        to: usize,
    },
    StackTeam {
        from: usize,
        to: usize,
    },
    Fuse {
        left: usize,
        right: usize,
        choice: ChainFusionChoice,
    },
}

/// Shop state for one Ability Chains run.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChainShop {
    pub economy: ChainEconomy,
    pub floor: u32,
    pub gold: u32,
    pub offers: Vec<Option<ChainOffer>>,
    pub team: Vec<ChainUnit>,
    /// True ONLY when constructed via [`ChainShop::walk_fixture`] for verification.
    #[serde(default)]
    pub is_walk_fixture: bool,
    seed: u64,
    roll: u64,
}

impl ChainShop {
    /// Start a normal Ability Chains shop on floor 1.
    /// Draws uniformly with replacement over unlocked units — NO guaranteed triple,
    /// NO family slot, NO color weighting, NO free rerolls.
    pub fn new(seed: u64, economy: ChainEconomy, roster: &ChainRoster) -> Self {
        let mut shop = Self {
            economy,
            floor: 1,
            gold: economy.starting_gold,
            offers: vec![],
            team: vec![],
            is_walk_fixture: false,
            seed,
            roll: 0,
        };
        shop.fill_uniform(roster);
        shop
    }

    /// Reproducible verification-only Walk shop (`makscee/games#153`, `#154`):
    /// - Team:
    ///   - Slot 0 (Front): `Apostate` (`2/2`, vanguard that dies to enemy `2/4` leaving enemy at 2 HP)
    ///   - Slot 1: `Caster` (`4/1`, `Ally Death -> Killer`, `Magic Missile 2`, `copies = 2/3` — a pair!)
    ///   - Slot 2: `Famine` (`2/4`, `After Strike -> Opponent`, `Plague 1`, `copies = 1/3` — compatible partner!)
    /// - Offers:
    ///   - Offer 0: `Caster` (`Magic Missile 2` — third copy to complete the triple!)
    ///   - Offer 1: `Vixen` (`Ricochet 2`)
    ///   - Offer 2: `Spore` (`Summon 2`)
    ///
    /// Strictly for verification fixtures; normal shops NEVER call this.
    pub fn walk_fixture(seed: u64, economy: ChainEconomy, roster: &ChainRoster) -> Self {
        let apostate = roster.get("Apostate").expect("walk fixture hero Apostate");
        let caster = roster.get("Caster").expect("walk fixture hero Caster");
        let famine = roster.get("Famine").expect("walk fixture hero Famine");
        let vixen = roster.get("Vixen").expect("walk fixture hero Vixen");
        let spore = roster.get("Spore").expect("walk fixture hero Spore");

        let mut caster_pair = ChainUnit::from_hero(caster);
        caster_pair
            .apply_single_stack(caster)
            .expect("second Caster copy forms pair");

        Self {
            economy,
            floor: 1,
            gold: economy.starting_gold,
            offers: vec![
                Some(ChainOffer {
                    hero: caster.clone(),
                    frozen: false,
                }),
                Some(ChainOffer {
                    hero: vixen.clone(),
                    frozen: false,
                }),
                Some(ChainOffer {
                    hero: spore.clone(),
                    frozen: false,
                }),
            ],
            team: vec![
                ChainUnit::from_hero(apostate),
                caster_pair,
                ChainUnit::from_hero(famine),
            ],
            is_walk_fixture: true,
            seed,
            roll: 1,
        }
    }

    pub fn eligible<'a>(&self, roster: &'a ChainRoster) -> Vec<&'a ChainHero> {
        roster
            .heroes
            .iter()
            .filter(|h| self.economy.is_tier_unlocked(h.tier, self.floor))
            .collect()
    }

    /// Uniform draw with replacement over all eligible heroes for `self.floor`.
    /// No color weighting, no family slot, no hidden bias.
    pub fn fill_uniform(&mut self, roster: &ChainRoster) {
        let target_len = self.economy.offer_count_for_floor(self.floor);
        self.offers.resize(target_len, None);
        let eligible = self.eligible(roster);
        assert!(
            !eligible.is_empty(),
            "chains roster must have at least one hero unlocked on floor {}",
            self.floor
        );
        let mut rng = Rng::derive(self.seed, self.floor as u64, self.roll);
        self.roll += 1;
        for slot in &mut self.offers {
            if slot.as_ref().is_some_and(|o| o.frozen) {
                continue;
            }
            let idx = rng.gen_range(eligible.len());
            *slot = Some(ChainOffer {
                hero: eligible[idx].clone(),
                frozen: false,
            });
        }
    }

    pub fn advance(&mut self, roster: &ChainRoster) {
        self.floor += 1;
        self.gold += self.economy.income_for_floor(self.floor);
        self.roll = 0;
        self.fill_uniform(roster);
    }

    /// Rerolls are always paid (`economy.reroll_cost`), even on floor 1 opening.
    pub fn reroll_price(&self) -> u32 {
        self.economy.reroll_cost
    }

    fn min_recruit_price(&self, roster: &ChainRoster) -> u32 {
        self.eligible(roster)
            .into_iter()
            .map(|h| self.economy.buy_price(h.tier))
            .min()
            .unwrap_or(3)
    }

    pub fn can_reroll(&self, roster: &ChainRoster) -> bool {
        let reserve = if self.team.is_empty() {
            self.min_recruit_price(roster)
        } else {
            0
        };
        self.gold >= self.reroll_price() + reserve
            && self
                .offers
                .iter()
                .any(|o| o.as_ref().is_none_or(|o| !o.frozen))
    }

    pub fn reroll(&mut self, roster: &ChainRoster) -> bool {
        if !self.can_reroll(roster) {
            return false;
        }
        self.gold -= self.reroll_price();
        self.fill_uniform(roster);
        true
    }

    pub fn freeze(&mut self, offer: usize) -> bool {
        let Some(Some(o)) = self.offers.get_mut(offer) else {
            return false;
        };
        o.frozen = !o.frozen;
        true
    }

    pub fn offer_price(&self, offer: usize, stack: Option<usize>) -> Option<u32> {
        let o = self.offers.get(offer)?.as_ref()?;
        Some(if stack.is_some() {
            self.economy.stack_price(o.hero.tier)
        } else {
            self.economy.buy_price(o.hero.tier)
        })
    }

    pub fn can_buy(&self, offer: usize, stack: Option<usize>) -> bool {
        let Some(Some(o)) = self.offers.get(offer) else {
            return false;
        };
        let Some(cost) = self.offer_price(offer, stack) else {
            return false;
        };
        if self.gold < cost {
            return false;
        }
        match stack {
            Some(target_idx) => self
                .team
                .get(target_idx)
                .is_some_and(|u| u.can_accept_single_stack(&o.hero)),
            None => true,
        }
    }

    pub fn stack_targets_for_offer(&self, offer: usize) -> Vec<usize> {
        let Some(Some(o)) = self.offers.get(offer) else {
            return Vec::new();
        };
        self.team
            .iter()
            .enumerate()
            .filter_map(|(idx, u)| u.can_accept_single_stack(&o.hero).then_some(idx))
            .collect()
    }

    pub fn buy(&mut self, offer: usize, stack: Option<usize>) -> Result<(), String> {
        let Some(Some(o)) = self.offers.get(offer) else {
            return Err("Offer slot is empty".into());
        };
        let hero = o.hero.clone();
        let cost = if stack.is_some() {
            self.economy.stack_price(hero.tier)
        } else {
            self.economy.buy_price(hero.tier)
        };
        if self.gold < cost {
            return Err("Not enough gold".into());
        }
        if let Some(target_idx) = stack {
            let Some(unit) = self.team.get_mut(target_idx) else {
                return Err("Target unit index out of range".into());
            };
            unit.apply_single_stack(&hero)?;
        } else {
            self.team.insert(0, ChainUnit::from_hero(&hero));
        }
        self.offers[offer] = None;
        self.gold -= cost;
        Ok(())
    }

    pub fn sell_price(&self, unit: usize) -> Option<u32> {
        (unit < self.team.len()).then_some(self.economy.sell_refund)
    }

    pub fn can_sell(&self, unit: usize, roster: &ChainRoster) -> bool {
        if unit >= self.team.len() {
            return false;
        }
        if self.team.len() > 1 {
            return true;
        }
        let after_gold = self.gold + self.economy.sell_refund;
        self.offers
            .iter()
            .flatten()
            .any(|o| self.economy.buy_price(o.hero.tier) <= after_gold)
            || (!self.offers.is_empty()
                && after_gold >= self.min_recruit_price(roster) + self.reroll_price())
    }

    pub fn sell(&mut self, unit: usize, roster: &ChainRoster) -> Result<(), String> {
        if !self.can_sell(unit, roster) {
            return Err("Cannot sell your last unit without enough gold to recruit".into());
        }
        self.gold += self.economy.sell_refund;
        self.team.remove(unit);
        Ok(())
    }

    pub fn reorder(&mut self, from: usize, to: usize) -> Result<(), String> {
        if from >= self.team.len() || to >= self.team.len() {
            return Err("Reorder index out of range".into());
        }
        if from != to {
            let u = self.team.remove(from);
            self.team.insert(to, u);
        }
        Ok(())
    }

    pub fn can_stack_team(&self, from: usize, to: usize) -> bool {
        from != to
            && from < self.team.len()
            && to < self.team.len()
            && self.team[to].can_accept_team_stack(&self.team[from])
    }

    pub fn stack_team(&mut self, from: usize, to: usize) -> Result<(), String> {
        if from == to || from >= self.team.len() || to >= self.team.len() {
            return Err("Invalid stack indices".into());
        }
        let source = self.team[from].clone();
        self.team[to].apply_team_stack(&source)?;
        self.team.remove(from);
        Ok(())
    }

    pub fn can_fuse(&self, left: usize, right: usize) -> bool {
        left != right
            && left < self.team.len()
            && right < self.team.len()
            && ChainUnit::can_fuse(&self.team[left], &self.team[right])
    }

    pub fn fusion_partners(&self, unit: usize) -> Vec<usize> {
        if unit >= self.team.len() {
            return Vec::new();
        }
        self.team
            .iter()
            .enumerate()
            .filter_map(|(idx, other)| {
                (idx != unit && ChainUnit::can_fuse(&self.team[unit], other)).then_some(idx)
            })
            .collect()
    }

    pub fn fuse(
        &mut self,
        left: usize,
        right: usize,
        choice: ChainFusionChoice,
    ) -> Result<(), String> {
        if left == right || left >= self.team.len() || right >= self.team.len() {
            return Err("Invalid fusion indices".into());
        }
        let fused = ChainUnit::fuse(&self.team[left], &self.team[right], choice)?;
        self.team[left] = fused;
        self.team.remove(right);
        Ok(())
    }

    pub fn apply_action(
        &mut self,
        action: ChainShopAction,
        roster: &ChainRoster,
    ) -> Result<(), String> {
        match action {
            ChainShopAction::Buy { offer, stack } => self.buy(offer, stack),
            ChainShopAction::Reroll => {
                if !self.reroll(roster) {
                    Err("Cannot reroll".into())
                } else {
                    Ok(())
                }
            }
            ChainShopAction::Freeze { offer } => {
                if !self.freeze(offer) {
                    Err("Offer slot is empty".into())
                } else {
                    Ok(())
                }
            }
            ChainShopAction::Sell { unit } => self.sell(unit, roster),
            ChainShopAction::Reorder { from, to } => self.reorder(from, to),
            ChainShopAction::StackTeam { from, to } => self.stack_team(from, to),
            ChainShopAction::Fuse {
                left,
                right,
                choice,
            } => self.fuse(left, right, choice),
        }
    }

    pub fn redacted(&self) -> Self {
        let mut copy = self.clone();
        copy.seed = 0;
        copy
    }
}
