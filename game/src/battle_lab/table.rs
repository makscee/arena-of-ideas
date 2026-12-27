//! The shop as a physical thing: springs, weight, where a hand is pulling and what would happen if it let go.
//! Knows nothing about the scripted cursor. Feed `step` any hand. Results of fusing and moving come from the
//! recorded session, so a drop it has no answer for springs back home.
use super::kit::{Link, *};
use super::pen::*;
use super::score::*;
use bevy_egui::egui::{emath::Rot2, *};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub const DT: f32 = 1. / 240.;
/// How long two star systems whirl around each other, and when they burst into the new shape.
pub const WHIRL: f32 = 1.4;
pub const BURST: f32 = 0.6;
/// When the smaller portrait hits the bigger one.
pub const FALL: f32 = 0.36;
/// Floor samples, 10 px apart.
pub const FLOOR: usize = 129;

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
    fn at(x: Pos2) -> Self {
        Self { x, v: Vec2::ZERO }
    }
    fn pull(&mut self, to: Pos2, hz: f32, damp: f32) {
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
    fn pull(&mut self, to: f32, hz: f32, damp: f32) {
        let w = TAU * hz;
        self.v += ((to - self.x) * w * w - self.v * 2. * damp * w) * DT;
        self.x += self.v * DT;
    }
}
fn ease(x: &mut f32, to: f32, rate: f32) {
    *x += (to - *x) * (1. - (-rate * DT).exp());
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Trigger,
    /// A trigger kept beside the active one.
    Spare,
    Ability,
}
#[derive(Clone)]
pub struct Tile {
    pub key: String,
    pub kind: Kind,
    pub icon: String,
    pub level: i64,
    pub parent: Option<String>,
    pub at: Spring,
    pub size: Dial,
    /// Brightness that decays: just landed, just touched.
    pub heat: f32,
    /// Torn out of its chain.
    pub loose: bool,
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
    /// It has caught it.
    pub caught: f32,
    /// How hard it bends the field.
    pub well: f32,
    /// The mark under the trigger last changed here.
    pub mark: f32,
}
impl Unit {
    pub fn mass(&self) -> f32 {
        let l: i64 = self.data.nodes.iter().map(|n| n.level).sum();
        ((self.data.p + self.data.hp + 2 * l) as f32 / 9.).clamp(0.7, 2.4)
    }
    pub fn tile(&self, key: &str) -> Option<&Tile> {
        self.tiles.iter().find(|t| t.key == key)
    }
    pub fn active(&self) -> &Tile {
        self.tiles.iter().find(|t| t.kind == Kind::Trigger).unwrap()
    }
    pub fn foe(&self) -> bool {
        matches!(self.home, Home::Foe(_))
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Held {
    Unit(String, Vec2),
    /// Unit, tile, grab.
    Tile(String, String, Vec2),
}
/// What happens if the hand lets go now.
#[derive(Clone, PartialEq, Debug)]
pub enum Aim {
    Home,
    Slot(usize),
    Fuse(String),
    /// Pushed in front of this ability.
    Before(String),
    Swap,
}
#[derive(Clone, Copy)]
pub struct Wave {
    pub at: Pos2,
    pub t: f32,
    pub force: f32,
}
#[derive(Clone)]
pub struct Merge {
    pub t: f32,
    pub into: String,
    pub ghost: Unit,
    pub from: Pos2,
    pub center: Pos2,
    /// Where each star was when the hand let go, from the centre.
    pub start: Vec<(String, Vec2, f32)>,
}
#[derive(Clone)]
pub struct Cord {
    pub link: Link,
    pub k: f32,
    pub born: f32,
}
#[derive(Clone)]
pub struct Hover {
    pub unit: String,
    pub tile: String,
    pub since: f32,
    pub until: f32,
}

#[derive(Clone)]
pub struct Table {
    pub s: Arc<Session>,
    pub b: Board,
    pub t: f32,
    /// Last session step that has happened.
    pub step: usize,
    pub units: Vec<Unit>,
    pub held: Option<Held>,
    pub aim: Aim,
    pub aimed: f32,
    pub grabbed: f32,
    pub hand: Hand,
    sky: bool,
    pub merge: Option<Merge>,
    pub waves: Vec<Wave>,
    pub floor: Vec<f32>,
    fall: Vec<f32>,
    pub cords: Vec<Cord>,
    pub hover: Option<Hover>,
    near: Option<(String, String, f32)>,
    deal: Option<f32>,
    pub roll: Dial,
    rolls: f32,
    pub rolled: f32,
    /// How close the hand is to each button.
    pub near_roll: f32,
    pub near_fight: f32,
    /// When the fight was called.
    pub fight: Option<f32>,
    /// 1 in the shop, 0 once the fight has the floor.
    pub shop: f32,
    pub log: Vec<(usize, f32)>,
    foes: Arc<Vec<(ShopUnit, f32)>>,
    /// The slot a dragged unit would take.
    pub slot: Dial,
    pub slot_k: f32,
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
    pub fn wide(&self) -> f32 {
        self.g.r * 2. + self.g.pad
    }
    pub fn slot(&self, rank: usize) -> Pos2 {
        pos2(W * 0.5 - self.g.gap - self.wide() * (rank as f32 + 0.5), self.g.unit_y)
    }
    pub fn offer(&self, i: usize) -> Pos2 {
        pos2(W * 0.5 + self.g.gap + self.wide() * (i as f32 + 0.5), self.g.unit_y)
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
    /// A place in a unit's grid, from the middle of its portrait.
    pub fn cell(&self, u: &ShopUnit, at: [i32; 2]) -> Vec2 {
        let xs = u.spots.iter().map(|s| s[0]).chain([0]);
        let mid = (xs.clone().max().unwrap() + xs.min().unwrap()) as f32 * 0.5;
        let down = u.spots.iter().map(|s| s[1]).max().unwrap_or(0).max(0) as f32;
        vec2((at[0] as f32 - mid) * self.g.rest, self.g.rest_y - self.g.unit_y + (at[1] as f32 - down) * self.g.rest)
    }
    /// The orbit of the triggers kept beside the active one.
    pub fn moon(&self, i: usize) -> Vec2 {
        Vec2::angled(PI * (1. + 0.27 * i as f32)) * self.g.rest * 0.76
    }
    pub fn goals(&self, u: &ShopUnit) -> Vec<Goal> {
        let size = self.g.rest * 0.88;
        let root = self.cell(u, [0, 0]);
        let mut all = vec![Goal { key: format!("t:{}", u.trigger), off: root, size }];
        for (i, s) in u.spare.iter().enumerate() {
            all.push(Goal { key: format!("t:{s}"), off: root + self.moon(i), size: size * 0.52 });
        }
        for (n, s) in u.nodes.iter().zip(&u.spots) {
            all.push(Goal { key: n.key.clone(), off: self.cell(u, *s), size });
        }
        all
    }
    /// Middle of a constellation, and how far it reaches.
    pub fn middle(&self, u: &ShopUnit) -> (Vec2, f32) {
        let mut r = Rect::NOTHING;
        for s in u.spots.iter().chain([&[0, 0]]) {
            r.extend_with(self.cell(u, *s).to_pos2());
        }
        (r.center().to_vec2(), r.size().length() * 0.5)
    }
    pub fn stat(&self, right: bool) -> Vec2 {
        let g = &self.g;
        let room = (g.r + g.pad * 0.4) * 1.02;
        vec2((g.r * 0.56).max(room * 0.52) * if right { 1. } else { -1. }, g.r * 1.1 + g.stat * 0.72)
    }
}

impl Table {
    pub fn new(s: Arc<Session>, show: &Show) -> Self {
        // The enemies wear the same clothes as everyone else.
        let foes = show.b.units.iter().filter(|u| u.side == "B").map(|u| {
            let st = &show.b.events[0].after[&u.id];
            let nodes = u.nodes.iter().enumerate().map(|(i, n)| ShopNode {
                key: format!("{}-{i}", u.id),
                ability: n.ability.clone(),
                level: n.level,
                parent: n.parent,
                dir: n.dir.clone(),
                side: "foe".into(),
            }).collect();
            let trigger = u.trigger.clone().unwrap();
            let source = source_of(&trigger).map(|s| s.to_string());
            (ShopUnit { id: u.id.clone(), look: u.look.clone(), p: st.p, hp: st.hp, source, trigger, spare: vec![], nodes, spots: u.spots.clone(), open: vec![] }, show.x(&u.id, 0.))
        }).collect();
        Self {
            s,
            b: Board { g: show.geo_at(0.) },
            t: 0.,
            step: 0,
            units: vec![],
            held: None,
            aim: Aim::Home,
            aimed: 0.,
            grabbed: 0.,
            hand: Hand::default(),
            sky: false,
            merge: None,
            waves: vec![],
            floor: vec![0.; FLOOR],
            fall: vec![0.; FLOOR],
            cords: vec![],
            hover: None,
            near: None,
            deal: Some(0.45),
            roll: Dial::at(0.),
            rolls: 0.,
            rolled: -9.,
            near_roll: 0.,
            near_fight: 0.,
            fight: None,
            shop: 1.,
            log: vec![],
            foes: Arc::new(foes),
            slot: Dial::at(0.),
            slot_k: 0.,
        }
    }
    pub fn unit(&self, id: &str) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id && u.gone.is_none())
    }
    fn unit_mut(&mut self, id: &str) -> &mut Unit {
        self.units.iter_mut().find(|u| u.id == id && u.gone.is_none()).unwrap()
    }
    pub fn floor_at(&self, x: f32) -> f32 {
        let x = (x / 10.).clamp(0., FLOOR as f32 - 1.001);
        mix(self.floor[x as usize], self.floor[x as usize + 1], x.fract())
    }
    /// The next step that needs a hand.
    pub fn peek(&self) -> Option<&Step> {
        let from = if self.log.is_empty() { 0 } else { self.step + 1 };
        self.s.steps[from..].iter().find(|s| s.kind != "hover")
    }
    pub fn held_unit(&self) -> Option<&str> {
        match &self.held {
            Some(Held::Unit(u, _)) => Some(u),
            _ => None,
        }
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
    fn take(&mut self, kind: &str) -> Option<Step> {
        let s = self.peek().filter(|s| s.kind == kind)?.clone();
        self.step = s.i;
        self.log.push((s.i, self.t));
        Some(s)
    }

    fn spawn(&mut self, data: &ShopUnit, home: Home, at: Pos2, drop: f32) {
        let b = self.b;
        let tiles = b.goals(data).into_iter().map(|g| {
            let node = data.nodes.iter().find(|n| n.key == g.key);
            Tile {
                kind: if node.is_some() { Kind::Ability } else { Kind::Trigger },
                icon: node.map_or(data.trigger.clone(), |n| n.ability.clone()),
                level: node.map_or(0, |n| n.level),
                parent: node.map(|n| parent(data, n)),
                at: Spring { x: at + g.off - vec2(0., 40.), v: vec2(0., drop * 0.8) },
                size: Dial::at(g.size * 0.6),
                heat: 0.,
                loose: false,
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
            own: 0.,
            lum: 1.,
            born: self.t,
            gone: None,
            air: true,
            open: 0.,
            caught: 0.,
            well: 0.,
            mark: -9.,
            data: Arc::new(data.clone()),
        });
    }
    /// Offers fall through the floor, new ones drop in.
    fn deal(&mut self, step: &Step) {
        let t = self.t;
        for u in self.units.iter_mut().filter(|u| u.gone.is_none() && matches!(u.home, Home::Offer(_))) {
            u.gone = Some(t);
        }
        for (i, o) in step.state.offers.iter().enumerate() {
            if let Some(o) = o {
                let x = self.b.offer(i);
                // Each one starts higher, so they land one after another.
                self.spawn(o, Home::Offer(i), pos2(x.x, x.y - 440. - 105. * i as f32), 650.);
            }
        }
    }
    /// Takes over a recorded state: who stands where, and which star belongs to which chain.
    fn sync(&mut self, st: &ShopState) {
        let t = self.t;
        for (i, d) in st.team.iter().enumerate() {
            let u = self.unit_mut(&d.id);
            u.home = Home::Row(i);
            if u.data.trigger != d.trigger {
                u.mark = t;
            }
            for tile in &mut u.tiles {
                tile.loose = false;
                if let Some(n) = d.nodes.iter().find(|n| n.key == tile.key) {
                    tile.parent = Some(parent(d, n));
                    tile.level = n.level;
                } else {
                    tile.kind = if tile.icon == d.trigger { Kind::Trigger } else { Kind::Spare };
                }
            }
            u.data = Arc::new(d.clone());
        }
        for l in &st.links {
            if !self.cords.iter().any(|c| same(&c.link, l)) {
                self.cords.push(Cord { link: l.clone(), k: 0., born: t });
            }
        }
        // A loop has just closed: everyone in it feels it.
        let ring: Vec<String> = st.links.iter().filter(|l| st.links.iter().any(|o| o.from == l.to && o.to == l.from)).map(|l| l.from.clone()).collect();
        let new = self.cords.iter().any(|c| ring.contains(&c.link.from) && ring.contains(&c.link.to) && (c.born == t || c.born > 1e8));
        if new && ring.len() > 1 {
            let mid = ring.iter().filter_map(|id| self.unit(id)).fold(Vec2::ZERO, |a, u| a + u.at.x.to_vec2()) / ring.len() as f32;
            self.wave(pos2(mid.x, self.b.g.rest_y), 6.);
            for id in ring {
                for x in &mut self.unit_mut(&id).tiles {
                    x.heat = 1.;
                }
            }
        }
    }

    /// What lies under the hand: a small thing first, then a portrait.
    fn under(&self, p: Pos2) -> Option<Held> {
        let mut best: Option<(f32, Held)> = None;
        for u in self.units.iter().filter(|u| u.gone.is_none() && !u.foe()) {
            let row = matches!(u.home, Home::Row(_));
            for t in &u.tiles {
                let d = (t.at.x - p).length();
                let whole = !row || t.kind == Kind::Trigger;
                if d < t.size.x * 0.62 && best.as_ref().is_none_or(|b| d < b.0) {
                    // Loose triggers and abilities of your own come out alone, everything else is the unit.
                    best = Some((d, if whole { Held::Unit(u.id.clone(), u.at.x - p) } else { Held::Tile(u.id.clone(), t.key.clone(), t.at.x - p) }));
                }
            }
            if best.is_none() && (u.at.x - p).length() < self.b.g.r * 1.1 {
                best = Some((99., Held::Unit(u.id.clone(), u.at.x - p)));
            }
        }
        best.map(|b| b.1)
    }
    fn aim(&mut self) {
        let p = self.hand.at;
        let b = self.b;
        let aim = match &self.held {
            None => Aim::Home,
            Some(Held::Unit(id, _)) => {
                let line = b.g.unit_y - b.g.r * 1.1;
                self.sky = p.y < line + if self.sky { 14. } else { -14. };
                let next = self.peek();
                if self.sky {
                    let mut best: Option<(f32, String)> = None;
                    for u in self.units.iter().filter(|u| u.id != *id && u.gone.is_none() && matches!(u.home, Home::Row(_))) {
                        let (mid, far) = b.middle(&u.data);
                        let reach = far + if self.aim == Aim::Fuse(u.id.clone()) { 132. } else { 102. };
                        let d = (u.at.x + mid - p).length() / reach;
                        if d < 1. && best.as_ref().is_none_or(|b| d < b.0) {
                            best = Some((d, u.id.clone()));
                        }
                    }
                    match best {
                        Some((_, u)) if next.is_some_and(|s| s.kind == "fuse" && s.unit.as_ref() == Some(id) && s.into.as_ref() == Some(&u)) => Aim::Fuse(u),
                        _ => Aim::Home,
                    }
                } else if p.x < W * 0.5 + 10. {
                    let others = self.units.iter().filter(|u| u.id != *id && u.gone.is_none() && matches!(u.home, Home::Row(_))).count();
                    let r = ((b.slot(0).x - p.x) / b.wide()).round().max(0.) as usize;
                    Aim::Slot(r.min(others))
                } else {
                    Aim::Home
                }
            }
            Some(Held::Tile(id, key, _)) => {
                let u = self.unit(id).unwrap();
                let me = u.tile(key).unwrap();
                match me.kind {
                    Kind::Ability => {
                        // The place of a star in the rest of the chain is the place in front of it.
                        let next = self.peek().filter(|s| s.kind == "move" && s.node.as_ref() == Some(key));
                        let hit = next.and_then(|s| {
                            let h = s.held.as_ref()?;
                            let i = h.nodes.iter().position(|n| Some(&n.key) == s.before.as_ref())?;
                            let at = u.at.x + b.cell(&u.data, h.at[i]);
                            let reach = if matches!(self.aim, Aim::Before(_)) { 62. } else { 44. };
                            ((at - p).length() < reach).then(|| h.nodes[i].key.clone())
                        });
                        hit.map_or(Aim::Home, Aim::Before)
                    }
                    _ => {
                        let root = u.at.x + b.cell(&u.data, [0, 0]);
                        let reach = if self.aim == Aim::Swap { 40. } else { 30. };
                        if (root - p).length() < reach { Aim::Swap } else { Aim::Home }
                    }
                }
            }
        };
        if aim != self.aim {
            self.aim = aim;
            self.aimed = self.t;
        }
    }
    fn press(&mut self) {
        let p = self.hand.at;
        if (p - self.b.roll()).length() < 36. {
            if let Some(s) = self.take("reroll") {
                self.rolls += 1.;
                self.rolled = self.t;
                self.deal(&s);
            }
            return;
        }
        if (p - self.b.start()).length() < 46. {
            if self.take("fight").is_some() {
                self.call();
            }
            return;
        }
        self.held = self.under(p);
        self.sky = false;
        self.grabbed = self.t;
        self.aimed = self.t;
        self.hover = None;
        match self.held.clone() {
            Some(Held::Unit(id, _)) => {
                let u = self.unit_mut(&id);
                let (x, m) = (u.at.x.x, u.mass());
                u.squash.v -= 3.;
                // The floor springs up once the weight is off it.
                self.thump(x, -150. * m);
            }
            Some(Held::Tile(id, key, _)) => {
                let t = self.t;
                let u = self.unit_mut(&id);
                let _ = t;
                u.tiles.iter_mut().find(|t| t.key == key).unwrap().heat = 1.;
            }
            None => {}
        }
    }
    fn release(&mut self) {
        let Some(held) = self.held.take() else { return };
        let aim = std::mem::replace(&mut self.aim, Aim::Home);
        self.aimed = self.t;
        match (held, aim) {
            (Held::Unit(id, _), Aim::Slot(r)) => {
                let fits = self.peek().is_some_and(|s| ["place", "slide"].contains(&s.kind.as_str()) && s.unit.as_ref() == Some(&id) && s.rank == Some(r));
                if fits {
                    let kind = self.peek().unwrap().kind.clone();
                    let s = self.take(&kind).unwrap();
                    self.unit_mut(&id).air = true;
                    self.sync(&s.state);
                    if s.offer.is_some() {
                        self.deal = Some(self.t + 0.5);
                    }
                }
            }
            (Held::Unit(id, _), Aim::Fuse(into)) => {
                let s = self.take("fuse").unwrap();
                let i = self.units.iter().position(|u| u.id == id).unwrap();
                let mut ghost = self.units.remove(i);
                let tiles = std::mem::take(&mut ghost.tiles);
                let t = self.t;
                let b = self.b;
                let u = self.unit_mut(&into);
                u.tiles.extend(tiles);
                let d = s.state.team.iter().find(|x| x.id == into).unwrap();
                let center = u.at.x + b.middle(d).0;
                let start = u.tiles.iter().map(|t| (t.key.clone(), t.at.x - center, t.size.x)).collect();
                self.merge = Some(Merge { t, into, from: ghost.at.x, ghost, center, start });
                self.sync(&s.state);
                if s.offer.is_some() {
                    self.deal = Some(self.t + WHIRL + 0.25);
                }
            }
            (Held::Tile(id, key, _), Aim::Before(x)) => {
                let s = self.take("move").unwrap();
                self.sync(&s.state);
                let at = self.unit(&id).unwrap().tile(&key).unwrap().at.x;
                self.wave(at, 2.6);
                for t in &mut self.unit_mut(&id).tiles {
                    if t.key == key || t.key == x {
                        t.heat = 1.;
                    }
                }
            }
            (Held::Tile(id, ..), Aim::Swap) => {
                let s = self.take("swap").unwrap();
                self.sync(&s.state);
                let u = self.unit_mut(&id);
                let at = u.at.x;
                for t in &mut u.tiles {
                    // They swing around each other into each other's place.
                    if t.kind == Kind::Trigger {
                        t.heat = 1.;
                    } else if t.kind == Kind::Spare {
                        t.at.v += vec2(-120., -420.);
                    }
                }
                let root = self.b.cell(&s.state.team[0], [0, 0]);
                self.wave(at + root, 2.4);
            }
            _ => {}
        }
    }
    /// The fight is on: what is left of the shop drops away, the enemies come down.
    fn call(&mut self) {
        let t = self.t;
        self.fight = Some(t);
        self.hover = None;
        for u in self.units.iter_mut().filter(|u| matches!(u.home, Home::Offer(_)) && u.gone.is_none()) {
            u.gone = Some(t);
        }
        let foes = self.foes.clone();
        for (i, (d, x)) in foes.iter().enumerate() {
            self.spawn(d, Home::Foe(*x), pos2(*x, self.b.g.unit_y - 900. - 520. * i as f32), 0.);
        }
    }

    fn watch(&mut self) {
        // Hovering needs a moment of rest, so passing over things stays quiet.
        let p = self.hand.at;
        let t = self.t;
        let mut now = None;
        if self.held.is_none() && self.fight.is_none() && self.merge.is_none() {
            for u in self.units.iter().filter(|u| u.gone.is_none()) {
                for x in &u.tiles {
                    if (x.at.x - p).length() < x.size.x * 0.6 {
                        now = Some((u.id.clone(), x.key.clone()));
                    }
                }
            }
        }
        match (&now, &mut self.near) {
            (Some(n), Some(o)) if n.0 == o.0 && n.1 == o.1 => {}
            _ => self.near = now.clone().map(|n| (n.0, n.1, t)),
        }
        let ripe = self.near.as_ref().filter(|n| t - n.2 > 0.2);
        match (&mut self.hover, ripe) {
            (Some(h), Some(n)) if h.unit == n.0 && h.tile == n.1 => h.until = t,
            (h, Some(n)) => *h = Some(Hover { unit: n.0.clone(), tile: n.1.clone(), since: t, until: t }),
            (Some(h), None) if t - h.until > 0.25 => self.hover = None,
            _ => {}
        }
        // A session step that only looks.
        let from = self.step + 1;
        if let (Some(h), Some(s)) = (&self.hover, self.s.steps.get(from)) {
            let tile = s.node.as_deref().unwrap_or("");
            let mine = if tile == "trigger" { h.tile.starts_with("t:") } else { h.tile == tile };
            if s.kind == "hover" && s.unit.as_ref() == Some(&h.unit) && mine {
                self.step = from;
                self.log.push((from, t));
            }
        }
    }

    pub fn step(&mut self, hand: Hand) {
        self.t += DT;
        let t = self.t;
        let was = self.hand.down;
        self.hand = hand;
        if self.deal.is_some_and(|d| t >= d) {
            self.deal = None;
            if let Some(s) = self.take("deal") {
                self.deal(&s);
            }
        }
        if self.held.is_some() {
            self.aim();
        }
        if hand.down && !was {
            self.press();
            self.aim();
        } else if !hand.down && was {
            self.release();
        }
        self.watch();
        self.roll.pull(self.rolls, 1.9, 0.62);
        let b = self.b;
        ease(&mut self.near_roll, (1. - ramp((hand.at - b.roll()).length(), 30., 60.)) * self.held.is_none() as i32 as f32, 14.);
        ease(&mut self.near_fight, (1. - ramp((hand.at - b.start()).length(), 40., 60.)) * self.held.is_none() as i32 as f32, 14.);
        ease(&mut self.shop, if self.fight.is_some() { 0. } else { 1. }, 6.);
        self.stats();
        self.bodies();
        self.stars();
        self.links();
        self.ground();
        self.units.retain(|u| u.gone.is_none_or(|g| t - g < 0.4));
        if self.merge.as_ref().is_some_and(|m| t - m.t > WHIRL) {
            self.merge = None;
        }
    }

    /// Where each unit of the row belongs right now, given what the hand is doing.
    fn places(&self) -> Vec<(String, Pos2)> {
        let mut row: Vec<_> = self.units.iter().filter_map(|u| match u.home {
            Home::Row(i) if u.gone.is_none() => Some((i, u.id.clone())),
            _ => None,
        }).collect();
        row.sort();
        if let Some(id) = self.held_unit() {
            match &self.aim {
                Aim::Slot(r) => {
                    row.retain(|x| x.1 != id);
                    row.insert((*r).min(row.len()), (0, id.into()));
                }
                Aim::Fuse(_) => row.retain(|x| x.1 != id),
                _ => {}
            }
        }
        row.into_iter().enumerate().map(|(i, x)| (x.1, self.b.slot(i))).collect()
    }
    fn bodies(&mut self) {
        let t = self.t;
        let b = self.b;
        let places = self.places();
        let held = self.held_unit().map(|s| s.to_string());
        let aim = self.aim.clone();
        let hand = self.hand.at;
        let from_offer = held.as_ref().and_then(|h| self.unit(h)).is_some_and(|u| matches!(u.home, Home::Offer(_)));
        // Where the constellation that has caught something is.
        let catch = if let Aim::Fuse(u) = &aim { self.unit(u).map(|u| u.at.x + b.middle(&u.data).0) } else { None };
        let grab = match &self.held {
            Some(Held::Unit(_, g)) => *g * (0.35 + 0.65 * (-(t - self.grabbed) * 5.).exp()),
            _ => Vec2::ZERO,
        };
        let hold_tile = match &self.held {
            Some(Held::Tile(u, ..)) => Some(u.clone()),
            _ => None,
        };
        let looks = self.hover.as_ref().filter(|h| t - h.until < 0.1).map(|h| {
            let mut near = vec![h.unit.clone()];
            if h.tile.starts_with("t:") {
                near.extend(self.cords.iter().filter(|c| c.link.from == h.unit || c.link.to == h.unit).flat_map(|c| [c.link.from.clone(), c.link.to.clone()]));
            }
            near
        });
        let whirl = self.merge.as_ref().map(|m| (m.into.clone(), t - m.t));
        let floor = self.floor.clone();
        let floor_at = |x: f32| floor[(x / 10.).clamp(0., FLOOR as f32 - 1.) as usize];
        let mut hits = vec![];
        for u in &mut self.units {
            let me = held.as_ref() == Some(&u.id) && u.gone.is_none();
            let mine = matches!(u.home, Home::Row(_));
            let mut place = match u.home {
                Home::Row(_) => places.iter().find(|p| p.0 == u.id).map_or(u.at.x, |p| p.1),
                Home::Offer(i) => b.offer(i),
                Home::Foe(x) => pos2(x, b.g.unit_y),
            };
            place.y += floor_at(u.at.x.x);
            let mut size = 1.;
            let m = u.mass();
            if me {
                let p = hand + grab;
                let to = match aim {
                    // The free place in the row draws it down and in.
                    Aim::Slot(r) => {
                        size = 1.;
                        let s = b.slot(r);
                        pos2(mix(p.x, s.x, 0.26), mix(p.y, s.y - 30., 0.55))
                    }
                    Aim::Fuse(_) => {
                        size = 0.46;
                        p + (catch.unwrap() - p) * 0.12
                    }
                    _ => {
                        let up = smooth(ramp(b.g.unit_y - 30. - hand.y, 0., 130.));
                        size = mix(1., 0.6, up);
                        p + (place - p) * 0.05
                    }
                };
                u.at.pull(to, 5.6 / m.powf(0.4), 0.74);
                u.air = true;
            } else if let Some(g) = u.gone {
                // The floor lets go of it.
                u.at.v.y += 5200. * DT;
                u.at.x.y += u.at.v.y * DT;
                let _ = g;
            } else if u.air && (u.at.x.y < place.y) && ((u.at.x.x - place.x).abs() < 90. || u.at.x.y < place.y - 200.) && !matches!(whirl, Some((ref w, _)) if *w == u.id) {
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
                u.at.pull(place, 3.3 / m.powf(0.25), 0.66);
            }
            u.size.pull(size, 4.2, 0.7);
            u.squash.pull(0., 4.6, 0.3);
            let lean = if me { (u.at.v.x * 0.00042).clamp(-0.4, 0.4) } else { (u.at.v.x * 0.00022).clamp(-0.2, 0.2) };
            u.tilt.pull(lean, 3.4, 0.42);
            ease(&mut u.own, (mine || me && matches!(aim, Aim::Slot(_) | Aim::Fuse(_))) as i32 as f32, 11.);
            let lum = if me {
                1.
            } else if let Some(n) = &looks {
                if n.contains(&u.id) { 1. } else { 0.3 }
            } else if held.is_some() {
                if mine { 0.95 } else { 0.24 }
            } else if let Some(h) = &hold_tile {
                if *h == u.id { 1. } else { 0.24 }
            } else if let Some((w, _)) = &whirl {
                if *w == u.id { 1. } else { 0.3 }
            } else {
                1.
            };
            ease(&mut u.lum, lum, 9.);
            let could = held.is_some() && !me && mine && u.gone.is_none();
            let caught = matches!(&aim, Aim::Fuse(x) if *x == u.id);
            ease(&mut u.open, could as i32 as f32, 9.);
            ease(&mut u.caught, caught as i32 as f32, 12.);
            let well = if me { 1. } else if caught { 0.42 } else if could { 0.34 } else if matches!(&whirl, Some((w, a)) if *w == u.id && *a < WHIRL * BURST) { 1.5 } else { 0. };
            let rate = if well > u.well { 7. } else { 10. };
            ease(&mut u.well, well, rate);
        }
        let _ = from_offer;
        for (at, v, foe) in hits {
            self.thump(at.x, v.min(1300.) * if foe { 0.42 } else { 0.3 });
            self.wave(pos2(at.x, b.floor_y()), (v * 0.0016).min(if foe { 8. } else { 2.2 }));
        }
        // The portrait of the lighter one falls into the heavier one.
        if let Some(mut m) = self.merge.take() {
            let q = (t - m.t) / FALL;
            let to = self.unit(&m.into).map_or(m.from, |u| u.at.x);
            if q < 1. {
                let q2 = q.powf(1.9);
                let d = to - m.from;
                m.ghost.at.x = mixp(m.from, to, q2) + d.normalized().rot90() * (q * PI).sin() * 58. * if d.x > 0. { 1. } else { -1. };
                m.ghost.size.x = mix(0.46, 0.3, q);
            } else if q - DT / FALL < 1. {
                self.wave(to, 3.5);
                self.thump(to.x, 330.);
                let u = self.unit_mut(&m.into);
                u.squash.v += 9.;
                let (p, hp) = (u.data.p, u.data.hp);
                u.p.v = p;
                u.hp.v = hp;
                u.p.hit = t;
                u.hp.hit = t;
            }
            let q = (t - m.t) / WHIRL;
            if q >= BURST && q - DT / WHIRL < BURST {
                self.wave(m.center, 13.);
                self.thump(m.center.x, 260.);
                for x in &mut self.unit_mut(&m.into).tiles {
                    x.heat = 1.;
                }
            }
            self.merge = Some(m);
        }
    }
    /// Numbers under the portrait. While a fusion is on offer the visitor's wait under the ones they will join.
    fn stats(&mut self) {
        let b = self.b;
        let catch = if let Aim::Fuse(u) = &self.aim { self.unit(u).map(|u| u.at.x) } else { None };
        let me = self.held_unit().map(|s| s.to_string());
        for u in &mut self.units {
            for right in [false, true] {
                let to = match catch {
                    Some(c) if me.as_ref() == Some(&u.id) => c + b.stat(right) + vec2(0., 33.),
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
                    s.at.x = mixp(end + vec2(0., 33.), end, q);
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
        let next = self.peek().cloned();
        let me = self.held_unit().map(|s| s.to_string());
        let mass = me.as_ref().and_then(|m| self.unit(m)).map(|u| (u.at.x - vec2(0., 20.), u.mass()));
        // The joined shape, while a constellation has caught something.
        let joined = match &aim {
            Aim::Fuse(into) => next.as_ref().and_then(|s| s.state.team.iter().find(|x| x.id == *into)).and_then(|d| Some((into.clone(), b.goals(d), self.unit(into)?.at.x))),
            _ => None,
        };
        let merge = self.merge.clone();
        let fight = self.fight;
        for u in &mut self.units {
            let mine = me.as_ref() == Some(&u.id);
            let into = joined.as_ref().filter(|j| mine || j.0 == u.id);
            let mut goals = match into {
                Some(j) => b.goals(next.as_ref().unwrap().state.team.iter().find(|x| x.id == j.0).unwrap()),
                None => b.goals(&u.data),
            };
            let root = into.map_or(u.at.x, |j| j.2);
            let k = if into.is_some() { 1. } else { 0.36 + 0.64 * u.size.x };
            // An ability in the hand: the rest of the chain closes up, or opens for it.
            if let Some(Held::Tile(id, key, _)) = &held {
                if *id == u.id {
                    let torn = u.tile(key).unwrap().loose;
                    if let (Some(s), true) = (&next, torn && !key.starts_with("t:")) {
                        let after = matches!(aim, Aim::Before(_)).then(|| b.goals(s.state.team.iter().find(|x| x.id == *id).unwrap()));
                        if let Some(a) = after {
                            goals = a;
                        } else if let Some(h) = &s.held {
                            for (n, at) in h.nodes.iter().zip(&h.at) {
                                if let Some(g) = goals.iter_mut().find(|g| g.key == n.key) {
                                    g.off = b.cell(&u.data, *at);
                                }
                            }
                        }
                    }
                    if aim == Aim::Swap {
                        let (a, c) = (format!("t:{}", u.data.trigger), key.clone());
                        let (i, j) = (goals.iter().position(|g| g.key == a).unwrap(), goals.iter().position(|g| g.key == c).unwrap());
                        let (x, y) = ((goals[i].off, goals[i].size), (goals[j].off, goals[j].size));
                        (goals[i].off, goals[i].size) = y;
                        (goals[j].off, goals[j].size) = x;
                    }
                }
            }
            let whirl = merge.as_ref().filter(|m| m.into == u.id);
            let (uv, id, open, moving) = (u.at.v, u.id.clone(), u.open, u.air);
            for (i, x) in u.tiles.iter_mut().enumerate() {
                ease(&mut x.heat, 0., 3.2);
                let Some(g) = goals.iter().find(|g| g.key == x.key) else { continue };
                let mut to = root + g.off * k;
                let mut size = g.size * k;
                if let Some(m) = whirl {
                    // Two systems catch each other: in, around, and out into one shape.
                    let q = (t - m.t) / WHIRL;
                    let (_, from, s0) = m.start.iter().find(|s| s.0 == x.key).unwrap();
                    let pos = |q: f32| {
                        let (turn, tight) = orbit(q);
                        let off = *from + (root + g.off - m.center - *from) * smooth(ramp(q, 0., 0.45));
                        m.center + Rot2::from_angle(turn) * off * tight
                    };
                    let now = pos(q);
                    x.at.v = (now - x.at.x) / DT * 0.35;
                    x.at.x = now;
                    x.size = Dial::at(mix(*s0, g.size, smooth(q / 0.5)) * (0.42 + 0.58 * orbit(q).1));
                    continue;
                }
                if let Some(f) = fight.filter(|_| x.kind == Kind::Spare) {
                    // Triggers that were not chosen sink behind the active one.
                    let q = smooth(ramp(t, f + 0.1, 0.5));
                    to = root + b.cell(&u.data, [0, 0]) + (g.off - b.cell(&u.data, [0, 0])) * (1. - q);
                    size *= 1. - q;
                }
                let grip = match &held {
                    Some(Held::Tile(a, c, grab)) if *a == id && *c == x.key => Some(*grab),
                    _ => None,
                };
                if let Some(grab) = grip {
                    let p = hand + grab * 0.4;
                    let place = to;
                    let pull = (p - place).length();
                    if !x.loose && pull > 58. {
                        // The link gives way.
                        x.loose = true;
                        x.heat = 1.;
                        x.at.v += (p - place) * 9.;
                    }
                    to = match aim {
                        Aim::Before(_) | Aim::Swap => p + (place - p) * 0.62,
                        // Still tied: it stretches, but does not follow all the way.
                        _ if !x.loose => place + (p - place) * 0.66,
                        _ => p,
                    };
                    size = if x.key.starts_with("t:") { size.max(b.g.rest * 0.6) } else { size * 1.06 };
                    x.at.pull(to, 7.5, 0.62);
                    x.size.pull(size, 6., 0.6);
                    continue;
                }
                if into.is_some() {
                    if mine {
                        // Drawn to its new place, held back by the hand.
                        to += (u.at.x - to) * 0.1 + Vec2::angled(t * 7. + i as f32) * 1.6;
                    } else {
                        to += Vec2::angled(t * 7. + 2. + i as f32) * 1.2;
                    }
                } else if let (Some((c, m)), true) = (mass, open > 0.01) {
                    // Everything loose leans towards the weight in the hand.
                    let d = c - to;
                    to += d.normalized() * 15. * open * m.sqrt() * (-(d.length() / 330.).powi(2)).exp();
                }
                // The further out, the longer it swings.
                let far = (-g.off.y / b.g.rest - 2.).max(0.) * 0.22 + (i as f32 * 0.05);
                let (hz, damp) = if mine { (4.6 / (1. + far), 0.5) } else if moving { (5. / (1. + far), 0.55) } else { (3.9 / (1. + 0.6 * far), 0.46) };
                // Carried along, with only part of the drag of open air.
                x.at.x += uv * DT * 0.55;
                x.at.pull(to, hz, damp);
                x.size.pull(size, 4.5, 0.6);
            }
        }
    }
    fn links(&mut self) {
        let t = self.t;
        let hover = self.hover.clone().filter(|h| t - h.until < 0.1 && self.unit(&h.unit).is_some_and(|u| u.active().key == h.tile));
        // A unit over the row already reaches for whoever it would wake.
        let preview: Vec<Link> = match (&self.aim, self.held_unit(), self.peek()) {
            (Aim::Slot(r), Some(id), Some(s)) if s.unit.as_deref() == Some(id) && s.rank == Some(*r) && s.kind == "place" => s.state.links.iter().filter(|l| l.from == id || l.to == id).cloned().collect(),
            _ => vec![],
        };
        for l in &preview {
            if !self.cords.iter().any(|c| same(&c.link, l)) {
                self.cords.push(Cord { link: l.clone(), k: 0., born: 1e9 });
            }
        }
        let now = self.s.steps[self.step].state.links.clone();
        let busy = self.held.is_some() || self.merge.is_some() || self.fight.is_some();
        for c in &mut self.cords {
            let real = now.iter().any(|l| same(l, &c.link));
            if real && c.born > 1e8 {
                c.born = t;
            }
            let ring = now.iter().any(|l| l.from == c.link.to && l.to == c.link.from);
            let fresh = real && !busy && t - c.born < if ring { 3.2 } else { 1.5 };
            let seen = real && !busy && hover.as_ref().is_some_and(|h| h.unit == c.link.from || h.unit == c.link.to);
            let maybe = preview.iter().any(|l| same(l, &c.link));
            let goal = if seen || fresh { 1. } else if maybe { 0.55 } else { 0. };
            let rate = if goal > c.k { 9. } else { 4.5 };
            ease(&mut c.k, goal, rate);
        }
        self.cords.retain(|c| c.k > 0.005 || now.iter().any(|l| same(l, &c.link)) || preview.iter().any(|l| same(l, &c.link)));
    }
    /// The floor is a tight skin. Weight dents it, landings ripple through it.
    fn ground(&mut self) {
        let mut press = vec![];
        if let (Some(id), Aim::Slot(r)) = (self.held_unit(), &self.aim) {
            let m = self.unit(id).map_or(1., |u| u.mass());
            let to = self.b.slot(*r).x;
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
        let still = if self.fight.is_some_and(|f| self.t - f > 1.2) { 2.2 } else { 1. };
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
fn parent(u: &ShopUnit, n: &ShopNode) -> String {
    if n.parent < 0 { format!("t:{}", u.trigger) } else { u.nodes[n.parent as usize].key.clone() }
}
/// What a trigger's number starts as.
pub fn source_of(trigger: &str) -> Option<&'static str> {
    match trigger {
        "start" => None,
        "strike" | "apower" => Some("power"),
        "taken" | "dealt" | "edeath" => Some("damage"),
        "ashield" | "eshield" => Some("shield"),
        _ => Some("hp"),
    }
}
