//! Version boundary, physical arrows and shop planning for the private pool.
use arena_alchemy::{Ability::*, Side::*, Trigger::*, *};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const TABLE: &str = include_str!("../../../alchemy/first-pool/rules.json");
const ARROWS: &str = include_str!("../../../alchemy/first-pool/ARROWS.md");

fn data() -> Value {
    let mut v: Value = serde_json::from_str(TABLE).unwrap();
    v["heroes"] = json!([{
        "tier":1, "name":"Fighter", "p":1, "hp":7, "trigger":"taken",
        "side":"U", "ability":"strength", "level":1
    }]);
    v
}
fn pool() -> Content {
    Content::load_trial(&data().to_string()).unwrap()
}
fn unit(c: &Content, id: u32, trigger: Trigger, ability: Ability, side: Side) -> Unit {
    let mut u = make(c, id, &c.heroes[0]);
    u.trigger = trigger;
    u.nodes[0].ability = ability;
    u.nodes[0].dir = side;
    u.battles = 1;
    u
}

#[test]
fn explicit_trial_and_historical_round_trips() {
    let old = Content::default();
    assert_eq!((old.rules_version, old.heroes.len()), (1, 37));
    let legacy = serde_json::to_string(&old).unwrap();
    assert_eq!(Content::load(&legacy).unwrap(), old);
    assert!(Content::load_trial(&legacy).is_err());
    assert!(Content::load_trial(TABLE).is_err(), "empty template");
    let c = pool();
    assert_eq!(c.rules_version, 2);
    assert_eq!(c.triggers.len(), 12);
    assert_eq!(c.abilities.len(), 18);
    assert_eq!(
        c.abilities
            .values()
            .map(|d| d.colour)
            .collect::<BTreeSet<_>>()
            .len(),
        11
    );
    assert_eq!(c.abilities[&Ricochet].colour, Colour::Grey);
    assert_eq!(serde_json::to_value(&c).unwrap(), data());
    assert_eq!(
        Content::load(&serde_json::to_string_pretty(&c).unwrap()).unwrap(),
        c
    );
    // Independently calculated from recursively key-sorted UTF-8 JSON.
    assert_eq!(c.fingerprint(), "eca76ea9431fb0f4");
}

#[test]
fn stale_and_experimental_inputs_never_fall_back_to_the_37() {
    let mut missing = data();
    missing.as_object_mut().unwrap().remove("rules_version");
    assert!(Content::load_trial(&missing.to_string()).is_err());
    assert!(Content::load(&missing.to_string()).is_err());
    for (path, value) in [
        ("/rules_version", json!(1)),
        ("/rules_version", json!(3)),
        ("/budget", json!(11)),
        ("/max_abilities", json!(4)),
        ("/unit_triggers_per_turn", json!(1)),
        ("/triggers/dealt/sides/U", json!("that-enemy")),
        ("/triggers/edeath/where", json!("kill")),
        ("/triggers/ashield/where", json!("any")),
        ("/triggers/eshield/colour", json!("grey")),
        ("/abilities/ricochet/colour", json!("blue")),
        ("/abilities/split/colour", json!("blue")),
        ("/abilities/reanimate/colour", json!("pink")),
        ("/abilities/vitality/sides/L", json!("hurt")),
        ("/abilities/split/sides/U", json!("other")),
        ("/heroes/0/tier", json!(0)),
        ("/heroes/0/level", json!(0)),
        ("/heroes/0/name", json!("  ")),
        ("/heroes/0/ability", json!("heal")),
        ("/heroes/0/trigger", json!("ehurt")),
        ("/heroes/0/trigger", json!("anydeath")),
    ] {
        let mut v = data();
        *v.pointer_mut(path).unwrap() = value;
        assert!(Content::load(&v.to_string()).is_err(), "{path}");
    }
    for (path, key, value) in [
        ("", "law", json!({})),
        ("", "fingerprint", json!("from file")),
        ("/triggers/strike", "mult", json!([1, 1])),
        ("/triggers/taken", "mult", json!([1, 2])),
        ("/abilities/ricochet", "repeat", json!(true)),
        ("/abilities/bone", "acts", json!([])),
        ("/abilities/grow", "worth", json!([1, 1])),
        ("/words", "other", json!("second target")),
    ] {
        let mut v = data();
        v.pointer_mut(path).unwrap()[key] = value;
        assert!(Content::load_trial(&v.to_string()).is_err(), "{path}/{key}");
    }
}

#[test]
fn towers_bind_both_version_and_all_roster_inputs() {
    let c = pool();
    let t = Tower::placeholder(&c);
    assert!(Tower::load(&c, &serde_json::to_string(&t).unwrap()).is_err());
    let json = t.trial_json(&c);
    assert_eq!(Tower::load(&c, &json).unwrap(), t);
    assert!(Tower::load(&Content::default(), &json).is_err());
    let mut changed = c.clone();
    changed.heroes[0].hp += 1;
    assert!(Tower::load(&changed, &json).is_err());
    for key in ["rules_version", "fingerprint"] {
        let mut v: Value = serde_json::from_str(&json).unwrap();
        v.as_object_mut().unwrap().remove(key);
        assert!(Tower::load(&c, &v.to_string()).is_err());
    }
    let mut v: Value = serde_json::from_str(&json).unwrap();
    v["floors"][0][0]["team"][0]["nodes"][0]["ability"] = json!("heal");
    assert!(Tower::load(&c, &v.to_string()).is_err());
}

#[test]
fn arrow_table_matches_every_port_and_worked_target() {
    let c = pool();
    let mut printed = BTreeMap::new();
    for row in ARROWS
        .lines()
        .filter(|s| s.starts_with("| M ") || s.starts_with("| A "))
    {
        let parts: Vec<_> = row.split('|').map(str::trim).collect();
        let name = &parts[1][2..];
        let mut sides = Sides::new();
        for (dir, cell) in [Up, Right, Left].into_iter().zip(&parts[3..6]) {
            if *cell == "—" {
                continue;
            }
            let (label, example) = cell.split_once(" → ").unwrap();
            assert!(!example.is_empty());
            let target = match label {
                "Self" => Target::Me,
                "Same" => Target::Same,
                "Source" => Target::Source,
                "Random Ally" => Target::Ally,
                "Random Enemy" => Target::Enemy,
                "Front" => Target::Front,
                _ => panic!("unexpected {cell}"),
            };
            sides.insert(dir, target);
        }
        assert!(printed.insert(name, sides).is_none());
    }
    for d in c.triggers.values() {
        assert_eq!(
            printed.remove(d.name.as_str()).as_ref(),
            Some(&d.sides),
            "{}",
            d.name
        );
    }
    for d in c.abilities.values() {
        assert_eq!(
            printed.remove(d.name.as_str()).as_ref(),
            Some(&d.sides),
            "{}",
            d.name
        );
    }
    assert!(printed.is_empty());
}

#[test]
fn starters_use_the_ordinary_endpoint_and_obey_house_restrictions() {
    let c = pool();
    let mut hero = c.heroes[0].clone();
    for (trigger, ability, allowed) in [
        (Edeath, Plague, &[][..]),
        (Edeath, Split, &[]),
        (Eshield, Shield, &[]),
        (Ehurt, Vitality, &[]),
        (Ehurt, Shot, &[]),
        (Ashield, Shot, &[]),
        (Eshield, Rob, &[]),
        (Start, Reanimate, &[]),
        (Start, Shot, &[Right]),
        (Start, Strength, &[Up, Left]),
        (Ashield, Shield, &[Up, Right, Left]),
        (Eshield, Break, &[Up, Right]),
        (Adeath, Plague, &[Right]),
        (Edeath, Grow, &[Up, Right]),
        (Dealt, Bone, &[Up]),
        (Dealt, Vitality, &[Left]),
        (Taken, Cleanse, &[Up]),
        (Esummon, Siphon, &[Up, Right]),
    ] {
        for side in [Up, Right, Left] {
            hero.trigger = trigger;
            hero.ability = ability;
            hero.side = side;
            let good = allowed.contains(&side);
            assert_eq!(c.legal_starter(&hero), good, "{hero:?}");
            let mut candidate = c.clone();
            candidate.heroes[0] = hero.clone();
            assert_eq!(candidate.validate().is_ok(), good, "{hero:?}");
        }
    }
}

fn child(u: &mut Unit, key: u32, ability: Ability, parent: i8, dir: Side) {
    u.nodes.push(Node {
        key,
        ability,
        level: 1,
        parent,
        dir,
    });
    u.looks.push(format!("donor{key}"));
}

#[test]
fn views_keep_the_event_source_across_the_fork_and_follow_the_new_body() {
    let c = pool();
    let mut u = unit(&c, 1, Eshield, Bomb, Up);
    child(&mut u, 2, Break, 0, Up);
    child(&mut u, 3, Shot, 0, Right);
    u.validate(&c).unwrap();
    let v = u.view(&c);
    assert_eq!(v.spots, [[0, -1], [0, -2], [1, -1]]);
    assert_eq!(v.nodes[0].reach.who, Target::Same);
    assert_eq!(v.nodes[1].reach.who, Target::Same);
    assert_eq!(v.nodes[2].reach.who, Target::Source);
    assert!(v.nodes.iter().all(|n| n.reach.side == Affinity::Foe));
    assert_eq!(v.nodes[2].reach.whom, "source");
    for ability in [Treant, Reanimate] {
        let mut u = unit(&c, 1, Esummon, ability, Up);
        child(&mut u, 2, Shield, 0, Up);
        child(&mut u, 3, Strength, 1, Up);
        u.validate(&c).unwrap();
        let v = u.view(&c);
        assert!(v.nodes[0].reach.fresh && v.nodes[0].reach.side == Affinity::Foe);
        assert!(v.nodes[1..].iter().all(|n| n.reach.fresh
            && n.reach.same
            && n.reach.side == Affinity::Us
            && n.reach.who == Target::Same));
    }
    for ability in [Ricochet, Bone, Split] {
        let mut u = unit(&c, 1, Dealt, ability, Up);
        child(&mut u, 2, Shot, 0, Up);
        u.validate(&c).unwrap();
        assert_eq!(u.repeated_by_in(&c, 1), None);
        assert_eq!(u.view(&c).nodes[1].reach.side, Affinity::Foe);
    }
}

#[test]
fn fusions_retain_a_paladin_and_allow_the_three_shots_but_no_duplicate_house() {
    let c = pool();
    let a = unit(&c, 1, Strike, Shot, Right);
    let mut b = unit(&c, 2, Eshield, Break, Right);
    b.battles = 0;
    assert!(!can_fuse(&c, &a, &b));
    assert!(!can_fuse(&c, &b, &a));
    b.battles = 1;
    let mut both = fuse(&c, &a, &b, Eshield).unwrap();
    both.validate(&c).unwrap();
    both.nodes[1].ability = Grow;
    assert!(both.validate(&c).is_err());
    let mut s = fuse(&c, &a, &unit(&c, 2, Dealt, Split, Up), Strike).unwrap();
    assert!(!can_fuse(&c, &s, &unit(&c, 3, Strike, Ricochet, Right)));
    s.battles = 1;
    let trio = fuse(&c, &s, &unit(&c, 3, Strike, Ricochet, Right), Strike).unwrap();
    trio.validate(&c).unwrap();
    let mut expected = trio.clone();
    expected
        .nodes
        .iter_mut()
        .find(|n| n.ability == Shot)
        .unwrap()
        .level += 1;
    assert_eq!(
        stack(&trio, &unit(&c, 4, Dealt, Shot, Up)).unwrap(),
        expected
    );
    for (first, second) in [
        (Split, Rob),
        (Expose, Split),
        (Reanimate, Plague),
        (Shield, Break),
        (Treant, Thorns),
        (Cleanse, Vitality),
        (Bone, Bomb),
    ] {
        assert!(!can_fuse(
            &c,
            &unit(&c, 1, Taken, first, Up),
            &unit(&c, 2, Taken, second, Up)
        ));
    }
}

#[test]
fn links_check_possible_recipients_instead_of_distance_to_the_giver() {
    let c = pool();
    let quiet = unit(&c, 2, Strike, Shot, Right);
    for (gift, listen) in [(Shield, Ashield), (Strength, Apower), (Grow, Apower)] {
        let mut giver = unit(&c, 1, Start, gift, Left);
        let listener = unit(&c, 3, listen, Shield, Up);
        let linked = |team: &[Unit]| links(&c, team).iter().any(|l| l.from == 1 && l.to == 3);
        // Only the listener can receive it. A listener is not its own neighbour.
        assert!(!linked(&[giver.clone(), listener.clone()]));
        // A distant giver can send it to the intervening unit.
        assert!(linked(&[giver.clone(), quiet.clone(), listener.clone()]));
        giver.nodes[0].dir = Up;
        assert!(!linked(&[giver.clone(), quiet.clone(), listener.clone()]));
        assert!(linked(&[giver, listener]));
    }

    let mut spore = unit(&c, 1, Start, Treant, Up);
    child(&mut spore, 4, Shield, 0, Up);
    let listener = unit(&c, 3, Ashield, Break, Left);
    let team = [listener.clone(), quiet.clone(), spore.clone()];
    assert!(links(&c, &team).iter().any(|l| l.node == 4 && l.to == 3));
    assert!(links(&c, &[quiet.clone(), listener, spore]).is_empty());
    let mut returning = unit(&c, 1, Adeath, Reanimate, Up);
    child(&mut returning, 4, Strength, 0, Up);
    let listener = unit(&c, 3, Apower, Strength, Left);
    assert!(
        links(&c, &[returning, quiet, listener])
            .iter()
            .any(|l| l.node == 4 && l.to == 3)
    );
}

#[test]
fn links_distinguish_actual_gains_from_conversions() {
    let c = pool();
    let team = [
        unit(&c, 1, Strike, Rob, Right),
        unit(&c, 2, Ashield, Shield, Up),
        unit(&c, 3, Ahp, Strength, Up),
        unit(&c, 4, Apower, Strength, Left),
        unit(&c, 5, Edeath, Grow, Up),
    ];
    let reaches = |u: Unit| {
        let mut row = team.clone();
        row[0] = u;
        links(&c, &row)
            .into_iter()
            .filter(|l| l.from == 1)
            .map(|l| l.trigger)
            .collect::<Vec<_>>()
    };
    assert_eq!(reaches(team[0].clone()), [Ashield, Ahp]);
    assert!(reaches(unit(&c, 1, Strike, Rob, Up)).is_empty());
    assert_eq!(reaches(unit(&c, 1, Taken, Cleanse, Up)), [Ahp]);
    assert_eq!(reaches(unit(&c, 1, Start, Grow, Left)), [Ahp, Apower]);
    for a in [Siphon, Break] {
        assert!(reaches(unit(&c, 1, Taken, a, Right)).is_empty());
    }
    assert!(links(&c, &[unit(&c, 1, Ahp, Vitality, Up)]).is_empty());
    let cannon = unit(&c, 1, Strike, Bone, Right);
    let youngest = unit(&c, 2, Dealt, Shot, Up);
    assert!(links(&c, &[cannon, youngest]).is_empty());
}

#[test]
fn automatic_fusion_avoids_the_missing_source_of_battle_start() {
    let c = pool();
    let bomb = unit(&c, 1, Start, Bomb, Right);
    let gift = unit(&c, 2, Strike, Strength, Up);
    let fused = fuse(&c, &bomb, &gift, Start).unwrap();
    let choice = &fused.view(&c).nodes[1].reach;
    assert_eq!(choice.side, Affinity::Us);
    assert_ne!(choice.who, Target::Source);

    // Wire that branch manually before swapping triggers. It cannot wake
    // anyone on Start, even through a child with its own independent target.
    let mut inert = bomb;
    child(&mut inert, 2, Shield, 0, Right);
    child(&mut inert, 3, Shot, 1, Right);
    inert.validate(&c).unwrap();
    assert!(links(&c, &[inert, unit(&c, 4, Dealt, Shot, Up)]).is_empty());
}
