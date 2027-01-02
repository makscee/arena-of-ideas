//! Draws what stands around the table: coins, hearts, the tower, and the end of a run.
use super::content;
use super::film::*;
use super::kit::*;
use super::marks::*;
use super::pen::*;
use super::score::*;
use super::table::*;
use super::yard::*;
use bevy_egui::egui::*;
use std::f32::consts::TAU;

/// How high a floor of the tower is under the winners.
const STEP: f32 = 25.;
/// Where a finished run begins again: under the team, or on the tower.
pub fn again(tb: &Table) -> Pos2 {
    if tb.run.won { pos2(W * 0.5, 672.) } else { pos2(W * 0.5 + 90., 676.) }
}
pub fn on_again(tb: &Table, p: Pos2) -> bool {
    Rect::from_center_size(again(tb), vec2(180., 60.)).contains(p)
}
pub fn draw(pen: &Pen, tb: &Table) {
    coins(pen, tb);
    hearts(pen, tb);
    if !(tb.over() && tb.run.won) {
        tower(pen, tb);
    }
    if tb.over() {
        end(pen, tb);
    }
}
fn coins(pen: &Pen, tb: &Table) {
    let (k, b, t) = (tb.shop, tb.b, tb.t);
    let shy = (1. - ramp(t - tb.short, 0., 0.5)).powi(2);
    let own: Vec<&Coin> = tb.coins.iter().filter(|c| c.spent.is_none()).collect();
    let (n, price) = (own.len(), tb.price() as usize);
    let go = going(n, price.min(n));
    for (i, c) in own.iter().enumerate() {
        // Those that would go are lit while something to buy is in the hand.
        let hot = go.contains(&i) && !tb.over();
        let new = ramp(t, c.born, 0.12);
        let at = c.at.x + vec2((t * 60.).sin() * 3. * shy, if hot { -5. } else { 0. });
        if hot {
            coin(pen, at, 6.5, 1., k * new);
            pen.ring(at, 5.7, 1.5, Color32::WHITE, k * new);
        } else {
            // Keep the remaining coins countable. The lifted ones are the exact
            // coins yard::count will send to the purchase on release.
            coin(pen, at, 6.4, if price > 0 { 0. } else { 0.72 }, k * new);
        }
    }
    if own.is_empty() && shy > 0. && !tb.over() {
        // Nothing left to shake: the places of the coins that are missing.
        let cost = content::rules().cost as usize;
        for i in 0..cost {
            let at = b.coins() + vec2((i as f32 - (cost as f32 - 1.) * 0.5) * 17. + (t * 60.).sin() * 3. * shy, 0.);
            pen.ring(at, 6.4, 2., GOLD, 0.8 * k * shy.sqrt());
        }
    }
    for c in tb.coins.iter().filter(|c| c.spent.is_some()) {
        let v = c.at.v;
        pen.trail(&[(c.at.x - v * 0.045, 0.), (c.at.x, 0.8 * k)], 9., GOLD);
        coin(pen, c.at.x, 6.8, 1., k);
    }
    if tb.over() {
        return;
    }
    let gold = tb.face.gold as usize;
    if gold > n && n == SHOWN {
        pen.settled(true);
        pen.num(&gold.to_string(), b.coins() + vec2(0., 76.), Side::Mid, 16., GOLD, GOLD, k, GOLD, 0.);
    }
    // One of ours in the hand could become these.
    let more = content::rules().sell as usize;
    let sell = tb.selling();
    if sell == 0 && tb.held_unit().and_then(|h| tb.unit(h)).is_some_and(|u| u.ours()) {
        let k = ramp(t, tb.grabbed + 0.1, 0.25) * (0.3 + 0.12 * (t * 4.).sin());
        for i in n..n + more {
            pen.ring(coin_at(&b, i, n + more), 7., 1.8, GOLD, k * 1.6);
        }
    }
    for i in n..n + sell * more {
        coin(pen, coin_at(&b, i, n + sell * more), 7.5, 1., 0.5 + 0.4 * (t * 8.).sin());
    }
}
/// Small at the edge. When one breaks they come to the middle for it.
fn hearts(pen: &Pen, tb: &Table) {
    let lost = tb.moment().filter(|m| m.1 == Outcome::Loss).map(|m| m.0);
    let long = Table::pause(false);
    let q = lost.map_or(0., |m| smooth(ramp(m, 0., 0.3)) * (1. - smooth(ramp(m, long - 0.36, 0.36))));
    let n = tb.lives();
    let left = if content::rules().rules_version >= 3 { 92. } else { 20. };
    for i in 0..tb.face.spare {
        // Banked: a win that finds one missing puts it back.
        heart(pen, pos2(left + 4. + 21. * n as f32 + 14. * i as f32, 22.), 5., true, mix(0.35, 0.7, tb.shop));
    }
    for i in 0..n {
        let edge = pos2(left + 21. * i as f32, 22.);
        let mid = pos2(W * 0.5 + (i as f32 - tb.face.lives as f32) * 62., 300.);
        let at = mixp(edge, mid, q);
        let r = mix(8., 25., q);
        let k = mix(mix(0.45, 1., tb.shop), 1., q);
        let Some(m) = lost.filter(|_| i == tb.face.lives) else {
            // One that came back lands from above, larger, and rings.
            let u = if i + 1 == tb.face.lives { ramp(tb.t, tb.healed + HEAL, 0.7) } else { 1. };
            heart(pen, at, r * (1. + 0.9 * (1. - u).powi(2)), i < tb.face.lives && u > 0., k.max(1. - u));
            if u > 0. && u < 1. {
                pen.ring(at, r + 60. * out3(u), 5. * (1. - u) + 1., LIFE, 1. - u);
                pen.glow(at, 90., LIFE, 0.7 * (1. - u).powi(2));
            }
            continue;
        };
        if m < BREAK {
            // It feels it coming.
            let fear = ramp(m, 0.22, BREAK - 0.22);
            heart(pen, at + vec2((m * 95.).sin(), (m * 83.).cos()) * 3.5 * fear, r * (1. + 0.16 * fear), true, 1.);
            pen.glow(at, r * 3., LIFE, 0.5 * fear);
            continue;
        }
        let age = m - BREAK;
        heart(pen, at, r, false, k);
        broken(pen, at, r * 1.16, age);
        let u = 1. - ramp(age, 0., 0.5);
        pen.ring(at, r + 130. * out3(1. - u), 8. * u + 1., LIFE, u);
        pen.glow(at, 170., LIFE, 0.7 * u * u);
        for j in 0..18 {
            let h = |k: f32| hash(j as f32 * 1.9 + k);
            let life = 0.35 + 0.4 * h(1.);
            let a = age / life;
            if a < 1. {
                let p = |a: f32| at + Vec2::angled(h(2.) * TAU) * (30. + 130. * h(3.)) * out3(a) + vec2(0., 150. * a * a);
                pen.trail(&[(p((a - 0.12).max(0.)), 0.), (p(a), 1. - a)], 3.5, tint(LIFE, Color32::WHITE, h(4.) * 0.5));
            }
        }
    }
}
/// When a life that came back is seen: once the tower has gone back to its edge.
const HEAL: f32 = 0.9;
/// The two halves of a heart, falling apart.
fn broken(pen: &Pen, at: Pos2, r: f32, age: f32) {
    let k = 1. - ramp(age, 0.3, 0.3);
    if k <= 0. {
        return;
    }
    let edge = |a: f32| vec2(16. * a.sin().powi(3), -(13. * a.cos() - 5. * (2. * a).cos() - 2. * (3. * a).cos() - (4. * a).cos())) * r / 16.;
    for s in [1., -1.] {
        let mut pts: Vec<Vec2> = (0..=14).map(|i| edge(i as f32 / 14. * std::f32::consts::PI) * vec2(s, 1.)).collect();
        // The crack, the same for both.
        let (top, foot) = (pts[0].y, pts[14].y);
        for (u, x) in [(0.78, 0.16), (0.55, -0.2), (0.3, 0.18)] {
            pts.push(vec2(x * r, mix(top, foot, u)));
        }
        let turn = emath::Rot2::from_angle(s * age * 1.9);
        let off = vec2(s * (3. + 95. * age), -70. * age + 900. * age * age);
        let pts: Vec<Pos2> = pts.into_iter().map(|p| pen.cam.at(at + off + turn * p)).collect();
        let mid = pen.cam.at(at + off + turn * vec2(s * r * 0.42, -r * 0.1));
        let ink = fade(tint(LIFE, Color32::WHITE, (1. - age * 5.).max(0.)), k);
        let mut m = epaint::Mesh::default();
        m.colored_vertex(mid, ink);
        for p in &pts {
            m.colored_vertex(*p, ink);
        }
        for i in 0..pts.len() as u32 {
            m.add_triangle(0, 1 + i, 1 + (i + 1) % pts.len() as u32);
        }
        pen.s.paint.add(Shape::mesh(m));
    }
}
/// What a floor looks like: won, lost, drawn, here, or not reached yet.
pub(super) fn slab(pen: &Pen, r: Rect, floor: usize, tb: &Table, here: f32, k: f32) {
    let was = tb.path.get(floor).copied();
    let c = match was {
        Some(Outcome::Win) => LEFT,
        Some(Outcome::Loss) => LIFE,
        Some(Outcome::Draw) | None => ICE,
    };
    let (fill, edge): (f32, f32) = match was {
        Some(Outcome::Win) => (0.42, 0.7),
        Some(Outcome::Loss) => (0.1, 0.5),
        Some(Outcome::Draw) => (0.26, 0.64),
        None => (0.06, 0.32),
    };
    pen.plate(r, (r.height() * 0.26).min(6.), fade(tint(c, GOLD, here), mix(fill, 0.92, here) * k), fade(tint(c, GOLD, here), mix(edge, 1., here) * k), mix(1., 1.6, ramp(r.height(), 9., 12.)));
}
/// Small at the left edge. After a win it comes to the middle and the light climbs a floor. When the run is lost it stays large.
/// Its place at the edge of the screen. A tower that has grown stands closer, not deeper: below it is the team.
fn edge(i: usize, n: usize) -> Rect {
    let s = (300. / n as f32).min(14.);
    Rect::from_min_size(pos2(12., 58. + (n - 1 - i) as f32 * s), vec2(if i + 1 == n { 22. } else { 16. }, s * 9. / 14.))
}
fn tower(pen: &Pen, tb: &Table) {
    let n = tb.tower.floors.len();
    let t = tb.t;
    let over = tb.over();
    let m = tb.moment();
    let q = match m {
        Some((m, Outcome::Win)) => smooth(ramp(m, 0., 0.28)) * (1. - smooth(ramp(m, Table::pause(true) - 0.3, 0.3))),
        _ => 0.,
    };
    let big = tb.finale().map_or(0., |f| smooth(ramp(t, f.lit - 0.3, 0.6)));
    // When the light arrives on the next floor.
    let hop = match (tb.result, over, tb.fight) {
        (Some((outcome, at)), false, None) => Some(at + if outcome == Outcome::Win { HOP } else { Table::pause(false) - 0.1 }),
        _ => None,
    };
    let u = hop.map_or(1., |h| ramp(t, h - 0.1, 0.2));
    let place = |i: usize| {
        let up = (n - 1 - i) as f32;
        let edge = edge(i, n);
        let s = (240. / n as f32).min(24.);
        let mid = Rect::from_center_size(pos2(W * 0.5, 175. + up * s), vec2(if i + 1 == n { 124. } else { 104. }, s * 0.72));
        let s = (430. / n as f32).min(43.);
        let end = Rect::from_center_size(pos2(118., 110. + up * s), vec2(if i + 1 == n { 170. } else { 144. }, s * 0.72));
        edge.lerp_towards(&mid, q).lerp_towards(&end, big)
    };
    let floor = tb.face.floor;
    for i in 0..n {
        let here = if i + 1 == floor { if over { 1. - big } else { u } } else if i + 2 == floor && hop.is_some() { 1. - u } else { 0. };
        let r = place(i);
        slab(pen, r, i, tb, here, mix(0.9, 1., q.max(big)));
        // A life waits on this floor.
        if i + 1 > floor && content::rules().lives_banked(i + 1) > content::rules().lives_banked(i) {
            heart(pen, r.right_center() + vec2(r.height() * 0.75, 0.), r.height() * 0.42, true, 0.7);
        }
    }
    if q > 0. && u > 0. && floor > 1 && floor <= n {
        // It jumps, and lands on the next one.
        let (a, b) = (place(floor - 2), place(floor - 1));
        let land = 1. - ramp(t, hop.unwrap() + 0.05, 0.45);
        if u < 1. {
            let at = mixp(a.center(), b.center(), u) - vec2(0., 26. * (u * std::f32::consts::PI).sin());
            pen.glow(at, 40., GOLD, q);
            pen.glow(at, 14., Color32::WHITE, q);
        } else {
            pen.plate(b.expand(14. * (1. - land)), 6., Color32::TRANSPARENT, fade(GOLD, land * q), 3. * land + 0.5);
            pen.glow(b.center(), 130., GOLD, 0.6 * land * q);
        }
    }
    if big > 0. {
        // As far as it got.
        let r = place(floor - 1);
        let k = big;
        pen.plate(r.expand(3.), 8., Color32::TRANSPARENT, fade(Color32::WHITE, k), 2.2);
        pen.glow(r.center(), 120., LIFE, 0.35 * k);
        pen.settled(big >= 1.);
        pen.num(&format!("{} {floor}", content::ui("floor")), r.center(), Side::Mid, (r.height() * 0.72).min(22.), Color32::WHITE, Color32::WHITE, k, LIFE, 0.4);
    }
}
/// The floors under the winners, built as they rise.
fn ride(pen: &Pen, tb: &Table, f: Finale) {
    let h = tb.height();
    if h <= 0. {
        return;
    }
    let top = tb.b.floor_y() + 7.;
    // As wide as they stand.
    let edge = tb.row().iter().map(|u| (u.at.x.x - W * 0.5).abs()).fold(150., f32::max) + tb.b.g.r * 1.1;
    let roof = (edge * 2. + 24.).min(W - 100.);
    let n = tb.path.len();
    for i in 0..n {
        let up = h - i as f32;
        if up <= 0. {
            break;
        }
        // It slides in under their feet, and carries them from then on.
        let new = back(up.min(1.));
        let y = top + (up - 1.).max(0.) * STEP;
        if y > 760. {
            continue;
        }
        let wide = roof + 12. * (n - 1 - i) as f32;
        let r = Rect::from_center_size(pos2(W * 0.5, y + STEP * 0.4), vec2(wide * mix(0.5, 1., new), STEP * 0.76));
        let last = i + 1 == n;
        slab(pen, r, i, tb, if last { ramp(tb.t, f.top - 0.05, 0.1) } else { 0. }, up.min(1.));
        let flash = (1. - (up - 0.8).max(0.) * 1.4).clamp(0., 1.);
        pen.plate(r, 6., light(Color32::WHITE, 0.25 * flash * up.min(1.)), Color32::TRANSPARENT, 0.);
    }
    // The top.
    let age = tb.t - f.top;
    if age < 0. {
        return;
    }
    let c = pos2(W * 0.5, tb.b.floor_y());
    let u = ramp(age, 0., 1.6);
    pen.glow(c - vec2(0., 60.), 620., GOLD, 0.16 + 0.5 * (1. - u).powi(2));
    for i in 0..3 {
        let u = ramp(age, 0.13 * i as f32, 1.1);
        if u > 0. && u < 1. {
            pen.ring(c - vec2(0., 60.), 60. + 620. * out3(u), 14. * (1. - u) + 1., GOLD, 1. - u);
        }
    }
    let mut m = epaint::Mesh::default();
    for i in 0..110 {
        // Gold thrown up from both sides of the roof, falling back slowly.
        let h = |k: f32| hash(i as f32 * 1.31 + k);
        let life = 1.6 + 1.6 * h(1.);
        let a = age - 0.25 * h(2.);
        if !(0.0..life).contains(&a) {
            continue;
        }
        let s = if i % 2 == 0 { 1. } else { -1. };
        let p = |a: f32| c + vec2(s * roof * (0.2 + 0.3 * h(5.)) + s * (20. + 230. * h(3.)) * out3(a * 0.7), -(340. + 330. * h(4.)) * a + 330. * a * a);
        pen.trail_into(&mut m, &[(p((a - 0.05).max(0.)), 0.), (p(a), 1. - a / life)], 4., if h(6.) > 0.7 { Color32::WHITE } else { GOLD });
    }
    pen.s.paint.add(Shape::mesh(m));
}
fn end(pen: &Pen, tb: &Table) {
    let Some(f) = tb.finale() else { return };
    let t = tb.t;
    let won = tb.run.won;
    if won {
        ride(pen, tb, f);
        let q = ramp(t, f.top, 0.35);
        if q > 0. {
            pen.settled(q >= 1.);
            let at = pos2(W * 0.5, 562.);
            pen.shade(Rect::from_center_size(at + vec2(0., 40.), vec2(300., 190.)), 60., 0.75 * q);
            pen.num(content::ui("win"), at, Side::Mid, 104. * back(q), Color32::WHITE, GOLD, q, GOLD, 0.8);
        }
    }
    let k = ramp(t, f.top + if won { 0.9 } else { 0.2 }, 0.3);
    if k <= 0. {
        return;
    }
    let at = again(tb);
    let on = on_again(tb, tb.hand.at);
    let beat = 0.5 + 0.5 * (t * 2.4).sin();
    let r = Rect::from_center_size(at, vec2(170., 56.) * mix(0.8, 1., back(k)));
    pen.glow(at, 150., GOLD, (0.1 + 0.08 * beat + 0.2 * on as i32 as f32) * k);
    pen.plate(r, 12., fade(tint(INK, GOLD, if on { 0.4 } else { 0.12 }), k), fade(GOLD, k), 2.);
    pen.settled(k >= 1.);
    pen.num(content::ui("new"), at, Side::Mid, 24., GOLD, GOLD, k, GOLD, 0.);
}
/// The biggest hit of the run, over whoever dealt it.
pub fn pride(pen: &Pen, tb: &Table) {
    let Some(f) = tb.finale().filter(|_| tb.best.hit > 0) else { return };
    let age = tb.t - f.top - 0.25;
    if age <= 0. {
        return;
    }
    let q = ramp(age, 0., 0.3);
    let s = short(tb.best.hit);
    let Some(u) = tb.unit(&tb.best.unit).filter(|u| u.row()) else { return };
    let (mid, _) = tb.b.middle(&u.data);
    let top = u.data.spots.iter().map(|s| tb.b.cell(&u.data, *s).y).fold(tb.b.cell(&u.data, [0, 0]).y, f32::min) - tb.b.g.rest * 0.5;
    let size = 46.;
    let w = pen.width(&s, size) * 0.5 + 10.;
    let mut at = pos2((u.at.x.x + mid.x).clamp(w, W - w), (u.at.x.y + top - 34.).max(34.));
    // Above whatever rope passes there.
    let near: Vec<f32> = tb.ropes.iter().filter(|r| r.k > 0.1).filter_map(|r| {
        let (a, b) = (tb.unit(&r.link.from)?, tb.unit(&r.link.to)?);
        Some(r.curve(a.tile(&r.link.node)?, b.root(), tb.b.g.rest))
    }).flatten().filter(|p| (p.x - at.x).abs() < w + 8.).map(|p| p.y).collect();
    while at.y > 40. && near.iter().any(|y| (y - at.y).abs() < 36.) {
        at.y -= 6.;
    }
    let u1 = 1. - ramp(age, 0., 0.6);
    pen.ring(u.at.x, tb.b.g.r * 1.24, 3., HOT, 0.8 * q);
    pen.ring(at, 30. + 120. * out3(1. - u1), 6. * u1, HOT, u1);
    pen.settled(q >= 1.);
    pen.num(&s, at, Side::Mid, size * back(q), Color32::WHITE, HOT, q, HOT, 0.8 + u1);
}

#[cfg(test)]
mod tests {
    use super::super::game::MAX_CHAMPIONS;
    use super::*;

    #[test]
    fn a_grown_tower_stays_above_the_team() {
        for n in 1..=content::rules().floors as usize + MAX_CHAMPIONS {
            for i in 0..n {
                let r = edge(i, n);
                assert!(r.top() >= 50. && r.bottom() < 370., "{i} of {n}: {r:?}");
                assert!(i == 0 || r.bottom() < edge(i - 1, n).top());
            }
        }
        // As it comes with the game nothing changes.
        assert_eq!(edge(0, 10), Rect::from_min_size(pos2(12., 58. + 9. * 14.), vec2(16., 9.)));
    }
}
