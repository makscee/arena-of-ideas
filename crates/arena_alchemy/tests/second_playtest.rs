//! Playtest two changes the shop and Ally Death while retaining v2 recordings.
use arena_alchemy::{Action::*, EventKind as E, *};
use serde_json::Value;

const RELEASE: &str = include_str!("../../../alchemy/first-pool/frozen/weave-90.json");

fn second() -> Content {
    let mut next: Value =
        serde_json::from_str(include_str!("../../../alchemy/second-playtest/rules.json")).unwrap();
    let mut old: Value = serde_json::from_str(RELEASE).unwrap();
    next["heroes"] = old["heroes"].take();
    Content::load_trial(&next.to_string()).unwrap()
}

fn veteran(c: &Content, name: &str, id: u32) -> Unit {
    Unit {
        battles: 1,
        ..make(c, id, c.hero(name).unwrap())
    }
}

#[test]
fn saboteur_rolls_a_random_foe_even_when_the_last_hit_kills() {
    let c = Content::load_trial(include_str!(
        "../../../alchemy/second-playtest/frozen/second-90.json"
    ))
    .unwrap();
    let hero = |id, name| make(&c, id, c.hero(name).unwrap());
    let team = [hero(1, "Bolla"), hero(2, "Saboteur")];
    let foes = [hero(3, "Fighter"), hero(4, "Fighter")];
    let mut rolled = std::collections::BTreeSet::new();
    for seed in 0..32 {
        // Bolla strikes B1 for 4. Both foes live, so either can be first.
        // On turn two the next strike kills B1, leaving only B2.
        let f = fight(&c, &team, &foes, seed, Log::Full);
        for turn in [1, 2] {
            let targets = f
                .events
                .iter()
                .find_map(|e| match &e.kind {
                    E::Node {
                        unit,
                        ability: Ability::Split,
                        from,
                        a,
                        targets,
                        fizzle,
                        ..
                    } if unit == "A2" && e.turn == turn => {
                        assert!(!fizzle, "turn {turn}, seed {seed}");
                        assert_eq!((from.a, *a), (4, 10));
                        Some(targets)
                    }
                    _ => None,
                })
                .expect("Saboteur fired");
            if turn == 1 {
                assert_eq!(targets.len(), 2);
                assert_ne!(targets[0].unit, targets[1].unit);
                rolled.insert(targets[0].unit.clone());
            } else {
                assert_eq!(targets.len(), 1);
                assert_eq!(targets[0].unit, "B2");
                assert!(matches!(
                    targets[0].effect,
                    Change::Damage { damage: 5, .. }
                ));
            }
        }
    }
    assert_eq!(rolled.len(), 2);
}

#[test]
fn dealt_uses_the_random_enemy_for_children_and_keeps_the_allied_source() {
    let c = Content::load_trial(include_str!(
        "../../../alchemy/second-playtest/frozen/second-90.json"
    ))
    .unwrap();
    // Saboteur → Split Shot → Magic Missile. Strength hangs off Source.
    let mut unit = veteran(&c, "Saboteur", 2);
    for (name, id, parent, dir) in [("Caster", 3, 0, Side::Up), ("Fodder", 4, -1, Side::Left)] {
        let donor = veteran(&c, name, id);
        unit.looks.extend(donor.looks);
        unit.nodes.push(Node {
            parent,
            dir,
            ..donor.nodes[0]
        });
    }
    unit.validate(&c).unwrap();
    let first = unit.reach(&c, -1, Side::Up);
    let next = unit.reach(&c, 0, Side::Up);
    assert_eq!((first.who, first.same), (Target::Enemy, false));
    assert_eq!((next.who, next.same), (Target::Enemy, true));
    let team = [veteran(&c, "Bolla", 1), unit];
    let foes = [veteran(&c, "Fighter", 5), veteran(&c, "Fighter", 6)];
    for seed in 0..8 {
        let f = fight(&c, &team, &foes, seed, Log::Full);
        let target = |skill| {
            f.events
                .iter()
                .find_map(|e| match &e.kind {
                    E::Node {
                        unit,
                        ability,
                        targets,
                        ..
                    } if e.turn == 1 && unit == "A2" && *ability == skill => {
                        Some(targets[0].unit.as_str())
                    }
                    _ => None,
                })
                .unwrap()
        };
        assert_eq!(target(Ability::Shot), target(Ability::Split));
        assert_eq!(target(Ability::Strength), "A1");
    }
}

#[test]
fn bat_follows_the_enemy_that_gained_hp_and_ignores_fresh_bodies() {
    let c = Content::load_trial(include_str!(
        "../../../alchemy/second-playtest/frozen/second-90.json"
    ))
    .unwrap();
    let hero = |id, name| make(&c, id, c.hero(name).unwrap());
    let bat = [hero(1, "Bat")];
    let mut doctor = hero(2, "Physician");
    let check = |foes: &[Unit], recipient: &str, gain: u32| {
        let f = fight(&c, &bat, foes, 7, Log::Full);
        assert!(f.events.iter().any(|e| matches!(&e.kind,
            E::Queue { unit, trigger: Trigger::Ehp, a, that: Some(same), source: Some(giver), .. }
                if unit == "A1" && *a == gain && same == recipient && giver == "B1")));
        assert!(f.events.iter().any(|e| matches!(&e.kind,
            E::Node { unit, ability: Ability::Siphon, from, a, targets, .. }
                if unit == "A1" && from.a == gain && *a == gain + 5 + gain
                   && targets[0].unit == recipient
                   && matches!(targets[0].effect, Change::Rob {rob, what: Source::Hp} if rob == gain))));
    };
    check(std::slice::from_ref(&doctor), "B1", 4);
    check(&[hero(2, "Bolla")], "B1", 2);
    doctor.nodes[0].dir = Side::Left;
    check(&[doctor, hero(3, "Fighter")], "B2", 4);
    let f = fight(&c, &bat, &[hero(2, "Planter")], 7, Log::Full);
    assert!(f.events.iter().any(|e| matches!(&e.kind,
        E::Node { ability: Ability::Treant, targets, .. }
            if matches!(targets[0].effect, Change::Summon { summon: 1, revived: false }))));
    assert!(!f.events.iter().any(|e| matches!(
        &e.kind,
        E::Queue {
            trigger: Trigger::Ehp,
            ..
        }
    )));
}

#[test]
fn bat_hears_all_healing_but_drains_only_living_overheal() {
    let c = Content::load_trial(include_str!(
        "../../../alchemy/second-playtest/frozen/second-90.json"
    ))
    .unwrap();
    // Doctor casts Vitality 4 before every impact. Bat's first strike
    // leaves 2 or 4 wounds, so the second cast has 2 or 0 extra HP.
    for (power, extra) in [(2, 2), (4, 0)] {
        let mut bat = make(&c, 1, c.hero("Bat").unwrap());
        bat.p = power;
        let mut doctor = make(&c, 2, c.hero("Doctor").unwrap());
        doctor.p = 3; // Keep the 4-point Strike fixture independent of roster tuning.
        let f = fight(&c, &[bat], &[doctor], 7, Log::Full);
        let drains = f
            .events
            .iter()
            .filter_map(|e| {
                if let E::Node {
                    ability: Ability::Siphon,
                    from,
                    a,
                    targets,
                    ..
                } = &e.kind
                    && let Change::Rob { rob, .. } = targets[0].effect
                {
                    Some((from.a, rob, *a))
                } else {
                    None
                }
            })
            .take(2)
            .collect::<Vec<_>>();
        assert_eq!(drains, [(4, 4, 13), (4, extra, 9 + extra)]);
    }
}

#[test]
fn drawn_floors_keep_the_last_heart_and_bank_until_a_win() {
    let c = Content::load_trial(include_str!(
        "../../../alchemy/second-playtest/frozen/second-90.json"
    ))
    .unwrap();
    assert!(c.keep_life_on_draw);
    let mut t = Tower::placeholder(&c);
    let mut r = Run::new(&c, &t, 3);
    let mirror = make(&c, 100, c.hero("Bolla").unwrap());
    // Drop to one life, then draw through both banking floors.
    for _ in 0..3 {
        assert_eq!(
            r.act(&c, &t, StartFight).unwrap().unwrap().winner,
            Winner::B
        );
    }
    r.team.push(mirror.clone());
    for floor in 4..=10 {
        r.opponent.team = vec![mirror.clone()];
        assert_eq!(r.floor, floor);
        assert_eq!(
            r.act(&c, &t, StartFight).unwrap().unwrap().winner,
            Winner::Draw
        );
        assert_eq!((r.wins, r.losses, r.draws), (0, 3, floor as u32 - 3));
        assert_eq!((r.lives, r.spare), (1, c.lives_banked(r.floor)));
        assert_eq!(r.team[0].battles, r.draws);
        assert_eq!((r.over, r.won), (floor == 10, false));
        r = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        r.validate(&c).unwrap();
        if floor == 5 {
            let mut next = r.clone();
            next.opponent.team.clear();
            next.act(&c, &t, StartFight).unwrap();
            assert_eq!((next.lives, next.spare, next.wins), (2, 0, 1));
            next.validate(&c).unwrap();
        }
    }
    assert!(t.promote(&c, &r, "player").is_err());
    assert!(r.act(&c, &t, StartFight).is_err());
}

#[test]
fn only_the_new_playtest_advances_on_a_free_opening_draw() {
    for (json, free) in [
        (RELEASE, false),
        (
            include_str!("../../../alchemy/second-playtest/frozen/reserve-90.json"),
            false,
        ),
        (
            include_str!("../../../alchemy/second-playtest/frozen/second-90.json"),
            true,
        ),
    ] {
        let c = Content::load_trial(json).unwrap();
        let t = Tower::placeholder(&c);
        let mut r = Run::new(&c, &t, 1);
        r.team = vec![make(&c, 100, c.hero("Bolla").unwrap())];
        r.opponent.team = r.team.clone();
        assert_eq!(
            r.act(&c, &t, StartFight).unwrap().unwrap().winner,
            Winner::Draw
        );
        assert_eq!((r.floor, r.wins, r.draws), (2, 0, u32::from(free)));
        assert_eq!(
            (r.losses, r.lives),
            (u32::from(!free), c.lives - u32::from(!free))
        );
        r.validate(&c).unwrap();
        r.draws += 1;
        assert!(r.validate(&c).is_err());
    }
}

#[test]
fn bolla_opens_at_four_twelve_and_donates_only_four_levels() {
    let c = Content::load_trial(include_str!(
        "../../../alchemy/second-playtest/frozen/second-90.json"
    ))
    .unwrap();
    let bolla = make(&c, 1, c.hero("Bolla").unwrap());
    let folla = make(&c, 2, c.hero("Folla").unwrap());
    assert_eq!((bolla.p, bolla.hp, bolla.nodes[0].level), (2, 10, 4));
    let result = fight(
        &c,
        std::slice::from_ref(&bolla),
        std::slice::from_ref(&folla),
        7,
        Log::Full,
    );
    let grow = result
        .events
        .iter()
        .find(|e| matches!(&e.kind, E::Node { unit, ability: Ability::Grow, .. } if unit == "A1"))
        .unwrap();
    let body = grow.after["A1"];
    assert_eq!((body.p, body.hp, body.max), (4, 12, 12));
    let stacked = stack(&folla, &bolla).unwrap();
    let mut expected = folla;
    expected.nodes[0].level += 4;
    assert_eq!(stacked, expected);
}

fn full(c: &Content, t: &Tower) -> Run {
    let mut r = Run::new(c, t, 3);
    r.team = ["Battle_Mage", "Fighter", "Fighter", "Injector", "Keeper"]
        .iter()
        .enumerate()
        .map(|(i, n)| veteran(c, n, 200 + i as u32))
        .collect();
    r.bench = vec![
        Some(veteran(c, "Coach", 205)),
        Some(veteran(c, "Physician", 206)),
    ];
    r.validate(c).unwrap();
    r
}

#[test]
fn separate_tables_and_towers_for_the_same_heroes() {
    let old = Content::load_trial(RELEASE).unwrap();
    assert_eq!(old.fingerprint(), "b466ccaca3042598");
    let new = second();
    let mut control = old.clone();
    control.rules_version = 3;
    control.keep_life_on_draw = true;
    for trigger in [Trigger::Ehp, Trigger::Adebuff, Trigger::Edebuff] {
        control.triggers.insert(trigger, new.triggers[&trigger].clone());
    }
    let dealt = control.triggers.get_mut(&Trigger::Dealt).unwrap();
    dealt.sides.insert(Side::Up, Target::Enemy);
    control.gold = vec![5, 6, 7, 8, 9, 10];
    let death = control.triggers.get_mut(&Trigger::Adeath).unwrap();
    death.r#where = Where::Any;
    death.name = "Ally Death".into();
    death.line = "An ally dies".into();
    assert_eq!(new, control);
    let tower = Tower::placeholder(&new);
    let encoded = tower.trial_json(&new);
    assert_eq!(tower, Tower::load(&new, &encoded).unwrap());
    assert!(Tower::load(&old, &encoded).is_err());
    let mut swapped = new.clone();
    swapped.rules_version = 2;
    assert!(Content::load_trial(&serde_json::to_string(&swapped).unwrap()).is_err());
    swapped.rules_version = 3;
    swapped.gold = old.gold;
    assert!(swapped.validate().is_err());
}

#[test]
fn reset_including_sales_and_keep_the_frozen_offer() {
    for c in [Content::load_trial(RELEASE).unwrap(), second()] {
        let t = Tower::placeholder(&c);
        let mut r = Run::new(&c, &t, 3);
        let new = c.rules_version == 3;
        assert_eq!(r.gold, if new { 5 } else { 4 });
        r.act(&c, &t, Buy { offer: 0, place: 0 }).unwrap();
        r.act(&c, &t, Sell { unit: 0 }).unwrap();
        assert_eq!(r.gold, if new { 3 } else { 2 });
        r.act(&c, &t, Freeze { offer: 1 }).unwrap();
        let frozen = r.offers[1].as_ref().unwrap().unit.clone();
        r.act(&c, &t, StartFight).unwrap();
        assert_eq!(r.gold, if new { 6 } else { 8 });
        assert_eq!(
            r.offers[1],
            Some(Offer {
                unit: frozen,
                frozen: false
            })
        );
        r.validate(&c).unwrap();
    }
    let c = second();
    let mut t = Tower::placeholder(&c);
    // Keep the walk deterministic all the way through the last shop.
    for floor in &mut t.floors {
        floor[0].team.clear();
    }
    let mut r = Run::new(&c, &t, 3);
    for expected in [5, 6, 7, 8, 9, 10, 10, 10, 10, 10] {
        assert_eq!(r.gold, expected);
        if r.floor == 1 {
            r.act(&c, &t, Buy { offer: 0, place: 0 }).unwrap();
        }
        r.act(&c, &t, StartFight).unwrap();
        r.validate(&c).unwrap();
    }
    assert!(r.won);
}

#[test]
fn fuse_fills_the_gap_immediately_and_cancel_restores_the_exact_bench() {
    let c = second();
    let t = Tower::placeholder(&c);
    let r = full(&c, &t);
    for (from, into, slot) in [
        (0, 1, 0),
        (0, BENCH, 4),
        (0, BENCH + 1, BENCH),
        (BENCH, BENCH + 1, BENCH),
        (BENCH, 0, 0),
    ] {
        let mut open = r.clone();
        open.act(&c, &t, Fuse { from, into }).unwrap();
        assert_eq!(open.team.len(), 5);
        assert!(open.bench[0].is_some() && open.bench[1].is_none());
        assert_eq!(open.fusion.as_ref().unwrap().unit, slot);
        assert_eq!(open.at(slot).unwrap().id, r.at(into).unwrap().id);
        if from < BENCH {
            assert_eq!(open.team.last().unwrap().id, 205)
        }
        open.validate(&c).unwrap();
        let mut restored: Run =
            serde_json::from_str(&serde_json::to_string(&open).unwrap()).unwrap();
        if restored.legal_actions(&c).contains(&SwapTrigger) {
            restored.act(&c, &t, SwapTrigger).unwrap();
            restored.validate(&c).unwrap();
        }
        restored.act(&c, &t, Cancel).unwrap();
        assert_eq!(r, restored);
        open.act(&c, &t, Seal).unwrap();
        open.validate(&c).unwrap();
    }
}

#[test]
fn no_gaps_from_buy_or_drag_and_no_stale_saves() {
    let c = second();
    let t = Tower::placeholder(&c);
    let mut r = full(&c, &t);
    r.bench.fill(None);
    let rejected = |r: &Run, a: Action| {
        assert!(!r.legal_actions(&c).contains(&a));
        let mut copy = r.clone();
        assert!(copy.act(&c, &t, a).is_err());
        assert_eq!(&copy, r);
    };
    rejected(
        &r,
        Buy {
            offer: 0,
            place: BENCH + 1,
        },
    );
    rejected(&r, Reorder { from: 0, to: BENCH });
    let mut less = r.clone();
    less.team.pop();
    rejected(
        &less,
        Buy {
            offer: 0,
            place: BENCH,
        },
    );
    rejected(&less, Reorder { from: 0, to: BENCH });
    r.act(
        &c,
        &t,
        Buy {
            offer: 0,
            place: BENCH,
        },
    )
    .unwrap();
    let bought = r.at(BENCH).unwrap().id;
    assert_eq!(r.gold, 2);
    rejected(
        &r,
        Reorder {
            from: BENCH,
            to: BENCH + 1,
        },
    );
    rejected(
        &r,
        Fuse {
            from: BENCH,
            into: 0,
        },
    );
    r.act(&c, &t, Reorder { from: BENCH, to: 3 }).unwrap();
    assert_eq!(r.team[3].id, bought);
    assert_eq!(r.at(BENCH).unwrap().id, 203);
    r.validate(&c).unwrap();
    let mut bad = r.clone();
    bad.bench.swap(0, 1);
    assert!(bad.validate(&c).is_err());
    r.team.pop();
    assert!(r.validate(&c).is_err());
}

#[test]
fn stack_and_sale_promote_in_order_only_fielded_units_learn() {
    let c = second();
    let t = Tower::placeholder(&c);
    let mut r = full(&c, &t);
    for u in r.bench.iter_mut().flatten() {
        u.battles = 0;
    }
    let mut target = r.team[1].clone();
    target.nodes[0].level += r.team[2].nodes[0].level;
    r.act(&c, &t, Stack { from: 2, into: 1 }).unwrap();
    assert_eq!(r.team[1], target);
    assert_eq!(r.team[4].id, 205);
    assert_eq!(r.at(BENCH).unwrap().id, 206);
    assert!(!r.legal_actions(&c).contains(&Fuse { from: 4, into: 0 }));
    r.act(&c, &t, StartFight).unwrap();
    assert_eq!(r.team[4].battles, 1);
    assert_eq!(r.at(BENCH).unwrap().battles, 0);
    r.act(&c, &t, Sell { unit: 3 }).unwrap();
    assert_eq!(r.team[4].id, 206);
    assert!(r.bench.iter().all(Option::is_none));
    r.validate(&c).unwrap();
}

#[test]
fn all_legal_actions_keep_the_queue_compact() {
    let c = second();
    let t = Tower::placeholder(&c);
    let mut r = full(&c, &t);
    for waiting in (0..=c.bench).rev() {
        r.bench[waiting..].fill(None);
        for a in r.legal_actions(&c) {
            let mut next = r.clone();
            next.act(&c, &t, a.clone())
                .unwrap_or_else(|e| panic!("{a:?}: {e}"));
            next.validate(&c).unwrap_or_else(|e| panic!("{a:?}: {e}"));
        }
    }
}

#[test]
fn ally_death_reaches_the_back_with_effective_hp_and_the_original_killer() {
    for c in [Content::load_trial(RELEASE).unwrap(), second()] {
        // The front unit starts at 7 and gains 4 vitality. Its killer
        // survives, so both near and far shots should be able to target it.
        let mut front = veteran(&c, "Physician", 1);
        front.hp = 7;
        let team = [front, veteran(&c, "Gaffer", 2), veteran(&c, "Gaffer", 3)];
        let mut killer = veteran(&c, "Fighter", 4);
        killer.hp = 100;
        killer.p = 20;
        let f = fight(&c, &team, &[killer], 0, Log::Full);
        let shots: Vec<_> = f
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                E::Node {
                    unit,
                    ability: Ability::Shot,
                    from,
                    targets,
                    ..
                } if e.turn == 1 => {
                    assert_eq!(from.a, 11);
                    assert_eq!(targets[0].unit, "B1");
                    Some(unit.as_str())
                }
                _ => None,
            })
            .collect();
        if c.rules_version == 2 {
            assert_eq!(shots, ["A2"]);
        } else {
            assert_eq!(shots, ["A2", "A3"]);
        }
    }
}

#[test]
fn bone_cannon_links_to_the_distant_listener_but_never_wakes_itself() {
    let c = second();
    let mut cannon = veteran(&c, "Pit", 2);
    cannon.trigger = Trigger::Adeath;
    let team = [
        veteran(&c, "Gaffer", 1),
        cannon,
        veteran(&c, "Bolla", 3),
        veteran(&c, "Bolla", 4),
    ];
    let link = links(&c, &team);
    assert!(
        link.iter()
            .any(|l| l.trigger == Trigger::Adeath && l.from == 2 && l.to == 1)
    );
    let old = Content::load_trial(RELEASE).unwrap();
    assert!(
        !links(&old, &team)
            .iter()
            .any(|l| l.trigger == Trigger::Adeath && l.from == 2 && l.to == 1)
    );
    // Give the cannon a real activation via a front ally's death.
    let mut killer = veteran(&c, "Fighter", 10);
    killer.hp = 100;
    killer.p = 50;
    let f = fight(&c, &team, &[killer], 0, Log::Full);
    let sacrifices: Vec<_> = f
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Node {
                unit,
                ability: Ability::Bone,
                sacrifice: Some(victim),
                ..
            } if e.turn == 1 && unit == "A2" => Some(victim.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(sacrifices, ["A4"]);
}
