//! Advice about Rob. The enemy profile is built on a separate practice
//! panel and never used by a shopper. See theory/expansion/THEFT.md.
use arena_alchemy::{Ability as A, Trigger as T, *};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    board: Option<Board>,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
}

fn supplies(f: &Fight) -> [bool; 3] {
    let mut flags = [false; 3];
    for e in &f.events {
        if let EventKind::Node {
            targets,
            fizzle: false,
            ..
        } = &e.kind
        {
            for t in targets {
                match &t.effect {
                    Change::Shield { shield } if *shield > 0 && t.unit.starts_with('B') => {
                        flags[0] = true
                    }
                    Change::Strength { strength } if *strength > 0 && t.unit.starts_with('B') => {
                        flags[1] = true
                    }
                    Change::Vitality { vitality } if *vitality > 0 && t.unit.starts_with('B') => {
                        flags[2] = true
                    }
                    _ => {}
                }
            }
        }
    }
    flags
}

fn profile(c: &Content, practice: &Tower, b: &[Unit], seed: u32) -> Value {
    let mut counts = [0usize; 3];
    let mut won = 0;
    let mut rng = Rng(seed ^ 0x9e146611);
    for a in &practice.floors[8] {
        let z = rng.draw() & !1;
        for s in [z, z | 1] {
            let f = fight(c, &a.team, b, s, Log::Full);
            won += usize::from(f.winner == Winner::B);
            for (counter, added) in counts.iter_mut().zip(supplies(&f)) {
                *counter += usize::from(added);
            }
        }
    }
    json!({"tests":2*practice.floors[8].len(),"won":won,"tags":counts})
}

fn first(f: &Fight) -> Option<Value> {
    for e in &f.events {
        if let EventKind::Node {
            ability: A::Rob,
            unit,
            a,
            c,
            targets,
            fizzle: false,
            ..
        } = &e.kind
            && unit.starts_with('A')
        {
            for t in targets {
                if let Change::Rob { rob, what } = &t.effect
                    && *rob > 0
                {
                    let total = a.saturating_mul(*c).min(CAP);
                    assert!(*rob <= total);
                    return Some(json!([what, rob, total, unit, t.unit, e.turn]));
                }
            }
        }
    }
    None
}

fn one(c: &mut Content, tower: &Tower, trace: Trace, salt: u32) -> Value {
    let Trace { seed, board } = trace;
    let Some(Board { team }) = board else {
        return json!({"seed":seed});
    };
    let holders: Vec<_> = team
        .iter()
        .filter(|u| u.nodes.iter().any(|n| n.ability == A::Rob))
        .collect();
    if holders.is_empty() {
        return json!({"seed":seed});
    }
    let start = holders.iter().any(|u| u.trigger == T::Start);
    let death = holders.iter().any(|u| u.trigger == T::Adeath);
    let keys: Vec<_> = team
        .iter()
        .flat_map(|u| &u.nodes)
        .filter(|n| n.ability == A::Rob)
        .map(|n| n.key)
        .collect();
    let linked = links(c, &team)
        .iter()
        .any(|l| keys.contains(&l.node) && matches!(l.trigger, T::Ashield | T::Ahp | T::Apower));
    let mut rng = Rng(seed ^ salt);
    let mut games = Vec::new();
    for foe in &tower.floors[8] {
        let z = rng.draw() & !1;
        for s in [z, z | 1] {
            c.law.probe.component = None;
            let f = fight(c, &team, &foe.team, s, Log::Full);
            let steal = first(&f);
            c.law.probe.component = Some(Component::RobAsHit);
            let control = fight(c, &team, &foe.team, s, Log::Result);
            if steal.is_none() {
                assert_eq!(f.winner, control.winner);
            }
            games.push(json!([s, f.winner, control.winner, steal]));
        }
    }
    c.law.probe.component = None;
    json!({"seed":seed,"start":start,"death":death,"linked":linked,"games":games})
}
fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 6, "theft CONTENT PRACTICE CHECK SAMPLE OUT SALT");
    let mut c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let practice = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let check = Tower::load(&c, &fs::read_to_string(&a[2]).unwrap()).unwrap();
    let mut out = BufWriter::new(fs::File::create(&a[4]).unwrap());
    let salt: u32 = a[5].parse().unwrap();
    assert_eq!(c.law.probe.component, None);
    let tags: Vec<_> = check.floors[8]
        .iter()
        .map(|b| profile(&c, &practice, &b.team, salt))
        .collect();
    writeln!(out, "{}", json!(tags)).unwrap();
    for line in BufReader::new(fs::File::open(&a[3]).unwrap()).lines() {
        let trace = serde_json::from_str(&line.unwrap()).unwrap();
        writeln!(out, "{}", one(&mut c, &check, trace, salt)).unwrap();
    }
}
