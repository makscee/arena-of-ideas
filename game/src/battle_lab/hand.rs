//! The scripted player: a cursor path and when the button is down. Every move looks up its goal on the live
//! table the moment it begins, as a person would. The table does the rest.
use super::pen::*;
use super::table::*;
use bevy_egui::egui::*;
use std::collections::VecDeque;

struct Move {
    from: f32,
    to: f32,
    a: Pos2,
    b: Pos2,
    bend: f32,
    /// Points passed on the way without slowing down.
    via: Vec<Pos2>,
}
/// Where a move ends. Offsets are in pixels.
#[derive(Clone)]
enum To {
    At(f32, f32),
    Offer(usize),
    /// A thing of a unit: "t", "r" or an ability.
    Tile(&'static str, &'static str, Vec2),
    /// On the ground, where the unit in the hand would stand at this rank.
    Slot(usize),
    Unit(&'static str, Vec2),
    /// Around the middle of a unit's shape.
    Sky(&'static str, Vec2),
    /// The free arrow of an ability or the trigger, for what is in the hand.
    Arrow(&'static str, &'static str),
    Before(&'static str),
    Seal,
}
enum Cue {
    Go(To, f32, f32),
    /// One flowing move through several points.
    Sweep(Vec<To>, To, f32),
    Wait(f32),
    Press(bool),
    /// Another way to read directions.
    Way(u8),
}
pub struct Script {
    todo: VecDeque<Cue>,
    moves: Vec<Move>,
    presses: Vec<(f32, bool)>,
    count: f32,
    pub way: u8,
    pub end: f32,
}
impl Script {
    fn push(&mut self, c: Cue) {
        self.todo.push_back(c);
    }
    fn go(&mut self, to: To, d: f32, bend: f32) {
        self.push(Cue::Go(to, d, bend));
    }
    fn sweep(&mut self, via: &[To], to: To, d: f32) {
        self.push(Cue::Sweep(via.to_vec(), to, d));
    }
    fn wait(&mut self, d: f32) {
        self.push(Cue::Wait(d));
    }
    fn down(&mut self) {
        self.push(Cue::Press(true));
        self.wait(0.1);
    }
    fn up(&mut self) {
        self.push(Cue::Press(false));
        self.wait(0.1);
    }
    fn click(&mut self) {
        self.down();
        self.up();
    }
    pub fn done(&self) -> bool {
        self.todo.is_empty()
    }

    fn find(&self, to: &To, tb: &Table) -> Pos2 {
        let b = &tb.b;
        let lost = || self.moves.last().map_or(pos2(640., 300.), |m| m.b);
        match to {
            To::At(x, y) => pos2(*x, *y),
            To::Offer(i) => b.offer(*i) + vec2(12., 14.),
            To::Tile(u, k, off) => tb.unit(u).and_then(|u| u.tile(k)).map_or_else(lost, |t| t.at.x + *off),
            To::Slot(r) => {
                let held = tb.held_unit();
                let mut w: Vec<f32> = tb.row().iter().filter(|u| Some(u.id.as_str()) != held).map(|u| b.wide(&u.data)).collect();
                let r = (*r).min(w.len());
                w.insert(r, held.and_then(|h| tb.unit(h)).map_or(100., |u| b.wide(&u.data)));
                b.row(&w)[r] + vec2(6., -14.)
            }
            To::Unit(u, off) => tb.unit(u).map_or_else(lost, |u| u.at.x + *off),
            To::Sky(u, off) => tb.unit(u).map_or_else(lost, |u| u.at.x + b.middle(&u.data).0 + *off),
            To::Arrow(from, dir) => {
                let u = tb.units.iter().find(|u| tb.held_tile(&u.id).is_some());
                let l = tb.lift.as_ref();
                u.zip(l).and_then(|(u, l)| l.places.iter().find(|p| p.parent == *from && p.dir == *dir && !p.before).map(|p| tb.place_at(u, p))).map_or_else(lost, |p| p + vec2(5., 7.))
            }
            To::Before(key) => {
                let u = tb.units.iter().find(|u| tb.held_tile(&u.id).is_some());
                let l = tb.lift.as_ref();
                u.zip(l).and_then(|(u, l)| l.places.iter().find(|p| p.parent == *key && p.before).map(|p| tb.place_at(u, p))).map_or_else(lost, |p| p + vec2(6., 5.))
            }
            To::Seal => tb.seal_at().unwrap_or_else(lost) + vec2(3., 5.),
        }
    }
    fn begin(&mut self, b: Pos2, d: f32, bend: f32, via: Vec<Pos2>) {
        let a = self.moves.last().map_or(b, |m| m.b);
        // A person lands a little off, then corrects.
        self.count += 1.;
        let far = (b - a).length();
        let miss = if far > 90. { Vec2::angled(hash(self.count) * 6.28) * (4. + far * 0.012) + (b - a).normalized() * far * 0.012 } else { Vec2::ZERO };
        let t = self.end;
        let first = if miss == Vec2::ZERO { d } else { d * 0.84 };
        self.moves.push(Move { from: t, to: t + first, a, b: b + miss, bend, via });
        if first < d {
            self.moves.push(Move { from: t + first * 0.97, to: t + d + 0.07, a: b + miss, b, bend: 0., via: vec![] });
        }
        self.end = t + d;
    }
    pub fn at(&mut self, t: f32, tb: &Table) -> Hand {
        while t >= self.end {
            match self.todo.pop_front() {
                Some(Cue::Go(to, d, bend)) => {
                    let b = self.find(&to, tb);
                    self.begin(b, d, bend, vec![]);
                }
                Some(Cue::Sweep(via, to, d)) => {
                    let via = via.iter().map(|v| self.find(v, tb)).collect();
                    let b = self.find(&to, tb);
                    self.begin(b, d, 0., via);
                }
                Some(Cue::Wait(d)) => self.end += d,
                Some(Cue::Way(w)) => self.way = w,
                Some(Cue::Press(down)) => self.presses.push((self.end, down)),
                None => break,
            }
        }
        let mut p = self.moves[0].b;
        let from = self.moves.len().saturating_sub(3);
        for m in self.moves[from..].iter().take_while(|m| m.from <= t) {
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
        let down = self.presses.last().is_some_and(|p| p.1);
        Hand { at: p + idle, down }
    }

    /// The film of round 3: the same questions to the same units, in each of the three ways.
    pub fn film() -> Self {
        use To::*;
        let mut s = Self { todo: VecDeque::new(), moves: vec![], presses: vec![], count: 0., way: 1, end: 0. };
        s.moves.push(Move { from: 0., to: 0.01, a: pos2(700., 760.), b: pos2(700., 760.), bend: 0., via: vec![] });
        s.wait(1.3);
        for way in 1..=3 {
            s.push(Cue::Way(way));
            s.wait(0.5);
            // What does this trigger offer? All of it, then one side.
            s.go(Tile("u1", "t", vec2(2., 3.)), 0.8, 0.08);
            s.wait(1.9);
            s.go(Tile("u1", "t", vec2(23., 3.)), 0.25, 0.);
            s.wait(1.1);
            // And this ability? It passes its target on.
            s.go(Tile("u1", "u1", vec2(2., 4.)), 0.4, 0.1);
            s.wait(1.9);
            // An offer answers the same question.
            s.go(Tile("o2", "t", vec2(2., 4.)), 0.6, -0.1);
            s.wait(1.5);
            // The shield comes out: every place at once, then one after another.
            s.go(Tile("u1", "u1c", vec2(4., 6.)), 0.7, 0.1);
            s.wait(0.25);
            s.down();
            s.go(Tile("u1", "u1c", vec2(-46., -40.)), 0.3, 0.);
            s.wait(1.7);
            s.go(Arrow("t", "L"), 0.5, 0.12);
            s.wait(1.2);
            s.go(Arrow("u1", "R"), 0.6, -0.12);
            s.wait(1.2);
            // In front of the other two: both would follow it to someone else.
            s.go(Before("u1b"), 0.5, 0.15);
            s.wait(1.9);
            s.go(Arrow("t", "U"), 0.45, -0.15);
            s.wait(0.5);
            s.up();
            s.wait(0.45);
            // A fusion, looked at before the drop.
            s.go(Offer(1), 0.6, -0.1);
            s.wait(0.1);
            s.down();
            s.sweep(&[At(820., 330.)], Sky("u2", vec2(16., -10.)), 0.9);
            s.wait(2.4);
            if way < 3 {
                s.go(At(930., 520.), 0.6, 0.1);
                s.up();
                s.wait(0.5);
                s.go(At(700., 690.), 0.4, 0.);
            }
        }
        // This time it is made. Both triggers side by side, one swap, the seal.
        s.up();
        s.wait(2.2);
        s.go(Tile("u2", "r", vec2(5., 6.)), 0.5, 0.1);
        s.wait(0.7);
        s.click();
        s.wait(1.9);
        s.go(Seal, 0.45, 0.12);
        s.wait(0.3);
        s.click();
        s.wait(1.2);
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
