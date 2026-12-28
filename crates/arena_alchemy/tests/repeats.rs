use arena_alchemy::*;

fn node(key: u32, ability: Ability, level: u32, parent: i8, dir: Side) -> Node {
    Node {
        key,
        ability,
        level,
        parent,
        dir,
    }
}
fn body(id: u32, hp: u32, trigger: Trigger, nodes: Vec<Node>) -> Unit {
    Unit {
        id,
        looks: vec!["Caster".into(); nodes.len()],
        p: 1,
        hp,
        trigger,
        nodes,
        battles: 1,
    }
}
/// What the last node of the first unit did in all, and how often it was asked to.
fn did(c: &Content, nodes: Vec<Node>, victim: u32) -> (u64, u64) {
    let last = nodes.len() - 1;
    let quiet = |id, hp| {
        body(
            id,
            hp,
            Trigger::Eshield,
            vec![node(id, Ability::Heal, 1, -1, Side::Up)],
        )
    };
    let team = [
        body(1, 900, Trigger::Start, nodes),
        quiet(50, victim),
        quiet(51, 90),
    ];
    let foes = [quiet(60, 900), quiet(61, 900)];
    let f = fight(c, &team, &foes, 1, Log::Full);
    let log = serde_json::to_value(&f.events).unwrap();
    let e = log
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "node" && e["node"] == last)
        .expect("it acts");
    let sum = e["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            ["damage", "shield", "vitality", "strength", "plague", "bomb", "expose", "summon"]
                .iter()
                .filter_map(|k| t[k].as_u64())
                .sum::<u64>()
        })
        .sum();
    (sum, e["from"]["c"].as_u64().unwrap())
}

/// What `repeated_by` promises is what a fight does.
#[test]
fn every_hit() {
    let c = Content::default();
    use Ability::*;
    for a in c.abilities.keys().copied() {
        // Heal has nobody to heal before the first blow. It counts like Vitality.
        if a == Heal || a == Ricochet {
            continue;
        }
        let blue = |a| c.abilities[&a].colour == c.abilities[&Ricochet].colour;
        let dir = *c.abilities[if blue(a) { &Bone } else { &Ricochet }]
            .sides
            .keys()
            .next()
            .unwrap();
        // The same amount, once and four times.
        let [one, four] = [1, 4].map(|k| {
            let above = if blue(a) {
                node(1, Bone, 1, -1, Side::Right)
            } else {
                node(1, Ricochet, k, -1, Side::Right)
            };
            did(
                &c,
                vec![above, node(2, a, 2, 0, dir)],
                if blue(a) { k } else { 1 },
            )
        });
        assert_eq!((one.1, four.1), (1, 4), "{a:?}");
        let u = body(
            1,
            9,
            Trigger::Start,
            vec![
                node(1, if blue(a) { Bone } else { Ricochet }, 1, -1, Side::Right),
                node(2, a, 2, 0, dir),
            ],
        );
        assert!(one.0 > 0 || a == Reanimate, "{a:?}");
        match u.repeated_by(1) {
            Some(k) => assert_eq!((k, four.0), (1, one.0 * 4), "{a:?}"),
            None => assert_eq!(four.0, one.0, "{a:?}"),
        }
        assert_eq!(u.repeated_by(0), None);
    }
}

/// Damage Dealt never means the unit's own hit: its "that" side is on whom another ally hurt.
#[test]
fn a_waking_names_the_foe_another_ally_hurt() {
    let c = Content::default();
    let mut seen = 0;
    for floor in &Tower::default().floors {
        for p in floor.chunks(2).take(30) {
            let [a, b] = p else { continue };
            let f = fight(&c, &a.team, &b.team, 7, Log::Full);
            for e in &f.events {
                let EventKind::Queue { unit, trigger: Trigger::Dealt, that, .. } = &e.kind else { continue };
                let EventKind::Slam { hits, .. } = &f.events[e.cause.unwrap()].kind else { panic!("dealt without a slam") };
                let foe = hits.iter().find(|h| Some(&h.unit) == that.as_ref()).unwrap();
                assert!(foe.unit[..1] != unit[..1]);
                assert!(foe.parts.iter().any(|p| p.src.as_ref().is_some_and(|s| *s != *unit && s[..1] == unit[..1])));
                seen += 1
            }
        }
    }
    assert!(seen > 100, "only {seen}")
}
