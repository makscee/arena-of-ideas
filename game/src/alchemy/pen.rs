//! Drawing primitives: additive light, scalable numbers, bundles of strands.
use super::kit::*;
use bevy_egui::egui::epaint::{Mesh, Vertex, WHITE_UV};
use bevy_egui::egui::*;

pub fn c01(x: f32) -> f32 {
    x.clamp(0., 1.)
}
/// Progress of `t` through a window that starts at `a` and lasts `d`.
pub fn ramp(t: f32, a: f32, d: f32) -> f32 {
    c01((t - a) / d.max(1e-4))
}
pub fn smooth(x: f32) -> f32 {
    let x = c01(x);
    x * x * (3. - 2. * x)
}
pub fn out3(x: f32) -> f32 {
    1. - (1. - c01(x)).powi(3)
}
/// Overshoots, then settles on 1.
pub fn back(x: f32) -> f32 {
    let x = c01(x) - 1.;
    1. + 2.9 * x * x * x + 1.9 * x * x
}
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn mixp(a: Pos2, b: Pos2, t: f32) -> Pos2 {
    a + (b - a) * t
}
pub fn hash(n: f32) -> f32 {
    ((n * 12.9898 + 4.1414).sin() * 43758.547).rem_euclid(1.)
}
pub fn tint(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| mix(x as f32, y as f32, c01(t)) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
/// Light that adds to what is under it.
pub fn light(c: Color32, k: f32) -> Color32 {
    let k = k.max(0.);
    let f = |x: u8| (x as f32 * k).min(255.) as u8;
    Color32::from_rgba_premultiplied(f(c.r()), f(c.g()), f(c.b()), 0)
}
pub fn bez(a: Pos2, m: Pos2, b: Pos2, u: f32) -> Pos2 {
    let v = 1. - u;
    (a.to_vec2() * (v * v) + m.to_vec2() * (2. * u * v) + b.to_vec2() * (u * u)).to_pos2()
}

const ROUND: usize = 144;
/// The corners of a circle, worked out once.
fn round<R>(f: impl FnOnce(&[Vec2]) -> R) -> R {
    thread_local!(static T: Vec<Vec2> = (0..ROUND).map(|i| Vec2::angled(i as f32 / ROUND as f32 * std::f32::consts::TAU)).collect());
    T.with(|t| f(t))
}
#[derive(Clone, Copy)]
pub struct Cam {
    pub shift: Vec2,
    pub zoom: f32,
    pub about: Pos2,
}
impl Cam {
    pub fn at(&self, p: Pos2) -> Pos2 {
        self.about + (p - self.about) * self.zoom + self.shift
    }
}

pub struct Pen<'a, 'b> {
    pub s: &'a mut Stage<'b>,
    pub cam: Cam,
    /// Every readable number drawn this frame, for the overlap check.
    pub seen: std::cell::RefCell<Vec<Seen>>,
    /// Whether what is drawn now has settled, and what it belongs to.
    pub rest: std::cell::Cell<bool>,
    pub of: std::cell::Cell<usize>,
    /// Abilities on screen, and numbers in flight that must not cover them.
    pub solid: std::cell::RefCell<Vec<Rect>>,
    pub flying: std::cell::RefCell<Vec<Flight>>,
    /// What tests ask about cards.
    /// Text never leaves this part of the screen, however hard a hit shakes it.
    pub keep: Option<Rect>,
    /// Icons, for the overlap check only.
    pub icons: std::cell::RefCell<Vec<Seen>>,
}
/// A number on its way. It dissolves into its trail wherever something readable is in the way.
pub struct Flight {
    pub text: String,
    pub at: Pos2,
    pub size: f32,
    pub col: Color32,
    pub alpha: f32,
    pub icon: Option<String>,
}
#[derive(Clone, Copy)]
pub enum Side {
    Left,
    Mid,
    Right,
}

/// Every text is drawn from one of these sizes, in real pixels, and scaled as a mesh to what is asked for.
/// Fixed sizes keep the font texture small in any window: past 80 % egui throws it away and rebuilds all of it,
/// and with sizes that grow with the window that was every single frame.
/// A letter of this font is 0.58 of its size wide. At these sizes that is a whole number of pixels, so egui needs one
/// picture of each letter and not four, and all of them can be made while the page loads.
const CLASSES: [f32; 6] = [12. / 0.58, 20. / 0.58, 30. / 0.58, 50. / 0.58, 80. / 0.58, 150. / 0.58];
/// Something readable on screen.
pub struct Seen {
    pub at: Rect,
    pub what: String,
    /// Settled in its place, not flying, landing or being woken.
    pub rest: bool,
    /// What it belongs to. A badge may sit on its own tile.
    pub of: usize,
}
impl<'a, 'b> Pen<'a, 'b> {
    pub fn new(cam: Cam, s: &'a mut Stage<'b>) -> Self {
        Self {
            s,
            cam,
            seen: Default::default(),
            rest: Default::default(),
            of: Default::default(),
            solid: Default::default(),
            flying: Default::default(),
            keep: None,
            icons: Default::default(),
        }
    }
}
impl Pen<'_, '_> {
    fn v(&self, p: Pos2, c: Color32) -> Vertex {
        Vertex {
            pos: self.cam.at(p),
            uv: WHITE_UV,
            color: c,
        }
    }
    pub fn body(&mut self, mut b: Body) {
        b.at = self.cam.at(b.at);
        b.radius *= self.cam.zoom;
        self.s.body(b);
    }
    /// Soft round light.
    pub fn glow(&self, at: Pos2, r: f32, c: Color32, k: f32) {
        if k < 0.004 || r < 0.5 {
            return;
        }
        let mut m = Mesh::default();
        m.vertices.push(self.v(at, light(c, k)));
        let rings = [(0.18, 0.72), (0.38, 0.4), (0.65, 0.13), (1., 0.)];
        // A small light needs few corners.
        let skip = if r < 18. { 12 } else if r < 60. { 8 } else if r < 150. { 6 } else { 4 };
        let n = ROUND as u32 / skip;
        m.vertices.reserve(1 + 4 * n as usize);
        m.indices.reserve(21 * n as usize);
        round(|round| {
            for (q, a) in rings {
                let c = light(c, k * a);
                for i in 0..n {
                    m.vertices.push(self.v(at + round[(i * skip) as usize] * r * q, c));
                }
            }
        });
        for i in 0..n {
            let j = (i + 1) % n;
            m.add_triangle(0, 1 + i, 1 + j);
            for ring in 0..3u32 {
                let (a, b) = (1 + ring * n, 1 + (ring + 1) * n);
                m.add_triangle(a + i, b + i, b + j);
                m.add_triangle(a + i, b + j, a + j);
            }
        }
        self.s.paint.add(Shape::mesh(m));
    }
    /// Soft dark cover, so numbers read over anything.
    pub fn shade(&self, r: Rect, soft: f32, k: f32) {
        if k < 0.01 {
            return;
        }
        let c = Color32::from_black_alpha((c01(k) * 255.) as u8);
        let mut m = Mesh::default();
        for (e, c) in [(0., c), (soft, Color32::TRANSPARENT)] {
            let q = r.expand(e);
            for p in [q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom()] {
                m.vertices.push(self.v(p, c));
            }
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        for i in 0..4 {
            let j = (i + 1) % 4;
            m.add_triangle(i, i + 4, j + 4);
            m.add_triangle(i, j + 4, j);
        }
        self.s.paint.add(Shape::mesh(m));
    }
    /// A glowing stroke along points. `k` per point.
    pub fn trail(&self, pts: &[(Pos2, f32)], w: f32, c: Color32) {
        let mut m = Mesh::default();
        self.trail_into(&mut m, pts, w, c);
        self.s.paint.add(Shape::mesh(m));
    }
    pub fn trail_into(&self, m: &mut Mesh, pts: &[(Pos2, f32)], w: f32, c: Color32) {
        if pts.len() < 2 {
            return;
        }
        let base = m.vertices.len() as u32;
        for i in 0..pts.len() {
            let d = pts[(i + 1).min(pts.len() - 1)].0 - pts[i.max(1) - 1].0;
            let n = d.normalized().rot90() * w;
            let (p, k) = pts[i];
            m.vertices.push(self.v(p + n, Color32::TRANSPARENT));
            m.vertices.push(self.v(p, light(c, k)));
            m.vertices.push(self.v(p - n, Color32::TRANSPARENT));
        }
        for i in 0..pts.len() as u32 - 1 {
            let a = base + i * 3;
            for s in [0, 1] {
                m.add_triangle(a + s, a + s + 1, a + s + 4);
                m.add_triangle(a + s, a + s + 4, a + s + 3);
            }
        }
    }
    pub fn line(&self, a: Pos2, b: Pos2, w: f32, c: Color32, k: f32) {
        if k > 0.004 {
            self.trail(&[(a, k), (b, k)], w, c);
        }
    }
    pub fn curve(&self, a: Pos2, m: Pos2, b: Pos2, w: f32, c: Color32, k: f32, dash: Option<f32>) {
        let n = 40;
        let mut run = vec![];
        for i in 0..=n {
            let u = i as f32 / n as f32;
            let on = dash.map_or(1., |p| {
                0.35 + 0.65 * (0.5 + 0.5 * ((u * 5. - p) * std::f32::consts::TAU).sin()).powi(3)
            });
            run.push((bez(a, m, b, u), k * on));
        }
        if k > 0.004 {
            self.trail(&run, w, c);
        }
    }
    /// Many strands leave one point together and land on one point together.
    #[allow(clippy::too_many_arguments)]
    pub fn volley(&self, a: Pos2, m: Pos2, b: Pos2, u: f32, count: i64, c: Color32, k: f32) {
        if !(0.0..=1.35).contains(&u) {
            return;
        }
        let n = count.clamp(1, 170) as usize;
        let spread = 5. + 9. * (count.min(4000) as f32).powf(0.42);
        let spread = if count <= 1 { 0. } else { spread };
        let dim = 1. / (n as f32).powf(0.38);
        let fade = 1. - ramp(u, 1., 0.35);
        let axis = (b - a).normalized().rot90();
        let mut mesh = Mesh::default();
        for s in 0..n {
            let lane = if n == 1 {
                0.
            } else {
                (s as f32 / (n - 1) as f32 - 0.5) * 2.
            };
            let wild = 1. + 0.25 * (hash(s as f32) - 0.5);
            let len = 0.34 + 0.12 * hash(s as f32 + 7.);
            let head = u * 1.02;
            let tail = (head - len).max(0.);
            let mut pts = vec![];
            for i in 0..=14 {
                let f = i as f32 / 14.;
                let q = mix(tail, head, f).min(1.);
                let off = axis * lane * spread * wild * (q * std::f32::consts::PI).sin().max(0.).powf(0.7);
                pts.push((bez(a, m, b, q) + off, k * dim * f * f * fade));
            }
            self.trail_into(&mut mesh, &pts, if n == 1 { 5. } else { 2.6 }, c);
        }
        self.s.paint.add(Shape::mesh(mesh));
        if u < 1. {
            let h = bez(a, m, b, u);
            self.glow(h, 26. + spread * 0.7, c, 0.5 * k);
        }
    }
    pub fn ring(&self, at: Pos2, r: f32, w: f32, c: Color32, k: f32) {
        self.arc(at, r, w, 0., 1., c, k);
    }
    /// Part of a circle, clockwise from the top. `from` and `to` in turns.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&self, at: Pos2, r: f32, w: f32, from: f32, to: f32, c: Color32, k: f32) {
        if k < 0.004 || to <= from {
            return;
        }
        // A corner every few pixels.
        let n = (((to - from) * (r * 1.1).clamp(24., 96.)) as usize).max(3);
        let pts: Vec<_> = (0..=n)
            .map(|i| {
                let g = (mix(from, to, i as f32 / n as f32) - 0.25) * std::f32::consts::TAU;
                (at + Vec2::angled(g) * r, k)
            })
            .collect();
        self.trail(&pts, w, c);
    }
    pub fn plate(&self, r: Rect, round: f32, fill: Color32, edge: Color32, w: f32) {
        let r = Rect::from_min_max(self.cam.at(r.min), self.cam.at(r.max));
        self.s
            .paint
            .rect(r, round, fill, Stroke::new(w, edge), StrokeKind::Middle);
    }
    /// A square on its corner, as tall as a round plate of that size and a little more.
    pub fn gem(&self, at: Pos2, size: f32, fill: Color32, edge: Color32, w: f32) {
        let (h, r) = (size * 0.6, size * 0.1);
        let mut pts = vec![];
        for i in 0..4 {
            let out = Vec2::angled((i as f32 - 1.) * std::f32::consts::FRAC_PI_2);
            for j in -3..=3 {
                pts.push(self.cam.at(at + out * (h - r * 1.42) + Vec2::angled(out.angle() + j as f32 / 3. * std::f32::consts::FRAC_PI_4) * r));
            }
        }
        self.s.paint.add(Shape::convex_polygon(pts, fill, Stroke::new(w, edge)));
    }
    /// An ability's icon, turned.
    pub fn turned(&self, key: &str, at: Pos2, size: f32, by: f32, c: Color32) {
        self.s.turned(key, self.cam.at(at), size * self.cam.zoom, by, c);
    }
    pub fn icon(&self, trigger: bool, key: &str, at: Pos2, size: f32, c: Color32) {
        self.s
            .icon(trigger, key, self.cam.at(at), size * self.cam.zoom, c);
    }
    pub fn width(&self, s: &str, size: f32) -> f32 {
        let g = self.galley(s, size);
        g.0.size().x * size / g.1
    }
    fn galley(&self, s: &str, size: f32) -> (std::sync::Arc<Galley>, f32) {
        let real = self.s.ui.ctx().pixels_per_point();
        let class = CLASSES.iter().copied().find(|&c| c >= size * real * 0.98).unwrap_or(CLASSES[5]) / real;
        let g = self
            .s
            .paint
            .layout_no_wrap(s.into(), FontId::new(class, bold()), Color32::WHITE);
        (g, class)
    }
    pub fn travellers(&self) {
        for f in self.flying.take() {
            let at = self.cam.at(f.at);
            let extra = if f.icon.is_some() { f.size * 0.95 } else { 0. };
            let w = self.width(&f.text, f.size);
            let half = vec2(w + extra, f.size * 0.74) * 0.5;
            let gap = |r: &Rect| {
                let d = (at - r.center()).abs() - r.size() * 0.5 - half;
                d.x.max(d.y)
            };
            let k = f.alpha
                * self.seen.borrow().iter().map(|r| smooth(ramp(gap(&r.at), 0., 12.))).fold(1., f32::min)
                * self.solid.borrow().iter().map(|r| smooth(ramp(gap(r), -5., 9.))).fold(1., f32::min);
            if k < 0.02 {
                continue;
            }
            if let Some(key) = &f.icon {
                self.icon(false, key, f.at - vec2(w * 0.5, 0.), f.size * 0.92, fade(f.col, k));
            }
            self.num(&f.text, f.at + vec2(extra * 0.5, 0.), Side::Mid, f.size, Color32::WHITE, tint(f.col, Color32::WHITE, 0.45), k, f.col, 1.1);
        }
    }
    /// Marks what follows as settled or not, as one thing.
    pub fn settled(&self, rest: bool) {
        self.rest.set(rest);
        self.of.set(self.of.get() + 1);
    }
    /// What is off screen, and which settled things touch.
    pub fn check(&self) -> Vec<String> {
        let mut bad = vec![];
        let mut seen = self.seen.take();
        seen.append(&mut self.icons.take());
        for (i, a) in seen.iter().enumerate() {
            let r = a.at;
            if r.min.x < 0. || r.min.y < 0. || r.max.x > self.s.size.x || r.max.y > self.s.size.y {
                bad.push(format!("off {} {:.0},{:.0} to {:.0},{:.0}", a.what, r.min.x, r.min.y, r.max.x, r.max.y));
            }
            for b in &seen[i + 1..] {
                let x = r.intersect(b.at);
                if a.rest && b.rest && a.of != b.of && x.width() > 2. && x.height() > 2. {
                    bad.push(format!("over {} | {} by {:.0}x{:.0}", a.what, b.what, x.width(), x.height()));
                }
            }
        }
        bad
    }
    /// Makes every letter at every size while the page loads. One new letter later on sends the whole texture
    /// to the graphics card again, which is 40 to 100 ms in the middle of a move.
    pub fn warm(&self) {
        let real = self.s.ui.ctx().pixels_per_point();
        let all: String = (' '..='~').chain("×→»…".chars()).collect();
        for c in CLASSES {
            // The largest is only for numbers.
            self.galley(if c > 200. { "0123456789×/+-=→ " } else { &all }, c / real);
        }
    }
    /// Text at any size and with any light, centred by its digits. `lo` colours the feet.
    #[allow(clippy::too_many_arguments)]
    pub fn num(&self, s: &str, at: Pos2, side: Side, size: f32, hi: Color32, lo: Color32, alpha: f32, halo: Color32, k: f32) -> Rect {
        let (g, class) = self.galley(s, size);
        let z = size / class;
        let w = g.size().x * z;
        let left = match side {
            Side::Left => at.x,
            Side::Mid => at.x - w * 0.5,
            Side::Right => at.x - w,
        };
        let mut bounds = Rect::from_min_max(
            pos2(left, at.y - size * 0.37),
            pos2(left + w, at.y + size * 0.37),
        );
        let (mut left, mut at) = (left, at);
        if let Some(keep) = self.keep {
            let (a, b) = (self.cam.at(bounds.min), self.cam.at(bounds.max));
            let push = |a: f32, b: f32, lo: f32, hi: f32| (lo - a).max(0.) - (b - hi).max(0.);
            let by = vec2(push(a.x, b.x, keep.min.x, keep.max.x), push(a.y, b.y, keep.min.y, keep.max.y)) / self.cam.zoom;
            left += by.x;
            at += by;
            bounds = bounds.translate(by);
        }
        if alpha < 0.004 {
            return bounds;
        }
        if alpha > 0.3 {
            let r = Rect::from_min_max(self.cam.at(bounds.min), self.cam.at(bounds.max));
            self.seen.borrow_mut().push(Seen { at: r, what: s.into(), rest: self.rest.get(), of: self.of.get() });
        }
        let [tw, th] = self.s.ui.ctx().fonts(|f| f.font_image_size());
        let mut base = Mesh::default();
        for row in &g.rows {
            let m = &row.visuals.mesh;
            let b = base.vertices.len() as u32;
            for v in &m.vertices {
                let p = v.pos + row.pos.to_vec2();
                base.vertices.push(Vertex {
                    pos: pos2(left, at.y) + vec2(p.x, p.y - g.size().y * 0.5) * z + vec2(0., size * 0.015),
                    uv: pos2(v.uv.x / tw as f32, v.uv.y / th as f32),
                    color: Color32::WHITE,
                });
            }
            base.indices.extend(m.indices.iter().map(|i| i + b));
        }
        let mut all = Mesh::default();
        let mut stamp = |off: Vec2, f: &dyn Fn(Pos2) -> Color32| {
            let b = all.vertices.len() as u32;
            all.vertices.extend(base.vertices.iter().map(|v| Vertex {
                pos: self.cam.at(v.pos + off),
                uv: v.uv,
                color: f(v.pos),
            }));
            all.indices.extend(base.indices.iter().map(|i| i + b));
        };
        // A dark edge first, then light, then the number itself.
        let dark = Color32::from_black_alpha((110. * c01(alpha)) as u8);
        for i in 0..8 {
            let d = Vec2::angled(i as f32 * std::f32::consts::TAU / 8.);
            stamp(d * (size * 0.035).max(1.2), &|_| dark);
        }
        if k > 0.004 {
            for (r, n, a) in [(0.035, 8, 0.105), (0.08, 11, 0.05), (0.135, 13, 0.026)] {
                for i in 0..n {
                    let d = Vec2::angled(i as f32 * std::f32::consts::TAU / n as f32);
                    stamp(d * r * size, &|_| light(halo, a * k * alpha));
                }
            }
        }
        stamp(Vec2::ZERO, &|p| {
            fade(tint(hi, lo, (p.y - at.y) / size * 1.3 + 0.35), alpha)
        });
        self.s.paint.add(Shape::mesh(all));
        bounds
    }
    pub fn plain(&self, s: &str, at: Pos2, side: Side, size: f32, c: Color32, alpha: f32) -> Rect {
        self.num(s, at, side, size, c, c, alpha, c, 0.35)
    }
}
