//! Replay real shops and fights from fresh seasons. No fixture teams or forced outcomes.
use arena::{
    run::{ResultKind, Run, Tower},
    shop::PLAYTEST,
    tier_one::simulate_lineups,
    timeline::BattleTimeline,
};

#[test]
fn first_climb() {
    // Same seeds for a casual player buying one unit each visit, filling the
    // board, and taking matching stacks before buying additional bodies.
    for policy in ["one", "fill", "stack"] {
        let mut wins = [0; 3];
        let mut draws = [0; 3];
        let mut times = Vec::new();
        for seed in 1..=256 {
            let mut tower = Tower::default();
            let mut run = Run::new(seed, PLAYTEST);
            let mut seconds = 0.;
            for floor in 1..=3 {
                assert_eq!(run.shop.floor, floor);
                let shop = &mut run.shop;
                if policy == "stack" {
                    for i in 0..shop.offers.len() {
                        for j in 0..shop.team.len() {
                            if shop.buy(i, Some(j)) {
                                break;
                            }
                        }
                    }
                }
                for i in 0..shop.offers.len() {
                    if shop.buy(i, None) && policy == "one" {
                        break;
                    }
                }
                let (teams, battle_seed) = run.submit(&mut tower, false).unwrap();
                let rounds = simulate_lineups(&teams, battle_seed);
                let result = ResultKind::from_round(rounds.last().unwrap());
                assert_ne!(
                    result,
                    ResultKind::Stalled,
                    "{policy} seed {seed} floor {floor}"
                );
                let timeline = BattleTimeline::compile(
                    &teams,
                    teams.each_ref().map(Vec::len),
                    &rounds,
                    Default::default(),
                    Default::default(),
                );
                assert!(timeline.total.is_finite() && timeline.total > 0.);
                seconds += timeline.total;
                wins[floor as usize - 1] += usize::from(result == ResultKind::Win);
                draws[floor as usize - 1] += usize::from(result == ResultKind::Draw);
                assert!(run.settle(&mut tower, result));
                assert_eq!(run.over(), floor == 3);
            }
            times.push(seconds);
        }
        times.sort_by(f32::total_cmp);
        println!(
            "{policy}: wins {wins:?}, draws {draws:?} / 256 per floor, total playback p50 {:.1}s p95 {:.1}s",
            times[127], times[243]
        );
    }
}

#[test]
fn returning_climbs() {
    // Each season starts empty. A win leaves a real opponent for the next run.
    let mut reached = [0; 11];
    let mut claimed = [0; 11];
    let mut seconds = vec![];
    for season in 0..64 {
        let mut tower = Tower::default();
        for attempt in 0..8 {
            let seed = 8 * season + attempt + 1;
            let mut run = Run::new(seed, PLAYTEST);
            while !run.over() {
                let shop = &mut run.shop;
                let floor = shop.floor as usize;
                for i in 0..shop.offers.len() {
                    if shop.team.len() < 5 && shop.buy(i, None) {
                        continue;
                    }
                    for j in 0..shop.team.len() {
                        if shop.buy(i, Some(j)) {
                            break;
                        }
                    }
                }
                let summit = floor == tower.height() as usize;
                let (teams, battle_seed) = run.submit(&mut tower, false).unwrap();
                let rounds = simulate_lineups(&teams, battle_seed);
                let result = ResultKind::from_round(rounds.last().unwrap());
                assert_ne!(result, ResultKind::Stalled, "seed {seed} floor {floor}");
                if floor > 3 {
                    let timeline = BattleTimeline::compile(
                        &teams,
                        teams.each_ref().map(Vec::len),
                        &rounds,
                        Default::default(),
                        Default::default(),
                    );
                    seconds.push(timeline.total);
                }
                if summit {
                    reached[floor] += 1;
                    claimed[floor] += usize::from(result == ResultKind::Win);
                }
                assert!(run.settle(&mut tower, result));
                assert_eq!(run.over(), summit || run.lives == 0);
            }
        }
    }
    seconds.sort_by(f32::total_cmp);
    assert!(!seconds.is_empty());
    println!(
        "64 seasons of 8 attempts, summit visits {reached:?}, wins {claimed:?}, fights above floor 3 p50 {:.1}s p95 {:.1}s",
        seconds[seconds.len() / 2],
        seconds[seconds.len() * 95 / 100]
    );
}

#[test]
fn last_unit_sale_always_leaves_a_way_to_fight() {
    let mut shop = arena::shop::Shop::new(1, PLAYTEST);
    assert!(shop.buy(1, None));
    assert!(shop.reroll());
    assert!(shop.buy(0, Some(0)));
    shop.sell(0);
    assert_eq!((shop.team.len(), shop.gold), (1, 0));
    shop.advance();
    shop.free = 0;
    shop.gold = 2;
    shop.offers.fill(None);
    assert!(!shop.can_sell(0));
    shop.gold += 1;
    shop.sell(0);
    assert!(shop.team.is_empty());
    assert!(shop.reroll());
    assert!(!shop.reroll());
    assert!(shop.buy(0, None));
    shop.advance();
    for i in 0..shop.offers.len() {
        shop.freeze(i);
    }
    let before = (shop.gold, shop.free);
    assert!(!shop.reroll());
    assert_eq!((shop.gold, shop.free), before);
}
