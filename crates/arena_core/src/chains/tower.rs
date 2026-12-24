//! Ability Chains Tower floor rules, run persistence, legal bot-run seeding, and battle replay
//! schema (`makscee/games#153`, `#154`, `#161`).
//!
//! Floor contract:
//! - Face submitted player/bot teams starting from **floor 1**. **No Ghosts** anywhere.
//! - Record and use player lineups on **floors 1 and 2** as well as higher floors.
//! - **Climb only on floors 1–2; Boss challenges first eligible on floor 3.**
//! - Growing summit, lives (4), and recoveries (floors 5, 10, 15, …) preserved.
#[cfg(target_arch = "wasm32")]
use crate::chains::{
    fusion::{BodyChoice, ChainFusionChoice, ChainOrder},
    shop::ChainShopAction,
};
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
use std::collections::HashSet;

/// First floor on which Boss challenges are eligible (`DESIGN.md`: climb-only on floors 1–2).
pub const FLOOR_BOSS_MIN: u32 = 3;

/// Default launch Tower height seeded with legal bot-built teams (no Ghosts).
pub const DEFAULT_SEED_HEIGHT: u32 = 10;

#[cfg(not(target_arch = "wasm32"))]
const PRODUCTION_SEED_TOWER_10_JSON: &str =
    include_str!("../../../../game/assets/data/chains_seed_tower_10.json");

#[cfg(target_arch = "wasm32")]
const SEED_BOT_NAMES: [&str; 8] = [
    "bot-chains-1",
    "bot-chains-2",
    "bot-chains-3",
    "bot-chains-4",
    "bot-chains-5",
    "bot-chains-6",
    "bot-chains-7",
    "bot-chains-8",
];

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

/// One bot-built legal team entry in a [`ChainTowerSeed`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainSeedEntry {
    pub bot_name: String,
    pub team: Vec<ChainUnit>,
}

/// One floor in a serializable [`ChainTowerSeed`] fed into `arena_server` on clean start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainSeedFloor {
    pub floor: u32,
    /// Always `None` on floors 1–2 (climb-only); `Some(...)` from floor 3 upward.
    pub boss: Option<ChainSeedEntry>,
    /// Legal bot-built challenger teams for Climb (non-empty from floor 1; never Ghosts).
    pub challengers: Vec<ChainSeedEntry>,
}

/// Clean seeding contract between Slice 8 (`#162` bots/balance) and `arena_server` (`#161`).
///
/// Slice 8 can construct this via [`ChainTowerSeed::from_legal_runs`] or emit JSON matching
/// this schema and pass it via `ARENA_TOWER_SEED` or `Db::open_with_seed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainTowerSeed {
    pub version: u32,
    pub source: String,
    pub floors: Vec<ChainSeedFloor>,
}

/// Validate a single Ability Chains lineup: 1..=5 units, no Ghosts, unique ability colors per chain.
pub fn validate_chain_team(team: &[ChainUnit], context: &str) -> Result<(), String> {
    if team.is_empty() {
        return Err(format!("{context}: team must contain at least one unit"));
    }
    if team.len() > CAPACITY {
        return Err(format!(
            "{context}: team has {} units (max {CAPACITY})",
            team.len()
        ));
    }
    for (u_idx, unit) in team.iter().enumerate() {
        if unit.bases.is_empty() {
            return Err(format!("{context}: unit {u_idx} has no base hero"));
        }
        if unit
            .bases
            .iter()
            .any(|b| b.eq_ignore_ascii_case("ghost") || b.eq_ignore_ascii_case("ghosts"))
        {
            return Err(format!(
                "{context}: unit {u_idx} contains forbidden Ghost base"
            ));
        }
        if unit.health == 0 {
            return Err(format!("{context}: unit {u_idx} has 0 health"));
        }
        if unit.chain.is_empty() {
            return Err(format!("{context}: unit {u_idx} has empty ability chain"));
        }
        let mut seen = HashSet::with_capacity(unit.chain.len());
        for link in &unit.chain {
            if link.level == 0 {
                return Err(format!(
                    "{context}: unit {u_idx} link {:?} has level 0",
                    link.ability
                ));
            }
            if !seen.insert(link.ability) {
                return Err(format!(
                    "{context}: unit {u_idx} repeats ability color {:?}",
                    link.ability
                ));
            }
        }
    }
    Ok(())
}

impl ChainTowerSeed {
    pub const CURRENT_VERSION: u32 = 1;

    pub fn validate(&self) -> Result<(), String> {
        if self.floors.len() < FLOOR_BOSS_MIN as usize {
            return Err(format!(
                "ChainTowerSeed must contain at least {FLOOR_BOSS_MIN} floors so the summit has a champion (found {})",
                self.floors.len()
            ));
        }
        for (idx, floor) in self.floors.iter().enumerate() {
            let expected = (idx + 1) as u32;
            if floor.floor != expected {
                return Err(format!(
                    "ChainTowerSeed floor index {idx} has floor {} (expected {expected})",
                    floor.floor
                ));
            }
            if expected < FLOOR_BOSS_MIN && floor.boss.is_some() {
                return Err(format!(
                    "floor {expected} is climb-only (bosses start on floor {FLOOR_BOSS_MIN})"
                ));
            }
            if expected >= FLOOR_BOSS_MIN && floor.boss.is_none() {
                return Err(format!(
                    "floor {expected} must have a seeded boss team (floor >= {FLOOR_BOSS_MIN})"
                ));
            }
            if floor.challengers.is_empty() {
                return Err(format!(
                    "floor {expected} must have at least one legal challenger team (no Ghosts allowed)"
                ));
            }
            if let Some(ref boss) = floor.boss {
                validate_seed_bot_name(&boss.bot_name, &format!("floor {expected} boss"))?;
                validate_chain_team(&boss.team, &format!("floor {expected} boss"))?;
            }
            for (c_idx, entry) in floor.challengers.iter().enumerate() {
                let ctx = format!("floor {expected} challenger {c_idx}");
                validate_seed_bot_name(&entry.bot_name, &ctx)?;
                validate_chain_team(&entry.team, &ctx)?;
            }
        }
        Ok(())
    }

    /// Strict validator for a fresh launch Tower seed (`DEFAULT_SEED_HEIGHT == 10` floors).
    pub fn validate_launch_10(&self) -> Result<(), String> {
        if self.floors.len() != DEFAULT_SEED_HEIGHT as usize {
            return Err(format!(
                "launch ChainTowerSeed must contain exactly {DEFAULT_SEED_HEIGHT} floors (found {})",
                self.floors.len()
            ));
        }
        self.validate()
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        let parsed: Self =
            serde_json::from_str(json).map_err(|e| format!("parse ChainTowerSeed: {e}"))?;
        parsed.validate()?;
        Ok(parsed)
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string_pretty(self).map_err(|e| format!("serialize ChainTowerSeed: {e}"))
    }

    /// Build a legal `height`-floor Tower strictly by playing real [`ChainRun`] shop & combat
    /// runs against the active `roster` and `economy` (zero Ghosts, zero hand-crafted boards).
    ///
    /// Floors 1–2 record legal challengers only (`boss = None`); floors `3..=height` record legal
    /// challengers and crown a legal run winner as each floor's boss.
    pub fn from_legal_runs(
        roster: &ChainRoster,
        economy: ChainEconomy,
        seed: u64,
        height: u32,
        runs: usize,
    ) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let target_runs = runs.max(16);
            let cfg = crate::chains::bot::ChainSeedConfig {
                height: height.max(FLOOR_BOSS_MIN),
                min_runs: target_runs,
                max_runs: target_runs.saturating_mul(2).max(64),
                wave_size: 8,
                max_challengers_per_floor: 8,
                seed: seed.max(1),
                economy,
                threads: 1,
                rollout_samples: 2,
            };
            crate::chains::bot::seed_chains_tower(roster, &cfg).0
        }

        #[cfg(target_arch = "wasm32")]
        {
            Self::from_legal_runs_wasm(roster, economy, seed, height, runs)
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn from_legal_runs_wasm(
        roster: &ChainRoster,
        economy: ChainEconomy,
        seed: u64,
        height: u32,
        runs: usize,
    ) -> Self {
        let height = height.max(FLOOR_BOSS_MIN);
        let target_runs = runs.max(16);
        let max_runs = target_runs.saturating_mul(4).max(64);
        let max_challengers_per_floor = 6usize;

        let mut master_rng = Rng::new(seed.max(1));
        let mut floor_challengers: Vec<Vec<ChainSeedEntry>> = vec![Vec::new(); height as usize];
        let mut floor_bosses: Vec<Option<ChainSeedEntry>> = vec![None; height as usize];

        let mut run_idx = 0usize;
        while run_idx < max_runs {
            let all_covered = floor_challengers
                .iter()
                .enumerate()
                .all(|(i, c)| {
                    !c.is_empty()
                        && (((i + 1) as u32) < FLOOR_BOSS_MIN || floor_bosses[i].is_some())
                });
            if run_idx >= target_runs && all_covered {
                break;
            }
            let bot_name = SEED_BOT_NAMES[run_idx % SEED_BOT_NAMES.len()].to_owned();
            let run_seed = master_rng.next_u64().max(1);
            let mut run = ChainRun::new(run_seed, economy, roster);
            let mut bot_rng = Rng::derive(run_seed, 7, run_idx as u64);

            while !run.over() && run.shop.floor <= height {
                let floor = run.shop.floor;
                let f_idx = (floor - 1) as usize;
                play_legal_bot_shop(&mut run.shop, roster, &mut bot_rng, run_idx);
                if run.shop.team.is_empty() {
                    break;
                }

                let lineup = active_lineup(&run.shop.team);
                let entry = ChainSeedEntry {
                    bot_name: bot_name.clone(),
                    team: lineup.clone(),
                };

                // Pick a real legal opponent from teams already recorded on this floor (or a mirror
                // for the very first run on a newly reached floor) — NEVER Ghosts.
                let opponent = if !floor_challengers[f_idx].is_empty() {
                    let pick = bot_rng.gen_range(floor_challengers[f_idx].len());
                    floor_challengers[f_idx][pick].team.clone()
                } else {
                    lineup.clone()
                };

                let (left_team, battle_seed) = run
                    .begin_online_fight(ChainFight::Climb)
                    .expect("legal bot run submits Climb");
                let log = simulate_chains(&[left_team, opponent], battle_seed);

                if floor_challengers[f_idx].len() < max_challengers_per_floor {
                    floor_challengers[f_idx].push(entry.clone());
                } else {
                    let slot = bot_rng.gen_range(max_challengers_per_floor);
                    floor_challengers[f_idx][slot] = entry.clone();
                }

                // For floors >= 3, challenge the incumbent floor boss (if any) using real combat
                // to crown a strong legal bot boss on that floor.
                if floor >= FLOOR_BOSS_MIN {
                    let claim_boss = match floor_bosses[f_idx] {
                        None => true,
                        Some(ref incumbent) => {
                            let boss_seed = bot_rng.next_u32();
                            simulate_chains(&[entry.team.clone(), incumbent.team.clone()], boss_seed)
                                .outcome
                                == ResultKind::Win
                        }
                    };
                    if claim_boss {
                        floor_bosses[f_idx] = Some(entry);
                    }
                }

                if floor == height {
                    break;
                }
                run.settle_online(log.outcome, roster);
            }
            run_idx += 1;
        }

        let mut floors = Vec::with_capacity(height as usize);
        for idx in 0..(height as usize) {
            let floor_num = (idx + 1) as u32;
            let challengers = std::mem::take(&mut floor_challengers[idx]);
            let boss = if floor_num < FLOOR_BOSS_MIN {
                None
            } else {
                floor_bosses[idx].take().or_else(|| challengers.first().cloned())
            };
            floors.push(ChainSeedFloor {
                floor: floor_num,
                boss,
                challengers,
            });
        }

        let built = Self {
            version: Self::CURRENT_VERSION,
            source: format!("legal-bot-runs:{}:{height}f", roster.kind),
            floors,
        };
        built.validate().expect("generated legal ChainTowerSeed must be valid");
        built
    }

    /// Default 10-floor bot-built Tower seed for clean starts.
    ///
    /// For the approved 40-hero `production` roster on native hosts (`arena_server`), loads the
    /// pre-generated, validated 320-run 8-archetype legal Tower embedded from
    /// `game/assets/data/chains_seed_tower_10.json` (zero Ghosts, 10/10 abilities, 40/40 heroes).
    /// For other rosters (such as `walk_fixture`), runs [`Self::from_legal_runs`] directly.
    pub fn default_bot_seeded_10(roster: &ChainRoster) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        if roster.kind == "production" {
            let seed = Self::from_json(PRODUCTION_SEED_TOWER_10_JSON)
                .expect("valid embedded game/assets/data/chains_seed_tower_10.json");
            seed.validate_launch_10()
                .expect("embedded launch 10-floor ChainTowerSeed must pass validate_launch_10");
            return seed;
        }
        Self::from_legal_runs(
            roster,
            ChainEconomy::default(),
            0xA11_C4A1_0010,
            DEFAULT_SEED_HEIGHT,
            48,
        )
    }
}

fn validate_seed_bot_name(name: &str, context: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(format!("{context}: bot_name must not be empty"));
    }
    if trimmed.eq_ignore_ascii_case("ghost") || trimmed.eq_ignore_ascii_case("ghosts") {
        return Err(format!("{context}: bot_name must not be Ghost"));
    }
    Ok(())
}

/// Lightweight wasm32 fallback shop policy (native uses full archetype bots in `chains::bot`).
#[cfg(target_arch = "wasm32")]
fn play_legal_bot_shop(shop: &mut ChainShop, roster: &ChainRoster, rng: &mut Rng, style: usize) {
    let prefer_stack = style.is_multiple_of(2);
    for _ in 0..16 {
        // 1. Fuse any ready triple with a compatible partner (alternating body & chain order).
        let fusion_pair = shop.team.iter().enumerate().find_map(|(i, left)| {
            if !left.triple_ready {
                return None;
            }
            shop.team
                .iter()
                .enumerate()
                .find(|&(j, right)| j != i && ChainUnit::can_fuse(left, right))
                .map(|(j, _)| (i, j))
        });
        if let Some((left, right)) = fusion_pair {
            let keep_body = if (style + rng.gen_range(2)).is_multiple_of(2) {
                BodyChoice::Left
            } else {
                BodyChoice::Right
            };
            let chain_order = if (style / 2 + rng.gen_range(2)).is_multiple_of(2) {
                ChainOrder::LeftThenRight
            } else {
                ChainOrder::RightThenLeft
            };
            let _ = shop.apply_action(
                ChainShopAction::Fuse {
                    left,
                    right,
                    choice: ChainFusionChoice {
                        keep_body,
                        chain_order,
                    },
                },
                roster,
            );
            continue;
        }

        // 2. Stack matching offers onto existing team units (toward triples or post-fusion XP).
        let stack_move = if prefer_stack || shop.team.len() >= CAPACITY {
            shop.offers.iter().enumerate().find_map(|(o_idx, slot)| {
                let offer = slot.as_ref()?;
                if shop.gold < shop.economy.stack_price(offer.hero.tier) {
                    return None;
                }
                shop.team
                    .iter()
                    .position(|u| u.can_accept_single_stack(&offer.hero))
                    .map(|t_idx| (o_idx, t_idx))
            })
        } else {
            None
        };
        if let Some((offer, target)) = stack_move
            && shop
                .apply_action(
                    ChainShopAction::Buy {
                        offer,
                        stack: Some(target),
                    },
                    roster,
                )
                .is_ok()
        {
            continue;
        }

        // 3. Recruit new units up to CAPACITY (prefer higher tier / higher total stats).
        if shop.team.len() < CAPACITY {
            let buy_pick = shop
                .offers
                .iter()
                .enumerate()
                .filter_map(|(o_idx, slot)| {
                    let offer = slot.as_ref()?;
                    if shop.gold < shop.economy.buy_price(offer.hero.tier) {
                        return None;
                    }
                    let score = u32::from(offer.hero.tier) * 4
                        + u32::from(offer.hero.power)
                        + u32::from(offer.hero.health)
                        + u32::from(offer.hero.strength);
                    Some((score, o_idx))
                })
                .max_by_key(|&(score, _)| score)
                .map(|(_, o_idx)| o_idx);
            if let Some(offer) = buy_pick
                && shop
                    .apply_action(
                        ChainShopAction::Buy {
                            offer,
                            stack: None,
                        },
                        roster,
                    )
                    .is_ok()
            {
                continue;
            }
        }

        // 4. Even if we didn't prefer stack above, stack if we can't buy more units.
        let fallback_stack = shop.offers.iter().enumerate().find_map(|(o_idx, slot)| {
            let offer = slot.as_ref()?;
            if shop.gold < shop.economy.stack_price(offer.hero.tier) {
                return None;
            }
            shop.team
                .iter()
                .position(|u| u.can_accept_single_stack(&offer.hero))
                .map(|t_idx| (o_idx, t_idx))
        });
        if let Some((offer, target)) = fallback_stack
            && shop
                .apply_action(
                    ChainShopAction::Buy {
                        offer,
                        stack: Some(target),
                    },
                    roster,
                )
                .is_ok()
        {
            continue;
        }

        // 5. Paid reroll if enough gold remains to still buy or stack after rerolling.
        if shop.gold >= shop.reroll_price() + 2
            && shop.apply_action(ChainShopAction::Reroll, roster).is_ok()
        {
            continue;
        }
        break;
    }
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
            for (c_idx, team) in floor.challengers.iter().enumerate() {
                validate_chain_team(team, &format!("floor {floor_num} challenger {c_idx}"))?;
            }
            if let Some(ref boss) = floor.boss {
                validate_chain_team(boss, &format!("floor {floor_num} boss"))?;
            }
        }
        Ok(Self { floors })
    }

    /// Construct a [`ChainTower`] from a validated [`ChainTowerSeed`].
    pub fn from_seed(seed: &ChainTowerSeed) -> Result<Self, String> {
        seed.validate()?;
        let floors = seed
            .floors
            .iter()
            .map(|f| ChainFloor {
                boss: f.boss.as_ref().map(|b| b.team.clone()),
                challengers: f.challengers.iter().map(|c| c.team.clone()).collect(),
            })
            .collect();
        Self::from_floors(floors)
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
