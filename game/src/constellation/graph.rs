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
use bevy_egui::egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct GraphSpec<'a> {
    pub graph: &'a Graph,
    /// Top grid row and the clearance to leave for names under the other rows.
    pub name_space: Option<(f32, f32)>,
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
    pub edge_captions: bool,
    /// When true (Scale wells), scale the compact graph up or down to fill the well.
    pub fill_well: bool,
    /// Optional exact circle radius (used by Scale's 30/22/18/15px strip and resting tiny battle graphs).
    pub fixed_radius: Option<f32>,
    /// True ONLY for resting battle under-unit tiny graphs (where circles may be below `MIN_CIRCLE_PX`).
    pub allow_tiny: bool,
    /// Global opacity multiplier (used for dimming uninvolved battle units & death fade).
    pub global_alpha: f32,
    /// Upper cap on compact scale factor (1.0 on phone, up to ~1.32 on spacious desktop battle).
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
            name_space: None,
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
            edge_captions: true,
            fill_well: false,
            fixed_radius: None,
            allow_tiny: false,
            global_alpha: 1.0,
            max_compact_scale: 1.0,
            extra_cells: Vec::new(),
            avoid_rects: Vec::new(),
            room_for_ring: false,
        }
    }

    pub fn compact(graph: &'a Graph) -> Self {
        Self {
            graph,
            name_space: None,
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
            edge_captions: false,
            fill_well: false,
            fixed_radius: None,
            allow_tiny: false,
            global_alpha: 1.0,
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
    /// Exact screen-space bounding box of rendered nodes (and node labels when full + words on).
    pub visual_bounds: Rect,
    /// Exact screen-space bounding box of node circles/diamonds only (invariant to Words toggle).
    pub node_bounds: Rect,
    /// Number of connections painted (always `nodes.len().saturating_sub(1)`).
    pub painted_edges: usize,
    /// True when `edge_captions && show_words` could not fit cleanly at `>= 10.5px`.
    pub captions_omitted: bool,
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
        return Vec2::splat(t::EMPTY_GRAPH);
    }
    let cols = max_x - min_x;
    let rows = max_y - min_y;
    t::compact_size(cols, rows)
}

fn is_trigger_key(key: &str) -> bool {
    rules::study()
        .entries
        .get(key)
        .is_some_and(|e| e.is_trigger)
}

/// Smallest circle a graph may show in full. Below it, use a summary that opens.
pub const MIN_CIRCLE_PX: f32 = t::MIN_FULL_CIRCLE_PX;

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
            fixed_r * 2.0 + t::TINY_GRAPH_PAD,
            fixed_r * 2.0 + t::TINY_GRAPH_PAD,
        );
    }
    let gap = (fixed_r * t::TINY_GAP_RATIO).max(t::TINY_MIN_GAP);
    let step = fixed_r * 2.0 + gap;
    let pad = fixed_r * 2.0 + t::TINY_GRAPH_PAD;
    vec2((max_x - min_x) * step + pad, (max_y - min_y) * step + pad)
}

/// Compute graph layout geometry without painting, so interactive overlays
/// (such as Fusion open pills) can be placed and passed in `spec.avoid_rects`.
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
                let gap = (fixed_r * t::TINY_GAP_RATIO).max(t::TINY_MIN_GAP);
                let step_d = fixed_r * 2.0 + gap;
                (vec2(step_d, step_d), fixed_r, 0.0)
            } else {
                // Exact circle diameter mode (Scale smallest-readable-size strip): guarantee >= 9px arrow.
                let step_d = (fixed_r * 2.0 + t::FIXED_GAP).max(t::FIXED_MIN_STEP);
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
                    && area.width() >= t::THREE_COL_WIDTH
                    && area.height() >= nat_h - 1.0
                {
                    raw.max(1.0)
                } else {
                    raw
                }
            };
            let st = t::COMPACT_PITCH * scale;
            let mut r = t::COMPACT_RADIUS * scale;
            // Shrink circles relative to step when needed so a visible directional mark >= 5px ALWAYS fits.
            let min_mark_gap = t::COMPACT_MARK_GAP;
            if has_h_edge && st.x - r * 2.0 < min_mark_gap {
                r = r.min(((st.x - min_mark_gap) * 0.5).max(t::MIN_COMPACT_RADIUS));
            }
            if has_v_edge && st.y - r * 2.0 < min_mark_gap {
                r = r.min(((st.y - min_mark_gap) * 0.5).max(t::MIN_COMPACT_RADIUS));
            }
            // Hold the smallest approved circle whenever this space can carry it.
            let min_r = MIN_CIRCLE_PX * 0.5;
            let min_step = MIN_CIRCLE_PX + min_mark_gap;
            if r < min_r
                && cols * min_step + MIN_CIRCLE_PX + t::COMPACT_PAD <= area.width()
                && rows * min_step + MIN_CIRCLE_PX + t::COMPACT_PAD <= area.height()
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
                ((area.height() - top - bottom) / node_rows).max(t::MIN_ROW_PITCH)
            };
            let fitted = step_y.min(fit_for(r));
            r = t::fitted_radius(fitted, r, has_top_extra, area.width());
            step_y = step_y.min(fit_for(r));
        }
        // Guarantee horizontal/vertical arrow space >= 6px even on tight full graphs.
        if has_h_edge && step_x - r * 2.0 < t::FULL_MARK_GAP {
            r = r.min(((step_x - t::FULL_MARK_GAP) * 0.5).max(t::MIN_FULL_RADIUS));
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
        if lowest_label_y > area.bottom() - t::GRAPH_BOTTOM_GAP {
            let shift = lowest_label_y - (area.bottom() - t::GRAPH_BOTTOM_GAP);
            let cur_top_node_y = origin.y + (min_node_y - min_y) * step.y;
            let max_shift = (cur_top_node_y - top_node_min_y).max(0.0);
            origin.y -= shift.min(max_shift);
        }

        // Horizontal clamping for leftmost/rightmost node circles + labels.
        let lbl_sz = t::label_font_for(radius, step.x);
        let char_w = lbl_sz * t::LABEL_EM;
        let mut left_over = 0.0f32;
        let mut right_over = 0.0f32;
        for n in &spec.graph.nodes {
            let c = coords[&n.id];
            let px = origin.x + (c.x - min_x) * step.x;
            let chars = rules::display_name(&n.key).len() + if n.amount > 0 { 2 } else { 0 };
            let half = (chars as f32 * char_w * 0.5).max(radius + t::NODE_PAD);
            left_over = left_over.max((area.left() + t::GRAPH_SIDE_GAP) - (px - half));
            right_over = right_over.max((px + half) - (area.right() - t::GRAPH_SIDE_GAP));
        }
        if left_over > 0.0 && right_over == 0.0 {
            origin.x += left_over;
        } else if right_over > 0.0 && left_over == 0.0 {
            origin.x -= right_over;
        } else if left_over > 0.0 && right_over > 0.0 {
            origin.x += (left_over - right_over) * 0.5;
        }
    }

    GraphLayout {
        origin,
        min_grid: vec2(min_x, min_y),
        step,
        radius,
        visual_bounds: Rect::NOTHING,
        node_bounds: Rect::NOTHING,
        painted_edges: 0,
        captions_omitted: false,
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

struct EdgeDrawInfo {
    pid: NodeId,
    nid: NodeId,
    dir: Direction,
    start: Pos2,
    end: Pos2,
    mid: Pos2,
    parent_is_trigger: bool,
    l1: &'static str,
    l2: &'static str,
    edge_alpha: f32,
}

struct PlannedCaption {
    pos: Pos2,
    align: Align2,
    text: &'static str,
    font: FontId,
    color: Color32,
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
    let step = layout.step;
    let radius = layout.radius;

    let mut positions = BTreeMap::new();
    for (&id, &c) in &coords {
        positions.insert(id, layout.grid_to_screen(c.x, c.y));
    }

    let has_active = !spec.active.is_empty();
    let g_alpha = spec.global_alpha.clamp(0.0, 1.0);
    let opacity_for = |id: NodeId| -> f32 {
        let base = if spec.spent.contains(&id) {
            t::SPENT_NODE_ALPHA
        } else if spec.fired_muted.contains(&id) {
            t::FIRED_MUTED_ALPHA
        } else if spec.active.contains(&id) {
            1.0
        } else if spec.armed.contains(&id) {
            t::ARMED_NODE_ALPHA
        } else if spec.dim_inactive && has_active {
            t::DIM_INACTIVE_NODE_ALPHA
        } else {
            1.0
        };
        base * g_alpha
    };
    let color_for = |key: &str| -> Color32 {
        if spec.use_colour {
            theme::key_color(key)
        } else {
            t::MONO_INK
        }
    };
    let line_base = if let Some((_, grey)) = spec.history {
        grey
    } else if spec.use_colour {
        theme::LINE
    } else {
        t::MONO_INK
    };

    let painter = ui.painter();
    let label_font_size = t::label_font_for(radius, step.x);
    let label_clear = t::label_clear_for(radius);
    let clear_r = radius
        + if spec.room_for_ring {
            t::RING_CLEAR
        } else {
            t::NODE_CLEAR
        };

    // 1. Paint EVERY edge (never drop a connection; always >= 5px directional mark).
    let mut edge_infos: Vec<EdgeDrawInfo> = Vec::new();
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
        let parent_key = parent_node.map_or("", |p| p.key.as_str());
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
        if !spec.compact && spec.show_words {
            if dir == Direction::Down {
                gap_start += label_clear;
            }
            if dir == Direction::Up {
                gap_end += label_clear;
            }
        }

        if let Some((top, pad)) = spec.name_space {
            if dir == Direction::Down {
                if coords[&pid].y > top {
                    gap_start += pad;
                }
            } else if dir == Direction::Up && coords[&n.id].y > top {
                gap_end += pad;
            }
        }
        // Never drop a connection: ensure at least 5.2px of visible arrow shaft + head fits.
        let min_mark = t::MIN_ARROW_MARK;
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
            t::SPENT_EDGE_ALPHA * g_alpha
        } else {
            opacity_for(pid).max(opacity_for(n.id))
        };
        let raw_col = if lit {
            color_for(&n.key)
        } else if from_spent {
            theme::desaturate(line_base, t::SPENT_EDGE_DESATURATION)
        } else {
            line_base
        };
        let edge_col = theme::with_alpha(raw_col, edge_alpha);

        let (head_len, head_w, stroke_w) = t::edge_style(spec.compact, lit, radius, avail_len);
        let shaft_end = b - u * (head_len * t::HEAD_OVERLAP);
        if (shaft_end - a).dot(u) > t::SHAFT_THRESHOLD {
            painter.line_segment([a, shaft_end], Stroke::new(stroke_w, edge_col));
        }
        let tri = vec![
            b,
            b - u * head_len + perp * head_w,
            b - u * head_len - perp * head_w,
        ];
        painter.add(Shape::convex_polygon(tri, edge_col, Stroke::NONE));
        painted_edges += 1;

        let (l1, l2) = rules::edge_caption_lines(parent_key, dir);
        edge_infos.push(EdgeDrawInfo {
            pid,
            nid: n.id,
            dir,
            start,
            end,
            mid: a.lerp(b, 0.5),
            parent_is_trigger,
            l1,
            l2,
            edge_alpha,
        });
    }

    // 2. Precompute node label rectangles so edge captions never collide with ANY node label.
    let mut node_label_rects: Vec<Rect> = Vec::new();
    let label_text_for = |n: &arena_core::constellation::Node| -> String {
        let base = if n.amount > 0 && !is_trigger_key(&n.key) {
            format!("{} {}", rules::display_name(&n.key), n.amount)
        } else {
            rules::display_name(&n.key).into()
        };
        if spec.fired_muted.contains(&n.id) {
            format!("{base} · fired")
        } else {
            base
        }
    };
    if !spec.compact && spec.show_words {
        let lbl_font = theme::font_bold(label_font_size);
        for n in &spec.graph.nodes {
            let p = positions[&n.id];
            let is_trigger = is_trigger_key(&n.key);
            let text = label_text_for(n);
            let sz = ui
                .fonts_mut(|f| f.layout_no_wrap(text, lbl_font.clone(), t::MONO_INK))
                .size();
            let ly = p.y + radius + t::label_offset_for(radius, is_trigger);
            node_label_rects.push(Rect::from_center_size(pos2(p.x, ly), sz));
        }
    }

    // 3. Uniform-size, all-or-none recipient edge captions (minimum 10.5px per graph).
    let mut captions_omitted = false;
    if !spec.compact && spec.show_words && spec.edge_captions && !edge_infos.is_empty() {
        let candidate_sizes = t::caption_sizes(radius);
        let try_plan = |font_sz: f32, with_recipients: bool| -> Option<Vec<PlannedCaption>> {
            let font = theme::font_regular(font_sz);
            let mut placed_rects: Vec<Rect> = Vec::new();
            let mut plan: Vec<PlannedCaption> = Vec::new();

            let rect_clear = |cand: Rect, prior: &[Rect]| -> bool {
                if cand.left() < area.left() + t::CAPTION_INSET
                    || cand.right() > area.right() - t::CAPTION_INSET
                    || cand.top() < area.top() + t::CAPTION_INSET
                    || cand.bottom() > area.bottom() - t::CAPTION_INSET
                {
                    return false;
                }
                for avoid in spec.avoid_rects.iter().chain(node_label_rects.iter()) {
                    let ex = avoid.expand(t::CAPTION_GAP);
                    if cand.left() < ex.right()
                        && ex.left() < cand.right()
                        && cand.top() < ex.bottom()
                        && ex.top() < cand.bottom()
                    {
                        return false;
                    }
                }
                for avoid in prior.iter() {
                    let ex = avoid.expand2(vec2(t::CAPTION_X_PAD, t::CAPTION_GAP));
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

            for e in &edge_infos {
                if e.l1.is_empty() {
                    continue;
                }
                let l1 = e.l1;
                let l2 = if with_recipients { e.l2 } else { "" };
                let cap_col = theme::with_alpha(
                    if spec.use_colour {
                        theme::MUTED
                    } else {
                        t::MONO_INK
                    },
                    e.edge_alpha.max(t::CAPTION_ALPHA),
                );
                let s1 = ui
                    .fonts_mut(|f| f.layout_no_wrap(l1.into(), font.clone(), cap_col))
                    .size();
                let s2 = if l2.is_empty() {
                    Vec2::ZERO
                } else {
                    ui.fonts_mut(|f| f.layout_no_wrap(l2.into(), font.clone(), cap_col))
                        .size()
                };

                match e.dir {
                    Direction::Right | Direction::Left => {
                        let half_dx = (e.end.x - e.start.x).abs() * 0.5;
                        let clear_y = |w: f32, h: f32, base: f32| -> f32 {
                            let dx_to_node = (half_dx - w * 0.5 - t::CAPTION_GAP).max(0.0);
                            if dx_to_node >= clear_r {
                                base
                            } else {
                                let chord_y = (clear_r * clear_r - dx_to_node * dx_to_node)
                                    .max(0.0)
                                    .sqrt();
                                base.max(chord_y + h * 0.5 + t::CAPTION_CHORD_GAP)
                            }
                        };
                        let (dy1_base, dy2_base) = t::caption_offsets(radius, l2.is_empty());
                        let dy1_clear = clear_y(s1.x, s1.y, dy1_base);

                        if l2.is_empty() {
                            let cands = [
                                e.mid.y - dy1_clear,
                                e.mid.y - (dy1_clear + t::CAPTION_LABEL_GAP),
                                e.mid.y + dy1_clear,
                                e.mid.y + (dy1_clear + t::CAPTION_LABEL_GAP),
                            ];
                            let mut chosen = None;
                            for cy in cands {
                                let cr = Rect::from_center_size(pos2(e.mid.x, cy), s1);
                                if rect_clear(cr, &placed_rects) {
                                    chosen = Some((cy, cr));
                                    break;
                                }
                            }
                            let (cy, cr) = chosen?;
                            placed_rects.push(cr);
                            plan.push(PlannedCaption {
                                pos: pos2(e.mid.x, cy),
                                align: Align2::CENTER_CENTER,
                                text: l1,
                                font: font.clone(),
                                color: cap_col,
                            });
                        } else {
                            let dy2_clear = clear_y(s2.x, s2.y, dy2_base);
                            let pair_cands = [
                                // Preferred: event above arrow, recipient below arrow.
                                (e.mid.y - dy1_clear, e.mid.y + dy2_clear),
                                (
                                    e.mid.y - (dy1_clear + t::CAPTION_PAIR_GAP),
                                    e.mid.y + (dy2_clear + t::CAPTION_PAIR_GAP),
                                ),
                                // Fallback: both stacked cleanly above the arrow.
                                (
                                    e.mid.y - dy2_clear - s2.y * 0.5 - s1.y * 0.5 - t::CAPTION_GAP,
                                    e.mid.y - dy2_clear,
                                ),
                            ];
                            let mut chosen = None;
                            for (y1, y2) in pair_cands {
                                let r1 = Rect::from_center_size(pos2(e.mid.x, y1), s1);
                                let r2 = Rect::from_center_size(pos2(e.mid.x, y2), s2);
                                if rect_clear(r1, &placed_rects) {
                                    let mut tmp = placed_rects.clone();
                                    tmp.push(r1);
                                    if rect_clear(r2, &tmp) {
                                        chosen = Some((y1, r1, y2, r2));
                                        break;
                                    }
                                }
                            }
                            let (y1, r1, y2, r2) = chosen?;
                            placed_rects.push(r1);
                            placed_rects.push(r2);
                            plan.push(PlannedCaption {
                                pos: pos2(e.mid.x, y1),
                                align: Align2::CENTER_CENTER,
                                text: l1,
                                font: font.clone(),
                                color: cap_col,
                            });
                            plan.push(PlannedCaption {
                                pos: pos2(e.mid.x, y2),
                                align: Align2::CENTER_CENTER,
                                text: l2,
                                font: font.clone(),
                                color: cap_col,
                            });
                        }
                    }
                    Direction::Up | Direction::Down => {
                        let gx = coords[&e.nid].x;
                        let gy = (coords[&e.pid].y + coords[&e.nid].y) * 0.5;
                        let right_node = coords
                            .values()
                            .any(|c| (c.x - (gx + 1.0)).abs() < 0.1 && (c.y - gy).abs() < 0.45);
                        let left_node = coords
                            .values()
                            .any(|c| (c.x - (gx - 1.0)).abs() < 0.1 && (c.y - gy).abs() < 0.45);
                        let has_right_sibling = coords.values().any(|c| c.x > gx + 0.5)
                            || spec.extra_cells.iter().any(|&(ex, _)| ex > gx + 0.4);
                        let est_w = s1.x.max(s2.x);
                        let right_room = area.right() - (e.mid.x + t::CAPTION_SIDE);
                        let left_room = (e.mid.x - t::CAPTION_SIDE) - area.left();
                        let right_free = !right_node && right_room >= est_w + t::CAPTION_CLEARANCE;
                        let left_free = !left_node && left_room >= est_w + t::CAPTION_CLEARANCE;
                        let has_right_down_sibling = e.dir == Direction::Down
                            && coords
                                .values()
                                .any(|c| c.x > gx + 0.5 && (c.y - coords[&e.nid].y).abs() < 0.2);
                        let pref_right = if ((e.dir == Direction::Up && has_right_sibling)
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

                        let top_node_y = e.start.y.min(e.end.y);
                        let bot_node_y = e.start.y.max(e.end.y);
                        let upper_is_trig = e.dir == Direction::Down && e.parent_is_trigger;
                        let label_bot = top_node_y
                            + radius
                            + t::label_offset_for(radius, upper_is_trig)
                            + label_font_size * t::CAPTION_EM
                            + t::CAPTION_LABEL_GAP;
                        let lower_top = bot_node_y - clear_r - t::CAPTION_CLEARANCE;
                        let total_h = if l2.is_empty() {
                            s1.y
                        } else {
                            s1.y + s2.y + t::CAPTION_GAP
                        };
                        let box_w = if l2.is_empty() { s1.x } else { est_w };

                        let mid_top = e.mid.y - total_h * 0.5;
                        let clamped_mid = mid_top
                            .max(label_bot)
                            .min((lower_top - total_h).max(label_bot));
                        let ys = [
                            clamped_mid,
                            mid_top,
                            label_bot,
                            (lower_top - total_h).max(top_node_y),
                            top_node_y + radius + t::CAPTION_CLEARANCE,
                            bot_node_y - radius - total_h - t::CAPTION_CLEARANCE,
                        ];
                        let sides = [pref_right, !pref_right];
                        let pads = t::caption_pads(clear_r);
                        let mut found: Option<(bool, f32, f32, Rect)> = None;
                        'spot: for &pad in &pads {
                            for &side in &sides {
                                for &ty in &ys {
                                    let b = if side {
                                        Rect::from_min_size(
                                            pos2(e.mid.x + pad, ty),
                                            vec2(box_w, total_h),
                                        )
                                    } else {
                                        Rect::from_min_size(
                                            pos2(e.mid.x - pad - box_w, ty),
                                            vec2(box_w, total_h),
                                        )
                                    };
                                    if rect_clear(b, &placed_rects) {
                                        found = Some((side, pad, ty, b));
                                        break 'spot;
                                    }
                                }
                            }
                        }
                        let (put_right, used_pad, top, _box_r) = found?;
                        let (align, ax) = if put_right {
                            (Align2::LEFT_CENTER, e.mid.x + used_pad)
                        } else {
                            (Align2::RIGHT_CENTER, e.mid.x - used_pad)
                        };
                        let r1 = if put_right {
                            Rect::from_min_size(pos2(ax, top), s1)
                        } else {
                            Rect::from_min_size(pos2(ax - s1.x, top), s1)
                        };
                        placed_rects.push(r1);
                        plan.push(PlannedCaption {
                            pos: pos2(ax, top + s1.y * 0.5),
                            align,
                            text: l1,
                            font: font.clone(),
                            color: cap_col,
                        });
                        if !l2.is_empty() {
                            let y2_top = top + s1.y + t::CAPTION_GAP;
                            let r2 = if put_right {
                                Rect::from_min_size(pos2(ax, y2_top), s2)
                            } else {
                                Rect::from_min_size(pos2(ax - s2.x, y2_top), s2)
                            };
                            placed_rects.push(r2);
                            plan.push(PlannedCaption {
                                pos: pos2(ax, y2_top + s2.y * 0.5),
                                align,
                                text: l2,
                                font: font.clone(),
                                color: cap_col,
                            });
                        }
                    }
                }
            }
            Some(plan)
        };

        // Pass 1: all recipients included, uniform font size >= 10.5px.
        let mut winning_plan = None;
        for &sz in &candidate_sizes {
            if let Some(p) = try_plan(sz, true) {
                winning_plan = Some(p);
                break;
            }
        }
        // Pass 2: event word only for EVERY edge in the graph, uniform font size >= 10.5px.
        if winning_plan.is_none() {
            for &sz in &candidate_sizes {
                if let Some(p) = try_plan(sz, false) {
                    winning_plan = Some(p);
                    break;
                }
            }
        }
        if let Some(plan) = winning_plan {
            for item in plan {
                theme::paint_text(
                    ui, probe, item.pos, item.align, item.text, item.font, item.color,
                );
            }
        } else {
            captions_omitted = true;
        }
    }

    // 4. Nodes (unified state language: waiting = outline, live = double ring, firing = fill + halo,
    //    spent = dimmed/desaturated + diagonal slash).
    let mut visual_bounds = Rect::NOTHING;
    let mut node_bounds = Rect::NOTHING;
    let mut filled_nodes: Vec<u32> = Vec::new();
    let mut active_nodes: Vec<u32> = Vec::new();

    for (i, n) in spec.graph.nodes.iter().enumerate() {
        let p = positions[&n.id];
        let is_firing = spec.active.contains(&n.id);
        let is_spent = spec.spent.contains(&n.id);
        let is_fired_muted = spec.fired_muted.contains(&n.id);
        let is_trigger = is_trigger_key(&n.key);
        let is_live_root = !is_firing
            && !is_spent
            && !is_fired_muted
            && (spec.armed.contains(&n.id) || (i == 0 && spec.status_root));

        if is_firing {
            active_nodes.push(n.id.0);
        }

        let raw_col = if let Some((fired, grey)) = spec.history
            && !is_firing
            && !fired.contains(&n.id)
        {
            grey
        } else {
            color_for(&n.key)
        };
        let base_col = if is_spent {
            theme::desaturate(raw_col, t::SPENT_DESATURATION)
        } else if is_fired_muted {
            theme::desaturate(raw_col, t::SPENT_GRAPH_DESATURATION)
        } else {
            raw_col
        };
        let alpha = opacity_for(n.id);
        let c = theme::with_alpha(base_col, alpha);

        let style = NodeStyle {
            compact: spec.compact,
            filled: is_firing,
            live: is_live_root,
            spent: is_spent,
            use_colour: spec.use_colour,
            color: base_col,
            alpha,
            global_alpha: g_alpha,
        };
        let outer_extent = paint_node(ui, probe, assets, &n.key, p, radius, style);
        if style.filled {
            filled_nodes.push(n.id.0);
        }
        let nr = Rect::from_center_size(p, Vec2::splat(outer_extent * 2.0));
        node_bounds = node_bounds.union(nr);
        visual_bounds = visual_bounds.union(nr);

        if !spec.compact && spec.show_words {
            let text = label_text_for(n);
            let label_y = p.y + radius + t::label_offset_for(radius, is_trigger);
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
        visual_bounds = Rect::from_center_size(area.center(), Vec2::splat(t::MIN_FULL_RADIUS * 2.));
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
    layout.captions_omitted = captions_omitted;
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
) -> f32 {
    let NodeStyle {
        compact,
        filled,
        live: is_live_root,
        spent: is_spent,
        use_colour,
        color: base_col,
        alpha,
        global_alpha: g_alpha,
    } = style;
    let c = theme::with_alpha(base_col, alpha);
    let is_trigger = is_trigger_key(key);
    if filled {
        let halo_r = if compact {
            radius + (t::COMPACT_HALO * (radius / t::COMPACT_RADIUS)).max(t::MIN_HALO)
        } else {
            radius * t::ACTIVE_HALO_SCALE
        };
        let halo_col = theme::with_alpha(base_col, t::NODE_HALO_ALPHA * g_alpha);
        if is_trigger {
            paint_diamond(ui, p, halo_r + t::TRIGGER_HALO, halo_col, Stroke::NONE);
        } else {
            ui.painter().circle_filled(p, halo_r, halo_col);
        }
    }

    let fill_col = if filled {
        c
    } else {
        theme::with_alpha(t::NODE_FILL_IDLE, alpha.max(t::IDLE_FILL_ALPHA * g_alpha))
    };
    let stroke_w = t::node_stroke(compact, filled, radius);
    let outer_extent = if is_trigger {
        let d = radius
            + if compact {
                t::COMPACT_TRIGGER_EXTRA * (radius / t::COMPACT_RADIUS)
            } else {
                t::TRIGGER_EXTRA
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
                (t::COMPACT_ARM_GAP * (radius / t::COMPACT_RADIUS))
                    .clamp(t::ARM_GAP_RANGE.0, t::ARM_GAP_RANGE.1)
            } else {
                t::ARM_GAP
            };
            let ring_w = if compact {
                t::COMPACT_ARM_WIDTH
            } else {
                t::ARM_WIDTH
            };
            ui.painter()
                .circle_stroke(p, radius + ring_gap, Stroke::new(ring_w, c));
        }
        probe.record_circle(key, p, radius);
        radius
    };
    let glyph_tint = if filled {
        theme::with_alpha(theme::DARK_GLYPH, alpha)
    } else {
        c
    };
    let icon_size = if compact {
        radius * t::COMPACT_GLYPH_SCALE
    } else {
        radius * t::GLYPH_SCALE
    };
    theme::paint_icon(ui, assets, p, icon_size, key, compact, glyph_tint);

    // Spent status root: diagonal slash through the root (readable with Colour off).
    if is_spent {
        let s = radius * t::SLASH_EXTENT;
        let slash_w = if compact {
            t::COMPACT_SLASH_WIDTH
        } else {
            t::SLASH_WIDTH
        };
        let slash_col = theme::with_alpha(
            if use_colour { theme::TEXT } else { t::MONO_INK },
            t::SLASH_ALPHA * g_alpha,
        );
        ui.painter().line_segment(
            [p + vec2(-s, -s), p + vec2(s, s)],
            Stroke::new(slash_w, slash_col),
        );
    }

    outer_extent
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
