//! The 16:9 board in one 1920×1080 design space (Council R4).
//!
//! Every position on the board is authored in design pixels (origin top-left, y down).
//! The 3D camera is fitted so the card rest plane (z = 0) shows exactly this space,
//! at 100 design px per world unit, and the UI overlay uses the same pixels via `UiScale`.

use bevy::prelude::*;

pub const DESIGN_W: f32 = 1920.0;
pub const DESIGN_H: f32 = 1080.0;
/// Design pixels per world unit on the card rest plane.
pub const PX_PER_UNIT: f32 = 100.0;

pub const LANES: usize = 5;
pub const GUTTER: f32 = 318.0;
pub const LANE_W: f32 = 224.0;
pub const LANE_H: f32 = 314.0;
/// Space between lanes: (1920 − 2·318 − 5·224) / 4.
pub const LANE_GAP: f32 = (DESIGN_W - 2.0 * GUTTER - LANES as f32 * LANE_W) / (LANES as f32 - 1.0);

/// Row centres (design y): Enemy on top, You below.
pub const ENEMY_ROW_Y: f32 = 249.0;
pub const YOU_ROW_Y: f32 = 753.0;
/// The brass midline between the rows; the prep tray sits on it.
pub const MID_Y: f32 = (ENEMY_ROW_Y + YOU_ROW_Y) * 0.5;

/// Prep tray: the Foundation cards wait half-size between the rows.
pub const TRAY_SCALE: f32 = 0.52;
pub const TRAY_PITCH: f32 = 134.0;
/// The tray stays between the gutters; a long hand overlaps a little, like a fanned hand.
pub const TRAY_SPAN: f32 = DESIGN_W - 2.0 * GUTTER - LANE_W * TRAY_SCALE;

/// Vertical field of view is fitted per frame; the camera stays at this distance.
pub const CAM_Z: f32 = 18.8;

pub fn lane_x(lane: usize) -> f32 {
    GUTTER + LANE_W * 0.5 + lane as f32 * (LANE_W + LANE_GAP)
}

pub fn tray_x(slot: usize, count: usize) -> f32 {
    let pitch = if count > 1 {
        TRAY_PITCH.min(TRAY_SPAN / (count as f32 - 1.0))
    } else {
        TRAY_PITCH
    };
    DESIGN_W * 0.5 + (slot as f32 - (count as f32 - 1.0) * 0.5) * pitch
}

/// Design pixel → world position on the rest plane (z = 0).
pub fn to_world(p: Vec2) -> Vec2 {
    Vec2::new(p.x - DESIGN_W * 0.5, DESIGN_H * 0.5 - p.y) / PX_PER_UNIT
}

/// World position at depth `z` that appears at design pixel `p` through the camera.
pub fn to_world_at(p: Vec2, z: f32) -> Vec2 {
    to_world(p) * ((CAM_Z - z) / CAM_Z)
}

/// Uniform scale of the design space inside a window of logical size `win`.
pub fn fit_scale(win: Vec2) -> f32 {
    (win.x / DESIGN_W).min(win.y / DESIGN_H).max(0.01)
}

/// Vertical FOV that shows the design space on the rest plane, letterboxed to fit.
pub fn fit_fov(win: Vec2) -> f32 {
    let k = fit_scale(win);
    let visible_h = win.y / k / PX_PER_UNIT;
    2.0 * (visible_h * 0.5 / CAM_Z).atan()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanes_fill_the_space_between_gutters() {
        assert!((LANE_GAP - 41.0).abs() < 1e-4);
        assert!((lane_x(0) - LANE_W * 0.5 - GUTTER).abs() < 1e-4);
        assert!((lane_x(4) + LANE_W * 0.5 - (DESIGN_W - GUTTER)).abs() < 1e-4);
    }

    #[test]
    fn rows_do_not_overlap_and_leave_room_for_the_tray() {
        const GAP: f32 = (YOU_ROW_Y - LANE_H * 0.5) - (ENEMY_ROW_Y + LANE_H * 0.5);
        const { assert!(GAP > LANE_H * TRAY_SCALE, "tray cards must fit between rows") };
        const { assert!(YOU_ROW_Y + LANE_H * 0.5 < DESIGN_H - 120.0, "dock stays clear") };
    }

    #[test]
    fn a_full_hand_of_12_stays_between_the_gutters() {
        let half = LANE_W * TRAY_SCALE * 0.5;
        assert!(tray_x(0, 12) - half >= GUTTER - 1e-3);
        assert!(tray_x(11, 12) + half <= DESIGN_W - GUTTER + 1e-3);
        assert!(
            (tray_x(1, 6) - tray_x(0, 6) - TRAY_PITCH).abs() < 1e-4,
            "short hands keep the pitch"
        );
    }

    #[test]
    fn design_centre_is_world_origin() {
        assert_eq!(to_world(Vec2::new(960.0, 540.0)), Vec2::ZERO);
        assert_eq!(to_world(Vec2::new(1060.0, 440.0)), Vec2::new(1.0, 1.0));
    }

    #[test]
    fn a_16_9_window_shows_exactly_1080_design_px() {
        let fov = fit_fov(Vec2::new(1600.0, 900.0));
        let visible = 2.0 * CAM_Z * (fov * 0.5).tan() * PX_PER_UNIT;
        assert!((visible - DESIGN_H).abs() < 0.01);
        // A narrower window letterboxes vertically instead of cropping lanes.
        let narrow = fit_fov(Vec2::new(1200.0, 900.0));
        assert!(narrow > fov);
    }
}
