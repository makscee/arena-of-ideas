//! Transient annotations for the recorded battle. Positions come from the
//! current poses, so stepping back to contact also moves the badges back.
use super::*;

fn ink(hex: &str) -> Color32 {
    Color32::from_hex(hex).expect("review colour")
}

pub(super) fn paint_battle_hp_numbers(
    ui: &Ui,
    s: &Session,
    probe: &mut Probe,
    units: &[(SourceId, Pos2, f32)],
) {
    let engine = &s.battle;
    let cfg = &engine.settings;
    let now = s.battle_time;
    for &(sid, center, radius) in units {
        let slot = slot_for_source(sid);
        let visible: Vec<_> = engine
            .timeline
            .texts
            .iter()
            .filter_map(|text| {
                if text.slot != slot {
                    return None;
                }
                let start = engine.clock.presentation(text.spawn_t);
                let end = engine
                    .clock
                    .beats
                    .iter()
                    .find(|beat| beat.start <= start && start < beat.end)
                    .map(|beat| match beat.kind {
                        BeatKind::StrikeContact => engine
                            .clock
                            .beats
                            .iter()
                            .find(|b| b.round == beat.round && b.kind == BeatKind::StrikeRecoil)
                            .map_or(beat.end, |b| b.end),
                        _ => beat.end,
                    })?;
                (start <= now && now < end).then_some((text, now - start, end - now))
            })
            .collect();
        for (i, (text, age, left)) in visible.iter().enumerate() {
            let (label, bg, fg, heal) = match text.kind {
                TextKind::Damage { amount } => (
                    format!("−{amount}"),
                    theme::rgb(arena_core::director::COLOR_DAMAGE),
                    Color32::WHITE,
                    false,
                ),
                TextKind::Heal { amount } => (
                    format!("+{amount}"),
                    theme::rgb(arena_core::director::COLOR_HEAL),
                    ink(&cfg.number_ink),
                    true,
                ),
                _ => continue,
            };
            let alpha = (left / cfg.fade).min(1.);
            let scale = if s.reduced_motion {
                1.
            } else {
                let u = (age / cfg.punch).min(1.) - 1.;
                1. + 2.7 * u * u * u + 1.7 * u * u
            };
            let size = radius.max(26.) * cfg.number_scale;
            let p = center + vec2((i as f32 - (visible.len() - 1) as f32 * 0.5) * size, 0.);
            let r = size * 0.5 * scale.max(0.65);
            let fill = theme::with_alpha(bg, alpha);
            if heal {
                ui.painter().circle_filled(p, r, fill);
            } else {
                // Build a concave star as a fan so the valleys stay crisp.
                let mut mesh = bevy_egui::egui::Mesh::default();
                mesh.colored_vertex(p, fill);
                for j in 0..24 {
                    let a = std::f32::consts::TAU * j as f32 / 24.;
                    mesh.colored_vertex(
                        p + Vec2::angled(a) * r * if j % 2 == 0 { 1.16 } else { 0.87 },
                        fill,
                    );
                    mesh.add_triangle(0, j + 1, (j + 1) % 24 + 1);
                }
                ui.painter().add(Shape::mesh(mesh));
            }
            ui.painter().text(
                p,
                Align2::CENTER_CENTER,
                &label,
                theme::font_bold(r * 1.04),
                theme::with_alpha(fg, alpha),
            );
            probe.numbers.push((sid.0, label, p.x, p.y, r));
        }
    }
}

pub(super) fn paint_exchange(
    ui: &Ui,
    probe: &mut Probe,
    s: &mut Session,
    m: &BattleMoment,
    area: Rect,
) {
    let cfg = &s.battle.settings;
    let graph = &s.f.build;
    let mut spec = GraphSpec::full(graph);
    spec.active = &m.active;
    spec.quiet_edges = &m.blocking;
    spec.history = Some((&m.fired, ink(&cfg.waiting)));
    spec.show_words = false;
    spec.edge_captions = false;
    let mut layout = graph::layout_graph(area, &spec);
    let r = cfg.graph_radius.min((area.height() / 10.).max(12.));
    let step = vec2(
        cfg.graph_pitch
            .min(area.width() * if area.width() < 360. { 0.305 } else { 0.32 }),
        cfg.graph_rise
            .min((area.height() - 2. * r - 18.) * 0.5)
            .max(3. * r),
    );
    layout.step = step;
    layout.radius = r;
    layout.origin = area.center() - step;
    layout.min_grid = vec2(0., -1.);
    let start = probe.node_circles.len();
    graph::paint_graph_with_layout(ui, probe, &mut s.assets, area, &spec, layout);
    probe.exchange = probe.node_circles[start..].to_vec();
    let font = theme::font_bold(cfg.label_size.min(step.x / 8.));
    for (index, n) in graph.nodes.iter().enumerate() {
        let (_, x, y, _) = probe.exchange[index];
        let at = pos2(x, y);
        let color = if m.active.contains(&n.id) || m.fired.contains(&n.id) {
            theme::key_ink(&n.key)
        } else {
            ink(&cfg.waiting)
        };
        let name = if n.amount == 0 {
            rules::display_name(&n.key).into()
        } else {
            format!("{} {}", rules::display_name(&n.key), n.amount)
        };
        let (pos, align) = match n.key.as_str() {
            "thorn" | "heal" | "shot" => (at - vec2(r + 8., 0.), Align2::RIGHT_CENTER),
            "shield" => (at + vec2(-7., r + 9.), Align2::RIGHT_CENTER),
            _ => (at + vec2(0., r + 12.), Align2::CENTER_CENTER),
        };
        theme::paint_text(ui, probe, pos, align, name, font.clone(), color);
        if let Some((parent, dir)) = n.parent
            && m.active.contains(&n.id)
            && !m.blocking.contains(&n.id)
        {
            let i = graph.nodes.iter().position(|p| p.id == parent).unwrap();
            let (_, px, py, _) = probe.exchange[i];
            let mid = at.lerp(pos2(px, py), 0.5);
            let (pos, align) = if x == px {
                (mid + vec2(7., 0.), Align2::LEFT_CENTER)
            } else {
                (
                    mid - vec2(0., if i == 0 { 19. } else { 11. }),
                    Align2::CENTER_CENTER,
                )
            };
            let (word, _) = crate::captions::words(&graph.nodes[i].key, dir);
            theme::paint_text(
                ui,
                probe,
                pos,
                align,
                if word == "another ally loses HP" {
                    "another ally\nloses HP"
                } else {
                    word
                },
                theme::font_regular(font.size.min(11.)),
                color,
            );
        }
    }
}

/// Match the shop's horizontal parent gradient on the spirit's moving ring.
pub(super) fn paint_fused_frame(
    ui: &Ui,
    pose: unit_visual::UnitPose,
    parents: [Color32; 2],
    alpha: f32,
) {
    let center = pos2(pose.center.x, pose.center.y);
    let rot = bevy_egui::egui::emath::Rot2::from_angle(-pose.rotation);
    let point = |angle: f32| {
        center + rot * (Vec2::angled(angle) * vec2(pose.stretch.x, pose.stretch.y) * pose.radius)
    };
    let step = std::f32::consts::TAU / 96.;
    for i in 0..96 {
        let a = i as f32 * step;
        let t = 0.5 + 0.5 * (a + step * 0.5).cos();
        let col = unit_visual::parent_gradient(&parents, t);
        ui.painter().line_segment(
            [point(a), point(a + step)],
            Stroke::new(
                (pose.radius * 0.045).max(1.5),
                theme::with_alpha(col, alpha),
            ),
        );
    }
}
