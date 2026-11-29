//! Stub battle for the walk (slice 1): plain PWR/HP strikes on the R4 cadence.
//!
//! Each round walks the lanes left → right, alternating sides (`You 1 → Enemy 1 → You 2 …`),
//! and the first mover flips every round. The top unit of a lane strikes the opposite lane,
//! or the nearest living enemy when that lane is empty (ties go left). Strikes are one-way.
//! Abilities, stacks, auras and fatigue belong to the real engine (slice 3).

use crate::layout::LANES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    You,
    Enemy,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::You => Side::Enemy,
            Side::Enemy => Side::You,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Side::You => "You",
            Side::Enemy => "Enemy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fighter {
    /// Index into the caller's card list (only carried through to the beats).
    pub card: usize,
    pub pwr: u8,
    pub hp: u8,
}

pub type Lineup = [Option<Fighter>; LANES];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beat {
    pub round: u32,
    pub side: Side,
    pub lane: usize,
    pub target_lane: usize,
    pub damage: u8,
    pub hp_before: u8,
    pub hp_after: u8,
}

impl Beat {
    pub fn killed(&self) -> bool {
        self.hp_after == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Victory,
    Defeat,
}

#[derive(Debug, Clone)]
pub struct Battle {
    pub beats: Vec<Beat>,
    pub outcome: Outcome,
}

fn alive(row: &Lineup) -> bool {
    row.iter().any(|f| f.is_some())
}

/// The lane a striker in `lane` hits: the opposite lane, else the nearest living enemy, ties left.
pub fn pick_target(lane: usize, enemies: &Lineup) -> Option<usize> {
    if enemies[lane].is_some() {
        return Some(lane);
    }
    (1..LANES).find_map(|d| {
        let left = lane.checked_sub(d).filter(|&l| enemies[l].is_some());
        let right = Some(lane + d).filter(|&l| l < LANES && enemies[l].is_some());
        left.or(right)
    })
}

/// Plays the stub battle to the end. `you` must hold at least one unit.
pub fn simulate(you: Lineup, enemy: Lineup) -> Battle {
    assert!(alive(&you), "the walk needs at least one of your units");
    let mut rows = [you, enemy];
    let idx = |s: Side| if s == Side::You { 0 } else { 1 };
    let mut beats = Vec::new();
    let mut first = Side::You;
    let mut round = 1;

    loop {
        for lane in 0..LANES {
            for side in [first, first.other()] {
                let Some(striker) = rows[idx(side)][lane] else {
                    continue;
                };
                let foes = &mut rows[idx(side.other())];
                let Some(target_lane) = pick_target(lane, foes) else {
                    continue;
                };
                let target = foes[target_lane].as_mut().expect("picked a living target");
                let hp_before = target.hp;
                target.hp = target.hp.saturating_sub(striker.pwr);
                let hp_after = target.hp;
                if hp_after == 0 {
                    foes[target_lane] = None;
                }
                beats.push(Beat {
                    round,
                    side,
                    lane,
                    target_lane,
                    damage: striker.pwr,
                    hp_before,
                    hp_after,
                });
                if !alive(&rows[idx(side.other())]) {
                    let outcome = if side == Side::You {
                        Outcome::Victory
                    } else {
                        Outcome::Defeat
                    };
                    return Battle { beats, outcome };
                }
            }
        }
        first = first.other();
        round += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(card: usize, pwr: u8, hp: u8) -> Option<Fighter> {
        Some(Fighter { card, pwr, hp })
    }

    #[test]
    fn opposite_lane_first_then_nearest_with_ties_left() {
        let row: Lineup = [f(0, 1, 1), None, None, f(1, 1, 1), None];
        assert_eq!(pick_target(3, &row), Some(3));
        assert_eq!(pick_target(1, &row), Some(0));
        assert_eq!(pick_target(4, &row), Some(3));
        let tie: Lineup = [None, f(0, 1, 1), None, f(1, 1, 1), None];
        assert_eq!(pick_target(2, &tie), Some(1), "equal distance goes left");
        assert_eq!(pick_target(2, &[None; LANES]), None);
    }

    #[test]
    fn beats_alternate_by_lane_and_the_first_mover_flips_each_round() {
        let tough = |c| f(c, 1, 50);
        let you: Lineup = [tough(0), tough(1), None, None, None];
        let enemy: Lineup = [tough(2), tough(3), None, None, None];
        let b = simulate(you, enemy);
        let order: Vec<(u32, Side, usize)> =
            b.beats.iter().take(8).map(|x| (x.round, x.side, x.lane)).collect();
        assert_eq!(
            order,
            vec![
                (1, Side::You, 0),
                (1, Side::Enemy, 0),
                (1, Side::You, 1),
                (1, Side::Enemy, 1),
                (2, Side::Enemy, 0),
                (2, Side::You, 0),
                (2, Side::Enemy, 1),
                (2, Side::You, 1),
            ]
        );
    }

    #[test]
    fn strikes_are_one_way_and_the_dead_stop_striking() {
        // You lane 0 (3 PWR) kills Enemy lane 0 (2 HP) before it can strike back.
        let you: Lineup = [f(0, 3, 2), None, None, None, None];
        let enemy: Lineup = [f(1, 3, 2), f(2, 1, 5), None, None, None];
        let b = simulate(you, enemy);
        let first = &b.beats[0];
        assert_eq!((first.side, first.lane, first.target_lane), (Side::You, 0, 0));
        assert_eq!((first.hp_before, first.hp_after), (2, 0));
        assert!(first.killed());
        // Next beat is Enemy lane 1, which hits You lane 0 (nearest, to its left).
        let second = &b.beats[1];
        assert_eq!((second.side, second.lane, second.target_lane), (Side::Enemy, 1, 0));
        assert_eq!((second.hp_before, second.hp_after), (2, 1));
        assert!(b.beats.iter().all(|x| !(x.side == Side::Enemy && x.lane == 0)));
    }

    #[test]
    fn the_battle_ends_on_the_last_kill() {
        let you: Lineup = [f(0, 5, 9), None, None, None, None];
        let enemy: Lineup = [None, None, None, None, f(1, 1, 3)];
        let b = simulate(you, enemy);
        assert_eq!(b.outcome, Outcome::Victory);
        assert_eq!(b.beats.len(), 1);
        assert_eq!(b.beats[0].target_lane, 4);

        let weak: Lineup = [f(0, 1, 1), None, None, None, None];
        let strong: Lineup = [f(1, 5, 20), None, None, None, None];
        let lost = simulate(weak, strong);
        assert_eq!(lost.outcome, Outcome::Defeat);
        assert!(lost.beats.last().unwrap().killed());
    }

    #[test]
    fn the_same_lineups_replay_the_same_battle() {
        let you: Lineup = [f(0, 1, 5), f(1, 3, 2), f(2, 2, 4), f(3, 1, 3), f(4, 2, 4)];
        let enemy: Lineup = [f(5, 3, 2), f(6, 2, 5), f(7, 1, 3), f(8, 1, 5), None];
        let a = simulate(you, enemy);
        let b = simulate(you, enemy);
        assert_eq!(a.beats, b.beats);
        assert_eq!(a.outcome, b.outcome);
    }
}
