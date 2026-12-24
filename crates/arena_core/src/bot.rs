//! Strategy-diverse, combat-simulation-driven Arena bot and season tower seeder.
//!
//! No hardcoded hero tier lists: every bot evaluates candidate fusions, slot
//! orderings, purchases, stacks, and late-tier pivots using live combat rollouts
//! against real teams from the growing tower, combined with structural strategy
//! lenses over triggers, targets, effects, and houses.
//!
//! Ability Chains bots, opening analysis, and legal 10-floor Tower seeding live in
//! [`crate::chains::bot`] and are re-exported here for convenience.
pub use crate::chains::bot::{
    ChainSeedConfig, ChainSeedReport, ChainStrategy, ChainStrategyStats, OpeningPolicy,
    OpeningPolicySummary, OpeningRunRecord, PolicyHeadToHead, analyze_openings, seed_chains_tower,
};
use crate::{
    duel::{CAPACITY, Unit},
    fusion::{FusedUnit, FusionChoice},
    rng::Rng,
    run::{Floor, ResultKind, Run, Tower},
    shop::{Economy, PLAYTEST, Shop, lineup, matches},
    tier_one::{AbilityKind, Effect, Hero, HeroPool, Target, Trigger, simulate_lineups_with_side_seeds},
};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Eight high-skill strategic lenses spanning the 93-hero roster.
/// Every strategy plays as sharply as possible; diversity comes from distinct
/// build plans, not artificial handicapping.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Strategy {
    /// After-Strike / Damage-Received bruisers, Strength, Vitality, Shield, Mend, Siphon, Thorns.
    Vanguard,
    /// Death / Ally-Death / Enemy-Death retaliation chains and damage cannons.
    Martyr,
    /// Summons (Treant, Guardian Angel, Skeleton, Doomguard) + Ally/Enemy Summon payoffs.
    Swarm,
    /// Debuff & status disruption: Weakness, Expose, Decay, Amnesia, Rob, Betray, status filters.
    Hexer,
    /// Periodic Every-3-Turns + Plague / Doom / Ritual / durable clock engines.
    Affliction,
    /// Ability-trigger (`AllyUses*`) chains, Charge, and FullCopy multipliers.
    Catalyst,
    /// Tight-house Slot-0 family farming for deep 3-base / 4-base super-fusions.
    HyperFuse,
    /// Pure combat-EV tempo & aggressive Tier 4-5 pivoting with minimal archetype lock-in.
    TempoPivot,
}

impl Strategy {
    pub const ALL: [Self; 8] = [
        Self::Vanguard,
        Self::Martyr,
        Self::Swarm,
        Self::Hexer,
        Self::Affliction,
        Self::Catalyst,
        Self::HyperFuse,
        Self::TempoPivot,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Vanguard => "Vanguard",
            Self::Martyr => "Martyr",
            Self::Swarm => "Swarm",
            Self::Hexer => "Hexer",
            Self::Affliction => "Affliction",
            Self::Catalyst => "Catalyst",
            Self::HyperFuse => "HyperFuse",
            Self::TempoPivot => "TempoPivot",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SeedConfig {
    pub target_height: u32,
    pub min_runs: usize,
    pub max_runs: usize,
    pub wave_size: usize,
    pub max_challengers_per_floor: usize,
    pub seed: u64,
    pub economy: Economy,
    pub threads: usize,
}

impl Default for SeedConfig {
    fn default() -> Self {
        Self {
            target_height: 20,
            min_runs: 280,
            max_runs: 600,
            wave_size: 8,
            max_challengers_per_floor: 24,
            seed: 20261222,
            economy: PLAYTEST,
            threads: std::thread::available_parallelism()
                .map(|n| n.get().min(8))
                .unwrap_or(4),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StrategyStats {
    pub runs: usize,
    pub floor_sum: usize,
    pub max_floor: u32,
    pub reached_f10: usize,
    pub reached_f15: usize,
    pub champion_wins: usize,
    pub boss_wins: usize,
    pub total_wins: usize,
    pub total_fights: usize,
    pub fusions_made: usize,
    pub stalls: usize,
}

#[derive(Clone, Debug)]
pub struct SeedReport {
    pub runs_completed: usize,
    pub height_reached: u32,
    pub total_fights: usize,
    pub total_stalls: usize,
    pub by_strategy: BTreeMap<Strategy, StrategyStats>,
    pub hero_appearances: BTreeMap<String, usize>,
    pub floor_pool_counts: Vec<(u32, usize)>,
}

/// Outcome of one simulated bot run against a tower snapshot.
struct RunTrace {
    strategy: Strategy,
    submissions: Vec<(u32, Vec<Unit>)>,
    claimed_boss: Option<(u32, Vec<Unit>)>,
    claimed_champion: Option<(u32, Vec<Unit>)>,
    final_floor: u32,
    wins: usize,
    fights: usize,
    fusions: usize,
    stalls: usize,
}

/// Generate a full seeded tower by running deterministic parallel waves of
/// strategy-diverse bots through the real `Run` and `Tower` rules.
pub fn seed_tower(cfg: &SeedConfig) -> (Tower, SeedReport) {
    let mut tower = Tower::default();
    let mut by_strategy: BTreeMap<Strategy, StrategyStats> = Strategy::ALL
        .iter()
        .copied()
        .map(|s| (s, StrategyStats::default()))
        .collect();
    let mut total_fights = 0usize;
    let mut total_stalls = 0usize;
    let mut runs_completed = 0usize;
    let mut wave_idx = 0usize;

    while runs_completed < cfg.max_runs
        && (tower.height() < cfg.target_height || runs_completed < cfg.min_runs)
    {
        let remaining = cfg.max_runs - runs_completed;
        // Early bootstrap (height <= 5) uses smaller waves so floors unlock rapidly.
        let batch = if tower.height() < 6 {
            cfg.wave_size.min(4).min(remaining)
        } else {
            cfg.wave_size.min(remaining)
        };
        let snapshot = tower.clone();
        let allow_mid_boss = tower.height() >= 8;

        let jobs: Vec<(usize, Strategy, u64)> = (0..batch)
            .map(|k| {
                let run_id = runs_completed + k;
                let strat = Strategy::ALL[run_id % Strategy::ALL.len()];
                let run_seed = cfg
                    .seed
                    .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add((run_id as u64 + 1) * 0xBF58_476D_1CE4_E5B9);
                (run_id, strat, run_seed)
            })
            .collect();

        let traces = run_wave_parallel(
            &snapshot,
            &jobs,
            cfg.economy,
            allow_mid_boss,
            cfg.target_height,
            cfg.threads.max(1),
        );

        // Merge wave traces into the live tower deterministically.
        for trace in traces {
            runs_completed += 1;
            total_fights += trace.fights;
            total_stalls += trace.stalls;
            let st = by_strategy.get_mut(&trace.strategy).unwrap();
            st.runs += 1;
            st.floor_sum += trace.final_floor as usize;
            st.max_floor = st.max_floor.max(trace.final_floor);
            if trace.final_floor >= 10 {
                st.reached_f10 += 1;
            }
            if trace.final_floor >= 15 {
                st.reached_f15 += 1;
            }
            st.total_wins += trace.wins;
            st.total_fights += trace.fights;
            st.fusions_made += trace.fusions;
            st.stalls += trace.stalls;

            for (floor, team) in trace.submissions {
                let i = floor as usize - 1;
                if i >= tower.initial_len() as usize && i < tower.floors().len() {
                    tower.floors_mut()[i].challengers.push(team);
                }
            }
            if let Some((floor, team)) = trace.claimed_boss {
                let i = floor as usize - 1;
                if i >= tower.initial_len() as usize && i < tower.floors().len() {
                    tower.floors_mut()[i].boss = Some(team);
                    st.boss_wins += 1;
                }
            }
            if let Some((summit_floor, team)) = trace.claimed_champion {
                // Only promote if the summit wasn't already raised above target_height
                // or if this run beat the current summit.
                if summit_floor == tower.height() && tower.height() < cfg.target_height {
                    let mut new_floors = tower.floors().to_vec();
                    new_floors.push(Floor {
                        boss: Some(team),
                        challengers: vec![],
                    });
                    let initial: Vec<Vec<Unit>> = (1..=tower.initial_len())
                        .map(|f| tower.initial_enemy(f).unwrap().to_vec())
                        .collect();
                    tower = Tower::from_floors(initial, new_floors);
                    st.champion_wins += 1;
                } else if summit_floor == tower.height() && tower.height() == cfg.target_height {
                    // Replace Floor target_height champion with a stronger victor!
                    let top = tower.floors().len() - 1;
                    tower.floors_mut()[top].boss = Some(team);
                    st.champion_wins += 1;
                }
            }
        }
        wave_idx += 1;
        let _ = wave_idx;
    }

    // Ensure every real floor (4..=height) has challengers (if the top floor was
    // just created and never climbed past, seed its challenger list with its boss
    // only when climbed — wait: summit isn't climbed until height+1, which is fine!).
    // Trim & diversify each real floor's challenger pool to keep seed_tower.json compact & rich.
    trim_tower_pool(&mut tower, cfg.max_challengers_per_floor, cfg.seed);

    let mut hero_appearances: BTreeMap<String, usize> = BTreeMap::new();
    let mut floor_pool_counts = Vec::new();
    for (idx, fl) in tower.floors().iter().enumerate() {
        let floor_num = idx as u32 + 1;
        if floor_num > tower.initial_len() {
            floor_pool_counts.push((floor_num, fl.challengers.len()));
            for team in fl.challengers.iter().chain(fl.boss.iter()) {
                for u in team {
                    if let Some(f) = &u.hero {
                        for base in &f.bases {
                            *hero_appearances.entry(base.clone()).or_insert(0) += 1;
                        }
                    }
                }
            }
        }
    }

    let report = SeedReport {
        runs_completed,
        height_reached: tower.height(),
        total_fights,
        total_stalls,
        by_strategy,
        hero_appearances,
        floor_pool_counts,
    };
    (tower, report)
}

fn run_wave_parallel(
    snapshot: &Tower,
    jobs: &[(usize, Strategy, u64)],
    economy: Economy,
    allow_mid_boss: bool,
    target_height: u32,
    threads: usize,
) -> Vec<RunTrace> {
    if threads <= 1 || jobs.len() <= 1 {
        return jobs
            .iter()
            .map(|&(_, strat, seed)| play_single_run(snapshot, strat, seed, economy, allow_mid_boss, target_height))
            .collect();
    }
    let workers = threads.min(jobs.len());
    let chunk_size = jobs.len().div_ceil(workers);
    let mut out: Vec<Option<RunTrace>> = (0..jobs.len()).map(|_| None).collect();
    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(workers);
        for (chunk_idx, chunk) in jobs.chunks(chunk_size).enumerate() {
            let start = chunk_idx * chunk_size;
            handles.push(s.spawn(move || {
                chunk
                    .iter()
                    .enumerate()
                    .map(|(offset, &(_, strat, seed))| {
                        (
                            start + offset,
                            play_single_run(
                                snapshot,
                                strat,
                                seed,
                                economy,
                                allow_mid_boss,
                                target_height,
                            ),
                        )
                    })
                    .collect::<Vec<_>>()
            }));
        }
        for h in handles {
            for (idx, trace) in h.join().expect("bot worker thread") {
                out[idx] = Some(trace);
            }
        }
    });
    out.into_iter().map(Option::unwrap).collect()
}

fn play_single_run(
    snapshot: &Tower,
    strategy: Strategy,
    seed: u64,
    economy: Economy,
    allow_mid_boss: bool,
    target_height: u32,
) -> RunTrace {
    let mut local_tower = snapshot.clone();
    let mut run = Run::new(seed, economy);
    let mut rng = Rng::derive(seed, 0xB07, strategy as u64 + 1);
    let mut submissions = Vec::new();
    let mut claimed_boss = None;
    let mut claimed_champion = None;
    let mut wins = 0usize;
    let mut fights = 0usize;
    let mut fusions = 0usize;
    let mut stalls = 0usize;

    while !run.over() {
        let floor = run.shop.floor;
        let summit = floor == local_tower.height();
        let benchmarks = sample_benchmarks(&local_tower, floor, summit, &mut rng);

        fusions += play_shop_turn(&mut run.shop, strategy, &benchmarks, &mut rng);

        // Decide whether to challenge a lower floor boss (only on floors with a real boss).
        let challenge_boss = allow_mid_boss
            && !summit
            && local_tower.has_boss(floor)
            && floor >= 4
            && should_challenge_boss(
                &run,
                &local_tower,
                floor,
                target_height,
                &mut rng,
            );

        let Some((teams, battle_seed)) = run.submit(&mut local_tower, challenge_boss) else {
            break;
        };
        let submitted_team = teams[0].clone();
        let fight_kind = run.fight().unwrap();
        let battle_rng = Rng::derive(seed, floor as u64, battle_seed as u64);
        let rounds = simulate_lineups_with_side_seeds(
            &teams,
            [battle_seed, battle_seed.wrapping_mul(0x9E37_79B1) ^ (battle_rng.clone().next_u32())],
        );
        let result = ResultKind::from_round(rounds.last().unwrap());
        fights += 1;
        if result == ResultKind::Win {
            wins += 1;
        }
        if result == ResultKind::Stalled {
            stalls += 1;
        }
        if floor > local_tower.initial_len() {
            submissions.push((floor, submitted_team.clone()));
        }
        if result == ResultKind::Win {
            match fight_kind {
                crate::run::Fight::Boss => claimed_boss = Some((floor, submitted_team)),
                crate::run::Fight::Champion => claimed_champion = Some((floor, submitted_team)),
                crate::run::Fight::Climb => {}
            }
        }
        run.settle(&mut local_tower, result);
    }

    RunTrace {
        strategy,
        submissions,
        claimed_boss,
        claimed_champion,
        final_floor: run.shop.floor,
        wins,
        fights,
        fusions,
        stalls,
    }
}

fn should_challenge_boss(
    run: &Run,
    tower: &Tower,
    floor: u32,
    target_height: u32,
    rng: &mut Rng,
) -> bool {
    let Some(boss) = tower.boss(floor) else {
        return false;
    };
    // Once the tower is already at target height, let some strong mid-floor runs
    // or 1-life desperation runs challenge lower bosses to keep mid-tower bosses sharp.
    let desperate = run.lives == 1 && floor >= 6 && rng.gen_range(100) < 28;
    let hardened = tower.height() >= target_height && rng.gen_range(100) < 12;
    if !desperate && !hardened {
        return false;
    }
    // Only take the boss fight if our live team has a realistic shot (>45% vs boss)!
    let team = lineup(&run.shop.team);
    let score = eval_vs_opponents(&team, &[boss.to_vec()], rng.next_u32());
    score >= 0.48
}

/// Sample representative benchmark opponents for live rollout evaluation on `floor`.
fn sample_benchmarks(tower: &Tower, floor: u32, summit: bool, rng: &mut Rng) -> Vec<Vec<Unit>> {
    let mut out = Vec::with_capacity(8);
    if summit {
        let crown = tower.crown().to_vec();
        // Weight the actual Champion heavily so summit climbers solve it directly.
        out.push(crown.clone());
        out.push(crown);
        if floor > tower.initial_len() {
            append_floor_samples(tower, floor, 3, &mut out, rng);
            if floor > tower.initial_len() + 1 {
                append_floor_samples(tower, floor - 1, 2, &mut out, rng);
            }
        }
        return out;
    }

    if let Some(init) = tower.initial_enemy(floor) {
        // Starter Ghost floor: must beat Ghosts cleanly, PLUS look ahead at Floor 4
        // if real teams already exist so we don't overfit only to Ghosts.
        out.push(init.to_vec());
        out.push(init.to_vec());
        if tower.height() >= 4 {
            append_floor_samples(tower, 4, 3, &mut out, rng);
        }
        return out;
    }

    // Real floor (4..height-1): sample real challengers + this floor's boss.
    append_floor_samples(tower, floor, 6, &mut out, rng);
    if let Some(boss) = tower.boss(floor) {
        out.push(boss.to_vec());
    }
    if out.len() < 4 && floor > tower.initial_len() + 1 {
        append_floor_samples(tower, floor - 1, 4 - out.len(), &mut out, rng);
    }
    if out.is_empty() {
        out.push(tower.crown().to_vec());
    }
    out
}

fn append_floor_samples(
    tower: &Tower,
    floor: u32,
    count: usize,
    out: &mut Vec<Vec<Unit>>,
    rng: &mut Rng,
) {
    let pool = tower.challengers(floor);
    if pool.is_empty() {
        if let Some(boss) = tower.boss(floor) {
            out.push(boss.to_vec());
        }
        return;
    }
    let n = pool.len();
    let take = count.min(n);
    // Reservoir-style distinct index selection.
    let mut picked = Vec::with_capacity(take);
    for _ in 0..(take * 3) {
        if picked.len() >= take {
            break;
        }
        let idx = rng.gen_range(n);
        if !picked.contains(&idx) {
            picked.push(idx);
        }
    }
    for idx in picked {
        out.push(pool[idx].clone());
    }
}

// ---------------------------------------------------------------------------
// High-skill shop turn planner
// ---------------------------------------------------------------------------

pub fn play_shop_turn(
    shop: &mut Shop,
    strategy: Strategy,
    benchmarks: &[Vec<Unit>],
    rng: &mut Rng,
) -> usize {
    let mut fusions = 0usize;

    // 1. Floor 1 opening: free unlimited rerolls while team is empty!
    // Fish for an opening duplicate pair (Buy 3G + Stack 2G = instant Level 2)
    // that fits our strategy.
    if shop.opening() {
        hunt_opening_shop(shop, strategy);
    }

    // 2. Main shop decision loop: Fuse, Stack, Buy, Sell+Upgrade, Reroll.
    for _ in 0..24 {
        // Always check for profitable fusions first (fusing is free and unlocks scaling + slots).
        if try_best_fusion(shop, strategy, benchmarks, rng) {
            fusions += 1;
            continue;
        }

        // Check if we can profitably team-stack a bench or duplicate single into a unit.
        if try_best_team_stack(shop, strategy, benchmarks, rng) {
            continue;
        }

        // Score current state as baseline ("stop shopping / save gold").
        let eval_seed = rng.next_u32();
        let base_score = score_shop_state(shop, strategy, benchmarks, eval_seed, false);

        #[derive(Clone, Copy)]
        enum Move {
            BuyNew(usize),
            BuyStack(usize, usize),
            SellAndBuy(usize, usize),
            Reroll,
        }

        let mut best_move: Option<(f64, Move)> = None;
        let mut consider = |score: f64, mv: Move| {
            if best_move.is_none_or(|(s, _)| score > s) {
                best_move = Some((score, mv));
            }
        };

        // 2a. Candidate buys & stacks from current offers.
        for (i, offer_opt) in shop.offers.iter().enumerate() {
            let Some(offer) = offer_opt else { continue };
            let price = shop.economy.price(offer.hero.tier);

            // Stack onto existing matching team unit (costs price - 1 = 2G).
            if shop.gold >= price.saturating_sub(1) {
                for (j, unit) in shop.team.iter().enumerate() {
                    if matches(unit, offer.hero) {
                        let mut sim = shop.clone();
                        if sim.buy(i, Some(j)) {
                            // If this stack unlocks an immediate fusion, evaluate post-fusion!
                            let mut bonus = 0.0;
                            if sim.team[j].fusible()
                                && sim
                                    .team
                                    .iter()
                                    .enumerate()
                                    .any(|(k, u)| k != j && u.fusible())
                            {
                                bonus += 0.22;
                            }
                            let sc = score_shop_state(&sim, strategy, benchmarks, eval_seed, true)
                                + bonus;
                            consider(sc, Move::BuyStack(i, j));
                        }
                    }
                }
            }

            // Buy as a new unit (costs price = 3G).
            if shop.gold >= price {
                if shop.team.len() < CAPACITY {
                    let mut sim = shop.clone();
                    if sim.buy(i, None) {
                        let sc = score_shop_state(&sim, strategy, benchmarks, eval_seed, true);
                        consider(sc, Move::BuyNew(i));
                    }
                } else if shop.floor >= 3 {
                    // Full 5-unit board: test Sell weakest/low-investment unit + Buy upgrade.
                    // Never sell a multi-base fusion unless we have something wildly stronger,
                    // and prefer testing the 2 weakest candidates to stay fast.
                    let sell_candidates = weakest_sell_candidates(shop, strategy);
                    for k in sell_candidates {
                        if !shop.can_sell(k) {
                            continue;
                        }
                        let mut sim = shop.clone();
                        sim.sell(k);
                        if sim.gold >= price && sim.buy(i, None) {
                            // Require a real margin over baseline to churn a unit.
                            let sc = score_shop_state(&sim, strategy, benchmarks, eval_seed, true)
                                - 0.05;
                            consider(sc, Move::SellAndBuy(k, i));
                        }
                    }
                }
            }
        }

        // 2b. Consider rerolling if no offer beats a healthy threshold and we can
        // afford to act on a new shop.
        let min_gold_after_roll = 2;
        let roll_cost = shop.reroll_price();
        let can_use_roll =
            shop.can_reroll() && shop.gold >= roll_cost + min_gold_after_roll && !shop.opening();

        let best_action_gain = best_move.map_or(f64::NEG_INFINITY, |(s, _)| s - base_score);
        let roll_hurdle = if shop.free > 0 {
            // Free rerolls are almost always worth using if current shop doesn't have a standout buy.
            0.14
        } else if strategy == Strategy::HyperFuse {
            // HyperFuse aggressively farms Slot 0 family stacks with spare gold.
            if shop.gold >= 4 { 0.12 } else { 0.25 }
        } else if shop.gold >= 5 {
            0.10
        } else {
            0.22
        };

        if can_use_roll && best_action_gain < roll_hurdle {
            let reroll_score = base_score + 0.04;
            if best_move.is_none_or(|(s, _)| reroll_score > s) {
                best_move = Some((reroll_score, Move::Reroll));
            }
        }

        let Some((score, mv)) = best_move else {
            break;
        };
        if score <= base_score + 0.005 {
            break;
        }

        match mv {
            Move::BuyNew(i) => {
                shop.buy(i, None);
            }
            Move::BuyStack(i, j) => {
                shop.buy(i, Some(j));
            }
            Move::SellAndBuy(k, i) => {
                shop.sell(k);
                shop.buy(i, None);
            }
            Move::Reroll => {
                // Unfreeze low-value offers before rolling so we actually see fresh slots.
                for idx in 0..shop.offers.len() {
                    if shop.offers[idx].as_ref().is_some_and(|o| o.frozen) {
                        shop.freeze(idx);
                    }
                }
                if !shop.reroll() {
                    break;
                }
            }
        }
    }

    // 3. Final fusion check after all buys/stacks.
    while try_best_fusion(shop, strategy, benchmarks, rng) {
        fusions += 1;
    }

    // 4. Final tactical positioning optimization using live combat rollouts.
    if shop.team.len() > 1 {
        optimize_team_order(&mut shop.team, benchmarks, rng.next_u32());
    }

    // 5. Smart Freeze for next floor.
    apply_smart_freezes(shop, strategy);

    fusions
}

fn hunt_opening_shop(shop: &mut Shop, strategy: Strategy) {
    // Up to 16 free rolls to find a strong archetype-aligned pair (instant lvl 2!).
    for roll in 0..16 {
        let mut has_pair = false;
        let mut best_pair_aff = f64::NEG_INFINITY;
        for i in 0..shop.offers.len() {
            let Some(a) = &shop.offers[i] else { continue };
            for j in (i + 1)..shop.offers.len() {
                let Some(b) = &shop.offers[j] else { continue };
                if a.hero.name == b.hero.name {
                    has_pair = true;
                    let aff = hero_strategy_affinity(a.hero, strategy, 1);
                    best_pair_aff = best_pair_aff.max(aff);
                }
            }
        }
        // Early rolls demand a high-affinity pair; later rolls accept any pair.
        let accept = if roll < 7 {
            has_pair && best_pair_aff >= 0.45
        } else if roll < 13 {
            has_pair && best_pair_aff >= 0.05
        } else {
            has_pair
        };
        if accept {
            return;
        }
        if !shop.reroll() {
            return;
        }
    }
}

fn apply_smart_freezes(shop: &mut Shop, strategy: Strategy) {
    // Reset freezes first, then freeze up to 2 genuinely valuable offers we couldn't afford.
    for i in 0..shop.offers.len() {
        if shop.offers[i].as_ref().is_some_and(|o| o.frozen) {
            shop.freeze(i);
        }
    }
    let mut candidates: Vec<(f64, usize)> = Vec::new();
    for (i, offer_opt) in shop.offers.iter().enumerate() {
        let Some(offer) = offer_opt else { continue };
        let mut val = 0.0f64;
        // High value if it stacks onto an existing team unit (especially toward fusion!).
        for u in &shop.team {
            if matches(u, offer.hero) {
                let xp_to_lvl = u.lvl.saturating_sub(u.xp);
                val = val.max(if !u.fusible() && xp_to_lvl == 1 {
                    1.3
                } else if !u.fusible() {
                    0.95
                } else {
                    0.70
                });
            }
        }
        // Also freeze a standout high-tier archetype piece we couldn't buy this turn.
        let aff = hero_strategy_affinity(offer.hero, strategy, shop.floor);
        if offer.hero.tier >= 3 && aff >= 0.8 {
            val = val.max(0.85 + 0.1 * f64::from(offer.hero.tier));
        }
        if val >= 0.80 {
            candidates.push((val, i));
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let max_freezes = if strategy == Strategy::HyperFuse { 2 } else { 1 };
    for &(_, idx) in candidates.iter().take(max_freezes) {
        shop.freeze(idx);
    }
}

fn weakest_sell_candidates(shop: &Shop, strategy: Strategy) -> Vec<usize> {
    let mut scored: Vec<(f64, usize)> = shop
        .team
        .iter()
        .enumerate()
        .map(|(i, u)| {
            let max_tier = unit_max_tier(u);
            let sc = f64::from(u.pwr + u.hp) * 0.12
                + f64::from(u.bases.len() as u32) * 1.4
                + f64::from(u.lvl) * 0.7
                + f64::from(max_tier) * 0.45
                + unit_strategy_affinity(u, strategy, shop.floor) * 0.6;
            (sc, i)
        })
        .collect();
    scored.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().take(2).map(|(_, i)| i).collect()
}

fn try_best_team_stack(
    shop: &mut Shop,
    strategy: Strategy,
    benchmarks: &[Vec<Unit>],
    rng: &mut Rng,
) -> bool {
    let eval_seed = rng.next_u32();
    let base_score = score_shop_state(shop, strategy, benchmarks, eval_seed, false);
    let mut best: Option<(f64, usize, usize)> = None;
    for i in 0..shop.team.len() {
        for j in 0..shop.team.len() {
            if !shop.can_stack(i, j) {
                continue;
            }
            // Only team-stack if we have bench overflow OR target reaches fusible() / lvl up.
            let overflows = shop.team.len() > CAPACITY;
            let unlocks_fuse = !shop.team[j].fusible()
                && shop.team[j].xp + 1 >= shop.team[j].lvl
                && shop.team[j].lvl + 1 > shop.team[j].bases.len() as u32;
            if !overflows && !unlocks_fuse {
                continue;
            }
            let mut sim = shop.clone();
            if sim.stack(i, j) {
                let sc = score_shop_state(&sim, strategy, benchmarks, eval_seed, true);
                if sc > base_score + 0.02 && best.is_none_or(|(b, _, _)| sc > b) {
                    best = Some((sc, i, j));
                }
            }
        }
    }
    if let Some((_, i, j)) = best {
        shop.stack(i, j)
    } else {
        false
    }
}

/// Search all fusible pairs across BOTH parent directions `(a, b)` & `(b, a)`
/// and all 6 `FusionChoice` recipes, pruning dead/self-sabotaging combos and
/// validating top candidates via live combat rollouts against the floor pool.
fn try_best_fusion(
    shop: &mut Shop,
    strategy: Strategy,
    benchmarks: &[Vec<Unit>],
    rng: &mut Rng,
) -> bool {
    let fusible: Vec<usize> = shop
        .team
        .iter()
        .enumerate()
        .filter(|(_, u)| u.fusible())
        .map(|(i, _)| i)
        .collect();
    if fusible.len() < 2 {
        return false;
    }

    let eval_seed = rng.next_u32();
    let base_team = ordered_lineup(&shop.team, benchmarks, eval_seed);
    let base_combat = eval_vs_opponents(&base_team, benchmarks, eval_seed);
    let base_scale = team_scaling_value(&shop.team, strategy, shop.floor);
    // Fusing frees a board slot for another unit and compounds XP scaling,
    // especially when we already have >= 3 units or are HyperFuse.
    let fuse_slot_bonus = if shop.team.len() >= CAPACITY {
        0.16
    } else if strategy == Strategy::HyperFuse {
        0.14
    } else if shop.team.len() >= 3 {
        0.09
    } else {
        0.03
    };
    let base_total = base_combat + base_scale;

    let mut prelim: Vec<(f64, usize, usize, FusionChoice)> = Vec::new();
    for p_idx in 0..fusible.len() {
        for q_idx in (p_idx + 1)..fusible.len() {
            let a_i = fusible[p_idx];
            let b_i = fusible[q_idx];
            // Test both directions when parent levels/XP differ (prepare_merge is asymmetric!).
            let dirs: &[(usize, usize)] =
                if shop.team[a_i].lvl == shop.team[b_i].lvl
                    && shop.team[a_i].xp == shop.team[b_i].xp
                {
                    &[(a_i, b_i)]
                } else {
                    &[(a_i, b_i), (b_i, a_i)]
                };
            for &(i, j) in dirs {
                for choice in FusionChoice::ALL {
                    let Ok(cand) = FusedUnit::fuse_checked(&shop.team[i], &shop.team[j], choice)
                    else {
                        continue;
                    };
                    let pre = pre_score_fused_unit(&cand, strategy, shop.floor);
                    if pre > -5.0 {
                        prelim.push((pre, i, j, choice));
                    }
                }
            }
        }
    }
    if prelim.is_empty() {
        return false;
    }
    prelim.sort_by(|a, b| b.0.total_cmp(&a.0));

    // Combat-verify top 6 distinct candidate fusions.
    let mut best: Option<(f64, usize, usize, FusionChoice)> = None;
    for &(pre, i, j, choice) in prelim.iter().take(6) {
        let mut sim_team = shop.team.clone();
        let Ok(fused) = FusedUnit::fuse_checked(&sim_team[i], &sim_team[j], choice) else {
            continue;
        };
        sim_team[i] = fused;
        sim_team.remove(j);
        let line = ordered_lineup(&sim_team, benchmarks, eval_seed);
        let combat = eval_vs_opponents(&line, benchmarks, eval_seed);
        let scale = team_scaling_value(&sim_team, strategy, shop.floor);
        let total = combat + scale + fuse_slot_bonus + (pre * 0.025).clamp(-0.15, 0.25);
        if best.is_none_or(|(b, _, _, _)| total > b) {
            best = Some((total, i, j, choice));
        }
    }

    if let Some((best_total, i, j, choice)) = best
        && best_total >= base_total - 0.01
    {
        return shop.fuse(i, j, choice).is_ok();
    }
    false
}

/// Structural quality score of a candidate fused unit before combat rollout:
/// catches dead no-ops, self-sabotage, and rewards genuine multi-part synergies.
fn pre_score_fused_unit(u: &FusedUnit, strategy: Strategy, floor: u32) -> f64 {
    let mappings = u.preview_mappings();
    let live = mappings.iter().filter(|m| m.has_live_effect).count();
    if live == 0 {
        return -10.0;
    }
    let dead = mappings.len().saturating_sub(live);

    let mut score = f64::from(u.pwr + u.hp) * 0.25 + (live as f64) * 0.85 - (dead as f64) * 0.7;

    // Penalize obvious self-sabotage (harmful effect on allies, helpful buff on enemies)
    // and reward aligned effect/target polarity.
    for m in &mappings {
        if !m.has_live_effect {
            continue;
        }
        let target_side = target_alignment(m.trigger, m.target);
        for &eff in &u.effects {
            let eff_pol = effect_polarity(eff);
            match (target_side, eff_pol) {
                (SideAlign::Ally, 1) | (SideAlign::Enemy, -1) => score += 0.55,
                (SideAlign::Ally, -1) | (SideAlign::Enemy, 1) => score -= 2.2,
                (SideAlign::Both, _) => score += 0.1,
                _ => {}
            }
        }
    }

    // Bonus for multi-target / multi-trigger / multi-effect compounding.
    if u.triggers.len() > 1 {
        score += 0.45;
    }
    if u.targets.len() > 1 {
        score += 0.45;
    }
    if u.effects.len() > 1 {
        score += 0.55;
    }
    score += unit_strategy_affinity(u, strategy, floor) * 0.5;
    score
}

#[derive(Clone, Copy)]
enum SideAlign {
    Ally,
    Enemy,
    Both,
    Neutral,
}

fn target_alignment(trigger: Trigger, target: Target) -> SideAlign {
    match target {
        Target::Owner
        | Target::FrontAlly
        | Target::LastAlly
        | Target::RandomAlly
        | Target::AdjacentAllies
        | Target::RandomAdjacentAlly
        | Target::TwoDamagedAllies
        | Target::RandomAllyWithPlague
        | Target::RandomAllyWithBlessing => SideAlign::Ally,
        Target::FrontEnemy
        | Target::LastEnemy
        | Target::RandomEnemy
        | Target::TwoRandomEnemies
        | Target::ThreeRandomEnemiesWithRepeats
        | Target::HighestMaxHpEnemy
        | Target::HighestPowerEnemy
        | Target::RandomEnemyWithExpose
        | Target::RandomEnemyWithWeakness
        | Target::RandomEnemyWithDecay => SideAlign::Enemy,
        Target::BothFronts | Target::AllOtherUnits | Target::AllUnits => SideAlign::Both,
        Target::AllShieldedUnits | Target::AllUnitsWithVitality => SideAlign::Neutral,
        Target::TriggerTarget => match trigger {
            Trigger::AfterStrike
            | Trigger::EnemyDeath
            | Trigger::FirstEnemyDeath
            | Trigger::EnemySummon
            | Trigger::DamageDealt => SideAlign::Enemy,
            Trigger::Death
            | Trigger::AllyDeath
            | Trigger::FirstAllyDeath
            | Trigger::EveryThirdAllyDeath
            | Trigger::AllySummon
            | Trigger::DamageReceived
            | Trigger::StatusReceived => SideAlign::Ally,
            _ => SideAlign::Neutral,
        },
        Target::Caster => match trigger {
            Trigger::AfterStrike
            | Trigger::Every3Turns
            | Trigger::AllySummon
            | Trigger::DamageDealt
            | Trigger::AllyUsesExpose
            | Trigger::AllyUsesWeakness
            | Trigger::AllyUsesDecay
            | Trigger::AllyUsesBlessing
            | Trigger::AllyUsesShield
            | Trigger::AllyUsesVitality
            | Trigger::AllyUsesCharge
            | Trigger::AllyUsesRob => SideAlign::Ally,
            Trigger::Death
            | Trigger::AllyDeath
            | Trigger::FirstAllyDeath
            | Trigger::EveryThirdAllyDeath
            | Trigger::EnemySummon
            | Trigger::DamageReceived => SideAlign::Enemy,
            _ => SideAlign::Neutral,
        },
    }
}

/// +1 = beneficial to target, -1 = harmful to target, 0 = context-dependent / neutral.
fn effect_polarity(effect: Effect) -> i8 {
    match effect {
        Effect::Strength(_)
        | Effect::Vitality(_)
        | Effect::Shield(_)
        | Effect::Blessing(_)
        | Effect::BlessingPerLivingEnemy(_)
        | Effect::Growth(_)
        | Effect::Thorns(_)
        | Effect::Mend(_)
        | Effect::RemovePlague(_)
        | Effect::SummonGuardianAngel(_)
        | Effect::SummonTreant(_)
        | Effect::SummonTreantCapped { .. }
        | Effect::Summon { .. } => 1,
        Effect::Weakness(_)
        | Effect::Expose(_)
        | Effect::Decay(_)
        | Effect::MagicMissile(_)
        | Effect::Petrify(_)
        | Effect::Siphon(_)
        | Effect::Rob(_)
        | Effect::Plague(_)
        | Effect::Doom(_)
        | Effect::Ritual
        | Effect::Betray
        | Effect::LevelDamage(_)
        | Effect::PowerDamage => -1,
        Effect::Amnesia(_) | Effect::Charge(_) | Effect::FullCopy => 0,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// State scoring, combat evaluation & tactical positioning
// ---------------------------------------------------------------------------

fn score_shop_state(
    shop: &Shop,
    strategy: Strategy,
    benchmarks: &[Vec<Unit>],
    eval_seed: u32,
    fast_order: bool,
) -> f64 {
    if shop.team.is_empty() {
        return -10.0;
    }
    let line = if fast_order {
        heuristic_ordered_lineup(&shop.team)
    } else {
        ordered_lineup(&shop.team, benchmarks, eval_seed)
    };
    let combat = eval_vs_opponents(&line, benchmarks, eval_seed);
    let scaling = team_scaling_value(&shop.team, strategy, shop.floor);
    // Small gold conservation value so we don't burn gold on marginal filler.
    let gold_val = f64::from(shop.gold) * 0.018;
    combat + scaling + gold_val
}

fn eval_vs_opponents(team: &[Unit], opponents: &[Vec<Unit>], seed: u32) -> f64 {
    if opponents.is_empty() {
        return 0.5;
    }
    let mut sum = 0.0;
    for (idx, opp) in opponents.iter().enumerate() {
        let s0 = seed.wrapping_add((idx as u32).wrapping_mul(0x9E37_79B9));
        let s1 = s0.wrapping_mul(0x85EB_CA6B) ^ 0xC2B2_AE35;
        let teams = [team.to_vec(), opp.clone()];
        let rounds = simulate_lineups_with_side_seeds(&teams, [s0, s1]);
        let last = rounds.last().unwrap();
        let res = ResultKind::from_round(last);
        let after = last.after();
        let score = match res {
            ResultKind::Win => {
                let allies: usize = after.living(0).count();
                let hp: u32 = after
                    .living(0)
                    .map(|slot| u32::from(after[slot.0][slot.1].stats().health))
                    .sum();
                1.0 + 0.14 * (allies as f64 / 5.0) + 0.06 * (hp as f64 / 40.0).min(1.0)
            }
            ResultKind::Draw => 0.44,
            ResultKind::Loss => {
                let enemies: usize = after.living(1).count();
                0.12 * (1.0 - (enemies as f64 / 5.0).min(1.0))
            }
            ResultKind::Stalled => 0.08,
        };
        sum += score;
    }
    sum / opponents.len() as f64
}

fn heuristic_ordered_lineup(team: &[FusedUnit]) -> Vec<Unit> {
    let mut units = team.to_vec();
    units.sort_by(|a, b| {
        front_preference(b)
            .total_cmp(&front_preference(a))
            .then_with(|| (b.hp + b.pwr).cmp(&(a.hp + a.pwr)))
    });
    lineup(&units)
}

fn ordered_lineup(team: &[FusedUnit], benchmarks: &[Vec<Unit>], eval_seed: u32) -> Vec<Unit> {
    let mut units = team.to_vec();
    optimize_team_order(&mut units, benchmarks, eval_seed);
    lineup(&units)
}

fn optimize_team_order(team: &mut [FusedUnit], benchmarks: &[Vec<Unit>], eval_seed: u32) {
    if team.len() <= 1 {
        return;
    }
    // Seed with heuristic tactical ordering.
    team.sort_by(|a, b| {
        front_preference(b)
            .total_cmp(&front_preference(a))
            .then_with(|| (b.hp + b.pwr).cmp(&(a.hp + a.pwr)))
    });
    if benchmarks.is_empty() {
        return;
    }
    let active = team.len().min(CAPACITY);
    let subset = &benchmarks[..benchmarks.len().min(4)];
    let mut best_score = eval_vs_opponents(&lineup(team), subset, eval_seed);

    // 1-pass pairwise swap hill-climb on the active 5 slots.
    for i in 0..active {
        for j in (i + 1)..active {
            team.swap(i, j);
            let sc = eval_vs_opponents(&lineup(team), subset, eval_seed);
            if sc > best_score + 0.004 {
                best_score = sc;
            } else {
                team.swap(i, j);
            }
        }
    }
}

/// Higher = belongs closer to Front (slot 0); lower = belongs in Back (slot 4).
fn front_preference(u: &FusedUnit) -> f64 {
    let mut pref = f64::from(u.hp) * 0.35 - f64::from(u.pwr) * 0.1;
    for &tr in &u.triggers {
        match tr {
            Trigger::AfterStrike | Trigger::DamageReceived | Trigger::DamageDealt => pref += 3.0,
            Trigger::Death => pref += 2.2,
            Trigger::AllyDeath
            | Trigger::FirstAllyDeath
            | Trigger::EveryThirdAllyDeath
            | Trigger::EnemyDeath
            | Trigger::FirstEnemyDeath
            | Trigger::AnyDeath
            | Trigger::Every3Turns
            | Trigger::AllySummon
            | Trigger::EnemySummon => pref -= 2.4,
            tr if tr.watched_ability().is_some() => pref -= 2.8,
            Trigger::StatusReceived => pref += 0.8,
            _ => {}
        }
    }
    for &eff in &u.effects {
        match eff {
            Effect::Shield(_) | Effect::Thorns(_) | Effect::Petrify(_) => pref += 0.6,
            Effect::MagicMissile(_) | Effect::Mend(_) | Effect::Blessing(_) => pref -= 0.4,
            _ => {}
        }
    }
    pref
}

// ---------------------------------------------------------------------------
// Scaling value & structural strategy affinity (zero hardcoded hero names!)
// ---------------------------------------------------------------------------

fn team_scaling_value(team: &[FusedUnit], strategy: Strategy, floor: u32) -> f64 {
    let active = &team[..team.len().min(CAPACITY)];
    let pool = HeroPool::default_pool();
    let mut score = 0.0;

    // Board width matters early so we don't bleed lives on Floors 2-5.
    let target_width = match floor {
        1 => 2,
        2 => 3,
        3 => 4,
        _ => 5,
    };
    let width_bonus = (active.len().min(target_width) as f64) * 0.095;
    score += width_bonus;

    let mut houses: HashSet<&'static str> = HashSet::new();
    let mut emitted_abilities: HashSet<AbilityKind> = HashSet::new();
    let mut watched_abilities: Vec<AbilityKind> = Vec::new();
    let mut fusible_count = 0usize;
    let mut has_summoner = false;
    let mut has_summon_payoff = false;
    let mut has_death_fodder = false;
    let mut has_ally_death_payoff = false;

    for u in active {
        let max_tier = unit_max_tier(u);
        score += f64::from(u.lvl) * 0.065;
        score += f64::from(u.xp) * 0.03;
        score += f64::from(u.bases.len().saturating_sub(1) as u32) * 0.14;
        score += f64::from(max_tier) * 0.028;
        score += unit_strategy_affinity(u, strategy, floor) * 0.075;

        if u.fusible() {
            fusible_count += 1;
        }
        for b in &u.bases {
            if let Some(h) = pool.get(b) {
                houses.insert(h.house.as_str());
            }
        }
        for &eff in &u.effects {
            if let Some(ab) = eff.ability_kind() {
                emitted_abilities.insert(ab);
            }
            if eff.is_summon() || matches!(eff, Effect::Plague(_) | Effect::Doom(_) | Effect::Ritual)
            {
                has_summoner = true;
            }
        }
        for &tr in &u.triggers {
            if let Some(ab) = tr.watched_ability() {
                watched_abilities.push(ab);
            }
            if matches!(tr, Trigger::AllySummon) {
                has_summon_payoff = true;
            }
            if matches!(tr, Trigger::Death) {
                has_death_fodder = true;
            }
            if matches!(
                tr,
                Trigger::AllyDeath | Trigger::FirstAllyDeath | Trigger::EveryThirdAllyDeath
            ) {
                has_ally_death_payoff = true;
            }
        }
    }

    // Having 2 fusible units ready is strong; having 1 ready is good progress.
    score += match fusible_count {
        0 => 0.0,
        1 => 0.06,
        _ => 0.15,
    };

    // Real cross-unit synergies (works for ANY strategy!).
    for ab in watched_abilities {
        if emitted_abilities.contains(&ab) {
            score += 0.16;
        } else {
            score -= 0.08;
        }
    }
    if has_summoner && has_summon_payoff {
        score += 0.14;
    }
    if has_death_fodder && has_ally_death_payoff {
        score += 0.08;
    }

    // Slot 0 Family-Slot concentration bonus (especially strong for HyperFuse).
    let house_count = houses.len();
    if active.len() >= 2 {
        let house_weight = if strategy == Strategy::HyperFuse {
            0.09
        } else {
            0.03
        };
        if house_count <= 2 {
            score += house_weight * 2.0;
        } else if house_count == 3 {
            score += house_weight;
        }
    }

    score
}

fn unit_max_tier(u: &FusedUnit) -> u8 {
    let pool = HeroPool::default_pool();
    u.bases
        .iter()
        .filter_map(|b| pool.get(b).map(|h| h.tier))
        .max()
        .unwrap_or(1)
}

fn unit_strategy_affinity(u: &FusedUnit, strategy: Strategy, floor: u32) -> f64 {
    let pool = HeroPool::default_pool();
    let mut sum = 0.0;
    let mut n = 0.0;
    for b in &u.bases {
        if let Some(h) = pool.get(b) {
            sum += hero_strategy_affinity(h, strategy, floor);
            n += 1.0;
        }
    }
    if n > 0.0 { sum / n } else { 0.0 }
}

fn hero_strategy_affinity(h: &Hero, strategy: Strategy, floor: u32) -> f64 {
    let tr = h.trigger;
    let tg = h.target;
    let ef = h.effect;
    let tier_bonus = if floor >= 7 {
        f64::from(h.tier) * 0.12
    } else {
        f64::from(h.tier) * 0.06
    };

    let base = match strategy {
        Strategy::Vanguard => {
            let mut v = 0.0;
            if matches!(tr, Trigger::AfterStrike | Trigger::DamageReceived) {
                v += 0.7;
            }
            if matches!(
                ef,
                Effect::Strength(_)
                    | Effect::Vitality(_)
                    | Effect::Blessing(_)
                    | Effect::Growth(_)
                    | Effect::Shield(_)
                    | Effect::Thorns(_)
                    | Effect::Mend(_)
                    | Effect::Siphon(_)
                    | Effect::Petrify(_)
            ) {
                v += 0.75;
            }
            if h.stats.health >= 5 {
                v += 0.25;
            }
            v
        }
        Strategy::Martyr => {
            let mut v = 0.0;
            if matches!(
                tr,
                Trigger::Death
                    | Trigger::AllyDeath
                    | Trigger::FirstAllyDeath
                    | Trigger::EveryThirdAllyDeath
                    | Trigger::AnyDeath
                    | Trigger::EnemyDeath
                    | Trigger::FirstEnemyDeath
            ) {
                v += 0.8;
            }
            if matches!(
                ef,
                Effect::MagicMissile(_)
                    | Effect::LevelDamage(_)
                    | Effect::PowerDamage
                    | Effect::BlessingPerLivingEnemy(_)
                    | Effect::Ritual
                    | Effect::Strength(_)
                    | Effect::Vitality(_)
            ) {
                v += 0.65;
            }
            v
        }
        Strategy::Swarm => {
            let mut v = 0.0;
            if ef.is_summon() {
                v += 1.25;
            }
            if matches!(tr, Trigger::AllySummon | Trigger::EnemySummon) {
                v += 1.0;
            }
            if matches!(ef, Effect::Plague(_) | Effect::Doom(_) | Effect::Ritual) {
                v += 0.6;
            }
            if matches!(
                tr,
                Trigger::AllyDeath | Trigger::EveryThirdAllyDeath | Trigger::AnyDeath
            ) {
                v += 0.5;
            }
            v
        }
        Strategy::Hexer => {
            let mut v = 0.0;
            if matches!(
                ef,
                Effect::Weakness(_)
                    | Effect::Expose(_)
                    | Effect::Decay(_)
                    | Effect::Amnesia(_)
                    | Effect::Rob(_)
                    | Effect::Betray
                    | Effect::Petrify(_)
            ) {
                v += 0.9;
            }
            if matches!(tr, Trigger::StatusReceived) {
                v += 0.7;
            }
            if matches!(
                tg,
                Target::RandomEnemyWithExpose
                    | Target::RandomEnemyWithWeakness
                    | Target::RandomEnemyWithDecay
                    | Target::AllShieldedUnits
                    | Target::HighestPowerEnemy
                    | Target::TwoRandomEnemies
                    | Target::ThreeRandomEnemiesWithRepeats
            ) {
                v += 0.45;
            }
            v
        }
        Strategy::Affliction => {
            let mut v = 0.0;
            if matches!(tr, Trigger::Every3Turns) {
                v += 1.0;
            }
            if matches!(
                ef,
                Effect::Plague(_) | Effect::RemovePlague(_) | Effect::Doom(_) | Effect::Ritual
            ) {
                v += 1.15;
            }
            if matches!(
                ef,
                Effect::Shield(_) | Effect::Mend(_) | Effect::Vitality(_) | Effect::Petrify(_)
            ) {
                v += 0.4;
            }
            v
        }
        Strategy::Catalyst => {
            let mut v = 0.0;
            if tr.watched_ability().is_some() {
                v += 1.15;
            }
            if matches!(ef, Effect::FullCopy | Effect::Charge(_)) {
                v += 1.05;
            }
            if ef.ability_kind().is_some() {
                v += 0.5;
            }
            v
        }
        Strategy::HyperFuse => {
            let mut v = f64::from(h.stats.power + h.stats.health) * 0.08;
            if matches!(
                ef,
                Effect::Blessing(_)
                    | Effect::Growth(_)
                    | Effect::Strength(_)
                    | Effect::Vitality(_)
                    | Effect::LevelDamage(_)
                    | Effect::PowerDamage
                    | Effect::Siphon(_)
                    | Effect::FullCopy
            ) {
                v += 0.55;
            }
            v
        }
        Strategy::TempoPivot => {
            // Minimal archetype bias: pure stat efficiency + tier growth.
            f64::from(h.stats.power + h.stats.health) * 0.1 + tier_bonus * 1.5
        }
    };

    base + tier_bonus
}

// ---------------------------------------------------------------------------
// Pool trimming & diversity selection
// ---------------------------------------------------------------------------

fn team_signature(team: &[Unit]) -> String {
    team.iter()
        .map(|u| {
            if let Some(f) = &u.hero {
                format!("{}:{}/{}L{}", f.name(), f.pwr, f.hp, f.lvl)
            } else {
                format!("Plain:{}/{}", u.stats.power, u.stats.health)
            }
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn team_bases(team: &[Unit]) -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    for u in team {
        if let Some(f) = &u.hero {
            for b in &f.bases {
                s.insert(b.clone());
            }
        }
    }
    s
}

/// Deduplicate identical lineups on each real floor and select up to `max_per_floor`
/// teams greedily maximizing hero diversity while keeping the strongest late-season builds.
fn trim_tower_pool(tower: &mut Tower, max_per_floor: usize, seed: u64) {
    let init_len = tower.initial_len() as usize;
    let mut rng = Rng::derive(seed, 0x721A, 0);
    for (idx, floor) in tower.floors_mut().iter_mut().enumerate() {
        if idx < init_len {
            floor.challengers.clear();
            continue;
        }
        // Deduplicate exact signatures (keep later/fresher runs when duplicated).
        let mut seen = HashSet::new();
        let mut unique = Vec::new();
        for team in floor.challengers.iter().rev() {
            let sig = team_signature(team);
            if seen.insert(sig) {
                unique.push(team.clone());
            }
        }
        unique.reverse();

        if unique.len() <= max_per_floor {
            floor.challengers = unique;
            continue;
        }

        // Greedy max-coverage diversity selection: pick teams that introduce unseen
        // hero bases first, breaking ties slightly toward later (stronger-meta) runs.
        let bases: Vec<BTreeSet<String>> = unique.iter().map(|t| team_bases(t)).collect();
        let mut chosen_idx = Vec::with_capacity(max_per_floor);
        let mut covered: BTreeMap<String, usize> = BTreeMap::new();
        let mut used = vec![false; unique.len()];

        for _ in 0..max_per_floor {
            let mut best = None;
            for (i, bset) in bases.iter().enumerate() {
                if used[i] {
                    continue;
                }
                let novelty: f64 = bset
                    .iter()
                    .map(|b| 1.0 / (1.0 + *covered.get(b).unwrap_or(&0) as f64))
                    .sum();
                let recency = (i as f64 / unique.len() as f64) * 0.35;
                let jitter = (rng.gen_range(1000) as f64) * 1e-6;
                let sc = novelty + recency + jitter;
                if best.is_none_or(|(bs, _)| sc > bs) {
                    best = Some((sc, i));
                }
            }
            let Some((_, pick)) = best else { break };
            used[pick] = true;
            chosen_idx.push(pick);
            for b in &bases[pick] {
                *covered.entry(b.clone()).or_insert(0) += 1;
            }
        }
        chosen_idx.sort_unstable();
        floor.challengers = chosen_idx.into_iter().map(|i| unique[i].clone()).collect();
    }
}
