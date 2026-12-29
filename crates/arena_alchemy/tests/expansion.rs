//! Candidate-only content must work with the same rules as the private client.
use arena_alchemy::{Ability::*, EventKind as E, Trigger::*, *};
use serde_json::Value;

fn trial() -> Content {
    let mut base: Value = serde_json::from_str(include_str!("../content.json")).unwrap();
    let extra: Value =
        serde_json::from_str(include_str!("../theory/expansion/screen.json")).unwrap();
    for k in ["triggers", "abilities"] {
        for (name, spec) in extra[k].as_object().unwrap() {
            assert!(
                base[k]
                    .as_object_mut()
                    .unwrap()
                    .insert(name.clone(), spec.clone())
                    .is_none()
            );
        }
    }
    base["heroes"]
        .as_array_mut()
        .unwrap()
        .extend(extra["heroes"].as_array().unwrap().iter().cloned());
    Content::load(&base.to_string()).unwrap()
}
fn unit(c: &Content, name: &str) -> Unit {
    let i = c.heroes.iter().position(|v| v.name == name).unwrap();
    make(c, i as u32 + 1, &c.heroes[i])
}
fn play(c: &Content, a: &[Unit], b: &[Unit], seed: u32) -> Fight {
    for u in a.iter().chain(b) {
        u.validate(c).unwrap()
    }
    let full = fight(c, a, b, seed, Log::Full);
    let quick = fight(c, a, b, seed, Log::Result);
    assert_eq!(full.stats, quick.stats);
    assert_eq!(full.winner, quick.winner);
    assert_eq!(full.triggers_per_turn, quick.triggers_per_turn);
    assert!(full.triggers_per_turn.iter().all(|n| *n <= 10));
    let mut research = c.clone();
    research.law.probe.mixed_events = true;
    assert_eq!(full, fight(&research, a, b, seed, Log::Full));
    full
}
fn action(f: &Fight, a: Ability) -> &Event {
    f.events
        .iter()
        .find(|e| matches!(&e.kind,E::Node{ability,fizzle:false,..} if *ability==a))
        .unwrap()
}
fn fired(f: &Fight, t: Trigger) -> Vec<u32> {
    f.events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Trigger { trigger, a, .. } if e.turn == 1 && *trigger == t => Some(*a),
            _ => None,
        })
        .collect()
}
#[test]
fn no_changes_to_the_ordinary_shop_or_its_fights() {
    let c = Content::default();
    let d = trial();
    assert_eq!(c.heroes.len(), 37);
    assert_eq!(&d.heroes[..37], c.heroes.as_slice());
    for seed in 0..28 {
        let row = |i: usize| {
            (0..5)
                .map(|p| make(&c, p + 1, &c.heroes[(i + p as usize) % 37]))
                .collect::<Vec<_>>()
        };
        let a = row(seed);
        let b = row(seed + 9);
        assert_eq!(links(&c, &a), links(&d, &a));
        assert_eq!(
            fight(&c, &a, &b, seed as u32, Log::Full),
            fight(&d, &a, &b, seed as u32, Log::Full)
        );
    }
}

#[test]
fn blessing_publishes_both_gains_in_the_uninstrumented_game() {
    let mut c = trial();
    let squad = |c: &Content| ["Pleader", "Surgeon", "Ganger"].map(|name| unit(c, name));
    for (den, actual) in [(1, 3), (2, 2), (3, 1)] {
        c.abilities.get_mut(&Blessing).unwrap().worth = [1, den];
        let team = squad(&c);
        let b = unit(&c, "Keeper");
        let f = play(&c, &team, &[b], 0);
        let state = action(&f, Blessing).after["A1"];
        assert_eq!(
            (state.p, state.hp as u32, state.max),
            (2 + actual, 4 + actual, 4 + actual)
        );
        assert_eq!(fired(&f, Ahp), [actual]);
        assert_eq!(fired(&f, Apower), [actual]);
        assert!(
            links(&c, &team)
                .iter()
                .any(|l| l.from == team[0].id && l.trigger == Ahp)
        );
        assert!(
            links(&c, &team)
                .iter()
                .any(|l| l.from == team[0].id && l.trigger == Apower)
        );
    }
}

#[test]
fn conversion_changes_the_effect_and_preserves_a_fork() {
    let mut c = trial();
    c.abilities.get_mut(&Blessing).unwrap().worth = [1, 3];
    let mut p = unit(&c, "Pleader");
    for (name, dir) in [("Keeper", Side::Up), ("Coach", Side::Left)] {
        let mut x = unit(&c, name);
        x.nodes[0].parent = 0;
        x.nodes[0].dir = dir;
        p.nodes.push(x.nodes[0]);
        p.looks.push(name.into());
    }
    let f = play(&c, &[p], &[unit(&c, "Guardian")], 0);
    for a in [Shield, Strength] {
        assert!(matches!(&action(&f,a).kind, E::Node{from,..} if from.a==3&&from.c==1));
    }
}

#[test]
fn any_death_uses_only_the_level_from_either_team() {
    let c = trial();
    let mut a = unit(&c, "Passer");
    a.hp = 1;
    a.p = 3;
    let s = unit(&c, "Scavenger");
    let mut opposite = a.clone();
    opposite.hp = 2;
    let f = play(&c, &[a, s], &[opposite, unit(&c, "Ganger")], 1);
    assert_eq!(fired(&f, Anydeath), [0, 0]);
    let e = action(&f, Grow);
    assert_eq!((e.after["A2"].p, e.after["A2"].hp), (6, 10));
}
#[test]
fn rob_takes_an_addition_or_hits_and_both_wake_distractor() {
    let c = trial();
    let a = ["Saboteur", "Distractor"].map(|n| unit(&c, n));
    for seed in 0..2 {
        let f = play(&c, &a, &[unit(&c, "Keeper")], seed);
        if let E::Node { targets, .. } = &action(&f, Rob).kind {
            if seed == 0 {
                assert!(matches!(
                    targets[0].effect,
                    Change::Damage { damage: 3, .. }
                ));
            } else {
                assert_eq!(
                    targets[0].effect,
                    Change::Rob {
                        rob: 3,
                        what: Source::Shield
                    }
                );
            }
        }
        assert_eq!(fired(&f, Arob), [0]);
        assert_eq!(action(&f, Rob).after["B1"].p, 2);
    }
}
#[test]
fn summoned_power_is_not_a_bonus() {
    let c = trial();
    let mut planter = unit(&c, "Planter");
    planter.trigger = Start;
    let f = play(&c, &[unit(&c, "Saboteur")], &[planter], 1);
    let e = action(&f, Rob);
    let E::Node { targets, .. } = &e.kind else {
        unreachable!()
    };
    assert_eq!(targets[0].unit, "Bt1");
    assert_eq!(e.after["Bt1"].p, 1);
    assert!(matches!(
        targets[0].effect,
        Change::Damage { damage: 3, .. }
    ));
}
#[test]
fn rose_counters_an_attacker_once_per_slam_and_never_bounces() {
    let c = trial();
    let f = play(&c, &[unit(&c, "Rose")], &[unit(&c, "Rose")], 0);
    let returned = f
        .events
        .iter()
        .filter(|e| e.turn == 1)
        .filter_map(|e| match &e.kind {
            E::Slam { hits, .. } => Some(hits),
            _ => None,
        })
        .flatten()
        .flat_map(|h| &h.parts)
        .filter(|p| p.node == OriginNode::Kind(DamageKind::Thorns))
        .count();
    assert_eq!(returned, 2);
}

#[test]
fn adding_max_hp_before_a_sacrifice_changes_the_victim() {
    let c = trial();
    let team = |names: [&str; 3]| names.map(|name| unit(&c, name));
    let mut foe = unit(&c, "Guardian");
    foe.hp = 1000;
    for order in [
        ["Planter", "Pediatrician", "Ritualist"],
        ["Planter", "Ritualist", "Pediatrician"],
    ] {
        let mut allies = team(order);
        allies[0].hp = 6;
        let f = play(&c, &allies, &[foe.clone()], 0);
        let E::Node { sacrifice, c, .. } = &action(&f, Bone).kind else {
            unreachable!()
        };
        if order[1] == "Pediatrician" {
            assert_eq!(sacrifice.as_deref(), Some("A1"));
            assert_eq!(*c, 6);
        } else {
            assert_eq!(sacrifice.as_deref(), Some("At1"));
            assert_eq!(*c, 4);
        }
    }
}
