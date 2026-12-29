//! Two neighbouring Ally Summon listeners, with an outside supplier.
//! Read only visible formation data. The check panel never selects a layout.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Situation {
    seed: u32,
    team: Vec<Unit>,
    floor: usize,
    switch: usize,
}

#[derive(Default, Serialize, Debug, PartialEq, Eq)]
struct Score {
    n: usize,
    keep: [usize; 2],
    swap: [usize; 2],
    repeat: [usize; 2],
    saved: [usize; 2],
    lost: [usize; 2],
    draw: [usize; 2],
}

fn switched(c: &Content, field: &Tower, s: &Situation) -> Vec<Unit> {
    let j = s.switch;
    assert!((3..=9).contains(&s.floor) && j > 0 && j + 1 < s.team.len());
    assert!(
        s.team[j..=j + 1]
            .iter()
            .all(|u| u.trigger == Trigger::Asummon)
    );
    assert!(s.team.iter().enumerate().any(|(i, u)| {
        i != j
            && i != j + 1
            && u.nodes
                .iter()
                .any(|n| matches!(n.ability, Ability::Treant | Ability::Plague))
    }));
    let mut r = Run::new(c, field, s.seed);
    r.opponent.team.clear();
    r.floor = s.floor;
    r.team.clone_from(&s.team);
    let intent = Action::Reorder { from: j, to: j + 1 };
    assert!(r.legal_actions(c).contains(&intent));
    r.act_with_log(c, field, intent, Log::Result).unwrap();
    let mut verify = s.team.clone();
    verify.swap(j, j + 1);
    assert_eq!(verify, r.team);
    r.team
}

fn play(c: &Content, field: &Tower, s: &Situation, other: &[Unit], seed: u32) -> Score {
    let mut order = Rng(seed);
    let mut sham = Rng(seed ^ 0x43fa6913);
    let mut res = Score::default();
    for foe in &field.floors[s.floor - 1] {
        let key = order.draw() & !1;
        let copy = sham.draw() & !1;
        res.n += 1;
        for i in [0, 1] {
            let test =
                |team: &[Unit], z| fight(c, team, &foe.team, z | i as u32, Log::Result).winner;
            let a = test(&s.team, key);
            let b = test(other, key);
            res.keep[i] += usize::from(a == Winner::A);
            res.swap[i] += usize::from(b == Winner::A);
            res.repeat[i] += usize::from(test(&s.team, copy) == Winner::A);
            res.saved[i] += usize::from(a != Winner::A && b == Winner::A);
            res.lost[i] += usize::from(a == Winner::A && b != Winner::A);
            res.draw[i] += usize::from(a == Winner::Draw);
        }
    }
    res
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert!(
        args.len() >= 5,
        "row_order CONTENT INPUT.jsonl OUTPUT.jsonl FIRST_SEED PANEL..."
    );
    let c = Content::load(&fs::read_to_string(&args[0]).unwrap()).unwrap();
    let seed: u32 = args[3].parse().unwrap();
    let fields: Vec<_> = args[4..]
        .iter()
        .map(|p| Tower::load(&c, &fs::read_to_string(p).unwrap()).unwrap())
        .collect();
    let mut output = BufWriter::new(fs::File::create(&args[2]).unwrap());
    for line in BufReader::new(fs::File::open(&args[1]).unwrap()).lines() {
        let s: Situation = serde_json::from_str(&line.unwrap()).unwrap();
        let other = switched(&c, &fields[0], &s);
        let scores: Vec<_> = fields
            .iter()
            .enumerate()
            .map(|(i, field)| {
                play(
                    &c,
                    field,
                    &s,
                    &other,
                    s.seed ^ seed.wrapping_add(i as u32 * 773227),
                )
            })
            .collect();
        serde_json::to_writer(&mut output, &scores).unwrap();
        writeln!(output).unwrap();
    }
    output.flush().unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (Content, Tower, Situation) {
        let c = Content::load(include_str!("../content.json")).unwrap();
        let t = Tower::load(&c, include_str!("../tower.json")).unwrap();
        let team = ["Planter", "Gardener", "Ritualist"]
            .iter()
            .enumerate()
            .map(|(i, h)| make(&c, i as u32 + 1, c.hero(h).unwrap()))
            .collect();
        (
            c,
            t,
            Situation {
                seed: 42,
                team,
                floor: 5,
                switch: 1,
            },
        )
    }
    #[test]
    fn reorder_only_the_two_listeners() {
        let (c, t, s) = setup();
        let swapped = switched(&c, &t, &s);
        assert_eq!(swapped[0], s.team[0]);
        assert_eq!(swapped[1], s.team[2]);
        let x = play(&c, &t, &s, &swapped, 478);
        for i in [0, 1] {
            assert_eq!(x.keep[i] + x.saved[i], x.swap[i] + x.lost[i]);
        }
        let same = play(&c, &t, &s, &s.team, 478);
        assert_eq!(x.keep, same.swap);
        assert_eq!(same.saved, [0, 0]);
        assert_eq!(same.lost, [0, 0]);
    }
    #[test]
    #[should_panic]
    fn supplier_on_one_listener_is_insufficient() {
        let (c, t, mut s) = setup();
        s.team[0] = make(&c, 1, c.hero("Fighter").unwrap());
        switched(&c, &t, &s);
    }
}
