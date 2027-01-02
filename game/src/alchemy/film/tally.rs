//! What a fight came down to: who dealt how much, what everyone gave, who fell when, and how both sides' HP went.
//! It stays until the player goes on. A press on the graph tells every number for that moment, and from there a way leads back into the fight.
use super::bar::{LEFT_END, RIGHT_END, TIP, t_of, x_of};
use super::super::marks::house_ring;
use super::*;

/// What one unit did. Everything a side summoned of one kind counts together.
#[derive(Default, Clone, Debug)]
pub struct Deeds {
    /// The unit, the kind that was summoned, or what is not a unit.
    id: String,
    pub looks: Vec<String>,
    /// How many of them there were. 1 for one of the team.
    pub count: usize,
    trigger: Option<String>,
    /// Damage that was really taken by HP or a shield.
    pub dealt: i64,
    /// What went beyond the HP that was left.
    pub over: i64,
    /// Ability name and how much of it: shield, heal, vitality, strength, plague, bomb, expose, summon.
    pub gave: BTreeMap<String, i64>,
    pub fired: usize,
    /// It was awake, and the triggers of the turn ran out.
    pub late: usize,
    /// The turn it fell in for good.
    pub fell: Option<i32>,
    /// Not a unit: plague, bombs or fatigue.
    loose: Option<&'static str>,
    /// HP left and the most it can have, for one that stands.
    hp: Option<(i64, i64)>,
    /// What it did in the very moment that is looked at: damage, gifts, whether it acted.
    news: (i64, BTreeMap<String, i64>, bool),
}
pub struct Tally {
    pub turns: i32,
    /// Ours, theirs.
    pub sides: [Vec<Deeds>; 2],
    /// HP of both sides from each moment on.
    hp: Vec<(f32, [i64; 2])>,
    falls: Vec<(f32, usize)>,
    /// Biggest hit, whose side it was, and whoever did most of it.
    top: (i64, usize, String),
    /// Our worst moment: when, and how much HP it took.
    worst: Option<(f32, i64)>,
    /// Who dealt the last blow, to whom, how much.
    last: Option<(String, String, i64)>,
}
const GIFTS: [&str; 13] = ["shield", "heal", "vitality", "strength", "summon", "plague", "bomb", "expose", "thorns", "rob", "break", "siphon", "cleanse"];

impl Tally {
    pub fn new(s: &Show) -> Self {
        Self::upto(s, f32::MAX)
    }
    /// The numbers as they stood at a moment, and what that moment added.
    pub fn at(s: &Show, line: &bar::Line, t: f32) -> Self {
        let mut now = Self::upto(s, t);
        let was = Self::upto(s, line.before(t));
        for i in 0..2 {
            for d in &mut now.sides[i] {
                let old = was.sides[i].iter().find(|o| o.id == d.id);
                let gave = |k: &String| old.and_then(|o| o.gave.get(k)).copied().unwrap_or(0);
                d.news = (
                    d.dealt - old.map_or(0, |o| o.dealt),
                    d.gave.iter().map(|(k, v)| (k.clone(), v - gave(k))).filter(|g| g.1 > 0).collect(),
                    d.fired > old.map_or(0, |o| o.fired),
                );
            }
        }
        now
    }
    fn upto(s: &Show, until: f32) -> Self {
        let b = &s.b;
        let first = &b.events[0].after;
        let side = |id: &str| (b.unit(id).side != "A") as usize;
        let mut each: BTreeMap<String, Deeds> = BTreeMap::new();
        let mut loose: BTreeMap<(usize, &'static str), i64> = BTreeMap::new();
        let (mut hp, mut falls, mut top) = (vec![], vec![], (0, 0, String::new()));
        let mut turns = 1;
        let mut before = first;
        let mut told = 0f32;
        for (e, c) in b.events.iter().zip(&s.cues) {
            if !c.skip {
                told = told.max(if e.kind == "death" { c.at } else { c.arrive });
            }
            if told > until + 0.01 {
                break;
            }
            turns = turns.max(e.turn);
            let mine = |each: &mut BTreeMap<String, Deeds>, id: &str, f: &dyn Fn(&mut Deeds)| f(each.entry(id.into()).or_default());
            match e.kind.as_str() {
                "trigger" => mine(&mut each, e.unit.as_deref().unwrap_or(""), &|d| d.fired += 1),
                "spent" => {
                    for id in e.more.get("dropped").and_then(|d| d.as_array()).into_iter().flatten().filter_map(|d| d.as_str()) {
                        mine(&mut each, id, &|d| d.late += 1);
                    }
                }
                "node" => {
                    for g in e.more["targets"].as_array().into_iter().flatten() {
                        for k in GIFTS {
                            if let Some(n) = g.get(k).and_then(|v| v.as_i64()) {
                                // Removing Bomb or Plague is not a gift of that status.
                                let kind = match e.more["ability"].as_str() {
                                    Some("cleanse") => "cleanse",
                                    Some("break") => "break",
                                    Some("siphon") if k == "rob" => "siphon",
                                    _ => k,
                                };
                                mine(&mut each, e.unit.as_deref().unwrap_or(""), &|d| *d.gave.entry(kind.into()).or_default() += if k == "summon" { 1 } else { n });
                            }
                        }
                    }
                }
                "slam" => {
                    for h in e.more["hits"].as_array().into_iter().flatten() {
                        let id = h["unit"].as_str().unwrap_or("");
                        let n = |v: &serde_json::Value, k: &str| v[k].as_i64().unwrap_or(0);
                        let total = n(h, "total").max(1);
                        let had = before.get(id).map_or(0, |s| s.hp.max(0));
                        // Nobody loses more than they had.
                        let real = n(h, "soak") + n(h, "lost").min(had);
                        let by = 1 - side(id);
                        if total > top.0 && e.more["kind"] != "fatigue" {
                            let part = |p: &&serde_json::Value| n(p, "a") * p["c"].as_i64().unwrap_or(1);
                            let who = h["parts"].as_array().into_iter().flatten().filter(|p| p["src"].is_string()).max_by_key(part);
                            top = (total, by, who.and_then(|p| p["src"].as_str()).unwrap_or("").into());
                        }
                        for p in h["parts"].as_array().into_iter().flatten() {
                            let v = (n(p, "a") * p["c"].as_i64().unwrap_or(1)) as f64 / total as f64 * real as f64;
                            let v = v.round() as i64;
                            let over = (n(p, "a") * p["c"].as_i64().unwrap_or(1) - v).max(0);
                            match p["src"].as_str().filter(|u| side(u) == by) {
                                Some(u) => mine(&mut each, u, &|d| {
                                    d.dealt += v;
                                    d.over += over;
                                }),
                                None => {
                                    let k = match p["node"].as_str() {
                                        Some("plague") => "plague",
                                        Some("fatigue") => "fatigue",
                                        _ => "bomb",
                                    };
                                    *loose.entry((by, k)).or_default() += v;
                                }
                            }
                        }
                    }
                }
                "death" => {
                    let id = e.unit.as_deref().unwrap_or("");
                    falls.push((c.at, side(id)));
                    mine(&mut each, id, &|d| d.fell = Some(e.turn));
                }
                _ => {}
            }
            let mut sum = [0; 2];
            for (id, st) in e.after.iter().filter(|(_, s)| s.alive) {
                sum[side(id)] += st.hp.max(0);
            }
            if hp.last().is_none_or(|l: &(f32, [i64; 2])| l.1 != sum) {
                hp.push((if e.kind == "death" { c.at } else { c.arrive }, sum));
            }
            before = &e.after;
        }
        let end = before;
        let mut sides = [vec![], vec![]];
        for u in &b.units {
            let mut d = each.remove(&u.id).unwrap_or_default();
            let now = end.get(&u.id);
            if now.is_none() && until < f32::MAX {
                // Not there yet.
                continue;
            }
            if let Some(s) = now.filter(|s| s.alive) {
                d.fell = None;
                d.hp = Some((s.hp.max(0), s.max.max(1)));
            }
            d.id = u.id.clone();
            (d.looks, d.trigger, d.count) = (u.looks(), u.trigger.clone(), 1);
            let row: &mut Vec<Deeds> = &mut sides[side(&u.id)];
            // The team one by one, whoever joined later by kind.
            let kin = row.iter_mut().find(|r| !first.contains_key(&u.id) && r.trigger.is_none() && r.looks == d.looks);
            match kin {
                Some(k) => {
                    k.count += 1;
                    k.dealt += d.dealt;
                    k.over += d.over;
                    (k.fell, k.hp) = (None, None);
                }
                None => row.push(d),
            }
        }
        for ((by, k), v) in loose {
            if v > 0 {
                sides[by].push(Deeds { id: k.into(), dealt: v, loose: Some(k), count: 1, ..Default::default() });
            }
        }
        let last = s.last.as_ref().map(|l| {
            let hit = s.slams.last().and_then(|s| s.hits.iter().find(|h| h.unit == l.victim)).map_or(0, |h| h.total);
            (l.unit.clone(), l.victim.clone(), hit)
        });
        let worst = hp.windows(2).map(|w| (w[1].0, w[0].1[0] - w[1].1[0])).filter(|w| w.1 > 0).max_by_key(|w| w.1);
        Self { turns, sides, hp, falls, top, worst, last }
    }
    /// Where the way on is.
    pub fn next() -> Rect {
        Rect::from_center_size(pos2(W * 0.5, 652.), vec2(180., 46.))
    }
    pub fn onward(puzzle:bool) -> Rect {
        if puzzle {Rect::from_center_size(pos2(W*0.5,640.),vec2(212.,84.))} else {Self::next()}
    }
    /// Back into the fight at the moment that is told.
    pub fn open() -> Rect {
        Rect::from_center_size(pos2(W * 0.5 - 214., 652.), vec2(200., 40.))
    }
    /// Back to the numbers of the whole fight.
    pub fn whole() -> Rect {
        Rect::from_center_size(pos2(W * 0.5 + 214., 652.), vec2(200., 40.))
    }
    pub fn graph() -> Rect {
        Rect::from_min_max(pos2(LEFT_END, 108.), pos2(RIGHT_END, 196.))
    }
    fn names(looks: &[String]) -> String {
        looks.iter().map(|l| content::called(l)).collect::<Vec<_>>().join(" + ")
    }

    /// One line that says how it ended.
    fn verdict(&self, show: &Show) -> Vec<(String, Color32)> {
        let mut bits = vec![(format!("{} {}", content::ui("turn"), self.turns), ICE)];
        if let Some((by, to, hit)) = self.last.as_ref().filter(|l| l.2 > 0) {
            let ink = |id: &str| if show.b.unit(id).side == "A" { LEFT } else { RIGHT };
            bits.push((format!("    {}  ", content::ui("last")), ICE));
            if by.is_empty() {
                bits.push((content::name(false, if show.slams.last().is_some_and(|s| s.tired.is_some()) { "fatigue" } else { "plague" }), ASH));
            } else {
                bits.push((Self::names(&show.b.unit(by).looks()), ink(by)));
            }
            bits.push((" → ".into(), ICE));
            bits.push((Self::names(&show.b.unit(to).looks()), ink(to)));
            bits.push((format!("  {}", short(*hit)), HOT));
        }
        if self.top.0 > 0 {
            bits.push((format!("    {}  ", content::ui("biggest")), ICE));
            if !self.top.2.is_empty() {
                bits.push((format!("{}  ", Self::names(&show.b.unit(&self.top.2).looks())), if self.top.1 == 0 { LEFT } else { RIGHT }));
            }
            bits.push((short(self.top.0), HOT));
        }
        bits
    }

    /// `pin` is the moment that is told instead of the whole, `k` how far it has come in, `hand` the pointer.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, pen: &mut Pen, show: &Show, line: &bar::Line, pin: Option<(f32, &Tally)>, k: f32, clock: f32, hand: Option<Pos2>, puzzle:bool) -> bool {
        let end = show.end;
        let (label, c) = match show.b.outcome() {
            Outcome::Win => ("win", GOLD),
            Outcome::Loss => ("loss", LIFE),
            Outcome::Draw => ("draw", ICE),
        };
        pen.settled(k >= 1.);
        if let Some((t, _)) = pin {
            pen.num(&format!("{} {}", content::ui("turn"), line.turn(t)), pos2(W * 0.5, 40.), Side::Mid, 40., Color32::WHITE, ICE, k, ICE, 0.3);
        } else {
            pen.num(content::ui(label), pos2(W * 0.5, 40.), Side::Mid, 50. * mix(0.7, 1., back(k)), Color32::WHITE, c, k, c, 0.6);
        }
        let bits = pin.map_or_else(|| self.verdict(show), |(t, _)| {
            let bits = line.about(show, t, 0.3);
            // The turn is said above.
            if bits.len() > 2 { bits[2..].to_vec() } else { vec![] }
        });
        let mut x = W * 0.5 - bits.iter().map(|b| pen.width(&b.0, 16.)).sum::<f32>() * 0.5;
        for (s, c) in &bits {
            pen.settled(k >= 1.);
            x = pen.num(s, pos2(x, 82.), Side::Left, 16., *c, *c, k, ICE, 0.).right();
        }

        let most = self.sides.iter().flatten().map(|d| d.dealt).max().unwrap_or(1).max(1);
        let rows = self.sides.iter().map(Vec::len).max().unwrap_or(1);
        let step = (376. / rows as f32).min(54.);
        let mut told = None;
        let now = pin.map_or(self, |p| p.1);
        for (i, x0) in [(0, 78.), (1, 672.)] {
            let team = if i == 0 { LEFT } else { RIGHT };
            pen.settled(k >= 1.);
            pen.num(content::ui(if i == 0 { "us" } else { "them" }), pos2(x0, 222.), Side::Left, 18., team, team, k, team, 0.2);
            let sum: i64 = now.sides[i].iter().map(|d| d.dealt).sum();
            pen.num(&format!("{} {}", short(sum), content::ui("damage")), pos2(x0 + 530., 222.), Side::Right, 16., EMBER, EMBER, k, HOT, 0.);
            for (j, d) in now.sides[i].iter().enumerate() {
                let y = 242. + step * (j as f32 + 0.5);
                let k = k * ramp(k, 0.05 * j as f32, 0.6);
                let r = Rect::from_min_size(pos2(x0 - 8., y - step * 0.5 + 1.), vec2(546., step - 2.));
                let on = hand.is_some_and(|h| r.contains(h));
                if on {
                    pen.plate(r, 8., fade(team, 0.09 * k), fade(team, 0.35 * k), 1.2);
                    told = Some((d, r, team));
                }
                if d.news.2 || d.news.0 > 0 || !d.news.1.is_empty() {
                    pen.plate(r, 8., fade(team, 0.13 * k), Color32::TRANSPARENT, 0.);
                }
                self.row(pen, d, x0, y, step, most, team, k, clock + 0.7 * j as f32, i == 1);
            }
        }
        let next = Self::onward(puzzle);
        let on = hand.is_some_and(|h| next.contains(h));
        pen.glow(next.center(), 130., c, (0.12 + 0.2 * on as i32 as f32) * k);
        pen.plate(next, 11., fade(tint(INK, GOLD, if on { 0.4 } else { 0.12 }), k), fade(GOLD, k), 2.);
        pen.settled(k >= 1.);
        let action = if !puzzle { content::ui("on") } else if show.b.outcome() == Outcome::Win { "Puzzles" } else { "Retry" };
        pen.num(action, next.center(), Side::Mid, if puzzle {28.} else {21.}, GOLD, GOLD, k, GOLD, 0.);
        if pin.is_some() {
            for (r, word) in [(Self::open(), "open"), (Self::whole(), "whole")] {
                let on = hand.is_some_and(|h| r.contains(h));
                pen.plate(r, 10., fade(tint(INK, ICE, if on { 0.3 } else { 0.08 }), k), fade(ICE, if on { 0.95 } else { 0.5 } * k), 1.6);
                pen.settled(k >= 1.);
                pen.num(content::ui(word), r.center(), Side::Mid, 17., Color32::WHITE, ICE, k, ICE, 0.);
            }
        }
        // Last, so that what it says lies over the lists.
        self.lines(pen, line, end, pin.map(|p| p.0), k, hand);
        if let Some((d, r, team)) = told.filter(|_| k >= 1.) {
            self.tell(pen, d, r, team);
        }
        told.is_some()
    }
    /// HP of both sides over the same line as the bar below.
    fn lines(&self, pen: &Pen, line: &bar::Line, end: f32, pin: Option<f32>, k: f32, hand: Option<Pos2>) {
        let r = Self::graph();
        let top = self.hp.iter().flat_map(|h| h.1).max().unwrap_or(1).max(1) as f32;
        let y = |v: i64| mix(r.bottom() - 3., r.top() + 6., v as f32 / top);
        pen.plate(r, 6., fade(INK, 0.7 * k), fade(ICE, 0.22 * k), 1.2);
        for t in &line.turns {
            let x = x_of(*t, end);
            pen.line(pos2(x, r.top()), pos2(x, r.bottom()), 1.2, ICE, 0.16 * k);
        }
        let grow = LEFT_END + (RIGHT_END - LEFT_END) * k;
        for (i, c) in [(1, RIGHT), (0, LEFT)] {
            let mut pts = vec![];
            for (j, (t, v)) in self.hp.iter().enumerate() {
                let (a, b) = (x_of(*t, end), self.hp.get(j + 1).map_or(RIGHT_END, |n| x_of(n.0, end)));
                pts.push((pos2(a.min(grow), y(v[i])), 0.95 * k));
                pts.push((pos2((b - 1.).max(a).min(grow), y(v[i])), 0.95 * k));
            }
            let mut m = epaint::Mesh::default();
            for w in pts.windows(2) {
                let b = m.vertices.len() as u32;
                for (p, k) in [(w[0].0, 0.16), (w[1].0, 0.16), (pos2(w[1].0.x, r.bottom()), 0.02), (pos2(w[0].0.x, r.bottom()), 0.02)] {
                    m.colored_vertex(pen.cam.at(p), fade(c, k * pts[0].1));
                }
                m.add_triangle(b, b + 1, b + 2);
                m.add_triangle(b, b + 2, b + 3);
            }
            pen.s.paint.add(Shape::mesh(m));
            pen.trail(&pts, 2.6, c);
        }
        for (t, side) in &self.falls {
            let i = self.hp.partition_point(|h| h.0 <= *t + 0.01).max(1) - 1;
            let p = pos2(x_of(*t, end), y(self.hp[i].1[*side]));
            pen.s.paint.circle_filled(pen.cam.at(p), 4.4, fade(INK, k));
            pen.s.paint.circle_filled(pen.cam.at(p), 3.2, fade(Color32::WHITE, k));
        }
        if let Some((t, v)) = self.worst {
            // The moment that cost the most.
            let i = self.hp.partition_point(|h| h.0 < t).min(self.hp.len() - 1);
            let p = pos2(x_of(t, end), mix(y(self.hp[i].1[0]), y(self.hp[i].1[0] + v), 0.5));
            pen.settled(k >= 1.);
            let right = p.x < W * 0.8;
            pen.num(&format!("-{}", short(v)), p + vec2(if right { 8. } else { -8. }, 0.), if right { Side::Left } else { Side::Right }, 17., Color32::WHITE, HOT, k, HOT, 0.7);
        }
        pen.settled(k >= 1.);
        pen.num(content::ui("hp"), pos2(LEFT_END - 12., r.center().y), Side::Right, 16., LIFE, LIFE, 0.9 * k, LIFE, 0.);
        if let Some(t) = pin {
            // What comes after the moment is dimmed.
            let x = x_of(t, end);
            pen.plate(Rect::from_min_max(pos2(x, r.top()), r.max), 0., fade(INK, 0.62 * k), Color32::TRANSPARENT, 0.);
            pen.line(pos2(x, r.top() - 4.), pos2(x, r.bottom() + 4.), 2.4, Color32::WHITE, k);
            let v = self.hp[self.hp.partition_point(|x| x.0 <= t + 0.01).max(1) - 1].1;
            for (i, c) in [(1, RIGHT), (0, LEFT)] {
                pen.s.paint.circle_filled(pen.cam.at(pos2(x, y(v[i]))), 5.5, fade(Color32::WHITE, k));
                pen.s.paint.circle_filled(pen.cam.at(pos2(x, y(v[i]))), 4., fade(c, k));
            }
        }
        // Where the moment already is there is nothing more to say.
        if let Some(h) = hand.filter(|h| r.contains(*h) && pin.is_none_or(|t| (x_of(t, end) - h.x).abs() > 16.)) {
            pen.line(pos2(h.x, r.top()), pos2(h.x, r.bottom()), 1.6, Color32::WHITE, 0.8 * k);
            let i = self.hp.partition_point(|x| x.0 <= t_of(h.x, end)).max(1) - 1;
            let v = self.hp[i].1;
            let cols = vec![vec![Row { bits: vec![(format!("{} {}   ", content::ui("turn"), line.turn(t_of(h.x, end))), Color32::WHITE), (short(v[0]), LEFT), (" : ".into(), ICE), (short(v[1]), RIGHT), (format!("   {}", content::ui("rewind")), GOLD)], ..Default::default() }]];
            let (each, tall) = card::measure(pen, &cols, &TIP);
            let c = Rect::from_min_size(pos2((h.x - each[0] * 0.5).clamp(14., W - 14. - each[0]), r.bottom() + 6.), vec2(each[0], tall));
            pen.settled(false);
            card::paint(pen, c, &cols, &each, &TIP, 9., 0., ICE, 1.);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn row(&self, pen: &mut Pen, d: &Deeds, x0: f32, y: f32, step: f32, most: i64, team: Color32, k: f32, clock: f32, left: bool) {
        let r = (step * 0.36).min(19.);
        let at = pos2(x0 + 20., y);
        let dim = if d.fell.is_some() { 0.55 } else { 1. };
        if let Some(key) = d.loose {
            pen.icon(false, key, at, r * 1.7, fade(layer(key), k));
        } else {
            let mut b = Body::new(&d.looks, at, r, clock);
            b.face = if left { -1. } else { 1. };
            b.alpha = k * dim;
            pen.body(b);
            // The rim is its HP, as in the fight.
            let left = d.hp.map_or(if d.count > 1 { 1. } else { 0. }, |h| h.0 as f32 / h.1 as f32);
            pen.arc(at, r * 1.12, 2., 0., 1., team, 0.22 * k);
            pen.arc(at, r * 1.12, 3., 0., left, team, 0.95 * k);
            house_ring(pen, at, r, &d.looks, 0., 0.7 * k * dim);
        }
        // Damage as a bar, everything it gave under it.
        let x = x0 + 52.;
        let gave: Vec<(&String, &i64)> = GIFTS.iter().filter_map(|g| d.gave.get_key_value(*g)).filter(|g| *g.1 > 0).collect();
        let up = if gave.is_empty() { 0. } else { step * 0.17 };
        let long = 300. * d.dealt as f32 / most as f32 * k;
        if d.dealt > 0 {
            // A hit bigger than what was left to hit goes on as a shadow.
            let ghost = (long + 300. * d.over as f32 / most as f32 * k).min(330.);
            if d.over > 0 {
                pen.plate(Rect::from_min_size(pos2(x, y - up - 5.), vec2(ghost, 10.)), 3., fade(EMBER, 0.2 * k), Color32::TRANSPARENT, 0.);
            }
            pen.plate(Rect::from_min_size(pos2(x, y - up - 5.), vec2(long.max(3.), 10.)), 3., fade(tint(HOT, EMBER, 0.3), 0.9 * k), Color32::TRANSPARENT, 0.);
        }
        pen.settled(k >= 1.);
        let said = pen.num(&short(d.dealt), pos2(x + if d.dealt > 0 { long.max(3.) + 9. } else { 0. }, y - up), Side::Left, 17., Color32::WHITE, EMBER, if d.dealt > 0 { k } else { 0.35 * k }, HOT, 0.);
        if d.news.0 > 0 {
            pen.settled(k >= 1.);
            pen.num(&format!("+{}", short(d.news.0)), pos2(said.right() + 8., y - up), Side::Left, 17., Color32::WHITE, HOT, k, HOT, 0.5);
        }
        let mut gx = x;
        let size = (step * 0.34).min(17.);
        for (key, v) in gave {
            let icon = if key == "summon" { "treant" } else { key.as_str() };
            let c = bright(ability_rgb(icon));
            pen.settled(k >= 1.);
            pen.icon(false, icon, pos2(gx + size * 0.5, y + step * 0.24), size, fade(c, k));
            gx = pen.num(&short(*v), pos2(gx + size + 4., y + step * 0.24), Side::Left, size * 0.9, tint(c, Color32::WHITE, 0.35), tint(c, Color32::WHITE, 0.35), k, c, 0.).right();
            if let Some(n) = d.news.1.get(key) {
                pen.settled(k >= 1.);
                gx = pen.num(&format!("+{}", short(*n)), pos2(gx + 5., y + step * 0.24), Side::Left, size * 0.9, Color32::WHITE, Color32::WHITE, k, c, 0.5).right();
            }
            gx += 12.;
        }
        // On the far side: how often it acted, and when it fell.
        let far = x0 + 530.;
        pen.settled(k >= 1.);
        if d.count > 1 {
            pen.num(&format!("×{}", d.count), pos2(far, y), Side::Right, 17., ICE, ICE, k, ICE, 0.);
        } else if let Some(trig) = &d.trigger {
            let s = format!("×{}", d.fired);
            let w = pen.num(&s, pos2(far, y - step * if d.late > 0 || d.fell.is_some() { 0.17 } else { 0. }), Side::Right, 17., Color32::WHITE, Color32::WHITE, if d.fired > 0 { k } else { 0.4 * k }, team, 0.);
            pen.icon(true, trig, pos2(w.left() - 15., w.center().y), 19., fade(tint(team, Color32::WHITE, 0.25), if d.fired > 0 { k } else { 0.4 * k }));
            let mut under = vec![];
            if d.late > 0 {
                under.push((format!("{} {}", d.late, content::ui("late")), ASH));
            }
            if let Some(t) = d.fell {
                under.push((format!("{} {}", content::ui("fell in"), t), LIFE));
            }
            let mut x = far;
            for (s, c) in under.iter().rev() {
                pen.settled(k >= 1.);
                x = pen.num(s, pos2(x, y + step * 0.24), Side::Right, 13.5, *c, *c, 0.9 * k, *c, 0.).left() - 12.;
            }
        }
    }
    /// The same in words.
    fn tell(&self, pen: &Pen, d: &Deeds, r: Rect, team: Color32) {
        let plain = |key: &str| content::ui(key).to_string();
        let name = d.loose.map_or_else(|| Self::names(&d.looks), |k| content::name(false, k));
        let mut rows = vec![Row { name: Some(name), ink: Some(team), ..Default::default() }];
        let mut add = |icon: Option<(bool, String, Color32)>, what: String, v: i64, c: Color32| {
            if v > 0 {
                rows.push(Row { icon, bits: vec![(what, Color32::WHITE)], end: Some((exact(v), c)), ..Default::default() });
            }
        };
        add(Some((true, "strike".into(), EMBER)), plain("dealt"), d.dealt, EMBER);
        add(Some((true, "strike".into(), ASH)), plain("over"), d.over, ASH);
        for g in GIFTS {
            let icon = if g == "summon" { "treant" } else { g };
            let c = bright(ability_rgb(icon));
            add(Some((false, icon.into(), c)), plain(&format!("gave {g}")), d.gave.get(g).copied().unwrap_or(0), c);
        }
        if let Some(t) = &d.trigger {
            add(Some((true, t.clone(), team)), plain("fired"), d.fired as i64, team);
            add(Some((true, t.clone(), ASH)), plain("too late"), d.late as i64, ASH);
        }
        let cols = vec![rows];
        let (each, tall) = card::measure(pen, &cols, &TOLD);
        let x = if r.center().x < W * 0.5 { r.right() + 8. } else { r.left() - 8. - each[0] };
        let y = (r.center().y - tall * 0.5).clamp(14., 680. - tall);
        pen.settled(false);
        card::paint(pen, Rect::from_min_size(pos2(x, y), vec2(each[0], tall)), &cols, &each, &TOLD, 9., 0., team, 1.);
    }
}
const TOLD: Style = Style { name: 18., line: 16., icon: 20., step: 25., two: false, even: false, mid: false };
