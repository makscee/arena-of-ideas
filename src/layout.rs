//! Shared design space for the Forge UI and its 3D card preview.

use bevy::prelude::*;

pub const DESIGN_W: f32 = 1920.0;
pub const DESIGN_H: f32 = 1080.0;
/// Design pixels per world unit on the card rest plane.
pub const PX_PER_UNIT: f32 = 100.0;

pub const CARD_WIDTH_PX: f32 = 224.0;

/// Vertical field of view is fitted per frame; the camera stays at this distance.
pub const CAM_Z: f32 = 18.8;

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
    fn a_16_9_window_shows_exactly_1080_design_px() {
        let fov = fit_fov(Vec2::new(1600.0, 900.0));
        let visible = 2.0 * CAM_Z * (fov * 0.5).tan() * PX_PER_UNIT;
        assert!((visible - DESIGN_H).abs() < 0.01);
        // A narrower window letterboxes vertically instead of cropping the preview.
        let narrow = fit_fov(Vec2::new(1200.0, 900.0));
        assert!(narrow > fov);
    }
}
