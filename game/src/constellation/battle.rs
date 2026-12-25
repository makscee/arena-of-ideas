//! Battle screen with wave-accurate playback, cause+result beat lighting,
//! game-rendered unit portraits, compact status fragments, and responsive inspection.
use super::Session;
use super::graph::{self, GraphSpec};
use super::read;
use super::rules;
use super::theme::{self, Probe};
use arena_core::constellation::{Beat, Graph, NodeId, SourceId, Status};
use bevy_egui::egui::{
    Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

pub const BEAT_SECONDS: f32 = 3.0;
const WAVE0_SECONDS: f32 = 1.4;

struct UnitMeta {
    role: &'static str,
    power: u16,
    ring: Color32,
}

const UNITS: [UnitMeta; 3] = [
    UnitMeta {
        role: "Support",
        power: 4,
        ring: theme::SUPPORT_RING,
    },
    UnitMeta {
        role: "Front ally",
        power: 2,
        ring: theme::ALLY_RING,
    },
    UnitMeta {
        role: "Attacker",
        power: 1,
        ring: theme::FOE_RING,
    },
];

struct CombatNumber {
    target: SourceId,
    value: String,
    source: &'static str,
    color: Color32,
}

struct BeatView {
    hp: Vec<(SourceId, u16)>,
    statuses: Vec<Status>,
    /// Lit cause + result nodes.
    active: Vec<NodeId>,
    /// Nodes still armed on a unit (stay fully readable).
    armed: Vec<NodeId>,
    /// Spent nodes/statuses (strong dimming).
    spent: Vec<NodeId>,
    /// Primary damage/heal number placed on the unit itself (same side for every unit).
    numbers: Vec<CombatNumber>,
    /// Absorbed hit badge (`Blocked 1`) shown below Front ally portrait.
    blocked: Vec<(SourceId, u16)>,
}

/// Compute the live wave-accurate view during playback, or settled view when paused/stepped.
fn build_beat_view(s: &Session) -> BeatView {
    let beat_idx = s.run.beat;
    let beat = &s.f.beats[beat_idx];
    let prev: Option<&Beat> = beat_idx.checked_sub(1).map(|i| &s.f.beats[i]);
    let graph = s.run.graph(&s.f);
    let in_wave0 = s.playing && beat.waves.len() > 1 && s.elapsed < WAVE0_SECONDS;

    if !in_wave0 {
        let mut active: Vec<NodeId> = beat.waves.iter().flatten().filter_map(|e| e.node).collect();
        if beat.key == "wound" {
            active.push(graph.nodes[0].id);
        }
        // Light the cause status root too (Shield on Block, Expose on Hit).
        for ev in beat.waves.iter().flatten() {
            for c in &ev.consumed {
                if let Some(root) = status_root_by_id(prev, beat, c.status)
                    && !active.contains(&root)
                {
                    active.push(root);
                }
            }
        }
        let armed = armed_nodes(&beat.statuses);
        let spent = spent_nodes(beat);
        let (numbers, blocked) = combat_readouts(beat.waves.iter().flatten(), &s.f);
        return BeatView {
            hp: beat.hp.clone(),
            statuses: beat.statuses.clone(),
            active,
            armed,
            spent,
            numbers,
            blocked,
        };
    }

    // Wave 0 of a multi-wave beat: start from previous beat's state and apply only wave 0.
    let mut hp = prev.map_or_else(|| beat.hp.clone(), |p| p.hp.clone());
    let mut statuses = prev.map_or_else(Vec::new, |p| p.statuses.clone());
    let mut active = Vec::new();
    let wave0 = &beat.waves[0];

    for ev in wave0 {
        if let Some(nid) = ev.node {
            active.push(nid);
            if let Some(granted) = beat
                .statuses
                .iter()
                .find(|st| st.root == nid && st.bearer == ev.target)
                && !statuses.iter().any(|st| st.id == granted.id)
            {
                statuses.push(granted.clone());
            }
        }
        if ev.hp_delta != 0
            && let Some((_, cur)) = hp.iter_mut().find(|(u, _)| *u == ev.target)
        {
            *cur = (*cur as i32 + ev.hp_delta as i32).max(0) as u16;
        }
        for c in &ev.consumed {
            if let Some(st) = statuses.iter_mut().find(|st| st.id == c.status) {
                if !active.contains(&st.root) {
                    active.push(st.root);
                }
                st.charges = st.charges.saturating_sub(c.charges);
            }
            statuses.retain(|st| st.charges > 0);
        }
    }
    let armed = armed_nodes(&statuses);
    let (numbers, blocked) = combat_readouts(wave0.iter(), &s.f);
    BeatView {
        hp,
        statuses,
        active,
        armed,
        spent: Vec::new(),
        numbers,
        blocked,
    }
}

fn status_root_by_id(
    prev: Option<&Beat>,
    cur: &Beat,
    sid: arena_core::constellation::StatusId,
) -> Option<NodeId> {
    prev.and_then(|b| b.statuses.iter().find(|s| s.id == sid))
        .or_else(|| cur.statuses.iter().find(|s| s.id == sid))
        .map(|s| s.root)
}

fn armed_nodes(statuses: &[Status]) -> Vec<NodeId> {
    // Only the armed status roots themselves (e.g. Shield 1, Thorns 1) get the armed
    // opacity; their not-yet-fired branches stay in the middle waiting tier.
    let mut out = Vec::new();
    for st in statuses {
        if !out.contains(&st.root) {
            out.push(st.root);
        }
    }
    out
}

fn spent_nodes(beat: &Beat) -> Vec<NodeId> {
    if beat.key == "impact" {
        // Expose has spent its only charge and left Attacker; Shield 1 and Thorns 1 remain armed.
        Vec::new()
    } else {
        Vec::new()
    }
}

fn combat_readouts<'a>(
    events: impl Iterator<Item = &'a arena_core::constellation::Event>,
    f: &super::model::Fixture,
) -> (Vec<CombatNumber>, Vec<(SourceId, u16)>) {
    let mut numbers = Vec::new();
    let mut blocked = Vec::new();
    for ev in events {
        for c in &ev.consumed {
            if c.absorbed > 0 {
                blocked.push((ev.target, c.absorbed));
            }
        }
        if ev.hp_delta < 0 {
            let source = match ev.node.map(|id| f.node(id).key.as_str()) {
                Some("shot") if !ev.consumed.is_empty() => "Missile 2 ×2",
                Some("shot") => "Missile 2",
                Some("thorn") => "Thorns",
                _ => "strike",
            };
            numbers.push(CombatNumber {
                target: ev.target,
                value: format!("{}", ev.hp_delta),
                source,
                color: theme::EXPOSE,
            });
        } else if ev.hp_delta > 0 {
            numbers.push(CombatNumber {
                target: ev.target,
                value: format!("+{}", ev.hp_delta),
                source: "Heal",
                color: theme::HEAL,
            });
        }
    }
    (numbers, blocked)
}

pub fn show_battle(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    let wide = bounds.width() >= 760.0;
    let tiny = bounds.width() <= 340.0 || bounds.height() <= 540.0;

    if !wide && s.inspect_sheet {
        paint_inspect_sheet(ui, s, probe, bounds, tiny);
        return;
    }

    if wide {
        let gap = 12.0;
        let left_w = (bounds.width() * 0.58).round();
        let left = Rect::from_min_size(bounds.min, vec2(left_w, bounds.height()));
        let right = Rect::from_min_max(pos2(left.right() + gap, bounds.top()), bounds.max);

        paint_battle_left(ui, s, probe, left, true, false);
        paint_inspect_panel(ui, s, probe, right, false);
    } else if tiny {
        // 320x568: Battlefield gets the height; inspection bar + 1-row controls below.
        let ctrl_h = 44.0;
        let inspect_bar_h = 44.0;
        let narr_h = 44.0;
        let beats_h = 40.0;
        let gap = 5.0;
        let field_h =
            (bounds.height() - ctrl_h - inspect_bar_h - narr_h - beats_h - gap * 4.0).max(200.0);

        let field_r = Rect::from_min_size(bounds.min, vec2(bounds.width(), field_h));
        let beats_r = Rect::from_min_size(
            pos2(bounds.left(), field_r.bottom() + gap),
            vec2(bounds.width(), beats_h),
        );
        let narr_r = Rect::from_min_size(
            pos2(bounds.left(), beats_r.bottom() + gap),
            vec2(bounds.width(), narr_h),
        );
        let bar_r = Rect::from_min_size(
            pos2(bounds.left(), narr_r.bottom() + gap),
            vec2(bounds.width(), inspect_bar_h),
        );
        let ctrl_r = Rect::from_min_size(
            pos2(bounds.left(), bar_r.bottom() + gap),
            vec2(bounds.width(), ctrl_h),
        );

        paint_field(ui, s, probe, field_r, false, true);
        paint_beats(ui, s, probe, beats_r, true);
        paint_narration(ui, s, probe, narr_r, true);
        paint_compact_inspect_bar(ui, s, probe, bar_r);
        paint_transport(ui, s, probe, ctrl_r);
    } else {
        // 375x667 and 390x720: one column; field holds full >=22px compact Shield + Thorns,
        // and the inspect panel below holds the generated `read.rs` lines + quiet Open button.
        let ctrl_h = 44.0;
        let beats_h = 40.0;
        let narr_h = 38.0;
        let field_h = if bounds.height() < 630.0 {
            262.0
        } else {
            280.0
        };
        let gap = 6.0;

        let field_r = Rect::from_min_size(bounds.min, vec2(bounds.width(), field_h));
        let beats_r = Rect::from_min_size(
            pos2(bounds.left(), field_r.bottom() + gap),
            vec2(bounds.width(), beats_h),
        );
        let narr_r = Rect::from_min_size(
            pos2(bounds.left(), beats_r.bottom() + gap),
            vec2(bounds.width(), narr_h),
        );
        let ctrl_r = Rect::from_min_size(
            pos2(bounds.left(), bounds.bottom() - ctrl_h),
            vec2(bounds.width(), ctrl_h),
        );
        let inspect_r = Rect::from_min_max(
            pos2(bounds.left(), narr_r.bottom() + gap),
            pos2(bounds.right(), ctrl_r.top() - gap),
        );

        paint_field(ui, s, probe, field_r, false, false);
        paint_beats(ui, s, probe, beats_r, false);
        paint_narration(ui, s, probe, narr_r, false);
        paint_inspect_panel(ui, s, probe, inspect_r, true);
        paint_transport(ui, s, probe, ctrl_r);
    }
}

fn paint_battle_left(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    wide: bool,
    tiny: bool,
) {
    let ctrl_h = 44.0;
    let beats_h = 40.0;
    let narr_h = 40.0;
    let gap = 8.0;
    let field_h = (area.height() - ctrl_h - beats_h - narr_h - gap * 3.0).max(260.0);

    let field_r = Rect::from_min_size(area.min, vec2(area.width(), field_h));
    let beats_r = Rect::from_min_size(
        pos2(area.left(), field_r.bottom() + gap),
        vec2(area.width(), beats_h),
    );
    let narr_r = Rect::from_min_size(
        pos2(area.left(), beats_r.bottom() + gap),
        vec2(area.width(), narr_h),
    );
    let ctrl_r = Rect::from_min_size(
        pos2(area.left(), narr_r.bottom() + gap),
        vec2(area.width(), ctrl_h),
    );

    paint_field(ui, s, probe, field_r, wide, tiny);
    paint_beats(ui, s, probe, beats_r, tiny);
    paint_narration(ui, s, probe, narr_r, tiny);
    paint_transport(ui, s, probe, ctrl_r);
}

fn paint_field(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    field_r: Rect,
    wide: bool,
    tiny: bool,
) {
    theme::panel(ui, field_r, theme::FIELD_BG, theme::BORDER, 12.0);
    let view = build_beat_view(s);
    let graph = s.run.graph(&s.f);
    let col_w = field_r.width() / 3.0;
    // Desktop uses larger portraits and larger compact graphs (up to ~132px width).
    let portrait_d = if wide {
        76.0
    } else if tiny {
        48.0
    } else {
        56.0
    };
    let max_compact = if wide { 1.38 } else { 1.0 };

    // Thin divider between Front ally and Attacker
    let div_x = field_r.left() + col_w * 2.0;
    ui.painter().line_segment(
        [
            pos2(div_x, field_r.top() + 12.0),
            pos2(div_x, field_r.bottom() - 12.0),
        ],
        Stroke::new(1.0, theme::DIVIDER),
    );

    let is_impact = s.f.beats[s.run.beat].key == "impact";

    for (i, &(unit, hp)) in view.hp.iter().enumerate() {
        let col_r = Rect::from_min_size(
            pos2(field_r.left() + i as f32 * col_w, field_r.top()),
            vec2(col_w, field_r.height()),
        );
        probe.push_panel(col_r);
        let meta = &UNITS[i];
        let cx = col_r.center().x;

        // Role name only
        theme::paint_text(
            ui,
            probe,
            pos2(cx, col_r.top() + 13.0),
            Align2::CENTER_CENTER,
            meta.role,
            theme::font_regular(if wide { 13.5 } else { 12.0 }),
            theme::MUTED,
        );

        // Portrait circle with embedded 160px RGBA render + colored ring + PWR/HP badges
        let p_center = pos2(cx, col_r.top() + 28.0 + portrait_d * 0.5);
        paint_unit_portrait(
            ui,
            s,
            probe,
            i,
            p_center,
            portrait_d * 0.5,
            meta.power,
            hp,
            meta.ring,
        );

        // Big bold damage/heal number with dark outline over upper-right of portrait (no box);
        // source shares the small line under the portrait with "Blocked 1" when both apply.
        let combat_num = view.numbers.iter().find(|n| n.target == unit);
        if let Some(num) = combat_num {
            paint_combat_number(ui, probe, col_r, p_center, portrait_d * 0.5, num, wide);
        }

        let blocked_amt = view
            .blocked
            .iter()
            .find(|(u, _)| *u == unit)
            .map(|(_, a)| *a);
        let subline: Option<(String, Color32)> = match (blocked_amt, combat_num) {
            (Some(amt), Some(num)) => {
                Some((format!("Blocked {amt} · {}", num.source), theme::SHIELD))
            }
            (Some(amt), None) => Some((format!("Blocked {amt}"), theme::SHIELD)),
            (None, Some(num)) => Some((num.source.to_string(), theme::TEXT)),
            (None, None) => None,
        };
        if let Some((text, col)) = &subline {
            let sub_font = if tiny {
                theme::font_regular(10.0)
            } else if wide {
                theme::font_bold(12.0)
            } else {
                theme::font_regular(11.5)
            };
            theme::paint_text(
                ui,
                probe,
                pos2(cx, p_center.y + portrait_d * 0.5 + 15.0),
                Align2::CENTER_CENTER,
                text,
                sub_font,
                *col,
            );
        }

        let under_top = p_center.y
            + portrait_d * 0.5
            + if subline.is_some() {
                27.0
            } else if wide {
                16.0
            } else {
                15.0
            };
        let under_bottom = col_r.bottom() - 6.0;
        let pad_x = if tiny { 2.0 } else { 6.0 };

        // Support: full compact build
        if unit == graph.owner {
            let nat = graph::compact_natural_size(&graph) * max_compact;
            let box_h = (nat.y + 24.0).clamp(44.0, (under_bottom - under_top).max(44.0));
            let box_r = Rect::from_min_size(
                pos2(col_r.left() + pad_x, under_top),
                vec2(col_r.width() - pad_x * 2.0, box_h),
            );
            let selected = s.focus.is_none() && !s.inspect_spent_expose;
            paint_fragment_box(
                ui,
                probe,
                box_r,
                "full",
                selected,
                |ui, probe, content| {
                    let mut spec = GraphSpec::compact(&graph);
                    spec.active = &view.active;
                    spec.armed = &view.armed;
                    spec.spent = &view.spent;
                    spec.dim_inactive = true;
                    spec.max_compact_scale = max_compact;
                    graph::paint_graph(ui, probe, &mut s.assets, content, &spec);
                },
                "Ally Hurt",
                theme::GOLD,
                || {
                    s.focus = None;
                    s.inspect_spent_expose = false;
                    s.playing = false;
                    if tiny {
                        s.inspect_sheet = true;
                    }
                },
            );
        }

        // Bearers: every status separately, never merged, with only remaining branches & charge
        let unit_statuses: Vec<&Status> = view
            .statuses
            .iter()
            .filter(|st| st.bearer == unit)
            .collect();
        let mut y = under_top;
        for (si, status) in unit_statuses.iter().enumerate() {
            let node = s.f.node(status.root);
            let frag = rules::fragment_graph(&graph, status.root, &status.remaining);
            let nat = graph::compact_natural_size(&frag) * max_compact;
            let remain_after = unit_statuses.len().saturating_sub(si + 1);
            let reserve = remain_after as f32 * if wide { 62.0 } else { 50.0 };
            let avail_h = (under_bottom - y - reserve).max(42.0);
            let target_h = if status.remaining.is_empty() {
                (if wide { 56.0_f32 } else { 46.0_f32 }).min(avail_h)
            } else {
                (nat.y + 24.0).clamp(44.0, avail_h)
            };
            let box_r = Rect::from_min_size(
                pos2(col_r.left() + pad_x, y),
                vec2(col_r.width() - pad_x * 2.0, target_h),
            );
            let selected = s.focus == Some(status.id);
            let caption = format!("{} {}", rules::display_name(&node.key), status.charges);
            let cap_col = theme::key_color(&node.key);
            paint_fragment_box(
                ui,
                probe,
                box_r,
                &format!("inspect-{}", node.key),
                selected,
                |ui, probe, content| {
                    let mut spec = GraphSpec::compact(&frag);
                    spec.status_root = true;
                    spec.active = &view.active;
                    spec.armed = &view.armed;
                    spec.spent = &view.spent;
                    spec.dim_inactive = true;
                    spec.max_compact_scale = max_compact;
                    graph::paint_graph(ui, probe, &mut s.assets, content, &spec);
                },
                &caption,
                cap_col,
                || {
                    s.focus = Some(status.id);
                    s.inspect_spent_expose = false;
                    s.playing = false;
                    if tiny {
                        s.inspect_sheet = true;
                    }
                },
            );
            y = box_r.bottom() + 6.0;
        }

        // On Beat 4 (Hit), show a muted spent Expose chip under Attacker (strong dimming = spent only).
        if i == 2 && is_impact && unit_statuses.is_empty() {
            let box_r = Rect::from_min_size(
                pos2(col_r.left() + pad_x, y),
                vec2(col_r.width() - pad_x * 2.0, 44.0),
            );
            let selected = s.inspect_spent_expose;
            let resp = theme::hit(ui, probe, "inspect-expose", box_r, Sense::click());
            ui.painter().rect(
                box_r,
                CornerRadius::same(8),
                if selected {
                    Color32::from_rgb(26, 33, 46)
                } else {
                    theme::BOARD_BG
                },
                Stroke::new(
                    if selected { 1.3 } else { 1.0 },
                    if selected {
                        Color32::from_rgb(138, 102, 102)
                    } else {
                        theme::BORDER
                    },
                ),
                StrokeKind::Inside,
            );
            theme::focus_ring(ui, box_r, 8.0, &resp);
            probe.push_panel(box_r);
            theme::paint_text(
                ui,
                probe,
                box_r.center(),
                Align2::CENTER_CENTER,
                "Expose · spent",
                theme::font_regular(if box_r.width() < 104.0 { 10.5 } else { 12.0 }),
                theme::MUTED,
            );
            probe.pop_panel();
            if resp.clicked() {
                s.focus = None;
                s.inspect_spent_expose = true;
                s.playing = false;
                if tiny {
                    s.inspect_sheet = true;
                }
            }
        }
        probe.pop_panel();
    }
}

/// Paint bold 20–22px damage/heal number over the upper-right of the unit portrait
/// with a crisp dark outline (no box hiding the portrait), clamped cleanly inside `col_r`.
fn paint_combat_number(
    ui: &Ui,
    probe: &mut Probe,
    col_r: Rect,
    p_center: Pos2,
    p_radius: f32,
    num: &CombatNumber,
    wide: bool,
) {
    let num_font = theme::font_bold(if wide {
        22.0
    } else if col_r.width() < 110.0 {
        19.0
    } else {
        20.0
    });
    let num_sz = ui
        .fonts_mut(|f| f.layout_no_wrap(num.value.clone(), num_font.clone(), num.color))
        .size();

    // Anchor on the upper-right rim of the portrait so portrait, PWR and HP badges stay visible.
    let anchor_x = (p_center.x + p_radius * 0.92)
        .min(col_r.right() - num_sz.x * 0.5 - 3.0)
        .max(col_r.left() + num_sz.x * 0.5 + 3.0);
    let anchor_y = (p_center.y - p_radius * 0.72)
        .max(col_r.top() + 21.0 + num_sz.y * 0.5)
        .min(p_center.y + p_radius * 0.15);
    let center = pos2(anchor_x, anchor_y);

    // Dark outline behind the number for legibility against the portrait rim.
    let outline = theme::BG;
    for (ox, oy) in [
        (-1.6, 0.0),
        (1.6, 0.0),
        (0.0, -1.6),
        (0.0, 1.6),
        (-1.2, -1.2),
        (1.2, -1.2),
        (-1.2, 1.2),
        (1.2, 1.2),
    ] {
        ui.painter().text(
            center + vec2(ox, oy),
            Align2::CENTER_CENTER,
            &num.value,
            num_font.clone(),
            outline,
        );
    }
    theme::paint_text(
        ui,
        probe,
        center,
        Align2::CENTER_CENTER,
        num.value.clone(),
        num_font,
        num.color,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_unit_portrait(
    ui: &Ui,
    s: &mut Session,
    probe: &mut Probe,
    unit_idx: usize,
    center: Pos2,
    radius: f32,
    power: u16,
    hp: u16,
    ring_col: Color32,
) {
    ui.painter().circle_filled(
        center,
        radius + 3.0,
        Color32::from_rgba_unmultiplied(52, 64, 82, 90),
    );
    ui.painter().circle_filled(center, radius, Color32::BLACK);
    if let Some(tex) = s.assets.portrait_texture(ui.ctx(), unit_idx) {
        let img_r = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
        ui.painter().image(
            tex.id(),
            img_r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    ui.painter()
        .circle_stroke(center, radius, Stroke::new(2.0, ring_col));

    let badge_r = (radius * 0.35).clamp(10.0, 13.0);
    let badge_font = if badge_r >= 12.0 { 13.0 } else { 11.5 };
    let pwr_pos = center + vec2(-radius * 0.78, radius * 0.72);
    let hp_pos = center + vec2(radius * 0.78, radius * 0.72);

    ui.painter().circle(
        pwr_pos,
        badge_r,
        theme::FIELD_BG,
        Stroke::new(1.6, theme::PWR_GOLD),
    );
    theme::paint_text(
        ui,
        probe,
        pwr_pos,
        Align2::CENTER_CENTER,
        power.to_string(),
        theme::font_bold(badge_font),
        theme::PWR_GOLD,
    );

    ui.painter().circle(
        hp_pos,
        badge_r,
        theme::FIELD_BG,
        Stroke::new(1.6, theme::HP_RED),
    );
    theme::paint_text(
        ui,
        probe,
        hp_pos,
        Align2::CENTER_CENTER,
        hp.to_string(),
        theme::font_bold(badge_font),
        theme::HP_RED,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_fragment_box(
    ui: &mut Ui,
    probe: &mut Probe,
    box_r: Rect,
    id: &str,
    selected: bool,
    paint_content: impl FnOnce(&mut Ui, &mut Probe, Rect),
    caption: &str,
    cap_col: Color32,
    on_click: impl FnOnce(),
) {
    let resp = theme::hit(ui, probe, id, box_r, Sense::click());
    let hover = resp.hovered() || resp.has_focus();
    let fill = if selected {
        Color32::from_rgba_unmultiplied(25, 36, 53, 180)
    } else if hover {
        Color32::from_rgba_unmultiplied(27, 38, 59, 180)
    } else {
        Color32::TRANSPARENT
    };
    let border = if selected {
        Color32::from_rgb(99, 126, 154)
    } else if hover {
        Color32::from_rgb(80, 96, 120)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(
        box_r,
        CornerRadius::same(9),
        fill,
        Stroke::new(1.2, border),
        StrokeKind::Inside,
    );
    theme::focus_ring(ui, box_r, 9.0, &resp);

    probe.push_panel(box_r);
    let cap_h = 16.0;
    let content = Rect::from_min_max(
        pos2(box_r.left() + 2.0, box_r.top() + 2.0),
        pos2(
            box_r.right() - 2.0,
            (box_r.bottom() - cap_h).max(box_r.top() + 22.0),
        ),
    );
    paint_content(ui, probe, content);
    theme::paint_text(
        ui,
        probe,
        pos2(box_r.center().x, box_r.bottom() - 8.5),
        Align2::CENTER_CENTER,
        caption,
        theme::font_regular(12.0),
        cap_col,
    );
    probe.pop_panel();
    if resp.clicked() {
        on_click();
    }
}

fn paint_beats(ui: &mut Ui, s: &mut Session, probe: &mut Probe, r: Rect, tiny: bool) {
    let gap = 4.0;
    let n = s.f.beats.len();
    let bw = (r.width() - gap * (n - 1) as f32) / n as f32;
    // Fourth beat is "Hit" at all sizes (unified vocabulary).
    let labels = if tiny {
        ["1 Wound", "2 Grant", "3 Block", "4 Hit"]
    } else {
        ["1 · Wound", "2 · Grant", "3 · Block", "4 · Hit"]
    };
    let keys: Vec<String> = s.f.beats.iter().map(|b| b.key.clone()).collect();
    let mut picked_beat = None;
    for (i, key) in keys.iter().enumerate() {
        let br = Rect::from_min_size(
            pos2(r.left() + i as f32 * (bw + gap), r.top()),
            vec2(bw, r.height()),
        );
        if theme::toggle_button(ui, probe, br, key, labels[i], i == s.run.beat) {
            picked_beat = Some(i);
        }
    }
    if let Some(i) = picked_beat {
        s.select_beat(i);
    }
}

fn paint_narration(ui: &mut Ui, s: &Session, probe: &mut Probe, r: Rect, tiny: bool) {
    let beat = &s.f.beats[s.run.beat];
    let text = match beat.key.as_str() {
        "wound" => "Front ally loses 1 HP. Ally Hurt fires from Support.",
        "grant" => "Shield 2 grants Thorns 1. Both stay separate under Front ally.",
        "block" => "Shield blocks 1, so Heal +1 HP and Expose fire. No HP lost, so Thorns waits.",
        _ => "Missile 2 spends Expose 1 for 4 damage. Shield 1 and Thorns 1 remain.",
    };
    probe.push_panel(r);
    theme::paint_wrapped(
        ui,
        probe,
        pos2(r.left() + 2.0, r.top() + 2.0),
        r.width() - 4.0,
        text,
        theme::font_regular(if tiny { 12.0 } else { 13.0 }),
        theme::TEXT,
    );
    probe.pop_panel();
}

fn paint_transport(ui: &mut Ui, s: &mut Session, probe: &mut Probe, r: Rect) {
    let last = s.run.beat + 1 == s.f.beats.len();
    let gap = 6.0;
    if last {
        // Next shop is the single primary accent button on Battle; Replay stays quiet.
        let next_w = (r.width() - gap) * 0.60;
        let rep_w = r.width() - gap - next_w;
        let next_r = Rect::from_min_size(r.min, vec2(next_w, r.height()));
        let rep_r =
            Rect::from_min_size(pos2(next_r.right() + gap, r.top()), vec2(rep_w, r.height()));
        if theme::button(
            ui,
            probe,
            next_r,
            "next",
            "Next shop",
            theme::HEAL,
            true,
            true,
        ) {
            s.run.advance(&s.f);
            s.playing = false;
            s.focus = None;
            s.inspect_spent_expose = false;
            s.inspect_sheet = false;
        }
        if theme::button(
            ui,
            probe,
            rep_r,
            "replay",
            "Replay",
            theme::TEXT,
            true,
            false,
        ) {
            s.play(true);
        }
    } else {
        let bw = (r.width() - gap * 2.0) / 3.0;
        let b0 = Rect::from_min_size(r.min, vec2(bw, r.height()));
        let b1 = Rect::from_min_size(pos2(b0.right() + gap, r.top()), vec2(bw, r.height()));
        let b2 = Rect::from_min_size(pos2(b1.right() + gap, r.top()), vec2(bw, r.height()));
        if theme::button(
            ui,
            probe,
            b0,
            "pause",
            if s.playing { "Pause" } else { "Resume" },
            theme::TEXT,
            true,
            false,
        ) {
            s.playing = !s.playing;
        }
        if theme::button(ui, probe, b1, "step", "Step", theme::TEXT, true, false) {
            let next_beat = (s.run.beat + 1).min(s.f.beats.len() - 1);
            s.select_beat(next_beat);
        }
        if theme::button(ui, probe, b2, "replay", "Replay", theme::TEXT, true, false) {
            s.play(true);
        }
    }
}

/// Resolve currently inspected target: `(title, graph, status_key, spent)`.
fn inspected_target(s: &Session) -> (String, Graph, Option<String>, bool) {
    let beat = &s.f.beats[s.run.beat];
    let full = s.run.graph(&s.f);
    if s.inspect_spent_expose && beat.key == "impact" {
        let frag = rules::fragment_graph(&full, NodeId(4), &[NodeId(5)]);
        return (
            "Attacker · Expose · spent".into(),
            frag,
            Some("expose".into()),
            true,
        );
    }
    if let Some(sid) = s.focus
        && let Some(st) = beat.statuses.iter().find(|t| t.id == sid)
    {
        let root_node = s.f.node(st.root);
        let bearer = match st.bearer.0 {
            1 => "Support",
            2 => "Front ally",
            _ => "Attacker",
        };
        let mut frag = rules::fragment_graph(&full, st.root, &st.remaining);
        if let Some(first) = frag.nodes.first_mut() {
            first.amount = st.charges;
        }
        return (
            format!(
                "{bearer} · {} {}",
                rules::display_name(&root_node.key),
                st.charges
            ),
            frag,
            Some(root_node.key.clone()),
            false,
        );
    }
    ("Support · Full build".into(), full, None, false)
}

fn paint_inspect_panel(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    r: Rect,
    allow_open_sheet: bool,
) {
    theme::panel(ui, r, theme::FIELD_BG, theme::BORDER, 12.0);
    probe.push_panel(r);
    let view = build_beat_view(s);
    let (title, target_graph, status_key, spent) = inspected_target(s);
    let pad = 10.0;

    let lines = read::inspect_lines(&target_graph, status_key.as_deref(), spent);
    let text_font = theme::font_regular(if r.width() < 380.0 { 12.0 } else { 12.5 });
    let text_w = r.width() - pad * 2.0;
    let measured_text_h = theme::measure_read_lines(ui, text_w, &lines, &text_font);

    let mut header_right_x = r.right() - pad;
    let body_top = r.top() + 48.0;
    let avail_h = (r.bottom() - body_top - pad).max(40.0);
    let min_graph_h = graph::full_min_height(&target_graph);
    let fits_large = !allow_open_sheet
        && text_w >= graph::full_min_width(&target_graph)
        && avail_h >= min_graph_h + measured_text_h + 16.0;

    let two_buttons = allow_open_sheet && !fits_large && status_key.is_some();
    let short_title = if two_buttons && r.width() < 410.0 {
        title
            .split_once(" · ")
            .map_or(title.as_str(), |(_, rest)| rest)
            .to_string()
    } else {
        title.clone()
    };

    theme::paint_text(
        ui,
        probe,
        pos2(r.left() + pad, r.top() + 24.0),
        Align2::LEFT_CENTER,
        short_title,
        theme::font_bold(if two_buttons && r.width() < 410.0 {
            13.0
        } else {
            14.0
        }),
        theme::GOLD,
    );

    // Quiet style for Open and Full build buttons.
    if allow_open_sheet && !fits_large {
        let open_r =
            Rect::from_min_size(pos2(header_right_x - 66.0, r.top() + 4.0), vec2(66.0, 40.0));
        header_right_x = open_r.left() - 6.0;
        if theme::button(
            ui,
            probe,
            open_r,
            "open-inspect",
            "Open",
            theme::TEXT,
            true,
            false,
        ) {
            s.inspect_sheet = true;
            s.playing = false;
        }
    }
    if status_key.is_some() {
        let full_w = 96.0;
        let full_r = Rect::from_min_size(
            pos2(header_right_x - full_w, r.top() + 4.0),
            vec2(full_w, 40.0),
        );
        if theme::button(
            ui,
            probe,
            full_r,
            "show-full",
            "Full build",
            theme::TEXT,
            true,
            false,
        ) {
            s.focus = None;
            s.inspect_spent_expose = false;
        }
    }

    if fits_large {
        let text_top = (r.bottom() - pad - measured_text_h).max(body_top + 120.0);
        let graph_r = Rect::from_min_max(
            pos2(r.left() + pad, body_top),
            pos2(r.right() - pad, text_top - 8.0),
        );
        let mut spec = GraphSpec::full(&target_graph);
        spec.status_root = status_key.is_some();
        spec.active = &view.active;
        spec.armed = &view.armed;
        spec.spent = &view.spent;
        spec.dim_inactive = true;
        graph::paint_graph(ui, probe, &mut s.assets, graph_r, &spec);

        theme::paint_read_lines(
            ui,
            probe,
            pos2(r.left() + pad, text_top),
            text_w,
            &lines,
            text_font,
            theme::TEXT,
        );
    } else {
        // 390 and 375: render the exact generated hanging-indent text right inside the inspect panel!
        theme::paint_read_lines(
            ui,
            probe,
            pos2(r.left() + pad, body_top + 2.0),
            text_w,
            &lines,
            text_font,
            theme::TEXT,
        );
    }
    probe.pop_panel();
}

fn paint_compact_inspect_bar(ui: &mut Ui, s: &mut Session, probe: &mut Probe, r: Rect) {
    theme::panel(ui, r, theme::PANEL, theme::BORDER, 9.0);
    probe.push_panel(r);
    let (title, _, _, _) = inspected_target(s);
    let open_r = Rect::from_min_size(
        pos2(r.right() - 72.0, r.top() + 2.0),
        vec2(70.0, r.height() - 4.0),
    );
    theme::paint_text(
        ui,
        probe,
        pos2(r.left() + 10.0, r.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::font_bold(12.5),
        theme::GOLD,
    );
    if theme::button(
        ui,
        probe,
        open_r,
        "open-inspect",
        "Open",
        theme::TEXT,
        true,
        false,
    ) {
        s.inspect_sheet = true;
        s.playing = false;
    }
    probe.pop_panel();
}

fn paint_inspect_sheet(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect, tiny: bool) {
    let view = build_beat_view(s);
    let (title, target_graph, status_key, spent) = inspected_target(s);

    let sheet_r = if tiny {
        Rect::from_min_max(pos2(bounds.left(), bounds.top() + 48.0), bounds.max)
    } else {
        bounds
    };
    if tiny {
        ui.painter().rect_filled(
            Rect::from_min_max(bounds.min, pos2(bounds.right(), sheet_r.top())),
            0.0,
            Color32::from_rgba_unmultiplied(6, 10, 18, 220),
        );
    }
    theme::panel(ui, sheet_r, theme::FIELD_BG, theme::BORDER, 12.0);
    probe.push_panel(sheet_r);
    let pad = 10.0;
    theme::paint_text(
        ui,
        probe,
        pos2(sheet_r.left() + pad, sheet_r.top() + 24.0),
        Align2::LEFT_CENTER,
        title,
        theme::font_bold(14.0),
        theme::GOLD,
    );
    let close_r = Rect::from_min_size(
        pos2(sheet_r.right() - pad - 76.0, sheet_r.top() + 4.0),
        vec2(76.0, 44.0),
    );
    if theme::button(
        ui,
        probe,
        close_r,
        "close-inspect",
        "Close",
        theme::TEXT,
        true,
        false,
    ) {
        s.inspect_sheet = false;
    }

    let lines = read::inspect_lines(&target_graph, status_key.as_deref(), spent);
    let text_font = theme::font_regular(12.0);
    let text_w = sheet_r.width() - pad * 2.0;
    let measured_text_h = theme::measure_read_lines(ui, text_w, &lines, &text_font);

    let body_top = sheet_r.top() + 52.0;
    let text_top = (sheet_r.bottom() - pad - measured_text_h).max(body_top + 150.0);
    let graph_r = Rect::from_min_max(
        pos2(sheet_r.left() + pad, body_top),
        pos2(sheet_r.right() - pad, text_top - 8.0),
    );

    let mut spec = GraphSpec::full(&target_graph);
    spec.status_root = status_key.is_some();
    spec.active = &view.active;
    spec.armed = &view.armed;
    spec.spent = &view.spent;
    spec.dim_inactive = true;
    spec.edge_captions = true;
    graph::paint_graph(ui, probe, &mut s.assets, graph_r, &spec);

    theme::paint_read_lines(
        ui,
        probe,
        pos2(sheet_r.left() + pad, text_top),
        text_w,
        &lines,
        text_font,
        theme::TEXT,
    );
    probe.pop_panel();
}
