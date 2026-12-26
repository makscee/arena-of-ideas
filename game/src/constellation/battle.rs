//! The recorded exchange uses the arena timeline and a separate presentation clock.
use super::graph::{self, GraphSpec};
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
    constellation::{Graph, NodeId, SourceId, Status, StatusId, combat::Kind, roster},
    director::BattleConfig,
    duel::{self, Outcome, Teams},
    tier_one::{Board, Effect, Reaction, Round, Slot, State, Status as CoreStatus, Wave},
    timeline::{ActiveCurve, BattleTimeline, BeatKind, StrikeSpec, UnitSample},
};
use bevy::prelude::Vec2 as BevyVec2;
use bevy_egui::egui::{
    Align2, Color32, CornerRadius, Key, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

/// Stable mapping between fixture `SourceId` and battle `Slot(side, id)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSlotInfo {
    pub source_id: SourceId,
    pub slot: Slot,
    pub hero_name: &'static str,
    pub label: &'static str,
}

impl UnitSlotInfo {
    pub fn entry(&self) -> &'static roster::Entry {
        roster::lab::entry(self.hero_name)
    }
    pub fn ability(&self) -> &'static str {
        self.entry().ability
    }
}

pub const BATTLE_UNITS: [UnitSlotInfo; 3] = [
    UnitSlotInfo {
        source_id: SourceId(2),
        slot: Slot(0, 0),
        hero_name: "Morbid",
        label: "Front ally",
    },
    UnitSlotInfo {
        source_id: SourceId(1),
        slot: Slot(0, 1),
        hero_name: "Protector",
        label: "Support",
    },
    UnitSlotInfo {
        source_id: SourceId(3),
        slot: Slot(1, 0),
        hero_name: "Redirector",
        label: "Attacker",
    },
];

pub const BATTLE_LINEUP: [usize; 2] = [2, 1];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectTarget {
    Unit(SourceId),
    Status(StatusId),
    SpentStatus(StatusId),
}

/// Pure, deterministic view of the battle at one exact timeline timestamp `t`.
#[derive(Clone, Debug)]
pub struct BattleMoment {
    pub time: f32,
    pub beat_index: usize,

    pub hp: Vec<(SourceId, u16)>,
    pub statuses: Vec<Status>,
    pub spent_statuses: Vec<Status>,
    pub active: Vec<NodeId>,
    /// The blocking status. It fires without its trigger, so its arrow stays quiet.
    pub blocking: Vec<NodeId>,
    pub armed: Vec<NodeId>,
    pub spent: Vec<NodeId>,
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

/// Compiled `BattleTimeline` + extracted keyframe timestamps for the guided shield-counter fight.
pub struct BattleEngine {
    pub clock: Clock,
    pub settings: Settings,
    pub timeline: BattleTimeline,
    pub spec: StrikeSpec,
    pub config: BattleConfig,
    pub total_duration: f32,
    actions: Vec<Action>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Badge {
    Hp(i16),
    Gain(NodeId, u16, StatusId),
    Block(NodeId, u16),
    Double(NodeId),
}

#[derive(Default)]
struct Action {
    launch: f32,
    land: f32,
    end: f32,
    focus: f32,
    strike: bool,
    label: &'static str,
    active: Vec<NodeId>,
    blocking: Vec<NodeId>,
    units: Vec<SourceId>,
    live: Vec<Status>,
    spent: Vec<Status>,
    badges: Vec<(SourceId, Badge)>,
}

impl Action {
    fn deposit(&self, cfg: &Settings) -> f32 {
        (self.land + cfg.punch + cfg.badge_hold + cfg.drop_time).min(self.end - 0.02)
    }
}

/// Each report beat is one simultaneous wave. Only this lineup's effects
/// need translation to the ordinary game’s animation vocabulary.
fn recorded_rounds(f: &Fixture) -> (Teams, Vec<Round>, Vec<Action>) {
    let teams: Teams = [0, 1].map(|side| {
        BATTLE_UNITS
            .iter()
            .filter(|u| u.slot.0 == side)
            .map(|u| duel::Unit::plain(u.slot.1, u.entry().power, u.entry().health))
            .collect()
    });
    let mut hp = BATTLE_UNITS.map(|u| u.entry().health);
    let mut actions: Vec<Action> = Vec::new();
    let mut statuses: Vec<Status> = Vec::new();

    let snapshot = |hp: [u16; 3], statuses: &[Status]| {
        let mut units = [Vec::new(), Vec::new()];
        for (u, health) in BATTLE_UNITS.iter().zip(hp) {
            let mut effects = CoreStatus::default();
            for st in statuses.iter().filter(|st| st.bearer == u.source_id) {
                match f.node(st.root).key.as_str() {
                    "shield" => effects.shield += st.charges,
                    "thorn" => effects.thorns += st.charges,
                    "expose" => effects.expose += st.charges,
                    _ => unreachable!("unknown recorded status"),
                }
            }
            units[u.slot.0].push(State::from_chain_snapshot(
                u.entry().power,
                u.entry().health,
                health,
                effects,
            ));
        }
        Board {
            units,
            order: [vec![0, 1], vec![0]],
            summons_created: 0,
            summons_created_by_side: [0, 0],
        }
    };
    let mut board = snapshot(hp, &statuses);
    let mut rounds: Vec<Round> = Vec::new();
    for beat in f.beats() {
        let mut reactions = Vec::new();
        let mut action = Action {
            live: beat.statuses.iter().cloned().collect(),
            ..Default::default()
        };
        for event in beat.waves.iter().flatten() {
            let detail = &f.report.details[&event.id];
            let target = event.target;
            if event.hp_delta != 0 {
                action.badges.push((target, Badge::Hp(event.hp_delta)));
            }
            for cost in &event.consumed {
                let st = statuses.iter().find(|s| s.id == cost.status).unwrap();
                if cost.absorbed > 0 {
                    action.active.push(st.root);
                    action.blocking.push(st.root);
                    action
                        .badges
                        .push((target, Badge::Block(st.root, cost.absorbed)));
                } else {
                    action.badges.push((target, Badge::Double(st.root)));
                    action.spent.push(st.clone());
                }
            }
            for id in &detail.granted {
                let st = action.live.iter().find(|st| st.id == *id).unwrap();
                action
                    .badges
                    .push((st.bearer, Badge::Gain(st.root, st.charges, *id)));
            }
            match detail.kind {
                Kind::Strike => {
                    action.strike = true;
                    action.units.extend([event.source, target]);
                }
                Kind::Activate => {
                    // Show the cause at contact before its first trail leaves.
                    let strike = actions.last_mut().expect("activation follows strike");
                    strike.active.push(event.node.unwrap());
                    strike.units.push(event.source);
                    strike.units.sort();
                }
                Kind::Death => {} // Zero HP schedules the native dissolve and cue.
                Kind::Grant | Kind::Heal | Kind::Hit => {
                    let id = event.node.unwrap();
                    action.active.push(id);
                    let node = f.node(id);
                    // The Shield bearer launches block responses. Other trails
                    // leave the caster, including the on-grant Thorns wave.
                    let owner = detail
                        .application
                        .and_then(|id| statuses.iter().find(|st| st.id == id))
                        .filter(|st| {
                            actions
                                .last()
                                .is_some_and(|a| a.blocking.contains(&st.root))
                        })
                        .map_or(event.source, |st| st.bearer);
                    action.units.extend([owner, target]);
                    let (label, effect) = match node.key.as_str() {
                        "shield" => ("Shield", Effect::Shield(node.amount)),
                        "thorn" => ("Grant", Effect::Thorns(node.amount)),
                        "heal" => ("Block", Effect::Mend(node.amount)),
                        "expose" => ("Block", Effect::Expose(node.amount)),
                        "shot" => ("Hit", Effect::MagicMissile(node.amount)),
                        _ => unreachable!("unknown recorded ability"),
                    };
                    action.label = label;
                    reactions.push(Reaction {
                        owner: slot_for_source(owner),
                        target: slot_for_source(event.target),
                        effect,
                    });
                }
                other => unreachable!("unexpected event in shield counter: {other:?}"),
            }
        }
        if action.strike {
            action.label = if action.blocking.is_empty() {
                "Wound"
            } else {
                "Absorb"
            };
        }
        action.units.sort();
        action.units.dedup();
        hp = BATTLE_UNITS.map(|u| beat.hp.iter().find(|(id, _)| *id == u.source_id).unwrap().1);
        statuses.clone_from(&action.live);
        actions.push(action);
        let after = snapshot(hp, &statuses);
        if reactions.is_empty() {
            let pair = |b: &Board| [b[0][0].stats(), b[1][0].stats()];
            let before_pair = pair(&board);
            let after_pair = pair(&after);
            rounds.push(Round {
                front: [0, 0],
                outcome: Outcome {
                    before: before_pair,
                    after: after_pair,
                    damage: [0, 1].map(|i| before_pair[i].health - after_pair[i].health),
                    fell: after_pair.map(|u| u.health == 0),
                    stepped_up: [false, false],
                },
                before: board,
                struck: after.clone(),
                waves: Vec::new(),
                stalled: false,
            });
        } else {
            rounds.last_mut().unwrap().waves.push(Wave {
                reactions,
                after: after.clone(),
                shared_kill: false,
                summoned: Vec::new(),
                transformed: Vec::new(),
                fatigue_level: None,
                turn_end_tick: false,
            });
        }
        board = after;
    }
    (teams, rounds, actions)
}

// The timeline stores native effect colours as pulse identifiers, including
// a separate id for a Mend arrival. Resolve the visible colour from the House.
fn house_accent(native: [u8; 3]) -> [u8; 3] {
    use arena_core::director as id;
    theme::house_rgb(match native {
        id::COLOR_SHIELD => "shield",
        id::COLOR_THORNS => "thorn",
        id::COLOR_VITALITY | id::COLOR_HEAL => "heal",
        id::COLOR_EXPOSE => "expose",
        id::COLOR_MAGIC_MISSILE => "shot",
        _ => panic!("unmapped battle pulse {native:?}"),
    })
}

impl BattleEngine {
    pub fn compile(f: &Fixture) -> Self {
        Self::with_settings(f, Settings::default())
    }
    pub fn with_settings(f: &Fixture, settings: Settings) -> Self {
        let spec = StrikeSpec::default();
        let config = BattleConfig::default();
        let (teams, rounds, mut actions) = recorded_rounds(f);
        let mut timeline = BattleTimeline::compile(&teams, BATTLE_LINEUP, &rounds, spec, config);

        for curve in &mut timeline.curves {
            curve.color = house_accent(curve.color);
        }

        let clock = Clock::new(&timeline.beats, &settings);
        let mut landings = clock.beats.iter().filter(|b| {
            matches!(
                b.kind,
                BeatKind::StrikeContact | BeatKind::WaveImpact { .. }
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
                BeatKind::WaveImpact { wave } => {
                    (phase(BeatKind::WaveFlight { wave }).start, hit.end)
                }
                _ => unreachable!(),
            };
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
        }
    }

    fn landing_at(&self, t: f32) -> Option<&Action> {
        self.actions.iter().find(|a| a.land <= t && t < a.end)
    }

    fn pending_status(&self, t: f32) -> Option<StatusId> {
        self.landing_at(t)
            .filter(|a| t < a.deposit(&self.settings))
            .and_then(|a| {
                a.badges.iter().find_map(|(_, b)| match b {
                    Badge::Gain(_, _, id) => Some(*id),
                    _ => None,
                })
            })
    }

    pub fn beat_focus_time(&self, beat_idx: usize) -> f32 {
        self.actions[beat_idx].focus
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    fn mid_flight(&self) -> Vec<f32> {
        self.actions
            .iter()
            .filter(|a| !a.strike)
            .map(|a| (a.land + a.launch) * 0.5)
            .collect()
    }

    pub fn sample_unit(&self, slot: Slot, t: f32) -> UnitSample {
        let clamped = self.clock.game(t).clamp(0.0, self.timeline.total);
        let mut sample = self.timeline.sample_unit(slot.0, slot.1, clamped);
        if sample.cast_glow > 0. || sample.buff_ring > 0. {
            sample.accent_color = house_accent(sample.accent_color);
        }
        sample
    }

    pub fn active_curves(&self, t: f32) -> Vec<ActiveCurve> {
        let clamped = self.clock.game(t).clamp(0.0, self.timeline.total);
        self.timeline.sample_curves(clamped)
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

        let launched = self.actions.partition_point(|a| a.launch <= t);
        let beat_index = launched.saturating_sub(1);
        let action = &self.actions[beat_index];
        let hp = [SourceId(1), SourceId(2), SourceId(3)]
            .into_iter()
            .map(|id| {
                (
                    id,
                    self.sample_unit(slot_for_source(id), t)
                        .state
                        .stats()
                        .health,
                )
            })
            .collect();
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
        if launched > 0 && (t < action.end || self.actions.get(launched).is_some_and(|a| !a.strike))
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
        let spent: Vec<NodeId> = spent_statuses.iter().map(|st| st.root).collect();

        BattleMoment {
            time: t,
            beat_index,

            hp,
            statuses,
            spent_statuses,
            active,
            blocking,
            armed,
            spent,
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

pub fn slot_for_source(id: SourceId) -> Slot {
    BATTLE_UNITS
        .iter()
        .find(|u| u.source_id == id)
        .map(|u| u.slot)
        .expect("source in the simulated formation")
}

pub fn unit_info_for_slot(slot: Slot) -> Option<&'static UnitSlotInfo> {
    BATTLE_UNITS.iter().find(|u| u.slot == slot)
}

pub fn unit_info_for_source(id: SourceId) -> Option<&'static UnitSlotInfo> {
    BATTLE_UNITS.iter().find(|u| u.source_id == id)
}

pub fn unit_visual_srgb(slot: Slot) -> [u8; 3] {
    theme::house_rgb(unit_info_for_slot(slot).expect("recorded hero").ability())
}

pub fn unit_ring_linear(_slot: Slot) -> [f32; 3] {
    rarity_linear(0)
}

pub fn battle_field(stage: BevyVec2) -> Field {
    Field::new(stage, &Lineup(BATTLE_LINEUP))
}

/// Build a status's remaining fragment graph (keeping exact node positions & directions).
fn status_fragment_graph(full: &Graph, st: &Status, spent: bool) -> Graph {
    let mut graph = rules::fragment_graph(full, st.root, if spent { &[] } else { &st.remaining });
    graph.owner = st.bearer;
    graph.nodes[0].amount = st.charges;
    graph
}

/// Serializable read-only snapshot exported in `window.arenaReview.battle_view`.
#[cfg(target_arch = "wasm32")]
pub fn probe_snapshot(s: &Session) -> serde_json::Value {
    let m = s.battle.moment_at(s.battle_time);
    let strip_nodes: Vec<_> =
        s.f.build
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
            "streak": BATTLE_UNITS.iter().any(|u| s.battle.pose_sample(u.slot, s.battle_time, s.reduced_motion).lunge_trail > 0.01)
        },
        "holds":[s.battle.settings.strike_hold,s.battle.settings.wave_hold],
        "mid_flight": s.battle.mid_flight(),
        "reduced_motion": s.reduced_motion,
        "beat": m.beat_index,
        "landings":s.battle.actions.iter().map(|a|a.land).collect::<Vec<_>>(),
        "winner":s.f.report.winner,
        "hp": m.hp.iter().map(|(u, h)| [u.0, u32::from(*h)]).collect::<Vec<_>>(),
        "pending":s.battle.pending_status(m.time).map(|id|id.0),
        "status_ids": m.statuses.iter().map(|st| [st.id.0, st.bearer.0, st.root.0, u32::from(st.charges)]).collect::<Vec<_>>(),
        "spent_status_ids": m.spent_statuses.iter().map(|st| [st.id.0, st.bearer.0, st.root.0]).collect::<Vec<_>>(),
        "active": m.active.iter().map(|n| n.0).collect::<Vec<_>>(),
        "armed": m.armed.iter().map(|n| n.0).collect::<Vec<_>>(),
        "spent": m.spent.iter().map(|n| n.0).collect::<Vec<_>>(),
        "active_units": m.active_units.iter().map(|u| u.0).collect::<Vec<_>>(),
        "strip_nodes": strip_nodes,
        "inspect_open": s.battle_inspect.is_some(),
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
        s.card_key = None;
        s.card_rules = false;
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
        s.card_rules = false;
        s.card_key = None;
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
    let field = battle_field(stage);

    let wide = screen.width() >= tokens::wide_layout();

    let header_bottom = paint_battle_header(ui, s, probe, screen, wide);
    if s.run.screen != super::model::Screen::Battle {
        return;
    }
    let seek_top = paint_battle_seekbar(ui, s, probe, screen);
    // A seek or step must change the graph, stats, and shader sample on this frame.
    let moment = s.battle.moment_at(s.battle_time);
    s.run.beat = moment.beat_index;

    // 3. Real game gold PWR & red HP orbs on every unit (via `unit_visual::paint_stats`),
    //    with active-unit dimming applied consistently.
    let mut unit_hit_rects: Vec<(SourceId, Pos2, f32)> = Vec::new();
    let mut unit_resting_x: Vec<(SourceId, f32, f32, f32)> = Vec::new();
    if !s.reduced_motion {
        for info in BATTLE_UNITS.iter().filter(|u| u.slot.1 == 0) {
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

    for info in BATTLE_UNITS {
        let sample = s
            .battle
            .pose_sample(info.slot, s.battle_time, s.reduced_motion);
        let Some(pose) = field.pose_for_sample(info.slot.0, &sample, s.battle.spec.weight) else {
            continue;
        };
        let dim = moment.unit_dim_alpha(info.source_id);
        if info.source_id == s.f.build.owner {
            let parents = [
                theme::key_color(info.ability()),
                theme::key_color(&s.f.other_parent.nodes[1].key),
            ];
            exchange::paint_fused_frame(ui, pose, parents, dim * sample.alpha);
        }
        if sample.stat_alpha > tokens::badge_cutoff() {
            let badge_alpha =
                sample.stat_alpha * sample.alpha.clamp(tokens::min_badge_alpha(), 1.0) * dim;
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

    // Compute non-overlapping Voronoi horizontal lanes for the 3 resting slots so under-unit graphs
    // and status rows NEVER collide with neighbors or leave the screen at 320..1280.
    unit_resting_x.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut lane_for_unit: Vec<(SourceId, f32, f32, f32, f32, f32)> = Vec::new();
    for i in 0..unit_resting_x.len() {
        let (sid, cx, orb_bot, alpha) = unit_resting_x[i];
        let left = if i == 0 {
            screen.left() + tokens::lane_margin()
        } else {
            (unit_resting_x[i - 1].1 + cx) * 0.5 + tokens::lane_gap()
        };
        let right = if i + 1 == unit_resting_x.len() {
            screen.right() - tokens::lane_margin()
        } else {
            (cx + unit_resting_x[i + 1].1) * 0.5 - tokens::lane_gap()
        };
        lane_for_unit.push((sid, cx, orb_bot, alpha, left, right));
    }

    let pending = s.battle.pending_status(s.battle_time);
    let mut destination = Pos2::ZERO;

    // 4. Resting under-unit tiny ability graphs + tiny status rows with >= 11px names.
    //    Also handle unit & status hover (desktop) and tap/click (all sizes).
    let mut hovered_any_target: Option<InspectTarget> = None;
    let mut clicked_target: Option<InspectTarget> = None;

    // Unit circle hit areas (recorded as controls `unit-1`, `unit-2`, `unit-3`).
    for &(sid, center, r) in &unit_hit_rects {
        let mut hit_r =
            Rect::from_center_size(center, Vec2::splat((r * 2.0).max(tokens::touch_size())));
        for &(_, other, _) in &unit_hit_rects {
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

    let full_build = s.run.graph(&s.f);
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
        if fade_alpha <= tokens::graph_cutoff() {
            continue;
        }
        let lane_w = lane_r - lane_l;
        let mut cursor_y = orb_bot + top_gap;

        // 4a. Every unit that owns an ability shows its own tiny nodes under its resting slot.
        if full_build.owner == sid {
            let owned_graph = &full_build;
            let nat = graph::tiny_natural_size(owned_graph, unit_node_r);
            let scale = (lane_w / nat.x).min(1.0);
            let r_eff = (unit_node_r * scale).max(tokens::min_resting_radius());
            let sz = graph::tiny_natural_size(owned_graph, r_eff);
            let gx = cx.clamp(lane_l + sz.x * 0.5, lane_r - sz.x * 0.5);
            let area = Rect::from_min_size(pos2(gx - sz.x * 0.5, cursor_y), sz);
            if area.bottom() <= seek_top - tokens::lane_margin() {
                let box_r = area.expand2(vec2(
                    tokens::resting_status_row_pad_x(),
                    tokens::resting_status_row_pad_y(),
                ));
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
                spec.spent = &moment.spent;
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
        for (st, is_spent) in live.chain(spent).filter(|(st, _)| st.bearer == sid) {
            let frag = status_fragment_graph(&full_build, st, is_spent);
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
                let lit = frag.nodes.iter().any(|n| moment.active.contains(&n.id));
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
            let row = StatusRow {
                destination: (pending == Some(st.id)).then_some(&mut destination),
                frag: &frag,
                label: &label,
                control_id: &control_id,
                unit_cx: cx,
                lane: Rect::from_min_max(
                    pos2(lane_l, cursor_y),
                    pos2(lane_r, seek_top - tokens::lane_margin()),
                ),
                node_r: status_node_r,
                font_sz: name_font_sz,
                text_col,
                fade_alpha,
                is_spent,
            };
            if let Some((row_rect, clicked, hovered)) =
                paint_resting_status_row(ui, probe, &mut s.assets, row, &moment)
            {
                cursor_y = row_rect.bottom() + tokens::resting_status_row_gap();
                if clicked {
                    clicked_target = Some(target);
                } else if wide && hovered {
                    hovered_any_target = Some(target);
                }
            }
        }
    }

    exchange::paint_badges(ui, s, probe, &unit_hit_rects, destination);
    // The ordinary impact rings use a minimum accent radius even on phones.
    let bottom = field.center.y
        - field.radius.max(tokens::exchange_min_clearance()) * tokens::chain_clearance();
    let height = if screen.height() < tokens::exchange_tall_screen() {
        tokens::exchange_short_height()
    } else {
        tokens::exchange_height()
    };
    let area = Rect::from_min_max(
        pos2(screen.left(), header_bottom.max(bottom - height)),
        pos2(screen.right(), bottom),
    );
    paint_exchange(ui, probe, s, &moment, area);

    // 7. Hover (desktop) / click / tap inspection state machine.
    if let Some(target) = clicked_target {
        if s.battle_inspect == Some(target) && s.battle_inspect_pinned {
            close_inspect(s);
        } else {
            open_inspect(s, target, true);
        }
    } else if wide && (!s.battle_inspect_pinned || hovered_any_target.is_some()) {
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
        let strip_bottom = probe
            .exchange
            .iter()
            .map(|(_, _, y, r)| y + r * tokens::active_halo_scale())
            .fold(0., f32::max);
        let strip_right = probe
            .exchange
            .iter()
            .map(|(_, x, _, _)| x + tokens::exchange_right_pad())
            .fold(0., f32::max);
        // Probe the upper layer independently of the field it covers.
        let mut overlay = Probe::default();
        let card_rect = paint_inspect_overlay(
            ui,
            s,
            &mut overlay,
            target,
            &moment,
            &full_build,
            screen,
            header_bottom,
            seek_top,
            right_edge.max(strip_right),
            strip_bottom,
            wide,
        );
        if s.battle_inspect.is_some() {
            s.battle_inspect_rect = Some(card_rect);
            *probe = overlay;
        }
    }
}

struct StatusRow<'a> {
    destination: Option<&'a mut Pos2>,
    frag: &'a Graph,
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
        destination,
        frag,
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
    let pad_x = tokens::resting_status_row_pad_x();
    let pad_y = tokens::resting_status_row_pad_y();
    let gap = tokens::resting_status_icon_text_gap();

    let nat = graph::tiny_natural_size(frag, node_r);
    let inline_w = nat.x + gap + text_sz.x + pad_x * 2.0;

    // Prefer side-by-side `[tiny graph] Name` whenever it fits inside this unit's non-overlapping lane;
    // on very narrow lanes (e.g. multi-branch status at 320px), stack name cleanly directly under the tiny graph.
    let stacked = inline_w > lane_w;
    let (row_w, row_h, graph_r, text_pos, text_align, r_draw) = if !stacked {
        let h = (nat.y.max(text_sz.y) + pad_y * 2.0).max(tokens::touch_size());
        if top_y + h > max_bottom {
            return None;
        }
        let cx = unit_cx.clamp(lane_l + inline_w * 0.5, lane_r - inline_w * 0.5);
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
        let cx = unit_cx.clamp(lane_l + w * 0.5, lane_r - w * 0.5);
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
        return None;
    }
    let cx = unit_cx.clamp(lane_l + row_w * 0.5, lane_r - row_w * 0.5);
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
    spec.active = if is_spent { &[] } else { &moment.active };
    spec.armed = if is_spent { &[] } else { &moment.armed };
    spec.spent = &moment.spent;
    spec.fired_muted = &fired_muted;
    spec.dim_inactive = !moment.active.is_empty();
    graph::paint_graph(ui, probe, assets, graph_r, &spec);

    probe.push_panel(hit_rect);
    theme::paint_text(ui, probe, text_pos, text_align, label, font, text_col);
    probe.pop_panel();

    Some((hit_rect, resp.clicked(), resp.hovered()))
}

mod exchange;
use exchange::paint_exchange;

fn step(s: &mut Session, forward: bool) {
    close_inspect(s);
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
    let play_width = if screen.width() < tokens::tiny_layout() {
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
        "reset",
        "Reset",
        tokens::battle_sub(),
        !wide,
    ) {
        *s = Session::new("shop", "");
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
    let step_y = if wide { y } else { y + h + gap };
    let prev = Rect::from_min_size(pos2(reset.left(), step_y), vec2(tokens::step_width(), h));
    let prev = if wide {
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
    if s.battle_time >= s.battle.actions.last().unwrap().land {
        let shop = Rect::from_min_size(
            pos2(next.right() + gap, step_y),
            vec2(tokens::next_width(), h),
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
    next.bottom()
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
    let beat = s.battle.moment_at(s.battle_time).beat_index;
    let name = s.battle.actions[beat].label;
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
    full: &Graph,
    screen: Rect,
    header: f32,
    seek_top: f32,
    right: f32,
    strip_bottom: f32,
    wide: bool,
) -> Rect {
    let unit = matches!(target, InspectTarget::Unit(_));
    let sid = match target {
        InspectTarget::Unit(id) => id,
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
    let info = unit_info_for_source(sid).unwrap();
    let statuses: Vec<_> = moment
        .statuses
        .iter()
        .chain(&moment.spent_statuses)
        .filter(|st| st.bearer == sid)
        .collect();
    let current = match target {
        InspectTarget::Unit(_) => statuses.first().copied(),
        InspectTarget::Status(id) | InspectTarget::SpentStatus(id) => {
            statuses.iter().find(|st| st.id == id).copied()
        }
    };
    let owned = unit && full.owner == sid;
    let graph = if owned {
        Some(full.clone())
    } else {
        current.map(|st| status_fragment_graph(full, st, moment.spent_statuses.contains(st)))
    };
    let gap = tokens::hud_gap();
    let rect = if wide {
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
                (strip_bottom + half).min(screen.bottom() - tokens::phone_inspect_height()),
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
    let card = super::card::Card {
        unit,
        info,
        graph: graph.as_ref(),
        statuses,
        current,
        moment,
        wide,
    };
    match card.paint(ui, probe, s, rect) {
        super::card::Action::Close => close_inspect(s),
        super::card::Action::Inspect(target) => open_inspect(s, target, true),
        super::card::Action::None => {}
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
            assert_eq!(unit_visual_srgb(u.slot), theme::house_rgb(key));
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
    fn cards_and_resting_graphs_fit_at_each_checkpoint() {
        use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};
        for (w, h) in [
            (320., 568.),
            (375., 667.),
            (390., 720.),
            (960., 600.),
            (1280., 760.),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let mut s = Session::new("block", "");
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
                cases.extend(BATTLE_UNITS.map(|u| Some(InspectTarget::Unit(u.source_id))));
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
                    s.card_key = None;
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
                    if let Some(card) = s.battle_inspect_rect {
                        assert!(screen.contains_rect(card), "{w} {case:?}: {card:?}");
                        for (_, x, y, r) in &strip {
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
                        assert_eq!(
                            probe.resting_graphs.len(),
                            1 + m.statuses.len() + m.spent_statuses.len()
                        );
                    }
                    for (label, x, y, x1, y1, l, t, r, b) in &probe.text_rects {
                        let bounds = Rect::from_min_max(pos2(*x, *y), pos2(*x1, *y1));
                        let panel = Rect::from_min_max(pos2(*l, *t), pos2(*r, *b));
                        if !panel.expand(1.5).contains_rect(bounds) || !screen.contains_rect(bounds)
                        {
                            panic!("clipped {w} {label:?} {bounds:?} in {panel:?}");
                        }
                        for (other, a, b, c, d, ..) in &probe.text_rects {
                            let other_rect = Rect::from_min_max(pos2(*a, *b), pos2(*c, *d));
                            if bounds != other_rect && bounds.shrink(0.5).intersects(other_rect) {
                                panic!(
                                    "collision {w} {label:?} {bounds:?} {other:?} {other_rect:?}"
                                );
                            }
                        }
                        for (key, cx, cy, radius) in &probe.node_circles {
                            let center = pos2(*cx, *cy);
                            if (center - bounds.clamp(center)).length() < radius - 1.0 {
                                panic!(
                                    "overlaps {w} {label:?} {bounds:?} {key} {center:?} {radius}"
                                );
                            }
                        }
                        for (key, a, b, c, d) in &probe.control_rects {
                            let ctl = Rect::from_min_max(pos2(*a, *b), pos2(*c, *d));
                            if ctl != panel && bounds.shrink(0.6).intersects(ctl) {
                                panic!("overlaps control {w} {label:?} {bounds:?} {key} {ctl:?}");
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
            let mut s = Session::new("wound", "");
            let ctx = Context::default();
            let raw = RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run(raw.clone(), theme::ensure_fonts);
            for (reduced, scale) in [(false, 1.), (false, 1.25), (true, 1.)] {
                s.reduced_motion = reduced;
                s.battle.settings.number_scale = scale;
                for frame in 0..(s.battle.total_duration * 60.) as usize {
                    s.battle_time = frame as f32 / 60.;
                    let Some(a) = s.battle.landing_at(s.battle_time) else {
                        continue;
                    };
                    let landed = s.battle_time >= a.deposit(&s.battle.settings);
                    let count = a.live.len() + a.spent.len()
                        - usize::from(
                            !landed && a.badges.iter().any(|(_, b)| matches!(b, Badge::Gain(..))),
                        );
                    let mut probe = Probe::default();
                    let _ = ctx.run(raw.clone(), |ctx| {
                        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                            probe = Probe::default();
                            probe.push_panel(screen);
                            show_battle(ui, &mut s, &mut probe, screen);
                        });
                    });
                    assert_eq!(probe.resting_graphs.len(), 1 + count, "rows {w} {frame}");
                    let mut circles = probe.orbs;
                    for (_, label, x, y, r) in probe.numbers {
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
