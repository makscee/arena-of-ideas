//! Run the actual shops once, then vary initiative and the opponent only
//! after shopping. See theory/RESPONSE.md for the reporting convention.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    cleared: bool,
    battles: Vec<Recorded>,
}
#[derive(Deserialize)]
struct Recorded {
    won: Winner,
    turns: u32,
    hit: u32,
    buys: Vec<String>,
    dropped: usize,
    actors: Vec<Actor>,
}
#[derive(Deserialize)]
struct Actor {
    trigger: Trigger,
    abilities: Vec<Ability>,
    fires: u32,
    damage: u32,
}

fn counts(f: &Fight) -> [u32; 2] {
    let mut n = [0, 0];
    for s in &f.stats {
        n[s.side] += s.triggers;
    }
    assert_eq!(n[0] + n[1], f.triggers_per_turn.iter().sum::<u32>());
    n
}

fn winner(f: &Fight) -> Option<usize> {
    match f.winner {
        Winner::A => Some(0),
        Winner::B => Some(1),
        Winner::Draw => None,
    }
}

fn few(f: &Fight) -> bool {
    winner(f).is_some_and(|who| counts(f)[1 - who] <= 1)
}

fn spent(f: &Fight) -> [usize; 2] {
    let mut d = [0, 0];
    for event in &f.events {
        if let EventKind::Spent { dropped } = &event.kind {
            for id in dropped {
                assert!(id.starts_with(['A', 'B']));
                d[usize::from(id.starts_with('B'))] += 1;
            }
        }
    }
    d
}

// Each new draw plays both orders with identical random streams. Keep
// the observed winner in its actual seat, including an opponent who won.
fn compare(
    c: &Content,
    team: [&[Unit]; 2],
    vs: Option<&[Opponent]>,
    a: usize,
    rng: &mut Rng,
    used: &mut BTreeSet<u32>,
) -> [[usize; 2]; 2] {
    let mut n = [[0; 2]; 2];
    let tests = vs.map_or(8, |q| q.len());
    for i in 0..tests {
        let mut sides = team;
        if let Some(opps) = vs {
            sides[1 - a] = &opps[i].team;
        }
        let seed = loop {
            let v = rng.draw() & !1;
            if used.insert(v) {
                break v;
            }
        };
        for (seat, row) in n.iter_mut().enumerate() {
            let g = fight(c, sides[0], sides[1], seed + seat as u32, Log::Result);
            if winner(&g) == Some(a) {
                row[0] += 1;
                row[1] += usize::from(few(&g));
            }
        }
    }
    n
}

fn capture(c: &Content, panels: &Tower, b: &FloorRecord) -> Value {
    let f = &b.fight;
    let team: [&[Unit]; 2] = [&b.team, &b.opponent.team];
    let counts = counts(f);
    let mut observed = [0, 0];
    let mut active = BTreeSet::new();
    let who = winner(f);
    for e in &f.events {
        match &e.kind {
            EventKind::Trigger { unit, .. } => observed[usize::from(unit.starts_with('B'))] += 1,
            EventKind::Node {
                unit,
                ability,
                fizzle: false,
                ..
            } if who == Some(usize::from(unit.starts_with('B'))) => {
                let u = f.units.iter().find(|u| u.id == *unit).unwrap();
                active.insert((u.trigger.unwrap(), *ability));
            }
            _ => {}
        }
    }
    assert_eq!(counts, observed);
    let other = fight(c, team[0], team[1], f.seed ^ 1, Log::Result);
    let mut repeats = None;
    let mut wider = None;
    if let Some(a) = who.filter(|_| few(f)) {
        let mut rng = Rng(f.seed.wrapping_mul(0x9e3779b9) ^ 0x518cab3b);
        let mut used = BTreeSet::from([f.seed & !1]);
        let sample = compare(c, team, None, a, &mut rng, &mut used);
        if sample.iter().all(|q| q[1] >= 6) {
            let pool = &panels.floors[b.floor - 1];
            assert_eq!(pool.len(), 48);
            wider = Some(compare(c, team, Some(pool), a, &mut rng, &mut used));
        }
        repeats = Some(sample);
    }
    let looks = who.map(|a| team[a].iter().map(|u| &u.looks).collect::<Vec<_>>());
    json!({"floor":b.floor,"winner":f.winner,"turns":f.turns,"hit":f.biggest_hit,
        "seed":f.seed,"acts":counts,"dropped":spent(f),"reversed":other.winner,
        "repeat":repeats,"panel":wider,"active":active,"looks":looks,
        "fight":(f.biggest_hit>=1_000_000).then_some(f)})
}

fn replay(c: &Content, t: &Tower, check: &Tower, s: &Trace) -> Value {
    let tr = play_run(
        c,
        t,
        s.seed,
        BotConfig::new(Skill::Skilled, Strategy::FreePlay),
    );
    assert_eq!(tr.run.won, s.cleared);
    assert_eq!(tr.floors.len(), s.battles.len());
    let mut late = Vec::new();
    for (a, b) in s.battles.iter().zip(&tr.floors) {
        let f = &b.fight;
        assert_eq!(
            (a.won, a.turns, a.hit, a.dropped),
            (f.winner, f.turns, f.biggest_hit, spent(f)[0])
        );
        assert_eq!(a.buys, b.bought_heroes);
        assert_eq!(a.actors.len(), b.team.len());
        for ((u, v), stat) in a.actors.iter().zip(&b.team).zip(&f.stats) {
            assert_eq!(u.trigger, v.trigger);
            assert!(
                u.abilities
                    .iter()
                    .copied()
                    .eq(v.nodes.iter().map(|x| x.ability))
            );
            assert_eq!((u.fires, u.damage), (stat.triggers, stat.damage));
        }
        if b.floor >= 7 {
            late.push(capture(c, check, b));
        }
    }
    json!({"seed":s.seed,"late":late})
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert_eq!(
        args.len(),
        5,
        "late_responses CONTENT TOWER CHECK SAMPLES OUT"
    );
    assert!(
        env::var_os("ALCHEMY_QUICK").is_none(),
        "requires full probes"
    );
    let c = Content::load(&fs::read_to_string(&args[0]).unwrap()).unwrap();
    let load = |s: &String| Tower::load(&c, &fs::read_to_string(s).unwrap()).unwrap();
    let t = load(&args[1]);
    let check = load(&args[2]);
    assert_eq!(c.floors, 10);
    assert_eq!(c.budget, 10);
    let mut out = BufWriter::new(fs::File::create(&args[4]).unwrap());
    for line in BufReader::new(fs::File::open(&args[3]).unwrap()).lines() {
        let s: Trace = serde_json::from_str(&line.unwrap()).unwrap();
        serde_json::to_writer(&mut out, &replay(&c, &t, &check, &s)).unwrap();
        writeln!(out).unwrap();
    }
    out.flush().unwrap();
}
