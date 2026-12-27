//! The number is the hero. It climbs a unit's abilities, hangs over whoever it will hurt,
//! falls in the slam, and flies on to whoever that wakes.
#![allow(dead_code)]
use super::kit::*;
use super::pen::*;
use super::score::*;
use bevy_egui::egui::*;
use std::f32::consts::{PI, TAU};

const HOT: Color32 = Color32::from_rgb(255, 74, 38);
const EMBER: Color32 = Color32::from_rgb(255, 142, 84);
const GOLD: Color32 = Color32::from_rgb(255, 200, 70);
const LIFE: Color32 = Color32::from_rgb(255, 92, 96);
const INK: Color32 = Color32::from_rgb(9, 11, 22);
const PINK: Color32 = Color32::from_rgb(255, 120, 170);
const EYE: Color32 = Color32::from_rgb(255, 214, 0);
const ICE: Color32 = Color32::from_rgb(196, 214, 255);
/// Whose side it is. Red is only ever damage and HP.
const LEFT: Color32 = Color32::from_rgb(66, 226, 236);
const RIGHT: Color32 = Color32::from_rgb(206, 128, 255);
const CUT: f32 = 0.3;
/// Seconds a number falls.
const FALL: f32 = 0.14;

pub struct Film {
    battles: Vec<Battle>,
    shows: Vec<Show>,
    starts: Vec<f32>,
    total: f32,
}
impl Film {
    pub fn new(battles: Vec<Battle>) -> Self {
        let mut shows: Vec<_> = battles.iter().cloned().enumerate().map(|(i, b)| Show::new(i, b)).collect();
        script(&mut shows);
        let mut total = 0.;
        let starts = shows
            .iter()
            .map(|s| {
                let at = total;
                total += s.length();
                at
            })
            .collect();
        Self { battles, shows, starts, total }
    }
    pub fn battles(&self) -> &[Battle] {
        &self.battles
    }
    /// Film times of what matters, for the hand-in.
    pub fn log(&self) {
        for (i, s) in self.shows.iter().enumerate() {
            let film = |tau: f32| {
                self.starts[i] + tau + s.stops.iter().filter(|p| p.at < tau).map(|p| p.hold + BRAKE).sum::<f32>()
            };
            let slams: Vec<_> = s.slams.iter().map(|x| format!("{}@{:.2}", x.top, film(x.impact))).collect();
            let stops: Vec<_> = s.stops.iter().map(|x| format!("{:.2}+{:.1}", film(x.at - BRAKE * 0.5), x.hold)).collect();
            let turns: Vec<_> = s.b.events.iter().enumerate().filter(|(_, e)| ["turn", "trigger", "end"].contains(&e.kind.as_str())).map(|(k, e)| format!("{}{}@{:.2}", &e.kind[..2], e.unit.clone().unwrap_or_default(), film(s.cues[k].at))).collect();
            bevy::log::info!("LAB battle {} from {:.2} slams {slams:?} stops {stops:?} {turns:?}", i + 1, self.starts[i]);
        }
    }
    pub fn duration(&self) -> f32 {
        self.total
    }
    pub fn draw(&self, s: &mut Stage, t: f32) {
        let i = self.starts.iter().rposition(|&a| t >= a).unwrap_or(0);
        let show = &self.shows[i];
        let f = t - self.starts[i];
        let (tau, stop) = show.clock(f);
        let len = show.length();
        let edge = if i == 2 { 0.8 } else { CUT };
        let veil = (1. - ramp(f, 0., CUT)).max(ramp(f, len - edge, edge));
        let mut look = Look { dim: 0., hot: vec![], hand: None };
        if let Some((k, at)) = stop {
            let st = &show.stops[k];
            look.dim = smooth(ramp(at, 0., 0.3)) * (1. - smooth(ramp(at, st.hold + BRAKE, 0.3)));
            if let Some(b) = st.beats.iter().find(|b| at >= b.from && at < b.to) {
                look.hot = b.hot.clone();
                look.hot.push(b.thing.clone());
            }
        }
        let mut scene = Scene {
            w: show,
            g: show.geo_at(tau),
            t: tau,
            look,
            pen: Pen { cam: camera(show, tau), s, seen: Default::default() },
        };
        scene.pen.warm();
        if let Some((k, at)) = stop {
            scene.look.hand = Some(scene.hand(k, at));
        }
        scene.draw();
        if let Some((k, at)) = stop {
            scene.pen.cam = Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO };
            scene.inspect(k, at);
        }
        scene.pen.check(t);
        if veil > 0. {
            for b in s.bodies_mut() {
                // The backdrop fades with everything else.
                b.alpha *= 1. - veil;
            }
            s.paint.rect_filled(
                Rect::from_min_size(Pos2::ZERO, s.size),
                0.,
                Color32::from_black_alpha((255. * smooth(veil)) as u8),
            );
        }
    }
}

/// One fight at its own time, for films that wrap it.
pub fn draw_fight(show: &Show, s: &mut Stage, tau: f32) {
    let look = Look { dim: 0., hot: vec![], hand: None };
    let mut scene = Scene {
        w: show,
        g: show.geo_at(tau),
        t: tau,
        look,
        pen: Pen { cam: camera(show, tau), s, seen: Default::default() },
    };
    scene.pen.warm();
    scene.draw();
    scene.pen.check(tau);
}

/// Where the player stops to look.
fn script(shows: &mut [Show]) {
    use Thing::*;
    let u = |s: &str| s.to_string();
    // Mid-chain in battle 2: an ability, then a number that waits.
    let c = shows[1].cues[30];
    shows[1].stops.push(Stop {
        at: c.at - 0.05,
        hold: 3.75,
        beats: vec![
            Beat { from: 0.5, to: 1.95, thing: Tile(u("A3"), 0), hot: vec![Tile(u("A3"), -1), Body(u("A3")), Body(u("B2"))], card: Card::Ability(28) },
            Beat { from: 2.25, to: 3.75, thing: Pill(u("B3")), hot: vec![Tile(u("B1"), -1), Tile(u("B1"), 0), Body(u("B1")), Body(u("B3")), Body(u("A1")), Body(u("A2"))], card: Card::Woken(24) },
        ],
    });
    // Battle 3, the breath before the first big slam: a number, then a unit.
    let c = shows[2].cues[48];
    shows[2].stops.push(Stop {
        at: c.at - 0.06,
        hold: 4.6,
        beats: vec![
            Beat { from: 0.5, to: 2.95, thing: Doom(u("B1")), hot: vec![Body(u("A2")), Body(u("A3")), Body(u("B1"))], card: Card::Doom(u("B1")) },
            Beat { from: 3.27, to: 4.6, thing: Body(u("B4")), hot: vec![Tile(u("B4"), -1), Tile(u("B4"), 0), Tile(u("B4"), 1)], card: Card::Unit(u("B4")) },
        ],
    });
}

fn camera(w: &Show, t: f32) -> Cam {
    let mut shift = Vec2::ZERO;
    let mut zoom = 1.;
    let mut about = pos2(W * 0.5, 420.);
    for s in &w.slams {
        let age = t - s.impact;
        let f = force(s.top);
        if (0.0..1.6).contains(&age) {
            let k = f * 1.9 * (-age * 5.).exp();
            shift += vec2((age * 71.).sin() * 0.6, (age * 57.).cos() * 0.8) * k;
            zoom += 0.0014 * f * (-age * 7.).exp();
        }
        // Lean in while the number hangs.
        let lean = smooth(ramp(t, s.hold, s.impact - s.hold)) * (1. - ramp(t, s.impact, 0.25));
        if lean > 0. && s.top > 300 {
            zoom += 0.014 * lean;
            about = pos2(W * 0.5, 330.);
        }
    }
    Cam { shift, zoom, about }
}

struct Look {
    dim: f32,
    hot: Vec<Thing>,
    /// Cursor. Things wake up as it passes.
    hand: Option<Pos2>,
}
struct Scene<'a, 'b, 'c> {
    w: &'a Show,
    /// Sizes right now: survivors take the room the dead leave.
    g: Geo,
    t: f32,
    look: Look,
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
    /// The trigger sits over the portrait. Abilities climb straight up from it, at rest and at work.
    fn pill(&self, id: &str) -> Pos2 {
        pos2(self.w.x(id, self.t), self.g.pill_y)
    }
    fn open(&self, id: &str) -> f32 {
        self.w.acts.iter().filter(|a| a.unit == id).map(|a| self.span(a)).fold(0., f32::max)
    }
    fn span(&self, a: &Act) -> f32 {
        let quick = ((a.done - a.start) * 0.12).clamp(0.08, 0.26);
        smooth(ramp(self.t, a.start, quick)) * (1. - smooth(ramp(self.t, a.done, quick)))
    }
    /// The last small answer happens under the biggest number. It keeps its voice down.
    fn quiet(&self, a: &Act) -> f32 {
        if self.w.n == 2 && a.trig == 87 { 0.4 } else { 1. }
    }
    fn tile(&self, id: &str, node: i32) -> Pos2 {
        self.pill(id) - vec2(0., self.step(id) * (node + 1) as f32)
    }
    /// One rung. The whole column grows while its unit acts.
    fn step(&self, id: &str) -> f32 {
        self.g.cell * (1. + 0.13 * self.open(id))
    }
    /// The top edge of a unit's abilities.
    fn crown(&self, id: &str) -> Pos2 {
        let u = self.w.b.unit(id);
        if u.trigger.is_none() {
            return self.feet(id) - vec2(0., self.g.r * 1.25);
        }
        self.tile(id, u.nodes.len() as i32 - 1) - vec2(0., self.step(id) * 0.56)
    }
    /// Left end and height of a step's number. Under the trigger, beside an ability, facing the foe.
    fn digits(&self, id: &str, node: i32, s: &str, size: f32) -> Pos2 {
        let g = &self.g;
        let p = self.tile(id, node);
        let w = self.pen.width(s, size);
        if node < 0 {
            return p + vec2(-w * 0.5, g.cell * 0.78);
        }
        if self.face(id) > 0. { p + vec2(self.step(id) * 0.56, 0.) } else { p - vec2(self.step(id) * 0.56 + w, 0.) }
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

    /// Quiet depth: two sides, a floor, far rings, and slow light behind whoever acts.
    fn air(&self) {
        let g = self.g;
        let t = self.t;
        let k = 1. - 0.45 * self.look.dim;
        self.pen.glow(pos2(120. + 40. * (t * 0.13).sin(), 300.), 760., Color32::from_rgb(20, 92, 120), 0.12 * k);
        self.pen.glow(pos2(W - 120. + 40. * (t * 0.11).cos(), 300.), 760., Color32::from_rgb(92, 34, 118), 0.12 * k);
        let c = pos2(W * 0.5, g.unit_y - 190.);
        for (i, r) in [230., 330., 452., 600.].into_iter().enumerate() {
            let a = t * [0.012, -0.009, 0.007, -0.005][i] + i as f32 * 0.31;
            for q in 0..3 {
                let from = a + q as f32 / 3.;
                self.pen.arc(c, r, 1.8, from, from + 0.2 + 0.02 * i as f32, Color32::from_rgb(110, 130, 210), 0.07 * k);
            }
        }
        for (id, l) in &self.w.lives {
            if t < l.born {
                continue;
            }
            let gone = if l.dead.is_some() { ramp(t, l.rest, 0.7) } else { 0. };
            let at = self.feet(id);
            let open = self.open(id);
            let k = (0.04 + 0.13 * open) * (1. - gone) * (1. - 0.5 * self.hush()) * k;
            self.pen.glow(at + vec2(18. * (t * 0.4 + at.x).sin(), -90. * open), 230. + 190. * open, tint(color(look_rgb(&self.w.b.unit(id).look)), self.team(id), 0.15), k);
        }
        // Floor, running off to a far point.
        let y = g.unit_y + g.r * 1.1;
        let ink = Color32::from_rgb(92, 112, 190);
        self.pen.trail(&[(pos2(-40., y), 0.05 * k), (pos2(W * 0.3, y), 0.3 * k), (pos2(W * 0.7, y), 0.3 * k), (pos2(W + 40., y), 0.05 * k)], 2.2, ink);
        self.pen.trail(&[(pos2(-40., y), 0.), (pos2(W * 0.3, y), 0.15 * k), (pos2(W * 0.7, y), 0.15 * k), (pos2(W + 40., y), 0.)], 34., ink);
        for i in -14..=14 {
            let x = i as f32;
            let a = pos2(W * 0.5 + x * 62., y);
            let b = pos2(W * 0.5 + x * 128., 770.);
            self.pen.trail(&[(a, 0.09 * k), (b, 0.01 * k)], 1.4, ink);
        }
        for d in [0.16, 0.42, 0.8] {
            self.pen.line(pos2(-40., y + (770. - y) * d), pos2(W + 40., y + (770. - y) * d), 1.4, ink, 0.05 * k);
        }
    }

    fn draw(&mut self) {
        self.air();
        self.field();
        self.bodies();
        self.tethers();
        self.threads(false);
        self.circuits();
        self.budget();
        self.threads(true);
        self.ladders();
        self.flights();
        self.dooms();
        self.impacts();
    }

    /// A field of dust that every impact pushes through.
    fn field(&self) {
        let t = self.t;
        let mut m = epaint::Mesh::default();
        let step = 27.;
        let y0 = 13.;
        let mut waves = vec![];
        for s in &self.w.slams {
            for h in &s.hits {
                let at = self.feet(&h.unit);
                let f = force(h.total);
                let age = t - s.impact;
                if (0.0..1.3).contains(&age) {
                    waves.push((at, 40. + 1150. * out3(age / 1.3), f * 2.4 * (1. - age / 1.3), 40. + f * 5., false));
                } else if age < 0. && t > s.hold {
                    waves.push((at, 0., f * 1.5 * smooth(ramp(t, s.hold, s.impact - s.hold)), 260., true));
                }
            }
        }
        for iy in 0..27 {
            for ix in 0..48 {
                let p = pos2(ix as f32 * step + 5., iy as f32 * step + y0);
                if p.y > self.g.unit_y + self.g.r {
                    continue;
                }
                let mut off = Vec2::ZERO;
                let mut k = 0.3 + 0.13 * (0.5 + 0.5 * (p.x * 0.011 + t * 0.7).sin() * (p.y * 0.014 - t * 0.5).cos());
                for &(c, r, amp, wide, pull) in &waves {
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
                let k = k.min(0.95) * (1. - 0.5 * self.look.dim);
                let q = self.pen.cam.at(p + off);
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
        self.pen.s.paint.add(Shape::mesh(m));
    }

    fn bodies(&mut self) {
        let g = self.g;
        let t = self.t;
        let hush = self.hush();
        let ids: Vec<String> = self.w.lives.keys().cloned().collect();
        for id in ids {
            let l = &self.w.lives[&id];
            let u = self.w.b.unit(&id);
            if t < l.born {
                continue;
            }
            let fell = l.dead.map_or(0., |d| ramp(t, d, 0.12));
            let gone = if fell > 0. { ramp(t, l.rest, 0.55) } else { 0. };
            if gone >= 1. {
                continue;
            }
            let side = if u.side == "A" { 1. } else { -1. };
            let me = Thing::Body(id.clone());
            let lum = self.lum(&me);
            let mut at = self.feet(&id);
            let mut b = Body::new(self.w.n, &id, at, g.r, t + 3. * hash(at.x.floor() * 0. + id.len() as f32 + id.as_bytes()[1] as f32));
            let act = self.open(&id);
            let wait = self.waiting(&id).map_or(0., |w| smooth(ramp(t, w.t1, 0.2)));
            let mut lit = 0.62f32.max(0.85 * wait).max(act);
            // Strike: step in, hit, step back.
            for (i, e) in self.w.b.events.iter().enumerate() {
                let c = self.w.cues[i];
                if e.kind == "strike" && e.unit.as_deref() == Some(&id) && t > c.at - 0.2 && t < c.at + 0.8 {
                    let q = ramp(t, c.at, c.dur * 0.7);
                    let push = if q < 0.3 { -0.25 * smooth(q / 0.3) } else { mix(-0.25, 1., out3((q - 0.3) / 0.12)) * (1. - smooth((q - 0.42) / 0.58)) };
                    at.x += push * g.gap * 0.42 * side;
                    lit = 1.;
                }
            }
            let mut stretch = Vec2::splat(1. + 0.1 * act * (1. - 0.3 * (t * 7.).sin().abs()));
            let mut struck = 0f32;
            for s in &self.w.slams {
                let Some(h) = s.hits.iter().find(|h| h.unit == id) else { continue };
                let age = t - s.impact;
                if t > s.hold && age < 0. {
                    let k = smooth(ramp(t, s.hold, s.impact - s.hold));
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
            if t > l.born && l.born > 0. {
                let k = back(ramp(t, l.born, 0.4));
                stretch *= k;
                b.flash = b.flash.max(1. - ramp(t, l.born, 0.35));
                lit = lit.max(1. - ramp(t, l.born, 0.8));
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
            if bite > 0. {
                let pulse = 0.65 + 0.35 * (t * 9.).sin();
                self.pen.arc(at, rim, 5.5, (hp - bite) / max, hp / max, LIFE, pulse * k.max(0.5 * lum));
            }
            if act > 0. {
                self.pen.ring(at, rim + 6. + 2. * (t * 6.).sin(), 3.4, tint(team, Color32::WHITE, 0.45), 0.8 * act * lum);
            }
            if let Some((_, c)) = self.w.cues.iter().enumerate().find(|(i, _)| self.w.b.events[*i].kind == "bomb" && self.w.b.events[*i].unit.as_deref() == Some(&id)) {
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
            self.stats(&id, k.max(0.62 * lum * (1. - gone)) * (1. - ramp(gone, 0., 0.3)) * ramp(t, l.born, 0.3));
            if let Some(n) = self.turn_in_line(&id) {
                let p = at + vec2(-side, -1.) * g.r * 0.78;
                let k = wait * lum.max(0.5);
                let r = g.stat * 0.46;
                self.pen.plate(Rect::from_center_size(p, Vec2::splat(r * 2.)), r, fade(INK, k), fade(team, k), 1.6);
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
        for (tr, dx, c) in [(&l.p, -1., GOLD), (&l.hp, 1., LIFE)] {
            let (v, age) = tr.now(self.t);
            let hit = (1. - ramp(age, 0., 0.45)).powi(2);
            let s = v.round().to_string();
            // Long numbers shrink to stay in their half.
            let room = (g.r + g.pad * 0.4) * 1.02;
            let size = g.stat.min(room / (0.6 * s.len() as f32)) * (1. + 0.42 * hit);
            let at = pos2(x + dx * (g.r * 0.56).max(room * 0.52), y);
            self.pen.num(&s, at, Side::Mid, size, tint(c, Color32::WHITE, hit), c, k.max(hit * self.lum(&Thing::Body(id.into())) * self.clear(x)), c, 0.4 + 2. * hit);
        }
        // What clings to the unit.
        let chips: Vec<_> = [("shield", &l.sh, true), ("plague", &l.plague, true), ("bomb", &l.bomb, true)]
            .into_iter().filter(|c| c.1.now(self.t).0 > 0.).collect();
        let sz = g.stat * 0.78;
        let wide = |c: &(&str, &Track, bool)| sz * 1.02 + if c.2 { self.pen.width(&c.1.now(self.t).0.to_string(), sz) + 5. } else { 0. };
        let mut cx = x - (chips.iter().map(wide).sum::<f32>() + 6. * chips.len().saturating_sub(1) as f32) * 0.5;
        for c in &chips {
            let (v, age) = c.1.now(self.t);
            let hit = (1. - ramp(age, 0., 0.4)).powi(2);
            let col = bright(ability_rgb(c.0));
            let at = pos2(cx + sz * 0.5, y + g.stat * 0.98);
            self.pen.icon(false, c.0, at, sz * (1. + 0.5 * hit), fade(tint(col, Color32::WHITE, hit), k));
            if c.2 {
                self.pen.plain(&v.to_string(), at + vec2(sz * 0.6, 0.), Side::Left, sz * (1. + 0.2 * hit), tint(col, Color32::WHITE, 0.35 + hit), k);
            }
            cx += wide(c) + 6.;
        }
    }

    /// One step of a unit. `level` is what an ability adds to the number that passes.
    #[allow(clippy::too_many_arguments)]
    fn plate(&self, at: Pos2, size: f32, trigger: bool, key: &str, level: Option<i64>, team: Color32, fired: f32, k: f32) {
        let c = if trigger { team } else { bright(ability_rgb(key)) };
        let r = Rect::from_center_size(at, Vec2::splat(size));
        let round = if trigger { size * 0.5 } else { size * 0.24 };
        self.pen.plate(r, round * self.pen.cam.zoom, fade(tint(INK, c, fired), k), fade(c, k * (0.5 + 0.5 * fired)), (size * 0.034).max(1.4));
        if fired > 0. {
            self.pen.glow(at, size * 1.4, c, 0.3 * fired * k);
        }
        let ink = tint(tint(c, Color32::WHITE, 0.25), Color32::from_rgb(4, 5, 12), fired);
        self.pen.icon(trigger, key, at - vec2(0., if level.is_some() { size * 0.06 } else { 0. }), size * 0.7, fade(ink, k));
        if let Some(l) = level {
            let s = format!("+{l}");
            let h = (size * 0.31).max(15.);
            let w = self.pen.width(&s, h) + 5.;
            let p = r.right_bottom() - vec2(w * 0.5 - 4., h * 0.36);
            self.pen.plate(Rect::from_center_size(p, vec2(w, h * 0.98)), 4., fade(INK, k), fade(c, 0.55 * k), 1.);
            self.pen.num(&s, p, Side::Mid, h, tint(c, Color32::WHITE, 0.55), tint(c, Color32::WHITE, 0.55), k, c, 0.);
        }
    }

    fn circuits(&self) {
        let g = self.g;
        let hush = self.hush();
        // Whoever acts gets the room its numbers need, on the side it faces.
        let busy: Vec<(f32, f32, f32)> = self.w.acts.iter().map(|a| (self.w.x(&a.unit, self.t), self.face(&a.unit), self.span(a) * self.quiet(a)))
            .filter(|b| b.2 > 0.).collect();
        for (id, l) in &self.w.lives {
            let u = self.w.b.unit(id);
            let Some(trig) = &u.trigger else { continue };
            let gone = l.dead.map_or(0., |d| ramp(self.t, d, 0.2));
            let left = if gone > 0. { ramp(self.t, l.rest, 0.25) } else { 0. };
            let open = self.open(id);
            if left >= 1. || self.t < l.born || open > 0.02 {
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
            let base = mix(0.7, 0.55, busy.iter().map(|b| b.2).fold(0., f32::max)) * (1. - 0.86 * hush) * (1. - 0.6 * gone) * (1. - left);
            for (n, node) in u.nodes.iter().enumerate() {
                let th = Thing::Tile(id.clone(), n as i32);
                let hot = self.look.hot.contains(&th);
                let k = if hot { 1. } else { (base + 0.3 * w * (1. - hush)) * self.lum(&th) * (1. - 0.93 * near) };
                self.link(id, n, node.parent, bright(ability_rgb(&node.ability)), 0.7 * k);
                self.plate(self.tile(id, n as i32), g.cell * 0.88, false, &node.ability, Some(node.level), team, if hot { 0.85 } else { 0. }, k);
            }
            let hot = self.look.hot.contains(&Thing::Pill(id.clone())) || self.look.hot.contains(&Thing::Tile(id.clone(), -1));
            let k = if hot { 1. } else { self.lum(&Thing::Pill(id.clone())) * mix(base, 1. - 0.5 * hush, w) };
            let p = self.pill(id);
            self.plate(p, g.cell * 0.88, true, trig, None, team, if hot && wait.is_none() { 0.85 } else { 0. }, k);
            if let Some(wk) = wait {
                self.held(id, wk, p, k);
            }
        }
    }
    /// Straight up to the next step, or around the ones between for a branch.
    fn link(&self, id: &str, n: usize, parent: i32, c: Color32, k: f32) {
        let cell = self.step(id);
        let (p, q) = (self.tile(id, n as i32), self.tile(id, parent));
        let e = cell * 0.44;
        if parent + 1 == n as i32 {
            self.pen.line(q - vec2(0., e), p + vec2(0., e), 4.5, c, k);
        } else {
            let x = p.x - self.face(id) * cell * 0.56;
            let s = -self.face(id) * e;
            for w in [q + vec2(s, 0.), pos2(x, q.y), pos2(x, p.y), p + vec2(s, 0.)].windows(2) {
                self.pen.line(w[0], w[1], 3.6, c, k);
            }
        }
    }
    /// A woken unit holds its number, ready.
    fn held(&self, id: &str, wk: &Wake, p: Pos2, k: f32) {
        let g = self.g;
        let e = &self.w.b.events[wk.ev];
        let age = self.t - wk.t1;
        let pop = 1. + 0.5 * (1. - ramp(age, 0., 0.25)).powi(2);
        let beat = 0.75 + 0.25 * (self.t * 5. + p.x).sin();
        let c = tint(self.team(id), Color32::WHITE, 0.35);
        self.pen.ring(p, g.cell * 0.49, 3.6, c, beat * k);
        self.pen.glow(p, g.cell * 1.1, c, 0.2 * beat * k);
        let s = text(e.a.unwrap(), e.c.unwrap_or(1));
        let size = g.cell * 0.5;
        self.pen.num(&s, self.digits(id, -1, &s, size * pop), Side::Left, size * pop, Color32::WHITE, Color32::WHITE, k, c, 0.8);
    }

    fn budget(&self) {
        let g = self.g;
        let t = self.t;
        let at = self.budget_at();
        let r = g.gap.min(100.) * 0.5 + if self.w.n == 2 { 9. } else { 0. };
        let turn = self.w.b.events.iter().enumerate().filter(|(i, e)| e.kind == "turn" && self.w.cues[*i].at <= t)
            .map(|(i, _)| self.w.cues[i].at).next_back().unwrap_or(-9.);
        let spent: Vec<f32> = self.w.b.events.iter().enumerate()
            .filter(|(i, e)| e.kind == "trigger" && !self.w.cues[*i].skip && self.w.cues[*i].at <= t && self.w.cues[*i].at >= turn)
            .map(|(i, _)| self.w.cues[i].at).collect();
        let used = spent.len();
        let heat = used as f32 / 10.;
        let over = ramp(t, self.w.cues.last().unwrap().at, 0.3);
        let lum = self.lum(&Thing::Budget) * (1. - 0.5 * self.hush()) * (1. - over) * self.clear(at.x);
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
        if !(self.look.dim > 0.02) {
            self.pen.num(&s, at, Side::Mid, size, tint(col, Color32::WHITE, 0.6), col, lum * 0.95, col, 0.5 + k);
        }
        // The spent trigger jumps to whoever acts.
        if let Some(a) = self.w.act(t) {
            let u = ramp(t, a.start - 0.02, 0.2);
            if u < 1. {
                let to = self.pill(&a.unit);
                let m = mixp(at, to, 0.5) + vec2(0., -70.);
                self.pen.volley(at, m, to, u, 1, self.team(&a.unit), 0.9 * self.quiet(a));
            }
        }
    }

    /// Lines from what happened to whom it wakes, carrying the number. They stay until the unit acts.
    fn threads(&self, over: bool) {
        let g = self.g;
        for wk in &self.w.wakes {
            let e = &self.w.b.events[wk.ev];
            let t = self.t;
            if t < wk.t0 || t > wk.until + 0.4 {
                continue;
            }
            let id = &wk.unit;
            let to = self.pill(id);
            let team = self.team(id);
            let lum = self.lum(&Thing::Pill(id.clone()));
            let s = text(e.a.unwrap(), e.c.unwrap_or(1));
            if wk.dropped && t > wk.until {
                if !over {
                    continue;
                }
                // Out of triggers: the number falls away.
                let q = ramp(t, wk.until, 0.4);
                let size = g.cell * 0.5;
                let at = self.digits(id, -1, &s, size) + vec2(0., 60. * q * q);
                self.pen.num(&s, at, Side::Left, size, Color32::GRAY, HOT, 1. - q, HOT, 0.4);
                continue;
            }
            // Those woken by the same thing leave together, on arcs of their own.
            let kin = self.w.wakes.iter().filter(|o| o.ev < wk.ev && self.w.b.events[o.ev].cause == e.cause).count() as f32;
            let from = self.source(wk.ev);
            let far = (to.x - from.x).abs();
            let top = pos2(to.x, to.y - g.cell * 0.44);
            let m = pos2(mix(from.x, to.x, 0.55), g.pill_y - g.cell * (1.3 + 0.9 * kin) - 0.16 * far);
            let u = ramp(t, wk.t0, wk.t1 - wk.t0);
            if over && u < 1. {
                let v = smooth(u);
                self.pen.ring(from, g.r * (0.6 + 1.1 * out3(u)), 8. * (1. - u) + 1., Color32::WHITE, 0.8 * (1. - u));
                self.pen.volley(from, m, top, v, 1, team, 1.1 * lum);
                let size = g.cell * 0.56 * (1. + 0.35 * (v * PI).sin());
                let at = bez(from, m, top, v);
                let k = ramp(v, 0.16, 0.14) * (1. - ramp(v, 0.94, 0.06)) * lum;
                self.pen.num(&s, at, Side::Mid, size, Color32::WHITE, tint(team, Color32::WHITE, 0.5), k, team, 1.);
            }
            if over {
                continue;
            }
            let act = t >= wk.until;
            let k = if act { 0.8 * (1. - ramp(t, wk.until, 0.4)) } else { 0.3 * smooth(u) * (1. - 0.8 * self.hush()) };
            self.pen.curve(from, m, top, if act { 5. } else { 3.4 }, team, k * lum, Some(t * 1.6));
        }
    }
    /// Where a wake came from: the foe that was hurt, the ally that was touched, the one that died.
    fn source(&self, ev: usize) -> Pos2 {
        let e = &self.w.b.events[ev];
        let me = e.unit.as_deref().unwrap();
        let side = &self.w.b.unit(me).side;
        let why = &self.w.b.events[e.cause.unwrap()];
        let id: String = match why.kind.as_str() {
            "slam" if e.more["trigger"] == "dealt" => why.more["hits"].as_array().unwrap().iter()
                .filter(|h| self.w.b.unit(h["unit"].as_str().unwrap()).side != *side)
                .max_by_key(|h| h["parts"].as_array().unwrap().iter().filter(|p| p["src"] == me).count())
                .map_or(me.into(), |h| h["unit"].as_str().unwrap().into()),
            "node" => why.more["targets"][0]["unit"].as_str().unwrap().into(),
            "death" | "strike" => why.unit.clone().unwrap(),
            _ => me.into(),
        };
        self.feet(&id)
    }

    fn ladders(&self) {
        let g = self.g;
        let t = self.t;
        for a in &self.w.acts {
            let open = self.span(a);
            if open <= 0. {
                continue;
            }
            let low = self.quiet(a);
            let id = &a.unit;
            let u = self.w.b.unit(id);
            let (team, face) = (self.team(id), self.face(id));
            let lum = |n: i32| self.lum(&Thing::Tile(id.clone(), n)) * low;
            // A soft hollow for the numbers.
            let top = self.tile(id, u.nodes.len() as i32 - 1);
            let foot = self.tile(id, 0);
            let area = Rect::from_two_pos(top - vec2(0., g.cell * 0.35), foot + vec2(face * g.cell * 2.7, g.cell * 0.3));
            self.pen.shade(area, g.cell * 0.55, 0.72 * open * low);
            let steps: Vec<usize> = [a.trig].into_iter().chain(a.nodes.iter().copied()).collect();
            let now = steps.iter().rposition(|&e| t >= self.w.cues[e].at).unwrap_or(0);
            let landed = |k: usize| k == 0 || t >= self.w.cues[steps[k]].land;
            for (n, node) in u.nodes.iter().enumerate() {
                let hop = if n + 1 <= now { ramp(t, self.w.cues[steps[n + 1]].at, self.w.cues[steps[n + 1]].land - self.w.cues[steps[n + 1]].at) } else { 0. };
                self.link(id, n, node.parent, bright(ability_rgb(&node.ability)), (0.35 + 0.65 * hop) * lum(n as i32));
            }
            self.plate(self.tile(id, -1), g.cell * mix(0.88, 1.04, open), true, u.trigger.as_ref().unwrap(), None, team, open, lum(-1));
            for (n, node) in u.nodes.iter().enumerate() {
                let on = n + 1 < now || n + 1 == now && landed(now);
                let age = steps.get(n + 1).map_or(9., |&e| t - self.w.cues[e].land);
                let pop = if on { 1. + 0.24 * (1. - ramp(age, 0., 0.22)).powi(2) } else { 1. };
                let fired = if on { open } else { 0. };
                self.plate(self.tile(id, n as i32), g.cell * mix(0.88, 1.04, open) * pop, false, &node.ability, Some(node.level), team, fired, mix(0.75, 1., fired) * lum(n as i32));
            }
            // Numbers left on the steps, then the live one.
            let small = g.cell * 0.44;
            for k in 0..=now {
                let e = &self.w.b.events[steps[k]];
                let c = self.w.cues[steps[k]];
                let (ea, ec) = (e.a.unwrap_or(0), e.c.unwrap_or(1));
                let live = k == now;
                let lum = lum(k as i32 - 1) * open;
                let col = if k == 0 { team } else { self.rgb(steps[k]) };
                let big = if low < 1. { small } else if k == 0 { g.cell * 0.6 } else { self.large(ea * ec) };
                if live && !landed(k) {
                    // Climbing from its parent, picking up what this ability adds.
                    let par = (u.nodes[k - 1].parent + 1) as usize;
                    let pe = &self.w.b.events[steps[par]];
                    let q = ramp(t, c.at, c.land - c.at);
                    let s = text(pe.a.unwrap(), pe.c.unwrap_or(1));
                    let from = self.digits(id, par as i32 - 1, &s, big);
                    let plus = format!("+{}", u.nodes[k - 1].level);
                    let both = format!("{s}{plus}");
                    let to = self.digits(id, k as i32 - 1, &both, big);
                    let v = smooth(ramp(q, 0.05, 0.6));
                    let at = mixp(from, to, v);
                    self.pen.trail(&[(from + vec2(18., 0.), 0.), (at + vec2(18., 0.), 0.4 * v)], 14., col);
                    self.pen.num(&s, at, Side::Left, big, Color32::WHITE, tint(col, Color32::WHITE, 0.6), lum, col, 1.);
                    let add = back(ramp(q, 0.42, 0.35));
                    if q > 0.42 {
                        self.pen.num(&plus, at + vec2(self.pen.width(&s, big), 0.), Side::Left, big * (0.6 + 0.4 * add), col, tint(col, Color32::WHITE, 0.25), lum * ramp(q, 0.42, 0.15), col, 1.4);
                    }
                    continue;
                }
                // The step stays empty while its number is away: climbing on, or flying off.
                let mut there = 1f32;
                if !live && !landed(now) && (u.nodes[now - 1].parent + 1) as usize == k {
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
                let at = self.digits(id, k as i32 - 1, &s, size);
                let lo = tint(col, Color32::WHITE, mix(0.55, 0.35, calm));
                self.pen.num(&s, at, Side::Left, size, Color32::WHITE, lo, lum * there * mix(1., 0.8, calm), col, mix(1., 0.3, calm) + 1.4 * hit);
                if live && k > 0 && low == 1. {
                    let q = ramp(age, 0., 0.4);
                    self.pen.ring(self.tile(id, k as i32 - 1), g.cell * (0.5 + 0.9 * out3(q)), 6. * (1. - q) + 1., col, 0.8 * (1. - q));
                    self.pen.glow(at + vec2(size * 0.7, 0.), size * 2.2, col, (0.2 + 0.4 * hit) * (1. - calm));
                }
            }
        }
    }
    /// Size of a number while it is the one that counts.
    fn large(&self, v: i64) -> f32 {
        self.g.cell * (0.66 + 0.064 * (v.max(1) as f32).ln()).min(1.2)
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
                    let u = ramp(t, c.land, c.arrive - c.land);
                    let side = self.face(unit);
                    let from = self.feet(unit) + vec2(side * g.r * 0.7, -g.r * 0.5);
                    let to = self.under(e.more["target"].as_str().unwrap());
                    // Two blows pass each other: one low, one high.
                    let m = pos2(mix(from.x, to.x, 0.6), if side > 0. { from.y } else { mix(from.y, to.y, 0.8) });
                    self.carry(from, m, to, u, 1, EMBER, &e.a.unwrap().to_string(), g.cell * 0.6, late);
                    if t > c.land {
                        let k = 1. - ramp(t, c.land, 0.3);
                        self.pen.glow(self.budget_at(), 130., EMBER, 0.35 * k);
                    }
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
                        self.carry(from, m, to, smooth(u), 1, col, &e.more["n"].to_string(), g.cell * 0.66, late);
                    }
                }
                "node" => {
                    let ability = e.more["ability"].as_str().unwrap();
                    let k = e.more["node"].as_i64().unwrap() as i32;
                    let col = self.rgb(i);
                    let go = self.leaves(i);
                    if t < go {
                        continue;
                    }
                    let low = self.w.acts.iter().find(|a| a.nodes.contains(&i)).map_or(1., |a| self.quiet(a));
                    let u = ramp(t, go, c.arrive - go);
                    let u = u * u * (1.6 - 0.6 * u);
                    let v = e.a.unwrap() * e.c.unwrap_or(1);
                    let size = if low < 1. { g.cell * 0.44 } else { self.large(v) };
                    for h in e.more["targets"].as_array().unwrap() {
                        let to_id = h["unit"].as_str().unwrap();
                        if h.get("damage").is_some() {
                            let n = h["c"].as_i64().unwrap();
                            let s = text(e.a.unwrap(), n);
                            let from = self.digits(unit, k, &s, size) + vec2(self.pen.width(&s, size) * 0.5, 0.);
                            let to = self.under(to_id);
                            // Comes up from below, clear of the other hanging numbers.
                            let m = pos2(mix(from.x, to.x, 0.72), from.y.max(to.y + 50.) - 0.05 * (to.x - from.x).abs());
                            self.carry(from, m, to, u, n, col, &s, size, late);
                        } else {
                            let to = self.feet(to_id);
                            let n = ["shield", "heal", "vitality", "strength", "plague", "bomb", "summon"].iter().find_map(|k| h.get(*k)).map_or(String::new(), |v| v.to_string());
                            let from = self.digits(unit, k, &n, size) + vec2(self.pen.width(&n, size) * 0.5, 0.);
                            let m = if to_id == unit {
                                // Around its own numbers.
                                pos2(from.x + self.face(unit) * g.cell * 4.6, mix(from.y, to.y, 0.6))
                            } else {
                                pos2(if (to.x - from.x) * self.face(unit) < 0. { from.x + self.face(unit) * g.cell * 0.4 } else { mix(from.x, to.x, 0.3) }, from.y.min(to.y) - g.cell * 1.8 - 0.12 * (to.x - from.x).abs())
                            };
                            self.gift(from, m, to, u, ability, col, &n, size, low, late);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    /// Just below a unit's hanging number.
    fn under(&self, id: &str) -> Pos2 {
        let v = self.w.dooms.get(id).map_or(0., |d| d.total.now(self.t).0) as i64;
        self.doom_at(id) + vec2(0., if v > 0 { doom_size(v) * 0.42 + 32. } else { 14. })
    }
    /// The number itself leaves its step and flies, then melts into the pile.
    #[allow(clippy::too_many_arguments)]
    fn carry(&self, a: Pos2, m: Pos2, b: Pos2, u: f32, n: i64, c: Color32, s: &str, size: f32, late: f32) {
        self.pen.volley(a, m, b, if u < 1. { u } else { 1. + late.max(0.) * 0.35 }, n, c, 0.9);
        if u < 1. && u > 0. {
            let p = bez(a, m, b, u);
            let p = pos2(p.x.clamp(40. + size, W - 40. - size), p.y.max(40.));
            self.pen.num(s, p, Side::Mid, size * (1. + 0.15 * u), Color32::WHITE, tint(c, Color32::WHITE, 0.4), 1. - ramp(u, 0.72, 0.2), c, 1.2);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn gift(&self, a: Pos2, m: Pos2, b: Pos2, u: f32, key: &str, c: Color32, n: &str, size: f32, low: f32, late: f32) {
        let g = self.g;
        self.pen.volley(a, m, b, if u < 1. { u } else { 1. + late.max(0.) * 0.35 }, 1, c, low);
        if u > 0. && u < 1. {
            let size = mix(size, g.cell * 0.6, u);
            let at = bez(a, m, b, u);
            let w = if n.is_empty() { 0. } else { self.pen.width(n, size) };
            self.pen.icon(false, key, at - vec2(w * 0.5 + size * 0.3, 0.), size * 0.95, fade(c, ramp(u, 0.02, 0.15) * low));
            self.pen.num(n, at, Side::Mid, size, Color32::WHITE, tint(c, Color32::WHITE, 0.4), low * (1. - ramp(u, 0.78, 0.16)), c, 1.);
        } else if (0.0..1.25).contains(&late) {
            // It settles into the portrait.
            let q = c01(late);
            self.pen.ring(b, g.r * (1.9 - 0.75 * out3(q)), 7. * (1. - q) + 1., c, (1. - q) * low);
            self.pen.icon(false, key, b, g.r * (1.1 + 0.5 * q), light(c, 0.9 * (1. - q) * low));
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
            let slam = self.w.slams.iter().find(|s| t < s.impact).unwrap();
            let hold = ramp(t, slam.hold, slam.impact - FALL - slam.hold);
            let drop = ramp(t, slam.impact - FALL, FALL);
            let k = (0.24 + 0.5 * hold) * self.lum(&Thing::Doom(id.clone())) * (1. - drop);
            let head = self.under(id) - vec2(0., 8.);
            let tip = self.crown(id);
            if tip.y > head.y + 6. {
                self.pen.trail(&[(head, k * 0.5), (mixp(head, tip, 0.6), k), (tip, k * 1.4)], 3. + force(v as i64) * 0.5, HOT);
                // Nothing is in the way once the numbers hang alone.
                let body = self.feet(id) - vec2(0., self.g.r * 1.15);
                self.pen.trail(&[(tip, k * 1.2 * hold), (body, k * 1.6 * hold)], 3. + force(v as i64) * 0.5, HOT);
            }
        }
    }

    fn dooms(&self) {
        let t = self.t;
        for (id, d) in &self.w.dooms {
            let life = &self.w.lives[id];
            let (v, age) = d.total.now(t);
            let lum = self.lum(&Thing::Doom(id.clone()));
            // An open eye waits over the target: the next hit doubles.
            if life.expose.now(t).0 > 0. && life.dead.is_none_or(|x| t < x) {
                let (_, a) = life.expose.now(t);
                let k = (1. - ramp(a, 0., 0.3)).powi(2);
                let y = if v > 0. { doom_size(v as i64) * 0.5 + 20. } else { 0. };
                let at = self.doom_at(id) - vec2(0., y);
                let at = pos2(at.x, at.y.max(26.));
                self.pen.glow(at, 70., EYE, (0.3 + 0.5 * k) * lum);
                self.pen.icon(false, "expose", at, 34. * (1. + k), fade(EYE, lum));
            }
            if v <= 0. {
                continue;
            }
            let v = v as i64;
            let slam = self.w.slams.iter().find(|s| t < s.impact).unwrap();
            let mut at = self.doom_at(id);
            let hit = if age > 50. { 0. } else { (1. - ramp(age, 0., 0.26)).powi(2) };
            let mut size = doom_size(v) * (1. + if v > 99 { 0.17 } else { 0.4 } * hit);
            let hold = ramp(t, slam.hold, slam.impact - FALL - slam.hold);
            let drop = ramp(t, slam.impact - FALL, FALL);
            let f = force(v);
            // Never still: it strains upward on its tether, harder until it lets go.
            at.y += (3. + f * 0.35) * (t * 2.1 + at.x).sin() * (1. - hold);
            at.y -= (18. + f * 0.5) * hold * hold * (1. - drop);
            let sh = f * (0.05 + 0.4 * hold * hold) * (1. - drop);
            at += vec2((t * 97.).sin(), (t * 113.).cos()) * sh;
            size *= 1. + if v > 2000 { 0.3 } else { 0.07 } * smooth(hold);
            let wide = |size: f32| size * 0.3 * v.to_string().len() as f32;
            at.y = at.y.max(size * 0.37 + 8.);
            let mut thin = 1.;
            if drop > 0. {
                let h = slam.hits.iter().find(|h| h.unit == *id).unwrap();
                let to = self.contact(h);
                let q = drop.powi(3);
                size = mix(size, h.tight * self.heft(h.total), drop * drop);
                let tail = mixp(at, to, (q - 0.45).max(0.));
                at = mixp(at, to, q);
                self.pen.trail(&[(tail, 0.), (at, 0.8)], size * 0.8, HOT);
                thin = 1. - drop;
            }
            at.x = at.x.clamp(wide(size) + 40., W - wide(size) - 40.);
            self.pen.glow(at, size * 1.9, HOT, (0.2 + 0.25 * hit + 0.3 * hold) * lum);
            let hot = 0.8 * hit.max(hold);
            self.pen.num(&v.to_string(), at, Side::Mid, size, Color32::WHITE, tint(HOT, Color32::WHITE, hot * 0.55), lum, HOT, 1. + hit + hold);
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
            if let Some(a) = adds.last().filter(|a| a.how != v.to_string() && !a.how.is_empty()) {
                let q = (t - a.t) / 0.6;
                if (0.0..1.).contains(&q) && drop == 0. {
                    let c = if a.twice { EYE } else { tint(layer(&a.key), Color32::WHITE, 0.5) };
                    if a.twice {
                        self.pen.ring(at, 60. + 190. * out3(q), 10. * (1. - q) + 1., EYE, 1. - q);
                    }
                    self.pen.num(&a.how, pos2(at.x, y + 22. + 8. * out3(q)), Side::Mid, 31., c, c, 1. - q.powi(4), c, 0.7);
                }
            }
        }
    }
    /// Where a falling number touches its own target.
    fn contact(&self, h: &Hit) -> Pos2 {
        let at = self.feet(&h.unit);
        let half = h.tight * self.heft(h.total) * 0.3 * h.total.to_string().len() as f32 + 16.;
        pos2(at.x.clamp(half, W - half), at.y - self.g.r * 0.35)
    }
    /// The number that breaks the game also breaks its scale.
    fn heft(&self, v: i64) -> f32 {
        if v > 2000 { 1.42 } else { 1. }
    }

    fn impacts(&self) {
        let t = self.t;
        let g = self.g;
        for s in &self.w.slams {
            let age = t - s.impact;
            if !(0.0..2.8).contains(&age) {
                continue;
            }
            let white = (1. - age / 0.09).max(0.) * (force(s.top) / 16.).min(0.85);
            for h in &s.hits {
                let at = self.feet(&h.unit);
                let f = force(h.total);
                let blocked = h.lost == 0;
                let c = if blocked { PINK } else { HOT };
                let r = g.r;
                self.pen.glow(at, r * (2.5 + f * 0.65), c, 0.75 * (1. - age / 0.5).max(0.));
                self.pen.glow(at, r * (1.4 + f * 0.25), Color32::WHITE, 0.45 * (1. - age / 0.14).max(0.));
                for (d, w) in [(0., 1.), (0.09, 0.6)] {
                    let q = (age - d) / (0.45 + 0.03 * f);
                    if (0.0..1.).contains(&q) {
                        self.pen.ring(at, r + (60. + f * 42.) * out3(q), (4. + f * 1.6) * (1. - q) + 1., if d > 0. { Color32::WHITE } else { c }, w * (1. - q));
                    }
                }
                if h.total > 300 {
                    self.rays(at, age, f, h.total as f32);
                }
                // A flat blade of light along the floor.
                let q = age / 0.4;
                if q < 1. {
                    let l = (80. + f * 75.) * out3(q * 2.);
                    self.pen.trail(&[(at - vec2(l, 0.), 0.), (at, 1. - q), (at + vec2(l, 0.), 0.)], (6. + f * 1.6) * (1. - q), EMBER);
                }
                let n = (10. + (h.total as f32).powf(0.62) * 2.6).min(230.) as usize;
                self.sparks(at, n, 140. + f * 68., age, 0.5 + 0.045 * f, c, h.total as f32);
                if h.total > 2000 {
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
                let still = stay(h.total);
                let q = ramp(age, still, 0.24);
                let k = 1. - q;
                let up = ramp(age, 0.03, 0.15);
                let full = doom_size(h.total) * self.heft(h.total);
                let size = mix(h.tight * self.heft(h.total), full, back(up)) * (1. + 0.09 * out3(q));
                let c0 = self.contact(h);
                let half = full * 0.3 * h.total.to_string().len() as f32 + 40.;
                let p = pos2(mix(c0.x, at.x.clamp(half, W - half), out3(up)), mix(c0.y, h.y, out3(up)));
                self.pen.num(&h.total.to_string(), p, Side::Mid, size, Color32::WHITE, tint(Color32::WHITE, c, 0.7 * ramp(age, 0.03, still)), k * k, c, 2. * k);
            }
            if white > 0.01 {
                let h = s.hits.iter().max_by_key(|h| h.total).unwrap();
                self.pen.glow(self.feet(&h.unit), 1100., Color32::from_rgb(255, 120, 78), white);
            }
        }
        for l in self.w.lives.iter() {
            if l.1.dead.is_some() {
                let c = bright(look_rgb(&self.w.b.unit(l.0).look));
                let at = self.feet(l.0);
                let d = l.1.rest;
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
                if l.dead.is_none() {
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
            for h in s.hits.iter().filter(|h| h.total > 2000) {
                let until = stay(h.total) + 0.12;
                if age > -0.05 && age < until + 0.15 {
                    let half = doom_size(h.total) * self.heft(h.total) * 0.3 * h.total.to_string().len() as f32 + 22.;
                    if (x - self.feet(&h.unit).x.min(W - half - 18.)).abs() < half + self.g.r {
                        k = k.min(ramp(age, until, 0.15));
                    }
                }
            }
        }
        k
    }
    #[allow(clippy::too_many_arguments)]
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

    fn inspect(&mut self, k: usize, at: f32) {
        let w = self.w;
        let st = &w.stops[k];
        let out = st.hold + BRAKE;
        let center = self.budget_at();
        // Pause bars take the budget's place. Clicking it is the pause.
        if self.look.dim > 0. {
            let d = self.look.dim;
            for s in [-1., 1.] {
                let r = Rect::from_center_size(center + vec2(s * 9., 0.), vec2(8., 30.) * mix(0.6, 1., back(d)));
                self.pen.plate(r, 2., fade(Color32::WHITE, d), Color32::TRANSPARENT, 0.);
            }
            self.pen.ring(center, self.g.gap.min(100.) * 0.5 + 16., 5., Color32::WHITE, 0.5 * d);
        }
        let beat = st.beats.iter().find(|b| at >= b.from - 0.02 && at < b.to + 0.12);
        if let Some(b) = beat {
            let show = smooth(ramp(at, b.from, 0.16)) * (1. - smooth(ramp(at, b.to, 0.12)));
            self.focus_ring(&b.thing, at - b.from, show);
            self.card(b, at - b.from, show);
        }
        let p = self.hand(k, at);
        for click in [0., out] {
            let q = (at - click) / 0.45;
            if (0.0..1.).contains(&q) {
                self.pen.ring(center, 20. + 90. * out3(q), 7. * (1. - q) + 1., Color32::WHITE, 1. - q);
            }
        }
        let press = [0., out].iter().map(|c| 1. - ((at - c).abs() / 0.1).min(1.)).fold(0., f32::max);
        self.cursor(p, 1. - 0.16 * press);
    }
    /// Cursor path: in, click, look, look, click, out.
    fn hand(&self, k: usize, at: f32) -> Pos2 {
        let st = &self.w.stops[k];
        let out = st.hold + BRAKE;
        let center = self.budget_at();
        let mut path = vec![(-0.9, pos2(center.x + 250., 760.)), (-0.15, center + vec2(4., 6.))];
        for b in &st.beats {
            let p = self.grip(&b.thing);
            path.push((b.from - 0.32, path.last().unwrap().1));
            path.push((b.from, p));
            path.push((b.to, p + vec2(5., 3.)));
        }
        path.push((out - 0.03, center + vec2(4., 6.)));
        path.push((out + 0.12, center + vec2(4., 6.)));
        path.push((out + 0.8, pos2(center.x + 190., 770.)));
        let i = path.partition_point(|p| p.0 <= at).clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let u = smooth(ramp(at, a.0, b.0 - a.0));
        let mid = mixp(a.1, b.1, 0.5) + (b.1 - a.1).rot90() * 0.09;
        bez(a.1, mid, b.1, u)
    }
    fn cursor(&self, p: Pos2, z: f32) {
        let q = |x: f32, y: f32| p + vec2(x, y) * 1.35 * z;
        let pts = [q(0., 0.), q(0., 17.), q(4., 13.4), q(6.8, 19.6), q(9.6, 18.4), q(6.8, 12.4), q(12., 12.)];
        let mut m = epaint::Mesh::default();
        for v in pts {
            m.colored_vertex(v, Color32::WHITE);
        }
        for t in [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]] {
            m.add_triangle(t[0], t[1], t[2]);
        }
        self.pen.glow(p + vec2(6., 10.), 36., ICE, 0.35);
        self.pen.s.paint.add(Shape::closed_line(pts.to_vec(), Stroke::new(4., Color32::BLACK)));
        self.pen.s.paint.add(Shape::mesh(m));
    }
    /// Where the hand rests, just off the thing so it stays readable.
    fn grip(&self, th: &Thing) -> Pos2 {
        let g = self.g;
        self.place(th) + match th {
            Thing::Doom(_) => vec2(34., 38.),
            Thing::Body(_) => vec2(g.r * 0.2, g.r * 0.2),
            _ => vec2(g.cell * 0.2, g.cell * 0.24),
        }
    }
    fn focus_ring(&self, th: &Thing, age: f32, k: f32) {
        let g = self.g;
        let at = self.place(th);
        let snap = 1. + 0.35 * (1. - ramp(age, 0., 0.2)).powi(2);
        match th {
            Thing::Doom(u) => {
                let v = self.w.dooms[u].total.now(self.t).0 as i64;
                let s = doom_size(v);
                let half = vec2(s * 0.3 * v.to_string().len() as f32 + 12., s * 0.47) * snap;
                self.corners(Rect::from_center_size(at, half * 2.), k);
            }
            Thing::Body(_) => self.pen.ring(at, g.r * 1.36 * snap, 4., Color32::WHITE, k),
            Thing::Pill(_) => self.pen.ring(at, g.cell * 0.56 * snap, 4., Color32::WHITE, k),
            _ => self.corners(Rect::from_center_size(at, Vec2::splat(g.cell * 1.04 * snap)), k),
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

    fn card(&self, b: &Beat, age: f32, k: f32) {

        let evs = &self.w.b.events;
        let size = 22.;
        let step = 36.;
        let plain = |s: String| vec![(s, Color32::WHITE)];
        let mut cols: Vec<Vec<Row>> = vec![vec![]];
        // Bottom centre of the card.
        let spot;
        match &b.card {
            Card::Ability(e) => {
                let e = &evs[*e];
                let id = e.unit.as_deref().unwrap();
                let ab = e.more["ability"].as_str().unwrap();
                cols[0].push(Row { icon: Some((false, ab.into(), bright(ability_rgb(ab)))), bits: plain(does(ab, e.a.unwrap(), e.c.unwrap())), end: None, rule: false });
                spot = self.crown(id) - vec2(0., 1.);
            }
            Card::Woken(q) => {
                let e = &evs[*q];
                let id = e.unit.as_deref().unwrap();
                let key = e.more["trigger"].as_str().unwrap();
                cols[0].push(Row { icon: Some((true, key.into(), self.team(id))), bits: plain(when(key)), end: None, rule: false });
                spot = self.crown(id) - vec2(0., 1.);
                self.trace(e.cause.unwrap(), id, age, k);
            }
            Card::Doom(u) => {
                let slam = evs.iter().enumerate().find(|(i, e)| e.kind == "slam" && self.w.cues[*i].arrive > self.t).unwrap().1;
                let hit = slam.more["hits"].as_array().unwrap().iter().find(|h| h["unit"] == u.as_str()).unwrap();
                let doom = &self.w.dooms[u];
                let from = self.w.slams.iter().rev().find(|s| s.impact <= self.t).map_or(-1., |s| s.impact);
                let adds: Vec<&Add> = doom.adds.iter().filter(|a| a.t > from && a.t <= self.t).collect();
                for (p, add) in hit["parts"].as_array().unwrap().iter().zip(&adds) {
                    let (a, c) = (p["a"].as_i64().unwrap(), p["c"].as_i64().unwrap());
                    let strike = p["node"].is_null();
                    let mut bits = plain(if strike { a.to_string() } else { does("shot", if add.twice { a / 2 } else { a }, c) });
                    if add.twice {
                        bits.push((" ×2".into(), EYE));
                    }
                    cols[0].push(Row { icon: Some((strike, add.key.clone(), layer(&add.key))), bits, end: Some((add.n.to_string(), EMBER)), rule: false });
                }
                let (total, soak, lost) = (hit["total"].as_i64().unwrap(), hit["soak"].as_i64().unwrap(), hit["lost"].as_i64().unwrap());
                cols.push(vec![Row { icon: None, bits: vec![], end: Some((total.to_string(), HOT)), rule: false }]);
                if soak > 0 {
                    cols[1].push(Row { icon: Some((false, "shield".into(), PINK)), bits: vec![], end: Some((format!("-{soak}"), PINK)), rule: false });
                }
                cols[1].push(Row { icon: None, bits: vec![("HP".into(), LIFE)], end: Some((format!("-{lost}"), LIFE)), rule: true });
                let half = doom_size(total) * 0.3 * total.to_string().len() as f32;
                spot = self.doom_at(u) - vec2(half + 40., 0.);
                let mut seen: Vec<&str> = vec![];
                for p in hit["parts"].as_array().unwrap() {
                    let src = p["src"].as_str().unwrap_or("");
                    if !seen.contains(&src) {
                        seen.push(src);
                        self.path(self.crown(src), self.under(u) - vec2(0., 6.), -30., age + seen.len() as f32 * 0.3, HOT, k * 0.8);
                    }
                }
            }
            Card::Unit(u) => {
                let unit = self.w.b.unit(u);
                let trig = unit.trigger.clone().unwrap();
                cols[0].push(Row { icon: Some((true, trig.clone(), self.team(u))), bits: plain(when(&trig)), end: None, rule: false });
                let act = self.w.acts.iter().rev().find(|a| a.unit == *u && a.start < self.t).unwrap();
                for e in &act.nodes {
                    let e = &evs[*e];
                    let ab = e.more["ability"].as_str().unwrap();
                    let ab2 = if ab == "ricochet" { "shot" } else { ab };
                    cols[0].push(Row { icon: Some((false, ab.into(), bright(ability_rgb(ab)))), bits: plain(does(ab2, e.a.unwrap(), e.c.unwrap())), end: None, rule: false });
                }
                spot = self.crown(u) + vec2(46., -8.);
            }
        }
        let wide: Vec<f32> = cols.iter().map(|c| {
            c.iter().map(|r| {
                let bits: f32 = r.bits.iter().map(|b| self.pen.width(&b.0, size)).sum();
                (if r.icon.is_some() { 46. } else { 8. }) + bits + r.end.as_ref().map_or(0., |e| 26. + self.pen.width(&e.0, size))
            }).fold(0., f32::max) + 24.
        }).collect();
        let tall = cols.iter().map(|c| c.len()).max().unwrap() as f32 * step + 14.;
        let total: f32 = wide.iter().sum();
        let min = match &b.card {
            Card::Doom(_) => pos2(spot.x - total, 22.),
            _ => pos2(spot.x - total * 0.5, spot.y - tall),
        };
        let min = pos2(min.x.clamp(14., W - total - 14.), min.y.clamp(16., 700. - tall));
        let r = Rect::from_min_size(min + vec2(0., 10. * (1. - out3(age / 0.2))), vec2(total, tall));
        self.pen.shade(r, 26., 0.6 * k);
        self.pen.plate(r, 9., fade(Color32::from_rgb(11, 13, 24), 0.97 * k), fade(ICE, 0.5 * k), 1.3);
        let mut left = r.left();
        let mut i = 0;
        for (c, rows) in cols.iter().enumerate() {
            if c > 0 {
                self.pen.line(pos2(left, r.top() + 12.), pos2(left, r.bottom() - 12.), 1.5, ICE, 0.4 * k);
            }
            let right = left + wide[c];
            // The result sits level with the foot of the list.
            let drop = r.bottom() - 7. - rows.len() as f32 * step;
            for (j, row) in rows.iter().enumerate() {
                let k = k * ramp(age, 0.03 + i as f32 * 0.07, 0.12);
                i += 1;
                let y = drop + step * (j as f32 + 0.5);
                if row.rule {
                    self.pen.line(pos2(left + 14., y - step * 0.5), pos2(right - 12., y - step * 0.5), 1.5, ICE, 0.5 * k);
                }
                let mut x = left + 14.;
                if let Some((trig, key, c)) = &row.icon {
                    self.pen.icon(*trig, key, pos2(x + 15., y), 30., fade(*c, k));
                    x += 42.;
                }
                for (s, c) in &row.bits {
                    x = self.pen.num(s, pos2(x, y), Side::Left, size, *c, *c, k, ICE, 0.).right();
                    x = x.max(left);
                }
                if let Some((s, c)) = &row.end {
                    self.pen.num(s, pos2(right - 13., y), Side::Right, size, *c, *c, k, HOT, 0.3);
                }
            }
            left = right;
        }
    }
    /// Who woke this one, and who woke them: two steps back along the numbers.
    fn trace(&self, cause: usize, id: &str, age: f32, k: f32) {
        let g = self.g;
        let evs = &self.w.b.events;
        let who = evs[cause].unit.clone().unwrap();
        let act = self.w.acts.iter().rev().find(|a| a.nodes.contains(&cause)).unwrap();
        let node = act.nodes.iter().position(|n| *n == cause).unwrap() as i32;
        let small = g.cell * 0.6;
        let show = |n: i32, ev: usize, k: f32| {
            let s = text(evs[ev].a.unwrap(), evs[ev].c.unwrap_or(1));
            let c = if n < 0 { self.team(&who) } else { self.rgb(ev) };
            self.pen.num(&s, self.digits(&who, n, &s, small), Side::Left, small, Color32::WHITE, tint(c, Color32::WHITE, 0.4), k, c, 1.);
        };
        // Step one: the ability that touched it.
        show(node, cause, k * ramp(age, 0.08, 0.14));
        let gift = self.rgb(cause);
        self.path(self.tile(&who, node) - vec2(0., g.cell * 0.5), self.tile(id, -1) - vec2(0., g.cell * 0.5), 70., age, gift, k * ramp(age, 0.1, 0.15));
        // Step two: the hits that woke that one, told under the row where no numbers live.
        show(-1, act.trig, k * ramp(age, 0.42, 0.14));
        let woke = self.w.wakes.iter().rev().find(|w| w.unit == who && w.until <= act.start + 0.01).unwrap();
        let slam = &evs[evs[woke.ev].cause.unwrap()];
        let Some(hit) = slam.more["hits"].as_array().and_then(|h| h.iter().find(|h| h["unit"] == who.as_str())) else { return };
        let base = g.unit_y + g.r * 1.1 + g.stat * 1.5;
        let to = pos2(self.w.x(&who, self.t) - g.r * 0.75, base);
        for (i, p) in hit["parts"].as_array().unwrap().iter().enumerate() {
            let src = p["src"].as_str().unwrap();
            let k = k * ramp(age, 0.55 + 0.1 * i as f32, 0.15);
            let from = pos2(self.w.x(src, self.t), base);
            let s = text(p["a"].as_i64().unwrap(), p["c"].as_i64().unwrap_or(1));
            let w = self.pen.width(&s, 28.);
            self.pen.num(&s, from, Side::Mid, 28., Color32::WHITE, EMBER, k, HOT, 0.8);
            self.path(from + vec2(w * 0.5 + 10., 6.), to + vec2(-8., 0.), -12. - 30. * i as f32, age, HOT, k);
        }
    }
}
/// Family colours, lifted so they glow on black.
pub fn bright(c: [u8; 3]) -> Color32 {
    tint(color(c), Color32::WHITE, 0.16)
}
struct Row {
    icon: Option<(bool, String, Color32)>,
    bits: Vec<(String, Color32)>,
    end: Option<(String, Color32)>,
    rule: bool,
}
/// Colour of one hit inside a hanging number.
fn layer(key: &str) -> Color32 {
    match key {
        "strike" => EMBER,
        // Same family, told apart at a glance.
        "ricochet" => Color32::from_rgb(120, 214, 255),
        "split" => Color32::from_rgb(120, 150, 255),
        k => bright(ability_rgb(k)),
    }
}
