//! Shared battlefield coordinate system (`Field`, `Lineup`, `Controls`) used verbatim
//! by both the ordinary `arena` binary and `arena-review` so unit positions, scale,
//! phone layout, and lunge/recoil geometry match pixel-for-pixel.
use crate::unit_visual::{BADGE_OFFSET, BADGE_RADIUS, UnitPose};
use arena_core::timeline::{HOME, UnitSample};
use bevy::prelude::*;

pub const TUNE_PANEL: f32 = 286.;
pub const TUNE_WIDE: f32 = 760.;
pub const TUNE_BOTTOM: f32 = 0.44;
pub const PITCH: f32 = 3.55;
pub const MARGIN: f32 = 1.7;

/// Keep the full seek hit area clear, including the space above the line.
/// Short windows use a single row of smaller buttons under the timeline.
pub struct Controls {
    pub tools_y: f32,
    pub wrap_presets: bool,
    pub seek_top: f32,
}

impl Controls {
    pub const MARGIN: f32 = 10.;
    pub const BUTTON: f32 = 32.;
    pub const PLAY: f32 = 36.;
    pub const GAP: f32 = 4.;
    pub const SEEK: f32 = 24.;

    pub fn new(stage: Vec2) -> Self {
        let tools_y = if stage.x < 602. {
            Self::MARGIN + Self::BUTTON + 5.
        } else {
            Self::MARGIN
        };
        let wrap_presets = stage.x < 434. && stage.y >= 450.;
        let extra = if wrap_presets {
            Self::BUTTON + Self::GAP
        } else {
            0.
        };
        let seek_top = stage.y - Self::MARGIN - Self::PLAY - Self::GAP - Self::SEEK - extra;
        Self {
            tools_y,
            wrap_presets,
            seek_top,
        }
    }

    pub fn clearance(&self, center: f32) -> f32 {
        (center - self.header_bottom()).min(self.seek_top - center)
    }

    pub fn header_bottom(&self) -> f32 {
        self.tools_y + Self::BUTTON
    }
}

#[derive(Resource, Clone, Copy, Debug)]
pub struct Lineup(pub [usize; 2]);

impl Default for Lineup {
    fn default() -> Self {
        Self([1, 1])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub center: Vec2,
    pub fronts: [Vec2; 2],
    pub radius: f32,
    pub counts: [usize; 2],
    pub stacked: bool,
}

impl Field {
    pub fn radius(&self) -> f32 {
        self.radius
    }

    pub fn center(&self) -> Vec2 {
        self.center
    }

    pub fn is_stacked(&self) -> bool {
        self.stacked
    }

    /// Uniformly zoom the battlefield around `self.center` (keeps GPU unit shaders,
    /// egui stat badges, hover hitboxes, and VFX curves pixel-locked together).
    pub fn with_zoom(mut self, zoom: f32) -> Self {
        let z = zoom.clamp(0.5, 2.5);
        if (z - 1.0).abs() > 1e-4 {
            self.radius *= z;
            for f in &mut self.fronts {
                *f = self.center + (*f - self.center) * z;
            }
        }
        self
    }

    pub fn stage_size(window: Vec2, tuning_open: bool) -> Vec2 {
        if !tuning_open {
            window
        } else if window.x >= TUNE_WIDE {
            Vec2::new((window.x - TUNE_PANEL).max(200.), window.y)
        } else {
            Vec2::new(
                window.x,
                (window.y * (1. - TUNE_BOTTOM))
                    .max(252.)
                    .min((window.y - 96.).max(160.)),
            )
        }
    }

    pub fn new(size: Vec2, lineup: &Lineup) -> Self {
        let [left, right] = [lineup.0[0].max(1), lineup.0[1].max(1)];
        let width = size.x * 0.96;
        let controls = Controls::new(size);
        let space = controls.clearance(size.y * 0.5);
        let row_limit = ((space - 4.) / (MARGIN * 1.08)).max(1.);
        let stacked_limit = ((space - 20.) / 9.2).max(1.);
        let longest = left.max(right) as f32;
        let rows_radius = (width / (2. * MARGIN + PITCH * (longest - 1.))).min(stacked_limit);
        let span = 2. * (HOME + MARGIN + PITCH * (longest - 1.));
        let radius = (width / span).min(row_limit).min(size.y * 0.165);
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
                counts: [left, right],
                stacked: true,
            };
        }
        Self::row(size * 0.5, radius, [left, right])
    }

    pub fn lab(size: Vec2) -> Self {
        Self::row(
            size * Vec2::new(0.5, 0.445),
            (size.x / 7.4).min(size.y * 0.165),
            [1, 1],
        )
    }

    pub fn row(center: Vec2, radius: f32, counts: [usize; 2]) -> Self {
        let offset = Vec2::X * (HOME * radius);
        Self {
            center,
            fronts: [center - offset, center + offset],
            radius,
            counts,
            stacked: false,
        }
    }

    pub fn side_direction(side: usize) -> f32 {
        if side == 0 { -1. } else { 1. }
    }

    pub fn contact_side(&self, side: usize) -> f32 {
        let dir = Self::side_direction(side);
        if self.stacked { -dir } else { dir }
    }

    pub fn rank_pos(&self, side: usize, rank: f32) -> Vec2 {
        self.fronts[side] + Vec2::X * (Self::side_direction(side) * self.radius * PITCH * rank)
    }

    pub fn front_position(&self, side: usize, raw_distance: f32) -> Vec2 {
        let home = self.fronts[side];
        let contact = self.center + Vec2::X * (self.contact_side(side) * self.radius);
        let distance = if !self.stacked && raw_distance > HOME {
            let max_pull = if self.counts[side] > 1 {
                (PITCH - 2. * (BADGE_OFFSET + BADGE_RADIUS) - 0.1).clamp(0.15, 0.78)
            } else {
                0.78
            };
            raw_distance.min(HOME + max_pull)
        } else {
            raw_distance
        };
        let progress = (HOME - distance) / (HOME - 1.);
        if self.stacked {
            if progress >= 0.0 {
                let across = progress.powi(3);
                home + (contact - home) * Vec2::new(across, progress)
            } else {
                let pull_y = progress * (contact.y - home.y) * 0.22;
                home + Vec2::new(0., pull_y)
            }
        } else {
            home + (contact - home) * Vec2::new(progress, progress)
        }
    }

    pub fn anchor_for_sample(&self, side: usize, sample: &UnitSample) -> Vec2 {
        if let Some(d) = sample.front_distance {
            self.front_position(side, d)
        } else {
            self.rank_pos(side, sample.rank)
        }
    }

    pub fn pose_for_sample(
        &self,
        side: usize,
        sample: &UnitSample,
        weight: f32,
    ) -> Option<UnitPose> {
        if !sample.visible {
            return None;
        }
        let mut center = self.anchor_for_sample(side, sample);
        let w = weight.clamp(0.3, 2.2);
        center.y += sample.jitter_y * self.radius;
        center.y -= sample.hop * self.radius * (0.10 + 0.04 * w.min(1.8));
        Some(UnitPose {
            center,
            radius: self.radius * sample.scale,
            stretch: Vec2::new(sample.stretch[0], sample.stretch[1]),
            rotation: sample.rotation,
        })
    }
}
