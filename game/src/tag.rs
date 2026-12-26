//! Faithful 2025 `TagWidget` two-tone stat & status pills (`a57f4ea45:client/src/ui/widgets/tag.rs`),
//! plus canonical 2-letter codes, colors, and definitions for all 14 battle statuses.
use crate::{ui_fonts as run_ui, unit_visual::with_alpha};
use arena_core::{
    director::{
        COLOR_BLESSING, COLOR_DECAY, COLOR_DOOM, COLOR_EXPOSE, COLOR_FEAST, COLOR_GROWTH,
        COLOR_PETRIFY, COLOR_PLAGUE, COLOR_REBIRTH, COLOR_SHIELD, COLOR_SIPHON, COLOR_SIPHONED_OUT,
        COLOR_STRENGTH, COLOR_THORNS, COLOR_VITALITY, COLOR_WEAKNESS,
    },
    tier_one::Status,
};
use bevy_egui::egui::{
    self, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2,
};

/// Dark background inside the right-hand value cell and text ink inside the colored left cell.
pub const TAG_BG: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0D);
pub const TAG_DARK_INK: Color32 = Color32::from_rgb(0x09, 0x09, 0x0A);
pub const TAG_VALUE_INK: Color32 = Color32::from_rgb(0xF4, 0xF5, 0xF8);

/// Lift darker house colors so bold dark text on the filled left half always stays legible
/// while keeping the hue faithful to the 2024/2025 palette.
pub fn tag_fill_color([r, g, b]: [u8; 3]) -> Color32 {
    let luma = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
    let target = 126.0_f32;
    let boost = if luma < target {
        ((target - luma) / (255.0 - luma).max(1.0)).clamp(0.0, 0.56)
    } else {
        0.0
    };
    let lift = |c: u8| (c as f32 + (255.0 - c as f32) * boost).round() as u8;
    Color32::from_rgb(lift(r), lift(g), lift(b))
}

pub fn tag_fill_from_c32(c: Color32) -> Color32 {
    tag_fill_color([c.r(), c.g(), c.b()])
}

#[derive(Clone, Copy, Debug)]
pub struct StatusTagInfo {
    pub code: &'static str,
    pub name: &'static str,
    pub srgb: [u8; 3],
    pub description: &'static str,
    pub count: u16,
}

impl StatusTagInfo {
    pub fn fill_color(self) -> Color32 {
        tag_fill_color(self.srgb)
    }
}

/// Active battle statuses in canonical display order with unique 2-letter codes
/// matching 2025 `status.name().cut_start(2)` (`So` for `Siphoned Out` avoids colliding with `Si`).
pub fn active_statuses(st: Status) -> Vec<StatusTagInfo> {
    let entries: [(&str, &str, [u8; 3], &str, u16); 16] = [
        (
            "St",
            "Strength",
            COLOR_STRENGTH,
            "Gain 1 power per charge.",
            st.strength,
        ),
        (
            "Vi",
            "Vitality",
            COLOR_VITALITY,
            "Gain 1 HP per charge.",
            st.vitality,
        ),
        (
            "Sh",
            "Shield",
            COLOR_SHIELD,
            "Absorb 1 damage per charge.",
            st.shield,
        ),
        (
            "Bl",
            "Blessing",
            COLOR_BLESSING,
            "Gain 1 power and 1 HP per charge.",
            st.blessing,
        ),
        (
            "Gr",
            "Growth",
            COLOR_GROWTH,
            "Gain 1 power and 1 HP per charge (separate from Blessing).",
            st.growth,
        ),
        (
            "Th",
            "Thorns",
            COLOR_THORNS,
            "When wounded, deal 1 damage per charge to the attacker.",
            st.thorns,
        ),
        (
            "Si",
            "Siphon HP",
            COLOR_SIPHON,
            "Drained HP added to this unit's health.",
            st.siphon_hp,
        ),
        (
            "We",
            "Weakness",
            COLOR_WEAKNESS,
            "Lose 1 power per charge.",
            st.weakness,
        ),
        (
            "Ex",
            "Expose",
            COLOR_EXPOSE,
            "Take 1 extra damage per hit per charge.",
            st.expose,
        ),
        (
            "De",
            "Decay",
            COLOR_DECAY,
            "Lose 1 HP per charge.",
            st.decay,
        ),
        (
            "Pe",
            "Petrify",
            COLOR_PETRIFY,
            "Next hit that wounds this unit also removes half its remaining HP, rounded down.",
            st.petrify,
        ),
        (
            "So",
            "Siphoned Out",
            COLOR_SIPHONED_OUT,
            "HP drained away by Siphon.",
            st.siphoned_out,
        ),
        (
            "Pl",
            "Plague",
            COLOR_PLAGUE,
            "At end of turn, old charges deal damage; dying with Plague summons a 1/4 Skeleton at the opposite front.",
            st.plague,
        ),
        (
            "Do",
            "Doom",
            COLOR_DOOM,
            "Ticks down at end of turn; expiring at 1 kills the bearer and summons a 10/10 Doomguard at caster's front.",
            st.doom,
        ),
        (
            "Fe",
            "Feast",
            COLOR_FEAST,
            "Prey mark: the next opposing ally striking this unit steals this much HP and carries the chain.",
            st.feast,
        ),
        (
            "Rb",
            "Rebirth",
            COLOR_REBIRTH,
            "Armed return: returns once at this HP upon death and carries the chain.",
            st.rebirth,
        ),
    ];
    entries
        .into_iter()
        .filter(|(_, _, _, _, count)| *count > 0)
        .map(|(code, name, srgb, description, count)| StatusTagInfo {
            code,
            name,
            srgb,
            description,
            count,
        })
        .collect()
}

pub struct TagSpec {
    pub label: String,
    pub value: String,
    pub color: Color32,
    pub value_color: Color32,
}

impl TagSpec {
    pub fn new(label: impl Into<String>, value: impl Into<String>, color: Color32) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            color,
            value_color: TAG_VALUE_INK,
        }
    }

    pub fn with_value_color(mut self, value_color: Color32) -> Self {
        self.value_color = value_color;
        self
    }
}

struct MeasuredTag {
    label_galley: std::sync::Arc<egui::Galley>,
    value_galley: std::sync::Arc<egui::Galley>,
    label_box_w: f32,
    size: egui::Vec2,
    pad_x: f32,
    val_pad_l: f32,
    rounding: CornerRadius,
}

fn measure_tag_inner(
    painter: &Painter,
    label: &str,
    value: &str,
    font_size: f32,
    label_color: Color32,
    value_color: Color32,
) -> MeasuredTag {
    let font = run_ui::font_bold(font_size);
    let label_galley = painter.layout_no_wrap(label.to_owned(), font.clone(), label_color);
    let value_galley = painter.layout_no_wrap(value.to_owned(), font, value_color);
    let pad_x = (font_size * 0.34).clamp(2.5, 5.0);
    let val_pad_l = (font_size * 0.36).clamp(3.0, 5.5);
    let val_pad_r = (font_size * 0.34).clamp(3.0, 5.0);
    let pad_y = (font_size * 0.14).clamp(1.0, 2.5);
    let label_box_w = label_galley.size().x + pad_x * 2.0;
    let value_box_w = value_galley.size().x + val_pad_l + val_pad_r;
    let h = label_galley.size().y.max(value_galley.size().y) + pad_y * 2.0;
    let r = (font_size * 0.34).clamp(3.0, 5.0).round() as u8;
    MeasuredTag {
        label_galley,
        value_galley,
        label_box_w,
        size: vec2(label_box_w + value_box_w, h),
        pad_x,
        val_pad_l,
        rounding: CornerRadius::same(r),
    }
}

pub fn measure_tag(painter: &Painter, label: &str, value: &str, font_size: f32) -> egui::Vec2 {
    measure_tag_inner(painter, label, value, font_size, TAG_DARK_INK, TAG_VALUE_INK).size
}

/// Paint a single 2025-style two-tone tag (`[label | value]`) with top-left at `min`.
#[allow(clippy::too_many_arguments)]
pub fn paint_tag_at(
    painter: &Painter,
    min: Pos2,
    label: &str,
    value: &str,
    color: Color32,
    value_color: Color32,
    font_size: f32,
    alpha: f32,
) -> Rect {
    let label_ink = with_alpha(TAG_DARK_INK, alpha);
    let value_ink = with_alpha(value_color, alpha);
    let m = measure_tag_inner(painter, label, value, font_size, label_ink, value_ink);
    let rect = Rect::from_min_size(min, m.size);
    let fill_col = with_alpha(color, alpha);
    let bg_col = with_alpha(TAG_BG, (alpha * 0.96).min(1.0));
    let stroke = Stroke::new(1.0, fill_col);

    // Outer dark pill with colored 1px border
    painter.rect(rect, m.rounding, bg_col, stroke, StrokeKind::Inside);

    // Left colored cap (same rounding, matching 2025 TagWidget::ui)
    let left_rect = Rect::from_min_max(rect.min, pos2(rect.min.x + m.label_box_w, rect.max.y));
    painter.rect(left_rect, m.rounding, fill_col, stroke, StrokeKind::Inside);

    // Bold dark label inside left cap
    let label_y = rect.center().y - m.label_galley.size().y * 0.5;
    painter.galley(
        pos2(rect.min.x + m.pad_x, label_y),
        m.label_galley,
        label_ink,
    );

    // Bold bright number inside right dark box
    let value_y = rect.center().y - m.value_galley.size().y * 0.5;
    painter.galley(
        pos2(rect.min.x + m.label_box_w + m.val_pad_l, value_y),
        m.value_galley,
        value_ink,
    );

    rect
}

/// Paint wrapped horizontal rows of 2025 status pills centered around `center_x`, starting at `top_y`.
/// Returns the bounding `Rect` of all painted tags (or `None` if `tags` is empty or `alpha <= 0.01`).
#[allow(clippy::too_many_arguments)]
pub fn paint_tag_rows_centered(
    painter: &Painter,
    center_x: f32,
    top_y: f32,
    max_width: f32,
    tags: &[TagSpec],
    font_size: f32,
    alpha: f32,
    clamp_x: (f32, f32),
) -> Option<Rect> {
    if tags.is_empty() || alpha <= 0.01 {
        return None;
    }
    let gap_x = (font_size * 0.30).clamp(2.5, 4.5);
    let gap_y = (font_size * 0.26).clamp(2.0, 4.0);
    let sizes: Vec<egui::Vec2> = tags
        .iter()
        .map(|t| measure_tag(painter, &t.label, &t.value, font_size))
        .collect();

    let mut rows: Vec<(Vec<usize>, f32, f32)> = Vec::new();
    for (idx, sz) in sizes.iter().enumerate() {
        let fits = rows.last().is_some_and(|(_, rw, _)| *rw + gap_x + sz.x <= max_width);
        if fits {
            let last = rows.last_mut().unwrap();
            last.0.push(idx);
            last.1 += gap_x + sz.x;
            last.2 = last.2.max(sz.y);
        } else {
            rows.push((vec![idx], sz.x, sz.y));
        }
    }

    let mut bounds: Option<Rect> = None;
    let mut y = top_y;
    for (indices, row_w, row_h) in rows {
        let mut x = (center_x - row_w * 0.5).clamp(clamp_x.0, (clamp_x.1 - row_w).max(clamp_x.0));
        for idx in indices {
            let t = &tags[idx];
            let r = paint_tag_at(
                painter,
                pos2(x, y),
                &t.label,
                &t.value,
                t.color,
                t.value_color,
                font_size,
                alpha,
            );
            bounds = Some(match bounds {
                Some(b) => b.union(r),
                None => r,
            });
            x += sizes[idx].x + gap_x;
        }
        y += row_h + gap_y;
    }
    bounds
}

/// Draw centered wrapped rows of 2025 stat/status tags inside an `egui::Ui` (unit cards).
pub fn ui_tag_rows_centered(ui: &mut Ui, tags: &[TagSpec], font_size: f32, max_width: f32) {
    if tags.is_empty() {
        return;
    }
    let gap_x = (font_size * 0.34).clamp(3.0, 5.0);
    let gap_y = (font_size * 0.28).clamp(2.5, 4.5);
    let sizes: Vec<egui::Vec2> = tags
        .iter()
        .map(|t| measure_tag(ui.painter(), &t.label, &t.value, font_size))
        .collect();

    let mut rows: Vec<(Vec<usize>, f32, f32)> = Vec::new();
    for (idx, sz) in sizes.iter().enumerate() {
        let fits = rows.last().is_some_and(|(_, rw, _)| *rw + gap_x + sz.x <= max_width);
        if fits {
            let last = rows.last_mut().unwrap();
            last.0.push(idx);
            last.1 += gap_x + sz.x;
            last.2 = last.2.max(sz.y);
        } else {
            rows.push((vec![idx], sz.x, sz.y));
        }
    }

    let total_h: f32 = rows.iter().map(|(_, _, h)| *h).sum::<f32>()
        + gap_y * rows.len().saturating_sub(1) as f32;
    let avail_w = max_width.max(rows.iter().map(|(_, w, _)| *w).fold(0.0_f32, f32::max));
    let (block_rect, _) = ui.allocate_exact_size(vec2(avail_w, total_h), egui::Sense::hover());

    let mut y = block_rect.top();
    for (indices, row_w, row_h) in rows {
        let mut x = block_rect.center().x - row_w * 0.5;
        for idx in indices {
            let t = &tags[idx];
            paint_tag_at(
                ui.painter(),
                pos2(x, y),
                &t.label,
                &t.value,
                t.color,
                t.value_color,
                font_size,
                1.0,
            );
            x += sizes[idx].x + gap_x;
        }
        y += row_h + gap_y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_14_statuses_have_unique_two_letter_codes_and_readable_fill_contrast() {
        let all = Status {
            strength: 1,
            weakness: 2,
            vitality: 3,
            decay: 4,
            shield: 5,
            expose: 6,
            blessing: 7,
            growth: 8,
            thorns: 9,
            petrify: 10,
            siphon_hp: 11,
            siphoned_out: 12,
            plague: 13,
            doom: 14,
            feast: 15,
            rebirth: 16,
        };
        let list = active_statuses(all);
        assert_eq!(list.len(), 16);
        let mut codes = HashSet::new();
        for item in &list {
            assert_eq!(item.code.chars().count(), 2, "{} code not 2 letters", item.name);
            assert!(codes.insert(item.code), "duplicate status code {}", item.code);
            let c = item.fill_color();
            let luma = 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
            assert!(
                luma >= 120.0,
                "status {} fill {:?} too dark for dark bold ink (luma={luma:.1})",
                item.name,
                c
            );
        }
    }
}
