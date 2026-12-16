//! One exchange. There is no clock, initiative or death processing between hits.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Creature {
    pub power: u16,
    pub health: u16,
}

pub type Pair = [Creature; 2];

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
}
