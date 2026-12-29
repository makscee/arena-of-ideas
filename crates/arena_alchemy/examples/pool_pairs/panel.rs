use super::*;

// Keep whole tower-generation trajectories together, including on the next
// floor. Start from the smallest (last) row so that it has both groups.
pub struct Bank<'a> {
    field: &'a Tower,
    rows: Vec<[Vec<usize>; 2]>,
}

fn shuffle<T>(rng: &mut Rng, items: &mut [T]) {
    for i in (1..items.len()).rev() {
        items.swap(i, rng.index(i + 1));
    }
}

impl<'a> Bank<'a> {
    pub fn new(field: &'a Tower) -> RulesResult<Self> {
        let mut group = BTreeMap::new();
        let mut rows = vec![];
        let mut rng = Rng(0x2d0b_d8b1);
        for row in field.floors.iter().rev() {
            let mut buckets = [vec![], vec![]];
            let mut unseen = vec![];
            for (i, foe) in row.iter().enumerate() {
                if let Some(&k) = group.get(&foe.origin.strategy) {
                    let b: &mut Vec<usize> = &mut buckets[k];
                    b.push(i);
                } else {
                    unseen.push(i);
                }
            }
            shuffle(&mut rng, &mut unseen);
            for i in unseen {
                let k = *group
                    .entry(&row[i].origin.strategy)
                    .or_insert_with(|| usize::from(buckets[0].len() >= row.len().div_ceil(3)));
                buckets[k].push(i);
            }
            if buckets.iter().any(Vec::is_empty) {
                return Err("need at least two distinct pool_eval origins per test floor".into());
            }
            rows.push(buckets);
        }
        rows.reverse();
        Ok(Self { field, rows })
    }

    pub fn sizes(&self) -> Vec<[usize; 2]> {
        self.rows
            .iter()
            .map(|[a, b]| [a.len().min(12), b.len().min(24)])
            .collect()
    }

    pub fn panels(&self, field: u32, start: u32, floor: usize) -> [Panel<'a>; 2] {
        std::array::from_fn(|k| {
            let mut mixer = Rng(field ^ 0x3278_49bf);
            let mut root = Rng(mixer.draw() ^ start);
            let mut domain = Rng(root.draw() ^ ((floor * 2 + k) as u32));
            let mut choose = Rng(domain.draw());
            let mut combat = Rng(domain.draw());
            let mut shops = Rng(domain.draw());
            let mut now = self.rows[floor - 1][k].clone();
            let mut next = self
                .rows
                .get(floor)
                .map(|r| r[k].clone())
                .unwrap_or_default();
            shuffle(&mut choose, &mut now);
            shuffle(&mut choose, &mut next);
            let mut panel = Vec::new();
            for (j, i) in now.into_iter().take([12, 24][k]).enumerate() {
                let team = &self.field.floors[floor - 1][i].team;
                let later = (!next.is_empty()).then(|| Duel {
                    team: &self.field.floors[floor][next[j % next.len()]].team,
                    seed: combat.draw() & !1,
                });
                panel.push(Draw {
                    now: Duel {
                        team,
                        seed: combat.draw() & !1,
                    },
                    later,
                    rolls: shops.draw(),
                    market: shops.draw(),
                });
            }
            Panel(panel)
        })
    }
}

pub struct Duel<'a> {
    pub team: &'a [Unit],
    pub seed: u32,
}

impl Duel<'_> {
    pub fn wins(&self, c: &Content, team: &[Unit]) -> i32 {
        [self.seed, self.seed | 1]
            .into_iter()
            .map(|s| i32::from(fight(c, team, self.team, s, Log::Result).winner == Winner::A))
            .sum()
    }
}

pub struct Draw<'a> {
    pub now: Duel<'a>,
    pub later: Option<Duel<'a>>,
    pub rolls: u32,
    pub market: u32,
}
pub struct Panel<'a>(pub Vec<Draw<'a>>);

impl Panel<'_> {
    pub fn score(&self, c: &Content, team: &[Unit]) -> i32 {
        self.0.iter().map(|d| d.now.wins(c, team)).sum()
    }

    pub fn pp(&self, diff: i32) -> f64 {
        diff as f64 * 50. / self.0.len() as f64
    }
}
