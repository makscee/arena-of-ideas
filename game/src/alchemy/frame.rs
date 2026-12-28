//! What stands around the table: coins, hearts, the tower, and the end of a run.
use super::content;
use super::film::*;
use super::kit::*;
use super::marks::*;
use super::pen::*;
use super::table::*;
use bevy_egui::egui::*;

/// Where a finished run begins again.
pub const AGAIN: Pos2 = pos2(960., 400.);
pub fn again(p: Pos2) -> bool {
    Rect::from_center_size(AGAIN, vec2(170., 56.)).contains(p)
}
/// Places of the coins, the next to be spent last.
pub fn coin_at(b: &Board, i: usize, n: usize) -> Pos2 {
    let per = 7;
    let row = i / per;
    let len = (n - row * per).min(per);
    b.coins() + vec2(((i % per) as f32 - (len as f32 - 1.) * 0.5) * 17., row as f32 * 17.)
}
pub fn draw(pen: &Pen, tb: &Table, record: u32) {
    let k = tb.shop;
    let b = tb.b;
    let t = tb.t;
    // Coins. Those that would go are lit while something to buy is in the hand.
    let n = tb.face.gold as usize;
    let price = tb.price() as usize;
    let shy = (1. - ramp(t - tb.short, 0., 0.5)).powi(2);
    let sell = tb.selling();
    if !tb.run.over {
        let shown = n.min(28);
        for i in 0..shown {
            let p = coin_at(&b, i, shown) + vec2((t * 60.).sin() * 3. * shy, 0.);
            let hot = i + price >= shown;
            coin(pen, p, 6.4 * if hot { 1.15 } else { 1. }, if hot { 1. } else { 0.72 }, k);
        }
        if n > shown {
            pen.settled(true);
            pen.num(&n.to_string(), b.coins() + vec2(0., 76.), Side::Mid, 16., GOLD, GOLD, k, GOLD, 0.);
        }
        // One of ours in the hand could become these.
        let could = tb.held_unit().and_then(|h| tb.unit(h)).is_some_and(|u| u.row());
        if could && sell == 0 {
            let more = content::rules().sell as usize;
            let k = ramp(t, tb.grabbed + 0.1, 0.25) * (0.3 + 0.12 * (t * 4.).sin());
            for i in n..n + more {
                pen.ring(coin_at(&b, i, n + more), 7., 1.8, GOLD, k * 1.6);
            }
        }
        for i in n..n + sell * content::rules().sell as usize {
            coin(pen, coin_at(&b, i, n + sell), 7.5, 1., 0.5 + 0.4 * (t * 8.).sin());
        }
    }
    // Hearts and floors at the left edge.
    for i in 0..content::rules().lives {
        heart(pen, pos2(20. + 21. * i as f32, 22.), 8., i < tb.face.lives, mix(0.45, 1., k));
    }
    let floors = tb.tower.floors.len();
    for i in 0..floors {
        let y = 58. + (floors - 1 - i) as f32 * 14.;
        // A team that beat the champion stands above it.
        let floor = tb.face.floor + tb.run.won as usize;
        let here = i + 1 == floor;
        let done = i + 1 < floor;
        let w = if i + 1 == floors { 22. } else { 16. };
        let c = if here { GOLD } else if done { LEFT } else { ICE };
        pen.plate(Rect::from_min_size(pos2(12., y), vec2(w, 9.)), 2.5, fade(c, if here { 0.9 } else if done { 0.35 } else { 0.08 }), fade(c, if here { 1. } else { 0.35 }), 1.);
    }
    if tb.run.over {
        end(pen, tb, record);
    }
}
fn end(pen: &Pen, tb: &Table, record: u32) {
    pen.settled(true);
    let c = if tb.run.won { GOLD } else { ICE };
    pen.num(&if tb.run.won { content::ui("win").to_string() } else { format!("{} {}", content::ui("floor"), tb.run.floor) }, pos2(960., 250.), Side::Mid, 54., Color32::WHITE, c, 1., c, 0.6);
    pen.settled(true);
    pen.num(&short(record as i64), pos2(960., 318.), Side::Mid, 34., Color32::WHITE, HOT, 1., HOT, 0.6);
    let on = again(tb.hand.at);
    pen.plate(Rect::from_center_size(AGAIN, vec2(170., 56.)), 12., fade(tint(INK, GOLD, if on { 0.35 } else { 0.1 }), 1.), GOLD, 2.);
    pen.settled(true);
    pen.num(content::ui("new"), AGAIN, Side::Mid, 24., GOLD, GOLD, 1., GOLD, 0.);
}
