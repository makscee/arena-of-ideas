use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Fully data-driven frame styling — adding a 6th color requires ZERO Rust edits!
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrameStyle {
    pub chamfer_outer: bool,
    /// subtle_hatch | micro_rib | scanline | edge_stipple | vram_grid_hatch
    pub body_pattern: String,
    /// stipple_double | forged_rib | ghost_offset | stipple_single | hatch_double
    pub rail_style: String,
    /// filigree_ticks | crosshair | pixel_socket | none
    pub corner_ornament: String,
    /// stepped_temple | stepped_nested | chamfer | rect | eroded_notches
    pub aperture_style: String,
    /// none | scanline_tint | vram_grid
    pub aperture_interior: String,
    /// dark_bar | forged_gash | scanline_bar | dropout_bar
    pub divider_style: String,
    pub hollow_divider_mark: bool,
    /// l_bracket | crosshair | none
    pub paper_corner: String,
    /// none | shear_notches | cellular_lichen | vram_erosion
    pub artifact: String,
    pub aura_bloom: bool,
    pub use_aura_rail_on_unit: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PaletteFile {
    #[serde(default)]
    pub _source: Option<String>,
    pub common: CommonPalette,
    pub colors: BTreeMap<String, ColorPalette>,
}

impl PaletteFile {
    /// Looks up a faction color palette by id, accepting legacy `"gold"` as an alias for `"solar"`
    /// (and vice versa) so existing Portrait Forge assets and external callers stay compatible.
    pub fn resolve_color(&self, id: &str) -> Option<&ColorPalette> {
        self.colors.get(id).or_else(|| match id {
            "gold" => self.colors.get("solar"),
            "solar" => self.colors.get("gold"),
            _ => None,
        })
    }

    pub fn has_color(&self, id: &str) -> bool {
        self.resolve_color(id).is_some()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommonPalette {
    pub aperture_bg: String,
    pub outline_black: String,
    pub paper_base: String,
    pub paper_grain: String,
    pub paper_ink: String,
    pub paper_rule: String,
    pub name_ivory: String,
    pub aura_text_cream: String,
    pub credit_muted: String,
    pub pwr_hi: String,
    pub pwr_lo: String,
    pub pwr_rim: String,
    pub hp_hi: String,
    pub hp_lo: String,
    pub hp_rim: String,
    pub damage_light: String,
    pub damage_dark: String,
    pub power_light: String,
    pub power_dark: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
pub struct MaterialFlags {
    #[serde(default)]
    pub steel_portrait: bool,
    #[serde(default)]
    pub wire_capable: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ColorPalette {
    pub label: String,
    pub subtitle: String,
    pub margin: String,
    pub body: String,
    pub body_hi: String,
    pub mid: String,
    pub trim: String,
    pub trim_hi: String,
    pub glow: String,
    pub tier_bg: String,
    pub aura_body: String,
    pub aura_rail: String,
    pub text_accent: String,
    pub aura_text_accent: String,
    pub paper_corner_color: String,
    #[serde(default)]
    pub material: MaterialFlags,
    pub frame_style: FrameStyle,
}

// ============================================================================
// STRICT PORTRAIT SCENE SCHEMA (REJECTS UNKNOWN FIELDS & DEGENERATE GEOMETRY)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraPreset {
    #[serde(rename = "hero_3q")]
    Hero3q,
    LowHeroic,
    Iso,
    #[serde(rename = "front_3q")]
    Front3q,
    TopRing,
}

impl Default for CameraPreset {
    fn default() -> Self { Self::Hero3q }
}

pub const ALL_CAMERAS: [CameraPreset; 5] = [
    CameraPreset::Hero3q, CameraPreset::LowHeroic, CameraPreset::Iso, CameraPreset::Front3q, CameraPreset::TopRing,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CompositionPreset {
    Centered,
    Rising,
    Diagonal,
    SplitPair,
}

impl Default for CompositionPreset {
    fn default() -> Self { Self::Centered }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PartRole {
    Solid,
    DarkSolid,
    Wire,
    Glow,
}

impl Default for PartRole {
    fn default() -> Self { Self::Solid }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitScene {
    #[serde(default)]
    pub camera: CameraPreset,
    #[serde(default)]
    pub composition: CompositionPreset,
    #[serde(default = "default_fill")]
    pub fill: f32,
    #[serde(default)]
    pub wire_primary: bool,
    pub parts: Vec<PartSpec>,
    #[serde(default)]
    pub effects: Vec<EffectSpec>,
}

fn default_fill() -> f32 { 0.70 }
fn default_pos() -> [f32; 3] { [0.0, 0.0, 0.0] }
fn default_rot() -> [f32; 3] { [0.0, 0.0, 0.0] }
fn default_scale() -> [f32; 3] { [1.0, 1.0, 1.0] }
fn default_sides() -> u32 { 6 }
fn default_segments() -> u32 { 20 }
fn default_spikes() -> u32 { 7 }
fn default_depth() -> f32 { 0.28 }
fn default_bevel() -> f32 { 0.04 }
fn default_r() -> f32 { 0.35 }
fn default_h() -> f32 { 1.1 }
fn default_size() -> f32 { 0.22 }
fn default_one() -> f32 { 1.0 }
fn default_half() -> f32 { 0.5 }
fn default_slash_thick() -> f32 { 4.0 }
fn default_axis_z() -> String { "z".to_string() }
fn default_corner() -> String { "tl".to_string() }
fn default_taper() -> String { "both".to_string() }

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum PartSpec {
    Prism {
        #[serde(default = "default_sides")] sides: u32,
        #[serde(default = "default_r")] r_top: f32,
        #[serde(default = "default_r")] r_bot: f32,
        #[serde(default = "default_h")] height: f32,
        #[serde(default = "default_pos")] pos: [f32; 3],
        #[serde(default = "default_rot")] rot: [f32; 3],
        #[serde(default = "default_scale")] scale: [f32; 3],
        #[serde(default)] role: PartRole,
    },
    Extrude {
        poly: Vec<[f32; 2]>,
        #[serde(default = "default_depth")] depth: f32,
        #[serde(default = "default_bevel")] bevel: f32,
        #[serde(default)] mirror_x: bool,
        #[serde(default = "default_pos")] pos: [f32; 3],
        #[serde(default = "default_rot")] rot: [f32; 3],
        #[serde(default = "default_scale")] scale: [f32; 3],
        #[serde(default)] role: PartRole,
    },
    Ring {
        r_outer: f32,
        r_inner: f32,
        #[serde(default = "default_depth")] height: f32,
        #[serde(default = "default_segments")] segments: u32,
        #[serde(default)] gap_deg: f32,
        #[serde(default = "default_pos")] pos: [f32; 3],
        #[serde(default = "default_rot")] rot: [f32; 3],
        #[serde(default = "default_scale")] scale: [f32; 3],
        #[serde(default)] role: PartRole,
    },
    Crown {
        r_outer: f32,
        r_inner: f32,
        base_h: f32,
        spike_h: f32,
        #[serde(default = "default_spikes")] spikes: u32,
        #[serde(default = "default_pos")] pos: [f32; 3],
        #[serde(default = "default_rot")] rot: [f32; 3],
        #[serde(default = "default_scale")] scale: [f32; 3],
        #[serde(default)] role: PartRole,
    },
    Lathe {
        profile: Vec<[f32; 2]>,
        #[serde(default = "default_segments")] segments: u32,
        #[serde(default = "default_pos")] pos: [f32; 3],
        #[serde(default = "default_rot")] rot: [f32; 3],
        #[serde(default = "default_scale")] scale: [f32; 3],
        #[serde(default)] role: PartRole,
    },
    Hull {
        points: Vec<[f32; 3]>,
        #[serde(default = "default_pos")] pos: [f32; 3],
        #[serde(default = "default_rot")] rot: [f32; 3],
        #[serde(default = "default_scale")] scale: [f32; 3],
        #[serde(default)] role: PartRole,
    },
    WireCube {
        #[serde(default = "default_size")] size: f32,
        #[serde(default = "default_pos")] pos: [f32; 3],
        #[serde(default = "default_rot")] rot: [f32; 3],
        #[serde(default = "default_scale")] scale: [f32; 3],
        #[serde(default)] role: PartRole,
    },
    RadialArray {
        count: u32,
        #[serde(default)] radius: f32,
        #[serde(default = "default_axis_z")] axis: String,
        #[serde(default)] start_deg: f32,
        #[serde(default = "default_pos")] pos: [f32; 3],
        #[serde(default = "default_rot")] rot: [f32; 3],
        item: Box<PartSpec>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum EffectSpec {
    GlareSweep { #[serde(default = "default_corner")] corner: String },
    AxisHairline,
    Slash {
        #[serde(default = "default_half")] y: f32,
        #[serde(default)] slope: f32,
        #[serde(default)] x0: f32,
        #[serde(default = "default_one")] x1: f32,
        #[serde(default = "default_slash_thick")] thickness: f32,
        #[serde(default = "default_taper")] taper: String,
        #[serde(default)] use_secondary: bool,
    },
    GhostEcho {
        #[serde(default)] dx: f32,
        #[serde(default)] dy: f32,
        #[serde(default)] ry: f32,
        #[serde(default)] rz: f32,
    },
    Dissolve {
        #[serde(default = "default_half")] start: f32,
        #[serde(default)] secondary_only: bool,
    },
    StaticRain,
    ScanStreaks,
    Specks { #[serde(default = "default_one")] density: f32 },
}

// ============================================================================
// STRICT GEOMETRIC & DEGENERATE-MESH LINT VALIDATOR
// ============================================================================

fn segs_intersect(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let orient = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (o1, o2, o3, o4) = (orient(a, b, c), orient(a, b, d), orient(c, d, a), orient(c, d, b));
    (o1 * o2 < -1e-6) && (o3 * o4 < -1e-6)
}

pub fn poly_signed_area(pts: &[[f32; 2]]) -> f32 {
    let mut a = 0.0;
    for i in 0..pts.len() {
        let j = (i + 1) % pts.len();
        a += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1];
    }
    a * 0.5
}

pub fn mirror_poly(poly: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut merged = poly.to_vec();
    for p in poly.iter().rev() {
        let mp = [-p[0], p[1]];
        if let Some(last) = merged.last() {
            if (last[0] - mp[0]).hypot(last[1] - mp[1]) < 1e-4 { continue; }
        }
        merged.push(mp);
    }
    if merged.len() > 2 {
        let (f, l) = (merged[0], *merged.last().unwrap());
        if (f[0] - l[0]).hypot(f[1] - l[1]) < 1e-4 { merged.pop(); }
    }
    merged
}

pub fn check_polygon_valid(poly: &[[f32; 2]]) -> Result<(), String> {
    if poly.len() < 3 { return Err("poly must have at least 3 vertices".into()); }
    if poly.len() > 64 { return Err("poly cannot exceed 64 vertices".into()); }
    let area = poly_signed_area(poly).abs();
    if area < 0.002 {
        return Err(format!("poly is collinear or degenerate (|area| = {area:.5} < 0.002)"));
    }
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-4 {
            return Err(format!("poly has zero-length edge at vertex {i}"));
        }
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 { continue; }
            if segs_intersect(a, b, poly[j], poly[(j + 1) % n]) {
                return Err(format!("poly self-intersects between edges {i} and {j}"));
            }
        }
    }
    Ok(())
}

fn check_pos(pos: [f32; 3], field: &str, errs: &mut Vec<String>) {
    for (ax, v) in pos.iter().enumerate() {
        if !v.is_finite() || v.abs() > 1.25 {
            errs.push(format!("{field}[{ax}] = {v} out of range [-1.25, 1.25]"));
        }
    }
}

fn check_scale(scale: [f32; 3], field: &str, errs: &mut Vec<String>) {
    for (ax, v) in scale.iter().enumerate() {
        if !v.is_finite() || *v <= 0.02 || *v > 3.0 {
            errs.push(format!("{field}[{ax}] = {v} must be in (0.02, 3.0]"));
        }
    }
}

fn check_hull_non_coplanar(pts: &[[f32; 3]]) -> Result<(), String> {
    if pts.len() < 4 || pts.len() > 32 {
        return Err("points must have 4..=32 vertices".into());
    }
    let p0 = pts[0];
    let mut max_vol = 0.0f32;
    for i in 1..pts.len() {
        let a = [pts[i][0] - p0[0], pts[i][1] - p0[1], pts[i][2] - p0[2]];
        for j in (i + 1)..pts.len() {
            let b = [pts[j][0] - p0[0], pts[j][1] - p0[1], pts[j][2] - p0[2]];
            let cx = [a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]];
            for k in (j + 1)..pts.len() {
                let c = [pts[k][0] - p0[0], pts[k][1] - p0[1], pts[k][2] - p0[2]];
                let v = (cx[0]*c[0] + cx[1]*c[1] + cx[2]*c[2]).abs();
                if v > max_vol { max_vol = v; }
            }
        }
    }
    if max_vol < 1e-4 {
        return Err("hull points are coplanar or degenerate (volume ≈ 0)".into());
    }
    Ok(())
}

fn lint_part(part: &PartSpec, path: &str, depth_nest: u32, errs: &mut Vec<String>) {
    if depth_nest > 2 {
        errs.push(format!("{path}: radial_array nesting depth exceeds 2"));
        return;
    }
    match part {
        PartSpec::Prism { sides, r_top, r_bot, height, pos, scale, .. } => {
            if *sides < 3 || *sides > 16 { errs.push(format!("{path}.sides ({sides}) must be in 3..=16")); }
            if *r_top < 0.0 || *r_top > 1.2 || *r_bot < 0.0 || *r_bot > 1.2 { errs.push(format!("{path}.r_top/r_bot must be in 0..=1.2")); }
            if r_top.max(*r_bot) < 0.01 { errs.push(format!("{path}: both r_top and r_bot are degenerate (< 0.01)")); }
            if *height <= 0.01 || *height > 2.4 { errs.push(format!("{path}.height ({height}) must be in (0.01, 2.4]")); }
            check_pos(*pos, &format!("{path}.pos"), errs);
            check_scale(*scale, &format!("{path}.scale"), errs);
        }
        PartSpec::Extrude { poly, depth, bevel, mirror_x, pos, scale, .. } => {
            if *depth <= 0.01 || *depth > 1.5 { errs.push(format!("{path}.depth ({depth}) must be in (0.01, 1.5]")); }
            if *bevel < 0.0 || *bevel > depth * 0.48 { errs.push(format!("{path}.bevel ({bevel}) must be in [0, depth * 0.48]")); }
            let effective = if *mirror_x { mirror_poly(poly) } else { poly.clone() };
            if let Err(e) = check_polygon_valid(&effective) {
                errs.push(format!("{path}: {e}"));
            }
            check_pos(*pos, &format!("{path}.pos"), errs);
            check_scale(*scale, &format!("{path}.scale"), errs);
        }
        PartSpec::Ring { r_outer, r_inner, height, segments, gap_deg, pos, scale, .. } => {
            if *r_inner <= 0.02 || *r_outer <= *r_inner + 0.02 || *r_outer > 1.2 {
                errs.push(format!("{path}: require 0.02 < r_inner < r_outer <= 1.2"));
            }
            if *height <= 0.01 || *height > 1.2 { errs.push(format!("{path}.height ({height}) must be in (0.01, 1.2]")); }
            if *segments < 6 || *segments > 48 { errs.push(format!("{path}.segments ({segments}) must be in 6..=48")); }
            if *gap_deg < 0.0 || *gap_deg > 120.0 { errs.push(format!("{path}.gap_deg ({gap_deg}) must be in 0..=120")); }
            check_pos(*pos, &format!("{path}.pos"), errs);
            check_scale(*scale, &format!("{path}.scale"), errs);
        }
        PartSpec::Crown { r_outer, r_inner, base_h, spike_h, spikes, pos, scale, .. } => {
            if *r_inner <= 0.02 || *r_outer <= *r_inner + 0.01 || *r_outer > 1.2 { errs.push(format!("{path}: invalid r_inner/r_outer")); }
            if *base_h <= 0.01 || *spike_h <= 0.01 { errs.push(format!("{path}: base_h and spike_h must be > 0.01")); }
            if *spikes < 3 || *spikes > 16 { errs.push(format!("{path}.spikes ({spikes}) must be in 3..=16")); }
            check_pos(*pos, &format!("{path}.pos"), errs);
            check_scale(*scale, &format!("{path}.scale"), errs);
        }
        PartSpec::Lathe { profile, segments, pos, scale, .. } => {
            if profile.len() < 3 || profile.len() > 24 { errs.push(format!("{path}.profile must have 3..=24 points")); }
            let max_r = profile.iter().map(|p| p[0]).fold(0.0f32, f32::max);
            let min_y = profile.iter().map(|p| p[1]).fold(1e9f32, f32::min);
            let max_y = profile.iter().map(|p| p[1]).fold(-1e9f32, f32::max);
            if max_r < 0.02 { errs.push(format!("{path}.profile has all-zero/degenerate radius (max_r = {max_r:.4})")); }
            if max_y - min_y < 0.02 { errs.push(format!("{path}.profile has zero vertical height")); }
            if *segments < 5 || *segments > 32 { errs.push(format!("{path}.segments ({segments}) must be in 5..=32")); }
            check_pos(*pos, &format!("{path}.pos"), errs);
            check_scale(*scale, &format!("{path}.scale"), errs);
        }
        PartSpec::Hull { points, pos, scale, .. } => {
            if let Err(e) = check_hull_non_coplanar(points) { errs.push(format!("{path}: {e}")); }
            check_pos(*pos, &format!("{path}.pos"), errs);
            check_scale(*scale, &format!("{path}.scale"), errs);
        }
        PartSpec::WireCube { size, pos, scale, .. } => {
            if *size <= 0.02 || *size > 1.2 { errs.push(format!("{path}.size ({size}) must be in (0.02, 1.2]")); }
            check_pos(*pos, &format!("{path}.pos"), errs);
            check_scale(*scale, &format!("{path}.scale"), errs);
        }
        PartSpec::RadialArray { count, axis, item, pos, .. } => {
            if *count < 2 || *count > 16 { errs.push(format!("{path}.count ({count}) must be in 2..=16")); }
            if !matches!(axis.as_str(), "x" | "y" | "z") { errs.push(format!("{path}.axis ('{axis}') must be x|y|z")); }
            check_pos(*pos, &format!("{path}.pos"), errs);
            lint_part(item, &format!("{path}.item"), depth_nest + 1, errs);
        }
    }
}

pub fn lint_scene(scene: &PortraitScene) -> Result<(), Vec<String>> {
    let mut errs = Vec::new();
    if scene.fill < 0.55 || scene.fill > 0.80 {
        errs.push(format!("fill ({}) must be in [0.55, 0.80]", scene.fill));
    }
    if scene.parts.is_empty() || scene.parts.len() > 18 {
        errs.push(format!("parts.len() ({}) must be in 1..=18", scene.parts.len()));
    }
    if scene.effects.len() > 6 {
        errs.push(format!("effects.len() ({}) must be <= 6", scene.effects.len()));
    }
    let mut echo_count = 0;
    for (i, p) in scene.parts.iter().enumerate() {
        lint_part(p, &format!("parts[{i}]"), 0, &mut errs);
    }
    for (i, e) in scene.effects.iter().enumerate() {
        match e {
            EffectSpec::GhostEcho { .. } => {
                echo_count += 1;
                if echo_count > 2 { errs.push("at most 2 ghost_echo effects allowed".into()); }
            }
            EffectSpec::GlareSweep { corner } => {
                if !matches!(corner.as_str(), "tl" | "tr" | "bl" | "br") {
                    errs.push(format!("effects[{i}].corner ('{corner}') must be tl|tr|bl|br"));
                }
            }
            EffectSpec::Slash { x0, x1, thickness, taper, .. } => {
                if *x0 < 0.0 || *x1 > 1.0 || *x0 >= *x1 { errs.push(format!("effects[{i}]: require 0.0 <= x0 < x1 <= 1.0")); }
                if *thickness < 1.0 || *thickness > 8.0 { errs.push(format!("effects[{i}].thickness must be in 1..=8")); }
                if !matches!(taper.as_str(), "both" | "left" | "right") { errs.push(format!("effects[{i}].taper must be both|left|right")); }
            }
            EffectSpec::Specks { density } => {
                if *density < 0.1 || *density > 3.0 { errs.push(format!("effects[{i}].density must be in 0.1..=3.0")); }
            }
            _ => {}
        }
    }
    // Check expanded mesh triangle budget (caps radial_array explosions!)
    if errs.is_empty() {
        let built = crate::mesh::build_scene_mesh(&scene.parts);
        if built.tris.is_empty() && built.segs.is_empty() {
            errs.push("scene produced zero renderable triangles/segments".into());
        }
        if built.tris.len() > 1600 {
            errs.push(format!("expanded mesh has {} triangles (max 1600)", built.tris.len()));
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

// ============================================================================
// EXTERNALIZED CARD CATALOG SPECS (`data/cards.json`)
// ============================================================================

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RichRun {
    pub t: String,
    #[serde(default = "default_plain")]
    pub style: String,
    #[serde(default)]
    pub color: Option<String>,
}

fn default_plain() -> String { "plain".to_string() }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CardRarity {
    #[default]
    Common,
    Rare,
    Epic,
    Legendary,
}

impl CardRarity {
    pub const ALL: [CardRarity; 4] = [
        CardRarity::Common,
        CardRarity::Rare,
        CardRarity::Epic,
        CardRarity::Legendary,
    ];
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnitCardSpec {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub secondary: Option<String>,
    #[serde(default)]
    pub lineage: Option<[String; 2]>,
    pub tier: String,
    pub pwr: u8,
    pub hp: u8,
    #[serde(default)]
    pub pwr_buffed: bool,
    #[serde(default)]
    pub author: Option<String>,
    pub portrait: String,
    #[serde(default)]
    pub seed_offset: f32,
    #[serde(default)]
    pub default_seam: u8,
    #[serde(default)]
    pub seam_angle_deg: Option<f32>,
    #[serde(default)]
    pub rarity: CardRarity,
    #[serde(default)]
    pub is_true: bool,
    #[serde(default)]
    pub is_golden: bool,
    #[serde(default)]
    pub fusion_crest_ready: Option<bool>,
    #[serde(default)]
    pub fusion_target: Option<String>,
    #[serde(default)]
    pub footer_label: Option<String>,
    #[serde(default)]
    pub mark: Option<String>,
    #[serde(default)]
    pub print_seed: u64,
    #[serde(default)]
    pub legendary_note: Option<String>,
    pub idea: Vec<RichRun>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuraCardSpec {
    pub id: String,
    pub name: String,
    pub glyph: String,
    pub scope: String,
    pub badge: String,
    pub color: String,
    pub portrait: String,
    #[serde(default)]
    pub seed_offset: f32,
    #[serde(default)]
    pub subline: Option<String>,
    pub idea: Vec<RichRun>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CardCatalogFile {
    pub units: Vec<UnitCardSpec>,
    pub fusions: Vec<UnitCardSpec>,
    pub auras: Vec<AuraCardSpec>,
    #[serde(default)]
    pub trials: Vec<UnitCardSpec>,
}
