//! Compare two printed levels on exactly the same team. Scavenger at
//! level 7 or 9 adds 3 power and 3 HP on an ordinary Any Death. Only
//! a child can tell the difference on that particular unstacked root.
//! No simulation flags or changes to the playable engine.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::json;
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

// The number travelling through the wire is in the event stream even
// when nothing uses it. Normalize only its label, never the effects.
fn normalize(f: &mut Fight, index: usize, k: usize, level: u32) -> Vec<u32> {
    let a = &mut f.units[index];
    let unit = a.id.clone();
    a.nodes[k].level = 0;
    let mut inherits = vec![];
    for e in &mut f.events {
        if let EventKind::Node {
            unit: id,
            node,
            parent,
            level: n,
            from,
            a,
            ability,
            fizzle,
            ..
        } = &mut e.kind
        {
            if *id != unit {
                continue;
            }
            if *node == k {
                assert_eq!((*ability, *n, from.a, from.c), (Ability::Grow, level, 0, 1));
                assert_eq!(*a, if *fizzle { 0 } else { level });
                *n = 0;
                *a = 0;
            } else if *parent == k as i8 {
                assert_eq!(from.a, level);
                inherits.push(from.a);
            }
        }
    }
    inherits
}

// Keep the first propagation that reaches a successful immediate child.
// Discard earlier attempts which ended on unavailable targets.
fn first_nodes(f: &Fight, slot: usize, k: usize) -> Vec<serde_json::Value> {
    let owner = &f.units[slot].id;
    let mut current = vec![];
    let mut acted = false;
    for e in &f.events {
        match &e.kind {
            EventKind::Trigger { unit, .. } if unit == owner => {
                if acted {
                    break;
                }
                current.clear();
            }
            EventKind::Node {
                unit,
                ability,
                node,
                from,
                level,
                a,
                c,
                targets,
                fizzle,
                parent,
                ..
            } if unit == owner => {
                acted |= *parent == k as i8 && !*fizzle;
                current.push(json!({"turn":e.turn,"ability":ability,"node":node,"level":level,"from":from,"out":[a,c],"targets":targets,"fizzle":fizzle}));
            }
            _ => (),
        }
    }
    if acted { current } else { vec![] }
}

fn replay(
    c: &Content,
    tower: &Tower,
    seed: u32,
    round: u32,
    team: &[Unit],
    i: usize,
) -> serde_json::Value {
    let u = &team[i];
    let k = u
        .nodes
        .iter()
        .position(|a| a.ability == Ability::Grow)
        .unwrap();
    let n = &u.nodes[k];
    assert!(n.level >= 9);
    let children: Vec<_> = u
        .nodes
        .iter()
        .filter(|x| x.parent == k as i8)
        .map(|x| x.ability)
        .collect();
    let direct = u.trigger == Trigger::Anydeath && n.parent == -1 && n.level == 9;
    let group = if direct {
        if children.is_empty() { "leaf" } else { "child" }
    } else if n.level > 9 {
        "stacked"
    } else if n.parent >= 0 {
        "above"
    } else {
        "resealed"
    };
    let mut low = team.to_vec();
    low[i].nodes[k].level -= 2;
    low[i].validate(c).unwrap();
    let mut rng = Rng(seed ^ round);
    let (mut wins, mut better, mut worse, mut tests, mut changed, mut active) = (0, 0, 0, 0, 0, 0);
    let mut rescued = None;
    let mut spoiled = None;
    let mut draw_changes = 0u32;
    for (j, enemy) in tower.floors[8].iter().enumerate() {
        let start = rng.draw() & !1;
        for s in [start, start | 1] {
            let mode = if direct { Log::Full } else { Log::Result };
            let mut high = fight(c, team, &enemy.team, s, mode);
            let mut small = fight(c, &low, &enemy.team, s, mode);
            let good = high.winner == Winner::A;
            let alt = small.winner == Winner::A;
            if direct && good != alt {
                draw_changes +=
                    u32::from(high.winner == Winner::Draw || small.winner == Winner::Draw);
                let witness = if good { &mut rescued } else { &mut spoiled };
                if witness.is_none() {
                    *witness = Some(
                        json!({"opponent":j,"seed":s,"high":high.winner,"low":small.winner,
                       "highNodes":first_nodes(&high,i,k),"lowNodes":first_nodes(&small,i,k)}),
                    );
                }
            }
            if direct {
                let a = normalize(&mut high, i, k, 9);
                let b = normalize(&mut small, i, k, 7);
                assert_eq!(a.is_empty(), b.is_empty());
                active += u32::from(!a.is_empty());
                if a.is_empty() {
                    assert!(
                        high == small,
                        "direct root changed without a child for seed {seed} fight {s}"
                    )
                }
                changed += u32::from(high != small);
            }
            wins += u32::from(good);
            better += u32::from(good && !alt);
            worse += u32::from(!good && alt);
            tests += 1;
        }
    }
    json!({"unit":i,"names":u.looks,"nodes":u.nodes,"trigger":u.trigger,"group":group,
        "children":children,"wins":wins,"better":better,"worse":worse,
        "tests":tests,"active":active,"traceDiff":changed,"rescued":rescued,"spoiled":spoiled,"drawChanges":draw_changes})
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 5, "inherited LIBRARY CHECK TRACE OUT ROUND");
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let owner = c.heroes.iter().find(|h| h.name == "Scavenger").unwrap();
    assert_eq!(
        (owner.trigger, owner.ability, owner.level),
        (Trigger::Anydeath, Ability::Grow, 9)
    );
    assert_eq!(c.abilities[&Ability::Grow].worth, [1, 3]);
    let t = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let traces = BufReader::new(fs::File::open(&a[2]).unwrap());
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    let round: u32 = a[4].parse().unwrap();
    for line in traces.lines() {
        let Trace { seed, board } = serde_json::from_str(&line.unwrap()).unwrap();
        let mut trials = vec![];
        if let Some(b) = board {
            for (i, u) in b.team.iter().enumerate() {
                if u.looks.iter().any(|name| name == "Scavenger") {
                    trials.push(replay(&c, &t, seed, round, &b.team, i));
                }
            }
        }
        writeln!(out, "{}", json!({"seed":seed,"trials":trials})).unwrap();
    }
    out.flush().unwrap();
}
