//! Compare two legal destinations for the same paid upgrade. Keep formation
//! and all other actions fixed. No additional rules or simulation switches.
use arena_alchemy::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs, path::Path};

#[derive(Deserialize)]
struct Trace {
    run: Run,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Seat {
    into: usize,
    node: usize,
    branches: usize,
    size: usize,
}

fn below(nodes: &[Node], root: usize) -> usize {
    // Following parents also works when a connected node is listed first.
    nodes
        .iter()
        .filter(|n| {
            let mut p = n.parent;
            for _ in 0..nodes.len() {
                if p < 0 {
                    return false;
                }
                if p as usize == root {
                    return true;
                }
                p = nodes[p as usize].parent;
            }
            panic!("cyclic constellation")
        })
        .count()
}

fn destinations(team: &[Unit], donor: &Unit) -> Vec<Seat> {
    team.iter()
        .enumerate()
        .filter_map(|(into, u)| {
            if stack(u, donor).is_err() {
                return None;
            }
            // stack() adds levels to the first occurrence of this ability.
            let node = u
                .nodes
                .iter()
                .position(|n| n.ability == donor.nodes[0].ability)
                .unwrap();
            Some(Seat {
                into,
                node,
                branches: below(&u.nodes, node),
                size: u.nodes.len(),
            })
        })
        .collect()
}

fn comparable(a: Seat, b: Seat) -> bool {
    a.into != b.into && a.size == b.size && a.branches > b.branches
}

#[derive(Clone, Copy)]
struct Pair {
    index: usize,
    offer: usize,
    high: Seat,
    low: Seat,
}

fn purchase(c: &Content, field: &Tower, r: &Run, offer: usize, seat: Seat) -> Run {
    let extra = r.offers[offer].as_ref().unwrap().unit.nodes[0].level;
    let mut expected = r.team.clone();
    let node = &mut expected[seat.into].nodes[seat.node];
    node.level = node.level.saturating_add(extra).min(CAP);
    let mut after = r.clone();
    after
        .act_with_log(
            c,
            field,
            Action::BuyAndStack {
                offer,
                into: seat.into,
            },
            Log::Result,
        )
        .unwrap();
    after.validate(c).unwrap();
    assert_eq!(after.gold + c.stack, r.gold);
    assert_eq!(after.bench, r.bench);
    assert_eq!(after.team, expected);
    assert!(after.offers[offer].is_none());
    after
}

fn score(c: &Content, field: &Tower, boards: [&Run; 3], seed: u32) -> Value {
    let mut rng = Rng(seed);
    let mut won = [[0usize; 2]; 3];
    let mut switches = [0usize; 2];
    let mut draws = [0usize; 3];
    let foes = &field.floors[boards[0].floor - 1];
    for enemy in foes {
        let z = rng.draw() & !1;
        for i in 0..2 {
            let mut winners = [false; 3];
            for (j, board) in boards.iter().enumerate() {
                let winner = fight(c, &board.team, &enemy.team, z | i as u32, Log::Result).winner;
                winners[j] = winner == Winner::A;
                won[j][i] += usize::from(winners[j]);
                draws[j] += usize::from(winner == Winner::Draw);
            }
            if winners[1] != winners[2] {
                switches[usize::from(winners[2])] += 1;
            }
        }
    }
    json!({"n":foes.len(),"won":won,"changed":switches,"draws":draws})
}

fn one(c: &Content, panels: &[Tower; 3], group: &[(usize, Run)]) -> Value {
    let seed = group[0].1.seed;
    let mut options = vec![];
    let (mut shops, mut offered, mut paid, mut choice, mut distinct, mut equal) =
        (0, 0, 0, 0, 0, 0);
    for (index, (_, r)) in group.iter().enumerate() {
        assert_eq!(r.seed, seed);
        assert!(r.opponent.team.is_empty() && r.fusion.is_none() && !r.over);
        if !(5..=9).contains(&r.floor) || r.gold < c.stack {
            continue;
        }
        shops += 1;
        for (offer, maybe) in r.offers.iter().enumerate() {
            let Some(o) = maybe else { continue };
            offered += 1;
            let seats = destinations(&r.team, &o.unit);
            if seats.is_empty() {
                continue;
            }
            paid += 1;
            if seats.len() < 2 {
                continue;
            }
            choice += 1;
            if seats.iter().all(|s| s.branches == seats[0].branches) {
                continue;
            }
            distinct += 1;
            let before = options.len();
            for &high in &seats {
                for &low in &seats {
                    if comparable(high, low) {
                        options.push(Pair {
                            index,
                            offer,
                            high,
                            low,
                        });
                    }
                }
            }
            equal += usize::from(before != options.len());
        }
    }
    let mut output = json!({"seed":seed,"shops":shops,"offered":offered,"paid":paid,"choice":choice,
      "different":distinct,"comparable":equal,"pairs":options.len()});
    if !options.is_empty() {
        // One uniform pair per climb. No scoring panel is used for selection.
        let p = options[Rng(seed ^ 0x26ff18a3).index(options.len())];
        let (ix, r) = &group[p.index];
        let donor = &r.offers[p.offer].as_ref().unwrap().unit;
        let hi = purchase(c, &panels[0], r, p.offer, p.high);
        let lo = purchase(c, &panels[0], r, p.offer, p.low);
        let before = [r, &hi, &lo];
        let results: Vec<_> = panels
            .iter()
            .zip([0x175c3195, 0xfbc33095, 0x6459bd3f])
            .map(|(panel, salt)| score(c, panel, before, seed.wrapping_mul(0x9e3779b9) ^ salt))
            .collect();
        let card = |a: Seat| {
            let u = &r.team[a.into];
            json!({"into":a.into,"node":a.node,"below":a.branches,"level":u.nodes[a.node].level,
               "size":a.size,"trigger":u.trigger,"power":u.p,"hp":u.hp,"looks":u.looks})
        };
        output["picked"] = json!({"floor":r.floor,"index":ix,"slot":p.offer,"offer":donor.looks[0],
          "ability":donor.nodes[0].ability,"level":donor.nodes[0].level,
          "high":card(p.high),"low":card(p.low),"panels":results});
    }
    output
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(a.len(), 4, "stack_targets CONTENT CAPTURES FIELDS OUT");
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let root = Path::new(&a[2]);
    let panels = ["practice", "test", "check"].map(|role| {
        Tower::load(
            &c,
            &fs::read_to_string(root.join(format!("{role}.json"))).unwrap(),
        )
        .unwrap()
    });
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    let mut group: Vec<(usize, Run)> = vec![];
    for (i, line) in BufReader::new(fs::File::open(&a[1]).unwrap())
        .lines()
        .enumerate()
    {
        let Trace { run } = serde_json::from_str(&line.unwrap()).unwrap();
        if group.first().is_some_and(|(_, r)| r.seed != run.seed) {
            writeln!(out, "{}", one(&c, &panels, &group)).unwrap();
            group.clear();
        }
        assert_eq!(run.floor, group.len() + 1);
        group.push((i, run));
    }
    if !group.is_empty() {
        writeln!(out, "{}", one(&c, &panels, &group)).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(parent: i8) -> Node {
        Node {
            key: 1,
            ability: Ability::Shield,
            level: 2,
            parent,
            dir: Side::Up,
        }
    }
    #[test]
    fn counts_all_inherited_outputs_once() {
        assert_eq!(below(&[n(-1), n(0), n(0)], 0), 2);
        assert_eq!(below(&[n(-1), n(0), n(1)], 0), 2);
        assert_eq!(below(&[n(-1), n(0), n(1)], 1), 1);
        assert_eq!(below(&[n(-1), n(0), n(1)], 2), 0);
        assert_eq!(below(&[n(2), n(-1), n(1)], 1), 2);
        assert_eq!(below(&[n(-1), n(-1), n(1)], 0), 0);
    }
    #[test]
    fn comparisons_hold_size_constant_and_use_different_owners() {
        let a = Seat {
            into: 0,
            node: 0,
            branches: 1,
            size: 2,
        };
        let b = Seat {
            into: 1,
            node: 0,
            branches: 0,
            size: 2,
        };
        assert!(comparable(a, b));
        assert!(!comparable(b, a));
        assert!(!comparable(a, Seat { size: 3, ..b }));
        assert!(!comparable(a, Seat { into: 0, ..b }));
        assert!(!comparable(a, Seat { branches: 1, ..b }));
    }
}
