//! Draws a snapshot of the table. One rule carries it: a taut thread always runs from the thing in the hand
//! to where it lands if you let go, and the dots crease along it. A second one answers whom an ability touches:
//! a line to that very portrait, in the colour of its side, with the same mark everywhere.
use super::film::*;
use super::kit::*;
use super::marks::*;
use super::pen::*;
use super::rules::{Arrow, ShopUnit};
use super::score::*;
use super::table::{Held, Unit, *};
use bevy_egui::egui::{emath::Rot2, *};
use std::f32::consts::{PI, TAU};

/// A weight in the field: where, how strongly it draws dots in, how far. Below zero it pushes.
struct Well(Pos2, f32, f32);

/// Every portrait moves at its own moment, and keeps it when it goes into the fight.
pub fn clock_of(id: &str) -> f32 {
    3. * hash(id.bytes().fold(0., |a, b| a * 1.7 % 91. + b as f32))
}
pub fn draw_table(tb: &Table, s: &mut Stage, level: i64) {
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
        let k = 1. - smooth(ramp(tb.t, f + 1.6, 0.4));
        cam.shift *= k;
        cam.zoom = 1. + (cam.zoom - 1.) * k;
    }
    let pen = Pen { cam, s, seen: Default::default(), solid: Default::default(), flying: Default::default() };
    pen.warm();
    let mut look = Look { tb, b: tb.b, t: tb.t, pen, level };
    look.draw();
    look.pen.check(tb.t);
}

struct Look<'a, 'b, 'c> {
    tb: &'a Table,
    b: Board,
    t: f32,
    pen: Pen<'b, 'c>,
    level: i64,
}
/// One line of a hover card. Triggers and abilities look the same.
struct Entry {
    icon: String,
    trigger: bool,
    ink: Color32,
    line: Vec<(String, Color32)>,
    level: i64,
}
fn mark_y(size: f32) -> f32 {
    size * 0.5 + 21. * (size / 64.).min(1.)
}
fn way(d: &str) -> Vec2 {
    match d {
        "U" => vec2(0., -1.),
        "R" => vec2(1., 0.),
        "D" => vec2(0., 1.),
        _ => vec2(-1., 0.),
    }
}
const GREY: Color32 = Color32::from_rgb(168, 176, 200);

impl Look<'_, '_, '_> {
    fn draw(&mut self) {
        let tb = self.tb;
        let g = self.b.g;
        backdrop(&self.pen, &g, self.t, 1., 1. - tb.shop);
        self.field();
        floor(&self.pen, &g, 1., &|x| tb.floor_at(x));
        self.omens();
        self.goals();
        self.buttons();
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
        self.strand();
        self.whirl(true);
        self.places();
        self.touching();
        self.probe();
        self.sealing();
        self.card();
        if tb.fight.is_none_or(|f| self.t < f + 1.4) {
            let press = if tb.hand.down { 0.84 } else { 1. };
            self.pen.cam = Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO };
            cursor(&self.pen, tb.hand.at, press);
        }
    }

    fn heart(&self, u: &Unit) -> Pos2 {
        u.at.x + self.b.middle(&u.data).0 + self.tb.loft(u)
    }
    fn wells(&self) -> Vec<Well> {
        let tb = self.tb;
        let mut all = vec![];
        for u in tb.units.iter().filter(|u| u.well.abs() > 0.01) {
            let m = u.mass().sqrt();
            if tb.held_unit() == Some(&u.id) {
                all.push(Well(u.at.x, 0.76 * u.well, 146. + 84. * m));
            } else {
                all.push(Well(self.heart(u), 0.62 * u.well, 90. + 60. * m));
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
                    Aim::Fuse(into) => tb.unit(into)?.at.x,
                    _ => match u.home {
                        Home::Row(_) => tb.places().into_iter().find(|p| p.0 == *id)?.1,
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
                    _ if key == "r" => u.at.x + self.b.seat(false),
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
            // Near the floor they ride its dents.
            q.y += tb.floor_at(p.x) * (-((floor_y - p.y) / 90.).powi(2)).exp();
            (q - p, lit)
        };
        let waves: Vec<Ripple> = tb.waves.iter().filter(|w| self.t - w.t < 1.3).map(|w| {
            let age = (self.t - w.t) / 1.3;
            // Still water by the time the fight takes over.
            let calm = 1. - tb.fight.map_or(0., |f| smooth(ramp(self.t, f + 1.55, 0.5)));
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

    /// Where the enemy will stand: three empty rings, the front one nearest.
    fn omens(&self) {
        let k = self.tb.omen * self.tb.shop;
        if k < 0.01 {
            return;
        }
        for i in 0..3 {
            let at = self.b.offer(i);
            let r = self.b.g.r * 1.1;
            let k = k * [0.55, 0.4, 0.32][i];
            for j in 0..16 {
                let a = j as f32 / 16. + self.t * 0.008;
                self.pen.arc(at, r, 2.6, a, a + 0.036, RIGHT, k);
            }
            self.pen.glow(at, r * 1.6, RIGHT, 0.06 * k);
        }
    }
    /// Where it lands: a waiting ring in the floor, gold around whoever could take it, and the thread.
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
        let full = tb.row().len() >= MOST && tb.held_unit().and_then(|h| tb.unit(h)).is_some_and(|u| !u.row());
        let ask = tb.units.iter().filter(|u| tb.held_unit() == Some(&u.id)).map(|u| u.well.abs()).fold(0., f32::max) * (1. - tb.slot_k) * if matches!(tb.aim, Aim::Fuse(_)) || full { 0.2 } else { 1. };
        if ask > 0.02 {
            let y = self.b.floor_y();
            let line: Vec<_> = (0..=30).map(|i| {
                let u = i as f32 / 30.;
                let x = mix(20., W * 0.5 - g.gap * 0.6, u);
                (pos2(x, y + tb.floor_at(x)), ask * 0.6 * (1. - (2. * u - 1.).powi(4)) * (0.8 + 0.2 * (self.t * 5. - u * 9.).sin()))
            }).collect();
            self.pen.trail(&line, 3.4, LEFT);
            self.pen.trail(&line.iter().map(|p| (p.0 + vec2(0., 7.), p.1 * 0.3)).collect::<Vec<_>>(), 20., LEFT);
        }
        for u in tb.units.iter().filter(|u| u.open > 0.02 || u.caught > 0.02) {
            let (mut mid, mut r) = (self.b.middle(&u.data).0, self.b.halo(&u.data));
            if let (Aim::Fuse(_), Some(j)) = (&tb.aim, &tb.joined) {
                let q = smooth(u.caught);
                mid += (self.b.middle(&j[0]).0 - mid) * q;
                r = mix(r, self.b.halo(&j[0]), q);
            }
            // On the ground it is an offer, among the stars a call.
            let up = mix(0.62, 1., self.sky());
            let other = if matches!(&tb.aim, Aim::Fuse(x) if *x != u.id) { 0.25 } else { 1. };
            invite(&self.pen, u.at.x + mid, r + 1.6 * (self.t * 3. + u.at.x.x).sin(), self.t, smooth(u.caught), u.open.max(u.caught) * up * other);
        }
        self.repel();
        let Some((a, b, own)) = self.lead() else { return };
        let len = (b - a).length();
        let k = ramp(self.t, tb.grabbed + 0.05, 0.2) * ramp(len, 26., 60.);
        if k <= 0. {
            return;
        }
        let c = tint(ICE, LEFT, own);
        if matches!(tb.aim, Aim::Home | Aim::Shun(_)) {
            // Let go here and it flies back.
            let r = if tb.held_unit().is_some() { g.r * 1.1 } else { g.rest * 0.42 };
            self.pen.ring(b, r, 2.2, c, 0.4 * k);
        }
        // Plucked when the destination changes, then it hums itself still.
        let age = self.t - tb.aimed;
        let side = (b - a).normalized().rot90();
        let sway = (len * 0.09).min(34.) * (-age * 5.).exp() * (age * 34.).cos();
        let thin = (190. / len.max(60.)).clamp(0.35, 1.2);
        let line: Vec<_> = (0..=28).map(|i| {
            let u = i as f32 / 28.;
            (mixp(a, b, u) + side * sway * (u * PI).sin(), k * 0.62)
        }).collect();
        self.pen.trail(&line, 1.6 + 3. * thin, c);
        self.pen.trail(&line.iter().map(|p| (p.0, p.1 * 0.25)).collect::<Vec<_>>(), 12., c);
        // The pull runs along it, towards where it lands.
        for j in 0..3 {
            let u = (self.t * 1.15 + j as f32 / 3.).fract();
            let p = mixp(a, b, u) + side * sway * (u * PI).sin();
            self.pen.glow(p, 13., Color32::WHITE, 0.8 * k * (u * PI).sin());
        }
    }
    /// Two of one colour: the field between them bulges and holds them apart.
    fn repel(&self) {
        let tb = self.tb;
        let Some(me) = tb.held_unit().and_then(|h| tb.unit(h)) else { return };
        for u in tb.units.iter().filter(|u| u.shun > 0.02 && u.id != me.id) {
            let Some(shared) = u.data.colors.iter().find(|c| me.data.colors.contains(c)) else { continue };
            let c = bright(house_rgb(shared));
            let (a, b) = (self.heart(u), me.at.x);
            let d = (b - a).normalized();
            let at = (d.angle() / TAU + 0.25).rem_euclid(1.);
            let r0 = self.b.halo(&u.data);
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
            for (x, z) in [(u.at.x, 1.), (b, me.size.x)] {
                self.pen.ring(x, self.b.g.r * z * 1.02, 9., c, 0.5 * u.shun * (0.7 + 0.3 * (self.t * 14.).sin()));
            }
        }
    }
    /// 0 when the hand carries along the ground, 1 among the stars.
    fn sky(&self) -> f32 {
        smooth(ramp(self.b.g.unit_y - 40. - self.tb.hand.at.y, 0., 90.))
    }

    fn buttons(&self) {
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
        let r = self.b.g.gap.min(100.) * 0.5;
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
        go_icon(&self.pen, at + vec2(12. * hit, 0.), 1. + 0.16 * on + 0.5 * hit, tint(tint(ICE, LEFT, 0.5), Color32::WHITE, on), (0.6 + 0.4 * on) * held * ready * (1. - gone));
        self.pen.glow(at, 70., LEFT, 0.22 * on + 0.8 * hit);
        if hit > 0. && tb.fight.is_some() {
            self.pen.ring(at, r + 150. * (1. - hit), 7. * hit + 1., Color32::WHITE, hit);
        }
        if gone > 0. {
            self.pen.num("0/10", at, Side::Mid, r * 1.4 / 2.4, tint(ICE, Color32::WHITE, 0.6), ICE, 0.95 * gone, ICE, 0.5);
        }
        // One pip for every fight won.
        let n = self.level.min(12);
        for i in 0..n {
            let p = at + vec2((i as f32 - (n - 1) as f32 * 0.5) * 9., r + 22.);
            self.pen.s.paint.circle_filled(self.pen.cam.at(p), 2.6, fade(GOLD, 0.8 * tb.shop));
        }
    }

    /// How brightly things rest: well lit in the shop, the battle's own light in the fight.
    fn rest(&self, fight: f32, shop: f32) -> f32 {
        mix(fight, shop, self.tb.shop)
    }
    fn shown(&self, u: &Unit) -> f32 {
        let born = if u.foe() { ramp(u.at.x.y, -160., 160.) } else { ramp(u.at.x.y, 60., 170.).max(ramp(self.t, u.born + 0.25, 0.1)) };
        born * u.gone.map_or(1., |g| 1. - ramp(self.t, g, 0.17))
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
        let fell = u.squash.x;
        let stretch = vec2(1. + 0.055 * fell, 1. - 0.065 * fell);
        let r = g.r * u.size.x;
        let lit = self.rest(0.62, 0.9).max(on(me)) * u.lum * show;
        let at = u.at.x + vec2(0., g.r * 0.065 * fell);
        self.pen.glow(at + vec2(18. * (t * 0.4 + at.x).sin(), 0.), 230., tint(color(look), team, 0.15), 0.04 * lit);
        self.pen.glow(at, r * 2.3, c, 0.03 * show + 0.14 * on(me));
        // Its light on the floor, fainter the higher it is.
        let up = (self.b.floor_y() - at.y - r * 1.1).max(0.);
        let foot = pos2(at.x, g.unit_y + g.r * 1.02 + self.tb.floor_at(at.x));
        self.pen.trail(&[(foot - vec2(g.r * 1.2, 0.), 0.), (foot, 0.1 * lit * (1. - ramp(up, 0., 200.))), (foot + vec2(g.r * 1.2, 0.), 0.)], 5., c);
        let rim = r * 1.1 * stretch.x.min(stretch.y).min(1.);
        self.pen.arc(at, rim, 2.6, 0., 1., team, 0.26 * lit);
        self.pen.arc(at, rim, 4.4, 0., 1., team, 1.05 * lit);
        if u.caught > 0.01 || me {
            self.pen.ring(at, rim, 12., team, 0.2 * u.caught.max(0.7 * on(me)));
        }
        let (layers, open) = self.layers(u);
        let looks: Vec<String> = layers.iter().map(|l| l.look.clone()).collect();
        house_ring(&self.pen, at, r * stretch.x.min(stretch.y).min(1.), &looks, open, 0.9 * lit);
        let mut b = Body::new(&u.id, &looks, at, r, t + if u.foe() { phase(&u.id) } else { clock_of(&u.id) });
        b.layers = layers;
        b.face = if u.foe() { -1. } else { 1. };
        b.stretch = stretch;
        b.turn = -u.tilt.x;
        b.alpha = lit;
        b.depth = depth;
        b.flash = 0.35 * (1. - ramp(t - u.p.hit, 0., 0.3)).powi(2) + 0.6 * (1. - ramp(t - u.sealed, 0., 0.3)).powi(2);
        self.pen.body(b);
        // Sealed: the two halves of the rim weld.
        let q = ramp(t, u.sealed, 0.6);
        if q < 1. {
            self.pen.ring(at, rim, 9. * (1. - q) + 2., Color32::WHITE, 1. - q);
            self.pen.ring(at, rim + 90. * out3(q), 6. * (1. - q) + 1., GOLD, 1. - q);
            self.pen.glow(at, r * 2.6, GOLD, 0.7 * (1. - q));
        }
        // Power and HP.
        let k = self.rest(0.62, 0.95).max(on(me)) * u.lum * show;
        let plus = if let (true, Aim::Fuse(_)) = (me, &self.tb.aim) { ramp(t, self.tb.aimed, 0.15) } else { 0. };
        for (s, c) in [(&u.p, GOLD), (&u.hp, LIFE)] {
            self.stat(s, c, mix(g.stat * mix(0.45, 1., u.size.x), g.stat * 0.68, plus), k * (1. - 0.25 * plus), plus > 0.5);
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
        let caught = me && matches!(tb.aim, Aim::Fuse(_));
        let hover = tb.looks().filter(|h| h.unit == u.id);
        let now = tb.shown(u);
        let part = tb.held_tile(&u.id);
        // Links: an elastic from each ability to what comes before it.
        if !caught {
            for n in &now.nodes {
                let Some(x) = u.tile(&n.key) else { continue };
                let from = if n.parent < 0 { "t" } else { now.nodes[n.parent as usize].key.as_str() };
                let Some(p) = u.tile(from) else { continue };
                if x.loose && !matches!(tb.aim, Aim::Put(_)) {
                    continue;
                }
                self.elastic(p, x, bright(ability_rgb(&x.icon)), k * (1. - 0.6 * star));
            }
        } else if let (Aim::Fuse(into), Some(j)) = (&tb.aim, &tb.joined) {
            // The visitor's stars, already tied to their new places, and still to the hand.
            if let Some(host) = tb.unit(into) {
                let q = ramp(t, tb.aimed + 0.12, 0.3);
                for n in &j[0].nodes {
                    let Some(x) = u.tile(&n.key) else { continue };
                    self.pen.line(u.at.x, x.at.x, 1.8, team, 0.3);
                    let from = if n.parent < 0 { "t" } else { j[0].nodes[n.parent as usize].key.as_str() };
                    let Some(p) = host.tile(from).filter(|_| from == "t" || u.tile(from).is_none()).or(u.tile(from)) else { continue };
                    self.elastic(p, x, bright(ability_rgb(&x.icon)), 1.5 * q);
                    self.pen.glow(mixp(p.at.x, x.at.x, 0.5), 34., Color32::WHITE, 0.5 * q * (0.7 + 0.3 * (t * 12.).sin()));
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
            let fired = (x.heat * 0.9).max(if inside { 0.55 } else { 0. }).max(if seen { 0.3 } else { 0. });
            let kk = k * if rival && !seen && !inside { 0.75 + 0.15 * (t * 4.2).sin() } else { 1. };
            let c = if trigger { team } else { bright(ability_rgb(&x.icon)) };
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
            plate(&self.pen, x.at.x, x.size.x, trigger, &x.icon, (!trigger && !small).then_some(x.level), team, 0., kk);
            if f > 0.01 {
                let r = Rect::from_center_size(x.at.x, Vec2::splat(x.size.x));
                let round = if trigger { x.size.x * 0.5 } else { x.size.x * 0.24 };
                self.pen.plate(r, round, light(c, 0.3 * f * kk), fade(tint(c, Color32::WHITE, 0.5 * f), f * kk), 2.4);
                self.pen.glow(x.at.x, x.size.x * 1.5, c, 0.3 * f * kk);
                let up = if !trigger && !small { x.size.x * 0.06 } else { 0. };
                self.pen.icon(trigger, &x.icon, x.at.x - vec2(0., up), x.size.x * 0.7, light(Color32::WHITE, 0.6 * f * kk));
            }
            if caught || x.heat > 0.05 {
                self.pen.glow(x.at.x, x.size.x * 1.3, c, 0.16 + 0.3 * x.heat);
            }
            if seen {
                let r = Rect::from_center_size(x.at.x, Vec2::splat(x.size.x + 9.));
                self.pen.plate(r, if trigger { r.width() * 0.5 } else { r.width() * 0.26 }, Color32::TRANSPARENT, fade(Color32::WHITE, 0.85), 1.8);
            }
            // Whom it touches, always in the same corner.
            if let Some(n) = now.nodes.iter().find(|n| n.key == x.key).filter(|_| !trigger) {
                let from = if n.parent < 0 { "t" } else { now.nodes[n.parent as usize].key.as_str() };
                let asked = hover.is_some_and(|h| h.tile == from);
                let busy = seen || inside || asked;
                let z = x.size.x / 64.;
                let at = x.at.x - Vec2::splat(x.size.x * 0.46);
                let kk = kk * tb.shop * if small { 0.6 } else { 1. };
                let half = vec2(13.5, 9.) * z * if busy { 1.25 } else { 1. };
                self.pen.plate(Rect::from_center_size(at, half * 2.), 5. * z, fade(INK, 0.95 * kk), fade(side_ink(&n.side), kk * if busy { 0.95 } else { 0.35 }), 1.);
                who_mark(&self.pen, at, 0.92 * z * if busy { 1.25 } else { 1. }, &n.who, &n.side, kk * if busy { 1. } else { 0.7 });
            }
        }
        if star < 0.4 && !caught && !me && tb.shop > 0.02 {
            self.hints(u, now, k * (1. - star) * tb.shop);
        }
        // What its number will start as, where the number will be.
        let root = u.root();
        let swap = part == Some("r") && tb.aim == Aim::Swap;
        if star < 0.5 && !caught && !swap {
            let pop = (1. - ramp(t - u.mark, 0.12, 0.45)).powi(2) * ramp(t - u.mark, 0.0, 0.12);
            let pulse = if hover.is_some_and(|h| h.tile == "t") { 0.2 + 0.12 * (t * 6.).sin() } else { 0. };
            source_mark(&self.pen, root.at.x + vec2(0., mark_y(root.size.x)), (root.size.x / 64.).min(1.) * (1. + pulse + 0.8 * pop), source_of(&root.icon), k * (1. - star));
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

    /// Which directions exist: a small tooth on each open side, in the colour of whom it leads to.
    fn hints(&self, u: &Unit, now: &ShopUnit, k: f32) {
        let tb = self.tb;
        let own = tb.held_tile(&u.id).filter(|k| *k != "r").is_some_and(|k| u.tile(k).is_some_and(|t| t.loose));
        if own {
            return;
        }
        let look = tb.looks().filter(|h| h.unit == u.id);
        for a in &now.arrows {
            let key = if a.from == "trigger" { "t" } else { a.from.as_str() };
            let Some(x) = u.tile(key).filter(|x| x.burn.is_none()) else { continue };
            let d = way(&a.dir);
            let ask = look.filter(|h| h.tile == key).map_or(0., |h| ramp(self.t, h.since, 0.2));
            let c = side_ink(&a.side);
            let z = x.size.x / 64.;
            if a.child.is_none() && a.free {
                let p = x.at.x + d * (x.size.x * 0.5 + 3. * z);
                let mut m = epaint::Mesh::default();
                let kk = k * mix(0.42, 1., ask);
                for q in [p + d * 5.5 * z, p + d.rot90() * 4.6 * z, p - d.rot90() * 4.6 * z] {
                    m.colored_vertex(self.pen.cam.at(q), fade(c, kk));
                }
                m.add_triangle(0, 1, 2);
                self.pen.s.paint.add(Shape::mesh(m));
                if ask > 0. {
                    self.socket(x.at.x + d * self.b.g.rest * mix(0.8, 0.95, ask), a, 0.9, ask * k.max(0.6), false);
                }
            }
        }
    }
    /// An empty place and whom an ability would touch from there.
    fn socket(&self, at: Pos2, a: &Arrow, z: f32, k: f32, near: bool) {
        self.spot(at, &a.who, &a.side, z, k, near);
    }
    fn spot(&self, at: Pos2, who: &str, side: &str, z: f32, k: f32, near: bool) {
        let c = side_ink(side);
        let s = self.b.g.rest * 0.52 * z;
        let r = Rect::from_center_size(at, Vec2::splat(s));
        self.pen.plate(r, s * 0.24, fade(tint(INK, c, if near { 0.28 } else { 0.08 }), 0.85 * k), fade(c, k * if near { 1. } else { 0.55 }), if near { 2.4 } else { 1.4 });
        if near {
            self.pen.glow(at, s * 1.3, c, 0.35 * k);
        }
        who_mark(&self.pen, at, self.b.g.rest / 72. * 1.1 * z, who, side, k);
    }

    /// Every place the ability in the hand could go. What is not possible shows nothing.
    fn places(&self) {
        let tb = self.tb;
        let Some(Held::Tile(id, key, _)) = &tb.held else { return };
        let (Some(u), Some(l)) = (tb.unit(id), &tb.lift) else { return };
        let Some(me) = u.tile(key) else { return };
        let q = ramp(self.t, tb.grabbed + 0.08, 0.2);
        let aim = tb.place();
        for p in &l.places {
            let near = aim.is_some_and(|a| std::ptr::eq(a, p));
            let at = tb.place_at(u, p);
            if near || (at - me.at.x).length() < self.b.g.rest * 0.4 {
                continue;
            }
            let k = q * if aim.is_some() { 0.75 } else { 1. };
            if p.before {
                // In front of this one: it would move on and take its turn after.
                if aim.is_none() {
                    let c = side_ink(&p.side);
                    let r = Rect::from_center_size(at, Vec2::splat(self.b.g.rest * 0.98));
                    self.pen.plate(r, r.width() * 0.26, Color32::TRANSPARENT, fade(c, 0.55 * k), 1.6);
                }
                continue;
            }
            // A stub back to what it would hang on.
            let from = if p.parent == "t" { [0, 0] } else { l.bare.nodes.iter().position(|n| n.key == p.parent).map_or([0, 0], |i| l.bare.spots[i]) };
            let base = u.at.x + tb.loft(u) + self.b.cell(&u.data, from);
            let d = (at - base).normalized();
            self.pen.line(base + d * self.b.size() * 0.5, at - d * self.b.g.rest * 0.22, 2.4, side_ink(&p.side), 0.5 * k);
            self.spot(at, &p.who, &p.side, if p.lean == Vec2::ZERO { 1. } else { 0.74 }, k, false);
        }
    }

    /// Whom it touches, in the world: a line to that very portrait, or to where the enemy will stand.
    fn touching(&self) {
        let tb = self.tb;
        let t = self.t;
        if let Some(Held::Tile(id, key, _)) = &tb.held {
            let (Some(u), Some(p)) = (tb.unit(id), tb.place()) else { return };
            if let Some(x) = u.tile(key) {
                self.touch(u, x.at.x, &p.who, &p.side, ramp(t, tb.aimed, 0.18));
            }
            return;
        }
        let Some(h) = &tb.hover else { return };
        let Some(u) = tb.unit(&h.unit).filter(|u| u.row()) else { return };
        let k = ramp(t, h.since + 0.05, 0.25) * (1. - ramp(t, h.until + 0.05, 0.2));
        if let (Some(x), Some(n)) = (u.tile(&h.tile), u.data.nodes.iter().find(|n| n.key == h.tile)) {
            self.touch(u, x.at.x, &n.who, &n.side, k);
        }
    }
    fn touch(&self, u: &Unit, from: Pos2, who: &str, side: &str, k: f32) {
        if k < 0.02 {
            return;
        }
        let tb = self.tb;
        let t = self.t;
        let c = side_ink(side);
        let r = self.b.g.r;
        let mates: Vec<Pos2> = tb.row().iter().filter(|o| o.id != u.id).map(|o| o.at.x).collect();
        let foe = |i: usize| self.b.offer(i);
        // Ends, and which of them is certain.
        let ends: Vec<Pos2> = match (side, who) {
            (_, "self") => vec![u.at.x],
            ("foe", "front") => vec![foe(0)],
            ("foe", "enemy") => vec![foe(0), foe(1), foe(2)],
            ("foe", "other") => vec![foe(1)],
            ("foe", _) => vec![foe(if u.data.trigger == "strike" { 0 } else { 1 })],
            // Alone, an ally is itself.
            _ if mates.is_empty() => vec![u.at.x],
            _ => mates,
        };
        let any = ends.len() > 1;
        let lucky = (t * 1.7) as usize % ends.len();
        for (i, e) in ends.iter().enumerate() {
            let on = if any { if i == lucky { 0.95 } else { 0.42 } } else { 1. };
            let mine = (*e - u.at.x).length() < 2.;
            // Over everyone's heads, down onto the one it means.
            let out = if from.x >= u.at.x.x { 1. } else { -1. };
            let half = self.b.size() * 0.56;
            let (a, m, n, b) = if mine {
                let b = *e + vec2(out * 0.86, -0.72) * r;
                let a = from + vec2(out * half, 0.);
                (a, a + vec2(out * r * 0.75, 0.), b + vec2(out * r * 0.8, -r * 0.7), b)
            } else {
                let b = *e - vec2(0., r * 1.16);
                let a = from - vec2(0., half);
                let far = (b.x - a.x).abs();
                let top = (a.y - 40. - far * 0.1).max(46.);
                (a, pos2(mix(a.x, b.x, 0.12), top), pos2(b.x, top), b)
            };
            let pts: Vec<Pos2> = (0..=34).map(|i| super::ropes::cubic(a, m, n, b, i as f32 / 34.)).collect();
            // Dashes on their way: this is where it goes, not what holds together.
            let line: Vec<(Pos2, f32)> = pts.iter().enumerate().map(|(i, p)| {
                let wave = 0.5 + 0.5 * ((i as f32 / 34. * (pts[34] - pts[0]).length().max(120.) / 34. - t * 2.6) * TAU).sin();
                (*p, k * on * (0.25 + 0.85 * smooth(wave * 1.6 - 0.3)))
            }).collect();
            self.pen.trail(&line, 3.6, c);
            self.pen.trail(&line.iter().map(|p| (p.0, p.1 * 0.2)).collect::<Vec<_>>(), 13., c);
            let d = (pts[34] - pts[32]).normalized();
            let mut head = epaint::Mesh::default();
            for q in [b + d * 3., b - d * 11. + d.rot90() * 7.5, b - d * 11. - d.rot90() * 7.5] {
                head.colored_vertex(self.pen.cam.at(q), fade(tint(c, Color32::WHITE, 0.3), k * on));
            }
            head.add_triangle(0, 1, 2);
            self.pen.s.paint.add(Shape::mesh(head));
            // Taken into its sight.
            let rr = r * 1.24 + 1.5 * (t * 7.).sin();
            for j in 0..4 {
                let a = j as f32 / 4. + t * 0.05;
                self.pen.arc(*e, rr, 3.4, a, a + 0.14, c, k * on);
            }
            self.pen.glow(*e, r * 1.7, c, 0.16 * k * on);
            if side == "foe" {
                who_mark(&self.pen, *e, r / 72. * 2.1, who, side, k * mix(on, 1., 0.3));
            }
        }
    }

    /// Who wakes whom. Always there while it is true: soft at rest, bright when touched, slack when it breaks.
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
            let maybe = if r.link.maybe { 0.6 } else { 1. };
            let k = r.k * mix(0.9, 1., r.taut) * maybe * if limp { 1. } else { a.lum.clamp(0.75, 1.) };
            let total: f32 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum();
            let n = pts.len() as f32 - 1.;
            let line: Vec<(Pos2, f32)> = pts.iter().enumerate().map(|(i, p)| {
                let u = i as f32 / n;
                // Not certain: beads instead of a line.
                let bead = if r.link.maybe { smooth((0.5 + 0.5 * (u * total / 11. * TAU * 0.5).sin()) * 1.5 - 0.25) } else { 1. };
                (*p, k * bead * mix(0.62, 0.95, u))
            }).collect();
            let fine = if r.link.maybe { self.finer(&pts, total, k) } else { line };
            // A dark edge lifts it off whatever it passes.
            self.pen.s.paint.add(Shape::line(pts.iter().map(|p| self.pen.cam.at(*p)).collect(), Stroke::new(7., Color32::from_black_alpha((120. * k.min(1.)) as u8))));
            self.pen.trail(&fine, 3.4, c);
            self.pen.trail(&pts.iter().map(|p| (*p, 0.15 * k)).collect::<Vec<_>>(), 13., c);
            // Tied to the ability with a knot, hooked into the trigger with a point.
            self.pen.s.paint.circle_filled(self.pen.cam.at(pts[0]), 3.4, fade(c, 1.3 * k));
            if r.taut > 0.5 {
                let e = pts[30];
                let d = (e - pts[28]).normalized();
                let z = self.b.g.rest / 72.;
                let mut m = epaint::Mesh::default();
                for q in [e + d * 4., e - d * 9. * z.max(0.7) + d.rot90() * 6.5 * z.max(0.7), e - d * 9. * z.max(0.7) - d.rot90() * 6.5 * z.max(0.7)] {
                    m.colored_vertex(self.pen.cam.at(q), fade(tint(c, Color32::WHITE, 0.25), 1.4 * k));
                }
                m.add_triangle(0, 1, 2);
                self.pen.s.paint.add(Shape::mesh(m));
                // Light runs from the one that pulls to the one that wakes.
                let run = (t * (150. / total.max(60.)) + hash(total.floor() * 0.01)).fract();
                let bright = if r.k > 0.7 { 1. } else { 0.55 };
                if !self.looped(r) || r.k < 0.7 {
                    self.spark(&pts, run, c, k * bright * r.taut);
                }
                // Just tied.
                let new = 1. - ramp(t, r.tied + 0.2, 0.5);
                if new > 0. && new < 1. {
                    self.pen.trail(&pts.iter().map(|p| (*p, new * k)).collect::<Vec<_>>(), 5., Color32::WHITE);
                    self.pen.ring(e, 10. + 34. * (1. - new), 4. * new + 1., c, new * k);
                }
            }
        }
        if !limp {
            self.circles();
        }
    }
    fn finer(&self, pts: &[Pos2], total: f32, k: f32) -> Vec<(Pos2, f32)> {
        let mut out = vec![];
        let mut run = 0.;
        for w in pts.windows(2) {
            let l = (w[1] - w[0]).length();
            for i in 0..6 {
                let u = i as f32 / 6.;
                let s = (run + l * u) / 13.;
                out.push((mixp(w[0], w[1], u), k * mix(0.62, 0.95, (run / total.max(1.)).min(1.)) * smooth((0.5 + 0.5 * (s * TAU).sin()) * 1.7 - 0.35)));
            }
            run += l;
        }
        out
    }
    fn looped(&self, r: &super::ropes::Rope) -> bool {
        self.tb.ropes.iter().any(|o| o.link.from == r.link.to && o.link.to == r.link.from && o.taut > 0.5 && o.k > 0.4)
    }
    /// A loop: one light goes round and round through both.
    fn circles(&self) {
        let tb = self.tb;
        let t = self.t;
        for (i, a) in tb.ropes.iter().enumerate() {
            let Some(b) = tb.ropes.iter().skip(i + 1).find(|b| b.link.from == a.link.to && b.link.to == a.link.from) else { continue };
            let k = a.k.min(b.k) * a.taut.min(b.taut);
            if k < 0.7 || a.link.maybe || b.link.maybe {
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
            let run = t * 0.62 + 1.1 * (1. - new);
            for j in 0..2 {
                self.spark(&path, (run + j as f32 * 0.5).fract(), LEFT, (1.3 + 1.2 * new) * (k - 0.6) / 0.4);
            }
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

    /// The stat a trigger starts from, tied to its mark while you look at it or when it has just changed.
    fn strand(&self) {
        let tb = self.tb;
        for u in tb.units.iter().filter(|u| u.gone.is_none() && !u.foe()) {
            let from = match u.data.source.as_deref() {
                Some("power") => &u.p,
                Some("hp") => &u.hp,
                _ => continue,
            };
            let look = tb.hover.as_ref().filter(|h| h.unit == u.id && h.tile == "t").map_or(0., |h| ramp(self.t, h.since, 0.2) * (1. - ramp(self.t, h.until + 0.05, 0.2)));
            let age = self.t - u.mark;
            let k = look.max(ramp(age, 0.1, 0.15) * (1. - ramp(age, 1.1, 0.4)));
            if k < 0.01 {
                continue;
            }
            let c = if from.v == u.p.v && u.data.source.as_deref() == Some("power") { GOLD } else { LIFE };
            let root = u.root();
            let to = root.at.x + vec2(0., mark_y(root.size.x));
            let g = self.b.g;
            let side = (from.at.x.x - u.at.x.x).signum();
            // Around the portrait, along its rim.
            let mut pts = vec![from.at.x + vec2(side * 6., -18.)];
            let start = PI * 0.5 - side * PI * 0.17;
            let end = if side < 0. { PI * 1.36 } else { -PI * 0.36 };
            for i in 0..=18 {
                pts.push(u.at.x + Vec2::angled(mix(start, end, i as f32 / 18.)) * g.r * 1.17);
            }
            pts.push(to);
            let grow = if look > 0.5 { 1. } else { smooth(ramp(age, 0.1, 0.45)) };
            let n = ((pts.len() as f32 * grow) as usize).max(2);
            self.pen.trail(&pts[..n].iter().map(|p| (*p, 0.7 * k)).collect::<Vec<_>>(), 3., c);
            self.spark(&pts[..n], (self.t * 1.3).fract(), c, 0.8 * k);
        }
    }

    /// Doubling needs a next hit. The ability feels ahead along its chain: it finds one, or nothing.
    fn probe(&self) {
        let tb = self.tb;
        let t = self.t;
        for u in tb.units.iter().filter(|u| u.row()) {
            for x in u.tiles.iter().filter(|x| x.icon == "expose") {
                let hover = tb.hover.as_ref().filter(|h| h.unit == u.id && h.tile == x.key).map_or(0., |h| ramp(t, h.since + 0.1, 0.25) * (1. - ramp(t, h.until + 0.05, 0.2)));
                let held = tb.held_tile(&u.id) == Some(x.key.as_str());
                let ready = held && tb.place().is_some();
                let k = if ready { ramp(t, tb.aimed + 0.1, 0.25) } else if held || tb.merge.as_ref().is_some_and(|m| m.open.is_none()) { 0. } else { hover };
                if k < 0.01 {
                    continue;
                }
                let now = tb.shown(u);
                let me = now.nodes.iter().position(|n| n.key == x.key);
                let next = me.and_then(|i| now.nodes.iter().find(|n| n.parent == i as i32));
                if let Some(hit) = next.and_then(|n| u.tile(&n.key)) {
                    // Locked on.
                    let r = hit.size.x * 0.62;
                    let beat = 1. + 0.05 * (t * 8.).sin();
                    let q = Rect::from_center_size(hit.at.x, Vec2::splat(r * 2. * beat));
                    self.pen.plate(q, r * 0.5, Color32::TRANSPARENT, fade(EYE, k), 2.6);
                    self.pen.glow(hit.at.x, hit.size.x * 1.5, EYE, 0.35 * k);
                }
            }
        }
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
                let mut b = Body::new(&g.id, &g.data.looks, g.at.x, r, self.t + clock_of(&g.id));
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
                let end = if x.key == "r" { self.b.seat(false) } else { match goals.iter().find(|g| g.key == x.key) { Some(g) => g.off + self.tb.loft(u), None => continue } };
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

    /// An open fusion: the two triggers that trade places, and the one thing that ends it.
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
            let d = b - a;
            let near = tb.looks().is_some_and(|h| h.tile == "r");
            let kk = k * if near { 1. } else { 0.55 };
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
            let _ = d;
            if near {
                self.pen.ring(b, r.size.x * 0.62, 4., Color32::WHITE, 0.7 * k);
            }
        }
        let Some(at) = tb.seal_at() else { return };
        let r = self.b.g.rest * 0.4 * mix(0.6, 1., back(k));
        seal(&self.pen, at, r, t, m.near, nudge, k * if tb.held.is_some() { 0.3 } else { 1. });
        if nudge > 0. {
            // Not now: this one waits for you.
            self.pen.trail(&[(m.reach, 0.), (mixp(m.reach, at, 0.7), 0.5 * nudge), (at, 0.9 * nudge)], 4., GOLD);
            self.pen.ring(at, r + 60. * (1. - nudge), 5. * nudge + 1., GOLD, nudge);
        }
    }

    fn entry(&self, u: &Unit, x: &Tile, now: &ShopUnit) -> Entry {
        let trigger = x.kind != Kind::Ability;
        let text = line_of(&x.icon, trigger);
        let mut line = vec![];
        let node = now.nodes.iter().find(|n| n.key == x.key);
        if let (Some((a, b)), Some(n)) = (text.split_once("{}"), node) {
            line.push((a.to_string(), GREY));
            line.push((who_words(&n.who).to_string(), tint(side_ink(&n.side), Color32::WHITE, 0.2)));
            line.push((b.to_string(), GREY));
        } else {
            line.push((text.to_string(), GREY));
        }
        Entry { icon: x.icon.clone(), trigger, ink: if trigger { self.side(u) } else { bright(ability_rgb(&x.icon)) }, line, level: x.level }
    }
    /// Name, one short line, and in the same corner the level or what the number starts as.
    fn card(&self) {
        let tb = self.tb;
        let Some(h) = &tb.hover else { return };
        let Some(u) = tb.unit(&h.unit) else { return };
        let k = smooth(ramp(self.t, h.since, 0.16)) * (1. - smooth(ramp(self.t, h.until + 0.04, 0.16)));
        if k < 0.01 || tb.held.is_some() || tb.fight.is_some() {
            return;
        }
        let whole = h.tile.is_empty();
        let mut rows: Vec<Entry> = vec![];
        for x in u.tiles.iter().filter(|x| x.burn.is_none()) {
            if x.key == h.tile || whole && x.key == "t" {
                rows.push(self.entry(u, x, &u.data));
            }
        }
        if whole {
            for n in &u.data.nodes {
                if let Some(x) = u.tile(&n.key) {
                    rows.push(self.entry(u, x, &u.data));
                }
            }
        }
        if rows.is_empty() {
            return;
        }
        let (big, small, step) = if rows.len() > 5 { (18., 15., 43.) } else { (22., 17., 54.) };
        let left = step * 0.98;
        let right = 64.;
        let wide = rows.iter().map(|r| {
            let line: f32 = r.line.iter().map(|b| self.pen.width(&b.0, small)).sum();
            (self.pen.width(name_of(&r.icon, r.trigger), big) + right).max(line)
        }).fold(0., f32::max) + left + 18.;
        let tall = rows.len() as f32 * step + 14.;
        let at = u.tile(&h.tile).map_or(u.at.x, |x| x.at.x);
        // Above the shape if it fits, else beside it.
        let left_x = (at.x - wide * 0.5).clamp(14., (W - wide - 14.).max(15.));
        let top = tb.units.iter().filter(|o| o.id == u.id || o.lum > 0.2).flat_map(|o| &o.tiles)
            .filter(|o| o.at.x.x + o.size.x * 0.7 > left_x && o.at.x.x - o.size.x * 0.7 < left_x + wide)
            .map(|o| o.at.x.y - o.size.x * 0.62).fold(1e9, f32::min) - 14.;
        let half = tb.units.iter().filter(|o| o.id == u.id).flat_map(|o| o.tiles.iter().map(|x| (x.at.x.x - u.at.x.x).abs() + x.size.x * 0.6)).fold(self.b.g.r * 1.15, f32::max);
        let min = if top - tall > 12. {
            pos2(at.x - wide * 0.5, top - tall)
        } else if u.at.x.x + half + 16. + wide < W - 14. {
            pos2(u.at.x.x + half + 16., 60.)
        } else {
            pos2(u.at.x.x - half - 16. - wide, 60.)
        };
        let min = pos2(min.x.clamp(14., (W - wide - 14.).max(15.)), min.y.max(12.));
        let r = Rect::from_min_size(min + vec2(0., 10. * (1. - out3((self.t - h.since) / 0.2))), vec2(wide, tall));
        self.pen.shade(r, 26., 0.6 * k);
        self.pen.plate(r, 10., fade(Color32::from_rgb(11, 13, 24), 0.97 * k), fade(ICE, 0.5 * k), 1.3);
        for (i, e) in rows.iter().enumerate() {
            let k = k * ramp(self.t, h.since + 0.04 + i as f32 * 0.06, 0.14);
            let y = r.top() + 7. + step * i as f32;
            if i > 0 {
                self.pen.line(pos2(r.left() + 14., y), pos2(r.right() - 14., y), 1.4, ICE, 0.22 * k);
            }
            self.pen.icon(e.trigger, &e.icon, pos2(r.left() + left * 0.52, y + step * 0.5), step * 0.68, fade(e.ink, k));
            let x = r.left() + left;
            self.pen.num(name_of(&e.icon, e.trigger), pos2(x, y + step * 0.31), Side::Left, big, tint(e.ink, Color32::WHITE, 0.12), e.ink, k, e.ink, 0.25);
            let mut at = x;
            for (s, c) in &e.line {
                if !s.is_empty() {
                    self.pen.num(s, pos2(at, y + step * 0.71), Side::Left, small, *c, *c, k, ICE, 0.);
                    at += self.pen.width(s, small);
                }
            }
            let slot = pos2(r.right() - 27., y + step * 0.31);
            if e.trigger {
                source_mark(&self.pen, slot, big / 22. * 0.95, source_of(&e.icon), k);
            } else {
                self.pen.num(&format!("+{}", e.level), slot, Side::Mid, big * 0.95, tint(e.ink, Color32::WHITE, 0.55), tint(e.ink, Color32::WHITE, 0.4), k, e.ink, 0.2);
            }
        }
    }
}
fn on(b: bool) -> f32 {
    b as i32 as f32
}
