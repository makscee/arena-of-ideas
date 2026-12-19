//! Headless battle choreography inspector and automated invariant checker.
//!
//! Usage:
//!   cargo run --locked -p arena --bin battle_inspect -- --check
//!   cargo run --locked -p arena --bin battle_inspect -- missiles
//!   cargo run --locked -p arena --bin battle_inspect -- --2024 --json all-heroes
use arena::{
    director::{BattleConfig, BattlePreset, PRESETS},
    tier_one::{self, Slot},
    timeline::{BattleTimeline, Ease, StrikeSpec},
};

fn format_statuses(st: tier_one::Status) -> String {
    let parts: Vec<String> = [
        ("STR", st.strength),
        ("WK", st.weakness),
        ("VIT", st.vitality),
        ("DEC", st.decay),
        ("SHD", st.shield),
        ("EXP", st.expose),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0)
    .map(|(k, n)| format!("{k}:{n}"))
    .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("[{}]", parts.join(","))
    }
}

fn strike_spec(mode_2024: bool) -> StrikeSpec {
    if mode_2024 {
        StrikeSpec {
            anticipation: 0.0,
            lunge: 0.20,
            lunge_ease: Ease::QuartOut,
            advance: 0.20,
            advance_ease: Ease::QuartOut,
            ..StrikeSpec::default()
        }
    } else {
        StrikeSpec::default()
    }
}

fn inspect_preset(
    preset: BattlePreset,
    cfg: BattleConfig,
    mode_2024: bool,
    as_json: bool,
    check_only: bool,
) -> Result<(), Vec<String>> {
    let teams = preset.teams();
    let counts = preset.counts();
    let rounds = tier_one::simulate(&teams, counts, preset.seed);
    let tl = BattleTimeline::compile(&teams, counts, &rounds, strike_spec(mode_2024), cfg);
    let errors = tl.check_invariants(&rounds);

    if as_json {
        let out = serde_json::json!({
            "preset": preset.slug,
            "name": preset.name,
            "mode": if mode_2024 { "2024" } else { "default" },
            "counts": counts,
            "rounds": rounds.len(),
            "total_seconds": tl.total,
            "verdict": tl.verdict(),
            "beats": tl.beats,
            "curves": tl.curves,
            "texts": tl.texts,
            "cues": tl.cues,
            "errors": errors,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
    } else if !check_only {
        println!(
            "=== {} ({}, {}v{}, {:.2}s, {} rounds, {} beats) ===",
            preset.name,
            if mode_2024 { "2024 strike" } else { "default strike" },
            counts[0],
            counts[1],
            tl.total,
            rounds.len(),
            tl.beats.len()
        );
        for beat in &tl.beats {
            let curves = tl.sample_curves(beat.focus);
            let texts = tl.sample_texts(beat.focus);
            let mut units = Vec::new();
            for side in 0..2 {
                for (slot, unit) in teams[side].iter().enumerate().take(counts[side]) {
                    let s = tl.sample_unit(side, slot, beat.focus);
                    let hero = unit
                        .hero
                        .as_ref()
                        .map_or_else(|| "Plain".to_string(), |h| h.name());
                    let st = s.state.stats();
                    let status_str = format_statuses(s.state.status);
                    let state_tag = if !s.visible {
                        "gone".to_string()
                    } else if s.dissolve > 0.01 {
                        format!("dissolve:{:.0}%", s.dissolve * 100.0)
                    } else if !s.alive {
                        "dying".to_string()
                    } else {
                        format!("{}/{}{}", st.power, st.health, status_str)
                    };
                    units.push(format!("{}{}({hero}):{state_tag}", ["L", "R"][side], slot + 1));
                }
            }
            println!(
                "  [{:02}] {:>5.2}..{:>5.2}s (focus {:>5.2}s) {:<24} | fx={} txt={}",
                beat.index,
                beat.start,
                beat.end,
                beat.focus,
                beat.label,
                curves.len(),
                texts.len()
            );
            println!("       {}", units.join("  "));
            if !curves.is_empty() {
                let desc: Vec<String> = curves
                    .iter()
                    .map(|c| {
                        let fmt_slot = |Slot(s, i)| format!("{}{}", ["L", "R"][s], i + 1);
                        format!(
                            "{:?} {}->{} (u={:.2}..{:.2})",
                            c.style,
                            fmt_slot(c.from),
                            fmt_slot(c.to),
                            c.tail_u,
                            c.head_u
                        )
                    })
                    .collect();
                println!("       curves: {}", desc.join(" | "));
            }
        }
        println!("  Verdict: {}", tl.verdict());
        println!(
            "  Invariants: {}",
            if errors.is_empty() {
                "PASS".into()
            } else {
                format!("FAIL ({})", errors.len())
            }
        );
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut check_all = false;
    let mut as_json = false;
    let mut mode_2024 = false;
    let mut config_path: Option<String> = None;
    let mut targets: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => check_all = true,
            "--json" => as_json = true,
            "--2024" => mode_2024 = true,
            "--config" => {
                i += 1;
                config_path = args.get(i).cloned();
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: battle_inspect [--check] [--json] [--2024] [--config battle.json] [preset...]\n\
                     Presets: {}",
                    PRESETS.iter().map(|p| p.slug).collect::<Vec<_>>().join(", ")
                );
                return;
            }
            other => targets.push(other.to_lowercase()),
        }
        i += 1;
    }

    let cfg = if let Some(path) = config_path {
        let src = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            eprintln!("Failed to read {path}: {e}");
            std::process::exit(2);
        });
        BattleConfig::from_json(&src).unwrap_or_else(|e| {
            eprintln!("Invalid battle config {path}: {e}");
            std::process::exit(2);
        })
    } else {
        BattleConfig::default()
    };

    if check_all && targets.is_empty() {
        let mut total_failures = 0;
        for m2024 in [false, true] {
            let mode = if m2024 { "2024" } else { "default" };
            for preset in PRESETS {
                match inspect_preset(preset, cfg, m2024, false, true) {
                    Ok(()) => println!("PASS  {:<12} ({mode})", preset.slug),
                    Err(errs) => {
                        total_failures += errs.len();
                        eprintln!("FAIL  {:<12} ({mode}):", preset.slug);
                        for e in errs {
                            eprintln!("  - {e}");
                        }
                    }
                }
            }
        }
        if total_failures > 0 {
            eprintln!("Invariant check failed with {total_failures} error(s).");
            std::process::exit(1);
        }
        println!("All {} preset/mode timelines passed every choreography invariant.", PRESETS.len() * 2);
        return;
    }

    let selected: Vec<BattlePreset> = if targets.is_empty() {
        PRESETS.to_vec()
    } else {
        targets
            .iter()
            .map(|t| {
                PRESETS
                    .iter()
                    .copied()
                    .find(|p| p.slug == t || p.name.to_lowercase() == *t)
                    .unwrap_or_else(|| {
                        eprintln!(
                            "Unknown preset '{t}'. Valid: {}",
                            PRESETS.iter().map(|p| p.slug).collect::<Vec<_>>().join(", ")
                        );
                        std::process::exit(2);
                    })
            })
            .collect()
    };

    let mut failed = false;
    for preset in selected {
        if let Err(errs) = inspect_preset(preset, cfg, mode_2024, as_json, false) {
            failed = true;
            for e in errs {
                eprintln!("INVARIANT ERROR ({}): {e}", preset.slug);
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
