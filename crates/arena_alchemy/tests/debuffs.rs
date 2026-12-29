//! Playtest reactions must follow the actual new stacks, even after Cleanse.
use arena_alchemy::{Ability::*, EventKind as E, Trigger::*, *};

fn roster() -> Content {
    Content::load_trial(include_str!(
        "../../../alchemy/second-playtest/frozen/second-90.json"
    ))
    .unwrap()
}

fn debuffs(f: &Fight) -> Vec<(&str, Trigger, u32, &str, &str)> {
    f.events
        .iter()
        .filter_map(|e| match &e.kind {
            E::Queue {
                unit,
                trigger,
                a,
                that: Some(recipient),
                source: Some(caster),
                ..
            } if matches!(trigger, Adebuff | Edebuff) => Some((
                unit.as_str(),
                *trigger,
                *a,
                recipient.as_str(),
                caster.as_str(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn both_teams_react_to_the_same_application_and_keep_the_original_endpoints() {
    let c = roster();
    let hero = |id, name| make(&c, id, c.hero(name).unwrap());
    // Nurse can be the afflicted unit. Director still gets the original
    // value after the mark has gone, and can aim at the caster.
    for name in ["Virus", "Henchman", "Spy"] {
        let mut caster = hero(1, name);
        caster.nodes[0].level = 6;
        let f = fight(
            &c,
            &[caster, hero(2, "Equalizer")],
            &[hero(3, "Nurse"), hero(4, "Director")],
            7,
            Log::Full,
        );
        let qs = debuffs(&f);
        assert_eq!(qs.len(), 3, "{name} {qs:?}");
        let victim = qs[0].3;
        assert!(matches!(victim, "B1" | "B2"));
        assert_eq!(
            qs,
            [
                ("B1", Adebuff, 6, victim, "A1"),
                ("B2", Adebuff, 6, victim, "A1"),
                ("A2", Edebuff, 6, victim, "A1")
            ]
        );
        for (actor, skill, total, target) in [
            ("B1", Cleanse, 9, victim),
            ("B2", Shot, 12, "A1"),
            ("A2", Ricochet, 12, victim),
        ] {
            let node = f.events.iter().find(|e| matches!(&e.kind,
                E::Node { unit, ability, a, targets, from, .. }
                    if unit == actor && *ability == skill && *a == total
                        && from.a == 6 && targets[0].unit == target
            )).expect("response with the intended target");
            let s = node.after[victim];
            assert_eq!((s.plague, s.bomb, s.expose), (0, 0, 0));
        }
    }
}

#[test]
fn siphon_reports_the_hp_suppressed_once_and_none_on_an_empty_target() {
    let c = roster();
    let hero = |id, name| make(&c, id, c.hero(name).unwrap());
    let mut thief = hero(1, "Bat");
    // Try to drain once at battle start before anyone has extra HP.
    thief.trigger = Start;
    thief.nodes[0].dir = Side::Right;
    let f = fight(&c, &[thief], &[hero(2, "Nurse")], 7, Log::Full);
    assert!(debuffs(&f).is_empty());
    let f = fight(
        &c,
        &[hero(1, "Bat")],
        &[hero(2, "Physician"), hero(3, "Nurse")],
        7,
        Log::Full,
    );
    // Bat and Nurse can keep each other going through the *restored HP*
    // event. The shared budget still applies and the +5 never joins the drain.
    let qs = debuffs(&f);
    assert!(qs.len() >= 2);
    assert!(qs.iter().all(|q| *q == ("B2", Adebuff, 4, "B1", "A1")));
    for e in &f.events {
        if let E::Queue {
            trigger: Adebuff, ..
        } = e.kind
        {
            assert!(matches!(
                f.events[e.cause.unwrap()].kind,
                E::Node {
                    ability: Siphon,
                    ..
                }
            ));
        }
    }
    assert!(f.events.iter().any(|e| matches!(e.kind, E::Spent { .. })));
    assert!(f.events.iter().any(|e| matches!(&e.kind,
        E::Node { ability: Cleanse, a: 7, .. }
            if e.after["B1"].siphoned == 0 && e.after["B1"].max == 14
    )));
}

#[test]
fn the_caster_cannot_hear_itself_and_ticks_never_count_as_new_debuffs() {
    let c = roster();
    let mut actor = make(&c, 1, c.hero("Equalizer").unwrap());
    // A rewire can put Plague on the same enemy, waking an ally but not itself.
    actor.nodes[0].ability = Plague;
    let start = make(&c, 2, c.hero("Virus").unwrap());
    let mut victim = make(&c, 3, c.hero("Fighter").unwrap());
    victim.hp = 100;
    let f = fight(&c, &[start, actor], &[victim], 7, Log::Full);
    assert_eq!(debuffs(&f), [("A2", Edebuff, 4, "B1", "A1")]);
    assert!(f.events.iter().any(|e| matches!(&e.kind,
        E::Node { unit, ability: Plague, .. }
            if unit == "A2" && e.after["B1"].plague == 14
    )));
}

#[test]
fn stacking_on_the_listener_reports_only_the_new_amount() {
    let c = roster();
    let hero = |id, name| make(&c, id, c.hero(name).unwrap());
    let mut second = hero(2, "Virus");
    second.nodes[0].level = 6;
    let f = fight(
        &c,
        &[hero(1, "Virus"), second],
        &[hero(3, "Director")],
        7,
        Log::Full,
    );
    assert_eq!(
        debuffs(&f),
        [
            ("B1", Adebuff, 4, "B1", "A1"),
            ("B1", Adebuff, 6, "B1", "A2"),
        ]
    );
    assert!(f.events.iter().any(|e| matches!(&e.kind,
        E::Node { ability: Plague, .. } if e.after["B1"].plague == 10
    )));
}
