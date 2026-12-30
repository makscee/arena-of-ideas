//! Every hero there is, drawn by the shop itself: the gallery (`alchemy/gallery/page.html`) shows this in a frame.
//! One table a row, nothing can be bought or moved. The page says who stands where, and scrolls.
use super::content;
use super::film::*;
use super::kit::*;
use super::look::{Marks, draw_row};
use super::page;
use super::pen::*;
use super::score::Geo;
use super::table::*;
use arena_alchemy::Run;
use bevy_egui::egui::*;
use serde::Deserialize;

/// How wide the shelf is, in the game's points. A narrow window shows less of it rather than tiny things.
const WIDE: f32 = 1100.;
const SMALLEST: f32 = 0.62;
const HEAD: f32 = 50.;

pub fn zoom(width: f32) -> f32 {
    (width / WIDE).max(SMALLEST)
}
#[derive(Deserialize, Default)]
struct Group {
    title: String,
    /// The key of an icon, and whether it is a trigger's.
    #[serde(default)]
    icon: Option<(bool, String)>,
    /// A house colour, or a tier.
    #[serde(default)]
    house: String,
    #[serde(default)]
    tier: usize,
    names: Vec<String>,
}
/// What the page wants to see.
#[derive(Deserialize, Default)]
struct Wish {
    /// The whole content, with the numbers changed in the gallery.
    content: String,
    groups: Vec<Group>,
    #[serde(default)]
    chosen: String,
    /// Who wakes the chosen one or is woken by it.
    #[serde(default)]
    linked: Vec<String>,
    #[serde(default)]
    changed: Vec<String>,
}
struct Row {
    /// Where its floor is on the whole shelf.
    floor: f32,
    /// Where it begins and ends there.
    from: f32,
    to: f32,
    table: Table,
}
impl Row {
    fn visible(&self, top: f32, height: f32) -> bool {
        let below = if self.table.hover.is_some() { 160. } else { 0. };
        self.to + below >= top && self.from <= top + height + 20.
    }
}
struct Head {
    y: f32,
    group: usize,
}
pub struct Shelf {
    wish: Wish,
    rows: Vec<Row>,
    heads: Vec<Head>,
    tall: f32,
    viewport: std::ops::Range<f32>,
    /// How wide it was laid out for.
    room: f32,
    t: f32,
    now: Option<f64>,
    debt: f32,
    hand: Hand,
    /// Where the hand went down.
    pressed: Option<Pos2>,
    told: String,
}
impl Shelf {
    pub fn new() -> Self {
        Self { wish: Wish::default(), rows: vec![], heads: vec![], tall: 0., viewport: 0.0..0.0, room: 0., t: 0., now: None, debt: 0., hand: Hand { at: pos2(-999., -999.), ..Default::default() }, pressed: None, told: String::new() }
    }
    fn lay(&mut self, room: f32, run: &Run) {
        self.room = room;
        let c = content::rules();
        let one = Geo::BASE.r * 2. + Geo::BASE.pad;
        let each = ((room - EDGE * 2.) / one).round().max(3.) as usize;
        let scale = (room - EDGE * 2.) / (one * each as f32);
        let g = Geo::shop(scale);
        (self.rows, self.heads) = (vec![], vec![]);
        let mut y = 14.;
        let mut id = 1;
        for (i, group) in self.wish.groups.iter().enumerate() {
            if !group.title.is_empty() {
                self.heads.push(Head { y: y + HEAD * 0.5, group: i });
                y += HEAD;
            }
            for names in group.names.chunks(each) {
                let units: Vec<_> = names.iter().filter_map(|n| c.hero(n)).map(|h| {
                    id += 1;
                    arena_alchemy::make(c, id, h)
                }).collect();
                let table = Table::shelf(run, &units, scale, room, self.t);
                // Only as much sky as its tallest shape needs.
                let up = table.units.iter().flat_map(|u| &u.tiles).map(|x| g.unit_y - x.at.x.y + x.size.x * 0.5).fold(0., f32::max);
                let floor = y + up + 22.;
                let to = floor + g.r * 1.1 + g.stat * 1.16 + 40.;
                self.rows.push(Row { floor, from: y, to, table });
                y = to;
            }
            y += 10.;
        }
        // Room for a card under the last row.
        self.tall = y + 130.;
    }
    pub fn frame(&mut self, s: &mut Stage, zoom: f32, now: f64, events: &[f32], run: &Run) {
        let dt = (now - self.now.unwrap_or(now)).clamp(0., 0.05) as f32;
        self.now = Some(now);
        let wish = page::gameShelf();
        if !wish.is_empty() {
            match serde_json::from_str::<Wish>(&wish) {
                Ok(w) => {
                    // Who is chosen changes nothing about where things stand.
                    let same = w.content == self.wish.content && w.groups.iter().map(|g| (&g.title, &g.names)).eq(self.wish.groups.iter().map(|g| (&g.title, &g.names)));
                    if w.content != self.wish.content {
                        content::change(&w.content);
                    }
                    self.wish = w;
                    if !same {
                        self.room = 0.;
                    }
                }
                Err(e) => bevy::log::error!("ALCHEMY shelf: {e}"),
            }
        }
        if (s.size.x - self.room).abs() > 0.5 && !self.wish.groups.is_empty() {
            self.lay(s.size.x, run);
        }
        let mut click = None;
        for e in events.chunks_exact(3) {
            let h = Hand { at: pos2(e[0], e[1]), down: e[2] > 0., lost: e[2] < 0. };
            if h.down && !self.hand.down {
                self.pressed = Some(h.at);
            } else if !h.down && self.hand.down {
                click = self.pressed.take().filter(|p| !h.lost && (*p - h.at).length() < 8.).or(click);
            }
            self.hand = Hand { lost: false, ..h };
        }
        self.debt += dt;
        let steps = (self.debt / DT) as usize;
        self.debt -= steps as f32 * DT;
        self.t += steps as f32 * DT;
        let top = page::gameScroll() / zoom;
        self.viewport = top..top + s.size.y;
        let mut chosen = None;
        let mut over = None;
        for (i, r) in self.rows.iter_mut().enumerate() {
            let shift = r.floor - top - r.table.b.g.unit_y;
            // A card hangs below its row only while hovered.
            if !r.visible(top, s.size.y) {
                r.table.t += steps as f32 * DT;
                r.table.hover = None;
                continue;
            }
            let hand = Hand { at: self.hand.at - vec2(0., shift), down: false, lost: false };
            for _ in 0..steps {
                r.table.step(hand);
            }
            r.table.cries.clear();
            if r.table.hover.is_some() {
                over = Some(i);
            }
            if let Some(p) = click {
                chosen = r.table.under(p - vec2(0., shift)).and_then(|h| Some(r.table.unit(h.unit())?.data.looks[0].clone())).or(chosen);
            }
        }
        // The page scrolls to whoever is chosen, and needs to know how far down there is.
        let see = self.rows.iter().find(|r| r.table.units.iter().any(|u| u.data.looks[0] == self.wish.chosen)).map(|r| [r.from * zoom, r.to * zoom]);
        let told = serde_json::json!({ "tall": (self.tall * zoom).round(), "zoom": zoom, "see": see, "chosen": self.wish.chosen }).to_string();
        if told != self.told {
            page::gameTold(&told);
            self.told = told;
        }
        if let Some(name) = chosen {
            page::gameTold(&serde_json::json!({ "click": name }).to_string());
        }
        self.draw(s, top, over);
    }
    /// Only prepare the two rows just beyond either edge, starting below.
    pub fn upcoming(&self) -> impl Iterator<Item = &str> {
        let below = self.rows.iter().filter(|r| r.from > self.viewport.end).take(2);
        let above = self.rows.iter().rev().filter(|r| r.to < self.viewport.start).take(2);
        below.chain(above).flat_map(|r| &r.table.units).map(|u| u.data.looks[0].as_str())
    }
    fn draw(&self, s: &mut Stage, top: f32, over: Option<usize>) {
        let still = Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO };
        let bottom = s.size.y;
        {
            let pen = Pen::new(Cam { shift: vec2(0., -top.rem_euclid(27.)), ..still }, s);
            pen.warm();
            dots(&pen, &Geo { unit_y: 1e9, ..Geo::BASE }, self.t, 1.1, &[], &|_| (Vec2::ZERO, 0.));
            for h in &self.heads {
                let (g, at) = (&self.wish.groups[h.group], pos2(EDGE + 6., h.y - top + top.rem_euclid(27.)));
                if h.y - top < -40. || h.y - top > bottom + 40. {
                    continue;
                }
                let c = if g.tier > 0 { content::tier_ink(g.tier) } else if !g.house.is_empty() { content::bright(content::house_rgb(&g.house)) } else { ICE };
                let mut x = at.x;
                if let Some((trigger, key)) = &g.icon {
                    pen.icon(*trigger, key, at + vec2(12., 0.), 24., c);
                    x += 34.;
                }
                let r = pen.num(&g.title, pos2(x, at.y), Side::Left, 21., c, c, 1., c, 0.);
                pen.num(&g.names.len().to_string(), pos2(r.right() + 14., at.y), Side::Left, 16., ICE, ICE, 0.6, ICE, 0.);
            }
        }
        let marks = Marks { chosen: &self.wish.chosen, linked: &self.wish.linked, changed: &self.wish.changed };
        let inspect = page::gameAsked();
        let mut bad = vec![];
        let mut said = vec![];
        // The one with an open card goes over its neighbours.
        for i in (0..self.rows.len()).filter(|i| Some(*i) != over).chain(over) {
            let r = &self.rows[i];
            if !r.visible(top, bottom) {
                continue;
            }
            let (a, b) = draw_row(&r.table, s, r.floor - top - r.table.b.g.unit_y, bottom, &marks, inspect);
            said.extend(a);
            bad.extend(b.into_iter().filter(|b| !b.starts_with("off")));
        }
        cursor(&Pen::new(still, s), self.hand.at, if self.hand.down { 0.84 } else { 1. });
        if inspect {
            let units: Vec<_> = self.rows.iter().flat_map(|r| {
                let y = r.floor - top - r.table.b.g.unit_y;
                r.table.units.iter().map(move |u| serde_json::json!({ "name": u.data.looks[0], "at": [u.at.x.x, u.at.x.y + y], "p": u.data.p, "hp": u.data.hp,
                    "tiles": u.tiles.iter().map(|x| serde_json::json!({ "key": x.icon, "at": [x.at.x.x, x.at.x.y + y] })).collect::<Vec<_>>() }))
            }).collect();
            page::gameState(&serde_json::json!({ "units": units, "said": said, "bad": bad, "chosen": self.wish.chosen }).to_string());
        }
    }
}
