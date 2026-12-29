//! When both listeners really are offered, how far should you commit?
//! No condition on the next shop or the upcoming enemy. The bot takes over
//! immediately after each specified decision, with all remaining gold.
use super::*;

#[derive(Clone, Serialize)]
struct Outcome {
    fourth: bool,
    fifth: bool,
    clear: bool,
    ready: bool,
    heard: bool,
    held: bool,
    fused: bool,
    heard_five: bool,
    live_pair: bool,
    sealed_at_end: bool,
}
fn finish(c: &Content, t: &Tower, r: Run) -> Outcome {
    r.validate(c).unwrap();
    let trace = continue_run(c, t, r, BotConfig::new(Skill::Skilled, Strategy::FreePlay));
    let four = trace.floors.iter().find(|f| f.floor == 4).unwrap();
    let five = trace.floors.iter().find(|f| f.floor == 5);
    let listener = |u: &Unit| matches!(u.trigger, Trigger::X20 | Trigger::X21);
    let joined = |u: &Unit| {
        [Ability::Y21, Ability::Y22]
            .iter()
            .all(|a| u.nodes.iter().any(|n| n.ability == *a))
    };
    let fired = |f: &FloorRecord, both: bool| {
        f.team
            .iter()
            .zip(&f.fight.stats)
            .any(|(u, s)| listener(u) && (!both || joined(u)) && s.triggers > 0)
    };
    Outcome {
        fourth: four.fight.winner == Winner::A,
        fifth: five.is_some_and(|f| f.fight.winner == Winner::A),
        clear: trace.run.won,
        ready: four.team.iter().any(listener),
        heard: fired(four, false),
        held: five.is_some_and(|f| f.team.iter().any(listener)),
        fused: four.team.iter().any(joined),
        heard_five: five.is_some_and(|f| fired(f, false)),
        live_pair: fired(four, true),
        sealed_at_end: trace.floors.last().unwrap().team.iter().any(joined),
    }
}

#[derive(Serialize)]
pub(super) struct Study {
    seed: u32,
    allies: Vec<String>,
    offers: Vec<String>,
    on_board: Option<usize>,
    offered_now: Option<usize>,
    added: Option<String>,
    rolls: usize,
    third: bool,
    free: Outcome,
    pick: Outcome,
    both: Outcome,
    a: Outcome,
    b: Outcome,
    find: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    matched: Option<Matched>,
}

#[derive(Serialize)]
struct Matched {
    // Both arms have spent exactly the same gold and see the same shop.
    // Only the trigger on their new fusion differs. A failed search lets
    // both resume from the unsealed state with the same remaining gold.
    choice: Option<usize>,
    sources: [bool; 2],
    same: [Outcome; 2],
}

// Only use simple sources that start at battle start or strike. Ignore sources
// whose production needs a more elaborate setup (e.g. Gnat needs a summon).
fn supplier(u: &Unit) -> Option<usize> {
    if !matches!(u.trigger, Trigger::Start | Trigger::Strike) {
        return None;
    }
    match u.nodes[0].ability {
        Ability::Y8 | Ability::Y16 => Some(0),
        Ability::Y12 => Some(1),
        _ => None,
    }
}

fn first_offer(r: &Run) -> Option<(usize, usize)> {
    r.offers.iter().enumerate().find_map(|(i, o)| {
        let u = &o.as_ref()?.unit;
        Some((supplier(u)?, i))
    })
}

pub(super) fn trial(
    c: &Content,
    train: &Tower,
    t: &Tower,
    seed: u32,
    plan: &Plan,
    match_buys: bool,
) -> Option<Study> {
    let quick = prefix(c, train, t, seed, false)?;
    let choices = [
        offered(c, &quick, "slot2", 2).0?,
        offered(c, &quick, "slot3", 2).0?,
    ];
    let mut r = prefix(c, train, t, seed, true)?;
    assert_eq!(r.offers, quick.offers);
    assert_eq!(r.rng, quick.rng);
    let allies = r.team.iter().map(|u| u.looks[0].clone()).collect();
    // Plague first if both have supply, as in the original one-question rule.
    let on_board = r.team.iter().filter_map(supplier).max();
    let sources = [0, 1].map(|j| r.team.iter().any(|u| supplier(u) == Some(j)));
    let free = finish(c, t, r.clone());
    let pick = if let Some(k) = on_board {
        let mut one = r.clone();
        buy(c, t, &mut one, choices[k], 1);
        finish(c, t, one)
    } else {
        free.clone()
    };
    for (j, i) in choices.into_iter().enumerate() {
        buy(c, t, &mut r, i, 1 + j);
    }
    assert!(!can_fuse(c, &r.team[1], &r.team[2]));
    // Choose the third-floor order on a separate roster. Bring both pieces
    // back to their original slots before the fourth shop.
    let original = r.team.iter().map(|u| u.id).collect::<Vec<_>>();
    let (_, j) = arrange(c, train, &r, plan);
    let desired = plan.layout[j]
        .iter()
        .map(|&i| original[i])
        .collect::<Vec<_>>();
    let set = |r: &mut Run, ids: &[_]| {
        for (to, id) in ids.iter().enumerate() {
            let from = r.team.iter().position(|u| u.id == *id).unwrap();
            if from != to {
                r.act_with_log(c, t, Action::Reorder { from, to }, Log::Result)
                    .unwrap();
            }
        }
        assert!(r.team.iter().map(|u| u.id).eq(ids.iter().copied()));
    };
    set(&mut r, &desired);
    let third = play(c, t, &mut r).winner == Winner::A;
    set(&mut r, &original);
    assert_eq!(r.floor, 4);
    assert_eq!(r.gold, 8);
    assert!(can_fuse(c, &r.team[1], &r.team[2]));
    let offers = r
        .offers
        .iter()
        .flatten()
        .map(|o| o.unit.looks[0].clone())
        .collect();
    let both = finish(c, t, r.clone());
    let [a, b] = seals(c, t, r.clone()).map(|x| finish(c, t, x));
    let offered_now = first_offer(&r).map(|z| z.0);
    let mut rolls = 0;
    let mut added = None;
    let mut matched = None;
    let find = if let Some(k) = on_board {
        if match_buys {
            matched = Some(Matched {
                choice: Some(k),
                sources,
                same: [a.clone(), b.clone()],
            });
        }
        [&a, &b][k].clone()
    } else {
        // Reserve enough gold for two purchases. At each step see only
        // the current row. A miss leaves all decisions to ordinary play.
        while first_offer(&r).is_none() && r.gold >= c.reroll + 2 * c.cost {
            r.act_with_log(c, t, Action::Reroll, Log::Result).unwrap();
            rolls += 1;
        }
        if let Some((k, i)) = first_offer(&r) {
            added = Some(r.offers[i].as_ref().unwrap().unit.looks[0].clone());
            let mut arms = seals(c, t, r);
            for arm in &mut arms {
                buy(c, t, arm, i, 4);
            }
            assert_eq!(arms[0].gold, arms[1].gold);
            assert_eq!(arms[0].rng, arms[1].rng);
            assert_eq!(arms[0].offers, arms[1].offers);
            if match_buys {
                let same = arms.map(|arm| finish(c, t, arm));
                let chosen = same[k].clone();
                matched = Some(Matched {
                    choice: Some(k),
                    sources,
                    same,
                });
                chosen
            } else {
                finish(c, t, arms[k].clone())
            }
        } else {
            let miss = finish(c, t, r);
            if match_buys {
                matched = Some(Matched {
                    choice: None,
                    sources,
                    same: [miss.clone(), miss.clone()],
                });
            }
            miss
        }
    };
    Some(Study {
        seed,
        allies,
        offers,
        on_board,
        offered_now,
        added,
        rolls,
        third,
        free,
        pick,
        both,
        a,
        b,
        find,
        matched,
    })
}
