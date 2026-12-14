mod cards;
mod combat;
mod pilots;
mod rivals;
mod shop;
pub use cards::*;
pub use combat::*;
pub use pilots::*;
pub use rivals::*;
use serde::{Deserialize, Serialize};
pub use shop::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Buy {
        slot: usize,
        at: usize,
        dir: Direction,
    },
    Infuse {
        receiver: usize,
        donor: usize,
    },
    Sell(usize),
    Move(usize, usize),
    Undo,
    Fight,
    Continue,
}

#[derive(Clone, Debug, Serialize)]
pub struct Run {
    pub seed: u64,
    pub round: u8,
    pub shop: Shop,
    pub champion: Board,
    pub battle: Option<Timeline>,
    /// Wins, draws and losses, including the sealed fight. Review never settles twice.
    pub record: [u8; 3],
    undo: Vec<Shop>,
}

impl Run {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            round: 1,
            shop: Shop::first(seed),
            champion: opponent(seed, 8),
            battle: None,
            record: [0; 3],
            undo: vec![],
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn preview(&self, cmd: Command) -> Option<(Shop, Timeline)> {
        if self.battle.is_some() {
            return None;
        }
        let shop = self.shop.changed(cmd)?;
        let timeline = try_duel([shop.fight_board()?, [None; 12]], self.round)?;
        Some((shop, timeline))
    }
    /// Only the last fight decides the crown. A tie is a draw.
    pub fn crown(&self) -> Option<std::cmp::Ordering> {
        if self.round != 8 {
            return None;
        }
        let [a, b] = self.battle.as_ref()?.end();
        Some(a.score.cmp(&b.score))
    }
    pub fn accept(&mut self, cmd: Command) -> bool {
        self.transition(cmd).is_some()
    }
    fn transition(&mut self, cmd: Command) -> Option<()> {
        match cmd {
            Command::Continue if self.battle.is_some() && self.round < 8 => {
                self.shop = self.shop.next(self.seed, self.round + 1)?;
                self.battle = None;
                self.round += 1;
            }
            _ if self.battle.is_some() => return None,
            Command::Undo => self.shop = self.undo.pop()?,
            Command::Fight => {
                let rival = if self.round == 8 {
                    self.champion
                } else {
                    opponent(self.seed, self.round)
                };
                let board = self.shop.fight_board()?;
                let timeline = try_duel([board, rival], self.round)?;
                let [a, b] = timeline.end();
                let result = match a.score.cmp(&b.score) {
                    std::cmp::Ordering::Greater => 0,
                    std::cmp::Ordering::Equal => 1,
                    std::cmp::Ordering::Less => 2,
                };
                let after = after_battle(board)?;
                self.record[result] = self.record[result].checked_add(1)?;
                self.shop.board = after;
                self.battle = Some(timeline);
                self.undo.clear();
            }
            _ => {
                let next = self.shop.changed(cmd)?;
                self.undo.push(std::mem::replace(&mut self.shop, next));
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod parity;
