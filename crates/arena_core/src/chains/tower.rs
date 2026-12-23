//! Ability Chains Tower floor rules, run persistence, and battle replay schema
//! (`makscee/games#153`, `#154`, `#161`).
//!
//! Floor contract:
//! - Face submitted player/bot teams starting from **floor 1**. **No Ghosts** anywhere.
//! - Record and use player lineups on **floors 1 and 2** as well as higher floors.
//! - **Climb only on floors 1–2; Boss challenges first eligible on floor 3.**
//! - Growing summit, lives (4), and recoveries (floors 5, 10, 15, …) preserved.
use crate::{
    chains::{
        combat::{CausalEventRecord, simulate_chains},
        fusion::ChainUnit,
        roster::ChainRoster,
        shop::{ChainEconomy, ChainShop},
    },
    duel::CAPACITY,
    rng::Rng,
    run::ResultKind,
};
use serde::{Deserialize, Serialize};

/// First floor on which Boss challenges are eligible (`DESIGN.md`: climb-only on floors 1–2).
pub const FLOOR_BOSS_MIN: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChainFight {
    Climb,
    Boss,
    Champion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainFloor {
    /// Boss lineup defending this floor (always `None` on floors 1–2; eligible from floor 3).
    pub boss: Option<Vec<ChainUnit>>,
    /// Submitted player/bot lineups encountered on Climb (present from floor 1, never Ghosts).
    pub challengers: Vec<Vec<ChainUnit>>,
}

/// Shared Tower for Ability Chains (no Ghosts in normal play, seeding, or fallback).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainTower {
    floors: Vec<ChainFloor>,
}

impl ChainTower {
    /// Construct a tower from explicit seeded floors (must be non-empty, every floor must have
    /// at least one legal challenger or boss team, and floors 1–2 must not carry a claimable boss).
    pub fn from_floors(floors: Vec<ChainFloor>) -> Result<Self, String> {
        if floors.is_empty() {
            return Err("ChainTower must have at least one floor".into());
        }
        for (idx, floor) in floors.iter().enumerate() {
            let floor_num = (idx + 1) as u32;
            if floor_num < FLOOR_BOSS_MIN && floor.boss.is_some() {
                return Err(format!(
                    "floor {floor_num} is climb-only (bosses start on floor {FLOOR_BOSS_MIN})"
                ));
            }
            if floor.challengers.is_empty() && floor.boss.is_none() {
                return Err(format!(
                    "floor {floor_num} must have at least one legal team (no Ghosts allowed)"
                ));
            }
            if floor.challengers.iter().any(Vec::is_empty) {
                return Err(format!("floor {floor_num} has an empty challenger lineup"));
            }
            if floor.boss.as_ref().is_some_and(Vec::is_empty) {
                return Err(format!("floor {floor_num} has an empty boss lineup"));
            }
        }
        Ok(Self { floors })
    }

    /// Minimal 10-floor bot-seeded verification Tower using the Walk fixture roster (zero Ghosts).
    /// Floor 1 features `Hypnotist (2/4)` so the Walk's `Apostate (2/2)` dies leaving it at 2 HP.
    pub fn walk_fixture_seeded_10(roster: &ChainRoster) -> Self {
        let hyp = ChainUnit::from_hero(roster.get("Hypnotist").expect("Hypnotist in fixture"));
        let apostate = ChainUnit::from_hero(roster.get("Apostate").expect("Apostate in fixture"));
        let vixen = ChainUnit::from_hero(roster.get("Vixen").expect("Vixen in fixture"));
        let rot = ChainUnit::from_hero(roster.get("Rot").expect("Rot in fixture"));
        let addict = ChainUnit::from_hero(roster.get("Addict").expect("Addict in fixture"));

        let mut floors = Vec::with_capacity(10);
        for floor_num in 1..=10u32 {
            let team = match floor_num {
                1 => vec![hyp.clone()],
                2 => vec![apostate.clone(), hyp.clone()],
                3..=5 => vec![hyp.clone(), vixen.clone(), rot.clone()],
                _ => vec![hyp.clone(), vixen.clone(), rot.clone(), addict.clone()],
            };
            let boss = if floor_num >= FLOOR_BOSS_MIN {
                Some(team.clone())
            } else {
                None
            };
            floors.push(ChainFloor {
                boss,
                challengers: vec![team],
            });
        }
        Self::from_floors(floors).expect("valid walk fixture 10-floor tower")
    }

    pub fn height(&self) -> u32 {
        self.floors.len() as u32
    }

    pub fn floors(&self) -> &[ChainFloor] {
        &self.floors
    }

    /// Floors 1–2 are climb-only; Boss challenges are first eligible on floor 3.
    pub fn has_boss(&self, floor: u32) -> bool {
        if floor < FLOOR_BOSS_MIN {
            return false;
        }
        let Some(idx) = floor.checked_sub(1).map(|n| n as usize) else {
            return false;
        };
        self.floors.get(idx).is_some_and(|f| f.boss.is_some())
    }

    pub fn boss(&self, floor: u32) -> Option<&[ChainUnit]> {
        if floor < FLOOR_BOSS_MIN {
            return None;
        }
        let idx = floor.checked_sub(1)? as usize;
        self.floors.get(idx)?.boss.as_deref()
    }

    pub fn challengers(&self, floor: u32) -> &[Vec<ChainUnit>] {
        let Some(idx) = floor.checked_sub(1).map(|n| n as usize) else {
            return &[];
        };
        self.floors.get(idx).map_or(&[], |f| f.challengers.as_slice())
    }

    pub fn crown(&self) -> &[ChainUnit] {
        let top = self.floors.len() - 1;
        self.floors[top]
            .boss
            .as_deref()
            .unwrap_or_else(|| &self.floors[top].challengers[0])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum ChainRunPhase {
    Shopping,
    Fighting(ChainFight, Vec<ChainUnit>),
    Over,
}

/// Deterministic shareable replay record for an Ability Chains battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainBattleRecord {
    pub id: String,
    pub floor: u32,
    pub fight_kind: ChainFight,
    pub left_name: String,
    pub right_name: String,
    pub left_team: Vec<ChainUnit>,
    pub right_team: Vec<ChainUnit>,
    pub seed: u32,
    pub outcome: ResultKind,
    pub turns: u32,
    #[serde(default)]
    pub causal_trace: Vec<CausalEventRecord>,
    pub created_at: i64,
}

pub fn active_lineup(team: &[ChainUnit]) -> Vec<ChainUnit> {
    team.iter().take(CAPACITY).cloned().collect()
}

/// Persistent Ability Chains run state (shared across offline and online `arena_server`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainRun {
    pub shop: ChainShop,
    pub lives: u32,
    pub recoveries: u32,
    pub streak: u32,
    phase: ChainRunPhase,
    rng: Rng,
}

impl ChainRun {
    pub fn new(seed: u64, economy: ChainEconomy, roster: &ChainRoster) -> Self {
        Self {
            shop: ChainShop::new(seed, economy, roster),
            lives: 4,
            recoveries: 0,
            streak: 0,
            phase: ChainRunPhase::Shopping,
            rng: Rng::derive(seed, 1, 1),
        }
    }

    pub fn walk_fixture(seed: u64, economy: ChainEconomy, roster: &ChainRoster) -> Self {
        Self {
            shop: ChainShop::walk_fixture(seed, economy, roster),
            lives: 4,
            recoveries: 0,
            streak: 0,
            phase: ChainRunPhase::Shopping,
            rng: Rng::derive(seed, 1, 1),
        }
    }

    pub fn over(&self) -> bool {
        matches!(self.phase, ChainRunPhase::Over)
    }

    pub fn is_shopping(&self) -> bool {
        matches!(self.phase, ChainRunPhase::Shopping)
    }

    pub fn fight(&self) -> Option<ChainFight> {
        if let ChainRunPhase::Fighting(f, _) = self.phase {
            Some(f)
        } else {
            None
        }
    }

    pub fn begin_online_fight(&mut self, fight: ChainFight) -> Result<(Vec<ChainUnit>, u32), String> {
        if !matches!(self.phase, ChainRunPhase::Shopping) {
            return Err("Run is not in the shop phase".into());
        }
        if self.shop.team.is_empty() {
            return Err("Add at least one unit before battling".into());
        }
        if fight == ChainFight::Boss && self.shop.floor < FLOOR_BOSS_MIN {
            return Err(format!(
                "Boss challenges are first eligible on floor {FLOOR_BOSS_MIN}"
            ));
        }
        let team = active_lineup(&self.shop.team);
        let seed = self.rng.next_u32();
        self.phase = ChainRunPhase::Fighting(fight, team.clone());
        Ok((team, seed))
    }

    fn apply_settlement(&mut self, fight: ChainFight, result: ResultKind, roster: &ChainRoster) {
        let win = result == ResultKind::Win;
        if fight != ChainFight::Climb {
            self.phase = ChainRunPhase::Over;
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
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.phase = ChainRunPhase::Over;
                return;
            }
        }
        self.shop.advance(roster);
        if self.shop.floor.is_multiple_of(5) {
            self.recoveries += 1;
        }
        self.phase = ChainRunPhase::Shopping;
    }

    pub fn settle_online(
        &mut self,
        result: ResultKind,
        roster: &ChainRoster,
    ) -> Option<(ChainFight, Vec<ChainUnit>, bool)> {
        let ChainRunPhase::Fighting(fight, team) = &self.phase else {
            return None;
        };
        let fight = *fight;
        let team = team.clone();
        let win = result == ResultKind::Win;
        self.apply_settlement(fight, result, roster);
        Some((fight, team, win))
    }

    /// Submit a local fight against `tower`, recording player lineups on floors 1–2 as well.
    pub fn submit_local(
        &mut self,
        tower: &mut ChainTower,
        boss: bool,
    ) -> Result<([Vec<ChainUnit>; 2], u32), String> {
        if !matches!(self.phase, ChainRunPhase::Shopping) || self.shop.team.is_empty() {
            return Err("Cannot start battle right now".into());
        }
        let floor = self.shop.floor;
        let idx = (floor - 1) as usize;
        if idx >= tower.floors.len() {
            return Err("Floor out of tower bounds".into());
        }
        let summit = floor == tower.height();
        let fight = if summit {
            ChainFight::Champion
        } else if boss {
            if !tower.has_boss(floor) {
                return Err(format!(
                    "Boss challenges are first eligible on floor {FLOOR_BOSS_MIN}"
                ));
            }
            ChainFight::Boss
        } else {
            ChainFight::Climb
        };
        let enemy = match fight {
            ChainFight::Champion => tower.crown().to_vec(),
            ChainFight::Boss => tower.floors[idx]
                .boss
                .clone()
                .ok_or_else(|| "No boss on this floor".to_owned())?,
            ChainFight::Climb => {
                let entry = &tower.floors[idx];
                if !entry.challengers.is_empty() {
                    entry.challengers[self.rng.gen_range(entry.challengers.len())].clone()
                } else {
                    entry
                        .boss
                        .clone()
                        .ok_or_else(|| "Floor has no legal opponent".to_owned())?
                }
            }
        };
        let team = active_lineup(&self.shop.team);
        // Record player lineups on ALL floors including floors 1 and 2!
        tower.floors[idx].challengers.push(team.clone());
        let seed = self.rng.next_u32();
        self.phase = ChainRunPhase::Fighting(fight, team.clone());
        Ok(([team, enemy], seed))
    }

    pub fn settle_local(
        &mut self,
        tower: &mut ChainTower,
        result: ResultKind,
        roster: &ChainRoster,
    ) -> bool {
        let ChainRunPhase::Fighting(fight, team) = &self.phase else {
            return false;
        };
        let fight = *fight;
        let team = team.clone();
        let win = result == ResultKind::Win;
        if fight != ChainFight::Climb && win {
            match fight {
                ChainFight::Champion => tower.floors.push(ChainFloor {
                    boss: Some(team.clone()),
                    challengers: vec![team],
                }),
                ChainFight::Boss => {
                    tower.floors[(self.shop.floor - 1) as usize].boss = Some(team);
                }
                ChainFight::Climb => unreachable!(),
            }
        }
        self.apply_settlement(fight, result, roster);
        true
    }

    /// Convenience helper for local tests: simulate and record a deterministic replay.
    #[allow(clippy::too_many_arguments)]
    pub fn build_replay_record(
        id: impl Into<String>,
        floor: u32,
        fight_kind: ChainFight,
        left_name: impl Into<String>,
        right_name: impl Into<String>,
        teams: [Vec<ChainUnit>; 2],
        seed: u32,
        created_at: i64,
    ) -> ChainBattleRecord {
        let log = simulate_chains(&teams, seed);
        let [left_team, right_team] = teams;
        ChainBattleRecord {
            id: id.into(),
            floor,
            fight_kind,
            left_name: left_name.into(),
            right_name: right_name.into(),
            left_team,
            right_team,
            seed,
            outcome: log.outcome,
            turns: log.rounds.len() as u32,
            causal_trace: log.causal_trace,
            created_at,
        }
    }

    pub fn redacted_for_client(&self) -> Self {
        let mut copy = self.clone();
        copy.shop = self.shop.redacted();
        copy.rng = Rng::new(1);
        copy
    }
}
