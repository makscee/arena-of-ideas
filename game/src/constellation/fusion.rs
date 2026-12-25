//! Fusion editor and Fusion result (`Screen::Ready`) screens.
use super::graph::{self, GraphSpec};
use super::read;
use super::rules::{self, Draft, STUDY_ABILITIES};
use super::theme::{self, Probe};
use super::{DragState, Session};
use arena_core::constellation::{Direction, Graph};
use bevy_egui::egui::{
    Align2, Color32, CornerRadius, Id, LayerId, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};

pub fn show_fusion(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    // Cancel drag on window blur or pointer cancel.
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
        let board_w = (bounds.width() * 0.59).round();
        let board_r = Rect::from_min_size(bounds.min, vec2(board_w, bounds.height()));
        let side_r = Rect::from_min_max(pos2(board_r.right() + gap, bounds.top()), bounds.max);
        paint_fusion_layout(ui, s, probe, board_r, side_r, true);
    } else {
        let tight = bounds.height() < 540.0;
        let trig_h = if tight { 44.0 } else { 52.0 };
        let msg_h = if tight { 44.0 } else { 56.0 };
        let inv_h = if tight { 72.0 } else { 88.0 };
        let act_h = 44.0;
        let conf_h = 44.0;
        let gaps = if tight { 4.0 } else { 7.0 };
        let fixed_h = trig_h + msg_h + inv_h + act_h + conf_h + gaps * 5.0;
        let board_h = (bounds.height() - fixed_h).max(196.0);

        let trig_r = Rect::from_min_size(bounds.min, vec2(bounds.width(), trig_h));
        let board_r = Rect::from_min_size(
            pos2(bounds.left(), trig_r.bottom() + gaps),
            vec2(bounds.width(), board_h),
        );
        let msg_r = Rect::from_min_size(
            pos2(bounds.left(), board_r.bottom() + gaps),
            vec2(bounds.width(), msg_h),
        );
        let inv_r = Rect::from_min_size(
            pos2(bounds.left(), msg_r.bottom() + gaps),
            vec2(bounds.width(), inv_h),
        );
        let act_r = Rect::from_min_size(
            pos2(bounds.left(), inv_r.bottom() + gaps),
            vec2(bounds.width(), act_h),
        );
        let conf_r = Rect::from_min_size(
            pos2(bounds.left(), act_r.bottom() + gaps),
            vec2(bounds.width(), conf_h),
        );
        paint_fusion_parts(ui, s, probe, trig_r, board_r, msg_r, inv_r, act_r, conf_r);
    }
}

fn paint_fusion_layout(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    board_r: Rect,
    side_r: Rect,
    _wide: bool,
) {
    let gap = 10.0;
    let trig_r = Rect::from_min_size(side_r.min, vec2(side_r.width(), 56.0));
    let conf_r = Rect::from_min_size(
        pos2(side_r.left(), side_r.bottom() - 48.0),
        vec2(side_r.width(), 48.0),
    );
    let act_r = Rect::from_min_size(
        pos2(side_r.left(), conf_r.top() - gap - 44.0),
        vec2(side_r.width(), 44.0),
    );
    let inv_h = 114.0;
    let inv_r = Rect::from_min_size(
        pos2(side_r.left(), act_r.top() - gap - inv_h),
        vec2(side_r.width(), inv_h),
    );
    let msg_r = Rect::from_min_max(
        pos2(side_r.left(), trig_r.bottom() + gap),
        pos2(side_r.right(), inv_r.top() - gap),
    );
    paint_fusion_parts(ui, s, probe, trig_r, board_r, msg_r, inv_r, act_r, conf_r);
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
) {
    // 1. Trigger choice segments (`strike` and `wound`)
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

    // 3. Paint board background + dot grid + unified graph painter
    theme::panel(ui, board_r, theme::BOARD_BG, theme::BORDER, 10.0);
    paint_dot_grid(ui, board_r);

    let mut extra_cells = Vec::new();
    for slot in &open_slots {
        let p = &placed_nodes[slot.parent];
        let (dx, dy) = rules::dir_delta(slot.dir);
        extra_cells.push((p.x as f32 + dx as f32 * 0.72, p.y as f32 + dy as f32 * 0.72));
    }
    let mut spec = GraphSpec::full(&view_graph);
    spec.edge_captions = false;
    spec.extra_cells = extra_cells;
    let layout = graph::paint_graph(ui, probe, &mut s.assets, board_r.shrink(8.0), &spec);

    // Determine currently active ability being placed (either dragged or picked)
    let active_key: Option<String> = s
        .drag
        .as_ref()
        .filter(|d| d.active)
        .map(|d| d.key.clone())
        .or_else(|| s.picked.clone());

    // Precompute open pill rects + legality
    struct PillInfo {
        slot_id: String,
        parent: usize,
        dir: Direction,
        parent_key: String,
        rect: Rect,
        legal: bool,
        reason: Option<String>,
    }
    let pill_h = (layout.step.y * 0.48).clamp(32.0, 40.0);
    let node_hit_half = layout.radius.clamp(16.0, 22.0);
    let mut pills: Vec<PillInfo> = Vec::with_capacity(open_slots.len());
    for slot in &open_slots {
        let p_node = &placed_nodes[slot.parent];
        let p_pos = layout.grid_to_screen(p_node.x as f32, p_node.y as f32);
        let (dx, dy) = rules::dir_delta(slot.dir);
        let (l1, l2) = rules::pill_caption(&slot.parent_key, slot.dir);
        let longest = if l2.is_empty() {
            l1.len()
        } else {
            (l1.len() + 2).max(l2.len())
        };
        let text_need = longest as f32 * 6.5 + 12.0;
        let pill_w = (layout.step.x * 0.68)
            .clamp(58.0, 86.0)
            .max(text_need.min(88.0));
        let cx = if dx != 0 {
            let off = (node_hit_half + pill_w * 0.5 + 3.0).max(layout.step.x * 0.52);
            p_pos.x + dx as f32 * off
        } else {
            p_pos.x
        };
        let cy = if dy < 0 {
            let off = (node_hit_half + pill_h * 0.5 + 3.0).max(layout.step.y * 0.52);
            p_pos.y - off
        } else if dy > 0 {
            let off = (node_hit_half + 17.0 + pill_h * 0.5 + 3.0).max(layout.step.y * 0.58);
            p_pos.y + off
        } else {
            p_pos.y
        };
        let mut r = Rect::from_center_size(pos2(cx, cy), vec2(pill_w, pill_h));
        // Clamp pill gently inside board_r so no text clips outside the board.
        if r.left() < board_r.left() + 2.0 {
            r = r.translate(vec2(board_r.left() + 2.0 - r.left(), 0.0));
        }
        if r.right() > board_r.right() - 2.0 {
            r = r.translate(vec2(board_r.right() - 2.0 - r.right(), 0.0));
        }
        if r.top() < board_r.top() + 2.0 {
            r = r.translate(vec2(0.0, board_r.top() + 2.0 - r.top()));
        }
        if r.bottom() > board_r.bottom() - 2.0 {
            r = r.translate(vec2(0.0, board_r.bottom() - 2.0 - r.bottom()));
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
            legal,
            reason,
        });
    }

    // Resolve any two pills that share the same empty cell (perpendicular parents)
    // by nudging them slightly back toward their own parent so interactive rects never overlap.
    for i in 0..pills.len() {
        for j in (i + 1)..pills.len() {
            if rects_overlap(pills[i].rect, pills[j].rect) {
                let (pi, pj) = (pills[i].parent, pills[j].parent);
                let pos_i =
                    layout.grid_to_screen(placed_nodes[pi].x as f32, placed_nodes[pi].y as f32);
                let pos_j =
                    layout.grid_to_screen(placed_nodes[pj].x as f32, placed_nodes[pj].y as f32);
                let vi = (pos_i - pills[i].rect.center()).normalized();
                let vj = (pos_j - pills[j].rect.center()).normalized();
                pills[i].rect = pills[i].rect.translate(vi * 6.0);
                pills[j].rect = pills[j].rect.translate(vj * 6.0);
            }
        }
    }

    // Update active drag pointer position and determine nearest legal pill within 40px.
    let mut drag_target_pill: Option<usize> = None;
    let mut drag_invalid_pill: Option<usize> = None;
    if let Some(ref mut d) = s.drag {
        if let Some(p) = ui.ctx().input(|i| i.pointer.interact_pos()) {
            d.current_pos = p;
            if !d.active && (p - d.start_pos).length() >= 6.0 {
                d.active = true;
                s.picked = Some(d.key.clone());
                s.selected_node = None;
            }
        }
        if d.active {
            let probe_pt = if d.is_touch {
                d.current_pos - vec2(0.0, 26.0)
            } else {
                d.current_pos
            };
            let mut best_dist = 40.0f32;
            for (idx, pill) in pills.iter().enumerate() {
                let dist = dist_to_rect(probe_pt, pill.rect);
                if pill.legal && dist <= best_dist {
                    best_dist = dist;
                    drag_target_pill = Some(idx);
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

    // 4. Paint blocked markers (`×`) cleanly clear of node labels
    for blk in &blocked_slots {
        let p_node = &placed_nodes[blk.parent];
        let p_pos = layout.grid_to_screen(p_node.x as f32, p_node.y as f32);
        let pos = match blk.dir {
            Direction::Down => p_pos + vec2(layout.radius * 0.78, layout.radius * 0.62),
            Direction::Up => p_pos + vec2(0.0, -(layout.radius + 9.0)),
            Direction::Right => p_pos + vec2(layout.radius + 10.0, 0.0),
            Direction::Left => p_pos + vec2(-(layout.radius + 10.0), 0.0),
        };
        let r = Rect::from_center_size(pos, vec2(14.0, 14.0));
        ui.painter().rect_filled(r, 4.0, theme::BOARD_BG);
        theme::paint_text(
            ui,
            probe,
            pos,
            Align2::CENTER_CENTER,
            "×",
            theme::font_bold(12.0),
            theme::MUTED,
        );
    }

    // 5. Paint interactive open output pills
    let mut clicked_pill: Option<usize> = None;
    for (idx, pill) in pills.iter().enumerate() {
        let resp = theme::hit(ui, probe, &pill.slot_id, pill.rect, Sense::click());
        let is_drag_over = drag_target_pill == Some(idx);
        let accent = active_key
            .as_deref()
            .map(theme::key_color)
            .unwrap_or(theme::LINE);
        let (fill, border_col, text_col, stroke_w) = if is_drag_over {
            (theme::HOVER_BG, accent, Color32::WHITE, 2.2)
        } else if active_key.is_some() {
            if pill.legal {
                (Color32::from_rgb(20, 30, 46), accent, theme::TEXT, 1.6)
            } else {
                // Dimmed but still >= 4.5:1 readable
                (theme::BOARD_BG, theme::BORDER, theme::DIM_TEXT, 1.0)
            }
        } else if resp.hovered() || resp.has_focus() {
            (theme::SURFACE, theme::GOLD, theme::TEXT, 1.4)
        } else {
            (
                theme::FIELD_BG,
                Color32::from_rgb(92, 110, 138),
                theme::TEXT,
                1.0,
            )
        };
        ui.painter().rect(
            pill.rect,
            CornerRadius::same(9),
            fill,
            Stroke::new(stroke_w, border_col),
            StrokeKind::Inside,
        );
        theme::focus_ring(ui, pill.rect, 9.0, &resp);

        let (line1, line2) = rules::pill_caption(&pill.parent_key, pill.dir);
        let plus_col = if pill.legal || is_drag_over {
            accent
        } else if active_key.is_some() {
            theme::DIM_TEXT
        } else {
            theme::MUTED
        };
        if line2.is_empty() {
            theme::paint_text(
                ui,
                probe,
                pos2(
                    pill.rect.center().x,
                    pill.rect.top() + pill.rect.height() * 0.32,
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
                theme::font_regular(if pill.rect.width() < 68.0 { 10.5 } else { 11.5 }),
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
                theme::font_regular(if pill.rect.width() < 78.0 { 10.0 } else { 10.5 }),
                text_col,
            );
            theme::paint_text(
                ui,
                probe,
                pos2(
                    pill.rect.center().x,
                    pill.rect.top() + pill.rect.height() * 0.73,
                ),
                Align2::CENTER_CENTER,
                line2,
                theme::font_regular(10.0),
                if active_key.is_some() && !pill.legal {
                    theme::DIM_TEXT
                } else {
                    theme::MUTED
                },
            );
        }
        if resp.clicked() {
            clicked_pill = Some(idx);
        }
    }

    // 6. Interactive hitboxes on placed nodes (`node-<key>`)
    // Tap selects the placed node (shows outputs + Return button); drag moves or returns it.
    let mut hovered_node_key: Option<String> = None;
    let mut node_rects: Vec<(usize, String, Rect)> = Vec::new();
    for (idx, p_node) in placed_nodes.iter().enumerate() {
        let pos = layout.grid_to_screen(p_node.x as f32, p_node.y as f32);
        let mut r = Rect::from_center_size(pos, Vec2::splat(node_hit_half * 2.0));
        // Trim hitbox if any pill comes right up to the circle edge so control_rects never overlap.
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
                layout.radius + 4.5,
                Stroke::new(2.0, theme::key_color(&p_node.key)),
            );
        }
        if resp.has_focus() {
            ui.painter().circle_stroke(
                pos,
                layout.radius + 6.0,
                Stroke::new(2.0, theme::FOCUS_RING),
            );
        }
        if resp.clicked() {
            if let Some(ref picked_key) = s.picked {
                // Player tapped an occupied node while holding an inventory selection -> explain & keep selection.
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
                        "{}: {}",
                        rules::display_name(&p_node.key),
                        read::output_lines(&p_node.key).join(" · ")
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

    // Handle clicking a pill (tap-to-place or explain refusal while keeping selection)
    if let Some(pidx) = clicked_pill {
        let pill = &pills[pidx];
        if let Some(picked_key) = s.picked.clone() {
            match s.run.current_draft().try_place(
                pill.parent,
                pill.dir,
                &picked_key,
                &STUDY_ABILITIES,
            ) {
                Ok(next) => {
                    s.undo.push(s.run.clone());
                    *s.run.current_draft_mut() = next;
                    s.picked = None;
                    s.selected_node = None;
                    s.message = None;
                }
                Err(reason) => {
                    // Refused placement: explain why in one sentence, KEEP selection!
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
                    "{} {} ({slot_desc}) — select an ability from the inventory first.",
                    rules::display_name(&pill.parent_key),
                    rules::dir_arrow(pill.dir)
                ),
                false,
            ));
        }
    }

    // 7. Inventory circles (`item-<key>`)
    let stock = s.run.current_draft().remaining(&STUDY_ABILITIES);
    let hovered_item = paint_inventory(ui, s, probe, inv_r, &stock);

    // 8. Reserved message & preview band (with visible `return` button when a placed node is selected)
    paint_message_band(
        ui,
        s,
        probe,
        msg_r,
        hovered_item.as_deref(),
        hovered_node_key.as_deref(),
        &stock,
    );

    // 9. Action bar (`cancel`, `undo`, `clear`, `read-build`) + Confirm button (`confirm`)
    paint_action_bars(ui, s, probe, act_r, conf_r, &stock);

    // 10. Handle drag release and paint drag ghost
    if let Some(d) = s.drag.clone() {
        if d.active {
            paint_drag_ghost(ui, s, &d);
        }
        let released = ui.ctx().input(|i| i.pointer.any_released());
        if released {
            s.drag = None;
            if d.active {
                if let Some(pidx) = drag_target_pill {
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
                    // Keep selection if dragged from inventory so player can try again.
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
                        format!("{} already sits there.", rules::display_name(occupied_key)),
                        true,
                    ));
                    s.picked = Some(d.key);
                } else {
                    // Dropped on nothing: return to where it was with no change.
                    if d.from_board_idx.is_some() {
                        s.picked = None;
                    }
                }
            }
        }
    }
}

fn paint_trigger_choice(ui: &mut Ui, s: &mut Session, probe: &mut Probe, r: Rect) {
    let gap = 6.0;
    let seg_w = (r.width() - gap) * 0.5;
    let items = [
        ("strike", "After Strike", false),
        ("wound", "Ally Hurt", true),
    ];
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
            Stroke::new(if chosen { 1.6 } else { 1.0 }, border),
            StrokeKind::Inside,
        );
        theme::focus_ring(ui, seg, 9.0, &resp);

        // Trigger diamond icon on left of segment
        let d_center = pos2(seg.left() + 20.0, seg.center().y);
        let d_col = if chosen { theme::GOLD } else { theme::MUTED };
        graph::paint_diamond(
            ui,
            d_center,
            12.0,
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
            theme::font_bold(if seg.width() < 155.0 { 12.5 } else { 13.5 }),
            if chosen { theme::GOLD } else { theme::TEXT },
        );
        let sub = if chosen {
            "kept"
        } else if seg.width() < 155.0 {
            "discarded"
        } else {
            "discarded on fuse"
        };
        theme::paint_text(
            ui,
            probe,
            pos2(text_x, seg.top() + seg.height() * 0.72),
            Align2::LEFT_CENTER,
            sub,
            theme::font_regular(11.5),
            if chosen { theme::HEAL } else { theme::MUTED },
        );

        if resp.clicked() && s.run.ally != *is_ally {
            s.undo.push(s.run.clone());
            s.run.ally = *is_ally;
            s.clear_fusion_ephemeral();
        }
    }
}

fn paint_inventory(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    inv_r: Rect,
    stock: &[&str],
) -> Option<String> {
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
    let placed_count = STUDY_ABILITIES.len() - stock.len();
    theme::paint_text(
        ui,
        probe,
        pos2(inv_r.left() + 10.0, inv_r.top() + 12.0),
        Align2::LEFT_CENTER,
        "Inventory",
        theme::font_bold(12.0),
        theme::MUTED,
    );
    theme::paint_text(
        ui,
        probe,
        pos2(inv_r.right() - 10.0, inv_r.top() + 12.0),
        Align2::RIGHT_CENTER,
        format!("{placed_count} / {} placed", STUDY_ABILITIES.len()),
        theme::font_regular(12.0),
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
            theme::font_bold(14.0),
            theme::HEAL,
        );
        return None;
    }

    let inner = Rect::from_min_max(
        pos2(inv_r.left() + 5.0, inv_r.top() + 22.0),
        pos2(inv_r.right() - 5.0, inv_r.bottom() - 4.0),
    );
    let gap = if stock.len() >= 5 && inner.width() < 340.0 {
        3.0
    } else {
        5.0
    };
    let item_w = ((inner.width() - gap * (stock.len() - 1) as f32) / stock.len() as f32).min(86.0);
    let total_w = item_w * stock.len() as f32 + gap * (stock.len() - 1) as f32;
    let start_x = inner.center().x - total_w * 0.5;
    let mut hovered_key: Option<String> = None;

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
                Stroke::new(if selected { 1.6 } else { 1.0 }, col),
                StrokeKind::Inside,
            );
        }
        theme::focus_ring(ui, r, 8.0, &resp);

        let circle_r = (r.height() * 0.28).clamp(14.0, 19.0);
        let center = pos2(r.center().x, r.top() + circle_r + 8.0);
        ui.painter()
            .circle(center, circle_r, theme::FIELD_BG, Stroke::new(1.5, col));
        theme::paint_icon(
            ui,
            &mut s.assets,
            center,
            circle_r * 1.25,
            key,
            circle_r < 17.0,
            col,
        );

        // Direction ticks around circle on hover, focus, or selection
        if active_preview {
            for port in rules::outputs_of(key) {
                let (dx, dy) = rules::dir_delta(port.dir);
                let tick_pos =
                    center + vec2(dx as f32 * (circle_r + 7.0), dy as f32 * (circle_r + 7.0));
                ui.painter().text(
                    tick_pos,
                    Align2::CENTER_CENTER,
                    rules::dir_arrow(port.dir),
                    theme::font_bold(11.0),
                    col,
                );
            }
        }

        let amt = s.f.amount_for_key(key, s.run.bought, false);
        if item_w < 68.0 {
            let badge_pos = center + vec2(circle_r * 0.78, circle_r * 0.65);
            ui.painter()
                .circle(badge_pos, 7.5, theme::FIELD_BG, Stroke::new(1.2, col));
            theme::paint_text(
                ui,
                probe,
                badge_pos,
                Align2::CENTER_CENTER,
                amt.to_string(),
                theme::font_bold(10.5),
                col,
            );
            theme::paint_text(
                ui,
                probe,
                pos2(r.center().x, r.bottom() - 9.0),
                Align2::CENTER_CENTER,
                rules::display_name(key),
                theme::font_regular(11.0),
                if selected { col } else { theme::TEXT },
            );
        } else {
            let label = format!("{} {amt}", rules::display_name(key));
            theme::paint_text(
                ui,
                probe,
                pos2(r.center().x, r.bottom() - 9.0),
                Align2::CENTER_CENTER,
                label,
                theme::font_regular(12.0),
                if selected { col } else { theme::TEXT },
            );
        }

        if resp.clicked() {
            s.selected_node = None;
            s.message = None;
            if selected {
                s.picked = None;
            } else {
                s.picked = Some(key.to_string());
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
    hovered_key
}

fn paint_message_band(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    r: Rect,
    hovered_item: Option<&str>,
    hovered_node: Option<&str>,
    stock: &[&str],
) {
    let is_error = s.message.as_ref().is_some_and(|(_, err)| *err);
    theme::panel(
        ui,
        r,
        theme::FIELD_BG,
        if is_error {
            theme::EXPOSE
        } else if s.selected_node.is_some() {
            theme::GOLD
        } else {
            theme::BORDER
        },
        9.0,
    );

    // If a placed ability node is selected, reserve right edge for a visible `return` button!
    let mut text_max_w = r.width() - 20.0;
    if let Some(sel_key) = s.selected_node.clone() {
        let btn_w = 82.0;
        let btn_h = (r.height() - 10.0).clamp(36.0, 44.0);
        let btn_r = Rect::from_min_size(
            pos2(r.right() - btn_w - 6.0, r.center().y - btn_h * 0.5),
            vec2(btn_w, btn_h),
        );
        text_max_w = (btn_r.left() - r.left() - 16.0).max(80.0);
        if theme::button(
            ui,
            probe,
            btn_r,
            "return",
            "Return",
            theme::THORNS,
            true,
            false,
        ) && let Some(idx) = s.run.current_draft().index_of_key(&sel_key)
            && idx > 0
        {
            let before = s.run.current_draft().edges.len();
            let next = s.run.current_draft().remove_branch(idx);
            let removed = before.saturating_sub(next.edges.len());
            s.undo.push(s.run.clone());
            *s.run.current_draft_mut() = next;
            s.selected_node = None;
            s.message = Some((format!("Returned {removed} to inventory."), false));
        }
    }

    let (body, color) = if let Some((msg, err)) = &s.message {
        (msg.clone(), if *err { theme::EXPOSE } else { theme::TEXT })
    } else if let Some(ref sel_key) = s.selected_node {
        let lines = read::output_lines(sel_key).join("  ");
        (
            format!("{}: {lines}", rules::display_name(sel_key)),
            theme::key_color(sel_key),
        )
    } else if let Some(preview_key) = s.picked.as_deref().or(hovered_item).or(hovered_node) {
        let amt = s.f.amount_for_key(preview_key, s.run.bought, false);
        let head = if amt > 0 {
            format!("{} {amt}", rules::display_name(preview_key))
        } else {
            rules::display_name(preview_key).to_string()
        };
        let lines = read::output_lines(preview_key).join("  ");
        (format!("{head}: {lines}"), theme::TEXT)
    } else if stock.is_empty() {
        (
            "All five placed. Tap a circle to inspect or return, or press Fuse.".into(),
            theme::HEAL,
        )
    } else {
        (
            "Drag a circle to a bright +, or tap both. Tap a placed circle to inspect.".into(),
            theme::MUTED,
        )
    };

    theme::paint_wrapped(
        ui,
        probe,
        pos2(r.left() + 10.0, r.top() + 8.0),
        text_max_w,
        body,
        theme::font_regular(if r.height() < 54.0 { 12.0 } else { 13.0 }),
        color,
    );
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
        if bw < 96.0 { "Read" } else { "Read build" },
        theme::GOLD,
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
        theme::HEAL,
        complete,
        complete,
    ) {
        s.run.confirm();
        s.undo.clear();
        s.clear_fusion_ephemeral();
    }
}

fn paint_drag_ghost(ui: &Ui, s: &mut Session, d: &DragState) {
    let painter = ui
        .ctx()
        .layer_painter(LayerId::new(Order::Tooltip, Id::new("fusion-drag-ghost")));
    let offset = if d.is_touch {
        vec2(0.0, -36.0)
    } else {
        vec2(0.0, -14.0)
    };
    let pos = d.current_pos + offset;
    let col = theme::key_color(&d.key);
    painter.circle(
        pos,
        22.0,
        Color32::from_rgba_unmultiplied(15, 24, 38, 235),
        Stroke::new(2.0, col),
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
    theme::panel(ui, bounds, theme::PANEL, theme::GOLD, 12.0);
    let pad = 14.0;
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
    let text = read::describe_graph(&g, false);
    theme::paint_wrapped(
        ui,
        probe,
        pos2(bounds.left() + pad, bounds.top() + 62.0),
        bounds.width() - pad * 2.0,
        text,
        theme::font_regular(13.5),
        theme::TEXT,
    );
}

/// Fusion result screen (`Screen::Ready`): full graph, compact version, and after-grant fragment.
pub fn show_ready(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    let g = s.run.graph(&s.f);
    let can_fight = s.run.matches_recorded(&s.f);
    let shield_after_grant: Option<Graph> = rules::branch_by_key(&g, "shield", true);
    let wide = bounds.width() >= 720.0;

    if wide {
        let gap = 14.0;
        let left_w = bounds.width() * 0.60;
        let left = Rect::from_min_size(bounds.min, vec2(left_w, bounds.height()));
        let right = Rect::from_min_max(pos2(left.right() + gap, bounds.top()), bounds.max);

        theme::panel(ui, left, theme::FIELD_BG, theme::BORDER, 10.0);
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
            format!("{} · Support · 4 / 1", rules::display_name(&g.nodes[0].key)),
            theme::font_regular(13.5),
            theme::TEXT,
        );
        let graph_area = Rect::from_min_max(
            pos2(left.left() + 10.0, left.top() + 42.0),
            pos2(left.right() - 10.0, left.bottom() - 10.0),
        );
        let spec = GraphSpec::full(&g);
        graph::paint_graph(ui, probe, &mut s.assets, graph_area, &spec);

        // Right column: compact preview + after-grant fragment + Fight / Edit again
        let preview_h = (right.height() - 154.0).max(160.0);
        let preview_r = Rect::from_min_size(right.min, vec2(right.width(), preview_h));
        paint_ready_compact_pair(ui, s, probe, preview_r, &g, shield_after_grant.as_ref());

        let msg_y = preview_r.bottom() + 14.0;
        let msg = if can_fight {
            "All five abilities placed. Triple spent."
        } else {
            "This study recorded only the guided counter."
        };
        theme::paint_wrapped(
            ui,
            probe,
            pos2(right.left() + 4.0, msg_y),
            right.width() - 8.0,
            msg,
            theme::font_regular(13.5),
            if can_fight { theme::HEAL } else { theme::GOLD },
        );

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
            let fight_r = Rect::from_min_size(pos2(edit_r.right() + 8.0, btn_y), vec2(half, 48.0));
            if theme::button(
                ui,
                probe,
                edit_r,
                "edit-again",
                "Edit again",
                theme::HEAL,
                true,
                true,
            ) {
                s.run.edit_again();
            }
            let _ = theme::button(
                ui,
                probe,
                fight_r,
                "fight",
                "Fight",
                theme::GOLD,
                false,
                false,
            );
        }
    } else {
        let tight = bounds.height() < 540.0;
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, bounds.top() + 14.0),
            Align2::CENTER_CENTER,
            format!("Fusion complete · {}", rules::display_name(&g.nodes[0].key)),
            theme::font_bold(15.0),
            theme::GOLD,
        );
        let btn_r = Rect::from_min_size(
            pos2(bounds.left(), bounds.bottom() - 48.0),
            vec2(bounds.width(), 48.0),
        );
        let msg_h = if can_fight { 24.0 } else { 36.0 };
        let msg_top = btn_r.top() - msg_h - 6.0;
        let compact_h = if tight { 124.0 } else { 142.0 };
        let compact_r = Rect::from_min_size(
            pos2(bounds.left(), msg_top - compact_h - 8.0),
            vec2(bounds.width(), compact_h),
        );
        let full_r = Rect::from_min_max(
            pos2(bounds.left(), bounds.top() + 30.0),
            pos2(bounds.right(), compact_r.top() - 8.0),
        );
        theme::panel(ui, full_r, theme::FIELD_BG, theme::BORDER, 10.0);
        let inner = full_r.shrink(6.0);
        let use_full =
            !tight && inner.width() >= graph::full_min_width(&g) && inner.height() >= 190.0;
        let mut spec = if use_full {
            GraphSpec::full(&g)
        } else {
            GraphSpec::compact(&g)
        };
        spec.edge_captions = false;
        graph::paint_graph(ui, probe, &mut s.assets, inner, &spec);

        paint_ready_compact_pair(ui, s, probe, compact_r, &g, shield_after_grant.as_ref());

        let msg = if can_fight {
            "All five placed. Triple spent."
        } else {
            "This study recorded only the guided counter."
        };
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, msg_top + msg_h * 0.5),
            Align2::CENTER_CENTER,
            msg,
            theme::font_regular(12.5),
            if can_fight { theme::HEAL } else { theme::GOLD },
        );

        if can_fight {
            if theme::button(ui, probe, btn_r, "fight", "Fight", theme::GOLD, true, true) {
                s.play(false);
            }
        } else {
            let half = (btn_r.width() - 8.0) * 0.5;
            let edit_r = Rect::from_min_size(btn_r.min, vec2(half, btn_r.height()));
            let fight_r = Rect::from_min_size(
                pos2(edit_r.right() + 8.0, btn_r.top()),
                vec2(half, btn_r.height()),
            );
            if theme::button(
                ui,
                probe,
                edit_r,
                "edit-again",
                "Edit again",
                theme::HEAL,
                true,
                true,
            ) {
                s.run.edit_again();
            }
            let _ = theme::button(
                ui,
                probe,
                fight_r,
                "fight",
                "Fight",
                theme::GOLD,
                false,
                false,
            );
        }
    }
}

fn paint_ready_compact_pair(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    full_graph: &Graph,
    shield_after_grant: Option<&Graph>,
) {
    let gap = 8.0;
    let half_w = (area.width() - gap) * 0.5;
    let left = Rect::from_min_size(area.min, vec2(half_w, area.height()));
    let right = Rect::from_min_size(
        pos2(left.right() + gap, area.top()),
        vec2(half_w, area.height()),
    );

    theme::panel(ui, left, theme::PANEL, theme::BORDER, 10.0);
    theme::paint_text(
        ui,
        probe,
        pos2(left.center().x, left.top() + 14.0),
        Align2::CENTER_CENTER,
        "Compact build",
        theme::font_bold(12.5),
        theme::MUTED,
    );
    let lg = Rect::from_min_max(
        pos2(left.left() + 4.0, left.top() + 26.0),
        pos2(left.right() - 4.0, left.bottom() - 20.0),
    );
    graph::paint_graph(
        ui,
        probe,
        &mut s.assets,
        lg,
        &GraphSpec::compact(full_graph),
    );
    theme::paint_text(
        ui,
        probe,
        pos2(left.center().x, left.bottom() - 10.0),
        Align2::CENTER_CENTER,
        rules::display_name(&full_graph.nodes[0].key),
        theme::font_regular(12.0),
        theme::GOLD,
    );

    theme::panel(ui, right, theme::PANEL, theme::BORDER, 10.0);
    theme::paint_text(
        ui,
        probe,
        pos2(right.center().x, right.top() + 14.0),
        Align2::CENTER_CENTER,
        "After grant",
        theme::font_bold(12.5),
        theme::MUTED,
    );
    let rg = Rect::from_min_max(
        pos2(right.left() + 4.0, right.top() + 26.0),
        pos2(right.right() - 4.0, right.bottom() - 20.0),
    );
    if let Some(frag) = shield_after_grant {
        let mut spec = GraphSpec::compact(frag);
        spec.status_root = true;
        graph::paint_graph(ui, probe, &mut s.assets, rg, &spec);
        theme::paint_text(
            ui,
            probe,
            pos2(right.center().x, right.bottom() - 10.0),
            Align2::CENTER_CENTER,
            "Shield 2",
            theme::font_regular(12.0),
            theme::SHIELD,
        );
    } else {
        theme::paint_text(
            ui,
            probe,
            rg.center(),
            Align2::CENTER_CENTER,
            "No Shield branch",
            theme::font_regular(12.0),
            theme::MUTED,
        );
    }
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
