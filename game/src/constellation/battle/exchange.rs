//! Transient annotations for the recorded battle. Positions come from the
//! current poses, so stepping back to contact also moves the badges back.
use super::*;

fn ink(hex: &str) -> Color32 {
    Color32::from_hex(hex).expect("review colour")
}

pub(super) fn paint_badges(
    ui: &Ui,
    s: &mut Session,
    probe: &mut Probe,
    units: &[(SourceId, Pos2, f32)],
    destination: Pos2,
) {
    let cfg = &s.battle.settings;
    let now = s.battle_time;
    let Some(action) = s.battle.landing_at(now) else {
        return;
    };
    let age = now - action.land;
    let u = (age / cfg.punch).min(1.) - 1.;
    let pop = if s.reduced_motion {
        1.
    } else {
        (1. + 2.7 * u * u * u + 1.7 * u * u).max(0.65)
    };
    for &(sid, center, radius) in units {
        let on_body = |b: &Badge| !matches!(b, Badge::Gain(..)) || now < action.deposit(cfg);
        let badges: Vec<_> = action
            .badges
            .iter()
            .filter(|(id, b)| *id == sid && on_body(b))
            .collect();
        for (i, (_, badge)) in badges.iter().copied().enumerate() {
            let dark = ink(&cfg.number_ink);
            let mut icon = None;
            let (label, bg, fg) = match *badge {
                Badge::Hp(delta) if delta < 0 => (
                    format!("−{}", -delta),
                    theme::rgb(arena_core::director::COLOR_DAMAGE),
                    tokens::mono_ink(),
                ),
                Badge::Hp(delta) => (
                    format!("+{delta}"),
                    theme::rgb(arena_core::director::COLOR_HEAL),
                    dark,
                ),
                Badge::Gain(id, ..) | Badge::Block(id, ..) | Badge::Double(id) => {
                    let key = &s.f.node(id).key;
                    icon = Some(key);
                    let amount = match badge {
                        Badge::Gain(_, n, _) => n.to_string(),
                        Badge::Block(_, n) => format!("−{n}"),
                        _ => "×2".to_string(),
                    };
                    (amount, theme::key_color(key), dark)
                }
            };
            // A doubled hit keeps its number full size in the centre. The
            // multiplier sits on the rim, away from the stat orbs.
            let doubled = badges.iter().any(|(_, b)| matches!(b, Badge::Double(_)));
            let pair = badges.len() > 1 && !doubled;
            let on_rim = matches!(badge, Badge::Double(_));
            let share = match (pair, on_rim) {
                (true, _) => 0.39,
                (_, true) => 0.36,
                _ => 0.52,
            };
            let base = radius * share * cfg.number_scale;
            let mut p = center
                + if on_rim {
                    vec2(0.86, -0.76) * radius * cfg.number_scale
                } else if pair {
                    vec2(
                        (i as f32 - (badges.len() - 1) as f32 * 0.5) * base * tokens::badge_pitch(),
                        -0.1 * radius,
                    )
                } else {
                    Vec2::ZERO
                };
            let mut r = base * pop;
            let fade_end = (action.land + cfg.punch + cfg.badge_hold + cfg.drop_time + cfg.fade)
                .min(action.end);
            let mut alpha = ((fade_end - now) / cfg.fade).clamp(0., 1.);
            if alpha == 0. {
                continue;
            }
            if matches!(badge, Badge::Gain(..)) && !s.reduced_motion {
                let t = (1. - (action.deposit(cfg) - now) / cfg.drop_time).max(0.);
                // Pass between the two orbs before turning toward the row.
                let across = ((t - 0.58) / 0.42).max(0.);
                p.x += (destination.x - p.x) * across;
                p.y += (destination.y - p.y) * t;
                r += (tokens::badge_landing_radius() - r) * (t * 2.).min(1.);
                alpha = 1.;
            }
            let fill = theme::with_alpha(bg, alpha);
            let damage = matches!(badge, Badge::Hp(d) if *d < 0);
            if damage {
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
            } else {
                ui.painter().circle_filled(p, r, fill);
            }
            let text = theme::with_alpha(fg, alpha);
            let mut at = p;
            let mut size = r * 1.04;
            if let Some(key) = icon {
                if matches!(badge, Badge::Block(..)) {
                    for j in 0..10 {
                        let arc = (0..=4)
                            .map(|k| {
                                p + Vec2::angled(
                                    (j as f32 + k as f32 * 0.16) * std::f32::consts::TAU / 10.,
                                ) * r
                                    * 0.89
                            })
                            .collect();
                        ui.painter()
                            .add(Shape::line(arc, Stroke::new(r * 0.11, text)));
                    }
                }
                let used = !matches!(badge, Badge::Gain(..));
                let (offset, icon_size) = if used {
                    at.y += 0.33 * r;
                    size = 0.86 * r;
                    (vec2(0., -0.38 * r), 0.78 * r)
                } else {
                    at.x += 0.39 * r;
                    (vec2(-0.33 * r, 0.), 0.98 * r)
                };
                theme::paint_icon(ui, &mut s.assets, p + offset, icon_size, key, true, text);
            }
            ui.painter().text(
                at,
                Align2::CENTER_CENTER,
                &label,
                theme::font_bold(size),
                text,
            );
            probe
                .numbers
                .push((sid.0, label, p.x, p.y, if damage { r * 1.16 } else { r }));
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
    let r = cfg
        .graph_radius
        .min((area.height() / 10.).max(tokens::exchange_min_radius()));
    let step = vec2(
        cfg.graph_pitch.min(area.width() * 0.32),
        cfg.graph_rise
            .min((area.height() - 2. * r - tokens::exchange_name_pad()) * 0.5)
            .max(3. * r),
    );
    layout.step = step;
    layout.radius = r;
    layout.origin = area.center() - step;
    layout.min_grid = vec2(0., -1.);
    let start = probe.node_circles.len();
    graph::paint_graph_with_layout(ui, probe, &mut s.assets, area, &spec, layout);
    probe.exchange = probe.node_circles[start..].to_vec();
    let font = theme::font_bold(cfg.label_size.min(step.x / tokens::exchange_label_gap()));
    for (index, n) in graph.nodes.iter().enumerate() {
        let (_, x, y, _) = probe.exchange[index];
        let at = pos2(x, y);
        let color = if m.active.contains(&n.id) || m.fired.contains(&n.id) {
            theme::key_ink(&n.key)
        } else {
            ink(&cfg.waiting)
        };
        let name = if n.parent.is_none() {
            rules::display_name(&n.key).into()
        } else {
            format!("{} {}", rules::display_name(&n.key), n.amount)
        };
        let (pos, align) = match n.key.as_str() {
            "thorn" | "heal" | "shot" => (
                at - vec2(r + tokens::exchange_label_gap(), 0.),
                Align2::RIGHT_CENTER,
            ),
            "shield" => (
                at + vec2(
                    -tokens::exchange_near_gap(),
                    r + tokens::exchange_shield_gap(),
                ),
                Align2::RIGHT_CENTER,
            ),
            _ => (
                at + vec2(0., r + tokens::exchange_min_radius()),
                Align2::CENTER_CENTER,
            ),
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
                (
                    mid + vec2(tokens::exchange_caption_pad(), 0.),
                    Align2::LEFT_CENTER,
                )
            } else {
                (
                    mid - vec2(
                        0.,
                        if i == 0 {
                            tokens::exchange_first_gap()
                        } else {
                            tokens::exchange_near_gap()
                        },
                    ),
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
                theme::font_regular(font.size.min(if step.y < tokens::exchange_compact_rise() {
                    tokens::exchange_small_font()
                } else {
                    tokens::exchange_near_gap()
                })),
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
