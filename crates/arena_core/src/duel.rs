//! The entire fight, resolved before playback. There is no clock, initiative or death processing between hits.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Creature {
    pub power: u16,
    pub health: u16,
}

pub type Pair = [Creature; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub before: Pair,
    pub after: Pair,
    pub damage: [u16; 2],
    pub fell: [bool; 2],
    pub stepped_up: [bool; 2],
}

pub fn strike([left, right]: Pair) -> Pair {
    [
        Creature {
            health: left.health.saturating_sub(right.power),
            ..left
        },
        Creature {
            health: right.health.saturating_sub(left.power),
            ..right
        },
    ]
}

pub fn resolve(before: Pair, counts: [usize; 2]) -> Outcome {
    let after = strike(before);
    let damage = [before[1].power, before[0].power];
    let fell = [after[0].health == 0, after[1].health == 0];
    let stepped_up = [fell[0] && counts[0] > 1, fell[1] && counts[1] > 1];
    Outcome {
        before,
        after,
        damage,
        fell,
        stepped_up,
    }
}

/// Starting team size capacity before combat summons.
pub const CAPACITY: usize = 5;

/// Global combat summon cap matching `aaa319acf:assets/ron/_.global_settings.ron`.
pub const SUMMON_LIMIT: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Unit {
    pub art: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hero: Option<crate::fusion::FusedUnit>,
    pub stats: Creature,
}

impl Unit {
    pub fn plain(art: usize, power: u16, health: u16) -> Self {
        Self {
            art,
            hero: None,
            stats: Creature { power, health },
        }
    }

    pub fn from_fused(art: usize, fused: crate::fusion::FusedUnit) -> Self {
        let stats = fused.stats();
        Self {
            art,
            hero: Some(fused),
            stats,
        }
    }

    pub fn from_hero(art: usize, hero: &crate::tier_one::Hero) -> Self {
        Self::from_fused(art, crate::fusion::FusedUnit::from_hero(hero))
    }

    pub fn display_name(&self) -> String {
        self.hero
            .as_ref()
            .map_or_else(|| "Plain".into(), crate::fusion::FusedUnit::name)
    }
}

/// Dynamic team lineups (`Vec<Unit>` per side), supporting starting teams up to `CAPACITY`
/// and combat summons beyond 5 up to `SUMMON_LIMIT`.
pub type Teams = [Vec<Unit>; 2];

pub fn opening() -> Teams {
    [
        [(3, 3), (2, 5), (4, 2), (1, 6), (5, 3)],
        [(3, 3), (4, 3), (2, 4), (5, 2), (3, 5)],
    ]
    .map(|team| {
        team.into_iter()
            .enumerate()
            .map(|(art, (power, health))| Unit::plain(art, power, health))
            .collect()
    })
}

pub use crate::tier_one::Round;

pub fn battle(teams: &Teams, counts: [usize; 2]) -> Vec<Round> {
    crate::tier_one::simulate(teams, counts, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lethal_hits_are_simultaneous() {
        let equal = [Creature {
            power: 3,
            health: 3,
        }; 2];
        assert_eq!(strike(equal).map(|c| c.health), [0, 0]);
        let mut boosted = equal;
        boosted[0].health += 1;
        assert_eq!(strike(boosted).map(|c| c.health), [1, 0]);
        boosted.reverse();
        assert_eq!(strike(boosted).map(|c| c.health), [0, 1]);
    }

    #[test]
    fn overkill_does_not_cancel_the_weaker_hit() {
        let pair = [
            Creature {
                power: 2,
                health: 1,
            },
            Creature {
                power: 9,
                health: 3,
            },
        ];
        assert_eq!(strike(pair).map(|c| c.health), [0, 1]);
    }

    #[test]
    fn resolve_tracks_damage_deaths_and_reserves_stepping_up() {
        let equal = [Creature {
            power: 3,
            health: 3,
        }; 2];
        let duel = resolve(equal, [1, 1]);
        assert_eq!(duel.damage, [3, 3]);
        assert_eq!(duel.fell, [true, true]);
        assert_eq!(duel.stepped_up, [false, false]);

        let team = resolve(equal, [2, 4]);
        assert_eq!(team.fell, [true, true]);
        assert_eq!(team.stepped_up, [true, true]);

        let survivor = resolve(
            [
                Creature {
                    power: 3,
                    health: 4,
                },
                Creature {
                    power: 3,
                    health: 3,
                },
            ],
            [2, 4],
        );
        assert_eq!(survivor.after.map(|c| c.health), [1, 0]);
        assert_eq!(survivor.fell, [false, true]);
        assert_eq!(survivor.stepped_up, [false, true]);
    }

    #[test]
    fn all_lineups_finish_and_carry_exact_remaining_hp() {
        let teams = opening();
        for left in 1..=CAPACITY {
            for right in 1..=CAPACITY {
                let counts = [left, right];
                let rounds = battle(&teams, counts);
                assert_eq!(rounds, battle(&teams, counts));
                let mut expected = [0; 2];
                let mut hp: [Vec<u16>; 2] = [
                    teams[0].iter().map(|u| u.stats.health).collect(),
                    teams[1].iter().map(|u| u.stats.health).collect(),
                ];
                for round in rounds {
                    assert_eq!(round.front, expected);
                    for side in 0..2 {
                        let at = expected[side];
                        assert!(at < counts[side]);
                        assert_eq!(round.outcome.before[side].health, hp[side][at]);
                        hp[side][at] = hp[side][at]
                            .saturating_sub(teams[1 - side][round.front[1 - side]].stats.power);
                        assert_eq!(round.outcome.after[side].health, hp[side][at]);
                        expected[side] += usize::from(hp[side][at] == 0);
                    }
                }
                assert!(expected[0] == left || expected[1] == right);
            }
        }
    }

    #[test]
    fn one_extra_hp_turns_a_loss_into_a_draw() {
        let mut teams = opening();
        assert_eq!(battle(&teams, [1, 2]).len(), 1);
        teams[0][0].stats.health += 1;
        let rounds = battle(&teams, [1, 2]);
        assert_eq!(rounds.len(), 2);
        assert_eq!(rounds[1].front, [0, 1]);
        assert_eq!(rounds[1].outcome.before.map(|c| c.health), [1, 3]);
        assert_eq!(rounds[1].outcome.fell, [true, true]);
    }
}
