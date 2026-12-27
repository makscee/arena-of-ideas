//! Draws a snapshot of the table. One rule carries it: a taut thread always runs from the thing in the hand
//! to where it lands if you let go, and the dots crease along it.
use super::film::*;
use super::kit::{Link, *};
use super::pen::*;
use super::score::*;
use super::table::{Held, Unit, *};
use bevy_egui::egui::{emath::Rot2, *};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

/// A weight in the field: where, how strongly it draws dots in, how far.
struct Well(Pos2, f32, f32);

pub fn draw_table(tb: &Table, same_id: &BTreeMap<String, String>, s: &mut Stage) {
    let mut cam = Cam { shift: Vec2::ZERO, zoom: 1., about: pos2(W * 0.5, 420.) };
    for w in &tb.waves {
        let age = tb.t - w.t;
        if w.force > 3. && age < 1. {
            cam.shift += vec2((age * 71.).sin() * 0.5, (age * 57.).cos()) * w.force * 0.55 * (-age * 6.).exp();
            cam.zoom += 0.0009 * w.force * (-age * 7.).exp();
        }
    }
    if let Some(m) = &tb.merge {
        // Everything leans into the whirl, and is let go by the burst.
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
    let mut look = Look { tb, b: tb.b, t: tb.t, pen, same: same_id };
    look.draw();
    look.pen.check(tb.t);
}

struct Look<'a, 'b, 'c> {
    tb: &'a Table,
    b: Board,
    t: f32,
    pen: Pen<'b, 'c>,
    same: &'a BTreeMap<String, String>,
}
fn arch(a: Pos2, m: Pos2, b: Pos2) -> Vec<Pos2> {
    (0..=24).map(|i| bez(a, m, b, i as f32 / 24.)).collect()
}
fn mark_y(size: f32) -> f32 {
    size * 0.5 + 21. * (size / 64.).min(1.)
}
impl Look<'_, '_, '_> {
    fn draw(&mut self) {
        let tb = self.tb;
        let g = self.b.g;
        backdrop(&self.pen, &g, self.t, 1., 1. - tb.shop);
        self.field();
        floor(&self.pen, &g, 1., &|x| tb.floor_at(x));
        self.goals();
        self.buttons();
        self.cords();
        // The one in the hand goes over everyone else.
        let held = tb.held_unit();
        let ids: Vec<usize> = (0..tb.units.len()).filter(|i| held != Some(&tb.units[*i].id)).chain((0..tb.units.len()).filter(|i| held == Some(&tb.units[*i].id))).collect();
        for i in &ids {
            self.body(&tb.units[*i], *i as f32 * 0.01 + if held == Some(&tb.units[*i].id) { 3. } else { 0. });
        }
        self.whirl(false);
        self.sockets();
        for i in &ids {
            self.shape(&tb.units[*i]);
        }
        self.strand();
        self.whirl(true);
        self.probe();
        self.card();
        if tb.fight.is_none_or(|f| self.t < f + 1.4) {
            let press = if tb.hand.down { 0.84 } else { 1. };
            self.pen.cam = Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO };
            cursor(&self.pen, tb.hand.at, press);
        }
    }

    fn heart(&self, u: &Unit) -> Pos2 {
        u.at.x + self.b.middle(&u.data).0
    }
    fn wells(&self) -> Vec<Well> {
        let tb = self.tb;
        let mut all = vec![];
        for u in tb.units.iter().filter(|u| u.well > 0.01) {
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
                        Home::Row(i) => self.b.slot(i),
                        Home::Offer(i) => self.b.offer(i),
                        Home::Foe(_) => return None,
                    },
                };
                Some((u.at.x, to, u.own))
            }
            (Held::Tile(id, key, _), _) => {
                let u = tb.unit(id)?;
                let t = u.tile(key)?;
                Some((t.at.x, u.at.x + self.b.goals(&u.data).iter().find(|g| g.key == *key)?.off, 1.))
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
                lit += k * g * 0.5;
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
            let near = wells.iter().map(|w| w.1 * (-((p - w.0).length() / (w.2 * 1.05)).powi(4)).exp()).fold(0., f32::max);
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

    /// Where it lands: a waiting ring in the floor, the orbits of whoever could catch it, and the thread.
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
        // Both ways in show themselves: the ground on your side, and every constellation.
        let ask = tb.units.iter().filter(|u| tb.held_unit() == Some(&u.id)).map(|u| u.well).fold(0., f32::max) * (1. - tb.slot_k) * if matches!(tb.aim, Aim::Fuse(_)) { 0.25 } else { 1. };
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
        for u in tb.units.iter().filter(|u| u.open > 0.02) {
            let (mut mid, mut far) = self.b.middle(&u.data);
            if let (Aim::Fuse(_), true, Some(d)) = (&tb.aim, u.caught > 0.01, tb.peek().and_then(|s| s.state.team.iter().find(|d| d.id == u.id))) {
                let (m, f) = self.b.middle(d);
                mid += (m - mid) * smooth(u.caught);
                far = mix(far, f, smooth(u.caught));
            }
            let at = u.at.x + mid;
            let c = mix(0.1, 0.3, smooth(ramp(self.sky(), 0., 1.))) * u.open;
            // Caught: the orbit tightens and closes.
            let r = far + 54. - 6. * u.caught + 2. * (self.t * 3. + at.x).sin();
            let turn = self.t * mix(0.03, 0.22, u.caught);
            for i in 0..18 {
                let a = turn + i as f32 / 18.;
                self.pen.arc(at, r, mix(2.4, 3.6, u.caught), a, a + mix(0.02, 0.0556, u.caught), LEFT, mix(c, 0.75, u.caught) * u.open.max(u.caught));
            }
            self.pen.glow(at, r * 1.5, LEFT, 0.05 * u.open + 0.12 * u.caught);
        }
        let Some((a, b, own)) = self.lead() else { return };
        let len = (b - a).length();
        let k = ramp(self.t, tb.grabbed + 0.05, 0.2) * ramp(len, 26., 60.);
        if k <= 0. {
            return;
        }
        let c = tint(ICE, LEFT, own);
        if tb.aim == Aim::Home {
            // Let go here and it flies back.
            if let Some(u) = tb.held_unit().and_then(|h| tb.unit(h)) {
                self.pen.ring(b, g.r * 1.1, 2.2, c, 0.3 * k);
                let _ = u;
            } else {
                self.pen.ring(b, g.rest * 0.42, 2.2, c, 0.45 * k);
            }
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
    /// 0 when the hand carries along the ground, 1 among the stars.
    fn sky(&self) -> f32 {
        smooth(ramp(self.b.g.unit_y - 40. - self.tb.hand.at.y, 0., 90.))
    }

    fn buttons(&self) {
        let tb = self.tb;
        let t = self.t;
        let held = if tb.held.is_some() { 0.35 } else { 1. };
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
        // The battle's own counter, with swords in it until the fight starts.
        let at = self.b.start();
        let r = self.b.g.gap.min(100.) * 0.5;
        let gone = tb.fight.map_or(0., |f| smooth(ramp(t, f + 0.15, 0.4)));
        let hit = tb.fight.map_or(0., |f| (1. - ramp(t, f, 0.5)).powi(2));
        let on = tb.near_fight * (1. - gone);
        let turn = gone * 0.5;
        let shut = tint(ICE, LEFT, 0.8 * on);
        for i in 0..10 {
            let a = turn + i as f32 / 10. + 0.012;
            self.pen.arc(at, r + 4. * on + 5. * hit, 3. + 2. * on, a, a + 0.076, shut, mix(0.2 + 0.75 * on, 0.2, gone) * mix(held, 1., gone));
        }
        self.pen.icon(true, "strike", at, 30. * (1. + 0.16 * on + 0.5 * hit), fade(tint(ICE, Color32::WHITE, on), (0.55 + 0.45 * on) * held * (1. - gone)));
        self.pen.glow(at, 70., LEFT, 0.22 * on + 0.8 * hit);
        if hit > 0. && tb.fight.is_some() {
            self.pen.ring(at, r + 150. * (1. - hit), 7. * hit + 1., Color32::WHITE, hit);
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
        born * u.gone.map_or(1., |g| 1. - ramp(self.t, g, 0.17))
    }
    fn side(&self, u: &Unit) -> Color32 {
        if u.foe() { RIGHT } else { tint(ICE, LEFT, u.own) }
    }

    fn body(&mut self, u: &Unit, depth: f32) {
        let g = self.b.g;
        let t = self.t;
        let me = self.tb.held_unit() == Some(&u.id);
        let show = self.shown(u);
        let c = bright(look_rgb(&u.data.look));
        let team = self.side(u);
        let fell = u.squash.x;
        let stretch = vec2(1. + 0.055 * fell, 1. - 0.065 * fell);
        let r = g.r * u.size.x;
        let lit = self.rest(0.62, 0.9).max(me as i32 as f32) * u.lum * show;
        let at = u.at.x + vec2(0., g.r * 0.065 * fell);
        self.pen.glow(at + vec2(18. * (t * 0.4 + at.x).sin(), 0.), 230., tint(color(look_rgb(&u.data.look)), team, 0.15), 0.04 * lit);
        self.pen.glow(at, r * 2.3, c, 0.03 * show + 0.14 * me as i32 as f32);
        // Its light on the floor, fainter the higher it is.
        let up = (self.b.floor_y() - at.y - r * 1.1).max(0.);
        let foot = pos2(at.x, g.unit_y + g.r * 1.02 + self.tb.floor_at(at.x));
        self.pen.trail(&[(foot - vec2(g.r * 1.2, 0.), 0.), (foot, 0.1 * lit * (1. - ramp(up, 0., 200.))), (foot + vec2(g.r * 1.2, 0.), 0.)], 5., c);
        let rim = r * 1.1 * stretch.x.min(stretch.y).min(1.);
        self.pen.arc(at, rim, 2.6, 0., 1., team, 0.26 * lit);
        self.pen.arc(at, rim, 4.4, 0., 1., team, 1.05 * lit);
        if u.caught > 0.01 || me {
            self.pen.ring(at, rim, 12., team, 0.2 * u.caught.max(0.7 * me as i32 as f32));
        }
        let (battle, id) = if u.foe() { (FIGHT, u.id.clone()) } else { (SHOP, u.id.clone()) };
        let mut b = Body::new(battle, &id, at, r, t + phase(self.same.get(&u.id).unwrap_or(&u.id)));
        b.stretch = stretch;
        b.turn = -u.tilt.x;
        b.alpha = lit;
        b.depth = depth;
        b.flash = 0.35 * (1. - ramp(t - u.p.hit, 0., 0.3)).powi(2);
        self.pen.body(b);
        // Power and HP.
        let k = self.rest(0.62, 0.95).max(me as i32 as f32) * u.lum * show;
        let plus = if let (true, Aim::Fuse(_)) = (me, &self.tb.aim) { ramp(t, self.tb.aimed, 0.15) } else { 0. };
        for (s, c) in [(&u.p, GOLD), (&u.hp, LIFE)] {
            self.stat(s, c, mix(g.stat * mix(0.45, 1., u.size.x), 27., plus), k * (1. - 0.25 * plus), plus > 0.5);
        }
    }
    fn stat(&self, s: &Stat, c: Color32, size: f32, k: f32, plus: bool) {
        let hit = (1. - ramp(self.t - s.hit, 0., 0.5)).powi(2);
        let text = if plus { format!("+{}", s.v) } else { s.v.to_string() };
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
        let t = self.t;
        let show = self.shown(u);
        let whirl = self.tb.merge.as_ref().filter(|m| m.into == u.id).map(|m| (t - m.t) / WHIRL);
        // In the whirl the stars are light, not plates.
        let star = whirl.map_or(0., |q| smooth(ramp(q, 0.06, 0.16)) * (1. - ramp(q, BURST - 0.02, 0.1)));
        let k = self.rest(0.7, 0.98) * u.lum * show;
        let team = self.side(u);
        let me = self.tb.held_unit() == Some(&u.id);
        let caught = me && matches!(self.tb.aim, Aim::Fuse(_));
        let hover = self.tb.hover.as_ref().filter(|h| h.unit == u.id && t - h.until < 0.1);
        let root = u.active();
        // Orbit of the triggers that wait.
        let spares: Vec<&Tile> = u.tiles.iter().filter(|x| x.kind == Kind::Spare).collect();
        if !spares.is_empty() && star < 0.5 && self.tb.shop > 0.5 {
            let r = self.b.moon(0).length();
            let grab = matches!(&self.tb.held, Some(Held::Tile(id, k, _)) if *id == u.id && k.starts_with("t:"));
            self.pen.arc(root.at.x, r, 2., if grab { 0. } else { 0.62 }, if grab { 1. } else { 0.9 }, team, k * if grab { 0.4 } else { 0.22 });
        }
        for x in u.tiles.iter().filter(|x| x.kind == Kind::Ability) {
            let Some(p) = x.parent.as_ref().and_then(|p| self.star(u, p)) else { continue };
            if x.loose || p.loose || caught {
                continue;
            }
            self.elastic(p, x, bright(ability_rgb(&x.icon)), k * (1. - 0.6 * star));
        }
        if caught {
            // The visitor's own stars are still tied to the hand.
            for x in &u.tiles {
                self.pen.line(u.at.x, x.at.x, 1.8, team, 0.3);
            }
            self.joints(u);
        }
        for x in &u.tiles {
            let trigger = x.kind != Kind::Ability;
            let spare = x.kind == Kind::Spare;
            let inside = matches!(&self.tb.held, Some(Held::Tile(id, k, _)) if *id == u.id && *k == x.key);
            let seen = hover.is_some_and(|h| h.tile == x.key);
            let fired = (x.heat * 0.9).max(if inside { 0.55 } else { 0. }).max(if seen { 0.3 } else { 0. });
            let kk = k * if spare && !seen && !inside { 0.72 } else { 1. };
            let c = if trigger { team } else { bright(ability_rgb(&x.icon)) };
            if star > 0. {
                self.pen.glow(x.at.x, x.size.x * 1.5, c, 0.9 * star);
                self.pen.glow(x.at.x, x.size.x * 0.6, Color32::WHITE, 1.3 * star);
            }
            if star < 1. && x.size.x > 3. {
                let small = x.size.x < self.b.g.rest * 0.52;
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
            }
        }
        // What its number will start as, where the number will be.
        let swap = match &self.tb.held {
            Some(Held::Tile(id, k, _)) if *id == u.id && self.tb.aim == Aim::Swap => u.tile(k),
            _ => None,
        };
        if let Some(x) = swap {
            // The one about to take over shows what it would start as.
            source_mark(&self.pen, x.at.x + vec2(0., mark_y(x.size.x)), 1.15 * back(ramp(t, self.tb.aimed, 0.25)), source_of(&x.icon), k);
        } else if star < 0.5 && !caught {
            let pop = (1. - ramp(t - u.mark, 0.12, 0.45)).powi(2) * ramp(t - u.mark, 0.0, 0.12);
            let look = hover.is_some_and(|h| h.tile == root.key);
            let pulse = if look { 0.2 + 0.12 * (t * 6.).sin() } else { 0. };
            source_mark(&self.pen, root.at.x + vec2(0., mark_y(root.size.x)), (root.size.x / 64.).min(1.) * (1. + pulse + 0.8 * pop), u.data.source.as_deref(), k * (1. - star));
        }
    }
    /// A star of this unit, or of the one that is about to catch it.
    fn star<'u>(&'u self, u: &'u Unit, key: &str) -> Option<&'u Tile> {
        u.tile(key)
    }
    /// The new links of a fusion that has not happened yet, tying the visitor's stars to their new places.
    fn joints(&self, u: &Unit) {
        let (Aim::Fuse(into), Some(next)) = (&self.tb.aim, self.tb.peek()) else { return };
        let (Some(host), Some(d)) = (self.tb.unit(into), next.state.team.iter().find(|x| x.id == *into)) else { return };
        let q = ramp(self.t, self.tb.aimed + 0.12, 0.3);
        for x in u.tiles.iter().filter(|x| x.kind == Kind::Ability) {
            let Some(n) = d.nodes.iter().find(|n| n.key == x.key).filter(|n| n.parent >= 0) else { continue };
            let Some(p) = host.tile(&d.nodes[n.parent as usize].key) else { continue };
            let c = bright(ability_rgb(&x.icon));
            self.elastic(p, x, c, 1.5 * q);
            let m = mixp(p.at.x, x.at.x, 0.5);
            self.pen.glow(m, 34., Color32::WHITE, 0.5 * q * (0.7 + 0.3 * (self.t * 12.).sin()));
        }
    }

    /// Free places around a chain while one of its abilities is in the hand.
    fn sockets(&self) {
        let tb = self.tb;
        let Some(Held::Tile(id, key, _)) = &tb.held else { return };
        let Some(u) = tb.unit(id) else { return };
        let q = ramp(self.t, tb.grabbed + 0.15, 0.25);
        if key.starts_with("t:") {
            let at = u.at.x + self.b.cell(&u.data, [0, 0]);
            self.pen.ring(at, self.b.g.rest * 0.53 + 2. * (self.t * 6.).sin(), 3.4, LEFT, q * if tb.aim == Aim::Swap { 1. } else { 0.55 });
            return;
        }
        let Some(h) = tb.peek().and_then(|s| s.held.as_ref()) else { return };
        let me = u.tile(key).unwrap();
        if !me.loose {
            return;
        }
        let into = matches!(tb.aim, Aim::Before(_));
        for o in &h.spots {
            let at = u.at.x + self.b.cell(&u.data, o.at);
            let near = 1. - ramp((at - me.at.x).length(), 40., 120.);
            let k = q * (0.3 + 0.4 * near) * if into { 0.3 } else { 1. };
            let r = self.b.g.rest * 0.2;
            for s in 0..4 {
                let a = s as f32 / 4. + 0.05 + self.t * 0.06;
                self.pen.arc(at, r * (1. + 0.25 * near), 2.4, a, a + 0.15, ICE, k);
            }
        }
    }

    /// Who wakes whom: an elastic between two units, seen when it matters.
    fn cords(&self) {
        let tb = self.tb;
        let t = self.t;
        // Only the active trigger is part of a chain.
        for c in &tb.cords {
            // Two abilities of one unit wake the same ally: one thread is enough.
            let first = tb.cords.iter().find(|o| o.link.from == c.link.from && o.link.to == c.link.to && o.k > 0.01);
            if c.k < 0.01 || !first.is_some_and(|f| same(&f.link, &c.link)) {
                continue;
            }
            let Some(pts) = self.reach(&c.link, c.born) else { continue };
            let maybe = c.born > 1e8;
            self.pen.trail(&pts.iter().map(|p| (*p, 0.6 * c.k)).collect::<Vec<_>>(), 3.4, LEFT);
            self.pen.trail(&pts.iter().map(|p| (*p, 0.14 * c.k)).collect::<Vec<_>>(), 13., LEFT);
            let ring = tb.cords.iter().any(|o| o.link.from == c.link.to && o.link.to == c.link.from && o.k > 0.3);
            if !ring && !maybe {
                self.spark(&pts, ((t - c.born.max(0.)) * 1.1).rem_euclid(1.), LEFT, c.k);
            }
        }
        // A loop: one light goes round and round through both.
        for a in &tb.cords {
            let Some(b) = tb.cords.iter().find(|b| b.link.from == a.link.to && b.link.to == a.link.from) else { continue };
            let k = a.k.min(b.k);
            if a.link.from > b.link.from || k < 0.35 || a.born > 1e8 {
                continue;
            }
            let mut path = vec![];
            for l in [a, b] {
                let Some(u) = tb.unit(&l.link.from) else { return };
                path.push(u.active().at.x);
                path.push(u.tile(&l.link.node).map_or(u.at.x, |t| t.at.x));
                path.extend(self.reach(&l.link, l.born).unwrap_or_default());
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
                self.spark(&path, (run + j as f32 * 0.5).fract(), LEFT, (1.3 + 1.2 * new) * (k - 0.35) / 0.65);
            }
        }
    }
    /// The line of a link right now. It twangs when it is tied.
    fn reach(&self, l: &Link, born: f32) -> Option<Vec<Pos2>> {
        let a = self.tb.unit(&l.from)?;
        let b = self.tb.unit(&l.to)?;
        let from = a.tile(&l.node)?;
        let to = b.active();
        let age = (self.t - born).max(0.);
        let hum = if born > 1e8 { 0.12 * (self.t * 9.).sin() } else { 0.7 * (-age * 3.6).exp() * (age * 27.).cos() };
        let left = (to.at.x.x - from.at.x.x).signum();
        let (p, m, q);
        if from.at.x.x < to.at.x.x {
            // Forwards: straight across to the trigger, sagging a little.
            p = from.at.x + vec2(from.size.x * 0.5, 0.);
            q = to.at.x - vec2(to.size.x * 0.5, 0.);
            m = mixp(p, q, 0.5) + vec2(0., 20. + 60. * hum);
        } else if a.data.nodes.last().is_some_and(|n| n.key == l.node) && from.at.x.y < to.at.x.y - 20. {
            // Backwards from the top of a chain: over and down.
            p = from.at.x + vec2(left * from.size.x * 0.5, 0.);
            q = to.at.x - vec2(0., to.size.x * 0.5);
            m = pos2(mix(p.x, q.x, 0.85), p.y - 34. + 70. * hum);
        } else {
            // Out of the shoulder, up into the trigger.
            p = a.at.x + vec2(left * 0.78, -0.78) * self.b.g.r;
            q = to.at.x + vec2(-left * 0.78, 0.62) * to.size.x * 0.5;
            m = mixp(p, q, 0.5) + vec2(0., 26. + 60. * hum);
        }
        Some(arch(p, m, q))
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
        for u in tb.units.iter().filter(|u| u.gone.is_none()) {
            let from = match u.data.source.as_deref() {
                Some("power") => &u.p,
                Some("hp") => &u.hp,
                _ => continue,
            };
            let look = tb.hover.as_ref().filter(|h| h.unit == u.id && h.tile == u.active().key).map_or(0., |h| ramp(self.t, h.since, 0.2) * (1. - ramp(self.t, h.until + 0.05, 0.2)));
            let age = self.t - u.mark;
            let k = look.max(ramp(age, 0.1, 0.15) * (1. - ramp(age, 1.5, 0.4)));
            if k < 0.01 {
                continue;
            }
            let c = if from.v == u.p.v && u.data.source.as_deref() == Some("power") { GOLD } else { LIFE };
            let root = u.active();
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
        for u in tb.units.iter().filter(|u| u.gone.is_none() && matches!(u.home, Home::Row(_))) {
            for x in u.tiles.iter().filter(|x| x.icon == "expose" && x.kind == Kind::Ability) {
                let hover = tb.hover.as_ref().filter(|h| h.unit == u.id && h.tile == x.key).map_or(0., |h| ramp(t, h.since + 0.1, 0.25) * (1. - ramp(t, h.until + 0.05, 0.2)));
                let held = matches!(&tb.held, Some(Held::Tile(_, k, _)) if *k == x.key);
                let ready = held && matches!(tb.aim, Aim::Before(_));
                let k = if ready { ramp(t, tb.aimed + 0.1, 0.25) } else if held || tb.merge.is_some() { 0. } else { hover };
                if k < 0.01 {
                    continue;
                }
                let next = u.data.nodes.iter().position(|n| n.key == x.key).and_then(|i| u.data.nodes.iter().find(|n| n.parent == i as i32)).map(|n| n.key.clone());
                let next = if let (true, Aim::Before(b)) = (ready, &tb.aim) { Some(b.clone()) } else { next };
                if let Some(hit) = next.and_then(|n| u.tile(&n)) {
                    // Locked on.
                    let r = hit.size.x * 0.62;
                    let beat = 1. + 0.05 * (t * 8.).sin();
                    let q = Rect::from_center_size(hit.at.x, Vec2::splat(r * 2. * beat));
                    self.pen.plate(q, r * 0.5, Color32::TRANSPARENT, fade(EYE, k), 2.6);
                    self.pen.glow(hit.at.x, hit.size.x * 1.5, EYE, 0.35 * k);
                    let side = vec2(-x.size.x * 0.5, 0.);
                    let pts = arch(x.at.x + side, mixp(x.at.x, hit.at.x, 0.5) + side * 2.1, hit.at.x + side);
                    self.pen.trail(&pts.iter().map(|p| (*p, 0.8 * k)).collect::<Vec<_>>(), 3.6, EYE);
                    self.spark(&pts, (t * 1.5).fract(), EYE, k);
                } else {
                    // It reaches up, sways, finds no one, and sinks back.
                    let q = (t * 0.75).fract();
                    let len = 66. * (q * PI).sin().max(0.).powf(0.6);
                    let foot = x.at.x - vec2(0., x.size.x * 0.52);
                    let pts: Vec<_> = (0..=16).map(|i| {
                        let v = i as f32 / 16.;
                        (foot + vec2((v * 5. - t * 7.).sin() * 11. * v, -len * v), k * (1. - 0.75 * v))
                    }).collect();
                    self.pen.trail(&pts, 3.6, EYE);
                    self.pen.glow(pts[16].0, 20., EYE, 0.5 * k);
                    for s in 0..6 {
                        let a = s as f32 / 6. + t * 0.05;
                        self.pen.arc(foot - vec2(0., 80.), 15., 2.2, a, a + 0.08, EYE, 0.55 * k);
                    }
                }
            }
        }
    }

    /// Two star systems catch each other: streaks on the way in, a flash on the way out.
    fn whirl(&self, over: bool) {
        let Some(m) = &self.tb.merge else { return };
        let Some(u) = self.tb.unit(&m.into) else { return };
        let q = (self.t - m.t) / WHIRL;
        let c = m.center;
        if !over {
            // The lighter portrait falls into the heavier one.
            let f = (self.t - m.t) / FALL;
            if f < 1. {
                let g = &m.ghost;
                let r = self.b.g.r * g.size.x;
                let col = bright(look_rgb(&g.data.look));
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
                self.stat(&g.p, GOLD, 27., 1., true);
                self.stat(&g.hp, LIFE, 27., 1., true);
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
            for x in &u.tiles {
                let Some(goal) = self.b.goals(&u.data).into_iter().find(|g| g.key == x.key) else { continue };
                let Some((_, from, _)) = m.start.iter().find(|s| s.0 == x.key) else { continue };
                let col = if x.kind == Kind::Ability { bright(ability_rgb(&x.icon)) } else { LEFT };
                let pts: Vec<_> = (0..=22).map(|i| {
                    let v = i as f32 / 22.;
                    let q = (q - 0.17 * (1. - v)).max(0.);
                    let (turn, tight) = orbit(q);
                    let off = *from + (u.at.x + goal.off - c - *from) * smooth(ramp(q, 0., 0.45));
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

    /// A few human words about the thing under the hand.
    fn card(&self) {
        let tb = self.tb;
        let Some(h) = &tb.hover else { return };
        let Some(u) = tb.unit(&h.unit) else { return };
        let Some(x) = u.tile(&h.tile) else { return };
        let k = smooth(ramp(self.t, h.since, 0.16)) * (1. - smooth(ramp(self.t, h.until + 0.04, 0.16)));
        if k < 0.01 || tb.held.is_some() {
            return;
        }
        let mut rows: Vec<(u8, String, Color32)> = vec![];
        if x.kind == Kind::Ability {
            rows.push((0, short(&x.icon).into(), Color32::WHITE));
            let i = u.data.nodes.iter().position(|n| n.key == x.key);
            if x.icon == "expose" && matches!(u.home, Home::Row(_)) && !u.data.nodes.iter().any(|n| Some(n.parent as usize) == i && n.parent >= 0) {
                rows.push((2, "Nothing comes next".into(), Color32::from_gray(150)));
            }
        } else {
            rows.push((0, when(&x.icon), Color32::WHITE));
            let s = source_of(&x.icon);
            rows.push(match s {
                Some("power") => (1, "from my power".into(), GOLD),
                Some("hp") => (1, "from its HP".into(), LIFE),
                Some("shield") => (1, "from that Shield".into(), PINK),
                Some(_) => (1, "from that damage".into(), HOT),
                None => (1, "from zero".into(), ICE),
            });
        }
        let size = 22.;
        let step = 35.;
        let wide = rows.iter().map(|r| self.pen.width(&r.1, size)).fold(0., f32::max) + 46. + 22.;
        let tall = rows.len() as f32 * step + 14.;
        let top = u.tiles.iter().filter(|o| (o.at.x.x - x.at.x.x).abs() < wide * 0.5 + 30.).map(|o| o.at.x.y - o.size.x * 0.5).fold(x.at.x.y, f32::min);
        let over = if x.icon == "expose" && rows.len() > 1 { 108. } else if tb.cords.iter().any(|c| c.k > 0.2) { 116. } else { 18. };
        let min = pos2((x.at.x.x - wide * 0.5).clamp(16., W - wide - 16.), (top - over - tall).max(16.));
        let r = Rect::from_min_size(min + vec2(0., 10. * (1. - out3((self.t - h.since) / 0.2))), vec2(wide, tall));
        self.pen.shade(r, 26., 0.6 * k);
        self.pen.plate(r, 9., fade(Color32::from_rgb(11, 13, 24), 0.97 * k), fade(ICE, 0.5 * k), 1.3);
        for (i, (kind, s, c)) in rows.iter().enumerate() {
            let k = k * ramp(self.t, h.since + 0.04 + i as f32 * 0.12, 0.14);
            let y = r.top() + 7. + step * (i as f32 + 0.5);
            let icon = pos2(r.left() + 27., y);
            match kind {
                0 => self.pen.icon(x.kind != Kind::Ability, &x.icon, icon, 29., fade(if x.kind == Kind::Ability { bright(ability_rgb(&x.icon)) } else { self.side(u) }, k)),
                1 => source_mark(&self.pen, icon, 1., source_of(&x.icon), k),
                _ => self.pen.line(icon - vec2(8., 0.), icon + vec2(8., 0.), 3., *c, k),
            }
            self.pen.num(s, pos2(r.left() + 48., y), Side::Left, size, *c, *c, k, ICE, 0.);
        }
    }
}
/// `kit::does`, without the numbers a shop does not have.
fn short(ability: &str) -> &'static str {
    match ability {
        "shot" => "Deal damage",
        "ricochet" => "Deal 1, many times",
        "split" => "Damage 2 enemies",
        "plague" => "Damage every turn",
        "bomb" => "On death, damage its team",
        "expose" => "Next hit is doubled",
        "bone" => "Sacrifice an ally for damage",
        "treant" => "Summon a Treant",
        "reanimate" => "Revive an ally",
        "shield" => "Gain Shield",
        "heal" => "Heal",
        "vitality" => "More max HP",
        _ => "More power",
    }
}
