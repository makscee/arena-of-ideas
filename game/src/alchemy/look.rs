//! Draws a snapshot of the table. One thing is loud at a time: at rest the units themselves, under a pointer one node
//! and its card, with something in the hand the one place where it lands. Everything else keeps its voice down.
//! Every word sits in one card under its unit, or beside the very node it is about.
use super::card::{self, Row, Style};
use super::content;
use super::film::*;
use super::film::reading::{Recipient, Team};
use super::frame;
use super::kit::*;
use super::marks::*;
use super::pen::*;
use super::rules::{Arrow, Meet, ShopNode, ShopUnit};
use super::score::*;
use super::table::{Held, Unit, *};
use arena_alchemy::Where;
use bevy_egui::egui::{emath::Rot2, *};
use std::f32::consts::{PI, TAU};

/// A weight in the field: where, how strongly it draws dots in, how far. Below zero it pushes.
struct Well(Pos2, f32, f32);

/// Every portrait moves at its own moment, and keeps it when it goes into the fight.
pub fn clock_of(id: &str) -> f32 {
    3. * hash(id.bytes().fold(0., |a, b| a * 1.7 % 91. + b as f32))
}
/// Hands back every text it drew, and what is off screen or on top of something.
pub fn draw_table(tb: &Table, s: &mut Stage) -> (Vec<String>, Vec<String>) {
    let mut cam = Cam { shift: Vec2::ZERO, zoom: 1., about: pos2(W * 0.5, 420.) };
    for w in &tb.waves {
        let age = tb.t - w.t;
        if w.force > 3. && age < 1. {
            cam.shift += vec2((age * 71.).sin() * 0.5, (age * 57.).cos()) * w.force * 0.55 * (-age * 6.).exp();
            cam.zoom += 0.0009 * w.force * (-age * 7.).exp();
        }
    }
    if let Some(m) = &tb.merge {
        // Everything leans into the whirl, and hangs there until the seal lets it go.
        let q = (tb.t - m.t) / WHIRL;
        cam.about = m.center;
        cam.zoom += 0.035 * smooth(ramp(q, 0.05, BURST - 0.05)) * (1. - out3(ramp(q, BURST, 1. - BURST)));
    }
    // It has to be still when the fight takes over.
    if let Some(f) = tb.fight {
        let k = 1. - smooth(ramp(tb.t, f + 1., 0.4));
        cam.shift *= k;
        cam.zoom = 1. + (cam.zoom - 1.) * k;
    }
    if let Some(layout) = tb.puzzle.filter(|l|l.tall()) && let Some(start)=tb.fight {
        // The walk-in ends in the same letterbox as Film. Scale both the
        // sprites and the egui layer through the same Pen camera.
        let k=smooth(ramp(tb.t,start,0.65));
        let z=layout.size.x/W;
        cam.about=Pos2::ZERO;
        cam.zoom=mix(1.,z,k);
        cam.shift=vec2(0.,(layout.size.y-720.*z)*0.5*k);
    }
    let pen = Pen::new(cam, s);
    pen.warm();
    let mut look = Look { tb, b: tb.b, t: tb.t, pen, words: vec![], dots: vec![], low: f32::INFINITY };
    look.draw();
    let said = look.pen.seen.borrow().iter().map(|s| s.what.clone()).collect();
    (said, look.pen.check())
}

pub struct Look<'a, 'b, 'c> {
    pub tb: &'a Table,
    pub b: Board,
    pub t: f32,
    pub pen: Pen<'b, 'c>,
    /// The small words beside nodes on this frame.
    words: Vec<Word>,
    /// Where the ability in the hand could go.
    dots: Vec<Pos2>,
    /// No card goes below this.
    low: f32,
}
/// What the gallery points out.
pub struct Marks<'a> {
    pub chosen: &'a str,
    pub linked: &'a [String],
    pub changed: &'a [String],
}
/// One row of the shelf, `y` lower than a table stands: the units as the shop shows them, and what the hand rests on.
pub fn draw_row(tb: &Table, s: &mut Stage, y: f32, bottom: f32, marks: &Marks, inspect: bool) -> (Vec<String>, Vec<String>) {
    let pen = Pen::new(Cam { shift: vec2(0., y), zoom: 1., about: Pos2::ZERO }, s);
    let mut look = Look { tb, b: tb.b, t: tb.t, pen, words: vec![], dots: vec![], low: bottom - y };
    look.stand(marks);
    // Text collection and pairwise overlap checks are only for game.state().
    if !inspect {
        return (vec![], vec![]);
    }
    let said = look.pen.seen.borrow().iter().map(|s| s.what.clone()).collect();
    (said, look.pen.check())
}
struct Word {
    s: String,
    at: Pos2,
    side: Side,
    size: f32,
    c: Color32,
    k: f32,
    /// It stands on a node of its own unit, which steps back for it.
    over: bool,
}
/// Leave the reach tab clear of arrows without changing the tile's hit area.
fn tile_room(x: &Tile) -> Rect {
    let mut r = Rect::from_center_size(x.at.x, Vec2::splat(x.size.x));
    if x.kind != Kind::Ability && content::rules().rules_version >= 2 {
        r.max.y += 11.;
    }
    r
}
impl Word {
    fn room(&self, pen: &Pen) -> Rect {
        let w = pen.width(&self.s, self.size);
        let x = match self.side {
            Side::Left => self.at.x,
            Side::Mid => self.at.x - w * 0.5,
            Side::Right => self.at.x - w,
        };
        Rect::from_x_y_ranges(x - 1.0..=x + w + 1., self.at.y - self.size * 0.4..=self.at.y + self.size * 0.4)
    }
}
const NAMED: Style = Style { name: 17., line: 20., icon: 0., step: 48., two: true, even: false, mid: true };
/// A whole unit: one line for each node, in the order they fire.
const LISTED: Style = Style { name: 17., line: 17., icon: 21., step: 25., two: false, even: false, mid: false };
/// Ours and theirs, the same two colours as the rows of a fight.
fn side_ink(foe: bool) -> Color32 {
    if foe { RIGHT } else { LEFT }
}
/// An unavailable Source also stops every descendant, including a new Self arrow.
fn stopped(u: &ShopUnit, n: &ShopNode) -> bool {
    reading::missing_source(&u.trigger, &u.nodes, n, |x| (x.whom.as_str(), x.parent as usize))
}
fn destination<'a>(u: &'a ShopUnit, n: &'a ShopNode) -> Recipient<'a> {
    if stopped(u, n) { return Recipient { whom: "no-source", team: Team::Missing }; }
    let r = reading::recipient(&u.trigger, &n.whom, n.foe);
    if u.nodes.get(n.parent as usize).is_some_and(|p| p.whom == n.whom) { r.inherited() } else { r }
}
/// An open Same socket inherits this parent's endpoint. Summons replace it.
fn outlet<'a>(u: &'a ShopUnit, a: &'a Arrow) -> Recipient<'a> {
    let parent = u.nodes.iter().find(|n| n.key == a.from);
    if let Some(n) = parent {
        if stopped(u, n) { return Recipient { whom: "no-source", team: Team::Missing }; }
        if a.says == "same" {
            return match n.ability.as_str() {
                "treant" => Recipient { whom: "treant:same", team: Team::Ally },
                "reanimate" => Recipient { whom: "reanimate:same", team: Team::Ally },
                _ => destination(u, n).inherited(),
            };
        }
    }
    reading::recipient(&u.trigger, &a.says, a.foe)
}
fn label<'a>(r: Recipient<'a>, fallback: &'a str, foe: bool) -> (&'static str, Color32) {
    if content::rules().rules_version >= 2 {
        (content::side(r.whom), r.team.ink(false))
    } else {
        (content::side(fallback), tint(side_ink(foe), Color32::WHITE, 0.2))
    }
}
fn way(d: &str) -> Vec2 {
    match d {
        "U" => vec2(0., -1.),
        "R" => vec2(1., 0.),
        "D" => vec2(0., 1.),
        _ => vec2(-1., 0.),
    }
}

impl Look<'_, '_, '_> {
    fn stand(&mut self, marks: &Marks) {
        let tb = self.tb;
        let g = self.b.g;
        let mut taken: Vec<Rect> = tb.units.iter().flat_map(|u| &u.tiles).map(tile_room).collect();
        self.words = self.sides(&mut taken);
        self.lean();
        let wide = self.b.shelf.unwrap_or(W);
        let y = self.b.floor_y();
        let ground: Vec<_> = (0..=20).map(|i| (pos2(wide * i as f32 / 20., y), 0.05 + 0.22 * (i as f32 / 20. * PI).sin())).collect();
        self.pen.trail(&ground, 2.2, Color32::from_rgb(92, 112, 190));
        for (i, u) in tb.units.iter().enumerate() {
            let name = &u.data.looks[0];
            let (r, chosen) = (g.r * 1.27, name == marks.chosen);
            if chosen || marks.linked.contains(name) {
                let c = if chosen { Color32::WHITE } else { LEFT };
                for j in 0..4 {
                    let a = self.t * 0.06 + j as f32 / 4.;
                    self.pen.arc(u.at.x, r, if chosen { 3.4 } else { 2.4 }, a, a + if chosen { 0.17 } else { 0.07 }, c, if chosen { 0.95 } else { 0.8 });
                }
                self.pen.glow(u.at.x, r * 1.5, c, if chosen { 0.16 } else { 0.05 });
            }
            self.body(u, i as f32 * 0.02);
        }
        for u in &tb.units {
            self.shape(u);
            let name = &u.data.looks[0];
            let changed = marks.changed.contains(name);
            let c = if changed { GOLD } else if name == marks.chosen { Color32::WHITE } else { ICE };
            let says = content::called(name);
            let size = 14.5f32.min((g.r * 2. + g.pad - 8.) / self.pen.width(&says, 1.));
            self.pen.settled(true);
            self.pen.num(&says, pos2(u.at.x.x, y + g.stat * 1.16 + 16.), Side::Mid, size, c, c, if changed || name == marks.chosen { 1. } else { 0.72 }, c, 0.);
        }
        for w in &self.words {
            self.pen.settled(true);
            self.pen.num(&w.s, w.at, w.side, w.size, w.c, w.c, w.k, w.c, 0.);
        }
        self.card();
    }
    /// At the edge of the table a word leans on its own node rather than off the screen.
    fn lean(&mut self) {
        let wide = self.b.shelf.unwrap_or(W);
        for i in 0..self.words.len() {
            let room = self.words[i].room(&self.pen);
            self.words[i].at.x += (6. - room.left()).max(0.) - (room.right() - wide + 6.).max(0.);
        }
    }
    fn draw(&mut self) {
        let tb = self.tb;
        let g = self.b.g;
        let mut taken: Vec<Rect> = tb.units.iter().filter(|u| self.shown(u) > 0.3).flat_map(|u| &u.tiles).map(tile_room).collect();
        self.words = self.turned(&mut taken);
        self.words.extend(self.sides(&mut taken));
        if let (Some(l), Some(Held::Tile(id, key, _))) = (&tb.lift, &tb.held) {
            if let Some(u) = tb.unit(id).filter(|u| u.tile(key).is_some_and(|x| x.loose)) {
                self.dots = l.places.iter().map(|p| tb.place_at(u, p)).collect();
            }
        }
        self.words.extend(self.places());
        self.lean();
        backdrop(&self.pen, &g, self.t, 1., 1. - tb.shop, 1. - tb.shop);
        self.field();
        if tb.puzzle.is_none() || tb.fight.is_some() {
            floor(&self.pen, &g, 1., &|x| tb.floor_at(x));
            self.dust();
        }
        if let Some(p) = tb.puzzle {
            if tb.fight.is_none() { p.draw(&self.pen, tb); }
        } else if self.b.shelf.is_none() {
            self.goals();
            self.seats();
            if !tb.over() {
                self.buttons();
            }
            let moving = std::mem::replace(&mut self.pen.cam, Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO });
            frame::draw(&self.pen, tb);
            self.pen.cam = moving;
        }
        // The one in the hand goes over everyone else.
        let held = tb.held.as_ref().map(|h| h.unit());
        let top = |i: &usize| held == Some(tb.units[*i].id.as_str()) || tb.merge.as_ref().is_some_and(|m| m.into == tb.units[*i].id);
        let mut ids: Vec<usize> = (0..tb.units.len()).collect();
        ids.sort_by_key(top);
        for i in &ids {
            self.body(&tb.units[*i], *i as f32 * 0.02 + if top(i) { 3. } else { 0. });
        }
        self.whirl(false);
        self.ropes(false);
        for i in &ids {
            self.shape(&tb.units[*i]);
        }
        self.ropes(true);
        self.whirl(true);
        self.sealing();
        if tb.puzzle.is_none() { frame::pride(&self.pen, tb); }
        self.growing();
        self.aiming();
        self.listens();
        for w in &self.words {
            self.pen.settled(true);
            self.pen.num(&w.s, w.at, w.side, w.size, w.c, w.c, w.k, w.c, 0.);
        }
        self.card();
        self.pen.cam = Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO };
        let press = if tb.hand.down { 0.84 } else { 1. };
        if self.b.shelf.is_none() {
            cursor(&self.pen, tb.hand.at, press);
        }
    }

    fn heart(&self, u: &Unit) -> Pos2 {
        u.at.x + self.b.middle(&u.data).0 * self.tb.span(u) + self.tb.loft(u)
    }
    fn wells(&self) -> Vec<Well> {
        let tb = self.tb;
        let mut all = vec![];
        for u in tb.units.iter().filter(|u| u.well.abs() > 0.01) {
            let m = u.mass().sqrt();
            if tb.held_unit() == Some(&u.id) {
                all.push(Well(u.at.x, 0.76 * u.well, 146. + 84. * m));
            } else {
                // An open fusion waits: the field around it lets go again.
                let calm = if tb.open().is_some_and(|o| o.into == u.id) && tb.held.is_none() { 0.35 } else { 1. };
                all.push(Well(self.heart(u), 0.62 * u.well * calm, 90. + 60. * m));
            }
        }
        if let Some(Held::Tile(u, k, _)) = &tb.held {
            if let Some(t) = tb.unit(u).and_then(|u| u.tile(k)) {
                all.push(Well(t.at.x, 0.62 * ramp(self.t, tb.grabbed, 0.2), 105.));
            }
        }
        all
    }
    /// From the thing in the hand to where it lands if it is let go: start, end, how much it is yours.
    fn lead(&self) -> Option<(Pos2, Pos2, f32)> {
        let tb = self.tb;
        match (tb.held.as_ref()?, &tb.aim) {
            (Held::Unit(id, _), aim) => {
                let u = tb.unit(id)?;
                let to = match aim {
                    Aim::Slot(_) => pos2(tb.slot.x, self.b.g.unit_y + tb.floor_at(tb.slot.x)),
                    Aim::Fuse(into) | Aim::Stack(into) => tb.unit(into)?.at.x,
                    Aim::Sell => self.b.coins(),
                    Aim::Bench(i) => tb.seat(*i),
                    _ => match u.home {
                        Home::Row(_) => tb.places().into_iter().find(|p| p.0 == *id)?.1,
                        Home::Bench(i) => tb.seat(i),
                        Home::Offer(i) => self.b.offer(i),
                        Home::Foe(_) => return None,
                    },
                };
                Some((u.at.x, to, u.own))
            }
            (Held::Tile(id, key, _), aim) => {
                let u = tb.unit(id)?;
                let t = u.tile(key)?;
                let to = match (aim, tb.place()) {
                    (Aim::Put(_), Some(p)) => tb.place_at(u, p),
                    (Aim::Swap, _) => u.at.x + tb.loft(u) + self.b.cell(&u.data, [0, 0]),
                    _ if key == "r" => u.at.x + self.b.rival(),
                    _ => u.at.x + tb.loft(u) + self.b.goals(&u.data, &u.data).iter().find(|g| g.key == *key)?.off,
                };
                Some((t.at.x, to, 1.))
            }
        }
    }

    /// Dots slide towards weight, crease along the taut thread, and tie into a web where the pull is strong.
    fn field(&self) {
        let tb = self.tb;
        let wells = self.wells();
        let lead = self.lead().map(|l| (l.0, l.1, ramp(self.t, tb.grabbed, 0.25)));
        let floor_y = self.b.floor_y();
        // The world goes down past a tower that grows.
        let climb = (tb.height() * 25.).rem_euclid(27.);
        let warp = |p: Pos2| {
            let mut q = p;
            let mut lit = 0f32;
            for Well(c, k, wide) in &wells {
                let d = p - *c;
                let g = (-(d.length() / wide).powi(2)).exp();
                q -= d * (k * g).min(0.86);
                lit += k.abs() * g * 0.5;
            }
            if let Some((a, b, k)) = lead {
                let ab = b - a;
                let u = c01((p - a).dot(ab) / ab.length_sq().max(1.));
                let d = p - (a + ab * u);
                let g = (-(d.length() / 46.).powi(2)).exp() * k * smooth(ab.length() / 160.);
                q -= d * 0.42 * g;
                lit += 0.24 * g;
            }
            q.y += climb;
            // Near the floor they ride its dents.
            q.y += tb.floor_at(p.x) * (-((floor_y - p.y) / 90.).powi(2)).exp();
            (q - p, lit)
        };
        let waves: Vec<Ripple> = tb.waves.iter().filter(|w| self.t - w.t < 1.3).map(|w| {
            let age = (self.t - w.t) / 1.3;
            // Still water by the time the fight takes over.
            let calm = 1. - tb.fight.map_or(0., |f| smooth(ramp(self.t, f + 0.95, 0.5)));
            (w.at, 20. + 900. * out3(age), w.force * 2.4 * (1. - age) * calm, 40. + w.force * 5., false)
        }).collect();
        dots(&self.pen, &self.b.g, self.t, mix(1., 1.3, tb.shop), &waves, &warp);
        if wells.is_empty() {
            return;
        }
        let mut m = epaint::Mesh::default();
        let ink = Color32::from_rgb(120, 150, 230);
        let n = 48usize;
        let grid: Vec<(Pos2, f32)> = (0..24 * n).map(|i| {
            let p = pos2((i % n) as f32 * 27. + 5., (i / n) as f32 * 27. + 13.);
            let (off, _) = warp(p);
            let near = wells.iter().map(|w| w.1.abs() * (-((p - w.0).length() / (w.2 * 1.05)).powi(4)).exp()).fold(0., f32::max);
            (p + off, near * 0.4)
        }).collect();
        for i in 0..grid.len() {
            for j in [i + 1, i + n] {
                if j < grid.len() && (j != i + 1 || j % n != 0) && grid[i].1 + grid[j].1 > 0.012 && grid[j].0.y < floor_y {
                    self.pen.trail_into(&mut m, &[grid[i], grid[j]], 1.5, ink);
                }
            }
        }
        self.pen.s.paint.add(Shape::mesh(m));
    }

    /// What a landing throws up, along the floor.
    fn dust(&self) {
        let y = self.b.floor_y();
        for p in &self.tb.puffs {
            let age = self.t - p.t;
            let mut m = epaint::Mesh::default();
            for i in 0..(14. * p.force) as usize {
                let h = |k: f32| hash(i as f32 * 1.7 + k + p.t);
                let a = age / (0.3 + 0.35 * h(1.));
                if a >= 1. {
                    continue;
                }
                let s = if i % 2 == 0 { 1. } else { -1. };
                let at = |a: f32| pos2(p.at.x + s * self.b.g.r * 0.7 + s * (30. + 110. * h(2.)) * p.force * out3(a), y - (4. + 34. * h(3.) * p.force) * (a * PI).sin());
                self.pen.trail_into(&mut m, &[(at((a - 0.14).max(0.)), 0.), (at(a), 0.75 * (1. - a))], 3., if h(4.) > 0.5 { ICE } else { LEFT });
            }
            self.pen.s.paint.add(Shape::mesh(m));
        }
    }
    /// Where it lands: a waiting ring in the floor, or gold around whoever can take it.
    fn goals(&self) {
        let tb = self.tb;
        let g = self.b.g;
        if tb.slot_k > 0.02 {
            let at = pos2(tb.slot.x, g.unit_y + tb.floor_at(tb.slot.x));
            let turn = self.t * 0.05;
            for i in 0..12 {
                let a = turn + i as f32 / 12.;
                self.pen.arc(at, g.r * 1.1, 3., a, a + 0.05, LEFT, 0.8 * tb.slot_k);
            }
            let y = self.b.floor_y();
            let dent: Vec<_> = (-12..=12).map(|i| {
                let x = at.x + i as f32 * 9.;
                (pos2(x, y + tb.floor_at(x)), tb.slot_k * (1. - (i as f32 / 12.).powi(2)))
            }).collect();
            self.pen.trail(&dent, 4.4, LEFT);
            self.pen.trail(&dent.iter().map(|p| (p.0 + vec2(0., 8.), p.1 * 0.3)).collect::<Vec<_>>(), 22., LEFT);
        }
        // Both ways in show themselves: the ground on your side, and every sky that can take it.
        let full = tb.row().len() >= content::rules().team_size && tb.held_unit().and_then(|h| tb.unit(h)).is_some_and(|u| !u.ours());
        let ask = tb.units.iter().filter(|u| tb.held_unit() == Some(&u.id)).map(|u| u.well.abs()).fold(0., f32::max) * (1. - tb.slot_k) * if matches!(tb.aim, Aim::Fuse(_) | Aim::Stack(_) | Aim::Sell | Aim::Bench(_)) || full { 0.2 } else { 1. };
        // An offer sees as many places as a team has, those that are taken and those that are not.
        let offer = tb.held_unit().and_then(|h| tb.unit(h)).filter(|u| !u.ours() && tb.rich());
        if let Some(me) = offer {
            let k = me.well.abs().min(1.) * if matches!(tb.aim, Aim::Fuse(_) | Aim::Stack(_)) { 0.25 } else { 1. };
            let y = self.b.floor_y();
            let row = tb.places();
            let mut all: Vec<(f32, f32, f32)> = row.iter().filter(|p| p.0 != me.id).filter_map(|p| Some((p.1.x, self.b.wide(&tb.unit(&p.0)?.data) * 0.5 - 7., 0.65))).collect();
            let mut left = row.iter().filter_map(|p| Some(p.1.x - self.b.wide(&tb.unit(&p.0)?.data) * 0.5)).fold(W * 0.5 - g.gap, f32::min);
            let free = content::rules().team_size.saturating_sub(row.len());
            let each = ((left - 14.) / free.max(1) as f32).clamp(16., g.r * 2. + g.pad);
            for _ in 0..free {
                all.push((left - each * 0.5, each * 0.5 - 5., 0.75));
                left -= each;
            }
            for (x, half, lit) in all {
                let line: Vec<_> = (0..=8).map(|i| {
                    let x = x + half * (i as f32 / 4. - 1.);
                    (pos2(x, y + tb.floor_at(x)), k * lit * 0.6)
                }).collect();
                self.pen.trail(&line, 3.4, LEFT);
                self.pen.trail(&line.iter().map(|p| (p.0 + vec2(0., 7.), p.1 * 0.3)).collect::<Vec<_>>(), 16., LEFT);
            }
        }
        if ask > 0.02 && offer.is_none() {
            let y = self.b.floor_y();
            let line: Vec<_> = (0..=30).map(|i| {
                let u = i as f32 / 30.;
                let x = mix(20., W * 0.5 - g.gap * 0.6, u);
                (pos2(x, y + tb.floor_at(x)), ask * 0.4 * (1. - (2. * u - 1.).powi(4)) * (0.8 + 0.2 * (self.t * 5. - u * 9.).sin()))
            }).collect();
            self.pen.trail(&line, 3.4, LEFT);
            self.pen.trail(&line.iter().map(|p| (p.0 + vec2(0., 7.), p.1 * 0.3)).collect::<Vec<_>>(), 20., LEFT);
        }
        for u in tb.units.iter().filter(|u| u.open > 0.02 || u.caught > 0.02) {
            // The same ability would grow: that node calls, not the whole constellation.
            if tb.stacks(&u.id).is_some() {
                continue;
            }
            let (mut mid, mut r) = (self.b.middle(&u.data).0 * tb.span(u), self.b.halo(&u.data) * tb.span(u));
            if let (Aim::Fuse(_) | Aim::Stack(_), Some(j)) = (&tb.aim, &tb.joined) {
                let q = smooth(u.caught);
                mid += (self.b.middle(&j[0]).0 * tb.span(u) - mid) * q;
                r = mix(r, self.b.halo(&j[0]) * tb.span(u), q);
            }
            // On the ground it is an offer, among the stars a call.
            let up = mix(0.62, 1., self.sky());
            let other = if matches!(&tb.aim, Aim::Fuse(x) | Aim::Stack(x) if *x != u.id) { 0.25 } else { 1. };
            invite(&self.pen, u.at.x + mid, r + 1.6 * (self.t * 3. + u.at.x.x).sin(), self.t, smooth(u.caught), u.open.max(u.caught) * up * other);
        }
        self.repel();
        let Some((a, b, own)) = self.lead().filter(|_| tb.held_unit().is_some() && matches!(tb.aim, Aim::Home | Aim::Shun(_) | Aim::Full)) else { return };
        // Let go here and it flies back.
        let k = ramp(self.t, tb.grabbed + 0.05, 0.2) * ramp((b - a).length(), 26., 60.);
        let small = tb.held_unit().and_then(|h| tb.unit(h)).filter(|u| u.benched()).map_or(1., |_| WAITS);
        self.pen.ring(b, g.r * 1.1 * small, 2.2, tint(ICE, LEFT, own), 0.4 * k);
    }
    /// Every ability the one in the hand could be stacked on, and the level it would have.
    fn growing(&self) {
        let tb = self.tb;
        for u in tb.units.iter().filter(|u| u.open > 0.02 || u.caught > 0.02) {
            let Some(x) = tb.stacks(&u.id).and_then(|k| u.tile(&k)) else { continue };
            let other = if matches!(&tb.aim, Aim::Fuse(y) | Aim::Stack(y) if *y != u.id) { 0.25 } else { 1. };
            let k = u.open.max(u.caught) * mix(0.62, 1., self.sky()) * other;
            lift(&self.pen, x.at.x, x.size.x, self.t, smooth(u.caught), k);
            if let (true, Some(j)) = (u.caught > 0.3, &tb.joined) {
                let level = j[0].nodes.iter().find(|n| n.key == x.key).map_or(x.level, |n| n.level);
                let q = back(ramp(self.t, tb.aimed, 0.2));
                self.pen.settled(false);
                self.pen.num(&format!("+{level}"), x.at.x + vec2(x.size.x * 0.5 + 12., 0.), Side::Left, self.b.g.rest * 0.5 * q, Color32::WHITE, GOLD, u.caught, GOLD, 0.8);
            }
        }
    }
    /// Two of one colour: the field between them bulges and holds them apart.
    fn repel(&self) {
        let tb = self.tb;
        let Some(me) = tb.held_unit().and_then(|h| tb.unit(h)) else { return };
        for u in tb.units.iter().filter(|u| u.shun > 0.02 && u.id != me.id) {
            let Some(shared) = u.data.colors.iter().find(|c| me.data.colors.contains(c)) else { continue };
            let c = bright(content::house_rgb(shared));
            let (a, b) = (self.heart(u), me.at.x);
            let d = (b - a).normalized();
            let at = (d.angle() / TAU + 0.25).rem_euclid(1.);
            let r0 = self.b.halo(&u.data) * tb.span(u);
            for j in 0..4 {
                // Lines of force pressed between them, facing both ways.
                let q = (self.t * 1.6 + j as f32 / 4.).fract();
                let k = u.shun * (q * PI).sin();
                self.pen.arc(a, r0 - 14. + 26. * q, 3.2, at - 0.13, at + 0.13, c, 1.1 * k);
                self.pen.arc(b, me.size.x * self.b.g.r * 1.1 + 8. + 20. * (1. - q), 3., at + 0.5 - 0.15, at + 0.5 + 0.15, c, 0.9 * k);
            }
            let m = a + d * (r0 + 10.);
            self.pen.glow(m, 80., c, 0.4 * u.shun);
            // The colour they share, lit in both rims.
            for (x, z) in [(u.at.x, tb.span(u)), (b, me.size.x)] {
                self.pen.ring(x, self.b.g.r * z * 1.02, 9., c, 0.5 * u.shun * (0.7 + 0.3 * (self.t * 14.).sin()));
            }
        }
    }
    /// 0 when the hand carries along the ground, 1 among the stars.
    fn sky(&self) -> f32 {
        smooth(ramp(self.b.g.unit_y - 40. - self.tb.hand.at.y, 0., 90.))
    }

    fn buttons(&mut self) {
        let tb = self.tb;
        let t = self.t;
        let held = if tb.held.is_some() || tb.merge.is_some() { 0.3 } else { 1. };
        // Reroll: two arrows chasing each other.
        let at = self.b.roll();
        let pop = (1. - ramp(t - tb.rolled, 0., 0.45)).powi(2);
        let k = tb.shop * held * (0.45 + 0.55 * tb.near_roll.max(pop));
        let r = 17. * (1. + 0.12 * tb.near_roll + 0.2 * pop);
        let spin = tb.roll.x + 0.06 * tb.near_roll;
        let c = tint(ICE, Color32::WHITE, pop);
        for h in [0., 0.5] {
            self.pen.arc(at, r, 3.6, spin + h + 0.06, spin + h + 0.4, c, 1.2 * k);
            let a = (spin + h + 0.43 - 0.25) * TAU;
            let tip = at + Vec2::angled(a) * r;
            let dir = Vec2::angled(a + PI * 0.5);
            let out = Vec2::angled(a);
            let mut m = epaint::Mesh::default();
            for p in [tip + dir * 7., tip - dir * 4. + out * 7., tip - dir * 4. - out * 7.] {
                m.colored_vertex(self.pen.cam.at(p), fade(c, 1.1 * k));
            }
            m.add_triangle(0, 1, 2);
            self.pen.s.paint.add(Shape::mesh(m));
        }
        self.pen.glow(at, 46., ICE, 0.16 * k + 0.4 * pop);
        // The battle's own counter, with a blade in it until the fight starts.
        let at = self.b.start();
        let r = (self.b.g.gap.min(100.) * 0.5).max(33.);
        let gone = tb.fight.map_or(0., |f| smooth(ramp(t, f + 0.15, 0.4)));
        let hit = tb.fight.map_or(0., |f| (1. - ramp(t, f, 0.5)).powi(2));
        let on = tb.near_fight * (1. - gone);
        let ready = if tb.row().is_empty() { 0.35 } else { 1. };
        let turn = gone * 0.5;
        let shut = tint(ICE, LEFT, 0.8 * on);
        for i in 0..10 {
            let a = turn + i as f32 / 10. + 0.012;
            self.pen.arc(at, r + 4. * on + 5. * hit, 3. + 2. * on, a, a + 0.076, shut, mix(0.2 + 0.75 * on, 0.2, gone) * mix(held * ready, 1., gone));
        }
        go_icon(&self.pen, at + vec2(12. * hit, 0.), 1. + 0.16 * on + 0.5 * hit, tint(tint(ICE, LEFT, 0.3), Color32::WHITE, on), (0.8 + 0.2 * on) * held * ready * (1. - gone));
        self.pen.glow(at, 70., LEFT, 0.22 * on + 0.8 * hit);
        if hit > 0. && tb.fight.is_some() {
            self.pen.ring(at, r + 150. * (1. - hit), 7. * hit + 1., Color32::WHITE, hit);
        }
        // What is in the hand would hit them. They are not here yet, but this is the way to them.
        let foe = if content::rules().rules_version >= 2 {
            self.inspected().is_some_and(|(_, r)| r.team == Team::Foe)
        } else { tb.place().is_some_and(|p| p.foe && self.aims()) };
        if foe {
            let q = ramp(t, tb.aimed, 0.12);
            self.pen.ring(at, r + 5., 3.4, RIGHT, 0.9 * q);
            self.pen.glow(at, r * 2.2, RIGHT, 0.25 * q);
        }
        if gone > 0. {
            self.pen.num("0/10", at, Side::Mid, r * 1.4 / 2.4, tint(ICE, Color32::WHITE, 0.6), ICE, 0.95 * gone, ICE, 0.5);
        }
    }

    /// How brightly things rest: well lit in the shop, the battle's own light in the fight.
    fn rest(&self, fight: f32, shop: f32) -> f32 {
        mix(fight, shop, self.tb.shop)
    }
    fn shown(&self, u: &Unit) -> f32 {
        let born = if u.foe() { ramp(u.at.x.y, -160., 160.) } else { ramp(u.at.x.y, 60., 170.).max(ramp(self.t, u.born + 0.25, 0.1)) };
        born * if u.benched() { self.tb.shop } else { 1. } * on(self.t >= u.born) * u.gone.map_or(1., |g| 1. - ramp(self.t, g, 0.17))
    }
    fn side(&self, u: &Unit) -> Color32 {
        if u.foe() { RIGHT } else { tint(ICE, LEFT, u.own) }
    }
    /// The heroes in a unit right now: one of them may still be landing, or only be on offer.
    fn layers(&self, u: &Unit) -> (Vec<Layer>, f32) {
        let tb = self.tb;
        let t = self.t;
        let mut all: Vec<Layer> = u.data.looks.iter().map(|l| Layer { look: l.clone(), alpha: 1., turn: 0., size: 1. }).collect();
        let mut open = u.apart;
        if let Some(m) = tb.merge.as_ref().filter(|m| m.into == u.id) {
            let n = m.ghost.data.looks.len();
            let age = t - m.t;
            if age < FALL {
                all.truncate(all.len() - n);
                open = 0.;
            } else {
                // Landed, it spins against the other until they come to rest. Not one yet: they breathe apart.
                let q = ramp(age, FALL, WHIRL * BURST - FALL + 0.25);
                let len = all.len();
                for (i, l) in all.iter_mut().enumerate() {
                    let new = i >= len - n;
                    let s = if new { 1. } else { -1. };
                    l.turn = s * (1. - smooth(q)) * 5. + s * 0.16 * u.apart * (t * 1.3).sin();
                    l.size = if new { mix(0.5, 1., back(ramp(age, FALL, 0.5))) } else { 1. } + s * 0.06 * u.apart * (1. + (t * 2.2).sin());
                }
                open = open.max(1. - q);
            }
        } else {
            let q = ramp(t, u.sealed, 0.32);
            if q < 1. {
                for (i, l) in all.iter_mut().enumerate() {
                    let s = if i % 2 == 0 { 1. } else { -1. };
                    l.size = 1. + s * 0.12 * (1. - back(q));
                    l.turn = s * 0.14 * (1. - q);
                }
            }
        }
        if let (Aim::Fuse(into), Some(v)) = (&tb.aim, tb.held_unit().and_then(|h| tb.unit(h))) {
            if *into == u.id {
                for l in &v.data.looks {
                    all.push(Layer { look: l.clone(), alpha: u.caught * (0.55 + 0.12 * (t * 5.).sin()), turn: 0.1 * (t * 2.).sin(), size: 0.96 + 0.04 * (t * 5.).sin() });
                }
                open = u.caught;
            }
        }
        (all, open)
    }

    fn body(&mut self, u: &Unit, depth: f32) {
        let g = self.b.g;
        let t = self.t;
        let me = self.tb.held_unit() == Some(&u.id);
        let show = self.shown(u);
        let look = look_rgb(&u.data.looks[0]);
        let c = bright(look);
        let team = self.side(u);
        let tb_shop = self.tb.shop;
        let fell = u.squash.x;
        let stretch = vec2(1. + 0.055 * fell, 1. - 0.065 * fell);
        let r = g.r * u.size.x;
        let lit = self.rest(0.62, 0.9).max(on(me)) * u.lum * show;
        let at = u.at.x + vec2(0., g.r * 0.065 * fell);
        self.pen.glow(at + vec2(18. * (t * 0.4 + at.x).sin(), 0.), 230., tint(color(look), team, 0.15), 0.04 * lit);
        self.pen.glow(at, r * 2.3, c, 0.03 * show + 0.14 * on(me));
        // Its light on the floor, fainter the higher it is.
        let up = (self.b.floor_y() - at.y - r * 1.1).max(0.);
        let foot = self.tb.puzzle.filter(|_|self.tb.fight.is_none()).map_or(g.unit_y,|p|p.y(u.home)) + g.r * 1.02 + self.tb.floor_at(at.x);
        let foot = pos2(at.x, foot);
        self.pen.trail(&[(foot - vec2(g.r * 1.2, 0.), 0.), (foot, 0.1 * lit * (1. - ramp(up, 0., 200.))), (foot + vec2(g.r * 1.2, 0.), 0.)], 5., c);
        let rim = r * 1.1 * stretch.x.min(stretch.y).min(1.);
        // Yours wear your colour. Nobody's wear only that of their house.
        let mine = if self.b.shelf.is_some() && u.row() { 0. } else if u.foe() { 1. } else { u.own.max(on(me)).max(1. - tb_shop) };
        self.pen.arc(at, rim, 2.6, 0., 1., team, 0.12 * lit);
        self.pen.arc(at, rim, 4.4, 0., 1., team, mix(0.0, 1.05, mine) * lit);
        if u.caught > 0.01 || me {
            self.pen.ring(at, rim, 12., team, 0.2 * u.caught.max(0.7 * on(me)));
        }
        let (layers, open) = self.layers(u);
        let looks: Vec<String> = layers.iter().map(|l| l.look.clone()).collect();
        house_ring(&self.pen, at, r * stretch.x.min(stretch.y).min(1.), &looks, open, 0.9 * lit);
        let mut b = Body::new(&looks, at, r, t + if u.foe() { phase(&u.id) } else { clock_of(&u.id) - u.lag });
        b.layers = layers;
        b.face = if u.foe() { -1. } else { 1. };
        b.stretch = stretch;
        b.turn = -u.tilt.x;
        b.alpha = lit;
        b.depth = depth;
        b.flash = 0.35 * (1. - ramp(t - u.p.hit, 0., 0.3)).powi(2) + 0.6 * (1. - ramp(t - u.sealed, 0., 0.3)).powi(2);
        self.pen.body(b);
        self.ice(u, at, rim, lit);
        self.signs(u, at, r, lit, me);
        // Sealed: the two halves of the rim weld.
        let q = ramp(t, u.sealed, 0.6);
        if q < 1. {
            self.pen.ring(at, rim, 9. * (1. - q) + 2., Color32::WHITE, 1. - q);
            self.pen.ring(at, rim + 90. * out3(q), 6. * (1. - q) + 1., GOLD, 1. - q);
            self.pen.glow(at, r * 2.6, GOLD, 0.7 * (1. - q));
        }
        // Power and HP.
        // At the end of a run it is no longer about them.
        let last = if self.tb.over() { 1. - ramp(t, self.tb.hold - 0.5, 0.4) } else { 1. };
        let k = self.rest(0.62, 0.95).max(on(me)) * u.lum * show * last;
        let plus = if let (true, Aim::Fuse(_) | Aim::Stack(_)) = (me, &self.tb.aim) { ramp(t, self.tb.aimed, 0.15) } else { 0. };
        for (s, c) in [(&u.p, GOLD), (&u.hp, LIFE)] {
            // On the same ability its own numbers do not count: a stack only adds the level.
            let k = if matches!(self.tb.aim, Aim::Stack(_)) { k * (1. - plus) } else { k };
            self.stat(s, c, mix(g.stat * mix(0.45, 1., u.size.x), g.stat * 0.68, plus), k * (1. - 0.25 * plus), plus > 0.5);
        }
    }
    /// What a portrait wears in the shop: its tier at the foot of the rim, and the sign that it may fuse.
    fn signs(&self, u: &Unit, at: Pos2, r: f32, lit: f32, me: bool) {
        let k = self.tb.shop * lit * if self.tb.over() { 0. } else { 1. };
        if self.tb.puzzle.is_some() || u.foe() || k < 0.01 {
            return;
        }
        let z = (r / 48.).clamp(0.62, 1.15);
        let n = u.data.looks.iter().map(|l| content::tier(l)).max().unwrap_or(0);
        let rim = r * 1.1;
        if n > 0 {
            numeral(&self.pen, at + vec2(0., rim), n, 14. * z.max(0.8), k);
        }
        if me && matches!(self.tb.aim, Aim::Fuse(_) | Aim::Stack(_)) {
            return;
        }
        let p = at + Vec2::angled(-0.27 * PI) * rim;
        // That is what is missing.
        let miss = self.tb.why().is_some_and(|w| matches!(w.what, Some(Meet::Green(a, b)) if a && w.host.as_ref() == Some(&u.id) || b && w.guest == u.id));
        if miss {
            let k = k * (0.6 + 0.4 * (self.t * 9.).sin());
            self.pen.s.paint.circle_filled(self.pen.cam.at(p), 11. * z, fade(INK, k));
            for i in 0..6 {
                self.pen.arc(p, 10. * z, 2.2, i as f32 / 6., i as f32 / 6. + 0.1, GOLD, k);
            }
        }
        if self.b.shelf.is_some() && u.row() { return; }
        let q = u.proven;
        if q > 0.02 && u.data.nodes.len() < content::rules().max_abilities {
            // It has just earned it: the sign pops onto the rim.
            fuses(&self.pen, p, 10.5 * z * (1. + 1.6 * (q * PI).sin() * on(q < 0.98)), LEFT, k * q);
        }
    }
    /// The same in words, for the card.
    fn fuses(&self, u: &Unit) -> Option<Row> {
        if self.tb.puzzle.is_some() || self.b.shelf.is_some() && u.row() { return None; }
        let full = u.data.nodes.len() >= content::rules().max_abilities;
        let (says, c) = if full { (content::ui("full").replace("{}", &content::rules().max_abilities.to_string()), ICE) } else if u.data.raw.battles > 0 { (content::ui("can").into(), LEFT) } else { (content::ui("cannot").into(), ICE) };
        (!u.foe()).then(|| Row { name: Some(says), ink: Some(tint(c, Color32::WHITE, 0.1)), ..Default::default() })
    }
    /// The bench: small places behind a full team. Who stands there is ours but does not fight.
    fn seats(&self) {
        let tb = self.tb;
        let g = self.b.g;
        let asked = tb.held_unit().and_then(|h| tb.unit(h)).filter(|u| u.ours() || tb.rich());
        let call = asked.map_or(0., |u| u.well.abs().min(1.));
        let mut ends: Option<(f32, f32)> = None;
        for i in 0..tb.run.bench.len() {
            let k = tb.shop * on(!tb.over()) * tb.seats[i];
            if k < 0.01 {
                continue;
            }
            let c = tb.seat(i);
            ends = Some((ends.map_or(c.x, |e| e.0.max(c.x)), c.x));
            let here = tb.aim == Aim::Bench(i);
            let free = tb.on_bench(i).is_none_or(|u| asked.is_some_and(|a| a.id == u.id));
            let r = g.r * 1.1 * WAITS;
            let lit = mix(0.35, if free || asked.is_some_and(|u| u.ours()) { 0.8 } else { 0.35 }, call).max(on(here));
            let line: Vec<_> = (0..=10).map(|j| {
                let q = j as f32 / 5. - 1.;
                let x = c.x + r * 1.05 * q;
                (pos2(x, self.b.floor_y() + tb.floor_at(x)), k * lit * (1. - 0.6 * q.abs()))
            }).collect();
            self.pen.trail(&line, 3.2, LEFT);
            self.pen.trail(&line.iter().map(|p| (p.0 + vec2(0., 6.), p.1 * 0.3)).collect::<Vec<_>>(), 14., LEFT);
            if free || here {
                let turn = self.t * 0.05;
                for j in 0..12 {
                    let a = turn + j as f32 / 12.;
                    self.pen.arc(c, r, 3., a, a + 0.05, LEFT, k * mix(0.3, 0.6, call).max(0.95 * on(here)));
                }
            }
        }
        // A card needs the place of the word.
        let Some((a, b)) = ends.filter(|_| tb.looks().is_none() && tb.why().is_none()) else { return };
        self.pen.settled(true);
        // Under the numbers of whoever stands there.
        let y = self.b.floor_y() + if tb.units.iter().any(|u| u.benched()) { g.stat * 1.16 + 8. } else { 15. };
        self.pen.num(content::ui("bench"), pos2((a + b) * 0.5, y), Side::Mid, 13., ICE, ICE, tb.shop * tb.seats[0].max(tb.seats[1]) * mix(0.6, 1., call), ICE, 0.);
    }
    /// Kept for later: its time stands still under a cold rim.
    fn ice(&self, u: &Unit, at: Pos2, rim: f32, lit: f32) {
        if u.frost < 0.01 {
            return;
        }
        let q = back(u.frost.min(1.));
        let cold = Color32::from_rgb(150, 214, 255);
        self.pen.arc(at, rim + 1., 5., 0., 1., cold, 0.85 * u.frost * lit);
        self.pen.glow(at, rim * 1.7, cold, 0.2 * u.frost * lit);
        for i in 0..18 {
            let h = |k: f32| hash(i as f32 * 2.7 + k);
            let a = (i as f32 + 0.5 * h(1.)) / 18. * TAU;
            let d = Vec2::angled(a);
            let len = (7. + 13. * h(2.)) * q;
            let root = at + d * (rim - 1.);
            let side = d.rot90() * (3. + 3. * h(3.));
            let mut m = epaint::Mesh::default();
            for (p, k) in [(root + side, 0.55), (root + d * len, 1.), (root - side, 0.85)] {
                m.colored_vertex(self.pen.cam.at(p), fade(tint(cold, Color32::WHITE, 0.5 * k), 0.9 * k * u.frost * lit));
            }
            m.add_triangle(0, 1, 2);
            self.pen.s.paint.add(Shape::mesh(m));
        }
    }
    fn stat(&self, s: &Stat, c: Color32, size: f32, k: f32, plus: bool) {
        let hit = (1. - ramp(self.t - s.hit, 0., 0.5)).powi(2);
        let text = if plus { format!("+{}", s.v) } else { short(s.v) };
        let size = size.min(self.b.g.r * 1.02 / (0.6 * text.len() as f32) * 1.15);
        self.pen.num(&text, s.at.x, Side::Mid, size * (1. + 0.5 * hit), tint(c, Color32::WHITE, hit), c, k.max(hit), c, 0.4 + 2. * hit);
    }

    /// A link: an elastic that thins as it stretches and bows when one end moves.
    fn elastic(&self, a: &Tile, b: &Tile, c: Color32, k: f32) {
        let (p, q) = (a.at.x, b.at.x);
        let d = q - p;
        let len = d.length().max(1.);
        let dir = d / len;
        let reach = |s: f32, round: bool| s * 0.5 * if round { 1. } else { 1. / dir.x.abs().max(dir.y.abs()).max(0.01) };
        let (s, e) = (p + dir * reach(a.size.x, a.kind != Kind::Ability), q - dir * reach(b.size.x, false));
        if (e - s).dot(dir) < 1. {
            return;
        }
        let rest = self.b.g.rest;
        let over = (len / rest - 1.).max(0.);
        let bow = dir.rot90() * ((b.at.v - a.at.v).dot(dir.rot90()) * 0.02).clamp(-14., 14.);
        let w = 4. / (1. + over * 0.9);
        let hot = over.min(1.);
        let pts: Vec<_> = (0..=10).map(|i| {
            let u = i as f32 / 10.;
            (mixp(s, e, u) + bow * (u * PI).sin(), 0.7 * k * (1. + 0.7 * hot))
        }).collect();
        self.pen.trail(&pts, w, tint(c, Color32::WHITE, 0.35 * hot + b.heat * 0.5));
        if hot > 0.2 {
            self.pen.trail(&pts, w * 3., light(c, 0.4 * hot));
        }
    }
    fn shape(&mut self, u: &Unit) {
        let tb = self.tb;
        let t = self.t;
        let show = self.shown(u);
        let whirl = tb.merge.as_ref().filter(|m| m.into == u.id && m.open.is_none()).map(|m| (t - m.t) / WHIRL);
        // In the whirl the stars are light, not plates.
        let star = whirl.map_or(0., |q| smooth(ramp(q, 0.06, 0.16)) * (1. - ramp(q, BURST - 0.02, 0.1)));
        let k = self.rest(0.7, 0.98) * u.lum * show;
        let team = self.side(u);
        let me = tb.held_unit() == Some(&u.id);
        let caught = me && matches!(tb.aim, Aim::Fuse(_) | Aim::Stack(_));
        let hover = tb.looks().filter(|h| h.unit == u.id);
        let now = tb.shown(u);
        let part = tb.held_tile(&u.id);
        let speaks = part.is_some() || hover.is_some();
        // Links: an elastic from each ability to what comes before it.
        if !caught {
            for n in &now.nodes {
                let Some(x) = u.tile(&n.key) else { continue };
                let from = if n.parent < 0 { "t" } else { now.nodes[n.parent as usize].key.as_str() };
                let Some(p) = u.tile(from) else { continue };
                self.elastic(p, x, bright(ability_rgb(&x.icon)), k * (1. - 0.6 * star));
            }
        } else if let (Aim::Fuse(into), Some(j)) = (&tb.aim, &tb.joined) {
            // The visitor's stars, already tied to their new places, and still to the hand.
            if let Some(host) = tb.unit(into) {
                let q = ramp(t, tb.aimed + 0.12, 0.3);
                for n in &j[0].nodes {
                    let Some(x) = u.tile(&n.key) else { continue };
                    let from = if n.parent < 0 { "t" } else { j[0].nodes[n.parent as usize].key.as_str() };
                    let Some(p) = host.tile(from).filter(|_| from == "t" || u.tile(from).is_none()).or(u.tile(from)) else { continue };
                    self.elastic(p, x, bright(ability_rgb(&x.icon)), 1.2 * q);
                }
            }
        }
        for x in &u.tiles {
            let trigger = x.kind != Kind::Ability;
            if let Some(b) = x.burn {
                self.burn(x, t - b);
                continue;
            }
            let rival = x.kind == Kind::Rival;
            let inside = part == Some(x.key.as_str());
            let seen = hover.is_some_and(|h| h.tile == x.key);
            let fired = (x.heat * 0.9).max(if inside { 0.55 } else { 0. }).max(if seen { 0.12 } else { 0. });
            let kk = k * if rival && !seen && !inside { 0.6 } else { 1. };
            // A word beside a neighbour's node needs this place: it steps back for as long.
            let room = tile_room(x);
            let kk = kk * self.words.iter().filter(|w| !speaks || w.over && hover.is_some()).filter(|w| w.room(&self.pen).intersects(room)).map(|w| 1. - 0.85 * ramp(w.k, 0., 0.6)).fold(1., f32::min);
            let kk = kk * if !speaks && self.dots.iter().any(|d| room.contains(*d)) { 0.3 } else { 1. };
            let c = if trigger { content::trigger_ink(&x.icon, team) } else { bright(ability_rgb(&x.icon)) };
            if star > 0. {
                self.pen.glow(x.at.x, x.size.x * 1.5, c, 0.9 * star);
                self.pen.glow(x.at.x, x.size.x * 0.6, Color32::WHITE, 1.3 * star);
            }
            if star >= 1. || x.size.x <= 3. {
                continue;
            }
            let small = x.size.x < 26.;
            let kk = kk * (1. - star);
            let f = fired.min(1.);
            // In the shop a level is only worth a word once it is not the first.
            let clear = if small { 0. } else if x.level > 1 { mix(1., 0.75, tb.shop) } else { 1. - tb.shop };
            // Keep the hovered destination readable even when its own tile
            // stays bright. The level tab extends beyond the bottom right.
            let clear = if !trigger && x.level > 1 {
                let badge = Rect::from_min_max(x.at.x + vec2(-4., 0.), room.max + vec2(5., 3.));
                clear * self.words.iter().filter(|w| w.room(&self.pen).intersects(badge))
                    .map(|w| 1. - ramp(w.k, 0., 0.6)).fold(1., f32::min)
            } else { clear };
            self.pen.settled(!x.loose && x.heat < 0.05 && x.at.v.length() < 4.);
            plate(&self.pen, x.at.x, x.size.x, trigger, &x.icon, (!trigger).then_some((x.level, clear)), team, 0., kk);
            if f > 0.01 {
                self.frame(x, 0., light(c, 0.3 * f * kk), fade(tint(c, Color32::WHITE, 0.5 * f), f * kk), 2.4);
                self.pen.glow(x.at.x, x.size.x * 1.5, c, 0.3 * f * kk);
                let up = if !trigger { x.size.x * 0.06 * clear } else { 0. };
                self.pen.icon(trigger, &x.icon, x.at.x - vec2(0., up), x.size.x * if trigger && of_theirs(&x.icon) { 0.62 } else { 0.7 }, light(Color32::WHITE, 0.6 * f * kk));
            }
            if trigger && content::rules().rules_version >= 2 && x.size.x > 14. {
                let trg = if rival { tb.open().map_or(u.data.raw.trigger, |m| m.ways[1].raw.trigger) } else { u.data.raw.trigger };
                reach_tag(&self.pen, x.at.x, x.size.x, &x.icon, content::rules().triggers[&trg].r#where, kk * tb.shop);
            }
            if caught || x.heat > 0.05 {
                self.pen.glow(x.at.x, x.size.x * 1.3, c, 0.16 + 0.3 * x.heat);
            }
            let up = ramp(t, u.grown.1, 0.75);
            if up < 1. && u.grown.0 == x.key {
                self.pen.ring(x.at.x, x.size.x * (0.6 + 1.1 * out3(up)), 7. * (1. - up) + 1., GOLD, 1. - up);
                self.pen.glow(x.at.x, x.size.x * 2.4, GOLD, 0.8 * (1. - up).powi(2));
                let at = x.at.x - vec2(0., x.size.x * (0.75 + 0.35 * out3(up)));
                self.pen.settled(false);
                self.pen.num(&x.level.to_string(), at, Side::Mid, x.size.x * 0.62 * back(ramp(up, 0., 0.25)), Color32::WHITE, GOLD, 1. - ramp(up, 0.7, 0.3), GOLD, 0.8);
            }
            if seen {
                self.frame(x, 9., Color32::TRANSPARENT, fade(Color32::WHITE, 0.85), 1.8);
            }
            if tb.open().is_some_and(|m| m.into == u.id && !inside && now.nodes.iter().any(|n| n.key == x.key && m.turned(n))) {
                // The fusion has turned it to somebody else.
                self.frame(x, 9., Color32::TRANSPARENT, fade(GOLD, 0.75 * ramp(t, tb.open().unwrap().open.unwrap(), 0.35)), 2.);
            }
        }
        if let Some(h) = hover.filter(|h| tb.held.is_none() && (h.tile.is_empty() || h.tile == "t")) {
            self.firing(u, t - h.since - 0.2);
        }
    }
    /// The outline of a node, `more` pixels wider than it is.
    fn frame(&self, x: &Tile, more: f32, fill: Color32, edge: Color32, w: f32) {
        let s = x.size.x + more;
        if x.kind != Kind::Ability && of_theirs(&x.icon) {
            return self.pen.gem(x.at.x, s, fill, edge, w);
        }
        self.pen.plate(Rect::from_center_size(x.at.x, Vec2::splat(s)), s * if x.kind != Kind::Ability { 0.5 } else { 0.25 }, fill, edge, w);
    }
    /// The hand rests on a unit: one light runs through it from the trigger, the way it fires, and after a while again.
    fn firing(&self, u: &Unit, age: f32) {
        const STEP: f32 = 0.24;
        let chain = u.data.chain();
        let age = age.rem_euclid(chain.len() as f32 * STEP + 2.8) * on(age >= 0.);
        let glow = |x: &Tile, since: f32, c: Color32| {
            if since >= 0. {
                self.frame(x, 3., Color32::TRANSPARENT, fade(tint(c, Color32::WHITE, 0.6), (1. - ramp(since, 0., 0.45)).powi(2)), 2.6);
                self.pen.glow(x.at.x, x.size.x * 1.2, c, 0.35 * (1. - ramp(since, 0., 0.45)).powi(2));
            }
        };
        if age <= 0. {
            return;
        }
        if u.tiles.is_empty() {return;}
        glow(u.root(), age, content::trigger_ink(&u.root().icon, self.side(u)));
        for (i, n) in chain.iter().enumerate() {
            let from = if n.parent < 0 { "t" } else { u.data.nodes[n.parent as usize].key.as_str() };
            let (Some(a), Some(b)) = (u.tile(from), u.tile(&n.key)) else { continue };
            let q = age / STEP - i as f32;
            let c = bright(ability_rgb(&b.icon));
            if (0.0..1.).contains(&q) {
                self.spark(&[a.at.x, b.at.x], q, c, 0.7);
            }
            glow(b, (q - 1.) * STEP, c);
        }
    }
    /// The trigger that was not chosen: it chars, crumbles and drifts up as sparks.
    fn burn(&self, x: &Tile, age: f32) {
        let q = ramp(age, 0., 0.42);
        let c = tint(Color32::WHITE, tint(EMBER, HOT, q), ramp(age, 0., 0.2));
        let k = (1. - q).powf(0.7);
        plate(&self.pen, x.at.x + vec2((age * 70.).sin() * 2., 0.), x.size.x * (1. - 0.25 * q), true, &x.icon, None, c, 0.7 * (1. - q), k);
        self.pen.glow(x.at.x, x.size.x * 1.9, HOT, 0.75 * k);
        let mut m = epaint::Mesh::default();
        for i in 0..34 {
            let h = |k: f32| hash(i as f32 * 2.3 + k);
            let d = Vec2::angled(h(1.) * TAU);
            let born = 0.3 * h(2.);
            let a = (age - born) / (0.3 + 0.4 * h(3.));
            if !(0.0..1.).contains(&a) {
                continue;
            }
            let at = |a: f32| x.at.x + d * x.size.x * 0.5 * (1. - 0.3 * a) + vec2(18. * (a * 5. + h(4.) * 6.).sin() * a, -110. * a * (0.5 + h(5.)));
            self.pen.trail_into(&mut m, &[(at((a - 0.09).max(0.)), 0.), (at(a), 1. - a)], 2.8, if h(6.) > 0.6 { Color32::WHITE } else { EMBER });
        }
        self.pen.s.paint.add(Shape::mesh(m));
    }

    /// Who wakes whom. Always there while it is true: quiet at rest, bright when asked for, slack when it breaks.
    fn ropes(&self, limp: bool) {
        let tb = self.tb;
        let t = self.t;
        let mut order: Vec<&super::ropes::Rope> = tb.ropes.iter().filter(|r| r.k > 0.006 && (r.taut < 0.5) == limp).collect();
        order.sort_by(|a, b| a.k.total_cmp(&b.k));
        for r in order {
            let (Some(a), Some(b)) = (tb.unit(&r.link.from), tb.unit(&r.link.to)) else { continue };
            let (Some(x), y) = (a.tile(&r.link.node), b.root()) else { continue };
            let pts = r.curve(x, y, self.b.g.rest);
            // It wears the colour of the ability that pulls it.
            let c = tint(bright(ability_rgb(&x.icon)), Color32::WHITE, 0.08);
            let k = r.k * mix(0.9, 1., r.taut) * if limp { 1. } else { a.lum.clamp(0.75, 1.) };
            let n = pts.len() as f32 - 1.;
            // A dark edge lifts it off whatever it passes.
            self.pen.s.paint.add(Shape::line(pts.iter().map(|p| self.pen.cam.at(*p)).collect(), Stroke::new(6., Color32::from_black_alpha((120. * k.min(1.)) as u8))));
            self.pen.trail(&pts.iter().enumerate().map(|(i, p)| (*p, k * mix(0.75, 1., i as f32 / n))).collect::<Vec<_>>(), 3., c);
            // It hangs from the ability and hooks into the trigger.
            self.pen.s.paint.circle_filled(self.pen.cam.at(pts[0]), 3., fade(c, 1.2 * k));
            if r.taut > 0.5 {
                let e = pts[30];
                let d = (e - pts[28]).normalized();
                let z = (self.b.g.rest / 72.).max(0.7);
                let mut m = epaint::Mesh::default();
                for q in [e + d * 3., e - d * 8. * z + d.rot90() * 5.5 * z, e - d * 8. * z - d.rot90() * 5.5 * z] {
                    m.colored_vertex(self.pen.cam.at(q), fade(c, 1.2 * k));
                }
                m.add_triangle(0, 1, 2);
                self.pen.s.paint.add(Shape::mesh(m));
                // Asked for, a light runs from the one that pulls to the one that wakes.
                let loud = ramp(r.k, 0.55, 0.2);
                if loud > 0. && !self.looped(r) {
                    let run = r.run;
                    self.spark(&pts, run, c, 0.7 * loud * r.taut);
                }
                // Just tied.
                let new = 1. - ramp(t, r.tied + 0.2, 0.5);
                if new > 0. && new < 1. {
                    self.pen.ring(e, 10. + 34. * (1. - new), 4. * new + 1., c, new * k);
                }
            }
        }
        if !limp {
            self.circles();
        }
    }
    fn looped(&self, r: &super::ropes::Rope) -> bool {
        self.tb.ropes.iter().any(|o| o.link.from == r.link.to && o.link.to == r.link.from && o.taut > 0.5)
    }
    /// A loop: one light goes round and round through both.
    fn circles(&self) {
        let tb = self.tb;
        let t = self.t;
        for (i, a) in tb.ropes.iter().enumerate() {
            let Some(b) = tb.ropes.iter().skip(i + 1).find(|b| b.link.from == a.link.to && b.link.to == a.link.from) else { continue };
            let k = a.k.min(b.k) * a.taut.min(b.taut);
            if k < 0.05 || a.link.maybe || b.link.maybe {
                continue;
            }
            let mut path = vec![];
            for r in [a, b] {
                let (Some(u), Some(v)) = (tb.unit(&r.link.from), tb.unit(&r.link.to)) else { return };
                let Some(x) = u.tile(&r.link.node) else { return };
                path.push(u.root().at.x);
                path.push(x.at.x);
                path.extend(r.curve(x, v.root(), self.b.g.rest));
            }
            path.push(path[0]);
            // It bursts into being, races, and settles into its beat.
            let age = t - a.born.max(b.born);
            let new = (-age * 1.6).exp();
            if new > 0.02 {
                self.pen.trail(&path.iter().map(|p| (*p, 0.9 * new * k)).collect::<Vec<_>>(), 5., Color32::WHITE);
                self.pen.trail(&path.iter().map(|p| (*p, 0.5 * new * k)).collect::<Vec<_>>(), 26., LEFT);
            }
            let run = t * 0.4 + 1.1 * (1. - new);
            self.spark(&path, run.fract(), LEFT, 0.9 * k + 1.2 * new);
        }
    }
    fn spark(&self, pts: &[Pos2], u: f32, c: Color32, k: f32) {
        let total: f32 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        let at = |u: f32| {
            let mut d = c01(u) * total;
            for w in pts.windows(2) {
                let l = (w[1] - w[0]).length();
                if d <= l {
                    return mixp(w[0], w[1], d / l.max(0.01));
                }
                d -= l;
            }
            *pts.last().unwrap()
        };
        let tail = (90. / total.max(1.)).min(0.5);
        let line: Vec<_> = (0..=14).map(|i| {
            let f = i as f32 / 14.;
            (at(u - tail * (1. - f)), k * f * f)
        }).collect();
        self.pen.trail(&line, 6., c);
        self.pen.trail(&line, 2.4, Color32::WHITE);
        self.pen.glow(at(u), 26., c, 0.8 * k);
        self.pen.glow(at(u), 8., Color32::WHITE, 1.2 * k);
    }

    /// Two star systems catch each other: streaks on the way in, a flash on the way out.
    fn whirl(&mut self, over: bool) {
        let mut bodies = vec![];
        self.whirling(over, &mut bodies);
        for b in bodies {
            self.pen.body(b);
        }
    }
    fn whirling(&self, over: bool, bodies: &mut Vec<Body>) {
        let Some(m) = self.tb.merge.as_ref().filter(|m| m.open.is_none()) else { return };
        let Some(u) = self.tb.unit(&m.into) else { return };
        let q = (self.t - m.t) / WHIRL;
        let c = m.center;
        if !over {
            // The lighter portrait falls into the heavier one.
            let f = (self.t - m.t) / FALL;
            if f < 1. {
                let g = &m.ghost;
                let r = self.b.g.r * g.size.x;
                let col = bright(look_rgb(&g.data.looks[0]));
                let mut b = Body::new(&g.data.looks, g.at.x, r, self.t + clock_of(&g.id));
                b.depth = 5.;
                b.turn = f * 2.;
                bodies.push(b);
                self.pen.glow(g.at.x, r * 3.2, col, 0.5);
                self.pen.ring(g.at.x, r * 1.1, 5., LEFT, 1. - 0.5 * f);
                let mut line = vec![];
                for i in 0..=12 {
                    let f = (f - 0.4 * (1. - i as f32 / 12.)).max(0.);
                    let d = u.at.x - m.from;
                    let p = mixp(m.from, u.at.x, f.powf(1.9)) + d.normalized().rot90() * (f * PI).sin() * 58. * if d.x > 0. { 1. } else { -1. };
                    line.push((p, 0.8 * i as f32 / 12.));
                }
                self.pen.trail(&line, r * 0.6, col);
                self.stat(&g.p, GOLD, self.b.g.stat * 0.66, 1., true);
                self.stat(&g.hp, LIFE, self.b.g.stat * 0.66, 1., true);
            } else {
                let a = (self.t - m.t - FALL) / 0.5;
                if a < 1. {
                    self.pen.ring(u.at.x, self.b.g.r * (1.1 + 0.9 * out3(a)), 7. * (1. - a) + 1., tint(LEFT, Color32::WHITE, 0.5), 1. - a);
                    self.pen.glow(u.at.x, self.b.g.r * 2.4, LEFT, 0.5 * (1. - a));
                }
            }
            return;
        }
        // Streaks behind every star, along the way it has just come.
        let k = smooth(ramp(q, 0.05, 0.15)) * (1. - ramp(q, BURST + 0.04, 0.2));
        if k > 0. {
            let goals = self.b.goals(&u.data, &u.data);
            for x in &u.tiles {
                let end = if x.key == "r" { self.b.rival() } else { match goals.iter().find(|g| g.key == x.key) { Some(g) => g.off + self.tb.loft(u), None => continue } };
                let Some((_, from, _)) = m.start.iter().find(|s| s.0 == x.key) else { continue };
                let col = if x.kind == Kind::Ability { bright(ability_rgb(&x.icon)) } else { LEFT };
                let pts: Vec<_> = (0..=22).map(|i| {
                    let v = i as f32 / 22.;
                    let q = (q - 0.17 * (1. - v)).max(0.);
                    let (turn, tight) = orbit(q);
                    let off = *from + (u.at.x + end - c - *from) * smooth(ramp(q, 0., 0.45));
                    (c + Rot2::from_angle(turn) * off * tight, k * v * v)
                }).collect();
                self.pen.trail(&pts, 9., col);
                self.pen.trail(&pts, 2.6, Color32::WHITE);
            }
            let deep = smooth(ramp(q, 0.1, BURST - 0.1)) * (1. - ramp(q, BURST, 0.12));
            self.pen.glow(c, 190., LEFT, 0.42 * deep);
            self.pen.glow(c, 46., Color32::WHITE, 0.9 * deep);
            for (i, r) in [150., 112., 78.].into_iter().enumerate() {
                let r = r * (1.25 - 0.7 * deep);
                let a = self.t * (0.9 + 0.5 * i as f32);
                self.pen.arc(c, r, 3., a, a + 0.38, LEFT, 0.5 * k * deep);
                self.pen.arc(c, r, 3., a + 0.5, a + 0.8, Color32::WHITE, 0.3 * k * deep);
            }
        }
        let a = (q - BURST) * WHIRL / 0.5;
        if (0.0..1.).contains(&a) {
            self.pen.glow(c, 300., Color32::WHITE, 0.38 * (1. - a * 3.).max(0.));
            self.pen.glow(c, 240., LEFT, 0.6 * (1. - a));
            for (d, w, col) in [(0., 9., Color32::WHITE), (0.14, 5., LEFT)] {
                let a = a - d;
                if a > 0. {
                    self.pen.ring(c, 40. + 330. * out3(a), w * (1. - a) + 1., col, 0.95 * (1. - a));
                }
            }
            let mut mesh = epaint::Mesh::default();
            for i in 0..46 {
                let h = |k: f32| hash(i as f32 * 1.7 + k + m.t);
                let dir = Vec2::angled(h(1.) * TAU);
                let far = |a: f32| (60. + 250. * h(2.)) * out3(a);
                self.pen.trail_into(&mut mesh, &[(c + dir * far((a - 0.12).max(0.)), 0.), (c + dir * far(a), 1. - a)], 2.6, if h(3.) > 0.5 { Color32::WHITE } else { LEFT });
            }
            self.pen.s.paint.add(Shape::mesh(mesh));
        }
    }

    /// An open fusion: swap the trigger if possible, cancel or seal.
    fn sealing(&self) {
        let tb = self.tb;
        let Some(m) = tb.open() else { return };
        let Some(u) = tb.unit(&m.into) else { return };
        let t = self.t;
        let k = ramp(t, m.open.unwrap(), 0.35);
        let nudge = (1. - ramp(t - m.nudge, 0., 0.55)).powi(2);
        if let Some(r) = u.tile("r").filter(|_| tb.held.is_none()) {
            // Around each other: two arrows between the active trigger and the one that waits.
            let (a, b) = (u.root().at.x, r.at.x);
            let near = tb.looks().is_some_and(|h| h.tile == "r");
            let kk = k * if near { 0.9 } else { 0.35 };
            for s in [1., -1.] {
                let (p, q) = if s > 0. { (a, b) } else { (b, a) };
                let side = (q - p).normalized().rot90() * 25.;
                let f = |u: f32| bez(p, mixp(p, q, 0.5) + side * 1.7, q, mix(0.36, 0.66, u));
                let pts: Vec<_> = (0..=10).map(|i| (f(i as f32 / 10.), kk * (0.2 + 0.8 * i as f32 / 10.))).collect();
                self.pen.trail(&pts, 3., LEFT);
                let e = f(1.);
                let n = (e - f(0.9)).normalized();
                let mut mesh = epaint::Mesh::default();
                for q in [e + n * 7., e - n * 3. + n.rot90() * 5.5, e - n * 3. - n.rot90() * 5.5] {
                    mesh.colored_vertex(self.pen.cam.at(q), fade(LEFT, kk));
                }
                mesh.add_triangle(0, 1, 2);
                self.pen.s.paint.add(Shape::mesh(mesh));
            }
        }
        let (Some(at), Some(cancel)) = (tb.decision_at(true), tb.decision_at(false)) else { return };
        let r = self.b.g.rest * 0.4 * mix(0.6, 1., back(k));
        let alpha = k * if tb.held.is_some() { 0.3 } else { 1. };
        seal(&self.pen, at, r, t, m.near, nudge, alpha);
        let near = 1. - ramp(cancel.distance(tb.hand.at), self.b.g.rest * 0.4, self.b.g.rest * 0.35);
        cancel_mark(&self.pen, cancel, r, near, alpha);
        if nudge > 0. {
            // Not now: this one waits for you.
            self.pen.trail(&[(m.reach, 0.), (mixp(m.reach, at, 0.7), 0.5 * nudge), (at, 0.9 * nudge)], 4., GOLD);
            self.pen.ring(at, r + 60. * (1. - nudge), 5. * nudge + 1., GOLD, nudge);
        }
    }

    /// Whether the ability in the hand touches someone, and not always the same.
    fn aims(&self) -> bool {
        match &self.tb.held {
            Some(Held::Tile(u, k, _)) => self.tb.unit(u).and_then(|u| u.tile(k)).is_some_and(|x| content::aims(&x.icon)),
            _ => false,
        }
    }
    /// One or two small words. `out` is the way they face from what they are about, each word on its own line sideways.
    fn aside(&self, says: &str, at: Pos2, out: Vec2, c: Color32, k: f32) -> Vec<Word> {
        let words: Vec<&str> = says.split(' ').collect();
        let long = words.iter().map(|w| w.len()).max().unwrap_or(1) as f32;
        let size = (self.b.g.rest * 0.92 / (0.6 * long)).clamp(11.5, 14.5);
        if out.x == 0. {
            return vec![Word { s: says.into(), at: at + out * size * 0.5, side: Side::Mid, size, c, k, over: false }];
        }
        let side = if out.x > 0. { Side::Left } else { Side::Right };
        words.iter().enumerate().map(|(i, w)| {
            let y = (i as f32 - (words.len() as f32 - 1.) * 0.5) * size * 1.02;
            Word { s: w.to_string(), at: at + vec2(0., y), side, size, c, k, over: false }
        }).collect()
    }
    /// The open sides of the node under the pointer: whom an ability hung there would touch.
    fn sides(&self, taken: &mut Vec<Rect>) -> Vec<Word> {
        let tb = self.tb;
        let Some(h) = tb.hover.as_ref().filter(|h| !h.tile.is_empty() && h.tile != "r") else { return vec![] };
        let Some((u, x)) = tb.unit(&h.unit).and_then(|u| Some((u, u.tile(&h.tile)?))) else { return vec![] };
        let k = self.look_k(h.since, h.until) * 0.85;
        if k < 0.01 || tb.held.is_some() {
            return vec![];
        }
        let half = x.size.x * 0.5;
        let mut out = vec![];
        for a in u.data.arrows.iter().filter(|a| a.from == h.tile) {
            let d = way(&a.dir);
            let (says, ink) = label(outlet(&u.data, a), &a.says, a.foe);
            // Something hangs there: it steps back and the word stands in its place.
            if let Some(n) = u.data.nodes.iter().zip(&u.data.spots).find(|(_, s)| !a.free && **s == a.at).and_then(|(n, _)| u.tile(&n.key)) {
                let says: Vec<&str> = says.split(' ').collect();
                let long = says.iter().map(|w| w.len()).max().unwrap_or(1) as f32;
                let size = (n.size.x * 1.02 / (0.6 * long)).clamp(11., 14.5);
                for (i, w) in says.iter().enumerate() {
                    let y = (i as f32 - (says.len() as f32 - 1.) * 0.5) * size * 1.06;
                    let w = Word { s: w.to_string(), at: n.at.x + vec2(d.x * 3., y), side: Side::Mid, size, c: ink, k, over: true };
                    taken.push(w.room(&self.pen));
                    out.push(w);
                }
                continue;
            }
            let spots = if d.x != 0. {
                [(vec2(d.x * (half + 8.), 0.), d), (vec2(d.x * (half + 4.), -half - 5.), vec2(0., -1.)), (vec2(d.x * (half + 4.), half + 7.), vec2(0., 1.))]
            } else {
                [(d * (half + 8.), d), (vec2(half + 6., d.y * half), vec2(1., 0.)), (vec2(-half - 6., d.y * half), vec2(-1., 0.))]
            };
            let mut tries: Vec<_> = spots.map(|(off, face)| self.aside(says, x.at.x + off, face, ink, k)).into();
            if d.x != 0. {
                // A long inherited label above the centre can fill the gap on both sides.
                // Slide the next one along that line before trying to wrap it.
                let mut above = self.aside(says, x.at.x + vec2(0., -half - 8.), vec2(0., -1.), ink, k);
                for w in &mut above {
                    w.at.x += d.x * (half + 22. + w.room(&self.pen).width() * 0.5);
                }
                tries.push(above);
                // Under the node, away from its middle, a word a line: there two sides never meet.
                // On a crowded board a line lower, or above it.
                let lines = says.split(' ').count() as f32;
                for top in [half + 12., half + 24., -half - 12. * lines] {
                    tries.push(says.split(' ').enumerate().flat_map(|(i, w)| {
                        let at = x.at.x + vec2(d.x * 4., top + 12. * i as f32);
                        self.aside(w, at, vec2(d.x, 0.), ink, k)
                    }).collect());
                }
            }
            out.extend(self.freest(tries, taken));
        }
        out
    }
    /// On a crowded board a word looks for the nearest free spot around its side.
    fn freest(&self, tries: Vec<Vec<Word>>, taken: &mut Vec<Rect>) -> Vec<Word> {
        let hides = |w: &Vec<Word>| w.iter().map(|w| w.room(&self.pen)).flat_map(|r| taken.iter().map(move |t| r.intersect(*t))).filter(|x| x.is_positive()).map(|x| x.area()).sum::<f32>();
        let best = tries.into_iter().min_by(|a, b| hides(a).total_cmp(&hides(b))).unwrap_or_default();
        taken.extend(best.iter().map(|w| w.room(&self.pen)));
        best
    }
    /// Until the seal, every ability that the fusion has turned to somebody else says to whom.
    fn turned(&self, taken: &mut Vec<Rect>) -> Vec<Word> {
        let tb = self.tb;
        let Some((m, u)) = tb.open().and_then(|m| Some((m, tb.unit(&m.into)?))) else { return vec![] };
        let k = ramp(self.t, m.open.unwrap(), 0.35);
        for seal in [false, true] {
            taken.extend(tb.decision_at(seal).map(|at| Rect::from_center_size(at, Vec2::splat(self.b.g.rest))));
        }
        let mut out = vec![];
        for n in tb.shown(u).nodes.iter().filter(|n| content::aims(&n.ability) && m.turned(n)) {
            let Some(x) = u.tile(&n.key).filter(|_| tb.held_tile(&u.id) != Some(&n.key)) else { continue };
            let half = x.size.x * 0.5 + 11.;
            let (says, ink) = label(destination(tb.shown(u), n), &n.whom, n.foe);
            let tries = [vec2(1., 0.), vec2(-1., 0.), vec2(0., -1.), vec2(0., 1.)].map(|d| self.aside(says, x.at.x + d * half, d, ink, k));
            out.extend(self.freest(tries.into(), taken));
        }
        out
    }
    /// The same words at every place the ability in the hand could go.
    fn places(&self) -> Vec<Word> {
        let tb = self.tb;
        let (Some(l), Some(Held::Tile(id, key, _))) = (&tb.lift, &tb.held) else { return vec![] };
        let Some(u) = tb.unit(id).filter(|u| self.aims() && u.tile(key).is_some_and(|x| x.loose)) else { return vec![] };
        // It never lies on a node of its own unit.
        let nodes: Vec<Rect> = u.tiles.iter().filter(|x| x.key != *key && x.burn.is_none()).map(|x| tile_room(x).shrink(2.)).collect();
        let each = l.places.iter().enumerate().filter(|(i, p)| !p.before && tb.aim != Aim::Put(*i)).map(|(_, p)| {
            let at = tb.place_at(u, p);
            let Some(n) = p.unit.nodes.iter().find(|n| n.key == *key) else { return vec![] };
            let (says, ink) = label(destination(&p.unit, n), &p.whom, p.foe);
            if self.low(u, at) {
                return self.aside(says, at + vec2(9., 0.), vec2(1., 0.), ink, 0.6);
            }
            let lines: Vec<&str> = says.split(' ').collect();
            // Two places in one cell: one speaks sideways, the other upwards.
            let mate = l.places.iter().find(|o| !o.before && o.cell == p.cell && o.lean != p.lean);
            if let Some(o) = mate {
                if p.lean.y != 0. {
                    let first = if o.lean.x < 0. || p.lean.y < 0. && o.lean.x == 0. { 1. } else { -1. };
                    let free = |x: f32| p.cell[0] + x as i32 != 0 || p.cell[1] != 0;
                    let free = |x: f32| free(x) && !l.bare.spots.contains(&[p.cell[0] + x as i32, p.cell[1]]);
                    // With a node on either hand it stays a dot until the hand is near.
                    let Some(out) = [first, -first].into_iter().find(|x| free(*x)) else { return vec![] };
                    return self.aside(says, at + vec2(8. * out, 0.), vec2(out, 0.), ink, 0.6);
                }
                let at = at - vec2(p.lean.x * self.b.g.rest, 0.);
                let (up, n) = (p.lean.x > 0. || o.lean.y != 0., lines.len() as f32);
                return lines.iter().enumerate().flat_map(|(j, w)| {
                    let y = if up { -6. - 13. * (n - j as f32) } else { 6. + 13. * j as f32 };
                    self.aside(w, at + vec2(0., y), vec2(0., 1.), ink, 0.6)
                }).collect();
            }
            let below = lines.iter().enumerate().flat_map(|(j, w)| self.aside(w, at + vec2(0., 6. + 13. * j as f32), vec2(0., 1.), ink, 0.6)).collect::<Vec<Word>>();
            if below.iter().any(|w| nodes.iter().any(|r| r.intersects(w.room(&self.pen)))) {
                let n = lines.len() as f32;
                return lines.iter().enumerate().flat_map(|(j, w)| self.aside(w, at + vec2(0., -6. - 13. * (n - j as f32)), vec2(0., 1.), ink, 0.6)).collect();
            }
            below
        });
        // Where two would touch, the second stays a dot until the hand is near.
        let mut out: Vec<Word> = vec![];
        for group in each {
            let rooms: Vec<Rect> = out.iter().map(|w| w.room(&self.pen)).collect();
            if !group.iter().any(|w| rooms.iter().chain(&nodes).any(|r| r.intersects(w.room(&self.pen)))) {
                out.extend(group);
            }
        }
        out
    }
    /// Between a node and the portrait, where there is only a little room.
    fn low(&self, u: &Unit, at: Pos2) -> bool {
        let g = self.b.g;
        at.y > u.at.x.y + self.tb.loft(u).y + (g.rest_y - g.unit_y + g.rest * 0.45) * self.tb.span(u)
    }
    fn look_k(&self, since: f32, until: f32) -> f32 {
        (0.4 + 0.6 * ramp(self.t, since, 0.08)) * (1. - ramp(self.t, until + 0.04, 0.1))
    }
    /// An ability in the hand: every open place is a small dot, only the nearest speaks up.
    fn aiming(&self) {
        let tb = self.tb;
        let (Some(l), Some(Held::Tile(id, key, _))) = (&tb.lift, &tb.held) else { return };
        let Some(u) = tb.unit(id) else { return };
        let Some(x) = u.tile(key).filter(|x| x.loose) else { return };
        let g = self.b.g;
        let t = self.t;
        let c = bright(ability_rgb(&x.icon));
        let aims = self.aims();
        for (i, p) in l.places.iter().enumerate() {
            let at = tb.place_at(u, p);
            let ink = if !aims { ICE } else if let Some(n) = p.unit.nodes.iter().find(|n| n.key == *key) {
                label(destination(&p.unit, n), &p.whom, p.foe).1
            } else { ICE };
            if tb.aim != Aim::Put(i) {
                self.pen.s.paint.circle_filled(self.pen.cam.at(at), 3.4 * self.pen.cam.zoom, fade(ink, 0.7));
                // Here every hit would do it again: it echoes, in the colour of what repeats it.
                if let Some(n) = p.unit.nodes.iter().find(|n| n.key == *key && !n.every.is_empty()) {
                    let c = bright(ability_rgb(&n.every));
                    self.pen.ring(at, 6., 1.5, c, 0.9);
                }
                continue;
            }
            // Here it lands: its own outline, tied to what it will hang on.
            let q = back(ramp(t, tb.aimed, 0.16));
            let size = g.rest * tb.span(u) * if p.before || self.low(u, at) { 0.5 } else { 1.02 } * q;
            if let Some(on) = u.tile(&p.parent).filter(|_| !p.before) {
                let d = at - on.at.x;
                let n = d.normalized();
                let (a, b) = (on.at.x + n * on.size.x * 0.5, at - n * size * 0.5);
                if (b - a).dot(n) > 2. {
                    self.pen.line(a, b, 3.6, c, 0.9);
                }
            }
            self.pen.plate(Rect::from_center_size(at, Vec2::splat(size)), size * 0.26 * self.pen.cam.zoom, fade(c, 0.22), c, 2.4);
            self.pen.glow(at, g.rest * 1.2, c, 0.3);
            // An ability that now touches someone else, or does it more often.
            for n in &p.unit.nodes {
                let was = u.data.nodes.iter().find(|o| o.key == n.key);
                if let (true, Some(o)) = (n.key != *key && was.is_some_and(|w| w.whom != n.whom && content::aims(&n.ability) || w.every != n.every), u.tile(&n.key)) {
                    self.pen.plate(Rect::from_center_size(o.at.x, Vec2::splat(o.size.x + 9.)), o.size.x * 0.27, Color32::TRANSPARENT, fade(GOLD, 0.95), 2.4);
                }
            }
            // Whom it touches on our side. For theirs the way to the fight lights up.
            if content::rules().rules_version < 2 && aims && !p.foe {
                for o in tb.units.iter().filter(|o| o.row() && (o.id == u.id) == (p.who == "self")) {
                    self.pen.ring(o.at.x, g.r * 1.26, 3.4, LEFT, if p.who == "self" { 0.95 } else { 0.5 });
                }
            }
        }
    }

    /// Both hovering and holding a tile use the layout that would actually be saved.
    fn inspected(&self) -> Option<(&Unit, Recipient<'_>)> {
        let tb = self.tb;
        let (u, key, now) = match &tb.held {
            Some(Held::Tile(id, key, _)) => (tb.unit(id)?, key, &tb.place()?.unit),
            None => {
                let h = tb.looks()?;
                let u = tb.unit(&h.unit)?;
                (u, &h.tile, &*u.data)
            }
            _ => return None,
        };
        let n = now.nodes.iter().find(|n| n.key == *key && content::aims(&n.ability))?;
        Some((u, destination(now, n)))
    }

    /// Under the pointer a trigger shows whom it listens to: the units beside it, or the first of theirs.
    fn listens(&self) {
        let tb = self.tb;
        if content::rules().rules_version >= 2 && let Some((u, r)) = self.inspected() {
            let row = tb.row();
            let me = row.iter().position(|o| o.id == u.id);
            let ring = |o: &Unit, k| self.pen.ring(o.at.x, self.b.g.r * o.size.x * 1.26, 3.4, LEFT, k);
            if r.team == Team::Me { ring(u, 0.95); }
            for (i, o) in row.iter().enumerate() {
                let possible = match r.whom {
                    "near-gain" | "dealt:source" => me.is_some_and(|j| i.abs_diff(j) == 1),
                    "ally-gain" => true,
                    _ if r.whom.ends_with(":ally") || r.whom == "same-ally" => me != Some(i),
                    _ => false,
                };
                if possible { ring(o, 0.5); }
            }
            return;
        }
        let Some(h) = tb.looks().filter(|h| tb.held.is_none() && (h.tile == "t" || h.tile.is_empty())) else { return };
        let row = tb.row();
        let Some(i) = row.iter().position(|u| u.id == h.unit) else { return };
        let k = ramp(self.t, h.first + 0.1, 0.18) * (1. - ramp(self.t, h.until + 0.02, 0.08));
        let g = self.b.g;
        let place = content::rules().triggers[&row[i].data.raw.trigger].r#where;
        let ring = |at: Pos2, r: f32, c: Color32| {
            for j in 0..4 {
                let a = self.t * 0.06 + j as f32 / 4.;
                self.pen.arc(at, r, 3.4, a, a + 0.17, c, 0.95 * k);
            }
            self.pen.glow(at, r * 1.5, c, 0.16 * k);
        };
        match place {
            Where::Near | Where::Kill => {
                for j in [i.checked_sub(1), Some(i + 1), Some(i).filter(|_| place == Where::Kill)].into_iter().flatten() {
                    if let Some(u) = row.get(j) {
                        ring(u.at.x, g.r * 1.27, Color32::WHITE);
                    }
                }
            }
            // They are not here yet, but this is the way to them.
            Where::Front => ring(self.b.start(), (g.gap.min(100.) * 0.5).max(33.) + 7., RIGHT),
            Where::Any => {}
        }
    }
    /// Name and one short line of a node, as it is in `now`.
    fn row(&self, u: &Unit, x: &Tile, now: &ShopUnit) -> Row {
        let trigger = x.kind != Kind::Ability;
        let ink = if trigger { content::trigger_ink(&x.icon, self.side(u)) } else { bright(ability_rgb(&x.icon)) };
        let node = now.nodes.iter().find(|n| n.key == x.key);
        let to = node.filter(|_| content::rules().rules_version >= 2).map(|n| destination(now, n));
        let how = match to.map(|r| r.team) {
            Some(Team::Either) => "either",
            _ => node.map_or("", |n| content::how(n.foe, &n.every)),
        };
        let whom = to.map_or_else(|| node.map_or("", |n| n.whom.as_str()), |r| r.whom);
        let [a, whom, b] = content::line(trigger, &x.icon, whom, how);
        let side = to.map_or_else(|| tint(side_ink(node.is_some_and(|n| n.foe)), Color32::WHITE, 0.25), |r| r.team.ink(false));
        let mut bits: Vec<_> = [(a, Color32::WHITE), (whom, side), (b, Color32::WHITE)].into_iter().filter(|b| !b.0.is_empty()).collect();
        if let Some(n) = node.filter(|n| !n.every.is_empty()) {
            // In the colour of what repeats it.
            bits.push((content::every(&x.icon).into(), bright(ability_rgb(&n.every))));
        }
        let end = if trigger { number_ink(&x.icon) } else {
            to.map(|r| {
                if r.team == Team::Missing {
                    bits = vec![(content::ui("missing source").into(), ICE)];
                }
                let team = if !content::aims(&x.icon) && r.team != Team::Missing { Team::Ally } else { r.team };
                team.badge(&x.icon)
            })
        };
        Row { name: Some(content::name(trigger, &x.icon)), ink: Some(ink), bits, end, ..Default::default() }
    }
    /// Everything there is to read about a unit, always in the same place under it and always as wide:
    /// one node, the whole of it, or what the ability in the hand would do where it is.
    fn card(&self) {
        let tb = self.tb;
        if tb.fight.is_some() {
            return;
        }
        if let Some(w) = tb.why() {
            let says = match w.what {
                None => content::ui("team").to_string(),
                Some(Meet::Green(..)) => content::ui("green").to_string(),
                Some(Meet::Full) => content::ui("full").replace("{}", &content::rules().max_abilities.to_string()),
                _ => content::ui("colour").to_string(),
            };
            let cols = vec![vec![Row { bits: vec![(says, Color32::WHITE)], ..Default::default() }]];
            let (each, tall) = card::measure(&self.pen, &cols, &LISTED);
            let size = vec2(each[0], tall);
            let age = self.t - w.since;
            if let Some(p) = w.at {
                // The hand has let go: the reason stays where it did, for as long as it takes to read.
                let g = self.b.g;
                let y = if p.y > g.unit_y - g.r * 1.3 { self.foot() } else { p.y + 34. };
                let r = Rect::from_min_size(pos2((p.x - size.x * 0.5).clamp(14., W - 14. - size.x), y), size);
                self.pen.settled(false);
                return card::paint(&self.pen, r, &cols, &each, &LISTED, 9., 0., ICE, ramp(age, 0., 0.06) * (1. - ramp(age, REASON - 0.25, 0.25)));
            }
            // Only passing over our own ground is not a wish to stay there.
            let wait = if w.what.is_none() { 0.3 } else { 0.08 };
            let Some(u) = tb.unit(w.host.as_ref().unwrap_or(&w.guest)) else { return };
            return self.under(u, size, &cols, &each, &LISTED, w.since, ramp(age, wait, 0.1));
        }
        let (u, tile, first, k) = match (&tb.held, &tb.hover) {
            (Some(Held::Tile(u, key, _)), _) => (u, key, tb.grabbed - 1., 1.),
            (None, Some(h)) => (&h.unit, &h.tile, h.first, self.look_k(h.first, h.until)),
            _ => return,
        };
        let Some(u) = tb.unit(u).filter(|_| k > 0.01) else { return };
        let of = |x: &Tile| match tb.place().filter(|_| tb.held_tile(&u.id) == Some(&x.key)) {
            Some(p) => self.row(u, x, &p.unit),
            // Let go between places, it goes back to where it was.
            None => self.row(u, x, &u.data),
        };
        let live: Vec<&Tile> = u.tiles.iter().filter(|x| x.burn.is_none()).collect();
        let (st, cols, wide) = if tile.is_empty() {
            let order = std::iter::once("t").chain(u.data.chain().into_iter().map(|n| n.key.as_str()));
            let rows: Vec<Row> = order.filter_map(|key| live.iter().find(|x| x.key == key)).map(|x| {
                let r = of(x);
                Row { icon: Some((x.kind != Kind::Ability, x.icon.clone(), r.ink.unwrap())), name: None, ..r }
            }).collect();
            // Who is in there, then what it does.
            let names: Vec<Row> = u.data.looks.iter().map(|l| Row { name: Some(content::called(l)), ink: Some(bright(look_rgb(l))), bits: tier(l), ..Default::default() }).chain(self.fuses(u)).collect();
            (LISTED, if rows.is_empty() { vec![names] } else { vec![names, rows] }, 0.)
        } else {
            let Some(x) = live.iter().find(|x| x.key == *tile) else { return };
            // As wide as the longest thing it can say about this unit, so nothing jumps from node to node.
            let mut all: Vec<Row> = live.iter().map(|x| self.row(u, x, &u.data)).collect();
            if let Some(l) = tb.lift.as_ref().filter(|_| x.loose) {
                all.extend(l.places.iter().map(|p| self.row(u, x, &p.unit)));
            }
            let mut rows = vec![of(x)];
            let now = tb.place().map_or(&*u.data, |p| &p.unit);
            if content::rules().rules_version >= 2 && let Some(n) = now.nodes.iter().find(|n| n.key == *tile && !stopped(now, n)) {
                let resolved = destination(now, n);
                let whom = if resolved.whom.starts_with("same-") { resolved.whom } else { &n.whom };
                let help = reading::condition(whom, &n.ability);
                if !help.is_empty() {
                    rows.push(Row { bits: vec![(content::ui(help).into(), ICE)], rule: true, ..Default::default() });
                }
            }
            (NAMED, vec![rows], card::measure(&self.pen, &[all], &NAMED).0[0] + 16.)
        };
        let (mut each, tall) = card::measure(&self.pen, &cols, &st);
        if wide > 0. {
            each[0] = wide.max(each[0]);
        }
        self.under(u, vec2(each.iter().sum(), tall), &cols, &each, &st, first, k);
    }
    /// Where everything there is to read begins.
    fn foot(&self) -> f32 {
        let g = self.b.g;
        g.unit_y + g.r * 1.1 + g.stat * if self.tb.over() { 0.1 } else { 1.16 } + 10.
    }
    #[allow(clippy::too_many_arguments)]
    fn under(&self, u: &Unit, size: Vec2, cols: &[Vec<Row>], each: &[f32], st: &Style, first: f32, k: f32) {
        if let Some(layout) = self.tb.puzzle {
            let area = layout.zone(u.home);
            let x = (u.at.x.x-size.x*0.5).clamp(10., (layout.size.x-size.x-10.).max(10.));
            let y = if layout.tall() {area.top()+54.} else {area.bottom()-size.y-6.};
            let r = Rect::from_min_size(pos2(x,y),size);
            self.pen.plate(r,9.,fade(INK,k),Color32::TRANSPARENT,0.);
            self.pen.settled(true);
            return card::paint(&self.pen,r,cols,each,st,self.t-first,0.,ICE,k);
        }
        let mut x = (u.at.x.x - size.x * 0.5).min(self.b.shelf.unwrap_or(W) - 14. - size.x).max(14.);
        // Beside the coins, not over them.
        let pile = if self.tb.over() || self.b.shelf.is_some() { 0. } else { super::yard::pile(self.tb.coins.len()) + 14. };
        let (left, right) = (W * 0.5 - pile - size.x, W * 0.5 + pile);
        if pile > 0. && u.at.x.x < W * 0.5 && left >= 14. {
            x = x.min(left);
        } else if pile > 0. && u.at.x.x > W * 0.5 && right <= W - 14. - size.x {
            x = x.max(right);
        }
        let mut y = self.foot();
        if pile > 0. && left < 14. {
            // A whole fused unit can be wider than half the table. Keep the coins visible.
            let top = self.tb.units.iter().filter(|o| self.shown(o) > 0.3)
                .flat_map(|o| &o.tiles).map(|t| t.at.x.y - t.size.x * 0.5).fold(y, f32::min);
            y = (top - 30. - size.y).max(10.);
        } else if y + size.y + 8. > self.low {
            // No room under it: over its signs.
            y = u.tiles.iter().map(|x| x.at.x.y - x.size.x * 0.5).fold(f32::INFINITY, f32::min) - 26. - size.y;
        }
        let r = Rect::from_min_size(pos2(x, y), size);
        if self.b.shelf.is_some() {
            // Other rows are under it here.
            self.pen.plate(r, 9., fade(Color32::BLACK, k), Color32::TRANSPARENT, 0.);
        }
        self.pen.settled(true);
        card::paint(&self.pen, r, cols, each, st, self.t - first, 0., ICE, k);
    }
}

/// The tier of a hero, beside its name.
fn tier(look: &str) -> Vec<(String, Color32)> {
    let n = content::tier(look);
    if n == 0 { vec![] } else { vec![(content::ui("tier").replace("{}", content::roman(n)), content::tier_ink(n))] }
}
fn on(b: bool) -> f32 {
    b as i32 as f32
}
