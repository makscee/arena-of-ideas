//! Shared palette, fonts, Game-icons textures, raw RGBA portraits, credits, and probe helpers.
use super::read::ReadLine;
use arena::constellation_icons;
use bevy_egui::egui::{
    Align2, Color32, ColorImage, Context, CornerRadius, CursorIcon, FontData, FontDefinitions,
    FontFamily, FontId, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, pos2, vec2,
};
use serde::Serialize;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

// Palette tuned to near-black navy field, thin circles, colour per ability, calm.

/// Central design tokens for battle, graphs, live interaction strip, and inspect cards.
/// Every size, colour, spacing, opacity, and pacing constant lives here so tuning happens in one place.
pub mod tokens {
    use bevy_egui::egui::{Color32, Vec2, vec2};
    pub const BG: Color32 = Color32::from_rgb(8, 12, 20); // #080c14
    pub const FIELD_BG: Color32 = Color32::from_rgb(9, 14, 24); // #090e18
    pub const BOARD_BG: Color32 = Color32::from_rgb(11, 15, 24); // #0b0f18
    pub const PANEL: Color32 = Color32::from_rgb(17, 22, 33); // #111621
    pub const SURFACE: Color32 = Color32::from_rgb(26, 34, 49); // #1a2231
    pub const HOVER_BG: Color32 = Color32::from_rgb(36, 48, 68); // #243044
    pub const BORDER: Color32 = Color32::from_rgb(52, 65, 86); // #344156
    pub const DIVIDER: Color32 = Color32::from_rgb(41, 49, 66); // #293142
    pub const LINE: Color32 = Color32::from_rgb(142, 158, 185); // #8e9eb9

    pub const GOLD: Color32 = Color32::from_rgb(245, 210, 142); // primary controls

    pub const TEXT: Color32 = Color32::from_rgb(238, 243, 251); // #eef3fb
    pub const MUTED: Color32 = Color32::from_rgb(174, 188, 210); // #aebcd2
    pub const DIM_TEXT: Color32 = Color32::from_rgb(148, 163, 187); // #94a3bb (>=6.5:1 on PANEL)
    pub const DARK_GLYPH: Color32 = Color32::from_rgb(8, 16, 29); // #08101d
    pub const FOCUS_RING: Color32 = Color32::WHITE;

    const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
        Color32::from_rgba_premultiplied(
            ((r as u16 * a as u16 + 127) / 255) as u8,
            ((g as u16 * a as u16 + 127) / 255) as u8,
            ((b as u16 * a as u16 + 127) / 255) as u8,
            a,
        )
    }

    // --- Battlefield & chrome colours ---
    pub const BATTLE_BAR_BG: Color32 = rgba(16, 16, 18, 234);
    pub const BATTLE_BAR_BORDER: Color32 = Color32::from_rgb(54, 54, 54);
    pub const BATTLE_BTN_BG: Color32 = Color32::from_gray(38);
    pub const BATTLE_INK: Color32 = Color32::from_rgb(228, 228, 226);
    pub const BATTLE_SUB: Color32 = Color32::from_rgb(170, 166, 164);
    pub const BATTLE_MINT: Color32 = Color32::from_rgb(112, 226, 207);
    pub const BATTLE_GOLD: Color32 = Color32::from_rgb(255, 209, 127);

    pub const WIDE_LAYOUT: f32 = 640.;
    pub const TINY_LAYOUT: f32 = 360.;
    pub const BEAT_STEP_TOLERANCE: f32 = 0.03;
    pub const MAX_FRAME_SECONDS: f32 = 0.05;
    pub const HUD_GAP: f32 = 6.;
    pub const RESET_WIDTH: f32 = 58.;
    pub const PLAYBACK_WIDTH: f32 = 74.;
    pub const SPEED_WIDTH: f32 = 48.;
    pub const STEP_WIDTH: f32 = 72.;
    pub const NEXT_WIDTH: f32 = 98.;
    pub const HUD_RADIUS: f32 = 6.;
    pub const BAR_HEIGHT: f32 = 52.;
    pub const SEEK_FONT: f32 = 12.;
    pub const SEEK_INSET: f32 = 14.;
    // --- Graph & node colours ---
    pub const MONO_INK: Color32 = Color32::WHITE;
    pub const CAPTION_INSET: f32 = 0.5;
    pub const CAPTION_X_PAD: f32 = 3.5;
    pub const CAPTION_GAP: f32 = 1.5;
    pub const CAPTION_ALPHA: f32 = 0.78;
    pub const CAPTION_CHORD_GAP: f32 = 1.2;
    pub const CAPTION_LABEL_GAP: f32 = 3.;
    pub const CAPTION_PAIR_GAP: f32 = 2.5;
    pub const CAPTION_SIDE: f32 = 6.;
    pub const CAPTION_EM: f32 = 0.65;
    pub const CAPTION_CLEARANCE: f32 = 1.;
    pub const RULE_DEPTH: f32 = 14.;
    pub const RULE_HANG: f32 = 12.;
    pub const RULE_MIN_WIDTH: f32 = 60.;
    pub const RULE_ROW_GAP: f32 = 3.;
    pub const RULE_WRAP_PAD: f32 = 4.;
    pub fn caption_sizes(radius: f32) -> [f32; 4] {
        let first = if radius >= 24.5 {
            12.5
        } else if radius >= 22.5 {
            12.
        } else {
            11.5
        };
        [first, 11.5, 11., 10.5]
    }
    pub fn caption_offsets(radius: f32, single: bool) -> (f32, f32) {
        if radius >= 24. {
            (11.5, 12.)
        } else {
            (if single { 8.5 } else { 9.5 }, 10.)
        }
    }
    pub fn caption_pads(clear: f32) -> [f32; 6] {
        [
            9.5,
            CAPTION_SIDE,
            4.5,
            clear + 2.5,
            clear + 12.,
            clear + 20.,
        ]
    }
    pub const NODE_FILL_IDLE: Color32 = Color32::from_rgb(15, 24, 38);
    pub const NODE_HALO_ALPHA: f32 = 0.22;
    pub const SPENT_NODE_ALPHA: f32 = 0.55;
    pub const FIRED_MUTED_ALPHA: f32 = 0.70;
    pub const ARMED_NODE_ALPHA: f32 = 0.96;
    pub const DIM_INACTIVE_NODE_ALPHA: f32 = 0.74;

    pub const EMPTY_GRAPH: f32 = 28.;
    pub const GRAPH_BOTTOM_GAP: f32 = 2.5;
    pub const GRAPH_SIDE_GAP: f32 = 2.;
    pub const LABEL_EM: f32 = 0.62;
    pub const NODE_PAD: f32 = 4.;
    pub const MIN_ROW_PITCH: f32 = 46.;
    pub const RING_CLEAR: f32 = 4.2;
    pub const NODE_CLEAR: f32 = 1.4;
    pub const MIN_ARROW_MARK: f32 = 5.2;
    pub const SHAFT_THRESHOLD: f32 = 0.4;
    pub const SPENT_EDGE_ALPHA: f32 = 0.62;
    pub const SPENT_EDGE_DESATURATION: f32 = 0.5;
    pub const SPENT_GRAPH_DESATURATION: f32 = 0.45;
    pub const COMPACT_PITCH: Vec2 = vec2(32., 31.);
    pub const COMPACT_MARK_GAP: f32 = 6.8;
    pub const COMPACT_PAD: f32 = 3.;
    pub const MIN_COMPACT_RADIUS: f32 = 2.2;
    pub const THREE_COL_WIDTH: f32 = 95.5;
    pub const FIXED_GAP: f32 = 10.;
    pub const FIXED_MIN_STEP: f32 = 22.;
    pub const FULL_MARK_GAP: f32 = 8.;
    pub const MIN_FULL_RADIUS: f32 = 12.;

    pub fn compact_size(cols: f32, rows: f32) -> Vec2 {
        vec2(cols, rows) * COMPACT_PITCH + vec2(30., 29.)
    }
    pub fn label_bias(r: f32) -> f32 {
        if r >= 24.0 { -11.0 } else { -9.0 }
    }
    pub fn edge_gap(compact: bool, trigger: bool, radius: f32) -> f32 {
        if compact {
            if trigger { 2. } else { 1.2 }
        } else if trigger {
            if radius <= 15.0 { 4.0 } else { 5.5 }
        } else if radius <= 15.0 {
            2.5
        } else {
            3.5
        }
    }
    pub fn node_padding(radius: f32, top_slot: bool, bottom_slot: bool) -> (f32, f32) {
        let top = radius + if top_slot { 44. + 5. } else { NODE_PAD };
        let label = if radius < 17.0 {
            22.0
        } else if radius >= 24.0 {
            27.5
        } else {
            25.0
        };
        (top, radius + label + if bottom_slot { 46.0 } else { 0.0 })
    }
    pub fn fitted_radius(fitted: f32, mut r: f32, has_top_extra: bool, width: f32) -> f32 {
        if fitted < 60.0 && has_top_extra && width < 340.0 {
            r = r.min(14.5);
        } else if fitted < 64.0 {
            r = r.min(15.5);
        } else if fitted < 76.0 {
            r = r.min(18.0);
        }
        r
    }
    /// Horizontal and vertical pitch and node radius at the available size.
    pub fn full_grid(
        size: Vec2,
        cols: f32,
        rows: f32,
        node_cols: f32,
        has_extra: bool,
        has_top_extra: bool,
    ) -> (f32, f32, f32) {
        let spacious = size.x >= 450.0 && size.y >= 360.0;
        let very_wide_graph = node_cols >= 2.8 || cols >= 3.8;
        let pad_x = if very_wide_graph && size.x < 420.0 {
            60.0
        } else if size.x < 340.0 {
            if has_extra { 52.0 } else { 78.0 }
        } else if spacious {
            if has_extra { 76.0 } else { 90.0 }
        } else if has_extra {
            80.0
        } else {
            98.0
        };
        // Always reserve word padding in full mode so toggling Words NEVER moves or resizes the graph.
        let pad_y = if has_extra {
            if size.y < 230.0 {
                44.0
            } else if size.y < 360.0 {
                58.0
            } else {
                60.0
            }
        } else if size.y < 185.0 {
            58.0
        } else if size.y < 220.0 {
            54.0
        } else if size.y < 235.0 {
            66.0
        } else if spacious {
            78.0
        } else {
            86.0
        };
        let avail_x = (size.x - pad_x).max(0.0);
        let avail_y = (size.y - pad_y).max(0.0);
        let min_sx = if very_wide_graph && size.x < 420.0 {
            46.0
        } else if size.x < 340.0 {
            66.0
        } else {
            76.0
        };
        let min_sy = if size.y < 185.0 {
            48.0
        } else if size.y < 235.0 {
            54.0
        } else if has_extra && size.y < 280.0 {
            60.0
        } else {
            76.0
        };
        let max_sx = if size.x < 340.0 && has_extra && cols >= 2.0 {
            82.0
        } else if spacious {
            162.0
        } else {
            134.0
        };
        let max_sy = if spacious { 132.0 } else { 108.0 };
        let mut step_x = if cols > 0.01 {
            (avail_x / cols).clamp(min_sx, max_sx)
        } else if spacious {
            136.0
        } else {
            110.0
        };
        // Ensure wide graphs never overflow area width even when `avail_x / cols < min_sx`.
        if cols > 0.01 && cols * step_x > size.x - 42.0 {
            step_x = ((size.x - 42.0) / cols).max(38.0);
        }
        let step_y = if rows > 0.01 {
            (avail_y / rows).clamp(min_sy, max_sy)
        } else if spacious {
            112.0
        } else {
            88.0
        };
        let step_min_raw = step_x.min(step_y);
        let r = if step_x < 64.0 {
            // Keep >= 28px diameter (r >= 14.0) on wide Fusion / Scale graphs!
            14.0
        } else if step_y < 60.0 && has_top_extra && size.x < 340.0 {
            14.5
        } else if step_y < 64.0 || step_x < 74.0 || (size.x < 340.0 && has_extra) {
            15.5
        } else if step_y < 76.0 || step_x < 84.0 {
            18.0
        } else if step_x < 94.0 || step_y < 84.0 {
            20.0
        } else if spacious && step_min_raw >= 116.0 {
            26.0
        } else if spacious && step_min_raw >= 104.0 {
            24.0
        } else if spacious && step_min_raw >= 94.0 {
            22.0
        } else {
            21.0
        };
        (step_x, step_y, r)
    }
    pub fn label_font_for(radius: f32, step_x: f32) -> f32 {
        if step_x < 64.0 {
            9.5
        } else if step_x < 74.0 || radius < 16.5 {
            10.5
        } else if radius < 19.5 {
            12.0
        } else if radius < 22.5 {
            13.0
        } else if radius < 24.5 {
            13.5
        } else {
            14.5
        }
    }

    pub fn label_offset_for(radius: f32, is_trigger: bool) -> f32 {
        if is_trigger {
            if radius < 16.5 {
                11.5
            } else if radius >= 24.0 {
                16.5
            } else {
                14.5
            }
        } else if radius < 16.5 {
            10.5
        } else if radius >= 24.0 {
            15.5
        } else {
            13.5
        }
    }

    pub fn label_clear_for(radius: f32) -> f32 {
        if radius <= 15.0 {
            15.5
        } else if radius < 17.0 {
            19.0
        } else if radius >= 24.0 {
            25.5
        } else {
            22.0
        }
    }

    pub fn node_stroke(compact: bool, filled: bool, radius: f32) -> f32 {
        if compact {
            (if filled { 1.8 } else { 1.35 } * (radius / 11.0)).clamp(1.0, 2.1)
        } else if filled {
            if radius >= 24.0 { 2.4 } else { 2.1 }
        } else if radius >= 24.0 {
            1.8
        } else {
            1.5
        }
    }
    pub fn edge_style(compact: bool, lit: bool, radius: f32, avail_len: f32) -> (f32, f32, f32) {
        let head_len = if compact {
            (4.6 * (radius / 11.0))
                .clamp(3.2, 6.2)
                .min(avail_len.max(3.2))
        } else if radius >= 24.0 {
            8.0
        } else {
            6.8
        };
        let head_w = if compact {
            (2.8 * (radius / 11.0)).clamp(2.0, 3.8)
        } else if radius >= 24.0 {
            4.8
        } else {
            4.0
        };
        let stroke_w = if compact {
            (1.5 * (radius / 11.0)).clamp(1.0, 2.0)
        } else if lit {
            if radius >= 24.0 { 2.6 } else { 2.2 }
        } else if radius >= 24.0 {
            2.0
        } else {
            1.7
        };

        (head_len, head_w, stroke_w)
    }
    pub const HEAD_OVERLAP: f32 = 0.8;
    pub const LANE_MARGIN: f32 = 4.;
    pub const LANE_GAP: f32 = 2.;
    pub const MIN_RESTING_RADIUS: f32 = 3.6;
    pub const STACKED_LABEL_GAP: f32 = 2.;
    pub const ROW_STROKE: f32 = 1.;
    pub const UNIT_BORDER_ALPHA: f32 = 0.75;
    pub const HOVER_BORDER_ALPHA: f32 = 0.55;
    pub const SPENT_LABEL_ALPHA: f32 = 0.85;
    pub const COMPACT_RADIUS: f32 = 11.;
    pub const COMPACT_HALO: f32 = 3.4;
    pub const MIN_HALO: f32 = 2.2;
    pub const TRIGGER_HALO: f32 = 2.;
    pub const TRIGGER_EXTRA: f32 = 3.5;
    pub const COMPACT_TRIGGER_EXTRA: f32 = 2.5;
    pub const SLASH_EXTENT: f32 = 0.78;
    pub const SLASH_ALPHA: f32 = 0.78;
    pub const SLASH_WIDTH: f32 = 2.2;
    pub const COMPACT_SLASH_WIDTH: f32 = 1.6;
    pub const IDLE_FILL_ALPHA: f32 = 0.85;
    pub const GLYPH_SCALE: f32 = 1.24;
    pub const COMPACT_GLYPH_SCALE: f32 = 1.44;
    pub const ARM_GAP: f32 = 3.4;
    pub const ARM_WIDTH: f32 = 1.35;
    pub const COMPACT_ARM_WIDTH: f32 = 1.1;
    pub const COMPACT_ARM_GAP: f32 = 2.3;
    pub const ARM_GAP_RANGE: (f32, f32) = (1.6, 3.);
    pub const TINY_GRAPH_PAD: f32 = 5.;

    // --- Battle pacing & highlighting ---
    pub const SPEED_PRESETS: [f32; 3] = [0.5, 1.0, 2.0];
    /// Opacity of units (spirits, orbs, under-unit graphs) not involved in the firing wave.
    pub const MIN_BADGE_ALPHA: f32 = 0.55;
    pub const BADGE_CUTOFF: f32 = 0.01;
    pub const GRAPH_CUTOFF: f32 = 0.02;
    pub const INACTIVE_UNIT_ALPHA: f32 = 0.42;

    // --- Graph & resting under-unit status row sizes ---
    pub const MIN_FULL_CIRCLE_PX: f32 = 15.0;
    pub const RESTING_UNIT_NODE_RADIUS_DESKTOP: f32 = 8.0;
    pub const RESTING_UNIT_NODE_RADIUS_PHONE: f32 = 5.0;
    pub const RESTING_STATUS_NODE_RADIUS_DESKTOP: f32 = 8.0;
    pub const RESTING_STATUS_NODE_RADIUS_PHONE: f32 = 4.8;
    pub const RESTING_STATUS_NAME_FONT_DESKTOP: f32 = 13.0;
    pub const RESTING_STATUS_NAME_FONT_PHONE: f32 = 11.0;
    pub const RESTING_STATUS_TOP_GAP_DESKTOP: f32 = 14.0;
    pub const RESTING_STATUS_TOP_GAP_PHONE: f32 = 12.0;
    pub const RESTING_STATUS_ROW_GAP: f32 = 1.0;
    pub const RESTING_STATUS_ROW_PAD_X: f32 = 2.0;
    pub const RESTING_STATUS_ROW_PAD_Y: f32 = 2.5;
    pub const RESTING_STATUS_ICON_TEXT_GAP: f32 = 5.0;
    pub const RESTING_ROW_CORNER_RADIUS: f32 = 6.0;
    pub const RESTING_ROW_HOVER_BG: Color32 = rgba(28, 36, 50, 165);

    // Clearance between the exchange and the unit row.
    pub const CHAIN_CLEARANCE: f32 = 1.95;
    pub const ACTIVE_HALO_SCALE: f32 = 1.48;
    pub const SPENT_DESATURATION: f32 = 0.72;
    pub const TINY_GAP_RATIO: f32 = 0.8;
    pub const TINY_MIN_GAP: f32 = 5.5;

    // --- Expanded inspect card (desktop hover/click) & bottom sheet (phone tap) ---
    pub const TOUCH_SIZE: f32 = 40.;
    pub const RESTING_NAME_OPACITY: f32 = 0.88;
    pub const INSPECT_SCRIM: Color32 = rgba(0, 0, 0, 165);
    pub const INSPECT_ANCHOR_GAP: f32 = 18.;
    pub const INSPECT_CARD_BG: Color32 = Color32::from_gray(16);
    pub const INSPECT_CARD_BORDER: Color32 = Color32::from_gray(65);
    pub const INSPECT_CARD_WIDTH_DESKTOP: f32 = 388.0;
    pub const INSPECT_CARD_RADIUS: f32 = 10.0;
    pub const INSPECT_RULE_FONT: f32 = 11.5;

    // --- Battle HUD layout ---
    pub const BATTLE_TOP_PAD: f32 = 10.0;
    pub const BATTLE_BTN_H_DESKTOP: f32 = 30.0;
    pub const BATTLE_BTN_H_PHONE: f32 = 40.0;
    pub const BATTLE_SEEK_H: f32 = 22.0;
    pub const BATTLE_SEEK_MARGIN: f32 = 10.0;
}

pub use tokens::*;

pub const WALK_ICON_KEYS: [&str; 7] =
    ["hurt", "wound", "shield", "thorn", "heal", "expose", "shot"];

const FONT_REGULAR: &[u8] = include_bytes!("../../assets/fonts/SometypeMono-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../assets/fonts/SometypeMono-Bold.ttf");
const FONT_SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans-Bold.ttf");

const PORTRAIT_SIZE: usize = 160;
const PORTRAIT_BYTES: usize = PORTRAIT_SIZE * PORTRAIT_SIZE * 4;
const PORTRAIT_SUPPORT: &[u8] =
    include_bytes!("../../fixtures/constellation/portraits/support.rgba");
const PORTRAIT_ALLY: &[u8] = include_bytes!("../../fixtures/constellation/portraits/ally.rgba");
const PORTRAIT_ATTACKER: &[u8] =
    include_bytes!("../../fixtures/constellation/portraits/attacker.rgba");

/// Move this table into the constellation roster at integration. The review
/// uses one House for both the hero's UnitColor and its starting ability.
struct House {
    name: &'static str,
    abilities: &'static [&'static str],
    rgb: [u8; 3],
}

const HOUSES: &[House] = &[
    House {
        name: "Paladins",
        abilities: &["shield", "revive"],
        rgb: [0xf0, 0x62, 0x92],
    },
    House {
        name: "Druids",
        abilities: &["thorn", "summon"],
        rgb: [0xef, 0x6c, 0x00],
    },
    House {
        name: "Medics",
        abilities: &["heal"],
        rgb: [0x2e, 0xd9, 0xc3],
    },
    House {
        name: "Mages",
        abilities: &["shot"],
        rgb: [0x1e, 0x88, 0xe5],
    },
    House {
        name: "Assassins",
        abilities: &["expose"],
        rgb: [0xff, 0xd6, 0x00],
    },
    House {
        name: "Meta",
        abilities: &["swap", "betray"],
        rgb: [0xea, 0x80, 0xfc],
    },
    House {
        name: "Witches",
        abilities: &["curse", "silence"],
        rgb: [0x9a, 0x8c, 0xff],
    },
    House {
        name: "Warlocks",
        abilities: &["bone", "bomb"],
        rgb: [0x7b, 0x1f, 0xa2],
    },
    House {
        name: "Death Knights",
        abilities: &["plague"],
        rgb: [0x65, 0x8d, 0x1b],
    },
    House {
        name: "Vampires",
        abilities: &["feast"],
        rgb: [0xba, 0x00, 0x2f],
    },
];

fn house(key: &str) -> &'static House {
    HOUSES
        .iter()
        .find(|h| h.abilities.contains(&key))
        .unwrap_or_else(|| panic!("no House for ability {key}"))
}

pub fn house_rgb(key: &str) -> [u8; 3] {
    house(key).rgb
}

pub fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn key_house(key: &str) -> Option<&'static House> {
    (!super::rules::entry_spec(key).is_some_and(|e| e.is_trigger)).then(|| house(key))
}

const TRIGGER: Color32 = Color32::from_gray(0xf2);

pub fn key_color(key: &str) -> Color32 {
    key_house(key).map_or(TRIGGER, |h| rgb(h.rgb))
}

/// Keep solid fills exact, even when the ink needs lifting on black.
pub fn key_ink(key: &str) -> Color32 {
    match key_house(key) {
        Some(h) if matches!(h.name, "Warlocks" | "Vampires") => {
            rgb(arena_core::director::text_srgb(h.rgb))
        }
        Some(h) => rgb(h.rgb),
        None => TRIGGER,
    }
}

pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Desaturate a color toward neutral grey for spent status state language.
pub fn desaturate(c: Color32, amount: f32) -> Color32 {
    let t = amount.clamp(0.0, 1.0);
    let lum = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    let mix = |ch: u8| {
        ((ch as f32) * (1.0 - t) + lum * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(mix(c.r()), mix(c.g()), mix(c.b()), c.a())
}

thread_local! {
    static FONTS_READY: Cell<bool> = const { Cell::new(false) };
}

pub fn title_font(size: f32) -> FontId {
    if arena::ui_fonts::fonts_ready() {
        FontId::new(size, FontFamily::Name("merri".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_bold(size: f32) -> FontId {
    if FONTS_READY.with(Cell::get) {
        FontId::new(size, FontFamily::Name("type_bold".into()))
    } else {
        FontId::proportional(size)
    }
}

/// Install SometypeMono Regular/Bold + DejaVuSans symbol fallback once per egui context.
/// `ctx.set_fonts` takes effect on the next frame, so `FONTS_READY` gates `"type_bold"`.
pub fn ensure_fonts(ctx: &Context) {
    let target = FontFamily::Name("type_bold".into());
    let ready = ctx.fonts_mut(|f| f.families().contains(&target));
    FONTS_READY.with(|cell| cell.set(ready));
    arena::ui_fonts::set_fonts_ready(ready);
    if ready {
        return;
    }
    let key = Id::new("constellation_fonts_installed");
    if ctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        ctx.request_repaint();
        return;
    }
    let mut defs = FontDefinitions::default();
    let fallback: Vec<String> = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    defs.font_data.insert(
        "arena_type".into(),
        Arc::new(FontData::from_static(FONT_REGULAR)),
    );
    defs.font_data.insert(
        "arena_type_bold".into(),
        Arc::new(FontData::from_static(FONT_BOLD)),
    );
    defs.font_data.insert(
        "arena_symbols".into(),
        Arc::new(FontData::from_static(FONT_SYMBOLS)),
    );

    defs.font_data.insert(
        "merri".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../assets/fonts/Merriweather_24pt-Medium.ttf"
        ))),
    );
    defs.families
        .insert(FontFamily::Name("merri".into()), vec!["merri".into()]);
    let mut regular = vec!["arena_type".to_owned(), "arena_symbols".to_owned()];
    regular.extend(fallback.iter().cloned());
    let mut bold = vec!["arena_type_bold".to_owned(), "arena_symbols".to_owned()];
    bold.extend(fallback);

    defs.families
        .insert(FontFamily::Proportional, regular.clone());
    defs.families.insert(FontFamily::Monospace, regular.clone());
    defs.families
        .insert(FontFamily::Name("type".into()), regular);
    defs.families
        .insert(FontFamily::Name("type_bold".into()), bold);

    ctx.set_fonts(defs);
    ctx.data_mut(|d| d.insert_temp(key, true));
    ctx.request_repaint();
}

/// Fallback initials for any key without a loaded icon mask.
pub fn icon_initials(key: &str) -> &'static str {
    match key {
        "wound" => "AH",
        "strike" => "AS",
        "shield" => "Sh",
        "thorn" => "Th",
        "shot" => "M",
        "expose" => "E",
        "heal" => "H",
        _ => "?",
    }
}

#[derive(Default)]
pub struct AssetCache {
    icons: HashMap<(String, bool), Option<TextureHandle>>,
    portraits: [Option<TextureHandle>; 3],
}

impl AssetCache {
    /// Load a Game-icons alpha mask once as a white RGBA texture with linear filtering.
    /// Reads `mask.size` dynamically so resolution updates from #182 work automatically.
    pub fn icon_texture(
        &mut self,
        ctx: &Context,
        key: &str,
        small: bool,
    ) -> Option<&TextureHandle> {
        let entry = self
            .icons
            .entry((key.to_string(), small))
            .or_insert_with(|| {
                let mask = constellation_icons::icon_mask(key, small)?;
                let rgba = mask.to_rgba_white();
                let img = ColorImage::from_rgba_unmultiplied([mask.size, mask.size], &rgba);
                Some(ctx.load_texture(
                    format!(
                        "constellation-icon-{key}-{}",
                        if small { "sm" } else { "lg" }
                    ),
                    img,
                    TextureOptions::LINEAR,
                ))
            });
        entry.as_ref()
    }

    pub fn portrait_texture(&mut self, ctx: &Context, unit_idx: usize) -> Option<&TextureHandle> {
        if unit_idx >= 3 {
            return None;
        }
        if self.portraits[unit_idx].is_none() {
            let bytes = match unit_idx {
                0 => PORTRAIT_SUPPORT,
                1 => PORTRAIT_ALLY,
                _ => PORTRAIT_ATTACKER,
            };
            assert_eq!(bytes.len(), PORTRAIT_BYTES);
            let img = ColorImage::from_rgba_unmultiplied([PORTRAIT_SIZE, PORTRAIT_SIZE], bytes);
            self.portraits[unit_idx] = Some(ctx.load_texture(
                format!("constellation-portrait-{unit_idx}"),
                img,
                TextureOptions::LINEAR,
            ));
        }
        self.portraits[unit_idx].as_ref()
    }
}

/// Paint a single icon (`small` for compact circles or anything drawn below 24 logical px).
pub fn paint_icon(
    ui: &Ui,
    assets: &mut AssetCache,
    center: Pos2,
    size: f32,
    key: &str,
    small: bool,
    tint: Color32,
) {
    let use_small = small || size < 24.0;
    if let Some(tex) = assets.icon_texture(ui.ctx(), key, use_small) {
        let rect = Rect::from_center_size(center, Vec2::splat(size));
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            tint,
        );
    } else {
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            icon_initials(key),
            font_bold((size * 0.65).max(10.0)),
            tint,
        );
    }
}

/// `(text, x0, y0, x1, y1, panel_x0, panel_y0, panel_x1, panel_y1)`
pub type TextRectEntry = (String, f32, f32, f32, f32, f32, f32, f32, f32);

/// Structural & visual telemetry recorded per painted graph for walk assertions.
#[derive(Serialize, Clone, Debug)]
pub struct GraphMetric {
    pub nodes: usize,
    pub painted_edges: usize,
    pub filled_nodes: Vec<u32>,
    pub active_nodes: Vec<u32>,
    pub circle_d: f32,
    pub bounds: [f32; 4],
}

/// Read-only probe exported every frame to `window.arenaReview`.
#[derive(Serialize, Default)]
pub struct Probe {
    pub orbs: Vec<(f32, f32, f32)>,
    pub numbers: Vec<(u32, String, f32, f32, f32)>,
    pub exchange: Vec<(String, f32, f32, f32)>,
    pub controls: Vec<(String, f32, f32)>,
    pub control_rects: Vec<(String, f32, f32, f32, f32)>,
    pub text_rects: Vec<TextRectEntry>,
    /// `(label, cx, cy, radius)` for graph and inventory circles
    pub node_circles: Vec<(String, f32, f32, f32)>,
    pub graphs: Vec<GraphMetric>,
    pub resting_graphs: Vec<GraphMetric>,
    /// Exact square well rects on Scale screen (`[x0, y0, x1, y1]`).
    pub scale_wells: Vec<[f32; 4]>,
    /// `(circle_diameter, painted_edges)` for the 4 pairs in Scale's smallest-readable-size strip.
    pub scale_size_strip: Vec<(f32, usize)>,
    pub focused: Option<String>,
    #[serde(skip)]
    panel_stack: Vec<Rect>,
    #[serde(skip)]
    pub pending_focus: Option<String>,
}

impl Probe {
    pub fn push_panel(&mut self, r: Rect) {
        self.panel_stack.push(r);
    }

    pub fn pop_panel(&mut self) {
        self.panel_stack.pop();
    }

    pub fn current_panel(&self) -> Rect {
        self.panel_stack
            .last()
            .copied()
            .unwrap_or(Rect::from_min_max(pos2(0.0, 0.0), pos2(10000.0, 10000.0)))
    }

    pub fn record_control(&mut self, id: &str, r: Rect) {
        let c = r.center();
        self.controls.push((id.into(), c.x, c.y));
        self.control_rects
            .push((id.into(), r.min.x, r.min.y, r.max.x, r.max.y));
    }

    pub fn record_text(&mut self, label: &str, r: Rect) {
        if r.width() > 0.0 && r.height() > 0.0 {
            let p = self.current_panel();
            self.text_rects.push((
                label.into(),
                r.min.x,
                r.min.y,
                r.max.x,
                r.max.y,
                p.min.x,
                p.min.y,
                p.max.x,
                p.max.y,
            ));
        }
    }

    pub fn record_circle(&mut self, label: &str, center: Pos2, radius: f32) {
        if radius > 0.0 {
            self.node_circles
                .push((label.into(), center.x, center.y, radius));
        }
    }
}

pub fn panel(ui: &Ui, r: Rect, fill: Color32, stroke: Color32, radius: f32) {
    ui.painter().rect(
        r,
        radius,
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
}

pub fn hit(ui: &mut Ui, probe: &mut Probe, id: &str, r: Rect, sense: Sense) -> Response {
    probe.record_control(id, r);
    let egui_id = Id::new(("constellation", id));
    if probe.pending_focus.as_deref() == Some(id) {
        ui.memory_mut(|m| m.request_focus(egui_id));
        probe.pending_focus = None;
    }
    let resp = ui
        .interact(r, egui_id, sense)
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.has_focus() {
        probe.focused = Some(id.into());
    }
    resp
}

pub fn focus_ring(ui: &Ui, r: Rect, radius: f32, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.0),
            radius + 2.0,
            Stroke::new(2.0, FOCUS_RING),
            StrokeKind::Outside,
        );
    }
}

pub fn paint_text(
    ui: &Ui,
    probe: &mut Probe,
    pos: Pos2,
    align: Align2,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> Rect {
    let s = text.into();
    let r = ui.painter().text(pos, align, &s, font, color);
    probe.record_text(&s, r);
    r
}

pub fn paint_wrapped(
    ui: &Ui,
    probe: &mut Probe,
    top_left: Pos2,
    max_width: f32,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> Rect {
    let s = text.into();
    let galley = ui.fonts_mut(|f| f.layout(s.clone(), font, color, max_width.max(40.0)));
    let r = Rect::from_min_size(top_left, galley.size());
    ui.painter().galley(top_left, galley, color);
    probe.record_text(&s, r);
    r
}

/// Measure height of `ReadLine` rows with hanging indent when lines wrap.
pub fn measure_read_lines(ui: &Ui, max_width: f32, lines: &[ReadLine], font: &FontId) -> f32 {
    let mut y = 0.0f32;
    for (idx, line) in lines.iter().enumerate() {
        let base_indent = line.depth as f32 * RULE_DEPTH;
        let first_w = (max_width - base_indent).max(RULE_MIN_WIDTH);
        let galley = ui.fonts_mut(|f| f.layout(line.text.clone(), font.clone(), TEXT, first_w));
        let rows = galley.rows.len();
        if rows <= 1 {
            y += galley.size().y;
        } else {
            // Re-measure with hanging indent for continuation rows.
            let line_h = galley.rows[0].rect().height();
            let first_len = galley.rows[0].glyphs.len();
            let split_byte = line
                .text
                .char_indices()
                .nth(first_len)
                .map_or(line.text.len(), |(b, _)| b);
            let rest = line.text[split_byte..].trim_start();
            y += line_h;
            if !rest.is_empty() {
                let cont_w = (max_width - base_indent - RULE_HANG).max(RULE_MIN_WIDTH);
                let g2 = ui.fonts_mut(|f| f.layout(rest.to_string(), font.clone(), TEXT, cont_w));
                y += g2.size().y;
            }
        }
        if idx + 1 < lines.len() {
            y += RULE_ROW_GAP;
        }
    }
    y
}

/// Paint `ReadLine` rows with a hanging indent whenever a line wraps.
pub fn paint_read_lines(
    ui: &Ui,
    probe: &mut Probe,
    top_left: Pos2,
    max_width: f32,
    lines: &[ReadLine],
    font: FontId,
    color: Color32,
) -> f32 {
    let mut y = top_left.y;
    for (idx, line) in lines.iter().enumerate() {
        let base_indent = line.depth as f32 * RULE_DEPTH;
        let first_x = top_left.x + base_indent;
        let first_w = (max_width - base_indent).max(RULE_MIN_WIDTH);
        let galley = ui.fonts_mut(|f| f.layout(line.text.clone(), font.clone(), color, first_w));
        if galley.rows.len() <= 1 {
            let r = Rect::from_min_size(pos2(first_x, y), galley.size());
            ui.painter().galley(pos2(first_x, y), galley, color);
            probe.record_text(&line.text, r);
            y = r.bottom();
        } else {
            let first_len = galley.rows[0].glyphs.len();
            let split_byte = line
                .text
                .char_indices()
                .nth(first_len)
                .map_or(line.text.len(), |(b, _)| b);
            let head = line.text[..split_byte].trim_end();
            let rest = line.text[split_byte..].trim_start();

            let g_head = ui.fonts_mut(|f| {
                f.layout(
                    head.to_string(),
                    font.clone(),
                    color,
                    first_w + RULE_WRAP_PAD,
                )
            });
            let r_head = Rect::from_min_size(pos2(first_x, y), g_head.size());
            ui.painter().galley(pos2(first_x, y), g_head, color);
            probe.record_text(head, r_head);
            y = r_head.bottom();

            if !rest.is_empty() {
                let cont_x = first_x + RULE_HANG;
                let cont_w = (max_width - base_indent - RULE_HANG).max(RULE_MIN_WIDTH);
                let g_rest =
                    ui.fonts_mut(|f| f.layout(rest.to_string(), font.clone(), color, cont_w));
                let r_rest = Rect::from_min_size(pos2(cont_x, y), g_rest.size());
                ui.painter().galley(pos2(cont_x, y), g_rest, color);
                probe.record_text(rest, r_rest);
                y = r_rest.bottom();
            }
        }
        if idx + 1 < lines.len() {
            y += RULE_ROW_GAP;
        }
    }
    y
}

/// Paint a standard interactive button with visible keyboard focus ring.
/// Keep `filled: true` for the single primary action per screen; quiet buttons pass `accent = TEXT, filled = false`.
#[allow(clippy::too_many_arguments)]
pub fn button(
    ui: &mut Ui,
    probe: &mut Probe,
    r: Rect,
    id: &str,
    label: &str,
    accent: Color32,
    enabled: bool,
    filled: bool,
) -> bool {
    let resp = enabled.then(|| hit(ui, probe, id, r, Sense::click()));
    let hover = resp.as_ref().is_some_and(|v| v.hovered() || v.has_focus());
    let fill = if !enabled {
        PANEL
    } else if filled {
        if hover {
            Color32::from_rgb(
                accent.r().saturating_add(14),
                accent.g().saturating_add(10),
                accent.b().saturating_add(10),
            )
        } else {
            accent
        }
    } else if hover {
        HOVER_BG
    } else {
        SURFACE
    };
    let border = if !enabled {
        BORDER
    } else if filled {
        accent
    } else if hover {
        LINE
    } else if accent != TEXT {
        accent
    } else {
        BORDER
    };
    let ink = if !enabled {
        DIM_TEXT
    } else if filled {
        DARK_GLYPH
    } else if hover {
        TEXT
    } else {
        accent
    };
    ui.painter().rect(
        r,
        CornerRadius::same(8),
        fill,
        Stroke::new(if filled || hover { 1.4 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    if let Some(ref v) = resp {
        focus_ring(ui, r, 8.0, v);
    }
    let mut font_size = if r.width() < 76.0 { 13.0 } else { 14.0 };
    let make_font = |sz: f32| {
        if filled {
            font_bold(sz)
        } else {
            font_regular(sz)
        }
    };
    let max_lbl_w = (r.width() - 8.0).max(20.0);
    while font_size > 10.5 {
        let w = ui
            .fonts_mut(|f| f.layout_no_wrap(label.into(), make_font(font_size), ink))
            .size()
            .x;
        if w <= max_lbl_w {
            break;
        }
        font_size = (font_size - 0.5).max(10.5);
    }
    let font = make_font(font_size);
    probe.push_panel(r);
    paint_text(
        ui,
        probe,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        ink,
    );
    probe.pop_panel();
    resp.is_some_and(|v| v.clicked())
}

/// Paint a quiet toggle/tab button with subtle pressed state.
pub fn toggle_button(
    ui: &mut Ui,
    probe: &mut Probe,
    r: Rect,
    id: &str,
    label: &str,
    pressed: bool,
) -> bool {
    let resp = hit(ui, probe, id, r, Sense::click());
    let hover = resp.hovered() || resp.has_focus();
    let fill = if pressed {
        Color32::from_rgb(44, 42, 38)
    } else if hover {
        HOVER_BG
    } else {
        SURFACE
    };
    let border = if pressed {
        Color32::from_rgb(138, 114, 82)
    } else if hover {
        LINE
    } else {
        BORDER
    };
    let ink = if pressed { GOLD } else { TEXT };
    ui.painter().rect(
        r,
        CornerRadius::same(8),
        fill,
        Stroke::new(if pressed || hover { 1.3 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    if pressed {
        // Active tab/toggle underline so selected state reads clearly without colour alone.
        let inset = (r.width() * 0.16).clamp(6.0, 14.0);
        let y = r.bottom() - 3.0;
        ui.painter().line_segment(
            [pos2(r.left() + inset, y), pos2(r.right() - inset, y)],
            Stroke::new(2.2, GOLD),
        );
    }
    focus_ring(ui, r, 8.0, &resp);
    let size = if r.width() < 74.0 { 12.5 } else { 13.5 };
    probe.push_panel(r);
    paint_text(
        ui,
        probe,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        if pressed {
            font_bold(size)
        } else {
            font_regular(size)
        },
        ink,
    );
    probe.pop_panel();
    resp.clicked()
}

/// Modal overlay listing credits for the walk icons used in this prototype.
pub fn show_credits_modal(ui: &mut Ui, probe: &mut Probe, screen: Rect, open: &mut bool) {
    ui.painter()
        .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(4, 7, 13, 224));
    let narrow = screen.width() < 360.0;
    let w = (screen.width() - if narrow { 12.0 } else { 20.0 }).min(560.0);
    let h = (screen.height() - if narrow { 12.0 } else { 24.0 }).min(548.0);
    let box_r = Rect::from_center_size(screen.center(), vec2(w, h));
    panel(ui, box_r, PANEL, BORDER, 12.0);
    probe.push_panel(box_r);

    let pad = if narrow { 10.0 } else { 14.0 };
    let heading = if w < 380.0 {
        "Icon Credits"
    } else {
        "Icon Credits · Game-icons.net"
    };
    paint_text(
        ui,
        probe,
        pos2(box_r.left() + pad, box_r.top() + 26.0),
        Align2::LEFT_CENTER,
        heading,
        font_bold(15.0),
        GOLD,
    );
    let close_r = Rect::from_min_size(
        pos2(box_r.right() - pad - 76.0, box_r.top() + 6.0),
        vec2(76.0, 44.0),
    );
    if button(
        ui,
        probe,
        close_r,
        "close-credits",
        "Close",
        TEXT,
        true,
        false,
    ) {
        *open = false;
    }

    let mut y = box_r.top() + 54.0;
    let max_w = box_r.width() - pad * 2.0;
    let f1 = font_regular(if narrow { 11.0 } else { 12.5 });
    let f2 = font_regular(if narrow { 10.0 } else { 11.5 });
    let notice = paint_wrapped(
        ui,
        probe,
        pos2(box_r.left() + pad, y),
        max_w,
        "Game-icons.net assets used in this prototype:",
        f1.clone(),
        MUTED,
    );
    y = notice.bottom() + if narrow { 5.0 } else { 8.0 };

    let credits = constellation_icons::credits_for_keys(&WALK_ICON_KEYS);
    for c in credits {
        let line1 = format!(
            "{} — \"{}\" by {} ({})",
            c.name, c.title, c.creator, c.license
        );
        let h1 = ui
            .fonts_mut(|f| f.layout(line1.clone(), f1.clone(), TEXT, max_w))
            .size()
            .y;
        let h2 = ui
            .fonts_mut(|f| f.layout(c.source_url.clone(), f2.clone(), MUTED, max_w))
            .size()
            .y;
        if y + h1 + 2.0 + h2 > box_r.bottom() - 6.0 {
            break;
        }
        let r1 = paint_wrapped(
            ui,
            probe,
            pos2(box_r.left() + pad, y),
            max_w,
            line1,
            f1.clone(),
            TEXT,
        );
        let r2 = paint_wrapped(
            ui,
            probe,
            pos2(box_r.left() + pad, r1.bottom() + 1.5),
            max_w,
            &c.source_url,
            f2.clone(),
            MUTED,
        );
        y = r2.bottom() + if narrow { 4.5 } else { 7.0 };
    }
    probe.pop_panel();
}

pub fn hud_button(
    ui: &mut Ui,
    probe: &mut Probe,
    rect: Rect,
    id: &str,
    label: &str,
    ink: Color32,
    compact: bool,
) -> bool {
    let resp = ui
        .push_id(id, |ui| {
            ui.put(
                rect,
                arena::battle_hud::button(label, tokens::BATTLE_BTN_BG, ink, compact),
            )
        })
        .inner;
    probe.record_control(id, resp.rect);
    probe.push_panel(resp.rect);
    probe.record_text(label, resp.rect);
    probe.pop_panel();
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_node_status_and_card_uses_the_study_ability_house() {
        for row in arena_core::constellation::roster::POOL {
            assert_eq!(house(row.ability).name, row.house());
        }
        for (key, entry) in &crate::rules::study().entries {
            let houses: Vec<_> = HOUSES
                .iter()
                .filter(|h| h.abilities.contains(&key.as_str()))
                .collect();
            if entry.is_trigger {
                assert!(houses.is_empty());
                assert_eq!(key_color(key), TRIGGER);
                assert_eq!(key_ink(key), TRIGGER);
            } else {
                assert_eq!(houses.len(), 1, "{key}");
                let h = houses[0];
                assert_eq!(key_color(key), rgb(h.rgb), "node fill for {key}");
                let ink = match h.name {
                    "Warlocks" | "Vampires" => arena_core::director::text_srgb(h.rgb),
                    _ => h.rgb,
                };
                assert_eq!(key_ink(key), rgb(ink), "status and card ink for {key}");
            }
        }
    }

    #[test]
    #[should_panic(expected = "no House for ability")]
    fn unknown_ability_has_no_fallback_colour() {
        key_color("missing");
    }

    #[test]
    fn embedded_rgba_portraits_match_160px_and_are_non_blank() {
        for (name, bytes) in [
            ("support", PORTRAIT_SUPPORT),
            ("ally", PORTRAIT_ALLY),
            ("attacker", PORTRAIT_ATTACKER),
        ] {
            assert_eq!(bytes.len(), PORTRAIT_BYTES, "{name} RGBA byte size");
            let lit = bytes
                .chunks_exact(4)
                .filter(|p| p[3] > 200 && (p[0] > 40 || p[1] > 40 || p[2] > 40))
                .count();
            assert!(lit > 400, "{name} portrait appears blank ({lit} lit px)");
        }
    }

    #[test]
    fn final_icon_masks_load_for_walk_subset() {
        for key in WALK_ICON_KEYS {
            let lg = constellation_icons::icon_mask(key, false).expect(key);
            let sm = constellation_icons::icon_mask(key, true).expect(key);
            assert_eq!(lg.alpha.len(), lg.size * lg.size);
            assert_eq!(sm.alpha.len(), sm.size * sm.size);
        }
    }
}
