//! The rules being compared are opt-in. Test them with short, readable fights.
use arena_alchemy::{Ability::*, EventKind as E, Side::*, Trigger::*, *};

fn unit(trigger: Trigger, ability: Ability, dir: Side, level: u32) -> Unit {
    Unit {
        id: 1,
        looks: vec!["test".into()],
        battles: 1,
        p: 2,
        hp: 100,
        trigger,
        nodes: vec![Node {
            key: 1,
            ability,
            level,
            parent: -1,
            dir,
        }],
    }
}

fn setup(thing: Thing, on: On) -> Content {
    let mut c = Content::default();
    c.law.pipe = true;
    let mut give = c.abilities[&Shield].clone();
    give.acts = vec![Act {
        verb: Verb::Give,
        thing: Some(thing),
        me: false,
    }];
    c.abilities.insert(Y0, give);
    let mut tr = c.triggers[&Ashield].clone();
    tr.hear = Some(Hear {
        on,
        take: Some(thing),
        who: Who::Near,
        whose: Whose::Ours,
        every: 1,
    });
    c.triggers.insert(X0, tr);
    c
}

fn play(c: &Content, team: &[Unit]) -> Fight {
    let foes = [unit(Esummon, Shield, Up, 1)];
    for u in team.iter().chain(&foes) {
        u.validate(c).unwrap();
    }
    let full = fight(c, team, &foes, 0, Log::Full);
    let fast = fight(c, team, &foes, 0, Log::Result);
    assert_eq!(fast.stats, full.stats);
    assert_eq!(fast.winner, full.winner);
    assert!(full.triggers_per_turn.iter().all(|n| *n <= 10));
    full
}

#[test]
fn two_neighbours_receive_the_whole_number_and_only_one_shield_leaves() {
    let mut c = setup(Thing::Shield, On::Shield);
    let listener = unit(X0, Shot, Right, 1);
    let donor = unit(Start, Y0, Up, 10);
    for (leave, expected) in [(0, 0), (4, 5), (8, 10)] {
        c.law.leave = leave;
        let f = play(
            &c,
            &[
                listener.clone(),
                donor.clone(),
                listener.clone(),
                listener.clone(),
            ],
        );
        let queued: Vec<_> = f
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                E::Queue {
                    trigger: X0,
                    unit,
                    a,
                    ..
                } => Some((unit.as_str(), *a, e.after["A2"].sh)),
                _ => None,
            })
            .collect();
        assert_eq!(queued, [("A1", 10, expected), ("A3", 10, expected)]);
    }
}

#[test]
fn the_two_branches_add_their_own_levels_to_the_same_value() {
    let c = setup(Thing::Power, On::Power);
    let mut u = unit(X0, Shield, Up, 1);
    u.looks.push("test".into());
    u.nodes.push(Node {
        key: 2,
        ability: Shot,
        level: 2,
        parent: -1,
        dir: Right,
    });
    let f = play(&c, &[unit(Start, Y0, Up, 10), u]);
    let values: Vec<_> = f
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Node { unit, a, .. } if unit == "A2" => Some((*a, e.after["A1"].p)),
            _ => None,
        })
        .collect();
    assert_eq!(values, [(11, 2), (12, 2)]);
}

#[test]
fn frequency_counts_events_and_spends_nothing_on_skipped_events() {
    let mut c = setup(Thing::Shield, On::Shield);
    c.triggers
        .get_mut(&X0)
        .unwrap()
        .hear
        .as_mut()
        .unwrap()
        .every = 2;
    let f = play(&c, &[unit(Strike, Y0, Up, 8), unit(X0, Shot, Right, 1)]);
    let first = f
        .events
        .iter()
        .find(|e| matches!(e.kind, E::Queue { trigger: X0, .. }))
        .unwrap();
    // Two grants of ten, minus the two damage blocked in the first turn.
    assert_eq!(first.turn, 2);
    assert!(matches!(first.kind, E::Queue { a: 18, .. }));
    assert_eq!(first.after["A1"].sh, 0);
}

#[test]
fn invalid_ability_ratio_is_rejected_before_battle() {
    let mut c = setup(Thing::Shield, On::Shield);
    c.abilities.get_mut(&Y0).unwrap().worth = [1, 0];
    assert!(c.validate().unwrap_err().contains("worth"));
}
