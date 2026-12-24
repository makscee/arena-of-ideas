//! High-legibility battle floating text columns anchored to each unit's resting slot
//! (never moving with strike lunges or recoils):
//! - Damage & Heal: large bold outlined arcade numbers (`-2`, `+3`)
//! - Status deltas: 2025 two-tone solid-fill pills (`[Weakness | +2]`) matching under-unit status bars
//! - Ability casts: understated dark-backed `cast Name` badges with left accent bar (never confused with gains)
use super::*;
use crate::{
    run_ui::{font_bold, font_type},
    tag::{TAG_VALUE_INK, measure_tag, paint_tag_at, tag_fill_color},
};
use arena::{
    director::{COLOR_AMNESIA, COLOR_DAMAGE, COLOR_FATIGUE, COLOR_HEAL, COLOR_SHIELD, TextLook, text_srgb},
    tier_one::Slot,
    timeline::{ActiveText, TextKind},
};
use egui::{CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, TextFormat, text::LayoutJob, vec2};

const MUTED_TEXT: Color32 = Color32::from_rgb(168, 178, 192);
const CAST_BG: Color32 = Color32::from_rgb(14, 17, 22);
const CAST_BORDER: Color32 = Color32::from_rgb(72, 82, 96);
const NEG_VALUE: Color32 = Color32::from_rgb(255, 134, 128);

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge0 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn line_alpha(age: f32, kind: &TextKind, look: &TextLook, unit_visible: bool) -> f32 {
    if age < 0.0 || age >= look.lifetime {
        return 0.0;
    }
    // Impact numbers and absorbed indicators snap in immediately on contact so hits read at full brightness.
    let fade_in_dur = match kind {
        TextKind::Damage { .. }
        | TextKind::Heal { .. }
        | TextKind::Fatigue { .. }
        | TextKind::Absorbed { .. } => (look.fade_in * 0.30).min(0.05),
        _ => look.fade_in,
    };
    let fade_in = smoothstep(0.0, fade_in_dur, age);
    let fade_out = 1.0 - smoothstep(look.lifetime - look.fade_out, look.lifetime, age);
    let mut a = fade_in.min(fade_out).clamp(0.0, 1.0);
    if !unit_visible {
        a *= look.dead_alpha;
    }
    a
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn format_span(text: &str, font: FontId, color: Color32, alpha: f32, job: &mut LayoutJob) {
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font,
            color: with_alpha(color, alpha),
            ..Default::default()
        },
    );
}

enum VisualEntry {
    /// Big bold outlined impact number (`-2`, `+2`, `0`, `FATIGUE 1 -4`).
    BigNumber {
        prefix: Option<(String, Color32)>,
        number: String,
        color: Color32,
        prefix_size: f32,
        number_size: f32,
        size: egui::Vec2,
    },
    /// 2025 two-tone solid-fill pill (`[Weakness | +2]`, `[Amnesia | -1]`, `[+ Treant | 0/3]`).
    StatusTag {
        label: String,
        value: String,
        color: Color32,
        value_color: Color32,
        font_size: f32,
        size: egui::Vec2,
    },
    /// Quiet dark-backed cast/causal label (`cast Magic Missile` or `Ally Death -> Magic Missile 2 [LETHAL]`).
    CastBadge {
        galley: std::sync::Arc<egui::Galley>,
        accent: Color32,
        chip: Option<(std::sync::Arc<egui::Galley>, Color32)>,
        size: egui::Vec2,
    },
}

impl VisualEntry {
    fn size(&self) -> egui::Vec2 {
        match self {
            Self::BigNumber { size, .. }
            | Self::StatusTag { size, .. }
            | Self::CastBadge { size, .. } => *size,
        }
    }

    fn build(painter: &Painter, kind: &TextKind, base_size: f32, alpha: f32) -> Self {
        let dmg_size = (base_size * 1.62).clamp(16.0, 31.0);
        let tag_size = (base_size * 0.94).clamp(10.0, 14.5);
        let cast_size = (base_size * 0.88).clamp(9.5, 14.0);
        let small_size = (base_size * 0.78).clamp(9.0, 12.0);

        match kind {
            TextKind::Damage { amount: 0 } => {
                let text = "0".to_owned();
                let g = painter.layout_no_wrap(text.clone(), font_bold(dmg_size * 0.9), MUTED_TEXT);
                Self::BigNumber {
                    prefix: None,
                    number: text,
                    color: MUTED_TEXT,
                    prefix_size: small_size,
                    number_size: dmg_size * 0.9,
                    size: g.size() + vec2(6.0, 2.0),
                }
            }
            TextKind::Damage { amount } => {
                let text = format!("-{amount}");
                let col = rgb(COLOR_DAMAGE);
                let g = painter.layout_no_wrap(text.clone(), font_bold(dmg_size), col);
                Self::BigNumber {
                    prefix: None,
                    number: text,
                    color: col,
                    prefix_size: small_size,
                    number_size: dmg_size,
                    size: g.size() + vec2(6.0, 2.0),
                }
            }
            TextKind::Fatigue { level, amount } => {
                let pref = format!("FATIGUE {level} ");
                let pref_col = rgb(text_srgb(COLOR_FATIGUE));
                let num = format!("-{amount}");
                let num_col = rgb(COLOR_FATIGUE);
                let pg = painter.layout_no_wrap(pref.clone(), font_bold(small_size), pref_col);
                let ng = painter.layout_no_wrap(num.clone(), font_bold(dmg_size), num_col);
                Self::BigNumber {
                    prefix: Some((pref, pref_col)),
                    number: num,
                    color: num_col,
                    prefix_size: small_size,
                    number_size: dmg_size,
                    size: vec2(pg.size().x + ng.size().x + 6.0, ng.size().y.max(pg.size().y) + 2.0),
                }
            }
            TextKind::Heal { amount } => {
                let text = format!("+{amount}");
                let col = rgb(COLOR_HEAL);
                let g = painter.layout_no_wrap(text.clone(), font_bold(dmg_size), col);
                Self::BigNumber {
                    prefix: None,
                    number: text,
                    color: col,
                    prefix_size: small_size,
                    number_size: dmg_size,
                    size: g.size() + vec2(6.0, 2.0),
                }
            }
            TextKind::StatusDelta {
                name,
                delta,
                count,
                color,
                ..
            } => {
                let sign = if *delta >= 0 { "+" } else { "" };
                let value = if *count > 1 {
                    format!("{sign}{delta} x{count}")
                } else {
                    format!("{sign}{delta}")
                };
                let fill = tag_fill_color(*color);
                let value_color = if *delta < 0 { NEG_VALUE } else { TAG_VALUE_INK };
                let size = measure_tag(painter, name, &value, tag_size);
                Self::StatusTag {
                    label: (*name).to_owned(),
                    value,
                    color: fill,
                    value_color,
                    font_size: tag_size,
                    size,
                }
            }
            TextKind::AmnesiaClear { stripped } => {
                let value = if *stripped > 0 {
                    format!("-{stripped}")
                } else {
                    "clear".into()
                };
                let fill = tag_fill_color(COLOR_AMNESIA);
                let size = measure_tag(painter, "Amnesia", &value, tag_size);
                Self::StatusTag {
                    label: "Amnesia".into(),
                    value,
                    color: fill,
                    value_color: if *stripped > 0 { NEG_VALUE } else { MUTED_TEXT },
                    font_size: tag_size,
                    size,
                }
            }
            TextKind::Summon {
                name,
                power,
                health,
                color,
            } => {
                let label = format!("+ {name}");
                let value = format!("{power}/{health}");
                let fill = tag_fill_color(*color);
                let size = measure_tag(painter, &label, &value, tag_size);
                Self::StatusTag {
                    label,
                    value,
                    color: fill,
                    value_color: TAG_VALUE_INK,
                    font_size: tag_size,
                    size,
                }
            }
            TextKind::UseAbility { name, color } => {
                let mut job = LayoutJob::default();
                format_span("cast ", font_type(small_size), MUTED_TEXT, alpha * 0.90, &mut job);
                format_span(name, font_bold(cast_size), rgb(text_srgb(*color)), alpha, &mut job);
                let galley = painter.layout_job(job);
                let size = galley.size() + vec2(13.0, 5.0);
                Self::CastBadge {
                    galley,
                    accent: tag_fill_color(*color),
                    chip: None,
                    size,
                }
            }
            TextKind::ChainLink {
                cause,
                badge,
                color,
            } => {
                let mut job = LayoutJob::default();
                format_span(cause, font_bold(cast_size), rgb(text_srgb(*color)), alpha, &mut job);
                let galley = painter.layout_job(job);
                let accent = tag_fill_color(*color);
                let chip = badge.as_ref().map(|b| {
                    let chip_col = match b.as_str() {
                        "LETHAL" | "SACRIFICE" => Color32::from_rgb(0xFF, 0x62, 0x7A),
                        "SHIELDED" => Color32::from_rgb(0xF6, 0xC9, 0x4D),
                        "SKELETON" => Color32::from_rgb(0x88, 0xD6, 0x4E),
                        "REVIVED" => Color32::from_rgb(0xFF, 0xB2, 0x6B),
                        "SWAP" => Color32::from_rgb(0xB3, 0x8A, 0xFF),
                        "FEAST" => Color32::from_rgb(0xE8, 0x54, 0x4B),
                        _ => accent,
                    };
                    let cg = painter.layout_no_wrap(
                        b.clone(),
                        font_bold((small_size * 0.92).clamp(8.5, 11.0)),
                        with_alpha(Color32::from_rgb(0x0B, 0x0B, 0x0D), alpha),
                    );
                    (cg, chip_col)
                });
                let chip_w = chip.as_ref().map_or(0.0, |(cg, _)| cg.size().x + 12.0);
                let h = galley
                    .size()
                    .y
                    .max(chip.as_ref().map_or(0.0, |(cg, _)| cg.size().y + 2.0));
                let size = vec2(galley.size().x + chip_w + 13.0, h + 5.0);
                Self::CastBadge {
                    galley,
                    accent,
                    chip,
                    size,
                }
            }
            TextKind::Absorbed { amount, direct } => {
                let label = if *direct == 0 { "Shielded" } else { "Shield" };
                let value = format!("-{amount}");
                let fill = tag_fill_color(COLOR_SHIELD);
                let size = measure_tag(painter, label, &value, tag_size);
                Self::StatusTag {
                    label: label.to_owned(),
                    value,
                    color: fill,
                    value_color: TAG_VALUE_INK,
                    font_size: tag_size,
                    size,
                }
            }
            TextKind::EffectNoop { name, color } => {
                let mut job = LayoutJob::default();
                format_span(name, font_bold(cast_size), rgb(text_srgb(*color)), alpha * 0.80, &mut job);
                format_span(" · none", font_type(small_size), MUTED_TEXT, alpha * 0.78, &mut job);
                let galley = painter.layout_job(job);
                let size = galley.size() + vec2(12.0, 5.0);
                Self::CastBadge {
                    galley,
                    accent: MUTED_TEXT,
                    chip: None,
                    size,
                }
            }
        }
    }

    fn paint(self, painter: &Painter, rect: Rect, alpha: f32) {
        match self {
            Self::BigNumber {
                prefix,
                number,
                color,
                prefix_size,
                number_size,
                ..
            } => {
                let outline = (number_size * 0.095).clamp(1.2, 2.4);
                let shadow = with_alpha(Color32::from_rgb(5, 5, 8), (alpha * 0.96).min(1.0));
                let mut x = rect.left() + 3.0;
                if let Some((pref, pref_col)) = prefix {
                    let pf = font_bold(prefix_size);
                    let pg = painter.layout_no_wrap(pref.clone(), pf.clone(), with_alpha(pref_col, alpha));
                    let py = rect.center().y - pg.size().y * 0.5 + 1.0;
                    paint_outlined_text(painter, pos2(x, py), &pref, pf, with_alpha(pref_col, alpha), shadow, (outline * 0.8).max(1.0));
                    x += pg.size().x;
                }
                let nf = font_bold(number_size);
                let ng = painter.layout_no_wrap(number.clone(), nf.clone(), with_alpha(color, alpha));
                let ny = rect.center().y - ng.size().y * 0.5;
                paint_outlined_text(painter, pos2(x, ny), &number, nf, with_alpha(color, alpha), shadow, outline);
            }
            Self::StatusTag {
                label,
                value,
                color,
                value_color,
                font_size,
                ..
            } => {
                paint_tag_at(
                    painter,
                    rect.min,
                    &label,
                    &value,
                    color,
                    value_color,
                    font_size,
                    alpha,
                );
            }
            Self::CastBadge {
                galley,
                accent,
                chip,
                ..
            } => {
                let r = CornerRadius::same(4);
                painter.rect(
                    rect,
                    r,
                    with_alpha(CAST_BG, (alpha * 0.90).min(1.0)),
                    Stroke::new(1.0, with_alpha(CAST_BORDER, (alpha * 0.84).min(1.0))),
                    StrokeKind::Inside,
                );
                // Crisp 2.5px left accent strip so cast/causal badge carries ability color cleanly.
                let bar = Rect::from_min_max(
                    pos2(rect.left() + 1.0, rect.top() + 2.0),
                    pos2(rect.left() + 3.5, rect.bottom() - 2.0),
                );
                painter.rect_filled(bar, CornerRadius::same(1), with_alpha(accent, alpha * 0.94));
                let ty = rect.center().y - galley.size().y * 0.5;
                let text_end_x = rect.left() + 7.5 + galley.size().x;
                painter.galley(pos2(rect.left() + 7.5, ty), galley, Color32::WHITE);
                if let Some((cg, chip_col)) = chip {
                    let chip_rect = Rect::from_min_size(
                        pos2(text_end_x + 5.0, rect.center().y - (cg.size().y + 2.0) * 0.5),
                        vec2(cg.size().x + 6.0, cg.size().y + 2.0),
                    );
                    painter.rect_filled(
                        chip_rect,
                        CornerRadius::same(3),
                        with_alpha(chip_col, alpha * 0.95),
                    );
                    painter.galley(
                        pos2(chip_rect.left() + 3.0, chip_rect.center().y - cg.size().y * 0.5),
                        cg,
                        Color32::WHITE,
                    );
                }
            }
        }
    }
}

fn paint_outlined_text(
    painter: &Painter,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    outline_color: Color32,
    offset: f32,
) {
    let diag = offset * 0.72;
    for (dx, dy) in [
        (-offset, 0.0),
        (offset, 0.0),
        (0.0, -offset),
        (0.0, offset),
        (-diag, -diag),
        (diag, -diag),
        (-diag, diag),
        (diag, diag),
        (0.0, offset * 1.35),
    ] {
        let g = painter.layout_no_wrap(text.to_owned(), font.clone(), outline_color);
        painter.galley(pos + vec2(dx, dy), g, outline_color);
    }
    let g = painter.layout_no_wrap(text.to_owned(), font, color);
    painter.galley(pos, g, color);
}

struct PlacedLine {
    slot: Slot,
    at: Pos2,
    visible: bool,
    item: ActiveText,
}

fn draw_columns(
    painter: &Painter,
    lines: Vec<PlacedLine>,
    field: &Field,
    stage: Vec2,
    header: f32,
    look: &TextLook,
    mut occupied: Vec<Rect>,
) {
    if lines.is_empty() {
        return;
    }
    let radius = field.radius();
    let seek_top = Controls::new(stage).seek_top;
    let base_size = (radius * look.font_scale).clamp(11.0, 17.0);

    // Group by (unit slot, quantized resting X) so each resting position owns its own
    // stable rising column: old texts from before a StepUp stay put while new texts spawn
    // cleanly at the unit's new resting rank.
    let mut by_slot: Vec<(Slot, i32, Pos2, bool, Vec<ActiveText>)> = Vec::new();
    for line in lines {
        let x_bucket = (line.at.x * 0.1).round() as i32;
        if let Some(entry) = by_slot
            .iter_mut()
            .find(|(s, xb, _, _, _)| *s == line.slot && *xb == x_bucket)
        {
            entry.4.push(line.item);
        } else {
            by_slot.push((line.slot, x_bucket, line.at, line.visible, vec![line.item]));
        }
    }
    by_slot.sort_by(|a, b| a.2.x.total_cmp(&b.2.x));
    let kind_priority = |k: &TextKind| -> u8 {
        match k {
            TextKind::Damage { .. }
            | TextKind::Fatigue { .. }
            | TextKind::Heal { .. }
            | TextKind::Absorbed { .. } => 0,
            TextKind::Summon { .. } => 1,
            TextKind::StatusDelta { .. }
            | TextKind::AmnesiaClear { .. }
            | TextKind::EffectNoop { .. } => 2,
            TextKind::ChainLink { .. } | TextKind::UseAbility { .. } => 3,
        }
    };
    for (_, _, _, _, items) in &mut by_slot {
        items.sort_by(|a, b| {
            a.age
                .total_cmp(&b.age)
                .then_with(|| kind_priority(&a.kind).cmp(&kind_priority(&b.kind)))
        });
    }

    let max_depth = by_slot.iter().map(|(_, _, _, _, v)| v.len()).max().unwrap_or(0);
    for depth in 0..max_depth {
        for &(_, _, at, visible, ref items) in &by_slot {
            let Some(item) = items.get(depth) else {
                continue;
            };
            let alpha = line_alpha(item.age, &item.kind, look, visible);
            if alpha <= 0.01 {
                continue;
            }
            let entry = VisualEntry::build(painter, &item.kind, base_size, alpha);
            let size = entry.size();
            let x = (at.x - size.x * 0.5).clamp(4.0, (stage.x - size.x - 4.0).max(4.0));

            // On stacked phone layouts, grow the lower team's column downward outside incoming curves.
            let below = field.is_stacked() && at.y > field.center().y;
            let y = if below {
                at.y + radius * 1.48
            } else {
                (at.y - radius * 1.60 - size.y).max(header + 3.0)
            };
            let step = if below { size.y + 4.0 } else { -(size.y + 4.0) };
            let mut rect = Rect::from_min_size(pos2(x, y), size);
            let pad = vec2(6.0, 2.5);
            while occupied
                .iter()
                .any(|other| other.expand2(pad).intersects(rect))
            {
                rect = rect.translate(vec2(0.0, step));
            }
            if rect.top() < header + 2.0 || rect.bottom() > seek_top - 2.0 {
                continue;
            }
            occupied.push(rect);
            entry.paint(painter, rect, alpha);
        }
    }
}

pub(super) fn paint(
    painter: &Painter,
    field: &Field,
    duel: &Duel,
    tuning: &StrikeTuning,
    header: f32,
    stage: Vec2,
    mut occupied: Vec<Rect>,
) {
    let texts = duel.active_texts(tuning);
    if texts.is_empty() {
        return;
    }

    // Anchor every floating battle text to its unit's resting slot rank at spawn_t,
    // so front-unit strike lunges/recoils and step-ups never shake or collide texts!
    let placed: Vec<PlacedLine> = texts
        .into_iter()
        .map(|item| {
            let rank = duel.unit_rank_at(item.slot, item.spawn_t, tuning);
            let anchor = field.rank_pos(item.slot.0, rank);
            let visible = duel
                .unit_sample(item.slot.0, item.slot.1, field.counts, tuning)
                .visible;
            PlacedLine {
                slot: item.slot,
                at: pos2(anchor.x, anchor.y),
                visible,
                item,
            }
        })
        .collect();

    if field.is_stacked() {
        let r = field.radius();
        for side in 0..2 {
            let total = duel.slot_count(side, field.counts[side], tuning);
            for slot in 0..total {
                let sample = duel.unit_sample(side, slot, field.counts, tuning);
                if sample.visible {
                    let p = field.slot_anchor(Slot(side, slot), duel, tuning);
                    occupied.push(Rect::from_center_size(
                        pos2(p.x, p.y),
                        egui::Vec2::splat(2.45 * r),
                    ));
                }
            }
        }
    }

    draw_columns(
        painter,
        placed,
        field,
        stage,
        header,
        &duel.config.text,
        occupied,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_screen_places_lower_damage_outside_the_missile_path() {
        let stage = Vec2::new(390., 720.);
        let field = Field::new(stage, &Lineup([3, 3]));
        assert!(field.is_stacked());
        let at = pos2(120., 422.);
        let context = egui::Context::default();
        let look = TextLook {
            lifetime: 3.2,
            fade_in: 0.18,
            fade_out: 0.45,
            dead_alpha: 0.48,
            font_scale: 0.34,
        };
        let frame = context.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let lines = vec![PlacedLine {
                slot: Slot(1, 0),
                at,
                visible: true,
                item: ActiveText {
                    slot: Slot(1, 0),
                    spawn_t: 0.0,
                    age: 0.25,
                    kind: TextKind::Damage { amount: 2 },
                },
            }];
            draw_columns(
                &painter,
                lines,
                &field,
                stage,
                Controls::new(stage).header_bottom(),
                &look,
                vec![],
            );
        });
        let text = frame
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t),
                _ => None,
            })
            .expect("visible damage");
        assert!(text.pos.y > at.y + field.radius());
        assert!(text.pos.y + text.galley.size().y < Controls::new(stage).seek_top);
    }

    #[test]
    fn dead_unit_text_remains_softly_readable() {
        let look = TextLook {
            lifetime: 3.2,
            fade_in: 0.18,
            fade_out: 0.45,
            dead_alpha: 0.48,
            font_scale: 0.34,
        };
        let kind = TextKind::Damage { amount: 2 };
        let alive = line_alpha(0.5, &kind, &look, true);
        let dead = line_alpha(0.5, &kind, &look, false);
        assert!(alive > 0.95);
        assert!((dead - alive * look.dead_alpha).abs() < 0.02);
        assert!(dead > 0.35);
        // Impact damage snaps to full brightness by 0.05s.
        assert!(line_alpha(0.05, &kind, &look, true) > 0.98);
    }

    #[test]
    fn strike_damage_texts_stay_at_resting_slot_during_lunge_and_recoil() {
        let tuning = StrikeTuning::default();
        let stage = Vec2::new(960., 600.);
        let mut duel = Duel::default();
        duel.replay_with_tuning([1, 1], &tuning);
        let field = Field::new(stage, &Lineup([1, 1]));

        // Sample during hitstop (right after contact) and during recoil: text anchor stays identical!
        let contact = tuning.spec().contact_time() + 0.02;
        let recoil = tuning.spec().hitstop_end() + 0.04;

        duel.seek_time(contact, &tuning, [1, 1]);
        let texts_hit = duel.active_texts(&tuning);
        assert!(!texts_hit.is_empty(), "strike damage texts active at contact");
        let left_hit = texts_hit.iter().find(|t| t.slot == Slot(0, 0)).unwrap();
        let rank_hit = duel.unit_rank_at(left_hit.slot, left_hit.spawn_t, &tuning);
        let anchor_hit = field.rank_pos(0, rank_hit);

        duel.seek_time(recoil, &tuning, [1, 1]);
        let texts_rec = duel.active_texts(&tuning);
        let left_rec = texts_rec.iter().find(|t| t.slot == Slot(0, 0)).unwrap();
        let rank_rec = duel.unit_rank_at(left_rec.slot, left_rec.spawn_t, &tuning);
        let anchor_rec = field.rank_pos(0, rank_rec);

        assert!((anchor_hit.x - anchor_rec.x).abs() < 0.001);
        assert!((anchor_hit.x - field.rank_pos(0, 0.0).x).abs() < 0.001);
    }
}
