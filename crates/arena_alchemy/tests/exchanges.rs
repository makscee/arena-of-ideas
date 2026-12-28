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
    let c = Content::default();
    let scaled = |t: Trigger, raw: u32| {
        let [num, den] = c.triggers[&t].mult;
        (raw as u64 * num as u64).div_ceil(den as u64) as u32
    };
    woke(&f, "A3", Adeath, scaled(Adeath, 2));
    // A sacrifice has no opposing killer.
    assert!(!f.events.iter().any(|e| e.turn == 1
        && matches!(
            e.kind,
            E::Queue {
                trigger: Edeath,
                ..
            }
        )))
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
    let c = Content::default();
    let scaled = |t: Trigger, raw: u32| {
        let [num, den] = c.triggers[&t].mult;
        (raw as u64 * num as u64).div_ceil(den as u64) as u32
    };
    woke(&f, "A2", Asummon, scaled(Asummon, 3));
    woke(&f, "B1", Esummon, scaled(Esummon, 3));
    let state = node(&f, "A1", Vitality).after["At1"];
    assert_eq!((state.p, state.hp, state.max), (2, 7, 7));
    let str_gain = (scaled(Asummon, 3) + 1).div_ceil(2);
    assert_eq!(node(&f, "A2", Strength).after["At1"].p, 2 + str_gain);
    assert_eq!(node(&f, "B1", Expose).after["At1"].expose, 1);
    let g = play(
        &[
            dummy(1),
            piece(Adeath, Reanimate, Up, 3),
            piece(Asummon, Strength, Left, 1),
        ],
        &[piece(Esummon, Expose, Right, 1)],
    );
    let revived_hp = scaled(Adeath, 1) + 3;
    let state = node(&g, "A2", Reanimate).after["A1"];
    assert_eq!(
        (state.alive, state.hp, state.max, state.rank),
        (true, revived_hp as i32, revived_hp, 2)
    );
    woke(&g, "A3", Asummon, scaled(Asummon, revived_hp));
    woke(&g, "B1", Esummon, scaled(Esummon, revived_hp))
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
    let c = Content::default();
    let scaled = |t: Trigger, raw: u32| {
        let [num, den] = c.triggers[&t].mult;
        (raw as u64 * num as u64).div_ceil(den as u64) as u32
    };
    woke(&f, "A2", Asummon, scaled(Asummon, 3));
    woke(&f, "B2", Esummon, scaled(Esummon, 3));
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
    let c = Content::default();
    let scaled = |t: Trigger, raw: u32| {
        let [num, den] = c.triggers[&t].mult;
        (raw as u64 * num as u64).div_ceil(den as u64) as u32
    };
    woke(&f, "A2", Ashield, scaled(Ashield, 3));
    woke(&f, "B1", Eshield, scaled(Eshield, 3));
    let healed = scaled(Ashield, 3) + 2;
    let power = (scaled(Ahp, healed) + 1).div_ceil(2);
    woke(&f, "A3", Ahp, scaled(Ahp, healed));
    woke(&f, "A4", Apower, scaled(Apower, power));
    assert_eq!(node(&f, "A3", Strength).after["A1"].p, 1 + power);
    assert_eq!(node(&f, "B1", Expose).after["A1"].expose, 1);
    let g = play(
        &[piece(Taken, Heal, Up, 5), piece(Ahp, Shield, Left, 1)],
        &[dummy(20)],
    );
    woke(&g, "A2", Ahp, scaled(Ahp, 1));
    assert_eq!(node(&g, "A1", Heal).after["A1"].hp, 20);
    assert_eq!(node(&g, "A2", Shield).after["A1"].sh, scaled(Ahp, 1) + 1)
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
    let c = Content::default();
    let fatigue = g
        .events
        .iter()
        .filter(|e| matches!(e.kind, E::Fatigue { .. }))
        .collect::<Vec<_>>();
    let loss0 = (20u64 * c.fatigue_percent as u64).div_ceil(100) as i32;
    let loss1 = (20u64 * (c.fatigue_percent * 2) as u64).div_ceil(100) as i32;
    assert_eq!(fatigue[0].turn, c.fatigue_turn);
    assert_eq!(fatigue[0].after["A1"].sh, 200 - c.fatigue_turn);
    assert_eq!(fatigue[0].after["A1"].hp, 20 - loss0);
    assert_eq!(fatigue[1].after["A1"].hp, 20 - loss0 - loss1);
    assert_eq!(g.stats[1].triggers, 0);
    assert_eq!(g.winner, Winner::Draw);
    // Both rows lose the same rounded, escalating damage through shields.
    let mut remaining = 20u32;
    let mut rounds = 0;
    while remaining > 0 {
        rounds += 1;
        remaining = remaining.saturating_sub((20 * rounds * c.fatigue_percent).div_ceil(100));
    }
    assert_eq!(g.turns, c.fatigue_turn + rounds - 1);
}

#[test]
fn start_changes_the_first_striker_and_its_power_before_damage_lands() {
    let f = play(
        &[piece(Start, Strength, Up, 3)],
        &[piece(Start, Treant, Up, 5)],
    );
    let strikes: Vec<_> = f
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Strike { unit, a, .. } if e.turn == 1 => Some((unit.as_str(), *a)),
            _ => None,
        })
        .collect();
    assert_eq!(strikes, [("A1", 3), ("Bt1", 3)]);
    let mut c = Content {
        summon_at: SummonAt::Back,
        ..Content::default()
    };
    c.triggers.get_mut(&Taken).unwrap().mult = [3, 2];
    let g = fight(
        &c,
        &[piece(Taken, Heal, Up, 1)],
        &[piece(Start, Treant, Up, 5)],
        0,
        Log::Full,
    );
    assert_eq!(node(&g, "B1", Treant).after["Bt1"].rank, 1);
    woke(&g, "A1", Taken, 2)
}
#[test]
fn both_damage_triggers_scale_the_blocked_hit_rounding_up() {
    let f = play(
        &[piece(Taken, Heal, Up, 1), piece(Start, Shield, Left, 7)],
        &[Unit { p: 5, ..dummy(5) }, piece(Dealt, Shot, Right, 1)],
    );
    woke(&f, "A1", Taken, 3);
    let [num, den] = Content::default().triggers[&Dealt].mult;
    woke(&f, "B2", Dealt, (5 * num).div_ceil(den));
    assert_eq!(node(&f, "A1", Heal).after["A1"].hp, 20);
}
#[test]
fn expose_levels_double_whole_hits_including_the_first_strike() {
    let f = play(
        &[child(piece(Start, Expose, Right, 2), Ricochet, 2, 0, Up)],
        &[dummy(20)],
    );
    assert_eq!(node(&f, "A1", Expose).after["B1"].expose, 2);
    assert_eq!(node(&f, "A1", Ricochet).after["B1"].expose, 1);
    let slam = f
        .events
        .iter()
        .find(|e| matches!(e.kind, E::Slam { .. }))
        .unwrap();
    assert_eq!(slam.after["B1"].hp, 10);
    assert_eq!(slam.after["B1"].expose, 0)
}
#[test]
fn surviving_plague_bypasses_shield_without_waking_damage_triggers() {
    let f = play(
        &[piece(Start, Plague, Right, 3)],
        &[piece(Taken, Heal, Up, 2), piece(Start, Shield, Left, 10)],
    );
    let e = f
        .events
        .iter()
        .find(|e| matches!(&e.kind,E::Slam{kind,..} if kind=="plague"))
        .unwrap();
    assert_eq!((e.after["B1"].sh, e.after["B1"].hp), (9, 17));
    assert_eq!(
        f.events
            .iter()
            .filter(|e| e.turn == 1 && matches!(e.kind, E::Trigger { trigger: Taken, .. }))
            .count(),
        1
    )
}
#[test]
fn left_of_heal_reaches_the_ally_missing_most_hp() {
    let chain = child(piece(Dealt, Heal, Up, 1), Shield, 1, 0, Left);
    let f = play(&[dummy(20), chain, dummy(1)], &[dummy(20)]);
    assert_eq!(node(&f, "A2", Shield).after["A1"].sh, 3);
}
#[test]
fn spent_revival_is_skipped_when_the_same_ally_dies_twice() {
    // Reanimate brings the front back. A second death reaction sacrifices
    // that same ally again before the next turn.
    let mut c = Content::default();
    c.triggers.get_mut(&Adeath).unwrap().r#where = Where::Any;
    let f = fight(
        &c,
        &[
            dummy(1),
            piece(Adeath, Reanimate, Up, 1),
            piece(Adeath, Bone, Up, 1),
        ],
        &[dummy(50)],
        0,
        Log::Full,
    );
    let results: Vec<_> = f
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Node {
                ability: Reanimate,
                fizzle,
                ..
            } if e.turn == 1 => Some(*fizzle),
            _ => None,
        })
        .collect();
    assert_eq!(results, [false, true]);
}
#[test]
fn optional_per_unit_limit_stops_repeated_reactions() {
    let c = Content {
        unit_triggers_per_turn: 1,
        ..Content::default()
    };
    let f = fight(
        &c,
        &[
            piece(Start, Strength, Up, 1),
            piece(Apower, Strength, Up, 1),
            piece(Apower, Strength, Up, 1),
        ],
        &[dummy(20)],
        0,
        Log::Full,
    );
    assert_eq!(f.triggers_per_turn[0], 3);
    assert!(!f.spent)
}
#[test]
fn an_exposed_bone_hit_saturates_instead_of_losing_damage() {
    let cannon = child(piece(Start, Expose, Right, 1), Bone, 299_999_999, 0, Up);
    let f = play(&[cannon, dummy(3)], &[dummy(CAP)]);
    let E::Node { targets, .. } = &node(&f, "A1", Bone).kind else {
        panic!()
    };
    assert_eq!(
        targets[0].effect,
        Change::Damage {
            a: CAP,
            c: 1,
            damage: CAP,
            exposed: true
        }
    );
    assert_eq!(f.biggest_hit, CAP)
}

#[test]
fn experimental_repeats_charge_the_correct_actor() {
    let a = [
        piece(Start, Strength, Up, 3),
        piece(Apower, Strength, Up, 1),
        piece(Apower, Strength, Up, 1),
    ];
    for (reaction, expected, remaining) in [
        (Reaction::Normal, 10, 0),
        (Reaction::Half, 10, 0),
        (Reaction::Split, 5, 5),
        (Reaction::Rising, 6, 0),
    ] {
        let mut c = Content {
            reaction,
            ..Content::default()
        };
        // Isolate repeat pricing from the shop's current multiplier.
        c.triggers.get_mut(&Apower).unwrap().mult = [2, 1];
        let f = fight(&c, &a, &[dummy(500)], 0, Log::Full);
        let triggers: Vec<_> = f
            .events
            .iter()
            .filter(|e| e.turn == 1 && matches!(e.kind, E::Trigger { .. }))
            .collect();
        assert_eq!(f.triggers_per_turn[0], expected);
        assert_eq!(triggers.len(), expected as usize);
        assert_eq!(triggers.last().unwrap().budget, remaining);
        if reaction == Reaction::Half {
            // The first two Empowered units each react to a gain of 2 power.
            // A second activation of A3 halves its own queued 6, rounding up.
            let E::Trigger { a, .. } = triggers[3].kind else {
                unreachable!()
            };
            assert_eq!(a, 3);
        }
        let g = fight(&c, &a, &[dummy(500)], 0, Log::Result);
        assert_eq!(f.triggers_per_turn, g.triggers_per_turn);
        assert_eq!(f.winner, g.winner);
    }
}

#[test]
fn dealt_timing_variants_distinguish_ability_hits_and_strikes() {
    let allies = [
        piece(Strike, Shot, Right, 4),
        piece(Dealt, Shot, Right, 1),
        piece(Dealt, Shot, Right, 1),
    ];
    for reaction in [Reaction::Normal, Reaction::Strikes, Reaction::First] {
        let mut c = Content {
            reaction,
            ..Content::default()
        };
        c.triggers.get_mut(&Dealt).unwrap().r#where = Where::Any;
        c.triggers.get_mut(&Dealt).unwrap().mult = [1, 1];
        let f = fight(&c, &allies, &[dummy(500)], 0, Log::Full);
        for turn in 1..=2 {
            let values: Vec<_> = f
                .events
                .iter()
                .filter_map(|e| match &e.kind {
                    E::Trigger {
                        trigger: Dealt, a, ..
                    } if e.turn == turn => Some(*a),
                    _ => None,
                })
                .collect();
            match reaction {
                Reaction::First => assert_eq!(values, [6, 6]),
                Reaction::Strikes => assert_eq!(values, [1, 1]),
                _ => assert!(values.starts_with(&[6, 6, 7, 7])),
            }
        }
    }
}

fn first_queues(f: &Fight, t: Trigger) -> Vec<(&str, u32, Option<&str>)> {
    f.events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Queue {
                unit,
                trigger,
                a,
                that,
                ..
            } if e.turn == 1 && *trigger == t => Some((unit.as_str(), *a, that.as_deref())),
            _ => None,
        })
        .collect()
}

#[test]
fn slam_uses_the_old_front_and_neighbours_even_when_both_fronts_die() {
    let a = [
        dummy(1),
        piece(Edeath, Shield, Up, 1),
        piece(Edeath, Shield, Up, 1),
        piece(Ehurt, Shield, Up, 1),
    ];
    let f = play(&a, &[dummy(1), dummy(50)]);
    assert_eq!(first_queues(&f, Edeath), [("A2", 1, None)]);
    // Enemy Hurt wants the front unit alive. Whoever steps up was not hit.
    assert!(first_queues(&f, Ehurt).is_empty());
    let f = play(&a[1..], &[dummy(2), dummy(50)]);
    assert_eq!(first_queues(&f, Ehurt), [("A3", 1, Some("B1"))]);

    let f = play(
        &[
            dummy(1),
            piece(Dealt, Shield, Up, 1),
            piece(Dealt, Shield, Up, 1),
        ],
        &[dummy(50)],
    );
    assert_eq!(first_queues(&f, Dealt), [("A2", 1, Some("B1"))]);
}

#[test]
fn simultaneous_deaths_do_not_make_a_second_neighbour() {
    // Split kills the first two. The back unit hears only the second.
    let a = [dummy(1), dummy(1), piece(Adeath, Shield, Up, 1)];
    let b = [piece(Start, Split, Right, 4)];
    let c = Content::default();
    let f = (0..100)
        .map(|s| fight(&c, &a, &b, s, Log::Full))
        .find(|f| {
            f.events
                .iter()
                .any(|e| e.turn == 1 && matches!(&e.kind,E::Death{unit,..} if unit=="A2"))
        })
        .unwrap();
    let deaths: Vec<_> = f
        .events
        .iter()
        .filter_map(|e| match e.kind {
            E::Queue {
                trigger: Adeath, ..
            } if e.turn == 1 => Some(&f.events[e.cause.unwrap()].kind),
            _ => None,
        })
        .collect();
    assert!(matches!(deaths.as_slice(), [E::Death{unit,..}] if unit=="A2"));
}

#[test]
fn new_front_treant_moves_the_strike_next_to_a_different_listener() {
    let f = play(
        &[
            piece(Dealt, Shield, Up, 1),
            piece(Dealt, Shield, Up, 1),
            piece(Start, Treant, Up, 2),
        ],
        &[dummy(50)],
    );
    assert_eq!(first_queues(&f, Dealt), [("A1", 1, Some("B1"))]);
}

#[test]
fn enemy_hurt_counts_others_blocked_hits_once_and_ignores_the_back() {
    let mut c = Content::default();
    c.triggers.get_mut(&Ehurt).unwrap().mult = [1, 1];
    let a = [
        piece(Ehurt, Shot, Right, 2),
        piece(Start, Split, Right, 4),
        piece(Start, Shot, Right, 3),
    ];
    let b = [piece(Start, Shield, Up, 100), dummy(20)];
    let f = fight(&c, &a, &b, 0, Log::Full);
    // The front listener's own strike and follow-up missile never count.
    assert_eq!(first_queues(&f, Ehurt), [("A1", 5, Some("B1"))]);
    let f = fight(
        &c,
        &[piece(Ehurt, Shot, Right, 2), piece(Start, Plague, Right, 2)],
        &[dummy(500)],
        0,
        Log::Full,
    );
    assert!(
        !f.events
            .iter()
            .any(|e| matches!(e.kind, E::Queue { trigger: Ehurt, .. }))
    );
}

#[test]
fn bone_victim_wakes_the_other_neighbour_only() {
    let f = play(
        &[
            dummy(1),
            piece(Adeath, Bone, Right, 1),
            dummy(2),
            piece(Adeath, Shield, Up, 1),
        ],
        &[dummy(100)],
    );
    assert_eq!(
        first_queues(&f, Adeath),
        [("A2", 1, Some("B1")), ("A4", 1, None)]
    );
}

#[test]
fn no_shop_hero_feeds_its_own_trigger() {
    let c = Content::default();
    for h in &c.heroes {
        // Also cover silent first triggers (no partner casts in this test).
        assert!(
            !matches!(
                (h.trigger, h.ability),
                (Adeath | Dealt | Ehurt, Treant | Reanimate)
            ),
            "{}",
            h.name
        );
        for n in 0..=4 {
            for i in 0..=n {
                let mut row = vec![dummy(1); n];
                row.insert(i, make(&c, 9, h));
                let id = format!("A{}", i + 1);
                // No opposing summons and no healing on their side, so
                // the plain bodies on both sides have no active trigger.
                let wall = Unit {
                    p: 5,
                    trigger: Ahp,
                    ..dummy(100)
                };
                let f = fight(&c, &row, &[wall], 0, Log::Full);
                assert!(
                    f.stats
                        .iter()
                        .enumerate()
                        .all(|(j, s)| i == j || s.triggers == 0),
                    "{}",
                    h.name
                );
                for e in &f.events {
                    let E::Queue { unit, trigger, .. } = &e.kind else {
                        continue;
                    };
                    if *unit != id || *trigger == Edeath {
                        continue;
                    }
                    let cause = &f.events[e.cause.unwrap()];
                    match &cause.kind {
                        E::Death { unit: v, .. } => {
                            assert!(!v.starts_with("At"), "{}", h.name);
                            assert!(
                                !matches!(&f.events[cause.cause.unwrap()].kind,E::Node{unit,..} if unit==&id),
                                "{}",
                                h.name
                            );
                        }
                        E::Node { unit, .. } => assert_ne!(unit, &id, "{}", h.name),
                        E::Slam { hits, .. } if matches!(trigger, Ehurt | Dealt) => {
                            assert!(
                                hits.iter().any(|hit| hit.unit.starts_with('B')
                                    && hit.parts.iter().any(|p| p.src.as_ref() != Some(&id))),
                                "{}",
                                h.name
                            );
                        }
                        _ => (),
                    }
                }
            }
        }
    }
}

#[test]
fn ropes_check_the_source_neighbour_and_mark_uncertain_front_hits() {
    let c = Content::default();
    let mut row = [
        piece(Start, Shot, Right, 1),
        piece(Dealt, Shield, Up, 1),
        piece(Dealt, Shield, Up, 1),
        piece(Ehurt, Shield, Up, 1),
    ];
    for (i, u) in row.iter_mut().enumerate() {
        u.id = i as u32 + 1;
    }
    let edges = |row: &[Unit]| {
        links(&c, row)
            .into_iter()
            .filter(|l| l.from == 1)
            .map(|l| (l.to, l.maybe))
            .collect::<Vec<_>>()
    };
    assert_eq!(edges(&row), [(2, false), (4, true)]);
    row[0].trigger = Edeath;
    assert_eq!(edges(&row), [(2, false), (4, true)]);
    row.swap(1, 2);
    assert_eq!(edges(&row), [(3, false), (4, true)]);
}

#[test]
fn the_killing_hit_belongs_to_the_finisher_and_its_neighbours() {
    let c = Content::default();
    let f = play(
        &[
            piece(Edeath, Shield, Up, 1),
            piece(Edeath, Shield, Up, 1),
            piece(Edeath, Shield, Up, 1),
        ],
        &[dummy(1), dummy(50)],
    );
    let [num, den] = c.triggers[&Edeath].mult;
    let a = num.div_ceil(den);
    assert_eq!(first_queues(&f, Edeath), [("A1", a, None), ("A2", a, None)]);
}

#[test]
fn neighbour_damage_adds_both_sources_before_rounding() {
    let f = play(
        &[
            piece(Start, Shot, Right, 2),
            piece(Dealt, Shield, Up, 1),
            piece(Start, Shot, Right, 1),
            piece(Start, Shot, Right, 10),
        ],
        &[dummy(100)],
    );
    // Two missiles and the normal strike. Ignore the far missile.
    assert_eq!(first_queues(&f, Dealt), [("A2", 1, Some("B1"))]);
}
