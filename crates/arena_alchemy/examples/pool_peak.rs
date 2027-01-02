//! Replay an observed final-floor combat, including both initiatives.
use arena_alchemy::*;
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let d = PathBuf::from(env::args().nth(1).expect("roster"));
    let c = Content::load_trial(&fs::read_to_string(d.join("content.json"))?)?;
    let phase = env::args().nth(2).unwrap_or_else(|| "confirm".into());
    let first = match (c.rules_version, phase.as_str()) {
        (2, "confirm") => 755800,
        (3, "confirm") => 1215100,
        (3, "reserve") => 1226100,
        _ => return Err("unrecognized frozen study".into()),
    };
    let d = d.join(phase);
    let r: Value = serde_json::from_slice(&fs::read(d.join("peak.json"))?)?;
    assert_eq!(r["fingerprint"], c.fingerprint());
    let field = r["field"]
        .as_u64()
        .unwrap()
        .checked_sub(first)
        .filter(|&i| i < 6)
        .ok_or("peak is outside the six frozen fields")?;
    let t = Tower::load(
        &c,
        &fs::read_to_string(d.join(field.to_string()).join("tower.json"))?,
    )?;
    let a: Vec<Unit> = serde_json::from_value(r["team"].clone())?;
    let b = &t.floors[9][r["opponent"].as_u64().unwrap() as usize].team;
    let seed = r["combat_seed"].as_u64().unwrap() as u32;
    let battle = fight(&c, &a, b, seed, Log::Full);
    assert_eq!(r["peak"], battle.biggest_hit);
    assert_eq!(r["result"], json!(battle.winner));
    let other = fight(&c, &a, b, seed ^ 1, Log::Result);
    fs::write(
        d.join("peak-trace.json"),
        serde_json::to_vec(&json!({"origin":r,"opponent":b,
 "opposite_peak":other.biggest_hit,"opposite_result":other.winner,"fight":battle}))?,
    )?;
    // Build an isolated regression fixture by walking the exact pre-fight shop.
    use std::io::{BufRead, BufReader};
    let reader = BufReader::new(fs::File::open(
        d.join(field.to_string()).join("runs.jsonl"),
    )?);
    for line in reader.lines() {
        let line = line?;
        if !line[..line.len().min(200)].contains("\"policy\":\"rollout\"") {
            continue;
        }
        let item: Value = serde_json::from_str(&line)?;
        if item["index"] != r["index"] {
            continue;
        }
        let chosen = Tower {
            floors: t
                .floors
                .iter()
                .zip(item["opponents"].as_array().unwrap())
                .map(|(row, k)| vec![row[k.as_u64().unwrap() as usize].clone()])
                .collect(),
        };
        let actions: Vec<Action> = serde_json::from_value(item["actions"].clone())?;
        let mut run = Run::new(&c, &chosen, r["seed"].as_u64().unwrap() as u32);
        let mut path = vec![];
        for action in actions {
            if run.floor == 10 && action == Action::StartFight {
                let case = json!({"peak":{"run":run,"path":path,"best":{"hit":0,"unit":""},"top":[],"fingerprint":c.fingerprint(),"rules_version":c.rules_version}});
                let f = run.act(&c, &chosen, action)?.unwrap();
                assert_eq!(f.seed, seed);
                assert_eq!(run.team, a);
                assert_eq!(f.events, battle.events);
                fs::write(d.join("peak-case.json"), serde_json::to_vec(&case)?)?;
                return Ok(());
            }
            if let Some(f) = run.act(&c, &chosen, action)? {
                path.push(f.winner == Winner::A);
            }
        }
    }
    Err("missing peak run".into())
}
