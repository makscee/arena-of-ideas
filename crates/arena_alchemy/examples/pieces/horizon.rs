//! A visible decision is stronger evidence when the effect lasts. Follow both
//! actual purchases to the end. On each later field, retest the two triggers
//! on a clone retaining the original nodes. Those rematches never feed play.
use super::*;

#[derive(Serialize)]
struct LaterUse {
    retained: bool,
    heard: bool,
    // Always indexed by trigger A/B. Non-retention contributes zero to the
    // unconditional estimate, but not to the kept-only diagnostic.
    wins: [u32; 2],
    trials: u32,
}

#[derive(Serialize)]
struct After {
    fourth: bool,
    fifth: bool,
    clear: bool,
    floors: Vec<LaterUse>,
}

#[derive(Serialize)]
pub(super) struct Study {
    seed: u32,
    allies: Vec<String>,
    third: bool,
    order: Vec<usize>,
    gold: u32,
    arms: [After; 2],
}

fn retest(
    c: &Content,
    held: &Tower,
    seed: u32,
    f: &FloorRecord,
    keys: [u32; 2],
    tr: Trigger,
) -> LaterUse {
    let count = held.floors[f.floor - 1].len() * 2;
    let mut m = LaterUse {
        retained: false,
        heard: false,
        wins: [0, 0],
        trials: count as u32,
    };
    let Some(idx) = f
        .team
        .iter()
        .position(|u| u.trigger == tr && keys.iter().all(|k| u.nodes.iter().any(|n| n.key == *k)))
    else {
        return m;
    };
    m.retained = true;
    m.heard = f.fight.stats[idx].triggers > 0;
    let mut team = f.team.clone();
    for (j, which) in [Trigger::X20, Trigger::X21].into_iter().enumerate() {
        team[idx].trigger = which;
        team[idx].validate(c).unwrap();
        for (i, foe) in held.floors[f.floor - 1].iter().enumerate() {
            let s = seed
                .wrapping_mul(9317)
                .wrapping_add(f.floor as u32 * 1000 + i as u32 * 2)
                & !1;
            for coin in [0, 1] {
                m.wins[j] += u32::from(
                    fight(c, &team, &foe.team, s | coin, Log::Result).winner == Winner::A,
                );
            }
        }
    }
    m
}

pub(super) fn line_up(c: &Content, t: &Tower, r: &mut Run, order: &[usize]) {
    let desired = order.iter().map(|&j| r.team[j].id).collect::<Vec<_>>();
    for (to, k) in desired.iter().enumerate() {
        let from = r.team.iter().position(|u| u.id == *k).unwrap();
        if from != to {
            r.act_with_log(c, t, Action::Reorder { from, to }, Log::Result)
                .unwrap();
        }
    }
}

pub(super) fn trial(
    c: &Content,
    train: &Tower,
    t: &Tower,
    seed: u32,
    plan: &Plan,
    resume: bool,
) -> Option<Study> {
    let (pair, allies, third) = paired_seals(c, train, t, seed, true)?;
    let gold = pair[0].gold;
    assert_eq!(gold, pair[1].gold);
    let id = pair[0].team[1].id;
    let keys = [pair[0].team[1].nodes[0].key, pair[0].team[1].nodes[1].key];
    let best = dual::prefer(c, train, &pair, plan)[0];
    let order = plan.layout[best].clone();
    let arms = pair.map(|mut r| {
        let tr = r.team[1].trigger;
        line_up(c, t, &mut r, &order);
        let idx = r.team.iter().position(|u| u.id == id).unwrap();
        assert_eq!(r.team[idx].trigger, tr);
        let mut floors = vec![];
        let mut fourth = false;
        if !resume {
            let f = play(c, t, &mut r);
            fourth = f.winner == Winner::A;
            floors.push(LaterUse {
                retained: true,
                heard: f.stats[idx].triggers > 0,
                wins: [0, 0],
                trials: 0,
            });
        }
        let trace = continue_run(c, t, r, BotConfig::new(Skill::Skilled, Strategy::FreePlay));
        let mut fifth = false;
        for f in &trace.floors {
            assert_eq!(f.floor, 4 + floors.len());
            if f.floor == 4 {
                fourth = f.fight.winner == Winner::A;
            }
            if f.floor == 5 {
                fifth = f.fight.winner == Winner::A;
            }
            if f.floor <= 8 {
                // Starting on floor five, this rival panel was not used for
                // ranking order or for bot play on the evaluated floor.
                floors.push(retest(c, train, seed, f, keys, tr));
            } else {
                break;
            }
        }
        After {
            fourth,
            fifth,
            clear: trace.run.won,
            floors,
        }
    });
    Some(Study {
        seed,
        allies,
        third,
        order,
        gold,
        arms,
    })
}
