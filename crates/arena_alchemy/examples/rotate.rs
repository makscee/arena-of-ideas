//! How often can ONE already legal, free action matter on a real draft?
//! Choose it on one practice field. Test it on two disjoint panels from
//! another field. The recorded team's own opponent is never consulted.
use arena_alchemy::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::{env, fs};

#[derive(Deserialize)]
struct Trace {
    seed: u32,
    battles: Vec<Battle>,
}
#[derive(Deserialize)]
struct Battle {
    lineup: Vec<Unit>,
}

#[derive(Default)]
struct Logbook {
    wins: [usize; 2],
    wake: Vec<BTreeSet<(u32, u32)>>,
    fired: Vec<BTreeSet<u32>>,
}

struct Panel<'a> {
    enemies: Vec<(&'a [Unit], u32)>,
}
impl<'a> Panel<'a> {
    fn new(rows: &'a [Trace], floor: usize, n: usize, rng: &mut Rng) -> Self {
        let mut enemies = rows
            .iter()
            .filter_map(|r| r.battles.get(floor - 1))
            .collect::<Vec<_>>();
        assert!(
            n <= enemies.len(),
            "floor {floor} needs {n}, got {}",
            enemies.len()
        );
        let mut picked = vec![];
        for _ in 0..n {
            let j = rng.index(enemies.len());
            let team = &enemies.swap_remove(j).lineup;
            let seed = rng.draw() & !1;
            for coin in [0, 1] {
                picked.push((team.as_slice(), seed | coin));
            }
        }
        Self { enemies: picked }
    }
    fn practice(&self, c: &Content, team: &[Unit]) -> usize {
        self.enemies
            .iter()
            .filter(|(foe, seed)| fight(c, team, foe, *seed, Log::Result).winner == Winner::A)
            .count()
    }
    fn test(&self, c: &Content, team: &[Unit]) -> Logbook {
        let who = |s: &str| {
            team.get(s.strip_prefix('A')?.parse::<usize>().ok()?.checked_sub(1)?)
                .map(|u| u.id)
        };
        let mut book = Logbook::default();
        for (i, (foe, seed)) in self.enemies.iter().enumerate() {
            let f = fight(c, team, foe, *seed, Log::Full);
            book.wins[2 * i / self.enemies.len()] += usize::from(f.winner == Winner::A);
            let mut fired = BTreeSet::new();
            let mut links = BTreeSet::new();
            for e in &f.events {
                let EventKind::Trigger { unit, .. } = &e.kind else {
                    continue;
                };
                let Some(to) = who(unit) else { continue };
                fired.insert(to);
                if let Some(k) = e.cause
                    && let EventKind::Node { unit, .. } = &f.events[k].kind
                    && let Some(from) = who(unit)
                    && from != to
                {
                    links.insert((from, to));
                }
            }
            book.wake.push(links);
            book.fired.push(fired);
        }
        book
    }
}

#[derive(Serialize, Clone)]
struct Decision {
    action: Option<Action>,
    card: Option<String>,
    from: Option<Side>,
    to: Option<Side>,
    reversed: bool,
    options: usize,
    train: usize,
    wins: [usize; 2],
    // Count individual battles with at least one new unit-to-unit link,
    // a new source activating a previously silent listener, or one lost.
    new_link: usize,
    woke: usize,
    lost_link: usize,
}
#[derive(Serialize)]
struct Record {
    seed: u32,
    floor: usize,
    block: usize,
    practice_fights: usize,
    tests_per_panel: usize,
    original_train: usize,
    original: [usize; 2],
    choices: BTreeMap<&'static str, Decision>,
}

struct Variant {
    action: Option<Action>,
    team: Vec<Unit>,
    train: usize,
    reversed: bool,
}
fn measure(
    c: &Content,
    pool: &[Vec<Trace>],
    block: usize,
    r: &Trace,
    floor: usize,
    n: usize,
) -> Record {
    let team = &r.battles[floor - 1].lineup;
    let mut rng = Rng(r.seed.wrapping_add(842_000_000 + 1_003 * floor as u32));
    let practice = Panel::new(&pool[(block + 1) % 3], floor, n, &mut rng);
    let test = Panel::new(&pool[(block + 2) % 3], floor, 2 * n, &mut rng);
    let base = test.test(c, team);
    let initial = practice.practice(c, team);
    let mut v = vec![Variant {
        action: None,
        team: team.clone(),
        train: initial,
        reversed: false,
    }];
    let mut groups = BTreeMap::<&'static str, Vec<usize>>::from([
        ("aligned", vec![0]),
        ("free", vec![0]),
        ("rank", vec![0]),
        ("either", vec![0]),
    ]);
    for (i, u) in team.iter().enumerate() {
        if i > 0 {
            let mut ranks = team.clone();
            ranks.swap(i - 1, i);
            let train = practice.practice(c, &ranks);
            let j = v.len();
            v.push(Variant {
                action: Some(Action::Reorder { from: i - 1, to: i }),
                team: ranks,
                train,
                reversed: false,
            });
            for k in ["rank", "either"] {
                groups.get_mut(k).unwrap().push(j);
            }
        }
        if u.nodes.len() != 1 {
            continue;
        }
        for action in sane_move_actions(c, u, i) {
            let Action::MoveAbility { key, to, .. } = action else {
                unreachable!()
            };
            let mut turned = team.clone();
            turned[i] = u.move_ability(c, key, to).unwrap();
            let x = &turned[i];
            assert_ne!(x.nodes[0].dir, u.nodes[0].dir);
            let likes = c.abilities[&x.nodes[0].ability].likes;
            let reversed = likes != Affinity::Any && likes != x.view(c).nodes[0].reach.side;
            let train = practice.practice(c, &turned);
            let j = v.len();
            v.push(Variant {
                action: Some(action),
                team: turned,
                train,
                reversed,
            });
            groups.get_mut("free").unwrap().push(j);
            if !reversed {
                groups.get_mut("aligned").unwrap().push(j);
            }
        }
    }
    // When scores tie, keep the card as played, then prefer an ordinary
    // adjacent swap, then a move to a port with the intended affinity.
    let free = groups["free"][1..].to_vec();
    groups.get_mut("either").unwrap().extend(free);
    let mut saved = BTreeMap::<usize, Decision>::new();
    let mut choices = BTreeMap::new();
    for (mode, indices) in groups {
        let &j = indices
            .iter()
            .min_by_key(|&&j| (std::cmp::Reverse(v[j].train), v[j].reversed))
            .unwrap();
        let mut d = saved
            .entry(j)
            .or_insert_with(|| {
                let item = &v[j];
                let eval;
                let book = if j == 0 {
                    &base
                } else {
                    eval = test.test(c, &item.team);
                    &eval
                };
                let mut new_link = 0;
                let mut lost_link = 0;
                let mut woke = 0;
                for (i, (before, after)) in base.wake.iter().zip(&book.wake).enumerate() {
                    new_link += usize::from(!after.is_subset(before));
                    lost_link += usize::from(!before.is_subset(after));
                    woke += usize::from(after.iter().any(|(_, b)| !base.fired[i].contains(b)));
                }
                let mut d = Decision {
                    action: item.action.clone(),
                    card: None,
                    from: None,
                    to: None,
                    reversed: item.reversed,
                    options: 0,
                    train: item.train,
                    wins: book.wins,
                    new_link,
                    woke,
                    lost_link,
                };
                if let Some(Action::MoveAbility { unit, .. }) = item.action {
                    d.card = Some(team[unit].looks[0].clone());
                    d.from = Some(team[unit].nodes[0].dir);
                    d.to = Some(item.team[unit].nodes[0].dir);
                }
                d
            })
            .clone();
        d.options = indices.len() - 1;
        choices.insert(mode, d);
    }
    Record {
        seed: r.seed,
        floor,
        block,
        practice_fights: 2 * n,
        tests_per_panel: 2 * n,
        original_train: initial,
        original: base.wins,
        choices,
    }
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    assert!(
        a.len() == 6,
        "rotate CONTENT OUTPUT N SAMPLE0 SAMPLE1 SAMPLE2"
    );
    let mut c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    // Only the option generator reads Single. The fight gets the same laws.
    c.law.probe.single = Single::Free;
    let mut out = BufWriter::new(fs::File::create(&a[1]).unwrap());
    let n = a[2].parse::<usize>().unwrap();
    let pool = a[3..]
        .iter()
        .map(|s| {
            BufReader::new(fs::File::open(s).unwrap())
                .lines()
                .map(|l| serde_json::from_str::<Trace>(&l.unwrap()).unwrap())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let mut ids = BTreeSet::new();
    assert!(pool.iter().flatten().all(|t| ids.insert(t.seed)));
    for (block, rows) in pool.iter().enumerate() {
        for r in rows {
            for floor in [2, 3, 4, 6, 9] {
                if r.battles.len() < floor {
                    continue;
                }
                let entry = measure(&c, &pool, block, r, floor, n);
                serde_json::to_writer(&mut out, &entry).unwrap();
                writeln!(out).unwrap();
            }
        }
    }
}
