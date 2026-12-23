//! High-rigor, deterministic, multi-threaded headless balance and fusion-meta simulation engine
//! running directly on `arena`'s live combat engine (`duel`, `tier_one`, `fusion`) with zero
//! duplicated combat rules.
pub mod engine;
pub mod fusion_meta;
pub mod matrices;
pub mod report;
pub mod solver;

use crate::{
    duel,
    sim::{
        engine::{TelemetryAccumulator, TelemetryReport},
        fusion_meta::{
            FusionStressReport, MetaEvolutionReport, evaluate_fusion_stress, evolve_team_meta,
        },
        matrices::{
            CrossTierRelevanceReport, QualityMetricsReport, TierShare, UnfusedMatricesReport,
            evaluate_quality_metrics, evaluate_unfused_matrices,
        },
        solver::{ObjectiveBreakdown, SolverConfig, SolverReport, solve_pool},
    },
    tier_one::{HeroOverride, HeroPool},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Schema version for reproducible `arena_sim` JSON snapshots.
pub const SNAPSHOT_SCHEMA_VERSION: u32 = 1;

/// Full simulation run configuration (serialized verbatim inside every `SimSnapshot`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimConfig {
    pub seed: u64,
    pub team_samples: usize,
    pub stochastic_seeds: usize,
    pub fusion_max_pairs: usize,
    pub fusion_team_trials: usize,
    pub meta_pop_size: usize,
    pub meta_generations: usize,
    pub meta_stochastic_reps: usize,
    pub sensitivity_samples: usize,
    pub position_samples: usize,
    pub verify_seat_swap: bool,
    pub run_solver: bool,
    pub solver: SolverConfig,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self::full(20261219)
    }
}

impl SimConfig {
    /// Thorough default preset for baseline & balance reports (~1-3 seconds on multi-core).
    pub fn full(seed: u64) -> Self {
        Self {
            seed,
            team_samples: 1800,
            stochastic_seeds: 4,
            fusion_max_pairs: 136, // Exhaustive up to 16 heroes (including all 9x9 Tier 1 pairs)
            fusion_team_trials: 24,
            meta_pop_size: 28,
            meta_generations: 10,
            meta_stochastic_reps: 2,
            sensitivity_samples: 400,
            position_samples: 240,
            verify_seat_swap: true,
            run_solver: false,
            solver: SolverConfig::default(),
        }
    }

    /// Fast preset for unit tests and rapid iteration.
    pub fn quick(seed: u64) -> Self {
        Self {
            seed,
            team_samples: 360,
            stochastic_seeds: 2,
            fusion_max_pairs: 64,
            fusion_team_trials: 9,
            meta_pop_size: 16,
            meta_generations: 5,
            meta_stochastic_reps: 1,
            sensitivity_samples: 120,
            position_samples: 80,
            verify_seat_swap: true,
            run_solver: false,
            solver: SolverConfig {
                iterations: 8,
                ..SolverConfig::default()
            },
        }
    }
}

/// Complete, strictly reproducible evaluation of one hero pool (independent of wall-clock time
/// and thread count).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoolEvaluation {
    pub pool_json: String,
    pub hero_count: usize,
    pub tiers_present: Vec<u8>,
    pub telemetry: TelemetryReport,
    pub unfused_matrices: UnfusedMatricesReport,
    pub fusion_stress: FusionStressReport,
    pub unfused_meta: MetaEvolutionReport,
    pub fused_meta: MetaEvolutionReport,
    pub quality: QualityMetricsReport,
    pub objective: ObjectiveBreakdown,
}

/// Top-level reproducible JSON snapshot emitted by `arena_sim`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimSnapshot {
    pub schema_version: u32,
    pub config: SimConfig,
    pub overrides_applied: Vec<HeroOverride>,
    pub baseline: PoolEvaluation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solver: Option<SolverReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuned_evaluation: Option<PoolEvaluation>,
}

/// Compute cross-tier relevance & unfused-in-fused-meta share from a pool and its fused Nash meta.
pub fn compute_cross_tier_relevance(
    pool: &HeroPool,
    fused_meta: &MetaEvolutionReport,
) -> CrossTierRelevanceReport {
    let heroes = pool.heroes();
    let mut tier_groups: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for (i, h) in heroes.iter().enumerate() {
        tier_groups.entry(h.tier).or_default().push(i);
    }
    let distinct_tiers: Vec<u8> = tier_groups.keys().copied().collect();
    let is_multi_tier = distinct_tiers.len() > 1;
    let max_tier = distinct_tiers.iter().copied().max().unwrap_or(1);

    let mut per_tier_meta_pick_share = Vec::with_capacity(tier_groups.len());
    let mut lower_tier_meta_share = 0.0;
    let mut lower_tier_total = 0usize;
    let mut lower_tier_active = 0usize;

    for (tier, idxs) in &tier_groups {
        let count = idxs.len();
        let avg_stat_total = idxs
            .iter()
            .map(|&i| f64::from(heroes[i].stats.power + heroes[i].stats.health))
            .sum::<f64>()
            / count.max(1) as f64;
        let meta_pick_share: f64 = idxs
            .iter()
            .map(|&i| fused_meta.heroes[i].nash_pick_rate)
            .sum();
        let fusion_parent_share: f64 = idxs
            .iter()
            .map(|&i| fused_meta.heroes[i].fusion_parent_nash_share)
            .sum();

        if is_multi_tier && *tier < max_tier {
            lower_tier_meta_share += meta_pick_share;
            for &i in idxs {
                lower_tier_total += 1;
                if fused_meta.heroes[i].nash_pick_rate >= 0.02
                    || fused_meta.heroes[i].in_final_population >= 2
                {
                    lower_tier_active += 1;
                }
            }
        }

        per_tier_meta_pick_share.push(TierShare {
            tier: *tier,
            hero_count: count,
            avg_stat_total,
            meta_pick_share,
            fusion_parent_share,
        });
    }

    let lower_tier_active_fraction = if lower_tier_total > 0 {
        lower_tier_active as f64 / lower_tier_total as f64
    } else {
        1.0
    };

    CrossTierRelevanceReport {
        distinct_tiers,
        is_multi_tier,
        per_tier_meta_pick_share,
        unfused_slot_share_in_fused_meta: fused_meta.unfused_slot_share_in_nash,
        lower_tier_meta_share,
        lower_tier_active_fraction,
    }
}

/// Evaluate one `HeroPool` across all layers (telemetry, matrices, fusion stress, Nash/Elo meta,
/// and `DESIGN.md` quality metrics) with deterministic multi-threaded execution.
pub fn evaluate_pool(pool: &HeroPool, cfg: &SimConfig, threads: usize) -> PoolEvaluation {
    let mut total_tel = TelemetryAccumulator::default();

    // Layer 1: Unfused 1v1, 3v3, 5v5 matchup matrices.
    let (unfused_matrices, tel_m) = evaluate_unfused_matrices(
        pool,
        cfg.seed,
        cfg.team_samples,
        cfg.stochastic_seeds,
        threads,
        cfg.verify_seat_swap,
    );
    total_tel.merge(tel_m);

    // Layer 2: 2-parent fusion stress test across all 6 legal FusionChoice outcomes.
    let (fusion_stress, ranked_fusions, tel_f) = evaluate_fusion_stress(
        pool,
        cfg.seed,
        cfg.fusion_max_pairs,
        cfg.fusion_team_trials,
        threads,
        cfg.verify_seat_swap,
    );
    total_tel.merge(tel_f);

    // Layer 3a: Evolutionary Nash + Elo-MMR 5v5 meta (unfused pool).
    let (unfused_meta, unfused_top_teams, tel_u) = evolve_team_meta(
        pool,
        "unfused_5v5",
        false,
        &[],
        cfg.seed,
        cfg.meta_pop_size,
        cfg.meta_generations,
        cfg.meta_stochastic_reps,
        threads,
        cfg.verify_seat_swap,
    );
    total_tel.merge(tel_u);

    // Layer 3b: Evolutionary Nash + Elo-MMR 5v5 meta (with 2-parent fusions, mixed-tier if >1 tier).
    let tiers_present: Vec<u8> = {
        let mut t: Vec<u8> = pool.heroes().iter().map(|h| h.tier).collect();
        t.sort_unstable();
        t.dedup();
        t
    };
    let fused_mode = if tiers_present.len() > 1 {
        "mixed_tier_fused_5v5"
    } else {
        "fused_5v5"
    };
    let (fused_meta, fused_top_teams, tel_fm) = evolve_team_meta(
        pool,
        fused_mode,
        true,
        &ranked_fusions,
        cfg.seed,
        cfg.meta_pop_size,
        cfg.meta_generations,
        cfg.meta_stochastic_reps,
        threads,
        cfg.verify_seat_swap,
    );
    total_tel.merge(tel_fm);

    // Layer 4: DESIGN.md quality metrics (+1 HP/Power sensitivity, position sensitivity, cross-tier).
    let cross_tier = compute_cross_tier_relevance(pool, &fused_meta);
    let mut combined_meta_teams: Vec<Vec<duel::Unit>> =
        Vec::with_capacity(unfused_top_teams.len() + fused_top_teams.len());
    combined_meta_teams.extend(unfused_top_teams);
    combined_meta_teams.extend(fused_top_teams);

    let quality = evaluate_quality_metrics(
        pool,
        &combined_meta_teams,
        cfg.seed,
        cfg.sensitivity_samples,
        cfg.position_samples,
        threads,
        cross_tier.clone(),
    );

    let telemetry = total_tel.finalize();
    let objective = ObjectiveBreakdown::compute(
        unfused_matrices.win_rate_spread_5v5,
        unfused_matrices.win_rate_stddev_5v5,
        unfused_meta.meta_win_rate_spread,
        telemetry.stall_total_rate,
        fusion_stress.max_team_5v5_score,
        fusion_stress.dominant_count,
        fusion_stress.stall_loop_count,
        quality.combined_pm1_sensitivity,
        quality.adjacent_swap_flip_rate,
        0.5 * (unfused_meta.hero_shannon_diversity + fused_meta.hero_shannon_diversity),
        unfused_meta.dead_heroes.len(),
        cross_tier.lower_tier_meta_share,
        cross_tier.is_multi_tier,
    );

    PoolEvaluation {
        pool_json: pool.to_pretty_json(),
        hero_count: pool.heroes().len(),
        tiers_present,
        telemetry,
        unfused_matrices,
        fusion_stress,
        unfused_meta,
        fused_meta,
        quality,
        objective,
    }
}

/// Run the full simulation pipeline (and optional constraint-bounded solver with full-precision
/// verification of the tuned pool).
pub fn run_full_analysis(
    base_pool: &HeroPool,
    overrides: &[HeroOverride],
    cfg: &SimConfig,
    threads: usize,
) -> Result<SimSnapshot, String> {
    let pool = if overrides.is_empty() {
        base_pool.clone()
    } else {
        base_pool.with_overrides(overrides)?
    };
    let baseline = evaluate_pool(&pool, cfg, threads);

    let (solver_report, tuned_evaluation) = if cfg.run_solver {
        let (tuned_pool, mut s_rep) = solve_pool(&pool, &cfg.solver, cfg.seed, threads)?;
        let tuned_eval = evaluate_pool(&tuned_pool, cfg, threads);
        // Record full-precision apples-to-apples objective scores too.
        s_rep.baseline_objective = baseline.objective.clone();
        s_rep.best_objective = tuned_eval.objective.clone();
        s_rep.improvement = tuned_eval.objective.total_score - baseline.objective.total_score;
        (Some(s_rep), Some(tuned_eval))
    } else {
        (None, None)
    };

    Ok(SimSnapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        config: cfg.clone(),
        overrides_applied: overrides.to_vec(),
        baseline,
        solver: solver_report,
        tuned_evaluation,
    })
}
