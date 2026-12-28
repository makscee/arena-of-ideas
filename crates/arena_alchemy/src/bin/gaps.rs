//! What the library lacks: which houses carry a team, which parts always fit, where damage comes from and who beats whom.
//! gaps [--content FILE] [--tower FILE] [--seed S] [--threads N] [--scale F] [core] [houses] [parts] [meta] [damage]
use arena_alchemy::*;
use std::collections::{BTreeMap, BTreeSet};

type Teams = Vec<Vec<Unit>>;
struct Lab {
    c: Content,
    tower: Tower,
    seed: u32,
    threads: usize,
    scale: f64,
}
fn pct(a: f64, b: f64) -> f64 {
    100. * a / b.max(1e-9)
}
fn spread(v: &[f64]) -> (f64, f64) {
    let m = v.iter().sum::<f64>() / v.len().max(1) as f64;
    let d = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len().max(1) as f64;
    (m, d.sqrt())
}
/// A win counts one, a draw a half.
fn score(c: &Content, a: &[Unit], b: &[Unit], seed: u32) -> f64 {
    match fight(c, a, b, seed, Log::Result).winner {
        Winner::A => 1.,
        Winner::Draw => 0.5,
        _ => 0.,
    }
}
impl Lab {
    fn n(&self, n: usize) -> usize {
        ((n as f64 * self.scale) as usize).max(4)
    }
    fn seeds(&self, salt: u32, n: usize) -> Vec<u32> {
        let mut rng = Rng(self.seed ^ salt);
        (0..n).map(|_| rng.draw()).collect()
    }
    fn house(&self, h: &Hero) -> Colour {
        self.c.abilities[&h.ability].colour
    }
    fn clears(&self, only: &[Colour], seeds: &[u32]) -> f64 {
        let mut c = self.c.clone();
        c.heroes.retain(|h| only.contains(&self.house(h)));
        let cfg = BotConfig::new(Skill::Skilled, Strategy::FreePlay);
        let won = parallel_map(seeds, self.threads, |&s| {
            play_run(&c, &self.tower, s, cfg).run.won
        });
        pct(
            won.iter().filter(|w| **w).count() as f64,
            seeds.len() as f64,
        )
    }
    /// The houses of deaths and summons alone, and all the others alone.
    fn core(&self) {
        use Colour::*;
        let seeds = self.seeds(1, self.n(240));
        for (k, v) in [
            ("all", Colour::ALL.to_vec()),
            (
                "Druids, Warlocks, Death Knights",
                vec![Orange, Purple, Green],
            ),
            ("the other five", vec![Blue, Pink, Yellow, Teal, Brown]),
        ] {
            println!("{k} {:.1}%", self.clears(&v, &seeds));
        }
    }
    /// Shops that only sell some houses, against the usual tower.
    fn houses(&self) {
        let all: Vec<Colour> = Colour::ALL
            .iter()
            .copied()
            .filter(|x| self.c.heroes.iter().any(|h| self.house(h) == *x))
            .collect();
        let seeds = self.seeds(1, self.n(200));
        println!("== houses\nall {:.1}%", self.clears(&all, &seeds));
        for x in &all {
            let rest: Vec<_> = all.iter().copied().filter(|y| y != x).collect();
            println!("without {x:?} {:.1}%", self.clears(&rest, &seeds));
        }
        let seeds = self.seeds(2, self.n(80));
        let mut trios = vec![];
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                for k in j + 1..all.len() {
                    let t = [all[i], all[j], all[k]];
                    trios.push((self.clears(&t, &seeds), t));
                }
            }
        }
        trios.sort_by(|a, b| b.0.total_cmp(&a.0));
        for x in &all {
            let v: Vec<f64> = trios
                .iter()
                .filter(|t| t.1.contains(x))
                .map(|t| t.0)
                .collect();
            let (m, d) = spread(&v);
            println!("trios with {x:?} {m:.1}% sd {d:.1} best {:.1}", v[0]);
        }
        for (p, t) in trios.iter().take(8).chain(trios.iter().rev().take(5)) {
            println!("{t:?} {p:.1}%");
        }
    }
    /// The same unit with every other trigger, or one ability swapped for every other, in teams real runs left.
    fn parts(&self) {
        let c = &self.c;
        let mut teams: Teams = vec![];
        for f in [5usize, 7, 9, 10] {
            let pool = &self.tower.floors[f - 1];
            let n = self.n(30).min(pool.len());
            teams.extend((0..n).map(|i| pool[i * pool.len() / n].team.clone()));
        }
        type Row = (usize, String, f64, bool);
        let rows: Vec<Vec<Row>> =
            parallel_map(&(0..teams.len()).collect::<Vec<_>>(), self.threads, |&k| {
                let team = &teams[k];
                // Foes from the same height, never itself.
                let block = teams.len() / 4;
                let from = k / block.max(1) * block;
                let foes: Vec<_> = (0..block)
                    .filter(|i| from + i != k)
                    .step_by((block / 14).max(1))
                    .map(|i| &teams[(from + i).min(teams.len() - 1)])
                    .collect();
                let rate = |t: &[Unit]| {
                    foes.iter()
                        .enumerate()
                        .map(|(i, f)| score(c, t, f, i as u32))
                        .sum::<f64>()
                        / foes.len() as f64
                };
                let mut out: Vec<Row> = vec![];
                let mut trial = team.clone();
                for i in 0..team.len() {
                    let u = &team[i];
                    let mut group: Vec<(String, f64)> = vec![];
                    for &t in c.triggers.keys() {
                        if u.nodes
                            .iter()
                            .filter(|n| n.parent < 0)
                            .all(|n| c.triggers[&t].sides.contains_key(&n.dir))
                        {
                            trial[i].trigger = t;
                            group.push((format!("trigger {}", c.triggers[&t].name), rate(&trial)));
                        }
                    }
                    trial[i] = u.clone();
                    rank(&mut out, 0, group);
                    // Every place in the line.
                    let mut at = vec![];
                    for j in 0..team.len() {
                        let mut moved = team.clone();
                        let x = moved.remove(i);
                        moved.insert(j, x);
                        at.push(rate(&moved));
                    }
                    let (lo, hi) = at
                        .iter()
                        .fold((1f64, 0f64), |a, &x| (a.0.min(x), a.1.max(x)));
                    out.push((
                        2,
                        format!("place {}", c.triggers[&u.trigger].name),
                        hi - lo,
                        false,
                    ));
                    for n in 0..u.nodes.len() {
                        if u.nodes.iter().any(|x| x.parent == n as i8) {
                            continue;
                        }
                        let taken: Vec<Colour> = u
                            .nodes
                            .iter()
                            .enumerate()
                            .filter(|x| x.0 != n)
                            .map(|x| c.abilities[&x.1.ability].colour)
                            .collect();
                        let mut group = vec![];
                        for &a in c.abilities.keys() {
                            if !taken.contains(&c.abilities[&a].colour) {
                                trial[i].nodes[n].ability = a;
                                group.push((
                                    format!("ability {}", c.abilities[&a].name),
                                    rate(&trial),
                                ));
                            }
                        }
                        trial[i] = u.clone();
                        rank(&mut out, 1, group);
                    }
                }
                out
            });
        println!(
            "== parts in {} teams: lift, how much it depends on the team, how often it is the best choice",
            teams.len()
        );
        let mut by: BTreeMap<(usize, String), (Vec<f64>, usize)> = BTreeMap::new();
        for (k, name, x, best) in rows.into_iter().flatten() {
            let e = by.entry((k, name)).or_default();
            e.0.push(100. * x);
            e.1 += usize::from(best);
        }
        for ((k, name), (v, best)) in by {
            let (m, d) = spread(&v);
            if k == 2 {
                println!(
                    "{name}: {m:.1} between its best and worst place (n={})",
                    v.len()
                );
            } else {
                println!(
                    "{name}: {m:+.1} sd {d:.1} best {:.1}% (n={})",
                    pct(best as f64, v.len() as f64),
                    v.len()
                );
            }
        }
    }
    fn winners(&self, strategy: Strategy, salt: u32, n: usize) -> Vec<RunTrace> {
        let cfg = BotConfig::new(Skill::Skilled, strategy);
        parallel_map(&self.seeds(salt, n), self.threads, |&s| {
            play_run(&self.c, &self.tower, s, cfg)
        })
        .into_iter()
        .filter(|t| t.run.won)
        .collect()
    }
    /// Teams that cleared the tower, everybody against everybody.
    fn meta(&self) {
        let c = &self.c;
        let mut all: Vec<(usize, Vec<Unit>)> = vec![];
        for (i, &w) in Way::ALL.iter().enumerate() {
            let won = self.winners(Strategy::Committed(w), 10 + i as u32, self.n(150));
            all.extend(won.into_iter().map(|t| (i, t.run.team)));
        }
        let free = self.winners(Strategy::FreePlay, 30, self.n(400));
        all.extend(free.into_iter().map(|t| (7, t.run.team)));
        let ids: Vec<usize> = (0..all.len()).collect();
        let grid: Vec<Vec<f64>> = parallel_map(&ids, self.threads, |&i| {
            ids.iter()
                .map(|&j| {
                    if i == j {
                        0.5
                    } else {
                        (score(c, &all[i].1, &all[j].1, 0) + score(c, &all[i].1, &all[j].1, 1))
                            * 0.5
                    }
                })
                .collect()
        });
        let rate: Vec<f64> = grid
            .iter()
            .map(|r| 100. * r.iter().sum::<f64>() / r.len() as f64)
            .collect();
        println!("== meta: {} clearing teams against each other", all.len());
        let (_, d) = spread(&rate);
        println!("spread of win rates {d:.1}");
        println!(
            "row beats column: {}",
            Way::ALL
                .iter()
                .map(|w| w.name())
                .collect::<Vec<_>>()
                .join(" ")
        );
        for a in 0..8 {
            let name = Way::ALL.get(a).map_or("Free", |w| w.name());
            let cells: Vec<String> = (0..7)
                .map(|b| {
                    let v: Vec<f64> = ids
                        .iter()
                        .filter(|&&i| all[i].0 == a)
                        .flat_map(|&i| ids.iter().filter(|&&j| all[j].0 == b).map(move |&j| (i, j)))
                        .map(|(i, j)| grid[i][j])
                        .collect();
                    format!("{:.0}", 100. * spread(&v).0)
                })
                .collect();
            println!(
                "{name} n={} {}",
                all.iter().filter(|x| x.0 == a).count(),
                cells.join(" ")
            );
        }
        let mut has: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, (_, team)) in all.iter().enumerate() {
            let mut f = BTreeSet::new();
            for u in team {
                f.insert(format!("T {}", c.triggers[&u.trigger].name));
                for n in &u.nodes {
                    f.insert(format!("A {}", c.abilities[&n.ability].name));
                    let from = if n.parent < 0 {
                        c.triggers[&u.trigger].name.clone()
                    } else {
                        c.abilities[&u.nodes[n.parent as usize].ability]
                            .name
                            .clone()
                    };
                    f.insert(format!("P {from} > {}", c.abilities[&n.ability].name));
                }
            }
            for x in f {
                has.entry(x).or_default().push(i);
            }
        }
        let whole = spread(&rate).0;
        let mut list: Vec<_> = has
            .into_iter()
            .filter(|x| x.1.len() >= 12)
            .map(|(k, v)| {
                let with = spread(&v.iter().map(|&i| rate[i]).collect::<Vec<_>>()).0;
                let n = v.len() as f64;
                let without =
                    (whole * all.len() as f64 - with * n) / (all.len() as f64 - n).max(1.);
                (with - without, k, v.len())
            })
            .collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        for kind in ["T ", "A "] {
            for (x, k, n) in list.iter().filter(|x| x.1.starts_with(kind)) {
                println!("{k}: {x:+.1} in {:.0}%", pct(*n as f64, all.len() as f64));
            }
        }
        let pairs: Vec<_> = list.iter().filter(|x| x.1.starts_with("P ")).collect();
        println!(
            "{} of {} pairs seen in 12 teams or more",
            pairs.len(),
            (Trigger::ALL.len() + Ability::ALL.len()) * Ability::ALL.len()
        );
        for (x, k, n) in pairs.iter().take(14).chain(pairs.iter().rev().take(8)) {
            println!("{k}: {x:+.1} in {n}");
        }
        // How many winning teams stand on the same few abilities, and how they do against the rest.
        let engine = ["Plague", "Summon Treant", "Bone Cannon", "Bomb"];
        for k in 0..=engine.len() {
            let v: Vec<f64> = ids
                .iter()
                .filter(|&&i| {
                    let team = &all[i].1;
                    engine
                        .iter()
                        .filter(|e| {
                            team.iter()
                                .flat_map(|u| &u.nodes)
                                .any(|n| c.abilities[&n.ability].name == **e)
                        })
                        .count()
                        == k
                })
                .map(|&i| rate[i])
                .collect();
            println!(
                "{k} of {engine:?}: {:.0}% of teams, win rate {:.1}",
                pct(v.len() as f64, all.len() as f64),
                spread(&v).0
            );
        }
        let mut order = ids.clone();
        order.sort_by(|a, b| rate[*b].total_cmp(&rate[*a]));
        for &i in order.iter().take(8) {
            println!(
                "{:.0}% {}\n{}",
                rate[i],
                Way::ALL.get(all[i].0).map_or("Free", |w| w.name()),
                format_team_chains(c, &all[i].1)
            );
        }
    }
    /// Where the damage and the help of a side come from, by floor, and what a big hit is made of.
    fn damage(&self) {
        let c = &self.c;
        let runs = parallel_map(&self.seeds(50, self.n(300)), self.threads, |&s| {
            play_run(
                c,
                &self.tower,
                s,
                BotConfig::new(Skill::Skilled, Strategy::FreePlay),
            )
        });
        println!("== damage, each fight weighs the same");
        for (lo, hi) in [(1, 3), (4, 6), (7, 10)] {
            let (mut dealt, mut acts, mut n) = (
                BTreeMap::<String, f64>::new(),
                BTreeMap::<String, f64>::new(),
                0.,
            );
            let mut lucky: Vec<f64> = vec![];
            let mut idle = (0., 0.);
            let mut fires: BTreeMap<String, (f64, f64, f64)> = BTreeMap::new();
            for r in runs
                .iter()
                .flat_map(|t| &t.floors)
                .filter(|r| (lo..=hi).contains(&r.floor))
            {
                n += 1.;
                let f = &r.fight;
                let mut mine: BTreeMap<String, f64> = BTreeMap::new();
                for e in &f.events {
                    match &e.kind {
                        EventKind::Slam { hits, .. } | EventKind::Fatigue { hits, .. } => {
                            for p in hits.iter().flat_map(|h| &h.parts) {
                                let name = match (p.node, &p.src) {
                                    (OriginNode::Kind(k), _) => format!("{k:?}"),
                                    (OriginNode::Index(i), Some(s)) => f
                                        .units
                                        .iter()
                                        .find(|u| &u.id == s)
                                        .map_or("?".into(), |u| {
                                            c.abilities[&u.nodes[i].ability].name.clone()
                                        }),
                                    _ => "?".into(),
                                };
                                *mine.entry(name).or_default() += p.a as f64 * p.c as f64;
                            }
                        }
                        EventKind::Node {
                            ability,
                            fizzle: false,
                            ..
                        } => *acts.entry(c.abilities[ability].name.clone()).or_default() += 1.,
                        _ => {}
                    }
                }
                let sum: f64 = mine.values().sum();
                for (k, v) in mine {
                    *dealt.entry(k).or_default() += v / sum.max(1.);
                }
                lucky.push(f64::from(f.biggest_hit));
                // A summoned unit has no trigger, so only units with one can be silent.
                for (s, u) in f.stats.iter().zip(&f.units).filter(|(s, _)| s.side == 0) {
                    let Some(t) = u.trigger else { continue };
                    let silent = f64::from(u8::from(s.triggers == 0));
                    idle.1 += 1.;
                    idle.0 += silent;
                    let e = fires.entry(c.triggers[&t].name.clone()).or_default();
                    *e = (e.0 + 1., e.1 + silent, e.2 + f64::from(s.triggers));
                }
            }
            lucky.sort_by(f64::total_cmp);
            let show = |m: BTreeMap<String, f64>, k: f64| {
                let mut v: Vec<_> = m.into_iter().collect();
                v.sort_by(|a, b| b.1.total_cmp(&a.1));
                v.into_iter()
                    .map(|(a, b)| format!("{a} {:.1}", b * k / n))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let at = |q: f64| lucky[((lucky.len() - 1) as f64 * q) as usize];
            println!(
                "floors {lo}-{hi}: {n} fights, units that never acted {:.1}%, biggest hit median {} p90 {} p99 {}",
                pct(idle.0, idle.1),
                at(0.5),
                at(0.9),
                at(0.99)
            );
            println!("  damage %: {}", show(dealt, 100.));
            println!("  acts a fight: {}", show(acts, 1.));
            for (k, (n, silent, sum)) in fires {
                println!(
                    "  {k}: fires {:.1} times a fight, silent in {:.0}% (n={n})",
                    sum / n,
                    pct(silent, n)
                );
            }
        }
    }
}
impl Lab {
    /// How many different kinds of teams win, how evenly the houses share it, and whether loops still run.
    fn variety(&self) {
        let c = &self.c;
        let runs = parallel_map(&self.seeds(70, self.n(400)), self.threads, |&s| {
            play_run(c, &self.tower, s, BotConfig::new(Skill::Skilled, Strategy::FreePlay))
        });
        let won: Vec<_> = runs.iter().filter(|t| t.run.won).collect();
        println!("== variety\nclear {:.1}% ({} runs)", pct(won.len() as f64, runs.len() as f64), runs.len());
        let (mut kinds, mut engines, mut ends) = (BTreeMap::<String, f64>::new(), BTreeMap::<String, f64>::new(), BTreeMap::<String, f64>::new());
        let (mut houses, mut heroes, mut triggers) = (BTreeMap::<String, f64>::new(), BTreeMap::<String, f64>::new(), BTreeMap::<String, f64>::new());
        let mut damage = BTreeMap::<String, f64>::new();
        // Always as many teams, or a longer list would look more varied.
        let some = &won[..won.len().min(self.n(100))];
        for t in some {
            let (mut fires, mut hurt) = (BTreeMap::<String, f64>::new(), BTreeMap::<String, f64>::new());
            for r in t.floors.iter().filter(|r| r.floor >= 8) {
                let f = &r.fight;
                for (s, u) in f.stats.iter().zip(&f.units).filter(|(s, _)| s.side == 0) {
                    if let Some(t) = u.trigger {
                        *fires.entry(c.triggers[&t].name.clone()).or_default() += f64::from(s.triggers);
                    }
                }
                for (k, v) in self.dealt(f) {
                    *hurt.entry(k).or_default() += v;
                }
            }
            let top = |m: &BTreeMap<String, f64>| m.iter().max_by(|a, b| a.1.total_cmp(b.1)).map_or("-".into(), |x| x.0.clone());
            let (a, b) = (top(&fires), top(&hurt));
            *kinds.entry(format!("{a} / {b}")).or_default() += 1.;
            *engines.entry(a).or_default() += 1.;
            *ends.entry(b).or_default() += 1.;
            for x in &t.run.team {
                *triggers.entry(c.triggers[&x.trigger].name.clone()).or_default() += 1.;
            }
            for x in t.run.team.iter().flat_map(|u| &u.nodes).map(|n| format!("{:?}", c.abilities[&n.ability].colour)).collect::<BTreeSet<_>>() {
                *houses.entry(x).or_default() += 1.;
            }
            for x in t.run.team.iter().flat_map(|u| &u.looks).collect::<BTreeSet<_>>() {
                *heroes.entry(x.clone()).or_default() += 1.;
            }
        }
        let n = some.len().max(1) as f64;
        let many = |m: &BTreeMap<String, f64>| {
            let sum: f64 = m.values().sum();
            m.values().map(|v| -(v / sum) * (v / sum).ln()).sum::<f64>().exp()
        };
        let list = |m: &BTreeMap<String, f64>, k: usize| {
            let mut v: Vec<_> = m.iter().collect();
            v.sort_by(|a, b| b.1.total_cmp(a.1));
            v.into_iter().take(k).map(|(a, b)| format!("{a} {:.0}", 100. * b / n)).collect::<Vec<_>>().join(", ")
        };
        println!("of {n} winners: {:.1} kinds, {:.1} engines, {:.1} finishers", many(&kinds), many(&engines), many(&ends));
        println!("kinds: {}\nengines: {}\nfinishers: {}", list(&kinds, 8), list(&engines, 16), list(&ends, 16));
        println!("houses: {}\ntriggers per 100 teams: {}\nheroes: {}", list(&houses, 12), list(&triggers, 20), list(&heroes, 60));
        // For the dials: how often a piece is in a team that got to floor 7, won or lost.
        let mut pieces: BTreeMap<String, f64> = BTreeMap::new();
        let late: Vec<_> = runs.iter().filter(|t| t.floors.last().is_some_and(|f| f.floor >= 7)).collect();
        for t in &late {
            for u in &t.run.team {
                for k in std::iter::once(format!("t {:?}", u.trigger)).chain(u.nodes.iter().map(|n| format!("a {:?}", n.ability))).chain(u.looks.iter().map(|l| format!("h {l}"))) {
                    *pieces.entry(k).or_default() += 1.;
                }
            }
        }
        println!("pieces {} {}", late.len(), serde_json::to_string(&pieces).unwrap());
        // A guest may travel on winning teams even if neither of its triggers acts.
        // Count unique triggers per win across the last three floors as well as slots.
        let mut active = BTreeMap::<String, usize>::new();
        let mut slots = BTreeMap::<String, usize>::new();
        for t in &won {
            let mut fired = BTreeSet::new();
            for f in t.floors.iter().filter(|r| r.floor >= 8).map(|r| &r.fight) {
                for (s, u) in f.stats.iter().zip(&f.units) {
                    if s.side == 0 && s.triggers > 0 && let Some(tr) = u.trigger {
                        fired.insert(tr);
                    }
                }
            }
            for tr in fired {
                *active.entry(format!("{tr:?}")).or_default() += 1;
            }
            for node in t.run.team.iter().flat_map(|u| &u.nodes) {
                *slots.entry(format!("{:?}", node.ability)).or_default() += 1;
            }
        }
        println!("wins {}", serde_json::json!({"n":won.len(),"active":active,"slots":slots}));
        println!("pairs {}", serde_json::to_string(&kinds).unwrap());
        let never: Vec<_> = c.heroes.iter().filter(|h| heroes.get(&h.name).is_none_or(|v| v / n < 0.05)).map(|h| h.name.clone()).collect();
        println!("under 5%: {}", never.join(" "));
        let (mut fights, mut draws, mut turns, mut loops, mut spent) = (0., 0., 0., 0., 0.);
        let mut big = vec![];
        for r in runs.iter().flat_map(|t| &t.floors) {
            let f = &r.fight;
            fights += 1.;
            draws += f64::from(u8::from(f.winner == Winner::Draw));
            turns += f64::from(f.turns);
            if r.floor < 7 {
                continue;
            }
            big.push(f.biggest_hit);
            let mut acts: BTreeMap<(u32, &String), u32> = BTreeMap::new();
            for e in &f.events {
                if let EventKind::Trigger { unit, .. } = &e.kind {
                    *acts.entry((e.turn, unit)).or_default() += 1;
                }
            }
            loops += f64::from(u8::from(acts.values().any(|n| *n >= 3)));
            spent += f64::from(u8::from(f.spent));
            for (k, v) in self.dealt(f) {
                *damage.entry(k).or_default() += v;
            }
        }
        big.sort();
        let late = big.len().max(1) as f64;
        let at = |q: f64| big.get(((late - 1.) * q) as usize).copied().unwrap_or(0);
        println!("draws {:.1}%, turns {:.2}. Floors 7-10: loops in {:.0}% of fights, budget spent in {:.0}%, biggest hit {} / p90 {} / p99 {}", pct(draws, fights), turns / fights, pct(loops, late), pct(spent, late), at(0.5), at(0.9), at(0.99));
        let sum: f64 = damage.values().sum();
        damage.values_mut().for_each(|v| *v *= n / sum);
        println!("damage: {}", list(&damage, 14));
    }
    /// What my side dealt in a fight, as parts of one.
    fn dealt(&self, f: &Fight) -> BTreeMap<String, f64> {
        let mut mine: BTreeMap<String, f64> = BTreeMap::new();
        for e in &f.events {
            let EventKind::Slam { hits, .. } = &e.kind else { continue };
            for (h, p) in hits.iter().filter(|h| h.unit.starts_with('B')).flat_map(|h| h.parts.iter().map(move |p| (h, p))) {
                let name = match (p.node, &p.src) {
                    (OriginNode::Kind(k), _) => format!("{k:?}"),
                    (OriginNode::Index(i), Some(s)) => f.units.iter().find(|u| &u.id == s).map_or("?".into(), |u| self.c.abilities[&u.nodes[i].ability].name.clone()),
                    _ => "?".into(),
                };
                // Only what it took from them, or a loop that hits a dead man counts most.
                let share = f64::from(p.a) * f64::from(p.c) / f64::from(h.total.max(1));
                *mine.entry(name).or_default() += share.min(1.) * f64::from(h.lost.min(h.total));
            }
        }
        let sum: f64 = mine.values().sum();
        mine.values_mut().for_each(|v| *v /= sum.max(1e-9));
        mine
    }
    /// Shops with only three houses: is every trio worth playing?
    fn trios(&self) {
        let all: Vec<Colour> = Colour::ALL.iter().copied().filter(|x| self.c.heroes.iter().any(|h| self.house(h) == *x)).collect();
        let mut trios = vec![];
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                for k in j + 1..all.len() {
                    trios.push([all[i], all[j], all[k]]);
                }
            }
        }
        let step = (trios.len() / 28).max(1);
        let trios: Vec<_> = trios.into_iter().step_by(step).collect();
        let seeds = self.seeds(2, self.n(40));
        let rate: Vec<f64> = trios.iter().map(|t| self.clears(t, &seeds)).collect();
        let (m, d) = spread(&rate);
        println!("== trios: {} of them, clear {m:.1}% sd {d:.1}, {:.0}% clear at least half of that", trios.len(), pct(rate.iter().filter(|r| **r >= m / 2.).count() as f64, rate.len() as f64));
        for x in &all {
            let v: Vec<f64> = trios.iter().zip(&rate).filter(|t| t.0.contains(x)).map(|t| *t.1).collect();
            print!("{x:?} {:.0}  ", spread(&v).0);
        }
        println!();
    }
}
/// Everybody against the average of the others, and who was best. Several can share that.
fn rank(out: &mut Vec<(usize, String, f64, bool)>, kind: usize, group: Vec<(String, f64)>) {
    if group.len() < 2 {
        return;
    }
    let sum: f64 = group.iter().map(|g| g.1).sum();
    let top = group.iter().map(|g| g.1).fold(0., f64::max);
    let n = group.len() as f64;
    for (name, x) in group {
        out.push((kind, name, x - (sum - x) / (n - 1.), x >= top - 1e-9));
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let arg = |k: &str, d: &str| {
        args.windows(2)
            .find(|a| a[0] == k)
            .map_or(d.to_string(), |a| a[1].clone())
    };
    let c = Content::load(&std::fs::read_to_string(arg(
        "--content",
        "crates/arena_alchemy/content.json",
    ))?)?;
    let tower = Tower::load(
        &c,
        &std::fs::read_to_string(arg("--tower", "crates/arena_alchemy/tower.json"))?,
    )?;
    let lab = Lab {
        c,
        tower,
        seed: arg("--seed", "4127").parse()?,
        threads: arg("--threads", "5").parse::<usize>()?.clamp(1, 6),
        scale: arg("--scale", "1").parse()?,
    };
    let all: [(&str, fn(&Lab)); 7] = [
        ("variety", Lab::variety),
        ("trios", Lab::trios),
        ("core", Lab::core),
        ("houses", Lab::houses),
        ("parts", Lab::parts),
        ("meta", Lab::meta),
        ("damage", Lab::damage),
    ];
    let some = all.iter().any(|x| args.iter().any(|a| a == x.0));
    for (name, run) in all {
        if !some || args.iter().any(|a| a == name) {
            run(&lab);
        }
    }
    Ok(())
}
