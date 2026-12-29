//! Paired choice of a historically available seal and one small formation
//! change. No new draft, target redirection, enemy preview or search over
//! unavailable seals. See theory/expansion/SWAPS.md.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    board: Option<Board>,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
    other: Vec<Option<Unit>>,
}

struct Field {
    foes: Vec<Opponent>,
    seed: u32,
}

impl Field {
    fn new(root: &Path, role: &str, seed: u32) -> Self {
        let mut t: Tower =
            serde_json::from_slice(&fs::read(root.join(format!("{role}.json"))).unwrap()).unwrap();
        Self {
            foes: t.floors.remove(8),
            seed,
        }
    }

    fn wins(&self, c: &Content, team: &[Unit], seed: u32, split: u32) -> [usize; 2] {
        let mut rng =
            Rng(seed.wrapping_mul(0x9e3779b9) ^ self.seed ^ split.wrapping_mul(0x31415927));
        let mut result = [0, 0];
        for foe in &self.foes {
            let z = rng.draw() & !1;
            for (i, total) in result.iter_mut().enumerate() {
                *total += usize::from(
                    fight(c, team, &foe.team, z | i as u32, Log::Result).winner == Winner::A,
                );
            }
        }
        result
    }
}

fn one(c: &Content, fields: &[Field; 3], s: &Trace) -> Value {
    let mut options = Vec::new();
    let mut different = 0;
    let mut legal = 0;
    let mut paired = 0;
    if let Some(b) = &s.board {
        for (i, alt) in b.other.iter().enumerate() {
            let Some(v) = alt else { continue };
            let u = &b.team[i];
            if u.trigger == v.trigger {
                continue;
            }
            different += 1;
            assert_eq!((&u.looks, u.p, u.hp), (&v.looks, v.p, v.hp));
            let mut team = b.team.clone();
            team[i].trigger = v.trigger;
            // Keep every arrow and level where the player put it.
            if team[i].validate(c).is_err() {
                continue;
            }
            legal += 1;
            let swaps: Vec<_> = (1..team.len().saturating_sub(1))
                .filter(|&j| j != i && j + 1 != i)
                .collect();
            if swaps.is_empty() {
                continue;
            }
            paired += 1;
            let mut seats = Vec::new();
            for j in std::iter::once(0).chain(swaps) {
                if j != 0 {
                    team.swap(j, j + 1);
                }
                let near = j > 0 && (j == i + 1 || j + 2 == i);
                let mut blind = team.clone();
                for (k, a) in blind.iter_mut().enumerate() {
                    if k != i {
                        a.trigger = Trigger::X23;
                    }
                }
                let mut context = |field: &Field, group: usize| {
                    team[i].trigger = u.trigger;
                    let old = field.wins(c, &team, s.seed, 0);
                    let placebo = field.wins(c, &team, s.seed, 1);
                    team[i].trigger = v.trigger;
                    let new = field.wins(c, &team, s.seed, 0);
                    let independent = field.wins(c, &team, s.seed, 1);
                    let blank = if group == 0 {
                        Some([u.trigger, v.trigger].map(|t| {
                            blind[i].trigger = t;
                            field.wins(c, &blind, s.seed, 0)
                        }))
                    } else {
                        None
                    };
                    json!({"old":old,"new":new,"independent":independent,"placebo":placebo,"stat":blank})
                };
                let panels: Vec<_> = fields
                    .iter()
                    .enumerate()
                    .map(|(k, f)| context(f, k))
                    .collect();
                seats.push(json!({"j":j,"near":near,"panels":panels}));
                if j != 0 {
                    team.swap(j, j + 1);
                }
            }
            options.push(json!({"unit":i,"looks":u.looks,"a":u.trigger,"b":v.trigger,"same":u.nodes==v.nodes,"seats":seats}));
        }
    }
    json!({"seed":s.seed,"reached":s.board.is_some(),"different":different,"legal":legal,
        "evaluated":paired,"options":options,"sizes":fields.each_ref().map(|f| f.foes.len())})
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 4, "context_swaps CONTENT SAMPLE FIELDS OUT");
    let mut c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    // Clone only the definition; no engine event emits X23.
    assert!(!c.triggers.contains_key(&Trigger::X23));
    c.triggers
        .insert(Trigger::X23, c.triggers[&Trigger::Start].clone());
    let root = Path::new(&a[2]);
    let fields = [("practice", 913753), ("test", 612091), ("check", 501791)]
        .map(|(r, s)| Field::new(root, r, s));
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    for line in BufReader::new(fs::File::open(&a[1]).unwrap()).lines() {
        let s: Trace = serde_json::from_str(&line.unwrap()).unwrap();
        writeln!(out, "{}", one(&c, &fields, &s)).unwrap();
    }
}
