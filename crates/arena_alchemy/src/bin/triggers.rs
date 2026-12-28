//! Paired trigger experiments. See alchemy/BALANCE.md for denominators.
use arena_alchemy::{EventKind as E, Trigger as T, *};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

#[derive(Default)]
struct Count {
    carriers: usize,
    turns: usize,
    fires: usize,
    cost: usize,
    last: usize,
    solo: usize,
    pair: usize,
    offers: usize,
    slots: usize,
    wins: usize,
    lift: f64,
    trials: usize,
    mono: usize,
    mixed: usize,
    matches: usize,
}
#[derive(Default)]
struct Study {
    counts: BTreeMap<T, Count>,
    heroes: BTreeMap<String, usize>,
    turns: usize,
    fights: usize,
    draws: usize,
    full: usize,
    loops: usize,
    early_wins: usize,
    early_returns: usize,
    early_replacements: usize,
}
fn pct(n: usize, d: usize) -> f64 {
    100. * n as f64 / d.max(1) as f64
}

// Trace an activation back to the actual firing(s) whose effects queued it.
// Several units can contribute to one slam. Only count direct ability hits,
// never a normal strike, fatigue, a delayed status or a coincidental repeat.
fn parents(f: &Fight, e: &Event, c: &Content) -> Vec<usize> {
    let E::Trigger { unit, trigger, .. } = &e.kind else {
        return vec![];
    };
    let mut cause = &f.events[e.cause.unwrap()];
    let mut victim = None;
    while let E::Death { .. } | E::Summon { .. } = &cause.kind {
        if let E::Death { unit, .. } = &cause.kind {
            victim = Some(unit)
        }
        cause = &f.events[cause.cause.unwrap()];
    }
    match &cause.kind {
        E::Node { .. } => vec![cause.cause.unwrap()],
        E::Slam { hits, .. } => {
            if c.reaction == Reaction::Strikes && *trigger == T::Dealt {
                return vec![];
            }
            let mut out = vec![];
            for n in f.events[..cause.i].iter().rev().take_while(|n| {
                n.turn == e.turn && !matches!(n.kind, E::Slam { .. } | E::Fatigue { .. })
            }) {
                let E::Node {
                    unit: src, targets, ..
                } = &n.kind
                else {
                    continue;
                };
                if (*trigger == T::Ehurt && src == unit)
                    || (*trigger == T::Dealt
                        && (src == unit
                            || src.as_bytes()[0] != unit.as_bytes()[0]
                            || (c.triggers[trigger].r#where == Where::Near
                                && (!cause.after[src].alive
                                    || cause.after[src].rank.abs_diff(cause.after[unit].rank)
                                        != 1))))
                {
                    continue;
                }
                if targets.iter().any(|t| {
                    matches!(t.effect, Change::Damage { .. })
                        && hits.iter().any(|h| h.unit == t.unit)
                        && match victim {
                            Some(v) => v == &t.unit,
                            None if *trigger == T::Ehurt => {
                                t.unit.as_bytes()[0] != unit.as_bytes()[0]
                                    && (c.triggers[trigger].r#where == Where::Any
                                        || cause.after[&t.unit].rank == 0)
                            }
                            None if *trigger == T::Taken => unit == &t.unit,
                            None => t.unit.as_bytes()[0] != unit.as_bytes()[0],
                        }
                }) {
                    out.push(n.cause.unwrap());
                }
            }
            out
        }
        _ => vec![],
    }
}
impl Study {
    fn record(&mut self, c: &Content, tower: &Tower, tr: &RunTrace) {
        if tr.run.won {
            for u in &tr.run.team {
                self.counts.entry(u.trigger).or_default().slots += 1
            }
            for t in tr
                .run
                .team
                .iter()
                .map(|u| u.trigger)
                .collect::<BTreeSet<_>>()
            {
                self.counts.entry(t).or_default().wins += 1
            }
            for h in tr
                .run
                .team
                .iter()
                .flat_map(|u| &u.looks)
                .collect::<BTreeSet<_>>()
            {
                *self.heroes.entry(h.clone()).or_default() += 1
            }
        }
        // Every newly rolled offer, counting a frozen one just once.
        let mut seen = BTreeSet::new();
        let shops = tr.actions.split_inclusive(|a| *a == Action::StartFight);
        for (r, actions) in tr.floors.iter().zip(shops) {
            let mut shop = r.shop_start.clone();
            for a in actions {
                for o in shop.offers.iter().flatten() {
                    if seen.insert(o.unit.id) {
                        self.counts.entry(o.unit.trigger).or_default().offers += 1
                    }
                }
                if *a == Action::StartFight {
                    break;
                }
                shop.act_with_log(c, tower, a.clone(), Log::Result).unwrap();
            }
            let f = &r.fight;
            self.fights += 1;
            self.draws += usize::from(f.winner == Winner::Draw);
            self.turns += f.turns as usize;
            for t in f.units.iter().filter_map(|u| u.trigger) {
                let x = self.counts.entry(t).or_default();
                x.carriers += 1;
                x.turns += f.turns as usize;
            }
            let mut linked = vec![vec![]; f.events.len()];
            let mut loop_turn = 0;
            let early_win = r.floor < 5 && f.winner == Winner::A;
            let mut returned = false;
            if early_win {
                self.early_wins += 1;
                self.early_replacements += usize::from(r.team.iter().any(|u| {
                    u.trigger == T::Adeath
                        && u.nodes
                            .iter()
                            .any(|n| matches!(n.ability, Ability::Treant | Ability::Reanimate))
                }));
            }
            for e in &f.events {
                let E::Trigger { unit, trigger, .. } = &e.kind else {
                    continue;
                };
                let x = self.counts.entry(*trigger).or_default();
                x.fires += 1;
                x.cost += (f.events[e.i - 1].budget - e.budget) as usize;
                if e.budget == 0 {
                    x.last += 1;
                    self.full += 1
                }
                let p = parents(f, e, c);
                let same =
                    |&i: &usize| matches!(&f.events[i].kind,E::Trigger{unit:u,..} if u==unit);
                let solo = p.iter().any(same);
                let pair = p.iter().any(|i| !same(i) && linked[*i].iter().any(same));
                if early_win
                    && solo
                    && unit.starts_with('A')
                    && f.units.iter().any(|u| &u.id == unit && u.nodes.len() > 1)
                {
                    returned = true;
                }
                x.solo += usize::from(solo);
                x.pair += usize::from(pair);
                if (solo || pair) && loop_turn != e.turn {
                    self.loops += 1;
                    loop_turn = e.turn
                }
                linked[e.i] = p;
            }
            self.early_returns += usize::from(returned);
            if r.floor >= 3 {
                self.compare(c, r)
            }
        }
    }
    fn compare(&mut self, c: &Content, r: &FloorRecord) {
        let mut team = r.team.clone();
        let seed = r.fight.seed;
        let allows = |u: &Unit, t: &T| {
            u.nodes
                .iter()
                .filter(|n| n.parent < 0)
                .all(|n| c.triggers[t].sides.contains_key(&n.dir))
        };
        // Keep the entire layout fixed. Average each result against every other compatible trigger.
        for i in 0..team.len() {
            let ts: Vec<_> = T::ALL
                .iter()
                .copied()
                .filter(|t| allows(&team[i], t))
                .collect();
            let results: Vec<_> = ts
                .iter()
                .map(|&t| {
                    team[i].trigger = t;
                    usize::from(
                        fight(c, &team, &r.opponent.team, seed, Log::Result).winner == Winner::A,
                    )
                })
                .collect();
            team[i].trigger = r.team[i].trigger;
            if ts.len() < 2 {
                continue;
            }
            let sum = results.iter().sum::<usize>();
            for (&t, w) in ts.iter().zip(results) {
                let x = self.counts.entry(t).or_default();
                x.lift += w as f64 - (sum - w) as f64 / (ts.len() - 1) as f64;
                x.trials += 1;
            }
        }
        // Each position gets every compatible trigger exactly once on each side.
        let mut ts: Vec<_> = T::ALL
            .iter()
            .copied()
            .filter(|t| team.iter().all(|u| allows(u, t)))
            .collect();
        if team.len() < 2 || team.len() > ts.len() {
            return;
        }
        let mut rng = Rng(seed);
        for i in 1..ts.len() {
            ts.swap(i, rng.index(i + 1))
        }
        let mut mixed = team.clone();
        for (i, &t) in ts.iter().enumerate() {
            for (j, u) in mixed.iter_mut().enumerate() {
                u.trigger = ts[(i + j) % ts.len()];
                team[j].trigger = t
            }
            let x = self.counts.entry(t).or_default();
            for s in [seed, seed ^ 1] {
                let w = fight(c, &team, &mixed, s, Log::Result).winner;
                x.mono += usize::from(w == Winner::A);
                x.mixed += usize::from(w == Winner::B);
                x.matches += 1;
            }
        }
    }
    fn print(&self, c: &Content, wins: usize) {
        let totals = |get: fn(&Count) -> usize| self.counts.values().map(get).sum::<usize>();
        let slots = totals(|x| x.slots);
        let offers = totals(|x| x.offers);
        let mut lifts = vec![];
        println!(
            "trigger carriers fires /fight /turn budget% last% self% pair% lift_pp offers% slots% won_runs% mono% mixed%"
        );
        for &t in T::ALL {
            let empty = Count::default();
            let x = self.counts.get(&t).unwrap_or(&empty);
            let lift = 100. * x.lift / x.trials.max(1) as f64;
            lifts.push(lift);
            println!(
                "{t:?} {} {} {:.2} {:.3} {:.2} {:.2} {:.2} {:.2} {:+.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
                x.carriers,
                x.fires,
                x.fires as f64 / x.carriers.max(1) as f64,
                x.fires as f64 / x.turns.max(1) as f64,
                pct(x.cost, self.turns * c.budget as usize),
                pct(x.last, self.full),
                pct(x.solo, x.fires),
                pct(x.pair, x.fires),
                lift,
                pct(x.offers, offers),
                pct(x.slots, slots),
                pct(x.wins, wins),
                pct(x.mono, x.matches),
                pct(x.mixed, x.matches)
            );
        }
        let matches = totals(|x| x.matches);
        lifts.sort_by(f64::total_cmp);
        println!(
            "{} fights, {} turns, {:.2} turns/fight, {:.2}% draws, {:.2}% full, {:.2}% loop turns, {:.2}pp range, {} triggers in >=5% slots, {} offers, {} slots, {} swaps, {} matches {:.2}% mono {:.2}% mixed",
            self.fights,
            self.turns,
            self.turns as f64 / self.fights as f64,
            pct(self.draws, self.fights),
            pct(self.full, self.turns),
            pct(self.loops, self.turns),
            lifts.last().unwrap() - lifts[0],
            self.counts
                .values()
                .filter(|x| pct(x.slots, slots) >= 5.)
                .count(),
            offers,
            slots,
            totals(|x| x.trials),
            matches,
            pct(totals(|x| x.mono), matches),
            pct(totals(|x| x.mixed), matches)
        );
        println!(
            "{} wins before floor 5, {} with a direct fused self-return, {} with Ally Death + Treant or Reanimate",
            self.early_wins, self.early_returns, self.early_replacements
        );
        let mut heroes: Vec<_> = self.heroes.iter().collect();
        heroes.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        for (h, n) in heroes {
            print!("{h} {:.1} ", pct(*n, wins))
        }
        println!();
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let arg = |k: &str, default: &str| {
        args.windows(2)
            .find(|a| a[0] == k)
            .map(|a| a[1].clone())
            .unwrap_or_else(|| default.into())
    };
    let c = Content::load(&std::fs::read_to_string(arg(
        "--content",
        "crates/arena_alchemy/content.json",
    ))?)?;
    let tower = Tower::load(
        &c,
        &std::fs::read_to_string(arg("--tower", "crates/arena_alchemy/tower.json"))?,
    )?;
    let runs: usize = arg("--runs", "200").parse()?;
    let threads = arg("--threads", "5").parse::<usize>()?.clamp(1, 6);
    let seed = arg("--seed", "7031").parse()?;
    let ways: usize = arg("--ways", "0").parse()?;
    let mut rng = Rng(seed);
    let seeds: Vec<_> = (0..runs.max(ways)).map(|_| rng.draw()).collect();
    let skills = match arg("--skill", "all").as_str() {
        "all" => vec![Skill::Careless, Skill::Careful, Skill::Skilled],
        one => vec![Skill::parse(one)?],
    };
    for skill in skills.into_iter().filter(|_| runs > 0) {
        let cfg = BotConfig::new(skill, Strategy::FreePlay);
        let mut bench = [0usize; 4];
        let mut study = Study::default();
        let mut floors = vec![(0, 0); tower.floors.len()];
        let mut clears = 0;
        let mut elapsed = 0.;
        for chunk in seeds[..runs].chunks(4 * threads) {
            let start = Instant::now();
            let traces = parallel_map(chunk, threads, |&s| play_run(&c, &tower, s, cfg));
            elapsed += start.elapsed().as_secs_f64();
            for tr in traces {
                clears += usize::from(tr.run.won);
                for r in &tr.floors {
                    let (w, n) = &mut floors[r.floor - 1];
                    *n += 1;
                    *w += usize::from(r.fight.winner == Winner::A)
                }
                for a in &tr.actions {
                    match a {
                        Action::Buy { place, .. } if *place >= BENCH => bench[0] += 1,
                        Action::Reorder { from, to } if *from >= BENCH || *to >= BENCH => {
                            bench[1] += 1
                        }
                        Action::Fuse { from, into } if *from >= BENCH || *into >= BENCH => {
                            bench[2] += 1
                        }
                        Action::Stack { from, .. } if *from >= BENCH => bench[3] += 1,
                        _ => (),
                    }
                }
                if skill == Skill::Skilled {
                    study.record(&c, &tower, &tr)
                }
            }
        }
        println!(
            "{skill:?} {elapsed:.2}s clears {clears}/{runs} {:.2}% by floor {}",
            pct(clears, runs),
            floors
                .iter()
                .map(|&(w, n)| format!("{:.1}%/{n}", pct(w, n)))
                .collect::<Vec<_>>()
                .join(" ")
        );
        println!("Bench buys/moves/fusions/stacks {bench:?}");
        if skill == Skill::Skilled {
            study.print(&c, clears);
        }
    }
    if ways > 0 {
        let selected = match arg("--way", "all").as_str() {
            "all" => Way::ALL.to_vec(),
            one => vec![Way::parse(one)?],
        };
        for w in selected {
            let cfg = BotConfig::new(Skill::Skilled, Strategy::Committed(w));
            let wins = parallel_map(&seeds[..ways], threads, |&s| {
                play_run(&c, &tower, s, cfg).run.won
            });
            println!(
                "{} {:.1}%",
                w.name(),
                pct(wins.iter().filter(|x| **x).count(), ways)
            )
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_chain_counts_as_a_return_hit() {
        let c = Content {
            reaction: Reaction::Normal,
            ..Content::default()
        };
        let mut wall = make(&c, 1, c.hero("Keeper").unwrap());
        wall.hp = 1000;
        let mut shooter = make(&c, 2, c.hero("Passer").unwrap());
        shooter.trigger = T::Dealt;
        let mut second = shooter.clone();
        second.id = 3;
        second.nodes[0].key = 3;
        let f = fight(&c, &[wall.clone(), shooter, second], &[wall], 0, Log::Full);
        let dealt: Vec<_> = f
            .events
            .iter()
            .filter(|e| {
                e.turn == 1
                    && matches!(
                        e.kind,
                        E::Trigger {
                            trigger: T::Dealt,
                            ..
                        }
                    )
            })
            .collect();
        // Only the adjacent shooter hears the strike. Then they alternate.
        assert!(parents(&f, dealt[0], &c).is_empty());
        assert_eq!(dealt.len(), 8);
        for pair in dealt.windows(2) {
            assert_eq!(parents(&f, pair[1], &c), [pair[0].i]);
        }
    }
}
