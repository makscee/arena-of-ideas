//! Second playtest title. Show fixed examples from the tower, never the run's opponent.
//! Guest labels identify sample teams in this offline pool, not player accounts.
use super::{
    film::*,
    frame,
    kit::*,
    look, marks, page,
    pen::*,
    table::{DT, Hand, Table},
};
use bevy_egui::egui::*;

const ROOM: f32 = 888.;
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Play,
    Gallery,
    Settings,
}
impl Action {
    const ALL: [Self; 3] = [Self::Play, Self::Gallery, Self::Settings];
    fn bounds(self) -> Rect {
        let (x, w, h) = match self {
            Self::Play => (212., 248., 80.),
            Self::Gallery => (461., 204., 68.),
            Self::Settings => (693., 214., 68.),
        };
        Rect::from_center_size(pos2(x, 664.), vec2(w, h))
    }
    fn draw(self, pen: &Pen, hand: Hand, t: f32) {
        let bounds = self.bounds();
        let hot = bounds.contains(hand.at);
        let pressed = hot && hand.down;
        let r = if pressed { bounds.shrink(2.) } else { bounds };
        let (text, accent, size) = match self {
            Self::Play => ("Play", GOLD, 36.),
            Self::Gallery => ("Gallery", LEFT, 25.),
            Self::Settings => ("Settings", ICE, 25.),
        };
        let primary = self == Self::Play;
        let (fill, edge, fg) = if primary {
            let glow = 0.18 + 0.05 * (2.4 * t).sin() + if hot { 0.12 } else { 0. };
            pen.glow(r.center(), 155., GOLD, glow);
            (
                tint(GOLD, Color32::WHITE, if hot { 0.27 } else { 0.05 }),
                tint(GOLD, Color32::WHITE, 0.52),
                INK,
            )
        } else {
            let strength = if hot {
                0.24
            } else if self == Self::Gallery {
                0.11
            } else {
                0.045
            };
            (
                tint(INK, accent, strength),
                fade(accent, if hot { 1. } else { 0.68 }),
                accent,
            )
        };
        pen.plate(r, 12., fill, edge, 2.);
        let half = pen.width(text, size) * 0.5;
        let at = r.center() - vec2(half + 7., 0.);
        match self {
            Self::Play => {
                let pts = [vec2(-10., -15.), vec2(15., 0.), vec2(-10., 15.)];
                pen.s.paint.add(Shape::convex_polygon(
                    pts.map(|v| at + v).to_vec(),
                    fg,
                    Stroke::NONE,
                ));
            }
            Self::Gallery => {
                for x in [-7., 7.] {
                    for y in [-7., 7.] {
                        pen.plate(
                            Rect::from_center_size(at + vec2(x, y), Vec2::splat(9.)),
                            1.5,
                            Color32::TRANSPARENT,
                            fg,
                            2.4,
                        );
                    }
                }
            }
            Self::Settings => {
                // Same eight teeth as the in-game settings pin.
                let mut pts = Vec::with_capacity(32);
                for i in 0..8 {
                    for (offset, radius) in
                        [(-0.25, 10.2), (-0.16, 13.4), (0.16, 13.4), (0.25, 10.2)]
                    {
                        pts.push(
                            at + Vec2::angled((i as f32 + offset) * std::f32::consts::FRAC_PI_4)
                                * radius,
                        );
                    }
                }
                pen.s
                    .paint
                    .add(Shape::closed_line(pts, Stroke::new(2.4, fg)));
                pen.ring(at, 4.3, 2.4, fg, 1.);
            }
        }
        pen.num(
            text,
            r.center() + vec2(20., 0.),
            Side::Mid,
            size,
            fg,
            fg,
            1.,
            fg,
            0.,
        );
    }
}
fn row(n: usize) -> Rect {
    Rect::from_center_size(pos2(1082., 106. + n as f32 * 76.), vec2(366., 72.))
}
pub struct Title {
    table: Table,
    floors: Vec<usize>,
    selected: usize,
    ear: super::sound::Ear,
    last: Option<f64>,
    debt: f32,
    hand: Hand,
    pressed: Option<Pos2>,
}
impl Title {
    pub fn new(base: &Table) -> Self {
        let floors = (3..=base.tower.floors.len()).rev().take(8).collect();
        Self {
            table: Table::display(base, &base.tower.champion().team, ROOM, 0.),
            floors,
            selected: 0,
            ear: Default::default(),
            last: None,
            debt: 0.,
            hand: Hand {
                at: pos2(-999., -999.),
                ..Default::default()
            },
            pressed: None,
        }
    }
    pub fn frame(
        &mut self,
        s: &mut Stage,
        now: f64,
        events: &[f32],
        keys: &str,
        base: &Table,
    ) -> bool {
        self.debt += (now - self.last.unwrap_or(now)).clamp(0., 0.05) as f32;
        self.last = Some(now);
        if keys.contains('p') {
            return true;
        }
        for e in events.chunks_exact(3) {
            let h = Hand {
                at: pos2(e[0], e[1]),
                down: e[2] > 0.,
                lost: e[2] < 0.,
            };
            if h.down && !self.hand.down {
                self.pressed = Some(h.at)
            }
            if !h.down
                && self.hand.down
                && self
                    .pressed
                    .take()
                    .is_some_and(|p| !h.lost && p.distance(h.at) < 18.)
            {
                if let Some(action) = Action::ALL.into_iter().find(|a| a.bounds().contains(h.at)) {
                    match action {
                        Action::Play => return true,
                        Action::Gallery => page::gameGallery(),
                        Action::Settings => page::gameSettings(),
                    }
                } else if let Some(i) = (0..self.floors.len()).find(|&i| row(i).contains(h.at)) {
                    self.selected = i;
                    let units = &base.tower.floors[self.floors[i] - 1][0].team;
                    self.table = Table::display(base, units, ROOM, self.table.t);
                } else if h.at.x < ROOM && self.table.under(h.at).is_none() {
                    self.table.wave(h.at, 3.);
                    self.table.say("step", 0.7, 0., h.at.x);
                }
            }
            self.hand = h;
        }
        let tb = &mut self.table;
        while self.debt >= DT {
            tb.step(Hand {
                at: self.hand.at,
                ..Default::default()
            });
            self.debt -= DT;
        }
        self.ear.hear(tb.cries.iter(), 0., 0.);
        tb.cries.clear();
        let (words, bad) = look::draw_table(tb, s);
        let mut pen = Pen::new(
            Cam {
                shift: Vec2::ZERO,
                zoom: 1.,
                about: Pos2::ZERO,
            },
            s,
        );
        let t = tb.t;
        let floor = self.floors[self.selected];
        let at = self.hand.at;
        let champ = self.selected == 0;
        let ink = if champ { GOLD } else { ICE };
        pen.settled(true);
        pen.num(
            &format!(
                "{}  /  Floor {}",
                if champ { "Champion" } else { "Boss" },
                floor
            ),
            pos2(ROOM / 2., 36.),
            Side::Mid,
            26.,
            ink,
            ink,
            1.,
            ink,
            0.2,
        );
        pen.num(
            &format!("Guest {}", floor),
            pos2(ROOM / 2., 84.),
            Side::Mid,
            50.,
            Color32::WHITE,
            ink,
            1.,
            ink,
            0.6,
        );
        pen.num(
            "Ladder",
            pos2(1082., 38.),
            Side::Mid,
            28.,
            ICE,
            ICE,
            1.,
            ICE,
            0.,
        );
        for (i, &f) in self.floors.iter().enumerate() {
            let r = row(i);
            let y = r.center().y;
            let selected = i == self.selected;
            let c = if selected { GOLD } else { ICE };
            let k = if selected || r.contains(at) { 1. } else { 0.8 };
            let slab = Rect::from_center_size(pos2(929., y), vec2(51., 41.));
            frame::slab(&pen, slab, f - 1, tb, if selected { 1. } else { 0. }, k);
            pen.num(
                &f.to_string(),
                slab.center(),
                Side::Mid,
                21.,
                if selected { INK } else { ICE },
                if selected { INK } else { ICE },
                1.,
                c,
                0.,
            );
            pen.num(
                &format!("Guest {}", f),
                pos2(967., y),
                Side::Left,
                20.,
                c,
                c,
                k,
                c,
                0.,
            );
            let lineup = &base.tower.floors[f - 1][0].team;
            for (j, u) in lineup.iter().enumerate() {
                let p = pos2(1246. - j as f32 * 36., y);
                let mut b = Body::new(&u.looks, p, 14.5, t + look::clock_of(&u.id.to_string()));
                b.alpha = k;
                pen.body(b);
                marks::house_ring(&pen, p, 15., &u.looks, 0., 0.85 * k);
            }
        }
        for action in Action::ALL {
            action.draw(&pen, self.hand, t);
        }
        cursor(&pen, at, if self.hand.down { 0.84 } else { 1. });
        if page::gameAsked() {
            let units: Vec<_> = tb
                .units
                .iter()
                .map(|u| {
                    serde_json::json!({
                        "air": u.air, "center": [u.at.x.x, u.at.x.y],
                        "nodes": u.tiles.iter().map(|x| [x.at.x.x, x.at.x.y]).collect::<Vec<_>>()
                    })
                })
                .collect();
            page::gameState(
                &serde_json::json!({"title":floor,"units":units,"words":words,"bad":bad})
                    .to_string(),
            );
        }
        false
    }
}
