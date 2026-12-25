//! Battle screen with wave-accurate playback, strict Pause freeze, source-to-target
//! wave pulses/arrows, unified state language, ATK/HP badges, and responsive inspection.
use super::Session;
use super::graph::{self, GraphSpec};
use super::read;
use super::rules;
use super::theme::{self, Probe};
use arena_core::constellation::{Beat, Event, Graph, NodeId, SourceId, Status, StatusId};
use bevy_egui::egui::{
    Align2, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};

pub const BEAT_SECONDS: f32 = 3.0;
pub const WAVE0_SECONDS: f32 = 1.4;
/// Elapsed timestamp representing a settled beat (past wave 0 and past the 300ms pulse).
pub const SETTLED_ELAPSED: f32 = 1.9;
const PULSE_SECONDS: f32 = 0.30;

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

#[derive(Clone, Debug)]
struct WaveArrow {
    source: SourceId,
    target: SourceId,
    color: Color32,
}

struct BeatView {
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    wave_index: usize,
    wave_elapsed: f32,
    hp: Vec<(SourceId, u16)>,
    statuses: Vec<Status>,
    /// Statuses consumed down to zero charges and gone after the visible wave(s).
    spent_statuses: Vec<Status>,
    /// Nodes firing in the visible wave (solid fill + halo).
    active: Vec<NodeId>,
    /// Statuses whose branches fire in the visible wave because an earlier wave spent them.
    causes: Vec<StatusId>,
    /// Live armed status roots on units (double-ring outline, never filled).
    armed: Vec<NodeId>,
    /// Roots of spent statuses (dimmed/desaturated + diagonal slash).
    spent: Vec<NodeId>,
    /// Distinct source -> target arrows for the visible wave.
    arrows: Vec<WaveArrow>,
    /// Primary damage/heal number placed beside the HP badge.
    numbers: Vec<CombatNumber>,
    /// Absorbed hit badge (`Blocked 1`) shown below Front ally badges.
    blocked: Vec<(SourceId, u16)>,
    narration: &'static str,
}

/// Derive statuses consumed in `events` that are no longer present in `remaining`.
pub fn spent_statuses_for<'a>(
    prev: Option<&Beat>,
    events: impl Iterator<Item = &'a Event>,
    remaining: &[Status],
) -> Vec<Status> {
    let mut out: Vec<Status> = Vec::new();
    let Some(prev_beat) = prev else {
        return out;
    };
    for ev in events {
        for c in &ev.consumed {
            if !remaining.iter().any(|s| s.id == c.status)
                && let Some(old) = prev_beat.statuses.iter().find(|s| s.id == c.status)
                && !out.iter().any(|s| s.id == old.id)
            {
                out.push(old.clone());
            }
        }
    }
    out
}

fn narration_for(beat_key: &str, in_wave0: bool) -> &'static str {
    match beat_key {
        "wound" => "Front ally loses 1 HP. Ally Hurt fires from Support.",
        "grant" if in_wave0 => "Support grants Shield 2 to Front ally.",
        "grant" => "Shield 2 grants Thorns 1. Both stay separate under Front ally.",
        "block" if in_wave0 => "Attacker strikes Front ally. Shield blocks 1 damage.",
        "block" => {
            "Shield blocks 1, so Heal +1 HP and Expose fire together. No HP lost, so Thorns waits."
        }
        _ => "Missile 2 spends Expose 1 for 4 damage. Shield 1 and Thorns 1 remain.",
    }
}

fn wave_arrows(events: &[Event], f: &super::model::Fixture) -> Vec<WaveArrow> {
    let mut out: Vec<WaveArrow> = Vec::new();
    for ev in events {
        if ev.source == ev.target {
            continue;
        }
        if out
            .iter()
            .any(|a| a.source == ev.source && a.target == ev.target)
        {
            continue;
        }
        let color = ev
            .node
            .map_or(theme::FOE_RING, |nid| theme::key_color(&f.node(nid).key));
        out.push(WaveArrow {
            source: ev.source,
            target: ev.target,
            color,
        });
    }
    out
}

/// Compute the visible wave state strictly from `(beat, elapsed)`, independent of `s.playing`.
fn build_beat_view(s: &Session) -> BeatView {
    let beat_idx = s.run.beat;
    let beat = &s.f.beats[beat_idx];
    let prev: Option<&Beat> = beat_idx.checked_sub(1).map(|i| &s.f.beats[i]);
    let graph = s.run.graph(&s.f);
    let in_wave0 = beat.waves.len() > 1 && s.elapsed < WAVE0_SECONDS;

    if !in_wave0 {
        let wave_index = beat.waves.len().saturating_sub(1);
        let wave_elapsed = if beat.waves.len() > 1 {
            (s.elapsed - WAVE0_SECONDS).max(0.0)
        } else {
            s.elapsed.max(0.0)
        };
        let statuses = beat.statuses.to_vec();
        let spent_statuses = spent_statuses_for(prev, beat.waves.iter().flatten(), &statuses);
        let spent: Vec<NodeId> = spent_statuses.iter().map(|st| st.root).collect();

        // Only the wave on screen fires. A root from the wave before returns to live.
        let shown = &beat.waves[wave_index];
        let causes = causing_statuses(beat, shown);
        let mut active: Vec<NodeId> = shown.iter().filter_map(|e| e.node).collect();
        // If a beat has a direct non-node wound event that wasn't absorbed, the Support trigger fires.
        if shown.iter().any(|e| e.node.is_none() && e.hp_delta < 0)
            && !active.contains(&graph.nodes[0].id)
        {
            active.push(graph.nodes[0].id);
        }
        // Light consumed status roots ONLY if the status is still live (not spent).
        for ev in shown {
            for c in &ev.consumed {
                if let Some(root) = status_root_by_id(prev, beat, c.status)
                    && !spent.contains(&root)
                    && !active.contains(&root)
                {
                    active.push(root);
                }
            }
        }
        let armed = armed_nodes(&statuses);
        let arrows = wave_arrows(shown, &s.f);
        let (numbers, blocked) = combat_readouts(beat.waves.iter().flatten(), &s.f);
        return BeatView {
            wave_index,
            wave_elapsed,
            hp: beat.hp.clone(),
            statuses,
            spent_statuses,
            active,
            causes,
            armed,
            spent,
            arrows,
            numbers,
            blocked,
            narration: narration_for(&beat.key, false),
        };
    }

    // Wave 0 of a multi-wave beat: start from previous beat's state and apply only wave 0.
    let mut hp = prev.map_or_else(|| beat.hp.clone(), |p| p.hp.clone());
    let mut statuses = prev.map_or_else(Vec::new, |p| p.statuses.to_vec());
    let mut active = Vec::new();
    let wave0 = &beat.waves[0];

    for ev in wave0 {
        if let Some(nid) = ev.node {
            if !active.contains(&nid) {
                active.push(nid);
            }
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
                let remaining_charges = st.charges.saturating_sub(c.charges);
                if remaining_charges > 0 && !active.contains(&st.root) {
                    active.push(st.root);
                }
                st.charges = remaining_charges;
            }
            statuses.retain(|st| st.charges > 0);
        }
    }
    let spent_statuses = spent_statuses_for(prev, wave0.iter(), &statuses);
    let spent: Vec<NodeId> = spent_statuses.iter().map(|st| st.root).collect();
    let armed = armed_nodes(&statuses);
    let arrows = wave_arrows(wave0, &s.f);
    let (numbers, blocked) = combat_readouts(wave0.iter(), &s.f);
    BeatView {
        wave_index: 0,
        wave_elapsed: s.elapsed.max(0.0),
        hp,
        statuses,
        spent_statuses,
        active,
        causes: Vec::new(),
        armed,
        spent,
        arrows,
        numbers,
        blocked,
        narration: narration_for(&beat.key, true),
    }
}

/// Serializable read-only snapshot of the visible battle wave for walk verification.
#[cfg(target_arch = "wasm32")]
pub fn probe_snapshot(s: &Session) -> serde_json::Value {
    let view = build_beat_view(s);
    serde_json::json!({
        "beat": s.run.beat,
        "wave_index": view.wave_index,
        "wave_elapsed": (view.wave_elapsed * 1000.0).round() / 1000.0,
        "hp": view.hp.iter().map(|(u, h)| [u.0, u32::from(*h)]).collect::<Vec<_>>(),
        "status_ids": view.statuses.iter().map(|st| [st.id.0, st.bearer.0, st.root.0, u32::from(st.charges)]).collect::<Vec<_>>(),
        "spent_status_ids": view.spent_statuses.iter().map(|st| [st.id.0, st.bearer.0, st.root.0]).collect::<Vec<_>>(),
        "active": view.active.iter().map(|n| n.0).collect::<Vec<_>>(),
        "spent": view.spent.iter().map(|n| n.0).collect::<Vec<_>>(),
        "arrows": view.arrows.iter().map(|a| [a.source.0, a.target.0]).collect::<Vec<_>>(),
        "narration": view.narration,
    })
}

/// Statuses spent in this beat by the direct cause of an event in `shown`.
fn causing_statuses(beat: &Beat, shown: &[Event]) -> Vec<StatusId> {
    beat.waves
        .iter()
        .flatten()
        .filter(|cause| shown.iter().any(|e| e.cause == Some(cause.id)))
        .flat_map(|cause| cause.consumed.iter().map(|c| c.status))
        .collect()
}

fn status_root_by_id(prev: Option<&Beat>, cur: &Beat, sid: StatusId) -> Option<NodeId> {
    prev.and_then(|b| b.statuses.iter().find(|s| s.id == sid))
        .or_else(|| cur.statuses.iter().find(|s| s.id == sid))
        .map(|s| s.root)
}

fn armed_nodes(statuses: &[Status]) -> Vec<NodeId> {
    let mut out = Vec::new();
    for st in statuses {
        if !out.contains(&st.root) {
            out.push(st.root);
        }
    }
    out
}

fn combat_readouts<'a>(
    events: impl Iterator<Item = &'a Event>,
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
        // 375x667 and 390x720: one column; field holds >=22px compact Shield + Thorns + badges + wave arrows,
        // and the inspect panel below holds the generated `read.rs` lines + quiet Open button.
        let ctrl_h = 44.0;
        let beats_h = 40.0;
        let narr_h = 38.0;
        let field_h = if bounds.height() < 630.0 {
            290.0
        } else {
            298.0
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
    let portrait_d = if wide {
        70.0
    } else if tiny {
        42.0
    } else {
        44.0
    };
    let max_compact = if wide { 1.32 } else { 1.0 };

    // Dedicated top corridor inside field_r for Support -> Attacker wave arc (clears role names).
    let arc_lane_h = if tiny {
        14.0
    } else if wide {
        18.0
    } else {
        15.0
    };
    let role_y = field_r.top() + arc_lane_h + 7.0;
    let portrait_y = role_y + if tiny { 10.0 } else { 12.0 } + portrait_d * 0.5;

    // Thin divider between Front ally and Attacker (below the top arc lane).
    let div_x = field_r.left() + col_w * 2.0;
    ui.painter().line_segment(
        [
            pos2(div_x, field_r.top() + arc_lane_h + 4.0),
            pos2(div_x, field_r.bottom() - 10.0),
        ],
        Stroke::new(1.0, theme::DIVIDER),
    );

    let mut unit_centers: Vec<(SourceId, Pos2)> = Vec::with_capacity(view.hp.len());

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
            pos2(cx, role_y),
            Align2::CENTER_CENTER,
            meta.role,
            theme::font_regular(if wide { 13.0 } else { 11.5 }),
            theme::MUTED,
        );

        // Portrait circle with embedded 160px RGBA render + colored ring (unobstructed!)
        let p_center = pos2(cx, portrait_y);
        unit_centers.push((unit, p_center));
        paint_unit_portrait(ui, s, i, p_center, portrait_d * 0.5, meta.ring);

        // Explicit ATK / HP badges below portrait + combat number beside HP badge, clear of art.
        let combat_num = view.numbers.iter().find(|n| n.target == unit);
        let badge_row_y = p_center.y + portrait_d * 0.5 + if wide { 14.0 } else { 11.5 };
        let badge_row_bot = paint_unit_stat_row(
            ui,
            probe,
            col_r,
            badge_row_y,
            meta.power,
            hp,
            combat_num,
            wide,
            tiny,
        );

        // Source / Blocked subline directly under the stat row.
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
        let sub_bot = if let Some((text, col)) = &subline {
            let sub_font = if tiny {
                theme::font_regular(9.5)
            } else if wide {
                theme::font_bold(11.5)
            } else {
                theme::font_regular(11.0)
            };
            let sr = theme::paint_text(
                ui,
                probe,
                pos2(cx, badge_row_bot + 8.0),
                Align2::CENTER_CENTER,
                text,
                sub_font,
                *col,
            );
            sr.bottom()
        } else {
            badge_row_bot
        };

        let under_top = sub_bot + if tiny { 4.0 } else { 6.0 };
        let under_bottom = col_r.bottom() - 4.0;
        let pad_x = if tiny { 2.0 } else { 6.0 };

        // Support: full compact build
        if unit == graph.owner {
            let nat = graph::compact_natural_size(&graph) * max_compact;
            let box_h = (nat.y + 22.0).clamp(44.0, (under_bottom - under_top).max(44.0));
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
                    if tiny {
                        s.inspect_sheet = true;
                    }
                },
            );
        }

        // Bearers: every status separately, never merged, with only remaining branches & charge.
        // Only mark nodes active inside a fragment if that status actually fired in the visible wave.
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
            let reserve = remain_after as f32 * if wide { 56.0 } else { 44.0 };
            let avail_h = (under_bottom - y - reserve).max(40.0);
            let target_h = if status.remaining.is_empty() {
                (if wide { 52.0_f32 } else { 42.0_f32 }).min(avail_h)
            } else {
                (nat.y + 22.0).clamp(44.0, avail_h)
            };
            let box_r = Rect::from_min_size(
                pos2(col_r.left() + pad_x, y),
                vec2(col_r.width() - pad_x * 2.0, target_h),
            );
            let selected = s.focus == Some(status.id);
            let caption = format!("{} {}", rules::display_name(&node.key), status.charges);
            let cap_col = theme::key_color(&node.key);
            let frag_active: &[NodeId] =
                if view.active.contains(&status.root) || view.causes.contains(&status.id) {
                    &view.active
                } else {
                    &[]
                };
            paint_fragment_box(
                ui,
                probe,
                box_r,
                &format!("inspect-{}", node.key),
                selected,
                |ui, probe, content| {
                    let mut spec = GraphSpec::compact(&frag);
                    spec.status_root = true;
                    spec.active = frag_active;
                    spec.armed = &view.armed;
                    // Live bearer fragments keep their remaining branches unslashed; spent slashes
                    // appear on the spent status itself and on Support's full build.
                    spec.spent = &[];
                    spec.dim_inactive = !frag_active.is_empty();
                    spec.max_compact_scale = max_compact;
                    graph::paint_graph(ui, probe, &mut s.assets, content, &spec);
                },
                &caption,
                cap_col,
                || {
                    s.focus = Some(status.id);
                    s.inspect_spent_expose = false;
                    if tiny {
                        s.inspect_sheet = true;
                    }
                },
            );
            y = box_r.bottom() + if tiny { 3.0 } else { 5.0 };
        }

        // Spent statuses on this unit (derived from consumed statuses that left the unit).
        for spent_st in view.spent_statuses.iter().filter(|st| st.bearer == unit) {
            let root_node = s.f.node(spent_st.root);
            let box_r = Rect::from_min_size(
                pos2(col_r.left() + pad_x, y),
                vec2(col_r.width() - pad_x * 2.0, 44.0),
            );
            let selected = s.inspect_spent_expose;
            let cid = format!("inspect-{}", root_node.key);
            let resp = theme::hit(ui, probe, &cid, box_r, Sense::click());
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
                format!("{} · spent", rules::display_name(&root_node.key)),
                theme::font_regular(if box_r.width() < 104.0 { 10.0 } else { 11.5 }),
                theme::MUTED,
            );
            probe.pop_panel();
            if resp.clicked() {
                s.focus = None;
                s.inspect_spent_expose = true;
                if tiny {
                    s.inspect_sheet = true;
                }
            }
            y = box_r.bottom() + 4.0;
        }
        probe.pop_panel();
    }

    // Paint wave source -> target arrows (and 300ms travelling pulse when not reduced-motion).
    paint_wave_arrows(
        ui,
        field_r,
        &unit_centers,
        portrait_d * 0.5,
        role_y,
        &view.arrows,
        view.wave_elapsed,
        s.reduced_motion,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_wave_arrows(
    ui: &Ui,
    field_r: Rect,
    unit_centers: &[(SourceId, Pos2)],
    p_radius: f32,
    role_y: f32,
    arrows: &[WaveArrow],
    wave_elapsed: f32,
    reduced_motion: bool,
) {
    let painter = ui.painter();
    let show_pulse = !reduced_motion && wave_elapsed < PULSE_SECONDS;
    let pulse_t = (wave_elapsed / PULSE_SECONDS).clamp(0.0, 1.0);

    for arrow in arrows {
        let Some(src_idx) = unit_centers.iter().position(|(u, _)| *u == arrow.source) else {
            continue;
        };
        let Some(dst_idx) = unit_centers.iter().position(|(u, _)| *u == arrow.target) else {
            continue;
        };
        if src_idx == dst_idx {
            continue;
        }
        let src_c = unit_centers[src_idx].1;
        let dst_c = unit_centers[dst_idx].1;
        let line_col = theme::with_alpha(arrow.color, 0.72);
        let head_col = theme::with_alpha(arrow.color, 0.92);

        if src_idx.abs_diff(dst_idx) == 1 {
            // Adjacent units: clean straight arrow between portrait rings, clear of role names & badges.
            let dir = if dst_c.x > src_c.x { 1.0 } else { -1.0 };
            let y = src_c.y - p_radius * 0.14;
            let p0 = pos2(src_c.x + dir * (p_radius + 6.0), y);
            let p1 = pos2(dst_c.x - dir * (p_radius + 6.0), y);
            if (p1.x - p0.x).abs() < 8.0 {
                continue;
            }
            let head_len = 6.5;
            let head_w = 3.8;
            let shaft_end = pos2(p1.x - dir * head_len * 0.85, y);
            painter.line_segment([p0, shaft_end], Stroke::new(1.6, line_col));
            let tri = vec![
                p1,
                pos2(p1.x - dir * head_len, y - head_w),
                pos2(p1.x - dir * head_len, y + head_w),
            ];
            painter.add(Shape::convex_polygon(tri, head_col, Stroke::NONE));

            if show_pulse {
                let pt = p0.lerp(p1, pulse_t);
                painter.circle_filled(pt, 7.5, theme::with_alpha(arrow.color, 0.28));
                painter.circle_filled(pt, 3.8, arrow.color);
            }
        } else {
            // Skip pair (e.g. Support -> Attacker): smooth quadratic arc in the clear top corridor
            // above all role names and well clear of Front ally.
            let start_y = role_y - 8.5;
            let p0 = pos2(src_c.x + 6.0, start_y);
            let p2 = pos2(dst_c.x - 6.0, start_y);
            let apex_y = field_r.top() + 3.5;
            // Control point so curve midpoint (0.25*p0 + 0.5*ctrl + 0.25*p2) hits `apex_y`.
            let ctrl = pos2((p0.x + p2.x) * 0.5, 2.0 * apex_y - start_y);
            let eval = |t: f32| -> Pos2 {
                let mt = 1.0 - t;
                pos2(
                    mt * mt * p0.x + 2.0 * mt * t * ctrl.x + t * t * p2.x,
                    mt * mt * p0.y + 2.0 * mt * t * ctrl.y + t * t * p2.y,
                )
            };
            let steps = 20;
            let mut pts = Vec::with_capacity(steps + 1);
            for k in 0..=steps {
                pts.push(eval(k as f32 / steps as f32));
            }
            painter.add(Shape::line(pts.clone(), Stroke::new(1.6, line_col)));

            let prev_pt = pts[steps - 1];
            let end_pt = pts[steps];
            let tangent = (end_pt - prev_pt).normalized();
            let perp = vec2(-tangent.y, tangent.x);
            let head_len = 6.5;
            let head_w = 3.8;
            let tri = vec![
                end_pt,
                end_pt - tangent * head_len + perp * head_w,
                end_pt - tangent * head_len - perp * head_w,
            ];
            painter.add(Shape::convex_polygon(tri, head_col, Stroke::NONE));

            if show_pulse {
                let pt = eval(pulse_t);
                painter.circle_filled(pt, 7.5, theme::with_alpha(arrow.color, 0.28));
                painter.circle_filled(pt, 3.8, arrow.color);
            }
        }
    }
}

fn paint_unit_portrait(
    ui: &Ui,
    s: &mut Session,
    unit_idx: usize,
    center: Pos2,
    radius: f32,
    ring_col: Color32,
) {
    ui.painter().circle_filled(
        center,
        radius + 2.5,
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
}

/// Render explicit `ATK X` and `HP Y` pills below the portrait, with any combat delta number
/// sitting cleanly beside the `HP` badge, completely clear of portrait art and column edges.
#[allow(clippy::too_many_arguments)]
fn paint_unit_stat_row(
    ui: &Ui,
    probe: &mut Probe,
    col_r: Rect,
    center_y: f32,
    power: u16,
    hp: u16,
    combat_num: Option<&CombatNumber>,
    wide: bool,
    tiny: bool,
) -> f32 {
    let badge_font = theme::font_bold(if wide {
        11.5
    } else if tiny {
        9.0
    } else {
        10.0
    });
    let badge_h = if wide {
        21.0
    } else if tiny {
        17.0
    } else {
        19.0
    };
    let pad_x = if wide {
        7.0
    } else if tiny {
        3.5
    } else {
        4.5
    };
    let atk_txt = format!("ATK {power}");
    let hp_txt = format!("HP {hp}");
    let atk_sz = ui
        .fonts_mut(|f| f.layout_no_wrap(atk_txt.clone(), badge_font.clone(), theme::PWR_GOLD))
        .size();
    let hp_sz = ui
        .fonts_mut(|f| f.layout_no_wrap(hp_txt.clone(), badge_font.clone(), theme::HP_RED))
        .size();
    let atk_w = atk_sz.x + pad_x * 2.0;
    let hp_w = hp_sz.x + pad_x * 2.0;
    let gap = if wide {
        5.0
    } else if tiny {
        2.5
    } else {
        3.5
    };

    let num_font = theme::font_bold(if wide {
        20.0
    } else if tiny {
        15.0
    } else {
        17.0
    });
    let num_w = combat_num.map_or(0.0, |n| {
        ui.fonts_mut(|f| f.layout_no_wrap(n.value.clone(), num_font.clone(), n.color))
            .size()
            .x
    });
    let num_gap = if combat_num.is_some() {
        if wide {
            6.0
        } else if tiny {
            3.0
        } else {
            4.0
        }
    } else {
        0.0
    };

    let total_w = atk_w + gap + hp_w + num_gap + num_w;
    let start_x = (col_r.center().x - total_w * 0.5)
        .max(col_r.left() + 2.0)
        .min((col_r.right() - 2.0 - total_w).max(col_r.left() + 2.0));

    let atk_r = Rect::from_min_size(
        pos2(start_x, center_y - badge_h * 0.5),
        vec2(atk_w, badge_h),
    );
    ui.painter().rect(
        atk_r,
        CornerRadius::same(6),
        theme::FIELD_BG,
        Stroke::new(1.3, theme::PWR_GOLD),
        StrokeKind::Inside,
    );
    theme::paint_text(
        ui,
        probe,
        atk_r.center(),
        Align2::CENTER_CENTER,
        atk_txt,
        badge_font.clone(),
        theme::PWR_GOLD,
    );

    let hp_r = Rect::from_min_size(
        pos2(atk_r.right() + gap, center_y - badge_h * 0.5),
        vec2(hp_w, badge_h),
    );
    ui.painter().rect(
        hp_r,
        CornerRadius::same(6),
        theme::FIELD_BG,
        Stroke::new(1.3, theme::HP_RED),
        StrokeKind::Inside,
    );
    theme::paint_text(
        ui,
        probe,
        hp_r.center(),
        Align2::CENTER_CENTER,
        hp_txt,
        badge_font,
        theme::HP_RED,
    );

    let mut row_bottom = hp_r.bottom();
    if let Some(num) = combat_num {
        let num_cx = (hp_r.right() + num_gap + num_w * 0.5).min(col_r.right() - num_w * 0.5 - 2.0);
        let nr = theme::paint_text(
            ui,
            probe,
            pos2(num_cx, center_y),
            Align2::CENTER_CENTER,
            num.value.clone(),
            num_font,
            num.color,
        );
        row_bottom = row_bottom.max(nr.bottom());
    }
    row_bottom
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
    let view = build_beat_view(s);
    probe.push_panel(r);
    theme::paint_wrapped(
        ui,
        probe,
        pos2(r.left() + 2.0, r.top() + 2.0),
        r.width() - 4.0,
        view.narration,
        theme::font_regular(if tiny { 11.5 } else { 12.5 }),
        theme::TEXT,
    );
    probe.pop_panel();
}

fn paint_transport(ui: &mut Ui, s: &mut Session, probe: &mut Probe, r: Rect) {
    let last = s.run.beat + 1 == s.f.beats.len();
    let gap = 6.0;
    if last {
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
            // Pause freezes `s.elapsed` and the visible wave identically; Resume continues from there.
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

struct Inspected {
    title: String,
    graph: Graph,
    status_key: Option<String>,
    state_label: Option<&'static str>,
    spent: bool,
    active: Vec<NodeId>,
    spent_nodes: Vec<NodeId>,
    fired_muted: Vec<NodeId>,
}

fn inspected_target(s: &Session, view: &BeatView) -> Inspected {
    let full = s.run.graph(&s.f);
    if s.inspect_spent_expose
        && let Some(spent_st) = view.spent_statuses.first()
    {
        let root_node = s.f.node(spent_st.root);
        // Include immediate fired child(ren) of the spent status from the full build.
        let child_ids: Vec<NodeId> = full
            .nodes
            .iter()
            .filter(|n| n.parent.is_some_and(|(p, _)| p == spent_st.root))
            .map(|n| n.id)
            .collect();
        let frag = rules::fragment_graph(&full, spent_st.root, &child_ids);
        let bearer = match spent_st.bearer.0 {
            1 => "Support",
            2 => "Front ally",
            _ => "Attacker",
        };
        return Inspected {
            title: format!("{bearer} · {} · spent", rules::display_name(&root_node.key)),
            graph: frag,
            status_key: Some(root_node.key.clone()),
            state_label: Some("spent"),
            spent: true,
            active: Vec::new(),
            spent_nodes: vec![spent_st.root],
            fired_muted: child_ids,
        };
    }
    if let Some(sid) = s.focus
        && let Some(st) = view.statuses.iter().find(|t| t.id == sid)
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
        let is_firing = view.active.contains(&st.root);
        let frag_active = if is_firing || view.causes.contains(&st.id) {
            view.active.clone()
        } else {
            Vec::new()
        };
        return Inspected {
            title: format!(
                "{bearer} · {} {}",
                rules::display_name(&root_node.key),
                st.charges
            ),
            graph: frag,
            status_key: Some(root_node.key.clone()),
            state_label: Some(if is_firing { "firing" } else { "live" }),
            spent: false,
            active: frag_active,
            spent_nodes: Vec::new(),
            fired_muted: Vec::new(),
        };
    }
    Inspected {
        title: "Support · Full build".into(),
        graph: full,
        status_key: None,
        state_label: None,
        spent: false,
        active: view.active.clone(),
        spent_nodes: view.spent.clone(),
        fired_muted: Vec::new(),
    }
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
    let insp = inspected_target(s, &view);
    let pad = 10.0;

    let text_w = r.width() - pad * 2.0;
    let body_top = r.top() + 46.0;
    let avail_h = (r.bottom() - body_top - pad).max(40.0);

    let mut lines = read::inspect_lines(
        &insp.graph,
        insp.status_key.as_deref(),
        insp.state_label,
        insp.spent,
        false,
    );
    let mut text_font = theme::font_regular(if r.width() < 380.0 { 11.5 } else { 12.0 });
    let mut measured_text_h = theme::measure_read_lines(ui, text_w, &lines, &text_font);
    if allow_open_sheet && measured_text_h > avail_h {
        text_font = theme::font_regular(10.5);
        measured_text_h = theme::measure_read_lines(ui, text_w, &lines, &text_font);
    }

    let min_graph_h = graph::full_min_height(&insp.graph);
    let fits_large = !allow_open_sheet
        && text_w >= graph::full_min_width(&insp.graph)
        && avail_h >= min_graph_h + measured_text_h + 12.0;

    // On desktop Full build (no single status root), include the first ability's shared effect line if room permits.
    if fits_large && insp.status_key.is_none() {
        let with_eff = read::inspect_lines(&insp.graph, None, None, false, true);
        let eff_h = theme::measure_read_lines(ui, text_w, &with_eff, &text_font);
        if avail_h >= min_graph_h + eff_h + 16.0 {
            lines = with_eff;
            measured_text_h = eff_h;
        }
    }

    let mut header_right_x = r.right() - pad;
    let two_buttons = allow_open_sheet && !fits_large && insp.status_key.is_some();
    let short_title = if two_buttons && r.width() < 410.0 {
        insp.title
            .split_once(" · ")
            .map_or(insp.title.as_str(), |(_, rest)| rest)
            .to_string()
    } else {
        insp.title.clone()
    };

    theme::paint_text(
        ui,
        probe,
        pos2(r.left() + pad, r.top() + 23.0),
        Align2::LEFT_CENTER,
        short_title,
        theme::font_bold(if two_buttons && r.width() < 410.0 {
            13.0
        } else {
            14.0
        }),
        theme::GOLD,
    );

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
    if insp.status_key.is_some() {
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
        let mut spec = GraphSpec::full(&insp.graph);
        spec.status_root = insp.status_key.is_some();
        spec.active = &insp.active;
        spec.armed = &view.armed;
        spec.spent = &insp.spent_nodes;
        spec.fired_muted = &insp.fired_muted;
        spec.dim_inactive = !insp.active.is_empty();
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
    let view = build_beat_view(s);
    let insp = inspected_target(s, &view);
    let open_r = Rect::from_min_size(
        pos2(r.right() - 72.0, r.top() + 2.0),
        vec2(70.0, r.height() - 4.0),
    );
    theme::paint_text(
        ui,
        probe,
        pos2(r.left() + 10.0, r.center().y),
        Align2::LEFT_CENTER,
        insp.title,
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
    let insp = inspected_target(s, &view);

    let sheet_r = if tiny {
        Rect::from_min_max(pos2(bounds.left(), bounds.top() + 40.0), bounds.max)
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
        insp.title,
        theme::font_bold(13.5),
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

    let lines = read::inspect_lines(
        &insp.graph,
        insp.status_key.as_deref(),
        insp.state_label,
        insp.spent,
        false,
    );
    let text_font = theme::font_regular(11.5);
    let text_w = sheet_r.width() - pad * 2.0;
    let measured_text_h = theme::measure_read_lines(ui, text_w, &lines, &text_font);

    let body_top = sheet_r.top() + 52.0;
    let text_top = (sheet_r.bottom() - pad - measured_text_h).max(body_top + 150.0);
    let graph_r = Rect::from_min_max(
        pos2(sheet_r.left() + pad, body_top),
        pos2(sheet_r.right() - pad, text_top - 8.0),
    );

    let mut spec = GraphSpec::full(&insp.graph);
    spec.status_root = insp.status_key.is_some();
    spec.active = &insp.active;
    spec.armed = &view.armed;
    spec.spent = &insp.spent_nodes;
    spec.fired_muted = &insp.fired_muted;
    spec.dim_inactive = !insp.active.is_empty();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;

    #[test]
    fn pause_freezes_wave_and_spent_derives_without_key_hardcode() {
        let mut s = Session::new("block", "");
        s.run.beat = 2; // Block (2 waves)
        s.elapsed = 0.4;
        s.playing = true;
        let playing_w0 = build_beat_view(&s);
        assert_eq!(playing_w0.wave_index, 0);
        assert!(!playing_w0.narration.contains("Heal"));
        assert!(!playing_w0.narration.contains("Expose"));

        // Pausing must freeze the exact same wave state (never jump to wave 1).
        s.playing = false;
        let paused_w0 = build_beat_view(&s);
        assert_eq!(paused_w0.wave_index, 0);
        assert_eq!(paused_w0.hp, playing_w0.hp);
        assert_eq!(paused_w0.statuses, playing_w0.statuses);
        assert_eq!(paused_w0.active, playing_w0.active);
        assert_eq!(paused_w0.narration, playing_w0.narration);

        // Each wave fills only what fires in it. Shield returns to live while its branches fire.
        assert_eq!(paused_w0.active, vec![NodeId(1)]);
        s.elapsed = WAVE0_SECONDS;
        let block_w1 = build_beat_view(&s);
        assert_eq!(block_w1.active, vec![NodeId(3), NodeId(4)]);
        assert_eq!(block_w1.causes, vec![StatusId(11)]);
        assert!(block_w1.armed.contains(&NodeId(1)));
        s.select_beat(1);
        assert_eq!(build_beat_view(&s).active, vec![NodeId(2)]);

        // Beat 3 (Hit): Expose (status 13, root 4) is derived as spent, NOT active,
        // while Missile (node 5) is active and Shield 1 + Thorns 1 remain armed.
        s.select_beat(3);
        let hit = build_beat_view(&s);
        assert_eq!(hit.spent, vec![NodeId(4)]);
        assert_eq!(hit.active, vec![NodeId(5)]);
        assert_eq!(hit.armed, vec![NodeId(1), NodeId(2)]);
    }
}
