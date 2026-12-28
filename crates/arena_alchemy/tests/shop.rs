use arena_alchemy::{Action::*, *};

fn hero(c: &Content, name: &str, id: u32) -> Unit {
    make(c, id, c.hero(name).unwrap())
}
fn veteran(c: &Content, name: &str, id: u32) -> Unit {
    Unit {
        battles: 1,
        ..hero(c, name, id)
    }
}
fn shop() -> (Content, Tower, Run) {
    let c = Content::default();
    let t = Tower::default();
    let mut r = Run::new(&c, &t, 1);
    for (i, name) in ["Fighter", "Keeper", "Guardian"].into_iter().enumerate() {
        r.offers[i].as_mut().unwrap().unit = hero(&c, name, i as u32 + 1)
    }
    (c, t, r)
}
#[test]
fn cancel_restores_both_units_and_moves_persist() {
    let (c, t, mut r) = shop();
    r.team = vec![veteran(&c, "Fighter", 1), veteran(&c, "Keeper", 2)];
    r.offers[0] = None;
    r.offers[1] = None;
    let before = r.clone();
    r.act(&c, &t, Fuse { from: 1, into: 0 }).unwrap();
    let original = r.clone();
    for a in [
        Reroll,
        Sell { unit: 0 },
        StartFight,
        Freeze { offer: 2 },
        MoveAbility {
            unit: 0,
            key: 17,
            to: Place::Before(1),
        },
    ] {
        assert!(r.act(&c, &t, a).is_err());
        assert_eq!(r, original)
    }
    let right = Place::Arrow {
        from: None,
        dir: Side::Right,
    };
    r.act(
        &c,
        &t,
        MoveAbility {
            unit: 0,
            key: 2,
            to: right,
        },
    )
    .unwrap();
    let fighter_trig = c.hero("Fighter").unwrap().trigger;
    for trigger in [Trigger::Start, fighter_trig] {
        r.act(&c, &t, SwapTrigger).unwrap();
        assert_eq!(r.team[0].trigger, trigger);
        let n = r.team[0].nodes.iter().find(|x| x.key == 2).unwrap();
        assert_eq!((n.parent, n.dir), (-1, Side::Right))
    }
    let mut restored: Run = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    restored.act(&c, &t, Cancel).unwrap();
    assert_eq!(restored, before);
    r.act(&c, &t, Seal).unwrap();
    assert!(r.fusion.is_none());
    let exp_p = c.hero("Fighter").unwrap().p + c.hero("Keeper").unwrap().p;
    let exp_hp = c.hero("Fighter").unwrap().hp + c.hero("Keeper").unwrap().hp;
    assert_eq!((r.team[0].p, r.team[0].hp), (exp_p, exp_hp));
}
#[test]
fn colour_stack_waiting_and_caps() {
    let (c, t, mut r) = shop();
    let a = hero(&c, "Keeper", 1);
    let b = hero(&c, "Guardian", 2);
    let d = hero(&c, "Sexton", 3);
    assert!(!can_fuse(&c, &a, &d));
    assert!(stack(&a, &d).is_err());
    let stacked = stack(&a, &b).unwrap();
    assert_eq!(
        (stacked.p, stacked.hp, stacked.nodes[0].level),
        (a.p, a.hp, a.nodes[0].level + b.nodes[0].level)
    );
    assert_eq!(stacked.looks, a.looks);
    let mut big = b.clone();
    big.nodes[0].level = CAP;
    let a = Unit {
        p: CAP,
        hp: CAP,
        ..a
    };
    let capped = stack(&a, &big).unwrap();
    assert_eq!(
        (capped.p, capped.hp, capped.nodes[0].level),
        (CAP, CAP, CAP)
    );
    r.gold = 6;
    r.act(&c, &t, Buy { offer: 1, place: 0 }).unwrap();
    r.act(&c, &t, Buy { offer: 0, place: 1 }).unwrap();
    let combine = Fuse { from: 0, into: 1 };
    assert!(r.act(&c, &t, combine.clone()).is_err());
    r.act(&c, &t, StartFight).unwrap();
    r.act(&c, &t, combine).unwrap();
    assert_eq!(r.fusion.as_ref().unwrap().unit, 0);
    assert!(stack(&a, &r.team[0]).is_err());
    r.act(&c, &t, Cancel).unwrap();
    assert_eq!(r.team.len(), 2);
}
#[test]
fn reach_and_insert_before_preserve_identity() {
    let (c, _, _) = shop();
    let a = veteran(&c, "Caster", 1);
    let b = veteran(&c, "Injector", 2);
    let f = fuse(&c, &a, &b, a.trigger).unwrap();
    let v = f.view(&c);
    assert_eq!(v.nodes[1].reach.says, "same");
    assert_eq!(v.nodes[1].reach.whom, "that enemy");
    let moved = f.move_ability(&c, 2, Place::Before(1)).unwrap();
    assert_eq!(moved.nodes[0].key, 2);
    assert_eq!(moved.nodes[1].parent, 0);
    assert_eq!(moved.view(&c).spots, vec![[1, 0], [2, 0]]);
    let mut summon = hero(&c, "Booster", 3);
    summon.trigger = Trigger::Asummon;
    assert!(summon.view(&c).nodes[0].reach.fresh);
    let u = hero(&c, "Keeper", 4);
    let mut other = hero(&c, "Guardian", 5);
    other.trigger = Trigger::Ashield;
    let link = &links(&c, &[u, other])[0];
    assert_eq!((link.from, link.node, link.to), (4, 4, 5))
}
#[test]
fn a_heal_is_a_sure_link() {
    let (c, _, _) = shop();
    let mut hears = hero(&c, "Fighter", 2);
    hears.trigger = Trigger::Ahp;
    let team = [hero(&c, "Nurse", 1), hears];
    let all = links(&c, &team);
    let l = all.iter().find(|l| l.from == 1).unwrap();
    assert_eq!((l.to, l.trigger, l.maybe), (2, Trigger::Ahp, false))
}
#[test]
fn gaps_carry_freeze_tier_and_lives() {
    let (c, t, mut r) = shop();
    let old = r.offers.clone();
    r.act(&c, &t, Buy { offer: 1, place: 0 }).unwrap();
    assert!(r.offers[1].is_none());
    assert_eq!(r.offers[0], old[0]);
    r.act(&c, &t, Freeze { offer: 0 }).unwrap();
    r.act(&c, &t, Reroll).unwrap();
    assert!(r.offers[1].is_some());
    assert_eq!(r.offers[0].as_ref().unwrap().unit.id, 1);
    r.act(&c, &t, Sell { unit: 0 }).unwrap();
    assert_eq!(r.gold, 1);
    r.act(&c, &t, StartFight).unwrap();
    assert_eq!(r.offers[0], old[0]);
    assert_eq!((r.floor, r.gold, r.lives), (2, 1 + c.income(2), 3));
    for _ in 0..3 {
        r.act(&c, &t, StartFight).unwrap();
    }
    assert_eq!((r.floor, r.lives, r.offers.len()), (4, 0, c.offer_count(4)));
    assert!(r.over && !r.won);
    assert_eq!(
        c.tiers.iter().map(|&f| c.tier(f)).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    assert_eq!(c.offer_count(7), 5)
}
#[test]
fn champion_draw_and_promotion() {
    let (mut c, _, _) = shop();
    c.floors = 1;
    let mut t = Tower::placeholder(&c);
    let mut u = hero(&c, "Fighter", 5);
    u.hp = 1;
    u.p = 1;
    t.floors[0][0].team = vec![u.clone()];
    let json = serde_json::to_string(&t).unwrap();
    assert_eq!(Tower::load(&c, &json).unwrap(), t);
    let mut r = Run::new(&c, &t, 1);
    r.team.push(u);
    let mut win = r.clone();
    win.team[0].hp = 2;
    assert_eq!(
        r.act(&c, &t, StartFight).unwrap().unwrap().winner,
        Winner::Draw
    );
    assert_eq!(r.lives, 3);
    assert!(r.over && !r.won);
    assert!(t.promote(&c, &r, "test").is_err());
    win.act(&c, &t, StartFight).unwrap();
    assert!(win.won);
    t.promote(&c, &win, "test").unwrap();
    assert_eq!(t.floors.len(), 2);
    assert_eq!(t.champion().team, win.team);
    assert_eq!(t.champion().origin.wins, 1);
    let mut next = Run::new(&c, &t, 2);
    next.act(&c, &t, StartFight).unwrap();
    assert_eq!(next.opponent, *t.champion());
    assert!(!next.over)
}
#[test]
fn invalid_data_and_actions_are_rejected() {
    let (mut c, t, mut r) = shop();
    let before = r.clone();
    for a in [
        Seal,
        Cancel,
        SwapTrigger,
        Buy { offer: 0, place: 1 },
        Freeze { offer: 3 },
        Fuse { from: 0, into: 1 },
        Sell { unit: 0 },
        BuyAndStack { offer: 0, into: 0 },
    ] {
        assert!(r.act(&c, &t, a).is_err());
        assert_eq!(r, before)
    }
    assert!(Tower::load(&c, r#"{"floors":[[]]}"#).is_err());
    c.heroes[0].side = Side::Left;
    assert!(
        Content::load(&serde_json::to_string(&c).unwrap())
            .unwrap_err()
            .contains("Fighter")
    );
    c.heroes[0].side = Side::Up;
    c.fatigue_percent = 0;
    assert!(c.validate().is_err());
}
#[test]
fn four_abilities_and_shop_stacking() {
    let (c, t, mut r) = shop();
    r.act(&c, &t, Buy { offer: 1, place: 0 }).unwrap();
    // One hero and a reroll is all the first floor pays for, and a level costs less than a hero.
    assert!(r.act(&c, &t, BuyAndStack { offer: 2, into: 0 }).is_err());
    r.gold = 2;
    assert!(r.act(&c, &t, Buy { offer: 2, place: 0 }).is_err());
    r.act(&c, &t, BuyAndStack { offer: 2, into: 0 }).unwrap();
    assert_eq!(r.gold, 0);
    assert_eq!(
        r.team[0].nodes[0].level,
        c.hero("Keeper").unwrap().level + c.hero("Guardian").unwrap().level
    );
    let mut base = r.team[0].clone();
    let extra_names = ["Fighter", "Caster", "Injector", "Sensor"];
    for (i, name) in extra_names.iter().take(c.max_abilities - 1).enumerate() {
        let mut u = hero(&c, name, i as u32 + 10);
        base.battles = 1;
        u.battles = 1;
        base = fuse(&c, &base, &u, base.trigger).unwrap();
    }
    let mut extra = hero(&c, extra_names[c.max_abilities - 1], 90);
    extra.battles = 1;
    base.battles = 1;
    assert_eq!(base.nodes.len(), c.max_abilities);
    assert!(!can_fuse(&c, &base, &extra));
    let more = Content {
        max_abilities: c.max_abilities + 1,
        ..c
    };
    assert!(can_fuse(&more, &base, &extra));
}

#[test]
fn a_banked_life_comes_back_with_a_win() {
    // Floors anybody strong walks through, so this doesn't lean on the shipped teams.
    let (c, _, mut r) = shop();
    let easy = Opponent {
        team: vec![Unit {
            p: 1,
            hp: 1,
            ..hero(&c, "Fighter", 1)
        }],
        origin: r.opponent.origin.clone(),
    };
    let t = Tower {
        floors: vec![vec![easy.clone()]; 10],
    };
    r.opponent = easy;
    r.team = vec![Unit {
        p: CAP,
        hp: CAP,
        ..hero(&c, "Fighter", 1)
    }];
    let mut lose = r.clone();
    lose.team.clear();
    // One loss, then nothing but wins: the life of floor 5 returns with the win on floor 5.
    lose.act(&c, &t, StartFight).unwrap();
    lose.team = r.team.clone();
    for (floor, lives, spare) in [(3, 3, 0), (4, 3, 0), (5, 3, 1), (6, 4, 0)] {
        lose.act(&c, &t, StartFight).unwrap();
        assert_eq!((lose.floor, lose.lives, lose.spare), (floor, lives, spare));
        lose.validate(&c).unwrap();
    }
    // Nothing missing: it stays banked.
    for _ in 0..5 {
        r.act(&c, &t, StartFight).unwrap();
        r.validate(&c).unwrap();
    }
    assert_eq!((r.floor, r.lives, r.spare), (6, 4, 1));
}

#[test]
fn shipped_openings_are_single_unmodified_starters() {
    let c = Content::default();
    let t = Tower::default();
    let mut missing: std::collections::BTreeSet<_> = c
        .heroes
        .iter()
        .filter(|hero| hero.tier == 1)
        .map(|hero| &hero.name)
        .collect();
    for foe in &t.floors[0] {
        assert_eq!(foe.team.len(), 1);
        let unit = &foe.team[0];
        let h = c.hero(&unit.looks[0]).unwrap();
        assert!(missing.remove(&h.name), "unexpected or duplicate starter");
        let mut expected = make(&c, unit.id, h);
        expected.battles = 1;
        assert_eq!(*unit, expected);
    }
    assert!(missing.is_empty(), "missing starters: {missing:?}");
}
