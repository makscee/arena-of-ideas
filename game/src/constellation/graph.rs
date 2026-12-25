//! The one constellation graph painter used at every size: full, compact,
//! battle fragments, fusion board, shop cards, and scale wells.
use super::rules;
use super::theme::{self, AssetCache, Probe};
use arena_core::constellation::{Direction, Graph, NodeId};
use bevy_egui::egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct GraphSpec<'a> {
    pub graph: &'a Graph,
    /// Cause and effect nodes lit in the current beat (filled + halo, 100% opacity).
    pub active: &'a [NodeId],
    /// Still-armed status nodes that did not fire this beat (stay fully readable).
    pub armed: &'a [NodeId],
    /// Spent nodes/branches (strongly dimmed).
    pub spent: &'a [NodeId],
    pub dim_inactive: bool,
    pub status_root: bool,
    pub compact: bool,
    pub show_words: bool,
    pub use_colour: bool,
    pub edge_captions: bool,
    /// When true (Scale wells), scale the compact graph up or down to fill the well width.
    pub fill_well: bool,
    /// Upper cap on compact scale factor (1.0 on phone, up to ~1.38 on spacious desktop battle).
    pub max_compact_scale: f32,
    /// Optional extra grid coordinates (e.g. open Fusion slots) included in bounds calculation.
    pub extra_cells: Vec<(f32, f32)>,
    /// Foreign control rects (e.g. open Fusion pills) that edge captions must not overlap.
    pub avoid_rects: Vec<Rect>,
    /// Reserve room around every node for the interactive selection ring (`r + 4px`).
    pub room_for_ring: bool,
}

impl<'a> GraphSpec<'a> {
    pub fn full(graph: &'a Graph) -> Self {
        Self {
            graph,
            active: &[],
            armed: &[],
            spent: &[],
            dim_inactive: false,
            status_root: false,
            compact: false,
            show_words: true,
            use_colour: true,
            edge_captions: true,
            fill_well: false,
            max_compact_scale: 1.0,
            extra_cells: Vec::new(),
            avoid_rects: Vec::new(),
            room_for_ring: false,
        }
    }

    pub fn compact(graph: &'a Graph) -> Self {
        Self {
            graph,
            active: &[],
            armed: &[],
            spent: &[],
            dim_inactive: false,
            status_root: false,
            compact: true,
            show_words: false,
            use_colour: true,
            edge_captions: false,
            fill_well: false,
            max_compact_scale: 1.0,
            extra_cells: Vec::new(),
            avoid_rects: Vec::new(),
            room_for_ring: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GraphLayout {
    pub origin: Pos2,
    pub min_grid: Vec2,
    pub step: Vec2,
    pub radius: f32,
    /// Exact screen-space bounding box of rendered nodes (and node labels when full).
    pub visual_bounds: Rect,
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
    (max_x - min_x) * 78.0 + 96.0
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
    (max_y - min_y) * 78.0 + 82.0
}

/// Compute graph layout geometry without painting, so interactive overlays
/// (such as Fusion open pills) can be placed and passed in `spec.avoid_rects`.
pub fn layout_graph(area: Rect, spec: &GraphSpec<'_>) -> GraphLayout {
    let coords = compute_coords(spec.graph);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut min_node_y = f32::INFINITY;
    let mut max_node_y = f32::NEG_INFINITY;
    for v in coords.values() {
        min_x = min_x.min(v.x);
        max_x = max_x.max(v.x);
        min_y = min_y.min(v.y);
        max_y = max_y.max(v.y);
        min_node_y = min_node_y.min(v.y);
        max_node_y = max_node_y.max(v.y);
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
        min_node_y = 0.0;
        max_node_y = 0.0;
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
            let cap = spec.max_compact_scale.max(1.0);
            let raw = sx.min(sy).min(cap);
            // Never shrink below 1.0 (22px circle) for a 3-column graph when >= 96px wide.
            if cols <= 2.01 && area.width() >= 95.5 && area.height() >= nat_h - 1.0 {
                raw.max(1.0)
            } else {
                raw
            }
        };
        (vec2(32.0 * scale, 31.0 * scale), 11.0 * scale, 0.0)
    } else {
        let has_extra = !spec.extra_cells.is_empty();
        let spacious = area.width() >= 450.0 && area.height() >= 360.0;
        let pad_x = if area.width() < 340.0 {
            if has_extra { 52.0 } else { 78.0 }
        } else if spacious {
            if has_extra { 76.0 } else { 90.0 }
        } else if has_extra {
            80.0
        } else {
            98.0
        };
        let pad_y = if spec.show_words {
            if has_extra {
                if area.height() < 230.0 {
                    44.0
                } else if area.height() < 360.0 {
                    58.0
                } else {
                    60.0
                }
            } else if area.height() < 185.0 {
                58.0
            } else if area.height() < 220.0 {
                54.0
            } else if area.height() < 235.0 {
                66.0
            } else if spacious {
                78.0
            } else {
                86.0
            }
        } else {
            58.0
        };
        let avail_x = (area.width() - pad_x).max(0.0);
        let avail_y = (area.height() - pad_y).max(0.0);
        let min_sx = if area.width() < 340.0 { 70.0 } else { 78.0 };
        let min_sy = if area.height() < 185.0 {
            48.0
        } else if area.height() < 235.0 {
            54.0
        } else if has_extra && area.height() < 280.0 {
            60.0
        } else {
            76.0
        };
        let max_sx = if area.width() < 340.0 && has_extra && cols >= 2.0 {
            82.0
        } else if spacious {
            162.0
        } else {
            134.0
        };
        let max_sy = if spacious { 132.0 } else { 108.0 };
        let step_x = if cols > 0.01 {
            (avail_x / cols).clamp(min_sx, max_sx)
        } else if spacious {
            136.0
        } else {
            110.0
        };
        let mut step_y = if rows > 0.01 {
            (avail_y / rows).clamp(min_sy, max_sy)
        } else if spacious {
            112.0
        } else {
            88.0
        };
        let node_rows = (max_node_y - min_node_y).max(0.0);
        let has_top_extra = has_extra && min_y < min_node_y - 0.1;
        // Pick radius first from unconstrained step, then clamp step_y so the entire node+label
        // stack (plus any top Up-slot pill) is guaranteed to fit inside `area.height()`.
        let step_min_raw = step_x.min(step_y);
        let mut r = if step_y < 60.0 && has_top_extra && area.width() < 340.0 {
            14.5
        } else if step_y < 64.0 || step_x < 74.0 || (area.width() < 340.0 && has_extra) {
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
        if spec.show_words && node_rows > 0.01 {
            let fit_for = |rad: f32| -> f32 {
                let top_need = if has_top_extra {
                    44.0 + rad + 5.0
                } else {
                    rad + 4.0
                };
                let bot_need = rad
                    + if rad < 17.0 {
                        22.0
                    } else if rad >= 24.0 {
                        27.5
                    } else {
                        25.0
                    };
                ((area.height() - top_need - bot_need) / node_rows).max(46.0)
            };
            let fitted = step_y.min(fit_for(r));
            if fitted < 60.0 && has_top_extra && area.width() < 340.0 {
                r = r.min(14.5);
            } else if fitted < 64.0 {
                r = r.min(15.5);
            } else if fitted < 76.0 {
                r = r.min(18.0);
            }
            step_y = step_y.min(fit_for(r));
        }
        let y_shift = if spec.show_words {
            if r >= 24.0 { -11.0 } else { -9.0 }
        } else {
            0.0
        };
        (vec2(step_x, step_y), r, y_shift)
    };

    let span_w = cols * step.x;
    let span_h = rows * step.y;
    let mut origin = pos2(
        area.center().x - span_w * 0.5,
        area.center().y - span_h * 0.5 + y_bias,
    );
    // Keep both top Up-slot pills and bottom node labels cleanly inside `area`.
    if !spec.compact && spec.show_words {
        let has_top_extra = !spec.extra_cells.is_empty() && min_y < min_node_y - 0.1;
        let top_node_min_y = if has_top_extra {
            area.top() + 44.0 + radius + 5.0
        } else {
            area.top() + radius + 3.5
        };
        let top_node_y = origin.y + (min_node_y - min_y) * step.y;
        if top_node_y < top_node_min_y {
            origin.y += top_node_min_y - top_node_y;
        }
        let bottom_label_ext = radius
            + if radius < 17.0 {
                22.0
            } else if radius >= 24.0 {
                27.5
            } else {
                25.0
            };
        let bot_node_y = origin.y + (max_node_y - min_y) * step.y;
        let lowest_label_y = bot_node_y + bottom_label_ext;
        if lowest_label_y > area.bottom() - 2.5 {
            let shift = lowest_label_y - (area.bottom() - 2.5);
            let cur_top_node_y = origin.y + (min_node_y - min_y) * step.y;
            let max_shift = (cur_top_node_y - top_node_min_y).max(0.0);
            origin.y -= shift.min(max_shift);
        }
    }

    GraphLayout {
        origin,
        min_grid: vec2(min_x, min_y),
        step,
        radius,
        visual_bounds: Rect::NOTHING,
    }
}

/// Paint any constellation graph (full or compact) and return geometry for interaction/captions.
pub fn paint_graph(
    ui: &Ui,
    probe: &mut Probe,
    assets: &mut AssetCache,
    area: Rect,
    spec: &GraphSpec<'_>,
) -> GraphLayout {
    let layout = layout_graph(area, spec);
    paint_graph_with_layout(ui, probe, assets, area, spec, layout)
}

/// Paint a constellation graph using a precomputed `GraphLayout` (used by Fusion so edge
/// captions can avoid foreign open-slot pill rectangles computed from the same layout).
pub fn paint_graph_with_layout(
    ui: &Ui,
    probe: &mut Probe,
    assets: &mut AssetCache,
    area: Rect,
    spec: &GraphSpec<'_>,
    mut layout: GraphLayout,
) -> GraphLayout {
    let coords = compute_coords(spec.graph);
    let rows = {
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        for v in coords.values() {
            min_y = min_y.min(v.y);
            max_y = max_y.max(v.y);
        }
        if min_y.is_finite() {
            (max_y - min_y).max(0.0)
        } else {
            0.0
        }
    };
    let step = layout.step;
    let radius = layout.radius;

    let mut positions = BTreeMap::new();
    for (&id, &c) in &coords {
        positions.insert(id, layout.grid_to_screen(c.x, c.y));
    }

    let has_active = !spec.active.is_empty();
    let opacity_for = |id: NodeId| -> f32 {
        if spec.spent.contains(&id) {
            0.50
        } else if spec.active.contains(&id) {
            1.0
        } else if spec.armed.contains(&id) {
            0.96
        } else if spec.dim_inactive && has_active {
            // Waiting / not-yet-fired branches sit cleanly between armed and spent.
            0.74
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

    // Show both stacked lines ("on block" / "attacker", "on block" / "bearer") whenever column
    // and row spacing allow (including expanded 320px 5/5 Fusion); keep event word only
    // when space is too tight for a second line (target remains in the Read/inspect text below).
    let event_only_captions = step.x < 80.0 || step.y < 68.0;
    let label_font_size = if radius < 17.0 {
        11.0
    } else if radius < 19.5 {
        12.0
    } else if radius < 22.5 {
        13.0
    } else if radius < 24.5 {
        13.5
    } else {
        14.5
    };
    let cap_font_size = if step.y < 68.0 {
        9.0
    } else if event_only_captions {
        10.5
    } else if radius >= 24.5 {
        12.5
    } else if radius >= 22.5 {
        12.0
    } else {
        11.5
    };
    let clear_r = radius + if spec.room_for_ring { 5.0 } else { 1.5 };
    let label_offset = |is_trigger: bool| -> f32 {
        if is_trigger {
            if radius < 17.0 {
                13.0
            } else if radius >= 24.0 {
                16.5
            } else {
                15.0
            }
        } else if radius < 17.0 {
            12.0
        } else if radius >= 24.0 {
            15.5
        } else {
            14.0
        }
    };
    let label_clear = if radius <= 15.0 {
        16.0
    } else if radius < 17.0 {
        19.5
    } else if radius >= 24.0 {
        25.5
    } else {
        22.5
    };

    let mut placed_captions: Vec<Rect> = Vec::new();
    let rect_clear = |cand: Rect, prior: &[Rect]| -> bool {
        if cand.left() < area.left() + 0.5
            || cand.right() > area.right() - 0.5
            || cand.top() < area.top() + 0.5
            || cand.bottom() > area.bottom() - 0.5
        {
            return false;
        }
        for avoid in spec.avoid_rects.iter().chain(prior.iter()) {
            let ex = avoid.expand(1.5);
            if cand.left() < ex.right()
                && ex.left() < cand.right()
                && cand.top() < ex.bottom()
                && ex.top() < cand.bottom()
            {
                return false;
            }
        }
        for &p in positions.values() {
            let nx = p.x.clamp(cand.left(), cand.right());
            let ny = p.y.clamp(cand.top(), cand.bottom());
            if p.distance(pos2(nx, ny)) < clear_r {
                return false;
            }
        }
        true
    };

    // 1. Edges + fixed-size filled triangle arrowheads + filled-line captions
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
            let base = radius
                + if parent_is_trigger {
                    if radius <= 15.0 { 4.5 } else { 5.5 }
                } else if radius <= 15.0 {
                    2.5
                } else {
                    3.5
                };
            if dir == Direction::Down && spec.show_words {
                base + label_clear
            } else {
                base
            }
        };
        let gap_end = if spec.compact {
            radius + 1.5
        } else {
            let base = radius + if radius <= 15.0 { 2.5 } else { 3.5 };
            if dir == Direction::Up && spec.show_words {
                base + label_clear
            } else {
                base
            }
        };
        if dist <= gap_start + gap_end + 3.0 {
            continue;
        }
        let a = start + u * gap_start;
        let b = end - u * gap_end;

        let lit = spec.active.contains(&n.id);
        let edge_alpha = opacity_for(pid).max(opacity_for(n.id));
        let edge_col =
            theme::with_alpha(if lit { color_for(&n.key) } else { line_base }, edge_alpha);

        let head_len = if spec.compact {
            (4.5 * (radius / 11.0)).clamp(3.0, 6.2)
        } else if radius >= 24.0 {
            8.0
        } else {
            6.8
        };
        let head_w = if spec.compact {
            (2.8 * (radius / 11.0)).clamp(1.9, 3.8)
        } else if radius >= 24.0 {
            4.8
        } else {
            4.0
        };
        let shaft_end = b - u * (head_len * 0.85);
        let stroke_w = if spec.compact {
            (1.5 * (radius / 11.0)).clamp(1.0, 2.0)
        } else if lit {
            if radius >= 24.0 { 2.6 } else { 2.2 }
        } else if radius >= 24.0 {
            2.0
        } else {
            1.7
        };

        painter.line_segment([a, shaft_end], Stroke::new(stroke_w, edge_col));
        let tri = vec![
            b,
            b - u * head_len + perp * head_w,
            b - u * head_len - perp * head_w,
        ];
        painter.add(Shape::convex_polygon(tri, edge_col, Stroke::NONE));

        // Edge captions on Full-size graphs (Fusion, Ready, Shop, Battle, Scale)
        if !spec.compact && spec.show_words && spec.edge_captions {
            let (l1, l2_raw) = rules::edge_caption_lines(parent_key, dir);
            let l2 = if event_only_captions { "" } else { l2_raw };
            if !l1.is_empty() {
                let cap_col = theme::with_alpha(
                    if spec.use_colour {
                        theme::MUTED
                    } else {
                        Color32::WHITE
                    },
                    edge_alpha.max(0.78),
                );
                let mid = a.lerp(b, 0.5);
                let font = theme::font_regular(cap_font_size);
                match dir {
                    Direction::Right | Direction::Left => {
                        let half_dx = (end.x - start.x).abs() * 0.5;
                        // Fit caption cleanly between the two circles (including selection rings)
                        // so it never intrudes into circles, rings, or node hitboxes.
                        let max_gap_w = ((half_dx - clear_r - 1.5) * 2.0).max(16.0);
                        let mut h_font_sz = cap_font_size;
                        let mut h_font = theme::font_regular(h_font_sz);
                        let mut s1 = ui
                            .fonts_mut(|f| f.layout_no_wrap(l1.into(), h_font.clone(), cap_col))
                            .size();
                        let mut s2 = if l2.is_empty() {
                            Vec2::ZERO
                        } else {
                            ui.fonts_mut(|f| f.layout_no_wrap(l2.into(), h_font.clone(), cap_col))
                                .size()
                        };
                        while s1.x.max(s2.x) > max_gap_w && h_font_sz > 8.0 {
                            h_font_sz = (h_font_sz - 0.8).max(8.0);
                            h_font = theme::font_regular(h_font_sz);
                            s1 = ui
                                .fonts_mut(|f| f.layout_no_wrap(l1.into(), h_font.clone(), cap_col))
                                .size();
                            s2 = if l2.is_empty() {
                                Vec2::ZERO
                            } else {
                                ui.fonts_mut(|f| {
                                    f.layout_no_wrap(l2.into(), h_font.clone(), cap_col)
                                })
                                .size()
                            };
                        }
                        let clear_y = |w: f32, h: f32, base: f32| -> f32 {
                            let dx_to_node = (half_dx - w * 0.5 - 2.0).max(0.0);
                            if dx_to_node >= clear_r {
                                base
                            } else {
                                let chord_y = (clear_r * clear_r - dx_to_node * dx_to_node)
                                    .max(0.0)
                                    .sqrt();
                                let mut need = base.max(chord_y + h * 0.5 + 1.8);
                                if spec.room_for_ring && dx_to_node < radius {
                                    need = need.max(radius + h * 0.5 + 1.8);
                                }
                                need
                            }
                        };
                        let max_dy1 = if rows > 0.01 {
                            (step.y - radius - label_clear - s1.y * 0.5 - 2.0).max(9.5)
                        } else {
                            99.0
                        };
                        let dy1_base = if radius >= 24.0 {
                            11.5
                        } else if l2.is_empty() {
                            8.5
                        } else {
                            9.5
                        };
                        let dy1 = clear_y(s1.x, s1.y, dy1_base).min(max_dy1);
                        // On tight vertical steps (320px placed fusion), place single-line
                        // horizontal captions below the arrow so Up captions above have clear air.
                        let y1 = if l2.is_empty() && step.y < 68.0 {
                            let max_below = (radius + 2.5 - s1.y * 0.5).max(9.5);
                            mid.y + dy1.min(max_below)
                        } else {
                            mid.y - dy1
                        };
                        let r1 = theme::paint_text(
                            ui,
                            probe,
                            pos2(mid.x, y1),
                            Align2::CENTER_CENTER,
                            l1,
                            h_font.clone(),
                            cap_col,
                        );
                        placed_captions.push(r1);
                        if !l2.is_empty() {
                            // Keep the lower stacked caption strictly above the node label row.
                            let max_dy2 =
                                (radius + label_offset(false) - 8.5 - s2.y * 0.5).max(10.0);
                            let dy2 = clear_y(s2.x, s2.y, if radius >= 24.0 { 12.0 } else { 10.0 })
                                .min(max_dy2);
                            let r2 = theme::paint_text(
                                ui,
                                probe,
                                pos2(mid.x, mid.y + dy2),
                                Align2::CENTER_CENTER,
                                l2,
                                h_font,
                                cap_col,
                            );
                            placed_captions.push(r2);
                        }
                    }
                    Direction::Up | Direction::Down => {
                        // Place vertical edge caption beside the arrow in open space,
                        // avoiding sibling vertical captions, node rings, and open Fusion pills.
                        let gx = coords[&n.id].x;
                        let gy = (coords[&pid].y + coords[&n.id].y) * 0.5;
                        let right_node = coords
                            .values()
                            .any(|c| (c.x - (gx + 1.0)).abs() < 0.1 && (c.y - gy).abs() < 0.45);
                        let right_extra = spec.avoid_rects.is_empty()
                            && spec.extra_cells.iter().any(|&(ex, ey)| {
                                (ex - (gx + 0.7)).abs() < 0.65 && (ey - gy).abs() < 0.45
                            });
                        let left_node = coords
                            .values()
                            .any(|c| (c.x - (gx - 1.0)).abs() < 0.1 && (c.y - gy).abs() < 0.45);
                        let left_extra = spec.avoid_rects.is_empty()
                            && spec.extra_cells.iter().any(|&(ex, ey)| {
                                (ex - (gx - 1.0)).abs() < 0.35 && (ey - gy).abs() < 0.25
                            });
                        let has_right_sibling = coords.values().any(|c| c.x > gx + 0.5)
                            || spec.extra_cells.iter().any(|&(ex, _)| ex > gx + 0.4);
                        let s1 = ui
                            .fonts_mut(|f| f.layout_no_wrap(l1.into(), font.clone(), cap_col))
                            .size();
                        let s2 = if l2.is_empty() {
                            Vec2::ZERO
                        } else {
                            ui.fonts_mut(|f| f.layout_no_wrap(l2.into(), font.clone(), cap_col))
                                .size()
                        };
                        let est_w = s1.x.max(s2.x);
                        let right_room = area.right() - (mid.x + 10.0);
                        let left_room = (mid.x - 10.0) - area.left();
                        let right_free = !right_node && !right_extra && right_room >= est_w + 2.0;
                        let left_free = !left_node && !left_extra && left_room >= est_w + 2.0;
                        let side_pad: f32 = if step.y < 68.0 {
                            12.0
                        } else if dir == Direction::Down {
                            10.0
                        } else {
                            9.0
                        };
                        let has_right_down_sibling = dir == Direction::Down
                            && coords
                                .values()
                                .any(|c| c.x > gx + 0.5 && (c.y - coords[&n.id].y).abs() < 0.2);
                        let pref_right = if ((dir == Direction::Up && has_right_sibling)
                            || has_right_down_sibling)
                            && left_free
                        {
                            false
                        } else if right_free {
                            true
                        } else if left_free {
                            false
                        } else {
                            right_room >= left_room
                        };

                        // Guarantee vertical captions clear the upper node's label and lower node's ring.
                        let upper_is_trig = dir == Direction::Down && parent_is_trigger;
                        let min_top = if dir == Direction::Down {
                            start.y
                                + radius
                                + label_offset(upper_is_trig)
                                + label_font_size * 0.56
                                + 1.5
                        } else {
                            end.y + radius + label_offset(false) + label_font_size * 0.52 + 1.0
                        };
                        let max_bot = if dir == Direction::Down {
                            end.y - clear_r - 1.5
                        } else {
                            start.y - clear_r - 1.5
                        };
                        let avail_v = max_bot - min_top;

                        let pick_spot =
                            |total_h: f32, box_w: f32, pad: f32| -> Option<(bool, f32)> {
                                let pref_top = if dir == Direction::Up && area.width() < 340.0 {
                                    min_top
                                } else {
                                    mid.y - total_h * 0.5
                                }
                                .max(min_top)
                                .min((max_bot - total_h).max(min_top));
                                let alt_top = min_top;
                                let alt_bot = (max_bot - total_h).max(min_top);
                                let sides = [pref_right, !pref_right];
                                let ys = [pref_top, alt_top, alt_bot];
                                for &side in &sides {
                                    for &ty in &ys {
                                        let b = if side {
                                            Rect::from_min_size(
                                                pos2(mid.x + pad, ty),
                                                vec2(box_w, total_h),
                                            )
                                        } else {
                                            Rect::from_min_size(
                                                pos2(mid.x - pad - box_w, ty),
                                                vec2(box_w, total_h),
                                            )
                                        };
                                        if rect_clear(b, &placed_captions) {
                                            return Some((side, ty));
                                        }
                                    }
                                }
                                None
                            };

                        let mut v_font = font.clone();
                        let mut v_s1 = s1;
                        let mut v_s2 = s2;
                        let mut used_pad = side_pad;
                        let mut skip_caption = false;
                        let try_sizes = [
                            cap_font_size,
                            (cap_font_size - 1.2).max(8.5),
                            (cap_font_size - 2.4).max(8.2),
                            8.0,
                        ];
                        let try_pads = [side_pad, side_pad.min(6.0)];
                        let mut picked: Option<(bool, bool, f32)> = None;

                        // First try two stacked lines (event + target) when space permits.
                        if !l2.is_empty() {
                            'two: for &sz in &try_sizes {
                                let f = theme::font_regular(sz);
                                let m1 = ui
                                    .fonts_mut(|fm| {
                                        fm.layout_no_wrap(l1.into(), f.clone(), cap_col)
                                    })
                                    .size();
                                let m2 = ui
                                    .fonts_mut(|fm| {
                                        fm.layout_no_wrap(l2.into(), f.clone(), cap_col)
                                    })
                                    .size();
                                let th = m1.y + m2.y + 1.5;
                                if avail_v < th + 0.5 {
                                    continue;
                                }
                                let bw = m1.x.max(m2.x);
                                for &pad in &try_pads {
                                    if let Some((side, ty)) = pick_spot(th, bw, pad) {
                                        v_font = f;
                                        v_s1 = m1;
                                        v_s2 = m2;
                                        used_pad = pad;
                                        picked = Some((true, side, ty));
                                        break 'two;
                                    }
                                }
                            }
                        }

                        // Otherwise try single event line, stepping font size & side pad down to clear neighbors.
                        if picked.is_none() {
                            'one: for &sz in &try_sizes {
                                let f = theme::font_regular(sz);
                                let m1 = ui
                                    .fonts_mut(|fm| {
                                        fm.layout_no_wrap(l1.into(), f.clone(), cap_col)
                                    })
                                    .size();
                                for &pad in &try_pads {
                                    if let Some((side, ty)) = pick_spot(m1.y, m1.x, pad) {
                                        v_font = f;
                                        v_s1 = m1;
                                        used_pad = pad;
                                        picked = Some((false, side, ty));
                                        break 'one;
                                    }
                                }
                            }
                        }

                        let (show_l2, put_right, top) = if let Some(found) = picked {
                            found
                        } else if avail_v < 9.0 && radius <= 15.0 {
                            skip_caption = true;
                            (false, pref_right, min_top)
                        } else {
                            let pref_y = if dir == Direction::Up && area.width() < 340.0 {
                                min_top
                            } else {
                                mid.y - v_s1.y * 0.5
                            };
                            let fallback_top =
                                pref_y.max(min_top).min((max_bot - v_s1.y).max(min_top));
                            (false, pref_right, fallback_top)
                        };

                        let (align, anchor_x) = if put_right {
                            (Align2::LEFT_CENTER, mid.x + used_pad)
                        } else {
                            (Align2::RIGHT_CENTER, mid.x - used_pad)
                        };
                        if skip_caption {
                            // Vertical arrow is still drawn above; full reading stays in Read/Ready.
                        } else if show_l2 {
                            let r1 = theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, top + v_s1.y * 0.5),
                                align,
                                l1,
                                v_font.clone(),
                                cap_col,
                            );
                            let r2 = theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, top + v_s1.y + 1.5 + v_s2.y * 0.5),
                                align,
                                l2,
                                v_font,
                                cap_col,
                            );
                            placed_captions.push(r1);
                            placed_captions.push(r2);
                        } else {
                            let r1 = theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, top + v_s1.y * 0.5),
                                align,
                                l1,
                                v_font,
                                cap_col,
                            );
                            placed_captions.push(r1);
                        }
                    }
                }
            }
        }
    }

    // 2. Nodes (trigger diamond, ability circle, status-root fill, lit halo + fill, icons)
    let mut visual_bounds = Rect::NOTHING;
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
                radius + 5.5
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
            if radius >= 24.0 { 2.4 } else { 2.1 }
        } else if radius >= 24.0 {
            1.8
        } else {
            1.5
        };

        let outer_extent = if is_trigger {
            let d = radius
                + if spec.compact {
                    2.5 * (radius / 11.0)
                } else {
                    3.5
                };
            paint_diamond(ui, p, d, fill_col, Stroke::new(stroke_w, c));
            probe.record_circle(&n.key, p, radius);
            d
        } else {
            ui.painter()
                .circle(p, radius, fill_col, Stroke::new(stroke_w, c));
            probe.record_circle(&n.key, p, radius);
            radius
        };
        visual_bounds =
            visual_bounds.union(Rect::from_center_size(p, Vec2::splat(outer_extent * 2.0)));

        let glyph_tint = if filled {
            theme::with_alpha(theme::DARK_GLYPH, alpha)
        } else {
            c
        };
        let icon_size = if spec.compact {
            radius * 1.46
        } else {
            radius * 1.24
        };
        theme::paint_icon(ui, assets, p, icon_size, &n.key, spec.compact, glyph_tint);

        if !spec.compact && spec.show_words {
            let text = if n.amount > 0 {
                format!("{} {}", rules::display_name(&n.key), n.amount)
            } else {
                rules::display_name(&n.key).into()
            };
            let label_y = p.y + radius + label_offset(is_trigger);
            let lr = theme::paint_text(
                ui,
                probe,
                pos2(p.x, label_y),
                Align2::CENTER_CENTER,
                text,
                theme::font_bold(label_font_size),
                c,
            );
            visual_bounds = visual_bounds.union(lr);
        }
    }

    if !visual_bounds.is_positive() {
        visual_bounds = Rect::from_center_size(area.center(), vec2(24.0, 24.0));
    }

    layout.visual_bounds = visual_bounds;
    layout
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
