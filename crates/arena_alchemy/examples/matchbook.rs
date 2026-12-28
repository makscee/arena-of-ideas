//! Verify a saved shop or battle example with an independent series of fight seeds.
//! Removing a listener is a diagnostic only. Both physical units stay on the board.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::json;
use std::{
    env, fs,
    io::{BufRead, BufReader, BufWriter, Write},
};

#[derive(Deserialize)]
struct Setup {
    team: Vec<Unit>,
    enemy: Vec<Unit>,
}
#[derive(Deserialize)]
struct Team {
    team: Vec<Unit>,
    other: Vec<Option<Unit>>,
}
#[derive(Deserialize)]
struct Line {
    seed: u32,
    board: Option<Team>,
}

// All subsets of the last recorded trigger choice on each fusion. Evaluate
// the same board against unseen teams. No choice uses the foe's identity.
fn variants(c: &Content, source: &str, samples: &str, out: &str, seed: u32, reps: u32) {
    let b: Line = serde_json::from_str(&fs::read_to_string(source).unwrap()).unwrap();
    let t = b.board.unwrap();
    let mut file = BufWriter::new(fs::File::create(out).unwrap());
    let mut choices = vec![];
    for mask in 0..(1 << t.team.len()) {
        let mut team = t.team.clone();
        let mut valid = true;
        for (i, u) in team.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                let Some(v) = &t.other[i] else {
                    valid = false;
                    break;
                };
                assert_eq!((u.id, u.p, u.hp), (v.id, v.p, v.hp));
                assert_ne!(u.trigger, v.trigger);
                *u = v.clone();
            }
            u.validate(c).unwrap();
        }
        if valid {
            choices.push((mask, team))
        }
    }
    for line in BufReader::new(fs::File::open(samples).unwrap()).lines() {
        let z: Line = serde_json::from_str(&line.unwrap()).unwrap();
        if z.seed == b.seed {
            continue;
        }
        let Some(foe) = z.board else { continue };
        let s = seed.wrapping_add(z.seed.wrapping_mul(123_100)) & !1;
        for (mask, team) in &choices {
            let result = check(c, team, &foe.team, s, reps);
            serde_json::to_writer(
                &mut file,
                &json!({"mask":mask,"seed":z.seed,"score":result}),
            )
            .unwrap();
            writeln!(file).unwrap();
        }
    }
}

fn check(c: &Content, team: &[Unit], enemy: &[Unit], seed: u32, reps: u32) -> serde_json::Value {
    let mut won = [0_u32; 2];
    let mut lost = [0_u32; 2];
    let mut slots = 0;
    let mut peak = 0;
    for i in 0..reps * 2 {
        let f = fight(c, team, enemy, seed.wrapping_add(i), Log::Result);
        won[i as usize % 2] += u32::from(f.winner == Winner::A);
        lost[i as usize % 2] += u32::from(f.winner == Winner::B);
        slots += f.triggers_per_turn[0];
        peak = peak.max(f.biggest_hit);
    }
    json!({"wins":won,"lost":lost,"peak":peak,"total":reps*2,"first_turn_uses":slots})
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(
        a.len(),
        6,
        "matchbook CONTENT TEAM_JSON OUTPUT RECORD_SEED SAMPLE_SEED REPS or CONTENT BOARD_LINE OUTPUT SAMPLE_FILE SAMPLE_SEED REPS"
    );
    let mut c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let num = |j: usize| a[j].parse::<u32>().unwrap();
    if a[3].parse::<u32>().is_err() {
        assert!((1..=10000).contains(&num(5)));
        return variants(&c, &a[1], &a[3], &a[2], num(4), num(5));
    }
    let setup: Setup = serde_json::from_str(&fs::read_to_string(&a[1]).unwrap()).unwrap();
    let (replay, seed, reps) = (num(3), num(4), num(5));
    assert_eq!(seed % 2, 0);
    assert!((1..=10000).contains(&reps));
    let (team, enemy) = (setup.team, setup.enemy);
    for row in [&team, &enemy] {
        assert!(!row.is_empty() && row.len() <= c.team_size);
        for u in row {
            u.validate(&c).unwrap();
        }
    }
    let f = fight(&c, &team, &enemy, replay, Log::Full);
    let g = fight(&c, &team, &enemy, replay, Log::Result);
    assert_eq!(f.winner, g.winner);
    assert_eq!(f.stats, g.stats);
    let primary = check(&c, &team, &enemy, seed, reps);
    let quiet = Trigger::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| *t >= Trigger::X0 && !c.triggers.contains_key(t))
        .expect("need spare listener");
    c.triggers
        .insert(quiet, c.triggers[&Trigger::Start].clone());
    let mut masks = Vec::new();
    for j in [0, 1] {
        let side = if j == 0 { &team } else { &enemy };
        for i in 0..side.len() {
            let mut r = side.clone();
            r[i].trigger = quiet;
            let (ours, theirs) = if j == 0 { (&r, &enemy) } else { (&team, &r) };
            let ghost = fight(&c, ours, theirs, replay, Log::Result);
            assert_eq!(
                ghost.stats[if j == 0 { i } else { team.len() + i }].triggers,
                0
            );
            let result = check(&c, ours, theirs, seed, reps);
            masks.push(json!({"unit":format!("{}{}",if j==0{"A"}else{"B"},i+1),"mute":result}));
        }
    }
    let file = BufWriter::new(fs::File::create(&a[2]).unwrap());
    serde_json::to_writer(
        file,
        &json!({"summary":primary,"masks":masks,"fight":f,"team":team,"enemy":enemy}),
    )
    .unwrap();
}
