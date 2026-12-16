//! The invisible contact circle is the unit of distance for art, hits and hover.
use crate::{
    duel::Creature,
    playback::{Duel, HOME},
};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{self, Align2, Color32, FontId, RichText, pos2},
};

pub const CAPACITY: usize = 5;

#[derive(Resource)]
pub struct Lineup([usize; 2]);

impl Default for Lineup {
    fn default() -> Self {
        Self([1, 1])
    }
}

#[derive(Component, Clone, Copy)]
pub struct Body {
    pub side: usize,
    pub rank: usize,
}

impl Body {
    fn direction(self) -> f32 {
        if self.side == 0 { -1. } else { 1. }
    }

    fn stats(self, duel: &Duel) -> Creature {
        if self.rank == 0 {
            duel.visible()[self.side]
        } else {
            let (power, health) = [
                [(2, 5), (4, 2), (1, 6), (5, 3)],
                [(4, 3), (2, 4), (5, 2), (3, 5)],
            ][self.side][self.rank - 1];
            Creature { power, health }
        }
    }
}

const PITCH: f32 = 3.55;
const CORNER: f32 = 0.84;
const MARGIN: f32 = 1.7;

pub struct Field {
    center: Vec2,
    fronts: [Vec2; 2],
    radius: f32,
    counts: [usize; 2],
    stacked: bool,
}

impl Field {
    pub fn new(size: Vec2, lineup: &Lineup) -> Self {
        let [left, right] = lineup.0;
        let width = size.x * 0.96;
        let height = (size.y - 180.).max(40.);
        // At phone widths a single row would make neighbouring pairs of digits
        // look like one string. Put the teams on separate horizontal lines.
        let longest = left.max(right) as f32;
        let rows_radius = (width / (2. * MARGIN + PITCH * (longest - 1.))).min(height / 18.);
        // Each half must accommodate the longer team without moving the impact.
        let span = 2. * (HOME + MARGIN + PITCH * (longest - 1.));
        let radius = (width / span).min(height / 3.95).min(size.y * 0.165);
        if radius < 18. && rows_radius > radius * 1.2 {
            let fronts = [left, right].map(|count| (count - 1) as f32 * PITCH * 0.5 * rows_radius);
            let center = size * 0.5;
            let rise = 6. * rows_radius;
            return Self {
                center,
                fronts: [
                    center + Vec2::new(fronts[0], -rise),
                    center + Vec2::new(-fronts[1], rise),
                ],
                radius: rows_radius,
                counts: lineup.0,
                stacked: true,
            };
        }
        Self::row(size * 0.5, radius, lineup.0)
    }

    pub fn lab(size: Vec2) -> Self {
        Self::row(
            size * Vec2::new(0.5, 0.445),
            (size.x / 7.4).min(size.y * 0.165),
            [1, 1],
        )
    }

    fn row(center: Vec2, radius: f32, counts: [usize; 2]) -> Self {
        let offset = Vec2::X * (HOME * radius);
        Self {
            center,
            fronts: [center - offset, center + offset],
            radius,
            counts,
            stacked: false,
        }
    }

    fn home(&self, body: Body) -> Vec2 {
        self.fronts[body.side]
            + Vec2::X * (body.direction() * self.radius * PITCH * body.rank as f32)
    }

    fn stats_center(&self, body: Body) -> Vec2 {
        self.home(body) + Vec2::Y * (MARGIN * self.radius + self.font_size() * 0.55)
    }

    fn stat_positions(&self, body: Body, duel: &Duel) -> [Vec2; 2] {
        let mut center = self.stats_center(body);
        if body.rank == 0 {
            let (point, across, _) = self.front_pose(body, duel);
            center += point - self.home(body);
            // At contact leave at least one glyph between the inner numbers.
            let extra = (self.font_size() * 0.6 - (1. - CORNER) * self.radius).max(0.);
            center.x += self.contact_side(body) * extra * across;
        }
        let offset = Vec2::X * (CORNER * self.radius);
        [center - offset, center + offset]
    }

    fn contact_side(&self, body: Body) -> f32 {
        if self.stacked {
            -body.direction()
        } else {
            body.direction()
        }
    }

    pub fn pose(&self, body: Body, duel: &Duel) -> Option<(Vec2, f32)> {
        if body.rank >= self.counts[body.side] {
            return None;
        }
        let home = self.home(body);
        if body.rank > 0 {
            return Some((home, self.radius));
        }
        let (point, _, scale) = self.front_pose(body, duel);
        (scale > 0.).then_some((point, self.radius * scale))
    }

    fn front_pose(&self, body: Body, duel: &Duel) -> (Vec2, f32, f32) {
        let home = self.home(body);
        let (distance, scale) = duel.pose(body.side);
        let contact = self.center + Vec2::X * (self.contact_side(body) * self.radius);
        let progress = (HOME - distance) / (HOME - 1.);
        // Leave the stacked row vertically before sweeping past its reserves.
        let across = if self.stacked {
            progress.powi(3)
        } else {
            progress
        };
        let point = home + (contact - home) * Vec2::new(across, progress);
        (point, across, scale)
    }

    fn hit(&self, body: Body, duel: &Duel, point: Vec2) -> bool {
        self.pose(body, duel)
            .is_some_and(|(center, _)| center.distance(point) <= self.radius)
    }

    fn font_size(&self) -> f32 {
        (self.radius * 0.48 + 8.).clamp(14., 32.)
    }
}

fn choose(ui: &mut egui::Ui, counts: &mut [usize; 2]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for pair in [[1, 1], [2, 4], [5, 5]] {
            let text = format!("{}v{}", pair[0], pair[1]);
            let button = egui::Button::new(RichText::new(text).size(15.)).selected(pair == *counts);
            if ui.add_sized([44., 35.], button).clicked() {
                *counts = pair;
            }
        }
        ui.menu_button(RichText::new("…").size(21.), |ui| {
            for (side, count) in ["Left", "Right"].into_iter().zip(counts) {
                ui.horizontal(|ui| {
                    ui.add_sized([34., 30.], egui::Label::new(side));
                    for n in 1..=CAPACITY {
                        if ui
                            .add_sized(
                                [30., 30.],
                                egui::Button::new(n.to_string()).selected(*count == n),
                            )
                            .clicked()
                        {
                            *count = n;
                        }
                    }
                });
            }
        });
    });
}

pub fn overlay(
    mut contexts: EguiContexts,
    lab: Res<crate::Lab>,
    mut lineup: ResMut<Lineup>,
    mut duel: ResMut<Duel>,
) -> bevy::prelude::Result {
    if lab.open {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let mut counts = lineup.0;
    egui::Area::new("teams".into())
        .anchor(Align2::LEFT_TOP, [12., 12.])
        .show(ctx, |ui| {
            ui.add_enabled_ui(!duel.running(), |ui| choose(ui, &mut counts))
        });
    if counts != lineup.0 {
        lineup.0 = counts;
        duel.reset_preview();
    }
    let screen = ctx.content_rect();
    let field = Field::new(Vec2::new(screen.width(), screen.height()), &lineup);
    let painter = ctx.layer_painter(egui::LayerId::background());
    let pointer = ctx.input(|i| i.pointer.hover_pos().map(|p| Vec2::new(p.x, p.y)));
    let font = field.font_size();
    let mut detail = None;
    for (side, count) in counts.into_iter().enumerate() {
        for rank in 0..count {
            let body = Body { side, rank };
            let stats = body.stats(&duel);
            let [power, health] = field.stat_positions(body, &duel);
            for (value, point, color) in [
                (stats.power, power, Color32::from_rgb(255, 216, 65)),
                (stats.health, health, Color32::from_rgb(255, 81, 93)),
            ] {
                painter.text(
                    pos2(point.x, point.y),
                    Align2::CENTER_CENTER,
                    value.to_string(),
                    FontId::proportional(font),
                    color,
                );
            }
            if pointer.is_some_and(|point| field.hit(body, &duel, point)) {
                let team = ["Left", "Right"][side];
                let place = if rank == 0 {
                    "front".into()
                } else {
                    format!("#{}", rank + 1)
                };
                detail = Some(format!(
                    "{team} {place}   ·   {} power   ·   {} health",
                    stats.power, stats.health
                ));
            }
        }
    }
    let text = detail.unwrap_or_else(|| duel.title());
    if text.is_empty() {
        return Ok(());
    }
    painter.text(
        pos2(
            screen.center().x,
            if field.stacked && duel.running() {
                65.
            } else if field.stacked {
                screen.center().y
            } else {
                field.fronts[0].y - 1.54 * field.radius - 19.
            },
        ),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional((screen.width() / 26.).clamp(15., 20.)),
        Color32::WHITE,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::Action;

    #[test]
    fn every_pair_of_counts_keeps_art_and_stats_in_view_and_separate() {
        for (w, h) in [
            (320., 568.),
            (360., 760.),
            (390., 360.),
            (844., 320.),
            (960., 600.),
            (1920., 1080.),
        ] {
            for left in 1..=CAPACITY {
                for right in 1..=CAPACITY {
                    let field = Field::new(Vec2::new(w, h), &Lineup([left, right]));
                    let duel = Duel::default();
                    let mut labels: Vec<Vec2> = vec![];
                    for (side, count) in [left, right].into_iter().enumerate() {
                        for rank in 0..CAPACITY {
                            let body = Body { side, rank };
                            let pose = field.pose(body, &duel);
                            assert_eq!(pose.is_some(), rank < count);
                            let Some((point, radius)) = pose else {
                                continue;
                            };
                            let margin = radius * MARGIN;
                            assert!((margin..=w - margin).contains(&point.x));
                            assert!((48. + margin..=h * 0.94 - 44. - margin).contains(&point.y));
                            let label = field.stats_center(body);
                            let font = field.font_size();
                            assert!((font..=w - font).contains(&label.x));
                            assert!(
                                (48. + font * 0.5..=h * 0.94 - 44. - font * 0.5).contains(&label.y)
                            );
                            assert!(point.distance(label) >= margin + font * 0.49);
                            for prev in &labels {
                                assert!(prev.distance(label) > font * 1.7);
                            }
                            labels.push(label);
                            assert!(field.hit(body, &duel, point));
                            assert!(!field.hit(body, &duel, point + Vec2::splat(0.8 * radius)));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn only_fronts_meet_and_fall_even_when_resized_at_contact() {
        let mut duel = Duel::default();
        duel.apply(Action::Play);
        duel.advance(0.7);
        let fronts = [0, 1].map(|side| Body { side, rank: 0 });
        for size in [Vec2::new(360., 760.), Vec2::new(960., 600.)] {
            let field = Field::new(size, &Lineup([5, 5]));
            let [a, b] = fronts.map(|body| field.pose(body, &duel).unwrap().0);
            assert!((a.distance(b) - 2. * field.radius).abs() < 0.001);
            assert!(field.hit(fronts[0], &duel, a));
            assert!(!field.hit(fronts[0], &duel, field.home(fronts[0])));
        }
        duel.advance(1.);
        let field = Field::new(Vec2::new(360., 760.), &Lineup([5, 5]));
        for front in fronts {
            assert_eq!(front.stats(&duel).health, 0);
            assert!(!field.hit(front, &duel, field.home(front)));
            let reserve = Body { rank: 1, ..front };
            assert!(field.hit(reserve, &duel, field.home(reserve)));
            assert_eq!(reserve.stats(&duel), reserve.stats(&Duel::default()));
        }
    }

    const WINDOWS: [Vec2; 5] = [
        Vec2::new(960., 600.),
        Vec2::new(360., 740.),
        Vec2::new(320., 568.),
        Vec2::new(900., 320.),
        Vec2::new(390., 360.),
    ];

    #[test]
    fn strike_is_centered_through_resizing_and_never_touches_early() {
        for left in 1..=CAPACITY {
            for right in 1..=CAPACITY {
                let mut duel = Duel::default();
                duel.apply(Action::Play);
                for frame in 0..=70 {
                    for size in WINDOWS {
                        let field = Field::new(size, &Lineup([left, right]));
                        let [a, b] = [0, 1].map(|side| {
                            let body = Body { side, rank: 0 };
                            let point = field.pose(body, &duel).unwrap().0;
                            assert!(field.hit(body, &duel, point));
                            for (team, count) in [left, right].into_iter().enumerate() {
                                for rank in 1..count {
                                    let reserve = Body { side: team, rank };
                                    assert!(
                                        field.home(reserve).distance(point) > 2. * field.radius
                                    );
                                }
                            }
                            point
                        });
                        if frame < 65 {
                            assert!(a.distance(b) > 2. * field.radius);
                        } else {
                            let impact = (a + b) * 0.5;
                            assert!(
                                impact.distance(size * 0.5) < 0.001,
                                "{left}v{right} at {size:?} touched at {impact:?}"
                            );
                            assert!((a.distance(b) - 2. * field.radius).abs() < 0.001);
                        }
                    }
                    duel.advance(0.01);
                }
            }
        }
    }

    #[test]
    fn stats_span_lower_corners_with_space_between_neighbours() {
        let duel = Duel::default();
        for size in WINDOWS {
            for left in 1..=CAPACITY {
                for right in 1..=CAPACITY {
                    let field = Field::new(size, &Lineup([left, right]));
                    let mut digits = vec![];
                    for (side, count) in [left, right].into_iter().enumerate() {
                        for rank in 0..count {
                            let body = Body { side, rank };
                            let home = field.home(body);
                            let [power, health] = field.stat_positions(body, &duel);
                            let r = field.radius;
                            assert!(
                                power.x <= home.x - 0.75 * r && health.x >= home.x + 0.75 * r,
                                "{left}v{right} at {size:?} radius {r}, power {power:?} health {health:?}"
                            );
                            assert!(power.y > home.y + r && health.y > home.y + r);
                            for digit in [power, health] {
                                let half = field.font_size() * 0.5;
                                assert!((half..=size.x - half).contains(&digit.x));
                                assert!(
                                    (48. + half..=size.y * 0.94 - 44. - half).contains(&digit.y)
                                );
                                for &other in &digits {
                                    assert!(digit.distance(other) > field.font_size());
                                }
                                digits.push(digit);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn travelling_digits_clear_the_formations_on_the_way_in_and_out() {
        for size in WINDOWS {
            for counts in [[1, 1], [1, 5], [2, 4], [4, 2], [5, 1], [5, 5]] {
                let field = Field::new(size, &Lineup(counts));
                let mut duel = Duel::default();
                duel.apply(Action::Boost);
                duel.apply(Action::Play);
                let units: Vec<_> = counts
                    .into_iter()
                    .enumerate()
                    .flat_map(|(side, n)| (0..n).map(move |rank| Body { side, rank }))
                    .collect();
                for frame in 0..=125 {
                    let mut digits = vec![];
                    for &body in &units {
                        for digit in field.stat_positions(body, &duel) {
                            for &other in &digits {
                                assert!(
                                    digit.distance(other) > field.font_size(),
                                    "{counts:?} {size:?} frame {frame}: {digit:?} near {other:?}"
                                );
                            }
                            for &unit in &units {
                                if let Some((point, r)) = field.pose(unit, &duel) {
                                    assert!(
                                        digit.distance(point) > r + field.font_size() * 0.5,
                                        "{counts:?} {size:?} frame {frame}: {digit:?} near {point:?}"
                                    );
                                }
                            }
                            digits.push(digit);
                        }
                    }
                    duel.advance(0.01);
                }
            }
        }
    }

    #[test]
    fn reserve_recipes_leave_all_lab_uniforms_available() {
        let forms = crate::lab::reserve_forms();
        assert_eq!(forms.matches("-> Form").count(), CAPACITY - 1);
        assert!(!forms.contains("knobs"));
    }
}
