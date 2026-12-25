//! Faithful 2024 unit frame geometry (`assets/ron/unit.rep.ron` at `aaa319acf`).
//! Main circle at radius 1.0 (rarity color), PWR circle at (-0.9, -0.9) (#FBC02D),
//! HP circle at (+0.9, -0.9) (#FF3D00), with digits centered inside each badge.
use arena_core::{fusion::FusedUnit, tier_one::HeroPool};
use bevy::prelude::*;
use bevy_egui::egui::{self, Align2, Color32, FontId, Painter, Pos2, Stroke, pos2};

/// Exact 2024 `RARITY_COLORS` from `src/resources/rarity.rs` at `aaa319acf`.
pub const RARITY_SRGB: [[u8; 3]; 4] = [
    [0xB0, 0xBE, 0xC5], // Common   #B0BEC5
    [0x02, 0x77, 0xBD], // Rare     #0277BD
    [0xAB, 0x47, 0xBC], // Epic     #AB47BC
    [0xF5, 0x7C, 0x00], // Legendary #F57C00
];

pub const RARITY_NAMES: [&str; 4] = ["Common", "Rare", "Epic", "Legendary"];

/// Approved Tier I–V display palette (matches shop odds and portrait rings/badges).
pub const TIER_SRGB: [[u8; 3]; 5] = [
    [0xB0, 0xBE, 0xC5], // I   #B0BEC5 silver
    [0x64, 0xDD, 0x17], // II  #64DD17 green
    [0x02, 0x77, 0xBD], // III #0277BD blue
    [0xAB, 0x47, 0xBC], // IV  #AB47BC purple
    [0xF5, 0x7C, 0x00], // V   #F57C00 orange
];

pub const TIER_ROMAN: [&str; 5] = ["I", "II", "III", "IV", "V"];

/// Exact 2024 stat colors from `assets/ron/unit.rep.ron` at `aaa319acf`.
pub const BG_ORB: Color32 = Color32::from_rgb(0x0C, 0x0A, 0x08);
pub const ORB_PWR: Color32 = Color32::from_rgb(0xE6, 0xA5, 0x1A);
pub const ORB_PWR_TEXT: Color32 = Color32::from_rgb(0xFF, 0xCA, 0x3C);
pub const ORB_HP: Color32 = Color32::from_rgb(0xE2, 0x2C, 0x11);

#[allow(clippy::too_many_arguments)]
pub fn paint_orb(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    ring_col: Color32,
    text: &str,
    font: FontId,
    text_col: Color32,
    underline: bool,
) {
    let border_w = (radius * 0.17).max(1.3);
    painter.circle_stroke(
        center,
        radius + border_w * 0.4,
        Stroke::new(border_w * 2.2, with_alpha(ring_col, 0.24)),
    );
    painter.circle_filled(center, radius, BG_ORB);
    painter.circle_stroke(
        center,
        radius - border_w * 0.6,
        Stroke::new(border_w * 1.4, with_alpha(ring_col, 0.26)),
    );
    painter.circle_stroke(center, radius, Stroke::new(border_w, ring_col));
    let galley = painter.layout_no_wrap(text.to_owned(), font, text_col);
    let text_pos = center - galley.size() * 0.5;
    painter.galley(text_pos, galley.clone(), text_col);
    if underline {
        let y = text_pos.y + galley.size().y - 0.5;
        let hw = galley.size().x * 0.48;
        painter.line_segment(
            [pos2(center.x - hw, y), pos2(center.x + hw, y)],
            Stroke::new(1.0, text_col),
        );
    }
}

pub const PWR_COLOR: Color32 = Color32::from_rgb(0xFB, 0xC0, 0x2D); // #FBC02D
pub const HP_RING_COLOR: Color32 = Color32::from_rgb(0xFF, 0x3D, 0x00); // #FF3D00
pub const HP_FULL_COLOR: Color32 = Color32::WHITE; // #FFFFFF when undamaged

/// Contact-radius offset for PWR (-0.9, -0.9) and HP (+0.9, -0.9) in Y-up space.
pub const BADGE_OFFSET: f32 = 0.9;
/// Contact-radius radius of each stat badge circle.
pub const BADGE_RADIUS: f32 = 0.3;

pub fn rarity_color32(rarity: u8) -> Color32 {
    let [r, g, b] = RARITY_SRGB[(rarity as usize).min(RARITY_SRGB.len() - 1)];
    Color32::from_rgb(r, g, b)
}

pub fn rarity_linear(rarity: u8) -> [f32; 3] {
    let [r, g, b] = RARITY_SRGB[(rarity as usize).min(RARITY_SRGB.len() - 1)];
    let c = Color::srgb_u8(r, g, b).to_linear();
    [c.red, c.green, c.blue]
}

pub fn tier_color32(tier: u8) -> Color32 {
    let idx = tier.saturating_sub(1).min(4) as usize;
    let [r, g, b] = TIER_SRGB[idx];
    Color32::from_rgb(r, g, b)
}

pub fn tier_linear(tier: u8) -> [f32; 3] {
    let idx = tier.saturating_sub(1).min(4) as usize;
    let [r, g, b] = TIER_SRGB[idx];
    let c = Color::srgb_u8(r, g, b).to_linear();
    [c.red, c.green, c.blue]
}

pub fn tier_roman(tier: u8) -> &'static str {
    let idx = tier.saturating_sub(1).min(4) as usize;
    TIER_ROMAN[idx]
}

pub fn tier_text_color(tier: u8) -> Color32 {
    mix_color(tier_color32(tier), Color32::WHITE, 0.24)
}

/// Highest parent tier for a unit in the live pool, or `None` for non-pool tokens like Ghost.
pub fn fused_tier(unit: &FusedUnit) -> Option<u8> {
    let pool = HeroPool::default_pool();
    unit.bases
        .iter()
        .filter_map(|name| pool.get(name).map(|h| h.tier))
        .max()
}

#[derive(Clone, Copy, Debug)]
pub struct UnitPose {
    pub center: Vec2,
    pub radius: f32,
    pub stretch: Vec2,
    pub rotation: f32,
}

impl UnitPose {
    pub fn still(center: Vec2, radius: f32) -> Self {
        Self {
            center,
            radius,
            stretch: Vec2::ONE,
            rotation: 0.0,
        }
    }

    /// Screen-space centers (Y-down) of [PWR, HP] circles, matching the Bevy mesh transform.
    pub fn badge_centers(self) -> [Vec2; 2] {
        // Bevy +Z rotation is counter-clockwise in Y-up, which is -rotation in Y-down screen space.
        let (sin, cos) = (-self.rotation).sin_cos();
        let at = |lx: f32, ly: f32| {
            let sx = lx * self.radius * self.stretch.x;
            let sy = ly * self.radius * self.stretch.y;
            self.center + Vec2::new(sx * cos - sy * sin, sx * sin + sy * cos)
        };
        [
            at(-BADGE_OFFSET, BADGE_OFFSET),
            at(BADGE_OFFSET, BADGE_OFFSET),
        ]
    }
}

/// Digit font size that fits cleanly inside the 0.6-contact-radius badge diameter,
/// scaling down cleanly for >5-unit summon lineups on narrow phone viewports.
pub fn badge_font(radius: f32) -> f32 {
    (radius * 0.50).clamp(7.5, 34.)
}

pub fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

/// Sample a fused frame from left to right across its parent Houses.
pub fn parent_gradient(colors: &[Color32], t: f32) -> Color32 {
    debug_assert!(colors.len() >= 2);
    let scaled = t * (colors.len() - 1) as f32;
    let idx = (scaled.floor() as usize).min(colors.len() - 2);
    let frac = scaled - idx as f32;
    mix_color(colors[idx], colors[idx + 1], frac)
}

pub fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

#[allow(clippy::too_many_arguments)]
pub fn paint_stats(
    painter: &Painter,
    pose: UnitPose,
    pwr: i32,
    hp: i32,
    damaged: bool,
    alpha: f32,
    pwr_scale: f32,
    hp_scale: f32,
    hp_override: Option<Color32>,
) {
    if alpha <= 0.01 {
        return;
    }
    let [power_pos, health_pos] = pose.badge_centers();
    let font = badge_font(pose.radius);
    let hp_color = hp_override.unwrap_or(if damaged {
        HP_RING_COLOR
    } else {
        HP_FULL_COLOR
    });
    painter.text(
        pos2(power_pos.x, power_pos.y),
        Align2::CENTER_CENTER,
        pwr.to_string(),
        crate::ui_fonts::font_bold(font * pwr_scale),
        with_alpha(PWR_COLOR, alpha),
    );
    painter.text(
        pos2(health_pos.x, health_pos.y),
        Align2::CENTER_CENTER,
        hp.to_string(),
        crate::ui_fonts::font_bold(font * hp_scale),
        with_alpha(hp_color, alpha),
    );
}

/// Apply the battle's HP punch and survival pulse to the current badges.
pub fn paint_battle_stats(
    painter: &Painter,
    pose: UnitPose,
    sample: &arena_core::timeline::UnitSample,
    badge_alpha: f32,
) {
    let stats = sample.state.stats();
    let damaged = stats.health < sample.state.max_hp();
    let base = if damaged {
        HP_RING_COLOR
    } else {
        HP_FULL_COLOR
    };
    let punched = mix_color(
        base,
        Color32::from_rgb(255, 235, 224),
        sample.hp_punch * 0.65,
    );
    let final_col = if sample.survive_pulse > 0.01 {
        mix_color(
            punched,
            Color32::from_rgb(255, 220, 110),
            sample.survive_pulse * 0.55,
        )
    } else {
        punched
    };
    let hp_scale = 1.0 + 0.36 * sample.hp_punch + 0.16 * sample.survive_pulse;
    let pwr_scale = 1.0 + 0.30 * sample.pwr_punch;
    paint_stats(
        painter,
        pose,
        stats.power as i32,
        stats.health as i32,
        damaged,
        badge_alpha,
        pwr_scale,
        hp_scale,
        Some(final_col),
    );
}
