use super::*;
use std::sync::OnceLock;

pub const GHOST_COUNT: usize = 100 * POLICIES.len();
static GHOSTS: [OnceLock<History>; GHOST_COUNT] = [const { OnceLock::new() }; GHOST_COUNT];

/// Seed-major order, then the ten policies in trial.mjs order. Materialize
/// only the histories drawn by this run, with no simulator-only board path.
pub fn ghost(index: usize) -> &'static History {
    GHOSTS[index].get_or_init(|| {
        pilot_history(
            71001 + (index / POLICIES.len()) as u64,
            POLICIES[index % POLICIES.len()],
        )
    })
}

/// Counter-based SplitMix64. Rejection draws use a separate counter lane
/// for each round, independent of the shop stream and of all player actions.
pub fn ghost_index(seed: u64, round: u8) -> usize {
    assert!((1..=8).contains(&round));
    let mut counter = u64::from(round);
    let n = GHOST_COUNT as u64;
    loop {
        let mut x = seed.wrapping_add(counter.wrapping_mul(0x9e3779b97f4a7c15));
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        x ^= x >> 31;
        if x >= n.wrapping_neg() % n {
            return (x % n) as usize;
        }
        counter = counter.wrapping_add(8);
    }
}
pub fn opponent(seed: u64, round: u8) -> Board {
    ghost(ghost_index(seed, round)).rounds[usize::from(round) - 1].board
}
