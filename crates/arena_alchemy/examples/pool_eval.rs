//! Private v2 experiment. See pool_eval/FORMAT.md for sampling and replay.
use arena_alchemy::*;
use serde::Serialize;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::{env, fs};

#[path = "pool_eval/audit.rs"]
mod audit;
#[path = "pool_eval/field.rs"]
mod field;
#[path = "pool_eval/shop.rs"]
mod shop;
use audit::{Access, Floor, History};
use field::{Field, stream};
use shop::{Shopper, Visible};

// No Run, tower or evaluation RNG crosses this boundary.
fn visible(run: &Run) -> Visible<'_> {
    Visible {
        floor: run.floor,
        gold: run.gold,
        team: &run.team,
        bench: &run.bench,
        offers: &run.offers,
    }
}

fn visit(
    c: &Content,
    tower: &Tower,
    run: &mut Run,
    mut bot: Shopper,
    mut record: Option<(&mut Access, &mut History, &mut Vec<Action>)>,
) {
    let mut fresh = true;
    for _ in 0..100 {
        if let Some((access, _, _)) = record.as_mut() {
            access.see(c, run, fresh);
        }
        for a in bot.next(visible(run)) {
            if let Some((access, h, actions)) = record.as_mut() {
                access.before(c, h, run, &a);
                actions.push(a.clone());
            }
            if a == Action::StartFight {
                return;
            }
            fresh = a == Action::Reroll;
            let sold = matches!(a, Action::Sell { .. });
            run.act_with_log(c, tower, a, Log::Result)
                .expect("shop decision must be legal");
            if sold && let Some((access, _, _)) = record.as_mut() {
                access.see(c, run, false);
            }
        }
    }
    panic!("shop decision loop on floor {}", run.floor)
}

#[derive(Serialize)]
struct Record<'a> {
    format: u32,
    rules_version: u32,
    fingerprint: &'a str,
    field: u32,
    index: u32,
    policy: &'a str,
    seed: u32,
    opponents: Vec<usize>,
    won: bool,
    floor: usize,
    wins: u32,
    losses: u32,
    lives: u32,
    gold: u32,
    team: Vec<Unit>,
    actions: Vec<Action>,
    floors: Vec<Floor>,
}

fn evaluate<'a>(field: &'a Field, trial: &mut Content, index: u32, policy: &'a str) -> Record<'a> {
    let c = &field.c;
    let seed = stream(field.seed, field::START, index);
    let (tower, opponents) = field.route(index);
    let mut run = Run::new(c, &tower, seed);
    let mut actions = vec![];
    let mut floors = vec![];
    let mut h = History::default();
    while !run.over {
        let n = run.floor;
        let mut access = Access::default();
        let bot = field::shopper(c, policy, &field.practice, index, n);
        visit(
            c,
            &tower,
            &mut run,
            bot,
            Some((&mut access, &mut h, &mut actions)),
        );
        let f = run.act(c, &tower, Action::StartFight).unwrap().unwrap();
        let mut floor = Floor::observe(n, access, &h, &f, &run.team);
        floor.credit(trial, &h, &run.team, &tower.floors[n - 1][0].team);
        floor.common = field.compare(&run.team, index, n);
        floors.push(floor);
    }
    Record {
        format: 1,
        rules_version: c.rules_version,
        fingerprint: &field.fingerprint,
        field: field.seed,
        index,
        policy,
        seed,
        opponents,
        won: run.won,
        floor: run.floor,
        wins: run.wins,
        losses: run.losses,
        lives: run.lives,
        gold: run.gold,
        team: run.team,
        actions,
        floors,
    }
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if !(5..=6).contains(&args.len()) {
        return Err(
            "pool_eval CONTENT_PATH OUT_DIR FIELD_SEED STARTS POLICY_LIST_CSV [COMMON_TOWER_PATH]"
                .into(),
        );
    }
    let dir = Path::new(&args[1]);
    let seed = args[2].parse::<u32>()?;
    let starts = args[3].parse::<u32>()?;
    let policies: Vec<_> = args[4].split(',').map(str::trim).collect();
    for (i, p) in policies.iter().enumerate() {
        if !shop::NAMES.contains(p) || policies[..i].contains(p) {
            return Err(format!(
                "invalid or repeated policy {p:?}, choose from {}",
                shop::NAMES.join(",")
            )
            .into());
        }
    }
    let c = Content::load_trial(&fs::read_to_string(&args[0])?)?;
    fs::create_dir_all(dir)?;
    let field = Field::load(c, dir, seed, args.get(5).map(Path::new))?;
    let mut trial = field.c.clone();
    let mut out = BufWriter::new(fs::File::create(dir.join("runs.jsonl"))?);
    for p in policies {
        let mut wins = 0;
        let mut reached = 0usize;
        for i in 0..starts {
            let r = evaluate(&field, &mut trial, i, p);
            wins += u32::from(r.won);
            reached += r.floor;
            serde_json::to_writer(&mut out, &r)?;
            writeln!(out)?;
        }
        out.flush()?;
        eprintln!(
            "field {seed} {p} clears {wins}/{starts}  mean last floor {:.2}",
            reached as f64 / starts.max(1) as f64
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "pool_eval/tests.rs"]
mod tests;
