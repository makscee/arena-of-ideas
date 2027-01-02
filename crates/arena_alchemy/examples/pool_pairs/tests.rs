use super::*;

fn fixture() -> (Content, Tower) {
    let mut raw: Value =
        serde_json::from_str(include_str!("../../../../alchemy/first-pool/rules.json")).unwrap();
    raw["heroes"] = json!([
        {"tier":1,"name":"shot","p":2,"hp":8,"trigger":"start","side":"R","ability":"shot","level":4},
        {"tier":1,"name":"shield","p":3,"hp":7,"trigger":"strike","side":"U","ability":"shield","level":4},
        {"tier":1,"name":"grow","p":2,"hp":9,"trigger":"start","side":"U","ability":"grow","level":2}
    ]);
    let c = Content::load_trial(&raw.to_string()).unwrap();
    let mut t = Tower::placeholder(&c);
    for row in &mut t.floors {
        *row = (0..9)
            .map(|id| {
                let mut enemy = make(&c, id + 1, &c.heroes[1]);
                enemy.p = 1;
                enemy.hp = 1;
                enemy.nodes[0].level = 1;
                enemy.trigger = Trigger::Esummon;
                Opponent {
                    team: vec![enemy],
                    origin: Origin {
                        strategy: format!("test/{id}"),
                        wins: 0,
                        losses: 0,
                    },
                }
            })
            .collect();
    }
    (c, t)
}

fn report(c: &Content) -> Audit {
    let mut out = Audit::default();
    for h in &c.heroes {
        out.heroes.entry(h.name.clone()).or_default();
    }
    out
}

#[test]
fn separate_opponent_origins_across_floors_and_panels() {
    let (_, t) = fixture();
    let bank = Bank::new(&t).unwrap();
    let mut ids: [BTreeSet<u32>; 2] = Default::default();
    for floor in 1..=t.floors.len() {
        for (k, p) in bank.panels(73, 5, floor).iter().enumerate() {
            for d in &p.0 {
                ids[k].insert(d.now.team[0].id);
                if let Some(later) = &d.later {
                    ids[k].insert(later.team[0].id);
                }
            }
        }
    }
    assert_eq!([ids[0].len(), ids[1].len()], [3, 6]);
    assert!(ids[0].is_disjoint(&ids[1]));
}

#[test]
fn same_visible_prefix_ignores_hidden_seed_opponent_and_rolls() {
    let (c, t) = fixture();
    let mut r = Run::new(&c, &t, 777);
    let panels = Bank::new(&t).unwrap().panels(88, 3, 1);
    let sample = |r: &Run| {
        let mut out = report(&c);
        audit(
            &c,
            r,
            &Reroll,
            &panels,
            At {
                start: 3,
                seed: 777,
                floor: 1,
                action_index: 0,
            },
            &mut out,
        );
        json!(out)
    };
    let before = sample(&r);
    r.seed = 13;
    r.rng = Rng(78);
    r.opponent.team[0].p = 5000;
    assert_eq!(before, sample(&r));
    let shares: f64 = before["actions"]
        .as_object()
        .unwrap()
        .values()
        .map(|x| x["best_share_pct"]["mean_pp"].as_f64().unwrap())
        .sum();
    assert!((shares - 100.).abs() < 1e-8);
}

#[test]
fn economic_arms_pay_list_price_and_require_veterans() {
    let (c, t) = fixture();
    let mut r = Run::new(&c, &t, 5);
    r.team = vec![make(&c, 31, &c.heroes[0]), make(&c, 32, &c.heroes[1])];
    r.offers[0].as_mut().unwrap().unit = make(&c, 1, &c.heroes[0]);
    r.team[0].battles = 1;
    assert!(!lines(&c, (&r).into()).iter().any(|l| l.kind == "fuse"));
    r.team[1].battles = 1;
    let options = lines(&c, (&r).into());
    assert_eq!(
        options.iter().map(|l| l.kind).collect::<BTreeSet<_>>(),
        BTreeSet::from(KINDS)
    );
    for l in options {
        let mut branch = r.clone();
        for a in &l.actions {
            assert!(branch.legal_actions(&c).contains(a));
            act(&c, &mut branch, a.clone());
        }
        let cost = match l.actions.first() {
            Some(Buy { .. }) => c.cost,
            Some(BuyAndStack { .. }) => c.stack,
            Some(Reroll) => c.reroll,
            _ => 0,
        };
        assert_eq!(r.gold - branch.gold, cost);
        assert!(branch.fusion.is_none());
        if let [BuyAndStack { offer: 0, into: 0 }] = l.actions.as_slice() {
            let mut original = r.team.clone();
            original[0].nodes[0].level += c.heroes[0].level;
            assert_eq!(branch.team, original);
        }
    }
}

#[test]
fn passing_retains_money_and_frozen_offer_but_death_costs_next_fight() {
    let (c, t) = fixture();
    let mut r = Run::new(&c, &t, 17);
    r.opponent.team.clear();
    act(&c, &mut r, Freeze { offer: 0 });
    let mut next = r.clone();
    advance(&c, &mut next, &t, 54);
    assert_eq!(next.gold, r.gold + c.income(2));
    assert_eq!(
        next.offers[0].as_ref().unwrap().unit,
        r.offers[0].as_ref().unwrap().unit
    );
    assert!(!next.offers[0].as_ref().unwrap().frozen);
    let panel = &Bank::new(&t).unwrap().panels(7, 3, 1)[1];
    let pass = lines(&c, (&r).into()).pop().unwrap();
    let alive = score(&c, &r, &t, &pass, panel);
    r.lives = 1;
    let dead = score(&c, &r, &t, &pass, panel);
    assert_eq!(alive.gold, f64::from(r.gold));
    assert_eq!(dead.points, 0);
    assert_eq!(alive.delta(&dead), 50.);
}

#[test]
fn replay_counts_one_fusion_after_many_turns_and_detects_a_changed_log() {
    let (c, t) = fixture();
    let bank = Bank::new(&t).unwrap();
    let mut run = Run::new(&c, &t, 1);
    let mut actions = vec![];
    let mut floors = vec![];
    while !run.over {
        let floor = run.floor;
        let steps = match floor {
            1 => vec![Buy { offer: 0, place: 0 }],
            2 => {
                let offer = run
                    .offers
                    .iter()
                    .position(|o| o.as_ref().unwrap().unit.trigger != run.team[0].trigger)
                    .unwrap();
                vec![Buy { offer, place: 1 }]
            }
            3 => vec![Fuse { from: 1, into: 0 }, SwapTrigger, Seal],
            _ => vec![],
        };
        for a in steps.into_iter().chain([StartFight]) {
            actions.push(a.clone());
            if let Some(f) = run.act(&c, &t, a).unwrap() {
                floors.push(Floor {
                    floor,
                    seed: f.seed,
                    result: f.winner,
                });
            }
        }
    }
    let mut record = Record {
        format: 1,
        rules_version: 2,
        fingerprint: c.fingerprint(),
        field: 14,
        policy: "rollout".into(),
        index: 5,
        seed: run.seed,
        opponents: vec![0; c.floors],
        actions,
        floors,
        won: run.won,
        floor: run.floor,
        wins: run.wins,
        losses: run.losses,
        lives: run.lives,
        gold: run.gold,
        team: run.team,
    };
    let mut out = report(&c);
    audit_run(&c, &t, &bank, &record, &mut out).unwrap();
    assert_eq!(out.building.fused_units, 1);
    assert_eq!(json!(out.building)["distinct_trigger"], 1);
    assert_eq!(json!(out.building)["swing10_pct"]["n"], 1);
    let nodes = json!(out.muted)
        .as_object()
        .unwrap()
        .values()
        .map(|x| x["n"].as_u64().unwrap())
        .sum::<u64>();
    assert_eq!(nodes, 2 * record.floor as u64 - 1);
    record.floors[0].seed ^= 1;
    assert!(
        audit_run(&c, &t, &bank, &record, &mut report(&c))
            .unwrap_err()
            .contains("fight mismatch")
    );
}

#[test]
fn silent_opener_loses_when_the_same_body_cannot_finish_the_enemy() {
    let (c, mut t) = fixture();
    for foe in &mut t.floors[0] {
        foe.team[0].p = 6;
        foe.team[0].hp = 5;
    }
    let panels = Bank::new(&t).unwrap().panels(88, 3, 1);
    let mut r = Run::new(&c, &t, 777);
    r.offers[0].as_mut().unwrap().unit = make(&c, 1, &c.heroes[0]);
    let a = Buy { offer: 0, place: 0 };
    let mut h = build::History::default();
    h.before(&c, &r, &a, 0);
    act(&c, &mut r, a);
    let mut trial = c.clone();
    let mut out = report(&c);
    h.inspect(
        &c,
        &mut trial,
        &r,
        &panels,
        At {
            start: 3,
            seed: 777,
            floor: 1,
            action_index: 1,
        },
        &mut out,
    );
    assert_eq!(json!(out.muted)["shot"]["mean_pp"], 100.);
    assert_eq!(json!(out.heroes)["shot"]["muted"]["mean_pp"], 100.);
    assert_eq!(trial, c);
}

fn second() -> (Content, Tower) {
    let (old, t) = fixture();
    let mut raw: Value = serde_json::from_str(include_str!(
        "../../../../alchemy/second-playtest/rules.json"
    ))
    .unwrap();
    raw["heroes"] = json!(old.heroes);
    (Content::load_trial(&raw.to_string()).unwrap(), t)
}

#[test]
fn passing_ends_v3_visit_and_preserves_a_frozen_offer_only() {
    let (c, t) = second();
    let mut r = Run::new(&c, &t, 777);
    act(&c, &mut r, Buy { offer: 0, place: 0 });
    act(&c, &mut r, Sell { unit: 0 });
    act(&c, &mut r, Freeze { offer: 1 });
    let offer = r.offers[1].clone().unwrap().unit;
    assert_eq!(r.gold, 3);
    advance(&c, &mut r, &t, 73);
    assert_eq!(r.gold, 6);
    assert_eq!(
        r.offers[1],
        Some(Offer {
            unit: offer,
            frozen: false
        })
    );
}

#[test]
fn v3_fusion_promotes_only_the_first_reserve_and_never_earns_it_a_fight() {
    let (c, t) = second();
    let mut r = Run::new(&c, &t, 777);
    r.team = (0..5)
        .map(|i| Unit {
            battles: 1,
            ..make(&c, i as u32 + 10, &c.heroes[i % 3])
        })
        .collect();
    r.bench = vec![
        Some(make(&c, 20, &c.heroes[0])),
        Some(make(&c, 21, &c.heroes[1])),
    ];
    r.validate(&c).unwrap();
    let options = merges(&c, &(&r).into());
    assert!(!options.is_empty());
    for line in options {
        let mut branch = r.clone();
        for action in line.actions {
            assert!(branch.legal_actions(&c).contains(&action));
            act(&c, &mut branch, action);
        }
        assert_eq!(branch.team.len(), c.team_size);
        assert_eq!(branch.team.last().unwrap().id, 20);
        assert_eq!(branch.team.last().unwrap().battles, 0);
        assert_eq!(branch.bench, vec![r.bench[1].clone(), None]);
        assert!(
            !merges(&c, &(&branch).into())
                .iter()
                .any(|l| matches!(l.actions[0], Fuse { from: 4, .. }))
        );
        finish(&c, &mut branch);
        branch.validate(&c).unwrap();
    }
}

#[test]
fn version_mismatch_fails_independently_of_the_roster_fingerprint() {
    let (c, t) = second();
    let r = Run::new(&c, &t, 777);
    let row=json!({"format":1,"rules_version":2,"fingerprint":c.fingerprint(),"field":1,"policy":"rollout",
        "index":0,"seed":777,"opponents":[],"actions":[],"floors":[],"won":false,"floor":1,
        "wins":0,"losses":0,"lives":r.lives,"gold":r.gold,"team":[]}).to_string();
    assert!(choose_runs(row.as_bytes(), 3, &c.fingerprint(), 1).is_err());
    assert!(choose_runs(row.as_bytes(), 2, &c.fingerprint(), 1).is_ok());
}
