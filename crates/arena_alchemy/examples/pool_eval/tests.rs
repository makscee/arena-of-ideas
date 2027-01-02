use super::*;
use Action::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn content() -> Content {
    let mut v: Value =
        serde_json::from_str(include_str!("../../../../alchemy/first-pool/rules.json")).unwrap();
    // Fixed test pieces, independent of any proposed roster or search result.
    let rows = [
        ("guard", "start", "U", "shield", 4),
        ("striker", "strike", "R", "shot", 2),
        ("rest", "start", "U", "vitality", 4),
        ("echo", "ashield", "L", "shield", 2),
        ("burst", "start", "R", "shot", 2),
        ("weak", "esummon", "U", "split", 1),
        ("grow", "start", "U", "grow", 5),
        ("summon", "start", "U", "treant", 3),
        ("listener", "asummon", "U", "thorns", 2),
        ("empty", "start", "R", "siphon", 2),
        ("bait", "start", "U", "strength", 1),
    ];
    v["heroes"]=Value::Array(rows.into_iter().map(|(name,trigger,side,ability,level)| {
        let (p,hp) = if name=="weak" {(1,1)} else {(2,7)};
        json!({ "tier":1,"name":name,"p":p,"hp":hp,"trigger":trigger,"side":side,"ability":ability,"level":level })
    }).collect());
    Content::load_trial(&v.to_string()).unwrap()
}
fn unit(c: &Content, name: &str, id: u32) -> Unit {
    make(c, id, c.hero(name).unwrap())
}
fn position(c: &Content, t: &Tower, team: &[&str], offer: &str, gold: u32) -> Run {
    let mut r = Run::new(c, t, 999);
    r.team = team
        .iter()
        .enumerate()
        .map(|(i, name)| unit(c, name, 20 + i as u32))
        .collect();
    r.gold = gold;
    r.offers.fill(None);
    r.offers[0] = Some(Offer {
        unit: unit(c, offer, 1),
        frozen: false,
    });
    r.validate(c).unwrap();
    r
}
fn choose(c: &Content, t: &Tower, r: &Run) -> Vec<Action> {
    field::shopper(c, "careful", t, 1, r.floor).next(visible(r))
}
fn apply(c: &Content, t: &Tower, r: &mut Run, actions: Vec<Action>) {
    for a in actions {
        assert!(r.legal_actions(c).contains(&a), "{a:?}");
        r.act(c, t, a).unwrap();
        r.validate(c).unwrap();
    }
}

#[test]
fn stacking_only_raises_the_matching_level() {
    let c = content();
    let t = Tower::placeholder(&c);
    let mut r = position(&c, &t, &["striker"], "burst", c.stack);
    let a = choose(&c, &t, &r);
    assert_eq!(a, [BuyAndStack { offer: 0, into: 0 }]);
    let mut expected = r.team[0].clone();
    expected.nodes[0].level += 2;
    apply(&c, &t, &mut r, a);
    assert_eq!(r.team, [expected]);
}

#[test]
fn bench_waits_for_a_place_and_gets_no_battle() {
    let c = content();
    let t = Tower::placeholder(&c);
    let mut r = position(
        &c,
        &t,
        &["guard", "grow", "summon", "bait", "striker"],
        "rest",
        c.cost,
    );
    let a = choose(&c, &t, &r);
    assert_eq!(
        a,
        [Buy {
            offer: 0,
            place: BENCH
        }]
    );
    apply(&c, &t, &mut r, a);
    apply(&c, &t, &mut r, vec![StartFight, Sell { unit: 4 }]);
    assert_eq!(r.at(BENCH).unwrap().battles, 0);
    let a = choose(&c, &t, &r);
    assert_eq!(a, [Reorder { from: BENCH, to: 4 }]);
    apply(&c, &t, &mut r, a);
    assert!(!can_fuse(&c, &r.team[0], &r.team[4]));
}

#[test]
fn freeze_a_good_row_or_pay_to_replace_a_weak_one() {
    let c = content();
    let t = Tower::placeholder(&c);
    let mut r = position(&c, &t, &["striker"], "guard", 1);
    let a = choose(&c, &t, &r);
    assert!(a.contains(&Freeze { offer: 0 }));
    apply(&c, &t, &mut r, a);
    assert_eq!(r.offers[0].as_ref().unwrap().unit.looks, ["guard"]);
    let mut r = position(&c, &t, &[], "weak", 4);
    let previous = r.opponent.clone();
    let a = choose(&c, &t, &r);
    assert_eq!(a, [Reroll]);
    apply(&c, &t, &mut r, a);
    assert_eq!(r.gold, 3);
    assert_eq!(r.opponent, previous);
}

#[test]
fn wait_then_keep_strike_and_repair_a_friendly_shot() {
    let c = content();
    let t = Tower::placeholder(&c);
    let mut r = position(&c, &t, &["guard", "striker", "guard"], "weak", 3);
    let mut bot = field::shopper(&c, "strike_shield", &t, 0, 1);
    assert!(
        !bot.next(visible(&r))
            .iter()
            .any(|a| matches!(a, Fuse { .. }))
    );
    apply(&c, &t, &mut r, vec![StartFight]);
    let a = bot.next(visible(&r));
    assert!(a.contains(&SwapTrigger), "{a:?}");
    apply(&c, &t, &mut r, a);
    assert!(
        r.team
            .iter()
            .any(|u| u.trigger == Trigger::Strike && u.nodes.len() == 2)
    );
    let mut r = position(&c, &t, &["guard", "striker"], "weak", 0);
    apply(
        &c,
        &t,
        &mut r,
        vec![MoveAbility {
            unit: 1,
            key: 21,
            to: Place::Arrow {
                from: None,
                dir: Side::Up,
            },
        }],
    );
    let a = choose(&c, &t, &r);
    assert!(a.iter().any(|a| matches!(a, MoveAbility { .. })));
    assert!(a.iter().any(|a| matches!(a, Reorder { .. })));
    apply(&c, &t, &mut r, a);
    assert_eq!(r.team[0].trigger, Trigger::Strike);
    assert_eq!(r.team[0].nodes[0].dir, Side::Right);
}

#[test]
fn public_decisions_ignore_enemy_and_future_randomness() {
    let c = content();
    let t = Tower::placeholder(&c);
    let a = Run::new(&c, &t, 72);
    let mut b = a.clone();
    b.seed = 15;
    b.rng = Rng(12);
    b.opponent = t.champion().clone();
    for p in shop::NAMES {
        let pick = |r: &Run| field::shopper(&c, p, &t, 6, 1).next(visible(r));
        assert_eq!(pick(&a), pick(&b), "{p}");
    }
}

fn second_playtest() -> Content {
    let mut rules: Value = serde_json::from_str(include_str!(
        "../../../../alchemy/second-playtest/rules.json"
    ))
    .unwrap();
    let mut release: Value = serde_json::from_str(include_str!(
        "../../../../alchemy/first-pool/frozen/weave-90.json"
    ))
    .unwrap();
    rules["heroes"] = release["heroes"].take();
    Content::load_trial(&rules.to_string()).unwrap()
}

#[test]
fn v3_reserve_survives_the_sale_and_ally_death_gets_a_battle() {
    let c = second_playtest();
    let t = Tower::placeholder(&c);
    let mut r = position(
        &c,
        &t,
        &["Fighter", "Fungoid", "Passer", "Bolla", "Injector"],
        "Famine",
        c.cost - c.sell,
    );
    r.bench = vec![Some(unit(&c, "Keeper", 30)), Some(unit(&c, "Spore", 31))];
    let actions = field::shopper(&c, "ally_death", &t, 1, r.floor).next(visible(&r));
    assert!(matches!(
        actions.as_slice(),
        [Sell { .. }, Buy { .. }, Reorder { .. }]
    ));
    apply(&c, &t, &mut r, actions);
    assert_eq!(r.gold, 0);
    assert_eq!(r.team.last().unwrap().trigger, Trigger::Adeath);
    assert_eq!(r.at(BENCH).unwrap().id, 31);
    assert_eq!(r.at(BENCH + 1).unwrap().id, 30);
    apply(&c, &t, &mut r, vec![StartFight]);
    assert_eq!(r.team.last().unwrap().battles, 1);
    assert!(r.bench.iter().flatten().all(|u| u.battles == 0));
}

#[test]
fn v3_a_spare_roll_can_find_a_freeze_and_never_reveals_the_enemy() {
    let c = second_playtest();
    let t = Tower::placeholder(&c);
    let mut r = position(&c, &t, &["Passer"], "Sensor", c.reroll);
    r.offers.fill(None);
    assert_eq!(choose(&c, &t, &r), [Reroll]);
    r.offers[1] = Some(Offer {
        unit: unit(&c, "Famine", 2),
        frozen: false,
    });
    let mut hidden = r.clone();
    hidden.opponent = t.champion().clone();
    hidden.rng = Rng(87);
    for policy in shop::NAMES {
        let next = |r: &Run| field::shopper(&c, policy, &t, 1, r.floor).next(visible(r));
        assert_eq!(next(&r), next(&hidden), "{policy}");
    }
    let actions = field::shopper(&c, "ally_death", &t, 1, r.floor).next(visible(&r));
    assert!(actions.contains(&Freeze { offer: 1 }));
    apply(&c, &t, &mut r, actions);
    assert_eq!(r.gold, 6);
    assert_eq!(r.offers[1].as_ref().unwrap().unit.id, 2);
    assert!(!r.offers[1].as_ref().unwrap().frozen);
}

#[test]
fn actual_change_and_matched_win_credit() {
    let c = content();
    let t = Tower::placeholder(&c);
    let score = |first: &str, second: &str, stack: bool| {
        let mut r = position(&c, &t, &[], first, 6);
        r.offers[1] = Some(Offer {
            unit: unit(&c, second, 2),
            frozen: false,
        });
        let mut h = History::default();
        let mut access = Access::default();
        let buy = if stack {
            BuyAndStack { offer: 1, into: 0 }
        } else {
            Buy { offer: 1, place: 1 }
        };
        for a in [Buy { offer: 0, place: 0 }, buy] {
            access.before(&c, &mut h, &r, &a);
            apply(&c, &t, &mut r, vec![a]);
        }
        let mut foe = unit(&c, "bait", 3);
        // A 2-power strike plus the stacked 4 shot wins immediately. A
        // 2 shot instead leaves the foe alive for a second, lethal strike.
        foe.hp = 5;
        foe.p = 3;
        let team = [foe];
        let f = fight(&c, &r.team, &team, 0, Log::Full);
        let mut floor = Floor::observe(1, access, &h, &f, &r.team);
        floor.credit(&mut c.clone(), &h, &r.team, &team);
        serde_json::to_value(floor).unwrap()
    };
    let win = score("burst", "striker", true);
    assert_eq!(win["decisive"], json!(["burst"]));
    assert_eq!(win["decisive_donors"], json!(["striker"]));
    let wake = score("guard", "echo", false);
    assert_eq!(wake["pair"], true);
    assert_eq!(wake["wake_pair"], true);
    assert_eq!(wake["chain_pair"], false);
    assert_eq!(wake["links"][1]["wakes"]["shield"], 1);
    let miss = score("empty", "guard", false);
    assert_eq!(miss["pair"], false);
    assert_eq!(miss["contributed"], json!(["guard"]));
}

#[test]
fn a_shot_canceled_by_sacrifice_does_not_count_as_damage() {
    let c = content();
    let t = Tower::placeholder(&c);
    let mut r = position(&c, &t, &[], "burst", c.cost);
    let mut h = History::default();
    let mut access = Access::default();
    let buy = Buy { offer: 0, place: 0 };
    access.before(&c, &mut h, &r, &buy);
    apply(&c, &t, &mut r, vec![buy]);
    let mut cannon = unit(&c, "burst", 10);
    cannon.nodes[0].ability = Ability::Bone;
    let foes = [cannon, unit(&c, "bait", 11)];
    let f = (0..32)
        .map(|s| fight(&c, &r.team, &foes, s, Log::Full))
        .find(|f| {
            f.events.iter().any(|e| {
                matches!(&e.kind,EventKind::Node{unit,targets,..}
        if unit=="A1" && targets.iter().any(|x|x.unit=="B2"))
            })
        })
        .unwrap();
    assert!(
        f.events
            .iter()
            .any(|e| matches!(&e.kind, EventKind::Node{sacrifice:Some(x),..} if x=="B2"))
    );
    let report = serde_json::to_value(Floor::observe(1, access, &h, &f, &r.team)).unwrap();
    assert_eq!(report["links"], json!([]));
}

#[test]
fn independent_growth_common_pairing_and_exact_replay() {
    let c = content();
    let root = env::temp_dir().join(format!("pool-eval-test-{}", std::process::id()));
    fs::create_dir_all(root.join("copy")).unwrap();
    let a = Field::load(c.clone(), &root, 83456, None).unwrap();
    let file = root.join("tower.json");
    let b = Field::load(c.clone(), &root.join("copy"), 83456, Some(&file)).unwrap();
    assert_eq!(
        fs::read(&file).unwrap(),
        fs::read(root.join("copy/tower.json")).unwrap()
    );
    assert!(Field::load(c.clone(), &root, 83457, None).is_err());
    let mut trial = c.clone();
    let mut actions = BTreeSet::new();
    for p in shop::NAMES {
        let r = evaluate(&a, &mut trial, 0, p);
        let paired = evaluate(&b, &mut trial, 0, p);
        assert_eq!(r.actions, paired.actions);
        assert_eq!(r.opponents, paired.opponents);
        let (t, _) = a.route(0);
        let mut replay = Run::new(&c, &t, r.seed);
        for action in &r.actions {
            actions.insert(serde_json::to_string(action).unwrap());
            assert!(replay.legal_actions(&c).contains(action), "{p} {action:?}");
            replay
                .act_with_log(&c, &t, action.clone(), Log::Result)
                .unwrap();
        }
        assert_eq!(replay, Run::replay(&c, &t, r.seed, &r.actions).unwrap());
        assert_eq!(replay.team, r.team);
        assert_eq!(
            (replay.won, replay.losses, replay.floor),
            (r.won, r.losses, r.floor)
        );
        for floor in paired.floors {
            let count = if matches!(floor.floor, 5 | 8 | 10) {
                4
            } else {
                0
            };
            assert_eq!(floor.common.len(), count);
            assert!(floor.common.iter().all(|trial| trial.seed % 2 == 0));
        }
    }
    assert!(actions.iter().any(|a| a.contains("Fuse")));
    assert_eq!(trial, c);
    fs::remove_dir_all(root).unwrap();
}
