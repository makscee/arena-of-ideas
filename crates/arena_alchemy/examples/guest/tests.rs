use super::*;

#[allow(dead_code)]
#[path = "../pool_eval/shop.rs"]
mod buyer;

fn field() -> (Content, Tower) {
    let dir = env::var("ARENA_TEST_FIELD").unwrap();
    let content =
        Content::load_trial(&fs::read_to_string(format!("{dir}/content.json")).unwrap()).unwrap();
    let tower = Tower::load(
        &content,
        &fs::read_to_string(format!("{dir}/tower.json")).unwrap(),
    )
    .unwrap();
    (content, tower)
}

fn arena() -> Arena {
    let (content, tower) = field();
    Arena::new(content, tower, false)
}

fn send(arena: &mut Arena, guest: usize, entropy: u32, mut body: Value) -> Value {
    body["guest"] = json!(guest);
    body["entropy"] = json!(entropy);
    arena.handle(serde_json::from_value(body).unwrap()).unwrap()
}

fn command(view: &Value, challenge: bool) -> Value {
    let floor = view["run"]["floor"].as_u64().unwrap() as usize;
    let mut body = json!({"revision":view["revision"],"action":"StartFight"});
    if floor >= 3 {
        body["choice"] = json!({"floor":floor, "version":view["board"][floor-3]["version"],"challenge":challenge});
    }
    body
}

// Server draws for two legal runs through field 853000. Both guests see
// the same offers and seeded climbs. Only the test controls these draws.
fn arrive(arena: &mut Arena, id: usize, target: usize, wanted: Winner) -> (Value, Vec<Value>) {
    let (seed, draws): (u32, &[u32]) = match (arena.content.rules_version, target, wanted) {
        (2, 3, Winner::B) => (0, &[8, 39]),
        (2, 3, Winner::Draw) => (1, &[8, 63]),
        (2, 3 | 10, Winner::A) => (2, &[8, 63, 8, 8, 7, 7, 63, 7, 15]),
        (2, 11, Winner::A) => (3, &[53, 63, 8, 7, 15, 7, 9, 8, 9, 8]),
        (3, 3, Winner::B) => (6, &[15, 7]),
        (3, 3, Winner::Draw) => (10, &[15, 8]),
        (3, 3 | 10, Winner::A) => (0, &[15, 8, 7, 7, 7, 7, 7, 7, 15]),
        (3, 11, Winner::A) => (1, &[15, 8, 7, 7, 7, 7, 7, 8, 8, 15]),
        _ => panic!("missing rehearsal route"),
    };
    // Let the loopback race repeat these same legal shopping decisions.
    // Entropy stays with the test server, never in the browser request.
    let mut route = vec![];
    let mut step = |arena: &mut Arena, entropy, body: Value| {
        route.push(json!([entropy, body]));
        send(arena, id, entropy, body)
    };
    let mut v = step(arena, seed, json!({}));
    let c = arena.content.clone();
    for floor in 1..=target {
        assert_eq!(v["run"]["floor"], floor);
        assert_eq!(v["run"]["over"], false);
        let mut bot = buyer::Shopper {
            c: &c,
            policy: "careful",
            practice: vec![],
            rolls: 0,
        };
        'shop: for _ in 0..100 {
            let r = &arena.guests[&id].run;
            for action in bot.next(buyer::Visible {
                floor,
                gold: r.gold,
                team: &r.team,
                bench: &r.bench,
                offers: &r.offers,
            }) {
                if action == Action::StartFight {
                    break 'shop;
                }
                v = step(arena, 0, json!({"revision":v["revision"],"action":action}));
                let shop = v["run"].to_string();
                for private in ["opponent", "seed", "rng"] {
                    assert!(!shop.contains(&format!("\"{private}\"")));
                }
            }
        }
        if floor < target {
            v = step(arena, draws[floor - 1], command(&v, false));
        }
    }
    (v, route)
}

#[test]
#[ignore = "walk.sh supplies the generated field"]
fn competing_boss_and_crown_claims() {
    let mut a = arena();
    for floor in [3, 10, 11] {
        let id = floor * 2;
        let (shop, route) = arrive(&mut a, id, floor, Winner::A);
        let dir = env::var("ARENA_TEST_FIELD").unwrap();
        fs::write(
            format!("{dir}/route-{floor}.json"),
            json!(route).to_string(),
        )
        .unwrap();
        let (other, _) = arrive(&mut a, id + 1, floor, Winner::A);
        let take = command(&shop, true);
        let before = a.history.len();
        let win = send(&mut a, id, 123, take.clone());
        assert_eq!(win["battle"]["winner"], "A");
        assert_eq!(win["battle"]["a"], shop["run"]["team"]);
        assert_eq!(win["battle"]["b"], shop["board"][floor - 3]["team"]);
        assert_eq!(win["run"]["over"], true);
        let held = if floor == 3 { 3 } else { floor + 1 };
        assert_eq!(win["board"][held - 3]["team"], win["battle"]["a"]);
        assert_eq!(win["board"][held - 3]["holder"], id);
        assert_eq!(win["height"], held.max(10));
        assert_eq!(send(&mut a, id, 456, take), win);
        for challenge in [true, false] {
            let stale = send(&mut a, id + 1, 0, command(&other, challenge));
            assert_eq!(stale["changed"], true);
            assert!(stale["battle"].is_null());
            for k in ["run", "revision", "path"] {
                assert_eq!(stale[k], other[k]);
            }
            assert_eq!(stale["board"], win["board"]);
        }
        assert_eq!(a.history.len(), before + 1);
        let fresh = send(&mut a, id + 1, 0, json!({}));
        let up = send(&mut a, id + 1, 23, command(&fresh, false));
        assert_eq!(up["battle"]["challenge"], false);
        assert_eq!(up["run"]["floor"], floor + 1);
    }
    let returned = send(&mut a, 20, 0, json!({}));
    assert_eq!(returned["defense"]["floor"], 11);
    assert_eq!(returned["defense"]["b"], returned["board"][8]["team"]);
    assert_eq!(returned["defense"]["a"], returned["board"][9]["team"]);
    fs::write(
        format!("{}/crown.json", env::var("ARENA_TEST_FIELD").unwrap()),
        returned.to_string(),
    )
    .unwrap();
    for b in &a.history {
        assert_eq!(
            fight(&a.content, &b.a, &b.b, b.seed, Log::Full).winner,
            b.winner
        );
        assert_eq!(b.engine.len(), 64);
        assert_eq!(b.rules, a.content.rules_version);
        assert_eq!(b.content, a.content.fingerprint());
    }
}

#[test]
#[ignore = "walk.sh supplies the generated field"]
fn losses_and_draws_end_challenges_without_a_title() {
    let mut a = arena();
    for (id, outcome) in [(1, Winner::B), (2, Winner::Draw)] {
        let (shop, _) = arrive(&mut a, id, 3, outcome);
        let end = send(&mut a, id, 0, command(&shop, true));
        assert_eq!(end["battle"]["winner"], json!(outcome));
        assert_eq!(end["run"]["over"], true);
        assert_eq!(end["run"]["won"], false);
        assert_eq!(end["board"], shop["board"]);
    }
}

#[test]
#[ignore = "walk.sh supplies the generated field"]
fn stack_only_levels_and_fusion_requires_both_fights() {
    let mut a = arena();
    let mut stacked = false;
    let mut fused = false;
    for id in 1..=64 {
        send(&mut a, id, id as u32, json!({}));
        send(
            &mut a,
            id,
            0,
            json!({"revision":0,"action":{"Buy":{"offer":0,"place":0}}}),
        );
        let v = send(&mut a, id, 7, json!({"revision":1,"action":"StartFight"}));
        let base = &a.guests[&id].run.team[0];
        let offers = &a.guests[&id].run.offers;
        if !stacked
            && let Some(i) = offers
                .iter()
                .position(|o| o.as_ref().unwrap().unit.nodes[0].ability == base.nodes[0].ability)
        {
            let mut expected = base.clone();
            expected.nodes[0].level += offers[i].as_ref().unwrap().unit.nodes[0].level;
            let after = send(
                &mut a,
                id,
                0,
                json!({"revision":2,"action":{"BuyAndStack":{"offer":i,"into":0}}}),
            );
            assert_eq!(after["run"]["team"], json!([expected]));
            stacked = true;
        } else if !fused
            && let Some(i) = offers.iter().position(|o| {
                let mut unit = o.as_ref().unwrap().unit.clone();
                unit.battles = 1;
                can_fuse(&a.content, base, &unit)
            })
        {
            assert_eq!(v["run"]["team"][0]["battles"], 1);
            let before = send(
                &mut a,
                id,
                0,
                json!({"revision":2,"action":{"Buy":{"offer":i,"place":1}}}),
            );
            for from in [0, 1] {
                let req = json!({"guest":id,"entropy":0,"revision":3,"action":{"Fuse":{"from":from,"into":1-from}}});
                assert!(a.handle(serde_json::from_value(req).unwrap()).is_err());
                assert_eq!(send(&mut a, id, 0, json!({})), before);
            }
            send(&mut a, id, 7, json!({"revision":3,"action":"StartFight"}));
            let preview = send(
                &mut a,
                id,
                0,
                json!({"revision":4,"action":{"Fuse":{"from":1,"into":0}}}),
            );
            let saved = &preview["run"]["fusion"]["before"];
            assert!(saved.is_object());
            for key in ["seed", "rng", "opponent"] {
                assert!(saved.get(key).is_none());
            }
            fused = true;
        }
        if stacked && fused {
            return;
        }
    }
    panic!("missing shop case")
}

#[test]
#[ignore = "walk.sh supplies the generated field"]
fn local_replay_example() {
    // Offline only. Reproduce the actual three shops, including RNG consumed by
    // the first two fights. Do not feed a chosen seed into the shared arena.
    let (content, tower) = field();
    let c = &content;
    let mut run = Run::new(c, &tower, 4954);
    for (place, hero) in ["Bolla", "Keeper", "Nurse"].into_iter().enumerate() {
        let offer = if c.rules_version == 3 {
            run.offers
                .iter()
                .position(|o| o.as_ref().is_some_and(|o| o.unit.looks[0] == hero))
                .unwrap()
        } else {
            0
        };
        run.act(c, &tower, Action::Buy { offer, place }).unwrap();
        let left = run.team.clone();
        let right = run.opponent.team.clone();
        let f = run
            .act_with_log(c, &tower, Action::StartFight, Log::Full)
            .unwrap()
            .unwrap();
        if place == 2 {
            let sample = json!({
                "floor": 3, "a":left, "b":right, "seed":f.seed, "winner":f.winner,
                "rules": c.rules_version, "engine":option_env!("ARENA_ENGINE").unwrap(), "content":c.fingerprint()
            });
            let dir = env::var("ARENA_TEST_FIELD").unwrap();
            fs::write(format!("{dir}/sample.json"), sample.to_string()).unwrap();
            fs::write(
                format!("{dir}/trace.json"),
                serde_json::to_string(&f).unwrap(),
            )
            .unwrap();
        }
    }
}
