//! Ninth-floor diagnostic interventions. Clone just the tested side's trigger
//! and opener, leaving the enemy, the levels, the other verbs and the wiring alone.
//! A disabled trigger is a measurement tool, never a choice offered in the shop.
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

#[derive(Clone, Copy)]
struct Spec {
    listener: Trigger,
    supplier: Ability,
    quiet: Trigger,
    off: Ability,
}

fn arm(s: Spec, board: &[Unit], mask: usize) -> Vec<Unit> {
    let mut a = board.to_owned();
    for u in &mut a {
        if mask & 1 == 0 && u.trigger == s.listener {
            u.trigger = s.quiet;
        }
        for n in &mut u.nodes {
            if mask & 2 == 0 && n.ability == s.supplier {
                n.ability = s.off;
            }
        }
    }
    a
}

fn has_ward(c: &Content, team: &[Unit]) -> bool {
    team.iter().flat_map(|u| &u.nodes).any(|n| {
        let d = &c.abilities[&n.ability];
        d.acts.iter().any(|a| {
            matches!(a.verb, Verb::Give | Verb::GiveHalf | Verb::Adapt)
                && a.thing == Some(Thing::Shield)
        })
    })
}

fn specs(c: &mut Content, idx: usize, remove: &str) -> Spec {
    let quiet = Trigger::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| *t >= Trigger::X0 && !c.triggers.contains_key(t))
        .expect("need an unused trigger");
    let off = Ability::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| *t >= Ability::Y0 && !c.abilities.contains_key(t))
        .expect("need an unused ability");
    let decode = |key: char| format!("\"{key}{idx}\"");
    let listener: Trigger = serde_json::from_str(&decode('x')).unwrap();
    let supplier: Ability = serde_json::from_str(&decode('y')).unwrap();
    assert!(c.triggers[&listener].hear.is_some());
    let mut d = c.abilities[&supplier].clone();
    let len = d.acts.len();
    d.acts.retain(|a| !match remove {
        "push" => a.verb == Verb::Retreat,
        "offer" => a.verb == Verb::GiveHalf && a.thing == Some(Thing::Shield),
        "debt" => a.verb == Verb::GiveHalf && a.thing == Some(Thing::Plague),
        "none" => false,
        _ => panic!("unknown intervention"),
    });
    if remove != "none" {
        assert_eq!(d.acts.len() + 1, len);
    }
    assert!(!d.acts.is_empty());
    c.triggers
        .insert(quiet, c.triggers[&Trigger::Start].clone());
    c.abilities.insert(off, d);
    Spec {
        listener,
        supplier,
        quiet,
        off,
    }
}

#[derive(Default, Serialize)]
struct Record {
    seed: u32,
    buyers: usize,
    sources: usize,
    separate: bool,
    armed: bool,
    fights: u32,
    wins: [u32; 4],
    no_ward: u32,
    no_ward_wins: [u32; 4],
    fires: [u32; 4],
    no_ward_fires: [u32; 4],
    repeated: u32,
    alone: u32,
    ordinary: ChangeTest,
    pass: ChangeTest,
    sweep: u32,
    example: Option<[u32; 2]>,
    failure: Option<[u32; 2]>,
}

#[derive(Default, Serialize)]
struct ChangeTest {
    wins: u32,
    rearmed: u32,
    repeated: u32,
    sweep: u32,
}

fn audit(f: &Fight, t: Trigger) -> (bool, bool, bool) {
    let mut tally = std::collections::BTreeMap::new();
    let mut rebound = false;
    for e in &f.events {
        if let EventKind::Trigger { unit, trigger, .. } = &e.kind
            && unit.starts_with('A')
            && *trigger == t
        {
            *tally.entry((unit, e.turn)).or_insert(0) += 1u32;
            rebound |= e.cause.is_some_and(|k| {
                matches!(&f.events[k].kind,
                 EventKind::Death{killer:Some(last),..} if last==unit)
            });
        }
    }
    (
        !tally.is_empty(),
        tally.values().copied().max().unwrap_or(0) >= 3,
        rebound,
    )
}

impl ChangeTest {
    fn add(&mut self, f: &Fight, t: Trigger) {
        let (_, repeats, rearmed) = audit(f, t);
        let win = f.winner == Winner::A;
        self.wins += u32::from(win);
        self.repeated += u32::from(repeats);
        self.rearmed += u32::from(rearmed);
        self.sweep += u32::from(repeats && win && f.turns == 1);
    }
}

fn measure(c: &Content, s: Spec, x: &Trace, foes: &[&Trace], seed: u32) -> Record {
    let team = &x.board.as_ref().unwrap().team;
    let pay = |u: &Unit| u.trigger == s.listener;
    let supply = |u: &Unit| u.nodes.iter().any(|n| n.ability == s.supplier);
    let kills = |u: &Unit| {
        u.nodes.iter().any(|n| {
            c.abilities[&n.ability]
                .acts
                .iter()
                .any(|a| matches!(a.verb, Verb::Hit | Verb::Lean | Verb::Late | Verb::Adapt))
        })
    };
    assert!(
        !team.iter().any(|u| pay(u) && supply(u)),
        "colour violation"
    );
    let listens = |u: &Unit| {
        c.triggers[&u.trigger]
            .hear
            .is_some_and(|h| h.on == On::Lead)
    };
    let alternative = team.iter().any(|u| pay(u) && listens(u)).then(|| {
        let mut v = c.clone();
        v.law.probe.pass = !v.law.probe.pass;
        v
    });
    let mut r = Record {
        seed: x.seed,
        buyers: team.iter().filter(|u| pay(u)).count(),
        sources: team.iter().filter(|u| supply(u)).count(),
        separate: team
            .iter()
            .enumerate()
            .any(|(i, u)| pay(u) && team.iter().enumerate().any(|(j, v)| i != j && supply(v))),
        armed: team.iter().any(|u| pay(u) && kills(u)),
        ..Record::default()
    };
    if r.buyers == 0 && r.sources == 0 {
        return r;
    }
    let variants: [_; 4] = std::array::from_fn(|i| arm(s, team, i));
    let mut rng = Rng(seed.wrapping_add(x.seed));
    for y in foes {
        assert_ne!(x.seed, y.seed);
        let b = &y.board.as_ref().unwrap().team;
        // Both sides need to be free of *other* Shield abilities to rule out
        // supply via an unusual direction or an enemy trigger.
        let ward = has_ward(c, b) || has_ward(c, &variants[1]);
        let base = rng.draw() & !1;
        for coin in [0, 1] {
            let seed = base | coin;
            r.fights += 1;
            r.no_ward += u32::from(!ward);
            for (j, a) in variants.iter().enumerate() {
                let detailed = j == 3 && r.buyers > 0;
                let f = fight(
                    c,
                    a,
                    b,
                    seed,
                    if detailed { Log::Full } else { Log::Result },
                );
                let win = f.winner == Winner::A;
                r.wins[j] += u32::from(win);
                r.no_ward_wins[j] += u32::from(!ward && win);
                let mut fired = false;
                for (u, l) in team.iter().zip(&f.stats) {
                    if pay(u) && l.triggers > 0 {
                        assert_eq!(j & 1, 1, "intervention leaked");
                        fired = true;
                    }
                }
                r.fires[j] += u32::from(fired);
                r.no_ward_fires[j] += u32::from(!ward && fired);
                if detailed {
                    let (active, repeats, _) = audit(&f, s.listener);
                    assert_eq!(fired, active);
                    // Isolate the change to our side. Otherwise the opponent
                    // might lose its own response as well.
                    if let Some(alt) = &alternative
                        && !b.iter().any(listens)
                    {
                        let other = fight(alt, a, b, seed, Log::Full);
                        let (normal, pass) = if c.law.probe.pass {
                            (&other, &f)
                        } else {
                            (&f, &other)
                        };
                        r.alone += 1;
                        r.ordinary.add(normal, s.listener);
                        r.pass.add(pass, s.listener);
                        assert_eq!(r.pass.rearmed, 0);
                    }
                    r.repeated += u32::from(repeats);
                    r.sweep += u32::from(repeats && win && f.turns == 1);
                    if repeats && win {
                        r.example.get_or_insert([y.seed, seed]);
                    }
                    if fired && !win {
                        r.failure.get_or_insert([y.seed, seed]);
                    }
                }
            }
        }
    }
    r
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 8,
        "edges CONTENT OUT SLOT ACTION FOES SEED THREADS SAMPLES..."
    );
    let mut c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let num = |i: usize| a[i].parse::<usize>().unwrap();
    let s = specs(&mut c, num(2), &a[3]);
    let mut all = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for p in &a[7..] {
        for line in BufReader::new(fs::File::open(p).unwrap()).lines() {
            let t: Trace = serde_json::from_str(&line.unwrap()).unwrap();
            assert!(seen.insert(t.seed));
            if t.board.is_some() {
                all.push(t);
            }
        }
    }
    let mut rng = Rng(num(5) as u32);
    for j in (1..all.len()).rev() {
        all.swap(j, rng.index(j + 1));
    }
    let n = num(4);
    assert!(n < all.len());
    let seed = rng.draw();
    let rows = parallel_map(&(0..all.len()).collect::<Vec<_>>(), num(6), |&i| {
        // Balanced rotation. Every team faces the same number of opponents
        // and appears as an opponent equally often. No board faces itself.
        let foes: Vec<_> = (1..=n).map(|d| &all[(i + d) % all.len()]).collect();
        measure(&c, s, &all[i], &foes, seed)
    });
    let mut out = BufWriter::new(fs::File::create(&a[1]).unwrap());
    for r in rows {
        serde_json::to_writer(&mut out, &r).unwrap();
        writeln!(out).unwrap();
    }
}
