//! A child may target an opponent. Check the recipient of Grow on both sides.
//! Reproduce each signal contrast at the individual fight, including null controls.
use arena_alchemy::{Ability as A, Component, EventKind as E, Trigger as T, *};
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

fn present(u: &[Unit], t: T) -> bool {
    u.iter().any(|a| a.trigger == t)
}

fn recipients(f: &Fight) -> (bool, bool, [u32; 2], [u32; 2]) {
    let (mut home, mut foreign) = (false, false);
    let mut own = [0; 2];
    let mut enemy = [0; 2];
    for e in &f.events {
        match &e.kind {
            E::Node {
                unit,
                ability: A::Grow,
                fizzle: false,
                targets,
                ..
            } if unit.starts_with('A') => {
                home |= targets.iter().any(|t| t.unit.starts_with('A'));
                foreign |= targets.iter().any(|t| t.unit.starts_with('B'));
            }
            E::Trigger { unit, trigger, .. } if matches!(trigger, T::Ahp | T::Apower) => {
                let Some(k) = e.cause else { continue };
                let E::Node {
                    unit: source,
                    ability: A::Grow,
                    targets,
                    ..
                } = &f.events[k].kind
                else {
                    continue;
                };
                if !source.starts_with('A') {
                    continue;
                }
                let i = usize::from(*trigger == T::Apower);
                let ally = unit.starts_with('A');
                assert!(targets.iter().any(|t| t.unit.starts_with('A') == ally));
                if ally {
                    own[i] += 1;
                } else {
                    enemy[i] += 1;
                }
            }
            _ => (),
        }
    }
    (home, foreign, own, enemy)
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 5, "CONTENT CHECK SAMPLE OUT SEED");
    let mut c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let sample = BufReader::new(fs::File::open(&a[2]).unwrap());
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    let round: u32 = a[4].parse().unwrap();
    for line in sample.lines() {
        let Trace { seed, board } = serde_json::from_str(&line.unwrap()).unwrap();
        let Some(Board { team }) = board.filter(|b| {
            b.team
                .iter()
                .flat_map(|u| &u.nodes)
                .any(|n| n.ability == A::Grow)
        }) else {
            writeln!(out, "{}", json!({"seed":seed,"n":0})).unwrap();
            continue;
        };
        let mut rng = Rng(seed ^ round);
        let mut masks = [0u32; 16];
        let mut target = [0u32; 4];
        let mut hears = [[0u32; 2]; 2];
        let mut possible = [[0u32; 3]; 4];
        let mut neither = [0u32; 2];
        let mut changes = Vec::new();
        for (i, foe) in t.floors[8].iter().enumerate() {
            let z = rng.draw() & !1;
            let active = |us: &[Unit]| present(us, T::Ahp) || present(us, T::Apower);
            let who = usize::from(active(&team)) + 2 * usize::from(active(&foe.team));
            for x in [z, z | 1] {
                let mut wins = 0;
                let mut affected = [false; 4];
                let mut responses = [[0u32; 2]; 4];
                for k in 0..4 {
                    c.law.probe.component = if k == 3 {
                        None
                    } else {
                        Some(Component::GrowSignals {
                            hp: k == 1,
                            power: k == 2,
                        })
                    };
                    let f = fight(&c, &team, &foe.team, x, Log::Full);
                    let (us, them, own, opposing) = recipients(&f);
                    affected[k] = them;
                    responses[k] = opposing;
                    if f.winner == Winner::A {
                        wins |= 1 << k;
                    }
                    if k == 3 {
                        target[usize::from(us) + 2 * usize::from(them)] += 1;
                        for b in 0..2 {
                            hears[0][b] += own[b];
                            hears[1][b] += opposing[b];
                        }
                    }
                    if k & 1 == 0 {
                        assert_eq!(own[0] + opposing[0], 0);
                    }
                    if k & 2 == 0 {
                        assert_eq!(own[1] + opposing[1], 0);
                    }
                }
                masks[wins] += 1;
                possible[who][0] += 1;
                possible[who][1] += u32::from(wins & 9 == 8);
                possible[who][2] += u32::from(wins & 9 == 1);
                for (j, ear) in [T::Ahp, T::Apower].into_iter().enumerate() {
                    if present(&team, ear) {
                        continue;
                    }
                    let other = present(&foe.team, ear);
                    if !other {
                        neither[j] += 1;
                    }
                    for low in [0, 2 - j] {
                        let high = low + 1 + j;
                        if (wins >> low) & 1 == (wins >> high) & 1 {
                            continue;
                        }
                        // An enemy listener alone can consume the missing event.
                        assert!(other && affected[high] && affected[low]);
                        changes.push(json!({"foe":i,"side":x&1,"signal":j,"on":high,"off":low,
                            "battleSeed":x,"enemyFires":responses[high][j],"won":(wins>>high)&1}));
                    }
                }
            }
        }
        writeln!(out,"{}",json!({"seed":seed,"n":2*t.floors[8].len(),
            "masks":masks,"targets":target,"possible":possible,"hears":hears,"neither":neither,"changes":changes})).unwrap();
    }
}
