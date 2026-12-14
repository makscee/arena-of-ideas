mod cards;
mod combat;
pub use cards::*;
pub use combat::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shop {
    pub board: Board,
    pub gold: u32,
    pub offers: [Option<Id>; 6],
    pub infuse: bool,
}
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
impl Shop {
    fn apply(&mut self, cmd: Command) -> Option<()> {
        match cmd {
            Command::Buy { slot, at, dir } => {
                let id = (*self.offers.get(slot)?)?;
                if !id.playable() || self.board.get(at)?.is_some() {
                    return None;
                }
                self.gold = self.gold.checked_sub(id.price())?;
                self.board[at] = Some(Card::new(id, dir));
                self.offers[slot] = None;
            }
            Command::Infuse { receiver, donor } if self.infuse && receiver != donor => {
                let a = (*self.board.get(receiver)?)?;
                let b = (*self.board.get(donor)?)?;
                self.board[receiver] = Some(a.fuse(b)?);
                self.board[donor] = None;
                self.infuse = false;
            }
            Command::Sell(at) => {
                let card = (*self.board.get(at)?)?;
                if let Some(above) = at.checked_sub(4).and_then(|i| self.board[i].as_mut()) {
                    above.value = above
                        .value
                        .checked_add(card.lines().filter(|id| *id == Id::Teacher).count() as u32)?;
                }
                self.board[at] = None;
                self.gold += 1;
            }
            Command::Move(a, b) if a != b && b < 12 && self.board.get(a)?.is_some() => {
                self.board.swap(a, b)
            }
            _ => return None,
        }
        Some(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Run {
    pub seed: u64,
    pub round: u8,
    pub shop: Shop,
    pub champion: Board,
    pub battle: Option<Timeline>,
    pub record: [u8; 3],
    undo: Vec<Shop>,
}
impl Run {
    pub fn new(seed: u64) -> Self {
        // Preview opponent for the practice build. Round rivals stay hidden.
        let mut champion = [None; 12];
        for (i, id) in [(4, Id::Scout), (5, Id::Well), (6, Id::Bolt)] {
            champion[i] = Some(Card::new(id, Direction::Right));
        }
        Self {
            seed,
            round: 1,
            shop: Shop {
                gold: 6,
                board: [None; 12],
                offers: offers(seed, 1).map(Some),
                infuse: true,
            },
            champion,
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
        let mut shop = self.shop.clone();
        shop.apply(cmd)?;
        let timeline = duel([shop.board, [None; 12]], self.round);
        Some((shop, timeline))
    }
    // A successful transition is the only point at which a command may be journaled.
    pub fn accept(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Continue if self.battle.is_some() && self.round < 8 => {
                let last = self.battle.take().unwrap().end();
                self.record[match last[0].score.cmp(&last[1].score) {
                    std::cmp::Ordering::Greater => 0,
                    std::cmp::Ordering::Equal => 1,
                    std::cmp::Ordering::Less => 2,
                }] += 1;
                self.round += 1;
                self.shop.gold += 6;
                self.shop.offers = offers(self.seed, self.round).map(Some);
                self.shop.infuse = true;
            }
            _ if self.battle.is_some() => return false,
            Command::Undo => {
                let Some(shop) = self.undo.pop() else {
                    return false;
                };
                self.shop = shop;
            }
            Command::Fight => {
                self.undo.clear();
                self.battle = Some(duel([self.shop.board, [None; 12]], self.round));
            }
            _ => {
                let before = self.shop.clone();
                if self.shop.apply(cmd).is_none() {
                    return false;
                }
                self.undo.push(before);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
