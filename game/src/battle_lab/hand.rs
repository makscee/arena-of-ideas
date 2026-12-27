//! The scripted player: only a cursor path and when the button is down. The table does the rest.
use super::pen::*;
use super::table::*;
use bevy_egui::egui::*;

struct Move {
    from: f32,
    to: f32,
    a: Pos2,
    b: Pos2,
    bend: f32,
    /// Points passed on the way without slowing down.
    via: Vec<Pos2>,
}
pub struct Script {
    moves: Vec<Move>,
    presses: Vec<(f32, bool)>,
    pub end: f32,
}
impl Script {
    fn go(&mut self, b: Pos2, d: f32, bend: f32) {
        let a = self.moves.last().map_or(b, |m| m.b);
        // A person lands a little off, then corrects.
        let i = self.moves.len() as f32;
        let far = (b - a).length();
        let miss = if far > 90. { Vec2::angled(hash(i) * 6.28) * (4. + far * 0.012) + (b - a).normalized() * far * 0.012 } else { Vec2::ZERO };
        let t = self.end;
        let first = if miss == Vec2::ZERO { d } else { d * 0.84 };
        self.moves.push(Move { from: t, to: t + first, a, b: b + miss, bend, via: vec![] });
        if first < d {
            self.moves.push(Move { from: t + first * 0.97, to: t + d + 0.07, a: b + miss, b, bend: 0., via: vec![] });
        }
        self.end = t + d;
    }
    /// One flowing move through several points.
    fn sweep(&mut self, via: &[Pos2], b: Pos2, d: f32) {
        self.go(b, d, 0.);
        let n = self.moves.len();
        let i = if self.moves[n - 1].a == self.moves[n - 1].b || n < 2 || self.moves[n - 2].from < self.end - d - 0.001 { n - 1 } else { n - 2 };
        self.moves[i].via = via.to_vec();
    }
    fn wait(&mut self, d: f32) {
        self.end += d;
    }
    fn down(&mut self) {
        self.presses.push((self.end, true));
        self.end += 0.1;
    }
    fn up(&mut self) {
        self.presses.push((self.end, false));
        self.end += 0.1;
    }
    fn click(&mut self) {
        self.down();
        self.up();
    }
    pub fn at(&self, t: f32) -> Hand {
        let mut p = self.moves[0].b;
        for m in self.moves.iter().take_while(|m| m.from <= t) {
            let u = ramp(t, m.from, m.to - m.from);
            // Speeds up quickly, brakes for longer.
            let u = u.powf(0.86);
            let u = u * u * u * (10. - 15. * u + 6. * u * u);
            if !m.via.is_empty() {
                p = flow(m, u);
                continue;
            }
            let mid = mixp(m.a, m.b, 0.5) + (m.b - m.a).rot90() * m.bend;
            p = bez(m.a, mid, m.b, u);
        }
        let idle = vec2((t * 1.7).sin() + (t * 3.1).cos() * 0.5, (t * 2.3).cos() + (t * 1.1).sin()) * 0.8;
        let down = self.presses.iter().rev().find(|p| p.0 <= t).is_some_and(|p| p.1);
        Hand { at: p + idle, down }
    }

    /// The session of lab/SESSION.md, step by step.
    pub fn session(b: &Board) -> Self {
        let mut s = Self { moves: vec![], presses: vec![], end: 0. };
        let g = b.g;
        let star = |rank: usize, x: f32, y: f32| b.slot(rank) + vec2(x * g.rest, g.rest_y - g.unit_y + y * g.rest);
        let offer = |i: usize| b.offer(i) + vec2(12., 14.);
        let ground = |rank: usize| b.slot(rank) + vec2(6., -14.);
        s.moves.push(Move { from: 0., to: 0.01, a: pos2(1010., 760.), b: pos2(1010., 760.), bend: 0., via: vec![] });

        // 0 deal, 1 what wakes it, and that it starts from nothing
        s.wait(1.05);
        s.go(b.offer(1) + vec2(-g.rest * 0.5 + 9., g.rest_y - g.unit_y + 12.), 0.95, 0.08);
        s.wait(1.75);
        // 2 to the ground
        s.go(offer(1), 0.42, 0.1);
        s.wait(0.12);
        s.down();
        s.sweep(&[pos2(850., 345.), pos2(660., 400.)], ground(0), 1.35);
        s.wait(0.4);
        s.up();
        // 4, 5 quick rerolls
        s.wait(0.42);
        s.go(b.roll() + vec2(3., 5.), 0.85, -0.12);
        s.wait(0.3);
        s.click();
        s.wait(0.72);
        s.click();
        // 6 in front of the first one
        s.wait(0.42);
        s.go(offer(2), 0.42, 0.1);
        s.wait(0.18);
        s.down();
        s.sweep(&[pos2(1010., 330.), pos2(820., 262.), pos2(650., 400.)], ground(0), 1.5);
        s.wait(0.38);
        s.up();
        // 8 along the ground to the front
        s.wait(0.62);
        s.go(b.slot(1) + vec2(8., 10.), 0.5, 0.1);
        s.wait(0.12);
        s.down();
        s.go(b.slot(1) + vec2(30., -18.), 0.2, 0.);
        s.go(ground(0) + vec2(4., 0.), 0.75, 0.04);
        s.wait(0.22);
        s.up();
        // 9 to the back, past everyone
        s.wait(0.42);
        s.go(offer(0), 0.55, -0.1);
        s.wait(0.12);
        s.down();
        s.sweep(&[pos2(705., 425.), pos2(600., 478.), b.slot(0) + vec2(30., -20.)], b.slot(1) + vec2(40., -16.), 1.25);
        s.go(ground(2), 0.8, -0.02);
        s.wait(0.25);
        s.up();
        // 11 along the ground, the row makes room, then up into the stars
        s.wait(0.85);
        s.go(b.slot(2) + vec2(4., 8.), 0.3, 0.);
        s.wait(0.15);
        s.down();
        s.go(b.slot(2) + vec2(20., -16.), 0.22, 0.);
        s.go(b.slot(1) + vec2(24., -16.), 0.85, 0.03);
        s.wait(0.5);
        s.sweep(&[pos2(384., 470.), pos2(398., 360.)], pos2(446., 272.), 1.1);
        // Close enough to feel it. Back off once, then give in.
        s.wait(0.55);
        s.go(pos2(430., 212.), 0.42, 0.);
        s.wait(0.2);
        s.go(pos2(452., 272.), 0.42, 0.);
        s.wait(1.);
        s.up();
        // 12 the small trigger onto the active one
        s.wait(2.);
        let root = star(0, -0.5, 0.);
        s.go(root + b.moon(0) + vec2(3., 4.), 0.62, 0.1);
        s.wait(0.5);
        s.down();
        s.go(root + b.moon(0) + vec2(-16., -18.), 0.3, 0.1);
        s.go(root + vec2(-6., 4.), 0.45, 0.12);
        s.wait(0.42);
        s.up();
        s.wait(1.05);
        // 13 quick reroll
        s.go(b.roll() + vec2(2., 4.), 0.95, -0.1);
        s.wait(0.12);
        s.click();
        s.wait(0.62);
        // 14 from the offers straight into the stars
        s.go(offer(1), 0.52, 0.1);
        s.wait(0.12);
        s.down();
        s.sweep(&[pos2(890., 330.), pos2(740., 262.)], pos2(620., 298.), 1.2);
        s.wait(0.75);
        s.up();
        // 16 what it does, and that nothing comes after it
        s.wait(1.95);
        s.go(star(0, 0.5, -2.) + vec2(8., 12.), 0.6, 0.12);
        s.wait(1.8);
        // 17 out, and in front of the hit
        s.down();
        s.go(star(0, 0.5, -2.) + vec2(52., -26.), 0.42, 0.);
        s.go(star(0, 1.75, -1.75), 0.35, -0.1);
        s.wait(0.42);
        s.go(star(0, 0.5, -1.) + vec2(14., 6.), 0.55, 0.12);
        s.wait(0.65);
        s.up();
        s.wait(1.35);
        // 18 to the back
        s.go(offer(2), 0.8, -0.08);
        s.wait(0.12);
        s.down();
        s.sweep(&[pos2(1010., 320.), pos2(830., 250.), pos2(665., 420.), pos2(585., 505.)], b.slot(0) + vec2(20., -20.), 1.6);
        s.go(ground(2), 1.0, -0.02);
        s.wait(0.45);
        s.up();
        // 19 the loop
        s.wait(1.7);
        s.go(star(2, -0.5, 0.) + vec2(10., 12.), 0.45, -0.1);
        s.wait(2.6);
        // 20
        s.go(b.start() + vec2(4., 6.), 0.95, 0.1);
        s.wait(0.25);
        s.click();
        s.wait(0.3);
        s.go(pos2(760., 780.), 0.9, 0.1);
        s
    }
}
/// A smooth curve through every point, walked at an even speed.
fn flow(m: &Move, u: f32) -> Pos2 {
    let mut k = vec![m.a, m.a];
    k.extend(&m.via);
    k.extend([m.b, m.b]);
    let mut pts = vec![m.a];
    for w in k.windows(4) {
        let [a, b, c, d] = [w[0].to_vec2(), w[1].to_vec2(), w[2].to_vec2(), w[3].to_vec2()];
        for i in 1..=20 {
            let t = i as f32 / 20.;
            pts.push(((b * 2. + (c - a) * t + (a * 2. - b * 5. + c * 4. - d) * t * t + (b * 3. - a - c * 3. + d) * t * t * t) * 0.5).to_pos2());
        }
    }
    let total: f32 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    let mut left = u * total;
    for w in pts.windows(2) {
        let l = (w[1] - w[0]).length();
        if left <= l {
            return mixp(w[0], w[1], left / l.max(0.001));
        }
        left -= l;
    }
    m.b
}
