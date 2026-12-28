//! A whole run under one hand: shop, fight, result, and again until the tower ends or the lives do.
use super::content::rules;
use super::film::*;
use super::frame;
use super::kit::*;
use super::look::*;
use super::page;
use super::pen::*;
use super::rules as view;
use super::table::*;
use arena_alchemy::{Action, Opponent, Run, Tower, Winner};
use bevy_egui::egui::*;
use serde::{Deserialize, Serialize};

/// From calling the fight until everyone stands and the battle takes over.
const ARRIVE: f32 = 1.15;
/// The winners get a breath at the end.
const TAIL: f32 = 0.25;

/// A fight that has been called: it waits for `begins` on the table's clock.
struct Fight {
    film: Film,
    player: Player,
    begins: f32,
    won: bool,
    hit: u32,
}
/// What the browser keeps between visits.
#[derive(Serialize, Deserialize)]
struct Save {
    /// The data it was played with. Another build starts afresh.
    data: String,
    run: Run,
    /// The floors that runs in this browser have put on top.
    top: Vec<Vec<Opponent>>,
    record: u32,
}
pub struct Game {
    pub table: Table,
    fight: Option<Fight>,
    data: String,
    /// Floors that came with the page.
    base: usize,
    seed: u32,
    /// The biggest hit of this run.
    record: u32,
    twice: bool,
    now: Option<f64>,
    debt: f32,
    hand: Hand,
    /// How many actions the run had when it was last stored.
    kept: usize,
    /// What the last frame said, for tests: every text, then what is off screen or on top of something.
    said: Vec<String>,
    bad: Vec<String>,
}
impl Game {
    /// `data` names the content and the tower, `save` is what the browser kept.
    pub fn new(seed: u32, data: String, tower: Tower, save: Option<&str>) -> Self {
        let mut tower = tower;
        let base = tower.floors.len();
        let kept = save.and_then(|s| serde_json::from_str::<Save>(s).ok()).filter(|s| s.data == data);
        for o in kept.iter().flat_map(|s| s.top.iter().flatten()) {
            let _ = tower.add_winner(rules(), o.clone());
        }
        let (mut run, record) = match kept {
            Some(s) if !s.run.over && s.run.validate(rules()).is_ok() => (s.run, s.record),
            _ => (Run::new(rules(), &tower, seed), 0),
        };
        // Left in the middle of a fusion: both units are still there.
        if run.fusion.is_some() {
            let _ = run.act(rules(), &tower, Action::Cancel);
        }
        let hand = Hand { at: pos2(640., 300.), down: false };
        Self { table: Table::new(run, tower), fight: None, data, base, seed, record, twice: false, now: None, debt: 0., hand, kept: 0, said: vec![], bad: vec![] }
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
            for k in keys.chars() {
                match k {
                    'p' => self.table.go(),
                    'r' => self.table.reroll(),
                    's' => self.twice = !self.twice,
                    _ => {}
                }
            }
            if click && self.table.run.over && self.fight.is_none() && frame::again(self.hand.at) {
                self.again();
            }
            self.debt += dt;
            let steps = ((self.debt / DT) as usize).max(hands.len());
            self.debt -= steps as f32 * DT;
            for i in 0..steps {
                self.table.step(hands[i * hands.len() / steps]);
                if self.table.fight.is_some() && self.fight.is_none() {
                    self.call();
                }
            }
            (self.said, self.bad) = draw_table(&self.table, s, self.record);
        }
        if self.table.log.len() != self.kept {
            self.kept = self.table.log.len();
            self.store();
        }
        if page::gameAsked() {
            self.report();
        }
    }
    fn store(&self) {
        let s = Save { data: self.data.clone(), run: self.table.run.clone(), top: self.table.tower.floors[self.base..].to_vec(), record: self.record };
        if let Ok(s) = serde_json::to_string(&s) {
            page::gameSave(&s);
        }
    }
    fn again(&mut self) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let (tower, hand) = (self.table.tower.clone(), self.table.hand);
        self.table = Table::new(Run::new(rules(), &tower, self.seed), tower);
        self.table.hand = hand;
        self.record = 0;
        self.kept = usize::MAX;
    }
    /// The run fights now. What the table shows of it waits for the end of the film.
    fn call(&mut self) {
        let tb = &mut self.table;
        let (team, foes) = (tb.run.team.clone(), tb.run.opponent.team.clone());
        let fought = match tb.run.act(rules(), &tb.tower, Action::StartFight) {
            Ok(Some(f)) => f,
            other => {
                bevy::log::error!("ALCHEMY no fight: {:?}", other.err());
                tb.fight = None;
                return;
            }
        };
        let won = fought.winner == Winner::A;
        if tb.run.won {
            if let Err(e) = tb.tower.promote(rules(), &tb.run, "player") {
                bevy::log::error!("ALCHEMY promote: {e}");
            }
        }
        self.kept = usize::MAX;
        if team.is_empty() {
            // Nobody to send: the floor is lost where they stand.
            return tb.back(won);
        }
        let b = view::battle(&fought, [&team, &foes]);
        let hit = ours(&b);
        let mut film = Film::new(b);
        let begins = tb.t + ARRIVE;
        let show = &mut film.show;
        show.base = begins;
        show.phases = team.iter().enumerate().map(|(i, u)| (format!("A{}", i + 1), clock_of(&u.id.to_string()))).collect();
        tb.enter(show);
        self.fight = Some(Fight { film, player: Player::new(self.twice), begins, won, hit });
    }
    fn fight(&mut self, s: &mut Stage, dt: f32, click: bool, keys: &str) {
        let f = self.fight.as_mut().unwrap();
        let end = f.film.show.length();
        f.player.keys(keys, end);
        // Once it is over any click goes home.
        let over = f.player.at >= end;
        let home = over && (click || keys.contains('p')) || f.player.at >= end + TAIL;
        self.bad = f.film.play(s, &mut f.player, Input { pointer: Some(self.hand.at), click: click && !over, dt });
        self.twice = f.player.twice;
        cursor(&Pen::new(Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO }, s), self.hand.at, if self.hand.down { 0.84 } else { 1. });
        if home {
            self.table.t = f.begins + f.player.at;
            self.table.hand = self.hand;
            let f = self.fight.take().unwrap();
            self.record = self.record.max(f.hit);
            self.table.leave(&f.film.show, f.film.show.clock(end), f.won);
            self.debt = 0.;
            self.kept = usize::MAX;
        }
    }
    fn report(&self) {
        let mut v = self.table.state();
        v["record"] = self.record.into();
        v["said"] = self.said.clone().into();
        v["bad"] = self.bad.clone().into();
        v["again"] = serde_json::json!([frame::AGAIN.x, frame::AGAIN.y]);
        v["fighting"] = self.fight.is_some().into();
        if let Some(f) = &self.fight {
            v["playing"] = (self.table.t >= f.begins).into();
            v["tau"] = f.player.at.into();
            v["end"] = f.film.show.length().into();
            v["paused"] = f.player.paused.into();
        }
        page::gameState(&v.to_string());
    }
}
/// The biggest single hit our side landed.
fn ours(b: &Battle) -> u32 {
    let hits = b.events.iter().filter(|e| e.kind == "slam").filter_map(|e| e.more["hits"].as_array()).flatten().filter_map(|h| h["parts"].as_array()).flatten();
    hits.filter(|p| p["src"].as_str().is_some_and(|s| s.starts_with('A'))).map(|p| (p["a"].as_u64().unwrap_or(0) * p["c"].as_u64().unwrap_or(1)) as u32).max().unwrap_or(0)
}
