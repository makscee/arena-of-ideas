use super::*;
use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput, Shape};

fn frame(case: &str, beat: usize, w: f32, h: f32, log: bool) -> (Probe, Vec<(String, Color32)>) {
    let mut s = Session::new(case, "");
    s.battle_time = s.battle.beat_focus_time(beat);
    if log {
        open_inspect(&mut s, InspectTarget::Log, true);
    }
    let ctx = Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
    let raw = RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let _ = ctx.run(raw.clone(), theme::ensure_fonts);
    let mut p = Probe::default();
    let out = ctx.run(raw, |ctx| {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            p = Probe::default();
            p.push_panel(screen);
            show_battle(ui, &mut s, &mut p, screen);
        });
    });
    let lines = out
        .shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            Shape::Text(t) => Some((
                t.galley.text().to_owned(),
                t.override_text_color.unwrap_or(t.fallback_color),
            )),
            _ => None,
        })
        .collect();
    (p, lines)
}

#[test]
fn chips_follow_trickster_in_the_top_row() {
    let (p, _) = frame("record-sources", 3, 390., 720., false);
    let cx = p.controls.iter().find(|c| c.0 == "unit-1").unwrap().1;
    let xs: Vec<_> = p
        .controls
        .iter()
        .filter(|c| c.0.starts_with("status-"))
        .map(|c| c.1)
        .collect();
    assert_eq!(xs.len(), 2);
    assert!(xs.iter().all(|x| (x - cx).abs() < 4.), "{xs:?} vs {cx}");
}

#[test]
fn protector_is_complete_or_a_trigger() {
    for (w, h) in [(320., 568.), (390., 720.)] {
        let (p, _) = frame("crowd", 1, w, h, false);
        let i = p
            .controls
            .iter()
            .filter(|(k, ..)| {
                k.starts_with("unit-graph-") || k.starts_with("status-") || k.starts_with("spent-")
            })
            .position(|(k, ..)| k == "unit-graph-51")
            .unwrap();
        assert!(
            matches!(p.resting_graphs[i].nodes, 1 | 6),
            "{w} {}",
            p.resting_graphs[i].nodes
        );
    }
}

#[test]
fn log_names_sides_statuses_and_overkill() {
    let f = Fixture::scenario(true);
    let hit = &f.beats()[1].waves[0][6];
    assert!(
        log::change(&f, 1, hit).contains("overkill"),
        "{}",
        log::change(&f, 1, hit)
    );
    let shield = Fixture::load();
    let block = shield.beats()[3].waves[0]
        .iter()
        .find(|e| !e.consumed.is_empty())
        .unwrap();
    assert!(log::change(&shield, 3, block).contains("blocked"));
    for (w, h) in [(375., 667.), (960., 600.)] {
        let (_, lines) = frame("crowd", 1, w, h, true);
        let text = lines
            .into_iter()
            .map(|(s, _)| s)
            .collect::<Vec<_>>()
            .join(" ");
        for word in ["Ally Wizard #3", "Enemy Wizard #14", "Shield #1", "Scroll"] {
            assert!(text.contains(word), "{word}: {text}");
        }
    }
}

#[test]
fn captions_clear_circles_and_use_the_source_house() {
    let (p, _) = frame("block", 4, 320., 568., false);
    let (_, x, y, r) = p.exchange.iter().find(|(k, ..)| k == "heal").unwrap();
    let (_, l, t, b, d, ..) = p.text_rects.iter().find(|(k, ..)| k == "Heal 1").unwrap();
    let gap = Rect::from_min_max(pos2(*l, *t), pos2(*b, *d)).distance_to_pos(pos2(*x, *y)) - r;
    assert!(gap >= 4., "Heal {gap}");
    for (w, h) in [(320., 568.), (390., 720.)] {
        let (p, lines) = frame("record-sources", 3, w, h, false);
        let (_, x, y, _) = p.exchange.iter().find(|(k, ..)| k == "heal").unwrap();
        for word in ["on block", "Heal 3"] {
            assert!(
                p.text_rects.iter().any(|(s, l, t, r, _, ..)| s == word
                    && ((l + r) * 0.5 - x).abs() < 1.
                    && ((*t > *y) == (word == "Heal 3"))),
                "{w} {word} @ {x}/{y}: {:?}",
                p.text_rects
                    .iter()
                    .map(|(s, l, t, r, _, ..)| (s, (l + r) * 0.5, t))
                    .collect::<Vec<_>>()
            );
        }
        assert!(
            lines
                .iter()
                .any(|(word, c)| word == "on block" && *c == theme::key_ink("shield"))
        );
    }
}

#[test]
fn tokens_use_the_existing_animated_expressions() {
    let mut shaders = bevy::prelude::Assets::default();
    for (name, key) in [("Treant", "summon"), ("Skeleton", "plague")] {
        let index = arena::spirit_render::ensure_tinted_hero_shader(
            &mut shaders,
            name,
            Some(theme::house_rgb(key)),
        )
        .expect("missing token shader");
        let shader = shaders
            .get(arena::spirit_render::battle_shader_handle(index).id())
            .unwrap();
        assert!(shader.source.as_str().contains("fn hero_form"));
    }
}

#[test]
fn missile_inspection_clears_the_entire_exchange_caption() {
    let mut s = Session::new("record-sources", "");
    s.battle_time = s.battle.beat_focus_time(3);
    let cast = s.battle.actions[3]
        .casts
        .iter()
        .find(|c| c.nodes.iter().any(|id| s.f.node(*id).key == "shot"))
        .unwrap();
    let target = InspectTarget::Cast(cast.actor, cast.source);
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), theme::ensure_fonts);

    for w in [
        800.,
        810.,
        820.,
        960.,
        tokens::wide_layout(),
        700.,
        750.,
        780.,
        790.,
    ] {
        let (p, _) = frame("record-sources", 3, w, 600., false);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, 600.));
        open_inspect(&mut s, target, true);
        s.inspection.key = Some("shot".into());
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    let mut overlay = Probe::default();
                    overlay.push_panel(screen);
                    show_battle(ui, &mut s, &mut overlay, screen);
                    assert!(overlay.graphs.iter().any(|g| g.nodes == 2));
                });
            },
        );
        let card = s.battle_inspect_rect.unwrap();
        assert!(p.text_rects.iter().any(|(t, ..)| t == "Expose 1"));
        for (_, rect) in &p.cast_labels {
            assert!(
                !rect.expand(2.).intersects(card),
                "{w} caption {rect:?} under {card:?}"
            );
        }
    }
}

#[test]
fn recorded_shield_inspection_keeps_the_recipient_and_impacts_visible() {
    let mut failures = Vec::new();
    for w in [800., 960., 640., 820., 1024.] {
        for beat in [4, 5] {
            let case = "record-shield-counter";
            let (field, _) = frame(case, beat, w, 600., false);
            let mut s = Session::new(case, "");
            s.battle_time = s.battle.beat_focus_time(beat);
            let c = &s.battle.actions[beat].casts[0];
            let target = InspectTarget::Cast(c.actor, c.source);
            let graph = c.graph(&s.f, &s.battle, beat);
            let nodes = graph.nodes.len();
            let ctx = Context::default();
            let _ = ctx.run(RawInput::default(), theme::ensure_fonts);
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, 600.));
            open_inspect(&mut s, target, true);
            s.inspection.key = Some("shot".into());
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        let mut overlay = Probe::default();
                        overlay.push_panel(screen);
                        show_battle(ui, &mut s, &mut overlay, screen);
                        assert!(
                            overlay.graphs.iter().any(|g| g.nodes == nodes),
                            "{w} {beat} {nodes} {:?}",
                            overlay.graphs
                        );
                    });
                },
            );
            let card = s.battle_inspect_rect.unwrap();
            assert!(field.controls.iter().any(|c| c.0 == "unit-16"));
            let mark = if beat == 4 { "status-3" } else { "spent-3" };
            assert!(
                field.controls.iter().any(|c| c.0 == mark),
                "{w} missing {mark}"
            );
            for (_, rect) in &field.cast_labels {
                assert!(
                    !card.intersects(*rect),
                    "{w} {beat} {rect:?} under {card:?}"
                );
            }
            for &(x, y, r) in &field.orbs {
                assert!(
                    card.distance_to_pos(pos2(x, y)) > r,
                    "{w} {beat} orb behind {card:?}"
                );
            }
            for (id, l, t, r, b) in &field.control_rects {
                if (id.starts_with("unit-")
                    || id.starts_with("status-")
                    || id.starts_with("spent-"))
                    && card.intersects(Rect::from_min_max(pos2(*l, *t), pos2(*r, *b)))
                {
                    failures.push((w, beat, id.clone()));
                }
            }
            for (_, label, x, y, r) in &field.numbers {
                if card.distance_to_pos(pos2(*x, *y)) <= *r {
                    failures.push((w, beat, label.clone()));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
