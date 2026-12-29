//! Hold both armies fixed. Suppress only the selected notifications on
//! the player's Any Death triggers, never the deaths or their other effects.
//! See theory/expansion/DEATHS.md for the factorial design.
use arena_alchemy::{Ability as A, EventKind as E, Trigger as T, *};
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

fn has(team: &[Unit], kinds: &[A]) -> bool {
    team.iter()
        .flat_map(|u| &u.nodes)
        .any(|n| kinds.contains(&n.ability))
}

fn source(id: &str) -> usize {
    let v = id.as_bytes();
    usize::from(v[0] == b'B') + 2 * usize::from(v[1] == b't')
}

// Use activation events for usage, and count only pending requests
// actually discarded at zero budget for the queue diagnostic.
fn activity(f: &Fight) -> ([usize; 4], [usize; 4]) {
    let mut fired = [0; 4];
    let mut missed = [0; 4]; // Any Death, other allies, enemy, batches with dropped requests
    for e in &f.events {
        match &e.kind {
            E::Trigger {
                unit,
                trigger: T::Anydeath,
                ..
            } if unit.starts_with('A') => {
                let E::Death { unit: id, .. } = &f.events[e.cause.unwrap()].kind else {
                    unreachable!()
                };
                fired[source(id)] += 1;
            }
            E::Spent { dropped } => {
                assert_eq!(e.budget, 0);
                missed[3] += 1;
                for u in dropped {
                    let k = if u.starts_with('B') {
                        2
                    } else if f
                        .units
                        .iter()
                        .any(|a| a.id == *u && a.trigger == Some(T::Anydeath))
                    {
                        0
                    } else {
                        1
                    };
                    missed[k] += 1;
                }
            }
            _ => {}
        }
    }
    (fired, missed)
}

fn replay(c: &mut Content, a: &[Unit], b: &[Unit], s: u32, i: usize) -> Value {
    c.law.probe.component = None;
    let live = fight(c, a, b, s, Log::Full);
    let (fired, missed) = activity(&live);
    let bare = !has(a, &[A::Treant, A::Plague]) && !has(b, &[A::Treant, A::Plague]);
    let mut wins = 0u32;
    let mut draws = 0u32;
    let mut suppressed = [0; 4];
    let mut total_missed = [0; 4];
    for mask in 0u8..16 {
        c.law.probe.component = Some(Component::DeathSources(mask));
        let show = matches!(mask, 0 | 3 | 15);
        let alt = fight(c, a, b, s, if show { Log::Full } else { Log::Result });
        if mask == 15 {
            assert_eq!(alt, live);
        }
        if mask == 3 {
            c.law.probe.component = Some(Component::IgnoreSummonedDeaths);
            assert_eq!(alt, fight(c, a, b, s, Log::Full));
            if bare {
                assert_eq!(live, alt);
            }
            let (v, q) = activity(&alt);
            assert_eq!(v[2..], [0, 0]);
            suppressed = q;
        }
        if mask == 0 {
            let (v, q) = activity(&alt);
            assert_eq!(v, [0; 4]);
            total_missed = q;
        }
        assert!(alt.triggers_per_turn.iter().all(|n| *n <= 10));
        if alt.winner == Winner::A {
            wins |= 1u32 << mask
        }
        if alt.winner == Winner::Draw {
            draws |= 1u32 << mask
        }
    }
    json!({"enemy":i,"seed":s,"fired":fired,"drops":missed,"withoutTokens":suppressed,
        "silent":total_missed,"wins":wins,"draws":draws,
        "b":has(b,&[A::Treant,A::Plague]), "revive":has(b,&[A::Reanimate])})
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert_eq!(
        args.len(),
        5,
        "death_sources CONTENT FIXED_TOWER SAMPLE OUT SEED"
    );
    let mut c = Content::load(&fs::read_to_string(&args[0]).unwrap()).unwrap();
    assert_eq!(c.budget, 10);
    assert!(c.law.probe.component.is_none());
    let t = Tower::load(&c, &fs::read_to_string(&args[1]).unwrap()).unwrap();
    let sample = BufReader::new(fs::File::open(&args[2]).unwrap());
    let mut out = BufWriter::new(fs::File::create(&args[3]).unwrap());
    let round: u32 = args[4].parse().unwrap();
    for line in sample.lines() {
        let Trace { seed, board } = serde_json::from_str(&line.unwrap()).unwrap();
        let Some(Board { team }) =
            board.filter(|x| x.team.iter().any(|u| u.trigger == T::Anydeath))
        else {
            writeln!(out, "{}", json!({"seed":seed,"fights":[]})).unwrap();
            continue;
        };
        let mut rng = Rng(seed ^ round);
        let mut games = vec![];
        for (i, foe) in t.floors[8].iter().enumerate() {
            let z = rng.draw() & !1;
            for s in [z, z | 1] {
                games.push(replay(&mut c, &team, &foe.team, s, i));
            }
        }
        let v = json!({"seed":seed,"fights":games,"a":has(&team,&[A::Treant,A::Plague]),
            "listens":team.iter().any(|u|u.trigger==T::Asummon),
            "revive":has(&team,&[A::Reanimate]),
            "team":team.iter().map(|u|&u.looks).collect::<Vec<_>>()});
        writeln!(out, "{v}").unwrap();
    }
    out.flush().unwrap();
}
