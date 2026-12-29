//! The small signs both the shop and the fight use.
use super::content;
use super::film::*;
use super::kit::*;
use super::pen::*;
use bevy_egui::egui::*;
use std::f32::consts::TAU;

/// Match the level tab on abilities. The diamond and violet belong to enemy events.
pub fn reach_tag(pen: &Pen, at: Pos2, size: f32, key: &str, reach: arena_alchemy::Where, k: f32) {
    use arena_alchemy::Where;
    let tag = match (key, reach) {
        ("start" | "strike" | "taken", _) => return,
        (_, Where::Near) => "reach near",
        (_, Where::Front) => "reach front",
        _ => "reach any",
    };
    let c = if of_theirs(key) { RIGHT } else { LEFT };
    let s = content::ui(tag);
    let h = (size * 0.37).clamp(11.5, 16.).min(size / pen.width(s, 1.));
    let p = at + vec2(0., size * 0.5 + 2.);
    pen.plate(Rect::from_center_size(p, vec2(pen.width(s, h) + 7., h * 1.1)), 4., fade(INK, k), fade(c, 0.64 * k), 1.);
    pen.num(s, p, Side::Mid, h, Color32::WHITE, c, k, c, 0.12);
}

/// The houses in a unit, one arc each. `open` keeps the arcs apart, as in a fusion that is not sealed.
pub fn house_ring(pen: &Pen, at: Pos2, r: f32, looks: &[String], open: f32, k: f32) {
    let n = looks.len().max(1) as f32;
    let rim = r * 1.1 - r * 0.075 - 1.;
    let gap = if looks.len() < 2 { 0. } else { 0.008 + 0.03 * open };
    for (i, l) in looks.iter().enumerate() {
        let from = i as f32 / n - 0.25 / n * (n - 1.).min(1.);
        let mid = (from + 0.5 / n - 0.25) * TAU;
        let at = at + Vec2::angled(mid) * 5. * open;
        let c = bright(look_rgb(l));
        pen.arc(at, rim, 2.6, from + gap, from + 1. / n - gap, c, 1.1 * k);
        pen.arc(at, rim, 7., from + gap, from + 1. / n - gap, c, 0.16 * k);
    }
}
/// A tier as a roman numeral with feet, `h` tall, on its own dark ground.
pub fn numeral(pen: &Pen, at: Pos2, n: usize, h: f32, k: f32) {
    let c = content::tier_ink(n);
    let text = content::roman(n);
    let (one, five, gap) = (h * 0.42, h * 0.86, h * 0.1);
    let wide = text.chars().map(|x| if x == 'V' { five } else { one }).sum::<f32>() + gap * (text.len().max(1) - 1) as f32;
    let r = Rect::from_center_size(at, vec2(wide + h * 0.62, h * 1.42));
    pen.plate(r, h * 0.42 * pen.cam.zoom, fade(INK, k), fade(c, 0.75 * k), 1.3);
    let (w, foot) = (h * 0.2, h * 0.11);
    let mut x = at.x - wide * 0.5;
    let (top, low) = (at.y - h * 0.5, at.y + h * 0.5);
    let bar = |a: Pos2, b: Pos2, w: f32| pen.s.paint.line_segment([pen.cam.at(a), pen.cam.at(b)], Stroke::new(w * pen.cam.zoom, fade(c, k)));
    for ch in text.chars() {
        if ch == 'V' {
            let m = x + five * 0.5;
            bar(pos2(x + five * 0.17, top), pos2(m, low), w);
            bar(pos2(x + five * 0.83, top), pos2(m, low), w * 0.62);
            for f in [0.17, 0.83] {
                bar(pos2(x + five * (f - 0.2), top + foot * 0.5), pos2(x + five * (f + 0.2), top + foot * 0.5), foot);
            }
            x += five + gap;
        } else {
            let m = x + one * 0.5;
            bar(pos2(m, top), pos2(m, low), w);
            for y in [top + foot * 0.5, low - foot * 0.5] {
                bar(pos2(x, y), pos2(x + one, y), foot);
            }
            x += one + gap;
        }
    }
}
/// Thin gold arcs around a constellation that can take what is in the hand. They thicken and close when it does.
pub fn invite(pen: &Pen, at: Pos2, r: f32, t: f32, caught: f32, k: f32) {
    if k < 0.01 {
        return;
    }
    let turn = t * mix(0.03, 0.3, caught);
    let len = mix(0.12, 0.2, caught);
    for i in 0..5 {
        let a = turn + i as f32 / 5.;
        pen.arc(at, r, mix(2., 4., caught), a, a + len, GOLD, k * mix(0.42, 1.1, caught));
        pen.arc(at, r, 11., a, a + len, GOLD, k * 0.22 * caught);
    }
    pen.glow(at, r * 1.35, GOLD, k * 0.09 * caught);
}
/// The ability that would grow: a frame around it, and two ticks that climb.
pub fn lift(pen: &Pen, at: Pos2, size: f32, t: f32, caught: f32, k: f32) {
    if k < 0.01 {
        return;
    }
    let s = size + mix(9., 13., caught);
    pen.plate(Rect::from_center_size(at, Vec2::splat(s)), s * 0.26, Color32::TRANSPARENT, fade(GOLD, k * mix(0.5, 1., caught)), mix(1.8, 3.2, caught));
    for i in 0..2 {
        let q = (t * 0.7 + i as f32 * 0.5).fract();
        let c = at - vec2(0., s * 0.5 + 5. + 13. * q);
        let k = k * (q * std::f32::consts::PI).sin() * mix(0.6, 1., caught);
        pen.line(c + vec2(-6., 4.), c, 2.4, GOLD, k);
        pen.line(c + vec2(6., 4.), c, 2.4, GOLD, k);
    }
    pen.glow(at, s * 0.9, GOLD, 0.3 * k * caught);
}
/// Start: a blade pointing at the enemy.
pub fn go_icon(pen: &Pen, at: Pos2, z: f32, c: Color32, k: f32) {
    let q = |x: f32, y: f32| pen.cam.at(at + vec2(x, y) * z);
    let mut m = epaint::Mesh::default();
    let ink = fade(c, k);
    for p in [q(-8., -13.), q(14., 0.), q(-8., 13.), q(-2.5, 0.)] {
        m.colored_vertex(p, ink);
    }
    m.add_triangle(0, 1, 3);
    m.add_triangle(3, 1, 2);
    pen.s.paint.add(Shape::mesh(m));
}
/// The seal of an open fusion: two gold jaws that close on a check. `near` closes them.
pub fn seal(pen: &Pen, at: Pos2, r: f32, t: f32, near: f32, nudge: f32, k: f32) {
    if k < 0.01 {
        return;
    }
    let beat = 0.5 + 0.5 * (t * 4.2).sin();
    let r = r * (1. + 0.04 * beat * (1. - near) + 0.25 * nudge);
    pen.glow(at, r * 2.6, GOLD, (0.22 + 0.12 * beat + 0.35 * near + 0.8 * nudge) * k);
    pen.plate(Rect::from_center_size(at, Vec2::splat(r * 1.5)), r * 0.75 * pen.cam.zoom, fade(tint(INK, GOLD, 0.16 + 0.6 * near), k), fade(GOLD, 0.6 * k), 1.6);
    let gap = mix(5. + 2.5 * beat, 0., near);
    for s in [0., 0.5] {
        let out = Vec2::angled((s + 0.12 - 0.25 + 0.25) * TAU) * gap;
        pen.arc(at + out, r, 5., s + 0.14, s + 0.6, GOLD, 1.2 * k);
        pen.arc(at + out, r, 15., s + 0.14, s + 0.6, GOLD, 0.2 * k);
    }
    let q = |x: f32, y: f32| at + vec2(x, y) * r;
    let c = tint(GOLD, tint(INK, Color32::BLACK, 0.5), smooth(near));
    let w = (r * 0.17).max(2.);
    let pts: Vec<Pos2> = [q(-0.3, 0.02), q(-0.08, 0.24), q(0.34, -0.24)].iter().map(|p| pen.cam.at(*p)).collect();
    pen.s.paint.add(Shape::line(pts, Stroke::new(w, fade(c, k))));
}
/// The close mark opposite the gold check returns both units.
pub fn cancel_mark(pen: &Pen, at: Pos2, r: f32, near: f32, k: f32) {
    if k < 0.01 {
        return;
    }
    pen.glow(at, r * 2.6, LIFE, (0.18 + 0.35 * near) * k);
    pen.plate(Rect::from_center_size(at, Vec2::splat(r * 2.)), r * pen.cam.zoom, fade(tint(INK, LIFE, 0.16 + 0.6 * near), k), fade(LIFE, k), 2.);
    let ink = tint(LIFE, INK, smooth(near));
    for d in [vec2(1., 1.), vec2(1., -1.)] {
        let arm = d * (0.36 * r);
        pen.line(at - arm, at + arm, (r * 0.17).max(2.), ink, k);
    }
}
/// It may fuse: two rings that hold each other.
pub fn fuses(pen: &Pen, at: Pos2, r: f32, c: Color32, k: f32) {
    pen.s.paint.circle_filled(pen.cam.at(at), r * 1.18, fade(INK, k));
    pen.arc(at, r * 1.12, 1.6, 0., 1., c, 0.7 * k);
    for s in [-1., 1.] {
        pen.arc(at + vec2(0.3 * r * s, 0.), r * 0.45, 2., 0., 1., tint(c, Color32::WHITE, 0.55), 1.1 * k);
    }
}
/// One coin.
pub fn coin(pen: &Pen, at: Pos2, r: f32, lit: f32, k: f32) {
    let q = pen.cam.at(at);
    pen.s.paint.circle(q, r, fade(tint(INK, GOLD, 0.25 + 0.6 * lit), k), Stroke::new(1.6, fade(GOLD, k * (0.45 + 0.55 * lit))));
    if lit > 0.9 {
        pen.glow(at, r * 2.4, GOLD, 0.35 * k);
    }
}
/// One life.
pub fn heart(pen: &Pen, at: Pos2, r: f32, full: bool, k: f32) {
    let pts: Vec<Pos2> = (0..28).map(|i| {
        let a = i as f32 / 28. * TAU;
        let (x, y) = (16. * a.sin().powi(3), 13. * a.cos() - 5. * (2. * a).cos() - 2. * (3. * a).cos() - (4. * a).cos());
        pen.cam.at(at + vec2(x, -y) * r / 16.)
    }).collect();
    let mut m = epaint::Mesh::default();
    if full {
        m.colored_vertex(pen.cam.at(at), fade(LIFE, k));
        for p in &pts {
            m.colored_vertex(*p, fade(LIFE, k));
        }
        for i in 0..pts.len() as u32 {
            m.add_triangle(0, 1 + i, 1 + (i + 1) % pts.len() as u32);
        }
        pen.s.paint.add(Shape::mesh(m));
    }
    pen.s.paint.add(Shape::closed_line(pts, Stroke::new(1.3, fade(LIFE, k * if full { 1. } else { 0.3 }))));
}
