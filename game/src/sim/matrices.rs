//! Unfused 1v1, 3v3, and 5v5 matchup matrices plus `DESIGN.md` quality metrics
//! (`+1 HP` / `+1 Power` sensitivity, position sensitivity, and cross-tier relevance).
use crate::{
    duel,
    sim::engine::{
        BattleOutcome, Rng, TelemetryAccumulator, matchup_is_stochastic, par_map, run_battle,
    },
    tier_one::{Hero, HeroPool},
};
use serde::{Deserialize, Serialize};

/// Per-hero summary in a given unfused format (1v1, 3v3, or 5v5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroFormatStats {
    pub name: String,
    pub tier: u8,
    pub power: u16,
    pub health: u16,
    pub appearances: u64,
    pub score_rate: f64,
    pub win_rate: f64,
    pub draw_rate: f64,
    pub stall_rate: f64,
    pub front_score_rate: f64,
    pub back_score_rate: f64,
    pub avg_survival_hits: f64,
    pub avg_reactions_per_battle: f64,
}

/// Complete unfused matchup evaluation across 1v1, 3v3, and 5v5.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnfusedMatricesReport {
    pub hero_names: Vec<String>,
    pub one_v_one_matrix: Vec<Vec<f64>>,
    pub one_v_one: Vec<HeroFormatStats>,
    pub three_v_three: Vec<HeroFormatStats>,
    pub five_v_five: Vec<HeroFormatStats>,
    pub win_rate_spread_1v1: f64,
    pub win_rate_spread_3v3: f64,
    pub win_rate_spread_5v5: f64,
    pub win_rate_stddev_5v5: f64,
}

#[derive(Clone, Default)]
struct HeroAcc {
    appearances: u64,
    score_sum: f64,
    wins: u64,
    draws: u64,
    stalls: u64,
    front_appearances: u64,
    front_score_sum: f64,
    back_appearances: u64,
    back_score_sum: f64,
    survival_hits_sum: u64,
    survival_instances: u64,
    reactions_sum: u64,
}

impl HeroAcc {
    fn merge(&mut self, o: &Self) {
        self.appearances += o.appearances;
        self.score_sum += o.score_sum;
        self.wins += o.wins;
        self.draws += o.draws;
        self.stalls += o.stalls;
        self.front_appearances += o.front_appearances;
        self.front_score_sum += o.front_score_sum;
        self.back_appearances += o.back_appearances;
        self.back_score_sum += o.back_score_sum;
        self.survival_hits_sum += o.survival_hits_sum;
        self.survival_instances += o.survival_instances;
        self.reactions_sum += o.reactions_sum;
    }

    fn finalize(&self, hero: &Hero) -> HeroFormatStats {
        let app = self.appearances.max(1) as f64;
        let front = if self.front_appearances > 0 {
            self.front_score_sum / self.front_appearances as f64
        } else {
            self.score_sum / app
        };
        let back = if self.back_appearances > 0 {
            self.back_score_sum / self.back_appearances as f64
        } else {
            self.score_sum / app
        };
        let surv = if self.survival_instances > 0 {
            self.survival_hits_sum as f64 / self.survival_instances as f64
        } else {
            0.0
        };
        HeroFormatStats {
            name: hero.name.clone(),
            tier: hero.tier,
            power: hero.stats.power,
            health: hero.stats.health,
            appearances: self.appearances,
            score_rate: self.score_sum / app,
            win_rate: self.wins as f64 / app,
            draw_rate: self.draws as f64 / app,
            stall_rate: self.stalls as f64 / app,
            front_score_rate: front,
            back_score_rate: back,
            avg_survival_hits: surv,
            avg_reactions_per_battle: self.reactions_sum as f64 / app,
        }
    }
}

fn record_side_acc(
    acc: &mut [HeroAcc],
    indices: &[usize],
    outcome: BattleOutcome,
    is_left: bool,
    survival: &[u16],
    reactions: &[u32],
) {
    let eff = if is_left { outcome } else { outcome.flip() };
    let score = eff.left_score();
    let is_win = eff == BattleOutcome::LeftWin;
    let is_draw = eff == BattleOutcome::Draw;
    let is_stall = eff.is_stall();

    for (pos, &hero_idx) in indices.iter().enumerate() {
        let h = &mut acc[hero_idx];
        h.appearances += 1;
        h.score_sum += score;
        if is_win {
            h.wins += 1;
        }
        if is_draw {
            h.draws += 1;
        }
        if is_stall {
            h.stalls += 1;
        }
        if pos == 0 {
            h.front_appearances += 1;
            h.front_score_sum += score;
        } else {
            h.back_appearances += 1;
            h.back_score_sum += score;
        }
        if let Some(&hits) = survival.get(pos)
            && hits > 0
        {
            h.survival_instances += 1;
            h.survival_hits_sum += u64::from(hits);
        }
        if let Some(&rxn) = reactions.get(pos) {
            h.reactions_sum += u64::from(rxn);
        }
    }
}

fn spread_and_std(rows: &[HeroFormatStats]) -> (f64, f64) {
    if rows.is_empty() {
        return (0.0, 0.0);
    }
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    let mut sum = 0.0;
    for r in rows {
        min_v = min_v.min(r.score_rate);
        max_v = max_v.max(r.score_rate);
        sum += r.score_rate;
    }
    let mean = sum / rows.len() as f64;
    let var = rows
        .iter()
        .map(|r| {
            let d = r.score_rate - mean;
            d * d
        })
        .sum::<f64>()
        / rows.len() as f64;
    ((max_v - min_v).max(0.0), var.sqrt())
}

/// Evaluate exhaustive 1v1 + stratified Monte Carlo 3v3 & 5v5 unfused matchup matrices.
pub fn evaluate_unfused_matrices(
    pool: &HeroPool,
    seed: u64,
    team_samples: usize,
    stochastic_seeds: usize,
    threads: usize,
    verify_seat_swap: bool,
) -> (UnfusedMatricesReport, TelemetryAccumulator) {
    let heroes = pool.heroes();
    let n = heroes.len();
    let mut total_tel = TelemetryAccumulator::default();

    // --- 1v1 Exhaustive Matrix (all N x N pairs) ---
    let mut pairs_1v1 = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            pairs_1v1.push((i, j));
        }
    }
    let results_1v1 = par_map(&pairs_1v1, threads, |idx, &(i, j)| {
        let mut tel = TelemetryAccumulator::default();
        let teams: duel::Teams = [
            vec![duel::Unit::from_hero(0, &heroes[i])],
            vec![duel::Unit::from_hero(0, &heroes[j])],
        ];
        let reps = if matchup_is_stochastic(&teams) {
            stochastic_seeds.max(1)
        } else {
            1
        };
        let mut rng = Rng::derive(seed, 0x1111, idx as u64);
        let mut score_sum = 0.0;
        let mut acc_i = HeroAcc::default();
        for _ in 0..reps {
            let seeds = [rng.next_u32(), rng.next_u32()];
            let (stats, sym) = run_battle(&teams, seeds, verify_seat_swap);
            tel.record("unfused_1v1", &teams, seeds, &stats, verify_seat_swap, sym);
            score_sum += stats.outcome.left_score();
            let mut tmp = [HeroAcc::default()];
            record_side_acc(
                &mut tmp,
                &[0],
                stats.outcome,
                true,
                &stats.unit_survival_hits[0],
                &stats.unit_reactions_fired[0],
            );
            acc_i.merge(&tmp[0]);
        }
        (i, j, score_sum / reps as f64, acc_i, tel)
    });

    let mut matrix_1v1 = vec![vec![0.5; n]; n];
    let mut acc_1v1 = vec![HeroAcc::default(); n];
    for (i, j, score, acc_i, tel) in results_1v1 {
        matrix_1v1[i][j] = score;
        acc_1v1[i].merge(&acc_i);
        total_tel.merge(tel);
    }
    let one_v_one: Vec<HeroFormatStats> = heroes
        .iter()
        .enumerate()
        .map(|(i, h)| acc_1v1[i].finalize(h))
        .collect();

    // --- 3v3 & 5v5 Stratified Monte Carlo ---
    let (three_v_three, tel_3) = evaluate_team_size(
        heroes,
        3,
        team_samples,
        seed,
        0x3333,
        threads,
        verify_seat_swap,
    );
    total_tel.merge(tel_3);

    let (five_v_five, tel_5) = evaluate_team_size(
        heroes,
        5,
        team_samples,
        seed,
        0x5555,
        threads,
        verify_seat_swap,
    );
    total_tel.merge(tel_5);

    let (spread_1, _) = spread_and_std(&one_v_one);
    let (spread_3, _) = spread_and_std(&three_v_three);
    let (spread_5, std_5) = spread_and_std(&five_v_five);

    (
        UnfusedMatricesReport {
            hero_names: heroes.iter().map(|h| h.name.clone()).collect(),
            one_v_one_matrix: matrix_1v1,
            one_v_one,
            three_v_three,
            five_v_five,
            win_rate_spread_1v1: spread_1,
            win_rate_spread_3v3: spread_3,
            win_rate_spread_5v5: spread_5,
            win_rate_stddev_5v5: std_5,
        },
        total_tel,
    )
}

fn build_stratified_team(rng: &mut Rng, n: usize, size: usize, forced_hero: Option<usize>) -> Vec<usize> {
    let mut team = Vec::with_capacity(size);
    if let Some(h) = forced_hero {
        team.push(h);
    }
    // Prefer mostly distinct heroes with occasional duplicates (like real shop boards).
    while team.len() < size {
        let pick = rng.gen_range(n);
        if n >= size && team.contains(&pick) && rng.gen_range(4) != 0 {
            continue;
        }
        team.push(pick);
    }
    rng.shuffle(&mut team);
    team
}

fn evaluate_team_size(
    heroes: &[Hero],
    team_size: usize,
    samples: usize,
    seed: u64,
    domain: u64,
    threads: usize,
    verify_seat_swap: bool,
) -> (Vec<HeroFormatStats>, TelemetryAccumulator) {
    let n = heroes.len();
    let sample_indices: Vec<usize> = (0..samples).collect();
    let context = if team_size == 3 {
        "unfused_3v3"
    } else {
        "unfused_5v5"
    };

    let chunk_results = par_map(&sample_indices, threads, |idx, _| {
        let mut rng = Rng::derive(seed, domain, idx as u64);
        // Guarantee balanced coverage of every hero in both front and back slots.
        let forced_left = Some(idx % n);
        let forced_right = Some((idx / n + idx) % n);
        let left_idx = build_stratified_team(&mut rng, n, team_size, forced_left);
        let right_idx = build_stratified_team(&mut rng, n, team_size, forced_right);

        let teams: duel::Teams = [
            left_idx
                .iter()
                .enumerate()
                .map(|(art, &h)| duel::Unit::from_hero(art, &heroes[h]))
                .collect(),
            right_idx
                .iter()
                .enumerate()
                .map(|(art, &h)| duel::Unit::from_hero(art, &heroes[h]))
                .collect(),
        ];
        let seeds = [rng.next_u32(), rng.next_u32()];
        let (stats, sym) = run_battle(&teams, seeds, verify_seat_swap);
        let mut tel = TelemetryAccumulator::default();
        tel.record(context, &teams, seeds, &stats, verify_seat_swap, sym);
        (left_idx, right_idx, stats, tel)
    });

    let mut acc = vec![HeroAcc::default(); n];
    let mut total_tel = TelemetryAccumulator::default();
    for (left_idx, right_idx, stats, tel) in chunk_results {
        record_side_acc(
            &mut acc,
            &left_idx,
            stats.outcome,
            true,
            &stats.unit_survival_hits[0],
            &stats.unit_reactions_fired[0],
        );
        record_side_acc(
            &mut acc,
            &right_idx,
            stats.outcome,
            false,
            &stats.unit_survival_hits[1],
            &stats.unit_reactions_fired[1],
        );
        total_tel.merge(tel);
    }

    let rows = heroes
        .iter()
        .enumerate()
        .map(|(i, h)| acc[i].finalize(h))
        .collect();
    (rows, total_tel)
}

/// Per-hero `±1` stat sensitivity breakdown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroSensitivity {
    pub name: String,
    pub plus_1_hp_flip_rate: f64,
    pub minus_1_hp_flip_rate: f64,
    pub plus_1_power_flip_rate: f64,
    pub minus_1_power_flip_rate: f64,
    pub combined_flip_rate: f64,
}

/// Cross-tier relevance metrics (`DESIGN.md` Component balance: lower tiers keep a real job).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrossTierRelevanceReport {
    pub distinct_tiers: Vec<u8>,
    pub is_multi_tier: bool,
    pub per_tier_meta_pick_share: Vec<TierShare>,
    /// Share of slots in fused-5v5 Nash teams still occupied by unfused units.
    pub unfused_slot_share_in_fused_meta: f64,
    /// Lower-tier hero share (tiers < max_tier) in mixed-tier Nash meta teams (0.0 if single-tier).
    pub lower_tier_meta_share: f64,
    /// Fraction of lower-tier heroes that appear in mixed-tier meta or top fusions with higher tiers.
    pub lower_tier_active_fraction: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TierShare {
    pub tier: u8,
    pub hero_count: usize,
    pub avg_stat_total: f64,
    pub meta_pick_share: f64,
    pub fusion_parent_share: f64,
}

/// All `DESIGN.md` quality metrics in one structured report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QualityMetricsReport {
    pub sensitivity_samples: usize,
    pub plus_1_hp_flip_rate: f64,
    pub minus_1_hp_flip_rate: f64,
    pub plus_1_power_flip_rate: f64,
    pub minus_1_power_flip_rate: f64,
    pub combined_pm1_sensitivity: f64,
    pub per_hero_sensitivity: Vec<HeroSensitivity>,
    pub position_samples: usize,
    pub adjacent_swap_flip_rate: f64,
    pub any_reorder_flip_rate: f64,
    pub mean_distinct_outcomes_per_lineup: f64,
    pub cross_tier: CrossTierRelevanceReport,
}

/// Measure `+1 HP` / `+1 Power` sensitivity and position sensitivity across 1v1, 3v3, 5v5, and
/// evolved meta lineups (passed via `meta_teams`).
pub fn evaluate_quality_metrics(
    pool: &HeroPool,
    meta_teams: &[Vec<duel::Unit>],
    seed: u64,
    sensitivity_samples: usize,
    position_samples: usize,
    threads: usize,
    cross_tier: CrossTierRelevanceReport,
) -> QualityMetricsReport {
    let heroes = pool.heroes();
    let n = heroes.len();

    // Build deterministic matchup list combining 1v1, 3v3, 5v5, and real meta matchups.
    let mut sens_cases: Vec<(duel::Teams, [u32; 2], usize)> =
        Vec::with_capacity(sensitivity_samples);
    let mut rng = Rng::derive(seed, 0x7777, 0);
    for idx in 0..sensitivity_samples {
        let mode = idx % 4;
        let teams: duel::Teams = if mode == 3 && meta_teams.len() >= 2 {
            let a = rng.gen_range(meta_teams.len());
            let mut b = rng.gen_range(meta_teams.len());
            if b == a {
                b = (a + 1) % meta_teams.len();
            }
            [meta_teams[a].clone(), meta_teams[b].clone()]
        } else {
            let size = match mode {
                0 => 1,
                1 => 3,
                _ => 5,
            };
            let left_idx = build_stratified_team(&mut rng, n, size, Some(idx % n));
            let right_idx = build_stratified_team(&mut rng, n, size, None);
            [
                left_idx
                    .iter()
                    .enumerate()
                    .map(|(art, &h)| duel::Unit::from_hero(art, &heroes[h]))
                    .collect(),
                right_idx
                    .iter()
                    .enumerate()
                    .map(|(art, &h)| duel::Unit::from_hero(art, &heroes[h]))
                    .collect(),
            ]
        };
        let slot_to_perturb = rng.gen_range(teams[0].len());
        let seeds = [rng.next_u32(), rng.next_u32()];
        sens_cases.push((teams, seeds, slot_to_perturb));
    }

    let sens_results = par_map(&sens_cases, threads, |_, (teams, seeds, slot)| {
        let base_out = run_battle(teams, *seeds, false).0.outcome;
        let target_name = teams[0][*slot]
            .hero
            .as_ref()
            .map(|h| h.primary_base().to_string());

        let test_delta = |dp: i32, dh: i32| -> Option<bool> {
            let cur = teams[0][*slot].stats;
            let new_p = i32::from(cur.power) + dp;
            let new_h = i32::from(cur.health) + dh;
            if new_p < 0 || new_h < 1 {
                return None;
            }
            let mut mod_teams = teams.clone();
            mod_teams[0][*slot].stats.power = new_p as u16;
            mod_teams[0][*slot].stats.health = new_h as u16;
            let out = run_battle(&mod_teams, *seeds, false).0.outcome;
            Some(out != base_out)
        };

        (
            target_name,
            test_delta(0, 1),
            test_delta(0, -1),
            test_delta(1, 0),
            test_delta(-1, 0),
        )
    });

    let mut totals = [(0u64, 0u64); 4]; // (flips, trials) for +hp, -hp, +pwr, -pwr
    let mut per_hero: Vec<[(u64, u64); 4]> = vec![[(0, 0); 4]; n];

    for (name_opt, php, mhp, ppwr, mpwr) in sens_results {
        let h_idx = name_opt
            .as_deref()
            .and_then(|nm| heroes.iter().position(|h| h.name == nm));
        for (k, res) in [php, mhp, ppwr, mpwr].into_iter().enumerate() {
            if let Some(flipped) = res {
                totals[k].1 += 1;
                if flipped {
                    totals[k].0 += 1;
                }
                if let Some(i) = h_idx {
                    per_hero[i][k].1 += 1;
                    if flipped {
                        per_hero[i][k].0 += 1;
                    }
                }
            }
        }
    }

    let rate = |(f, t): (u64, u64)| if t > 0 { f as f64 / t as f64 } else { 0.0 };
    let total_flips: u64 = totals.iter().map(|x| x.0).sum();
    let total_trials: u64 = totals.iter().map(|x| x.1).sum();

    let per_hero_sensitivity = heroes
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let hf: u64 = per_hero[i].iter().map(|x| x.0).sum();
            let ht: u64 = per_hero[i].iter().map(|x| x.1).sum();
            HeroSensitivity {
                name: h.name.clone(),
                plus_1_hp_flip_rate: rate(per_hero[i][0]),
                minus_1_hp_flip_rate: rate(per_hero[i][1]),
                plus_1_power_flip_rate: rate(per_hero[i][2]),
                minus_1_power_flip_rate: rate(per_hero[i][3]),
                combined_flip_rate: rate((hf, ht)),
            }
        })
        .collect();

    // --- Position sensitivity across 3v3, 5v5, and meta 5v5 matchups ---
    let mut pos_cases: Vec<(duel::Teams, [u32; 2])> = Vec::with_capacity(position_samples);
    let mut prng = Rng::derive(seed, 0x8888, 0);
    for idx in 0..position_samples {
        let teams: duel::Teams = if idx % 3 == 2 && meta_teams.len() >= 2 {
            let a = prng.gen_range(meta_teams.len());
            let mut b = prng.gen_range(meta_teams.len());
            if b == a {
                b = (a + 1) % meta_teams.len();
            }
            [meta_teams[a].clone(), meta_teams[b].clone()]
        } else {
            let size = if idx % 3 == 0 { 3 } else { 5 };
            let left_idx = build_stratified_team(&mut prng, n, size, None);
            let right_idx = build_stratified_team(&mut prng, n, size, None);
            [
                left_idx
                    .iter()
                    .enumerate()
                    .map(|(art, &h)| duel::Unit::from_hero(art, &heroes[h]))
                    .collect(),
                right_idx
                    .iter()
                    .enumerate()
                    .map(|(art, &h)| duel::Unit::from_hero(art, &heroes[h]))
                    .collect(),
            ]
        };
        let seeds = [prng.next_u32(), prng.next_u32()];
        pos_cases.push((teams, seeds));
    }

    let pos_results = par_map(&pos_cases, threads, |idx, (teams, seeds)| {
        let base_out = run_battle(teams, *seeds, false).0.outcome;
        let len = teams[0].len();
        let mut adj_trials = 0u64;
        let mut adj_flips = 0u64;
        let mut any_flip = false;
        let mut distinct = vec![base_out];

        // Test every adjacent swap that actually swaps two distinct units.
        for k in 0..len.saturating_sub(1) {
            if teams[0][k] == teams[0][k + 1] {
                continue;
            }
            let mut mod_teams = teams.clone();
            mod_teams[0].swap(k, k + 1);
            let out = run_battle(&mod_teams, *seeds, false).0.outcome;
            adj_trials += 1;
            if out != base_out {
                adj_flips += 1;
                any_flip = true;
            }
            if !distinct.contains(&out) {
                distinct.push(out);
            }
        }

        // Also test 4 deterministic non-adjacent permutations (reverse + 3 shuffles).
        let mut r = Rng::derive(seed, 0x8899, idx as u64);
        let mut rev = teams.clone();
        rev[0].reverse();
        if rev[0] != teams[0] {
            let out = run_battle(&rev, *seeds, false).0.outcome;
            if out != base_out {
                any_flip = true;
            }
            if !distinct.contains(&out) {
                distinct.push(out);
            }
        }
        for _ in 0..3 {
            let mut shuf = teams.clone();
            r.shuffle(&mut shuf[0]);
            if shuf[0] != teams[0] {
                let out = run_battle(&shuf, *seeds, false).0.outcome;
                if out != base_out {
                    any_flip = true;
                }
                if !distinct.contains(&out) {
                    distinct.push(out);
                }
            }
        }

        (adj_flips, adj_trials, any_flip, distinct.len() as u64)
    });

    let mut adj_flips = 0u64;
    let mut adj_trials = 0u64;
    let mut any_flips = 0u64;
    let mut distinct_sum = 0u64;
    for (af, at, any, d) in &pos_results {
        adj_flips += *af;
        adj_trials += *at;
        if *any {
            any_flips += 1;
        }
        distinct_sum += *d;
    }
    let pos_n = pos_results.len().max(1) as f64;

    QualityMetricsReport {
        sensitivity_samples,
        plus_1_hp_flip_rate: rate(totals[0]),
        minus_1_hp_flip_rate: rate(totals[1]),
        plus_1_power_flip_rate: rate(totals[2]),
        minus_1_power_flip_rate: rate(totals[3]),
        combined_pm1_sensitivity: rate((total_flips, total_trials)),
        per_hero_sensitivity,
        position_samples,
        adjacent_swap_flip_rate: rate((adj_flips, adj_trials)),
        any_reorder_flip_rate: any_flips as f64 / pos_n,
        mean_distinct_outcomes_per_lineup: distinct_sum as f64 / pos_n,
        cross_tier,
    }
}
