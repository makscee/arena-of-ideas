//! The small signs both the shop and the fight use, and the names and words of the hover card.
use super::film::*;
use super::kit::*;
use super::pen::*;
use bevy_egui::egui::*;
use std::f32::consts::{PI, TAU};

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
pub fn name_of(key: &str, trigger: bool) -> &'static str {
    match (trigger, key) {
        (true, "start") => "Battle Start",
        (true, "strike") => "Strike",
        (true, "dealt") => "Damage Dealt",
        (true, "taken") => "Damage Taken",
        (true, "asummon") => "Ally Summon",
        (true, "esummon") => "Enemy Summon",
        (true, "adeath") => "Ally Death",
        (true, "edeath") => "Enemy Death",
        (true, "ashield") => "Ally Gains Shield",
        (true, "ahp") => "Ally Gains HP",
        (true, "apower") => "Ally Gains Power",
        (true, _) => "Enemy Gains Shield",
        (_, "shot") => "Magic Missile",
        (_, "ricochet") => "Ricochet",
        (_, "split") => "Split Shot",
        (_, "plague") => "Plague",
        (_, "bomb") => "Bomb",
        (_, "expose") => "Expose",
        (_, "bone") => "Bone Cannon",
        (_, "treant") => "Summon Treant",
        (_, "reanimate") => "Reanimate",
        (_, "shield") => "Shield",
        (_, "heal") => "Heal",
        (_, "vitality") => "Vitality",
        _ => "Strength",
    }
}
/// One short line. `{}` is whom it touches.
pub fn line_of(key: &str, trigger: bool) -> &'static str {
    match (trigger, key) {
        (true, "start") => "Once, as the fight begins",
        (true, "strike") => "When I attack from the front",
        (true, "dealt") => "When another ally hurts an enemy",
        (true, "taken") => "When I lose HP and survive",
        (true, "asummon") => "When another unit brings one in",
        (true, "esummon") => "When a new enemy appears",
        (true, "adeath") => "When one of ours falls",
        (true, "edeath") => "When one of theirs falls",
        (true, "ashield") => "When another unit protects us",
        (true, "ahp") => "When another unit heals us",
        (true, "apower") => "When another unit makes us stronger",
        (true, _) => "When one of theirs is protected",
        (_, "shot") => "Hits {}",
        (_, "ricochet") => "Hits {} for 1, many times",
        (_, "split") => "Hits {} and one more, half each",
        (_, "plague") => "Hurts {} every turn",
        (_, "bomb") => "When {} dies, its team is hit",
        (_, "expose") => "The next hit on {} is doubled",
        (_, "bone") => "Gives up an ally to hit an enemy",
        (_, "treant") => "Grows a new ally",
        (_, "reanimate") => "Brings back a fallen ally",
        (_, "shield") => "Blocks damage to {}",
        (_, "heal") => "Gives {} back lost HP",
        (_, "vitality") => "Raises max HP of {}",
        _ => "More power for {}",
    }
}
pub fn who_words(who: &str) -> &'static str {
    match who {
        "self" => "this unit",
        "ally" => "a random ally",
        "that-ally" => "that ally",
        "front" => "the front enemy",
        "enemy" => "a random enemy",
        "that-enemy" => "that enemy",
        _ => "the second one",
    }
}
/// Ours or theirs, the same two colours as the rows of a fight.
pub fn side_ink(side: &str) -> Color32 {
    if side == "foe" { RIGHT } else { LEFT }
}

fn dot(pen: &Pen, at: Pos2, r: f32, c: Color32, k: f32) {
    let r = r * pen.cam.zoom;
    pen.s.paint.circle_filled(pen.cam.at(at), r, fade(c, k));
}
/// Whom an arrow reaches. Colour says whose side. Shape says which one:
/// a dot in a ring is this unit, a row of three is any of them, the big one of a row is that place in it,
/// and a dot in a sight is the one it was about.
pub fn who_mark(pen: &Pen, at: Pos2, z: f32, who: &str, side: &str, k: f32) {
    if k < 0.02 {
        return;
    }
    let c = tint(side_ink(side), Color32::WHITE, 0.12);
    let stroke = |r: f32| pen.s.paint.circle_stroke(pen.cam.at(at), r * z * pen.cam.zoom, Stroke::new((1.7 * z).max(1.2), fade(c, k)));
    match who {
        "self" => {
            stroke(7.);
            dot(pen, at, 3. * z, c, k);
        }
        "ally" | "enemy" => {
            for i in -1..=1 {
                dot(pen, at + vec2(i as f32 * 7.4 * z, 0.), 2.9 * z, c, k);
            }
        }
        "front" => {
            dot(pen, at - vec2(6. * z, 0.), 4.8 * z, c, k);
            dot(pen, at + vec2(3.6 * z, 0.), 2. * z, c, k * 0.7);
            dot(pen, at + vec2(9.4 * z, 0.), 2. * z, c, k * 0.7);
        }
        "other" => {
            dot(pen, at - vec2(8. * z, 0.), 2. * z, c, k * 0.7);
            dot(pen, at, 4.8 * z, c, k);
            dot(pen, at + vec2(8. * z, 0.), 2. * z, c, k * 0.7);
        }
        _ => {
            dot(pen, at, 3.2 * z, c, k);
            stroke(6.2);
            for i in 0..4 {
                let d = Vec2::angled(i as f32 * PI * 0.5);
                pen.s.paint.line_segment([pen.cam.at(at + d * 4.8 * z), pen.cam.at(at + d * 9.6 * z)], Stroke::new((1.7 * z).max(1.2), fade(c, k)));
            }
        }
    }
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
/// Gold arcs chasing each other around a constellation that can take what is in the hand. They close when it does.
pub fn invite(pen: &Pen, at: Pos2, r: f32, t: f32, caught: f32, k: f32) {
    if k < 0.01 {
        return;
    }
    let n = 5;
    let turn = t * mix(0.07, 0.3, caught);
    let len = mix(0.115, 0.2, caught);
    for i in 0..n {
        let a = turn + i as f32 / n as f32;
        pen.arc(at, r, mix(2.6, 4., caught), a, a + len, GOLD, k * mix(0.75, 1.1, caught));
        pen.arc(at, r, 11., a, a + len, GOLD, k * mix(0.1, 0.22, caught));
        if caught < 0.9 {
            let tip = at + Vec2::angled((a + len - 0.25) * TAU) * r;
            pen.glow(tip, 13., Color32::WHITE, 0.9 * k * (1. - caught));
            pen.glow(tip, 24., GOLD, 0.7 * k * (1. - caught));
        }
    }
    pen.glow(at, r * 1.35, GOLD, k * mix(0.035, 0.09, caught));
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
