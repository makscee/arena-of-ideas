//! Optional experiments. Cover may change the recipient of an ordinary
//! damage packet exactly once. Defer converts the unshielded part of the next
//! ordinary slam into a one-off debt. Neither can intercept plague, an
//! existing debt, or fatigue. No rules on the default field use these verbs.
use super::*;

#[derive(Default)]
pub(super) struct Protection {
    cover: Vec<(Id, Id)>,
    delay: Vec<(Id, u32)>,
    bills: Vec<(Id, u32, u32)>,
}

impl Protection {
    pub(super) fn remove(&mut self, id: Id) {
        self.cover.retain(|&(a, b)| a != id && b != id);
        self.delay.retain(|&(a, _)| a != id);
        self.bills.retain(|&(a, ..)| a != id);
    }
    pub(super) fn clear(&mut self) {
        self.cover.clear();
        self.delay.clear();
    }
    pub(super) fn cover(&mut self, from: Id, to: Id) {
        self.cover.retain(|&(a, _)| a != from);
        self.cover.push((from, to));
    }
    pub(super) fn delay(&mut self, id: Id, amount: u32) {
        if let Some((_, n)) = self.delay.iter_mut().find(|x| x.0 == id) {
            *n = add(*n, amount);
        } else {
            self.delay.push((id, amount));
        }
    }
    pub(super) fn redirect<const FULL: bool>(
        &mut self,
        packets: &mut [Pending],
        once: bool,
        log: &mut Vec<(usize, Id)>,
    ) {
        for (i, p) in packets.iter_mut().enumerate() {
            if let Some(j) = self.cover.iter().position(|&(a, _)| a == p.target) {
                if FULL {
                    log.push((i, p.target));
                }
                // Do not chase a second cover on the new target.
                p.target = self.cover[j].1;
                if once {
                    self.cover.swap_remove(j);
                }
            }
        }
    }
    pub(super) fn postpone(&mut self, id: Id, turn: u32, lost: u32) -> u32 {
        let amount = self
            .delay
            .iter()
            .find(|x| x.0 == id)
            .map_or(0, |x| x.1.min(lost));
        if amount > 0 {
            self.bills.push((id, turn + 1, amount));
        }
        amount
    }
    pub(super) fn collect(&mut self, pending: &mut Vec<Pending>, turn: u32) {
        self.bills.retain(|&(target, due, amount)| {
            if turn < due {
                return true;
            }
            pending.push(Pending {
                src: None,
                target,
                node: Kind(DamageKind::Debt),
                n: Number::one(amount),
            });
            false
        });
    }
}
