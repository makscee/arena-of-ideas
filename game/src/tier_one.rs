//! Tier 1 battle definitions and simultaneous reaction waves, independent of playback.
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
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Slot(pub usize, pub usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reaction {
    pub owner: Slot,
    pub target: Slot,
    pub effect: Effect,
}

// Setups store the identity separately from editable stats. Never accept
// arbitrary ability definitions from a pasted setup.
impl serde::Serialize for Hero {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name)
    }
}

impl<'de> serde::Deserialize<'de> for Hero {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        ROSTER
            .into_iter()
            .find(|h| h.name == name)
            .ok_or_else(|| serde::de::Error::custom("unknown hero"))
    }
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub struct Status {
    pub strength: u16,
    pub weakness: u16,
    pub vitality: u16,
    pub decay: u16,
    pub shield: u16,
    pub expose: u16,
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub struct State {
    pub status: Status,
    wounds: u16,
    base_power: u16,
    base_health: u16,
}

impl State {
    pub fn stats(self) -> Creature {
        Creature {
            power: (self.base_power + self.status.strength).saturating_sub(self.status.weakness),
            health: self.max_hp().saturating_sub(self.wounds),
        }
    }

    pub fn max_hp(self) -> u16 {
        (self.base_health + self.status.vitality).saturating_sub(self.status.decay)
    }

    fn alive(self) -> bool {
        self.stats().health > 0
    }

    fn hit(&mut self, damage: u16) -> u16 {
        let absorbed = self.status.shield.min(damage);
        self.status.shield -= absorbed;
        self.wounds += damage - absorbed;
        damage - absorbed
    }
}

pub type Board = [[State; duel::CAPACITY]; 2];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wave {
    pub reactions: Vec<Reaction>,
    pub after: Board,
    pub shared_kill: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Round {
    pub front: [usize; 2],
    pub outcome: duel::Outcome,
    pub before: Board,
    pub struck: Board,
    pub waves: Vec<Wave>,
    pub stalled: bool,
}

impl Round {
    /// Actual wounds after Shield and Expose, independent of max-HP changes.
    pub fn wave_damage(&self, wave: usize, Slot(side, index): Slot) -> u16 {
        let before = if wave == 0 {
            &self.struck
        } else {
            &self.waves[wave - 1].after
        };
        self.waves[wave].after[side][index].wounds - before[side][index].wounds
    }

    pub fn after(&self) -> &Board {
        self.waves.last().map_or(&self.struck, |wave| &wave.after)
    }
}

#[derive(Clone, Copy)]
struct Fall {
    fallen: Slot,
    killer: Option<Slot>,
}

fn initial(teams: &duel::Teams, counts: [usize; 2]) -> Board {
    assert!(counts.iter().all(|n| (1..=duel::CAPACITY).contains(n)));
    std::array::from_fn(|s| {
        std::array::from_fn(|i| {
            if i >= counts[s] {
                return State::default();
            }
            let stats = teams[s][i].stats;
            State {
                base_power: stats.power,
                base_health: stats.health,
                ..State::default()
            }
        })
    })
}

fn living(board: &Board, side: usize) -> impl Iterator<Item = Slot> + '_ {
    board[side]
        .iter()
        .enumerate()
        .filter(|(_, u)| u.alive())
        .map(move |(i, _)| Slot(side, i))
}

// Only the first wave receives strike events. Later waves receive the deaths
// caused by the preceding wave, including those outside the front pair.
fn collect(
    teams: &duel::Teams,
    board: &Board,
    strike: Option<[usize; 2]>,
    falls: &[Fall],
    choose: &mut impl FnMut(usize) -> usize,
) -> Vec<Reaction> {
    let mut reactions = Vec::new();
    for (side, team) in teams.iter().enumerate() {
        let enemy = 1 - side;
        for (index, unit) in team.iter().enumerate() {
            let Some(hero) = unit.hero else { continue };
            let owner = Slot(side, index);
            let alive = board[side][index].alive();
            let mut react = |subject, caster| {
                let target = match hero.target {
                    Owner => Some(owner),
                    TriggerTarget => Some(subject),
                    Caster => caster,
                    FrontAlly => living(board, side).next(),
                    FrontEnemy => living(board, enemy).next(),
                    RandomEnemy => {
                        let count = living(board, enemy).count();
                        if count == 0 {
                            return;
                        }
                        let pick = choose(count);
                        assert!(pick < count);
                        living(board, enemy).nth(pick)
                    }
                };
                if let Some(target) = target.filter(|s| board[s.0][s.1].alive()) {
                    reactions.push(Reaction {
                        owner,
                        target,
                        effect: hero.effect,
                    });
                }
            };
            if let Some(front) = strike
                && hero.trigger == AfterStrike
                && alive
                && front[side] == index
            {
                react(Slot(enemy, front[enemy]), Some(owner));
            }
            for fall in falls {
                let applies = match hero.trigger {
                    Death => fall.fallen == owner,
                    AllyDeath => alive && fall.fallen.0 == side,
                    EnemyDeath => alive && fall.fallen.0 == enemy,
                    AfterStrike => false,
                };
                if applies {
                    react(fall.fallen, fall.killer);
                }
            }
        }
    }
    reactions
}

fn contact(board: &mut Board, front: [usize; 2]) -> ([u16; 2], Vec<Fall>) {
    let power = [0, 1].map(|s| board[s][front[s]].stats().power);
    let mut falls = Vec::new();
    let damage = [0, 1].map(|s| {
        let unit = &mut board[s][front[s]];
        let damage = unit.hit(power[1 - s] + unit.status.expose);
        if !unit.alive() {
            falls.push(Fall {
                fallen: Slot(s, front[s]),
                killer: Some(Slot(1 - s, front[1 - s])),
            });
        }
        damage
    });
    (damage, falls)
}

// Fold the wave by recipient. Damage uses old Expose and Shield. Amnesia
// removes existing charges only. Additions and wounds settle together.
fn apply(board: &mut Board, reactions: &[Reaction]) -> Vec<Fall> {
    let mut falls = Vec::new();
    for (side, team) in board.iter_mut().enumerate() {
        for (index, unit) in team.iter_mut().enumerate() {
            if !unit.alive() {
                continue;
            }
            let target = Slot(side, index);
            let mut add = Status::default();
            let mut damage = 0;
            let mut strip = 0;
            let mut sources = Vec::new();
            for reaction in reactions.iter().filter(|r| r.target == target) {
                match reaction.effect {
                    Strength(n) => add.strength += n,
                    Weakness(n) => add.weakness += n,
                    Vitality(n) => add.vitality += n,
                    Decay(n) => add.decay += n,
                    Shield(n) => add.shield += n,
                    Expose(n) => add.expose += n,
                    Amnesia(n) => strip += n,
                    MagicMissile(n) => damage += n + unit.status.expose,
                }
                if matches!(reaction.effect, MagicMissile(_) | Decay(_) | Amnesia(_)) {
                    sources.push(reaction.owner);
                }
            }
            unit.hit(damage);
            let old = unit.status;
            unit.status = Status {
                strength: old.strength.saturating_sub(strip) + add.strength,
                weakness: old.weakness.saturating_sub(strip) + add.weakness,
                vitality: old.vitality.saturating_sub(strip) + add.vitality,
                decay: old.decay.saturating_sub(strip) + add.decay,
                shield: old.shield.saturating_sub(strip) + add.shield,
                expose: old.expose.saturating_sub(strip) + add.expose,
            };
            if !unit.alive() {
                // No positional tie-breaker for shared kills.
                let killer = sources
                    .first()
                    .copied()
                    .filter(|s| sources.iter().all(|x| x == s));
                falls.push(Fall {
                    fallen: target,
                    killer,
                });
            }
        }
    }
    falls
}

/// Keep the standalone opening probe on the exact same path as full battles.
pub fn opening_wave(
    teams: [&[Hero]; 2],
    mut choose: impl FnMut(usize) -> usize,
) -> (Pair, Vec<Reaction>) {
    let mut setup = duel::opening();
    for (row, heroes) in setup.iter_mut().zip(teams) {
        for (unit, &hero) in row.iter_mut().zip(heroes) {
            unit.hero = Some(hero);
            unit.stats = hero.stats;
        }
    }
    let mut board = initial(&setup, teams.map(|team| team.len()));
    let (_, falls) = contact(&mut board, [0, 0]);
    (
        board.map(|row| row[0].stats()),
        collect(&setup, &board, Some([0, 0]), &falls, &mut choose),
    )
}

/// Produce an immutable playback record. Only active slots have HP. Each
/// additional wave requires a new death, so chains end without a wave cap.
pub fn simulate(teams: &duel::Teams, counts: [usize; 2], mut seed: u32) -> Vec<Round> {
    let mut choose = |count: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(seed) * count as u64) >> 32) as usize
    };
    let mut board = initial(teams, counts);
    let mut rounds = Vec::new();
    while let [Some(left), Some(right)] = [0, 1].map(|s| living(&board, s).next()) {
        let front = [left.1, right.1];
        let pair = |b: &Board| [0, 1].map(|s| b[s][front[s]].stats());
        let before = board;
        let (damage, mut falls) = contact(&mut board, front);
        let struck = board;
        let mut waves = Vec::new();
        let mut strike = Some(front);
        loop {
            let reactions = collect(teams, &board, strike.take(), &falls, &mut choose);
            if reactions.is_empty() {
                break;
            }
            falls = apply(&mut board, &reactions);
            waves.push(Wave {
                reactions,
                after: board,
                shared_kill: falls.iter().any(|f| f.killer.is_none()),
            });
            if falls.is_empty() {
                break;
            }
        }
        let after = pair(&board);
        let fell = after.map(|u| u.health == 0);
        let stepped_up = [0, 1].map(|s| fell[s] && living(&board, s).next().is_some());
        let outcome = duel::Outcome {
            before: pair(&before),
            after,
            damage,
            fell,
            stepped_up,
        };
        // Sandbox guard only. Don't award a victory or introduce fatigue.
        let ongoing = [0, 1].into_iter().all(|s| !fell[s] || stepped_up[s]);
        let stalled = ongoing && (board == before || rounds.len() >= 255);
        rounds.push(Round {
            front,
            outcome,
            before,
            struck,
            waves,
            stalled,
        });
        if stalled {
            break;
        }
    }
    rounds
}

impl Effect {
    pub fn parts(self) -> (&'static str, u16) {
        match self {
            Strength(n) => ("Strength", n),
            Weakness(n) => ("Weakness", n),
            Vitality(n) => ("Vitality", n),
            Decay(n) => ("Decay", n),
            Shield(n) => ("Shield", n),
            Expose(n) => ("Expose", n),
            MagicMissile(n) => ("Magic Missile", n),
            Amnesia(n) => ("Amnesia", n),
        }
    }
}

impl std::fmt::Display for Effect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (name, value) = self.parts();
        write!(f, "{name} {value}")
    }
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
    fn lineup(rows: [&[Hero]; 2]) -> duel::Teams {
        let mut teams = duel::opening();
        for (row, heroes) in teams.iter_mut().zip(rows) {
            for (unit, &hero) in row.iter_mut().zip(heroes) {
                unit.hero = Some(hero);
                unit.stats = hero.stats;
            }
        }
        teams
    }

    #[test]
    fn missile_death_creates_a_new_wave_before_any_promotion() {
        let teams = lineup([&[CURSED, CASTER, PREPPER], &[HYPNOTIST, CASTER, PREPPER]]);
        let rounds = simulate(&teams, [3, 3], 0);
        let first = &rounds[0];
        assert_eq!(first.struck[1][0].stats().health, 2);
        assert_eq!(first.waves.len(), 3);
        assert_eq!(first.waves[0].after[1][0].stats().health, 0);
        assert_eq!(first.waves[1].after[0][1].stats().health, 0);
        assert_eq!(first.after()[1][2].stats().health, 4);
        assert_eq!(first.after()[0][2].stats().health, 3);
        assert_eq!(rounds[1].front, [2, 1]);
        assert_eq!(rounds[1].before, *first.after());
    }

    #[test]
    fn old_charges_and_simultaneous_changes_are_order_independent() {
        let mut board = initial(&duel::opening(), [1, 1]);
        board[0][0].status = Status {
            strength: 2,
            weakness: 1,
            shield: 1,
            expose: 1,
            ..Status::default()
        };
        board[0][0].wounds = 2;
        let mut other = board;
        let mut wave = [
            Amnesia(1),
            MagicMissile(2),
            Shield(2),
            Vitality(2),
            Strength(1),
        ]
        .map(|effect| Reaction {
            owner: Slot(1, 0),
            target: Slot(0, 0),
            effect,
        });
        assert!(apply(&mut board, &wave).is_empty());
        wave.reverse();
        assert!(apply(&mut other, &wave).is_empty());
        assert_eq!(board, other);
        assert_eq!(
            board[0][0].stats(),
            Creature {
                power: 5,
                health: 1
            }
        );
        assert_eq!(board[0][0].status.shield, 2);
        assert_eq!(board[0][0].status.expose, 0);
        wave[0].effect = Decay(1);
        assert_eq!(apply(&mut board, &wave[..1]).len(), 1);
        assert_eq!(board[0][0].status.shield, 2);
    }

    #[test]
    fn rot_can_kill_a_reserve_and_replay_the_same_pick() {
        let teams = lineup([&[ROT], &[FIGHTER, CASTER, APOSTATE]]);
        let rounds = simulate(&teams, [1, 3], 512);
        assert_eq!(rounds, simulate(&teams, [1, 3], 512));
        assert_ne!(rounds, simulate(&teams, [1, 3], 0));
        assert_eq!(rounds[0].waves[0].after[1][1].stats().health, 0);
        assert_eq!(rounds[0].waves[1].after[1][0].status.shield, 1);
        assert_eq!(rounds[1].outcome.damage, [3, 0]);
        assert_eq!(rounds[1].after()[1][1].stats().health, 0);
    }

    #[test]
    fn shared_kill_never_picks_a_caster_by_lineup_order() {
        let teams = lineup([&[CURSED, CASTER, CASTER], &[HYPNOTIST, CASTER]]);
        let rounds = simulate(&teams, [3, 2], 0);
        assert!(rounds[0].waves[0].shared_kill);
        assert_eq!(rounds[0].waves.len(), 1);
        assert_eq!(rounds[1].front, [1, 1]);
    }

    #[test]
    fn zero_power_standoff_stops_without_a_winner() {
        let mut teams = lineup([&[CASTER, SYREN], &[CASTER, SYREN]]);
        for row in &mut teams {
            row[1].stats.power = 1;
        }
        let rounds = simulate(&teams, [2, 2], 0);
        assert_eq!(rounds.len(), 2);
        assert!(rounds[1].stalled);
        assert_eq!(rounds[1].outcome.fell, [false, false]);
    }

    #[test]
    fn all_two_by_two_battles_are_continuous_and_terminate() {
        for a in ROSTER {
            for b in ROSTER {
                for c in ROSTER {
                    for d in ROSTER {
                        let teams = lineup([&[a, b], &[c, d]]);
                        let rounds = simulate(&teams, [2, 2], 0);
                        for pair in rounds.windows(2) {
                            assert_eq!(pair[0].after(), &pair[1].before);
                        }
                        let last = rounds.last().unwrap();
                        assert!(
                            last.stalled
                                || (0..2).any(|s| living(last.after(), s).next().is_none())
                        );
                    }
                }
            }
        }
    }
}
