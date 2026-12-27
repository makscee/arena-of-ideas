//! The shop film: a scripted hand plays the table once, up front, and every frame is a snapshot of that play.
use super::film::draw_fight;
use super::hand::Script;
use super::kit::*;
use super::look::draw_table;
use super::pen::*;
use super::score::*;
use super::table::*;
use bevy_egui::egui::*;
use std::sync::Arc;

/// Snapshots per second.
const RATE: usize = 120;
/// From calling the fight until everyone has landed and the battle takes over.
const ARRIVE: f32 = 2.1;
/// The winners get a breath at the end.
const TAIL: f32 = 1.1;

pub struct Film {
    frames: Vec<Table>,
    fight: Show,
    same: std::collections::BTreeMap<String, String>,
    start: f32,
}
impl Film {
    pub fn new() -> Self {
        let mut fight = Show::new(FIGHT, fight());
        // Three abilities in one ladder: a little shorter, so its top stays clear of the hanging number.
        fight.geo.cell = 54.;
        let s = Arc::new(session());
        let mut table = Table::new(s.clone(), &fight);
        let script = Script::session(&table.b);
        let mut frames = vec![table.clone()];
        let per = (1. / DT).round() as usize / RATE;
        let mut i = 0usize;
        while table.fight.is_none_or(|f| table.t < f + ARRIVE) && table.t < script.end + 4. {
            i += 1;
            let hand = script.at(i as f32 * DT);
            table.step(hand);
            // Steps add up, the clock does not drift.
            table.t = i as f32 * DT;
            if i % per == 0 {
                frames.push(table.clone());
            }
        }
        let start = (frames.len() - 1) as f32 / RATE as f32;
        fight.base = start;
        fight.marks = true;
        Self { frames, fight, same: s.same.clone(), start }
    }
    /// Every portrait the film needs: battle number, id, look, facing.
    pub fn cast(&self) -> Vec<(usize, String, String, f32)> {
        let mut all: Vec<_> = self.fight.b.units.iter().map(|u| (FIGHT, u.id.clone(), u.look.clone(), if u.side == "A" { 1. } else { -1. })).collect();
        for u in self.frames.iter().step_by(24).flat_map(|f| &f.units).filter(|u| !u.foe()) {
            if !all.iter().any(|x| x.1 == u.id) {
                all.push((SHOP, u.id.clone(), u.data.look.clone(), 1.));
            }
        }
        all
    }
    pub fn log(&self) {
        let last = self.frames.last().unwrap();
        let steps: Vec<_> = last.log.iter().map(|(i, t)| format!("{i} {} {t:.1}", last.s.steps[*i].kind)).collect();
        bevy::log::info!("LAB steps {} | fight from {:.2} | film {:.2}", steps.join(", "), self.start, self.duration());
    }
    pub fn duration(&self) -> f32 {
        self.start + self.fight.length() + TAIL
    }
    pub fn draw(&self, s: &mut Stage, t: f32) {
        if t >= self.start {
            draw_fight(&self.fight, s, t - self.start);
        } else {
            let i = ((t * RATE as f32).round() as usize).min(self.frames.len() - 1);
            draw_table(&self.frames[i], &self.same, s);
        }
        let veil = 1. - smooth(ramp(t, 0., 0.5));
        let end = smooth(ramp(t, self.duration() - 0.45, 0.4));
        let veil = veil.max(end);
        if veil > 0. {
            for b in s.bodies_mut() {
                b.alpha *= 1. - veil;
            }
            s.paint.rect_filled(Rect::from_min_size(Pos2::ZERO, s.size), 0., Color32::from_black_alpha((255. * veil) as u8));
        }
    }
}
