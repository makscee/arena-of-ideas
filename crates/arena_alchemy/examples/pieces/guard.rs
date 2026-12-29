//! Is an unusual protection effect worth buying, compared with more Shield,
//! HP, or an ordinary offer? Same floor-three row, instance, price, four
//! ordinary allies, ally selector, base gift and initiative for every arm.
use super::*;

#[derive(Default, Serialize)]
struct Score {
    won: u32,
    fired: u32,
    live: u32,
    others: u32,
    first: u32,
    front: u32,
    delay: u32,
    redirects: u32,
    paid: u32,
    work: u32,
    gift: u32,
    count: u32,
}
impl Score {
    fn add(&mut self, f: &Fight, holder: usize) {
        self.won += u32::from(f.winner == Winner::A);
        self.fired += u32::from(f.stats[holder].triggers > 0);
        self.count += f.stats[holder].triggers;
        self.others += f.stats[..5]
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != holder)
            .map(|(_, s)| s.triggers)
            .sum::<u32>();
        let owner = format!("A{}", holder + 1);
        let mut deaths = [None; 5];
        let mut work = false;
        for e in &f.events {
            match &e.kind {
                EventKind::Death { unit, .. } => {
                    if let Some(i) = unit.strip_prefix('A').and_then(|u| u.parse::<usize>().ok())
                        && i > 0
                        && i <= 5
                    {
                        deaths[i - 1].get_or_insert(e.turn);
                    }
                }
                EventKind::Node { unit, targets, .. } if unit == &owner => {
                    for effect in targets {
                        self.gift += match effect.effect {
                            Change::Shield { shield } => shield,
                            Change::Heal { heal } => heal.max(0) as u32,
                            _ => 0,
                        }
                    }
                }
                EventKind::Slam { hits, .. } => {
                    for h in hits.iter().filter(|h| h.unit.starts_with('A')) {
                        self.delay += h.delayed;
                        work |= h.delayed > 0;
                        for p in &h.parts {
                            if p.intended.is_some() {
                                self.redirects += p.a * p.c;
                                work = true;
                            }
                            if p.node == OriginNode::Kind(DamageKind::Debt) {
                                self.paid += p.a * p.c;
                            }
                        }
                    }
                }
                _ => (),
            }
        }
        self.work += u32::from(work);
        self.first += u32::from(deaths[0] != Some(1));
        self.front += deaths[0].unwrap_or(f.turns);
        self.live += deaths
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != holder)
            .map(|(_, d)| d.unwrap_or(f.turns))
            .sum::<u32>();
    }
}

#[derive(Serialize)]
struct Arm {
    name: String,
    practice: usize,
    order: Vec<usize>,
    own: Score,
    // Remove only the new defensive action without moving anyone.
    stripped: Score,
}

#[derive(Serialize)]
struct Record {
    seed: u32,
    allies: Vec<String>,
    ordinary: String,
    fights: usize,
    arms: Vec<Arm>,
}

fn evaluate(c: &Content, run: &Run, t: &Tower, order: &[usize]) -> Score {
    let team = order
        .iter()
        .map(|&i| run.team[i].clone())
        .collect::<Vec<_>>();
    let slot = order.iter().position(|&i| i == 4).unwrap();
    let mut result = Score::default();
    for (j, foe) in t.floors[2].iter().enumerate() {
        let s = run.seed.wrapping_mul(6427).wrapping_add(j as u32 * 2) & !1;
        for coin in [0, 1] {
            let f = fight(c, &team, &foe.team, s | coin, Log::Full);
            result.add(&f, slot);
        }
    }
    result
}

fn trial(
    c: &Content,
    arms: &[(String, Content)],
    train: &Tower,
    t: &Tower,
    s: u32,
    plan: &Plan,
) -> Option<Record> {
    let seen = prefix(c, train, t, s, false)?;
    let slot = offered(c, &seen, "slot2", 2).0?;
    let helper = others(c, &seen, 1).next()?;
    let instead = others(c, &seen, 2).collect::<Vec<_>>();
    if instead.is_empty() {
        return None;
    }
    let mut r = prefix(c, train, t, s, true)?;
    assert_eq!(r.offers, seen.offers);
    buy(c, t, &mut r, helper, 3);
    let allies = r.team.iter().map(|u| u.looks[0].clone()).collect();
    let (practice, normal, j) = instead
        .into_iter()
        .map(|i| {
            let mut a = r.clone();
            buy(c, t, &mut a, i, 4);
            let (w, j) = arrange(c, train, &a, plan);
            (w, a, j)
        })
        .max_by_key(|x| x.0)
        .unwrap();
    buy(c, t, &mut r, slot, 4);
    let ordinary = normal.team[4].looks[0].clone();
    assert_eq!(normal.gold, r.gold);
    let mut rows = vec![Arm {
        name: "ordinary".into(),
        practice,
        order: plan.layout[j].clone(),
        own: evaluate(c, &normal, t, &plan.layout[j]),
        stripped: Score::default(),
    }];
    for (tag, config) in arms {
        let (practice, j) = arrange(config, train, &r, plan);
        let order = plan.layout[j].clone();
        let own = evaluate(config, &r, t, &order);
        let stripped = if tag == "plain" {
            Score::default()
        } else {
            evaluate(c, &r, t, &order)
        };
        rows.push(Arm {
            name: tag.clone(),
            practice,
            order,
            own,
            stripped,
        });
    }
    Some(Record {
        seed: s,
        allies,
        ordinary,
        fights: t.floors[2].len() * 2,
        arms: rows,
    })
}

pub(super) fn study(a: &[String], full: bool) {
    let input = fs::read_to_string(&a[0]).unwrap();
    let configs: Vec<(String, serde_json::Value)> = serde_json::from_str(&input).unwrap();
    let arms = configs
        .into_iter()
        .map(|(key, v)| (key, Content::load(&v.to_string()).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(arms[0].0, "plain");
    let c = &arms[0].1;
    let load = |i: usize| Tower::load(c, &fs::read_to_string(&a[i]).unwrap()).unwrap();
    let (train, t) = (load(1), load(2));
    assert_ne!(train.floors[2], t.floors[2]);
    for (_, v) in &arms {
        assert_eq!(v.heroes, c.heroes);
        assert!(t.floors[2].iter().all(|o| {
            o.team
                .iter()
                .all(|u| u.nodes.iter().all(|n| n.ability != Ability::Y21))
        }));
    }
    let seed = a[5].parse::<u32>().unwrap();
    let n = a[4].parse::<usize>().unwrap();
    let mut w = BufWriter::new(fs::File::create(&a[3]).unwrap());
    let layout = orders(5)
        .into_iter()
        .filter(|p| full || p.iter().copied().filter(|&j| j < 3).eq(0..3))
        .collect::<Vec<_>>();
    let plan = Plan {
        full: true,
        follow: false,
        adapt: false,
        layout,
        show: None,
    };
    let mut count = 0;
    for s in seed..seed + 2_000_000 {
        if let Some(row) = trial(c, &arms, &train, &t, s, &plan) {
            serde_json::to_writer(&mut w, &row).unwrap();
            writeln!(w).unwrap();
            count += 1;
            if count == n {
                break;
            }
        }
    }
    assert_eq!(count, n);
}
