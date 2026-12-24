use arena::{
    duel::Unit,
    fusion::FusionChoice,
    run::{Fight, Floor, ResultKind, Run, Tower},
    shop::{Economy, Offer, Shop},
    tier_one::{HeroPool, hero},
};

const TRIAL: Economy = Economy {
    prices: [3; 5],
    starts: [1, 3, 5, 7, 9],
    weights: [1; 5],
};
fn offer(name: &str) -> Option<Offer> {
    Some(Offer {
        hero: hero(name),
        frozen: false,
    })
}
#[test]
fn normal_shop_freeze_income_family_and_tiers() {
    let mut s = Shop::new(1, TRIAL);
    for _ in 0..5 {
        assert!(s.reroll());
    }
    assert_eq!((s.gold, s.free, s.offers.len()), (5, 2, 3));
    s.offers[1] = offer("Fighter");
    s.offers[2] = offer("Syren");
    s.freeze(2);
    assert!(s.buy(1, None));
    assert!(!s.buy(1, None));
    assert!(!s.buy(2, Some(0)));
    for _ in 0..3 {
        assert!(s.reroll());
        assert_eq!(s.offers[0].as_ref().unwrap().hero.house, "Warriors");
    }
    assert_eq!((s.gold, s.free), (1, 0));
    s.advance();
    assert_eq!((s.gold, s.free), (6, 1));
    assert_eq!(s.offers[2].as_ref().unwrap().hero.name, "Syren");
    assert!(s.buy(2, None));
    assert_eq!(s.team[0].name(), "Syren");
    s.reorder(0, 1);
    s.sell(0);
    assert_eq!(s.gold, 4);
    for f in 3u8..=12 {
        let before = s.gold;
        s.advance();
        assert_eq!(
            s.gold - before,
            match f {
                3 => 5,
                4..=6 => 6,
                _ => 7,
            }
        );
        assert_eq!(
            s.offers.len(),
            match f {
                3 => 3,
                4..=6 => 4,
                7..=9 => 5,
                _ => 6,
            }
        );
        assert_eq!(
            s.eligible(false).map(|(h, _)| h.tier).max(),
            Some(f.div_ceil(2).min(5))
        );
    }
}
#[test]
fn stacking_and_checked_fusion() {
    let mut s = Shop::new(3, TRIAL);
    for name in ["Fighter", "Syren"] {
        s.offers = vec![offer(name), offer(name)];
        assert!(s.buy(0, None));
        assert!(s.buy(1, Some(0)));
        assert_eq!(s.team[0].lvl, 2);
        s.advance();
    }
    assert!(s.fuse(0, 0, FusionChoice::ALL[0]).is_err());
    let gold = s.gold;
    s.fuse(1, 0, FusionChoice::ALL[0]).unwrap();
    assert_eq!(s.team[0].name(), "Fighter+Syren");
    assert_eq!(s.gold, gold);
    assert!(!s.team[0].fusible());
    s.team.push(hero("Cursed").to_fused());
    assert!(s.stack(1, 0));
    s.offers[0] = offer("Fodder");
    assert!(s.buy(0, Some(0)));
    assert!(s.team[0].fusible());
}
fn tower(n: usize) -> Tower {
    let stub = vec![Unit::plain(0, 1, 1)];
    if n <= 1 {
        return Tower::new(vec![stub]);
    }
    let mut floors = vec![Floor {
        boss: None,
        challengers: vec![],
    }];
    for _ in 1..n {
        floors.push(Floor {
            boss: Some(stub.clone()),
            challengers: vec![stub.clone()],
        });
    }
    Tower::from_floors(vec![stub], floors)
}
fn player() -> Run {
    let mut run = Run::new(100, TRIAL);
    run.shop.team.push(hero("Cursed").to_fused());
    run
}
fn play(run: &mut Run, t: &mut Tower, boss: bool, outcome: ResultKind) {
    assert!(run.submit(t, boss).is_some());
    assert!(run.submit(t, boss).is_none());
    assert!(run.settle(t, outcome));
    assert!(!run.settle(t, outcome));
}
#[test]
fn loss_advances_once_recovery_banks_and_boss_is_terminal() {
    let mut t = tower(20);
    let mut r = player();
    play(&mut r, &mut t, false, ResultKind::Draw);
    assert_eq!((r.shop.floor, r.shop.gold, r.lives), (2, 10, 3));
    for _ in 0..3 {
        play(&mut r, &mut t, false, ResultKind::Win)
    }
    assert_eq!((r.shop.floor, r.recoveries, r.lives), (5, 1, 3));
    play(&mut r, &mut t, false, ResultKind::Loss);
    play(&mut r, &mut t, false, ResultKind::Win);
    assert_eq!((r.recoveries, r.lives), (0, 3));
    play(&mut r, &mut t, true, ResultKind::Loss);
    assert!(r.over());
    assert_eq!(r.shop.floor, 7);
    let mut r = player();
    for _ in 0..4 {
        play(&mut r, &mut t, false, ResultKind::Loss)
    }
    assert!(r.over());
    assert_eq!((r.shop.floor, r.lives), (4, 0));
}
#[test]
fn summit_grows_with_exact_snapshot_and_no_victory_shop() {
    let mut t = tower(20);
    let mut r = player();
    for _ in 1..20 {
        play(&mut r, &mut t, false, ResultKind::Win)
    }
    r.shop.team[0].add_xp(3);
    let gold = r.shop.gold;
    let ([winner, _], _) = r.submit(&mut t, false).unwrap();
    assert_eq!(r.fight(), Some(Fight::Champion));
    assert!(r.settle(&mut t, ResultKind::Win));
    assert!(r.over());
    assert_eq!((t.height(), r.shop.floor, r.shop.gold), (21, 20, gold));
    assert_eq!(t.crown(), winner);
    assert!(r.submit(&mut t, false).is_none());
    let mut r = player();
    for _ in 1..21 {
        play(&mut r, &mut t, false, ResultKind::Win)
    }
    assert_eq!(r.submit(&mut t, false).unwrap().0[1], winner);
    r.settle(&mut t, ResultKind::Loss);
    assert!(r.over());
    assert_eq!(t.height(), 21);
}
#[test]
fn lower_boss_claim_and_local_pool_are_separate() {
    let mut t = tower(1);
    for _ in 0..2 {
        let mut r = player();
        while !r.over() {
            play(&mut r, &mut t, false, ResultKind::Win)
        }
    }
    let mut r = player();
    play(&mut r, &mut t, false, ResultKind::Win);
    r.shop.team[0] = hero("Fighter").to_fused();
    play(&mut r, &mut t, true, ResultKind::Win);
    assert!(r.over());
    assert_eq!(t.height(), 3);
    let mut r = player();
    play(&mut r, &mut t, false, ResultKind::Win);
    assert_eq!(
        r.submit(&mut t, true).unwrap().0[1][0].display_name(),
        "Fighter"
    );
    let mut r = player();
    play(&mut r, &mut t, false, ResultKind::Win);
    assert!(!r.submit(&mut t, false).unwrap().0[1].is_empty());
}
#[test]
fn reserve_ghosts_grow_only_after_strikes() {
    let mut t = Tower::default();
    let mut r = player();
    assert_eq!(t.height(), 3);
    play(&mut r, &mut t, false, ResultKind::Win);
    r.shop.team[0] = hero("Fighter").to_fused();
    let (teams, seed) = r.submit(&mut t, false).unwrap();
    let rounds = arena::tier_one::simulate_lineups(&teams, seed);
    assert_eq!(
        rounds[0].outcome.before[1],
        arena::duel::Creature {
            power: 0,
            health: 1
        }
    );
    assert_eq!(
        rounds[1].outcome.before[1],
        arena::duel::Creature {
            power: 1,
            health: 2
        }
    );
    assert_eq!(rounds[0].after()[1][0].stats().health, 0);
}

#[test]
fn checked_in_economy_opens_the_same_tiers_on_short_and_tall_towers() {
    use arena::{shop::PLAYTEST, tier_one::HeroPool};
    let pool = HeroPool::default_pool();
    let t1 = pool.by_tier(1).count();
    let t12 = t1 + pool.by_tier(2).count();
    let t123 = t12 + pool.by_tier(3).count();
    let t1234 = t123 + pool.by_tier(4).count();
    let all = pool.heroes().len();
    assert_eq!(t1, 9);
    assert_eq!(all, 93);
    for height in [10, 21] {
        let mut t = tower(height);
        let mut r = Run::new(92, PLAYTEST);
        assert!(r.shop.buy(0, None));
        assert_eq!(r.shop.gold, 2);
        for (floor, count) in [t1, t1, t12, t12, t123, t123, t1234, t1234, all]
            .into_iter()
            .enumerate()
        {
            assert_eq!(r.shop.floor, floor as u32 + 1);
            let unlocked = r.shop.eligible(false).collect::<Vec<_>>();
            assert_eq!(unlocked.len(), count);
            assert!(
                unlocked
                    .iter()
                    .all(|(h, w)| *w == 1 && PLAYTEST.price(h.tier) == 3)
            );
            play(&mut r, &mut t, false, ResultKind::Win);
        }
    }
}

#[test]
fn only_submitted_five_defend_with_all_fusion_data_intact() {
    let mut t = tower(1);
    let mut r = player();
    r.shop.team[0].add_xp(1);
    r.shop.team.push(hero("Syren").to_fused());
    r.shop.team[1].add_xp(3);
    r.shop.fuse(0, 1, FusionChoice::ALL[0]).unwrap();
    r.shop.team.extend((0..5).map(|_| hero("Rot").to_fused()));
    let (teams, _) = r.submit(&mut t, false).unwrap();
    assert_eq!(teams[0].len(), 5);
    assert_eq!(teams[0][0].hero.as_ref(), Some(&r.shop.team[0]));
    assert!(r.settle(&mut t, ResultKind::Win));
    assert_eq!(t.crown(), teams[0]);
}

#[test]
fn ghost_starter_floors_never_allow_boss_battle() {
    let mut t = Tower::default();
    assert_eq!(t.height(), 3);
    assert!(!t.has_boss(1));
    assert!(!t.has_boss(2));
    assert!(!t.has_boss(3));

    // Fresh tower: Floor 1 and Floor 2 reject Boss Battle; Floor 3 is Final Battle (Champion).
    let mut r = player();
    assert!(r.submit(&mut t, true).is_none());
    play(&mut r, &mut t, false, ResultKind::Win);
    assert_eq!(r.shop.floor, 2);
    assert!(r.submit(&mut t, true).is_none());
    play(&mut r, &mut t, false, ResultKind::Win);
    assert_eq!(r.shop.floor, 3);
    let (_, _) = r.submit(&mut t, false).unwrap();
    assert_eq!(r.fight(), Some(Fight::Champion));
    assert!(r.settle(&mut t, ResultKind::Win));
    assert_eq!(t.height(), 4);

    // Once Floor 4 exists, Floors 1..=3 STILL have no boss, while Floor 4 has a real boss.
    assert!(!t.has_boss(1));
    assert!(!t.has_boss(2));
    assert!(!t.has_boss(3));
    assert!(t.has_boss(4));

    // Grow to Floor 5 so Floor 4 becomes a non-summit floor with a claimable boss.
    let mut r = player();
    for _ in 1..=3 {
        assert!(r.submit(&mut t, true).is_none());
        play(&mut r, &mut t, false, ResultKind::Win);
    }
    assert_eq!(r.shop.floor, 4);
    let (_, _) = r.submit(&mut t, false).unwrap();
    assert_eq!(r.fight(), Some(Fight::Champion));
    assert!(r.settle(&mut t, ResultKind::Win));
    assert_eq!(t.height(), 5);

    // Floor 3 must still refuse Boss Battle, while Floor 4 allows Boss Battle.
    let mut r = player();
    for _ in 1..=3 {
        assert!(r.submit(&mut t, true).is_none());
        play(&mut r, &mut t, false, ResultKind::Win);
    }
    assert_eq!(r.shop.floor, 4);
    assert!(r.submit(&mut t, true).is_some());
    assert_eq!(r.fight(), Some(Fight::Boss));
}

#[test]
fn seeded_tower_loads_valid_floor_20_pool() {
    let tower = Tower::seeded();
    assert_eq!(Tower::from_json(&tower.to_json().unwrap()).unwrap(), tower);
    assert!(
        tower.height() >= 20,
        "expected seeded tower height >= 20, got {}",
        tower.height()
    );
    assert!(!tower.has_boss(1));
    assert!(!tower.has_boss(2));
    assert!(!tower.has_boss(3));

    let pool = HeroPool::default_pool();
    for floor in 4..=tower.height() {
        assert!(tower.has_boss(floor), "floor {floor} should have a real boss");
        let boss = tower.boss(floor).unwrap();
        assert!(!boss.is_empty());
        for unit in boss {
            let fused = unit.hero.as_ref().expect("seeded boss unit has hero");
            assert_ne!(fused.primary_base(), "Ghost");
            for base in &fused.bases {
                assert!(
                    pool.get(base).is_some(),
                    "unknown hero base {base} on floor {floor} boss"
                );
            }
        }
        if floor < tower.height() {
            assert!(
                !tower.challengers(floor).is_empty(),
                "floor {floor} should have real challenger teams"
            );
            for team in tower.challengers(floor) {
                assert!(!team.is_empty());
                for unit in team {
                    let fused = unit.hero.as_ref().expect("seeded challenger unit has hero");
                    assert_ne!(fused.primary_base(), "Ghost");
                    for base in &fused.bases {
                        assert!(
                            pool.get(base).is_some(),
                            "unknown hero base {base} on floor {floor} challenger"
                        );
                    }
                }
            }
        }
    }
}
