//! Under a hidden opponent, does one visible change to OTHER allies reverse
//! the best choice for an otherwise identical fusion? No individual matchup
//! enters the decision. Pick a contrast, then repeat against two unseen panels.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, BufWriter, Write};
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
    foes: &'a [Trace],
    seed: u32,
    reps: u32,
}

impl Panel<'_> {
    fn wins(&self, team: &[Unit], offset: u32) -> i32 {
        let mut rng = Rng(self.seed.wrapping_add(offset));
        let mut wins = 0;
        for t in self.foes {
            let b = &t.board.as_ref().unwrap().team;
            for _ in 0..self.reps {
                let s = rng.draw() & !1;
                for coin in [0, 1] {
                    wins += i32::from(
                        fight(self.c, team, b, s | coin, Log::Result).winner == Winner::A,
                    );
                }
            }
        }
        wins
    }
    fn count(&self) -> i32 {
        2 * (self.foes.len() as i32) * (self.reps as i32)
    }
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Context {
    // All changes leave the subject's own position and all its pieces alone.
    Neighbours(usize), // exchange j and j+1
    Seal(usize),       // alternate last fusion on a different unit
    Control,           // same board again with independent RNG
}
struct Case {
    change: Context,
    team: Vec<Unit>,
    offset: u32,
    played: i32,
}
impl Case {
    fn new(change: Context, team: Vec<Unit>, train: &Panel) -> Self {
        let offset = if matches!(change, Context::Control) {
            987_595
        } else {
            0
        };
        let played = train.wins(&team, offset);
        Self {
            change,
            team,
            offset,
            played,
        }
    }
}

#[derive(Serialize)]
struct Comparison {
    seed: u32,
    unit: usize,
    size: usize,
    kind: &'static str,
    context: &'static str,
    change: Option<Context>,
    action: Option<Action>,
    train: [i32; 4],
    first: [i32; 4],
    second: [i32; 4],
    trained: i32,
    tests: i32,
}

// Arms: as played, candidate, context only, context + candidate.
// Maximise the *smaller* of two advantages pointing in opposite directions.
// Use only the training panel. Avoid a comparison against a crippled context.
fn rank(v: [i32; 4], n: i32) -> (bool, i32, i32, i32) {
    let [a, b, c, d] = v;
    let reversal = (a - b).min(d - c).max((b - a).min(c - d));
    let balance = (a.max(b) - c.max(d)).abs();
    (
        balance * 10 <= n,
        reversal,
        -balance,
        a.max(b).min(c.max(d)),
    )
}

fn altered(team: &[Unit], i: usize, alt: &Unit) -> Vec<Unit> {
    let mut t = team.to_vec();
    t[i] = alt.clone();
    t
}

fn check(x: &Trace, train: &Panel, tests: [&Panel; 2]) -> Vec<Comparison> {
    let b = x.board.as_ref().unwrap();
    let team = &b.team;
    let mut scenarios = vec![];
    for j in 0..team.len() {
        if j + 1 < team.len() {
            let mut t = team.clone();
            t.swap(j, j + 1);
            scenarios.push(Case::new(Context::Neighbours(j), t, train));
        }
        if let Some(other) = &b.other[j] {
            scenarios.push(Case::new(Context::Seal(j), altered(team, j, other), train));
        }
    }
    scenarios.push(Case::new(Context::Control, team.clone(), train));
    let mut rows = vec![];
    let base = train.wins(team, 0);
    for (i, u) in team.iter().enumerate() {
        if u.nodes.len() < 2 {
            continue;
        }
        let mut choices = vec![];
        if let Some(other) = &b.other[i] {
            choices.push(("trigger", Action::SwapTrigger, other.clone()));
        }
        for a in sane_move_actions(train.c, u, i) {
            if let Action::MoveAbility { key, to, .. } = a {
                let next = u.move_ability(train.c, key, to).unwrap();
                if next.view(train.c).nodes.iter().any(|p| {
                    let want = train.c.abilities[&p.node.ability].likes;
                    want != Affinity::Any && p.reach.side != want
                }) {
                    continue;
                }
                choices.push(("wire", a, next));
            }
        }
        let alternatives: Vec<_> = choices
            .iter()
            .map(|(_, _, v)| train.wins(&altered(team, i, v), 0))
            .collect();
        for context in ["order", "ally", "noise"] {
            let eligible: Vec<_> = scenarios
                .iter()
                .filter(|s| match s.change {
                    Context::Neighbours(j) => context == "order" && j != i && j + 1 != i,
                    Context::Seal(j) => context == "ally" && j != i,
                    Context::Control => context == "noise",
                })
                .collect();
            for kind in ["trigger", "wire"] {
                let mut best = None;
                for (j, (k, _, v)) in choices.iter().enumerate() {
                    if *k != kind {
                        continue;
                    }
                    for (g, s) in eligible.iter().enumerate() {
                        let trial = [
                            base,
                            alternatives[j],
                            s.played,
                            train.wins(&altered(&s.team, i, v), s.offset),
                        ];
                        let score = rank(trial, train.count());
                        if best.is_none_or(|(prev, _, _, _)| score > prev) {
                            best = Some((score, trial, j, g));
                        }
                    }
                }
                let mut output = Comparison {
                    seed: x.seed,
                    unit: i,
                    size: u.nodes.len(),
                    kind,
                    context,
                    change: None,
                    action: None,
                    train: [0; 4],
                    first: [0; 4],
                    second: [0; 4],
                    trained: train.count(),
                    tests: tests[0].count(),
                };
                if let Some((_, trial, j, g)) = best {
                    let (_, a, v) = &choices[j];
                    let s = eligible[g];
                    let eval = |p: &Panel| {
                        [
                            p.wins(team, 0),
                            p.wins(&altered(team, i, v), 0),
                            p.wins(&s.team, s.offset),
                            p.wins(&altered(&s.team, i, v), s.offset),
                        ]
                    };
                    output.train = trial;
                    output.change = Some(s.change);
                    output.action = Some(a.clone());
                    // If the training scores have the same ordering, this is
                    // already a miss. Keep zeros in all denominators.
                    if rank(trial, train.count()).1 > 0 {
                        output.first = eval(tests[0]);
                        output.second = eval(tests[1]);
                    }
                }
                rows.push(output);
            }
        }
    }
    rows
}
fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 8,
        "visible CONTENT OUT BOARDS TRAIN TEST THREADS SEED SAMPLES..."
    );
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let n = |i: usize| a[i].parse::<usize>().unwrap();
    let mut all = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for p in &a[7..] {
        for line in BufReader::new(fs::File::open(p).unwrap()).lines() {
            let t: Trace = serde_json::from_str(&line.unwrap()).unwrap();
            assert!(seen.insert(t.seed));
            if t.board.is_some() {
                all.push(t);
            }
        }
    }
    let mut rng = Rng(n(6) as u32);
    for j in (1..all.len()).rev() {
        all.swap(j, rng.index(j + 1));
    }
    let (b, p, q) = (n(2), n(3), n(4));
    assert!(b + p + 2 * q <= all.len(), "not enough boards");
    let train = Panel {
        c: &c,
        foes: &all[b..b + p],
        seed: rng.draw(),
        reps: 1,
    };
    let tests: [_; 2] = std::array::from_fn(|i| Panel {
        c: &c,
        foes: &all[b + p + i * q..b + p + i * q + q],
        seed: rng.draw(),
        reps: 2,
    });
    let results = parallel_map(&all[..b], n(5), |t| {
        check(t, &train, [&tests[0], &tests[1]])
    });
    let mut out = BufWriter::new(fs::File::create(&a[1]).unwrap());
    for r in results.iter().flatten() {
        serde_json::to_writer(&mut out, &r).unwrap();
        writeln!(out).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_crossing_counts() {
        assert_eq!(rank([31, 37, 35, 29], 64).1, 6);
        assert_eq!(rank([37, 31, 29, 35], 64).1, 6);
        assert!(rank([10, 30, 20, 40], 64).1 < 0);
        assert!(!rank([30, 31, 10, 5], 64).0);
    }
}
