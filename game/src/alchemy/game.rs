//! A whole run under one hand: shop, fight, result, and again until the tower ends or the lives do.
use super::content::rules;
use super::film::*;
use super::frame;
use super::kit::*;
use super::look::*;
use super::page;
use super::pen::*;
use super::rules as view;
use super::score::proudest;
use super::sound::{Ear, Track};
use super::table::*;
use super::yard::Best;
use arena_alchemy::{Action, Opponent, Run, Tower};
use bevy_egui::egui::*;
use serde::{Deserialize, Serialize};

/// From calling the fight until everyone stands and the battle takes over.
const ARRIVE: f32 = 1.15;

/// A fight that has been called: it waits for `begins` on the table's clock.
struct Fight {
    film: Film,
    player: Player,
    begins: f32,
    outcome: Outcome,
    best: Best,
    track: Track,
}
/// What the browser keeps between visits.
#[derive(Serialize, Deserialize)]
struct Save {
    /// The data it was played with. Another build starts afresh.
    data: String,
    run: Run,
    /// The floors that runs in this browser have put on top.
    top: Vec<Vec<Opponent>>,
    best: Best,
    path: Vec<Outcome>,
}
pub struct Game {
    pub table: Table,
    fight: Option<Fight>,
    data: String,
    /// Floors that came with the page.
    base: usize,
    seed: u32,
    twice: bool,
    now: Option<f64>,
    debt: f32,
    hand: Hand,
    ear: Ear,
    /// How much had happened when the run was last stored. Nothing yet, or something the table does not count.
    kept: Option<u64>,
    /// What the last frame said, for tests: every text, then what is off screen or on top of something.
    said: Vec<String>,
    bad: Vec<String>,
}
pub(super) const MAX_CHAMPIONS: usize = 40;
mod restore;
mod guest;

impl Game {
    /// `data` names the content and the tower, `save` is what the browser kept.
    pub fn new(seed: u32, data: String, tower: Tower, save: Option<&str>) -> Self {
        let mut tower = tower;
        let base = tower.floors.len();
        let (run, best, path) = save.and_then(|s| restore::load(&mut tower, &data, s))
            .unwrap_or_else(|| (Run::new(rules(), &tower, seed), Best::default(), vec![]));
        let mut table = Table::new(run, tower);
        (table.best, table.path) = (best, path);
        Self::at_table(table, data, base, seed)
    }
    fn at_table(table: Table, data: String, base: usize, seed: u32) -> Self {
        let hand = Hand { at: pos2(640., 300.), ..Default::default() };
        Self { table, fight: None, data, base, seed, twice: false, now: None, debt: 0., hand, ear: Ear::default(), kept: Some(0), said: vec![], bad: vec![] }
    }
    pub fn challenge(p: &arena_alchemy::puzzles::Puzzle, size:Vec2) -> Self {
        let run = p.shop(rules(), &[]).expect("verified puzzle");
        let layout = super::puzzles::Layout { policy: arena_alchemy::puzzles::PuzzlePolicy(p.mode()), size };
        let table = Table::with_layout(run, Tower { floors: vec![] }, Some(layout));
        Self::at_table(table, String::new(),0,arena_alchemy::puzzles::SEED)
    }
    pub fn suspend(&mut self) {
        self.now = None;
        self.table.cancel_hand();
        self.hand = self.table.hand;
    }
    pub fn playing(&self) -> bool {
        self.fight.as_ref().is_some_and(|f| self.table.t >= f.begins)
    }
    pub fn verdict(&self) -> Option<Outcome> {
        let f = self.fight.as_ref()?;
        f.player.verdict(f.film.show.end).then_some(f.outcome)
    }
    pub fn running(&self) -> bool {
        self.fight.as_ref().is_some_and(|f| f.player.at < f.film.show.end)
    }
    pub fn paused(&self) -> bool {
        self.fight.as_ref().is_some_and(|f| f.player.paused)
    }
    pub fn returning(&self) -> bool {
        self.fight.as_ref().is_some_and(|f| f.player.home)
    }
    pub fn timed_return(&self) -> bool {
        !self.hand.down && self.fight.as_ref().is_some_and(|f| f.player.free())
    }
    /// `events` are x, y, down since the last frame.
    pub fn frame(&mut self, s: &mut Stage, now: f64, events: &[f32], keys: &str) {
        if self.table.guest {
            self.receive();
        }
        let dt = (now - self.now.unwrap_or(now)).clamp(0., 0.05) as f32;
        self.now = Some(now);
        // These are commands from the confirmed restart and the open menu,
        // never shortcuts. Do not let gestures pass through a closing panel.
        let restart = self.table.puzzle.is_none() && keys.contains('x');
        if restart {
            self.fight = None;
            self.debt = 0.;
            self.hand.down = false;
            self.table.hand = self.hand;
            self.again();
        } else if keys.contains('q') {
            // The browser owns the pointer here. Keep the actual grip untouched:
            // a release can still be queued behind a newly opened menu.
            let (hand, table_hand) = (self.hand.at, self.table.hand.at);
            self.hand.at = pos2(-999., -999.);
            self.table.hand.at = self.hand.at;
            if self.fight.as_ref().is_some_and(|f| self.table.t >= f.begins) {
                self.fight(s, 0., false, true, "");
            } else {
                (self.said, self.bad) = draw_table(&self.table, s);
            }
            (self.hand.at, self.table.hand.at) = (hand, table_hand);
            if page::gameAsked() {
                self.report();
            }
            return;
        }
        let (events, keys) = if restart { (&[][..], "") } else { (events, keys) };
        // Only the last of several moves counts, but every press and release does, right where it happened.
        let mut hands: Vec<Hand> = vec![];
        let mut fixed = true;
        let mut down = self.hand.down;
        let mut origin = self.hand.at;
        let mut moved_or_lost = false;
        for e in events.chunks_exact(3) {
            let h = Hand { at: pos2(e[0], e[1]), down: e[2] > 0., lost: e[2] < 0. };
            let turn = h.down != down;
            if turn && h.down {
                origin = h.at;
                moved_or_lost = false;
            }
            // Keep the first move past the tap threshold too. A drag out and
            // back between two frames should never turn into a field click.
            let crossed = down && !moved_or_lost && h.at.distance(origin) >= DRAG_DISTANCE;
            moved_or_lost |= crossed || h.lost;
            let keep = turn || crossed;
            match hands.last_mut() {
                Some(l) if !keep && !fixed => *l = h,
                _ => hands.push(h),
            }
            fixed = keep;
            down = h.down;
        }
        if hands.is_empty() {
            hands.push(Hand { lost: false, ..self.hand });
        }
        let click = hands.iter().fold((self.hand.down, false), |a, h| (h.down, a.1 || h.down && !a.0)).1;
        self.hand = *hands.last().unwrap();
        if self.fight.as_ref().is_some_and(|f| self.table.t >= f.begins) {
            self.fight(s, dt, click, moved_or_lost, keys);
        } else {
            for k in keys.chars() {
                match k {
                    'p' => self.table.go(),
                    'r' => self.table.reroll(),
                    's' => self.twice = !self.twice,
                    _ => {}
                }
            }
            let over = self.table.over();
            let ripe = self.table.finale().is_some_and(|f| self.table.t > f.top);
            if over && ripe && (click && frame::on_again(&self.table, self.hand.at) || keys.contains('p')) {
                self.again();
            }
            self.debt += dt;
            let steps = ((self.debt / DT) as usize).max(hands.len());
            self.debt -= steps as f32 * DT;
            for i in 0..steps {
                self.table.step(hands[i * hands.len() / steps]);
                if !self.table.guest && self.table.fight.is_some() && self.fight.is_none() {
                    self.call(None);
                }
            }
            (self.said, self.bad) = draw_table(&self.table, s);
            let cries = std::mem::take(&mut self.table.cries);
            self.ear.hear(cries.iter(), 1. - self.table.shop, 0.);
        }
        if self.table.puzzle.is_none() && !self.table.guest && self.kept != Some(self.table.deeds) {
            self.kept = Some(self.table.deeds);
            self.store();
        }
        if self.table.puzzle.is_none() && page::gameAsked() {
            self.report();
        }
    }
    fn store(&self) {
        // While a fight plays the run is already past it. The table still shows the old record and path, the browser keeps the new.
        let (mut best, mut path) = (self.table.best.clone(), self.table.path.clone());
        if let Some(f) = &self.fight {
            best = f.best.clone();
            path.push(f.outcome);
        }
        let s = Save { data: self.data.clone(), run: self.table.run.clone(), top: self.table.tower.floors[self.base..].to_vec(), best, path };
        if let Ok(s) = serde_json::to_string(&s) {
            page::gameSave(&s);
        }
    }
    fn again(&mut self) {
        if self.table.guest {
            page::guestSend(r#""Restart""#);
            return;
        }
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let (tower, hand) = (self.table.tower.clone(), self.table.hand);
        self.table = Table::new(Run::new(rules(), &tower, self.seed), tower);
        self.table.say("new", 1., 0., 640.);
        self.table.hand = hand;
        self.kept = None;
    }
    /// The run fights now. What the table shows of it waits for the end of the film.
    fn call(&mut self, shared: Option<(Vec<arena_alchemy::Unit>, Vec<arena_alchemy::Unit>, arena_alchemy::Fight)>) {
        let tb = &mut self.table;
        let (team, foes, result) = if let Some((a, b, film)) = shared {
            (a, b, Ok(Some(film)))
        } else if tb.puzzle.is_some() {
            (tb.run.team.clone(),tb.run.opponent.team.clone(),Ok(Some(arena_alchemy::puzzles::battle(rules(),&tb.run))))
        } else {
            let team = tb.run.team.clone();
            let foes = tb.run.opponent.team.clone();
            (team, foes, tb.run.act(rules(), &tb.tower, Action::StartFight))
        };
        let fought = match result {
            Ok(Some(f)) => f,
            other => {
                bevy::log::error!("ALCHEMY no fight: {:?}", other.err());
                tb.fight = None;
                return;
            }
        };
        let outcome = Outcome::from(fought.winner);
        if page::gameAsked() {
            page::gameTrace(&serde_json::to_string(&fought).expect("fight trace"));
        }
        if tb.puzzle.is_none() && !tb.guest && tb.run.won {
            if let Err(e) = tb.tower.promote(rules(), &tb.run, "player") {
                bevy::log::error!("ALCHEMY promote: {e}");
            }
            // This run is over, so nobody stands on the floors that move down.
            if tb.tower.floors.len() > self.base + MAX_CHAMPIONS {
                tb.tower.floors.remove(self.base);
            }
        }
        self.kept = None;
        // Local replays can also clear the defending side. There is no film for a zero-turn result.
        if team.is_empty() || foes.is_empty() {
            // Nobody to send: the floor is lost where they stand.
            return tb.back(outcome);
        }
        let b = view::battle_in(tb.replay.as_deref().unwrap_or_else(|| rules()), &fought, [&team, &foes]);
        let mut best = tb.best.clone();
        if tb.puzzle.is_none() && let (hit, Some(by)) = proudest(&b) {
            if hit > best.hit {
                let by = by[1..].parse::<usize>().ok().filter(|_| by.starts_with('A')).and_then(|i| team.get(i.wrapping_sub(1)));
                best = Best { hit, unit: by.map_or(String::new(), |u| u.id.to_string()) };
            }
        }
        let mut film = Film::new(b, tb.best.hit);
        film.puzzle = tb.puzzle.is_some();
        let begins = tb.t + ARRIVE;
        let track = Track::new(&film.show);
        let show = &mut film.show;
        show.base = begins;
        show.phases = team.iter().enumerate().map(|(i, u)| (format!("A{}", i + 1), clock_of(&u.id.to_string()) - tb.unit(&u.id.to_string()).map_or(0., |u| u.lag))).collect();
        tb.enter(show, &foes);
        self.fight = Some(Fight { film, player: Player::new(self.twice), begins, outcome, best, track });
    }
    fn fight(&mut self, s: &mut Stage, dt: f32, click: bool, moved_or_lost: bool, keys: &str) {
        let f = self.fight.as_mut().unwrap();
        let end = f.film.show.end;
        f.player.keys(keys, &f.film);
        let was = f.player.at;
        self.bad = f.film.play(s, &mut f.player, Input { pointer: Some(self.hand.at), click, down: self.hand.down, dt, moved_or_lost });
        self.twice = f.player.twice;
        // Whoever skips hears how it ended, not everything in between at once.
        let now = f.player.at;
        let from = if f.player.skipped { end - 1.2 } else if f.player.jumped { now } else { was };
        let tap = f.player.tap_sound.map(|x| super::yard::Cry { kind: "step", gain: 0.7, pitch: 0., x });
        self.ear.hear(f.track.between(from, now).chain(tap.iter()), if f.player.paused || now > end + 1. { 0.3 } else { 1. }, f.track.strain(now));
        cursor(&Pen::new(Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO }, s), self.hand.at, if self.hand.down { 0.84 } else { 1. });
        if self.table.puzzle.is_some() && !f.player.verdict(end) {f.player.home=false;}
        if f.player.home && self.table.puzzle.is_none() {
            self.table.t = f.begins + f.player.at;
            self.table.hand = self.hand;
            let f = self.fight.take().unwrap();
            self.table.best = f.best;
            self.table.leave(&f.film.show, end, f.outcome);
            self.debt = 0.;
            self.kept = None;
        }
    }
    fn report(&self) { page::gameState(&self.state().to_string()); }
    pub fn state(&self) -> serde_json::Value {
        let mut v = self.table.state();
        v["price"] = self.table.price().into();
        v["record"] = self.table.best.hit.into();
        v["said"] = self.said.clone().into();
        v["bad"] = self.bad.clone().into();
        v["again"] = {
            let p = frame::again(&self.table);
            serde_json::json!([p.x, p.y])
        };
        v["fighting"] = self.fight.is_some().into();
        if let Some(f) = &self.fight {
            v["playing"] = (self.table.t >= f.begins).into();
            v["tau"] = f.player.at.into();
            v["end"] = f.film.show.end.into();
            // Moments to look at: numbers of a new size, and the last blow.
            let show = &f.film.show;
            if self.table.puzzle.is_some() {
                v["hits"] = show.slams.iter().map(|s|serde_json::json!([s.hold,s.impact,s.top])).collect::<Vec<_>>().into();
            }
            v["marks"] = show.slams.iter().filter(|s| s.mark > 0).map(|s| (s.hold, s.mark, s.crown.clone(), s.hits.iter().filter(|h| s.crown.as_ref() == Some(&h.unit)).map(|h| h.total).max(), s.top)).map(|m| serde_json::json!(m)).collect();
            v["strikes"] = f.film.strikes().into();
            v["tired"] = show.slams.iter().filter_map(|s| s.tired).collect::<Vec<_>>().into();
            v["last"] = show.last.as_ref().map(|l| serde_json::json!([l.from, l.to, l.unit, l.victim, l.act.is_some()])).into();
            v["paused"] = f.player.paused.into();
            v["done"] = f.player.read(f.film.show.end).into();
            v["skip"] = serde_json::json!([super::film::bar::BUTTONS[3].1, 706.]);
            let next = super::film::tally::Tally::onward(f.film.puzzle).center();
            v["onward"] = serde_json::json!([next.x, next.y]);
            for (name, r) in [("open", super::film::tally::Tally::open()), ("whole", super::film::tally::Tally::whole())] {
                v[name] = serde_json::json!([r.center().x, r.center().y]);
            }
            // How much of the fight the line below holds, and the moment the numbers are told for.
            v["seen"] = f.player.seen.into();
            v["span"] = f.player.span.into();
            v["pin"] = f.player.pin.as_ref().map(|p| p.0).into();
        }
        v
    }
}
