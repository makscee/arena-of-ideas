//! Test a component already in a ninth-floor team against a common field.
//! No changes to the draft, enemy choice, team order or random seeds.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};
#[path = "choice/comparison.rs"]
mod comparison;
use comparison::*;

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    board: Option<Board>,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
}

// One half of the practice sample nominates a pivotal unit. The other
// half tests the loss of that exact trigger. Every matchup has two leads.
fn classify(c: &Content, practice: &[Opponent], enemy: &[Unit]) -> Value {
    let picks = panel(practice.len(), 48, 15034117 + 8 * 717);
    assert_eq!(picks.len(), 48, "use a full practice panel");
    let quiet = quiet_slot(c);
    let mut regular = [0; 2];
    let mut seen = [0usize; 3];
    for (i, &(j, s)) in picks.iter().enumerate() {
        for seed in [s, s | 1] {
            let f = fight(
                c,
                &practice[j].team,
                enemy,
                seed,
                if i < 16 { Log::Full } else { Log::Result },
            );
            regular[i / 24] += i32::from(f.winner == Winner::B);
            if i < 16 {
                for (n, v) in seen.iter_mut().zip(habits(&f)) {
                    *n += usize::from(v)
                }
            }
        }
    }
    let off = |k: usize, x: usize| {
        let config = muted(c, quiet, enemy[k].trigger);
        let mut team = enemy.to_vec();
        team[k].trigger = quiet;
        let mut wins = 0;
        for &(j, s) in &picks[24 * x..24 * (x + 1)] {
            for seed in [s, s | 1] {
                wins += i32::from(
                    fight(&config, &practice[j].team, &team, seed, Log::Result).winner == Winner::B,
                );
            }
        }
        wins
    };
    let pivot = (0..enemy.len()).min_by_key(|&k| off(k, 0)).unwrap();
    let loss = regular[1] - off(pivot, 1);
    let w = regular.iter().sum::<i32>();
    json!({"habit":seen.map(|v|v>=16),"counts":seen,"wins":w,"band":(w/32).min(2),
        "slot":pivot,"trigger":enemy[pivot].trigger,"confirmed":loss*10>=48,"drop":loss})
}

fn seeds(round: u32, seed: u32, len: usize) -> Vec<u32> {
    let mut rng = Rng(seed ^ round);
    (0..len).map(|_| rng.draw() & !1).collect()
}
fn compete(c: &Content, team: &[Unit], check: &[Opponent], rolls: &[u32]) -> String {
    let mut out = String::with_capacity(check.len() * 2);
    for (enemy, &s) in check.iter().zip(rolls) {
        for seed in [s, s | 1] {
            let f = fight(c, team, &enemy.team, seed, Log::Result);
            out.push(match f.winner {
                Winner::A => 'W',
                Winner::B => 'L',
                Winner::Draw => 'D',
            });
        }
    }
    out
}
fn bonus(team: &[Unit], i: usize) -> Vec<Unit> {
    let mut alt = team.to_vec();
    alt[i].p += 2;
    alt[i].hp += 2;
    alt
}

fn score(c: &Content, r: &Trace, check: &[Opponent], round: u32) -> Value {
    let Some(b) = &r.board else {
        return json!({"seed":r.seed});
    };
    let team = &b.team;
    let rolls = seeds(round, r.seed, check.len());
    let live = compete(c, team, check, &rolls);
    let quiet = quiet_slot(c);
    let mut results = vec![];
    for (k, u) in team.iter().enumerate() {
        let boost = bonus(team, k);
        // Only a unique original listener gets trigger credit. It may now
        // run other heroes' abilities. Record this separately from payload.
        if let Some(h) = listener(c, u) {
            let mut off = team.clone();
            let config = muted(c, quiet, u.trigger);
            off[k].trigger = quiet;
            results.push(json!({"hero":h,"slot":k,"kind":"trigger",
                "off":compete(&config,&off,check,&rolls),
                "boost":compete(&config,&bonus(&off,k),check,&rolls)}));
        }
        for n in &u.nodes {
            let h = author(c, u, n.ability);
            let mut config = c.clone();
            config.law.probe.omit_node = Some(n.key);
            results.push(
                json!({"hero":h,"slot":k,"kind":"ability","node":n.key,"level":n.level,
                "off":compete(&config,team,check,&rolls),
                "boost":compete(&config,&boost,check,&rolls)}),
            );
        }
    }
    json!({"seed":r.seed,"live":live,"parts":results})
}

/// Produce replayable event logs for one measured match on request.
fn exhibit(c: &Content, r: &Trace, check: &[Opponent], round: u32, request: &[String]) -> Value {
    let team = &r.board.as_ref().unwrap().team;
    let i: usize = request[0].parse().unwrap();
    let j: usize = request[2].parse().unwrap();
    let side: u32 = request[3].parse().unwrap();
    assert!(side <= 1);
    let seed = seeds(round, r.seed, check.len())[j] | side;
    let foe = &check[j].team;
    let mut config = c.clone();
    let mut off = team.clone();
    if request[1] == "trigger" {
        let q = quiet_slot(c);
        assert!(listener(c, &team[i]).is_some());
        config = muted(c, q, team[i].trigger);
        off[i].trigger = q;
    } else {
        let key = request[1].parse().unwrap();
        assert!(off[i].nodes.iter().any(|n| n.key == key));
        config.law.probe.omit_node = Some(key);
    }
    let live = fight(c, team, foe, seed, Log::Full);
    let removed = fight(&config, &off, foe, seed, Log::Full);
    let boost = fight(&config, &bonus(&off, i), foe, seed, Log::Full);
    json!({"seed":r.seed,"fight":seed,"team":team,"foe":foe,"slot":i,"part":request[1],
        "live":live,"off":removed,"boost":boost})
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        matches!(a.len(), 7 | 12),
        "coverage CONTENT PRACTICE CHECK SOURCE DEST ROUND JOBS [SEED UNIT NODE_OR_trigger ENEMY SIDE]"
    );
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let tower = |path: &str| Tower::load(&c, &fs::read_to_string(path).unwrap()).unwrap();
    let practice = &tower(&a[1]).floors[8];
    let check = &tower(&a[2]).floors[8];
    let rows = BufReader::new(fs::File::open(&a[3]).unwrap())
        .lines()
        .map(|s| serde_json::from_str::<Trace>(&s.unwrap()).unwrap())
        .collect::<Vec<_>>();
    let round = a[5].parse().unwrap();
    let jobs = a[6].parse().unwrap();
    let mut out = BufWriter::new(fs::File::create(&a[4]).unwrap());
    if a.len() == 12 {
        let seed: u32 = a[7].parse().unwrap();
        let r = rows.iter().find(|r| r.seed == seed).unwrap();
        serde_json::to_writer(&mut out, &exhibit(&c, r, check, round, &a[8..])).unwrap();
    } else {
        let groups = parallel_map(check, jobs, |o| classify(&c, practice, &o.team));
        serde_json::to_writer(&mut out, &json!({"profiles":groups})).unwrap();
        writeln!(out).unwrap();
        for row in parallel_map(&rows, jobs, |r| score(&c, r, check, round)) {
            serde_json::to_writer(&mut out, &row).unwrap();
            writeln!(out).unwrap();
        }
    }
    out.flush().unwrap();
}
