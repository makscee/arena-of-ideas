use arena_alchemy::{puzzles::*, *};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[allow(dead_code)]
#[path = "../examples/seek/plan.rs"]
mod plan;
use plan::{GOALS, Goal};
#[path = "../examples/seek/evidence.rs"]
mod evidence;

fn rules() -> Content {
    Content::load_trial(include_str!(
        "../../../alchemy/second-playtest/frozen/second-90.json"
    ))
    .unwrap()
}

#[derive(Deserialize)]
struct Check {
    order: Vec<usize>,
    keys: [u32; 3],
}

fn orders(prefix: &mut Vec<usize>, size: usize, out: &mut Vec<Vec<usize>>) {
    out.push(prefix.clone());
    for i in 0..size {
        if !prefix.contains(&i) {
            prefix.push(i);
            orders(prefix, size, out);
            prefix.pop();
        }
    }
}

fn arrangements(p: &Puzzle) -> Vec<Vec<usize>> {
    match p.mode() {
        Mode::Order => {
            let mut out = vec![];
            orders(&mut vec![], p.len_shop(), &mut out);
            out
        }
        Mode::Fusion | Mode::Target => vec![vec![], vec![0], vec![1]],
        Mode::Chains | Mode::Stack => vec![vec![], vec![0]],
    }
}

#[test]
fn every_setup_has_one_solution_and_all_other_setups_lose() {
    let c = rules();
    let checks: BTreeMap<String, Check> =
        serde_json::from_str(include_str!("../puzzles/checks.json")).unwrap();
    let mut ids = BTreeSet::new();
    let mut triggers = BTreeSet::new();
    let mut total = 0;
    for p in catalog() {
        let id = p.id.as_str();
        assert!(ids.insert(p.id.clone()), "duplicate {id}");
        let expected = match id {
            "formation" => vec![1, 0],
            "target" | "stack" | "fusion" | "chains" => vec![0],
            _ => checks[id].order.clone(),
        };
        let mut wins = 0;
        for attempt in arrangements(&p) {
            let run = p
                .shop(&c, &attempt)
                .unwrap_or_else(|e| panic!("{id} {attempt:?}: {e}"));
            let enemy = &run.opponent.team;
            let f = battle(&c, &run);
            total += 1;
            let expected_result = if attempt == expected {
                Winner::A
            } else {
                Winner::B
            };
            assert_eq!(f.winner, expected_result, "{id} {attempt:?}");
            if f.winner != Winner::A {
                continue;
            }
            wins += 1;
            assert!(run.offers.iter().all(Option::is_none), "{id} spare offer");
            assert_eq!(run.gold, 0, "{id} unused gold");
            for e in &f.events {
                if let EventKind::Trigger { unit, trigger, .. } = &e.kind {
                    if unit.starts_with('A') {
                        triggers.insert(*trigger);
                    }
                }
            }
            if let Some(check) = checks.get(id) {
                let keys = check.keys;
                if let Ok(g) = serde_json::from_value::<Goal>(serde_json::json!(id)) {
                    assert!(
                        !evidence::inspect(g, keys, &f).events.is_empty(),
                        "{id}: absent interaction"
                    );
                } else {
                    let ability: Ability = serde_json::from_value(serde_json::json!(id)).unwrap();
                    assert!(f.events.iter().any(|e|matches!(&e.kind,EventKind::Node{unit,ability:a,node,targets,fizzle:false,..}
                     if unit.starts_with('A') && *a==ability && !targets.is_empty() &&
                     f.units.iter().find(|u|&u.id==unit).unwrap().nodes[*node].key==keys[0])),"{id} did not fire");
                }
                for key in keys.into_iter().filter(|k| *k != 0) {
                    let mut probe = c.clone();
                    probe.law.probe.omit_node = Some(key);
                    assert_eq!(
                        fight(&probe, &run.team, enemy, SEED, Log::Result).winner,
                        Winner::B,
                        "{id}: dispensable node {key}"
                    );
                }
            }
        }
        assert_eq!(wins, 1, "{id}");
    }
    for key in c
        .abilities
        .keys()
        .copied()
        .map(|a| serde_json::json!(a))
        .chain(GOALS.iter().map(|g| serde_json::json!(g)))
    {
        assert!(ids.contains(key.as_str().unwrap()), "missing puzzle {key}");
    }
    assert_eq!(triggers, c.triggers.keys().copied().collect());
    println!("{} puzzles, {total} arrangements", ids.len());
}

#[test]
fn first_puzzle_needs_both_one_power_units_and_the_eight_damage_shot() {
    let c = rules();
    let p = catalog().remove(0);
    assert_eq!(p.id, "formation");
    assert!(p.shop(&c, &[0, 0]).is_err());
    assert!(p.shop(&c, &[2]).is_err());
    assert!(p.shop(&c, &[0, 1, 2]).is_err());
    let r = p.shop(&c, &[1, 0]).unwrap();
    assert!(r.team.iter().all(|u| u.p == 1 && u.battles == 0));
    assert_eq!(r.opponent.team[0].hp, 10);
    for seed in 0..256 {
        let f = fight(&c, &r.team, &r.opponent.team, seed, Log::Full);
        assert_eq!((f.winner, f.turns), (Winner::A, 2));
        let hp: Vec<_> = f
            .events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Slam { .. }))
            .map(|e| e.after["B1"].hp)
            .collect();
        assert_eq!(hp, [9, 1, 0]);
        assert!(f.events.iter().any(|e|matches!(&e.kind,EventKind::Node{ability:Ability::Shot,from,level:4,a:8,targets,..}if from.a==4&&targets[0].unit=="B1")));
        assert_eq!(f.events.last().unwrap().after["A2"].hp, 1);
        for order in [&[0, 1][..], &[0], &[1]] {
            let alt = p.shop(&c, order).unwrap();
            assert_eq!(
                fight(&c, &alt.team, &alt.opponent.team, seed, Log::Result).winner,
                Winner::B
            );
        }
    }
}

#[test]
fn formation_rejects_tower_and_edit_actions() {
    use Action::*;
    let c = rules();
    let p = catalog().remove(0);
    let policy = PuzzlePolicy(p.mode());
    let mut run = p.shop(&c, &[]).unwrap();
    assert!(!policy.allows(&run, &StartFight));
    assert!(policy.allows(&run, &Buy { offer: 0, place: 0 }));
    assert!(!policy.allows(
        &run,
        &Buy {
            offer: 0,
            place: BENCH
        }
    ));
    run = p.shop(&c, &[1, 0]).unwrap();
    assert!(policy.allows(&run, &StartFight));
    assert!(policy.allows(&run, &Reorder { from: 0, to: 1 }));
    for action in [
        Reroll,
        Freeze { offer: 0 },
        Sell { unit: 0 },
        Reorder { from: 0, to: BENCH },
        Reorder { from: 1, to: 2 },
        Fuse { from: 0, into: 1 },
        Stack { from: 0, into: 1 },
        BuyAndStack { offer: 0, into: 0 },
        Seal,
        Cancel,
        SwapTrigger,
        MoveAbility {
            unit: 1,
            key: 10,
            to: Place::Arrow {
                from: None,
                dir: Side::Up,
            },
        },
    ] {
        assert!(!policy.allows(&run, &action), "{action:?}");
    }
    let log = battle(&c, &run);
    for id in ["A1", "B1"] {
        assert!(
            log.units
                .iter()
                .find(|u| u.id == id)
                .unwrap()
                .trigger
                .is_none()
        );
        assert!(
            !log.events
                .iter()
                .any(|e| matches!(&e.kind, EventKind::Trigger{unit,..} if unit==id))
        );
    }
}
