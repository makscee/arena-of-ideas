//! The one constellation graph painter used at every size: full, compact,
//! battle fragments, fusion board, and scale wells.
use super::rules;
use super::theme::{self, AssetCache, Probe};
use arena_core::constellation::{Direction, Graph, NodeId};
use bevy_egui::egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct GraphSpec<'a> {
    pub graph: &'a Graph,
    pub active: &'a [NodeId],
    pub dim_inactive: bool,
    pub status_root: bool,
    pub compact: bool,
    pub show_words: bool,
    pub use_colour: bool,
    pub edge_captions: bool,
    /// When true (Scale wells), scale the compact graph up or down to fill the well width.
    pub fill_well: bool,
    /// Optional extra grid coordinates (e.g. open Fusion slots) included in bounds calculation.
    pub extra_cells: Vec<(f32, f32)>,
}

impl<'a> GraphSpec<'a> {
    pub fn full(graph: &'a Graph) -> Self {
        Self {
            graph,
            active: &[],
            dim_inactive: false,
            status_root: false,
            compact: false,
            show_words: true,
            use_colour: true,
            edge_captions: true,
            fill_well: false,
            extra_cells: Vec::new(),
        }
    }

    pub fn compact(graph: &'a Graph) -> Self {
        Self {
            graph,
            active: &[],
            dim_inactive: false,
            status_root: false,
            compact: true,
            show_words: false,
            use_colour: true,
            edge_captions: false,
            fill_well: false,
            extra_cells: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct GraphLayout {
    pub origin: Pos2,
    pub min_grid: Vec2,
    pub step: Vec2,
    pub radius: f32,
}

impl GraphLayout {
    pub fn grid_to_screen(&self, gx: f32, gy: f32) -> Pos2 {
        self.origin
            + vec2(
                (gx - self.min_grid.x) * self.step.x,
                (gy - self.min_grid.y) * self.step.y,
            )
    }
}

pub fn compute_coords(graph: &Graph) -> BTreeMap<NodeId, Vec2> {
    let mut coords = BTreeMap::new();
    for n in &graph.nodes {
        let at = if let Some((parent, dir)) = n.parent {
            let (dx, dy) = rules::dir_delta(dir);
            coords.get(&parent).copied().unwrap_or(Vec2::ZERO) + vec2(dx as f32, dy as f32)
        } else {
            Vec2::ZERO
        };
        coords.insert(n.id, at);
    }
    coords
}

/// Natural pixel size of a compact graph at true 32×31 step / 22px circles.
pub fn compact_natural_size(graph: &Graph) -> Vec2 {
    let coords = compute_coords(graph);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for v in coords.values() {
        min_x = min_x.min(v.x);
        max_x = max_x.max(v.x);
        min_y = min_y.min(v.y);
        max_y = max_y.max(v.y);
    }
    if !min_x.is_finite() {
        return vec2(28.0, 28.0);
    }
    let cols = max_x - min_x;
    let rows = max_y - min_y;
    vec2(cols * 32.0 + 30.0, rows * 31.0 + 29.0)
}

/// Minimum width required to render `graph` at full size (step_x >= 78).
pub fn full_min_width(graph: &Graph) -> f32 {
    let coords = compute_coords(graph);
    let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
    for v in coords.values() {
        min_x = min_x.min(v.x);
        max_x = max_x.max(v.x);
    }
    if !min_x.is_finite() {
        return 100.0;
    }
    (max_x - min_x) * 78.0 + 104.0
}

/// Minimum height required to render `graph` at full size (step_y >= 78).
pub fn full_min_height(graph: &Graph) -> f32 {
    let coords = compute_coords(graph);
    let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
    for v in coords.values() {
        min_y = min_y.min(v.y);
        max_y = max_y.max(v.y);
    }
    if !min_y.is_finite() {
        return 84.0;
    }
    (max_y - min_y) * 78.0 + 86.0
}

/// Paint any constellation graph (full or compact) and return node positions for interaction.
pub fn paint_graph(
    ui: &Ui,
    probe: &mut Probe,
    assets: &mut AssetCache,
    area: Rect,
    spec: &GraphSpec<'_>,
) -> GraphLayout {
    let coords = compute_coords(spec.graph);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for v in coords.values() {
        min_x = min_x.min(v.x);
        max_x = max_x.max(v.x);
        min_y = min_y.min(v.y);
        max_y = max_y.max(v.y);
    }
    for &(ex, ey) in &spec.extra_cells {
        min_x = min_x.min(ex);
        max_x = max_x.max(ex);
        min_y = min_y.min(ey);
        max_y = max_y.max(ey);
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        max_x = 0.0;
        min_y = 0.0;
        max_y = 0.0;
    }
    let cols = (max_x - min_x).max(0.0);
    let rows = (max_y - min_y).max(0.0);

    let (step, radius, y_bias) = if spec.compact {
        let nat_w = cols * 32.0 + 30.0;
        let nat_h = rows * 31.0 + 29.0;
        let sx = area.width() / nat_w;
        let sy = area.height() / nat_h;
        let scale = if spec.fill_well {
            sx.min(sy)
        } else {
            // Never shrink below 1.0 (step 32x31, radius 11) for a 3-column graph when area >= 96px wide.
            let raw = sx.min(sy).min(1.0);
            if cols <= 2.01 && area.width() >= 95.5 && area.height() >= nat_h - 1.0 {
                1.0
            } else {
                raw
            }
        };
        (vec2(32.0 * scale, 31.0 * scale), 11.0 * scale, 0.0)
    } else {
        let pad_x = if spec.extra_cells.is_empty() {
            96.0
        } else if area.width() < 340.0 {
            64.0
        } else {
            84.0
        };
        let pad_y = if spec.show_words {
            if !spec.extra_cells.is_empty() && area.height() < 260.0 {
                56.0
            } else {
                86.0
            }
        } else {
            62.0
        };
        let avail_x = (area.width() - pad_x).max(0.0);
        let avail_y = (area.height() - pad_y).max(0.0);
        let min_sx = if !spec.extra_cells.is_empty() && area.width() < 340.0 {
            66.0
        } else {
            78.0
        };
        let min_sy = if !spec.extra_cells.is_empty() && area.height() < 260.0 {
            58.0
        } else {
            78.0
        };
        let step_x = if cols > 0.01 {
            (avail_x / cols).clamp(min_sx, 128.0)
        } else {
            110.0
        };
        let step_y = if rows > 0.01 {
            (avail_y / rows).clamp(min_sy, 100.0)
        } else {
            88.0
        };
        let r = if step_y < 68.0 || step_x < 74.0 {
            17.5
        } else if step_x < 92.0 || step_y < 82.0 {
            20.0
        } else {
            21.0
        };
        let y_shift = if spec.show_words { -8.0 } else { 0.0 };
        (vec2(step_x, step_y), r, y_shift)
    };

    let span_w = cols * step.x;
    let span_h = rows * step.y;
    let origin = pos2(
        area.center().x - span_w * 0.5,
        area.center().y - span_h * 0.5 + y_bias,
    );
    let min_grid = vec2(min_x, min_y);

    let mut positions = BTreeMap::new();
    for (&id, &c) in &coords {
        positions.insert(
            id,
            origin + vec2((c.x - min_grid.x) * step.x, (c.y - min_grid.y) * step.y),
        );
    }

    let has_active = !spec.active.is_empty();
    let opacity_for = |id: NodeId| -> f32 {
        if spec.dim_inactive && has_active && !spec.active.contains(&id) {
            0.64
        } else {
            1.0
        }
    };
    let color_for = |key: &str| -> Color32 {
        if spec.use_colour {
            theme::key_color(key)
        } else {
            Color32::WHITE
        }
    };
    let line_base = if spec.use_colour {
        theme::LINE
    } else {
        Color32::WHITE
    };

    let painter = ui.painter();

    // 1. Edges + fixed-size filled triangle arrowheads + full-size captions
    for n in &spec.graph.nodes {
        let Some((pid, dir)) = n.parent else {
            continue;
        };
        let Some(&start) = positions.get(&pid) else {
            continue;
        };
        let Some(&end) = positions.get(&n.id) else {
            continue;
        };
        let parent_node = spec.graph.nodes.iter().find(|p| p.id == pid);
        let parent_key = parent_node.map_or("", |p| p.key.as_str());
        let parent_is_trigger =
            parent_node.is_some_and(|p| p.parent.is_none() && !spec.status_root);

        let delta = end - start;
        let dist = delta.length();
        if dist < 1.0 {
            continue;
        }
        let u = delta / dist;
        let perp = vec2(-u.y, u.x);

        let gap_start = if spec.compact {
            radius + if parent_is_trigger { 2.5 } else { 1.5 }
        } else {
            let base = radius + if parent_is_trigger { 6.0 } else { 4.0 };
            if dir == Direction::Down && spec.show_words {
                base + 21.0
            } else {
                base
            }
        };
        let gap_end = if spec.compact {
            radius + 1.5
        } else {
            let base = radius + 4.0;
            if dir == Direction::Up && spec.show_words {
                base + 18.0
            } else {
                base
            }
        };
        if dist <= gap_start + gap_end + 4.0 {
            continue;
        }
        let a = start + u * gap_start;
        let b = end - u * gap_end;

        let lit = spec.active.contains(&n.id);
        let edge_alpha = opacity_for(pid).max(opacity_for(n.id));
        let edge_col =
            theme::with_alpha(if lit { color_for(&n.key) } else { line_base }, edge_alpha);

        let head_len = if spec.compact {
            (4.5 * (radius / 11.0)).clamp(3.0, 6.0)
        } else {
            7.0
        };
        let head_w = if spec.compact {
            (2.8 * (radius / 11.0)).clamp(1.9, 3.8)
        } else {
            4.2
        };
        let shaft_end = b - u * (head_len * 0.85);
        let stroke_w = if spec.compact {
            (1.5 * (radius / 11.0)).clamp(1.0, 2.0)
        } else if lit {
            2.3
        } else {
            1.8
        };

        painter.line_segment([a, shaft_end], Stroke::new(stroke_w, edge_col));
        let tri = vec![
            b,
            b - u * head_len + perp * head_w,
            b - u * head_len - perp * head_w,
        ];
        painter.add(Shape::convex_polygon(tri, edge_col, Stroke::NONE));

        // Edge captions on Full-size graphs only (when words enabled and edge_captions enabled)
        if !spec.compact && spec.show_words && spec.edge_captions {
            let cap = rules::edge_caption(parent_key, dir);
            if !cap.is_empty() {
                let cap_col = theme::with_alpha(
                    if spec.use_colour {
                        theme::MUTED
                    } else {
                        Color32::WHITE
                    },
                    edge_alpha.max(0.75),
                );
                let mid = a.lerp(b, 0.5);
                let font = theme::font_regular(12.0);
                match dir {
                    Direction::Right | Direction::Left => {
                        if let Some((first, second)) = cap.split_once(" · ") {
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(mid.x, mid.y - 10.0),
                                Align2::CENTER_CENTER,
                                first,
                                font.clone(),
                                cap_col,
                            );
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(mid.x, mid.y + 11.0),
                                Align2::CENTER_CENTER,
                                format!("· {second}"),
                                font,
                                cap_col,
                            );
                        } else {
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(mid.x, mid.y - 11.0),
                                Align2::CENTER_CENTER,
                                cap,
                                font,
                                cap_col,
                            );
                        }
                    }
                    Direction::Up | Direction::Down => {
                        // Place vertical edge caption beside the arrow in open space.
                        let gx = coords[&n.id].x;
                        let gy = (coords[&pid].y + coords[&n.id].y) * 0.5;
                        let right_free = !coords
                            .values()
                            .any(|c| (c.x - (gx + 1.0)).abs() < 0.1 && (c.y - gy).abs() < 0.7)
                            && mid.x + 88.0 <= area.right();
                        let side_pad = if dir == Direction::Down { 14.0 } else { 8.0 };
                        let (align, anchor_x) = if right_free {
                            (Align2::LEFT_CENTER, mid.x + side_pad)
                        } else {
                            (Align2::RIGHT_CENTER, mid.x - side_pad)
                        };
                        let y_nudge = 0.0;
                        if let Some((first, second)) = cap.split_once(" · ") {
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, mid.y - 6.0 + y_nudge),
                                align,
                                first,
                                font.clone(),
                                cap_col,
                            );
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, mid.y + 7.5 + y_nudge),
                                align,
                                format!("· {second}"),
                                font,
                                cap_col,
                            );
                        } else {
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, mid.y + y_nudge),
                                align,
                                cap,
                                font,
                                cap_col,
                            );
                        }
                    }
                }
            }
        }
    }

    // 2. Nodes (trigger diamond, ability circle, status-root fill, lit halo + fill, icons)
    for (i, n) in spec.graph.nodes.iter().enumerate() {
        let p = positions[&n.id];
        let base_col = color_for(&n.key);
        let alpha = opacity_for(n.id);
        let c = theme::with_alpha(base_col, alpha);
        let lit = spec.active.contains(&n.id);
        let is_trigger = i == 0 && !spec.status_root;
        let is_status_root = i == 0 && spec.status_root;
        let filled = lit || is_status_root;

        if lit {
            let halo_r = if spec.compact {
                radius + 3.5 * (radius / 11.0)
            } else {
                radius + 6.0
            };
            let halo_col = theme::with_alpha(base_col, 0.25);
            if is_trigger {
                paint_diamond(ui, p, halo_r + 2.0, halo_col, Stroke::NONE);
            } else {
                ui.painter().circle_filled(p, halo_r, halo_col);
            }
        }

        let fill_col = if filled {
            c
        } else {
            theme::with_alpha(Color32::from_rgb(15, 24, 38), alpha.max(0.85))
        };
        let stroke_w = if spec.compact {
            (if filled { 1.8 } else { 1.35 } * (radius / 11.0)).clamp(1.0, 2.2)
        } else if filled {
            2.1
        } else {
            1.5
        };

        if is_trigger {
            let d = radius
                + if spec.compact {
                    2.5 * (radius / 11.0)
                } else {
                    4.0
                };
            paint_diamond(ui, p, d, fill_col, Stroke::new(stroke_w, c));
        } else {
            ui.painter()
                .circle(p, radius, fill_col, Stroke::new(stroke_w, c));
        }

        let glyph_tint = if filled {
            theme::with_alpha(theme::DARK_GLYPH, alpha)
        } else {
            c
        };
        let icon_size = if spec.compact {
            radius * 1.46 // ~16px inside 22px circle
        } else {
            radius * 1.24 // ~26px inside 42px circle
        };
        theme::paint_icon(ui, assets, p, icon_size, &n.key, spec.compact, glyph_tint);

        if !spec.compact && spec.show_words {
            let text = if n.amount > 0 {
                format!("{} {}", rules::display_name(&n.key), n.amount)
            } else {
                rules::display_name(&n.key).into()
            };
            let label_y = p.y + radius + if is_trigger { 14.0 } else { 12.0 };
            theme::paint_text(
                ui,
                probe,
                pos2(p.x, label_y),
                Align2::CENTER_CENTER,
                text,
                theme::font_bold(13.0),
                c,
            );
        }
    }

    GraphLayout {
        origin,
        min_grid,
        step,
        radius,
    }
}

pub fn paint_diamond(ui: &Ui, center: Pos2, half: f32, fill: Color32, stroke: Stroke) {
    let pts = vec![
        pos2(center.x, center.y - half),
        pos2(center.x + half, center.y),
        pos2(center.x, center.y + half),
        pos2(center.x - half, center.y),
    ];
    ui.painter().add(Shape::convex_polygon(pts, fill, stroke));
}
