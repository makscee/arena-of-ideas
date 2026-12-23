//! Constraint-bounded integer `(power, health)` and provisional tier (`1..=5`) solver
//! enforcing `DESIGN.md` tier constraints and optimizing equilibrium balance & quality metrics.
use crate::{
    duel::Creature,
    sim::{
        engine::Rng,
        fusion_meta::{evaluate_fusion_stress, evolve_team_meta},
        matrices::{evaluate_quality_metrics, evaluate_unfused_matrices},
        compute_cross_tier_relevance,
    },
    tier_one::{Hero, HeroPool},
};
use serde::{Deserialize, Serialize};

/// Per-tier integer stat constraints reflecting `DESIGN.md` slow stat growth.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TierBounds {
    pub tier: u8,
    pub min_total: u16,
    pub max_total: u16,
    pub min_power: u16,
    pub min_health: u16,
}

impl TierBounds {
    /// Default slow-growth stat bounds for Tiers 1..=5 (`DESIGN.md` Starting scale & Tier progression).
    /// Tier 1 strictly enforces 5–7 stat total; Tiers 2–5 grow slowly so +1 stat still matters.
    pub const DEFAULTS: [Self; 5] = [
        Self {
            tier: 1,
            min_total: 5,
            max_total: 7,
            min_power: 1,
            min_health: 1,
        },
        Self {
            tier: 2,
            min_total: 6,
            max_total: 8,
            min_power: 1,
            min_health: 1,
        },
        Self {
            tier: 3,
            min_total: 7,
            max_total: 10,
            min_power: 1,
            min_health: 1,
        },
        Self {
            tier: 4,
            min_total: 8,
            max_total: 12,
            min_power: 1,
            min_health: 1,
        },
        Self {
            tier: 5,
            min_total: 10,
            max_total: 14,
            min_power: 1,
            min_health: 1,
        },
    ];

    pub fn for_tier(bounds: &[Self; 5], tier: u8) -> Self {
        let idx = (tier.clamp(1, 5) - 1) as usize;
        bounds[idx]
    }

    pub fn is_valid_stats(self, stats: Creature) -> bool {
        let total = stats.power.saturating_add(stats.health);
        stats.power >= self.min_power
            && stats.health >= self.min_health
            && total >= self.min_total
            && total <= self.max_total
    }
}

/// Configuration for the constraint-bounded stat & tier solver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolverConfig {
    pub iterations: usize,
    pub lock_tiers: bool,
    pub tier_bounds: [TierBounds; 5],
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            iterations: 24,
            lock_tiers: true,
            tier_bounds: TierBounds::DEFAULTS,
        }
    }
}

/// Transparent breakdown of the composite balance objective (higher is better).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectiveBreakdown {
    pub total_score: f64,
    pub unfused_5v5_spread: f64,
    pub unfused_5v5_stddev: f64,
    pub meta_win_rate_spread: f64,
    pub stall_rate: f64,
    pub fusion_max_5v5_score: f64,
    pub fusion_dominant_count: usize,
    pub fusion_stall_loops: usize,
    pub pm1_sensitivity: f64,
    pub position_sensitivity: f64,
    pub hero_diversity: f64,
    pub dead_hero_count: usize,
    pub lower_tier_meta_share: f64,
}

impl ObjectiveBreakdown {
    #[allow(clippy::too_many_arguments)]
    pub fn compute(
        unfused_5v5_spread: f64,
        unfused_5v5_stddev: f64,
        meta_win_rate_spread: f64,
        stall_rate: f64,
        fusion_max_5v5_score: f64,
        fusion_dominant_count: usize,
        fusion_stall_loops: usize,
        pm1_sensitivity: f64,
        position_sensitivity: f64,
        hero_diversity: f64,
        dead_hero_count: usize,
        lower_tier_meta_share: f64,
        is_multi_tier: bool,
    ) -> Self {
        // Explicit multi-objective scalarization aligned directly with DESIGN.md criteria:
        // minimize win-rate spread, stalls, fusion degeneracy, and dead heroes;
        // maximize +1 stat sensitivity, position sensitivity, hero diversity, and cross-tier relevance.
        let fusion_excess = (fusion_max_5v5_score - 0.65).max(0.0);
        let tier_bonus = if is_multi_tier {
            // Reward healthy lower-tier presence around 20-40% without overpowering top tiers.
            18.0 * lower_tier_meta_share.min(0.45)
        } else {
            0.0
        };
        let total_score = 100.0
            - 55.0 * unfused_5v5_spread
            - 70.0 * unfused_5v5_stddev
            - 30.0 * meta_win_rate_spread
            - 220.0 * stall_rate
            - 45.0 * fusion_excess
            - 1.8 * (fusion_dominant_count as f64)
            - 4.5 * (fusion_stall_loops as f64)
            - 12.0 * (dead_hero_count as f64)
            + 38.0 * pm1_sensitivity
            + 20.0 * position_sensitivity
            + 28.0 * hero_diversity
            + tier_bonus;

        Self {
            total_score,
            unfused_5v5_spread,
            unfused_5v5_stddev,
            meta_win_rate_spread,
            stall_rate,
            fusion_max_5v5_score,
            fusion_dominant_count,
            fusion_stall_loops,
            pm1_sensitivity,
            position_sensitivity,
            hero_diversity,
            dead_hero_count,
            lower_tier_meta_share,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroDiff {
    pub name: String,
    pub before_tier: u8,
    pub after_tier: u8,
    pub before_power: u16,
    pub before_health: u16,
    pub after_power: u16,
    pub after_health: u16,
    pub min_legal_tier: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolverIterationLog {
    pub iteration: usize,
    pub accepted: bool,
    pub candidate_score: f64,
    pub best_score: f64,
    pub move_description: String,
}

/// Complete reproducible output of the constraint-bounded stat & tier solver.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolverReport {
    pub config: SolverConfig,
    pub baseline_objective: ObjectiveBreakdown,
    pub best_objective: ObjectiveBreakdown,
    pub improvement: f64,
    pub diffs: Vec<HeroDiff>,
    pub tuned_pool_json: String,
    pub trace: Vec<SolverIterationLog>,
}

/// Check that every hero in `pool` satisfies `DESIGN.md` tier constraints & bounds.
pub fn validate_pool_constraints(pool: &HeroPool, bounds: &[TierBounds; 5]) -> Result<(), String> {
    for h in pool.heroes() {
        let min_t = h.min_legal_tier();
        if h.tier < min_t {
            return Err(format!(
                "hero '{}' has tier {} < min legal tier {} for its components",
                h.name, h.tier, min_t
            ));
        }
        let b = TierBounds::for_tier(bounds, h.tier);
        if !b.is_valid_stats(h.stats) {
            return Err(format!(
                "hero '{}' stats {}/{} violate Tier {} bounds (total {}..={}, min {}/{})",
                h.name,
                h.stats.power,
                h.stats.health,
                h.tier,
                b.min_total,
                b.max_total,
                b.min_power,
                b.min_health
            ));
        }
    }
    Ok(())
}

/// Fast deterministic evaluation used inside the solver search loop.
struct FastEval {
    objective: ObjectiveBreakdown,
    hero_scores: Vec<f64>,
}

fn evaluate_candidate_fast(
    pool: &HeroPool,
    seed: u64,
    threads: usize,
) -> FastEval {
    let n = pool.heroes().len();
    let team_samples = (n * 45).clamp(270, 720);
    let (matrices, mut tel) =
        evaluate_unfused_matrices(pool, seed, team_samples, 2, threads, false);
    let (fusion, ranked_fusions, tel_f) =
        evaluate_fusion_stress(pool, seed, 45, 9, threads, false);
    tel.merge(tel_f);

    let pop_size = 18;
    let gens = 6;
    let (unfused_meta, meta_teams, tel_u) = evolve_team_meta(
        pool,
        "solver_unfused_5v5",
        false,
        &[],
        seed,
        pop_size,
        gens,
        1,
        threads,
        false,
    );
    tel.merge(tel_u);

    let (fused_meta, _, tel_fm) = evolve_team_meta(
        pool,
        "solver_fused_5v5",
        true,
        &ranked_fusions,
        seed,
        pop_size,
        gens,
        1,
        threads,
        false,
    );
    tel.merge(tel_fm);

    let cross_tier = compute_cross_tier_relevance(pool, &fused_meta);
    let quality = evaluate_quality_metrics(
        pool,
        &meta_teams,
        seed,
        160,
        90,
        threads,
        cross_tier.clone(),
    );

    let tel_rep = tel.finalize();
    let objective = ObjectiveBreakdown::compute(
        matrices.win_rate_spread_5v5,
        matrices.win_rate_stddev_5v5,
        unfused_meta.meta_win_rate_spread,
        tel_rep.stall_total_rate,
        fusion.max_team_5v5_score,
        fusion.dominant_count,
        fusion.stall_loop_count,
        quality.combined_pm1_sensitivity,
        quality.adjacent_swap_flip_rate,
        0.5 * (unfused_meta.hero_shannon_diversity + fused_meta.hero_shannon_diversity),
        unfused_meta.dead_heroes.len(),
        cross_tier.lower_tier_meta_share,
        cross_tier.is_multi_tier,
    );

    // Blend 5v5 unfused score and Nash pick pressure to guide targeted stat moves.
    let hero_scores: Vec<f64> = (0..n)
        .map(|i| {
            let s5 = matrices.five_v_five[i].score_rate;
            let pick = unfused_meta.heroes[i].nash_pick_rate;
            let expected_pick = 1.0 / n.max(1) as f64;
            0.7 * s5 + 0.3 * (0.5 + (pick - expected_pick))
        })
        .collect();

    FastEval {
        objective,
        hero_scores,
    }
}

fn clamp_stats_to_bounds(stats: Creature, b: TierBounds) -> Creature {
    let mut p = stats.power.max(b.min_power);
    let mut h = stats.health.max(b.min_health);
    while p + h < b.min_total {
        if h <= p {
            h += 1;
        } else {
            p += 1;
        }
    }
    while p + h > b.max_total {
        if h > b.min_health && h >= p {
            h -= 1;
        } else if p > b.min_power {
            p -= 1;
        } else {
            break;
        }
    }
    Creature { power: p, health: h }
}

fn propose_move(
    heroes: &[Hero],
    hero_scores: &[f64],
    cfg: &SolverConfig,
    rng: &mut Rng,
) -> (Vec<Hero>, String) {
    let mut next = heroes.to_vec();
    let n = next.len();
    if n == 0 {
        return (next, "noop".into());
    }

    // Identify strongest and weakest heroes to bias moves toward tightening win-rate spread.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| hero_scores[a].total_cmp(&hero_scores[b]).then_with(|| a.cmp(&b)));
    let weakest = order[0];
    let strongest = order[n - 1];

    let move_kind = rng.gen_range(if cfg.lock_tiers { 4 } else { 5 });
    match move_kind {
        0 => {
            // Buff the weakest hero by +1 HP or +1 Power within its tier bounds.
            let b = TierBounds::for_tier(&cfg.tier_bounds, next[weakest].tier);
            let cur = next[weakest].stats;
            let mut cand = cur;
            let total = cur.power + cur.health;
            if total < b.max_total {
                if rng.gen_range(2) == 0 {
                    cand.health += 1;
                } else {
                    cand.power += 1;
                }
            } else if rng.gen_range(2) == 0 && cand.power > b.min_power {
                cand.power -= 1;
                cand.health += 1;
            } else if cand.health > b.min_health {
                cand.health -= 1;
                cand.power += 1;
            }
            next[weakest].stats = cand;
            let desc = format!(
                "buff weakest {}: {}/{} -> {}/{}",
                next[weakest].name, cur.power, cur.health, cand.power, cand.health
            );
            (next, desc)
        }
        1 => {
            // Nerf the strongest hero by -1 HP or -1 Power within its tier bounds.
            let b = TierBounds::for_tier(&cfg.tier_bounds, next[strongest].tier);
            let cur = next[strongest].stats;
            let mut cand = cur;
            let total = cur.power + cur.health;
            if total > b.min_total {
                if rng.gen_range(2) == 0 && cand.health > b.min_health {
                    cand.health -= 1;
                } else if cand.power > b.min_power {
                    cand.power -= 1;
                } else if cand.health > b.min_health {
                    cand.health -= 1;
                }
            } else if rng.gen_range(2) == 0 && cand.power > b.min_power {
                cand.power -= 1;
                cand.health += 1;
            } else if cand.health > b.min_health {
                cand.health -= 1;
                cand.power += 1;
            }
            next[strongest].stats = cand;
            let desc = format!(
                "nerf strongest {}: {}/{} -> {}/{}",
                next[strongest].name, cur.power, cur.health, cand.power, cand.health
            );
            (next, desc)
        }
        2 => {
            // Paired spread-tightening move: buff a bottom-tertile hero & nerf a top-tertile hero.
            let lo = order[rng.gen_range((n / 3).max(1))];
            let hi = order[n - 1 - rng.gen_range((n / 3).max(1))];
            let mut desc_parts = Vec::new();
            for (idx, is_buff) in [(lo, true), (hi, false)] {
                let b = TierBounds::for_tier(&cfg.tier_bounds, next[idx].tier);
                let cur = next[idx].stats;
                let mut cand = cur;
                if is_buff && cur.power + cur.health < b.max_total {
                    if rng.gen_range(2) == 0 {
                        cand.health += 1;
                    } else {
                        cand.power += 1;
                    }
                } else if !is_buff && cur.power + cur.health > b.min_total {
                    if rng.gen_range(2) == 0 && cand.health > b.min_health {
                        cand.health -= 1;
                    } else if cand.power > b.min_power {
                        cand.power -= 1;
                    }
                } else if cand.power > b.min_power && rng.gen_range(2) == 0 {
                    cand.power -= 1;
                    cand.health += 1;
                } else if cand.health > b.min_health {
                    cand.health -= 1;
                    cand.power += 1;
                }
                next[idx].stats = cand;
                desc_parts.push(format!(
                    "{} {}/{}->{}/{}",
                    next[idx].name, cur.power, cur.health, cand.power, cand.health
                ));
            }
            (next, format!("paired: {}", desc_parts.join(", ")))
        }
        3 => {
            // Single-hero redistribution or +/-1 nudge on any hero (improves +1 sensitivity!).
            let idx = rng.gen_range(n);
            let b = TierBounds::for_tier(&cfg.tier_bounds, next[idx].tier);
            let cur = next[idx].stats;
            let mut cand = cur;
            match rng.gen_range(4) {
                0 if cur.power + cur.health < b.max_total => cand.power += 1,
                1 if cur.power + cur.health < b.max_total => cand.health += 1,
                2 if cur.power > b.min_power && cur.power + cur.health > b.min_total => {
                    cand.power -= 1
                }
                _ => {
                    if rng.gen_range(2) == 0 && cand.power > b.min_power {
                        cand.power -= 1;
                        cand.health += 1;
                    } else if cand.health > b.min_health {
                        cand.health -= 1;
                        cand.power += 1;
                    }
                }
            }
            next[idx].stats = clamp_stats_to_bounds(cand, b);
            let desc = format!(
                "nudge {}: {}/{} -> {}/{}",
                next[idx].name, cur.power, cur.health, next[idx].stats.power, next[idx].stats.health
            );
            (next, desc)
        }
        _ => {
            // Provisional tier reassignment respecting `hero.min_legal_tier()` (when !lock_tiers).
            let idx = rng.gen_range(n);
            let min_t = next[idx].min_legal_tier();
            let old_t = next[idx].tier;
            let new_t = if old_t < 5 && (old_t <= min_t || rng.gen_range(2) == 0) {
                old_t + 1
            } else {
                (old_t.saturating_sub(1)).max(min_t)
            };
            let b = TierBounds::for_tier(&cfg.tier_bounds, new_t);
            let old_s = next[idx].stats;
            next[idx].tier = new_t;
            next[idx].stats = clamp_stats_to_bounds(old_s, b);
            let desc = format!(
                "retier {}: T{} {}/{} -> T{} {}/{}",
                next[idx].name,
                old_t,
                old_s.power,
                old_s.health,
                new_t,
                next[idx].stats.power,
                next[idx].stats.health
            );
            (next, desc)
        }
    }
}

/// Run the deterministic constraint-bounded stat & tier solver starting from `pool`.
pub fn solve_pool(
    pool: &HeroPool,
    cfg: &SolverConfig,
    seed: u64,
    threads: usize,
) -> Result<(HeroPool, SolverReport), String> {
    // Normalize starting pool only if any hero violates bounds when tiers are unlocked;
    // otherwise verify legality upfront.
    if cfg.lock_tiers {
        validate_pool_constraints(pool, &cfg.tier_bounds)?;
    }

    let mut current_heroes = pool.heroes().to_vec();
    for h in &mut current_heroes {
        let min_t = h.min_legal_tier();
        if h.tier < min_t {
            h.tier = min_t;
        }
        let b = TierBounds::for_tier(&cfg.tier_bounds, h.tier);
        h.stats = clamp_stats_to_bounds(h.stats, b);
    }
    let start_pool = HeroPool::from_heroes(current_heroes.clone())?;
    let eval_seed = seed ^ 0x5017_E000;
    let mut current_eval = evaluate_candidate_fast(&start_pool, eval_seed, threads);
    let baseline_obj = current_eval.objective.clone();

    let mut best_heroes = current_heroes.clone();
    let mut best_obj = baseline_obj.clone();
    let mut rng = Rng::derive(seed, 0x5017, 0);
    let mut trace = Vec::with_capacity(cfg.iterations);

    for iter in 0..cfg.iterations {
        let (cand_heroes, desc) =
            propose_move(&current_heroes, &current_eval.hero_scores, cfg, &mut rng);
        if cand_heroes == current_heroes {
            trace.push(SolverIterationLog {
                iteration: iter + 1,
                accepted: false,
                candidate_score: current_eval.objective.total_score,
                best_score: best_obj.total_score,
                move_description: format!("{desc} (no-op)"),
            });
            continue;
        }
        let cand_pool = HeroPool::from_heroes(cand_heroes.clone())?;
        debug_assert!(validate_pool_constraints(&cand_pool, &cfg.tier_bounds).is_ok());

        let cand_eval = evaluate_candidate_fast(&cand_pool, eval_seed, threads);
        let delta = cand_eval.objective.total_score - current_eval.objective.total_score;
        // Deterministic simulated annealing temperature schedule.
        let temp = (2.5 * (1.0 - (iter as f64 / cfg.iterations.max(1) as f64))).max(0.05);
        let accepted = delta >= 0.0 || rng.next_f64() < (delta / temp).exp();

        if accepted {
            current_heroes = cand_heroes;
            current_eval = cand_eval;
            if current_eval.objective.total_score > best_obj.total_score {
                best_heroes = current_heroes.clone();
                best_obj = current_eval.objective.clone();
            }
        }
        trace.push(SolverIterationLog {
            iteration: iter + 1,
            accepted,
            candidate_score: if accepted {
                current_eval.objective.total_score
            } else {
                current_eval.objective.total_score + delta
            },
            best_score: best_obj.total_score,
            move_description: desc,
        });
    }

    let best_pool = HeroPool::from_heroes(best_heroes)?;
    validate_pool_constraints(&best_pool, &cfg.tier_bounds)?;

    let diffs: Vec<HeroDiff> = pool
        .heroes()
        .iter()
        .zip(best_pool.heroes().iter())
        .map(|(before, after)| HeroDiff {
            name: before.name.clone(),
            before_tier: before.tier,
            after_tier: after.tier,
            before_power: before.stats.power,
            before_health: before.stats.health,
            after_power: after.stats.power,
            after_health: after.stats.health,
            min_legal_tier: before.min_legal_tier(),
        })
        .collect();

    let report = SolverReport {
        config: cfg.clone(),
        improvement: best_obj.total_score - baseline_obj.total_score,
        baseline_objective: baseline_obj,
        best_objective: best_obj,
        diffs,
        tuned_pool_json: best_pool.to_pretty_json(),
        trace,
    };

    Ok((best_pool, report))
}
