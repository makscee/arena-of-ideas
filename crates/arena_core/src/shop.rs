//! Local Normal shop. Floor numbers start at one. Only the economy experiment
//! varies prices, first floors and per-hero weights.
use crate::{
    duel::{CAPACITY, Unit},
    fusion::{FusedUnit, FusionChoice},
    rng::Rng,
    tier_one::{Hero, HeroPool},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Economy {
    pub prices: [u32; 5],
    pub starts: [u32; 5],
    pub weights: [u32; 5],
}
impl Economy {
    pub fn weight(self, tier: u8, floor: u32) -> u32 {
        let i = tier as usize - 1;
        if floor >= self.starts[i] {
            self.weights[i]
        } else {
            0
        }
    }
    pub fn price(self, tier: u8) -> u32 {
        self.prices[tier as usize - 1]
    }
}
#[derive(Clone, Debug)]
pub struct Offer {
    pub hero: &'static Hero,
    pub frozen: bool,
}

#[derive(Serialize, Deserialize)]
struct OfferWire {
    hero: String,
    frozen: bool,
}

impl Serialize for Offer {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        OfferWire {
            hero: self.hero.name.clone(),
            frozen: self.frozen,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Offer {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = OfferWire::deserialize(deserializer)?;
        let hero = pool()
            .get(&wire.hero)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown offer hero {}", wire.hero)))?;
        Ok(Self {
            hero,
            frozen: wire.frozen,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shop {
    pub economy: Economy,
    pub floor: u32,
    pub gold: u32,
    pub free: u32,
    pub offers: Vec<Option<Offer>>,
    pub team: Vec<FusedUnit>,
    seed: u64,
    roll: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShopAction {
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
        choice: [i8; 3],
    },
}
fn pool() -> &'static HeroPool {
    HeroPool::default_pool()
}
fn houses(unit: &FusedUnit) -> impl Iterator<Item = &'static str> + '_ {
    unit.bases
        .iter()
        .map(|name| pool().get(name).unwrap().house.as_str())
}
pub fn matches(target: &FusedUnit, source: &Hero) -> bool {
    if target.is_fused() {
        houses(target).any(|h| h == source.house)
    } else {
        target.primary_base() == source.name
    }
}
pub fn lineup(units: &[FusedUnit]) -> Vec<Unit> {
    units
        .iter()
        .take(CAPACITY)
        .enumerate()
        .map(|(i, f)| Unit::from_fused(i, f.clone()))
        .collect()
}
impl Shop {
    pub fn new(seed: u64, economy: Economy) -> Self {
        let mut shop = Self {
            seed,
            economy,
            floor: 1,
            gold: 5,
            free: 2,
            offers: vec![],
            team: vec![],
            roll: 0,
        };
        shop.fill();
        shop
    }
    fn growth(&self) -> u32 {
        (self.floor - 1) * 34 / 100
    }
    pub fn advance(&mut self) {
        self.floor += 1;
        self.gold += (5 + self.growth()).min(7);
        self.free += 1;
        self.roll = 0;
        self.fill();
    }
    pub fn eligible(&self, family: bool) -> impl Iterator<Item = (&'static Hero, u32)> + '_ {
        pool().heroes().iter().filter_map(move |hero| {
            let weight = self.economy.weight(hero.tier, self.floor);
            (weight > 0
                && (!family
                    || self.team.is_empty()
                    || self.team.iter().flat_map(houses).any(|h| h == hero.house)))
            .then_some((hero, weight))
        })
    }
    fn fill(&mut self) {
        self.offers
            .resize((3 + self.growth()).min(6) as usize, None);
        let mut rng = Rng::derive(self.seed, self.floor as u64, self.roll);
        self.roll += 1;
        for i in 0..self.offers.len() {
            if self.offers[i].as_ref().is_some_and(|o| o.frozen) {
                continue;
            }
            let total = self.eligible(i == 0).map(|(_, w)| w).sum::<u32>();
            let mut n = rng.gen_range(total as usize) as u32;
            let hero = self
                .eligible(i == 0)
                .find_map(|(h, w)| {
                    if n < w {
                        Some(h)
                    } else {
                        n -= w;
                        None
                    }
                })
                .expect("unlocked shop pool");
            self.offers[i] = Some(Offer {
                hero,
                frozen: false,
            });
        }
    }
    pub fn opening(&self) -> bool {
        self.floor == 1 && self.team.is_empty()
    }
    pub fn reroll_price(&self) -> u32 {
        u32::from(!self.opening() && self.free == 0)
    }
    // In the local tower an empty team cannot fight or earn more gold.
    // Keep a route to the next battle even after selling the final unit.
    fn recruit_price(&self) -> u32 {
        self.eligible(false)
            .map(|(h, _)| self.economy.price(h.tier))
            .min()
            .unwrap()
    }
    pub fn can_reroll(&self) -> bool {
        let reserve = if self.team.is_empty() {
            self.recruit_price()
        } else {
            0
        };
        self.gold >= self.reroll_price() + reserve
            && self
                .offers
                .iter()
                .any(|o| o.as_ref().is_none_or(|o| !o.frozen))
    }
    pub fn reroll(&mut self) -> bool {
        if !self.can_reroll() {
            return false;
        }
        if !self.opening() {
            if self.free > 0 {
                self.free -= 1
            } else {
                self.gold -= 1
            }
        }
        self.fill();
        true
    }
    pub fn freeze(&mut self, i: usize) {
        if let Some(Some(o)) = self.offers.get_mut(i) {
            o.frozen = !o.frozen
        }
    }
    pub fn buy(&mut self, i: usize, stack: Option<usize>) -> bool {
        let Some(Some(o)) = self.offers.get(i) else {
            return false;
        };
        let cost = self.economy.price(o.hero.tier) - u32::from(stack.is_some());
        if self.gold < cost {
            return false;
        }
        if let Some(j) = stack {
            let Some(t) = self.team.get_mut(j) else {
                return false;
            };
            if !matches(t, o.hero) {
                return false;
            }
            t.add_xp(1)
        } else {
            // The original inserts at the front and permits extra shop units.
            self.team.insert(0, o.hero.to_fused());
        }
        self.offers[i] = None;
        self.gold -= cost;
        true
    }
    pub fn sell_price(&self, i: usize) -> u32 {
        self.team[i]
            .bases
            .iter()
            .map(|n| self.economy.price(pool().get(n).unwrap().tier))
            .max()
            .unwrap()
            - 2
    }
    pub fn can_sell(&self, i: usize) -> bool {
        if i >= self.team.len() {
            return false;
        }
        if self.team.len() > 1 {
            return true;
        }
        let gold = self.gold + self.sell_price(i);
        let refresh = u32::from(self.floor > 1 && self.free == 0);
        self.offers
            .iter()
            .flatten()
            .any(|o| self.economy.price(o.hero.tier) <= gold)
            || gold >= self.recruit_price() + refresh
    }
    pub fn sell(&mut self, i: usize) {
        if !self.can_sell(i) {
            return;
        }
        self.gold += self.sell_price(i);
        self.team.remove(i);
    }
    pub fn reorder(&mut self, i: usize, j: usize) {
        let u = self.team.remove(i);
        self.team.insert(j, u);
    }
    pub fn can_stack(&self, i: usize, j: usize) -> bool {
        i != j
            && !self.team[i].is_fused()
            && matches(
                &self.team[j],
                pool().get(self.team[i].primary_base()).unwrap(),
            )
    }
    pub fn stack(&mut self, i: usize, j: usize) -> bool {
        if !self.can_stack(i, j) {
            return false;
        }
        self.team[j].add_xp(1);
        self.team.remove(i);
        true
    }
    pub fn fuse(&mut self, i: usize, j: usize, choice: FusionChoice) -> Result<(), String> {
        if i == j {
            return Err("Choose two units".into());
        }
        if i >= self.team.len() || j >= self.team.len() {
            return Err("Unit index out of range".into());
        }
        let unit = FusedUnit::fuse_checked(&self.team[i], &self.team[j], choice)?;
        self.team[i] = unit;
        self.team.remove(j);
        Ok(())
    }

    pub fn apply_action(&mut self, action: ShopAction) -> Result<(), String> {
        match action {
            ShopAction::Buy { offer, stack } => {
                if !self.buy(offer, stack) {
                    return Err("Cannot buy or stack that offer".into());
                }
            }
            ShopAction::Reroll => {
                if !self.reroll() {
                    return Err("Cannot reroll".into());
                }
            }
            ShopAction::Freeze { offer } => {
                if self.offers.get(offer).and_then(|o| o.as_ref()).is_none() {
                    return Err("Offer slot is empty".into());
                }
                self.freeze(offer);
            }
            ShopAction::Sell { unit } => {
                if !self.can_sell(unit) {
                    return Err("Cannot sell that unit".into());
                }
                self.sell(unit);
            }
            ShopAction::Reorder { from, to } => {
                if from >= self.team.len() || to >= self.team.len() {
                    return Err("Reorder index out of range".into());
                }
                if from != to {
                    self.reorder(from, to);
                }
            }
            ShopAction::StackTeam { from, to } => {
                if from >= self.team.len() || to >= self.team.len() || !self.stack(from, to) {
                    return Err("Cannot stack those units".into());
                }
            }
            ShopAction::Fuse {
                left,
                right,
                choice,
            } => {
                let parsed = FusionChoice::from_i8(choice[0], choice[1], choice[2])?;
                self.fuse(left, right, parsed)?;
            }
        }
        Ok(())
    }

    pub fn redacted(&self) -> Self {
        let mut copy = self.clone();
        copy.seed = 0;
        copy
    }
}

pub const PLAYTEST: Economy = Economy {
    prices: [3; 5],
    starts: [1, 3, 5, 7, 9],
    weights: [1; 5],
};
