use super::*;
use Action::*;
use serde_json::Value;

fn second() -> Content {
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
fn replacement_fields_the_recruit_even_with_two_waiting() {
    let c = second();
    let t = Tower::placeholder(&c);
    let mut r = Run::new(&c, &t, 33);
    for (i, name) in [
        "Fighter", "Keeper", "Sensor", "Bolla", "Passer", "Planter", "Spore",
    ]
    .into_iter()
    .enumerate()
    {
        let u = make(&c, 100 + i as u32, c.hero(name).unwrap());
        if i < c.team_size {
            r.team.push(u);
        } else {
            r.bench[i - c.team_size] = Some(u);
        }
    }
    r.gold = c.cost - c.sell;
    let recruit = r.offers[0].as_ref().unwrap().unit.clone();
    let actions = replay::Shopper::new(1, false, true)
        .field(&c, &t, &r, 0, false)
        .unwrap();
    for a in actions {
        assert!(r.legal_actions(&c).contains(&a), "{a:?}");
        r.act(&c, &t, a).unwrap();
        r.validate(&c).unwrap();
    }
    assert_eq!(r.team.last(), Some(&recruit));
    assert_eq!(r.at(BENCH).unwrap().id, 106);
    assert_eq!(r.at(BENCH + 1).unwrap().id, 105);
    assert_eq!(r.gold, 0);
}

#[test]
fn spend_the_last_coin_only_to_find_a_useful_freeze() {
    let c = second();
    let t = Tower::placeholder(&c);
    let mut r = Run::new(&c, &t, 42);
    r.team.push(make(&c, 100, c.hero("Keeper").unwrap()));
    r.gold = c.reroll;
    r.offers.fill(None);
    let plan = |shop: &Run| replay::Shopper::new(42, false, true).plan(&c, &t, shop);
    assert_eq!(plan(&r)[0], Reroll);
    r.offers[1] = Some(Offer {
        unit: make(&c, 2, c.hero("Keeper").unwrap()),
        frozen: false,
    });
    assert_eq!(plan(&r), [Freeze { offer: 1 }, StartFight]);
    r.offers[1].as_mut().unwrap().frozen = true;
    assert_eq!(plan(&r), [StartFight]);
    r.floor = c.floors;
    r.offers[1].as_mut().unwrap().frozen = false;
    assert_eq!(plan(&r), [StartFight]);
}

#[test]
fn native_v3_shoppers_replay_legal_actions_and_ignore_hidden_opponents() {
    let c = second();
    let t = Tower::placeholder(&c);
    let verify = |trace: RunTrace| {
        let mut r = Run::new(&c, &t, trace.seed);
        for action in trace.actions {
            assert!(r.legal_actions(&c).contains(&action), "{action:?}");
            let floor = r.floor;
            r.act_with_log(&c, &t, action, Log::Result).unwrap();
            r.validate(&c).unwrap();
            if r.floor != floor {
                assert_eq!(r.gold, c.income(r.floor));
            }
        }
        assert!(r.over);
        assert_eq!(r, trace.run);
    };
    for skill in [Skill::Careless, Skill::Careful, Skill::Skilled] {
        let trace = play_run(&c, &t, 23, BotConfig::new(skill, Strategy::FreePlay));
        let mut hidden = trace.floors[0].shop_start.clone();
        hidden.opponent = t.champion().clone();
        hidden.rng = Rng(12345);
        let alt = continue_run(&c, &t, hidden, BotConfig::new(skill, Strategy::FreePlay));
        // A paid reroll is the first point at which the two rows can differ.
        let first = |a: &[Action]| {
            a.iter()
                .position(|a| matches!(a, Reroll | StartFight))
                .unwrap()
        };
        assert_eq!(
            &trace.actions[..=first(&trace.actions)],
            &alt.actions[..=first(&alt.actions)]
        );
        verify(trace);
    }
    for kind in [
        Degenerate::OneGiant,
        Degenerate::GiantStackSpam,
        Degenerate::StatsOnly,
        Degenerate::NeverFuse,
        Degenerate::NeverStack,
        Degenerate::OnePair(0, 1),
        Degenerate::StartSpam,
    ] {
        verify(play_degenerate_run(&c, &t, 78, kind, true));
    }
}
