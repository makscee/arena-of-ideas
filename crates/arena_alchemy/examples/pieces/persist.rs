//! Did the purchases which followed the seal favour their original trigger?
//! Replay both complete runs and use three new panels at floor six. The
//! practice panel only ranks formations. Neither grading panel feeds play.
//! The last control restores the original two-node holder on each board,
//! preserving every other ally. This is a diagnostic on copies of the teams.
use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Input {
    seed: u32,
    order: Vec<usize>,
    wins: [[u32; 2]; 2],
    clear: [bool; 2],
}

#[derive(Serialize)]
struct Panel {
    // All arrays keep order A, B. Each order was selected before validation.
    played: [u32; 2],
    common: [u32; 2],
    best: [u32; 2],
    a_order: [u32; 2],
    b_order: [u32; 2],
}

#[derive(Serialize)]
struct Check {
    orders: [Vec<usize>; 3],
    tests: [Panel; 2],
}

#[derive(Serialize)]
struct Retest {
    team: Vec<Unit>,
    slot: usize,
    shops: Vec<Vec<String>>,
    bought: Vec<Vec<String>>,
    stacked: Vec<Vec<String>>,
    actual: Check,
    original: Check,
}

#[derive(Serialize)]
struct Record {
    seed: u32,
    arms: [Retest; 2],
}

fn grade(c: &Content, panels: [&Tower; 3], team: &[Unit], slot: usize, seed: u32) -> Check {
    let point = |indices: &[usize], pool: usize| {
        let p = indices.iter().position(|&i| i == slot).unwrap();
        let mut line = indices.iter().map(|&i| team[i].clone()).collect::<Vec<_>>();
        let mut value = [0; 2];
        for (k, tr) in [Trigger::X20, Trigger::X21].into_iter().enumerate() {
            line[p].trigger = tr;
            line[p].validate(c).unwrap();
            let foes = &panels[pool].floors[5];
            assert_eq!(foes.len(), 16);
            for (j, foe) in foes.iter().enumerate() {
                let b = seed
                    .wrapping_mul(150037)
                    .wrapping_add(1000 * pool as u32 + 2 * j as u32)
                    & !1;
                for coin in [0, 1] {
                    value[k] += u32::from(
                        fight(c, &line, &foe.team, b | coin, Log::Result).winner == Winner::A,
                    );
                }
            }
        }
        value
    };
    let perms = orders(team.len());
    let mut best = [(0, 0); 3];
    for (i, p) in perms.iter().enumerate() {
        let [a, b] = point(p, 0);
        for (v, w) in [a + b, a, b].into_iter().zip(&mut best) {
            if v > w.0 {
                *w = (v, i);
            }
        }
    }
    let chosen = best.map(|(_, i)| perms[i].clone());
    let tests = std::array::from_fn(|i| {
        let a_order = point(&chosen[1], 1 + i);
        let b_order = point(&chosen[2], 1 + i);
        Panel {
            played: point(&perms[0], 1 + i),
            common: point(&chosen[0], 1 + i),
            best: [a_order[0], b_order[1]],
            a_order,
            b_order,
        }
    });
    Check {
        orders: chosen,
        tests,
    }
}

pub(super) fn study(a: &[String]) {
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let load = |i: usize| Tower::load(&c, &fs::read_to_string(&a[i]).unwrap()).unwrap();
    let (train, t) = (load(1), load(2));
    let panels = [load(7), load(8), load(9)];
    let all = [&train, &t, &panels[0], &panels[1], &panels[2]];
    for (j, p) in all.iter().enumerate() {
        for q in &all[..j] {
            assert_ne!(p.floors[5], q.floors[5]);
        }
    }
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    for line in fs::read_to_string(&a[4]).unwrap().lines() {
        let r: Input = serde_json::from_str(line).unwrap();
        let seed = r.seed;
        let (mut pair, _, _) = paired_seals(&c, &train, &t, seed, true).unwrap();
        let arms = std::array::from_fn(|i| {
            let start = &mut pair[i];
            let original = start.team[1].clone();
            let tr = original.trigger;
            let keys = original.nodes.iter().map(|n| n.key).collect::<Vec<_>>();
            horizon::line_up(&c, &t, start, &r.order);
            let trace = continue_run(
                &c,
                &t,
                start.clone(),
                BotConfig::new(Skill::Skilled, Strategy::FreePlay),
            );
            assert_eq!(r.clear[i], trace.run.won);
            let path = &trace.floors[..3];
            let f = &path[2];
            assert_eq!(f.floor, 6);
            let slot = f
                .team
                .iter()
                .position(|u| {
                    u.trigger == tr && keys.iter().all(|k| u.nodes.iter().any(|n| n.key == *k))
                })
                .unwrap();
            // The original rematches must reproduce exactly before changing opponents.
            let mut board = f.team.clone();
            for (k, which) in [Trigger::X20, Trigger::X21].into_iter().enumerate() {
                board[slot].trigger = which;
                let mut wins = 0;
                for (j, foe) in train.floors[5].iter().enumerate() {
                    let s = seed.wrapping_mul(9317).wrapping_add(6000 + j as u32 * 2) & !1;
                    for coin in [0, 1] {
                        wins += u32::from(
                            fight(&c, &board, &foe.team, s | coin, Log::Result).winner == Winner::A,
                        );
                    }
                }
                assert_eq!(wins, r.wins[i][k]);
            }
            board[slot] = original;
            let mut diagnostic = f.shop_start.clone();
            diagnostic.team = board.clone();
            diagnostic.offers.fill(None);
            diagnostic.bench.fill(None);
            diagnostic.validate(&c).unwrap();
            let score = |line: &[Unit]| grade(&c, panels.each_ref(), line, slot, seed);
            let actual = score(&f.team);
            // Both statistics and wiring of the original bearer are restored.
            Retest {
                slot,
                team: f.team.clone(),
                shops: path
                    .iter()
                    .map(|v| {
                        v.shop_start
                            .offers
                            .iter()
                            .flatten()
                            .map(|o| o.unit.looks[0].clone())
                            .collect()
                    })
                    .collect(),
                bought: path.iter().map(|v| v.bought_heroes.clone()).collect(),
                stacked: path.iter().map(|v| v.stacked_heroes.clone()).collect(),
                actual,
                original: score(&board),
            }
        });
        serde_json::to_writer(&mut out, &Record { seed, arms }).unwrap();
        writeln!(out).unwrap();
    }
}
