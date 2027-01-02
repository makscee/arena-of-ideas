//! The number is the hero. It climbs a unit's abilities, hangs over whoever it will hurt,
//! falls in the slam, and flies on to whoever that wakes.
use super::card::{self, Row, Style};
use super::content;
use super::kit::*;
use super::marks::house_ring;
use super::pen::*;
use super::score::*;
use bevy_egui::egui::*;
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

pub const HOT: Color32 = Color32::from_rgb(255, 74, 38);
pub const EMBER: Color32 = Color32::from_rgb(255, 142, 84);
pub const GOLD: Color32 = Color32::from_rgb(255, 200, 70);
pub const LIFE: Color32 = Color32::from_rgb(255, 92, 96);
/// Fatigue: no fire in it, only the colour going out.
pub const ASH: Color32 = Color32::from_rgb(158, 166, 188);
pub const INK: Color32 = Color32::from_rgb(9, 11, 22);
pub const PINK: Color32 = Color32::from_rgb(255, 120, 170);
pub const EYE: Color32 = Color32::from_rgb(255, 214, 0);
pub const ICE: Color32 = Color32::from_rgb(196, 214, 255);
/// Whose side it is. Red is only ever damage and HP.
pub const LEFT: Color32 = Color32::from_rgb(66, 226, 236);
pub const RIGHT: Color32 = Color32::from_rgb(206, 128, 255);
/// Seconds a number falls.
const FALL: f32 = 0.14;

pub mod bar;
mod play;
pub(super) mod reading;
pub mod tally;
use tally::Tally;
pub use play::{Input, Player};

/// One fight on the screen.
pub struct Film {
    pub puzzle: bool,
    pub show: Show,
    line: bar::Line,
    tally: Tally,
}
impl Film {
    pub fn new(battle: Battle, best: i64) -> Self {
        let show = Show::new(battle, best);
        Self { puzzle:false, line: bar::Line::new(&show), tally: Tally::new(&show), show }
    }
}

fn camera(w: &Show, t: f32) -> Cam {
    let mut shift = Vec2::ZERO;
    let mut zoom = 1.;
    let mut about = pos2(W * 0.5, 420.);
    for s in &w.slams {
        for h in s.hits.iter().filter(|h| h.total == s.top || h.at < s.impact) {
            let age = t - h.at;
            let f = force(h.total);
            if (0.0..1.6).contains(&age) {
                let k = f * 1.9 * (-age * 5.).exp();
                shift += vec2((age * 71.).sin() * 0.6, (age * 57.).cos() * 0.8) * k;
                zoom += 0.0014 * f * (-age * 7.).exp();
            }
        }
        // Lean in while the number hangs.
        let lean = smooth(ramp(t, s.hold, s.impact - s.hold)) * (1. - ramp(t, s.impact, 0.25));
        if lean > 0. && s.top > 300 {
            zoom += 0.014 * lean;
            about = pos2(W * 0.5, 330.);
        }
    }
    // A strike knocks on the camera itself.
    for (e, c) in w.b.events.iter().zip(&w.cues).filter(|(e, c)| e.kind == "strike" && !c.skip && (-0.2..1.).contains(&(t - c.land))) {
        let (age, f) = (t - c.land, 3. + force(e.a.unwrap_or(1)));
        if age < 0. {
            zoom = f32::max(zoom, 1. + 0.012 * smooth(ramp(age, -0.2, 0.2)));
        } else {
            shift += vec2((age * 63.).cos() * 0.35, (age * 51.).sin() * 0.7) * f * (-age * 7.).exp() * 0.75;
            zoom = f32::max(zoom, 1. + 0.03 * (-age * 6.).exp());
        }
        about = pos2(W * 0.5, w.geo_at(t).unit_y);
    }
    Cam { shift, zoom, about }
}

struct Look {
    dim: f32,
    hot: Vec<Thing>,
    /// Cursor. Things wake up as it passes.
    hand: Option<Pos2>,
}
impl Film {
    /// When the fronts crash into each other.
    pub fn strikes(&self) -> Vec<f32> {
        let mut out: Vec<f32> = self.show.b.events.iter().zip(&self.show.cues).filter(|(e, c)| e.kind == "strike" && !c.skip).map(|(_, c)| c.land).collect();
        out.dedup();
        out
    }
}
struct Clash {
    who: Vec<String>,
    at: Pos2,
    land: f32,
    weight: f32,
}
struct Scene<'a, 'b, 'c> {
    w: &'a Show,
    /// Sizes right now: survivors take the room the dead leave.
    g: Geo,
    t: f32,
    look: Look,
    /// Digits of the longest power or HP on the board.
    digits_now: usize,
    pen: Pen<'b, 'c>,
}
impl Scene<'_, '_, '_> {
    fn lum(&self, th: &Thing) -> f32 {
        if self.look.dim <= 0. || self.look.hot.contains(th) {
            return 1.;
        }
        let low = 1. - 0.68 * self.look.dim;
        let near = self.look.hand.map_or(0., |h| {
            let reach = match th {
                Thing::Body(_) => self.g.r * 1.5,
                Thing::Doom(_) => 90.,
                _ => self.g.cell * 0.85,
            };
            1. - ramp((self.place(th) - h).length(), reach * 0.55, reach * 0.6)
        });
        mix(low, 1., near)
    }
    /// The side a unit fights on: 1 faces right.
    fn face(&self, id: &str) -> f32 {
        if self.w.b.unit(id).side == "A" { 1. } else { -1. }
    }
    fn team(&self, id: &str) -> Color32 {
        if self.face(id) > 0. { LEFT } else { RIGHT }
    }
    fn rgb(&self, ev: usize) -> Color32 {
        self.w.b.events[ev].more.get("ability").and_then(|a| a.as_str())
            .map_or(Color32::WHITE, |a| bright(ability_rgb(a)))
    }
    fn feet(&self, id: &str) -> Pos2 {
        pos2(self.w.x(id, self.t), self.g.unit_y)
    }
    /// The trigger: part of the resting shape, or the foot of the ladder.
    fn pill(&self, id: &str) -> Pos2 {
        self.tile(id, -1)
    }
    /// Where an ability rests: its own place in the unit's shape.
    fn idle(&self, id: &str, node: i32) -> Pos2 {
        let u = self.w.b.unit(id);
        let g = &self.g;
        let xs = u.spots.iter().map(|s| s[0]).chain([0]);
        let mid = (xs.clone().max().unwrap() + xs.min().unwrap()) as f32 * 0.5;
        // Shapes that dip below their trigger start a row higher.
        let down = u.spots.iter().map(|s| s[1]).max().unwrap_or(0).max(0) as f32;
        let spot = if node < 0 { [0, 0] } else { u.spots[node as usize] };
        pos2(self.w.x(id, self.t) + (spot[0] as f32 - mid) * g.rest, g.rest_y + (spot[1] as f32 - down) * g.rest)
    }
    /// One rung of a unit's ladder. A long one gets shorter rungs, so its top stays below the numbers.
    fn cell(&self, id: &str) -> f32 {
        self.g.rung(self.w.b.unit(id).nodes.len())
    }
    fn foot(&self, id: &str) -> f32 {
        self.g.unit_y - self.g.r * 1.1 - self.cell(id) * 1.2
    }
    /// Its place on the straightened ladder, which snaps taut and settles.
    fn rung(&self, id: &str, node: i32) -> Pos2 {
        let taut = self.w.acts.iter().filter(|a| a.unit == id).map(|a| {
            let up = self.pull(a).1;
            (PI * ramp(self.t, up - 0.05, 0.24)).sin()
        }).fold(0., f32::max);
        pos2(self.w.x(id, self.t), self.foot(id) - self.cell(id) * (1.13 + 0.09 * taut) * (self.w.rank(id, node) + 1) as f32)
    }
    /// When an act starts and stops pulling the shape straight, and when it has folded back.
    fn pull(&self, a: &Act) -> (f32, f32, f32) {
        let from = a.start - 0.14;
        let need = a.nodes.first().map_or(a.done, |&e| self.w.cues[e].land) - 0.02;
        (from, from + (need - from).clamp(0.26, 0.6), a.done + ((a.done - a.start) * 0.34).clamp(0.2, 0.44))
    }
    /// Whether this act still holds the unit's abilities out of their resting shape.
    fn moving(&self, a: &Act) -> bool {
        let (from, _, back) = self.pull(a);
        // Acting twice in a row, the new number takes over the moment it pulls.
        let next = self.w.acts.iter().any(|o| o.unit == a.unit && o.start > a.start && self.t >= self.pull(o).0);
        self.t >= from && self.t < back && !next
    }
    /// 0 is the resting shape, 1 the straight ladder. Folding runs the same motion backwards.
    fn flex(&self, id: &str) -> f32 {
        self.w.acts.iter().filter(|a| a.unit == id).map(|a| {
            let (from, up, back) = self.pull(a);
            ramp(self.t, from, up - from) * (1. - ramp(self.t, a.done, back - a.done))
        }).fold(0., f32::max)
    }
    /// One ability's share of that motion. The highest goes first and clears the way.
    fn part(&self, id: &str, node: i32) -> f32 {
        let last = self.w.b.unit(id).nodes.len() as f32;
        const LEAD: f32 = 0.2;
        // Long shapes start closer together, or the last one would never leave.
        let lead = if last > 4. { 0.8 / last } else { LEAD };
        c01((self.flex(id) - lead * (last - 1. - self.w.rank(id, node) as f32)) / (1. - lead * last))
    }
    fn straight(&self, id: &str, node: i32) -> f32 {
        smooth(self.part(id, node))
    }
    fn size(&self, id: &str, node: i32) -> f32 {
        mix(self.g.rest * 0.88, self.cell(id) * 1.04, self.straight(id, node).min(1.))
    }
    fn open(&self, id: &str) -> f32 {
        self.w.acts.iter().filter(|a| a.unit == id).map(|a| self.span(a)).fold(0., f32::max)
    }
    fn span(&self, a: &Act) -> f32 {
        let quick = ((a.done - a.start) * 0.12).clamp(0.08, 0.26);
        smooth(ramp(self.t, a.start - 0.06, quick)) * (1. - smooth(ramp(self.t, a.done, quick)))
    }
    /// Up first, then in: abilities never cover each other on the way.
    fn tile(&self, id: &str, node: i32) -> Pos2 {
        let (a, b) = (self.idle(id, node), self.rung(id, node));
        let u = self.part(id, node);
        if u <= 0. || u >= 1. {
            return if u <= 0. { a } else { b };
        }
        // One that rests below its trigger swings around the others.
        if node >= 0 && self.w.b.unit(id).spots[node as usize][1] > 0 {
            let side = (a.x - b.x).signum() * self.cell(id) * 1.5 * smooth(u / 0.3) * (1. - smooth((u - 0.6) / 0.4));
            return pos2(mix(a.x, b.x, smooth((u - 0.6) / 0.4)) + side, mix(a.y, b.y, smooth((u - 0.14) / 0.66)));
        }
        pos2(mix(a.x, b.x, smooth((u - 0.35) / 0.65)), mix(a.y, b.y, smooth(u / 0.65)))
    }
    /// The top edge of a unit's abilities.
    fn crown(&self, id: &str) -> Pos2 {
        let u = self.w.b.unit(id);
        if u.trigger.is_none() {
            return self.feet(id) - vec2(0., self.g.r * 1.25);
        }
        let top = (-1..u.nodes.len() as i32).map(|n| self.tile(id, n).y - self.size(id, n) * 0.55).fold(1e9, f32::min);
        pos2(self.w.x(id, self.t), top)
    }
    /// Left end and height of a step's number. Under the trigger, beside an ability, facing the foe.
    fn digits(&self, id: &str, node: i32, s: &str, size: f32) -> Pos2 {
        let p = self.tile(id, node);
        let half = self.size(id, node) * 0.5;
        let w = self.pen.width(s, size);
        if node < 0 {
            return p + vec2(-w * 0.5, half + size * 0.4 + 4.);
        }
        if self.face(id) > 0. { p + vec2(half + 4., 0.) } else { p - vec2(half + 4. + w, 0.) }
    }
    fn doom_at(&self, id: &str) -> Pos2 {
        let x = self.w.dooms.get(id).map_or_else(|| self.w.x(id, self.t), |d| d.x.glide(self.t, 0.2));
        pos2(x, self.g.sky)
    }
    fn place(&self, th: &Thing) -> Pos2 {
        match th {
            Thing::Doom(u) => self.doom_at(u),
            Thing::Tile(u, n) => self.tile(u, *n),
            Thing::Pill(u) => self.pill(u),
            Thing::Body(u) => self.feet(u),
            Thing::Chip(u, key) if *key == "expose" => self.eye(u),
            Thing::Chip(u, key) => self.chips(u).iter().find(|c| c.key == *key).map_or(self.feet(u), |c| c.at + vec2((c.wide - c.size) * 0.5, 0.)),
            Thing::Budget => self.budget_at(),
        }
    }
    fn budget_at(&self) -> Pos2 {
        pos2(W * 0.5, self.g.unit_y)
    }
    fn waiting(&self, id: &str) -> Option<&Wake> {
        self.w.wakes.iter().find(|w| w.unit == id && self.t >= w.t1 && self.t < w.until)
    }
    /// Everything quiets while the numbers hang and until they have been read.
    fn hush(&self) -> f32 {
        self.w.slams.iter().map(|s| {
            smooth(ramp(self.t, s.hold - 0.05, 0.16)) * (1. - smooth(ramp(self.t, s.impact + stay(s.top) * if s.top > 2000 { 1.12 } else { 0.8 }, 0.22)))
        }).fold(0., f32::max)
    }

    /// After the last blow only what dealt it stays lit.
    fn finale(&self) -> Option<(&Last, f32)> {
        let l = self.w.last.as_ref()?;
        let k = smooth(ramp(self.t, l.from + 0.25, 0.3)) * (1. - smooth(ramp(self.t, l.to, 0.35)));
        (k > 0.).then_some((l, k))
    }
    /// The way of the last blow, from the ability that dealt it to where they stood.
    fn verdict(&self) {
        let Some((l, k)) = self.finale() else { return };
        let g = self.g;
        let (to, age) = (self.feet(&l.victim), self.t - l.from);
        if l.unit.is_empty() {
            let worn = self.w.slams.last().is_some_and(|s| s.tired.is_some());
            self.pen.ring(to, g.r * (0.9 + 0.08 * (age * 5.).sin()), 3., if worn { ASH } else { EMBER }, 0.7 * k);
            self.pen.glow(to, g.r * 2., if worn { ASH } else { HOT }, 0.35 * k);
            return;
        }
        let at = self.feet(&l.unit);
        let ability = (l.node >= 0).then(|| self.w.b.unit(&l.unit).nodes.get(l.node as usize)).flatten();
        let c = ability.map_or(EMBER, |n| bright(ability_rgb(&n.ability)));
        let from = if l.act.is_some() { self.tile(&l.unit, l.node) } else { at - vec2(0., g.r) };
        self.pen.ring(at, g.r * 1.3, 5., self.team(&l.unit), 0.9 * k);
        self.pen.glow(at, g.r * 3., c, 0.35 * k);
        self.path(from, to, 90., age, c, k);
        // Where they fell a ring of embers cools down.
        self.pen.ring(to, g.r * (0.9 + 0.08 * (age * 5.).sin()), 3., c, 0.7 * k);
        self.pen.glow(to, g.r * 1.8, HOT, 0.3 * k);
    }
    /// A number that has to share the air with someone acting across from it.
    fn fitted(&self, id: &str, node: i32, s: &str, size: f32) -> f32 {
        if node < 0 {
            return size;
        }
        let me = self.w.x(id, self.t);
        let face = self.face(id);
        let room = self.w.acts.iter().filter(|a| self.face(&a.unit) != face && self.moving(a)).map(|a| {
            // Up to the middle between the two ladders.
            (self.w.x(&a.unit, self.t) - me) * face * 0.5 - self.size(id, node) * 0.5 - 12.
        }).fold(1e9, f32::min);
        size * (room / self.pen.width(s, size).max(1.)).clamp(0.35, 1.)
    }
    /// A spark with a short tail running along a line.
    fn run(&self, pts: &[Pos2], u: f32, c: Color32, k: f32) {
        if k < 0.01 || !(0.0..=1.).contains(&u) {
            return;
        }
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
        let k = k * ramp(u, 0., 0.06) * (1. - ramp(u, 0.92, 0.08));
        let tail = (70. / total.max(1.)).min(0.5);
        let line: Vec<_> = (0..=10).map(|i| {
            let f = i as f32 / 10.;
            (at(u - tail * (1. - f)), k * f * f)
        }).collect();
        self.pen.trail(&line, 5., c);
        self.pen.trail(&line, 2., Color32::WHITE);
        self.pen.glow(at(u), 24., c, 0.8 * k);
        self.pen.glow(at(u), 7., Color32::WHITE, 1.2 * k);
    }
    fn arch(a: Pos2, m: Pos2, b: Pos2) -> Vec<Pos2> {
        (0..=24).map(|i| bez(a, m, b, i as f32 / 24.)).collect()
    }
    /// The tether crackles while a big number strains on it.
    fn crackle(&self, head: Pos2, foot: Pos2, top: i64, hold: f32, k: f32) {
        let power = power(top);
        let k = k * hold;
        if k < 0.01 {
            return;
        }
        self.run(&[head, foot], (self.t * 2.7).fract(), EMBER, k);
        self.pen.glow(foot, 60. + power * 90., HOT, k * 0.4);
        if top < 100 {
            return;
        }
        let tick = (self.t * 21.).floor();
        let along = (foot - head).normalized();
        let side = along.rot90();
        for j in -1..=1 {
            let seed = tick * 29. + j as f32 * 5.7 + (top % 9973) as f32;
            let mut pts = vec![];
            for i in 0..=23 {
                let u = i as f32 / 23.;
                let x = (hash(seed + i as f32) - 0.5) * 0.7 + (u * 11. + seed).sin() * 0.32 + j as f32 * 0.67;
                let p = mixp(head, foot, u) + side * x * (9. + power * 50.) * hold * (u * PI).sin();
                pts.push((p, k * (0.44 + hash(seed) * 0.6) * (1. - 0.6 * u)));
                if i == 6 || i == 17 {
                    let end = p + (side * x * 48. - along * 45.) * power;
                    self.pen.trail(&[(p, k * 0.45), (mixp(p, end, 0.5) + side * 6., k * 0.28), (end, 0.)], 2., GOLD);
                }
            }
            self.pen.trail(&pts, 6., Color32::from_rgb(105, 32, 12));
            self.pen.trail(&pts, 1.8, GOLD);
        }
    }
    /// For an instant the dots are a web, and the shock runs through it.
    fn web(&self) {
        for s in self.w.slams.iter().filter(|s| s.top > 300) {
            let q = (self.t - s.impact) / 0.8;
            if !(0.0..1.).contains(&q) {
                continue;
            }
            let at = self.feet(&s.hits.iter().max_by_key(|h| h.total).unwrap().unit);
            let wave = out3(q) * 940.;
            let power = power(s.top);
            let mut mesh = epaint::Mesh::default();
            for j in -10..=10 {
                let line: Vec<_> = (-52..=52).map(|i| {
                    let d = vec2(i as f32 * 22., j as f32 * 54.);
                    let x = (d.length() - wave) / 120.;
                    let k = (-x * x).exp();
                    (at + d + d.normalized() * power * 148. * x * k, k * (1. - q) * power * 0.6)
                }).collect();
                self.pen.trail_into(&mut mesh, &line, 1.8, EMBER);
            }
            self.pen.s.paint.add(Shape::mesh(mesh));
        }
    }

    /// Quiet depth: two sides, a floor, far rings, and slow light behind whoever acts.
    fn air(&self) {
        let g = self.g;
        let t = self.t;
        let k = 1. - 0.45 * self.look.dim;
        backdrop(&self.pen, &g, t + self.w.base, k, 1., 1.);
        for (id, l) in &self.w.lives {
            let l = l.at(t);
            if t < l.born {
                continue;
            }
            let gone = if l.dead.is_some() { ramp(t, l.rest, 0.7) } else { 0. };
            let at = self.feet(id);
            let open = self.open(id);
            let k = (0.04 + 0.13 * open) * (1. - gone) * (1. - 0.5 * self.hush()) * k;
            self.pen.glow(at + vec2(18. * ((t + self.w.base) * 0.4 + at.x).sin(), -90. * open), 230. + 190. * open, tint(color(look_rgb(&self.w.b.unit(id).look)), self.team(id), 0.15), k);
        }
        floor(&self.pen, &g, k, &|_| 0.);
    }

    fn draw(&mut self, taps: &[(Pos2, f32)]) {
        self.air();
        self.field(taps);
        self.web();
        self.bodies();
        self.tethers();
        self.threads(false);
        self.circuits();
        self.budget();
        self.threads(true);
        self.ladders();
        self.flights();
        self.dooms();
        self.verdict();
        self.impacts();
        self.crash();
        self.pen.travellers();
    }

    /// A field of dust that every impact pushes through.
    fn field(&self, taps: &[(Pos2, f32)]) {
        let t = self.t;
        let mut waves = vec![];
        for &(at, age) in taps {
            let q = age / 1.3;
            waves.push((at, 20. + 900. * out3(q), 7.2 * (1. - q), 55., false));
        }
        for s in &self.w.slams {
            for h in &s.hits {
                let at = self.feet(&h.unit);
                let f = force(h.total);
                let age = t - h.at;
                if (0.0..1.3).contains(&age) {
                    waves.push((at, 40. + 1150. * out3(age / 1.3), f * 2.4 * (1. - age / 1.3), 40. + f * 5., false));
                } else if age < 0. && t > s.hold {
                    waves.push((at, 0., f * 1.5 * smooth(ramp(t, s.hold, h.at - s.hold)), 260., true));
                }
            }
        }
        dots(&self.pen, &self.g, t + self.w.base, 1. - 0.5 * self.look.dim, &waves, &|_| (Vec2::ZERO, 0.));
    }

    fn bodies(&mut self) {
        let g = self.g;
        let t = self.t;
        let hush = self.hush();
        let ids: Vec<String> = self.w.lives.keys().cloned().collect();
        let clash = self.clash();
        for id in ids {
            let l = &self.w.lives[&id];
            let u = self.w.b.unit(&id);
            let span = l.at(t);
            if t < span.born {
                continue;
            }
            let fell = span.dead.map_or(0., |d| ramp(t, d, 0.12));
            let gone = if fell > 0. { ramp(t, span.rest, 0.55) } else { 0. };
            if gone >= 1. {
                continue;
            }
            let side = if u.side == "A" { 1. } else { -1. };
            let me = Thing::Body(id.clone());
            let lum = self.lum(&me);
            let mut at = self.feet(&id);
            let mut b = Body::new(&u.looks(), at, g.r, t + self.w.base + self.w.phases.get(&id).copied().unwrap_or_else(|| phase(&id)));
            b.face = side;
            let act = self.open(&id);
            let wait = self.waiting(&id).map_or(0., |w| smooth(ramp(t, w.t1, 0.2)));
            let mut lit = 0.62f32.max(0.85 * wait).max(act);
            let mut stretch = Vec2::splat(1. + 0.1 * act * (1. - 0.3 * (t * 7.).sin().abs()));
            // Strike: pull back, crash into the other in the middle, stick, fly back.
            if let Some(hit) = &clash {
                let age = t - hit.land;
                if hit.who.contains(&id) {
                    let way = ((hit.at.x - at.x).abs() - g.r * 0.9).max(g.r * 0.4);
                    let wind = smooth(ramp(age, -LUNGE - WIND, WIND * 0.8));
                    let fly = ramp(age, -LUNGE, LUNGE);
                    let back = ramp(age, STOP, RECOIL);
                    let push = if age < 0. {
                        mix(-0.24 * wind, 1., fly * fly * fly)
                    } else {
                        // Thrown back past its place, then it settles.
                        1. - out3(back) - 0.16 * (back * PI).sin()
                    };
                    at.x += push * way * side;
                    let long = fly * (1. - ramp(age, -0.02, 0.02));
                    let flat = if age < 0. { 0. } else if age < STOP { 1. - 0.25 * ramp(age, 0., STOP) } else { 0.75 * (-(age - STOP) * 9.).exp() * ((age - STOP) * 24.).cos() };
                    stretch = stretch * vec2(1. - 0.1 * wind * (1. - fly) + 0.3 * long - 0.3 * flat, 1. + 0.09 * wind * (1. - fly) - 0.2 * long + 0.2 * flat);
                    if (0.0..STOP).contains(&age) {
                        at += vec2((t * 97.).sin(), (t * 83.).cos()) * (1.5 + 0.4 * hit.weight) * (1. - age / STOP);
                    }
                    b.flash = (1. - age / 0.16).clamp(0., 1.) * (age >= 0.) as i32 as f32;
                    lit = 1.;
                } else if age > 0. {
                    // The blow goes through the ranks behind.
                    let far = (at.x - hit.at.x).abs() / (g.r * 2.);
                    let q = age - 0.035 * far;
                    if q > 0. {
                        at.x -= side * (3. + 1.1 * hit.weight) * (-q * 7.).exp() * (q * 17.).sin() / far.max(1.).sqrt();
                    }
                }
            }
            let mut struck = 0f32;
            for s in &self.w.slams {
                let Some(h) = s.hits.iter().find(|h| h.unit == id) else { continue };
                let age = t - h.at;
                if t > s.hold && age < 0. {
                    let k = smooth(ramp(t, s.hold, h.at - s.hold));
                    // Braced under the number.
                    at.x += (t * 83.).sin() * k * force(h.total) * 0.3;
                    stretch = stretch * vec2(1. + 0.05 * k, 1. - 0.07 * k);
                    lit = 1.;
                    struck = 1.;
                }
                if (0.0..1.2).contains(&age) {
                    let f = (force(h.total) * 0.055).min(0.6);
                    let k = (-age * 7.).exp() * (age * 26.).cos();
                    stretch = stretch * vec2(1. + f * k, 1. - f * k);
                    at.x -= side * f * 40. * (-age * 6.).exp() * (age * 9. + 0.6).sin();
                    b.flash = 0.5 * (1. - age / (0.1 + 0.02 * force(h.total))).max(0.);
                    lit = 1.;
                    struck = 1.;
                }
            }
            lit = mix(lit, 0.26, hush * (1. - struck));
            if let Some((l, k)) = self.finale() {
                lit = mix(lit, if l.unit == id { 1. } else { 0.22 }, k);
            }
            if t > span.born && span.born > 0. {
                let k = back(ramp(t, span.born, 0.4));
                stretch *= k;
                b.flash = b.flash.max(1. - ramp(t, span.born, 0.35));
                lit = lit.max(1. - ramp(t, span.born, 0.8));
            }
            if self.t > self.w.cues.last().unwrap().at && gone == 0. {
                lit = 1.;
            }
            b.at = at;
            // Dead but still here: grey, shivering, until its last effect is out.
            lit = mix(lit, 0.5, fell);
            if fell > 0. {
                b.at.x += (t * 90.).sin() * 2.;
            }
            b.alpha = lit * lum;
            b.stretch = stretch;
            b.dissolve = gone;
            let c = bright(look_rgb(&u.look));
            let k = lit * lum * (1. - gone);
            // Ground light and the unit's own light.
            self.pen.glow(at, g.r * 2.3, c, 0.03 + 0.17 * act * lum);
            let floor = at + vec2(0., g.r * 1.02);
            self.pen.trail(&[(floor - vec2(g.r * 1.2, 0.), 0.), (floor, (0.1 + 0.5 * act) * k), (floor + vec2(g.r * 1.2, 0.), 0.)], 5., c);
            let rim = g.r * 1.1 * stretch.y.min(stretch.x).min(1.);
            let hp = l.hp.glide(t, 0.12);
            let max = l.max.now(t).0.max(1.);
            let sh = l.sh.now(t).0;
            let due = self.w.dooms.get(&id).map_or(0., |d| d.total.now(t).0);
            let bite = ((due - sh).max(0.)).min(hp);
            // The rim is the team's colour. How much is left of it is HP.
            let team = self.team(&id);
            let k = k * (1. - 0.6 * fell);
            self.pen.arc(at, rim, 2.6, 0., 1., team, 0.26 * k);
            self.pen.arc(at, rim, 4.4, 0., (hp - bite) / max, team, 1.05 * k);
            if !u.looks.is_empty() {
                house_ring(&self.pen, at, g.r, &u.looks, 0., 0.9 * k);
            }
            if bite > 0. {
                let pulse = 0.65 + 0.35 * (t * 9.).sin();
                self.pen.arc(at, rim, 5.5, (hp - bite) / max, hp / max, LIFE, pulse * k.max(0.5 * lum));
            }
            // Waking blooms once, then light keeps circling until the unit has acted.
            let bloom = self.w.wakes.iter().filter(|w| w.unit == id).map(|w| {
                let q = (t - w.t1 + 0.05) / 0.45;
                if (0.0..1.).contains(&q) { 1. - q } else { 0. }
            }).fold(0., f32::max);
            let surge = act.max(wait * 0.75).max(bloom) * lum;
            if surge > 0. {
                self.pen.ring(at, rim, 13., team, 0.36 * surge);
                self.pen.glow(at, g.r * 2.2, team, 0.16 * surge);
                for i in [0., 0.5] {
                    let a = t * 0.56 * side + i;
                    self.pen.arc(at, rim, 3.4, a, a + 0.14, Color32::WHITE, 0.95 * surge);
                }
            }
            if bloom > 0. {
                self.pen.ring(at, rim + g.r * 0.7 * (1. - bloom), 5. * bloom + 1., tint(team, Color32::WHITE, 0.4), bloom * lum);
            }
            if act > 0. {
                self.pen.ring(at, rim + 6. + 2. * (t * 6.).sin(), 3.4, tint(team, Color32::WHITE, 0.45), 0.8 * act * lum);
            }
            if let Some((_, c)) = self.w.cues.iter().enumerate().find(|(i, c)| t > c.at - 0.3 && t < c.at && self.w.b.events[*i].kind == "bomb" && self.w.b.events[*i].unit.as_deref() == Some(&id)) {
                // The bomb it carried swells inside it.
                let q = ramp(t, c.at - 0.3, 0.3);
                if q > 0. && t < c.at {
                    let col = bright(ability_rgb("bomb"));
                    self.pen.glow(at, g.r * (1.2 + 1.2 * q), col, 0.9 * q);
                    self.pen.icon(false, "bomb", at, g.r * (0.7 + 1.1 * q), Color32::WHITE);
                }
            }
            if sh > 0. {
                let (_, age) = l.sh.now(t);
                let pop = 1. + 0.35 * (1. - ramp(age, 0., 0.3)).powi(2);
                for q in 0..6 {
                    let a = q as f32 / 6. + 0.012;
                    self.pen.arc(at, rim * 1.13 * pop + 3., 4., a, a + 1. / 6. - 0.024, PINK, (0.6 + 0.6 * (1. - ramp(age, 0., 0.5))) * k.max(0.4 * lum));
                }
            }
            self.pen.body(b);
            self.stats(&id, k.max(0.62 * lum * (1. - gone)) * (1. - ramp(gone, 0., 0.3)) * ramp(t, span.born, 0.3));
            if let Some(n) = self.turn_in_line(&id) {
                let p = at + vec2(-side, -1.) * g.r * 0.78;
                let k = wait * lum.max(0.5);
                let r = (g.stat * 0.42).max(12.);
                self.pen.plate(Rect::from_center_size(p, Vec2::splat(r * 2.)), r, fade(INK, k), fade(team, k), 1.6);
                self.pen.settled(true);
                self.pen.num(&n.to_string(), p, Side::Mid, r * 1.45, team, team, k, team, 0.);
            }
        }
    }

    /// Place in the line of waiting units, 1 acts next.
    fn turn_in_line(&self, id: &str) -> Option<usize> {
        let w = self.waiting(id)?;
        let mut line: Vec<_> = self.w.wakes.iter().filter(|o| self.t >= o.t1 && self.t < o.until).collect();
        line.sort_by_key(|o| o.ev);
        line.iter().position(|o| o.ev == w.ev).map(|p| p + 1)
    }

    fn stats(&self, id: &str, k: f32) {
        let k = k * self.clear(self.w.x(id, self.t));
        let g = &self.g;
        let l = &self.w.lives[id];
        let x = self.w.x(id, self.t);
        let y = g.unit_y + g.r * 1.1 + g.stat * 0.72;
        let digits = self.digits_now;
        for (tr, dx, c) in [(&l.p, -1., GOLD), (&l.hp, 1., LIFE)] {
            let (_, age) = tr.now(self.t);
            let hit = (1. - ramp(age, 0., 0.45)).powi(2);
            let s = short(tr.whole(self.t));
            self.pen.settled(hit < 0.01 && self.w.still(id, self.t));
            // Long numbers shrink to stay in their half.
            let room = (g.r + g.pad * 0.4) * 1.02;
            // Every unit's stats are one size, so nobody looks more important for having more digits.
            let size = g.stat.min(room / (0.6 * digits as f32)) * (1. + 0.42 * hit);
            let at = pos2(x + dx * (g.r * 0.56).max(room * 0.52), y);
            self.pen.num(&s, at, Side::Mid, size, tint(c, Color32::WHITE, hit), c, k.max(hit * self.lum(&Thing::Body(id.into())) * self.clear(x)), c, 0.4 + 2. * hit);
        }
        for c in self.chips(id) {
            let (_, age) = c.track.now(self.t);
            let hit = (1. - ramp(age, 0., 0.4)).powi(2);
            let col = bright(ability_rgb(c.key));
            let k = if self.look.hot.contains(&Thing::Chip(id.into(), c.key)) { 1. } else { k };
            self.pen.settled(hit < 0.01);
            self.pen.icon(false, c.key, c.at, c.size * (1. + 0.5 * hit), fade(tint(col, Color32::WHITE, hit), k));
            self.pen.plain(&c.text, c.at + vec2(c.size * 0.6, 0.), Side::Left, c.size * (1. + 0.2 * hit), tint(col, Color32::WHITE, 0.35 + hit), k);
        }
    }
    /// What clings to a unit: one line under its stats, more when its slot is narrow.
    fn chips(&self, id: &str) -> Vec<Chip<'_>> {
        let g = &self.g;
        let l = &self.w.lives[id];
        let x = self.w.x(id, self.t);
        let y = g.unit_y + g.r * 1.1 + g.stat * 0.72;
        let sz = g.stat * 0.78;
        let all: Vec<_> = [("shield", &l.sh), ("plague", &l.plague), ("bomb", &l.bomb), ("thorns", &l.thorns), ("siphon", &l.siphon)]
            .into_iter().filter(|c| c.1.now(self.t).0 > 0.).map(|(key, track)| {
                let text = short(track.whole(self.t));
                let wide = sz * 1.02 + self.pen.width(&text, sz) + 5.;
                (key, track, text, wide)
            }).collect();
        let room = self.w.slot_in(id, g);
        let mut lines: Vec<Vec<_>> = vec![vec![]];
        for c in all {
            let used: f32 = lines.last().unwrap().iter().map(|c: &(&str, &Track, String, f32)| c.3 + 6.).sum();
            if used > 0. && used + c.3 > room {
                lines.push(vec![]);
            }
            lines.last_mut().unwrap().push(c);
        }
        let mut out = vec![];
        // Compact longer stacks of status badges to keep every row visible.
        let (first, step) = if lines.len() > 2 { (g.stat * 0.74, ((688. - y) / g.stat - 0.74).max(0.4) / (lines.len() - 1) as f32) } else { (g.stat * 0.98, 0.8) };
        let step = step.min(0.8);
        for (row, line) in lines.into_iter().enumerate() {
            let sum = line.iter().map(|c| c.3).sum::<f32>() + 6. * line.len().saturating_sub(1) as f32;
            let z = (room / sum.max(1.)).min(1.) * step / 0.8;
            let mut cx = x - sum * z * 0.5;
            for (key, track, text, wide) in line {
                let size = sz * z;
                out.push(Chip { key, track, text, at: pos2(cx + size * 0.5, y + first + g.stat * step * row as f32), size, wide: wide * z });
                cx += (wide + 6.) * z;
            }
        }
        out
    }

    /// One step of a unit. `level` is what an ability adds to the number that passes.
    #[allow(clippy::too_many_arguments)]
    fn plate(&self, at: Pos2, size: f32, trigger: bool, key: &str, level: Option<i64>, team: Color32, fired: f32, k: f32) {
        plate(&self.pen, at, size, trigger, key, level.map(|l| (l, 1.)), team, fired, k);
    }

    fn circuits(&self) {
        let g = self.g;
        let hush = self.hush();
        // Whoever acts gets the room its numbers need, on the side it faces.
        let busy: Vec<(f32, f32, f32)> = self.w.acts.iter().map(|a| (self.w.x(&a.unit, self.t), self.face(&a.unit), self.span(a)))
            .filter(|b| b.2 > 0.).collect();
        for (id, l) in &self.w.lives {
            let u = self.w.b.unit(id);
            let Some(trig) = &u.trigger else { continue };
            let l = l.at(self.t);
            let gone = l.dead.map_or(0., |d| ramp(self.t, d, 0.2));
            let left = if gone > 0. { ramp(self.t, l.rest, 0.25) } else { 0. };
            if left >= 1. || self.t < l.born || self.w.acts.iter().any(|a| a.unit == *id && self.moving(a)) {
                continue;
            }
            let x = self.w.x(id, self.t);
            let near = busy.iter().map(|&(bx, f, k)| {
                let d = (x - bx) * f;
                if d > 1. { k * (1. - ramp(d, g.cell * 4.4, g.cell)) } else { 0. }
            }).fold(0., f32::max);
            let wait = self.waiting(id);
            let w = wait.map_or(0., |w| smooth(ramp(self.t, w.t1, 0.16)));
            let team = self.team(id);
            let left = self.finale().map_or(left, |(l, k)| if l.unit == *id { left } else { left.max(0.75 * k) });
            let base = mix(0.7, 0.55, busy.iter().map(|b| b.2).fold(0., f32::max)) * (1. - 0.86 * hush) * (1. - 0.6 * gone) * (1. - left);
            for (n, node) in u.nodes.iter().enumerate() {
                let th = Thing::Tile(id.clone(), n as i32);
                let hot = self.look.hot.contains(&th);
                let k = if hot { 1. } else { (base + 0.3 * w * (1. - hush)) * self.lum(&th) * (1. - 0.93 * near) };
                self.link(id, n, node.parent, bright(ability_rgb(&node.ability)), 0.7 * k);
                // Awake: a slow current through the whole shape.
                if w > 0. && !hot {
                    let u = (self.t * 1.5 - (n as f32) * 0.5).rem_euclid(node_beat(u.nodes.len()));
                    self.run(&self.way(id, n, node.parent), u, team, 0.55 * w * k);
                }
                self.pen.settled(self.w.still(id, self.t));
                self.plate(self.tile(id, n as i32), self.size(id, n as i32), false, &node.ability, Some(node.level), team, if hot { 0.85 } else { 0. }, k);
            }
            let hot = self.look.hot.contains(&Thing::Pill(id.clone())) || self.look.hot.contains(&Thing::Tile(id.clone(), -1));
            let k = if hot { 1. } else { self.lum(&Thing::Pill(id.clone())) * mix(base, 1. - 0.5 * hush, w) };
            let p = self.pill(id);
            self.pen.settled(self.w.still(id, self.t));
            self.plate(p, self.size(id, -1), true, trig, None, team, if hot && wait.is_none() { 0.85 } else { 0. }, k);
            if let Some(wk) = wait {
                self.held(id, wk, p, k);
            }
        }
    }
    /// The way from an ability's parent to it: direct in the shape and up the ladder,
    /// around the steps between for a branch.
    fn way(&self, id: &str, n: usize, parent: i32) -> Vec<Pos2> {
        let (p, q) = (self.tile(id, n as i32), self.tile(id, parent));
        let (a, b) = (self.size(id, parent) * 0.5, self.size(id, n as i32) * 0.5);
        let d = (p - q).normalized();
        let reach = 1. / d.x.abs().max(d.y.abs()).max(0.01);
        let (s, e) = (q + d * a * reach, p - d * b * reach);
        if self.w.rank(id, parent) + 1 == self.w.rank(id, n as i32) {
            return vec![s, e];
        }
        let o = c01(self.straight(id, n as i32));
        let f = -self.face(id);
        let x = self.w.x(id, self.t) + f * self.cell(id) * 0.74;
        vec![mixp(s, q + vec2(f * a, 0.), o), mixp(mixp(s, e, 0.33), pos2(x, q.y), o), mixp(mixp(s, e, 0.67), pos2(x, p.y), o), mixp(e, p + vec2(f * b, 0.), o)]
    }
    fn link(&self, id: &str, n: usize, parent: i32, c: Color32, k: f32) {
        for w in self.way(id, n, parent).windows(2) {
            self.pen.line(w[0], w[1], 4., c, k);
        }
    }
    /// A woken unit holds its number, ready.
    fn held(&self, id: &str, wk: &Wake, p: Pos2, k: f32) {
        let g = self.g;
        let e = &self.w.b.events[wk.ev];
        let age = self.t - wk.t1;
        let pop = 1. + 0.45 * (1. - ramp(age, 0., 0.25)).powi(2);
        let beat = 0.75 + 0.25 * (self.t * 5. + p.x).sin();
        let c = tint(self.team(id), Color32::WHITE, 0.35);
        self.pen.ring(p, self.size(id, -1) * 0.56, 3.6, c, beat * k);
        self.pen.glow(p, g.rest * 1.2, c, 0.24 * beat * k);
        let s = text(e.a.unwrap(), e.c.unwrap_or(1));
        self.pen.settled(age > 0.3);
        let size = held_size(g.rest).min(g.rest * 0.9 / (0.6 * s.len() as f32).max(1.)) * pop;
        self.pen.num(&s, self.digits(id, -1, &s, size), Side::Left, size, Color32::WHITE, Color32::WHITE, k, c, 0.8);
    }

    /// Radius of the budget ring.
    fn dial(&self) -> f32 {
        (self.g.gap.min(100.) * 0.5).max(33.)
    }
    /// How far the ring in the middle makes room for two who meet there.
    fn meeting(&self) -> f32 {
        self.clash().map_or(0., |h| {
            let age = self.t - h.land;
            ramp(age, -LUNGE - 0.1, 0.1) * (1. - ramp(age, STOP + 0.16, 0.2))
        })
    }
    fn budget(&self) {
        let t = self.t;
        let at = self.budget_at();
        let r = self.dial();
        let turn = self.w.b.events.iter().enumerate().filter(|(i, e)| e.kind == "turn" && self.w.cues[*i].at <= t)
            .map(|(i, _)| self.w.cues[i].at).next_back().unwrap_or(-9.);
        let spent: Vec<f32> = self.w.b.events.iter().enumerate()
            .filter(|(i, e)| e.kind == "trigger" && !self.w.cues[*i].skip && self.w.cues[*i].at <= t && self.w.cues[*i].at >= turn)
            .map(|(i, _)| self.w.cues[i].at).collect();
        let used = spent.len();
        let heat = used as f32 / 10.;
        let over = ramp(t, self.w.cues.last().unwrap().at, 0.3);
        let lum = self.lum(&Thing::Budget) * (1. - 0.5 * self.hush()) * (1. - over) * self.clear(at.x) * (1. - self.meeting());
        let col = tint(ICE, HOT, smooth(heat * 1.2 - 0.2));
        for i in 0..10 {
            let a = i as f32 / 10. + 0.012;
            let on = i < used;
            let age = if on { t - spent[i] } else { 9. };
            let pop = (1. - ramp(age, 0., 0.4)).powi(2);
            let fill = ramp(t, turn + i as f32 * 0.025, 0.2);
            let _ = fill;
            self.pen.arc(at, r + 5. * pop, if on { 5. + 4. * pop } else { 3. }, a, a + 0.076, if on { tint(col, Color32::WHITE, pop) } else { ICE }, if on { 1. } else { 0.2 } * lum);
        }
        let done = self.w.b.events.iter().enumerate().find(|(i, e)| e.kind == "spent" && (0.0..0.9).contains(&(t - self.w.cues[*i].at)));
        let mut k = 0.;
        if let Some((i, _)) = done {
            let age = t - self.w.cues[i].at;
            k = 1. - age / 0.9;
            self.pen.ring(at, r + 160. * out3(age / 0.9), 8., HOT, k);
            self.pen.glow(at, r * 3., HOT, 0.7 * k);
        }
        let pop = spent.last().map_or(0., |s| (1. - ramp(t - s, 0., 0.3)).powi(2));
        let size = r * 0.7 * (1. + 0.16 * pop + 0.25 * k);
        let s = format!("{used}/10");
        let size = size.min(r * 1.4 / (0.6 * s.len() as f32) * (1. + 0.1 * pop + 0.15 * k));
        self.pen.settled(true);
        // The first time both sides tire, an hourglass turns over where the turn is counted. Later only the numbers say so.
        let sand = self.w.slams.iter().find_map(|s| s.tired).filter(|a| (0.0..TIRE + 0.5).contains(&(t - a))).map_or(0., |a| {
            let q = t - a;
            let k = smooth(ramp(q, 0., 0.2)) * (1. - smooth(ramp(q, TIRE + 0.15, 0.3)));
            self.pen.glow(at, r * 2.4, ASH, 0.3 * k);
            self.pen.ring(at, r + 420. * out3(ramp(q, 0.3, 1.1)), 5., ASH, 0.4 * (1. - ramp(q, 0.3, 1.1)) * ramp(q, 0.3, 0.05));
            self.pen.settled(false);
            self.pen.turned("fatigue", at, r * 1.15, PI * back(ramp(q, 0.12, 0.45)), fade(tint(ASH, Color32::WHITE, 0.45), k));
            k
        });
        {
            self.pen.num(&s, at, Side::Mid, size, tint(col, Color32::WHITE, 0.6), col, lum * 0.95 * (1. - sand), col, 0.5 + k);
        }
        // The spent trigger jumps to whoever acts.
        if let Some(a) = self.w.act(t) {
            let u = ramp(t, a.start - 0.02, 0.2);
            if u < 1. {
                let to = self.pill(&a.unit);
                let m = mixp(at, to, 0.5) + vec2(0., -70.);
                self.pen.volley(at, m, to, u, 1, self.team(&a.unit), 0.9);
            }
        }
    }

    /// Lines from what happened to whom it wakes, carrying the number. They stay until the unit acts.
    /// What one event wakes together leaves as one line and splits.
    fn threads(&self, over: bool) {
        let g = self.g;
        let t = self.t;
        for wk in &self.w.wakes {
            let e = &self.w.b.events[wk.ev];
            if t < wk.t0 || t > wk.until + 0.4 {
                continue;
            }
            let id = &wk.unit;
            let team = self.team(id);
            let lum = self.lum(&Thing::Pill(id.clone()));
            let s = text(e.a.unwrap(), e.c.unwrap_or(1));
            if wk.dropped && t > wk.until {
                if over {
                    // Out of triggers: the number falls away.
                    let q = ramp(t, wk.until, 0.4);
                    let size = held_size(g.rest);
                    let at = self.digits(id, -1, &s, size) + vec2(0., 50. * q * q);
                    self.pen.settled(false);
                    self.pen.num(&s, at, Side::Left, size, Color32::GRAY, HOT, 1. - q, HOT, 0.4);
                }
                continue;
            }
            let src = wk.src.clone();
            let kin: Vec<&Wake> = self.w.wakes.iter().filter(|o| self.w.b.events[o.ev].cause == e.cause && o.src == src).collect();
            let to = self.pill(id);
            let own = src == *id;
            // Lines leave from the shoulder, clear of the number a unit holds.
            let lean = if own { -self.face(id) } else { (kin.iter().map(|k| self.w.x(&k.unit, t)).sum::<f32>() / kin.len() as f32 - self.w.x(&src, t)).signum() };
            let from = self.feet(&src) + vec2(lean * 0.76, -0.76) * g.r;
            let far = (to.x - from.x).abs();
            let half = self.size(id, -1) * 0.5;
            let top = if own { to + vec2(lean * half, 0.) } else { pos2(to.x, to.y - half) };
            let sky = g.rest_y - g.rest * 2.1;
            let fork = kin.len() > 1;
            let u = ramp(t, wk.t0, wk.t1 - wk.t0);
            // The trunk belongs to the cause, each branch to whom it wakes.
            let split = pos2(from.x + lean * g.rest * 0.9, sky - 6.);
            const TRUNK: f32 = 0.4;
            let (start, m, v) = if fork {
                (split, pos2(mix(split.x, to.x, 0.6), split.y - 0.1 * far - 14.), smooth(ramp(u, TRUNK, 1. - TRUNK)))
            } else if own {
                (from, pos2(from.x + lean * g.rest * 0.9, mix(from.y, to.y, 0.6)), smooth(u))
            } else {
                (from, pos2(mix(from.x, to.x, 0.55), sky - 0.2 * far), smooth(u))
            };
            let trunk = Self::arch(from, pos2(from.x, mix(from.y, split.y, 0.6)), split);
            let first = kin.iter().filter(|k| t < k.until + 0.4).map(|k| k.ev).min() == Some(wk.ev);
            let ink = if kin.iter().all(|k| self.face(&k.unit) == self.face(id)) { team } else { ICE };
            if over && u < 1. {
                let q = ramp(u, 0., 0.7);
                self.pen.ring(self.feet(&src), g.r * (0.6 + 1.1 * out3(q)), 8. * (1. - q) + 1., Color32::WHITE, 0.7 * (1. - q));
                if fork {
                    let b = ramp(u, 0., TRUNK);
                    if first && b < 1. {
                        self.run(&trunk, smooth(b), ink, 1.3 * lum);
                    }
                    let b = ramp(u, TRUNK, 0.4);
                    if first && b > 0. {
                        self.pen.ring(split, 8. + 46. * out3(b), 5. * (1. - b) + 1., ink, 1. - b);
                        self.pen.glow(split, 60., ink, 0.7 * (1. - b));
                    }
                }
                if v > 0. {
                    self.pen.volley(start, m, top, v, 1, team, 1.1 * lum);
                    self.pen.flying.borrow_mut().push(Flight {
                        text: s.clone(),
                        at: bez(start, m, top, v),
                        size: held_size(g.rest) * (1.05 + 0.25 * (v * PI).sin()),
                        col: team,
                        alpha: ramp(v, 0.02, 0.12) * (1. - ramp(v, 0.94, 0.06)) * lum,
                        icon: None,
                    });
                }
            }
            if over {
                continue;
            }
            let act = t >= wk.until;
            let calm = 1. - 0.8 * self.hush();
            let k = lum * if act { 0.85 * (1. - ramp(t, wk.until, 0.4)) } else { 0.36 * smooth(ramp(v, 0.2, 0.8)) * calm };
            self.pen.curve(start, m, top, if act { 5. } else { 3.2 }, team, k, None);
            // One beat runs up the trunk and down every branch at once.
            let beat = ((t - wk.t1) * 0.95).rem_euclid(1.);
            let live = if u < 1. { 0. } else { 1.9 * k };
            if fork {
                if first {
                    let k = lum * smooth(ramp(u, 0., TRUNK)) * calm * if kin.iter().all(|k| t >= k.until) { 0.5 * (1. - ramp(t, wk.until, 0.4)) } else { 0.5 };
                    let line: Vec<_> = trunk.iter().map(|p| (*p, k)).collect();
                    self.pen.trail(&line, 4.6, ink);
                    self.pen.glow(split, 26., ink, 0.9 * k);
                    self.pen.ring(split, 5., 3., Color32::WHITE, 1.2 * k);
                    if u >= 1. {
                        self.run(&trunk, beat / TRUNK, ink, 1.6 * k);
                    }
                }
                self.run(&Self::arch(start, m, top), (beat - TRUNK) / (1. - TRUNK), team, live);
            } else {
                self.run(&Self::arch(start, m, top), beat, team, live);
            }
        }
    }

    fn ladders(&self) {
        let g = self.g;
        let t = self.t;
        for a in &self.w.acts {
            if !self.moving(a) {
                continue;
            }
            let open = self.span(a);
            let id = &a.unit;
            let u = self.w.b.unit(id);
            let (team, face) = (self.team(id), self.face(id));
            let lum = |n: i32| self.lum(&Thing::Tile(id.clone(), n));
            // A soft hollow for the numbers.
            let cell = self.cell(id);
            let last = (0..u.nodes.len() as i32).max_by_key(|&n| self.w.rank(id, n)).unwrap_or(-1);
            let top = self.tile(id, last);
            let foot = pos2(self.w.x(id, t), self.foot(id) - cell * 1.13);
            let top = pos2(foot.x, top.y);
            let area = Rect::from_two_pos(top - vec2(0., cell * 0.35), foot + vec2(face * cell * 2.7, cell * 0.3));
            self.pen.shade(area, cell * 0.55, 0.72 * open);
            let steps: Vec<usize> = [a.trig].into_iter().chain(a.nodes.iter().copied()).collect();
            // Which ability each step fired. Steps come in fire order, abilities in build order.
            let who: Vec<i32> = [-1].into_iter().chain(a.nodes.iter().map(|&e| self.w.b.events[e].more["node"].as_i64().unwrap() as i32)).collect();
            let step = |n: i32| who.iter().position(|&w| w == n);
            let empty = |k: usize| k > 0 && self.w.b.events[steps[k]].a == Some(0);
            let now = steps.iter().rposition(|&e| t >= self.w.cues[e].at).unwrap_or(0);
            let landed = |k: usize| k == 0 || t >= self.w.cues[steps[k]].land;
            for (n, node) in u.nodes.iter().enumerate() {
                let hop = step(n as i32).filter(|&k| k <= now).map_or(0., |k| {
                    let c = self.w.cues[steps[k]];
                    ramp(t, c.at, c.land - c.at)
                });
                let c = bright(ability_rgb(&node.ability));
                // Pulling straight, a link flashes taut.
                let pull = (PI * self.flex(id)).sin() * open;
                self.link(id, n, node.parent, tint(c, Color32::WHITE, 0.6 * pull), (0.45 + 0.55 * hop + 0.5 * pull) * lum(n as i32));
                let way = self.way(id, n, node.parent);
                if hop > 0. && hop < 1. {
                    self.run(&way, hop, team, 1.5 * lum(n as i32));
                } else if hop >= 1. {
                    // Behind the number the current keeps running.
                    self.run(&way, ((t - a.start) * 2.4 - n as f32 * 0.4).fract(), team, 0.6 * open * lum(n as i32));
                }
            }
            // From the portrait into the trigger, around its number.
            let (body, t0) = (self.feet(id), self.tile(id, -1));
            let edge = self.size(id, -1) * 0.5;
            let stem = Self::arch(body - vec2(face * g.r * 0.62, g.r * 0.86), pos2(t0.x - face * (edge + cell * 0.4), mix(t0.y, body.y - g.r, 0.45)), t0 - vec2(face * edge, 0.));
            self.pen.trail(&stem.iter().map(|p| (*p, 0.55 * open * lum(-1))).collect::<Vec<_>>(), 3.2, team);
            self.run(&stem, ((t - a.start + 0.06) * 2.6).fract(), team, 1.1 * open * lum(-1));
            let taut = self.flex(id) >= 1.;
            self.pen.settled(taut);
            self.plate(self.tile(id, -1), self.size(id, -1), true, u.trigger.as_ref().unwrap(), None, team, open, lum(-1));
            for (n, node) in u.nodes.iter().enumerate() {
                let k = step(n as i32);
                let on = k.is_some_and(|k| k < now || k == now && landed(now));
                let age = k.map_or(9., |k| t - self.w.cues[steps[k]].land);
                let pop = if on { 1. + 0.24 * (1. - ramp(age, 0., 0.22)).powi(2) } else { 1. };
                // One that found nothing to do only flickers.
                let fired = if !on { 0. } else if k.is_some_and(empty) { open * (0.35 - 0.35 * ramp(age, 0., 0.3)) } else { open };
                let near = self.crowded(id);
                self.pen.settled(taut && age > 0.25);
                self.plate(self.tile(id, n as i32), self.size(id, n as i32) * pop, false, &node.ability, Some(node.level), team, fired, mix(0.8, 1., fired) * lum(n as i32) * (1. - 0.9 * near * smooth(1. - 1.6 * self.flex(id))));
            }
            // Numbers left on the steps, then the live one.
            let small = cell * 0.44;
            for k in 0..=now {
                let e = &self.w.b.events[steps[k]];
                let c = self.w.cues[steps[k]];
                let (ea, ec) = (e.a.unwrap_or(0), e.c.unwrap_or(1));
                let live = k == now;
                // The number it waited with never blinks as the pull begins.
                let me = who[k];
                let lum = lum(me) * if k == 0 && t < a.start + 0.25 { 1. } else { open };
                let col = if k == 0 { team } else { self.rgb(steps[k]) };
                let big = if k == 0 { cell * 0.6 } else { self.large(ea * ec, cell) };
                self.pen.settled(false);
                if live && !landed(k) {
                    // Climbing from its parent, picking up what this ability adds.
                    let par = step(u.nodes[me as usize].parent).unwrap_or(0);
                    let pe = &self.w.b.events[steps[par]];
                    let q = ramp(t, c.at, c.land - c.at);
                    let s = text(pe.a.unwrap(), pe.c.unwrap_or(1));
                    let from = self.digits(id, who[par], &s, big);
                    let plus = reading::Step::read(e, content::rules().rules_version).plus();
                    let both = format!("{s}{plus}");
                    let big = self.fitted(id, me, &both, big);
                    let to = self.digits(id, me, &both, big);
                    let v = smooth(ramp(q, 0.02, 0.45));
                    let at = mixp(from, to, v);
                    self.pen.trail(&[(from + vec2(18., 0.), 0.), (at + vec2(18., 0.), 0.4 * v)], 14., col);
                    self.pen.num(&s, at, Side::Left, big, Color32::WHITE, tint(col, Color32::WHITE, 0.6), lum, col, 1.);
                    let add = back(ramp(q, 0.4, 0.25));
                    if q > 0.4 {
                        self.pen.num(&plus, at + vec2(self.pen.width(&s, big), 0.), Side::Left, big * (0.6 + 0.4 * add), col, tint(col, Color32::WHITE, 0.25), lum * ramp(q, 0.4, 0.12), col, 1.4);
                    }
                    continue;
                }
                if empty(k) {
                    continue;
                }
                // The step stays empty while its number is away: climbing on, or flying off.
                let mut there = 1f32;
                if !live && !landed(now) && u.nodes[who[now] as usize].parent == me {
                    there = ramp(t, mix(self.w.cues[steps[now]].at, self.w.cues[steps[now]].land, 0.6), 0.08);
                }
                let go = self.leaves(steps[k]);
                if k > 0 && t >= go {
                    there = there.min(ramp(t, mix(go, c.arrive, 0.46), 0.1));
                }
                let age = t - if k == 0 { c.at } else { c.land };
                let hit = if k == 0 { 0. } else { (1. - ramp(age, 0., 0.2)).powi(2) };
                let calm = if k == 0 { ramp(t, steps.get(1).map_or(1e9, |&e| self.w.cues[e].at), 0.12) } else { ramp(t, go, 0.1) };
                let size = mix(big, small, calm) * (1. + 0.4 * hit);
                let s = text(ea, ec);
                let size = self.fitted(id, me, &s, size);
                let at = self.digits(id, me, &s, size);
                self.pen.settled(!live && calm >= 1. && there >= 1. && self.flex(id) >= 1.);
                let lo = tint(col, Color32::WHITE, mix(0.55, 0.35, calm));
                self.pen.num(&s, at, Side::Left, size, Color32::WHITE, lo, lum * there * mix(1., 0.8, calm), col, mix(1., 0.3, calm) + 1.4 * hit);
                if k > 0 {
                    // What came up to it and what it put on top: the sum goes on to the next one.
                    let step = reading::Step::read(e, content::rules().rules_version);
                    let (a, b) = (short(step.from), step.plus());
                    let z = self.fitted(id, me, &format!("{a}{b}"), (cell * 0.25).clamp(12., 17.));
                    let (wa, wb) = (self.pen.width(&a, z), self.pen.width(&b, z));
                    let x = if self.face(id) > 0. { at.x + 1. } else { at.x + self.pen.width(&s, size) - wa - wb - 1. };
                    let y = at.y + size * 0.5 + z * 0.42;
                    let k = lum * ramp(age, 0.05, 0.15);
                    self.pen.settled(false);
                    self.pen.num(&a, pos2(x, y), Side::Left, z, Color32::WHITE, Color32::WHITE, 0.75 * k, col, 0.);
                    self.pen.num(&b, pos2(x + wa, y), Side::Left, z, tint(col, Color32::WHITE, 0.25), col, k, col, 0.4);
                }
                if live && k > 0 {
                    let q = ramp(age, 0., 0.4);
                    self.pen.ring(self.tile(id, me), cell * (0.5 + 0.9 * out3(q)), 6. * (1. - q) + 1., col, 0.8 * (1. - q));
                    self.pen.glow(at + vec2(size * 0.7, 0.), size * 2.2, col, (0.2 + 0.4 * hit) * (1. - calm));
                }
            }
        }
    }
    /// The open eye over a unit whose next hit doubles.
    fn eye(&self, id: &str) -> Pos2 {
        let v = self.w.dooms.get(id).map_or(0, |d| d.total.whole(self.t));
        let y = if v > 0 { self.w.doom(v, self.t) * 0.5 + 20. } else { 0. };
        let at = self.doom_at(id) - vec2(0., y);
        if at.y < 20. {
            // No room above a tall number: beside it, towards the middle.
            let half = span(&short(v), self.w.doom(v, self.t)) * 0.5 + 24.;
            return pos2(at.x + if at.x < W * 0.5 { half } else { -half }, self.g.sky - 30.);
        }
        pos2(at.x, at.y.max(26.))
    }
    /// How much someone else's numbers need this unit's room.
    fn crowded(&self, id: &str) -> f32 {
        self.w.acts.iter().filter(|a| a.unit != id).map(|a| {
            let d = (self.w.x(id, self.t) - self.w.x(&a.unit, self.t)) * self.face(&a.unit);
            if d > 1. { self.span(a) * (1. - ramp(d, self.g.cell * 4.4, self.g.cell)) } else { 0. }
        }).fold(0., f32::max)
    }
    /// Size of a number while it is the one that counts.
    fn large(&self, v: i64, cell: f32) -> f32 {
        cell * (0.66 + 0.064 * (v.max(1) as f32).ln()).min(1.2)
    }
    /// When an ability's effect sets off.
    fn leaves(&self, ev: usize) -> f32 {
        let c = self.w.cues[ev];
        c.land + (c.dur * 0.72).min(c.arrive - c.land) * 0.26
    }

    /// Effects leave the abilities and carry their number to whoever they touch.
    fn flights(&self) {
        let g = self.g;
        let t = self.t;
        for (i, e) in self.w.b.events.iter().enumerate() {
            let c = self.w.cues[i];
            if c.skip || t < c.at || t > c.arrive + 0.5 {
                continue;
            }
            let unit = e.unit.as_deref().unwrap_or("");
            let late = (t - c.arrive) / 0.4;
            match e.kind.as_str() {
                "strike" => {
                    // The number springs from where they met and goes up over the one who was hit.
                    let u = ramp(t, c.land + 0.05, c.arrive - c.land - 0.05);
                    let from = self.clash().map_or(self.feet(unit), |h| h.at) + vec2(self.face(unit) * g.r * 0.5, -g.r * 0.7);
                    let to = self.under(e.more["target"].as_str().unwrap());
                    let m = pos2(mix(from.x, to.x, 0.4), mix(from.y, to.y, 1.1));
                    self.carry(from, m, to, smooth(u), 1, EMBER, &short(e.a.unwrap()), g.cell * 0.85, late);
                }
                "bomb" => {
                    let from = self.feet(unit);
                    let col = bright(ability_rgb("bomb"));
                    let q = ramp(t, c.at, 0.4);
                    self.pen.ring(from, g.r * (0.6 + 2.8 * out3(q)), 16. * (1. - q) + 1., col, 1. - q);
                    self.pen.glow(from, g.r * 3.4, col, 0.9 * (1. - q));
                    self.sparks(from, 40, 420., t - c.at, 0.6, col, 3.);
                    for to in e.more["targets"].as_array().unwrap() {
                        let to = self.under(to.as_str().unwrap());
                        let u = ramp(t, c.at + 0.04, c.arrive - c.at - 0.04);
                        let m = pos2(mix(from.x, to.x, 0.7), mix(from.y, to.y, 0.35));
                        self.carry(from, m, to, smooth(u), 1, col, &short(e.more["n"].as_i64().unwrap()), g.cell * 0.66, late);
                    }
                }
                "node" => {
                    let ability = e.more["ability"].as_str().unwrap();
                    let k = e.more["node"].as_i64().unwrap() as i32;
                    if let Some(prey) = e.more.get("sacrifice").and_then(|v| v.as_str()) {
                        // The life it takes runs into it.
                        let (from, to) = (self.feet(prey), self.tile(unit, k));
                        let u = ramp(t, c.at, c.land - c.at);
                        if t < c.land + 0.15 {
                            let m = pos2(mix(from.x, to.x, 0.3), from.y.min(to.y) - 30.);
                            self.pen.volley(from, m, to, if t < c.land { smooth(u) } else { 1. + (t - c.land) }, 6, bright(ability_rgb("bone")), 1.);
                        }
                    }
                    let col = self.rgb(i);
                    let go = self.leaves(i);
                    if t < go {
                        continue;
                    }
                    let u = ramp(t, go, c.arrive - go);
                    let u = u * u * (1.6 - 0.6 * u);
                    let v = e.a.unwrap() * e.c.unwrap_or(1);
                    let cell = self.cell(unit);
                    let size = self.large(v, cell);
                    let targets = e.more["targets"].as_array().unwrap();
                    for (part,h) in targets.iter().enumerate() {
                        let to_id = h["unit"].as_str().unwrap();
                        if h.get("damage").is_some() {
                            let n = h["c"].as_i64().unwrap();
                            let amount = if content::rules().rules_version >= 2 { h["a"].as_i64().unwrap() } else { e.a.unwrap() };
                            let s = text(amount, n);
                            let from = self.digits(unit, k, &s, size) + vec2(self.pen.width(&s, size) * 0.5, 0.);
                            let to = self.under(to_id);
                            // Comes up from below, clear of the other hanging numbers.
                            let m = pos2(mix(from.x, to.x, 0.72), from.y.max(to.y + 50.) - 0.05 * (to.x - from.x).abs());
                            self.carry(from, m, to, u, n, col, &s, size, late);
                        } else {
                            // A combined gift has two state changes on one
                            // target. Carry one legible value for both.
                            if matches!(ability, "blessing" | "grow") && h.get("strength").is_some() { continue; }
                            if ability == "siphon" && h.get("vitality").is_some() { continue; }
                            let n = if content::rules().rules_version >= 2 {
                                // A single flight shows the total change for one target.
                                if targets[..part].iter().any(|g| g["unit"] == to_id) { continue; }
                                let total: i64 = targets.iter().filter(|g| g["unit"] == to_id)
                                    .filter_map(|g| ["shield","heal","vitality","strength","plague","bomb","expose","summon","thorns","rob"]
                                        .iter().find_map(|k| g.get(*k)?.as_i64())).sum();
                                short(total)
                            } else if ability == "siphon" {
                                let total = e.more["targets"].as_array().unwrap().iter()
                                    .filter_map(|g| g.get("heal").or_else(|| g.get("vitality"))?.as_i64()).sum();
                                short(total)
                            } else {
                                ["shield", "heal", "vitality", "strength", "plague", "bomb", "summon", "thorns", "rob"].iter()
                                    .find_map(|k| h.get(*k)).and_then(|v| v.as_i64()).map_or(String::new(), short)
                            };
                            // Rob goes from the affected unit to the caster.
                            // The victim need not have an ability at node k.
                            let (from, to) = if matches!(ability, "siphon" | "break") && h.get("rob").is_some() {
                                (self.feet(to_id), self.tile(unit, k))
                            } else if h.get("rob").is_some() {
                                (self.feet(to_id), self.feet(unit))
                            } else {
                                (self.digits(unit, k, &n, size) + vec2(self.pen.width(&n, size) * 0.5, 0.), self.feet(to_id))
                            };
                            let m = if to_id == unit {
                                // Around its own numbers.
                                pos2(from.x + self.face(unit) * g.cell * 4.6, mix(from.y, to.y, 0.6))
                            } else {
                                pos2(if (to.x - from.x) * self.face(unit) < 0. { from.x + self.face(unit) * g.cell * 0.4 } else { mix(from.x, to.x, 0.3) }, from.y.min(to.y) - g.cell * 1.8 - 0.12 * (to.x - from.x).abs())
                            };
                            self.gift(from, m, to, u, ability, col, &n, size, late);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    /// Just below a unit's hanging number.
    fn under(&self, id: &str) -> Pos2 {
        let v = self.w.dooms.get(id).map_or(0, |d| d.total.whole(self.t));
        self.doom_at(id) + vec2(0., if v > 0 { self.w.doom(v, self.t) * 0.42 + 32. } else { 14. })
    }
    /// The number itself leaves its step and flies, then melts into the pile.
    #[allow(clippy::too_many_arguments)]
    fn carry(&self, a: Pos2, m: Pos2, b: Pos2, u: f32, n: i64, c: Color32, s: &str, size: f32, late: f32) {
        self.pen.volley(a, m, b, if u < 1. { u } else { 1. + late.max(0.) * 0.35 }, n, c, 0.9);
        if u < 1. && u > 0. {
            let p = bez(a, m, b, u);
            let half = self.pen.width(s, size) * 0.58;
            let p = pos2(p.x.clamp(24. + half, W - 24. - half), p.y.max(40.));
            self.pen.flying.borrow_mut().push(Flight { text: s.into(), at: p, size: size * (1. + 0.15 * u), col: c, alpha: 1. - ramp(u, 0.76, 0.2), icon: None });
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn gift(&self, a: Pos2, m: Pos2, b: Pos2, u: f32, key: &str, c: Color32, n: &str, size: f32, late: f32) {
        let g = self.g;
        self.pen.volley(a, m, b, if u < 1. { u } else { 1. + late.max(0.) * 0.35 }, 1, c, 1.);
        if u > 0. && u < 1. {
            let size = mix(size, g.cell * 0.6, u);
            self.pen.flying.borrow_mut().push(Flight { text: n.into(), at: bez(a, m, b, u), size, col: c, alpha: 1. - ramp(u, 0.8, 0.16), icon: Some(key.into()) });
        } else if (0.0..1.25).contains(&late) {
            // It settles into the portrait.
            let q = c01(late);
            self.pen.ring(b, g.r * (1.9 - 0.75 * out3(q)), 7. * (1. - q) + 1., c, 1. - q);
            self.pen.icon(false, key, b, g.r * (1.1 + 0.5 * q), light(c, 0.9 * (1. - q)));
        }
    }

    /// From each hanging number down to whom it will hit.
    fn tethers(&self) {
        let t = self.t;
        for (id, d) in &self.w.dooms {
            let v = d.total.now(t).0;
            if v <= 0. {
                continue;
            }
            let (from, at) = self.next_hit(id);
            let tired = self.falling(id).is_some_and(|f| f.0.tired.is_some());
            let heat = if tired { ASH } else { HOT };
            let hold = ramp(t, from, at - FALL - from);
            let drop = ramp(t, at - FALL, FALL);
            let lum = self.lum(&Thing::Doom(id.clone())) * (1. - drop);
            let k = (0.24 + 0.5 * hold) * lum;
            let wide = 3. + force(v as i64) * 0.5;
            let head = self.under(id) - vec2(0., 8.);
            let body = self.feet(id) - vec2(0., self.g.r * 1.12);
            // At rest it stops above the abilities. Once the numbers hang alone it reaches the body.
            let top = self.crown(id).y;
            let tip = mixp(head, body, c01((top - head.y) / (body.y - head.y)));
            if tip.y > head.y + 6. {
                self.pen.trail(&[(head, k * 0.5), (mixp(head, tip, 0.6), k), (tip, k * 1.4)], wide, heat);
            }
            self.pen.trail(&[(tip, k * 1.2 * hold), (body, k * 1.6 * hold)], wide, heat);
            if !tired {
                self.crackle(head, body, v as i64, hold, lum);
            }
        }
    }
    /// The slam a hanging number waits for, and when it lands on this unit.
    fn next_hit(&self, id: &str) -> (f32, f32) {
        self.falling(id).map_or((1e6, 1e7), |(s, h)| (s.hold, h.at))
    }
    fn falling(&self, id: &str) -> Option<(&Slam, &Hit)> {
        let s = self.w.slams.iter().find(|s| self.t < s.impact)?;
        Some((s, s.hits.iter().find(|h| h.unit == id)?))
    }

    fn dooms(&self) {
        let t = self.t;
        let none = Doom::default();
        for (id, life) in &self.w.lives {
            let d = self.w.dooms.get(id).unwrap_or(&none);
            let (v, age) = d.total.now(t);
            let lum = self.lum(&Thing::Doom(id.clone()));
            // An open eye waits over the target: the next hit doubles.
            for &(at, v) in &d.lost {
                // Its target is gone: the number goes out.
                let q = (t - at) / 0.45;
                if (0.0..1.).contains(&q) {
                    let p = self.doom_at(id) + vec2(0., 26. * q * q);
                    self.pen.settled(false);
                    self.pen.num(&short(v), p, Side::Mid, self.w.doom(v, at), Color32::GRAY, HOT, 0.8 * (1. - q), HOT, 0.4);
                }
            }
            if life.expose.now(t).0 > 0. && life.at(t).dead.is_none_or(|x| t < x) {
                let (_, a) = life.expose.now(t);
                let k = (1. - ramp(a, 0., 0.3)).powi(2);
                let at = self.eye(id);
                let lum = if self.look.hot.contains(&Thing::Chip(id.clone(), "expose")) { 1. } else { lum };
                self.pen.glow(at, 70., EYE, (0.3 + 0.5 * k) * lum);
                self.pen.icon(false, "expose", at, 34. * (1. + k), fade(EYE, lum));
            }
            if v <= 0. {
                continue;
            }
            let v = d.total.whole(t);
            let s = short(v);
            let (from, land) = self.next_hit(id);
            let mut at = self.doom_at(id);
            let hit = if age > 50. { 0. } else { (1. - ramp(age, 0., 0.26)).powi(2) };
            let mut size = self.w.doom(v, t) * (1. + if v > 99 { 0.17 } else { 0.4 } * hit);
            let hold = ramp(t, from, land - FALL - from);
            let tired = self.falling(id).is_some_and(|f| f.0.tired.is_some());
            let heat = if tired { ASH } else { HOT };
            let drop = ramp(t, land - FALL, FALL);
            let f = force(v);
            // Never still: it strains upward on its tether, harder until it lets go.
            at.y += (3. + f * 0.35) * (t * 2.1 + at.x).sin() * (1. - hold);
            at.y -= (18. + f * 0.5) * hold * hold * (1. - drop);
            let sh = f * (0.05 + 0.4 * hold * hold) * (1. - drop);
            at += vec2((t * 97.).sin(), (t * 113.).cos()) * sh;
            let alone = self.falling(id).is_some_and(|(s, _)| s.hits.len() == 1);
            size *= 1. + if v > 2000 && alone { 0.3 } else { 0.07 } * smooth(hold);
            let wide = |size: f32| size * 0.3 * s.len() as f32;
            at.y = at.y.max(size * 0.37 + 8.);
            let mut thin = 1.;
            if drop > 0. {
                let h = self.falling(id).unwrap().1;
                let to = self.contact(h);
                let q = drop.powi(3);
                size = mix(size, h.tight, drop * drop);
                let tail = mixp(at, to, (q - 0.45).max(0.));
                at = mixp(at, to, q);
                self.pen.trail(&[(tail, 0.), (at, 0.8)], size * 0.8, heat);
                thin = 1. - drop;
            }
            at.x = at.x.clamp(wide(size) + 40., W - wide(size) - 40.);
            self.pen.glow(at, size * 1.9, heat, (0.2 + 0.25 * hit + 0.3 * hold) * lum);
            let hot = 0.8 * hit.max(hold);
            self.pen.settled(hold <= 0. && age > 0.3 && d.x.now(t).1 > 0.25);
            self.pen.num(&s, at, Side::Mid, size, Color32::WHITE, tint(heat, Color32::WHITE, hot * 0.55), lum, heat, 1. + hit + hold);
            if tired {
                self.pen.icon(false, "fatigue", at + vec2(0., size * 0.42 + 14. + size * 0.3), (size * 0.6).max(24.), fade(tint(ASH, Color32::WHITE, 0.3), lum * thin.min(1. - drop)));
            }
            // Its history: one layer per hit, as wide as its share.
            let from = self.w.slams.iter().rev().find(|s| s.impact <= t).map_or(-1., |s| s.impact);
            let adds: Vec<&Add> = d.adds.iter().filter(|a| a.t > from && a.t <= t).collect();
            let y = at.y + size * 0.42 + 7.;
            let len = (wide(size) * 2.).max(40.);
            let high = 5. + f * 0.35;
            let sum: f32 = adds.iter().map(|a| a.n as f32).sum();
            let floor = 7f32.min(len / adds.len() as f32 * 0.6);
            let spare = len - floor * adds.len() as f32;
            let mut x = at.x - len * 0.5;
            for a in &adds {
                let w = floor + spare * a.n as f32 / sum;
                let c = layer(&a.key);
                let new = (1. - ramp(t - a.t, 0., 0.3)).powi(2);
                let r = Rect::from_min_size(pos2(x + 1., y - high * 0.5 * (1. + new)), vec2((w - 2.).max(2.), high * (1. + new)));
                self.pen.plate(r, 2., fade(tint(c, Color32::WHITE, new), lum * thin), if a.twice { fade(EYE, lum * thin) } else { Color32::TRANSPARENT }, if a.twice { 2. } else { 0. });
                x += w;
            }
            if let Some(a) = adds.last().filter(|a| a.how != s && !a.how.is_empty()) {
                let q = (t - a.t) / 0.6;
                if (0.0..1.).contains(&q) && drop == 0. {
                    let c = if a.twice { EYE } else { tint(layer(&a.key), Color32::WHITE, 0.5) };
                    if a.twice {
                        self.pen.ring(at, 60. + 190. * out3(q), 10. * (1. - q) + 1., EYE, 1. - q);
                    }
                    self.pen.settled(false);
                    self.pen.num(&a.how, pos2(at.x, y + 22. + 8. * out3(q)), Side::Mid, 31., c, c, 1. - q.powi(4), c, 0.7);
                }
            }
        }
    }
    /// Where a falling number touches its own target.
    fn contact(&self, h: &Hit) -> Pos2 {
        let at = self.feet(&h.unit);
        let half = span(&short(h.total), h.tight) * 0.5 + 16.;
        pos2(at.x.clamp(half, W - half), at.y - self.g.r * 0.35)
    }

    fn impacts(&self) {
        let t = self.t;
        let g = self.g;
        for s in &self.w.slams {
            if t > s.impact + 2.8 {
                continue;
            }
            let age = (t - s.impact).max(0.);
            let white = if t < s.impact { 0. } else { (1. - age / 0.09).max(0.) * (force(s.top) / 16.).min(0.85) };
            for h in &s.hits {
                let age = t - h.at;
                if age < 0. {
                    continue;
                }
                let at = self.feet(&h.unit);
                let f = force(h.total);
                let blocked = h.lost == 0;
                let first = s.crown.as_ref() == Some(&h.unit);
                let tired = s.tired.is_some();
                let c = if first { GOLD } else if blocked { PINK } else if tired { ASH } else { HOT };
                // It wears them out, it does not strike them.
                let f = if tired { f * 0.4 } else { f };
                let r = g.r;
                self.pen.glow(at, r * (2.5 + f * 0.65), c, 0.75 * (1. - age / 0.5).max(0.));
                self.pen.glow(at, r * (1.4 + f * 0.25), Color32::WHITE, 0.45 * (1. - age / 0.14).max(0.));
                for (d, w) in [(0., 1.), (0.09, 0.6)] {
                    let q = (age - d) / (0.45 + 0.03 * f);
                    if (0.0..1.).contains(&q) {
                        self.pen.ring(at, r + (60. + f * 42.) * out3(q), (4. + f * 1.6) * (1. - q) + 1., if d > 0. { Color32::WHITE } else { c }, w * (1. - q));
                    }
                }
                if first {
                    self.crown_of(at, age, s.mark);
                }
                if h.total > 300 && !tired {
                    self.rays(at, age, f, (h.total % 9973) as f32);
                }
                // A flat blade of light along the floor.
                let q = age / 0.4;
                if q < 1. {
                    let l = (80. + f * 75.) * out3(q * 2.);
                    self.pen.trail(&[(at - vec2(l, 0.), 0.), (at, 1. - q), (at + vec2(l, 0.), 0.)], (6. + f * 1.6) * (1. - q), if tired { ASH } else { EMBER });
                }
                let n = if tired { 8 } else { (10. + (h.total as f32).powf(0.62) * 2.6).min(230.) as usize };
                self.sparks(at, n, 140. + f * 68., age, 0.5 + 0.045 * f, c, (h.total % 9973) as f32);
                if h.huge && !tired {
                    // The room answers late.
                    for (d, w, c) in [(0.28, 26., EMBER), (0.55, 14., HOT), (0.9, 7., EMBER)] {
                        let q = (age - d) / 1.1;
                        if (0.0..1.).contains(&q) {
                            self.pen.ring(at, 120. + 900. * out3(q), w * (1. - q) + 1., c, 0.7 * (1. - q));
                        }
                    }
                    self.sparks(at, 170, 1500., age, 2.6, EMBER, 91.);
                    self.pen.glow(at, 700., HOT, 0.4 * (1. - age / 2.4).max(0.));
                }
                if h.soak > 0 {
                    self.sparks(at, 22, 330., age, 0.6, PINK, 7.);
                }
                // The number bites, springs clear of the body to be read, then bursts.
                let still = stay(h.total) + s.impact - h.at;
                let q = ramp(age, still, 0.24);
                let k = 1. - q;
                let up = ramp(age, 0.03, 0.15);
                let full = h.full;
                let knock = out3(ramp(t, h.bump, 0.2));
                let size = mix(h.tight, full, back(up)) * (1. + 0.09 * out3(q)) * mix(1., h.scale, knock);
                let c0 = self.contact(h);
                let half = (span(&short(h.total), full) * 0.5 + 40.).min(W * 0.5);
                let p = pos2(mix(c0.x, at.x.clamp(half, W - half), out3(up)), mix(mix(c0.y, h.y, out3(up)), h.up, knock));
                self.pen.settled(false);
                self.pen.num(&short(h.total), p, Side::Mid, size, Color32::WHITE, tint(Color32::WHITE, c, 0.7 * ramp(age, 0.03, still)), k * k, c, 2. * k);
            }
            if white > 0.01 && s.tired.is_none() {
                let h = s.hits.iter().max_by_key(|h| h.total).unwrap();
                self.pen.glow(self.feet(&h.unit), 1100., Color32::from_rgb(255, 120, 78), white);
            }
        }
        for l in self.w.lives.iter() {
            for d in l.1.spans.iter().filter(|s| s.dead.is_some()).map(|s| s.rest) {
                let c = bright(look_rgb(&self.w.b.unit(l.0).look));
                let at = self.feet(l.0);
                self.sparks(at, 46, 190., t - d, 0.95, c, d);
                let q = (t - d) / 0.6;
                if (0.0..1.).contains(&q) {
                    self.pen.ring(at, g.r * (1.1 + 0.7 * out3(q)), 5. * (1. - q) + 1., c, 1. - q);
                }
            }
        }
        // The winners rise and light the room in their colour.
        let end = self.w.cues.last().unwrap().at;
        if t > end {
            let mut col = ICE;
            for (id, l) in &self.w.lives {
                if !l.falls() {
                    col = self.team(id);
                    let q = ramp(t, end + 0.15, 1.1);
                    let at = self.feet(id);
                    self.pen.ring(at, g.r * (1.1 + 0.8 * out3(q)), 8. * (1. - q) + 1., col, 0.9 * (1. - q));
                    self.pen.glow(at, g.r * 2.8, col, 0.3 * smooth(q));
                }
            }
            let k = smooth(ramp(t, end + 0.2, 0.9));
            let mut m = epaint::Mesh::default();
            for i in 0..90 {
                let h = |k: f32| hash(i as f32 * 3.1 + k);
                let v = 40. + 70. * h(1.);
                let y = (h(2.) * 760. + (t - end) * v).rem_euclid(760.) - 20.;
                let x = h(3.) * W + 22. * (t * 0.8 + h(4.) * TAU).sin();
                self.pen.trail_into(&mut m, &[(pos2(x, y - 9.), 0.), (pos2(x, y), k * (0.3 + 0.6 * h(5.)))], 3., if h(6.) > 0.75 { Color32::WHITE } else { col });
            }
            self.pen.s.paint.add(Shape::mesh(m));
        }
    }
    /// The first number of its size in a run: the room turns gold once, wider with every nought.
    fn crown_of(&self, at: Pos2, age: f32, mark: u32) {
        let big = mark as f32 - 1.;
        let life = 1.1 + 0.25 * big;
        if age > life {
            return;
        }
        let q = age / life;
        let n = 8 * mark;
        let mut m = epaint::Mesh::default();
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU + 0.5 * out3(q);
            let dir = Vec2::angled(a);
            let far = (150. + 130. * big) * out3(q * 1.6);
            let len = (60. + 40. * big) * (1. - q);
            self.pen.trail_into(&mut m, &[(at + dir * (far - len).max(self.g.r), 0.), (at + dir * far, 1. - q)], 5. + big, if i % 2 == 0 { GOLD } else { Color32::WHITE });
        }
        self.pen.s.paint.add(Shape::mesh(m));
        // One ring for every nought.
        for i in 0..mark {
            let q = (age - 0.11 * i as f32) / life;
            if (0.0..1.).contains(&q) {
                self.pen.ring(at, self.g.r + (220. + 170. * big) * out3(q), (12. + 2. * big) * (1. - q) + 1., GOLD, 1. - q);
            }
        }
        self.pen.glow(at, 420. + 200. * big, GOLD, 0.55 * (1. - q).powi(2));
        self.sparks(at, 40 + 40 * mark as usize, 520. + 160. * big, age, life, GOLD, 17. + mark as f32);
    }
    /// Only numbers that break the game crack the dark open.
    fn rays(&self, at: Pos2, age: f32, f: f32, seed: f32) {
        let life = 0.25 + 0.045 * f;
        if age > life {
            return;
        }
        let q = age / life;
        let mut m = epaint::Mesh::default();
        for i in 0..(f * 1.5) as usize {
            let h = |k: f32| hash(seed + i as f32 * 2.3 + k);
            let a = PI + h(1.) * PI + (h(2.) - 0.5) * 0.25 * q;
            let dir = Vec2::angled(a);
            let len = (200. + f * 60.) * (0.5 + h(3.)) * out3(q * 3.);
            let k = (0.10 + 0.012 * f) * (1. - q).powi(2);
            self.pen.trail_into(&mut m, &[(at + dir * 30., k * 1.5), (at + dir * len * 0.4, k), (at + dir * len, 0.)], (5. + f * 1.4) * (0.4 + h(4.)), if h(5.) > 0.5 { EMBER } else { HOT });
        }
        self.pen.s.paint.add(Shape::mesh(m));
    }
    /// 0 where a landed number covers the line of stats, 1 elsewhere.
    fn clear(&self, x: f32) -> f32 {
        let mut k = 1f32;
        for s in &self.w.slams {
            let age = self.t - s.impact;
            for h in s.hits.iter().filter(|h| h.huge) {
                let until = stay(h.total) + 0.12;
                if age > -0.05 && age < until + 0.15 {
                    let half = span(&short(h.total), h.full) * 0.5 + 22.;
                    if (x - self.feet(&h.unit).x.min(W - half - 18.)).abs() < half + self.g.r {
                        k = k.min(ramp(age, until, 0.15));
                    }
                }
            }
        }
        k
    }
    #[allow(clippy::too_many_arguments)]
    /// The strike that is going on: who throws themselves in, where and when they meet, how hard.
    fn clash(&self) -> Option<Clash> {
        let mut out: Option<Clash> = None;
        for (e, c) in self.w.b.events.iter().zip(&self.w.cues) {
            if e.kind != "strike" || c.skip || self.t < c.at || self.t > c.land + 0.8 {
                continue;
            }
            let (who, whom) = (e.unit.clone().unwrap(), e.more["target"].as_str().unwrap().to_string());
            let hard = force(e.a.unwrap_or(1));
            if let Some(o) = out.as_mut().filter(|o| o.land == c.land) {
                o.who.push(who);
                o.weight = o.weight.max(hard);
            } else {
                let mid = (self.feet(&who).x + self.feet(&whom).x) * 0.5;
                out = Some(Clash { who: vec![who], at: pos2(mid, self.g.unit_y), land: c.land, weight: hard });
            }
        }
        out
    }
    /// Light, a wave and splinters where two units crash into each other.
    fn crash(&self) {
        let Some(hit) = self.clash() else { return };
        let (age, g, at) = (self.t - hit.land, self.g, hit.at);
        if age < 0. {
            // Streaks behind them on the way in.
            let k = ramp(age, -LUNGE * 0.7, LUNGE * 0.7);
            for id in hit.who.iter().filter(|_| k > 0.) {
                let (from, side) = (self.feet(id), self.face(id));
                for i in -2..=2 {
                    let y = i as f32 * g.r * 0.36;
                    let tip = mix(from.x, at.x - side * g.r * 1.7, k * k * k);
                    self.pen.trail(&[(pos2(from.x - side * g.r * 0.9, at.y + y), 0.), (pos2(tip, at.y + y), 0.7 * k)], 3., self.team(id));
                }
            }
            return;
        }
        let big = 1. + 0.07 * hit.weight;
        let k = (1. - age / 0.34).max(0.);
        self.pen.glow(at, g.r * 4.6 * big, EMBER, 0.75 * k * k);
        self.pen.glow(at, g.r * 2.2 * big, Color32::WHITE, (1. - age / 0.2).max(0.));
        let q = c01(age / 0.42);
        self.pen.ring(at, g.r * (0.4 + 2.5 * out3(q)) * big, 13. * (1. - q) + 1., Color32::WHITE, 0.9 * (1. - q));
        self.pen.ring(at, g.r * (0.2 + 1.6 * out3(q)) * big, 7. * (1. - q) + 1., HOT, 0.9 * (1. - q));
        // Long splinters, straight out from where they met, mostly up and down between the two.
        let q = c01(age / 0.26);
        for i in 0..14 {
            let h = |s: f32| hash(hit.land * 3.1 + i as f32 * 2.3 + s);
            let up = if i % 2 == 0 { -1. } else { 1. };
            let dir = Vec2::angled(up * PI * 0.5 + (h(1.) - 0.5) * 1.7);
            let long = g.r * (1.2 + 2.2 * h(2.)) * big;
            let (a, b) = (long * out3(q) * 0.55, long * out3(q));
            self.pen.trail(&[(at + dir * (a + g.r * 0.25), 0.), (at + dir * (b + g.r * 0.25), 1. - q)], 7. * (1. - 0.5 * q), if i % 3 == 0 { EMBER } else { Color32::WHITE });
        }
        self.sparks(at, 26 + (hit.weight * 5.) as usize, 380. + 40. * hit.weight, age, 0.62, EMBER, hit.land);
    }
    fn sparks(&self, at: Pos2, n: usize, speed: f32, age: f32, life: f32, c: Color32, seed: f32) {
        if !(0.0..life).contains(&age) {
            return;
        }
        let mut m = epaint::Mesh::default();
        for i in 0..n {
            let h = |k: f32| hash(seed * 0.37 + i as f32 * 1.7 + k);
            let dir = Vec2::angled(-PI * 0.5 + (h(1.) - 0.5) * TAU * 0.86);
            let v = speed * (0.25 + h(2.) * h(3.) * 2.);
            let pos = |t: f32| at + dir * v * (1. - (-t * 3.6).exp()) / 2.2 + vec2(0., 320. * t * t);
            let k = (1. - age / (life * (0.5 + 0.5 * h(4.)))).max(0.);
            if k > 0. {
                let c = if h(5.) > 0.6 { Color32::WHITE } else { c };
                self.pen.trail_into(&mut m, &[(pos((age - 0.045).max(0.)), 0.), (pos(age), k)], 2.6, c);
            }
        }
        self.pen.s.paint.add(Shape::mesh(m));
    }

    // ---- The player's hand ----

    fn focus_ring(&self, th: &Thing, age: f32, k: f32) {
        let g = self.g;
        let at = self.place(th);
        let snap = 1. + 0.35 * (1. - ramp(age, 0., 0.2)).powi(2);
        match th {
            Thing::Doom(u) => {
                let v = self.w.dooms[u].total.whole(self.t);
                let s = self.w.doom(v, self.t);
                let half = vec2(span(&short(v), s) * 0.5 + 12., s * 0.47) * snap;
                let mut r = Rect::from_center_size(at, half * 2.);
                r.min.y = r.min.y.max(6.);
                self.corners(r, k);
            }
            Thing::Body(_) => self.pen.ring(at, g.r * 1.36 * snap, 4., Color32::WHITE, k),
            Thing::Pill(_) => self.pen.ring(at, g.rest * 0.56 * snap, 4., Color32::WHITE, k),
            _ => self.corners(Rect::from_center_size(at, Vec2::splat(match th {
                Thing::Tile(u, n) => self.size(u, *n) * 1.08,
                Thing::Chip(u, key) => self.chips(u).iter().find(|c| c.key == *key).map_or(40., |c| c.wide + 10.),
                _ => g.cell,
            } * snap)), k),
        }
    }
    fn corners(&self, r: Rect, k: f32) {
        let l = 14.;
        for (p, sx, sy) in [(r.left_top(), 1., 1.), (r.right_top(), -1., 1.), (r.left_bottom(), 1., -1.), (r.right_bottom(), -1., -1.)] {
            self.pen.line(p, p + vec2(l * sx, 0.), 3., Color32::WHITE, k);
            self.pen.line(p, p + vec2(0., l * sy), 3., Color32::WHITE, k);
        }
    }
    /// A light runs along the way a number came.
    fn path(&self, a: Pos2, b: Pos2, lift: f32, age: f32, c: Color32, k: f32) {
        let m = mixp(a, b, 0.5) - vec2(0., lift);
        self.pen.curve(a, m, b, 4., c, 0.5 * k, None);
        let u = (age * 0.9).rem_euclid(1.);
        self.pen.volley(a, m, b, u, 1, c, 0.8 * k);
    }

    fn last_act(&self, id: &str) -> Option<&Act> {
        self.w.acts.iter().rev().find(|a| a.unit == id && a.start < self.t)
    }
    /// A trigger as every card shows it: icon, name, one short line.
    fn trigger_row(&self, id: &str, key: &str) -> Row {
        let line = content::line(true, key, "", "");
        Row { icon: Some((true, key.into(), content::trigger_ink(key, self.team(id)))), name: Some(content::name(true, key)), bits: vec![(line.concat(), Color32::WHITE)], end: number_ink(key), rule: false, ink: None }
    }
    /// An ability the same way, with whom it touches and its number.
    fn ability_row(&self, id: &str, node: usize, fired: Option<usize>) -> Row {
        use reading::Team;
        let unit = self.w.b.unit(id);
        let n = &unit.nodes[node];
        let c = bright(ability_rgb(&n.ability));
        let version = content::rules().rules_version;
        let event = fired.map(|i| &self.w.b.events[i]);
        let trigger = unit.trigger.as_deref().unwrap_or("");
        if version >= 2 && event.is_none() && reading::missing_source(trigger, &unit.nodes, n, |x| (x.whom.as_str(), x.parent as usize)) {
            return Row {
                icon: Some((false, n.ability.clone(), c)), name: Some(content::name(false, &n.ability)),
                bits: vec![(content::ui("missing source").into(), ICE)],
                end: Some((content::ui("stopped").into(), ICE)), ..Default::default()
            };
        }
        let mut to = reading::recipient(trigger, &n.whom, n.side == "foe");
        if unit.nodes.get(n.parent as usize).is_some_and(|p| p.whom == n.whom) {
            to = to.inherited();
        }
        // The first logged recipient is the anchor even after a Split or Ricochet.
        let actual = event.filter(|_| version >= 2).and_then(|e| e.more["targets"][0]["unit"].as_str());
        if let Some(target) = actual {
            to.team = if id == target { Team::Me } else if self.face(target) == self.face(id) { Team::Ally } else { Team::Foe };
        }
        let how = if to.team == Team::Either { "either" } else { content::how(to.team == Team::Foe, &n.every) };
        let [a, mut whom, b] = content::line(false, &n.ability, if version >= 2 { to.whom } else { &n.whom }, how);
        let side = if n.side.is_empty() { Color32::WHITE } else { to.team.ink(self.face(id) < 0.) };
        if version >= 2 && !whom.is_empty() {
            let label = to.team.badge(&n.ability).0;
            whom = match actual {
                Some(target) => format!("{} ({label})", content::called(&self.w.b.unit(target).look)),
                None => format!("{whom} ({label})"),
            };
        }
        let end = match event {
            Some(e) if e.a == Some(0) => content::ui("stopped").into(),
            Some(e) => reading::Step::read(e, version).equation(e.c.unwrap_or(1)),
            None => format!("+{}", n.level),
        };
        let mut bits: Vec<_> = vec![(a, Color32::WHITE), (whom, side), (b, Color32::WHITE)].into_iter().filter(|b| !b.0.is_empty()).collect();
        if event.is_some_and(|e| e.a == Some(0)) {
            bits = vec![(content::ui("fizzled").into(), ICE)];
        }
        if !n.every.is_empty() {
            bits.push((content::every(&n.ability).into(), bright(ability_rgb(&n.every))));
        }
        Row { icon: Some((false, n.ability.clone(), c)), name: Some(content::name(false, &n.ability)), bits, end: Some((end, c)), rule: false, ink: None }
    }
    /// The room a hanging number takes, its layers included.
    fn number(&self, id: &str) -> Option<Rect> {
        let v = self.w.dooms.get(id).map_or(0, |d| d.total.whole(self.t));
        let size = self.w.doom(v, self.t);
        let half = vec2((span(&short(v), size) * 0.5).max(20.) + 12., size * 0.5);
        (v > 0).then(|| Rect::from_center_size(self.doom_at(id) + vec2(0., size * 0.07), half * 2. + vec2(0., size * 0.14)))
    }
    /// Everything on the board that is this thing.
    fn room(&self, th: &Thing) -> Vec<Rect> {
        let g = &self.g;
        let at = |p: Pos2, s: f32| Rect::from_center_size(p, Vec2::splat(s));
        match th {
            Thing::Doom(u) => self.number(u).into_iter().collect(),
            Thing::Tile(u, n) => vec![at(self.tile(u, *n), self.size(u, *n) + 6.)],
            Thing::Pill(u) => vec![at(self.tile(u, -1), self.size(u, -1) + 6.)],
            Thing::Body(u) => vec![Rect::from_x_y_ranges(self.feet(u).x - g.r * 1.1..=self.feet(u).x + g.r * 1.1, g.unit_y - g.r * 1.15..=g.unit_y + g.r * 1.1 + g.stat * 1.1)],
            Thing::Chip(u, "expose") => vec![at(self.eye(u), 42.)],
            Thing::Chip(u, key) => self.chips(u).iter().filter(|c| c.key == *key).map(|c| Rect::from_min_size(c.at - Vec2::splat(c.size * 0.6), vec2(c.wide + 8., c.size * 1.2))).collect(),
            Thing::Budget => vec![],
        }
    }
    /// `hot` is everything the card talks about. It covers none of it, nor any hanging number.
    fn card(&self, card: &Card, hot: &[Thing], age: f32, k: f32, seat: &mut Seat) {
        self.pen.settled(false);
        let evs = &self.w.b.events;
        let plain = |s: String| vec![(s, Color32::WHITE)];
        let mut cols: Vec<Vec<Row>> = vec![vec![]];
        // Bottom centre of the card.
        let spot;
        // Whom the card is about.
        let whose: String;
        match card {
            Card::Ability(e) => {
                let id = evs[*e].unit.as_deref().unwrap();
                let n = evs[*e].more["node"].as_i64().unwrap() as usize;
                cols[0].push(self.ability_row(id, n, Some(*e)));
                if let Some(extra) = reading::Step::read(&evs[*e], content::rules().rules_version).extra {
                    let label = match evs[*e].more.get("sacrifice").and_then(|v| v.as_str()) {
                        Some(v) => content::ui("sacrificed").replace("{}", &content::called(&self.w.b.unit(v).look)),
                        None if evs[*e].more["ability"] == "break" => content::ui("took shield").into(),
                        None => content::ui("took hp").into(),
                    };
                    cols[0].push(Row { bits: plain(label), end: Some((format!("+{}", exact(extra)), self.rgb(*e))), rule: true, ..Default::default() });
                }
                spot = self.crown(id) - vec2(0., 1.);
                whose = id.into();
            }
            Card::Plain(id, n) => {
                cols[0].push(self.ability_row(id, *n, None));
                spot = self.crown(id) - vec2(0., 1.);
                whose = id.into();
            }
            Card::When(id) => {
                let key = self.w.b.unit(id).trigger.as_deref().unwrap();
                cols[0].push(self.trigger_row(id, key));
                spot = self.crown(id) - vec2(0., 1.);
                whose = id.into();
            }
            Card::Woken(q) => {
                let e = &evs[*q];
                let id = e.unit.as_deref().unwrap();
                let key = e.more["trigger"].as_str().unwrap();
                let row = self.trigger_row(id, key);
                let end = match e.a {
                    Some(a) if content::rules().rules_version >= 2 => Some((format!("→ {}", exact(a)), row.end.as_ref().map_or(ICE, |v| v.1))),
                    Some(a) if a >= 10_000 => Some((exact(a), Color32::WHITE)),
                    _ => None,
                };
                cols[0].push(Row { end: end.or(row.end.clone()), ..row });
                spot = self.crown(id) - vec2(0., 1.);
                whose = id.into();
                self.trace(*q, id, age, k);
            }
            Card::Chip(u, key) => {
                let l = &self.w.lives[u];
                let v = match *key {
                    "shield" => &l.sh,
                    "plague" => &l.plague,
                    "bomb" => &l.bomb,
                    "thorns" => &l.thorns,
                    "siphon" => &l.siphon,
                    _ => &l.expose,
                }.whole(self.t);
                let col = bright(ability_rgb(key));
                cols[0].push(Row { icon: Some((false, key.to_string(), col)), name: Some(content::name(false, key)), bits: vec![(content::on(key).into(), Color32::WHITE)], end: Some((exact(v), col)), rule: false, ink: None });
                let at = self.place(&Thing::Chip(u.clone(), key));
                spot = if *key == "expose" { at - vec2(0., 18.) } else { pos2(self.w.x(u, self.t), self.g.unit_y - self.g.r * 1.1 - 10.) };
                whose = u.clone();
                for (i, src) in self.givers(u, key).iter().take(4).enumerate() {
                    self.path(self.crown(src), at - vec2(0., 14.), 60., age + i as f32 * 0.3, col, k * 0.8);
                }
            }
            Card::Doom(u) => {
                let adds = self.hanging(u);
                let total = self.w.dooms[u].total.whole(self.t);
                for add in &adds {
                    let a = if add.twice { add.a / 2 } else { add.a };
                    // One plain hit is its name and its number.
                    let mut bits = if add.c > 1 || add.twice { plain(format!("{}{}", exact(a), if add.c > 1 { format!(" ×{}", exact(add.c)) } else { String::new() })) } else { vec![] };
                    if add.twice {
                        bits.push((" ×2".into(), EYE));
                    }
                    let end = if bits.is_empty() { exact(add.n) } else { format!("= {}", exact(add.n)) };
                    cols[0].push(Row { icon: Some((add.key == "strike", add.key.clone(), layer(&add.key))), name: Some(content::name(false, &add.key)), bits, end: Some((end, EMBER)), rule: false, ink: None });
                }
                let soak = self.w.lives[u].sh.whole(self.t).min(total);
                let lost = total - soak;
                // A long history stands in two columns.
                if cols[0].len() > 9 {
                    let half = cols[0].len().div_ceil(2);
                    let rest = cols[0].split_off(half);
                    cols.push(rest);
                }
                let mut sum = vec![Row { icon: None, name: None, bits: vec![], end: Some((exact(total), HOT)), rule: false, ink: None }];
                if soak > 0 {
                    sum.push(Row { icon: Some((false, "shield".into(), PINK)), name: None, bits: vec![], end: Some((format!("-{}", exact(soak)), PINK)), rule: false, ink: None });
                }
                sum.push(Row { icon: None, name: None, bits: vec![(content::ui("hp").into(), LIFE)], end: Some((format!("-{}", exact(lost)), LIFE)), rule: true, ink: None });
                cols.push(sum);
                let half = span(&short(total), self.w.doom(total, self.t)) * 0.5;
                spot = self.doom_at(u) - vec2(half + 40., 0.);
                whose = u.clone();
                let mut seen: Vec<&str> = vec![];
                for add in &adds {
                    let src = add.src.as_deref().unwrap_or("");
                    if !src.is_empty() && !seen.contains(&src) {
                        seen.push(src);
                        self.path(self.crown(src), self.under(u) - vec2(0., 6.), -30., age + seen.len() as f32 * 0.3, HOT, k * 0.8);
                    }
                }
            }
            Card::Unit(u) => {
                let unit = self.w.b.unit(u);
                let l = &self.w.lives[u];
                let (p, hp, max) = (l.p.whole(self.t), l.hp.whole(self.t), l.max.whole(self.t));
                if unit.look.starts_with("Ally ") || unit.look.starts_with("Enemy ") {
                    cols[0].push(Row {name: Some(unit.look.clone()),ink:Some(self.team(u)), ..Default::default()});
                }
                if let Some(trig) = &unit.trigger {
                    cols[0].push(self.trigger_row(u, trig));
                    let mut order: Vec<usize> = (0..unit.nodes.len()).collect();
                    order.sort_by_key(|&n| self.w.rank(u, n as i32));
                    for n in order {
                        cols[0].push(self.ability_row(u, n, self.fired(u, n as i32)));
                    }
                }
                // Its stats, when nothing else is there to tell or the board had to cut them.
                let cut = p.max(hp) >= 10_000;
                if unit.trigger.is_none() || cut {
                    let rule = unit.trigger.is_some();
                    cols[0].push(Row { icon: None, name: None, bits: vec![(content::ui("power").into(), GOLD)], end: Some((exact(p), GOLD)), rule, ink: None });
                    cols[0].push(Row { icon: None, name: None, bits: vec![(content::ui("hp").into(), LIFE)], end: Some((if hp == max { exact(hp) } else { format!("{}/{}", exact(hp), exact(max)) }, LIFE)), rule: false, ink: None });
                }
                spot = self.crown(u) + vec2(46., -8.);
                whose = u.clone();
            }
        }
        // What it must not cover: what it talks about, then every hanging number, then the pause.
        let own: Vec<Rect> = match card {
            Card::Doom(_) => self.room(&Thing::Doom(whose.clone())),
            Card::Chip(_, "expose") => self.room(&hot[0]),
            _ => (-1..self.w.b.unit(&whose).nodes.len() as i32).flat_map(|n| self.room(&Thing::Tile(whose.clone(), n))).chain(self.room(&Thing::Body(whose.clone()))).collect(),
        };
        let own_box = own.iter().fold(Rect::NOTHING, |a, r| a.union(*r));
        let told: Vec<Rect> = own.iter().copied().chain(hot.iter().flat_map(|th| self.room(th))).collect();
        let numbers: Vec<Rect> = self.w.lives.keys().filter_map(|u| self.number(u)).collect();
        let sky = numbers.iter().map(|r| r.bottom()).fold(0., f32::max) + 10.;
        let dial = Rect::from_center_size(self.budget_at(), Vec2::splat(self.dial() * 2.));
        let hides = |r: Rect, list: &[Rect]| list.iter().map(|o| { let x = r.intersect(*o); x.width().max(0.) * x.height().max(0.) }).sum::<f32>();
        let sum = matches!(card, Card::Doom(_));
        let styles: Vec<Style> = match card {
Card::Doom(_) => [(22., 36.), (20., 32.), (18., 29.), (18., 25.)].map(|(size, step)| Style { name: size, line: size, icon: size * 1.35, step, two: false, even: false, mid: false }).to_vec(),
            Card::Unit(_) => STYLES.to_vec(),
            _ => STYLES[..1].to_vec(),
        };
        let mut best: Option<(f32, usize, usize, Rect, Vec<f32>)> = None;
        for (si, st) in styles.iter().enumerate() {
            if (*seat).is_some_and(|s| s.0 != si && s.0 < styles.len()) {
                continue;
            }
            let (wide, tall) = card::measure(&self.pen, &cols, st);
            let total: f32 = wide.iter().sum();
            let home = if sum { pos2(spot.x - total, 22.) } else { pos2(spot.x - total * 0.5, spot.y - tall) };
            let xs = [home.x, own_box.left() - total - 10., own_box.right() + 10., own_box.center().x - total * 0.5];
            let ys = [home.y, own_box.top() - tall - 10., own_box.top(), own_box.center().y - tall * 0.5, sky, own_box.bottom() + 10., 680. - tall];
            for (n, (y, x)) in ys.iter().flat_map(|y| xs.iter().map(move |x| (*y, *x))).enumerate() {
                let min = pos2(x.clamp(14., (W - total - 14.).max(14.)), y.clamp(14., (680. - tall).max(14.)));
                let r = Rect::from_min_size(min, vec2(total, tall));
                let hidden = hides(r, &told) * 10. + hides(r, &numbers) * 3. + hides(r, &[dial]);
                let far = (min - home).length();
                // It stays where it is as long as it hides nothing there.
                let stays = (*seat) == Some((si, n)) && hidden < 1.;
                let cost = if stays { -1. } else { hidden * 100. + far };
                if best.as_ref().is_none_or(|b| cost < b.0) {
                    best = Some((cost, si, n, r, wide.clone()));
                }
            }
            if best.as_ref().is_some_and(|b| b.0 < 2000. && b.1 == si) {
                break;
            }
        }
        let (_, si, n, r, wide) = best.unwrap();
        *seat = Some((si, n));
        let st = styles[si];
        let r = r.translate(vec2(0., 10. * (1. - out3(age / 0.2))));
        // A person waits for no list: a long one is there as fast as a short one.
        let beat = 0.07f32.min(0.2 / cols.iter().map(Vec::len).sum::<usize>() as f32);
        card::paint(&self.pen, r, &cols, &wide, &st, age, beat, HOT, k);
    }
    /// What hangs over a unit now, hit by hit.
    fn hanging(&self, id: &str) -> Vec<&Add> {
        let from = self.w.slams.iter().rev().find(|s| s.impact <= self.t).map_or(-1., |s| s.impact);
        self.w.dooms.get(id).map_or(vec![], |d| {
            let from = d.lost.iter().map(|l| l.0).filter(|l| *l <= self.t).fold(from, f32::max);
            d.adds.iter().filter(|a| a.t > from && a.t <= self.t).collect()
        })
    }
    /// Who put a shield, plague, bomb or expose on a unit, latest first.
    fn givers(&self, id: &str, key: &str) -> Vec<String> {
        let evs = &self.w.b.events;
        let mut out: Vec<String> = vec![];
        let past = evs.iter().enumerate().rev().filter(|(i, e)| e.kind == "node" && !self.w.cues[*i].skip && self.w.cues[*i].arrive <= self.t);
        for (i, e) in past {
            if e.more["ability"] == "cleanse" { continue; }
            if e.more["targets"].as_array().unwrap().iter().any(|g| g["unit"] == id && (g.get(key).is_some() ||
                (key == "siphon" && e.more["ability"] == "siphon" && g["rob"].as_i64().is_some_and(|v| v > 0)))) {
                let who = e.unit.clone().unwrap();
                if !out.contains(&who) {
                    out.push(who);
                }
                // Anything older was already used up.
                let had = evs[i - 1].after.get(id).map_or(0, |s| match key { "shield" => s.sh, "plague" => s.plague, "bomb" => s.bomb, "thorns" => s.thorns, "siphon" => s.siphoned, _ => s.expose });
                if had == 0 {
                    break;
                }
            }
        }
        out
    }
    /// Who woke this one, and who woke them: two steps back along the numbers.
    fn trace(&self, wake: usize, id: &str, age: f32, k: f32) {
        let g = self.g;
        let evs = &self.w.b.events;
        let cause = evs[wake].cause.unwrap();
        let near = self.tile(id, -1) - vec2(0., g.rest * 0.5);
        match evs[cause].kind.as_str() {
            "node" => {}
            "slam" if evs[wake].more["trigger"] == "taken" => return self.blows(cause, id, age, 0.1, k),
            "slam" | "death" => {
                // An ally's hit on that foe, or the one that died.
                let src = source(&self.w.b, wake);
                let at = self.feet(&src);
                self.pen.ring(at, g.r * 1.1, 4., HOT, 0.7 * k * ramp(age, 0.08, 0.14));
                return self.path(at - vec2(0., g.r), near, 90., age, if evs[cause].kind == "death" { ICE } else { HOT }, k * ramp(age, 0.1, 0.15));
            }
            "strike" => {
                let to = self.feet(evs[cause].more["target"].as_str().unwrap());
                return self.path(self.feet(id) - vec2(0., g.r), to - vec2(0., g.r), 60., age, HOT, k * ramp(age, 0.1, 0.15));
            }
            _ => return,
        }
        let who = evs[cause].unit.clone().unwrap();
        let Some(act) = self.w.acts.iter().rev().find(|a| a.nodes.contains(&cause)) else { return };
        let node = evs[cause].more["node"].as_i64().unwrap() as i32;
        let small = self.cell(&who) * 0.6;
        let show = |n: i32, ev: usize, k: f32| {
            let s = text(evs[ev].a.unwrap(), evs[ev].c.unwrap_or(1));
            let c = if n < 0 { self.team(&who) } else { self.rgb(ev) };
            self.pen.num(&s, self.digits(&who, n, &s, small), Side::Left, small, Color32::WHITE, tint(c, Color32::WHITE, 0.4), k, c, 1.);
        };
        // Step one: the ability that touched it. While that unit still acts, its ladder says so itself.
        let busy = self.moving(act);
        if !busy {
            show(node, cause, k * ramp(age, 0.08, 0.14));
        }
        let gift = self.rgb(cause);
        self.path(self.tile(&who, node) - vec2(0., g.rest * 0.46), near, 90., age, gift, k * ramp(age, 0.1, 0.15));
        // Step two: the hits that woke that one.
        if !busy {
            show(-1, act.trig, k * ramp(age, 0.42, 0.14));
        }
        if let Some(woke) = evs[act.trig].cause.filter(|&c| evs[c].kind == "slam") {
            self.blows(woke, &who, age, 0.55, k);
        }
    }
    /// The hits one unit took in a slam, told under the row where no numbers live.
    fn blows(&self, slam: usize, who: &str, age: f32, from: f32, k: f32) {
        let g = self.g;
        let Some(hit) = self.w.b.events[slam].more["hits"].as_array().and_then(|h| h.iter().find(|h| h["unit"] == who)) else { return };
        let base = g.unit_y + g.r * 1.1 + g.stat * 1.5;
        let to = pos2(self.w.x(who, self.t) - g.r * 0.75, base);
        for (i, p) in hit["parts"].as_array().unwrap().iter().filter(|p| p["src"].is_string()).take(4).enumerate() {
            let src = p["src"].as_str().unwrap();
            let k = k * ramp(age, from + 0.1 * i as f32, 0.15);
            let from = pos2(self.w.x(src, self.t), base);
            let s = text(p["a"].as_i64().unwrap(), p["c"].as_i64().unwrap_or(1));
            let w = self.pen.width(&s, 28.);
            self.pen.num(&s, from, Side::Mid, 28., Color32::WHITE, EMBER, k, HOT, 0.8);
            self.path(from + vec2(w * 0.5 + 10., 6.), to + vec2(-8., 0.), -12. - 30. * i as f32, age, HOT, k);
        }
    }
}
/// Shield, plague or bomb under a unit.
struct Chip<'a> {
    key: &'static str,
    track: &'a Track,
    text: String,
    at: Pos2,
    size: f32,
    wide: f32,
}
/// Where a card sits: how its rows are set, and which free place it took.
type Seat = Option<(usize, usize)>;
const STYLES: [Style; 4] = [
    Style { name: 23., line: 19., icon: 38., step: 57., two: true, even: false, mid: false },
    Style { name: 20., line: 20., icon: 28., step: 33., two: false, even: true, mid: false },
    Style { name: 18., line: 18., icon: 26., step: 32., two: false, even: true, mid: false },
    Style { name: 18., line: 18., icon: 26., step: 32., two: false, even: false, mid: false },
];
/// Colour of one hit inside a hanging number.
fn layer(key: &str) -> Color32 {
    match key {
        "strike" => EMBER,
        "fatigue" => ASH,
        // Same family, told apart at a glance.
        "ricochet" if content::rules().rules_version == 1 => Color32::from_rgb(120, 214, 255),
        "split" if content::rules().rules_version == 1 => Color32::from_rgb(120, 150, 255),
        k => bright(ability_rgb(k)),
    }
}
/// Seconds between beats of the current in a waiting shape, long enough for one pass.
fn node_beat(n: usize) -> f32 {
    1. + 0.5 * n as f32
}

/// Slow light and far rings. `foe` is how much the enemy's side glows.
pub fn backdrop(pen: &Pen, g: &Geo, t: f32, k: f32, foe: f32, rings: f32) {
    pen.glow(pos2(120. + 40. * (t * 0.13).sin(), 300.), 760., Color32::from_rgb(20, 92, 120), 0.12 * k);
    pen.glow(pos2(W - 120. + 40. * (t * 0.11).cos(), 300.), 760., Color32::from_rgb(92, 34, 118), 0.12 * k * foe);
    let c = pos2(W * 0.5, g.unit_y - 190.);
    for (i, r) in [230., 330., 452., 600.].into_iter().enumerate() {
        let a = t * [0.012, -0.009, 0.007, -0.005][i] + i as f32 * 0.31;
        for q in 0..3 {
            let from = a + q as f32 / 3.;
            pen.arc(c, r, 1.8, from, from + 0.2 + 0.02 * i as f32, Color32::from_rgb(110, 130, 210), 0.07 * k * rings);
        }
    }
}
/// Room around the 1280 by 720 board on other screen shapes.
fn beyond(pen: &Pen) -> Vec2 {
    ((pen.s.size - vec2(W, 720.)) * 0.5).max(Vec2::ZERO)
}
/// The floor, running off to a far point. `dent` pushes it down.
pub fn floor(pen: &Pen, g: &Geo, k: f32, dent: &dyn Fn(f32) -> f32) {
    let y = g.unit_y + g.r * 1.1;
    let more = beyond(pen).x;
    let ink = Color32::from_rgb(92, 112, 190);
    let skin: Vec<_> = (-4..=132).map(|i| {
        let x = i as f32 * 10.;
        let lit = mix(0.05, 0.3, ramp(x, -40., W * 0.3 + 40.).min(ramp(-x, -W - 40., W * 0.3 + 40.)));
        (pos2(x, y + dent(x)), lit * k)
    }).collect();
    if more > 0. {
        for (a, b) in [(-40. - more, -40.), (W + 40., W + 40. + more)] {
            pen.line(pos2(a, y), pos2(b, y), 2.2, ink, 0.05 * k);
        }
    }
    pen.trail(&skin, 2.2, ink);
    pen.trail(&skin.iter().map(|p| (p.0, (p.1 - 0.05 * k) * 0.6)).collect::<Vec<_>>(), 34., ink);
    for i in -14..=14 {
        let x = i as f32;
        let a = pos2(W * 0.5 + x * 62., y + dent(W * 0.5 + x * 62.));
        let b = pos2(W * 0.5 + x * 128., 770.);
        pen.trail(&[(a, 0.09 * k), (b, 0.01 * k)], 1.4, ink);
    }
    for d in [0.16, 0.42, 0.8] {
        pen.line(pos2(-40. - more, y + (770. - y) * d), pos2(W + 40. + more, y + (770. - y) * d), 1.4, ink, 0.05 * k);
    }
}
/// A wave through the dots: centre, radius, strength, width, and whether it pulls in.
pub type Ripple = (Pos2, f32, f32, f32, bool);
/// The field of dust. `warp` moves a dot and lights it.
pub fn dots(pen: &Pen, g: &Geo, t: f32, dim: f32, waves: &[Ripple], warp: &dyn Fn(Pos2) -> (Vec2, f32)) {
    let mut m = epaint::Mesh::default();
    let step = 27.;
    let y0 = 13.;
    let more = beyond(pen) / step;
    let (sx, sy) = (more.x.ceil() as i32, more.y.ceil() as i32);
    for iy in -sy..27 + 2 * sy {
        for ix in -sx..48 + sx {
            let p = pos2(ix as f32 * step + 5., iy as f32 * step + y0);
            if p.y > g.unit_y + g.r {
                continue;
            }
            let (mut off, glow) = warp(p);
            let mut k = 0.3 + 0.13 * (0.5 + 0.5 * (p.x * 0.011 + t * 0.7).sin() * (p.y * 0.014 - t * 0.5).cos());
            for &(c, r, amp, wide, pull) in waves {
                let d = p - c;
                let l = d.length().max(1.);
                if pull {
                    let g = (-(l / wide).powi(2)).exp();
                    off -= d / l * (amp * 2. * g).min(l * 0.6);
                    k += 0.02 * amp * g;
                } else {
                    let g = (-((l - r) / wide).powi(2)).exp();
                    off += d / l * amp * 1.6 * g;
                    k += 0.05 * amp * g;
                }
            }
            let k = (k + glow).min(0.95) * dim;
            let q = pen.cam.at(p + off);
            let s = 1. + k * 1.3;
            let c = light(Color32::from_rgb(120, 136, 190), k);
            let b = m.vertices.len() as u32;
            for (dx, dy) in [(-s, 0.), (0., -s), (s, 0.), (0., s)] {
                m.colored_vertex(q + vec2(dx, dy), c);
            }
            m.add_triangle(b, b + 1, b + 2);
            m.add_triangle(b, b + 2, b + 3);
        }
    }
    pen.s.paint.add(Shape::mesh(m));
}
/// Woken by what the other side does: such a trigger stands on its corner, in every place it shows.
pub fn of_theirs(trigger: &str) -> bool {
    matches!(trigger, "eshield" | "ehp" | "edebuff" | "esummon" | "edeath" | "ehurt")
}
/// One step of a unit. `level` is what an ability adds to the number that passes, and how clearly it is written.
#[allow(clippy::too_many_arguments)]
pub fn plate(pen: &Pen, at: Pos2, size: f32, trigger: bool, key: &str, level: Option<(i64, f32)>, team: Color32, fired: f32, k: f32) {
    let c = if trigger { content::trigger_ink(key, team) } else { bright(ability_rgb(key)) };
    let r = Rect::from_center_size(at, Vec2::splat(size));
    let real = Rect::from_min_max(pen.cam.at(r.min), pen.cam.at(r.max));
    if k > 0.45 {
        pen.solid.borrow_mut().push(real);
    }
    if k > 0.3 {
        pen.icons.borrow_mut().push(Seen { at: real, what: key.into(), rest: pen.rest.get(), of: pen.of.get() });
    }
    let edge = (size * 0.034).max(1.4);
    let theirs = trigger && of_theirs(key);
    if theirs {
        pen.gem(at, size, fade(tint(INK, c, fired), k), fade(c, k * (0.5 + 0.5 * fired)), edge);
    } else {
        pen.plate(r, if trigger { size * 0.5 } else { size * 0.24 } * pen.cam.zoom, fade(tint(INK, c, fired), k), fade(c, k * (0.5 + 0.5 * fired)), edge);
    }
    if fired > 0. {
        pen.glow(at, size * 1.4, c, 0.3 * fired * k);
    }
    let ink = tint(tint(c, Color32::WHITE, 0.25), Color32::from_rgb(4, 5, 12), fired);
    pen.icon(trigger, key, at - vec2(0., size * 0.06 * level.filter(|l| l.0 > 1).map_or(0., |l| l.1)), size * if theirs { 0.62 } else { 0.7 }, fade(ink, k));
    // An ability wears what it adds, a trigger what it does to its number.
    let times = if trigger && size >= 24. { content::times(key).map(|(s, more)| (s, if more { MORE } else { LESS }, 1.)) } else { None };
    if let Some((s, c, clear)) = level.filter(|l| l.1 > 0.01 && l.0 > 1).map(|(l, clear)| (format!("+{l}"), c, clear)).or(times) {
        let k = k * clear;
        let h = (size * 0.31).max((size * 0.4).min(15.));
        let w = pen.width(&s, h) + 5.;
        let p = r.right_bottom() - vec2(w * 0.5 - 4., h.min(size * 0.42) * 0.36);
        pen.plate(Rect::from_center_size(p, vec2(w, h.min(size * 0.5) * 0.98)), 4., fade(INK, k), fade(c, 0.55 * k), 1.);
        pen.num(&s, p, Side::Mid, h, tint(c, Color32::WHITE, 0.55), tint(c, Color32::WHITE, 0.55), k, c, 0.);
    }
}

/// What a trigger does to its number: it takes away, or it adds.
pub const LESS: Color32 = Color32::from_rgb(255, 122, 110);
pub const MORE: Color32 = Color32::from_rgb(120, 230, 140);
/// Where a trigger's number comes from and what becomes of it, for the end of its line.
pub fn number_ink(trigger: &str) -> Option<(String, Color32)> {
    if content::rules().rules_version >= 2 {
        let (s, ink) = match trigger {
            "start" => ("0".to_string(), ICE),
            "adeath" | "edeath" => (content::ui("max hp").into(), LIFE),
            "ahp" | "ehp" | "asummon" | "esummon" => (content::ui("from hp").into(), LIFE),
            "ashield" | "eshield" => (content::ui("from shield").into(), PINK),
            "strike" | "apower" => (content::ui("from power").into(), GOLD),
            _ => (content::number(trigger)?.0, EMBER),
        };
        return Some((format!("→ {s}"), ink));
    }
    let (s, more) = content::number(trigger)?;
    Some((s, if content::times(trigger).is_none() { ICE } else if more { MORE } else { LESS }))
}
/// Every portrait moves at its own moment.
pub fn phase(id: &str) -> f32 {
    3. * hash(id.len() as f32 + id.as_bytes()[1] as f32)
}
/// The player's pointer.
pub fn cursor(pen: &Pen, p: Pos2, z: f32) {
        let q = |x: f32, y: f32| p + vec2(x, y) * 1.35 * z;
        let pts = [q(0., 0.), q(0., 17.), q(4., 13.4), q(6.8, 19.6), q(9.6, 18.4), q(6.8, 12.4), q(12., 12.)];
        let mut m = epaint::Mesh::default();
        for v in pts {
            m.colored_vertex(v, Color32::WHITE);
        }
        for t in [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]] {
            m.add_triangle(t[0], t[1], t[2]);
        }
        pen.glow(p + vec2(6., 10.), 36., ICE, 0.35);
        pen.s.paint.add(Shape::closed_line(pts.to_vec(), Stroke::new(4., Color32::BLACK)));
        pen.s.paint.add(Shape::mesh(m));
    }

