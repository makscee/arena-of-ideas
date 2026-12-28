//! Two purchases in one unfiltered floor-three shop. Keep all original first-
//! and second-floor offers, fights and purchases fixed. Use only visible
//! cards and separate practice opponents to arrange every possible pair.
//! Neither validation tower can rank a purchase, formation or offer.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

type Key = [usize; 2];

/// A random matching is a permutation on the *whole* open pool, including
/// the cards with no affinities. Draw a uniform leader, then choose one
/// permutation with the second draw. Each name therefore has exactly 1/N
/// marginal probability in both slots. It need not have many partners.
fn matching(links: &[Vec<usize>], salt: usize) -> Vec<usize> {
    fn shuffle<T>(rng: &mut Rng, items: &mut [T]) {
        for j in (1..items.len()).rev() {
            items.swap(j, rng.index(j + 1));
        }
    }
    fn assign(
        k: usize,
        edges: &[Vec<usize>],
        occupied: &mut [Option<usize>],
        seen: &mut [bool],
    ) -> bool {
        for &p in &edges[k] {
            if std::mem::replace(&mut seen[p], true) {
                continue;
            }
            if occupied[p].is_none_or(|old| assign(old, edges, occupied, seen)) {
                occupied[p] = Some(k);
                return true;
            }
        }
        false
    }
    let n = links.len();
    let mut rng = Rng(123_401 + salt as u32 * 3137);
    let mut left = (0..n).collect::<Vec<_>>();
    let mut edges = links.to_vec();
    shuffle(&mut rng, &mut left);
    for a in &mut edges {
        shuffle(&mut rng, a);
    }
    let mut occupied = vec![None; n];
    let mut rest = vec![];
    for k in left {
        if !assign(k, &edges, &mut occupied, &mut vec![false; n]) {
            rest.push(k);
        }
    }
    shuffle(&mut rng, &mut rest);
    let mut out = vec![n; n];
    for (p, k) in occupied.into_iter().enumerate() {
        let j = k.unwrap_or_else(|| rest.pop().unwrap());
        assert_eq!(out[j], n);
        out[j] = p;
    }
    assert!(rest.is_empty() && !out.contains(&n));
    out
}

struct Deck<'a> {
    pool: Vec<&'a Hero>,
    ways: Vec<Vec<usize>>,
    partners: Vec<Vec<usize>>,
}

impl<'a> Deck<'a> {
    fn new(c: &'a Content, mut sample: Run) -> Self {
        let pool = c
            .heroes
            .iter()
            .filter(|h| h.tier <= c.tier(3))
            .collect::<Vec<_>>();
        let mut ways = vec![];
        for (i, &from) in pool.iter().enumerate() {
            sample.team = vec![make(c, 1, from)];
            let mut candidates = vec![];
            for (j, &to) in pool.iter().enumerate() {
                let [a, b, _] = sample.resource_fit(c, &make(c, 2, to));
                if i != j && (a || b) {
                    candidates.push(j);
                }
            }
            ways.push(candidates);
        }
        let partners = (0..pool.len()).map(|salt| matching(&ways, salt)).collect();
        Self {
            pool,
            ways,
            partners,
        }
    }

    fn offers(&self, c: &Content, r: &Run) -> BTreeMap<&'static str, Vec<usize>> {
        let n = self.pool.len();
        let base = r
            .offers
            .iter()
            .flatten()
            .map(|o| {
                self.pool
                    .iter()
                    .position(|h| h.name == o.unit.looks[0])
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(base.len(), 4);
        let mut rows = BTreeMap::new();
        rows.insert("plain", base.clone());
        let mut extra = base.clone();
        let mut rng = r.rng;
        extra.push(rng.index(n));
        rows.insert("larger", extra);
        let choose = |opts: &[usize], j: usize| {
            if opts.is_empty() {
                j
            } else {
                opts[j * opts.len() / n]
            }
        };
        // Rank of one ordinary draw within the pool is re-used, so every
        // alternative sees exactly the same three other offers. This is a
        // discrete approximation to a conditional roll, unlike the bijection.
        let mut fit = vec![];
        for (j, h) in self.pool.iter().enumerate() {
            let [a, b, _] = r.resource_fit(c, &make(c, 900, h));
            if a || b {
                fit.push(j);
            }
        }
        let mut team = base.clone();
        team[1] = choose(&fit, base[1]);
        rows.insert("team", team.clone());
        let alternatives = fit
            .iter()
            .copied()
            .filter(|&j| self.pool[j].trigger != self.pool[team[1]].trigger)
            .collect::<Vec<_>>();
        team[3] = choose(&alternatives, base[3]);
        rows.insert("two", team);
        let mut offered = base.clone();
        let mut fair = base.clone();
        for j in [1, 3] {
            offered[j] = choose(&self.ways[base[j - 1]], base[j]);
            fair[j] = self.partners[base[j]][base[j - 1]];
            rows.insert(if j == 1 { "pair" } else { "pairs" }, offered.clone());
            rows.insert(if j == 1 { "uniform" } else { "uniform2" }, fair.clone());
        }
        rows
    }
}

#[derive(Default, Serialize)]
struct Score {
    won: u32,
    active: u32,
    link: u32,
    inside: u32,
}

impl Score {
    fn record(&mut self, c: &Content, f: &Fight, order: &[usize]) {
        let j = |label: &str| {
            label
                .strip_prefix('A')?
                .parse::<usize>()
                .ok()?
                .checked_sub(1)
                .and_then(|i| order.get(i).copied())
        };
        self.won += u32::from(f.winner == Winner::A);
        self.active += u32::from(
            order
                .iter()
                .enumerate()
                .all(|(i, &p)| p < 3 || f.stats[i].triggers > 0),
        );
        let (mut link, mut inside) = (false, false);
        for e in &f.events {
            let EventKind::Trigger { unit, trigger, .. } = &e.kind else {
                continue;
            };
            let Some(h) = c.triggers[trigger].hear else {
                continue;
            };
            if !Thing::ALL.iter().any(|t| t.event() == h.on) {
                continue;
            }
            let Some(k) = e.cause else { continue };
            let EventKind::Node { unit: src, .. } = &f.events[k].kind else {
                continue;
            };
            let (Some(a), Some(b)) = (j(src), j(unit)) else {
                continue;
            };
            if a != b && (a >= 3 || b >= 3) {
                link = true;
                inside |= a >= 3 && b >= 3;
            }
        }
        self.link += u32::from(link);
        self.inside += u32::from(inside);
    }
}

#[derive(Serialize)]
struct Pair {
    cards: Key,
    order: Vec<usize>,
    train: usize,
    test: [Score; 2],
}

#[derive(Serialize)]
struct Shelf<'a> {
    seed: u32,
    team: Vec<String>,
    names: Vec<&'a str>,
    offers: BTreeMap<&'static str, Vec<usize>>,
    pairs: Vec<Pair>,
}

fn evaluate(
    env: (&Content, &Tower, [&Tower; 2]),
    plan: &Plan,
    deck: &Deck,
    r: &Run,
    cards: Key,
) -> Pair {
    let (c, train, tests) = env;
    // Use the ordinary shop's distinct instance keys for any offered pair.
    // These are legal purchases with the usual team size, tier and price.
    let mut v = r.clone();
    for (i, &j) in cards.iter().enumerate() {
        let u = &mut v.offers[i].as_mut().unwrap().unit;
        *u = make(c, u.id, deck.pool[j]);
    }
    v.validate(c).unwrap();
    buy(c, tests[0], &mut v, 0, 3);
    buy(c, tests[0], &mut v, 1, 4);
    v.validate(c).unwrap();
    let (won, idx) = arrange(c, train, &v, plan);
    let order = plan.layout[idx].clone();
    let team = order.iter().map(|&j| v.team[j].clone()).collect::<Vec<_>>();
    let test = std::array::from_fn(|b| {
        let mut score = Score::default();
        assert_eq!(tests[b].floors[2].len(), 16);
        for (i, foe) in tests[b].floors[2].iter().enumerate() {
            let s = r
                .seed
                .wrapping_mul(83)
                .wrapping_add(3000 * b as u32 + 2 * i as u32)
                & !1;
            for coin in [0, 1] {
                let f = fight(c, &team, &foe.team, s | coin, Log::Full);
                score.record(c, &f, &order);
            }
        }
        score
    });
    Pair {
        cards,
        order,
        train: won,
        test,
    }
}

pub(super) fn study(a: &[String], full: bool) {
    let c = Content::load(&fs::read_to_string(&a[0]).unwrap()).unwrap();
    let load = |i: usize| Tower::load(&c, &fs::read_to_string(&a[i]).unwrap()).unwrap();
    let (train, t, u) = (load(1), load(2), load(7));
    assert_ne!(train.floors[2], t.floors[2]);
    assert_ne!(train.floors[2], u.floors[2]);
    assert_ne!(t.floors[2], u.floors[2]);
    assert_eq!(train.floors[2].len(), 16);
    let n = a[4].parse::<usize>().unwrap();
    let seed = a[5].parse::<u32>().unwrap();
    let mut out = BufWriter::new(fs::File::create(&a[3]).unwrap());
    let deck = Deck::new(&c, Run::new(&c, &t, seed));
    let layout = orders(5)
        .into_iter()
        .filter(|v| full || v.iter().copied().filter(|&j| j < 3).eq(0..3))
        .collect::<Vec<_>>();
    assert_eq!(layout.len(), if full { 120 } else { 20 });
    let plan = Plan {
        full: true,
        follow: false,
        adapt: false,
        layout,
        show: None,
    };
    let mut count = 0;
    for s in seed..seed + 2_000_000 {
        let Some(r) = prefix(&c, &train, &t, s, true) else {
            continue;
        };
        assert_eq!((r.team.len(), r.floor), (3, 3));
        assert!(r.gold >= 2 * c.cost);
        let offers = deck.offers(&c, &r);
        let mut pairs = BTreeSet::new();
        for row in offers.values() {
            for (p, &x) in row.iter().enumerate() {
                for &y in &row[p + 1..] {
                    pairs.insert([x.min(y), x.max(y)]);
                }
            }
        }
        let view = Shelf {
            seed: s,
            team: r.team.iter().map(|v| v.looks[0].clone()).collect(),
            names: deck.pool.iter().map(|h| h.name.as_str()).collect(),
            offers,
            pairs: pairs
                .into_iter()
                .map(|key| evaluate((&c, &train, [&t, &u]), &plan, &deck, &r, key))
                .collect(),
        };
        serde_json::to_writer(&mut out, &view).unwrap();
        writeln!(out).unwrap();
        count += 1;
        if count == n {
            break;
        }
    }
    assert_eq!(count, n);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_slots_are_uniform_even_with_one_popular_supplier() {
        for n in 2..40 {
            let mut ways = vec![vec![0]; n];
            ways[0] = (1..n).collect();
            let mut totals = vec![0; n];
            for j in 0..n {
                let perm = matching(&ways, j);
                assert_eq!(perm.iter().copied().collect::<BTreeSet<_>>().len(), n);
                assert_eq!(
                    perm.iter()
                        .enumerate()
                        .filter(|&(i, p)| ways[i].contains(p))
                        .count(),
                    2
                );
                for k in perm {
                    totals[k] += 1;
                }
            }
            assert_eq!(totals, vec![n; n]);
        }
    }
}
