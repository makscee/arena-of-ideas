//! The recorded exchange uses the arena timeline and a separate presentation clock.
use super::graph::{self, GraphSpec, status_fragment_graph};
use super::model::Fixture;

use super::rules;
use super::theme::{self, Probe, hud_button, tokens};
use super::{
    Session,
    pace::{Clock, Settings},
};
use arena::{
    field_layout::{Field, Lineup},
    strike_fx,
    unit_visual::{self, BADGE_OFFSET, BADGE_RADIUS, rarity_linear},
};
use arena_core::{
    constellation::{Graph, NodeId, SourceId, Status, StatusId, Statuses, combat::Kind, playback},
    director::BattleConfig,
    tier_one::Slot,
    timeline::{ActiveCurve, BattleTimeline, BeatKind, StrikeSpec, UnitSample},
};
use bevy::prelude::Vec2 as BevyVec2;
use bevy_egui::egui::{
    Align2, Color32, CornerRadius, Key, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

pub use playback::Body as UnitSlotInfo;

pub const BATTLE_UNITS: [UnitSlotInfo; 3] = [
    UnitSlotInfo {
        source_id: SourceId(2),
        slot: Slot(0, 0),
        hero_name: "Morbid",
    },
    UnitSlotInfo {
        source_id: SourceId(1),
        slot: Slot(0, 1),
        hero_name: "Protector",
    },
    UnitSlotInfo {
        source_id: SourceId(3),
        slot: Slot(1, 0),
        hero_name: "Redirector",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectTarget {
    Log,
    Unit(SourceId),
    Cast(SourceId, SourceId),
    Status(StatusId),
    SpentStatus(StatusId),
}

/// Pure, deterministic view of the battle at one exact timeline timestamp `t`.
#[derive(Clone, Debug)]
pub struct BattleMoment {
    pub time: f32,
    pub beat_index: usize,

    pub hp: Vec<(SourceId, u16)>,
    pub statuses: Statuses,
    pub spent_statuses: Vec<Status>,
    pub active: Vec<NodeId>,
    /// The blocking status. It fires without its trigger, so its arrow stays quiet.
    pub blocking: Vec<NodeId>,
    pub armed: Vec<NodeId>,
    /// Units involved in the currently firing wave. Empty at rest -> all units at full brightness.
    pub active_units: Vec<SourceId>,
    pub fired: Vec<NodeId>,
}

impl BattleMoment {
    pub fn unit_dim_alpha(&self, id: SourceId) -> f32 {
        if self.active_units.is_empty() || self.active_units.contains(&id) {
            1.0
        } else {
            tokens::inactive_unit_alpha()
        }
    }
}

/// Native timeline and presentation timestamps for the selected fight.
pub struct BattleEngine {
    pub clock: Clock,
    pub settings: Settings,
    pub timeline: BattleTimeline,
    pub spec: StrikeSpec,
    pub config: BattleConfig,
    pub total_duration: f32,
    actions: Vec<Action>,
    units: Vec<UnitSlotInfo>,
    lineup: [usize; 2],
    // Summons can grow a line from five bodies to several dozen. Keep the
    // formation at normal scale and allow inspection of the rear ranks.
    first_rank: usize,
    paged: bool,
    live_record: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Badge {
    Hp(i64),
    Gain(NodeId, u16, StatusId),
    Block(NodeId, u16),
    Double(NodeId),
}

#[derive(Default)]
struct Action {
    cast: f32,
    launch: f32,
    land: f32,
    end: f32,
    focus: f32,
    strike: bool,
    shift: bool,
    casts: Vec<Cast>,
    // Cast panels group by actor. Separate grants can share both that actor
    // and a root node, so fragment highlights need their own identity.
    application_nodes: std::collections::BTreeMap<StatusId, Vec<NodeId>>,
    label: String,
    active: Vec<NodeId>,
    blocking: Vec<NodeId>,
    units: Vec<SourceId>,
    live: Statuses,
    spent: Vec<Status>,
    badges: Vec<(SourceId, Badge)>,
}

impl Action {
    fn highlights(&self, id: StatusId) -> &[NodeId] {
        self.application_nodes.get(&id).map_or(&[], Vec::as_slice)
    }

    fn deposit(&self, cfg: &Settings) -> f32 {
        (self.land + cfg.punch + cfg.badge_hold + cfg.drop_time).min(self.end - 0.02)
    }
}

mod log;
#[cfg(test)]
mod presentation;
mod report;
use report::{Cast, recorded_actions};

impl BattleEngine {
    pub fn compile(f: &Fixture) -> Self {
        Self::with_settings(f, Settings::default())
    }
    pub fn with_settings(f: &Fixture, settings: Settings) -> Self {
        let spec = StrikeSpec::default();
        let config = BattleConfig::default();
        let flights = playback::flights(&f.report);
        let mut actions = recorded_actions(f, &flights);
        let timeline = playback::compile(&f.teams, &f.report, &flights, spec, config);
        let lineup = timeline.max_counts;
        let clock = Clock::new(&timeline.beats, &settings);
        let mut landings = clock.beats.iter().filter(|b| {
            matches!(
                b.kind,
                BeatKind::StrikeContact | BeatKind::WaveImpact { .. } | BeatKind::StepUp
            )
        });
        for action in &mut actions {
            let hit = landings.next().expect("timeline landing for report beat");
            action.land = hit.start;
            let phase = |kind| {
                clock
                    .beats
                    .iter()
                    .find(|b| b.round == hit.round && b.kind == kind)
                    .unwrap()
            };
            (action.launch, action.end) = match hit.kind {
                BeatKind::StrikeContact => (hit.start, phase(BeatKind::StrikeRecoil).end),
                BeatKind::StepUp => (hit.start, hit.end),
                BeatKind::WaveImpact { wave } => {
                    (phase(BeatKind::WaveFlight { wave }).start, hit.end)
                }
                _ => unreachable!(),
            };
            action.cast = match hit.kind {
                BeatKind::WaveImpact { wave } => phase(BeatKind::WaveCast { wave }).start,
                _ => action.launch,
            };
            assert_eq!(action.shift, hit.kind == BeatKind::StepUp);
            assert_eq!(action.strike, hit.kind == BeatKind::StrikeContact);
            action.focus = if action
                .badges
                .iter()
                .any(|(_, b)| matches!(b, Badge::Gain(..)))
            {
                (action.deposit(&settings) + 0.01).min(action.end - 0.005)
            } else {
                hit.focus
            };
        }
        assert!(landings.next().is_none());
        let total_duration = clock.presentation(timeline.total);
        Self {
            clock,
            settings,
            timeline,
            spec,
            config,
            total_duration,
            actions,
            units: f.units.clone(),
            lineup: lineup.map(|n| n.min(5)),
            first_rank: 0,
            paged: lineup.into_iter().any(|n| n > 5),
            live_record: f.live_record,
        }
    }

    pub fn landed(&self, index: usize, time: f32) -> bool {
        time >= self.actions[index].land
    }
    fn landing_at(&self, t: f32) -> Option<&Action> {
        self.actions.iter().find(|a| a.land <= t && t < a.end)
    }

    fn pending_statuses(&self, t: f32) -> Vec<StatusId> {
        self.landing_at(t)
            .filter(|a| t < a.deposit(&self.settings))
            .into_iter()
            .flat_map(|a| {
                a.badges.iter().filter_map(|(_, b)| match b {
                    Badge::Gain(_, _, id) => Some(*id),
                    _ => None,
                })
            })
            .collect()
    }

    pub fn beat_focus_time(&self, beat_idx: usize) -> f32 {
        self.actions[beat_idx].focus
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    fn mid_flight(&self) -> Vec<f32> {
        self.actions
            .iter()
            .filter(|a| !a.strike && !a.shift)
            .map(|a| (a.land + a.launch) * 0.5)
            .collect()
    }

    pub fn sample_unit(&self, slot: Slot, t: f32) -> UnitSample {
        let clamped = self.clock.game(t).clamp(0.0, self.timeline.total);
        let mut sample = self.timeline.sample_unit(slot.0, slot.1, clamped);
        if self.paged {
            sample.rank -= self.first_rank as f32;
            sample.visible &= Self::in_page(sample.rank);
        }
        sample
    }

    fn in_page(rank: f32) -> bool {
        (-0.5..4.5).contains(&rank)
    }

    fn ranks_at(&self, time: f32) -> usize {
        let board = self.timeline.board_at(self.clock.game(time));
        board.order[0].len().max(board.order[1].len())
    }

    fn turn_page(&mut self, time: f32) {
        let count = self.ranks_at(time);
        self.first_rank = if self.first_rank + 5 < count {
            self.first_rank + 5
        } else {
            0
        };
    }

    pub fn active_curves(&self, t: f32) -> Vec<ActiveCurve> {
        let clamped = self.clock.game(t).clamp(0.0, self.timeline.total);
        let mut curves = self.timeline.sample_curves(clamped);
        if self.paged {
            curves.retain(|c| {
                [c.from, c.to]
                    .iter()
                    .all(|slot| Self::in_page(self.sample_unit(*slot, t).rank))
            });
        }
        curves
    }

    pub fn pose_sample(&self, slot: Slot, time: f32, reduced_motion: bool) -> UnitSample {
        let mut s = self.sample_unit(slot, time);
        if reduced_motion {
            s.front_distance = None;
            s.stretch = [1.0; 2];
            s.scale = 1.0;
            s.rotation = 0.0;
            s.hop = 0.0;
            s.jitter_y = 0.0;
            s.flash = 0.0;
            s.lunge_trail = 0.;
            s.cast_glow = 0.;
            s.pain_flash = 0.0;
            s.buff_ring = 0.0;
            s.hp_punch = 0.0;
            s.pwr_punch = 0.0;
            s.survive_pulse = 0.0;
        }
        s
    }

    pub fn impact_shake_y(&self, t: f32, reduced_motion: bool) -> f32 {
        if reduced_motion {
            return 0.0;
        }
        let clamped = self.clock.game(t).clamp(0.0, self.timeline.total);
        self.timeline.sample_impact(clamped).shake_y
    }

    /// Pure deterministic moment derived strictly from `t` (independent of `playing`).
    pub fn moment_at(&self, t: f32) -> BattleMoment {
        let t = t.clamp(0.0, self.total_duration);

        let started = self.actions.partition_point(|a| a.cast <= t);
        let beat_index = started.saturating_sub(1);
        let action = &self.actions[beat_index];
        let board = self.timeline.board_at(self.clock.game(t));
        let mut hp: Vec<_> = self
            .units
            .iter()
            .filter_map(|u| {
                board.units[u.slot.0]
                    .get(u.slot.1)
                    .map(|v| (u.source_id, v.stats().health))
            })
            .collect();
        hp.sort_by_key(|u| u.0);
        let landed = self.actions.iter().rev().find(|a| a.land <= t);
        let statuses = landed.map(|a| a.live.clone()).unwrap_or_default();
        let spent_statuses = landed
            .filter(|a| t < a.end)
            .map(|a| a.spent.clone())
            .unwrap_or_default();
        let mut fired = Vec::new();
        let mut active = Vec::new();
        let mut active_units = Vec::new();
        let mut blocking = Vec::new();
        if started > 0
            && !action.shift
            && (t < action.end
                || self
                    .actions
                    .get(started)
                    .is_some_and(|a| !a.strike && !a.shift))
        {
            active.clone_from(&action.active);
            active_units.clone_from(&action.units);
            blocking.clone_from(&action.blocking);
            let start = self.actions[..=beat_index]
                .iter()
                .rposition(|a| a.strike)
                .unwrap();
            for a in &self.actions[start..beat_index] {
                fired.extend_from_slice(&a.active);
            }
        }
        let mut armed = Vec::new();
        for st in &statuses {
            if !armed.contains(&st.root) {
                armed.push(st.root);
            }
        }

        BattleMoment {
            time: t,
            beat_index,

            hp,
            statuses,
            spent_statuses,
            active,
            blocking,
            armed,
            active_units,
            fired,
        }
    }

    /// Step to the previous or next timeline beat focus (matches `< Beat` / `Beat >`).
    pub fn step_fixture_beat(&self, current_t: f32, forward: bool) -> (usize, f32) {
        let eps = tokens::beat_step_tolerance();
        if forward {
            for (idx, ft) in self.actions.iter().map(|a| a.focus).enumerate() {
                if ft > current_t + eps {
                    return (idx, ft);
                }
            }
            (self.actions.len() - 1, self.total_duration)
        } else {
            for (idx, ft) in self.actions.iter().map(|a| a.focus).enumerate().rev() {
                if ft < current_t - eps {
                    return (idx, ft);
                }
            }
            (0, 0.)
        }
    }
}

pub fn unit_info_for_source(id: SourceId) -> Option<&'static UnitSlotInfo> {
    BATTLE_UNITS.iter().find(|u| u.source_id == id)
}

pub fn unit_ring_linear(_slot: Slot) -> [f32; 3] {
    rarity_linear(0)
}

// Enough room for the title, stat orbs and close button on a short branch.
fn compact_inspect_width() -> f32 {
    tokens::unit_width() + tokens::touch_size() + tokens::card_pad()
}

fn short_stage(height: f32) -> bool {
    height < tokens::phone_inspect_height() + tokens::touch_size() * 2.
}

// Equal widths can round the left and right limits in opposite directions.
fn lane_center(x: f32, l: f32, r: f32, width: f32) -> f32 {
    let room = ((r - l - width) * 0.5).max(0.);
    let mid = (l + r) * 0.5;
    x.clamp(mid - room, mid + room)
}

impl BattleEngine {
    pub fn field(&self, stage: BevyVec2) -> Field {
        self.formation(stage).0
    }

    // Compute the same immutable field for the shader, effects, controls
    // and inspection. The gutter is present even with the card closed.
    fn formation(&self, stage: BevyVec2) -> (Field, f32) {
        use arena::field_layout::{MARGIN, PITCH};
        use arena_core::timeline::HOME;

        let ordinary = Field::new(stage, &Lineup(self.lineup));
        if self.live_record && short_stage(stage.y) {
            let radius = (stage.y * 0.082).min(ordinary.radius);
            return (
                Field::row(stage * BevyVec2::new(0.5, 0.5), radius, self.lineup),
                0.,
            );
        }
        if ordinary.stacked {
            return (ordinary, 0.);
        }
        let longest = self.lineup[0].max(self.lineup[1]);
        if longest <= 2 {
            if short_stage(stage.y) {
                return (
                    Field::row(
                        stage * BevyVec2::new(0.5, 0.56),
                        ordinary.radius.min(stage.y * 0.105),
                        self.lineup,
                    ),
                    0.,
                );
            }
            if stage.x >= tokens::wide_layout() {
                // Compact formations have room for a full tree on the right.
                // Use each team's actual depth rather than mirroring the
                // longer team into empty space behind the shorter one.
                let [left, right] = self
                    .lineup
                    .map(|n| HOME + MARGIN + n.saturating_sub(1) as f32 * PITCH);
                let gap = tokens::hud_gap();
                let card = (stage.x - (left + right) * ordinary.radius - 3. * gap)
                    .clamp(tokens::narrow_card(), tokens::inspect_card_width_desktop());
                let gutter = card + 3. * gap;
                let width = stage.x - gutter;
                let radius = (width / (left + right)).min(ordinary.radius);
                let center = BevyVec2::new((width + (left - right) * radius) * 0.5, stage.y * 0.5);
                return (Field::row(center, radius, self.lineup), gutter);
            }
            return (ordinary, 0.);
        }
        // Keep both teams on one baseline so every actor has open space above.
        let span = 2. * (HOME + MARGIN + (longest - 1) as f32 * PITCH);
        (
            Field::row(
                stage * BevyVec2::new(0.5, 0.56),
                (stage.x * 0.97 / span).min(stage.y * 0.105),
                self.lineup,
            ),
            0.,
        )
    }
}

/// Serializable read-only snapshot exported in `window.arenaReview.battle_view`.
#[cfg(target_arch = "wasm32")]
pub fn probe_snapshot(s: &Session) -> serde_json::Value {
    let m = s.battle.moment_at(s.battle_time);
    let strip_nodes: Vec<_> = (if s.f.live_record {
        &s.f.report.replay.graphs[0]
    } else {
        &s.f.build
    })
    .nodes
    .iter()
    .map(|node| {
        serde_json::json!({
            "key": node.key,
            "firing": m.active.contains(&node.id),
            "fired": m.fired.contains(&node.id),
        })
    })
    .collect();
    let game = s.battle.clock.game(s.battle_time);
    let impact = s.battle.timeline.sample_impact(game);
    serde_json::json!({
        "time": (m.time * 1000.0).round() / 1000.0,
        "total": (s.battle.total_duration * 1000.0).round() / 1000.0,
        "speed": s.battle_speed,
        "clock": game,
        "fx": {
            "hitstop": impact.in_hitstop && !s.reduced_motion,
            "contact": impact.active && !s.reduced_motion,
            "streak": s.f.units.iter().any(|u| s.battle.pose_sample(u.slot, s.battle_time, s.reduced_motion).lunge_trail > 0.01)
        },
        "holds":[s.battle.settings.strike_hold,s.battle.settings.wave_hold],
        "mid_flight": s.battle.mid_flight(),
        "reduced_motion": s.reduced_motion,
        "beat": m.beat_index,
        "landings":s.battle.actions.iter().map(|a|a.land).collect::<Vec<_>>(),
        "winner":s.f.report.winner,
        "exited":s.battle_exit,
        "lines":s.f.report.frames[m.beat_index].lines,
        "unit_names":s.f.units.iter().map(|u|(u.source_id,u.hero_name,u.slot.0,theme::house_rgb(u.ability()))).collect::<Vec<_>>(),
        "curves":s.battle.active_curves(m.time).len(),
        "events":s.f.beats()[m.beat_index].waves.iter().flatten().filter(|_|s.battle.landed(m.beat_index,m.time)).map(|e|(e,&s.f.report.details[&e.id])).collect::<Vec<_>>(),
        "phases":s.battle.clock.beats.iter().map(|b|(&b.label,b.focus)).collect::<Vec<_>>(),
        "hp": m.hp.iter().map(|(u, h)| [u.0, u32::from(*h)]).collect::<Vec<_>>(),
        "pending":s.battle.pending_statuses(m.time).first().map(|id|id.0),
        "pending_ids":s.battle.pending_statuses(m.time),
        "casts": s.battle.actions[m.beat_index].casts.iter().filter(|_|!m.active.is_empty()).map(|c| (c.actor,c.source,&c.nodes)).collect::<Vec<_>>(),
        "cast_starts":s.battle.actions.iter().map(|a|a.cast).collect::<Vec<_>>(),
        "launches":s.battle.actions.iter().map(|a|a.launch).collect::<Vec<_>>(),
        "focus":s.battle.actions.iter().map(|a|a.focus).collect::<Vec<_>>(),
        "status_ids": m.statuses.iter().map(|st| [st.id.0, st.bearer.0, st.root.0, u32::from(st.charges)]).collect::<Vec<_>>(),
        "spent_status_ids": m.spent_statuses.iter().map(|st| [st.id.0, st.bearer.0, st.root.0]).collect::<Vec<_>>(),
        "active": m.active.iter().map(|n| n.0).collect::<Vec<_>>(),
        "armed": m.armed.iter().map(|n| n.0).collect::<Vec<_>>(),
        "spent": m.spent_statuses.iter().map(|st| st.root.0).collect::<Vec<_>>(),
        "active_units": m.active_units.iter().map(|u| u.0).collect::<Vec<_>>(),
        "strip_nodes": strip_nodes,
        "inspect_open": s.battle_inspect.is_some(),
        "inspect_status": match s.battle_inspect { Some(InspectTarget::Status(id)) => Some(id.0), _ => None },
        "inspect_pinned": s.battle_inspect_pinned,
        "was_playing_before_inspect": s.battle_was_playing_before_inspect,
    })
}

/// Helper to open inspection cleanly (pausing playback and remembering if it was playing).
fn open_inspect(s: &mut Session, target: InspectTarget, pinned: bool) {
    if s.battle_inspect.is_none() {
        s.battle_was_playing_before_inspect = s.playing;
    }
    if s.battle_inspect != Some(target) {
        s.inspection = Default::default();
    }
    s.playing = false;
    s.battle_inspect = Some(target);
    if pinned {
        s.battle_inspect_pinned = true;
    }
}

/// Helper to close inspection cleanly (resuming ONLY if it was playing beforehand).
pub fn close_inspect(s: &mut Session) {
    if s.battle_inspect.is_some() {
        s.inspection = Default::default();
        s.battle_inspect = None;
        s.battle_inspect_pinned = false;
        if s.battle_was_playing_before_inspect {
            s.playing = true;
        }
        s.battle_was_playing_before_inspect = false;
    }
}

/// Full-screen real-engine Battle UI (painted directly over transparent `CentralPanel` on black field).
pub fn show_battle(ui: &mut Ui, s: &mut Session, probe: &mut Probe, screen: Rect) {
    // Keyboard shortcuts matching today's battle (Space = Replay, P = Pause, [ / ] = Beat step).
    let (k_space, k_pause, k_prev, k_next) = ui.ctx().input(|i| {
        (
            i.key_pressed(Key::Space),
            i.key_pressed(Key::P),
            i.key_pressed(Key::OpenBracket),
            i.key_pressed(Key::CloseBracket),
        )
    });
    if k_space {
        restart(s);
    }
    if k_pause {
        if s.battle_inspect.is_some() {
            close_inspect(s);
        } else if s.battle_time >= s.battle.total_duration {
            s.battle_time = 0.0;
            s.run.beat = 0;
            s.playing = true;
        } else {
            s.playing = !s.playing;
        }
    }
    if k_prev {
        step(s, false);
    }
    if k_next {
        step(s, true);
    }

    let stage = BevyVec2::new(screen.width(), screen.height());
    let (field, gutter) = s.battle.formation(stage);
    let field_right = screen.right() - gutter;

    let wide = screen.width() >= tokens::wide_layout();

    let steps_below = field.stacked && !wide;
    let header_bottom = paint_battle_header(ui, s, probe, screen, wide, steps_below);
    if s.run.screen != super::model::Screen::Battle {
        return;
    }
    let seek_top = paint_battle_seekbar(ui, s, probe, screen)
        - if steps_below {
            tokens::battle_btn_h_phone() + tokens::hud_gap()
        } else {
            0.
        };
    if s.battle.first_rank != 0
        && (s.playing || s.battle.first_rank >= s.battle.ranks_at(s.battle_time))
    {
        s.battle.first_rank = 0;
    }
    // A seek or step must change the graph, stats, and shader sample on this frame.
    let moment = s.battle.moment_at(s.battle_time);
    s.run.beat = moment.beat_index;

    // 3. Real game gold PWR & red HP orbs on every unit (via `unit_visual::paint_stats`),
    //    with active-unit dimming applied consistently.
    let mut unit_hit_rects: Vec<(SourceId, Pos2, f32)> = Vec::new();
    let mut unit_resting_x: Vec<(SourceId, f32, f32, f32)> = Vec::new();
    if !s.reduced_motion {
        for info in &s.f.units {
            let sample = s.battle.sample_unit(info.slot, s.battle_time);
            if let Some(pose) = field.pose_for_sample(info.slot.0, &sample, s.battle.spec.weight) {
                strike_fx::lunge(
                    ui.painter(),
                    &field,
                    info.slot.0,
                    pose,
                    &sample,
                    s.battle.spec.weight,
                    theme::key_color(info.ability()),
                );
            }
        }
        strike_fx::contact(
            ui.painter(),
            &field,
            stage,
            s.battle
                .timeline
                .sample_impact(s.battle.clock.game(s.battle_time)),
            s.battle.spec.anticipation,
        );
    }

    for info in &s.f.units {
        let sample = s
            .battle
            .pose_sample(info.slot, s.battle_time, s.reduced_motion);
        let Some(pose) = field.pose_for_sample(info.slot.0, &sample, s.battle.spec.weight) else {
            continue;
        };
        let dim = moment.unit_dim_alpha(info.source_id);
        if let Some(donor) = s.f.teams[info.slot.0]
            .get(info.slot.1)
            .and_then(|u| u.donors.last().filter(|_| u.donors.len() > 1))
        {
            let parents = [
                theme::key_color(info.ability()),
                theme::key_color(&s.f.node(donor.node).key),
            ];
            exchange::paint_fused_frame(ui, pose, parents, dim * sample.alpha);
        }
        if sample.stat_alpha > tokens::badge_cutoff() {
            let badge_alpha =
                sample.stat_alpha * sample.alpha.clamp(tokens::min_badge_alpha(), 1.0) * dim;
            if field.stacked {
                // In the small rings the shader rim can run underneath the
                // digits, particularly while contact stretches the sprite.
                for point in pose.badge_centers() {
                    ui.painter().circle_filled(
                        pos2(point.x, point.y),
                        pose.radius * BADGE_RADIUS * 0.83,
                        theme::with_alpha(unit_visual::BG_ORB, sample.stat_alpha * sample.alpha),
                    );
                }
            }
            // Feast can grow HP into four digits. Keep the ordinary digit
            // size on phones and extend only the backing to fit the number.
            let health = sample.state.stats().health;
            if health >= 100 {
                let pos = pose.badge_centers()[1];
                let font = unit_visual::badge_font(pose.radius)
                    * (1. + 0.36 * sample.hp_punch + 0.16 * sample.survive_pulse);
                let width = health.to_string().len() as f32 * font * 0.62;
                let height = (pose.radius * BADGE_RADIUS * 2.).max(font + 3.);
                let bounds = Rect::from_center_size(pos2(pos.x, pos.y), vec2(width + 5., height));
                ui.painter().rect(
                    bounds,
                    height * 0.5,
                    theme::with_alpha(unit_visual::BG_ORB, badge_alpha),
                    Stroke::new(1., theme::with_alpha(unit_visual::ORB_HP, badge_alpha)),
                    StrokeKind::Inside,
                );
            }
            unit_visual::paint_battle_stats(ui.painter(), pose, &sample, badge_alpha);
            for p in pose.badge_centers() {
                probe.orbs.push((
                    p.x,
                    p.y,
                    pose.radius * BADGE_RADIUS * pose.stretch.max_element(),
                ));
            }
        }

        unit_hit_rects.push((
            info.source_id,
            pos2(pose.center.x, pose.center.y),
            pose.radius,
        ));

        // Graphs follow their unit's resting slot (`field.rank_pos`), NEVER the lunge, and fade on death.
        let rest = field.rank_pos(info.slot.0, sample.rank);
        let orb_bottom = rest.y + field.radius * (BADGE_OFFSET + BADGE_RADIUS);
        let fade_alpha = sample.stat_alpha * sample.alpha * dim;
        unit_resting_x.push((info.source_id, rest.x, orb_bottom, fade_alpha));
    }

    // Compute non-overlapping Voronoi horizontal lanes for the moving slots so under-unit graphs
    // and status rows NEVER collide with neighbors or leave the screen at 320..1280.
    unit_resting_x.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.1.total_cmp(&b.1)));
    let mut lane_for_unit: Vec<(SourceId, f32, f32, f32, f32, f32)> = Vec::new();
    for i in 0..unit_resting_x.len() {
        let (sid, cx, orb_bot, alpha) = unit_resting_x[i];
        let left = if i == 0 || unit_resting_x[i - 1].2 != orb_bot {
            screen.left() + tokens::lane_margin()
        } else {
            (unit_resting_x[i - 1].1 + cx) * 0.5 + tokens::lane_gap()
        };
        let right = if i + 1 == unit_resting_x.len() || unit_resting_x[i + 1].2 != orb_bot {
            field_right - tokens::lane_margin()
        } else {
            (cx + unit_resting_x[i + 1].1) * 0.5 - tokens::lane_gap()
        };
        lane_for_unit.push((sid, cx, orb_bot, alpha, left, right));
    }

    let pending: std::collections::BTreeSet<_> = s
        .battle
        .pending_statuses(s.battle_time)
        .into_iter()
        .collect();
    let mut destinations = std::collections::BTreeMap::new();

    // 4. Resting under-unit tiny ability graphs + tiny status rows with >= 11px names.
    //    Also handle unit & status hover (desktop) and tap/click (all sizes).
    let hover = wide
        && s.ordinary
            .as_mut()
            .is_none_or(|host| host.can_hover(ui.ctx().pointer_hover_pos()));
    let mut hovered_any_target: Option<InspectTarget> = None;
    let mut clicked_target: Option<InspectTarget> = None;

    // Unit circle hit areas (recorded as controls `unit-1`, `unit-2`, `unit-3`).
    for &(sid, center, r) in &unit_hit_rects {
        let mut hit_r =
            Rect::from_center_size(center, Vec2::splat((r * 2.0).max(tokens::touch_size())));
        for &(_, other, other_r) in &unit_hit_rects {
            if (other.y - center.y).abs() > r + other_r {
                continue;
            }
            let mid = (center.x + other.x) * 0.5;
            if other.x < center.x {
                hit_r.min.x = hit_r.min.x.max(mid);
            }
            if other.x > center.x {
                hit_r.max.x = hit_r.max.x.min(mid);
            }
        }
        let resp = theme::hit(ui, probe, &format!("unit-{}", sid.0), hit_r, Sense::click());
        if resp.clicked() {
            clicked_target = Some(InspectTarget::Unit(sid));
        } else if wide && resp.hovered() {
            hovered_any_target = Some(InspectTarget::Unit(sid));
        }
    }

    let top_gap = if wide {
        tokens::resting_status_top_gap_desktop()
    } else {
        tokens::resting_status_top_gap_phone()
    };
    let name_font_sz = if wide {
        tokens::resting_status_name_font_desktop()
    } else {
        tokens::resting_status_name_font_phone()
    };
    let unit_node_r = if wide {
        tokens::resting_unit_node_radius_desktop()
    } else {
        tokens::resting_unit_node_radius_phone()
    };
    let status_node_r = if wide {
        tokens::resting_status_node_radius_desktop()
    } else {
        tokens::resting_status_node_radius_phone()
    };

    for &(sid, cx, orb_bot, fade_alpha, lane_l, lane_r) in &lane_for_unit {
        if fade_alpha <= tokens::graph_cutoff() || lane_r <= lane_l {
            continue;
        }
        let lane_w = lane_r - lane_l;
        let mut cursor_y = orb_bot
            + if s.f.live_record && short_stage(screen.height()) {
                3.
            } else {
                top_gap
            };
        if s.f.crowd && !field.stacked && !s.f.live_record {
            cursor_y = cursor_y.max(field.center.y + tokens::touch_size() * 0.5 + top_gap);
        }

        let short = short_stage(screen.height());
        let row_top = cursor_y;
        // 4a. Every unit that owns an ability shows its own tiny nodes under its resting slot.
        if let Some(full) = s.f.report.replay.graphs.iter().find(|g| g.owner == sid) {
            let limit = if field.stacked && orb_bot < field.center.y {
                field.center.y - field.radius * 3.
            } else {
                seek_top - tokens::lane_margin()
            };
            // Reclaim top padding before losing either node of a vertical pair.
            if full.nodes.len() == 2 {
                let min_height = graph::tiny_natural_size(full, tokens::min_resting_radius()).y;
                cursor_y = cursor_y.min(limit - min_height).max(orb_bot);
            }
            let mut r_eff = unit_node_r;
            let fits = |graph: &Graph, r| {
                let size = graph::tiny_natural_size(graph, r);
                size.x <= lane_w && cursor_y + size.y <= limit
            };
            while !fits(full, r_eff) && r_eff > tokens::min_resting_radius() {
                r_eff = (r_eff - 0.25).max(tokens::min_resting_radius());
            }
            // Keep a tappable trigger when the full tree would be illegible.
            let mut short;
            let owned_graph = if fits(full, r_eff) {
                full
            } else {
                short = full.clone();
                short.nodes.truncate(1);
                &short
            };
            let sz = graph::tiny_natural_size(owned_graph, r_eff);
            let gx = lane_center(cx, lane_l, lane_r, sz.x);
            let area = Rect::from_min_size(pos2(gx - sz.x * 0.5, cursor_y), sz);
            // In the two-row formation the front units pass through the
            // resting diagrams on their way to and from contact.
            let occluded = field.stacked
                && unit_hit_rects.iter().any(|(_, center, r)| {
                    let passing = (center.y - field.center.y).abs() < 4.5 * field.radius;
                    area.distance_to_pos(*center) < r * if passing { 2.45 } else { 1.25 }
                });
            if occluded {
                cursor_y = area.bottom()
                    + tokens::resting_status_row_pad_y()
                    + tokens::resting_status_row_gap();
            } else if fits(owned_graph, r_eff) {
                let box_r = area.expand2(vec2(
                    tokens::resting_status_row_pad_x(),
                    tokens::resting_status_row_pad_y(),
                ));
                let box_r = if owned_graph.nodes.len() < full.nodes.len() {
                    Rect::from_center_size(
                        box_r.center(),
                        box_r.size().max(vec2(tokens::touch_size(), 0.)),
                    )
                } else {
                    box_r
                };
                let hit_r = box_r.intersect(Rect::from_min_max(
                    pos2(lane_l, box_r.top()),
                    pos2(lane_r, box_r.bottom()),
                ));
                let resp = theme::hit(
                    ui,
                    probe,
                    &format!("unit-graph-{}", sid.0),
                    hit_r,
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.painter().rect(
                        hit_r,
                        CornerRadius::same(tokens::resting_row_corner_radius() as u8),
                        tokens::resting_row_hover_bg(),
                        Stroke::new(
                            tokens::row_stroke(),
                            theme::with_alpha(
                                theme::border(),
                                tokens::unit_border_alpha() * fade_alpha,
                            ),
                        ),
                        StrokeKind::Inside,
                    );
                }
                let mut spec = GraphSpec::compact(owned_graph);
                spec.fixed_radius = Some(r_eff);
                spec.allow_tiny = true;
                spec.global_alpha = fade_alpha;
                spec.active = &moment.active;
                spec.quiet_edges = &moment.blocking;
                spec.armed = &moment.armed;
                spec.dim_inactive = !moment.active.is_empty();
                graph::paint_graph(ui, probe, &mut s.assets, area, &spec);

                cursor_y = hit_r.bottom() + tokens::resting_status_row_gap();

                if resp.clicked() {
                    clicked_target = Some(InspectTarget::Unit(sid));
                } else if wide && resp.hovered() {
                    hovered_any_target = Some(InspectTarget::Unit(sid));
                }
            }
        }

        // Keep applications distinct, including the final spent fragment.
        let live = moment.statuses.iter().map(|st| (st, false));
        let spent = moment.spent_statuses.iter().map(|st| (st, true));
        let count = moment
            .statuses
            .iter()
            .chain(moment.spent_statuses.iter().filter(|_| s.f.live_record))
            .filter(|st| st.bearer == sid)
            .count();
        let marks_top = cursor_y;
        let marks_bottom = if field.stacked && orb_bot < field.center.y {
            field.center.y - tokens::lane_margin()
        } else {
            seek_top - tokens::lane_margin()
        };
        let grid = s.f.live_record
            && (short || marks_top + count as f32 * (tokens::touch_size() + 1.) > marks_bottom);
        // Keep individual hit areas. If a bearer has more marks than fit,
        // scroll the same ordered applications as the inspection strip.
        let pitch = (lane_w / count.max(1) as f32).clamp(26., tokens::touch_size());
        let scroll = grid && count as f32 * pitch > lane_w + 0.1;
        let mut offset = 0.;
        if scroll && marks_bottom > marks_top {
            let viewport = Rect::from_min_max(
                pos2(lane_l, marks_top),
                pos2(lane_r, marks_bottom.min(marks_top + tokens::touch_size())),
            );
            let mut strip = ui.new_child(bevy_egui::egui::UiBuilder::new().max_rect(viewport));
            let output = bevy_egui::egui::ScrollArea::horizontal()
                .id_salt(("marks", sid))
                .show(&mut strip, |ui| {
                    ui.set_min_width(count as f32 * pitch);
                    ui.set_min_height(viewport.height());
                });
            offset = output.state.offset.x;
        }
        for (index, (st, is_spent)) in live
            .chain(spent)
            .filter(|(st, _)| st.bearer == sid)
            .enumerate()
        {
            if !grid && !short && cursor_y >= seek_top {
                break;
            }
            let dx = index as f32 * pitch - offset;
            if scroll && (dx < -0.5 || dx + pitch > lane_w + 0.5) {
                continue;
            }
            let mut frag = status_fragment_graph(s.f.graph(st.source), st, is_spent);
            let highlights = if moment.active.is_empty() || is_spent {
                &[][..]
            } else {
                s.battle.actions[moment.beat_index].highlights(st.id)
            };
            let mark = grid || (short && !is_spent);
            let compact = mark
                || s.f.crowd
                    && (lane_w < tokens::crowd_name_width()
                        || screen.height() < tokens::crowd_full_rows_height());
            if compact {
                frag.nodes.truncate(1);
            }
            let key = s.f.node(st.root).key.as_str();
            let name = rules::display_name(key);
            let (label, text_col, target, control_id) = if is_spent {
                (
                    format!("{name} · spent"),
                    theme::with_alpha(theme::muted(), tokens::spent_label_alpha() * fade_alpha),
                    InspectTarget::SpentStatus(st.id),
                    format!("spent-{}", st.id.0),
                )
            } else {
                let lit = frag.nodes.iter().any(|n| highlights.contains(&n.id));
                let alpha = if lit {
                    1.
                } else {
                    tokens::resting_name_opacity()
                };
                (
                    format!("{name} {}", st.charges),
                    theme::with_alpha(theme::key_ink(key), alpha * fade_alpha),
                    InspectTarget::Status(st.id),
                    format!("status-{}", st.id.0),
                )
            };
            let label = if compact {
                if is_spent {
                    "×".to_string()
                } else {
                    st.charges.to_string()
                }
            } else {
                label
            };
            let mut destination = Pos2::ZERO;
            let mut lane = Rect::from_min_max(
                pos2(lane_l, cursor_y),
                pos2(lane_r, seek_top - tokens::lane_margin()),
            );
            if grid {
                let left = if scroll {
                    lane_l + dx
                } else {
                    lane_center(cx, lane_l, lane_r, count as f32 * pitch)
                        + (index as f32 - count as f32 * 0.5) * pitch
                };
                lane = Rect::from_min_max(pos2(left, marks_top), pos2(left + pitch, marks_bottom));
            } else if mark {
                // In landscape, line up the badges below a narrow crowd slot
                // or flank the diagram when there's room on either side.
                let pitch = if s.f.crowd || count > 2 {
                    ((lane_w + 2. * tokens::lane_gap()) / count as f32).min(tokens::touch_size())
                } else {
                    tokens::touch_size()
                };
                let x = if s.f.crowd || count > 2 {
                    cx + (index as f32 - (count as f32 - 1.) * 0.5) * pitch
                } else if index == 0 {
                    cx + pitch
                } else {
                    cx - pitch
                };
                lane.min.x = x - pitch * 0.5;
                lane.max.x = x + pitch * 0.5;
                lane.min.y = if s.f.crowd || count > 2 {
                    marks_top
                } else {
                    row_top
                };
            }
            // A lunging front fighter can cross its resting row. Move the
            // chip only while that path is occupied, within its own lane.
            let mut unit_cx = if mark { lane.center().x } else { cx };
            if !mark && field.stacked && orb_bot < field.center.y {
                for &(_, pos, radius) in &unit_hit_rects {
                    if pos.y + 1.5 * radius > cursor_y
                        && pos.y - radius < cursor_y + tokens::touch_size()
                        && (pos.x - unit_cx).abs() < 2. * radius
                    {
                        let sign = if lane_r - pos.x >= pos.x - lane_l {
                            1.
                        } else {
                            -1.
                        };
                        unit_cx = pos.x + sign * 2. * radius;
                    }
                }
            }
            let row = StatusRow {
                compact,
                tight: mark || (compact && field.stacked),
                destination: pending.contains(&st.id).then_some(&mut destination),
                frag: &frag,
                highlights,
                label: &label,
                control_id: &control_id,
                unit_cx,
                lane,
                node_r: if mark {
                    tokens::min_resting_radius()
                } else if compact {
                    status_node_r
                        .min(lane_w * 0.24)
                        .max(tokens::min_resting_radius())
                } else {
                    status_node_r
                },
                font_sz: if mark {
                    tokens::resting_status_name_font_phone()
                } else {
                    name_font_sz
                },
                text_col,
                fade_alpha,
                is_spent,
            };
            if let Some((row_rect, clicked, hovered)) =
                paint_resting_status_row(ui, probe, &mut s.assets, row, &moment)
            {
                cursor_y = row_rect.bottom() + tokens::resting_status_row_gap();
                if pending.contains(&st.id) {
                    destinations.insert(st.id, destination);
                    continue;
                }
                if clicked {
                    clicked_target = Some(target);
                } else if wide && hovered {
                    hovered_any_target = Some(target);
                }
            }
        }
    }

    exchange::paint_badges(ui, s, probe, &unit_hit_rects, &destinations);
    // The ordinary impact rings use a minimum accent radius even on phones.
    let bottom = if short_stage(screen.height()) {
        field.center.y - field.radius * 1.4
    } else {
        field.center.y
            - field.radius.max(tokens::exchange_min_clearance()) * tokens::chain_clearance()
    };
    let height = if s.f.crowd {
        bottom - header_bottom
    } else if screen.height() < tokens::exchange_tall_screen() {
        tokens::exchange_short_height()
    } else {
        tokens::exchange_height()
    };
    let area = Rect::from_min_max(
        pos2(screen.left(), header_bottom.max(bottom - height)),
        pos2(field_right, bottom),
    );
    let caption_start = probe.text_rects.len();
    if let Some((actor, source, key, pin)) =
        paint_exchange(ui, probe, s, &moment, area, &field, gutter == 0.)
    {
        let target = InspectTarget::Cast(actor, source);
        if pin || (hover && !s.battle_inspect_pinned) {
            open_inspect(s, target, pin);
            s.inspection.key = Some(key);
            if !pin {
                hovered_any_target = Some(target);
            }
        }
    }

    // 7. Hover (desktop) / click / tap inspection state machine.
    if let Some(target) = clicked_target {
        if s.battle_inspect == Some(target) && s.battle_inspect_pinned {
            close_inspect(s);
        } else {
            open_inspect(s, target, true);
        }
    } else if hover && !s.battle_inspect_pinned {
        if let Some(target) = hovered_any_target {
            open_inspect(s, target, false);
        } else if s.battle_inspect.is_some() {
            // Keep open while pointer is over the inspect card itself; otherwise close & resume iff playing.
            let over_card = s
                .battle_inspect_rect
                .is_some_and(|r| ui.rect_contains_pointer(r.expand(tokens::inspect_anchor_gap())));
            if !over_card {
                close_inspect(s);
            }
        }
    }

    // 8. Anchor beyond the entire field, including rows and the exchange.
    s.battle_inspect_rect = None;
    if let Some(target) = s.battle_inspect {
        let right_edge = probe
            .control_rects
            .iter()
            .filter(|(id, ..)| {
                id.starts_with("unit-") || id.starts_with("status-") || id.starts_with("spent-")
            })
            .map(|v| v.3)
            .fold(0., f32::max);
        let mut strip = Rect::NOTHING;
        for &(_, x, y, r) in &probe.exchange {
            strip = strip.union(Rect::from_center_size(
                pos2(x, y),
                Vec2::splat(2. * r * tokens::active_halo_scale()),
            ));
        }
        for &(_, l, top, r, bottom, ..) in &probe.text_rects[caption_start..] {
            strip = strip.union(Rect::from_min_max(pos2(l, top), pos2(r, bottom)));
        }
        // On a narrow desktop the other flank can hold the full card
        // over inactive ranks. Keep the acting units and their rows clear.
        let mut left = strip.left();
        for &(id, center, radius) in &unit_hit_rects {
            if moment.active_units.contains(&id) {
                left = left.min(center.x - radius * (BADGE_OFFSET + BADGE_RADIUS));
            }
        }
        // Probe the upper layer independently of the field it covers.
        let mut overlay = Probe::default();
        let card_rect = paint_inspect_overlay(
            ui,
            s,
            &mut overlay,
            target,
            &moment,
            screen,
            header_bottom,
            seek_top,
            right_edge.max(if gutter > 0. { field_right } else { 0. }),
            strip,
            left,
            wide,
        );
        if s.battle_inspect.is_some() {
            s.battle_inspect_rect = Some(card_rect);
            *probe = overlay;
        }
    }
}

struct StatusRow<'a> {
    compact: bool,
    tight: bool,
    destination: Option<&'a mut Pos2>,
    frag: &'a Graph,
    highlights: &'a [NodeId],
    label: &'a str,
    control_id: &'a str,
    unit_cx: f32,
    lane: Rect,
    node_r: f32,
    font_sz: f32,
    text_col: Color32,
    fade_alpha: f32,
    is_spent: bool,
}

fn paint_resting_status_row(
    ui: &mut Ui,
    probe: &mut Probe,
    assets: &mut theme::AssetCache,
    row: StatusRow<'_>,
    moment: &BattleMoment,
) -> Option<(Rect, bool, bool)> {
    let StatusRow {
        compact,
        tight,
        destination,
        frag,
        highlights,
        label,
        control_id,
        unit_cx,
        lane,
        node_r,
        font_sz,
        text_col,
        fade_alpha,
        is_spent,
    } = row;
    let (lane_l, lane_r, top_y, max_bottom) =
        (lane.left(), lane.right(), lane.top(), lane.bottom());
    let lane_w = lane_r - lane_l;
    let font = theme::font_bold(font_sz);
    let text_sz = ui
        .fonts_mut(|f| f.layout_no_wrap(label.into(), font.clone(), text_col))
        .size();
    let pad_x = if compact {
        0.
    } else {
        tokens::resting_status_row_pad_x()
    };
    let pad_y = tokens::resting_status_row_pad_y();
    let gap = if compact {
        0.
    } else {
        tokens::resting_status_icon_text_gap()
    };

    let mut nat = graph::tiny_natural_size(frag, node_r);
    if tight && frag.nodes.len() == 1 {
        nat.x = nat.x.min((lane_w - text_sz.x).max(node_r * 2.));
    }
    let inline_w = nat.x + gap + text_sz.x + pad_x * 2.0;

    // Prefer side-by-side `[tiny graph] Name` whenever it fits inside this unit's non-overlapping lane;
    // on very narrow lanes (e.g. multi-branch status at 320px), stack name cleanly directly under the tiny graph.
    let stacked = inline_w > lane_w;
    let (row_w, row_h, graph_r, text_pos, text_align, r_draw) = if !stacked {
        let h =
            (nat.y.max(text_sz.y) + pad_y * 2.0).max(if tight { 0. } else { tokens::touch_size() });
        if top_y + h > max_bottom {
            return None;
        }
        let cx = lane_center(unit_cx, lane_l, lane_r, inline_w);
        let left = cx - inline_w * 0.5;
        let gr = Rect::from_min_size(pos2(left + pad_x, top_y + (h - nat.y) * 0.5), nat);
        let tp = pos2(
            gr.right() + gap,
            top_y + h * 0.5 + (h - tokens::touch_size()).max(0.) * 0.5,
        );
        (inline_w, h, gr, tp, Align2::LEFT_CENTER, node_r)
    } else {
        let g_scale = ((lane_w - pad_x * 2.0) / nat.x).min(1.0);
        let r_eff = (node_r * g_scale).max(tokens::min_resting_radius());
        let g_sz = graph::tiny_natural_size(frag, r_eff);
        let w = (g_sz.x.max(text_sz.x) + pad_x * 2.0).min(lane_w);
        let h = g_sz.y + tokens::stacked_label_gap() + text_sz.y + pad_y * 2.0;
        if top_y + h > max_bottom {
            return None;
        }
        let cx = lane_center(unit_cx, lane_l, lane_r, w);
        let gr = Rect::from_min_size(pos2(cx - g_sz.x * 0.5, top_y + pad_y), g_sz);
        let tp = pos2(
            cx,
            gr.bottom() + tokens::stacked_label_gap() + text_sz.y * 0.5,
        );
        (w, h, gr, tp, Align2::CENTER_CENTER, r_eff)
    };

    if let Some(at) = destination {
        let mut spec = GraphSpec::compact(frag);
        spec.fixed_radius = Some(r_draw);
        spec.allow_tiny = true;
        *at = graph::layout_graph(graph_r, &spec).grid_to_screen(0., 0.);
        return Some((
            Rect::from_min_size(pos2(lane_l, top_y), vec2(row_w, row_h)),
            false,
            false,
        ));
    }
    let cx = lane_center(unit_cx, lane_l, lane_r, row_w);
    let row_rect = Rect::from_min_size(pos2(cx - row_w * 0.5, top_y), vec2(row_w, row_h));
    let hit_rect = Rect::from_center_size(
        row_rect.center(),
        vec2(
            row_rect.width().max(tokens::touch_size()).min(lane_w),
            row_rect.height(),
        ),
    );
    let resp = theme::hit(ui, probe, control_id, hit_rect, Sense::click());

    // Keep resting rows clean and borderless on the black field; show subtle pill only on hover.
    if resp.hovered() {
        let root_col = theme::key_ink(&frag.nodes[0].key);
        ui.painter().rect(
            hit_rect,
            CornerRadius::same(tokens::resting_row_corner_radius() as u8),
            tokens::resting_row_hover_bg(),
            Stroke::new(
                tokens::row_stroke(),
                theme::with_alpha(root_col, tokens::hover_border_alpha() * fade_alpha),
            ),
            StrokeKind::Inside,
        );
    }

    let mut fired_muted: Vec<NodeId> = Vec::new();
    if is_spent {
        for n in frag.nodes.iter().skip(1) {
            fired_muted.push(n.id);
        }
    }
    let mut spec = GraphSpec::compact(frag);
    spec.fixed_radius = Some(r_draw);
    spec.allow_tiny = true;
    spec.global_alpha = fade_alpha;
    spec.status_root = !is_spent;
    spec.active = highlights;
    spec.armed = if is_spent { &[] } else { &moment.armed };
    if is_spent {
        spec.spent = std::slice::from_ref(&frag.nodes[0].id);
    }
    spec.fired_muted = &fired_muted;
    spec.dim_inactive = !moment.active.is_empty();
    graph::paint_graph(ui, probe, assets, graph_r, &spec);

    probe.push_panel(hit_rect);
    theme::paint_text(ui, probe, text_pos, text_align, label, font, text_col);
    probe.pop_panel();

    Some((hit_rect, resp.clicked(), resp.hovered()))
}

mod exchange;
mod open;
use open::paint_exchange;

fn step(s: &mut Session, forward: bool) {
    close_inspect(s);
    s.battle.first_rank = 0;
    (s.run.beat, s.battle_time) = s.battle.step_fixture_beat(s.battle_time, forward);
    s.playing = false;
}

fn restart(s: &mut Session) {
    close_inspect(s);
    s.run.beat = 0;
    s.battle_time = 0.0;
    s.playing = true;
}

fn paint_battle_header(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    screen: Rect,
    wide: bool,
    steps_below: bool,
) -> f32 {
    let pad = tokens::battle_top_pad();
    let gap = tokens::hud_gap();
    let h = if wide {
        tokens::battle_btn_h_desktop()
    } else {
        tokens::battle_btn_h_phone()
    };
    let y = screen.top() + pad;
    let mut x = screen.right() - pad;
    let mut place = |width: f32| {
        x -= width;
        let r = Rect::from_min_size(pos2(x, y), vec2(width, h));
        x -= gap;
        r
    };
    let single_row = wide || (short_stage(screen.height()) && screen.width() >= 560.);
    let play_width = if screen.width() < tokens::tiny_layout() || (single_row && !wide) {
        tokens::wide_play_width()
    } else {
        tokens::playback_width()
    };
    let replay = place(play_width);
    let pause = place(play_width);
    let speed = place(if wide {
        tokens::wide_tool_width()
    } else {
        tokens::speed_width()
    });
    let reset = Rect::from_min_size(pos2(screen.left() + pad, y), vec2(tokens::reset_width(), h));
    if hud_button(
        ui,
        probe,
        reset,
        if s.ordinary.is_some() {
            "exit"
        } else {
            "reset"
        },
        if s.ordinary.is_some() {
            if s.run.replaying { "Back" } else { "Settle" }
        } else {
            "Reset"
        },
        tokens::battle_sub(),
        !wide,
    ) {
        if s.record_case {
            restart(s);
            s.playing = false;
        } else if s.f.live_record {
            close_inspect(s);
            s.playing = false;
            s.battle_exit = true;
        } else {
            *s = Session::new(if s.f.crowd { "crowd" } else { "shop" }, "");
        }
        return reset.bottom();
    }
    let tune = place(if wide {
        tokens::wide_tool_width()
    } else {
        tokens::speed_width()
    });
    if hud_button(ui, probe, tune, "tune", "Tune", tokens::battle_sub(), !wide) {
        s.tune = true;
    }
    let ended = s.battle_time >= s.battle.total_duration;
    let label = if ended {
        "Ended"
    } else if s.playing {
        "Pause"
    } else {
        "Resume"
    };
    if hud_button(
        ui,
        probe,
        speed,
        "speed",
        &format!("{}x", s.battle_speed),
        tokens::battle_mint(),
        !wide,
    ) {
        let speeds = tokens::speed_presets();
        let current = speeds
            .iter()
            .position(|v| *v == s.battle_speed)
            .unwrap_or_default();
        s.battle_speed = speeds[(current + 1) % speeds.len()];
    }
    if hud_button(
        ui,
        probe,
        pause,
        "pause",
        label,
        tokens::battle_ink(),
        !wide,
    ) {
        if ended {
            restart(s);
        } else {
            let resume = !s.playing;
            close_inspect(s);
            s.playing = resume;
        }
    }
    if hud_button(
        ui,
        probe,
        replay,
        "replay",
        "Replay",
        tokens::battle_ink(),
        !wide,
    ) {
        restart(s);
    }
    let step_y = if steps_below {
        screen.bottom() - tokens::battle_seek_margin() - tokens::bar_height() - h - gap
    } else if single_row {
        y
    } else {
        y + h + gap
    };
    let prev = Rect::from_min_size(pos2(reset.left(), step_y), vec2(tokens::step_width(), h));
    let prev = if single_row {
        prev.translate(vec2(reset.width() + gap, 0.0))
    } else {
        prev
    };
    let next = prev.translate(vec2(prev.width() + gap, 0.0));
    if hud_button(
        ui,
        probe,
        prev,
        "prev-beat",
        "< Beat",
        tokens::battle_sub(),
        !wide,
    ) {
        step(s, false);
    }
    if hud_button(
        ui,
        probe,
        next,
        "next-beat",
        "Beat >",
        tokens::battle_sub(),
        !wide,
    ) {
        step(s, true);
    }
    if s.battle.paged && s.battle.ranks_at(s.battle_time) > 5 {
        let width = if single_row {
            (x - next.right() - gap).min(122.)
        } else {
            122.
        };
        let ranks = Rect::from_min_size(pos2(next.right() + gap, step_y), vec2(width, h));
        let first = s.battle.first_rank;
        let count = s.battle.ranks_at(s.battle_time);
        let label = format!("{}-{} / {} >", first + 1, (first + 5).min(count), count);
        if hud_button(
            ui,
            probe,
            ranks,
            "ranks",
            &label,
            tokens::battle_mint(),
            true,
        ) {
            close_inspect(s);
            s.playing = false;
            s.battle.turn_page(s.battle_time);
        }
    }
    if !s.f.crowd && !s.f.live_record && s.battle_time >= s.battle.actions.last().unwrap().land {
        let shop = Rect::from_min_size(
            pos2(next.right() + gap, step_y),
            vec2(
                if single_row {
                    tokens::next_width().min(x - next.right() - gap)
                } else {
                    tokens::next_width()
                },
                h,
            ),
        );
        if hud_button(
            ui,
            probe,
            shop,
            "next",
            "Next shop",
            tokens::battle_gold(),
            !wide,
        ) {
            close_inspect(s);
            s.playing = false;
            s.run.beat = s.f.beats().len() - 1;
            s.run.advance(&s.f);
        }
    }
    if steps_below {
        reset.bottom()
    } else {
        next.bottom()
    }
}

fn paint_battle_seekbar(ui: &mut Ui, s: &mut Session, probe: &mut Probe, screen: Rect) -> f32 {
    let margin = tokens::battle_seek_margin();
    let bar = Rect::from_min_size(
        pos2(
            screen.left() + margin,
            screen.bottom() - margin - tokens::bar_height(),
        ),
        vec2(screen.width() - margin * 2.0, tokens::bar_height()),
    );
    theme::panel(
        ui,
        bar,
        tokens::battle_bar_bg(),
        tokens::battle_bar_border(),
        tokens::hud_radius(),
    );
    probe.push_panel(bar);
    let track = Rect::from_min_max(
        pos2(
            bar.left() + tokens::seek_inset(),
            bar.bottom() - tokens::battle_seek_h() - margin * 0.5,
        ),
        pos2(
            bar.right() - tokens::seek_inset(),
            bar.bottom() - margin * 0.5,
        ),
    );
    let total = s.battle.total_duration;
    let resp = theme::hit(ui, probe, "seek", track, Sense::click_and_drag());
    if (resp.clicked() || resp.dragged() || resp.is_pointer_button_down_on())
        && let Some(p) = resp.interact_pointer_pos()
    {
        close_inspect(s);
        s.battle.first_rank = 0;
        s.battle_time = total * ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
        s.playing = false;
    }
    arena::battle_hud::paint_seekbar(
        ui,
        track,
        resp.hovered(),
        s.battle_time / total,
        total,
        &s.battle.clock.beats,
    );
    let beat = s
        .battle
        .actions
        .partition_point(|a| a.cast <= s.battle_time)
        .saturating_sub(1);
    let label = if s.ordinary.is_some() && s.battle_time >= total {
        match s.f.report.winner {
            Some(0) => "Victory",
            Some(_) => "Defeat",
            None => "Draw",
        }
    } else {
        &s.battle.actions[beat].label
    };
    let name = format!("{label} · Log");
    let log = Rect::from_min_max(
        pos2(track.left(), bar.top()),
        pos2(track.right() - 113., track.top()),
    );
    if theme::hit(ui, probe, "event-log", log, Sense::click()).clicked()
        || ui.input(|i| i.key_pressed(Key::L))
    {
        if s.battle_inspect == Some(InspectTarget::Log) {
            close_inspect(s);
        } else {
            open_inspect(s, InspectTarget::Log, true);
        }
    }
    probe.push_panel(log);
    let cy = (bar.top() + track.top()) * 0.5;
    theme::paint_text(
        ui,
        probe,
        pos2(track.left(), cy),
        Align2::LEFT_CENTER,
        name,
        theme::font_bold(tokens::seek_font()),
        tokens::battle_mint(),
    );
    probe.pop_panel();
    theme::paint_text(
        ui,
        probe,
        pos2(track.right(), cy),
        Align2::RIGHT_CENTER,
        format!("{:.1}s / {:.1}s", s.battle_time, total),
        theme::font_regular(tokens::seek_font()),
        tokens::battle_sub(),
    );
    probe.pop_panel();
    bar.top()
}

#[allow(clippy::too_many_arguments)]
fn paint_inspect_overlay(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    target: InspectTarget,
    moment: &BattleMoment,
    screen: Rect,
    header: f32,
    seek_top: f32,
    right: f32,
    strip: Rect,
    left: f32,
    wide: bool,
) -> Rect {
    if target == InspectTarget::Log {
        return log::paint(ui, s, probe, screen, moment);
    }
    let mut unit = matches!(target, InspectTarget::Unit(_) | InspectTarget::Cast(..));
    let sid = match target {
        InspectTarget::Log => unreachable!(),
        InspectTarget::Unit(id) | InspectTarget::Cast(id, _) => id,
        InspectTarget::Status(id) | InspectTarget::SpentStatus(id) => {
            moment
                .statuses
                .iter()
                .chain(&moment.spent_statuses)
                .find(|st| st.id == id)
                .unwrap()
                .bearer
        }
    };
    let info = &s.f.unit(sid);
    let statuses: Vec<_> = moment
        .statuses
        .iter()
        .chain(&moment.spent_statuses)
        .filter(|st| st.bearer == sid)
        .collect();
    let cast = match target {
        InspectTarget::Cast(actor, source) => s.battle.actions[moment.beat_index]
            .casts
            .iter()
            .find(|c| c.actor == actor && c.source == source),
        _ => None,
    };
    let current = match target {
        InspectTarget::Log => unreachable!(),
        InspectTarget::Unit(_) => statuses.first().copied(),
        InspectTarget::Cast(..) => cast
            .and_then(|c| c.application)
            .and_then(|id| statuses.iter().copied().find(|st| st.id == id)),
        InspectTarget::Status(id) | InspectTarget::SpentStatus(id) => {
            statuses.iter().find(|st| st.id == id).copied()
        }
    };
    // A token has no owned graph. Open its first carried application
    // immediately, with the original caster and branch still attached.
    if matches!(target, InspectTarget::Unit(_))
        && current.is_some()
        && !s.f.report.replay.graphs.iter().any(|g| g.owner == sid)
    {
        unit = false;
    }
    let mut graph = if let Some(cast) = cast {
        let mut g = cast.graph(&s.f, &s.battle, moment.beat_index);
        if cast.application.is_some()
            && g.nodes[0].key == "shield"
            && let Some(n) = g.nodes.iter().find(|n| n.key == "thorn")
        {
            // Retaliation and the Shield fragment are separate grants.
            if s.inspection.key.as_deref() == Some("thorn") {
                g = rules::fragment_graph(&g, n.id, &[]);
            } else if !s.f.live_record {
                g.nodes.retain(|n| n.key != "thorn");
            }
        }
        Some(g)
    } else if unit {
        s.f.report
            .replay
            .graphs
            .iter()
            .find(|g| g.owner == sid)
            .cloned()
    } else {
        current.map(|st| {
            status_fragment_graph(s.f.graph(st.source), st, moment.spent_statuses.contains(st))
        })
    };
    // A continuation can fire a wave after its last charge was consumed.
    // The historical branch explains the response, not a future charge.
    let response = cast.and_then(|cast| {
        let id = cast.application?;
        let g = graph.as_mut()?;
        let root = &mut g.nodes[0];
        if root.key != "shield" {
            return None;
        }
        if let Some(st) = moment.statuses.iter().find(|st| st.id == id) {
            root.amount = st.charges;
            return None;
        }
        root.amount = 0;
        let effects = g
            .nodes
            .iter()
            .skip(1)
            .filter(|n| cast.nodes.contains(&n.id))
            .map(|n| crate::card::name(&n.key, n.amount))
            .collect::<Vec<_>>();
        Some(if effects.is_empty() {
            "Shield was spent on this block.".to_owned()
        } else {
            format!("The block triggered {}.", effects.join(" and "))
        })
    });
    let gap = tokens::hud_gap();
    let rect = if short_stage(screen.height()) {
        // Keep the close button and footer fixed. The graph and rules
        // scroll independently between them, even after a rotation.
        screen.shrink(gap)
    } else if wide && (s.f.crowd || s.f.live_record) {
        // Use the free flank before covering a unit. As space tightens,
        // take back the strip padding first, without jumping across the
        // hovered node. Full formations still open opposite the actor.
        let edge = right.max(strip.right());
        let room = screen.right() - edge - 3. * gap;
        let max_width = tokens::inspect_card_width_desktop();
        let min_width = compact_inspect_width();
        // Longer trees need the full label gutter on both sides.
        let compact = graph.as_ref().is_some_and(|g| g.nodes.len() <= 2);
        let fits = room >= tokens::narrow_card()
            || (compact && screen.right() - gap - min_width >= edge + tokens::lane_margin());
        let other = left - screen.left() - 3. * gap;
        let (x, w) = if s.f.live_record && fits {
            let w = room.clamp(min_width, max_width);
            (screen.right() - gap - w, w)
        } else if s.f.live_record && compact && cast.is_some() && other >= min_width {
            (screen.left() + gap, other.min(max_width))
        } else if info.slot.0 == 0 {
            (screen.right() - gap - max_width, max_width)
        } else {
            (screen.left() + gap, max_width)
        };
        Rect::from_min_max(pos2(x, header + gap), pos2(x + w, seek_top - gap))
    } else if wide {
        let left =
            (right + gap * 2.).max(screen.right() - tokens::inspect_card_width_desktop() - gap);
        Rect::from_min_max(
            pos2(left, header + gap),
            pos2(screen.right() - gap, seek_top - gap),
        )
    } else {
        let half = gap * 0.5;
        Rect::from_min_max(
            pos2(
                half,
                (strip.bottom() + half).max(header + gap).min(
                    screen.bottom() - tokens::phone_inspect_height() + tokens::exchange_name_pad(),
                ),
            ),
            screen.max - Vec2::splat(half),
        )
    };
    if !wide {
        let backdrop = Rect::from_min_max(screen.min, pos2(screen.right(), rect.top()));
        ui.painter()
            .rect_filled(backdrop, 0., tokens::inspect_scrim());
        if theme::hit(ui, probe, "inspect-backdrop", backdrop, Sense::click()).clicked() {
            close_inspect(s);
            return rect;
        }
    }
    ui.interact(rect, ui.id().with("inspect-body"), Sense::click());
    use super::card::{self, Application};
    let spent = |st: &Status| moment.spent_statuses.iter().any(|s| s.id == st.id);
    let ended = response.as_deref().or_else(|| {
        current
            .filter(|st| !unit && spent(st))
            .map(|st| card::spent_effect(&s.f, moment.beat_index, st))
    });
    let (title, ink, stats, subtitle) = if unit {
        let hp = moment.hp.iter().find(|(id, _)| *id == sid).unwrap().1;
        let hits = if let Some(c) = cast
            && response.is_some()
        {
            format!("Shield · spent · from {}", s.f.unit(c.source).hero_name)
        } else if let InspectTarget::Cast(_, source) = target
            && source != sid
        {
            format!("From {}", s.f.unit(source).hero_name)
        } else if !matches!(target, InspectTarget::Cast(..))
            && s.battle.landed(moment.beat_index, s.battle_time)
        {
            log::summary(&s.f, moment.beat_index, sid)
        } else {
            String::new()
        };
        (
            info.hero_name.to_owned(),
            theme::key_ink(info.ability()),
            Some((
                s.battle
                    .sample_unit(info.slot, moment.time)
                    .state
                    .stats()
                    .power,
                hp,
            )),
            hits,
        )
    } else {
        let st = current.unwrap();
        let key = &s.f.node(st.root).key;
        let label = if ended.is_some() {
            format!("{} · spent", rules::display_name(key))
        } else {
            card::name(key, st.charges)
        };
        let source = s.f.unit(st.source).hero_name;
        (
            label,
            theme::key_ink(key),
            None,
            format!("on {} · from {source}", info.hero_name),
        )
    };
    let applications: Vec<_> = statuses
        .iter()
        .map(|st| Application {
            status: st,
            key: &s.f.node(st.root).key,
            spent: spent(st),
        })
        .collect();
    let spec = graph.as_ref().map(|g| {
        let mut spec = GraphSpec::full(g);
        spec.status_root = !rules::entry_spec(&g.nodes[0].key).is_some_and(|e| e.is_trigger);
        if ended.is_some() {
            let root = std::slice::from_ref(&g.nodes[0].id);
            if let Some(c) = cast {
                // In a cast, keep the firing response bright and its
                // historical source muted. A slash marks a spent row.
                spec.fired_muted = root;
                spec.active = &c.nodes;
            } else {
                spec.spent = root;
            }
        } else {
            spec.active = if let Some(st) = current.filter(|_| !unit && !moment.active.is_empty()) {
                s.battle.actions[moment.beat_index].highlights(st.id)
            } else {
                &moment.active
            };
            spec.quiet_edges = &moment.blocking;
            spec.armed = &moment.armed;
        }
        spec
    });
    let card = card::Card {
        title: &title,
        ink,
        stats,
        subtitle: &subtitle,
        graph: spec,
        statuses: &applications,
        current: current.map(|st| st.id),
        ended,
        wide,
    };
    match card.paint(ui, probe, &mut s.assets, &mut s.inspection, rect) {
        card::Action::Close => close_inspect(s),
        card::Action::Inspect(id) => {
            let target = if moment.spent_statuses.iter().any(|st| st.id == id) {
                InspectTarget::SpentStatus(id)
            } else {
                InspectTarget::Status(id)
            };
            open_inspect(s, target, true);
        }
        card::Action::None => {}
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heroes_use_the_house_of_their_roster_ability() {
        let f = Fixture::load();
        for (u, (hero, key)) in BATTLE_UNITS.iter().zip([
            ("Morbid", "curse"),
            ("Protector", "shield"),
            ("Redirector", "swap"),
        ]) {
            assert_eq!(u.hero_name, hero);
            assert!(arena::hero_visual::visual_index(hero).is_some());
            assert_eq!(theme::house_rgb(u.ability()), theme::house_rgb(key));
            assert_eq!(u.ability(), key);
            let row = arena_core::constellation::roster::POOL
                .iter()
                .find(|e| e.hero == hero)
                .unwrap();
            assert_eq!(
                row.trigger,
                if u.source_id == f.build.owner {
                    "wound"
                } else if hero == "Morbid" {
                    "falls"
                } else {
                    "move"
                }
            );
            if u.source_id == f.build.owner {
                assert_eq!(f.build.nodes[1].key, key);
            }
        }
    }

    #[test]
    fn every_wave_uses_its_own_house_on_flight_and_arrival() {
        let engine = BattleEngine::compile(&Fixture::load());
        let keys = ["shield", "thorn", "expose", "shot"];
        assert_eq!(engine.timeline.curves.len(), keys.len());
        for (curve, key) in engine.timeline.curves.iter().zip(keys) {
            assert_eq!(curve.color, theme::house_rgb(key));
            let a = engine
                .actions
                .iter()
                .find(|a| a.land == engine.clock.presentation(curve.impact_t))
                .unwrap();
            assert_eq!(a.launch, engine.clock.presentation(curve.launch_t));
        }
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..(engine.total_duration * 120.) as usize {
            for hero in BATTLE_UNITS {
                let s = engine.sample_unit(hero.slot, i as f32 / 120.);
                if s.cast_glow > 0. || s.buff_ring > 0. {
                    seen.insert(s.accent_color);
                }
            }
        }
        assert_eq!(
            seen,
            keys.into_iter()
                .chain(["heal"])
                .map(theme::house_rgb)
                .collect()
        );
    }

    #[test]
    fn wave_cast_changes_the_beat_before_flight() {
        for crowd in [false, true] {
            let engine = BattleEngine::compile(&Fixture::scenario(crowd));
            for (i, action) in engine
                .actions
                .iter()
                .enumerate()
                .filter(|(_, a)| !a.strike && !a.shift)
            {
                assert!(action.cast < action.launch);
                let m = engine.moment_at(action.cast);
                assert_eq!(m.beat_index, i);
                assert_eq!(m.active, action.active);
                for c in &action.casts {
                    assert_eq!(m.unit_dim_alpha(c.actor), 1.);
                }
                assert_eq!(engine.moment_at(action.cast - 0.001).beat_index, i - 1);
            }
        }
    }

    #[test]
    fn cards_and_resting_graphs_fit_at_each_checkpoint() {
        use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};
        for (w, h) in [
            (320., 568.),
            (375., 667.),
            (390., 720.),
            (640., 600.),
            (800., 600.),
            (960., 600.),
            (1280., 760.),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            for scenario in ["block", "crowd"] {
                let mut s = Session::new(scenario, "");
                let ctx = Context::default();
                let raw = RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let _ = ctx.run(raw.clone(), theme::ensure_fonts);
                for beat in 0..s.f.beats().len() {
                    s.battle_time = s.battle.beat_focus_time(beat);
                    let m = s.battle.moment_at(s.battle_time);
                    assert_eq!(m.hp, s.f.beats()[beat].hp);
                    assert!(m.statuses.iter().eq(s.f.beats()[beat].statuses.iter()));
                    let mut strip = Vec::new();
                    let mut cases = vec![None];
                    cases.extend(
                        s.f.units
                            .iter()
                            .map(|u| Some(InspectTarget::Unit(u.source_id))),
                    );
                    cases.extend(
                        s.battle.actions[beat]
                            .casts
                            .iter()
                            .map(|c| Some(InspectTarget::Cast(c.actor, c.source))),
                    );
                    cases.extend(
                        m.statuses
                            .iter()
                            .map(|st| Some(InspectTarget::Status(st.id))),
                    );
                    cases.extend(
                        m.spent_statuses
                            .iter()
                            .map(|st| Some(InspectTarget::SpentStatus(st.id))),
                    );
                    for case in cases {
                        s.inspection.key = None;
                        s.battle_inspect = case;
                        s.battle_inspect_pinned = case.is_some();
                        let mut probe = Probe::default();
                        let _ = ctx.run(raw.clone(), |ctx| {
                            theme::ensure_fonts(ctx);
                            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                                probe = Probe::default();
                                probe.push_panel(screen);
                                show_battle(ui, &mut s, &mut probe, screen);
                            });
                        });
                        let expected = match case {
                            Some(InspectTarget::SpentStatus(_)) => 1,
                            Some(_) => 0,
                            None => m.spent_statuses.len(),
                        };
                        assert_eq!(
                            probe.slashes.len(),
                            expected,
                            "spent slashes {w} {scenario} {beat} {case:?}"
                        );
                        assert!(
                            m.spent_statuses
                                .iter()
                                .all(|st| !m.statuses.iter().any(|live| live.id == st.id))
                        );
                        if let Some(card) = s.battle_inspect_rect {
                            assert!(screen.contains_rect(card), "{w} {case:?}: {card:?}");
                            if !s.f.crowd && w >= tokens::wide_layout() {
                                for (label, l, _, r, ..) in &probe.text_rects {
                                    assert!(
                                        *l >= card.left() + tokens::hud_gap()
                                            && *r <= card.right() - tokens::hud_gap(),
                                        "{w} {case:?}: {label} {l}..{r} touches {card:?}"
                                    );
                                }
                            }
                            for (_, x, y, r) in strip.iter().filter(|_| !s.f.crowd) {
                                let center = pos2(*x, *y);
                                assert!(
                                    center.distance(card.clamp(center)) >= *r,
                                    "card covers strip at {w}"
                                );
                            }
                            assert!(
                                probe
                                    .graphs
                                    .iter()
                                    .all(|g| g.circle_d >= graph::min_circle_px())
                            );
                        } else {
                            strip.clone_from(&probe.exchange);
                            let resting = probe.controls.iter().filter(|(key, ..)| {
                                key.starts_with("unit-graph-")
                                    || key.starts_with("status-")
                                    || key.starts_with("spent-")
                            });
                            for ((key, ..), metric) in resting.zip(&probe.resting_graphs) {
                                if let Some(id) = key.strip_prefix("unit-graph-") {
                                    let graph = s.f.graph(SourceId(id.parse().unwrap()));
                                    if graph.nodes.len() == 2 {
                                        assert_eq!(metric.nodes, 2, "{key} at {w} beat {beat}");
                                    }
                                }
                            }
                            for (i, g) in probe.graphs.iter().enumerate() {
                                let [l, t, r, b] = g.bounds;
                                for other in &probe.graphs[i + 1..] {
                                    let [x, y, a, z] = other.bounds;
                                    assert!(
                                        r <= x || a <= l || b <= y || z <= t,
                                        "overlap {w} {beat}"
                                    );
                                }
                            }
                            for &id in &m.active {
                                let n = s.f.node(id);
                                if n.parent.is_some() {
                                    let name = crate::card::name(&n.key, n.amount);
                                    assert!(
                                        probe
                                            .text_rects
                                            .iter()
                                            .any(|(label, _, y, ..)| label == &name
                                                && *y < h - tokens::bar_height()),
                                        "missing {name} {w} beat {beat} {:?}",
                                        probe.exchange
                                    );
                                }
                            }
                            assert_eq!(
                                probe.resting_graphs.len(),
                                s.f.units
                                    .iter()
                                    .filter(|u| s.battle.sample_unit(u.slot, s.battle_time).visible)
                                    .count()
                                    + m.statuses.len()
                                    + m.spent_statuses.len(),
                                "{w} {scenario} {beat} {:?}",
                                probe.controls
                            );
                        }
                        for (label, x, y, x1, y1, l, t, r, b) in &probe.text_rects {
                            let bounds = Rect::from_min_max(pos2(*x, *y), pos2(*x1, *y1));
                            let panel = Rect::from_min_max(pos2(*l, *t), pos2(*r, *b));
                            if !panel.expand(1.5).contains_rect(bounds)
                                || !screen.contains_rect(bounds)
                            {
                                panic!("clipped {w} {label:?} {bounds:?} in {panel:?}");
                            }
                            for (other, a, b, c, d, ..) in &probe.text_rects {
                                let other_rect = Rect::from_min_max(pos2(*a, *b), pos2(*c, *d));
                                if bounds != other_rect && bounds.shrink(0.5).intersects(other_rect)
                                {
                                    panic!(
                                        "collision {w} {scenario} {beat} {case:?} {label:?} {bounds:?} {other:?} {other_rect:?}"
                                    );
                                }
                            }
                            for (key, cx, cy, radius) in &probe.node_circles {
                                let center = pos2(*cx, *cy);
                                if (center - bounds.clamp(center)).length() < radius - 1.0 {
                                    panic!(
                                        "overlaps {w} {scenario} {beat} {case:?} {label:?} {bounds:?} {key} {center:?} {radius}"
                                    );
                                }
                            }
                            for (key, a, b, c, d) in &probe.control_rects {
                                let ctl = Rect::from_min_max(pos2(*a, *b), pos2(*c, *d));
                                if ctl != panel && bounds.shrink(0.6).intersects(ctl) {
                                    panic!(
                                        "overlaps control {w} {label:?} {bounds:?} {key} {ctl:?}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn badges_clear_each_other_and_stat_orbs_in_motion() {
        use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};
        for (w, h) in [
            (320., 568.),
            (375., 667.),
            (390., 720.),
            (960., 600.),
            (1280., 760.),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            for scenario in ["wound", "crowd"] {
                let mut s = Session::new(scenario, "");
                let ctx = Context::default();
                let raw = RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let _ = ctx.run(raw.clone(), theme::ensure_fonts);
                for (reduced, scale) in [(false, 1.), (false, 1.25), (true, 1.)] {
                    s.reduced_motion = reduced;
                    s.battle.settings.number_scale = scale;
                    for frame in 0..(s.battle.total_duration * 240.) as usize {
                        s.battle_time = frame as f32 / 240.;
                        let Some(a) = s.battle.landing_at(s.battle_time) else {
                            continue;
                        };

                        let count = a.live.len() + a.spent.len()
                            - s.battle.pending_statuses(s.battle_time).len();
                        let mut probe = Probe::default();
                        let _ = ctx.run(raw.clone(), |ctx| {
                            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                                probe = Probe::default();
                                probe.push_panel(screen);
                                show_battle(ui, &mut s, &mut probe, screen);
                            });
                        });
                        assert_eq!(
                            probe.resting_graphs.len(),
                            probe
                                .controls
                                .iter()
                                .filter(|(k, _, _)| k.starts_with("unit-graph-"))
                                .count()
                                + count,
                            "rows {w} {frame}"
                        );
                        let mut circles = probe.orbs;
                        circles.extend(probe.node_circles.iter().map(|(_, x, y, r)| (*x, *y, *r)));
                        for (_, label, x, y, r) in probe.numbers {
                            for (txt, l, top, right, bottom, ..) in &probe.text_rects {
                                let area =
                                    Rect::from_min_max(pos2(*l, *top), pos2(*right, *bottom));
                                let center = pos2(x, y);
                                assert!(
                                    center.distance(area.clamp(center)) >= r,
                                    "{w} {scenario} frame {frame} {label} {center:?} covers {txt} {area:?}"
                                );
                            }
                            for &(cx, cy, cr) in &circles {
                                assert!(
                                    (x - cx).hypot(y - cy) >= r + cr,
                                    "{w} frame {frame} {label} ({x},{y},{r}) overlaps ({cx},{cy},{cr}) size {scale}"
                                );
                            }
                            circles.push((x, y, r));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn frames_follow_report_through_contact_cast_and_death() {
        use arena_core::timeline::TimelineCue;
        let f = Fixture::load();
        let eng = BattleEngine::compile(&f);
        let mut previous = vec![(SourceId(1), 3), (SourceId(2), 4), (SourceId(3), 5)];
        for (i, (a, b)) in eng.actions.iter().zip(f.beats()).enumerate() {
            assert_eq!(eng.moment_at(a.land - 0.002).hp, previous);
            for t in [a.land + 0.002, a.focus, a.end - 0.002] {
                let m = eng.moment_at(t);
                assert_eq!(m.hp, b.hp, "beat {i} at {t}");
                assert!(m.statuses.iter().eq(b.statuses.iter()));
                assert_eq!(m.beat_index, i);
                assert_eq!(
                    m.blocking.is_empty(),
                    !b.waves
                        .iter()
                        .flatten()
                        .any(|e| e.consumed.iter().any(|c| c.absorbed > 0))
                );
            }
            previous.clone_from(&b.hp);
        }
        for t in eng.mid_flight() {
            let m = eng.moment_at(t);
            assert_eq!(m.hp, f.beats()[m.beat_index - 1].hp);
            assert_eq!(eng.moment_at(t).active, m.active);
        }
        let death = eng
            .clock
            .beats
            .iter()
            .find(|b| b.kind == BeatKind::DeathDissolve)
            .unwrap();
        assert!(eng.sample_unit(Slot(1, 0), death.focus).dissolve > 0.);
        assert!(!eng.sample_unit(Slot(1, 0), eng.total_duration).visible);
        assert!(
            eng.timeline
                .cues_in(0., eng.timeline.total)
                .iter()
                .any(|c| matches!(c, TimelineCue::Death { .. }))
        );
    }
}
