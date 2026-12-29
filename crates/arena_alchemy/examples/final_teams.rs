//! Recover exact hero membership of winning teams from a completed pool
//! study. A ninth-floor team is not the final team. Do not count a stack,
//! sold unit or unused reserve as a hero on the winning board.
//! With --ninth, retain every climb with the requested trigger and
//! ability on the same actor at entry to floor nine, including losses.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    cleared: bool,
    battles: Vec<Recorded>,
    board: Option<Board>,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
}
#[derive(Deserialize)]
struct Recorded {
    won: Winner,
    turns: u32,
    hit: u32,
    buys: Vec<String>,
    actors: Vec<Actor>,
}
#[derive(Deserialize)]
struct Actor {
    trigger: Trigger,
    abilities: Vec<Ability>,
    useful: Vec<Ability>,
    fires: u32,
    damage: u32,
}

// The portrait list deliberately excludes stacks. Keep each level's
// original purchase key so a double stack and a subsequent fusion do not
// erase the source. Never credit an earlier trigger after a later fusion
// discarded it. If two retained triggers matched, preserve both candidates.
#[derive(Default)]
struct Ledger {
    names: BTreeMap<u32, String>,
    levels: BTreeMap<u32, Vec<u32>>,
    listeners: BTreeMap<u32, Vec<u32>>,
    joining: Option<[Unit; 2]>,
}

impl Ledger {
    fn buy(&mut self, u: &Unit) {
        assert_eq!(u.looks.len(), 1);
        assert!(self.names.insert(u.id, u.looks[0].clone()).is_none());
        self.levels.insert(u.id, vec![u.id]);
        self.listeners.insert(u.id, vec![u.id]);
    }

    fn stack(&mut self, donor: &Unit, into: &Unit) {
        assert_eq!(donor.nodes.len(), 1);
        let source = donor.nodes[0];
        let to = into
            .nodes
            .iter()
            .find(|x| x.ability == source.ability)
            .unwrap();
        let levels = self.levels.remove(&source.key).unwrap();
        self.levels.get_mut(&to.key).unwrap().extend(levels);
        self.listeners.remove(&donor.id).unwrap();
    }

    fn seal(&mut self, merged: &Unit) {
        let mut sources = Vec::new();
        for u in self.joining.take().unwrap() {
            let previous = self.listeners.remove(&u.id).unwrap();
            if u.trigger == merged.trigger {
                sources.extend(previous);
            }
        }
        assert!(!sources.is_empty());
        self.listeners.insert(merged.id, sources);
    }

    fn record(&self, c: &Content, u: &Unit, a: &Actor) -> serde_json::Value {
        let owners = &self.listeners[&u.id];
        assert!(!owners.is_empty());
        for k in owners {
            assert!(u.nodes.iter().any(|n| n.key == *k));
            assert_eq!(c.hero(&self.names[k]).unwrap().trigger, u.trigger);
        }
        let nodes: Vec<_> = u
            .nodes
            .iter()
            .map(|n| {
                let ids = &self.levels[&n.key];
                assert_eq!(ids[0], n.key);
                assert!(u.looks.contains(&self.names[&n.key]));
                let levels = ids
                    .iter()
                    .map(|k| {
                        let h = c.hero(&self.names[k]).unwrap();
                        assert_eq!(h.ability, n.ability);
                        h.level
                    })
                    .sum::<u32>();
                assert_eq!(levels, n.level);
                json!({"ability":n.ability,"active":a.useful.contains(&n.ability),
                "level":n.level,"sources":ids})
            })
            .collect();
        json!({"trigger":u.trigger,"fired":a.fires>0,"listeners":owners,"nodes":nodes})
    }
}

fn origins(c: &Content, t: &Tower, s: &Trace, tr: &RunTrace) -> serde_json::Value {
    let mut r = Run::new(c, t, s.seed);
    let mut ledger = Ledger::default();
    let mut late = Vec::new();
    for a in &tr.actions {
        match *a {
            Action::Buy { offer, .. } => ledger.buy(&r.offers[offer].as_ref().unwrap().unit),
            Action::BuyAndStack { offer, into } => {
                let u = &r.offers[offer].as_ref().unwrap().unit;
                ledger.buy(u);
                ledger.stack(u, r.at(into).unwrap());
            }
            Action::Stack { from, into } => ledger.stack(r.at(from).unwrap(), r.at(into).unwrap()),
            Action::Fuse { from, into } => {
                assert!(
                    ledger
                        .joining
                        .replace([r.at(from).unwrap().clone(), r.at(into).unwrap().clone()])
                        .is_none()
                );
            }
            Action::Cancel => {
                ledger.joining.take().unwrap();
            }
            Action::Seal => ledger.seal(r.at(r.fusion.as_ref().unwrap().unit).unwrap()),
            Action::StartFight => {
                let i = r.floor - 1;
                let actors = &s.battles[i].actors;
                assert_eq!(actors.len(), r.team.len());
                let board: Vec<_> = r
                    .team
                    .iter()
                    .zip(actors)
                    .map(|(u, a)| ledger.record(c, u, a))
                    .collect();
                if r.floor + 2 >= c.floors {
                    late.push(board);
                }
            }
            _ => {}
        }
        let idx = r.floor - 1;
        if let Some(f) = r.act_with_log(c, t, a.clone(), Log::Result).unwrap() {
            assert_eq!(f.winner, s.battles[idx].won);
            assert_eq!(r.team, tr.floors[idx].team);
        }
    }
    assert_eq!(r, tr.run);
    assert_eq!(late.len(), tr.floors.len() + 3 - c.floors);
    assert!((2..=3).contains(&late.len()));
    json!({"purchases":ledger.names,"last":late})
}

fn replay(c: &Content, t: &Tower, s: &Trace) -> serde_json::Value {
    let tr = play_run(
        c,
        t,
        s.seed,
        BotConfig::new(Skill::Skilled, Strategy::FreePlay),
    );
    assert_eq!(s.cleared, tr.run.won);
    if s.cleared {
        assert_eq!(tr.floors.len(), c.floors);
    }
    assert!(tr.floors.len() >= 9);
    assert_eq!(s.battles.len(), tr.floors.len());
    for (a, b) in s.battles.iter().zip(&tr.floors) {
        assert_eq!(
            (a.won, a.turns, a.hit),
            (b.fight.winner, b.fight.turns, b.fight.biggest_hit)
        );
        assert_eq!(a.buys, b.bought_heroes);
        assert_eq!(a.actors.len(), b.team.len());
        for ((u, v), stat) in a.actors.iter().zip(&b.team).zip(&b.fight.stats) {
            assert_eq!(u.trigger, v.trigger);
            assert!(
                u.abilities
                    .iter()
                    .copied()
                    .eq(v.nodes.iter().map(|n| n.ability))
            );
            assert_eq!((u.fires, u.damage), (stat.triggers, stat.damage));
        }
    }
    // Probe saves the pre-fight shop. FloorRecord is captured after
    // StartFight increments the battle count of each deployed unit.
    let mut expected = s.board.as_ref().unwrap().team.clone();
    for u in &mut expected {
        u.battles += 1;
    }
    assert_eq!(tr.floors[8].team, expected);
    assert_eq!(tr.run.team, tr.floors.last().unwrap().team);
    json!({"seed":s.seed,"origins":origins(c,t,s,&tr),"looks":tr.run.team.iter().map(|u|&u.looks).collect::<Vec<_>>()})
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() == 5 || (a.len() == 8 && a[5] == "--ninth"),
        "final_teams CONTENT TOWER SAMPLE OUT THREADS [--ninth TRIGGER ABILITY]"
    );
    let pair: Option<(Trigger, Ability)> = (a.len() == 8).then(|| {
        (
            serde_json::from_value(json!(a[6])).unwrap(),
            serde_json::from_value(json!(a[7])).unwrap(),
        )
    });
    assert!(env::var_os("ALCHEMY_QUICK").is_none(), "full probes only");
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let t = Tower::load(&c, &fs::read_to_string(&a[1]).unwrap()).unwrap();
    if let Some((tr, ab)) = pair {
        assert_eq!(c.floors, 10);
        assert!(c.triggers.contains_key(&tr) && c.abilities.contains_key(&ab));
    }
    let rows: Vec<Trace> = BufReader::new(fs::File::open(&a[2]).unwrap())
        .lines()
        .map(|r| serde_json::from_str::<Trace>(&r.unwrap()).unwrap())
        .filter(|s| match pair {
            None => s.cleared,
            Some((tr, ab)) => s.board.as_ref().is_some_and(|b| {
                b.team
                    .iter()
                    .any(|u| u.trigger == tr && u.nodes.iter().any(|n| n.ability == ab))
            }),
        })
        .collect();
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    for row in parallel_map(&rows, a[4].parse().unwrap(), |s| replay(&c, &t, s)) {
        writeln!(out, "{row}").unwrap();
    }
    out.flush().unwrap();
}
