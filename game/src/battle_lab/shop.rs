//! Starter shop film: plays the recorded session crudely, then the fight. Replace all of it.
use super::film::{bright, draw_fight};
use super::kit::*;
use super::pen::*;
use super::score::*;
use bevy_egui::egui::*;

/// Seconds per step. A real film gives every step its own time.
const STEP: f32 = 1.6;

pub struct Film {
    session: Session,
    fight: Show,
}
impl Film {
    pub fn new() -> Self {
        Self { session: session(), fight: Show::new(FIGHT, fight()) }
    }
    /// Every portrait the film needs: battle number, id, look, facing.
    pub fn cast(&self) -> Vec<(usize, String, String, f32)> {
        let mut all: Vec<_> = self.fight.b.units.iter().map(|u| (FIGHT, u.id.clone(), u.look.clone(), if u.side == "A" { 1. } else { -1. })).collect();
        for s in &self.session.steps {
            for u in s.state.team.iter().chain(s.state.offers.iter().flatten()) {
                if !all.iter().any(|x| x.1 == u.id) {
                    all.push((SHOP, u.id.clone(), u.look.clone(), 1.));
                }
            }
        }
        all
    }
    pub fn log(&self) {}
    fn shop(&self) -> f32 {
        (self.session.steps.len() - 1) as f32 * STEP
    }
    pub fn duration(&self) -> f32 {
        self.shop() + self.fight.length()
    }
    pub fn draw(&self, s: &mut Stage, t: f32) {
        if t >= self.shop() {
            return draw_fight(&self.fight, s, t - self.shop());
        }
        let k = (t / STEP) as usize;
        let now = &self.session.steps[k];
        let was = &self.session.steps[k.saturating_sub(1)];
        let u = smooth(ramp(t - k as f32 * STEP, 0.2, 0.8));
        let g = self.fight.geo_at(0.);
        let mut pen = Pen { cam: Cam { shift: Vec2::ZERO, zoom: 1., about: Pos2::ZERO }, s, seen: Default::default(), solid: Default::default(), flying: Default::default() };
        pen.warm();
        // The team stands exactly where it will fight. Offers stand where the enemy will.
        let spot = |st: &ShopState, id: &str| -> Option<Pos2> {
            let step = g.r * 2. + g.gap;
            st.team.iter().position(|x| x.id == id).map(|i| pos2(W * 0.5 - step * (i as f32 + 0.75), g.unit_y)).or_else(|| {
                st.offers.iter().position(|x| x.as_ref().is_some_and(|x| x.id == id)).map(|i| pos2(W * 0.5 + step * (i as f32 + 0.75), g.unit_y))
            })
        };
        for x in now.state.team.iter().chain(now.state.offers.iter().flatten()) {
            let b = spot(&now.state, &x.id).unwrap();
            let a = spot(&was.state, &x.id).unwrap_or(b);
            unit(&mut pen, x, mixp(a, b, u), g.r, g.cell, t);
        }
        if let Some(id) = &now.unit {
            let to = spot(&now.state, now.into.as_ref().unwrap_or(id)).unwrap();
            let from = spot(&was.state, id).unwrap_or(to);
            pen.glow(mixp(from, to, u), 14., Color32::WHITE, 1.);
        }
        pen.plain(&format!("{} {}", now.i, now.kind), pos2(W * 0.5, 40.), Side::Mid, 20., Color32::GRAY, 1.);
    }
}

fn unit(pen: &mut Pen, x: &ShopUnit, at: Pos2, r: f32, cell: f32, t: f32) {
    pen.body(Body::new(SHOP, &x.id, at, r, t));
    let root = at - vec2(0., r + cell * 0.8);
    pen.icon(true, &x.trigger, root, cell * 0.5, Color32::WHITE);
    for (n, s) in x.nodes.iter().zip(&x.spots) {
        let p = root + vec2(s[0] as f32, s[1] as f32) * cell;
        let c = bright(ability_rgb(&n.ability));
        pen.line(root + (p - root) * 0.35, p - (p - root) * 0.35, 2., c, 0.6);
        pen.icon(false, &n.ability, p, cell * 0.5, c);
    }
    pen.plain(&x.p.to_string(), at + vec2(-r * 0.5, r + 20.), Side::Mid, 22., Color32::YELLOW, 1.);
    pen.plain(&x.hp.to_string(), at + vec2(r * 0.5, r + 20.), Side::Mid, 22., Color32::LIGHT_RED, 1.);
}
