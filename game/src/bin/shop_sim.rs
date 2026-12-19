//! Matched 20-shop drafts. Both policies see only their own shop. Play the
//! resulting teams against each other, even after losses, to sample every floor.
#[cfg(not(target_arch = "wasm32"))]
mod experiment {
    use arena::{
        fusion::FusionChoice,
        rng::Rng,
        shop::{Economy, Shop, lineup, matches},
        tier_one::{hero, simulate_lineups_with_side_seeds},
    };

    fn draft(s: &mut Shop, wide: bool, rng: &mut Rng) -> usize {
        let mut fused = 0;
        for _ in 0..32 {
            let mut parents = s
                .team
                .iter()
                .enumerate()
                .filter(|(_, u)| u.fusible())
                .map(|(i, _)| i);
            if let (Some(a), Some(b)) = (parents.next(), parents.next()) {
                s.fuse(a, b, FusionChoice::ALL[rng.gen_range(6)]).unwrap();
                fused += 1;
                continue;
            }
            let mut buys = vec![];
            for (i, o) in s.offers.iter().enumerate() {
                let Some(o) = o else { continue };
                let cost = s.economy.price(o.hero.tier);
                let value =
                    i32::from(o.hero.stats.power + o.hero.stats.health) + i32::from(o.hero.tier);
                if cost <= s.gold && s.team.len() < 5 {
                    buys.push((value + if wide { 30 } else { 10 }, i, None))
                }
                if cost - 1 <= s.gold {
                    for (j, u) in s.team.iter().enumerate() {
                        if matches(u, o.hero) {
                            buys.push((if u.fusible() { 5 } else { 24 }, i, Some(j)))
                        }
                    }
                }
            }
            if let Some((_, i, j)) = buys.into_iter().max() {
                assert!(s.buy(i, j));
            } else if s.gold >= 2 && (s.free > 0 || s.gold >= 5) && !s.opening() {
                assert!(s.reroll());
            } else {
                break;
            }
        }
        fused
    }
    fn trial(e: Economy, n: u64, offset: u64) {
        let mut first = vec![];
        let (mut full, mut mix, mut late, mut fusions, mut stalls, mut wide_wins, mut ties) =
            (0, 0, 0, 0, 0, 0, 0);
        for seed in offset..offset + n {
            let mut shops = [Shop::new(seed * 2 + 1, e), Shop::new(seed * 2 + 2, e)];
            let mut rng = Rng::derive(seed, 22, 0);
            let mut starts = [21; 2];
            for floor in 1..=20 {
                for (i, s) in shops.iter_mut().enumerate() {
                    if floor > 1 {
                        s.advance()
                    }
                    let cnt = draft(s, i == 0, &mut rng);
                    fusions += cnt;
                    if cnt > 0 {
                        starts[i] = starts[i].min(floor)
                    }
                    if floor == 5 && s.team.len() == 5 {
                        full += 1
                    }
                    if floor == 20 {
                        let has = |tier| {
                            s.team
                                .iter()
                                .flat_map(|u| &u.bases)
                                .any(|b| hero(b).tier == tier)
                        };
                        if has(5) {
                            late += 1;
                            if has(1) {
                                mix += 1
                            }
                        }
                    }
                }
                let teams = shops.each_ref().map(|s| lineup(&s.team));
                let rounds =
                    simulate_lineups_with_side_seeds(&teams, [rng.next_u32(), rng.next_u32()]);
                let last = rounds.last().unwrap();
                if last.stalled {
                    stalls += 1;
                    ties += 1
                } else {
                    match [0, 1].map(|i| last.after().living(i).next().is_some()) {
                        [true, false] => wide_wins += 1,
                        [false, true] => (),
                        _ => ties += 1,
                    }
                }
            }
            first.extend(starts);
        }
        first.sort_unstable();
        let pct = |x: usize| x as f64 * 50. / n as f64;
        println!(
            "{:?} {:?} {:?} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {}",
            e.prices,
            e.starts,
            e.weights,
            first[n as usize],
            pct(first.iter().filter(|&&f| f <= 10).count()),
            pct(full),
            pct(fusions) / 100.,
            pct(late),
            pct(mix),
            pct(2 * wide_wins + ties) / 20.,
            stalls
        );
    }
    pub fn run() {
        let n = std::env::args()
            .nth(1)
            .map(|s| s.parse().unwrap())
            .unwrap_or(256u64);
        assert!(n > 0);
        let offset = std::env::args()
            .nth(2)
            .map(|s| s.parse().unwrap())
            .unwrap_or(0u64);
        println!(
            "{n} pairs per arm | median first fuse (21=none) | fused by 10 % | full at 5 % | fuses/team | T5 % | T1+T5 % | width score % | stalls"
        );
        for starts in [[1, 3, 5, 7, 9], [1, 4, 7, 10, 13], [1, 5, 9, 13, 17]] {
            for weights in [[1; 5], [1, 2, 3, 4, 5]] {
                for prices in [[3; 5], [4; 5], [5; 5], [4, 5, 6, 7, 8]] {
                    trial(
                        Economy {
                            prices,
                            starts,
                            weights,
                        },
                        n,
                        offset,
                    )
                }
            }
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    experiment::run()
}
#[cfg(target_arch = "wasm32")]
fn main() {}
