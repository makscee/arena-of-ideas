use super::*;

fn release() -> Content {
    Content::load_trial(include_str!(
        "../../../../alchemy/first-pool/frozen/weave-90.json"
    ))
    .unwrap()
}

#[test]
fn frozen_v2_has_no_adjacent_break_but_does_have_a_self_chain() {
    let c = release();
    assert!(options(&c, Goal::ShieldHarvest).is_empty());
    let plans = options(&c, Goal::SiphonSelf);
    assert!(
        plans
            .iter()
            .any(|r| r[0].name == "Gnat" && r[1].name == "Physician")
    );
    assert!(
        !plans
            .iter()
            .any(|r| r[0].name == "Leech" && r[1].name == "Physician")
    );
    assert!(
        plans
            .iter()
            .any(|r| r[0].name == "Leech" && r[1].name == "Surgeon")
    );
}

#[test]
fn hidden_first_opponent_does_not_change_purchases() {
    let c = release();
    // Scaffolding only. The executable rejects placeholder towers.
    let tower = Tower::placeholder(&c);
    let mut swap = tower.clone();
    swap.floors[0][0].team = vec![make(&c, 1, c.hero("Fighter").unwrap())];
    if tower.floors[0] == swap.floors[0] {
        swap.floors[0][0].team = vec![make(&c, 1, c.hero("Keeper").unwrap())];
    }
    for &g in GOALS {
        let options = options(&c, g);
        let trace = |t: &Tower| {
            let mut r = Run::new(&c, t, 471);
            let mut s = Shopper::new(g, &options, None);
            let mut actions = vec![];
            visit(&c, t, &mut r, &mut s, &mut actions).unwrap();
            assert!(!r.team.is_empty());
            actions
        };
        assert_eq!(trace(&tower), trace(&swap));
    }
}

#[test]
fn blank_rob_is_not_a_bonus_and_a_duplicate_cannot_claim_a_wake() {
    let c = release();
    let unit = |key, name| make(&c, key, c.hero(name).unwrap());
    let enemy = [unit(1, "Fighter")];
    let f = fight(&c, &[unit(1, "Robber")], &enemy, 7, Log::Full);
    let e = inspect(Goal::RobHp, [1, 0, 0], &f);
    assert!(e.fired && !e.eligible && e.events.is_empty());
    let player = [unit(1, "Planter"), unit(2, "Almsgiver"), unit(3, "Harvest")];
    let f = fight(&c, &player, &enemy, 7, Log::Full);
    assert!(!inspect(Goal::TreantThorns, [1, 2, 0], &f).events.is_empty());
    assert!(inspect(Goal::TreantThorns, [3, 2, 0], &f).events.is_empty());
}

#[test]
fn a_spent_hp_bonus_does_not_count_twice() {
    let c = release();
    let mut tower = Tower::placeholder(&c);
    for row in &mut tower.floors {
        row[0].team = vec![make(&c, 1, c.hero("Physician").unwrap())];
    }
    let g = Goal::RobSiphon;
    let recipes = options(&c, g);
    for seed in 1..=128 {
        let mut s = Shopper::new(g, &recipes, None);
        let mut run = Run::new(&c, &tower, seed);
        while !run.over && run.floor <= 7 {
            visit(&c, &tower, &mut run, &mut s, &mut vec![]).unwrap();
            let f = run.act(&c, &tower, Action::StartFight).unwrap().unwrap();
            if !s.ready(&run.team) {
                continue;
            }
            let ev = inspect(g, s.keys, &f);
            if ev.fired
                && ev.eligible
                && f.events.iter().any(|e| {
                    matches!(&e.kind,
                EventKind::Node{ability:Ability::Siphon, targets,..}
                if targets.iter().any(|t| matches!(t.effect, Change::Rob{rob:0,..})))
                })
            {
                assert!(ev.events.is_empty());
                return;
            }
        }
    }
    panic!("expected a second attempt on depleted HP")
}
