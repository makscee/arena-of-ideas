//! Strategy-diverse, combat-rollout-driven bots, opening analyzer, and legal 10-floor
//! Tower seeder for Ability Chains (`makscee/games#153`, `#162`).
//!
//! Every bot plays strictly legal [`ChainRun`] shop actions over the active [`ChainRoster`]
//! (`production_roster()` for production seeding and balance analysis; never Ghosts and never
//! hand-crafted illegal boards).
use crate::{
    chains::{
        combat::simulate_chains,
        fusion::{ChainFusionChoice, ChainUnit},
        roster::{AbilityColor, ChainHero, ChainRoster, ConditionTarget, ConditionTrigger},
        shop::{ChainEconomy, ChainShop, ChainShopAction},
        tower::{
            ChainFight, ChainRun, ChainSeedEntry, ChainSeedFloor, ChainTowerSeed,
            DEFAULT_SEED_HEIGHT, FLOOR_BOSS_MIN, active_lineup,
        },
    },
    duel::CAPACITY,
    rng::Rng,
    run::ResultKind,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Eight distinct Ability Chains strategic lenses spanning all ten ability colors.
/// Every strategy plays at full strength using live combat rollouts; diversity comes
/// from genuinely different engine plans rather than handicapping.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ChainStrategy {
    /// Magic Missile / Ricochet -> Plague lethal-contact Skeleton engines.
    LethalPlague,
    /// Multi-hit Ricochet + Magic Missile carry volleys and Enhancer scaling.
    VolleyCarry,
    /// Summon -> Bone Cannon / Custodian / Director token-arrival & sacrifice engines.
    SummonCannon,
    /// Shield -> retaliation (Magic Missile / Plague / Ricochet / Feast) absorption engines.
    ShieldCounter,
    /// Bone Cannon -> Rebirth and Rebirth -> Summon immortal-sacrifice loops.
    RebirthLoop,
    /// Feast -> carry HP-steal bruisers and Bloodthinner scaling.
    FeastBruiser,
    /// Betray + Swap enemy-formation disruption engines.
    Disruptor,
    /// Pure combat-EV tempo & opportunistic pivoting with no color lock-in.
    FlexTempo,
}

impl ChainStrategy {
    pub const ALL: [Self; 8] = [
        Self::LethalPlague,
        Self::VolleyCarry,
        Self::SummonCannon,
        Self::ShieldCounter,
        Self::RebirthLoop,
        Self::FeastBruiser,
        Self::Disruptor,
        Self::FlexTempo,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::LethalPlague => "LethalPlague",
            Self::VolleyCarry => "VolleyCarry",
            Self::SummonCannon => "SummonCannon",
            Self::ShieldCounter => "ShieldCounter",
            Self::RebirthLoop => "RebirthLoop",
            Self::FeastBruiser => "FeastBruiser",
            Self::Disruptor => "Disruptor",
            Self::FlexTempo => "FlexTempo",
        }
    }

    pub const fn bot_name(self) -> &'static str {
        match self {
            Self::LethalPlague => "bot-plague",
            Self::VolleyCarry => "bot-volley",
            Self::SummonCannon => "bot-cannon",
            Self::ShieldCounter => "bot-shield",
            Self::RebirthLoop => "bot-rebirth",
            Self::FeastBruiser => "bot-feast",
            Self::Disruptor => "bot-disrupt",
            Self::FlexTempo => "bot-tempo",
        }
    }

    pub const fn favored_colors(self) -> &'static [AbilityColor] {
        use AbilityColor::*;
        match self {
            Self::LethalPlague => &[Plague, MagicMissile, Ricochet],
            Self::VolleyCarry => &[Ricochet, MagicMissile, Feast],
            Self::SummonCannon => &[Summon, BoneCannon, MagicMissile, Shield],
            Self::ShieldCounter => &[Shield, MagicMissile, Plague, Ricochet],
            Self::RebirthLoop => &[Rebirth, BoneCannon, Summon],
            Self::FeastBruiser => &[Feast, MagicMissile, Ricochet, Shield],
            Self::Disruptor => &[Betray, Swap, MagicMissile, Plague],
            Self::FlexTempo => &[],
        }
    }

    /// How strongly this strategy values stacking copies (even with zero immediate combat gain)
    /// toward an early triple on floors 1–5.
    pub const fn copy_invest_weight(self) -> f64 {
        match self {
            Self::FlexTempo => 0.45,
            Self::LethalPlague | Self::VolleyCarry | Self::SummonCannon => 0.90,
            Self::ShieldCounter | Self::RebirthLoop | Self::FeastBruiser | Self::Disruptor => 0.85,
        }
    }
}

/// Opening investment policy used in controlled matched-seed opening experiments.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum OpeningPolicy {
    /// Fill bodies first for maximum immediate board stats; only stack with leftover gold
    /// that cannot buy a new body.
    TempoWide,
    /// Actively invest in matching color copies (zero immediate power) from floor 1 to reach
    /// triples and fuse early, while still keeping a playable board.
    CopyInvestor,
    /// Aggressively force the earliest triple by stacking and freezing copies even with 1–2 bodies.
    GreedyTriple,
    /// Balanced combat-EV rollout policy that weighs copy progress against immediate survival.
    CombatEv,
}

impl OpeningPolicy {
    pub const ALL: [Self; 4] = [
        Self::TempoWide,
        Self::CopyInvestor,
        Self::GreedyTriple,
        Self::CombatEv,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TempoWide => "TempoWide",
            Self::CopyInvestor => "CopyInvestor",
            Self::GreedyTriple => "GreedyTriple",
            Self::CombatEv => "CombatEV",
        }
    }
}

/// Configuration for generating a legal 10-floor Ability Chains Tower seed.
#[derive(Clone, Debug)]
pub struct ChainSeedConfig {
    pub height: u32,
    pub min_runs: usize,
    pub max_runs: usize,
    pub wave_size: usize,
    pub max_challengers_per_floor: usize,
    pub seed: u64,
    pub economy: ChainEconomy,
    pub threads: usize,
    /// Number of opponent rollouts per candidate action (higher = stronger bots, slower seeding).
    pub rollout_samples: usize,
}

impl Default for ChainSeedConfig {
    fn default() -> Self {
        Self {
            height: DEFAULT_SEED_HEIGHT,
            min_runs: 160,
            max_runs: 320,
            wave_size: 8,
            max_challengers_per_floor: 12,
            seed: 0xA11_C4A1_0162,
            economy: ChainEconomy::default(),
            threads: std::thread::available_parallelism()
                .map(|n| n.get().min(8))
                .unwrap_or(4),
            rollout_samples: 4,
        }
    }
}

/// Per-strategy performance scorecard from a Tower seeding or balance sweep run.
#[derive(Clone, Debug, Default)]
pub struct ChainStrategyStats {
    pub runs: usize,
    pub floor_sum: usize,
    pub max_floor: u32,
    pub reached_f5: usize,
    pub reached_f8: usize,
    pub reached_f10: usize,
    pub cleared_f10: usize,
    pub total_wins: usize,
    pub total_fights: usize,
    pub fusions_made: usize,
    pub stalls: usize,
    pub lives_at_f5_sum: usize,
    pub lives_at_f5_count: usize,
    pub first_triple_floor_sum: usize,
    pub first_triple_count: usize,
    pub first_possible_fusion_floor_sum: usize,
    pub first_possible_fusion_count: usize,
    pub first_chosen_fusion_floor_sum: usize,
    pub first_chosen_fusion_count: usize,
    pub fused_by_f4: usize,
    pub fused_by_f5: usize,
    pub triple_or_fused_by_f5: usize,
}

/// Full report returned alongside a generated [`ChainTowerSeed`].
#[derive(Clone, Debug)]
pub struct ChainSeedReport {
    pub runs_completed: usize,
    pub height: u32,
    pub total_fights: usize,
    pub total_stalls: usize,
    pub by_strategy: BTreeMap<ChainStrategy, ChainStrategyStats>,
    pub ability_in_f10_winners: BTreeMap<AbilityColor, usize>,
    pub ability_in_f8_plus: BTreeMap<AbilityColor, usize>,
    pub ability_in_bosses: BTreeMap<AbilityColor, usize>,
    pub ability_in_tower_pool: BTreeMap<AbilityColor, usize>,
    pub hero_appearances: BTreeMap<String, usize>,
    pub hero_win_counts: BTreeMap<String, (usize, usize)>,
    pub winning_chains: BTreeMap<String, usize>,
    pub floor_pool_counts: Vec<(u32, usize)>,
    pub f10_winner_runs: usize,
    pub f8_plus_runs: usize,
}

/// Per-run opening and progression record for matched-seed opening analysis.
#[derive(Clone, Debug)]
pub struct OpeningRunRecord {
    pub seed: u64,
    pub policy: OpeningPolicy,
    /// First floor where 3 copies of any one ability color were *seen* in offers.
    pub first_seen_triple_floor: Option<u32>,
    /// First floor where the player actually held a `triple_ready` unit (3/3 copies).
    pub first_acquired_triple_floor: Option<u32>,
    /// First floor where a legal fusion was possible (`triple_ready` + compatible partner on team).
    pub first_possible_fusion_floor: Option<u32>,
    /// First floor where the bot actually committed a fusion.
    pub first_chosen_fusion_floor: Option<u32>,
    /// Floor-by-floor fight outcomes (`true` = win) for floors 1..=10.
    pub floor_wins: Vec<(u32, bool)>,
    /// Floor-by-floor team snapshots (up to floor 10) for head-to-head comparison.
    pub floor_teams: Vec<(u32, Vec<ChainUnit>)>,
    pub lives_entering_f5: Option<u32>,
    pub died_before_f5: bool,
    pub final_floor: u32,
    pub cleared_f10: bool,
    pub total_fusions: usize,
    pub copies_bought_f1_f4: usize,
    pub max_chain_len_at_f5: usize,
    pub fused_at_f5: bool,
    pub triple_ready_at_f5: bool,
}

/// Aggregated opening & early copy-investment summary for one policy over N matched seeds.
#[derive(Clone, Debug)]
pub struct OpeningPolicySummary {
    pub policy: OpeningPolicy,
    pub runs: usize,
    pub median_seen_triple: f64,
    pub median_acquired_triple: f64,
    pub median_possible_fusion: f64,
    pub median_chosen_fusion: f64,
    pub mean_acquired_triple: f64,
    pub mean_possible_fusion: f64,
    pub mean_chosen_fusion: f64,
    pub seen_triple_by_f4_pct: f64,
    pub acquired_triple_by_f4_pct: f64,
    pub acquired_triple_by_f5_pct: f64,
    pub possible_fusion_by_f4_pct: f64,
    pub possible_fusion_by_f5_pct: f64,
    pub chosen_fusion_by_f4_pct: f64,
    pub chosen_fusion_by_f5_pct: f64,
    pub chosen_fusion_by_f7_pct: f64,
    pub floor_win_rates: [f64; 10],
    pub f1_f4_win_rate: f64,
    pub f5_f10_win_rate: f64,
    pub mean_lives_at_f5: f64,
    pub died_before_f5_pct: f64,
    pub reached_f5_pct: f64,
    pub reached_f10_pct: f64,
    pub cleared_f10_pct: f64,
    pub mean_copies_bought_f1_f4: f64,
    pub mean_fusions_per_run: f64,
    pub visible_build_path_f5_pct: f64,
}

/// Pairwise head-to-head comparison between two opening policies across matched seeds.
#[derive(Clone, Debug)]
pub struct PolicyHeadToHead {
    pub left: OpeningPolicy,
    pub right: OpeningPolicy,
    /// Win+0.5*Draw % of `left` vs `right` on floors 1..=4 (early game).
    pub early_score_pct: f64,
    /// Win+0.5*Draw % of `left` vs `right` on floors 5..=10 (mid/late game).
    pub late_score_pct: f64,
    /// Per-floor score % of `left` vs `right` for floors 1..=10.
    pub per_floor_score_pct: [f64; 10],
}

/// Outcome of one simulated bot run against a tower snapshot.
struct ChainRunTrace {
    strategy: ChainStrategy,
    bot_name: String,
    submissions: Vec<(u32, Vec<ChainUnit>)>,
    claimed_bosses: Vec<(u32, Vec<ChainUnit>)>,
    final_floor: u32,
    cleared_f10: bool,
    wins: usize,
    fights: usize,
    fusions: usize,
    stalls: usize,
    lives_at_f5: Option<u32>,
    first_triple_floor: Option<u32>,
    first_possible_fusion_floor: Option<u32>,
    first_chosen_fusion_floor: Option<u32>,
    triple_or_fused_by_f5: bool,
    final_team: Vec<ChainUnit>,
    hero_fights: Vec<(String, bool)>,
}

/// Build a legal `height`-floor Ability Chains Tower strictly from real bot-played [`ChainRun`]s
/// across all eight [`ChainStrategy`] archetypes using `roster` and `cfg.economy`.
pub fn seed_chains_tower(
    roster: &ChainRoster,
    cfg: &ChainSeedConfig,
) -> (ChainTowerSeed, ChainSeedReport) {
    let height = cfg.height.max(FLOOR_BOSS_MIN);
    let mut floor_challengers: Vec<Vec<ChainSeedEntry>> = vec![Vec::new(); height as usize];
    let mut floor_bosses: Vec<Option<ChainSeedEntry>> = vec![None; height as usize];

    let mut by_strategy: BTreeMap<ChainStrategy, ChainStrategyStats> = ChainStrategy::ALL
        .iter()
        .copied()
        .map(|s| (s, ChainStrategyStats::default()))
        .collect();
    let mut total_fights = 0usize;
    let mut total_stalls = 0usize;
    let mut runs_completed = 0usize;
    let mut ability_in_f10_winners: BTreeMap<AbilityColor, usize> = BTreeMap::new();
    let mut ability_in_f8_plus: BTreeMap<AbilityColor, usize> = BTreeMap::new();
    let mut hero_win_counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut winning_chains: BTreeMap<String, usize> = BTreeMap::new();
    let mut f10_winner_runs = 0usize;
    let mut f8_plus_runs = 0usize;

    while runs_completed < cfg.max_runs {
        let all_covered = floor_challengers.iter().enumerate().all(|(i, c)| {
            !c.is_empty() && (((i + 1) as u32) < FLOOR_BOSS_MIN || floor_bosses[i].is_some())
        });
        if runs_completed >= cfg.min_runs && all_covered {
            break;
        }
        let remaining = cfg.max_runs - runs_completed;
        let batch = if runs_completed < 16 {
            cfg.wave_size.min(4).min(remaining)
        } else {
            cfg.wave_size.min(remaining)
        };

        let jobs: Vec<(usize, ChainStrategy, u64)> = (0..batch)
            .map(|k| {
                let run_id = runs_completed + k;
                let strat = ChainStrategy::ALL[run_id % ChainStrategy::ALL.len()];
                let run_seed = cfg
                    .seed
                    .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add((run_id as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9))
                    .max(1);
                (run_id, strat, run_seed)
            })
            .collect();

        let snap_challengers = floor_challengers.clone();
        let snap_bosses = floor_bosses.clone();
        let traces = run_chain_wave_parallel(
            roster,
            &snap_challengers,
            &snap_bosses,
            &jobs,
            cfg.economy,
            height,
            cfg.rollout_samples,
            cfg.threads.max(1),
        );

        for trace in traces {
            runs_completed += 1;
            total_fights += trace.fights;
            total_stalls += trace.stalls;

            let st = by_strategy.get_mut(&trace.strategy).unwrap();
            st.runs += 1;
            st.floor_sum += trace.final_floor as usize;
            st.max_floor = st.max_floor.max(trace.final_floor);
            if trace.final_floor >= 5 {
                st.reached_f5 += 1;
            }
            if trace.final_floor >= 8 {
                st.reached_f8 += 1;
            }
            if trace.final_floor >= height {
                st.reached_f10 += 1;
            }
            if trace.cleared_f10 {
                st.cleared_f10 += 1;
            }
            st.total_wins += trace.wins;
            st.total_fights += trace.fights;
            st.fusions_made += trace.fusions;
            st.stalls += trace.stalls;
            if let Some(l) = trace.lives_at_f5 {
                st.lives_at_f5_sum += l as usize;
                st.lives_at_f5_count += 1;
            }
            if let Some(f) = trace.first_triple_floor {
                st.first_triple_floor_sum += f as usize;
                st.first_triple_count += 1;
            }
            if let Some(f) = trace.first_possible_fusion_floor {
                st.first_possible_fusion_floor_sum += f as usize;
                st.first_possible_fusion_count += 1;
            }
            if let Some(f) = trace.first_chosen_fusion_floor {
                st.first_chosen_fusion_floor_sum += f as usize;
                st.first_chosen_fusion_count += 1;
                if f <= 4 {
                    st.fused_by_f4 += 1;
                }
                if f <= 5 {
                    st.fused_by_f5 += 1;
                }
            }
            if trace.triple_or_fused_by_f5 {
                st.triple_or_fused_by_f5 += 1;
            }

            for (hero_name, won) in trace.hero_fights {
                let entry = hero_win_counts.entry(hero_name).or_insert((0, 0));
                if won {
                    entry.0 += 1;
                }
                entry.1 += 1;
            }

            if trace.final_floor >= 8 {
                f8_plus_runs += 1;
                let mut seen_colors = BTreeSet::new();
                for u in &trace.final_team {
                    for l in &u.chain {
                        seen_colors.insert(l.ability);
                    }
                }
                for c in seen_colors {
                    *ability_in_f8_plus.entry(c).or_insert(0) += 1;
                }
            }
            if trace.cleared_f10 {
                f10_winner_runs += 1;
                let mut seen_colors = BTreeSet::new();
                for u in &trace.final_team {
                    for l in &u.chain {
                        seen_colors.insert(l.ability);
                    }
                    if u.chain.len() >= 2 {
                        let sig = u
                            .chain
                            .iter()
                            .map(|l| l.ability.short_tag())
                            .collect::<Vec<_>>()
                            .join("->");
                        *winning_chains.entry(sig).or_insert(0) += 1;
                    }
                }
                for c in seen_colors {
                    *ability_in_f10_winners.entry(c).or_insert(0) += 1;
                }
            }

            for (floor, team) in trace.submissions {
                let idx = (floor - 1) as usize;
                if idx < floor_challengers.len() {
                    floor_challengers[idx].push(ChainSeedEntry {
                        bot_name: trace.bot_name.clone(),
                        team,
                    });
                }
            }
            for (floor, team) in trace.claimed_bosses {
                let idx = (floor - 1) as usize;
                if floor >= FLOOR_BOSS_MIN && idx < floor_bosses.len() {
                    let claim = match floor_bosses[idx] {
                        None => true,
                        Some(ref incumbent) => {
                            let s = (runs_completed as u32)
                                .wrapping_mul(2654435761)
                                .wrapping_add(floor * 97);
                            // Require winning a best-of-3 (both seat orders) so strong, consistent
                            // legal teams hold floor bosses rather than lucky 1-seed flips.
                            let r1 = simulate_chains(&[team.clone(), incumbent.team.clone()], s)
                                .outcome
                                == ResultKind::Win;
                            let r2 = simulate_chains(
                                &[incumbent.team.clone(), team.clone()],
                                s.wrapping_add(1),
                            )
                            .outcome
                                == ResultKind::Loss;
                            let r3 = simulate_chains(
                                &[team.clone(), incumbent.team.clone()],
                                s.wrapping_add(2),
                            )
                            .outcome
                                == ResultKind::Win;
                            (r1 as u8 + r2 as u8 + r3 as u8) >= 2
                        }
                    };
                    if claim {
                        floor_bosses[idx] = Some(ChainSeedEntry {
                            bot_name: trace.bot_name.clone(),
                            team,
                        });
                    }
                }
            }
        }
    }

    // Trim & diversify each floor's challenger pool while keeping the strongest late-season meta.
    let mut floors = Vec::with_capacity(height as usize);
    for idx in 0..(height as usize) {
        let floor_num = (idx + 1) as u32;
        let trimmed = trim_chain_floor_pool(
            &floor_challengers[idx],
            cfg.max_challengers_per_floor,
            cfg.seed.wrapping_add(floor_num as u64 * 7919),
        );
        let boss = if floor_num < FLOOR_BOSS_MIN {
            None
        } else {
            floor_bosses[idx].take().or_else(|| trimmed.first().cloned())
        };
        floors.push(ChainSeedFloor {
            floor: floor_num,
            boss,
            challengers: trimmed,
        });
    }

    let built = ChainTowerSeed {
        version: ChainTowerSeed::CURRENT_VERSION,
        source: format!(
            "legal-chains-bots:{}:{height}f:runs={}:seed={}",
            roster.kind, runs_completed, cfg.seed
        ),
        floors,
    };
    built
        .validate()
        .expect("generated legal ChainTowerSeed must be valid");

    let mut ability_in_bosses: BTreeMap<AbilityColor, usize> = BTreeMap::new();
    let mut ability_in_tower_pool: BTreeMap<AbilityColor, usize> = BTreeMap::new();
    let mut hero_appearances: BTreeMap<String, usize> = BTreeMap::new();
    let mut floor_pool_counts = Vec::with_capacity(height as usize);

    for fl in &built.floors {
        floor_pool_counts.push((fl.floor, fl.challengers.len()));
        if let Some(ref boss) = fl.boss {
            let mut seen = BTreeSet::new();
            for u in &boss.team {
                for l in &u.chain {
                    seen.insert(l.ability);
                }
                for b in &u.bases {
                    *hero_appearances.entry(b.clone()).or_insert(0) += 1;
                }
            }
            for c in seen {
                *ability_in_bosses.entry(c).or_insert(0) += 1;
            }
        }
        for entry in &fl.challengers {
            let mut seen = BTreeSet::new();
            for u in &entry.team {
                for l in &u.chain {
                    seen.insert(l.ability);
                }
                for b in &u.bases {
                    *hero_appearances.entry(b.clone()).or_insert(0) += 1;
                }
            }
            for c in seen {
                *ability_in_tower_pool.entry(c).or_insert(0) += 1;
            }
        }
    }

    let report = ChainSeedReport {
        runs_completed,
        height,
        total_fights,
        total_stalls,
        by_strategy,
        ability_in_f10_winners,
        ability_in_f8_plus,
        ability_in_bosses,
        ability_in_tower_pool,
        hero_appearances,
        hero_win_counts,
        winning_chains,
        floor_pool_counts,
        f10_winner_runs,
        f8_plus_runs,
    };
    (built, report)
}

#[allow(clippy::too_many_arguments)]
fn run_chain_wave_parallel(
    roster: &ChainRoster,
    floor_challengers: &[Vec<ChainSeedEntry>],
    floor_bosses: &[Option<ChainSeedEntry>],
    jobs: &[(usize, ChainStrategy, u64)],
    economy: ChainEconomy,
    height: u32,
    rollout_samples: usize,
    threads: usize,
) -> Vec<ChainRunTrace> {
    if threads <= 1 || jobs.len() <= 1 {
        return jobs
            .iter()
            .map(|&(_, strat, seed)| {
                play_single_chain_run(
                    roster,
                    floor_challengers,
                    floor_bosses,
                    strat,
                    seed,
                    economy,
                    height,
                    rollout_samples,
                )
            })
            .collect();
    }
    let workers = threads.min(jobs.len());
    let chunk_size = jobs.len().div_ceil(workers);
    let mut out: Vec<Option<ChainRunTrace>> = (0..jobs.len()).map(|_| None).collect();
    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(workers);
        for (chunk_idx, chunk) in jobs.chunks(chunk_size).enumerate() {
            let start = chunk_idx * chunk_size;
            handles.push(s.spawn(move || {
                let res: Vec<ChainRunTrace> = chunk
                    .iter()
                    .map(|&(_, strat, seed)| {
                        play_single_chain_run(
                            roster,
                            floor_challengers,
                            floor_bosses,
                            strat,
                            seed,
                            economy,
                            height,
                            rollout_samples,
                        )
                    })
                    .collect();
                (start, res)
            }));
        }
        for h in handles {
            let (start, res) = h.join().expect("chain bot worker panicked");
            for (k, tr) in res.into_iter().enumerate() {
                out[start + k] = Some(tr);
            }
        }
    });
    out.into_iter().map(Option::unwrap).collect()
}

#[allow(clippy::too_many_arguments)]
fn play_single_chain_run(
    roster: &ChainRoster,
    floor_challengers: &[Vec<ChainSeedEntry>],
    floor_bosses: &[Option<ChainSeedEntry>],
    strategy: ChainStrategy,
    run_seed: u64,
    economy: ChainEconomy,
    height: u32,
    rollout_samples: usize,
) -> ChainRunTrace {
    let mut run = ChainRun::new(run_seed, economy, roster);
    let mut bot_rng = Rng::derive(run_seed, 0xB07, strategy as u64 + 1);
    let mut submissions = Vec::new();
    let mut claimed_bosses = Vec::new();
    let mut wins = 0usize;
    let mut fights = 0usize;
    let mut fusions = 0usize;
    let mut stalls = 0usize;
    let mut final_floor = 1u32;
    let mut cleared_f10 = false;
    let mut lives_at_f5 = None;
    let mut first_triple_floor = None;
    let mut first_possible_fusion_floor = None;
    let mut first_chosen_fusion_floor = None;
    let mut triple_or_fused_by_f5 = false;
    let mut final_team = Vec::new();
    let mut hero_fights = Vec::new();

    while !run.over() && run.shop.floor <= height {
        let floor = run.shop.floor;
        final_floor = floor;
        if floor == 5 && lives_at_f5.is_none() {
            lives_at_f5 = Some(run.lives);
        }

        let f_idx = (floor - 1) as usize;
        let opp_pool: Vec<Vec<ChainUnit>> = floor_challengers
            .get(f_idx)
            .map(|list| list.iter().map(|e| e.team.clone()).collect())
            .unwrap_or_default();

        let step = play_chain_shop_turn(
            &mut run.shop,
            roster,
            &opp_pool,
            BotBrain::Strategy(strategy),
            &mut bot_rng,
            rollout_samples,
        );
        fusions += step.fusions_committed;
        if first_triple_floor.is_none() && step.had_triple_ready {
            first_triple_floor = Some(floor);
        }
        if first_possible_fusion_floor.is_none() && step.had_possible_fusion {
            first_possible_fusion_floor = Some(floor);
        }
        if first_chosen_fusion_floor.is_none() && step.fusions_committed > 0 {
            first_chosen_fusion_floor = Some(floor);
        }
        if floor <= 5 && (step.had_triple_ready || step.fusions_committed > 0 || run.shop.team.iter().any(|u| u.is_fused())) {
            triple_or_fused_by_f5 = true;
        }

        if run.shop.team.is_empty() {
            break;
        }
        let lineup = active_lineup(&run.shop.team);
        final_team = lineup.clone();

        let fight_kind = if floor == height {
            ChainFight::Champion
        } else {
            ChainFight::Climb
        };
        let opponent = match fight_kind {
            ChainFight::Champion => floor_bosses
                .get(f_idx)
                .and_then(|b| b.as_ref().map(|e| e.team.clone()))
                .or_else(|| opp_pool.first().cloned())
                .unwrap_or_else(|| lineup.clone()),
            _ => {
                if !opp_pool.is_empty() {
                    let pick = bot_rng.gen_range(opp_pool.len());
                    opp_pool[pick].clone()
                } else {
                    lineup.clone()
                }
            }
        };

        let (left_team, battle_seed) = run
            .begin_online_fight(fight_kind)
            .expect("legal bot run submits fight");
        let log = simulate_chains(&[left_team.clone(), opponent], battle_seed);
        fights += 1;
        let won = log.outcome == ResultKind::Win;
        if won {
            wins += 1;
        }
        if log.rounds.last().is_some_and(|r| r.stalled) {
            stalls += 1;
        }
        let mut seen_bases = BTreeSet::new();
        for u in &left_team {
            for b in &u.bases {
                seen_bases.insert(b.clone());
            }
        }
        for b in seen_bases {
            hero_fights.push((b, won));
        }

        submissions.push((floor, left_team.clone()));
        if floor >= FLOOR_BOSS_MIN && (won || floor_bosses.get(f_idx).is_none_or(Option::is_none)) {
            claimed_bosses.push((floor, left_team));
        }
        if floor == height && won {
            cleared_f10 = true;
        }
        run.settle_online(log.outcome, roster);
    }

    ChainRunTrace {
        strategy,
        bot_name: strategy.bot_name().to_owned(),
        submissions,
        claimed_bosses,
        final_floor,
        cleared_f10,
        wins,
        fights,
        fusions,
        stalls,
        lives_at_f5,
        first_triple_floor,
        first_possible_fusion_floor,
        first_chosen_fusion_floor,
        triple_or_fused_by_f5,
        final_team,
        hero_fights,
    }
}

/// Evaluate all four [`OpeningPolicy`] policies over `num_seeds` matched random openings
/// against a real legal `tower` (plus direct pairwise head-to-head on every floor 1..=10).
pub fn analyze_openings(
    roster: &ChainRoster,
    economy: ChainEconomy,
    tower: &ChainTowerSeed,
    num_seeds: usize,
    seed_offset: u64,
    threads: usize,
) -> (Vec<OpeningPolicySummary>, Vec<PolicyHeadToHead>) {
    let height = tower.floors.len() as u32;
    let floor_opps: Vec<Vec<Vec<ChainUnit>>> = tower
        .floors
        .iter()
        .map(|fl| {
            let mut v: Vec<Vec<ChainUnit>> = fl.challengers.iter().map(|e| e.team.clone()).collect();
            if let Some(ref b) = fl.boss {
                v.push(b.team.clone());
            }
            v
        })
        .collect();
    let floor_bosses: Vec<Option<Vec<ChainUnit>>> = tower
        .floors
        .iter()
        .map(|fl| fl.boss.as_ref().map(|b| b.team.clone()))
        .collect();

    let jobs: Vec<(OpeningPolicy, u64)> = OpeningPolicy::ALL
        .iter()
        .flat_map(|&p| (0..num_seeds).map(move |k| (p, seed_offset + k as u64 + 1)))
        .collect();

    let workers = threads.max(1).min(jobs.len().max(1));
    let chunk_size = jobs.len().div_ceil(workers);
    let mut records: Vec<Option<OpeningRunRecord>> = (0..jobs.len()).map(|_| None).collect();

    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(workers);
        for (chunk_idx, chunk) in jobs.chunks(chunk_size).enumerate() {
            let start = chunk_idx * chunk_size;
            let floor_opps_ref = &floor_opps;
            let floor_bosses_ref = &floor_bosses;
            handles.push(s.spawn(move || {
                let res: Vec<OpeningRunRecord> = chunk
                    .iter()
                    .map(|&(policy, run_seed)| {
                        run_opening_policy_run(
                            roster,
                            economy,
                            floor_opps_ref,
                            floor_bosses_ref,
                            height,
                            policy,
                            run_seed,
                        )
                    })
                    .collect();
                (start, res)
            }));
        }
        for h in handles {
            let (start, res) = h.join().expect("opening analysis worker panicked");
            for (k, r) in res.into_iter().enumerate() {
                records[start + k] = Some(r);
            }
        }
    });

    let records: Vec<OpeningRunRecord> = records.into_iter().map(Option::unwrap).collect();
    let mut by_policy: BTreeMap<OpeningPolicy, Vec<&OpeningRunRecord>> = BTreeMap::new();
    for r in &records {
        by_policy.entry(r.policy).or_default().push(r);
    }

    let summaries: Vec<OpeningPolicySummary> = OpeningPolicy::ALL
        .iter()
        .map(|&p| summarize_opening_policy(p, &by_policy[&p]))
        .collect();

    // Direct matched-seed head-to-head between TempoWide vs CopyInvestor, TempoWide vs GreedyTriple,
    // and TempoWide vs CombatEV on every floor 1..=10!
    let pairs = [
        (OpeningPolicy::CopyInvestor, OpeningPolicy::TempoWide),
        (OpeningPolicy::GreedyTriple, OpeningPolicy::TempoWide),
        (OpeningPolicy::CombatEv, OpeningPolicy::TempoWide),
        (OpeningPolicy::CombatEv, OpeningPolicy::CopyInvestor),
    ];
    let mut h2h = Vec::with_capacity(pairs.len());
    for (left, right) in pairs {
        h2h.push(compute_head_to_head(
            left,
            &by_policy[&left],
            right,
            &by_policy[&right],
        ));
    }

    (summaries, h2h)
}

fn run_opening_policy_run(
    roster: &ChainRoster,
    economy: ChainEconomy,
    floor_opps: &[Vec<Vec<ChainUnit>>],
    floor_bosses: &[Option<Vec<ChainUnit>>],
    height: u32,
    policy: OpeningPolicy,
    run_seed: u64,
) -> OpeningRunRecord {
    let mut run = ChainRun::new(run_seed, economy, roster);
    let mut bot_rng = Rng::derive(run_seed, 0x09E4, policy as u64 + 1);
    let mut seen_color_counts: [usize; 10] = [0; 10];
    let mut first_seen_triple_floor = None;
    let mut first_acquired_triple_floor = None;
    let mut first_possible_fusion_floor = None;
    let mut first_chosen_fusion_floor = None;
    let mut floor_wins = Vec::new();
    let mut floor_teams = Vec::new();
    let mut lives_entering_f5 = None;
    let mut total_fusions = 0usize;
    let mut copies_bought_f1_f4 = 0usize;
    let mut max_chain_len_at_f5 = 0usize;
    let mut fused_at_f5 = false;
    let mut triple_ready_at_f5 = false;
    let mut final_floor = 1u32;
    let mut cleared_f10 = false;

    // For head-to-head continuity even after elimination, we track live survival separately,
    // while continuing shop drafts for floors 1..=10 only for teams while alive (real run rules!).
    while !run.over() && run.shop.floor <= height {
        let floor = run.shop.floor;
        final_floor = floor;
        if floor == 5 && lives_entering_f5.is_none() {
            lives_entering_f5 = Some(run.lives);
        }

        // Count colors visible in the initial floor offers (non-frozen newly rolled slots).
        for offer in run.shop.offers.iter().flatten() {
            if !offer.frozen {
                seen_color_counts[color_idx(offer.hero.ability)] += 1;
            }
        }
        if first_seen_triple_floor.is_none() && seen_color_counts.iter().any(|&c| c >= 3) {
            first_seen_triple_floor = Some(floor);
        }

        let f_idx = (floor - 1) as usize;
        let opp_pool = floor_opps.get(f_idx).map(Vec::as_slice).unwrap_or(&[]);

        let step = play_chain_shop_turn(
            &mut run.shop,
            roster,
            opp_pool,
            BotBrain::Opening(policy),
            &mut bot_rng,
            3,
        );
        // Also count any colors seen from rerolls during the turn.
        for c in step.extra_seen_colors {
            seen_color_counts[color_idx(c)] += 1;
        }
        if first_seen_triple_floor.is_none() && seen_color_counts.iter().any(|&c| c >= 3) {
            first_seen_triple_floor = Some(floor);
        }

        total_fusions += step.fusions_committed;
        if floor <= 4 {
            copies_bought_f1_f4 += step.stacks_bought;
        }
        if first_acquired_triple_floor.is_none() && step.had_triple_ready {
            first_acquired_triple_floor = Some(floor);
        }
        if first_possible_fusion_floor.is_none() && step.had_possible_fusion {
            first_possible_fusion_floor = Some(floor);
        }
        if first_chosen_fusion_floor.is_none() && step.fusions_committed > 0 {
            first_chosen_fusion_floor = Some(floor);
        }
        if floor == 5 {
            max_chain_len_at_f5 = run
                .shop
                .team
                .iter()
                .map(|u| u.chain.len())
                .max()
                .unwrap_or(0);
            fused_at_f5 = max_chain_len_at_f5 >= 2;
            triple_ready_at_f5 = run.shop.team.iter().any(|u| u.triple_ready);
        }

        if run.shop.team.is_empty() {
            break;
        }
        let lineup = active_lineup(&run.shop.team);
        floor_teams.push((floor, lineup.clone()));

        let fight_kind = if floor == height {
            ChainFight::Champion
        } else {
            ChainFight::Climb
        };
        let opponent = match fight_kind {
            ChainFight::Champion => floor_bosses
                .get(f_idx)
                .and_then(|b| b.clone())
                .or_else(|| opp_pool.first().cloned())
                .unwrap_or_else(|| lineup.clone()),
            _ => {
                if !opp_pool.is_empty() {
                    // Deterministic opponent index per (run_seed, floor) so all policies face the
                    // EXACT SAME opponent on each floor of a matched seed!
                    let mut opp_rng = Rng::derive(run_seed, floor as u64, 0x5EED);
                    opp_pool[opp_rng.gen_range(opp_pool.len())].clone()
                } else {
                    lineup.clone()
                }
            }
        };

        let (left_team, battle_seed) = run
            .begin_online_fight(fight_kind)
            .expect("legal opening run submits fight");
        let log = simulate_chains(&[left_team, opponent], battle_seed);
        let won = log.outcome == ResultKind::Win;
        floor_wins.push((floor, won));
        if floor == height && won {
            cleared_f10 = true;
        }
        run.settle_online(log.outcome, roster);
    }

    OpeningRunRecord {
        seed: run_seed,
        policy,
        first_seen_triple_floor,
        first_acquired_triple_floor,
        first_possible_fusion_floor,
        first_chosen_fusion_floor,
        floor_wins,
        floor_teams,
        lives_entering_f5,
        died_before_f5: final_floor < 5,
        final_floor,
        cleared_f10,
        total_fusions,
        copies_bought_f1_f4,
        max_chain_len_at_f5,
        fused_at_f5,
        triple_ready_at_f5,
    }
}

fn median_floor_opt(vals: &[Option<u32>]) -> f64 {
    let mut nums: Vec<u32> = vals.iter().map(|v| v.unwrap_or(11)).collect();
    if nums.is_empty() {
        return 0.0;
    }
    nums.sort_unstable();
    let mid = nums.len() / 2;
    if nums.len().is_multiple_of(2) {
        (nums[mid - 1] + nums[mid]) as f64 / 2.0
    } else {
        nums[mid] as f64
    }
}

fn mean_floor_achieved(vals: &[Option<u32>]) -> f64 {
    let mut sum = 0usize;
    let mut cnt = 0usize;
    for v in vals.iter().flatten() {
        sum += *v as usize;
        cnt += 1;
    }
    if cnt == 0 {
        0.0
    } else {
        sum as f64 / cnt as f64
    }
}

fn summarize_opening_policy(
    policy: OpeningPolicy,
    runs: &[&OpeningRunRecord],
) -> OpeningPolicySummary {
    let n = runs.len().max(1) as f64;
    let seen: Vec<Option<u32>> = runs.iter().map(|r| r.first_seen_triple_floor).collect();
    let acq: Vec<Option<u32>> = runs.iter().map(|r| r.first_acquired_triple_floor).collect();
    let poss: Vec<Option<u32>> = runs.iter().map(|r| r.first_possible_fusion_floor).collect();
    let chosen: Vec<Option<u32>> = runs.iter().map(|r| r.first_chosen_fusion_floor).collect();

    let pct_le = |v: &[Option<u32>], lim: u32| -> f64 {
        v.iter().filter(|x| x.is_some_and(|f| f <= lim)).count() as f64 * 100.0 / n
    };

    let mut floor_w = [0usize; 10];
    let mut floor_n = [0usize; 10];
    for r in runs {
        for &(fl, won) in &r.floor_wins {
            if (1..=10).contains(&fl) {
                let i = (fl - 1) as usize;
                floor_n[i] += 1;
                if won {
                    floor_w[i] += 1;
                }
            }
        }
    }
    let mut floor_win_rates = [0.0; 10];
    for i in 0..10 {
        floor_win_rates[i] = if floor_n[i] > 0 {
            floor_w[i] as f64 * 100.0 / floor_n[i] as f64
        } else {
            0.0
        };
    }
    let e_w: usize = floor_w[0..4].iter().sum();
    let e_n: usize = floor_n[0..4].iter().sum();
    let l_w: usize = floor_w[4..10].iter().sum();
    let l_n: usize = floor_n[4..10].iter().sum();

    let lives_vals: Vec<u32> = runs.iter().filter_map(|r| r.lives_entering_f5).collect();
    let mean_lives_at_f5 = if lives_vals.is_empty() {
        0.0
    } else {
        lives_vals.iter().map(|&l| l as f64).sum::<f64>() / lives_vals.len() as f64
    };

    let visible_build_path_f5_pct = runs
        .iter()
        .filter(|r| {
            r.first_chosen_fusion_floor.is_some_and(|f| f <= 5)
                || r.first_possible_fusion_floor.is_some_and(|f| f <= 5)
                || r.fused_at_f5
                || r.triple_ready_at_f5
        })
        .count() as f64
        * 100.0
        / n;

    OpeningPolicySummary {
        policy,
        runs: runs.len(),
        median_seen_triple: median_floor_opt(&seen),
        median_acquired_triple: median_floor_opt(&acq),
        median_possible_fusion: median_floor_opt(&poss),
        median_chosen_fusion: median_floor_opt(&chosen),
        mean_acquired_triple: mean_floor_achieved(&acq),
        mean_possible_fusion: mean_floor_achieved(&poss),
        mean_chosen_fusion: mean_floor_achieved(&chosen),
        seen_triple_by_f4_pct: pct_le(&seen, 4),
        acquired_triple_by_f4_pct: pct_le(&acq, 4),
        acquired_triple_by_f5_pct: pct_le(&acq, 5),
        possible_fusion_by_f4_pct: pct_le(&poss, 4),
        possible_fusion_by_f5_pct: pct_le(&poss, 5),
        chosen_fusion_by_f4_pct: pct_le(&chosen, 4),
        chosen_fusion_by_f5_pct: pct_le(&chosen, 5),
        chosen_fusion_by_f7_pct: pct_le(&chosen, 7),
        floor_win_rates,
        f1_f4_win_rate: if e_n > 0 {
            e_w as f64 * 100.0 / e_n as f64
        } else {
            0.0
        },
        f5_f10_win_rate: if l_n > 0 {
            l_w as f64 * 100.0 / l_n as f64
        } else {
            0.0
        },
        mean_lives_at_f5,
        died_before_f5_pct: runs.iter().filter(|r| r.died_before_f5).count() as f64 * 100.0 / n,
        reached_f5_pct: runs.iter().filter(|r| r.final_floor >= 5).count() as f64 * 100.0 / n,
        reached_f10_pct: runs.iter().filter(|r| r.final_floor >= 10).count() as f64 * 100.0 / n,
        cleared_f10_pct: runs.iter().filter(|r| r.cleared_f10).count() as f64 * 100.0 / n,
        mean_copies_bought_f1_f4: runs
            .iter()
            .map(|r| r.copies_bought_f1_f4 as f64)
            .sum::<f64>()
            / n,
        mean_fusions_per_run: runs.iter().map(|r| r.total_fusions as f64).sum::<f64>() / n,
        visible_build_path_f5_pct,
    }
}

fn compute_head_to_head(
    left: OpeningPolicy,
    left_runs: &[&OpeningRunRecord],
    right: OpeningPolicy,
    right_runs: &[&OpeningRunRecord],
) -> PolicyHeadToHead {
    let mut right_by_seed: BTreeMap<u64, &OpeningRunRecord> = BTreeMap::new();
    for &r in right_runs {
        right_by_seed.insert(r.seed, r);
    }
    let mut floor_pts = [0.0f64; 10];
    let mut floor_cnt = [0usize; 10];
    for &lr in left_runs {
        let Some(&rr) = right_by_seed.get(&lr.seed) else {
            continue;
        };
        for fl in 1..=10u32 {
            let lt = lr.floor_teams.iter().find(|(f, _)| *f == fl).map(|(_, t)| t);
            let rt = rr.floor_teams.iter().find(|(f, _)| *f == fl).map(|(_, t)| t);
            let (Some(lt), Some(rt)) = (lt, rt) else {
                continue;
            };
            let seed = (lr.seed as u32)
                .wrapping_mul(1664525)
                .wrapping_add(fl.wrapping_mul(1013904223));
            let out1 = simulate_chains(&[lt.clone(), rt.clone()], seed).outcome;
            let out2 = simulate_chains(&[rt.clone(), lt.clone()], seed.wrapping_add(1)).outcome;
            let pts1 = match out1 {
                ResultKind::Win => 1.0,
                ResultKind::Draw | ResultKind::Stalled => 0.5,
                ResultKind::Loss => 0.0,
            };
            let pts2 = match out2 {
                ResultKind::Loss => 1.0,
                ResultKind::Draw | ResultKind::Stalled => 0.5,
                ResultKind::Win => 0.0,
            };
            let i = (fl - 1) as usize;
            floor_pts[i] += (pts1 + pts2) * 0.5;
            floor_cnt[i] += 1;
        }
    }
    let mut per_floor_score_pct = [0.0; 10];
    for i in 0..10 {
        per_floor_score_pct[i] = if floor_cnt[i] > 0 {
            floor_pts[i] * 100.0 / floor_cnt[i] as f64
        } else {
            50.0
        };
    }
    let e_p: f64 = floor_pts[0..4].iter().sum();
    let e_c: usize = floor_cnt[0..4].iter().sum();
    let l_p: f64 = floor_pts[4..10].iter().sum();
    let l_c: usize = floor_cnt[4..10].iter().sum();

    PolicyHeadToHead {
        left,
        right,
        early_score_pct: if e_c > 0 { e_p * 100.0 / e_c as f64 } else { 50.0 },
        late_score_pct: if l_c > 0 { l_p * 100.0 / l_c as f64 } else { 50.0 },
        per_floor_score_pct,
    }
}

// ---------------------------------------------------------------------------
// Shop decision engine (shared by Tower-seeding strategies & opening policies)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum BotBrain {
    Strategy(ChainStrategy),
    Opening(OpeningPolicy),
}

struct ShopTurnSummary {
    had_triple_ready: bool,
    had_possible_fusion: bool,
    fusions_committed: usize,
    stacks_bought: usize,
    extra_seen_colors: Vec<AbilityColor>,
}

fn has_possible_fusion(shop: &ChainShop) -> bool {
    shop.team
        .iter()
        .enumerate()
        .any(|(i, _)| !shop.fusion_partners(i).is_empty())
}

fn has_triple_ready(shop: &ChainShop) -> bool {
    shop.team.iter().any(|u| u.triple_ready)
}

/// Play one legal shop phase for a bot using live combat rollouts + structural chain evaluation.
fn play_chain_shop_turn(
    shop: &mut ChainShop,
    roster: &ChainRoster,
    opp_pool: &[Vec<ChainUnit>],
    brain: BotBrain,
    rng: &mut Rng,
    rollout_samples: usize,
) -> ShopTurnSummary {
    let mut summary = ShopTurnSummary {
        had_triple_ready: has_triple_ready(shop),
        had_possible_fusion: has_possible_fusion(shop),
        fusions_committed: 0,
        stacks_bought: 0,
        extra_seen_colors: Vec::new(),
    };

    // Unfreeze stale offers at the start of the floor so we re-evaluate cleanly after spending.
    for i in 0..shop.offers.len() {
        if shop.offers[i].as_ref().is_some_and(|o| o.frozen) {
            let _ = shop.freeze(i);
        }
    }

    // Sample a small deterministic set of real opponents on this floor for combat rollouts.
    let sample_opps = sample_opponents(opp_pool, rng, rollout_samples);

    for _step in 0..24 {
        if has_triple_ready(shop) {
            summary.had_triple_ready = true;
        }
        if has_possible_fusion(shop) {
            summary.had_possible_fusion = true;
        }

        // 1. Check if we can and should commit a fusion right now.
        if let Some((left, right, choice)) =
            pick_best_fusion(shop, &sample_opps, brain, rng)
            && shop
                .apply_action(ChainShopAction::Fuse { left, right, choice }, roster)
                .is_ok()
        {
            summary.fusions_committed += 1;
            continue;
        }

        // 2. Check if an owned team single should stack onto another team unit (only when at capacity
        //    or when it immediately finishes a triple!).
        if let Some((from, to)) = pick_best_team_stack(shop, brain)
            && shop
                .apply_action(ChainShopAction::StackTeam { from, to }, roster)
                .is_ok()
        {
            if has_triple_ready(shop) {
                summary.had_triple_ready = true;
            }
            if has_possible_fusion(shop) {
                summary.had_possible_fusion = true;
            }
            continue;
        }

        // 3. Evaluate all legal Buy (recruit or stack) actions and pick the highest EV move.
        if let Some((offer, stack)) =
            pick_best_buy_or_stack(shop, roster, &sample_opps, brain, rng)
            && shop
                .apply_action(ChainShopAction::Buy { offer, stack }, roster)
                .is_ok()
        {
            if stack.is_some() {
                summary.stacks_bought += 1;
            }
            if has_triple_ready(shop) {
                summary.had_triple_ready = true;
            }
            if has_possible_fusion(shop) {
                summary.had_possible_fusion = true;
            }
            continue;
        }

        // 4. If team is full (5 units), consider selling the weakest unfused non-triple unit to
        //    buy a much stronger higher-tier unit or upgrade donor on offer.
        if shop.team.len() >= CAPACITY
            && let Some(sell_idx) = pick_upgrade_pivot_sell(shop, roster, brain)
            && shop
                .apply_action(ChainShopAction::Sell { unit: sell_idx }, roster)
                .is_ok()
        {
            continue;
        }

        // 5. Consider a paid reroll if we still have gold to buy/stack after paying reroll cost.
        if should_reroll(shop, roster, brain)
            && shop.apply_action(ChainShopAction::Reroll, roster).is_ok()
        {
            for o in shop.offers.iter().flatten() {
                summary.extra_seen_colors.push(o.hero.ability);
            }
            continue;
        }

        break;
    }

    // 6. Freeze high-value unaffordable offers (completes a triple, advances a pair, or XP/upgrade)
    //    for the next floor!
    freeze_best_offers(shop, brain);

    // 7. Optimize battle order (front-to-back) via heuristic + combat rollouts.
    optimize_team_order(shop, &sample_opps, rng);

    if has_triple_ready(shop) {
        summary.had_triple_ready = true;
    }
    if has_possible_fusion(shop) {
        summary.had_possible_fusion = true;
    }

    summary
}

fn sample_opponents(
    opp_pool: &[Vec<ChainUnit>],
    rng: &mut Rng,
    max_samples: usize,
) -> Vec<Vec<ChainUnit>> {
    if opp_pool.is_empty() || max_samples == 0 {
        return Vec::new();
    }
    if opp_pool.len() <= max_samples {
        return opp_pool.to_vec();
    }
    let mut picked = Vec::with_capacity(max_samples);
    let mut used = HashSet::with_capacity(max_samples);
    for _ in 0..(max_samples * 3) {
        if picked.len() >= max_samples {
            break;
        }
        let idx = rng.gen_range(opp_pool.len());
        if used.insert(idx) {
            picked.push(opp_pool[idx].clone());
        }
    }
    picked
}

/// Evaluate how well two chains connect under a chosen body/condition.
/// Penalizes broken/no-op orders (e.g. `BoneCannon -> Summon` on `Death->Self`, or hostile
/// links led on a friendly-target condition) and rewards real causal continuations.
fn chain_coherence_score(unit: &ChainUnit) -> f64 {
    let mut score = 0.0;
    let first = unit.chain[0].ability;
    let target = unit.condition.target;
    let trigger = unit.condition.trigger;

    // 1. First link vs condition target compatibility.
    let target_is_friendly = matches!(
        target,
        ConditionTarget::SelfUnit
            | ConditionTarget::FrontAlly
            | ConditionTarget::LastAlly
            | ConditionTarget::RandomAlly
            | ConditionTarget::FallenAlly
    ) || (matches!(trigger, ConditionTrigger::AllySummon)
        && matches!(
            target,
            ConditionTarget::SummonedUnit | ConditionTarget::Summoner
        ));
    let target_is_dead = matches!(
        trigger,
        ConditionTrigger::Death
    ) && matches!(target, ConditionTarget::SelfUnit)
        || matches!(target, ConditionTarget::FallenAlly | ConditionTarget::FallenEnemy);

    match first {
        AbilityColor::MagicMissile
        | AbilityColor::Ricochet
        | AbilityColor::Plague
        | AbilityColor::Betray
        | AbilityColor::Swap
        | AbilityColor::Feast => {
            if target_is_friendly {
                // Firing offensive abilities at your own ally is almost always harmful!
                score -= 22.0;
            } else {
                score += 4.5;
            }
            if matches!(target, ConditionTarget::FallenAlly | ConditionTarget::FallenEnemy) {
                score -= 18.0;
            }
        }
        AbilityColor::Shield => {
            if !target_is_friendly || target_is_dead {
                score -= 18.0;
            } else {
                score += 4.5;
            }
        }
        AbilityColor::Summon => {
            // Summon always spawns on owner's side regardless of target; great even on Death->Self!
            score += 4.5;
        }
        AbilityColor::BoneCannon => {
            // Needs a LIVING friendly carrier (SelfUnit when alive, or living FrontAlly/RandomAlly).
            if !target_is_friendly || target_is_dead {
                score -= 24.0;
            } else {
                score += 3.5 + f64::from(unit.health) * 0.6;
            }
        }
        AbilityColor::Rebirth => {
            if !target_is_friendly {
                score -= 20.0;
            } else {
                score += 4.0;
            }
        }
    }

    // 2. Link-to-link continuation quality (`chain[k] -> chain[k+1]`).
    for w in unit.chain.windows(2) {
        let prev = w[0].ability;
        let next = w[1].ability;
        let pair_bonus = match (prev, next) {
            // Direct hit -> impact payoffs (especially lethal Plague, Feast, Betray, Swap, Summon, MagicMissile)
            (AbilityColor::MagicMissile, AbilityColor::Plague) => 7.5,
            (AbilityColor::MagicMissile, AbilityColor::Ricochet) => 6.0,
            (AbilityColor::MagicMissile, AbilityColor::Feast) => 5.0,
            (AbilityColor::MagicMissile, AbilityColor::Betray) => 5.5,
            (AbilityColor::MagicMissile, AbilityColor::Swap) => 4.5,
            (AbilityColor::MagicMissile, AbilityColor::Summon) => 5.5,
            (AbilityColor::MagicMissile, AbilityColor::Shield) => 4.0,
            (AbilityColor::MagicMissile, AbilityColor::Rebirth) => 3.0,
            (AbilityColor::MagicMissile, AbilityColor::BoneCannon) => 2.5,

            // Ricochet multi-hit multipliers!
            (AbilityColor::Ricochet, AbilityColor::Plague) => 8.5,
            (AbilityColor::Ricochet, AbilityColor::MagicMissile) => 8.0,
            (AbilityColor::Ricochet, AbilityColor::Feast) => 6.5,
            (AbilityColor::Ricochet, AbilityColor::Summon) => 7.0,
            (AbilityColor::Ricochet, AbilityColor::Betray) => 6.0,
            (AbilityColor::Ricochet, AbilityColor::Swap) => 4.5,
            (AbilityColor::Ricochet, AbilityColor::Shield) => 5.0,
            (AbilityColor::Ricochet, AbilityColor::BoneCannon) => 3.5,
            (AbilityColor::Ricochet, AbilityColor::Rebirth) => 3.0,

            // Plague -> Skeleton strike continuations
            (AbilityColor::Plague, AbilityColor::MagicMissile) => 6.0,
            (AbilityColor::Plague, AbilityColor::Ricochet) => 6.5,
            (AbilityColor::Plague, AbilityColor::BoneCannon) => 7.0, // Skeleton has 4 HP -> 4 shards!
            (AbilityColor::Plague, AbilityColor::Feast) => 5.0,
            (AbilityColor::Plague, AbilityColor::Summon) => 5.5,
            (AbilityColor::Plague, AbilityColor::Shield) => 4.5,
            (AbilityColor::Plague, AbilityColor::Betray) => 5.0,
            (AbilityColor::Plague, AbilityColor::Swap) => 4.0,
            (AbilityColor::Plague, AbilityColor::Rebirth) => 4.5,

            // Shield -> absorption counter-chains
            (AbilityColor::Shield, AbilityColor::MagicMissile) => 6.5,
            (AbilityColor::Shield, AbilityColor::Plague) => 6.5,
            (AbilityColor::Shield, AbilityColor::Ricochet) => 7.0,
            (AbilityColor::Shield, AbilityColor::Feast) => 5.5,
            (AbilityColor::Shield, AbilityColor::Summon) => 5.5,
            (AbilityColor::Shield, AbilityColor::Betray) => 5.5,
            (AbilityColor::Shield, AbilityColor::Swap) => 4.0,
            (AbilityColor::Shield, AbilityColor::BoneCannon) => 5.0,
            (AbilityColor::Shield, AbilityColor::Rebirth) => 4.5,

            // Summon -> carrier continuations (Summon takes over as carrier!)
            (AbilityColor::Summon, AbilityColor::BoneCannon) => 8.0,
            (AbilityColor::Summon, AbilityColor::Shield) => 6.5,
            (AbilityColor::Summon, AbilityColor::Rebirth) => 6.0,
            (AbilityColor::Summon, AbilityColor::MagicMissile) => 5.0,
            (AbilityColor::Summon, AbilityColor::Plague) => 4.5,
            (AbilityColor::Summon, AbilityColor::Ricochet) => 5.0,
            (AbilityColor::Summon, AbilityColor::Feast) => 4.0,
            (AbilityColor::Summon, AbilityColor::Betray) => 3.5,
            (AbilityColor::Summon, AbilityColor::Swap) => 3.0,

            // BoneCannon -> sacrifice catch (Rebirth) or per-shard payoffs
            (AbilityColor::BoneCannon, AbilityColor::Rebirth) => 8.5,
            (AbilityColor::BoneCannon, AbilityColor::Plague) => 7.5,
            (AbilityColor::BoneCannon, AbilityColor::Summon) => 7.5,
            (AbilityColor::BoneCannon, AbilityColor::MagicMissile) => 7.0,
            (AbilityColor::BoneCannon, AbilityColor::Ricochet) => 7.0,
            (AbilityColor::BoneCannon, AbilityColor::Feast) => 5.5,
            (AbilityColor::BoneCannon, AbilityColor::Betray) => 5.0,
            (AbilityColor::BoneCannon, AbilityColor::Shield) => 3.0,
            (AbilityColor::BoneCannon, AbilityColor::Swap) => 4.0,

            // Rebirth -> returned carrier continuations
            (AbilityColor::Rebirth, AbilityColor::Summon) => 6.5,
            (AbilityColor::Rebirth, AbilityColor::BoneCannon) => 6.0,
            (AbilityColor::Rebirth, AbilityColor::Shield) => 6.0,
            (AbilityColor::Rebirth, AbilityColor::MagicMissile) => 5.5,
            (AbilityColor::Rebirth, AbilityColor::Plague) => 5.0,
            (AbilityColor::Rebirth, AbilityColor::Ricochet) => 5.5,
            (AbilityColor::Rebirth, AbilityColor::Feast) => 4.5,
            (AbilityColor::Rebirth, AbilityColor::Betray) => 4.5,
            (AbilityColor::Rebirth, AbilityColor::Swap) => 3.5,

            // Betray -> forced neighbor hit continuations
            (AbilityColor::Betray, AbilityColor::Plague) => 7.5,
            (AbilityColor::Betray, AbilityColor::MagicMissile) => 7.0,
            (AbilityColor::Betray, AbilityColor::Ricochet) => 7.0,
            (AbilityColor::Betray, AbilityColor::Feast) => 5.5,
            (AbilityColor::Betray, AbilityColor::Summon) => 6.0,
            (AbilityColor::Betray, AbilityColor::Swap) => 4.5,
            (AbilityColor::Betray, AbilityColor::Shield) => 4.0,
            (AbilityColor::Betray, AbilityColor::BoneCannon) => 3.5,
            (AbilityColor::Betray, AbilityColor::Rebirth) => 3.0,

            // Swap -> displaced enemy continuations
            (AbilityColor::Swap, AbilityColor::MagicMissile) => 6.0,
            (AbilityColor::Swap, AbilityColor::Plague) => 6.0,
            (AbilityColor::Swap, AbilityColor::Ricochet) => 6.0,
            (AbilityColor::Swap, AbilityColor::Feast) => 5.5,
            (AbilityColor::Swap, AbilityColor::Betray) => 6.0,
            (AbilityColor::Swap, AbilityColor::Summon) => 5.0,
            (AbilityColor::Swap, AbilityColor::Shield) => 4.0,
            (AbilityColor::Swap, AbilityColor::BoneCannon) => 3.0,
            (AbilityColor::Swap, AbilityColor::Rebirth) => 3.0,

            // Feast -> ally HP steal & takeover continuations
            (AbilityColor::Feast, AbilityColor::BoneCannon) => 7.5, // Beefed-up striker -> more shards!
            (AbilityColor::Feast, AbilityColor::MagicMissile) => 6.5,
            (AbilityColor::Feast, AbilityColor::Ricochet) => 6.5,
            (AbilityColor::Feast, AbilityColor::Plague) => 6.0,
            (AbilityColor::Feast, AbilityColor::Shield) => 6.0,
            (AbilityColor::Feast, AbilityColor::Summon) => 5.5,
            (AbilityColor::Feast, AbilityColor::Rebirth) => 5.0,
            (AbilityColor::Feast, AbilityColor::Betray) => 5.0,
            (AbilityColor::Feast, AbilityColor::Swap) => 4.0,

            _ => 0.0,
        };
        score += pair_bonus;
    }

    // 3. Body & trigger reliability bonus.
    score += f64::from(unit.power) * 0.9 + f64::from(unit.health) * 1.1;
    score += match trigger {
        ConditionTrigger::AfterStrike => {
            if unit.health >= 4 {
                3.0
            } else {
                0.5
            }
        }
        ConditionTrigger::AllyDeath | ConditionTrigger::EnemyDeath => 3.2,
        ConditionTrigger::Death => 2.5,
        ConditionTrigger::DamageReceived => {
            if unit.health >= 4 {
                3.0
            } else {
                1.0
            }
        }
        ConditionTrigger::AllySummon | ConditionTrigger::EnemySummon => 2.0,
        ConditionTrigger::DamageDealt => 2.5,
    };

    // 4. Ability level & fielded upgrade value.
    for l in &unit.chain {
        score += f64::from(l.level) * 1.8;
    }
    score += unit.upgrades.len() as f64 * 4.5;

    score
}

fn strategy_color_bonus(brain: BotBrain, color: AbilityColor) -> f64 {
    match brain {
        BotBrain::Strategy(s) => {
            let favored = s.favored_colors();
            if let Some(pos) = favored.iter().position(|&c| c == color) {
                match pos {
                    0 => 4.5,
                    1 => 3.2,
                    2 => 2.2,
                    _ => 1.5,
                }
            } else {
                0.0
            }
        }
        BotBrain::Opening(_) => 0.0,
    }
}

fn heuristic_team_order(team: &mut [ChainUnit]) {
    team.sort_by(|a, b| {
        let rank = |u: &ChainUnit| -> i32 {
            match u.condition.trigger {
                // Front-line fighters & contact triggers belong up front
                ConditionTrigger::AfterStrike => {
                    10 - i32::from(u.health) * 2 - i32::from(u.power)
                }
                ConditionTrigger::DamageReceived => 15 - i32::from(u.health) * 2,
                ConditionTrigger::Death => 20 - i32::from(u.power),
                // Reactive reserve triggers stay behind the vanguard
                ConditionTrigger::AllyDeath => {
                    if u.health <= 2 {
                        90 - i32::from(u.power)
                    } else {
                        70 - i32::from(u.health)
                    }
                }
                ConditionTrigger::EnemyDeath => 75 - i32::from(u.health),
                ConditionTrigger::AllySummon | ConditionTrigger::EnemySummon => 85,
                ConditionTrigger::DamageDealt => 30,
            }
        };
        rank(a).cmp(&rank(b))
    });
}

fn rollout_team_score(team: &[ChainUnit], opps: &[Vec<ChainUnit>], rng: &mut Rng) -> f64 {
    if team.is_empty() || opps.is_empty() {
        return 0.0;
    }
    let lineup = active_lineup(team);
    let mut total = 0.0;
    for opp in opps {
        let seed = rng.next_u32();
        let log = simulate_chains(&[lineup.clone(), opp.clone()], seed);
        let outcome_pts = match log.outcome {
            ResultKind::Win => 1.0,
            ResultKind::Draw | ResultKind::Stalled => 0.45,
            ResultKind::Loss => 0.0,
        };
        // Small tiebreaker for surviving HP margin so upgrades still differentiate when winning/losing.
        let margin = if let Some(board) = log.final_board() {
            let my_hp: i32 = board
                .living(0)
                .filter_map(|s| board.get(s))
                .map(|u| i32::from(u.health))
                .sum();
            let en_hp: i32 = board
                .living(1)
                .filter_map(|s| board.get(s))
                .map(|u| i32::from(u.health))
                .sum();
            ((my_hp - en_hp) as f64).clamp(-15.0, 15.0) * 0.01
        } else {
            0.0
        };
        total += outcome_pts + margin;
    }
    total / opps.len() as f64
}

fn pick_best_fusion(
    shop: &ChainShop,
    sample_opps: &[Vec<ChainUnit>],
    brain: BotBrain,
    rng: &mut Rng,
) -> Option<(usize, usize, ChainFusionChoice)> {
    // Don't fuse down from 2 bodies to 1 body on Floor 1–2 unless we have gold to immediately
    // buy another body — losing a body when you only have 2 is often a trap on early floors!
    let can_replace_body = shop
        .offers
        .iter()
        .flatten()
        .any(|o| shop.gold >= shop.economy.buy_price(o.hero.tier));
    if shop.team.len() <= 2
        && shop.floor <= 2
        && !can_replace_body
        && !matches!(brain, BotBrain::Opening(OpeningPolicy::GreedyTriple))
    {
        return None;
    }

    // Baseline score of NOT fusing right now.
    let mut base_team = shop.team.clone();
    heuristic_team_order(&mut base_team);
    let base_rollout = rollout_team_score(&base_team, sample_opps, rng);
    let base_heuristic: f64 = base_team.iter().map(chain_coherence_score).sum();

    let mut best: Option<(f64, usize, usize, ChainFusionChoice)> = None;

    for i in 0..shop.team.len() {
        for j in (i + 1)..shop.team.len() {
            if !ChainUnit::can_fuse(&shop.team[i], &shop.team[j]) {
                continue;
            }
            for &choice in &ChainFusionChoice::ALL {
                let Ok(fused) = ChainUnit::fuse(&shop.team[i], &shop.team[j], choice) else {
                    continue;
                };
                let coherence = chain_coherence_score(&fused);
                // Reject obviously broken self-harming fusions (e.g., shooting own ally or
                // dead-carrier BoneCannon -> Summon).
                if coherence < 0.0 {
                    continue;
                }

                let mut cand_team = shop.team.clone();
                cand_team[i] = fused.clone();
                cand_team.remove(j);
                heuristic_team_order(&mut cand_team);

                let rollout = rollout_team_score(&cand_team, sample_opps, rng);
                let strat_bonus: f64 = fused
                    .chain
                    .iter()
                    .map(|l| strategy_color_bonus(brain, l.ability))
                    .sum();
                let cand_heur: f64 = cand_team.iter().map(chain_coherence_score).sum();

                // Fusing frees a board slot and creates a scalable chain engine, so give a moderate
                // structural bonus for committing a coherent fusion (weighted by board fullness).
                let slot_bonus = if shop.team.len() >= CAPACITY {
                    6.0
                } else if can_replace_body {
                    3.5
                } else {
                    1.0
                };
                let delta_heur = (cand_heur - base_heuristic) + slot_bonus + strat_bonus * 0.4;
                let delta_rollout = (rollout - base_rollout) * 26.0;
                let total_delta = delta_heur + delta_rollout;

                // Commit threshold: TempoWide only fuses when clearly positive in combat+coherence;
                // GreedyTriple commits any coherent fusion immediately; Strategy/CombatEV/CopyInvestor
                // commit whenever total EV delta is positive (or >= -1.5 if team is full).
                let threshold = match brain {
                    BotBrain::Opening(OpeningPolicy::GreedyTriple) => -8.0,
                    BotBrain::Opening(OpeningPolicy::CopyInvestor) => -2.0,
                    BotBrain::Opening(OpeningPolicy::TempoWide) => 1.5,
                    BotBrain::Opening(OpeningPolicy::CombatEv) => 0.0,
                    BotBrain::Strategy(_) => -0.5,
                };

                if total_delta >= threshold
                    && best.is_none_or(|(bs, _, _, _)| total_delta > bs)
                {
                    best = Some((total_delta, i, j, choice));
                }
            }
        }
    }

    best.map(|(_, i, j, c)| (i, j, c))
}

fn pick_best_team_stack(shop: &ChainShop, brain: BotBrain) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for from in 0..shop.team.len() {
        for to in 0..shop.team.len() {
            if !shop.can_stack_team(from, to) {
                continue;
            }
            let target = &shop.team[to];
            let source = &shop.team[from];
            // Never sacrifice a unit carrying a fielded team upgrade via team-stack!
            if !source.upgrades.is_empty() {
                continue;
            }
            // Only team-stack if it completes a triple immediately, OR we have >= CAPACITY units
            // and want to free a slot while gaining XP/copy progress.
            let completes_triple = !target.is_fused() && target.copies == 2;
            let worth_it = if completes_triple {
                shop.team.len() >= 3 || matches!(brain, BotBrain::Opening(OpeningPolicy::GreedyTriple))
            } else {
                shop.team.len() > CAPACITY
            };
            if !worth_it {
                continue;
            }
            let score = if completes_triple { 20.0 } else { 5.0 }
                - f64::from(source.power + source.health);
            if best.is_none_or(|(bs, _, _)| score > bs) {
                best = Some((score, from, to));
            }
        }
    }
    best.map(|(_, f, t)| (f, t))
}

fn hero_standalone_score(hero: &ChainHero, shop: &ChainShop, brain: BotBrain) -> f64 {
    let unit = ChainUnit::from_hero(hero);
    let mut score = chain_coherence_score(&unit) + f64::from(hero.tier) * 2.2;
    score += strategy_color_bonus(brain, hero.ability);

    // Bonus for fielded upgrade donors (especially if team already uses that ability color).
    if let Some(ref up) = hero.upgrade {
        let matching_allies = shop
            .team
            .iter()
            .filter(|u| u.has_color(up.ability))
            .count();
        score += 4.5 + matching_allies as f64 * 3.5;
    }

    // Condition synergy with current team (e.g. AllySummon with Summon/Plague allies).
    match hero.condition.trigger {
        ConditionTrigger::AllySummon => {
            let summoners = shop
                .team
                .iter()
                .filter(|u| u.has_color(AbilityColor::Summon) || u.has_color(AbilityColor::Plague))
                .count();
            score += summoners as f64 * 2.8;
        }
        ConditionTrigger::AllyDeath => {
            if shop.team.len() >= 2 {
                score += 2.0;
            }
        }
        _ => {}
    }

    // Count how many copies of this color are currently visible in the shop (pair/triple opportunity!).
    let visible_same_color = shop
        .offers
        .iter()
        .flatten()
        .filter(|o| o.hero.ability == hero.ability)
        .count();
    if visible_same_color >= 2 {
        let invest_w = match brain {
            BotBrain::Strategy(s) => s.copy_invest_weight(),
            BotBrain::Opening(OpeningPolicy::TempoWide) => 0.15,
            BotBrain::Opening(OpeningPolicy::CopyInvestor) => 1.25,
            BotBrain::Opening(OpeningPolicy::GreedyTriple) => 1.8,
            BotBrain::Opening(OpeningPolicy::CombatEv) => 0.85,
        };
        score += (visible_same_color - 1) as f64 * 3.5 * invest_w;
    }

    score
}

fn pick_best_buy_or_stack(
    shop: &ChainShop,
    _roster: &ChainRoster,
    sample_opps: &[Vec<ChainUnit>],
    brain: BotBrain,
    rng: &mut Rng,
) -> Option<(usize, Option<usize>)> {
    let mut best: Option<(f64, usize, Option<usize>)> = None;
    let team_len = shop.team.len();
    let base_rollout = if team_len > 0 && !sample_opps.is_empty() {
        let mut t = shop.team.clone();
        heuristic_team_order(&mut t);
        rollout_team_score(&t, sample_opps, rng)
    } else {
        0.0
    };

    for (o_idx, slot) in shop.offers.iter().enumerate() {
        let Some(offer) = slot else { continue };
        let hero = &offer.hero;

        // Option A: Buy as a new body on the team (if under CAPACITY).
        if team_len < CAPACITY && shop.can_buy(o_idx, None) {
            let mut score = hero_standalone_score(hero, shop, brain);

            // Board-filling urgency: having 1 unit on floor 2 or <3 units on floor 3 is very dangerous.
            let body_urgency = match brain {
                BotBrain::Opening(OpeningPolicy::TempoWide) => {
                    if team_len < 3 {
                        22.0
                    } else if team_len < CAPACITY {
                        14.0
                    } else {
                        0.0
                    }
                }
                BotBrain::Opening(OpeningPolicy::GreedyTriple) => {
                    if team_len == 0 {
                        35.0
                    } else if team_len == 1 {
                        8.0
                    } else {
                        4.0
                    }
                }
                BotBrain::Opening(OpeningPolicy::CopyInvestor) => {
                    if team_len == 0 {
                        35.0
                    } else if team_len == 1 {
                        11.0
                    } else if team_len < 4 {
                        7.5
                    } else {
                        4.0
                    }
                }
                BotBrain::Opening(OpeningPolicy::CombatEv) | BotBrain::Strategy(_) => {
                    if team_len == 0 {
                        35.0
                    } else if team_len == 1 {
                        15.0
                    } else if team_len < 4 {
                        10.0
                    } else {
                        5.5
                    }
                }
            };
            score += body_urgency;

            // Bonus if we already have a triple_ready unit and this new body is a non-overlapping
            // compatible fusion partner!
            if shop
                .team
                .iter()
                .any(|u| u.triple_ready && !u.has_color(hero.ability))
            {
                score += 7.5;
            }

            // Live combat rollout delta for the new body (when team has <= 4 units).
            if !sample_opps.is_empty() && team_len < CAPACITY {
                let mut cand = shop.team.clone();
                cand.insert(0, ChainUnit::from_hero(hero));
                heuristic_team_order(&mut cand);
                let r_delta = (rollout_team_score(&cand, sample_opps, rng) - base_rollout) * 18.0;
                score += r_delta;
            }

            let cost = shop.economy.buy_price(hero.tier).max(1) as f64;
            let eff = score - cost * 1.1;
            if best.is_none_or(|(bs, _, _)| eff > bs) {
                best = Some((eff, o_idx, None));
            }
        }

        // Option B: Buy as a stack onto a matching team unit (toward a triple OR post-fusion +X XP).
        for (t_idx, unit) in shop.team.iter().enumerate() {
            if !shop.can_buy(o_idx, Some(t_idx)) {
                continue;
            }
            let cost = shop.economy.stack_price(hero.tier).max(1) as f64;
            let mut score = if unit.is_fused() {
                // Post-fusion +X XP feeding: check if this levels up the link immediately!
                let link = unit
                    .chain
                    .iter()
                    .find(|l| l.ability == hero.ability)
                    .unwrap();
                let gain = u32::from(hero.strength);
                let mut sim_link = link.clone();
                sim_link.add_xp(gain);
                let levels_gained = sim_link.level.saturating_sub(link.level);
                let mut s = 6.5
                    + f64::from(levels_gained) * 10.5
                    + (gain as f64 / f64::from(link.level.max(1))) * 5.0
                    + strategy_color_bonus(brain, hero.ability) * 0.6;
                if !sample_opps.is_empty() && levels_gained > 0 {
                    let mut cand = shop.team.clone();
                    let _ = cand[t_idx].apply_single_stack(hero);
                    heuristic_team_order(&mut cand);
                    s += (rollout_team_score(&cand, sample_opps, rng) - base_rollout) * 18.0;
                }
                s
            } else {
                // Pre-fusion stacking toward a triple (0 immediate combat power!).
                let completes_triple = unit.copies == 2;
                let base_copy_val = if completes_triple { 26.0 } else { 14.5 };
                let invest_mult = match brain {
                    BotBrain::Opening(OpeningPolicy::TempoWide) => {
                        // True tempo control: NEVER pays for a 0-immediate-power stack while
                        // still below full board (saves leftover gold to recruit more bodies
                        // next floor instead). Once board is full (5 units), stacking is fine.
                        if team_len < CAPACITY {
                            0.0
                        } else {
                            1.0
                        }
                    }
                    BotBrain::Opening(OpeningPolicy::CopyInvestor) => 1.35,
                    BotBrain::Opening(OpeningPolicy::GreedyTriple) => 2.0,
                    BotBrain::Opening(OpeningPolicy::CombatEv) => {
                        if completes_triple { 1.15 } else { 0.85 }
                    }
                    BotBrain::Strategy(st) => {
                        let w = st.copy_invest_weight();
                        if completes_triple { w * 1.25 } else { w }
                    }
                };
                // Bonus if we already hold a compatible non-overlapping partner on the team.
                let has_partner = shop
                    .team
                    .iter()
                    .enumerate()
                    .any(|(k, other)| k != t_idx && !other.has_color(hero.ability));
                let partner_bonus = if has_partner { 4.0 } else { 0.0 };

                // Don't waste a team-upgrade donor on a stack if we can recruit it instead!
                let donor_penalty = if hero.upgrade.is_some() && team_len < CAPACITY {
                    -10.0
                } else {
                    0.0
                };

                (base_copy_val + partner_bonus + strategy_color_bonus(brain, hero.ability) * 1.1)
                    * invest_mult
                    + donor_penalty
            };

            // On floor 1 with only 1 unit and leftover 2g, stacking costs 2g (zero opportunity cost
            // this turn, vs saving 2g for floor 2). TempoWide deliberately saves gold instead.
            if !matches!(brain, BotBrain::Opening(OpeningPolicy::TempoWide))
                && team_len < CAPACITY
                && shop.gold < shop.economy.buy_price(1)
            {
                score += 4.0;
            }

            // TempoWide strictly skips pre-fusion 0-power stacks until the board is full.
            if matches!(brain, BotBrain::Opening(OpeningPolicy::TempoWide))
                && !unit.is_fused()
                && team_len < CAPACITY
            {
                continue;
            }

            let eff = score - cost * 1.1;
            if best.is_none_or(|(bs, _, _)| eff > bs) {
                best = Some((eff, o_idx, Some(t_idx)));
            }
        }
    }

    // Require positive EV so we save gold rather than buying junk when already full or weak.
    let min_ev = if team_len == 0 {
        f64::NEG_INFINITY
    } else if team_len < 3 {
        0.0
    } else {
        4.0
    };
    best.and_then(|(ev, o, s)| (ev >= min_ev).then_some((o, s)))
}

fn pick_upgrade_pivot_sell(
    shop: &ChainShop,
    roster: &ChainRoster,
    brain: BotBrain,
) -> Option<usize> {
    if shop.team.len() < CAPACITY || shop.floor < 4 {
        return None;
    }
    // Look for an appealing higher-tier or donor offer that we could buy after selling 1 weak unit.
    let best_offer = shop
        .offers
        .iter()
        .flatten()
        .filter(|o| {
            shop.gold + shop.economy.sell_refund >= shop.economy.buy_price(o.hero.tier)
                && (o.hero.tier >= 3 || o.hero.upgrade.is_some())
        })
        .map(|o| hero_standalone_score(&o.hero, shop, brain))
        .fold(f64::NEG_INFINITY, f64::max);
    if !best_offer.is_finite() {
        return None;
    }

    // Find the weakest unfused, non-triple, non-upgrade, 1-copy unit on the team.
    let weakest = shop
        .team
        .iter()
        .enumerate()
        .filter(|&(idx, u)| {
            !u.is_fused()
                && !u.triple_ready
                && u.copies <= 1
                && u.upgrades.is_empty()
                && shop.can_sell(idx, roster)
        })
        .map(|(idx, u)| (chain_coherence_score(u) + f64::from(u.tier) * 2.0, idx))
        .min_by(|a, b| a.0.total_cmp(&b.0));

    let (weak_score, weak_idx) = weakest?;
    if best_offer >= weak_score + 6.5 {
        Some(weak_idx)
    } else {
        None
    }
}

fn should_reroll(shop: &ChainShop, roster: &ChainRoster, brain: BotBrain) -> bool {
    if !shop.can_reroll(roster) {
        return false;
    }
    let min_stack = shop.economy.stack_prices.iter().copied().min().unwrap_or(2);
    let min_buy = shop.economy.prices.iter().copied().min().unwrap_or(3);
    let needed_after = if shop.team.len() < CAPACITY {
        min_buy.min(min_stack)
    } else {
        min_stack
    };
    if shop.gold < shop.reroll_price() + needed_after {
        return false;
    }
    // On floor 1–2, TempoWide saves gold instead of paying 1g rerolls unless it has excess gold.
    if matches!(brain, BotBrain::Opening(OpeningPolicy::TempoWide)) && shop.floor <= 2 {
        return false;
    }
    // Don't reroll if there is a frozen offer we're saving for, or if we have < 4g early.
    if shop.floor <= 2 && shop.gold < 4 {
        return false;
    }
    true
}

fn freeze_best_offers(shop: &mut ChainShop, brain: BotBrain) {
    if matches!(brain, BotBrain::Opening(OpeningPolicy::TempoWide)) && shop.floor <= 2 {
        return;
    }
    let mut frozen_count = 0usize;
    for i in 0..shop.offers.len() {
        if frozen_count >= 1 {
            break;
        }
        let Some(ref offer) = shop.offers[i] else {
            continue;
        };
        let hero = &offer.hero;
        // Freeze if it completes a triple (copies == 2), or advances a pair when copy-investing,
        // or is a fielded team upgrade donor matching our team!
        let completes_triple = shop
            .team
            .iter()
            .any(|u| !u.is_fused() && u.single_color() == Some(hero.ability) && u.copies == 2);
        let advances_pair = shop
            .team
            .iter()
            .any(|u| !u.is_fused() && u.single_color() == Some(hero.ability) && u.copies == 1);
        let useful_donor = hero
            .upgrade
            .as_ref()
            .is_some_and(|up| shop.team.iter().any(|u| u.has_color(up.ability)));

        let want_freeze = completes_triple
            || useful_donor
            || (advances_pair
                && matches!(
                    brain,
                    BotBrain::Opening(OpeningPolicy::CopyInvestor | OpeningPolicy::GreedyTriple)
                ));
        if want_freeze && shop.freeze(i) {
            frozen_count += 1;
        }
    }
}

fn optimize_team_order(shop: &mut ChainShop, sample_opps: &[Vec<ChainUnit>], rng: &mut Rng) {
    if shop.team.len() <= 1 {
        return;
    }
    heuristic_team_order(&mut shop.team);
    if sample_opps.is_empty() || shop.team.len() > CAPACITY {
        return;
    }

    // Hill-climb adjacent swaps on the active lineup using combat rollouts.
    let mut best_team = shop.team.clone();
    let mut best_score = rollout_team_score(&best_team, sample_opps, rng);
    let n = best_team.len().min(CAPACITY);
    for i in 0..n {
        for j in (i + 1)..n {
            let mut cand = best_team.clone();
            cand.swap(i, j);
            let sc = rollout_team_score(&cand, sample_opps, rng);
            if sc > best_score + 0.03 {
                best_score = sc;
                best_team = cand;
            }
        }
    }
    shop.team = best_team;
}

// ---------------------------------------------------------------------------
// Pool trimming & diversity selection for Tower floors
// ---------------------------------------------------------------------------

fn chain_team_signature(team: &[ChainUnit]) -> String {
    team.iter()
        .map(|u| {
            format!(
                "{}:{}/{}[{}]",
                u.display_name(),
                u.power,
                u.health,
                u.chain
                    .iter()
                    .map(|l| format!("{}{}", l.ability.short_tag(), l.level))
                    .collect::<Vec<_>>()
                    .join(">")
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn chain_team_colors(team: &[ChainUnit]) -> BTreeSet<AbilityColor> {
    let mut s = BTreeSet::new();
    for u in team {
        for l in &u.chain {
            s.insert(l.ability);
        }
    }
    s
}

fn chain_team_bases(team: &[ChainUnit]) -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    for u in team {
        for b in &u.bases {
            s.insert(b.clone());
        }
    }
    s
}

fn trim_chain_floor_pool(
    entries: &[ChainSeedEntry],
    max_per_floor: usize,
    seed: u64,
) -> Vec<ChainSeedEntry> {
    // Deduplicate exact signatures (keep later/stronger-meta runs).
    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for e in entries.iter().rev() {
        let sig = chain_team_signature(&e.team);
        if seen.insert(sig) {
            unique.push(e.clone());
        }
    }
    unique.reverse();

    if unique.len() <= max_per_floor {
        return unique;
    }

    let colors: Vec<BTreeSet<AbilityColor>> =
        unique.iter().map(|e| chain_team_colors(&e.team)).collect();
    let bases: Vec<BTreeSet<String>> = unique.iter().map(|e| chain_team_bases(&e.team)).collect();
    let mut rng = Rng::derive(seed, 0x721A, 0);
    let mut chosen_idx = Vec::with_capacity(max_per_floor);
    let mut covered_colors: BTreeMap<AbilityColor, usize> = BTreeMap::new();
    let mut covered_bases: BTreeMap<String, usize> = BTreeMap::new();
    let mut used = vec![false; unique.len()];

    for _ in 0..max_per_floor {
        let mut best = None;
        for i in 0..unique.len() {
            if used[i] {
                continue;
            }
            let color_nov: f64 = colors[i]
                .iter()
                .map(|c| 1.5 / (1.0 + *covered_colors.get(c).unwrap_or(&0) as f64))
                .sum();
            let base_nov: f64 = bases[i]
                .iter()
                .map(|b| 1.0 / (1.0 + *covered_bases.get(b).unwrap_or(&0) as f64))
                .sum();
            let recency = (i as f64 / unique.len() as f64) * 0.45;
            let jitter = (rng.gen_range(1000) as f64) * 1e-6;
            let sc = color_nov + base_nov + recency + jitter;
            if best.is_none_or(|(bs, _)| sc > bs) {
                best = Some((sc, i));
            }
        }
        let Some((_, pick)) = best else { break };
        used[pick] = true;
        chosen_idx.push(pick);
        for &c in &colors[pick] {
            *covered_colors.entry(c).or_insert(0) += 1;
        }
        for b in &bases[pick] {
            *covered_bases.entry(b.clone()).or_insert(0) += 1;
        }
    }

    chosen_idx.sort_unstable();
    chosen_idx.into_iter().map(|i| unique[i].clone()).collect()
}

fn color_idx(c: AbilityColor) -> usize {
    match c {
        AbilityColor::MagicMissile => 0,
        AbilityColor::Ricochet => 1,
        AbilityColor::Plague => 2,
        AbilityColor::Shield => 3,
        AbilityColor::Betray => 4,
        AbilityColor::Swap => 5,
        AbilityColor::Feast => 6,
        AbilityColor::Summon => 7,
        AbilityColor::BoneCannon => 8,
        AbilityColor::Rebirth => 9,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chains::roster::production_roster;

    #[test]
    fn embedded_production_seed_10_is_legal_no_ghosts_and_covers_all_10_abilities() {
        let roster = production_roster();
        let seed = ChainTowerSeed::default_bot_seeded_10(roster);
        seed.validate_launch_10()
            .expect("embedded production 10-floor seed must validate");
        assert!(seed.source.starts_with("legal-chains-bots:production:10f"));

        let mut seen_abilities = BTreeSet::new();
        let mut seen_heroes = BTreeSet::new();
        for fl in &seed.floors {
            if fl.floor < FLOOR_BOSS_MIN {
                assert!(fl.boss.is_none());
            } else {
                let boss = fl.boss.as_ref().expect("boss on floor >= 3");
                for u in &boss.team {
                    for l in &u.chain {
                        seen_abilities.insert(l.ability);
                    }
                    for b in &u.bases {
                        assert!(!b.eq_ignore_ascii_case("ghost"));
                        seen_heroes.insert(b.clone());
                    }
                }
            }
            assert!(
                !fl.challengers.is_empty(),
                "floor {} must have legal challengers",
                fl.floor
            );
            for c in &fl.challengers {
                for u in &c.team {
                    for l in &u.chain {
                        seen_abilities.insert(l.ability);
                    }
                    for b in &u.bases {
                        assert!(!b.eq_ignore_ascii_case("ghost"));
                        seen_heroes.insert(b.clone());
                    }
                }
            }
        }
        assert_eq!(
            seen_abilities.len(),
            AbilityColor::ALL.len(),
            "all 10 abilities must appear in the seeded 10-floor Tower"
        );
        assert_eq!(
            seen_heroes.len(),
            roster.heroes.len(),
            "all 40 approved heroes must appear in the seeded 10-floor Tower"
        );
    }

    #[test]
    fn dynamic_legal_bot_seeding_and_opening_analysis_work_on_production_roster() {
        let roster = production_roster();
        let cfg = ChainSeedConfig {
            height: 10,
            min_runs: 24,
            max_runs: 48,
            max_challengers_per_floor: 6,
            seed: 4242,
            economy: ChainEconomy::default(),
            threads: 2,
            rollout_samples: 2,
            ..ChainSeedConfig::default()
        };
        let (seed, report) = seed_chains_tower(roster, &cfg);
        seed.validate_launch_10()
            .expect("dynamically seeded 10-floor Tower must validate");
        assert_eq!(report.total_stalls, 0);
        assert_eq!(report.ability_in_tower_pool.len(), AbilityColor::ALL.len());

        let (summaries, h2h) = analyze_openings(roster, ChainEconomy::default(), &seed, 16, 900, 2);
        assert_eq!(summaries.len(), OpeningPolicy::ALL.len());
        assert_eq!(h2h.len(), 4);
        for s in &summaries {
            assert_eq!(s.runs, 16);
            // Possible fusion floor is always >= acquired triple floor; chosen fusion >= possible.
            assert!(s.mean_possible_fusion >= s.mean_acquired_triple - 1e-9);
            assert!(s.mean_chosen_fusion >= s.mean_possible_fusion - 1e-9);
        }
    }
}
