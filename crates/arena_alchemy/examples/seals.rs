//! A playable illustration. Evaluate four legal continuations from a visible
//! shop without reading the tower the player is climbing. See SEALS.md.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    run: Run,
}

fn actions(c: &Content, field: &Tower, r: &Run, base: Action) -> Option<(usize, Run, Run)> {
    let mut a = r.clone();
    a.act(c, field, base).unwrap();
    let unit = a.fusion.as_ref().unwrap().unit;
    let mut b = a.clone();
    b.act(c, field, Action::SwapTrigger).unwrap();
    for v in [&mut a, &mut b] {
        v.act(c, field, Action::Seal).unwrap();
        assert!(v.fusion.is_none());
    }
    let mut control = a.team.clone();
    control[unit].trigger = b.team[unit].trigger;
    // The automatic layout can be different under the other trigger.
    // Keep only identical post-seal wiring, stats and position.
    if control != b.team {
        return None;
    }
    Some((unit, a, b))
}

fn scores(c: &Content, team: &[Unit], panel: &Tower, floor: usize, seed: u32) -> [usize; 2] {
    let mut rng = Rng(seed);
    let mut wins = [0, 0];
    for enemy in &panel.floors[floor - 1] {
        let z = rng.draw() & !1;
        for (i, total) in wins.iter_mut().enumerate() {
            *total += usize::from(
                fight(c, team, &enemy.team, z | i as u32, Log::Result).winner == Winner::A,
            );
        }
    }
    wins
}

fn evaluate(c: &Content, panels: &[Tower], r: &Run, filter: Option<&Value>) -> Vec<Value> {
    let mut rows = vec![];
    if r.team.len() < 4 || !(3..=9).contains(&r.floor) {
        return rows;
    }
    assert!(r.opponent.team.is_empty() && r.fusion.is_none() && !r.over);
    for fusion in r.legal_actions(c) {
        let Action::Fuse { from, into } = fusion else {
            continue;
        };
        if from >= BENCH || into >= BENCH || r.team[from].trigger == r.team[into].trigger {
            continue;
        }
        if filter.is_some_and(|x| x["from"] != from || x["into"] != into) {
            continue;
        }
        assert!(r.team[from].battles > 0 && r.team[into].battles > 0);
        let Some((unit, a, b)) = actions(c, &panels[0], r, fusion) else {
            continue;
        };
        for j in 1..a.team.len() - 1 {
            if unit == j || unit == j + 1 || filter.is_some_and(|x| x["swap"] != j) {
                continue;
            }
            if unit.abs_diff(j).min(unit.abs_diff(j + 1)) != 1 {
                continue;
            }
            let mut x = a.clone();
            let mut y = b.clone();
            for run in [&mut x, &mut y] {
                let mut expected = run.team.clone();
                expected.swap(j, j + 1);
                run.act(c, &panels[0], Action::Reorder { from: j, to: j + 1 })
                    .unwrap();
                assert_eq!(run.team, expected);
            }
            let mut numbers = vec![];
            for (p, panel) in panels.iter().enumerate() {
                let round = if filter.is_some() { p + 2 } else { p };
                let seed = r.seed.wrapping_mul(0x9e3779b9)
                    ^ (round as u32).wrapping_mul(0x31415927)
                    ^ (r.floor as u32 * 157);
                let games = [&a, &b, &x, &y].map(|z| scores(c, &z.team, panel, r.floor, seed));
                numbers.push(json!({"n":panel.floors[r.floor-1].len(),"wins":games}));
            }
            rows.push(
                json!({"seed":r.seed,"floor":r.floor,"from":from,"into":into,"owner":unit,"swap":j,
                "triggers":[a.team[unit].trigger,b.team[unit].trigger],
                "team":a.team.iter().map(|u|&u.looks).collect::<Vec<_>>(),
                "nodes":a.team[unit].nodes,"panels":numbers}),
            );
        }
    }
    rows
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 5,
        "seals discover|verify CONTENT INPUT OUT PANEL..."
    );
    assert!(matches!(a[0].as_str(), "discover" | "verify"));
    let c = Content::load(&fs::read_to_string(&a[1]).unwrap()).unwrap();
    let panels: Vec<Tower> = a[4..]
        .iter()
        .map(|path| Tower::load(&c, &fs::read_to_string(path).unwrap()).unwrap())
        .collect();
    let input = BufReader::new(fs::File::open(&a[2]).unwrap());
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    for (index, line) in input.lines().enumerate() {
        let line = line.unwrap();
        let r: Trace = serde_json::from_str(&line).unwrap();
        let pick = if a[0] == "verify" {
            Some(serde_json::from_str::<Value>(&line).unwrap()["choice"].clone())
        } else {
            None
        };
        let changes = evaluate(&c, &panels, &r.run, pick.as_ref());
        if pick.is_some() {
            assert_eq!(changes.len(), 1);
        }
        for mut row in changes {
            row["row"] = json!(index);
            writeln!(out, "{row}").unwrap();
        }
    }
    out.flush().unwrap();
}
