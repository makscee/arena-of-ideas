//! Reconstruct the recorded encounters without ever calling the shopper.
//! For panel witnesses replace only the chosen floor in the otherwise identical
//! route before Run::new. This exercises the actual hidden opponent draw.
use super::*;
use std::io::{BufRead, BufReader};

fn check(
    c: &Content,
    tower: &Tower,
    control: &mut Content,
    r: &Record,
    o: &Observation,
) -> Result<()> {
    let path = Tower {
        floors: tower
            .floors
            .iter()
            .zip(&r.route)
            .enumerate()
            .map(|(i, (row, &j))| vec![row[if i + 1 == o.floor { o.opponent } else { j }].clone()])
            .collect(),
    };
    let mut run = Run::new(c, &path, r.seed);
    for a in &r.actions {
        assert!(run.legal_actions(c).contains(a), "{a:?} was not available");
        if run.floor == o.floor && a == &Action::StartFight {
            run.validate(c)?;
            let team = run.team.clone();
            for (&key, name) in r.keys.iter().zip(&r.names) {
                let owner = team
                    .iter()
                    .find(|u| u.nodes.iter().any(|n| n.key == key))
                    .unwrap();
                assert!(owner.looks.contains(name));
            }
            let f = run.act(c, &path, a.clone())?.unwrap();
            assert_eq!(f.seed, o.seed);
            assert_eq!(f.winner, o.result);
            assert_eq!(inspect(r.goal, r.keys, &f), o.evidence);
            let enemy = &path.floors[o.floor - 1][0].team;
            control.law.probe.omit_node = Some(r.keys[r.goal.core()]);
            let muted = fight(control, &team, enemy, f.seed, Log::Full);
            assert_eq!(muted.winner, o.muted);
            assert!(inspect(r.goal, r.keys, &muted).events.is_empty());
            return Ok(());
        }
        run.act_with_log(c, &path, a.clone(), Log::Result)?;
    }
    Err("trace ended before its claimed fight".into())
}

pub fn verify(content: &str, tower: &str, dir: &Path) -> Result<()> {
    let c = Content::load_trial(&fs::read_to_string(content)?)?;
    let tower = Tower::load(&c, &fs::read_to_string(tower)?)?;
    let summary: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("summary.json"))?)?;
    assert_eq!(summary["fingerprint"], c.fingerprint());
    let field = summary["field"].as_u64().unwrap() as u32;
    let mut control = c.clone();
    let mut checked = 0;
    let mut panels = 0;
    let mut starts = 0;
    for line in BufReader::new(fs::File::open(dir.join("starts.jsonl"))?).lines() {
        let r: Record = serde_json::from_str(&line?)?;
        starts += 1;
        assert_eq!(r.seed, stream(field, START, r.index));
        let mut rng = Rng(stream(field, ROUTE, r.index));
        assert_eq!(
            r.route,
            tower
                .floors
                .iter()
                .map(|row| rng.index(row.len()))
                .collect::<Vec<_>>()
        );
        let first = r.fights.iter().find(|o| !o.evidence.events.is_empty());
        assert_eq!(r.access.effective, first.map_or(0, |o| o.floor));
        if let Some(o) = first {
            assert!(o.floor <= 7 && r.route[o.floor - 1] == o.opponent);
            check(&c, &tower, &mut control, &r, o)?;
            checked += 1;
        }
        if let Some(o) = &r.first_rematch {
            assert!(
                o.floor <= 7 && r.route[o.floor - 1] != o.opponent && !o.evidence.events.is_empty()
            );
            check(&c, &tower, &mut control, &r, o)?;
            panels += 1;
        }
    }
    let count = |key: &str| {
        summary["goals"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["primary"][key].as_u64().unwrap() + v["alternative"][key].as_u64().unwrap())
            .sum::<u64>()
    };
    assert_eq!(count("starts"), starts);
    assert_eq!(count("effective"), checked);
    eprintln!(
        "Verified {checked} first successes and {panels} first rematch witnesses from {starts} starts, including skipped suppliers."
    );
    Ok(())
}
