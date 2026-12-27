//! The number is the hero. It climbs a unit's abilities, hangs over whoever it will hurt,
//! falls in the slam, and flies on to whoever that wakes.
use super::kit::*;
use super::pen::*;
use super::score::*;
use bevy_egui::egui::*;
use std::f32::consts::{PI, TAU};

const HOT: Color32 = Color32::from_rgb(255, 74, 38);
const EMBER: Color32 = Color32::from_rgb(255, 142, 84);
const GOLD: Color32 = Color32::from_rgb(255, 200, 70);
const LIFE: Color32 = Color32::from_rgb(255, 92, 96);
const PINK: Color32 = Color32::from_rgb(255, 120, 170);
const EYE: Color32 = Color32::from_rgb(255, 214, 0);
const ICE: Color32 = Color32::from_rgb(196, 214, 255);
const CUT: f32 = 0.3;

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
        let mut look = Look { dim: 0., hot: vec![] };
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
        scene.draw();
        if let Some((k, at)) = stop {
            scene.pen.cam = Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO };
            scene.inspect(k, at);
        }
        scene.pen.check(t);
        if veil > 0. {
            for b in s.bodies_mut() {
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

/// Where the player stops to look.
fn script(shows: &mut [Show]) {
    use Thing::*;
    let u = |s: &str| s.to_string();
    // Mid-chain in battle 2: an ability, then a number that waits.
    let c = shows[1].cues[30];
    shows[1].stops.push(Stop {
        at: c.at - 0.05,
        hold: 4.7,
        beats: vec![
            Beat { from: 0.85, to: 2.45, thing: Tile(u("A3"), 0), hot: vec![Tile(u("A3"), -1), Body(u("B2"))], card: Card::Ability(28) },
            Beat { from: 2.95, to: 4.75, thing: Pill(u("B3")), hot: vec![Tile(u("B1"), -1), Tile(u("B1"), 0), Body(u("B1")), Body(u("B3"))], card: Card::Woken(24) },
        ],
    });
    // Battle 3, the breath before the first big slam: a number, then a unit.
    let c = shows[2].cues[48];
    shows[2].stops.push(Stop {
        at: c.at - 0.06,
        hold: 5.4,
        beats: vec![
            Beat { from: 0.85, to: 3.1, thing: Doom(u("B1")), hot: vec![Body(u("A2")), Body(u("A3")), Body(u("B1"))], card: Card::Doom(u("B1")) },
            Beat { from: 3.6, to: 5.45, thing: Body(u("A2")), hot: vec![Tile(u("A2"), -1), Tile(u("A2"), 0), Tile(u("A2"), 1), Tile(u("A2"), 2)], card: Card::Unit(u("A2")) },
        ],
    });
}

fn force(top: i64) -> f32 {
    (top as f32).powf(0.36)
}
fn camera(w: &Show, t: f32) -> Cam {
    let mut shift = Vec2::ZERO;
    let mut zoom = 1.;
    let mut about = pos2(W * 0.5, 420.);
    for s in &w.slams {
        let age = t - s.impact;
        let f = force(s.top);
        if (0.0..1.4).contains(&age) {
            let k = f * 2.1 * (-age * 5.2).exp();
            shift += vec2((age * 71.).sin() * 0.7, (age * 57.).cos()) * k;
            zoom += 0.0016 * f * (-age * 7.).exp();
        }
        // Lean in while the number hangs.
        let lean = smooth(ramp(t, s.hold, s.impact - s.hold)) * (1. - ramp(t, s.impact, 0.25));
        if lean > 0. && s.top > 300 {
            zoom += 0.018 * lean;
            about = pos2(W * 0.5, 300.);
        }
    }
    Cam { shift, zoom, about }
}

struct Look {
    dim: f32,
    hot: Vec<Thing>,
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
        if self.look.hot.contains(th) { 1. } else { 1. - 0.66 * self.look.dim }
    }
    fn rgb(&self, ev: usize) -> Color32 {
        self.w.b.events[ev].more.get("ability").and_then(|a| a.as_str())
            .map_or(Color32::WHITE, |a| bright(ability_rgb(a)))
    }
    fn feet(&self, id: &str) -> Pos2 {
        pos2(self.w.x(id, self.t), self.g.unit_y)
    }
    /// Trigger's resting place. Circuits that dip below their trigger start a step higher.
    fn pill(&self, id: &str) -> Pos2 {
        let u = self.w.b.unit(id);
        let g = &self.g;
        let xs = u.spots.iter().map(|s| s[0]).chain([0]);
        let mid = (xs.clone().max().unwrap() + xs.min().unwrap()) as f32 * 0.5;
        let down = u.spots.iter().map(|s| s[1]).max().unwrap_or(0).max(0) as f32;
        pos2(self.w.x(id, self.t) - mid * g.cell, g.pill_y - down * g.cell)
    }
    fn idle(&self, id: &str, node: i32) -> Pos2 {
        let p = self.pill(id);
        if node < 0 {
            return p;
        }
        let s = self.w.b.unit(id).spots[node as usize];
        p + vec2(s[0] as f32, s[1] as f32) * self.g.cell
    }
    /// The opened ladder: trigger at the foot, one step up per ability.
    fn rung(&self, id: &str, node: i32) -> Pos2 {
        let g = &self.g;
        let x = (self.w.x(id, self.t) - g.row * 0.75).clamp(g.row * 0.9, W - g.row * 4.6);
        pos2(x, g.pill_y - g.row * (1.02 + (node + 1) as f32))
    }
    fn open(&self, id: &str) -> f32 {
        self.w.acts.iter().filter(|a| a.unit == id).map(|a| {
            let p = a.done - a.start;
            let quick = (p * 0.12).clamp(0.12, 0.3);
            smooth(ramp(self.t, a.start, quick)) * (1. - smooth(ramp(self.t, a.done, quick)))
        }).fold(0., f32::max)
    }
    fn tile(&self, id: &str, node: i32) -> Pos2 {
        mixp(self.idle(id, node), self.rung(id, node), self.open(id))
    }
    /// Where a rung's number starts.
    fn digits(&self, id: &str, node: i32) -> Pos2 {
        self.rung(id, node) + vec2(self.g.row * 0.52, 0.)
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
    /// Everything quiets while the numbers hang.
    fn hush(&self) -> f32 {
        self.w.slams.iter().map(|s| {
            smooth(ramp(self.t, s.hold - 0.05, 0.2)) * (1. - smooth(ramp(self.t, s.impact + 0.12, 0.25)))
        }).fold(0., f32::max)
    }

    /// Slow coloured air, warmest around whoever acts.
    fn air(&self) {
        let g = self.g;
        for (id, l) in &self.w.lives {
            if self.t < l.born {
                continue;
            }
            let gone = l.dead.map_or(0., |d| ramp(self.t, d, 0.8));
            let c = color(look_rgb(&self.w.b.unit(id).look));
            let at = self.feet(id);
            let k = (0.045 + 0.10 * self.open(id)) * (1. - gone) * (1. - 0.5 * self.hush()) * (1. - 0.6 * self.look.dim);
            self.pen.glow(at + vec2(18. * (self.t * 0.4 + at.x).sin(), -40.), 250. + 160. * self.open(id), c, k);
        }
        let y = g.unit_y + g.r * 1.08;
        let k = 0.16 * (1. - 0.6 * self.look.dim);
        self.pen.trail(&[(pos2(0., y), 0.), (pos2(W * 0.3, y), k), (pos2(W * 0.7, y), k), (pos2(W, y), 0.)], 26., Color32::from_rgb(80, 96, 170));
    }

    fn draw(&mut self) {
        self.air();
        self.field();
        self.bodies();
        self.circuits();
        self.budget();
        self.tethers();
        self.threads();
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
            let gone = l.dead.map_or(0., |d| ramp(t, d, 0.62));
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
            b.alpha = lit * lum;
            b.stretch = stretch;
            b.dissolve = gone;
            let c = bright(look_rgb(&u.look));
            let k = lit * lum * (1. - gone);
            // Ground light and the unit's own light.
            self.pen.glow(at, g.r * 2.3, c, 0.03 + 0.17 * act * lum);
            let floor = at + vec2(0., g.r * 1.02);
            self.pen.trail(&[(floor - vec2(g.r * 1.2, 0.), 0.), (floor, (0.1 + 0.5 * act) * k), (floor + vec2(g.r * 1.2, 0.), 0.)], 5., c);
            let rim = g.r * 1.1 * stretch.y.min(stretch.x);
            let hp = l.hp.glide(t, 0.12);
            let max = l.max.now(t).0.max(1.);
            let sh = l.sh.now(t).0;
            let due = self.w.dooms.get(&id).map_or(0., |d| d.total.now(t).0);
            let bite = ((due - sh).max(0.)).min(hp);
            self.pen.arc(at, rim, 2.4, 0., 1., ICE, 0.16 * k);
            self.pen.arc(at, rim, 3.6, 0., (hp - bite) / max, LIFE, 0.85 * k);
            if bite > 0. {
                let pulse = 0.65 + 0.35 * (t * 9.).sin();
                self.pen.arc(at, rim, 5., (hp - bite) / max, hp / max, Color32::WHITE, pulse * k.max(0.5 * lum));
            }
            if act > 0. {
                self.pen.ring(at, rim + 7. + 3. * (t * 6.).sin(), 3., Color32::WHITE, 0.55 * act * lum);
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
            self.stats(&id, k.max(0.55 * lum * (1. - gone)) * (1. - ramp(gone, 0., 0.3)) * ramp(t, l.born, 0.3));
        }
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

    fn plate(&self, at: Pos2, size: f32, trigger: bool, key: &str, fired: f32, k: f32) {
        let c = if trigger { ICE } else { bright(ability_rgb(key)) };
        let r = Rect::from_center_size(at, Vec2::splat(size));
        let round = if trigger { size * 0.5 } else { size * 0.24 };
        let fill = tint(Color32::from_rgb(9, 11, 20), c, fired);
        self.pen.plate(r, round * self.pen.cam.zoom, fade(fill, k), fade(c, k * (0.35 + 0.65 * fired)), (size * 0.032).max(1.1));
        if fired > 0. {
            self.pen.glow(at, size * 1.5, c, 0.3 * fired * k);
        }
        let ink = tint(tint(c, Color32::WHITE, if trigger { 0.6 } else { 0.1 }), Color32::from_rgb(4, 5, 12), fired);
        self.pen.icon(trigger, key, at, size * 0.68, fade(ink, k));
    }

    fn circuits(&self) {
        let g = self.g;
        let hush = self.hush();
        // Whoever acts gets the room above the line.
        let busy: Option<(f32, f32)> = self.w.acts.iter()
            .map(|a| (self.w.x(&a.unit, self.t), self.open(&a.unit)))
            .max_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 > 0.);
        for (id, l) in &self.w.lives {
            let u = self.w.b.unit(id);
            let Some(trig) = &u.trigger else { continue };
            let gone = l.dead.map_or(0., |d| ramp(self.t, d, 0.3));
            let open = self.open(id);
            if gone >= 1. || self.t < l.born || open > 0.02 {
                continue;
            }
            let x = self.w.x(id, self.t);
            let near = busy.map_or(0., |(bx, k)| k * (1. - ramp((x - bx - g.r).abs(), g.row * 1.6, g.row * 1.4)));
            let wait = self.waiting(id);
            let w = wait.map_or(0., |w| smooth(ramp(self.t, w.t1, 0.2)));
            let base = 0.6 * (1. - 0.7 * hush) * (1. - gone);
            for (n, node) in u.nodes.iter().enumerate() {
                let p = self.idle(id, n as i32);
                let from = self.idle(id, node.parent);
                let hot = self.look.hot.contains(&Thing::Tile(id.clone(), n as i32));
                let k = if hot { 1. } else { (base + 0.25 * w * (1. - hush)) * self.lum(&Thing::Tile(id.clone(), n as i32)) } * (1. - 0.86 * near * !hot as u8 as f32);
                let d = (p - from).normalized() * g.cell * 0.4;
                self.pen.line(from + d, p - d, 3., bright(ability_rgb(&node.ability)), 0.8 * k);
                self.plate(p, g.cell * 0.84, false, &node.ability, if hot { 0.85 } else { 0. }, k);
            }
            let p = self.pill(id);
            let hot = self.look.hot.contains(&Thing::Pill(id.clone())) || self.look.hot.contains(&Thing::Tile(id.clone(), -1));
            let k = if hot { 1. } else { self.lum(&Thing::Pill(id.clone())) * mix(base, 1. - 0.6 * hush, w) * (1. - 0.6 * near * (1. - w)) };
            self.plate(p, g.cell * 0.84, true, trig, if hot && wait.is_none() { 0.85 } else { 0. }, k);
            if let Some(wk) = wait {
                self.held(id, wk, p, k);
            }
        }
    }
    /// A woken unit holds its number, ready.
    fn held(&self, _id: &str, wk: &Wake, p: Pos2, k: f32) {
        let g = self.g;
        let e = &self.w.b.events[wk.ev];
        let age = self.t - wk.t1;
        let pop = 1. + 0.6 * (1. - ramp(age, 0., 0.3)).powi(2);
        let beat = 0.75 + 0.25 * (self.t * 5. + p.x).sin();
        self.pen.ring(p, g.cell * 0.47, 3.4, Color32::WHITE, 0.9 * beat * k);
        self.pen.glow(p, g.cell * 1.1, Color32::WHITE, 0.18 * beat * k);
        let s = text(e.a.unwrap(), e.c.unwrap_or(1));
        let size = (g.cell * 0.62).min((g.cell * 0.98) / (0.6 * s.len() as f32));
        let size = size.max(19.);
        let at = p + vec2(0., g.cell * 0.68);
        self.pen.num(&s, at, Side::Mid, size * pop, Color32::WHITE, Color32::WHITE, k, ICE, 0.8);
    }

    fn budget(&self) {
        let g = self.g;
        let t = self.t;
        let at = self.budget_at();
        let r = g.gap.min(100.) * 0.5 + if self.w.n == 2 { 9. } else { 0. };
        let turn = self.w.b.events.iter().enumerate().filter(|(i, e)| e.kind == "turn" && self.w.cues[*i].at <= t)
            .map(|(i, _)| self.w.cues[i].at).next_back().unwrap_or(-9.);
        let spent: Vec<f32> = self.w.b.events.iter().enumerate()
            .filter(|(i, e)| e.kind == "trigger" && self.w.cues[*i].at <= t && self.w.cues[*i].at >= turn)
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
                let to = self.rung(&a.unit, -1);
                let m = mixp(at, to, 0.5) + vec2(0., -70.);
                self.pen.volley(at, m, to, u, 1, ICE, 0.8);
            }
        }
    }

    /// Lines from what happened to whom it wakes, carrying the number.
    fn threads(&self) {
        for wk in &self.w.wakes {
            let e = &self.w.b.events[wk.ev];
            let t = self.t;
            if t < wk.t0 || t > wk.until + 0.45 {
                continue;
            }
            let to = if t < wk.until { self.pill(&wk.unit) } else { self.tile(&wk.unit, -1) };
            let lum = self.lum(&Thing::Pill(wk.unit.clone()));
            let s = text(e.a.unwrap(), e.c.unwrap_or(1));
            if wk.dropped && t > wk.until {
                // Out of triggers: the number falls away.
                let q = ramp(t, wk.until, 0.45);
                let at = to + vec2(0., self.g.cell * 0.68 + 70. * q * q);
                self.pen.num(&s, at, Side::Mid, self.g.cell * 0.5, Color32::GRAY, HOT, 1. - q, HOT, 0.4);
                continue;
            }
            for (k, from) in self.sources(wk.ev).into_iter().enumerate() {
                let m = mixp(from, to, 0.5) - vec2(0., 60. + 0.22 * (to.x - from.x).abs());
                let u = ramp(t, wk.t0, wk.t1 - wk.t0);
                if u < 1. {
                    let u = smooth(u);
                    self.pen.volley(from, m, to, u, 1, Color32::WHITE, 0.95 * lum);
                    if k == 0 {
                        let size = self.g.cell * 0.72 * (1. + 0.7 * (u * PI).sin());
                        self.pen.num(&s, bez(from, m, to, u), Side::Mid, size, Color32::WHITE, ICE, ramp(u, 0.08, 0.15) * lum, ICE, 1.);
                    }
                } else {
                    let act = t >= wk.until;
                    let k = if act { 0.7 * (1. - ramp(t, wk.until, 0.45)) } else { 0.15 * (1. - 0.7 * self.hush()) };
                    self.pen.curve(from, m, to, if act { 5. } else { 3. }, ICE, k * lum, Some(t * 1.6));
                }
            }
        }
    }
    fn sources(&self, ev: usize) -> Vec<Pos2> {
        let e = &self.w.b.events[ev];
        let me = e.unit.as_deref().unwrap();
        let side = &self.w.b.unit(me).side;
        let why = &self.w.b.events[e.cause.unwrap()];
        let ids: Vec<String> = match why.kind.as_str() {
            "slam" if e.more["trigger"] == "dealt" => why.more["hits"].as_array().unwrap().iter()
                .map(|h| h["unit"].as_str().unwrap().to_string())
                .filter(|u| self.w.b.unit(u).side != *side).collect(),
            "node" => vec![why.more["targets"][0]["unit"].as_str().unwrap().into()],
            "death" | "strike" => vec![why.unit.clone().unwrap()],
            _ => vec![me.into()],
        };
        ids.iter().map(|u| self.feet(u)).collect()
    }

    fn ladders(&self) {
        let g = self.g;
        for a in &self.w.acts {
            let t = self.t;
            let quick = ((a.done - a.start) * 0.12).clamp(0.12, 0.3);
            if t < a.start || t > a.done + quick {
                continue;
            }
            let u = self.w.b.unit(&a.unit);
            let open = smooth(ramp(t, a.start, quick)) * (1. - smooth(ramp(t, a.done, quick)));
            let top = self.rung(&a.unit, u.nodes.len() as i32 - 1);
            let foot = self.rung(&a.unit, -1);
            let area = Rect::from_min_max(top - vec2(g.row * 0.3, g.row * 0.2), foot + vec2(g.row * 2.6, g.row * 0.2));
            self.pen.shade(area, g.row * 0.7, 0.8 * open);
            // Stem from the portrait to the trigger.
            let body = self.feet(&a.unit);
            self.pen.curve(body - vec2(0., g.r), pos2(foot.x, body.y - g.r * 1.2), foot + vec2(0., g.row * 0.4), 5., ICE, 0.45 * open * self.lum(&Thing::Tile(a.unit.clone(), -1)), Some(t * 2.));
            // Which step is the number on?
            let steps: Vec<usize> = [a.trig].into_iter().chain(a.nodes.iter().copied()).collect();
            let now = steps.iter().rposition(|&e| t >= self.w.cues[e].at).unwrap_or(0);
            let landed = |k: usize| k == 0 || t >= self.w.cues[steps[k]].land;
            let fizz = |k: usize| self.w.b.events[steps[k]].more.get("fizzle").is_some();
            // Links first.
            for (n, node) in u.nodes.iter().enumerate() {
                let p = self.tile(&a.unit, n as i32);
                let q = self.tile(&a.unit, node.parent);
                let c = bright(ability_rgb(&node.ability));
                let k = open * self.lum(&Thing::Tile(a.unit.clone(), n as i32));
                let hop = if n + 1 <= now { ramp(t, self.w.cues[steps[n + 1]].at, self.w.cues[steps[n + 1]].land - self.w.cues[steps[n + 1]].at) } else { 0. };
                if node.parent + 1 == n as i32 {
                    self.pen.line(q - vec2(0., g.row * 0.38), p + vec2(0., g.row * 0.38), 4., c, (0.25 + 0.75 * hop) * k);
                } else {
                    // A branch goes around the step between.
                    let x = p.x - g.row * 0.62;
                    let pts: Vec<_> = [q - vec2(g.row * 0.38, 0.), pos2(x, q.y), pos2(x, p.y), p - vec2(g.row * 0.38, 0.)].map(|p| (p, (0.25 + 0.75 * hop) * k)).into();
                    for w in pts.windows(2) {
                        self.pen.trail(w, 4., c);
                    }
                }
            }
            let trig = u.trigger.as_ref().unwrap();
            self.plate(self.tile(&a.unit, -1), mix(g.cell * 0.84, g.row * 0.76, open), true, trig, open, mix(0.6, 1., open) * self.lum(&Thing::Tile(a.unit.clone(), -1)));
            for (n, node) in u.nodes.iter().enumerate() {
                let on = n < now && landed(n + 1) || n + 1 == now && landed(now);
                let on = on && !fizz(n + 1);
                let ev = steps.get(n + 1).copied();
                let age = ev.map_or(9., |e| t - self.w.cues[e].land);
                let pop = if on { 1. + 0.28 * (1. - ramp(age, 0., 0.22)).powi(2) } else { 1. };
                let fired = if on { 1. } else { 0. };
                let k = open * mix(0.55, 1., fired);
                self.plate(self.tile(&a.unit, n as i32), mix(g.cell * 0.84, g.row * 0.76, open) * pop, false, &node.ability, fired * open, k.max(0.4) * self.lum(&Thing::Tile(a.unit.clone(), n as i32)));
            }
            // The numbers left on the steps, then the live one.
            for k in 0..=now {
                let e = &self.w.b.events[steps[k]];
                let c = self.w.cues[steps[k]];
                let (ea, ec) = (e.a.unwrap_or(0), e.c.unwrap_or(1));
                let live = k == now;
                let lum = self.lum(&Thing::Tile(a.unit.clone(), k as i32 - 1)) * open;
                let col = self.rgb(steps[k]);
                let home = self.digits(&a.unit, k as i32 - 1);
                let small = g.row * 0.46;
                let total = (ea * ec).max(1);
                let big = small * (1.24 + 0.115 * (total as f32).ln()).min(2.2);
                if live && !landed(k) {
                    // Climbing from its parent, still the old number.
                    let par = if k == 1 { 0 } else { (u.nodes[k - 1].parent + 1) as usize };
                    let pe = &self.w.b.events[steps[par]];
                    let q = ramp(t, c.at, c.land - c.at);
                    let from = self.digits(&a.unit, par as i32 - 1);
                    let s = text(pe.a.unwrap(), pe.c.unwrap_or(1));
                    let y = if q < 0.25 { 5. * smooth(q / 0.25) } else { 0. };
                    let v = smooth(ramp(q, 0.2, 0.8));
                    let at = mixp(from, home, v * v) + vec2(0., y);
                    let gone = if fizz(k) { 1. - ramp(q, 0.5, 0.5) } else { 1. };
                    self.pen.trail(&[(from + vec2(18., 0.), 0.), (at + vec2(18., 0.), 0.5 * v)], 16., col);
                    self.pen.num(&s, at, Side::Left, big, Color32::WHITE, ICE, lum * gone, col, 1.1);
                    if fizz(k) {
                        self.crumble(at + vec2(30., 0.), q, col);
                    }
                    continue;
                }
                if fizz(k) {
                    self.crumble(home + vec2(30., 0.), 1. + t - c.land, col);
                    continue;
                }
                // The step stays empty until the live number has left it.
                let lum = if !live && !landed(now) && !fizz(now) && (u.nodes[now - 1].parent + 1) as usize == k {
                    lum * ramp(t, mix(self.w.cues[steps[now]].at, self.w.cues[steps[now]].land, 0.55), 0.1)
                } else {
                    lum
                };
                let age = t - if k == 0 { c.at } else { c.land };
                let next = steps.get(now).map_or(1., |&e| if live { 0. } else { ramp(t, self.w.cues[e].at, 0.16) });
                let hit = (1. - ramp(age, 0., 0.24)).powi(2);
                let size = if live { big } else { mix(big, small, if k + 1 == now { next } else { 1. }) } * (1. + 0.55 * hit);
                let calm = if live { 1. } else { 0.72 };
                let hi = Color32::WHITE;
                let lo = tint(col, Color32::WHITE, if live { 0.45 + 0.5 * hit } else { 0.4 });
                self.pen.num(&text(ea, ec), home, Side::Left, size, hi, lo, lum * calm * ramp(t, a.start, 0.14), col, if live { 1. + 1.4 * hit } else { 0.3 });
                if live && k > 0 {
                    let r = self.tile(&a.unit, k as i32 - 1);
                    let q = ramp(age, 0., 0.4);
                    self.pen.ring(r, g.row * (0.4 + 1.1 * out3(q)), 6. * (1. - q) + 1., col, 0.9 * (1. - q));
                    self.pen.glow(home + vec2(size * 0.7, 0.), size * 2.2, col, 0.22 + 0.4 * hit);
                }
            }
        }
    }
    fn crumble(&self, at: Pos2, q: f32, c: Color32) {
        for i in 0..14 {
            let h = |k: f32| hash(i as f32 * 3.1 + k);
            let d = vec2(h(1.) * 110. - 40., (h(2.) - 0.7) * 50. + 60. * (q - 0.5).max(0.).powi(2));
            let k = ramp(q, 0.45, 0.2) * (1. - ramp(q, 0.9, 0.7));
            self.pen.glow(at + d * (q - 0.4).max(0.), 9., c, 0.7 * k);
        }
    }

    /// Effects leave the ladder and carry their number to whoever they touch.
    fn flights(&self) {
        let g = self.g;
        let t = self.t;
        for (i, e) in self.w.b.events.iter().enumerate() {
            let c = self.w.cues[i];
            if t < c.at || t > c.arrive + 0.5 {
                continue;
            }
            let unit = e.unit.as_deref().unwrap_or("");
            match e.kind.as_str() {
                "strike" => {
                    let u = ramp(t, c.land, c.arrive - c.land);
                    let from = self.feet(unit);
                    let foe = e.more["target"].as_str().unwrap();
                    let to = self.doom_at(foe);
                    let side = (to.x - from.x).signum();
                    let m = pos2(mix(from.x, to.x, 0.75), from.y + if side > 0. { 10. } else { -240. }) + vec2(side * 30., 0.);
                    self.carry(from, m, to, u, 1, EMBER, &e.a.unwrap().to_string(), g.row * 0.6, (t - c.arrive) / 0.4);
                    if t > c.land {
                        let k = 1. - ramp(t, c.land, 0.3);
                        self.pen.glow(self.budget_at(), 130., EMBER, 0.35 * k);
                    }
                }
                "bomb" => {
                    let from = self.feet(unit);
                    let col = bright(ability_rgb("bomb"));
                    let q = ramp(t, c.at, 0.35);
                    self.pen.ring(from, g.r * (0.4 + 2.6 * out3(q)), 14. * (1. - q) + 1., col, 1. - q);
                    self.pen.glow(from, g.r * 3., col, 0.9 * (1. - q));
                    for to in e.more["targets"].as_array().unwrap() {
                        let to = self.doom_at(to.as_str().unwrap());
                        let u = ramp(t, c.at + 0.08, c.arrive - c.at - 0.08);
                        let m = mixp(from, to, 0.4) - vec2(0., 160.);
                        self.carry(from, m, to, smooth(u), 1, col, &e.more["n"].to_string(), g.row * 0.62, (t - c.arrive) / 0.4);
                    }
                }
                "node" => {
                    let ability = e.more["ability"].as_str().unwrap();
                    let k = e.more["node"].as_i64().unwrap() as i32;
                    let col = self.rgb(i);
                    let go = mix(c.land, c.arrive, 0.22);
                    if t < go {
                        continue;
                    }
                    let u = ramp(t, go, c.arrive - go);
                    let u = u * u * (1.6 - 0.6 * u);
                    let from = self.digits(unit, k) + vec2(g.row * 0.5, 0.);
                    for h in e.more["targets"].as_array().unwrap() {
                        let to_id = h["unit"].as_str().unwrap();
                        let late = (t - c.arrive) / 0.4;
                        if h.get("damage").is_some() {
                            let to = self.doom_at(to_id);
                            let m = mixp(from, to, 0.35) - vec2(0., 90. + 0.1 * (to.x - from.x).abs());
                            let (a, n) = (e.a.unwrap(), h["c"].as_i64().unwrap());
                            self.carry(from, m, to, u, n, col, &text(a, n), g.row * 0.62, late);
                        } else {
                            let to = self.feet(to_id);
                            let m = mixp(from, to, 0.5) - vec2(0., 70. + 0.18 * (to.x - from.x).abs());
                            let n = ["shield", "heal", "vitality", "strength", "plague", "bomb", "summon"].iter().find_map(|k| h.get(*k)).map_or(String::new(), |v| v.to_string());
                            self.gift(from, m, to, u, ability, col, &n, late);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn carry(&self, a: Pos2, m: Pos2, b: Pos2, u: f32, n: i64, c: Color32, s: &str, size: f32, late: f32) {
        self.pen.volley(a, m, b, if u < 1. { u } else { 1. + late.max(0.) * 0.35 }, n, c, 0.9);
        if u < 1. && u > 0. {
            let grow = 1. + 0.35 * u;
            self.pen.num(s, bez(a, m, b, u), Side::Mid, size * grow, Color32::WHITE, tint(c, Color32::WHITE, 0.4), ramp(u, 0.12, 0.2) * (1. - ramp(u, 0.7, 0.16)), c, 1.2);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn gift(&self, a: Pos2, m: Pos2, b: Pos2, u: f32, key: &str, c: Color32, n: &str, late: f32) {
        let g = self.g;
        self.pen.volley(a, m, b, if u < 1. { u } else { 1. + late.max(0.) * 0.35 }, 1, c, 1.);
        let size = g.row * 0.62;
        if u > 0. && u < 1. {
            let at = bez(a, m, b, u);
            let k = ramp(u, 0.1, 0.2);
            let w = if n.is_empty() { 0. } else { self.pen.width(n, size) };
            self.pen.icon(false, key, at - vec2(w * 0.5, 0.), size * 0.95, fade(c, k));
            self.pen.num(n, at + vec2(size * 0.55 - w * 0.5, 0.), Side::Left, size, Color32::WHITE, tint(c, Color32::WHITE, 0.4), k, c, 1.);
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
            let slam = self.w.slams.iter().find(|s| t < s.impact).unwrap();
            let hold = ramp(t, slam.hold, slam.impact - 0.14 - slam.hold);
            let drop = ramp(t, slam.impact - 0.14, 0.14);
            let (at, feet) = (self.doom_at(id), self.feet(id));
            let k = (0.2 + 0.4 * hold) * self.lum(&Thing::Doom(id.clone())) * (1. - drop);
            let head = pos2(at.x, at.y + doom_size(v as i64) * 0.5);
            self.pen.trail(&[(head, k * 0.4), (mixp(head, feet, 0.6), k), (feet - vec2(0., self.g.r), k * 1.4)], 3. + force(v as i64) * 0.5, HOT);
        }
    }

    fn dooms(&self) {
        let t = self.t;
        for (id, d) in &self.w.dooms {
            let life = &self.w.lives[id];
            let (v, age) = d.total.now(t);
            let me = Thing::Doom(id.clone());
            let lum = self.lum(&me);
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
            if let Some((x, how, twice)) = d.adds.iter().rev().find(|a| a.0 <= t).filter(|a| v > 0. && a.1 != v.to_string()) {
                let q = (t - x) / 0.6;
                if (0.0..1.).contains(&q) {
                    let at = self.doom_at(id);
                    let c = if *twice { EYE } else { ICE };
                    if *twice {
                        self.pen.ring(at, 60. + 190. * out3(q), 10. * (1. - q) + 1., EYE, 1. - q);
                    }
                    let h = doom_size(v.max(1.) as i64) * 0.5;
                    self.pen.num(how, at + vec2(0., h + 12. + 10. * out3(q)), Side::Mid, 31., c, c, 1. - q.powi(4), c, 0.7);
                }
            }
            if v <= 0. {
                continue;
            }
            let v = v as i64;
            let slam = self.w.slams.iter().find(|s| t < s.impact).unwrap();
            let mut at = self.doom_at(id);
            let hit = (1. - ramp(age, 0., 0.26)).powi(2);
            let mut size = doom_size(v) * (1. + if v > 99 { 0.17 } else { 0.4 } * hit * if age > 50. { 0. } else { 1. });
            let feet = self.feet(id);
            let hold = ramp(t, slam.hold, slam.impact - 0.14 - slam.hold);
            let drop = ramp(t, slam.impact - 0.14, 0.14);
            at.y += 4. * (t * 1.7 + feet.x).sin() * (1. - hold);
            // Gather, shiver, fall.
            at.y -= 16. * smooth(hold) * (1. - drop);
            let sh = force(v) * 0.32 * hold * (1. - drop);
            at += vec2((t * 97.).sin(), (t * 113.).cos()) * sh;
            size *= 1. + if v > 2000 { 0.26 } else { 0.07 } * smooth(hold);
            if drop > 0. {
                let to = pos2(at.x, feet.y);
                let q = drop.powi(3);
                let tail = mixp(at, to, (q - 0.45).max(0.));
                at = mixp(at, to, q);
                self.pen.trail(&[(tail, 0.), (at, 0.8)], size * 0.8, HOT);
            }
            self.pen.glow(at, size * 1.9, HOT, (0.2 + 0.25 * hit + 0.3 * hold) * lum);
            let hot = 0.45 + 0.55 * hit.max(hold);
            self.pen.num(&v.to_string(), at, Side::Mid, size, Color32::WHITE, tint(HOT, Color32::WHITE, (hot - 0.45) * 0.8), lum, HOT, 1. + hit + hold);
        }
    }

    fn impacts(&self) {
        let t = self.t;
        let g = self.g;
        for s in &self.w.slams {
            let age = t - s.impact;
            if !(0.0..1.6).contains(&age) {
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
                if h.soak > 0 {
                    self.sparks(at, 22, 330., age, 0.6, PINK, 7.);
                }
                // The number bites, then bursts.
                let stay = Self::stay(h);
                let q = ramp(age, stay, 0.26);
                let k = 1. - q;
                let size = doom_size(h.total) * (if h.total > 2000 { 1.36 } else if s.top > 99 && s.hits.len() > 1 { 1.04 } else { 1.55 } - 0.1 * ramp(age, 0., stay) + if s.top > 99 && s.hits.len() > 1 { 0.12 } else { 0.5 } * out3(q));
                self.pen.num(&h.total.to_string(), self.hold_in(pos2(self.doom_at(&h.unit).x, at.y), size, h.total), Side::Mid, size, Color32::WHITE, tint(Color32::WHITE, c, 0.7 * ramp(age, 0.03, stay)), k * k, c, 2. * k);
            }
            if white > 0.01 {
                let h = s.hits.iter().max_by_key(|h| h.total).unwrap();
                self.pen.glow(self.feet(&h.unit), 1100., Color32::from_rgb(255, 120, 78), white);
            }
        }
        for l in self.w.lives.iter() {
            if let Some(d) = l.1.dead {
                let c = bright(look_rgb(&self.w.b.unit(l.0).look));
                let at = self.feet(l.0);
                self.sparks(at, 46, 190., t - d, 0.95, c, d);
                let q = (t - d) / 0.6;
                if (0.0..1.).contains(&q) {
                    self.pen.ring(at, g.r * (1.1 + 0.7 * out3(q)), 5. * (1. - q) + 1., c, 1. - q);
                }
            }
        }
        // The survivors breathe out.
        let end = self.w.cues.last().unwrap().at;
        if t > end {
            for (id, l) in &self.w.lives {
                if l.dead.is_none() {
                    let q = ramp(t, end + 0.1, 1.);
                    let at = self.feet(id);
                    self.pen.ring(at, g.r * (1.1 + 1.6 * out3(q)), 7. * (1. - q) + 1., bright(look_rgb(&self.w.b.unit(id).look)), 0.9 * (1. - q));
                    self.pen.glow(at, g.r * 2.6, bright(look_rgb(&self.w.b.unit(id).look)), 0.3 * smooth(q));
                }
            }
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
    fn stay(h: &Hit) -> f32 {
        0.1 + 0.022 * force(h.total) + if h.total > 2000 { 0.45 } else if h.total > 500 { 0.12 } else { 0. }
    }
    /// 0 where a landed number covers the line of stats, 1 elsewhere.
    fn clear(&self, x: f32) -> f32 {
        let mut k = 1f32;
        for s in &self.w.slams {
            let age = self.t - s.impact;
            for h in s.hits.iter().filter(|h| h.total > 99) {
                let until = Self::stay(h) + 0.12;
                if age > -0.05 && age < until + 0.15 {
                    let half = doom_size(h.total) * if h.total > 2000 { 0.41 } else { 0.34 } * h.total.to_string().len() as f32 + 22.;
                    let mid = self.hold_in(pos2(self.doom_at(&h.unit).x, 0.), doom_size(h.total), h.total).x;
                    if (x - mid).abs() < half {
                        k = k.min(ramp(age, until, 0.15));
                    }
                }
            }
        }
        k
    }
    /// Keeps a number that lands near the edge on screen.
    fn hold_in(&self, at: Pos2, size: f32, v: i64) -> Pos2 {
        let half = size * 0.3 * v.to_string().len() as f32 + 14.;
        pos2(at.x.clamp(half, W - half), at.y.min(712. - size * 0.4))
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
        // Cursor path: in, click, look, look, click, out.
        let mut path = vec![(-1.2, pos2(center.x + 250., 760.)), (-0.25, center + vec2(4., 6.))];
        for b in &st.beats {
            let p = self.grip(&b.thing);
            path.push((b.from - 0.6, path.last().unwrap().1));
            path.push((b.from - 0.02, p));
            path.push((b.to, p + vec2(5., 3.)));
        }
        path.push((out - 0.05, center + vec2(4., 6.)));
        path.push((out + 0.18, center + vec2(4., 6.)));
        path.push((out + 1., pos2(center.x + 190., 770.)));
        let i = path.partition_point(|p| p.0 <= at).clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let u = smooth(ramp(at, a.0, b.0 - a.0));
        let mid = mixp(a.1, b.1, 0.5) + (b.1 - a.1).rot90() * 0.09;
        let p = bez(a.1, mid, b.1, u);
        for click in [0., out] {
            let q = (at - click) / 0.45;
            if (0.0..1.).contains(&q) {
                self.pen.ring(center, 20. + 90. * out3(q), 7. * (1. - q) + 1., Color32::WHITE, 1. - q);
            }
        }
        let press = [0., out].iter().map(|c| 1. - ((at - c).abs() / 0.1).min(1.)).fold(0., f32::max);
        self.cursor(p, 1. - 0.16 * press);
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
            _ => vec2(g.cell * 0.12, g.cell * 0.14),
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
            _ => self.corners(Rect::from_center_size(at, Vec2::splat(g.row * 0.96 * snap)), k),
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
        // Rows of: icon (trigger?, key), text, colour, right-hand number.
        type Line = (bool, String, String, Color32, String);
        let mut rows: Vec<Line> = vec![];
        let spot = self.place(&b.thing);
        let mut anchor = spot;
        match &b.card {
            Card::Ability(e) => {
                let e = &evs[*e];
                let ab = e.more["ability"].as_str().unwrap();
                rows.push((false, ab.into(), does(ab, e.a.unwrap(), e.c.unwrap()), bright(ability_rgb(ab)), String::new()));
                for h in e.more["targets"].as_array().unwrap() {
                    let to = self.feet(h["unit"].as_str().unwrap());
                    self.path(spot + vec2(self.g.row * 1.9, self.g.row * 0.3), to, 30., age, bright(ability_rgb(ab)), k);
                }
                anchor = spot + vec2(self.g.row * 1.45, 0.);
            }
            Card::Woken(q) => {
                let e = &evs[*q];
                let key = e.more["trigger"].as_str().unwrap();
                rows.push((true, key.into(), when(key), ICE, String::new()));
                // Back through the cause: trigger, each ability up to it, then here.
                let why = &evs[e.cause.unwrap()];
                let who = why.unit.clone().unwrap();
                let mut chain = vec![];
                let mut n = why.more["node"].as_i64().unwrap() as i32;
                while n >= 0 {
                    chain.push(n);
                    n = self.w.b.unit(&who).nodes[n as usize].parent;
                }
                chain.push(-1);
                chain.reverse();
                let act = self.w.acts.iter().rev().find(|a| a.unit == who && a.nodes.contains(&e.cause.unwrap())).unwrap();
                let mut last: Option<Pos2> = None;
                for (i, n) in chain.iter().enumerate() {
                    let p = self.tile(&who, *n);
                    let ev = &evs[if *n < 0 { act.trig } else { act.nodes[*n as usize] }];
                    let kk = k * ramp(age, 0.12 + i as f32 * 0.16, 0.14);
                    self.pen.num(&text(ev.a.unwrap(), ev.c.unwrap()), p - vec2(self.g.cell * 0.52, 0.), Side::Right, self.g.cell * 0.6, Color32::WHITE, ICE, kk, ICE, 1.);
                    last = Some(p);
                }
                if let Some(p) = last {
                    self.path(p, spot, 90., age, PINK, k * ramp(age, 0.4, 0.2));
                }
                anchor = spot;
            }
            Card::Doom(u) => {
                let slam = evs.iter().enumerate().find(|(i, e)| e.kind == "slam" && self.w.cues[*i].arrive > self.t).unwrap().1;
                let hit = slam.more["hits"].as_array().unwrap().iter().find(|h| h["unit"] == u.as_str()).unwrap();
                for p in hit["parts"].as_array().unwrap() {
                    let (a, c) = (p["a"].as_i64().unwrap(), p["c"].as_i64().unwrap());
                    let src = p["src"].as_str().unwrap_or("");
                    let (trig, key) = match p["node"].as_i64() {
                        Some(n) => (false, self.w.b.unit(src).nodes[n as usize].ability.clone()),
                        None => (true, "strike".to_string()),
                    };
                    let col = if trig { ICE } else { bright(ability_rgb(&key)) };
                    rows.push((trig, key, text(a, c), col, (a * c).to_string()));
                }
                let mut seen: Vec<&str> = vec![];
                for p in hit["parts"].as_array().unwrap() {
                    let src = p["src"].as_str().unwrap_or("");
                    if !seen.contains(&src) {
                        seen.push(src);
                        self.path(self.feet(src) - vec2(0., self.g.r), spot + vec2(-40., 60.), 40., age + seen.len() as f32 * 0.3, HOT, k * 0.8);
                    }
                }
            }
            Card::Unit(u) => {
                let unit = self.w.b.unit(u);
                let trig = unit.trigger.clone().unwrap();
                rows.push((true, trig.clone(), when(&trig), Color32::WHITE, String::new()));
                let act = self.w.acts.iter().rev().find(|a| a.unit == *u && a.start < self.t).unwrap();
                for e in &act.nodes {
                    let e = &evs[*e];
                    let ab = e.more["ability"].as_str().unwrap();
                    rows.push((false, ab.into(), does(ab, e.a.unwrap(), e.c.unwrap()), bright(ability_rgb(ab)), String::new()));
                }
            }
        }
        let size = 25.;
        let step = 43.;
        let right = rows.iter().map(|r| self.pen.width(&r.4, size)).fold(0., f32::max);
        let wide = rows.iter().map(|r| self.pen.width(&r.2, size)).fold(0., f32::max) + 66. + if right > 0. { right + 34. } else { 10. };
        let tall = rows.len() as f32 * step + 14.;
        let min = match &b.card {
            Card::Ability(_) => pos2(anchor.x, anchor.y - tall * 0.5),
            Card::Woken(_) => pos2(anchor.x - wide * 0.5, anchor.y - self.g.cell * 2.05 - tall),
            Card::Doom(_) => pos2(anchor.x + doom_size(331) * 1.05, 34.),
            Card::Unit(_) => pos2(anchor.x - wide - self.g.r * 1.9, anchor.y - tall + 40.),
        };
        let min = pos2(min.x.clamp(16., W - wide - 16.), min.y.clamp(14., 706. - tall));
        let slide = vec2(0., 10. * (1. - out3(age / 0.2)));
        let r = Rect::from_min_size(min + slide, vec2(wide, tall));
        self.pen.shade(r, 26., 0.6 * k);
        self.pen.plate(r, 9., fade(Color32::from_rgb(11, 13, 24), 0.97 * k), fade(ICE, 0.5 * k), 1.3);
        for (i, (trig, key, line, c, end)) in rows.iter().enumerate() {
            let k = k * ramp(age, 0.05 + i as f32 * 0.09, 0.12);
            let y = r.top() + 7. + step * (i as f32 + 0.5);
            self.pen.icon(*trig, key, pos2(r.left() + 28., y), 30., fade(*c, k));
            self.pen.num(line, pos2(r.left() + 53., y), Side::Left, size, Color32::WHITE, Color32::WHITE, k, ICE, 0.);
            if !end.is_empty() {
                self.pen.num(end, pos2(r.right() - 14., y), Side::Right, size, EMBER, EMBER, k, HOT, 0.4);
            }
        }
    }
}
/// Family colours, lifted so they glow on black.
fn bright(c: [u8; 3]) -> Color32 {
    tint(color(c), Color32::WHITE, 0.16)
}
