use super::*;
use crate::constellation::{Beat, SourceId};
use Direction::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Definition {
    key: String,
    kind: String,
    input: Option<String>,
    outputs: BTreeMap<char, [String; 4]>,
}

#[derive(Deserialize)]
struct Study {
    ports: Vec<Definition>,
    examples: Vec<String>,
    pairs: Vec<String>,
    invalid: Vec<String>,
    scale: Vec<String>,
}

fn study() -> Study {
    serde_json::from_str(include_str!(
        "../../../../../game/fixtures/constellation/study.json"
    ))
    .unwrap()
}

fn direction(d: char) -> Direction {
    match d {
        'U' => Up,
        'R' => Right,
        'D' => Down,
        'L' => Left,
        _ => panic!("unexpected direction {d}"),
    }
}

// Fixture indices only. Real saves and replay nodes need not be consecutive.
fn graph(code: &str) -> Graph {
    let nodes = code
        .split_whitespace()
        .enumerate()
        .map(|(i, token)| {
            let (key, parent) = if i == 0 {
                (token, None)
            } else {
                let at = token.find(|c: char| c.is_ascii_lowercase()).unwrap();
                let id = NodeId(token[1..at].parse().unwrap());
                (
                    &token[at..],
                    Some((id, direction(token.chars().next().unwrap()))),
                )
            };
            Node {
                id: NodeId(i as u32),
                key: key.to_owned(),
                amount: u16::from(i != 0),
                parent,
            }
        })
        .collect();
    Graph {
        owner: SourceId(1),
        nodes,
    }
}

#[test]
fn library_ports_match_all_roles_and_moments() {
    let study = study();
    assert_eq!(study.ports.len(), 27);
    for def in study.ports {
        let part = part(&def.key).unwrap();
        assert_eq!(
            format!("{:?}", part.input).to_lowercase(),
            def.input.unwrap_or(def.kind)
        );
        assert_eq!(part.outputs.len(), def.outputs.len());
        for (dir, [when, role, relation, life]) in def.outputs {
            let port = part
                .outputs
                .iter()
                .find(|p| p.direction == direction(dir))
                .unwrap();
            assert_eq!(port.moment.label(), when);
            assert_eq!(port.role.label(), role);
            assert_eq!(format!("{:?}", port.relation).to_lowercase(), relation);
            assert_eq!(format!("{:?}", port.life).to_lowercase(), life);
        }
    }
}

#[test]
fn library_trees_alternate_pairs_and_scale() {
    let data = study();
    assert_eq!(
        (data.examples.len(), data.pairs.len(), data.scale.len()),
        (35, 30, 2)
    );
    for case in data.examples.iter().chain(&data.pairs).chain(&data.scale) {
        let graph = graph(case);
        let text = describe(&graph).unwrap();
        assert_eq!(text.matches(" · ").count(), graph.nodes.len() - 1, "{case}");
        for n in 1..graph.nodes.len() {
            let mut prefix = graph.clone();
            let rest = prefix.nodes.split_off(n);
            assert_eq!(
                completion(&prefix, &rest),
                Ok(Completion::Incomplete),
                "{case}"
            );
        }
    }
    for pair in data.pairs.chunks_exact(2) {
        assert_eq!(graph(&pair[0]).nodes[1].key, graph(&pair[1]).nodes[1].key);
    }
    for (case, width) in data.scale.iter().zip([3, 5]) {
        let places = layout(&graph(case)).unwrap();
        let xs = places.iter().map(|n| n.position.0);
        assert_eq!(xs.clone().max().unwrap() - xs.min().unwrap() + 1, width);
    }
}

#[test]
fn library_rejections_and_malformed_graphs() {
    let data = study();
    assert_eq!(data.invalid.len(), 11);
    for (i, code) in data.invalid.iter().enumerate() {
        let error = layout(&graph(code)).unwrap_err();
        match i {
            0..6 => assert!(matches!(error, Error::Occupied(_)), "{code}"),
            9 => assert_eq!(error, Error::MissingOutput),
            _ => assert_eq!(error, Error::WrongRecipient),
        }
    }
    for code in [
        "wound R0summon L1shield",
        "strike R0expose D1shot U2plague",
        "move D0revive",
        "move R0revive",
        "strike R0shot U1silence D2plague",
        "",
        "heal",
        "strike U0strike",
        "strike R1shot",
        "hurt U0heal R0heal",
        "strike R0shot R0heal",
        "unknown",
        "strike U0unknown",
    ] {
        assert!(describe(&graph(code)).is_err(), "{code}");
    }
    let mut broken = graph("strike R0shot");
    broken.nodes[1].id = NodeId(0);
    assert_eq!(layout(&broken), Err(Error::DuplicateId));
}

#[test]
fn reader_groups_siblings_and_follows_local_sources() {
    let mut g = graph("falls D0revive L1shield");
    g.nodes[2].amount = 2;
    assert!(
        describe(&g)
            .unwrap()
            .contains("give the unit that cast Revive 2 Shield")
    );
    let g = graph("strike U0summon L1shield R1shot U1heal");
    let text = describe(&g).unwrap();
    assert_eq!(text.matches("when the Treant arrives").count(), 1);
    assert!(text.contains("give the unit that summoned it 1 Shield"));
    assert!(text.find("← Shield").unwrap() < text.find("when the Treant loses HP").unwrap());
    assert!(
        describe(&graph("wound L0shot"))
            .unwrap()
            .contains("the attacker who hurt the ally")
    );
    let g = graph("strike R0plague U1shot R1swap D1revive");
    let places = layout(&g).unwrap();
    assert_eq!(
        places[2..]
            .iter()
            .map(|p| (p.incoming.unwrap().role, p.side, p.incoming.unwrap().life))
            .collect::<Vec<_>>(),
        [
            (Role::Infected, Side::Foe, Life::Live),
            (Role::SkeletonOpponent, Side::Foe, Life::Contact),
            (Role::FallenSkeleton, Side::Ally, Life::Dead)
        ]
    );
    for (key, spent) in [
        ("curse", Moment::CurseDamage),
        ("expose", Moment::Amplify),
        ("silence", Moment::Prevent),
    ] {
        let ns = layout(&graph(&format!("strike R0{key} U1shot D1plague"))).unwrap();
        let (a, b) = (ns[2].incoming.unwrap(), ns[3].incoming.unwrap());
        assert_eq!((a.moment, b.moment), (Moment::Apply, spent));
        assert_eq!(a.role, b.role);
        assert_eq!(ns[2].side, Side::Foe);
    }
}

// Independent baseline: consume typed outputs without looking at coordinates.
fn without_geometry(ports: &[(Output, Side)], pool: &[&str]) -> bool {
    if pool.is_empty() {
        return true;
    }
    for (i, key) in pool.iter().enumerate() {
        let child = part(key).unwrap();
        for (j, &(port, parent)) in ports.iter().enumerate() {
            if !port.accepts(parent, child.input) {
                continue;
            }
            let mut next = ports.to_vec();
            next.remove(j);
            next.extend(child.outputs.iter().map(|&o| (o, port.side(parent))));
            let mut rest = pool.to_vec();
            rest.remove(i);
            if without_geometry(&next, &rest) {
                return true;
            }
        }
    }
    false
}

#[test]
fn library_all_three_ability_inventories_lose_exactly_fifteen_to_geometry() {
    let study = study();
    let (roots, mut keys): (Vec<_>, Vec<_>) = study
        .ports
        .iter()
        .map(|def| def.key.as_str())
        .partition(|k| part(k).unwrap().input == Input::Trigger);
    assert_eq!((roots.len(), keys.len()), (12, 15));
    keys.sort();
    let mut lost = BTreeSet::new();
    let mut possible = 0;
    for root in roots {
        let graph = graph(root);
        let ports: Vec<_> = outputs(root)
            .unwrap()
            .iter()
            .map(|&o| (o, Side::Ally))
            .collect();
        for (i, a) in keys.iter().enumerate() {
            for (j, b) in keys.iter().enumerate().skip(i + 1) {
                for c in &keys[j + 1..] {
                    let pool = [*a, *b, *c];
                    let inventory: Vec<_> = pool
                        .iter()
                        .enumerate()
                        .map(|(i, k)| Node {
                            id: NodeId(i as u32 + 1),
                            key: k.to_string(),
                            parent: None,
                            amount: 1,
                        })
                        .collect();
                    let free = without_geometry(&ports, &pool);
                    if completion(&graph, &inventory) == Ok(Completion::Incomplete) {
                        assert!(free);
                        possible += 1;
                    } else if free {
                        lost.insert((root, pool));
                    }
                }
            }
        }
    }
    assert_eq!(possible, 5004);
    assert_eq!(possible + lost.len(), 5019);
    for trigger in ["strike", "hurt", "arrive"] {
        for other in ["shot", "heal", "expose", "curse", "silence"] {
            let mut set = ["bone", "revive", other];
            set.sort();
            assert!(lost.remove(&(trigger, set)));
        }
    }
    assert!(lost.is_empty());
}

#[derive(Deserialize)]
struct Walk {
    seed: u64,
    build: Graph,
    other_parent: Graph,
    beats: Vec<Beat>,
}

fn walk() -> Walk {
    serde_json::from_str(include_str!(
        "../../../../../game/fixtures/constellation/shield-counter.json"
    ))
    .unwrap()
}

fn unit(graph: Graph, copies: &[u16]) -> Unit {
    let donors: Vec<_> = graph
        .nodes
        .iter()
        .skip(1)
        .zip(copies)
        .map(|(n, &copies)| Donor {
            hero: format!("hero-{}", n.id.0),
            node: n.id,
            copies,
        })
        .collect();
    let body = Body {
        hero: donors[0].hero.clone(),
        power: graph.owner.0 as u16,
        health: 6,
    };
    let unit = Unit {
        graph,
        body,
        donors,
    };
    unit.validate().unwrap();
    unit
}

fn partner(code: &str, copies: u16) -> Unit {
    let mut g = graph(code);
    g.owner = SourceId(9);
    for n in &mut g.nodes {
        n.id.0 += 10;
        if let Some((id, _)) = &mut n.parent {
            id.0 += 10;
        }
    }
    unit(g, &[copies])
}

fn prepared() -> (Unit, Unit) {
    let w = walk();
    assert_eq!(w.seed, 177);
    let mut support = w.build;
    support.nodes.truncate(4);
    (unit(support, &[3, 3, 1]), unit(w.other_parent, &[3, 2]))
}

#[test]
fn shield_counter_stacks_switches_returns_and_reloads() {
    let (support, mut donor) = prepared();
    assert_eq!(
        Fusion::new(&donor, &support).unwrap_err(),
        Error::MissingTriple
    );
    let old = donor.graph.clone();
    donor.stack("hero-5").unwrap();
    assert!(donor.triple_ready());
    let mut draft = Fusion::new(&donor, &support).unwrap();
    assert_eq!(draft.graph(), &donor.graph);
    draft.remove(NodeId(4)).unwrap();
    assert_eq!(draft.inventory().len(), 5);
    draft.switch();
    assert_eq!(draft.graph(), &support.graph);
    assert_eq!(draft.body(), &support.body);
    assert_eq!(draft.confirm(), Err(Error::Incomplete));
    assert_eq!(
        draft.place(NodeId(4), NodeId(1), Right),
        Ok(Completion::Incomplete)
    );
    assert_eq!(
        draft.place(NodeId(4), NodeId(0), Left),
        Err(Error::NotInInventory)
    );
    assert_eq!(
        draft.place(NodeId(5), NodeId(1), Down),
        Err(Error::Occupied(NodeId(3)))
    );
    draft.switch();
    assert_eq!(draft.graph().nodes.len(), 1);
    draft.switch();
    assert_eq!(draft.inventory()[0].id, NodeId(5));
    assert_eq!(
        draft.place(NodeId(5), NodeId(4), Up),
        Ok(Completion::Complete)
    );
    let finished = draft.clone();
    draft.remove(NodeId(4)).unwrap();
    assert_eq!(draft.graph(), &support.graph);
    assert_eq!(draft.confirm(), Err(Error::Incomplete));
    let fused = finished.confirm().unwrap();
    assert_eq!(fused.graph, walk().build);
    assert_eq!(fused.body, support.body);
    assert!(!fused.triple_ready());
    assert_eq!(
        fused.donors,
        [donor.donors.clone(), support.donors.clone()].concat()
    );
    assert!(donor.triple_ready());
    let mut loaded: Unit = serde_json::from_str(&serde_json::to_string(&fused).unwrap()).unwrap();
    loaded.validate().unwrap();
    assert_eq!(loaded, fused);
    loaded.stack("hero-5").unwrap();
    assert_eq!(loaded.donor("hero-5").unwrap().copies, 4);
    assert_eq!(loaded.graph.nodes[5].amount, 3);
    assert_eq!(fused.graph.nodes[5].amount, 2);
    assert_eq!(old.nodes[2].amount, 1);
    assert!(!loaded.triple_ready());
    loaded.stack("hero-3").unwrap();
    assert!(!loaded.triple_ready());
    loaded.stack("hero-3").unwrap();
    assert!(loaded.triple_ready());
    assert_eq!(loaded.body, support.body);
}

#[test]
fn shield_counter_reader_distinguishes_owner_from_remaining_branches() {
    let w = walk();
    let owner = describe(&w.build).unwrap();
    assert_eq!(
        owner,
        "When this unit survives and another ally loses HP, even on a lethal hit
  → Shield · give the hurt ally 2 Shield
    on application
      ↑ Thorns · give the shield bearer Thorns 1 (return damage on HP loss)
    on each absorption
      → Expose · double damage on the next 1 hit(s) against the attacker for this source
        on application
          ↑ Missile · hit the exposed unit for 2
      ↓ Heal · restore 1 HP to the shield bearer"
    );
    let applications = &w.beats[2].statuses;
    let shield = describe_status(&w.build, &applications[0]).unwrap();
    assert!(shield.starts_with("Shield 1\n  on each absorption"));
    assert!(
        shield.contains("↓ Heal") && shield.contains("→ Expose") && shield.contains("↑ Missile")
    );
    assert!(!shield.contains("Thorns"));
    assert_eq!(
        describe_status(&w.build, &applications[1]).unwrap(),
        "Thorns 1"
    );
    assert_eq!(
        describe_status(&w.build, &applications[2]).unwrap(),
        "Expose 1"
    );
    let mut wrong = applications[0].clone();
    wrong.remaining = vec![NodeId(5)];
    assert_eq!(describe_status(&w.build, &wrong), Err(Error::InvalidStatus));
    wrong.remaining.clear();
    wrong.source = SourceId(9);
    assert_eq!(describe_status(&w.build, &wrong), Err(Error::InvalidStatus));
}

#[test]
fn next_fusion_banks_one_triple_and_discards_the_unused_trigger() {
    let (mut support, mut donor) = prepared();
    for _ in 0..2 {
        support.stack("hero-3").unwrap();
    }
    donor.stack("hero-5").unwrap();
    let mut draft = Fusion::new(&support, &donor).unwrap();
    draft.place(NodeId(4), NodeId(1), Right).unwrap();
    draft.place(NodeId(5), NodeId(4), Up).unwrap();
    let first = draft.confirm().unwrap();
    let mut loaded: Unit = serde_json::from_str(&serde_json::to_string(&first).unwrap()).unwrap();
    loaded.stack("hero-4").unwrap();
    assert!(loaded.triple_ready());
    let reviver = partner("falls D0revive", 1);
    let mut next = Fusion::new(&loaded, &reviver).unwrap();
    assert_eq!(next.graph().nodes[0].key, "wound");
    assert_eq!(next.completion(), Completion::Impossible);
    assert_eq!(next.confirm(), Err(Error::Impossible));
    next.clear();
    assert_eq!(next.completion(), Completion::Impossible);
    next.switch();
    assert_eq!(next.graph().nodes[0].key, "falls");
    for (node, parent, dir) in [
        (1, 11, Left),
        (4, 10, Right),
        (5, 4, Up),
        (3, 1, Down),
        (2, 1, Up),
    ] {
        next.place(NodeId(node), NodeId(parent), dir).unwrap();
    }
    let second = next.confirm().unwrap();
    second.validate().unwrap();
    assert_eq!(second.body, reviver.body);
    assert_eq!(second.graph.owner, reviver.graph.owner);
    assert!(
        !second
            .graph
            .nodes
            .iter()
            .any(|n| matches!(n.key.as_str(), "strike" | "wound"))
    );
    assert!(!second.triple_ready());
    assert_eq!(second.donors.len(), 6);
    for donor in &loaded.donors {
        assert_eq!(second.donor(&donor.hero), Some(donor));
        let level = |unit: &Unit| {
            unit.graph
                .nodes
                .iter()
                .find(|n| n.id == donor.node)
                .unwrap()
                .amount
        };
        assert_eq!(level(&second), level(&loaded));
    }
}

#[test]
fn dead_end_preview_does_not_spend_or_change_the_draft() {
    let a = unit(graph("strike R0plague D1revive"), &[3, 3]);
    let b = partner("hurt R0shot", 1);
    let mut f = Fusion::new(&a, &b).unwrap();
    f.clear();
    assert_eq!(f.completion(), Completion::Incomplete);
    let empty = f.graph().clone();
    assert_eq!(
        f.preview(NodeId(11), NodeId(0), Right),
        Ok(Completion::Impossible)
    );
    assert_eq!(f.graph(), &empty);
    assert_eq!(f.inventory().len(), 3);
    assert_eq!(
        f.place(NodeId(11), NodeId(0), Right),
        Ok(Completion::Impossible)
    );
    let stranded = f.graph().clone();
    assert_eq!(stranded.nodes[1].id, NodeId(11));
    assert_eq!(f.inventory().len(), 2);
    for (node, parent, error) in [
        (11, 0, Error::NotInInventory),
        (1, 0, Error::Occupied(NodeId(11))),
        (1, 11, Error::MissingOutput),
        (1, 99, Error::UnknownParent),
    ] {
        assert_eq!(f.place(NodeId(node), NodeId(parent), Right), Err(error));
        assert_eq!(f.graph(), &stranded);
        assert_eq!(f.inventory().len(), 2);
    }
    assert_eq!(f.confirm(), Err(Error::Impossible));
    assert!(a.triple_ready());
    f.switch();
    assert_eq!(f.graph(), &b.graph);
    f.switch();
    assert_eq!(f.graph(), &stranded);
    assert_eq!(f.completion(), Completion::Impossible);
    f.remove(NodeId(11)).unwrap();
    assert_eq!(f.graph(), &empty);
    assert_eq!(
        f.place(NodeId(2), NodeId(0), Right),
        Err(Error::WrongRecipient)
    );
    assert_eq!(f.graph(), &empty);
    assert_eq!(f.inventory().len(), 3);
    assert_eq!(f.remove(NodeId(0)), Err(Error::NotPlaced));
    assert_eq!(f.confirm(), Err(Error::Incomplete));
    assert!(a.triple_ready());
    // Supply the corpse before trying Revive. A missing target today is
    // different from a permanently unreachable inventory.
    f.place(NodeId(1), NodeId(0), Right).unwrap();
    f.place(NodeId(2), NodeId(1), Down).unwrap();
    f.place(NodeId(11), NodeId(1), Up).unwrap();
    assert!(!f.confirm().unwrap().triple_ready());
}

#[test]
fn invalid_membership_overlaps_and_overflow_are_atomic() {
    let (mut a, mut b) = prepared();
    b.stack("hero-5").unwrap();
    let mut bad = a.clone();
    bad.donors[0].node = bad.donors[1].node;
    assert_eq!(bad.validate(), Err(Error::InvalidDonor));
    bad = a.clone();
    bad.donors[1].copies = 1;
    assert_eq!(bad.validate(), Err(Error::MissingTriple));
    bad = a.clone();
    bad.body.hero = b.body.hero.clone();
    assert_eq!(bad.validate(), Err(Error::InvalidDonor));
    bad = a.clone();
    bad.donors[1].hero = b.body.hero.clone();
    assert_eq!(Fusion::new(&bad, &b).unwrap_err(), Error::InvalidDonor);
    bad = a.clone();
    bad.graph.nodes[3].key = "shot".into();
    assert_eq!(Fusion::new(&bad, &b).unwrap_err(), Error::DuplicateAbility);
    bad = a.clone();
    bad.graph.owner = b.graph.owner;
    assert_eq!(Fusion::new(&bad, &b).unwrap_err(), Error::DuplicateId);
    a.graph.nodes[1].amount = u16::MAX;
    let before = a.clone();
    assert_eq!(a.stack("hero-1"), Err(Error::Overflow));
    assert_eq!(a.stack("hero-4"), Err(Error::InvalidDonor));
    assert_eq!(a, before);
}

#[test]
fn reader_explains_survival_and_heal_only_recovery() {
    assert!(
        describe(&graph("hurt U0heal"))
            .unwrap()
            .contains("loses HP and survives")
    );
    for case in ["wound L0shot", "blood R0feast"] {
        let text = describe(&graph(case)).unwrap();
        assert!(text.contains("this unit survives"));
        assert!(text.contains("even on a lethal hit"));
    }
    let text = describe(&graph("recovery R0thorn")).unwrap();
    assert!(text.contains("Heal restores HP to another ally"));
    assert!(text.contains("Feast does not trigger Recovery"));
}

#[test]
fn impossible_strike_recovers_on_the_rescuer_after_switching() {
    let a = unit(graph("strike U0bone"), &[3]);
    let b = partner("death D0revive", 1);
    let mut draft = Fusion::new(&a, &b).unwrap();
    // Self-sacrifice on Up blocks the corpse below Bone Cannon.
    assert_eq!(draft.confirm(), Err(Error::Impossible));
    draft.clear();
    assert_eq!(draft.completion(), Completion::Impossible);
    draft.switch();
    // The rescuer on Revive's Left is a friendly recipient.
    assert_eq!(draft.completion(), Completion::Incomplete);
    draft.place(NodeId(1), NodeId(11), Left).unwrap();
    assert!(!draft.confirm().unwrap().triple_ready());
    assert!(a.triple_ready());
    assert_eq!(a.graph, graph("strike U0bone"));
}

#[test]
fn equal_triggers_still_keep_distinct_bodies_and_donor_levels() {
    let a = unit(graph("hurt U0heal"), &[3]);
    let mut b = partner("hurt R0shot", 3);
    b.graph.nodes[1].amount = 7;
    let mut draft = Fusion::new(&a, &b).unwrap();
    draft.switch();
    draft.clear();
    draft.place(NodeId(1), NodeId(10), Right).unwrap();
    draft.place(NodeId(11), NodeId(10), Up).unwrap();
    let result = draft.confirm().unwrap();
    assert_eq!(result.body, b.body);
    assert_eq!(result.graph.nodes[0], b.graph.nodes[0]);
    assert_eq!(result.graph.nodes[2].amount, 7);
    assert!(result.triple_ready());
    assert_eq!(result.donor("hero-1"), a.donor("hero-1"));
}

#[test]
fn reader_limits_feast_to_hp_left_after_strikes() {
    let mut g = graph("falls R0feast R1shield");
    g.nodes[1].amount = 2;
    let text = describe(&g).unwrap();
    assert!(text.contains("up to 2 HP left after strikes"));
    assert!(text.contains("when HP is stolen"));
}

#[test]
fn describe_scaled_swap() {
    let mut g = graph("strike R0swap");
    for amount in 1..=3 {
        g.nodes[1].amount = amount;
        assert!(describe(&g).unwrap().ends_with(&format!(
            "→ Swap · move the opponent just struck one slot per swap, up to {amount} in total, stopping at the edge"
        )));
    }
}

#[test]
fn describe_scaled_betray() {
    let mut g = graph("strike R0betray");
    for amount in 1..=3 {
        g.nodes[1].amount = amount;
        assert!(describe(&g).unwrap().ends_with(&format!(
            "→ Betray · force the opponent just struck to hit each adjacent ally once for {amount}× the forced attacker’s power"
        )));
    }
}

#[test]
fn describe_scaled_remaining_branches() {
    let mut g = graph("wound R0shield R1swap D1betray");
    let shield = Status {
        id: crate::constellation::StatusId(11),
        source: g.owner,
        bearer: SourceId(2),
        root: NodeId(1),
        charges: 1,
        remaining: vec![NodeId(2), NodeId(3)],
    };
    for distance in 1..=3 {
        let multiplier = 4 - distance;
        g.nodes[2].amount = distance;
        g.nodes[3].amount = multiplier;
        let text = describe_status(&g, &shield).unwrap();
        assert_eq!(text, format!("Shield 1
  on each absorption
    → Swap · move the attacker one slot per swap, up to {distance} in total, stopping at the edge
    ↓ Betray · force the shield bearer to hit each adjacent ally once for {multiplier}× the forced attacker’s power"));
    }
}
