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

// Keep the comparison version (six orders), and stress it by letting all
// five purchases move. The latter is 120 permutations, including rear support.
fn orders(n: usize) -> Vec<Vec<usize>> {
    fn insert(out: &mut Vec<Vec<usize>>, prefix: &mut Vec<usize>, n: usize) {
        if prefix.len() == n {
            out.push(prefix.clone());
            return;
        }
        for i in 0..n {
            if !prefix.contains(&i) {
                prefix.push(i);
                insert(out, prefix, n);
                prefix.pop();
            }
        }
    }
    let mut out = vec![];
    insert(&mut out, &mut vec![], n);
    out
}

struct Plan {
    full: bool,
    follow: bool,
    // If true, select the best non-guest for EACH starter separately.
    adapt: bool,
    layout: Vec<Vec<usize>>,
    show: Option<usize>,
}

fn arrange(c: &Content, training: &Tower, r: &Run, plan: &Plan) -> (usize, usize) {
    // Use only our team. The training roster belongs to another tower.
    let mut high = None;
    for (j, p) in plan.layout.iter().enumerate() {
        let mut team = p.iter().map(|&i| r.team[i].clone()).collect::<Vec<_>>();
        team.extend_from_slice(&r.team[p.len()..]);
        let mut wins = 0;
        for (i, foe) in training.floors[r.floor - 1].iter().enumerate() {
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
    #[serde(skip_serializing_if = "Option::is_none")]
    replay: Option<serde_json::Value>,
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

fn score(c: &Content, train: &Tower, test: &Tower, r: &Run, plan: &Plan) -> Score {
    let (_, j) = arrange(c, train, r, plan);
    let listener = r.team[1].id;
    let desired = plan.layout[j]
        .iter()
        .map(|&i| r.team[i].id)
        .collect::<Vec<_>>();
    let mut r = r.clone();
    for (to, id) in desired.iter().enumerate() {
        let from = r.team.iter().position(|u| u.id == *id).unwrap();
        if to != from {
            r.act_with_log(c, test, Action::Reorder { from, to }, Log::Result)
                .unwrap();
        }
    }
    assert!(r.team.iter().take(desired.len()).map(|u| u.id).eq(desired));
    let idx = r.team.iter().position(|u| u.id == listener).unwrap();
    let mut result = Score {
        order: j,
        ..Score::default()
    };
    // Estimate over the full unseen floor. Initiative is paired on every board.
    for (i, foe) in test.floors[r.floor - 1].iter().enumerate() {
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
            if plan.show == Some(i * 2 + coin as usize) {
                let proof = fight(c, &r.team, &foe.team, seed | coin, Log::Full);
                assert_eq!(proof.winner, f.winner);
                assert_eq!(proof.stats, f.stats);
                result.replay =
                    Some(serde_json::json!({"team":r.team, "enemy":foe.team, "fight":proof}));
            }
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
    if plan.follow {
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
    #[serde(skip_serializing_if = "Option::is_none")]
    adjusted: Option<String>,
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

fn trial(c: &Content, train: &Tower, t: &Tower, seed: u32, plan: &Plan) -> Option<Record> {
    let full = plan.full;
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
        // All four teams receive the same fifth unit.
        let extra = others(c, &runs[0], 1).next()?;
        for r in &mut runs {
            buy(c, t, r, extra, 3);
        }
    }
    let best = |team: &Run| {
        others(c, team, 2).max_by_key(|&i| {
            let mut r = team.clone();
            buy(c, t, &mut r, i, 1);
            arrange(c, train, &r, plan).0
        })
    };
    if full {
        y = best(&runs[0])?;
    }
    let z = if plan.adapt { best(&runs[1])? } else { y };
    let other2 = runs[0].offers[y].as_ref()?.unit.looks[0].clone();
    let adjusted = if plan.adapt {
        Some(runs[1].offers[z].as_ref()?.unit.looks[0].clone())
    } else {
        None
    };
    let arms = std::array::from_fn(|i| {
        let mut r = runs[i / 2].clone();
        buy(c, t, &mut r, [y, x, z, x][i], 1);
        score(c, train, t, &r, plan)
    });
    Some(Record {
        seed,
        filler,
        other1,
        other2,
        adjusted,
        first,
        second,
        arms,
    })
}

// A different question from the four-arm experiment. Given two actual offers
// in the SAME shop, can our own team's visible features tell us which to buy?
// All three options have identical prices. Keep recruitment and the fourth
// ordinary helper independent of enemy identity and of any training outcomes.
#[derive(Serialize)]
struct Menu {
    seed: u32,
    allies: Vec<String>,
    other: String,
    arms: [Score; 3],
}

fn prefix(c: &Content, train: &Tower, t: &Tower, seed: u32, rank: bool) -> Option<Run> {
    let mut r = Run::new(c, t, seed);
    for floor in [1, 2] {
        assert_eq!(floor, r.floor);
        if rank {
            let offers = others(c, &r, 1).collect::<Vec<_>>();
            let mut best = None;
            // Trial every ordinary first purchase, then every pair from the
            // next shop and all permutations of the three purchased units.
            for (p, &x) in offers.iter().enumerate() {
                let mut next = r.clone();
                buy(c, t, &mut next, x, r.team.len());
                let pairs = if floor == 1 {
                    vec![None]
                } else {
                    offers[p + 1..].iter().copied().map(Some).collect()
                };
                for y in pairs {
                    let mut trial = next.clone();
                    if let Some(y) = y {
                        buy(c, t, &mut trial, y, 2);
                    }
                    for order in orders(trial.team.len()) {
                        let row = order
                            .iter()
                            .map(|&j| trial.team[j].clone())
                            .collect::<Vec<_>>();
                        let mut won = 0;
                        for (i, foe) in train.floors[floor - 1].iter().enumerate() {
                            for coin in [0, 1] {
                                let s = 35_070_000 + i as u32 * 2 + coin;
                                won += usize::from(
                                    fight(c, &row, &foe.team, s, Log::Result).winner == Winner::A,
                                );
                            }
                        }
                        if best.as_ref().is_none_or(|(w, _, _)| won > *w) {
                            best = Some((won, trial.clone(), row));
                        }
                    }
                }
            }
            let (_, mut next, order) = best?;
            for (to, u) in order.iter().enumerate() {
                let from = next.team.iter().position(|v| v.id == u.id).unwrap();
                if from != to {
                    next.act_with_log(c, t, Action::Reorder { from, to }, Log::Result)
                        .unwrap();
                }
            }
            assert_eq!(next.team, order);
            r = next;
        } else {
            for _ in 0..floor {
                let i = others(c, &r, 1).next()?;
                let pos = r.team.len();
                buy(c, t, &mut r, i, pos);
            }
        }
        play(c, t, &mut r);
    }
    Some(r)
}

fn menu(c: &Content, train: &Tower, t: &Tower, seed: u32, plan: &Plan, rank: bool) -> Option<Menu> {
    let mut r = prefix(c, train, t, seed, false)?;
    let a = offered(c, &r, "slot2", 2).0?;
    let (b, ordinary) = offered(c, &r, "slot3", 2);
    let choices = [ordinary?, a, b?];
    let i = others(c, &r, 1).next()?;
    if rank {
        // Avoid optimising the many ineligible draws. No later offer informs
        // the earlier purchases. Verify the shop and enemy remained identical.
        let next = prefix(c, train, t, seed, true)?;
        assert_eq!(r.offers, next.offers);
        assert_eq!(r.opponent, next.opponent);
        assert_eq!(r.rng, next.rng);
        r = next;
    }
    buy(c, t, &mut r, i, 3);
    let allies = r.team.iter().map(|u| u.looks[0].clone()).collect();
    let other = r.offers[choices[0]].as_ref()?.unit.looks[0].clone();
    let arms = choices.map(|i| {
        let mut team = r.clone();
        buy(c, t, &mut team, i, 1);
        score(c, train, t, &team, plan)
    });
    Some(Menu {
        seed,
        allies,
        other,
        arms,
    })
}

#[derive(Serialize)]
struct FusionMenu {
    seed: u32,
    allies: Vec<String>,
    third: bool,
    // Both arms have the same roster, nodes, colours, levels and directions.
    // Each can choose its own order on the training opponents.
    arms: [Score; 2],
    // Also try B in A's order and A in B's order. No later play in the cross-check.
    swapped: [u32; 2],
}

fn seals(c: &Content, t: &Tower, mut r: Run) -> [Run; 2] {
    r.act_with_log(c, t, Action::Fuse { from: 2, into: 1 }, Log::Result)
        .unwrap();
    let mut variants = [r.clone(), r];
    for (i, x) in variants.iter_mut().enumerate() {
        if i == 1 {
            x.act_with_log(c, t, Action::SwapTrigger, Log::Result)
                .unwrap();
        }
        assert_eq!(x.team[1].trigger, [Trigger::X20, Trigger::X21][i]);
        let u = &x.team[1];
        assert_eq!(u.nodes[0].dir, Side::Right);
        assert_eq!(u.nodes[0].parent, -1);
        // Both offensive actions follow one foe. Keep that choice fixed when
        // changing which event starts the chain.
        if u.nodes[1].parent != 0 || u.nodes[1].dir != Side::Up {
            let to = Place::Arrow {
                from: Some(u.nodes[0].key),
                dir: Side::Up,
            };
            let key = u.nodes[1].key;
            x.act_with_log(c, t, Action::MoveAbility { unit: 1, key, to }, Log::Result)
                .unwrap();
        }
        x.act_with_log(c, t, Action::Seal, Log::Result).unwrap();
        x.validate(c).unwrap();
    }
    let mut comparison = variants[1].team.clone();
    comparison[1].trigger = Trigger::X20;
    assert_eq!(comparison, variants[0].team);
    assert_eq!(variants[0].rng, variants[1].rng);
    variants
}

fn paired_seals(
    c: &Content,
    train: &Tower,
    t: &Tower,
    seed: u32,
    rank: bool,
) -> Option<([Run; 2], Vec<String>, bool)> {
    let mut r = prefix(c, train, t, seed, false)?;
    let a = offered(c, &r, "slot2", 2).0?;
    let b = offered(c, &r, "slot3", 2).0?;
    if rank {
        let next = prefix(c, train, t, seed, true)?;
        assert_eq!(r.offers, next.offers);
        assert_eq!(r.opponent, next.opponent);
        r = next;
    }
    buy(c, t, &mut r, a, 1);
    buy(c, t, &mut r, b, 2);
    assert!(!can_fuse(c, &r.team[1], &r.team[2]));
    let third = play(c, t, &mut r).winner == Winner::A;
    assert_eq!(r.floor, 4);
    assert!(can_fuse(c, &r.team[1], &r.team[2]));
    let helper = others(c, &r, 1).next()?;
    let mut variants = seals(c, t, r);
    for x in &mut variants {
        buy(c, t, x, helper, 4);
        x.validate(c).unwrap();
    }
    let allies = variants[0]
        .team
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 1)
        .map(|(_, u)| u.looks[0].clone())
        .collect();
    Some((variants, allies, third))
}

fn seal(
    c: &Content,
    train: &Tower,
    t: &Tower,
    seed: u32,
    plan: &Plan,
    rank: bool,
) -> Option<FusionMenu> {
    let (variants, allies, third) = paired_seals(c, train, t, seed, rank)?;
    let arms = std::array::from_fn(|i| score(c, train, t, &variants[i], plan));
    let swapped = std::array::from_fn(|j| {
        let fixed = Plan {
            full: true,
            follow: false,
            adapt: false,
            layout: vec![plan.layout[arms[j].order].clone()],
            show: None,
        };
        score(c, train, t, &variants[1 - j], &fixed).won
    });
    Some(FusionMenu {
        seed,
        allies,
        third,
        arms,
        swapped,
    })
}

#[path = "pieces/dual.rs"]
mod dual;
#[path = "pieces/guard.rs"]
mod guard;
#[path = "pieces/horizon.rs"]
mod horizon;
#[path = "pieces/recruit.rs"]
mod recruit;
#[path = "pieces/rows.rs"]
mod rows;
#[path = "pieces/persist.rs"]
mod persist;

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 6,
        "pieces CONTENT TRAIN_TOWER TEST_TOWER OUTPUT RUNS SEED [thin|full|follow|adaptive|all|continue|all-follow|menu|menu-follow|rank|rank-follow|seal|seal-rank|seal-follow|recruit|hunt|dual|clash|resume|save] [FIGHT_INDEX]"
    );
    let mode = a.get(6).map(String::as_str).unwrap_or("thin");
    if matches!(mode, "rows" | "rows-full") {
        return rows::study(&a, mode == "rows-full");
    }
    if mode == "persist" {
        return persist::study(&a);
    }
    if matches!(mode, "guard" | "guard-full") {
        return guard::study(&a, mode == "guard-full");
    }
    assert!(matches!(
        mode,
        "thin"
            | "full"
            | "follow"
            | "adaptive"
            | "all"
            | "continue"
            | "all-follow"
            | "menu"
            | "menu-follow"
            | "rank"
            | "rank-follow"
            | "seal"
            | "resume"
            | "save"
            | "clash"
            | "dual"
            | "recruit"
            | "hunt"
            | "seal-rank"
            | "seal-follow"
    ));
    let plan = Plan {
        full: mode != "thin",
        follow: matches!(
            mode,
            "follow" | "continue" | "all-follow" | "menu-follow" | "rank-follow" | "seal-follow"
        ),
        adapt: matches!(mode, "adaptive" | "all" | "continue" | "all-follow"),
        layout: orders(
            if matches!(
                mode,
                "all"
                    | "all-follow"
                    | "menu"
                    | "menu-follow"
                    | "rank"
                    | "rank-follow"
                    | "seal"
                    | "resume"
                    | "save"
                    | "clash"
                    | "dual"
                    | "recruit"
                    | "hunt"
                    | "seal-rank"
                    | "seal-follow"
            ) {
                5
            } else {
                3
            },
        ),
        show: a.get(7).map(|s| s.parse::<usize>().unwrap()),
    };
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    assert!(c.hero("slot1").is_some() && c.hero("slot2").is_some());
    let load = |s: &str| Tower::load(&c, &fs::read_to_string(s).unwrap()).unwrap();
    let (train, t) = (load(&a[1]), load(&a[2]));
    assert_ne!(train.floors[2], t.floors[2]);
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    let mut n = a[4].parse::<usize>().unwrap();
    let seed = a[5].parse::<u32>().unwrap();
    for i in seed..seed + 2_000_000 {
        let found = if matches!(mode, "resume" | "save") {
            horizon::trial(&c, &train, &t, i, &plan, mode == "resume").map(|record| {
                serde_json::to_writer(&mut out, &record).unwrap();
            })
        } else if matches!(mode, "dual" | "clash") {
            dual::trial(&c, &train, &t, i, &plan, mode == "dual").map(|record| {
                serde_json::to_writer(&mut out, &record).unwrap();
            })
        } else if matches!(mode, "recruit" | "hunt") {
            recruit::trial(&c, &train, &t, i, &plan, mode == "hunt").map(|record| {
                serde_json::to_writer(&mut out, &record).unwrap();
            })
        } else if mode.starts_with("seal") {
            seal(&c, &train, &t, i, &plan, mode != "seal").map(|record| {
                serde_json::to_writer(&mut out, &record).unwrap();
            })
        } else if matches!(mode, "menu" | "menu-follow" | "rank" | "rank-follow") {
            menu(&c, &train, &t, i, &plan, mode.starts_with("rank")).map(|record| {
                serde_json::to_writer(&mut out, &record).unwrap();
            })
        } else {
            trial(&c, &train, &t, i, &plan).map(|record| {
                serde_json::to_writer(&mut out, &record).unwrap();
            })
        };
        if found.is_some() {
            writeln!(out).unwrap();
            n -= 1;
            if n == 0 {
                break;
            }
        }
    }
    assert_eq!(n, 0, "insufficient eligible shops");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_ties_and_all_five_positions() {
        assert_eq!(
            orders(3),
            [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0]
            ]
        );
        let all = orders(5);
        assert_eq!(all.len(), 120);
        assert!(all.windows(2).all(|p| p[0] < p[1]));
        for mut p in all {
            p.sort();
            assert_eq!(p, [0, 1, 2, 3, 4]);
        }
    }
}
