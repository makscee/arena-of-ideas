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
    constellation::{Graph, NodeId, SourceId, Status, StatusId},
    director::BattleConfig,
    duel::{self, Outcome, Teams},
    tier_one::{Board, Effect, Reaction, Round, Slot, State, Status as CoreStatus, Wave},
    timeline::{ActiveCurve, BattleTimeline, BeatKind, StrikeSpec, TextKind, UnitSample},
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
    pub power: u16,
    pub max_hp: u16,
}

impl UnitSlotInfo {
    pub fn ability(&self) -> &'static str {
        arena_core::constellation::roster::POOL
            .iter()
            .find(|e| e.hero == self.hero_name)
            .expect("recorded hero must belong to the playtest roster")
            .ability
    }
}

pub const BATTLE_UNITS: [UnitSlotInfo; 3] = [
    UnitSlotInfo {
        source_id: SourceId(2),
        slot: Slot(0, 0),
        hero_name: "Caster",
        label: "Front ally",
        power: 2,
        max_hp: 3,
    },
    UnitSlotInfo {
        source_id: SourceId(1),
        slot: Slot(0, 1),
        hero_name: "Protector",
        label: "Support",
        power: 4,
        max_hp: 1,
    },
    UnitSlotInfo {
        source_id: SourceId(3),
        slot: Slot(1, 0),
        hero_name: "Bat",
        label: "Attacker",
        power: 1,
        max_hp: 6,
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
    pub wave_index: usize,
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
            tokens::INACTIVE_UNIT_ALPHA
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
    pub beat_focus: [f32; 4],
    pub r0_contact_t: f32,
    pub r0_w0_flight_t: f32,
    pub r0_w0_impact_t: f32,
    pub r0_w1_flight_t: f32,
    pub r0_end_t: f32,
    pub r1_start_t: f32,
    pub r1_contact_t: f32,
    pub r1_w0_flight_t: f32,
    pub r1_w0_impact_t: f32,
    pub r1_w1_flight_t: f32,
    pub r1_w1_impact_t: f32,
    pub r1_w1_end_t: f32,
    applications: Vec<(f32, Applications)>,
}

#[derive(Clone, Default)]
struct Applications {
    live: Vec<Status>,
    spent: Vec<Status>,
}

/// Translate the recording, not the sandbox combat rules. Each strike opens a
/// round. All effects within one recorded wave use the same starting board.
fn recorded_rounds(f: &Fixture) -> (Teams, Vec<Round>, Vec<Applications>) {
    let teams: Teams = [0, 1].map(|side| {
        BATTLE_UNITS
            .iter()
            .filter(|u| u.slot.0 == side)
            .map(|u| duel::Unit::plain(u.slot.1, u.power, u.max_hp))
            .collect()
    });
    let mut hp = BATTLE_UNITS.map(|u| u.max_hp);
    let mut applications = Vec::new();
    let mut statuses: Vec<Status> = Vec::new();
    let mut spent = Vec::new();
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
                u.power, u.max_hp, health, effects,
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
    for beat in &f.beats {
        for events in &beat.waves {
            let mut reactions = Vec::new();
            for event in events {
                let idx = BATTLE_UNITS
                    .iter()
                    .position(|u| u.source_id == event.target)
                    .unwrap();
                hp[idx] = hp[idx].checked_add_signed(event.hp_delta).unwrap();
                for cost in &event.consumed {
                    let st = statuses.iter_mut().find(|s| s.id == cost.status).unwrap();
                    if st.charges == cost.charges {
                        spent.push(st.clone());
                    }
                    st.charges -= cost.charges;
                }
                statuses.retain(|st| st.charges != 0);
                if let Some(id) = event.node {
                    let node = f.node(id);
                    statuses.extend(
                        beat.statuses
                            .iter()
                            .filter(|s| s.root == id && s.bearer == event.target)
                            .cloned(),
                    );
                    // The Shield bearer launches its two block responses. The
                    // recording retains the original caster as their source.
                    let owner = if beat.key == "block" {
                        beat.waves[0][0].target
                    } else {
                        event.source
                    };
                    let effect = match node.key.as_str() {
                        "shield" => Effect::Shield(node.amount),
                        "thorn" => Effect::Thorns(node.amount),
                        "heal" => Effect::Mend(node.amount),
                        "expose" => Effect::Expose(node.amount),
                        "shot" => Effect::MagicMissile(node.amount),
                        _ => unreachable!("unknown recorded ability"),
                    };
                    reactions.push(Reaction {
                        owner: slot_for_source(owner),
                        target: slot_for_source(event.target),
                        effect,
                    });
                }
            }
            applications.push(Applications {
                live: statuses.clone(),
                spent: spent.clone(),
            });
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
    }
    (teams, rounds, applications)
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
        let (teams, rounds, waves) = recorded_rounds(f);
        let mut timeline = BattleTimeline::compile(&teams, BATTLE_LINEUP, &rounds, spec, config);

        for curve in &mut timeline.curves {
            curve.color = house_accent(curve.color);
        }

        // The sandbox adds caster power to Mend and adds Expose to damage.
        // Here the recording already supplies actual HP deltas. Preserve the
        // engine's number slots, timing and animation, overriding only amounts.
        let mut deltas = f
            .beats
            .iter()
            .flat_map(|b| b.waves.iter().flatten())
            .filter(|e| e.hp_delta != 0);
        timeline.texts.retain_mut(|txt| {
            let amount = match &mut txt.kind {
                TextKind::Damage { amount } | TextKind::Heal { amount } if *amount > 0 => amount,
                _ => return false,
            };
            let event = deltas.next().expect("recorded HP change");
            assert_eq!(txt.slot, slot_for_source(event.target));
            *amount = event.hp_delta.unsigned_abs();
            true
        });
        assert!(deltas.next().is_none());

        let clock = Clock::new(&timeline.beats, &settings);
        let find_beat = |round: usize, kind: BeatKind| {
            clock
                .beats
                .iter()
                .find(|b| b.round == round && b.kind == kind)
                .cloned()
                .expect("compiled beat exists")
        };

        let r0_contact = find_beat(0, BeatKind::StrikeContact);
        let r0_w0_flight = find_beat(0, BeatKind::WaveFlight { wave: 0 });
        let r0_w0_impact = find_beat(0, BeatKind::WaveImpact { wave: 0 });
        let r0_w1_flight = find_beat(0, BeatKind::WaveFlight { wave: 1 });
        let r0_w1_impact = find_beat(0, BeatKind::WaveImpact { wave: 1 });

        let r1_windup = find_beat(1, BeatKind::StrikeWindup);
        let r1_contact = find_beat(1, BeatKind::StrikeContact);
        let r1_w0_flight = find_beat(1, BeatKind::WaveFlight { wave: 0 });
        let r1_w0_impact = find_beat(1, BeatKind::WaveImpact { wave: 0 });
        let r1_w1_flight = find_beat(1, BeatKind::WaveFlight { wave: 1 });
        let r1_w1_impact = find_beat(1, BeatKind::WaveImpact { wave: 1 });

        let beat_focus = [
            r0_contact.focus,
            r0_w1_impact.focus,
            r1_w0_impact.focus,
            r1_w1_impact.focus,
        ];

        // Match every application and consumption to the strike or impact
        // that caused it, including charges spent before a response flies.
        let contacts: Vec<_> = clock
            .beats
            .iter()
            .filter(|b| {
                matches!(
                    b.kind,
                    BeatKind::StrikeContact | BeatKind::WaveImpact { .. }
                )
            })
            .map(|b| b.start)
            .collect();
        assert_eq!(contacts.len(), waves.len());
        let applications = contacts.into_iter().zip(waves).collect();
        let total_duration = clock.presentation(timeline.total);

        Self {
            clock,
            settings,
            timeline,
            spec,
            config,
            total_duration,
            beat_focus,
            r0_contact_t: r0_contact.start,
            r0_w0_flight_t: r0_w0_flight.start,
            r0_w0_impact_t: r0_w0_impact.start,
            r0_w1_flight_t: r0_w1_flight.start,
            r0_end_t: r0_w1_impact.end,
            r1_start_t: r1_windup.start,
            r1_contact_t: r1_contact.start,
            r1_w0_flight_t: r1_w0_flight.start,
            r1_w0_impact_t: r1_w0_impact.start,
            r1_w1_flight_t: r1_w1_flight.start,
            r1_w1_impact_t: r1_w1_impact.start,
            r1_w1_end_t: r1_w1_impact.end,
            applications,
        }
    }

    pub fn beat_focus_time(&self, beat_idx: usize) -> f32 {
        self.beat_focus[beat_idx.min(3)]
    }

    /// Timestamp mid-Grant (wave 0 in flight: Shield 2 firing, Thorns 1 not yet landed).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn mid_grant_time(&self) -> f32 {
        (self.r0_w0_flight_t + self.r0_w0_impact_t) * 0.5
    }

    /// Timestamp mid-Block (wave 1 in flight: Shield blocked 1, Heal +1 & Expose 1 in flight, Front ally HP still 2).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn mid_block_time(&self) -> f32 {
        (self.r1_w0_flight_t + self.r1_w0_impact_t) * 0.5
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

        let beat_index = if t < self.r0_w0_flight_t {
            0
        } else if t < self.r1_start_t {
            1
        } else if t < self.r1_w1_flight_t {
            2
        } else {
            3
        };

        let wave_index = match beat_index {
            0 => 0,
            1 => usize::from(t >= self.r0_w1_flight_t),
            2 => usize::from(t >= self.r1_w0_flight_t),
            _ => 0,
        };

        // Sample live HP directly from the compiled BattleTimeline (exact parity with orbs!).
        let hp: Vec<(SourceId, u16)> = [SourceId(1), SourceId(2), SourceId(3)]
            .into_iter()
            .map(|sid| {
                let slot = slot_for_source(sid);
                let sample = self.sample_unit(slot, t);
                (sid, sample.state.stats().health)
            })
            .collect();

        let Applications {
            live: statuses,
            spent: spent_statuses,
        } = self
            .applications
            .iter()
            .rev()
            .find(|(at, _)| *at <= t)
            .map(|(_, a)| a.clone())
            .unwrap_or_default();

        // Keep the entire build in place. History belongs to the current
        // exchange and resets during the interval before the next windup.
        let (active, active_units, fired) = if t < self.r0_contact_t || t >= self.r1_w1_end_t {
            (vec![], vec![], vec![])
        } else if t < self.r0_w0_flight_t {
            (vec![0], vec![3, 2, 1], vec![])
        } else if t < self.r0_w1_flight_t {
            (vec![1], vec![1, 2], vec![0])
        } else if t < self.r0_end_t {
            (vec![2], vec![1, 2], vec![0, 1])
        } else if t < self.r1_start_t {
            (vec![], vec![], vec![])
        } else if t < self.r1_contact_t {
            (vec![], vec![3, 2], vec![])
        } else if t < self.r1_w0_flight_t {
            (vec![1], vec![3, 2], vec![])
        } else if t < self.r1_w1_flight_t {
            (vec![3, 4], vec![2, 3], vec![1])
        } else {
            (vec![5], vec![1, 3], vec![1, 3, 4])
        };
        let active = active.into_iter().map(NodeId).collect();
        let blocking = if t >= self.r1_contact_t && t < self.r1_w0_flight_t {
            vec![NodeId(1)]
        } else {
            vec![]
        };
        let active_units = active_units.into_iter().map(SourceId).collect();
        let fired = fired.into_iter().map(NodeId).collect();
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
            wave_index,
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
        let eps = tokens::BEAT_STEP_TOLERANCE;
        if forward {
            for (idx, &ft) in self.beat_focus.iter().enumerate() {
                if ft > current_t + eps {
                    return (idx, ft);
                }
            }
            (3, self.total_duration)
        } else {
            for (idx, &ft) in self.beat_focus.iter().enumerate().rev() {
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
        .unwrap_or(Slot(0, 0))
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
        "mid_flight": [s.battle.mid_grant_time(), s.battle.mid_block_time()],
        "reduced_motion": s.reduced_motion,
        "beat": m.beat_index,
        "wave_index": m.wave_index,
        "hp": m.hp.iter().map(|(u, h)| [u.0, u32::from(*h)]).collect::<Vec<_>>(),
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

    let wide = screen.width() >= tokens::WIDE_LAYOUT;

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
        if sample.stat_alpha > tokens::BADGE_CUTOFF {
            let badge_alpha =
                sample.stat_alpha * sample.alpha.clamp(tokens::MIN_BADGE_ALPHA, 1.0) * dim;
            unit_visual::paint_battle_stats(ui.painter(), pose, &sample, badge_alpha);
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
            screen.left() + tokens::LANE_MARGIN
        } else {
            (unit_resting_x[i - 1].1 + cx) * 0.5 + tokens::LANE_GAP
        };
        let right = if i + 1 == unit_resting_x.len() {
            screen.right() - tokens::LANE_MARGIN
        } else {
            (cx + unit_resting_x[i + 1].1) * 0.5 - tokens::LANE_GAP
        };
        lane_for_unit.push((sid, cx, orb_bot, alpha, left, right));
    }

    // 4. Resting under-unit tiny ability graphs + tiny status rows with >= 11px names.
    //    Also handle unit & status hover (desktop) and tap/click (all sizes).
    let mut hovered_any_target: Option<InspectTarget> = None;
    let mut clicked_target: Option<InspectTarget> = None;

    // Unit circle hit areas (recorded as controls `unit-1`, `unit-2`, `unit-3`).
    for &(sid, center, r) in &unit_hit_rects {
        let mut hit_r =
            Rect::from_center_size(center, Vec2::splat((r * 2.0).max(tokens::TOUCH_SIZE)));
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
        tokens::RESTING_STATUS_TOP_GAP_DESKTOP
    } else {
        tokens::RESTING_STATUS_TOP_GAP_PHONE
    };
    let name_font_sz = if wide {
        tokens::RESTING_STATUS_NAME_FONT_DESKTOP
    } else {
        tokens::RESTING_STATUS_NAME_FONT_PHONE
    };
    let unit_node_r = if wide {
        tokens::RESTING_UNIT_NODE_RADIUS_DESKTOP
    } else {
        tokens::RESTING_UNIT_NODE_RADIUS_PHONE
    };
    let status_node_r = if wide {
        tokens::RESTING_STATUS_NODE_RADIUS_DESKTOP
    } else {
        tokens::RESTING_STATUS_NODE_RADIUS_PHONE
    };

    for &(sid, cx, orb_bot, fade_alpha, lane_l, lane_r) in &lane_for_unit {
        if fade_alpha <= tokens::GRAPH_CUTOFF {
            continue;
        }
        let lane_w = lane_r - lane_l;
        let mut cursor_y = orb_bot + top_gap;

        // 4a. Every unit that owns an ability shows its own tiny nodes under its resting slot.
        if full_build.owner == sid {
            let owned_graph = &full_build;
            let nat = graph::tiny_natural_size(owned_graph, unit_node_r);
            let scale = (lane_w / nat.x).min(1.0);
            let r_eff = (unit_node_r * scale).max(tokens::MIN_RESTING_RADIUS);
            let sz = graph::tiny_natural_size(owned_graph, r_eff);
            let gx = cx.clamp(lane_l + sz.x * 0.5, lane_r - sz.x * 0.5);
            let area = Rect::from_min_size(pos2(gx - sz.x * 0.5, cursor_y), sz);
            if area.bottom() <= seek_top - tokens::LANE_MARGIN {
                let box_r = area.expand2(vec2(
                    tokens::RESTING_STATUS_ROW_PAD_X,
                    tokens::RESTING_STATUS_ROW_PAD_Y,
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
                        CornerRadius::same(tokens::RESTING_ROW_CORNER_RADIUS as u8),
                        tokens::RESTING_ROW_HOVER_BG,
                        Stroke::new(
                            tokens::ROW_STROKE,
                            theme::with_alpha(
                                theme::BORDER,
                                tokens::UNIT_BORDER_ALPHA * fade_alpha,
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

                cursor_y = hit_r.bottom() + tokens::RESTING_STATUS_ROW_GAP;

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
                    theme::with_alpha(theme::MUTED, tokens::SPENT_LABEL_ALPHA * fade_alpha),
                    InspectTarget::SpentStatus(st.id),
                    format!("spent-{}", st.id.0),
                )
            } else {
                let lit = frag.nodes.iter().any(|n| moment.active.contains(&n.id));
                let alpha = if lit {
                    1.
                } else {
                    tokens::RESTING_NAME_OPACITY
                };
                (
                    format!("{name} {}", st.charges),
                    theme::with_alpha(theme::key_ink(key), alpha * fade_alpha),
                    InspectTarget::Status(st.id),
                    format!("status-{}", st.id.0),
                )
            };
            let row = StatusRow {
                frag: &frag,
                label: &label,
                control_id: &control_id,
                unit_cx: cx,
                lane: Rect::from_min_max(
                    pos2(lane_l, cursor_y),
                    pos2(lane_r, seek_top - tokens::LANE_MARGIN),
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
                cursor_y = row_rect.bottom() + tokens::RESTING_STATUS_ROW_GAP;
                if clicked {
                    clicked_target = Some(target);
                } else if wide && hovered {
                    hovered_any_target = Some(target);
                }
            }
        }
    }

    paint_battle_hp_numbers(ui, s, probe, &unit_hit_rects);
    let area = Rect::from_min_max(
        pos2(screen.left(), header_bottom),
        pos2(
            screen.right(),
            (field.center.y - field.radius * tokens::CHAIN_CLEARANCE)
                .min(header_bottom + if screen.height() < 600. { 124. } else { 154. }),
        ),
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
                .is_some_and(|r| ui.rect_contains_pointer(r.expand(tokens::INSPECT_ANCHOR_GAP)));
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
            .map(|(_, _, y, r)| y + r * tokens::ACTIVE_HALO_SCALE)
            .fold(0., f32::max);
        let strip_right = probe
            .exchange
            .iter()
            .map(|(_, x, _, _)| x + 38.)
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
    let pad_x = tokens::RESTING_STATUS_ROW_PAD_X;
    let pad_y = tokens::RESTING_STATUS_ROW_PAD_Y;
    let gap = tokens::RESTING_STATUS_ICON_TEXT_GAP;

    let nat = graph::tiny_natural_size(frag, node_r);
    let inline_w = nat.x + gap + text_sz.x + pad_x * 2.0;

    // Prefer side-by-side `[tiny graph] Name` whenever it fits inside this unit's non-overlapping lane;
    // on very narrow lanes (e.g. multi-branch status at 320px), stack name cleanly directly under the tiny graph.
    let stacked = inline_w > lane_w;
    let (row_w, row_h, graph_r, text_pos, text_align, r_draw) = if !stacked {
        let h = (nat.y.max(text_sz.y) + pad_y * 2.0).max(tokens::TOUCH_SIZE);
        if top_y + h > max_bottom {
            return None;
        }
        let cx = unit_cx.clamp(lane_l + inline_w * 0.5, lane_r - inline_w * 0.5);
        let left = cx - inline_w * 0.5;
        let gr = Rect::from_min_size(pos2(left + pad_x, top_y + (h - nat.y) * 0.5), nat);
        let tp = pos2(
            gr.right() + gap,
            top_y + h * 0.5 + (h - tokens::TOUCH_SIZE).max(0.) * 0.5,
        );
        (inline_w, h, gr, tp, Align2::LEFT_CENTER, node_r)
    } else {
        let g_scale = ((lane_w - pad_x * 2.0) / nat.x).min(1.0);
        let r_eff = (node_r * g_scale).max(tokens::MIN_RESTING_RADIUS);
        let g_sz = graph::tiny_natural_size(frag, r_eff);
        let w = (g_sz.x.max(text_sz.x) + pad_x * 2.0).min(lane_w);
        let h = g_sz.y + tokens::STACKED_LABEL_GAP + text_sz.y + pad_y * 2.0;
        if top_y + h > max_bottom {
            return None;
        }
        let cx = unit_cx.clamp(lane_l + w * 0.5, lane_r - w * 0.5);
        let gr = Rect::from_min_size(pos2(cx - g_sz.x * 0.5, top_y + pad_y), g_sz);
        let tp = pos2(
            cx,
            gr.bottom() + tokens::STACKED_LABEL_GAP + text_sz.y * 0.5,
        );
        (w, h, gr, tp, Align2::CENTER_CENTER, r_eff)
    };

    let cx = unit_cx.clamp(lane_l + row_w * 0.5, lane_r - row_w * 0.5);
    let row_rect = Rect::from_min_size(pos2(cx - row_w * 0.5, top_y), vec2(row_w, row_h));
    let hit_rect = Rect::from_center_size(
        row_rect.center(),
        vec2(
            row_rect.width().max(tokens::TOUCH_SIZE).min(lane_w),
            row_rect.height(),
        ),
    );
    let resp = theme::hit(ui, probe, control_id, hit_rect, Sense::click());

    // Keep resting rows clean and borderless on the black field; show subtle pill only on hover.
    if resp.hovered() {
        let root_col = theme::key_ink(&frag.nodes[0].key);
        ui.painter().rect(
            hit_rect,
            CornerRadius::same(tokens::RESTING_ROW_CORNER_RADIUS as u8),
            tokens::RESTING_ROW_HOVER_BG,
            Stroke::new(
                tokens::ROW_STROKE,
                theme::with_alpha(root_col, tokens::HOVER_BORDER_ALPHA * fade_alpha),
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
use exchange::{paint_battle_hp_numbers, paint_exchange};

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
    let pad = tokens::BATTLE_TOP_PAD;
    let gap = tokens::HUD_GAP;
    let h = if wide {
        tokens::BATTLE_BTN_H_DESKTOP
    } else {
        tokens::BATTLE_BTN_H_PHONE
    };
    let y = screen.top() + pad;
    let mut x = screen.right() - pad;
    let mut place = |width: f32| {
        x -= width;
        let r = Rect::from_min_size(pos2(x, y), vec2(width, h));
        x -= gap;
        r
    };
    let play_width = if screen.width() < tokens::TINY_LAYOUT {
        62.
    } else {
        tokens::PLAYBACK_WIDTH
    };
    let replay = place(play_width);
    let pause = place(play_width);
    let speed = place(if wide { 54. } else { tokens::SPEED_WIDTH });
    let reset = Rect::from_min_size(pos2(screen.left() + pad, y), vec2(tokens::RESET_WIDTH, h));
    if hud_button(
        ui,
        probe,
        reset,
        "reset",
        "Reset",
        tokens::BATTLE_SUB,
        !wide,
    ) {
        *s = Session::new("shop", "");
        return reset.bottom();
    }
    let tune = place(if wide { 54. } else { tokens::SPEED_WIDTH });
    if hud_button(ui, probe, tune, "tune", "Tune", tokens::BATTLE_SUB, !wide) {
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
        tokens::BATTLE_MINT,
        !wide,
    ) {
        let speeds = tokens::SPEED_PRESETS;
        let current = speeds
            .iter()
            .position(|v| *v == s.battle_speed)
            .unwrap_or_default();
        s.battle_speed = speeds[(current + 1) % speeds.len()];
    }
    if hud_button(ui, probe, pause, "pause", label, tokens::BATTLE_INK, !wide) {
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
        tokens::BATTLE_INK,
        !wide,
    ) {
        restart(s);
    }
    let step_y = if wide { y } else { y + h + gap };
    let prev = Rect::from_min_size(pos2(reset.left(), step_y), vec2(tokens::STEP_WIDTH, h));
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
        tokens::BATTLE_SUB,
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
        tokens::BATTLE_SUB,
        !wide,
    ) {
        step(s, true);
    }
    if s.battle_time >= s.battle.r1_w1_impact_t {
        let shop = Rect::from_min_size(
            pos2(next.right() + gap, step_y),
            vec2(tokens::NEXT_WIDTH, h),
        );
        if hud_button(
            ui,
            probe,
            shop,
            "next",
            "Next shop",
            tokens::BATTLE_GOLD,
            !wide,
        ) {
            close_inspect(s);
            s.playing = false;
            s.run.beat = s.f.beats.len() - 1;
            s.run.advance(&s.f);
        }
    }
    next.bottom()
}

fn paint_battle_seekbar(ui: &mut Ui, s: &mut Session, probe: &mut Probe, screen: Rect) -> f32 {
    let margin = tokens::BATTLE_SEEK_MARGIN;
    let bar = Rect::from_min_size(
        pos2(
            screen.left() + margin,
            screen.bottom() - margin - tokens::BAR_HEIGHT,
        ),
        vec2(screen.width() - margin * 2.0, tokens::BAR_HEIGHT),
    );
    theme::panel(
        ui,
        bar,
        tokens::BATTLE_BAR_BG,
        tokens::BATTLE_BAR_BORDER,
        tokens::HUD_RADIUS,
    );
    probe.push_panel(bar);
    let track = Rect::from_min_max(
        pos2(
            bar.left() + tokens::SEEK_INSET,
            bar.bottom() - tokens::BATTLE_SEEK_H - margin * 0.5,
        ),
        pos2(
            bar.right() - tokens::SEEK_INSET,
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
    let name = ["Wound", "Grant", "Block", "Hit"][beat];
    let cy = (bar.top() + track.top()) * 0.5;
    theme::paint_text(
        ui,
        probe,
        pos2(track.left(), cy),
        Align2::LEFT_CENTER,
        name,
        theme::font_bold(tokens::SEEK_FONT),
        tokens::BATTLE_MINT,
    );
    theme::paint_text(
        ui,
        probe,
        pos2(track.right(), cy),
        Align2::RIGHT_CENTER,
        format!("{:.1}s / {:.1}s", s.battle_time, total),
        theme::font_regular(tokens::SEEK_FONT),
        tokens::BATTLE_SUB,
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
    let gap = tokens::HUD_GAP;
    let rect = if wide {
        let left =
            (right + gap * 2.).max(screen.right() - tokens::INSPECT_CARD_WIDTH_DESKTOP - gap);
        Rect::from_min_max(
            pos2(left, header + gap),
            pos2(screen.right() - gap, seek_top - gap),
        )
    } else {
        let half = gap * 0.5;
        Rect::from_min_max(
            pos2(half, strip_bottom + half),
            screen.max - Vec2::splat(half),
        )
    };
    if !wide {
        let backdrop = Rect::from_min_max(screen.min, pos2(screen.right(), rect.top()));
        ui.painter()
            .rect_filled(backdrop, 0., tokens::INSPECT_SCRIM);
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
            ("Caster", "shot"),
            ("Protector", "shield"),
            ("Bat", "feast"),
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
                } else {
                    "falls"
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
            for beat in 0..4 {
                s.battle_time = s.battle.beat_focus[beat];
                let m = s.battle.moment_at(s.battle_time);
                assert_eq!(m.hp, s.f.beats[beat].hp);
                assert!(m.statuses.iter().eq(s.f.beats[beat].statuses.iter()));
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
                        assert!(
                            probe
                                .graphs
                                .iter()
                                .all(|g| g.circle_d >= graph::MIN_CIRCLE_PX)
                        );
                    } else {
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
    fn compiled_battle_matches_fixture_outcomes_and_state_language() {
        let f = Fixture::load();
        let eng = BattleEngine::compile(&f);

        // Beat 0 (wound): Front ally HP 3->2, Ally Hurt fires.
        let m0 = eng.moment_at(eng.beat_focus[0]);
        assert_eq!(m0.beat_index, 0);
        assert_eq!(
            m0.hp,
            vec![(SourceId(1), 1), (SourceId(2), 2), (SourceId(3), 6)]
        );
        assert_eq!(m0.active, vec![NodeId(0)]);
        assert!(m0.statuses.is_empty());

        // Mid-Grant (Shield 2 in flight): Thorns 1 has NOT landed yet, Attacker dims.
        let mg = eng.moment_at(eng.mid_grant_time());
        assert_eq!(mg.beat_index, 1);
        assert_eq!(mg.wave_index, 0);
        assert_eq!(mg.active, vec![NodeId(1)]);
        assert_eq!(mg.unit_dim_alpha(SourceId(3)), tokens::INACTIVE_UNIT_ALPHA);
        assert_eq!(mg.unit_dim_alpha(SourceId(1)), 1.0);
        assert_eq!(mg.unit_dim_alpha(SourceId(2)), 1.0);

        // Beat 1 (grant settled): Shield 2 armed + Thorns 1 firing, HP [1, 2, 6].
        let m1 = eng.moment_at(eng.beat_focus[1]);
        assert_eq!(m1.beat_index, 1);
        assert_eq!(
            m1.hp,
            vec![(SourceId(1), 1), (SourceId(2), 2), (SourceId(3), 6)]
        );
        assert_eq!(m1.statuses.len(), 2);
        assert_eq!(m1.active, vec![NodeId(2)]);
        assert!(m1.armed.contains(&NodeId(1)));

        // Round 1 strike windup: center strip clears when next strike starts!
        let windup = eng.moment_at(eng.r1_start_t + 0.02);
        assert!(
            windup.active.is_empty() && windup.fired.is_empty(),
            "strip must clear when next strike starts"
        );

        // Contact: Shield blocks by itself. Its Ally Hurt arrow did not fire.
        let contact = eng.moment_at(eng.r1_contact_t + 0.02);
        assert_eq!(contact.active, vec![NodeId(1)]);
        assert_eq!(contact.blocking, vec![NodeId(1)]);
        assert!(mg.blocking.is_empty(), "a grant lights its trigger arrow");

        // Mid-Block (Heal +1 & Expose 1 in flight): Front ally HP is STILL 2, Shield is 1!
        let mb = eng.moment_at(eng.mid_block_time());
        assert_eq!(mb.beat_index, 2);
        assert_eq!(
            mb.hp,
            vec![(SourceId(1), 1), (SourceId(2), 2), (SourceId(3), 6)]
        );
        assert_eq!(mb.statuses.len(), 2);
        assert_eq!(mb.statuses[0].charges, 1);
        assert_eq!(mb.active, vec![NodeId(3), NodeId(4)]);

        // Beat 2 (block impact): Front ally HP 2->3, Expose 1 lands on Attacker, Heal & Expose firing.
        let m2 = eng.moment_at(eng.beat_focus[2]);
        assert_eq!(m2.beat_index, 2);
        assert_eq!(
            m2.hp,
            vec![(SourceId(1), 1), (SourceId(2), 3), (SourceId(3), 6)]
        );
        assert_eq!(m2.statuses.len(), 3);
        assert_eq!(m2.active, vec![NodeId(3), NodeId(4)]);
        assert_eq!(m2.fired, vec![NodeId(1)]);
        // Beat 3 (impact / Hit): Attacker HP 6->2, Expose spent, Missile 2 firing, Front ally dims!
        let m3 = eng.moment_at(eng.beat_focus[3]);
        assert_eq!(m3.beat_index, 3);
        assert_eq!(
            m3.hp,
            vec![(SourceId(1), 1), (SourceId(2), 3), (SourceId(3), 2)]
        );
        assert_eq!(m3.statuses.len(), 2);
        assert_eq!(m3.spent_statuses.len(), 1);
        assert_eq!(m3.spent, vec![NodeId(4)]);
        assert_eq!(m3.active, vec![NodeId(5)]);
        assert_eq!(m3.unit_dim_alpha(SourceId(2)), tokens::INACTIVE_UNIT_ALPHA);
        assert_eq!(m3.unit_dim_alpha(SourceId(1)), 1.0);
        assert_eq!(m3.unit_dim_alpha(SourceId(3)), 1.0);
        assert_eq!(m3.fired, vec![NodeId(1), NodeId(3), NodeId(4)]);
        // Post-battle settled rest: strip clears, all living units at full brightness.
        let end = eng.moment_at(eng.total_duration);
        assert!(end.fired.is_empty());
        assert!(end.active.is_empty());
        assert_eq!(end.unit_dim_alpha(SourceId(2)), 1.0);
    }

    #[test]
    fn pause_and_resume_never_jump_waves_or_rewind_hp() {
        let f = Fixture::load();
        let eng = BattleEngine::compile(&f);

        // Verify HP of Front ally during Block is monotonically 2 -> 3 across the entire round 1.
        let mut prev_ally_hp = 2u16;
        for step in 0..=200 {
            let t = eng.r1_start_t + (eng.r1_w1_end_t - eng.r1_start_t) * (step as f32 / 200.0);
            let m = eng.moment_at(t);
            let ally_hp = m.hp.iter().find(|(u, _)| *u == SourceId(2)).unwrap().1;
            assert!(
                ally_hp >= prev_ally_hp,
                "Front ally HP regressed from {prev_ally_hp} to {ally_hp} at t={t:.3}"
            );
            prev_ally_hp = ally_hp;
        }
        assert_eq!(prev_ally_hp, 3);

        // Verify pure determinism: querying mid-Block repeatedly produces identical state.
        let t_mid = eng.mid_block_time();
        let a = eng.moment_at(t_mid);
        let b = eng.moment_at(t_mid);
        assert_eq!(a.hp, b.hp);
        assert_eq!(a.active, b.active);
        assert_eq!(a.statuses.len(), b.statuses.len());
    }

    #[test]
    fn texts_keep_only_hp_numbers_matching_fixture() {
        let f = Fixture::load();
        let eng = BattleEngine::compile(&f);
        let mut saw_minus_1 = false;
        let mut saw_plus_1 = false;
        let mut saw_minus_4 = false;
        for txt in &eng.timeline.texts {
            match txt.kind {
                TextKind::Damage { amount: 1 } if txt.slot == Slot(0, 0) => saw_minus_1 = true,
                TextKind::Heal { amount: 1 } if txt.slot == Slot(0, 0) => saw_plus_1 = true,
                TextKind::Damage { amount: 4 } if txt.slot == Slot(1, 0) => saw_minus_4 = true,
                ref other => panic!("unexpected non-HP floating text: {other:?}"),
            }
        }
        assert!(saw_minus_1 && saw_plus_1 && saw_minus_4);
    }
}
