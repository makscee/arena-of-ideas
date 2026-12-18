//! The invisible contact circle is the unit of distance for art, hits and hover.
mod battle_fx;
use crate::{
    audio::AudioEngine,
    duel::Creature,
    playback::{
        ADVANCE_EASES, Duel, Ease, FrontPose, HOME, LUNGE_EASES, RECOIL_EASES, StrikePreset,
        StrikeTuning,
    },
    unit_visual::{
        self, BADGE_OFFSET, BADGE_RADIUS, HP_FULL_COLOR, HP_RING_COLOR, UnitPose, badge_font,
        mix_color, with_alpha,
    },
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

impl Body {
    fn direction(self) -> f32 {
        if self.side == 0 { -1. } else { 1. }
    }

    fn stats(self, duel: &Duel, tuning: &StrikeTuning) -> Creature {
        if self.rank == 0 {
            duel.visible(tuning)[self.side]
        } else {
            let index = duel.slots(self.side, CAPACITY).nth(self.rank).unwrap();
            duel.state(self.side, index)
                .map_or(duel.teams[self.side][index].stats, |u| u.stats())
        }
    }
}

const PITCH: f32 = 3.55;
const MARGIN: f32 = 1.7;

pub struct Field {
    center: Vec2,
    fronts: [Vec2; 2],
    radius: f32,
    counts: [usize; 2],
    stacked: bool,
}

impl Field {
    pub fn stage_size(window: Vec2, tuning_open: bool) -> Vec2 {
        if !tuning_open {
            window
        } else if window.x >= TUNE_WIDE {
            Vec2::new((window.x - TUNE_PANEL).max(200.), window.y)
        } else {
            // Keep a usable stage even above a scrollable short drawer.
            Vec2::new(
                window.x,
                (window.y * (1. - TUNE_BOTTOM))
                    .max(252.)
                    .min((window.y - 96.).max(160.)),
            )
        }
    }

    pub fn new(size: Vec2, lineup: &Lineup) -> Self {
        let [left, right] = lineup.0;
        let width = size.x * 0.96;
        let controls = Controls::new(size);
        // Keep contact fixed at the stage midpoint. Fit inside the tighter
        // half, reserving room for both the artwork, attached stat circles,
        // and lunge scale/jitter.
        let space = controls.clearance(size.y * 0.5);
        let row_limit = ((space - 4.) / (MARGIN * 1.08)).max(1.);
        let stacked_limit = ((space - 20.) / 9.2).max(1.);
        // At phone widths a single row would make neighbouring pairs of digits
        // look like one string. Put the teams on separate horizontal lines.
        let longest = left.max(right) as f32;
        let rows_radius = (width / (2. * MARGIN + PITCH * (longest - 1.))).min(stacked_limit);
        // Each half must accommodate the longer team without moving the impact.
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
                counts: lineup.0,
                stacked: true,
            };
        }
        Self::row(size * 0.5, radius, lineup.0)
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

    fn home(&self, body: Body) -> Vec2 {
        self.fronts[body.side]
            + Vec2::X * (body.direction() * self.radius * PITCH * body.rank as f32)
    }

    pub fn unit_pose(
        &self,
        body: Body,
        duel: &Duel,
        tuning: &StrikeTuning,
        lab: bool,
    ) -> Option<UnitPose> {
        let (center, radius) = self.pose(body, duel, tuning)?;
        let mut visual_center = center;
        let mut stretch = Vec2::ONE;
        let mut rotation = 0.0;
        if !lab {
            let w = tuning.weight.clamp(0.3, 2.2);
            if body.rank == 0 {
                let fp = duel.front_pose(body.side, tuning);
                stretch = fp.stretch;
                rotation = fp.rotation;
                visual_center.y += fp.jitter_y * self.radius;
            } else {
                let rp = duel.reserve_pose(body.side, tuning);
                visual_center.y -= rp.hop * self.radius * (0.10 + 0.04 * w.min(1.8));
            }
        }
        Some(UnitPose {
            center: visual_center,
            radius,
            stretch,
            rotation,
        })
    }

    #[cfg(test)]
    fn stat_positions(&self, body: Body, duel: &Duel, tuning: &StrikeTuning) -> [Vec2; 2] {
        self.unit_pose(body, duel, tuning, false)
            .unwrap_or_else(|| UnitPose::still(self.home(body), self.radius))
            .badge_centers()
    }

    fn stat_alpha(&self, body: Body, duel: &Duel, tuning: &StrikeTuning) -> f32 {
        if body.rank == 0 {
            duel.front_pose(body.side, tuning).stat_alpha
        } else {
            1.0
        }
    }

    fn contact_side(&self, body: Body) -> f32 {
        if self.stacked {
            -body.direction()
        } else {
            body.direction()
        }
    }

    pub fn pose(&self, body: Body, duel: &Duel, tuning: &StrikeTuning) -> Option<(Vec2, f32)> {
        if body.rank >= self.counts[body.side] {
            return None;
        }
        if body.rank > 0 {
            let rp = duel.reserve_pose(body.side, tuning);
            let from = self.home(body);
            let to = self.home(Body {
                rank: body.rank - 1,
                ..body
            });
            return Some((from.lerp(to, rp.step_progress), self.radius));
        }
        let (point, _, fp) = self.front_pose(body, duel, tuning);
        fp.visible.then_some((point, self.radius * fp.scale))
    }

    pub fn front_pose(
        &self,
        body: Body,
        duel: &Duel,
        tuning: &StrikeTuning,
    ) -> (Vec2, f32, FrontPose) {
        let home = self.home(body);
        let fp = duel.front_pose(body.side, tuning);
        let contact = self.center + Vec2::X * (self.contact_side(body) * self.radius);
        let distance = if !self.stacked && fp.distance > HOME {
            let max_pull = if self.counts[body.side] > 1 {
                (PITCH - 2. * (BADGE_OFFSET + BADGE_RADIUS) - 0.1).clamp(0.15, 0.78)
            } else {
                0.78
            };
            fp.distance.min(HOME + max_pull)
        } else {
            fp.distance
        };
        let progress = (HOME - distance) / (HOME - 1.);
        if self.stacked {
            if progress >= 0.0 {
                // Leave the stacked row vertically before sweeping past its reserves.
                let across = progress.powi(3);
                let point = home + (contact - home) * Vec2::new(across, progress);
                (point, across, fp)
            } else {
                // Coil subtly away from the opponent row vertically so reserves stay clear.
                let pull_y = progress * (contact.y - home.y) * 0.22;
                let point = home + Vec2::new(0., pull_y);
                (point, 0.0, fp)
            }
        } else {
            let across = progress;
            let point = home + (contact - home) * Vec2::new(across, progress);
            (point, across, fp)
        }
    }

    fn hit(&self, body: Body, duel: &Duel, tuning: &StrikeTuning, point: Vec2) -> bool {
        self.pose(body, duel, tuning)
            .is_some_and(|(center, _)| center.distance(point) <= self.radius)
    }

    fn font_size(&self) -> f32 {
        badge_font(self.radius)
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
            [88., 22.],
            egui::Label::new(RichText::new(label).size(13.).color(QUIET)),
        );
        ui.add(
            egui::Slider::new(value, range)
                .step_by(0.01)
                .fixed_decimals(2)
                .suffix(suffix),
        );
    });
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
        ui.strong(RichText::new("Strike tuning").size(15.).color(GOLD));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("×").clicked() {
                tuning.open = false;
            }
            let phase = duel.phase(tuning).label();
            ui.label(RichText::new(phase).size(12.).color(MINT));
        });
    });
    ui.separator();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Feel presets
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

            // Replay & Loop helpers for immediate live iteration
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(
                        RichText::new("Replay now").size(13.5).color(MINT),
                    ))
                    .clicked()
                {
                    audio.unlock();
                    audio.stop_for_replay();
                    if let Some(cue) = duel.replay_now(counts) {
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
                    }
                }
                ui.add_enabled(
                    !tuning.muted,
                    egui::Slider::new(&mut tuning.volume, 0.0..=1.0)
                        .step_by(0.05)
                        .fixed_decimals(2),
                );
            });
        });
}

pub fn overlay(
    mut contexts: EguiContexts,
    mut lab: ResMut<crate::Lab>,
    mut sandbox: ResMut<Sandbox>,
    mut lineup: ResMut<Lineup>,
    mut duel: ResMut<Duel>,
    mut tuning: ResMut<StrikeTuning>,
    mut audio: ResMut<AudioEngine>,
) -> bevy::prelude::Result {
    if lab.open {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let screen = ctx.content_rect();
    let window_size = Vec2::new(screen.width(), screen.height());

    if ctx.input(|i| i.pointer.any_pressed() || !i.keys_down.is_empty()) {
        audio.unlock();
    }

    sandbox.controls(
        ctx,
        &mut duel,
        &mut tuning,
        &mut lineup.0,
        &mut audio,
        &mut lab,
    );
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
    let field = Field::new(stage, &lineup);
    let painter = ctx.layer_painter(egui::LayerId::background());
    let pointer = ctx.input(|i| i.pointer.hover_pos().map(|p| Vec2::new(p.x, p.y)));
    let font = field.font_size();
    let controls = Controls::new(stage);
    let header = controls.header_bottom();
    let mut detail = None;

    // Minimal velocity streaks behind the front pair during brisk lunge acceleration.
    for side in 0..2 {
        let body = Body { side, rank: 0 };
        let (point, _, fp) = field.front_pose(body, &duel, &tuning);
        if fp.lunge_trail > 0.01 {
            let trail_dir = field.contact_side(body);
            let streak_len = (field.radius * 1.15).max(30.0) * fp.lunge_trail;
            let tint = if side == 0 {
                Color32::from_rgb(112, 226, 255)
            } else {
                Color32::from_rgb(255, 134, 96)
            };
            for (dy_r, len_k, a_k) in [(-0.42, 0.72, 0.34), (0.0, 1.0, 0.52), (0.42, 0.72, 0.34)] {
                let y = point.y + dy_r * field.radius;
                let x0 = point.x + trail_dir * field.radius * 0.45;
                let x1 = x0 + trail_dir * streak_len * len_k;
                painter.line_segment(
                    [pos2(x0, y), pos2(x1, y)],
                    Stroke::new(
                        (1.6 + 0.6 * tuning.weight.clamp(0.3, 2.2)) * len_k,
                        with_alpha(tint, fp.lunge_trail * a_k),
                    ),
                );
            }
        }
    }

    // Centred impact accent: twin shock rings, radial spark ticks, and hitstop clash blade.
    // Floor accent radius so 2v4/5v5 hits still read forcefully even muted.
    let fx = duel.impact_fx(&tuning);
    if fx.active && tuning.anticipation > 0. {
        let c = pos2(field.center.x, field.center.y);
        // Even at maximum weight, keep the clash and sparks off the
        // controls. Clip only the outer fade at the edges of the arena.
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
            // 8 symmetric minimal radial impact sparks.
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

    for (side, count) in lineup.0.into_iter().enumerate() {
        for (rank, index) in duel.slots(side, count).enumerate() {
            let body = Body { side, rank };
            let stats = body.stats(&duel, &tuning);
            let unit = duel.teams[side][index];
            let state = duel.state(side, index);
            let max_hp = state.map_or(unit.stats.health, |u| u.max_hp());
            let damaged = stats.health < max_hp;
            let alpha = field.stat_alpha(body, &duel, &tuning);
            if alpha > 0.01
                && let Some(pose) = field.unit_pose(body, &duel, &tuning, false)
            {
                let (hp_scale, hp_color) = if rank == 0 {
                    let fp = duel.front_pose(side, &tuning);
                    let base = if damaged {
                        HP_RING_COLOR
                    } else {
                        HP_FULL_COLOR
                    };
                    let punched = mix_color(base, Color32::from_rgb(255, 235, 224), fp.hp_punch * 0.65);
                    let final_col = if fp.survive_pulse > 0.01 {
                        mix_color(
                            punched,
                            Color32::from_rgb(255, 220, 110),
                            fp.survive_pulse * 0.55,
                        )
                    } else {
                        punched
                    };
                    (
                        1.0 + 0.36 * fp.hp_punch + 0.16 * fp.survive_pulse,
                        final_col,
                    )
                } else {
                    (
                        1.0,
                        if damaged {
                            HP_RING_COLOR
                        } else {
                            HP_FULL_COLOR
                        },
                    )
                };
                unit_visual::paint_stats(
                    &painter,
                    pose,
                    stats.power as i32,
                    stats.health as i32,
                    damaged,
                    alpha,
                    hp_scale,
                    Some(hp_color),
                );
            }
            if pointer.is_some_and(|point| field.hit(body, &duel, &tuning, point)) {
                let team = ["Left", "Right"][side];
                let effective_rank = if rank > 0 && duel.reserve_pose(side, &tuning).promoted {
                    rank - 1
                } else {
                    rank
                };
                let place = if effective_rank == 0 {
                    "front".into()
                } else {
                    format!("#{}", effective_rank + 1)
                };
                let mut info = format!(
                    "{team} {place}   ·   {} power   ·   {} health",
                    stats.power, stats.health
                );
                if let Some(hero) = unit.hero {
                    info = format!(
                        "{} · {}{}\n{}",
                        hero.name,
                        ["L", "R"][side],
                        index + 1,
                        crate::sandbox::ability(hero)
                    );
                }
                if let Some(u) = state {
                    let st = u.status;
                    let effects = [
                        ("Strength", st.strength),
                        ("Weakness", st.weakness),
                        ("Vitality", st.vitality),
                        ("Decay", st.decay),
                        ("Shield", st.shield),
                        ("Expose", st.expose),
                    ]
                    .into_iter()
                    .filter(|(_, n)| *n > 0)
                    .map(|(name, n)| format!("{name} {n}"))
                    .collect::<Vec<_>>();
                    if !effects.is_empty() {
                        info.push('\n');
                        info.push_str(&effects.join(" · "));
                    }
                }
                detail = Some(info);
            }
        }
    }

    battle_fx::paint(&painter, &field, &duel, &tuning, header, stage);

    // Simultaneous floating damage popups (-3) bursting from contact.
    if fx.active && fx.damage_progress < 1.0 {
        let u = fx.damage_progress;
        let pop_alpha = if u < 0.14 {
            u / 0.14
        } else {
            (1.0 - (u - 0.14) / 0.86).powf(1.25)
        };
        let pop_scale = 1.0 + 0.30 * (1.0 - (u / 0.26).min(1.0));
        let rise = (field.radius.max(36.0) * 0.95 + 24.) * Ease::ExpoOut.sample(u);
        for side in 0..2 {
            let dir = if side == 0 { -1.0 } else { 1.0 };
            let x = field.center.x + dir * field.radius.max(34.0) * (1.0 + 0.36 * u);
            let y = (field.center.y - field.radius * 0.68 - rise).max(header + 14.);
            let text = format!("-{}", fx.damage[side]);
            let dmg_color = if fx.fell[side] {
                Color32::from_rgb(255, 118, 112)
            } else {
                Color32::from_rgb(255, 206, 138)
            };
            painter.text(
                pos2(x, y),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional((font * 1.12 * pop_scale).clamp(17., 42.)),
                with_alpha(dmg_color, pop_alpha),
            );
        }
    }

    let text = if duel.paused {
        detail.or_else(|| duel.caption())
    } else {
        detail
    }
    .unwrap_or_else(|| duel.title(&tuning));
    if text.is_empty() {
        return Ok(());
    }
    let lines = text.lines().count();
    let width = text
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(1) as f32;
    let size = (stage.x / 26.)
        .clamp(14., 20.)
        .min((stage.x - 12.) / (width * 0.54));
    painter.text(
        pos2(
            stage.x * 0.5,
            if lines > 1 {
                header + 6. + lines as f32 * size * 0.62
            } else if field.stacked && duel.running(&tuning) {
                header + 13.
            } else if field.stacked {
                stage.y * 0.5
            } else {
                (field.fronts[0].y - 1.54 * field.radius - 19.).max(header + 13.)
            },
        ),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(size),
        Color32::WHITE,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::Action;

    // Measure the actual egui areas including the transparent seek target.
    // The first pass measures them, the next lays them out at their anchors.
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
                for rank in 0..count - duel.front(side) {
                    let unit = Body { side, rank };
                    if let Some((point, r)) = field.pose(unit, &duel, &tuning) {
                        if rank == 0 {
                            contact += point * 0.5;
                        }
                        let art = r * MARGIN;
                        assert!(
                            safe.contains(&(point.y - art)) && safe.contains(&(point.y + art)),
                            "art at {point:?} r={r} outside {safe:?} {size:?} panel={panel} {counts:?} sample={sample}"
                        );
                    }
                    if field.stat_alpha(unit, &duel, &tuning) > 0.01 {
                        for digit in field.stat_positions(unit, &duel, &tuning) {
                            let pose = duel.front_pose(side, &tuning);
                            let scale = if rank == 0 {
                                1. + 0.36 * pose.hp_punch + 0.16 * pose.survive_pulse
                            } else {
                                1.
                            };
                            let half = field.font_size() * scale * 0.5;
                            assert!(
                                safe.contains(&(digit.y - half))
                                    && safe.contains(&(digit.y + half)),
                                "stats at {digit:?} outside {safe:?} {size:?} panel={panel} {counts:?} sample={sample}"
                            );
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
                        for rank in 0..CAPACITY {
                            let body = Body { side, rank };
                            let pose = field.pose(body, &duel, &tuning);
                            assert_eq!(pose.is_some(), rank < count);
                            let Some((point, radius)) = pose else {
                                continue;
                            };
                            let margin = radius * MARGIN;
                            assert!((margin..=w - margin).contains(&point.x));
                            assert!((48. + margin..=h * 0.94 - 44. - margin).contains(&point.y));
                            let badges = field.stat_positions(body, &duel, &tuning);
                            let font = field.font_size();
                            for badge in badges {
                                assert!((font * 0.5..=w - font * 0.5).contains(&badge.x));
                                assert!(
                                    (48. + font * 0.5..=h * 0.94 - 44. - font * 0.5)
                                        .contains(&badge.y)
                                );
                                assert!(point.distance(badge) >= radius * 1.2);
                                for prev in &labels {
                                    assert!(prev.distance(badge) > font);
                                }
                                labels.push(badge);
                            }
                            assert!(field.hit(body, &duel, &tuning, point));
                            assert!(!field.hit(
                                body,
                                &duel,
                                &tuning,
                                point + Vec2::splat(0.8 * radius)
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
        let fronts = [0, 1].map(|side| Body { side, rank: 0 });
        for size in [Vec2::new(360., 760.), Vec2::new(960., 600.)] {
            let field = Field::new(size, &Lineup([5, 5]));
            let [a, b] = fronts.map(|body| field.pose(body, &duel, &tuning).unwrap().0);
            assert!((a.distance(b) - 2. * field.radius).abs() < 0.001);
            assert!(field.hit(fronts[0], &duel, &tuning, a));
            assert!(!field.hit(fronts[0], &duel, &tuning, field.home(fronts[0])));
        }
        duel.advance(0.65, &tuning, [5, 5]);
        let field = Field::new(Vec2::new(360., 760.), &Lineup([5, 5]));
        for front in fronts {
            assert_eq!(front.stats(&duel, &tuning).health, 0);
            assert!(!field.hit(front, &duel, &tuning, field.home(front)));
            let reserve = Body { rank: 1, ..front };
            // Reserve #2 stepped cleanly into the vacated front slot!
            let (pos, _) = field.pose(reserve, &duel, &tuning).unwrap();
            assert!(pos.distance(field.home(front)) < 0.01);
            assert!(field.hit(reserve, &duel, &tuning, field.home(front)));
            assert_eq!(
                reserve.stats(&duel, &tuning),
                reserve.stats(&Duel::default(), &tuning)
            );
        }
    }

    const WINDOWS: [Vec2; 5] = [
        Vec2::new(960., 600.),
        Vec2::new(360., 740.),
        Vec2::new(320., 568.),
        Vec2::new(900., 320.),
        Vec2::new(390., 360.),
    ];

    #[test]
    fn strike_is_centered_through_resizing_and_presets_and_never_touches_early() {
        for preset in StrikePreset::ALL {
            let tuning = StrikeTuning::from_preset(preset);
            let contact = tuning.contact_time();
            let hitstop_end = tuning.hitstop_end();
            let steps = (hitstop_end / 0.01).floor() as usize;
            for left in 1..=CAPACITY {
                for right in 1..=CAPACITY {
                    let mut duel = Duel::default();
                    duel.apply(Action::Play, [left, right], &tuning);
                    let mut t = 0.0_f32;
                    for frame in 0..=steps {
                        for size in WINDOWS {
                            let field = Field::new(size, &Lineup([left, right]));
                            let [a, b] = [0, 1].map(|side| {
                                let body = Body { side, rank: 0 };
                                let point = field.pose(body, &duel, &tuning).unwrap().0;
                                assert!(field.hit(body, &duel, &tuning, point));
                                for (team, count) in [left, right].into_iter().enumerate() {
                                    for rank in 1..count {
                                        let reserve = Body { side: team, rank };
                                        assert!(
                                            field.home(reserve).distance(point) > 2. * field.radius,
                                            "{preset:?} {left}v{right} {size:?} frame {frame}"
                                        );
                                    }
                                }
                                point
                            });
                            if t < contact - 1e-4 {
                                assert!(
                                    a.distance(b) > 2. * field.radius,
                                    "{preset:?} {left}v{right} {size:?} frame {frame} (t={t}) touched early"
                                );
                            } else if t >= contact + 1e-4 && t < hitstop_end - 1e-4 {
                                let impact = (a + b) * 0.5;
                                assert!(
                                    impact.distance(size * 0.5) < 0.001,
                                    "{preset:?} {left}v{right} at {size:?} touched at {impact:?}"
                                );
                                assert!((a.distance(b) - 2. * field.radius).abs() < 0.001);
                            }
                        }
                        duel.advance(0.01, &tuning, [left, right]);
                        t += 0.01;
                    }
                    // Also check exact contact instant directly.
                    let mut exact = Duel::default();
                    exact.apply(Action::Play, [left, right], &tuning);
                    exact.advance(contact, &tuning, [left, right]);
                    for size in WINDOWS {
                        let field = Field::new(size, &Lineup([left, right]));
                        let [a, b] = [0, 1].map(|side| {
                            field
                                .pose(Body { side, rank: 0 }, &exact, &tuning)
                                .unwrap()
                                .0
                        });
                        assert!(((a + b) * 0.5).distance(size * 0.5) < 0.001);
                        assert!((a.distance(b) - 2. * field.radius).abs() < 0.001);
                    }
                }
            }
        }
    }

    #[test]
    fn stats_span_lower_corners_with_space_between_neighbours() {
        let tuning = StrikeTuning::default();
        let duel = Duel::default();
        for size in WINDOWS {
            for left in 1..=CAPACITY {
                for right in 1..=CAPACITY {
                    let field = Field::new(size, &Lineup([left, right]));
                    let mut digits = vec![];
                    for (side, count) in [left, right].into_iter().enumerate() {
                        for rank in 0..count {
                            let body = Body { side, rank };
                            let home = field.home(body);
                            let [power, health] = field.stat_positions(body, &duel, &tuning);
                            let r = field.radius;
                            assert!(
                                power.x <= home.x - 0.85 * r && health.x >= home.x + 0.85 * r,
                                "{left}v{right} at {size:?} radius {r}, power {power:?} health {health:?}"
                            );
                            assert!(
                                (power.y - (home.y + BADGE_OFFSET * r)).abs() < 0.01
                                    && (health.y - (home.y + BADGE_OFFSET * r)).abs() < 0.01
                            );
                            for digit in [power, health] {
                                let half = field.font_size() * 0.5;
                                assert!((half..=size.x - half).contains(&digit.x));
                                assert!(
                                    (48. + half..=size.y * 0.94 - 44. - half).contains(&digit.y)
                                );
                                for &other in &digits {
                                    assert!(digit.distance(other) > field.font_size());
                                }
                                digits.push(digit);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn travelling_digits_clear_the_formations_through_strike_and_step_up() {
        for preset in StrikePreset::ALL {
            let tuning = StrikeTuning::from_preset(preset);
            for size in WINDOWS {
                for counts in [[1, 1], [1, 5], [2, 4], [4, 2], [5, 1], [5, 5]] {
                    let field = Field::new(size, &Lineup(counts));
                    for boost in [false, true] {
                        let mut duel = Duel::default();
                        if boost {
                            duel.apply(Action::Boost, counts, &tuning);
                        }
                        duel.apply(Action::Play, counts, &tuning);
                        let units: Vec<_> = counts
                            .into_iter()
                            .enumerate()
                            .flat_map(|(side, n)| (0..n).map(move |rank| Body { side, rank }))
                            .collect();
                        for frame in 0..=180 {
                            for &body in &units {
                                if field.stat_alpha(body, &duel, &tuning) <= 0.01 {
                                    continue;
                                }
                                let stepping = duel.reserve_pose(body.side, &tuning).step_progress > 0.0;
                                let badges = field.stat_positions(body, &duel, &tuning);
                                for digit in badges {
                                    // Badges stay on the unit and clear teammates (except the
                                    // fading corpse being replaced by rank 1 during step-up).
                                    for &other_unit in &units {
                                        if other_unit.side == body.side
                                            && other_unit.rank != body.rank
                                            && !(stepping && (body.rank == 0 || other_unit.rank == 0))
                                            && let Some((point, r)) =
                                                field.pose(other_unit, &duel, &tuning)
                                        {
                                            assert!(
                                                digit.distance(point) > r,
                                                "{preset:?} boost={boost} {counts:?} {size:?} frame {frame}: {digit:?} near teammate {point:?}"
                                            );
                                        }
                                    }
                                }
                            }
                            duel.advance(0.01, &tuning, counts);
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
