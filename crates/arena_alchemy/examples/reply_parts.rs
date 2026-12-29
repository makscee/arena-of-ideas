//! Separate the event carried through a fusion from the abilities on the
//! original offers. Replay only previously nominated replies to top teams.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufWriter, Write};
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

struct Rematch<'a> {
    content: &'a Content,
    a: &'a Sample,
    b: &'a Sample,
    quiet: Trigger,
    rounds: u32,
}

type Score = [[u32; 2]; 2];

impl Rematch<'_> {
    fn score(&self, salt: u32, disable: Option<Trigger>, omit: Option<Trigger>) -> Score {
        // Keep the side order, initiative pairs and original streams of
        // answers.rs. Only the responding team can be altered.
        let (a, b) = (self.a, self.b);
        let mut team = a.board.team.clone();
        let other = &b.board.team;
        for u in &mut team {
            if Some(u.trigger) == disable {
                u.trigger = self.quiet;
            }
        }
        let mut quiet = team.clone();
        quiet[a.pivotal].trigger = self.quiet;
        let mut rng = Rng(salt ^ a.seed.rotate_left(11) ^ b.seed.rotate_right(3));
        let mut score = Score::default();
        let mut c = self.content.clone();
        for side in 0..2 {
            c.law.probe.omit_origin = omit.map(|t| (side, t));
            for _ in 0..self.rounds {
                let start = rng.draw() & !1;
                for coin in [0, 1] {
                    let won = |ours: &[Unit]| {
                        if side == 0 {
                            fight(&c, ours, other, start | coin, Log::Result).winner == Winner::A
                        } else {
                            fight(&c, other, ours, start | coin, Log::Result).winner == Winner::B
                        }
                    };
                    let hit = won(&team);
                    score[0][side] += u32::from(hit);
                    score[1][side] += u32::from(if team[a.pivotal].trigger == self.quiet {
                        hit
                    } else {
                        won(&quiet)
                    });
                }
            }
        }
        score
    }

    fn panel(&self, salt: u32, groups: &[Trigger]) -> Value {
        let live = self.score(salt, None, None);
        let mut rows = vec![];
        let p = &self.a.board.team[self.a.pivotal];
        for &t in groups {
            let team = &self.a.board.team;
            let listeners = team.iter().filter(|u| u.trigger == t).count();
            let issued = |u: &Unit| {
                u.looks
                    .iter()
                    .filter(|h| self.content.hero(h).unwrap().trigger == t)
                    .count()
            };
            let sources = team.iter().map(issued).sum::<usize>();
            let retained = team
                .iter()
                .filter(|u| u.trigger == t)
                .map(issued)
                .sum::<usize>();
            let off = if listeners == 0 {
                live
            } else {
                self.score(salt, Some(t), None)
            };
            let nodes = if sources == 0 {
                live
            } else {
                self.score(salt, None, Some(t))
            };
            let both = if sources == 0 {
                off
            } else if retained == sources {
                off
            } else if listeners == 0 {
                nodes
            } else {
                self.score(salt, Some(t), Some(t))
            };
            rows.push(json!({"trigger":t,"listeners":listeners,"sources":sources,"retained":retained,
                 "pivot":p.trigger==t,"originOnPivot":issued(p),"off":off,"nodes":nodes,"both":both}));
        }
        json!({"live":live,"groups":rows})
    }
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert_eq!(
        args.len(),
        6,
        "reply_parts CONTENT DUELS REQUESTS OUTPUT ROUNDS GROUPS"
    );
    let mut c = Content::load(&fs::read_to_string(&args[0]).unwrap()).unwrap();
    let quiet = Trigger::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| *t >= Trigger::X0 && !c.triggers.contains_key(t))
        .unwrap();
    c.triggers
        .insert(quiet, c.triggers[&Trigger::Start].clone());
    let d: Trace = serde_json::from_slice(&fs::read(&args[1]).unwrap()).unwrap();
    let pairs: Vec<[usize; 2]> = serde_json::from_slice(&fs::read(&args[2]).unwrap()).unwrap();
    let mut out = BufWriter::new(fs::File::create(&args[3]).unwrap());
    let rounds = args[4].parse::<u32>().unwrap();
    let groups: Vec<Trigger> = serde_json::from_str(&args[5]).unwrap();
    assert!(
        groups
            .iter()
            .all(|&t| t != quiet && c.triggers.contains_key(&t))
    );
    for [i, j] in pairs {
        assert_ne!(i, j);
        let test = Rematch {
            content: &c,
            a: &d.boards[i],
            b: &d.boards[j],
            quiet,
            rounds,
        };
        let result = json!({"source":test.a.seed,"target":test.b.seed,"per_side":2*rounds,
            "old":test.panel(1_210_305_071,&groups),"fresh":test.panel(3_670_915_543,&groups)});
        serde_json::to_writer(&mut out, &result).unwrap();
        writeln!(out).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game() -> Content {
        Content::load(include_str!("../content.json")).unwrap()
    }
    #[test]
    fn original_ability_stays_on_only_the_requested_side() {
        let mut c = game();
        c.law.probe.count_nodes = true;
        let u = [make(&c, 17, c.hero("Keeper").unwrap())];
        let before = serde_json::to_string(&c).unwrap();
        for side in 0..2 {
            c.law.probe.omit_origin = Some((side, Trigger::Start));
            let f = fight(&c, &u, &u, 1, Log::Result);
            assert_eq!(f.stats[side].completed_nodes, 0);
            assert!(f.stats[1 - side].completed_nodes > 0);
            assert_eq!(serde_json::to_string(&c).unwrap(), before);
        }
    }
    #[test]
    fn changed_seal_cannot_take_credit_for_original_payload() {
        let mut c = game();
        c.law.probe.count_nodes = true;
        let mut u = make(&c, 23, c.hero("Keeper").unwrap());
        u.trigger = Trigger::Strike;
        u.hp = 30;
        let team = [u];
        let foe = [make(&c, 4, c.hero("Fighter").unwrap())];
        c.law.probe.omit_origin = Some((0, Trigger::Strike));
        assert!(fight(&c, &team, &foe, 0, Log::Result).stats[0].completed_nodes > 0);
        c.law.probe.omit_origin = Some((0, Trigger::Start));
        assert_eq!(
            fight(&c, &team, &foe, 0, Log::Result).stats[0].completed_nodes,
            0
        );
    }
}
