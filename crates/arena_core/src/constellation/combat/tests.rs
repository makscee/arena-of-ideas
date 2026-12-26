use super::*;

// Library 04 notation, with optional :amount. Each run starts from fresh
// graphs, no stored battle or UI state.
fn unit(id: u32, power: u16, hp: u16, spec: &str) -> Fighter {
    let nodes = spec
        .split_whitespace()
        .enumerate()
        .map(|(i, token)| {
            let (word, amount) = token
                .split_once(':')
                .map_or((token, 1), |(k, x)| (k, x.parse().unwrap()));
            let (key, parent) = if i == 0 {
                (word, None)
            } else {
                let d = match &word[..1] {
                    "U" => Up,
                    "R" => Right,
                    "D" => Down,
                    "L" => Left,
                    _ => panic!(),
                };
                let end = word[1..].find(|c: char| !c.is_ascii_digit()).unwrap() + 1;
                (
                    &word[end..],
                    Some((NodeId(word[1..end].parse().unwrap()), d)),
                )
            };
            Node {
                id: NodeId(i as u32),
                key: key.into(),
                parent,
                amount,
            }
        })
        .collect();
    Fighter {
        graph: Graph {
            owner: Id(id),
            nodes,
        },
        power,
        hp,
    }
}

fn battle(teams: [Vec<Fighter>; 2]) -> Battle {
    Battle {
        id: ReplayId(17702),
        seed: 177,
        teams,
    }
}

fn both(teams: [Vec<Fighter>; 2], run: impl Fn(&mut Arena)) {
    let mut previous = None;
    for reverse in [false, true] {
        let mut input = battle(teams.clone());
        if reverse {
            input.teams.swap(0, 1);
        }
        let mut a = Arena::new(input).unwrap();
        a.turn = 1;
        run(&mut a);
        let mut r = a.report;
        assert_eq!(r.frames.len(), r.replay.beats.len());
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Report>(&json).unwrap(), r);
        for e in events(&r) {
            assert!(
                e.cause
                    .is_none_or(|cause| cause < e.id && r.details.contains_key(&cause))
            );
            assert!(r.details.contains_key(&e.id));
        }
        if reverse {
            for frame in &mut r.frames {
                frame.lines.swap(0, 1);
            }
        }
        if let Some(first) = previous {
            assert_eq!(first, r);
        }
        previous = Some(r);
    }
}

fn events(r: &Report) -> impl Iterator<Item = &Event> {
    r.replay.beats.iter().flat_map(|b| b.waves.iter().flatten())
}

fn strike(a: &mut Arena) {
    a.strike().unwrap();
    a.turn += 1;
}

fn cast(owner: u32, node: u32, target: u32) -> Work {
    Work {
        link: Link {
            node: Some(NodeId(node)),
            ..Link::new(Id(owner))
        },
        target: Id(target),
        action: Action::Cast,
    }
}

fn hit(source: u32, target: u32, n: u16) -> Work {
    Work {
        link: Link::new(Id(source)),
        target: Id(target),
        action: Action::Hit(Kind::Hit, Some(Id(source)), n),
    }
}

#[test]
fn shield_counter() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../game/fixtures/constellation/shield-counter.json"
    ))
    .unwrap();
    let graph: Graph = serde_json::from_value(fixture["build"].clone()).unwrap();
    let expected: Vec<Beat> = serde_json::from_value(fixture["beats"].clone()).unwrap();
    both(
        [
            vec![
                unit(2, 0, 3, "falls"),
                Fighter {
                    graph,
                    power: 0,
                    hp: 1,
                },
            ],
            vec![unit(3, 1, 6, "falls")],
        ],
        |a| {
            strike(a);
            strike(a);
            let beats = &a.report.replay.beats;
            for (i, &j) in [0, 2, 4, 5].iter().enumerate() {
                assert_eq!(beats[j].hp, expected[i].hp);
                let mut statuses = expected[i].statuses.to_vec();
                for s in &mut statuses {
                    s.id.0 -= 10;
                }
                assert_eq!(beats[j].statuses.to_vec(), statuses);
            }
            let spells: Vec<_> = events(&a.report)
                .filter(|e| e.source == Id(1) && e.node.is_some() && e.node != Some(NodeId(0)))
                .collect();
            assert_eq!(
                spells.iter().map(|e| e.node.unwrap().0).collect::<Vec<_>>(),
                [1, 2, 3, 4, 5]
            );
            let block = beats[3].waves[0]
                .iter()
                .find(|e| e.target == Id(2))
                .unwrap();
            assert_eq!(
                block.consumed,
                [Consumption {
                    status: StatusId(1),
                    charges: 1,
                    absorbed: 1
                }]
            );
            assert_eq!(spells[2].cause, Some(block.id));
            assert_eq!(spells[3].cause, Some(block.id));
            assert_eq!(spells[4].cause, Some(spells[3].id));
            assert_eq!(spells[4].consumed[0].status, StatusId(3));
            assert_eq!(spells[4].hp_delta, -4);
        },
    );
}

#[test]
fn shield_applications() {
    for repeat in [false, true] {
        for amount in [1, 2, 3] {
            both(
                [
                    vec![
                        unit(1, 0, 8, "falls"),
                        unit(2, 0, 5, "wound R0shield D1heal"),
                        unit(3, 0, 5, "wound R0shield R1shot"),
                        unit(4, 0, 3, "shatter L0shot"),
                    ],
                    vec![unit(5, 1, 10, "falls")],
                ],
                |a| {
                    a.field.bodies.get_mut(&Id(1)).unwrap().hp = 4;
                    a.drain(
                        "grant",
                        vec![cast(2, 1, 1), cast(if repeat { 2 } else { 3 }, 1, 1)],
                    )
                    .unwrap();
                    a.drain("block", vec![hit(5, 1, amount)]).unwrap();
                    let block = &a.report.replay.beats[1].waves[0][0];
                    assert_eq!(block.consumed.len(), amount.min(2) as usize);
                    for (i, c) in block.consumed.iter().enumerate() {
                        assert_eq!((c.status, c.absorbed), (StatusId(i as u32 + 1), 1));
                    }
                    let fired: Vec<_> = events(&a.report)
                        .filter(|e| e.cause == Some(block.id) && e.node == Some(NodeId(2)))
                        .map(|e| (e.source, a.report.details[&e.id].application))
                        .collect();
                    assert_eq!(fired[0], (Id(2), Some(StatusId(1))));
                    assert_eq!(fired.len(), amount.min(2) as usize);
                    if amount > 1 {
                        assert_eq!(
                            fired[1],
                            (Id(if repeat { 2 } else { 3 }), Some(StatusId(2)))
                        );
                    }
                    assert_eq!(
                        events(&a.report)
                            .filter(|e| e.source == Id(4) && e.node == Some(NodeId(1)))
                            .count(),
                        usize::from(amount > 1)
                    );
                },
            );
        }
    }
}

#[test]
fn grant_once_block_twice() {
    for hits in [vec![1, 1], vec![2]] {
        both(
            [
                vec![
                    unit(1, 0, 5, "falls"),
                    unit(2, 0, 5, "wound R0shield:2 U1thorn R1shot D1heal"),
                ],
                vec![unit(3, 1, 10, "falls")],
            ],
            |a| {
                a.field.bodies.get_mut(&Id(1)).unwrap().hp = 2;
                a.drain("grant", vec![cast(2, 1, 1)]).unwrap();
                for &n in &hits {
                    a.drain("hit", vec![hit(3, 1, n)]).unwrap();
                }
                let count = |node| {
                    events(&a.report)
                        .filter(|e| e.node == Some(NodeId(node)))
                        .count()
                };
                assert_eq!((count(2), count(3), count(4)), (1, hits.len(), hits.len()));
                assert_eq!(a.field.marks.len(), 1);
                assert_eq!(a.field.marks[0].view.root, NodeId(2));
            },
        );
    }
}

#[test]
fn ordered_missiles() {
    for reverse in [false, true] {
        let mut line = vec![
            unit(1, 0, 8, "falls"),
            unit(3, 0, 5, "wound L0shot"),
            unit(2, 0, 5, "wound L0shot:3"),
            unit(4, 0, 5, "strike R0expose"),
        ];
        if reverse {
            line.swap(1, 2);
        }
        both([line, vec![unit(5, 1, 10, "falls")]], |a| {
            a.drain("grant", vec![cast(4, 1, 5)]).unwrap();
            strike(a);
            let wave = &a.report.replay.beats[2].waves[0];
            let hits: Vec<_> = wave.iter().filter(|e| e.hp_delta < 0).collect();
            assert_eq!(hits.len(), 2);
            assert_eq!(
                [hits[0].hp_delta, hits[1].hp_delta],
                if reverse { [-6, -1] } else { [-2, -3] }
            );
            assert_eq!(
                hits[0].consumed,
                [Consumption {
                    status: StatusId(1),
                    charges: 1,
                    absorbed: 0
                }]
            );
            assert!(hits[1].consumed.is_empty());
            assert_eq!(a.field.bodies[&Id(5)].hp, if reverse { 3 } else { 5 });
        });
    }
}

#[test]
fn expose_sources() {
    both(
        [
            vec![
                unit(1, 0, 1, "strike R0expose"),
                unit(2, 0, 1, "strike R0expose"),
            ],
            vec![unit(3, 0, 20, "falls")],
        ],
        |a| {
            a.drain("grant", vec![cast(1, 1, 3), cast(1, 1, 3), cast(2, 1, 3)])
                .unwrap();
            a.drain("hits", vec![hit(1, 3, 2); 3]).unwrap();
            let hits = &a.report.replay.beats[1].waves[0];
            assert_eq!(
                hits.iter().map(|e| e.hp_delta).collect::<Vec<_>>(),
                [-8, -4, -2]
            );
            assert_eq!(hits[0].consumed[1].status, StatusId(3));
            assert_eq!(hits[1].consumed[0].status, StatusId(2));
        },
    );
}

#[test]
fn silence_stops_root_but_not_status() {
    both(
        [
            vec![
                unit(1, 1, 10, "strike U0heal R0shot"),
                unit(2, 0, 1, "join R0shield R1shot"),
            ],
            vec![
                unit(3, 1, 20, "falls R0silence D1shot"),
                unit(4, 0, 1, "strike R0curse:2 D1shot"),
            ],
        ],
        |a| {
            a.drain("setup", vec![cast(2, 1, 1), cast(3, 1, 1), cast(4, 1, 1)])
                .unwrap();
            let silence = a
                .field
                .marks
                .iter()
                .find(|m| m.view.source == Id(3))
                .unwrap()
                .view
                .id;
            strike(a);
            let prevention = events(&a.report)
                .find(|e| a.report.details[&e.id].kind == Kind::Prevent)
                .unwrap();
            assert_eq!(prevention.consumed[0].status, silence);
            assert!(
                !events(&a.report)
                    .any(|e| e.source == Id(1) && e.node.is_some() && e.node != Some(NodeId(0)))
            );
            assert_eq!(a.field.bodies[&Id(3)].hp, 18);
            assert_eq!(a.field.bodies[&Id(1)].hp, 9);
            assert_eq!(a.field.marks[0].view.id, StatusId(3));
            strike(a);
            let success = events(&a.report)
                .find(|e| e.source == Id(1) && a.report.details[&e.id].kind == Kind::Activate)
                .unwrap();
            assert_eq!(success.consumed[0].status, StatusId(3));
            assert_eq!(
                events(&a.report)
                    .filter(|e| e.cause == Some(success.id) && e.source == Id(1))
                    .count(),
                2
            );
            assert!(
                events(&a.report)
                    .any(|e| e.source == Id(4) && e.node == Some(NodeId(2)) && e.hp_delta == -1)
            );
        },
    );
}

#[test]
fn simultaneous_heal_and_damage() {
    both(
        [
            vec![unit(1, 1, 4, "hurt U0heal:3")],
            vec![unit(2, 1, 4, "hurt R0shot:2")],
        ],
        |a| {
            a.field.bodies.get_mut(&Id(1)).unwrap().hp = 1;
            a.drain("reaction", vec![cast(2, 1, 1), cast(1, 1, 1)])
                .unwrap();
            assert_eq!(a.field.bodies[&Id(1)].hp, 4);
            assert_eq!(a.report.replay.beats[0].hp[0], (Id(1), 2));
        },
    );
}

#[test]
fn thorns_repeat_protection_is_path_local() {
    both(
        [
            vec![unit(1, 1, 10, "falls U0thorn")],
            vec![unit(2, 1, 10, "falls U0thorn")],
        ],
        |a| {
            a.drain("grant", vec![cast(1, 1, 1), cast(2, 1, 2)])
                .unwrap();
            a.drain("hit", vec![hit(2, 1, 1), hit(2, 1, 1)]).unwrap();
            let hits: Vec<_> = events(&a.report)
                .filter(|e| e.hp_delta < 0)
                .map(|e| e.source)
                .collect();
            assert_eq!(hits, [Id(2), Id(2), Id(1), Id(1), Id(2), Id(2)]);
        },
    );
}

#[test]
fn expose_before_shield() {
    both(
        [
            vec![unit(1, 0, 3, "strike U0shield")],
            vec![unit(2, 1, 3, "strike R0expose")],
        ],
        |a| {
            a.drain("grant", vec![cast(1, 1, 1), cast(2, 1, 1)])
                .unwrap();
            a.drain("impact", vec![hit(2, 1, 1)]).unwrap();
            let e = &a.report.replay.beats[1].waves[0][0];
            assert_eq!(e.hp_delta, -1);
            assert!(a.field.marks.is_empty());
            assert_eq!(
                e.consumed,
                [
                    Consumption {
                        status: StatusId(2),
                        charges: 1,
                        absorbed: 0
                    },
                    Consumption {
                        status: StatusId(1),
                        charges: 1,
                        absorbed: 1
                    }
                ]
            );
        },
    );
}

#[test]
fn recovery_only_on_heal() {
    for heal in [true, false] {
        both(
            [
                vec![
                    unit(1, 0, 3, "falls R0feast"),
                    unit(2, 0, 1, "recovery R0shield"),
                    unit(3, 0, 1, "wound R0heal"),
                ],
                vec![unit(4, 0, 5, "falls")],
            ],
            |a| {
                a.field.bodies.get_mut(&Id(1)).unwrap().hp = 2;
                if heal {
                    a.drain("heal", vec![cast(3, 1, 1)]).unwrap();
                } else {
                    a.drain("mark", vec![cast(1, 1, 4)]).unwrap();
                    strike(a);
                }
                assert_eq!(a.field.bodies[&Id(1)].hp, 3);
                assert_eq!(a.field.marks.iter().any(|m| m.view.source == Id(2)), heal);
                assert_eq!(a.field.bodies[&Id(4)].hp, if heal { 5 } else { 4 });
            },
        );
    }
}

#[test]
fn lethal_observers_and_killer() {
    both(
        [
            vec![
                unit(1, 0, 3, "death R0shot"),
                unit(2, 0, 4, "wound R0shield L0shot"),
                unit(3, 0, 4, "falls U0shield"),
            ],
            vec![
                unit(4, 0, 6, "strike R0shot"),
                unit(5, 0, 6, "strike R0shot:2"),
                unit(6, 0, 4, "blood U0shield"),
            ],
        ],
        |a| {
            a.drain("impact", vec![cast(5, 1, 1), cast(4, 1, 1)])
                .unwrap();
            let death = events(&a.report)
                .find(|e| a.report.details[&e.id].kind == Kind::Death)
                .unwrap();
            let detail = &a.report.details[&death.id];
            assert_eq!(detail.actor, Some(Id(5)));
            assert_eq!(detail.contributors, [EventId(1), EventId(2)]);
            assert_eq!(death.cause, Some(EventId(2)));
            let reactions = &a.report.replay.beats[1].waves[0];
            assert!(
                reactions
                    .iter()
                    .any(|e| e.source == Id(1) && e.target == Id(5) && e.hp_delta == -1)
            );
            for id in [2, 3, 6] {
                assert!(
                    reactions
                        .iter()
                        .any(|e| e.source == Id(id) && e.node == Some(NodeId(0)))
                );
            }
            assert!(
                !events(&a.report)
                    .any(|e| e.target == Id(1) && a.report.details[&e.id].kind == Kind::Grant)
            );
        },
    );
    both(
        [
            vec![unit(1, 1, 1, "hurt R0shot")],
            vec![unit(2, 1, 5, "falls")],
        ],
        |a| {
            strike(a);
            assert!(!events(&a.report).any(|e| e.node.is_some()));
        },
    );
}

#[test]
fn trade_and_shared_paths() {
    both(
        [
            vec![
                unit(1, 1, 1, "strike U0heal"),
                unit(2, 0, 4, "falls U0shield"),
            ],
            vec![
                unit(3, 1, 1, "strike U0heal"),
                unit(4, 0, 4, "falls U0shield"),
            ],
        ],
        |a| {
            strike(a);
            let first = &a.report.replay.beats[0].waves[0];
            assert_eq!(
                first
                    .iter()
                    .map(|e| a.report.details[&e.id].kind)
                    .collect::<Vec<_>>(),
                [Kind::Strike, Kind::Strike, Kind::Death, Kind::Death]
            );
            assert!(
                !events(&a.report).any(|e| e.node.is_some() && [Id(1), Id(3)].contains(&e.source))
            );
            assert_eq!(a.field.marks.len(), 2);
        },
    );
    both(
        [
            vec![
                unit(1, 1, 3, "falls"),
                unit(2, 0, 5, "falls U0shield"),
                unit(3, 0, 5, "falls U0shield"),
            ],
            vec![unit(4, 0, 6, "falls")],
        ],
        |a| {
            let mut x = hit(4, 1, 1);
            x.link.path.insert(Id(2));
            let mut y = hit(4, 1, 2);
            y.link.path.insert(Id(3));
            a.drain("shared", vec![x, y]).unwrap();
            assert!(a.field.marks.is_empty());
        },
    );
}

#[test]
fn gap_then_swap() {
    both(
        [
            vec![
                unit(1, 0, 1, "falls"),
                unit(2, 0, 3, "move U0swap"),
                unit(3, 0, 3, "move R0shield"),
            ],
            vec![unit(4, 1, 6, "falls")],
        ],
        |a| {
            strike(a);
            let side = a.field.side(Id(1));
            assert_eq!(a.field.lines[side], [Id(3), Id(2)]);
            let activations: Vec<_> = events(&a.report)
                .filter(|e| a.report.details[&e.id].kind == Kind::Activate)
                .map(|e| e.source)
                .collect();
            assert_eq!(activations, [Id(2), Id(3)]);
            assert_eq!(a.field.marks[0].view.bearer, Id(2));
            a.drain("independent", vec![cast(2, 1, 2)]).unwrap();
            assert_eq!(
                events(&a.report)
                    .filter(|e| a.report.details[&e.id].kind == Kind::Activate)
                    .count(),
                4
            );
        },
    );
}

#[test]
fn lethal_and_absorbed_contact() {
    for protected in [false, true] {
        both(
            [
                vec![unit(1, 0, 6, "strike R0shot:4 U1plague R2shot D2revive")],
                vec![unit(2, 0, 2, "falls U0shield:5"), unit(3, 1, 8, "falls")],
            ],
            |a| {
                if protected {
                    a.drain("shield", vec![cast(2, 1, 2)]).unwrap();
                }
                a.drain("impact", vec![cast(1, 1, 2)]).unwrap();
                let impact = events(&a.report)
                    .find(|e| e.node == Some(NodeId(1)) && e.source == Id(1))
                    .unwrap();
                let infection = events(&a.report)
                    .find(|e| e.node == Some(NodeId(2)))
                    .unwrap();
                assert_eq!(infection.cause, Some(impact.id));
                if protected {
                    assert_eq!(impact.hp_delta, 0);
                    assert_eq!(a.field.marks[0].view.charges, 1);
                    assert_eq!(a.field.marks[1].view.bearer, Id(2));
                    assert!(a.ticks().is_empty());
                    a.turn += 1;
                    a.drain("tick", a.ticks()).unwrap();
                    assert_eq!(a.field.bodies[&Id(2)].hp, 2);
                } else {
                    let raised = events(&a.report)
                        .find(|e| a.report.details[&e.id].kind == Kind::Skeleton)
                        .unwrap()
                        .target;
                    assert_eq!(a.field.lines[a.field.side(Id(1))][0], raised);
                    assert_eq!(a.field.bodies[&raised].hp, 4);
                    assert_eq!(a.field.marks[0].view.remaining, [NodeId(3), NodeId(4)]);
                    strike(a);
                    assert_eq!(a.field.bodies[&Id(3)].hp, 6);
                    a.drain("kill", vec![hit(3, raised.0, 4)]).unwrap();
                    assert_eq!(a.field.bodies[&raised].hp, 1);
                    assert!(!a.field.alive(Id(2)));
                }
            },
        );
    }
}

#[test]
fn sacrifice_and_return() {
    both(
        [
            vec![
                unit(1, 0, 5, "join R0bone D1revive:2 L2shield R1shot"),
                unit(2, 0, 3, "falls"),
            ],
            vec![
                unit(3, 1, 5, "falls"),
                unit(4, 1, 5, "falls"),
                unit(5, 1, 5, "falls"),
            ],
        ],
        |a| {
            a.drain("bone", vec![cast(1, 1, 2)]).unwrap();
            assert_eq!(a.field.bodies[&Id(2)].hp, 2);
            assert_eq!(a.field.marks[0].view.bearer, Id(1));
            for id in 3..=5 {
                assert_eq!(a.field.bodies[&Id(id)].hp, 3);
            }
            a.drain("bone", vec![cast(1, 1, 2)]).unwrap();
            assert!(!a.field.alive(Id(2)));
            assert_eq!(
                events(&a.report)
                    .filter(|e| a.report.details[&e.id].kind == Kind::Revive)
                    .count(),
                1
            );
        },
    );
}

#[test]
fn treant_arrival_and_death() {
    both(
        [
            vec![
                unit(1, 1, 1, "death D0summon:2 R1shot D1revive"),
                unit(2, 0, 3, "join R0shield"),
            ],
            vec![unit(3, 1, 6, "arrive R0bomb")],
        ],
        |a| {
            strike(a);
            let side = a.field.side(Id(1));
            assert_eq!(a.field.lines[side], [Id(4), Id(2)]);
            assert_eq!(a.field.bodies[&Id(4)].hp, 2);
            assert!(a.field.marks.iter().all(|m| m.view.bearer == Id(4)));
            assert_eq!(a.field.marks.len(), 3);
            a.drain("impact", vec![hit(3, 4, 3)]).unwrap();
            assert_eq!(a.field.bodies[&Id(4)].hp, 1);
            assert_eq!(a.field.bodies[&Id(2)].hp, 2);
            assert_eq!(a.field.bodies[&Id(3)].hp, 4);
            assert_eq!(
                events(&a.report)
                    .filter(|e| a.report.details[&e.id].kind == Kind::Treant)
                    .count(),
                1
            );
        },
    );
}

#[test]
fn betray_contacts_both_neighbors() {
    both(
        [
            vec![unit(1, 0, 3, "strike R0betray R1plague")],
            vec![
                unit(2, 0, 5, "falls"),
                unit(3, 2, 5, "falls"),
                unit(4, 0, 5, "falls"),
            ],
        ],
        |a| {
            a.drain("betray", vec![cast(1, 1, 3)]).unwrap();
            let hits: Vec<_> = events(&a.report)
                .filter(|e| e.hp_delta < 0)
                .map(|e| (e.target, a.report.details[&e.id].actor, e.hp_delta))
                .collect();
            assert_eq!(hits, [(Id(2), Some(Id(3)), -2), (Id(4), Some(Id(3)), -2)]);
            assert_eq!(a.field.marks.len(), 2);
        },
    );
}

#[test]
fn full_battles_and_replay() {
    let study: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../game/fixtures/constellation/study.json"
    ))
    .unwrap();
    for spec in ["examples", "pairs", "scale"]
        .into_iter()
        .flat_map(|key| study[key].as_array().unwrap())
    {
        let s = spec.as_str().unwrap();
        let mut b = battle([
            vec![unit(1, 1, 4, s), unit(2, 1, 3, "falls R0shot")],
            vec![
                unit(3, 1, 5, "hurt U0thorn"),
                unit(4, 2, 4, "death D0summon"),
            ],
        ]);
        let r = simulate(b.clone()).unwrap_or_else(|e| panic!("{s}: {e:?}"));
        assert_eq!(simulate(b.clone()).unwrap(), r, "{s}");
        b.teams.swap(0, 1);
        let mut mirror = simulate(b).unwrap();
        mirror.winner = mirror.winner.map(|side| 1 - side);
        for f in &mut mirror.frames {
            f.lines.swap(0, 1);
        }
        assert_eq!(mirror, r, "{s}");
    }
    let draw = simulate(battle([
        vec![unit(1, 0, 2, "falls")],
        vec![unit(2, 0, 2, "falls")],
    ]))
    .unwrap();
    assert_eq!(draw.winner, None);
    assert_eq!(draw.frames.last().unwrap().turn, 22);
    assert!(
        events(&draw)
            .filter(|e| draw.details[&e.id].kind == Kind::Fatigue)
            .all(|e| draw.details[&e.id].actor.is_none())
    );
}

#[test]
fn replacement_keeps_the_slot_and_does_not_move_reserves() {
    both(
        [
            vec![
                unit(1, 1, 1, "death D0summon:2"),
                unit(2, 0, 4, "move U0shield"),
            ],
            vec![unit(3, 1, 4, "falls")],
        ],
        |a| {
            strike(a);
            assert_eq!(a.field.lines[a.field.side(Id(1))], [Id(4), Id(2)]);
            assert!(!events(&a.report).any(|e| a.report.details[&e.id].kind == Kind::Displaced));
        },
    );
}

#[test]
fn delayed_branch_outlives_caster() {
    both(
        [
            vec![
                unit(1, 0, 1, "death R0expose D1shot:2"),
                unit(2, 1, 3, "falls"),
            ],
            vec![unit(3, 1, 6, "falls")],
        ],
        |a| {
            strike(a);
            assert!(!a.field.alive(Id(1)));
            let old = a.field.marks[0].view.id;
            strike(a);
            let shot = events(&a.report)
                .find(|e| e.node == Some(NodeId(2)))
                .unwrap();
            assert_eq!(shot.source, Id(1));
            assert_eq!(a.report.details[&shot.id].application, Some(old));
            assert_eq!(a.field.bodies[&Id(3)].hp, 2);
        },
    );
}

#[test]
fn no_second_death_from_curse_on_death_trigger() {
    both(
        [
            vec![unit(1, 0, 1, "death R0shot")],
            vec![unit(2, 1, 6, "falls R0curse")],
        ],
        |a| {
            a.drain("mark", vec![cast(2, 1, 1)]).unwrap();
            strike(a);
            assert_eq!(
                events(&a.report)
                    .filter(|e| a.report.details[&e.id].kind == Kind::Death)
                    .count(),
                1
            );
            assert_eq!(a.field.bodies[&Id(2)].hp, 5);
        },
    );
}

#[test]
fn bat_treant_bomb_seed_286() {
    let input = Battle {
        id: ReplayId(186),
        seed: 286,
        teams: [
            vec![
                unit(2, 2, 4, "strike R0plague"),
                unit(3, 2, 4, "strike R0silence"),
                unit(1, 3, 3, "falls R0feast:4 U0summon"),
            ],
            vec![
                unit(10, 3, 4, "shatter L0shot:3"),
                unit(11, 3, 4, "arrive R0bomb:4"),
                unit(12, 2, 4, "hurt R0expose"),
            ],
        ],
    };
    for remap in [false, true] {
        let mut b = input.clone();
        if remap {
            for (i, u) in b.teams.iter_mut().flatten().enumerate() {
                u.graph.owner = Id(100 - i as u32);
                for n in &mut u.graph.nodes {
                    let offset = 50 * i as u32 + 10;
                    n.id.0 += offset;
                    if let Some((parent, _)) = &mut n.parent {
                        parent.0 += offset;
                    }
                }
            }
        }
        let bat = b.teams[0][2].graph.owner;
        let r = complete_both(b);
        let turn5: Vec<_> = r
            .frames
            .iter()
            .zip(&r.replay.beats)
            .filter(|(f, _)| f.turn == 5)
            .flat_map(|(_, b)| b.waves.iter().flatten())
            .collect();
        let old: Vec<_> = events(&r)
            .take_while(|e| e.id != turn5[0].id)
            .filter(|e| r.details[&e.id].kind == Kind::Treant)
            .map(|e| e.target)
            .collect();
        assert_eq!(old.len(), 3);
        let death_targets: Vec<_> = turn5
            .iter()
            .filter(|e| r.details[&e.id].kind == Kind::Death)
            .map(|e| e.target)
            .collect();
        let mut answered = vec![];
        for e in &turn5 {
            if e.source == bat && r.details[&e.id].kind == Kind::Activate {
                let death = turn5.iter().find(|d| Some(d.id) == e.cause).unwrap();
                assert_eq!(r.details[&death.id].kind, Kind::Death);
                answered.push(death.target);
            }
        }
        assert_eq!(answered, old);
        let first_new = turn5
            .iter()
            .find(|e| r.details[&e.id].kind == Kind::Treant)
            .unwrap()
            .target;
        assert!(death_targets.contains(&first_new));
    }
}

fn complete_both(mut input: Battle) -> Report {
    let report = simulate(input.clone()).unwrap_or_else(|e| panic!("seed {}: {e:?}", input.seed));
    assert_eq!(simulate(input.clone()).unwrap(), report);
    input.teams.swap(0, 1);
    let mut mirror = simulate(input).unwrap();
    mirror.winner = mirror.winner.map(|side| 1 - side);
    for f in &mut mirror.frames {
        f.lines.swap(0, 1);
    }
    assert_eq!(mirror, report);
    report
}

// Independent inputs from the controlled Treant comparison. No roster or
// shop dependency. Each pair of helpers stands ahead of the same 2/4 body.
#[test]
fn treant_bomb_controls() {
    for (seed, helpers, enemies) in [
        (
            266,
            [
                unit(2, 2, 3, "falls D0revive"),
                unit(3, 2, 3, "wound R0heal"),
            ],
            [
                unit(10, 2, 4, "hurt R0expose"),
                unit(11, 2, 5, "hurt R0curse:2"),
                unit(12, 3, 4, "arrive R0bomb:4"),
            ],
        ),
        (
            276,
            [
                unit(2, 2, 4, "strike R0silence"),
                unit(3, 3, 2, "death R0bomb:3"),
            ],
            [
                unit(10, 3, 3, "falls R0curse:2"),
                unit(11, 2, 3, "wound R0heal"),
                unit(12, 3, 4, "arrive R0bomb:4"),
            ],
        ),
        (
            202,
            [
                unit(2, 2, 3, "hurt U0heal"),
                unit(3, 3, 4, "arrive L0betray:2"),
            ],
            [
                unit(10, 2, 3, "wound R0shield"),
                unit(11, 3, 2, "death R0bomb:3"),
                unit(12, 3, 4, "arrive R0bomb:4"),
            ],
        ),
        (
            212,
            [
                unit(2, 3, 4, "shatter L0shot:3"),
                unit(3, 2, 4, "strike R0swap"),
            ],
            [
                unit(10, 3, 4, "strike U0bone:2"),
                unit(11, 3, 3, "falls R0feast:2"),
                unit(12, 3, 4, "arrive R0bomb:4"),
            ],
        ),
        (
            286,
            [
                unit(2, 2, 4, "strike R0plague"),
                unit(3, 2, 4, "strike R0silence"),
            ],
            [
                unit(10, 3, 4, "shatter L0shot:3"),
                unit(11, 3, 4, "arrive R0bomb:4"),
                unit(12, 2, 4, "hurt R0expose"),
            ],
        ),
        (
            296,
            [
                unit(2, 3, 3, "falls R0feast:2"),
                unit(3, 1, 2, "wound L0plague"),
            ],
            [
                unit(10, 3, 4, "recovery R0thorn:3"),
                unit(11, 2, 3, "wound L0expose"),
                unit(12, 3, 4, "arrive R0bomb:4"),
            ],
        ),
    ] {
        for trigger in ["wound", "falls"] {
            if trigger == "falls" && !matches!(seed, 286 | 296) {
                continue;
            }
            let mut team = helpers.to_vec();
            team.push(unit(1, 2, 4, &format!("{trigger} U0summon")));
            let input = Battle {
                id: ReplayId(186),
                seed,
                teams: [team, enemies.to_vec()],
            };
            complete_both(input);
        }
    }
}

#[test]
fn later_strike_can_call_the_summoner_again() {
    both(
        [
            vec![unit(1, 1, 1, "falls"), unit(2, 2, 4, "falls U0summon")],
            vec![unit(3, 1, 5, "falls")],
        ],
        |a| {
            strike(a);
            let treant = a.field.lines[a.field.side(Id(2))][0];
            strike(a);
            let activations: Vec<_> = events(&a.report)
                .filter(|e| e.source == Id(2) && a.report.details[&e.id].kind == Kind::Activate)
                .map(|e| {
                    events(&a.report)
                        .find(|d| Some(d.id) == e.cause)
                        .unwrap()
                        .target
                })
                .collect();
            assert_eq!(activations, [Id(1), treant]);
        },
    );
}

#[test]
fn bomb_keeps_its_grant_path_when_another_branch_kills_the_bearer() {
    // Hurt fires a lethal self-hit while Bloodletting arms the same victim.
    // The blast lands, but cannot call its own Bloodletting again.
    both(
        [
            vec![unit(1, 1, 4, "blood R0bomb")],
            vec![unit(2, 1, 2, "hurt U0shot"), unit(3, 1, 3, "falls")],
        ],
        |a| {
            a.drain("impact", vec![hit(1, 2, 1)]).unwrap();
            assert_eq!(a.field.bodies[&Id(3)].hp, 2);
            let blast = events(&a.report)
                .find(|e| e.target == Id(3) && e.hp_delta < 0)
                .unwrap();
            assert_eq!(a.report.details[&blast.id].application, Some(StatusId(1)));
            assert!(!events(&a.report).any(|e| e.source == Id(1) && e.cause == Some(blast.id)));
        },
    );
}

#[test]
fn virus_treant_plague_seed_178() {
    complete_both(Battle {
        id: ReplayId(186),
        seed: 178,
        teams: [
            vec![
                unit(2, 2, 3, "wound L0expose"),
                unit(3, 2, 3, "falls D0revive"),
                unit(1, 1, 2, "wound R0summon:4 U1plague"),
            ],
            vec![
                unit(10, 2, 4, "strike R0plague"),
                unit(11, 2, 4, "strike R0betray"),
                unit(12, 2, 4, "strike U0summon"),
            ],
        ],
    });
}

#[test]
fn guardian_and_caster_treants() {
    for strength in [1, 2] {
        complete_both(Battle {
            id: ReplayId(186),
            seed: 180,
            teams: [
                vec![
                    unit(2, 2, 4, "strike R0swap"),
                    unit(3, 3, 4, "arrive R0bomb:4"),
                    unit(1, 2, 4, &format!("slain R0shield:4 D1summon:{strength}")),
                ],
                vec![
                    unit(10, 3, 2, "death R0bomb:3"),
                    unit(11, 2, 3, "wound R0heal"),
                    unit(12, 2, 4, "strike U0summon"),
                ],
            ],
        });
    }
    complete_both(Battle {
        id: ReplayId(186),
        seed: 296,
        teams: [
            vec![
                unit(2, 3, 3, "falls R0feast:2"),
                unit(3, 1, 2, "wound L0plague"),
                unit(1, 3, 2, "falls U0summon R1shot:4"),
            ],
            vec![
                unit(10, 3, 4, "recovery R0thorn:3"),
                unit(11, 2, 3, "wound L0expose"),
                unit(12, 3, 4, "arrive R0bomb:4"),
            ],
        ],
    });
}

#[test]
fn plague_paths_are_per_application() {
    both(
        [
            vec![
                unit(1, 1, 6, "falls"),
                unit(2, 1, 2, "wound R0summon:4 U1plague"),
                unit(3, 1, 4, "wound U0heal"),
            ],
            vec![unit(4, 1, 8, "strike R0plague")],
        ],
        |a| {
            // A wound calls Virus, who summons and infects Treant 5.
            a.drain("impact", vec![hit(4, 1, 1)]).unwrap();
            let treant = Id(5);
            a.drain("other", vec![cast(4, 1, 5)]).unwrap();
            assert!(a.ticks().is_empty());
            a.turn += 1;
            a.drain("plague", a.ticks()).unwrap();
            assert_eq!(a.field.bodies[&treant].hp, 2);
            let ticks: Vec<_> = events(&a.report)
                .filter(|e| a.report.details[&e.id].kind == Kind::Plague)
                .collect();
            assert_eq!(ticks.len(), 2);
            for tick in ticks {
                let grant = events(&a.report)
                    .find(|e| Some(e.id) == tick.cause)
                    .unwrap();
                assert_eq!(
                    a.report.details[&grant.id].granted,
                    [a.report.details[&tick.id].application.unwrap()]
                );
                let answers: Vec<_> = events(&a.report)
                    .filter(|e| {
                        e.cause == Some(tick.id) && a.report.details[&e.id].kind == Kind::Activate
                    })
                    .map(|e| e.source)
                    .collect();
                if tick.source == Id(2) {
                    assert_eq!(answers, [Id(3)]);
                } else {
                    assert_eq!(answers, [Id(2), Id(3)]);
                }
            }
        },
    );
}

#[test]
fn fresh_strike_and_fatigue_still_trigger_virus_on_its_treant() {
    for fatigue in [false, true] {
        both(
            [
                vec![
                    unit(1, 1, 6, "falls"),
                    unit(2, 1, 2, "wound R0summon:4 U1plague"),
                ],
                vec![unit(3, 1, 8, "falls")],
            ],
            |a| {
                a.drain("impact", vec![hit(3, 1, 1)]).unwrap();
                let treant = Id(4);
                a.turn = if fatigue { 21 } else { 2 };
                if fatigue {
                    a.drain(
                        "fatigue",
                        vec![Work {
                            link: Link::new(treant),
                            target: treant,
                            action: Action::Hit(Kind::Fatigue, None, 1),
                        }],
                    )
                    .unwrap();
                } else {
                    a.strike().unwrap();
                }
                assert_eq!(a.field.bodies[&treant].hp, 3);
                let fresh = events(&a.report)
                    .find(|e| e.target == treant && e.hp_delta < 0)
                    .unwrap();
                assert!(events(&a.report).any(|e| e.cause == Some(fresh.id)
                    && e.source == Id(2)
                    && a.report.details[&e.id].kind == Kind::Activate));
            },
        );
    }
}

// The six Planter cases use both front fighters and either Thorns donor.
// The last two use Rose with each possible triple (Spore or Rose).
fn planter_fusions() -> [Fighter; 3] {
    [
        unit(1, 2, 4, "strike R0summon:3 R1thorn"),
        unit(1, 1, 4, "hurt R0summon:3 R1thorn"),
        unit(1, 2, 4, "strike R0summon:3 R1thorn:3"),
    ]
}

#[test]
fn treant_thorns_seed_203() {
    for front in planter_fusions() {
        complete_both(Battle {
            id: ReplayId(186),
            seed: 203,
            teams: [
                vec![
                    front,
                    unit(2, 3, 3, "hurt R0expose"),
                    unit(3, 2, 3, "wound R0heal"),
                ],
                vec![
                    unit(10, 1, 5, "strike R0betray"),
                    unit(11, 1, 5, "strike R0silence"),
                    unit(12, 3, 1, "death D0summon:2"),
                ],
            ],
        });
    }
}

#[test]
fn treant_thorns_seed_185() {
    for front in planter_fusions().into_iter().chain([
        unit(1, 1, 4, "hurt R0summon:4 R1thorn"),
        unit(1, 1, 4, "hurt R0summon:2 R1thorn:3"),
    ]) {
        complete_both(Battle {
            id: ReplayId(186),
            seed: 185,
            teams: [
                vec![
                    front,
                    unit(2, 3, 3, "join R0bone:2"),
                    unit(3, 2, 3, "wound R0heal"),
                ],
                vec![
                    unit(10, 2, 4, "slain R0shield:2"),
                    unit(11, 2, 4, "strike R0plague"),
                    unit(12, 1, 2, "falls D0revive"),
                ],
            ],
        });
    }
}

#[test]
fn actual_attacker_pit_kills_its_own_treant() {
    both(
        [
            vec![
                unit(1, 3, 1, "death D0summon:2"),
                unit(2, 3, 3, "join R0bone:2"),
                unit(3, 3, 2, "falls R0shot:2"),
            ],
            vec![
                unit(10, 1, 6, "strike R0swap"),
                unit(11, 2, 4, "slain R0shield:2"),
                unit(12, 1, 4, "hurt U0thorn"),
            ],
        ],
        |a| {
            strike(a);
            let r = &a.report;
            let sacrifice = events(r)
                .find(|e| r.details[&e.id].kind == Kind::Sacrifice)
                .unwrap();
            assert_eq!((sacrifice.source, sacrifice.target), (Id(2), Id(13)));
            let death = events(r)
                .find(|e| e.cause == Some(sacrifice.id) && r.details[&e.id].kind == Kind::Death)
                .unwrap();
            assert_eq!(r.details[&death.id].actor, Some(Id(2)));
            for (owner, kind) in [(Id(3), Kind::Hit), (Id(11), Kind::Grant)] {
                let trigger = events(r)
                    .find(|e| e.cause == Some(death.id) && e.source == owner)
                    .unwrap();
                let effect = events(r)
                    .find(|e| e.cause == Some(trigger.id) && r.details[&e.id].kind == kind)
                    .unwrap();
                assert_eq!(effect.target, Id(2));
                if kind == Kind::Hit {
                    assert_eq!(effect.hp_delta, -2);
                } else {
                    assert!(
                        a.field
                            .marks
                            .iter()
                            .any(|m| r.details[&effect.id].granted.contains(&m.view.id)
                                && m.view.charges == 2)
                    );
                }
            }
        },
    );
}

#[test]
fn actual_attacker_betray_turns_passers_missile_against_physician() {
    both(
        [
            vec![unit(1, 2, 3, "hurt U0heal"), unit(2, 2, 4, "hurt R0shot")],
            vec![unit(10, 1, 5, "strike R0betray")],
        ],
        |a| {
            strike(a);
            let r = &a.report;
            let forced = events(r)
                .find(|e| e.target == Id(2) && r.details[&e.id].kind == Kind::Hit)
                .unwrap();
            assert_eq!(
                (forced.source, r.details[&forced.id].actor),
                (Id(10), Some(Id(1)))
            );
            let reply = events(r)
                .find(|e| e.cause == Some(forced.id) && e.source == Id(2))
                .unwrap();
            let missile = events(r)
                .find(|e| e.cause == Some(reply.id) && r.details[&e.id].kind == Kind::Hit)
                .unwrap();
            assert_eq!(
                (missile.source, missile.target, missile.hp_delta),
                (Id(2), Id(1), -1)
            );
        },
    );
}

#[test]
fn three_thorns_hits_on_one_hp_keep_contact() {
    for heal in [false, true] {
        both(
            [
                vec![
                    unit(1, 0, 5, "falls R0summon:3 R1thorn U0thorn"),
                    unit(2, 0, 5, "wound U0shield"),
                    unit(3, 0, 5, if heal { "blood L0heal" } else { "falls" }),
                ],
                vec![
                    unit(4, 0, 8, "falls U0thorn R1plague"),
                    unit(5, 0, 5, "blood U0shield"),
                ],
            ],
            |a| {
                a.drain(
                    "setup",
                    vec![cast(1, 1, 1), cast(4, 1, 4), cast(4, 1, 4), cast(4, 1, 4)],
                )
                .unwrap();
                let tree = Id(6);
                a.drain("arm", vec![cast(1, 3, 6)]).unwrap();
                a.field.bodies.get_mut(&tree).unwrap().hp = 1;
                // The tree hits the bearer. Resolve the three earned replies
                // together with an optional Heal later in that same wave.
                a.drain("hit", vec![hit(6, 4, 1)]).unwrap();
                let r = &a.report;
                let hits: Vec<_> = events(r)
                    .filter(|e| e.target == tree && r.details[&e.id].kind == Kind::Hit)
                    .collect();
                assert_eq!(hits.len(), 3);
                let wounds = if heal { 2 } else { 1 };
                let death = events(r)
                    .find(|e| e.target == tree && r.details[&e.id].kind == Kind::Death)
                    .unwrap();
                assert_eq!(death.cause, Some(hits[wounds - 1].id));
                for (i, h) in hits.iter().enumerate() {
                    assert_eq!(h.hp_delta, -1);
                    assert_eq!(r.details[&h.id].hp_lost, u16::from(i < wounds));
                    let caused = |id| {
                        events(r).any(|e| {
                            e.cause == Some(h.id)
                                && e.source == Id(id)
                                && r.details[&e.id].kind == Kind::Activate
                        })
                    };
                    assert_eq!(caused(2), i < wounds);
                    assert_eq!(caused(5), i < wounds);
                    // The Treant's own Thorns retaliate only for real wounds.
                    assert_eq!(
                        events(r).any(|e| e.cause == Some(h.id)
                            && e.source == Id(1)
                            && e.node == Some(NodeId(3))),
                        i < wounds
                    );
                    // Each impact infects even if the previous hit was lethal.
                    assert!(events(r).any(|e| e.cause == Some(h.id)
                        && e.source == Id(4)
                        && e.node == Some(NodeId(2))));
                    assert_eq!(
                        events(r).any(|e| e.cause == Some(h.id)
                            && e.source == Id(1)
                            && e.node == Some(NodeId(2))),
                        i < wounds
                    );
                }
            },
        );
    }
}

#[test]
fn overkill_does_not_repeat_plague_or_curse_wound_branches() {
    for (spec, kind) in [
        ("falls R0plague U1summon", Kind::Plague),
        ("falls R0curse D1summon", Kind::Hit),
    ] {
        both(
            [vec![unit(1, 0, 5, spec)], vec![unit(2, 0, 1, "strike")]],
            |a| {
                a.drain("grant", vec![cast(1, 1, 2), cast(1, 1, 2)])
                    .unwrap();
                if kind == Kind::Plague {
                    a.turn += 1;
                    a.drain("plague", a.ticks()).unwrap();
                } else {
                    strike(a);
                }
                let r = &a.report;
                let hits: Vec<_> = events(r)
                    .filter(|e| r.details[&e.id].kind == kind)
                    .collect();
                assert_eq!(hits.len(), 2);
                assert_eq!(r.details[&hits[0].id].hp_lost, 1);
                assert_eq!(r.details[&hits[1].id].hp_lost, 0);
                let summons: Vec<_> = events(r)
                    .filter(|e| r.details[&e.id].kind == Kind::Treant)
                    .map(|e| e.cause)
                    .collect();
                assert_eq!(summons, [Some(hits[0].id)]);
            },
        );
    }
}

#[test]
fn mutual_feast_uses_independent_post_strike_pools() {
    both(
        [
            vec![unit(1, 1, 4, "falls R0feast:3")],
            vec![unit(2, 1, 3, "falls R0feast")],
        ],
        |a| {
            a.drain("grant", vec![cast(1, 1, 2), cast(1, 1, 2), cast(2, 1, 1)])
                .unwrap();
            strike(a);
            let r = &a.report;
            let losses: Vec<_> = events(r)
                .filter(|e| r.details[&e.id].kind == Kind::Steal && e.hp_delta < 0)
                .map(|e| (e.target, e.hp_delta, r.details[&e.id].hp_lost))
                .collect();
            // Post-strike pools are 3 and 2. A gain cannot refill either pool.
            assert_eq!(losses, [(Id(2), -2, 2), (Id(1), -1, 1)]);
            assert_eq!(
                (a.field.bodies[&Id(1)].hp, a.field.bodies[&Id(1)].max),
                (4, 6)
            );
            assert_eq!(
                (a.field.bodies[&Id(2)].hp, a.field.bodies[&Id(2)].max),
                (1, 4)
            );
            assert!(a.field.marks.is_empty());
            assert!(
                events(r)
                    .filter(|e| e.hp_delta > 0)
                    .all(|e| r.details[&e.id].hp_lost == 0)
            );
        },
    );
}

#[test]
fn feast_seed_191_bat_cannot_steal_from_fallen_hypnotist() {
    let report = complete_both(Battle {
        id: ReplayId(186),
        seed: 191,
        teams: [
            vec![
                unit(1, 1, 5, "hurt R0curse:2"),
                unit(2, 3, 1, "death D0summon:2"),
                unit(3, 3, 3, "falls R0feast:2"),
            ],
            vec![
                unit(10, 2, 4, "blood R0silence:2"),
                unit(11, 1, 5, "strike R0betray"),
                unit(12, 2, 3, "wound R0heal"),
            ],
        ],
    });
    let sixth = report.frames.iter().position(|f| f.turn == 6).unwrap();
    let beat = &report.replay.beats[sixth];
    assert!(beat.hp.contains(&(Id(3), 1)), "{:?}", beat.hp);
    let wave = &beat.waves[0];
    let strike = wave
        .iter()
        .find(|e| e.source == Id(3) && report.details[&e.id].kind == Kind::Strike)
        .unwrap();
    let death = wave
        .iter()
        .find(|e| e.target == Id(10) && report.details[&e.id].kind == Kind::Death)
        .unwrap();
    assert_eq!(death.cause, Some(strike.id));
    assert_eq!(report.details[&death.id].contributors, [strike.id]);
    let steals: Vec<_> = wave
        .iter()
        .filter(|e| report.details[&e.id].kind == Kind::Steal)
        .collect();
    assert_eq!(steals.len(), 3);
    assert!(steals.iter().all(|e| e.hp_delta == 0 && e.target == Id(10)));
}

#[test]
fn feast_marks_transfer_only_remaining_hp_in_application_order() {
    for remaining in [0, 3] {
        both(
            [
                vec![
                    unit(1, 1, 4, "falls"),
                    unit(2, 0, 4, "falls R0feast:2 R1shield U1summon"),
                    unit(3, 0, 4, "recovery U0shield"),
                    unit(4, 0, 4, "blood U0shield"),
                ],
                vec![unit(5, 1, remaining + 1, "falls")],
            ],
            |a| {
                a.drain("mark", vec![cast(2, 1, 5); 3]).unwrap();
                strike(a);
                let body = &a.field.bodies[&Id(1)];
                assert_eq!((body.hp, body.max), (3 + remaining, 4 + remaining));
                let r = &a.report;
                let steals: Vec<_> = events(r)
                    .filter(|e| r.details[&e.id].kind == Kind::Steal && e.target == Id(5))
                    .collect();
                assert_eq!(steals.len(), 3);
                let expected = if remaining == 0 { [0, 0, 0] } else { [2, 1, 0] };
                for (i, (loss, n)) in steals.iter().zip(expected).enumerate() {
                    let app = StatusId(i as u32 + 1);
                    let detail = &r.details[&loss.id];
                    assert_eq!(
                        (loss.source, detail.actor, detail.application),
                        (Id(2), Some(Id(1)), Some(app))
                    );
                    assert_eq!((loss.hp_delta, detail.hp_lost), (-(n as i16), n));
                    assert_eq!(
                        loss.consumed,
                        [Consumption {
                            status: app,
                            charges: 2,
                            absorbed: 0
                        }]
                    );
                    let gain = events(r)
                        .find(|e| e.cause == Some(loss.id) && r.details[&e.id].kind == Kind::Steal);
                    if n == 0 {
                        assert!(gain.is_none());
                        assert!(!events(r).any(|e| e.cause == Some(loss.id)));
                        continue;
                    }
                    let gain = gain.unwrap();
                    assert_eq!(
                        (gain.target, gain.hp_delta, r.details[&gain.id].application),
                        (Id(1), n as i16, Some(app))
                    );
                    for kind in [Kind::Grant, Kind::Treant] {
                        assert!(events(r).any(|e| e.cause == Some(gain.id)
                            && r.details[&e.id].kind == kind
                            && r.details[&e.id].application == Some(app)));
                    }
                }
                let activations = |id| {
                    events(r)
                        .filter(|e| e.source == Id(id) && r.details[&e.id].kind == Kind::Activate)
                        .count()
                };
                assert_eq!(activations(3), 0);
                assert_eq!(activations(4), if remaining == 0 { 0 } else { 2 });
            },
        );
    }
}

fn sexton_battle(treant_hp: u16, full: bool) -> Battle {
    let (victim, balista) = if full { (4, 5) } else { (2, 3) };
    let mut allies = vec![];
    let mut foes = vec![unit(10, 2, 3, "slain R0shield:2")];
    if full {
        allies.extend([
            unit(2, 2, 4, "blood R0silence:2"),
            unit(3, 1, 5, "strike R0betray"),
        ]);
        foes.extend([
            unit(11, 2, 3, "wound R0shield"),
            unit(12, 1, 5, "hurt R0curse:2"),
            unit(13, 3, 3, "arrive R0bomb:4"),
            unit(14, 2, 3, "wound R0heal"),
        ]);
    } else {
        foes.push(unit(11, 3, 3, "arrive R0bomb:4"));
    }
    allies.extend([
        unit(victim, 2, 1, "death D0revive"),
        unit(balista, 3, 3, "shatter L0shot:3"),
        unit(1, 1, 2, &format!("falls D0summon:{treant_hp} D1revive")),
    ]);
    Battle {
        id: ReplayId(186),
        seed: 182,
        teams: [allies, foes],
    }
}

#[test]
fn sexton_seed_182_completes_with_both_donors_and_lineups() {
    for hp in [4, 3] {
        for full in [false, true] {
            complete_both(sexton_battle(hp, full));
        }
    }
}

#[test]
fn sexton_answers_independent_deaths_but_not_its_own_return() {
    both(sexton_battle(4, false).teams, |a| {
        for _ in 0..5 {
            strike(a);
        }
        let r = &a.report;
        let turn: Vec<_> = r
            .frames
            .iter()
            .zip(&r.replay.beats)
            .filter(|(f, _)| f.turn == 5)
            .flat_map(|(_, b)| b.waves.iter().flatten())
            .collect();
        let returned = turn
            .iter()
            .find(|e| r.details[&e.id].kind == Kind::Revive)
            .unwrap();
        assert_eq!(returned.source, Id(1));
        let deaths: Vec<_> = turn
            .iter()
            .filter(|e| r.details[&e.id].kind == Kind::Death)
            .collect();
        assert_eq!(deaths.len(), 3);
        assert_eq!(deaths[0].target, returned.target);
        assert_ne!(deaths[1].target, returned.target);
        assert_eq!(deaths[2].target, returned.target);
        assert_eq!(r.details[&deaths[2].id].actor, Some(Id(3)));
        // A strike kills one Treant and its Bomb kills a different one.
        // Balista then kills the first Treant again after Sexton revives it.
        let answers: Vec<_> = turn
            .iter()
            .filter(|e| e.source == Id(1) && r.details[&e.id].kind == Kind::Activate)
            .map(|e| e.cause)
            .collect();
        assert_eq!(answers, [Some(deaths[0].id), Some(deaths[1].id)]);
    });
}

#[test]
fn sexton_can_answer_a_fresh_strike_after_a_return() {
    both(
        [
            vec![unit(1, 0, 1, "falls"), unit(2, 0, 4, "falls D0revive")],
            vec![unit(3, 1, 4, "falls")],
        ],
        |a| {
            strike(a);
            assert!(a.field.alive(Id(1)));
            strike(a);
            assert!(!a.field.alive(Id(1)));
            let r = &a.report;
            let count = |kind| {
                events(r)
                    .filter(|e| e.source == Id(2) && r.details[&e.id].kind == kind)
                    .count()
            };
            assert_eq!(count(Kind::Activate), 2);
            assert_eq!(count(Kind::Revive), 1);
        },
    );
}

fn complete_and_reload(input: Battle) -> Report {
    let report = complete_both(input);
    let saved = serde_json::to_vec(&report).unwrap();
    assert_eq!(serde_json::from_slice::<Report>(&saved).unwrap(), report);
    report
}

fn guardian_vs_protector(treant_hp: u16) -> Battle {
    Battle {
        seed: 9015,
        ..battle([
            vec![
                unit(2, 3, 3, "join R0bone:2"),
                unit(3, 3, 3, "shatter L0shot:3"),
                unit(1, 2, 3, &format!("slain U0shield:4 D0summon:{treant_hp}")),
            ],
            vec![
                unit(101, 3, 3, "arrive R0bomb:4"),
                unit(102, 1, 4, "hurt U0thorn"),
                unit(100, 2, 3, "wound R0summon:4 U0shield"),
            ],
        ])
    }
}

#[test]
fn fatigue_seed_9015_guardian_planter_vs_protector() {
    complete_and_reload(guardian_vs_protector(1));
}

#[test]
fn fatigue_seed_9015_guardian_spore_vs_protector() {
    complete_and_reload(guardian_vs_protector(2));
}

fn guardian_vs_deceptor(graph: &str) -> Battle {
    battle([
        vec![unit(1, 2, 3, graph)],
        vec![unit(200, 1, 4, "strike R0betray")],
    ])
}

#[test]
fn fatigue_seed_177_guardian_planter_victim() {
    let r = complete_and_reload(guardian_vs_deceptor("slain D0summon U0shield:4 D1revive:3"));
    assert_eq!(r.winner, Some(0));
    assert_eq!(r.frames.last().unwrap().turn, 22);
}

#[test]
fn fatigue_seed_177_guardian_planter_without_revive() {
    let r = complete_and_reload(guardian_vs_deceptor("slain U0shield:4 D0summon"));
    // Previously a turn 27 draw. The replacement now takes turn 21 fatigue.
    assert_eq!(r.winner, Some(0));
    assert_eq!(r.frames.last().unwrap().turn, 21);
}

// The helpers and rival positions come from the equal-cost fusion sweep.
fn protector_vs_rival(seed: u64, rival: Fighter, front: bool) -> Battle {
    let (a, b, helper) = match seed {
        9000 => (
            unit(2, 1, 6, "strike R0swap"),
            unit(3, 3, 3, "shatter L0shot:3"),
            unit(11, 3, 1, "death D0summon:2"),
        ),
        9009 => (
            unit(2, 2, 3, "hurt U0heal"),
            unit(3, 1, 6, "strike R0swap"),
            unit(11, 1, 6, "strike R0silence"),
        ),
        9011 => (
            unit(2, 2, 3, "strike U0bone:2"),
            unit(3, 2, 4, "recovery R0thorn:3"),
            unit(11, 2, 4, "blood R0feast:2"),
        ),
        _ => unreachable!(),
    };
    let mut foes = vec![helper, unit(12, 2, 3, "wound R0heal")];
    foes.insert(if front { 0 } else { 2 }, rival);
    Battle {
        seed,
        ..battle([vec![a, b, unit(1, 2, 3, "wound R0summon:4 U0shield")], foes])
    }
}

#[test]
fn fatigue_seed_9000_guardian_revives_protectors_allies() {
    let guardian = unit(10, 2, 3, "slain D0revive:3 U0shield:2");
    complete_and_reload(protector_vs_rival(9000, guardian, true));
}

#[test]
fn recovery_seed_9000_gardener_thorns_and_nurse_heal() {
    // Triple Physician gives Heal 3. Triple Gardener gives Thorns 5.
    for spec in ["recovery R0thorn:3 D1heal:3", "recovery R0thorn:5 D1heal"] {
        for (seed, front) in [(9000, true), (9000, false), (9009, false), (9011, false)] {
            let gardener = unit(10, 2, 4, spec);
            complete_and_reload(protector_vs_rival(seed, gardener, front));
        }
    }
}

#[test]
fn recovery_keeps_independent_heals_and_ignores_full_hp() {
    both(
        [
            vec![
                unit(1, 1, 3, "falls"),
                unit(2, 1, 3, "wound R0heal"),
                unit(3, 1, 3, "wound R0heal"),
                unit(4, 1, 3, "recovery R0shield"),
            ],
            vec![unit(5, 1, 3, "falls")],
        ],
        |a| {
            let heals = || vec![cast(2, 1, 1), cast(3, 1, 1)];
            a.drain("reaction", heals()).unwrap();
            assert!(a.report.details.is_empty());
            a.field.bodies.get_mut(&Id(1)).unwrap().hp = 1;
            a.drain("reaction", heals()).unwrap();
            assert_eq!(a.field.bodies[&Id(1)].hp, 3);
            let r = &a.report;
            let sources: Vec<_> = events(r)
                .filter(|e| r.details[&e.id].kind == Kind::Heal)
                .map(|e| (e.source, e.id))
                .collect();
            let causes: Vec<_> = events(r)
                .filter(|e| e.source == Id(4) && r.details[&e.id].kind == Kind::Activate)
                .map(|e| e.cause.unwrap())
                .collect();
            assert_eq!(causes.len(), 2);
            assert_eq!(sources, [(Id(2), causes[0]), (Id(3), causes[1])]);
        },
    );
}

#[test]
fn recovery_shares_only_the_initial_gap_in_queue_order() {
    for hit_first in [true, false] {
        for (hp, max, second, heals, end) in [
            (1, 2, "falls U0heal", vec![(Id(2), 1)], 1),
            (2, 2, "falls U0heal", vec![], 1),
            (1, 4, "falls U0heal:3", vec![(Id(2), 1), (Id(3), 2)], 3),
        ] {
            let attacker = if hit_first { 5 } else { 7 };
            both(
                [
                    vec![
                        unit(1, 1, max, "falls"),
                        unit(2, 1, 4, "falls U0heal"),
                        unit(3, 1, 4, second),
                        unit(4, 1, 4, "recovery R0shield"),
                    ],
                    vec![
                        unit(5, 1, 4, "falls"),
                        unit(6, 1, 4, "falls"),
                        unit(7, 1, 4, "falls"),
                    ],
                ],
                |a| {
                    a.field.bodies.get_mut(&Id(1)).unwrap().hp = hp;

                    a.drain(
                        "reaction",
                        vec![cast(3, 1, 1), hit(attacker, 1, 1), cast(2, 1, 1)],
                    )
                    .unwrap();
                    assert_eq!(a.field.bodies[&Id(1)].hp, end);
                    let r = &a.report;
                    let actual: Vec<_> = events(r)
                        .filter(|e| r.details[&e.id].kind == Kind::Heal)
                        .map(|e| (e.source, e.hp_delta))
                        .collect();
                    assert_eq!(actual, heals);
                    assert_eq!(a.field.marks.len(), heals.len());
                },
            );
        }
    }
}

#[test]
fn fatigue_keeps_independent_arrivals_on_their_own_paths() {
    both(
        [
            vec![unit(1, 1, 8, "slain D0summon")],
            vec![
                unit(2, 1, 1, "falls"),
                unit(3, 1, 1, "falls"),
                unit(4, 1, 8, "wound R0summon"),
            ],
        ],
        |a| {
            fatigue_one(a);
            let r = &a.report;
            let by_id: BTreeMap<_, _> = events(r).map(|e| (e.id, e)).collect();
            let waves: Vec<_> = r
                .replay
                .beats
                .iter()
                .filter(|b| b.key == "fatigue")
                .map(|b| {
                    b.waves[0]
                        .iter()
                        .filter(|e| r.details[&e.id].kind == Kind::Fatigue)
                        .count()
                })
                .collect();
            // Two deaths each earn two summons. Each summoner can answer
            // the other's tree once. The next trees have spent both.
            assert_eq!(waves, [4, 4, 4]);
            let mut seen = BTreeSet::new();
            for e in events(r).filter(|e| r.details[&e.id].kind == Kind::Fatigue) {
                assert!(seen.insert(e.target));
                assert_eq!(r.details[&e.id].actor, None);
                if e.target.0 > 4 {
                    let arrival = by_id[&e.cause.unwrap()];
                    assert_eq!(r.details[&arrival.id].kind, Kind::Treant);
                    assert_eq!(arrival.target, e.target);
                }
            }
            assert_eq!(a.field.bodies[&Id(1)].hp, 7);
            assert_eq!(a.field.bodies[&Id(4)].hp, 7);
        },
    );
}

fn fatigue_one(a: &mut Arena) {
    a.turn = 21;
    let hits = a
        .field
        .lines
        .iter()
        .flatten()
        .map(|&target| Work {
            link: Link::new(target),
            target,
            action: Action::Hit(Kind::Fatigue, None, 1),
        })
        .collect();
    a.drain("fatigue", hits).unwrap();
}

#[test]
fn fatigue_waits_for_shield_and_follows_a_return_and_a_skeleton_once() {
    both(
        [
            vec![
                unit(1, 1, 1, "death D0summon U1shield"),
                unit(2, 1, 1, "death D0revive:2"),
            ],
            vec![unit(3, 1, 5, "strike R0plague")],
        ],
        |a| {
            a.drain("grant", vec![cast(3, 1, 2)]).unwrap();
            fatigue_one(a);
            let r = &a.report;
            for (kind, hp, loss) in [
                (Kind::Treant, 1, 0),
                (Kind::Revive, 1, 1),
                (Kind::Skeleton, 3, 1),
            ] {
                let arrival = events(r).find(|e| r.details[&e.id].kind == kind).unwrap();
                let mut hits = events(r).filter(|e| {
                    e.cause == Some(arrival.id) && r.details[&e.id].kind == Kind::Fatigue
                });
                let hit = hits.next().unwrap();
                assert!(hits.next().is_none());
                assert_eq!(hit.target, arrival.target);
                assert_eq!(r.details[&hit.id].hp_lost, loss);
                assert_eq!(a.field.bodies[&hit.target].hp, hp);
                if kind == Kind::Treant {
                    assert_eq!(hit.consumed[0].absorbed, 1);
                }
            }
        },
    );
}

#[test]
fn fatigue_remembers_delayed_summoners_only_for_the_arrival_hit() {
    for (spec, kind) in [
        ("wound R0shield D1summon:2", Kind::Treant),
        ("wound L0plague", Kind::Skeleton),
    ] {
        both(
            [
                vec![
                    unit(1, 1, 6, "falls"),
                    unit(2, 1, 5, spec),
                    unit(4, 1, 6, "wound U0shield"),
                ],
                vec![unit(3, 1, 2, "falls"), unit(5, 1, 9, "falls")],
            ],
            |a| {
                a.turn = 21;
                a.strike().unwrap();
                // The strike grants Shield on the ally or Plague on the foe.
                // Its status fires on the first fatigue hit, a fresh path.
                fatigue_one(a);
                let r = &a.report;
                let arrival = events(r).find(|e| r.details[&e.id].kind == kind).unwrap();
                let target = arrival.target;
                assert_eq!(arrival.source, Id(2));
                let follow_up = events(r)
                    .find(|e| e.cause == Some(arrival.id) && r.details[&e.id].kind == Kind::Fatigue)
                    .unwrap()
                    .id;
                let observers = |r: &Report, cause| {
                    events(r)
                        .filter(|e| {
                            e.cause == Some(cause) && r.details[&e.id].kind == Kind::Activate
                        })
                        .map(|e| e.source)
                        .collect::<Vec<_>>()
                };
                assert_eq!(observers(r, follow_up), [Id(4)], "{kind:?}");
                a.turn += 1;
                a.drain("impact", vec![hit(5, target.0, 1)]).unwrap();
                let r = &a.report;
                let fresh = events(r)
                    .find(|e| e.target == target && r.details[&e.id].kind == Kind::Hit)
                    .unwrap();
                assert_eq!(observers(r, fresh.id), [Id(2), Id(4)], "{kind:?}");
            },
        );
    }
}

#[test]
fn fatigue_seed_178_protectors_shield_summons_on_absorption() {
    let r = complete_and_reload(Battle {
        seed: 178,
        ..battle([
            vec![
                unit(2, 2, 4, "hurt R0shot"),
                unit(3, 2, 3, "strike R0plague"),
                unit(1, 2, 3, "wound R0shield D1summon:4"),
            ],
            vec![
                unit(10, 2, 3, "strike U0bone:2"),
                unit(11, 1, 5, "hurt R0expose"),
                unit(12, 2, 3, "wound R0summon:4 U0shield"),
            ],
        ])
    });
    let by_id: BTreeMap<_, _> = events(&r).map(|e| (e.id, e)).collect();
    let mut delayed = 0;
    for hit in events(&r).filter(|e| r.details[&e.id].kind == Kind::Fatigue) {
        let Some(arrival) = hit.cause.map(|id| by_id[&id]) else {
            continue;
        };
        if arrival.source == Id(1) && r.details[&arrival.id].kind == Kind::Treant {
            delayed += 1;
            assert!(
                !events(&r).any(|e| e.cause == Some(hit.id)
                    && e.source == Id(1)
                    && r.details[&e.id].kind == Kind::Activate),
                "hit {:?}",
                hit.id
            );
        }
    }
    assert!(delayed > 0);
    assert!(events(&r).any(|e| e.source == Id(12) && r.details[&e.id].kind == Kind::Activate));
}

#[test]
fn feast_wound_keeps_each_grant_path_and_strike() {
    both(
        [
            vec![
                unit(1, 1, 8, "falls"),
                unit(2, 1, 8, "blood R0feast U1shot"),
                unit(3, 1, 8, "blood R0feast"),
            ],
            vec![unit(4, 1, 20, "falls")],
        ],
        |a| {
            a.drain("impact", vec![hit(1, 4, 1)]).unwrap();
            strike(a);
            let r = &a.report;
            let blows: Vec<_> = events(r)
                .filter(|e| r.details[&e.id].kind == Kind::Steal && e.target == Id(4))
                .collect();
            assert_eq!(blows.len(), 2);
            let strike = events(r)
                .find(|e| e.source == Id(1) && r.details[&e.id].kind == Kind::Strike)
                .unwrap();
            for steal in blows {
                assert_eq!(steal.cause, Some(strike.id));
                assert_eq!(
                    r.details[&steal.id].application,
                    Some(steal.consumed[0].status)
                );
                let observers: Vec<_> = events(r)
                    .filter(|e| {
                        e.cause == Some(steal.id) && r.details[&e.id].kind == Kind::Activate
                    })
                    .map(|e| e.source)
                    .collect();
                assert_eq!(
                    observers,
                    [if steal.source == Id(2) { Id(3) } else { Id(2) }]
                );
            }
            let shot = events(r)
                .find(|e| e.source == Id(2) && r.details[&e.id].kind == Kind::Hit)
                .unwrap();
            assert!(!events(r).any(|e| e.source == Id(2) && e.cause == Some(shot.id)));
            assert!(events(r).any(|e| e.source == Id(3) && e.cause == Some(shot.id)));
        },
    );
}

#[test]
fn identical_pit_lineups_keep_the_winner_with_fixed_ids() {
    let line = |base| {
        vec![
            unit(base, 3, 1, "death D0summon:2"),
            unit(base + 1, 3, 3, "join R0bone:2"),
            unit(base + 2, 2, 3, "hurt U0heal"),
            unit(base + 3, 3, 2, "falls R0shot:2"),
            unit(base + 4, 2, 4, "hurt R0shot"),
        ]
    };
    let r = complete_both(Battle {
        seed: 1676,
        ..battle([line(1), line(12)])
    });
    assert!(r.winner.is_some());
}

#[test]
fn indexed_shields_keep_application_order_and_shatter_only_at_the_end() {
    both(
        [
            vec![
                unit(1, 0, 5, "falls"),
                unit(2, 0, 5, "wound R0shield:2"),
                unit(3, 0, 5, "shatter L0shot"),
            ],
            vec![unit(4, 1, 10, "falls")],
        ],
        |a| {
            a.drain("grant", vec![cast(2, 1, 1); 144]).unwrap();
            // The grant in this wave is ineligible for every hit in it.
            let mut work = vec![cast(2, 1, 1)];
            work.extend(vec![hit(4, 1, 1); 289]);
            a.drain("block", work).unwrap();
            let beats = &a.report.replay.beats;
            assert_eq!(beats[0].statuses.len(), 144);
            assert_eq!(beats[0].statuses[128].charges, 2);
            let hits: Vec<_> = beats[1].waves[0]
                .iter()
                .filter(|e| e.source == Id(4))
                .collect();
            for (i, h) in hits[..288].iter().enumerate() {
                assert_eq!(h.consumed.len(), 1);
                assert_eq!(h.consumed[0].status, StatusId((i / 2 + 1) as u32));
            }
            assert_eq!(hits[288].hp_delta, -1);
            assert_eq!(beats[1].statuses.len(), 1);
            assert_eq!(beats[1].statuses[0].id, StatusId(145));
            let shatters: Vec<_> = events(&a.report)
                .filter(|e| e.source == Id(3) && a.report.details[&e.id].kind == Kind::Activate)
                .collect();
            assert_eq!(shatters.len(), 1);
            assert_eq!(shatters[0].cause, Some(hits[287].id));
        },
    );
}

#[test]
fn over_budget_wave_returns_an_error_without_a_partial_beat() {
    let mut a = Arena::new(battle([
        vec![unit(1, 1, 1, "falls")],
        vec![unit(2, 1, 1, "falls")],
    ]))
    .unwrap();
    a.replay_bytes = REPLAY_BUDGET;
    assert_eq!(a.strike(), Err(Error::LimitExceeded));
    assert!(a.report.replay.beats.is_empty());
    assert!(a.report.frames.is_empty());
    assert_eq!(a.report.winner, None);
}
