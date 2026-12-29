//! Replay nominated answers on fresh seeds, switching sides as well as
//! initiative. Repeat after suppressing only the nominated listener.
//! The disabled run is a diagnostic. Both original teams are legal.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::io::{BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    boards: Vec<Sample>,
}
#[derive(Deserialize)]
struct Sample {
    board: Board,
    pivotal: usize,
    seed: u32,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
}
#[derive(Serialize, Default)]
struct Reply {
    source: u32,
    target: u32,
    live: [u32; 2],
    quiet: [u32; 2],
    draws: [u32; 2],
    per_side: u32,
}

fn check(c: &Content, a: &Sample, b: &Sample, quiet: Trigger, rounds: u32) -> Reply {
    let mut silent = a.board.team.clone();
    silent[a.pivotal].trigger = quiet;
    let mut result = Reply {
        source: a.seed,
        target: b.seed,
        per_side: 2 * rounds,
        ..Default::default()
    };
    let mut rng = Rng(1_210_305_071 ^ a.seed.rotate_left(11) ^ b.seed.rotate_right(3));
    for side in 0..2 {
        for _ in 0..rounds {
            let start = rng.draw() & !1;
            for coin in [0, 1] {
                let one = |team: &[Unit]| {
                    if side == 0 {
                        (
                            fight(c, team, &b.board.team, start | coin, Log::Result).winner,
                            Winner::A,
                        )
                    } else {
                        (
                            fight(c, &b.board.team, team, start | coin, Log::Result).winner,
                            Winner::B,
                        )
                    }
                };
                let (won, who) = one(&a.board.team);
                result.live[side] += u32::from(won == who);
                result.draws[side] += u32::from(won == Winner::Draw);
                result.quiet[side] += u32::from(one(&silent).0 == who);
            }
        }
    }
    result
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert!(
        args.len() == 5,
        "answers CONTENT DUELS REQUESTS OUTPUT ROUNDS"
    );
    let mut c = Content::load(&fs::read_to_string(&args[0]).unwrap()).unwrap();
    let quiet = Trigger::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| *t >= Trigger::X0 && !c.triggers.contains_key(t))
        .expect("need spare quiet listener");
    c.triggers
        .insert(quiet, c.triggers[&Trigger::Start].clone());
    let t: Trace =
        serde_json::from_reader(BufReader::new(fs::File::open(&args[1]).unwrap())).unwrap();
    let pairs: Vec<[usize; 2]> =
        serde_json::from_reader(BufReader::new(fs::File::open(&args[2]).unwrap())).unwrap();
    let rounds = args[4].parse::<u32>().unwrap();
    let mut out = BufWriter::new(fs::File::create(&args[3]).unwrap());
    for [i, j] in pairs {
        assert_ne!(i, j);
        let x = check(&c, &t.boards[i], &t.boards[j], quiet, rounds);
        serde_json::to_writer(&mut out, &x).unwrap();
        writeln!(out).unwrap();
    }
}
