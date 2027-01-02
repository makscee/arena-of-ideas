//! Same-prefix interventions on private v2 and v3 climbs. See pool_pairs/FORMAT.md.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::{env, fs};

#[path = "pool_pairs/build.rs"]
mod build;
#[path = "pool_pairs/panel.rs"]
mod panel;
#[path = "pool_pairs/report.rs"]
mod report;
#[path = "pool_pairs/sensible.rs"]
mod sensible;
#[path = "pool_pairs/shop.rs"]
mod shop;
#[path = "pool_effects/target.rs"]
mod target;

use panel::{Bank, Panel};
use report::{At, Audit, Margin};

#[derive(Deserialize)]
struct Floor {
    floor: usize,
    seed: u32,
    result: Winner,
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

fn choose_runs(
    input: impl BufRead,
    rules_version: u32,
    fingerprint: &str,
    limit: usize,
) -> RulesResult<Vec<Record>> {
    let mut runs = BTreeMap::<u32, Record>::new();
    let rank = |p: &str| match p {
        "rollout" => 2,
        "careful" => 1,
        _ => 0,
    };
    for (i, line) in input.lines().enumerate() {
        let r: Record = serde_json::from_str(&line.map_err(|e| e.to_string())?)
            .map_err(|e| format!("runs.jsonl line {}: {e}", i + 1))?;
        if r.format != 1 || r.rules_version != rules_version || r.fingerprint != fingerprint {
            return Err(format!(
                "wrong run format or stale content on line {}",
                i + 1
            ));
        }
        if let Some((_, first)) = runs.first_key_value() {
            if r.field != first.field {
                return Err("multiple fields in runs.jsonl".into());
            }
            if rank(&r.policy) > rank(&first.policy) {
                runs.clear();
            } else if r.policy != first.policy {
                continue;
            }
        }
        if runs.insert(r.index, r).is_some() {
            return Err("duplicate policy start".into());
        }
        if runs.len() > limit {
            runs.pop_last();
        }
    }
    if runs.is_empty() {
        return Err("no starts to audit".into());
    }
    Ok(runs.into_values().collect())
}

fn audit_run(
    c: &Content,
    tower: &Tower,
    bank: &Bank,
    r: &Record,
    audit: &mut Audit,
) -> RulesResult<()> {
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
    let mut history = build::History::default();
    let mut trial = c.clone();
    let mut entry = true;
    let mut waiting = false;
    let mut panels = bank.panels(r.field, r.index, 1);
    let mut fights = 0;
    for (action_index, action) in r.actions.iter().enumerate() {
        let at = At {
            start: r.index,
            seed: r.seed,
            floor: run.floor,
            action_index,
        };
        if entry || (waiting && run.fusion.is_none() && run.team.len() < c.team_size) {
            waiting = entry && run.team.len() == c.team_size;
            entry = false;
            shop::audit(c, &run, action, &panels, at, audit);
        }
        history.before(c, &run, action, action_index);
        if *action == Action::StartFight {
            history.inspect(c, &mut trial, &run, &panels, at, audit);
        }
        if let Some(f) = run
            .act_with_log(c, &selected, action.clone(), Log::Result)
            .map_err(|e| format!("action {action_index}: {e}"))?
        {
            let logged = r.floors.get(fights).ok_or("extra fight")?;
            if logged.floor != at.floor || logged.seed != f.seed || logged.result != f.winner {
                return Err(format!("fight mismatch on floor {}", at.floor));
            }
            fights += 1;
            entry = true;
            if !run.over {
                panels = bank.panels(r.field, r.index, run.floor);
            }
        }
    }
    if !run.over
        || fights != r.floors.len()
        || run.gold != r.gold
        || run.team != r.team
        || run.won != r.won
        || run.floor != r.floor
        || run.wins != r.wins
        || run.losses != r.losses
        || run.lives != r.lives
    {
        return Err("final run state differs from the saved trajectory".into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() != 4 {
        return Err("pool_pairs CONTENT_PATH EVAL_DIR TEST_TOWER_PATH MAX_STARTS".into());
    }
    let dir = Path::new(&args[1]);
    let limit = args[3].parse::<usize>()?;
    if limit == 0 {
        return Err("MAX_STARTS must be positive".into());
    }
    let c = Content::load_trial(&fs::read_to_string(&args[0])?)?;
    let fingerprint = c.fingerprint();
    let tower = Tower::load(&c, &fs::read_to_string(dir.join("tower.json"))?)?;
    let test = Tower::load(&c, &fs::read_to_string(&args[2])?)?;
    if tower.floors.len() != c.floors || test.floors.len() != c.floors {
        return Err("tower floor count disagrees with content".into());
    }
    let runs = choose_runs(
        BufReader::new(fs::File::open(dir.join("runs.jsonl"))?),
        c.rules_version,
        &fingerprint,
        limit,
    )?;
    let first = &runs[0];
    let id = format!("pool_eval/{}/", first.field);
    let origins = tower
        .floors
        .iter()
        .flatten()
        .map(|o| &o.origin.strategy)
        .collect::<BTreeSet<_>>();
    if origins
        .iter()
        .any(|o| o.starts_with("pool_eval/") && !o.starts_with(&id))
    {
        return Err("source tower does not belong to the recorded field".into());
    }
    if test
        .floors
        .iter()
        .flatten()
        .any(|o| origins.contains(&o.origin.strategy) || o.origin.strategy.starts_with(&id))
    {
        return Err("test tower must have independent origins".into());
    }
    let bank = Bank::new(&test)?;
    let mut audit = Audit::default();
    for h in &c.heroes {
        audit.heroes.entry(h.name.clone()).or_default();
    }
    for r in &runs {
        audit_run(&c, &tower, &bank, r, &mut audit)
            .map_err(|e| format!("start {} seed {}: {e}", r.index, r.seed))?;
    }
    let mut report = json!(audit);
    if c.rules_version >= 3 {
        for hero in report["heroes"].as_object_mut().unwrap().values_mut() {
            let comparison = hero
                .as_object_mut()
                .unwrap()
                .remove("buy_minus_bank")
                .unwrap();
            hero["buy_minus_pass"] = comparison;
        }
    }
    let fields = test
        .floors
        .iter()
        .flatten()
        .filter_map(|o| {
            o.origin
                .strategy
                .strip_prefix("pool_eval/")?
                .split('/')
                .next()?
                .parse::<u32>()
                .ok()
        })
        .collect::<BTreeSet<_>>();
    report.as_object_mut().unwrap().extend(
        json!({
            "format":1, "rules_version":c.rules_version, "fingerprint":fingerprint,
            "policy":first.policy, "field":first.field, "starts":runs.len(),
            "indices":runs.iter().map(|r| r.index).collect::<Vec<_>>(),
            "test_fields":fields, "panels":bank.sizes(),
            "pass": if c.rules_version >= 3 {"end_visit"} else {"bank_remainder"},
            "gold_carries":c.rules_version < 3
        })
        .as_object()
        .unwrap()
        .clone(),
    );
    fs::write(dir.join("pairs.json"), serde_json::to_vec_pretty(&report)?)?;
    eprintln!(
        "paired {} {} starts, {} decisions, {} fused units",
        runs.len(),
        first.policy,
        audit.shops.decisions,
        audit.building.fused_units
    );
    Ok(())
}
