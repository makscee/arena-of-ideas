use super::*;
use crate::chains::{ChainEconomy, shop::Purchase};
use std::collections::BTreeSet;

/// Supply an ordered pool of (tier, single-copy template) pairs. Template
/// IDs are local. Only the exact body key identifies a shop duplicate.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Pool {
    pub(super) entries: Vec<(u8, Unit)>,
    economy: ChainEconomy,
}

impl Pool {
    pub fn new(entries: Vec<(u8, Unit)>, tier_floors: [u32; 4]) -> Result<Self, Error> {
        let economy = ChainEconomy {
            tier_floors,
            ..Default::default()
        };
        let mut keys = BTreeSet::new();
        for (tier, u) in &entries {
            u.validate()?;
            if !(1..=4).contains(tier)
                || !keys.insert(&u.body.hero)
                || u.body.health == 0
                || u.donors.len() != 1
                || u.donors[0].copies != 1
                || u.graph.nodes[1].amount == 0
                || (u.graph.nodes[0].key == "strike"
                    && u.graph.nodes[1].key == "shield"
                    && u.graph.nodes[1].parent.unwrap().1 == Direction::Up)
            {
                return Err(Error::Roster);
            }
        }
        let pool = Self { entries, economy };
        if pool.eligible(1).next().is_none() {
            return Err(Error::Roster);
        }
        Ok(pool)
    }

    fn eligible(&self, floor: u32) -> impl Iterator<Item = &(u8, Unit)> {
        self.entries
            .iter()
            .filter(move |(tier, _)| self.economy.is_tier_unlocked(*tier, floor))
    }

    fn template(&self, key: &str, floor: u32) -> Result<&Unit, Error> {
        self.eligible(floor)
            .find(|(_, u)| u.body.hero == key)
            .map(|(_, u)| u)
            .ok_or(Error::Roster)
    }

    /// Check imported, pre-combat lineups before they can become replay input.
    /// Fused abilities can move, but their donors, levels and IDs move with them.
    pub(super) fn validate_team(&self, team: &[Unit], floor: u32) -> Result<(), Error> {
        let mut heroes = BTreeSet::new();
        let mut owners = BTreeSet::new();
        let mut ids = BTreeSet::new();
        if team.is_empty() || team.len() > CAPACITY {
            return Err(Error::Lineup);
        }
        for u in team {
            u.validate()?;
            let base = self.template(&u.body.hero, floor)?;
            let root = &u.graph.nodes[0];
            let original = &base.graph.nodes[0];
            if u.body != base.body
                || root.key != original.key
                || root.amount != original.amount
                || !owners.insert(u.graph.owner)
                || u.graph.nodes.iter().any(|n| !ids.insert(n.id))
                || (u.donors.len() == 1
                    && u.graph.nodes[1].parent.unwrap().1 != base.graph.nodes[1].parent.unwrap().1)
            {
                return Err(Error::Lineup);
            }
            for d in &u.donors {
                let origin = &self.template(&d.hero, floor)?.graph.nodes[1];
                let node = u.graph.nodes.iter().find(|n| n.id == d.node).unwrap();
                if !heroes.insert(&d.hero)
                    || node.key != origin.key
                    || Some(node.amount) != origin.amount.checked_add(d.copies - 1)
                {
                    return Err(Error::Lineup);
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Offer {
    pub tier: u8,
    pub unit: Unit,
    pub frozen: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    Buy(usize),
    Freeze(usize),
    Reroll,
    Sell(usize),
    Reorder {
        from: usize,
        to: usize,
    },
    /// Use the selected graph from the editor. Reconstruct the result from
    /// the current parents so stale drafts cannot undo a stack or swap a body.
    Fuse {
        left: usize,
        right: usize,
        graph: Graph,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shop {
    pub floor: u32,
    pub gold: u32,
    pub offers: Vec<Option<Offer>>,
    pub team: Vec<Unit>,
    seed: u64,
    roll: u64,
    next: u32,
    economy: ChainEconomy,
}

impl Shop {
    pub(super) fn new(seed: u64, pool: &Pool) -> Self {
        let mut shop = Self {
            floor: 1,
            gold: pool.economy.starting_gold,
            team: vec![],
            offers: vec![],
            seed,
            roll: 0,
            next: 1,
            economy: pool.economy,
        };
        shop.fill(pool);
        shop
    }

    pub fn active(&self) -> &[Unit] {
        &self.team[..self.team.len().min(CAPACITY)]
    }

    pub fn reserve(&self) -> &[Unit] {
        &self.team[self.active().len()..]
    }

    fn fill(&mut self, pool: &Pool) {
        let entries: Vec<_> = pool.eligible(self.floor).collect();
        let mut rng = Rng::derive(self.seed, self.floor.into(), self.roll);
        self.roll += 1;
        self.offers
            .resize(self.economy.offer_count_for_floor(self.floor), None);
        for slot in &mut self.offers {
            if !slot.as_ref().is_some_and(|o| o.frozen) {
                let (tier, unit) = entries[rng.gen_range(entries.len())];
                *slot = Some(Offer {
                    tier: *tier,
                    unit: unit.clone(),
                    frozen: false,
                });
            }
        }
    }

    pub(super) fn advance(&mut self, pool: &Pool) {
        self.floor += 1;
        self.gold += self.economy.income_for_floor(self.floor);
        self.roll = 0;
        self.fill(pool);
    }

    pub fn purchase(&self, slot: usize) -> Option<Purchase> {
        let o = self.offers.get(slot)?.as_ref()?;
        for (index, u) in self.team.iter().enumerate() {
            if let Some(d) = u.donor(&o.unit.body.hero) {
                return Some(Purchase {
                    target: Some(index),
                    price: self.economy.stack_price(o.tier),
                    unlocks_fusion: d.copies == 2,
                });
            }
        }
        Some(Purchase {
            target: None,
            price: self.economy.buy_price(o.tier),
            unlocks_fusion: false,
        })
    }

    pub fn can_reroll(&self) -> bool {
        let keep = if self.team.is_empty() {
            self.economy.buy_price(1)
        } else {
            0
        };
        self.gold >= keep + self.economy.reroll_cost
            && self
                .offers
                .iter()
                .any(|s| s.as_ref().is_none_or(|o| !o.frozen))
    }

    pub fn can_sell(&self, index: usize) -> bool {
        let gold = self.gold + self.economy.sell_refund;
        index < self.team.len()
            && (self.team.len() > 1
                || self
                    .offers
                    .iter()
                    .flatten()
                    .any(|o| gold >= self.economy.buy_price(o.tier))
                || gold >= self.economy.buy_price(1) + self.economy.reroll_cost)
    }

    pub fn draft(&self, left: usize, right: usize) -> Result<Fusion, Error> {
        let get = |i: usize| self.team.get(i).ok_or(Error::Slot);
        Ok(Fusion::new(get(left)?, get(right)?)?)
    }

    pub(super) fn edit(&mut self, pool: &Pool, edit: &Edit) -> Result<(), Error> {
        match *edit {
            Edit::Buy(i) => {
                let p = self.purchase(i).ok_or(Error::Slot)?;
                if self.gold < p.price {
                    return Err(Error::Gold);
                }
                let unit = &self.offers[i].as_ref().unwrap().unit;
                if let Some(target) = p.target {
                    self.team[target].stack(&unit.body.hero)?;
                } else {
                    let mut recruit = unit.clone();
                    assign_ids(&mut recruit, &mut self.next)?;
                    let at = if self.team.len() < CAPACITY {
                        0
                    } else {
                        self.team.len()
                    };
                    self.team.insert(at, recruit);
                }
                self.gold -= p.price;
                self.offers[i] = None;
            }
            Edit::Reroll => {
                if !self.can_reroll() {
                    return Err(Error::Unavailable);
                }
                self.gold -= self.economy.reroll_cost;
                self.fill(pool);
            }
            Edit::Freeze(i) => {
                let o = self
                    .offers
                    .get_mut(i)
                    .and_then(Option::as_mut)
                    .ok_or(Error::Slot)?;
                o.frozen = !o.frozen;
            }
            Edit::Sell(i) => {
                if !self.can_sell(i) {
                    return Err(Error::Unavailable);
                }
                self.team.remove(i);
                self.gold += self.economy.sell_refund;
            }
            Edit::Reorder { from, to } => {
                if from >= self.team.len() || to >= self.team.len() {
                    return Err(Error::Slot);
                }
                let unit = self.team.remove(from);
                self.team.insert(to, unit);
            }
            Edit::Fuse {
                left,
                right,
                ref graph,
            } => {
                let mut draft = self.draft(left, right)?;
                if graph.owner != draft.graph().owner {
                    draft.switch();
                }
                draft.clear();
                for node in graph.nodes.iter().skip(1) {
                    let (parent, direction) = node.parent.ok_or(Error::Lineup)?;
                    draft.place(node.id, parent, direction)?;
                }
                if draft.graph() != graph {
                    return Err(Error::Lineup);
                }
                self.team[left] = draft.confirm()?;
                self.team.remove(right);
            }
        }
        Ok(())
    }
}
