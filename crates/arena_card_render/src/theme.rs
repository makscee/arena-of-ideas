//! Shared cross-surface obsidian/brass design tokens (`assets/ui_tokens.json`).
//! Single canonical source for Native Bevy HUD, in-game Card Forge, Web Codex, and Website CSS.

use serde::{Deserialize, Serialize};

pub const DEFAULT_UI_TOKENS_JSON: &str = include_str!("../../../assets/ui_tokens.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiTokens {
    pub version: u32,
    pub surfaces: UiSurfaces,
    pub inks: UiInks,
    pub typography: UiTypography,
    pub geometry: UiGeometry,
    pub ramps: Vec<RampSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSurfaces {
    pub plate_top: String,
    pub plate_bottom: String,
    pub well: String,
    pub raised: String,
    pub distort_top: String,
    pub distort_bottom: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiInks {
    pub hi: String,
    pub mid: String,
    pub dim: String,
    pub brass: String,
    pub brass_dim: String,
    pub line: String,
    pub line_strong: String,
    pub distort_accent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiTypography {
    pub serif: String,
    pub mono: String,
    pub min_px: u32,
    pub body_px: u32,
    pub module_title_px: u32,
    pub brand_px: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiGeometry {
    pub plate_radius_px: u32,
    pub chamfer_px: u32,
    pub dial_size_px: u32,
    pub dial_ticks: u32,
    pub lamp_orb_px: u32,
    pub portrait_width: usize,
    pub portrait_height: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RampSpec {
    pub id: String,
    pub name: String,
    pub accent: String,
    pub accent_hi: String,
    pub stops: Vec<(f32, [u8; 3])>,
}

impl UiTokens {
    pub fn load_default() -> Self {
        serde_json::from_str(DEFAULT_UI_TOKENS_JSON)
            .expect("embedded assets/ui_tokens.json must be valid JSON")
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn ramp(&self, id: &str) -> Option<&RampSpec> {
        self.ramps.iter().find(|r| r.id == id)
    }

    /// Generate `:root` CSS custom properties for Web Codex, Browser Forge, and Website.
    pub fn to_css_vars(&self, active_ramp_id: Option<&str>) -> String {
        let ramp = active_ramp_id
            .and_then(|id| self.ramp(id))
            .or_else(|| self.ramps.first());
        let (accent, accent_hi) = match ramp {
            Some(r) => (r.accent.as_str(), r.accent_hi.as_str()),
            None => ("#9a5cff", "#dcff96"),
        };
        format!(
            ":root {{\n\
             \x20 --arena-plate-top: {};\n\
             \x20 --arena-plate-bottom: {};\n\
             \x20 --arena-well: {};\n\
             \x20 --arena-raised: {};\n\
             \x20 --arena-distort-top: {};\n\
             \x20 --arena-distort-bottom: {};\n\
             \x20 --arena-ink-hi: {};\n\
             \x20 --arena-ink-mid: {};\n\
             \x20 --arena-ink-dim: {};\n\
             \x20 --arena-brass: {};\n\
             \x20 --arena-brass-dim: {};\n\
             \x20 --arena-line: {};\n\
             \x20 --arena-line-strong: {};\n\
             \x20 --arena-distort-accent: {};\n\
             \x20 --arena-accent: {};\n\
             \x20 --arena-accent-hi: {};\n\
             \x20 --arena-serif: {};\n\
             \x20 --arena-mono: {};\n\
             \x20 --arena-radius: {}px;\n\
             \x20 --arena-chamfer: {}px;\n\
             }}\n",
            self.surfaces.plate_top,
            self.surfaces.plate_bottom,
            self.surfaces.well,
            self.surfaces.raised,
            self.surfaces.distort_top,
            self.surfaces.distort_bottom,
            self.inks.hi,
            self.inks.mid,
            self.inks.dim,
            self.inks.brass,
            self.inks.brass_dim,
            self.inks.line,
            self.inks.line_strong,
            self.inks.distort_accent,
            accent,
            accent_hi,
            self.typography.serif,
            self.typography.mono,
            self.geometry.plate_radius_px,
            self.geometry.chamfer_px,
        )
    }
}

/// Parse `#rrggbb` into normalized `[r, g, b, 1.0]` for Bevy `Color::srgba`.
pub fn parse_hex_srgba(hex: &str) -> Option<[f32; 4]> {
    let s = hex.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0])
}

/// Build a 256-entry RGB lookup table from a `RampSpec`'s normalized stops.
pub fn build_ramp_lut(spec: &RampSpec) -> [[u8; 3]; 256] {
    let mut lut = [[0u8; 3]; 256];
    if spec.stops.is_empty() {
        return lut;
    }
    for (i, slot) in lut.iter_mut().enumerate() {
        let t = i as f32 / 255.0;
        let mut s0 = spec.stops[0];
        let mut s1 = *spec.stops.last().unwrap();
        for w in spec.stops.windows(2) {
            if t >= w[0].0 && t <= w[1].0 {
                s0 = w[0];
                s1 = w[1];
                break;
            }
        }
        let span = (s1.0 - s0.0).max(1e-5);
        let u = ((t - s0.0) / span).clamp(0.0, 1.0);
        *slot = [
            (s0.1[0] as f32 + (s1.1[0] as f32 - s0.1[0] as f32) * u).round() as u8,
            (s0.1[1] as f32 + (s1.1[1] as f32 - s0.1[1] as f32) * u).round() as u8,
            (s0.1[2] as f32 + (s1.1[2] as f32 - s0.1[2] as f32) * u).round() as u8,
        ];
    }
    lut
}
