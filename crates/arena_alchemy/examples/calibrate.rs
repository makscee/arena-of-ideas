//! Cheap mechanical screen only. Earn a place in real, regrown shop runs
//! by replacing the same seat on a sample of independently grown teams.
//! See theory/expansion/README.md for the decision statistic.
use arena_alchemy::*;
use serde::Deserialize;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::{env, fs};

#[derive(Deserialize)]
struct Variant {
    hero: Hero,
    den: u32,
}

#[derive(Default)]
struct Tally {
    fights: u64,
    wins: u64,
    blank: u64,
    draws: u64,
    fired: u64,
    worked: u64,
    front: u64,
    spent: u64,
    massive: u64,
    turns: u64,
    changes: u64,
}

struct Seat {
    allies: Vec<Unit>,
    /// Which way ties are broken must not depend on the name or stats.
    positions: Vec<usize>,
    practice: Vec<(usize, u32)>,
    held: Vec<(usize, u32)>,
}

fn draw(rng: &mut Rng, teams: &[Opponent], count: usize) -> Vec<(usize, u32)> {
    let mut ids = (0..teams.len()).collect::<Vec<_>>();
    (0..count.min(ids.len()))
        .map(|i| {
            let k = i + rng.index(ids.len() - i);
            ids.swap(k, i);
            (ids[i], rng.draw() & !1)
        })
        .collect()
}

fn tasks(
    floor: usize,
    seed: u32,
    teams: &[Opponent],
    practice: &[Opponent],
    held: &[Opponent],
    scale: usize,
) -> Vec<Seat> {
    let mut rng = Rng(seed.wrapping_add(floor as u32 * 19763));
    draw(&mut rng, teams, scale)
        .into_iter()
        .map(|(i, _)| {
            let mut allies = teams[i].team.clone();
            let k = rng.index(allies.len());
            allies.remove(k);
            let mut positions = vec![k];
            for p in [0, 1, allies.len()] {
                if p <= allies.len() && !positions.contains(&p) {
                    positions.push(p);
                }
            }
            Seat {
                allies,
                positions,
                practice: draw(&mut rng, practice, 5),
                held: draw(&mut rng, held, 10),
            }
        })
        .collect()
}

fn trial(
    c: &Content,
    hero: &Hero,
    seats: &[Seat],
    practice: &[Opponent],
    held: &[Opponent],
    quiet: Trigger,
) -> Tally {
    let mut out = Tally::default();
    let unit = make(c, 1_000_000, hero);
    for seat in seats {
        let mut lineup = seat.allies.clone();
        let mut pos = seat.positions[0];
        let mut best = None;
        if seat.positions.len() > 1 {
            for &k in &seat.positions {
                lineup.insert(k, unit.clone());
                let mut total = 0;
                for &(i, seed) in &seat.practice {
                    for s in [seed, seed | 1] {
                        let f = fight(c, &lineup, &practice[i].team, s, Log::Result);
                        total += usize::from(f.winner == Winner::A);
                    }
                }
                lineup.remove(k);
                if best.is_none_or(|b| total > b) {
                    pos = k;
                    best = Some(total)
                }
            }
        }
        lineup.insert(pos, unit.clone());
        let mut blank = lineup.clone();
        blank[pos].trigger = quiet;
        for &(i, seed) in &seat.held {
            for s in [seed, seed | 1] {
                let f = fight(c, &lineup, &held[i].team, s, Log::Result);
                let b = fight(c, &blank, &held[i].team, s, Log::Result);
                let won = f.winner == Winner::A;
                out.fights += 1;
                out.wins += u64::from(won);
                out.blank += u64::from(b.winner == Winner::A);
                out.draws += u64::from(f.winner == Winner::Draw);
                out.fired += u64::from(f.stats[pos].triggers > 0);
                out.worked += u64::from(f.stats[pos].completed_nodes > 0);
                out.front += u64::from(pos == 0);
                out.spent += u64::from(f.spent);
                out.massive += u64::from(f.biggest_hit >= 1_000_000);
                out.turns += u64::from(f.turns);
                out.changes += u64::from(won != (b.winner == Winner::A));
            }
        }
    }
    out
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let fixed = args.len() == 6 && args[5] == "--fixed";
    assert!(
        args.len() == 5 || fixed,
        "calibrate CONTENT VARIANTS FIELD SEED BOARDS [--fixed]"
    );
    let mut c = Content::load(&fs::read_to_string(&args[0]).unwrap()).unwrap();
    c.law.probe.count_nodes = true;
    let quiet = Trigger::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| *t >= Trigger::X0 && !c.triggers.contains_key(t))
        .expect("need spare quiet listener");
    c.triggers
        .insert(quiet, c.triggers[&Trigger::Start].clone());
    let variants: Vec<Variant> = serde_json::from_slice(&fs::read(&args[1]).unwrap()).unwrap();
    let read = |key| -> Tower {
        serde_json::from_slice(&fs::read(Path::new(&args[2]).join(format!("{key}.json"))).unwrap())
            .unwrap()
    };
    let [teams, practice, held] = ["practice", "test", "check"].map(read);
    let seed = args[3].parse().unwrap();
    let scale = args[4].parse().unwrap();
    let mut w = BufWriter::new(std::io::stdout().lock());
    writeln!(w,"variant,hero,tier,p,hp,level,den,floor,fights,wins,blank,draws,fired,worked,front,spent,massive,turns,changes").unwrap();
    for (i, &open) in c.tiers.iter().enumerate() {
        for floor in [open, open + 1, 9] {
            let j = floor - 1;
            let seats = tasks(
                floor,
                seed,
                &teams.floors[j],
                &practice.floors[j],
                &held.floors[j],
                scale,
            );
            for (id, v) in variants
                .iter()
                .enumerate()
                .filter(|(_, v)| v.hero.tier == i + 1)
            {
                let h = &v.hero;
                let original = c.hero(&h.name).expect("unknown hero");
                assert_eq!(
                    (original.trigger, original.ability, original.side),
                    (h.trigger, h.ability, h.side)
                );
                assert!(h.hp > 0 && h.p > 0 && h.level > 0 && (1..=4).contains(&v.den));
                assert!(v.den == 1 || matches!(h.ability, Ability::Blessing | Ability::Grow));
                if fixed {
                    // This mode changes only the proposed body's printed numbers.
                    // Keep the author's shared conversion on every ability.
                    assert_eq!(v.den, 1);
                    assert_eq!(h.tier, original.tier);
                } else {
                    c.abilities.get_mut(&h.ability).unwrap().worth = [1, v.den];
                }
                let t = trial(&c, h, &seats, &practice.floors[j], &held.floors[j], quiet);
                let label = if h.name.contains([',', '"', '\n', '\r']) {
                    format!("\"{}\"", h.name.replace('"', "\"\""))
                } else {
                    h.name.clone()
                };
                writeln!(
                    w,
                    "{id},{},{},{},{},{},{},{floor},{},{},{},{},{},{},{},{},{},{},{}",
                    label,
                    h.tier,
                    h.p,
                    h.hp,
                    h.level,
                    v.den,
                    t.fights,
                    t.wins,
                    t.blank,
                    t.draws,
                    t.fired,
                    t.worked,
                    t.front,
                    t.spent,
                    t.massive,
                    t.turns,
                    t.changes
                )
                .unwrap();
            }
            w.flush().unwrap();
        }
    }
}
