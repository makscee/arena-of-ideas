//! Private saved shops from native pool_eval format 1. See alchemy/first-pool/SHOPS.md.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::Command;
use std::{env, fs};

#[path = "pool_shops/choices.rs"]
mod choices;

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

// One policy per start, in preference order. Bound this illustration search even
// when handed a large file with many committed or exploit policies.
const LIMIT: usize = 32;
fn read_runs(dir: &Path, fingerprint: &str) -> Result<Vec<Record>, Box<dyn std::error::Error>> {
    let mut records = BTreeMap::<u32, Record>::new();
    let rank = |p: &str| match p {
        "rollout" => 3,
        "careful" => 2,
        "simple" => 1,
        _ => 0,
    };
    let mut field = None;
    for (i, line) in BufReader::new(fs::File::open(dir.join("runs.jsonl"))?)
        .lines()
        .enumerate()
    {
        let r: Record = serde_json::from_str(&line?).map_err(|e| format!("line {}: {e}", i + 1))?;
        if r.format != 1
            || r.rules_version != 2
            || r.fingerprint != fingerprint
            || *field.get_or_insert(r.field) != r.field
        {
            return Err(
                format!("line {}: stale roster, wrong format or mixed fields", i + 1).into(),
            );
        }
        if let Some(old) = records.get(&r.index) {
            if old.seed != r.seed || old.opponents != r.opponents {
                return Err(
                    format!("line {}: policies disagree on start or schedule", i + 1).into(),
                );
            }
            if rank(&old.policy) >= rank(&r.policy) {
                continue;
            }
        }
        records.insert(r.index, r);
        if records.len() > LIMIT {
            records.pop_last();
        }
    }
    if records.len() < 3 {
        return Err("need at least three different pool_eval starts".into());
    }
    Ok(records.into_values().collect())
}

fn schedule(record: &Record, tower: &Tower) -> RulesResult<Tower> {
    if record.opponents.len() != tower.floors.len() {
        return Err("wrong schedule length".into());
    }
    let floors = tower
        .floors
        .iter()
        .zip(&record.opponents)
        .map(|(row, &i)| {
            row.get(i)
                .map(|o| vec![o.clone()])
                .ok_or("bad opponent index")
        })
        .collect::<Result<_, _>>()?;
    Ok(Tower { floors })
}

// The browser's previous best is the largest non-fatigue impact on side B,
// credited to the largest contributor (game/src/alchemy/score.rs, proudest).
fn remember(f: &Fight, team: &[Unit], best: &mut (u32, String)) {
    let hit = f
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Slam { kind, hits } if kind != "fatigue" => Some(hits),
            _ => None,
        })
        .flatten()
        .filter(|h| h.unit.starts_with('B'))
        .max_by_key(|h| h.total);
    let Some(h) = hit.filter(|h| h.total > best.0) else {
        return;
    };
    let mut by = BTreeMap::<&str, u64>::new();
    for p in &h.parts {
        if let Some(src) = p.src.as_deref() {
            *by.entry(src).or_default() += u64::from(p.a) * u64::from(p.c);
        }
    }
    if let Some((src, _)) = by.into_iter().max_by_key(|(_, n)| *n) {
        let id = src
            .strip_prefix('A')
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| team.get(i));
        *best = (h.total, id.map(|u| u.id.to_string()).unwrap_or_default());
    }
}

fn inspect(c: &Content, tower: &Tower, r: &Record, picks: &mut choices::Picks) -> RulesResult<()> {
    let selected = schedule(r, tower)?;
    let mut run = Run::new(c, &selected, r.seed);
    let mut seen = BTreeSet::new();
    let mut path = vec![];
    let mut best = (0, String::new());
    for (i, a) in r.actions.iter().enumerate() {
        if !run.legal_actions(c).contains(a) {
            return Err(format!(
                "illegal recorded action {i} on floor {}",
                run.floor
            ));
        }
        seen.extend(run.offers.iter().flatten().map(|o| o.unit.nodes[0].ability));
        if run.fusion.is_none() && (2..=6).contains(&run.floor) {
            let at = choices::Shop {
                c,
                tower,
                r,
                i,
                run: &run,
                path: &path,
                best: &best,
            };
            at.consider(&seen, picks)?;
        }
        let team = (*a == Action::StartFight).then(|| run.team.clone());
        if let Some(f) = run
            .act(c, &selected, a.clone())
            .map_err(|e| format!("action {i}: {e}"))?
        {
            let logged = r.floors.get(path.len()).ok_or("extra fight")?;
            if logged.floor != path.len() + 1 || logged.seed != f.seed || logged.result != f.winner
            {
                return Err(format!("fight mismatch on floor {}", path.len() + 1));
            }
            remember(&f, &team.unwrap(), &mut best);
            path.push(f.winner == Winner::A);
            seen.clear();
        }
    }
    if !run.over
        || path.len() != r.floors.len()
        || run.gold != r.gold
        || run.team != r.team
        || run.won != r.won
        || run.floor != r.floor
        || run.wins != r.wins
        || run.losses != r.losses
        || run.lives != r.lives
    {
        return Err("final run differs from recorded play".into());
    }
    Ok(())
}

// The page hashes Python's JSON serialization of the two *raw strings*, in
// order. Use the same interpreter as alchemy/build.sh, including its escaping.
fn build_id(content: &str, tower: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let out = Command::new("python3")
        .arg("-c")
        .arg(
            r#"
import hashlib,json,sys
data = dict(content=open(sys.argv[1]).read(), tower=open(sys.argv[2]).read())
print(hashlib.sha256(json.dumps(data).encode()).hexdigest()[:12])
"#,
        )
        .arg(content)
        .arg(tower)
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [content, dir, out] = args.as_slice() else {
        return Err("pool_shops CONTENT_JSON EVAL_DIR OUTPUT_DIR".into());
    };
    let dir = Path::new(dir);
    let out = Path::new(out);
    let c = Content::load_trial(&fs::read_to_string(content)?)?;
    let tower_file = dir.join("tower.json");
    let tower = Tower::load(&c, &fs::read_to_string(&tower_file)?)?;
    let records = read_runs(dir, &c.fingerprint())?;
    let field = records[0].field;
    let origin = format!("pool_eval/{field}/");
    if tower.floors.len() != c.floors
        || tower
            .floors
            .iter()
            .flatten()
            .any(|o| !o.origin.strategy.starts_with(&origin))
    {
        return Err("expected the native pool_eval tower for this field".into());
    }
    let build = build_id(content, &tower_file)?;
    let mut picks = choices::Picks::default();
    for r in &records {
        inspect(&c, &tower, r, &mut picks)
            .map_err(|e| format!("{} start {}: {e}", r.policy, r.index))?;
    }
    let mut examples = BTreeMap::new();
    let mut shops = vec![];
    let play = "Play a fresh run first. Then append one of the fragments below to the private game page. Try one line and press Space without other changes. Reload for the other. The next enemy stays hidden. Seeded games leave your regular save alone.";
    let positions = "Count team positions from the front, next to the fight button. Count offer slots from left to right, including gaps. Both start at 1.";
    let limits = "These examples were selected for their results. Each pair faced the same teams from this field in both initiatives. Draws cost a life. Only the immediate fight counts. The comparison gives no credit for saving gold. The saved enemy is outside this sample. After that fight the browser draws opponents from the full tower.";
    let mut guide = format!(
        "# Three shops · {} heroes\n\nRules v{} · roster `{}` · field {field} · build `{build}`\n\n{play}\n\n{positions}\n\n",
        c.heroes.len(),
        c.rules_version,
        c.fingerprint()
    );
    let mut results = String::new();
    for mut pick in picks.finish()? {
        guide.push_str(&pick.instructions);
        results.push_str(&pick.result);
        pick.save["rules_version"] = json!(c.rules_version);
        pick.save["fingerprint"] = json!(c.fingerprint());
        pick.save["build"] = json!(build);
        examples.insert(pick.key, pick.save);
        println!(
            "{}  floor {}  {}",
            pick.key,
            pick.shop["floor"],
            pick.shop["hash"].as_str().unwrap()
        );
        shops.push(pick.shop);
    }
    let report = json!({
        "rules_version":c.rules_version, "fingerprint":c.fingerprint(), "build":build, "field":field,
        "starts_inspected":records.len(),
        "play":play, "positions":positions, "limits":limits,
        "evidence":"Native action, start and tower indices start at 0. Even seed gives player initiative, odd gives enemy initiative. Both lines use the same rows and seeds. A wins, B and draw cost a life. Paired replays share a start and cannot measure balance or reveal the shopper's intent.",
        "shops":shops
    });
    fs::create_dir_all(out)?;
    fs::write(out.join("examples.json"), serde_json::to_vec(&examples)?)?;
    fs::write(out.join("shops.json"), serde_json::to_vec_pretty(&report)?)?;
    fs::write(
        out.join("shops.md"),
        format!("{guide}## After playing\n\n{limits}\n\n{results}"),
    )?;
    Ok(())
}
