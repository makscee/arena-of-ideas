use super::*;

fn unit(c: &Content, key: u32, name: &str) -> Unit {
    let mut u = make(c, key, c.hero(name).unwrap());
    u.battles = 1;
    u
}

#[test]
fn disabling_one_node_keeps_its_child_and_the_enemy_with_the_same_key() {
    let mut c = Content::default();
    let mut u = unit(&c, 1, "Keeper");
    let g = unit(&c, 2, "Gaffer");
    u.nodes.push(Node {
        parent: 0,
        dir: Side::Right,
        ..g.nodes[0]
    });
    u.looks.extend(g.looks);
    u.validate(&c).unwrap();
    c.law.probe.omit_node = Some(1);
    let enemy = unit(&c, 1, "Keeper");
    let f = fight(&c, &[u], &[enemy], 13, Log::Full);
    let node = |id: &str, which| {
        f.events.iter().any(|e|matches!(&e.kind,EventKind::Node{unit,ability,fizzle:false,..} if unit==id && *ability==which))
    };
    assert!(!node("A1", Ability::Shield));
    assert!(node("B1", Ability::Shield));
    assert!(node("A1", Ability::Split));
    assert!(
        serde_json::to_value(c).unwrap()["law"]["probe"]
            .get("omit_node")
            .is_none()
    );
}

#[test]
fn opposite_branches_share_the_hidden_draw_even_after_rerolls() {
    let c = Content::default();
    let t = Tower::default();
    let quiet = quiet_slot(&c);
    let s = Study {
        content: &c,
        practice: &t,
        test: &t,
        check: &t,
        quiet,
    };
    let mut snap = observe(&c, &t, 347, false, true).remove(2);
    let work = Job {
        index: 2,
        slot: 0,
        peer: "Keeper".into(),
        seed: 8,
        arms: vec![],
        reps: 1,
        quick: true,
        short: false,
        story: true,
        trace: false,
        stat_factor: None,
        panel: 4,
    };
    let draws = futures(123, 10);
    let a = s.play(&snap, &work, Arm::Buy, &draws).unwrap();
    let pass = s.play(&snap, &work, Arm::Pass, &draws).unwrap();
    let blank = s.play(&snap, &work, Arm::Blank, &draws).unwrap();
    let muted = s.play(&snap, &work, Arm::NoAbility, &draws).unwrap();
    let hold = s.play(&snap, &work, Arm::Hold, &draws).unwrap();
    let shell = s.play(&snap, &work, Arm::HoldBlank, &draws).unwrap();
    for x in [&hold, &shell] {
        assert_eq!(serde_json::to_value(x).unwrap()["turns"][0]["field"], true);
        assert_eq!(x.stories[0]["enemy"], pass.stories[0]["enemy"]);
        assert_eq!(x.stories[0]["seed"], pass.stories[0]["seed"]);
    }
    for x in [&blank, &muted, &shell] {
        assert!(
            serde_json::to_value(x).unwrap()["turns"]
                .as_array()
                .unwrap()
                .iter()
                .all(|t| t["work"] == false)
        );
    }
    for (x, y) in a.stories.iter().zip(&pass.stories) {
        assert_eq!(x["enemy"], y["enemy"]);
        assert_eq!(x["seed"], y["seed"]);
        assert_eq!(x["floor"], y["floor"]);
    }
    snap.run.opponent = t.champion().clone();
    snap.run.rng = Rng(7);
    let again = s.play(&snap, &work, Arm::Buy, &draws).unwrap();
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(again).unwrap()
    );
}

#[test]
fn new_recruits_are_fielded_with_no_battle_credit() {
    let c = Content::default();
    let t = Tower::default();
    let mut s = observe(&c, &t, 719, false, true).remove(3);
    s.run.team = (0..5).map(|i| unit(&c, 9000 + i, "Planter")).collect();
    let key = s.run.offers[0].as_ref().unwrap().unit.id;
    let steps = s.bot.field(&c, &t, &s.run, 0, false).unwrap();
    for a in steps {
        s.run.act(&c, &t, a).unwrap();
    }
    let new = s.run.team.iter().find(|u| u.id == key).unwrap();
    assert_eq!(new.battles, 0);
    assert!(s.run.team.iter().all(|u| !can_fuse(&c, new, u)));
}

#[test]
fn same_word_from_another_donor_does_not_restore_credit() {
    let c = Content::default();
    let t = Tower::default();
    let mut r = Run::new(&c, &t, 347);
    r.team = vec![unit(&c, 701, "Keeper"), unit(&c, 702, "Gaffer")];
    r.act(&c, &t, Action::Fuse { from: 1, into: 0 }).unwrap();
    assert_eq!(at_seal(&r, 701, Some(Trigger::Start)), None);
    r.act(&c, &t, Action::Cancel).unwrap();
    r.team[0].trigger = Trigger::X23;
    let v = muted(&c, Trigger::X23, Trigger::Start);
    r.act(&v, &t, Action::Fuse { from: 0, into: 1 }).unwrap();
    assert_eq!(r.at(0).unwrap().trigger, Trigger::Start);
    assert_eq!(at_seal(&r, 701, None), None);
    assert_eq!(at_seal(&r, 702, Some(Trigger::Start)), Some(Trigger::Start));
    r.act(&v, &t, Action::SwapTrigger).unwrap();
    assert_eq!(at_seal(&r, 702, Some(Trigger::Start)), None);
}

#[test]
fn stacking_transfers_the_levels_and_no_trigger_credit() {
    let c = Content::default();
    let t = Tower::default();
    let mut r = Run::new(&c, &t, 347);
    r.team = vec![unit(&c, 703, "Keeper"), unit(&c, 704, "Guardian")];
    let place = BENCH;
    r.bench[0] = Some(unit(&c, 705, "Protector"));
    let offered = make(&c, 706, c.hero("Keeper").unwrap());
    r.offers[0].as_mut().unwrap().unit = offered;
    let mut k = 706;
    for (a, expected) in [
        (
            Action::BuyAndStack {
                offer: 0,
                into: place,
            },
            705,
        ),
        (
            Action::Stack {
                from: place,
                into: 1,
            },
            704,
        ),
        (Action::Stack { from: 1, into: 0 }, 703),
    ] {
        follow_levels(&r, &a, &mut k);
        r.act(&c, &t, a).unwrap();
        assert_eq!(k, expected);
    }
    assert_eq!(r.team[0].nodes[0].level, 3 + 5 + 8 + 3);
    assert_eq!(r.team[0].trigger, Trigger::Start);
    assert!(!r.team[0].nodes.iter().any(|n| n.key == 706));
}
#[test]
fn shopper_can_upgrade_a_reserve_when_there_is_no_field_target() {
    let c = Content::default();
    let t = Tower::default();
    let mut r = Run::new(&c, &t, 18);
    r.bench[0] = Some(unit(&c, 701, "Keeper"));
    r.offers[0].as_mut().unwrap().unit = make(&c, 702, c.hero("Guardian").unwrap());
    let bot = Shopper::new(18, false, true);
    assert_eq!(
        bot.field(&c, &t, &r, 0, true),
        Some(vec![Action::BuyAndStack {
            offer: 0,
            into: BENCH
        }])
    );
}

#[test]
fn one_supplier_control_honours_the_source_and_does_not_change_live_content() {
    let mut c = Content::default();
    let first = unit(&c, 710, "Keeper");
    let listener = unit(&c, 711, "Guardian");
    let foe = unit(&c, 712, "Rat");
    let team = [first, listener];
    let foes = [foe];
    let plain = serde_json::to_string(&c).unwrap();
    c.law.probe.count_nodes = true;
    let run = |x: &Content| fight(x, &team, &foes, 24, Log::Full);
    let normal = run(&c);
    assert!(normal.stats[1].completed_nodes > 0);
    c.law.probe.limit_sources = Some((1, 1));
    assert_eq!(normal, run(&c));
    c.law.probe.limit_sources = Some((1, 2));
    let blocked = run(&c);
    assert_eq!(blocked.stats[1].triggers, 0);
    assert_eq!(blocked.stats[1].completed_nodes, 0);
    assert!(blocked.stats[0].completed_nodes > 0);
    assert_eq!(serde_json::to_string(&c).unwrap(), plain);
}
#[test]
fn completed_node_counter_agrees_with_logged_actions() {
    let mut c = Content::default();
    c.law.probe.count_nodes = true;
    let t = Tower::default();
    for enemy in t.floors.iter().flat_map(|x| x.iter().take(1)) {
        let f = fight(&c, &enemy.team, &enemy.team, 347, Log::Full);
        let short = fight(&c, &enemy.team, &enemy.team, 347, Log::Result);
        assert_eq!(short.stats, f.stats);
        let completed = f
            .events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Node { fizzle: false, .. }))
            .count();
        assert_eq!(
            completed as u32,
            short.stats.iter().map(|s| s.completed_nodes).sum::<u32>()
        );
    }
}
