use crate::duel::{Creature, Pair, strike};
use bevy::prelude::*;

pub const HOME: f32 = 2.15;
const CONTACT: f32 = 0.65;
// Keep contact visible when software WebGL skips over the exact instant.
const SEPARATE: f32 = CONTACT + 0.1;
const END: f32 = 1.25;

#[derive(Clone, Copy, PartialEq, Eq, Component)]
pub enum Action {
    Equal,
    Boost,
    Swap,
    Play,
}

#[derive(Resource)]
pub struct Duel {
    initial: Pair,
    exchange: Option<Exchange>,
    pub played: bool,
}

struct Exchange {
    result: Pair,
    elapsed: f32,
}

impl Default for Duel {
    fn default() -> Self {
        Self {
            initial: [Creature {
                power: 3,
                health: 3,
            }; 2],
            exchange: None,
            played: false,
        }
    }
}

impl Duel {
    pub fn reset_preview(&mut self) {
        self.exchange = None;
    }
    pub fn boosted(&self) -> bool {
        self.initial[0].health != self.initial[1].health
    }

    pub fn running(&self) -> bool {
        self.exchange.as_ref().is_some_and(|e| e.elapsed < END)
    }

    pub fn apply(&mut self, action: Action) {
        if self.running() {
            return;
        }
        match action {
            Action::Play => {
                self.played = true;
                self.exchange = Some(Exchange {
                    result: strike(self.initial),
                    elapsed: 0.0,
                });
                return;
            }
            Action::Equal => self.initial = Self::default().initial,
            Action::Boost if !self.boosted() => self.initial[0].health += 1,
            Action::Swap if self.boosted() => self.initial.reverse(),
            _ => return,
        }
        self.exchange = None;
    }

    pub fn advance(&mut self, dt: f32) {
        if let Some(e) = &mut self.exchange {
            e.elapsed = (e.elapsed + dt).min(END);
        }
    }

    pub fn visible(&self) -> Pair {
        match &self.exchange {
            Some(e) if e.elapsed >= CONTACT => e.result,
            _ => self.initial,
        }
    }

    pub fn title(&self) -> String {
        match &self.exchange {
            None => "The First Battle".into(),
            Some(_) if self.running() => String::new(),
            Some(e) => match e.result.map(|c| c.health) {
                [0, 0] => "Both fall".into(),
                [hp, 0] => format!("Left survives on {hp} HP"),
                [0, hp] => format!("Right survives on {hp} HP"),
                _ => "Both survive".into(),
            },
        }
    }

    /// Distance from the centre in contact radii. Art may extend beyond one radius.
    pub fn pose(&self, side: usize) -> (f32, f32) {
        let Some(e) = &self.exchange else {
            return (HOME, 1.0);
        };
        if e.elapsed < CONTACT {
            let t = e.elapsed / CONTACT;
            return (HOME - (HOME - 1.0) * t * t, 1.0);
        }
        let t = (e.elapsed - SEPARATE).max(0.0) / (END - SEPARATE);
        let size = if e.result[side].health == 0 {
            1.0 - t
        } else {
            1.0
        };
        (1.0 + (HOME - 1.0) * t, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_stats_update_at_contact_and_replay_starts_fresh() {
        let mut duel = Duel::default();
        duel.apply(Action::Play);
        duel.advance(CONTACT * 0.5);
        assert_eq!(duel.visible(), duel.initial);
        duel.apply(Action::Boost);
        assert!(!duel.boosted());
        duel.advance(CONTACT * 0.5);
        assert_eq!(duel.visible().map(|c| c.health), [0, 0]);
        duel.advance(0.08);
        for side in 0..2 {
            assert_eq!(duel.pose(side), (1.0, 1.0));
        }
        duel.advance(END);
        duel.apply(Action::Play);
        assert_eq!(duel.visible().map(|c| c.health), [3, 3]);
    }

    #[test]
    fn skipping_contact_frames_and_swapping_sides() {
        let mut duel = Duel::default();
        duel.apply(Action::Boost);
        for expected in [[1, 0], [0, 1]] {
            duel.apply(Action::Play);
            duel.advance(10.0);
            assert_eq!(duel.visible().map(|c| c.health), expected);
            duel.apply(Action::Swap);
        }
        duel.apply(Action::Equal);
        assert_eq!(duel.visible(), Duel::default().initial);
    }
}
