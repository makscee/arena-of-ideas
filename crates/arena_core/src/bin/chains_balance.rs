//! Ability Chains balance analyzer, opening/copy-investment experiment runner,
//! and legal 10-floor Tower seeder (`makscee/games#153`, `#162`).
//!
//! Usage:
//!   cargo run --release --locked -p arena_core --bin chains_balance -- baseline [--runs 240] [--openings 400]
//!   cargo run --release --locked -p arena_core --bin chains_balance -- sweep [--runs 160] [--openings 300]
//!   cargo run --release --locked -p arena_core --bin chains_balance -- seed --runs 320 --out game/assets/data/chains_seed_tower_10.json
use arena_core::chains::{
    AbilityColor, ChainEconomy, ChainRoster, ChainSeedConfig, ChainSeedReport, ChainStrategy,
    ChainTowerSeed, ChainUnit, OpeningPolicySummary, PolicyHeadToHead, analyze_openings,
    production_roster, seed_chains_tower,
};
use std::{path::PathBuf, time::Instant};

fn format_chain_team(team: &[ChainUnit]) -> String {
    team.iter()
        .map(|u| {
            let up = if u.upgrades.is_empty() {
                String::new()
            } else {
                format!(" +{:?}", u.upgrades.iter().map(|x| x.ability.short_tag()).collect::<Vec<_>>())
            };
            format!(
                "{}({}/{} {} | {}{})",
                u.display_name(),
                u.power,
                u.health,
                u.condition.label(),
                u.chain_label(),
                up
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn print_seed_report(
    label: &str,
    econ: ChainEconomy,
    roster: &ChainRoster,
    seed: &ChainTowerSeed,
    report: &ChainSeedReport,
    elapsed_s: f64,
) {
    println!("\n======================================================================");
    println!("  {label} ({elapsed_s:.2}s, {} runs, {} fights, {} stalls)", report.runs_completed, report.total_fights, report.total_stalls);
    println!(
        "  Economy: prices={:?} stack={:?} gold={} inc={}-{} (step {}) offers={}-{} tiers={:?} reroll={} sell={}",
        econ.prices,
        econ.stack_prices,
        econ.starting_gold,
        econ.base_income,
        econ.max_income,
        econ.growth_interval,
        econ.base_offers,
        econ.max_offers,
        econ.tier_floors,
        econ.reroll_cost,
        econ.sell_refund,
    );
    println!("======================================================================");

    println!("\n1) Strategy Scorecard (8 legal Ability Chains archetypes):");
    println!(
        "{:<14} {:>4} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6}",
        "Strategy", "Runs", "AvgFlr", "F5+%", "F8+%", "F10%", "Clr%", "Win%", "Fus/R", "AvgTri", "AvgFus", "Path5%"
    );
    for strat in ChainStrategy::ALL {
        let st = &report.by_strategy[&strat];
        let r = st.runs.max(1) as f64;
        let f = st.total_fights.max(1) as f64;
        let avg_tri = if st.first_triple_count > 0 {
            st.first_triple_floor_sum as f64 / st.first_triple_count as f64
        } else {
            0.0
        };
        let avg_fus = if st.first_chosen_fusion_count > 0 {
            st.first_chosen_fusion_floor_sum as f64 / st.first_chosen_fusion_count as f64
        } else {
            0.0
        };
        println!(
            "{:<14} {:>4} {:>6.2} {:>5.1}% {:>5.1}% {:>5.1}% {:>5.1}% {:>5.1}% {:>6.2} {:>6.2} {:>6.2} {:>5.1}%",
            strat.name(),
            st.runs,
            st.floor_sum as f64 / r,
            st.reached_f5 as f64 * 100.0 / r,
            st.reached_f8 as f64 * 100.0 / r,
            st.reached_f10 as f64 * 100.0 / r,
            st.cleared_f10 as f64 * 100.0 / r,
            st.total_wins as f64 * 100.0 / f,
            st.fusions_made as f64 / r,
            avg_tri,
            avg_fus,
            st.triple_or_fused_by_f5 as f64 * 100.0 / r,
        );
    }

    println!(
        "\n2) Ability Diversity across all 10 colors (F10 winners n={}, F8+ n={}, Bosses n=8):",
        report.f10_winner_runs, report.f8_plus_runs
    );
    println!(
        "{:<15} {:>10} {:>10} {:>8} {:>10}",
        "Ability", "F10Win%", "F8+%", "Bosses", "TowerTeams"
    );
    let f10_d = report.f10_winner_runs.max(1) as f64;
    let f8_d = report.f8_plus_runs.max(1) as f64;
    for ab in AbilityColor::ALL {
        let w10 = *report.ability_in_f10_winners.get(&ab).unwrap_or(&0);
        let w8 = *report.ability_in_f8_plus.get(&ab).unwrap_or(&0);
        let bs = *report.ability_in_bosses.get(&ab).unwrap_or(&0);
        let tp = *report.ability_in_tower_pool.get(&ab).unwrap_or(&0);
        println!(
            "{:<15} {:>9.1}% {:>9.1}% {:>8} {:>10}",
            ab.name(),
            w10 as f64 * 100.0 / f10_d,
            w8 as f64 * 100.0 / f8_d,
            bs,
            tp
        );
    }

    let mut top_chains: Vec<(&String, &usize)> = report.winning_chains.iter().collect();
    top_chains.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    println!("\n3) Top Winning Fused Chains (F10 Champion clears):");
    for (sig, cnt) in top_chains.iter().take(15) {
        println!("  {:<22} ({cnt})", sig);
    }

    let mut hero_wr: Vec<(&str, u8, AbilityColor, usize, f64, usize)> = roster
        .heroes
        .iter()
        .map(|h| {
            let (w, n) = report.hero_win_counts.get(&h.name).copied().unwrap_or((0, 0));
            let wr = if n > 0 { w as f64 * 100.0 / n as f64 } else { 0.0 };
            let app = report.hero_appearances.get(&h.name).copied().unwrap_or(0);
            (h.name.as_str(), h.tier, h.ability, n, wr, app)
        })
        .collect();
    hero_wr.sort_by(|a, b| b.4.total_cmp(&a.4));
    let seen_count = report.hero_appearances.len();
    println!(
        "\n4) Hero Win-Rate & Tower Coverage ({seen_count}/{} heroes in 10-floor Tower):",
        roster.heroes.len()
    );
    println!("  Top 10 by fight win rate:");
    for (name, tier, ab, n, wr, app) in hero_wr.iter().take(10) {
        println!(
            "    {:<14} T{} {:<13} win={:>5.1}% (n={:>4}) tower={}",
            name,
            tier,
            ab.name(),
            wr,
            n,
            app
        );
    }
    println!("  Bottom 10 by fight win rate:");
    for (name, tier, ab, n, wr, app) in hero_wr.iter().rev().take(10) {
        println!(
            "    {:<14} T{} {:<13} win={:>5.1}% (n={:>4}) tower={}",
            name,
            tier,
            ab.name(),
            wr,
            n,
            app
        );
    }

    println!("\n5) Seeded 10-Floor Tower Summary (No Ghosts; Floors 1–2 climb-only; Bosses 3–10):");
    for fl in &seed.floors {
        let boss_str = match fl.boss {
            Some(ref b) => format!("[{}] {}", b.bot_name, format_chain_team(&b.team)),
            None => "(climb-only, no boss)".into(),
        };
        println!(
            "  F{:>2} ({:>2} challengers) | Boss: {}",
            fl.floor,
            fl.challengers.len(),
            boss_str
        );
    }
}

fn print_opening_report(summaries: &[OpeningPolicySummary], h2h: &[PolicyHeadToHead]) {
    println!("\n6) Ordinary Random Opening Analysis (uniform draws, no guaranteed triples, no free rerolls):");
    println!(
        "{:<13} {:>4} | {:>6} {:>6} {:>6} {:>6} | {:>6} {:>6} {:>6} {:>6} | {:>6} {:>6} {:>6} {:>6} {:>6} {:>6}",
        "Policy",
        "Runs",
        "MedSee",
        "AvgTri",
        "AvgPos",
        "AvgChs",
        "Tri<=4",
        "Pos<=4",
        "Chs<=4",
        "Chs<=5",
        "F1-4W%",
        "F5+W%",
        "Liv@5",
        "Die<5%",
        "Clr10%",
        "Cpy1-4"
    );
    for s in summaries {
        println!(
            "{:<13} {:>4} | {:>6.1} {:>6.2} {:>6.2} {:>6.2} | {:>5.1}% {:>5.1}% {:>5.1}% {:>5.1}% | {:>5.1}% {:>5.1}% {:>6.2} {:>5.1}% {:>5.1}% {:>6.2}",
            s.policy.name(),
            s.runs,
            s.median_seen_triple,
            s.mean_acquired_triple,
            s.mean_possible_fusion,
            s.mean_chosen_fusion,
            s.acquired_triple_by_f4_pct,
            s.possible_fusion_by_f4_pct,
            s.chosen_fusion_by_f4_pct,
            s.chosen_fusion_by_f5_pct,
            s.f1_f4_win_rate,
            s.f5_f10_win_rate,
            s.mean_lives_at_f5,
            s.died_before_f5_pct,
            s.cleared_f10_pct,
            s.mean_copies_bought_f1_f4,
        );
    }
    println!("\n  Per-floor Win% vs legal Tower (F1..F10) & copies bought F1–F4:");
    for s in summaries {
        let fls: Vec<String> = s
            .floor_win_rates
            .iter()
            .enumerate()
            .map(|(i, w)| format!("F{}:{:>4.1}%", i + 1, w))
            .collect();
        println!(
            "  {:<13} copies(F1-4)={:.2} fus/run={:.2} path@F5={:>5.1}% | {}",
            s.policy.name(),
            s.mean_copies_bought_f1_f4,
            s.mean_fusions_per_run,
            s.visible_build_path_f5_pct,
            fls.join(" ")
        );
    }

    println!("\n  Matched-Seed Head-to-Head (Left vs Right, Win + 0.5*Draw %):");
    for m in h2h {
        let fls: Vec<String> = m
            .per_floor_score_pct
            .iter()
            .enumerate()
            .map(|(i, p)| format!("F{}:{:>4.1}%", i + 1, p))
            .collect();
        println!(
            "  {:<12} vs {:<12} | Early(F1-4)={:>5.1}% Late(F5-10)={:>5.1}% | {}",
            m.left.name(),
            m.right.name(),
            m.early_score_pct,
            m.late_score_pct,
            fls.join(" ")
        );
    }
}

fn run_arm(
    label: &str,
    roster: &ChainRoster,
    econ: ChainEconomy,
    runs: usize,
    openings: usize,
    seed: u64,
    out_path: Option<PathBuf>,
) {
    let t0 = Instant::now();
    let cfg = ChainSeedConfig {
        height: 10,
        min_runs: runs,
        max_runs: runs.saturating_mul(2),
        seed,
        economy: econ,
        ..ChainSeedConfig::default()
    };
    let (tower_seed, seed_report) = seed_chains_tower(roster, &cfg);
    let elapsed = t0.elapsed().as_secs_f64();
    print_seed_report(label, econ, roster, &tower_seed, &seed_report, elapsed);

    if openings > 0 {
        let t1 = Instant::now();
        let (summaries, h2h) =
            analyze_openings(roster, econ, &tower_seed, openings, seed + 10_000, cfg.threads);
        print_opening_report(&summaries, &h2h);
        println!("  (opening analysis elapsed: {:.2}s)", t1.elapsed().as_secs_f64());
    }

    if let Some(path) = out_path {
        let json = tower_seed.to_json().expect("serialize legal ChainTowerSeed");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent dirs");
        }
        std::fs::write(&path, &json).expect("write seed JSON");
        println!(
            "\nWrote legal 10-floor ChainTowerSeed to {} ({:.1} KB)",
            path.display(),
            json.len() as f64 / 1024.0
        );
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "baseline".into());
    let mut runs = 200usize;
    let mut openings = 320usize;
    let mut seed = 0xA11_C4A1_0162u64;
    let mut out_path: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--runs" => runs = args.next().unwrap().parse().unwrap(),
            "--openings" => openings = args.next().unwrap().parse().unwrap(),
            "--seed" => seed = args.next().unwrap().parse().unwrap(),
            "--out" => out_path = Some(PathBuf::from(args.next().unwrap())),
            other => {
                eprintln!("Unknown arg: {other}");
                std::process::exit(2);
            }
        }
    }

    let roster = production_roster();

    match cmd.as_str() {
        "baseline" => {
            run_arm(
                "BASELINE (current ChainEconomy::default)",
                roster,
                ChainEconomy::default(),
                runs,
                openings,
                seed,
                out_path,
            );
        }
        "seed" => {
            run_arm(
                "PRODUCTION 10-FLOOR SEED",
                roster,
                ChainEconomy::default(),
                runs,
                0,
                seed,
                out_path,
            );
        }
        "sweep" => {
            let base = ChainEconomy::default();
            let candidates: Vec<(&str, ChainEconomy)> = vec![
                ("A0_Baseline (5g, 3-6 off, stack 2g, T1/3/5/7)", base),
                (
                    "A1_Offers4 (5g, 4-6 off, stack 2g, T1/3/5/7)",
                    ChainEconomy {
                        base_offers: 4,
                        max_offers: 6,
                        ..base
                    },
                ),
                (
                    "A2_Gold6_Offers4 (6g, inc 6-8, 4-6 off, stack 2g)",
                    ChainEconomy {
                        starting_gold: 6,
                        base_income: 6,
                        max_income: 8,
                        base_offers: 4,
                        max_offers: 6,
                        ..base
                    },
                ),
                (
                    "A3_Stack1g (5g, 3-6 off, stack 1g, T1/3/5/7)",
                    ChainEconomy {
                        stack_prices: [1, 1, 1, 1],
                        ..base
                    },
                ),
                (
                    "A4_Offers4_Stack1g (5g, 4-6 off, stack 1g, T1/3/5/7)",
                    ChainEconomy {
                        base_offers: 4,
                        max_offers: 6,
                        stack_prices: [1, 1, 1, 1],
                        ..base
                    },
                ),
                (
                    "A5_Gold6_Offers4_Stack1g (6g, inc 6-8, 4-6 off, stack 1g)",
                    ChainEconomy {
                        starting_gold: 6,
                        base_income: 6,
                        max_income: 8,
                        base_offers: 4,
                        max_offers: 6,
                        stack_prices: [1, 1, 1, 1],
                        ..base
                    },
                ),
                (
                    "A6_Offers4_Gold6Start (6g start, inc 5-7, 4-6 off, stack 2g)",
                    ChainEconomy {
                        starting_gold: 6,
                        base_offers: 4,
                        max_offers: 6,
                        ..base
                    },
                ),
                (
                    "A7_Offers4_T1358_Stack1g (5g, 4-6 off, stack 1g, T1/3/5/8)",
                    ChainEconomy {
                        base_offers: 4,
                        max_offers: 6,
                        stack_prices: [1, 1, 1, 1],
                        tier_floors: [1, 3, 5, 8],
                        ..base
                    },
                ),
                (
                    "A8_Offers4_Growth2 (5g, inc 5-7, 4-6 off, step 2, stack 2g)",
                    ChainEconomy {
                        base_offers: 4,
                        max_offers: 6,
                        growth_interval: 2,
                        ..base
                    },
                ),
                (
                    "A9_Offers5_Gold6Start (6g start, inc 5-7, 5-6 off, stack 2g)",
                    ChainEconomy {
                        starting_gold: 6,
                        base_offers: 5,
                        max_offers: 6,
                        ..base
                    },
                ),
            ];
            for (label, econ) in candidates {
                run_arm(label, roster, econ, runs, openings, seed, None);
            }
        }
        "tune" => {
            let base = ChainEconomy::default();
            let mut tuned_roster = roster.clone();
            let tweaks: &[(&str, u16, u16, u16)] = &[
                // (name, power, health, strength) — strictly numerical stats/strengths for weak outliers
                ("Keeper", 2, 4, 2),       // Shield 1 -> 2 (was 40.5% win)
                ("Trickster", 3, 5, 1),    // 2/5 -> 3/5 (Swap T1, was 38.7%)
                ("Leech", 2, 5, 2),        // 2/4 -> 2/5 (Feast T2, was 38.6%)
                ("Hypnotist", 3, 5, 2),    // 2/5 Swap 1 -> 3/5 Swap 2 (T3 Swap, was 35.8%)
                ("Sexton", 3, 4, 2),       // 2/4 -> 3/4 (T3 Rebirth, was 36.4%)
                ("Henchman", 2, 4, 2),     // 2/3 BC 1 -> 2/4 BC 2 (T3 BoneCannon, was 37.1%)
                ("Mesmerist", 2, 3, 1),    // 1/2 -> 2/3 (T3 Betray, survives 1-dmg ping)
                ("Fungoid", 2, 6, 2),      // 1/4 -> 2/6 (T4 Summon, was 34.9%)
                ("Bloodthinner", 3, 5, 2), // 2/4 Feast 1 -> 3/5 Feast 2 (T4 Feast donor, was 40.8%)
            ];
            for &(name, pwr, hp, strg) in tweaks {
                let h = tuned_roster
                    .heroes
                    .iter_mut()
                    .find(|h| h.name == name)
                    .expect("hero exists in production roster");
                h.power = pwr;
                h.health = hp;
                h.strength = strg;
            }

            let e_g6_o3 = ChainEconomy {
                starting_gold: 6,
                base_income: 6,
                max_income: 8,
                base_offers: 3,
                max_offers: 6,
                ..base
            };
            let e_g6_o4 = ChainEconomy {
                starting_gold: 6,
                base_income: 6,
                max_income: 8,
                base_offers: 4,
                max_offers: 6,
                ..base
            };
            let e_g6c7_o4 = ChainEconomy {
                starting_gold: 6,
                base_income: 6,
                max_income: 7,
                base_offers: 4,
                max_offers: 6,
                ..base
            };

            let arms: Vec<(&str, &ChainRoster, ChainEconomy)> = vec![
                ("B0_Baseline (5g/5-7, 3-6 off, orig roster)", roster, base),
                ("B1_Gold6_Off3 (6g/6-8, 3-6 off, orig roster)", roster, e_g6_o3),
                ("B2_Gold6_Off4 (6g/6-8, 4-6 off, orig roster)", roster, e_g6_o4),
                ("B3_Gold6Cap7_Off4 (6g/6-7, 4-6 off, orig roster)", roster, e_g6c7_o4),
                ("B4_Gold6Cap7_Off4_TunedRoster (6g/6-7, 4-6 off, tuned)", &tuned_roster, e_g6c7_o4),
                ("B5_Gold6_Off4_TunedRoster (6g/6-8, 4-6 off, tuned)", &tuned_roster, e_g6_o4),
            ];
            for (label, r, econ) in arms {
                run_arm(label, r, econ, runs, openings, seed, None);
            }
        }
        other => {
            eprintln!("Unknown command: {other} (use baseline | sweep | tune | seed)");
            std::process::exit(2);
        }
    }
}
