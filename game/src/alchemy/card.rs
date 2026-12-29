//! The one card of the game: what a thing is called, one short line, maybe a number. Shop and fight fill in the rows.
use super::film::{ICE, INK};
use super::kit::fade;
use super::pen::*;
use bevy_egui::egui::*;

/// How the rows of a card are set.
#[derive(Clone, Copy)]
pub struct Style {
    pub name: f32,
    pub line: f32,
    pub icon: f32,
    pub step: f32,
    /// The line stands under the name, not beside it.
    pub two: bool,
    /// Every line starts at the same height, beside the longest name.
    pub even: bool,
    /// Set from the middle.
    pub mid: bool,
}
impl Style {
    pub fn high(&self, r: &Row) -> f32 {
        if r.name.is_some() { self.step } else if self.mid { 27. } else { self.step.min(34.) }
    }
}
#[derive(Clone, Default)]
pub struct Row {
    pub icon: Option<(bool, String, Color32)>,
    /// In the colour of its icon.
    pub name: Option<String>,
    pub ink: Option<Color32>,
    pub bits: Vec<(String, Color32)>,
    pub end: Option<(String, Color32)>,
    pub rule: bool,
}
/// Between a name and the number after it.
const GAP: f32 = 26.;
/// Where the short lines start when they stand level beside the names.
fn first(pen: &Pen, rows: &[Row], st: &Style) -> Option<f32> {
    st.even.then(|| rows.iter().filter_map(|r| r.name.as_ref()).map(|n| pen.width(n, st.name)).fold(0., f32::max) + 16.)
}
fn wide(pen: &Pen, r: &Row, st: &Style, first: Option<f32>) -> f32 {
    let size = if st.mid && r.name.is_none() { st.name } else { st.line };
    let bits: f32 = r.bits.iter().map(|b| pen.width(&b.0, size)).sum();
    let title = r.name.as_ref().map_or(0., |n| pen.width(n, st.name));
    let end = r.end.as_ref().map_or(0., |e| GAP + pen.width(&e.0, st.line));
    let icon = if r.icon.is_some() { st.icon + 14. } else { 0. };
    icon + if r.name.is_none() { bits + end } else if st.two { (title + end).max(bits) } else if bits == 0. { title + end } else { first.unwrap_or(title + 12.) + bits + end }
}
/// Width of each column, and how tall it all is.
pub fn measure(pen: &Pen, cols: &[Vec<Row>], st: &Style) -> (Vec<f32>, f32) {
    let each = cols.iter().map(|c| {
        let f = first(pen, c, st);
        c.iter().map(|r| wide(pen, r, st, f)).fold(0., f32::max) + 28.
    }).collect();
    (each, cols.iter().map(|c| c.iter().map(|r| st.high(r)).sum::<f32>()).fold(0., f32::max) + 14.)
}
/// `beat` is the pause between two rows as they come in, `halo` the colour behind a number at the end.
#[allow(clippy::too_many_arguments)]
pub fn paint(pen: &Pen, r: Rect, cols: &[Vec<Row>], each: &[f32], st: &Style, age: f32, beat: f32, halo: Color32, k: f32) {
    pen.shade(r, 26., 0.6 * k);
    pen.plate(r, 9., fade(Color32::from_rgb(11, 13, 24), 0.97 * k), fade(ICE, 0.5 * k), 1.3);
    let mut left = r.left();
    let mut i = 0;
    for (c, rows) in cols.iter().enumerate() {
        if c > 0 && !st.mid {
            pen.line(pos2(left, r.top() + 12.), pos2(left, r.bottom() - 12.), 1.5, ICE, 0.4 * k);
        }
        let right = left + each[c];
        let first = first(pen, rows, st);
        // A sum sits level with the foot of its list, everything else starts at the top.
        let list = c + 1 < cols.len() || rows.first().is_some_and(|r| r.icon.is_some() || r.name.is_some());
        let mut top = if list { r.top() + 7. } else { r.bottom() - 7. - rows.iter().map(|r| st.high(r)).sum::<f32>() };
        for row in rows {
            let k = k * ramp(age, 0.03 + i as f32 * beat, 0.12).max((beat == 0.) as i32 as f32);
            i += 1;
            let high = st.high(row);
            let y = top + high * 0.5;
            if row.rule {
                pen.line(pos2(left + 14., top), pos2(right - 12., top), 1.5, ICE, 0.5 * k);
            }
            top += high;
            let mut x = left + 14.;
            if let Some((trig, key, c)) = &row.icon {
                pen.icon(*trig, key, pos2(x + st.icon * 0.5, y), st.icon, fade(*c, k));
                x += st.icon + 14.;
            }
            let center = (left + right) * 0.5;
            let from = x;
            let (mut line, mut head, mut after) = (y, y, None);
            if let Some(name) = &row.name {
                let c = row.ink.or(row.icon.as_ref().map(|i| i.2)).unwrap_or(Color32::WHITE);
                if st.two {
                    (head, line) = (y - st.line * 0.62, y + st.name * 0.6);
                }
                if st.mid && st.two {
                    // The number stands right after the name, and both together in the middle.
                    let more = row.end.as_ref().map_or(0., |e| GAP * 0.6 + pen.width(&e.0, st.name));
                    x = center - (pen.width(name, st.name) + more) * 0.5;
                }
                let end = pen.num(name, pos2(x, head), Side::Left, st.name, c, c, k, ICE, 0.).right();
                after = Some(end + GAP * 0.6).filter(|_| st.mid && st.two);
                x = if st.two { from } else { first.map_or(end + 12., |f| x + f) };
            }
            let size = if st.mid && row.name.is_none() { st.name } else { st.line };
            if st.mid && st.two {
                x = center - row.bits.iter().map(|b| pen.width(&b.0, size)).sum::<f32>() * 0.5;
            }
            for (s, c) in &row.bits {
                x = pen.num(s, pos2(x, line), Side::Left, size, *c, *c, k, ICE, 0.).right();
            }
            if let Some((s, c)) = &row.end {
                let (x, side, size) = after.map_or((right - 13., Side::Right, st.line), |x| (x, Side::Left, st.name));
                // As on a tile, keep the value or target apart from the name.
                let chip = st.mid || row.icon.as_ref().is_some_and(|i| i.0) && row.name.is_some();
                if chip {
                    let width = pen.width(s, size);
                    let center = pos2(x + if after.is_some() { width * 0.5 } else { -width * 0.5 }, head);
                    pen.plate(Rect::from_center_size(center, vec2(width + 12., size * 1.15)), 5., fade(INK, k), fade(*c, 0.6 * k), 1.2);
                }
                pen.num(s, pos2(x, head), side, size, if chip { Color32::WHITE } else { *c }, *c, k, if chip { *c } else { halo }, 0.3);
            }
        }
        left = right;
    }
}
