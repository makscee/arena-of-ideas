//! The invisible contact circle is the unit of distance for art, hits and hover.
use crate::{
    duel::Creature,
    playback::{Duel, HOME},
};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{self, Align2, Color32, FontId, RichText, pos2, vec2},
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

pub struct Field {
    center: Vec2,
    pub radius: f32,
    pitch: f32,
    counts: [usize; 2],
}

impl Field {
    pub fn new(size: Vec2, lineup: &Lineup) -> Self {
        let [left, right] = lineup.0;
        // Centre the whole formation, including the empty space between fronts.
        let extra = (left + right - 2) as f32;
        let width = size.x * 0.96;
        let pitch = 3.2;
        let radius = (width / (2. * HOME + 3.4 + pitch * extra))
            .min(((size.y - 180.).max(40.) / 3.95).min(size.y * 0.165));
        let stride = (pitch * radius).min(width);
        Self {
            center: Vec2::new(
                size.x * 0.5 + (left as f32 - right as f32) * stride * 0.5,
                size.y * 0.5 - radius * 0.33 - 12.,
            ),
            radius,
            pitch: stride,
            counts: lineup.0,
        }
    }

    pub fn lab(size: Vec2) -> Self {
        Self {
            center: size * Vec2::new(0.5, 0.445),
            radius: (size.x / 7.4).min(size.y * 0.165),
            pitch: 0.,
            counts: [1, 1],
        }
    }

    fn position(&self, body: Body, distance: f32) -> Vec2 {
        self.center
            + Vec2::X * body.direction() * (self.radius * distance + self.pitch * body.rank as f32)
    }

    pub fn pose(&self, body: Body, duel: &Duel) -> Option<(Vec2, f32)> {
        if body.rank >= self.counts[body.side] {
            return None;
        }
        let (distance, scale) = if body.rank == 0 {
            duel.pose(body.side)
        } else {
            (HOME, 1.)
        };
        (scale > 0.).then(|| (self.position(body, distance), self.radius * scale))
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
            // Keep numbers at home during contact so the two pairs never collide.
            let home = field.position(body, HOME);
            let anchor = pos2(home.x, home.y + 1.68 * field.radius + font * 0.55);
            for (value, offset, color) in [
                (stats.power, -0.46, Color32::from_rgb(255, 216, 65)),
                (stats.health, 0.46, Color32::from_rgb(255, 81, 93)),
            ] {
                painter.text(
                    anchor + vec2(offset * font, 0.),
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
    painter.text(
        pos2(
            screen.center().x,
            field.center.y - 1.54 * field.radius - 19.,
        ),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional((screen.width() / 26.).clamp(15., 20.)),
        Color32::WHITE,
    );
    Ok(())
}
