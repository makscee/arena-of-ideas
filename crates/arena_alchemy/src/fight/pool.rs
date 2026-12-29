//! First-pool resources. State stores effective stats for the log and the
//! simulator alike. Adding or removing HP modifiers moves hp and max together
//! so that wounds (max - hp) stay unchanged. Only healing removes wounds.
use super::*;

impl State {
    pub(super) fn bonus_room(&self) -> u32 {
        // Even after a full Cleanse the original bonuses must fit.
        CAP - self.max - self.siphoned
    }

    fn add_hp_bonus(&mut self, n: u32) {
        self.max += n;
        self.hp += n as i32;
    }

    fn remove_hp_bonus(&mut self, n: u32) {
        self.max -= n;
        self.hp -= n as i32;
    }

    pub(super) fn vitality(&mut self, n: u32) -> (u32, u32) {
        let heal = n.min((self.max as i32 - self.hp) as u32);
        let over = (n - heal).min(self.bonus_room());
        self.hp += heal as i32;
        self.add_hp_bonus(over);
        (heal, over)
    }

    /// Return the amount removed independently from each debuff.
    pub(super) fn cleanse(&mut self, n: u32) -> [u32; 4] {
        let remove = |v: &mut u32| {
            let amount = n.min(*v);
            *v -= amount;
            amount
        };
        let restored = remove(&mut self.siphoned);
        self.add_hp_bonus(restored);
        [
            remove(&mut self.plague),
            remove(&mut self.bomb),
            remove(&mut self.expose),
            restored,
        ]
    }
}

impl Actor<'_> {
    fn available_hp(&self) -> u32 {
        (self.s.hp.max(0) as u32).saturating_sub(self.innate.1)
    }

    pub(super) fn siphon(&mut self) -> u32 {
        let n = self.available_hp();
        self.s.remove_hp_bonus(n);
        self.s.siphoned += n;
        n
    }
}

impl<const FULL: bool, const OLD: bool> Battle<'_, FULL, OLD> {
    /// Rob transfers up to n from *each* available bonus simultaneously.
    /// Robbing oneself changes nothing and produces no gain events.
    pub(super) fn rob(&mut self, from: Id, to: Id, n: u32) -> [u32; 3] {
        if from == to {
            return [0; 3];
        }
        let donor = &self.all[from];
        let me = &self.all[to].s;
        let sh = n.min(donor.s.sh).min(CAP - me.sh);
        let p = n
            .min(donor.s.p.saturating_sub(donor.innate.0))
            .min(CAP - me.p);
        let hp = n.min(donor.available_hp()).min(me.bonus_room());
        let donor = &mut self.all[from].s;
        donor.sh -= sh;
        donor.p -= p;
        donor.remove_hp_bonus(hp);
        let me = &mut self.all[to].s;
        me.sh += sh;
        me.p += p;
        me.add_hp_bonus(hp);
        [sh, p, hp]
    }
}
