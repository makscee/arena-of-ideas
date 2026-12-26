//! The page profile is parsed once. Tune edits the same document that Copy JSON exports.
use bevy_egui::egui::{Color32, Vec2, vec2};
use serde_json::Value;
use std::cell::RefCell;

pub const DEFAULTS: &str = include_str!("../review.json");

trait ReadToken: Sized {
    fn read(value: &Value) -> Self;
}
impl ReadToken for Color32 {
    fn read(value: &Value) -> Self {
        Color32::from_hex(value.as_str().expect("hex colour")).expect("valid #rrggbb or #rrggbbaa")
    }
}
impl ReadToken for Vec2 {
    fn read(value: &Value) -> Self {
        Vec2::from(<[f32; 2]>::read(value))
    }
}
macro_rules! numbers {
    ($($ty:ty),*) => { $(impl ReadToken for $ty {
        fn read(value:&Value)->Self {serde_json::from_value(value.clone()).expect("numeric review token")}
    })* }
}
numbers!(
    f32,
    [f32; 2],
    [f32; 4],
    [f32; 3],
    [u8; 3],
    (f32, f32),
    (f32, f32, f32, f32)
);

macro_rules! profile {
    ($($group:ident { $($name:ident : $ty:ty,)* })*) => {
        struct Profile { $($($name: $ty,)*)* }
        impl Profile {
            fn parse(doc:&Value)->Self {
                Self { $($($name: <$ty>::read(&doc[stringify!($group)][stringify!($name)]),)*)* }
            }
        }
        $($(pub fn $name()->$ty { ACTIVE.with_borrow(|p|p.$name) })*)*
    }
}

thread_local! {
    static ACTIVE: RefCell<Profile> = RefCell::new(Profile::parse(&defaults()));
}
pub fn defaults() -> Value {
    serde_json::from_str(DEFAULTS).expect("review.json")
}
pub fn install(doc: &Value) {
    ACTIVE.set(Profile::parse(doc));
}

profile! {
    credits {
        credits_gap: f32,
        credits_line_gap: f32,
        credits_small_gap: f32,
        credits_url_font: f32,
        credits_font: f32,
        credits_body_top: f32,
        credits_close_width: f32,
        credits_title: f32,
        credits_title_y: f32,
        credits_short_title: f32,
        credits_pad: f32,
        credits_height: f32,
        credits_width: f32,
        credits_margin: f32,
        credits_inset: f32,
        credits_narrow: f32,
        icon_cutoff: f32,
    }
    scale {
        strip_diameters:[f32;4],
        scale_short_caption: f32,
        scale_title_height: f32,
        scale_title_min: f32,
        scale_caption_height: f32,
        scale_short_well: f32,
        scale_label_size: f32,
        scale_well_top: f32,
        scale_well_heading: f32,
        scale_narrow_wells: f32,
        scale_strip_max: f32,
        scale_strip_min: f32,
        scale_strip_width: f32,
        scale_wells_width: f32,
        scale_gap: f32,
        scale_note_font: f32,
        scale_note_offset: f32,
        scale_footer: f32,
        scale_phone_max: f32,
        scale_phone_min: f32,
        scale_short_max: f32,
        scale_short_min: f32,
        scale_wide_max: f32,
        scale_wide_min: f32,
        scale_min_height: f32,
        scale_short: f32,
        toggle_narrow: f32,
        scale_narrow: f32,
        scale_inset: f32,
        scale_wide: f32,
    }

    palette {
        bg: Color32,
        field_bg: Color32,
        panel_fill: Color32,
        hover_bg: Color32,
        border: Color32,
        line: Color32,
        gold: Color32,
        text: Color32,
        muted: Color32,
        dark_glyph: Color32,
        focus_ink: Color32,
        mono_ink: Color32,
        node_fill_idle: Color32,
    }

    battle {
        exchange_small_font: f32,
        exchange_caption_pad: f32,
        exchange_label_gap: f32,
        exchange_name_pad: f32,
        exchange_min_radius: f32,
        badge_landing_radius: f32,
        badge_pitch: f32,
        phone_inspect_height: f32,
        wide_tool_width: f32,
        wide_play_width: f32,
        exchange_right_pad: f32,
        exchange_height: f32,
        exchange_short_height: f32,
        exchange_tall_screen: f32,
        crowd_name_width:f32,
        crowd_full_rows_height:f32,
        crowd_pitch:f32,
        crowd_radius:f32,
        crowd_gap:f32,
        exchange_min_clearance: f32,
        battle_bar_bg: Color32,
        battle_bar_border: Color32,
        battle_btn_bg: Color32,
        battle_ink: Color32,
        battle_sub: Color32,
        battle_mint: Color32,
        battle_gold: Color32,
        beat_step_tolerance: f32,
        max_frame_seconds: f32,
        hud_gap: f32,
        reset_width: f32,
        playback_width: f32,
        speed_width: f32,
        step_width: f32,
        next_width: f32,
        hud_radius: f32,
        bar_height: f32,
        seek_font: f32,
        seek_inset: f32,
        speed_presets: [f32; 3],
        min_badge_alpha: f32,
        badge_cutoff: f32,
        inactive_unit_alpha: f32,
        battle_top_pad: f32,
        battle_btn_h_desktop: f32,
        battle_btn_h_phone: f32,
        battle_seek_h: f32,
        battle_seek_margin: f32,
    }

    graph {
        wide_layout: f32,
        caption_inset: f32,
        caption_x_pad: f32,
        caption_gap: f32,
        caption_alpha: f32,
        caption_chord_gap: f32,
        caption_label_gap: f32,
        caption_pair_gap: f32,
        caption_side: f32,
        caption_em: f32,
        caption_clearance: f32,
        node_halo_alpha: f32,
        spent_node_alpha: f32,
        fired_muted_alpha: f32,
        armed_node_alpha: f32,
        dim_inactive_node_alpha: f32,
        graph_bottom_gap: f32,
        graph_side_gap: f32,
        label_em: f32,
        node_pad: f32,
        min_row_pitch: f32,
        ring_clear: f32,
        node_clear: f32,
        min_arrow_mark: f32,
        shaft_threshold: f32,
        spent_edge_alpha: f32,
        spent_edge_desaturation: f32,
        spent_graph_desaturation: f32,
        compact_pitch: Vec2,
        compact_mark_gap: f32,
        compact_pad: f32,
        min_compact_radius: f32,
        three_col_width: f32,
        fixed_gap: f32,
        fixed_min_step: f32,
        full_mark_gap: f32,
        min_full_radius: f32,
        head_overlap: f32,
        compact_radius: f32,
        compact_halo: f32,
        min_halo: f32,
        trigger_halo: f32,
        trigger_extra: f32,
        compact_trigger_extra: f32,
        slash_extent: f32,
        slash_alpha: f32,
        slash_width: f32,
        compact_slash_width: f32,
        idle_fill_alpha: f32,
        glyph_scale: f32,
        compact_glyph_scale: f32,
        arm_gap: f32,
        arm_width: f32,
        compact_arm_width: f32,
        compact_arm_gap: f32,
        arm_gap_range: (f32, f32),
        min_full_circle_px: f32,
        touch_size: f32,
    }

    resting {
        tiny_layout: f32,
        lane_margin: f32,
        lane_gap: f32,
        min_resting_radius: f32,
        stacked_label_gap: f32,
        row_stroke: f32,
        unit_border_alpha: f32,
        hover_border_alpha: f32,
        spent_label_alpha: f32,
        tiny_graph_pad: f32,
        graph_cutoff: f32,
        resting_unit_node_radius_desktop: f32,
        resting_unit_node_radius_phone: f32,
        resting_status_node_radius_desktop: f32,
        resting_status_node_radius_phone: f32,
        resting_status_name_font_desktop: f32,
        resting_status_name_font_phone: f32,
        resting_status_top_gap_desktop: f32,
        resting_status_top_gap_phone: f32,
        resting_status_row_gap: f32,
        resting_status_row_pad_x: f32,
        resting_status_row_pad_y: f32,
        resting_status_icon_text_gap: f32,
        resting_row_corner_radius: f32,
        resting_row_hover_bg: Color32,
        tiny_gap_ratio: f32,
        tiny_min_gap: f32,
        resting_name_opacity: f32,
    }

    card {
        diagram_left_margin: f32,
        diagram_name_gap: f32,
        diagram_label_rise: f32,
        diagram_label_pitch: f32,
        diagram_name_pad: f32,
        diagram_max_rise: f32,
        diagram_min_rise: f32,
        diagram_pad: f32,
        diagram_short_pad: f32,
        diagram_narrow_pad: f32,
        diagram_short_pitch: f32,
        diagram_max_pitch: f32,
        diagram_min_pitch: f32,
        diagram_medium: f32,
        diagram_large: f32,
        diagram_large_height: f32,
        diagram_large_width: f32,
        diagram_short_height: f32,
        diagram_small_margin: f32,
        diagram_medium_margin: f32,
        diagram_margin: f32,
        diagram_medium_width: f32,
        card_footer: f32,
        card_short_footer: f32,
        card_tab_gap: f32,
        card_charge_gap: f32,
        card_orb_pitch: f32,
        card_orb_x: f32,
        card_title: f32,
        diagram_small: f32,
        card_inset: f32,
        card_short_height: f32,
        caption_wrap_gap: f32,
        caption_wide_pitch: f32,
        caption_text_inset: f32,
        caption_end_gap: f32,
        caption_inner_gap: f32,
        caption_outer_gap: f32,
        caption_down_rise: f32,
        caption_above: f32,
        caption_below: f32,
        caption_compact_rise: f32,
        recipient_ink: Color32,
        event_ink: Color32,
        ability_title_y: f32,
        ability_rule_y: f32,
        narrow_card: f32,

        rule_depth: f32,
        rule_hang: f32,
        rule_min_width: f32,
        rule_row_gap: f32,
        rule_wrap_pad: f32,
        inspect_scrim: Color32,
        inspect_anchor_gap: f32,
        inspect_card_bg: Color32,
        inspect_card_border: Color32,
        inspect_card_width_desktop: f32,
        inspect_card_radius: f32,
        inspect_rule_font: f32,
    }

    interaction {
        chain_clearance: f32,
        active_halo_scale: f32,
        spent_desaturation: f32,
    }

    grid {
        spacious_width: f32,
        spacious_height: f32,
    }

    editor {
        board_label_space:f32,cell_width_limit:f32,cell_height_limit:f32,
        node_size: f32,
        small_node_size: f32,
        name_size: f32,
        arrow_width: f32,
        light_up_time: f32,
        magnet_distance: f32,
        touch_lift: f32,
        slot_faintness: f32,
        drag_threshold: f32,
        settle_time: f32,
        ghost_alpha: f32,
        slot_size: f32,
        slot_mobile: f32,
        side_width: f32,
        side_max_width: f32,
        rail_gap: f32,
        shelf_height: f32,
        shelf_mobile: f32,
        shelf_tiny: f32,
        shelf_cell: f32,
        parent_height: f32,
        parent_phone: f32,
        parent_small: f32,
        board_step: f32,
        board_rise: f32,
        arc_gap: f32,
        arc_width: f32,
        arc_span: f32,
        arc_bar: f32,
        mark_width: f32,
        pointer_scale: f32,
        preview_alpha: f32,
        swap_size: f32,
        small_header: f32,
        shelf_label: f32,
        node_label_gap: f32,
        slot_word: f32,
        tap_interval: f32,
    }

    layout {
        shop_unit_scale: f32,
        unit_orb_offset: f32,
        unit_orb_scale: f32,
        unit_max_scale: f32,
        unit_short_scale: f32,
        page_pad: f32,
        section_gap: f32,
        section_height: f32,
        heading_size: f32,
        body_size: f32,
        hint_size: f32,
        note_size: f32,
        small_size: f32,
        thin: f32,
        dash: f32,
        dash_space: f32,
        corner: f32,
        button_curve: f32,
        pill_curve: f32,
        editor_wide: f32,
        short_height: f32,
        portrait_small: f32,
        portrait_radius: f32,
        unit_title: f32,
        primary_size: f32,
        card_pad: f32,
        toolbar_width: f32,
        tune_width: f32,
        tune_height: f32,
        intro_height: f32,
        unit_width: f32,
        shop_graph_height: f32,
        read_font: f32,
        read_width: f32,
        well_inset: f32,
        slot_pad: f32,
        info_height: f32,
        header_side: f32,
    }

    chrome {
        backdrop: Color32,
        choice: Color32,
        rule_line: Color32,
        quiet: Color32,
        paper: Color32,
        secondary: Color32,
        danger: Color32,
        disabled: Color32,
        slot_line: Color32,
    }

    houses {
        house_paladins: [u8; 3],
        house_druids: [u8; 3],
        house_medics: [u8; 3],
        house_mages: [u8; 3],
        house_assassins: [u8; 3],
        house_meta: [u8; 3],
        house_witches: [u8; 3],
        house_warlocks: [u8; 3],
        house_death_knights: [u8; 3],
        house_vampires: [u8; 3],
        trigger: Color32,
    }
}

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
        caption_side(),
        4.5,
        clear + 2.5,
        clear + 12.,
        clear + 20.,
    ]
}

pub fn compact_size(cols: f32, rows: f32) -> Vec2 {
    vec2(cols, rows) * compact_pitch() + vec2(30., 29.)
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
    let top = radius + if top_slot { 44. + 5. } else { node_pad() };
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
// Horizontal and vertical pitch and node radius at the available size.
pub fn full_grid(
    size: Vec2,
    cols: f32,
    rows: f32,
    node_cols: f32,
    has_extra: bool,
    has_top_extra: bool,
) -> (f32, f32, f32) {
    let spacious = size.x >= spacious_width() && size.y >= spacious_height();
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

// Opacity of units (spirits, orbs, under-unit graphs) not involved in the firing wave.

// Clearance between the exchange and the unit row.
