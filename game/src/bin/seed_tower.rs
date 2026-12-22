//! Generate a realistic development matchmaking tower by simulating full runs
//! of strategy-diverse, combat-rollout-driven bots through the live `Shop`,
//! `Run`, and `Tower` rules.
//!
//! Usage:
//!   cargo run --release --locked -p arena --bin seed_tower -- \
//!     --height 20 --runs 300 --out game/assets/data/seed_tower.json
#[cfg(not(target_arch = "wasm32"))]
mod cli {
    use arena::{
        bot::{SeedConfig, Strategy, seed_tower},
        duel::Unit,
        tier_one::HeroPool,
    };
    use std::{path::PathBuf, time::Instant};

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
        let mut cfg = SeedConfig::default();
        let mut out_path: Option<PathBuf> = None;

        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--height" => {
                    cfg.target_height = args
                        .next()
                        .expect("--height requires a value")
                        .parse()
                        .expect("valid u32 height");
                }
                "--runs" => {
                    let n: usize = args
                        .next()
                        .expect("--runs requires a value")
                        .parse()
                        .expect("valid usize runs");
                    cfg.min_runs = n;
                    cfg.max_runs = cfg.max_runs.max(n.saturating_mul(2));
                }
                "--max-runs" => {
                    cfg.max_runs = args
                        .next()
                        .expect("--max-runs requires a value")
                        .parse()
                        .expect("valid usize max-runs");
                }
                "--per-floor" => {
                    cfg.max_challengers_per_floor = args
                        .next()
                        .expect("--per-floor requires a value")
                        .parse()
                        .expect("valid usize per-floor");
                }
                "--seed" => {
                    cfg.seed = args
                        .next()
                        .expect("--seed requires a value")
                        .parse()
                        .expect("valid u64 seed");
                }
                "--threads" => {
                    cfg.threads = args
                        .next()
                        .expect("--threads requires a value")
                        .parse()
                        .expect("valid usize threads");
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
                         \t--height N      Target tower height (default: 20)\n\
                         \t--runs N        Minimum bot runs to simulate (default: 280)\n\
                         \t--max-runs N    Upper bound on runs if summit climbs slowly (default: 600)\n\
                         \t--per-floor N   Max deduplicated challengers kept per real floor (default: 24)\n\
                         \t--seed N        Deterministic RNG seed (default: 20261222)\n\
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
