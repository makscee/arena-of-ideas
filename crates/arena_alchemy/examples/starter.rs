//! Small authoring checks on a generated library. Can a tier-one card
//! actually wake a given resource trigger? Try both orders, an ordinary
//! arrow change and a third passive ally. A third unit has no active node
//! and can only serve as a recipient, position or source of ordinary damage.
use arena_alchemy::*;
use serde::Serialize;
use std::{env, fs};

#[derive(Serialize, Clone, Copy, Default)]
struct Score {
    heard: u32,
    used: u32,
    turn_one: u32,
}
#[derive(Serialize)]
struct Attempt {
    side: Side,
    team: Vec<u32>,
    // First choose an order and direction with the practice seeds.
    practice: Score,
    test: Score,
}
#[derive(Serialize)]
struct LinkTest {
    provider: String,
    listener: String,
    event: On,
    amount: u32,
    base: Option<Attempt>,
    wire: Option<Attempt>,
    recipient: Option<Attempt>,
    either: Option<Attempt>,
}

fn trial(c: &Content, team: &[Unit], target: &Unit, seed: u32) -> Score {
    let name = |id| format!("A{}", 1 + team.iter().position(|u| u.id == id).unwrap());
    let (a, b) = (name(1), name(2));
    let mut scores = Score::default();
    for attack in [2, 6] {
        let mut opponent = target.clone();
        opponent.p = attack;
        opponent.hp = 16;
        for i in 0..4 {
            let f = fight(
                c,
                team,
                std::slice::from_ref(&opponent),
                seed + i,
                Log::Full,
            );
            let mut heard = false;
            let mut used = false;
            let mut early = false;
            for e in f.events.iter().take_while(|x| x.turn <= 2) {
                let EventKind::Trigger { unit, .. } = &e.kind else {
                    continue;
                };
                let Some(p) = e.cause else { continue };
                if unit != &b || !matches!(&f.events[p].kind,EventKind::Node{unit,..} if unit==&a) {
                    continue;
                }
                heard = true;
                early |= e.turn == 1;
                used |= f.events.iter().skip(e.i+1).take_while(|k|!matches!(k.kind,EventKind::Done{..}))
                    .any(|k|matches!(&k.kind,EventKind::Node{unit,fizzle:false,targets,..} if unit==&b&&!targets.is_empty()));
            }
            scores.heard += u32::from(heard);
            scores.used += u32::from(used);
            scores.turn_one += u32::from(early);
        }
    }
    scores
}

fn analyse(c: &Content, provider: &Hero, listener: &Hero, dummy: &Unit, on: On) -> LinkTest {
    let a = make(c, 1, provider);
    let b = make(c, 2, listener);
    let orders: &[&[usize]] = &[
        &[0, 1],
        &[1, 0],
        &[0, 1, 2],
        &[0, 2, 1],
        &[1, 0, 2],
        &[1, 2, 0],
        &[2, 0, 1],
        &[2, 1, 0],
    ];
    let mut options = Vec::new();
    for &side in c.triggers[&provider.trigger].sides.keys() {
        let src = if side == provider.side {
            a.clone()
        } else {
            let Ok(x) = a.move_ability(
                c,
                1,
                Place::Arrow {
                    from: None,
                    dir: side,
                },
            ) else {
                continue;
            };
            x
        };
        src.validate(c).unwrap();
        for row in orders {
            let cards = [&src, &b, dummy];
            let line = row.iter().map(|&i| cards[i].clone()).collect::<Vec<_>>();
            let practice = trial(c, &line, dummy, 23932100);
            options.push((line, side, practice));
        }
    }
    let test = |move_arrow: bool, other: bool| {
        let (line, side, practice) = options
            .iter()
            .filter(|(l, s, _)| {
                l.len() == if other { 3 } else { 2 } && (move_arrow || *s == provider.side)
            })
            .max_by_key(|(_, s, u)| (u.heard, u.turn_one, u.used, *s == provider.side))?;
        Some(Attempt {
            side: *side,
            team: line.iter().map(|x| x.id).collect(),
            practice: *practice,
            test: trial(c, line, dummy, 36783000),
        })
    };
    LinkTest {
        provider: provider.name.clone(),
        listener: listener.name.clone(),
        event: on,
        amount: 8,
        base: test(false, false),
        wire: test(true, false),
        recipient: test(false, true),
        either: test(true, true),
    }
}

fn run(mut c: Content) -> Vec<LinkTest> {
    let quiet = Trigger::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| !c.triggers.contains_key(t))
        .expect("one free trigger slot");
    c.triggers
        .insert(quiet, c.triggers[&Trigger::Start].clone());
    let mut dummy = make(&c, 3, &c.heroes[0]);
    dummy.p = 2;
    dummy.hp = 7;
    dummy.trigger = quiet;
    dummy.nodes[0].dir = Side::Up;
    dummy.validate(&c).unwrap();
    let mut out = vec![];
    for h in &c.heroes {
        let Some(listen) = c.triggers[&h.trigger].hear else {
            continue;
        };
        if !Thing::ALL.iter().any(|t| t.event() == listen.on) {
            continue;
        }
        for supplier in c.heroes.iter().filter(|v| v.tier == 1) {
            if !c.abilities[&supplier.ability].acts.iter().any(|a| {
                matches!(a.verb, Verb::Give | Verb::GiveHalf | Verb::Adapt)
                    && a.thing.is_some_and(|t| t.event() == listen.on)
            }) {
                continue;
            }
            out.push(analyse(&c, supplier, h, &dummy, listen.on));
        }
    }
    out
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 2, "starter CONTENT OUTPUT");
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let data = run(c);
    fs::write(&a[1], serde_json::to_string(&data).unwrap()).unwrap();
}
