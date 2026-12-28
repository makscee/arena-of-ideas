//! The shop as a physical thing: springs, weight, where a hand is pulling and what would happen if it let go.
//! Knows nothing about whose hand it is: feed `step` a script or a mouse. What fuses, what wakes whom and whom
//! an arrow reaches comes from the live rules.
use super::pen::*;
use super::ropes::{Rope, Scene, route};
use super::rules::{self, Link, ShopUnit, To};
use super::score::{self, *};
use bevy_egui::egui::{emath::Rot2, *};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub const DT: f32 = 1. / 240.;
/// How long two star systems whirl around each other, and when they come to rest side by side.
pub const WHIRL: f32 = 0.95;
pub const BURST: f32 = 0.6;
/// When the smaller portrait hits the bigger one.
pub const FALL: f32 = 0.24;
/// Floor samples, 10 px apart.
pub const FLOOR: usize = 129;
/// Units in a row.
pub const MOST: usize = 5;
/// How far an open fusion floats above its place, in cells.
const LOFT: f32 = 1.42;

#[derive(Clone, Copy, Default)]
pub struct Hand {
    pub at: Pos2,
    pub down: bool,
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
    Offer(usize),
    /// An enemy, at this x.
    Foe(f32),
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
    /// The mark under the trigger last changed here.
    pub mark: f32,
    /// How far its stars float above their place while its fusion is open.
    pub loft: Dial,
    /// The heroes in it are not one yet.
    pub apart: f32,
    pub sealed: f32,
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
    Fuse(String),
    /// Too close to a unit of its own colour.
    Shun(String),
    /// Into a place of its own chain.
    Put(usize),
    Swap,
}
/// A place an ability in the hand could go.
pub struct Place {
    /// From the root, in the shape without it.
    pub cell: [i32; 2],
    /// Two arrows can end in one cell. Each has its own half.
    pub lean: Vec2,
    /// Which one of how many in its cell, top down.
    pub stack: (usize, usize),
    pub parent: String,
    pub dir: String,
    pub before: bool,
    pub who: String,
    pub side: String,
    pub whom: String,
    pub fresh: bool,
    /// The unit as it would be.
    pub unit: ShopUnit,
}
/// The shape of a unit spread out over the sky, so that every place has room for its words.
#[derive(Clone, Copy)]
pub struct Fan {
    pub root: Pos2,
    pub step: Vec2,
}
impl Fan {
    pub fn at(&self, cell: [i32; 2]) -> Pos2 {
        self.root + vec2(cell[0] as f32, cell[1] as f32) * self.step
    }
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
    /// How it last stood under each trigger, and which one is active.
    pub ways: [ShopUnit; 2],
    pub now: usize,
    /// Abilities moved since the other trigger was active.
    moved: Vec<String>,
    /// Since when it can be swapped and sealed.
    pub open: Option<f32>,
    pub swapped: f32,
    /// Something else was reached for, from there.
    pub nudge: f32,
    pub reach: Pos2,
    pub near: f32,
    offer: bool,
}
#[derive(Clone)]
pub struct Hover {
    pub unit: String,
    /// Empty for the whole unit.
    pub tile: String,
    pub since: f32,
    pub until: f32,
}

#[derive(Clone)]
pub struct Table {
    pub b: Board,
    pub t: f32,
    pub units: Vec<Unit>,
    pub held: Option<Held>,
    pub aim: Aim,
    pub aimed: f32,
    pub grabbed: f32,
    grip: Pos2,
    pub hand: Hand,
    /// How fast it moves, in pixels a second.
    pace: f32,
    sky: bool,
    pub lift: Option<Arc<Lift>>,
    /// Which of the three ways to read directions is on: 1, 2 or 3.
    pub way: u8,
    pub fan: Option<Fan>,
    pub fan_k: f32,
    /// What the fusion on offer would be, under either trigger.
    pub joined: Option<Arc<[ShopUnit; 2]>>,
    pub merge: Option<Merge>,
    pub waves: Vec<Wave>,
    pub floor: Vec<f32>,
    fall: Vec<f32>,
    pub links: Vec<Link>,
    pub want: Vec<Link>,
    pub ropes: Vec<Rope>,
    pub hover: Option<Hover>,
    near: Option<(String, String, f32)>,
    /// Offers fixed in advance, then endless ones.
    deck: Arc<Vec<Vec<ShopUnit>>>,
    dealt: usize,
    seed: i64,
    deal: Option<f32>,
    /// One of the three was taken. The rest only wait to leave.
    spent: bool,
    pub roll: Dial,
    rolls: f32,
    pub rolled: f32,
    /// How close the hand is to each button.
    pub near_roll: f32,
    pub near_fight: f32,
    /// When the fight was called.
    pub fight: Option<f32>,
    /// The fight's own places: scale, and where each unit of the row stands.
    entry: Option<Arc<(f32, Vec<f32>)>>,
    /// 1 in the shop, 0 once the fight has the floor.
    pub shop: f32,
    /// Where the enemy will stand, while it matters.
    pub omen: f32,
    pub log: Vec<(String, f32)>,
    /// The slot a dragged unit would take.
    pub slot: Dial,
    pub slot_k: f32,
    pub scale: Dial,
}

/// Where things belong. All of it is the battle's own arrangement.
#[derive(Clone, Copy)]
pub struct Board {
    pub g: Geo,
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
        pos2(W * 0.5 + self.g.gap + (self.g.r * 2. + self.g.pad) * (i as f32 + 0.5), self.g.unit_y)
    }
    pub fn roll(&self) -> Pos2 {
        pos2(1243., self.g.unit_y)
    }
    pub fn start(&self) -> Pos2 {
        pos2(W * 0.5, self.g.unit_y)
    }
    pub fn floor_y(&self) -> f32 {
        self.g.unit_y + self.g.r * 1.1
    }
    /// Centres of a row of these widths, the front one first.
    pub fn row(&self, wide: &[f32]) -> Vec<Pos2> {
        let mut x = W * 0.5 - self.g.gap;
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
        self.g.rest * 0.88
    }
    /// Where the stars of `u` belong. `frame` holds the whole still while one of them is in the hand.
    pub fn goals(&self, u: &ShopUnit, frame: &ShopUnit) -> Vec<Goal> {
        let size = self.size();
        let mut all = vec![Goal { key: "t".into(), off: self.cell(frame, [0, 0]), size }];
        for (n, s) in u.nodes.iter().zip(&u.spots) {
            all.push(Goal { key: n.key.clone(), off: self.cell(frame, *s), size });
        }
        all
    }
    /// The two seats under an open fusion: the other trigger, and the seal.
    pub fn seat(&self, seal: bool) -> Vec2 {
        vec2(if seal { 0.62 } else { -0.62 } * self.g.rest, self.g.rest_y - self.g.unit_y + self.g.rest * 0.06)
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

impl Table {
    pub fn new(deck: Vec<Vec<ShopUnit>>, seed: i64) -> Self {
        Self {
            b: Board { g: Geo::fit(1.32, 1) },
            t: 0.,
            units: vec![],
            held: None,
            aim: Aim::Home,
            aimed: 0.,
            grabbed: 0.,
            grip: Pos2::ZERO,
            hand: Hand::default(),
            pace: 0.,
            sky: false,
            lift: None,
            way: 1,
            fan: None,
            fan_k: 0.,
            joined: None,
            merge: None,
            waves: vec![],
            floor: vec![0.; FLOOR],
            fall: vec![0.; FLOOR],
            links: vec![],
            want: vec![],
            ropes: vec![],
            hover: None,
            near: None,
            deck: Arc::new(deck),
            dealt: 0,
            seed,
            deal: Some(0.1),
            spent: false,
            roll: Dial::at(0.),
            rolls: 0.,
            rolled: -9.,
            near_roll: 0.,
            near_fight: 0.,
            fight: None,
            entry: None,
            shop: 1.,
            omen: 0.,
            log: vec![],
            slot: Dial::at(0.),
            slot_k: 0.,
            scale: Dial::at(1.32),
        }
    }
    /// Puts a ready team on the table.
    pub fn seat_team(&mut self, team: &[ShopUnit]) {
        for (i, u) in team.iter().enumerate() {
            self.spawn(u, Home::Row(i), pos2(W * 0.5 - 130. - 110. * i as f32, self.b.g.unit_y - 420. - 60. * i as f32), 500.);
        }
        self.refresh(true);
    }
    pub fn unit(&self, id: &str) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id && u.gone.is_none())
    }
    fn unit_mut(&mut self, id: &str) -> Option<&mut Unit> {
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
    pub fn team(&self) -> Vec<ShopUnit> {
        self.row().iter().map(|u| (*u.data).clone()).collect()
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
    /// A unit as it stands this moment, or as it would stand if the hand let go.
    pub fn shown<'a>(&'a self, u: &'a Unit) -> &'a ShopUnit {
        if let Some(k) = self.held_tile(&u.id) {
            if u.tile(k).is_some_and(|t| t.loose) {
                if let Some(p) = self.place() {
                    return &p.unit;
                }
                if let Some(l) = &self.lift {
                    return &l.bare;
                }
            }
        }
        if let (Aim::Fuse(into), Some(j)) = (&self.aim, &self.joined) {
            if *into == u.id {
                return &j[0];
            }
        }
        &u.data
    }
    pub fn loft(&self, u: &Unit) -> Vec2 {
        vec2(0., -LOFT * self.b.g.rest * u.loft.x)
    }

    fn wave(&mut self, at: Pos2, force: f32) {
        let t = self.t;
        self.waves.retain(|w| t - w.t < 1.4);
        self.waves.push(Wave { at, t, force });
    }
    /// Something heavy hits the floor.
    fn thump(&mut self, x: f32, power: f32) {
        for (i, v) in self.fall.iter_mut().enumerate() {
            let d = (i as f32 * 10. - x) / 55.;
            *v += power * (-d * d).exp();
        }
    }
    fn note(&mut self, s: &str) {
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
            own: on(matches!(home, Home::Row(_))),
            lum: 1.,
            born: self.t,
            gone: None,
            air: true,
            open: 0.,
            shun: 0.,
            caught: 0.,
            well: 0.,
            mark: -9.,
            loft: Dial::default(),
            apart: 0.,
            sealed: -9.,
            data: Arc::new(data.clone()),
        });
    }
    /// Offers fall through the floor, new ones drop in.
    fn deal(&mut self) {
        let t = self.t;
        self.deal = None;
        self.spent = false;
        for u in self.units.iter_mut().filter(|u| u.gone.is_none() && matches!(u.home, Home::Offer(_))) {
            u.gone = Some(t);
        }
        let next = self.deck.get(self.dealt).cloned().unwrap_or_else(|| rules::deal(self.seed + self.dealt as i64));
        self.dealt += 1;
        for (i, o) in next.iter().enumerate() {
            let x = self.b.offer(i);
            // Each one starts higher, so they land one after another.
            self.spawn(o, Home::Offer(i), pos2(x.x, x.y - 380. - 60. * i as f32), 1300.);
        }
        self.note("deal");
    }

    /// The team as it would be if the hand let go, when that differs.
    fn would(&self) -> Option<Vec<ShopUnit>> {
        let mut team = self.team();
        match (&self.held, &self.aim) {
            (Some(Held::Unit(id, _)), Aim::Slot(_)) => {
                let u = self.unit(id)?;
                if u.row() {
                    return None;
                }
                team.push((*u.data).clone());
                Some(team)
            }
            (Some(Held::Tile(id, ..)), Aim::Put(_)) => {
                let p = self.place()?;
                let i = team.iter().position(|u| u.id == *id)?;
                team[i] = p.unit.clone();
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
            let now = rules::links(&self.team());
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
            Some(team) => rules::links(&team),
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
        self.lay();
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
            let up = if self.merge.as_ref().is_some_and(|m| m.into == *id && m.ways[0].trigger != m.ways[1].trigger) { vec2(0., -LOFT * b.g.rest) } else { Vec2::ZERO };
            for g in b.goals(shown, &u.data) {
                if g.key == "t" {
                    s.marks.push(*at + g.off + up + vec2(0., g.size * 0.5 + 20.));
                }
                s.tiles.push((id.clone(), g.key, *at + g.off + up, g.size * 0.5));
            }
            if up != Vec2::ZERO {
                for x in [false, true] {
                    s.tiles.push((id.clone(), "seat".into(), *at + b.seat(x), b.g.rest * 0.42));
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

    /// What lies under the hand: a small thing first, then a portrait.
    fn under(&self, p: Pos2) -> Option<Held> {
        let mut best: Option<(f32, Held)> = None;
        for u in self.units.iter().filter(|u| u.gone.is_none() && !u.foe()) {
            for t in u.tiles.iter().filter(|t| t.burn.is_none()) {
                let d = (t.at.x - p).length();
                let whole = !u.row() || t.kind == Kind::Trigger;
                if d < t.size.x * 0.6 && best.as_ref().is_none_or(|b| d < b.0) {
                    // Abilities of your own come out alone, everything else is the unit.
                    best = Some((d, if whole { Held::Unit(u.id.clone(), u.at.x - p) } else { Held::Tile(u.id.clone(), t.key.clone(), t.at.x - p) }));
                }
            }
        }
        if best.is_none() {
            for u in self.units.iter().filter(|u| u.gone.is_none() && !u.foe()) {
                let d = (u.at.x - p).length();
                if d < self.b.g.r * 1.12 && best.as_ref().is_none_or(|b| d < b.0) {
                    best = Some((d, Held::Unit(u.id.clone(), u.at.x - p)));
                }
            }
        }
        best.map(|b| b.1)
    }
    /// Middle of a place for the ability in the hand, on the table.
    pub fn place_at(&self, u: &Unit, p: &Place) -> Pos2 {
        if let Some(f) = &self.fan {
            let (i, n) = p.stack;
            return f.at(p.cell) + vec2(0., (i as f32 - (n as f32 - 1.) * 0.5) * f.step.y / n as f32);
        }
        u.at.x + self.loft(u) + self.b.cell(&u.data, p.cell) + p.lean * self.b.g.rest * 0.23
    }
    fn aim(&mut self) {
        let p = self.hand.at;
        let b = self.b;
        let z = b.g.rest / 72.;
        let mut joined = None;
        let aim = match &self.held {
            None => Aim::Home,
            Some(Held::Unit(id, _)) => {
                let line = b.g.unit_y - b.g.r * 1.12;
                self.sky = p.y < line + if self.sky { 14. } else { -14. };
                let Some(me) = self.unit(id) else { return };
                if self.sky {
                    let mut best: Option<(f32, &Unit)> = None;
                    for u in self.units.iter().filter(|u| u.id != *id && u.row()) {
                        let (mid, far) = b.middle(&u.data);
                        let same = matches!(&self.aim, Aim::Fuse(x) | Aim::Shun(x) if *x == u.id);
                        let reach = far + if same { 128. } else { 98. } * z;
                        let d = (u.at.x + mid - p).length() / reach;
                        if d < 1. && best.as_ref().is_none_or(|b| d < b.0) {
                            best = Some((d, u));
                        }
                    }
                    // Only passing through is not an offer.
                    let best = best.filter(|b| self.pace < 520. || !self.hand.down || matches!(&self.aim, Aim::Fuse(x) | Aim::Shun(x) if *x == b.1.id));
                    match best {
                        Some((_, u)) if self.aim == Aim::Fuse(u.id.clone()) => self.aim.clone(),
                        Some((_, u)) if rules::can_fuse(&u.data, &me.data) => {
                            let ways = [&u.data.trigger, &me.data.trigger].map(|t| rules::fuse(&u.data, &me.data, t));
                            match ways {
                                [Some(a), Some(c)] => {
                                    joined = Some(Arc::new([a, c]));
                                    Aim::Fuse(u.id.clone())
                                }
                                [Some(a), None] | [None, Some(a)] => {
                                    joined = Some(Arc::new([a.clone(), a]));
                                    Aim::Fuse(u.id.clone())
                                }
                                _ => Aim::Home,
                            }
                        }
                        Some((_, u)) => Aim::Shun(u.id.clone()),
                        None => Aim::Home,
                    }
                } else if p.x < W * 0.5 + 10. {
                    let others: Vec<f32> = self.row().iter().filter(|u| u.id != *id).map(|u| b.wide(&u.data)).collect();
                    if others.len() >= MOST {
                        Aim::Home
                    } else {
                        let mine = b.wide(&me.data);
                        let mut best = (1e9, 0);
                        for r in 0..=others.len() {
                            let mut w = others.clone();
                            w.insert(r, mine);
                            let d = (b.row(&w)[r].x - p.x).abs() - if self.aim == Aim::Slot(r) { 24. * z } else { 0. };
                            if d < best.0 {
                                best = (d, r);
                            }
                        }
                        Aim::Slot(best.1)
                    }
                } else {
                    Aim::Home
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
                        let step = self.fan.map_or(Vec2::splat(b.g.rest), |f| f.step);
                        let d = ((self.place_at(u, x) - p) / step).length() - if mine { 0.1 } else { 0. };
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
            if joined.is_some() || !matches!(aim, Aim::Fuse(_)) {
                self.joined = joined;
            }
            self.aim = aim;
            self.aimed = self.t;
            self.refresh(false);
        }
    }
    /// Every place the ability could go, from the rules.
    fn pull_out(&self, id: &str, key: &str) -> Option<Lift> {
        let u = &*self.unit(id)?.data;
        let bare = rules::without(u, key)?;
        let mut places = vec![];
        let who = |r: &ShopUnit| r.nodes.iter().find(|n| n.key == key).map(|n| (n.who.clone(), n.side.clone(), n.whom.clone()));
        for a in bare.arrows.iter().filter(|a| a.free) {
            let Some(r) = rules::shift(u, key, &To::Arrow { from: a.from.clone(), dir: a.dir.clone() }) else { continue };
            let Some((who, side, whom)) = who(&r) else { continue };
            let shared = bare.arrows.iter().filter(|o| o.free && o.at == a.at).count() > 1;
            places.push(Place { stack: (0, 1), whom, fresh: a.fresh, cell: a.at, lean: if shared { -dir(&a.dir) } else { Vec2::ZERO }, parent: if a.from == "trigger" { "t".into() } else { a.from.clone() }, dir: a.dir.clone(), before: false, who, side, unit: r });
        }
        for (n, s) in bare.nodes.iter().zip(&bare.spots) {
            let Some(r) = rules::shift(u, key, &To::Before { before: n.key.clone() }) else { continue };
            let Some((who, side, whom)) = who(&r) else { continue };
            let fresh = r.arrows.iter().any(|a| a.child.as_deref() == Some(key) && a.fresh);
            places.push(Place { stack: (0, 1), whom, fresh, cell: *s, lean: Vec2::ZERO, parent: n.key.clone(), dir: String::new(), before: true, who, side, unit: r });
        }
        let all: Vec<([i32; 2], Vec2)> = places.iter().filter(|p| !p.before).map(|p| (p.cell, p.lean)).collect();
        for p in places.iter_mut().filter(|p| !p.before) {
            let mut mates: Vec<Vec2> = all.iter().filter(|a| a.0 == p.cell).map(|a| a.1).collect();
            mates.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
            p.stack = (mates.iter().position(|m| *m == p.lean).unwrap_or(0), mates.len());
        }
        Some(Lift { bare, places })
    }
    /// The first way: once an ability is out, its unit opens up like a hand.
    fn spread(&mut self) {
        let out = match (&self.held, &self.lift) {
            (Some(Held::Tile(id, k, _)), Some(l)) if self.way == 1 => self.unit(id).filter(|u| u.tile(k).is_some_and(|t| t.loose)).map(|u| (u, l.clone())),
            _ => None,
        };
        let Some((u, l)) = out else {
            self.fan = None;
            ease(&mut self.fan_k, 0., 12.);
            return;
        };
        if self.fan.is_none() {
            let cells: Vec<[i32; 2]> = l.places.iter().flat_map(|p| p.unit.spots.iter().copied().chain([p.cell])).chain([[0, 0]]).collect();
            let of = |i: usize| (cells.iter().map(|c| c[i]).min().unwrap() as f32, cells.iter().map(|c| c[i]).max().unwrap() as f32);
            let ((x0, x1), (y0, y1)) = (of(0), of(1));
            let room = Rect::from_min_max(pos2(16., 50.), pos2(W - 16., 474.));
            let step = vec2((room.width() / (x1 - x0 + 1.)).min(172.), (room.height() / (y1 - y0 + 1.)).min(98.));
            let mut root = u.at.x + self.loft(u) + self.b.cell(&u.data, [0, 0]);
            let half = step * 0.5;
            root.x = root.x.min(room.right() - half.x - x1 * step.x).max(room.left() + half.x - x0 * step.x);
            root.y = root.y.min(room.bottom() - half.y - y1 * step.y).max(room.top() + half.y - y0 * step.y);
            self.fan = Some(Fan { root, step });
        }
        ease(&mut self.fan_k, 1., 26.);
    }
    pub fn seal_at(&self) -> Option<Pos2> {
        let m = self.open()?;
        Some(self.unit(&m.into)?.at.x + self.b.seat(true))
    }
    fn press(&mut self) {
        let p = self.hand.at;
        let t = self.t;
        self.grip = p;
        if self.fight.is_some() {
            return;
        }
        if self.merge.is_some() {
            self.hurry();
            self.press_open(p);
            return;
        }
        if (p - self.b.roll()).length() < 36. {
            self.rolls += 1.;
            self.rolled = t;
            self.note("reroll");
            self.deal();
            return;
        }
        if (p - self.b.start()).length() < 50. {
            if !self.row().is_empty() {
                self.fight = Some(t);
                self.hover = None;
                self.note("fight");
            }
            return;
        }
        let Some(h) = self.under(p) else { return };
        let u = self.unit(h.unit()).unwrap();
        // The two that were not taken are already leaving.
        if self.spent && matches!(u.home, Home::Offer(_)) {
            return;
        }
        self.grab(h);
    }
    fn grab(&mut self, h: Held) {
        self.sky = false;
        self.grabbed = self.t;
        self.aimed = self.t;
        self.hover = None;
        self.aim = Aim::Home;
        self.lift = None;
        self.joined = None;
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
        self.held = Some(h);
    }
    /// A press never waits for the whirl: it is over, and the press counts.
    fn hurry(&mut self) {
        let t = self.t;
        let Some(m) = self.merge.as_mut().filter(|m| m.open.is_none()) else { return };
        let landed = t - m.t >= FALL;
        m.t = t - WHIRL;
        m.open = Some(t);
        let into = m.into.clone();
        let one = m.ways[0].trigger == m.ways[1].trigger;
        let u = self.unit_mut(&into).unwrap();
        if !landed {
            (u.p.v, u.hp.v) = (u.data.p, u.data.hp);
            (u.p.hit, u.hp.hit) = (t, t);
            u.squash.v += 9.;
        }
        self.note("open");
        if one {
            self.seal();
        }
    }
    /// While a fusion is open only that unit answers. Reaching for anything else rings its seal, nothing more.
    fn press_open(&mut self, p: Pos2) {
        let t = self.t;
        let Some(m) = self.open() else { return };
        let into = m.into.clone();
        if self.seal_at().is_some_and(|s| (s - p).length() < self.b.g.rest * 0.52) {
            self.seal();
            return;
        }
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
        let Some(m) = &mut self.merge else { return };
        let other = 1 - m.now;
        let Some(d) = rules::swap(&m.ways[m.now], &m.ways[other].trigger, &m.ways[other], &m.moved) else {
            m.nudge = t;
            return;
        };
        m.moved.clear();
        m.ways[other] = d.clone();
        m.now = other;
        m.swapped = t;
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
        u.mark = t;
        let at = u.root().at.x;
        self.wave(at, 2.4);
        self.note(&format!("swap to {}", d.trigger));
        self.refresh(true);
    }
    fn seal(&mut self) {
        let t = self.t;
        let Some(m) = self.merge.take() else { return };
        self.held = None;
        self.hover = None;
        self.note("seal");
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
        self.wave(at, if only { 9. } else { 13. });
        self.thump(at.x, 420.);
        if m.offer {
            self.deal = Some(t + 0.15);
        }
        self.refresh(true);
    }
    fn release(&mut self) {
        let Some(held) = self.held.take() else { return };
        let aim = std::mem::replace(&mut self.aim, Aim::Home);
        let still = (self.hand.at - self.grip).length() < 9.;
        self.aimed = self.t;
        let lift = self.lift.take();
        let joined = self.joined.take();
        if let Held::Tile(id, key, _) = &held {
            if let Some(x) = self.unit_mut(id).and_then(|u| u.tiles.iter_mut().find(|t| t.key == *key)) {
                x.loose = false;
            }
        }
        match (held, aim) {
            (Held::Unit(id, _), Aim::Slot(r)) => {
                let u = self.unit_mut(&id).unwrap();
                let fresh = matches!(u.home, Home::Offer(_));
                u.air = true;
                let mut ids: Vec<String> = self.row().iter().map(|u| u.id.clone()).filter(|i| *i != id).collect();
                let was = self.row().iter().position(|u| u.id == id);
                let r = r.min(ids.len());
                ids.insert(r, id);
                for (i, id) in ids.iter().enumerate() {
                    self.unit_mut(id).unwrap().home = Home::Row(i);
                }
                if fresh {
                    self.spent = true;
                    self.deal = Some(self.t + 0.1);
                    self.note("place");
                } else if was != Some(r) {
                    self.note("slide");
                }
                self.refresh(true);
            }
            (Held::Unit(id, _), Aim::Fuse(into)) => {
                if let Some(j) = joined {
                    self.join(&id, &into, (*j).clone());
                }
            }
            (Held::Tile(id, key, _), Aim::Put(i)) => {
                let Some(p) = lift.as_ref().and_then(|l| l.places.get(i)) else { return };
                let u = self.unit_mut(&id).unwrap();
                let changed = u.data.nodes != p.unit.nodes;
                u.become_(&p.unit);
                for x in &mut u.tiles {
                    if x.key == key || p.before && x.key == p.parent {
                        x.heat = 1.;
                    }
                }
                let at = u.tile(&key).unwrap().at.x;
                if changed {
                    self.wave(at, 2.6);
                    self.note("move");
                }
                if let Some(m) = &mut self.merge {
                    m.ways[m.now] = p.unit.clone();
                    if changed && !m.moved.contains(&key) {
                        m.moved.push(key);
                    }
                }
                self.refresh(true);
            }
            // A click on the other trigger, or a drag onto the active one.
            (Held::Tile(_, key, _), aim) if key == "r" && (still || aim == Aim::Swap) => self.swap(),
            _ => self.refresh(false),
        }
    }
    fn join(&mut self, id: &str, into: &str, ways: [ShopUnit; 2]) {
        let i = self.units.iter().position(|u| u.id == id && u.gone.is_none()).unwrap();
        let mut ghost = self.units.remove(i);
        let offer = matches!(ghost.home, Home::Offer(_));
        self.spent |= offer;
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
        u.tiles.extend(tiles);
        let center = u.at.x + b.middle(&ways[0]).0 - vec2(0., LOFT * b.g.rest * 0.6);
        let start = u.tiles.iter().map(|t| (t.key.clone(), t.at.x - center, t.size.x)).collect();
        u.become_(&ways[0]);
        self.merge = Some(Merge { t, into: into.into(), from: ghost.at.x, ghost, center, start, ways, now: 0, moved: vec![], open: None, swapped: -9., nudge: -9., reach: Pos2::ZERO, near: 0., offer });
        self.note("fuse");
        self.refresh(true);
    }

    /// The fight is on: what is left of the shop drops away, the enemies come down where it wants them.
    pub fn enter(&mut self, show: &Show, foes: &[ShopUnit]) {
        let t = self.t;
        for u in self.units.iter_mut().filter(|u| matches!(u.home, Home::Offer(_)) && u.gone.is_none()) {
            u.gone = Some(t);
        }
        self.deal = None;
        let xs = (0..self.row().len()).map(|i| show.x(&format!("A{}", i + 1), 0.)).collect();
        self.entry = Some(Arc::new((show.geo_at(0.).r / Geo::BASE.r, xs)));
        for (i, d) in foes.iter().enumerate() {
            let x = show.x(&format!("B{}", i + 1), 0.);
            let mut d = d.clone();
            d.id = format!("B{}", i + 1);
            self.spawn(&d, Home::Foe(x), pos2(x, self.b.g.unit_y - 720. - 200. * (i as f32).min(1.) - 110. * (i as f32 - 1.).max(0.)), 0.);
        }
    }
    /// There is no fight after all.
    pub fn recall(&mut self) {
        self.units.retain(|u| !u.foe());
        self.fight = None;
        self.entry = None;
        self.deal = Some(self.t + 0.6);
        self.refresh(true);
    }
    pub fn state(&self) -> serde_json::Value {
        let p = |p: Pos2| [p.x, p.y];
        serde_json::json!({
            "t": self.t, "way": self.way, "fan": self.fan.is_some(), "whom": self.lift.as_ref().map(|l| l.places.iter().map(|p| p.whom.clone()).collect::<Vec<_>>()), "fight": self.fight.is_some(), "held": self.held.as_ref().map(|h| format!("{h:?}")), "aim": format!("{:?}", self.aim),
            "roll": p(self.b.roll()), "start": p(self.b.start()), "seal": self.seal_at().map(p), "merge": self.merge.as_ref().map(|m| &m.into), "open": self.open().is_some(),
            "scale": self.scale.x, "links": self.links.len(), "ropes": self.ropes.iter().filter(|r| r.real).map(|r| r.k).collect::<Vec<_>>(),
            "log": self.log.len(), "last": self.log.last(), "deal": self.deal.is_some(),
            "places": self.lift.as_ref().and_then(|l| self.held.as_ref().and_then(|h| self.unit(h.unit())).map(|u| l.places.iter().map(|x| p(self.place_at(u, x))).collect::<Vec<_>>())),
            "units": self.units.iter().filter(|u| u.gone.is_none()).map(|u| serde_json::json!({
                "id": u.id, "home": format!("{:?}", u.home), "at": p(u.at.x), "size": u.size.x, "lum": u.lum, "data": &*u.data,
                "tiles": u.tiles.iter().map(|x| serde_json::json!({"key": x.key, "at": p(x.at.x), "loose": x.loose})).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }
    /// Back from the fight: everyone walks home from where it left them.
    pub fn leave(&mut self, show: &Show, tau: f32) {
        self.units.retain(|u| u.row());
        self.fight = None;
        self.entry = None;
        self.waves.clear();
        let g = show.geo_at(tau);
        self.scale = Dial::at(g.r / Geo::BASE.r);
        self.b.g = Geo::fit(self.scale.x, 1);
        let b = self.b;
        for u in &mut self.units {
            let Home::Row(i) = u.home else { continue };
            let l = &show.lives[&format!("A{}", i + 1)];
            let up = l.fall(tau).is_none();
            let at = if up { pos2(show.x(&format!("A{}", i + 1), tau), g.unit_y) } else { pos2(b.row(&[1.; MOST])[i].x, -220. - 90. * i as f32) };
            u.at = Spring::at(at);
            u.air = !up;
            u.lum = if up { 1. } else { 0. };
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
        self.deal = Some(self.t + 0.1);
        self.refresh(true);
    }

    fn watch(&mut self) {
        // A node answers at once.
        let p = self.hand.at;
        let t = self.t;
        let mut now = None;
        let whirl = self.merge.as_ref().is_some_and(|m| m.open.is_none());
        if self.held.is_none() && self.fight.is_none() && !whirl && !self.hand.down {
            let mut best = 1e9;
            for u in self.units.iter().filter(|u| u.gone.is_none()) {
                for x in u.tiles.iter().filter(|x| x.burn.is_none()) {
                    let d = (x.at.x - p).length();
                    if d < x.size.x * 0.58 && d < best {
                        best = d;
                        now = Some((u.id.clone(), x.key.clone()));
                    }
                }
            }
            if now.is_none() && !self.seal_at().is_some_and(|s| (s - p).length() < self.b.g.rest * 0.52) {
                now = self.units.iter().filter(|u| u.gone.is_none() && !u.air).find(|u| (u.at.x - p).length() < self.b.g.r * 1.05).map(|u| (u.id.clone(), String::new()));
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
            (h, Some(n)) => *h = Some(Hover { unit: n.0.clone(), tile: n.1.clone(), since: t, until: t }),
            (Some(h), None) if t - h.until > 0.16 || self.held.is_some() => self.hover = None,
            _ => {}
        }
    }
    /// What the hand rests on right now.
    pub fn looks(&self) -> Option<&Hover> {
        self.hover.as_ref().filter(|h| self.t - h.until < 0.1)
    }

    pub fn step(&mut self, hand: Hand) {
        self.t += DT;
        let t = self.t;
        let was = self.hand.down;
        let v = (hand.at - self.hand.at).length() / DT;
        ease(&mut self.pace, v.min(3000.), 40.);
        self.hand = hand;
        // New offers never fall while a hand is busy.
        if self.deal.is_some_and(|d| t >= d) && self.held.is_none() && self.fight.is_none() {
            self.deal();
        }
        if self.held.as_ref().is_some_and(|h| self.unit(h.unit()).is_none()) {
            self.held = None;
            self.aim = Aim::Home;
            self.refresh(true);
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
            self.release();
        }
        self.watch();
        self.roll.pull(self.rolls, 1.9, 0.62);
        self.settle();
        let b = self.b;
        let free = on(self.held.is_none() && self.merge.is_none());
        snap(&mut self.near_roll, (1. - ramp((hand.at - b.roll()).length(), 30., 60.)) * free, 14.);
        let team = on(!self.row().is_empty());
        snap(&mut self.near_fight, (1. - ramp((hand.at - b.start()).length(), 40., 60.)) * free * team, 14.);
        ease(&mut self.shop, on(self.fight.is_none()), 6.);
        let foreign = self.held_part().or(self.looks().filter(|h| !h.tile.is_empty()).map(|h| (h.unit.clone(), h.tile.clone())));
        let omen = foreign.is_some_and(|(u, k)| k != "r" && self.unit(&u).is_some_and(|x| x.data.arrows.iter().any(|a| a.side == "foe")));
        ease(&mut self.omen, on(omen && self.fight.is_none()), if omen { 30. } else { 9. });
        self.stats();
        self.bodies();
        self.merging();
        self.spread();
        self.stars();
        self.pull_ropes();
        self.ground();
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
    /// The table shrinks a little for a longer row, as the fight does.
    fn settle(&mut self) {
        let want = if let Some(e) = &self.entry {
            e.0
        } else {
            let mut row: Vec<Vec<[i32; 2]>> = self.row().iter().map(|u| u.data.spots.clone()).collect();
            if let (Some(id), Aim::Slot(_)) = (self.held_unit(), &self.aim) {
                if let Some(u) = self.unit(id).filter(|u| !u.row()) {
                    row.push(u.data.spots.clone());
                }
            }
            if let Some(m) = &self.merge {
                // Room above for a shape that floats.
                let low = m.ways.iter().flat_map(|w| &w.spots).map(|s| s[1]).max().unwrap_or(0).max(0);
                row.push(m.ways[m.now].spots.iter().copied().chain([[0, low + 1]]).collect());
                let i = self.row().iter().position(|u| u.id == m.into);
                if let Some(i) = i {
                    row.swap_remove(i);
                }
            }
            let three = [[1, 0]];
            Geo::scale(row.iter().map(|r| r.as_slice()), [three.as_slice(); 3].into_iter(), 1.32)
        };
        let was = self.scale.x;
        self.scale.pull(want, 2.4, 0.95);
        if (self.scale.x - want).abs() < 1e-4 {
            self.scale = Dial::at(want);
        }
        if self.scale.x != was {
            self.b.g = Geo::fit(self.scale.x, 1);
        }
    }

    /// Where each unit of the row belongs right now, given what the hand is doing.
    pub fn places(&self) -> Vec<(String, Pos2)> {
        let mut row: Vec<(String, f32)> = self.row().iter().map(|u| (u.id.clone(), self.b.wide(&u.data))).collect();
        if let Some(id) = self.held_unit() {
            match &self.aim {
                Aim::Slot(r) => {
                    let w = self.unit(id).map_or(100., |u| self.b.wide(&u.data));
                    row.retain(|x| x.0 != id);
                    row.insert((*r).min(row.len()), (id.into(), w));
                }
                Aim::Fuse(_) => row.retain(|x| x.0 != id),
                _ => {}
            }
        }
        if let Some(e) = &self.entry {
            return row.into_iter().zip(&e.1).map(|(r, x)| (r.0, pos2(*x, self.b.g.unit_y))).collect();
        }
        // While an ability is in the hand its unit has room for every place it could go.
        if let (Some((id, _)), Some(l), false) = (self.held_part(), &self.lift, self.way == 1) {
            if let Some(u) = self.unit(&id) {
                let far = l.places.iter().map(|p| self.b.cell(&u.data, p.cell).x.abs()).fold(0., f32::max) + self.b.g.rest * 0.55;
                let free = W * 0.5 - self.b.g.gap - 14. - row.iter().map(|r| r.1).sum::<f32>();
                if let Some(r) = row.iter_mut().find(|r| r.0 == id) {
                    r.1 += (far * 2. - r.1).min(free).max(0.);
                }
            }
        }
        let at = self.b.row(&row.iter().map(|r| r.1).collect::<Vec<_>>());
        row.into_iter().zip(at).map(|(r, p)| (r.0, p)).collect()
    }
    fn bodies(&mut self) {
        let t = self.t;
        let b = self.b;
        let places = self.places();
        let held = self.held_unit().map(|s| s.to_string());
        let aim = self.aim.clone();
        let hand = self.hand.at;
        let part = self.held_part();
        let mine: Option<Arc<ShopUnit>> = held.as_ref().and_then(|h| self.unit(h)).map(|u| u.data.clone());
        // Units of its own colour push it out of their sky.
        let mut shuns: Vec<(String, Pos2, f32)> = vec![];
        if let Some(m) = &mine {
            for u in self.units.iter().filter(|u| u.row() && Some(&u.id) != held.as_ref() && u.data.colors.iter().any(|c| m.colors.contains(c))) {
                shuns.push((u.id.clone(), u.at.x + b.middle(&u.data).0, b.halo(&u.data) + b.g.r * 0.9));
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
        let looks = self.looks().map(|h| {
            let mut near = vec![h.unit.clone()];
            near.extend(self.links.iter().filter(|l| l.from == h.unit || l.to == h.unit).filter(|l| h.tile.is_empty() || h.tile == "t" || l.node == h.tile).flat_map(|l| [l.from.clone(), l.to.clone()]));
            near
        });
        let look_row = self.looks().is_some_and(|h| self.unit(&h.unit).is_some_and(|u| u.row()));
        let merge = self.merge.as_ref().map(|m| (m.into.clone(), t - m.t, m.open.is_some(), m.ways[0].trigger != m.ways[1].trigger));
        let omen = self.omen;
        let floor = self.floor.clone();
        let floor_at = |x: f32| floor[(x / 10.).clamp(0., FLOOR as f32 - 1.) as usize];
        let fight = self.fight.is_some();
        let sky = smooth(ramp(b.g.unit_y - 30. - hand.y, 0., 130.));
        let mut hits = vec![];
        for u in &mut self.units {
            let me = held.as_ref() == Some(&u.id) && u.gone.is_none();
            let row = matches!(u.home, Home::Row(_));
            let mut place = match u.home {
                Home::Row(_) => places.iter().find(|p| p.0 == u.id).map_or(u.at.x, |p| p.1),
                Home::Offer(i) => b.offer(i),
                Home::Foe(x) => pos2(x, b.g.unit_y),
            };
            place.y += floor_at(u.at.x.x);
            let shun = shuns.iter().find(|s| s.0 == u.id);
            if let (Some(s), false) = (shun, me) {
                let d = s.1 - (hand + grab);
                // Like poles: the hand does not give way, so this one does, the closer the harder.
                let k = (1. - ramp(d.length(), s.2 * 0.5, s.2 * 0.9)) * sky;
                place += d.normalized() * 40. * k + vec2((t * 31.).sin(), (t * 27.).cos()) * 2.2 * k;
            }
            let mut size = 1.;
            let m = u.mass();
            if me {
                // The hand has it: exactly there, in this very step. Everything else follows on springs.
                size = match aim {
                    Aim::Slot(_) => 0.8,
                    Aim::Fuse(_) => 0.4,
                    _ => mix(1., 0.6, sky),
                };
                u.at.carry(hand + grab);
                u.air = true;
            } else if u.gone.is_some() {
                // The floor lets go of it.
                u.at.v.y += 5200. * DT;
                u.at.x.y += u.at.v.y * DT;
            } else if u.air && (u.at.x.y < place.y) && ((u.at.x.x - place.x).abs() < 90. || u.at.x.y < place.y - 200.) && !merge.as_ref().is_some_and(|w| w.0 == u.id) {
                // Free fall, drifting over its place.
                let w = TAU * 3.4;
                u.at.v.x += ((place.x - u.at.x.x) * w * w - u.at.v.x * 1.5 * w) * DT;
                u.at.v.y += 3900. * DT;
                u.at.x += u.at.v * DT;
                if u.at.x.y >= place.y {
                    u.at.x.y = place.y;
                    hits.push((u.at.x, u.at.v.y * m.sqrt(), u.foe()));
                    u.squash.v += (u.at.v.y * 0.0075 * m.sqrt()).min(11.);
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
            ease(&mut u.own, on(row || me && matches!(aim, Aim::Slot(_) | Aim::Fuse(_))), 11.);
            let merging = merge.as_ref().filter(|w| w.0 == u.id);
            let offer = matches!(u.home, Home::Offer(_));
            let mut lum: f32 = if fight || me {
                1.
            } else if let Some((id, _)) = &part {
                if *id == u.id { 1. } else if row { 0.7 } else { 0.3 }
            } else if held.is_some() {
                if !row { 0.24 } else if shun.is_some() { 0.45 } else { 0.95 }
            } else if let Some(n) = &looks {
                if n.contains(&u.id) { 1. } else if merging.is_some() { 0.8 } else { 0.35 }
            } else if merge.is_some() {
                if merging.is_some() { 1. } else if row { 0.6 } else { 0.35 }
            } else {
                1.
            };
            if offer && (part.is_some() || look_row) {
                // The enemy will stand here.
                lum = lum.min(mix(1., 0.07, omen));
            }
            ease(&mut u.lum, lum, 9.);
            let could = held.is_some() && !me && row && u.gone.is_none() && shun.is_none();
            let caught = matches!(&aim, Aim::Fuse(x) if *x == u.id);
            let shoved = matches!(&aim, Aim::Shun(x) if *x == u.id || me);
            ease(&mut u.open, on(could), 9.);
            ease(&mut u.caught, on(caught), 12.);
            ease(&mut u.shun, on(shoved), 12.);
            let two = merging.is_some_and(|w| w.3);
            ease(&mut u.apart, on(merging.is_some_and(|w| w.2) && two), 8.);
            // Sealed, it waits a moment for the other trigger to burn out from under it, then drops home.
            let burns = t - u.sealed < 0.36 && u.loft.x > 0.3;
            u.loft.pull(on(merging.is_some_and(|w| w.1 > WHIRL * 0.35) && two || burns), if merging.is_some() { 1.9 } else { 3.6 }, if merging.is_some() { 0.8 } else { 0.5 });
            let whirl = merging.is_some_and(|w| w.1 < WHIRL * BURST);
            let well: f32 = if me && matches!(aim, Aim::Shun(_)) { -0.5 } else if me { 1. } else if caught { 0.42 } else if shoved { -0.55 } else if could { 0.34 } else if whirl { 1.5 } else if merging.is_some() { 0.3 } else { 0. };
            let rate = if well.abs() > u.well.abs() { 7. } else { 10. };
            ease(&mut u.well, well, rate);
        }
        for (at, v, foe) in hits {
            self.thump(at.x, v.min(1300.) * if foe { 0.42 } else { 0.3 });
            self.wave(pos2(at.x, b.floor_y()), (v * 0.0016).min(if foe { 8. } else { 2.2 }));
        }
    }
    /// The portrait of one falls into the other, and the two skies come to rest.
    fn merging(&mut self) {
        let t = self.t;
        let Some(mut m) = self.merge.take() else { return };
        let Some(to) = self.unit(&m.into).map(|u| u.at.x) else { return };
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
            for x in &mut self.unit_mut(&m.into).unwrap().tiles {
                x.heat = 1.;
            }
        }
        // Everything breathes in, then it waits.
        if q >= 1. && m.open.is_none() {
            m.open = Some(t);
            self.merge = Some(m);
            self.note("open");
            if self.merge.as_ref().is_some_and(|m| m.ways[0].trigger == m.ways[1].trigger) {
                self.seal();
            }
            return;
        }
        let near = self.unit(&m.into).map_or(0., |u| 1. - ramp((u.at.x + self.b.seat(true) - self.hand.at).length(), self.b.g.rest * 0.4, self.b.g.rest * 0.35));
        ease(&mut m.near, near * on(m.open.is_some() && self.held.is_none()), 14.);
        self.merge = Some(m);
    }
    /// Numbers under the portrait. While a fusion is on offer the visitor's wait under the ones they will join.
    fn stats(&mut self) {
        let b = self.b;
        let catch = if let Aim::Fuse(u) = &self.aim { self.unit(u).map(|u| u.at.x) } else { None };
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
        let host = match (&aim, &self.joined) {
            (Aim::Fuse(into), Some(j)) => self.unit(into).map(|u| (into.clone(), j.clone(), u.at.x)),
            _ => None,
        };
        let shapes: Vec<(Vec<Goal>, Vec2)> = self.units.iter().map(|u| {
            let now = self.shown(u);
            let mut goals = b.goals(now, if self.held_tile(&u.id).is_some() { &u.data } else { now });
            if let (Some(f), true) = (&self.fan, self.held_tile(&u.id).is_some()) {
                for (g, c) in goals.iter_mut().zip([[0, 0]].iter().chain(&now.spots)) {
                    g.off = f.at(*c) - u.at.x - self.loft(u);
                    g.size = g.size.min(f.step.y - 22.);
                }
            }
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
            let root = into.map_or(u.at.x, |j| j.2) + loft;
            let k = if into.is_some() { 1. } else { 0.36 + 0.64 * u.size.x };
            let whirl = merge.as_ref().filter(|m| m.into == u.id && m.open.is_none());
            let rival = merge.as_ref().filter(|m| m.into == u.id).is_some();
            if rival {
                goals.push(Goal { key: "r".into(), off: b.seat(false) - loft, size: b.size() * 0.86 });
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
                    if x.kind == Kind::Ability && !x.loose && pull > 0.42 * b.g.rest {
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
                    to += (root + b.seat(false) - loft - to) * 0.45;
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
        // A few speak up, many keep their voices down.
        let rest = mix(0.62, 0.46, ramp(self.links.len() as f32, 4., 8.));
        let mut ropes = std::mem::take(&mut self.ropes);
        ropes.retain_mut(|r| {
            let (Some(a), Some(b)) = (self.unit(&r.link.from), self.unit(&r.link.to)) else { return false };
            let Some(x) = a.tile(&r.link.node) else { return false };
            let tied = self.want.iter().any(|l| same(l, &r.link)) && !fight;
            r.step(t, tied, x, b.root(), cell * mix(0.36, 1., a.size.x.min(b.size.x)).min(1.));
            let touches = |u: &str| r.link.from == u || r.link.to == u;
            let goal = if fight {
                0.
            } else if !tied && !r.real {
                // It falls where everyone can see it. Under an open fusion it stays there, limp.
                if t - r.cut < 0.9 { 1.8 } else if into.as_deref().is_some_and(touches) { 1.4 } else { 0. }
            } else if let Some((u, k)) = &part {
                if r.link.from == *u && r.link.node == *k || k == "r" && touches(u) { 1. } else { 0.22 }
            } else if let Some(u) = &carried {
                if touches(u) { 0.95 } else { 0.3 }
            } else if let Some((u, k)) = &look {
                if (k.is_empty() || k == "r") && touches(u) || k == "t" && r.link.to == *u || r.link.from == *u && r.link.node == *k { 1. } else { 0.3 }
            } else if let Some(u) = &into {
                if touches(u) { 0.95 } else { 0.25 }
            } else if t - r.born < 1.6 {
                1.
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
