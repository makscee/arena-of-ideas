//! Constellation battle screen powered by the real Arena battle engine:
//! `BattleTimeline::compile`, `Field`, live GPU `Spirit` + `BattleCurveMaterial`,
//! `unit_visual::paint_stats`, and `battle_fx_draw::draw_columns`.
//!
//! Only status presentation, activation highlighting, center-screen live interaction
//! strip, and hover/tap inspection differ from today's battle, plus 0.35x base pace.
use super::Session;
use super::graph::{self, GraphSpec};
use super::model::Fixture;
use super::read;
use super::rules;
use super::theme::{self, Probe, hud_button, tokens};
use arena::{
    battle_fx_draw::{self, PlacedLine},
    field_layout::{Field, Lineup},
    hero_visual::{VISUALS, visual_index},
    unit_visual::{self, BADGE_OFFSET, BADGE_RADIUS, rarity_linear},
};
use arena_core::{
    constellation::{Graph, NodeId, SourceId, Status, StatusId},
    director::{BattleConfig, TextLook},
    duel::{self, Outcome, Teams},
    tier_one::{Board, Effect, Reaction, Round, Slot, State, Status as CoreStatus, Wave},
    timeline::{
        ActiveCurve, ActiveText, BattleTimeline, BeatKind, StrikeSpec, TextKind, UnitSample,
    },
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

pub const BATTLE_UNITS: [UnitSlotInfo; 3] = [
    UnitSlotInfo {
        source_id: SourceId(2),
        slot: Slot(0, 0),
        hero_name: "Apostate",
        label: "Front ally",
        power: 2,
        max_hp: 3,
    },
    UnitSlotInfo {
        source_id: SourceId(1),
        slot: Slot(0, 1),
        hero_name: "Caster",
        label: "Support",
        power: 4,
        max_hp: 1,
    },
    UnitSlotInfo {
        source_id: SourceId(3),
        slot: Slot(1, 0),
        hero_name: "Hypnotist",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripNodeState {
    Settled,
    Firing,
    Spent,
}

#[derive(Clone, Debug)]
pub struct StripNode {
    pub key: &'static str,
    pub label: &'static str,
    pub state: StripNodeState,
}

#[derive(Clone, Debug)]
pub enum StripLayout {
    /// Linear chain: `Ally Hurt`, `Ally Hurt -> Shield 2`, `Ally Hurt -> Shield 2 -> Thorns 1`, or `Block`.
    Linear(Vec<StripNode>),
    /// Branched chain: `Block -> [ Heal +1 / Expose 1 ]` or `Block -> [ Heal +1 / Expose 1 -> Missile 2 ]`.
    Branched {
        root: StripNode,
        top: StripNode,
        bottom: StripNode,
        after_bottom: Option<StripNode>,
    },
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
    pub armed: Vec<NodeId>,
    pub spent: Vec<NodeId>,
    /// Units involved in the currently firing wave. Empty at rest -> all units at full brightness.
    pub active_units: Vec<SourceId>,
    /// Center-screen live interaction strip (present ONLY while something fires).
    pub strip: Option<StripLayout>,
}

impl BattleMoment {
    pub fn unit_dim_alpha(&self, id: SourceId) -> f32 {
        if self.active_units.is_empty() || self.active_units.contains(&id) {
            1.0
        } else {
            tokens::INACTIVE_UNIT_ALPHA
        }
    }

    pub fn unit_is_firing(&self, id: SourceId) -> bool {
        !self.active.is_empty() && self.active_units.contains(&id)
    }
}

/// Compiled `BattleTimeline` + extracted keyframe timestamps for the guided shield-counter fight.
pub struct BattleEngine {
    pub timeline: BattleTimeline,
    pub spec: StrikeSpec,
    pub config: BattleConfig,
    pub total_duration: f32,
    pub beat_focus: [f32; 4],
    pub r0_contact_t: f32,
    pub r0_w0_flight_t: f32,
    pub r0_w0_impact_t: f32,
    pub r0_w1_flight_t: f32,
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

impl BattleEngine {
    pub fn compile(f: &Fixture) -> Self {
        let spec = StrikeSpec::default();
        let config = BattleConfig::default();
        let (teams, rounds, waves) = recorded_rounds(f);
        let mut timeline = BattleTimeline::compile(&teams, BATTLE_LINEUP, &rounds, spec, config);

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

        let find_beat = |round: usize, kind: BeatKind| {
            timeline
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
        let contacts: Vec<_> = timeline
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
        let total_duration = timeline.total + tokens::BATTLE_END_SETTLE_SECS;

        Self {
            timeline,
            spec,
            config,
            total_duration,
            beat_focus,
            r0_contact_t: r0_contact.start,
            r0_w0_flight_t: r0_w0_flight.start,
            r0_w0_impact_t: r0_w0_impact.start,
            r0_w1_flight_t: r0_w1_flight.start,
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
        let clamped = t.clamp(0.0, self.timeline.total);
        self.timeline.sample_unit(slot.0, slot.1, clamped)
    }

    pub fn active_curves(&self, t: f32) -> Vec<ActiveCurve> {
        let clamped = t.clamp(0.0, self.timeline.total);
        self.timeline.sample_curves(clamped)
    }

    pub fn active_texts(&self, t: f32) -> Vec<ActiveText> {
        let clamped = t.clamp(0.0, self.timeline.total);
        self.timeline.sample_texts(clamped)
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
        let clamped = t.clamp(0.0, self.timeline.total);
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

        // Firing nodes, involved units, and center-screen interaction strip.
        // Nodes light at the moment their trail launches or their number lands.
        // Strip clears when the next strike starts and at rest.
        let (active, active_units, strip) = if t < self.r0_contact_t || t >= self.r1_w1_end_t {
            // Initial rest / windup or post-battle settled rest: minimal view, all units full brightness.
            (Vec::new(), Vec::new(), None)
        } else if t < self.r0_w0_flight_t {
            // Strike 1 contact: Front ally loses 1 HP, Ally Hurt triggers!
            (
                vec![NodeId(0)],
                vec![SourceId(3), SourceId(2), SourceId(1)],
                Some(StripLayout::Linear(vec![StripNode {
                    key: "wound",
                    label: "Ally Hurt",
                    state: StripNodeState::Firing,
                }])),
            )
        } else if t < self.r0_w1_flight_t {
            // Grant wave 0: Support grants Shield 2 to Front ally (Attacker dims!).
            (
                vec![NodeId(1)],
                vec![SourceId(1), SourceId(2)],
                Some(StripLayout::Linear(vec![
                    StripNode {
                        key: "wound",
                        label: "Ally Hurt",
                        state: StripNodeState::Settled,
                    },
                    StripNode {
                        key: "shield",
                        label: "Shield 2",
                        state: StripNodeState::Firing,
                    },
                ])),
            )
        } else if t < self.r1_start_t {
            // Grant wave 1: Shield 2 grants Thorns 1 on Front ally (Attacker dims!).
            (
                vec![NodeId(2)],
                vec![SourceId(1), SourceId(2)],
                Some(StripLayout::Linear(vec![
                    StripNode {
                        key: "wound",
                        label: "Ally Hurt",
                        state: StripNodeState::Settled,
                    },
                    StripNode {
                        key: "shield",
                        label: "Shield 2",
                        state: StripNodeState::Settled,
                    },
                    StripNode {
                        key: "thorn",
                        label: "Thorns 1",
                        state: StripNodeState::Firing,
                    },
                ])),
            )
        } else if t < self.r1_contact_t {
            // Next strike starts: strip clears! Front ally & Attacker lunge, Support dims.
            (Vec::new(), vec![SourceId(3), SourceId(2)], None)
        } else if t < self.r1_w0_flight_t {
            // Block wave 0: Shield absorbs 1 from Attacker's strike (Support dims).
            (
                vec![NodeId(1)],
                vec![SourceId(3), SourceId(2)],
                Some(StripLayout::Linear(vec![StripNode {
                    key: "shield",
                    label: "Block",
                    state: StripNodeState::Firing,
                }])),
            )
        } else if t < self.r1_w1_flight_t {
            // Block wave 1: Front ally's Shield triggers Heal +1 (Front ally) & Expose 1 (Attacker); Support dims!
            (
                vec![NodeId(3), NodeId(4)],
                vec![SourceId(2), SourceId(3)],
                Some(StripLayout::Branched {
                    root: StripNode {
                        key: "shield",
                        label: "Block",
                        state: StripNodeState::Firing,
                    },
                    top: StripNode {
                        key: "heal",
                        label: "Heal +1",
                        state: StripNodeState::Firing,
                    },
                    bottom: StripNode {
                        key: "expose",
                        label: "Expose 1",
                        state: StripNodeState::Firing,
                    },
                    after_bottom: None,
                }),
            )
        } else {
            // Hit (impact): Missile 2 spends Expose 1 on Attacker (-4 HP). Front ally dims!
            let expose_state = if t >= self.r1_w1_impact_t {
                StripNodeState::Spent
            } else {
                StripNodeState::Settled
            };
            (
                vec![NodeId(5)],
                vec![SourceId(1), SourceId(3)],
                Some(StripLayout::Branched {
                    root: StripNode {
                        key: "shield",
                        label: "Block",
                        state: StripNodeState::Settled,
                    },
                    top: StripNode {
                        key: "heal",
                        label: "Heal +1",
                        state: StripNodeState::Settled,
                    },
                    bottom: StripNode {
                        key: "expose",
                        label: "Expose 1",
                        state: expose_state,
                    },
                    after_bottom: Some(StripNode {
                        key: "shot",
                        label: "Missile 2",
                        state: StripNodeState::Firing,
                    }),
                }),
            )
        };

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
            armed,
            spent,
            active_units,
            strip,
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

pub fn unit_visual_idx(slot: Slot) -> Option<usize> {
    let info = unit_info_for_slot(slot)?;
    visual_index(info.hero_name)
}

pub fn unit_visual_srgb(slot: Slot) -> [u8; 3] {
    unit_visual_idx(slot)
        .and_then(|i| VISUALS.get(i))
        .map(|v| v.srgb)
        .unwrap_or(tokens::FALLBACK_UNIT_TINT)
}

pub fn unit_ring_linear(_slot: Slot) -> [f32; 3] {
    rarity_linear(0)
}

pub fn battle_field(stage: BevyVec2) -> Field {
    Field::new(stage, &Lineup(BATTLE_LINEUP))
}

/// Build a status's remaining fragment graph (keeping exact node positions & directions).
fn status_fragment_graph(full_build: &Graph, st: &Status, include_fired_children: bool) -> Graph {
    let mut keep: Vec<NodeId> = vec![st.root];
    if include_fired_children {
        // For a spent status (e.g. Expose), include its direct descendant(s) in the full build.
        for n in &full_build.nodes {
            if n.parent.is_some_and(|(p, _)| p == st.root) && !keep.contains(&n.id) {
                keep.push(n.id);
            }
        }
    } else {
        for &nid in &st.remaining {
            if !keep.contains(&nid) {
                keep.push(nid);
            }
        }
    }
    let mut nodes: Vec<arena_core::constellation::Node> = full_build
        .nodes
        .iter()
        .filter(|n| keep.contains(&n.id))
        .cloned()
        .collect();
    if let Some(root) = nodes.iter_mut().find(|n| n.id == st.root) {
        root.parent = None;
        root.amount = st.charges.max(1);
    }
    Graph {
        owner: st.bearer,
        nodes,
    }
}

/// Serializable read-only snapshot exported in `window.arenaReview.battle_view`.
#[cfg(target_arch = "wasm32")]
pub fn probe_snapshot(s: &Session) -> serde_json::Value {
    let m = s.battle.moment_at(s.battle_time);
    let strip_nodes: Vec<serde_json::Value> = match &m.strip {
        None => Vec::new(),
        Some(StripLayout::Linear(nodes)) => nodes
            .iter()
            .map(|n| {
                serde_json::json!({
                    "key": n.key,
                    "label": n.label,
                    "firing": n.state == StripNodeState::Firing,
                    "spent": n.state == StripNodeState::Spent,
                })
            })
            .collect(),
        Some(StripLayout::Branched {
            root,
            top,
            bottom,
            after_bottom,
        }) => {
            let mut list = vec![root, top, bottom];
            if let Some(ab) = after_bottom {
                list.push(ab);
            }
            list.into_iter()
                .map(|n| {
                    serde_json::json!({
                        "key": n.key,
                        "label": n.label,
                        "firing": n.state == StripNodeState::Firing,
                        "spent": n.state == StripNodeState::Spent,
                    })
                })
                .collect()
        }
    };
    serde_json::json!({
        "time": (m.time * 1000.0).round() / 1000.0,
        "total": (s.battle.total_duration * 1000.0).round() / 1000.0,
        "speed": s.battle_speed,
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
    s.playing = false;
    s.battle_inspect = Some(target);
    if pinned {
        s.battle_inspect_pinned = true;
    }
}

/// Helper to close inspection cleanly (resuming ONLY if it was playing beforehand).
pub fn close_inspect(s: &mut Session) {
    if s.battle_inspect.is_some() {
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
    let mut status_occupied: Vec<Rect> = Vec::new();

    for info in BATTLE_UNITS {
        let sample = s
            .battle
            .pose_sample(info.slot, s.battle_time, s.reduced_motion);
        let Some(pose) = field.pose_for_sample(info.slot.0, &sample, s.battle.spec.weight) else {
            continue;
        };
        let dim = moment.unit_dim_alpha(info.source_id);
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
                spec.armed = &moment.armed;
                spec.spent = &moment.spent;
                spec.dim_inactive = !moment.active.is_empty();
                let lay = graph::paint_graph(ui, probe, &mut s.assets, area, &spec);
                status_occupied.push(lay.node_bounds);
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
                    theme::with_alpha(theme::key_color(key), alpha * fade_alpha),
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
                status_occupied.push(row_rect);
                cursor_y = row_rect.bottom() + tokens::RESTING_STATUS_ROW_GAP;
                if clicked {
                    clicked_target = Some(target);
                } else if wide && hovered {
                    hovered_any_target = Some(target);
                }
            }
        }
    }

    // 5. Real game floating HP numbers (`-1`, `+1`, `-4`) via shared `battle_fx_draw::draw_columns`.
    paint_battle_hp_numbers(ui, s, &field, header_bottom, stage, status_occupied);

    // 6. Center-screen live interaction strip above units (ONLY while something fires; no sentences).
    if let Some(ref strip) = moment.strip {
        paint_interaction_strip(
            ui,
            probe,
            &mut s.assets,
            strip,
            screen,
            header_bottom,
            field.center.y - field.radius * tokens::CHAIN_CLEARANCE,
        );
    }

    // 7. Hover (desktop) / click / tap inspection state machine.
    if let Some(target) = clicked_target {
        if s.battle_inspect == Some(target) && s.battle_inspect_pinned {
            close_inspect(s);
        } else {
            open_inspect(s, target, true);
        }
    } else if wide && !s.battle_inspect_pinned {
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

    // 8. Paint expanded inspect card (desktop beside unit) or bottom sheet (phone).
    s.battle_inspect_rect = None;
    if let Some(target) = s.battle_inspect {
        let anchor = anchor_for_target(target, &unit_hit_rects, &moment);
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
            anchor,
            wide,
        );
        if s.battle_inspect.is_some() {
            s.battle_inspect_rect = Some(card_rect);
            *probe = overlay;
        }
    }
}

fn anchor_for_target(
    target: InspectTarget,
    unit_hits: &[(SourceId, Pos2, f32)],
    moment: &BattleMoment,
) -> (Pos2, f32) {
    let sid = match target {
        InspectTarget::Unit(u) => u,
        InspectTarget::Status(id) => moment
            .statuses
            .iter()
            .find(|st| st.id == id)
            .map_or(SourceId(2), |st| st.bearer),
        InspectTarget::SpentStatus(id) => moment
            .spent_statuses
            .iter()
            .find(|st| st.id == id)
            .map_or(SourceId(3), |st| st.bearer),
    };
    unit_hits
        .iter()
        .find(|(u, _, _)| *u == sid)
        .map(|&(_, c, r)| (c, r))
        .expect("inspection target is on the field")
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
        let tp = pos2(gr.right() + gap, top_y + h * 0.5);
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
        let root_col = frag
            .nodes
            .first()
            .map_or(theme::GOLD, |n| theme::key_color(&n.key));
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

fn paint_battle_hp_numbers(
    ui: &Ui,
    s: &Session,
    field: &Field,
    header_bottom: f32,
    stage: BevyVec2,
    status_occupied: Vec<Rect>,
) {
    let active_texts = s.battle.active_texts(s.battle_time);
    if active_texts.is_empty() {
        return;
    }
    let look: TextLook = s.battle.config.text;
    let placed: Vec<PlacedLine> = active_texts
        .into_iter()
        .map(|item| {
            let sample = s.battle.sample_unit(item.slot, item.spawn_t);
            let anchor = field.rank_pos(item.slot.0, sample.rank);
            let cur_visible = s.battle.sample_unit(item.slot, s.battle_time).visible;
            PlacedLine {
                slot: item.slot,
                at: pos2(anchor.x, anchor.y),
                visible: cur_visible,
                item,
            }
        })
        .collect();
    battle_fx_draw::draw_columns(
        ui.painter(),
        placed,
        field,
        stage,
        header_bottom,
        &look,
        status_occupied,
    );
}

fn paint_interaction_strip(
    ui: &Ui,
    probe: &mut Probe,
    assets: &mut theme::AssetCache,
    strip: &StripLayout,
    screen: Rect,
    header_bottom: f32,
    units_top_y: f32,
) {
    use tokens as t;
    let wide = screen.width() >= t::WIDE_LAYOUT;
    let tiny = screen.width() < t::TINY_LAYOUT;
    let (radius, pitch, spread, font_size) = if wide {
        t::CHAIN_DESKTOP
    } else if tiny {
        t::CHAIN_TINY
    } else {
        t::CHAIN_PHONE
    };
    let root_radius = radius * t::CHAIN_ROOT_SCALE;
    let font = theme::font_bold(font_size);
    let mut node = |n: &StripNode, p: Pos2, r: f32, right: bool| {
        let firing = n.state == StripNodeState::Firing;
        let spent = n.state == StripNodeState::Spent;
        let color = theme::key_color(n.key);
        let style = graph::NodeStyle {
            compact: false,
            filled: firing,
            live: false,
            spent,
            use_colour: true,
            color: if spent {
                theme::desaturate(color, t::SPENT_DESATURATION)
            } else {
                color
            },
            alpha: if firing {
                1.0
            } else if spent {
                t::SPENT_NODE_ALPHA
            } else {
                t::CHAIN_SETTLED_ALPHA
            },
            global_alpha: 1.0,
        };
        graph::paint_node(ui, probe, assets, n.key, p, r, style);
        let (at, align) = if right {
            (p + vec2(r + t::CHAIN_LABEL_GAP, 0.0), Align2::LEFT_CENTER)
        } else {
            (
                p + vec2(0.0, r + t::CHAIN_LABEL_GAP + font_size * 0.5),
                Align2::CENTER_CENTER,
            )
        };
        theme::paint_text(
            ui,
            probe,
            at,
            align,
            n.label,
            font.clone(),
            if firing { color } else { t::BATTLE_SUB },
        );
    };
    let arrow = |a: Pos2, b: Pos2, r: f32| {
        let dir = (b - a).normalized();
        let normal = vec2(-dir.y, dir.x);
        let head = b - dir * (radius + t::CHAIN_EDGE_INSET);
        let back = head - dir * t::CHAIN_HEAD_LENGTH;
        let wing = normal * t::CHAIN_HEAD_WIDTH;
        ui.painter().line_segment(
            [a + dir * (r + t::CHAIN_EDGE_INSET), back],
            Stroke::new(t::CHAIN_STROKE, t::CHAIN_LINE),
        );
        ui.painter().add(Shape::convex_polygon(
            vec![head, back - wing, back + wing],
            t::CHAIN_LINE,
            Stroke::NONE,
        ));
    };
    // Centre the nodes above the field. Reserve the lower edge for HP numbers.
    let center = pos2(
        screen.center().x,
        header_bottom + (units_top_y - header_bottom) * t::CHAIN_BASELINE,
    );
    match strip {
        StripLayout::Linear(nodes) => {
            let mut p = center - vec2(pitch * (nodes.len() - 1) as f32 * 0.5, 0.0);
            for (i, n) in nodes.iter().enumerate() {
                if i > 0 {
                    arrow(p - vec2(pitch, 0.0), p, radius);
                }
                node(n, p, radius, false);
                p.x += pitch;
            }
        }
        StripLayout::Branched {
            root,
            top,
            bottom,
            after_bottom,
        } => {
            let hit = after_bottom.is_some();
            let step = if hit {
                pitch * t::CHAIN_HIT_PITCH_SCALE
            } else {
                pitch
            };
            let mut origin = center
                - vec2(
                    if hit {
                        step + t::CHAIN_HIT_OFFSET
                    } else {
                        step * 0.5
                    },
                    0.0,
                );
            let half = if hit {
                spread * t::CHAIN_HIT_HEIGHT_SCALE
            } else {
                spread
            };
            if hit {
                origin.y -= t::CHAIN_HIT_LIFT;
            }
            let up = origin + vec2(step, -half);
            let down = origin + vec2(step, half);
            arrow(origin, up, root_radius);
            arrow(origin, down, root_radius);
            node(root, origin, root_radius, false);
            node(top, up, radius, true);
            node(bottom, down, radius, !hit);
            if let Some(last) = after_bottom {
                let end = down + vec2(step, 0.0);
                arrow(down, end, radius);
                node(last, end, radius, true);
            }
        }
    }
}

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
    let replay = place(tokens::PLAYBACK_WIDTH);
    let pause = place(tokens::PLAYBACK_WIDTH);
    let speed = place(tokens::SPEED_WIDTH);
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
        &s.battle.timeline.beats,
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
        format!(
            "{:.1}s / {:.1}s",
            s.battle_time / tokens::BATTLE_BASE_PACE,
            total / tokens::BATTLE_BASE_PACE
        ),
        theme::font_regular(tokens::SEEK_FONT),
        tokens::BATTLE_SUB,
    );
    probe.pop_panel();
    bar.top()
}

/// Expanded inspect card beside the unit (desktop) or bottom sheet (phone).
/// Always paints its graph with `allow_tiny = false` (`>= 15px` circles!) and our shared vocabulary rules.
#[allow(clippy::too_many_arguments)]
fn paint_inspect_overlay(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    target: InspectTarget,
    moment: &BattleMoment,
    full_build: &Graph,
    screen: Rect,
    header_bottom: f32,
    seek_top: f32,
    (anchor_center, anchor_r): (Pos2, f32),
    wide: bool,
) -> Rect {
    let (title, graph_opt, status_key, spent, lines) = match target {
        InspectTarget::Unit(sid) => {
            let info = unit_info_for_source(sid);
            let name = info.map_or("Unit", |u| u.label);
            let hp = moment
                .hp
                .iter()
                .find(|(u, _)| *u == sid)
                .map_or(0, |(_, h)| *h);
            let pwr = info.map_or(0, |u| u.power);
            let title = format!("{name} · Pwr {pwr} · HP {hp}");
            if full_build.owner == sid {
                let owned = full_build.clone();
                let lines = read::inspect_lines(&owned, None, None, false, true);
                (title, Some(owned), None, false, lines)
            } else if let Some(st) = moment.statuses.iter().find(|st| st.bearer == sid) {
                let frag = status_fragment_graph(full_build, st, false);
                let key = s.f.node(st.root).key.as_str();
                let is_firing = frag.nodes.iter().any(|n| moment.active.contains(&n.id));
                let tag = if is_firing { "firing" } else { "live" };
                let lines = read::inspect_lines(&frag, Some(key), Some(tag), false, false);
                (title, Some(frag), Some(key), false, lines)
            } else if let Some(st) = moment.spent_statuses.iter().find(|st| st.bearer == sid) {
                let frag = status_fragment_graph(full_build, st, true);
                let key = s.f.node(st.root).key.as_str();
                let lines = read::inspect_lines(&frag, Some(key), Some("spent"), true, false);
                (title, Some(frag), Some(key), true, lines)
            } else {
                let lines = vec![read::ReadLine {
                    depth: 0,
                    text: "No active ability or status.".into(),
                }];
                (title, None, None, false, lines)
            }
        }
        InspectTarget::Status(id) => {
            if let Some(st) = moment.statuses.iter().find(|st| st.id == id) {
                let frag = status_fragment_graph(full_build, st, false);
                let key = s.f.node(st.root).key.as_str();

                let is_firing = frag.nodes.iter().any(|n| moment.active.contains(&n.id));
                let tag = if is_firing { "firing" } else { "live" };
                let title = format!("{} {} · {tag}", rules::display_name(key), st.charges);
                let lines = read::inspect_lines(&frag, Some(key), Some(tag), false, false);
                (title, Some(frag), Some(key), false, lines)
            } else {
                close_inspect(s);
                return Rect::NOTHING;
            }
        }
        InspectTarget::SpentStatus(id) => {
            if let Some(st) = moment.spent_statuses.iter().find(|st| st.id == id) {
                let frag = status_fragment_graph(full_build, st, true);
                let key = s.f.node(st.root).key.as_str();

                let title = format!("{} · spent", rules::display_name(key));
                let lines = read::inspect_lines(&frag, Some(key), Some("spent"), true, false);
                (title, Some(frag), Some(key), true, lines)
            } else {
                close_inspect(s);
                return Rect::NOTHING;
            }
        }
    };

    let fired_muted: Vec<_> = graph_opt
        .iter()
        .filter(|_| spent)
        .flat_map(|g| g.nodes.iter().skip(1).map(|n| n.id))
        .collect();
    let graph = graph_opt.as_ref().map(|g| {
        let mut spec = GraphSpec::full(g);
        spec.status_root = status_key.is_some() && !spent;
        spec.active = if spent { &[] } else { &moment.active };
        spec.armed = if spent { &[] } else { &moment.armed };
        spec.spent = &moment.spent;
        spec.fired_muted = &fired_muted;
        spec.dim_inactive = !moment.active.is_empty();
        spec.edge_captions = false;
        spec
    });
    let card = super::card::Card {
        title: &title,
        ink: status_key.map_or(tokens::BATTLE_GOLD, theme::key_color),
        graph,
        lines: &lines,
    };
    let inset = tokens::HUD_GAP;
    let width = if wide {
        tokens::INSPECT_CARD_WIDTH_DESKTOP
    } else {
        screen.width() - inset * 2.0
    };
    let height = card.height(ui, width, wide);
    let pos = if wide {
        let right = anchor_center.x + anchor_r + tokens::INSPECT_ANCHOR_GAP;
        let left = anchor_center.x - anchor_r - tokens::INSPECT_ANCHOR_GAP - width;
        let x = if right + width <= screen.right() - inset {
            right
        } else {
            left.max(screen.left() + inset)
        };
        let top = header_bottom + inset;
        let y = (anchor_center.y - height * 0.5).clamp(top, (seek_top - height - inset).max(top));
        pos2(x, y)
    } else {
        pos2(screen.left() + inset, screen.bottom() - height - inset)
    };
    let rect = Rect::from_min_size(pos, vec2(width, height));
    // The topmost card owns its interactions. The covered field has already
    // been painted and checked separately, and must not receive taps through it.
    if !wide {
        ui.painter().rect_filled(screen, 0.0, tokens::INSPECT_SCRIM);
        let backdrop = Rect::from_min_max(screen.min, pos2(screen.right(), rect.top()));
        if theme::hit(ui, probe, "inspect-backdrop", backdrop, Sense::click()).clicked() {
            close_inspect(s);
            return rect;
        }
    }
    ui.interact(rect, ui.id().with("inspect-body"), Sense::click());
    if card.paint(ui, probe, &mut s.assets, rect, wide) {
        close_inspect(s);
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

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
                        assert!(
                            panel.expand(1.5).contains_rect(bounds) && screen.contains_rect(bounds),
                            "{w} {beat} {case:?} {label}: {bounds:?} in {panel:?}"
                        );
                        for (key, cx, cy, radius) in &probe.node_circles {
                            let center = pos2(*cx, *cy);
                            assert!(
                                (center - bounds.clamp(center)).length() >= radius - 1.0,
                                "{w} {beat} {case:?} {label} overlaps {key}"
                            );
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
            windup.strip.is_none(),
            "strip must clear when next strike starts"
        );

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
        assert!(matches!(
            m2.strip,
            Some(StripLayout::Branched {
                after_bottom: None,
                ..
            })
        ));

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
        assert!(matches!(
            m3.strip,
            Some(StripLayout::Branched {
                after_bottom: Some(_),
                ..
            })
        ));

        // Post-battle settled rest: strip clears, all living units at full brightness.
        let end = eng.moment_at(eng.total_duration);
        assert!(end.strip.is_none());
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
