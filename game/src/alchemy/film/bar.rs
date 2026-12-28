//! The whole fight as one line under the board: whose chain runs, who was hit how hard, who fell, where each turn begins.
//! Drag it to go anywhere. Beside it the steps back and forward.
//! While a fight is new it holds only what was seen, so neither its length nor its end is given away.
use super::*;

/// Ends of the line.
pub const LEFT_END: f32 = 158.;
pub const RIGHT_END: f32 = 1130.;
/// What a press at a place means.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Back,
    Play,
    Forth,
    Line,
    Speed,
    Skip,
}
/// Where each button is, from the left edge of the board.
pub const BUTTONS: [(Press, f32); 5] = [(Press::Back, 30.), (Press::Play, 70.), (Press::Forth, 110.), (Press::Skip, 1178.), (Press::Speed, 1240.)];

/// How much time the line spans while `seen` is all anyone has seen of a fight that lasts `end`.
pub fn span_of(seen: f32, end: f32) -> f32 {
    if seen >= end { end } else { (seen * 1.12).max(14.) }
}
/// A place on the line for a moment, and the other way round.
pub fn x_of(t: f32, end: f32) -> f32 {
    mix(LEFT_END, RIGHT_END, c01(t / end.max(0.01)))
}
pub fn t_of(x: f32, end: f32) -> f32 {
    c01((x - LEFT_END) / (RIGHT_END - LEFT_END)) * end
}
/// `foot` is the height of the line. The line itself is easy to hit, a little above and below it too.
pub fn at(p: Pos2, foot: f32) -> Option<Press> {
    if (p.y - foot).abs() > 17. {
        return None;
    }
    if (LEFT_END - 8.0..=RIGHT_END + 8.).contains(&p.x) {
        return Some(Press::Line);
    }
    BUTTONS.iter().find(|b| (b.1 - p.x).abs() < 20.).map(|b| b.0)
}

/// Everything the line shows, worked out once per fight.
pub struct Line {
    /// Where turns begin.
    pub turns: Vec<f32>,
    /// Chains: from, to, ours, whose, which trigger.
    pub acts: Vec<(f32, f32, bool, String, String)>,
    /// Blows: when, how much hit us and them, and who fell to it.
    pub blows: Vec<(f32, [i64; 2], [usize; 2])>,
    /// Moments where one thing is done and the next has not begun.
    pub steps: Vec<f32>,
}
impl Line {
    pub fn new(s: &Show) -> Self {
        let evs = &s.b.events;
        let side = |id: &str| (s.b.unit(id).side != "A") as usize;
        let mut out = Self { turns: vec![], acts: vec![], blows: vec![], steps: vec![0.] };
        for (e, c) in evs.iter().zip(&s.cues) {
            match e.kind.as_str() {
                "turn" => out.turns.push(c.at),
                "slam" => {
                    let mut sum = [0; 2];
                    for h in e.more["hits"].as_array().into_iter().flatten() {
                        sum[side(h["unit"].as_str().unwrap_or("A1"))] += h["total"].as_i64().unwrap_or(0);
                    }
                    out.blows.push((c.arrive, sum, [0; 2]));
                }
                "death" => {
                    if let Some(b) = out.blows.iter_mut().rev().find(|b| b.0 <= c.at + 0.01) {
                        b.2[side(e.unit.as_deref().unwrap_or("A1"))] += 1;
                    }
                }
                _ => {}
            }
            let stop = match e.kind.as_str() {
                "strike" | "queue" | "bomb" | "summon" => c.arrive,
                "node" if e.a != Some(0) => c.arrive + 0.02,
                "slam" => c.arrive + 0.24,
                "end" => s.end,
                _ => continue,
            };
            out.steps.push(stop);
        }
        for a in &s.acts {
            let u = s.b.unit(&a.unit);
            out.acts.push((a.start, a.done, u.side == "A", a.unit.clone(), u.trigger.clone().unwrap_or_default()));
        }
        // Whatever happens together is one step: its last moment.
        out.steps.sort_by(f32::total_cmp);
        let mut kept: Vec<f32> = vec![];
        for t in out.steps {
            match kept.last_mut() {
                Some(k) if t - *k < 0.16 && *k > 0. => *k = t,
                _ => kept.push(t),
            }
        }
        out.steps = kept;
        out
    }
    pub fn next(&self, t: f32) -> Option<f32> {
        self.steps.iter().copied().find(|s| *s > t + 0.02)
    }
    pub fn before(&self, t: f32) -> f32 {
        self.steps.iter().copied().rev().find(|s| *s < t - 0.02).unwrap_or(0.)
    }
    /// The turn a moment belongs to, from 1.
    pub fn turn(&self, t: f32) -> usize {
        self.turns.partition_point(|x| *x <= t + 0.01).max(1)
    }

    /// The step closest to a moment.
    pub fn nearest(&self, t: f32) -> f32 {
        self.steps.iter().copied().min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())).unwrap_or(0.)
    }
    /// What happens at a moment, in a few words: its turn, then a blow close by or the chain that runs.
    pub fn about(&self, show: &Show, t: f32, reach: f32) -> Vec<(String, Color32)> {
        let mut bits = vec![(format!("{} {}", content::ui("turn"), self.turn(t)), Color32::WHITE)];
        let blow = self.blows.iter().filter(|b| (b.0 - t).abs() < reach).min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()));
        if let Some((_, sum, fell)) = blow {
            for i in [1, 0] {
                if sum[i] > 0 {
                    bits.push(("   ".into(), ICE));
                    bits.push((format!("{} ", content::ui(if i == 0 { "us" } else { "them" })), if i == 0 { LEFT } else { RIGHT }));
                    bits.push((format!("-{}", short(sum[i])), HOT));
                    if fell[i] > 0 {
                        bits.push((format!(", {} {}", fell[i], content::ui("fell")), Color32::WHITE));
                    }
                }
            }
        } else if let Some(a) = self.acts.iter().find(|a| (a.0..=a.1 + 0.03).contains(&t)) {
            bits.push(("   ".into(), ICE));
            bits.push((show.b.unit(&a.3).looks().iter().map(|l| content::called(l)).collect::<Vec<_>>().join(" + "), if a.2 { LEFT } else { RIGHT }));
            bits.push((format!(": {}", content::name(true, &a.4)), Color32::WHITE));
        }
        bits
    }

    /// `now` is where the fight stands, `seen` how far it was ever watched, `span` how much time the line holds, `hand` what the pointer is on.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, pen: &Pen, show: &Show, foot: f32, now: f32, seen: f32, span: f32, hand: Option<Pos2>, on: Option<Press>, held: bool, playing: bool, twice: bool) {
        let whole = seen >= show.end;
        let x = |t: f32| x_of(t, span);
        let near = on == Some(Press::Line) || held;
        let high = if near { 9. } else { 7. };
        let bar = |a: f32, b: f32, c: Color32, k: f32| pen.plate(Rect::from_x_y_ranges(a..=b.max(a + 1.5), foot - high * 0.5..=foot + high * 0.5), 2., fade(c, k), Color32::TRANSPARENT, 0.);
        bar(LEFT_END, RIGHT_END, ICE, 0.1);
        bar(LEFT_END, x(now), ICE, 0.14);
        for (a, b, ours, ..) in self.acts.iter().filter(|a| a.0 <= seen) {
            bar(x(*a), x(b.min(seen)) - 1., if *ours { LEFT } else { RIGHT }, if *a <= now { 0.85 } else { 0.38 });
        }
        // Above the line what hit them, below it what hit us. A white head: somebody fell.
        let blows = || self.blows.iter().filter(|b| b.0 <= seen);
        let top = blows().map(|b| b.1[0].max(b.1[1])).max().unwrap_or(1).max(1);
        for (t, sum, fell) in blows() {
            let k = if *t <= now { 1. } else { 0.5 };
            for (i, dir) in [(1, -1.), (0, 1.)] {
                if sum[i] == 0 {
                    continue;
                }
                let long = 3. + 9. * (sum[i] as f32 / top as f32).powf(0.45);
                let from = pos2(x(*t), foot + dir * high * 0.5);
                pen.line(from, from + vec2(0., dir * long), 2.6, HOT, k);
                if fell[i] > 0 {
                    pen.s.paint.circle_filled(pen.cam.at(from + vec2(0., dir * long)), 3.2, fade(Color32::WHITE, k));
                }
            }
        }
        pen.settled(true);
        for (i, t) in self.turns.iter().enumerate().filter(|t| *t.1 <= seen) {
            let p = pos2(x(*t), foot);
            pen.line(p - vec2(0., 8.), p + vec2(0., 8.), 1.6, ICE, 0.75);
            // Short turns keep only their mark.
            let room = self.turns.get(i + 1).copied().filter(|n| *n <= seen).unwrap_or(if whole { show.end } else { span }) - t;
            if x(room) - LEFT_END > 15. {
                pen.num(&(i + 1).to_string(), p + vec2(4., -10.), Side::Left, 11.5, ICE, ICE, if self.turn(now) == i + 1 { 1. } else { 0.5 }, ICE, 0.);
            }
        }
        let head = pos2(x(now), foot);
        pen.glow(head, 22., Color32::WHITE, 0.4);
        pen.s.paint.circle_filled(pen.cam.at(head), if near { 7.5 } else { 6. }, Color32::WHITE);

        // The buttons.
        let ink = |b: Press| if on == Some(b) { 1. } else { 0.55 };
        let spot = |b: Press| pos2(BUTTONS.iter().find(|x| x.0 == b).unwrap().1, foot);
        let wedge = |c: Pos2, dir: f32, k: f32| {
            let pts = [c + vec2(-5.5 * dir, -7.5), c + vec2(6.5 * dir, 0.), c + vec2(-5.5 * dir, 7.5)].map(|p| pen.cam.at(p));
            pen.s.paint.add(Shape::convex_polygon(pts.to_vec(), fade(ICE, k), Stroke::NONE));
        };
        let post = |c: Pos2, k: f32| pen.line(c - vec2(0., 7.5), c + vec2(0., 7.5), 3., ICE, k);
        let (b, f, p) = (spot(Press::Back), spot(Press::Forth), spot(Press::Play));
        wedge(b, -1., ink(Press::Back));
        post(b - vec2(10., 0.), ink(Press::Back));
        wedge(f, 1., ink(Press::Forth));
        post(f + vec2(10., 0.), ink(Press::Forth));
        if playing {
            post(p - vec2(4., 0.), ink(Press::Play));
            post(p + vec2(4., 0.), ink(Press::Play));
        } else {
            wedge(p, 1.25, ink(Press::Play).max(0.9));
        }
        let s = spot(Press::Skip);
        let k = ink(Press::Skip);
        pen.settled(true);
        if whole {
            // Nothing left to skip: it leads to the sum of the fight.
            pen.num(content::ui("stats"), s, Side::Mid, 16., ICE, ICE, k, ICE, 0.);
        } else {
            wedge(s - vec2(6., 0.), 1., k);
            wedge(s + vec2(5., 0.), 1., k);
            post(s + vec2(14., 0.), k);
        }
        pen.num(if twice { "2×" } else { "1×" }, spot(Press::Speed), Side::Mid, 18., ICE, ICE, ink(Press::Speed).max(if twice { 0.85 } else { 0. }), ICE, 0.);

        // What is under the pointer.
        let Some(h) = hand.filter(|_| near) else { return };
        let t = t_of(h.x, span);
        if t > seen {
            return;
        }
        let bits = self.about(show, t, 5. * span / (RIGHT_END - LEFT_END));
        let cols = vec![vec![Row { bits, ..Default::default() }]];
        let (each, tall) = card::measure(pen, &cols, &TIP);
        let r = Rect::from_min_size(pos2((h.x - each[0] * 0.5).clamp(14., W - 14. - each[0]), foot - 22. - tall), vec2(each[0], tall));
        pen.settled(false);
        card::paint(pen, r, &cols, &each, &TIP, 9., 0., ICE, 1.);
    }
}
pub const TIP: Style = Style { name: 16., line: 16., icon: 18., step: 22., two: false, even: false, mid: false };
