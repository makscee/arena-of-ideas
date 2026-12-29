//! Can a shopper who passes a popular pair of abilities build another way?
//! The hidden climb, search opponents and reporting panel are kept separate.
//! Every action on the declining path is also verified against a normal shop.
use arena_alchemy::{Ability as A, EventKind as E, Trigger as T, bot::replay::Shopper, *};
use serde::Serialize;
use std::io::{BufWriter, Write};
use std::{env, fs};

#[derive(Default, Serialize, PartialEq, Eq)]
struct ResultRow {
    seed: u32,
    cleared: bool,
    wins: usize,
    floors: usize,
    tests: usize,
    fixed: usize,
    versus: [[usize; 2]; 2],
    purchases: Vec<(usize, String)>,
    team: Vec<Vec<String>>,
    pair9: bool,
    pair_active: bool,
    any: bool,
    grow: bool,
    used: bool,
    returned: bool,
    supply: bool,
    listen: bool,
    heard: usize,
    declined: usize,
    drops: usize,
}

fn has(team: &[Unit], verbs: &[A]) -> bool {
    team.iter()
        .flat_map(|u| &u.nodes)
        .any(|n| verbs.contains(&n.ability))
}

struct Trial {
    content: Content,
    practice: Tower,
    test: Tower,
    check: Tower,
    pair: [A; 2],
}

impl Trial {
    fn run(&self, seed: u32, decline: bool, mask: u8) -> ResultRow {
        let mut c = self.content.clone();
        c.law.probe.no_links = true;
        if mask != 15 {
            c.law.probe.component = Some(Component::DeathSources(mask));
        }
        let control = c.clone();
        c.law.probe.decline = decline.then_some(self.pair);
        let mut r = Run::new(&c, &self.practice, seed);
        let mut normal = decline.then(|| Run::new(&control, &self.practice, seed));
        let mut bot = Shopper::new(seed, true, false);
        let mut pilot = Rng(seed ^ 0x4ab6f1c9);
        let mut row = ResultRow {
            seed,
            ..ResultRow::default()
        };
        while !r.over {
            let floor = r.floor;
            let [opponent, roll, fight_seed, check] = std::array::from_fn(|_| pilot.draw());
            r.opponent.team.clear();
            r.opponent.origin = Origin {
                wins: 0,
                losses: 0,
                strategy: String::new(),
            };
            r.rng = Rng(roll);
            assert!(r.opponent.team.is_empty());
            if let Some(ordinary) = &mut normal {
                ordinary.opponent = r.opponent.clone();
                ordinary.rng = r.rng;
                check_visible(&r, ordinary, self.pair);
                row.declined += ordinary
                    .offers
                    .iter()
                    .flatten()
                    .filter(|o| self.pair.contains(&o.unit.nodes[0].ability))
                    .count();
            }
            bot.see(&c, &r);
            let plan = bot.plan(&c, &self.practice, &r);
            assert_eq!(plan.last(), Some(&Action::StartFight));
            for a in plan {
                if a == Action::StartFight {
                    break;
                }
                if let Action::Buy { offer, .. } | Action::BuyAndStack { offer, .. } = a {
                    let u = &r.offers[offer].as_ref().unwrap().unit;
                    assert!(!decline || !self.pair.contains(&u.nodes[0].ability));
                    row.purchases.push((floor, u.looks[0].clone()));
                }
                r.act_with_log(&c, &self.test, a.clone(), Log::Result)
                    .unwrap();
                if let Some(ordinary) = &mut normal {
                    ordinary
                        .act_with_log(&control, &self.test, a, Log::Result)
                        .unwrap();
                    check_visible(&r, ordinary, self.pair);
                }
            }
            assert!(!decline || !has(&r.team, &self.pair));
            r.validate(&c).unwrap();
            row.floors += 1;
            if floor == 9 {
                row.team = r.team.iter().map(|u| u.looks.clone()).collect();
                row.pair9 = r.team.iter().any(|u| {
                    u.trigger == T::Strike && u.nodes.iter().any(|n| n.ability == A::Shield)
                });
                row.any = r.team.iter().any(|u| u.trigger == T::Anydeath);
                row.grow = has(&r.team, &[A::Grow, A::Blessing]);
                row.supply = has(&r.team, &[A::Treant, A::Plague]);
                row.listen = r.team.iter().any(|u| u.trigger == T::Asummon);
                let mut grading = Rng(check);
                for foe in &self.check.floors[8] {
                    let group = usize::from(has(&foe.team, &[A::Treant, A::Plague]));
                    let x = grading.draw() & !1;
                    for first in [x, x | 1] {
                        let w = usize::from(
                            fight(&c, &r.team, &foe.team, first, Log::Result).winner == Winner::A,
                        );
                        row.tests += 1;
                        row.fixed += w;
                        row.versus[group][0] += 1;
                        row.versus[group][1] += w;
                    }
                }
            }
            r.opponent = self.test.pick(floor, &mut Rng(opponent)).clone();
            r.rng = Rng(fight_seed);
            let log = if floor >= 8 { Log::Full } else { Log::Result };
            if let Some(ordinary) = &mut normal {
                ordinary.opponent = r.opponent.clone();
                ordinary.rng = r.rng;
                ordinary
                    .act_with_log(&control, &self.test, Action::StartFight, Log::Result)
                    .unwrap();
            }
            let f = r
                .act_with_log(&c, &self.test, Action::StartFight, log)
                .unwrap()
                .unwrap();
            if let Some(ordinary) = &normal {
                check_visible(&r, ordinary, self.pair);
            }
            row.wins += usize::from(f.winner == Winner::A);
            // The log is enabled on floors 8–10. Actor ids are local to
            // this fight. Count a resolved Shield on the same striker only.
            let mut fired = Vec::new();
            for e in f.events {
                match e.kind {
                    E::Trigger {
                        unit,
                        trigger: T::Strike,
                        ..
                    } if unit.starts_with('A') && !fired.contains(&unit) => {
                        fired.push(unit);
                    }
                    E::Node {
                        unit,
                        ability: A::Shield,
                        fizzle: false,
                        ..
                    } if fired.contains(&unit) => {
                        assert!(floor >= 8);
                        assert!(floor != 9 || row.pair9);
                        row.pair_active = true;
                    }
                    E::Node {
                        unit,
                        ability: A::Grow | A::Blessing,
                        fizzle: false,
                        ..
                    } if unit.starts_with('A') => row.used = true,
                    E::Node {
                        unit,
                        ability: A::Reanimate,
                        fizzle: false,
                        ..
                    } if unit.starts_with('A') => row.returned = true,
                    E::Trigger {
                        unit,
                        trigger: T::Anydeath,
                        ..
                    } if unit.starts_with('A') => row.heard += 1,
                    E::Spent { dropped } => {
                        row.drops += dropped.iter().filter(|v| v.starts_with('A')).count()
                    }
                    _ => {}
                }
            }
        }
        row.cleared = r.won;
        row
    }
}

fn check_visible(restricted: &Run, normal: &Run, pair: [A; 2]) {
    let mut visible = normal.clone();
    for slot in &mut visible.offers {
        if slot
            .as_ref()
            .is_some_and(|o| pair.contains(&o.unit.nodes[0].ability))
        {
            *slot = None;
        }
    }
    // A pending fusion contains a private snapshot of the previous row.
    // Compare all visible fusion state, including the unselected unit,
    // then ignore just that snapshot, whose offers necessarily differ.
    if let (Some(a), Some(b)) = (&restricted.fusion, &visible.fusion) {
        assert_eq!((a.unit, &a.other, &a.moved), (b.unit, &b.other, &b.moved));
        visible.fusion = restricted.fusion.clone();
    }
    assert_eq!(*restricted, visible);
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert_eq!(
        a.len(),
        10,
        "avoid CONTENT PRACTICE TEST CHECK OUT SEED COUNT THREADS VERBS ARMS"
    );
    let content = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let load = |i: usize| Tower::load(&content, &fs::read_to_string(&a[i]).unwrap()).unwrap();
    let trial = Trial {
        practice: load(1),
        test: load(2),
        check: load(3),
        pair: serde_json::from_str(&a[8]).unwrap(),
        content,
    };
    let mut out = BufWriter::new(fs::File::create(&a[4]).unwrap());
    let arms: Vec<(String, bool, u8)> = serde_json::from_str(&a[9]).unwrap();
    let n = a[6].parse::<usize>().unwrap();
    let start = a[5].parse::<u32>().unwrap();
    let threads = a[7].parse::<usize>().unwrap();
    for jobs in (0..n * arms.len()).collect::<Vec<_>>().chunks(32) {
        let rows = parallel_map(jobs, threads, |&i| {
            let (name, decline, mask) = &arms[i % arms.len()];
            assert!(*mask <= 15);
            (
                name,
                trial.run(start + (i / arms.len()) as u32, *decline, *mask),
            )
        });
        for row in rows {
            serde_json::to_writer(&mut out, &row).unwrap();
            writeln!(out).unwrap();
        }
        out.flush().unwrap();
    }
}
