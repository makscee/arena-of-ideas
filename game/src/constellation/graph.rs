//! The one constellation graph painter used at every size: full, compact,
//! battle fragments, fusion board, shop cards, and scale wells.
//!
//! State language (one rule everywhere, legible with Colour off):
//! - Waiting (part of build): plain outline circle.
//! - Live on a unit (armed status root): outline + second thin outer ring, never filled.
//! - Firing in visible wave: solid fill + halo (the ONLY filled state).
//! - Spent status root: dimmed & desaturated + diagonal slash; fired path muted.
use super::rules;
use super::theme::tokens as t;
use super::theme::{self, AssetCache, GraphMetric, Probe};
use arena_core::constellation::{Direction, Graph, NodeId};
use bevy_egui::egui::{Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::BTreeMap;

/// Build a status's remaining fragment graph (keeping exact node positions & directions).
pub fn status_fragment_graph(
    full: &Graph,
    st: &arena_core::constellation::Status,
    spent: bool,
) -> Graph {
    let mut graph = rules::fragment_graph(full, st.root, if spent { &[] } else { &st.remaining });
    graph.owner = st.bearer;
    graph.nodes[0].amount = if spent { 0 } else { st.charges };
    graph
}

/// Temporary four-actor display only. Do not invent a direct trigger
/// edge when the firing node's actual parent is hidden.
pub fn retain_firing(graph: &mut Graph, active: &[NodeId]) {
    let root = graph.nodes[0].id;
    graph
        .nodes
        .retain(|n| n.id == root || active.contains(&n.id));
    for n in &mut graph.nodes {
        n.parent = n
            .parent
            .filter(|(id, _)| *id == root || active.contains(id));
    }
}

pub mod grid;
pub mod tree;
#[derive(Clone, Debug)]
pub struct GraphSpec<'a> {
    pub graph: &'a Graph,
    /// Already fired nodes and the neutral colour for waiting nodes in an exchange.
    pub history: Option<(&'a [NodeId], Color32)>,
    /// Nodes firing in the visible wave (solid fill + halo). Nothing else is ever filled.
    pub active: &'a [NodeId],
    /// Firing nodes whose incoming arrow did not cause it, such as a Shield that blocks.
    pub quiet_edges: &'a [NodeId],
    /// Live armed status roots on units (double-ring outline, never filled).
    pub armed: &'a [NodeId],
    /// Spent status roots (dimmed/desaturated + diagonal slash).
    pub spent: &'a [NodeId],
    /// Fired descendants of a spent status (plain outline, muted, labelled "· fired").
    pub fired_muted: &'a [NodeId],
    pub dim_inactive: bool,
    pub status_root: bool,
    pub compact: bool,
    pub show_words: bool,
    pub use_colour: bool,
    /// When true (Scale wells), scale the compact graph up or down to fill the well.
    pub fill_well: bool,
    /// Optional exact circle radius (used by Scale's 30/22/18/15px strip and resting tiny battle graphs).
    pub fixed_radius: Option<f32>,
    /// True ONLY for resting battle under-unit tiny graphs (where circles may be below `min_circle_px()`).
    pub allow_tiny: bool,
    /// Global opacity multiplier (used for dimming uninvolved battle units & death fade).
    pub global_alpha: f32,
    /// Upper cap on compact scale factor (1.0 on phone, up to ~1.32 on spacious desktop battle).
    pub max_compact_scale: f32,
    /// Optional extra grid coordinates (e.g. open Fusion slots) included in bounds calculation.
    pub extra_cells: Vec<(f32, f32)>,
}

impl<'a> GraphSpec<'a> {
    /// A firing application replaces its armed ring with a fill in every view.
    pub(super) fn node_style(
        &self,
        i: usize,
        color: Color32,
        idle: Color32,
        alpha: f32,
        global_alpha: f32,
    ) -> NodeStyle {
        let id = self.graph.nodes[i].id;
        let filled = self.active.contains(&id);
        let spent = self.spent.contains(&id);
        let muted = self.fired_muted.contains(&id);
        let live = !filled
            && !spent
            && !muted
            && (self.armed.contains(&id) || (i == 0 && self.status_root));
        let color = match self.history {
            Some((fired, grey)) if !filled && !fired.contains(&id) => grey,
            _ => color,
        };
        let color = if spent {
            theme::desaturate(color, t::spent_desaturation())
        } else if muted {
            theme::desaturate(color, t::spent_graph_desaturation())
        } else {
            color
        };
        NodeStyle {
            compact: self.compact,
            filled,
            live,
            spent,
            use_colour: self.use_colour,
            color,
            idle,
            alpha,
            global_alpha,
        }
    }

    pub fn full(graph: &'a Graph) -> Self {
        Self {
            graph,
            history: None,
            active: &[],
            quiet_edges: &[],
            armed: &[],
            spent: &[],
            fired_muted: &[],
            dim_inactive: false,
            status_root: false,
            compact: false,
            show_words: true,
            use_colour: true,
            fill_well: false,
            fixed_radius: None,
            allow_tiny: false,
            global_alpha: 1.0,
            max_compact_scale: 1.0,
            extra_cells: Vec::new(),
        }
    }

    pub fn compact(graph: &'a Graph) -> Self {
        Self {
            graph,
            history: None,
            active: &[],
            quiet_edges: &[],
            armed: &[],
            spent: &[],
            fired_muted: &[],
            dim_inactive: false,
            status_root: false,
            compact: true,
            show_words: false,
            use_colour: true,
            fill_well: false,
            fixed_radius: None,
            allow_tiny: false,
            global_alpha: 1.0,
            max_compact_scale: 1.0,
            extra_cells: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct GraphLayout {
    /// Actual logical pixels for overlays, trails and hit testing, keyed by replay node.
    pub centers: BTreeMap<NodeId, Pos2>,
    pub origin: Pos2,
    pub min_grid: Vec2,
    pub step: Vec2,
    pub radius: f32,
    /// Exact screen-space bounding box of rendered nodes (and node labels when full + words on).
    pub visual_bounds: Rect,
    /// Exact screen-space bounding box of node circles/diamonds only (invariant to Words toggle).
    pub node_bounds: Rect,
    /// Number of connections painted (always `nodes.len().saturating_sub(1)`).
    pub painted_edges: usize,
    pub arrowheads: Vec<Rect>,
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

fn is_trigger_key(key: &str) -> bool {
    rules::study()
        .entries
        .get(key)
        .is_some_and(|e| e.is_trigger)
}

/// Smallest circle a graph may show in full. Below it, use a summary that opens.
pub use super::theme::tokens::min_full_circle_px as min_circle_px;

/// Natural pixel size of a tiny battle graph at exact `fixed_r`.
pub fn tiny_natural_size(graph: &Graph, fixed_r: f32) -> Vec2 {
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
        return vec2(
            fixed_r * 2.0 + t::tiny_graph_pad(),
            fixed_r * 2.0 + t::tiny_graph_pad(),
        );
    }
    let gap = (fixed_r * t::tiny_gap_ratio()).max(t::tiny_min_gap().min(fixed_r * 1.5));
    let step = fixed_r * 2.0 + gap;
    let pad = fixed_r * 2.0 + t::tiny_graph_pad();
    vec2((max_x - min_x) * step + pad, (max_y - min_y) * step + pad)
}

/// Compute node centers before painting, for overlays and motion targets.
/// Geometry is strictly invariant to `spec.show_words` and `spec.use_colour`.
pub fn layout_graph(area: Rect, spec: &GraphSpec<'_>) -> GraphLayout {
    let coords = compute_coords(spec.graph);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut min_node_x = f32::INFINITY;
    let mut max_node_x = f32::NEG_INFINITY;
    let mut min_node_y = f32::INFINITY;
    let mut max_node_y = f32::NEG_INFINITY;
    for v in coords.values() {
        min_x = min_x.min(v.x);
        max_x = max_x.max(v.x);
        min_y = min_y.min(v.y);
        max_y = max_y.max(v.y);
        min_node_x = min_node_x.min(v.x);
        max_node_x = max_node_x.max(v.x);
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
        min_node_x = 0.0;
        max_node_x = 0.0;
        min_node_y = 0.0;
        max_node_y = 0.0;
    }
    let cols = (max_x - min_x).max(0.0);
    let rows = (max_y - min_y).max(0.0);
    let node_cols = (max_node_x - min_node_x).max(0.0);
    let node_rows = (max_node_y - min_node_y).max(0.0);

    let has_h_edge = spec
        .graph
        .nodes
        .iter()
        .any(|n| matches!(n.parent, Some((_, Direction::Left | Direction::Right))));
    let has_v_edge = spec
        .graph
        .nodes
        .iter()
        .any(|n| matches!(n.parent, Some((_, Direction::Up | Direction::Down))));

    let (step, radius, y_bias) = if spec.compact {
        if let Some(fixed_r) = spec.fixed_radius {
            if spec.allow_tiny {
                // Resting battle tiny graph: tight step with sharp visible arrow gap.
                let gap = (fixed_r * t::tiny_gap_ratio()).max(t::tiny_min_gap().min(fixed_r * 1.5));
                let step_d = fixed_r * 2.0 + gap;
                (vec2(step_d, step_d), fixed_r, 0.0)
            } else {
                // Exact circle diameter mode (Scale smallest-readable-size strip): guarantee >= 9px arrow.
                let step_d = (fixed_r * 2.0 + t::fixed_gap()).max(t::fixed_min_step());
                (vec2(step_d, step_d), fixed_r, 0.0)
            }
        } else {
            let Vec2 { x: nat_w, y: nat_h } = t::compact_size(cols, rows);
            let sx = area.width() / nat_w;
            let sy = area.height() / nat_h;
            let scale = if spec.fill_well {
                sx.min(sy)
            } else {
                let cap = spec.max_compact_scale.max(1.0);
                let raw = sx.min(sy).min(cap);
                // Never shrink below 1.0 (22px circle) for a 3-column graph when >= 96px wide.
                if cols <= 2.01
                    && area.width() >= t::three_col_width()
                    && area.height() >= nat_h - 1.0
                {
                    raw.max(1.0)
                } else {
                    raw
                }
            };
            let st = t::compact_pitch() * scale;
            let mut r = t::compact_radius() * scale;
            // Shrink circles relative to step when needed so a visible directional mark >= 5px ALWAYS fits.
            let min_mark_gap = t::compact_mark_gap();
            if has_h_edge && st.x - r * 2.0 < min_mark_gap {
                r = r.min(((st.x - min_mark_gap) * 0.5).max(t::min_compact_radius()));
            }
            if has_v_edge && st.y - r * 2.0 < min_mark_gap {
                r = r.min(((st.y - min_mark_gap) * 0.5).max(t::min_compact_radius()));
            }
            // Hold the smallest approved circle whenever this space can carry it.
            let min_r = min_circle_px() * 0.5;
            let min_step = min_circle_px() + min_mark_gap;
            if r < min_r
                && cols * min_step + min_circle_px() + t::compact_pad() <= area.width()
                && rows * min_step + min_circle_px() + t::compact_pad() <= area.height()
            {
                (vec2(min_step, min_step), min_r, 0.0)
            } else {
                (st, r, 0.0)
            }
        }
    } else {
        let has_extra = !spec.extra_cells.is_empty();
        let has_top_extra = has_extra && min_y < min_node_y - 0.1;
        let has_bot_extra = has_extra && max_y > max_node_y + 0.1;
        let (step_x, mut step_y, mut r) =
            t::full_grid(area.size(), cols, rows, node_cols, has_extra, has_top_extra);
        if node_rows > 0.01 {
            let fit_for = |rad: f32| -> f32 {
                let (top, bottom) = t::node_padding(rad, has_top_extra, has_bot_extra);
                ((area.height() - top - bottom) / node_rows).max(t::min_row_pitch())
            };
            let fitted = step_y.min(fit_for(r));
            r = t::fitted_radius(fitted, r, has_top_extra, area.width());
            step_y = step_y.min(fit_for(r));
        }
        // Guarantee horizontal/vertical arrow space >= 6px even on tight full graphs.
        if has_h_edge && step_x - r * 2.0 < t::full_mark_gap() {
            r = r.min(((step_x - t::full_mark_gap()) * 0.5).max(t::min_full_radius()));
        }
        let y_shift = t::label_bias(r);
        (vec2(step_x, step_y), r, y_shift)
    };

    let span_w = cols * step.x;
    let span_h = rows * step.y;
    let mut origin = pos2(
        area.center().x - span_w * 0.5,
        area.center().y - span_h * 0.5 + y_bias,
    );

    if !spec.compact {
        // Keep top Up-slot pills, bottom labels, AND leftmost/rightmost node labels inside `area`.
        let has_top_extra = !spec.extra_cells.is_empty() && min_y < min_node_y - 0.1;
        let has_bot_extra = !spec.extra_cells.is_empty() && max_y > max_node_y + 0.1;
        let (pad, bottom_label_ext) = t::node_padding(radius, has_top_extra, has_bot_extra);
        let top_node_min_y = area.top() + pad;
        let top_node_y = origin.y + (min_node_y - min_y) * step.y;
        if top_node_y < top_node_min_y {
            origin.y += top_node_min_y - top_node_y;
        }
        let bot_node_y = origin.y + (max_node_y - min_y) * step.y;
        let lowest_label_y = bot_node_y + bottom_label_ext;
        if lowest_label_y > area.bottom() - t::graph_bottom_gap() {
            let shift = lowest_label_y - (area.bottom() - t::graph_bottom_gap());
            let cur_top_node_y = origin.y + (min_node_y - min_y) * step.y;
            let max_shift = (cur_top_node_y - top_node_min_y).max(0.0);
            origin.y -= shift.min(max_shift);
        }

        // Horizontal clamping for leftmost/rightmost node circles + labels.
        let lbl_sz = t::label_font_for(radius, step.x);
        let char_w = lbl_sz * t::label_em();
        let mut left_over = 0.0f32;
        let mut right_over = 0.0f32;
        for n in &spec.graph.nodes {
            let c = coords[&n.id];
            let px = origin.x + (c.x - min_x) * step.x;
            let chars = rules::display_name(&n.key).len() + if n.amount > 0 { 2 } else { 0 };
            let half = (chars as f32 * char_w * 0.5).max(radius + t::node_pad());
            left_over = left_over.max((area.left() + t::graph_side_gap()) - (px - half));
            right_over = right_over.max((px + half) - (area.right() - t::graph_side_gap()));
        }
        if left_over > 0.0 && right_over == 0.0 {
            origin.x += left_over;
        } else if right_over > 0.0 && left_over == 0.0 {
            origin.x -= right_over;
        } else if left_over > 0.0 && right_over > 0.0 {
            origin.x += (left_over - right_over) * 0.5;
        }
    }

    let mut layout = GraphLayout {
        centers: BTreeMap::new(),
        origin,
        min_grid: vec2(min_x, min_y),
        step,
        radius,
        visual_bounds: Rect::NOTHING,
        node_bounds: Rect::NOTHING,
        painted_edges: 0,
        arrowheads: vec![],
    };
    if !spec.compact && spec.history.is_none() {
        let grid = grid::Grid::display(area, spec.graph);
        layout.origin = grid.at(0, 0);
        layout.min_grid = Vec2::ZERO;
        layout.step = grid.pitch;
        layout.radius = grid.radius;
        layout.centers = coords
            .iter()
            .map(|(&id, c)| (id, grid.at(c.x as i32, c.y as i32)))
            .collect();
        return layout;
    }
    layout.centers = coords
        .iter()
        .map(|(&id, c)| (id, layout.grid_to_screen(c.x, c.y)))
        .collect();
    layout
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

pub fn paint_graph_with_layout(
    ui: &Ui,
    probe: &mut Probe,
    assets: &mut AssetCache,
    area: Rect,
    spec: &GraphSpec<'_>,
    mut layout: GraphLayout,
) -> GraphLayout {
    if !spec.compact && spec.history.is_none() {
        let mut grid = grid::Grid::display(area, spec.graph);
        grid.radius = layout.radius;
        let view = tree::View {
            positions: spec
                .graph
                .nodes
                .iter()
                .map(|n| (n.key.clone(), layout.centers[&n.id]))
                .collect(),
            ..Default::default()
        };
        let scene = tree::paint(ui, probe, assets, spec, &grid, &view);
        layout.node_bounds = scene.nodes;
        layout.visual_bounds = scene.bounds;
        layout.painted_edges = scene.shafts.len();
        return layout;
    }
    let radius = layout.radius;
    let positions = &layout.centers;

    let has_active = !spec.active.is_empty();
    let g_alpha = spec.global_alpha.clamp(0.0, 1.0);
    let opacity_for = |id: NodeId| -> f32 {
        let base = if spec.spent.contains(&id) {
            t::spent_node_alpha()
        } else if spec.fired_muted.contains(&id) {
            t::fired_muted_alpha()
        } else if spec.active.contains(&id) {
            1.0
        } else if spec.armed.contains(&id) {
            t::armed_node_alpha()
        } else if spec.dim_inactive && has_active {
            t::dim_inactive_node_alpha()
        } else {
            1.0
        };
        base * g_alpha
    };
    let color_for = |key: &str| -> Color32 {
        if spec.use_colour {
            theme::key_color(key)
        } else {
            t::mono_ink()
        }
    };
    let line_base = if let Some((_, grey)) = spec.history {
        grey
    } else if spec.use_colour {
        theme::line()
    } else {
        t::mono_ink()
    };

    let painter = ui.painter();
    let mut painted_edges = 0usize;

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
        let parent_is_trigger = parent_node.is_some_and(|p| is_trigger_key(&p.key));

        let delta = end - start;
        let dist = delta.length();
        let u = if dist >= 0.5 {
            delta / dist
        } else {
            let (dx, dy) = rules::dir_delta(dir);
            vec2(dx as f32, dy as f32)
        };
        let perp = vec2(-u.y, u.x);

        let mut gap_start = radius + t::edge_gap(spec.compact, parent_is_trigger, radius);
        let mut gap_end = radius + t::edge_gap(spec.compact, false, radius);
        // Never drop a connection: ensure at least 5.2px of visible arrow shaft + head fits.
        let min_mark = t::min_arrow_mark();
        if dist < gap_start + gap_end + min_mark {
            let max_sum = (dist - min_mark).max(0.0);
            let sum = (gap_start + gap_end).max(0.001);
            let k = max_sum / sum;
            gap_start *= k;
            gap_end *= k;
        }
        let a = start + u * gap_start;
        let b = end - u * gap_end;
        let avail_len = (b - a).length();

        let lit = spec.active.contains(&n.id) && !spec.quiet_edges.contains(&n.id);
        let from_spent = spec.spent.contains(&pid) || spec.fired_muted.contains(&n.id);
        let edge_alpha = if from_spent {
            t::spent_edge_alpha() * g_alpha
        } else {
            opacity_for(pid).max(opacity_for(n.id))
        };
        let raw_col = if lit {
            color_for(&n.key)
        } else if from_spent {
            theme::desaturate(line_base, t::spent_edge_desaturation())
        } else {
            line_base
        };
        let edge_col = theme::with_alpha(raw_col, edge_alpha);

        let (head_len, head_w, stroke_w) = t::edge_style(spec.compact, lit, radius, avail_len);
        let shaft_end = b - u * (head_len * t::head_overlap());
        if (shaft_end - a).dot(u) > t::shaft_threshold() {
            painter.line_segment([a, shaft_end], Stroke::new(stroke_w, edge_col));
        }
        let tri = vec![
            b,
            b - u * head_len + perp * head_w,
            b - u * head_len - perp * head_w,
        ];
        if !spec.compact {
            layout.arrowheads.push(Rect::from_points(&tri));
        }
        painter.add(Shape::convex_polygon(tri, edge_col, Stroke::NONE));
        painted_edges += 1;
    }
    // 4. Nodes (unified state language: waiting = outline, live = double ring, firing = fill + halo,
    //    spent = dimmed/desaturated + diagonal slash).
    let mut visual_bounds = Rect::NOTHING;
    let mut node_bounds = Rect::NOTHING;
    let mut filled_nodes: Vec<u32> = Vec::new();
    let mut active_nodes: Vec<u32> = Vec::new();

    for (i, n) in spec.graph.nodes.iter().enumerate() {
        let p = positions[&n.id];
        let style = spec.node_style(
            i,
            color_for(&n.key),
            t::node_fill_idle(),
            opacity_for(n.id),
            g_alpha,
        );
        if style.filled {
            active_nodes.push(n.id.0);
        }
        let (outer_extent, painted_fill) = paint_node(ui, probe, assets, &n.key, p, radius, style);
        if painted_fill {
            filled_nodes.push(n.id.0);
        }
        let nr = Rect::from_center_size(p, Vec2::splat(outer_extent * 2.0));
        node_bounds = node_bounds.union(nr);
        visual_bounds = visual_bounds.union(nr);
    }
    if !visual_bounds.is_positive() {
        visual_bounds =
            Rect::from_center_size(area.center(), Vec2::splat(t::min_full_radius() * 2.));
    }
    if !node_bounds.is_positive() {
        node_bounds = visual_bounds;
    }

    let metrics = if spec.allow_tiny {
        &mut probe.resting_graphs
    } else {
        &mut probe.graphs
    };
    metrics.push(GraphMetric {
        nodes: spec.graph.nodes.len(),
        painted_edges,
        filled_nodes,
        active_nodes,
        circle_d: (radius * 2.0 * 10.0).round() / 10.0,
        bounds: [
            (node_bounds.min.x * 10.0).round() / 10.0,
            (node_bounds.min.y * 10.0).round() / 10.0,
            (node_bounds.max.x * 10.0).round() / 10.0,
            (node_bounds.max.y * 10.0).round() / 10.0,
        ],
    });

    layout.visual_bounds = visual_bounds;
    layout.node_bounds = node_bounds;
    layout.painted_edges = painted_edges;
    layout
}

#[derive(Clone, Copy)]
pub struct NodeStyle {
    pub compact: bool,
    pub filled: bool,
    pub live: bool,
    pub spent: bool,
    pub use_colour: bool,
    pub color: Color32,
    pub idle: Color32,
    pub alpha: f32,
    pub global_alpha: f32,
}

pub fn paint_node(
    ui: &Ui,
    probe: &mut Probe,
    assets: &mut AssetCache,
    key: &str,
    p: Pos2,
    radius: f32,
    style: NodeStyle,
) -> (f32, bool) {
    let NodeStyle {
        compact,
        filled,
        live: is_live_root,
        spent: is_spent,
        use_colour,
        color: base_col,
        idle,
        alpha,
        global_alpha: g_alpha,
    } = style;
    let c = theme::with_alpha(base_col, alpha);
    let is_trigger = is_trigger_key(key);
    if filled {
        let halo_r = if compact {
            radius + (t::compact_halo() * (radius / t::compact_radius())).max(t::min_halo())
        } else {
            radius * t::active_halo_scale()
        };
        let halo_col = theme::with_alpha(base_col, t::node_halo_alpha() * g_alpha);
        if is_trigger {
            paint_diamond(ui, p, halo_r + t::trigger_halo(), halo_col, Stroke::NONE);
        } else {
            ui.painter().circle_filled(p, halo_r, halo_col);
        }
    }

    let (fill_col, painted_fill) = if filled {
        (c, true)
    } else {
        (
            theme::with_alpha(idle, alpha.max(t::idle_fill_alpha() * g_alpha)),
            false,
        )
    };
    let stroke_w = t::node_stroke(compact, filled, radius);
    let outer_extent = if is_trigger {
        let d = radius
            + if compact {
                t::compact_trigger_extra() * (radius / t::compact_radius())
            } else {
                t::trigger_extra()
            };
        paint_diamond(ui, p, d, fill_col, Stroke::new(stroke_w, c));
        probe.record_circle(key, p, radius);
        d
    } else {
        ui.painter()
            .circle(p, radius, fill_col, Stroke::new(stroke_w, c));
        // Live armed status root: outline plus a second thin outer ring (never filled).
        if is_live_root {
            let ring_gap = if compact {
                (t::compact_arm_gap() * (radius / t::compact_radius()))
                    .clamp(t::arm_gap_range().0, t::arm_gap_range().1)
            } else {
                t::arm_gap()
            };
            let ring_w = if compact {
                t::compact_arm_width()
            } else {
                t::arm_width()
            };
            ui.painter()
                .circle_stroke(p, radius + ring_gap, Stroke::new(ring_w, c));
        }
        probe.record_circle(key, p, radius);
        radius
    };
    let glyph_tint = if filled {
        theme::with_alpha(theme::dark_glyph(), alpha)
    } else {
        c
    };
    let icon_size = if compact {
        radius * t::compact_glyph_scale()
    } else {
        radius * t::glyph_scale()
    };
    theme::paint_icon(ui, assets, p, icon_size, key, compact, glyph_tint);

    // Spent status root: diagonal slash through the root (readable with Colour off).
    if is_spent {
        #[cfg(test)]
        probe.slashes.push(p);
        let s = radius * t::slash_extent();
        let slash_w = if compact {
            t::compact_slash_width()
        } else {
            t::slash_width()
        };
        let slash_col = theme::with_alpha(
            if use_colour {
                theme::text()
            } else {
                t::mono_ink()
            },
            t::slash_alpha() * g_alpha,
        );
        ui.painter().line_segment(
            [p + vec2(-s, -s), p + vec2(s, s)],
            Stroke::new(slash_w, slash_col),
        );
    }

    (outer_extent, painted_fill)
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
