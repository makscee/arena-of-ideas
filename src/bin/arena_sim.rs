//! CLI entrypoint for the headless Core Autobattler Monte Carlo simulation harness (`makscee/games#47`).
//!
//! Usage:
//!   cargo run --release --bin arena_sim -- --runs 400 [--seed 0xA4E00047] [--json] [--json-out FILE] [--no-probe]

use std::env;
use std::fs;
use std::process;

use arena_of_ideas::core_sim::{SimConfig, format_human_summary, simulate_runs};

fn parse_u64_arg(raw: &str) -> Result<u64, String> {
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|e| format!("invalid hex seed '{raw}': {e}"))
    } else {
        raw.parse::<u64>()
            .map_err(|e| format!("invalid seed '{raw}': {e}"))
    }
}

fn main() {
    let mut cfg = SimConfig::default();
    let mut json_stdout = false;
    let mut json_out: Option<String> = None;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--runs" => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!("error: --runs requires a number");
                    process::exit(2);
                });
                cfg.runs = val.parse::<usize>().unwrap_or_else(|e| {
                    eprintln!("error: invalid --runs '{val}': {e}");
                    process::exit(2);
                });
            }
            "--seed" => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!("error: --seed requires a number");
                    process::exit(2);
                });
                cfg.seed = parse_u64_arg(&val).unwrap_or_else(|e| {
                    eprintln!("error: {e}");
                    process::exit(2);
                });
            }
            "--pvp" => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!("error: --pvp requires a number");
                    process::exit(2);
                });
                cfg.pvp_matches_per_round = val.parse::<usize>().unwrap_or_else(|e| {
                    eprintln!("error: invalid --pvp '{val}': {e}");
                    process::exit(2);
                });
            }
            "--json" => json_stdout = true,
            "--json-out" => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!("error: --json-out requires a file path");
                    process::exit(2);
                });
                json_out = Some(val);
            }
            "--no-probe" => cfg.run_graft_probe = false,
            "-h" | "--help" => {
                println!(
                    "arena_sim — Headless Core Autobattler Monte Carlo Simulation Harness\n\n\
                     OPTIONS:\n\
                       --runs <N>         Number of 12-round sprints to simulate (default: 400)\n\
                       --seed <U64>       Deterministic RNG seed (decimal or 0x hex)\n\
                       --pvp <N>          Cross-archetype PvP matches per checkpoint round (default: 600)\n\
                       --json             Print full JSON telemetry to stdout\n\
                       --json-out <PATH>  Write full JSON telemetry to file\n\
                       --no-probe         Skip the 380-pair graft stress probe"
                );
                return;
            }
            other => {
                eprintln!("error: unknown argument '{other}' (try --help)");
                process::exit(2);
            }
        }
    }

    let report = simulate_runs(cfg);

    if let Some(path) = json_out {
        let json = serde_json::to_string_pretty(&report).expect("serialize SimReport");
        fs::write(&path, json).unwrap_or_else(|e| {
            eprintln!("error: failed writing JSON to '{path}': {e}");
            process::exit(1);
        });
    }

    if json_stdout {
        let json = serde_json::to_string_pretty(&report).expect("serialize SimReport");
        println!("{json}");
    } else {
        print!("{}", format_human_summary(&report));
    }
}
