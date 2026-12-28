//! A person drives: play, pause, restart, speed, pick a fight, and look at anything.
use super::*;

/// What the page and the hand want from the next frame.
#[derive(Default)]
pub struct Player {
    /// Seconds played.
    pub at: f32,
    pub paused: bool,
    pub twice: bool,
    /// Fights to pick from, and the one that plays.
    pub names: Vec<String>,
    pub name: String,
    /// It began in the shop: no veil, no list of fights, and a way to the end in place of a restart.
    pub shop: bool,
    /// Set when another fight was picked.
    pub pick: Option<String>,
    menu: bool,
    dim: f32,
    focus: Option<(Thing, f32)>,
    /// What was looked at last fades out where it was.
    last: Option<(Thing, f32, f32)>,
    seat: Seat,
    /// Seconds since the ring was pressed.
    click: Option<f32>,
}
/// Real input for one frame, in screen points.
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub pointer: Option<Pos2>,
    pub click: bool,
    pub dt: f32,
}
impl Player {
    /// A recorded fight, with the others to pick from.
    pub fn picked(name: &str, names: Vec<String>, twice: bool) -> Self {
        Self { name: name.into(), names, twice, ..Default::default() }
    }
    /// A fight that begins in the shop.
    pub fn visiting() -> Self {
        Self { shop: true, ..Default::default() }
    }
    pub fn keys(&mut self, keys: &str, end: f32) {
        for key in keys.chars() {
            match key {
                'p' => self.toggle(end),
                'r' if !self.shop => self.restart(),
                's' => self.twice = !self.twice,
                _ => {}
            }
        }
    }
    pub fn toggle(&mut self, end: f32) {
        if self.at >= end {
            self.restart();
        } else {
            self.paused = !self.paused;
            self.click = Some(0.);
        }
    }
    pub fn restart(&mut self) {
        self.at = 0.;
        self.paused = false;
        self.focus = None;
        self.last = None;
    }
}
/// Names on screen drop their number: `1-first` reads `first`.
pub fn title(name: &str) -> &str {
    name.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches('-')
}

impl Film {
    /// One fight under a person's hand. `hold` shows an exact moment instead, for tests.
    pub fn play(&self, s: &mut Stage, p: &mut Player, input: Input, hold: Option<f32>) -> Vec<String> {
        let show = &self.shows[0];
        let end = show.length();
        let spare = (s.size - vec2(W, 720.)) * 0.5;
        let pad = vec2(if spare.x < 0.5 { 0. } else { spare.x }, if spare.y < 0.5 { 0. } else { spare.y });
        let hand = input.pointer.map(|q| q - pad);
        if !p.paused && hold.is_none() {
            p.at += input.dt * if p.twice { 2. } else { 1. };
        }
        if let Some(c) = &mut p.click {
            *c += input.dt;
        }
        let f = hold.unwrap_or(p.at);
        let over = f >= end;
        let tau = show.clock(f).0;
        let look = Look { dim: 0., hot: vec![], hand: None, live: true };
        let mut cam = camera(show, tau);
        cam.shift += pad;
        let mut scene = Scene { w: show, g: show.geo_at(tau), t: tau, look, digits_now: show.digits(tau), pen: Pen::new(cam, s) };
        scene.pen.warm();
        // A slam shakes the board only as far as its lowest line still shows.
        let low = show.lives.keys().filter(|u| scene.stands(u)).flat_map(|u| scene.chips(u)).map(|c| c.at.y + c.size * 0.4).fold(0., f32::max);
        let spill = scene.pen.cam.at(pos2(0., low)).y - (scene.pen.s.size.y - 6.);
        scene.pen.cam.shift.y -= spill.max(0.);
        scene.pen.keep = Some(Rect::from_min_size(Pos2::ZERO, scene.pen.s.size).shrink(5.));

        // What the hand is on.
        let dial = scene.dial() + 8.;
        let at_dial = !over && hand.is_some_and(|h| (h - scene.budget_at()).length() < dial);
        let foot = 720. + pad.y - 17.;
        let left = 22. - pad.x;
        let right = W + pad.x - 22.;
        let name = title(&p.name).to_string();
        let name = name.as_str();
        let wide = scene.pen.width(name, 17.) + 18.;
        let strip = |x: f32, w: f32| Rect::from_min_max(pos2(x - 8., foot - 15.), pos2(x + w + 8., foot + 15.));
        let (at_name, at_speed, at_again) = (strip(left, wide), strip(right - 24., 24.), strip(right - 66., 20.));
        let on = |r: Rect| hand.is_some_and(|h| r.contains(h));
        let line = 25.;
        let list = Rect::from_min_max(pos2(left - 8., foot - 24. - line * p.names.len() as f32), pos2(left + 170., foot - 18.));
        let row = |i: usize| Rect::from_min_size(pos2(list.left(), list.top() + 3. + line * i as f32), vec2(list.width(), line));
        let busy = at_dial || !p.shop && on(at_name) || on(at_speed) || on(at_again) || p.menu && on(list);
        if input.click {
            if p.menu && on(list) {
                p.pick = (0..p.names.len()).find(|&i| on(row(i))).map(|i| p.names[i].clone());
                p.menu = false;
            } else if on(at_name) && !p.shop {
                p.menu = !p.menu;
            } else {
                p.menu = false;
                if at_dial {
                    p.toggle(end);
                } else if on(at_speed) {
                    p.twice = !p.twice;
                } else if on(at_again) && p.shop {
                    p.at = end;
                    p.paused = false;
                } else if on(at_again) {
                    p.restart();
                }
            }
        }
        let thing = if busy || p.menu { None } else { hand.and_then(|h| scene.under_hand(h)) };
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
        // A pause dims the board a little, a look dims everything else.
        let goal = if !p.paused || over { 0. } else if p.focus.is_some() { 1. } else { 0.45 };
        p.dim += (goal - p.dim) * (1. - (-input.dt * 14.).exp());
        if (goal - p.dim).abs() < 0.01 {
            p.dim = goal;
        }
        scene.look.dim = p.dim;
        scene.look.hand = hand.filter(|_| p.paused);
        if let Some((th, _)) = &p.focus {
            scene.look.hot = scene.kin(th);
        }
        if !p.shop && (busy || p.focus.is_some()) {
            let icon = if busy { CursorIcon::PointingHand } else { CursorIcon::Default };
            scene.pen.s.ui.ctx().set_cursor_icon(icon);
        }

        scene.draw();
        let mut bad = scene.pen.check();
        scene.pen.cam = Cam { shift: pad, zoom: 1., about: Pos2::ZERO };
        scene.bars(if p.paused && !over { p.dim.max(0.3) / 0.45 } else { 0. }.min(1.));
        let center = scene.budget_at();
        if at_dial && !p.paused {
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

        bad.append(&mut scene.pen.notes.take());
        if p.paused {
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

        // Tiny controls in the corners.
        let pen = &scene.pen;
        let ink = |r: Rect| if on(r) { 1. } else { 0.42 };
        if !p.shop {
            let k = if p.menu { 1. } else { ink(at_name) };
            let r = pen.num(name, pos2(left, foot), Side::Left, 17., ICE, ICE, k, ICE, 0.);
            let tip = pos2(r.right() + 12., foot + if p.menu { 3. } else { -3. });
            let up = if p.menu { -6. } else { 6. };
            pen.line(tip + vec2(-5., 0.), tip + vec2(0., up), 2.2, ICE, k);
            pen.line(tip + vec2(5., 0.), tip + vec2(0., up), 2.2, ICE, k);
        }
        pen.num(if p.twice { "2×" } else { "1×" }, pos2(right, foot), Side::Right, 17., ICE, ICE, if p.twice { ink(at_speed).max(0.8) } else { ink(at_speed) }, ICE, 0.);
        let c = pos2(right - 56., foot);
        if p.shop {
            // Straight to the end.
            let k = if over { 0. } else { ink(at_again) };
            for x in [-7., 0.] {
                pen.line(c + vec2(x, -6.), c + vec2(x + 6., 0.), 2.2, ICE, k);
                pen.line(c + vec2(x, 6.), c + vec2(x + 6., 0.), 2.2, ICE, k);
            }
            pen.line(c + vec2(8., -6.), c + vec2(8., 6.), 2.2, ICE, k);
        } else {
            let k = if over { 0.75 + 0.25 * (f * 4.).sin() } else { ink(at_again) };
            pen.arc(c, 7.5, 2.4, 0.08, 0.86, ICE, k);
            let head = c + Vec2::angled((0.08 - 0.25) * TAU) * 7.5;
            pen.line(head, head + vec2(0.5, -7.), 2.2, ICE, k);
            pen.line(head, head + vec2(7., 0.5), 2.2, ICE, k);
        }
        if p.menu {
            pen.plate(list, 9., fade(Color32::from_rgb(11, 13, 24), 0.97), fade(ICE, 0.35), 1.2);
            for (i, n) in p.names.iter().enumerate() {
                let r = row(i);
                let k = if *n == p.name || on(r) { 1. } else { 0.55 };
                let c = if *n == p.name { LEFT } else { Color32::WHITE };
                pen.num(title(n), pos2(left + 4., r.center().y), Side::Left, 17., c, c, k, c, 0.);
            }
        }
        let veil = if p.shop { 0. } else { 1. - ramp(f, 0., CUT) };
        if veil > 0. {
            for b in s.bodies_mut() {
                b.alpha *= 1. - veil;
            }
            s.paint.rect_filled(Rect::from_min_size(Pos2::ZERO, s.size), 0., Color32::from_black_alpha((255. * smooth(veil)) as u8));
        }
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
    fn fired(&self, id: &str, node: i32) -> Option<usize> {
        let evs = &self.w.b.events;
        let a = self.last_act(id)?;
        a.nodes.iter().copied().find(|&e| evs[e].more["node"] == node && evs[e].a.unwrap_or(0) > 0 && self.t >= self.w.cues[e].land)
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
