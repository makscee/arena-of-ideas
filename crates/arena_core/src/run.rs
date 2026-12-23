//! A local season lives across runs. Only submitted lineups enter its pool.
use crate::{
    duel::{Round, Teams, Unit},
    rng::Rng,
    shop::{Economy, Shop, lineup},
};
use serde::{Deserialize, Serialize};

const SEEDED_TOWER_JSON: &str = include_str!("../../../game/assets/data/seed_tower.json");
const SEEDED_TOWER_10_JSON: &str = include_str!("../../../game/assets/data/seed_tower_10.json");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Floor {
    pub boss: Option<Vec<Unit>>,
    pub challengers: Vec<Vec<Unit>>,
}

fn default_initial_enemies() -> Vec<Vec<Unit>> {
    // aaa319acf:server/src/migration.rs. Ghost stays out of HeroPool.
    let stats = crate::duel::Creature {
        power: 0,
        health: 1,
    };
    let ghost = crate::fusion::FusedUnit::custom("Ghost", stats, vec![], vec![], vec![]);
    (1..=3)
        .map(|n| {
            (0..n)
                .map(|art| Unit::from_fused(art, ghost.clone()))
                .collect()
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tower {
    floors: Vec<Floor>,
    #[serde(skip, default = "default_initial_enemies")]
    initial: Vec<Vec<Unit>>,
}

impl Tower {
    /// Construct a fresh tower from starter encounters (e.g. 1, 2, 3 Ghosts).
    /// Starter floors have no claimable floor boss; only the summit of an
    /// unclaimed tower can be challenged via `Final Battle`.
    pub fn new(initial: Vec<Vec<Unit>>) -> Self {
        assert!(!initial.is_empty() && initial.iter().all(|t| !t.is_empty()));
        Self {
            floors: initial
                .iter()
                .map(|_| Floor {
                    boss: None,
                    challengers: vec![],
                })
                .collect(),
            initial,
        }
    }

    /// Construct a tower from explicit starter encounters and full floor data.
    pub fn from_floors(initial: Vec<Vec<Unit>>, floors: Vec<Floor>) -> Self {
        assert!(!initial.is_empty() && initial.iter().all(|t| !t.is_empty()));
        assert!(floors.len() >= initial.len());
        assert!(
            floors
                .iter()
                .all(|f| f.boss.as_ref().is_none_or(|b| !b.is_empty()))
        );
        Self { floors, initial }
    }

    /// Load the pre-seeded development tower embedded from `game/assets/data/seed_tower.json`.
    /// Falls back to an empty starter tower if the embedded file is blank.
    pub fn seeded() -> Self {
        let trimmed = SEEDED_TOWER_JSON.trim();
        if trimmed.is_empty() {
            return Self::default();
        }
        Self::from_json(trimmed).expect("valid embedded seed_tower.json")
    }

    /// Load the 10-floor bot-seeded launch tower embedded from `game/assets/data/seed_tower_10.json`.
    pub fn seeded_10() -> Self {
        let trimmed = SEEDED_TOWER_10_JSON.trim();
        if trimmed.is_empty() {
            return Self::default();
        }
        Self::from_json(trimmed).expect("valid embedded seed_tower_10.json")
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        let tower: Self = serde_json::from_str(json).map_err(|e| format!("parse tower: {e}"))?;
        if tower.initial.is_empty() || tower.initial.iter().any(Vec::is_empty) {
            return Err("tower initial encounters must be non-empty".into());
        }
        if tower.floors.len() < tower.initial.len() {
            return Err("tower has fewer floors than initial encounters".into());
        }
        for (idx, floor) in tower.floors.iter().enumerate() {
            if idx < tower.initial.len() && floor.boss.is_some() {
                return Err(format!("starter floor {} must not have a floor boss", idx + 1));
            }
            if floor.boss.as_ref().is_some_and(Vec::is_empty) {
                return Err(format!("floor {} has an empty boss team", idx + 1));
            }
            if floor.challengers.iter().any(Vec::is_empty) {
                return Err(format!("floor {} has an empty challenger team", idx + 1));
            }
        }
        Ok(tower)
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| format!("serialize tower: {e}"))
    }

    pub fn height(&self) -> u32 {
        self.floors.len() as u32
    }

    pub fn initial_len(&self) -> u32 {
        self.initial.len() as u32
    }

    /// True if `floor` (1-indexed) has a real player/bot-claimed floor boss
    /// that can be challenged via Boss Battle. Starter ghost floors never do.
    pub fn has_boss(&self, floor: u32) -> bool {
        let Some(i) = floor.checked_sub(1).map(|n| n as usize) else {
            return false;
        };
        self.floors.get(i).is_some_and(|f| f.boss.is_some())
    }

    pub fn boss(&self, floor: u32) -> Option<&[Unit]> {
        let i = floor.checked_sub(1)? as usize;
        self.floors.get(i)?.boss.as_deref()
    }

    pub fn challengers(&self, floor: u32) -> &[Vec<Unit>] {
        let Some(i) = floor.checked_sub(1).map(|n| n as usize) else {
            return &[];
        };
        self.floors
            .get(i)
            .map_or(&[], |f| f.challengers.as_slice())
    }

    pub fn initial_enemy(&self, floor: u32) -> Option<&[Unit]> {
        let i = floor.checked_sub(1)? as usize;
        self.initial.get(i).map(Vec::as_slice)
    }

    pub fn floors(&self) -> &[Floor] {
        &self.floors
    }

    pub fn floors_mut(&mut self) -> &mut [Floor] {
        &mut self.floors
    }

    pub fn crown(&self) -> &[Unit] {
        let top = self.floors.len() - 1;
        self.floors[top]
            .boss
            .as_deref()
            .unwrap_or_else(|| &self.initial[top])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fight {
    Climb,
    Boss,
    Champion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
enum Phase {
    Shopping,
    Fighting(Fight, Vec<Unit>),
    Over,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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

    pub fn is_shopping(&self) -> bool {
        matches!(self.phase, Phase::Shopping)
    }

    pub fn fight(&self) -> Option<Fight> {
        if let Phase::Fighting(f, _) = self.phase {
            Some(f)
        } else {
            None
        }
    }

    pub fn pending_fight(&self) -> Option<(Fight, &[Unit])> {
        if let Phase::Fighting(f, team) = &self.phase {
            Some((*f, team.as_slice()))
        } else {
            None
        }
    }

    /// Server-authoritative transition from `Shopping` into `Fighting`,
    /// returning the submitted lineup and deterministic battle seed.
    pub fn begin_online_fight(&mut self, fight: Fight) -> Option<(Vec<Unit>, u32)> {
        if !matches!(self.phase, Phase::Shopping) || self.shop.team.is_empty() {
            return None;
        }
        let team = lineup(&self.shop.team);
        let seed = self.rng.next_u32();
        self.phase = Phase::Fighting(fight, team.clone());
        Some((team, seed))
    }

    /// Shared run-state transition after a fight settles (used by both offline
    /// and online modes so lives, recovery, streak, and floor progression stay identical).
    fn apply_settlement(&mut self, fight: Fight, result: ResultKind) {
        let win = result == ResultKind::Win;
        if fight != Fight::Climb {
            self.phase = Phase::Over;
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
                self.phase = Phase::Over;
                return;
            }
        }
        self.shop.advance();
        if self.shop.floor.is_multiple_of(5) {
            self.recoveries += 1;
        }
        self.phase = Phase::Shopping;
    }

    /// Server-authoritative settlement of an active fight. Returns
    /// `(fight_kind, submitted_team, won)`.
    pub fn settle_online(&mut self, result: ResultKind) -> Option<(Fight, Vec<Unit>, bool)> {
        let Phase::Fighting(fight, team) = &self.phase else {
            return None;
        };
        let fight = *fight;
        let team = team.clone();
        let win = result == ResultKind::Win;
        self.apply_settlement(fight, result);
        Some((fight, team, win))
    }

    /// Copy safe to send to a browser client without leaking server RNG seeds.
    pub fn redacted_for_client(&self) -> Self {
        let mut copy = self.clone();
        copy.shop = self.shop.redacted();
        copy.rng = Rng::new(1);
        copy
    }

    pub fn submit(&mut self, tower: &mut Tower, boss: bool) -> Option<(Teams, u32)> {
        if !matches!(self.phase, Phase::Shopping) || self.shop.team.is_empty() {
            return None;
        }
        let floor = self.shop.floor;
        let i = floor as usize - 1;
        if i >= tower.floors.len() {
            return None;
        }
        let summit = floor == tower.height();
        let fight = if summit {
            Fight::Champion
        } else if boss {
            tower.floors[i].boss.as_ref()?;
            Fight::Boss
        } else {
            Fight::Climb
        };
        let enemy = match fight {
            Fight::Champion => tower.crown().to_vec(),
            Fight::Boss => tower.floors[i].boss.clone()?,
            Fight::Climb => tower.initial.get(i).cloned().unwrap_or_else(|| {
                let entry = &tower.floors[i];
                if entry.challengers.is_empty() {
                    entry
                        .boss
                        .clone()
                        .expect("non-initial floor has boss or challengers")
                } else {
                    entry.challengers[self.rng.gen_range(entry.challengers.len())].clone()
                }
            }),
        };
        let team = lineup(&self.shop.team);
        if i >= tower.initial.len() {
            tower.floors[i].challengers.push(team.clone());
        }
        self.phase = Phase::Fighting(fight, team.clone());
        Some(([team, enemy], self.rng.next_u32()))
    }

    pub fn settle(&mut self, tower: &mut Tower, result: ResultKind) -> bool {
        let Phase::Fighting(fight, team) = &self.phase else {
            return false;
        };
        let fight = *fight;
        let team = team.clone();
        let win = result == ResultKind::Win;
        if fight != Fight::Climb && win {
            match fight {
                Fight::Champion => tower.floors.push(Floor {
                    boss: Some(team),
                    challengers: vec![],
                }),
                Fight::Boss => tower.floors[self.shop.floor as usize - 1].boss = Some(team),
                Fight::Climb => unreachable!(),
            }
        }
        self.apply_settlement(fight, result);
        true
    }
}

impl Default for Tower {
    fn default() -> Self {
        Self::new(default_initial_enemies())
    }
}
