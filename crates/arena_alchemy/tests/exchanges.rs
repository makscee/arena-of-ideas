use arena_alchemy::{Ability::*, EventKind as E, Side::*, Trigger::*, *};

fn piece(trigger: Trigger, ability: Ability, dir: Side, level: u32) -> Unit {
    Unit {
        id: 1,
        looks: vec!["test".into()],
        battles: 0,
        p: 1,
        hp: 20,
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
fn child(mut u: Unit, ability: Ability, level: u32, parent: i8, dir: Side) -> Unit {
    u.looks.push("test".into());
    u.nodes.push(Node {
        key: u.nodes.len() as u32 + 1,
        ability,
        level,
        parent,
        dir,
    });
    u
}
fn dummy(hp: u32) -> Unit {
    Unit {
        hp,
        ..piece(Esummon, Shield, Up, 1)
    }
}
fn play(a: &[Unit], b: &[Unit]) -> Fight {
    let c = Content::default();
    for u in a.iter().chain(b) {
        u.validate(&c).unwrap()
    }
    fight(&c, a, b, 0, Log::Full)
}
fn node<'a>(f: &'a Fight, id: &str, ab: Ability) -> &'a Event {
    f.events
        .iter()
        .find(|e| matches!(&e.kind,E::Node{ability,unit,..} if *ability==ab&&unit==id))
        .unwrap_or_else(|| panic!("no {ab:?} on {id}"))
}
fn woke(f: &Fight, id: &str, t: Trigger, n: u32) {
    assert!(
        f.events.iter().any(|e| e.turn == 1
            && matches!(&e.kind,E::Trigger{unit,trigger,a,..} if unit==id&&*trigger==t&&*a==n)),
        "expected {id} {t:?} {n}"
    )
}
#[test]
fn start_strike_and_branches_use_unbuffed_strike_power() {
    let fighter = child(piece(Strike, Strength, Up, 1), Shot, 2, -1, Right);
    let f = play(&[fighter], &[piece(Start, Shield, Up, 2)]);
    woke(&f, "B1", Start, 0);
    woke(&f, "A1", Strike, 1);
    let shield = node(&f, "B1", Shield);
    assert_eq!(shield.after["B1"].sh, 2);
    let strength = node(&f, "A1", Strength);
    assert!(shield.i < strength.i);
    assert_eq!(strength.after["A1"].p, 2);
    let shot = node(&f, "A1", Shot);
    assert!(matches!(shot.kind, E::Node { a: 3, c: 1, .. }));
    // Original strike of 1 plus missile of 3, less 2 shield.
    let slam = f
        .events
        .iter()
        .find(|e| matches!(e.kind, E::Slam { .. }))
        .unwrap();
    assert_eq!(slam.after["B1"].hp, 18);
}
#[test]
fn fully_blocked_damage_wakes_taken_and_dealt() {
    let f = play(
        &[piece(Taken, Heal, Up, 1), piece(Start, Shield, Left, 2)],
        &[dummy(20), piece(Dealt, Ricochet, Right, 2)],
    );
    woke(&f, "A1", Taken, 1);
    woke(&f, "B2", Dealt, 1);
    assert_eq!(node(&f, "A1", Heal).after["A1"].hp, 20);
    let E::Node { a, c, targets, .. } = &node(&f, "B2", Ricochet).kind else {
        panic!()
    };
    assert_eq!((*a, *c, targets[0].unit.as_str()), (1, 3, "A1"));
    assert!(
        f.events
            .iter()
            .filter(|e| e.turn == 1 && matches!(e.kind, E::Trigger { trigger: Dealt, .. }))
            .count()
            == 1
    )
}
#[test]
fn ricochet_carries_count_expose_is_consumed_once() {
    let u = child(
        child(piece(Start, Expose, Right, 1), Ricochet, 2, 0, Up),
        Plague,
        1,
        1,
        Up,
    );
    let f = play(&[u], &[dummy(20)]);
    let E::Node { targets, .. } = &node(&f, "A1", Ricochet).kind else {
        panic!()
    };
    assert_eq!(
        targets[0].effect,
        Change::Damage {
            a: 2,
            c: 3,
            damage: 6,
            exposed: true
        }
    );
    assert_eq!(node(&f, "A1", Plague).after["B1"].plague, 6);
    assert_eq!(node(&f, "A1", Plague).after["B1"].expose, 0);
}
#[test]
fn split_rounds_up_and_right_tracks_the_other_target() {
    let u = child(piece(Start, Split, Right, 5), Bomb, 2, 0, Right);
    let f = play(std::slice::from_ref(&u), &[dummy(20), dummy(20)]);
    let E::Node { a, targets, .. } = &node(&f, "A1", Split).kind else {
        panic!()
    };
    assert_eq!((*a, targets.len()), (3, 2));
    assert_ne!(targets[0].unit, targets[1].unit);
    assert_eq!(node(&f, "A1", Bomb).after["B2"].bomb, 5);
    let solo = play(&[u], &[dummy(20)]);
    assert!(matches!(
        node(&solo, "A1", Bomb).kind,
        E::Node { fizzle: true, .. }
    ))
}
#[test]
fn sacrificed_hp_multiplies_hits_and_death_uses_max_hp() {
    let u = child(piece(Start, Bone, Up, 3), Plague, 1, 0, Up);
    let f = play(
        &[u, dummy(2), piece(Adeath, Strength, Up, 1)],
        &[dummy(30), piece(Edeath, Shield, Up, 1)],
    );
    let E::Node {
        a, c, sacrifice, ..
    } = &node(&f, "A1", Bone).kind
    else {
        panic!()
    };
    assert_eq!((*a, *c, sacrifice.as_deref()), (3, 2, Some("A2")));
    assert_eq!(
        node(&f, "A1", Plague)
            .after
            .values()
            .map(|s| s.plague)
            .sum::<u32>(),
        8
    );
    woke(&f, "A3", Adeath, 2);
    woke(&f, "B2", Edeath, 2)
}
#[test]
fn bomb_hits_only_surviving_allies_in_next_slam() {
    let f = play(&[piece(Start, Bomb, Right, 3)], &[dummy(1), dummy(4)]);
    let i = f
        .events
        .iter()
        .position(|e| matches!(e.kind, E::Bomb { .. }))
        .unwrap();
    assert_eq!(f.events[i].after["B2"].hp, 4);
    let next = f.events[i + 1..]
        .iter()
        .find(|e| matches!(e.kind, E::Slam { .. }))
        .unwrap();
    assert_eq!(next.after["B2"].hp, 1);
    assert_eq!(next.after["A1"].hp, 19)
}
#[test]
fn treant_and_reanimate_feed_both_summon_triggers() {
    let u = child(piece(Start, Treant, Up, 3), Vitality, 1, 0, Up);
    let f = play(
        &[u, piece(Asummon, Strength, Left, 1)],
        &[piece(Esummon, Expose, Right, 1)],
    );
    woke(&f, "A2", Asummon, 3);
    woke(&f, "B1", Esummon, 3);
    let state = node(&f, "A1", Vitality).after["At1"];
    assert_eq!((state.p, state.hp, state.max), (2, 7, 7));
    assert_eq!(node(&f, "A2", Strength).after["At1"].p, 4);
    assert_eq!(node(&f, "B1", Expose).after["At1"].expose, 1);
    let g = play(
        &[
            dummy(1),
            piece(Adeath, Reanimate, Up, 3),
            piece(Asummon, Strength, Left, 1),
        ],
        &[piece(Esummon, Expose, Right, 1)],
    );
    let state = node(&g, "A2", Reanimate).after["A1"];
    assert_eq!(
        (state.alive, state.hp, state.max, state.rank),
        (true, 4, 4, 2)
    );
    woke(&g, "A3", Asummon, 4);
    woke(&g, "B1", Esummon, 4)
}
#[test]
fn plague_tick_raises_skeleton_for_opposite_team() {
    let f = play(
        &[
            piece(Start, Plague, Right, 3),
            piece(Asummon, Strength, Left, 1),
        ],
        &[dummy(4), piece(Esummon, Expose, Right, 1)],
    );
    let e = f
        .events
        .iter()
        .find(|e| matches!(e.kind, E::Summon { .. }))
        .unwrap();
    assert_eq!(
        f.units.iter().find(|u| u.id == "At1").unwrap().look,
        "Skeleton"
    );
    assert_eq!((e.after["At1"].p, e.after["At1"].hp), (2, 3));
    assert!(matches!(f.events[e.cause.unwrap()].kind, E::Death { .. }));
    woke(&f, "A2", Asummon, 3);
    woke(&f, "B2", Esummon, 3);
}
#[test]
fn shield_heal_power_react_to_actual_gain_and_reference() {
    let f = play(
        &[
            piece(Start, Shield, Up, 3),
            piece(Ashield, Vitality, Left, 2),
            piece(Ahp, Strength, Left, 1),
            piece(Apower, Shot, Right, 1),
        ],
        &[piece(Eshield, Expose, Right, 1)],
    );
    woke(&f, "A2", Ashield, 3);
    woke(&f, "B1", Eshield, 3);
    woke(&f, "A3", Ahp, 5);
    woke(&f, "A4", Apower, 3);
    assert_eq!(node(&f, "A3", Strength).after["A1"].p, 4);
    assert_eq!(node(&f, "B1", Expose).after["A1"].expose, 1);
    let g = play(
        &[piece(Taken, Heal, Up, 5), piece(Ahp, Shield, Left, 1)],
        &[dummy(20)],
    );
    woke(&g, "A2", Ahp, 1);
    assert_eq!(node(&g, "A1", Heal).after["A1"].hp, 20);
    assert_eq!(node(&g, "A2", Shield).after["A1"].sh, 2)
}
#[test]
fn shared_budget_drops_a_repeating_chain() {
    let f = play(
        &[
            piece(Start, Strength, Up, 1),
            piece(Apower, Strength, Up, 1),
            piece(Apower, Strength, Up, 1),
        ],
        &[piece(Strike, Shield, Up, 1)],
    );
    assert_eq!(f.triggers_per_turn[0], 10);
    assert!(f.spent);
    assert!(
        f.events
            .iter()
            .any(|e| matches!(&e.kind,E::Spent{dropped} if !dropped.is_empty()) && e.budget == 0)
    )
}
#[test]
fn summon_limit_and_fatigue() {
    let u = child(piece(Start, Ricochet, Right, 10), Treant, 2, 0, Up);
    let f = play(&[u], &[dummy(30)]);
    let E::Node { targets, .. } = &node(&f, "A1", Treant).kind else {
        panic!()
    };
    assert_eq!(targets.len(), 8);
    let front = node(&f, "A1", Treant).after["At6"];
    assert_eq!((front.rank, front.p, front.hp), (0, 10, 15));
    let shield = piece(Start, Shield, Up, 200);
    let g = play(
        &[shield.clone(), piece(Taken, Heal, Up, 3)],
        &[shield, piece(Taken, Heal, Up, 3)],
    );
    let fatigue = g
        .events
        .iter()
        .filter(|e| matches!(e.kind, E::Fatigue { .. }))
        .collect::<Vec<_>>();
    assert_eq!(fatigue[0].turn, 8);
    assert_eq!(fatigue[0].after["A1"].sh, 192);
    assert_eq!(fatigue[0].after["A1"].hp, 18);
    assert_eq!(fatigue[1].after["A1"].hp, 14);
    assert_eq!(g.stats[1].triggers, 0);
    assert_eq!((g.winner, g.turns), (Winner::Draw, 11))
}
