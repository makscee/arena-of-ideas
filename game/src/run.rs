//! A local season lives across runs. Only submitted lineups enter its pool.
use crate::{
    duel::{Round, Teams, Unit},
    rng::Rng,
    shop::{Economy, Shop, lineup},
};

#[derive(Debug)]
struct Floor {
    boss: Vec<Unit>,
    challengers: Vec<Vec<Unit>>,
}
#[derive(Debug)]
pub struct Tower {
    floors: Vec<Floor>,
    initial: Vec<Vec<Unit>>,
}
impl Tower {
    pub fn new(initial: Vec<Vec<Unit>>) -> Self {
        assert!(!initial.is_empty() && initial.iter().all(|t| !t.is_empty()));
        Self {
            floors: initial
                .iter()
                .map(|t| Floor {
                    boss: t.clone(),
                    challengers: vec![],
                })
                .collect(),
            initial,
        }
    }
    pub fn height(&self) -> u32 {
        self.floors.len() as u32
    }
    pub fn crown(&self) -> &[Unit] {
        &self.floors.last().unwrap().boss
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fight {
    Climb,
    Boss,
    Champion,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultKind {
    Win,
    Loss,
    Draw,
    Stalled,
}
impl ResultKind {
    pub fn from_round(round: &Round) -> Self {
        if round.stalled {
            return Self::Stalled;
        }
        match [0, 1].map(|s| round.after().living(s).next().is_some()) {
            [true, false] => Self::Win,
            [false, true] => Self::Loss,
            _ => Self::Draw,
        }
    }
}
#[derive(Debug)]
enum Phase {
    Shopping,
    Fighting(Fight, Vec<Unit>),
    Over,
}

#[derive(Debug)]
pub struct Run {
    pub shop: Shop,
    pub lives: u32,
    pub recoveries: u32,
    pub streak: u32,
    phase: Phase,
    rng: Rng,
}
impl Run {
    pub fn new(seed: u64, economy: Economy) -> Self {
        Self {
            shop: Shop::new(seed, economy),
            lives: 4,
            recoveries: 0,
            streak: 0,
            phase: Phase::Shopping,
            rng: Rng::derive(seed, 1, 1),
        }
    }
    pub fn over(&self) -> bool {
        matches!(self.phase, Phase::Over)
    }
    pub fn fight(&self) -> Option<Fight> {
        if let Phase::Fighting(f, _) = self.phase {
            Some(f)
        } else {
            None
        }
    }
    pub fn submit(&mut self, tower: &mut Tower, boss: bool) -> Option<(Teams, u32)> {
        if !matches!(self.phase, Phase::Shopping) || self.shop.team.is_empty() {
            return None;
        }
        let floor = self.shop.floor;
        let i = floor as usize - 1;
        let fight = if floor == tower.height() {
            Fight::Champion
        } else if boss {
            Fight::Boss
        } else {
            Fight::Climb
        };
        let entry = &mut tower.floors[i];
        let enemy = match fight {
            Fight::Boss | Fight::Champion => entry.boss.clone(),
            Fight::Climb => tower.initial.get(i).cloned().unwrap_or_else(|| {
                // A former summit has at least the team that first beat it.
                entry.challengers[self.rng.gen_range(entry.challengers.len())].clone()
            }),
        };
        let team = lineup(&self.shop.team);
        entry.challengers.push(team.clone());
        self.phase = Phase::Fighting(fight, team.clone());
        Some(([team, enemy], self.rng.next_u32()))
    }
    pub fn settle(&mut self, tower: &mut Tower, result: ResultKind) -> bool {
        let Phase::Fighting(fight, team) = &self.phase else {
            return false;
        };
        let win = result == ResultKind::Win;
        if *fight != Fight::Climb {
            if win {
                match fight {
                    Fight::Champion => tower.floors.push(Floor {
                        boss: team.clone(),
                        challengers: vec![],
                    }),
                    Fight::Boss => tower.floors[self.shop.floor as usize - 1].boss = team.clone(),
                    Fight::Climb => unreachable!(),
                }
            }
            self.phase = Phase::Over;
            return true;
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
                self.phase = Phase::Over;
                return true;
            }
        }
        self.shop.advance();
        if self.shop.floor.is_multiple_of(5) {
            self.recoveries += 1
        }
        self.phase = Phase::Shopping;
        true
    }
}

impl Default for Tower {
    fn default() -> Self {
        // aaa319acf:server/src/migration.rs. Ghost stays out of HeroPool.
        let stats = crate::duel::Creature {
            power: 0,
            health: 1,
        };
        let ghost = crate::fusion::FusedUnit::custom("Ghost", stats, vec![], vec![], vec![]);
        Self::new(
            (1..=3)
                .map(|n| {
                    (0..n)
                        .map(|art| Unit::from_fused(art, ghost.clone()))
                        .collect()
                })
                .collect(),
        )
    }
}
