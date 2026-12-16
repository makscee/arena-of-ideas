//! One exchange. There is no clock, initiative or death processing between hits.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}
