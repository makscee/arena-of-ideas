//! Before buying a partner, does this opening card have favourable AND
//! unfavourable matchups? Exhaust over the same 13 established starters.
use arena_alchemy::*;
use serde_json::json;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 4, "entry PLAIN ADJUSTED INPUT_LINES OUTPUT");
    let fields: Vec<_> = a[0..2]
        .iter()
        .map(|p| {
            let c = Content::load(&fs::read_to_string(p).unwrap()).unwrap();
            c.heroes
                .iter()
                .filter(|h| h.tier == 1)
                .map(|h| make(&c, 1, h))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    for line in BufReader::new(fs::File::open(&a[2]).unwrap()).lines() {
        let c = Content::load(&line.unwrap()).unwrap();
        let card = c.hero("slot1").unwrap();
        let mut scores = vec![];
        for p in 1..=4 {
            for hp in 4..=9 {
                let mut u = make(&c, 1, card);
                (u.p, u.hp) = (p, hp);
                let mut fieldscores = vec![];
                for field in &fields {
                    let mut wins = 0;
                    let mut ties = 0;
                    let mut fast = 0;
                    let mut turns = 0;
                    let mut good = 0;
                    let mut bad = 0;
                    for v in field {
                        let mut local = [0, 0];
                        for s in [662, 663] {
                            let f = fight(
                                &c,
                                std::slice::from_ref(&u),
                                std::slice::from_ref(v),
                                s,
                                Log::Result,
                            );
                            let w = i32::from(f.winner == Winner::A);
                            local[0] += w;
                            local[1] += i32::from(f.winner == Winner::B);
                            wins += w;
                            ties += i32::from(f.winner == Winner::Draw);
                            fast += i32::from(f.turns == 1);
                            turns += f.turns;
                        }
                        good += i32::from(local[0] == 2);
                        bad += i32::from(local[1] == 2);
                    }
                    fieldscores.push(json!({"wins":wins,"ties":ties,"fast":fast,"turns":turns,
                        "good":good,"bad":bad,"n":field.len()*2}));
                }
                scores.push(json!({"p":p,"hp":hp,"fields":fieldscores}));
            }
        }
        serde_json::to_writer(&mut out, &scores).unwrap();
        writeln!(out).unwrap();
    }
}
