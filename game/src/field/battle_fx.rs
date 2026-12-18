//! 1.8.2 assets/ron/vfxs, projected through the live battle layout.
use super::*;
use crate::{
    animation::Track,
    lab,
    playback::{CAST_LEAD, WAVE_SECONDS},
};
use arena::tier_one::{Effect, Slot};
use egui::{Painter, Pos2};
use std::sync::LazyLock;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Impact {
    damage_width: Track,
    damage_alpha: Track,
    pain_radius: Track,
    pain_alpha: Track,
    missile_width: Track,
    status_width: Track,
}

static FX: LazyLock<Impact> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/animations/impact.json")).expect("impact clip")
});

// The 2024 material uses a cubic with both controls directly above the
// endpoints. Its width ramps from zero at the moving tail to a broad tip.
struct Path<'a> {
    painter: &'a Painter,
    from: Pos2,
    to: Pos2,
    radius: f32,
}

impl Path<'_> {
    fn curve(&self, arch: f32, tail: f32, width: f32, color: Color32, aa: f32) {
        if width <= 0. || color.a() == 0 || tail >= 1. {
            return;
        }
        let delta = self.to - self.from;
        let mut mesh = egui::Mesh::default();
        for i in 0..=30 {
            let k = i as f32 / 30.;
            let u = tail + k * (1. - tail);
            let lift = egui::vec2(0., -arch * self.radius);
            let p = self.from + delta * (u * u * (3. - 2. * u)) + lift * (3. * u * (1. - u));
            let tangent = delta * (6. * u * (1. - u)) + lift * (3. - 6. * u);
            let offset = tangent.normalized().rot90() * (0.05 * self.radius * width * k);
            // Sample the original curve shader's smoothstep across each edge.
            for (lane, x) in [-1., -1. + aa * 0.5, -1. + aa, 1. - aa, 1. - aa * 0.5, 1.]
                .into_iter()
                .enumerate()
            {
                let opacity = [0., 0.5, 1., 1., 0.5, 0.][lane];
                mesh.colored_vertex(p + offset * x, color.gamma_multiply(opacity));
                if i > 0 && lane > 0 {
                    let j = 6 * i + lane as u32;
                    mesh.add_triangle(j - 7, j - 6, j - 1);
                    mesh.add_triangle(j - 1, j - 6, j);
                }
            }
        }
        self.painter.add(egui::Shape::mesh(mesh));
    }

    fn damage(&self, age: f32, hurt: bool) {
        if age >= 0.3 {
            return;
        }
        let u = age / 0.3;
        self.curve(
            1.,
            0.,
            5. * FX.damage_width.at(u),
            with_alpha(Color32::WHITE, FX.damage_alpha.at(u)),
            0.5,
        );
        if age < 0.05 {
            self.curve(1., 0., 6., Color32::WHITE, 0.5);
        }
        if hurt {
            self.painter.circle_filled(
                self.to,
                self.radius * FX.pain_radius.at(u),
                with_alpha(Color32::WHITE, FX.pain_alpha.at(u)),
            );
        }
    }

    fn ability(&self, age: f32, color: Color32, missile: bool) {
        // Stretch the whole 2024 envelope, including tail and white core.
        let age = age * 0.3 / TRAIL_SECONDS;
        if age >= 0.3 {
            return;
        }
        let (arch, speed, width, core) = if missile {
            (0.6, 2., FX.missile_width.at(age / 0.3), 0.3)
        } else {
            (2., 1.3, FX.status_width.at(age / 0.3), 0.2)
        };
        self.curve(arch, age * speed, width * 4., color, 0.5);
        if !missile || age < 0.1 {
            self.curve(
                arch,
                age * 2.,
                width * core * 8.,
                Color32::WHITE,
                if missile { 0.1 } else { 0.4 },
            );
        }
    }
}

const TRAIL_SECONDS: f32 = 0.65;

fn opacity(age: f32) -> f32 {
    let smooth = |v: f32| {
        let x = v.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    let history = 1. - 0.63 * smooth((age - (WAVE_SECONDS - CAST_LEAD)) / CAST_LEAD);
    smooth(age / 0.20) * history * smooth((2. * WAVE_SECONDS - CAST_LEAD - age) / 0.55)
}

struct Line {
    at: Pos2,
    age: f32,
    text: String,
    tint: Color32,
}

fn columns(
    painter: &Painter,
    mut lines: Vec<Line>,
    field: &Field,
    stage: Vec2,
    header: f32,
    mut occupied: Vec<egui::Rect>,
) {
    let radius = field.radius;
    let seek_top = Controls::new(stage).seek_top;
    // Latest first, so older entries rise by a row when a new hit lands.
    lines.sort_by(|a, b| a.age.total_cmp(&b.age));

    let font = FontId::monospace((radius * 0.32).clamp(12., 18.));
    for line in lines {
        let fade = opacity(line.age);
        if fade <= 0. {
            continue;
        }
        let galley = painter.layout_no_wrap(line.text, font.clone(), with_alpha(line.tint, fade));
        let size = galley.size();
        let x = (line.at.x - size.x * 0.5).clamp(3., (stage.x - size.x - 3.).max(3.));
        // On stacked boards the incoming paths cross the inner sides of
        // both rows. Grow each column toward the outside of its row.
        let below = field.stacked && line.at.y > field.center.y;
        let y = if below {
            line.at.y + radius * 1.52
        } else {
            (line.at.y - radius * 1.72 - size.y).max(header + 3.)
        };
        let step = if below { size.y + 2. } else { -size.y - 2. };
        let mut rect = egui::Rect::from_min_size(pos2(x, y), size);
        while occupied.iter().any(|other| rect.intersects(*other)) {
            rect = rect.translate(egui::vec2(0., step));
        }
        if rect.top() < header || rect.bottom() > seek_top {
            continue;
        }
        occupied.push(rect);
        painter.galley(rect.min, galley, Color32::WHITE);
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
    let radius = field.radius;
    let point = |Slot(side, index): Slot| {
        let rank = duel
            .slots(side, field.counts[side])
            .position(|i| i == index)?;
        let p = field
            .unit_pose(Body { side, rank }, duel, tuning, false)?
            .center;
        Some(pos2(p.x, p.y))
    };
    let mut lines = Vec::new();
    if let Some((age, damage)) = duel.strike_fx(tuning) {
        let front = [0, 1].map(|s| point(Slot(s, duel.front(s))));
        for side in 0..2 {
            if let Some(to) = front[side] {
                if let Some(from) = front[1 - side] {
                    Path {
                        painter,
                        from,
                        to,
                        radius,
                    }
                    .damage(age, damage[side] > 0);
                }
                lines.push(Line {
                    at: to,
                    age,
                    text: format!("-{}", damage[side]),
                    tint: HP_RING_COLOR,
                });
            }
        }
    }
    for (i, wave, age) in duel.recent_waves(tuning) {
        let mut hits = Vec::new();
        for r in &wave.reactions {
            let from = point(r.owner);
            let to = point(r.target);
            let Slot(side, index) = r.owner;
            let [red, green, blue] = duel.teams[side][index]
                .hero
                .and_then(|h| lab::visual_index(h.name))
                .map_or([255; 3], |i| lab::VISUALS[i].srgb);
            let color = Color32::from_rgb(red, green, blue);
            let tint = mix_color(color, Color32::WHITE, 0.32);
            let (name, n) = r.effect.parts();
            if let Some(at) = from
                && (r.owner != r.target || age < 0.)
            {
                lines.push(Line {
                    at,
                    age: age + CAST_LEAD,
                    text: format!("use {name}"),
                    tint,
                });
            }
            if age < 0. {
                continue;
            }
            let Some(to) = to else { continue };
            let missile = matches!(r.effect, Effect::MagicMissile(_));
            let damage = duel.wave_damage(i, r.target);
            if let Some(from) = from.filter(|p| *p != to) {
                let path = Path {
                    painter,
                    from,
                    to,
                    radius,
                };
                if missile {
                    path.damage(age, damage > 0);
                }
                path.ability(age, color, missile);
            }
            if missile {
                if !hits.contains(&r.target) {
                    hits.push(r.target);
                    lines.push(Line {
                        at: to,
                        age,
                        text: format!("-{damage}"),
                        tint: HP_RING_COLOR,
                    });
                }
            } else if !matches!(r.effect, Effect::Amnesia(_)) {
                lines.push(Line {
                    at: to,
                    age: if r.owner == r.target {
                        age + CAST_LEAD
                    } else {
                        age
                    },
                    text: format!("{name} +{n}"),
                    tint,
                });
            }
        }
    }
    if lines.is_empty() {
        return;
    }
    let mut occupied = Vec::new();
    if field.stacked {
        for (side, count) in field.counts.into_iter().enumerate() {
            for index in duel.slots(side, count) {
                if let Some(center) = point(Slot(side, index)) {
                    occupied.push(egui::Rect::from_center_size(
                        center,
                        egui::Vec2::splat(2.5 * radius),
                    ));
                }
            }
        }
    }
    columns(painter, lines, field, stage, header, occupied);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_screen_places_lower_damage_outside_the_missile_path() {
        let stage = Vec2::new(390., 720.);
        let field = Field::new(stage, &Lineup([3, 3]));
        assert!(field.stacked);
        let at = pos2(120., 422.);
        let context = egui::Context::default();
        let frame = context.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let lines = vec![Line {
                at,
                age: 0.25,
                text: "-2".into(),
                tint: HP_RING_COLOR,
            }];
            columns(
                &painter,
                lines,
                &field,
                stage,
                Controls::new(stage).header_bottom(),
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
        assert!(text.pos.y > at.y + field.radius);
        assert!(text.pos.y + text.galley.size().y < Controls::new(stage).seek_top);
    }

    #[test]
    fn text_remains_readable_through_the_return_cast() {
        assert_eq!(opacity(-0.1), 0.);
        assert_eq!(opacity(CAST_LEAD), 1.);
        assert!((0.3..0.5).contains(&opacity(WAVE_SECONDS)));
        assert_eq!(opacity(2. * WAVE_SECONDS), 0.);
    }

    #[test]
    fn clips_match_2024_keyframes() {
        assert_eq!(FX.damage_width.at(0.), 1.);
        assert_eq!(FX.damage_width.at(0.5), 2.875);
        assert_eq!(FX.damage_alpha.at(1.), 0.);
        assert_eq!(FX.pain_radius.at(1.), 1.3);
        assert_eq!(FX.pain_alpha.at(0.), 0.8);
        assert_eq!(FX.missile_width.at(0.), 1.5);
        assert_eq!(FX.status_width.at(0.), 2.5);
        assert_eq!(FX.missile_width.at(1.), 0.);
        assert_eq!(FX.status_width.at(1.), 0.);
    }
}
