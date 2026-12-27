//! Turns battle events into a timed score. Nothing here draws.
use super::kit::*;
use super::pen::*;
use std::collections::BTreeMap;

pub const W: f32 = 1280.;
/// Values that change at moments.
#[derive(Default, Clone, Debug)]
pub struct Track(pub Vec<(f32, f32)>);
impl Track {
    pub fn set(&mut self, t: f32, v: f32) {
        if self.0.last().is_none_or(|k| k.1 != v) {
            let t = self.0.last().map_or(t, |k| t.max(k.0));
            self.0.push((t, v));
        }
    }
    /// The value now, and how long ago it changed.
    pub fn now(&self, t: f32) -> (f32, f32) {
        let i = self.0.partition_point(|k| k.0 <= t);
        if i == 0 {
            (self.0.first().map_or(0., |k| k.1), 99.)
        } else {
            let k = self.0[i - 1];
            (k.1, if i == 1 { 99. } else { t - k.0 })
        }
    }
    pub fn glide(&self, t: f32, d: f32) -> f32 {
        let mut v = self.0.first().map_or(0., |k| k.1);
        for k in self.0.iter().take_while(|k| k.0 <= t) {
            v = mix(v, k.1, smooth(ramp(t, k.0, d)));
        }
        v
    }
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Cue {
    pub at: f32,
    pub dur: f32,
    /// The number reaches its ability.
    pub land: f32,
    /// The effect reaches its target. For a slam: the impact.
    pub arrive: f32,
}
#[derive(Default)]
pub struct Life {
    pub born: f32,
    pub dead: Option<f32>,
    pub x: Track,
    pub p: Track,
    pub hp: Track,
    pub max: Track,
    pub sh: Track,
    pub expose: Track,
    pub plague: Track,
    pub bomb: Track,
}
pub struct Act {
    pub unit: String,
    pub trig: usize,
    pub nodes: Vec<usize>,
    pub start: f32,
    pub done: f32,
}
pub struct Wake {
    pub ev: usize,
    pub unit: String,
    pub t0: f32,
    pub t1: f32,
    pub until: f32,
    pub dropped: bool,
}
/// Damage hanging over one unit until a slam.
#[derive(Default)]
pub struct Doom {
    pub total: Track,
    pub x: Track,
    /// What was added: when, how it reads, and whether it was doubled.
    pub adds: Vec<(f32, String, bool)>,
}
pub struct Hit {
    pub unit: String,
    pub total: i64,
    pub soak: i64,
    pub lost: i64,
}
pub struct Slam {
    pub hold: f32,
    pub impact: f32,
    pub hits: Vec<Hit>,
    pub top: i64,
}
#[derive(Clone, Copy)]
pub struct Geo {
    pub r: f32,
    pub cell: f32,
    pub pad: f32,
    pub gap: f32,
    pub unit_y: f32,
    pub pill_y: f32,
    pub row: f32,
    pub sky: f32,
    pub stat: f32,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Thing {
    Doom(String),
    Tile(String, i32),
    Pill(String),
    Body(String),
    Budget,
}
pub enum Card {
    Ability(usize),
    Woken(usize),
    Doom(String),
    Unit(String),
}
pub struct Beat {
    pub from: f32,
    pub to: f32,
    pub thing: Thing,
    pub hot: Vec<Thing>,
    pub card: Card,
}
pub struct Stop {
    pub at: f32,
    pub hold: f32,
    pub beats: Vec<Beat>,
}
pub const BRAKE: f32 = 0.35;

pub struct Show {
    pub n: usize,
    pub b: Battle,
    pub geo: Geo,
    pub room: Track,
    /// Rises once the winners have the floor.
    pub lift: Track,
    pub cues: Vec<Cue>,
    pub lives: BTreeMap<String, Life>,
    pub acts: Vec<Act>,
    pub wakes: Vec<Wake>,
    pub dooms: BTreeMap<String, Doom>,
    pub slams: Vec<Slam>,
    pub stops: Vec<Stop>,
    pub end: f32,
}

/// Size of a hanging number. It has to feel wrong when it is wrong.
pub fn doom_size(total: i64) -> f32 {
    40. * (total.max(1) as f32).powf(0.19)
}
pub fn text(a: i64, c: i64) -> String {
    if c == 1 { a.to_string() } else { format!("{a}×{c}") }
}
fn n(v: &serde_json::Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}

/// How long moments take, 1 is unhurried.
fn pace(b: usize, e: &Event) -> f32 {
    match (b, e.turn, e.round) {
        (0, 0 | 1, _) => 0.76,
        (0, 2, _) => 0.3,
        (0, 3, 0) => 0.3,
        (0, 3, 1) => if e.i < 50 { 0.32 } else { 0.62 },
        (0, 3, _) => 0.55,
        (0, ..) => 0.32,
        (1, 1, 0 | 1) => 0.52,
        (1, 1, 2) => 0.42,
        (1, 1, 3) => 0.38,
        (1, 1, _) => 0.32,
        (1, ..) => 0.2,
        (2, 1, 0 | 1) => 0.5,
        (2, 1, 2) => match e.unit.as_deref() {
            Some("A2") => 0.53,
            Some("A3") => 0.42,
            _ => 0.3,
        },
        (2, 1, 3) => 0.52,
        (2, 1, _) => 0.35,
        (2, 2, 0 | 1) => 0.55,
        (2, 2, 2) => if e.unit.as_deref() == Some("B5") { 0.24 } else { 0.8 },
        _ => 0.55,
    }
}

impl Show {
    pub fn new(i: usize, b: Battle) -> Self {
        let geo = [
            Geo { r: 78., cell: 70., pad: 60., gap: 118., unit_y: 546., pill_y: 0., row: 65., sky: 98., stat: 37. },
            Geo { r: 48., cell: 54., pad: 14., gap: 78., unit_y: 577., pill_y: 470., row: 68., sky: 118., stat: 28. },
            Geo { r: 37., cell: 42., pad: 3., gap: 49., unit_y: 594., pill_y: 502., row: 59., sky: 124., stat: 21. },
        ][i];
        let mut s = Self {
            n: i,
            geo,
            room: Track::default(),
            lift: Track(vec![(-1., 0.)]),
            cues: vec![],
            lives: BTreeMap::new(),
            acts: vec![],
            wakes: vec![],
            dooms: BTreeMap::new(),
            slams: vec![],
            stops: vec![],
            end: 0.,
            b,
        };
        s.time();
        s.lay();
        s.weigh();
        s
    }
    fn time(&mut self) {
        let mut t: f32 = if self.n == 0 { 0.65 } else { 0.5 };
        let mut ready: BTreeMap<String, f32> = BTreeMap::new();
        let evs = self.b.events.clone();
        for (i, e) in evs.iter().enumerate() {
            let p = pace(self.n, e) * [0.86, 0.8, 0.88][self.n];
            let unit = e.unit.clone().unwrap_or_default();
            let next = evs.get(i + 1).map(|e| e.kind.as_str()).unwrap_or("");
            let mut c = Cue { at: t, ..default() };
            match e.kind.as_str() {
                "turn" => t += 0.35 * p,
                "strike" => {
                    c.dur = 0.62 * p;
                    c.land = t + 0.2 * p;
                    c.arrive = t + c.dur;
                    if next != "strike" {
                        t += 0.66 * p;
                    }
                }
                "queue" => {
                    let k = self.cues[e.cause.unwrap()];
                    let t0 = match evs[e.cause.unwrap()].kind.as_str() {
                        "strike" => k.land,
                        "death" => k.at + 0.12,
                        "slam" => t.min(k.arrive + 1.2) - if self.slams.last().unwrap().top > 2000 { 0. } else { 0.22 } * p.max(0.5),
                        _ => k.arrive,
                    };
                    // Numbers leaving one place leave one after another.
                    let kin = evs[..i].iter().filter(|q| q.kind == "queue" && q.cause == e.cause).count();
                    let t0 = t0 + 0.09 * kin as f32;
                    c.at = t0;
                    c.dur = 0.5 * p.max(0.5);
                    c.arrive = t0 + c.dur;
                    ready.insert(unit.clone(), c.arrive);
                    self.wakes.push(Wake { ev: i, unit, t0, t1: c.arrive, until: 1e9, dropped: false });
                }
                "trigger" => {
                    t = t.max(ready[&unit] + 0.1 * p);
                    c.at = t;
                    c.dur = 0.52 * p;
                    if let Some(w) = self.wakes.iter_mut().rev().find(|w| w.unit == unit) {
                        w.until = t;
                    }
                    self.acts.push(Act { unit, trig: i, nodes: vec![], start: t, done: t });
                    t += c.dur;
                }
                "node" => {
                    let total = (e.a.unwrap_or(1) * e.c.unwrap_or(1)).max(1) as f32;
                    let d = 0.74 * p * (1. + 0.13 * total.log10());
                    c.dur = d;
                    c.land = t + 0.3 * d;
                    c.arrive = t + 0.92 * d;
                    t += d;
                    // Room to stop and look.
                    if (self.n, i) == (1, 29) || (self.n, i) == (2, 46) {
                        t += 0.4;
                    }
                    self.acts.last_mut().unwrap().nodes.push(i);
                }
                "done" => {
                    t += 0.14 * p;
                    self.acts.last_mut().unwrap().done = t;
                }
                "spent" => {
                    t = ready.values().fold(t, |a, b| a.max(*b)) + 0.05;
                    c.at = t;
                    for w in self.wakes.iter_mut().filter(|w| w.until > 1e8) {
                        w.until = t + 0.12;
                        w.dropped = true;
                    }
                    t += if self.b.events[i].round == 3 { 0.75 } else { 0.55 };
                }
                "slam" => {
                    let hits: Vec<_> = e.more["hits"].as_array().unwrap().iter()
                        .map(|h| Hit {
                            unit: h["unit"].as_str().unwrap().into(),
                            total: n(h, "total"),
                            soak: n(h, "soak"),
                            lost: n(h, "lost"),
                        }).collect();
                    let top = hits.iter().map(|h| h.total).max().unwrap_or(1);
                    let big = (top as f32).log10();
                    let hold = match (self.n, e.turn) {
                        (2, _) if top > 2000 => 1.15,
                        (2, _) if top > 1000 => 0.9,
                        (2, _) if top > 300 => 0.6,
                        (0, 1) => 0.55,
                        _ => 0.14 + 0.45 * p,
                    };
                    c.at = t + 0.04;
                    c.arrive = c.at + hold + 0.14;
                    c.dur = c.arrive - t;
                    self.slams.push(Slam { hold: c.at, impact: c.arrive, hits, top });
                    // The biggest ones stop the world for a moment.
                    let awe = if top > 2000 { 0.7 } else if top > 1000 { 0.25 } else { 0. };
                    t = c.arrive + (0.24 + 0.13 * big) * p.max(0.55) + awe;
                }
                "death" => {
                    let k = self.cues[e.cause.unwrap()];
                    c.at = t.min(k.arrive + 0.34).max(if self.slams.last().unwrap().top > 1000 { k.arrive + 0.45 } else { 0. });
                    c.dur = 0.6;
                    t += 0.16 * p;
                    if next == "turn" || next == "end" || next == "slam" {
                        t += 0.5 * p;
                    }
                }
                "bomb" => {
                    let k = self.cues[e.cause.unwrap()];
                    c.at = k.at + 0.22;
                    c.dur = 0.62 * p.max(0.5);
                    c.arrive = c.at + c.dur;
                    t = t.max(c.arrive);
                }
                "end" => {
                    t += 0.25;
                    c.at = t;
                    t += [0.75, 0.75, 1.9][self.n];
                }
                _ => {}
            }
            if matches!(e.kind.as_str(), "done" | "slam" | "death") && next == "turn" {
                t += 0.4 * p;
            }
            if c.arrive == 0. {
                c.arrive = c.at;
            }
            self.cues.push(c);
        }
        self.end = t;
    }
    /// Slots, stats, births and deaths.
    fn lay(&mut self) {
        let g = self.geo;
        for (i, e) in self.b.events.iter().enumerate() {
            let c = self.cues[i];
            let t = match e.kind.as_str() {
                "queue" | "done" => continue,
                "death" => c.at,
                _ => c.arrive,
            };
            let over = e.kind == "end";
            let sum = |side: &str| e.after.iter().filter(|(id, s)| s.alive && self.b.unit(id).side == side).map(|(id, _)| self.slot(id, 1.)).sum::<f32>();
            let (a, b) = (sum("A"), sum("B"));
            let k = if over { 1180. / (a + b).max(1.) } else { (W * 0.5 - g.gap - 12.) / a.max(b).max(1.) };
            let k = k.clamp(1., if over { [1.15, 1.7, 1.75][self.n] } else { [1., 1.42, 1.4][self.n] });
            let settle = if e.kind == "death" { t + 0.42 } else if over { t + 0.1 } else { t - 0.2 };
            self.room.set(settle, k);
            self.lift.set(settle, if over { 1. } else { 0. });
            for side in ["A", "B"] {
                let mut row: Vec<_> = e.after.iter()
                    .filter(|(id, s)| s.alive && self.b.unit(id).side == side).collect();
                row.sort_by_key(|(_, s)| s.rank);
                let mut x = if over { -(a + b) * k * 0.5 } else { g.gap };
                for (id, st) in row {
                    let w = self.slot(id, k);
                    let at = W * 0.5 + (x + w * 0.5) * if side == "A" { -1. } else { 1. };
                    x += w;
                    let l = self.lives.entry(id.clone()).or_insert_with(|| Life {
                        born: if i == 0 { -1. } else { t },
                        ..default()
                    });
                    l.x.set(if l.born == t { t } else { settle }, at);
                    l.p.set(t, st.p as f32);
                    l.hp.set(t, st.hp.max(0) as f32);
                    l.max.set(t, st.max as f32);
                    l.sh.set(t, st.sh as f32);
                    l.expose.set(t, st.expose as f32);
                    l.plague.set(t, st.plague as f32);
                    l.bomb.set(t, st.bomb as f32);
                }
            }
            if e.kind == "death" {
                self.lives.get_mut(e.unit.as_ref().unwrap()).unwrap().dead = Some(c.at);
            }
        }
    }
    pub fn slot(&self, id: &str, k: f32) -> f32 {
        let u = self.b.unit(id);
        let xs = u.spots.iter().map(|s| s[0]).chain([0]);
        let cols = xs.clone().max().unwrap() - xs.min().unwrap() + 1;
        ((cols as f32 * self.geo.cell).max(self.geo.r * 2. + 10.) + self.geo.pad) * k
    }
    pub fn geo_at(&self, t: f32) -> Geo {
        let k = self.room.glide(t, 0.42);
        let mut g = self.geo;
        g.r *= k;
        g.cell *= k;
        g.pad *= k;
        g.stat *= 1. + (k - 1.) * 0.7;
        g.unit_y -= (g.r - self.geo.r) * 0.95 + 95. * self.lift.glide(t, 0.42);
        g.pill_y = g.unit_y - g.r * 1.1 - g.cell * 0.93 - 3.;
        g
    }
    /// Damage piles up over its target, and never over a neighbour's number.
    fn weigh(&mut self) {
        let mut adds: Vec<(f32, String, i64, bool, String)> = vec![];
        for (i, e) in self.b.events.iter().enumerate() {
            let c = self.cues[i];
            match e.kind.as_str() {
                "strike" => adds.push((c.arrive, e.more["target"].as_str().unwrap().into(), e.a.unwrap(), false, String::new())),
                "bomb" => {
                    for u in e.more["targets"].as_array().unwrap() {
                        adds.push((c.arrive, u.as_str().unwrap().into(), e.more["n"].as_i64().unwrap(), false, String::new()));
                    }
                }
                "node" => {
                    for g in e.more["targets"].as_array().unwrap() {
                        if g.get("damage").is_some() {
                            adds.push((c.arrive, g["unit"].as_str().unwrap().into(), n(g, "damage"), g["exposed"] == true, text(n(g, "a"), n(g, "c"))));
                        }
                    }
                }
                _ => {}
            }
        }
        let mut from = -1.;
        for s in &self.slams {
            let mut sum: BTreeMap<String, i64> = BTreeMap::new();
            for (t, unit, add, twice, how) in adds.iter().filter(|a| a.0 > from && a.0 <= s.impact) {
                let v = sum.entry(unit.clone()).or_default();
                *v += add;
                let d = self.dooms.entry(unit.clone()).or_default();
                if d.total.0.is_empty() {
                    d.total.set(-1., 0.);
                }
                d.total.set(*t, *v as f32);
                if !how.is_empty() {
                    d.adds.push((*t, how.clone(), *twice));
                }
                let mut place: Vec<(String, f32, f32)> = sum.iter()
                    .map(|(u, v)| {
                        let w = doom_size(*v) * 0.6 * v.to_string().len() as f32 + if *v > 99 { 50. } else { 34. };
                        (u.clone(), self.lives[u].x.now(t + 0.5).0, w)
                    }).collect();
                place.sort_by(|a, b| a.1.total_cmp(&b.1));
                for _ in 0..60 {
                    for i in 1..place.len() {
                        let over = (place[i - 1].2 + place[i].2) * 0.5 - (place[i].1 - place[i - 1].1);
                        if over > 0. {
                            place[i - 1].1 -= over * 0.5;
                            place[i].1 += over * 0.5;
                        }
                    }
                    for p in &mut place {
                        p.1 = p.1.clamp(p.2 * 0.5 + 16., W - p.2 * 0.5 - 16.);
                    }
                }
                for (u, x, _) in place {
                    let d = self.dooms.get_mut(&u).unwrap();
                    // A new number starts where it belongs, an old one makes room.
                    let fresh = d.x.0.last().is_none_or(|k| k.0 <= from);
                    d.x.set(if fresh { from + 0.01 } else { *t - 0.2 }, x);
                }
            }
            for h in &s.hits {
                let got = sum.get(&h.unit).copied().unwrap_or(0);
                assert_eq!(got, h.total, "battle {} pending on {} at {}", self.n, h.unit, s.impact);
                self.dooms.get_mut(&h.unit).unwrap().total.set(s.impact, 0.);
            }
            from = s.impact;
        }
    }
    pub fn x(&self, id: &str, t: f32) -> f32 {
        self.lives[id].x.glide(t, 0.42)
    }
    pub fn act(&self, t: f32) -> Option<&Act> {
        self.acts.iter().rev().find(|a| t >= a.start && t < a.done)
    }
    pub fn length(&self) -> f32 {
        self.end + self.stops.iter().map(|s| s.hold + BRAKE).sum::<f32>()
    }
    /// Battle time at a film time, plus how far into which inspection we are.
    pub fn clock(&self, f: f32) -> (f32, Option<(usize, f32)>) {
        let (mut film, mut tau) = (0., 0.);
        for (i, s) in self.stops.iter().enumerate() {
            let begin = film + (s.at - BRAKE * 0.5 - tau);
            let frozen = begin + BRAKE;
            let release = frozen + s.hold;
            let near = (f > begin - 1.3 && f < release + 1.).then_some((i, f - begin));
            if f < begin {
                return (tau + f - film, near);
            }
            if f < frozen {
                let x = (f - begin) / BRAKE;
                return (s.at - BRAKE * 0.5 + BRAKE * (x - x * x * 0.5), near);
            }
            if f < release {
                return (s.at, near);
            }
            if f < release + BRAKE {
                let x = (f - release) / BRAKE;
                return (s.at + BRAKE * x * x * 0.5, near);
            }
            film = release + BRAKE;
            tau = s.at + BRAKE * 0.5;
            if near.is_some() {
                return (tau + f - film, near);
            }
        }
        (tau + f - film, None)
    }
}
fn default<T: Default>() -> T {
    T::default()
}
