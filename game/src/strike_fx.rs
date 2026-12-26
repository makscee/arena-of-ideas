//! Strike accents shared by the arena and the recorded review.
use crate::{
    field_layout::{Controls, Field},
    unit_visual::{UnitPose, with_alpha},
};
use arena_core::timeline::{Ease, StrikeImpactSample, UnitSample};
use bevy::prelude::Vec2;
use bevy_egui::egui::{self, Color32, Painter, Stroke, pos2};

pub fn lunge(
    painter: &Painter,
    field: &Field,
    side: usize,
    pose: UnitPose,
    sample: &UnitSample,
    weight: f32,
    tint: Color32,
) {
    if sample.lunge_trail > 0.01 {
        let trail_dir = field.contact_side(side);
        let streak_len = (field.radius * 1.15).max(30.0) * sample.lunge_trail;
        for (dy_r, len_k, a_k) in [(-0.42, 0.72, 0.34), (0.0, 1.0, 0.52), (0.42, 0.72, 0.34)] {
            let y = pose.center.y + dy_r * field.radius;
            let x0 = pose.center.x + trail_dir * field.radius * 0.45;
            let x1 = x0 + trail_dir * streak_len * len_k;
            painter.line_segment(
                [pos2(x0, y), pos2(x1, y)],
                Stroke::new(
                    (1.6 + 0.6 * weight.clamp(0.3, 2.2)) * len_k,
                    with_alpha(tint, sample.lunge_trail * a_k),
                ),
            );
        }
    }
}

pub fn contact(
    painter: &Painter,
    field: &Field,
    stage: Vec2,
    fx: StrikeImpactSample,
    anticipation: f32,
) {
    let controls = Controls::new(stage);
    if fx.active && anticipation > 0. {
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
}
