//! One already waiting alternative to the tenth action. All arms cost
//! exactly ten acts on this turn. See theory/expansion/LAST_SLOT.md.
use arena_alchemy::{EventKind as E, *};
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

#[derive(Default, Serialize)]
struct Record {
    seed: u32,
    tests: usize,
    wins: usize,
    draws: usize,
    turns: usize,
    exhausted: usize,
    attacks: usize,
    capped_fights: usize,
    a_last: usize,
    ally_waiting: usize,
    enemy_waiting: usize,
    same_waiting: usize,
    contests: Vec<Contest>,
}

#[derive(Serialize)]
struct Contest {
    seed: u32,
    foe: usize,
    turn: u32,
    actor: String,
    next: String,
    trigger: Trigger,
    waiting: Trigger,
    holder: Vec<String>,
    alternative: Vec<String>,
    amount: u32,
    other_amount: u32,
    live: Winner,
    paid: Winner,
    released: Winner,
}

fn index(f: &Fight, unit: &str) -> usize {
    f.units.iter().position(|u| u.id == unit).unwrap()
}

// Examine the line immediately before the action, never a request the
// action itself created. The regular rules here have no per-unit limit.
fn choose(f: &Fight, r: &mut Record) -> Option<(usize, String)> {
    let mut choice = None;
    for e in &f.events {
        let E::Trigger { unit, trigger, .. } = &e.kind else {
            continue;
        };
        if e.budget != 0 || !unit.starts_with('A') || *trigger == Trigger::Start {
            continue;
        }
        r.a_last += 1;
        let Some(next) = e.queue.iter().find(|q| e.after[*q].alive) else {
            continue;
        };
        if next == unit {
            r.same_waiting += 1;
            continue;
        }
        if next.starts_with('A') {
            r.ally_waiting += 1
        } else {
            r.enemy_waiting += 1
        }
        if choice.is_none() {
            choice = Some((e.i, next.clone()))
        }
    }
    choice
}

fn replay(c: &mut Content, a: &[Unit], b: &[Unit], seed: u32, foe: usize, r: &mut Record) {
    assert!(c.law.probe.component.is_none());
    let fast = fight(c, a, b, seed, Log::Result);
    r.tests += 1;
    r.wins += usize::from(fast.winner == Winner::A);
    r.draws += usize::from(fast.winner == Winner::Draw);
    r.turns += fast.turns as usize;
    r.exhausted += fast.triggers_per_turn.iter().filter(|&&n| n == 10).count();
    r.attacks += fast.stats[..a.len()]
        .iter()
        .map(|u| u.triggers as usize)
        .sum::<usize>();
    assert!(fast.triggers_per_turn.iter().all(|&n| n <= 10));
    if !fast.spent {
        return;
    }
    r.capped_fights += 1;
    let live = fight(c, a, b, seed, Log::Full);
    assert_eq!(
        (live.winner, &live.triggers_per_turn, &live.stats),
        (fast.winner, &fast.triggers_per_turn, &fast.stats)
    );
    let Some((i, next)) = choose(&live, r) else {
        return;
    };
    let e = &live.events[i];
    let E::Trigger {
        unit,
        trigger,
        a: amount,
        ..
    } = &e.kind
    else {
        unreachable!()
    };
    let turn = e.turn;
    let actor = index(&live, unit);
    let alternative = &live.units[index(&live, &next)];
    assert!(actor < a.len() && live.units[actor].looks == a[actor].looks);
    assert!(
        live.events[i + 1..]
            .iter()
            .take_while(|x| x.turn == turn)
            .any(|x| matches!(&x.kind,E::Spent{dropped} if dropped.contains(&next)))
    );
    let mut intervention = |pay| {
        c.law.probe.component = Some(Component::LastSlot {
            turn,
            actor: u8::try_from(actor).unwrap(),
            pay,
        });
        let f = fight(c, a, b, seed, Log::Full);
        c.law.probe.component = None;
        assert_eq!(f.triggers_per_turn[turn as usize - 1], 10);
        assert!(f.triggers_per_turn.iter().all(|&n| n <= 10));
        assert_eq!(f.events[..i], live.events[..i]);
        assert_eq!(f.events[i].after, e.after);
        assert_eq!(
            (f.events[i].turn, f.events[i].round, f.events[i].budget),
            (turn, e.round, 0)
        );
        f
    };
    let paid = intervention(true);
    assert_eq!(paid.events[i], live.events[i]);
    assert!(matches!(&paid.events[i+1].kind,E::Done{unit:w} if w==unit));
    let released = intervention(false);
    let E::Trigger {
        unit: other,
        trigger: waiting,
        a: other_amount,
        ..
    } = &released.events[i].kind
    else {
        unreachable!()
    };
    assert_eq!(other, &next);
    assert_eq!(alternative.trigger, Some(*waiting));
    r.contests.push(Contest {
        seed,
        foe,
        turn,
        actor: unit.clone(),
        next,
        trigger: *trigger,
        waiting: *waiting,
        holder: a[actor].looks.clone(),
        alternative: alternative.looks.clone(),
        amount: *amount,
        other_amount: *other_amount,
        live: live.winner,
        paid: paid.winner,
        released: released.winner,
    });
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert_eq!(
        args.len(),
        5,
        "last_slot CONTENT FIXED_TOWER SAMPLE OUT SEED"
    );
    let mut c = Content::load(&fs::read_to_string(&args[0]).unwrap()).unwrap();
    assert_eq!(c.budget, 10);
    assert_eq!(c.reaction, Reaction::Normal);
    assert_eq!(c.unit_triggers_per_turn, 0);
    assert!(!c.law.probe.alternate && c.law.probe.component.is_none());
    let t = Tower::load(&c, &fs::read_to_string(&args[1]).unwrap()).unwrap();
    let sample = BufReader::new(fs::File::open(&args[2]).unwrap());
    let mut out = BufWriter::new(fs::File::create(&args[3]).unwrap());
    let round: u32 = args[4].parse().unwrap();
    for row in sample.lines() {
        let Trace { seed, board } = serde_json::from_str(&row.unwrap()).unwrap();
        let mut r = Record {
            seed,
            ..Record::default()
        };
        if let Some(Board { team }) = board {
            let mut rng = Rng(seed ^ round);
            for (i, foe) in t.floors[8].iter().enumerate() {
                let z = rng.draw() & !1;
                for s in [z, z | 1] {
                    replay(&mut c, &team, &foe.team, s, i, &mut r)
                }
            }
        }
        serde_json::to_writer(&mut out, &r).unwrap();
        writeln!(out).unwrap();
    }
    out.flush().unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team(c: &Content, names: &[&str]) -> Vec<Unit> {
        names
            .iter()
            .enumerate()
            .map(|(i, name)| make(c, i as u32 + 1, c.hero(name).unwrap()))
            .collect()
    }

    #[test]
    fn exact_replay_on_a_crowded_queue() {
        let mut c = Content::load(include_str!("../content.json")).unwrap();
        let a = team(
            &c,
            &["Planter", "Gardener", "Gardener", "Ritualist", "Gardener"],
        );
        let b = team(
            &c,
            &["Keeper", "Guardian", "Guardian", "Henchman", "Famine"],
        );
        let mut r = Record::default();
        for seed in [4582, 4583, 7210, 7211] {
            replay(&mut c, &a, &b, seed, 0, &mut r);
        }
        assert_eq!(r.tests, 4);
        assert!(r.capped_fights > 0);
        assert!(!r.contests.is_empty());
        assert!(r.contests.iter().all(|trial| trial.actor != trial.next));
        assert!(c.law.probe.component.is_none());
    }

    #[test]
    fn no_action_is_created_and_no_content_option_is_exposed() {
        let mut c = Content::load(include_str!("../content.json")).unwrap();
        let a = team(&c, &["Fighter"]);
        let b = team(&c, &["Sensor"]);
        let f = fight(&c, &a, &b, 379, Log::Full);
        assert!(!f.spent);
        let clean = serde_json::to_value(&c).unwrap();
        for pay in [false, true] {
            c.law.probe.component = Some(Component::LastSlot {
                turn: 1,
                actor: 0,
                pay,
            });
            assert_eq!(serde_json::to_value(&c).unwrap(), clean);
            assert_eq!(fight(&c, &a, &b, 379, Log::Full), f);
        }
        assert!(serde_json::from_str::<Probe>(r#"{"component":"last_slot"}"#).is_err());
    }
}
