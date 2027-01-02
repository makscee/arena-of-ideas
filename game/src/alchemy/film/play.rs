//! A person drives: play, pause, restart, speed, pick a fight, and look at anything.
use super::*;

/// What the page and the hand want from the next frame.
#[derive(Default)]
pub struct Player {
    /// Seconds played.
    pub at: f32,
    pub paused: bool,
    pub twice: bool,
    /// The player has read how it ended and goes on.
    pub home: bool,
    /// One step forward: it runs to here and stops.
    until: Option<f32>,
    /// The hand holds the line of time.
    drag: bool,
    /// It went somewhere else instead of playing on: what lies between is not heard.
    pub jumped: bool,
    pub skipped: bool,
    dim: f32,
    focus: Option<(Thing, f32)>,
    /// What was looked at last fades out where it was.
    last: Option<(Thing, f32, f32)>,
    seat: Seat,
    /// How far this fight was ever watched, and how much time the line below holds.
    pub seen: f32,
    pub span: f32,
    /// The moment the numbers at the end are told for, instead of the whole fight.
    pub pin: Option<(f32, Tally)>,
    /// The hand moves that moment along the graph.
    scrub: bool,
    /// Seconds since the ring was pressed.
    click: Option<f32>,
    // Cosmetic taps use wall time so pausing or scrubbing the film never replays them.
    tapping: Option<Pos2>,
    taps: Vec<(Pos2, f32)>,
    pub tap_sound: Option<f32>,
    reading_row: bool,
}
/// Real input for one frame, in screen points.
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub pointer: Option<Pos2>,
    pub click: bool,
    pub moved_or_lost: bool,
    pub down: bool,
    pub dt: f32,
}
impl Player {
    pub fn new(twice: bool) -> Self {
        Self { twice, ..Default::default() }
    }
    pub fn keys(&mut self, keys: &str, film: &Film) {
        for key in keys.chars() {
            match key {
                'p' if self.at >= film.show.end => self.home |= self.read(film.show.end),
                'p' => self.toggle(film.show.end),
                's' => self.twice = !self.twice,
                'b' => self.back(film),
                'n' => self.forth(film),
                _ => {}
            }
        }
    }
    /// Whether how it ended is there to read.
    pub fn read(&self, end: f32) -> bool {
        self.at > end + CURTAIN + 0.2
    }
    pub fn verdict(&self, end:f32) -> bool {
        self.at >= end + CURTAIN + 0.65 && self.pin.is_none() && !self.drag && !self.scrub
    }
    pub fn free(&self) -> bool {
        !self.reading_row && !self.paused && !self.drag && !self.scrub && self.pin.is_none() && self.focus.is_none()
    }
    fn toggle(&mut self, end: f32) {
        self.until = None;
        if self.at < end {
            self.paused = !self.paused;
            self.click = Some(0.);
        }
    }
    fn go(&mut self, t: f32) {
        self.at = t;
        self.until = None;
        self.jumped = true;
    }
    /// The numbers of one moment of the fight.
    fn pin(&mut self, film: &Film, t: f32) {
        let t = film.line.nearest(t);
        if self.pin.as_ref().is_none_or(|p| p.0 != t) {
            self.pin = Some((t, Tally::at(&film.show, &film.line, t)));
        }
    }
    fn back(&mut self, film: &Film) {
        self.go(film.line.before(self.at.min(film.show.end)));
        self.paused = true;
    }
    /// It plays what happens next and stops. Asked again on the way, it is there at once.
    fn forth(&mut self, film: &Film) {
        if let Some(t) = self.until {
            self.go(t);
        }
        self.until = film.line.next(self.at);
        self.paused = false;
    }
}
/// How long the winners have the stage before the sum of the fight.
const CURTAIN: f32 = 0.75;
impl Film {
    /// The fight under a person's hand.
    pub fn play(&self, s: &mut Stage, p: &mut Player, input: Input) -> Vec<String> {
        p.tap_sound = None;
        p.reading_row = false;
        let show = &self.show;
        let end = show.end;
        let spare = (s.size - vec2(W, 720.)) * 0.5;
        let pad = vec2(if spare.x < 0.5 { 0. } else { spare.x }, if spare.y < 0.5 { 0. } else { spare.y });
        let hand = input.pointer.map(|q| q - pad);
        let foot = 706.;
        let transport = input.pointer.filter(|_|self.puzzle && p.at<end).and_then(|h| {
            crate::puzzles::transport(s.size).into_iter().find(|(_,r)|r.contains(h)).map(|(action,_)|action)
        });
        let press = transport.or_else(||hand.and_then(|h| bar::at(h, foot)));
        (p.jumped, p.skipped) = (false, false);
        if input.click {
            match press {
                Some(bar::Press::Back) => p.back(self),
                Some(bar::Press::Forth) if p.at < end => p.forth(self),
                Some(bar::Press::Play) if p.at >= end => {
                    p.go(0.);
                    p.paused = false;
                }
                Some(bar::Press::Play) => p.toggle(end),
                Some(bar::Press::Speed) => p.twice = !p.twice,
                Some(bar::Press::Skip) if p.seen >= end => {
                    if p.at < end {
                        p.go(end + CURTAIN);
                    }
                    (p.paused, p.pin) = (false, None);
                }
                Some(bar::Press::Skip) if p.at < end => {
                    p.go(end);
                    (p.paused, p.jumped, p.skipped) = (false, false, true);
                }
                Some(bar::Press::Line) => p.drag = true,
                None if p.read(end) => {
                    let h = hand.unwrap_or_default();
                    if Tally::onward(self.puzzle).contains(h) {
                        p.home = true;
                    } else if Tally::graph().contains(h) {
                        p.scrub = true;
                    } else if let Some((t, _)) = p.pin.as_ref().filter(|_| Tally::open().contains(h)) {
                        // From just before, so that it is seen happening.
                        p.go(self.line.before(*t));
                        (p.paused, p.pin) = (false, None);
                    } else if Tally::whole().contains(h) {
                        p.pin = None;
                    }
                }
                _ => {}
            }
        }
        p.drag &= input.down;
        p.scrub &= p.at >= end;
        if let Some(h) = hand.filter(|_| p.scrub) {
            p.pin(self, bar::t_of(h.x, end));
        }
        p.scrub &= input.down;
        if p.span == 0. {
            p.span = bar::span_of(0., end);
        }
        if let Some(h) = hand.filter(|_| p.drag) {
            // Never past what was watched.
            let to = bar::t_of(h.x, p.span).min(p.seen);
            if (to - p.at).abs() > 0.001 {
                p.go(to);
            }
        } else if !p.paused {
            p.at += input.dt * if p.twice { 2. } else { 1. };
            if let Some(t) = p.until.filter(|t| p.at >= *t) {
                p.until = None;
                if t < end {
                    p.at = t;
                    p.paused = true;
                }
            }
        }
        p.seen = p.seen.max(p.at.min(end));
        p.span += (bar::span_of(p.seen, end) - p.span) * (1. - (-input.dt * 7.).exp());
        if p.seen >= end && (p.span - end).abs() < 0.02 {
            p.span = end;
        }
        if let Some(c) = &mut p.click {
            *c += input.dt;
        }
        let t = p.at;
        let over = t >= end;
        let flat = Cam { shift: pad, zoom: 1., about: Pos2::ZERO };
        let curtain = smooth(ramp(t, end + CURTAIN, 0.3));
        if curtain >= 1. {
            // How it ended has the stage to itself.
            let mut pen = Pen::new(flat, s);
            pen.warm();
            pen.keep = Some(Rect::from_min_size(Pos2::ZERO, pen.s.size).shrink(5.));
            backdrop(&pen, &show.geo_at(end), t + show.base, 1., 1., 1.);
            let k = ramp(t, end + CURTAIN + 0.3, 0.35);
            p.reading_row = self.tally.draw(&mut pen, show, &self.line, p.pin.as_ref().map(|p| (p.0, &p.1)), k, t + show.base, hand, self.puzzle);
            self.line.draw(&pen, show, foot, p.pin.as_ref().map_or(end, |p| p.0), p.seen, p.span, hand, press, p.drag, false, p.twice);
            return pen.check();
        }
        let look = Look { dim: 0., hot: vec![], hand: None };
        let mut cam = camera(show, t);
        cam.shift += pad;
        let mut scene = Scene { w: show, g: show.geo_at(t), t, look, digits_now: show.digits(t), pen: Pen::new(cam, s) };
        scene.pen.warm();
        // A slam shakes the board only as far as its lowest line still shows.
        let low = show.lives.keys().filter(|u| scene.stands(u)).flat_map(|u| scene.chips(u)).map(|c| c.at.y + c.size * 0.4).fold(0., f32::max);
        let spill = scene.pen.cam.at(pos2(0., low)).y - (pad.y + foot - 16.);
        scene.pen.cam.shift.y -= spill.max(0.);
        scene.pen.keep = Some(Rect::from_min_size(Pos2::ZERO, scene.pen.s.size).shrink(5.));

        // What the hand is on.
        let dial = scene.dial() + 8.;
        let at_dial = !over && press.is_none() && !p.drag && hand.is_some_and(|h| (h - scene.budget_at()).length() < dial);
        if input.click && at_dial {
            p.toggle(end);
        }
        let thing = if at_dial || over || press.is_some() || p.drag { None } else { hand.and_then(|h| scene.under_hand(h)) };
        // An uninterrupted tap, empty at both ends. Dials, bars, scrubs,
        // inspection targets and post-fight panels have their own gestures.
        for (_, age) in &mut p.taps {
            *age += input.dt;
        }
        p.taps.retain(|(_, age)| *age < 1.3);
        let empty = hand.filter(|h| !over && !at_dial && !p.drag && press.is_none() && thing.is_none()
            && h.x >= 0. && h.x <= W && h.y >= 0. && h.y < scene.g.unit_y + scene.g.r);
        if input.click {
            p.tapping = empty;
        }
        if input.moved_or_lost || !p.tapping.zip(empty).is_some_and(|(a, b)| a.distance(b) < 9.) {
            p.tapping = None;
        }
        if !input.down && let Some(h) = p.tapping.take() {
            let cam = scene.pen.cam;
            let at = cam.about + (h + pad - cam.about - cam.shift) / cam.zoom;
            p.taps.push((at, 0.));
            p.tap_sound = Some(h.x);
        }
        match (&mut p.focus, thing) {
            (Some((a, age)), Some(b)) if *a == b => *age += input.dt,
            (was, now) => {
                if let Some((a, age)) = was.take() {
                    p.last = Some((a, age, 0.));
                }
                p.seat = None;
                *was = now.map(|b| (b, 0.));
            }
        }
        if let Some((_, _, out)) = &mut p.last {
            *out += input.dt;
        }
        p.last = p.last.take().filter(|l| l.2 < 0.12);
        // A look dims everything else. A pause alone changes nothing: it is there to look at.
        let goal = if !p.paused || over || p.focus.is_none() { 0. } else { 1. };
        p.dim += (goal - p.dim) * (1. - (-input.dt * 14.).exp());
        if (goal - p.dim).abs() < 0.01 {
            p.dim = goal;
        }
        scene.look.dim = p.dim;
        scene.look.hand = hand.filter(|_| p.paused);
        if let Some((th, _)) = &p.focus {
            scene.look.hot = scene.kin(th);
        }
        scene.draw(&p.taps);
        let mut bad = scene.pen.check();
        scene.pen.cam = flat;
        let center = scene.budget_at();
        if at_dial {
            scene.pen.ring(center, dial - 1., 4., Color32::WHITE, 0.45);
        }
        if let Some(q) = p.click.map(|c| c / 0.45).filter(|q| *q < 1. && !over) {
            scene.pen.ring(center, 20. + 90. * out3(q), 7. * (1. - q) + 1., Color32::WHITE, 1. - q);
        }
        if let Some((th, age, out)) = &p.last {
            if p.focus.is_none() && scene.here(th) {
                scene.explain(th, age + out, 1. - out / 0.12, &mut p.seat);
            }
        }
        if let Some((th, age)) = &p.focus {
            scene.explain(th, *age, smooth(ramp(*age, 0., 0.12)), &mut p.seat);
        }

        if p.paused && !self.puzzle {
            // Where a test's mouse finds everything.
            for u in show.lives.keys().filter(|u| scene.stands(u)) {
                for n in -1..show.b.unit(u).nodes.len() as i32 {
                    if show.b.unit(u).trigger.is_some() {
                        let q = scene.tile(u, n);
                        bad.push(format!("thing {u} {n} {:.1},{:.1}", q.x, q.y));
                    }
                }
                bad.push(format!("thing {u} body {:.1},{:.1}", scene.feet(u).x, scene.feet(u).y));
                if let Some(r) = scene.number(u) {
                    bad.push(format!("thing {u} number {:.1},{:.1}", r.center().x, r.center().y));
                }
            }
        }
        if curtain > 0. {
            let all = Rect::from_min_size(Pos2::ZERO, scene.pen.s.size).translate(-pad).expand(20.);
            scene.pen.plate(all, 0., fade(Color32::from_rgb(4, 5, 12), curtain), Color32::TRANSPARENT, 0.);
        }
        self.line.draw(&scene.pen, show, foot, t.min(end), p.seen, p.span, hand, press, p.drag, !p.paused && !over, p.twice);
        bad.extend(scene.pen.check());
        bad
    }
}

impl Scene<'_, '_, '_> {
    /// Whether a unit still stands on the board.
    fn stands(&self, id: &str) -> bool {
        self.w.lives.get(id).is_some_and(|l| {
            let s = l.at(self.t);
            self.t >= s.born && (s.dead.is_none() || self.t < s.rest)
        })
    }
    fn here(&self, th: &Thing) -> bool {
        match th {
            Thing::Doom(u) => self.w.dooms.get(u).is_some_and(|d| d.total.whole(self.t) > 0),
            Thing::Chip(u, "expose") => self.stands(u) && self.w.lives[u].expose.whole(self.t) > 0,
            Thing::Chip(u, key) => self.stands(u) && self.chips(u).iter().any(|c| c.key == *key),
            Thing::Tile(u, _) | Thing::Pill(u) | Thing::Body(u) => self.stands(u),
            Thing::Budget => true,
        }
    }
    /// The thing under the hand: numbers first, then abilities, then whoever carries them.
    fn under_hand(&self, h: Pos2) -> Option<Thing> {
        for (u, d) in &self.w.dooms {
            let v = d.total.whole(self.t);
            if v > 0 {
                let s = self.w.doom(v, self.t);
                let r = Rect::from_center_size(self.doom_at(u) + vec2(0., s * 0.08), vec2(span(&short(v), s) + 20., s * 0.98));
                if r.contains(h) {
                    return Some(Thing::Doom(u.clone()));
                }
            }
        }
        let mut ids: Vec<&String> = self.w.lives.keys().filter(|u| self.stands(u)).collect();
        // Whoever acts stands in front.
        ids.sort_by_key(|u| !self.w.acts.iter().any(|a| a.unit == **u && self.moving(a)));
        for u in &ids {
            let l = &self.w.lives[*u];
            if l.expose.whole(self.t) > 0 && (self.eye(u) - h).length() < 22. {
                return Some(Thing::Chip((*u).clone(), "expose"));
            }
            for c in self.chips(u) {
                if Rect::from_min_size(c.at - vec2(c.size * 0.5 + 3., c.size * 0.6), vec2(c.wide + 6., c.size * 1.2)).contains(h) {
                    return Some(Thing::Chip((*u).clone(), c.key));
                }
            }
            let unit = self.w.b.unit(u);
            if unit.trigger.is_none() {
                continue;
            }
            for n in (0..unit.nodes.len() as i32).rev() {
                let d = (self.tile(u, n) - h).abs();
                if d.x.max(d.y) < self.size(u, n) * 0.54 {
                    return Some(Thing::Tile((*u).clone(), n));
                }
            }
            // The trigger, and the number it holds under it.
            let d = h - self.tile(u, -1);
            let half = self.size(u, -1) * 0.54;
            let held = if self.waiting(u).is_some() || self.moving_now(u) { held_size(self.g.rest) } else { 0. };
            if d.x.abs() < half && d.y > -half && d.y < half + held {
                return Some(Thing::Pill((*u).clone()));
            }
        }
        let g = &self.g;
        ids.iter().find(|u| {
            let d = h - self.feet(u);
            d.length() < g.r * 1.18 || d.x.abs() < g.r + g.pad * 0.4 && d.y > 0. && d.y < g.r * 1.1 + g.stat * 1.2
        }).map(|u| Thing::Body((*u).clone()))
    }
    fn moving_now(&self, id: &str) -> bool {
        self.w.acts.iter().any(|a| a.unit == id && self.moving(a))
    }
    /// The wake a unit's trigger is about right now: the one it acts on, or the one it holds.
    fn woken(&self, id: &str) -> Option<usize> {
        if let Some(a) = self.w.acts.iter().find(|a| a.unit == id && self.moving(a)) {
            let t = &self.w.b.events[a.trig];
            return self.w.wakes.iter().find(|w| w.unit == id && w.until <= a.start + 0.01 && self.w.b.events[w.ev].cause == t.cause && self.w.b.events[w.ev].a == t.a).map(|w| w.ev);
        }
        self.waiting(id).map(|w| w.ev)
    }
    /// The event of an ability in the chain that runs now.
    pub(super) fn fired(&self, id: &str, node: i32) -> Option<usize> {
        let evs = &self.w.b.events;
        let a = self.last_act(id)?;
        a.nodes.iter().copied().find(|&e| evs[e].more["node"] == node && self.t >= self.w.cues[e].land &&
            (content::rules().rules_version >= 2 || evs[e].a.unwrap_or(0) > 0))
    }
    fn about(&self, th: &Thing) -> Option<Card> {
        Some(match th {
            Thing::Doom(u) => Card::Doom(u.clone()),
            Thing::Body(u) => Card::Unit(u.clone()),
            Thing::Chip(u, key) => Card::Chip(u.clone(), key),
            Thing::Pill(u) | Thing::Tile(u, -1) => self.woken(u).map_or_else(|| Card::When(u.clone()), Card::Woken),
            Thing::Tile(u, n) => self.fired(u, *n).map_or_else(|| Card::Plain(u.clone(), *n as usize), Card::Ability),
            Thing::Budget => return None,
        })
    }
    /// Everything that belongs to the answer stays lit.
    fn kin(&self, th: &Thing) -> Vec<Thing> {
        let evs = &self.w.b.events;
        let mut out = vec![th.clone()];
        let body = |u: &str| Thing::Body(u.to_string());
        match th {
            Thing::Doom(u) => {
                out.push(body(u));
                out.extend(self.hanging(u).iter().filter_map(|a| a.src.as_deref()).map(body));
            }
            Thing::Body(u) => out.extend((-1..self.w.b.unit(u).nodes.len() as i32).map(|n| Thing::Tile(u.clone(), n))),
            Thing::Chip(u, key) => {
                out.push(body(u));
                out.extend(self.givers(u, key).iter().map(|u| body(u)));
            }
            Thing::Pill(u) | Thing::Tile(u, -1) => {
                out.push(body(u));
                if let Some(q) = self.woken(u) {
                    let why = evs[q].cause.unwrap();
                    let src = &self.w.wakes.iter().find(|w| w.ev == q).unwrap().src;
                    out.push(body(src));
                    match evs[why].kind.as_str() {
                        "node" => {
                            let who = evs[why].unit.clone().unwrap();
                            out.push(body(&who));
                            out.push(Thing::Tile(who.clone(), -1));
                            out.push(Thing::Tile(who, evs[why].more["node"].as_i64().unwrap() as i32));
                        }
                        "slam" => out.extend(evs[why].more["hits"].as_array().unwrap().iter().filter(|h| h["unit"] == src.as_str())
                            .flat_map(|h| h["parts"].as_array().unwrap()).filter_map(|p| p["src"].as_str()).map(body)),
                        "strike" => out.push(body(evs[why].more["target"].as_str().unwrap())),
                        _ => {}
                    }
                }
            }
            Thing::Tile(u, n) => {
                out.push(body(u));
                out.push(Thing::Tile(u.clone(), -1));
                if let Some(e) = self.fired(u, *n) {
                    out.extend(evs[e].more["targets"].as_array().unwrap().iter().filter_map(|g| g["unit"].as_str()).map(body));
                }
            }
            Thing::Budget => {}
        }
        out
    }
    fn explain(&self, th: &Thing, age: f32, k: f32, seat: &mut Seat) {
        self.focus_ring(th, age, k);
        if let Some(card) = self.about(th) {
            self.card(&card, &self.kin(th), age, k, seat);
        }
    }
}
