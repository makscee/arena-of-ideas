//! The shop, twice from the same parts. A film: a scripted hand plays the live table once, up front, and every
//! frame is a snapshot of that play. Or a game: a real mouse, endless offers, and a real battle on Start.
use super::film::*;
use super::hand::Script;
use super::kit::*;
use super::look::*;
use super::pen::*;
use super::rules::{self, ShopUnit};
use super::score::*;
use super::table::*;
use bevy_egui::egui::*;

/// Snapshots per second.
const RATE: usize = 60;
/// From calling the fight until everyone has landed and the battle takes over.
const ARRIVE: f32 = 1.5;
/// The winners get a breath at the end.
const TAIL: f32 = 0.8;

/// The battle this row would fight, ready to take over from the table at `base`.
fn stage(tb: &mut Table, foes: &[ShopUnit], seed: i64) -> Option<Show> {
    let team = tb.team();
    let b = rules::battle(&team, foes, seed)?;
    let mut show = Show::new(LIVE, b);
    show.marks = true;
    show.base = tb.t + ARRIVE;
    show.phases = team.iter().enumerate().map(|(i, u)| (format!("A{}", i + 1), clock_of(&u.id))).collect();
    tb.enter(&show, foes);
    Some(show)
}

pub struct Film {
    frames: Vec<Table>,
    fight: Show,
    start: f32,
}
impl Film {
    pub fn new() -> Self {
        let story = rules::story();
        let mut deck = story.deals;
        // One more quick look at what is on offer.
        deck.insert(2, rules::deal(5));
        let mut table = Table::new(deck, 7000);
        let mut script = Script::film();
        let mut frames = vec![table.clone()];
        let per = (1. / DT).round() as usize / RATE;
        let mut fight = None;
        let mut i = 0usize;
        while table.fight.is_none_or(|f| table.t < f + ARRIVE) && i < 150 * RATE * per {
            i += 1;
            let hand = script.at(i as f32 * DT, &table);
            table.step(hand);
            // Steps add up, the clock does not drift.
            table.t = i as f32 * DT;
            if table.fight.is_some() && fight.is_none() {
                fight = stage(&mut table, &story.foes, story.seed);
            }
            if i % per == 0 {
                frames.push(table.clone());
            }
            if script.done() && table.fight.is_none() && table.t > script.end + 3. {
                bevy::log::error!("LAB the script never reached the fight");
                break;
            }
        }
        let start = (frames.len() - 1) as f32 / RATE as f32;
        let mut fight = fight.unwrap_or_else(|| {
            let team = table.team();
            Show::new(LIVE, rules::battle(if team.is_empty() { &story.foes } else { &team }, &story.foes, story.seed).expect("battle"))
        });
        fight.base = start;
        Self { frames, fight, start }
    }
    pub fn log(&self) {
        let last = self.frames.last().unwrap();
        let steps: Vec<_> = last.log.iter().map(|(s, t)| format!("{s} {t:.1}")).collect();
        let slams: Vec<_> = self.fight.slams.iter().map(|s| format!("{}@{:.1}", s.top, self.start + s.impact)).collect();
        let team: Vec<_> = last.team().iter().map(|u| format!("{} {}/{} {}: {}", u.looks.join("+"), u.p, u.hp, u.trigger, u.nodes.iter().map(|n| format!("{}>{}", n.ability, n.who)).collect::<Vec<_>>().join(" "))).collect();
        bevy::log::info!("LAB steps {} | team {} | slams {} | fight from {:.2} | film {:.2}", steps.join(", "), team.join(" | "), slams.join(" "), self.start, self.duration());
    }
    pub fn duration(&self) -> f32 {
        self.start + self.fight.length() + TAIL
    }
    pub fn draw(&self, s: &mut Stage, t: f32) {
        if t >= self.start {
            draw_fight(&self.fight, s, t - self.start);
        } else {
            let i = ((t * RATE as f32).round() as usize).min(self.frames.len() - 1);
            draw_table(&self.frames[i], s, 0);
        }
        let veil = 1. - smooth(ramp(t, 0., 0.5));
        let end = smooth(ramp(t, self.duration() - 0.45, 0.4));
        veiled(s, veil.max(end));
    }
}
fn veiled(s: &mut Stage, veil: f32) {
    if veil > 0. {
        for b in s.bodies_mut() {
            b.alpha *= 1. - veil;
        }
        s.paint.rect_filled(Rect::from_min_size(Pos2::ZERO, s.size), 0., Color32::from_black_alpha((255. * veil) as u8));
    }
}

/// Random battles, a new one every frame, drawn at a random moment. Nothing may panic.
pub fn fuzz(s: &mut Stage, n: i64) {
    let (a, b) = (rules::foes(n % 9, n * 3 + 1), rules::foes((n / 9) % 9, n * 3 + 2));
    let Some(battle) = rules::battle(&a, &b, n) else {
        bevy::log::error!("LAB fuzz {n}: no battle");
        return;
    };
    let mut show = Show::new(LIVE, battle);
    show.marks = true;
    draw_fight(&show, s, (show.length() + TAIL) * hash(n as f32 * 0.37));
    if !show.length().is_finite() || show.length() > 400. {
        bevy::log::error!("LAB fuzz {n}: lasts {}", show.length());
    }
}

/// Endless shopping with a real hand.
pub struct Play {
    pub table: Table,
    show: Option<Show>,
    /// How far into the fight.
    tau: f32,
    won: bool,
    level: i64,
    seed: i64,
    fights: i64,
    now: Option<f64>,
    debt: f32,
    hand: Hand,
    frames: u64,
}
impl Play {
    pub fn new(seed: i64, level: i64, team: &[ShopUnit]) -> Self {
        let mut table = Table::new(vec![], seed * 1000);
        if !team.is_empty() {
            table.seat_team(team);
        }
        let hand = Hand { at: pos2(640., 300.), down: false };
        Self { table, show: None, tau: 0., won: false, level, seed, fights: 0, now: None, debt: 0., hand, frames: 0 }
    }
    /// `events` are x, y, down since the last frame.
    pub fn frame(&mut self, s: &mut Stage, now: f64, events: &[f32]) {
        let dt = (now - self.now.unwrap_or(now)).clamp(0., 0.05) as f32;
        self.now = Some(now);
        self.frames += 1;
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
        if self.show.is_some() && self.table.t >= self.show.as_ref().unwrap().base {
            self.fight(s, dt, click);
        } else {
            if let (Some(show), Some(f)) = (&self.show, self.table.fight) {
                // Not the second half of a double click.
                if click && self.table.t > f + 0.3 {
                    self.tau = show.length() - 0.01;
                    self.table.t = show.base;
                }
            }
            self.debt += dt;
            let steps = ((self.debt / DT) as usize).max(hands.len());
            self.debt -= steps as f32 * DT;
            for i in 0..steps {
                self.table.step(hands[i * hands.len() / steps]);
                if self.table.fight.is_some() && self.show.is_none() {
                    self.call();
                }
            }
            draw_table(&self.table, s, self.level);
        }
        if self.frames % 4 == 0 {
            self.report();
        }
    }
    fn call(&mut self) {
        let seed = self.seed + 101 * self.fights;
        let foes = rules::foes(self.level, seed);
        self.fights += 1;
        self.tau = 0.;
        self.show = stage(&mut self.table, &foes, seed);
        match &self.show {
            Some(s) => self.won = s.b.events.last().is_some_and(|e| e.more.get("winner").is_some_and(|w| w == "A")),
            None => {
                bevy::log::error!("LAB no battle");
                self.table.recall();
            }
        }
    }
    fn fight(&mut self, s: &mut Stage, dt: f32, click: bool) {
        let show = self.show.as_ref().unwrap();
        let end = show.length();
        self.tau += dt;
        if click {
            // First to how it ends, then home.
            self.tau = if self.tau < end { end } else { end + TAIL };
        }
        draw_fight(show, s, self.tau.min(end + TAIL));
        cursor(&Pen { cam: Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO }, s, seen: Default::default(), solid: Default::default(), flying: Default::default() }, self.hand.at, if self.hand.down { 0.84 } else { 1. });
        if self.tau >= end + TAIL {
            self.table.t = show.base + self.tau;
            self.table.hand = self.hand;
            self.table.leave(show, end);
            self.level += self.won as i64;
            self.show = None;
            self.debt = 0.;
        }
    }
    fn report(&self) {
        #[cfg(target_arch = "wasm32")]
        {
            let mut v = self.table.state();
            v["level"] = self.level.into();
            v["fighting"] = self.show.is_some().into();
            v["tau"] = self.tau.into();
            v["end"] = self.show.as_ref().map(|s| s.length()).into();
            labState(&v.to_string());
        }
    }
}
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
unsafe extern "C" {
    fn labState(s: &str);
}
