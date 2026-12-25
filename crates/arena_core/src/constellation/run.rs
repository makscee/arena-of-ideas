//! Opt-in local constellation playtest. No online actions, legacy save
//! fallback or guided offers. A caller supplies the approved pool explicitly.
//! Store save() only under SAVE_KEY, separate from standalone recordings.
use super::{
    graph::{Fusion, Unit},
    *,
};
pub use crate::chains::ChainFight as Fight;
use crate::{
    chains::{DEFAULT_SEED_HEIGHT, FLOOR_BOSS_MIN},
    duel::CAPACITY,
    rng::Rng,
};

mod shop;
pub use shop::*;
mod replay;
pub use replay::Record;
use replay::assign_ids;

pub const SAVE_KEY: &str = "arena.constellation.run.v1";
pub const REPLAY_KEY: &str = "arena.constellation.replay.v1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Roster,
    Format,
    Phase,
    Slot,
    Gold,
    Unavailable,
    Lineup,
    Graph(graph::Error),
    Combat(combat::Error),
}

impl From<graph::Error> for Error {
    fn from(e: graph::Error) -> Self {
        Self::Graph(e)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Shop,
    Battle,
    Over,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Shop(Edit),
    Fight(Fight),
    Settle,
    NewRun(u64),
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Floor {
    boss: Option<Vec<Unit>>,
    challengers: Vec<Vec<Unit>>,
}

// Play an ordinary sequence of shops. Only use gold actually earned and
// offers actually drawn. No guaranteed hero, Ghosts or old tower data.
fn seed_tower(pool: &Pool, seed: u64) -> Result<Vec<Floor>, Error> {
    let mut shop = Shop::new(Rng::derive(seed, 0, 0).next_u64(), pool);
    let mut floors = vec![];
    for floor in 1..=DEFAULT_SEED_HEIGHT {
        if floor > 1 {
            shop.advance(pool);
        }
        for i in 0..shop.offers.len() {
            if shop.purchase(i).is_some_and(|p| p.price <= shop.gold) {
                shop.edit(pool, &Edit::Buy(i))?;
            }
        }
        let line = shop.active().to_vec();
        floors.push(Floor {
            boss: (floor >= FLOOR_BOSS_MIN).then(|| line.clone()),
            challengers: vec![line],
        });
    }
    Ok(floors)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Run {
    pool: Pool,
    seed: u64,
    language: String,
    actions: Vec<Action>,
    shop: Shop,
    tower: Vec<Floor>,
    rng: Rng,
    lives: u32,
    recoveries: u32,
    streak: u32,
    phase: Phase,
    last: Option<Record>,
    beat: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    format: String,
    pool: serde_json::Value,
    seed: u64,
    language: String,
    actions: Vec<Action>,
    beat: usize,
}

impl Run {
    /// Entry for the playtest host. Ordinary launches must not even probe
    /// storage. A failed restore leaves the original bytes for the caller.
    pub fn open_local(
        enabled: bool,
        pool: Pool,
        seed: u64,
        language: impl Into<String>,
        read: impl FnOnce(&str) -> Option<String>,
    ) -> Result<Option<Self>, Error> {
        if !enabled {
            return Ok(None);
        }
        match read(SAVE_KEY) {
            Some(data) => Self::load(pool, &data),
            None => Self::start(pool, seed, language),
        }
        .map(Some)
    }

    /// Explicit fresh run and tower, including a full playtest reset.
    pub fn start(pool: Pool, seed: u64, language: impl Into<String>) -> Result<Self, Error> {
        Ok(Self {
            shop: Shop::new(seed, &pool),
            tower: seed_tower(&pool, seed)?,
            pool,
            seed,
            language: language.into(),
            actions: vec![],
            rng: Rng::derive(seed, 1, 1),
            lives: 4,
            recoveries: 0,
            streak: 0,
            phase: Phase::Shop,
            last: None,
            beat: 0,
        })
    }

    pub fn language(&self) -> &str {
        &self.language
    }
    pub fn set_language(&mut self, language: impl Into<String>) {
        self.language = language.into();
    }
    pub fn shop(&self) -> &Shop {
        &self.shop
    }
    pub fn lives(&self) -> u32 {
        self.lives
    }
    pub fn recoveries(&self) -> u32 {
        self.recoveries
    }
    pub fn streak(&self) -> u32 {
        self.streak
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn height(&self) -> u32 {
        self.tower.len() as u32
    }
    pub fn crown(&self) -> &[Unit] {
        self.tower.last().unwrap().boss.as_deref().unwrap()
    }
    pub fn can_challenge(&self) -> bool {
        self.phase == Phase::Shop
            && self.shop.floor >= FLOOR_BOSS_MIN
            && self.shop.floor < self.height()
    }

    /// Seeking a previous fight from a later shop never settles it again.
    pub fn last(&self) -> Option<&Record> {
        self.last.as_ref()
    }
    pub fn beat(&self) -> usize {
        self.beat
    }
    pub fn seek(&mut self, index: usize) -> Result<(), Error> {
        self.last().and_then(|r| r.at(index)).ok_or(Error::Slot)?;
        self.beat = index;
        Ok(())
    }

    pub fn apply(&mut self, action: Action) -> Result<(), Error> {
        match (&action, self.phase) {
            (Action::Shop(edit), Phase::Shop) => self.shop.edit(&self.pool, edit)?,
            (Action::Fight(fight), Phase::Shop) => self.fight(*fight)?,
            (Action::Settle, Phase::Battle) => self.settle(),
            (Action::NewRun(seed), Phase::Over) => {
                self.shop = Shop::new(*seed, &self.pool);
                self.rng = Rng::derive(*seed, 1, 1);
                self.lives = 4;
                self.recoveries = 0;
                self.streak = 0;
                self.phase = Phase::Shop;
                self.last = None;
                self.beat = 0;
            }
            _ => return Err(Error::Phase),
        }
        self.actions.push(action);
        Ok(())
    }

    fn fight(&mut self, fight: Fight) -> Result<(), Error> {
        let floor = self.shop.floor;
        let entry = &self.tower[floor as usize - 1];
        let mut rng = self.rng;
        let enemy = match fight {
            Fight::Climb if floor < self.height() => {
                &entry.challengers[rng.gen_range(entry.challengers.len())]
            }
            Fight::Boss if self.can_challenge() => entry.boss.as_ref().unwrap(),
            Fight::Champion if floor == self.height() => self.crown(),
            _ => return Err(Error::Unavailable),
        };
        let team = self.shop.active().to_vec();
        let record = Record::play(
            &self.pool,
            floor,
            fight,
            ReplayId(self.actions.len() as u32 + 1),
            rng.next_u64(),
            [team.clone(), enemy.to_vec()],
        )?;
        self.tower[floor as usize - 1].challengers.push(team);
        self.rng = rng;
        self.last = Some(record);
        self.beat = 0;
        self.phase = Phase::Battle;
        Ok(())
    }

    fn settle(&mut self) {
        let record = self.last.as_ref().unwrap();
        let win = record.report().winner == Some(0);
        self.phase = Phase::Over;
        if record.fight() != Fight::Climb {
            if win {
                let team = record.teams()[0].clone();
                if record.fight() == Fight::Champion {
                    self.tower.push(Floor {
                        boss: Some(team.clone()),
                        challengers: vec![team],
                    });
                } else {
                    self.tower[self.shop.floor as usize - 1].boss = Some(team);
                }
            }
            return;
        }
        if win {
            self.streak += 1;
            if self.recoveries > 0 && self.lives < 4 {
                self.lives += 1;
                self.recoveries -= 1;
            }
        } else {
            self.streak = 0;
            self.lives -= 1;
            if self.lives == 0 {
                return;
            }
        }
        self.shop.advance(&self.pool);
        if self.shop.floor.is_multiple_of(5) {
            self.recoveries += 1;
        }
        self.phase = Phase::Shop;
    }

    // Rebuild using the same ordered pool and checked actions. A save cannot
    // inject gold, a winner, a tower lineup or a second unspent triple.
    pub fn save(&self) -> String {
        serde_json::to_string(&Save {
            format: SAVE_KEY.into(),
            pool: serde_json::to_value(&self.pool).unwrap(),
            seed: self.seed,
            language: self.language.clone(),
            actions: self.actions.clone(),
            beat: self.beat,
        })
        .unwrap()
    }

    pub fn load(pool: Pool, data: &str) -> Result<Self, Error> {
        let saved: Save = serde_json::from_str(data).map_err(|_| Error::Format)?;
        if saved.format != SAVE_KEY {
            return Err(Error::Format);
        }
        if saved.pool != serde_json::to_value(&pool).unwrap() {
            return Err(Error::Roster);
        }
        let mut run = Self::start(pool, saved.seed, saved.language)?;
        for action in saved.actions {
            run.apply(action)?;
        }
        if saved.beat != 0 {
            run.seek(saved.beat)?;
        }
        Ok(run)
    }
}

#[cfg(test)]
mod tests;
