//! Search only the small integer base stats of the first tier. Freeze all actions.
//! The search never sees a generated tower, a player's shop, or a later floor.
use arena_alchemy::*;
use serde_json::json;
use std::{collections::BTreeMap, env, fs};

#[derive(Clone, Copy, Default)]
struct Outcome {
    win: u32,
    draw: u32,
    instant: u32,
}
struct Table {
    stats: Vec<(u32, u32, u32)>,
    names: Vec<String>,
    outcomes: Vec<Vec<Outcome>>,
}
impl Table {
    fn new(c: &Content, max_hp: u32, levels: bool) -> Self {
        let starters: Vec<_> = c.heroes.iter().filter(|h| h.tier == 1).collect();
        let stats: Vec<_> = (1..=4)
            .flat_map(|p| (4..=max_hp).map(move |hp| (p, hp)))
            .flat_map(|(p, hp)| (if levels { 1..=3 } else { 2..=2 }).map(move |lv| (p, hp, lv)))
            .collect();
        let mut units = vec![];
        for h in &starters {
            for &(p, hp, lv) in &stats {
                let mut u = make(c, 1, h);
                (u.p, u.hp) = (p, hp);
                u.nodes[0].level = lv;
                units.push([u]);
            }
        }
        let outcomes = units
            .iter()
            .map(|a| {
                units
                    .iter()
                    .map(|b| {
                        let mut r = Outcome::default();
                        for seed in [428, 429] {
                            let f = fight(c, a, b, seed, Log::Result);
                            r.win += u32::from(f.winner == Winner::A);
                            r.draw += u32::from(f.winner == Winner::Draw);
                            r.instant += u32::from(f.turns == 1);
                        }
                        r
                    })
                    .collect()
            })
            .collect();
        Self {
            stats,
            names: starters.iter().map(|h| h.name.clone()).collect(),
            outcomes,
        }
    }
    fn eval(&self, choices: &[usize], fair: i32, show: bool) -> i32 {
        let len = self.stats.len();
        let mut penalty = 0;
        let mut total = (0, 0);
        let mut data = BTreeMap::new();
        for (i, &v) in choices.iter().enumerate() {
            let (mut w, mut d, mut k) = (0, 0, 0);
            for (j, &z) in choices.iter().enumerate() {
                let r = self.outcomes[i * len + v][j * len + z];
                w += r.win;
                d += r.draw;
                k += r.instant;
            }
            let (p, hp, lv) = self.stats[v];
            total.0 += d;
            total.1 += k;
            // [0,2n] outright victories. The real climb charges a life for a draw.
            let delta = (w as i32 - choices.len() as i32 + 1).abs();
            // Negative values tighten the band of viable starts. Penalise an
            // automatic win or a starter with no useful matchup directly.
            penalty += if fair < 0 {
                d as i32 * 28
                    + k as i32 * 24
                    + 3 * delta
                    + 100 * (delta + fair).max(0).pow(2)
                    + 4 * (lv as i32 - 2).abs()
            } else {
                d as i32 * 28
                    + k as i32 * 15
                    + fair * (delta.saturating_sub(3).max(0).pow(2) + delta) / 2
            } + 6 * (p as i32 - 2).abs()
                + 2 * (hp as i32 - 6).abs();
            if show {
                data.insert(&self.names[i], (p, hp, w, d, k, lv));
            }
        }
        if show {
            println!(
                "{}",
                json!({"stats":data,"draws":total.0,"instant":total.1,"pairs":2*choices.len().pow(2),"loss":penalty,"fair":fair})
            );
        }
        penalty
    }
}
// Evaluate exactly the printed values, including those outside the original
// search grid. The trial writer can change one input without editing a roster.
fn pairs(mut c: Content) {
    c.law.probe.count_nodes = true;
    let pool: Vec<_> = c.heroes.iter().filter(|h| h.tier == 1).collect();
    for a in &pool {
        let own = [make(&c, 1, a)];
        for b in &pool {
            let other = [make(&c, 2, b)];
            let mut rng = Rng(46971253);
            let mut r = Outcome::default();
            let mut active = 0;
            let mut turns = 0;
            let mut fatigue = 0;
            for _ in 0..32 {
                let key = rng.draw() & !1;
                for seed in [key, key | 1] {
                    let f = fight(&c, &own, &other, seed, Log::Result);
                    r.win += u32::from(f.winner == Winner::A);
                    r.draw += u32::from(f.winner == Winner::Draw);
                    r.instant += u32::from(f.turns == 1);
                    active += u32::from(f.stats[0].completed_nodes > 0);
                    turns += f.turns;
                    fatigue += u32::from(f.turns >= c.fatigue_turn);
                }
            }
            println!(
                "{}",
                json!({
                    "own":a.name,"enemy":b.name,"battles":64,"win":r.win,
                    "draw":r.draw,"first":r.instant,"worked":active,
                    "turns":turns,"long":fatigue,
                })
            );
        }
    }
}

// Recover the hidden floor-one opponent for *finished* simulations only.
// Run::new draws this opponent before the first offer using the run seed.
fn picks(c: &Content, a: &[String]) {
    let tower = Tower::load(c, &fs::read_to_string(&a[2]).unwrap()).unwrap();
    let start = a[3].parse::<u32>().unwrap();
    let count = a[4].parse::<u32>().unwrap();
    for seed in start..start + count {
        let run = Run::new(c, &tower, seed);
        let [enemy] = run.opponent.team.as_slice() else {
            panic!("expected exactly one starter")
        };
        let [name] = enemy.looks.as_slice() else {
            panic!("expected a starter without fusion")
        };
        let h = c.heroes.iter().find(|h| &h.name == name).unwrap();
        let card = make(c, 1, h);
        assert_eq!(h.tier, 1);
        assert_eq!((card.p, card.hp), (enemy.p, enemy.hp));
        assert_eq!(card.trigger, enemy.trigger);
        assert_eq!(enemy.nodes.len(), 1);
        assert_eq!(card.nodes[0].ability, enemy.nodes[0].ability);
        assert_eq!(card.nodes[0].level, enemy.nodes[0].level);
        assert_eq!(card.nodes[0].dir, enemy.nodes[0].dir);
        println!("{}", json!({"seed":seed, "enemy": name}));
    }
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    if a.get(1).is_some_and(|s| s == "--picks") {
        picks(&c, &a);
        return;
    }
    if a.get(1).is_some_and(|s| s == "--pairs") {
        pairs(c);
        return;
    }
    let t = Table::new(
        &c,
        a[1].parse().unwrap(),
        a.get(2).is_some_and(|s| s == "levels"),
    );
    let base = vec![t.stats.iter().position(|&x| x == (2, 5, 2)).unwrap(); t.names.len()];
    t.eval(&base, 0, true);
    for fair in if a.len() > 2 {
        [-8, -7, -6, -5]
    } else {
        [1, 4, 12, 30]
    } {
        let mut rng = Rng(a.get(3).map_or(2371, |s| s.parse().unwrap()));
        let mut best = base.clone();
        let mut best_score = i32::MAX;
        for _ in 0..15 {
            let mut cur = best.clone();
            let mut score = t.eval(&cur, fair, false);
            for j in 0..18_000 {
                let i = rng.index(cur.len());
                let old = std::mem::replace(&mut cur[i], rng.index(t.stats.len()));
                let next = t.eval(&cur, fair, false);
                let heat = (18000 - j) as f64 / 180.;
                if next < score
                    || ((score - next) as f64 / heat).exp() > rng.draw() as f64 / (u32::MAX as f64)
                {
                    score = next;
                    if next < best_score {
                        best_score = next;
                        best.clone_from(&cur);
                    }
                } else {
                    cur[i] = old;
                }
            }
        }
        t.eval(&best, fair, true);
    }
}
