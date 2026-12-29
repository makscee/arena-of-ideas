//! Worked first-pool battles. Each position uses the trial's real arrows and
//! colours. Zero-power bystanders isolate one event without muting the engine.
use arena_alchemy::{Ability::*, EventKind as E, Side::*, Trigger::*, *};
use std::sync::OnceLock;

fn rules() -> &'static Content {
    static TABLE: OnceLock<Content> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut data: serde_json::Value =
            serde_json::from_str(include_str!("../../../alchemy/first-pool/rules.json")).unwrap();
        data["heroes"] = serde_json::json!([{
            "name":"Test", "tier":1, "p":1, "hp":7, "trigger":"strike",
            "side":"R", "ability":"shot", "level":1
        }]);
        Content::load_trial(&data.to_string()).unwrap()
    })
}

fn unit(p: u32, hp: u32, trigger: Trigger, nodes: &[(Ability, u32, i8, Side)]) -> Unit {
    let u = Unit {
        id: 1,
        looks: vec!["Test".into(); nodes.len()],
        battles: 1,
        p,
        hp,
        trigger,
        nodes: nodes
            .iter()
            .enumerate()
            .map(|(i, &(ability, level, parent, dir))| Node {
                key: i as u32 + 1,
                ability,
                level,
                parent,
                dir,
            })
            .collect(),
    };
    u.validate(rules()).unwrap();
    u
}

fn one(trigger: Trigger, dir: Side, ability: Ability, level: u32) -> Unit {
    unit(0, 100, trigger, &[(ability, level, -1, dir)])
}

fn body(p: u32, hp: u32) -> Unit {
    unit(p, hp, Adeath, &[(Strength, 1, -1, Up)])
}

fn play(a: &[Unit], b: &[Unit], seed: u32) -> Fight {
    let f = fight(rules(), a, b, seed, Log::Full);
    let quick = fight(rules(), a, b, seed, Log::Result);
    let mut result = f.clone();
    result.units.clear();
    result.events.clear();
    result.name.clear();
    assert_eq!(quick, result);
    assert!(f.triggers_per_turn.iter().all(|n| *n <= 10));
    for e in &f.events {
        match &e.kind {
            E::Node {
                from, a, c, fizzle, ..
            } => {
                assert_eq!(from.c, 1);
                assert!(*a <= CAP);
                assert_eq!(*c, u32::from(!fizzle));
            }
            E::Queue { a, c, .. } | E::Trigger { a, c, .. } => {
                assert_eq!(*c, 1);
                assert!(*a <= CAP);
            }
            _ => (),
        }
    }
    f
}

fn nodes<'a>(f: &'a Fight, id: &'a str, ab: Ability) -> impl Iterator<Item = &'a Event> {
    f.events
        .iter()
        .filter(move |e| matches!(&e.kind, E::Node {unit, ability, ..} if unit==id && *ability==ab))
}

fn first<'a>(f: &'a Fight, id: &str, ab: Ability) -> &'a Event {
    f.events.iter().find(|e| matches!(&e.kind, E::Node {unit, ability, fizzle:false, ..} if unit==id && *ability==ab))
        .unwrap_or_else(|| panic!("missing {id} {ab:?}"))
}

fn values(e: &Event) -> (u32, u32) {
    let E::Node { from, a, .. } = &e.kind else {
        panic!()
    };
    (from.a, *a)
}

fn targets(e: &Event) -> &[Effect] {
    let E::Node { targets, .. } = &e.kind else {
        panic!()
    };
    targets
}

fn damage(e: &Event) -> Vec<u32> {
    targets(e)
        .iter()
        .map(|t| match &t.effect {
            Change::Damage { damage, c: 1, .. } => *damage,
            _ => panic!("not a single hit: {t:?}"),
        })
        .collect()
}

fn fired(f: &Fight, id: &str) -> Vec<u32> {
    f.events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Trigger { unit, a, .. } if e.turn == 1 && unit == id => Some(*a),
            _ => None,
        })
        .collect()
}

fn heard(f: &Fight, event: &Event) -> Vec<(String, u32)> {
    f.events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Queue { unit, a, .. } if e.cause == Some(event.i) => Some((unit.clone(), *a)),
            _ => None,
        })
        .collect()
}

#[test]
fn break_converts_the_whole_balance_and_passes_through_an_empty_target() {
    // First A1 gives A2 twenty. Both gains happen before B1's two
    // reactions. The first Source is empty, the second is A2 itself.
    for (extra, out) in [(10, 42), (8, 38)] {
        let f = play(
            &[one(Start, Left, Shield, 20), one(Start, Up, Shield, extra)],
            &[unit(
                0,
                100,
                Eshield,
                &[(Break, 2, -1, Right), (Shot, 4, 0, Up)],
            )],
            0,
        );
        assert_eq!(fired(&f, "B1"), [20, extra]);
        let breaks: Vec<_> = nodes(&f, "B1", Break).collect();
        assert_eq!(values(breaks[0]), (20, 22));
        assert_eq!(breaks[0].after["A2"].sh, 20 + extra);
        assert_eq!(values(breaks[1]), (extra, out));
        assert_eq!(breaks[1].after["A2"].sh, 0);
        assert_eq!(
            targets(breaks[1])[0].effect,
            Change::Rob {
                rob: 20 + extra,
                what: Source::Shield
            }
        );
        let shot = nodes(&f, "B1", Shot).nth(1).unwrap();
        assert_eq!(values(shot), (out, out + 4));
        assert_eq!(targets(shot)[0].unit, "A2");
    }
}

#[test]
fn a_fork_keeps_the_giver_and_each_branch_has_its_own_same_target() {
    // Spore shields its new Treant. Bomb goes on that Treant, then
    // Break follows Same and Shot follows Source back to Spore.
    let source = *rules().abilities[&Bomb]
        .sides
        .iter()
        .find(|(_, t)| **t == Target::Source)
        .unwrap()
        .0;
    let f = play(
        &[unit(
            0,
            100,
            Start,
            &[(Treant, 4, -1, Up), (Shield, 5, 0, Up)],
        )],
        &[unit(
            0,
            100,
            Eshield,
            &[(Bomb, 1, -1, Up), (Break, 2, 0, Up), (Shot, 3, 0, source)],
        )],
        0,
    );
    assert!(f.events.iter().any(|e| matches!(&e.kind,E::Queue{trigger:Eshield, that:Some(t),source:Some(s),a:9,..} if t=="At1" && s=="A1")));
    for (ab, who, nums) in [
        (Bomb, "At1", (9, 10)),
        (Break, "At1", (10, 21)),
        (Shot, "A1", (10, 13)),
    ] {
        let n = first(&f, "B1", ab);
        assert_eq!(targets(n)[0].unit, who);
        assert_eq!(values(n), nums);
    }
}

#[test]
fn adjacency_uses_recipient_and_a_qualifying_listener_keeps_all_of_the_gain() {
    for (ability, trigger) in [(Shield, Ashield), (Strength, Apower)] {
        let team = [
            one(Start, Left, ability, 12),
            one(trigger, Up, Shield, 1),
            body(0, 100),
            one(trigger, Up, Shield, 1),
            body(0, 100),
        ];
        // Seed 2 gives the fourth unit the gain. Neither the listener beside
        // the giver nor the recipient itself is beside the recipient.
        let f = play(&team, &[body(0, 100)], 2);
        let gift = first(&f, "A1", ability);
        assert_eq!(targets(gift)[0].unit, "A4");
        assert!(heard(&f, gift).is_empty());
        // Move the recipient to A3. Each neighbour gets the full twelve.
        let f = play(&team, &[body(0, 100)], 0);
        let gift = first(&f, "A1", ability);
        assert_eq!(targets(gift)[0].unit, "A3");
        assert_eq!(heard(&f, gift), [("A2".into(), 12), ("A4".into(), 12)]);
        for id in ["A2", "A4"] {
            let shield = first(&f, id, Shield);
            assert_eq!(shield.after[id].sh, 13);
            let kept = shield.after["A3"];
            assert_eq!(if ability == Shield { kept.sh } else { kept.p }, 12);
        }
    }
}

#[test]
fn indirect_wakes_may_repeat_until_both_teams_spend_ten_together() {
    let f = play(
        &[
            one(Start, Up, Vitality, 2),
            one(Ahp, Up, Vitality, 1),
            one(Ahp, Up, Vitality, 1),
        ],
        &[one(Start, Up, Shield, 1)],
        0,
    );
    assert_eq!(f.triggers_per_turn[0], 10);
    assert_eq!(fired(&f, "B1"), [0]);
    assert!(fired(&f, "A2").len() > 1 && fired(&f, "A3").len() > 1);
    assert_eq!(heard(&f, first(&f, "A2", Vitality)), [("A3".into(), 3)]);
    assert!(matches!(
        f.events
            .iter()
            .find(|e| matches!(e.kind, E::Spent { .. }))
            .unwrap()
            .budget,
        0
    ));
}

#[test]
fn both_summon_listeners_get_the_body_and_source_and_thorns_hit_each_attacker_once() {
    let f = play(
        &[one(Start, Up, Treant, 12), one(Asummon, Up, Thorns, 2)],
        &[
            unit(1, 100, Strike, &[(Shot, 1, -1, Right), (Thorns, 1, -1, Up)]),
            unit(0, 100, Esummon, &[(Shot, 1, -1, Up), (Bomb, 2, -1, Right)]),
        ],
        0,
    );
    assert_eq!(fired(&f, "A2"), [12]);
    assert_eq!(fired(&f, "B2"), [12]);
    assert_eq!(first(&f, "A2", Thorns).after["At1"].thorns, 14);
    assert_eq!(targets(first(&f, "B2", Shot))[0].unit, "At1");
    assert_eq!(targets(first(&f, "B2", Bomb))[0].unit, "A1");
    let mut returns = vec![];
    for e in &f.events {
        if let E::Slam { hits, .. } = &e.kind
            && e.turn == 1
        {
            for hit in hits {
                for part in &hit.parts {
                    if part.node == OriginNode::Kind(DamageKind::Thorns) {
                        returns.push((hit.unit.as_str(), part.a));
                    }
                }
            }
        }
    }
    returns.sort();
    assert_eq!(returns, [("B1", 14), ("B2", 14)]);
}

#[test]
fn grouped_damage_counts_blocks_once_and_uses_the_last_contributing_endpoints() {
    let f = play(
        &[
            one(Start, Right, Shot, 7),
            unit(0, 100, Dealt, &[(Strength, 1, -1, Left), (Bomb, 2, -1, Up)]),
            one(Start, Right, Shot, 2),
        ],
        &[unit(
            0,
            100,
            Taken,
            &[(Expose, 1, -1, Right), (Shield, 1, -1, Up)],
        )],
        0,
    );
    assert_eq!(fired(&f, "B1"), [9]);
    assert_eq!(fired(&f, "A2"), [9]);
    assert_eq!(targets(first(&f, "B1", Expose))[0].unit, "A3");
    assert_eq!(targets(first(&f, "A2", Strength))[0].unit, "A3");
    assert_eq!(targets(first(&f, "A2", Bomb))[0].unit, "B1");
    let f = play(
        &[body(7, 100), one(Dealt, Up, Bomb, 1)],
        &[one(Start, Up, Shield, 20)],
        0,
    );
    assert_eq!(fired(&f, "A2"), [7]);
    let f = play(
        &[body(7, 100)],
        &[one(Taken, Up, Strength, 1), one(Start, Left, Shield, 20)],
        0,
    );
    assert_eq!(fired(&f, "B1"), [7]);
    assert_eq!(first(&f, "B1", Strength).after["B1"].hp, 100);
}

#[test]
fn no_direct_damage_or_lethal_ability_can_wake_its_owner_but_strikes_can() {
    let f = play(&[one(Taken, Up, Shot, 2)], &[body(1, 100)], 0);
    assert_eq!(fired(&f, "A1"), [1]);
    let f = play(
        &[
            unit(
                6,
                100,
                Edeath,
                &[(Strength, 1, -1, Up), (Shot, 1, 0, Right)],
            ),
            body(0, 100),
            one(Edeath, Right, Shield, 1),
        ],
        &[body(0, 4), body(0, 5)],
        0,
    );
    assert_eq!(fired(&f, "A1"), [4]);
    assert_eq!(fired(&f, "A3"), [4, 5]);
    assert_eq!(first(&f, "A3", Shield).after["A1"].sh, 5);
}

#[test]
fn no_living_killer_stops_just_the_source_branch_and_its_children() {
    let listener = unit(
        0,
        100,
        Edeath,
        &[(Shot, 1, -1, Right), (Bomb, 1, 0, Up), (Shield, 1, -1, Up)],
    );
    let f = play(
        &[one(Start, Right, Bone, 1), body(0, 11)],
        &[listener.clone()],
        0,
    );
    let g = play(&[body(7, 4)], &[body(4, 7), listener], 0);
    for (fight, id, max) in [(&f, "B1", 11), (&g, "B2", 4)] {
        assert_eq!(fired(fight, id), [max]);
        assert!(matches!(
            nodes(fight, id, Shot).next().unwrap().kind,
            E::Node { fizzle: true, .. }
        ));
        assert_eq!(nodes(fight, id, Bomb).count(), 0);
        assert_eq!(values(first(fight, id, Shield)), (max, max + 1));
    }
}

#[test]
fn split_damages_twice_but_only_the_first_target_and_full_value_continue() {
    let f = play(
        &[unit(
            10,
            100,
            Strike,
            &[(Split, 2, -1, Right), (Bomb, 3, 0, Up)],
        )],
        &[one(Taken, Up, Shield, 1), one(Taken, Up, Shield, 1)],
        0,
    );
    let split = first(&f, "A1", Split);
    assert_eq!(values(split), (10, 12));
    assert_eq!(damage(split), [6, 6]);
    assert_eq!(fired(&f, "B1"), [16]); // strike and split
    assert_eq!(fired(&f, "B2"), [6]);
    let bomb = first(&f, "A1", Bomb);
    assert_eq!(values(bomb), (12, 15));
    assert_eq!(targets(bomb)[0].unit, "B1");
    assert_eq!(nodes(&f, "A1", Bomb).filter(|e| e.turn == 1).count(), 1);
}

#[test]
fn ricochet_rounds_up_stops_at_one_and_passes_once_to_both_branches() {
    for (n, hits) in [
        (16, vec![8, 4, 2, 1]),
        (15, vec![8, 4, 2, 1]),
        (9, vec![5, 3, 2, 1]),
        (1, vec![1]),
    ] {
        let f = play(
            &[unit(
                0,
                100,
                Start,
                &[
                    (Ricochet, n, -1, Right),
                    (Bomb, 1, 0, Up),
                    (Shot, 2, 0, Right),
                ],
            )],
            &vec![body(0, 100); 5],
            0,
        );
        let bounce = first(&f, "A1", Ricochet);
        assert_eq!(damage(bounce), hits);
        let unique = targets(bounce)
            .iter()
            .map(|t| &t.unit)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(unique.len(), hits.len());
        assert_eq!(
            targets(first(&f, "A1", Bomb))[0].unit,
            targets(bounce)[0].unit
        );
        for (ab, level) in [(Bomb, 1), (Shot, 2)] {
            assert_eq!(
                nodes(&f, "A1", ab).map(values).collect::<Vec<_>>(),
                [(n, n + level)]
            );
        }
    }
}

#[test]
fn grow_splits_only_the_effect_and_publishes_both_actual_gains() {
    for n in [12, 13, 1] {
        let f = play(
            &[
                unit(2, 10, Start, &[(Grow, n, -1, Up), (Strength, 1, 0, Up)]),
                one(Apower, Left, Thorns, 1),
                one(Ahp, Up, Bomb, 1),
            ],
            &[body(0, 100)],
            0,
        );
        let grow = first(&f, "A1", Grow);
        let st = grow.after["A1"];
        let hp = n.div_ceil(2);
        assert_eq!((st.p, st.max), (2 + n / 2, 10 + hp));
        let mut reactions = vec![("A3".into(), hp)];
        if n > 1 {
            reactions.push(("A2".into(), n / 2))
        }
        assert_eq!(heard(&f, grow), reactions);
        let power = first(&f, "A1", Strength);
        assert_eq!(values(power), (n, n + 1));
        assert_eq!(power.after["A1"].p, st.p + n + 1);
        assert_eq!(heard(&f, power), [("A2".into(), n + 1)]);
    }
}

#[test]
fn vitality_heals_before_overheal_and_publishes_one_combined_gain() {
    let f = play(
        &[
            unit(4, 10, Taken, &[(Vitality, 4, -1, Up)]),
            one(Dealt, Left, Vitality, 4),
            one(Ahp, Right, Thorns, 1),
        ],
        &[body(4, 100)],
        0,
    );
    for (id, hp) in [("A1", 14), ("A2", 22)] {
        let v = first(&f, id, Vitality);
        assert_eq!(values(v), (4, 8));
        assert_eq!((v.after["A1"].hp, v.after["A1"].max), (hp, hp as u32));
        assert_eq!(heard(&f, v), [("A3".into(), 8)]);
    }
    assert_eq!(
        targets(first(&f, "A1", Vitality))[0].effect,
        Change::Heal { heal: 4 }
    );
    assert_eq!(
        targets(first(&f, "A1", Vitality))[1].effect,
        Change::Vitality { vitality: 4 }
    );
    assert_eq!(fired(&f, "A3"), [8, 8]);
}

#[test]
fn siphon_preserves_wounds_and_cleanse_restores_the_original_bonus() {
    // Eight damage on turn 1 and four on turn 2. B1's first Cleanse
    // precedes Siphon, the next one has a real penalty to remove.
    let f = play(
        &[
            unit(4, 100, Taken, &[(Siphon, 1, -1, Right)]),
            one(Start, Right, Shot, 4),
            one(Start, Right, Vitality, 20),
        ],
        &[unit(7, 10, Taken, &[(Cleanse, 8, -1, Up)])],
        0,
    );
    let drain = first(&f, "A1", Siphon);
    let s = drain.after["B1"];
    assert_eq!(values(drain), (7, 20));
    assert_eq!((s.hp, s.max, s.siphoned), (10, 18, 12));
    assert_eq!(drain.after["A1"].hp, 93);
    let clean = nodes(&f, "B1", Cleanse).nth(1).unwrap();
    let before = f.events[clean.i - 1].after["B1"];
    assert_eq!((before.hp, before.max, before.siphoned), (6, 18, 12));
    let s = clean.after["B1"];
    assert_eq!((s.hp, s.max, s.siphoned), (18, 30, 0));
}

#[test]
fn siphon_only_takes_unspent_hp_and_feeds_a_full_fork_without_healing_its_owner() {
    for (wounds, available) in [(0, 20), (8, 12), (25, 0)] {
        let f = play(
            &[unit(
                wounds,
                100,
                Taken,
                &[
                    (Siphon, 1, -1, Right),
                    (Vitality, 2, 0, Up),
                    (Shot, 4, 0, Right),
                ],
            )],
            &[unit(7, 10, Start, &[(Vitality, 20, -1, Up)])],
            0,
        );
        let n = 8 + available;
        let drain = first(&f, "A1", Siphon);
        assert_eq!(values(drain), (7, n));
        assert_eq!(drain.after["A1"].hp, 93);
        assert_eq!(drain.after["B1"].siphoned, available);
        assert_eq!(drain.after["B1"].max, 30 - available);
        assert_eq!(drain.after["B1"].hp, (30 - wounds - available) as i32);
        assert_eq!(values(first(&f, "A1", Vitality)), (n, n + 2));
        assert_eq!(values(first(&f, "A1", Shot)), (n, n + 4));
        assert_eq!(damage(first(&f, "A1", Shot)), [n + 4]);
    }
}

#[test]
fn rob_transfers_every_available_bonus_at_once_without_changing_the_chain() {
    let f = play(
        &[
            unit(7, 10, Strike, &[(Rob, 1, -1, Right), (Shot, 1, 0, Up)]),
            one(Ashield, Up, Shield, 1),
            one(Ahp, Up, Thorns, 1),
        ],
        &[
            unit(1, 10, Start, &[(Shield, 12, -1, Up)]),
            one(Start, Left, Strength, 5),
            one(Start, Left, Vitality, 20),
        ],
        0,
    );
    let rob = first(&f, "A1", Rob);
    assert_eq!(values(rob), (7, 8));
    let me = rob.after["A1"];
    let them = rob.after["B1"];
    assert_eq!((me.sh, me.p, me.hp, me.max), (8, 12, 18, 18));
    assert_eq!((them.sh, them.p, them.hp, them.max), (4, 1, 22, 22));
    assert_eq!(targets(rob).len(), 3);
    assert_eq!(heard(&f, rob), [("A2".into(), 8), ("A3".into(), 8)]);
    assert_eq!(values(first(&f, "A1", Shot)), (8, 9));
}

#[test]
fn rob_and_siphon_consume_only_what_the_other_left() {
    for (first_ab, second_ab, taken, penalty) in [(Rob, Siphon, 8, 12), (Siphon, Rob, 0, 20)] {
        let f = play(
            &[
                one(Start, Right, first_ab, 8),
                one(Start, Right, second_ab, 8),
            ],
            &[unit(0, 10, Start, &[(Vitality, 20, -1, Up)])],
            1,
        );
        let drain = first(&f, if first_ab == Siphon { "A1" } else { "A2" }, Siphon);
        let theft = first(&f, if first_ab == Rob { "A1" } else { "A2" }, Rob);
        assert_eq!(values(theft), (0, 8));
        assert_eq!(values(drain), (0, 8 + penalty));
        assert_eq!(
            theft.after[if first_ab == Rob { "A1" } else { "A2" }].max,
            100 + taken
        );
        assert_eq!(
            theft.after["B1"].siphoned,
            if first_ab == Rob { 0 } else { 20 }
        );
        assert_eq!(f.events[theft.i.max(drain.i)].after["B1"].hp, 10);
        assert_eq!(f.stats[0].damage + f.stats[1].damage, 0);
    }
}

#[test]
fn cleanse_reduces_all_four_debuffs_independently_and_keeps_its_number() {
    // All five pieces can aim at the one enemy. Its own Strike happens
    // after Start but before Plague ticks or a hit consumes Expose.
    let f = play(
        &[
            one(Start, Right, Vitality, 20),
            one(Start, Right, Plague, 12),
            one(Start, Right, Bomb, 5),
            one(Start, Right, Expose, 2),
            one(Start, Right, Siphon, 8),
        ],
        &[unit(
            1,
            10,
            Strike,
            &[(Cleanse, 7, -1, Up), (Strength, 1, 0, Up)],
        )],
        0,
    );
    let cleanse = first(&f, "B1", Cleanse);
    let before = f.events[cleanse.i - 1].after["B1"];
    assert_eq!(
        (before.plague, before.bomb, before.expose, before.siphoned),
        (12, 5, 2, 20)
    );
    let after = cleanse.after["B1"];
    assert_eq!(
        (after.plague, after.bomb, after.expose, after.siphoned),
        (4, 0, 0, 12)
    );
    assert_eq!((after.hp, after.max), (18, 18));
    assert_eq!(values(first(&f, "B1", Strength)), (8, 9));
    assert_eq!(targets(cleanse).len(), 4);
}

#[test]
fn only_restored_hp_wakes_listeners_and_the_cleanser_is_the_new_source() {
    let f = play(
        &[
            one(Start, Up, Vitality, 20),
            one(Start, Left, Siphon, 8),
            unit(
                0,
                100,
                Ahp,
                &[(Strength, 1, -1, Right), (Thorns, 2, -1, Up)],
            ),
            one(Start, Left, Cleanse, 8),
            one(Ahp, Up, Bomb, 1),
        ],
        &[body(0, 100)],
        52,
    );
    let cleanse = first(&f, "A4", Cleanse);
    assert_eq!(targets(cleanse)[0].unit, "A1");
    assert_eq!(heard(&f, cleanse), [("A3".into(), 8), ("A5".into(), 8)]);
    assert_eq!(
        targets(nodes(&f, "A3", Strength).nth(1).unwrap())[0].unit,
        "A4"
    );
    assert_eq!(
        targets(nodes(&f, "A3", Thorns).nth(1).unwrap())[0].unit,
        "A1"
    );
}

#[test]
fn death_reads_effective_max_at_the_instant_of_death() {
    for clean in [false, true] {
        let mut chain = vec![(Siphon, 1, -1, Right)];
        if clean {
            chain.push((Cleanse, 1, 0, Up))
        }
        chain.push((Shot, 5, chain.len() as i8 - 1, Up));
        let f = play(
            &[unit(8, 100, Taken, &chain), one(Edeath, Right, Shield, 1)],
            &[
                unit(7, 10, Start, &[(Vitality, 20, -1, Up)]),
                one(Adeath, Right, Expose, 1),
            ],
            0,
        );
        let max = if clean { 30 } else { 18 };
        assert_eq!(fired(&f, "A2"), [max]);
        assert_eq!(fired(&f, "B2"), [max]);
        assert_eq!(targets(first(&f, "B2", Expose))[0].unit, "A1");
    }
}

#[test]
fn bone_uses_youngest_remaining_hp_but_death_hears_max_and_children_fire_once() {
    // The rear unit has 20 of its 50 HP left. The front has only 5.
    let f = play(
        &[
            body(1, 5),
            unit(0, 100, Dealt, &[(Bone, 14, -1, Up), (Shot, 4, 0, Up)]),
            body(0, 50),
        ],
        &[one(Start, Right, Shot, 30), one(Edeath, Up, Shield, 1)],
        2,
    );
    let bone = first(&f, "A2", Bone);
    assert_eq!(bone.after["A3"].hp, 20);
    assert!(matches!(&bone.kind,E::Node{sacrifice:Some(s),..} if s=="A3"));
    assert_eq!(values(bone), (1, 35));
    assert_eq!(damage(bone), [35]);
    assert_eq!(targets(bone)[0].unit, "B1");
    assert_eq!(fired(&f, "B2"), [50]);
    let shots: Vec<_> = nodes(&f, "A2", Shot).filter(|e| e.turn == 1).collect();
    assert_eq!(shots.len(), 1);
    assert_eq!(values(shots[0]), (35, 39));
    assert_eq!(damage(shots[0]), [39]);
    let f = play(
        &[unit(
            5,
            100,
            Strike,
            &[(Bone, 3, -1, Right), (Shot, 2, 0, Up)],
        )],
        &[body(0, 100)],
        0,
    );
    assert!(matches!(
        nodes(&f, "A1", Bone).next().unwrap().kind,
        E::Node { fizzle: true, .. }
    ));
    assert_eq!(nodes(&f, "A1", Shot).count(), 0);
}

#[test]
fn front_summon_is_youngest_then_bone_returns_to_the_latest_survivor() {
    let f = play(
        &[
            one(Start, Up, Treant, 3),
            one(Start, Right, Bone, 1),
            one(Start, Right, Bone, 2),
        ],
        &[body(0, 100)],
        0,
    );
    for (id, victim) in [("A2", "At1"), ("A3", "A2")] {
        assert!(matches!(&first(&f,id,Bone).kind,E::Node{sacrifice:Some(s),..} if s==victim));
    }
}

#[test]
fn revival_queues_the_returning_ally_and_makes_it_youngest_once() {
    let revived = unit(0, 5, Asummon, &[(Thorns, 1, -1, Up)]);
    let f = play(
        &[
            revived.clone(),
            unit(
                0,
                100,
                Adeath,
                &[(Reanimate, 2, -1, Up), (Shield, 1, 0, Up)],
            ),
        ],
        &[body(6, 100)],
        0,
    );
    let state = first(&f, "A2", Shield).after["A1"];
    assert_eq!((state.rank, state.hp, state.sh), (1, 7, 8));
    assert_eq!(fired(&f, "A1"), [7]);
    assert_eq!(first(&f, "A1", Thorns).after["A1"].thorns, 8);
    // In the second battle Bone resolves before the returner's queued
    // action. A3 hears its death at the rear but cannot revive it twice.
    let f = play(
        &[
            revived,
            unit(
                0,
                100,
                Adeath,
                &[(Reanimate, 2, -1, Up), (Bone, 1, 0, Right)],
            ),
            one(Adeath, Up, Reanimate, 1),
        ],
        &[body(6, 100)],
        0,
    );
    let bone = first(&f, "A2", Bone);
    assert!(matches!(&bone.kind,E::Node{sacrifice:Some(s),..} if s=="A1"));
    assert_eq!(damage(bone), [15]);
    assert!(fired(&f, "A1").is_empty());
    assert_eq!(fired(&f, "A2"), [5]);
    assert_eq!(fired(&f, "A3"), [7]);
    assert!(matches!(
        nodes(&f, "A3", Reanimate).next().unwrap().kind,
        E::Node { fizzle: true, .. }
    ));
}

#[test]
fn shield_conversions_and_exposed_shots_saturate_without_repeats() {
    let f = play(
        &[one(Start, Up, Shield, CAP)],
        &[unit(
            0,
            100,
            Eshield,
            &[(Break, CAP, -1, Up), (Expose, 1, 0, Up), (Shot, 1, 1, Up)],
        )],
        0,
    );
    assert_eq!(values(first(&f, "B1", Break)), (CAP, CAP));
    assert_eq!(damage(first(&f, "B1", Shot)), [CAP]);
    assert_eq!(f.biggest_hit, CAP);
    assert_eq!(f.winner, Winner::B);
}

#[test]
fn two_neighbours_hit_different_enemies_and_a_dead_last_target_has_no_substitute() {
    // At seed 2 A1 hits B2 for 7 and A3 hits B1 for 2.
    for hp in [2, 100] {
        let f = play(
            &[
                one(Start, Right, Shot, 7),
                unit(
                    0,
                    100,
                    Dealt,
                    &[
                        (Strength, 1, -1, Left),
                        (Bomb, 2, -1, Up),
                        (Shield, 1, 1, Up),
                    ],
                ),
                one(Start, Right, Shot, 2),
            ],
            &[body(0, hp), body(0, 100)],
            2,
        );
        assert_eq!(fired(&f, "A2"), [9]);
        assert_eq!(targets(first(&f, "A2", Strength))[0].unit, "A3");
        assert!(f.events.iter().any(|e| matches!(&e.kind,E::Queue{
            trigger:Dealt, source:Some(src), that:Some(t), a:9, ..
        } if src=="A3" && t=="B1")));
        if hp == 2 {
            assert!(matches!(
                nodes(&f, "A2", Bomb).next().unwrap().kind,
                E::Node { fizzle: true, .. }
            ));
            assert_eq!(nodes(&f, "A2", Shield).count(), 0);
        } else {
            assert_eq!(targets(first(&f, "A2", Bomb))[0].unit, "B1");
            assert_eq!(targets(first(&f, "A2", Shield))[0].unit, "B1");
        }
    }
}

#[test]
fn dealt_above_the_trigger_can_siphon_into_self_vitality_and_a_missile() {
    let f = play(
        &[
            body(7, 100),
            unit(
                0,
                10,
                Dealt,
                &[
                    (Siphon, 1, -1, Up),
                    (Shot, 1, 0, Up),
                    (Vitality, 2, 0, Left),
                ],
            ),
            body(0, 100),
            one(Start, Right, Shot, 1),
        ],
        &[unit(0, 10, Start, &[(Vitality, 20, -1, Up)])],
        0,
    );
    assert_eq!(values(first(&f, "A2", Siphon)), (7, 20));
    assert_eq!(values(first(&f, "A2", Shot)), (20, 21));
    let heal = first(&f, "A2", Vitality);
    assert_eq!(values(heal), (20, 22));
    assert_eq!(heal.after["A2"].hp, 32);
    assert_eq!(heal.after["B1"].hp, 10);
}

#[test]
fn partial_rob_preserves_wounds_on_both_units_and_break_only_takes_unspent_shield() {
    let f = play(
        &[unit(8, 20, Taken, &[(Rob, 1, -1, Right)])],
        &[unit(7, 10, Start, &[(Vitality, 20, -1, Up)])],
        0,
    );
    let rob = first(&f, "A1", Rob);
    let a = rob.after["A1"];
    let b = rob.after["B1"];
    assert_eq!((a.hp, a.max), (21, 28));
    assert_eq!((b.hp, b.max, b.siphoned), (14, 22, 0));

    let f = play(
        &[one(Taken, Up, Break, 2), one(Start, Left, Shield, 20)],
        &[body(7, 100)],
        0,
    );
    let spent = first(&f, "A1", Break);
    assert_eq!(values(spent), (7, 22));
    assert_eq!(
        targets(spent)[0].effect,
        Change::Rob {
            rob: 13,
            what: Source::Shield
        }
    );
    assert_eq!(spent.after["A1"].sh, 0);
}

#[test]
fn a_plague_skeleton_remembers_its_summoner_separately_from_the_death() {
    let f = play(
        &[one(Start, Right, Plague, 8), one(Asummon, Up, Thorns, 1)],
        &[
            body(0, 6),
            unit(
                0,
                100,
                Esummon,
                &[(Expose, 1, -1, Right), (Bomb, 2, -1, Up)],
            ),
        ],
        0,
    );
    assert_eq!(fired(&f, "A2"), [8]);
    assert_eq!(fired(&f, "B2"), [8]);
    assert_eq!(targets(first(&f, "B2", Expose))[0].unit, "A1");
    assert_eq!(targets(first(&f, "B2", Bomb))[0].unit, "At1");
    assert_eq!(first(&f, "A2", Thorns).after["At1"].thorns, 9);
}
