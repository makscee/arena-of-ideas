//! Focused fights for optional rules that do not appear in the live content.
use arena_alchemy::{Ability::*, EventKind as E, Side::*, Trigger::*, *};

fn piece(t: Trigger, a: Ability, dir: Side, level: u32) -> Unit {
    Unit {
        id: 1,
        looks: vec!["test".into()],
        p: 2,
        hp: 100,
        trigger: t,
        battles: 1,
        nodes: vec![Node {
            key: 1,
            ability: a,
            level,
            parent: -1,
            dir,
        }],
    }
}
fn idle() -> Unit {
    piece(Esummon, Shield, Up, 1)
}
fn listener(c: &mut Content, t: Trigger, on: On, who: Who, whose: Whose) {
    let mut d = c.triggers[&Ashield].clone();
    d.mult = [1, 1];
    d.hear = Some(Hear {
        on,
        who,
        whose,
        take: None,
        every: 1,
    });
    c.triggers.insert(t, d);
}
fn give(c: &mut Content, a: Ability, item: Thing) {
    let mut d = c.abilities[&Shield].clone();
    d.acts = vec![Act {
        verb: Verb::Give,
        thing: Some(item),
        me: false,
    }];
    c.abilities.insert(a, d);
}
fn lab() -> Content {
    let mut c = Content::default();
    c.law.pipe = true;
    give(&mut c, Y0, Thing::Shield);
    give(&mut c, Y1, Thing::Hp);
    let mut bolt = c.abilities[&Shot].clone();
    bolt.acts = vec![Act {
        verb: Verb::Hit,
        thing: None,
        me: false,
    }];
    c.abilities.insert(Y2, bolt);
    listener(&mut c, X0, On::Shield, Who::Near, Whose::Ours);
    c
}
fn play(c: &Content, team: &[Unit], foes: &[Unit]) -> Fight {
    c.validate().unwrap();
    for u in team.iter().chain(foes) {
        u.validate(c).unwrap();
    }
    let f = fight(c, team, foes, 0, Log::Full);
    let quick = fight(c, team, foes, 0, Log::Result);
    assert_eq!(f.stats, quick.stats);
    assert_eq!(f.winner, quick.winner);
    assert_eq!(f.turns, quick.turns);
    assert_eq!(f.triggers_per_turn, quick.triggers_per_turn);
    assert!(f.triggers_per_turn.iter().all(|n| *n <= c.budget));
    f
}
fn fired(f: &Fight, turn: u32, t: Trigger) -> Vec<u32> {
    f.events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Trigger { trigger, a, .. } if e.turn == turn && *trigger == t => Some(*a),
            _ => None,
        })
        .collect()
}

#[test]
fn separate_the_cost_from_the_amount_heard() {
    let mut c = lab();
    let d = c.triggers.get_mut(&X0).unwrap();
    d.mult = [1, 2];
    d.hear.as_mut().unwrap().take = Some(Thing::Shield);
    let team = [piece(Strike, Y0, Up, 8), piece(X0, Y2, Right, 1)];
    for (mode, remains, next) in [
        ("default", 5, 7),
        ("deposit", 5, 5),
        ("receipt", 5, 5),
        ("drain", 0, 5),
        ("defend", 7, 8),
    ] {
        c.law.probe = Probe {
            deposit: mode == "deposit",
            receipt: mode == "receipt",
            drain: mode == "drain",
            defend: mode == "defend",
            ..Probe::default()
        };
        let f = play(&c, &team, &[idle()]);
        assert_eq!(fired(&f, 1, X0), [5]);
        assert_eq!(fired(&f, 2, X0), [next]);
        let q = f
            .events
            .iter()
            .find(|e| matches!(e.kind, E::Queue { trigger: X0, .. }))
            .unwrap();
        assert_eq!(q.after["A1"].sh, remains);
    }
}

#[test]
fn accumulate_only_skipped_events_without_a_resource_pool() {
    let mut c = lab();
    listener(&mut c, X0, On::Strikes, Who::Near, Whose::Ours);
    c.triggers
        .get_mut(&X0)
        .unwrap()
        .hear
        .as_mut()
        .unwrap()
        .every = 2;
    for (bank, amount) in [(false, 2), (true, 4)] {
        c.law.probe.bank = bank;
        let f = play(&c, &[idle(), piece(X0, Y2, Right, 1)], &[idle()]);
        assert!(fired(&f, 1, X0).is_empty());
        assert_eq!(fired(&f, 2, X0), [amount]);
        assert_eq!(fired(&f, 4, X0), [amount]);
    }
}

#[test]
fn stop_the_hit_from_bouncing_back_to_its_only_author() {
    let mut c = lab();
    listener(&mut c, X0, On::Hurt, Who::Front, Whose::Theirs);
    for (external, count) in [(false, 10), (true, 1)] {
        c.law.probe.external = external;
        let f = play(&c, &[idle(), piece(X0, Y2, Right, 1)], &[idle()]);
        assert_eq!(fired(&f, 1, X0).len(), count);
    }
}

#[test]
fn a_missed_action_can_be_heard_but_only_on_the_next_turn() {
    let mut c = lab();
    c.budget = 1; // tiny fixture to make the missed action unambiguous
    c.triggers.get_mut(&X0).unwrap().hear.as_mut().unwrap().take = Some(Thing::Shield);
    listener(&mut c, X1, On::Denied, Who::Near, Whose::Ours);
    for (room, left) in [(false, 0), (true, 8)] {
        c.law.probe.room = room;
        let f = play(
            &c,
            &[
                piece(Start, Y0, Up, 8),
                piece(X0, Y2, Right, 1),
                piece(X1, Y2, Right, 1),
            ],
            &[idle()],
        );
        let spent = f
            .events
            .iter()
            .find(|e| matches!(e.kind, E::Spent { .. }))
            .unwrap();
        assert_eq!(spent.after["A1"].sh, left);
        assert!(fired(&f, 1, X1).is_empty());
        assert_eq!(fired(&f, 2, X1), [1]);
        assert!(fired(&f, 3, X1).is_empty());
    }
}

#[test]
fn blocked_damage_and_health_lost_are_distinct() {
    let mut c = lab();
    listener(&mut c, X0, On::Block, Who::Near, Whose::Ours);
    listener(&mut c, X1, On::Wound, Who::Any, Whose::Ours);
    let mut foe = idle();
    foe.p = 7;
    let f = play(
        &c,
        &[
            piece(Start, Y0, Up, 3),
            piece(X0, Y2, Right, 1),
            piece(X1, Y2, Right, 1),
        ],
        &[foe],
    );
    assert_eq!(fired(&f, 1, X0), [3]);
    assert_eq!(fired(&f, 1, X1), [4]);
}
#[test]
fn actual_healing_is_separate_from_overheal() {
    let mut c = lab();
    listener(&mut c, X0, On::Mend, Who::Near, Whose::Ours);
    listener(&mut c, X1, On::Hp, Who::Any, Whose::Ours);
    let f = play(
        &c,
        &[
            piece(Strike, Y1, Up, 8),
            piece(X0, Y2, Right, 1),
            piece(X1, Y2, Right, 1),
        ],
        &[idle()],
    );
    assert!(fired(&f, 1, X0).is_empty());
    assert_eq!(fired(&f, 1, X1), [10]);
    assert_eq!(fired(&f, 2, X0), [2]);
    assert_eq!(fired(&f, 2, X1), [8]);
}

#[test]
fn the_new_front_inherits_only_the_fallen_front() {
    let mut c = lab();
    listener(&mut c, X0, On::Inherit, Who::Me, Whose::Ours);
    let mut first = idle();
    first.hp = 2;
    let f = play(
        &c,
        &[first, piece(X0, Y2, Right, 1), piece(X0, Y2, Right, 1)],
        &[idle()],
    );
    assert_eq!(fired(&f, 1, X0), [2]);
}

#[test]
fn retreat_swaps_one_pair_and_only_the_moved_unit_emits_its_power() {
    let mut c = lab();
    listener(&mut c, X0, On::Shift, Who::Near, Whose::Ours);
    c.abilities.get_mut(&Y0).unwrap().acts.push(Act {
        verb: Verb::Retreat,
        thing: None,
        me: true,
    });
    let mut v = piece(Start, Y0, Up, 4);
    v.p = 9;
    let f = play(&c, &[v, piece(X0, Y2, Right, 1), idle()], &[idle()]);
    assert_eq!(fired(&f, 1, X0), [9]);
    let e = f
        .events
        .iter()
        .find(|e| matches!(e.kind, E::Strike { .. }))
        .unwrap();
    assert_eq!(
        (e.after["A1"].rank, e.after["A2"].rank, e.after["A3"].rank),
        (1, 0, 2)
    );
    assert!(matches!(&e.kind,E::Strike{unit,..} if unit=="A2"));
}

#[test]
fn a_neighbour_can_be_selected_before_or_after_the_donor() {
    let mut c = lab();
    for (aim, receiver) in [(Aim::Near, "A1"), (Aim::Behind, "A3")] {
        c.law.probe.ally = aim;
        let f = play(&c, &[idle(), piece(Start, Y0, Left, 5), idle()], &[idle()]);
        let e = f
            .events
            .iter()
            .find(|e| matches!(e.kind, E::Node { .. }))
            .unwrap();
        assert_eq!(e.after[receiver].sh, 5);
    }
}

#[test]
fn alternating_reactions_never_gives_a_free_action() {
    let mut c = lab();
    listener(&mut c, X0, On::Shield, Who::Any, Whose::Ours);
    let first = piece(Start, Y0, Up, 5);
    let other = piece(X0, Y2, Right, 1);
    let a = [first.clone(), other.clone(), other.clone()];
    let b = [first, other];
    for (alternate, expected) in [
        (false, vec!["A1", "B1", "A2", "A3", "B2"]),
        (true, vec!["A1", "B1", "A2", "B2", "A3"]),
    ] {
        c.law.probe.alternate = alternate;
        let f = play(&c, &a, &b);
        let order: Vec<_> = f
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                E::Trigger { unit, .. } if e.turn == 1 => Some(unit.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(order, expected);
    }
}

#[test]
fn the_aura_can_seed_the_opponent_and_a_different_body_collects_it() {
    let mut c = lab();
    let d = c.abilities.get_mut(&Y0).unwrap();
    d.acts[0].verb = Verb::GiveHalf;
    d.acts.push(Act {
        verb: Verb::Give,
        thing: Some(Thing::Marks),
        me: false,
    });
    listener(&mut c, X0, On::Shield, Who::Any, Whose::Theirs);
    c.triggers.get_mut(&X0).unwrap().hear.as_mut().unwrap().take = Some(Thing::Shield);
    c.law.plain = true;
    let f = play(
        &c,
        &[piece(Start, Y0, Right, 7), piece(X0, Y2, Right, 1)],
        &[idle()],
    );
    let queued = f
        .events
        .iter()
        .find(|e| matches!(e.kind, E::Queue { trigger: X0, .. }))
        .unwrap();
    assert_eq!((queued.after["B1"].sh, queued.after["B1"].expose), (0, 7));
    assert_eq!(fired(&f, 1, X0), [4]);
    let first = f
        .events
        .iter()
        .find_map(|e| match &e.kind {
            E::Slam { hits, .. } => hits.iter().find(|h| h.unit == "B1"),
            _ => None,
        })
        .unwrap();
    assert_eq!((first.total, first.soak), (14, 0)); // 2+7 on the strike, 4+1 on the response
}

#[test]
fn tempo_bonus_uses_the_same_ten_actions_and_the_fork_copies_the_input() {
    for (verb, expected) in [(Verb::Lean, 11), (Verb::Late, 3), (Verb::Hit, 2)] {
        let mut c = lab();
        c.abilities.get_mut(&Y2).unwrap().acts[0].verb = verb;
        let mut unit = piece(Start, Y2, Right, 2);
        unit.looks.push("test".into());
        unit.nodes.push(Node {
            key: 2,
            ability: Y0,
            dir: Up,
            level: 2,
            parent: -1,
        });
        let f = play(&c, &[unit], &[idle()]);
        assert_eq!(f.triggers_per_turn[0], 1);
        assert!(f.events.iter().any(|e| match &e.kind {
            E::Node {
                ability: Y2,
                targets,
                ..
            } => matches!(targets[0].effect,Change::Damage{damage,..} if damage==expected),
            _ => false,
        }));
        assert!(f.events.iter().any(|e| matches!(
            e.kind,
            E::Node {
                ability: Y0,
                a: 2,
                ..
            }
        )));
    }
}

#[test]
fn pass_the_converted_amount_only_in_the_explicit_output_test() {
    let mut c = lab();
    c.abilities.get_mut(&Y2).unwrap().worth = [1, 2];
    let mut u = piece(Start, Y2, Right, 8);
    u.looks.push("test".into());
    u.nodes.push(Node {
        key: 2,
        ability: Y1,
        dir: Up,
        level: 2,
        parent: 0,
    });
    for (flag, value) in [(false, 8), (true, 4)] {
        c.law.probe.output = flag;
        let f = play(&c, std::slice::from_ref(&u), &[idle()]);
        let from = f.events.iter().find_map(|e| match &e.kind {
            E::Node { node: 1, from, .. } => Some(from.a),
            _ => None,
        });
        assert_eq!(from, Some(value));
    }
}

#[test]
fn an_allied_arrival_does_not_redirect_a_hostile_shot_in_the_safe_test() {
    let mut c = lab();
    listener(&mut c, X0, On::Body, Who::Any, Whose::Both);
    c.triggers
        .get_mut(&X0)
        .unwrap()
        .sides
        .insert(Right, Target::ThatEnemy);
    give(&mut c, Y0, Thing::Body);
    let a = [piece(Start, Y0, Up, 8), piece(X0, Y2, Right, 1)];
    for (safe, side) in [(false, 'A'), (true, 'B')] {
        c.law.probe.safe = safe;
        let f = play(&c, &a, &[idle()]);
        let target = f.events.iter().find_map(|e| match &e.kind {
            E::Node {
                ability: Y2,
                targets,
                ..
            } => targets[0].unit.chars().next(),
            _ => None,
        });
        assert_eq!(target, Some(side));
    }
}

#[test]
fn the_new_leader_is_the_same_event_after_a_push_a_summon_or_a_death() {
    let mut c = lab();
    listener(&mut c, X0, On::Lead, Who::Any, Whose::Theirs);
    let watch = piece(X0, Y2, Right, 1);
    let mut second = idle();
    second.p = 7;
    let mut first = idle();
    first.hp = 2;
    let f = play(&c, &[idle(), watch.clone()], &[first, second.clone()]);
    assert_eq!(fired(&f, 1, X0), [7]);
    c.abilities.get_mut(&Y0).unwrap().acts = vec![Act {
        verb: Verb::Retreat,
        me: false,
        thing: None,
    }];
    let f = play(
        &c,
        &[piece(Start, Y0, Right, 2), watch.clone()],
        &[idle(), second],
    );
    assert_eq!(fired(&f, 1, X0), [7]);
    give(&mut c, Y0, Thing::Body);
    let f = play(&c, &[idle(), watch.clone()], &[piece(Start, Y0, Up, 9)]);
    assert_eq!(fired(&f, 1, X0), [5]);
    c.summon_at = SummonAt::Back;
    let f = play(&c, &[idle(), watch], &[piece(Start, Y0, Up, 9)]);
    assert!(fired(&f, 1, X0).is_empty());
}

#[test]
fn flexible_targets_choose_exactly_one_effect() {
    let mut c = lab();
    c.abilities.get_mut(&Y0).unwrap().acts[0].verb = Verb::Adapt;
    for (dir, ours, enemy) in [(Left, 5, 0), (Right, 0, 5)] {
        let f = play(&c, &[piece(Start, Y0, dir, 5), idle()], &[idle()]);
        let e = f
            .events
            .iter()
            .find(|e| matches!(&e.kind, E::Node { .. }))
            .unwrap();
        assert_eq!(e.after["A2"].sh, ours);
        assert_eq!(e.after["B1"].sh, 0);
        let hit = f
            .events
            .iter()
            .find_map(|e| match &e.kind {
                E::Slam { hits, .. } => hits.iter().find(|h| h.unit == "B1"),
                _ => None,
            })
            .unwrap();
        assert_eq!(hit.total, 2 + enemy);
    }
    c.abilities.get_mut(&Y0).unwrap().acts[0].thing = Some(Thing::Body);
    assert!(c.validate().is_err());
}

#[test]
fn the_killing_blow_can_be_excluded_without_blocking_a_teammate() {
    let mut c = lab();
    listener(&mut c, X0, On::Lead, Who::Any, Whose::Theirs);
    let watch = piece(X0, Y2, Right, 7);
    let mut weak = idle();
    weak.hp = 2;
    let foes = [weak.clone(), weak.clone(), weak.clone(), weak];
    for (pass, n) in [(false, 3), (true, 1)] {
        c.law.probe.pass = pass;
        let f = play(&c, &[idle(), watch.clone()], &foes);
        assert_eq!(fired(&f, 1, X0).len(), n);
    }
    let f = play(&c, &[idle(), watch.clone(), watch], &foes);
    // Both hear the first change. The last hitter cannot hear the next one.
    assert_eq!(fired(&f, 1, X0).len(), 4);
}

#[test]
fn the_next_arrow_uses_the_previous_target_without_changing_up_or_a_fork() {
    let mut c = lab();
    c.law.probe.foe = Aim::Front;
    c.abilities
        .get_mut(&Y0)
        .unwrap()
        .sides
        .insert(Right, Target::Enemy);
    c.abilities
        .get_mut(&Y0)
        .unwrap()
        .sides
        .insert(Up, Target::Same);
    let mut u = piece(Start, Y0, Right, 3);
    u.looks.push("test".into());
    u.nodes.push(Node {
        key: 2,
        ability: Y2,
        dir: Right,
        level: 2,
        parent: 0,
    });
    for (enabled, dir, expected) in [(false, Right, "B1"), (true, Right, "B2"), (true, Up, "B1")] {
        c.law.probe.step = enabled;
        u.nodes[1].dir = dir;
        let f = play(&c, std::slice::from_ref(&u), &[idle(), idle(), idle()]);
        assert!(f.events.iter().any(|e| matches!(&e.kind,
            E::Node {node:1,targets,a:5,..} if targets[0].unit==expected)));
    }
    u.nodes[1].dir = Right;
    let f = play(&c, &[u], &[idle()]);
    assert!(f.events.iter().any(|e| matches!(&e.kind,
        E::Node{node:1,targets,..} if targets[0].unit=="B1")));
}

#[test]
fn across_follows_the_receiver_even_when_the_caster_is_elsewhere() {
    let mut c = lab();
    c.law.probe.foe = Aim::Front;
    c.law.probe.ally = Aim::Back;
    c.abilities
        .get_mut(&Y1)
        .unwrap()
        .sides
        .insert(Right, Target::Enemy);
    c.triggers
        .get_mut(&Start)
        .unwrap()
        .sides
        .insert(Left, Target::Ally);
    c.abilities.get_mut(&Y1).unwrap().colour = Colour::Teal;
    c.abilities
        .get_mut(&Y0)
        .unwrap()
        .sides
        .insert(Up, Target::Same);
    let mut u = piece(Start, Y0, Left, 3);
    // Left, up, right returns over the trigger without colliding with it.
    u.looks.push("test".into());
    u.nodes.push(Node {
        key: 2,
        ability: Y1,
        dir: Up,
        level: 2,
        parent: 0,
    });
    u.looks.push("test".into());
    u.nodes.push(Node {
        key: 3,
        ability: Y2,
        dir: Right,
        level: 2,
        parent: 1,
    });
    for (enabled, expected) in [(false, "B1"), (true, "B3")] {
        c.law.probe.across = enabled;
        let f = play(&c, &[u.clone(), idle(), idle()], &[idle(), idle(), idle()]);
        assert!(
            f.events
                .iter()
                .any(|e| matches!(&e.kind,E::Node{node:0,targets,..} if targets[0].unit=="A3"))
        );
        assert!(
            f.events
                .iter()
                .any(|e| matches!(&e.kind,E::Node{node:2,targets,..} if targets[0].unit==expected))
        );
    }
}

#[test]
fn the_strike_can_spend_stored_overheal_once_and_share_it() {
    let mut c = lab();
    listener(&mut c, X0, On::Strikes, Who::Any, Whose::Ours);
    c.triggers.get_mut(&X0).unwrap().hear.as_mut().unwrap().take = Some(Thing::Hp);
    let mut team = [
        piece(Start, Y1, Up, 6),
        piece(X0, Y2, Right, 1),
        piece(X0, Y2, Right, 1),
    ];
    let f = play(&c, &team, &[idle()]);
    assert_eq!(fired(&f, 1, X0), [6, 6]);
    assert!(fired(&f, 2, X0).is_empty());
    assert_eq!(fired(&f, 1, Start), [0]);
    // Cross-event spending has different semantics when the "latest" rule
    // limits the amount to the new event. The strike's power is only two.
    c.law.probe.deposit = true;
    let f = play(&c, &team, &[idle()]);
    for turn in 1..=3 {
        assert_eq!(fired(&f, turn, X0), [2, 2]);
    }
    assert!(fired(&f, 4, X0).is_empty());
    c.law.probe.deposit = false;
    c.law.probe.receipt = true;
    let f = play(&c, &team, &[idle()]);
    assert_eq!(fired(&f, 1, X0), [6, 6]);
    assert!(fired(&f, 2, X0).is_empty());
    team[0] = idle();
    let f = play(&c, &team, &[idle()]);
    assert!(fired(&f, 1, X0).is_empty());
}

#[test]
fn plague_can_be_spent_on_a_surviving_enemy_before_the_end_tick() {
    let mut c = lab();
    listener(&mut c, X0, On::Hurt, Who::Front, Whose::Theirs);
    c.triggers.get_mut(&X0).unwrap().hear.as_mut().unwrap().take = Some(Thing::Plague);
    give(&mut c, Y3, Thing::Plague);
    let a = [piece(Start, Y3, Right, 6), piece(X0, Y2, Right, 1)];
    let f = play(&c, &a, &[idle()]);
    assert_eq!(fired(&f, 1, X0), [6]);
    assert!(fired(&f, 2, X0).is_empty());
    let mut e = idle();
    e.hp = 1;
    let f = play(&c, &a, &[e]);
    assert!(fired(&f, 1, X0).is_empty());
}

#[test]
fn tested_shop_policies_cannot_read_the_next_enemy_or_spend_additional_draws() {
    use Market::*;
    let mut c = Content::default();
    let t = Tower::placeholder(&c);
    for seed in 12..36 {
        c.law.probe.market = Off;
        let mut reference = Run::new(&c, &t, seed);
        let first = reference.clone();
        let visit = |r: &mut Run, c: &Content| {
            let kept = r.offers[1].as_ref().unwrap().unit.clone();
            r.act(c, &t, Action::Freeze { offer: 1 }).unwrap();
            r.act(c, &t, Action::Reroll).unwrap();
            let held = r.offers[1].as_ref().unwrap();
            assert!(held.frozen);
            assert_eq!(held.unit, kept);
        };
        visit(&mut reference, &c);
        for k in [
            Plain, Unique, Colours, Tier, Listener, Provider, Either, Missing, Fresh, Early, Pair,
        ] {
            c.law.probe.market = k;
            let mut r = Run::new(&c, &t, seed);
            if matches!(k, Plain | Early | Pair) {
                assert_eq!(r, first);
            }
            let mut other = r.clone();
            other.opponent.team.clear();
            visit(&mut r, &c);
            visit(&mut other, &c);
            assert_eq!(r.offers, other.offers);
            assert_eq!(r.rng, reference.rng);
            if matches!(k, Plain | Early | Pair) {
                assert_eq!(r, reference);
            }
            if k == Unique || k == Colours {
                let mut keys = std::collections::BTreeSet::new();
                for o in r.offers.iter().flatten() {
                    let node = o.unit.nodes[0];
                    let key = if k == Unique {
                        o.unit.looks[0].clone()
                    } else {
                        format!("{:?}", c.abilities[&node.ability].colour)
                    };
                    assert!(keys.insert(key));
                }
            }
        }
    }
}

#[test]
fn a_link_needs_the_right_resource_and_recipient_and_cannot_supply_itself() {
    let c = lab();
    let t = Tower::placeholder(&c);
    let mut r = Run::new(&c, &t, 111);
    let mut receiver = piece(X0, Y2, Right, 1);
    receiver.id = 84;
    let ally = piece(Start, Y0, Left, 2);
    let enemy = piece(Start, Y0, Right, 2);
    let life = piece(Start, Y1, Left, 2);
    r.team.push(receiver.clone());
    assert_eq!(r.resource_fit(&c, &ally), [false, true, true]);
    assert_eq!(r.resource_fit(&c, &life), [false, false, false]);
    assert_eq!(r.resource_fit(&c, &enemy), [false, false, false]);
    r.team.push(ally.clone());
    let mut extra = ally;
    extra.id = 95;
    assert_eq!(r.resource_fit(&c, &extra), [false, true, false]);
    assert_eq!(r.resource_fit(&c, &receiver), [true, false, false]);
    r.team.clear();
    r.team.push(piece(X0, Y0, Left, 3));
    assert_eq!(r.resource_fit(&c, &extra), [false, true, true]);
}

#[test]
fn early_targeting_changes_only_one_new_draw_on_the_third_floor() {
    let mut c = lab();
    let first = c.heroes.iter().find(|h| h.tier == 1).unwrap().clone();
    c.heroes = vec![
        Hero {
            name: "source".into(),
            side: Up,
            ability: Y0,
            trigger: Start,
            ..first.clone()
        },
        Hero {
            name: "receiver".into(),
            side: Right,
            ability: Y2,
            trigger: X0,
            ..first
        },
    ];
    let t = Tower::placeholder(&c);
    for seed in 0..16 {
        let run = |mode: Market, held: bool| {
            let mut cfg = c.clone();
            cfg.law.probe.market = mode;
            let mut r = Run::new(&cfg, &t, seed);
            r.team = vec![make(&cfg, 90, &cfg.heroes[0])];
            r.act(&cfg, &t, Action::StartFight).unwrap();
            if held {
                r.act(&cfg, &t, Action::Freeze { offer: 0 }).unwrap();
            }
            r.act(&cfg, &t, Action::StartFight).unwrap();
            assert_eq!(r.floor, 3);
            let cards = r
                .offers
                .iter()
                .flatten()
                .map(|o| o.unit.looks[0].clone())
                .collect::<Vec<_>>();
            r.act(&cfg, &t, Action::Reroll).unwrap();
            (cards, r)
        };
        for held in [false, true] {
            let i = usize::from(held);
            let (base, original) = run(Market::Plain, held);
            let (target, fresh) = run(Market::Early, held);
            let (pair, related) = run(Market::Pair, held);
            assert_eq!(target[i], "receiver");
            assert_ne!(pair[i], pair[i + 1]);
            for j in 0..base.len() {
                if j != i {
                    assert_eq!(base[j], target[j]);
                }
                if j != i + 1 {
                    assert_eq!(base[j], pair[j]);
                }
            }
            // After the ordinary reroll, even the offers and RNG coincide.
            assert_eq!(original, fresh);
            assert_eq!(original, related);
        }
    }
}

#[test]
fn frozen_shop_offers_leave_the_first_open_position_for_a_matching_resource() {
    let mut c = lab();
    let first = c.heroes.iter().find(|h| h.tier == 1).unwrap().clone();
    c.heroes.push(Hero {
        name: "supply".into(),
        side: Left,
        ability: Y0,
        trigger: Start,
        ..first.clone()
    });
    c.heroes.push(Hero {
        name: "ear".into(),
        side: Right,
        ability: Y2,
        trigger: X0,
        ..first
    });
    let t = Tower::placeholder(&c);
    for (mode, worker, expect) in [
        (Market::Missing, "ear", "supply"),
        (Market::Listener, "supply", "ear"),
    ] {
        c.law.probe.market = mode;
        let mut r = Run::new(&c, &t, 111);
        r.team = vec![make(&c, 90, c.hero(worker).unwrap())];
        let first = r.offers[0].as_ref().unwrap().unit.clone();
        r.act(&c, &t, Action::Freeze { offer: 0 }).unwrap();
        r.act(&c, &t, Action::Reroll).unwrap();
        assert_eq!(r.offers[0].as_ref().unwrap().unit, first);
        assert_eq!(r.offers[1].as_ref().unwrap().unit.looks[0], expect);
    }
}

fn protect(c: &mut Content, verb: Verb, me: bool) {
    c.abilities.get_mut(&Y0).unwrap().acts = vec![Act {
        verb,
        me,
        thing: None,
    }];
}

fn impacts(f: &Fight, turn: u32, kind: &str) -> Vec<Hit> {
    f.events
        .iter()
        .filter(|e| e.turn == turn)
        .filter_map(|e| match &e.kind {
            E::Slam { kind: k, hits } if k == kind => Some(hits.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn cover_accepts_a_hit_before_shield_and_can_only_redirect_it_once() {
    let mut c = lab();
    protect(&mut c, Verb::Cover, true);
    let enemy = piece(Strike, Y2, Right, 4);
    // Each ally covers the other. The incoming strike does not bounce back.
    let team = [piece(Start, Y0, Left, 3), piece(Start, Y0, Left, 3)];
    let f = play(&c, &team, std::slice::from_ref(&enemy));
    let before = impacts(&f, 1, "chain");
    let received = before.iter().find(|h| h.unit == "A2").unwrap();
    assert_eq!(received.total, 8);
    assert_eq!(received.parts.len(), 2);
    assert!(
        received
            .parts
            .iter()
            .all(|p| p.intended.as_deref() == Some("A1"))
    );
    assert!(!before.iter().any(|h| h.unit == "A1"));
    assert!(impacts(&f, 2, "chain").iter().all(|h| h.unit != "A2"));
    assert_eq!(
        serde_json::from_str::<Fight>(&serde_json::to_string(&f).unwrap()).unwrap(),
        f
    );
    c.law.probe.cover_once = true;
    let f = play(&c, &team, &[enemy]);
    let first = impacts(&f, 1, "chain");
    assert_eq!(first.iter().find(|h| h.unit == "A1").unwrap().lost, 6);
    assert_eq!(first.iter().find(|h| h.unit == "A2").unwrap().lost, 2);
}

#[test]
fn a_redirect_uses_the_recipient_shield_and_never_spills_damage() {
    let mut c = lab();
    protect(&mut c, Verb::Cover, false);
    let mut ally = piece(Start, Shield, Up, 4);
    ally.hp = 1;
    let mut enemy = idle();
    enemy.p = 40;
    let f = play(&c, &[piece(Start, Y0, Left, 1), ally], &[enemy]);
    let seen = impacts(&f, 1, "chain");
    let hit = seen.iter().find(|h| h.unit == "A2").unwrap();
    assert_eq!((hit.total, hit.soak, hit.lost), (40, 4, 36));
    assert!(!seen.iter().any(|h| h.unit == "A1"));
    assert!(
        f.events
            .iter()
            .any(|e| e.turn == 1 && matches!(&e.kind,E::Death{unit,..} if unit=="A2"))
    );
}

#[test]
fn debt_is_paid_once_next_turn_after_normal_shield() {
    let mut c = lab();
    protect(&mut c, Verb::Defer, false);
    let mut foe = idle();
    foe.p = 10;
    let a = [piece(Start, Shield, Up, 3), piece(Start, Y0, Left, 5)];
    for (all, day1, due) in [(false, 2, 5), (true, 0, 7)] {
        c.law.probe.defer_all = all;
        let f = play(&c, &a, std::slice::from_ref(&foe));
        let initial = impacts(&f, 1, "chain");
        let hit = initial.iter().find(|h| h.unit == "A1").unwrap();
        assert_eq!(
            (hit.total, hit.soak, hit.delayed, hit.lost),
            (10, 3, due, day1)
        );
        assert!(impacts(&f, 1, "plague").is_empty());
        let next = impacts(&f, 2, "plague");
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].parts[0].node, OriginNode::Kind(DamageKind::Debt));
        assert_eq!(
            (next[0].unit.as_str(), next[0].lost, next[0].delayed),
            ("A1", due, 0)
        );
        assert!(impacts(&f, 3, "plague").is_empty());
        assert_eq!(
            serde_json::from_str::<Fight>(&serde_json::to_string(&f).unwrap()).unwrap(),
            f
        );
    }
}

#[test]
fn repeated_deferral_cannot_postpone_yesterdays_debt() {
    let mut c = lab();
    protect(&mut c, Verb::Defer, true);
    let mut u = piece(Strike, Y0, Up, 9);
    u.hp = 3;
    let mut e = idle();
    e.p = 4;
    let f = play(&c, &[u], &[e]);
    assert_eq!(f.turns, 2);
    for turn in 1..=2 {
        let seen = impacts(&f, turn, "chain");
        let h = seen.iter().find(|h| h.unit == "A1").unwrap();
        assert_eq!((h.delayed, h.lost), (4, 0));
    }
    assert_eq!(impacts(&f, 2, "plague")[0].lost, 4);
}

#[test]
fn the_single_node_probe_only_unlocks_existing_moves_for_the_shop_bot() {
    let mut c = lab();
    let giver = piece(Start, Y0, Left, 2);
    assert!(sane_move_actions(&c, &giver, 0).is_empty());
    c.law.probe.single = Single::Record;
    assert!(sane_move_actions(&c, &giver, 0).is_empty());
    for (mode, expected) in [(Single::Usual, vec![Up]), (Single::Free, vec![Up, Right])] {
        c.law.probe.single = mode;
        let mut got = vec![];
        for action in sane_move_actions(&c, &giver, 0) {
            let Action::MoveAbility {
                unit: 0,
                key: 1,
                to: Place::Arrow { from: None, dir },
            } = action
            else {
                panic!("unexpected move");
            };
            let altered = giver
                .move_ability(&c, 1, Place::Arrow { from: None, dir })
                .unwrap();
            altered.validate(&c).unwrap();
            let mut reference = giver.clone();
            reference.nodes[0].dir = dir;
            assert_eq!(reference, altered);
            got.push(dir);
        }
        got.sort();
        assert_eq!(got.len(), expected.len());
        assert!(expected.iter().all(|d| got.contains(d)));
    }
}

// The entrance test mixes the two content systems under the ordinary copy law.
fn mixed() -> Content {
    let mut c = lab();
    c.law.pipe = false;
    c.law.probe.mixed_events = true;
    give(&mut c, Y3, Thing::Body);
    give(&mut c, Y4, Thing::Power);
    listener(&mut c, X1, On::Body, Who::Any, Whose::Ours);
    listener(&mut c, X2, On::Power, Who::Near, Whose::Ours);
    listener(&mut c, X3, On::Hp, Who::Near, Whose::Ours);
    c
}

#[test]
fn mixed_both_directions_match_native_gifts_and_summons() {
    let mut c = mixed();
    let foes = [piece(Adeath, Shield, Up, 1)];
    for (classic, data, old, guest, level, gain) in [
        (Shield, Y0, Ashield, X0, 4, 4),
        (Treant, Y3, Asummon, X1, 4, 4),
        (Strength, Y4, Apower, X2, 1, 1),
        (Vitality, Y1, Ahp, X3, 4, 4),
    ] {
        let run = |c: &Content, a, t| {
            play(
                c,
                &[piece(Start, a, Up, level), piece(t, Shot, Right, 1)],
                &foes,
            )
        };
        let baseline = run(&c, classic, old);
        for (a, t) in [(classic, guest), (data, old), (data, guest)] {
            let f = run(&c, a, t);
            assert_eq!(fired(&f, 1, t), [gain], "{a:?} -> {t:?}");
            assert_eq!(f.winner, baseline.winner);
            assert_eq!(f.triggers_per_turn, baseline.triggers_per_turn);
            c.law.probe.omit_node = Some(1);
            let f = run(&c, a, t);
            assert!(fired(&f, 1, t).is_empty());
            c.law.probe.omit_node = None;
        }
    }
}

#[test]
fn old_probes_keep_their_own_event_systems() {
    let mut c = mixed();
    c.law.probe.mixed_events = false;
    for (a, t) in [(Shield, X0), (Y0, Ashield), (Treant, X1), (Y3, Asummon)] {
        let f = play(
            &c,
            &[piece(Start, a, Up, 5), piece(t, Shot, Right, 1)],
            &[idle()],
        );
        assert!(fired(&f, 1, t).is_empty());
    }
    c.law.pipe = true;
    c.law.probe.mixed_events = true;
    assert!(c.validate().is_err());
}

#[test]
fn mixed_repeated_gifts_keep_both_parts_of_the_number() {
    let c = mixed();
    for (a, t, expected) in [(Y0, Ashield, vec![12]), (Y3, Asummon, vec![3; 4])] {
        let mut donor = piece(Start, Ricochet, Up, 4);
        donor.looks.push("gift".into());
        donor.nodes.push(Node {
            key: 2,
            parent: 0,
            dir: Left,
            ability: a,
            level: 2,
        });
        let f = play(&c, &[donor, piece(t, Shot, Right, 1)], &[idle()]);
        assert_eq!(fired(&f, 1, t), expected);
    }
}

#[test]
fn mixed_native_and_authored_hear_same_shield_once_with_same_budget() {
    let mut c = mixed();
    c.triggers.get_mut(&X0).unwrap().hear.as_mut().unwrap().who = Who::Any;
    for a in [Shield, Y0] {
        let team = [
            piece(Start, a, Up, 7),
            piece(Ashield, Shot, Right, 1),
            piece(X0, Shot, Right, 1),
        ];
        let f = play(&c, &team, &[piece(Eshield, Shot, Right, 1)]);
        for t in [Ashield, Eshield, X0] {
            assert_eq!(fired(&f, 1, t), [7]);
        }
    }
}

#[test]
fn mixed_event_propagation_is_inert_on_all_native_heroes() {
    let base = Content::default();
    let mut c = base.clone();
    c.law.probe.mixed_events = true;
    for (i, h) in c.heroes.iter().enumerate() {
        let team = [
            make(&c, 1, h),
            make(&c, 2, &c.heroes[(i + 7) % c.heroes.len()]),
        ];
        let enemy = [make(&c, 3, &c.heroes[(i + 14) % c.heroes.len()])];
        for seed in [42, 43] {
            let original = fight(&base, &team, &enemy, seed, Log::Full);
            let experiment = fight(&c, &team, &enemy, seed, Log::Full);
            assert_eq!(
                serde_json::to_vec(&original).unwrap(),
                serde_json::to_vec(&experiment).unwrap()
            );
        }
    }
}

#[test]
fn predicted_mixed_connections_are_visible_to_the_planner_only_in_the_trial() {
    let mut c = mixed();
    for (a, t) in [
        (Y0, Ashield),
        (Shield, X0),
        (Y3, Asummon),
        (Treant, X1),
        (Strength, X2),
        (Y4, Apower),
        (Vitality, X3),
        (Y1, Ahp),
    ] {
        let donor = piece(Start, a, Up, 3);
        let mut receiver = piece(t, Shot, Right, 1);
        receiver.id = 2;
        receiver.nodes[0].key = 2;
        let team = [donor, receiver];
        c.law.probe.mixed_events = false;
        assert!(links(&c, &team).is_empty());
        c.law.probe.mixed_events = true;
        let visible = links(&c, &team);
        assert_eq!(visible.len(), 1, "{a:?} -> {t:?}");
        assert_eq!(
            (visible[0].node, visible[0].to, visible[0].trigger),
            (1, 2, t)
        );
    }
}
