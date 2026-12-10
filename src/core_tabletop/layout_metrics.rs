//! Single source of truth for Core Autobattler 1920×1080 design-space layout geometry.
//!
//! Consumed identically by 3D card meshes, recessed sockets, hit tests, upper Graft pockets,
//! reorder insertion bars, tucked `◈` Aura chips, and Inspect / Chronicle overlays so visual
//! framing and pointer interaction stay pixel-locked at every resolution (including 16:10 Retina).

use bevy::prelude::*;

use crate::{
    core_combat::CombatSide,
    layout::{DESIGN_W, LANE_H, LANE_W, PX_PER_UNIT},
};

pub const CARD_W: f32 = LANE_W / PX_PER_UNIT;
pub const CARD_H: f32 = CARD_W * 7.0 / 5.0;

// Depth planes (3D world Z)
pub const DESK_Z: f32 = -0.80;
pub const SOCKET_Z: f32 = -0.792;
pub const SHADOW_Z: f32 = -0.782;
pub const REST_Z: f32 = 0.0;
pub const HOVER_Z: f32 = 1.65;
pub const DRAG_Z: f32 = 2.60;
pub const CLASH_Z: f32 = 1.25;
pub const INSPECT_Z: f32 = 4.60;

// Prep layout (1920×1080 design px): enlarged 1.06× cards filling the canvas cleanly
pub const PREP_SCALE: f32 = 1.06;
pub const PREP_CARD_W: f32 = LANE_W * PREP_SCALE; // ~237.4 px
pub const PREP_CARD_H: f32 = LANE_H * PREP_SCALE; // ~332.8 px
pub const PREP_STEP: f32 = 274.0;
pub const PREP_XS: [f32; 5] = [336.0, 610.0, 884.0, 1158.0, 1432.0];
pub const SHOP_ROW_Y: f32 = 214.0;
pub const PREP_MIDLINE_Y: f32 = 418.0;
pub const YOU_PREP_Y: f32 = 618.0;

// Hand layout (8-slot fanned tray showing full portrait + top of idea box at rest, 100% on-screen on hover)
pub const HAND_CENTER_X: f32 = 900.0;
pub const HAND_BASE_Y: f32 = 964.0;
pub const HAND_HOVER_Y: f32 = 824.0;
pub const HAND_SCALE: f32 = 0.90;
pub const HAND_HOVER_SCALE: f32 = 1.24;
pub const HAND_SPAN: f32 = 1220.0;
pub const HAND_MAX_PITCH: f32 = 172.0;

// Right-flank Prep controls & Sell drop zone (clear of Slot 5 right edge = 1551px)
pub const RIGHT_COL_X: f32 = 1608.0;
pub const RIGHT_COL_W: f32 = 286.0;
pub const SELL_ZONE_RECT: (f32, f32, f32, f32) = (1608.0, 470.0, 1894.0, 756.0);

// Combat layout (Hand & Shop buttons gone -> full-canvas 1.12× / 1.02× / 0.94× cards + bottom Chronicle)
pub const ENEMY_COMBAT_Y: f32 = 264.0;
pub const YOU_COMBAT_Y: f32 = 668.0;
pub const COMBAT_MIDLINE_Y: f32 = (ENEMY_COMBAT_Y + YOU_COMBAT_Y) * 0.5; // 466.0
pub const CHRONICLE_TOP: f32 = 886.0;
pub const CHRONICLE_BOTTOM: f32 = 1068.0;

// 3D Card Zoom / Inspect layout (generous 2.04× hero card + crisp 1.32× related card)
pub const INSPECT_SCALE: f32 = 2.04;
pub const INSPECT_RELATED_SCALE: f32 = 1.32;
pub const INSPECT_CENTER_SOLO: Vec2 = Vec2::new(DESIGN_W * 0.5, 515.0);
pub const INSPECT_CENTER_WITH_RELATED: Vec2 = Vec2::new(620.0, 515.0);

// Spatial contract for Reorder vs. Strictly-Above-Title Upper Graft Pocket
pub const GRAFT_POCKET_W: f32 = 196.0;
pub const BOARD_REORDER_Y_MIN: f32 = 450.0;
pub const BOARD_REORDER_Y_MAX: f32 = 824.0;

/// Exact screen-space half-width (design px) of a 3D card at `scale` (with depth compensation).
#[inline]
pub fn card_half_w(scale: f32) -> f32 {
    LANE_W * 0.5 * scale
}

/// Exact screen-space half-height (design px) of a 3D card at `scale` (with depth compensation).
#[inline]
pub fn card_half_h(scale: f32) -> f32 {
    LANE_H * 0.5 * scale
}

/// Prep Shop row layout (`3` T1 / `4` T2 / `5` T3–T4), aligned with the 5-slot Board below.
pub fn shop_slot_layout(count: usize, idx: usize) -> (f32, f32) {
    match count {
        0..=3 => {
            let xs = [PREP_XS[1], PREP_XS[2], PREP_XS[3]];
            (xs[idx.min(2)], PREP_SCALE)
        }
        4 => {
            let step = PREP_STEP;
            let start = PREP_XS[2] - 1.5 * step;
            (start + idx.min(3) as f32 * step, PREP_SCALE)
        }
        _ => (PREP_XS[idx.min(4)], PREP_SCALE),
    }
}

/// Combat row layout anchored so Slot 1 (`idx == 0`) ALWAYS aligns vertically between You and Enemy,
/// while expanding cleanly across the full 1920px stage without colliding with left-flank Team Auras.
pub fn combat_slot_layout(max_row_count: usize, idx: usize) -> (f32, f32) {
    match max_row_count {
        0..=5 => {
            let xs = [310.0, 635.0, 960.0, 1285.0, 1610.0];
            (xs[idx.min(4)], 1.12)
        }
        6 => {
            let start = 266.0;
            let step = 280.0;
            (start + idx.min(5) as f32 * step, 1.02)
        }
        _ => {
            let start = 250.0;
            let step = 242.0;
            (start + idx.min(6) as f32 * step, 0.94)
        }
    }
}

/// Rest pose `(center, rot_z, scale)` for a card in the fanned 8-slot Hand.
pub fn hand_slot_layout(count: usize, idx: usize) -> (Vec2, f32, f32) {
    if count == 0 {
        return (Vec2::new(HAND_CENTER_X, HAND_BASE_Y), 0.0, HAND_SCALE);
    }
    let pitch = if count <= 1 {
        0.0
    } else {
        (HAND_SPAN / (count as f32 - 1.0)).min(HAND_MAX_PITCH)
    };
    let center = (count as f32 - 1.0) * 0.5;
    let rel = idx as f32 - center;
    let x = HAND_CENTER_X + rel * pitch;
    let arc_y = HAND_BASE_Y + rel * rel * 2.8;
    let rot = (-rel * 0.024).clamp(-0.085, 0.085);
    (Vec2::new(x, arc_y), rot, HAND_SCALE)
}

/// Smooth neighbor fan displacement (design px) when hovering `hovered_idx` in Hand.
pub fn hand_hover_neighbor_shift(idx: usize, hovered_idx: Option<usize>) -> f32 {
    let Some(h) = hovered_idx else {
        return 0.0;
    };
    if idx == h {
        return 0.0;
    }
    let dist = idx.abs_diff(h) as f32;
    let dir = if idx < h { -1.0 } else { 1.0 };
    dir * (58.0 / (1.0 + 0.55 * (dist - 1.0)))
}

/// Upper Graft Pocket rectangle `(left, top, right, bottom)` situated STRICTLY ABOVE Board slot
/// `slot_idx`'s top edge (`y = 410..449`, while card top is `451.6`). Dragging horizontally across
/// ANY part of a card—including its title bar—stays inside `BOARD_REORDER_Y_MIN..=MAX` and never
/// triggers an accidental graft!
pub fn graft_pocket_rect(slot_idx: usize) -> (f32, f32, f32, f32) {
    let cx = PREP_XS[slot_idx.min(4)];
    let bottom = YOU_PREP_Y - card_half_h(PREP_SCALE) - 2.6; // ~449.0 (strictly above card top!)
    let top = bottom - 39.0; // ~410.0 (strictly below Shop pills @ 408!)
    (
        cx - GRAFT_POCKET_W * 0.5,
        top,
        cx + GRAFT_POCKET_W * 0.5,
        bottom,
    )
}

pub fn point_in_rect(p: Vec2, r: (f32, f32, f32, f32)) -> bool {
    p.x >= r.0 && p.x <= r.2 && p.y >= r.1 && p.y <= r.3
}

pub fn in_sell_zone(pos: Vec2) -> bool {
    point_in_rect(pos, SELL_ZONE_RECT)
}

/// Computes the insertion slot index `0..=target_count` when dragging horizontally across the Board.
pub fn board_insertion_slot(cursor_x: f32, target_count: usize) -> usize {
    if target_count == 0 {
        return 0;
    }
    let rel = ((cursor_x - PREP_XS[0]) / PREP_STEP + 0.5).floor() as isize;
    rel.clamp(0, target_count as isize) as usize
}

/// X coordinate for the vertical brass insertion bar when reordering or deploying at `insert_idx`.
pub fn board_insertion_bar_x(insert_idx: usize, final_count: usize) -> f32 {
    if final_count <= 1 || insert_idx == 0 {
        return PREP_XS[0] - PREP_CARD_W * 0.5 - 14.0;
    }
    let clamped = insert_idx.min(4);
    if insert_idx >= final_count {
        let last = (final_count - 1).min(4);
        return PREP_XS[last] + PREP_CARD_W * 0.5 + 14.0;
    }
    (PREP_XS[clamped - 1] + PREP_XS[clamped]) * 0.5
}

/// Tucked `◈` Unit Aura chip Y anchor during Combat:
/// Enemy auras tuck cleanly ABOVE enemy cards; You auras tuck cleanly BELOW player cards.
/// Keeps the midline clash seam 100% unobstructed at all times!
pub fn combat_aura_chip_y(side: CombatSide, card_y: f32, scale: f32) -> f32 {
    let hh = card_half_h(scale);
    match side {
        CombatSide::Enemy => (card_y - hh - 29.0).max(56.0),
        CombatSide::You => (card_y + hh + 6.0).min(CHRONICLE_TOP - 28.0),
    }
}

/// Visual midpoint Y for the `★ CLASH` impact seam badge between Enemy Slot 1 and You Slot 1.
pub fn combat_clash_seam_y(enemy_y: f32, you_y: f32, scale: f32) -> f32 {
    let enemy_bottom = enemy_y + card_half_h(scale);
    let you_top = you_y - card_half_h(scale);
    (enemy_bottom + you_top) * 0.5
}

/// Maximum symmetric lunge travel per Slot-1 card that preserves at least `min_seam_gap` design px
/// between colliding cards.
pub fn max_clash_lunge_px(scale: f32, min_seam_gap: f32) -> f32 {
    let gap = (YOU_COMBAT_Y - ENEMY_COMBAT_Y) - 2.0 * card_half_h(scale);
    ((gap - min_seam_gap) * 0.5).clamp(16.0, 48.0)
}

pub fn hit_test_card(pos: Vec2, center: Vec2, scale: f32) -> bool {
    (pos.x - center.x).abs() <= card_half_w(scale)
        && (pos.y - center.y).abs() <= card_half_h(scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::DESIGN_H;

    #[test]
    fn prep_bands_do_not_overlap_and_stay_within_canvas() {
        let hud_bottom = 46.0;
        let shop_top = SHOP_ROW_Y - card_half_h(PREP_SCALE);
        let shop_bottom = SHOP_ROW_Y + card_half_h(PREP_SCALE);
        let shop_btn_bottom = shop_bottom + 27.0;
        let board_top = YOU_PREP_Y - card_half_h(PREP_SCALE);
        let board_bottom = YOU_PREP_Y + card_half_h(PREP_SCALE);
        let hand_top = HAND_BASE_Y - card_half_h(HAND_SCALE);
        let hand_hover_bottom = HAND_HOVER_Y + card_half_h(HAND_HOVER_SCALE);

        assert!(shop_top > hud_bottom, "Shop top {shop_top} clears HUD {hud_bottom}");
        assert!(
            shop_btn_bottom < board_top - 40.0,
            "Shop pills {shop_btn_bottom} leave generous room for Upper Graft Pocket above Board top {board_top}"
        );
        assert!(
            PREP_XS[4] + card_half_w(PREP_SCALE) < RIGHT_COL_X - 24.0,
            "Slot 5 clears Right column controls"
        );
        assert!(
            PREP_XS[0] - card_half_w(PREP_SCALE) > 190.0,
            "Slot 1 leaves clean left flank for Team Auras"
        );
        assert!(
            board_bottom + 24.0 < hand_top,
            "Board auras ({}) stay strictly clear of Hand top ({hand_top})",
            board_bottom + 24.0
        );
        assert!(
            hand_hover_bottom < DESIGN_H - 12.0,
            "Hovered Hand card bottom {hand_hover_bottom} fits 100% on-screen"
        );
    }

    #[test]
    fn graft_pocket_is_strictly_above_card_title_and_clear_of_shop_pills() {
        let shop_pill_bottom = SHOP_ROW_Y + card_half_h(PREP_SCALE) + 27.0;
        let board_top = YOU_PREP_Y - card_half_h(PREP_SCALE);
        let pocket = graft_pocket_rect(0);
        assert!(
            pocket.1 >= shop_pill_bottom + 2.0,
            "Graft pocket top {} must clear Shop pills bottom {shop_pill_bottom}",
            pocket.1
        );
        assert!(
            pocket.3 < board_top,
            "Graft pocket bottom {} must sit strictly ABOVE Board card top {board_top} so horizontal title drags never graft",
            pocket.3
        );
        assert!(
            pocket.3 <= BOARD_REORDER_Y_MIN,
            "Graft pocket bottom {} must not overlap horizontal Reorder band {BOARD_REORDER_Y_MIN}",
            pocket.3
        );
    }

    #[test]
    fn combat_rows_clear_hud_seam_auras_team_flank_and_chronicle_at_5_6_and_7_slots() {
        for slots in [5usize, 6, 7] {
            let (x0, sc) = combat_slot_layout(slots, 0);
            let (x_last, _) = combat_slot_layout(slots, slots - 1);
            let hw = card_half_w(sc);
            let hh = card_half_h(sc);

            // Horizontal canvas + left-flank team aura room (130px wide pill at x=16..144)
            assert!(
                x0 - hw >= 140.0,
                "slots={slots}: Slot 1 left {} clears left Team Aura flank",
                x0 - hw
            );
            assert!(
                x_last + hw <= DESIGN_W - 24.0,
                "slots={slots}: last slot right {} fits inside 1920px",
                x_last + hw
            );

            // Vertical clearance: HUD -> Enemy Auras -> Enemy Cards -> Clash Seam -> You Cards -> You Auras -> Chronicle
            let enemy_aura_y = combat_aura_chip_y(CombatSide::Enemy, ENEMY_COMBAT_Y, sc);
            let you_aura_y = combat_aura_chip_y(CombatSide::You, YOU_COMBAT_Y, sc);
            assert!(enemy_aura_y >= 54.0, "slots={slots}: Enemy aura clears HUD");
            assert!(
                enemy_aura_y + 24.0 <= ENEMY_COMBAT_Y - hh + 2.0,
                "slots={slots}: Enemy aura stays above Enemy card"
            );
            assert!(
                you_aura_y >= YOU_COMBAT_Y + hh + 2.0,
                "slots={slots}: You aura sits cleanly under You card"
            );
            assert!(
                you_aura_y + 24.0 <= CHRONICLE_TOP - 2.0,
                "slots={slots}: You aura clears bottom Chronicle top"
            );

            let seam_gap = (YOU_COMBAT_Y - hh) - (ENEMY_COMBAT_Y + hh);
            assert!(
                seam_gap >= 48.0,
                "slots={slots}: rest midline seam gap ({seam_gap:.1}px) must stay airy"
            );
        }
    }
}
