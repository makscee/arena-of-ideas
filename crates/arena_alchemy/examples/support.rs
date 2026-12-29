//! Hold the four actual leading units fixed and compare equal-stat back-row
//! supports. No opponent is revealed to the selector. A separate stress
//! condition replaces the fourth card with a trigger-heavy helper in all arms.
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
#[derive(Deserialize)]
struct Module {
    tag: String,
    unit: Hero,
    trigger: Option<TriggerDef>,
    ability: AbilityDef,
}
struct Setup {
    c: Content,
    support: Unit,
    tag: String,
    helper: Option<Unit>,
}
#[derive(Default, Serialize)]
struct Record {
    seed: u32,
    training: bool,
    card: String,
    wins: u32,
    fires: u32,
    repeated: u32,
    budget: u32,
    triggers: u32,
    sample: Option<[u32; 2]>,
    fights: u32,
}

fn for_card(c: &mut Content, m: Module, id: u32) -> Unit {
    let h = m.unit;
    if let Some(t) = m.trigger {
        assert!(c.triggers.insert(h.trigger, t).is_none());
    }
    assert!(c.abilities.insert(h.ability, m.ability).is_none());
    let mut u = make(c, id, &h);
    u.battles = 1;
    u.validate(c).unwrap();
    c.heroes.push(h);
    u
}

fn score(x: &Trace, p: &Setup, foes: &[Trace], seed: u32, training: bool) -> Record {
    let mut team = x.board.as_ref().unwrap().team[..4].to_vec();
    if let Some(h) = &p.helper {
        team[3] = h.clone();
    }
    team.push(p.support.clone());
    let mut r = Record {
        seed: x.seed,
        training,
        card: p.tag.clone(),
        ..Record::default()
    };
    let mut rng = Rng(seed.wrapping_add(x.seed));
    for t in foes {
        assert_ne!(t.seed, x.seed);
        let b = &t.board.as_ref().unwrap().team;
        let s = rng.draw() & !1;
        for coin in [0, 1] {
            let f = fight(&p.c, &team, b, s | coin, Log::Result);
            let z = &f.stats[4];
            assert_eq!(z.index, 4);
            r.fights += 1;
            r.wins += u32::from(f.winner == Winner::A);
            r.budget += u32::from(f.spent);
            r.fires += u32::from(z.triggers > 0);
            r.repeated += u32::from(z.triggers >= 3);
            r.triggers += z.triggers;
            if z.triggers > 0 && f.winner == Winner::A {
                r.sample.get_or_insert([t.seed, s | coin]);
            }
        }
    }
    r
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 9,
        "support CONTENT CARDS OUT N TRAIN TEST SEED THREADS SAMPLES..."
    );
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let options: Vec<(Module, Option<Module>)> =
        serde_json::from_str(&fs::read_to_string(&a[1]).unwrap()).unwrap();
    let mut setups = vec![];
    for (m, h) in options {
        let tag = m.tag.clone();
        let mut d = c.clone();
        let support = for_card(&mut d, m, 984_330);
        let helper = h.map(|m| for_card(&mut d, m, 984_331));
        d.validate().unwrap();
        setups.push(Setup {
            c: d,
            support,
            tag,
            helper,
        });
    }
    let num = |i: usize| a[i].parse::<usize>().unwrap();
    let mut all = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for p in &a[8..] {
        for line in BufReader::new(fs::File::open(p).unwrap()).lines() {
            let t: Trace = serde_json::from_str(&line.unwrap()).unwrap();
            assert!(seen.insert(t.seed));
            if t.board.is_some() {
                all.push(t);
            }
        }
    }
    let mut rng = Rng(num(6) as u32);
    for j in (1..all.len()).rev() {
        all.swap(j, rng.index(j + 1));
    }
    let (n, tr, te) = (num(3), num(4), num(5));
    let (foes, players) = all.split_at(tr + te);
    let pool: Vec<_> = players
        .iter()
        .filter(|x| x.board.as_ref().unwrap().team.len() >= 4)
        .take(n * 2)
        .collect();
    assert_eq!(pool.len(), n * 2, "too few four-body teams");
    let seed = rng.draw();
    let results = parallel_map(&(0..pool.len()).collect::<Vec<_>>(), num(7), |&i| {
        let opponents = if i < n { &foes[..tr] } else { &foes[tr..] };
        setups
            .iter()
            .map(|p| score(pool[i], p, opponents, seed, i < n))
            .collect::<Vec<_>>()
    });
    let mut out = BufWriter::new(fs::File::create(&a[2]).unwrap());
    for r in results.iter().flatten() {
        serde_json::to_writer(&mut out, &r).unwrap();
        writeln!(out).unwrap();
    }
}
