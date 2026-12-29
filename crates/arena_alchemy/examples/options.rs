//! Do two *reasonable* versions of one team beat different opponents?
//! Select one alternative on discovery opponents. Check it on unseen teams.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, BufWriter};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    board: Option<Board>,
}
#[derive(Deserialize)]
struct Board {
    team: Vec<Unit>,
    other: Vec<Option<Unit>>,
}
struct Panel<'a> {
    c: &'a Content,
    opponents: &'a [Trace],
    seed: u32,
    reps: u32,
}
impl Panel<'_> {
    fn wins(&self, team: &[Unit], offset: u32) -> Vec<u32> {
        let mut rng = Rng(self.seed.wrapping_add(offset));
        self.opponents
            .iter()
            .map(|t| {
                let opp = &t.board.as_ref().unwrap().team;
                let mut wins = 0;
                for _ in 0..self.reps {
                    let s = rng.draw() & !1;
                    for coin in [0, 1] {
                        wins += u32::from(
                            fight(self.c, team, opp, s | coin, Log::Result).winner == Winner::A,
                        );
                    }
                }
                wins
            })
            .collect()
    }
}
#[derive(Default, Serialize, Clone, Copy)]
struct Trade {
    gain: i32,   // signed total wins versus the current team
    better: u32, // number of enemies the alternative beats reliably and the base struggles against
    worse: u32,
    delta: u32, // number of enemies with at least half the games swinging
    near: u32,  // swings by at least 1/4
}
fn trade(a: &[u32], b: &[u32], reps: u32) -> Trade {
    let mut t = Trade::default();
    for (&x, &y) in a.iter().zip(b) {
        t.gain += y as i32 - x as i32;
        t.better += u32::from(y * 2 >= reps * 3 && x * 2 <= reps);
        t.worse += u32::from(x * 2 >= reps * 3 && y * 2 <= reps);
        t.delta += u32::from(x.abs_diff(y) >= reps);
        t.near += u32::from(x.abs_diff(y) * 2 >= reps);
    }
    t
}

#[derive(Serialize)]
struct Choice {
    kind: &'static str,
    unit: usize,
    size: usize,
    count: usize,
    action: Option<Action>,
    train: Trade,
    test: Trade,
    // Preserve the actual score against every test board for counterexamples.
    results: Vec<u32>,
}
#[derive(Serialize)]
struct Checks {
    seed: u32,
    base: Vec<u32>,
    noise: Trade,
    choices: Vec<Choice>,
}

fn check(c: &Content, t: &Trace, pick: &Panel, test: &Panel) -> Checks {
    let board = t.board.as_ref().unwrap();
    let team = &board.team;
    let (a, b) = (pick.wins(team, 0), test.wins(team, 0));
    let noise = trade(&b, &test.wins(team, 78613), test.reps);
    let mut choices = vec![];
    let mut measure = |kind, i: usize, variants: Vec<(Action, Vec<Unit>)>| {
        let mut best = None;
        let count = variants.len();
        for (action, units) in variants {
            let d = trade(&a, &pick.wins(&units, 0), pick.reps);
            // Prefer a two-way trade. Break ties in favour of similar overall results.
            let value = (d.better.min(d.worse), -d.gain.abs(), d.delta);
            if best.as_ref().is_none_or(|(prev, _, _, _)| value > *prev) {
                best = Some((value, action, d, units));
            }
        }
        let (action, train, results) = match best {
            None => (None, Trade::default(), b.clone()),
            Some((_, act, train, units)) => (Some(act), train, test.wins(&units, 0)),
        };
        let eval = trade(&b, &results, test.reps);
        choices.push(Choice {
            kind,
            unit: i,
            size: team[i].nodes.len(),
            count,
            action,
            train,
            test: eval,
            results,
        });
    };
    let mut positions = vec![];
    let mut front = vec![];
    for from in 0..team.len() {
        for to in 0..team.len() {
            if from == to || from == to + 1 {
                continue;
            } // adjacent insertions are identical in both directions
            let mut alt = team.clone();
            let moved = alt.remove(from);
            alt.insert(to, moved);
            let dest = if from == 0 || to == 0 {
                &mut front
            } else {
                &mut positions
            };
            dest.push((Action::Reorder { from, to }, alt));
        }
    }
    measure("front", 0, front);
    measure("back", 0, positions);
    for (i, u) in team.iter().enumerate() {
        if u.nodes.len() < 2 {
            continue;
        }
        let trigger = board.other[i]
            .iter()
            .map(|v| {
                let mut alt = team.clone();
                alt[i] = v.clone();
                (Action::SwapTrigger, alt)
            })
            .collect();
        measure("trigger", i, trigger);
        let mut variants = vec![];
        for act in sane_move_actions(c, u, i) {
            if let Action::MoveAbility { key, to, .. } = act {
                let mut a = team.clone();
                a[i] = u.move_ability(c, key, to).unwrap();
                if a[i].view(c).nodes.iter().any(|v| {
                    let want = c.abilities[&v.node.ability].likes;
                    want != Affinity::Any && want != v.reach.side
                }) {
                    continue;
                }
                variants.push((act, a));
            }
        }
        measure("wire", i, variants);
    }
    Checks {
        seed: t.seed,
        base: b,
        noise,
        choices,
    }
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 8,
        "options CONTENT OUTPUT BOARDS TRAIN TEST THREADS SEED SAMPLES..."
    );
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let arg = |k: usize| a[k].parse::<usize>().unwrap();
    let (train, test, threads, seed) = (arg(3), arg(4), arg(5), arg(6) as u32);
    let mut all = vec![];
    for path in &a[7..] {
        for line in BufReader::new(fs::File::open(path).unwrap()).lines() {
            let t: Trace = serde_json::from_str(&line.unwrap()).unwrap();
            if t.board.is_some() {
                all.push(t);
            }
        }
    }
    let mut rng = Rng(seed);
    for j in (1..all.len()).rev() {
        all.swap(j, rng.index(j + 1));
    }
    let mut seen = std::collections::BTreeSet::new();
    assert!(all.iter().all(|t| seen.insert(t.seed)));
    assert!(all.len() > train + test);
    let n = arg(2).min(all.len() - train - test);
    let (train_seed, test_seed) = (rng.draw(), rng.draw());
    let pick = Panel {
        c: &c,
        opponents: &all[n..n + train],
        seed: train_seed,
        reps: 2,
    };
    let verify = Panel {
        c: &c,
        opponents: &all[n + train..n + train + test],
        seed: test_seed,
        reps: 4,
    };
    let checks = parallel_map(&all[..n], threads, |t| check(&c, t, &pick, &verify));
    let ids: Vec<_> = verify.opponents.iter().map(|t| t.seed).collect();
    serde_json::to_writer(
        BufWriter::new(fs::File::create(&a[1]).unwrap()),
        &serde_json::json!({"train":train,"test":test,"test_reps":verify.reps,"foes":ids,
          "test_seed":test_seed,"checks":checks}),
    )
    .unwrap();
}
