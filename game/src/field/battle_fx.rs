//! 1.8.2 assets/ron/vfxs, projected through the live battle layout.
use super::*;
use crate::{animation::Track, lab};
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
    fn curve(&self, arch: f32, tail: f32, width: f32, color: Color32) {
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
            mesh.colored_vertex(p - offset, color);
            mesh.colored_vertex(p + offset, color);
            if i > 0 {
                let j = 2 * i;
                mesh.add_triangle(j - 2, j - 1, j);
                mesh.add_triangle(j, j - 1, j + 1);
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
        );
        if age < 0.05 {
            self.curve(1., 0., 6., Color32::WHITE);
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
        if age >= 0.3 {
            return;
        }
        let (arch, speed, width, core) = if missile {
            (0.6, 2., FX.missile_width.at(age / 0.3), 0.3)
        } else {
            (2., 1.3, FX.status_width.at(age / 0.3), 0.2)
        };
        self.curve(arch, age * speed, width * 4., color);
        if !missile || age < 0.1 {
            self.curve(arch, age * 2., width * core * 8., Color32::WHITE);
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
    if let Some((age, damage)) = duel.strike_fx(tuning).filter(|(a, _)| *a < 0.3) {
        let front = [0, 1].map(|s| point(Slot(s, duel.front(s))));
        if let [Some(a), Some(b)] = front {
            for (to, from, damage) in [(a, b, damage[0]), (b, a, damage[1])] {
                Path {
                    painter,
                    from,
                    to,
                    radius,
                }
                .damage(age, damage > 0);
            }
        }
    }
    let Some((i, wave, age)) = duel.wave() else {
        return;
    };
    let mut labels = Vec::new();
    let mut hits = Vec::new();
    for r in &wave.reactions {
        let (Some(from), Some(to)) = (point(r.owner), point(r.target)) else {
            continue;
        };
        let Slot(side, index) = r.owner;
        let [red, green, blue] = duel.teams[side][index]
            .hero
            .and_then(|h| lab::visual_index(h.name))
            .map_or([255; 3], |i| lab::VISUALS[i].srgb);
        let color = Color32::from_rgb(red, green, blue);
        let path = Path {
            painter,
            from,
            to,
            radius,
        };
        let missile = matches!(r.effect, Effect::MagicMissile(_));
        if missile {
            path.damage(age, duel.wave_damage(i, r.target) > 0);
        }
        if from != to {
            path.ability(age, color, missile);
        }
        // Stack target-local text, including self casts and simultaneous hits.
        if !duel.paused {
            let font = FontId::proportional((radius * 0.4).clamp(12., 20.));
            let (text, tint) = if missile {
                // All missiles share one resolved damage total at the recipient.
                if hits.contains(&r.target) {
                    continue;
                }
                hits.push(r.target);
                (format!("-{}", duel.wave_damage(i, r.target)), HP_RING_COLOR)
            } else {
                (r.effect.to_string(), Color32::WHITE)
            };
            let galley = painter.layout_no_wrap(text, font, tint);
            let size = galley.size();
            let x = (to.x - size.x * 0.5).clamp(2., (stage.x - size.x - 2.).max(2.));
            let mut rect = egui::Rect::from_min_size(pos2(x, to.y - radius * 1.35 - size.y), size);
            while labels.iter().any(|other| rect.intersects(*other)) {
                rect = rect.translate(egui::vec2(0., -size.y - 2.));
            }
            if rect.top() < header {
                rect.set_top(header + 2.);
                rect.set_bottom(rect.top() + size.y);
                while labels.iter().any(|other| rect.intersects(*other)) {
                    rect = rect.translate(egui::vec2(0., size.y + 2.));
                }
            }
            labels.push(rect);
            painter.galley(rect.min, galley, Color32::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
