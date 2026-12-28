//! Turns battle events into a timed score. Nothing here draws.
use super::kit::*;
use super::pen::*;
use std::collections::BTreeMap;

pub const W: f32 = 1280.;
/// Values that change at moments. Exact, so a billion is still that billion.
#[derive(Default, Clone, Debug)]
pub struct Track(pub Vec<(f32, f64)>);
impl Track {
    pub fn set(&mut self, t: f32, v: impl Into<f64>) {
        let v = v.into();
        if self.0.last().is_none_or(|k| k.1 != v) {
            let t = self.0.last().map_or(t, |k| t.max(k.0));
            self.0.push((t, v));
        }
    }
    /// The value now, and how long ago it changed.
    pub fn now(&self, t: f32) -> (f32, f32) {
        let i = self.0.partition_point(|k| k.0 <= t);
        if i == 0 {
            (self.0.first().map_or(0., |k| k.1 as f32), 99.)
        } else {
            let k = self.0[i - 1];
            (k.1 as f32, if i == 1 { 99. } else { t - k.0 })
        }
    }
    pub fn whole(&self, t: f32) -> i64 {
        let i = self.0.partition_point(|k| k.0 <= t).max(1);
        self.0.get(i - 1).map_or(0, |k| k.1.round() as i64)
    }
    pub fn glide(&self, t: f32, d: f32) -> f32 {
        // Whatever changed longer ago than the glide has settled.
        let old = self.0.partition_point(|k| k.0 <= t - d).max(1);
        let mut v = self.0.get(old - 1).map_or(0., |k| k.1 as f32);
        for k in self.0.iter().skip(old).take_while(|k| k.0 <= t) {
            v = mix(v, k.1 as f32, smooth(ramp(t, k.0, d)));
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
/// One stretch of being alive. A revived unit has several.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub born: f32,
    pub dead: Option<f32>,
    /// When the body lets go, after its death has done all it does.
    pub rest: f32,
}
#[derive(Default)]
pub struct Life {
    pub spans: Vec<Span>,
    pub x: Track,
    pub p: Track,
    pub hp: Track,
    pub max: Track,
    pub sh: Track,
    pub expose: Track,
    pub plague: Track,
    pub bomb: Track,
}
impl Life {
    /// The life it is in now, or its first one.
    pub fn at(&self, t: f32) -> Span {
        *self.spans.iter().rev().find(|s| s.born <= t).unwrap_or(&self.spans[0])
    }
    pub fn falls(&self) -> bool {
        self.spans.last().is_some_and(|s| s.dead.is_some())
    }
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
    /// Whoever it came from.
    pub src: String,
    pub t0: f32,
    pub t1: f32,
    pub until: f32,
    pub dropped: bool,
}
/// One hit joining a hanging number.
pub struct Add {
    pub t: f32,
    pub how: String,
    pub twice: bool,
    pub n: i64,
    /// Ability name, "strike", "bomb" or "plague".
    pub key: String,
    pub src: Option<String>,
    /// Amount and count as they landed, doubling included.
    pub a: i64,
    pub c: i64,
}
/// Damage hanging over one unit until a slam.
#[derive(Default)]
pub struct Doom {
    pub total: Track,
    pub x: Track,
    pub adds: Vec<Add>,
    /// Numbers that lost their target before they could land.
    pub lost: Vec<(f32, i64)>,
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
    /// Size at contact, squeezed when neighbours are hit too, and when it reads.
    pub tight: f32,
    pub full: f32,
    /// It breaks the scale and lands on the body itself.
    pub huge: bool,
}
/// Seconds a landed number stays readable.
pub fn stay(total: i64) -> f32 {
    0.17 + 0.024 * force(total) + if total > 2000 { 0.75 } else if total > 500 { 0.16 } else { 0. }
}
/// The biggest number the film was tuned on. Past it things barely grow any more.
pub const PEAK: f32 = 2616.;
pub fn force(top: i64) -> f32 {
    let v = top.max(0) as f32;
    v.min(PEAK).powf(0.36) + 0.6 * (v.max(PEAK) / PEAK).log10()
}
/// Share of the biggest slam in the film.
pub fn power(top: i64) -> f32 {
    (top as f32 / PEAK).min(1.3).sqrt()
}
/// What ended the fight: who dealt it, the act it came from, and who fell to it.
#[derive(Clone)]
pub struct Last {
    /// Empty when nobody did.
    pub unit: String,
    pub act: Option<usize>,
    pub node: i32,
    pub victim: String,
    /// From the blow until everyone else may shine again.
    pub from: f32,
    pub to: f32,
}
pub struct Slam {
    /// 2 when a number of ours passes 100 for the first time in this run, 3 for 1,000 and so on.
    pub mark: u32,
    /// Whom that number of ours hits.
    pub crown: Option<String>,
    pub hold: f32,
    pub impact: f32,
    pub hits: Vec<Hit>,
    pub top: i64,
    /// Fatigue: since when it shows.
    pub tired: Option<f32>,
}
/// How long the first fatigue of a fight announces itself before it lands.
pub const TIRE: f32 = 0.75;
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
    /// From the middle of the hanging numbers down to their feet.
    pub roof: f32,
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
    /// The table at scale 1. Under its units there is room for one card.
    pub const BASE: Geo = Geo { r: 55., cell: 64., pad: 20., gap: 66., unit_y: 505., pill_y: 0., rest: 55., rest_y: 0., sky: 88., stat: 32., roof: 58. };
    /// The same table at another scale.
    pub fn fit(k: f32) -> Geo {
        let mut g = Self::BASE;
        g.r *= k;
        g.pad *= k;
        g.rest *= k;
        g.stat *= 1. + (k - 1.) * 0.7;
        g.settle();
        g
    }
    /// The table of a shop. Room for a card of four lines stays under it, however big its units are.
    /// With many units the signs use all the width there is.
    pub fn shop(k: f32) -> Geo {
        let mut g = Self::fit(k);
        g.rest *= Self::dense(k);
        g.unit_y = g.unit_y.min(712. - 114. - 10. - g.r * 1.1 - g.stat * 1.16);
        g.settle();
        g
    }
    /// How much bigger the signs are for their portraits when it is crowded.
    pub fn dense(k: f32) -> f32 {
        1. + 0.07 * ramp(1. - k, 0., 0.16)
    }
    /// The same arrangement higher up.
    pub fn raised(mut self, by: f32) -> Geo {
        self.unit_y -= by;
        self.settle();
        self
    }
    /// Part of the way to another arrangement.
    pub fn towards(&self, o: &Geo, u: f32) -> Geo {
        let f = |a: f32, b: f32| mix(a, b, u);
        Geo {
            r: f(self.r, o.r), cell: f(self.cell, o.cell), pad: f(self.pad, o.pad), gap: f(self.gap, o.gap), unit_y: f(self.unit_y, o.unit_y),
            pill_y: f(self.pill_y, o.pill_y), rest: f(self.rest, o.rest), rest_y: f(self.rest_y, o.rest_y), sky: f(self.sky, o.sky), stat: f(self.stat, o.stat), roof: f(self.roof, o.roof),
        }
    }
    fn settle(&mut self) {
        self.pill_y = self.unit_y - self.r * 1.1 - self.cell * 1.2;
        self.rest_y = self.unit_y - self.r * 1.1 - held_size(self.rest) * 0.85 - 11. - self.rest * 0.46;
    }
    /// The scale that keeps the tallest shape on screen.
    pub fn high<'a>(all: impl Iterator<Item = &'a [[i32; 2]]>) -> f32 {
        let tall = 80. + 55. * all.map(rows).max().unwrap_or(1) as f32;
        // Bigger units stand higher, see `shop`.
        (394. / tall).min(466. / (tall + 86.5))
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Thing {
    Doom(String),
    Tile(String, i32),
    Pill(String),
    Body(String),
    /// Shield, plague, bomb or expose on a unit.
    Chip(String, &'static str),
    Budget,
}
pub enum Card {
    Ability(usize),
    Woken(usize),
    Doom(String),
    Unit(String),
    /// A trigger that is not waiting: just what wakes it.
    When(String),
    /// An ability that has not fired yet.
    Plain(String, usize),
    Chip(String, &'static str),
}
/// Seconds of battle time per step of the speed table.
const GRAIN: f32 = 1. / 60.;

pub struct Show {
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
    pub last: Option<Last>,
    /// Hanging numbers shrink together when they fill the sky.
    pub squeeze: Track,
    /// Rows of the tallest shape alive.
    rows: Track,
    /// Fire order of each unit's abilities: where on the ladder each one stands.
    ranks: BTreeMap<String, Vec<i32>>,
    /// When each body lets go, by death event.
    rests: BTreeMap<usize, f32>,
    /// Moments worth their full time, and how much. At 2 they keep it however long the fight is.
    special: Vec<(f32, f32, f32)>,
    /// How the length was found, for the log.
    pub pace: String,
    /// Played seconds at each step of battle time.
    warp: Vec<f32>,
    /// Time given to the end of the fight.
    gift: f32,
    /// When the row closes after each death, by event.
    closes: BTreeMap<usize, f32>,
    pub end: f32,
    /// The table's clock when it begins, so that nothing in the backdrop jumps.
    pub base: f32,
    /// Where in its own movement each portrait is.
    pub phases: BTreeMap<String, f32>,
}

/// Size of the number a waiting unit holds.
pub fn held_size(rest: f32) -> f32 {
    (rest * 0.53).max(26.)
}
/// Size of a hanging number. It has to feel wrong when it is wrong.
pub fn doom_size(total: i64) -> f32 {
    let v = total.max(1) as f32;
    36. * v.min(PEAK).powf(0.205) + 4. * (v.max(PEAK) / PEAK).log10()
}
/// Width of a number at a size: the font is 0.6 wide.
pub fn span(s: &str, size: f32) -> f32 {
    s.chars().count() as f32 * 0.6 * size
}
pub fn text(a: i64, c: i64) -> String {
    if c == 1 { short(a) } else { format!("{}×{}", short(a), short(c)) }
}
/// Digits past the first: 2 from 100 on, 3 from 1,000 on.
pub fn order(v: i64) -> u32 {
    v.max(1).ilog10()
}
/// The biggest number that landed on the other side, and which of ours had the largest share in it.
pub fn proudest(b: &Battle) -> (i64, Option<String>) {
    let hits = b.events.iter().filter(|e| e.kind == "slam" && e.more["kind"] != "fatigue").filter_map(|e| e.more["hits"].as_array()).flatten();
    let Some(h) = hits.filter(|h| h["unit"].as_str().is_some_and(|u| b.unit(u).side == "B")).max_by_key(|h| n(h, "total")) else { return (0, None) };
    let mut by: BTreeMap<&str, i64> = BTreeMap::new();
    for p in h["parts"].as_array().into_iter().flatten() {
        if let Some(s) = p["src"].as_str() {
            *by.entry(s).or_default() += n(p, "a") * p["c"].as_i64().unwrap_or(1);
        }
    }
    (n(h, "total"), by.into_iter().max_by_key(|x| x.1).map(|x| x.0.into()))
}
fn n(v: &serde_json::Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}

/// Where a wake came from: the foe that was hurt, the ally that was touched, the one that died.
pub fn source(b: &Battle, ev: usize) -> String {
    let e = &b.events[ev];
    let me = e.unit.as_deref().unwrap();
    let why = &b.events[e.cause.unwrap()];
    match why.kind.as_str() {
        // Never its own hit: the foe that another of its side hurt, as the rules name it.
        "slam" if e.more["trigger"] == "dealt" => e.more["that"].as_str().unwrap_or(me).into(),
        "node" => why.more["targets"][0]["unit"].as_str().unwrap_or(me).into(),
        "death" | "strike" | "summon" => why.unit.clone().unwrap(),
        _ => me.into(),
    }
}

/// Abilities in the order they fire: down each branch before the next one.
fn walk(u: &Unit, parent: i32, out: &mut Vec<usize>) {
    for (i, n) in u.nodes.iter().enumerate() {
        if n.parent == parent {
            out.push(i);
            walk(u, i as i32, out);
        }
    }
}
/// Every size that belongs to a portrait of this radius, between three that were set by hand.
/// Below the smallest everything shrinks together.
pub fn geo_of(r: f32, roof: f32) -> Geo {
    const A: [[f32; 8]; 3] = [
        // r, cell, pad, gap, unit_y, rest, sky, stat
        [41., 56., 8., 48., 564., 45., 100., 30.],
        [55., 64., 20., 66., 546., 55., 88., 32.],
        [86., 71., 58., 124., 532., 74., 84., 38.],
    ];
    let v = if r < A[0][0] {
        let z = r / A[0][0];
        let mut v = A[0];
        v[1] *= z.sqrt();
        v[2] *= z;
        v[5] *= z;
        v[7] = (v[7] * z).max(21.);
        v
    } else {
        let i = if r < A[1][0] { 0 } else { 1 };
        let u = c01((r - A[i][0]) / (A[i + 1][0] - A[i][0]));
        std::array::from_fn(|k| mix(A[i][k], A[i + 1][k], u))
    };
    Geo { r, cell: v[1], pad: v[2], gap: v[3], unit_y: v[4], pill_y: 0., rest: v[5], rest_y: 0., sky: v[6], stat: v[7], roof }
}
/// Room from the top of a portrait to the hanging numbers.
fn head(g: &Geo) -> f32 {
    g.unit_y - g.r * 1.1 - g.sky - g.roof
}
impl Geo {
    /// The resting shapes shrink together when one is too tall for the room above it.
    fn under(mut self, rows: f32) -> Self {
        self.rest = self.rest.min((head(&self) - 34.) / (rows - 0.1).max(1.));
        self
    }
    /// One rung of a ladder with this many abilities.
    pub fn rung(&self, steps: usize) -> f32 {
        self.cell.min((head(self) + 4.) / (1.72 + 1.13 * steps as f32))
    }
}
struct Raw {
    t: f32,
    unit: String,
    add: Add,
}

impl Show {
    /// `best` is the biggest number our side has landed so far in this run.
    pub fn new(b: Battle, best: i64) -> Self {
        let geo = geo_of(86., 58.);
        let ranks = b.units.iter().map(|u| {
            let mut order = vec![];
            walk(u, -1, &mut order);
            let mut rank = vec![0; u.nodes.len()];
            for (k, n) in order.into_iter().enumerate() {
                rank[n] = k as i32;
            }
            (u.id.clone(), rank)
        }).collect();
        let mut s = Self {
            geo,
            squeeze: Track(vec![(-1., 1.)]),
            rows: Track::default(),
            ranks,
            rests: BTreeMap::new(),
            special: vec![],
            warp: vec![],
            gift: 0.,
            pace: String::new(),
            room: Track::default(),
            lift: Track(vec![(-1., 0.)]),
            cues: vec![],
            lives: BTreeMap::new(),
            acts: vec![],
            wakes: vec![],
            dooms: BTreeMap::new(),
            slams: vec![],
            last: None,
            closes: BTreeMap::new(),
            end: 0.,
            base: 0.,
            phases: BTreeMap::new(),
            b,
        };
        // The biggest number of the fight decides how much sky the shapes leave free.
        let top = s.b.events.iter().filter(|e| e.kind == "slam").flat_map(|e| e.more["hits"].as_array().unwrap()).map(|h| n(h, "total")).max().unwrap_or(0);
        s.geo.roof = (doom_size(top) * 0.42 + 26.).max(58.);
        s.time(best);
        s.lay();
        s.weigh();
        s.land();
        s.bend();
        s
    }
    /// Any fight, with no tuning by hand: the first time something happens it takes its time,
    /// the tenth time it is brisk. Two sides that do something for the same reason do it together.
    fn time(&mut self, best: i64) {
        let evs = self.b.events.clone();
        let count = |kind: &str| evs.iter().filter(|e| e.kind == kind).count();
        let base = mix(0.6, 0.42, ramp(count("trigger") as f32, 4., 22.));
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut t: f32 = 0.5;
        let mut p = base;
        let mut mourn = 0f32;
        let mut boom = false;
        let mut group: Vec<usize> = vec![];
        // Whether the row waits for this group before the fight goes on.
        let mut wait = false;
        let last_slam = evs.iter().rposition(|e| e.kind == "slam").unwrap_or(0);
        // The biggest hit of the fight is the other one that gets its full moment.
        let size = |e: &Event| e.more["hits"].as_array().map_or(0, |h| h.iter().map(|h| n(h, "total")).max().unwrap_or(0));
        let peak = (0..evs.len()).filter(|&i| evs[i].kind == "slam").max_by_key(|&i| (size(&evs[i]), std::cmp::Reverse(i))).unwrap_or(0);
        let mut grade = order(best);
        // Blows exchanged so far, and since when this one runs.
        let (mut blows, mut round) = (0usize, 0f32);
        for (i, e) in evs.iter().enumerate() {
            let unit = e.unit.clone().unwrap_or_default();
            let next = evs.get(i + 1).map(|e| e.kind.as_str()).unwrap_or("");
            let brisk = base * [1., 0.8, 0.62, 0.5][(e.turn.max(1) as usize - 1).min(3)];
            if !matches!(e.kind.as_str(), "node" | "done") {
                p = brisk;
            }
            let mut c = Cue { at: t, ..default() };
            if !group.is_empty() && !matches!(e.kind.as_str(), "death" | "queue" | "bomb" | "spent" | "summon") {
                let close = group.iter().map(|g| self.rests[g]).fold(0., f32::max) + 0.3;
                for g in group.drain(..) {
                    self.closes.insert(g, close);
                }
                if wait && e.kind != "end" {
                    t = t.max(close + 0.12);
                    c.at = t;
                }
                wait = false;
            }
            match e.kind.as_str() {
                "turn" => {
                    round = t;
                    t += 0.3 * p;
                }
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
                    let src = source(&self.b, i);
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
                    let kin = self.wakes.iter().find(|w| evs[w.ev].cause == e.cause && w.src == src).map(|w| w.t0);
                    let burst = matches!(why.kind.as_str(), "slam" | "death");
                    let last = self.wakes.iter().filter(|w| evs[w.ev].cause == e.cause).map(|w| w.t0).fold(-1., f32::max);
                    let t0 = kin.unwrap_or(if burst && last > 0. { t0.max(last + 0.13) } else { t0 });
                    c.at = t0;
                    c.dur = 0.36;
                    c.arrive = t0 + c.dur;
                    if why.kind == "death" {
                        let r = self.rests.get_mut(&e.cause.unwrap()).unwrap();
                        *r = r.max(t0 + c.dur * 0.6);
                    }
                    self.wakes.push(Wake { ev: i, unit, src, t0, t1: c.arrive, until: 1e9, dropped: false });
                }
                "trigger" => {
                    let times = seen.entry(unit.clone()).or_default();
                    p = base * [1., 0.8, 0.62, 0.5][(*times).min(3)];
                    let same = |w: &Wake| w.unit == unit && w.until > 1e8 && evs[w.ev].cause == e.cause && evs[w.ev].a == e.a;
                    let wake = self.wakes.iter().position(same);
                    // The other side is at it, and this had been called before that began: both at once.
                    // Only the effects keep their order, or a number would change before its cause arrives.
                    if let (Some(was), Some(w)) = (self.acts.last(), wake.map(|w| &self.wakes[w])) {
                        let apart = self.b.unit(&was.unit).side != self.b.unit(&unit).side && w.ev < was.trig;
                        let plain = evs[was.trig + 1..i].iter().all(|e| matches!(e.kind.as_str(), "node" | "queue" | "done"));
                        if let Some(&last) = was.nodes.last().filter(|_| apart && plain) {
                            t = t.min((self.cues[last].arrive + 0.04 - 1.2 * p).max(was.start + 0.08));
                        }
                    }
                    if let Some(w) = wake.map(|w| &mut self.wakes[w]) {
                        t = t.max(w.t1 + 0.1 * p);
                        w.until = t;
                    }
                    c.at = t;
                    c.dur = 0.52 * p;
                    self.special.push((t - 0.3, 0., [1., 0.4, 0.12, 0.][(*times).min(3)]));
                    *times += 1;
                    self.acts.push(Act { unit, trig: i, nodes: vec![], start: t, done: t });
                    t += c.dur;
                }
                "node" => {
                    let total = (e.a.unwrap_or(1) * e.c.unwrap_or(1)).max(1) as f32;
                    // Nothing to do is over quickly.
                    let d = 0.74 * p * if e.a == Some(0) { 0.6 } else { 1. + 0.13 * total.log10().min(4.) };
                    c.dur = d;
                    c.land = t + 0.3 * d;
                    c.arrive = t + 0.92 * d;
                    t += d;
                    self.acts.last_mut().unwrap().nodes.push(i);
                }
                "done" => {
                    t += 0.14 * p;
                    self.acts.last_mut().unwrap().done = t;
                    self.special.last_mut().unwrap().1 = t;
                    t = self.acts.iter().rev().take(2).fold(t, |t, a| t.max(a.done));
                }
                "spent" => {
                    t = self.wakes.iter().filter(|w| w.until > 1e8).fold(t, |a, w| a.max(w.t1)) + 0.05;
                    c.at = t;
                    for w in self.wakes.iter_mut().filter(|w| w.until > 1e8) {
                        w.until = t + 0.12;
                        w.dropped = true;
                    }
                    t += 0.42;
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
                            full: 0.,
                            huge: false,
                        }).collect();
                    let top = hits.iter().map(|h| h.total).max().unwrap_or(1);
                    // Only what we deal counts, and nobody deals fatigue.
                    let ours = hits.iter().filter(|h| self.b.unit(&h.unit).side == "B" && e.more["kind"] != "fatigue").max_by_key(|h| h.total);
                    let (ours, target) = ours.map_or((0, None), |h| (h.total, Some(h.unit.clone())));
                    let mark = if order(ours) > grade.max(1) { order(ours) } else { 0 };
                    let crown = target.filter(|_| mark > 0);
                    grade = grade.max(order(ours));
                    let news = i == peak || i == last_slam || mark > 0;
                    // Nothing but the two in front hitting each other: one beat.
                    let plain = self.acts.last().is_none_or(|a| a.start < round) && e.more["kind"] != "chain" && !news;
                    let mut tired = None;
                    if e.more["kind"] == "fatigue" {
                        tired = Some(t);
                        if self.slams.iter().all(|s| s.tired.is_none()) {
                            self.special.push((t, t + TIRE, 2.));
                            t += TIRE;
                        }
                    }
                    if e.more["kind"] != "chain" {
                        t += if plain { 0.08 } else { 0.24 };
                    }
                    let hold = match top {
                        2000.. if news => 1.35,
                        1000.. if news => 0.62,
                        300.. if news => 0.45,
                        _ if mark > 0 => 0.5,
                        _ if plain => 0.1 + 0.2 * p,
                        _ => 0.12 + 0.42 * p,
                    };
                    c.at = t + 0.04;
                    c.arrive = c.at + hold + 0.14;
                    c.dur = c.arrive - t;
                    let mut order: Vec<usize> = (0..hits.len()).collect();
                    order.sort_by_key(|&i| -hits[i].total);
                    let steps: Vec<f32> = order.iter().skip(1).map(|&i| if hits[i].total > 300 { 0.34 } else { 0.13 }).collect();
                    let ease = (hold * 0.8 / steps.iter().sum::<f32>().max(0.01)).min(1.);
                    let mut at = c.arrive;
                    for w in 0..order.len() {
                        if w > 0 && top > 300 {
                            at -= steps[w - 1] * ease;
                        }
                        hits[order[w]].at = at;
                    }
                    self.slams.push(Slam { mark, crown, hold: c.at, impact: c.arrive, hits, top, tired });
                    let still = stay(top);
                    t = c.arrive + still + 0.1 * p;
                    mourn = c.arrive + if top > 2000 { 0.75 } else { still * 0.7 };
                    if news {
                        self.special.push((c.at - 0.3, t + 0.2, 2.));
                    }
                    self.special.push((round, t, [0.8, 0.3, 0.1, 0.][blows.min(3)]));
                    blows += 1;
                    round = t;
                }
                "death" => {
                    let k = self.cues[e.cause.unwrap()];
                    // A sacrifice falls as the ability takes it. Everyone else falls after the slam.
                    let slain = evs[e.cause.unwrap()].kind == "slam";
                    let kin = evs.iter().filter(|x| x.kind == "death" && x.cause == e.cause).count() as f32;
                    c.at = if slain { mourn } else { k.land };
                    c.dur = 0.6;
                    if slain {
                        mourn = c.at + 0.3 * (4. / kin).min(1.);
                        t = t.max(c.at + 0.2);
                        wait = true;
                    }
                    self.rests.insert(i, c.at + 0.16);
                    group.push(i);
                }
                "bomb" => {
                    let k = self.cues[e.cause.unwrap()];
                    c.at = k.at + 0.3;
                    c.dur = 0.62;
                    c.arrive = c.at + c.dur;
                    self.rests.insert(e.cause.unwrap(), c.at + 0.3);
                    t = t.max(c.arrive);
                    if !boom {
                        self.special.push((k.at, c.arrive, 0.6));
                        boom = true;
                    }
                }
                // A Skeleton rises where someone fell to Plague.
                "summon" => {
                    c.at = self.cues[e.cause.unwrap()].at + 0.2;
                    c.dur = 0.4;
                    c.arrive = c.at + c.dur;
                    let r = self.rests.get_mut(&e.cause.unwrap()).unwrap();
                    *r = r.max(c.at + 0.2);
                    t = t.max(c.arrive);
                }
                "end" => {
                    let last = self.rests.values().fold(0f32, |a, b| a.max(*b));
                    t = t.max(last + 0.3);
                    let blow = self.cues[last_slam].arrive;
                    if self.decide(last_slam, blow) {
                        // The eye rests on what did it.
                        let was = t;
                        // A chain is more to read than a blow, and a plague has nobody to look at.
                        let l = self.last.as_ref().unwrap();
                        t = t.max(blow + if l.act.is_some() { 1.6 } else if !l.unit.is_empty() { 1.2 } else { 0.8 });
                        self.gift += t - was;
                        let l = self.last.as_mut().unwrap();
                        l.to = t;
                        if let Some(a) = l.act {
                            self.acts[a].done = t;
                        }
                    }
                    c.at = t;
                    t += 1.1;
                    self.special.push((c.at - 1.2, t, 2.));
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
        // Whoever dies in line leaves it.
        for w in &mut self.wakes {
            let fell = evs.iter().enumerate().skip(w.ev).filter(|(_, e)| e.kind == "death" && e.unit.as_ref() == Some(&w.unit)).map(|(i, _)| self.cues[i].at).next();
            if let Some(d) = fell.filter(|d| *d < w.until) {
                w.until = d.max(w.t1);
                w.dropped = true;
            }
            w.until = w.until.min(t);
        }
    }
    /// Finds the unit and the chain behind the blow that ended it.
    fn decide(&mut self, slam: usize, blow: f32) -> bool {
        let evs = &self.b.events;
        let alive = |id: &str| evs.last().and_then(|e| e.after.get(id)).is_some_and(|s| s.alive);
        let Some(hits) = evs.get(slam).and_then(|e| e.more["hits"].as_array()) else { return false };
        // Best one who still stands, then one who fell with them. Plague and fatigue have nobody: then only who fell.
        let mut best: Option<((bool, i64), Last)> = None;
        for h in hits.iter().filter(|h| h["unit"].as_str().is_some_and(|u| !alive(u))) {
            for p in h["parts"].as_array().into_iter().flatten() {
                let src = p["src"].as_str().unwrap_or("");
                let v = (alive(src), if src.is_empty() { -1 } else { n(p, "a") * p["c"].as_i64().unwrap_or(1) });
                if best.as_ref().is_some_and(|b| b.0 >= v) {
                    continue;
                }
                let node = p["node"].as_i64().unwrap_or(-1) as i32;
                let fired = |a: &Act| a.unit == src && a.nodes.iter().any(|&e| e < slam && evs[e].more["node"] == node);
                // Only if it has not moved on to something else since.
                let act = self.acts.iter().rposition(|a| a.unit == src).filter(|&a| node >= 0 && fired(&self.acts[a]));
                best = Some((v, Last { unit: src.into(), act, node, victim: h["unit"].as_str().unwrap().into(), from: blow, to: blow }));
            }
        }
        self.last = best.map(|b| b.1);
        self.last.is_some()
    }
    /// Routine moments play faster until the fight is short enough. Special ones keep their time.
    fn bend(&mut self) {
        let n = (self.end / GRAIN).ceil() as usize;
        let (mut worth, mut keep) = (vec![0f32; n], vec![0f32; n]);
        for &(a, b, k) in &self.special {
            for (i, w) in if k > 1. { &mut keep } else { &mut worth }.iter_mut().enumerate() {
                let t = i as f32 * GRAIN;
                // It slows down before the moment and picks up again after it.
                *w = w.max(k.min(1.) * smooth(ramp(t, a - 0.35, 0.35)) * (1. - smooth(ramp(t, b, 0.35))));
            }
        }
        // Later turns run ahead of the first ones.
        let mut turns: Vec<f32> = self.b.events.iter().zip(&self.cues).filter(|x| x.0.kind == "turn").map(|x| x.1.at).collect();
        turns.push(1e9);
        let mut turn = 0;
        let hurry: Vec<f32> = (0..n).map(|i| {
            turn += (i as f32 * GRAIN >= turns[turn]) as usize;
            1. + 0.08 * (turn.max(1) as f32 - 1.).min(5.)
        }).collect();
        let speed = |i: usize, fast: f32, care: f32| 1. + (fast * hurry[i] - 1.) * (1. - (worth[i] * care).max(keep[i]));
        let total = |fast: f32, care: f32| (0..n).map(|i| GRAIN / speed(i, fast, care)).sum::<f32>();
        // What was seen before never plays slower than this. Up to 7 s that is all, beyond it closes in on 14.5.
        const LOW: f32 = 2.;
        const TOP: f32 = 3.;
        // The last look comes on top: nothing else hurries for it.
        let own = total(LOW, 1.) - self.gift;
        let over = (own - 7.).max(0.);
        let goal = own - over + 7.5 * (1. - (-over / 12.).exp()) + self.gift;
        let mut care = 1.;
        while care > 0.5 && total(TOP, care) > goal {
            care -= 0.05;
        }
        let tight = total(TOP, care) > goal;
        let (mut lo, mut hi) = (LOW, if tight { 40. } else { TOP });
        for _ in 0..20 {
            let mid = (lo + hi) * 0.5;
            if total(mid, care) > goal { lo = mid } else { hi = mid }
        }
        let mut at = 0.;
        self.warp = (0..n).map(|i| {
            at += GRAIN / speed(i, if over > 0. { hi } else { LOW }, care);
            at
        }).collect();
        self.pace = format!("{:.1}s at its own pace, {at:.1}s played, routine at {:.1}x, kept {:.0}%", self.end, if over > 0. { hi } else { LOW }, care * 100.);
    }
    /// When an event shows on the units, and when the row starts to move for it.
    fn moment(&self, i: usize) -> Option<(f32, f32)> {
        let e = &self.b.events[i];
        let c = self.cues[i];
        if c.skip || matches!(e.kind.as_str(), "queue" | "done") {
            return None;
        }
        let t = if e.kind == "death" { c.at } else { c.arrive };
        Some((t, match e.kind.as_str() {
            "death" => self.closes.get(&i).copied().unwrap_or(t + 0.4),
            "end" => t + 0.1,
            _ => t - 0.4,
        }))
    }
    /// The biggest portraits this board has room for, and its tallest shape.
    fn fit(&self, i: usize) -> (f32, f32) {
        let e = &self.b.events[i];
        let live: Vec<&Unit> = e.after.iter().filter(|(_, s)| s.alive).map(|(id, _)| self.b.unit(id)).collect();
        let tall = live.iter().map(|u| {
            let ys = u.spots.iter().map(|s| s[1]).chain([0]);
            ys.clone().max().unwrap() - ys.min().unwrap() + 1
        }).max().unwrap_or(1) as f32;
        let steps = live.iter().map(|u| u.nodes.len()).max().unwrap_or(0).min(6);
        let good = |r: f32| {
            let g = geo_of(r, self.geo.roof).under(tall);
            let sum = |side: &str| live.iter().filter(|u| u.side == side).map(|u| self.slot_in(&u.id, &g)).sum::<f32>();
            let (a, b) = (sum("A"), sum("B"));
            g.rung(steps) >= g.cell * 0.62 && if e.kind == "end" { a + b <= 1180. } else { a.max(b) <= W * 0.5 - g.gap - 34. }
        };
        let (mut lo, mut hi) = (14., 86.);
        if good(hi) {
            return (hi, tall);
        }
        for _ in 0..14 {
            let mid = (lo + hi) * 0.5;
            if good(mid) { lo = mid } else { hi = mid }
        }
        (lo, tall)
    }
    /// Slots, stats, births and deaths.
    fn lay(&mut self) {
        // Nobody grows only to shrink again: the room looks a few seconds ahead.
        let mut sizes: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
        {
            let all: Vec<(usize, f32, (f32, f32))> = (0..self.cues.len()).filter_map(|i| Some((i, self.moment(i)?.0, self.fit(i)))).collect();
            let mut now = 0f32;
            for (k, &(i, t, me)) in all.iter().enumerate() {
                let end = self.b.events[i].kind == "end";
                let soon = all[k..].iter().filter(|x| x.1 <= t + 4. && self.b.events[x.0].kind != "end");
                let (mut r, tall) = if end { me } else { soon.fold(me, |a, x| (a.0.min(x.2.0), a.1.max(x.2.1))) };
                if end {
                    r = r.min(now * 1.5);
                } else if r > now && r < now * 1.08 {
                    r = now;
                }
                now = r;
                sizes.insert(i, (r, tall));
            }
        }
        let mut blow = self.slams.iter();
        for (i, e) in self.b.events.iter().enumerate() {
            let slam = if e.kind == "slam" { blow.next() } else { None };
            let Some((t, settle)) = self.moment(i) else { continue };
            let over = e.kind == "end";
            let (r, tall) = sizes[&i];
            let g = geo_of(r, self.geo.roof).under(tall);
            self.room.set(settle, r);
            self.rows.set(settle, tall);
            let sum = |side: &str| e.after.iter().filter(|(id, s)| s.alive && self.b.unit(id).side == side).map(|(id, _)| self.slot_in(id, &g)).sum::<f32>();
            let (a, b) = (sum("A"), sum("B"));
            self.lift.set(settle, if over { 1. } else { 0. });
            for side in ["A", "B"] {
                let mut row: Vec<_> = e.after.iter()
                    .filter(|(id, s)| s.alive && self.b.unit(id).side == side).collect();
                row.sort_by_key(|(_, s)| s.rank);
                let mut x = if over { -(a + b) * 0.5 } else { g.gap };
                if over && side == "B" {
                    // Winners stand in the middle, whichever side they came from.
                    x += a;
                }
                for (id, st) in row {
                    let w = self.slot_in(id, &g);
                    let at = W * 0.5 + (x + w * 0.5) * if side == "A" { -1. } else { 1. };
                    x += w;
                    let l = self.lives.entry(id.clone()).or_default();
                    let fresh = l.spans.last().is_none_or(|s| s.dead.is_some());
                    if fresh {
                        l.spans.push(Span { born: if i == 0 { -1. } else { t }, dead: None, rest: 0. });
                    }
                    if fresh && l.spans.len() > 1 {
                        // Back from the dead: it appears in place, without a walk.
                        let from = l.x.0.last().map_or(t, |k| k.0.max(t - 0.5));
                        l.x.0.push((from, at as f64));
                    } else {
                        l.x.set(if fresh && i > 0 { t } else { settle }, at);
                    }
                    if over {
                        continue;
                    }
                    let t = slam.and_then(|s| s.hits.iter().find(|h| h.unit == *id)).map_or(t, |h| h.at);
                    l.p.set(t, st.p as f64);
                    l.hp.set(t, st.hp.max(0) as f64);
                    l.max.set(t, st.max as f64);
                    l.sh.set(t, st.sh as f64);
                    l.expose.set(t, st.expose as f64);
                    l.plague.set(t, st.plague as f64);
                    l.bomb.set(t, st.bomb as f64);
                }
            }
            if e.kind == "death" {
                let l = self.lives.get_mut(e.unit.as_ref().unwrap()).unwrap().spans.last_mut().unwrap();
                l.dead = Some(t);
                l.rest = self.rests[&i];
            }
        }
    }
    /// Room for the portrait or for the resting shape above it, whichever is wider.
    pub fn slot_in(&self, id: &str, g: &Geo) -> f32 {
        let xs = self.b.unit(id).spots.iter().map(|s| s[0]).chain([0]);
        let cols = xs.clone().max().unwrap() - xs.min().unwrap() + 1;
        (g.r * 2. + g.pad).max(cols as f32 * g.rest)
    }
    pub fn geo_at(&self, t: f32) -> Geo {
        let k = self.room.glide(t, 0.42);
        let mut g = geo_of(k, self.geo.roof).under(self.rows.glide(t, 0.42));
        g.unit_y -= 70. * self.lift.glide(t, 0.6);
        g.pill_y = g.unit_y - g.r * 1.1 - g.cell * 1.2;
        g.rest_y = g.unit_y - g.r * 1.1 - held_size(g.rest) * 0.85 - 11. - g.rest * 0.46;
        g
    }
    /// Where on its ladder an ability stands, the trigger at -1.
    pub fn rank(&self, id: &str, node: i32) -> i32 {
        if node < 0 { -1 } else { self.ranks[id][node as usize] }
    }
    /// How much hanging numbers have shrunk to share the sky.
    pub fn doom(&self, v: i64, t: f32) -> f32 {
        doom_size(v) * self.squeeze.glide(t, 0.2)
    }
    /// Damage piles up over its target, and never over a neighbour's number.
    fn weigh(&mut self) {
        let evs = self.b.events.clone();
        let mut from = -1.;
        let mut slam = 0;
        let mut batch: Vec<Raw> = vec![];
        // What the next slam says each unit was hit by, in order. The truth about doubling.
        let mut parts: BTreeMap<String, std::collections::VecDeque<serde_json::Value>> = BTreeMap::new();
        let mut fresh = true;
        for (i, e) in evs.iter().enumerate() {
            if fresh {
                fresh = false;
                parts = evs[i..].iter().find(|e| e.kind == "slam").map_or_else(BTreeMap::new, |e| {
                    e.more["hits"].as_array().unwrap().iter()
                        .map(|h| (h["unit"].as_str().unwrap().to_string(), h["parts"].as_array().unwrap().iter().cloned().collect())).collect()
                });
            }
            let c = self.cues[i];
            if c.skip {
                continue;
            }
            let me = e.unit.clone();
            let mut hit = |unit: &str, key: &str, a: i64, n: i64, src: Option<String>| {
                let mine = |p: &serde_json::Value| p["src"].as_str() == src.as_deref() && (p["node"].is_number() || p["node"] == key);
                let q = parts.get_mut(unit);
                // Not there: its target was gone before the slam.
                let landed = q.filter(|q| q.front().is_some_and(mine)).and_then(|q| q.pop_front());
                let (full, n) = landed.map_or((a, n), |p| (p["a"].as_i64().unwrap(), p["c"].as_i64().unwrap()));
                let blunt = matches!(key, "strike" | "bomb");
                let twice = full == a * 2 && a > 0;
                let how = match (twice, blunt) {
                    (true, _) => format!("{} ×2", text(a, n)),
                    (false, true) => String::new(),
                    _ => text(full, n),
                };
                batch.push(Raw { t: c.arrive, unit: unit.into(), add: Add { t: c.arrive, how, twice, n: full * n, key: key.into(), src: src.clone(), a: full, c: n } });
            };
            match e.kind.as_str() {
                "strike" => hit(e.more["target"].as_str().unwrap(), "strike", e.a.unwrap(), 1, me),
                "bomb" => {
                    for u in e.more["targets"].as_array().unwrap() {
                        hit(u.as_str().unwrap(), "bomb", e.more["n"].as_i64().unwrap(), 1, None);
                    }
                }
                "node" => {
                    for g in e.more["targets"].as_array().unwrap() {
                        if g.get("damage").is_some() {
                            let a = n(g, "a") / if g["exposed"] == true { 2 } else { 1 };
                            hit(g["unit"].as_str().unwrap(), e.more["ability"].as_str().unwrap(), a, n(g, "c"), me.clone());
                        }
                    }
                }
                "slam" => {
                    // Plague ticks on its own, just before it lands.
                    for (u, q) in &parts {
                        for p in q.iter().filter(|p| p["node"] == "plague" || p["node"] == "fatigue") {
                            let v = n(p, "a");
                            batch.push(Raw { t: c.at - 0.2, unit: u.clone(), add: Add { t: c.at - 0.2, how: String::new(), twice: false, n: v, key: p["node"].as_str().unwrap().into(), src: None, a: v, c: 1 } });
                        }
                    }
                    self.pile(std::mem::take(&mut batch), slam, from);
                    from = self.slams[slam].impact;
                    slam += 1;
                    fresh = true;
                }
                _ => {}
            }
        }
        self.pile(batch, slam, from);
    }
    /// Everything that waits for one slam.
    fn pile(&mut self, batch: Vec<Raw>, slam: usize, from: f32) {
        let mut sum: BTreeMap<String, i64> = BTreeMap::new();
        self.squeeze.set(from + 0.02, 1.);
        for raw in batch {
            let t = raw.t;
            let v = sum.entry(raw.unit.clone()).or_default();
            *v += raw.add.n;
            let d = self.dooms.entry(raw.unit).or_default();
            if d.total.0.is_empty() {
                d.total.set(-1., 0.);
            }
            d.total.set(t, *v as f64);
            d.adds.push(raw.add);
            let mut place: Vec<(String, f32, f32)> = sum.iter()
                .map(|(u, v)| {
                    let w = span(&short(*v), doom_size(*v)) + if *v > 99 { 50. } else { 34. };
                    (u.clone(), self.lives[u].x.now(t + 0.5).0, w)
                }).collect();
            let z = ((W - 70.) / place.iter().map(|p| p.2).sum::<f32>()).min(1.);
            self.squeeze.set(t - 0.2, z);
            for p in &mut place {
                p.2 *= z;
            }
            place.sort_by(|a, b| a.1.total_cmp(&b.1));
            for _ in 0..400 {
                for i in 1..place.len() {
                    let over = (place[i - 1].2 + place[i].2) * 0.5 - (place[i].1 - place[i - 1].1);
                    if over > 0. {
                        place[i - 1].1 -= over * 0.5;
                        place[i].1 += over * 0.5;
                    }
                }
                for p in &mut place {
                    p.1 = p.1.clamp((p.2 * 0.5 + 30.).min(W * 0.5), (W - p.2 * 0.5 - 30.).max(W * 0.5));
                }
            }
            for (u, x, _) in place {
                let d = self.dooms.get_mut(&u).unwrap();
                // A new number starts where it belongs, an old one makes room.
                let fresh = d.x.0.last().is_none_or(|k| k.0 <= from);
                d.x.set(if fresh { from + 0.01 } else { t - 0.2 }, x);
            }
        }
        let hits: BTreeMap<String, (i64, f32)> = self.slams.get(slam).map_or_else(BTreeMap::new, |s| s.hits.iter().map(|h| (h.unit.clone(), (h.total, h.at))).collect());
        for (u, (total, _)) in &hits {
            let got = sum.get(u).copied().unwrap_or(0);
            if got != *total {
                bevy::log::error!("LAB {}: {got} hangs over {u}, {total} lands", self.b.name);
            }
        }
        for (u, _) in sum {
            // Its target died first: the number goes with it, once it was there to see.
            let seen = self.dooms[&u].adds.last().map_or(from, |a| a.t) + 0.3;
            let gone = || seen.max( self.lives[&u].spans.iter().filter_map(|s| s.dead).find(|&d| d > from).unwrap_or(self.end));
            let t = hits.get(&u).map_or_else(gone, |h| h.1);
            let d = self.dooms.get_mut(&u).unwrap();
            if !hits.contains_key(&u) {
                d.lost.push((t, d.total.whole(t)));
            }
            d.total.set(t, 0.);
        }
    }
    /// Landed numbers read above their own targets, stacked when they would touch.
    fn land(&mut self) {
        for k in 0..self.slams.len() {
            let at = self.slams[k].impact;
            let g = self.geo_at(at);
            let xs: Vec<f32> = self.slams[k].hits.iter().map(|h| self.x(&h.unit, at)).collect();
            // Where each number hangs before it falls: middle, half its width, feet.
            let hang: Vec<(f32, f32, f32)> = self.slams[k].hits.iter().map(|h| {
                let size = self.doom(h.total, at);
                (self.dooms.get(&h.unit).map_or(0., |d| d.x.glide(h.at, 0.2)), span(&short(h.total), size) * 0.5, g.sky + size * 0.42 + 22.)
            }).collect();
            let s = &mut self.slams[k];
            let mut order: Vec<usize> = (0..s.hits.len()).collect();
            order.sort_by_key(|&i| -s.hits[i].total);
            let totals: Vec<i64> = s.hits.iter().map(|h| h.total).collect();
            let ats: Vec<f32> = s.hits.iter().map(|h| h.at).collect();
            let mut z = 1f32;
            loop {
                let size = |v: i64| doom_size(v) * z;
                let half = |v: i64| span(&short(v), size(v)) * 0.5 + 12. * z;
                let crowd = |i: usize, j: usize| j != i && (xs[j] - xs[i]).abs() < half(totals[j]) + half(totals[i]);
                let mut placed: Vec<(f32, f32, f32, f32)> = vec![];
                for &i in &order {
                    let v = totals[i];
                    let huge = v > 2000 && i == order[0];
                    let base = |h: f32| if huge { g.unit_y - 14. } else { g.unit_y - g.r * 1.1 - h };
                    let tall = size(v) * 0.38 + 7. * z;
                    s.hits[i].y = base(tall);
                    s.hits[i].bump = 1e9;
                    s.hits[i].scale = 1.;
                    s.hits[i].huge = huge;
                    let heft = if huge { 1.42 } else { 1. };
                    // In a fight nobody tuned, the biggest one really takes the room it is drawn in.
                    let own = heft;
                    let fit = |q: f32| {
                        let (w, h) = (half(v) * q * own, tall * q * own);
                        let x = xs[i].clamp((w + 40.).min(W * 0.5), (W - w - 40.).max(W * 0.5));
                        let mut y = base(h);
                        while let Some(p) = placed.iter().find(|p: &&(f32, f32, f32, f32)| (p.0 - x).abs() < p.2 + w && (p.1 - y).abs() < p.3 + h) {
                            y = p.1 - p.3 - h - if q < 1. { 16. } else { 1. };
                        }
                        (x, y, w, h)
                    };
                    let mut at = fit(1.);
                    if (at.1 - base(tall * own)).abs() > 1. {
                        if v > 300 {
                            s.hits[i].scale = 0.68;
                            at = fit(0.68);
                        }
                        s.hits[i].bump = (0..totals.len()).filter(|&j| crowd(i, j)).map(|j| ats[j].max(ats[i])).fold(1e9, f32::min);
                        if s.hits[i].bump > 1e8 {
                            s.hits[i].bump = ats[i];
                        }
                    }
                    s.hits[i].up = at.1;
                    placed.push(at);
                    s.hits[i].full = size(v) * heft;
                    s.hits[i].tight = heft * if (0..totals.len()).any(|j| crowd(i, j)) {
                        size(v).min((g.r * 2. + g.pad) * 0.9 / span(&short(v), 1.))
                    } else {
                        size(v)
                    };
                }
                // The stack may not leave the room: everyone gets a little smaller.
                if z < 0.3 || placed.iter().zip(&order).all(|(p, &i)| {
                    // One that lands stays under those that still hang.
                    let roof = (0..hang.len()).filter(|&j| ats[j] > ats[i] + 0.1 && (hang[j].0 - p.0).abs() < hang[j].1 + p.2).map(|j| hang[j].2).fold(16., f32::max);
                    p.1 - p.3 > roof
                }) {
                    break;
                }
                z *= 0.93;
            }
        }
    }
    pub fn x(&self, id: &str, t: f32) -> f32 {
        self.lives[id].x.glide(t, 0.42)
    }
    /// Whether a unit stands in its slot, not closing ranks.
    pub fn still(&self, id: &str, t: f32) -> bool {
        self.x(id, t) == self.x(id, t - 0.05)
    }
    /// Digits of the longest power or HP standing.
    pub fn digits(&self, t: f32) -> usize {
        self.lives.values().filter(|l| {
            let s = l.at(t);
            t >= s.born && s.dead.is_none_or(|_| t < s.rest)
        }).flat_map(|l| [&l.p, &l.hp]).map(|k| short(k.whole(t)).len()).max().unwrap_or(1).max(2)
    }
    pub fn act(&self, t: f32) -> Option<&Act> {
        self.acts.iter().rev().find(|a| t >= a.start && t < a.done)
    }
    pub fn length(&self) -> f32 {
        self.warp.last().copied().unwrap_or(0.)
    }
    /// When a moment of battle time is played.
    pub fn played(&self, t: f32) -> f32 {
        self.warp[((t / GRAIN) as usize).min(self.warp.len() - 1)]
    }
    /// Battle time at a played time.
    pub fn clock(&self, f: f32) -> f32 {
        // After the end it simply goes on, for the dust.
        let i = self.warp.partition_point(|w| *w <= f);
        if i >= self.warp.len() {
            return self.end + f - self.length();
        }
        let (a, b) = (if i == 0 { 0. } else { self.warp[i - 1] }, self.warp[i]);
        (i as f32 + (f - a) / (b - a).max(1e-6)) * GRAIN
    }
}
fn default<T: Default>() -> T {
    T::default()
}

#[cfg(test)]
mod tests {
    use super::super::{content, rules};
    use super::*;
    use arena_alchemy::{Action, Log, Run, Tower, fight};

    /// The three runs picked for the film, fight by fight: floor and length in seconds, and the score.
    fn films() -> Vec<(usize, Show)> {
        let c = content::rules();
        let tower = Tower::default();
        let mut out = vec![];
        for name in ["01", "02", "03"] {
            let path = format!("{}/../alchemy/film/{name}.json", env!("CARGO_MANIFEST_DIR"));
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            let mut run = Run::new(c, &tower, v["seed"].as_u64().unwrap() as u32);
            // On other numbers than it was picked for a run stops making sense somewhere. Until then it is as good as any.
            'run: for f in v["floors"].as_array().unwrap() {
                for a in f["actions"].as_array().unwrap() {
                    let a: Action = serde_json::from_value(a.clone()).unwrap();
                    let (floor, team, foes) = (run.floor, run.team.clone(), run.opponent.team.clone());
                    let Ok(fought) = run.act(c, &tower, a) else { break 'run };
                    if let Some(f) = fought {
                        out.push((floor, Show::new(rules::battle(&f, [&team, &foes]), 0)));
                    }
                }
            }
        }
        out
    }
    /// Bots against bots on every floor.
    fn pool() -> Vec<(usize, Show)> {
        let c = content::rules();
        Tower::default().floors.iter().enumerate().flat_map(|(i, f)| f.chunks(2).take(20).map(move |p| (i + 1, &p[0].team, &p[1].team)).collect::<Vec<_>>())
            .map(|(floor, a, b)| (floor, Show::new(rules::battle(&fight(c, a, b, 7, Log::Full), [a, b]), 1 << 40))).collect()
    }
    /// `cargo test … -- --ignored --nocapture`: one ordinary first fight, moment by moment.
    #[test]
    #[ignore]
    fn beats() {
        let mut v: Vec<Show> = pool().into_iter().filter(|x| x.0 == 1).map(|x| x.1).collect();
        v.sort_by(|a, b| a.length().total_cmp(&b.length()));
        let s = &v[v.len() / 2];
        println!("{} {:.1}", s.pace, s.length());
        for (e, c) in s.b.events.iter().zip(&s.cues) {
            println!("{:>8} {:4} own {:5.2} to {:5.2}  played {:5.2}", e.kind, e.unit.as_deref().unwrap_or(""), c.at, c.arrive, s.played(c.at));
        }
    }
    /// Fights worth a look at their end or at their numbers: floor, both teams, what there is to see.
    #[test]
    #[ignore]
    fn picks() {
        let c = content::rules();
        for (i, f) in Tower::default().floors.iter().enumerate() {
            for (j, p) in f.chunks(2).enumerate() {
                let [a, b] = p else { continue };
                let s = Show::new(rules::battle(&fight(c, &a.team, &b.team, 7, Log::Full), [&a.team, &b.team]), 0);
                let marks: Vec<_> = s.slams.iter().filter(|s| s.mark > 0).map(|s| s.top).collect();
                let chain = s.last.as_ref().is_some_and(|l| l.act.is_some() && l.unit.starts_with('A'));
                if chain || !marks.is_empty() {
                    println!("pick {} {} {} chain {chain} marks {marks:?} {:.1}s", i + 1, j * 2, j * 2 + 1, s.length());
                }
            }
        }
    }
    /// A fight from the tower that came with the game.
    fn case(floor: usize, a: usize, b: usize) -> Show {
        let t = Tower::default();
        let [a, b] = [a, b].map(|i| &t.floors[floor - 1][i].team);
        Show::new(rules::battle(&fight(content::rules(), a, b, 7, Log::Full), [a, b]), 0)
    }
    #[test]
    fn the_crown_is_only_for_what_we_deal() {
        let mut crowns = 0;
        for s in pool().iter().map(|x| Show::new(x.1.b.clone(), 0)).chain([case(10, 0, 1)]) {
            for l in &s.slams {
                assert_eq!(l.crown.is_some(), l.mark > 0);
                let Some(u) = &l.crown else { continue };
                let of = |u: &str| s.b.unit(u).side.clone();
                assert_eq!(of(u), "B");
                let hit = l.hits.iter().find(|h| h.unit == *u).unwrap();
                assert!(l.hits.iter().filter(|h| of(&h.unit) == "B").all(|h| h.total <= hit.total));
                crowns += 1;
            }
        }
        assert!(crowns > 20, "only {crowns}");
    }
    #[test]
    fn damage_dealt_points_at_what_another_ally_hurt() {
        let mut seen = 0;
        for s in pool().into_iter().map(|x| x.1).chain([case(5, 42, 43)]) {
            for (i, e) in s.b.events.iter().enumerate().filter(|(_, e)| e.kind == "queue" && e.more["trigger"] == "dealt") {
                let me = e.unit.as_deref().unwrap();
                let foe = source(&s.b, i);
                let hits = s.b.events[e.cause.unwrap()].more["hits"].as_array().unwrap();
                let hit = hits.iter().find(|h| h["unit"] == foe.as_str()).unwrap();
                assert!(hit["parts"].as_array().unwrap().iter().filter_map(|p| p["src"].as_str()).any(|p| p != me && s.b.unit(p).side == s.b.unit(me).side), "event {i} of {me}");
                seen += 1;
            }
        }
        assert!(seen > 100, "only {seen}");
    }
    #[test]
    fn pace() {
        for (what, all) in [("films", films()), ("pool", pool())] {
            println!("{what}");
            for floor in 1..=10 {
                let mut v: Vec<&Show> = all.iter().filter(|x| x.0 == floor).map(|x| &x.1).collect();
                v.sort_by(|a, b| a.length().total_cmp(&b.length()));
                let kinds = |s: &Show, k: &str| s.b.events.iter().filter(|e| e.kind == k).count();
                if v.is_empty() {
                    continue;
                }
                let line: Vec<String> = [0, v.len() / 2, v.len() * 9 / 10, v.len() - 1].iter().map(|&i| format!("{:5.1}s ({} {}t {}w)", v[i].length(), &v[i].pace[v[i].pace.find("at ").map_or(0, |_| v[i].pace.rfind("at ").unwrap() + 3)..], kinds(v[i], "turn"), kinds(v[i], "trigger"))).collect();
                println!("{floor:3} {}", line.join("  "));
            }
            // How many end with something to rest the eye on, and what the others ended with.
            let mut other: BTreeMap<String, usize> = BTreeMap::new();
            for (_, s) in all.iter().filter(|x| x.1.last.is_none()) {
                let e = s.b.events.iter().rev().find(|e| e.kind == "slam");
                let parts: Vec<String> = e.iter().flat_map(|e| e.more["hits"].as_array().unwrap()).flat_map(|h| h["parts"].as_array().unwrap()).map(|p| format!("{}{}", if p["src"].is_string() { "src " } else { "" }, p["k"])).take(2).collect();
                *other.entry(parts.join(",")).or_default() += 1;
            }
            let chain = all.iter().filter(|x| x.1.last.as_ref().is_some_and(|l| l.act.is_some())).count();
            println!("last blow known in {} of {}, by a chain in {chain}, others {other:?}", all.iter().filter(|x| x.1.last.is_some()).count(), all.len());
        }
    }
}
