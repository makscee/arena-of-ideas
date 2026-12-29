//! Tune printed tier-one numbers only. All starts and both initiatives, including mirrors.
use arena_alchemy::*;
use serde_json::json;
use std::{fs, path::PathBuf};
#[derive(Default, Clone, Copy)]
struct Pair {
    points: u32,
    draws: u32,
    fast: u32,
    slow: u32,
    miss: u32,
    peak: u32,
}
fn duel(c: &Content, u: &Unit, v: &Unit) -> Pair {
    let mut p = Pair::default();
    for seed in 11402..11404 {
        let f = fight(
            c,
            std::slice::from_ref(u),
            std::slice::from_ref(v),
            seed,
            Log::Result,
        );
        p.points += if f.winner == Winner::A {
            2
        } else if f.winner == Winner::Draw {
            1
        } else {
            0
        };
        p.draws += u32::from(f.winner == Winner::Draw);
        p.fast += u32::from(f.turns == 1);
        p.slow += f.turns.saturating_sub(6);
        p.miss += u32::from(f.stats[0].triggers == 0);
        p.peak += f.biggest_hit.abs_diff(5).min(20);
    }
    p
}
fn update(c: &Content, a: &[Unit], grid: &mut [Vec<Pair>], i: usize) {
    for j in 0..a.len() {
        grid[i][j] = duel(c, &a[i], &a[j]);
        grid[j][i] = duel(c, &a[j], &a[i]);
    }
}
fn loss(grid: &[Vec<Pair>], trim: bool) -> f64 {
    let n = grid.len() as f64;
    let mut result = 0.;
    for row in grid {
        let mut points = 0;
        for m in row {
            result += f64::from(
                (if trim { 27 } else { 10 }) * m.draws + 55 * m.fast + 5 * m.slow + 50 * m.miss,
            ) + 0.08 * f64::from(m.peak);
            points += m.points;
        }
        let edge = (points as f64 / (4. * n) - 0.5).abs();
        if trim {
            result += n * (95. * (edge - 0.15).max(0.).powi(2));
        }
        result += n * (13. * edge.powi(2) + 375. * (edge - 0.22).max(0.).powi(2));
    }
    result
}
fn max_level(u: &Unit) -> u32 {
    if u.nodes[0].ability == Ability::Expose {
        2
    } else if u.trigger == Trigger::Start {
        4
    } else {
        3
    }
}
fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap());
    let trim = std::env::args().nth(2).as_deref() == Some("--trim");
    let path = dir.join("unfitted.json");
    let mut raw: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let c = Content::load_trial(&raw.to_string()).unwrap();
    let ids: Vec<_> = c
        .heroes
        .iter()
        .enumerate()
        .filter(|(_, h)| h.tier == 1)
        .map(|(i, _)| i)
        .collect();
    let mut units: Vec<_> = ids
        .iter()
        .map(|&i| make(&c, i as u32 + 1, &c.heroes[i]))
        .collect();
    for u in &mut units {
        u.p = u.p.clamp(1, 3);
        u.hp = u.hp.clamp(5, if trim { 9 } else { 11 });
        u.nodes[0].level = u.nodes[0].level.min(max_level(u));
    }
    let n = units.len();
    let mut grid = vec![vec![Pair::default(); n]; n];
    for i in 0..n {
        update(&c, &units, &mut grid, i);
    }
    let seed = std::env::args()
        .nth(3)
        .map_or(421048, |s| s.parse().unwrap());
    let mut rng = Rng(seed);
    let mut cost = loss(&grid, trim);
    let mut best = (cost, units.clone());
    let mut history = vec![cost];
    let rounds = n * if trim { 480 } else { 160 };
    for step in 0..rounds {
        let i = rng.index(n);
        let before = units[i].clone();
        let prev = grid.clone();
        let u = &mut units[i];
        match rng.index(4) {
            0 => u.p = 1 + rng.index(3) as u32,
            1 => u.nodes[0].level = 1 + rng.index(max_level(u) as usize) as u32,
            _ => u.hp = 5 + rng.index(if trim { 5 } else { 7 }) as u32,
        }
        if *u == before {
            continue;
        }
        update(&c, &units, &mut grid, i);
        let next = loss(&grid, trim);
        let temp = 0.1 + 12. * (1. - step as f64 / rounds as f64).powi(2);
        if next < cost || (rng.draw() as f64 / u32::MAX as f64) < ((cost - next) / temp).exp() {
            cost = next;
            if cost < best.0 {
                best = (cost, units.clone());
                history.push(cost)
            }
        } else {
            units[i] = before;
            grid = prev;
        }
    }
    for (u, &id) in best.1.iter().zip(&ids) {
        let h = &mut raw["heroes"][id];
        h["p"] = json!(u.p);
        h["hp"] = json!(u.hp);
        h["level"] = json!(u.nodes[0].level);
    }
    let content = serde_json::to_string_pretty(&raw).unwrap();
    let fitted = Content::load_trial(&content).unwrap();
    let info = json!({"rules_version":2,"original":c.fingerprint(),"fingerprint":fitted.fingerprint(),"seed":seed,"rounds":rounds,"improvements":history});
    fs::write(dir.join("fit.json"), info.to_string()).unwrap();
    fs::write(dir.join("content.json"), content).unwrap();
}
