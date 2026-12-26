//! Scale study screen:
//! - Top full-size graph (3 or 5 columns) invariant to Words and Colour switches.
//! - True 132, 96, and 66 px square compact wells with separate circle-size captions
//!   and a tap to inspect below the 15 px minimum circle.
//! - Compact "Smallest readable size" strip showing connected (Expose -> Missile)
//!   at exact 30, 22, 18, and 15 px circle diameters.
//! - Status fragments (Shield 1 live, Thorns 3 live, Expose 1 spent) using State Language B.
use super::Session;
use super::graph::{self, GraphSpec};
use super::rules::{self, Draft};
use super::theme::{self, Probe};
use arena_core::constellation::SourceId;
use bevy_egui::egui::{Align2, Color32, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

pub fn show_scale(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    let index = usize::from(s.run.scale_wide);
    let full_graph = if s.scale_houses {
        // Placement-only comparison with both separated pairs, no simulated fight.
        let code = [
            "wound R0shield U1curse D1heal R1shot U4bomb",
            "wound L0shot U1curse R0shield R3bomb R4heal",
        ][index];
        let keys = ["wound", "shield", "curse", "heal", "shot", "bomb"];
        Draft::parse_code(code).unwrap().to_graph(
            SourceId(1),
            |k| {
                arena_core::constellation::NodeId(
                    keys.iter().position(|&key| key == k).unwrap() as u32
                )
            },
            |k| match k {
                "shield" | "shot" => 3,
                "curse" => 2,
                "bomb" => 4,
                _ => 1,
            },
        )
    } else {
        Draft::parse_code(&rules::study().scale[index])
            .unwrap()
            .to_graph(
                SourceId(1),
                |k| s.f.node_id_for_key(k),
                |k| s.f.amount_for_key(k, true, false),
            )
    };
    let show_words = s.run.scale_words;
    let use_colour = s.run.scale_colour;
    let wide = bounds.width() >= theme::scale_wide();

    if s.scale_inspect {
        let mut spec = GraphSpec::full(&full_graph);
        spec.use_colour = use_colour;
        let card = crate::card::Card {
            title: if s.run.scale_wide {
                "5 columns"
            } else {
                "3 columns"
            },
            ink: theme::mono_ink(),
            stats: None,
            subtitle: "",
            graph: Some(spec),
            statuses: &[],
            current: None,
            ended: None,
            wide,
        };
        if let crate::card::Action::Close =
            card.paint(ui, probe, &mut s.assets, &mut s.inspection, bounds)
        {
            s.scale_inspect = false;
        }
        return;
    }

    // Top control strip: 3 cols | 5 cols | Words | Colour (active tabs underlined)
    let ctrl_h = theme::section_height();
    let gap = theme::slot_pad();
    let cw = (bounds.width() - gap * 3.0) / theme::scale_inset();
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
        if bounds.width() < theme::scale_narrow() {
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
        if bounds.width() < theme::scale_narrow() {
            "5 col"
        } else {
            "5 columns"
        },
        s.run.scale_wide,
    ) {
        s.run.scale_wide = true;
    }
    let words_label = if cw < theme::toggle_narrow() {
        if show_words { "Words" } else { "No txt" }
    } else if show_words {
        "Words: on"
    } else {
        "Words: off"
    };
    if theme::toggle_button(ui, probe, ctrl_r(2), "words", words_label, show_words) {
        s.run.scale_words = !s.run.scale_words;
    }
    let colour_label = if cw < theme::toggle_narrow() {
        if use_colour { "Colour" } else { "Mono" }
    } else if use_colour {
        "Colour: on"
    } else {
        "Colour: off"
    };
    if theme::toggle_button(ui, probe, ctrl_r(3), "colour", colour_label, use_colour) {
        s.run.scale_colour = !s.run.scale_colour;
    }

    let tiny = !wide && bounds.height() < theme::scale_short();
    let body_top = bounds.top()
        + ctrl_h
        + if tiny {
            theme::slot_pad()
        } else {
            theme::section_gap()
        };
    let body_h = (bounds.bottom() - body_top).max(theme::scale_min_height());

    // Top panel: Full build large (ALWAYS full-size for both 3 and 5 columns at every viewport!).
    let full_h = if wide {
        (body_h * 0.51).clamp(theme::scale_wide_min(), theme::scale_wide_max())
    } else if tiny {
        (body_h * 0.46).clamp(theme::scale_short_min(), theme::scale_short_max())
    } else {
        (body_h * 0.48).clamp(theme::scale_phone_min(), theme::scale_phone_max())
    };
    let full_panel =
        Rect::from_min_size(pos2(bounds.left(), body_top), vec2(bounds.width(), full_h));
    theme::panel(
        ui,
        full_panel,
        theme::field_bg(),
        theme::rule_line(),
        theme::card_pad(),
    );
    probe.push_panel(full_panel);

    let pad = if tiny {
        theme::scale_inset()
    } else {
        theme::section_gap()
    };
    let full_inner = Rect::from_min_max(
        pos2(full_panel.left() + pad, full_panel.top() + pad),
        pos2(full_panel.right() - pad, full_panel.bottom() - pad),
    );
    let mut full_spec = GraphSpec::full(&full_graph);
    full_spec.show_words = show_words;
    full_spec.use_colour = use_colour;
    let layout = graph::paint_graph(ui, probe, &mut s.assets, full_inner, &full_spec);
    if theme::hit(
        ui,
        probe,
        "inspect-scale",
        full_panel,
        bevy_egui::egui::Sense::click(),
    )
    .clicked()
    {
        let pos = ui.input(|i| i.pointer.interact_pos());
        s.inspection = crate::card::Inspection {
            key: pos.and_then(|at| {
                full_graph
                    .nodes
                    .iter()
                    .min_by(|a, b| {
                        layout.centers[&a.id]
                            .distance(at)
                            .total_cmp(&layout.centers[&b.id].distance(at))
                    })
                    .map(|n| n.key.clone())
            }),
            rules: false,
        };
        s.scale_inspect = true;
    }
    probe.pop_panel();

    let lower_top = full_panel.bottom()
        + if tiny {
            theme::scale_gap()
        } else {
            theme::section_gap()
        };
    let lower_r = Rect::from_min_max(pos2(bounds.left(), lower_top), bounds.max);

    if wide {
        // Desktop: 3 panels side by side — Square wells | Smallest readable size | Status fragments.
        let g = theme::section_gap();
        let wells_w = theme::scale_wells_width();
        let strip_w = theme::scale_strip_width();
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
        let tab_h = theme::touch_size();
        let tab_gap = theme::slot_pad();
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
            pos2(
                lower_r.left(),
                t0.bottom()
                    + if tiny {
                        theme::scale_gap()
                    } else {
                        theme::slot_pad()
                    },
            ),
            lower_r.max,
        );
        if !s.scale_sizes_tab {
            paint_wells(ui, s, probe, content_r, &full_graph, show_words, use_colour);
        } else {
            let strip_h = (content_r.height() * 0.48)
                .clamp(theme::scale_strip_min(), theme::scale_strip_max());
            let strip_r = Rect::from_min_size(content_r.min, vec2(content_r.width(), strip_h));
            let frags_r = Rect::from_min_max(
                pos2(
                    content_r.left(),
                    strip_r.bottom()
                        + if tiny {
                            theme::scale_gap()
                        } else {
                            theme::slot_pad()
                        },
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
    theme::panel(
        ui,
        area,
        theme::panel_fill(),
        theme::rule_line(),
        theme::card_pad(),
    );
    probe.push_panel(area);
    let mut widths: Vec<f32> = rules::study().widths.iter().map(|&w| w as f32).collect();
    widths.sort_by(|a, b| b.total_cmp(a)); // 132, 96, 66
    let total_w: f32 = widths.iter().sum(); // 294px
    let side_pad = if area.width() < theme::scale_narrow_wells() {
        3.0
    } else {
        theme::section_gap()
    };
    let avail = (area.width() - side_pad * 2.0).max(total_w);
    let scale_gap = ((avail - total_w) / 2.0).clamp(3.0, theme::scale_well_heading());
    let mut x = area.left() + ((area.width() - (total_w + scale_gap * 2.0)) * 0.5).max(2.0);

    // Fixed header and baseline regardless of `show_words` so toggling Words never moves graphs.
    let header_y = area.top() + theme::scale_well_heading();
    let well_top = area.top() + theme::scale_well_top();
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
                theme::font_bold(theme::scale_label_size()),
                if use_colour {
                    theme::text()
                } else {
                    theme::mono_ink()
                },
            );
        }
        ui.painter().rect(
            well,
            theme::slot_pad(),
            theme::field_bg(),
            Stroke::new(theme::thin(), theme::rule_line()),
            StrokeKind::Inside,
        );
        if theme::hit(
            ui,
            probe,
            &format!("inspect-well-{w}"),
            well,
            bevy_egui::egui::Sense::click(),
        )
        .clicked()
        {
            s.inspection = Default::default();
            s.scale_inspect = true;
        }
        let mut spec = GraphSpec::compact(graph);
        spec.show_words = false;
        spec.use_colour = use_colour;
        spec.fill_well = true;
        let inside = well.shrink(theme::well_inset());
        let layout = graph::layout_graph(inside, &spec);
        let diam = (layout.radius * 2.0).round() as i32;
        if layout.radius * 2. < graph::min_circle_px() {
            too_small_widths.push(w as i32);
            theme::dashed(ui, inside, theme::slot_line());
            probe.push_panel(well);
            theme::paint_text(
                ui,
                probe,
                well.center(),
                Align2::CENTER_CENTER,
                "Inspect",
                theme::font_bold(theme::note_size()),
                theme::mono_ink(),
            );
            probe.pop_panel();
            x += w + scale_gap;
            continue;
        }
        graph::paint_graph_with_layout(ui, probe, &mut s.assets, inside, &spec, layout);
        if show_words {
            let cap = if w < theme::scale_short_well() {
                format!("○ {diam}px")
            } else {
                format!("circle {diam}px")
            };
            theme::paint_text(
                ui,
                probe,
                pos2(well.center().x, well.bottom() + theme::note_size()),
                Align2::CENTER_CENTER,
                cap,
                theme::font_regular(theme::note_size()),
                if use_colour {
                    theme::quiet()
                } else {
                    theme::mono_ink()
                },
            );
        }
        x += w + scale_gap;
    }

    if show_words && !too_small_widths.is_empty() {
        let note = if too_small_widths.len() == 1 {
            format!("{} px well · tap to inspect", too_small_widths[0])
        } else {
            let list: Vec<String> = too_small_widths.iter().map(|w| format!("{w}")).collect();
            format!("{} px wells · tap to inspect", list.join(" / "))
        };
        theme::paint_text(
            ui,
            probe,
            pos2(area.center().x, area.bottom() - theme::section_gap()),
            Align2::CENTER_CENTER,
            note,
            theme::font_regular(theme::note_size()),
            if use_colour {
                theme::quiet()
            } else {
                theme::mono_ink()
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
    theme::panel(
        ui,
        area,
        theme::panel_fill(),
        theme::rule_line(),
        theme::card_pad(),
    );
    probe.push_panel(area);
    let title_h = if area.height() < theme::scale_title_min() {
        0.
    } else {
        theme::scale_caption_height()
    };
    let cap_h = theme::scale_footer();
    if show_words && title_h > 0. {
        theme::paint_text(
            ui,
            probe,
            pos2(
                area.left() + theme::card_pad(),
                area.top() + theme::card_pad(),
            ),
            Align2::LEFT_CENTER,
            "Smallest readable size",
            theme::font_bold(theme::scale_label_size()),
            if use_colour {
                theme::quiet()
            } else {
                theme::mono_ink()
            },
        );
    }

    let pair_graph = rules::fragment_graph(
        &s.f.build,
        s.f.node_id_for_key("expose"),
        &[s.f.node_id_for_key("shot")],
    );
    let inner = Rect::from_min_max(
        pos2(area.left() + theme::slot_pad(), area.top() + title_h + 2.0),
        pos2(
            area.right() - theme::slot_pad(),
            area.bottom() - theme::scale_inset(),
        ),
    );
    let gap = theme::scale_gap();
    let col_w = (inner.width() - gap * 3.0) / theme::scale_inset();
    for (i, &diam) in theme::strip_diameters().iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(inner.left() + i as f32 * (col_w + gap), inner.top()),
            vec2(col_w, inner.height()),
        );
        theme::panel(
            ui,
            cell,
            theme::field_bg(),
            theme::rule_line(),
            theme::corner(),
        );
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
            (layout.radius * 2.0 * 10.).round() / 10.,
            layout.painted_edges,
        ));

        if show_words {
            theme::paint_text(
                ui,
                probe,
                pos2(cell.center().x, cell.bottom() - 9.0),
                Align2::CENTER_CENTER,
                format!("{}px", diam as i32),
                theme::font_regular(theme::note_size()),
                if use_colour {
                    theme::text()
                } else {
                    theme::mono_ink()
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
    theme::panel(
        ui,
        area,
        theme::panel_fill(),
        theme::rule_line(),
        theme::card_pad(),
    );
    probe.push_panel(area);
    let title_h = if area.height() < theme::scale_title_min() {
        0.
    } else {
        theme::scale_title_height()
    };
    if show_words && title_h > 0. {
        theme::paint_text(
            ui,
            probe,
            pos2(
                area.left() + theme::card_pad(),
                area.top() + theme::note_size(),
            ),
            Align2::LEFT_CENTER,
            "Status fragments (compact)",
            theme::font_bold(theme::scale_label_size()),
            if use_colour {
                theme::quiet()
            } else {
                theme::mono_ink()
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
        (&expose_frag, "Expose · spent", theme::quiet(), true),
    ];
    let gap = theme::scale_gap();
    let inner = Rect::from_min_max(
        pos2(area.left() + theme::slot_pad(), area.top() + title_h + 2.0),
        pos2(
            area.right() - theme::slot_pad(),
            area.bottom() - theme::scale_inset(),
        ),
    );
    let col_w = (inner.width() - gap * 2.0) / 3.0;
    let cap_h = theme::scale_caption_height();
    for (i, (frag, caption, col, is_spent)) in items.iter().enumerate() {
        let box_r = Rect::from_min_size(
            pos2(inner.left() + i as f32 * (col_w + gap), inner.top()),
            vec2(col_w, inner.height()),
        );
        theme::panel(
            ui,
            box_r,
            theme::field_bg(),
            theme::rule_line(),
            theme::section_gap(),
        );
        probe.push_panel(box_r);
        let g_area = Rect::from_min_max(
            pos2(box_r.left() + 2.0, box_r.top() + 3.0),
            pos2(box_r.right() - 2.0, box_r.bottom() - cap_h),
        );
        let mut spec = GraphSpec::compact(frag);
        if graph::layout_graph(g_area, &spec).radius * 2. < graph::min_circle_px() {
            spec.fixed_radius = Some(graph::min_circle_px() * 0.5);
        }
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
            let cap_y =
                (layout.visual_bounds.bottom() + theme::card_pad()).min(box_r.bottom() - 9.0);
            theme::paint_text(
                ui,
                probe,
                pos2(box_r.center().x, cap_y),
                Align2::CENTER_CENTER,
                *caption,
                theme::font_regular(if box_r.width() < theme::scale_short_caption() {
                    theme::card_pad()
                } else {
                    theme::scale_label_size()
                }),
                if use_colour { *col } else { theme::mono_ink() },
            );
        }
        probe.pop_panel();
    }
    probe.pop_panel();
}
