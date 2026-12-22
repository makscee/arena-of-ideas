//! Faithful 2024 `TextColumn` rich battle labels over units.
//! Proportional multi-span typography (`use Ability`, `-2`, `Strength +1 (2)`),
//! stable chronological stacking per unit, horizontal collision avoidance, and
//! clean dimming over dissolved units.
use super::*;
use arena::{
    director::{COLOR_AMNESIA, COLOR_DAMAGE, COLOR_FATIGUE, COLOR_HEAL, TextLook, text_srgb},
    tier_one::Slot,
    timeline::{ActiveText, TextKind},
};
use egui::{Painter, Pos2, TextFormat, text::LayoutJob};

const MUTED_TEXT: Color32 = Color32::from_rgb(176, 186, 200);
const BRIGHT_TEXT: Color32 = Color32::from_rgb(240, 244, 250);

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge0 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn line_alpha(age: f32, look: &TextLook, unit_visible: bool) -> f32 {
    if age < 0.0 || age >= look.lifetime {
        return 0.0;
    }
    let fade_in = smoothstep(0.0, look.fade_in, age);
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

fn build_job(kind: &TextKind, base_size: f32, alpha: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let regular = FontId::proportional(base_size);
    let small = FontId::proportional((base_size * 0.88).max(10.0));
    let dmg_font = FontId::proportional((base_size * 1.16).clamp(13.0, 22.0));

    match kind {
        TextKind::UseAbility { name, color } => {
            format_span("use ", small, MUTED_TEXT, alpha * 0.85, &mut job);
            format_span(name, regular, rgb(text_srgb(*color)), alpha, &mut job);
        }
        TextKind::Damage { amount: 0 } => {
            format_span("0", dmg_font, MUTED_TEXT, alpha, &mut job);
        }
        TextKind::Damage { amount } => {
            format_span(
                &format!("-{amount}"),
                dmg_font,
                rgb(COLOR_DAMAGE),
                alpha,
                &mut job,
            );
        }
        TextKind::Fatigue { level, amount } => {
            format_span(
                &format!("Fatigue {level} "),
                small,
                rgb(text_srgb(COLOR_FATIGUE)),
                alpha * 0.92,
                &mut job,
            );
            format_span(
                &format!("-{amount}"),
                dmg_font,
                rgb(COLOR_FATIGUE),
                alpha,
                &mut job,
            );
        }
        TextKind::Heal { amount } => {
            format_span(
                &format!("+{amount}"),
                dmg_font,
                rgb(COLOR_HEAL),
                alpha,
                &mut job,
            );
        }
        TextKind::StatusDelta {
            name,
            delta,
            total,
            count,
            color,
        } => {
            format_span(name, regular.clone(), rgb(text_srgb(*color)), alpha, &mut job);
            let sign = if *delta >= 0 { "+" } else { "" };
            format_span(
                &format!(" {sign}{delta}"),
                regular,
                BRIGHT_TEXT,
                alpha,
                &mut job,
            );
            if *count > 1 {
                format_span(
                    &format!(" ×{count}"),
                    small.clone(),
                    rgb(text_srgb(*color)),
                    alpha * 0.92,
                    &mut job,
                );
            }
            if *total > 0 && (*delta < 0 || *total != *delta as u16) {
                format_span(
                    &format!(" ({total})"),
                    small,
                    MUTED_TEXT,
                    alpha * 0.82,
                    &mut job,
                );
            }
        }
        TextKind::AmnesiaClear { stripped } => {
            format_span(
                "Amnesia",
                regular,
                rgb(text_srgb(COLOR_AMNESIA)),
                alpha,
                &mut job,
            );
            let suffix = if *stripped > 0 {
                format!(" -{stripped}")
            } else {
                " · clear".into()
            };
            format_span(&suffix, small, MUTED_TEXT, alpha * 0.85, &mut job);
        }
        TextKind::Summon {
            name,
            power,
            health,
            color,
        } => {
            format_span(
                &format!("{name} "),
                regular,
                rgb(text_srgb(*color)),
                alpha,
                &mut job,
            );
            format_span(
                &format!("{power}/{health}"),
                small,
                BRIGHT_TEXT,
                alpha,
                &mut job,
            );
        }
        TextKind::EffectNoop { name, color } => {
            format_span(name, regular, rgb(text_srgb(*color)), alpha, &mut job);
            format_span(" · none", small, MUTED_TEXT, alpha * 0.85, &mut job);
        }
    }
    job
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
    mut occupied: Vec<egui::Rect>,
) {
    if lines.is_empty() {
        return;
    }
    let radius = field.radius();
    let seek_top = Controls::new(stage).seek_top;
    let base_size = (radius * look.font_scale).clamp(10.0, 17.5);

    // Group by unit slot so each unit owns a stable rising column (newest at bottom,
    // older entries gently pushed upward just like 2024 `text_column.rs`), sorted left-to-right.
    let mut by_slot: Vec<(Slot, Pos2, bool, Vec<ActiveText>)> = Vec::new();
    for line in lines {
        if let Some(entry) = by_slot.iter_mut().find(|(s, _, _, _)| *s == line.slot) {
            entry.3.push(line.item);
        } else {
            by_slot.push((line.slot, line.at, line.visible, vec![line.item]));
        }
    }
    by_slot.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let kind_priority = |k: &TextKind| -> u8 {
        match k {
            TextKind::Damage { .. } | TextKind::Fatigue { .. } | TextKind::Heal { .. } => 0,
            TextKind::Summon { .. } => 1,
            TextKind::StatusDelta { .. }
            | TextKind::AmnesiaClear { .. }
            | TextKind::EffectNoop { .. } => 2,
            TextKind::UseAbility { .. } => 3,
        }
    };
    for (_, _, _, items) in &mut by_slot {
        // Newest first (smallest age closest to unit; older lines stack outward),
        // with deterministic priority when multiple fused effects land together.
        items.sort_by(|a, b| {
            a.age
                .total_cmp(&b.age)
                .then_with(|| kind_priority(&a.kind).cmp(&kind_priority(&b.kind)))
        });
    }

    // Interleave row by row across columns (just like 2024 `text_column.rs`) so
    // horizontal collision bumps only conflicting entries rather than starving neighbors.
    let max_depth = by_slot.iter().map(|(_, _, _, v)| v.len()).max().unwrap_or(0);
    for depth in 0..max_depth {
        for &(_, at, visible, ref items) in &by_slot {
            let Some(item) = items.get(depth) else {
                continue;
            };
            let alpha = line_alpha(item.age, look, visible);
            if alpha <= 0.01 {
                continue;
            }
            let job = build_job(&item.kind, base_size, alpha);
            let galley = painter.layout_job(job);
            let size = galley.size();
            let x = (at.x - size.x * 0.5).clamp(4.0, (stage.x - size.x - 4.0).max(4.0));

            // On stacked phone layouts, grow the lower team's column downward outside incoming curves.
            let below = field.is_stacked() && at.y > field.center().y;
            let y = if below {
                at.y + radius * 1.48
            } else {
                (at.y - radius * 1.62 - size.y).max(header + 3.0)
            };
            let step = if below { size.y + 3.0 } else { -(size.y + 3.0) };
            let mut rect = egui::Rect::from_min_size(pos2(x, y), size);
            let pad = egui::vec2(6.0, 2.0);
            while occupied
                .iter()
                .any(|other| other.expand2(pad).intersects(rect))
            {
                rect = rect.translate(egui::vec2(0.0, step));
            }
            if rect.top() < header + 2.0 || rect.bottom() > seek_top - 2.0 {
                continue;
            }
            occupied.push(rect);
            // Subtle dark halo behind text for crisp legibility whenever an arch passes near.
            painter.rect_filled(
                rect.expand2(egui::vec2(4.0, 1.5)),
                3.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, (alpha * 155.0).round() as u8),
            );
            painter.galley(rect.min, galley, Color32::WHITE);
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
) {
    let texts = duel.active_texts(tuning);
    if texts.is_empty() {
        return;
    }

    let placed: Vec<PlacedLine> = texts
        .into_iter()
        .map(|item| {
            let anchor = field.slot_anchor(item.slot, duel, tuning);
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

    let mut occupied = Vec::new();
    if field.is_stacked() {
        let r = field.radius();
        for side in 0..2 {
            let total = duel.slot_count(side, field.counts[side], tuning);
            for slot in 0..total {
                let sample = duel.unit_sample(side, slot, field.counts, tuning);
                if sample.visible {
                    let p = field.slot_anchor(Slot(side, slot), duel, tuning);
                    occupied.push(egui::Rect::from_center_size(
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
        assert_eq!(line_alpha(-0.05, &look, true), 0.0);
        assert!((line_alpha(0.5, &look, true) - 1.0).abs() < 1e-4);
        assert!((line_alpha(0.5, &look, false) - 0.48).abs() < 1e-4);
        assert_eq!(line_alpha(3.25, &look, true), 0.0);
    }
}
