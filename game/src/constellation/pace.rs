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
    use tokens as t;
    let rect = Rect::from_center_size(
        screen.center(),
        screen.size().min(vec2(t::tune_width(), t::tune_height())),
    )
    .shrink(t::page_pad());
    theme::panel(ui, rect, t::inspect_card_bg(), t::rule_line(), t::corner());
    let inner = rect.shrink(t::card_pad());
    theme::paint_text(
        ui,
        probe,
        inner.min,
        Align2::LEFT_TOP,
        "Tune",
        theme::font_bold(t::heading_size()),
        t::paper(),
    );
    let mut changed = false;
    let y = inner.bottom() - t::touch_size() * 2. - t::section_gap();
    let controls = Rect::from_min_max(
        inner.min + vec2(0., t::intro_height()),
        pos2(inner.right(), y - t::section_gap()),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(controls));
    egui::ScrollArea::vertical().show(&mut child, |ui| {
        for (group, key, label, range) in [
            ("editor", "node_size", "Node size", 32.0..=72.),
            ("editor", "small_node_size", "Small node", 15.0..=42.),
            ("editor", "name_size", "Name size", 10.0..=16.),
            ("editor", "arrow_width", "Arrow width", 1.0..=3.),
            ("editor", "ghost_alpha", "Dim level", 0.1..=0.75),
            ("editor", "light_up_time", "Light-up (s)", 0.0..=0.4),
            ("editor", "magnet_distance", "Magnet (cells)", 0.35..=0.85),
            ("editor", "touch_lift", "Touch lift", 0.0..=75.),
            ("editor", "slot_faintness", "Slot opacity", 0.2..=1.),
            ("battle", "speed", "Battle speed", 0.5..=2.),
            ("battle", "strike_hold", "Strike hold (s)", 0.0..=1.5),
            ("battle", "wave_hold", "Wave hold (s)", 0.0..=1.5),
            ("battle", "punch", "Badge pop (s)", 0.02..=0.2),
            ("battle", "badge_hold", "Badge hold (s)", 0.1..=0.8),
            ("battle", "drop_time", "Badge drop (s)", 0.08..=0.4),
            ("battle", "number_scale", "Badge size", 0.8..=1.25),
            ("audio", "volume", "Volume", 0.0..=1.),
        ] {
            let val = &mut s.tuning[group][key];
            let mut value = val.as_f64().unwrap();
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), t::touch_size()),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_height(t::touch_size());
                    ui.spacing_mut().interact_size.y = t::touch_size();
                    ui.spacing_mut().slider_width =
                        controls.width() - t::unit_width() - t::toolbar_width();
                    ui.add_sized(
                        vec2(t::unit_width() - t::intro_height(), t::touch_size()),
                        egui::Label::new(
                            egui::RichText::new(label)
                                .font(theme::font_regular(t::hint_size()))
                                .color(t::paper()),
                        ),
                    );
                    if ui
                        .add(egui::Slider::new(&mut value, range).max_decimals(3))
                        .changed()
                    {
                        *val = serde_json::json!(value);
                        changed = true;
                    }
                },
            );
        }
    });
    let ctx = ui.ctx().clone();
    let mut button = |index: usize, count: usize, row: f32, id: &str, label: &str| {
        let width = (inner.width() + t::section_gap()) / count as f32;
        let r = Rect::from_min_size(
            pos2(inner.left() + index as f32 * width, row),
            vec2(width - t::section_gap(), t::touch_size()),
        );
        theme::hud_button(ui, probe, r, id, label, tokens::battle_ink(), true)
    };
    if button(0, 2, y, "mute", if s.muted { "Unmute" } else { "Mute" }) {
        s.muted = !s.muted;
    }
    if button(1, 2, y, "reset-tune", "Reset") {
        s.tuning = t::defaults();
        s.muted = false;

        changed = true;
    }
    if button(
        0,
        2,
        y + t::touch_size() + t::section_gap(),
        "copy-tune",
        "Copy JSON",
    ) {
        let doc = &s.tuning;
        ctx.copy_text(serde_json::to_string_pretty(doc).unwrap());
    }
    if button(
        1,
        2,
        y + t::touch_size() + t::section_gap(),
        "close-tune",
        "Done",
    ) {
        s.tune = false;
    }
    if changed {
        t::install(&s.tuning);
        s.volume = s.tuning["audio"]["volume"].as_f64().unwrap() as f32;
        let tuned = BattleEngine::with_settings(
            &s.f,
            serde_json::from_value(s.tuning["battle"].clone()).unwrap(),
        );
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
