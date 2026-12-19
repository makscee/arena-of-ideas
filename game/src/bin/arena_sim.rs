//! Fast, deterministic, multi-threaded headless balance and fusion-meta simulation tool
//! running directly on `arena`'s live combat engine (zero duplicated combat rules).
//!
//! Usage:
//!   cargo run --release --locked -p arena --bin arena_sim -- --help
//!   cargo run --release --locked -p arena --bin arena_sim -- --seed 20261219 --json-out sim.json --html-out report.html
//!   cargo run --release --locked -p arena --bin arena_sim -- --solve --solver-iters 24 --tuned-heroes-out tuned.json

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    if let Err(err) = native::run() {
        eprintln!("arena_sim error: {err}");
        std::process::exit(1);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use arena::{
        sim::{
            self, SimConfig,
            report::{ReportMeta, render_html_report},
        },
        tier_one::{HeroOverride, HeroPool},
    };
    use std::{path::PathBuf, time::Instant};

    fn usage() -> &'static str {
        "Usage: arena_sim [options]\n\
         \n\
         Pool & overrides:\n\
           --heroes <PATH>           Hero pool JSON file (default: built-in game/assets/data/heroes.json)\n\
           --overrides <PATH>        JSON file with array of HeroOverride objects\n\
           --override <SPEC>         Inline override: Name:PWR/HP or Name:PWR/HP@TIER (repeatable)\n\
         \n\
         Execution:\n\
           --seed <U64>              Deterministic master seed (default: 20261219)\n\
           --threads <N>             Worker thread count (default: available CPU parallelism)\n\
           --quick                   Fast preset (smaller samples/generations)\n\
           --full                    Thorough preset (default)\n\
           --team-samples <N>        Override unfused 3v3 & 5v5 battle sample count\n\
           --meta-pop <N>            Override evolutionary meta population size\n\
           --meta-gens <N>           Override evolutionary meta generations\n\
           --fusion-pairs <N>        Max hero pairs for 2-parent fusion stress test (default: 136)\n\
           --no-seat-swap-check      Skip paired seat-swap mirroring (not recommended)\n\
           --verify-determinism      Run twice and assert exact byte-for-byte JSON equality\n\
         \n\
         Constraint-bounded solver:\n\
           --solve                   Optimize integer (power, health) within DESIGN.md tier bounds\n\
           --solve-tiers             Also optimize provisional tiers 1..5 respecting min legal tier\n\
           --solver-iters <N>        Solver search iterations (default: 24)\n\
         \n\
         Outputs:\n\
           --json-out <PATH>         Write strictly reproducible JSON snapshot\n\
           --html-out <PATH>         Write share-put-ready single-file HTML report\n\
           --tuned-heroes-out <PATH> Write solver's tuned HeroPool JSON (requires --solve)\n\
           --title <TEXT>            Custom H1 title for HTML report (<= 12 words)\n\
           --card-label <TEXT>       Card label for HTML report header\n\
           --card-url <URL>          Card URL for HTML report header\n\
           -h, --help                Show this help\n"
    }

    fn parse_inline_override(spec: &str) -> Result<HeroOverride, String> {
        let (name, rest) = spec
            .split_once(':')
            .ok_or_else(|| format!("invalid --override '{spec}', expected Name:PWR/HP[@TIER]"))?;
        let (stats_part, tier) = if let Some((s, t)) = rest.split_once('@') {
            let parsed_tier: u8 = t
                .parse()
                .map_err(|_| format!("invalid tier '{t}' in --override '{spec}'"))?;
            (s, Some(parsed_tier))
        } else {
            (rest, None)
        };
        let (p_str, h_str) = stats_part.split_once('/').ok_or_else(|| {
            format!("invalid stats '{stats_part}' in --override '{spec}', expected PWR/HP")
        })?;
        let power: u16 = p_str
            .parse()
            .map_err(|_| format!("invalid power '{p_str}' in --override '{spec}'"))?;
        let health: u16 = h_str
            .parse()
            .map_err(|_| format!("invalid health '{h_str}' in --override '{spec}'"))?;
        Ok(HeroOverride {
            name: name.trim().to_string(),
            power: Some(power),
            health: Some(health),
            tier,
        })
    }

    pub fn run() -> Result<(), String> {
        let mut args = std::env::args().skip(1);
        let mut heroes_path: Option<PathBuf> = None;
        let mut overrides_path: Option<PathBuf> = None;
        let mut inline_overrides: Vec<HeroOverride> = Vec::new();
        let mut seed: u64 = 20261219;
        let mut threads: usize = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let mut quick = false;
        let mut team_samples: Option<usize> = None;
        let mut meta_pop: Option<usize> = None;
        let mut meta_gens: Option<usize> = None;
        let mut fusion_pairs: Option<usize> = None;
        let mut verify_seat_swap = true;
        let mut verify_determinism = false;
        let mut run_solver = false;
        let mut solve_tiers = false;
        let mut solver_iters: Option<usize> = None;
        let mut json_out: Option<PathBuf> = None;
        let mut html_out: Option<PathBuf> = None;
        let mut tuned_heroes_out: Option<PathBuf> = None;
        let mut meta = ReportMeta::default();

        while let Some(arg) = args.next() {
            let mut next_val = |flag: &str| -> Result<String, String> {
                args.next()
                    .ok_or_else(|| format!("missing value for {flag}"))
            };
            match arg.as_str() {
                "-h" | "--help" => {
                    print!("{}", usage());
                    return Ok(());
                }
                "--heroes" => heroes_path = Some(PathBuf::from(next_val("--heroes")?)),
                "--overrides" => overrides_path = Some(PathBuf::from(next_val("--overrides")?)),
                "--override" => {
                    let spec = next_val("--override")?;
                    inline_overrides.push(parse_inline_override(&spec)?);
                }
                "--seed" => {
                    seed = next_val("--seed")?
                        .parse()
                        .map_err(|_| "invalid u64 for --seed")?;
                }
                "--threads" => {
                    threads = next_val("--threads")?
                        .parse::<usize>()
                        .map_err(|_| "invalid usize for --threads")?
                        .max(1);
                }
                "--quick" => quick = true,
                "--full" => quick = false,
                "--team-samples" => {
                    team_samples = Some(
                        next_val("--team-samples")?
                            .parse()
                            .map_err(|_| "invalid usize for --team-samples")?,
                    );
                }
                "--meta-pop" => {
                    meta_pop = Some(
                        next_val("--meta-pop")?
                            .parse()
                            .map_err(|_| "invalid usize for --meta-pop")?,
                    );
                }
                "--meta-gens" => {
                    meta_gens = Some(
                        next_val("--meta-gens")?
                            .parse()
                            .map_err(|_| "invalid usize for --meta-gens")?,
                    );
                }
                "--fusion-pairs" => {
                    fusion_pairs = Some(
                        next_val("--fusion-pairs")?
                            .parse()
                            .map_err(|_| "invalid usize for --fusion-pairs")?,
                    );
                }
                "--no-seat-swap-check" => verify_seat_swap = false,
                "--verify-determinism" => verify_determinism = true,
                "--solve" => run_solver = true,
                "--solve-tiers" => {
                    run_solver = true;
                    solve_tiers = true;
                }
                "--solver-iters" => {
                    solver_iters = Some(
                        next_val("--solver-iters")?
                            .parse()
                            .map_err(|_| "invalid usize for --solver-iters")?,
                    );
                }
                "--json-out" => json_out = Some(PathBuf::from(next_val("--json-out")?)),
                "--html-out" => html_out = Some(PathBuf::from(next_val("--html-out")?)),
                "--tuned-heroes-out" => {
                    tuned_heroes_out = Some(PathBuf::from(next_val("--tuned-heroes-out")?));
                }
                "--title" => meta.title = Some(next_val("--title")?),
                "--card-label" => meta.card_label = next_val("--card-label")?,
                "--card-url" => meta.card_url = next_val("--card-url")?,
                other => return Err(format!("unknown argument '{other}'\n{}", usage())),
            }
        }

        let base_pool = match &heroes_path {
            Some(path) => HeroPool::from_file(path)?,
            None => HeroPool::default_pool().clone(),
        };

        let mut overrides = Vec::new();
        if let Some(ov_path) = &overrides_path {
            let src = std::fs::read_to_string(ov_path)
                .map_err(|e| format!("failed to read {}: {e}", ov_path.display()))?;
            let parsed: Vec<HeroOverride> = serde_json::from_str(&src)
                .map_err(|e| format!("invalid overrides JSON {}: {e}", ov_path.display()))?;
            overrides.extend(parsed);
        }
        overrides.extend(inline_overrides);

        let mut cfg = if quick {
            SimConfig::quick(seed)
        } else {
            SimConfig::full(seed)
        };
        if let Some(n) = team_samples {
            cfg.team_samples = n;
        }
        if let Some(n) = meta_pop {
            cfg.meta_pop_size = n;
        }
        if let Some(n) = meta_gens {
            cfg.meta_generations = n;
        }
        if let Some(n) = fusion_pairs {
            cfg.fusion_max_pairs = n;
        }
        cfg.verify_seat_swap = verify_seat_swap;
        cfg.run_solver = run_solver;
        cfg.solver.lock_tiers = !solve_tiers;
        if let Some(iters) = solver_iters {
            cfg.solver.iterations = iters;
        }

        let started = Instant::now();
        let snap = sim::run_full_analysis(&base_pool, &overrides, &cfg, threads)?;
        let elapsed = started.elapsed();
        let json_bytes = serde_json::to_string_pretty(&snap)
            .map_err(|e| format!("failed to serialize snapshot: {e}"))?;

        if verify_determinism {
            let snap_2 = sim::run_full_analysis(&base_pool, &overrides, &cfg, threads)?;
            let json_bytes_2 = serde_json::to_string_pretty(&snap_2)
                .map_err(|e| format!("failed to serialize second snapshot: {e}"))?;
            if json_bytes != json_bytes_2 {
                return Err("determinism check FAILED: repeated run produced different JSON".into());
            }
            eprintln!("determinism check: PASS (exact byte-for-byte JSON match)");
        }

        // Fail loudly if seat-swap verification detected any combat engine asymmetry.
        let asym = snap.baseline.telemetry.seat_swap_asymmetries
            + snap
                .tuned_evaluation
                .as_ref()
                .map_or(0, |t| t.telemetry.seat_swap_asymmetries);

        if let Some(path) = &json_out {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create dir for {}: {e}", path.display()))?;
            }
            std::fs::write(path, &json_bytes)
                .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
        }

        if let Some(path) = &html_out {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create dir for {}: {e}", path.display()))?;
            }
            let html = render_html_report(&snap, &meta);
            std::fs::write(path, html)
                .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
        }

        if let Some(path) = &tuned_heroes_out {
            let sr = snap
                .solver
                .as_ref()
                .ok_or("--tuned-heroes-out requires --solve or --solve-tiers")?;
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create dir for {}: {e}", path.display()))?;
            }
            std::fs::write(path, &sr.tuned_pool_json)
                .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
        }

        // Concise human-readable stdout summary.
        let b = &snap.baseline;
        let tel = &b.telemetry;
        println!(
            "arena_sim: {} heroes | {} battles in {:.2}s ({} threads) | seed {}",
            b.hero_count,
            tel.battles_evaluated,
            elapsed.as_secs_f64(),
            threads,
            cfg.seed
        );
        println!(
            "  invariants: seat-swap asymmetry {}/{} ({:.4}%) | stalls {:.2}% (0-pwr {:.2}%, eq {:.2}%, 256-cut {:.2}%) | shared-kill {:.2}%",
            tel.seat_swap_asymmetries,
            tel.seat_swap_checks,
            tel.seat_swap_asymmetry_rate * 100.0,
            tel.stall_total_rate * 100.0,
            tel.stall_zero_power_rate * 100.0,
            tel.stall_equilibrium_rate * 100.0,
            tel.cutoff_256_rate * 100.0,
            tel.shared_kill_battle_rate * 100.0,
        );
        println!(
            "  pacing: avg {:.2} strikes (med {}, p95 {}, max {}) | avg {:.2} survival hits/unit ({:.1}% survive 3+)",
            tel.avg_strikes_per_battle,
            tel.median_strikes,
            tel.p95_strikes,
            tel.max_strikes,
            tel.avg_survival_hits_per_unit,
            tel.units_surviving_3plus_rate * 100.0,
        );
        println!(
            "  spread: 1v1 {:.1}% | 3v3 {:.1}% | 5v5 {:.1}% (std {:.1}%) | Nash eff heroes {:.2} (exploit {:.2}%)",
            b.unfused_matrices.win_rate_spread_1v1 * 100.0,
            b.unfused_matrices.win_rate_spread_3v3 * 100.0,
            b.unfused_matrices.win_rate_spread_5v5 * 100.0,
            b.unfused_matrices.win_rate_stddev_5v5 * 100.0,
            b.unfused_meta.effective_hero_count,
            b.unfused_meta.nash_exploitability * 100.0,
        );
        println!(
            "  quality: ±1 stat sens {:.1}% (+1 HP {:.1}%, +1 PWR {:.1}%) | pos swap {:.1}% (any reorder {:.1}%) | unfused-in-fused {:.1}%",
            b.quality.combined_pm1_sensitivity * 100.0,
            b.quality.plus_1_hp_flip_rate * 100.0,
            b.quality.plus_1_power_flip_rate * 100.0,
            b.quality.adjacent_swap_flip_rate * 100.0,
            b.quality.any_reorder_flip_rate * 100.0,
            b.fused_meta.unfused_slot_share_in_nash * 100.0,
        );
        println!(
            "  fusions: {} combos ({} pairs) | dominant {} | stall loops {} | dead {} | max 5v5 {:.1}%",
            b.fusion_stress.outcomes_evaluated,
            b.fusion_stress.pairs_tested,
            b.fusion_stress.dominant_count,
            b.fusion_stress.stall_loop_count,
            b.fusion_stress.dead_component_count,
            b.fusion_stress.max_team_5v5_score * 100.0,
        );
        if let (Some(sr), Some(te)) = (&snap.solver, &snap.tuned_evaluation) {
            println!(
                "  solver: obj {:.2} -> {:.2} ({:+.2}) | 5v5 spread {:.1}% -> {:.1}% | stall {:.2}% -> {:.2}% | ±1 sens {:.1}% -> {:.1}%",
                sr.baseline_objective.total_score,
                sr.best_objective.total_score,
                sr.improvement,
                sr.baseline_objective.unfused_5v5_spread * 100.0,
                te.unfused_matrices.win_rate_spread_5v5 * 100.0,
                sr.baseline_objective.stall_rate * 100.0,
                te.telemetry.stall_total_rate * 100.0,
                sr.baseline_objective.pm1_sensitivity * 100.0,
                te.quality.combined_pm1_sensitivity * 100.0,
            );
        }
        if asym > 0 {
            return Err(format!(
                "seat-swap asymmetry invariant violated: {asym} asymmetric battle(s)"
            ));
        }
        Ok(())
    }
}
