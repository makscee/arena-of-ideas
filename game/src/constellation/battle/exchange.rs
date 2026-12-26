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
    destinations: &std::collections::BTreeMap<StatusId, Pos2>,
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
            let count = badges.len();
            let scale = cfg.number_scale;
            let crowded = s.f.crowd && radius < tokens::touch_size() * 0.5;
            let mut p = center;
            let mut r = match count {
                1 => radius * if crowded { 0.64 } else { 0.52 } * scale,
                2 if matches!(badges[1].1, Badge::Double(_)) => {
                    if i == 1 {
                        p += vec2(0.86, -0.76) * radius * scale;
                        radius * 0.36 * scale
                    } else {
                        radius * 0.52 * scale
                    }
                }
                2 => {
                    let base = radius * if crowded { 0.62 } else { 0.39 } * scale.min(1.05);
                    p += vec2((i as f32 - 0.5) * base * tokens::badge_pitch(), -base);
                    base
                }
                _ => {
                    let cols = (count as f32).sqrt().ceil();
                    let base =
                        radius * if crowded { 0.63 } else { 0.42 } * scale.min(1.05) * 2. / cols;
                    if i > 0 {
                        let j = (i - 1) as f32;
                        let n = (count - 1) as f32;
                        let width = cols.min(n - (j / cols).floor() * cols);
                        p += vec2(j % cols - (width - 1.) * 0.5, -1. - (j / cols).floor())
                            * base
                            * tokens::badge_pitch();
                    }
                    base
                }
            } * pop;
            if crowded && (count == 1 || count > 2 && i == 0) {
                r = r.min(radius * 0.69);
            }
            let fade_end = (action.land + cfg.punch + cfg.badge_hold + cfg.drop_time + cfg.fade)
                .min(action.end);
            let mut alpha = ((fade_end - now) / cfg.fade).clamp(0., 1.);
            if alpha == 0. {
                continue;
            }
            if let Badge::Gain(_, _, id) = badge
                && !s.reduced_motion
                // No room for this row? Keep the grant on the unit.
                && let Some(destination) = destinations.get(id)
            {
                let t = (1. - (action.deposit(cfg) - now) / cfg.drop_time).max(0.);
                // Paired grants peel off on opposite sides, then turn into
                // their own rows. Narrow channels between stat orbs admit a
                // small spark, not a second full-size badge.
                let side = if count == 1 || i == 0 { -1. } else { 1. };
                let lane = center.x + radius * side * 2.;
                let turn = (t / 0.22).min(1.);
                let across = ((t - 0.8) / 0.2).max(0.);
                p.x += (lane - p.x) * turn;
                p.x += (destination.x - p.x) * across;
                p.y += (destination.y - p.y) * ((t - 0.22) / 0.58).clamp(0., 1.);
                let spark = (radius * 0.17).min(tokens::badge_landing_radius());
                r += (spark - r) * turn;
                r += (tokens::badge_landing_radius() - r) * across;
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
            let mut size = r * if crowded { 1.22 } else { 1.04 };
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
