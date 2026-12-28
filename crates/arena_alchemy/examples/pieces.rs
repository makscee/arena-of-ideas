//! A paired opening test on actual offers. Four ways to buy the very same shops.
//! All decisions are fixed by the offers and a training tower before any test fight.
use arena_alchemy::*;
use serde::Serialize;
use std::{
    env, fs,
    io::{BufWriter, Write},
};

fn offered(c: &Content, run: &Run, goal: &str, tier: usize) -> (Option<usize>, Option<usize>) {
    let mut featured = None;
    let mut other = None;
    for (i, o) in run.offers.iter().enumerate() {
        let Some(o) = o else { continue };
        let name = &o.unit.looks[0];
        let h = c.hero(name).unwrap();
        if h.tier != tier {
            continue;
        }
        if name == goal {
            featured.get_or_insert(i);
        } else if !name.starts_with("slot") {
            other.get_or_insert(i);
        }
    }
    (featured, other)
}
fn buy(c: &Content, t: &Tower, r: &mut Run, i: usize, place: usize) {
    r.act_with_log(c, t, Action::Buy { offer: i, place }, Log::Result)
        .unwrap();
}
fn play(c: &Content, t: &Tower, r: &mut Run) -> Fight {
    r.act_with_log(c, t, Action::StartFight, Log::Result)
        .unwrap()
        .unwrap()
}

const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

fn arrange(c: &Content, training: &Tower, r: &Run) -> (usize, usize) {
    // Use only our team. The training roster belongs to another tower.
    let mut high = None;
    for (j, p) in ORDERS.iter().enumerate() {
        let mut team = p.map(|i| r.team[i].clone()).to_vec();
        team.extend_from_slice(&r.team[3..]);
        let mut wins = 0;
        for (i, foe) in training.floors[2].iter().enumerate() {
            for coin in [0, 1] {
                let s = 7_050_000 + i as u32 * 2 + coin;
                wins += usize::from(fight(c, &team, &foe.team, s, Log::Result).winner == Winner::A);
            }
        }
        if high.is_none_or(|(w, _)| wins > w) {
            high = Some((wins, j))
        }
    }
    high.unwrap()
}

#[derive(Serialize, Default)]
struct Score {
    won: u32,
    heard: u32,
    missed: u32,
    fights: u32,
    order: usize,
    actual: bool,
    vs_shield: [u32; 2],
    no_shield: [u32; 2],
    vs_summon: [u32; 2],
    no_summon: [u32; 2],
    later: Option<Later>,
}

#[derive(Serialize)]
struct Later {
    fifth: bool,
    beat_five: bool,
    ninth: bool,
    clear: bool,
    used_trigger: bool,
    fused_trigger: bool,
    kept_pair: bool,
}

fn score(c: &Content, train: &Tower, test: &Tower, r: &Run, follow: bool) -> Score {
    let (_, j) = arrange(c, train, r);
    let listener = r.team[1].id;
    let desired = ORDERS[j].map(|i| r.team[i].id);
    let mut r = r.clone();
    for (to, id) in desired.iter().enumerate() {
        let from = r.team.iter().position(|u| u.id == *id).unwrap();
        if to != from {
            r.act_with_log(c, test, Action::Reorder { from, to }, Log::Result)
                .unwrap();
        }
    }
    assert!(r.team.iter().take(3).map(|u| u.id).eq(desired));
    let idx = r.team.iter().position(|u| u.id == listener).unwrap();
    let mut result = Score {
        order: j,
        ..Score::default()
    };
    // Estimate over the full unseen floor. Initiative is paired on every board.
    for (i, foe) in test.floors[2].iter().enumerate() {
        let can_give = |thing| {
            foe.team.iter().flat_map(|u| &u.nodes).any(|n| {
                c.abilities[&n.ability].acts.iter().any(|a| {
                    matches!(a.verb, Verb::Give | Verb::GiveHalf | Verb::Adapt)
                        && a.thing == Some(thing)
                })
            })
        };
        let has_shield = can_give(Thing::Shield);
        let has_summon = can_give(Thing::Body);
        for coin in [0, 1] {
            let seed = r.seed.wrapping_mul(273).wrapping_add(i as u32 * 2) & !1;
            let f = fight(c, &r.team, &foe.team, seed | coin, Log::Result);
            result.fights += 1;
            result.won += u32::from(f.winner == Winner::A);
            let defense = if has_shield {
                &mut result.vs_shield
            } else {
                &mut result.no_shield
            };
            let bodies = if has_summon {
                &mut result.vs_summon
            } else {
                &mut result.no_summon
            };
            for counts in [defense, bodies] {
                counts[0] += u32::from(f.winner == Winner::A);
                counts[1] += 1;
            }
            result.heard += u32::from(f.stats[idx].triggers > 0);
            result.missed += u32::from(f.stats[idx].triggers == 0 && f.winner == Winner::A);
        }
    }
    result.actual = play(c, test, &mut r).winner == Winner::A;
    if follow {
        let run = continue_run(
            c,
            test,
            r,
            BotConfig::new(Skill::Skilled, Strategy::FreePlay),
        );
        let fifth = run.floors.iter().find(|f| f.floor == 5);
        result.later = Some(Later {
            fifth: fifth.is_some(),
            beat_five: fifth.is_some_and(|f| f.fight.winner == Winner::A),
            ninth: run.floors.iter().any(|f| f.floor == 9),
            clear: run.run.won,
            used_trigger: fifth.is_some_and(|f| {
                f.team
                    .iter()
                    .zip(&f.fight.stats)
                    .any(|(u, s)| u.trigger == Trigger::X20 && s.triggers > 0)
            }),
            fused_trigger: fifth.is_some_and(|f| {
                f.team
                    .iter()
                    .any(|u| u.trigger == Trigger::X20 && u.nodes.len() > 1)
            }),
            kept_pair: fifth.is_some_and(|f| {
                f.team.iter().any(|u| u.trigger == Trigger::X20)
                    && f.team
                        .iter()
                        .any(|u| u.nodes.iter().any(|n| n.ability == Ability::Y20))
            }),
        });
    }
    result
}

#[derive(Serialize)]
struct Record {
    seed: u32,
    filler: String,
    other1: String,
    other2: String,
    first: [bool; 2],
    second: [bool; 2],
    arms: [Score; 4],
}

fn others<'a>(c: &'a Content, r: &'a Run, tier: usize) -> impl Iterator<Item = usize> + 'a {
    r.offers.iter().enumerate().filter_map(move |(i, o)| {
        let name = &o.as_ref()?.unit.looks[0];
        (!name.starts_with("slot") && c.hero(name)?.tier == tier).then_some(i)
    })
}

fn trial(
    c: &Content,
    train: &Tower,
    t: &Tower,
    seed: u32,
    full: bool,
    follow: bool,
) -> Option<Record> {
    let run = Run::new(c, t, seed);
    let (a, b) = offered(c, &run, "slot1", 1);
    let (a, mut b) = (a?, b?);
    if full {
        b = others(c, &run, 1).max_by_key(|&i| {
            let unit = &run.offers[i].as_ref().unwrap().unit;
            train.floors[0]
                .iter()
                .enumerate()
                .map(|(k, o)| {
                    (0..2)
                        .filter(|coin| {
                            fight(
                                c,
                                std::slice::from_ref(unit),
                                &o.team,
                                326_400 + 2 * k as u32 + coin,
                                Log::Result,
                            )
                            .winner
                                == Winner::A
                        })
                        .count()
                })
                .sum::<usize>()
        })?;
    }
    let mut runs = [run.clone(), run.clone()];
    let other1 = run.offers[b].as_ref()?.unit.looks[0].clone();
    let mut first = [false; 2];
    let mut second = [false; 2];
    let mut filler = String::new();
    for (j, i) in [b, a].into_iter().enumerate() {
        let r = &mut runs[j];
        buy(c, t, r, i, 0);
        first[j] = play(c, t, r).winner == Winner::A;
        let support = offered(c, r, "slot1", 1).1?;
        filler = r.offers[support].as_ref()?.unit.looks[0].clone();
        buy(c, t, r, support, 1);
        if full {
            let third = others(c, r, 1).next()?;
            buy(c, t, r, third, 2);
        }
        second[j] = play(c, t, r).winner == Winner::A;
    }
    assert_eq!(runs[0].offers, runs[1].offers);
    assert_eq!(runs[0].opponent, runs[1].opponent);
    assert_eq!(runs[0].rng, runs[1].rng);
    let (x, y) = offered(c, &runs[0], "slot2", 2);
    let (x, mut y) = (x?, y?);
    if full {
        // A common fifth unit from this shop. Freeze the strongest remaining
        // tier-two alternative on the comparison team for both arms.
        let extra = others(c, &runs[0], 1).next()?;
        for r in &mut runs {
            buy(c, t, r, extra, 3);
        }
        y = others(c, &runs[0], 2).max_by_key(|&i| {
            let mut r = runs[0].clone();
            buy(c, t, &mut r, i, 1);
            arrange(c, train, &r).0
        })?;
    }
    let other2 = runs[0].offers[y].as_ref()?.unit.looks[0].clone();
    let arms = std::array::from_fn(|i| {
        let mut r = runs[i / 2].clone();
        buy(c, t, &mut r, if i % 2 == 0 { y } else { x }, 1);
        score(c, train, t, &r, follow)
    });
    Some(Record {
        seed,
        filler,
        other1,
        other2,
        first,
        second,
        arms,
    })
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 6,
        "pieces CONTENT TRAIN_TOWER TEST_TOWER OUTPUT RUNS SEED [full]"
    );
    let follow = a.get(6).is_some_and(|s| s == "follow");
    let full = follow || a.get(6).is_some_and(|s| s == "full");
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    assert!(c.hero("slot1").is_some() && c.hero("slot2").is_some());
    let load = |s: &str| Tower::load(&c, &fs::read_to_string(s).unwrap()).unwrap();
    let (train, t) = (load(&a[1]), load(&a[2]));
    assert_ne!(train.floors[2], t.floors[2]);
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    let mut n = a[4].parse::<usize>().unwrap();
    let seed = a[5].parse::<u32>().unwrap();
    for i in seed..seed + 2_000_000 {
        if let Some(record) = trial(&c, &train, &t, i, full, follow) {
            serde_json::to_writer(&mut out, &record).unwrap();
            writeln!(out).unwrap();
            n -= 1;
            if n == 0 {
                break;
            }
        }
    }
    assert_eq!(n, 0, "insufficient eligible shops");
}
