use super::*;
use Id::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shop {
    pub board: Board,
    pub gold: u32,
    pub offers: [Option<Offer>; 6],
    pub infuse: bool,
}

impl Shop {
    pub fn first(seed: u64) -> Self {
        Self {
            board: [None; 12],
            gold: 6,
            offers: shop_offers(seed, 1).map(Some),
            infuse: true,
        }
    }
    // Called on the persistent board after growth, never on a combat snapshot.
    pub(super) fn next(&self, seed: u64, round: u8) -> Option<Self> {
        let mut next = Self {
            board: self.board,
            gold: self.gold.checked_add(6)?,
            offers: shop_offers(seed, round).map(Some),
            infuse: true,
        };
        next.start()?;
        Some(next)
    }
    pub(super) fn start(&mut self) -> Option<()> {
        let b = &mut self.board;
        for i in 0..8 {
            if b[i].is_some_and(|c| c.has(Orchard)) && b[i + 4].is_none() {
                b[i + 4] = Some(Card::new(Seed, Direction::Right));
            }
        }
        for i in 0..12 {
            let Some(card) = b[i] else { continue };
            for id in card.lines() {
                if id == Investor {
                    self.gold = self.gold.checked_add(1)?;
                }
                let Some(j) = i.checked_sub(4) else { continue };
                let Some(above) = &mut b[j] else { continue };
                let gain = match id {
                    Parasite => {
                        let amount = above.value.min(2);
                        above.value -= amount;
                        amount
                    }
                    Alchemist => {
                        self.gold = self.gold.checked_add(3)?;
                        b[j].take()?.value
                    }
                    _ => continue,
                };
                grow(b, i, gain)?;
            }
        }
        Some(())
    }
    /// The caller commits the copy only if all triggered changes also succeeded.
    pub fn changed(&self, cmd: Command) -> Option<Self> {
        let mut s = self.clone();
        let b = &mut s.board;
        match cmd {
            Command::Buy { slot, at } => {
                let offer = s.offers.get_mut(slot)?.take()?;
                if b.get(at)?.is_some() {
                    return None;
                }
                s.gold = s.gold.checked_sub(offer.id.price())?;
                b[at] = Some(Card::new(offer.id, offer.dir));
                if offer.id == Sculptor
                    && let Some(above) = at.checked_sub(4).and_then(|i| b[i].as_mut())
                {
                    above.dir = above.dir.clockwise();
                    above.value = above.value.checked_add(1)?;
                }
            }
            Command::Infuse { receiver, donor } if s.infuse && receiver != donor => {
                let a = (*b.get(receiver)?)?;
                let d = b.get_mut(donor)?.take()?;
                b[receiver] = Some(a.fuse(d)?);
                s.infuse = false;
            }
            Command::Sell(at) => {
                let card = (*b.get(at)?)?;
                if let Some(i) = at.checked_sub(4) {
                    grow(
                        b,
                        i,
                        card.lines().filter(|id| *id == Teacher).count() as u32,
                    )?;
                }
                b[at] = None;
                s.gold = s.gold.checked_add(1)?;
            }
            Command::Move(a, z) if a != z && z < 12 && b.get(a)?.is_some() => b.swap(a, z),
            _ => return None,
        }
        Some(s)
    }
    pub fn fight_board(&self) -> Option<Board> {
        let mut b = self.board;
        for i in 0..8 {
            if let Some(card) = b[i] {
                for _ in card.lines().filter(|id| *id == Blacksmith) {
                    grow(&mut b, i + 4, 1)?;
                }
            }
        }
        Some(b)
    }
}
fn grow(b: &mut Board, i: usize, amount: u32) -> Option<()> {
    if let Some(c) = &mut b[i] {
        c.value = c.value.checked_add(amount)?;
    }
    Some(())
}
pub(super) fn after_battle(mut b: Board) -> Option<Board> {
    for card in b.iter_mut().flatten() {
        for _ in card.lines().filter(|id| *id == Seed) {
            card.value = card.value.checked_add(1)?;
        }
    }
    Some(b)
}
