//! Scale study screen:
//! - Top full-size graph (3 or 5 columns) invariant to Words and Colour switches.
//! - True 132, 96, and 66 px square compact wells with separate circle-size captions
//!   and "too small to read" below the 15 px minimum circle.
//! - Compact "Smallest readable size" strip showing connected (Expose -> Missile)
//!   at exact 30, 22, 18, and 15 px circle diameters.
//! - Status fragments (Shield 1 live, Thorns 3 live, Expose 1 spent) using State Language B.
use super::Session;
use super::graph::{self, GraphSpec};
use super::rules::{self, Draft};
use super::theme::{self, Probe};
use arena_core::constellation::SourceId;
use bevy_egui::egui::{Align2, Color32, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

const SIZE_STRIP_DIAMETERS: [f32; 4] = [30.0, 22.0, 18.0, 15.0];

pub fn show_scale(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    let study = rules::study();
    let code_idx = usize::from(s.run.scale_wide).min(study.scale.len().saturating_sub(1));
    let draft = Draft::parse_code(&study.scale[code_idx]).expect("valid study scale code");
    let full_graph = draft.to_graph(
        SourceId(1),
        |k| s.f.node_id_for_key(k),
        |k| s.f.amount_for_key(k, true, false),
    );
    let show_words = s.run.scale_words;
    let use_colour = s.run.scale_colour;
    let wide = bounds.width() >= 720.0;

    // Top control strip: 3 cols | 5 cols | Words | Colour (active tabs underlined)
    let ctrl_h = 44.0;
    let gap = 6.0;
    let cw = (bounds.width() - gap * 3.0) / 4.0;
    let ctrl_r = |i: usize| {
        Rect::from_min_size(
            pos2(bounds.left() + i as f32 * (cw + gap), bounds.top()),
            vec2(cw, ctrl_h),
        )
    };
    if theme::toggle_button(
        ui,
        probe,
        ctrl_r(0),
        "scale-3",
        if bounds.width() < 360.0 {
            "3 col"
        } else {
            "3 columns"
        },
        !s.run.scale_wide,
    ) {
        s.run.scale_wide = false;
    }
    if theme::toggle_button(
        ui,
        probe,
        ctrl_r(1),
        "scale-5",
        if bounds.width() < 360.0 {
            "5 col"
        } else {
            "5 columns"
        },
        s.run.scale_wide,
    ) {
        s.run.scale_wide = true;
    }
    let words_label = if cw < 96.0 {
        if show_words { "Words" } else { "No txt" }
    } else if show_words {
        "Words: on"
    } else {
        "Words: off"
    };
    if theme::toggle_button(ui, probe, ctrl_r(2), "words", words_label, show_words) {
        s.run.scale_words = !s.run.scale_words;
    }
    let colour_label = if cw < 96.0 {
        if use_colour { "Colour" } else { "Mono" }
    } else if use_colour {
        "Colour: on"
    } else {
        "Colour: off"
    };
    if theme::toggle_button(ui, probe, ctrl_r(3), "colour", colour_label, use_colour) {
        s.run.scale_colour = !s.run.scale_colour;
    }

    let tiny = !wide && bounds.height() < 540.0;
    let body_top = bounds.top() + ctrl_h + if tiny { 6.0 } else { 8.0 };
    let body_h = (bounds.bottom() - body_top).max(160.0);

    // Top panel: Full build large (ALWAYS full-size for both 3 and 5 columns at every viewport!).
    // Fixed 16px footer reserved inside full_panel so toggling Words never shifts or resizes the graph.
    let full_h = if wide {
        (body_h * 0.51).clamp(236.0, 254.0)
    } else if tiny {
        (body_h * 0.46).clamp(206.0, 214.0)
    } else {
        (body_h * 0.48).clamp(238.0, 252.0)
    };
    let full_panel =
        Rect::from_min_size(pos2(bounds.left(), body_top), vec2(bounds.width(), full_h));
    theme::panel(ui, full_panel, theme::FIELD_BG, theme::BORDER, 10.0);
    probe.push_panel(full_panel);

    let footer_h = 16.0;
    let pad = if tiny { 4.0 } else { 8.0 };
    let full_inner = Rect::from_min_max(
        pos2(full_panel.left() + pad, full_panel.top() + pad),
        pos2(full_panel.right() - pad, full_panel.bottom() - footer_h),
    );
    let mut full_spec = GraphSpec::full(&full_graph);
    full_spec.show_words = show_words;
    full_spec.use_colour = use_colour;
    full_spec.edge_captions = show_words;
    let top_layout = graph::paint_graph(ui, probe, &mut s.assets, full_inner, &full_spec);
    if show_words && top_layout.captions_omitted {
        theme::paint_text(
            ui,
            probe,
            pos2(full_panel.center().x, full_panel.bottom() - 8.5),
            Align2::CENTER_CENTER,
            "Edge captions omitted at this width",
            theme::font_regular(10.5),
            if use_colour {
                theme::MUTED
            } else {
                Color32::WHITE
            },
        );
    }
    probe.pop_panel();

    let lower_top = full_panel.bottom() + if tiny { 5.0 } else { 8.0 };
    let lower_r = Rect::from_min_max(pos2(bounds.left(), lower_top), bounds.max);

    if wide {
        // Desktop: 3 panels side by side — Square wells | Smallest readable size | Status fragments.
        let g = 8.0;
        let wells_w = 342.0;
        let strip_w = 304.0;
        let wells_r = Rect::from_min_size(lower_r.min, vec2(wells_w, lower_r.height()));
        let strip_r = Rect::from_min_size(
            pos2(wells_r.right() + g, lower_r.top()),
            vec2(strip_w, lower_r.height()),
        );
        let frags_r = Rect::from_min_max(pos2(strip_r.right() + g, lower_r.top()), lower_r.max);
        paint_wells(ui, s, probe, wells_r, &full_graph, show_words, use_colour);
        paint_size_strip(ui, s, probe, strip_r, show_words, use_colour);
        paint_fragments(ui, s, probe, frags_r, show_words, use_colour);
    } else {
        // Phones (390, 375, 320): 2-tab switch so true 132/96/66 squares AND exact 30/22/18/15 strip
        // + fragments each have clean room at every size without shrinking any target.
        let tab_h = 40.0;
        let tab_gap = 6.0;
        let tw = (lower_r.width() - tab_gap) * 0.5;
        let t0 = Rect::from_min_size(lower_r.min, vec2(tw, tab_h));
        let t1 = Rect::from_min_size(pos2(t0.right() + tab_gap, lower_r.top()), vec2(tw, tab_h));
        if theme::toggle_button(
            ui,
            probe,
            t0,
            "scale-tab-wells",
            "Wells 132/96/66",
            !s.scale_sizes_tab,
        ) {
            s.scale_sizes_tab = false;
        }
        if theme::toggle_button(
            ui,
            probe,
            t1,
            "scale-tab-sizes",
            "Sizes & fragments",
            s.scale_sizes_tab,
        ) {
            s.scale_sizes_tab = true;
        }
        let content_r = Rect::from_min_max(
            pos2(lower_r.left(), t0.bottom() + if tiny { 5.0 } else { 6.0 }),
            lower_r.max,
        );
        if !s.scale_sizes_tab {
            paint_wells(ui, s, probe, content_r, &full_graph, show_words, use_colour);
        } else {
            let strip_h = (content_r.height() * 0.54).clamp(116.0, 148.0);
            let strip_r = Rect::from_min_size(content_r.min, vec2(content_r.width(), strip_h));
            let frags_r = Rect::from_min_max(
                pos2(
                    content_r.left(),
                    strip_r.bottom() + if tiny { 5.0 } else { 6.0 },
                ),
                content_r.max,
            );
            paint_size_strip(ui, s, probe, strip_r, show_words, use_colour);
            paint_fragments(ui, s, probe, frags_r, show_words, use_colour);
        }
    }
}

/// True 132×132, 96×96, and 66×66 px square wells at every viewport.
/// Header/footer space is fixed so toggling Words never shifts any well or graph.
fn paint_wells(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    graph: &arena_core::constellation::Graph,
    show_words: bool,
    use_colour: bool,
) {
    theme::panel(ui, area, theme::PANEL, theme::BORDER, 10.0);
    probe.push_panel(area);
    let mut widths: Vec<f32> = rules::study().widths.iter().map(|&w| w as f32).collect();
    widths.sort_by(|a, b| b.total_cmp(a)); // 132, 96, 66
    let total_w: f32 = widths.iter().sum(); // 294px
    let side_pad = if area.width() < 316.0 { 3.0 } else { 8.0 };
    let avail = (area.width() - side_pad * 2.0).max(total_w);
    let scale_gap = ((avail - total_w) / 2.0).clamp(3.0, 14.0);
    let mut x = area.left() + ((area.width() - (total_w + scale_gap * 2.0)) * 0.5).max(2.0);

    // Fixed header and baseline regardless of `show_words` so toggling Words never moves graphs.
    let header_y = area.top() + 14.0;
    let well_top = area.top() + 26.0;
    let mut too_small_widths: Vec<i32> = Vec::new();

    for w in widths {
        // True square: width == height == w!
        let well = Rect::from_min_size(pos2(x, well_top), vec2(w, w));
        probe
            .scale_wells
            .push([well.min.x, well.min.y, well.max.x, well.max.y]);

        if show_words {
            theme::paint_text(
                ui,
                probe,
                pos2(well.center().x, header_y),
                Align2::CENTER_CENTER,
                format!("{} px", w as i32),
                theme::font_bold(11.5),
                if use_colour {
                    theme::TEXT
                } else {
                    Color32::WHITE
                },
            );
        }
        ui.painter().rect(
            well,
            6.0,
            theme::FIELD_BG,
            Stroke::new(1.0, Color32::from_rgb(79, 101, 124)),
            StrokeKind::Inside,
        );
        let mut spec = GraphSpec::compact(graph);
        spec.show_words = false;
        spec.use_colour = use_colour;
        spec.fill_well = true;
        let layout = graph::paint_graph(ui, probe, &mut s.assets, well.shrink(2.0), &spec);
        let diam = (layout.radius * 2.0).round() as i32;
        if diam < graph::MIN_CIRCLE_PX as i32 {
            too_small_widths.push(w as i32);
        }
        if show_words {
            let cap = if w < 72.0 {
                format!("○ {diam}px")
            } else {
                format!("circle {diam}px")
            };
            theme::paint_text(
                ui,
                probe,
                pos2(well.center().x, well.bottom() + 11.0),
                Align2::CENTER_CENTER,
                cap,
                theme::font_regular(11.0),
                if use_colour {
                    theme::MUTED
                } else {
                    Color32::WHITE
                },
            );
        }
        x += w + scale_gap;
    }

    if show_words && !too_small_widths.is_empty() {
        let note = if too_small_widths.len() == 1 {
            format!("{} px well: too small to read", too_small_widths[0])
        } else {
            let list: Vec<String> = too_small_widths.iter().map(|w| format!("{w}")).collect();
            format!("{} px wells: too small to read", list.join(" / "))
        };
        theme::paint_text(
            ui,
            probe,
            pos2(area.center().x, area.bottom() - 12.0),
            Align2::CENTER_CENTER,
            note,
            theme::font_regular(11.0),
            if use_colour {
                theme::BATTLE_GOLD
            } else {
                Color32::WHITE
            },
        );
    }
    probe.pop_panel();
}

/// Compact "Smallest readable size" strip: connected (Expose -> Missile) drawn by the
/// normal compact graph painter at exact 30, 22, 18, and 15 px circle diameters.
fn paint_size_strip(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    show_words: bool,
    use_colour: bool,
) {
    theme::panel(ui, area, theme::PANEL, theme::BORDER, 10.0);
    probe.push_panel(area);
    let title_h = 18.0;
    let cap_h = 16.0;
    if show_words {
        theme::paint_text(
            ui,
            probe,
            pos2(area.left() + 10.0, area.top() + 10.0),
            Align2::LEFT_CENTER,
            "Smallest readable size",
            theme::font_bold(11.5),
            if use_colour {
                theme::MUTED
            } else {
                Color32::WHITE
            },
        );
    }

    let pair_graph = rules::fragment_graph(
        &s.f.build,
        s.f.node_id_for_key("expose"),
        &[s.f.node_id_for_key("shot")],
    );
    let inner = Rect::from_min_max(
        pos2(area.left() + 6.0, area.top() + title_h + 2.0),
        pos2(area.right() - 6.0, area.bottom() - 4.0),
    );
    let gap = 5.0;
    let col_w = (inner.width() - gap * 3.0) / 4.0;
    for (i, &diam) in SIZE_STRIP_DIAMETERS.iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(inner.left() + i as f32 * (col_w + gap), inner.top()),
            vec2(col_w, inner.height()),
        );
        theme::panel(ui, cell, theme::FIELD_BG, theme::BORDER, 7.0);
        probe.push_panel(cell);
        let g_area = Rect::from_min_max(
            pos2(cell.left() + 2.0, cell.top() + 2.0),
            pos2(cell.right() - 2.0, cell.bottom() - cap_h),
        );
        let mut spec = GraphSpec::compact(&pair_graph);
        spec.show_words = false;
        spec.use_colour = use_colour;
        spec.fixed_radius = Some(diam * 0.5);
        let layout = graph::paint_graph(ui, probe, &mut s.assets, g_area, &spec);
        probe.scale_size_strip.push((
            (layout.radius * 2.0 * 10.0).round() / 10.0,
            layout.painted_edges,
        ));

        if show_words {
            theme::paint_text(
                ui,
                probe,
                pos2(cell.center().x, cell.bottom() - 9.0),
                Align2::CENTER_CENTER,
                format!("{}px", diam as i32),
                theme::font_regular(11.0),
                if use_colour {
                    theme::TEXT
                } else {
                    Color32::WHITE
                },
            );
        }
        probe.pop_panel();
    }
    probe.pop_panel();
}

/// Status fragments using unified State Language B:
/// Shield 1 (live, double-ring), Thorns 3 (live, double-ring), Expose 1 (spent, slashed).
fn paint_fragments(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    show_words: bool,
    use_colour: bool,
) {
    theme::panel(ui, area, theme::PANEL, theme::BORDER, 10.0);
    probe.push_panel(area);
    let title_h = 20.0;
    if show_words {
        theme::paint_text(
            ui,
            probe,
            pos2(area.left() + 10.0, area.top() + 11.0),
            Align2::LEFT_CENTER,
            "Status fragments (compact)",
            theme::font_bold(11.5),
            if use_colour {
                theme::MUTED
            } else {
                Color32::WHITE
            },
        );
    }
    let shield_frag = rules::fragment_graph(
        &s.f.build,
        s.f.node_id_for_key("shield"),
        &[
            s.f.node_id_for_key("heal"),
            s.f.node_id_for_key("expose"),
            s.f.node_id_for_key("shot"),
        ],
    );
    let thorn_frag = rules::fragment_graph(&s.f.build, s.f.node_id_for_key("thorn"), &[]);
    let expose_frag = rules::fragment_graph(
        &s.f.build,
        s.f.node_id_for_key("expose"),
        &[s.f.node_id_for_key("shot")],
    );
    let items: [(&arena_core::constellation::Graph, &str, Color32, bool); 3] = [
        (&shield_frag, "Shield 1", theme::key_ink("shield"), false),
        (&thorn_frag, "Thorns 3", theme::key_ink("thorn"), false),
        (&expose_frag, "Expose · spent", theme::MUTED, true),
    ];
    let gap = 5.0;
    let inner = Rect::from_min_max(
        pos2(area.left() + 6.0, area.top() + title_h + 2.0),
        pos2(area.right() - 6.0, area.bottom() - 4.0),
    );
    let col_w = (inner.width() - gap * 2.0) / 3.0;
    let cap_h = 18.0;
    for (i, (frag, caption, col, is_spent)) in items.iter().enumerate() {
        let box_r = Rect::from_min_size(
            pos2(inner.left() + i as f32 * (col_w + gap), inner.top()),
            vec2(col_w, inner.height()),
        );
        theme::panel(ui, box_r, theme::FIELD_BG, theme::BORDER, 8.0);
        probe.push_panel(box_r);
        let g_area = Rect::from_min_max(
            pos2(box_r.left() + 2.0, box_r.top() + 3.0),
            pos2(box_r.right() - 2.0, box_r.bottom() - cap_h),
        );
        let mut spec = GraphSpec::compact(frag);
        spec.status_root = true;
        spec.use_colour = use_colour;
        let spent_arr = [s.f.node_id_for_key("expose")];
        let fired_arr = [s.f.node_id_for_key("shot")];
        if *is_spent {
            spec.spent = &spent_arr;
            spec.fired_muted = &fired_arr;
        }
        let layout = graph::paint_graph(ui, probe, &mut s.assets, g_area, &spec);
        if show_words {
            let cap_y = (layout.visual_bounds.bottom() + 10.0).min(box_r.bottom() - 9.0);
            theme::paint_text(
                ui,
                probe,
                pos2(box_r.center().x, cap_y),
                Align2::CENTER_CENTER,
                *caption,
                theme::font_regular(if box_r.width() < 92.0 { 10.0 } else { 11.5 }),
                if use_colour { *col } else { Color32::WHITE },
            );
        }
        probe.pop_panel();
    }
    probe.pop_panel();
}
