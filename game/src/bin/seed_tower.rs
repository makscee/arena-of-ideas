//! Generate a legal matchmaking tower by simulating full runs of strategy-diverse,
//! combat-rollout-driven bots through the live Ability Chains `ChainShop`, `ChainRun`,
//! and `ChainTowerSeed` rules (zero Ghosts, floors 1–2 climb-only, bosses from floor 3).
//!
//! Usage (Ability Chains default):
//!   cargo run --release --locked -p arena --bin seed_tower -- \
//!     --height 10 --runs 320 --out game/assets/data/chains_seed_tower_10.json
//!
//! Legacy 93-hero mode:
//!   cargo run --release --locked -p arena --bin seed_tower -- --legacy \
//!     --height 20 --runs 300 --out game/assets/data/seed_tower.json
#[cfg(not(target_arch = "wasm32"))]
mod cli {
    use arena::{
        bot::{
            ChainSeedConfig, ChainStrategy, SeedConfig, Strategy, seed_chains_tower, seed_tower,
        },
        chains::{AbilityColor, ChainUnit, production_roster},
        duel::Unit,
        tier_one::HeroPool,
    };
    use std::{path::PathBuf, time::Instant};

    fn format_chain_team(team: &[ChainUnit]) -> String {
        team.iter()
            .map(|u| {
                format!(
                    "{}({}/{} {} | {})",
                    u.display_name(),
                    u.power,
                    u.health,
                    u.condition.label(),
                    u.chain_label()
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn format_team(team: &[Unit]) -> String {
        team.iter()
            .map(|u| {
                if let Some(f) = &u.hero {
                    let tr: Vec<&str> = f.triggers.iter().map(|t| t.name()).collect();
                    let ef: Vec<String> = f.effects.iter().map(|e| format!("{e:?}")).collect();
                    format!(
                        "{}({}/{} L{} [{} -> {}])",
                        f.name(),
                        f.pwr,
                        f.hp,
                        f.lvl,
                        tr.join("+"),
                        ef.join("+")
                    )
                } else {
                    format!("Plain({}/{})", u.stats.power, u.stats.health)
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn run() {
        let mut legacy = false;
        let mut height_arg: Option<u32> = None;
        let mut runs_arg: Option<usize> = None;
        let mut max_runs_arg: Option<usize> = None;
        let mut per_floor_arg: Option<usize> = None;
        let mut seed_arg: Option<u64> = None;
        let mut threads_arg: Option<usize> = None;
        let mut out_path: Option<PathBuf> = None;

        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--legacy" => legacy = true,
                "--chains" => legacy = false,
                "--height" => {
                    height_arg = Some(
                        args.next()
                            .expect("--height requires a value")
                            .parse()
                            .expect("valid u32 height"),
                    );
                }
                "--runs" => {
                    runs_arg = Some(
                        args.next()
                            .expect("--runs requires a value")
                            .parse()
                            .expect("valid usize runs"),
                    );
                }
                "--max-runs" => {
                    max_runs_arg = Some(
                        args.next()
                            .expect("--max-runs requires a value")
                            .parse()
                            .expect("valid usize max-runs"),
                    );
                }
                "--per-floor" => {
                    per_floor_arg = Some(
                        args.next()
                            .expect("--per-floor requires a value")
                            .parse()
                            .expect("valid usize per-floor"),
                    );
                }
                "--seed" => {
                    seed_arg = Some(
                        args.next()
                            .expect("--seed requires a value")
                            .parse()
                            .expect("valid u64 seed"),
                    );
                }
                "--threads" => {
                    threads_arg = Some(
                        args.next()
                            .expect("--threads requires a value")
                            .parse()
                            .expect("valid usize threads"),
                    );
                }
                "--out" => {
                    out_path = Some(PathBuf::from(
                        args.next().expect("--out requires a file path"),
                    ));
                }
                "--help" | "-h" => {
                    println!(
                        "seed_tower — seed Arena tower with strategy-diverse combat-driven bots\n\n\
                         Options:\n\
                         \t--chains        Ability Chains 40-hero no-Ghost Tower (default)\n\
                         \t--legacy        Legacy 93-hero Tower\n\
                         \t--height N      Target tower height (default: 10 for chains, 20 for legacy)\n\
                         \t--runs N        Minimum bot runs to simulate\n\
                         \t--max-runs N    Upper bound on runs\n\
                         \t--per-floor N   Max deduplicated challengers kept per floor\n\
                         \t--seed N        Deterministic RNG seed\n\
                         \t--threads N     Worker thread count (default: auto up to 8)\n\
                         \t--out PATH      Write Tower JSON to PATH"
                    );
                    return;
                }
                other => {
                    eprintln!("Unknown argument: {other}");
                    std::process::exit(2);
                }
            }
        }

        if !legacy {
            let mut cfg = ChainSeedConfig::default();
            if let Some(h) = height_arg {
                cfg.height = h;
            }
            if let Some(n) = runs_arg {
                cfg.min_runs = n;
                cfg.max_runs = cfg.max_runs.max(n.saturating_mul(2));
            }
            if let Some(m) = max_runs_arg {
                cfg.max_runs = m;
            }
            if let Some(p) = per_floor_arg {
                cfg.max_challengers_per_floor = p;
            }
            if let Some(s) = seed_arg {
                cfg.seed = s;
            }
            if let Some(t) = threads_arg {
                cfg.threads = t;
            }

            let roster = production_roster();
            let started = Instant::now();
            let (tower_seed, report) = seed_chains_tower(roster, &cfg);
            let elapsed = started.elapsed();

            println!(
                "=== Ability Chains Seed Tower Report ({:.2}s, {} threads, seed {}) ===",
                elapsed.as_secs_f64(),
                cfg.threads,
                cfg.seed
            );
            println!(
                "Height: {} | Runs: {} | Fights: {} | Stalls: {} | Heroes: {}/{}",
                report.height,
                report.runs_completed,
                report.total_fights,
                report.total_stalls,
                report.hero_appearances.len(),
                roster.heroes.len()
            );
            println!("\nStrategy Scorecard:");
            println!(
                "{:<14} {:>5} {:>7} {:>6} {:>6} {:>6} {:>7} {:>7}",
                "Strategy", "Runs", "AvgFlr", "F5+%", "F10%", "Clr%", "Win%", "Fus/Rn"
            );
            for strat in ChainStrategy::ALL {
                let st = &report.by_strategy[&strat];
                let r = st.runs.max(1) as f64;
                let f = st.total_fights.max(1) as f64;
                println!(
                    "{:<14} {:>5} {:>7.2} {:>5.1}% {:>5.1}% {:>5.1}% {:>6.1}% {:>7.2}",
                    strat.name(),
                    st.runs,
                    st.floor_sum as f64 / r,
                    st.reached_f5 as f64 * 100.0 / r,
                    st.reached_f10 as f64 * 100.0 / r,
                    st.cleared_f10 as f64 * 100.0 / r,
                    st.total_wins as f64 * 100.0 / f,
                    st.fusions_made as f64 / r,
                );
            }
            println!("\nAbility Coverage (10 abilities):");
            for ab in AbilityColor::ALL {
                let w10 = *report.ability_in_f10_winners.get(&ab).unwrap_or(&0);
                let bs = *report.ability_in_bosses.get(&ab).unwrap_or(&0);
                let tp = *report.ability_in_tower_pool.get(&ab).unwrap_or(&0);
                println!("  {:<14} F10Win={:>2}  Bosses={:>2}  TowerTeams={:>3}", ab.name(), w10, bs, tp);
            }
            println!("\nSeeded Floors (no Ghosts; 1-2 climb-only; 3-10 bosses):");
            for fl in &tower_seed.floors {
                match fl.boss {
                    Some(ref b) => println!(
                        "  Floor {:>2} ({:>2} challengers) | Boss [{}]: {}",
                        fl.floor,
                        fl.challengers.len(),
                        b.bot_name,
                        format_chain_team(&b.team)
                    ),
                    None => println!(
                        "  Floor {:>2} ({:>2} challengers) | climb-only (no boss)",
                        fl.floor,
                        fl.challengers.len()
                    ),
                }
            }
            if let Some(path) = out_path {
                let json = tower_seed.to_json().expect("serialize ChainTowerSeed");
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).expect("create output parent dir");
                }
                std::fs::write(&path, &json).expect("write chains seed tower json");
                println!(
                    "\nWrote {} ({:.1} KB)",
                    path.display(),
                    json.len() as f64 / 1024.0
                );
            }
            return;
        }

        let mut cfg = SeedConfig::default();
        if let Some(h) = height_arg {
            cfg.target_height = h;
        }
        if let Some(n) = runs_arg {
            cfg.min_runs = n;
            cfg.max_runs = cfg.max_runs.max(n.saturating_mul(2));
        }
        if let Some(m) = max_runs_arg {
            cfg.max_runs = m;
        }
        if let Some(p) = per_floor_arg {
            cfg.max_challengers_per_floor = p;
        }
        if let Some(s) = seed_arg {
            cfg.seed = s;
        }
        if let Some(t) = threads_arg {
            cfg.threads = t;
        }

        let started = Instant::now();
        let (tower, report) = seed_tower(&cfg);
        let elapsed = started.elapsed();

        println!(
            "=== Arena Seed Tower Report ({:.2}s, {} threads, seed {}) ===",
            elapsed.as_secs_f64(),
            cfg.threads,
            cfg.seed
        );
        println!(
            "Height: {} (target {}) | Runs: {} | Fights: {} | Stalls: {}",
            report.height_reached,
            cfg.target_height,
            report.runs_completed,
            report.total_fights,
            report.total_stalls
        );

        println!("\nStrategy Scorecard (every bot plays full strength; no artificial handicapping):");
        println!(
            "{:<12} {:>5} {:>7} {:>6} {:>6} {:>6} {:>6} {:>6} {:>7} {:>7}",
            "Strategy", "Runs", "AvgFlr", "MaxFlr", "F10+%", "F15+%", "Champ", "Boss", "Win%", "Fus/Rn"
        );
        for strat in Strategy::ALL {
            let st = &report.by_strategy[&strat];
            let r = st.runs.max(1) as f64;
            let f = st.total_fights.max(1) as f64;
            println!(
                "{:<12} {:>5} {:>7.2} {:>6} {:>5.1}% {:>5.1}% {:>6} {:>6} {:>6.1}% {:>7.2}",
                strat.name(),
                st.runs,
                st.floor_sum as f64 / r,
                st.max_floor,
                st.reached_f10 as f64 * 100.0 / r,
                st.reached_f15 as f64 * 100.0 / r,
                st.champion_wins,
                st.boss_wins,
                st.total_wins as f64 * 100.0 / f,
                st.fusions_made as f64 / r,
            );
        }

        println!("\nFloor challenger pool counts (Floors 4..={}):", report.height_reached);
        let counts: Vec<String> = report
            .floor_pool_counts
            .iter()
            .map(|(f, c)| format!("F{f}:{c}"))
            .collect();
        println!("  {}", counts.join("  "));

        let pool = HeroPool::default_pool();
        let total_heroes = pool.heroes().len();
        let seen_heroes = report.hero_appearances.len();
        let mut ranked: Vec<(&String, &usize)> = report.hero_appearances.iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));

        println!(
            "\nHero diversity in seeded pool: {seen_heroes}/{total_heroes} distinct heroes appeared"
        );
        let top15: Vec<String> = ranked
            .iter()
            .take(15)
            .map(|(h, c)| format!("{h}({c})"))
            .collect();
        println!("  Top 15: {}", top15.join(", "));

        let unseen: Vec<String> = pool
            .heroes()
            .iter()
            .filter(|h| !report.hero_appearances.contains_key(&h.name))
            .map(|h| format!("{}(T{})", h.name, h.tier))
            .collect();
        if unseen.is_empty() {
            println!("  Unseen heroes: none (100% coverage!)");
        } else {
            println!("  Unseen ({}): {}", unseen.len(), unseen.join(", "));
        }

        println!("\nSample Floor Bosses & Summit Champion:");
        for fl in [4, 8, 12, 16, report.height_reached] {
            if fl <= report.height_reached
                && let Some(boss) = tower.boss(fl)
            {
                let tag = if fl == report.height_reached {
                    "CHAMPION"
                } else {
                    "Boss"
                };
                println!("  Floor {fl:>2} ({tag}): {}", format_team(boss));
            }
        }

        if let Some(path) = out_path {
            let json = tower.to_json().expect("serialize tower");
            let bytes = json.len();
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create output parent dir");
            }
            std::fs::write(&path, json).expect("write seed tower json");
            println!(
                "\nWrote {} ({:.1} KB)",
                path.display(),
                bytes as f64 / 1024.0
            );
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    cli::run();
}

#[cfg(target_arch = "wasm32")]
fn main() {}
