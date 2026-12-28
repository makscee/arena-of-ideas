//! Counterfactuals on real ninth-floor teams. No opponent here is visible to an actual shop.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, BufWriter};
use std::{env, fs};

#[derive(Deserialize, Serialize)]
struct Board {
    team: Vec<Unit>,
    other: Vec<Option<Unit>>,
}

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    cleared: bool,
    board: Option<Board>,
}

struct Panel<'a> {
    c: &'a Content,
    foes: &'a [Trace],
    seed: u32,
    reps: u32,
}

#[derive(Serialize, Clone, Copy, Default)]
struct Score {
    wins: u32,
    draws: u32,
    first: u32,
    second: u32,
    flips: u32,
    fights: u32,
}
impl Panel<'_> {
    fn score(&self, a: &[Unit]) -> Score {
        let mut s = Score::default();
        for (i, t) in self.foes.iter().enumerate() {
            let b = &t.board.as_ref().unwrap().team;
            let mut rng = Rng(self.seed.wrapping_add(i as u32));
            for _ in 0..self.reps {
                let base = rng.draw() & !1;
                let x = fight(self.c, a, b, base, Log::Result).winner;
                let y = fight(self.c, a, b, base | 1, Log::Result).winner;
                s.first += u32::from(x == Winner::A);
                s.second += u32::from(y == Winner::A);
                s.flips += u32::from(x != y);
                s.draws += u32::from(x == Winner::Draw) + u32::from(y == Winner::Draw);
                s.fights += 2;
            }
        }
        s.wins = s.first + s.second;
        s
    }
}

#[derive(Serialize)]
struct Contrast {
    unit: usize,
    kind: &'static str,
    count: usize,
    high: Vec<Action>,
    low: Vec<Action>,
    train_high: u32,
    train_low: u32,
    hi: u32,
    lo: u32,
}

#[derive(Serialize)]
struct BoardCheck {
    seed: u32,
    cleared: bool,
    board: Board,
    base: Score,
    choices: Vec<Contrast>,
    blind: Vec<u32>,
    pivotal: usize,
    pair: Vec<[u32; 2]>,
}

fn measure(
    c: &Content,
    index: usize,
    all: &[Trace],
    n: usize,
    panels: (&Panel, &Panel),
    quiet: Trigger,
    seed: u32,
) -> BoardCheck {
    let t = &all[index];
    let b = t.board.as_ref().unwrap();
    let team = &b.team;
    let (pick, test) = panels;
    let train_base = pick.score(team);
    let base = test.score(team);
    let mut choices = vec![];
    let mut blind = vec![];
    let mut best = None;
    // Alternative discovery and evaluation use disjoint teams and fight seeds.
    let mut contrast = |unit, kind, options: Vec<(Action, Vec<Unit>)>| {
        if options.is_empty() {
            return;
        }
        let (mut h, mut l) = (None, None);
        let (mut high, mut low) = (train_base.wins, train_base.wins);
        for (j, (_, variant)) in options.iter().enumerate() {
            let w = pick.score(variant).wins;
            if w > high {
                h = Some(j);
                high = w;
            }
            if w < low {
                l = Some(j);
                low = w;
            }
        }
        let eval = |j: Option<usize>| {
            j.map_or((vec![], base.wins), |j| {
                (vec![options[j].0.clone()], test.score(&options[j].1).wins)
            })
        };
        let (ha, hi) = eval(h);
        let (la, lo) = eval(l);
        choices.push(Contrast {
            unit,
            kind,
            count: options.len() + 1,
            high: ha,
            low: la,
            train_high: high,
            train_low: low,
            hi,
            lo,
        });
    };
    let mut ranks = vec![];
    for i in 1..team.len() {
        let mut a = team.clone();
        a.swap(i - 1, i);
        ranks.push((Action::Reorder { from: i - 1, to: i }, a));
    }
    contrast(0, "order", ranks.clone());
    if ranks.len() > 1 {
        contrast(0, "back", ranks[1..].to_vec());
    }
    for (i, u) in team.iter().enumerate() {
        if let Some(alt) = &b.other[i] {
            let mut a = team.clone();
            a[i] = alt.clone();
            contrast(i, "trigger", vec![(Action::SwapTrigger, a)]);
        }
        if u.nodes.len() > 1 {
            let mut wires = vec![];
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
                    wires.push((act, a));
                }
            }
            contrast(i, "wire", wires);
        }
        // Diagnostic removal, never offered as a legal choice. The physical unit
        // still fights. Disable only this listener, on our team alone.
        let mut a = team.clone();
        a[i].trigger = quiet;
        let w = pick.score(&a).wins;
        if best.is_none_or(|(prev, _)| w < prev) {
            best = Some((w, i));
        }
        blind.push(test.score(&a).wins);
    }
    let mut pair = vec![];
    for (j, r) in all[..n].iter().enumerate().skip(index + 1) {
        let s = Panel {
            c,
            foes: std::slice::from_ref(r),
            seed: seed.wrapping_add((index * n + j) as u32),
            reps: 6,
        }
        .score(team);
        pair.push([s.wins, s.draws])
    }
    let board = Board {
        team: team.clone(),
        other: b.other.clone(),
    };
    BoardCheck {
        seed: t.seed,
        cleared: t.cleared,
        board,
        base,
        choices,
        blind,
        pivotal: best.unwrap().1,
        pair,
    }
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() >= 8,
        "duels CONTENT OUT BOARDS TRAIN TEST THREADS SEED SAMPLES..."
    );
    let mut c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let quiet = Trigger::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| *t >= Trigger::X0 && !c.triggers.contains_key(t))
        .expect("need a spare listener");
    c.triggers
        .insert(quiet, c.triggers[&Trigger::Start].clone());
    let arg = |k: usize| a[k].parse::<usize>().unwrap();
    let (train, test, threads, seed) = (arg(3), arg(4), arg(5), arg(6) as u32);
    let mut all = vec![];
    for src in &a[7..] {
        let lines = BufReader::new(fs::File::open(src).unwrap()).lines();
        for l in lines {
            let r: Trace = serde_json::from_str(&l.unwrap()).unwrap();
            if r.board.is_some() {
                all.push(r)
            }
        }
    }
    let mut rng = Rng(seed);
    for j in (1..all.len()).rev() {
        all.swap(j, rng.index(j + 1));
    }
    let mut seen = std::collections::BTreeSet::new();
    assert!(
        all.iter().all(|t| seen.insert(t.seed)),
        "overlapping climb seeds"
    );
    assert!(
        all.len() > train + test,
        "insufficient ninth-floor teams: {}",
        all.len()
    );
    let n = arg(2).min(all.len() - train - test);
    let pick = Panel {
        c: &c,
        foes: &all[n..n + train],
        seed: rng.draw(),
        reps: 1,
    };
    let verify = Panel {
        c: &c,
        foes: &all[n + train..n + train + test],
        seed: rng.draw(),
        reps: 2,
    };
    let duel_seed = rng.draw();
    let results = parallel_map(&(0..n).collect::<Vec<_>>(), threads, |&i| {
        measure(&c, i, &all, n, (&pick, &verify), quiet, duel_seed)
    });
    let out = BufWriter::new(fs::File::create(&a[1]).unwrap());
    serde_json::to_writer(
        out,
        &serde_json::json!({"train":train,"test":test,"pair_trials":12,
        "boards":results,"duel_seed":duel_seed, "test_seed":verify.seed,
        "test_foes":verify.foes.iter().map(|x|x.seed).collect::<Vec<_>>() }),
    )
    .unwrap();
}
