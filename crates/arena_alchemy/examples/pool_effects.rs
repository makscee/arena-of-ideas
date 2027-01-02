//! Replay recorded v2 and v3 climbs, without running a shopper. See pool_effects/FORMAT.md.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::{env, fs};

#[path = "pool_effects/events.rs"]
mod events;
#[path = "pool_effects/observed.rs"]
mod observed;
#[path = "pool_effects/target.rs"]
mod target;
#[cfg(test)]
#[path = "pool_effects/tests.rs"]
mod tests;

#[derive(Deserialize)]
struct Floor {
    floor: usize,
    seed: u32,
    result: Winner,
    turns: u32,
    budget: u32,
    spent: usize,
}

#[derive(Deserialize)]
struct Record {
    format: u32,
    rules_version: u32,
    fingerprint: String,
    field: u32,
    policy: String,
    index: u32,
    seed: u32,
    opponents: Vec<usize>,
    actions: Vec<Action>,
    floors: Vec<Floor>,
    won: bool,
    floor: usize,
    wins: u32,
    losses: u32,
    lives: u32,
    gold: u32,
    team: Vec<Unit>,
}

#[derive(Serialize)]
struct Example {
    seed: u32,
    index: u32,
    floor: usize,
}

#[derive(Default, Serialize)]
struct Counts {
    starts: u64,
    clears: u64,
    fights: u64,
    example: Option<Example>,
    first_floor: BTreeMap<usize, u64>,
}

#[derive(Default, Serialize)]
struct Policy {
    runs: u64,
    clears: u64,
    fights: u64,
    all: events::Budget,
    opening: events::Budget,
    late: events::Budget,
    effects: BTreeMap<&'static str, Counts>,
    amounts: BTreeMap<&'static str, u64>,
}

fn replay(c: &Content, tower: &Tower, r: &Record, out: &mut Policy) -> RulesResult<()> {
    if r.opponents.len() != c.floors {
        return Err("wrong schedule length".into());
    }
    let floors = tower
        .floors
        .iter()
        .zip(&r.opponents)
        .map(|(row, &i)| {
            row.get(i)
                .map(|o| vec![o.clone()])
                .ok_or("bad opponent index")
        })
        .collect::<Result<_, _>>()?;
    let selected = Tower { floors };
    let mut run = Run::new(c, &selected, r.seed);
    let mut seen = BTreeSet::new();
    let mut floor = 0;
    for (i, action) in r.actions.iter().enumerate() {
        let Some(f) = run
            .act(c, &selected, action.clone())
            .map_err(|e| format!("action {i}: {e}"))?
        else {
            continue;
        };
        let logged = r.floors.get(floor).ok_or("extra fight")?;
        floor += 1;
        if logged.floor != floor
            || logged.seed != f.seed
            || logged.result != f.winner
            || logged.turns != f.turns
            || logged.budget != f.budget
            || logged.spent
                != f.triggers_per_turn
                    .iter()
                    .filter(|&&n| n >= f.budget)
                    .count()
        {
            return Err(format!("fight mismatch on floor {floor}"));
        }
        out.fights += 1;
        let mut found = events::inspect(c, &f, floor, out);
        found.extend(observed::inspect(c, &f, &mut out.amounts));
        for (name, occurred) in found {
            let counts = out.effects.entry(name).or_default();
            if occurred {
                counts.fights += 1;
                if seen.insert(name) {
                    counts.starts += 1;
                    *counts.first_floor.entry(floor).or_default() += 1;
                    counts.clears += u64::from(r.won);
                    counts.example.get_or_insert(Example {
                        seed: r.seed,
                        index: r.index,
                        floor,
                    });
                }
            }
        }
    }
    if !run.over
        || floor != r.floors.len()
        || run.floor != r.floor
        || run.won != r.won
        || run.wins != r.wins
        || run.losses != r.losses
        || run.lives != r.lives
        || run.gold != r.gold
        || run.team != r.team
    {
        return Err("final run differs from recorded play".into());
    }
    out.runs += 1;
    out.clears += u64::from(r.won);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [content, dir] = args.as_slice() else {
        return Err("pool_effects CONTENT_JSON EVAL_DIR".into());
    };
    let dir = Path::new(dir);
    let c = Content::load_trial(&fs::read_to_string(content)?)?;
    let fingerprint = c.fingerprint();
    let tower = Tower::load(&c, &fs::read_to_string(dir.join("tower.json"))?)?;
    let mut policies = BTreeMap::<String, Policy>::new();
    let mut field = None;
    let mut schedules = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let input = BufReader::new(fs::File::open(dir.join("runs.jsonl"))?);
    for (i, line) in input.lines().enumerate() {
        let r: Record = serde_json::from_str(&line?).map_err(|e| format!("line {}: {e}", i + 1))?;
        if field.is_none() {
            let origin = format!("pool_eval/{}/", r.field);
            if tower.floors.len() != c.floors
                || tower
                    .floors
                    .iter()
                    .flatten()
                    .any(|o| !o.origin.strategy.starts_with(&origin))
            {
                return Err("expected the native pool_eval tower for this field".into());
            }
            field = Some(r.field);
        }
        if r.format != 1
            || r.rules_version != c.rules_version
            || r.fingerprint != fingerprint
            || field != Some(r.field)
        {
            return Err(
                format!("line {}: stale roster, wrong format or mixed fields", i + 1).into(),
            );
        }
        if !seen.insert((r.policy.clone(), r.index)) {
            return Err(format!("line {}: duplicate policy start", i + 1).into());
        }
        let (seed, opponents) = schedules
            .entry(r.index)
            .or_insert_with(|| (r.seed, r.opponents.clone()));
        if *seed != r.seed || *opponents != r.opponents {
            return Err(format!("line {}: inconsistent seed or schedule", i + 1).into());
        }
        replay(
            &c,
            &tower,
            &r,
            policies.entry(r.policy.clone()).or_default(),
        )
        .map_err(|e| format!("{} start {}: {e}", r.policy, r.index))?;
    }
    let field = field.ok_or("no recorded starts")?;
    let report = serde_json::json!({
        "format": 1, "rules_version": c.rules_version, "fingerprint": fingerprint,
        "field": field, "policies": policies
    });
    fs::write(
        dir.join("effects.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(())
}
