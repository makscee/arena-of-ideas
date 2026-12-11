use crate::portrait::hash21_u32;
use serde::{Deserialize, Serialize};

/// ============================================================================
/// UNIFIED ARBITRARY-ANGLE FUSION SPLIT (`FusionSeam`)
///
/// Works cleanly at ANY angle 0°..360° across:
///   1. Card Chrome (640x896)
///   2. Portrait Aperture (516x332, locked to the exact same 2x2 pixel-art grid!)
///   3. Tier Octagon (mirrors the exact same split normal locally around (320, 506)!)
///   4. Color-Locked Origin Lineage Nameplates + Angle-Driven Connector Tabs!
///
/// Angle convention (`angle_deg`):
///   0°   = Vertical   (Color 1 Left      | Color 2 Right)
///   28°  = Diagonal   (Color 1 Top-Left  | Color 2 Bottom-Right)
///   90°  = Horizontal (Color 1 Top       | Color 2 Bottom)
///  -35°  = Rev Diag   (Color 1 Bot-Left  | Color 2 Top-Right)
///  180°  = Swapped Vertical (Color 2 Left | Color 1 Right)
/// ============================================================================

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FusionSplitSpec {
    /// Split normal angle in degrees (any angle 0..360 or -180..180)
    #[serde(default)]
    pub angle_deg: f32,
    /// Staircase pixel-art fracture jitter amplitude in card pixels (0..=24)
    #[serde(default = "default_jag")]
    pub jag_amp: f32,
    /// Tangent bucket length in card pixels (10..=48)
    #[serde(default = "default_step")]
    pub step_px: f32,
    #[serde(default)]
    pub seed: u32,
}

fn default_jag() -> f32 { 12.0 }
fn default_step() -> f32 { 16.0 }

impl Default for FusionSplitSpec {
    fn default() -> Self {
        Self { angle_deg: 0.0, jag_amp: 12.0, step_px: 16.0, seed: 42 }
    }
}

impl FusionSplitSpec {
    /// Maps legacy `seam_mode` (0 = Vertical, 1 = Diagonal, 2 = Horizontal) cleanly to degrees.
    pub fn from_legacy_mode(mode: u8, seed: u32) -> Self {
        let angle_deg = match mode {
            0 => 0.0,
            1 => 28.0,
            _ => 90.0,
        };
        Self { angle_deg, jag_amp: 12.0, step_px: 16.0, seed }
    }
}

#[derive(Clone, Copy)]
pub struct FusionSeam {
    pub nx: f32,
    pub ny: f32,
    pub tx: f32,
    pub ty: f32,
    pub jag_amp: f32,
    pub step_px: f32,
    pub seed: u32,
}

impl FusionSeam {
    pub fn new(spec: FusionSplitSpec) -> Self {
        let rad = spec.angle_deg.to_radians();
        let (nx, ny) = (rad.cos(), rad.sin());
        let (tx, ty) = (-ny, nx);
        Self {
            nx,
            ny,
            tx,
            ty,
            jag_amp: spec.jag_amp.clamp(0.0, 24.0),
            step_px: spec.step_px.clamp(8.0, 48.0),
            seed: spec.seed,
        }
    }

    /// Evaluates side (0 = Color 1, 1 = Color 2) at 640x896 card coordinates,
    /// snapped strictly to the 2x2 pixel-art cell grid and anchored at Portrait Center (320, 302).
    #[inline]
    pub fn side_at_card(&self, x: f32, y: f32) -> u8 {
        let gx = ((x as i32) & !1) as f32 + 1.0;
        let gy = ((y as i32) & !1) as f32 + 1.0;
        let rx = gx - 320.0;
        let ry = gy - 302.0;

        let s_norm = rx * self.nx + ry * self.ny;
        let s_tang = rx * self.tx + ry * self.ty;

        let bucket = ((s_tang + 4096.0) / self.step_px).floor() as u32;
        let j = (hash21_u32(bucket, 7, self.seed) - 0.5) * 2.0 * self.jag_amp;
        let j_snap = (j / 6.0).round() * 6.0;

        let d = s_norm + j_snap;
        if d > 0.0 || (d == 0.0 && s_tang >= 0.0) { 1 } else { 0 }
    }

    /// True if this 2x2 card cell touches the opposite side across a 4-neighbor step!
    /// Produces an exact, crisp 1-cell (2px) bevel seam at EVERY angle without gaps or fat blobs.
    #[inline]
    pub fn is_seam_edge(&self, x: f32, y: f32) -> bool {
        let s = self.side_at_card(x, y);
        self.side_at_card(x + 2.0, y) != s
            || self.side_at_card(x - 2.0, y) != s
            || self.side_at_card(x, y + 2.0) != s
            || self.side_at_card(x, y - 2.0) != s
    }

    /// Local angle-matched split inside the Tier Octagon centered at (320, 506).
    /// Repeats the exact same split normal `(nx, ny)` so vertical splits L/R,
    /// diagonal splits diagonally, and horizontal (90°) splits Top = C1 / Bottom = C2!
    #[inline]
    pub fn tier_side(&self, x: f32, y: f32) -> (u8, bool) {
        let gx = ((x as i32) & !1) as f32 + 1.0;
        let gy = ((y as i32) & !1) as f32 + 1.0;
        let rx = gx - 320.0;
        let ry = gy - 506.0;
        let d = rx * self.nx + ry * self.ny;
        let t = rx * self.tx + ry * self.ty;
        let side = if d > 0.0 || (d == 0.0 && t >= 0.0) { 1 } else { 0 };
        // Crisp 1-cell local edge inside octagon rim
        let s_r = if (rx + 2.0) * self.nx + ry * self.ny > 0.0 { 1 } else { 0 };
        let s_d = if rx * self.nx + (ry + 2.0) * self.ny > 0.0 { 1 } else { 0 };
        let on_seam = s_r != side || s_d != side;
        (side, on_seam)
    }

    /// Deterministic Left/Right origin nameplate assignment for any angle 0..360:
    /// - If C1 is Left, Top-Left, Bottom-Left, or Top (`nx >= -1e-4`): Left = C1, Right = C2.
    /// - Otherwise (`nx < -1e-4`): Left = C2, Right = C1.
    ///
    /// Returns `(left_is_c1, left_tab_dy, right_tab_dy)` where `tab_dy` smoothly shifts
    /// the Tier connector tabs up/down by `∓8 * sin(θ)` so at 90° horizontal, the Top color's
    /// nameplate visibly links into the Top half of the Tier octagon and Bottom links into Bottom!
    #[inline]
    pub fn lineage_layout(&self) -> (bool, f32, f32) {
        let c1_left = self.nx >= -1e-4;
        if c1_left {
            (true, -8.0 * self.ny, 8.0 * self.ny)
        } else {
            (false, 8.0 * self.ny, -8.0 * self.ny)
        }
    }
}
