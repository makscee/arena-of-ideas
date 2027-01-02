//! Navigation and layout for the second playtest's independent puzzle tables.
use super::{content, film::*, game::Game, kit::*, page, pen::*, score::Geo, table::*};
use arena_alchemy::puzzles::{self, Puzzle, PuzzlePolicy};
use bevy_egui::egui::*;
use serde_json::{Value, json};

pub fn label(id: &str) -> String {
    format!(
        "{} {}",
        if id.starts_with('A') { "Ally" } else { "Enemy" },
        &id[1..]
    )
}

pub fn bounds(r: Rect) -> Value {
    json!([r.center().x, r.center().y, r.width(), r.height()])
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub policy: PuzzlePolicy,
    pub size: Vec2,
}

impl Layout {
    pub fn tall(self) -> bool {
        self.size.y > self.size.x
    }
    pub fn zone(self, home: Home) -> Rect {
        let i = match home {
            Home::Row(_) => 0,
            Home::Offer(_) => 1,
            Home::Foe(_) => 2,
            Home::Bench(_) => unreachable!(),
        };
        if self.tall() {
            let h = (self.size.y - 288.) / 3.;
            Rect::from_min_size(pos2(0., 144. + [1., 2., 0.][i] * h), vec2(self.size.x, h))
        } else {
            Rect::from_min_size(
                pos2([0., 460., 920.][i], 96.),
                vec2([460., 460., 360.][i], 512.),
            )
        }
    }
    pub fn y(self, home: Home) -> f32 {
        self.zone(home).bottom() - if self.tall() { 136. } else { 234. }
    }
    pub fn centers(self, home: Home, widths: &[f32]) -> Vec<Pos2> {
        let sign = if matches!(home, Home::Row(_)) {
            -1.
        } else {
            1.
        };
        let mut x = self.zone(home).center().x - sign * widths.iter().sum::<f32>() * 0.5;
        widths
            .iter()
            .map(|w| {
                x += sign * w;
                pos2(x - sign * w * 0.5, self.y(home))
            })
            .collect()
    }
    pub fn fixed(self, tb: &Table) -> Vec<(String, Pos2)> {
        let mut fixed = vec![];
        for home in [Home::Offer(0), Home::Foe(0)] {
            let group: Vec<_> = tb
                .units
                .iter()
                .filter(|u| {
                    u.gone.is_none()
                        && matches!(
                            (u.home, home),
                            (Home::Offer(_), Home::Offer(_)) | (Home::Foe(_), Home::Foe(_))
                        )
                })
                .collect();
            let widths: Vec<_> = group.iter().map(|u| tb.b.wide(&u.data)).collect();
            fixed.extend(
                group
                    .into_iter()
                    .zip(self.centers(home, &widths))
                    .map(|(u, at)| (u.id.clone(), at)),
            );
        }
        fixed
    }
    // Fit the whole eventual team, including the slot being opened. No zoom
    // jump when an offer crosses the boundary or the hand changes direction.
    pub fn geometry(self, tb: &Table) -> Geo {
        self.fit(
            tb.units
                .iter()
                .filter(|u| u.gone.is_none())
                .map(|u| (u.home, u.data.as_ref())),
        )
    }
    fn fit<'a>(
        self,
        units: impl Clone + Iterator<Item = (Home, &'a super::rules::ShopUnit)>,
    ) -> Geo {
        for step in (35..=125).rev() {
            let g = Geo::shop(step as f32 * 0.01);
            let b = Board {
                g: g.raised(g.unit_y - self.y(Home::Row(0))),
                shelf: None,
            };
            let mut used = [0.; 2];
            let mut fits = true;
            for (home, data) in units.clone() {
                let area = self.zone(home);
                used[matches!(home, Home::Foe(_)) as usize] += b.wide(data);
                let top = b
                    .goals(data, data)
                    .iter()
                    .map(|g| g.off.y - g.size * 0.5)
                    .fold(-g.r, f32::min);
                fits &= self.y(home) + top > area.top() + if self.tall() { 160. } else { 76. };
            }
            if fits
                && used[0] <= self.zone(Home::Row(0)).width() - 32.
                && used[1] <= self.zone(Home::Foe(0)).width() - 32.
            {
                return b.g;
            }
        }
        let g = Geo::shop(0.35);
        g.raised(g.unit_y - self.y(Home::Row(0)))
    }
    pub fn fight(self) -> Rect {
        Rect::from_center_size(
            pos2(
                self.size.x * 0.72,
                self.size.y - if self.tall() { 74. } else { 56. },
            ),
            vec2(286., if self.tall() { 112. } else { 86. }),
        )
    }
    pub fn draw(self, pen: &Pen, tb: &Table) {
        let big = self.tall();
        for (home, name, c) in [
            (Home::Row(0), "Allies", LEFT),
            (Home::Offer(0), "Shop", GOLD),
            (Home::Foe(0), "Enemy", RIGHT),
        ] {
            let r = self.zone(home).shrink2(vec2(12., 4.));
            let y = self.y(home) + tb.b.g.r * 1.1;
            pen.line(pos2(r.left(), y), pos2(r.right(), y), 2., c, 0.55);
            let at = r.center_top() + vec2(0., 26.);
            text(pen, name, at, if big { 32. } else { 25. }, c);
            if matches!(home, Home::Row(_)) {
                let target = tb
                    .held_unit()
                    .and_then(|id| tb.places().into_iter().find(|p| p.0 == id))
                    .map(|p| p.1);
                if let Some(q) = target
                    .filter(|_| matches!(tb.aim, Aim::Slot(_)))
                    .or_else(|| {
                        tb.row()
                            .is_empty()
                            .then_some(pos2(r.center().x, self.y(home)))
                    })
                {
                    pen.ring(
                        q,
                        tb.b.g.r,
                        2.,
                        LEFT,
                        if target.is_some() { 1. } else { 0.42 },
                    );
                    pen.glow(q, tb.b.g.r * 2., LEFT, 0.15);
                    for v in [Vec2::X, Vec2::Y] {
                        pen.line(q - v * 14., q + v * 14., 3., LEFT, 0.8);
                    }
                }
            }
        }
        let coins = pos2(self.size.x * 0.27, self.fight().center().y);
        let price = tb.price();
        for i in 0..tb.face.gold {
            let p = coins
                + vec2(
                    (i as f32 - (tb.face.gold as f32 - 1.) * 0.5) * 25.,
                    if i < price { -10. } else { 0. },
                );
            super::marks::coin(pen, p, 10., 1., 1.);
            if i < price {
                pen.ring(p, 11., 2., Color32::WHITE, 1.);
            }
        }
        button(
            pen,
            self.fight(),
            "Fight",
            if tb.run.team.is_empty() {
                fade(ICE, 0.35)
            } else {
                GOLD
            },
            tb.hand.at,
        );
    }
}

fn text(p: &Pen, name: &str, at: Pos2, size: f32, c: Color32) {
    p.num(name, at, Side::Mid, size, c, c, 1., c, 0.);
}
fn button(p: &Pen, r: Rect, name: &str, c: Color32, hand: Pos2) {
    let hot = r.contains(hand);
    p.plate(r, 12., tint(INK, c, if hot { 0.26 } else { 0.10 }), c, 2.);
    text(p, name, r.center(), (r.height() * 0.35).min(48.), c);
}
fn flat() -> Cam {
    Cam {
        shift: Vec2::ZERO,
        zoom: 1.,
        about: Pos2::ZERO,
    }
}

// Enlarge the two most-used Film actions without changing the timeline.
pub fn transport(size: Vec2) -> [(bar::Press, Rect); 2] {
    let tall = size.y > size.x;
    let at = |i: f32| {
        if tall {
            Rect::from_center_size(pos2(358. + i * 564., size.y * 0.5 + 560.), vec2(504., 164.))
        } else {
            Rect::from_center_size(pos2(988. + i * 192., 48.), vec2(178., 84.))
        }
    };
    [(bar::Press::Play, at(0.)), (bar::Press::Skip, at(1.))]
}

pub struct Library {
    pub active: bool,
    catalog: Vec<Puzzle>,
    done: Vec<bool>,
    start: usize,
    selected: usize,
    game: Option<Game>,
    hand: Hand,
    press: Option<Pos2>,
    moved: bool,
    beat: f32,
    last: f64,
}

impl Library {
    pub fn new(active: bool) -> Self {
        let catalog = puzzles::catalog();
        let done = catalog
            .iter()
            .map(|p| page::puzzleCheck(&p.id, false))
            .collect();
        Self {
            active,
            catalog,
            done,
            start: 0,
            selected: 0,
            game: None,
            hand: Hand::default(),
            press: None,
            moved: false,
            beat: 0.,
            last: 0.,
        }
    }
    pub fn film(&self) -> bool {
        self.game.as_ref().is_some_and(Game::playing)
    }
    pub fn open(&mut self) {
        self.game = None;
        self.press = None;
        self.active = true;
        page::gameScreen("list");
    }
    fn begin(&mut self, size: Vec2) {
        self.beat = 0.;
        self.press = None;
        self.game = Some(Game::challenge(&self.catalog[self.selected], size));
        page::gameScreen("puzzle");
    }
    // A canceled pointer, or one that moved away and back, never selects.
    fn gesture(&mut self, events: &[f32]) -> (Option<Pos2>, i32) {
        let mut tap = None;
        let mut swipe = 0;
        for e in events.chunks_exact(3) {
            let at = pos2(e[0], e[1]);
            if e[2] > 0. && !self.hand.down {
                self.press = Some(at);
                self.moved = false;
            }
            if let Some(start) = self.press {
                self.moved |= start.distance(at) > 18.;
                if e[2] <= 0. {
                    self.press = None;
                    if e[2] == 0. {
                        let d = start - at;
                        let delta = if d.x.abs() > d.y.abs() { d.x } else { d.y };
                        if delta.abs() > 65. {
                            swipe = delta.signum() as i32;
                        } else if !self.moved {
                            tap = Some(at);
                        }
                    }
                }
            }
            self.hand = Hand {
                at,
                down: e[2] > 0.,
                lost: e[2] < 0.,
            };
        }
        (tap, swipe)
    }
    pub fn frame(&mut self, s: &mut Stage, now: f64, events: &[f32], keys: &str) -> bool {
        let dt = (now - self.last).clamp(0., 0.05) as f32;
        self.last = now;
        let size = s.size;
        let tall = size.y > size.x;
        let film = self.film();
        let (tap, swipe) = self.gesture(events);
        let hit = |r: Rect| tap.is_some_and(|p| r.contains(p));
        let h = if tall { size.x * 0.128 } else { 84. };
        let nav = |i: f32| {
            Rect::from_center_size(
                pos2(size.x * (0.15 + 0.35 * i), h * 0.5 + 6.),
                vec2(size.x * 0.26, h),
            )
        };
        let list = if film && !tall {
            Rect::from_min_size(pos2(10., 6.), vec2(185., 84.))
        } else {
            nav(1.)
        };
        let mut controls = json!({});
        let mut report = json!({});
        if self.game.is_none() {
            if hit(nav(0.)) {
                self.active = false;
                return true;
            }
            let pen = Pen::new(flat(), s);
            backdrop(&pen, &Geo::BASE, now as f32, 1., 1., 1.);
            pen.settled(true);
            let remaining = self.done.iter().filter(|v| !**v).count();
            button(&pen, nav(0.), "Title", ICE, self.hand.at);
            controls["title"] = bounds(nav(0.));
            text(
                &pen,
                "Puzzles",
                nav(1.).center(),
                if tall { 51. } else { 42. },
                GOLD,
            );
            text(
                &pen,
                &format!("{remaining} remaining"),
                nav(2.).center(),
                if tall { 29. } else { 26. },
                ICE,
            );
            let cols = if tall { 1 } else { 2 };
            let rows = if tall { 10 } else { 5 };
            let count = cols * rows;
            let pages = self.catalog.len().div_ceil(count);
            let previous = nav(0.).translate(vec2(0., size.y - h - 16.));
            let next = nav(2.).translate(vec2(0., size.y - h - 16.));
            controls["next"] = bounds(next);
            controls["previous"] = bounds(previous);
            let delta = if hit(next) || keys.contains('n') {
                1
            } else if hit(previous) || keys.contains('b') {
                -1
            } else {
                swipe
            };
            let page = ((self.start / count) as i32 + delta).clamp(0, pages as i32 - 1) as usize;
            self.start = page * count;
            button(
                &pen,
                previous,
                "<",
                if page > 0 { ICE } else { ASH },
                self.hand.at,
            );
            button(
                &pen,
                next,
                ">",
                if page + 1 < pages { ICE } else { ASH },
                self.hand.at,
            );
            text(
                &pen,
                &format!("{} / {}", page + 1, pages),
                pos2(size.x / 2., previous.center().y),
                32.,
                ICE,
            );
            let mut entries = vec![];
            let w = (size.x - 48.) / cols as f32;
            let step = (size.y - h * 2. - 48.) / rows as f32;
            for i in self.start..(self.start + count).min(self.catalog.len()) {
                let item = &self.catalog[i];
                let j = i - self.start;
                let r = Rect::from_min_size(
                    pos2(
                        30. + (j % cols) as f32 * w,
                        h + 22. + (j / cols) as f32 * step,
                    ),
                    vec2(w - 12., step - 8.),
                );
                let enabled = i == 0;
                if enabled && hit(r) && delta == 0 {
                    self.selected = i;
                    self.begin(size);
                    return false;
                }
                let checked = self.done[i];
                let ink = if checked {
                    LEFT
                } else if enabled {
                    GOLD
                } else {
                    ASH
                };
                let hot = enabled && r.contains(self.hand.at);
                pen.plate(
                    r,
                    10.,
                    tint(
                        INK,
                        ink,
                        if hot {
                            0.25
                        } else if enabled {
                            0.13
                        } else {
                            0.035
                        },
                    ),
                    fade(ink, if enabled { 0.86 } else { 0.26 }),
                    1.8,
                );
                let center = r.left_center();
                let key = content::key(item.symbol());
                let icon = if tall { 54. } else { 40. };
                text(
                    &pen,
                    &format!("{:02}", i + 1),
                    center + vec2(40., 0.),
                    if tall { 32. } else { 24. },
                    ink,
                );
                pen.icon(
                    false,
                    &key,
                    center + vec2(102., 0.),
                    icon,
                    bright(ability_rgb(&key)),
                );
                let font = if tall { 35. } else { 25. };
                let font = font * ((r.width() - 216.) / pen.width(&item.name, font)).min(1.);
                pen.num(
                    &item.name,
                    center + vec2(152., 0.),
                    Side::Left,
                    font,
                    ink,
                    ink,
                    1.,
                    ink,
                    0.,
                );
                let end = r.right_center() - vec2(38., 0.);
                if checked {
                    pen.line(end - vec2(13., 0.), end + vec2(-4., 10.), 5., LEFT, 1.);
                    pen.line(end + vec2(-4., 10.), end + vec2(15., -12.), 5., LEFT, 1.);
                } else if enabled {
                    text(&pen, ">", end, 34., ink);
                }
                entries.push(
                    json!({"bounds":bounds(r),"id":item.id,"checked":checked,"enabled":enabled}),
                );
            }
            cursor(&pen, self.hand.at, 1.);
            report = json!({"entries":entries,"remaining":remaining,"page":page,"pages":pages,"bad":pen.check()});
        } else {
            if hit(list) {
                self.open();
                return false;
            }
            if (!film || tall) && hit(nav(0.)) {
                self.open();
                self.active = false;
                return true;
            }
            if (!film || tall) && hit(nav(2.)) {
                self.begin(size);
                return false;
            }
            let g = self.game.as_mut().unwrap();
            let layout = g.table.puzzle.unwrap();
            if g.table.fight.is_none() && (layout.size - size).length() > 1. {
                g.suspend();
                g.table.arrange(Layout { size, ..layout });
            }
            let layout = g.table.puzzle.unwrap();
            g.frame(s, now, events, keys);
            if !film && g.playing() {
                page::gameScreen("film");
                self.press = None;
                return false;
            }
            let verdict = g.verdict();
            if verdict == Some(Outcome::Win) {
                if !self.done[self.selected] {
                    self.done[self.selected] = true;
                    page::puzzleCheck(&self.catalog[self.selected].id, true);
                }
                if g.timed_return() {
                    self.beat += dt;
                }
                if self.beat > 2. || g.returning() && self.beat > 0.3 {
                    self.open();
                    return false;
                }
            } else if verdict.is_some() && g.returning() {
                self.begin(size);
                return false;
            }
            let pen = Pen::new(flat(), s);
            for (i, (key, name)) in [
                ("title", "Title"),
                ("list", "Puzzles"),
                (
                    "reset",
                    if matches!(verdict, Some(Outcome::Loss | Outcome::Draw)) {
                        "Retry"
                    } else {
                        "Reset"
                    },
                ),
            ]
            .into_iter()
            .enumerate()
            {
                if film && !tall && i != 1 {
                    continue;
                }
                let r = if i == 1 { list } else { nav(i as f32) };
                controls[key] = bounds(r);
                button(&pen, r, name, ICE, self.hand.at);
            }
            if film && g.running() {
                for (action, r) in transport(size) {
                    let name = match action {
                        bar::Press::Play if g.paused() => "Play",
                        bar::Press::Play => "Pause",
                        _ => "Skip",
                    };
                    button(&pen, r, name, ICE, self.hand.at);
                }
            }
            if film
                && tall
                && let Some(v) = verdict
            {
                let (word, ink) = match v {
                    Outcome::Win => ("Victory", GOLD),
                    Outcome::Loss => ("Loss", LIFE),
                    Outcome::Draw => ("Draw", ICE),
                };
                text(&pen, word, pos2(size.x / 2., size.y / 2. - 560.), 86., ink);
            }
            if page::gameAsked() {
                report = g.state();
                report["bad"]
                    .as_array_mut()
                    .unwrap()
                    .extend(pen.check().into_iter().map(Value::String));
                report["puzzle"] = json!(self.catalog[self.selected].id);
                report["verdict"] = json!(verdict.map(|v| format!("{v:?}")));
                report["allies"] = bounds(layout.zone(Home::Row(0)));
                controls["fight"] = bounds(layout.fight());
                if film {
                    let pad = (size.y - 720.) * 0.5;
                    for (i, name) in ["back", "pause", "step", "skip", "speed"]
                        .iter()
                        .enumerate()
                    {
                        controls[*name] = bounds(Rect::from_center_size(
                            pos2(bar::BUTTONS[i].1, pad + 706.),
                            vec2(40., 28.),
                        ));
                    }
                    if g.running() {
                        controls["pause"] = bounds(transport(size)[0].1);
                        controls["skip"] = bounds(transport(size)[1].1);
                    }
                    controls["graph"] = bounds(tally::Tally::graph().translate(vec2(0., pad)));
                    controls["whole"] = bounds(tally::Tally::whole().translate(vec2(0., pad)));
                    controls["onward"] =
                        bounds(tally::Tally::onward(true).translate(vec2(0., pad)));
                }
            }
        }
        if page::gameAsked() {
            report["controls"] = controls;
            report["size"] = json!([size.x, size.y]);
            page::gameState(&report.to_string());
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::rules::view_in;
    use super::*;

    #[test]
    fn tower_opponent_only_enters_after_commitment() {
        let tower = arena_alchemy::Tower::default();
        let mut game = Game::new(1, String::new(), tower, None);
        for _ in 0..3 {
            assert!(!game.table.units.iter().any(|u| u.foe()));
            game.table.reroll();
        }
    }

    #[test]
    fn fit_the_catalog_including_forks_and_inspection_space() {
        let c = arena_alchemy::Content::load_trial(include_str!(
            "../../../alchemy/second-playtest/frozen/second-90.json"
        ))
        .unwrap();
        let mut coverage = [false; 3];
        for p in puzzles::catalog() {
            let r = p.shop(&c, &[]).unwrap();
            let offers: Vec<_> = r
                .offers
                .iter()
                .flatten()
                .map(|o| view_in(&c, &o.unit))
                .collect();
            let row: Vec<_> = r.team.iter().map(|u| view_in(&c, u)).collect();
            let foes: Vec<_> = r.opponent.team.iter().map(|u| view_in(&c, u)).collect();
            coverage[0] |= foes.len() == 2;
            coverage[1] |= offers.len() == 3;
            coverage[2] |= offers.iter().chain(&row).chain(&foes).any(|u| {
                u.nodes
                    .iter()
                    .any(|n| u.nodes.iter().filter(|x| x.parent == n.parent).count() > 1)
            });
            for size in [vec2(1280., 720.), vec2(888., 1922.)] {
                let l = Layout {
                    policy: PuzzlePolicy(p.mode()),
                    size,
                };
                let groups = [
                    (Home::Row(0), &row),
                    (Home::Offer(0), &offers),
                    (Home::Foe(0), &foes),
                ];
                let g = l.fit(
                    groups
                        .iter()
                        .flat_map(|(h, v)| v.iter().map(move |d| (*h, d))),
                );
                let b = Board { g, shelf: None };
                for (home, units) in groups {
                    let widths: Vec<_> = units.iter().map(|u| b.wide(u)).collect();
                    let area = l.zone(home);
                    let mut occupied = vec![];
                    for (at, d) in l.centers(home, &widths).into_iter().zip(units) {
                        let mut rect = Rect::from_center_size(at, Vec2::splat(g.r * 2.2));
                        for x in b.goals(d, d) {
                            rect =
                                rect.union(Rect::from_center_size(at + x.off, Vec2::splat(x.size)));
                        }
                        for right in [true, false] {
                            rect = rect.union(Rect::from_center_size(
                                at + b.stat(right),
                                vec2(g.stat * 1.17, g.stat),
                            ));
                        }
                        assert!(area.contains_rect(rect), "{} {rect:?}", p.id);
                        assert!(
                            rect.top() >= area.top() + if l.tall() { 160. } else { 76. },
                            "{} {rect:?}",
                            p.id
                        );
                        if !l.tall() {
                            assert!(rect.bottom() <= area.bottom() - 96., "{} {rect:?}", p.id);
                        }
                        assert!(
                            !occupied.iter().any(|r| rect.intersects(*r)),
                            "{} {home:?} {rect:?} {occupied:?}",
                            p.id
                        );
                        occupied.push(rect);
                    }
                }
            }
        }
        assert_eq!(coverage, [true; 3]);
    }
}
