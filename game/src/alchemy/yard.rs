//! What stands around the table and has a weight of its own: coins, hearts, the tower, and how a run ends.
use super::content::rules as data;
use super::kit::Outcome;
use super::pen::*;
use super::score::*;
use super::sound::scale;
use super::table::*;
use bevy_egui::egui::*;

/// No more coins than this lie on the table. The number says the rest.
pub const SHOWN: usize = 30;
/// One line of coins is what a hero costs. After so many lines the next column begins.
const LINES: usize = 5;
const COLUMN: f32 = 62.;
/// After a fight: the heart breaks, or the light climbs one floor, from the end of the fight.
pub const BREAK: f32 = 0.5;
pub const HOP: f32 = 0.42;
/// How long either takes.
const LOST: f32 = 1.3;
const WON: f32 = 0.95;

#[derive(Clone)]
pub struct Coin {
    pub at: Spring,
    /// It is not there before that.
    pub born: f32,
    /// Paid: for which unit, or for new offers if there is none, and when it leaves.
    pub spent: Option<(String, f32)>,
    pub gone: bool,
}
/// The biggest hit of a run and who dealt it.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Best {
    pub hit: i64,
    pub unit: String,
}
/// Something to be heard, where it happens.
#[derive(Clone, Copy)]
pub struct Cry {
    pub kind: &'static str,
    pub gain: f32,
    /// In semitones.
    pub pitch: f32,
    pub x: f32,
}

/// Places of the coins: in lines of what one hero costs, so that the lines say how many can be bought.
/// Coins that are not enough for one more come first and lie in the last line.
pub fn coin_at(b: &Board, i: usize, n: usize) -> Pos2 {
    let per = data().cost as usize;
    let odd = n % per;
    let (line, x) = if i < odd { (n / per, i) } else { ((i - odd) / per, (i - odd) % per) };
    let columns = n.div_ceil(per).div_ceil(LINES).max(1);
    let left = (columns as f32 - 1.) * -0.5 * COLUMN - (per as f32 - 1.) * 0.5 * 13.;
    b.coins() + vec2(left + (line / LINES) as f32 * COLUMN + x as f32 * 13., (line % LINES) as f32 * 24.)
}
/// Half of how wide the coins lie.
pub fn pile(n: usize) -> f32 {
    n.div_ceil(data().cost as usize).div_ceil(LINES).max(1) as f32 * COLUMN * 0.5
}
/// Which coins go for a price: loose ones first, then whole lines from the last.
pub fn going(n: usize, price: usize) -> Vec<usize> {
    let per = data().cost as usize;
    let (odd, few) = (n % per, price % per);
    let loose = if few <= odd { few } else { 0 };
    let whole = price.min(n) - loose.min(price.min(n));
    (n - whole..n).chain(odd - loose..odd).collect()
}
/// When the last act of a finished run begins, and what follows.
#[derive(Clone, Copy)]
pub struct Finale {
    /// Every constellation of the winners lights up in turn.
    pub lit: f32,
    /// The tower grows under them.
    pub ride: f32,
    /// They are on top, or the team that lost has landed.
    pub top: f32,
}
pub const EACH: f32 = 0.24;
const RIDE: f32 = 2.3;

impl Table {
    pub fn say(&mut self, kind: &'static str, gain: f32, pitch: f32, x: f32) {
        self.cries.push(Cry { kind, gain, pitch, x });
    }
    /// How long the end of a fight has the stage before the shop comes back.
    pub fn pause(won: bool) -> f32 {
        if won { WON } else { LOST }
    }
    /// The run has ended and its last fight has been seen.
    pub fn over(&self) -> bool {
        self.run.over && self.fight.is_none()
    }
    /// Seconds since the end of the last fight, and how it went, while it still matters.
    pub fn moment(&self) -> Option<(f32, Outcome)> {
        let (outcome, at) = self.result.filter(|_| self.fight.is_none())?;
        let won = outcome == Outcome::Win;
        (self.t - at < Self::pause(won) && !(won && self.run.over)).then_some((self.t - at, outcome))
    }
    pub fn finale(&self) -> Option<Finale> {
        let (outcome, at) = self.result.filter(|_| self.over())?;
        Some(if outcome == Outcome::Win {
            let lit = at + 0.5;
            let ride = lit + EACH * self.run.team.len() as f32 + 0.35;
            Finale { lit, ride, top: ride + RIDE }
        } else {
            Finale { lit: at + LOST, ride: at + LOST, top: at + LOST + 0.75 }
        })
    }
    /// How many floors of the tower are under the winners by now.
    pub fn height(&self) -> f32 {
        let Some(f) = self.finale().filter(|_| self.run.won) else { return 0. };
        self.path.len() as f32 * smooth(ramp(self.t, f.ride, RIDE))
    }
    /// As many coins as the run says. Paid ones fly to what they were paid for, new ones come from where they were earned.
    pub fn count(&mut self) {
        let t = self.t;
        if self.over() {
            self.coins.clear();
            return;
        }
        let want = (self.face.gold as usize).min(SHOWN);
        let to = self.pay.take().unwrap_or_default();
        let from = self.earn.take();
        let own: Vec<usize> = (0..self.coins.len()).filter(|i| self.coins[*i].spent.is_none()).collect();
        for (k, i) in going(own.len(), own.len().saturating_sub(want)).into_iter().enumerate() {
            self.coins[own[i]].spent = Some((to.clone(), t + 0.05 * k as f32));
        }
        for k in 0..want.saturating_sub(own.len()) {
            let goal = coin_at(&self.b, own.len() + k, want);
            let at = match from {
                Some(p) => Spring { x: p, v: vec2(hash(k as f32 + t) * 260. - 130., -420.) },
                None => Spring { x: goal - vec2(0., 150.), v: vec2(0., 250.) },
            };
            let wait = if from.is_some() { 0. } else { self.hold.max(t) - t + 0.12 };
            self.coins.push(Coin { at, born: t + wait + 0.05 * k as f32, spent: None, gone: false });
        }
    }
    pub fn purse(&mut self) {
        let t = self.t;
        let b = self.b;
        let n = self.coins.iter().filter(|c| c.spent.is_none()).count();
        let mut coins = std::mem::take(&mut self.coins);
        let mut i = 0;
        for c in &mut coins {
            match &c.spent {
                None => {
                    let to = coin_at(&b, i, n);
                    i += 1;
                    if t >= c.born {
                        let was = (c.at.x - to).length();
                        c.at.pull(to, 4.6, 0.62);
                        if was >= 5. && (c.at.x - to).length() < 5. && t - c.born < 0.6 {
                            self.say("coin", 0.35, i as f32, to.x);
                        }
                    }
                }
                Some((to, when)) if t >= *when => {
                    let unit = self.unit(to).map(|u| u.at.x);
                    let goal = unit.unwrap_or(b.roll());
                    // It is thrown up a little and then falls into it.
                    let age = t - when;
                    if age < DT * 1.5 {
                        c.at.v = vec2(0., -300.);
                    }
                    let d = goal - c.at.x;
                    c.at.v += (d.normalized() * mix(2400., 16000., ramp(age, 0., 0.4)) - c.at.v * 7.) * DT;
                    c.at.x += c.at.v * DT;
                    if d.length() < 24. || age > 0.7 {
                        c.gone = true;
                        if let Some(u) = self.unit_mut(to) {
                            u.squash.v += 1.6;
                            u.p.hit = u.p.hit.max(t - 0.35);
                        }
                        self.say("coin", 0.6, 5., goal.x);
                    }
                }
                _ => {}
            }
        }
        coins.retain(|c| !c.gone);
        self.coins = coins;
    }
    /// The beats of the end of a fight and of a run.
    pub fn beats(&mut self) {
        let Some((outcome, at)) = self.result.filter(|_| self.fight.is_none()) else { return };
        let won = outcome == Outcome::Win;
        let (t, was) = (self.t, self.t - DT);
        let now = |x: f32| was < x && t >= x;
        let mid = W * 0.5;
        if outcome == Outcome::Loss && now(at + BREAK) {
            self.wave(pos2(mid, 300.), 7.);
            self.say("heart", 1., 0., mid);
            self.say("crack", 1., 0., mid);
        }
        if !self.run.over {
            if now(at + if won { HOP } else { LOST - 0.1 }) {
                self.say(if won { "floor" } else { "step" }, 1., if won { scale(self.face.floor) } else { 0. }, if won { mid } else { 40. });
                if won {
                    self.wave(pos2(mid, 300.), 3.);
                }
            }
            return;
        }
        let Some(f) = self.finale() else { return };
        if won {
            let ids: Vec<String> = self.row().iter().map(|u| u.id.clone()).collect();
            for (i, id) in ids.iter().enumerate() {
                if now(f.lit + EACH * i as f32) {
                    let u = self.unit_mut(id).unwrap();
                    u.squash.v -= 5.;
                    for x in &mut u.tiles {
                        x.heat = 1.;
                        x.at.v.y -= 130.;
                    }
                    let x = u.at.x.x;
                    self.wave(pos2(x, self.b.g.rest_y), 2.5);
                    self.say("light", 1., scale(i + 2), x);
                }
            }
            let (a, h) = (self.risen, self.height());
            if h.floor() > a.floor() {
                self.say("floor", 0.9, scale(h.floor() as usize), mid);
                self.thump(mid, 90.);
            }
            self.risen = h;
            if now(f.top) {
                for u in &mut self.units {
                    u.squash.v += 9.;
                }
                self.wave(pos2(mid, self.b.g.unit_y), 14.);
                self.thump(mid, 500.);
                self.say("won", 1., 0., mid);
            }
        } else if outcome == Outcome::Loss && now(at + BREAK + 0.3) {
            self.say("lost", 1., 0., mid);
        }
    }
    /// A click while the end of a fight still has the stage: straight on.
    pub fn onward(&mut self) {
        let t = self.t;
        if let Some(f) = self.finale() {
            if t < f.top - 0.05 {
                let by = f.top - 0.05 - t;
                self.back_date(by);
            }
        } else if t < self.hold {
            let by = self.hold - t;
            self.back_date(by);
        }
    }
    fn back_date(&mut self, by: f32) {
        if let Some(r) = &mut self.result {
            r.1 -= by;
        }
        self.hold -= by;
        for u in &mut self.units {
            u.born = u.born.min(self.t + 0.03 * on(u.born > self.t));
        }
        for c in &mut self.coins {
            c.born -= by;
        }
    }
    /// How many fights a run may lose.
    pub fn lives(&self) -> u32 {
        data().lives
    }
}
fn on(b: bool) -> f32 {
    b as i32 as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_coins_is_a_hero() {
        let b = Board { g: Geo::shop(1.), shelf: None };
        for n in 0..=SHOWN {
            let all: Vec<Pos2> = (0..n).map(|i| coin_at(&b, i, n)).collect();
            let lines: std::collections::BTreeSet<(i32, i32)> = all.iter().map(|p| (((p.x - b.coins().x) / COLUMN * 2.).round() as i32, p.y as i32)).collect();
            assert_eq!(lines.len(), n.div_ceil(3), "{n}");
            assert!(all.iter().all(|p| p.y < 716.));
            for price in 1..=n.min(3) {
                let mut go = going(n, price);
                go.sort();
                go.dedup();
                assert!(go.len() == price && go.iter().all(|i| *i < n), "{price} of {n}: {go:?}");
                // A hero is a whole line.
                if price == 3 {
                    assert!(go.iter().all(|i| all[*i].y == all[go[0]].y));
                }
            }
        }
    }
}
