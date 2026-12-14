//! Transient presentation only. The journal and hit regions never follow a
//! moving card. Replay, rewind and skip always land on the underlying scene.
use super::*;
use crate::chains::{
    app::{Choice, Game},
    shop_ui,
};
use bevy::ui::Val2;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Beat {
    Deal(f32),
    Slide(Vec2),
    Stamp,
    Fire,
    Rise,
    Spark(Vec2),
}
impl Beat {
    fn duration(self) -> f32 {
        match self {
            Self::Deal(delay) => 0.30 + delay,
            Self::Slide(_) => 0.31,
            Self::Stamp => 0.36,
            Self::Fire => 0.48,
            Self::Rise => 0.79,
            Self::Spark(_) => 0.5,
        }
    }

    fn pose(self, elapsed: f32) -> UiTransform {
        let delay = if let Self::Deal(d) = self { d } else { 0. };
        let t = ((elapsed - delay) / (self.duration() - delay)).clamp(0., 1.);
        if t >= 1. {
            return if matches!(self, Self::Rise | Self::Spark(_)) {
                UiTransform::from_scale(Vec2::ZERO)
            } else {
                UiTransform::IDENTITY
            };
        }
        let travel = 1. - t * t * (3. - 2. * t);
        let arc = (PI * t).sin();
        let (offset, scale, angle) = match self {
            Self::Deal(_) => (
                Vec2::new(22., -62.) * travel,
                0.82 + 0.18 * (1. - travel),
                -0.09 * travel,
            ),
            Self::Slide(delta) => (
                delta * travel - Vec2::Y * arc * 38.,
                1. + 0.045 * arc,
                -0.05 * arc * delta.x.signum(),
            ),
            Self::Stamp => (Vec2::ZERO, 1. + arc * 0.1 * (1. - t), 0.),
            Self::Fire => (Vec2::new(0., -9. * arc), 1. + arc * 0.055, 0.),
            Self::Rise => (
                Vec2::new(0., -52. * t),
                (t * 9.).min(1.).min((1. - t) * 6.),
                0.,
            ),
            Self::Spark(delta) => (delta * (1. - travel) - Vec2::Y * arc * 24., arc, PI * 0.25),
        };
        UiTransform {
            translation: Val2::px(offset.x, offset.y),
            scale: Vec2::splat(scale),
            rotation: Rot2::radians(angle),
        }
    }
}

#[derive(Component)]
pub(crate) struct Moving {
    start: f32,
    beat: Option<Beat>,
    lifted: bool,
    area: Area,
}

#[derive(Resource, Default)]
pub(crate) struct Motion {
    start: f32,
    faces: Vec<(Area, Beat)>,
    notes: Vec<(Vec2, String, u32)>,
    trails: Vec<(Vec2, Vec2, u32)>,
    pub(crate) until: f32,
}
impl Motion {
    pub(crate) fn begin(&mut self, now: f32, game: &Game, choice: Choice, action: Action) {
        use Action::*;
        *self = Self {
            start: now,
            ..default()
        };
        let cell = |i| square(false, i);
        match (choice, action) {
            (_, Continue | Battle(crate::chains::battle_ui::Control::Restart(_))) => self.deal(),
            (_, Fight | Peek) => {
                for i in 0..12 {
                    self.faces
                        .push((square(true, i), Beat::Deal(i as f32 * 0.018)));
                }
            }
            (Choice::Offer(i), Cell(j)) => {
                self.slide(shop_ui::offer_area(i), cell(j));
            }
            (Choice::Owned(i), Cell(j)) => {
                self.slide(cell(i), cell(j));
                self.slide(cell(j), cell(i));
            }
            (Choice::Buy(_, i, _), Confirm) => self.faces.push((cell(i), Beat::Stamp)),
            (Choice::Pair(i, j), Confirm) => {
                self.faces.push((cell(i), Beat::Stamp));
                self.trails.push((cell(j).center(), cell(i).center(), GOLD));
                self.notes.push((cell(i).center(), "Infused".into(), GOLD));
            }
            (Choice::Owned(i), Sell) => self.notes.push((cell(i).center(), "+1 gold".into(), GOLD)),
            (_, Advance | Step) => {
                if let Some(t) = &game.run.battle
                    && let Some(tick) = t.ticks[..game.playback.cursor].last()
                {
                    self.resolve(tick);
                }
            }
            _ => {}
        }
        let length = self
            .faces
            .iter()
            .map(|(_, b)| b.duration())
            .fold(0., f32::max);
        self.until = now
            + length.max(if !self.notes.is_empty() {
                Beat::Rise.duration()
            } else if !self.trails.is_empty() {
                0.5
            } else {
                0.
            });
    }
    fn deal(&mut self) {
        for i in 0..6 {
            self.faces
                .push((shop_ui::offer_area(i), Beat::Deal(i as f32 * 0.04)));
        }
    }
    fn slide(&mut self, from: Area, to: Area) {
        self.faces
            .push((to, Beat::Slide(from.center() - to.center())));
    }
    fn resolve(&mut self, tick: &Tick) {
        for side in 0..2 {
            let at = |i| square(side == 1, i);
            if tick.settlement() {
                let score = tick.after[side].score - tick.before[side].score;
                self.notes.push((
                    Vec2::new(at(0).0 + 415., 143.),
                    format!("+{score} score"),
                    GOLD,
                ));
            } else if let Some(i) = tick.actors[side] {
                self.faces.push((at(i), Beat::Fire));
                let before = tick.before[side];
                let after = tick.after[side];
                let mut gains = vec![];
                for (a, b, label) in [
                    (after.damage, before.damage, "hit"),
                    (after.shield, before.shield, "shield"),
                    (after.mana, before.mana, "mana"),
                    (after.charge, before.charge, "charge"),
                ] {
                    if a > b {
                        gains.push(format!("+{} {label}", a - b));
                    }
                }
                if !gains.is_empty() {
                    self.notes.push((
                        at(i).center() - Vec2::Y * 9.,
                        gains.join("  "),
                        [BLUE, ROSE][side],
                    ));
                }
                if let Some(j) = tick.next[side] {
                    self.trails.push((at(i).center(), at(j).center(), GOLD));
                }
            }
        }
        for event in &tick.events {
            if let (Some(src), Some(to)) = (event.source, event.target)
                && src.at != to
            {
                let line = (
                    square(src.at.side == 1, src.at.cell).center(),
                    square(to.side == 1, to.cell).center(),
                    ink(src.id),
                );
                if !self.trails.contains(&line) {
                    self.trails.push(line);
                }
            }
        }
    }
    pub(super) fn card(&self, area: Area, lifted: bool) -> Moving {
        Moving {
            start: self.start,
            beat: self.faces.iter().find(|f| f.0 == area).map(|f| f.1),
            lifted,
            area,
        }
    }
    pub(super) fn spawn(&self, root: &mut ChildSpawnerCommands, art: &Art) {
        let moving = |beat, start| Moving {
            start,
            beat: Some(beat),
            lifted: false,
            area: Area(0., 0., 0., 0.),
        };
        for &(from, to, c) in &self.trails {
            for n in 0..7 {
                let r = 5.5 - n as f32 * 0.56;
                root.spawn((
                    Area(from.x - r, from.y - r, r * 2., r * 2.).node(),
                    moving(Beat::Spark(to - from), self.start + n as f32 * 0.017),
                    BackgroundColor(color(c)),
                    BoxShadow::new(color(c).with_alpha(0.55), px(0.), px(0.), px(2.), px(8.)),
                ));
            }
        }
        for (pos, label, c) in &self.notes {
            let width = (label.len() as f32 * 10.4 + 24.).clamp(116., 300.);
            let x = (pos.x - width * 0.5).clamp(8., 1912. - width);
            root.spawn((
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(5.)),
                    ..Area(x, pos.y - 18., width, 37.).node()
                },
                moving(Beat::Rise, self.start),
                BackgroundColor(color(INK)),
                BorderColor::all(color(*c)),
            ))
            .with_child((
                Text::new(label.clone()),
                art.font(Type::Serif, 19.),
                TextColor(color(*c)),
            ));
        }
    }
}

pub(crate) fn animate(
    time: Res<Time>,
    window: Single<&Window>,
    mut moving: Query<(&Moving, &mut UiTransform)>,
) {
    let cursor = window
        .cursor_position()
        .map(|p| crate::chains::app::design_point(window.size(), p));
    for (m, mut pose) in &mut moving {
        let age = time.elapsed_secs() - m.start;
        let mut next = m.beat.map_or(UiTransform::IDENTITY, |b| b.pose(age));
        if m.lifted && m.beat.is_none_or(|b| age >= b.duration()) {
            let lean = cursor.map_or(0., |p| ((p.x - m.area.center().x) / 100.).clamp(-1., 1.));
            next.rotation = Rot2::degrees(lean * 1.35);
            next.scale = Vec2::splat(1.035);
            next.translation = Val2::px(0., -5.);
        }
        pose.set_if_neq(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_land_and_effects_disappear() {
        for beat in [
            Beat::Deal(0.2),
            Beat::Slide(Vec2::new(-212., 298.)),
            Beat::Fire,
            Beat::Stamp,
        ] {
            assert_ne!(beat.pose(beat.duration() * 0.6), UiTransform::IDENTITY);
            assert_eq!(beat.pose(beat.duration()), UiTransform::IDENTITY);
        }
        for beat in [Beat::Rise, Beat::Spark(Vec2::X)] {
            assert_eq!(beat.pose(beat.duration()).scale, Vec2::ZERO);
        }
    }
}
