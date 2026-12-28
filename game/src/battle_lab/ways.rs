//! Three ways to read directions, one at a time, switched with 1, 2 and 3.
//! 1 the words stand on the sides themselves, and a unit opens up like a hand when an ability is taken out.
//! 2 every side is a line that runs to the real units it reaches.
//! 3 the unit stays as it is, and a large plan of it opens beside it.
//! All of them say whom with the words of the rules, and light up the units those words mean.
//! Ours are round, theirs have corners. Exactly one is a sight, any of several is three dots.
use super::film::*;
use super::kit::*;
use super::look::*;
use super::marks::*;
use super::pen::*;
use super::rules::{Arrow, ShopUnit, words};
use super::score::W;
use super::table::{Held, Kind, Tile, Unit, *};
use bevy_egui::egui::*;
use std::f32::consts::TAU;

pub const WAYS: [&str; 3] = ["Words", "Lines", "Plan"];
const GREY: Color32 = Color32::from_rgb(150, 158, 184);

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Open,
    /// Something hangs there already.
    Taken,
    /// A neighbour is in the way.
    Blocked,
}
/// Words in a frame that says whose side they mean.
pub struct Tag {
    lines: Vec<(String, f32, Color32)>,
    who: Option<(String, String)>,
    ink: Color32,
    round: bool,
    sort: Sort,
    icon: Option<String>,
    loud: f32,
    pub size: Vec2,
}
/// Whom a side or an ability means, for lighting them up.
pub struct Aimed<'a> {
    pub who: &'a str,
    pub side: &'a str,
    pub fresh: bool,
    pub k: f32,
}
pub fn sort(a: &Arrow) -> Sort {
    if a.child.is_some() { Sort::Taken } else if a.free { Sort::Open } else { Sort::Blocked }
}
/// Breaks a line where it hurts least, so that no part is longer than `most` letters if that can be done.
pub fn wrap(s: &str, most: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let total = s.len();
    let rows = total.div_ceil(most).max(1);
    let even = (total / rows).max(1);
    for w in s.split(' ') {
        match out.last_mut() {
            Some(l) if l.len() + 1 + w.len() <= most && (l.len() < even || out_len(l, w) <= even + 2) => {
                l.push(' ');
                l.push_str(w);
            }
            _ => out.push(w.into()),
        }
    }
    out
}
fn out_len(l: &str, w: &str) -> usize {
    l.len() + 1 + w.len()
}
/// The nearest place for something of this size where it covers nothing that matters.
pub fn clear(size: Vec2, by: Pos2, solid: &[Rect]) -> Rect {
    let hull = solid.iter().filter(|r| r.min.y > 40.).fold(Rect::NOTHING, |a, r| a.union(*r));
    let near = solid.iter().filter(|r| r.expand(2.).contains(by)).fold(Rect::from_center_size(by, Vec2::splat(40.)), |a, r| a.union(*r));
    let half = size * 0.5;
    let mut xs = vec![by.x, hull.left() - half.x - 12., hull.right() + half.x + 12., near.left() - half.x - 10., near.right() + half.x + 10., W * 0.5, half.x + 14., W - 14. - half.x];
    let mut ys = vec![by.y, hull.top() - half.y - 12., near.top() - half.y - 8., near.bottom() + half.y + 8., 48. + half.y, 250., 708. - half.y];
    xs.extend(solid.iter().flat_map(|r| [r.left() - half.x - 8., r.right() + half.x + 8.]));
    ys.extend(solid.iter().flat_map(|r| [r.top() - half.y - 8., r.bottom() + half.y + 8.]));
    let mut best = (f32::MAX, Rect::from_center_size(by, size));
    for x in &xs {
        for y in &ys {
            let c = pos2(x.clamp(half.x + 10., (W - 10. - half.x).max(half.x + 10.)), y.clamp(half.y + 10., 710. - half.y));
            let far = ((c - by).abs() - half).max(Vec2::ZERO).length();
            if far * 1.5 >= best.0 {
                continue;
            }
            let r = Rect::from_center_size(c, size);
            let over: f32 = solid.iter().map(|s| s.intersect(r)).filter(|i| i.is_positive()).map(|i| i.area()).sum();
            // Above is where the eye looks first.
            let cost = over * 4. + far * 1.5 + if c.y > by.y - 30. { 70. } else { 0. } + if c.y > 480. { 420. } else { 0. } + (c.x - by.x).abs() * 0.35;
            if cost < best.0 {
                best = (cost, r);
            }
        }
    }
    best.1
}
/// What the ability does when it touches `whom`. None if it does the same wherever it stands.
pub fn deed(ability: &str, whom: &str) -> (String, bool) {
    let l = line_of(ability, false);
    (l.replace("{}", whom), l.contains("{}"))
}

impl Look<'_, '_, '_> {
    pub fn tag(&self, text: &str, size: f32, most: usize, who: &str, side: &str, sort: Sort, loud: f32) -> Tag {
        let ink = if sort == Sort::Blocked { GREY } else { side_ink(side) };
        let col = if sort == Sort::Blocked { GREY } else { tint(ink, Color32::WHITE, 0.45 + 0.4 * loud) };
        let lines = wrap(text, most).into_iter().map(|l| (l, size, col)).collect();
        let mut t = Tag { lines, who: Some((who.into(), side.into())), ink, round: side != "foe", sort, icon: None, loud, size: Vec2::ZERO };
        self.fit(&mut t);
        t
    }
    fn fit(&self, t: &mut Tag) {
        let w = t.lines.iter().map(|l| self.pen.width(&l.0, l.1)).fold(0., f32::max);
        let h: f32 = t.lines.iter().map(|l| l.1 * 1.1).sum();
        let s = t.lines[0].1;
        let mark = if t.who.is_some() { s * 1.75 } else { 0. } + if t.icon.is_some() { s * 1.7 } else { 0. };
        t.size = vec2(w + mark + s * 0.95, h + s * 0.55);
    }
    /// The tag of one side: its own name, and whom that means when it passes the target on.
    fn side_tag(&self, a: &Arrow, icon: Option<&str>, size: f32, most: usize, loud: f32) -> Tag {
        let s = sort(a);
        let mut t = self.tag(&a.says, size, most, &a.who, &a.side, s, loud);
        if a.says != a.whom {
            let c = t.lines[0].2;
            t.lines.extend(wrap(&format!("= {}", a.whom), most + 2).into_iter().map(|l| (l, size * 0.86, tint(c, side_ink(&a.side), if s == Sort::Blocked { 0. } else { 0.4 }))));
        }
        if s == Sort::Blocked {
            t.lines.push((words().ui.get("blocked").cloned().unwrap_or_default(), size * 0.8, tint(GREY, HOT, 0.45)));
        }
        t.icon = icon.map(|i| i.into());
        self.fit(&mut t);
        t
    }
    pub fn put(&self, t: &Tag, at: Pos2, k: f32) -> Rect {
        let r = Rect::from_center_size(at, t.size);
        if k < 0.01 {
            return r;
        }
        let s = t.lines[0].1;
        let round = if t.round { (r.height() * 0.5).min(s * 1.1) } else { 2.5 };
        let (fill, edge, w) = match t.sort {
            Sort::Open => (tint(INK, t.ink, 0.1 + 0.2 * t.loud), 0.75 + 0.25 * t.loud, 1.6 + 1.2 * t.loud),
            Sort::Taken => (tint(INK, t.ink, 0.04), 0.32, 1.2),
            Sort::Blocked => (tint(INK, Color32::BLACK, 0.4), 0.3, 1.2),
        };
        self.pen.shade(r.shrink(3.), 9., 0.55 * k);
        if t.loud > 0.5 {
            self.pen.glow(at, r.width() * 0.7, t.ink, 0.22 * k * t.loud);
        }
        self.pen.plate(r, round, fade(fill, 0.96 * k), fade(t.ink, edge * k), w);
        let mut x = r.left() + s * 0.48;
        if let Some((who, side)) = &t.who {
            let m = pos2(x + s * 0.75, at.y);
            if t.sort == Sort::Blocked {
                for d in [vec2(1., 1.), vec2(1., -1.)] {
                    self.pen.s.paint.line_segment([self.pen.cam.at(m - d * s * 0.3), self.pen.cam.at(m + d * s * 0.3)], Stroke::new(2.2, fade(tint(GREY, HOT, 0.45), k)));
                }
            } else {
                who_mark(&self.pen, m, s / 17., who, side, k * if t.sort == Sort::Taken { 0.75 } else { 1. });
            }
            x += s * 1.75;
        }
        let tall: f32 = t.lines.iter().map(|l| l.1 * 1.1).sum();
        let mut y = at.y - tall * 0.5;
        for (l, z, c) in &t.lines {
            self.pen.num(l, pos2(x, y + z * 0.55), Side::Left, *z, *c, *c, k * if t.sort == Sort::Open { 1. } else { 0.82 }, *c, 0.);
            y += z * 1.1;
        }
        if let Some(i) = &t.icon {
            self.pen.icon(false, i, pos2(r.right() - s * 0.95, at.y), s * 1.35, fade(bright(ability_rgb(i)), k));
        }
        r
    }

    /// At rest: every side a node has, right on its edge. Round leads to ours, a spike to theirs.
    /// Bright while it is open, small under what already hangs there, hollow if a neighbour is in the way.
    pub fn teeth(&self, u: &Unit, now: &ShopUnit, k: f32) {
        let tb = self.tb;
        let look = tb.looks().filter(|h| h.unit == u.id);
        for a in &now.arrows {
            let key = if a.from == "trigger" { "t" } else { a.from.as_str() };
            let Some(x) = u.tile(key).filter(|x| x.burn.is_none()) else { continue };
            let seen = look.is_some_and(|h| h.tile == key);
            self.tooth(x.at.x, x.size.x, a, if seen { 1.25 } else { 1. }, k * if seen { 1. } else { 0.85 });
        }
    }
    fn tooth(&self, at: Pos2, size: f32, a: &Arrow, big: f32, k: f32) {
        let s = sort(a);
        let z = size / 64. * big * if s == Sort::Open { 1. } else { 0.72 };
        let k = k * match s {
            Sort::Open => 1.,
            Sort::Taken => 0.7,
            Sort::Blocked => 0.5,
        };
        let d = way(&a.dir);
        let p = at + d * (size * 0.5 + 1.);
        let n = d.rot90();
        let c = side_ink(&a.side);
        let pts: Vec<Pos2> = if a.side == "foe" {
            vec![p + n * 9.5 * z, p + d * 12. * z, p - n * 9.5 * z]
        } else {
            (0..=10).map(|i| p + Vec2::angled(d.angle() + (i as f32 / 10. - 0.5) * TAU * 0.5) * 8.4 * z).collect()
        };
        let pts: Vec<Pos2> = pts.into_iter().map(|p| self.pen.cam.at(p)).collect();
        if s == Sort::Blocked {
            self.pen.s.paint.add(Shape::line(pts, Stroke::new(1.5, fade(c, k))));
        } else {
            self.pen.s.paint.add(Shape::convex_polygon(pts, fade(c, k), Stroke::NONE));
        }
    }

    /// The side of a node the hand is on. In its middle, none.
    fn facing(&self, x: &Tile) -> Option<&'static str> {
        let d = self.tb.hand.at - x.at.x;
        if d.length() < x.size.x * 0.2 {
            return None;
        }
        Some(if d.x.abs() > d.y.abs() { if d.x > 0. { "R" } else { "L" } } else if d.y > 0. { "D" } else { "U" })
    }
    /// Where enemies stand for this unit. Offers stand on their ground, so for them it is the sky.
    pub fn foe_at(&self, u: &Unit, i: usize) -> (Pos2, f32) {
        let o = self.b.offer(i);
        if u.row() { (o, self.b.g.r) } else { (pos2(880. + 145. * i as f32, 84.), self.b.g.r * 0.6) }
    }
    /// Everyone a word can mean, and whether they are here yet.
    pub fn ends(&self, u: &Unit, who: &str, side: &str, fresh: bool) -> Vec<(Pos2, f32)> {
        let tb = self.tb;
        let r = self.b.g.r;
        let mates: Vec<(Pos2, f32)> = tb.row().iter().filter(|o| o.id != u.id).map(|o| (o.at.x, r)).collect();
        match (side, who) {
            (_, "self") => vec![(u.at.x, r * u.size.x)],
            _ if fresh => {
                if side == "foe" {
                    vec![self.foe_at(u, 2)]
                } else {
                    let back = tb.row().iter().map(|o| o.at.x.x - self.b.wide(&o.data) * 0.5).fold(W * 0.5 - self.b.g.gap, f32::min);
                    vec![(pos2((back - r * 1.2).max(r * 0.5), self.b.g.unit_y), r)]
                }
            }
            ("foe", "front") => vec![self.foe_at(u, 0)],
            ("foe", "enemy") => (0..3).map(|i| self.foe_at(u, i)).collect(),
            ("foe", "other") => vec![self.foe_at(u, 1)],
            ("foe", _) => vec![self.foe_at(u, if u.data.trigger == "strike" { 0 } else { 1 })],
            // Alone, an ally is itself.
            _ if mates.is_empty() => vec![(u.at.x, r * u.size.x)],
            _ => mates,
        }
    }
    /// Lights up whoever is meant. One for certain: a whole ring that stays. Any of several: broken rings, and the light jumps between them.
    pub fn light(&self, u: &Unit, all: &[Aimed]) {
        let t = self.t;
        let mut spots: Vec<(Pos2, f32, Vec<&Aimed>)> = vec![];
        for a in all.iter().filter(|a| a.k > 0.02) {
            let ends = self.ends(u, a.who, a.side, a.fresh);
            let lucky = (t * 2.2) as usize % ends.len();
            for (i, (p, r)) in ends.iter().enumerate() {
                let c = side_ink(a.side);
                let any = matches!(a.who, "ally" | "enemy") && ends.len() > 1;
                let rr = r * 1.24;
                if any || a.fresh {
                    let on = if any && i == lucky { 1. } else { 0.5 };
                    for j in 0..12 {
                        let g = j as f32 / 12. + t * 0.03;
                        self.pen.arc(*p, rr, 3.6, g, g + 0.045, c, a.k * on);
                    }
                    self.pen.glow(*p, r * 1.6, c, 0.2 * a.k * on * on);
                } else {
                    self.pen.ring(*p, rr, 4.6, c, 0.95 * a.k);
                    self.pen.glow(*p, r * 1.7, c, 0.17 * a.k);
                }
                match spots.iter_mut().find(|s| (s.0 - *p).length() < 4.) {
                    Some(s) => {
                        if !s.2.iter().any(|b| b.who == a.who && b.side == a.side) {
                            s.2.push(a);
                        }
                    }
                    None => spots.push((*p, *r, vec![a])),
                }
            }
        }
        // The same signs as in the words, on whoever they mean.
        for (p, r, marks) in spots {
            let z = 1.25 * (r / 72.).clamp(0.75, 1.);
            let n = marks.len() as f32;
            for (i, a) in marks.iter().enumerate() {
                let at = p + vec2((i as f32 - (n - 1.) * 0.5) * 42. * z, -r * 1.2);
                let q = Rect::from_center_size(at, vec2(38., 24.) * z);
                self.pen.plate(q, if a.side == "foe" { 2.5 } else { 12. * z }, fade(INK, 0.97 * a.k), fade(side_ink(a.side), a.k), 1.6);
                who_mark(&self.pen, at, 1.1 * z, a.who, a.side, a.k);
            }
        }
    }

    fn line_to(&self, from: Pos2, dir: Vec2, to: Pos2, c: Color32, k: f32, w: f32, dash: bool) {
        let far = (to - from).length();
        let m = from + dir * (far * 0.35).clamp(30., 190.);
        let n = to - vec2(0., (far * 0.45).clamp(40., 260.));
        let pts: Vec<Pos2> = (0..=36).map(|i| super::ropes::cubic(from, m, n, to, i as f32 / 36.)).collect();
        let line: Vec<(Pos2, f32)> = pts.iter().enumerate().map(|(i, p)| {
            let wave = 0.5 + 0.5 * ((i as f32 / 36. * far.max(120.) / 30. - self.t * 2.4) * TAU).sin();
            (*p, k * if dash { 0.12 + 0.9 * smooth(wave * 1.7 - 0.35) } else { 1. })
        }).collect();
        self.pen.s.paint.add(Shape::line(pts.iter().map(|p| self.pen.cam.at(*p)).collect(), Stroke::new(w * 1.6, Color32::from_black_alpha((110. * k.min(1.)) as u8))));
        self.pen.trail(&line, w, c);
        self.pen.trail(&line.iter().map(|p| (p.0, p.1 * 0.18)).collect::<Vec<_>>(), w * 3.4, c);
        let d = (pts[36] - pts[34]).normalized();
        let mut head = epaint::Mesh::default();
        for q in [to + d * 3., to - d * 12. + d.rot90() * 7.5, to - d * 12. - d.rot90() * 7.5] {
            head.colored_vertex(self.pen.cam.at(q), fade(tint(c, Color32::WHITE, 0.3), k));
        }
        head.add_triangle(0, 1, 2);
        self.pen.s.paint.add(Shape::mesh(head));
    }

    /// Everything the current way has to say right now. Returns what the hover card must stay clear of.
    pub fn direct(&self) -> Vec<Rect> {
        let tb = self.tb;
        let mut busy = vec![];
        if tb.fight.is_some() {
            return busy;
        }
        self.versus();
        if let Some(Held::Tile(id, key, _)) = &tb.held {
            if let (Some(u), true) = (tb.unit(id), key != "r") {
                self.choose(u, key);
            }
            return busy;
        }
        let Some(h) = tb.hover.as_ref().filter(|_| tb.held.is_none()) else { return busy };
        let Some(u) = tb.unit(&h.unit) else { return busy };
        let k = 1. - ramp(self.t, h.until + 0.02, 0.12);
        if tb.way == 3 && h.tile != "r" {
            busy.push(self.plan(u, (!h.tile.is_empty()).then_some(h.tile.as_str()), None, k));
        }
        let Some(x) = u.tile(&h.tile) else { return busy };
        // The trigger that waits has its own shape to show.
        let other = (h.tile == "r").then(|| tb.open().map(|m| &m.ways[1 - m.now])).flatten();
        let now: &ShopUnit = other.unwrap_or(&u.data);
        let from = if x.kind == Kind::Ability { h.tile.as_str() } else { "trigger" };
        let sides: Vec<&Arrow> = now.arrows.iter().filter(|a| a.from == from).collect();
        let face = self.facing(x).filter(|d| sides.iter().any(|a| a.dir == *d));
        let loud = |a: &Arrow| if face.is_none_or(|d| d == a.dir) { 1. } else { 0.3 };
        let lit: Vec<Aimed> = sides.iter().map(|a| Aimed { who: &a.who, side: &a.side, fresh: a.fresh, k: k * loud(a) * if sort(a) == Sort::Blocked { 0. } else { 1. } }).collect();
        let taken: Vec<[i32; 2]> = now.spots.iter().copied().chain([[0, 0]]).collect();
        let cell = if from == "trigger" { [0, 0] } else { now.nodes.iter().position(|n| n.key == h.tile).map_or([0, 0], |i| now.spots[i]) };
        self.light(u, &lit);
        // A side the node does not have is a wall.
        for d in ["U", "R", "D", "L"] {
            if !sides.iter().any(|a| a.dir == d) {
                let (v, s) = (way(d), x.size.x);
                let p = x.at.x + v * (s * 0.5 + 7.);
                self.pen.s.paint.line_segment([self.pen.cam.at(p + v.rot90() * s * 0.3), self.pen.cam.at(p - v.rot90() * s * 0.3)], Stroke::new(3., fade(GREY, 0.5 * k)));
            }
        }
        if tb.way < 3 && h.tile != "r" {
            let rest = self.b.g.rest;
            for a in &sides {
                let d = way(&a.dir);
                let icon = a.child.as_ref().and_then(|c| now.nodes.iter().find(|n| n.key == *c)).map(|n| n.ability.as_str());
                let tag = self.side_tag(a, icon, 19., 14, loud(a) * if sort(a) == Sort::Open { 1. } else { 0.4 });
                // Past whatever already stands on that side.
                let mut n = 1;
                while n < 4 && taken.contains(&[cell[0] + d.x as i32 * n, cell[1] + d.y as i32 * n]) {
                    n += 1;
                }
                let gap = (n - 1) as f32 * rest + x.size.x * 0.5 + if n > 1 { 12. } else { 20. };
                let edge = x.at.x + d * gap;
                let at = edge + d * (d.abs().dot(tag.size) * 0.5);
                let at = pos2(at.x.clamp(tag.size.x * 0.5 + 8., W - tag.size.x * 0.5 - 8.), at.y.clamp(tag.size.y * 0.5 + 8., 712. - tag.size.y * 0.5));
                let c = if sort(a) == Sort::Blocked { GREY } else { side_ink(&a.side) };
                // No room out there: it steps down under the row of nodes.
                let own = Rect::from_center_size(x.at.x, Vec2::splat(x.size.x + 8.));
                let at = if Rect::from_center_size(at, tag.size).intersects(own) && d.x != 0. {
                    let low = pos2(at.x, own.bottom() + 6. + tag.size.y * 0.5);
                    self.pen.trail(&[(x.at.x + d * x.size.x * 0.5, k), (pos2(own.center().x + d.x * own.width() * 0.62, low.y - tag.size.y * 0.3), k)], 3.4, c);
                    low
                } else {
                    self.pen.line(x.at.x + d * x.size.x * 0.55, at - d * (d.abs().dot(tag.size) * 0.5), 3.4, c, k * loud(a).max(0.5));
                    at
                };
                if tb.way == 2 && sort(a) != Sort::Blocked {
                    let any = matches!(a.who.as_str(), "ally" | "enemy");
                    for (p, r) in self.ends(u, &a.who, &a.side, a.fresh) {
                        let from = at + d * (d.abs().dot(tag.size) * 0.5);
                        self.line_to(from, d, p - vec2(0., r * 1.32), side_ink(&a.side), k * loud(a).max(0.3) * if any { 0.75 } else { 1. }, 4., any);
                    }
                }
                busy.push(self.put(&tag, at, k * mix(0.6, 1., loud(a))));
            }
        }
        busy
    }

    /// Abilities behind the one in the hand whose target would change: their key, whom before, and the new whom.
    fn stirred<'a>(&self, u: &'a Unit, now: &'a ShopUnit, key: &str) -> Vec<(&'a str, &'a str, &'a super::rules::ShopNode)> {
        now.nodes.iter().filter(|n| n.key != key).filter_map(|n| {
            let was = u.data.nodes.iter().find(|o| o.key == n.key)?;
            (was.whom != n.whom || was.side != n.side).then_some((n.key.as_str(), was.whom.as_str(), n))
        }).collect()
    }
    /// What the ability in the hand would do in each place.
    fn choose(&self, u: &Unit, key: &str) {
        let tb = self.tb;
        let (Some(l), Some(me)) = (&tb.lift, u.tile(key)) else { return };
        let near = tb.place();
        let q = 0.35 + 0.65 * ramp(self.t, tb.grabbed, 0.1);
        let matters = deed(&me.icon, "").1;
        let k = 0.5 + 0.5 * ramp(self.t, tb.aimed, 0.08);
        if let Some(p) = near.filter(|_| matters && tb.way != 2) {
            self.light(u, &[Aimed { who: &p.who, side: &p.side, fresh: p.fresh, k }]);
        }
        let mut solid = match tb.way {
            1 => self.cards(u, me, l, near, q, matters),
            2 => self.beams(u, me, l, near, q, matters),
            _ => {
                self.sockets(u, me, l, near, q, matters);
                self.plan(u, None, Some((me, l, near)), q);
                vec![]
            }
        };
        let Some(p) = near else { return };
        solid.extend(u.tiles.iter().filter(|x| x.burn.is_none()).map(|x| Rect::from_center_size(x.at.x, Vec2::splat(x.size.x + 12.))));
        solid.extend(tb.row().iter().map(|o| Rect::from_center_size(o.at.x, Vec2::splat(self.b.g.r * 2.))));
        // What comes along: whom the others would touch from now on.
        for (id, _, n) in self.stirred(u, &p.unit, key) {
            let (Some(x), true) = (u.tile(id), deed(&u.tile(id).map_or(String::new(), |x| x.icon.clone()), "").1) else { continue };
            let beat = 0.75 + 0.25 * (self.t * 7.).sin();
            let r = Rect::from_center_size(x.at.x, Vec2::splat(x.size.x + 10.));
            self.pen.plate(r, r.width() * 0.26, Color32::TRANSPARENT, fade(GOLD, beat * k), 2.6);
            if tb.way == 3 {
                continue;
            }
            let mut t = self.tag(&format!("now {}", n.whom), 16., 13, &n.who, &n.side, Sort::Open, 0.4);
            t.who = None;
            self.fit(&mut t);
            let r = clear(t.size, x.at.x, &solid);
            self.put(&t, r.center(), k);
            solid.push(r);
        }
        // The whole sentence, right by the hand.
        if tb.way != 3 {
            let (text, _) = deed(&me.icon, &p.whom);
            let mut t = self.tag(&text, 21., 22, &p.who, &p.side, Sort::Open, 1.);
            if !matters {
                t.who = None;
                t.ink = ICE;
                for l in &mut t.lines {
                    l.2 = ICE;
                }
                self.fit(&mut t);
            }
            let here = if tb.fan.is_some() { tb.place_at(u, p) } else { me.at.x };
            let r = clear(t.size, here, &solid);
            self.put(&t, r.center(), k);
        }
    }
    /// A thin tie from a place back to what it would hang on.
    fn tie(&self, u: &Unit, l: &Lift, p: &Place, at: Pos2, half: Vec2, k: f32) {
        let from = if p.parent == "t" { [0, 0] } else { l.bare.nodes.iter().position(|n| n.key == p.parent).map_or([0, 0], |i| l.bare.spots[i]) };
        let base = match &self.tb.fan {
            Some(f) => f.at(from),
            None => u.at.x + self.tb.loft(u) + self.b.cell(&u.data, from),
        };
        let d = way(&p.dir);
        let a = base + d * self.b.size() * 0.52;
        let end = if d.x != 0. { pos2(at.x - d.x * half.x, at.y) } else { pos2(at.x, at.y - d.y * half.y) };
        self.pen.line(a, end, 3., side_ink(&p.side), k);
    }
    /// Way 1: the unit has opened up. Every place is a card with whom it would touch from there.
    fn cards(&self, u: &Unit, me: &Tile, l: &Lift, near: Option<&Place>, q: f32, matters: bool) -> Vec<Rect> {
        let tb = self.tb;
        let mut solid = vec![];
        let Some(f) = &tb.fan else {
            self.sockets(u, me, l, near, q, matters);
            return solid;
        };
        let stands: &[[i32; 2]] = near.map_or(&[], |p| &p.unit.spots);
        let q = q * tb.fan_k;
        for pass in [false, true] {
            for p in l.places.iter().filter(|p| p.before == pass) {
                let on = near.is_some_and(|n| std::ptr::eq(n, p));
                let at = tb.place_at(u, p);
                let c = if matters { side_ink(&p.side) } else { ICE };
                if p.before {
                    // In front of this one: it moves on by one and takes its turn after.
                    if on {
                        self.pen.plate(Rect::from_center_size(at, Vec2::splat(me.size.x + 14.)), 20., Color32::TRANSPARENT, fade(c, q), 3.);
                        continue;
                    }
                    let y = at + vec2(0., me.size.x * 0.5 + 9.);
                    let mut t = self.tag(&if matters { format!("» {}", p.whom) } else { "»".into() }, 14.5, 30, &p.who, &p.side, Sort::Taken, 0.5);
                    t.who = None;
                    self.fit(&mut t);
                    if near.is_none() {
                        solid.push(self.put(&t, y, 0.9 * q));
                    }
                    continue;
                }
                if !on && stands.contains(&p.cell) {
                    continue;
                }
                let k = q * if near.is_none() || on { 1. } else { 0.8 };
                let n = p.stack.1;
                let mut t = if n > 1 { self.tag(&p.whom, 15., 14, &p.who, &p.side, Sort::Open, on as i32 as f32) } else { self.tag(&p.whom, 17., 12, &p.who, &p.side, Sort::Open, on as i32 as f32) };
                t.size.x = (f.step.x - 14.).max(40.);
                t.size.y = t.size.y.max((f.step.y / n as f32 - 10.).min(56.));
                if !matters {
                    t = Tag { lines: vec![("+".into(), 22., ICE)], who: None, ink: ICE, round: true, ..t };
                    t.size = Vec2::splat(34.);
                }
                self.tie(u, l, p, at, t.size * 0.5, 0.75 * k);
                if on {
                    // It stands here now. The sentence says the rest.
                    let r = Rect::from_center_size(at, t.size + Vec2::splat(6.));
                    self.pen.plate(r, if p.side == "foe" { 3. } else { 18. }, fade(tint(INK, c, 0.5), 0.3 * k), fade(tint(c, Color32::WHITE, 0.4), k), 3.4);
                    self.pen.glow(at, 130., c, 0.3 * k);
                    solid.push(r);
                } else {
                    solid.push(self.put(&t, at, k));
                }
            }
        }
        solid
    }
    /// The places at their true size, with only the sign of whom they reach.
    fn sockets(&self, u: &Unit, me: &Tile, l: &Lift, near: Option<&Place>, q: f32, matters: bool) {
        let tb = self.tb;
        for p in &l.places {
            let on = near.is_some_and(|n| std::ptr::eq(n, p));
            let at = tb.place_at(u, p);
            if !on && (at - me.at.x).length() < self.b.g.rest * 0.4 && !me.loose {
                continue;
            }
            let c = if matters { side_ink(&p.side) } else { ICE };
            let k = q * if near.is_none() || on { 1. } else { 0.6 };
            if p.before {
                let r = Rect::from_center_size(at, Vec2::splat(self.b.g.rest * if on { 1.12 } else { 1. }));
                self.pen.plate(r, r.width() * 0.26, Color32::TRANSPARENT, fade(c, if on { 1. } else { 0.5 } * k), if on { 3. } else { 1.8 });
                continue;
            }
            let s = self.b.g.rest * if p.lean == Vec2::ZERO { 0.6 } else { 0.42 } * if on { 1.3 } else { 1. };
            self.tie(u, l, p, at, Vec2::splat(s * 0.5), 0.6 * k);
            let r = Rect::from_center_size(at, Vec2::splat(s));
            self.pen.plate(r, if p.side == "foe" && matters { 3. } else { s * 0.4 }, fade(tint(INK, c, if on { 0.35 } else { 0.12 }), if on { 0.25 } else { 0.92 } * k), fade(c, k), if on { 3.2 } else { 1.8 });
            if on {
                self.pen.glow(at, s * 1.6, c, 0.4 * k);
            } else if matters {
                who_mark(&self.pen, at, s / 36. * 1.05, &p.who, &p.side, k);
            }
        }
    }
    /// Way 2: every place runs to a word, and every word to the units it means. Many places, few words.
    fn beams(&self, u: &Unit, me: &Tile, l: &Lift, near: Option<&Place>, q: f32, matters: bool) -> Vec<Rect> {
        let tb = self.tb;
        self.sockets(u, me, l, near, q, matters);
        let mut solid = vec![];
        if !matters {
            return solid;
        }
        struct Hub<'a> {
            whom: &'a str,
            who: &'a str,
            side: &'a str,
            fresh: bool,
            from: Vec<(Pos2, Vec2, bool)>,
        }
        let mut hubs: Vec<Hub> = vec![];
        for p in &l.places {
            let on = near.is_some_and(|n| std::ptr::eq(n, p));
            let at = tb.place_at(u, p);
            let d = if p.before { vec2(0., -1.) } else { way(&p.dir) };
            let end = (at + d * self.b.g.rest * if p.before { 0.5 } else { 0.32 }, d, on);
            match hubs.iter_mut().find(|h| h.whom == p.whom) {
                Some(h) => h.from.push(end),
                None => hubs.push(Hub { whom: &p.whom, who: &p.who, side: &p.side, fresh: p.fresh, from: vec![end] }),
            }
        }
        // Ours on the left, theirs on the right, as everywhere.
        hubs.sort_by(|a, b| (a.side == "foe").cmp(&(b.side == "foe")).then(a.from[0].0.x.total_cmp(&b.from[0].0.x)));
        let tags: Vec<Tag> = hubs.iter().map(|h| self.tag(h.whom, 20., 14, h.who, h.side, Sort::Open, h.from.iter().any(|f| f.2) as i32 as f32)).collect();
        let ours: f32 = tags.iter().zip(&hubs).filter(|t| t.1.side != "foe").map(|t| t.0.size.x + 18.).sum();
        let all: f32 = tags.iter().map(|t| t.size.x + 18.).sum();
        let mut x = (W * 0.5 - ours).clamp(12., (W - 12. - all).max(12.));
        let mut spots = vec![];
        for t in &tags {
            spots.push(pos2(x + t.size.x * 0.5, 78.));
            x += t.size.x + 18.;
        }
        for pass in [false, true] {
            for ((h, t), at) in hubs.iter().zip(&tags).zip(&spots) {
                let on = h.from.iter().any(|f| f.2);
                if on != pass {
                    continue;
                }
                let k = q * if on { 1. } else if near.is_some() { 0.32 } else { 0.8 };
                let c = side_ink(h.side);
                for (p, d, mine) in &h.from {
                    let kk = if *mine { 1. } else { 0.55 * if near.is_some() { 0.4 } else { 1. } };
                    let to = pos2(at.x, at.y + t.size.y * 0.5);
                    let far = (to - *p).length();
                    let pts: Vec<(Pos2, f32)> = (0..=26).map(|i| (super::ropes::cubic(*p, *p + *d * (far * 0.3).min(90.), to + vec2(0., (far * 0.4).min(110.)), to, i as f32 / 26.), kk * q)).collect();
                    self.pen.trail(&pts, if *mine { 5. } else { 2.6 }, c);
                }
                let any = matches!(h.who, "ally" | "enemy");
                for (p, r) in self.ends(u, h.who, h.side, h.fresh) {
                    let side = if h.side == "foe" { 1. } else { -1. };
                    self.line_to(*at + vec2(side * t.size.x * 0.5, 0.), vec2(side, 0.), p - vec2(0., r * 1.32), c, k * if on { 1. } else { 0.4 }, if on { 4.6 } else { 2.6 }, any);
                }
                solid.push(self.put(t, *at, k.max(0.5 * q)));
                self.light(u, &[Aimed { who: h.who, side: h.side, fresh: h.fresh, k: k * if on { 1. } else { 0.45 } }]);
            }
        }
        solid
    }

    /// Way 3: the whole unit, large, beside the real one. With an ability in the hand it shows every place for it.
    fn plan(&self, u: &Unit, focus: Option<&str>, lift: Option<(&Tile, &Lift, Option<&Place>)>, k: f32) -> Rect {
        let right = u.row();
        let r = Rect::from_min_max(pos2(if right { 652. } else { 14. }, 46.), pos2(if right { W - 14. } else { 628. }, 432.));
        if k < 0.01 {
            return r;
        }
        let near = lift.and_then(|l| l.2);
        let now: &ShopUnit = match lift {
            Some((_, l, near)) => near.map_or(&l.bare, |p| &p.unit),
            None => &u.data,
        };
        self.pen.shade(r, 22., 0.6 * k);
        self.pen.plate(r, 14., fade(Color32::from_rgb(10, 12, 23), 0.97 * k), fade(ICE, 0.45 * k), 1.5);
        // On top: what is looked at, in one sentence.
        let tile = lift.map(|l| l.0).or(focus.and_then(|f| u.tile(f)));
        let mut top = r.top() + 12.;
        if let Some(x) = tile {
            let trigger = x.kind != Kind::Ability;
            let ink = if trigger { LEFT } else { bright(ability_rgb(&x.icon)) };
            self.pen.icon(trigger, &x.icon, pos2(r.left() + 40., r.top() + 40.), 46., fade(ink, k));
            self.pen.num(name_of(&x.icon, trigger), pos2(r.left() + 74., r.top() + 26.), Side::Left, 24., tint(ink, Color32::WHITE, 0.15), ink, k, ink, 0.2);
            let node = near.and_then(|p| p.unit.nodes.iter().find(|n| n.key == x.key)).or(if lift.is_none() { u.data.nodes.iter().find(|n| n.key == x.key) } else { None });
            let line = line_of(&x.icon, trigger);
            let mut at = r.left() + 74.;
            let whom = node.map(|n| (n.whom.as_str(), tint(side_ink(&n.side), Color32::WHITE, 0.25))).unwrap_or(("…", GREY));
            let (a, b) = line.split_once("{}").map_or((line, None), |(a, b)| (a, Some(b)));
            for (s, c) in [(a, ICE), (if b.is_some() { whom.0 } else { "" }, whom.1), (b.unwrap_or(""), ICE)] {
                if !s.is_empty() {
                    self.pen.num(s, pos2(at, r.top() + 54.), Side::Left, 19., c, c, k, c, 0.);
                    at += self.pen.width(s, 19.);
                }
            }
            top = r.top() + 78.;
            self.pen.line(pos2(r.left() + 16., top - 4.), pos2(r.right() - 16., top - 4.), 1.4, ICE, 0.25 * k);
        }
        // The shape, as large as fits, and it does not jump while an ability is on its way.
        let area = Rect::from_min_max(pos2(r.left() + 8., top + 4.), pos2(r.right() - 8., r.bottom() - 8.));
        let mut cells: Vec<[i32; 2]> = vec![[0, 0]];
        match lift {
            Some((_, l, _)) => cells.extend(l.places.iter().flat_map(|p| p.unit.spots.iter().copied().chain([p.cell]))),
            None => cells.extend(now.spots.iter().copied().chain(now.arrows.iter().map(|a| a.at))),
        }
        let of = |i: usize| (cells.iter().map(|c| c[i]).min().unwrap() as f32, cells.iter().map(|c| c[i]).max().unwrap() as f32);
        let ((x0, x1), (y0, y1)) = (of(0), of(1));
        let step = vec2((area.width() / (x1 - x0 + 1.)).min(204.), (area.height() / (y1 - y0 + 1.)).min(100.));
        let mid = vec2((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        let at = |c: [i32; 2]| area.center() + (vec2(c[0] as f32, c[1] as f32) - mid) * step;
        let size = (step.y - 26.).clamp(30., 60.);
        let letters = ((step.x - 16.) / (15. * 0.6)).floor().max(6.) as usize;
        let cap = |s: &str, who: &str, side: &str, sort: Sort, loud: f32, z: f32| {
            let mut t = self.tag(s, z, letters.min(14), who, side, sort, loud);
            if t.size.x > step.x - 6. {
                t.who = None;
                self.fit(&mut t);
            }
            t
        };
        let word = if step.x > 150. { 18. } else { 16. };
        // Links first.
        let held = lift.map(|l| l.0.key.as_str());
        for (n, s) in now.nodes.iter().zip(&now.spots) {
            let p = if n.parent < 0 { [0, 0] } else { now.spots[n.parent as usize] };
            let (a, b) = (at(p), at(*s));
            let d = (b - a).normalized() * size * 0.52;
            self.pen.line(a + d, b - d, 5., bright(ability_rgb(&n.ability)), 0.6 * k);
        }
        let quiet = |key: &str| if focus.is_none_or(|f| f == key) { 1. } else { 0.4 };
        if let Some((me, l, _)) = lift {
            let matters = deed(&me.icon, "").1;
            for p in &l.places {
                let on = near.is_some_and(|n| std::ptr::eq(n, p));
                let (i, n) = p.stack;
                let c = at(p.cell) + vec2(0., (i as f32 - (n as f32 - 1.) * 0.5) * step.y / n as f32);
                if on || p.before || now.spots.contains(&p.cell) {
                    continue;
                }
                let k = k * if near.is_some() { 0.7 } else { 1. };
                let mut t = cap(&p.whom, &p.who, &p.side, Sort::Open, 0.2, if n > 1 { 15. } else { word });
                if !matters {
                    t = Tag { lines: vec![("+".into(), 22., ICE)], who: None, ink: ICE, round: true, size: Vec2::splat(34.), ..t };
                }
                let from = if p.parent == "t" { [0, 0] } else { l.bare.nodes.iter().position(|n| n.key == p.parent).map_or([0, 0], |i| l.bare.spots[i]) };
                if near.is_none() {
                    let d = way(&p.dir);
                    self.pen.line(at(from) + d * size * 0.5, at(from) + d * (d.abs().dot(step) - d.abs().dot(t.size) * 0.5), 3., side_ink(&p.side), 0.7 * k);
                }
                self.put(&t, c, k);
            }
        } else {
            for a in &now.arrows {
                let key = if a.from == "trigger" { "t" } else { a.from.as_str() };
                let kk = k * quiet(key);
                let from = if key == "t" { [0, 0] } else { now.nodes.iter().position(|n| n.key == a.from).map_or([0, 0], |i| now.spots[i]) };
                let d = way(&a.dir);
                let mates: Vec<&Arrow> = now.arrows.iter().filter(|o| o.at == a.at && sort(o) == Sort::Open).collect();
                match sort(a) {
                    Sort::Open => {
                        let i = mates.iter().position(|m| std::ptr::eq(*m, a)).unwrap_or(0);
                        // Where two meet, the one that is looked at has the word.
                        if mates.len() > 1 && focus.is_some_and(|f| f != key && mates.iter().any(|m| m.from == f || m.from == "trigger" && f == "t")) {
                            continue;
                        }
                        let alone = mates.len() == 1 || focus.is_some_and(|f| f == key);
                        let n = if alone { 1. } else { mates.len() as f32 };
                        let c = at(a.at) + vec2(0., if alone { 0. } else { (i as f32 - (n - 1.) * 0.5) * step.y / n });
                        let mut t = cap(&a.says, &a.who, &a.side, Sort::Open, if focus == Some(key) { 1. } else { 0. }, if alone { word } else { 15. });
                        if alone && a.says != a.whom && step.y > 70. {
                            t.lines.extend(wrap(&format!("= {}", a.whom), letters.min(16)).into_iter().map(|l| (l, 14., tint(side_ink(&a.side), Color32::WHITE, 0.3))));
                            self.fit(&mut t);
                        }
                        self.pen.line(at(from) + d * size * 0.5, at(from) + d * (d.abs().dot(step) - d.abs().dot(t.size) * 0.5).max(size * 0.5), 3., side_ink(&a.side), 0.7 * kk);
                        self.put(&t, c, kk);
                    }
                    _ => {}
                }
            }
        }
        // A side that is taken or blocked still says what it is: under the ability that took it, or on its way out.
        let named = |a: &&Arrow| focus == Some(if a.from == "trigger" { "t" } else { a.from.as_str() }) && sort(a) != Sort::Open;
        let onlink: Vec<&Arrow> = if lift.is_none() { now.arrows.iter().filter(named).collect() } else { vec![] };
        // The nodes, each with whom it touches now.
        let stirred: Vec<(&str, &str)> = if near.is_some() { self.stirred(u, now, held.unwrap_or("")).iter().map(|s| (s.0, s.1)).collect() } else { vec![] };
        let kk = k * quiet("t");
        plate(&self.pen, at([0, 0]), size, true, &now.trigger, None, LEFT, 0., kk);
        for (n, s) in now.nodes.iter().zip(&now.spots) {
            let mine = held == Some(n.key.as_str());
            let kk = k * if mine { 1. } else { quiet(&n.key) };
            let c = at(*s);
            let col = bright(ability_rgb(&n.ability));
            if mine || focus == Some(n.key.as_str()) {
                self.pen.glow(c, size * 1.5, col, 0.4 * kk);
            }
            plate(&self.pen, c, size, false, &n.ability, Some(n.level), LEFT, if mine { 0.6 } else { 0. }, kk);
            let side = onlink.iter().find(|a| a.child.as_ref() == Some(&n.key));
            if side.is_none() && !deed(&n.ability, "").1 {
                continue;
            }
            let new = stirred.iter().any(|s| s.0 == n.key);
            let loud = mine || new || side.is_some();
            let (who, team) = side.map_or((&n.who, &n.side), |a| (&a.who, &a.side));
            let mut t = self.tag(&n.whom, 14.5, 30, who, team, if mine || new { Sort::Open } else { Sort::Taken }, if loud { 1. } else { 0. });
            if let Some(a) = side {
                let both = format!("same = {}", a.whom);
                let fits = both.len() as f32 * 0.6 * 13. < step.x - 20.;
                t.lines[0].0 = if a.says == a.whom || !fits { a.says.clone() } else { both };
                t.lines[0].1 = if fits || a.says == a.whom { 14.5_f32.min((step.x - 20.) / (0.6 * t.lines[0].0.len() as f32)) } else { 14.5 };
            }
            let kk = if side.is_some() { k } else { kk };
            t.who = None;
            if new {
                t.ink = GOLD;
                t.lines[0].0 = format!("now {}", t.lines[0].0);
            }
            self.fit(&mut t);
            self.put(&t, c + vec2(0., size * 0.5 + 12.), kk);
        }
        let across = onlink.iter().any(|a| a.child.is_none() && a.dir == "R");
        for a in onlink.into_iter().filter(|a| a.child.is_none()) {
            let d = way(&a.dir);
            let from = at(a.at) - d * step;
            let t = cap(&a.says, &a.who, &a.side, sort(a), 1., 15.);
            let aside = if d.x == 0. { vec2((t.size.x * 0.5 + 8.) * if across { -1. } else { 1. }, 0.) } else { vec2(0., -t.size.y * 0.5 - 6.) };
            self.put(&t, from + d * d.abs().dot(step) * 0.5 + aside, k);
        }
        if focus == Some("t") {
            self.pen.ring(at([0, 0]), size * 0.6, 3., Color32::WHITE, 0.9 * k);
        }
        r
    }

    /// A fusion, before the drop and until the seal: what each trigger would open, side by side.
    fn versus(&self) {
        let tb = self.tb;
        let (ways, now, k, guest) = if let (Aim::Fuse(_), Some(j), Some(v)) = (&tb.aim, &tb.joined, tb.held_unit().and_then(|h| tb.unit(h))) {
            (&**j, None, 0.5 + 0.5 * ramp(self.t, tb.aimed, 0.1), v.data.nodes.iter().map(|n| n.key.clone()).collect::<Vec<_>>())
        } else if let Some(m) = tb.open().filter(|_| !(tb.way == 3 && (tb.hover.as_ref().is_some_and(|h| h.tile != "r") || tb.held.is_some()))) {
            let k = ramp(self.t, m.open.unwrap(), 0.15);
            (&m.ways, Some(m.now), k * if tb.held.is_some() { 0.25 } else { 1. }, m.ghost.data.nodes.iter().map(|n| n.key.clone()).collect())
        } else {
            return;
        };
        if ways[0].trigger == ways[1].trigger && now.is_some() {
            return;
        }
        let one = ways[0].trigger == ways[1].trigger;
        let wide = 292.;
        for (i, w) in ways.iter().enumerate().take(if one { 1 } else { 2 }) {
            let on = now.is_none_or(|n| n == i);
            let k = k * if on { 1. } else { 0.72 };
            let other = &ways[1 - i];
            let sides: Vec<&Arrow> = w.arrows.iter().filter(|a| a.from == "trigger").collect();
            // What the guest's abilities open here, in words if there is room.
            let opens: Vec<&Arrow> = w.arrows.iter().filter(|a| guest.contains(&a.from) && a.child.is_none() && a.free).collect();
            let opens = if guest.len() == 1 { opens } else { vec![] };
            let acts: Vec<_> = w.nodes.iter().filter(|n| deed(&n.ability, "").1).collect();
            let tall = 66. + sides.len() as f32 * 31. + 10. + acts.len() as f32 * 31. + opens.len() as f32 * 26. + 10.;
            let r = Rect::from_min_size(pos2(W - 14. - wide * (2 - i) as f32 - if i == 0 { 10. } else { 0. }, 46.), vec2(wide, tall));
            self.pen.shade(r, 18., 0.6 * k);
            let ink = if on && now.is_some() { LEFT } else { ICE };
            self.pen.plate(r, 12., fade(Color32::from_rgb(10, 12, 23), 0.97 * k), fade(ink, if on { 0.9 } else { 0.4 } * k), if on && now.is_some() { 3. } else { 1.5 });
            self.pen.icon(true, &w.trigger, pos2(r.left() + 32., r.top() + 32.), 42., fade(LEFT, k));
            self.pen.num(name_of(&w.trigger, true), pos2(r.left() + 60., r.top() + 22.), Side::Left, if w.trigger.len() > 5 { 19. } else { 21. }, Color32::WHITE, ICE, k, LEFT, 0.2);
            let line = line_of(&w.trigger, true);
            let z = (218. / (line.len() as f32 * 0.6)).min(15.);
            self.pen.num(line, pos2(r.left() + 60., r.top() + 44.), Side::Left, z, GREY, GREY, k, GREY, 0.);
            let mut y = r.top() + 78.;
            let row = |a: &Arrow, y: f32, z: f32, x: f32, k: f32| {
                let p = pos2(r.left() + x, y);
                self.dart(p, &a.dir, &a.side, z / 18., k);
                who_mark(&self.pen, p + vec2(30., 0.), z / 18., &a.who, &a.side, k);
                let c = tint(side_ink(&a.side), Color32::WHITE, 0.4);
                let text = if a.says == a.whom { a.whom.clone() } else { format!("same = {}", a.whom) };
                let room = (r.right() - p.x - 58.) / (0.6 * text.len() as f32);
                self.pen.num(&text, p + vec2(48., 0.), Side::Left, z.min(room), c, c, k, c, 0.);
            };
            for a in &sides {
                row(a, y, 18., 20., k * if a.child.is_some() { 0.75 } else { 1. });
                if let Some(n) = a.child.as_ref().and_then(|c| w.nodes.iter().find(|n| n.key == *c)) {
                    self.pen.icon(false, &n.ability, pos2(r.right() - 20., y), 25., fade(bright(ability_rgb(&n.ability)), k));
                }
                y += 31.;
            }
            self.pen.line(pos2(r.left() + 14., y - 11.), pos2(r.right() - 14., y - 11.), 1.4, ICE, 0.25 * k);
            y += 10.;
            for n in &acts {
                let same = other.nodes.iter().any(|o| o.key == n.key && o.whom == n.whom);
                if !same && !one {
                    // Here the two differ.
                    self.pen.plate(Rect::from_min_max(pos2(r.left() + 7., y - 14.), pos2(r.right() - 7., y + 14.)), 6., fade(GOLD, 0.1 * k), fade(GOLD, 0.45 * k), 1.2);
                }
                self.pen.icon(false, &n.ability, pos2(r.left() + 24., y), 27., fade(bright(ability_rgb(&n.ability)), k));
                who_mark(&self.pen, pos2(r.left() + 52., y), 1., &n.who, &n.side, k);
                let c = tint(side_ink(&n.side), Color32::WHITE, 0.4);
                let room = (r.right() - r.left() - 82.) / (0.6 * n.whom.len() as f32);
                self.pen.num(&n.whom, pos2(r.left() + 70., y), Side::Left, room.min(18.), c, c, k, c, 0.);
                y += 31.;
                if guest.contains(&n.key) {
                    for a in &opens {
                        row(a, y - 3., 15., 52., 0.9 * k);
                        y += 26.;
                    }
                }
            }
        }
    }
    /// A direction as a sign: a small node with that side lit, as on the table.
    fn dart(&self, at: Pos2, dir: &str, side: &str, z: f32, k: f32) {
        let c = side_ink(side);
        let d = way(dir);
        let n = d.rot90();
        let at = at - d * 2. * z;
        self.pen.plate(Rect::from_center_size(at, Vec2::splat(11. * z)), 2.5 * z, fade(INK, k), fade(GREY, 0.75 * k), 1.4);
        let p = at + d * 6.5 * z;
        let pts: Vec<Pos2> = if side == "foe" {
            vec![p + n * 7. * z, p + d * 8.5 * z, p - n * 7. * z]
        } else {
            (0..=8).map(|i| p + Vec2::angled(d.angle() + (i as f32 / 8. - 0.5) * TAU * 0.5) * 6.4 * z).collect()
        };
        self.pen.s.paint.add(Shape::convex_polygon(pts.into_iter().map(|p| self.pen.cam.at(p)).collect(), fade(c, k), Stroke::NONE));
    }

    /// Which way is on.
    pub fn sign(&self) {
        let k = self.tb.shop;
        if k < 0.02 {
            return;
        }
        let mut x = 16.;
        for (i, name) in WAYS.iter().enumerate() {
            let on = self.tb.way as usize == i + 1;
            let c = if on { Color32::WHITE } else { GREY };
            let kk = k * if on { 1. } else { 0.6 };
            let r = Rect::from_min_size(pos2(x, 10.), vec2(24., 24.));
            self.pen.plate(r, 5., fade(if on { tint(INK, LEFT, 0.3) } else { INK }, kk), fade(if on { LEFT } else { GREY }, kk), 1.5);
            self.pen.num(&format!("{}", i + 1), r.center(), Side::Mid, 17., c, c, kk, c, 0.);
            x += 32.;
            if on {
                self.pen.num(name, pos2(x, 22.), Side::Left, 18., c, c, kk, c, 0.);
                x += self.pen.width(name, 18.) + 16.;
            }
        }
    }
}
