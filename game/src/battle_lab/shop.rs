//! The shop under a real mouse: endless offers, and on Start a real fight that the battle's own player shows.
use super::film::*;
use super::kit::*;
use super::look::*;
use super::pen::*;
use super::rules::{self, ShopUnit};
use super::table::*;
use bevy_egui::egui::*;

/// From calling the fight until everyone has landed and the battle takes over.
const ARRIVE: f32 = 1.5;
/// The winners get a breath at the end.
const TAIL: f32 = 0.8;

/// A fight that has been called: it waits for `begins` on the table's clock.
struct Fight {
    film: Film,
    player: Player,
    begins: f32,
    won: bool,
}
/// Endless shopping with a real hand.
pub struct Play {
    pub table: Table,
    fight: Option<Fight>,
    level: i64,
    seed: i64,
    fights: i64,
    now: Option<f64>,
    debt: f32,
    hand: Hand,
    /// What the last frame said, for tests: every text, then what is off screen or on top of something.
    said: Vec<String>,
    bad: Vec<String>,
}
impl Play {
    pub fn new(seed: i64, level: i64, team: &[ShopUnit]) -> Self {
        let mut table = Table::new(vec![], seed * 1000);
        if !team.is_empty() {
            table.seat_team(team);
        }
        let hand = Hand { at: pos2(640., 300.), down: false };
        Self { table, fight: None, level, seed, fights: 0, now: None, debt: 0., hand, said: vec![], bad: vec![] }
    }
    /// `events` are x, y, down since the last frame.
    pub fn frame(&mut self, s: &mut Stage, now: f64, events: &[f32], keys: &str) {
        let dt = (now - self.now.unwrap_or(now)).clamp(0., 0.05) as f32;
        self.now = Some(now);
        // Only the last of several moves counts, but every press and release does, right where it happened.
        let mut hands: Vec<Hand> = vec![];
        let mut fixed = true;
        let mut down = self.hand.down;
        for e in events.chunks_exact(3) {
            let h = Hand { at: pos2(e[0], e[1]), down: e[2] > 0. };
            let turn = h.down != down;
            match hands.last_mut() {
                Some(l) if !turn && !fixed => *l = h,
                _ => hands.push(h),
            }
            fixed = turn;
            down = h.down;
        }
        if hands.is_empty() {
            hands.push(self.hand);
        }
        let click = hands.iter().fold((self.hand.down, false), |a, h| (h.down, a.1 || h.down && !a.0)).1;
        self.hand = *hands.last().unwrap();
        if self.fight.as_ref().is_some_and(|f| self.table.t >= f.begins) {
            self.fight(s, dt, click, keys);
        } else {
            self.debt += dt;
            let steps = ((self.debt / DT) as usize).max(hands.len());
            self.debt -= steps as f32 * DT;
            for i in 0..steps {
                self.table.step(hands[i * hands.len() / steps]);
                if self.table.fight.is_some() && self.fight.is_none() {
                    self.call();
                }
            }
            (self.said, self.bad) = draw_table(&self.table, s, self.level);
        }
        #[cfg(target_arch = "wasm32")]
        if labAsked() {
            self.report();
        }
    }
    /// The battle this row would fight, ready to take over from the table.
    fn call(&mut self) {
        let seed = self.seed + 101 * self.fights;
        let foes = rules::foes(self.level, seed);
        self.fights += 1;
        let team = self.table.team();
        let Some(b) = rules::battle(&team, &foes, seed) else {
            bevy::log::error!("LAB no battle");
            self.table.recall();
            return;
        };
        let won = b.events.last().is_some_and(|e| e.more.get("winner").is_some_and(|w| w == "A"));
        let mut film = Film::single(b);
        let begins = self.table.t + ARRIVE;
        let show = film.show();
        show.base = begins;
        show.phases = team.iter().enumerate().map(|(i, u)| (format!("A{}", i + 1), clock_of(&u.id))).collect();
        self.table.enter(show, &foes);
        self.fight = Some(Fight { film, player: Player::visiting(), begins, won });
    }
    fn fight(&mut self, s: &mut Stage, dt: f32, click: bool, keys: &str) {
        let f = self.fight.as_mut().unwrap();
        let end = f.film.duration();
        f.player.keys(keys, end);
        // Once it is over any click goes home.
        let over = f.player.at >= end;
        let home = over && click || f.player.at >= end + TAIL;
        self.bad = f.film.play(s, &mut f.player, Input { pointer: Some(self.hand.at), click: click && !over, dt }, None);
        cursor(&Pen::new(Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO }, s), self.hand.at, if self.hand.down { 0.84 } else { 1. });
        if home {
            self.table.t = f.begins + f.player.at;
            self.table.hand = self.hand;
            let won = f.won;
            let film = &mut self.fight.take().unwrap().film;
            let show = film.show();
            let tau = show.clock(end).0;
            self.table.leave(show, tau);
            self.level += won as i64;
            self.debt = 0.;
        }
    }
    #[cfg(target_arch = "wasm32")]
    fn report(&self) {
        let mut v = self.table.state();
        v["level"] = self.level.into();
        v["said"] = self.said.clone().into();
        v["bad"] = self.bad.clone().into();
        v["fighting"] = self.fight.is_some().into();
        if let Some(f) = &self.fight {
            v["tau"] = f.player.at.into();
            v["end"] = f.film.duration().into();
            v["paused"] = f.player.paused.into();
        }
        labState(&v.to_string());
    }
}
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
unsafe extern "C" {
    /// A test has read the state lately. Nobody else pays for it.
    fn labAsked() -> bool;
    fn labState(s: &str);
}

/// Random battles, a new one every frame, stopped at a random moment with the hand somewhere. Nothing may panic.
pub fn fuzz(s: &mut Stage, n: i64) {
    let (a, b) = (rules::foes(n % 9, n * 3 + 1), rules::foes((n / 9) % 9, n * 3 + 2));
    let Some(battle) = rules::battle(&a, &b, n) else {
        bevy::log::error!("LAB fuzz {n}: no battle");
        return;
    };
    let film = Film::single(battle);
    let end = film.duration();
    let h = |k: f32| hash(n as f32 * 0.37 + k);
    let mut p = Player::visiting();
    (p.at, p.paused) = ((end + TAIL) * h(0.), true);
    let hand = pos2(1280. * h(1.), 720. * h(2.));
    film.play(s, &mut p, Input { pointer: Some(hand), click: false, dt: 0.2 }, None);
    if !end.is_finite() || end > 400. {
        bevy::log::error!("LAB fuzz {n}: lasts {end}");
    }
}
