//! Playback controls used by the chains HUD and the standalone review.
use crate::ui_fonts::font_bold;
use arena_core::timeline::{Beat, BeatKind};
use bevy_egui::egui::{self, Color32, CornerRadius, RichText, Stroke, pos2, vec2};

pub const LINE: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
pub const MINT: Color32 = Color32::from_rgb(0x70, 0xE2, 0xCF);

pub fn button(
    label: &str,
    fill: Color32,
    text_color: Color32,
    compact: bool,
) -> egui::Button<'static> {
    let font_sz = if compact { 11.0 } else { 12.0 };
    let min_sz = if compact {
        vec2(44.0, 26.0)
    } else {
        vec2(54.0, 28.0)
    };
    egui::Button::new(
        RichText::new(label)
            .font(font_bold(font_sz))
            .color(text_color),
    )
    .fill(fill)
    .stroke(Stroke::new(1.0, LINE))
    .corner_radius(CornerRadius::same(5))
    .min_size(min_sz)
}
pub fn paint_seekbar(
    ui: &egui::Ui,
    rect: egui::Rect,
    hovered: bool,
    frac: f32,
    total: f32,
    beats: &[Beat],
) {
    let y = rect.center().y;
    let dot = pos2(rect.left() + rect.width() * frac, y);
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        (3.0, Color32::from_gray(64)),
    );
    if total > 0.0 {
        for beat in beats {
            let x0 = rect.left() + rect.width() * (beat.start / total).clamp(0.0, 1.0);
            let x1 = rect.left() + rect.width() * (beat.end / total).clamp(0.0, 1.0);
            let col = match beat.kind {
                BeatKind::StrikeWindup | BeatKind::StrikeContact | BeatKind::StrikeRecoil => {
                    Color32::from_rgba_unmultiplied(255, 209, 127, 150)
                }
                BeatKind::WaveCast { .. }
                | BeatKind::WaveFlight { .. }
                | BeatKind::WaveImpact { .. } => Color32::from_rgba_unmultiplied(96, 186, 255, 165),
                BeatKind::StatusTick => Color32::from_rgba_unmultiplied(139, 195, 74, 175),
                BeatKind::Fatigue { .. } => Color32::from_rgba_unmultiplied(229, 57, 53, 195),
                BeatKind::DeathDissolve => Color32::from_rgba_unmultiplied(255, 108, 88, 185),
                BeatKind::StepUp => Color32::from_rgba_unmultiplied(112, 226, 207, 145),
                BeatKind::Interval => Color32::from_rgba_unmultiplied(80, 86, 96, 95),
            };
            ui.painter().line_segment(
                [pos2(x0, y - 5.5), pos2(x1.max(x0 + 1.5), y - 5.5)],
                (2.5, col),
            );
        }
    }
    ui.painter()
        .line_segment([rect.left_center(), dot], (3.0, MINT));
    ui.painter()
        .circle_filled(dot, if hovered { 6.5 } else { 4.8 }, MINT);
}
