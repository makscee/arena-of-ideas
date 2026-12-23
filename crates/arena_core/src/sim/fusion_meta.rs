//! 2-parent fusion stress test (all 6 legal `FusionChoice` outcomes) and
//! evolutionary Nash-equilibrium + Elo-MMR 5v5 team-meta solver.
use crate::{
    duel,
    fusion::{FusedUnit, FusionChoice},
    sim::engine::{
        PathologyExample, Rng, TelemetryAccumulator, matchup_is_stochastic, par_map, run_battle,
    },
    tier_one::{Hero, HeroPool},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Evaluation record for one legal 2-parent fusion outcome.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FusionOutcomeStats {
    pub parent_a: String,
    pub parent_b: String,
    pub choice: (i8, i8, i8),
    pub name: String,
    pub summary: String,
    pub power: u16,
    pub health: u16,
    pub live_mappings: usize,
    pub total_mappings: usize,
    pub gauntlet_1v1_score: f64,
    pub team_5v5_score: f64,
    pub stall_rate: f64,
    pub max_strikes: usize,
    pub avg_reactions_per_battle: f64,
    pub is_dominant_outlier: bool,
    pub is_stall_loop: bool,
    pub is_dead_component: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stall_repro: Option<PathologyExample>,
}

/// Aggregated fusion performance for one component (trigger, target, effect, or parent hero).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentFusionStats {
    pub label: String,
    pub fusion_count: usize,
    pub avg_team_5v5_score: f64,
    pub avg_gauntlet_1v1_score: f64,
    pub avg_stall_rate: f64,
    pub dominant_count: usize,
    pub dead_count: usize,
}

/// Full 2-parent fusion stress test report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FusionStressReport {
    pub pairs_tested: usize,
    pub outcomes_evaluated: usize,
    pub exhaustive: bool,
    pub dominant_count: usize,
    pub stall_loop_count: usize,
    pub dead_component_count: usize,
    pub max_team_5v5_score: f64,
    pub min_team_5v5_score: f64,
    pub mean_team_5v5_score: f64,
    pub mean_stall_rate: f64,
    pub top_dominant: Vec<FusionOutcomeStats>,
    pub stall_loops: Vec<FusionOutcomeStats>,
    pub dead_combos: Vec<FusionOutcomeStats>,
    pub by_parent: Vec<ComponentFusionStats>,
    pub by_trigger: Vec<ComponentFusionStats>,
    pub by_target: Vec<ComponentFusionStats>,
    pub by_effect: Vec<ComponentFusionStats>,
}

#[derive(Clone)]
pub struct FusionCandidate {
    pub parent_a: usize,
    pub parent_b: usize,
    pub choice: FusionChoice,
    pub unit: FusedUnit,
}

/// Enumerate all legal 2-parent fusions (`FusionChoice::ALL` per pair).
/// Exhaustive for pools up to `max_exhaustive_heroes` (default 16: up to 136 pairs x 6 = 816 units);
/// stratified deterministic pair sampling for larger multi-tier pools.
pub fn generate_fusion_candidates(
    pool: &HeroPool,
    seed: u64,
    max_pairs: usize,
) -> (Vec<FusionCandidate>, usize, bool) {
    let heroes = pool.heroes();
    let n = heroes.len();
    let mut all_pairs = Vec::with_capacity(n * (n + 1) / 2);
    for i in 0..n {
        for j in i..n {
            all_pairs.push((i, j));
        }
    }
    let exhaustive = all_pairs.len() <= max_pairs;
    let selected_pairs = if exhaustive {
        all_pairs
    } else {
        let mut rng = Rng::derive(seed, 0xF051, 0);
        // Ensure every hero gets covered across both intra-tier and cross-tier pairs.
        let mut chosen = Vec::with_capacity(max_pairs);
        for i in 0..n {
            let partner = (i + 1 + rng.gen_range(n.saturating_sub(1).max(1))) % n;
            let p = if i <= partner { (i, partner) } else { (partner, i) };
            if !chosen.contains(&p) && chosen.len() < max_pairs {
                chosen.push(p);
            }
        }
        rng.shuffle(&mut all_pairs);
        for p in all_pairs {
            if chosen.len() >= max_pairs {
                break;
            }
            if !chosen.contains(&p) {
                chosen.push(p);
            }
        }
        chosen.sort_unstable();
        chosen
    };

    let mut out = Vec::with_capacity(selected_pairs.len() * 6);
    for &(i, j) in &selected_pairs {
        let ua = heroes[i].to_fused();
        let ub = heroes[j].to_fused();
        for choice in FusionChoice::ALL {
            let unit = FusedUnit::fuse_unrestricted(&ua, &ub, choice);
            out.push(FusionCandidate {
                parent_a: i,
                parent_b: j,
                choice,
                unit,
            });
        }
    }
    (out, selected_pairs.len(), exhaustive)
}

/// Systematically stress-test 2-parent fusions across 1v1 gauntlets and 5v5 team integration.
pub fn evaluate_fusion_stress(
    pool: &HeroPool,
    seed: u64,
    max_pairs: usize,
    team_trials_per_fusion: usize,
    threads: usize,
    verify_seat_swap: bool,
) -> (FusionStressReport, Vec<FusionCandidate>, TelemetryAccumulator) {
    let heroes = pool.heroes();
    let n = heroes.len();
    let (candidates, pairs_tested, exhaustive) = generate_fusion_candidates(pool, seed, max_pairs);

    // Pre-build deterministic 1v1 gauntlet opponent indices (all heroes when N <= 16, else 16 stratified).
    let gauntlet_opps: Vec<usize> = if n <= 16 {
        (0..n).collect()
    } else {
        let mut rng = Rng::derive(seed, 0xF052, 0);
        let mut idx: Vec<usize> = (0..n).collect();
        rng.shuffle(&mut idx);
        idx.truncate(16);
        idx.sort_unstable();
        idx
    };

    let evals = par_map(&candidates, threads, |c_idx, cand| {
        let mut rng = Rng::derive(seed, 0xF053, c_idx as u64);
        let mut tel = TelemetryAccumulator::default();
        let mappings = cand.unit.preview_mappings();
        let live_mappings = mappings.iter().filter(|m| m.has_live_effect).count();
        let total_mappings = mappings.len();

        let fused_duel = duel::Unit::from_fused(0, cand.unit.clone());
        let mut g_score_sum = 0.0;
        let mut g_count = 0usize;
        let mut stalls = 0usize;
        let mut total_battles = 0usize;
        let mut max_strikes = 0usize;
        let mut rxn_sum = 0u64;
        let mut stall_repro: Option<PathologyExample> = None;

        // 1) 1v1 gauntlet against unfused pool + mirror self-duel (catches shield/weakness stall mirrors!)
        for &opp_idx in &gauntlet_opps {
            let teams: duel::Teams = [
                vec![fused_duel.clone()],
                vec![duel::Unit::from_hero(0, &heroes[opp_idx])],
            ];
            let reps = if matchup_is_stochastic(&teams) { 2 } else { 1 };
            for _ in 0..reps {
                let seeds = [rng.next_u32(), rng.next_u32()];
                let (st, sym) = run_battle(&teams, seeds, verify_seat_swap);
                tel.record("fusion_1v1", &teams, seeds, &st, verify_seat_swap, sym);
                g_score_sum += st.outcome.left_score();
                g_count += 1;
                total_battles += 1;
                max_strikes = max_strikes.max(st.strikes);
                rxn_sum += u64::from(st.unit_reactions_fired[0][0]);
                if st.outcome.is_stall() || st.strikes >= 40 {
                    if st.outcome.is_stall() {
                        stalls += 1;
                    }
                    if stall_repro.is_none() {
                        stall_repro = Some(PathologyExample::from_teams(
                            "fusion_stall_loop",
                            "fusion_1v1",
                            &teams,
                            seeds,
                            st.strikes,
                            format!("outcome={:?}, strikes={}", st.outcome, st.strikes),
                        ));
                    }
                }
            }
        }
        // Mirror 1v1 (fused vs itself) to detect infinite sustain/shield/0-power mirror loops.
        {
            let teams: duel::Teams = [vec![fused_duel.clone()], vec![fused_duel.clone()]];
            let seeds = [rng.next_u32(), rng.next_u32()];
            let (st, sym) = run_battle(&teams, seeds, verify_seat_swap);
            tel.record("fusion_mirror_1v1", &teams, seeds, &st, verify_seat_swap, sym);
            total_battles += 1;
            max_strikes = max_strikes.max(st.strikes);
            rxn_sum += u64::from(st.unit_reactions_fired[0][0]);
            if st.outcome.is_stall() || st.strikes >= 40 {
                if st.outcome.is_stall() {
                    stalls += 1;
                }
                if stall_repro.is_none() {
                    stall_repro = Some(PathologyExample::from_teams(
                        "fusion_stall_loop",
                        "fusion_mirror_1v1",
                        &teams,
                        seeds,
                        st.strikes,
                        format!("mirror outcome={:?}, strikes={}", st.outcome, st.strikes),
                    ));
                }
            }
        }

        // 2) 5v5 team integration: slot fused unit into front (0), mid (2), and back (4) positions
        //    against 5v5 teams containing a peer fusion so strength is measured on real 5v5 boards!
        let mut team_score_sum = 0.0;
        let trials = team_trials_per_fusion.max(3);
        for t in 0..trials {
            let slot_pos = match t % 3 {
                0 => 0,
                1 => 2,
                _ => 4,
            };
            let mut left = Vec::with_capacity(5);
            for pos in 0..5 {
                if pos == slot_pos {
                    let mut u = fused_duel.clone();
                    u.art = pos;
                    left.push(u);
                } else {
                    let h = rng.gen_range(n);
                    left.push(duel::Unit::from_hero(pos, &heroes[h]));
                }
            }
            // Opponent team also carries one random peer fusion at the same slot so scores center near 50%!
            let peer_idx = rng.gen_range(candidates.len());
            let mut right = Vec::with_capacity(5);
            for pos in 0..5 {
                if pos == slot_pos {
                    right.push(duel::Unit::from_fused(pos, candidates[peer_idx].unit.clone()));
                } else {
                    let h = rng.gen_range(n);
                    right.push(duel::Unit::from_hero(pos, &heroes[h]));
                }
            }
            let teams: duel::Teams = [left, right];
            let seeds = [rng.next_u32(), rng.next_u32()];
            let (st, sym) = run_battle(&teams, seeds, verify_seat_swap);
            tel.record("fusion_5v5", &teams, seeds, &st, verify_seat_swap, sym);
            team_score_sum += st.outcome.left_score();
            total_battles += 1;
            max_strikes = max_strikes.max(st.strikes);
            rxn_sum += u64::from(st.unit_reactions_fired[0][slot_pos]);
            if st.outcome.is_stall() || st.strikes >= 40 {
                if st.outcome.is_stall() {
                    stalls += 1;
                }
                if stall_repro.is_none() {
                    stall_repro = Some(PathologyExample::from_teams(
                        "fusion_stall_loop",
                        "fusion_5v5",
                        &teams,
                        seeds,
                        st.strikes,
                        format!("5v5 outcome={:?}, strikes={}", st.outcome, st.strikes),
                    ));
                }
            }
        }

        let gauntlet_1v1_score = g_score_sum / g_count.max(1) as f64;
        let team_5v5_score = team_score_sum / trials as f64;
        let stall_rate = stalls as f64 / total_battles.max(1) as f64;
        let avg_reactions = rxn_sum as f64 / total_battles.max(1) as f64;

        let is_dominant_outlier = team_5v5_score >= 0.72 || gauntlet_1v1_score >= 0.90;
        let is_stall_loop = stall_rate >= 0.05 || max_strikes >= 40;
        let is_dead_component =
            live_mappings == 0 || (avg_reactions < 0.01 && team_5v5_score < 0.42);

        let stat = FusionOutcomeStats {
            parent_a: heroes[cand.parent_a].name.clone(),
            parent_b: heroes[cand.parent_b].name.clone(),
            choice: cand.choice.as_i8(),
            name: cand.unit.name(),
            summary: cand.unit.ability_summary(),
            power: cand.unit.pwr,
            health: cand.unit.hp,
            live_mappings,
            total_mappings,
            gauntlet_1v1_score,
            team_5v5_score,
            stall_rate,
            max_strikes,
            avg_reactions_per_battle: avg_reactions,
            is_dominant_outlier,
            is_stall_loop,
            is_dead_component,
            stall_repro,
        };
        (stat, tel)
    });

    let mut all_stats = Vec::with_capacity(evals.len());
    let mut total_tel = TelemetryAccumulator::default();
    for (st, tel) in evals {
        all_stats.push(st);
        total_tel.merge(tel);
    }

    // Aggregate per-component stats deterministically using BTreeMap.
    let mut by_parent_map: BTreeMap<String, Vec<&FusionOutcomeStats>> = BTreeMap::new();
    let mut by_trigger_map: BTreeMap<String, Vec<&FusionOutcomeStats>> = BTreeMap::new();
    let mut by_target_map: BTreeMap<String, Vec<&FusionOutcomeStats>> = BTreeMap::new();
    let mut by_effect_map: BTreeMap<String, Vec<&FusionOutcomeStats>> = BTreeMap::new();

    for (idx, st) in all_stats.iter().enumerate() {
        by_parent_map.entry(st.parent_a.clone()).or_default().push(st);
        if st.parent_b != st.parent_a {
            by_parent_map.entry(st.parent_b.clone()).or_default().push(st);
        }
        let u = &candidates[idx].unit;
        for &tr in &u.triggers {
            by_trigger_map.entry(tr.name().to_string()).or_default().push(st);
        }
        for &tg in &u.targets {
            by_target_map.entry(tg.name().to_string()).or_default().push(st);
        }
        for &ef in &u.effects {
            by_effect_map.entry(ef.to_string()).or_default().push(st);
        }
    }

    let agg = |map: BTreeMap<String, Vec<&FusionOutcomeStats>>| -> Vec<ComponentFusionStats> {
        let mut v: Vec<ComponentFusionStats> = map
            .into_iter()
            .map(|(label, list)| {
                let c = list.len().max(1) as f64;
                ComponentFusionStats {
                    label,
                    fusion_count: list.len(),
                    avg_team_5v5_score: list.iter().map(|s| s.team_5v5_score).sum::<f64>() / c,
                    avg_gauntlet_1v1_score: list.iter().map(|s| s.gauntlet_1v1_score).sum::<f64>()
                        / c,
                    avg_stall_rate: list.iter().map(|s| s.stall_rate).sum::<f64>() / c,
                    dominant_count: list.iter().filter(|s| s.is_dominant_outlier).count(),
                    dead_count: list.iter().filter(|s| s.is_dead_component).count(),
                }
            })
            .collect();
        v.sort_by(|a, b| {
            b.avg_team_5v5_score
                .total_cmp(&a.avg_team_5v5_score)
                .then_with(|| a.label.cmp(&b.label))
        });
        v
    };

    let dominant_count = all_stats.iter().filter(|s| s.is_dominant_outlier).count();
    let stall_loop_count = all_stats.iter().filter(|s| s.is_stall_loop).count();
    let dead_component_count = all_stats.iter().filter(|s| s.is_dead_component).count();

    let max_team_5v5_score = all_stats
        .iter()
        .map(|s| s.team_5v5_score)
        .fold(0.0f64, f64::max);
    let min_team_5v5_score = all_stats
        .iter()
        .map(|s| s.team_5v5_score)
        .fold(1.0f64, f64::min);
    let mean_team_5v5_score = all_stats.iter().map(|s| s.team_5v5_score).sum::<f64>()
        / all_stats.len().max(1) as f64;
    let mean_stall_rate =
        all_stats.iter().map(|s| s.stall_rate).sum::<f64>() / all_stats.len().max(1) as f64;

    let mut top_dominant = all_stats.clone();
    top_dominant.sort_by(|a, b| {
        b.team_5v5_score
            .total_cmp(&a.team_5v5_score)
            .then_with(|| b.gauntlet_1v1_score.total_cmp(&a.gauntlet_1v1_score))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.choice.cmp(&b.choice))
    });
    top_dominant.truncate(15);

    let mut stall_loops: Vec<FusionOutcomeStats> = all_stats
        .iter()
        .filter(|s| s.is_stall_loop)
        .cloned()
        .collect();
    stall_loops.sort_by(|a, b| {
        b.stall_rate
            .total_cmp(&a.stall_rate)
            .then_with(|| b.max_strikes.cmp(&a.max_strikes))
            .then_with(|| a.name.cmp(&b.name))
    });
    stall_loops.truncate(15);

    let mut dead_combos: Vec<FusionOutcomeStats> = all_stats
        .iter()
        .filter(|s| s.is_dead_component)
        .cloned()
        .collect();
    dead_combos.sort_by(|a, b| {
        a.live_mappings
            .cmp(&b.live_mappings)
            .then_with(|| a.team_5v5_score.total_cmp(&b.team_5v5_score))
            .then_with(|| a.name.cmp(&b.name))
    });
    dead_combos.truncate(15);

    let report = FusionStressReport {
        pairs_tested,
        outcomes_evaluated: all_stats.len(),
        exhaustive,
        dominant_count,
        stall_loop_count,
        dead_component_count,
        max_team_5v5_score,
        min_team_5v5_score,
        mean_team_5v5_score,
        mean_stall_rate,
        top_dominant,
        stall_loops,
        dead_combos,
        by_parent: agg(by_parent_map),
        by_trigger: agg(by_trigger_map),
        by_target: agg(by_target_map),
        by_effect: agg(by_effect_map),
    };

    // Rank candidates by 5v5 score so the evolutionary meta solver can draw strong fusions too.
    let mut indexed: Vec<(usize, f64)> = all_stats
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.team_5v5_score))
        .collect();
    indexed.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let ranked_candidates = indexed
        .into_iter()
        .map(|(i, _)| candidates[i].clone())
        .collect();

    (report, ranked_candidates, total_tel)
}

// ---------------------------------------------------------------------------
// Evolutionary / Nash Equilibrium / Elo-MMR Team-Meta Solver
// ---------------------------------------------------------------------------

/// One unit slot in a 5-unit meta team genome: either an unfused hero or a 2-parent fusion.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum TeamSlot {
    Unfused(usize),
    Fused {
        parent_a: usize,
        parent_b: usize,
        choice: FusionChoice,
    },
}

impl TeamSlot {
    fn to_unit(&self, art: usize, heroes: &[Hero]) -> duel::Unit {
        match *self {
            Self::Unfused(h) => duel::Unit::from_hero(art, &heroes[h]),
            Self::Fused {
                parent_a,
                parent_b,
                choice,
            } => {
                let ua = heroes[parent_a].to_fused();
                let ub = heroes[parent_b].to_fused();
                duel::Unit::from_fused(art, FusedUnit::fuse_unrestricted(&ua, &ub, choice))
            }
        }
    }

    fn label(&self, heroes: &[Hero]) -> String {
        match *self {
            Self::Unfused(h) => heroes[h].name.clone(),
            Self::Fused {
                parent_a,
                parent_b,
                choice,
            } => {
                let (t, g, e) = choice.as_i8();
                format!(
                    "{}+{}({t},{g},{e})",
                    heroes[parent_a].name, heroes[parent_b].name
                )
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MetaTeamSummary {
    pub lineup: Vec<String>,
    pub fused_slots: usize,
    pub nash_weight: f64,
    pub elo_mmr: f64,
    pub win_rate_vs_meta: f64,
    pub avg_win_rate: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroEquilibriumStats {
    pub name: String,
    pub tier: u8,
    pub power: u16,
    pub health: u16,
    /// Weighted share of slots (unfused + fusion parents) in Nash equilibrium teams.
    pub nash_pick_rate: f64,
    /// Weighted share of unfused slots in Nash equilibrium teams.
    pub unfused_nash_share: f64,
    /// Weighted share of fusion parent slots in Nash equilibrium teams.
    pub fusion_parent_nash_share: f64,
    /// Weighted win-rate of teams containing this hero against the Nash equilibrium.
    pub meta_win_rate: f64,
    /// Mean Elo-MMR of final-generation teams containing this hero minus 1500.
    pub marginal_elo: f64,
    pub in_final_population: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MetaEvolutionReport {
    pub mode: String,
    pub population_size: usize,
    pub generations: usize,
    pub nash_exploitability: f64,
    pub nash_support_teams: usize,
    pub hero_shannon_diversity: f64,
    pub effective_hero_count: f64,
    pub unfused_slot_share_in_nash: f64,
    pub meta_win_rate_spread: f64,
    pub dead_heroes: Vec<String>,
    pub top_teams: Vec<MetaTeamSummary>,
    pub heroes: Vec<HeroEquilibriumStats>,
}

/// Converged Bradley-Terry / Elo-MMR ratings centered at 1500.0 from a symmetric payoff matrix.
pub fn compute_elo_mmr(matrix: &[Vec<f64>]) -> Vec<f64> {
    let n = matrix.len();
    if n == 0 {
        return Vec::new();
    }
    let mut elo = vec![1500.0f64; n];
    // Iterated logistic gradient ascent on exact all-pairs payoff matrix (order-independent).
    for iter in 0..80 {
        let step = 64.0 / (1.0 + iter as f64 * 0.08);
        let mut next = elo.clone();
        let mut max_delta = 0.0f64;
        for i in 0..n {
            let mut diff_sum = 0.0;
            for j in 0..n {
                if i == j {
                    continue;
                }
                let expected = 1.0 / (1.0 + 10.0f64.powf((elo[j] - elo[i]) / 400.0));
                diff_sum += matrix[i][j] - expected;
            }
            let delta = step * (diff_sum / (n.saturating_sub(1).max(1) as f64));
            next[i] += delta;
            max_delta = max_delta.max(delta.abs());
        }
        let mean = next.iter().sum::<f64>() / n as f64;
        for v in &mut next {
            *v = (*v - mean + 1500.0).clamp(900.0, 2100.0);
        }
        elo = next;
        if max_delta < 0.02 {
            break;
        }
    }
    elo
}

/// Solve an approximate symmetric Nash equilibrium on a skew-symmetric payoff matrix `M`
/// (`M[i][j] + M[j][i] == 1.0`) using Multiplicative Weights Update (Hedge).
/// Returns `(mixed_strategy, exploitability)`.
pub fn solve_nash_mwu(matrix: &[Vec<f64>]) -> (Vec<f64>, f64) {
    let n = matrix.len();
    if n == 0 {
        return (Vec::new(), 0.0);
    }
    if n == 1 {
        return (vec![1.0], 0.0);
    }

    let rounds = 1200usize;
    let eta = (2.0 * (n as f64).ln() / rounds as f64).sqrt().clamp(0.05, 0.35);
    let mut log_w = vec![0.0f64; n];
    let mut avg = vec![0.0f64; n];
    let mut cur = vec![1.0 / n as f64; n];

    for _ in 0..rounds {
        // Compute current strategy via log-sum-exp for numerical stability.
        let max_lw = log_w.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut sum_w = 0.0;
        for i in 0..n {
            let w = (log_w[i] - max_lw).exp();
            cur[i] = w;
            sum_w += w;
        }
        let inv = 1.0 / sum_w.max(1e-18);
        for i in 0..n {
            cur[i] *= inv;
            avg[i] += cur[i];
        }

        // Update log weights by expected payoff against current mixture.
        for i in 0..n {
            let mut payoff = 0.0;
            for j in 0..n {
                payoff += matrix[i][j] * cur[j];
            }
            log_w[i] += eta * (2.0 * payoff - 1.0);
        }
    }

    let inv_t = 1.0 / rounds as f64;
    for v in &mut avg {
        *v *= inv_t;
    }

    let mut best_response_payoff = 0.5f64;
    for row in matrix.iter().take(n) {
        let mut payoff = 0.0;
        for (j, &val) in row.iter().enumerate().take(n) {
            payoff += val * avg[j];
        }
        if payoff > best_response_payoff {
            best_response_payoff = payoff;
        }
    }
    let exploitability = (best_response_payoff - 0.5).max(0.0);
    (avg, exploitability)
}

fn random_slot(
    rng: &mut Rng,
    n_heroes: usize,
    allow_fusions: bool,
    fusion_prob: f64,
    ranked_fusions: &[FusionCandidate],
) -> TeamSlot {
    if allow_fusions && !ranked_fusions.is_empty() && rng.next_f64() < fusion_prob {
        // Draw 60% from top quartile of fusions, 40% uniformly across all fusions for exploration.
        let idx = if rng.gen_range(5) < 3 {
            let top = (ranked_fusions.len() / 4).max(1);
            rng.gen_range(top)
        } else {
            rng.gen_range(ranked_fusions.len())
        };
        let f = &ranked_fusions[idx];
        TeamSlot::Fused {
            parent_a: f.parent_a,
            parent_b: f.parent_b,
            choice: f.choice,
        }
    } else {
        TeamSlot::Unfused(rng.gen_range(n_heroes))
    }
}

fn make_random_team(
    rng: &mut Rng,
    n_heroes: usize,
    allow_fusions: bool,
    ranked_fusions: &[FusionCandidate],
) -> Vec<TeamSlot> {
    let max_fusions = if allow_fusions { 3 } else { 0 };
    let target_fusions = if max_fusions > 0 {
        rng.gen_range(max_fusions + 1)
    } else {
        0
    };
    let mut team = Vec::with_capacity(5);
    for slot_i in 0..5 {
        if slot_i < target_fusions {
            team.push(random_slot(rng, n_heroes, true, 1.0, ranked_fusions));
        } else {
            team.push(TeamSlot::Unfused(rng.gen_range(n_heroes)));
        }
    }
    rng.shuffle(&mut team);
    team
}

fn mutate_team(
    base: &[TeamSlot],
    rng: &mut Rng,
    n_heroes: usize,
    allow_fusions: bool,
    ranked_fusions: &[FusionCandidate],
) -> Vec<TeamSlot> {
    let mut team = base.to_vec();
    let op = rng.gen_range(5);
    match op {
        0 => {
            // Reorder two positions (position optimization).
            let a = rng.gen_range(team.len());
            let b = rng.gen_range(team.len());
            team.swap(a, b);
        }
        1 | 2 => {
            // Replace one slot with a new hero or fusion.
            let pos = rng.gen_range(team.len());
            let fused_now = team
                .iter()
                .filter(|s| matches!(s, TeamSlot::Fused { .. }))
                .count();
            let can_add_fusion = allow_fusions && fused_now < 3;
            team[pos] = random_slot(
                rng,
                n_heroes,
                can_add_fusion,
                if can_add_fusion { 0.45 } else { 0.0 },
                ranked_fusions,
            );
        }
        3 if allow_fusions => {
            // Fuse two random parents into a slot or cycle a fused slot's FusionChoice.
            let pos = rng.gen_range(team.len());
            if let TeamSlot::Fused {
                parent_a,
                parent_b,
                ..
            } = team[pos]
            {
                let c = FusionChoice::ALL[rng.gen_range(6)];
                team[pos] = TeamSlot::Fused {
                    parent_a,
                    parent_b,
                    choice: c,
                };
            } else {
                let fused_now = team
                    .iter()
                    .filter(|s| matches!(s, TeamSlot::Fused { .. }))
                    .count();
                if fused_now < 3 {
                    let a = rng.gen_range(n_heroes);
                    let b = rng.gen_range(n_heroes);
                    let (pa, pb) = if a <= b { (a, b) } else { (b, a) };
                    team[pos] = TeamSlot::Fused {
                        parent_a: pa,
                        parent_b: pb,
                        choice: FusionChoice::ALL[rng.gen_range(6)],
                    };
                }
            }
        }
        _ => {
            // Two simultaneous edits for broader exploration.
            for _ in 0..2 {
                let pos = rng.gen_range(team.len());
                team[pos] = TeamSlot::Unfused(rng.gen_range(n_heroes));
            }
        }
    }
    team
}

fn crossover_teams(a: &[TeamSlot], b: &[TeamSlot], rng: &mut Rng) -> Vec<TeamSlot> {
    let mut child = Vec::with_capacity(5);
    let mut fused_count = 0usize;
    for i in 0..5 {
        let pick = if rng.gen_range(2) == 0 { &a[i] } else { &b[i] };
        if let TeamSlot::Fused { parent_a, .. } = *pick {
            if fused_count < 3 {
                fused_count += 1;
                child.push(pick.clone());
            } else if matches!(a[i], TeamSlot::Unfused(_)) {
                child.push(a[i].clone());
            } else if matches!(b[i], TeamSlot::Unfused(_)) {
                child.push(b[i].clone());
            } else {
                child.push(TeamSlot::Unfused(parent_a));
            }
        } else {
            child.push(pick.clone());
        }
    }
    child
}

fn team_to_units(team: &[TeamSlot], heroes: &[Hero]) -> Vec<duel::Unit> {
    team.iter()
        .enumerate()
        .map(|(art, s)| s.to_unit(art, heroes))
        .collect()
}

/// Evaluate exact all-pairs symmetric payoff matrix across a population of 5-unit teams.
#[allow(clippy::too_many_arguments)]
fn evaluate_population_matrix(
    pop: &[Vec<TeamSlot>],
    heroes: &[Hero],
    seed: u64,
    gen_idx: usize,
    stochastic_reps: usize,
    threads: usize,
    verify_seat_swap: bool,
    context: &str,
) -> (Vec<Vec<f64>>, TelemetryAccumulator) {
    let p = pop.len();
    let unit_teams: Vec<Vec<duel::Unit>> = pop.iter().map(|t| team_to_units(t, heroes)).collect();
    let mut pairs = Vec::with_capacity(p * (p.saturating_sub(1)) / 2);
    for i in 0..p {
        for j in (i + 1)..p {
            pairs.push((i, j));
        }
    }

    let results = par_map(&pairs, threads, |k, &(i, j)| {
        let teams: duel::Teams = [unit_teams[i].clone(), unit_teams[j].clone()];
        let reps = if matchup_is_stochastic(&teams) {
            stochastic_reps.max(1)
        } else {
            1
        };
        let mut rng = Rng::derive(seed, 0xE000 ^ (gen_idx as u64), k as u64);
        let mut tel = TelemetryAccumulator::default();
        let mut score_sum = 0.0;
        for _ in 0..reps {
            let seeds = [rng.next_u32(), rng.next_u32()];
            let (st, sym) = run_battle(&teams, seeds, verify_seat_swap);
            tel.record(context, &teams, seeds, &st, verify_seat_swap, sym);
            score_sum += st.outcome.left_score();
        }
        (i, j, score_sum / reps as f64, tel)
    });

    let mut matrix = vec![vec![0.5f64; p]; p];
    let mut total_tel = TelemetryAccumulator::default();
    for (i, j, score, tel) in results {
        matrix[i][j] = score;
        matrix[j][i] = 1.0 - score;
        total_tel.merge(tel);
    }
    (matrix, total_tel)
}

/// Evolve a population of 5-unit teams to Nash equilibrium and extract equilibrium hero strength.
#[allow(clippy::too_many_arguments)]
pub fn evolve_team_meta(
    pool: &HeroPool,
    mode: &str,
    allow_fusions: bool,
    ranked_fusions: &[FusionCandidate],
    seed: u64,
    pop_size: usize,
    generations: usize,
    stochastic_reps: usize,
    threads: usize,
    verify_seat_swap: bool,
) -> (MetaEvolutionReport, Vec<Vec<duel::Unit>>, TelemetryAccumulator) {
    let heroes = pool.heroes();
    let n = heroes.len();
    let p = pop_size.max(8);
    let gens = generations.max(2);
    let mut rng = Rng::derive(seed, if allow_fusions { 0xA0F0 } else { 0xA000 }, 0);
    let mut total_tel = TelemetryAccumulator::default();

    // Seed initial population: guarantee every hero appears as frontliner & backliner early.
    let mut pop: Vec<Vec<TeamSlot>> = Vec::with_capacity(p);
    for i in 0..p {
        let mut team = make_random_team(&mut rng, n, allow_fusions, ranked_fusions);
        if i < n {
            team[0] = TeamSlot::Unfused(i);
        } else if i < 2 * n {
            team[2] = TeamSlot::Unfused(i % n);
        }
        if !pop.contains(&team) {
            pop.push(team);
        }
    }
    while pop.len() < p {
        let team = make_random_team(&mut rng, n, allow_fusions, ranked_fusions);
        if !pop.contains(&team) {
            pop.push(team);
        }
    }

    let mut final_matrix = Vec::new();
    let mut final_nash = Vec::new();
    let mut final_elo = Vec::new();
    let mut final_exploit = 0.0;

    for gen_idx in 0..gens {
        let (matrix, tel) = evaluate_population_matrix(
            &pop,
            heroes,
            seed,
            gen_idx,
            stochastic_reps,
            threads,
            verify_seat_swap,
            mode,
        );
        total_tel.merge(tel);

        let (nash, exploit) = solve_nash_mwu(&matrix);
        let elo = compute_elo_mmr(&matrix);

        if gen_idx + 1 == gens {
            final_matrix = matrix;
            final_nash = nash;
            final_elo = elo;
            final_exploit = exploit;
            break;
        }

        // Rank population by composite Nash support + Elo-MMR.
        let mut ranked: Vec<usize> = (0..pop.len()).collect();
        ranked.sort_by(|&a, &b| {
            let sa = nash[a] * 100.0 + (elo[a] - 1500.0) * 0.01;
            let sb = nash[b] * 100.0 + (elo[b] - 1500.0) * 0.01;
            sb.total_cmp(&sa).then_with(|| a.cmp(&b))
        });

        let elite_count = (p / 3).max(4);
        let mut next_pop: Vec<Vec<TeamSlot>> = Vec::with_capacity(p);
        for &idx in ranked.iter().take(elite_count) {
            if !next_pop.contains(&pop[idx]) {
                next_pop.push(pop[idx].clone());
            }
        }

        // Targeted counter-search against the top Nash leader so hidden counters enter the meta!
        let leader_units = team_to_units(&pop[ranked[0]], heroes);
        let mut counter_candidates = Vec::with_capacity(12);
        for _ in 0..12 {
            let base = &pop[ranked[rng.gen_range(elite_count.min(ranked.len()))]];
            counter_candidates.push(mutate_team(base, &mut rng, n, allow_fusions, ranked_fusions));
        }
        let counter_scores = par_map(&counter_candidates, threads, |ci, cand| {
            let mut crng = Rng::derive(seed, 0xC000 ^ (gen_idx as u64), ci as u64);
            let teams: duel::Teams = [team_to_units(cand, heroes), leader_units.clone()];
            let seeds = [crng.next_u32(), crng.next_u32()];
            let (st, _) = run_battle(&teams, seeds, false);
            st.outcome.left_score()
        });
        let mut c_idx: Vec<usize> = (0..counter_candidates.len()).collect();
        c_idx.sort_by(|&a, &b| counter_scores[b].total_cmp(&counter_scores[a]).then_with(|| a.cmp(&b)));
        for &i in c_idx.iter().take(3) {
            if next_pop.len() < p && !next_pop.contains(&counter_candidates[i]) {
                next_pop.push(counter_candidates[i].clone());
            }
        }

        // Fill remaining slots with crossovers, mutations of elites, and fresh random explorers.
        let mut attempts = 0usize;
        while next_pop.len() < p && attempts < p * 8 {
            attempts += 1;
            let cand = if attempts.is_multiple_of(5) {
                make_random_team(&mut rng, n, allow_fusions, ranked_fusions)
            } else if attempts.is_multiple_of(3) {
                let pa = &pop[ranked[rng.gen_range(elite_count.min(ranked.len()))]];
                let pb = &pop[ranked[rng.gen_range(elite_count.min(ranked.len()))]];
                crossover_teams(pa, pb, &mut rng)
            } else {
                let parent = &pop[ranked[rng.gen_range(elite_count.min(ranked.len()))]];
                mutate_team(parent, &mut rng, n, allow_fusions, ranked_fusions)
            };
            if !next_pop.contains(&cand) {
                next_pop.push(cand);
            }
        }
        while next_pop.len() < p {
            next_pop.push(make_random_team(&mut rng, n, allow_fusions, ranked_fusions));
        }
        pop = next_pop;
    }

    // Extract equilibrium team summaries and hero metrics.
    let mut team_summaries: Vec<(usize, MetaTeamSummary)> = (0..pop.len())
        .map(|i| {
            let win_vs_meta: f64 = (0..pop.len())
                .map(|j| final_matrix[i][j] * final_nash[j])
                .sum();
            let avg_win: f64 = final_matrix[i].iter().sum::<f64>() / pop.len().max(1) as f64;
            let fused_slots = pop[i]
                .iter()
                .filter(|s| matches!(s, TeamSlot::Fused { .. }))
                .count();
            (
                i,
                MetaTeamSummary {
                    lineup: pop[i].iter().map(|s| s.label(heroes)).collect(),
                    fused_slots,
                    nash_weight: final_nash[i],
                    elo_mmr: final_elo[i],
                    win_rate_vs_meta: win_vs_meta,
                    avg_win_rate: avg_win,
                },
            )
        })
        .collect();
    team_summaries.sort_by(|a, b| {
        b.1.nash_weight
            .total_cmp(&a.1.nash_weight)
            .then_with(|| b.1.elo_mmr.total_cmp(&a.1.elo_mmr))
            .then_with(|| a.0.cmp(&b.0))
    });

    let mut hero_unfused_w = vec![0.0f64; n];
    let mut hero_fusion_w = vec![0.0f64; n];
    let mut hero_win_w = vec![0.0f64; n];
    let mut hero_win_den = vec![0.0f64; n];
    let mut hero_elo_sum = vec![0.0f64; n];
    let mut hero_pop_cnt = vec![0usize; n];
    let mut unfused_slot_share = 0.0f64;

    for (i, team) in pop.iter().enumerate() {
        let w = final_nash[i];
        let win_vs_meta: f64 = (0..pop.len())
            .map(|j| final_matrix[i][j] * final_nash[j])
            .sum();
        let mut present = vec![false; n];
        for slot in team {
            match *slot {
                TeamSlot::Unfused(h) => {
                    hero_unfused_w[h] += w / 5.0;
                    unfused_slot_share += w / 5.0;
                    present[h] = true;
                }
                TeamSlot::Fused {
                    parent_a,
                    parent_b,
                    ..
                } => {
                    hero_fusion_w[parent_a] += w / 10.0;
                    hero_fusion_w[parent_b] += w / 10.0;
                    present[parent_a] = true;
                    present[parent_b] = true;
                }
            }
        }
        let team_weight = w.max(0.005); // Blend Nash weight with population presence for stable win-rate.
        for h in 0..n {
            if present[h] {
                hero_pop_cnt[h] += 1;
                hero_elo_sum[h] += final_elo[i] - 1500.0;
                hero_win_w[h] += win_vs_meta * team_weight;
                hero_win_den[h] += team_weight;
            }
        }
    }

    let mut hero_stats: Vec<HeroEquilibriumStats> = Vec::with_capacity(n);
    let mut pick_probs = Vec::with_capacity(n);
    let mut dead_heroes = Vec::new();
    for h in 0..n {
        let pick = hero_unfused_w[h] + hero_fusion_w[h];
        pick_probs.push(pick);
        if pick < 0.01 && hero_pop_cnt[h] == 0 {
            dead_heroes.push(heroes[h].name.clone());
        }
        let meta_wr = if hero_win_den[h] > 0.0 {
            hero_win_w[h] / hero_win_den[h]
        } else {
            0.0
        };
        let marg_elo = if hero_pop_cnt[h] > 0 {
            hero_elo_sum[h] / hero_pop_cnt[h] as f64
        } else {
            -100.0
        };
        hero_stats.push(HeroEquilibriumStats {
            name: heroes[h].name.clone(),
            tier: heroes[h].tier,
            power: heroes[h].stats.power,
            health: heroes[h].stats.health,
            nash_pick_rate: pick,
            unfused_nash_share: hero_unfused_w[h],
            fusion_parent_nash_share: hero_fusion_w[h],
            meta_win_rate: meta_wr,
            marginal_elo: marg_elo,
            in_final_population: hero_pop_cnt[h],
        });
    }

    // Shannon diversity H / ln(N) across hero pick probabilities.
    let prob_sum: f64 = pick_probs.iter().sum::<f64>().max(1e-12);
    let entropy: f64 = pick_probs
        .iter()
        .filter(|&&x| x > 1e-12)
        .map(|&x| {
            let p_i = x / prob_sum;
            -p_i * p_i.ln()
        })
        .sum();
    let max_entropy = (n.max(2) as f64).ln();
    let hero_shannon_diversity = (entropy / max_entropy).clamp(0.0, 1.0);
    let effective_hero_count = entropy.exp();

    let active_wrs: Vec<f64> = hero_stats
        .iter()
        .filter(|h| h.in_final_population > 0)
        .map(|h| h.meta_win_rate)
        .collect();
    let meta_win_rate_spread = if active_wrs.len() >= 2 {
        let mn = active_wrs.iter().copied().fold(f64::INFINITY, f64::min);
        let mx = active_wrs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (mx - mn).max(0.0)
    } else {
        0.0
    };

    let nash_support_teams = team_summaries
        .iter()
        .filter(|(_, t)| t.nash_weight >= 0.01)
        .count();

    let top_unit_teams: Vec<Vec<duel::Unit>> = team_summaries
        .iter()
        .take(10)
        .map(|(idx, _)| team_to_units(&pop[*idx], heroes))
        .collect();
    let top_teams: Vec<MetaTeamSummary> = team_summaries
        .into_iter()
        .take(10)
        .map(|(_, s)| s)
        .collect();

    let report = MetaEvolutionReport {
        mode: mode.into(),
        population_size: p,
        generations: gens,
        nash_exploitability: final_exploit,
        nash_support_teams,
        hero_shannon_diversity,
        effective_hero_count,
        unfused_slot_share_in_nash: unfused_slot_share,
        meta_win_rate_spread,
        dead_heroes,
        top_teams,
        heroes: hero_stats,
    };

    (report, top_unit_teams, total_tel)
}
