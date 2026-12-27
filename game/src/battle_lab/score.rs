//! Turns battle events into a timed score. Nothing here draws.
use super::kit::*;
use super::pen::*;
use std::collections::BTreeMap;

pub const W: f32 = 1280.;
/// Fights that are played live from the shop, not one of the filmed battles.
pub const LIVE: usize = 3;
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
    /// Leftovers after the winning kill are not shown.
    pub skip: bool,
}
/// One death. A unit can be brought back and fall again.
#[derive(Clone, Copy)]
pub struct Fall {
    pub at: f32,
    /// When the body lets go, after its death has done all it does.
    pub rest: f32,
    /// When it is revived, far away if never.
    pub back: f32,
}
impl Life {
    pub fn fall(&self, t: f32) -> Option<&Fall> {
        self.falls.iter().find(|f| t >= f.at && t < f.back)
    }
    /// When it last came into being.
    pub fn woke(&self, t: f32) -> f32 {
        self.falls.iter().rev().find(|f| t >= f.back).map_or(self.born, |f| f.back)
    }
    pub fn stands(&self) -> bool {
        self.falls.last().is_none_or(|f| f.back < 1e8)
    }
}
#[derive(Default)]
pub struct Life {
    pub born: f32,
    pub falls: Vec<Fall>,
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
/// One hit joining a hanging number.
pub struct Add {
    pub t: f32,
    pub how: String,
    pub twice: bool,
    pub n: i64,
    /// Ability name, "strike" or "bomb".
    pub key: String,
}
#[derive(Default)]
pub struct Doom {
    pub total: Track,
    pub x: Track,
    pub adds: Vec<Add>,
}
pub struct Hit {
    pub unit: String,
    pub total: i64,
    pub soak: i64,
    pub lost: i64,
    /// Lands here in time. Big slams land smallest first.
    pub at: f32,
    /// Where the number reads after contact, over its own target.
    pub y: f32,
    /// When a bigger neighbour lands it is knocked up to here, a little smaller.
    pub up: f32,
    pub bump: f32,
    pub scale: f32,
    /// Size at contact, squeezed when neighbours are hit too.
    pub tight: f32,
}
/// Seconds a landed number stays readable.
pub fn stay(total: i64) -> f32 {
    0.17 + 0.024 * force(total) + if total > 2000 { 0.75 } else if total > 500 { 0.16 } else { 0. }
}
pub fn force(top: i64) -> f32 {
    (top.min(6000) as f32).powf(0.36)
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
    /// Foot of a straightened ladder. Abilities climb from here, one cell each.
    pub pill_y: f32,
    /// One cell of the resting shape, and the height of its lowest row.
    pub rest: f32,
    pub rest_y: f32,
    pub sky: f32,
    pub stat: f32,
}
/// How much a unit wants of its row: its portrait or the resting shape above it, whichever is wider.
pub fn width(g: &Geo, spots: &[[i32; 2]], k: f32) -> f32 {
    let xs = spots.iter().map(|s| s[0]).chain([0]);
    let cols = xs.clone().max().unwrap() - xs.min().unwrap() + 1;
    (g.r * 2. + g.pad).max(cols as f32 * g.rest) * k
}
fn rows(spots: &[[i32; 2]]) -> i32 {
    let ys = spots.iter().map(|s| s[1]).chain([0]);
    ys.clone().max().unwrap() - ys.min().unwrap() + 1
}
impl Geo {
    /// Table and live fight share this at scale 1.
    pub const BASE: Geo = Geo { r: 55., cell: 64., pad: 20., gap: 66., unit_y: 546., pill_y: 0., rest: 55., rest_y: 0., sky: 88., stat: 32. };
    /// The same table at another scale, with ladders for up to `tall` abilities.
    pub fn fit(k: f32, tall: usize) -> Geo {
        let mut g = Self::BASE;
        g.r *= k;
        g.pad *= k;
        g.rest *= k;
        g.stat *= 1. + (k - 1.) * 0.7;
        // The top of the tallest ladder stays clear of the hanging number.
        let room = g.unit_y - g.r * 1.1 - 185.;
        g.cell = (64. * (1. + (k.min(1.3) - 1.) * 0.5)).min(room / (1.72 + 1.13 * tall as f32));
        g.settle();
        g
    }
    pub fn settle(&mut self) {
        self.pill_y = self.unit_y - self.r * 1.1 - self.cell * 1.2;
        self.rest_y = self.unit_y - self.r * 1.1 - held_size(self.rest) * 0.85 - 11. - self.rest * 0.46;
    }
    /// The scale that keeps the tallest shape on screen.
    pub fn high<'a>(all: impl Iterator<Item = &'a [[i32; 2]]>) -> f32 {
        435. / (80. + 55. * all.map(rows).max().unwrap_or(1) as f32)
    }
    /// The scale at which both rows fit their halves, and the tallest shape stays on screen.
    pub fn scale<'a>(left: impl Iterator<Item = &'a [[i32; 2]]>, right: impl Iterator<Item = &'a [[i32; 2]]>, most: f32) -> f32 {
        let g = Self::BASE;
        let (l, r): (Vec<_>, Vec<_>) = (left.collect(), right.collect());
        let wide = |v: &[&[[i32; 2]]]| v.iter().map(|s| width(&g, s, 1.)).sum::<f32>();
        let k = (W * 0.5 - g.gap - 12.) / wide(&l).max(wide(&r)).max(1.);
        k.min(Self::high(l.into_iter().chain(r))).clamp(0.4, most)
    }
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
pub const BRAKE: f32 = 0.3;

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
    /// When the row closes after each death, by event.
    closes: BTreeMap<usize, f32>,
    pub stops: Vec<Stop>,
    pub end: f32,
    /// Film time before this fight began, so slow things never jump.
    pub base: f32,
    /// Shows under each trigger what its number will start as, and the houses in each rim.
    pub marks: bool,
    /// Most abilities in one unit.
    pub tall: usize,
    /// Slams above this crack the room open.
    pub big: i64,
    /// The biggest slam of the fight.
    pub peak: i64,
    /// Where each portrait is in its own motion, if it has been moving since before the fight.
    pub phases: BTreeMap<String, f32>,
    rests: BTreeMap<String, Vec<f32>>,
}

/// Size of the number a waiting unit holds.
pub fn held_size(rest: f32) -> f32 {
    (rest * 0.53).max(26.)
}
/// Size of a hanging number. It has to feel wrong when it is wrong.
pub fn doom_size(total: i64) -> f32 {
    // Past four digits it stops growing and only gets longer.
    (36. * (total.max(1) as f32).powf(0.205)).min(560. / (0.6 * total.to_string().len() as f32))
}
pub fn text(a: i64, c: i64) -> String {
    if c == 1 { short(a) } else { format!("{}×{}", short(a), short(c)) }
}
/// Runaway loops reach numbers nobody can read in full.
pub fn short(v: i64) -> String {
    match v {
        10_000_000.. => format!("{}M", v / 1_000_000),
        1_000_000.. => format!("{:.1}M", v as f32 / 1e6),
        _ => v.to_string(),
    }
}
fn n(v: &serde_json::Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}

/// How long moments take, 1 is unhurried.
fn pace(b: usize, e: &Event) -> f32 {
    match (b, e.turn, e.round) {
        // Each round of a chain is quicker than the last, so a loop runs away with itself.
        (LIVE, 0 | 1, r) => [0.62, 0.62, 0.56, 0.44, 0.34, 0.27][r.clamp(0, 5) as usize],
        (LIVE, 2, r) => [0.36, 0.34, 0.3, 0.24, 0.2, 0.16][r.clamp(0, 5) as usize],
        (LIVE, ..) => 0.15,
        (0, 0 | 1, _) => 0.74,
        (0, 2, _) => 0.15,
        (0, 3, 0) => 0.15,
        (0, 3, 1) => if e.i < 50 { 0.15 } else { 0.55 },
        (0, 3, _) => 0.45,
        (0, ..) => 0.3,
        (1, 1, 0 | 1) => 0.62,
        (1, 1, 2) => 0.42,
        (1, 1, 3) => 0.38,
        (1, 1, _) => 0.28,
        (1, ..) => 0.14,
        (2, 1, 0 | 1) => 0.5,
        (2, 1, 2) => match e.unit.as_deref() {
            Some("A2") => 0.53,
            Some("A3") => 0.42,
            _ => 0.3,
        },
        (2, 1, 3) => 0.52,
        (2, 1, _) => 0.35,
        (2, 2, 0 | 1) => 0.55,
        (2, 2, 2) => if e.unit.as_deref() == Some("B5") { 0.32 } else { 0.72 },
        _ => 0.55,
    }
}

/// Where a wake came from: the foe that was hurt, the ally that was touched, the one that died.
pub fn source(b: &Battle, ev: usize) -> String {
    let e = &b.events[ev];
    let me = e.unit.as_deref().unwrap();
    let side = &b.unit(me).side;
    let why = &b.events[e.cause.unwrap()];
    match why.kind.as_str() {
        "slam" if e.more["trigger"] == "dealt" => why.more["hits"].as_array().unwrap().iter()
            .filter(|h| b.unit(h["unit"].as_str().unwrap()).side != *side)
            .max_by_key(|h| h["parts"].as_array().unwrap().iter().filter(|p| p["src"] == me).count())
            .map_or(me.into(), |h| h["unit"].as_str().unwrap().into()),
        "node" => why.more["targets"][0]["unit"].as_str().unwrap().into(),
        "death" | "strike" => why.unit.clone().unwrap(),
        _ => me.into(),
    }
}

impl Show {
    pub fn new(i: usize, b: Battle) -> Self {
        let tall = b.units.iter().map(|u| u.nodes.len()).max().unwrap_or(1).max(1);
        let geo = [
            Geo { r: 86., cell: 71., pad: 58., gap: 124., unit_y: 532., pill_y: 0., rest: 74., rest_y: 0., sky: 84., stat: 38. },
            Geo { r: 55., cell: 64., pad: 20., gap: 66., unit_y: 546., pill_y: 0., rest: 55., rest_y: 0., sky: 88., stat: 32. },
            Geo { r: 41., cell: 56., pad: 8., gap: 48., unit_y: 564., pill_y: 0., rest: 45., rest_y: 0., sky: 100., stat: 30. },
            Geo::BASE,
        ][i];
        let peak = b.events.iter().filter(|e| e.kind == "slam").flat_map(|e| e.more["hits"].as_array().unwrap()).map(|h| n(h, "total")).max().unwrap_or(0);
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
            closes: BTreeMap::new(),
            stops: vec![],
            end: 0.,
            base: 0.,
            marks: false,
            tall,
            big: if i == LIVE { (peak / 3).clamp(60, 300) } else { 300 },
            peak,
            phases: BTreeMap::new(),
            rests: BTreeMap::new(),
            b,
        };
        s.time();
        s.lay();
        s.weigh();
        s.land();
        s
    }
    fn time(&mut self) {
        let mut t: f32 = if self.n == 0 { 0.65 } else { 0.5 };
        let mut ready: BTreeMap<String, f32> = BTreeMap::new();
        let evs = self.b.events.clone();
        // A battle ends on its last kill. Whoever that would wake has no one left to hit.
        let fin = evs.iter().rposition(|e| e.kind == "death").unwrap_or(evs.len());
        let mut mourn = 0f32;
        let mut group: Vec<usize> = vec![];
        let mut rests: BTreeMap<String, f32> = BTreeMap::new();
        let mut buried: Vec<(String, f32)> = vec![];
        for (i, e) in evs.iter().enumerate() {
            let p = pace(self.n, e) * [0.86, 0.8, 0.88, 0.8][self.n];
            let unit = e.unit.clone().unwrap_or_default();
            let next = evs.get(i + 1).map(|e| e.kind.as_str()).unwrap_or("");
            let mut c = Cue { at: t, ..default() };
            let acts_late = |from: usize| evs.iter().skip(from).find(|x| x.unit == e.unit && x.kind == "trigger").is_some_and(|x| x.i > fin);
            if matches!(e.kind.as_str(), "trigger" | "node" | "done") && i > fin || e.kind == "queue" && acts_late(i) {
                c.skip = true;
                c.arrive = t;
                self.cues.push(c);
                continue;
            }
            // The dead keep their place until everything their death does is done.
            if !group.is_empty() && !matches!(e.kind.as_str(), "death" | "queue" | "bomb" | "spent") {
                let close = group.iter().map(|g| rests[evs[*g].unit.as_ref().unwrap()]).fold(0., f32::max) + 0.3;
                for g in group.drain(..) {
                    self.closes.insert(g, close);
                }
                if e.kind != "end" {
                    t = t.max(close + 0.12);
                    c.at = t;
                }
            }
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
                    let why = &evs[e.cause.unwrap()];
                    let t0 = match why.kind.as_str() {
                        "strike" => k.land,
                        "death" => k.at + 0.1,
                        "slam" => {
                            let top = self.slams.last().unwrap().top;
                            k.arrive + stay(top) * if top > 99 { 1. } else { 0.85 } + if top > 99 { 0.14 } else { 0. }
                        }
                        _ => k.arrive,
                    };
                    // One cause wakes everyone it wakes at the same moment. Causes take turns.
                    let kin = self.wakes.iter().find(|w| evs[w.ev].cause == e.cause && source(&self.b, w.ev) == source(&self.b, i)).map(|w| w.t0);
                    let burst = self.n == 2 && matches!(why.kind.as_str(), "slam" | "death") && self.slams.last().is_some_and(|s| s.top > 300);
                    let last = self.wakes.last().map_or(-1., |w| w.t0);
                    let t0 = kin.unwrap_or(if burst { t0.max(last + 0.13) } else { t0 });
                    c.at = t0;
                    c.dur = 0.5 * p.max(0.3);
                    if self.n > 0 {
                        c.dur = c.dur.max(0.34);
                    }
                    if self.n == 1 && why.kind == "node" {
                        c.dur = 0.62;
                    }
                    if burst {
                        c.dur = 0.36;
                    }
                    if self.n == LIVE && why.kind == "node" {
                        c.dur = 0.3 + 0.5 * p;
                    }
                    c.arrive = t0 + c.dur;
                    if why.kind == "death" {
                        let r = rests.get_mut(why.unit.as_ref().unwrap()).unwrap();
                        *r = r.max(t0 + c.dur * 0.6);
                        mourn = mourn.max(t0 + 0.3);
                    }
                    ready.insert(unit.clone(), c.arrive);
                    self.wakes.push(Wake { ev: i, unit, t0, t1: c.arrive, until: 1e9, dropped: false });
                }
                "trigger" => {
                    t = t.max(ready.get(&unit).copied().unwrap_or(t) + 0.1 * p);
                    if (self.n, i) == (1, 11) {
                        // Two were woken at once. Let both be seen.
                        t = ready.values().fold(t, |a, b| a.max(*b)) + 0.3;
                    }
                    // After a big slam everyone who woke is in line before the first one acts.
                    if self.n == 2 && e.turn == 1 && self.slams.last().is_some_and(|s| s.top > 300 && self.acts.last().is_some_and(|a| a.start < s.impact)) {
                        t = self.wakes.iter().filter(|w| w.until > 1e8).fold(t, |a, w| a.max(w.t1)) + 0.12;
                    }
                    c.at = t;
                    c.dur = 0.52 * p;
                    let live = self.n == LIVE;
                    // Woken twice, it answers the first call first.
                    let call = if live { self.wakes.iter_mut().find(|w| w.unit == unit && w.until > 1e8) } else { self.wakes.iter_mut().rev().find(|w| w.unit == unit) };
                    if let Some(w) = call {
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
                    if (self.n, i) == (2, 90) {
                        // The last volley is still in the air while the small answer happens.
                        self.cues[85].arrive = t + 0.08;
                        t += 0.42;
                    }
                }
                "spent" => {
                    t = ready.values().fold(t, |a, b| a.max(*b)) + 0.05;
                    c.at = t;
                    for w in self.wakes.iter_mut().filter(|w| w.until > 1e8) {
                        w.until = t + 0.12;
                        w.dropped = true;
                        if let Some(r) = rests.get_mut(&w.unit) {
                            *r = r.max(w.until + 0.2);
                        }
                    }
                    t += if self.b.events[i].round == 3 { 0.4 } else { 0.42 };
                }
                "slam" => {
                    let mut hits: Vec<Hit> = e.more["hits"].as_array().unwrap().iter()
                        .map(|h| Hit {
                            unit: h["unit"].as_str().unwrap().into(),
                            total: n(h, "total"),
                            soak: n(h, "soak"),
                            lost: n(h, "lost"),
                            at: 0.,
                            y: 0.,
                            up: 0.,
                            bump: 1e9,
                            scale: 1.,
                            tight: 0.,
                        }).collect();
                    let top = hits.iter().map(|h| h.total).max().unwrap_or(1);
                    let hold = match top {
                        2000.. => 1.35,
                        1000.. => 0.62,
                        300.. => 0.45,
                        _ if self.n == LIVE && top == self.peak && e.turn == 1 => 0.95,
                        _ if self.n == 0 && e.turn == 1 => 0.5,
                        _ => 0.12 + 0.42 * p,
                    };
                    c.at = t + 0.04;
                    c.arrive = c.at + hold + 0.14;
                    c.dur = c.arrive - t;
                    let mut order: Vec<usize> = (0..hits.len()).collect();
                    order.sort_by_key(|&i| -hits[i].total);
                    let mut at = c.arrive;
                    for w in 0..order.len() {
                        if w > 0 && top > 300 {
                            at -= if hits[order[w]].total > 300 { 0.34 } else { 0.13 };
                        }
                        hits[order[w]].at = at;
                    }
                    self.slams.push(Slam { hold: c.at, impact: c.arrive, hits, top });
                    let still = stay(top);
                    t = c.arrive + still + 0.1 * p;
                    mourn = c.arrive + if top > 2000 { 0.75 } else { still * 0.7 };
                }
                "death" => {
                    // A sacrifice falls the moment it is made.
                    if self.n == LIVE && evs[e.cause.unwrap_or(0)].kind == "node" {
                        mourn = mourn.max(self.cues[e.cause.unwrap()].land);
                    }
                    if self.n == LIVE {
                        for w in self.wakes.iter_mut().filter(|w| w.unit == unit && w.until > 1e8) {
                            w.until = mourn;
                        }
                    }
                    c.at = mourn;
                    c.dur = 0.6;
                    mourn = c.at + 0.3;
                    if let Some(old) = rests.insert(unit.clone(), c.at + 0.16) {
                        buried.push((unit.clone(), old));
                    }
                    group.push(i);
                    t = t.max(c.at + 0.2);
                }
                "bomb" => {
                    let k = self.cues[e.cause.unwrap()];
                    // Swell, burst, and only then fall apart.
                    c.at = k.at + 0.3;
                    c.dur = 0.62;
                    c.arrive = c.at + c.dur;
                    rests.insert(unit.clone(), c.at + 0.3);
                    mourn = c.at + 0.4;
                    t = t.max(c.arrive);
                }
                "end" => {
                    let last = rests.values().fold(0f32, |a, b| a.max(*b));
                    t = t.max(last + 0.3);
                    c.at = t;
                    t += [0.6, 0.65, 2.2, 0.65][self.n];
                }
                _ => {}
            }
            if matches!(e.kind.as_str(), "done" | "slam") && next == "turn" {
                t += 0.4 * p;
            }
            if c.arrive == 0. {
                c.arrive = c.at;
            }
            self.cues.push(c);
        }
        self.end = t;
        if self.n == LIVE {
            for w in self.wakes.iter_mut().filter(|w| w.until > 1e8) {
                w.until = t;
            }
        }
        for (u, r) in buried.into_iter().chain(rests) {
            self.rests.entry(u).or_default().push(r);
        }
    }
    /// Slots, stats, births and deaths.
    fn lay(&mut self) {
        let g = self.geo;
        let mut blow = self.slams.iter();
        for (i, e) in self.b.events.iter().enumerate() {
            let c = self.cues[i];
            if c.skip {
                continue;
            }
            let slam = if e.kind == "slam" { blow.next() } else { None };
            let t = match e.kind.as_str() {
                "queue" | "done" => continue,
                "death" => c.at,
                _ => c.arrive,
            };
            let over = e.kind == "end";
            let sum = |side: &str| e.after.iter().filter(|(id, s)| s.alive && self.b.unit(id).side == side).map(|(id, _)| self.slot(id, 1.)).sum::<f32>();
            let (a, b) = (sum("A"), sum("B"));
            let k = if over { 1180. / (a + b).max(1.) } else { (W * 0.5 - g.gap - 12.) / a.max(b).max(1.) };
            let k = k.clamp(0.95, if over { [1.15, 1.7, 1.75, 1.7][self.n] } else { [1., 1.32, 1.22, 1.32][self.n] });
            let k = if self.n == LIVE {
                let all = &self.b;
                let row = |side: &'static str| e.after.iter().filter(move |(id, s)| s.alive && all.unit(id).side == side).map(move |(id, _)| all.unit(id).spots.as_slice());
                if over {
                    Geo::high(row("A").chain(row("B"))).min(1180. / (a + b).max(1.)).clamp(0.4, 1.7)
                } else {
                    Geo::scale(row("A"), row("B"), 1.32)
                }
            } else {
                k
            };
            let settle = if e.kind == "death" { self.closes.get(&i).copied().unwrap_or(t + 0.4) } else if over { t + 0.1 } else { t - 0.4 };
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
                    let l = self.lives.entry(id.clone()).or_default();
                    if l.x.0.is_empty() {
                        l.born = if i == 0 { -1. } else { t };
                    }
                    if let Some(f) = l.falls.last_mut().filter(|f| f.back > 1e8) {
                        f.back = t.max(f.at);
                    }
                    l.x.set(if l.born == t { t } else { settle }, at);
                    if over {
                        continue;
                    }
                    let t = slam.and_then(|s| s.hits.iter().find(|h| h.unit == *id)).map_or(t, |h| h.at);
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
                let id = e.unit.as_ref().unwrap();
                let l = self.lives.get_mut(id).unwrap();
                let rest = self.rests.get(id).and_then(|r| r.get(l.falls.len())).copied().unwrap_or(c.at);
                l.falls.push(Fall { at: c.at, rest, back: 1e9 });
            }
        }
    }
    /// Room for the portrait or for the resting shape above it, whichever is wider.
    pub fn slot(&self, id: &str, k: f32) -> f32 {
        width(&self.geo, &self.b.unit(id).spots, k)
    }
    pub fn geo_at(&self, t: f32) -> Geo {
        let k = self.room.glide(t, 0.42);
        if self.n == LIVE {
            let mut g = Geo::fit(k, self.tall);
            g.unit_y -= 70. * self.lift.glide(t, 0.6);
            g.settle();
            return g;
        }
        let mut g = self.geo;
        g.r *= k;
        g.pad *= k;
        g.rest *= k;
        g.cell *= 1. + (k.min(1.3) - 1.) * [0.5, 0.5, 0.6, 0.5][self.n];
        g.stat *= 1. + (k - 1.) * 0.7;
        g.unit_y -= 70. * self.lift.glide(t, 0.6);
        g.pill_y = g.unit_y - g.r * 1.1 - g.cell * 1.2;
        g.rest_y = g.unit_y - g.r * 1.1 - held_size(g.rest) * 0.85 - 11. - g.rest * 0.46;
        g
    }
    /// Damage piles up over its target, and never over a neighbour's number.
    fn weigh(&mut self) {
        let mut adds: Vec<(f32, String, i64, bool, String, String)> = vec![];
        for (i, e) in self.b.events.iter().enumerate() {
            let c = self.cues[i];
            if c.skip {
                continue;
            }
            match e.kind.as_str() {
                "strike" => adds.push((c.arrive, e.more["target"].as_str().unwrap().into(), e.a.unwrap(), false, String::new(), "strike".into())),
                "bomb" => {
                    for u in e.more["targets"].as_array().unwrap() {
                        adds.push((c.arrive, u.as_str().unwrap().into(), e.more["n"].as_i64().unwrap(), false, String::new(), "bomb".into()));
                    }
                }
                "node" => {
                    for g in e.more["targets"].as_array().unwrap() {
                        if g.get("damage").is_some() {
                            adds.push((c.arrive, g["unit"].as_str().unwrap().into(), n(g, "damage"), g["exposed"] == true, if g["exposed"] == true { format!("{} ×2", text(n(g, "a") / 2, n(g, "c"))) } else { text(n(g, "a"), n(g, "c")) }, e.more["ability"].as_str().unwrap().into()));
                        }
                    }
                }
                _ => {}
            }
        }
        let mut from = -1.;
        for s in &self.slams {
            let mut sum: BTreeMap<String, i64> = BTreeMap::new();
            for (t, unit, add, twice, how, key) in adds.iter().filter(|a| a.0 > from && a.0 <= s.impact) {
                let v = sum.entry(unit.clone()).or_default();
                *v += add;
                let d = self.dooms.entry(unit.clone()).or_default();
                if d.total.0.is_empty() {
                    d.total.set(-1., 0.);
                }
                d.total.set(*t, *v as f32);
                d.adds.push(Add { t: *t, how: how.clone(), twice: *twice, n: *add, key: key.clone() });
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
                        p.1 = p.1.clamp(p.2 * 0.5 + 30., W - p.2 * 0.5 - 30.);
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
                assert!(self.n == LIVE || got == h.total, "battle {} pending on {} at {}", self.n, h.unit, s.impact);
                let x = self.lives[&h.unit].x.now(s.hold + 0.5).0;
                let d = self.dooms.entry(h.unit.clone()).or_default();
                if got != h.total {
                    // Plague has no hit of its own to wait for: it shows up when it is due.
                    let t = s.hold - 0.02;
                    if d.total.0.is_empty() {
                        d.total.set(-1., 0.);
                    }
                    d.total.set(t, h.total as f32);
                    d.adds.push(Add { t: t.max(from + 0.001), how: String::new(), twice: false, n: (h.total - got).max(1), key: "plague".into() });
                    if got == 0 {
                        d.x.set(t - 0.3, x);
                    }
                }
                d.total.set(h.at, 0.);
            }
            // Whoever is gone before it lands takes nothing.
            for u in sum.keys().filter(|u| !s.hits.iter().any(|h| h.unit == **u)) {
                self.dooms.get_mut(u).unwrap().total.set(s.impact, 0.);
            }
            from = s.impact;
        }
    }
    /// Landed numbers read above their own targets, stacked when they would touch.
    fn land(&mut self) {
        for k in 0..self.slams.len() {
            let at = self.slams[k].impact;
            let g = self.geo_at(at);
            let xs: Vec<f32> = self.slams[k].hits.iter().map(|h| self.x(&h.unit, at)).collect();
            let half = |v: i64| doom_size(v) * 0.3 * v.to_string().len() as f32 + 12.;
            let s = &mut self.slams[k];
            let mut order: Vec<usize> = (0..s.hits.len()).collect();
            order.sort_by_key(|&i| -s.hits[i].total);
            let totals: Vec<i64> = s.hits.iter().map(|h| h.total).collect();
            let ats: Vec<f32> = s.hits.iter().map(|h| h.at).collect();
            let crowd = |i: usize, j: usize| j != i && (xs[j] - xs[i]).abs() < half(totals[j]) + half(totals[i]);
            let mut placed: Vec<(f32, f32, f32, f32)> = vec![];
            for i in order {
                let v = totals[i];
                let base = |h: f32| if v > 2000 { g.unit_y - 14. } else { g.unit_y - g.r * 1.1 - h };
                let tall = doom_size(v) * 0.38 + 7.;
                s.hits[i].y = base(tall);
                let fit = |z: f32| {
                    let (w, h) = (half(v) * z, tall * z);
                    let x = xs[i].clamp(w + 40., W - w - 40.);
                    let mut y = base(h);
                    while let Some(p) = placed.iter().find(|p: &&(f32, f32, f32, f32)| (p.0 - x).abs() < p.2 + w && (p.1 - y).abs() < p.3 + h) {
                        y = p.1 - p.3 - h - if z < 1. { 16. } else { 1. };
                    }
                    (x, y, w, h)
                };
                let mut at = fit(1.);
                if (at.1 - base(tall)).abs() > 1. {
                    if v > 300 {
                        s.hits[i].scale = 0.68;
                        at = fit(0.68);
                    }
                    s.hits[i].bump = (0..totals.len()).filter(|&j| crowd(i, j)).map(|j| ats[j].max(ats[i])).fold(1e9, f32::min);
                }
                s.hits[i].up = at.1;
                placed.push(at);
                s.hits[i].tight = if (0..totals.len()).any(|j| crowd(i, j)) {
                    doom_size(v).min((g.r * 2. + g.pad) * 0.9 / (0.6 * v.to_string().len() as f32))
                } else {
                    doom_size(v)
                };
            }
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
