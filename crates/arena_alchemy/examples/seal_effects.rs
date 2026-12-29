//! Explain the three locked, playable seal examples after their confirmation.
//! Match every live score, then replay with one trigger or one allied node absent.
use arena_alchemy::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::{env, fs};
#[path = "choice/comparison.rs"]
#[allow(dead_code)]
mod comparison;
use comparison::{muted, quiet_slot};

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
struct Score {
    n: [usize; 2],
    wins: [usize; 2],
    draws: [usize; 2],
    fired: usize,
}
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
struct Full {
    #[serde(flatten)]
    score: Score,
    first_from: std::collections::BTreeMap<String, usize>,
    own_return: usize,
    fired_after_return_only: usize,
    returned: usize,
    won_without_firing: usize,
}
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
struct Changed {
    #[serde(flatten)]
    score: Score,
    saved: usize,
    lost: usize,
}
fn update(f: &Fight, owner: usize, s: &mut Full) {
    let id = &f.units[owner].id;
    let (mut alive_again, mut before, mut after) = (false, 0, 0);
    for e in &f.events {
        match &e.kind {
            EventKind::Node { targets, .. }
                if targets.iter().any(|t| {
                    t.unit == *id && matches!(t.effect, Change::Summon { revived: true, .. })
                }) =>
            {
                alive_again = true
            }
            EventKind::Trigger { unit, .. } if unit == id => {
                if before + after == 0 {
                    let who = |k: &str| {
                        f.units
                            .iter()
                            .find(|u| u.id == k)
                            .map(|u| u.looks.join("+"))
                            .filter(|v| !v.is_empty())
                            .unwrap_or_else(|| k.into())
                    };
                    let label = match &f.events[e.cause.unwrap()].kind {
                        EventKind::Node {
                            unit,
                            ability,
                            targets,
                            ..
                        } => {
                            if targets.iter().any(|t| {
                                t.unit == *id
                                    && matches!(t.effect, Change::Summon { revived: true, .. })
                            }) {
                                s.own_return += 1;
                            }
                            format!("{} · {:?}", who(unit), ability)
                        }
                        EventKind::Death {
                            killer: Some(k), ..
                        } => format!("{} · kill", who(k)),
                        _ => "other".into(),
                    };
                    *s.first_from.entry(label).or_default() += 1;
                }
                if alive_again { after += 1 } else { before += 1 }
            }
            _ => (),
        }
    }
    assert_eq!(before + after, f.stats[owner].triggers);
    s.score.fired += usize::from(before + after > 0);
    s.fired_after_return_only += usize::from(after > 0 && before == 0);
    s.returned += usize::from(alive_again);
    s.won_without_firing += usize::from(before + after == 0 && f.winner == Winner::A);
}

fn measure(c: &Content, team: &[Unit], owner: usize, opponents: &[Opponent], seed: u32) -> Value {
    let mut silent = team.to_vec();
    let quiet = quiet_slot(c);
    let muted = muted(c, quiet, team[owner].trigger);
    silent[owner].trigger = quiet;
    let mut probes = vec![];
    for (i, u) in team.iter().enumerate() {
        if i == owner {
            continue;
        }
        for node in &u.nodes {
            let mut cfg = c.clone();
            cfg.law.probe.omit_node = Some(node.key);
            probes.push((cfg, i, *node, Changed::default()));
        }
    }
    let mut normal = Full::default();
    let mut blank = Changed::default();
    let mut rng = Rng(seed);
    for opp in opponents {
        let d = rng.draw() & !1;
        for i in [0, 1] {
            let key = d | i as u32;
            let f = fight(c, team, &opp.team, key, Log::Full);
            update(&f, owner, &mut normal);
            let live = f.winner == Winner::A;
            normal.score.n[i] += 1;
            normal.score.wins[i] += usize::from(live);
            normal.score.draws[i] += usize::from(f.winner == Winner::Draw);
            let test = |cfg: &Content, units: &[Unit], state: &mut Changed| {
                let alternate = fight(cfg, units, &opp.team, key, Log::Result);
                let won = alternate.winner == Winner::A;
                state.score.n[i] += 1;
                state.score.wins[i] += usize::from(won);
                state.saved += usize::from(live && !won);
                state.lost += usize::from(!live && won);
                state.score.draws[i] += usize::from(alternate.winner == Winner::Draw);
                state.score.fired += usize::from(alternate.stats[owner].triggers > 0);
            };
            test(&muted, &silent, &mut blank);
            for (p, _, _, s) in &mut probes {
                test(p, team, s)
            }
        }
    }
    assert_eq!(blank.score.fired, 0);
    assert_eq!(
        normal.first_from.values().sum::<usize>(),
        normal.score.fired
    );
    json!({"normal":normal,"silent":blank,"without":probes.iter().map(|(_,i,node,s)|json!({
        "unit":team[*i].looks,"key":node.key,"ability":node.ability,"result":s})).collect::<Vec<_>>()})
}

fn layouts(
    c: &Content,
    tower: &Tower,
    r: &Run,
    entry: &Value,
    checked: &Value,
) -> (usize, Vec<Run>) {
    let pick = &entry["choice"];
    assert_eq!(r.seed, checked["seed"].as_u64().unwrap() as u32);
    assert!(r.fusion.is_none());
    let index = |k: &str| {
        assert_eq!(pick[k], checked[k]);
        pick[k].as_u64().unwrap() as usize
    };
    let (from, into) = (index("from"), index("into"));
    let owner = index("owner");
    let j = index("swap");
    assert!(j > 0 && j + 1 != owner && j != owner);
    let mut rows = vec![];
    for swap in [false, true] {
        let mut group = vec![];
        for trigger in [0, 1] {
            let mut run = r.clone();
            run.act(c, tower, Action::Fuse { from, into }).unwrap();
            if trigger == 1 {
                run.act(c, tower, Action::SwapTrigger).unwrap();
            }
            run.act(c, tower, Action::Seal).unwrap();
            assert_eq!(json!(run.team[owner].trigger), checked["triggers"][trigger]);
            assert_eq!(json!(run.team[owner].nodes), checked["nodes"]);
            assert_eq!(
                json!(run.team.iter().map(|u| &u.looks).collect::<Vec<_>>()),
                checked["team"]
            );
            if swap {
                run.act(c, tower, Action::Reorder { from: j, to: j + 1 })
                    .unwrap();
            }
            group.push(run);
        }
        let mut identical = group[0].clone();
        identical.team[owner].trigger = group[1].team[owner].trigger;
        assert_eq!(identical, group[1]);
        rows.extend(group);
    }
    (owner, rows)
}

/// Only after selecting and confirming the examples. Restore the exact
/// hidden fight from the path, without adding the result to the game.
fn saved(c: &Content, tower: &Tower, entry: Value, checked: Value) -> Value {
    let hidden: Run = serde_json::from_value(entry["run"].clone()).unwrap();
    assert!(hidden.opponent.team.is_empty());
    let actions: Vec<Action> = serde_json::from_value(entry["actions"].clone()).unwrap();
    let r = Run::replay(c, tower, hidden.seed, &actions).unwrap();
    let mut masked = r.clone();
    masked.opponent = hidden.opponent.clone();
    assert_eq!(masked, hidden);
    assert!(!r.opponent.team.is_empty());
    let (owner, rows) = layouts(c, tower, &r, &entry, &checked);
    let mut cases = Vec::new();
    for (i, mut run) in rows.into_iter().enumerate() {
        let f = run.act(c, tower, Action::StartFight).unwrap().unwrap();
        let mut cause = Full::default();
        update(&f, owner, &mut cause);
        cases.push(
            json!({"moved":i>=2,"trigger":run.team[owner].trigger,"winner":f.winner,
            "turns":f.turns,"floor":run.floor,"lives":run.lives,"over":run.over,
            "activations":f.stats[owner].triggers,"ownReturn":cause.own_return>0}),
        );
    }
    json!({"key":entry["key"],"seed":r.seed,"cases":cases})
}

fn study(c: &Content, panels: &[Tower], entry: Value, checked: Value) -> Value {
    let r: Run = serde_json::from_value(entry["run"].clone()).unwrap();
    assert!(r.opponent.team.is_empty());
    let (owner, rows) = layouts(c, &panels[0], &r, &entry, &checked);
    assert_eq!(checked["panels"].as_array().unwrap().len(), panels.len());
    let mut results = vec![];
    for (i, p) in panels.iter().enumerate() {
        let seed = r.seed.wrapping_mul(0x9e3779b9)
            ^ (i as u32 + 2).wrapping_mul(0x31415927)
            ^ (r.floor as u32 * 157);
        let mut cases = vec![];
        for (k, row) in rows.iter().enumerate() {
            let v = measure(c, &row.team, owner, &p.floors[r.floor - 1], seed);
            assert_eq!(v["normal"]["n"][0], checked["panels"][i]["n"]);
            assert_eq!(v["normal"]["wins"], checked["panels"][i]["wins"][k]);
            if k % 2 == 1 {
                let base: &Value = &cases[k - 1];
                assert_eq!(base["silent"]["wins"], v["silent"]["wins"]);
            }
            cases.push(v);
        }
        results.push(cases);
    }
    json!({"key":entry["key"],"seed":r.seed,"panels":results})
}
fn records(path: &str) -> Vec<Value> {
    BufReader::new(fs::File::open(path).unwrap())
        .lines()
        .map(|s| serde_json::from_str(&s.unwrap()).unwrap())
        .collect()
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let exact = args.first().is_some_and(|s| s == "--saved");
    let a = &args[usize::from(exact)..];
    assert!(
        if exact { a.len() == 4 } else { a.len() >= 4 },
        "seal_effects CONTENT CHOSEN VERIFIED PANELS... or seal_effects --saved CONTENT CHOSEN VERIFIED TOWER"
    );
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let panels: Vec<Tower> = a[3..]
        .iter()
        .map(|p| Tower::load(&c, &fs::read_to_string(p).unwrap()).unwrap())
        .collect();
    let a1 = records(&a[1]);
    let a2 = records(&a[2]);
    assert_eq!(a1.len(), a2.len());
    for (entry, checked) in a1.into_iter().zip(a2) {
        let result = if exact {
            saved(&c, &panels[0], entry, checked)
        } else {
            study(&c, &panels, entry, checked)
        };
        println!("{result}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neutral_comparison_preserves_counts() {
        let c = Content::default();
        let t = Tower::default();
        let team = [
            make(&c, 1, c.hero("Fighter").unwrap()),
            make(&c, 2, c.hero("Virus").unwrap()),
        ];
        let q = measure(&c, &team, 0, &t.floors[1], 49001);
        for b in [&q["silent"], &q["without"][0]["result"]] {
            let wins = |r: &Value| {
                r["wins"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap())
                    .sum::<u64>()
            };
            assert_eq!(
                wins(&q["normal"]) + b["lost"].as_u64().unwrap(),
                wins(b) + b["saved"].as_u64().unwrap()
            );
        }
    }
}
