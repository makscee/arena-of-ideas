//! The shop as a physical thing: springs, weight, where a hand is pulling and what would happen if it let go.
//! Knows nothing about whose hand it is: feed `step` a script or a mouse. Under it lies a run of the real rules:
//! whatever the hand does becomes one action there, and `sync` puts on the table what the run says.
use super::kit::Outcome;
use super::pen::*;
use super::ropes::{Rope, Scene, route};
use super::content::rules as data;
use super::rules::{self, Link, Meet, ShopNode, ShopUnit, To};
use super::score::{self, *};
use super::yard::{Best, Coin, Cry};
use arena_alchemy::{Action, BENCH, Run, Tower};
use bevy_egui::egui::{emath::Rot2, *};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub const DT: f32 = 1. / 240.;
/// A movement that far is a drag even if the pointer comes back before release.
pub const DRAG_DISTANCE: f32 = 9.;
/// How long two star systems whirl around each other, and when they come to rest side by side.
pub const WHIRL: f32 = 0.95;
pub const BURST: f32 = 0.6;
/// When the smaller portrait hits the bigger one.
pub const FALL: f32 = 0.24;
/// Floor samples, 10 px apart.
pub const FLOOR: usize = 129;
/// How far an open fusion floats above its place, in cells.
const LOFT: f32 = 1.42;
/// The largest the table gets.
const MAX: f32 = 1.2;
/// How large a unit is that only waits, and how far behind the team it does.
pub const WAITS: f32 = 0.86;
/// Left and right of the shelf.
pub const EDGE: f32 = 22.;
const BEHIND: f32 = 12.;

#[derive(Clone, Copy, Default)]
pub struct Hand {
    pub at: Pos2,
    pub down: bool,
    /// Nobody let go: the pointer was taken away. What it held goes back.
    pub lost: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Spring {
    pub x: Pos2,
    pub v: Vec2,
}
impl Spring {
    pub fn at(x: Pos2) -> Self {
        Self { x, v: Vec2::ZERO }
    }
    pub fn pull(&mut self, to: Pos2, hz: f32, damp: f32) {
        let w = TAU * hz;
        self.v += ((to - self.x) * w * w - self.v * 2. * damp * w) * DT;
        self.x += self.v * DT;
    }
}
#[derive(Clone, Copy, Default)]
pub struct Dial {
    pub x: f32,
    pub v: f32,
}
impl Dial {
    fn at(x: f32) -> Self {
        Self { x, v: 0. }
    }
    pub fn pull(&mut self, to: f32, hz: f32, damp: f32) {
        let w = TAU * hz;
        self.v += ((to - self.x) * w * w - self.v * 2. * damp * w) * DT;
        self.x += self.v * DT;
    }
}
fn ease(x: &mut f32, to: f32, rate: f32) {
    *x += (to - *x) * (1. - (-rate * DT).exp());
}
/// Answers at once, lets go softly.
fn snap(x: &mut f32, to: f32, rate: f32) {
    if to > *x {
        *x = to;
    } else {
        ease(x, to, rate);
    }
}
fn on(b: bool) -> f32 {
    b as i32 as f32
}
impl Spring {
    /// Exactly there. It still knows how fast it is going, for whatever hangs on it.
    fn carry(&mut self, to: Pos2) {
        let v = (to - self.x) / DT;
        self.v += (v - self.v) * (1. - (-34. * DT).exp());
        self.x = to;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Trigger,
    /// The other trigger of a fusion that is still open.
    Rival,
    Ability,
}
#[derive(Clone)]
pub struct Tile {
    /// "t" is the trigger, "r" its rival, anything else an ability.
    pub key: String,
    pub kind: Kind,
    pub icon: String,
    pub level: i64,
    pub at: Spring,
    pub size: Dial,
    /// Brightness that decays: just landed, just touched.
    pub heat: f32,
    /// Torn out of its chain.
    pub loose: bool,
    /// Not chosen: it has been burning since then.
    pub burn: Option<f32>,
}
#[derive(Clone, Copy)]
pub struct Stat {
    pub v: i64,
    pub at: Spring,
    pub hit: f32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Home {
    Row(usize),
    /// Ours too, but it only waits: a slot behind the team.
    Bench(usize),
    Offer(usize),
    /// Whom the next fight is against.
    Foe(usize),
}
#[derive(Clone)]
pub struct Unit {
    pub id: String,
    pub data: Arc<ShopUnit>,
    pub home: Home,
    pub at: Spring,
    /// 1 on the ground, smaller among the stars.
    pub size: Dial,
    pub tilt: Dial,
    pub squash: Dial,
    pub tiles: Vec<Tile>,
    pub p: Stat,
    pub hp: Stat,
    /// 0 is nobody's, 1 is yours.
    pub own: f32,
    pub lum: f32,
    pub born: f32,
    pub gone: Option<f32>,
    /// Falling towards the floor.
    pub air: bool,
    /// Its constellation could take what is in the hand.
    pub open: f32,
    /// It pushes what is in the hand away.
    pub shun: f32,
    /// It has caught it.
    pub caught: f32,
    /// How hard it bends the field.
    pub well: f32,
    /// How far its stars float above their place while its fusion is open.
    pub loft: Dial,
    /// The heroes in it are not one yet.
    pub apart: f32,
    pub sealed: f32,
    /// Which ability last grew, and when.
    pub grown: (String, f32),
    /// It stays through a new deal.
    pub frozen: bool,
    pub frost: f32,
    /// 0 until its first fight, then its rim closes.
    pub proven: f32,
    /// How long its portrait has stood still.
    pub lag: f32,
    /// It has just been paid for, and lands like it.
    pub fresh: bool,
}
impl Unit {
    pub fn mass(&self) -> f32 {
        let l: i64 = self.data.nodes.iter().map(|n| n.level).sum();
        ((self.data.p + self.data.hp + 2 * l) as f32 / 9.).clamp(0.7, 2.4)
    }
    pub fn tile(&self, key: &str) -> Option<&Tile> {
        self.tiles.iter().find(|t| t.key == key)
    }
    pub fn root(&self) -> &Tile {
        self.tiles.iter().find(|t| t.key == "t").unwrap()
    }
    pub fn foe(&self) -> bool {
        matches!(self.home, Home::Foe(_))
    }
    pub fn row(&self) -> bool {
        matches!(self.home, Home::Row(_)) && self.gone.is_none()
    }
    pub fn benched(&self) -> bool {
        matches!(self.home, Home::Bench(_)) && self.gone.is_none()
    }
    /// In the team or on the bench.
    pub fn ours(&self) -> bool {
        self.row() || self.benched()
    }
    /// Takes over what the rules say it is now.
    fn become_(&mut self, d: &ShopUnit) {
        for n in &d.nodes {
            if let Some(t) = self.tiles.iter_mut().find(|t| t.key == n.key) {
                t.level = n.level;
            }
        }
        for t in self.tiles.iter_mut().filter(|t| t.key == "t") {
            t.icon = d.trigger.clone();
        }
        self.data = Arc::new(d.clone());
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Held {
    Unit(String, Vec2),
    /// Unit, tile, grab.
    Tile(String, String, Vec2),
}
impl Held {
    pub fn unit(&self) -> &str {
        match self {
            Held::Unit(u, _) | Held::Tile(u, ..) => u,
        }
    }
}
/// What happens if the hand lets go now.
#[derive(Clone, PartialEq, Debug)]
pub enum Aim {
    Home,
    Slot(usize),
    /// A slot of the bench.
    Bench(usize),
    Fuse(String),
    /// Onto the same ability, which grows.
    Stack(String),
    /// Over the coins.
    Sell,
    /// These two cannot become one.
    Shun(String),
    /// On our ground, where nobody else fits.
    Full,
    /// Into a place of its own chain.
    Put(usize),
    Swap,
}
/// What the hand wanted and does not get.
#[derive(Clone)]
pub struct Refusal {
    /// Whom it was held to. Nobody when the row is full.
    pub host: Option<String>,
    pub guest: String,
    pub what: Option<Meet>,
    /// Where the hand let go. While it still holds, there is none.
    pub at: Option<Pos2>,
    pub since: f32,
}
/// How long the reason stays after the hand has let go.
pub const REASON: f32 = 1.6;
/// A place an ability in the hand could go.
pub struct Place {
    /// From the root, in the shape without it.
    pub cell: [i32; 2],
    /// Off the middle of that cell: two arrows can end in one, and what goes in front of an ability sits on its stem.
    pub lean: Vec2,
    pub parent: String,
    pub before: bool,
    pub who: String,
    pub foe: bool,
    pub whom: String,
    pub to: To,
    /// The unit as it would be.
    pub unit: ShopUnit,
}
pub struct Lift {
    pub bare: ShopUnit,
    pub places: Vec<Place>,
}
#[derive(Clone, Copy)]
pub struct Wave {
    pub at: Pos2,
    pub t: f32,
    pub force: f32,
}
/// Two units becoming one. It stays open until it is sealed.
#[derive(Clone)]
pub struct Merge {
    pub t: f32,
    pub into: String,
    pub ghost: Unit,
    pub from: Pos2,
    pub center: Pos2,
    /// Where each star was when the hand let go, from the centre.
    pub start: Vec<(String, Vec2, f32)>,
    /// As it stands, and how it last stood under the other trigger.
    pub ways: [ShopUnit; 2],
    /// Since when it can be swapped and sealed.
    pub open: Option<f32>,
    pub swapped: f32,
    /// Something else was reached for, from there.
    pub nudge: f32,
    pub reach: Pos2,
    pub near: f32,
    /// Whom each ability touched while the two were still apart, by key.
    pub was: Vec<(String, String)>,
}
impl Merge {
    /// Its target is not what it was before the two came together.
    pub fn turned(&self, n: &ShopNode) -> bool {
        self.was.iter().any(|w| w.0 == n.key && w.1 != n.whom)
    }
}
#[derive(Clone)]
pub struct Hover {
    pub unit: String,
    /// Empty for the whole unit.
    pub tile: String,
    pub since: f32,
    pub until: f32,
    /// Since when the hand is anywhere on this unit.
    pub first: f32,
}

/// What the run shows of itself. It waits while a fight plays.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Face {
    pub gold: u32,
    pub lives: u32,
    /// Lives banked for later.
    pub spare: u32,
    pub floor: usize,
}
pub struct Table {
    pub puzzle: Option<super::puzzles::Layout>,
    pub guest: bool,
    pub replay: Option<Box<arena_alchemy::Content>>,
    pub run: Run,
    pub tower: Tower,
    pub face: Face,
    /// The last thing that could not be paid for, and what was asked.
    pub short: f32,
    /// How the last fight went, and when it was over.
    pub result: Option<(Outcome, f32)>,
    /// Until then the shop waits: the end of a fight has the stage.
    pub hold: f32,
    /// How each fight went.
    pub path: Vec<Outcome>,
    pub best: Best,
    /// Floors under the winners on the last step.
    pub risen: f32,
    pub coins: Vec<Coin>,
    /// Whom the next coins are paid for, and where the next ones come from.
    pub pay: Option<String>,
    pub earn: Option<Pos2>,
    /// Heavy landings, for the dust.
    pub puffs: Vec<Wave>,
    /// What was to be heard since somebody last listened.
    pub cries: Vec<Cry>,
    /// Something was bought in this run.
    pub bought: bool,
    /// When a banked life came back.
    pub healed: f32,
    pub b: Board,
    pub t: f32,
    pub units: Vec<Unit>,
    pub held: Option<Held>,
    pub aim: Aim,
    pub aimed: f32,
    pub grabbed: f32,
    grip: Pos2,
    moved: bool,
    /// A tap inspects a node. Movement still picks up the original piece.
    tap_node: Option<Held>,
    tap_field: bool,
    /// True for the check and false for the cross, until the pointer lifts.
    pressed_decision: Option<bool>,
    pub hand: Hand,
    /// How fast it moves, in pixels a second.
    pace: f32,
    sky: bool,
    pub lift: Option<Arc<Lift>>,
    /// What the fusion on offer would be, under either trigger.
    pub joined: Option<Arc<[ShopUnit; 2]>>,
    pub merge: Option<Merge>,
    refused: Option<Refusal>,
    pub waves: Vec<Wave>,
    pub floor: Vec<f32>,
    fall: Vec<f32>,
    pub links: Vec<Link>,
    pub want: Vec<Link>,
    pub ropes: Vec<Rope>,
    pub hover: Option<Hover>,
    near: Option<(String, String, f32)>,
    pub roll: Dial,
    rolls: f32,
    pub rolled: f32,
    /// How close the hand is to each button.
    pub near_roll: f32,
    pub near_fight: f32,
    /// What the unit in the hand and each of ours would do.
    pub meets: Vec<(String, Meet)>,
    /// When the fight was called.
    pub fight: Option<f32>,
    /// The fight's own places: sizes, and where each unit of the row stands.
    entry: Option<Arc<(Geo, [Vec<f32>; 2])>>,
    /// Sizes it is gliding away from, since when, and how long it takes.
    glide: Option<(Geo, f32, f32)>,
    /// 1 in the shop, 0 once the fight has the floor.
    pub shop: f32,
    pub log: Vec<(String, f32)>,
    /// How much has happened, ever. The log only remembers the last of it.
    pub deeds: u64,
    /// The slot a dragged unit would take.
    pub slot: Dial,
    pub slot_k: f32,
    /// How much of each slot of the bench is there.
    pub seats: Vec<f32>,
    pub scale: Dial,
}

/// Where things belong. All of it is the battle's own arrangement.
#[derive(Clone, Copy)]
pub struct Board {
    pub g: Geo,
    /// How wide a shelf is on which heroes only stand to be looked at, see `shelf.rs`. Nothing in a game.
    pub shelf: Option<f32>,
}
pub struct Goal {
    pub key: String,
    /// From the middle of the portrait.
    pub off: Vec2,
    pub size: f32,
}
impl Board {
    pub fn wide(&self, u: &ShopUnit) -> f32 {
        score::width(&self.g, &u.spots, 1.)
    }
    pub fn offer(&self, i: usize) -> Pos2 {
        if self.shelf.is_some() {
            return pos2(EDGE + (self.g.r * 2. + self.g.pad) * (i as f32 + 0.5), self.g.unit_y);
        }
        pos2(W * 0.5 + self.g.gap + (self.g.r * 2. + self.g.pad) * (i as f32 + 0.5), self.g.unit_y)
    }
    pub fn roll(&self) -> Pos2 {
        pos2(1243., self.g.unit_y)
    }
    /// The middle of the coins.
    pub fn coins(&self) -> Pos2 {
        pos2(W * 0.5, self.g.unit_y + 104.)
    }
    pub fn start(&self) -> Pos2 {
        pos2(W * 0.5, self.g.unit_y)
    }
    pub fn floor_y(&self) -> f32 {
        self.g.unit_y + self.g.r * 1.1
    }
    /// Centres of a row of these widths, the front one first.
    pub fn row(&self, wide: &[f32]) -> Vec<Pos2> {
        let mut x = self.shelf.map_or(W * 0.5 - self.g.gap, |room| (room + wide.iter().sum::<f32>()) * 0.5);
        wide.iter().map(|w| {
            x -= w;
            pos2(x + w * 0.5, self.g.unit_y)
        }).collect()
    }
    /// A place in a unit's grid, from the middle of its portrait.
    pub fn cell(&self, u: &ShopUnit, at: [i32; 2]) -> Vec2 {
        let xs = u.spots.iter().map(|s| s[0]).chain([0]);
        let mid = (xs.clone().max().unwrap() + xs.min().unwrap()) as f32 * 0.5;
        let down = u.spots.iter().map(|s| s[1]).max().unwrap_or(0).max(0) as f32;
        vec2((at[0] as f32 - mid) * self.g.rest, self.g.rest_y - self.g.unit_y + (at[1] as f32 - down) * self.g.rest)
    }
    pub fn size(&self) -> f32 {
        // On a crowded table a little less air between them.
        self.g.rest * (0.88 + 0.04 * ramp(1. - self.g.r / Geo::BASE.r, 0., 0.16))
    }
    /// Where the stars of `u` belong. `frame` holds the whole still while one of them is in the hand.
    pub fn goals(&self, u: &ShopUnit, frame: &ShopUnit) -> Vec<Goal> {
        if u.nodes.is_empty() { return vec![]; }
        let size = self.size();
        let mut all = vec![Goal { key: "t".into(), off: self.cell(frame, [0, 0]), size }];
        for (n, s) in u.nodes.iter().zip(&u.spots) {
            all.push(Goal { key: n.key.clone(), off: self.cell(frame, *s), size });
        }
        all
    }
    /// Leave room for both decisions even if the two triggers are identical.
    pub fn rival(&self) -> Vec2 {
        vec2(0., self.g.rest_y - self.g.unit_y + self.g.rest * 0.06)
    }
    fn decision(&self, seal: bool) -> Vec2 {
        self.rival() + vec2(if seal { 1.10 } else { -1.10 } * self.g.rest, 0.)
    }
    /// Middle of a constellation, and how far it reaches.
    pub fn middle(&self, u: &ShopUnit) -> (Vec2, f32) {
        let mut r = Rect::NOTHING;
        for s in u.spots.iter().chain([&[0, 0]]) {
            r.extend_with(self.cell(u, *s).to_pos2());
        }
        (r.center().to_vec2(), r.size().length() * 0.5)
    }
    /// Radius of the ring around a constellation.
    pub fn halo(&self, u: &ShopUnit) -> f32 {
        self.middle(u).1 + self.g.rest * 0.62 + 5.
    }
    pub fn stat(&self, right: bool) -> Vec2 {
        let g = &self.g;
        let room = (g.r + g.pad * 0.4) * 1.02;
        vec2((g.r * 0.56).max(room * 0.52) * if right { 1. } else { -1. }, g.r * 1.1 + g.stat * 0.72)
    }
}
fn dir(d: &str) -> Vec2 {
    match d {
        "U" => vec2(0., -1.),
        "R" => vec2(1., 0.),
        "D" => vec2(0., 1.),
        _ => vec2(-1., 0.),
    }
}

fn side(d: &str) -> arena_alchemy::Side {
    match d {
        "U" => arena_alchemy::Side::Up,
        "R" => arena_alchemy::Side::Right,
        _ => arena_alchemy::Side::Left,
    }
}

impl Table {
    pub fn new(run: Run, tower: Tower) -> Self {
        Self::with_layout(run, tower, None)
    }
    pub fn with_layout(run: Run, tower: Tower, puzzle: Option<super::puzzles::Layout>) -> Self {
        let mut t = Self {
            puzzle,
            guest: false,
            replay: None,
            run,
            tower,
            face: Face::default(),
            short: -9.,
            result: None,
            hold: 0.,
            path: vec![],
            best: Best::default(),
            risen: 0.,
            coins: vec![],
            pay: None,
            earn: None,
            puffs: vec![],
            cries: vec![],
            bought: false,
            healed: -9.,
            b: Board { g: Geo::shop(MAX), shelf: None },
            t: 0.,
            units: vec![],
            held: None,
            aim: Aim::Home,
            aimed: 0.,
            grabbed: 0.,
            grip: Pos2::ZERO,
            moved: false,
            tap_node: None,
            tap_field: false,
            pressed_decision: None,
            hand: Hand::default(),
            pace: 0.,
            sky: false,
            lift: None,
            joined: None,
            merge: None,
            refused: None,
            waves: vec![],
            floor: vec![0.; FLOOR],
            fall: vec![0.; FLOOR],
            links: vec![],
            want: vec![],
            ropes: vec![],
            hover: None,
            near: None,
            roll: Dial::at(0.),
            rolls: 0.,
            rolled: -9.,
            near_roll: 0.,
            near_fight: 0.,
            meets: vec![],
            fight: None,
            entry: None,
            glide: None,
            shop: 1.,
            log: vec![],
            deeds: 0,
            slot: Dial::at(0.),
            slot_k: 0.,
            seats: vec![0.; data().bench],
            scale: Dial::at(MAX),
        };
        t.bought = !t.run.team.is_empty() || t.run.floor > 1;
        t.sync();
        if let Some(layout) = puzzle {
            t.arrange(layout);
        } else {
            t.scale = Dial::at(t.fits());
            t.b.g = Geo::shop(t.scale.x);
        }
        t
    }
    /// Units that only stand there, as offers do, and have always done so.
    pub fn shelf(run: &Run, units: &[arena_alchemy::Unit], scale: f32, room: f32, t: f32) -> Self {
        // Read-only rows never fight. Avoid duplicating the entire opponent pool per row.
        let mut tb = Self::new(run.clone(), Tower { floors: vec![] });
        tb.units.clear();
        tb.coins.clear();
        tb.cries.clear();
        (tb.t, tb.bought, tb.scale) = (t, true, Dial::at(scale));
        tb.b = Board { g: Geo::shop(scale), shelf: Some(room) };
        for (i, u) in units.iter().enumerate() {
            let at = tb.b.offer(i);
            tb.spawn(&rules::view(u), Home::Offer(i), at, 0.);
            let goals = tb.b.goals(&tb.units[i].data, &tb.units[i].data);
            let u = &mut tb.units[i];
            (u.air, u.born) = (false, -9.);
            for (x, g) in u.tiles.iter_mut().zip(goals) {
                (x.at, x.size) = (Spring::at(at + g.off), Dial::at(g.size));
            }
        }
        tb
    }
    // A read-only formation. As on the gallery shelf, no shop actions reach this table.
    pub fn display(base: &Table, team: &[arena_alchemy::Unit], room: f32, t: f32) -> Self {
        let views: Vec<_> = team.iter().map(rules::view).collect();
        let scale = (60..=100).rev().map(|n| n as f32 / 100.).find(|&k| {
            let g = Geo::shop(k);
            let b = Board { g: g.raised(g.unit_y - 392.), shelf: Some(room) };
            views.iter().map(|u| b.wide(u)).sum::<f32>() <= room - 30.
                && views.iter().all(|u| b.goals(u, u).iter().all(|x| 392. + x.off.y - x.size * 0.5 >= 126.))
        }).unwrap_or(0.6);
        let mut tb = Self::shelf(&base.run, &[], scale, room, t);
        // A saved finale belongs only to the actual run.
        tb.run.over = false;
        tb.run.won = false;
        tb.b.g = tb.b.g.raised(tb.b.g.unit_y - 392.);
        let widths: Vec<_> = views.iter().map(|u| tb.b.wide(u)).collect();
        let places = tb.b.row(&widths);
        for (i, (view, place)) in views.iter().zip(places).enumerate() {
            // Offers enter from the left. A fighting row lists the front (right) unit first.
            let (at, drop) = Self::offer_entry(place, views.len() - 1 - i);
            tb.spawn(view, Home::Row(i), at, drop);
        }
        tb.refresh(true);
        tb
    }
    fn offer_entry(place: Pos2, order: usize) -> (Pos2, f32) {
        (place - vec2(0., 380. + 60. * order as f32), 1300.)
    }
    /// One action in the run. Nothing on the table has changed yet.
    fn act(&mut self, a: Action) -> bool {
        if self.puzzle.is_some_and(|p| !p.policy.allows(&self.run, &a)) { return false; }
        match self.run.act(data(), &self.tower, a.clone()) {
            Ok(_) => {
                if self.guest {
                    super::page::guestSend(&serde_json::to_string(&a).unwrap());
                }
                let s = format!("{a:?}");
                self.note(s.split([' ', '{']).next().unwrap_or(""));
                true
            }
            Err(e) => {
                bevy::log::warn!("ALCHEMY {a:?}: {e}");
                false
            }
        }
    }
    /// Puts on the table what the run says: who stands where and what is on offer. Who comes next stays hidden until the fight.
    pub fn sync(&mut self) {
        let c = self.replay.as_deref().unwrap_or_else(|| data());
        let t = self.t;
        self.face = Face { gold: self.run.gold, lives: self.run.lives, spare: self.run.spare, floor: self.run.floor };
        let mut want: Vec<(ShopUnit, Home, bool)> = self.run.team.iter().enumerate().map(|(i, u)| (rules::view_in(c, u), Home::Row(i), false)).collect();
        if !self.run.over {
            want.extend(self.run.bench.iter().enumerate().filter_map(|(i, u)| u.as_ref().map(|u| (rules::view(u), Home::Bench(i), false))));
            want.extend(self.run.offers.iter().enumerate().filter_map(|(i, o)| o.as_ref().map(|o| (rules::view(&o.unit), Home::Offer(i), o.frozen))));
        }
        if self.puzzle.is_some() {
            want.extend(self.run.opponent.team.iter().enumerate().map(|(i, u)| {
                let mut d = rules::view_in(c,u);
                d.id = format!("B{}",i+1);
                (d, Home::Foe(i), false)
            }));
            for (d, home, _) in &mut want {
                d.looks = vec![match home {
                    Home::Row(i) => format!("Ally {}",*i+1),
                    Home::Foe(i) => format!("Enemy {}",*i+1),
                    Home::Offer(i) => format!("Offer {}",*i+1),
                    Home::Bench(_) => unreachable!(),
                }];
            }
        }
        for u in self.units.iter_mut().filter(|u| u.gone.is_none()) {
            match want.iter().find(|w| w.0.id == u.id) {
                Some(w) => {
                    u.home = w.1;
                    u.frozen = w.2;
                    if *u.data != w.0 {
                        u.become_(&w.0);
                    }
                }
                None => u.gone = Some(t),
            }
        }
        let mut fresh = 0;
        for (d, home, frozen) in want {
            if self.units.iter().any(|u| u.gone.is_none() && u.id == d.id) {
                continue;
            }
            let (at, drop) = match home {
                Home::Row(i) => (pos2(W * 0.5 - 130. - 110. * i as f32, self.b.g.unit_y - 420. - 60. * i as f32), 500.),
                // Each one starts higher, so they land one after another.
                Home::Offer(i) => Self::offer_entry(self.b.offer(i), fresh),
                Home::Bench(i) => (self.seat(i) - vec2(0., 260.), 300.),
                Home::Foe(_) => (self.puzzle.unwrap().zone(home).center(), 0.),
            };
            fresh += matches!(home, Home::Offer(_)) as usize;
            self.spawn(&d, home, at, drop);
            let hold = self.hold;
            let u = self.units.last_mut().unwrap();
            if matches!(home, Home::Offer(_)) {
                u.born = u.born.max(hold);
            }
            u.frozen = frozen;
            u.air = !u.benched();
            if u.benched() {
                u.size = Dial::at(WAITS);
            }
        }
        self.count();
        self.refresh(true);
    }
    pub fn unit(&self, id: &str) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id && u.gone.is_none())
    }
    pub fn unit_mut(&mut self, id: &str) -> Option<&mut Unit> {
        self.units.iter_mut().find(|u| u.id == id && u.gone.is_none())
    }
    /// The row, front first.
    pub fn row(&self) -> Vec<&Unit> {
        let mut v: Vec<(usize, &Unit)> = self.units.iter().filter_map(|u| match u.home {
            Home::Row(i) if u.gone.is_none() => Some((i, u)),
            _ => None,
        }).collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }
    pub fn team(&self) -> Vec<arena_alchemy::Unit> {
        self.row().iter().map(|u| u.data.raw.clone()).collect()
    }
    /// Its place as the run counts them.
    fn index(&self, id: &str) -> Option<usize> {
        match self.unit(id)?.home {
            Home::Bench(i) => Some(BENCH + i),
            _ => self.row().iter().position(|u| u.id == id),
        }
    }
    /// The bench is there once the team is full, and for whoever still waits on it: who stands in a slot, then the first free one.
    pub fn seated(&self, slot: usize) -> bool {
        let free = |i: usize| self.on_bench(i).is_none();
        !free(slot) || self.row().len() >= data().team_size && (0..slot).all(|i| !free(i))
    }
    /// How wide a slot of the bench is.
    fn seat_wide(&self, i: usize) -> f32 {
        let one = self.b.g.r * 2. + self.b.g.pad;
        match self.on_bench(i) {
            // An open fusion has its whole size.
            Some(u) if self.merge.as_ref().is_some_and(|m| m.into == u.id) => self.b.wide(&u.data),
            Some(u) if self.held_unit() != Some(&u.id) => self.b.wide(match (&self.aim, &self.joined) {
                (Aim::Fuse(x), Some(j)) if *x == u.id => &j[0],
                _ => &u.data,
            }) * WAITS,
            _ => one * WAITS,
        }
    }
    /// A slot of the bench: on the same ground, behind the last of the team.
    pub fn seat(&self, slot: usize) -> Pos2 {
        let g = self.b.g;
        let row = self.places();
        let left = row.iter().filter_map(|p| Some(p.1.x - self.b.wide(&self.unit(&p.0)?.data) * 0.5)).fold(W * 0.5 - g.gap, f32::min);
        let before: f32 = (0..slot).filter(|i| self.seated(*i)).map(|i| self.seat_wide(i)).sum();
        let whole = self.on_bench(slot).is_some_and(|u| self.merge.as_ref().is_some_and(|m| m.into == u.id));
        // Smaller, but its feet are where all feet are.
        let y = g.unit_y + if whole { 0. } else { g.r * 1.1 * (1. - WAITS) };
        pos2(left - BEHIND * self.scale.x - before - self.seat_wide(slot) * 0.5, y)
    }
    pub fn on_bench(&self, slot: usize) -> Option<&Unit> {
        self.units.iter().find(|u| u.benched() && u.home == Home::Bench(slot))
    }
    /// Who has to change places with the one in the hand if it is let go now, and where that one would go.
    pub fn trade(&self) -> Option<(String, Home)> {
        let me = self.unit(self.held_unit()?).filter(|u| u.ours())?;
        let other = match self.aim {
            Aim::Bench(i) => self.on_bench(i)?.id.clone(),
            Aim::Slot(r) if me.benched() && self.row().len() >= data().team_size => self.row().get(r)?.id.clone(),
            _ => return None,
        };
        (other != me.id).then_some((other, me.home))
    }
    /// How large its constellation stands: whole in the team, as small as its portrait on the bench.
    pub fn span(&self, u: &Unit) -> f32 {
        if u.benched() && self.held_unit() != Some(&u.id) { u.size.x } else { 1. }
    }
    /// How many coins go if the hand does what it is about to do.
    pub fn price(&self) -> u32 {
        let cost = match &self.held {
            Some(Held::Unit(id, _)) if self.unit(id).is_some_and(|u| matches!(u.home, Home::Offer(_))) => match self.aim {
                Aim::Slot(_) | Aim::Bench(_) => data().cost,
                Aim::Stack(_) => data().stack,
                _ => 0,
            },
            None if self.puzzle.is_none() && self.near_roll > 0.5 && !self.hand.down => data().reroll,
            _ => 0,
        };
        if self.face.gold >= cost && !self.over() && self.fight.is_none() { cost } else { 0 }
    }
    /// The ability of that unit that would grow.
    pub fn stacks(&self, id: &str) -> Option<String> {
        match self.meet(id)? {
            Meet::Stack(k) => Some(k.to_string()),
            _ => None,
        }
    }
    /// 1 when the hand holds a unit over the coins.
    pub fn selling(&self) -> usize {
        (self.aim == Aim::Sell) as usize
    }
    /// Whether the run can pay for one more hero.
    /// There is gold for a new hero.
    pub fn rich(&self) -> bool {
        self.face.gold >= data().cost
    }
    /// There is gold for this one, as a new hero or as a level for one of ours.
    pub fn affords(&self, u: &Unit) -> bool {
        u.foe() || self.b.shelf.is_some() || self.rich() || self.face.gold >= data().stack && self.units.iter().any(|x| x.ours() && matches!(rules::meet(&x.data, &u.data), Meet::Stack(_)))
    }
    pub fn floor_at(&self, x: f32) -> f32 {
        let x = (x / 10.).clamp(0., FLOOR as f32 - 1.001);
        mix(self.floor[x as usize], self.floor[x as usize + 1], x.fract())
    }
    pub fn held_unit(&self) -> Option<&str> {
        match &self.held {
            Some(Held::Unit(u, _)) => Some(u),
            _ => None,
        }
    }
    pub fn held_tile(&self, unit: &str) -> Option<&str> {
        match &self.held {
            Some(Held::Tile(u, k, _)) if u == unit => Some(k),
            _ => None,
        }
    }
    /// The fusion that waits for its seal.
    pub fn open(&self) -> Option<&Merge> {
        self.merge.as_ref().filter(|m| m.open.is_some())
    }
    /// The ability in the hand and where it would go.
    pub fn place(&self) -> Option<&Place> {
        match &self.aim {
            Aim::Put(i) => self.lift.as_ref()?.places.get(*i),
            _ => None,
        }
    }
    /// A unit as it stands this moment. Nothing in it moves while a place is looked for.
    pub fn shown<'a>(&'a self, u: &'a Unit) -> &'a ShopUnit {
        if let Some(k) = self.held_tile(&u.id) {
            if let (true, Some(l)) = (u.tile(k).is_some_and(|t| t.loose), &self.lift) {
                return &l.bare;
            }
        }
        if let (Aim::Fuse(into) | Aim::Stack(into), Some(j)) = (&self.aim, &self.joined) {
            if *into == u.id {
                return &j[0];
            }
        }
        &u.data
    }
    pub fn loft(&self, u: &Unit) -> Vec2 {
        // Puzzle partners share a trigger. The decisions fit on either
        // side of it, without lifting the top ability into navigation.
        if self.puzzle.is_some() { return Vec2::ZERO; }
        vec2(0., -LOFT * self.b.g.rest * u.loft.x)
    }

    pub fn wave(&mut self, at: Pos2, force: f32) {
        let t = self.t;
        self.waves.retain(|w| t - w.t < 1.4);
        self.waves.push(Wave { at, t, force });
    }
    /// Something heavy hits the floor.
    pub fn thump(&mut self, x: f32, power: f32) {
        for (i, v) in self.fall.iter_mut().enumerate() {
            let d = (i as f32 * 10. - x) / 55.;
            *v += power * (-d * d).exp();
        }
    }
    fn note(&mut self, s: &str) {
        self.deeds += 1;
        self.log.push((s.into(), self.t));
        if self.log.len() > 400 {
            self.log.remove(0);
        }
    }

    pub fn spawn(&mut self, data: &ShopUnit, home: Home, at: Pos2, drop: f32) {
        let b = self.b;
        let tiles = b.goals(data, data).into_iter().map(|g| {
            let node = data.nodes.iter().find(|n| n.key == g.key);
            Tile {
                kind: if node.is_some() { Kind::Ability } else { Kind::Trigger },
                icon: node.map_or(data.trigger.clone(), |n| n.ability.clone()),
                level: node.map_or(0, |n| n.level),
                at: Spring { x: at + g.off - vec2(0., 40.), v: vec2(0., drop * 0.8) },
                size: Dial::at(g.size * 0.6),
                heat: 0.,
                loose: false,
                burn: None,
                key: g.key,
            }
        }).collect();
        let stat = |v, right| Stat { v, at: Spring::at(at + b.stat(right)), hit: -9. };
        self.units.push(Unit {
            id: data.id.clone(),
            home,
            at: Spring { x: at, v: vec2(0., drop) },
            size: Dial::at(1.),
            tilt: Dial::default(),
            squash: Dial::default(),
            tiles,
            p: stat(data.p, false),
            hp: stat(data.hp, true),
            own: on(matches!(home, Home::Row(_) | Home::Bench(_))),
            lum: 1.,
            born: self.t,
            gone: None,
            air: true,
            open: 0.,
            shun: 0.,
            caught: 0.,
            well: 0.,
            loft: Dial::default(),
            apart: 0.,
            sealed: -9.,
            grown: (String::new(), -9.),
            frozen: false,
            frost: 0.,
            proven: on(data.raw.battles > 0),
            lag: 0.,
            fresh: false,
            data: Arc::new(data.clone()),
        });
    }
    /// The team as it would be if the hand let go, when that differs.
    fn would(&self) -> Option<Vec<arena_alchemy::Unit>> {
        let mut team = self.team();
        match (&self.held, &self.aim) {
            // Neighbours matter: it stands exactly where it would.
            (Some(Held::Unit(id, _)), Aim::Slot(r)) => {
                let me = self.unit(id)?.data.raw.clone();
                let out = self.trade().and_then(|t| Some(self.unit(&t.0)?.data.raw.id));
                team.retain(|u| u.id != me.id && Some(u.id) != out);
                team.insert((*r).min(team.len()), me);
                Some(team)
            }
            (Some(Held::Unit(id, _)), Aim::Bench(_)) => {
                let u = self.unit(id).filter(|u| u.row())?.data.raw.id;
                match self.trade() {
                    Some((other, _)) => {
                        let i = team.iter().position(|x| x.id == u)?;
                        team[i] = self.unit(&other)?.data.raw.clone();
                    }
                    None => team.retain(|x| x.id != u),
                }
                Some(team)
            }
            _ => None,
        }
    }
    /// Who wakes whom now, and who would. Called whenever either could have changed.
    fn refresh(&mut self, changed: bool) {
        let t = self.t;
        if changed {
            // Close the ranks.
            let ids: Vec<String> = self.row().iter().map(|u| u.id.clone()).collect();
            for (i, id) in ids.iter().enumerate() {
                self.unit_mut(id).unwrap().home = Home::Row(i);
            }
            let now = rules::links(self.replay.as_deref().unwrap_or_else(|| data()), &self.team());
            let was = std::mem::replace(&mut self.links, now);
            let two = |l: &[Link]| -> Vec<(String, String)> { l.iter().filter(|a| l.iter().any(|b| b.from == a.to && b.to == a.from)).map(|a| (a.from.clone(), a.to.clone())).collect() };
            let old = two(&was);
            let ring: Vec<String> = two(&self.links).into_iter().filter(|p| !old.contains(p)).map(|p| p.0).collect();
            if !ring.is_empty() && self.fight.is_none() {
                // A loop has just closed: everyone in it feels it.
                let mid = ring.iter().filter_map(|id| self.unit(id)).fold(Vec2::ZERO, |a, u| a + u.at.x.to_vec2()) / ring.len() as f32;
                self.wave(pos2(mid.x, self.b.g.rest_y), 6.);
                for id in &ring {
                    for x in self.unit_mut(id).into_iter().flat_map(|u| &mut u.tiles) {
                        x.heat = 1.;
                    }
                }
            }
        }
        self.want = match self.would() {
            Some(team) => rules::links(self.replay.as_deref().unwrap_or_else(|| data()), &team),
            None => self.links.clone(),
        };
        // A rope lives on through a fusion: same ability, same end.
        for r in &mut self.ropes {
            let to = self.want.iter().find(|l| l.node == r.link.node && l.to == r.link.to && l.trigger == r.link.trigger && l.from != r.link.from);
            if let Some(l) = to {
                r.link.from = l.from.clone();
            }
        }
        for l in &self.want {
            match self.ropes.iter_mut().find(|r| r.link.from == l.from && r.link.node == l.node && r.link.to == l.to) {
                Some(r) => {
                    if r.link.trigger != l.trigger {
                        r.born = t;
                    }
                    r.link = l.clone();
                }
                None => self.ropes.push(Rope::new(l.clone(), t)),
            }
        }
        for r in &mut self.ropes {
            let real = self.links.iter().any(|l| same(l, &r.link));
            if real && !r.real {
                r.born = t;
            }
            r.real = real;
        }
        // While an ability looks for its place nothing else moves, ropes neither.
        if self.held_part().is_none() || changed {
            self.lay();
        }
    }
    /// Chooses the way of every rope for the arrangement things are moving into.
    fn lay(&mut self) {
        let b = self.b;
        let mut s = Scene { cell: b.g.rest, stats: b.floor_y() + 6., ..Default::default() };
        let places = self.places();
        for (id, at) in &places {
            let Some(u) = self.unit(id) else { continue };
            if self.held_unit() == Some(id) && !matches!(self.aim, Aim::Slot(_)) {
                continue;
            }
            let shown = self.shown(u);
            let up = if self.puzzle.is_none() && self.merge.as_ref().is_some_and(|m| m.into == *id) { vec2(0., -LOFT * b.g.rest) } else { Vec2::ZERO };
            for g in b.goals(shown, &u.data) {
                if g.key == "t" {
                    s.marks.push(*at + g.off + up + vec2(0., g.size * 0.5 + 20.));
                }
                s.tiles.push((id.clone(), g.key, *at + g.off + up, g.size * 0.5));
            }
            if up != Vec2::ZERO {
                for offset in [b.decision(false), b.rival(), b.decision(true)] {
                    s.tiles.push((id.clone(), "seat".into(), *at + offset, b.g.rest * 0.42));
                }
            }
            s.bodies.push((*at, b.g.r * 1.1));
        }
        for (l, way) in route(&s, &self.want) {
            if let Some(r) = self.ropes.iter_mut().find(|r| same(&r.link, &l)) {
                if r.fresh {
                    r.way = way;
                }
                r.want = way;
            }
        }
    }

    /// Whether a hand or an eye can find it now.
    fn there(&self, u: &Unit) -> bool {
        u.gone.is_none() && self.t >= u.born && (!u.foe() || self.puzzle.is_some())
    }
    /// What lies under the hand: a small thing first, then a portrait.
    pub fn under(&self, p: Pos2) -> Option<Held> {
        let mut best: Option<(f32, Held)> = None;
        for u in self.units.iter().filter(|u| self.there(u) && !u.foe()) {
            for t in u.tiles.iter().filter(|t| t.burn.is_none()) {
                let d = (t.at.x - p).length();
                let whole = !u.ours() || t.kind == Kind::Trigger;
                if d < t.size.x * 0.6 && best.as_ref().is_none_or(|b| d < b.0) {
                    // Abilities of your own come out alone, everything else is the unit.
                    best = Some((d, if whole { Held::Unit(u.id.clone(), u.at.x - p) } else { Held::Tile(u.id.clone(), t.key.clone(), t.at.x - p) }));
                }
            }
        }
        if best.is_none() {
            for u in self.units.iter().filter(|u| self.there(u) && !u.foe()) {
                let d = (u.at.x - p).length();
                if d < self.b.g.r * 1.12 * if u.benched() { u.size.x } else { 1. } && best.as_ref().is_none_or(|b| d < b.0) {
                    best = Some((d, Held::Unit(u.id.clone(), u.at.x - p)));
                }
            }
        }
        best.map(|b| b.1)
    }
    /// Middle of a place for the ability in the hand, on the table.
    pub fn place_at(&self, u: &Unit, p: &Place) -> Pos2 {
        let g = &self.b.g;
        let mut off = self.b.cell(&u.data, p.cell) + p.lean * g.rest;
        // Never on the portrait: under the lowest row it is just below its node.
        off.y = off.y.min(g.rest_y - g.unit_y + g.rest * 0.44 + 15.);
        u.at.x + self.loft(u) + off * self.span(u)
    }
    fn aim(&mut self) {
        let p = self.hand.at;
        let b = self.b;
        let z = b.g.rest / 72.;
        let mut joined = None;
        let aim = match &self.held {
            None => Aim::Home,
            Some(Held::Unit(id, _)) if self.puzzle.is_some() => {
                let me = self.unit(id).unwrap();
                if !self.puzzle.unwrap().zone(Home::Row(0)).contains(p) {
                    Aim::Home
                } else if let Some((host, meet)) = self.meets.first() {
                    // A guided drop must actually touch the permitted partner.
                    let u = self.unit(host).unwrap();
                    if p.distance(u.at.x) > b.g.r * 1.15 && !u.tiles.iter().any(|t| p.distance(t.at.x) < t.size.x * 0.7) {
                        Aim::Home
                    } else if let Meet::Fuse = meet {
                        joined = rules::fuse(&u.data, &me.data).map(Arc::new);
                        Aim::Fuse(host.clone())
                    } else {
                        joined = rules::stack(&u.data, &me.data).map(|d| Arc::new([d.clone(), d]));
                        Aim::Stack(host.clone())
                    }
                } else {
                    self.row_aim(me, p)
                }
            }
            _ if b.shelf.is_none() && !Rect::from_min_size(Pos2::ZERO, self.puzzle.map_or(vec2(W, 720.), |l| l.size)).contains(p) => Aim::Home,
            Some(Held::Unit(id, _)) => {
                // The smaller ones on the bench have their sky lower.
                let low = self.units.iter().any(|u| u.benched() && u.id != *id && (p.x - u.at.x.x).abs() < b.wide(&u.data) * WAITS * 0.5 + 6.);
                let line = b.g.unit_y - b.g.r * if low { 2.2 * WAITS - 1.1 } else { 1.12 };
                // A shop drop at the edge of a slot must give the same answer whether
                // the offer arrived from above or straight across the table.
                let shop = self.unit(id).is_some_and(|u| !u.ours());
                self.sky = p.y < line + if self.sky && !shop { 14. } else { -14. };
                let Some(me) = self.unit(id) else { return };
                if shop && !self.affords(me) {
                    Aim::Home
                } else if !shop && (p - b.coins()).length() < if self.aim == Aim::Sell { 74. } else { 60. } {
                    Aim::Sell
                } else if let Some(i) = self.bench_under(p, me) {
                    if me.home == Home::Bench(i) || (data().rules_version >= 3 && !shop && self.on_bench(i).is_none()) {
                        Aim::Home
                    } else {
                        Aim::Bench(i)
                    }
                } else if self.sky {
                    let mut best: Option<(f32, &Unit)> = None;
                    for u in self.units.iter().filter(|u| u.id != *id && u.ours()) {
                        // The generous fusion radius extends into the next slot.
                        // An offer can only stack, never fuse. Keep a direct hit
                        // on an incompatible tile as a refusal, but let empty
                        // space beside it buy immediately, even before units move.
                        if shop {
                            let in_column = (p.x - u.at.x.x).abs() <= b.wide(&u.data) * self.span(u) * 0.5;
                            let tile = u.tiles.iter().any(|t| t.burn.is_none() && p.distance(t.at.x) < t.size.x * 0.6);
                            if !tile && !(in_column && matches!(self.meet(&u.id), Some(Meet::Stack(_)))) {
                                continue;
                            }
                        }
                        let (mid, far) = b.middle(&u.data);
                        let z = z * self.span(u);
                        let (mid, far) = (mid * self.span(u), far * self.span(u));
                        let same = matches!(&self.aim, Aim::Fuse(x) | Aim::Stack(x) | Aim::Shun(x) if *x == u.id);
                        let reach = far + if same && !shop { 128. } else { 98. } * z;
                        let d = (u.at.x + mid - p).length() / reach;
                        if d < 1. && best.as_ref().is_none_or(|b| d < b.0) {
                            best = Some((d, u));
                        }
                    }
                    // Only passing through is not an offer.
                    let best = best.filter(|b| shop || self.pace < 520. || !self.hand.down || matches!(&self.aim, Aim::Fuse(x) | Aim::Stack(x) | Aim::Shun(x) if *x == b.1.id));
                    match best {
                        Some((_, u)) if matches!(&self.aim, Aim::Fuse(x) | Aim::Stack(x) if *x == u.id) => self.aim.clone(),
                        Some((_, u)) => match rules::meet(&u.data, &me.data) {
                            Meet::Fuse => match rules::fuse(&u.data, &me.data) {
                                Some(j) => {
                                    joined = Some(Arc::new(j));
                                    Aim::Fuse(u.id.clone())
                                }
                                None => Aim::Shun(u.id.clone()),
                            },
                            Meet::Stack(_) => match rules::stack(&u.data, &me.data) {
                                Some(j) => {
                                    joined = Some(Arc::new([j.clone(), j]));
                                    Aim::Stack(u.id.clone())
                                }
                                None => Aim::Shun(u.id.clone()),
                            },
                            _ => Aim::Shun(u.id.clone()),
                        },
                        // Above an empty place there is nothing to stack on. An offer
                        // released on our side belongs in the row just as it does below.
                        None if shop => self.row_aim(me, p),
                        None => Aim::Home,
                    }
                } else {
                    self.row_aim(me, p)
                }
            }
            Some(Held::Tile(id, key, _)) => {
                let Some(u) = self.unit(id) else { return };
                if key == "r" {
                    let root = u.at.x + self.loft(u) + b.cell(&u.data, [0, 0]);
                    let reach = if self.aim == Aim::Swap { 0.75 } else { 0.55 } * b.g.rest;
                    if (root - p).length() < reach { Aim::Swap } else { Aim::Home }
                } else if let (Some(l), true) = (&self.lift, u.tile(key).is_some_and(|t| t.loose)) {
                    let mut best: Option<(f32, usize)> = None;
                    for (i, x) in l.places.iter().enumerate() {
                        let mine = self.aim == Aim::Put(i);
                        let d = (self.place_at(u, x) - p).length() / (b.g.rest * self.span(u)) - if mine { 0.1 } else { 0. };
                        if d < 0.62 && best.is_none_or(|b| d < b.0) {
                            best = Some((d, i));
                        }
                    }
                    best.map_or(Aim::Home, |b| Aim::Put(b.1))
                } else {
                    Aim::Home
                }
            }
        };
        if aim != self.aim {
            if joined.is_some() || !matches!(aim, Aim::Fuse(_) | Aim::Stack(_)) {
                self.joined = joined;
            }
            self.aim = aim;
            self.aimed = self.t;
            self.refresh(false);
        }
    }
    fn row_aim(&self, me: &Unit, p: Pos2) -> Aim {
        if self.puzzle.is_none() && p.x >= W * 0.5 + 10. || !me.ours() && !self.rich() {
            return Aim::Home;
        }
        let b = self.b;
        let z = b.g.rest / 72.;
        let others: Vec<f32> = self.row().iter().filter(|u| u.id != me.id).map(|u| b.wide(&u.data)).collect();
        if others.len() >= data().team_size && me.benched() {
            // No room: it takes somebody's place.
            let near = |u: &&Unit| (self.places().iter().find(|x| x.0 == u.id).map_or(u.at.x.x, |x| x.1.x) - p.x).abs();
            let row = self.row();
            let r = (0..row.len()).min_by(|i, j| near(&row[*i]).total_cmp(&near(&row[*j]))).unwrap_or(0);
            Aim::Slot(r)
        } else if others.len() >= data().team_size {
            // Nobody makes way for an offer, but it may wait.
            (0..self.run.bench.len()).find(|i| self.seated(*i) && self.on_bench(*i).is_none()).map_or(Aim::Full, Aim::Bench)
        } else {
            let mine = b.wide(&me.data);
            let mut best = (1e9, 0);
            for r in 0..=others.len() {
                let mut w = others.clone();
                w.insert(r, mine);
                let centers = self.puzzle.map_or_else(||b.row(&w), |l|l.centers(Home::Row(0),&w));
                let d = (centers[r].x - p.x).abs() - if self.aim == Aim::Slot(r) { 24. * z } else { 0. };
                if d < best.0 {
                    best = (d, r);
                }
            }
            Aim::Slot(best.1)
        }
    }
    /// The slot of the bench under the hand, if it can take what the hand holds.
    fn bench_under(&self, p: Pos2, me: &Unit) -> Option<usize> {
        if !me.ours() && !self.rich() {
            return None;
        }
        let last = (0..self.run.bench.len()).rev().find(|i| self.seated(*i));
        (0..self.run.bench.len()).filter(|i| self.seated(*i)).find(|i| {
            let c = self.seat(*i);
            let near = if self.aim == Aim::Bench(*i) { 10. } else { 0. };
            let taken = self.on_bench(*i).filter(|u| u.id != me.id);
            // Whoever stands there keeps its stars for itself: only the ground under them is the slot.
            let top = if taken.is_some() { self.b.g.r * 1.1 * WAITS } else { 200. };
            let half = self.seat_wide(*i) * 0.5 + near;
            let left = if Some(*i) == last { -99. } else { c.x - half };
            p.x > left && p.x < c.x + half && p.y > c.y - top - near && (me.ours() || taken.is_none())
        })
    }
    /// Every place the ability could go, from the rules.
    fn pull_out(&self, id: &str, key: &str) -> Option<Lift> {
        let u = &*self.unit(id)?.data;
        let node: u32 = key.parse().ok()?;
        let bare = rules::without(u, node)?;
        let mut places = vec![];
        let who = |r: &ShopUnit| r.nodes.iter().find(|n| n.key == key).map(|n| (n.who.clone(), n.foe, n.whom.clone()));
        for a in bare.arrows.iter().filter(|a| a.free) {
            let to = To::Arrow { from: a.from.parse().ok(), dir: side(&a.dir) };
            let Some(r) = rules::shift(u, node, to) else { continue };
            let Some((who, foe, whom)) = who(&r) else { continue };
            let shared = bare.arrows.iter().filter(|o| o.free && o.at == a.at).count() > 1;
            places.push(Place { whom, cell: a.at, lean: if shared { -dir(&a.dir) * 0.23 } else { Vec2::ZERO }, parent: a.from.clone(), before: false, who, foe, to, unit: r });
        }
        for (n, s) in bare.nodes.iter().zip(&bare.spots) {
            let to = To::Before(n.key.parse().ok()?);
            let Some(r) = rules::shift(u, node, to) else { continue };
            let Some((who, foe, whom)) = who(&r) else { continue };
            places.push(Place { whom, cell: *s, lean: -dir(&n.dir) * 0.5, parent: n.key.clone(), before: true, who, foe, to, unit: r });
        }
        if let Some(layout) = self.puzzle {
            let unit = self.index(id)?;
            places.retain(|p| layout.policy.allows(&self.run, &Action::MoveAbility { unit, key: node, to: p.to }));
        }
        Some(Lift { bare, places })
    }
    pub fn decision_at(&self, seal: bool) -> Option<Pos2> {
        let m = self.open()?;
        Some(self.unit(&m.into)?.at.x + self.b.decision(seal))
    }
    fn decision_under(&self, p: Pos2) -> Option<bool> {
        [false, true].into_iter().find(|&seal| {
            self.decision_at(seal).is_some_and(|s| s.distance(p) < self.b.g.rest * 0.53)
        })
    }
    /// New offers, for a coin.
    pub fn reroll(&mut self) {
        if self.puzzle.is_some() { return; }
        if self.held.is_some() || self.tap_node.is_some() || self.merge.is_some() || self.fight.is_some() || self.run.over {
            return;
        }
        // The next offers depend on private RNG. Wait for the server.
        if self.guest && self.run.gold >= data().reroll {
            super::page::guestSend(&serde_json::to_string(&Action::Reroll).unwrap());
            return;
        }
        if self.act(Action::Reroll) {
            self.rolls += 1.;
            self.rolled = self.t;
            self.say("roll", 1., 0., self.b.roll().x);
            self.sync();
        } else {
            self.short = self.t;
            self.say("no", 0.7, 0., self.b.roll().x);
        }
    }
    /// To the fight.
    pub fn go(&mut self) {
        if self.puzzle.is_some_and(|p| !p.policy.allows(&self.run,&Action::StartFight)) {return;}
        if self.held.is_some() || self.tap_node.is_some() || self.fight.is_some() || self.run.over {
            return;
        }
        if let Some(m) = &mut self.merge {
            m.nudge = self.t;
            m.reach = self.b.start();
            return;
        }
        // An empty row may only go when nothing can be bought any more.
        if self.row().is_empty() && (self.rich() || self.units.iter().any(|u| u.benched())) {
            return;
        }
        if self.guest {
            super::page::guestSend(&serde_json::to_string(&Action::StartFight).unwrap());
        }
        self.fight = Some(self.t);
        self.say("go", 1., 0., W * 0.5);
        self.hover = None;
        self.note("fight");
    }
    fn press(&mut self) {
        let p = self.hand.at;
        self.grip = p;
        self.moved = false;
        self.tap_field = false;
        self.tap_node = None;
        self.pressed_decision = None;
        self.refused = None;
        // The standalone player edits starting positions through its sandbox only.
        if self.fight.is_some() || self.replay.is_some() {
            return;
        }
        self.onward();
        if self.merge.is_some() {
            // A tap that only skipped the whirl never presses a still invisible button.
            if self.open().is_none() {
                self.hurry();
            } else {
                self.press_open(p);
            }
            return;
        }
        if let Some(layout) = self.puzzle {
            if layout.fight().contains(p) { return; }
        } else if (p - self.b.roll()).length() < 36. {
            self.reroll();
            return;
        }
        if self.puzzle.is_none() && (p - self.b.start()).length() < 50. {
            self.go();
            return;
        }
        let Some(h) = self.under(p) else {
            // Reserve taps for the dots, away from the tower, lives, purse and bench.
            self.tap_field = !self.over() && self.b.shelf.is_none()
                && p.y > 44. && p.y < self.b.floor_y() && p.x > 40.
                && !(0..self.run.bench.len()).any(|i| self.seated(i) && (p - self.seat(i)).length() < self.b.g.r);
            return;
        };
        if let Some(layout) = self.puzzle {
            let home = self.unit(h.unit()).unwrap().home;
            let movable = layout.policy.actions(data(), &self.run).iter().any(|a| match (&h, home, a) {
                (Held::Unit(..), Home::Offer(i), Action::Buy { offer, .. } | Action::BuyAndStack { offer, .. }) => i == *offer,
                (Held::Unit(..), Home::Row(i), Action::Reorder { from, .. } | Action::Fuse { from, .. }) => i == *from,
                (Held::Tile(_, k, _), Home::Row(i), Action::MoveAbility { unit, key, .. }) => i == *unit && k.parse() == Ok(*key),
                _ => false,
            });
            if !movable { return; }
        }
        let node = self.unit(h.unit()).is_some_and(|u| u.tiles.iter()
            .any(|x| x.burn.is_none() && (x.at.x - p).length() < x.size.x * 0.6));
        if node {
            self.tap_node = Some(h);
        } else {
            self.grab(h);
        }
    }
    fn grab(&mut self, h: Held) {
        self.sky = false;
        self.grabbed = self.t;
        self.aimed = self.t;
        self.hover = None;
        self.aim = Aim::Home;
        self.lift = None;
        self.joined = None;
        self.say("grab", 0.7, if matches!(h, Held::Tile(..)) { 7. } else { 0. }, self.hand.at.x);
        match &h {
            Held::Unit(id, _) => {
                let u = self.unit_mut(id).unwrap();
                let (x, m) = (u.at.x.x, u.mass());
                u.squash.v -= 3.;
                // The floor springs up once the weight is off it.
                self.thump(x, -150. * m);
            }
            Held::Tile(id, key, _) => {
                if key != "r" {
                    self.lift = self.pull_out(id, key).map(Arc::new);
                }
                if let Some(x) = self.unit_mut(id).and_then(|u| u.tiles.iter_mut().find(|t| t.key == *key)) {
                    x.heat = 1.;
                }
            }
        }
        let h = match h {
            // On the bench it is smaller than it will be in the hand.
            Held::Unit(id, g) => {
                let k = self.unit(&id).map_or(1., |u| u.size.x.max(0.3));
                Held::Unit(id, g / k)
            }
            h => h,
        };
        self.held = Some(h);
        if let Some(layout) = self.puzzle {
            self.meets.clear();
            if let Some(me) = self.held_unit().and_then(|h| self.unit(h)) {
                let row = self.row();
                self.meets = layout.policy.actions(data(), &self.run).into_iter().filter_map(|a| {
                    let i = match (me.home, a) {
                        (Home::Offer(i), Action::BuyAndStack { offer, into }) if i == offer => into,
                        (Home::Row(i), Action::Fuse { from, into }) if i == from => into,
                        _ => return None,
                    };
                    Some((row[i].id.clone(), rules::meet(&row[i].data, &me.data)))
                }).collect();
            }
            return;
        }
        self.meets = match self.held_unit().and_then(|h| self.unit(h)) {
            Some(me) => self.units.iter().filter(|u| u.ours() && u.id != me.id).map(|u| (u.id.clone(), rules::meet(&u.data, &me.data))).collect(),
            None => vec![],
        };
    }
    /// What would happen between the unit in the hand and this one of ours.
    pub fn meet(&self, id: &str) -> Option<Meet> {
        self.held_unit()?;
        self.meets.iter().find(|m| m.0 == id).map(|m| m.1)
    }
    /// Why what the hand holds is not taken, and for a moment longer why it was not.
    pub fn why(&self) -> Option<Refusal> {
        let guest = || self.held_unit().map(String::from);
        match &self.aim {
            Aim::Shun(id) => Some(Refusal { host: Some(id.clone()), guest: guest()?, what: Some(self.meet(id)?), at: None, since: self.aimed }),
            Aim::Full => Some(Refusal { host: None, guest: guest()?, what: None, at: None, since: self.aimed }),
            _ => self.refused.clone().filter(|r| self.held.is_none() && self.fight.is_none() && self.t - r.since < REASON),
        }
    }
    /// A press never waits for the whirl: it is over, and the press counts.
    fn hurry(&mut self) {
        let t = self.t;
        let Some(m) = self.merge.as_mut().filter(|m| m.open.is_none()) else { return };
        let landed = t - m.t >= FALL;
        m.t = t - WHIRL;
        m.open = Some(t);
        let into = m.into.clone();
        let u = self.unit_mut(&into).unwrap();
        if !landed {
            (u.p.v, u.hp.v) = (u.data.p, u.data.hp);
            (u.p.hit, u.hp.hit) = (t, t);
            u.squash.v += 9.;
        }
        self.note("open");
    }
    /// While a fusion is open only that unit answers. Reaching for anything else rings its seal, nothing more.
    fn press_open(&mut self, p: Pos2) {
        let t = self.t;
        let Some(m) = self.open() else { return };
        let into = m.into.clone();
        self.pressed_decision = self.decision_under(p);
        if self.pressed_decision.is_some() {
            return;
        }
        if self.puzzle.is_some() { return; }
        match self.under(p) {
            Some(Held::Tile(id, k, g)) if id == into => self.grab(Held::Tile(id, k, g)),
            _ => {
                let what = self.under(p);
                if what.is_none() && (p - self.b.roll()).length() > 36. && (p - self.b.start()).length() > 50. {
                    return;
                }
                if let Some(u) = what.and_then(|w| self.unit_mut(w.unit())) {
                    u.squash.v -= 2.;
                }
                let m = self.merge.as_mut().unwrap();
                m.nudge = t;
                m.reach = p;
            }
        }
    }
    fn swap(&mut self) {
        let t = self.t;
        if self.merge.is_none() {
            return;
        }
        if !self.act(Action::SwapTrigger) {
            self.merge.as_mut().unwrap().nudge = t;
            return;
        }
        let ways = self.open_ways();
        let m = self.merge.as_mut().unwrap();
        m.ways = ways;
        m.swapped = t;
        let d = m.ways[0].clone();
        let into = m.into.clone();
        let rest = self.b.g.rest;
        let u = self.unit_mut(&into).unwrap();
        // They swing around each other into each other's place.
        for x in &mut u.tiles {
            match x.key.as_str() {
                "t" => {
                    x.key = "r".into();
                    x.kind = Kind::Rival;
                    x.at.v += vec2(-9., 3.) * rest;
                }
                "r" => {
                    x.key = "t".into();
                    x.kind = Kind::Trigger;
                    x.at.v += vec2(8., -4.) * rest;
                    x.heat = 1.;
                }
                _ => {}
            }
        }
        u.become_(&d);
        let at = u.root().at.x;
        self.wave(at, 2.4);
        self.say("swap", 1., 0., at.x);
        self.sync();
    }
    /// The open fusion as the run has it: now, and under the other trigger.
    fn open_ways(&self) -> [ShopUnit; 2] {
        let f = self.run.fusion.as_ref().expect("open fusion");
        [rules::view(self.run.at(f.unit).expect("its unit")), rules::view(&f.other)]
    }
    fn cancel_fusion(&mut self) {
        if self.open().is_none() || !self.act(Action::Cancel) {
            return;
        }
        let m = self.merge.take().unwrap();
        self.held = None;
        self.hover = None;
        self.near = None;
        // The fused portrait owns both sets of tiles, possibly rearranged.
        // Rebuild both from the engine snapshot, including the original bench.
        let at = self.unit(&m.into).unwrap().at.x;
        self.units.retain(|u| u.id != m.into);
        self.sync();
        for id in [&m.into, &m.ghost.id] {
            let u = self.unit_mut(id).unwrap();
            let shift = at - u.at.x;
            u.at = Spring::at(at);
            u.air = false;
            for x in &mut u.tiles {
                x.at = Spring::at(x.at.x + shift);
            }
            u.p.at.x += shift;
            u.hp.at.x += shift;
        }
    }
    fn seal(&mut self) {
        let t = self.t;
        if self.merge.is_none() || !self.act(Action::Seal) {
            return;
        }
        let m = self.merge.take().unwrap();
        self.held = None;
        self.hover = None;
        if self.best.unit == m.ghost.id {
            self.best.unit = m.into.clone();
        }
        let only = m.ways[0].trigger == m.ways[1].trigger;
        let u = self.unit_mut(&m.into).unwrap();
        u.sealed = t;
        u.squash.v += 10.;
        for x in &mut u.tiles {
            if x.kind == Kind::Rival {
                x.burn = Some(t);
            } else {
                x.heat = 1.;
                x.at.v += vec2(0., -160.);
            }
        }
        let at = u.at.x;
        self.say("seal", 1., 0., at.x);
        self.wave(at, if only { 9. } else { 13. });
        self.thump(at.x, 420.);
        self.sync();
    }
    /// The hand opens. `lost`: not on purpose, so everything is as it was before it closed.
    fn release(&mut self, lost: bool) {
        if let Some(seal) = self.pressed_decision.take() {
            if !lost && self.decision_under(self.hand.at) == Some(seal) {
                if seal {
                    self.seal();
                } else {
                    self.cancel_fusion();
                }
            }
            return;
        }
        if lost {
            self.aim = Aim::Home;
        }
        self.refused = self.why().map(|r| Refusal { at: Some(self.hand.at), since: self.t, ..r });
        let poor = !lost && !self.rich() && !matches!(self.aim, Aim::Stack(_)) && self.held_unit().and_then(|h| self.unit(h)).is_some_and(|u| !u.ours()) && (self.hand.at.x < W * 0.5 + 10. || self.sky) && (self.hand.at - self.grip).length() > 40.;
        if self.refused.is_some() || poor {
            self.say("no", 0.7, 0., self.hand.at.x);
        }
        if poor {
            self.short = self.t;
        }
        let Some(held) = self.held.take() else { return };
        // A flick throws it, but never out of the room.
        let flung = |v: Vec2| vec2(v.x.clamp(-2600., 2600.), v.y.clamp(-700., 2600.));
        if let Some(u) = self.unit_mut(held.unit()) {
            u.at.v = flung(u.at.v);
            for x in &mut u.tiles {
                x.at.v = flung(x.at.v);
            }
        }
        let aim = std::mem::replace(&mut self.aim, Aim::Home);
        let still = !lost && !self.moved;
        self.aimed = self.t;
        let lift = self.lift.take();
        let joined = self.joined.take();
        if let Held::Tile(id, key, _) = &held {
            if let Some(x) = self.unit_mut(id).and_then(|u| u.tiles.iter_mut().find(|t| t.key == *key)) {
                x.loose = false;
            }
        }
        let aim = if self.puzzle.is_some() && still && self.unit(held.unit()).is_some_and(|u| !u.ours()) {
            match self.meets.first() {
                Some((host, Meet::Stack(_))) => Aim::Stack(host.clone()),
                _ => Aim::Slot(self.run.team.len()),
            }
        } else { aim };
        match (held, aim) {
            // A click on an offer keeps it for later.
            (Held::Unit(id, _), _) if self.puzzle.is_none() && still && self.unit(&id).is_some_and(|u| !u.ours()) => {
                if let Some((Home::Offer(offer), was, x)) = self.unit(&id).map(|u| (u.home, u.frozen, u.at.x.x)) {
                    self.act(Action::Freeze { offer });
                    self.say(if was { "thaw" } else { "freeze" }, 1., 0., x);
                }
                self.sync();
            }
            (Held::Unit(id, _), Aim::Slot(r)) => {
                let u = self.unit_mut(&id).unwrap();
                u.air = true;
                let r = r.min(self.row().iter().filter(|u| u.id != id).count());
                match self.unit(&id).map(|u| u.home) {
                    Some(Home::Offer(offer)) => {
                        if self.act(Action::Buy { offer, place: r }) {
                            self.pay = Some(id.clone());
                            self.bought = true;
                            self.unit_mut(&id).unwrap().fresh = true;
                        }
                    }
                    Some(Home::Row(from)) if from != r => {
                        self.act(Action::Reorder { from, to: r });
                    }
                    Some(Home::Bench(i)) => {
                        self.act(Action::Reorder { from: BENCH + i, to: r });
                    }
                    _ => {}
                }
                self.sync();
            }
            (Held::Unit(id, _), Aim::Bench(i)) => {
                match self.unit(&id).map(|u| u.home) {
                    Some(Home::Offer(offer)) => {
                        if self.act(Action::Buy { offer, place: BENCH + i }) {
                            self.pay = Some(id.clone());
                            self.bought = true;
                        }
                    }
                    Some(Home::Row(_) | Home::Bench(_)) => {
                        let from = self.index(&id).unwrap();
                        self.act(Action::Reorder { from, to: BENCH + i });
                    }
                    _ => {}
                }
                let at = self.seat(i);
                self.say("land", 0.35, 5., at.x);
                self.sync();
            }
            (Held::Unit(id, _), Aim::Sell) => {
                if let Some(unit) = self.index(&id) {
                    self.earn = self.unit(&id).map(|u| u.at.x);
                    if self.act(Action::Sell { unit }) {
                        self.say("sell", 1., 0., W * 0.5);
                    }
                }
                self.sync();
            }
            (Held::Unit(id, _), Aim::Fuse(host)) => {
                if let (Some(j), Some(into)) = (joined, self.index(&host)) {
                    let Some(from) = self.index(&id) else { return };
                    let a = Action::Fuse { from, into };
                    if self.act(a) {
                        self.pay = Some(host.clone());
                        self.bought = true;
                        self.join(&id, &host, (*j).clone());
                    }
                }
            }
            (Held::Unit(id, _), Aim::Stack(host)) => {
                if let (Some(into), Some(me)) = (self.index(&host), self.unit(&id)) {
                    let node = match rules::meet(&self.unit(&host).unwrap().data, &me.data) {
                        Meet::Stack(k) => k.to_string(),
                        _ => return,
                    };
                    let a = match me.home {
                        Home::Offer(offer) => Action::BuyAndStack { offer, into },
                        Home::Row(from) => Action::Stack { from, into },
                        Home::Bench(i) => Action::Stack { from: BENCH + i, into },
                        Home::Foe(_) => return,
                    };
                    if self.act(a) {
                        self.pay = Some(host.clone());
                        self.bought = true;
                        if self.best.unit == id {
                            self.best.unit = host.clone();
                        }
                        self.grow(&id, &host, &node);
                    }
                }
            }
            (Held::Tile(id, key, _), Aim::Put(i)) => {
                let Some(p) = lift.as_ref().and_then(|l| l.places.get(i)) else { return };
                let Some(unit) = self.index(&id) else { return };
                let changed = self.unit(&id).unwrap().data.nodes != p.unit.nodes;
                if changed && !self.act(Action::MoveAbility { unit, key: key.parse().unwrap(), to: p.to }) {
                    return self.refresh(false);
                }
                let u = self.unit_mut(&id).unwrap();
                u.become_(&p.unit);
                for x in &mut u.tiles {
                    if x.key == key || p.before && x.key == p.parent {
                        x.heat = 1.;
                    }
                }
                let at = u.tile(&key).unwrap().at.x;
                if changed {
                    self.say("put", 1., 0., at.x);
                    self.wave(at, 2.6);
                }
                if self.merge.is_some() {
                    let ways = self.open_ways();
                    self.merge.as_mut().unwrap().ways = ways;
                }
                self.sync();
            }
            // A click on the other trigger, or a drag onto the active one.
            (Held::Tile(_, key, _), aim) if key == "r" && (still || aim == Aim::Swap) => self.swap(),
            _ => self.refresh(false),
        }
    }
    fn join(&mut self, id: &str, into: &str, ways: [ShopUnit; 2]) {
        let i = self.units.iter().position(|u| u.id == id && u.gone.is_none()).unwrap();
        let mut ghost = self.units.remove(i);
        let mut tiles = std::mem::take(&mut ghost.tiles);
        for x in tiles.iter_mut().filter(|x| x.key == "t") {
            x.key = "r".into();
            x.kind = Kind::Rival;
        }
        if ways[0].trigger == ways[1].trigger {
            tiles.retain(|x| x.kind == Kind::Ability);
        }
        let t = self.t;
        let b = self.b;
        let u = self.unit_mut(into).unwrap();
        let was = u.data.nodes.iter().chain(&ghost.data.nodes).map(|n| (n.key.clone(), n.whom.clone())).collect();
        u.tiles.extend(tiles);
        let center = u.at.x + b.middle(&ways[0]).0 - vec2(0., LOFT * b.g.rest * 0.6);
        let start = u.tiles.iter().map(|t| (t.key.clone(), t.at.x - center, t.size.x)).collect();
        u.become_(&ways[0]);
        self.merge = Some(Merge { t, into: into.into(), from: ghost.at.x, ghost, center, start, ways, open: None, swapped: -9., nudge: -9., reach: Pos2::ZERO, near: 0., was });
        self.sync();
    }
    /// The same ability twice: the visitor is gone, its level is in the other one.
    fn grow(&mut self, id: &str, into: &str, node: &str) {
        let t = self.t;
        let Some(i) = self.units.iter().position(|u| u.id == id) else { return };
        self.units.remove(i);
        self.sync();
        let u = self.unit_mut(into).unwrap();
        u.squash.v += 8.;
        let mut at = u.at.x;
        if let Some(x) = u.tiles.iter_mut().find(|x| x.key == node) {
            x.heat = 1.;
            at = x.at.x;
        }
        self.wave(at, 5.);
        self.say("stack", 1., 0., at.x);
        if let Some(u) = self.unit_mut(into) {
            u.grown = (node.into(), t);
        }
    }

    /// The fight is on: what is left of the shop drops away, the enemies walk in to where it wants them.
    pub fn enter(&mut self, show: &Show, foes: &[arena_alchemy::Unit]) {
        let t = self.t;
        for (i, u) in foes.iter().enumerate() {
            if self.puzzle.is_some() { continue; }
            let d = ShopUnit { id: format!("B{}", i + 1), ..rules::view_in(self.replay.as_deref().unwrap_or_else(|| data()), u) };
            self.spawn(&d, Home::Foe(i), pos2(W + 150. + 190. * i as f32, self.b.g.unit_y), 0.);
            self.units.last_mut().unwrap().air = false;
        }
        for u in self.units.iter_mut().filter(|u| matches!(u.home, Home::Offer(_)) && u.gone.is_none()) {
            u.gone = Some(t);
        }
        let xs = |side: &str, n: usize| (0..n).map(|i| show.x(&format!("{side}{}", i + 1), 0.)).collect();
        self.entry = Some(Arc::new((show.geo_at(0.), [xs("A", self.row().len()), xs("B", foes.len())])));
        self.glide = Some((self.b.g, t, 0.7));
    }
    pub fn state(&self) -> serde_json::Value {
        let p = |p: Pos2| [p.x, p.y];
        let units = self.units.iter().filter(|u| u.gone.is_none()).map(|u| serde_json::json!({
            "id": u.id, "home": format!("{:?}", u.home), "there": self.there(u), "at": p(u.at.x), "size": u.size.x, "lum": u.lum, "frozen": u.frozen, "data": u.data.raw, "sky": p(u.at.x + self.b.middle(&u.data).0 * self.span(u) + self.loft(u)),
            "tiles": u.tiles.iter().map(|x| serde_json::json!({"key": x.key, "at": p(x.at.x), "loose": x.loose})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>();
        let legal = self.puzzle.map_or_else(|| self.run.legal_actions(data()), |p| p.policy.actions(data(), &self.run));
        serde_json::json!({
            "t": self.t, "gold": self.face.gold, "lives": self.face.lives, "floor": self.face.floor, "over": self.run.over, "won": self.run.won,
            // Where the ability in the hand could go, as the rules name it.
            "tos": self.lift.as_ref().map(|l| l.places.iter().map(|p| serde_json::json!(p.to)).collect::<Vec<_>>()),
            "whom": self.lift.as_ref().map(|l| l.places.iter().map(|p| p.whom.clone()).collect::<Vec<_>>()), "fight": self.fight.is_some(), "held": self.held.as_ref().map(|h| format!("{h:?}")), "aim": format!("{:?}", self.aim),
            "roll": p(self.b.roll()), "start": p(self.b.start()), "coins": p(self.b.coins()), "bench": (0..self.run.bench.len()).map(|i| self.seated(i).then(|| p(self.seat(i)))).collect::<Vec<_>>(), "seal": self.decision_at(true).map(p), "cancel": self.decision_at(false).map(p), "merge": self.merge.as_ref().map(|m| &m.into), "open": self.open().is_some(),
            "scale": self.scale.x, "links": self.links.len(), "ropes": self.ropes.iter().filter(|r| r.real).map(|r| r.k).collect::<Vec<_>>(),
            "log": self.deeds, "last": self.log.last(), "legal": legal,
            "places": self.lift.as_ref().and_then(|l| self.held.as_ref().and_then(|h| self.unit(h.unit())).map(|u| l.places.iter().map(|x| p(self.place_at(u, x))).collect::<Vec<_>>())),
            "units": units,
        })
    }
    fn ends(&mut self, outcome: Outcome) {
        self.result = Some((outcome, self.t));
        self.path.push(outcome);
        self.risen = 0.;
        self.hold = self.t + Self::pause(outcome == Outcome::Win);
        if self.run.lives > self.face.lives {
            self.healed = self.t;
        }
    }
    /// There was no fight to see.
    pub fn back(&mut self, outcome: Outcome) {
        self.ends(outcome);
        self.fight = None;
        self.sync();
    }
    /// Back from the fight: everyone walks home from where it left them.
    pub fn leave(&mut self, show: &Show, tau: f32, outcome: Outcome) {
        self.ends(outcome);
        let over = self.run.over;
        self.units.retain(|u| u.row() || u.benched() && !over);
        self.fight = None;
        self.entry = None;
        self.waves.clear();
        let g = show.geo_at(tau);
        // From the fight's sizes back to its own.
        self.scale = Dial::at((g.r / Geo::BASE.r).min(MAX));
        self.b.g = g;
        self.glide = Some((g, self.t, 0.7));
        let b = self.b;
        for u in &mut self.units {
            let Home::Row(i) = u.home else { continue };
            let l = &show.lives[&format!("A{}", i + 1)];
            let up = l.at(tau).dead.is_none();
            let at = if up { pos2(show.x(&format!("A{}", i + 1), tau), g.unit_y) } else { pos2(W * 0.5 - 130. - 110. * i as f32, -220. - 90. * i as f32) };
            u.at = Spring::at(at);
            u.air = !up;
            u.lum = if up { 1. } else { 0. };
            if !up {
                // First the moment, then they come back, one after another.
                u.born = self.t + if outcome == Outcome::Win { 0.5 } else { 0.8 } + 0.07 * i as f32;
            }
            for x in b.goals(&u.data, &u.data) {
                if let Some(o) = u.tiles.iter_mut().find(|o| o.key == x.key) {
                    o.at = Spring::at(at + x.off);
                    o.size = Dial::at(x.size);
                }
            }
            u.p.at = Spring::at(at + b.stat(false));
            u.hp.at = Spring::at(at + b.stat(true));
        }
        self.ropes.clear();
        self.sync();
    }
    fn watch(&mut self) {
        // A node answers at once.
        let p = self.hand.at;
        let t = self.t;
        let mut now = None;
        let whirl = self.merge.as_ref().is_some_and(|m| m.open.is_none());
        let crowned = self.over() && self.run.won;
        // While a reason is being read nothing else speaks.
        if self.held.is_none() && self.fight.is_none() && !whirl && !self.hand.down && !crowned && self.why().is_none() && self.decision_under(p).is_none() {
            let mut best = 1e9;
            for u in self.units.iter().filter(|u| self.there(u)) {
                for x in u.tiles.iter().filter(|x| x.burn.is_none()) {
                    let d = (x.at.x - p).length();
                    if d < x.size.x * 0.58 && d < best {
                        best = d;
                        now = Some((u.id.clone(), x.key.clone()));
                    }
                }
            }
            if now.is_none() {
                now = self.units.iter().filter(|u| self.there(u) && !u.air).find(|u| (u.at.x - p).length() < self.b.g.r * 1.05 * if u.benched() { u.size.x } else { 1. }).map(|u| (u.id.clone(), String::new()));
            }
        }
        match (&now, &mut self.near) {
            (Some(n), Some(o)) if n.0 == o.0 && n.1 == o.1 => {}
            _ => self.near = now.clone().map(|n| (n.0, n.1, t)),
        }
        // A whole unit takes a little longer than one of its parts.
        let ripe = self.near.as_ref().filter(|n| t - n.2 >= if n.1.is_empty() { 0.3 } else { 0. });
        match (&mut self.hover, ripe) {
            (Some(h), Some(n)) if h.unit == n.0 && h.tile == n.1 => h.until = t,
            (h, Some(n)) => {
                let first = h.as_ref().filter(|h| h.unit == n.0).map_or(t, |h| h.first);
                *h = Some(Hover { unit: n.0.clone(), tile: n.1.clone(), since: t, until: t, first });
            }
            (Some(h), None) if t - h.until > 0.16 || self.held.is_some() => self.hover = None,
            _ => {}
        }
    }
    /// What the hand rests on right now.
    pub fn looks(&self) -> Option<&Hover> {
        self.hover.as_ref().filter(|h| self.t - h.until < 0.1)
    }

    pub fn arrange(&mut self, layout: super::puzzles::Layout) {
        self.puzzle = Some(layout);
        self.b.g = layout.geometry(self);
        let b = self.b;
        let mut places = self.places();
        places.extend(layout.fixed(self));
        for (id, at) in places {
            let u = self.unit_mut(&id).unwrap();
            u.air = false;
            u.at = Spring::at(at);
            u.p.at = Spring::at(at + b.stat(false));
            u.hp.at = Spring::at(at + b.stat(true));
            for (tile, g) in u.tiles.iter_mut().zip(b.goals(&u.data, &u.data)) {
                tile.at = Spring::at(at + g.off);
                tile.size = Dial::at(g.size);
            }
        }
        self.refresh(true);
    }
    pub fn cancel_hand(&mut self) {
        self.tap_field = false;
        self.tap_node = None;
        self.release(true);
        self.hand = Hand { at:pos2(-999.,-999.), ..Default::default() };
        self.hover = None;
        self.near = None;
    }
    pub fn step(&mut self, hand: Hand) {
        self.t += DT;
        let t = self.t;
        let was = self.hand.down;
        let v = (hand.at - self.hand.at).length() / DT;
        ease(&mut self.pace, v.min(3000.), 40.);
        self.hand = hand;
        if self.held.as_ref().is_some_and(|h| self.unit(h.unit()).is_none()) {
            self.held = None;
            self.aim = Aim::Home;
            self.refresh(true);
        }
        if was && !self.moved && hand.at.distance(self.grip) >= DRAG_DISTANCE {
            self.moved = true;
            if let Some(h) = self.tap_node.take().filter(|h| !hand.lost && self.unit(h.unit()).is_some()) {
                self.grab(h);
            }
        }
        if self.held.is_some() {
            self.aim();
        }
        if hand.down && !was {
            self.press();
            if self.held.is_some() {
                self.aim();
            }
        } else if !hand.down && was {
            // Off the board there is nothing to let go onto.
            let board = Rect::from_min_size(Pos2::ZERO, self.puzzle.map_or(vec2(W,720.),|p|p.size));
            let lost = hand.lost || !board.contains(hand.at);
            if self.tap_field && !lost && !self.moved && self.fight.is_none() && self.under(hand.at).is_none() {
                self.wave(hand.at, 3.);
                self.say("step", 0.7, 0., hand.at.x);
            }
            self.tap_node = None;
            self.tap_field = false;
            if !lost && !self.moved && self.puzzle.is_some_and(|p|p.fight().contains(self.grip) && p.fight().contains(hand.at)) { self.go(); }
            self.release(lost);
        }
        self.watch();
        if self.b.shelf.is_some() {
            // The shelf only animates offers and their nodes, never shop actions.
            self.stats();
            self.bodies();
            self.stars();
            if self.units.iter().any(|u| u.row()) {
                self.pull_ropes();
                self.ground();
                self.puffs.retain(|p| t - p.t < 0.7);
            }
            return;
        }
        self.roll.pull(self.rolls, 1.9, 0.62);
        self.settle();
        let b = self.b;
        let free = on(self.held.is_none() && self.merge.is_none());
        snap(&mut self.near_roll, (1. - ramp((hand.at - b.roll()).length(), 30., 60.)) * free, 14.);
        let team = on(!self.row().is_empty());
        snap(&mut self.near_fight, (1. - ramp((hand.at - b.start()).length(), 40., 60.)) * free * team, 14.);
        ease(&mut self.shop, on(self.fight.is_none()), 6.);
        self.stats();
        for i in 0..self.seats.len() {
            let there = on(self.seated(i));
            ease(&mut self.seats[i], there, 9.);
        }
        self.bodies();
        self.merging();
        self.stars();
        self.pull_ropes();
        self.ground();
        self.purse();
        self.beats();
        self.puffs.retain(|p| t - p.t < 0.7);
        self.units.retain(|u| u.gone.is_none_or(|g| t - g < 0.4));
        for u in &mut self.units {
            u.tiles.retain(|x| x.burn.is_none_or(|b| t - b < 1.1));
        }
    }
    fn held_part(&self) -> Option<(String, String)> {
        match &self.held {
            Some(Held::Tile(u, k, _)) => Some((u.clone(), k.clone())),
            _ => None,
        }
    }
    /// The scale at which our row, the offers and the next enemies all have their room.
    fn fits(&self) -> f32 {
        if self.b.shelf.is_some() {
            return self.scale.x;
        }
        let mut row: Vec<Vec<[i32; 2]>> = self.row().iter().map(|u| u.data.spots.clone()).collect();
        if let (Some(id), Aim::Slot(_)) = (self.held_unit(), &self.aim) {
            if let Some(u) = self.unit(id).filter(|u| !u.row() && self.trade().is_none()) {
                row.push(u.data.spots.clone());
            }
        }
        if let Some(m) = &self.merge {
            // Room above for a shape that floats.
            row.push(m.ways[0].spots.iter().copied().chain([[0, 1]]).collect());
            if let Some(i) = self.index(&m.into).filter(|i| *i < BENCH) {
                row.swap_remove(i);
            }
        }
        // Who waits needs room behind them, in units of the table's own scale.
        let open = |u: &Unit| self.merge.as_ref().is_some_and(|m| m.into == u.id);
        let seats: Vec<Vec<[i32; 2]>> = (0..self.run.bench.len()).filter(|i| self.seated(*i) && !self.on_bench(*i).is_some_and(open))
            .map(|i| self.on_bench(i).map_or(vec![], |u| u.data.spots.clone())).collect();
        let behind = if self.over() || (0..self.run.bench.len()).all(|i| !self.seated(i)) { 0. } else { BEHIND };
        if self.over() {
            let room = if self.run.won { W - 120. } else { W - 400. };
            let k = room / row.iter().map(|s| score::width(&Geo::BASE, s, 1.)).sum::<f32>().max(1.);
            return k.min(Geo::high(row.iter().map(|v| v.as_slice()))).clamp(0.4, 1.18) * if self.run.won { 0.92 } else { 1. };
        }
        let foes: Vec<Vec<[i32; 2]>> = self.units.iter().filter(|u| u.foe() && u.gone.is_none()).map(|u| u.data.spots.clone()).collect();
        let half = W * 0.5 - Geo::BASE.gap;
        let fit = |dense: f32| {
            let g = Geo { rest: Geo::BASE.rest * dense, ..Geo::BASE };
            let wide = |v: &[Vec<[i32; 2]>]| v.iter().map(|s| score::width(&g, s, 1.)).sum::<f32>().max(1.);
            ((half - 26.) / (wide(&row) + if behind > 0. { behind + wide(&seats) * WAITS } else { 0. })).min((half - 60.) / ((g.r * 2. + g.pad) * self.run.offers.len().max(3) as f32)).min((half - 14.) / wide(&foes))
        };
        let k = fit(Geo::dense(fit(1.)));
        k.min(Geo::high(row.iter().chain(&foes).map(|v| v.as_slice()))).clamp(0.4, MAX)
    }
    /// The table shrinks a little for a longer row, as the fight does.
    fn settle(&mut self) {
        if self.puzzle.is_some() && self.entry.is_none() {return;}
        let want = if self.entry.is_some() {
            self.scale.x
        } else {
            self.fits()
        };
        let was = self.scale.x;
        self.scale.pull(want, 2.4, 0.95);
        if (self.scale.x - want).abs() < 1e-4 {
            self.scale = Dial::at(want);
        }
        let mut to = self.entry.as_ref().map_or_else(|| if self.over() { Geo::fit(self.scale.x) } else { Geo::shop(self.scale.x) }, |e| e.0);
        let up = if !self.over() { 0. } else if self.run.won { self.height() / self.path.len().max(1) as f32 } else { 0.34 * smooth(ramp(self.t, self.hold - 0.6, 0.6)) };
        if up > 0. {
            to = to.raised(118. * up);
        }
        if let Some((from, since, long)) = self.glide {
            let q = ramp(self.t, since, long);
            self.b.g = from.towards(&to, smooth(q));
            if q >= 1. {
                self.glide = None;
            }
        } else if self.scale.x != was || up > 0. {
            self.b.g = to;
        }
    }

    /// Where each unit of the row belongs right now, given what the hand is doing.
    pub fn places(&self) -> Vec<(String, Pos2)> {
        let mut row: Vec<(String, f32)> = self.row().iter().map(|u| (u.id.clone(), self.b.wide(&u.data))).collect();
        if let Some(id) = self.held_unit() {
            match &self.aim {
                Aim::Slot(r) => {
                    let w = self.unit(id).map_or(100., |u| self.b.wide(&u.data));
                    let out = self.trade().map(|t| t.0);
                    row.retain(|x| x.0 != id && Some(&x.0) != out.as_ref());
                    row.insert((*r).min(row.len()), (id.into(), w));
                }
                // Over another unit the gap stays open: whatever you aim at stands still.
                Aim::Sell => row.retain(|x| x.0 != id),
                Aim::Bench(_) => match (self.trade(), row.iter().position(|x| x.0 == id)) {
                    (Some((other, _)), Some(i)) => row[i] = (other.clone(), self.unit(&other).map_or(100., |u| self.b.wide(&u.data))),
                    // Its place stays open until it is let go, so that the bench does not move away from under the hand.
                    _ => {}
                },
                _ => {}
            }
        }
        if let Some(e) = &self.entry {
            return row.into_iter().zip(&e.1[0]).map(|(r, x)| (r.0, pos2(*x, self.b.g.unit_y))).collect();
        }
        if let Some(p) = self.puzzle {
            let at = p.centers(Home::Row(0), &row.iter().map(|r| r.1).collect::<Vec<_>>());
            return row.into_iter().zip(at).map(|(r,p)|(r.0,p)).collect();
        }
        let mut at = self.b.row(&row.iter().map(|r| r.1).collect::<Vec<_>>());
        if self.b.shelf.is_none() && self.run.over && self.fight.is_none() {
            // The whole stage is theirs.
            let by = row.iter().map(|r| r.1).sum::<f32>() * 0.5 + self.b.g.gap + if self.run.won { 0. } else { 90. };
            at.iter_mut().for_each(|p| p.x += by);
        }
        row.into_iter().zip(at).map(|(r, p)| (r.0, p)).collect()
    }
    fn bodies(&mut self) {
        let t = self.t;
        let b = self.b;
        let places = self.places();
        let seats: Vec<Pos2> = (0..self.run.bench.len()).map(|i| self.seat(i)).collect();
        let held = self.held_unit().map(|s| s.to_string());
        let aim = self.aim.clone();
        let hand = self.hand.at;
        let part = self.held_part();
        // Units of its own colour push it out of their sky.
        let mut shuns: Vec<(String, Pos2, f32)> = vec![];
        if held.is_some() {
            for u in self.units.iter().filter(|u| u.ours() && self.meet(&u.id).is_some_and(|m| !matches!(m, Meet::Fuse | Meet::Stack(_)))) {
                shuns.push((u.id.clone(), u.at.x + b.middle(&u.data).0 * self.span(u), (b.halo(&u.data) + b.g.r * 0.9) * self.span(u)));
            }
        }
        let grab = match &self.held {
            // Held by a star, the portrait swings up under the hand. Held by itself, it is where it was taken.
            Some(Held::Unit(id, g)) => {
                let far = g.length();
                let near = b.g.r * 0.7;
                let k = if far > b.g.r * 1.12 { mix(near / far, 1., (-(t - self.grabbed) * 14.).exp()) } else { 1. };
                *g * k * self.unit(id).map_or(1., |u| u.size.x)
            }
            _ => Vec2::ZERO,
        };
        let merge = self.merge.as_ref().map(|m| (m.into.clone(), t - m.t, m.open.is_some()));
        let floor = self.floor.clone();
        let floor_at = |x: f32| floor[(x / 10.).clamp(0., FLOOR as f32 - 1.) as usize];
        let fight = self.fight.is_some();
        let poor: Vec<String> = self.units.iter().filter(|u| matches!(u.home, Home::Offer(_)) && !self.affords(u)).map(|u| u.id.clone()).collect();
        let looked = self.looks().map(|h| h.unit.clone());
        let trade = self.trade();

        let foes: Vec<Pos2> = match &self.entry {
            Some(e) => e.1[1].iter().map(|x| pos2(*x, b.g.unit_y)).collect(),
            None => vec![],
        };
        let sky = smooth(ramp(b.g.unit_y - 30. - hand.y, 0., 130.));
        let mut hits = vec![];
        let fixed = self.puzzle.filter(|_| !fight).map(|layout| layout.fixed(self)).unwrap_or_default();
        let invites = self.puzzle.is_none() && !self.bought && self.held.is_none() && self.fight.is_none();
        for u in &mut self.units {
            let me = held.as_ref() == Some(&u.id) && u.gone.is_none();
            // Whoever makes way for the one in the hand already leans to its new place.
            let home = trade.as_ref().filter(|x| x.0 == u.id).map_or(u.home, |x| x.1);
            let bench = matches!(home, Home::Bench(_));
            let row = matches!(home, Home::Row(_)) || bench;
            let mut place = match home {
                Home::Row(_) => places.iter().find(|p| p.0 == u.id).map_or(u.at.x, |p| p.1),
                Home::Bench(i) => seats[i],
                Home::Offer(i) => b.offer(i),
                Home::Foe(i) => foes.get(i).copied().unwrap_or(u.at.x),
            };
            if let Some((_, at)) = fixed.iter().find(|f| f.0 == u.id) { place = *at; }
            place.y += floor_at(u.at.x.x);
            if t < u.born && u.air {
                continue;
            }
            if invites && matches!(u.home, Home::Offer(0)) {
                // Nothing bought yet: now and then the first one leans over to your side.
                let q = ((t - 1.6) / 2.6).fract() * 2.6;
                let k = (ramp(q, 0., 0.9) * PI).sin().powi(2) * on(t > 1.6);
                place += vec2(-26., -9.) * k;
                u.tilt.v -= 0.9 * k * DT * 60.;
            }
            u.lag += DT * u.frost;
            let shun = shuns.iter().find(|s| s.0 == u.id);
            if let (Some(s), false) = (shun, me) {
                let d = s.1 - (hand + grab);
                // Like poles: the hand does not give way, so this one does, the closer the harder.
                let k = (1. - ramp(d.length(), s.2 * 0.5, s.2 * 0.9)) * sky;
                place += d.normalized() * 40. * k + vec2((t * 31.).sin(), (t * 27.).cos()) * 2.2 * k;
            }
            let mut size = if bench && !merge.as_ref().is_some_and(|w| w.0 == u.id) {
                WAITS
            } else {
                1.
            };
            let m = u.mass();
            if me {
                // The hand has it: exactly there, in this very step. Everything else follows on springs.
                size = match aim {
                    Aim::Slot(_) => 0.8,
                    Aim::Bench(_) => WAITS * 0.9,
                    Aim::Fuse(_) | Aim::Stack(_) => 0.4,
                    Aim::Sell => 0.5,
                    _ => mix(1., 0.6, sky),
                };
                u.at.carry(hand + grab);
                u.air = true;
            } else if u.gone.is_some() {
                // The floor lets go of it.
                u.at.v.y += 5200. * DT;
                u.at.x.y += u.at.v.y * DT;
            } else if u.air && !bench && (u.at.x.y < place.y) && ((u.at.x.x - place.x).abs() < 90. || u.at.x.y < place.y - 200.) && !merge.as_ref().is_some_and(|w| w.0 == u.id) {
                // Free fall, drifting over its place.
                let w = TAU * 3.4;
                u.at.v.x += ((place.x - u.at.x.x) * w * w - u.at.v.x * 1.5 * w) * DT;
                u.at.v.y += 3900. * DT;
                u.at.x += u.at.v * DT;
                if u.at.x.y >= place.y {
                    u.at.x.y = place.y;
                    hits.push((u.at.x, u.at.v.y * m.sqrt() * if u.fresh { 1.7 } else { 1. }, u.foe() || u.fresh, row, m));
                    u.squash.v += (u.at.v.y * 0.0075 * m.sqrt()).min(11.) * if u.fresh { 1.25 } else { 1. };
                    u.fresh = false;
                    u.at.v.y *= -0.12;
                    u.air = false;
                }
            } else {
                u.air = false;
                // Whoever has to make room is quick about it.
                let hz = if held.is_some() && row { 5.2 } else { 3.3 };
                u.at.pull(place, hz / m.powf(0.25), if held.is_some() { 0.8 } else { 0.66 });
            }
            u.size.pull(size, 4.2, 0.7);
            u.squash.pull(0., 4.6, 0.3);
            let lean = if me { (u.at.v.x * 0.00042).clamp(-0.4, 0.4) } else { (u.at.v.x * 0.00022).clamp(-0.2, 0.2) };
            u.tilt.pull(lean, 3.4, 0.42);
            ease(&mut u.own, on(row || me && matches!(aim, Aim::Slot(_) | Aim::Bench(_) | Aim::Fuse(_) | Aim::Stack(_))), 11.);
            let merging = merge.as_ref().filter(|w| w.0 == u.id);
            let lum: f32 = if fight || me {
                1.
            } else if let Some((id, _)) = &part {
                if *id == u.id { 1. } else if row { 0.8 } else { 0.4 }
            } else if held.is_some() {
                if !row { 0.24 } else if shun.is_some() { 0.45 } else { 0.95 }
            } else if merge.is_some() {
                if merging.is_some() { 1. } else if row { 0.6 } else { 0.35 }
            } else if poor.contains(&u.id) {
                // Out of reach. Still there to read.
                if looked.as_ref() == Some(&u.id) { 0.75 } else { 0.42 }
            } else {
                1.
            };
            ease(&mut u.lum, lum, 9.);
            ease(&mut u.proven, on(u.data.raw.battles > 0), 3.);
            let could = held.is_some() && !me && row && u.gone.is_none() && shun.is_none();
            let caught = matches!(&aim, Aim::Fuse(x) | Aim::Stack(x) if *x == u.id);
            ease(&mut u.frost, on(u.frozen), 14.);
            let shoved = matches!(&aim, Aim::Shun(x) if *x == u.id || me);
            ease(&mut u.open, on(could), 9.);
            ease(&mut u.caught, on(caught), 12.);
            ease(&mut u.shun, on(shoved), 12.);
            ease(&mut u.apart, on(merging.is_some_and(|w| w.2)), 8.);
            // Sealed, it waits a moment for the other trigger to burn out from under it, then drops home.
            let burns = t - u.sealed < 0.36 && u.loft.x > 0.3;
            u.loft.pull(on(merging.is_some_and(|w| w.1 > WHIRL * 0.35) || burns), if merging.is_some() { 1.9 } else { 3.6 }, if merging.is_some() { 0.8 } else { 0.5 });
            let whirl = merging.is_some_and(|w| w.1 < WHIRL * BURST);
            let well: f32 = if me && matches!(aim, Aim::Shun(_)) { -0.5 } else if me { 1. } else if caught { 0.42 } else if shoved { -0.55 } else if could { 0.34 } else if whirl { 1.5 } else if merging.is_some() { 0.3 } else { 0. };
            let rate = if well.abs() > u.well.abs() { 7. } else { 10. };
            ease(&mut u.well, well, rate);
        }
        for (at, v, foe, row, m) in hits {
            self.say("land", (v / 1300.).clamp(0.15, 1.) * if row { 1. } else { 0.45 }, -3. * (m - 1.), at.x);
            if row {
                self.puffs.push(Wave { at: pos2(at.x, b.floor_y()), t, force: (v / 1000.).min(1.6) });
            }
            self.thump(at.x, v.min(1300.) * if foe { 0.42 } else { 0.3 });
            self.wave(pos2(at.x, b.floor_y()), (v * 0.0016).min(if foe { 8. } else { 2.2 }));
        }
    }
    /// The portrait of one falls into the other, and the two skies come to rest.
    fn merging(&mut self) {
        let t = self.t;
        let Some(mut m) = self.merge.take() else { return };
        let Some(to) = self.unit(&m.into).map(|u| u.at.x) else { return };
        if m.open.is_none() {
            // The row closes the gap under them meanwhile.
            m.center = to + self.b.middle(&m.ways[0]).0 - vec2(0., LOFT * self.b.g.rest * 0.6);
        }
        let q = (t - m.t) / FALL;
        if q < 1. {
            let q2 = q.powf(1.9);
            let d = to - m.from;
            m.ghost.at.x = mixp(m.from, to, q2) + d.normalized().rot90() * (q * PI).sin() * 58. * if d.x > 0. { 1. } else { -1. };
            m.ghost.size.x = mix(0.4, 0.62, q);
        } else if q - DT / FALL < 1. {
            self.wave(to, 3.5);
            self.thump(to.x, 330.);
            let u = self.unit_mut(&m.into).unwrap();
            u.squash.v += 9.;
            let (p, hp) = (u.data.p, u.data.hp);
            u.p.v = p;
            u.hp.v = hp;
            u.p.hit = t;
            u.hp.hit = t;
        }
        let q = (t - m.t) / WHIRL;
        if q >= BURST && q - DT / WHIRL < BURST {
            let two = m.ways[0].trigger != m.ways[1].trigger;
            self.wave(m.center, if two { 7. } else { 10. });
            self.say("fuse", 1., 0., m.center.x);
            for x in &mut self.unit_mut(&m.into).unwrap().tiles {
                x.heat = 1.;
            }
        }
        // Everything breathes in, then it waits.
        if q >= 1. && m.open.is_none() {
            m.open = Some(t);
            self.merge = Some(m);
            self.note("open");
            return;
        }
        let near = self.unit(&m.into).map_or(0., |u| 1. - ramp((u.at.x + self.b.decision(true) - self.hand.at).length(), self.b.g.rest * 0.4, self.b.g.rest * 0.35));
        ease(&mut m.near, near * on(m.open.is_some() && self.held.is_none()), 14.);
        self.merge = Some(m);
    }
    /// Numbers under the portrait. While a fusion is on offer the visitor's wait under the ones they will join.
    fn stats(&mut self) {
        let b = self.b;
        let catch = if let Aim::Fuse(u) | Aim::Stack(u) = &self.aim { self.unit(u).map(|u| u.at.x) } else { None };
        let me = self.held_unit().map(|s| s.to_string());
        let low = vec2(0., b.g.stat * 0.9);
        for u in &mut self.units {
            for right in [false, true] {
                let to = match catch {
                    Some(c) if me.as_ref() == Some(&u.id) => c + b.stat(right) + low,
                    _ => u.at.x + b.stat(right) * u.size.x,
                };
                let at = if right { &mut u.hp.at } else { &mut u.p.at };
                at.x += u.at.v * DT * if catch.is_some() { 0. } else { 0.85 };
                at.pull(to, 7., 0.75);
            }
        }
        let t = self.t;
        if let Some(mut m) = self.merge.take() {
            if let Some(u) = self.unit(&m.into) {
                let to = u.at.x;
                let q = ramp(t - m.t, 0.1, FALL - 0.1).powi(2);
                for (s, right) in [(&mut m.ghost.p, false), (&mut m.ghost.hp, true)] {
                    let end = to + b.stat(right);
                    s.at.x = mixp(end + low, end, q);
                }
            }
            self.merge = Some(m);
        }
    }

    fn stars(&mut self) {
        let t = self.t;
        let b = self.b;
        let held = self.held.clone();
        let aim = self.aim.clone();
        let hand = self.hand.at;
        let me = self.held_unit().map(|s| s.to_string());
        let mass = me.as_ref().and_then(|m| self.unit(m)).map(|u| (u.at.x - vec2(0., 20.), u.mass()));
        // The joined shape, while a constellation has caught something.
        let grows = match (&aim, me.as_ref().and_then(|m| self.unit(m))) {
            (Aim::Stack(into), Some(v)) => self.unit(into).and_then(|h| Some((v.data.nodes.first()?.key.clone(), h.tile(&self.stacks(into)?)?.at.x, h.at.x))),
            _ => None,
        };
        let host = match (&aim, &self.joined) {
            (Aim::Fuse(into), Some(j)) => self.unit(into).map(|u| (into.clone(), j.clone(), u.at.x, self.span(u))),
            _ => None,
        };
        let shapes: Vec<(Vec<Goal>, Vec2)> = self.units.iter().map(|u| {
            let now = self.shown(u);
            let goals = b.goals(now, if self.held_tile(&u.id).is_some() { &u.data } else { now });
            (goals, self.loft(u))
        }).collect();
        let merge = self.merge.clone();
        for (u, (mut goals, loft)) in self.units.iter_mut().zip(shapes) {
            let mine = me.as_ref() == Some(&u.id);
            let into = host.as_ref().filter(|j| mine || j.0 == u.id);
            if let (true, Some(j)) = (mine, into) {
                // Its abilities already fly to their new places, its trigger stays by its side.
                goals = b.goals(&j.1[0], &j.1[0]);
                goals.retain(|g| g.key != "t");
            }
            let onto = grows.as_ref().filter(|_| mine);
            if let Some((key, at, foot)) = onto {
                // On the same ability it lies right on top of it, a little to the side of its twin.
                goals = vec![Goal { key: key.clone(), off: *at - *foot + vec2(-1., -1.) * b.size() * 0.16, size: b.size() * 0.86 }];
                goals.push(Goal { key: "t".into(), off: u.at.x + vec2(0., -b.g.r * 0.78) - *foot, size: b.size() * 0.62 });
            }
            let root = into.map(|j| j.2).or(onto.map(|o| o.2)).unwrap_or(u.at.x) + loft;
            let whole = into.map_or(1., |j| j.3);
            let into = into.map(|_| ()).or(onto.map(|_| ()));
            let k = if into.is_some() { whole } else if u.benched() && !mine { u.size.x } else { 0.36 + 0.64 * u.size.x };
            let whirl = merge.as_ref().filter(|m| m.into == u.id && m.open.is_none());
            let rival = merge.as_ref().is_some_and(|m| m.into == u.id && m.ways[0].trigger != m.ways[1].trigger);
            if rival {
                goals.push(Goal { key: "r".into(), off: b.rival() - loft, size: b.size() * 0.86 });
            }
            if mine && into.is_some() {
                goals.push(Goal { key: "t".into(), off: u.at.x + vec2(0., -b.g.r * 0.78) - root, size: b.size() * 0.62 });
            }
            let swap = aim == Aim::Swap;
            let (uv, id, open, moving, caught) = (u.at.v, u.id.clone(), u.open, u.air, u.caught);
            for (i, x) in u.tiles.iter_mut().enumerate() {
                ease(&mut x.heat, 0., 3.2);
                if x.burn.is_some() {
                    x.at.v *= 1. - 2. * DT;
                    x.at.v.y -= 90. * DT;
                    x.at.x += x.at.v * DT;
                    continue;
                }
                let grip = match &held {
                    Some(Held::Tile(a, c, grab)) if *a == id && *c == x.key => Some(*grab),
                    _ => None,
                };
                let g = goals.iter().find(|g| g.key == x.key);
                let (off, gsize) = g.map_or((x.at.x - root, b.size()), |g| (g.off, g.size));
                if g.is_none() && grip.is_none() {
                    continue;
                }
                let mut to = root + off * k;
                let mut size = gsize * k;
                if let Some(m) = whirl {
                    // Two systems catch each other: in, around, and out into one shape.
                    let q = (t - m.t) / WHIRL;
                    let Some((_, from, s0)) = m.start.iter().find(|s| s.0 == x.key) else { continue };
                    let (turn, tight) = orbit(q);
                    let end = root + off - m.center;
                    let o = *from + (end - *from) * smooth(ramp(q, 0., 0.45));
                    let now = m.center + Rot2::from_angle(turn) * o * tight;
                    x.at.v = (now - x.at.x) / DT * 0.35;
                    x.at.x = now;
                    x.size = Dial::at(mix(*s0, gsize, smooth(q / 0.5)) * (0.42 + 0.58 * orbit(q).1));
                    continue;
                }
                if let Some(grab) = grip {
                    let p = hand + grab;
                    let home = if g.is_some() { to } else { p };
                    let pull = (p - home).length();
                    if x.kind == Kind::Ability && !x.loose && pull > 0.42 * b.g.rest * k {
                        // The link gives way.
                        x.loose = true;
                        x.heat = 1.;
                    }
                    x.at.carry(p);
                    x.size.pull(size * 1.06, 6., 0.6);
                    continue;
                }
                if swap && x.key == "t" {
                    // It makes way for the one that is coming.
                    to += (root + b.rival() - loft - to) * 0.45;
                    size *= 0.9;
                }
                if into.is_some() {
                    if mine && x.key != "t" {
                        // Drawn to its new place, held back by the hand.
                        to += (u.at.x - to) * 0.08 + Vec2::angled(t * 7. + i as f32) * 1.4;
                    } else {
                        to += Vec2::angled(t * 7. + 2. + i as f32) * 1.2 * caught;
                    }
                } else if let (Some((c, m)), true) = (mass, open > 0.01) {
                    // Everything loose leans towards the weight in the hand.
                    let d = c - to;
                    to += d.normalized() * 15. * open * m.sqrt() * (-(d.length() / 330.).powi(2)).exp();
                }
                // The further out, the longer it swings.
                let far = (-off.y / b.g.rest - 2.).max(0.) * 0.22 + (i as f32 * 0.05);
                let (hz, damp) = if mine { (4.6 / (1. + far), 0.5) } else if moving { (5. / (1. + far), 0.55) } else { (3.9 / (1. + 0.6 * far), 0.46) };
                // Carried along, with only part of the drag of open air.
                x.at.x += uv * DT * 0.55;
                x.at.pull(to, hz, damp);
                x.size.pull(size, 4.5, 0.6);
            }
        }
    }
    fn pull_ropes(&mut self) {
        let t = self.t;
        let cell = self.b.g.rest;
        let look = self.looks().map(|h| (h.unit.clone(), h.tile.clone()));
        let part = self.held_part();
        let carried = self.held_unit().map(|s| s.to_string());
        let into = self.merge.as_ref().map(|m| m.into.clone());
        let fight = self.fight.is_some();
        let won = self.over() && self.run.won;
        // Quiet while nobody asks. More of them, quieter each.
        let rest = mix(0.34, 0.24, ramp(self.links.len() as f32, 3., 6.));
        let mut ropes = std::mem::take(&mut self.ropes);
        ropes.retain_mut(|r| {
            let (Some(a), Some(b)) = (self.unit(&r.link.from), self.unit(&r.link.to)) else { return false };
            let Some(x) = a.tile(&r.link.node) else { return false };
            let tied = self.want.iter().any(|l| same(l, &r.link)) && !fight;
            r.step(t, tied, x, b.root(), cell * mix(0.36, 1., a.size.x.min(b.size.x)).min(1.));
            let touches = |u: &str| r.link.from == u || r.link.to == u;
            let asked = if let Some((u, k)) = &part {
                r.link.from == *u && r.link.node == *k
            } else if let Some(u) = &carried {
                touches(u)
            } else if let Some((u, k)) = &look {
                k == "t" && r.link.to == *u || r.link.from == *u && r.link.node == *k
            } else {
                into.as_deref().is_some_and(touches)
            };
            // What only may happen shows itself once the hand is on one of the two, and never as sure.
            let near = look.as_ref().map(|l| &l.0).or(part.as_ref().map(|p| &p.0)).or(carried.as_ref()).or(into.as_ref()).is_some_and(|u| touches(u));
            // Nobody is tied to someone who is still falling in from above.
            let high = b.at.x.y < self.b.g.unit_y - 240. || a.at.x.y < self.b.g.unit_y - 240.;
            let goal = if fight || high && !(carried.is_some() || into.is_some()) {
                0.
            } else if !tied && !r.real {
                // It falls where everyone can see it.
                if t - r.cut < 0.7 { 1. } else { 0. }
            } else if r.link.maybe {
                if asked { 0.4 } else if near { 0.3 } else { 0. }
            } else if asked {
                // Under a pointer the node and its card come first.
                if look.is_some() { 0.5 } else { 0.8 }
            } else if t - r.born < 1.2 || won {
                0.8
            } else {
                rest
            };
            let goal = if tied { goal } else { goal * 0.55 };
            let rate = if goal > r.k { 9. } else if fight { 7. } else { 3.2 };
            ease(&mut r.k, goal, rate);
            r.k > 0.004 || r.real || tied
        });
        self.ropes = ropes;
    }
    /// The floor is a tight skin. Weight dents it, landings ripple through it.
    fn ground(&mut self) {
        let mut press = vec![];
        let to = if matches!(self.aim, Aim::Slot(_)) { self.held_unit().and_then(|h| self.places().into_iter().find(|p| p.0 == h)).map(|p| p.1.x) } else { None };
        if let (Some(id), Some(to)) = (self.held_unit(), to) {
            let m = self.unit(id).map_or(1., |u| u.mass());
            if self.slot_k < 0.05 {
                self.slot = Dial::at(to);
            }
            self.slot.pull(to, 4.4, 0.7);
            press.push((self.slot.x, 5600. * m.sqrt() * self.slot_k));
            ease(&mut self.slot_k, 1., 11.);
        } else {
            ease(&mut self.slot_k, 0., 16.);
        }
        let y = self.floor.clone();
        let still = if self.fight.is_some_and(|f| self.t - f > 0.7) { 2.2 } else { 1. };
        for i in 1..FLOOR - 1 {
            let mut a = 4200. * (y[i - 1] - 2. * y[i] + y[i + 1]) - 240. * y[i] - 9. * still * self.fall[i];
            for (x, f) in &press {
                let d = (i as f32 * 10. - x) / 60.;
                a += f * (-d * d).exp();
            }
            self.fall[i] += a * DT;
            self.floor[i] += self.fall[i] * DT;
        }
    }
}
/// How far two joined systems have turned, and how tight they are.
pub fn orbit(q: f32) -> (f32, f32) {
    let turn = TAU * smooth(ramp(q, 0.06, BURST + 0.04)).powf(1.15);
    let tight = 1. - 0.62 * smooth(ramp(q, 0.05, BURST - 0.12)) * (1. - back(ramp(q, BURST - 0.02, 1.02 - BURST)));
    (turn, tight)
}
pub fn same(a: &Link, b: &Link) -> bool {
    a.from == b.from && a.to == b.to && a.node == b.node
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(t: &mut Table, to: Pos2, down: bool) {
        let from = t.hand.at;
        for i in 1..=20 {
            t.step(Hand { at: mixp(from, to, i as f32 / 20.), down, lost: false });
        }
    }
    /// One of ours stands on the table, and there is gold for more.
    fn table() -> Table {
        let tower = Tower::default();
        let mut run = Run::new(data(), &tower, 7);
        run.act(data(), &tower, Action::Buy { offer: 0, place: 0 }).unwrap();
        // More than floor 1 gives, so that another offer can be bought.
        run.gold = 9;
        let mut t = Table::new(run, tower);
        for _ in 0..120 {
            t.step(Hand { at: pos2(640., 300.), ..Default::default() });
        }
        t
    }
    fn grab(t: &mut Table, ours: bool, to: Pos2) {
        // Whatever still flies home lands first.
        for _ in 0..120 {
            t.step(Hand { lost: false, ..t.hand });
        }
        let at = t.units.iter().find(|u| if ours { u.row() } else { matches!(u.home, Home::Offer(_)) }).unwrap().at.x;
        moved(t, at, false);
        moved(t, at, true);
        moved(t, to, true);
        assert!(t.held.is_some());
    }
    fn stands(t: &Table) -> (u32, usize, usize) {
        (t.run.gold, t.run.team.len(), t.run.offers.iter().filter(|o| o.as_ref().is_some_and(|o| !o.frozen)).count())
    }
    #[test]
    fn replay_table_cannot_grab_ability_tiles() {
        let mut t = table();
        t.run.over = true;
        t.replay = Some(Box::new(data().clone()));
        let tile = t.row()[0].tiles.iter().find(|tile| tile.kind == Kind::Ability).unwrap();
        t.hand.at = tile.at.x;
        assert!(matches!(t.under(t.hand.at), Some(Held::Tile(..))));
        t.press();
        assert!(t.held.is_none());
    }
    #[test]
    fn a_hand_that_is_taken_away_changes_nothing() {
        for ours in [true, false] {
            let mut t = table();
            let was = stands(&t);
            let to = if ours { t.b.coins() } else { pos2(200., t.b.g.unit_y) };
            grab(&mut t, ours, to);
            assert!(if ours { t.aim == Aim::Sell } else { matches!(t.aim, Aim::Slot(_)) }, "{:?}", t.aim);
            t.step(Hand { at: to, down: false, lost: true });
            assert_eq!(stands(&t), was);
            assert!(t.held.is_none() && t.why().is_none());
            // The same with a hand that opens on purpose.
            grab(&mut t, ours, to);
            t.step(Hand { at: to, down: false, lost: false });
            assert_ne!(stands(&t), was);
        }
        // Nor does it count as the click that keeps an offer.
        let mut t = table();
        let was = stands(&t);
        let at = t.units.iter().find(|u| matches!(u.home, Home::Offer(_))).unwrap().at.x;
        grab(&mut t, false, at);
        t.step(Hand { at, down: false, lost: true });
        assert_eq!(stands(&t), was);
    }
    fn waits(t: &Table) -> Vec<Option<u32>> {
        t.run.bench.iter().map(|u| u.as_ref().map(|u| u.id)).collect()
    }
    fn drop(t: &mut Table, id: u32, to: Pos2) {
        for _ in 0..150 {
            t.step(Hand { lost: false, ..t.hand });
        }
        let at = t.unit(&id.to_string()).unwrap().at.x;
        moved(t, at, false);
        moved(t, at, true);
        moved(t, to, true);
        t.step(Hand { at: to, down: false, lost: false });
    }
    /// A table whose team is full.
    fn crowd() -> Table {
        let mut t = table();
        t.run.team = content_team(&t);
        t.sync();
        rest(&mut t);
        t
    }
    fn rest(t: &mut Table) {
        for _ in 0..400 {
            t.step(Hand { lost: false, ..t.hand });
        }
    }
    #[test]
    fn the_bench_is_there_for_a_full_team() {
        let t = table();
        assert!((0..2).all(|i| !t.seated(i)));
        let t = crowd();
        // One slot at a time, behind the last of the team and on the board.
        assert!(t.seated(0) && !t.seated(1));
        let last = t.row().iter().map(|u| u.at.x.x).fold(W, f32::min);
        assert!(t.seat(0).x < last - 40. && t.seat(0).x > 30., "{:?} {last}", t.seat(0));
    }
    #[test]
    fn the_bench_takes_gives_back_and_trades() {
        let mut t = crowd();
        let first = t.run.team[4].id;
        // Whatever is bought into a full team waits, wherever on our side it is let go.
        let offer = t.run.offers.iter().flatten().next().unwrap().unit.id;
        let gold = t.run.gold;
        let ground = pos2(300., t.b.g.unit_y);
        drop(&mut t, offer, ground);
        assert_eq!((waits(&t), t.run.gold, t.run.team.len()), (vec![Some(offer), None], gold - data().cost, 5));
        // Down from the row to the other slot: the team has room, and only whoever waits keeps a slot.
        rest(&mut t);
        assert!(t.seat(1).x > 30., "{:?}", t.seat(1));
        let to = t.seat(1);
        drop(&mut t, first, to);
        assert_eq!((waits(&t), t.run.team.len()), (vec![Some(offer), Some(first)], 4));
        let ground = pos2(300., t.b.g.unit_y);
        drop(&mut t, first, ground);
        assert_eq!((waits(&t), t.run.team.len()), (vec![Some(offer), None], 5));
        // The two change places.
        rest(&mut t);
        let to = t.seat(0);
        drop(&mut t, first, to);
        assert_eq!((waits(&t), t.run.team.iter().any(|u| u.id == offer)), (vec![Some(first), None], true));
        assert!(t.units.iter().all(|u| u.gone.is_some() || t.index(&u.id).is_none_or(|i| t.run.at(i).is_some_and(|x| x.id.to_string() == u.id))));
        // With nobody in the team there is no fight.
        t.run.team.clear();
        t.sync();
        t.go();
        assert!(t.fight.is_none());
    }
    #[test]
    fn a_full_team_trades_with_the_bench() {
        let mut t = table();
        let team = content_team(&t);
        t.run.team = team.clone();
        let mut extra = team[0].clone();
        extra.id = 990;
        extra.nodes[0].key = 990;
        t.run.bench[0] = Some(extra);
        t.sync();
        let to = t.b.row(&t.row().iter().map(|u| t.b.wide(&u.data)).collect::<Vec<_>>())[2];
        drop(&mut t, 990, to);
        assert_eq!(t.run.team.len(), data().team_size);
        assert!(t.run.team.iter().any(|u| u.id == 990) && waits(&t)[0].is_some_and(|x| x != 990));
    }
    fn content_team(t: &Table) -> Vec<arena_alchemy::Unit> {
        (0..data().team_size as u32).map(|i| {
            let mut u = t.run.team[0].clone();
            u.id = 900 + i;
            u.nodes[0].key = 900 + i;
            u
        }).collect()
    }
    #[test]
    fn matching_triggers_wait_for_a_deliberate_choice() {
        let mut t = table();
        let veteran = |id, name| arena_alchemy::Unit {
            battles: 1,
            ..arena_alchemy::make(data(), id, data().hero(name).unwrap())
        };
        t.run.team = vec![veteran(901, "Keeper"), veteran(902, "Coach")];
        t.best.unit = "902".into();
        t.sync();
        rest(&mut t);
        let before = serde_json::to_value(&t.run).unwrap();
        let join_pair = |t: &mut Table| {
            let host = t.unit("901").unwrap();
            let at = host.at.x + t.b.middle(&host.data).0;
            drop(t, 902, at);
            assert!(t.merge.is_some());
        };
        join_pair(&mut t);
        rest(&mut t);
        assert!(t.open().is_some() && t.unit("901").unwrap().tile("r").is_none());
        for seal in [true, false] {
            let at = t.decision_at(seal).unwrap();
            t.step(Hand { at, down: true, lost: false });
            t.step(Hand { at, down: false, lost: true });
            assert!(t.open().is_some(), "losing the pointer must leave the choice open");
        }
        let cancel = t.decision_at(false).unwrap();
        moved(&mut t, cancel, false);
        moved(&mut t, cancel, true);
        moved(&mut t, cancel, false);
        rest(&mut t);
        assert_eq!(serde_json::to_value(&t.run).unwrap(), before);
        assert_eq!(t.best.unit, "902");
        assert_eq!(t.team(), t.run.team);
        assert!(t.row().iter().all(|u| u.tiles.len() == 2));
        join_pair(&mut t);
        t.hurry();
        assert!(t.open().is_some());
        rest(&mut t);
        let seal = t.decision_at(true).unwrap();
        moved(&mut t, seal, false);
        moved(&mut t, seal, true);
        moved(&mut t, seal, false);
        rest(&mut t);
        assert!(t.merge.is_none() && t.run.fusion.is_none());
        assert_eq!(t.run.team.len(), 1);
        assert_eq!(t.best.unit, "901");
    }
    #[test]
    fn nothing_lands_off_the_board() {
        let y = table().b.g.unit_y;
        for to in [pos2(-40., y), pos2(200., 760.), pos2(200., -30.)] {
            let mut t = table();
            let was = stands(&t);
            grab(&mut t, false, to);
            assert_eq!(t.price(), 0);
            t.step(Hand { at: to, down: false, lost: false });
            assert_eq!(stands(&t), was, "{to:?}");
        }
    }
    #[test]
    fn quick_offer_beside_a_constellation_is_not_a_fusion_attempt() {
        for wait in [0, 1, 96] {
            let mut t = table();
            rest(&mut t);
            let host = t.row()[0];
            let at = host.at.x + t.b.middle(&host.data).0 - vec2(t.b.wide(&host.data) * 0.7, 0.);
            let offer = t.units.iter().find(|u| matches!(u.home, Home::Offer(_))
                && !matches!(rules::meet(&host.data, &u.data), Meet::Stack(_))).unwrap();
            let (id, from, coins) = (offer.id.clone(), offer.at.x, t.run.gold);
            t.step(Hand { at: from, down: true, lost: false });
            for _ in 0..wait {
                t.step(Hand { at, down: true, lost: false });
                assert_eq!(t.price(), data().cost);
            }
            t.step(Hand { at, ..Default::default() });
            assert_eq!(t.run.gold, coins - data().cost, "wait {wait} ticks");
            assert_eq!(t.run.team.len(), 2);
            assert!(t.unit(&id).unwrap().row());
            assert!(t.run.fusion.is_none());
        }
    }

    #[test]
    fn an_offer_crossing_the_slot_edge_can_be_bought_in_one_frame() {
        for via_sky in [true, false] {
            let mut t = table();
            let from = t.units.iter().find(|u| matches!(u.home, Home::Offer(_))).unwrap().at.x;
            let to = pos2(225., t.b.g.unit_y - t.b.g.r * 1.12);
            let coins = t.run.gold;
            t.step(Hand { at: from, down: true, lost: false });
            if via_sky {
                t.step(Hand { at: to - vec2(0., 55.), down: true, lost: false });
            }
            t.step(Hand { at: to, down: true, lost: false });
            assert_eq!(t.price(), data().cost);
            for _ in 0..2 {
                t.step(Hand { at: to, ..Default::default() });
            }
            assert_eq!(t.price(), 0);
            assert_eq!((t.run.gold, t.run.team.len()), (coins - data().cost, 2));
        }
    }

    #[test]
    fn only_a_tap_on_the_field_sends_a_wave() {
        let mut t = table();
        let was = stands(&t);
        let empty = pos2(290., 142.);
        let offer = t.units.iter().find(|u| matches!(u.home, Home::Offer(_))).unwrap();
        let (node, portrait) = (offer.tiles[0].at.x, offer.at.x);
        t.waves.clear();
        t.cries.clear();
        for (at, drag, lost) in [(empty, true, false), (empty, false, true), (node, false, false),
                                  (portrait, true, false), (t.b.coins(), false, false), (empty, false, false)] {
            t.step(Hand { at, down: true, lost: false });
            if drag {
                t.step(Hand { at: at + vec2(24., 0.), down: true, lost: false });
            }
            t.step(Hand { at, down: false, lost });
        }
        assert_eq!(stands(&t), was);
        let taps: Vec<_> = t.waves.iter().filter(|w| w.force == 3.).map(|w| w.at).collect();
        assert_eq!(taps, vec![empty]);
        assert_eq!(t.cries.iter().filter(|c| c.kind == "step").count(), 1);
    }
    #[test]
    fn every_action_is_counted_however_long_the_run() {
        let mut t = table();
        for _ in 0..1000 {
            let was = t.deeds;
            t.note("deed");
            assert_eq!(t.deeds, was + 1);
        }
        assert!(t.log.len() <= 400);
    }
}
