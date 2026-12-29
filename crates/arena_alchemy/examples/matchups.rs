//! Offline only. Keep the identity of each opponent in the fixed-panel grade.
//! The first stream and both initiatives match yardstick.rs exactly.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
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
#[derive(Serialize, Default)]
struct Results {
    seed: u32,
    wins: [Vec<u8>; 4],
    draws: [usize; 4],
}

fn grade(c: &Content, opponents: &[Opponent], r: &Trace, b: u32) -> Results {
    let mut res = Results {
        seed: r.seed,
        ..Results::default()
    };
    let Some(board) = &r.board else { return res };
    let mut streams = [9039999, 716997, 12861053, 59508853].map(|s| Rng(r.seed ^ (s + 137 * b)));
    for o in opponents {
        let bases = streams.each_mut().map(|rng| rng.draw() & !1);
        for (i, start) in bases.iter().copied().enumerate() {
            assert!(!bases[..i].contains(&start));
            let mut wins = 0;
            for seed in [start, start | 1] {
                match fight(c, &board.team, &o.team, seed, Log::Result).winner {
                    Winner::A => wins += 1,
                    Winner::B => (),
                    Winner::Draw => res.draws[i] += 1,
                }
            }
            res.wins[i].push(wins);
        }
    }
    res
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 5, "matchups CONTENT FIELD SAMPLE OUT BLOCK");
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let b: u32 = a[4].parse().unwrap();
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    for line in BufReader::new(fs::File::open(&a[2]).unwrap()).lines() {
        let r: Trace = serde_json::from_str(&line.unwrap()).unwrap();
        let res = grade(&c, &t.floors[8], &r, b);
        serde_json::to_writer(&mut out, &res).unwrap();
        writeln!(out).unwrap();
    }
    out.flush().unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_sides_and_exact_first_grade() {
        let c = Content::default();
        let t = Tower::placeholder(&c);
        let team = t.floors[7][0].team.clone();
        let foes = &t.floors[8];
        let r = Trace {
            seed: 501,
            board: Some(Board { team: team.clone() }),
        };
        let scores = grade(&c, foes, &r, 3);
        assert!(scores.wins.iter().all(|v| v.len() == 1 && v[0] <= 2));
        let s = Rng(501 ^ (9039999 + 137 * 3)).draw() & !1;
        let wins = [s, s + 1]
            .iter()
            .filter(|&&seed| fight(&c, &team, &foes[0].team, seed, Log::Result).winner == Winner::A)
            .count();
        assert_eq!(scores.wins[0][0] as usize, wins);
        assert!(
            grade(
                &c,
                foes,
                &Trace {
                    seed: r.seed,
                    board: None
                },
                3
            )
            .wins
            .iter()
            .all(Vec::is_empty)
        );
    }
}
