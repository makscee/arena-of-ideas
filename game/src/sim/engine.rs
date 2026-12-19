//! Direct wrapper over `arena`'s live combat engine (`tier_one::simulate_lineups_with_side_seeds`)
//! with zero duplicated combat rules, exact seat-swap symmetry checking, and pathology telemetry.
use crate::{
    duel,
    tier_one::{self, Round},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Deterministic SplitMix64 PRNG (zero modulo bias on powers of two, fast, reproducible).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    #[inline]
    pub fn gen_range(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        if bound <= 1 {
            return 0;
        }
        // Lemire's fast unbiased range reduction in u128.
        ((u128::from(self.next_u64()) * bound as u128) >> 64) as usize
    }

    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
    }

    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_range(i + 1);
            slice.swap(i, j);
        }
    }

    /// Derive a deterministic independent sub-stream from `(seed, domain, index)`.
    pub fn derive(seed: u64, domain: u64, index: u64) -> Self {
        let mut r = Self::new(
            seed ^ domain.wrapping_mul(0xD1B5_4A32_D192_ED03)
                ^ index.wrapping_mul(0x94D0_49BB_1331_11EB),
        );
        let mixed = r.next_u64();
        Self::new(mixed)
    }
}

/// Canonical outcome of one simulated battle from `tier_one::simulate*`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum BattleOutcome {
    LeftWin,
    RightWin,
    Draw,
    /// Board unchanged on non-256 strike because front pair both had 0 effective power.
    StallZeroPower,
    /// Board unchanged on non-256 strike with non-zero power (e.g. infinite shield/sustain equilibrium).
    StallEquilibrium,
    /// Hit the live combat engine's 256-strike safety cutoff.
    StallCutoff256,
}

impl BattleOutcome {
    pub const fn flip(self) -> Self {
        match self {
            Self::LeftWin => Self::RightWin,
            Self::RightWin => Self::LeftWin,
            other => other,
        }
    }

    pub const fn is_stall(self) -> bool {
        matches!(
            self,
            Self::StallZeroPower | Self::StallEquilibrium | Self::StallCutoff256
        )
    }

    /// Standard zero-sum score for the left side (`1.0` win, `0.5` draw/stall, `0.0` loss).
    pub const fn left_score(self) -> f64 {
        match self {
            Self::LeftWin => 1.0,
            Self::RightWin => 0.0,
            Self::Draw | Self::StallZeroPower | Self::StallEquilibrium | Self::StallCutoff256 => {
                0.5
            }
        }
    }
}

/// Summary extracted directly from a `Vec<Round>` returned by `tier_one::simulate*`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleStats {
    pub outcome: BattleOutcome,
    pub strikes: usize,
    pub max_waves_in_round: usize,
    pub hit_wave_cap: bool,
    pub shared_kill_waves: usize,
    pub total_reactions: usize,
    pub total_summons: usize,
    pub hit_summon_cap: bool,
    pub final_living: [usize; 2],
    /// Strikes endured by each initial unit (slot `0..initial_len`) before falling or battle end.
    pub unit_survival_hits: [Vec<u16>; 2],
    /// Reactions triggered by each initial unit during the battle.
    pub unit_reactions_fired: [Vec<u32>; 2],
}

impl BattleStats {
    pub fn is_exact_mirror(&self, swapped: &Self) -> bool {
        self.outcome.flip() == swapped.outcome
            && self.strikes == swapped.strikes
            && self.max_waves_in_round == swapped.max_waves_in_round
            && self.hit_wave_cap == swapped.hit_wave_cap
            && self.shared_kill_waves == swapped.shared_kill_waves
            && self.total_reactions == swapped.total_reactions
            && self.total_summons == swapped.total_summons
            && self.hit_summon_cap == swapped.hit_summon_cap
            && self.final_living == [swapped.final_living[1], swapped.final_living[0]]
            && self.unit_survival_hits[0] == swapped.unit_survival_hits[1]
            && self.unit_survival_hits[1] == swapped.unit_survival_hits[0]
            && self.unit_reactions_fired[0] == swapped.unit_reactions_fired[1]
            && self.unit_reactions_fired[1] == swapped.unit_reactions_fired[0]
    }
}

/// Analyze a live `Vec<Round>` without duplicating any combat rule.
pub fn summarize_rounds(initial_counts: [usize; 2], rounds: &[Round]) -> BattleStats {
    let mut unit_survival_hits = [
        vec![0u16; initial_counts[0]],
        vec![0u16; initial_counts[1]],
    ];
    let mut unit_reactions_fired = [
        vec![0u32; initial_counts[0]],
        vec![0u32; initial_counts[1]],
    ];
    let mut max_waves_in_round = 0usize;
    let mut hit_wave_cap = false;
    let mut shared_kill_waves = 0usize;
    let mut total_reactions = 0usize;
    let mut total_summons = 0usize;

    for round in rounds {
        for side in 0..2 {
            let id = round.front[side];
            if id < initial_counts[side] {
                unit_survival_hits[side][id] = unit_survival_hits[side][id].saturating_add(1);
            }
        }
        max_waves_in_round = max_waves_in_round.max(round.waves.len());
        if round.waves.len() >= tier_one::MAX_WAVES_PER_ROUND {
            hit_wave_cap = true;
        }
        for wave in &round.waves {
            if wave.shared_kill {
                shared_kill_waves += 1;
            }
            total_summons += wave.summoned.len();
            if wave.fatigue_level.is_some() {
                continue;
            }
            total_reactions += wave.reactions.len();
            for rxn in &wave.reactions {
                if rxn.owner.1 < initial_counts[rxn.owner.0] {
                    unit_reactions_fired[rxn.owner.0][rxn.owner.1] += 1;
                }
            }
        }
    }

    let Some(last) = rounds.last() else {
        return BattleStats {
            outcome: BattleOutcome::Draw,
            strikes: 0,
            max_waves_in_round: 0,
            hit_wave_cap: false,
            shared_kill_waves: 0,
            total_reactions: 0,
            total_summons: 0,
            hit_summon_cap: false,
            final_living: [0, 0],
            unit_survival_hits,
            unit_reactions_fired,
        };
    };

    let after = last.after();
    let final_living = [after.living(0).count(), after.living(1).count()];
    let hit_summon_cap = after.summons_created >= duel::SUMMON_LIMIT;

    let outcome = if last.stalled {
        if rounds.len() >= 256 {
            BattleOutcome::StallCutoff256
        } else if last.outcome.before[0].power == 0 && last.outcome.before[1].power == 0 {
            BattleOutcome::StallZeroPower
        } else {
            BattleOutcome::StallEquilibrium
        }
    } else {
        match (final_living[0] > 0, final_living[1] > 0) {
            (true, false) => BattleOutcome::LeftWin,
            (false, true) => BattleOutcome::RightWin,
            _ => BattleOutcome::Draw,
        }
    };

    BattleStats {
        outcome,
        strikes: rounds.len(),
        max_waves_in_round,
        hit_wave_cap,
        shared_kill_waves,
        total_reactions,
        total_summons,
        hit_summon_cap,
        final_living,
        unit_survival_hits,
        unit_reactions_fired,
    }
}

/// Run a battle directly through `tier_one::simulate_lineups_with_side_seeds`, optionally
/// verifying exact 0% seat-swap symmetry by running the mirrored lineup with swapped side seeds.
pub fn run_battle(
    teams: &duel::Teams,
    seeds: [u32; 2],
    verify_seat_swap: bool,
) -> (BattleStats, bool) {
    let counts = [teams[0].len(), teams[1].len()];
    let rounds = tier_one::simulate_lineups_with_side_seeds(teams, seeds);
    let stats = summarize_rounds(counts, &rounds);

    if !verify_seat_swap {
        return (stats, true);
    }

    let swapped_teams: duel::Teams = [teams[1].clone(), teams[0].clone()];
    let swapped_rounds =
        tier_one::simulate_lineups_with_side_seeds(&swapped_teams, [seeds[1], seeds[0]]);
    let swapped_stats = summarize_rounds([counts[1], counts[0]], &swapped_rounds);
    let symmetric = stats.is_exact_mirror(&swapped_stats);
    (stats, symmetric)
}

/// True if any unit in either team uses a random target selector (so multi-seed sampling adds value).
pub fn matchup_is_stochastic(teams: &duel::Teams) -> bool {
    teams.iter().flatten().any(|u| {
        u.hero
            .as_ref()
            .is_some_and(|h| h.targets.iter().any(|t| t.is_random()))
    })
}

/// Minimal, strictly reproducible battle record for any detected invariant violation or pathology.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PathologyExample {
    pub category: String,
    pub context: String,
    pub left_team: Vec<String>,
    pub right_team: Vec<String>,
    pub left_stats: Vec<[u16; 2]>,
    pub right_stats: Vec<[u16; 2]>,
    pub seeds: [u32; 2],
    pub strikes: usize,
    pub detail: String,
}

impl PathologyExample {
    pub fn from_teams(
        category: &str,
        context: &str,
        teams: &duel::Teams,
        seeds: [u32; 2],
        strikes: usize,
        detail: String,
    ) -> Self {
        let fmt_unit = |u: &duel::Unit| -> String {
            match &u.hero {
                Some(h) if h.is_fused() => format!("{} ({})", h.name(), h.ability_summary()),
                Some(h) => h.name(),
                None => "Plain".into(),
            }
        };
        Self {
            category: category.into(),
            context: context.into(),
            left_team: teams[0].iter().map(fmt_unit).collect(),
            right_team: teams[1].iter().map(fmt_unit).collect(),
            left_stats: teams[0]
                .iter()
                .map(|u| [u.stats.power, u.stats.health])
                .collect(),
            right_stats: teams[1]
                .iter()
                .map(|u| [u.stats.power, u.stats.health])
                .collect(),
            seeds,
            strikes,
            detail,
        }
    }

    fn size_key(&self) -> (usize, usize, [u32; 2]) {
        (
            self.left_team.len() + self.right_team.len(),
            self.strikes,
            self.seeds,
        )
    }
}

/// Aggregated invariant & pathology telemetry across a batch of simulated battles.
#[derive(Clone, Debug, Default)]
pub struct TelemetryAccumulator {
    pub battles: u64,
    pub seat_swap_checks: u64,
    pub seat_swap_asymmetries: u64,
    pub left_wins: u64,
    pub right_wins: u64,
    pub draws: u64,
    pub stall_zero_power: u64,
    pub stall_equilibrium: u64,
    pub stall_cutoff_256: u64,
    pub shared_kill_battles: u64,
    pub shared_kill_waves: u64,
    pub wave_cap_hits: u64,
    pub summon_cap_hits: u64,
    pub total_strikes: u64,
    pub max_strikes: usize,
    pub strike_hist: BTreeMap<usize, u64>,
    pub total_unit_instances: u64,
    pub total_unit_survival_hits: u64,
    pub units_surviving_3plus: u64,
    /// Up to `max_examples_per_category` minimal reproducible examples per pathology category.
    pub examples: BTreeMap<String, Vec<PathologyExample>>,
}

const MAX_EXAMPLES_PER_CAT: usize = 5;

impl TelemetryAccumulator {
    pub fn record(
        &mut self,
        context: &str,
        teams: &duel::Teams,
        seeds: [u32; 2],
        stats: &BattleStats,
        checked_swap: bool,
        symmetric: bool,
    ) {
        self.battles += 1;
        if checked_swap {
            self.seat_swap_checks += 1;
            if !symmetric {
                self.seat_swap_asymmetries += 1;
                self.push_example(PathologyExample::from_teams(
                    "seat_swap_asymmetry",
                    context,
                    teams,
                    seeds,
                    stats.strikes,
                    format!(
                        "Mirrored battle differed from forward battle (outcome {:?})",
                        stats.outcome
                    ),
                ));
            }
        }
        match stats.outcome {
            BattleOutcome::LeftWin => self.left_wins += 1,
            BattleOutcome::RightWin => self.right_wins += 1,
            BattleOutcome::Draw => self.draws += 1,
            BattleOutcome::StallZeroPower => {
                self.stall_zero_power += 1;
                self.push_example(PathologyExample::from_teams(
                    "zero_power_deadlock",
                    context,
                    teams,
                    seeds,
                    stats.strikes,
                    "Front pair both reached 0 power; board unchanged".into(),
                ));
            }
            BattleOutcome::StallEquilibrium => {
                self.stall_equilibrium += 1;
                self.push_example(PathologyExample::from_teams(
                    "equilibrium_stall",
                    context,
                    teams,
                    seeds,
                    stats.strikes,
                    "Board returned to identical pre-strike state (shield/sustain loop)".into(),
                ));
            }
            BattleOutcome::StallCutoff256 => {
                self.stall_cutoff_256 += 1;
                self.push_example(PathologyExample::from_teams(
                    "cutoff_256",
                    context,
                    teams,
                    seeds,
                    stats.strikes,
                    "Hit 256-strike safety cutoff".into(),
                ));
            }
        }
        if stats.shared_kill_waves > 0 {
            self.shared_kill_battles += 1;
            self.shared_kill_waves += stats.shared_kill_waves as u64;
            self.push_example(PathologyExample::from_teams(
                "shared_kill",
                context,
                teams,
                seeds,
                stats.strikes,
                format!(
                    "{} wave(s) had multi-source lethal damage with unassigned Caster",
                    stats.shared_kill_waves
                ),
            ));
        }
        if stats.hit_wave_cap {
            self.wave_cap_hits += 1;
            self.push_example(PathologyExample::from_teams(
                "wave_cap_32",
                context,
                teams,
                seeds,
                stats.strikes,
                "Reached MAX_WAVES_PER_ROUND (32) reaction wave cap".into(),
            ));
        }
        if stats.hit_summon_cap {
            self.summon_cap_hits += 1;
            self.push_example(PathologyExample::from_teams(
                "summon_cap_30",
                context,
                teams,
                seeds,
                stats.strikes,
                "Reached SUMMON_LIMIT (30) combat summons".into(),
            ));
        }
        self.total_strikes += stats.strikes as u64;
        self.max_strikes = self.max_strikes.max(stats.strikes);
        *self.strike_hist.entry(stats.strikes).or_insert(0) += 1;

        for side in 0..2 {
            for &hits in &stats.unit_survival_hits[side] {
                if hits > 0 {
                    self.total_unit_instances += 1;
                    self.total_unit_survival_hits += u64::from(hits);
                    if hits >= 3 {
                        self.units_surviving_3plus += 1;
                    }
                }
            }
        }
    }

    fn push_example(&mut self, ex: PathologyExample) {
        let entry = self.examples.entry(ex.category.clone()).or_default();
        // Deduplicate by team composition so we keep distinct minimal repros.
        if entry
            .iter()
            .any(|e| e.left_team == ex.left_team && e.right_team == ex.right_team)
        {
            return;
        }
        entry.push(ex);
        entry.sort_by_key(PathologyExample::size_key);
        if entry.len() > MAX_EXAMPLES_PER_CAT {
            entry.truncate(MAX_EXAMPLES_PER_CAT);
        }
    }

    pub fn merge(&mut self, other: Self) {
        self.battles += other.battles;
        self.seat_swap_checks += other.seat_swap_checks;
        self.seat_swap_asymmetries += other.seat_swap_asymmetries;
        self.left_wins += other.left_wins;
        self.right_wins += other.right_wins;
        self.draws += other.draws;
        self.stall_zero_power += other.stall_zero_power;
        self.stall_equilibrium += other.stall_equilibrium;
        self.stall_cutoff_256 += other.stall_cutoff_256;
        self.shared_kill_battles += other.shared_kill_battles;
        self.shared_kill_waves += other.shared_kill_waves;
        self.wave_cap_hits += other.wave_cap_hits;
        self.summon_cap_hits += other.summon_cap_hits;
        self.total_strikes += other.total_strikes;
        self.max_strikes = self.max_strikes.max(other.max_strikes);
        for (k, v) in other.strike_hist {
            *self.strike_hist.entry(k).or_insert(0) += v;
        }
        self.total_unit_instances += other.total_unit_instances;
        self.total_unit_survival_hits += other.total_unit_survival_hits;
        self.units_surviving_3plus += other.units_surviving_3plus;
        for (_, list) in other.examples {
            for ex in list {
                self.push_example(ex);
            }
        }
    }

    pub fn finalize(&self) -> TelemetryReport {
        let b = self.battles.max(1) as f64;
        let checks = self.seat_swap_checks.max(1) as f64;
        let stall_total = self.stall_zero_power + self.stall_equilibrium + self.stall_cutoff_256;
        let p95_strikes = percentile_from_hist(&self.strike_hist, self.battles, 0.95);
        let median_strikes = percentile_from_hist(&self.strike_hist, self.battles, 0.50);
        let avg_survival = if self.total_unit_instances > 0 {
            self.total_unit_survival_hits as f64 / self.total_unit_instances as f64
        } else {
            0.0
        };
        let surviving_3plus_rate = if self.total_unit_instances > 0 {
            self.units_surviving_3plus as f64 / self.total_unit_instances as f64
        } else {
            0.0
        };
        let pathologies: Vec<PathologyExample> = self
            .examples
            .values()
            .flat_map(|v| v.iter().cloned())
            .collect();

        TelemetryReport {
            battles_evaluated: self.battles,
            seat_swap_checks: self.seat_swap_checks,
            seat_swap_asymmetries: self.seat_swap_asymmetries,
            seat_swap_asymmetry_rate: self.seat_swap_asymmetries as f64 / checks,
            left_win_rate: self.left_wins as f64 / b,
            right_win_rate: self.right_wins as f64 / b,
            draw_rate: self.draws as f64 / b,
            stall_total_rate: stall_total as f64 / b,
            stall_zero_power_rate: self.stall_zero_power as f64 / b,
            stall_equilibrium_rate: self.stall_equilibrium as f64 / b,
            cutoff_256_rate: self.stall_cutoff_256 as f64 / b,
            shared_kill_battle_rate: self.shared_kill_battles as f64 / b,
            shared_kill_waves: self.shared_kill_waves,
            wave_cap_32_rate: self.wave_cap_hits as f64 / b,
            summon_cap_30_rate: self.summon_cap_hits as f64 / b,
            avg_strikes_per_battle: self.total_strikes as f64 / b,
            median_strikes,
            p95_strikes,
            max_strikes: self.max_strikes,
            avg_survival_hits_per_unit: avg_survival,
            units_surviving_3plus_rate: surviving_3plus_rate,
            pathologies,
        }
    }
}

fn percentile_from_hist(hist: &BTreeMap<usize, u64>, total: u64, q: f64) -> usize {
    if total == 0 {
        return 0;
    }
    let threshold = ((total as f64) * q).ceil().max(1.0) as u64;
    let mut seen = 0u64;
    for (&val, &cnt) in hist {
        seen += cnt;
        if seen >= threshold {
            return val;
        }
    }
    hist.keys().next_back().copied().unwrap_or(0)
}

/// Serializable invariant & pathology report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TelemetryReport {
    pub battles_evaluated: u64,
    pub seat_swap_checks: u64,
    pub seat_swap_asymmetries: u64,
    pub seat_swap_asymmetry_rate: f64,
    pub left_win_rate: f64,
    pub right_win_rate: f64,
    pub draw_rate: f64,
    pub stall_total_rate: f64,
    pub stall_zero_power_rate: f64,
    pub stall_equilibrium_rate: f64,
    pub cutoff_256_rate: f64,
    pub shared_kill_battle_rate: f64,
    pub shared_kill_waves: u64,
    pub wave_cap_32_rate: f64,
    pub summon_cap_30_rate: f64,
    pub avg_strikes_per_battle: f64,
    pub median_strikes: usize,
    pub p95_strikes: usize,
    pub max_strikes: usize,
    pub avg_survival_hits_per_unit: f64,
    pub units_surviving_3plus_rate: f64,
    pub pathologies: Vec<PathologyExample>,
}

/// Deterministic work-stealing parallel map using `std::thread::scope` (zero external crates).
/// Results are returned in exact input index order, independent of thread scheduling or `threads`.
pub fn par_map<T, R, F>(items: &[T], threads: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(usize, &T) -> R + Sync,
{
    let n = items.len();
    if n == 0 {
        return Vec::new();
    }
    let worker_count = threads.max(1).min(n);
    if worker_count == 1 {
        return items.iter().enumerate().map(|(i, x)| f(i, x)).collect();
    }

    use std::sync::atomic::{AtomicUsize, Ordering};
    let next_idx = AtomicUsize::new(0);
    let mut slots: Vec<Option<R>> = (0..n).map(|_| None).collect();

    // Chunk size balances load while avoiding atomic contention.
    let chunk = (n / (worker_count * 8)).clamp(1, 32);

    let per_worker_results: Vec<Vec<(usize, R)>> = std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            let next_ref = &next_idx;
            let f_ref = &f;
            handles.push(s.spawn(move || {
                let mut local = Vec::new();
                loop {
                    let start = next_ref.fetch_add(chunk, Ordering::Relaxed);
                    if start >= n {
                        break;
                    }
                    let end = (start + chunk).min(n);
                    for (i, item) in items.iter().enumerate().take(end).skip(start) {
                        local.push((i, f_ref(i, item)));
                    }
                }
                local
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().expect("sim worker thread panicked"))
            .collect()
    });

    for batch in per_worker_results {
        for (i, val) in batch {
            slots[i] = Some(val);
        }
    }
    slots
        .into_iter()
        .map(|opt| opt.expect("every par_map slot filled"))
        .collect()
}
