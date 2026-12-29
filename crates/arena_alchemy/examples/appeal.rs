//! Is a starter a good bet before the partner shows up? On identical opening
//! shops choose it or the best other offer on an independent 1v1 matrix.
//! Never filter on any future shop. Resume ordinary free play on floor two.
use arena_alchemy::*;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::{env, fs};

#[derive(Serialize, Debug, Default, PartialEq, Eq)]
struct Outcome {
    first: bool,
    win3: bool,
    win5: bool,
    ninth: bool,
    clear: bool,
    first_offered: Option<usize>,
    first_bought: Option<usize>,
    first_pair: Option<usize>,
    paid: bool,
    rival: bool,
    active: bool,
    kept: bool,
    end_pair: bool,
    pair_turns: usize,
}

fn matrix(c: &Content) -> BTreeMap<String, usize> {
    let roster = c
        .heroes
        .iter()
        .filter(|h| h.tier == 1)
        .map(|h| (h.name.clone(), make(c, 1, h)))
        .collect::<Vec<_>>();
    roster
        .iter()
        .map(|(name, u)| {
            let n = roster
                .iter()
                .map(|(_, foe)| {
                    [22560, 22561]
                        .iter()
                        .filter(|&&s| {
                            fight(
                                c,
                                std::slice::from_ref(u),
                                std::slice::from_ref(foe),
                                s,
                                Log::Result,
                            )
                            .winner
                                == Winner::A
                        })
                        .count()
                })
                .sum();
            (name.clone(), n)
        })
        .collect()
}

// The first pick sees only offers. A tie goes to the last ordinary offer,
// as in the paired opening probe. No rerolls or freezes on either first pick.
fn pick(r: &Run, scores: &BTreeMap<String, usize>) -> Option<[usize; 2]> {
    let mut featured = None;
    let mut best = None;
    for (i, o) in r.offers.iter().enumerate() {
        let Some(o) = o else { continue };
        let h = &o.unit.looks[0];
        if h == "slot1" {
            featured.get_or_insert(i);
        } else if !h.starts_with("slot") && best.is_none_or(|(w, _)| scores[h] >= w) {
            best = Some((scores[h], i));
        }
    }
    Some([best?.1, featured?])
}

fn one(c: &Content, tower: &Tower, mut r: Run, idx: usize, third: bool) -> Outcome {
    let mut o = Outcome::default();
    r.act_with_log(
        c,
        tower,
        Action::Buy {
            offer: idx,
            place: 0,
        },
        Log::Result,
    )
    .unwrap();
    let f = r
        .act_with_log(c, tower, Action::StartFight, Log::Result)
        .unwrap()
        .unwrap();
    o.first = f.winner == Winner::A;
    let full = continue_run(
        c,
        tower,
        r,
        BotConfig::new(Skill::Skilled, Strategy::FreePlay),
    );
    o.clear = full.run.won;
    let partner = |name: &str| name == "slot2" || name == "slot4" || (third && name == "slot3");
    for fl in &full.floors {
        let floor = fl.floor;
        if floor == 3 {
            o.win3 = fl.fight.winner == Winner::A;
        }
        if floor == 5 {
            o.win5 = fl.fight.winner == Winner::A;
        }
        o.ninth |= floor == 9;
        if fl
            .shop_start
            .offers
            .iter()
            .flatten()
            .any(|offer| partner(&offer.unit.looks[0]))
        {
            o.first_offered.get_or_insert(floor);
        }
        if fl.bought_heroes.iter().any(|h| partner(h)) {
            o.first_bought.get_or_insert(floor);
        }
        let has = fl
            .team
            .iter()
            .any(|u| u.nodes.iter().any(|n| n.ability == Ability::Y20));
        let mut firing = false;
        for (u, s) in fl.team.iter().zip(&fl.fight.stats) {
            if s.triggers == 0 {
                continue;
            }
            let main = u.trigger == Trigger::X20;
            let alt = third && u.trigger == Trigger::X21;
            firing |= main || alt;
            o.paid |= main && has;
            o.rival |= alt && has;
        }
        o.active |= firing;
        o.kept |= floor >= 8 && has;
        if has && firing {
            o.first_pair.get_or_insert(floor);
            o.end_pair |= floor >= 8;
            o.pair_turns += 1;
        }
    }
    o
}

#[derive(Serialize)]
struct Record {
    seed: u32,
    other: String,
    arms: [Outcome; 2],
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 6, "appeal CONTENT TOWER OUT N SEED THREADS");
    let num = |j: usize| a[j].parse::<usize>().unwrap();
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let tower = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    let third = c.hero("slot3").unwrap().tier == 2;
    let scores = matrix(&c);
    let first = num(4) as u32;
    let starts: Vec<_> = (first..first + 2_000_000)
        .filter_map(|s| {
            let r = Run::new(&c, &tower, s);
            pick(&r, &scores).map(|indices| (s, indices))
        })
        .take(num(3))
        .collect();
    assert_eq!(starts.len(), num(3));
    let out = parallel_map(&starts, num(5), |(seed, indices)| {
        let r = Run::new(&c, &tower, *seed);
        let other = r.offers[indices[0]].as_ref().unwrap().unit.looks[0].clone();
        let arms = indices.map(|i| one(&c, &tower, r.clone(), i, third));
        Record {
            seed: *seed,
            other,
            arms,
        }
    });
    let mut file = BufWriter::new(fs::File::create(&a[2]).unwrap());
    for r in &out {
        serde_json::to_writer(&mut file, r).unwrap();
        writeln!(file).unwrap();
    }
}
