//! High-legibility battle floating text columns anchored to each unit's resting slot.
//! Delegates rendering to shared `arena::battle_fx_draw`.
use super::*;
#[cfg(test)]
use arena::{
    battle_fx_draw::line_alpha,
    director::TextLook,
    timeline::{ActiveText, TextKind},
};
use arena::{
    battle_fx_draw::{PlacedLine, draw_columns},
    tier_one::Slot,
};
use egui::{Painter, Rect};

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
        &field.0,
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
        assert!(
            !texts_hit.is_empty(),
            "strike damage texts active at contact"
        );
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
