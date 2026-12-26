//! Fusion editor and Fusion result (`Screen::Ready`) screens.
use super::graph::{self, GraphSpec};
use super::read;
use super::rules::{self, Draft, STUDY_ABILITIES};
use super::theme::{self, Probe};
use super::{DragState, Session};
use arena_core::constellation::{Direction, Graph};
use bevy_egui::egui::{
    Align2, Color32, CornerRadius, Id, Key, LayerId, Order, Pos2, Rect, Sense, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};

pub fn show_fusion(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    // Cancel drag on window blur.
    let focused = ui.ctx().input(|i| i.focused);
    if !focused && s.drag.is_some() {
        s.drag = None;
    }

    if s.read_open {
        show_read_overlay(ui, s, probe, bounds);
        return;
    }

    let wide = bounds.width() >= 760.0;
    if wide {
        let gap = 12.0;
        let board_w = (bounds.width() * 0.57).round();
        let board_r = Rect::from_min_size(bounds.min, vec2(board_w, bounds.height()));
        let side_r = Rect::from_min_max(pos2(board_r.right() + gap, bounds.top()), bounds.max);
        paint_fusion_desktop(ui, s, probe, board_r, side_r);
    } else {
        let tight = bounds.height() < 540.0;
        let dragging_from_board = s
            .drag
            .as_ref()
            .is_some_and(|d| d.active && d.from_board_idx.is_some());
        let inv_collapsed =
            s.run.current_draft().remaining(&STUDY_ABILITIES).is_empty() && !dragging_from_board;
        let trig_h = if tight { 44.0 } else { 50.0 };
        let msg_h = if tight {
            if inv_collapsed && s.selected_node.is_none() {
                46.0
            } else {
                72.0
            }
        } else {
            88.0
        };
        let inv_h = if inv_collapsed {
            24.0
        } else if tight {
            76.0
        } else {
            96.0
        };
        let act_h = 44.0;
        let conf_h = 44.0;
        let gaps = if tight { 3.0 } else { 5.0 };
        // Keep top triggers and bottom action/confirm buttons fixed; collapsed inventory gives its height to board.
        let trig_r = Rect::from_min_size(bounds.min, vec2(bounds.width(), trig_h));
        let conf_r = Rect::from_min_size(
            pos2(bounds.left(), bounds.bottom() - conf_h),
            vec2(bounds.width(), conf_h),
        );
        let act_r = Rect::from_min_size(
            pos2(bounds.left(), conf_r.top() - gaps - act_h),
            vec2(bounds.width(), act_h),
        );
        let inv_r = Rect::from_min_size(
            pos2(bounds.left(), act_r.top() - gaps - inv_h),
            vec2(bounds.width(), inv_h),
        );
        let msg_r = Rect::from_min_size(
            pos2(bounds.left(), inv_r.top() - gaps - msg_h),
            vec2(bounds.width(), msg_h),
        );
        let board_r = Rect::from_min_max(
            pos2(bounds.left(), trig_r.bottom() + gaps),
            pos2(
                bounds.right(),
                (msg_r.top() - gaps).max(trig_r.bottom() + gaps + 198.0),
            ),
        );
        paint_fusion_parts(
            ui, s, probe, trig_r, board_r, msg_r, inv_r, act_r, conf_r, false,
        );
    }
}

fn paint_fusion_desktop(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    board_r: Rect,
    side_r: Rect,
) {
    let gap = 10.0;
    let trig_r = Rect::from_min_size(side_r.min, vec2(side_r.width(), 54.0));
    let conf_r = Rect::from_min_size(
        pos2(side_r.left(), side_r.bottom() - 48.0),
        vec2(side_r.width(), 48.0),
    );
    let act_r = Rect::from_min_size(
        pos2(side_r.left(), conf_r.top() - gap - 44.0),
        vec2(side_r.width(), 44.0),
    );
    let inv_h = 118.0;
    let inv_r = Rect::from_min_size(
        pos2(side_r.left(), act_r.top() - gap - inv_h),
        vec2(side_r.width(), inv_h),
    );
    let msg_r = Rect::from_min_max(
        pos2(side_r.left(), trig_r.bottom() + gap),
        pos2(side_r.right(), inv_r.top() - gap),
    );
    paint_fusion_parts(
        ui, s, probe, trig_r, board_r, msg_r, inv_r, act_r, conf_r, true,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_fusion_parts(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    trig_r: Rect,
    board_r: Rect,
    msg_r: Rect,
    inv_r: Rect,
    act_r: Rect,
    conf_r: Rect,
    wide: bool,
) {
    // 1. Trigger choice segments (`hurt` and `wound`)
    paint_trigger_choice(ui, s, probe, trig_r);

    // 2. Compute active draft (if dragging a placed node, preview with its branch removed)
    let active_drag_from_board = s
        .drag
        .as_ref()
        .filter(|d| d.active)
        .and_then(|d| d.from_board_idx);
    let view_draft: Draft = if let Some(idx) = active_drag_from_board {
        s.run.current_draft().remove_branch(idx)
    } else {
        s.run.current_draft().clone()
    };
    let view_graph = view_draft.to_graph(
        if s.run.ally {
            s.f.build.owner
        } else {
            s.f.other_parent.owner
        },
        |k| s.f.node_id_for_key(k),
        |k| s.f.amount_for_key(k, s.run.bought, false),
    );
    let (open_slots, blocked_slots) = view_draft.open_and_blocked();
    let placed_nodes = view_draft.placed_unchecked();

    // 3. Paint board background + dot grid + unified graph painter (WITH captions on filled lines!)
    theme::panel(ui, board_r, theme::BOARD_BG, theme::BORDER, 10.0);
    paint_dot_grid(ui, board_r);
    probe.push_panel(board_r);

    let tiny_board = board_r.width() < 340.0;
    let (min_nx, max_nx) = placed_nodes
        .iter()
        .fold((i32::MAX, i32::MIN), |(lo, hi), n| {
            (lo.min(n.x), hi.max(n.x))
        });
    let node_cols = if min_nx <= max_nx {
        (max_nx - min_nx) as f32
    } else {
        0.0
    };
    // Collapse open outputs to compact "+" discs on wide narrow-phone drafts (and on 320px
    // once all five are placed) so every circle (>=28px), name, caption, and open output fits.
    let wide_narrow_draft = !wide && (node_cols >= 2.8 || (tiny_board && node_cols >= 2.5));
    let tiny_complete = tiny_board && !wide && view_draft.remaining(&STUDY_ABILITIES).is_empty();
    let compact_pills = wide_narrow_draft || tiny_complete;
    let mut extra_cells = Vec::new();
    for slot in &open_slots {
        let p = &placed_nodes[slot.parent];
        let (dx, dy) = rules::dir_delta(slot.dir);
        let ex = if compact_pills {
            p.x as f32 + dx as f32 * 0.56
        } else if dx < 0 {
            p.x as f32 + dx as f32 * if tiny_board { 0.50 } else { 0.78 }
        } else if dx > 0 {
            p.x as f32 + dx as f32 * 0.78
        } else if tiny_board && dy < 0 && p.x >= 2 {
            p.x as f32 + 0.30
        } else {
            p.x as f32
        };
        let ey = if compact_pills {
            p.y as f32 + dy as f32 * 0.58
        } else if dy < 0 {
            p.y as f32
                - if tiny_board && board_r.height() < 245.0 {
                    0.78
                } else {
                    0.62
                }
        } else if dy > 0 {
            p.y as f32 + 0.68
        } else {
            p.y as f32
        };
        extra_cells.push((ex, ey));
    }
    let mut spec = GraphSpec::full(&view_graph);
    spec.edge_captions = !wide_narrow_draft;
    spec.extra_cells = extra_cells;
    spec.room_for_ring = true;
    let board_pad = if wide {
        12.0
    } else if board_r.height() < 230.0 || compact_pills {
        2.0
    } else {
        6.0
    };
    let board_area = board_r.shrink(board_pad);
    let mut layout = graph::layout_graph(board_area, &spec);

    // Currently active ability being placed (dragged or picked)
    let active_key: Option<String> = s
        .drag
        .as_ref()
        .filter(|d| d.active)
        .map(|d| d.key.clone())
        .or_else(|| s.picked.clone());

    // Precompute open pill/disc rects with 40–44px touch targets (trimmed only where
    // neighbors would overlap) and clear gaps from nodes, selection rings, and node labels.
    struct PillInfo {
        slot_id: String,
        parent: usize,
        dir: Direction,
        parent_key: String,
        rect: Rect,
        visual_rect: Rect,
        compact_disc: bool,
        legal: bool,
        reason: Option<String>,
    }
    let pill_h = if wide { 46.0f32 } else { 44.0f32 };
    let mut pills: Vec<PillInfo> = Vec::with_capacity(open_slots.len());
    for slot in &open_slots {
        let p_node = &placed_nodes[slot.parent];
        let p_pos = layout.grid_to_screen(p_node.x as f32, p_node.y as f32);
        let p_is_trigger = slot.parent == 0;
        let p_extent = layout.radius + if p_is_trigger { 5.5 } else { 4.8 };
        let p_label_extra = if layout.radius < 17.0 {
            21.0
        } else if layout.radius >= 24.0 {
            27.0
        } else {
            24.0
        };
        let (dx, dy) = rules::dir_delta(slot.dir);

        let (mut r, visual_size) = if compact_pills {
            let disc_d = 24.0f32;
            let hit_d = 40.0f32;
            let gap = 5.0;
            let cx = if dx != 0 {
                p_pos.x + dx as f32 * (p_extent + gap + disc_d * 0.5)
            } else {
                p_pos.x
            };
            let cy = if dy < 0 {
                let off = if p_is_trigger && tiny_complete {
                    (p_extent + gap + disc_d * 0.5).max(layout.step.y * 0.72)
                } else {
                    p_extent + gap + disc_d * 0.5
                };
                p_pos.y - off
            } else if dy > 0 {
                p_pos.y + (p_extent + p_label_extra + gap + disc_d * 0.5)
            } else {
                p_pos.y
            };
            let mut vr = Rect::from_center_size(pos2(cx, cy), Vec2::splat(disc_d));
            let m = 3.0;
            if vr.left() < board_r.left() + m {
                vr = vr.translate(vec2(board_r.left() + m - vr.left(), 0.0));
            }
            if vr.right() > board_r.right() - m {
                vr = vr.translate(vec2(board_r.right() - m - vr.right(), 0.0));
            }
            if vr.top() < board_r.top() + m {
                vr = vr.translate(vec2(0.0, board_r.top() + m - vr.top()));
            }
            if vr.bottom() > board_r.bottom() - m {
                vr = vr.translate(vec2(0.0, board_r.bottom() - m - vr.bottom()));
            }
            let hr = Rect::from_center_size(vr.center(), Vec2::splat(hit_d))
                .intersect(board_r.shrink(1.0));
            (hr, vr)
        } else {
            let (l1, l2) = rules::pill_caption(&slot.parent_key, slot.dir);
            let longest = if l2.is_empty() {
                l1.len()
            } else {
                (l1.len() + 2).max(l2.len())
            };
            let char_w = if tiny_board {
                4.8
            } else if wide {
                6.8
            } else {
                6.3
            };
            let text_need = longest as f32 * char_w + if tiny_board { 6.0 } else { 12.0 };
            let pill_w = if tiny_board {
                if l2.is_empty() {
                    text_need.clamp(44.0, 48.0)
                } else {
                    text_need.clamp(50.0, 64.0)
                }
            } else if l2.is_empty() {
                if wide {
                    text_need.clamp(58.0, 78.0)
                } else {
                    text_need.clamp(48.0, 62.0)
                }
            } else if wide {
                (layout.step.x * 0.68)
                    .clamp(74.0, 106.0)
                    .max(text_need.min(108.0))
            } else {
                (layout.step.x * 0.72)
                    .clamp(60.0, 90.0)
                    .max(text_need.min(92.0))
            };
            let gap = if tiny_board {
                5.0
            } else if wide {
                8.0
            } else {
                6.5
            };

            let cx = if dx != 0 {
                let off = (p_extent + gap + pill_w * 0.5).max(layout.step.x * 0.56);
                p_pos.x + dx as f32 * off
            } else {
                p_pos.x
            };
            let cy = if dy < 0 {
                let off = (p_extent + gap + pill_h * 0.5).max(layout.step.y * 0.56);
                p_pos.y - off
            } else if dy > 0 {
                let off = (p_extent + p_label_extra + gap + pill_h * 0.5).max(layout.step.y * 0.62);
                p_pos.y + off
            } else {
                let mut y = p_pos.y.min(p_pos.y + layout.radius + 4.5 - pill_h * 0.5);
                if let Some(upper) = placed_nodes
                    .iter()
                    .find(|n| n.x == p_node.x && n.y == p_node.y - 1)
                {
                    let u_pos = layout.grid_to_screen(upper.x as f32, upper.y as f32);
                    let upper_label_bot =
                        u_pos.y + layout.radius + if layout.radius < 17.0 { 19.5 } else { 23.0 };
                    y = y.max(upper_label_bot + pill_h * 0.5);
                }
                y
            };
            let pill_margin = if wide { 12.0 } else { 2.0 };
            let mut pr = Rect::from_center_size(pos2(cx, cy), vec2(pill_w, pill_h));
            if pr.left() < board_r.left() + pill_margin {
                pr = pr.translate(vec2(board_r.left() + pill_margin - pr.left(), 0.0));
            }
            if pr.right() > board_r.right() - pill_margin {
                pr = pr.translate(vec2(board_r.right() - pill_margin - pr.right(), 0.0));
            }
            if pr.top() < board_r.top() + pill_margin {
                pr = pr.translate(vec2(0.0, board_r.top() + pill_margin - pr.top()));
            }
            if pr.bottom() > board_r.bottom() - pill_margin {
                pr = pr.translate(vec2(0.0, board_r.bottom() - pill_margin - pr.bottom()));
            }
            if dx != 0 && pr.bottom() > p_pos.y + layout.radius + 3.5 {
                let amt = s.f.amount_for_key(&p_node.key, s.run.bought, false);
                let label_chars = if amt > 0 {
                    rules::display_name(&p_node.key).len() + 2
                } else {
                    rules::display_name(&p_node.key).len()
                };
                let lbl_char_w = if layout.radius < 17.0 { 6.8 } else { 8.0 };
                let label_half_w = label_chars as f32 * lbl_char_w * 0.5 + 3.5;
                if dx > 0 {
                    let min_left = p_pos.x + label_half_w;
                    if pr.left() < min_left {
                        let shift = (min_left - pr.left())
                            .min((board_r.right() - 2.0 - pr.right()).max(0.0));
                        pr = pr.translate(vec2(shift, 0.0));
                    }
                } else {
                    let max_right = p_pos.x - label_half_w;
                    if pr.right() > max_right {
                        let shift = (pr.right() - max_right)
                            .min((pr.left() - (board_r.left() + 2.0)).max(0.0));
                        pr = pr.translate(vec2(-shift, 0.0));
                    }
                }
            }
            (pr, pr)
        };

        // Trim compact-disc tap hitbox against placed nodes/labels so hitboxes never overlap labels.
        if compact_pills {
            for p_other in &placed_nodes {
                let op = layout.grid_to_screen(p_other.x as f32, p_other.y as f32);
                let n_box = Rect::from_min_max(
                    pos2(op.x - 28.0, op.y - layout.radius - 2.0),
                    pos2(op.x + 28.0, op.y + layout.radius + 20.0),
                );
                if rects_overlap(r, n_box) {
                    r = trim_non_overlapping(r, n_box);
                }
            }
            // Ensure visual disc stays inside its hitbox.
            r = r.union(visual_size);
        }

        let (legal, reason) = if let Some(ref k) = active_key {
            match view_draft.try_place(slot.parent, slot.dir, k, &STUDY_ABILITIES) {
                Ok(_) => (true, None),
                Err(e) => (false, Some(e)),
            }
        } else {
            (false, None)
        };
        let slot_id = format!("slot-{}-{}", slot.parent_key, rules::dir_code(slot.dir));
        pills.push(PillInfo {
            slot_id,
            parent: slot.parent,
            dir: slot.dir,
            parent_key: slot.parent_key.clone(),
            rect: r,
            visual_rect: visual_size,
            compact_disc: compact_pills,
            legal,
            reason,
        });
    }

    // Separate any two pills whose hitboxes touch (trimming hitboxes for compact discs).
    for _ in 0..4 {
        let mut moved = false;
        for i in 0..pills.len() {
            for j in (i + 1)..pills.len() {
                let a = pills[i].rect;
                let b = pills[j].rect;
                if rects_overlap(a, b) {
                    moved = true;
                    if pills[i].compact_disc || pills[j].compact_disc {
                        pills[i].rect = trim_non_overlapping(pills[i].rect, b);
                        pills[j].rect = trim_non_overlapping(pills[j].rect, pills[i].rect);
                        continue;
                    }
                    let ox = a.right().min(b.right()) - a.left().max(b.left());
                    let oy = a.bottom().min(b.bottom()) - a.top().max(b.top());
                    if oy <= ox {
                        let need = oy + 2.0;
                        let (top_idx, bot_idx) = if a.center().y <= b.center().y {
                            (i, j)
                        } else {
                            (j, i)
                        };
                        let bot_limit = if pills[bot_idx].dir == Direction::Up {
                            let p = &placed_nodes[pills[bot_idx].parent];
                            let p_pos = layout.grid_to_screen(p.x as f32, p.y as f32);
                            (p_pos.y - layout.radius - 3.0).min(board_r.bottom() - 2.0)
                        } else {
                            board_r.bottom() - 2.0
                        };
                        let can_up = (pills[top_idx].rect.top() - (board_r.top() + 2.0)).max(0.0);
                        let can_dn = (bot_limit - pills[bot_idx].rect.bottom()).max(0.0);
                        let move_up = (need * 0.75).min(can_up);
                        let move_dn = (need - move_up).min(can_dn);
                        pills[top_idx].rect = pills[top_idx].rect.translate(vec2(0.0, -move_up));
                        pills[bot_idx].rect = pills[bot_idx].rect.translate(vec2(0.0, move_dn));
                        let rem = need - move_up - move_dn;
                        if rem > 0.1 {
                            let extra_up = rem
                                .min((pills[top_idx].rect.top() - (board_r.top() + 2.0)).max(0.0));
                            pills[top_idx].rect =
                                pills[top_idx].rect.translate(vec2(0.0, -extra_up));
                        }
                        if rects_overlap(pills[top_idx].rect, pills[bot_idx].rect) {
                            let (l_idx, r_idx) = if pills[top_idx].rect.center().x
                                <= pills[bot_idx].rect.center().x
                            {
                                (top_idx, bot_idx)
                            } else {
                                (bot_idx, top_idx)
                            };
                            let rem_x = pills[l_idx].rect.right() - pills[r_idx].rect.left() + 2.0;
                            if rem_x > 0.0 {
                                let shift_r = (board_r.right() - 2.0 - pills[r_idx].rect.right())
                                    .max(0.0)
                                    .min(rem_x);
                                pills[r_idx].rect = pills[r_idx].rect.translate(vec2(shift_r, 0.0));
                                let still = (pills[l_idx].rect.right() - pills[r_idx].rect.left()
                                    + 2.0)
                                    .max(0.0);
                                let left_limit = if pills[l_idx].dir == Direction::Right {
                                    let p = &placed_nodes[pills[l_idx].parent];
                                    let p_pos = layout.grid_to_screen(p.x as f32, p.y as f32);
                                    (p_pos.x + layout.radius + 3.0).max(board_r.left() + 2.0)
                                } else {
                                    board_r.left() + 2.0
                                };
                                let shift_l =
                                    (pills[l_idx].rect.left() - left_limit).max(0.0).min(still);
                                pills[l_idx].rect =
                                    pills[l_idx].rect.translate(vec2(-shift_l, 0.0));
                            }
                        }
                    } else {
                        let need = ox + 2.0;
                        let (left_idx, right_idx) = if a.center().x <= b.center().x {
                            (i, j)
                        } else {
                            (j, i)
                        };
                        let can_l = (pills[left_idx].rect.left() - (board_r.left() + 2.0)).max(0.0);
                        let move_l = (need * 0.5).min(can_l);
                        let move_r = need - move_l;
                        pills[left_idx].rect = pills[left_idx].rect.translate(vec2(-move_l, 0.0));
                        pills[right_idx].rect = pills[right_idx].rect.translate(vec2(move_r, 0.0));
                        if pills[right_idx].rect.right() > board_r.right() - 2.0 {
                            let over = pills[right_idx].rect.right() - (board_r.right() - 2.0);
                            pills[right_idx].rect =
                                pills[right_idx].rect.translate(vec2(-over, 0.0));
                            pills[left_idx].rect = pills[left_idx].rect.translate(vec2(-over, 0.0));
                        }
                    }
                    pills[i].visual_rect = pills[i].rect;
                    pills[j].visual_rect = pills[j].rect;
                }
            }
        }
        if !moved {
            break;
        }
    }

    // On desktop Fusion, center the entire drawing (nodes, labels, and open pills together)
    // inside `board_r` with at least 12px margin on every side.
    if wide {
        let mut content = Rect::NOTHING;
        let lbl_char_w = if layout.radius >= 24.0 { 9.0 } else { 8.0 };
        let bot_ext = layout.radius + if layout.radius >= 24.0 { 27.5 } else { 24.5 };
        for (idx, p_node) in placed_nodes.iter().enumerate() {
            let p_pos = layout.grid_to_screen(p_node.x as f32, p_node.y as f32);
            let top_ext = layout.radius + if idx == 0 { 5.5 } else { 4.5 };
            let amt = s.f.amount_for_key(&p_node.key, s.run.bought, false);
            let label_chars = rules::display_name(&p_node.key).len() + if amt > 0 { 2 } else { 0 };
            let half_w = (label_chars as f32 * lbl_char_w * 0.5).max(top_ext);
            content = content.union(Rect::from_min_max(
                pos2(p_pos.x - half_w, p_pos.y - top_ext),
                pos2(p_pos.x + half_w, p_pos.y + bot_ext),
            ));
        }
        for pill in &pills {
            content = content.union(pill.rect);
        }
        if content.is_positive() {
            let min_margin = 12.0;
            let safe = board_r.shrink(min_margin);
            let dx = if content.width() <= safe.width() {
                (board_r.center().x - content.center().x)
                    .clamp(safe.left() - content.left(), safe.right() - content.right())
            } else {
                0.0
            };
            let dy = if content.height() <= safe.height() {
                (board_r.center().y - content.center().y)
                    .clamp(safe.top() - content.top(), safe.bottom() - content.bottom())
            } else {
                0.0
            };
            if dx.abs() > 0.1 || dy.abs() > 0.1 {
                let delta = vec2(dx, dy);
                layout.origin += delta;
                for pill in &mut pills {
                    pill.rect = pill.rect.translate(delta);
                    pill.visual_rect = pill.visual_rect.translate(delta);
                }
            }
        }
    }

    // Now paint the graph with knowledge of every open pill rect so captions never overlap pills.
    spec.avoid_rects = pills.iter().map(|p| p.rect).collect();
    let layout =
        graph::paint_graph_with_layout(ui, probe, &mut s.assets, board_area, &spec, layout);

    // Drop target (mouse and touch alike, NO offset):
    // (a) pointer over a placed circle => no target, release gives "already sits there";
    // (b) otherwise the legal pill containing the actual pointer;
    // (c) otherwise the nearest legal pill to the actual pointer within 40px.
    let mut drag_target_pill: Option<usize> = None;
    let mut drag_invalid_pill: Option<usize> = None;
    let mut drag_occupied_key: Option<String> = None;
    if let Some(ref mut d) = s.drag {
        if let Some(p) = ui
            .ctx()
            .input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
        {
            d.current_pos = p;
            if !d.active && (p - d.start_pos).length() >= 6.0 {
                d.active = true;
                s.picked = Some(d.key.clone());
                s.selected_node = None;
            }
        }
        if d.active {
            let probe_pt = d.current_pos;
            for p_node in &placed_nodes {
                let p_pos = layout.grid_to_screen(p_node.x as f32, p_node.y as f32);
                if probe_pt.distance(p_pos) <= layout.radius + 4.0 {
                    drag_occupied_key = Some(p_node.key.clone());
                    break;
                }
            }
            if drag_occupied_key.is_none() {
                if let Some((idx, _)) = pills
                    .iter()
                    .enumerate()
                    .find(|(_, pill)| pill.legal && pill.rect.contains(probe_pt))
                {
                    drag_target_pill = Some(idx);
                } else {
                    let mut best_dist = 40.0f32;
                    for (idx, pill) in pills.iter().enumerate() {
                        let dist = dist_to_rect(probe_pt, pill.rect);
                        if pill.legal && dist <= best_dist {
                            best_dist = dist;
                            drag_target_pill = Some(idx);
                        }
                    }
                }
                if drag_target_pill.is_none() {
                    let mut inv_dist = 24.0f32;
                    for (idx, pill) in pills.iter().enumerate() {
                        let dist = dist_to_rect(probe_pt, pill.rect);
                        if !pill.legal && dist <= inv_dist {
                            inv_dist = dist;
                            drag_invalid_pill = Some(idx);
                        }
                    }
                }
            }
        }
    }

    // 4. Paint interactive open output pills (or compact "+" discs on wide phone graphs).
    // Blocked outputs are listed in the inspect panel ("↓ blocked by Shield"), never as floating ×.
    let mut clicked_pill: Option<(usize, bool)> = None;
    let mut hovered_pill_desc: Option<String> = None;
    let key_activate = ui
        .ctx()
        .input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));
    for (idx, pill) in pills.iter().enumerate() {
        let resp = theme::hit(ui, probe, &pill.slot_id, pill.rect, Sense::click());
        let is_drag_over = drag_target_pill == Some(idx);
        let accent = active_key
            .as_deref()
            .map(theme::key_color)
            .unwrap_or(theme::LINE);
        let (fill, border_col, text_col, stroke_w) = if is_drag_over {
            (theme::with_alpha(accent, 0.24), accent, Color32::WHITE, 2.6)
        } else if active_key.is_some() {
            if pill.legal {
                (Color32::from_rgb(20, 30, 46), accent, theme::TEXT, 1.6)
            } else {
                (theme::BOARD_BG, theme::BORDER, theme::DIM_TEXT, 1.0)
            }
        } else if resp.hovered() || resp.has_focus() {
            (theme::SURFACE, theme::LINE, theme::TEXT, 1.3)
        } else {
            (
                theme::FIELD_BG,
                Color32::from_rgb(92, 110, 138),
                theme::TEXT,
                1.0,
            )
        };
        let (line1, line2) = rules::pill_caption(&pill.parent_key, pill.dir);
        if (resp.hovered() || resp.has_focus() || is_drag_over) && pill.compact_disc {
            let desc = if line2.is_empty() {
                format!(
                    "{} {} · {line1}",
                    rules::display_name(&pill.parent_key),
                    rules::dir_arrow(pill.dir)
                )
            } else {
                format!(
                    "{} {} · {line1} / {line2}",
                    rules::display_name(&pill.parent_key),
                    rules::dir_arrow(pill.dir)
                )
            };
            hovered_pill_desc = Some(desc);
        }

        let plus_col = if pill.legal || is_drag_over {
            accent
        } else if active_key.is_some() {
            theme::DIM_TEXT
        } else {
            theme::MUTED
        };

        if pill.compact_disc {
            let c = pill.visual_rect.center();
            let dr = (pill.visual_rect.width().min(pill.visual_rect.height()) * 0.5).max(11.0);
            if is_drag_over {
                ui.painter()
                    .circle_filled(c, dr + 4.0, theme::with_alpha(accent, 0.22));
            }
            ui.painter()
                .circle(c, dr, fill, Stroke::new(stroke_w, border_col));
            theme::focus_ring(ui, pill.visual_rect, dr, &resp);
            probe.push_panel(pill.rect);
            theme::paint_text(
                ui,
                probe,
                c,
                Align2::CENTER_CENTER,
                "+",
                theme::font_bold(13.0),
                plus_col,
            );
            probe.pop_panel();
        } else {
            if is_drag_over {
                ui.painter().rect_stroke(
                    pill.rect.expand(2.0),
                    CornerRadius::same(11),
                    Stroke::new(2.0, theme::with_alpha(accent, 0.45)),
                    StrokeKind::Outside,
                );
            }
            ui.painter().rect(
                pill.rect,
                CornerRadius::same(9),
                fill,
                Stroke::new(stroke_w, border_col),
                StrokeKind::Inside,
            );
            theme::focus_ring(ui, pill.rect, 9.0, &resp);

            probe.push_panel(pill.rect);
            if line2.is_empty() {
                theme::paint_text(
                    ui,
                    probe,
                    pos2(
                        pill.rect.center().x,
                        pill.rect.top() + pill.rect.height() * 0.30,
                    ),
                    Align2::CENTER_CENTER,
                    "+",
                    theme::font_bold(12.5),
                    plus_col,
                );
                theme::paint_text(
                    ui,
                    probe,
                    pos2(
                        pill.rect.center().x,
                        pill.rect.top() + pill.rect.height() * 0.72,
                    ),
                    Align2::CENTER_CENTER,
                    line1,
                    theme::font_regular(if pill.rect.width() < 56.0 {
                        9.0
                    } else if pill.rect.width() < 66.0 {
                        10.0
                    } else {
                        11.0
                    }),
                    text_col,
                );
            } else {
                theme::paint_text(
                    ui,
                    probe,
                    pos2(
                        pill.rect.center().x,
                        pill.rect.top() + pill.rect.height() * 0.30,
                    ),
                    Align2::CENTER_CENTER,
                    format!("+ {line1}"),
                    theme::font_regular(if pill.rect.width() < 70.0 {
                        8.0
                    } else if pill.rect.width() < 76.0 {
                        8.5
                    } else if pill.rect.width() < 86.0 {
                        9.8
                    } else {
                        10.5
                    }),
                    text_col,
                );
                theme::paint_text(
                    ui,
                    probe,
                    pos2(
                        pill.rect.center().x,
                        pill.rect.top() + pill.rect.height() * 0.72,
                    ),
                    Align2::CENTER_CENTER,
                    line2,
                    theme::font_regular(if pill.rect.width() < 76.0 { 9.0 } else { 10.0 }),
                    if active_key.is_some() && !pill.legal {
                        theme::DIM_TEXT
                    } else {
                        theme::MUTED
                    },
                );
            }
            probe.pop_panel();
        }
        if resp.clicked() {
            clicked_pill = Some((idx, key_activate || resp.has_focus()));
        }
    }

    // 6. Interactive hitboxes on placed nodes (`node-<key>`)
    let mut hovered_node_key: Option<String> = None;
    let mut node_rects: Vec<(usize, String, Rect)> = Vec::new();
    let node_hit_half = (layout.radius * 0.90).clamp(14.0, 24.0);
    for (idx, p_node) in placed_nodes.iter().enumerate() {
        let pos = layout.grid_to_screen(p_node.x as f32, p_node.y as f32);
        let mut r = Rect::from_center_size(pos, Vec2::splat(node_hit_half * 2.0));
        for pill in &pills {
            if rects_overlap(r, pill.rect) {
                r = trim_non_overlapping(r, pill.rect);
            }
        }
        let id = format!("node-{}", p_node.key);
        let sense = if idx > 0 {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let resp = theme::hit(ui, probe, &id, r, sense);
        if resp.hovered() || resp.has_focus() {
            hovered_node_key = Some(p_node.key.clone());
        }
        let is_selected = s.selected_node.as_deref() == Some(p_node.key.as_str());
        if is_selected {
            ui.painter().circle_stroke(
                pos,
                layout.radius + 3.0,
                Stroke::new(1.8, theme::key_color(&p_node.key)),
            );
            probe.record_circle(&format!("{}-ring", p_node.key), pos, layout.radius + 4.0);
        }
        if resp.has_focus() {
            ui.painter().circle_stroke(
                pos,
                layout.radius + 4.8,
                Stroke::new(1.8, theme::FOCUS_RING),
            );
        }
        if resp.clicked() {
            if let Some(ref picked_key) = s.picked {
                s.message = Some((
                    format!(
                        "{} already sits there. Choose an open + slot for {}.",
                        rules::display_name(&p_node.key),
                        rules::display_name(picked_key)
                    ),
                    true,
                ));
            } else if idx > 0 {
                if is_selected {
                    s.selected_node = None;
                } else {
                    s.selected_node = Some(p_node.key.clone());
                    s.message = None;
                }
            } else {
                s.selected_node = None;
                s.message = Some((
                    format!(
                        "{}:\n{}",
                        rules::display_name(&p_node.key),
                        read::output_lines(&p_node.key).join("\n")
                    ),
                    false,
                ));
            }
        }
        if idx > 0
            && resp.drag_started()
            && let Some(ptr) = resp.interact_pointer_pos()
        {
            let is_touch = ui.ctx().input(|i| i.any_touches());
            s.drag = Some(DragState {
                key: p_node.key.clone(),
                from_board_idx: Some(idx),
                start_pos: ptr,
                current_pos: ptr,
                active: false,
                is_touch,
            });
        }
        node_rects.push((idx, p_node.key.clone(), r));
    }
    probe.pop_panel();

    // Handle clicking a pill (with keyboard focus advance to next inventory item or Fuse).
    if let Some((pidx, via_key)) = clicked_pill {
        let pill = &pills[pidx];
        if let Some(picked_key) = s.picked.clone() {
            match s.run.current_draft().try_place(
                pill.parent,
                pill.dir,
                &picked_key,
                &STUDY_ABILITIES,
            ) {
                Ok(next) => {
                    let next_focus = if via_key {
                        next.remaining(&STUDY_ABILITIES)
                            .first()
                            .map(|k| format!("item-{k}"))
                            .or_else(|| Some("confirm".into()))
                    } else {
                        None
                    };
                    s.undo.push(s.run.clone());
                    *s.run.current_draft_mut() = next;
                    s.picked = None;
                    s.selected_node = None;
                    s.message = None;
                    if next_focus.is_some() {
                        s.pending_focus = next_focus;
                    }
                }
                Err(reason) => {
                    s.message = Some((reason, true));
                }
            }
        } else {
            let (l1, l2) = rules::pill_caption(&pill.parent_key, pill.dir);
            let slot_desc = if l2.is_empty() {
                l1.to_string()
            } else {
                format!("{l1} · {l2}")
            };
            s.message = Some((
                format!(
                    "{} {} ({slot_desc}) — pick an ability below first.",
                    rules::display_name(&pill.parent_key),
                    rules::dir_arrow(pill.dir)
                ),
                false,
            ));
        }
    }

    // 7. Inventory circles (`item-<key>`)
    let stock = s.run.current_draft().remaining(&STUDY_ABILITIES);
    let (hovered_item, keyboard_picked) = paint_inventory(ui, s, probe, inv_r, &stock);
    if let Some(picked_key) = keyboard_picked {
        // After picking by keyboard, focus the first legal output automatically.
        if let Some(first_legal) = pills.iter().find(|p| {
            view_draft
                .try_place(p.parent, p.dir, &picked_key, &STUDY_ABILITIES)
                .is_ok()
        }) {
            s.pending_focus = Some(first_legal.slot_id.clone());
        }
    }

    // 8. Reserved message & preview band (Desktop includes live generated `read.rs` text below status)
    paint_message_band(
        ui,
        s,
        probe,
        msg_r,
        hovered_item.as_deref(),
        hovered_node_key.as_deref(),
        hovered_pill_desc.as_deref(),
        &stock,
        wide,
    );

    // 9. Action bar + primary Confirm button
    paint_action_bars(ui, s, probe, act_r, conf_r, &stock);

    // 10. Handle drag release and paint drag ghost (snapped to chosen pill when targeted).
    let _ = blocked_slots;
    if let Some(d) = s.drag.clone() {
        if d.active {
            let snap_pos = drag_target_pill.map(|i| pills[i].visual_rect.center());
            paint_drag_ghost(ui, s, &d, snap_pos);
        }
        let released = ui.ctx().input(|i| {
            i.pointer.any_released()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        bevy_egui::egui::Event::Touch {
                            phase: bevy_egui::egui::TouchPhase::End,
                            ..
                        }
                    )
                })
        });
        if released {
            s.drag = None;
            if d.active {
                if let Some(occ_key) = drag_occupied_key {
                    s.message = Some((
                        format!(
                            "{} already sits there. Choose an open + slot for {}.",
                            rules::display_name(&occ_key),
                            rules::display_name(&d.key)
                        ),
                        true,
                    ));
                    if d.from_board_idx.is_none() {
                        s.picked = Some(d.key);
                    } else {
                        s.picked = None;
                    }
                } else if let Some(pidx) = drag_target_pill {
                    let pill = &pills[pidx];
                    let base_draft = if let Some(idx) = d.from_board_idx {
                        s.run.current_draft().remove_branch(idx)
                    } else {
                        s.run.current_draft().clone()
                    };
                    if let Ok(next) =
                        base_draft.try_place(pill.parent, pill.dir, &d.key, &STUDY_ABILITIES)
                    {
                        s.undo.push(s.run.clone());
                        *s.run.current_draft_mut() = next;
                        s.picked = None;
                        s.selected_node = None;
                        s.message = None;
                    }
                } else if let Some(pidx) = drag_invalid_pill {
                    let pill = &pills[pidx];
                    let reason = pill.reason.clone().unwrap_or_else(|| {
                        format!("{} cannot go on that output.", rules::display_name(&d.key))
                    });
                    s.message = Some((reason, true));
                    if d.from_board_idx.is_none() {
                        s.picked = Some(d.key);
                    } else {
                        s.picked = None;
                    }
                } else if let Some(idx) = d.from_board_idx
                    && inv_r.expand(10.0).contains(d.current_pos)
                {
                    let before = s.run.current_draft().edges.len();
                    let next = s.run.current_draft().remove_branch(idx);
                    let removed = before.saturating_sub(next.edges.len());
                    s.undo.push(s.run.clone());
                    *s.run.current_draft_mut() = next;
                    s.picked = None;
                    s.selected_node = None;
                    s.message = Some((format!("Returned {removed} to inventory."), false));
                } else if d.from_board_idx.is_none()
                    && let Some((_, occupied_key, _)) = node_rects
                        .iter()
                        .find(|(_, _, nr)| nr.expand(8.0).contains(d.current_pos))
                {
                    s.message = Some((
                        format!(
                            "{} already sits there. Choose an open + slot for {}.",
                            rules::display_name(occupied_key),
                            rules::display_name(&d.key)
                        ),
                        true,
                    ));
                    s.picked = Some(d.key);
                } else if d.from_board_idx.is_some() {
                    s.picked = None;
                }
            }
        }
    }
}

fn paint_trigger_choice(ui: &mut Ui, s: &mut Session, probe: &mut Probe, r: Rect) {
    let gap = 6.0;
    let seg_w = (r.width() - gap) * 0.5;
    let items = [("hurt", "Hurt", false), ("wound", "Ally Hurt", true)];
    for (i, (id, label, is_ally)) in items.iter().enumerate() {
        let seg = Rect::from_min_size(
            pos2(r.left() + i as f32 * (seg_w + gap), r.top()),
            vec2(seg_w, r.height()),
        );
        let chosen = s.run.ally == *is_ally;
        let resp = theme::hit(ui, probe, id, seg, Sense::click());
        let hover = resp.hovered() || resp.has_focus();
        let fill = if chosen {
            Color32::from_rgb(44, 39, 32)
        } else if hover {
            theme::HOVER_BG
        } else {
            theme::PANEL
        };
        let border = if chosen {
            theme::GOLD
        } else if hover {
            theme::LINE
        } else {
            theme::BORDER
        };
        ui.painter().rect(
            seg,
            CornerRadius::same(9),
            fill,
            Stroke::new(if chosen { 1.5 } else { 1.0 }, border),
            StrokeKind::Inside,
        );
        theme::focus_ring(ui, seg, 9.0, &resp);

        probe.push_panel(seg);
        let d_center = pos2(seg.left() + 20.0, seg.center().y);
        let d_col = if chosen { theme::GOLD } else { theme::MUTED };
        graph::paint_diamond(
            ui,
            d_center,
            11.5,
            if chosen { theme::GOLD } else { theme::FIELD_BG },
            Stroke::new(1.4, d_col),
        );
        theme::paint_icon(
            ui,
            &mut s.assets,
            d_center,
            13.0,
            id,
            true,
            if chosen { theme::DARK_GLYPH } else { d_col },
        );

        let text_x = seg.left() + 38.0;
        theme::paint_text(
            ui,
            probe,
            pos2(text_x, seg.top() + seg.height() * 0.34),
            Align2::LEFT_CENTER,
            *label,
            theme::font_bold(if seg.width() < 155.0 { 12.0 } else { 13.5 }),
            if chosen { theme::GOLD } else { theme::TEXT },
        );
        let sub = match (*is_ally, chosen) {
            (true, true) => "Protector · kept",
            (true, false) => "Protector · lost",
            (false, true) => "Digger · kept",
            (false, false) => "Digger · lost",
        };
        theme::paint_text(
            ui,
            probe,
            pos2(text_x, seg.top() + seg.height() * 0.72),
            Align2::LEFT_CENTER,
            sub,
            theme::font_regular(if seg.width() < 158.0 { 9.5 } else { 11.0 }),
            if chosen {
                theme::BATTLE_MINT
            } else {
                theme::MUTED
            },
        );
        probe.pop_panel();

        if resp.clicked() && s.run.ally != *is_ally {
            let prev_non_empty = !s.run.current_draft().edges.is_empty();
            let prev_name = rules::display_name(&s.run.current_draft().trigger);
            s.undo.push(s.run.clone());
            s.run.ally = *is_ally;
            s.clear_fusion_ephemeral();
            if prev_non_empty {
                s.message = Some((format!("{prev_name} draft kept"), false));
            }
        }
    }
}

fn paint_inventory(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    inv_r: Rect,
    stock: &[&str],
) -> (Option<String>, Option<String>) {
    let is_dragging_from_board = s
        .drag
        .as_ref()
        .is_some_and(|d| d.active && d.from_board_idx.is_some());
    theme::panel(
        ui,
        inv_r,
        theme::PANEL,
        if is_dragging_from_board {
            theme::GOLD
        } else {
            theme::BORDER
        },
        10.0,
    );
    probe.push_panel(inv_r);
    let placed_count = STUDY_ABILITIES.len() - stock.len();
    // Collapsed phone bar when all five abilities are placed: single compact line so the graph gets the height.
    if stock.is_empty() && inv_r.height() < 36.0 {
        theme::paint_text(
            ui,
            probe,
            pos2(inv_r.left() + 10.0, inv_r.center().y),
            Align2::LEFT_CENTER,
            "Inventory",
            theme::font_bold(11.0),
            theme::MUTED,
        );
        theme::paint_text(
            ui,
            probe,
            pos2(inv_r.right() - 10.0, inv_r.center().y),
            Align2::RIGHT_CENTER,
            format!("{placed_count} / {} placed", STUDY_ABILITIES.len()),
            theme::font_bold(11.0),
            theme::BATTLE_MINT,
        );
        probe.pop_panel();
        return (None, None);
    }

    let inv_hdr_y = inv_r.top() + if inv_r.height() < 84.0 { 8.0 } else { 10.0 };
    theme::paint_text(
        ui,
        probe,
        pos2(inv_r.left() + 10.0, inv_hdr_y),
        Align2::LEFT_CENTER,
        "Inventory",
        theme::font_bold(if inv_r.height() < 84.0 { 10.5 } else { 11.5 }),
        theme::MUTED,
    );
    theme::paint_text(
        ui,
        probe,
        pos2(inv_r.right() - 10.0, inv_hdr_y),
        Align2::RIGHT_CENTER,
        format!("{placed_count} / {} placed", STUDY_ABILITIES.len()),
        theme::font_regular(if inv_r.height() < 84.0 { 10.5 } else { 11.5 }),
        theme::MUTED,
    );

    if stock.is_empty() {
        theme::paint_text(
            ui,
            probe,
            pos2(
                inv_r.center().x,
                inv_r.top() + (inv_r.height() + 16.0) * 0.5,
            ),
            Align2::CENTER_CENTER,
            "All five abilities placed",
            theme::font_bold(13.5),
            theme::BATTLE_MINT,
        );
        probe.pop_panel();
        return (None, None);
    }

    let inner = Rect::from_min_max(
        pos2(
            inv_r.left() + 4.0,
            inv_r.top() + if inv_r.height() < 84.0 { 16.5 } else { 19.0 },
        ),
        pos2(inv_r.right() - 4.0, inv_r.bottom() - 2.0),
    );
    let gap = if stock.len() >= 5 && inner.width() < 340.0 {
        2.0
    } else {
        5.0
    };
    let item_w = ((inner.width() - gap * (stock.len() - 1) as f32) / stock.len() as f32).min(90.0);
    let total_w = item_w * stock.len() as f32 + gap * (stock.len() - 1) as f32;
    let start_x = inner.center().x - total_w * 0.5;
    let mut hovered_key: Option<String> = None;
    let mut keyboard_picked: Option<String> = None;
    let key_activate = ui
        .ctx()
        .input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));

    for (i, &key) in stock.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(start_x + i as f32 * (item_w + gap), inner.top()),
            vec2(item_w, inner.height()),
        );
        let id = format!("item-{key}");
        let resp = theme::hit(ui, probe, &id, r, Sense::click_and_drag());
        let selected = s.picked.as_deref() == Some(key);
        let active_preview = selected || resp.hovered() || resp.has_focus();
        if resp.hovered() || resp.has_focus() {
            hovered_key = Some(key.to_string());
        }
        let col = theme::key_color(key);
        if selected || resp.hovered() || resp.has_focus() {
            ui.painter().rect(
                r,
                CornerRadius::same(8),
                if selected {
                    Color32::from_rgb(27, 36, 52)
                } else {
                    theme::SURFACE
                },
                Stroke::new(if selected { 1.5 } else { 1.0 }, col),
                StrokeKind::Inside,
            );
        }
        theme::focus_ring(ui, r, 8.0, &resp);

        probe.push_panel(r);
        // Layout vertically with explicit clearance so neither circles nor ↓ ticks ever collide with the name.
        let circle_r = if r.height() < 64.0 {
            11.0
        } else if r.height() < 68.0 {
            11.5
        } else if r.height() < 78.0 {
            13.0
        } else if r.height() < 88.0 {
            14.5
        } else {
            17.0
        };
        let top_tick_room = if r.height() < 64.0 {
            9.5
        } else if r.height() < 68.0 {
            10.5
        } else {
            12.0
        };
        let center = pos2(r.center().x, r.top() + top_tick_room + circle_r);
        ui.painter()
            .circle(center, circle_r, theme::FIELD_BG, Stroke::new(1.5, col));
        probe.record_circle(key, center, circle_r);
        theme::paint_icon(
            ui,
            &mut s.assets,
            center,
            circle_r * 1.25,
            key,
            circle_r < 17.0,
            col,
        );

        // Direction ticks around circle on hover, focus, or selection (clear of circle & name)
        if active_preview {
            let tick_dist = circle_r
                + if r.height() < 64.0 {
                    5.5
                } else if r.height() < 68.0 {
                    6.0
                } else {
                    7.0
                };
            for port in rules::outputs_of(key) {
                let (dx, dy) = rules::dir_delta(port.dir);
                let tick_pos = center + vec2(dx as f32 * tick_dist, dy as f32 * tick_dist);
                theme::paint_text(
                    ui,
                    probe,
                    tick_pos,
                    Align2::CENTER_CENTER,
                    rules::dir_arrow(port.dir),
                    theme::font_bold(if r.height() < 68.0 { 8.5 } else { 9.5 }),
                    col,
                );
            }
        }

        let amt = s.f.amount_for_key(key, s.run.bought, false);
        let label = format!("{} {amt}", rules::display_name(key));
        let label_y = (center.y
            + circle_r
            + if r.height() < 64.0 {
                18.5
            } else if r.height() < 68.0 {
                19.5
            } else {
                22.0
            })
        .min(r.bottom() - 6.0);
        let font_sz = if item_w < 64.0 {
            9.5
        } else if item_w < 74.0 {
            11.0
        } else {
            12.0
        };
        theme::paint_text(
            ui,
            probe,
            pos2(r.center().x, label_y),
            Align2::CENTER_CENTER,
            label,
            theme::font_regular(font_sz),
            if selected { col } else { theme::TEXT },
        );
        probe.pop_panel();

        if resp.clicked() {
            s.selected_node = None;
            s.message = None;
            if selected {
                s.picked = None;
            } else {
                s.picked = Some(key.to_string());
                if key_activate || resp.has_focus() {
                    keyboard_picked = Some(key.to_string());
                }
            }
        }
        if resp.drag_started()
            && let Some(ptr) = resp.interact_pointer_pos()
        {
            let is_touch = ui.ctx().input(|i| i.any_touches());
            s.drag = Some(DragState {
                key: key.to_string(),
                from_board_idx: None,
                start_pos: ptr,
                current_pos: ptr,
                active: false,
                is_touch,
            });
        }
    }
    probe.pop_panel();
    (hovered_key, keyboard_picked)
}

#[allow(clippy::too_many_arguments)]
fn paint_message_band(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    r: Rect,
    hovered_item: Option<&str>,
    hovered_node: Option<&str>,
    hovered_pill: Option<&str>,
    stock: &[&str],
    wide: bool,
) {
    let is_error = s.message.as_ref().is_some_and(|(_, err)| *err);
    theme::panel(
        ui,
        r,
        theme::FIELD_BG,
        if is_error {
            theme::BATTLE_GOLD
        } else {
            theme::BORDER
        },
        9.0,
    );
    probe.push_panel(r);

    let pad = if !wide && r.width() < 340.0 { 5.0 } else { 8.0 };
    let mut text_max_w = r.width() - pad * 2.0;
    let mut top_section_bottom = r.top() + pad;

    if let Some(sel_key) = s.selected_node.clone() {
        let sel_idx = s.run.current_draft().index_of_key(&sel_key).unwrap_or(0);
        let branch_n = s.run.current_draft().branch_count(sel_idx);
        let ret_label = if branch_n > 1 {
            format!("Return branch · {branch_n}")
        } else {
            "Return".into()
        };
        let btn_w = if branch_n > 1 {
            if wide {
                148.0
            } else if r.width() < 340.0 {
                122.0
            } else {
                144.0
            }
        } else if !wide && r.width() < 340.0 {
            68.0
        } else {
            74.0
        };
        let btn_h = 44.0f32.min(r.height() - 10.0);
        let btn_y = if wide {
            r.top() + 8.0
        } else {
            r.center().y - btn_h * 0.5
        };
        let btn_r = Rect::from_min_size(pos2(r.right() - btn_w - 5.0, btn_y), vec2(btn_w, btn_h));
        text_max_w = (btn_r.left() - r.left() - pad - 5.0).max(80.0);
        if theme::button(
            ui,
            probe,
            btn_r,
            "return",
            &ret_label,
            theme::BATTLE_INK,
            true,
            false,
        ) && sel_idx > 0
        {
            let before = s.run.current_draft().edges.len();
            let next = s.run.current_draft().remove_branch(sel_idx);
            let removed = before.saturating_sub(next.edges.len());
            s.undo.push(s.run.clone());
            *s.run.current_draft_mut() = next;
            s.selected_node = None;
            s.message = Some((format!("Returned {removed} to inventory."), false));
        }
        top_section_bottom = btn_r.bottom();
    }

    let format_preview = |key: &str, with_amt: bool, placed_idx: Option<usize>| -> String {
        let amt = if with_amt {
            s.f.amount_for_key(key, s.run.bought, false)
        } else {
            0
        };
        let head = if amt > 0 {
            format!("{} {amt}", rules::display_name(key))
        } else {
            rules::display_name(key).to_string()
        };
        let eff = rules::effect_sentence(key);
        let outs = if let Some(idx) = placed_idx {
            read::output_lines_for_placed(s.run.current_draft(), idx, key)
        } else {
            read::output_lines(key)
        };
        if eff.is_empty() {
            format!("{head}:\n{}", outs.join("\n"))
        } else {
            format!("{head} — {eff}\n{}", outs.join("\n"))
        }
    };

    let (body, color) = if let Some((msg, err)) = &s.message {
        (
            msg.clone(),
            if *err {
                theme::BATTLE_GOLD
            } else {
                theme::TEXT
            },
        )
    } else if let Some(pill_desc) = hovered_pill {
        (pill_desc.to_string(), theme::GOLD)
    } else if let Some(ref sel_key) = s.selected_node {
        let idx = s.run.current_draft().index_of_key(sel_key);
        (
            format_preview(sel_key, true, idx),
            theme::key_color(sel_key),
        )
    } else if let Some(ref picked_key) = s.picked {
        (format_preview(picked_key, true, None), theme::TEXT)
    } else if stock.is_empty() {
        (
            "All five placed. Tap a circle to inspect or return, or Fuse.".into(),
            theme::BATTLE_MINT,
        )
    } else if let Some(preview_key) = hovered_item.or(hovered_node) {
        let idx = hovered_node.and_then(|k| s.run.current_draft().index_of_key(k));
        (format_preview(preview_key, true, idx), theme::TEXT)
    } else {
        (
            "Drag a circle to a bright +, or tap both. Tap a placed circle to inspect.".into(),
            theme::MUTED,
        )
    };

    let msg_top_pad = if !wide && r.width() < 340.0 { 3.0 } else { 5.0 };
    let mut msg_font_size = if !wide && r.width() < 340.0 {
        9.5
    } else if !wide {
        10.5
    } else {
        11.5
    };
    let avail_msg_h = (r.bottom() - r.top() - msg_top_pad - 3.0).max(24.0);
    if !wide {
        while msg_font_size > 8.5 {
            let h = ui
                .fonts_mut(|f| {
                    f.layout(
                        body.clone(),
                        theme::font_regular(msg_font_size),
                        color,
                        text_max_w.max(40.0),
                    )
                })
                .size()
                .y;
            if h <= avail_msg_h {
                break;
            }
            msg_font_size = (msg_font_size - 0.5).max(8.5);
        }
    }
    let msg_rect = theme::paint_wrapped(
        ui,
        probe,
        pos2(r.left() + pad, r.top() + msg_top_pad),
        text_max_w,
        body,
        theme::font_regular(msg_font_size),
        color,
    );

    // Desktop: live generated `read.rs` breadth-first build text below status/inspect!
    if wide {
        let div_y = msg_rect.bottom().max(top_section_bottom) + 6.0;
        let rem_h = r.bottom() - div_y - 8.0;
        if rem_h > 36.0 {
            ui.painter().line_segment(
                [pos2(r.left() + pad, div_y), pos2(r.right() - pad, div_y)],
                Stroke::new(1.0, theme::DIVIDER),
            );
            let live_g = s.run.graph(&s.f);
            let lines = read::describe_lines(&live_g, false);
            let read_w = r.width() - pad * 2.0;
            let mut rf = theme::font_regular(11.5);
            if theme::measure_read_lines(ui, read_w, &lines, &rf) > rem_h {
                rf = theme::font_regular(10.5);
            }
            if theme::measure_read_lines(ui, read_w, &lines, &rf) <= rem_h + 2.0 {
                theme::paint_read_lines(
                    ui,
                    probe,
                    pos2(r.left() + pad, div_y + 5.0),
                    read_w,
                    &lines,
                    rf,
                    theme::TEXT,
                );
            }
        }
    }
    probe.pop_panel();
}

fn paint_action_bars(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    act_r: Rect,
    conf_r: Rect,
    stock: &[&str],
) {
    let gap = 6.0;
    let bw = (act_r.width() - gap * 3.0) / 4.0;
    let btn = |i: usize| {
        Rect::from_min_size(
            pos2(act_r.left() + i as f32 * (bw + gap), act_r.top()),
            vec2(bw, act_r.height()),
        )
    };
    if theme::button(
        ui,
        probe,
        btn(0),
        "cancel",
        "Cancel",
        theme::TEXT,
        true,
        false,
    ) {
        s.run.cancel_fusion(&s.f);
        s.undo.clear();
        s.clear_fusion_ephemeral();
    }
    if theme::button(
        ui,
        probe,
        btn(1),
        "undo",
        "Undo",
        theme::TEXT,
        !s.undo.is_empty(),
        false,
    ) && let Some(prev) = s.undo.pop()
    {
        s.run = prev;
        s.clear_fusion_ephemeral();
    }
    let has_placed = !s.run.current_draft().edges.is_empty();
    if theme::button(
        ui,
        probe,
        btn(2),
        "clear",
        "Clear",
        theme::TEXT,
        has_placed,
        false,
    ) {
        s.undo.push(s.run.clone());
        let trigger = s.run.current_draft().trigger.clone();
        *s.run.current_draft_mut() = Draft::empty(&trigger);
        s.clear_fusion_ephemeral();
    }
    if theme::button(
        ui,
        probe,
        btn(3),
        "read-build",
        "Read",
        theme::TEXT,
        true,
        false,
    ) {
        s.read_open = true;
    }

    let complete = stock.is_empty();
    let keep_name = rules::display_name(&s.run.current_draft().trigger);
    let confirm_label = if complete {
        format!("Fuse · keeps {keep_name}")
    } else {
        format!("Fuse · {} left to place", stock.len())
    };
    if theme::button(
        ui,
        probe,
        conf_r,
        "confirm",
        &confirm_label,
        theme::BATTLE_MINT,
        complete,
        complete,
    ) {
        s.run.confirm();
        s.undo.clear();
        s.clear_fusion_ephemeral();
    }
}

fn paint_drag_ghost(ui: &Ui, s: &mut Session, d: &DragState, snap_pos: Option<Pos2>) {
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Order::Tooltip, Id::new("fusion-drag-ghost")));
    let pos = snap_pos.unwrap_or_else(|| {
        let offset = if d.is_touch {
            vec2(0.0, -36.0)
        } else {
            vec2(0.0, -14.0)
        };
        d.current_pos + offset
    });
    let col = theme::key_color(&d.key);
    if snap_pos.is_some() {
        painter.circle_filled(pos, 26.0, theme::with_alpha(col, 0.22));
    }
    painter.circle(
        pos,
        22.0,
        Color32::from_rgba_unmultiplied(15, 24, 38, 235),
        Stroke::new(2.2, col),
    );
    if let Some(tex) = s.assets.icon_texture(ui.ctx(), &d.key, false) {
        painter.image(
            tex.id(),
            Rect::from_center_size(pos, Vec2::splat(26.0)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            col,
        );
    }
}

fn show_read_overlay(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    theme::panel(ui, bounds, theme::PANEL, theme::BORDER, 12.0);
    probe.push_panel(bounds);
    let pad = 12.0;
    theme::paint_text(
        ui,
        probe,
        pos2(bounds.left() + pad, bounds.top() + 26.0),
        Align2::LEFT_CENTER,
        "Read this build",
        theme::font_bold(16.0),
        theme::GOLD,
    );
    let close_r = Rect::from_min_size(
        pos2(bounds.right() - pad - 82.0, bounds.top() + 6.0),
        vec2(82.0, 44.0),
    );
    if theme::button(
        ui,
        probe,
        close_r,
        "close-read",
        "Close",
        theme::TEXT,
        true,
        false,
    ) {
        s.read_open = false;
    }
    let g = s.run.graph(&s.f);
    let lines = read::describe_lines_with_effects(&g, false);
    let max_w = bounds.width() - pad * 2.0;
    let avail_h = (bounds.bottom() - (bounds.top() + 58.0) - pad).max(80.0);
    let mut font_sz = if bounds.width() < 340.0 { 11.0 } else { 12.5 };
    while font_sz > 9.5 {
        if theme::measure_read_lines(ui, max_w, &lines, &theme::font_regular(font_sz)) <= avail_h {
            break;
        }
        font_sz -= 0.5;
    }
    theme::paint_read_lines(
        ui,
        probe,
        pos2(bounds.left() + pad, bounds.top() + 58.0),
        max_w,
        &lines,
        theme::font_regular(font_sz),
        theme::TEXT,
    );
    probe.pop_panel();
}

/// Fusion result screen (`Screen::Ready`): full-size captioned graph at every width,
/// plus Support full compact build and Front ally Shield 3 + separate Thorns 3 fragments.
pub fn show_ready(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    let g = s.run.graph(&s.f);
    let can_fight = s.run.matches_recorded(&s.f);
    let shield_after_grant: Option<Graph> = rules::branch_by_key(&g, "shield", true);
    // Check if Shield has an `Up` child (e.g. Thorns granted on Shield's grant output).
    let granted_branch: Option<Graph> = g
        .nodes
        .iter()
        .find(|n| n.key == "shield")
        .and_then(|sh| {
            g.nodes
                .iter()
                .find(|c| c.parent == Some((sh.id, Direction::Up)))
        })
        .and_then(|child| rules::branch_by_key(&g, &child.key, false));
    let wide = bounds.width() >= 720.0;

    if wide {
        let gap = 14.0;
        let left_w = bounds.width() * 0.56;
        let left = Rect::from_min_size(bounds.min, vec2(left_w, bounds.height()));
        let right = Rect::from_min_max(pos2(left.right() + gap, bounds.top()), bounds.max);

        theme::panel(ui, left, theme::FIELD_BG, theme::BORDER, 10.0);
        probe.push_panel(left);
        theme::paint_text(
            ui,
            probe,
            pos2(left.left() + 14.0, left.top() + 22.0),
            Align2::LEFT_CENTER,
            "Fusion complete",
            theme::font_bold(17.0),
            theme::GOLD,
        );
        theme::paint_text(
            ui,
            probe,
            pos2(left.right() - 14.0, left.top() + 22.0),
            Align2::RIGHT_CENTER,
            format!(
                "{} · {}",
                rules::display_name(&g.nodes[0].key),
                if s.run.ally {
                    "Protector · 2/3"
                } else {
                    "Digger · 1/5"
                }
            ),
            theme::font_regular(13.0),
            theme::TEXT,
        );
        let graph_area = Rect::from_min_max(
            pos2(left.left() + 10.0, left.top() + 42.0),
            pos2(left.right() - 10.0, left.bottom() - 10.0),
        );
        let spec = GraphSpec::full(&g);
        graph::paint_graph(ui, probe, &mut s.assets, graph_area, &spec);
        probe.pop_panel();

        let preview_h = (right.height() - 118.0).max(200.0);
        let preview_r = Rect::from_min_size(right.min, vec2(right.width(), preview_h));
        paint_ready_unit_previews(
            ui,
            s,
            probe,
            preview_r,
            &g,
            shield_after_grant.as_ref(),
            granted_branch.as_ref(),
        );

        let msg_y = preview_r.bottom() + 14.0;
        let msg = if can_fight {
            "All five abilities placed. Triple spent."
        } else {
            "Only one build has a recorded fight so far."
        };
        probe.push_panel(right);
        theme::paint_wrapped(
            ui,
            probe,
            pos2(right.left() + 4.0, msg_y),
            right.width() - 8.0,
            msg,
            theme::font_regular(13.5),
            if can_fight {
                theme::BATTLE_MINT
            } else {
                theme::GOLD
            },
        );
        probe.pop_panel();

        let btn_y = right.bottom() - 48.0;
        if can_fight {
            let fight_r = Rect::from_min_size(pos2(right.left(), btn_y), vec2(right.width(), 48.0));
            if theme::button(
                ui,
                probe,
                fight_r,
                "fight",
                "Fight",
                theme::GOLD,
                true,
                true,
            ) {
                s.play(false);
            }
        } else {
            let half = (right.width() - 8.0) * 0.5;
            let edit_r = Rect::from_min_size(pos2(right.left(), btn_y), vec2(half, 48.0));
            let use_r = Rect::from_min_size(pos2(edit_r.right() + 8.0, btn_y), vec2(half, 48.0));
            if theme::button(
                ui,
                probe,
                edit_r,
                "edit-again",
                "Edit again",
                theme::TEXT,
                true,
                false,
            ) {
                s.run.edit_again();
            }
            if theme::button(
                ui,
                probe,
                use_r,
                "use-recorded",
                "Use that build",
                theme::GOLD,
                true,
                true,
            ) {
                s.run.use_recorded_build(&s.f);
            }
        }
    } else {
        let tight = bounds.height() < 540.0;
        probe.push_panel(bounds);
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, bounds.top() + 12.0),
            Align2::CENTER_CENTER,
            format!("Fusion complete · {}", rules::display_name(&g.nodes[0].key)),
            theme::font_bold(14.5),
            theme::GOLD,
        );
        probe.pop_panel();

        let btn_r = Rect::from_min_size(
            pos2(bounds.left(), bounds.bottom() - 46.0),
            vec2(bounds.width(), 46.0),
        );
        let msg_h = if can_fight { 20.0 } else { 30.0 };
        let msg_top = btn_r.top() - msg_h - 4.0;
        let compact_h = if tight { 164.0 } else { 184.0 };
        let compact_r = Rect::from_min_size(
            pos2(bounds.left(), msg_top - compact_h - 6.0),
            vec2(bounds.width(), compact_h),
        );
        let full_r = Rect::from_min_max(
            pos2(bounds.left(), bounds.top() + 26.0),
            pos2(bounds.right(), compact_r.top() - 6.0),
        );
        theme::panel(ui, full_r, theme::FIELD_BG, theme::BORDER, 10.0);
        probe.push_panel(full_r);
        // Full-size captioned graph even at 320px!
        let spec = GraphSpec::full(&g);
        graph::paint_graph(ui, probe, &mut s.assets, full_r.shrink(4.0), &spec);
        probe.pop_panel();

        paint_ready_unit_previews(
            ui,
            s,
            probe,
            compact_r,
            &g,
            shield_after_grant.as_ref(),
            granted_branch.as_ref(),
        );

        let msg = if can_fight {
            "All five placed. Triple spent."
        } else {
            "Only one build has a recorded fight so far."
        };
        probe.push_panel(bounds);
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, msg_top + msg_h * 0.5),
            Align2::CENTER_CENTER,
            msg,
            theme::font_regular(12.0),
            if can_fight {
                theme::BATTLE_MINT
            } else {
                theme::GOLD
            },
        );
        probe.pop_panel();

        if can_fight {
            if theme::button(ui, probe, btn_r, "fight", "Fight", theme::GOLD, true, true) {
                s.play(false);
            }
        } else {
            let half = (btn_r.width() - 8.0) * 0.5;
            let edit_r = Rect::from_min_size(btn_r.min, vec2(half, btn_r.height()));
            let use_r = Rect::from_min_size(
                pos2(edit_r.right() + 8.0, btn_r.top()),
                vec2(half, btn_r.height()),
            );
            if theme::button(
                ui,
                probe,
                edit_r,
                "edit-again",
                "Edit again",
                theme::TEXT,
                true,
                false,
            ) {
                s.run.edit_again();
            }
            if theme::button(
                ui,
                probe,
                use_r,
                "use-recorded",
                "Use that build",
                theme::GOLD,
                true,
                true,
            ) {
                s.run.use_recorded_build(&s.f);
            }
        }
    }
}

fn paint_ready_unit_previews(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    full_graph: &Graph,
    shield_after_grant: Option<&Graph>,
    granted_branch: Option<&Graph>,
) {
    let gap = 8.0;
    let half_w = (area.width() - gap) * 0.5;
    let left = Rect::from_min_size(area.min, vec2(half_w, area.height()));
    let right = Rect::from_min_size(
        pos2(left.right() + gap, area.top()),
        vec2(half_w, area.height()),
    );

    // Left: Support with full compact build + caption directly under graph
    theme::panel(ui, left, theme::PANEL, theme::BORDER, 10.0);
    probe.push_panel(left);
    theme::paint_text(
        ui,
        probe,
        pos2(left.center().x, left.top() + 10.0),
        Align2::CENTER_CENTER,
        if s.run.ally { "Protector" } else { "Digger" },
        theme::font_bold(12.5),
        theme::MUTED,
    );
    let nat = graph::compact_natural_size(full_graph);
    let lg_h = nat.y.min((left.height() - 44.0).max(52.0));
    let lg = Rect::from_min_size(
        pos2(left.left() + 4.0, left.top() + 26.0),
        vec2(left.width() - 8.0, lg_h),
    );
    let layout = graph::paint_graph(
        ui,
        probe,
        &mut s.assets,
        lg,
        &GraphSpec::compact(full_graph),
    );
    theme::paint_text(
        ui,
        probe,
        pos2(
            left.center().x,
            (layout.visual_bounds.bottom() + 10.0).min(left.bottom() - 9.0),
        ),
        Align2::CENTER_CENTER,
        rules::display_name(&full_graph.nodes[0].key),
        theme::font_regular(12.0),
        theme::GOLD,
    );
    probe.pop_panel();

    // Right: Front ally after grant (explicitly captioned "Grants on Ally Hurt" so fragments
    // do not look like starting buffs).
    theme::panel(ui, right, theme::PANEL, theme::BORDER, 10.0);
    probe.push_panel(right);
    theme::paint_text(
        ui,
        probe,
        pos2(right.center().x, right.top() + 10.0),
        Align2::CENTER_CENTER,
        "Morbid",
        theme::font_bold(12.0),
        theme::MUTED,
    );
    let trigger_name = rules::display_name(&full_graph.nodes[0].key);
    theme::paint_text(
        ui,
        probe,
        pos2(right.center().x, right.top() + 26.0),
        Align2::CENTER_CENTER,
        format!("Grants on {trigger_name}"),
        theme::font_regular(if right.width() < 155.0 { 10.0 } else { 11.0 }),
        theme::GOLD,
    );
    let mut y = right.top() + 36.0;
    if let Some(frag) = shield_after_grant {
        let mut spec = GraphSpec::compact(frag);
        spec.status_root = true;
        let reserve_below = if granted_branch.is_some() { 44.0 } else { 0.0 };
        let sh_nat = graph::compact_natural_size(frag);
        let sh_h = sh_nat
            .y
            .min((right.bottom() - y - reserve_below - 20.0).max(44.0));
        let rg = Rect::from_min_size(pos2(right.left() + 4.0, y), vec2(right.width() - 8.0, sh_h));
        let sh_layout = graph::paint_graph(ui, probe, &mut s.assets, rg, &spec);
        let cap_y =
            (sh_layout.visual_bounds.bottom() + 9.0).min(right.bottom() - reserve_below - 8.0);
        let cap_r = theme::paint_text(
            ui,
            probe,
            pos2(right.center().x, cap_y),
            Align2::CENTER_CENTER,
            format!("Shield {}", frag.nodes[0].amount),
            theme::font_regular(11.5),
            theme::key_ink("shield"),
        );
        y = cap_r.bottom() + 6.0;

        if let Some(granted) = granted_branch {
            let mut gspec = GraphSpec::compact(granted);
            gspec.status_root = true;
            let g_h = (right.bottom() - y - 16.0).clamp(24.0, 32.0);
            let gr =
                Rect::from_min_size(pos2(right.left() + 4.0, y), vec2(right.width() - 8.0, g_h));
            let gl = graph::paint_graph(ui, probe, &mut s.assets, gr, &gspec);
            let root_k = &granted.nodes[0].key;
            let amt = granted.nodes[0].amount.max(1);
            theme::paint_text(
                ui,
                probe,
                pos2(
                    right.center().x,
                    (gl.visual_bounds.bottom() + 9.0).min(right.bottom() - 8.0),
                ),
                Align2::CENTER_CENTER,
                format!("{} {amt}", rules::display_name(root_k)),
                theme::font_regular(11.5),
                theme::key_color(root_k),
            );
        }
    } else {
        theme::paint_text(
            ui,
            probe,
            right.center(),
            Align2::CENTER_CENTER,
            "No Shield branch",
            theme::font_regular(12.0),
            theme::MUTED,
        );
    }
    probe.pop_panel();
}

fn paint_dot_grid(ui: &Ui, r: Rect) {
    let painter = ui.painter();
    let dot_col = Color32::from_rgb(42, 52, 70);
    let mut y = r.top() + 16.0;
    while y < r.bottom() - 8.0 {
        let mut x = r.left() + 16.0;
        while x < r.right() - 8.0 {
            painter.circle_filled(pos2(x, y), 0.9, dot_col);
            x += 20.0;
        }
        y += 20.0;
    }
}

fn dist_to_rect(p: Pos2, r: Rect) -> f32 {
    let cx = p.x.clamp(r.left(), r.right());
    let cy = p.y.clamp(r.top(), r.bottom());
    (p - pos2(cx, cy)).length()
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

fn trim_non_overlapping(mut a: Rect, b: Rect) -> Rect {
    let dx = b.center().x - a.center().x;
    let dy = b.center().y - a.center().y;
    if dx.abs() >= dy.abs() {
        if dx > 0.0 {
            a.max.x = a.max.x.min(b.min.x - 1.0);
        } else {
            a.min.x = a.min.x.max(b.max.x + 1.0);
        }
    } else if dy > 0.0 {
        a.max.y = a.max.y.min(b.min.y - 1.0);
    } else {
        a.min.y = a.min.y.max(b.max.y + 1.0);
    }
    a
}
