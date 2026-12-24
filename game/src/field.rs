//! The invisible contact circle is the unit of distance for art, hits and hover.
mod battle_fx;
use crate::{
    audio::AudioEngine,
    playback::{
        ADVANCE_EASES, Duel, Ease, HOME, LUNGE_EASES, RECOIL_EASES, StrikePreset, StrikeTuning,
    },
    unit_visual::{
        self, BADGE_OFFSET, BADGE_RADIUS, HP_FULL_COLOR, HP_RING_COLOR, UnitPose, mix_color,
        with_alpha,
    },
};
use arena::{
    director::BattleConfig,
    tier_one::Slot,
    timeline::{BeatKind, UnitSample},
};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{self, Align2, Color32, FontId, RichText, Stroke, pos2},
};

pub use crate::duel::CAPACITY;
use crate::sandbox::{Controls, Sandbox};
pub const TUNE_PANEL: f32 = 286.;
pub const TUNE_WIDE: f32 = 760.;
pub const TUNE_BOTTOM: f32 = 0.44;

const INK: Color32 = Color32::from_rgb(19, 23, 29);
const GOLD: Color32 = Color32::from_rgb(255, 209, 127);
const MINT: Color32 = Color32::from_rgb(112, 226, 207);
const QUIET: Color32 = Color32::from_rgb(170, 186, 202);
const CORAL: Color32 = Color32::from_rgb(255, 118, 96);

#[derive(Resource)]
pub struct Lineup(pub [usize; 2]);

impl Default for Lineup {
    fn default() -> Self {
        Self([1, 1])
    }
}

#[derive(Component, Clone, Copy)]
pub struct Body {
    pub side: usize,
    pub rank: usize,
}

pub const MAX_RENDER_SLOTS: usize = CAPACITY + 12;

const PITCH: f32 = 3.55;
const MARGIN: f32 = 1.7;

pub struct Field {
    center: Vec2,
    fronts: [Vec2; 2],
    radius: f32,
    pub(crate) counts: [usize; 2],
    stacked: bool,
}

impl Field {
    pub fn radius(&self) -> f32 {
        self.radius
    }

    pub fn center(&self) -> Vec2 {
        self.center
    }

    pub fn is_stacked(&self) -> bool {
        self.stacked
    }

    /// Uniformly zoom the battlefield around `self.center` (keeps GPU unit shaders,
    /// egui stat badges, hover hitboxes, and VFX curves pixel-locked together).
    pub fn with_zoom(mut self, zoom: f32) -> Self {
        let z = zoom.clamp(0.5, 2.5);
        if (z - 1.0).abs() > 1e-4 {
            self.radius *= z;
            for f in &mut self.fronts {
                *f = self.center + (*f - self.center) * z;
            }
        }
        self
    }

    pub fn stage_size(window: Vec2, tuning_open: bool) -> Vec2 {
        if !tuning_open {
            window
        } else if window.x >= TUNE_WIDE {
            Vec2::new((window.x - TUNE_PANEL).max(200.), window.y)
        } else {
            Vec2::new(
                window.x,
                (window.y * (1. - TUNE_BOTTOM))
                    .max(252.)
                    .min((window.y - 96.).max(160.)),
            )
        }
    }

    pub fn new(size: Vec2, lineup: &Lineup) -> Self {
        let [left, right] = [lineup.0[0].max(1), lineup.0[1].max(1)];
        let width = size.x * 0.96;
        let controls = Controls::new(size);
        let space = controls.clearance(size.y * 0.5);
        let row_limit = ((space - 4.) / (MARGIN * 1.08)).max(1.);
        let stacked_limit = ((space - 20.) / 9.2).max(1.);
        let longest = left.max(right) as f32;
        let rows_radius = (width / (2. * MARGIN + PITCH * (longest - 1.))).min(stacked_limit);
        let span = 2. * (HOME + MARGIN + PITCH * (longest - 1.));
        let radius = (width / span).min(row_limit).min(size.y * 0.165);
        if radius < 18. && rows_radius > radius * 1.2 {
            let fronts = [left, right].map(|count| (count - 1) as f32 * PITCH * 0.5 * rows_radius);
            let center = size * 0.5;
            let rise = 6. * rows_radius;
            return Self {
                center,
                fronts: [
                    center + Vec2::new(fronts[0], -rise),
                    center + Vec2::new(-fronts[1], rise),
                ],
                radius: rows_radius,
                counts: [left, right],
                stacked: true,
            };
        }
        Self::row(size * 0.5, radius, [left, right])
    }

    pub fn lab(size: Vec2) -> Self {
        Self::row(
            size * Vec2::new(0.5, 0.445),
            (size.x / 7.4).min(size.y * 0.165),
            [1, 1],
        )
    }

    fn row(center: Vec2, radius: f32, counts: [usize; 2]) -> Self {
        let offset = Vec2::X * (HOME * radius);
        Self {
            center,
            fronts: [center - offset, center + offset],
            radius,
            counts,
            stacked: false,
        }
    }

    fn side_direction(side: usize) -> f32 {
        if side == 0 { -1. } else { 1. }
    }

    fn contact_side(&self, side: usize) -> f32 {
        let dir = Self::side_direction(side);
        if self.stacked { -dir } else { dir }
    }

    pub(crate) fn rank_pos(&self, side: usize, rank: f32) -> Vec2 {
        self.fronts[side] + Vec2::X * (Self::side_direction(side) * self.radius * PITCH * rank)
    }

    #[cfg(test)]
    fn home(&self, body: Body) -> Vec2 {
        self.rank_pos(body.side, body.rank as f32)
    }

    fn front_position(&self, side: usize, raw_distance: f32) -> Vec2 {
        let home = self.fronts[side];
        let contact = self.center + Vec2::X * (self.contact_side(side) * self.radius);
        let distance = if !self.stacked && raw_distance > HOME {
            let max_pull = if self.counts[side] > 1 {
                (PITCH - 2. * (BADGE_OFFSET + BADGE_RADIUS) - 0.1).clamp(0.15, 0.78)
            } else {
                0.78
            };
            raw_distance.min(HOME + max_pull)
        } else {
            raw_distance
        };
        let progress = (HOME - distance) / (HOME - 1.);
        if self.stacked {
            if progress >= 0.0 {
                let across = progress.powi(3);
                home + (contact - home) * Vec2::new(across, progress)
            } else {
                let pull_y = progress * (contact.y - home.y) * 0.22;
                home + Vec2::new(0., pull_y)
            }
        } else {
            home + (contact - home) * Vec2::new(progress, progress)
        }
    }

    /// Logical screen-space center of any unit slot (without hitstop jitter),
    /// kept valid even after death so fading text columns stay anchored cleanly.
    pub fn slot_anchor(&self, Slot(side, slot_idx): Slot, duel: &Duel, tuning: &StrikeTuning) -> Vec2 {
        let sample = duel.unit_sample(side, slot_idx, self.counts, tuning);
        if let Some(d) = sample.front_distance {
            self.front_position(side, d)
        } else {
            self.rank_pos(side, sample.rank)
        }
    }

    /// Full visual pose + animation sample for any battle unit slot (front OR reserve).
    pub fn slot_pose(
        &self,
        Slot(side, slot_idx): Slot,
        duel: &Duel,
        tuning: &StrikeTuning,
        lab: bool,
    ) -> Option<(UnitPose, UnitSample)> {
        if lab {
            if slot_idx >= self.counts[side] {
                return None;
            }
            let sample = duel.unit_sample(side, slot_idx, self.counts, tuning);
            return Some((
                UnitPose::still(self.rank_pos(side, slot_idx as f32), self.radius),
                sample,
            ));
        }
        let sample = duel.unit_sample(side, slot_idx, self.counts, tuning);
        if !sample.visible {
            return None;
        }
        let mut center = self.slot_anchor(Slot(side, slot_idx), duel, tuning);
        let w = tuning.weight.clamp(0.3, 2.2);
        center.y += sample.jitter_y * self.radius;
        center.y -= sample.hop * self.radius * (0.10 + 0.04 * w.min(1.8));
        let pose = UnitPose {
            center,
            radius: self.radius * sample.scale,
            stretch: Vec2::new(sample.stretch[0], sample.stretch[1]),
            rotation: sample.rotation,
        };
        Some((pose, sample))
    }

    /// Visual lab pose for the two side-by-side preview units.
    pub fn lab_pose(&self, body: Body) -> Option<UnitPose> {
        if body.rank >= self.counts[body.side] {
            return None;
        }
        Some(UnitPose::still(
            self.rank_pos(body.side, body.rank as f32),
            self.radius,
        ))
    }

    fn hit_slot(&self, slot: Slot, duel: &Duel, tuning: &StrikeTuning, point: Vec2) -> bool {
        self.slot_pose(slot, duel, tuning, false)
            .is_some_and(|(pose, _)| pose.center.distance(point) <= self.radius)
    }

    #[cfg(test)]
    fn font_size(&self) -> f32 {
        unit_visual::badge_font(self.radius)
    }
}

fn ease_row(ui: &mut egui::Ui, label: &str, current: &mut Ease, options: &[Ease]) {
    ui.label(RichText::new(label).size(12.5).color(QUIET));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4., 4.);
        for &ease in options {
            if ui
                .selectable_label(*current == ease, RichText::new(ease.label()).size(12.5))
                .clicked()
            {
                *current = ease;
            }
        }
    });
}

fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [92., 22.],
            egui::Label::new(RichText::new(label).size(12.5).color(QUIET)),
        );
        ui.add(
            egui::Slider::new(value, range)
                .step_by(0.01)
                .fixed_decimals(2)
                .suffix(suffix),
        );
    });
}

fn beat_color(kind: BeatKind) -> Color32 {
    match kind {
        BeatKind::StrikeWindup | BeatKind::StrikeContact | BeatKind::StrikeRecoil => GOLD,
        BeatKind::WaveCast { .. } | BeatKind::WaveFlight { .. } | BeatKind::WaveImpact { .. } => {
            Color32::from_rgb(96, 186, 255)
        }
        BeatKind::StatusTick => Color32::from_rgb(139, 195, 74),
        BeatKind::Fatigue { .. } => Color32::from_rgb(229, 57, 53),
        BeatKind::DeathDissolve => CORAL,
        BeatKind::StepUp => MINT,
        BeatKind::Interval => Color32::from_gray(96),
    }
}

fn tuning_contents(
    ui: &mut egui::Ui,
    tuning: &mut StrikeTuning,
    duel: &mut Duel,
    counts: [usize; 2],
    audio: &mut AudioEngine,
) {
    ui.visuals_mut().override_text_color = Some(Color32::from_rgb(230, 235, 243));
    ui.spacing_mut().item_spacing = egui::vec2(6., 5.);
    ui.horizontal(|ui| {
        if ui
            .selectable_label(
                !duel.director_tab,
                RichText::new("Strike").size(14.).strong().color(GOLD),
            )
            .clicked()
        {
            duel.director_tab = false;
        }
        if ui
            .selectable_label(
                duel.director_tab,
                RichText::new("Director").size(14.).strong().color(MINT),
            )
            .clicked()
        {
            duel.director_tab = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("×").clicked() {
                tuning.open = false;
            }
            let phase = duel
                .current_beat(tuning)
                .map_or_else(|| duel.phase(tuning).label().to_string(), |b| b.label);
            ui.label(RichText::new(phase).size(11.).color(MINT));
        });
    });
    ui.separator();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if duel.director_tab {
                director_contents(ui, tuning, duel, counts, audio);
                return;
            }
            // Strike feel presets
            let active = tuning.active_preset();
            ui.horizontal_wrapped(|ui| {
                for preset in StrikePreset::ALL {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(preset.label()).size(13.))
                                .selected(active == Some(preset)),
                        )
                        .clicked()
                    {
                        tuning.apply_preset(preset);
                    }
                }
                if ui.button(RichText::new("Reset").size(13.)).clicked() {
                    tuning.apply_strike(StrikeTuning::default());
                }
            });

            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(
                        RichText::new("Replay now").size(13.5).color(MINT),
                    ))
                    .clicked()
                {
                    audio.unlock();
                    audio.stop_for_replay();
                    if let Some(cue) = duel.replay_with_tuning(counts, tuning) {
                        audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
                    }
                }
                ui.checkbox(&mut tuning.loop_replay, RichText::new("Loop").size(13.));
            });

            ui.separator();
            slider_row(ui, "Weight", &mut tuning.weight, 0.30..=2.20, "×");
            slider_row(
                ui,
                "Anticipation",
                &mut tuning.anticipation,
                0.0..=0.60,
                "s",
            );
            slider_row(ui, "Lunge", &mut tuning.lunge, 0.05..=0.50, "s");
            slider_row(ui, "Hitstop", &mut tuning.hitstop, 0.00..=0.30, "s");
            slider_row(ui, "Recoil", &mut tuning.recoil, 0.10..=0.80, "s");
            slider_row(ui, "Death", &mut tuning.death, 0.12..=0.90, "s");
            slider_row(ui, "Step up", &mut tuning.advance, 0.10..=0.80, "s");

            ui.separator();
            ease_row(ui, "Lunge ease", &mut tuning.lunge_ease, &LUNGE_EASES);
            ease_row(ui, "Recoil ease", &mut tuning.recoil_ease, &RECOIL_EASES);
            ease_row(ui, "Step-up ease", &mut tuning.advance_ease, &ADVANCE_EASES);

            ui.separator();
            ui.horizontal(|ui| {
                let label = if tuning.muted { "Muted" } else { "Sound on" };
                if ui
                    .add(egui::Button::new(RichText::new(label).size(13.)).selected(!tuning.muted))
                    .clicked()
                {
                    audio.unlock();
                    tuning.muted = !tuning.muted;
                    if tuning.muted {
                        audio.stop_all();
                    } else {
                        audio.play(crate::audio::Cue::Click, tuning.weight, false, tuning.volume);
                    }
                    audio.sync_music(
                        tuning.muted,
                        tuning.music_muted,
                        tuning.volume,
                        tuning.music_volume,
                        false,
                    );
                }
                ui.add_enabled(
                    !tuning.muted,
                    egui::Slider::new(&mut tuning.volume, 0.0..=1.0)
                        .step_by(0.05)
                        .fixed_decimals(2),
                );
            });
            ui.horizontal(|ui| {
                let label = if tuning.music_muted || tuning.muted {
                    "Music off"
                } else {
                    "Music on"
                };
                if ui
                    .add_enabled(
                        !tuning.muted,
                        egui::Button::new(RichText::new(label).size(13.))
                            .selected(!tuning.music_muted && !tuning.muted),
                    )
                    .clicked()
                {
                    audio.unlock();
                    tuning.music_muted = !tuning.music_muted;
                    audio.play(crate::audio::Cue::Click, tuning.weight, tuning.muted, tuning.volume);
                    audio.sync_music(
                        tuning.muted,
                        tuning.music_muted,
                        tuning.volume,
                        tuning.music_volume,
                        false,
                    );
                }
                ui.add_enabled(
                    !tuning.muted && !tuning.music_muted,
                    egui::Slider::new(&mut tuning.music_volume, 0.0..=1.0)
                        .step_by(0.05)
                        .fixed_decimals(2),
                );
            });
        });
}

fn director_contents(
    ui: &mut egui::Ui,
    tuning: &StrikeTuning,
    duel: &mut Duel,
    counts: [usize; 2],
    audio: &mut AudioEngine,
) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(egui::Button::new(RichText::new("Replay").size(12.5).color(MINT)))
            .clicked()
        {
            audio.unlock();
            audio.stop_for_replay();
            if let Some(cue) = duel.replay_with_tuning(counts, tuning) {
                audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
            }
        }
        if ui
            .add(
                egui::Button::new(RichText::new("Beat HUD (I)").size(12.5))
                    .selected(duel.inspect_overlay),
            )
            .clicked()
        {
            duel.inspect_overlay = !duel.inspect_overlay;
        }
        if ui.button(RichText::new("Copy JSON").size(12.5)).clicked() {
            ui.ctx().copy_text(duel.config.to_pretty_json());
        }
        if ui.button(RichText::new("Reset").size(12.5)).clicked() {
            duel.config = BattleConfig::default();
        }
    });
    ui.label(
        RichText::new("Keys: ,/. frame step · [/] beat jump · P pause · I HUD")
            .size(11.)
            .color(QUIET),
    );
    #[cfg(not(target_arch = "wasm32"))]
    ui.label(
        RichText::new("Hot-reload: game/assets/animations/battle.json")
            .size(10.5)
            .color(Color32::from_rgb(122, 162, 152)),
    );

    ui.separator();
    ui.strong(RichText::new("Wave pacing").size(13.).color(GOLD));
    slider_row(ui, "Cast lead", &mut duel.config.wave.cast_lead, 0.05..=0.80, "s");
    slider_row(ui, "Flight", &mut duel.config.wave.travel, 0.08..=0.80, "s");
    slider_row(ui, "Impact hold", &mut duel.config.wave.impact_hold, 0.08..=0.90, "s");
    slider_row(
        ui,
        "Pre-wave back",
        &mut duel.config.wave.recoil_before_waves,
        0.05..=0.40,
        "s",
    );
    slider_row(ui, "Death gap", &mut duel.config.wave.after_death_gap, 0.0..=0.40, "s");
    slider_row(ui, "Close gaps", &mut duel.config.wave.compaction, 0.08..=0.50, "s");

    ui.separator();
    ui.strong(RichText::new("Curves (GPU)").size(13.).color(GOLD));
    slider_row(
        ui,
        "Missile arch",
        &mut duel.config.curves.missile_arch,
        0.20..=2.50,
        "",
    );
    slider_row(
        ui,
        "Missile width",
        &mut duel.config.curves.missile_thickness,
        0.60..=3.20,
        "",
    );
    slider_row(
        ui,
        "Missile wipe",
        &mut duel.config.curves.missile_tail_wipe,
        0.10..=0.90,
        "s",
    );
    slider_row(
        ui,
        "Status arch",
        &mut duel.config.curves.status_arch,
        0.40..=3.00,
        "",
    );
    slider_row(
        ui,
        "Status width",
        &mut duel.config.curves.status_thickness,
        0.60..=3.60,
        "",
    );
    slider_row(
        ui,
        "Status wipe",
        &mut duel.config.curves.status_tail_wipe,
        0.10..=0.90,
        "s",
    );

    ui.separator();
    ui.strong(RichText::new("Units & text").size(13.).color(GOLD));
    slider_row(
        ui,
        "Pain bounce",
        &mut duel.config.units.pain_scale,
        0.0..=0.35,
        "×",
    );
    slider_row(
        ui,
        "Status rings",
        &mut duel.config.units.status_ring_alpha,
        0.0..=1.0,
        "",
    );
    slider_row(
        ui,
        "Text life",
        &mut duel.config.text.lifetime,
        1.0..=5.0,
        "s",
    );
    slider_row(
        ui,
        "Text size",
        &mut duel.config.text.font_scale,
        0.24..=0.48,
        "",
    );
    duel.config.clamp();
    duel.sync_timeline(tuning);
}

fn draw_inspect_hud(
    ctx: &egui::Context,
    duel: &mut Duel,
    tuning: &StrikeTuning,
    counts: [usize; 2],
    header: f32,
    stage: Vec2,
    audio: &mut AudioEngine,
) {
    let beats = duel.beats(tuning);
    let (now, total) = duel.position(tuning);
    let current = duel.current_beat(tuning).map(|b| b.index);
    let curves_n = duel.active_curves(tuning).len();
    let texts_n = duel.active_texts(tuning).len();

    egui::Area::new("director_hud".into())
        .fixed_pos(pos2(10., header + 8.))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(14, 18, 24, 224))
                .stroke(Stroke::new(1.0, Color32::from_rgb(56, 70, 88)))
                .corner_radius(6.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_max_width((stage.x * 0.38).clamp(200., 280.));
                    ui.horizontal(|ui| {
                        ui.strong(RichText::new("Beat sheet").size(13.).color(MINT));
                        ui.label(
                            RichText::new(format!(
                                "{now:.2}/{total:.2}s · {curves_n} fx · {texts_n} txt"
                            ))
                            .size(11.)
                            .color(QUIET),
                        );
                    });
                    ui.horizontal(|ui| {
                        if ui.small_button("⟨ Beat").clicked() {
                            audio.stop_all();
                            audio.play(crate::audio::Cue::MoveLeft, tuning.weight, tuning.muted, tuning.volume);
                            duel.step_beat(false, tuning, counts);
                        }
                        if ui.small_button("-1f").clicked() {
                            audio.stop_all();
                            audio.play(crate::audio::Cue::Click, tuning.weight, tuning.muted, tuning.volume);
                            duel.step_frame(-1, tuning, counts);
                        }
                        if ui.small_button("+1f").clicked() {
                            audio.stop_all();
                            audio.play(crate::audio::Cue::Click, tuning.weight, tuning.muted, tuning.volume);
                            duel.step_frame(1, tuning, counts);
                        }
                        if ui.small_button("Beat ⟩").clicked() {
                            audio.stop_all();
                            audio.play(crate::audio::Cue::MoveRight, tuning.weight, tuning.muted, tuning.volume);
                            duel.step_beat(true, tuning, counts);
                        }
                    });
                    ui.separator();
                    let max_h = (Controls::new(stage).seek_top - header - 96.).clamp(90., 148.);
                    egui::ScrollArea::vertical()
                        .max_height(max_h)
                        .min_scrolled_height(max_h.min(132.))
                        .show(ui, |ui| {
                            if beats.is_empty() {
                                ui.label(
                                    RichText::new("Press Start or seek to inspect beats")
                                        .size(11.5)
                                        .color(QUIET),
                                );
                            }
                            for beat in &beats {
                                let selected = current == Some(beat.index);
                                let col = beat_color(beat.kind);
                                let text = format!(
                                    "{:.2}–{:.2}s  {}",
                                    beat.start, beat.end, beat.label
                                );
                                let resp = ui.selectable_label(
                                    selected,
                                    RichText::new(text).size(11.5).color(col),
                                );
                                if selected {
                                    resp.scroll_to_me(Some(egui::Align::Center));
                                }
                                if resp.clicked() {
                                    audio.stop_all();
                                    duel.seek_time(beat.focus, tuning, counts);
                                }
                            }
                        });
                });
        });
}

#[allow(clippy::too_many_arguments)]
pub fn overlay(
    mut contexts: EguiContexts,
    mut lab: ResMut<crate::Lab>,
    mut sandbox: ResMut<Sandbox>,
    mut session: ResMut<crate::run_ui::Session>,
    mut chains: ResMut<crate::chains_ui::ChainsSession>,
    mut lineup: ResMut<Lineup>,
    mut duel: ResMut<Duel>,
    mut tuning: ResMut<StrikeTuning>,
    mut audio: ResMut<AudioEngine>,
) -> bevy::prelude::Result {
    if lab.open {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    crate::run_ui::sync_shop_fonts(ctx);
    let screen = ctx.content_rect();
    let window_size = Vec2::new(screen.width(), screen.height());

    if ctx.input(|i| i.pointer.any_pressed() || !i.keys_down.is_empty()) {
        audio.unlock();
    }

    if chains.active() {
        if chains.ui(ctx, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio) {
            return Ok(());
        }
    } else if session.active() {
        if session.ui(ctx, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio) {
            return Ok(());
        }
    } else {
        sandbox.controls(
            ctx,
            &mut duel,
            &mut tuning,
            &mut lineup.0,
            &mut audio,
            &mut lab,
        );
        if std::mem::take(&mut sandbox.enter_run) {
            sandbox.edit = false;
            tuning.open = false;
            audio.stop_all();
            audio.play(crate::audio::Cue::StartRun, tuning.weight, tuning.muted, tuning.volume);
            session.enter(&mut duel, &mut lineup, &mut tuning);
            return Ok(());
        }
    }
    if lab.open {
        return Ok(());
    }
    let counts = lineup.0;
    let panel_open = tuning.open || sandbox.edit;
    if panel_open {
        let contents = |ui: &mut egui::Ui| {
            if sandbox.edit {
                sandbox.editor(ui, &mut duel, &mut tuning, &mut lineup.0, &mut audio);
            } else {
                tuning_contents(ui, &mut tuning, &mut duel, counts, &mut audio);
            }
        };
        let frame = egui::Frame::new().fill(INK).inner_margin(10);
        if window_size.x >= TUNE_WIDE {
            egui::SidePanel::right("tune_panel")
                .exact_width(TUNE_PANEL)
                .resizable(false)
                .frame(frame)
                .show(ctx, contents);
        } else {
            egui::TopBottomPanel::bottom("tune_panel_small")
                .exact_height(window_size.y - Field::stage_size(window_size, true).y)
                .resizable(false)
                .frame(frame)
                .show(ctx, contents);
        }
    }

    let stage = Field::stage_size(window_size, tuning.open || sandbox.edit);
    let display = Lineup(duel.display_counts(lineup.0, &tuning));
    let field = Field::new(stage, &display).with_zoom(duel.camera_zoom(&tuning));
    let painter = ctx.layer_painter(egui::LayerId::background());
    let pointer = ctx.input(|i| i.pointer.hover_pos().map(|p| Vec2::new(p.x, p.y)));
    let controls = Controls::new(stage);
    let header = controls.header_bottom();
    let mut hovered_card: Option<(
        Slot,
        arena::fusion::FusedUnit,
        crate::run_ui::BattleCardInfo,
        egui::Pos2,
        f32,
    )> = None;
    let mut status_occupied: Vec<egui::Rect> = Vec::new();
    // Clear gallery tiles on battle frames so hover token side cards can render fresh live portraits.
    if duel.is_chains_battle() {
        lab.gallery_state.visible_tiles.clear();
    }

    // Velocity streaks behind front strikers during brisk heavy lunge acceleration.
    for (side, &count) in counts.iter().enumerate() {
        let front_idx = duel.front(side);
        if front_idx >= duel.slot_count(side, count, &tuning) {
            continue;
        }
        let Some((pose, sample)) = field.slot_pose(Slot(side, front_idx), &duel, &tuning, false)
        else {
            continue;
        };
        if sample.lunge_trail > 0.01 {
            let trail_dir = field.contact_side(side);
            let streak_len = (field.radius * 1.15).max(30.0) * sample.lunge_trail;
            let tint = if side == 0 {
                Color32::from_rgb(112, 226, 255)
            } else {
                Color32::from_rgb(255, 134, 96)
            };
            for (dy_r, len_k, a_k) in [(-0.42, 0.72, 0.34), (0.0, 1.0, 0.52), (0.42, 0.72, 0.34)] {
                let y = pose.center.y + dy_r * field.radius;
                let x0 = pose.center.x + trail_dir * field.radius * 0.45;
                let x1 = x0 + trail_dir * streak_len * len_k;
                painter.line_segment(
                    [pos2(x0, y), pos2(x1, y)],
                    Stroke::new(
                        (1.6 + 0.6 * tuning.weight.clamp(0.3, 2.2)) * len_k,
                        with_alpha(tint, sample.lunge_trail * a_k),
                    ),
                );
            }
        }
    }

    // Heavy strike centered impact accent (2024 mode uses clean GPU damage slash + pain halo instead).
    let fx = duel.impact_fx(&tuning);
    if fx.active && tuning.anticipation > 0. {
        let c = pos2(field.center.x, field.center.y);
        let space = controls.clearance(field.center.y).max(1.);
        let painter = painter.with_clip_rect(egui::Rect::from_center_size(
            c,
            egui::vec2(stage.x, 2. * space),
        ));
        let accent_r = field.radius.max(42.0).min(space / 2.1);
        if fx.flash_progress < 1.0 {
            let u = fx.flash_progress;
            let eased = Ease::ExpoOut.sample(u);
            let inner_r = accent_r * (0.20 + (1.15 + 0.42 * fx.weight) * eased);
            let inner_alpha = (1.0 - u).powf(1.35) * 0.86;
            let inner_w = (2.6 + 1.3 * fx.weight) * (1.0 - 0.65 * u);
            painter.circle_stroke(
                c,
                inner_r,
                Stroke::new(
                    inner_w,
                    with_alpha(Color32::from_rgb(255, 245, 220), inner_alpha),
                ),
            );
            let outer_r = accent_r * (0.34 + (1.60 + 0.52 * fx.weight) * Ease::CubicOut.sample(u));
            let outer_alpha = (1.0 - u).powf(1.8) * 0.44;
            painter.circle_stroke(
                c,
                outer_r,
                Stroke::new(
                    (1.4 + 0.7 * fx.weight) * (1.0 - 0.6 * u),
                    with_alpha(Color32::from_rgb(255, 212, 160), outer_alpha),
                ),
            );
            let spark_alpha = (1.0 - (u * 1.15).min(1.0)).powf(1.3) * 0.90;
            if spark_alpha > 0.01 {
                for i in 0..8 {
                    let angle = (i as f32) * std::f32::consts::FRAC_PI_4 + 0.22;
                    let dir = Vec2::new(angle.cos(), angle.sin());
                    let r0 = accent_r * (0.28 + (0.82 + 0.34 * fx.weight) * eased);
                    let len = accent_r * (0.26 + 0.14 * fx.weight) * (1.0 - 0.72 * u);
                    let p0 = pos2(c.x + dir.x * r0, c.y + dir.y * r0);
                    let p1 = pos2(c.x + dir.x * (r0 + len), c.y + dir.y * (r0 + len));
                    painter.line_segment(
                        [p0, p1],
                        Stroke::new(
                            1.8 + 0.6 * fx.weight,
                            with_alpha(Color32::from_rgb(255, 236, 198), spark_alpha),
                        ),
                    );
                }
            }
        }
        if fx.in_hitstop {
            let half_v = accent_r * (0.88 + 0.32 * fx.weight);
            let half_h = accent_r * (0.32 + 0.12 * fx.weight);
            painter.line_segment(
                [pos2(c.x, c.y - half_v), pos2(c.x, c.y + half_v)],
                Stroke::new(
                    2.8 + 1.1 * fx.weight,
                    Color32::from_rgba_unmultiplied(255, 252, 238, 245),
                ),
            );
            painter.line_segment(
                [pos2(c.x - half_h, c.y), pos2(c.x + half_h, c.y)],
                Stroke::new(
                    2.0 + 0.7 * fx.weight,
                    Color32::from_rgba_unmultiplied(255, 242, 210, 215),
                ),
            );
            painter.circle_filled(
                c,
                (5.5 + 3.5 * fx.weight).min(accent_r * 0.26),
                Color32::from_rgba_unmultiplied(255, 254, 246, 245),
            );
        }
    }

    // Per-unit stat badges + hover inspection (applies uniformly to fronts, reserves, and summons!).
    for side in 0..2 {
        let total_slots = duel.slot_count(side, lineup.0[side], &tuning);
        for slot_idx in 0..total_slots {
            let slot = Slot(side, slot_idx);
            let Some((pose, sample)) = field.slot_pose(slot, &duel, &tuning, false) else {
                continue;
            };
            let stats = sample.state.stats();
            let max_hp = sample.state.max_hp();
            let damaged = stats.health < max_hp;
            let is_summon = slot_idx >= lineup.0[side];
            let active_hero = duel.unit_hero_at(slot, &tuning);

            let mut status_rect: Option<egui::Rect> = None;
            if sample.stat_alpha > 0.01 {
                let badge_alpha = sample.stat_alpha * sample.alpha.clamp(0.55, 1.0);
                let base = if damaged {
                    HP_RING_COLOR
                } else {
                    HP_FULL_COLOR
                };
                let punched =
                    mix_color(base, Color32::from_rgb(255, 235, 224), sample.hp_punch * 0.65);
                let final_col = if sample.survive_pulse > 0.01 {
                    mix_color(
                        punched,
                        Color32::from_rgb(255, 220, 110),
                        sample.survive_pulse * 0.55,
                    )
                } else {
                    punched
                };
                let hp_scale = 1.0 + 0.36 * sample.hp_punch + 0.16 * sample.survive_pulse;
                let pwr_scale = 1.0 + 0.30 * sample.pwr_punch;
                unit_visual::paint_stats(
                    &painter,
                    pose,
                    stats.power as i32,
                    stats.health as i32,
                    damaged,
                    badge_alpha,
                    pwr_scale,
                    hp_scale,
                    Some(final_col),
                );

                // 2025-style 2-letter status bar directly below the unit's stat badges.
                let active_st = crate::tag::active_statuses(sample.state.status);
                if !active_st.is_empty() {
                    let tags: Vec<crate::tag::TagSpec> = active_st
                        .into_iter()
                        .map(|st| {
                            crate::tag::TagSpec::new(
                                st.code,
                                st.count.to_string(),
                                st.fill_color(),
                            )
                        })
                        .collect();
                    let tag_font = (pose.radius * 0.25).clamp(8.5, 12.5);
                    let max_w = (pose.radius * 3.30).max(74.0);
                    let orb_bottom =
                        pose.center.y + pose.radius * (BADGE_OFFSET * pose.stretch.y + BADGE_RADIUS);
                    let top_y = orb_bottom + (pose.radius * 0.12).max(4.0);
                    status_rect = crate::tag::paint_tag_rows_centered(
                        &painter,
                        pose.center.x,
                        top_y,
                        max_w,
                        &tags,
                        tag_font,
                        badge_alpha,
                        (4.0, (stage.x - 4.0).max(4.0)),
                    );
                    if let Some(r) = status_rect {
                        status_occupied.push(r);
                    }
                }
            }

            let over_unit = pointer.is_some_and(|point| {
                field.hit_slot(slot, &duel, &tuning, point)
                    || status_rect.is_some_and(|r| r.expand(2.0).contains(pos2(point.x, point.y)))
            });
            if over_unit {
                let team = if session.active() || chains.active() {
                    if side == 0 { "You" } else { "Enemy" }
                } else if field.is_stacked() {
                    ["Top", "Bottom"][side]
                } else {
                    ["Left", "Right"][side]
                };
                let place = if sample.rank < 0.5 {
                    "Front".into()
                } else {
                    format!("#{}", sample.rank.round() as usize + 1)
                };
                let slot_code = format!("{}{}", ["L", "R"][side], slot_idx + 1);
                let card_unit = if let Some(hero) = active_hero {
                    hero
                } else {
                    let name = if is_summon {
                        duel.summon_name(slot).unwrap_or("Summon")
                    } else {
                        "Plain"
                    };
                    arena::fusion::FusedUnit::custom(
                        name,
                        stats,
                        vec![],
                        vec![],
                        vec![],
                    )
                };
                let info = crate::run_ui::BattleCardInfo {
                    slot_label: format!("{team} · {place} · {slot_code}"),
                    power: stats.power,
                    health: stats.health,
                    max_hp,
                    status: sample.state.status,
                    show_level: session.active(),
                    reactions: duel
                        .paused
                        .then(|| duel.reaction_detail(slot, &tuning))
                        .flatten(),
                };
                hovered_card = Some((
                    slot,
                    card_unit,
                    info,
                    pos2(pose.center.x, pose.center.y),
                    pose.radius,
                ));
            }
        }
    }

    // Keep the final stats behind the run's result panel. It already shows the verdict.
    if session.active() && duel.result().is_some() {
        return Ok(());
    }

    // High-legibility resting-anchor battle floating text columns.
    battle_fx::paint(
        &painter,
        &field,
        &duel,
        &tuning,
        header,
        stage,
        status_occupied,
    );

    // Optional Director Beat Sheet HUD (toggled via `I` or Director tab; off by default).
    if duel.inspect_overlay {
        draw_inspect_hud(ctx, &mut duel, &tuning, counts, header, stage, &mut audio);
    }

    // Full unit inspection card on battle hover (dedicated Ability Chains card when in chains battle).
    if let Some((slot, unit, info, anchor_center, anchor_radius)) = hovered_card {
        if duel.is_chains_battle() {
            crate::chains_ui::paint_chains_battle_hover_card(
                ctx,
                &mut lab.gallery_state.visible_tiles,
                window_size,
                &duel,
                &tuning,
                slot,
                &info,
                anchor_center,
                anchor_radius,
                stage,
                header,
                controls.seek_top,
            );
        } else {
            crate::run_ui::paint_battle_hover_card(
                ctx,
                &unit,
                &info,
                anchor_center,
                anchor_radius,
                stage,
                header,
                controls.seek_top,
            );
        }
    }

    // Centered single-line verdict banner once settled in Sandbox (Ability Chains renders its
    // own personal outcome banner inside `chains_battle_hud` so it never collides with the log).
    let title = duel.title(&tuning);
    if !chains.active() && !title.is_empty() {
        let width = title.chars().count().max(1) as f32;
        let size = (stage.x / 26.)
            .clamp(14., 20.)
            .min((stage.x - 12.) / (width * 0.54));
        painter.text(
            pos2(
                stage.x * 0.5,
                (field.fronts[0].y - 1.54 * field.radius - 19.).max(header + 13.),
            ),
            Align2::CENTER_CENTER,
            title,
            crate::run_ui::font_bold(size),
            Color32::WHITE,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::Action;

    fn check_controls(size: Vec2, panel: bool, counts: [usize; 2]) {
        let stage = Field::stage_size(size, panel);
        let field = Field::new(stage, &Lineup(counts));
        let ctx = egui::Context::default();
        let mut sandbox = Sandbox::default();
        let mut tuning = StrikeTuning {
            open: panel,
            ..default()
        };
        let mut lab = crate::Lab::default();
        let mut audio = AudioEngine::default();
        let mut teams = counts;
        let mut duel = Duel::default();
        duel.apply(Action::Boost, counts, &tuning);
        duel.speed = 0.25;
        duel.seek(0.5, &tuning, counts);
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(size.x, size.y),
                )),
                ..default()
            };
            let _ = ctx.run(input, |ctx| {
                sandbox.controls(
                    ctx,
                    &mut duel,
                    &mut tuning,
                    &mut teams,
                    &mut audio,
                    &mut lab,
                );
            });
        }
        let area = |name: &str| ctx.memory(|m| m.area_rect(egui::Id::new(name)).unwrap());
        let header = area("teams").bottom().max(area("tools").bottom());
        let transport = area("transport");
        let seek_top = transport.top();
        assert!(
            transport.left() >= 0. && transport.right() <= stage.x && transport.bottom() <= stage.y
        );
        assert!(!area("teams").intersects(area("tools")));
        let controls = Controls::new(stage);
        assert!((header - controls.header_bottom()).abs() <= 1.);
        assert!((seek_top - controls.seek_top).abs() <= 1.);
        for sample in (0..=120).chain((0..120).rev()) {
            duel.seek(sample as f32 / 120., &tuning, counts);
            let safe = header + 3. ..=seek_top - 3.;
            let mut contact = Vec2::ZERO;
            for (side, count) in counts.into_iter().enumerate() {
                for slot_idx in 0..count {
                    let slot = Slot(side, slot_idx);
                    if let Some((pose, s)) = field.slot_pose(slot, &duel, &tuning, false) {
                        if slot_idx == duel.front(side) {
                            contact += pose.center * 0.5;
                        }
                        let art = pose.radius * MARGIN;
                        assert!(
                            safe.contains(&(pose.center.y - art))
                                && safe.contains(&(pose.center.y + art)),
                            "art at {:?} r={} outside {safe:?} {size:?} panel={panel} {counts:?} sample={sample}",
                            pose.center,
                            pose.radius
                        );
                        if s.stat_alpha > 0.01 {
                            let scale = 1. + 0.36 * s.hp_punch + 0.16 * s.survive_pulse;
                            let half = field.font_size() * scale * 0.5;
                            for digit in pose.badge_centers() {
                                assert!(
                                    safe.contains(&(digit.y - half))
                                        && safe.contains(&(digit.y + half)),
                                    "stats at {digit:?} outside {safe:?} {size:?} panel={panel} {counts:?} sample={sample}"
                                );
                            }
                        }
                    }
                }
            }
            if duel.impact_fx(&tuning).in_hitstop {
                assert!(contact.distance(stage * 0.5) < 0.001);
            }
        }
    }

    #[test]
    fn lower_row_clears_seek_in_phone_panels() {
        check_controls(Vec2::new(360., 740.), true, [5, 5]);
    }

    #[test]
    fn duel_stats_clear_presets_in_tune() {
        check_controls(Vec2::new(320., 568.), true, [1, 1]);
    }

    #[test]
    fn short_duel_stats_clear_controls() {
        check_controls(Vec2::new(390., 360.), false, [1, 1]);
    }

    #[test]
    fn short_panel_keeps_seek_off_the_art() {
        check_controls(Vec2::new(390., 360.), true, [5, 5]);
    }

    #[test]
    fn seek_across_lineups_with_and_without_panels() {
        for size in [
            Vec2::new(320., 568.),
            Vec2::new(360., 740.),
            Vec2::new(390., 360.),
            Vec2::new(844., 320.),
            Vec2::new(960., 600.),
        ] {
            for panel in [false, true] {
                for counts in [[1, 1], [1, 2], [2, 4], [5, 5], [1, 5], [5, 1]] {
                    check_controls(size, panel, counts);
                }
            }
        }
    }

    #[test]
    fn every_pair_of_counts_keeps_art_and_stats_in_view_and_separate() {
        let tuning = StrikeTuning::default();
        for (w, h) in [
            (320., 568.),
            (360., 760.),
            (390., 360.),
            (844., 320.),
            (960., 600.),
            (1920., 1080.),
        ] {
            for left in 1..=CAPACITY {
                for right in 1..=CAPACITY {
                    let field = Field::new(Vec2::new(w, h), &Lineup([left, right]));
                    let duel = Duel::default();
                    let mut labels: Vec<Vec2> = vec![];
                    for (side, count) in [left, right].into_iter().enumerate() {
                        for slot_idx in 0..CAPACITY {
                            let slot = Slot(side, slot_idx);
                            let pose = field.slot_pose(slot, &duel, &tuning, false);
                            assert_eq!(pose.is_some(), slot_idx < count);
                            let Some((pose, _)) = pose else {
                                continue;
                            };
                            let margin = pose.radius * MARGIN;
                            assert!((margin..=w - margin).contains(&pose.center.x));
                            assert!(
                                (48. + margin..=h * 0.94 - 44. - margin).contains(&pose.center.y)
                            );
                            let badges = pose.badge_centers();
                            let font = field.font_size();
                            for badge in badges {
                                assert!((font * 0.5..=w - font * 0.5).contains(&badge.x));
                                assert!(
                                    (48. + font * 0.5..=h * 0.94 - 44. - font * 0.5)
                                        .contains(&badge.y)
                                );
                                assert!(pose.center.distance(badge) >= pose.radius * 1.2);
                                for prev in &labels {
                                    assert!(prev.distance(badge) > font);
                                }
                                labels.push(badge);
                            }
                            assert!(field.hit_slot(slot, &duel, &tuning, pose.center));
                            assert!(!field.hit_slot(
                                slot,
                                &duel,
                                &tuning,
                                pose.center + Vec2::splat(0.8 * pose.radius)
                            ));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn only_fronts_meet_and_fall_and_reserves_step_up_even_when_resized() {
        let tuning = StrikeTuning::default();
        let mut duel = Duel::default();
        duel.apply(Action::Play, [5, 5], &tuning);
        duel.advance(
            tuning.contact_time() + tuning.hitstop * 0.5,
            &tuning,
            [5, 5],
        );
        for size in [Vec2::new(360., 760.), Vec2::new(960., 600.)] {
            let field = Field::new(size, &Lineup([5, 5]));
            let [a, b] = [0, 1].map(|side| field.slot_anchor(Slot(side, 0), &duel, &tuning));
            assert!((a.distance(b) - 2. * field.radius).abs() < 0.001);
            assert!(field.hit_slot(Slot(0, 0), &duel, &tuning, a));
            assert!(!field.hit_slot(
                Slot(0, 0),
                &duel,
                &tuning,
                field.home(Body { side: 0, rank: 0 })
            ));
        }
        duel.advance(0.65, &tuning, [5, 5]);
        let field = Field::new(Vec2::new(360., 760.), &Lineup([5, 5]));
        for side in 0..2 {
            assert_eq!(duel.state(side, 0, &tuning).unwrap().stats().health, 0);
            assert!(!field.hit_slot(
                Slot(side, 0),
                &duel,
                &tuning,
                field.home(Body { side, rank: 0 })
            ));
            let (pos, _) = field
                .slot_pose(Slot(side, 1), &duel, &tuning, false)
                .unwrap();
            assert!(pos.center.distance(field.home(Body { side, rank: 0 })) < 0.01);
        }
    }

    #[test]
    fn dynamic_lineups_beyond_five_scale_cleanly_on_desktop_and_phone() {
        for size in [
            Vec2::new(960., 600.),
            Vec2::new(390., 720.),
            Vec2::new(320., 568.),
        ] {
            for panel in [false, true] {
                let stage = Field::stage_size(size, panel);
                let controls = Controls::new(stage);
                let safe_y = controls.header_bottom() + 2. ..= controls.seek_top - 2.;
                for counts in [[6, 5], [7, 5], [8, 6], [8, 8]] {
                    let field = Field::new(stage, &Lineup(counts));
                    let mut badges: Vec<Vec2> = Vec::new();
                    let font = field.font_size();
                    for (side, count) in counts.into_iter().enumerate() {
                        for rank in 0..count {
                            let center = field.rank_pos(side, rank as f32);
                            let pose = UnitPose::still(center, field.radius());
                            let margin = pose.radius * MARGIN;
                            assert!(
                                (margin - 1. ..= stage.x - margin + 1.).contains(&center.x),
                                "x out of bounds for {counts:?} on {size:?} panel={panel}"
                            );
                            assert!(
                                safe_y.contains(&(center.y - margin))
                                    && safe_y.contains(&(center.y + margin)),
                                "y out of bounds for {counts:?} on {size:?} panel={panel}"
                            );
                            for b in pose.badge_centers() {
                                assert!((font * 0.45..=stage.x - font * 0.45).contains(&b.x));
                                assert!(safe_y.contains(&(b.y - font * 0.5)) && safe_y.contains(&(b.y + font * 0.5)));
                                for prev in &badges {
                                    assert!(
                                        prev.distance(b) > font * 0.95,
                                        "badge collision for {counts:?} on {size:?} panel={panel}"
                                    );
                                }
                                badges.push(b);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn reserve_recipes_leave_all_lab_uniforms_available() {
        let forms = crate::lab::reserve_forms();
        assert_eq!(forms.matches("-> Form").count(), CAPACITY - 1);
        assert!(!forms.contains("knobs"));
    }
}
