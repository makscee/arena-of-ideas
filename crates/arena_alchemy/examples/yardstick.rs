//! An opponent panel held fixed across shop variants, including withdrawals.
//! Grade all ninth-floor boards (losses included) at both initiatives. An
//! earlier elimination counts zero in the unconditional strength measure.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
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
#[derive(Serialize, Default)]
struct Score {
    seed: u32,
    tests: usize,
    wins: usize,
    draws: usize,
    attacks: usize,
    turns: usize,
    exhausted: usize,
    giant: usize,
    early: usize,
}

fn test(c: &Content, field: &Tower, r: &Trace, round: u32) -> Score {
    let mut res = Score {
        seed: r.seed,
        ..Score::default()
    };
    let Some(b) = &r.board else { return res };
    let mut rng = Rng(r.seed ^ round);
    for o in &field.floors[8] {
        let seed = rng.draw() & !1;
        for s in [seed, seed | 1] {
            let f = fight(c, &b.team, &o.team, s, Log::Result);
            res.tests += 1;
            res.turns += f.turns as usize;
            res.exhausted += f
                .triggers_per_turn
                .iter()
                .filter(|&&t| t == c.budget)
                .count();
            res.attacks += f.stats[..b.team.len()]
                .iter()
                .map(|u| u.triggers as usize)
                .sum::<usize>();
            res.giant += usize::from(f.biggest_hit >= 1_000_000);
            res.early += usize::from(f.turns == 1);
            res.wins += usize::from(f.winner == Winner::A);
            res.draws += usize::from(f.winner == Winner::Draw);
        }
    }
    res
}
fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(
        a.len(),
        6,
        "yardstick CONTENT FIXED_TOWER SAMPLE OUT SEED THREADS"
    );
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let sample = BufReader::new(fs::File::open(&a[2]).unwrap())
        .lines()
        .map(|s| serde_json::from_str::<Trace>(&s.unwrap()).unwrap())
        .collect::<Vec<_>>();
    let mut w = std::io::BufWriter::new(fs::File::create(&a[3]).unwrap());
    let seed = a[4].parse().unwrap();
    for row in parallel_map(&sample, a[5].parse().unwrap(), |s| test(&c, &t, s, seed)) {
        serde_json::to_writer(&mut w, &row).unwrap();
        writeln!(w).unwrap();
    }
    w.flush().unwrap();
}
