//! Playback has its own clock. Advancing, seeking and beat stepping use
//! presentation seconds. Only the sampler and audio use game seconds.
use arena_core::timeline::{Beat, BeatKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub strike_hold: f32,
    pub wave_hold: f32,
    pub speed: f32,
    pub punch: f32,
    pub badge_hold: f32,
    pub drop_time: f32,
    pub fade: f32,
    pub number_scale: f32,
    pub number_ink: String,
    pub waiting: String,
    pub graph_pitch: f32,
    pub graph_rise: f32,
    pub graph_radius: f32,
    pub label_size: f32,
}

impl Default for Settings {
    fn default() -> Self {
        #[derive(Deserialize)]
        struct Profile {
            battle: Settings,
        }
        serde_json::from_str::<Profile>(include_str!("review.json"))
            .expect("review settings")
            .battle
    }
}

pub struct Clock {
    // Native transition, duration of the hold immediately before it.
    holds: Vec<(f32, f32)>,
    pub beats: Vec<Beat>,
}

impl Clock {
    pub fn new(beats: &[Beat], tuning: &Settings) -> Self {
        let holds = beats
            .iter()
            .filter_map(|b| match b.kind {
                BeatKind::StrikeRecoil => Some((b.end, tuning.strike_hold)),
                BeatKind::WaveImpact { .. } => Some((b.end, tuning.wave_hold)),
                _ => None,
            })
            .collect();
        let mut clock = Self {
            holds,
            beats: Vec::new(),
        };
        clock.beats = beats
            .iter()
            .cloned()
            .map(|mut b| {
                b.start = clock.presentation(b.start);
                b.focus = clock.presentation(b.focus);
                b.end = clock.presentation(b.end);
                b
            })
            .collect();
        clock
    }

    pub fn presentation(&self, time: f32) -> f32 {
        time + self
            .holds
            .iter()
            .filter(|(at, _)| *at <= time)
            .map(|p| p.1)
            .sum::<f32>()
    }
    pub fn game(&self, time: f32) -> f32 {
        let mut offset = 0.;
        for &(at, duration) in &self.holds {
            if time < at + offset {
                break;
            }
            offset += duration;
            // The next cast and its audio can start at the very same timestamp.
            if time < at + offset {
                return at.next_down();
            }
        }
        (time - offset).max(0.)
    }
}

use super::{
    Session,
    battle::BattleEngine,
    theme::{self, Probe, tokens},
};
use bevy_egui::egui::{self, Align2, Rect, Ui, pos2, vec2};

pub fn tune(ui: &mut Ui, s: &mut Session, probe: &mut Probe, screen: Rect) {
    let rect = Rect::from_center_size(
        screen.center(),
        vec2((screen.width() - 20.).min(380.), 470.),
    );
    theme::panel(
        ui,
        rect,
        tokens::BATTLE_BAR_BG,
        tokens::BATTLE_BAR_BORDER,
        tokens::HUD_RADIUS,
    );
    let inner = rect.shrink(14.);
    theme::paint_text(
        ui,
        probe,
        inner.min,
        Align2::LEFT_TOP,
        "Tune battle",
        theme::font_bold(17.),
        tokens::BATTLE_GOLD,
    );
    let mut settings = s.battle.settings.clone();
    let mut changed = false;
    let mut y = inner.top() + 32.;
    for (label, val, range) in [
        ("Strike hold (s)", &mut settings.strike_hold, 0.0..=1.5),
        ("Wave hold (s)", &mut settings.wave_hold, 0.0..=1.5),
        ("Pace", &mut settings.speed, 0.5..=2.),
        ("Badge pop (s)", &mut settings.punch, 0.02..=0.2),
        ("Badge hold (s)", &mut settings.badge_hold, 0.1..=0.8),
        ("Badge drop (s)", &mut settings.drop_time, 0.08..=0.4),
        ("Badge size", &mut settings.number_scale, 0.8..=1.25),
        ("Volume", &mut s.volume, 0.0..=1.0),
    ] {
        let r = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 40.));
        theme::paint_text(
            ui,
            probe,
            r.left_center(),
            Align2::LEFT_CENTER,
            label,
            theme::font_regular(12.),
            tokens::BATTLE_INK,
        );
        let sr = Rect::from_min_max(pos2(r.right() - 154., y), r.max);
        changed |= ui
            .put(sr, egui::Slider::new(val, range).fixed_decimals(2))
            .changed();
        y += 40.;
    }
    let ctx = ui.ctx().clone();
    let mut button = |index: usize, count: usize, row: f32, id: &str, label: &str| {
        let width = (inner.width() + 6.) / count as f32;
        let r = Rect::from_min_size(
            pos2(inner.left() + index as f32 * width, row),
            vec2(width - 6., 40.),
        );
        theme::hud_button(ui, probe, r, id, label, tokens::BATTLE_INK, true)
    };
    if button(0, 2, y, "mute", if s.muted { "Unmute" } else { "Mute" }) {
        s.muted = !s.muted;
    }
    if button(1, 2, y, "reset-tune", "Reset") {
        settings = Settings::default();
        s.muted = false;
        s.volume = 0.75;
        changed = true;
    }
    if button(0, 2, y + 46., "copy-tune", "Copy JSON") {
        let doc = serde_json::json!({"battle":settings});
        ctx.copy_text(serde_json::to_string_pretty(&doc).unwrap());
    }
    if button(1, 2, y + 46., "close-tune", "Done") {
        s.tune = false;
    }
    if changed {
        let tuned = BattleEngine::with_settings(&s.f, settings);
        // All frames of a reading pause map to one game timestamp. Keep the
        // exact presentation frame when tuning badges, pace or audio.
        if tuned.clock.holds != s.battle.clock.holds {
            let now = s.battle.clock.game(s.battle_time);
            s.battle_time = tuned.clock.presentation(now);
        }
        s.battle = tuned;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{battle::BATTLE_UNITS, model::Fixture};
    #[test]
    fn native_motion_and_cues_survive_holds() {
        let engine = BattleEngine::compile(&Fixture::load());
        let clock = &engine.clock;
        let timeline = &engine.timeline;
        assert_eq!(clock.holds.len(), 6);
        for (native, paced) in timeline.beats.iter().zip(&clock.beats) {
            assert!((clock.game(paced.focus) - native.focus).abs() < 0.00001);
            let extra = match native.kind {
                BeatKind::StrikeRecoil => engine.settings.strike_hold,
                BeatKind::WaveImpact { .. } => engine.settings.wave_hold,
                _ => 0.,
            };
            assert!(
                ((paced.end - paced.start) - (native.end - native.start) - extra).abs() < 0.00001
            );
            if extra > 0. {
                let t = paced.end - extra * 0.5;
                assert_eq!(clock.game(t), native.end.next_down());
                assert!(
                    engine
                        .active_curves(t)
                        .iter()
                        .all(|c| c.tail_u == c.head_u && c.alpha < 0.002)
                );
                for unit in BATTLE_UNITS {
                    let s = engine.sample_unit(unit.slot, t);
                    assert!(
                        s.cast_glow < 0.01
                            && s.lunge_trail < 0.01
                            && s.flash < 0.01
                            && s.pain_flash < 0.01,
                        "{:?} {:?} has lingering motion {s:?}",
                        native.kind,
                        unit.slot
                    );
                }
            }
        }
        let mut last = -f32::EPSILON;
        let mut cues = Vec::new();
        for frame in 0..=(engine.total_duration * 60.).ceil() as usize {
            let now = clock.game(frame as f32 / 60.);
            assert!(now >= last);
            cues.extend(timeline.cues_in(last, now));
            last = now;
        }
        assert_eq!(cues, timeline.cues_in(-f32::EPSILON, timeline.total));
    }
}
