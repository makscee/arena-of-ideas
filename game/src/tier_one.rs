//! Tier 1 battle definitions and the first reaction wave, independent of playback.
use crate::duel::{self, Creature, Pair};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trigger {
    AfterStrike,
    Death,
    AllyDeath,
    EnemyDeath,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    Owner,
    TriggerTarget,
    Caster,
    FrontAlly,
    FrontEnemy,
    RandomEnemy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    Strength(u16),
    Vitality(u16),
    Weakness(u16),
    Expose(u16),
    Amnesia(u16),
    Decay(u16),
    MagicMissile(u16),
    Shield(u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hero {
    pub name: &'static str,
    pub stats: Creature,
    pub trigger: Trigger,
    pub target: Target,
    pub effect: Effect,
}

const fn hero(
    name: &'static str,
    power: u16,
    health: u16,
    trigger: Trigger,
    target: Target,
    effect: Effect,
) -> Hero {
    Hero {
        name,
        stats: Creature { power, health },
        trigger,
        target,
        effect,
    }
}

use {Effect::*, Target::*, Trigger::*};

// Provisional starting values. A lineup can override stats without changing the pool.
pub const FIGHTER: Hero = hero("Fighter", 2, 5, AfterStrike, Owner, Strength(1));
pub const PREPPER: Hero = hero("Prepper", 3, 2, EnemyDeath, Owner, Vitality(1));
pub const SYREN: Hero = hero("Syren", 3, 3, AllyDeath, FrontEnemy, Weakness(1));
pub const SENSOR: Hero = hero("Sensor", 2, 4, AfterStrike, TriggerTarget, Expose(1));
pub const HYPNOTIST: Hero = hero("Hypnotist", 3, 4, AfterStrike, TriggerTarget, Amnesia(1));
pub const ROT: Hero = hero("Rot", 1, 5, AfterStrike, RandomEnemy, Decay(1));
pub const CASTER: Hero = hero("Caster", 4, 1, AllyDeath, Caster, MagicMissile(2));
pub const APOSTATE: Hero = hero("Apostate", 3, 3, AllyDeath, FrontAlly, Shield(1));
pub const CURSED: Hero = hero("Cursed", 2, 3, Death, Caster, Weakness(2));

pub const ROSTER: [Hero; 9] = [
    FIGHTER, PREPPER, SYREN, SENSOR, HYPNOTIST, ROT, CASTER, APOSTATE, CURSED,
];

/// Positions refer to the lineup before gaps close.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Slot(pub usize, pub usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reaction {
    pub owner: Slot,
    pub target: Slot,
    pub effect: Effect,
}

/// Resolve a fresh pair and collect effects with living recipients. No effect
/// can change another selector's view of this wave. The caller supplies a
/// replayable random index in 0..count for each nonempty random selection.
pub fn opening_wave(
    teams: [&[Hero]; 2],
    mut choose: impl FnMut(usize) -> usize,
) -> (Pair, Vec<Reaction>) {
    assert!(
        teams
            .iter()
            .all(|team| (1..=duel::CAPACITY).contains(&team.len()))
    );
    let after = duel::strike(teams.map(|team| team[0].stats));
    let fell = after.map(|unit| unit.health == 0);
    let front = |side: usize| {
        let index = usize::from(fell[side]);
        (index < teams[side].len()).then_some(Slot(side, index))
    };
    let mut wave = Vec::new();
    for (side, team) in teams.iter().enumerate() {
        let enemy = 1 - side;
        for (index, hero) in team.iter().enumerate() {
            let owner = Slot(side, index);
            let died = index == 0 && fell[side];
            // (unit the event happened to, unit that caused it)
            let (subject, caster) = match hero.trigger {
                AfterStrike if index == 0 && !died => (Slot(enemy, 0), owner),
                Death if died => (owner, Slot(enemy, 0)),
                AllyDeath if !died && fell[side] => (Slot(side, 0), Slot(enemy, 0)),
                EnemyDeath if !died && fell[enemy] => (Slot(enemy, 0), Slot(side, 0)),
                _ => continue,
            };
            let target = match hero.target {
                Owner => Some(owner),
                TriggerTarget => Some(subject),
                Caster => Some(caster),
                FrontAlly => front(side),
                FrontEnemy => front(enemy),
                RandomEnemy => front(enemy).map(|Slot(_, first)| {
                    let count = teams[enemy].len() - first;
                    let pick = choose(count);
                    assert!(pick < count);
                    Slot(enemy, first + pick)
                }),
            };
            if let Some(target) = target.filter(|s| s.1 != 0 || !fell[s.0]) {
                wave.push(Reaction {
                    owner,
                    target,
                    effect: hero.effect,
                });
            }
        }
    }
    (after, wave)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reactions(teams: [&[Hero]; 2]) -> Vec<(Slot, Slot, Effect)> {
        opening_wave(teams, |_| 0)
            .1
            .into_iter()
            .map(|r| (r.owner, r.target, r.effect))
            .collect()
    }

    #[test]
    fn both_strikers_use_the_initial_snapshot() {
        let (after, wave) = opening_wave([&[FIGHTER], &[SENSOR]], |_| 0);
        assert_eq!(after.map(|s| s.health), [3, 2]);
        assert_eq!(
            wave,
            [
                Reaction {
                    owner: Slot(0, 0),
                    target: Slot(0, 0),
                    effect: Strength(1)
                },
                Reaction {
                    owner: Slot(1, 0),
                    target: Slot(0, 0),
                    effect: Expose(1)
                },
            ]
        );
    }

    #[test]
    fn killer_stays_the_same_for_death_and_ally_death() {
        // Hypnotist survives, but its original opponent is gone.
        assert_eq!(
            reactions([&[CURSED, CASTER], &[HYPNOTIST, PREPPER]]),
            [
                (Slot(0, 0), Slot(1, 0), Weakness(2)),
                (Slot(0, 1), Slot(1, 0), MagicMissile(2)),
                (Slot(1, 1), Slot(1, 1), Vitality(1)),
            ]
        );
    }

    #[test]
    fn double_knockout_skips_fallen_fronts_without_redirecting_caster() {
        assert_eq!(
            reactions([&[SENSOR, APOSTATE, SYREN], &[CASTER, CASTER, PREPPER]]),
            [
                (Slot(0, 1), Slot(0, 1), Shield(1)),
                (Slot(0, 2), Slot(1, 1), Weakness(1)),
                (Slot(1, 2), Slot(1, 2), Vitality(1)),
            ]
        );
    }

    #[test]
    fn random_enemy_skips_dead_and_accepts_a_replay_choice() {
        let (_, wave) = opening_wave([&[ROT], &[CASTER, SYREN, FIGHTER, APOSTATE]], |count| {
            assert_eq!(count, 3);
            1
        });
        assert_eq!(
            wave[0],
            Reaction {
                owner: Slot(0, 0),
                target: Slot(1, 2),
                effect: Decay(1)
            }
        );
        assert!(
            opening_wave([&[ROT], &[CASTER]], |_| panic!("empty pool"))
                .1
                .is_empty()
        );
    }

    #[test]
    fn all_openings_mirror_and_only_survivors_get_after_strike() {
        for a in ROSTER {
            assert!((5..=7).contains(&(a.stats.power + a.stats.health)));
            for b in ROSTER {
                let (after, wave) = opening_wave([&[a], &[b]], |_| 0);
                let (mut reversed, mut other) = opening_wave([&[b], &[a]], |_| 0);
                reversed.reverse();
                assert_eq!(after, reversed);
                other.reverse();
                for reaction in &mut other {
                    reaction.owner.0 = 1 - reaction.owner.0;
                    reaction.target.0 = 1 - reaction.target.0;
                }
                assert_eq!(wave, other);
                for reaction in wave {
                    assert!(after[reaction.target.0].health > 0);
                    if [a, b][reaction.owner.0].trigger == AfterStrike {
                        assert!(after[reaction.owner.0].health > 0);
                    }
                }
            }
        }
    }
}
