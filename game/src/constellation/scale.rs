//! Scale study screen: full build on top, compact wells (132 / 96 / 66 px),
//! status fragments at compact size with captions directly under their graphs,
//! and `words` + `colour` silhouette toggles.
use super::Session;
use super::graph::{self, GraphSpec};
use super::rules::{self, Draft};
use super::theme::{self, Probe};
use arena_core::constellation::{NodeId, SourceId};
use bevy_egui::egui::{Align2, Color32, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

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

    // Top control strip: 3 cols | 5 cols | Words | Colour (all >= 44px tall)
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
    let body_top = bounds.top() + ctrl_h + if tiny { 6.0 } else { 10.0 };
    let body_h = (bounds.bottom() - body_top).max(160.0);

    // Top panel: Full build large (always full-size for 3-column graphs, even at 320px).
    let full_h = if wide {
        (body_h * 0.59).clamp(260.0, 300.0)
    } else if tiny {
        (body_h * 0.48).clamp(212.0, 226.0)
    } else {
        (body_h * 0.44).clamp(210.0, 260.0)
    };
    let full_panel =
        Rect::from_min_size(pos2(bounds.left(), body_top), vec2(bounds.width(), full_h));
    theme::panel(ui, full_panel, theme::FIELD_BG, theme::BORDER, 10.0);
    probe.push_panel(full_panel);

    let full_inner = full_panel.shrink(if tiny { 4.0 } else { 8.0 });
    let mut full_spec = if !s.run.scale_wide
        || (full_inner.width() >= graph::full_min_width(&full_graph)
            && full_inner.height() >= 150.0)
    {
        GraphSpec::full(&full_graph)
    } else {
        let mut c = GraphSpec::compact(&full_graph);
        c.fill_well = true;
        c
    };
    full_spec.show_words = show_words;
    full_spec.use_colour = use_colour;
    full_spec.edge_captions = show_words && !s.run.scale_wide;
    graph::paint_graph(ui, probe, &mut s.assets, full_inner, &full_spec);
    probe.pop_panel();

    // Lower section: Compact wells (132, 96, 66 px) + Status fragments (Shield, Thorns, Expose)
    let lower_top = full_panel.bottom() + if tiny { 6.0 } else { 10.0 };
    let lower_r = Rect::from_min_max(pos2(bounds.left(), lower_top), bounds.max);

    if wide {
        let wells_w = (lower_r.width() * 0.54).max(370.0);
        let wells_r = Rect::from_min_size(lower_r.min, vec2(wells_w, lower_r.height()));
        let frags_r = Rect::from_min_max(pos2(wells_r.right() + 12.0, lower_r.top()), lower_r.max);
        paint_wells(ui, s, probe, wells_r, &full_graph, show_words, use_colour);
        paint_fragments(ui, s, probe, frags_r, show_words, use_colour);
    } else {
        let wells_h = if tiny {
            (lower_r.height() * 0.54).clamp(118.0, 130.0)
        } else {
            (lower_r.height() * 0.55).clamp(132.0, 174.0)
        };
        let wells_r = Rect::from_min_size(lower_r.min, vec2(lower_r.width(), wells_h));
        let frags_r = Rect::from_min_max(
            pos2(
                lower_r.left(),
                wells_r.bottom() + if tiny { 5.0 } else { 8.0 },
            ),
            lower_r.max,
        );
        paint_wells(ui, s, probe, wells_r, &full_graph, show_words, use_colour);
        paint_fragments(ui, s, probe, frags_r, show_words, use_colour);
    }
}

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
    let total_w: f32 = widths.iter().sum();
    let pad_x = 8.0;
    let avail = (area.width() - pad_x * 2.0).max(total_w);
    let scale_gap = ((avail - total_w) / 4.0).max(4.0);
    let mut x = area.left() + ((area.width() - (total_w + scale_gap * 2.0)) * 0.5).max(4.0);
    let header_h = if show_words {
        if area.height() < 130.0 { 19.0 } else { 24.0 }
    } else {
        8.0
    };
    let footer_h = if show_words {
        if area.height() < 130.0 { 17.0 } else { 22.0 }
    } else {
        8.0
    };
    let well_h = (area.height() - header_h - footer_h - 6.0).clamp(68.0, 134.0);
    let well_top = area.top() + header_h + 2.0;

    for w in widths {
        let well = Rect::from_min_size(pos2(x, well_top), vec2(w, well_h));
        if show_words {
            theme::paint_text(
                ui,
                probe,
                pos2(
                    well.center().x,
                    area.top() + if area.height() < 130.0 { 11.0 } else { 14.0 },
                ),
                Align2::CENTER_CENTER,
                format!("{} px", w as i32),
                theme::font_bold(if area.height() < 130.0 { 11.5 } else { 12.5 }),
                theme::TEXT,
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
        if show_words {
            let diam = (layout.radius * 2.0).round() as i32;
            theme::paint_text(
                ui,
                probe,
                pos2(well.center().x, well.bottom() + 11.0),
                Align2::CENTER_CENTER,
                format!("{diam}px"),
                theme::font_regular(12.0),
                theme::MUTED,
            );
        }
        x += w + scale_gap;
    }
    probe.pop_panel();
}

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
    let title_h = if show_words {
        if area.height() < 115.0 { 20.0 } else { 24.0 }
    } else {
        6.0
    };
    if show_words {
        theme::paint_text(
            ui,
            probe,
            pos2(
                area.left() + 10.0,
                area.top() + if area.height() < 115.0 { 11.0 } else { 14.0 },
            ),
            Align2::LEFT_CENTER,
            "Status fragments (compact)",
            theme::font_bold(if area.height() < 115.0 { 11.5 } else { 12.5 }),
            theme::MUTED,
        );
    }
    let shield_frag =
        rules::fragment_graph(&s.f.build, NodeId(1), &[NodeId(3), NodeId(4), NodeId(5)]);
    let thorn_frag = rules::fragment_graph(&s.f.build, NodeId(2), &[]);
    let expose_frag = rules::fragment_graph(&s.f.build, NodeId(4), &[]);
    let items = [
        (&shield_frag, "Shield 1", theme::SHIELD),
        (&thorn_frag, "Thorns 1", theme::THORNS),
        (&expose_frag, "Expose 1", theme::EXPOSE),
    ];
    let gap = 6.0;
    let inner = Rect::from_min_max(
        pos2(area.left() + 6.0, area.top() + title_h + 2.0),
        pos2(area.right() - 6.0, area.bottom() - 6.0),
    );
    let col_w = (inner.width() - gap * 2.0) / 3.0;
    for (i, (frag, caption, col)) in items.iter().enumerate() {
        let box_r = Rect::from_min_size(
            pos2(inner.left() + i as f32 * (col_w + gap), inner.top()),
            vec2(col_w, inner.height()),
        );
        theme::panel(ui, box_r, theme::FIELD_BG, theme::BORDER, 8.0);
        probe.push_panel(box_r);
        let cap_h = if show_words { 20.0 } else { 4.0 };
        let g_area = Rect::from_min_max(
            pos2(box_r.left() + 2.0, box_r.top() + 4.0),
            pos2(box_r.right() - 2.0, box_r.bottom() - cap_h),
        );
        let mut spec = GraphSpec::compact(frag);
        spec.status_root = true;
        spec.use_colour = use_colour;
        let layout = graph::paint_graph(ui, probe, &mut s.assets, g_area, &spec);
        if show_words {
            // Caption directly under its rendered graph!
            let cap_y = (layout.visual_bounds.bottom() + 11.0).min(box_r.bottom() - 10.0);
            theme::paint_text(
                ui,
                probe,
                pos2(box_r.center().x, cap_y),
                Align2::CENTER_CENTER,
                *caption,
                theme::font_regular(12.0),
                if use_colour { *col } else { Color32::WHITE },
            );
        }
        probe.pop_panel();
    }
    probe.pop_panel();
}
