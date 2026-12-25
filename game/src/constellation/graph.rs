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

/// Paint any constellation graph (full or compact) and return geometry for interaction/captions.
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
        let pad_x = if area.width() < 340.0 {
            if has_extra { 58.0 } else { 78.0 }
        } else if has_extra {
            84.0
        } else {
            98.0
        };
        let pad_y = if spec.show_words {
            if area.height() < 185.0 {
                60.0
            } else if area.height() < 220.0 {
                56.0
            } else if area.height() < 235.0 {
                68.0
            } else if has_extra && area.height() < 280.0 {
                72.0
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
        let step_x = if cols > 0.01 {
            (avail_x / cols).clamp(min_sx, 134.0)
        } else {
            110.0
        };
        let step_y = if rows > 0.01 {
            (avail_y / rows).clamp(min_sy, 102.0)
        } else {
            88.0
        };
        let r = if step_y < 64.0 || step_x < 74.0 || (area.width() < 340.0 && has_extra) {
            15.5
        } else if step_y < 76.0 || step_x < 84.0 {
            18.0
        } else if step_x < 94.0 || step_y < 84.0 {
            20.0
        } else {
            21.0
        };
        let y_shift = if spec.show_words { -9.0 } else { 0.0 };
        (vec2(step_x, step_y), r, y_shift)
    };

    let span_w = cols * step.x;
    let span_h = rows * step.y;
    let mut origin = pos2(
        area.center().x - span_w * 0.5,
        area.center().y - span_h * 0.5 + y_bias,
    );
    // Keep bottom node labels inside `area` on compact heights (e.g. phone shop cards / 320 Ready).
    if !spec.compact && spec.show_words {
        let bottom_label_ext = radius + if radius < 17.0 { 16.5 } else { 19.0 };
        let lowest_node_y = origin.y + span_h + bottom_label_ext;
        if lowest_node_y > area.bottom() - 2.0 {
            let shift = lowest_node_y - (area.bottom() - 2.0);
            let max_shift = (origin.y - (area.top() + radius + 3.0)).max(0.0);
            origin.y -= shift.min(max_shift);
        }
    }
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
    // and row spacing allow (desktop, 390, 375, and 2-column shop cards); keep event word only
    // on tight 320px 3-column layouts (target remains in the Read/inspect text below).
    let event_only_captions = step.x < 84.0 || step.y < 68.0;
    let label_font_size = if radius < 17.0 {
        11.0
    } else if radius < 19.5 {
        12.0
    } else {
        13.0
    };
    let cap_font_size = if step.y < 68.0 {
        9.0
    } else if event_only_captions {
        10.5
    } else {
        11.5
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

        let label_clear = if radius < 17.0 { 16.0 } else { 20.0 };
        let gap_start = if spec.compact {
            radius + if parent_is_trigger { 2.5 } else { 1.5 }
        } else {
            let base = radius + if parent_is_trigger { 5.5 } else { 3.5 };
            if dir == Direction::Down && spec.show_words {
                base + label_clear
            } else {
                base
            }
        };
        let gap_end = if spec.compact {
            radius + 1.5
        } else {
            let base = radius + 3.5;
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
        } else {
            6.8
        };
        let head_w = if spec.compact {
            (2.8 * (radius / 11.0)).clamp(1.9, 3.8)
        } else {
            4.0
        };
        let shaft_end = b - u * (head_len * 0.85);
        let stroke_w = if spec.compact {
            (1.5 * (radius / 11.0)).clamp(1.0, 2.0)
        } else if lit {
            2.2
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
                        // Pick a font size that fits cleanly between the two circles without
                        // forcing captions out into adjacent node labels.
                        let mut h_font_sz = cap_font_size;
                        let max_chord_w = (half_dx - radius + 1.0).max(12.0) * 2.0;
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
                        if s1.x.max(s2.x) > max_chord_w && h_font_sz > 8.5 {
                            h_font_sz = if step.x < 84.0 { 8.5 } else { 9.8 };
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
                            if dx_to_node >= radius {
                                base
                            } else {
                                let chord_y =
                                    (radius * radius - dx_to_node * dx_to_node).max(0.0).sqrt();
                                base.max(chord_y + h * 0.5 + 1.5)
                            }
                        };
                        let max_dy1 = if rows > 0.01 {
                            (step.y
                                - radius
                                - if radius < 17.0 { 16.5 } else { 20.0 }
                                - s1.y * 0.5
                                - 2.0)
                                .max(9.5)
                        } else {
                            99.0
                        };
                        let dy1 = clear_y(s1.x, s1.y, 9.5).min(max_dy1);
                        // On tight vertical steps (320px placed fusion), place single-line
                        // horizontal captions below the arrow so Up captions above have clear air.
                        let y1 = if l2.is_empty() && step.y < 68.0 {
                            let max_below = (radius + 1.0 - s1.y * 0.5).max(9.5);
                            mid.y + dy1.min(max_below)
                        } else {
                            mid.y - dy1
                        };
                        theme::paint_text(
                            ui,
                            probe,
                            pos2(mid.x, y1),
                            Align2::CENTER_CENTER,
                            l1,
                            h_font.clone(),
                            cap_col,
                        );
                        if !l2.is_empty() {
                            // Keep the lower stacked caption strictly above the node label row.
                            let max_dy2 = (radius + 1.0 - s2.y * 0.5).max(9.5);
                            let dy2 = clear_y(s2.x, s2.y, 10.0).min(max_dy2);
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(mid.x, mid.y + dy2),
                                Align2::CENTER_CENTER,
                                l2,
                                h_font,
                                cap_col,
                            );
                        }
                    }
                    Direction::Up | Direction::Down => {
                        // Place vertical edge caption beside the arrow in open space,
                        // avoiding sibling vertical captions and open Fusion pills.
                        let gx = coords[&n.id].x;
                        let gy = (coords[&pid].y + coords[&n.id].y) * 0.5;
                        let right_node = coords
                            .values()
                            .any(|c| (c.x - (gx + 1.0)).abs() < 0.1 && (c.y - gy).abs() < 0.45);
                        let right_extra = spec.extra_cells.iter().any(|&(ex, ey)| {
                            (ex - (gx + 0.7)).abs() < 0.65 && (ey - gy).abs() < 0.45
                        });
                        let left_node = coords
                            .values()
                            .any(|c| (c.x - (gx - 1.0)).abs() < 0.1 && (c.y - gy).abs() < 0.45);
                        let left_extra = spec.extra_cells.iter().any(|&(ex, ey)| {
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
                        let side_pad = if step.y < 68.0 {
                            12.0
                        } else if dir == Direction::Down {
                            10.0
                        } else {
                            8.0
                        };
                        let has_right_down_sibling = dir == Direction::Down
                            && coords
                                .values()
                                .any(|c| c.x > gx + 0.5 && (c.y - coords[&n.id].y).abs() < 0.2);
                        // For Up edges with nodes/slots to the right (e.g. Shield ↑ Thorns), or
                        // Down edges with a sibling Down branch to the right (e.g. Expose ↓ Missile),
                        // prefer the open left sky so parallel vertical captions never collide.
                        // Never place on the right if it does not fit inside `area`.
                        let put_right = if ((dir == Direction::Up && has_right_sibling)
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
                        let (align, anchor_x) = if put_right {
                            (Align2::LEFT_CENTER, mid.x + side_pad)
                        } else {
                            (Align2::RIGHT_CENTER, mid.x - side_pad)
                        };

                        // Guarantee vertical captions clear the upper node's label and lower node's circle.
                        let min_top = if dir == Direction::Down {
                            start.y + radius + if radius < 17.0 { 18.5 } else { 21.0 }
                        } else {
                            end.y + radius + if radius < 17.0 { 16.5 } else { 20.0 }
                        };
                        let max_bot = if dir == Direction::Down {
                            end.y - radius - 2.0
                        } else {
                            start.y - radius - 2.0
                        };
                        let avail_v = max_bot - min_top;
                        let show_l2 = !l2.is_empty() && avail_v >= s1.y + s2.y + 2.0;

                        if show_l2 {
                            let total_h = s1.y + s2.y + 1.5;
                            let top = (mid.y - total_h * 0.5)
                                .max(min_top)
                                .min((max_bot - total_h).max(min_top));
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, top + s1.y * 0.5),
                                align,
                                l1,
                                font.clone(),
                                cap_col,
                            );
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, top + s1.y + 1.5 + s2.y * 0.5),
                                align,
                                l2,
                                font,
                                cap_col,
                            );
                        } else {
                            // For Up edges on tight heights, bias slightly upward so horizontal
                            // edge captions below have generous headroom.
                            let pref_y = if dir == Direction::Up && area.width() < 340.0 {
                                min_top + s1.y * 0.5
                            } else {
                                mid.y
                            };
                            let cy = pref_y
                                .max(min_top + s1.y * 0.5)
                                .min((max_bot - s1.y * 0.5).max(min_top + s1.y * 0.5));
                            theme::paint_text(
                                ui,
                                probe,
                                pos2(anchor_x, cy),
                                align,
                                l1,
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
            2.1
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
            let label_y = p.y
                + radius
                + if is_trigger {
                    if radius < 17.0 { 11.5 } else { 13.5 }
                } else if radius < 17.0 {
                    9.5
                } else {
                    11.5
                };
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

    GraphLayout {
        origin,
        min_grid,
        step,
        radius,
        visual_bounds,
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
