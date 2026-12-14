//! Transient 3D card motion (true 3D deal flips, parabolic slides, infuse stamps, battle fire)
//! and transient stage beams/notes. Hit regions and journal replay never depend on motion state.

use super::*;
use crate::chains::{
    app::{Choice, Game},
    shop_ui,
};
use bevy::ui::Val2;
use std::f32::consts::{FRAC_PI_2, PI};

/// 3D pose produced by a card's active beat animation at a given elapsed time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CardPose3d {
    /// Design-space 2D offset `(dx, dy)`.
    pub offset_px: Vec2,
    /// Extra world Z lift above rest plane (`0.0` at rest).
    pub lift_z: f32,
    /// Visual scale multiplier (`1.0` at rest).
    pub scale: f32,
    /// Rotation around X (pitch, radians).
    pub rot_x: f32,
    /// Rotation around Y (yaw/flip, radians). Never exceeds `±90°` so single-sided quads stay visible!
    pub rot_y: f32,
    /// Rotation around Z (roll, radians).
    pub rot_z: f32,
    /// True during the first half (`t < 0.5`) of a 3D deal flip so the card shows its ornate back.
    pub show_back: bool,
    /// Optional golden/impact flash intensity `0.0..=1.0`.
    pub flash: f32,
}

impl Default for CardPose3d {
    fn default() -> Self {
        Self {
            offset_px: Vec2::ZERO,
            lift_z: 0.0,
            scale: 1.0,
            rot_x: 0.0,
            rot_y: 0.0,
            rot_z: 0.0,
            show_back: false,
            flash: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Beat {
    /// True 3D deal flip (`0° → +90°` showing card back, swap edge-on at `t = 0.5`, `-90° → 0°` face-up).
    Deal(f32),
    /// Smooth 3D lifted arc across the table (`delta = from - to` in design px).
    Slide(Vec2),
    /// Infuse stamp punch with lifted recoil and golden flash.
    Stamp,
    /// Active firing card 3D lift + subtle forward lunge.
    Fire,
}

impl Beat {
    pub(crate) fn duration(self) -> f32 {
        match self {
            Self::Deal(delay) => 0.44 + delay,
            Self::Slide(_) => 0.34,
            Self::Stamp => 0.38,
            Self::Fire => 0.48,
        }
    }

    pub(crate) fn pose3d(self, elapsed: f32) -> CardPose3d {
        let delay = if let Self::Deal(d) = self { d } else { 0.0 };
        if elapsed < delay {
            // Waiting for stagger delay: sit ready face-down, slightly raised.
            return CardPose3d {
                offset_px: Vec2::new(16.0, -34.0),
                lift_z: 0.35,
                scale: 0.90,
                rot_x: 0.10,
                rot_y: 0.0,
                rot_z: -0.05,
                show_back: true,
                flash: 0.0,
            };
        }
        let span = (self.duration() - delay).max(0.001);
        let t = ((elapsed - delay) / span).clamp(0.0, 1.0);
        if t >= 1.0 {
            return CardPose3d::default();
        }
        let smooth = t * t * (3.0 - 2.0 * t);
        let travel = 1.0 - smooth;
        let arc = (PI * t).sin();
        match self {
            Self::Deal(_) => {
                // Single-sided 3D card flip: 0° → +90° (back), swap edge-on at t=0.5, -90° → 0° (front).
                let (rot_y, show_back) = if t < 0.5 {
                    let u = t * 2.0;
                    (u * FRAC_PI_2, true)
                } else {
                    let u = (t - 0.5) * 2.0;
                    (-(1.0 - u) * FRAC_PI_2, false)
                };
                CardPose3d {
                    offset_px: Vec2::new(16.0, -34.0) * travel,
                    lift_z: 0.35 * travel + 0.52 * arc,
                    scale: 0.90 + 0.10 * smooth + 0.03 * arc,
                    rot_x: 0.10 * travel + 0.06 * arc,
                    rot_y,
                    rot_z: -0.05 * travel,
                    show_back,
                    flash: 0.0,
                }
            }
            Self::Slide(delta) => {
                let bank = (-delta.x / 400.0).clamp(-1.0, 1.0);
                CardPose3d {
                    offset_px: delta * travel - Vec2::Y * arc * 26.0,
                    lift_z: 0.95 * arc,
                    scale: 1.0 + 0.06 * arc,
                    rot_x: 0.12 * arc,
                    rot_y: bank * 0.24 * arc,
                    rot_z: -0.04 * bank * arc,
                    show_back: false,
                    flash: 0.0,
                }
            }
            Self::Stamp => CardPose3d {
                offset_px: Vec2::ZERO,
                lift_z: 0.65 * arc,
                scale: 1.0 + 0.11 * arc * (1.0 - t * 0.4),
                rot_x: -0.10 * arc,
                rot_y: 0.0,
                rot_z: 0.0,
                show_back: false,
                flash: (1.0 - t) * 0.72,
            },
            Self::Fire => CardPose3d {
                offset_px: Vec2::new(0.0, -10.0 * arc),
                lift_z: 0.62 * arc,
                scale: 1.0 + 0.065 * arc,
                rot_x: -0.09 * arc,
                rot_y: 0.0,
                rot_z: 0.0,
                show_back: false,
                flash: arc * 0.25,
            },
        }
    }
}

#[derive(Component)]
pub(crate) struct RisingNote {
    start: f32,
}

#[derive(Resource, Default)]
pub(crate) struct Motion {
    pub(crate) start: f32,
    pub(crate) faces: Vec<(Area, Beat)>,
    pub(crate) notes: Vec<(Vec2, String, u32)>,
    pub(crate) trails: Vec<(Vec2, Vec2, BeamKind, u32)>,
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
                        .push((square(true, i), Beat::Deal(i as f32 * 0.025)));
                }
            }
            (Choice::Offer(i), Cell(j)) => {
                self.slide(shop_ui::offer_area(i), cell(j));
            }
            (Choice::Owned(i), Cell(j)) => {
                self.slide(cell(i), cell(j));
                self.slide(cell(j), cell(i));
            }
            (Choice::Pair(i, j), Confirm) => {
                self.faces.push((cell(i), Beat::Stamp));
                self.trails
                    .push((cell(j).center(), cell(i).center(), BeamKind::Buff, GOLD));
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
            .fold(0.0, f32::max);
        self.until = now
            + length.max(if !self.notes.is_empty() {
                0.76
            } else if !self.trails.is_empty() {
                0.52
            } else {
                0.0
            });
    }

    fn deal(&mut self) {
        for i in 0..6 {
            self.faces
                .push((shop_ui::offer_area(i), Beat::Deal(i as f32 * 0.045)));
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
                let blocked = tick.after[1 - side].blocked - tick.before[1 - side].blocked;
                let origin = Vec2::new(at(0).0 + 415., 420.);
                let score_dst = Vec2::new(960., 175.);
                if blocked > 0 {
                    let opp_shield = Vec2::new(square(side == 0, 0).0 + 700., 28.);
                    self.trails.push((
                        origin,
                        opp_shield,
                        BeamKind::SettlementShield,
                        BeamKind::SettlementShield.default_color(),
                    ));
                }
                if score > 0 {
                    self.trails
                        .push((origin, score_dst, BeamKind::SettlementScore, GOLD));
                }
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
                    self.trails
                        .push((at(i).center(), at(j).center(), BeamKind::Handoff, GOLD));
                }
            }
        }
        for event in &tick.events {
            if let (Some(src), Some(to)) = (event.source, event.target)
                && src.at != to
            {
                let kind = match event.effect {
                    Effect::Curse(_) => BeamKind::Curse,
                    Effect::BreakShield(_) => BeamKind::BreakShield,
                    Effect::StealMana(_) => BeamKind::Steal,
                    Effect::Damage(_) => BeamKind::Damage,
                    _ => BeamKind::Buff,
                };
                let line = (
                    square(src.at.side == 1, src.at.cell).center(),
                    square(to.side == 1, to.cell).center(),
                    kind,
                    ink(src.id),
                );
                if !self.trails.contains(&line) {
                    self.trails.push(line);
                }
            }
        }
    }

    pub(crate) fn beat_for(&self, area: Area) -> Option<Beat> {
        self.faces.iter().find(|(a, _)| *a == area).map(|(_, b)| *b)
    }

    /// Converts transient motion trails into active 3D `Beam`s at time `now`.
    pub(crate) fn active_beams(&self, now: f32) -> Vec<Beam> {
        let age = (now - self.start).max(0.0);
        if age >= 0.54 || self.trails.is_empty() {
            return Vec::new();
        }
        let progress = (age / 0.50).clamp(0.0, 1.0);
        self.trails
            .iter()
            .map(|&(from, to, kind, c)| Beam {
                from,
                to,
                kind,
                progress,
                color: Some(c),
                label: None,
            })
            .collect()
    }

    pub(crate) fn spawn_notes(&self, root: &mut ChildSpawnerCommands, art: &Art) {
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
                RisingNote { start: self.start },
                UiTransform::IDENTITY,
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

pub(crate) fn animate_notes(
    now: f32,
    mut notes: Query<(&RisingNote, &mut UiTransform)>,
) {
    for (note, mut pose) in &mut notes {
        let t = ((now - note.start) / 0.76).clamp(0.0, 1.0);
        let next = if t >= 1.0 {
            UiTransform::from_scale(Vec2::ZERO)
        } else {
            let scale = (t * 9.0).min(1.0).min((1.0 - t) * 6.0);
            UiTransform {
                translation: Val2::px(0.0, -52.0 * t),
                scale: Vec2::splat(scale),
                rotation: Rot2::IDENTITY,
            }
        };
        pose.set_if_neq(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deal_flip_swaps_edge_on_and_never_exceeds_90_degrees() {
        let beat = Beat::Deal(0.0);
        let dur = beat.duration();
        let before = beat.pose3d(dur * 0.25);
        assert!(before.show_back);
        assert!(before.rot_y > 0.0 && before.rot_y < FRAC_PI_2);

        let edge_pre = beat.pose3d(dur * 0.49);
        assert!(edge_pre.show_back);
        assert!(edge_pre.rot_y <= FRAC_PI_2 + 1e-4);

        let edge_post = beat.pose3d(dur * 0.51);
        assert!(!edge_post.show_back);
        assert!(edge_post.rot_y >= -FRAC_PI_2 - 1e-4 && edge_post.rot_y < 0.0);

        let done = beat.pose3d(dur);
        assert_eq!(done, CardPose3d::default());
    }

    #[test]
    fn cards_land_cleanly_at_rest() {
        for beat in [
            Beat::Deal(0.2),
            Beat::Slide(Vec2::new(-212., 298.)),
            Beat::Fire,
            Beat::Stamp,
        ] {
            assert_ne!(beat.pose3d(beat.duration() * 0.6), CardPose3d::default());
            assert_eq!(beat.pose3d(beat.duration()), CardPose3d::default());
        }
    }
}
