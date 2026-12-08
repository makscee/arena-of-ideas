//! Live animated beat-by-beat Battle Playback for Outworld Extraction.
//!
//! Plays back `FightReport.battle` using `crate::replay` (`Table`, `beats`, `describe`) right on
//! the 5-lane walnut tabletop with 60 FPS attacker lunges, edge-to-edge strike lances, shield
//! deflection rings, hit flashes, recoil shakes, floating damage/buff chips, live summons +
//! upward-peeking stacks, live Enemy & Expedition HP bars, live Lane/Team Aura updates, a
//! right-gutter Battle Beat Log, Pause / Step / 1×–2×–4× Speed / Skip controls, and an opaque
//! Post-Battle Summary modal with actual rendered Loot cards.
//!
//! Zero full-screen jank: Top HUD, Bottom Tray, and Playback Dock stay mounted across all beats
//! (HP/Round/Pause/Speed update in place); only the inner `PlaybackStageRoot` syncs on landed beats.

use std::collections::{HashMap, HashSet};

use bevy::{prelude::*, text::LineBreak};

use crate::{
    battle::{AuraScope, BattleEvent, Cause, Outcome, Side, UnitId},
    card_ui::{CardArtEngine, CardFonts, CardPrintStyle, CopiedIdea, plain_card_rule_for},
    cards::{CardDef, TOKENS, aura, token_card},
    layout::{DESIGN_H, DESIGN_W, GUTTER, LANES},
    outworld::{
        CardInstance, ConsumableAura, EncounterBoard, FightReport, MAX_EXPEDITION_HP,
        MAX_HAND_SLOTS, TRUE_FIGHTS_REQUIRED,
    },
    outworld_ui::{
        BRASS, BRASS_DIM, CARD_BOARD_H, CARD_BOARD_W, COBALT_ACCENT, CRIMSON_ACCENT, DARK_INK,
        EMERALD_ACCENT, LEGENDARY_ORANGE, MUTED_TEXT, OBSIDIAN, OutworldAction,
        OutworldCardTextureCache, OutworldScreen, OutworldSession, OutworldUiButton, PANEL_BG,
        PARCHMENT_TEXT, SLOT_BG, VIOLET_ACCENT,
        inspect::{CardInspectSubject, ClickToZoomCard, ClickToZoomStack, ModalZoomCard},
        rarity_color, spawn_rich_text, text_node,
    },
    replay::{self, Beat, BeatKind, BeatText, Table},
};

const STACK_PEEK: f32 = 32.0;
const ENEMY_CARD_TOP: f32 = 38.0;
const MIDLINE_TOP: f32 = 338.0;
const YOU_CARD_TOP: f32 = 412.0;
const LANCE_DUR: f32 = 0.44;
const CHIP_DUR: f32 = 0.88;

fn lane_left_x(lane: usize) -> f32 {
    336.0 + lane as f32 * 265.0
}

fn lane_center(side: Side, lane: usize) -> Vec2 {
    let top = match side {
        Side::Enemy => ENEMY_CARD_TOP,
        Side::You => YOU_CARD_TOP,
    };
    Vec2::new(
        lane_left_x(lane) + CARD_BOARD_W * 0.5,
        top + CARD_BOARD_H * 0.5,
    )
}

/// Facing edge anchor so strike lances launch from the card's front edge instead of cutting across its portrait.
fn lane_facing_edge(side: Side, lane: usize) -> Vec2 {
    let y = match side {
        Side::Enemy => ENEMY_CARD_TOP + CARD_BOARD_H - 4.0,
        Side::You => YOU_CARD_TOP + 4.0,
    };
    Vec2::new(lane_left_x(lane) + CARD_BOARD_W * 0.5, y)
}

/// Leading edge of an attacking card at peak lunge so strike lances never draw across its portrait.
fn lane_attacker_tip(side: Side, lane: usize) -> Vec2 {
    let y = match side {
        Side::Enemy => ENEMY_CARD_TOP + CARD_BOARD_H + 38.0,
        Side::You => YOU_CARD_TOP - 38.0,
    };
    Vec2::new(lane_left_x(lane) + CARD_BOARD_W * 0.5, y)
}

/// Impact anchor well inside the defending card's leading border so rings never obscure lane aura pills.
fn lane_defender_hit(side: Side, lane: usize) -> Vec2 {
    let y = match side {
        Side::Enemy => ENEMY_CARD_TOP + CARD_BOARD_H - 36.0,
        Side::You => YOU_CARD_TOP + 36.0,
    };
    Vec2::new(lane_left_x(lane) + CARD_BOARD_W * 0.5, y)
}

/// Unclipped target anchor inside an open opposite lane for direct face strikes.
fn face_anchor(side: Side, lane: usize) -> Vec2 {
    let y = match side {
        Side::Enemy => ENEMY_CARD_TOP + 76.0,
        Side::You => YOU_CARD_TOP + CARD_BOARD_H - 76.0,
    };
    Vec2::new(lane_left_x(lane) + CARD_BOARD_W * 0.5, y)
}

#[derive(Debug, Clone, Copy)]
pub struct BeatFlight {
    pub beat: usize,
    pub elapsed: f32,
    pub dur: f32,
    pub land_at: f32,
    pub landed: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct LungeFx {
    pub delta: Vec2,
    pub t: f32,
    pub dur: f32,
}

#[derive(Debug, Clone, Default)]
pub struct UnitAnimFx {
    pub lunge: Option<LungeFx>,
    pub flash: f32,
    pub shake: f32,
    pub pulse: f32,
    pub spawn_pop: f32,
}

#[derive(Debug, Clone)]
pub struct PlaybackLance {
    pub attacker_id: Option<UnitId>,
    pub attacker_side: Side,
    pub target_id: Option<UnitId>,
    pub from: Vec2,
    pub to: Vec2,
    pub blocked: bool,
    pub face: bool,
    pub face_lane: Option<(Side, usize)>,
    pub t: f32,
    pub dur: f32,
}

#[derive(Debug, Clone)]
pub struct FloatingChip {
    pub pos: Vec2,
    pub text: String,
    pub color: Color,
    pub t: f32,
    pub dur: f32,
}

#[derive(Debug, Clone)]
pub struct DyingGhost {
    pub name: String,
    pub pwr: i32,
    pub style: CardPrintStyle,
    pub left: f32,
    pub top: f32,
    pub alpha: f32,
}

/// Complete live combat replay state for the current Outworld encounter.
#[derive(Debug, Clone)]
pub struct BattlePlayback {
    pub report: FightReport,
    pub enemy_max_hp: i32,
    pub is_shadow: bool,
    pub pre_you_board: [Vec<CardInstance>; LANES],
    /// Snapshotted pre-fight Hand, Belt, and Ink so loot/wipes/extractions NEVER spoil the tray mid-fight!
    pub pre_hand: [Option<CardInstance>; MAX_HAND_SLOTS],
    pub pre_belt: Vec<ConsumableAura>,
    pub pre_ink: u32,
    pub enemy_encounter: Option<EncounterBoard>,
    pub table: Table,
    pub beats: Vec<Beat>,
    pub next_beat: usize,
    pub in_flight: Option<BeatFlight>,
    pub playing: bool,
    /// Single-beat stepping mode: runs exactly one beat through its animation, then freezes cleanly.
    pub step_mode: bool,
    pub speed: f32,
    pub finished: bool,
    pub finish_delay: f32,
    pub unit_styles: HashMap<UnitId, CardPrintStyle>,
    /// Exact source `UnitId` for every copied/inherited idea so duplicate names with different
    /// rarities (`Epic ★ Knight` vs `Legendary ★ Knight`) always resolve to the true source print.
    pub copied_source_units: HashMap<UnitId, UnitId>,
    last_died: [Option<(UnitId, String)>; 2],
    pub unit_fx: HashMap<UnitId, UnitAnimFx>,
    pub dying_ghosts: Vec<DyingGhost>,
    pub lances: Vec<PlaybackLance>,
    pub chips: Vec<FloatingChip>,
    pub beat_current: Option<(u32, BeatText)>,
    pub beat_history: Vec<(u32, String)>,
    pub hp_flash: [f32; 2],
    /// Shared animation clock advancing ONLY when `playing || step_mode` so Pause freezes recoil in place!
    pub anim_time: f32,
    /// Rebuilds ONLY `PlaybackStageRoot` (keeping Top HUD, Bottom Tray, and Dock mounted!).
    pub stage_dirty: bool,
    /// Tracks whether `PlaybackFxRoot` needs to be redrawn (zero per-frame despawn/respawn while paused/idle!).
    pub fx_dirty: bool,
    /// Signals transition into/out of `finished` so Bottom Tray reveals post-fight loot & summary.
    pub finish_transition: bool,
}

impl BattlePlayback {
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        report: FightReport,
        enemy_max_hp: i32,
        is_shadow: bool,
        pre_you_board: [Vec<CardInstance>; LANES],
        pre_hand: [Option<CardInstance>; MAX_HAND_SLOTS],
        pre_belt: Vec<ConsumableAura>,
        pre_ink: u32,
        enemy_encounter: Option<EncounterBoard>,
    ) -> Self {
        let mut pb = Self {
            report,
            enemy_max_hp,
            is_shadow,
            pre_you_board,
            pre_hand,
            pre_belt,
            pre_ink,
            enemy_encounter,
            table: Table::default(),
            beats: Vec::new(),
            next_beat: 0,
            in_flight: None,
            playing: true,
            step_mode: false,
            speed: 1.0,
            finished: false,
            finish_delay: 0.0,
            unit_styles: HashMap::new(),
            copied_source_units: HashMap::new(),
            last_died: [None, None],
            unit_fx: HashMap::new(),
            dying_ghosts: Vec::new(),
            lances: Vec::new(),
            chips: Vec::new(),
            beat_current: None,
            beat_history: Vec::new(),
            hp_flash: [0.0, 0.0],
            anim_time: 0.0,
            stage_dirty: true,
            fx_dirty: true,
            finish_transition: false,
        };
        pb.reset_to_start();
        pb
    }

    pub fn reset_to_start(&mut self) {
        let was_finished = self.finished;
        self.table = Table::new(&self.report.battle.events);
        self.table.battle_hp = [self.report.hp_before, self.enemy_max_hp];
        self.beats = replay::beats(&self.report.battle.events);
        self.next_beat = 0;
        self.in_flight = None;
        self.playing = true;
        self.step_mode = false;
        self.finished = false;
        self.finish_delay = 0.0;
        self.unit_styles.clear();
        self.copied_source_units.clear();
        self.last_died = [None, None];
        self.unit_fx.clear();
        self.dying_ghosts.clear();
        self.lances.clear();
        self.chips.clear();
        self.beat_current = None;
        self.beat_history.clear();
        self.hp_flash = [0.0, 0.0];
        self.anim_time = 0.0;
        self.fx_dirty = true;

        // Map placed units 1-to-1 to their pre-battle Rarity / True / Print Mark / print_seed.
        let mut you_cursor = [0usize; LANES];
        let mut enemy_cursor = [0usize; LANES];
        for ev in &self.report.battle.events[..replay::setup_len(&self.report.battle.events)] {
            if let BattleEvent::Placed { unit, .. } = ev {
                let style = match unit.side {
                    Side::You => {
                        let idx = you_cursor[unit.lane];
                        you_cursor[unit.lane] += 1;
                        self.pre_you_board[unit.lane]
                            .get(idx)
                            .map(CardPrintStyle::from_instance)
                            .unwrap_or_default()
                    }
                    Side::Enemy => {
                        let idx = enemy_cursor[unit.lane];
                        enemy_cursor[unit.lane] += 1;
                        self.enemy_encounter
                            .as_ref()
                            .and_then(|e| e.lanes[unit.lane].get(idx))
                            .map(|u| CardPrintStyle {
                                rarity: u.rarity,
                                is_true: u.is_true,
                                mark: u.mark,
                                print_seed: 0,
                            })
                            .unwrap_or_default()
                    }
                };
                self.unit_styles.insert(unit.id, style);
            }
        }
        self.stage_dirty = true;
        if was_finished {
            self.finish_transition = true;
        }
    }

    /// Resolves the source unit's True/Rarity style for a copied or inherited idea name so
    /// copied rules faithfully reflect `AwokenSpec` and `Legendary` adjustments, preferring
    /// the exact tracked source `UnitId` when duplicate card names exist on the board.
    pub fn copied_source_style(
        &self,
        uid: UnitId,
        view: &replay::UnitView,
        from: &str,
    ) -> CardPrintStyle {
        if let Some(&src_id) = self.copied_source_units.get(&uid)
            && let Some(&style) = self.unit_styles.get(&src_id)
        {
            return style;
        }
        let base = view.name.trim_start_matches("★ ").trim();
        let is_token = TOKENS.iter().any(|&t| token_card(t).name == base);
        let preferred_side = if is_token || base == "Mimic" {
            match view.side {
                Side::You => Side::Enemy,
                Side::Enemy => Side::You,
            }
        } else {
            view.side
        };
        let mut fallback: Option<CardPrintStyle> = None;
        for ev in &self.report.battle.events[..replay::setup_len(&self.report.battle.events)] {
            if let BattleEvent::Placed { unit, .. } = ev
                && unit.name == from
                && let Some(&style) = self.unit_styles.get(&unit.id)
            {
                if unit.side == preferred_side {
                    return style;
                }
                fallback.get_or_insert(style);
            }
        }
        fallback.unwrap_or(CardPrintStyle {
            is_true: from.trim_start().starts_with("★ "),
            ..Default::default()
        })
    }

    pub fn skip_to_end(&mut self) {
        while let Some(flight) = self.in_flight.take() {
            if !flight.landed {
                self.land_beat(flight.beat);
            }
        }
        while self.next_beat < self.beats.len() {
            let b = self.next_beat;
            self.next_beat += 1;
            self.land_beat(b);
        }
        self.lances.clear();
        self.chips.clear();
        self.dying_ghosts.clear();
        self.unit_fx.clear();
        self.table.battle_hp = [self.report.hp_after, self.report.enemy_hp_after];
        if !self.finished {
            self.finished = true;
            self.finish_transition = true;
        }
        self.playing = false;
        self.step_mode = false;
        self.stage_dirty = true;
        self.fx_dirty = true;
    }

    pub fn step_once(&mut self) {
        if self.finished {
            return;
        }
        self.playing = false;
        // Clear stale lances & chips from earlier beats so stepped frames stay crisp and uncluttered.
        self.lances.clear();
        self.chips.clear();
        self.fx_dirty = true;

        // If a beat is currently mid-flight and hasn't landed yet, Step finishes ONLY that single beat!
        if let Some(mut flight) = self.in_flight {
            if !flight.landed {
                flight.landed = true;
                flight.elapsed = flight.land_at;
                self.in_flight = Some(flight);
                self.land_beat(flight.beat);
                self.step_mode = true;
                return;
            }
            // Already landed beat: finish clearing it cleanly before launching the next one.
            self.in_flight = None;
        }

        if self.next_beat < self.beats.len() {
            self.step_mode = true;
            self.launch_next_beat();
        } else {
            self.finished = true;
            self.step_mode = false;
            self.finish_transition = true;
            self.stage_dirty = true;
        }
    }

    pub fn cycle_speed(&mut self) {
        self.speed = if self.speed < 1.5 {
            2.0
        } else if self.speed < 3.0 {
            4.0
        } else {
            1.0
        };
    }

    fn launch_next_beat(&mut self) {
        if self.next_beat >= self.beats.len() {
            return;
        }
        let idx = self.next_beat;
        let beat = self.beats[idx].clone();
        self.next_beat += 1;

        let (dur, land_at) = match beat.kind {
            BeatKind::Round => (0.34, 0.12),
            BeatKind::Strike => (0.60, 0.24),
            BeatKind::Idea => (0.52, 0.18),
            BeatKind::Fatigue => (0.52, 0.20),
            BeatKind::End => (0.32, 0.12),
        };

        let ev0 = &self.report.battle.events[beat.range.start];
        match ev0 {
            BattleEvent::Strike {
                attacker, target, ..
            } => {
                let from = lane_center(attacker.side, attacker.lane);
                let to = lane_center(target.side, target.lane);
                let delta = (to - from) * 0.14;
                let fx = self.unit_fx.entry(attacker.id).or_default();
                fx.lunge = Some(LungeFx {
                    delta,
                    t: 0.0,
                    dur: 0.44,
                });
                fx.pulse = fx.pulse.max(0.75);
            }
            BattleEvent::FaceStrike {
                attacker, defender, ..
            } => {
                let from = lane_center(attacker.side, attacker.lane);
                let to = face_anchor(*defender, attacker.lane);
                let delta = (to - from) * 0.14;
                let fx = self.unit_fx.entry(attacker.id).or_default();
                fx.lunge = Some(LungeFx {
                    delta,
                    t: 0.0,
                    dur: 0.44,
                });
                fx.pulse = fx.pulse.max(0.85);
            }
            BattleEvent::Triggered { unit, .. } => {
                let fx = self.unit_fx.entry(unit.id).or_default();
                fx.pulse = 1.0;
            }
            _ => {}
        }

        self.in_flight = Some(BeatFlight {
            beat: idx,
            elapsed: 0.0,
            dur,
            land_at,
            landed: false,
        });
    }

    fn land_beat(&mut self, beat_idx: usize) {
        let beat = self.beats[beat_idx].clone();
        let events: Vec<BattleEvent> = self.report.battle.events[beat.range.clone()].to_vec();
        self.table.purge_spent();
        let mut armored_targets: HashSet<UnitId> = HashSet::new();

        for (ev_idx, ev) in events.iter().enumerate() {
            if let BattleEvent::Died { unit, .. } = ev
                && let Some(view) = self.table.units.get(&unit.id)
                && let Some((side, lane, depth)) = self.table.place_of(unit.id)
            {
                let base_top = match side {
                    Side::Enemy => ENEMY_CARD_TOP,
                    Side::You => YOU_CARD_TOP,
                };
                let style = self
                    .unit_styles
                    .get(&unit.id)
                    .copied()
                    .unwrap_or_default();
                self.dying_ghosts.push(DyingGhost {
                    name: view.name.clone(),
                    pwr: view.pwr,
                    style,
                    left: lane_left_x(lane) + 1.5,
                    top: base_top - STACK_PEEK * depth.min(2) as f32 + 1.5,
                    alpha: 1.0,
                });
            }
            if let BattleEvent::Died { unit, .. } = ev {
                self.last_died[replay::side_idx(unit.side)] = Some((unit.id, unit.name.clone()));
            }

            self.table.apply(ev);

            match ev {
                BattleEvent::Strike {
                    attacker,
                    target,
                    damage,
                } => {
                    // Match Shield/Armor `Prevented` events strictly PER STRIKE (only following events
                    // up to the next Strike/FaceStrike whose scope covers this target's side/lane!).
                    let (mut shield_blocked, mut armor_reduced) = (0i32, 0i32);
                    for follow in &events[ev_idx + 1..] {
                        match follow {
                            BattleEvent::Strike { .. } | BattleEvent::FaceStrike { .. } => break,
                            BattleEvent::Prevented {
                                scope,
                                aura,
                                prevented,
                            } => {
                                let covers_target = match *scope {
                                    AuraScope::Lane { side, lane } => {
                                        side == target.side && lane == target.lane
                                    }
                                    AuraScope::Team { side } => side == target.side,
                                };
                                if covers_target {
                                    if aura.eq_ignore_ascii_case("Shield") {
                                        shield_blocked += *prevented;
                                    } else if aura.eq_ignore_ascii_case("Armor") {
                                        armor_reduced += *prevented;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    let total_prevented = shield_blocked + armor_reduced;
                    let from = lane_attacker_tip(attacker.side, attacker.lane);
                    let to = lane_defender_hit(target.side, target.lane);
                    let net = (damage - total_prevented).max(0);
                    self.lances.push(PlaybackLance {
                        attacker_id: Some(attacker.id),
                        attacker_side: attacker.side,
                        target_id: Some(target.id),
                        from,
                        to,
                        blocked: shield_blocked > 0,
                        face: false,
                        face_lane: None,
                        t: 0.0,
                        dur: LANCE_DUR,
                    });
                    if shield_blocked > 0 {
                        self.chips.push(FloatingChip {
                            pos: lane_center(target.side, target.lane) + Vec2::new(0.0, -34.0),
                            text: if net == 0 {
                                "BLOCKED".to_string()
                            } else {
                                format!("−{net} (SHIELD)")
                            },
                            color: BRASS,
                            t: 0.0,
                            dur: CHIP_DUR,
                        });
                    } else if armor_reduced > 0 {
                        armored_targets.insert(target.id);
                        self.chips.push(FloatingChip {
                            pos: lane_center(target.side, target.lane) + Vec2::new(0.0, -24.0),
                            text: format!("−{net} (ARMOR −{armor_reduced})"),
                            color: COBALT_ACCENT,
                            t: 0.0,
                            dur: CHIP_DUR,
                        });
                    }
                }
                BattleEvent::FaceStrike {
                    attacker,
                    defender,
                    damage,
                    ..
                } => {
                    let from = lane_attacker_tip(attacker.side, attacker.lane);
                    let to = face_anchor(*defender, attacker.lane);
                    self.lances.push(PlaybackLance {
                        attacker_id: Some(attacker.id),
                        attacker_side: attacker.side,
                        target_id: None,
                        from,
                        to,
                        blocked: false,
                        face: true,
                        face_lane: Some((*defender, attacker.lane)),
                        t: 0.0,
                        dur: LANCE_DUR,
                    });
                    self.hp_flash[replay::side_idx(*defender)] = 1.0;
                    let side_word = match defender {
                        Side::Enemy => "ENEMY HP",
                        Side::You => "YOUR HP",
                    };
                    self.chips.push(FloatingChip {
                        pos: to + Vec2::new(0.0, 4.0),
                        text: format!("−{damage} {side_word}"),
                        color: CRIMSON_ACCENT,
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::Damaged {
                    unit,
                    amount,
                    cause,
                    ..
                } => {
                    if *amount <= 0 {
                        // Fully absorbed by Shield: keep the golden BLOCKED feedback clean without a red flash or `-0` chip!
                        let fx = self.unit_fx.entry(unit.id).or_default();
                        fx.pulse = fx.pulse.max(0.85);
                        continue;
                    }
                    let fx = self.unit_fx.entry(unit.id).or_default();
                    fx.flash = 1.0;
                    fx.shake = 1.0;
                    // Combine Armor reduction + net damage into ONE chip (skip redundant second `-N` chip!).
                    if matches!(cause, Cause::Strike) && armored_targets.remove(&unit.id) {
                        continue;
                    }
                    let pos = lane_center(unit.side, unit.lane);
                    let label = match cause {
                        Cause::Thorns => format!("THORNS −{amount}"),
                        Cause::Fatigue => format!("FATIGUE −{amount}"),
                        _ => format!("−{amount}"),
                    };
                    self.chips.push(FloatingChip {
                        pos: pos + Vec2::new(0.0, -18.0),
                        text: label,
                        color: Color::srgb(0.98, 0.42, 0.28),
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::SturdySurvived { unit, .. } => {
                    let fx = self.unit_fx.entry(unit.id).or_default();
                    fx.pulse = 1.0;
                    self.chips.push(FloatingChip {
                        pos: lane_center(unit.side, unit.lane) + Vec2::new(0.0, -44.0),
                        text: "STURDY! 1 HP".to_string(),
                        color: LEGENDARY_ORANGE,
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::Summoned {
                    unit,
                    pwr,
                    hp,
                    inherited_from,
                    ..
                } => {
                    if let Some(from) = inherited_from {
                        let other_side = match unit.side {
                            Side::You => Side::Enemy,
                            Side::Enemy => Side::You,
                        };
                        let src_id = [other_side, unit.side].into_iter().find_map(|s| {
                            self.last_died[replay::side_idx(s)]
                                .as_ref()
                                .filter(|(_, n)| n == from)
                                .map(|(id, _)| *id)
                        });
                        if let Some(id) = src_id {
                            self.copied_source_units.insert(unit.id, id);
                        }
                    }
                    let fx = self.unit_fx.entry(unit.id).or_default();
                    fx.spawn_pop = 1.0;
                    fx.pulse = 0.85;
                    self.chips.push(FloatingChip {
                        pos: lane_center(unit.side, unit.lane) + Vec2::new(0.0, -32.0),
                        text: format!("+{} {pwr}/{hp}", unit.name),
                        color: EMERALD_ACCENT,
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::Buffed { unit, pwr, hp, .. } => {
                    let fx = self.unit_fx.entry(unit.id).or_default();
                    fx.pulse = 0.9;
                    let txt = match (*pwr, *hp) {
                        (p, 0) => format!("+{p} PWR"),
                        (0, h) => format!("+{h} HP"),
                        (p, h) => format!("+{p}/+{h}"),
                    };
                    self.chips.push(FloatingChip {
                        pos: lane_center(unit.side, unit.lane) + Vec2::new(0.0, -24.0),
                        text: txt,
                        color: EMERALD_ACCENT,
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::IdeaCopied { unit, from, .. } => {
                    let other_side = match unit.side {
                        Side::You => Side::Enemy,
                        Side::Enemy => Side::You,
                    };
                    let base_name = unit.name.trim_start_matches("★ ").trim();
                    let opp_front = self
                        .table
                        .stack(other_side, unit.lane)
                        .last()
                        .copied()
                        .filter(|id| {
                            self.table
                                .units
                                .get(id)
                                .is_some_and(|u| u.name == *from)
                        });
                    let died_match = [unit.side, other_side].into_iter().find_map(|s| {
                        self.last_died[replay::side_idx(s)]
                            .as_ref()
                            .filter(|(_, n)| n == from)
                            .map(|(id, _)| *id)
                    });
                    let src_id = if base_name == "Mimic" {
                        opp_front.or(died_match)
                    } else {
                        died_match.or(opp_front)
                    };
                    if let Some(id) = src_id {
                        self.copied_source_units.insert(unit.id, id);
                    }
                    let fx = self.unit_fx.entry(unit.id).or_default();
                    fx.pulse = 1.0;
                    self.chips.push(FloatingChip {
                        pos: lane_center(unit.side, unit.lane) + Vec2::new(0.0, -24.0),
                        text: "COPIED IDEA".to_string(),
                        color: COBALT_ACCENT,
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::PlayerDamaged {
                    side,
                    amount,
                    source,
                    ..
                } => {
                    let from = lane_facing_edge(source.side, source.lane);
                    let to = face_anchor(*side, source.lane);
                    self.lances.push(PlaybackLance {
                        attacker_id: Some(source.id),
                        attacker_side: source.side,
                        target_id: None,
                        from,
                        to,
                        blocked: false,
                        face: true,
                        face_lane: Some((*side, source.lane)),
                        t: 0.0,
                        dur: LANCE_DUR,
                    });
                    self.hp_flash[replay::side_idx(*side)] = 1.0;
                    self.chips.push(FloatingChip {
                        pos: to + Vec2::new(0.0, 4.0),
                        text: format!("−{amount} HP"),
                        color: VIOLET_ACCENT,
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::PlayerHealed {
                    side,
                    amount,
                    source,
                    ..
                } if *amount > 0 => {
                    let fx = self.unit_fx.entry(source.id).or_default();
                    fx.pulse = 0.9;
                    self.chips.push(FloatingChip {
                        pos: lane_center(*side, source.lane) + Vec2::new(0.0, -30.0),
                        text: format!("+{amount} HP"),
                        color: EMERALD_ACCENT,
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::FatigueFace { side, amount, .. } => {
                    self.hp_flash[replay::side_idx(*side)] = 1.0;
                    self.chips.push(FloatingChip {
                        pos: face_anchor(*side, 2),
                        text: format!("FATIGUE −{amount} HP"),
                        color: CRIMSON_ACCENT,
                        t: 0.0,
                        dur: CHIP_DUR,
                    });
                }
                BattleEvent::SteppedUp { unit, .. } => {
                    let fx = self.unit_fx.entry(unit.id).or_default();
                    fx.pulse = 0.7;
                }
                _ => {}
            }
        }

        if let Some((prev_r, prev_txt)) = self.beat_current.take() {
            self.beat_history.insert(0, (prev_r, prev_txt.summary));
            self.beat_history.truncate(5);
        }
        let desc = replay::describe(&self.report.battle.events, &beat);
        self.beat_current = Some((self.table.round.max(1), desc));
        self.stage_dirty = true;
        self.fx_dirty = true;
    }

    pub fn tick(&mut self, dt: f32) {
        // True Pause: freeze BOTH beats and active FX frames when paused (and not stepping)!
        if !self.playing && !self.step_mode {
            return;
        }
        let fx_dt = dt * self.speed;
        self.anim_time += fx_dt;
        let had_fx = !self.lances.is_empty()
            || !self.chips.is_empty()
            || !self.dying_ghosts.is_empty();
        for f in &mut self.hp_flash {
            *f = (*f - dt * 2.8).max(0.0);
        }
        self.lances.retain_mut(|l| {
            l.t += fx_dt;
            l.t < l.dur
        });
        self.chips.retain_mut(|c| {
            c.t += fx_dt;
            c.t < c.dur
        });
        self.dying_ghosts.retain_mut(|g| {
            g.alpha -= fx_dt * 2.6;
            g.alpha > 0.0
        });
        if had_fx || !self.lances.is_empty() || !self.chips.is_empty() || !self.dying_ghosts.is_empty() {
            self.fx_dirty = true;
        }
        for fx in self.unit_fx.values_mut() {
            if let Some(mut l) = fx.lunge {
                l.t += fx_dt;
                fx.lunge = (l.t < l.dur).then_some(l);
            }
            fx.flash = (fx.flash - fx_dt * 3.2).max(0.0);
            fx.shake = (fx.shake - fx_dt * 4.0).max(0.0);
            fx.pulse = (fx.pulse - fx_dt * 2.0).max(0.0);
            fx.spawn_pop = (fx.spawn_pop - fx_dt * 3.5).max(0.0);
        }

        if self.finished {
            return;
        }

        if self.in_flight.is_none() && self.playing {
            if self.next_beat < self.beats.len() {
                self.launch_next_beat();
            } else {
                self.finish_delay += dt;
                if self.finish_delay >= 0.45 {
                    self.finished = true;
                    self.playing = false;
                    self.step_mode = false;
                    self.finish_transition = true;
                    self.stage_dirty = true;
                }
            }
        }

        if let Some(mut flight) = self.in_flight {
            flight.elapsed += fx_dt;
            if !flight.landed && flight.elapsed >= flight.land_at {
                flight.landed = true;
                self.land_beat(flight.beat);
            }
            if flight.elapsed >= flight.dur {
                self.in_flight = None;
                if self.step_mode {
                    self.step_mode = false;
                }
                if self.next_beat >= self.beats.len() && !self.playing {
                    self.finished = true;
                    self.finish_transition = true;
                    self.stage_dirty = true;
                }
            } else {
                self.in_flight = Some(flight);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Marker Components for Zero-Full-Rebuild Combat Sync & In-Place HUD Updates
// ---------------------------------------------------------------------------

#[derive(Component, Clone, Copy)]
pub struct PlaybackUnitCardNode {
    pub unit_id: UnitId,
    pub base_left: f32,
    pub base_top: f32,
}

/// Stable wrapper inside the middle viewport; ONLY its children refresh when a beat lands,
/// keeping Top HUD, Bottom Tray, and Playback Dock completely mounted!
#[derive(Component)]
pub struct PlaybackStageRoot;

#[derive(Component)]
pub struct PlaybackFxRoot;

/// Marker on empty lane `"Lane N · open"` / `"Lane N · empty"` labels so `animate_battle_playback_fx`
/// hides/restores them live as face-strike lances & chips expire without waiting for a beat rebuild.
#[derive(Component, Clone, Copy)]
pub struct PlaybackOpenLaneLabel {
    pub side: Side,
    pub lane: usize,
}

#[derive(Component, Clone)]
pub struct PlaybackInspectCard(pub CardInspectSubject);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackButton {
    TogglePause,
    Step,
    CycleSpeed,
    Skip,
    Replay,
}

/// In-place Top HUD & Dock update markers so beats/pause/speed never rebuild Top HUD or Bottom Tray.
#[derive(Component)]
pub struct LiveHudHpBarFill;
#[derive(Component)]
pub struct LiveHudHpText;
#[derive(Component)]
pub struct LiveHudRoundText;
#[derive(Component)]
pub struct PlaybackDockStatusText;
#[derive(Component)]
pub struct PlaybackPauseBtnText;
#[derive(Component)]
pub struct PlaybackSpeedBtnText;

// ---------------------------------------------------------------------------
// Helpers to Resolve Unit CardDef (Including Summoned Tokens)
// ---------------------------------------------------------------------------

pub fn find_def_or_token(defs: &[CardDef], name: &str) -> Option<CardDef> {
    let base = name.trim_start_matches("★ ").trim();
    if let Some(d) = defs.iter().find(|d| d.name == base) {
        return Some(d.clone());
    }
    TOKENS
        .iter()
        .map(|&t| token_card(t))
        .find(|d| d.name == base)
}

pub fn copied_idea_for(
    defs: &[CardDef],
    pb: &BattlePlayback,
    uid: UnitId,
    view: &replay::UnitView,
) -> Option<CopiedIdea> {
    let from = view.copied_from.as_ref()?;
    let src = find_def_or_token(defs, from)?;
    let src_style = pb.copied_source_style(uid, view, from);
    let text = plain_card_rule_for(&src, src_style.is_true, src_style.rarity);
    let base = view.name.trim_start_matches("★ ").trim();
    let inherited = TOKENS.iter().any(|&t| token_card(t).name == base);
    Some(CopiedIdea {
        text,
        from: from.clone(),
        inherited,
    })
}

// ---------------------------------------------------------------------------
// Playback UI Builder (Mounts `PlaybackStageRoot` once; inner sync updates only stage)
// ---------------------------------------------------------------------------

pub fn build_battle_playback_body(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let mut stage_cmd = parent.spawn((
        PlaybackStageRoot,
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
    ));
    stage_cmd.with_children(|stage| {
        populate_playback_stage(stage, session, fonts, art, images, cache);
    });

    // Dedicated FX Layer as a stable sibling of `PlaybackStageRoot` (never despawned on beat lands!).
    parent.spawn((
        PlaybackFxRoot,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        ZIndex(40),
        Pickable::IGNORE,
    ));
}

fn populate_playback_stage(
    stage: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let Some(pb) = session.playback.as_ref() else {
        return;
    };

    // 1. Enemy 5-Lane Row (live Table stacks, upward-peeking buried headers)
    for lane in 0..LANES {
        let lx = lane_left_x(lane);
        let stack = pb.table.stack(Side::Enemy, lane);
        let fa = face_anchor(Side::Enemy, lane);
        let face_hit_here = pb
            .lances
            .iter()
            .any(|l| l.face_lane == Some((Side::Enemy, lane)))
            || pb
                .chips
                .iter()
                .any(|c| (c.pos.x - fa.x).abs() < 12.0 && (c.pos.y - fa.y).abs() < 24.0);
        spawn_lane_socket(
            stage,
            fonts,
            lx,
            ENEMY_CARD_TOP,
            lane,
            stack.is_empty(),
            !face_hit_here,
            true,
        );

        spawn_playback_stack(
            stage,
            session,
            pb,
            Side::Enemy,
            lane,
            lx,
            ENEMY_CARD_TOP,
            1,
            fonts,
            art,
            images,
            cache,
        );

        let auras = pb.table.auras(AuraScope::Lane {
            side: Side::Enemy,
            lane,
        });
        if !auras.is_empty() {
            stage
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(lx),
                        top: Val::Px(ENEMY_CARD_TOP + CARD_BOARD_H + 8.0),
                        max_width: Val::Px(CARD_BOARD_W + 24.0),
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(4.0),
                        row_gap: Val::Px(3.0),
                        ..default()
                    },
                    ZIndex(25),
                ))
                .with_children(|row| {
                    for av in auras {
                        spawn_live_aura_pill(row, fonts, av);
                    }
                });
        }
    }

    // 2. Brass Midline Divider + Live Round Pill
    stage.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(GUTTER),
            top: Val::Px(MIDLINE_TOP),
            width: Val::Px(1284.0),
            height: Val::Px(1.5),
            ..default()
        },
        BackgroundColor(BRASS_DIM),
    ));
    let round_label = if pb.finished {
        format!("BATTLE ENDED · ROUND {}", pb.report.rounds.max(1))
    } else if pb.table.round == 0 {
        "START OF BATTLE".to_string()
    } else {
        format!("ROUND {}", pb.table.round)
    };
    stage
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(840.0),
                top: Val::Px(MIDLINE_TOP - 13.0),
                width: Val::Px(240.0),
                height: Val::Px(26.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Px(13.0)),
                ..default()
            },
            BackgroundColor(OBSIDIAN),
            BorderColor::all(BRASS),
        ))
        .with_children(|pill| {
            pill.spawn(text_node(
                round_label,
                fonts.font(&fonts.serif_bold, 12.0),
                BRASS,
            ));
        });

    // 3. Your 5-Lane Row (live Table stacks, upward-peeking buried headers)
    for lane in 0..LANES {
        let lx = lane_left_x(lane);
        let stack = pb.table.stack(Side::You, lane);
        let fa = face_anchor(Side::You, lane);
        let face_hit_here = pb
            .lances
            .iter()
            .any(|l| l.face_lane == Some((Side::You, lane)))
            || pb
                .chips
                .iter()
                .any(|c| (c.pos.x - fa.x).abs() < 12.0 && (c.pos.y - fa.y).abs() < 24.0);
        spawn_lane_socket(
            stage,
            fonts,
            lx,
            YOU_CARD_TOP,
            lane,
            stack.is_empty(),
            !face_hit_here,
            false,
        );

        spawn_playback_stack(
            stage,
            session,
            pb,
            Side::You,
            lane,
            lx,
            YOU_CARD_TOP,
            2,
            fonts,
            art,
            images,
            cache,
        );

        let auras = pb.table.auras(AuraScope::Lane {
            side: Side::You,
            lane,
        });
        if !auras.is_empty() {
            stage
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(lx),
                        top: Val::Px(YOU_CARD_TOP + CARD_BOARD_H + 5.0),
                        max_width: Val::Px(CARD_BOARD_W + 24.0),
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(4.0),
                        row_gap: Val::Px(3.0),
                        ..default()
                    },
                    ZIndex(25),
                ))
                .with_children(|row| {
                    for av in auras {
                        spawn_live_aura_pill(row, fonts, av);
                    }
                });
        }
    }

    // 4. Left Flank: Live Enemy HP Bar + Team Auras, Live Your Expedition HP + Team Auras
    build_playback_left_gutter(stage, pb, fonts);

    // 5. Right Flank: Live Battle Beat Log
    build_playback_beat_log(stage, pb, fonts);

    // 6. Opaque Post-Battle Rich Summary Modal when playback finishes (`GlobalZIndex(60)` prevents ANY bleed-through!)
    if pb.finished {
        spawn_post_battle_summary_panel(stage, session, pb, fonts, art, images, cache);
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_lane_socket(
    stage: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    lx: f32,
    top: f32,
    lane: usize,
    empty: bool,
    visible: bool,
    enemy: bool,
) {
    let side = if enemy { Side::Enemy } else { Side::You };
    stage
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(lx),
                top: Val::Px(top),
                width: Val::Px(CARD_BOARD_W),
                height: Val::Px(CARD_BOARD_H),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(SLOT_BG),
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|sock| {
            if empty {
                sock.spawn((
                    PlaybackOpenLaneLabel { side, lane },
                    Text::new(format!(
                        "Lane {} · {}",
                        lane + 1,
                        if enemy { "open" } else { "empty" }
                    )),
                    fonts.font(&fonts.serif_regular, 14.0),
                    TextColor(MUTED_TEXT),
                    if visible {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    },
                ));
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn spawn_playback_stack(
    stage: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    pb: &BattlePlayback,
    side: Side,
    lane: usize,
    lx: f32,
    base_top: f32,
    max_buried: usize,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let stack = pb.table.stack(side, lane);
    if stack.is_empty() {
        return;
    }
    let buried_total = stack.len().saturating_sub(1);
    let shown_buried = buried_total.min(max_buried);
    let start_idx = stack.len() - 1 - shown_buried;

    for (offset_idx, &uid) in stack[start_idx..].iter().enumerate() {
        let Some(view) = pb.table.units.get(&uid) else {
            continue;
        };
        let Some(def) = find_def_or_token(&session.defs, &view.name) else {
            continue;
        };
        let is_front = start_idx + offset_idx + 1 == stack.len();
        let depth_behind = (stack.len() - 1) - (start_idx + offset_idx);
        let card_left = lx + 1.5;
        let card_top = base_top - STACK_PEEK * depth_behind as f32 + 1.5;
        let style = pb.unit_styles.get(&uid).copied().unwrap_or_default();
        let buffed = view.pwr > view.base_pwr;
        let copied = copied_idea_for(&session.defs, pb, uid, view);
        let tex = cache.get_or_render_live(
            art,
            images,
            &def,
            style,
            (view.pwr, view.hp),
            buffed,
            copied.as_ref(),
        );

        let inspect_subject = CardInspectSubject::LiveUnit {
            card_id: view.name.clone(),
            style,
            pwr: view.pwr,
            hp: view.hp,
            buffed,
            copied,
            side_label: match side {
                Side::You => "Your Unit".to_string(),
                Side::Enemy => "Enemy Unit".to_string(),
            },
            lane,
        };

        let mut img = ImageNode::new(tex);
        if !is_front {
            img.color = Color::srgb(0.75, 0.75, 0.78);
        }

        let mut card_cmd = stage.spawn((
            PlaybackUnitCardNode {
                unit_id: uid,
                base_left: card_left,
                base_top: card_top,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(card_left),
                top: Val::Px(card_top),
                width: Val::Px(CARD_BOARD_W - 3.0),
                height: Val::Px(CARD_BOARD_H - 3.0),
                border: UiRect::all(Val::Px(0.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BorderColor::all(Color::NONE),
            ZIndex(if is_front { 12 } else { 6 + offset_idx as i32 }),
        ));
        if !pb.finished {
            card_cmd.insert(PlaybackInspectCard(inspect_subject));
        }
        card_cmd.with_children(|wrap| {
            wrap.spawn((
                img,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
    }

    if buried_total > shown_buried {
        let extra = buried_total - shown_buried;
        // Sit cleanly above the topmost exposed buried header (and for enemy row, sit cleanly at left edge above socket).
        let chip_top = if side == Side::Enemy {
            (base_top - STACK_PEEK * shown_buried as f32 - 22.0).max(2.0)
        } else {
            (base_top - STACK_PEEK * shown_buried as f32 - 26.0).max(4.0)
        };
        let chip_left = if side == Side::Enemy {
            lx + CARD_BOARD_W - 86.0
        } else {
            lx + 44.0
        };
        let buried_items: Vec<(CardInspectSubject, Option<super::inspect::ZoomQuickAction>)> =
            stack[..stack.len().saturating_sub(1)]
                .iter()
                .rev()
                .filter_map(|&buid| {
                    let view = pb.table.units.get(&buid)?;
                    let style = pb.unit_styles.get(&buid).copied().unwrap_or_default();
                    Some((
                        CardInspectSubject::LiveUnit {
                            card_id: view.name.clone(),
                            style,
                            pwr: view.pwr,
                            hp: view.hp,
                            buffed: view.pwr > view.base_pwr,
                            copied: copied_idea_for(&session.defs, pb, buid, view),
                            side_label: match side {
                                Side::You => "Buried Unit".to_string(),
                                Side::Enemy => "Buried Enemy".to_string(),
                            },
                            lane,
                        },
                        None,
                    ))
                })
                .collect();
        let mut chip_cmd = stage.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(chip_left),
                top: Val::Px(chip_top),
                width: Val::Px(84.0),
                height: Val::Px(20.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(OBSIDIAN),
            BorderColor::all(BRASS),
            ZIndex(18),
        ));
        if !pb.finished && !buried_items.is_empty() {
            chip_cmd.insert(ClickToZoomStack(buried_items));
        }
        chip_cmd.with_children(|c| {
            c.spawn(text_node(
                format!("+{extra} more"),
                fonts.font(&fonts.serif_bold, 11.0),
                BRASS,
            ));
        });
    }
}

fn aura_color_by_name(name: &str) -> Color {
    match name.to_uppercase().as_str() {
        "SHIELD" | "ARMOR" => Color::srgb(0.87, 0.75, 0.48),
        "THORNS" => Color::srgb(0.52, 0.83, 0.63),
        "HEX" => Color::srgb(0.55, 0.80, 0.88),
        "VENGEANCE" => Color::srgb(0.79, 0.66, 0.90),
        _ => BRASS,
    }
}

fn spawn_live_aura_pill(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    av: &replay::AuraView,
) {
    let base_col = aura_color_by_name(&av.name);
    let col = if av.spent {
        base_col.with_alpha(0.45)
    } else {
        base_col
    };
    let text_part = match (av.before, av.charges) {
        (Some(b), Some(a)) if b > 0 && b != a => format!("{} {b}→{a}", av.name.to_uppercase()),
        (_, Some(c)) => format!("{} ×{c}", av.name.to_uppercase()),
        (_, None) => av.name.to_uppercase(),
    };
    // Render `◈` + label via `spawn_rich_text` with generous horizontal padding and `flex_shrink: 0`
    // so wide glyphs like `→` NEVER clip against the pill's right border!
    let full = format!("◈ {text_part}");
    let min_w = (full.chars().count() as f32 * 7.6 + 22.0).max(76.0);
    parent
        .spawn((
            Node {
                min_width: Val::Px(min_w),
                flex_shrink: 0.0,
                padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(
                0.08,
                0.07,
                0.10,
                if av.spent { 0.55 } else { 0.96 },
            )),
            BorderColor::all(col),
        ))
        .with_children(|p| {
            spawn_rich_text(p, full, fonts.font(&fonts.serif_bold, 11.0), fonts, col);
        });
}

fn build_playback_left_gutter(
    stage: &mut ChildSpawnerCommands,
    pb: &BattlePlayback,
    fonts: &CardFonts,
) {
    let enemy_hp = pb.table.battle_hp[1].max(0);
    let you_hp = pb.table.battle_hp[0].max(0);

    stage
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(28.0),
            top: Val::Px(ENEMY_CARD_TOP),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|en| {
            en.spawn(text_node(
                if pb.is_shadow {
                    "ENEMY · SHADOW REVEALED"
                } else {
                    "ENEMY"
                },
                fonts.font(&fonts.serif_bold, 13.0),
                if pb.is_shadow { VIOLET_ACCENT } else { BRASS },
            ));
            en.spawn(text_node(
                pb.report.encounter_name.clone(),
                fonts.font(&fonts.serif_bold, 21.0),
                PARCHMENT_TEXT,
            ));
            spawn_hp_bar_widget(
                en,
                fonts,
                "ENEMY HP",
                enemy_hp,
                pb.enemy_max_hp,
                Color::srgb(0.84, 0.28, 0.25),
                pb.hp_flash[1],
            );

            let enemy_team = pb.table.auras(AuraScope::Team { side: Side::Enemy });
            en.spawn(Node {
                margin: UiRect::top(Val::Px(8.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|ta| {
                ta.spawn(text_node(
                    "TEAM AURAS",
                    fonts.font(&fonts.serif_bold, 12.5),
                    BRASS,
                ));
                if enemy_team.is_empty() {
                    ta.spawn(text_node(
                        "none",
                        fonts.font(&fonts.serif_regular, 13.5),
                        MUTED_TEXT,
                    ));
                } else {
                    for av in enemy_team {
                        spawn_team_aura_badge(ta, fonts, av);
                    }
                }
            });
        });

    stage
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(28.0),
            top: Val::Px(YOU_CARD_TOP),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|you| {
            you.spawn(text_node("YOU", fonts.font(&fonts.serif_bold, 13.0), BRASS));
            spawn_hp_bar_widget(
                you,
                fonts,
                "EXPEDITION HP",
                you_hp,
                MAX_EXPEDITION_HP,
                Color::srgb(0.74, 0.22, 0.24),
                pb.hp_flash[0],
            );

            let you_team = pb.table.auras(AuraScope::Team { side: Side::You });
            you.spawn(Node {
                margin: UiRect::top(Val::Px(8.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|ta| {
                ta.spawn(text_node(
                    "TEAM AURAS",
                    fonts.font(&fonts.serif_bold, 12.5),
                    BRASS,
                ));
                if you_team.is_empty() {
                    ta.spawn(text_node(
                        "none",
                        fonts.font(&fonts.serif_regular, 13.5),
                        MUTED_TEXT,
                    ));
                } else {
                    for av in you_team {
                        spawn_team_aura_badge(ta, fonts, av);
                    }
                }
            });

            if !pb.finished {
                you.spawn(Node {
                    margin: UiRect::top(Val::Px(12.0)),
                    ..default()
                })
                .with_children(|hint| {
                    hint.spawn(text_node(
                        "Click any card to Zoom · Space: Pause",
                        fonts.font(&fonts.serif_regular, 12.5),
                        MUTED_TEXT,
                    ));
                });
            }
        });
}

fn spawn_hp_bar_widget(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    hp: i32,
    max_hp: i32,
    fill_color: Color,
    flash: f32,
) {
    let pct = if max_hp > 0 {
        (hp.clamp(0, max_hp) as f32 / max_hp as f32) * 100.0
    } else {
        0.0
    };
    let border = if flash > 0.1 {
        Color::srgb(0.98, 0.46, 0.36)
    } else {
        BRASS_DIM
    };
    parent
        .spawn((
            Node {
                width: Val::Px(260.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                border: UiRect::all(Val::Px(if flash > 0.1 { 2.0 } else { 1.2 })),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(border),
        ))
        .with_children(|box_el| {
            box_el
                .spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(text_node(
                        label,
                        fonts.font(&fonts.serif_bold, 11.5),
                        BRASS,
                    ));
                    row.spawn(text_node(
                        format!("{hp} / {max_hp}"),
                        fonts.font(&fonts.serif_bold, 16.0),
                        if hp <= 5 { CRIMSON_ACCENT } else { PARCHMENT_TEXT },
                    ));
                });
            box_el
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(12.0),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(3.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(SLOT_BG),
                    BorderColor::all(Color::srgba(0.93, 0.89, 0.80, 0.22)),
                ))
                .with_children(|track| {
                    track.spawn((
                        Node {
                            width: Val::Percent(pct),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(fill_color),
                    ));
                });
        });
}

fn spawn_team_aura_badge(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    av: &replay::AuraView,
) {
    let base = aura_color_by_name(&av.name);
    let col = if av.spent { base.with_alpha(0.45) } else { base };
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                align_self: AlignSelf::FlexStart,
                ..default()
            },
            BackgroundColor(Color::srgba(0.14, 0.11, 0.16, 0.94)),
            BorderColor::all(col),
        ))
        .with_children(|b| {
            b.spawn(text_node(
                format!("✦ {}", av.name.to_uppercase()),
                fonts.font(&fonts.symbols, 12.0),
                col,
            ));
        });
}

fn build_playback_beat_log(
    stage: &mut ChildSpawnerCommands,
    pb: &BattlePlayback,
    fonts: &CardFonts,
) {
    stage
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(1620.0),
                top: Val::Px(ENEMY_CARD_TOP),
                width: Val::Px(276.0),
                padding: UiRect::axes(Val::Px(16.0), Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|log| {
            log.spawn(Node {
                width: Val::Px(244.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(text_node(
                    "BATTLE LOG",
                    fonts.font(&fonts.serif_bold, 13.5),
                    BRASS,
                ));
                hdr.spawn(text_node(
                    format!("Beat {}/{}", pb.next_beat, pb.beats.len()),
                    fonts.font(&fonts.serif_regular, 12.0),
                    MUTED_TEXT,
                ));
            });

            if let Some((round, ref txt)) = pb.beat_current {
                let kicker = if txt.kicker.trim().is_empty() {
                    "BATTLE END"
                } else {
                    txt.kicker.as_str()
                };
                log.spawn((
                    Node {
                        width: Val::Px(244.0),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        row_gap: Val::Px(5.0),
                        border: UiRect::all(Val::Px(1.2)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(OBSIDIAN),
                    BorderColor::all(if txt.hurt { CRIMSON_ACCENT } else { BRASS }),
                ))
                .with_children(|cur| {
                    cur.spawn(text_node(
                        format!("R{round} · {kicker}"),
                        fonts.font(&fonts.serif_bold, 11.0),
                        BRASS,
                    ));
                    cur.spawn((
                        Text::new(txt.title.clone()),
                        fonts.font(&fonts.serif_bold, 16.0),
                        TextColor(PARCHMENT_TEXT),
                        TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                        Node {
                            max_width: Val::Px(220.0),
                            ..default()
                        },
                    ));
                    for line in &txt.detail {
                        cur.spawn((
                            Text::new(line.clone()),
                            fonts.font(&fonts.serif_regular, 13.5),
                            TextColor(if txt.hurt {
                                Color::srgb(0.96, 0.56, 0.44)
                            } else {
                                Color::srgb(0.86, 0.83, 0.75)
                            }),
                            TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                            Node {
                                max_width: Val::Px(220.0),
                                ..default()
                            },
                        ));
                    }
                });
            } else {
                log.spawn(text_node(
                    "Engaging enemy line...",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
            }

            if !pb.beat_history.is_empty() {
                log.spawn((
                    Node {
                        width: Val::Px(244.0),
                        margin: UiRect::top(Val::Px(4.0)),
                        padding: UiRect::top(Val::Px(8.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        row_gap: Val::Px(6.0),
                        border: UiRect::top(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.92, 0.90, 0.95, 0.12)),
                ))
                .with_children(|hist| {
                    hist.spawn(text_node(
                        "PREVIOUS BEATS",
                        fonts.font(&fonts.serif_bold, 11.0),
                        MUTED_TEXT,
                    ));
                    for (r, sum) in &pb.beat_history {
                        hist.spawn((
                            Text::new(format!("R{r} · {sum}")),
                            fonts.font(&fonts.serif_regular, 12.5),
                            TextColor(MUTED_TEXT),
                            TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                            Node {
                                max_width: Val::Px(244.0),
                                ..default()
                            },
                        ));
                    }
                });
            }
        });
}

// ---------------------------------------------------------------------------
// Opaque Post-Battle Summary Modal (`GlobalZIndex(60)` — zero bleed-through!)
// ---------------------------------------------------------------------------

fn spawn_post_battle_summary_panel(
    stage: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    pb: &BattlePlayback,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let report = &pb.report;
    let is_champ_win = session
        .state
        .last_extraction
        .as_ref()
        .is_some_and(|e| e.champion_defeated);

    let (headline, accent, bg) = if report.wiped {
        (
            "EXPEDITION WIPED".to_string(),
            CRIMSON_ACCENT,
            Color::srgb(0.115, 0.048, 0.048),
        )
    } else if is_champ_win {
        (
            "OUTPOST CHAMPION DEFEATED!".to_string(),
            LEGENDARY_ORANGE,
            Color::srgb(0.110, 0.088, 0.042),
        )
    } else {
        match report.outcome {
            Outcome::Victory => (
                "VICTORY".to_string(),
                EMERALD_ACCENT,
                Color::srgb(0.058, 0.095, 0.072),
            ),
            Outcome::Defeat => (
                "DEFEAT — SURVIVED".to_string(),
                CRIMSON_ACCENT,
                Color::srgb(0.115, 0.052, 0.052),
            ),
            Outcome::Draw => (
                "STALEMATE — DRAW".to_string(),
                BRASS,
                Color::srgb(0.095, 0.082, 0.055),
            ),
        }
    };

    // Collect named survivors with committed post-fight True progress (works even on Crown wins after banking!).
    let survivor_rows: Vec<(String, u8, bool, bool)> = if !report.survivor_cards.is_empty() {
        report
            .survivor_cards
            .iter()
            .map(|card| {
                let newly = report.newly_true.contains(&card.id);
                (card.card_id.clone(), card.fights_survived, card.is_true, newly)
            })
            .collect()
    } else {
        report
            .survivors
            .iter()
            .filter_map(|&sid| {
                let live = session
                    .state
                    .expedition
                    .as_ref()
                    .and_then(|e| e.board.iter().flatten().find(|c| c.id == sid));
                let card =
                    live.or_else(|| pb.pre_you_board.iter().flatten().find(|c| c.id == sid))?;
                let newly = report.newly_true.contains(&sid);
                Some((card.card_id.clone(), card.fights_survived, card.is_true, newly))
            })
            .collect()
    };

    // Full middle-viewport dim scrim at `GlobalZIndex(60)` so ZERO board text bleeds through!
    stage
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(DESIGN_W),
                height: Val::Px(DESIGN_H - 58.0 - 224.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.012, 0.012, 0.68)),
            GlobalZIndex(60),
        ))
        .with_children(|center| {
            let modal_w = if report.loot_added.len() >= 3 { 860.0 } else { 780.0 };
            let inner_w = modal_w - 56.0;
            center
                .spawn((
                    Node {
                        width: Val::Px(modal_w),
                        padding: UiRect::axes(Val::Px(28.0), Val::Px(24.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        row_gap: Val::Px(16.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(accent),
                ))
                .with_children(|card| {
                    // Header row: Outcome + HP delta.
                    card.spawn(Node {
                        width: Val::Px(inner_w),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Baseline,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(text_node(
                            headline,
                            fonts.font(&fonts.serif_bold, 28.0),
                            accent,
                        ));
                        let hp_delta = report.hp_after - report.hp_before;
                        let delta_str = if hp_delta == 0 {
                            format!("Expedition HP {}/{MAX_EXPEDITION_HP}", report.hp_after)
                        } else if hp_delta > 0 {
                            format!(
                                "Expedition HP {} → {}/{MAX_EXPEDITION_HP} (+{hp_delta})",
                                report.hp_before, report.hp_after
                            )
                        } else {
                            format!(
                                "Expedition HP {} → {}/{MAX_EXPEDITION_HP} ({hp_delta})",
                                report.hp_before, report.hp_after
                            )
                        };
                        hdr.spawn(text_node(
                            delta_str,
                            fonts.font(&fonts.serif_bold, 16.5),
                            PARCHMENT_TEXT,
                        ));
                    });

                    // Body columns: Left = Named Survivors / True Progress / Losses / Ink, Right = Rendered Loot Card(s).
                    let loot_col_w = match report.loot_added.len() {
                        0 => 0.0,
                        1 => 160.0,
                        2 => 296.0,
                        _ => 420.0,
                    };
                    let left_col_w = (inner_w - loot_col_w - if loot_col_w > 0.0 { 22.0 } else { 0.0 }).max(320.0);

                    card.spawn(Node {
                        width: Val::Px(inner_w),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(22.0),
                        ..default()
                    })
                    .with_children(|body| {
                        body.spawn(Node {
                            width: Val::Px(left_col_w),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            row_gap: Val::Px(10.0),
                            ..default()
                        })
                        .with_children(|left| {
                            if report.wiped {
                                let rescued = report
                                    .safe_slot_rescued
                                    .as_ref()
                                    .map_or("None (Safe Slot #1 was empty)".to_string(), |c| {
                                        format!("{} ({}) saved to Stash!", c.card_id, c.rarity.label())
                                    });
                                left.spawn(text_node(
                                    format!(
                                        "Lost {} cards (Board + Hand) at Depth {}.",
                                        report.destroyed.len(),
                                        report.depth
                                    ),
                                    fonts.font(&fonts.serif_bold, 16.5),
                                    CRIMSON_ACCENT,
                                ));
                                if !report.destroyed.is_empty() {
                                    // Expose EVERY destroyed card name (never hide losses behind `+N more`!).
                                    let all_names: Vec<&str> = report
                                        .destroyed
                                        .iter()
                                        .map(|c| c.card_id.as_str())
                                        .collect();
                                    left.spawn((
                                        Text::new(format!("Destroyed: {}", all_names.join(", "))),
                                        fonts.font(&fonts.serif_regular, 13.5),
                                        TextColor(PARCHMENT_TEXT),
                                        TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                                        Node {
                                            width: Val::Px(left_col_w),
                                            max_width: Val::Px(left_col_w),
                                            ..default()
                                        },
                                    ));
                                }
                                left.spawn((
                                    Node {
                                        width: Val::Px(left_col_w),
                                        padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                                        border: UiRect::all(Val::Px(1.2)),
                                        border_radius: BorderRadius::all(Val::Px(5.0)),
                                        ..default()
                                    },
                                    BackgroundColor(SLOT_BG),
                                    BorderColor::all(BRASS),
                                ))
                                .with_children(|safe| {
                                    safe.spawn(text_node(
                                        format!("Safe Slot #1: {rescued}"),
                                        fonts.font(&fonts.serif_bold, 14.5),
                                        BRASS,
                                    ));
                                });
                            } else {
                                // Named Survivors & True Progress chips.
                                left.spawn(text_node(
                                    format!("SURVIVORS ({})", survivor_rows.len()),
                                    fonts.font(&fonts.serif_bold, 12.0),
                                    BRASS,
                                ));
                                if survivor_rows.is_empty() {
                                    left.spawn(text_node(
                                        "No board units survived this fight.",
                                        fonts.font(&fonts.serif_regular, 14.0),
                                        MUTED_TEXT,
                                    ));
                                } else {
                                    left.spawn(Node {
                                        width: Val::Px(left_col_w),
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(5.0),
                                        ..default()
                                    })
                                    .with_children(|slist| {
                                        for (name, fights, is_true, newly) in &survivor_rows {
                                            let is_fusion = session
                                                .def_named(name)
                                                .is_some_and(|d| d.is_combined());
                                            let prog = if *newly {
                                                "★ TRUE REVEALED!".to_string()
                                            } else if *is_true {
                                                "★ True".to_string()
                                            } else if is_fusion {
                                                "Fusion".to_string()
                                            } else {
                                                let f = (*fights).min(TRUE_FIGHTS_REQUIRED) as usize;
                                                let h = (TRUE_FIGHTS_REQUIRED as usize).saturating_sub(f);
                                                format!(
                                                    "{}{} ({}/{TRUE_FIGHTS_REQUIRED})",
                                                    "◆".repeat(f),
                                                    "◇".repeat(h),
                                                    fights
                                                )
                                            };
                                            slist
                                                .spawn((
                                                    Node {
                                                        width: Val::Px(left_col_w),
                                                        padding: UiRect::axes(
                                                            Val::Px(10.0),
                                                            Val::Px(5.0),
                                                        ),
                                                        flex_direction: FlexDirection::Row,
                                                        justify_content:
                                                            JustifyContent::SpaceBetween,
                                                        align_items: AlignItems::Center,
                                                        border: UiRect::all(Val::Px(1.0)),
                                                        border_radius: BorderRadius::all(
                                                            Val::Px(4.0),
                                                        ),
                                                        ..default()
                                                    },
                                                    BackgroundColor(SLOT_BG),
                                                    BorderColor::all(if *newly {
                                                        LEGENDARY_ORANGE
                                                    } else {
                                                        BRASS_DIM
                                                    }),
                                                ))
                                                .with_children(|row| {
                                                    row.spawn(text_node(
                                                        name.clone(),
                                                        fonts.font(&fonts.serif_bold, 14.5),
                                                        PARCHMENT_TEXT,
                                                    ));
                                                    spawn_rich_text(
                                                        row,
                                                        prog,
                                                        fonts.font(&fonts.serif_bold, 13.0),
                                                        fonts,
                                                        if *newly {
                                                            LEGENDARY_ORANGE
                                                        } else {
                                                            BRASS
                                                        },
                                                    );
                                                });
                                        }
                                    });
                                }

                                // Permanent deaths.
                                if report.destroyed.is_empty() {
                                    left.spawn(text_node(
                                        "Losses: 0 cards lost",
                                        fonts.font(&fonts.serif_regular, 14.5),
                                        EMERALD_ACCENT,
                                    ));
                                } else {
                                    let lost_names = report
                                        .destroyed
                                        .iter()
                                        .map(|c| c.card_id.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    left.spawn((
                                        Text::new(format!(
                                            "Permanently lost ({}): {lost_names}",
                                            report.destroyed.len()
                                        )),
                                        fonts.font(&fonts.serif_bold, 14.5),
                                        TextColor(CRIMSON_ACCENT),
                                        TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                                        Node {
                                            max_width: Val::Px(left_col_w),
                                            ..default()
                                        },
                                    ));
                                }
                                if report.bonus_ink > 0 {
                                    left.spawn(text_node(
                                        format!("+{} Ink earned", report.bonus_ink),
                                        fonts.font(&fonts.serif_bold, 15.0),
                                        COBALT_ACCENT,
                                    ));
                                }
                                if let Some(a) = &report.bonus_aura {
                                    left.spawn(text_node(
                                        format!("+{} Aura added to Belt", aura(a.aura).name),
                                        fonts.font(&fonts.serif_bold, 15.0),
                                        EMERALD_ACCENT,
                                    ));
                                }
                                if !report.loot_overflow.is_empty() {
                                    left.spawn(text_node(
                                        format!(
                                            "Hand full: {} loot card(s) could not fit",
                                            report.loot_overflow.len()
                                        ),
                                        fonts.font(&fonts.serif_regular, 13.5),
                                        MUTED_TEXT,
                                    ));
                                }
                            }
                        });

                        // Right loot column: up to 3 actual rendered Loot Cards (clickable to Zoom!).
                        if !report.loot_added.is_empty() {
                            body.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|loot_col| {
                                loot_col.spawn(text_node(
                                    if is_champ_win {
                                        "CROWN LOOT · BANKED TO STASH"
                                    } else {
                                        "LOOT ADDED TO HAND"
                                    },
                                    fonts.font(&fonts.serif_bold, 11.5),
                                    BRASS,
                                ));
                                loot_col
                                    .spawn(Node {
                                        flex_direction: FlexDirection::Row,
                                        column_gap: Val::Px(10.0),
                                        ..default()
                                    })
                                    .with_children(|row| {
                                        let card_w = if report.loot_added.len() >= 3 { 126.0 } else { 142.0 };
                                        let card_h = card_w * 1.404;
                                        for loot_card in report.loot_added.iter().take(3) {
                                            if let Some(tex) = cache.get_or_render_instance(
                                                art,
                                                images,
                                                &session.defs,
                                                loot_card,
                                            ) {
                                                row.spawn((
                                                    ClickToZoomCard {
                                                        subject: CardInspectSubject::Instance(
                                                            loot_card.clone(),
                                                        ),
                                                        quick_action: None,
                                                    },
                                                    ModalZoomCard,
                                                    Node {
                                                        width: Val::Px(card_w),
                                                        height: Val::Px(card_h),
                                                        border: UiRect::all(Val::Px(2.0)),
                                                        border_radius: BorderRadius::all(Val::Px(
                                                            6.0,
                                                        )),
                                                        overflow: Overflow::clip(),
                                                        ..default()
                                                    },
                                                    BorderColor::all(rarity_color(
                                                        loot_card.rarity,
                                                    )),
                                                ))
                                                .with_children(|c| {
                                                    c.spawn((
                                                        ImageNode::new(tex),
                                                        Node {
                                                            width: Val::Percent(100.0),
                                                            height: Val::Percent(100.0),
                                                            ..default()
                                                        },
                                                        Pickable::IGNORE,
                                                    ));
                                                });
                                            }
                                        }
                                    });
                            });
                        }
                    });

                    // Single clean action row (no duplicate dock buttons!): Replay Fight + Continue / Return to Outpost.
                    card.spawn(Node {
                        width: Val::Px(inner_w),
                        margin: UiRect::top(Val::Px(4.0)),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|foot| {
                        foot.spawn(text_node(
                            if report.loot_added.is_empty() {
                                "Space to Continue"
                            } else {
                                "Click any loot card to Zoom · Space to Continue"
                            },
                            fonts.font(&fonts.serif_regular, 12.5),
                            MUTED_TEXT,
                        ));
                        foot.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(12.0),
                            ..default()
                        })
                        .with_children(|btns| {
                            btns.spawn((
                                Button,
                                PlaybackButton::Replay,
                                Node {
                                    padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(PANEL_BG),
                                BorderColor::all(BRASS),
                            ))
                            .with_children(|b| {
                                b.spawn(text_node(
                                    "REPLAY FIGHT",
                                    fonts.font(&fonts.serif_bold, 14.5),
                                    PARCHMENT_TEXT,
                                ));
                            });

                            let cont_label = if report.wiped || is_champ_win {
                                "RETURN TO OUTPOST"
                            } else {
                                "CONTINUE TO MAP"
                            };
                            btns.spawn((
                                Button,
                                OutworldUiButton::ContinueAfterFight,
                                Node {
                                    padding: UiRect::axes(Val::Px(24.0), Val::Px(10.0)),
                                    border: UiRect::all(Val::Px(2.0)),
                                    border_radius: BorderRadius::all(Val::Px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(BRASS),
                                BorderColor::all(PARCHMENT_TEXT),
                            ))
                            .with_children(|b| {
                                b.spawn(text_node(
                                    cont_label,
                                    fonts.font(&fonts.serif_bold, 15.0),
                                    DARK_INK,
                                ));
                            });
                        });
                    });
                });
        });
}

// ---------------------------------------------------------------------------
// Playback Controls Dock (Stays Mounted Across All Beats; No Duplicate Buttons When Finished)
// ---------------------------------------------------------------------------

pub fn spawn_playback_dock(
    parent: &mut ChildSpawnerCommands,
    pb: &BattlePlayback,
    fonts: &CardFonts,
) {
    parent
        .spawn(Node {
            width: Val::Px(224.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|dock| {
            if pb.finished {
                dock.spawn(text_node(
                    "Combat Resolved",
                    fonts.font(&fonts.serif_bold, 14.0),
                    EMERALD_ACCENT,
                ));
                dock.spawn(text_node(
                    "Review summary above",
                    fonts.font(&fonts.serif_regular, 12.5),
                    MUTED_TEXT,
                ));
                dock.spawn(text_node(
                    "Space: Continue",
                    fonts.font(&fonts.serif_regular, 12.0),
                    BRASS,
                ));
            } else {
                let status = if pb.playing {
                    "Live Combat · Space to Pause"
                } else {
                    "Paused · Step or Resume"
                };
                dock.spawn((
                    PlaybackDockStatusText,
                    Text::new(status),
                    fonts.font(&fonts.serif_bold, 12.0),
                    TextColor(MUTED_TEXT),
                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                ));

                // Row 1: PAUSE/PLAY (gold primary; text updated in-place!)
                dock.spawn((
                    Button,
                    PlaybackButton::TogglePause,
                    Node {
                        width: Val::Px(220.0),
                        height: Val::Px(46.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(BRASS),
                    BorderColor::all(PARCHMENT_TEXT),
                ))
                .with_children(|b| {
                    b.spawn((
                        PlaybackPauseBtnText,
                        Text::new(if pb.playing { "PAUSE" } else { "PLAY" }),
                        fonts.font(&fonts.serif_bold, 20.0),
                        TextColor(DARK_INK),
                        TextLayout::new_with_linebreak(LineBreak::NoWrap),
                    ));
                });

                // Row 2: STEP | 1×/2×/4× | SKIP
                dock.spawn(Node {
                    width: Val::Px(220.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    spawn_small_dock_btn(row, fonts, "STEP", PlaybackButton::Step, 68.0, false);
                    let spd = format!("{}×", pb.speed as u32);
                    spawn_small_dock_btn(row, fonts, &spd, PlaybackButton::CycleSpeed, 68.0, true);
                    spawn_small_dock_btn(row, fonts, "SKIP", PlaybackButton::Skip, 72.0, false);
                });
            }
        });
}

fn spawn_small_dock_btn(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    action: PlaybackButton,
    width: f32,
    is_speed: bool,
) {
    parent
        .spawn((
            Button,
            action,
            Node {
                width: Val::Px(width),
                height: Val::Px(34.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(BRASS),
        ))
        .with_children(|b| {
            let mut txt = b.spawn((
                Text::new(label.to_string()),
                fonts.font(&fonts.serif_bold, 13.0),
                TextColor(PARCHMENT_TEXT),
                TextLayout::new_with_linebreak(LineBreak::NoWrap),
            ));
            if is_speed {
                txt.insert(PlaybackSpeedBtnText);
            }
        });
}

// ---------------------------------------------------------------------------
// Per-Frame Playback Systems (In-Place HUD/Dock Sync + Lightweight Stage Sync)
// ---------------------------------------------------------------------------

pub fn handle_playback_input(
    keys: Res<ButtonInput<KeyCode>>,
    btns: Query<(&Interaction, &PlaybackButton), Changed<Interaction>>,
    mut session: ResMut<OutworldSession>,
    mut actions: MessageWriter<OutworldAction>,
) {
    if session.screen != OutworldScreen::BattlePlayback {
        return;
    }

    if keys.just_pressed(KeyCode::Space)
        && session.zoomed_card.is_none()
        && let Some(pb) = session.playback.as_mut()
    {
        if pb.finished {
            actions.write(OutworldAction::ContinueAfterFight);
            return;
        }
        pb.playing = !pb.playing;
        pb.step_mode = false;
    }

    for (inter, btn) in &btns {
        if *inter != Interaction::Pressed {
            continue;
        }
        let Some(pb) = session.playback.as_mut() else {
            continue;
        };
        match *btn {
            PlaybackButton::TogglePause => {
                pb.playing = !pb.playing;
                pb.step_mode = false;
            }
            PlaybackButton::Step => {
                pb.step_once();
            }
            PlaybackButton::CycleSpeed => {
                pb.cycle_speed();
            }
            PlaybackButton::Skip => {
                pb.skip_to_end();
            }
            PlaybackButton::Replay => {
                pb.reset_to_start();
            }
        }
    }
}

pub fn tick_battle_playback(time: Res<Time>, mut session: ResMut<OutworldSession>) {
    if session.screen != OutworldScreen::BattlePlayback {
        return;
    }
    if session.zoomed_card.is_some() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let mut need_full_rebuild = false;
    if let Some(pb) = session.playback.as_mut() {
        pb.tick(dt);
        if pb.finish_transition {
            pb.finish_transition = false;
            // Full rebuild ONLY once on combat end / replay start so Bottom Tray reveals loot cleanly!
            need_full_rebuild = true;
        }
    }
    if need_full_rebuild {
        session.dirty = true;
    }
}

/// Syncs ONLY `PlaybackStageRoot` on beat lands AND updates Top HUD / Dock labels in-place!
/// Top HUD, Bottom Tray, and Playback Dock NEVER despawn/respawn during combat!
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync_playback_stage_and_hud(
    mut commands: Commands,
    mut session: ResMut<OutworldSession>,
    fonts: Res<CardFonts>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<OutworldCardTextureCache>,
    stage_root_q: Query<Entity, With<PlaybackStageRoot>>,
    mut hud_hp_bar_q: Query<&mut Node, With<LiveHudHpBarFill>>,
    mut hud_hp_txt_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<LiveHudHpText>,
            Without<LiveHudRoundText>,
            Without<PlaybackPauseBtnText>,
            Without<PlaybackSpeedBtnText>,
            Without<PlaybackDockStatusText>,
        ),
    >,
    mut hud_round_q: Query<
        &mut Text,
        (
            With<LiveHudRoundText>,
            Without<LiveHudHpText>,
            Without<PlaybackPauseBtnText>,
            Without<PlaybackSpeedBtnText>,
            Without<PlaybackDockStatusText>,
        ),
    >,
    mut pause_txt_q: Query<
        &mut Text,
        (
            With<PlaybackPauseBtnText>,
            Without<LiveHudHpText>,
            Without<LiveHudRoundText>,
            Without<PlaybackSpeedBtnText>,
            Without<PlaybackDockStatusText>,
        ),
    >,
    mut speed_txt_q: Query<
        &mut Text,
        (
            With<PlaybackSpeedBtnText>,
            Without<LiveHudHpText>,
            Without<LiveHudRoundText>,
            Without<PlaybackPauseBtnText>,
            Without<PlaybackDockStatusText>,
        ),
    >,
    mut dock_status_q: Query<
        &mut Text,
        (
            With<PlaybackDockStatusText>,
            Without<LiveHudHpText>,
            Without<LiveHudRoundText>,
            Without<PlaybackPauseBtnText>,
            Without<PlaybackSpeedBtnText>,
        ),
    >,
) {
    if session.screen != OutworldScreen::BattlePlayback {
        return;
    }
    let Some((hp, round, playing, speed, dirty)) = session.playback.as_ref().map(|pb| {
        (
            pb.table.battle_hp[0].clamp(0, MAX_EXPEDITION_HP),
            pb.table.round.max(1),
            pb.playing,
            pb.speed,
            pb.stage_dirty,
        )
    }) else {
        return;
    };

    // In-place Top HUD & Dock updates (zero entity churn!).
    let hp_pct = (hp as f32 / MAX_EXPEDITION_HP as f32) * 100.0;
    for mut node in &mut hud_hp_bar_q {
        let w = Val::Percent(hp_pct);
        if node.width != w {
            node.width = w;
        }
    }
    for (mut txt, mut col) in &mut hud_hp_txt_q {
        let target = format!("{hp} / {MAX_EXPEDITION_HP}");
        if txt.0 != target {
            txt.0 = target;
            col.0 = if hp <= 6 { CRIMSON_ACCENT } else { PARCHMENT_TEXT };
        }
    }
    for mut txt in &mut hud_round_q {
        let target = format!("ROUND  {round}");
        if txt.0 != target {
            txt.0 = target;
        }
    }
    for mut txt in &mut pause_txt_q {
        let target = if playing { "PAUSE" } else { "PLAY" };
        if txt.0 != target {
            txt.0 = target.to_string();
        }
    }
    for mut txt in &mut speed_txt_q {
        let target = format!("{}×", speed as u32);
        if txt.0 != target {
            txt.0 = target;
        }
    }
    for mut txt in &mut dock_status_q {
        let target = if playing {
            "Live Combat · Space to Pause"
        } else {
            "Paused · Step or Resume"
        };
        if txt.0 != target {
            txt.0 = target.to_string();
        }
    }

    if !dirty {
        return;
    }
    if let Some(pb) = session.playback.as_mut() {
        pb.stage_dirty = false;
    }
    let Ok(stage_root) = stage_root_q.single() else {
        return;
    };
    commands.entity(stage_root).despawn_related::<Children>();
    commands.entity(stage_root).with_children(|stage| {
        populate_playback_stage(stage, &session, &fonts, &art, &mut images, &mut cache);
    });
}

/// Smoothly animates live card positions (lunges, recoil shakes, hit flashes, golden idea pulses,
/// and summon scale pops) and redraws only the lightweight FX layer (lances, rings, floating chips).
#[allow(clippy::too_many_arguments)]
pub fn animate_battle_playback_fx(
    mut commands: Commands,
    mut session: ResMut<OutworldSession>,
    fonts: Res<CardFonts>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<OutworldCardTextureCache>,
    mut unit_cards: Query<(
        &PlaybackUnitCardNode,
        &mut Node,
        &mut BorderColor,
        Option<&Children>,
    )>,
    mut img_q: Query<&mut ImageNode>,
    mut open_labels_q: Query<(&PlaybackOpenLaneLabel, &mut Visibility)>,
    fx_root_q: Query<Entity, With<PlaybackFxRoot>>,
) {
    if session.screen != OutworldScreen::BattlePlayback {
        return;
    }
    let Some(pb) = session.playback.as_mut() else {
        return;
    };
    let anim_t = pb.anim_time;

    // 1. Update animated unit positions (using shared `pb.anim_time` so Pause freezes recoil smoothly!).
    let mut live_positions: HashMap<UnitId, Vec2> = HashMap::new();
    for (card_tag, mut node, mut border, children) in &mut unit_cards {
        let fx = pb.unit_fx.get(&card_tag.unit_id);
        let mut ox = 0.0;
        let mut oy = 0.0;
        let mut flash = 0.0;
        let mut pulse = 0.0;

        if let Some(fx) = fx {
            if let Some(l) = fx.lunge {
                let k = (l.t / l.dur).clamp(0.0, 1.0);
                let arc = if k < 0.38 {
                    let u = k / 0.38;
                    u * u * (3.0 - 2.0 * u)
                } else {
                    let u = (k - 0.38) / 0.62;
                    1.0 - u * u * (3.0 - 2.0 * u)
                };
                ox += l.delta.x * arc;
                oy += l.delta.y * arc;
            }
            if fx.shake > 0.01 {
                ox += (anim_t * 64.0).sin() * 9.0 * fx.shake;
                oy += (anim_t * 48.0).cos() * 4.0 * fx.shake;
            }
            if fx.spawn_pop > 0.01 {
                oy -= fx.spawn_pop * 26.0;
            }
            flash = fx.flash;
            pulse = fx.pulse;
        }

        let cur_left = card_tag.base_left + ox;
        let cur_top = card_tag.base_top + oy;
        live_positions.insert(card_tag.unit_id, Vec2::new(cur_left, cur_top));

        node.left = Val::Px(cur_left);
        node.top = Val::Px(cur_top);

        if pulse > 0.08 {
            node.border = UiRect::all(Val::Px(3.0));
            *border = BorderColor::all(Color::srgba(0.96, 0.80, 0.42, pulse.clamp(0.2, 1.0)));
        } else if flash > 0.08 {
            node.border = UiRect::all(Val::Px(3.0));
            *border = BorderColor::all(Color::srgba(0.98, 0.34, 0.25, flash.clamp(0.2, 1.0)));
        } else {
            node.border = UiRect::all(Val::Px(0.0));
            *border = BorderColor::all(Color::NONE);
        }

        if let Some(kids) = children
            && let Some(&img_ent) = kids.first()
            && let Ok(mut img) = img_q.get_mut(img_ent)
        {
            if flash > 0.05 {
                img.color = Color::srgb(1.0, 1.0 - flash * 0.48, 1.0 - flash * 0.52);
            } else {
                let is_front = pb
                    .table
                    .place_of(card_tag.unit_id)
                    .is_some_and(|(_, _, depth)| depth == 0);
                img.color = if is_front {
                    Color::WHITE
                } else {
                    Color::srgb(0.75, 0.75, 0.78)
                };
            }
        }
    }

    // 2. Dynamically hide/show open-lane labels as face-strike lances & chips expire (zero stage rebuild!).
    for (lbl, mut vis) in &mut open_labels_q {
        let fa = face_anchor(lbl.side, lbl.lane);
        let covered = pb
            .lances
            .iter()
            .any(|l| l.face_lane == Some((lbl.side, lbl.lane)))
            || pb
                .chips
                .iter()
                .any(|c| (c.pos.x - fa.x).abs() < 12.0 && (c.pos.y - fa.y).abs() < 24.0);
        *vis = if covered {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }

    // 3. Only rebuild the lightweight FX root when FX actually changed (ZERO churn while paused or idle!).
    if !pb.fx_dirty {
        return;
    }
    pb.fx_dirty = false;

    let Ok(fx_root) = fx_root_q.single() else {
        return;
    };
    commands.entity(fx_root).despawn_related::<Children>();

    if pb.lances.is_empty() && pb.chips.is_empty() && pb.dying_ghosts.is_empty() {
        return;
    }

    let defs = &session.defs;
    let pb = session.playback.as_ref().expect("checked");
    commands.entity(fx_root).with_children(|fx| {
        for g in &pb.dying_ghosts {
            if let Some(def) = find_def_or_token(defs, &g.name) {
                let tex = cache.get_or_render_live(
                    &art,
                    &mut images,
                    &def,
                    g.style,
                    (g.pwr, 0),
                    false,
                    None,
                );
                let shrink = (1.0 - g.alpha) * 14.0;
                fx.spawn((
                    ImageNode {
                        image: tex,
                        color: Color::srgba(0.95, 0.42, 0.36, g.alpha.clamp(0.0, 0.92)),
                        ..default()
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(g.left + shrink * 0.5),
                        top: Val::Px(g.top + shrink * 0.5),
                        width: Val::Px((CARD_BOARD_W - 3.0 - shrink).max(20.0)),
                        height: Val::Px((CARD_BOARD_H - 3.0 - shrink).max(20.0)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            }
        }

        for lance in &pb.lances {
            let k = (lance.t / lance.dur).clamp(0.0, 1.0);
            let alpha = (1.0 - k * k).clamp(0.0, 1.0);
            // Attach lance origin directly to the attacker's LIVE animated front border (clearing any enemy
            // lane aura pills cleanly so `◈ THORNS 2→1` is NEVER crossed by a downward lance stem!).
            let from = lance
                .attacker_id
                .and_then(|id| live_positions.get(&id).map(|p| (id, *p)))
                .map_or(lance.from, |(id, pos)| {
                    let cx = pos.x + (CARD_BOARD_W - 3.0) * 0.5;
                    let cy = match lance.attacker_side {
                        Side::You => pos.y + 2.0,
                        Side::Enemy => {
                            let aura_count = pb
                                .table
                                .place_of(id)
                                .map_or(0, |(s, l, _)| {
                                    pb.table.auras(AuraScope::Lane { side: s, lane: l }).len()
                                });
                            let base_edge = pos.y + CARD_BOARD_H - 5.0;
                            if aura_count > 0 {
                                let rows = aura_count.div_ceil(2) as f32;
                                base_edge.max(ENEMY_CARD_TOP + CARD_BOARD_H + 10.0 + rows * 26.0)
                            } else {
                                base_edge
                            }
                        }
                    };
                    Vec2::new(cx, cy)
                });
            let to = lance
                .target_id
                .and_then(|id| live_positions.get(&id))
                .map_or(lance.to, |pos| {
                    let cx = pos.x + (CARD_BOARD_W - 3.0) * 0.5;
                    let cy = match lance.attacker_side {
                        Side::You => pos.y + CARD_BOARD_H - 36.0,
                        Side::Enemy => pos.y + 36.0,
                    };
                    Vec2::new(cx, cy)
                });
            let diff = to - from;
            let len = diff.length().max(1.0);
            let angle = diff.y.atan2(diff.x);
            let mid = (from + to) * 0.5;
            let col = if lance.blocked {
                Color::srgba(0.94, 0.78, 0.42, alpha)
            } else if lance.face {
                Color::srgba(0.98, 0.38, 0.24, alpha)
            } else {
                Color::srgba(0.98, 0.52, 0.24, alpha)
            };
            let thickness = if lance.face { 7.0 } else { 5.5 };

            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(mid.x - len * 0.5),
                    top: Val::Px(mid.y - thickness * 0.5),
                    width: Val::Px(len),
                    height: Val::Px(thickness),
                    border_radius: BorderRadius::all(Val::Px(thickness * 0.5)),
                    ..default()
                },
                BackgroundColor(col),
                UiTransform::from_rotation(Rot2::radians(angle)),
                Pickable::IGNORE,
            ));

            let ring_sz = 34.0 + k * 54.0;
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(to.x - ring_sz * 0.5),
                    top: Val::Px(to.y - ring_sz * 0.5),
                    width: Val::Px(ring_sz),
                    height: Val::Px(ring_sz),
                    border: UiRect::all(Val::Px(if lance.blocked { 3.5 } else { 2.5 })),
                    border_radius: BorderRadius::all(Val::Percent(50.0)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(col),
                Pickable::IGNORE,
            ));
        }

        for chip in &pb.chips {
            let k = (chip.t / chip.dur).clamp(0.0, 1.0);
            let rise = k * 34.0;
            let alpha = if k < 0.7 {
                1.0
            } else {
                (1.0 - (k - 0.7) / 0.3).clamp(0.0, 1.0)
            };
            let est_w = (chip.text.chars().count() as f32 * 9.5 + 24.0).clamp(64.0, 220.0);
            let chip_top = (chip.pos.y - rise - 15.0).max(8.0);
            fx.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(chip.pos.x - est_w * 0.5),
                    top: Val::Px(chip_top),
                    width: Val::Px(est_w),
                    height: Val::Px(30.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(15.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.03, 0.04, 0.96 * alpha)),
                BorderColor::all(chip.color.with_alpha(alpha)),
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                c.spawn(text_node(
                    chip.text.clone(),
                    fonts.font(&fonts.serif_bold, 15.0),
                    chip.color.with_alpha(alpha),
                ));
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Unit Tests (Pre-Fight Snapshot, True Pause, Single-Beat Step, Skip & Replay)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::starter_cards;
    use crate::outworld::{NodeKind, OutworldState, StackEdge, encounter_enemy_hp};

    fn make_playback() -> (OutworldState, BattlePlayback) {
        let defs = starter_cards();
        let mut st = OutworldState::new(0xA2E4_0036);
        st.depart().unwrap();
        let node_id = st
            .expedition
            .as_ref()
            .unwrap()
            .reachable_nodes()
            .into_iter()
            .find(|&id| {
                matches!(
                    st.expedition.as_ref().unwrap().map.node(id).unwrap().kind,
                    NodeKind::Skirmish { .. }
                )
            })
            .unwrap();
        st.choose_node(node_id).unwrap();
        st.place_from_hand(1, 0, StackEdge::Above, &defs).unwrap();
        st.place_from_hand(3, 2, StackEdge::Above, &defs).unwrap();

        let exp = st.expedition.as_ref().unwrap();
        let pre_board = exp.board.clone();
        let pre_hand = exp.hand.clone();
        let pre_belt = exp.aura_belt.clone();
        let pre_ink = st.ink;
        let node = exp.current_map_node().unwrap();
        let enemy_hp = encounter_enemy_hp(&node.kind);
        let enc = node.kind.encounter().cloned();

        let report = st.fight_current_node(&defs).unwrap();
        let pb = BattlePlayback::start(
            report,
            enemy_hp,
            false,
            pre_board,
            pre_hand,
            pre_belt,
            pre_ink,
            enc,
        );
        (st, pb)
    }

    #[test]
    fn playback_snapshots_pre_fight_hand_without_spoiling_loot() {
        let (st, pb) = make_playback();
        let live_hand_count = st
            .expedition
            .as_ref()
            .unwrap()
            .hand
            .iter()
            .filter(|s| s.is_some())
            .count();
        let pre_hand_count = pb.pre_hand.iter().filter(|s| s.is_some()).count();
        if !pb.report.loot_added.is_empty() {
            assert_eq!(
                pre_hand_count + pb.report.loot_added.len(),
                live_hand_count,
                "pre_hand snapshot must exclude loot added by fight_current_node until playback ends"
            );
        }
        assert!(!pb.finished);
        assert!(pb.next_beat == 0);
    }

    #[test]
    fn pause_freezes_beats_and_fx_and_step_advances_single_beat() {
        let (_st, mut pb) = make_playback();
        pb.playing = false;
        pb.tick(1.0);
        assert_eq!(pb.next_beat, 0, "paused playback must not advance beats");
        assert!(pb.in_flight.is_none());

        // Step once launches exactly beat 0 in step_mode, then settles and holds cleanly.
        pb.step_once();
        assert_eq!(pb.next_beat, 1);
        assert!(pb.step_mode);
        pb.tick(0.20);
        assert!(pb.in_flight.is_some());
        pb.tick(0.50);
        assert!(pb.in_flight.is_none());
        assert!(!pb.step_mode, "step_mode must hold after settling one beat");
        pb.tick(2.0);
        assert_eq!(pb.next_beat, 1, "must remain frozen after single step");
    }

    #[test]
    fn skip_to_end_and_replay_reset_cleanly() {
        let (_st, mut pb) = make_playback();
        pb.skip_to_end();
        assert!(pb.finished);
        assert_eq!(pb.next_beat, pb.beats.len());
        assert_eq!(pb.table.battle_hp[0], pb.report.hp_after);
        assert_eq!(pb.table.battle_hp[1], pb.report.enemy_hp_after);

        pb.reset_to_start();
        assert!(!pb.finished);
        assert!(pb.finish_transition);
        assert_eq!(pb.next_beat, 0);
        assert_eq!(pb.table.battle_hp[0], pb.report.hp_before);
        assert_eq!(pb.table.battle_hp[1], pb.enemy_max_hp);
    }

    #[test]
    fn step_once_mid_flight_settles_current_beat_without_launching_second_beat() {
        let (_st, mut pb) = make_playback();
        pb.playing = false;
        // Launch beat 0, then advance slightly (not yet landed).
        pb.step_once();
        assert_eq!(pb.next_beat, 1);
        pb.tick(0.04);
        assert!(pb.in_flight.is_some_and(|f| !f.landed));

        // Pressing Step again mid-flight must land ONLY beat 0 and NOT launch beat 1 on the same click!
        pb.step_once();
        assert_eq!(pb.next_beat, 1, "mid-flight Step must not skip ahead to beat 1");
        assert!(pb.in_flight.is_some_and(|f| f.landed));
        let paused_anim_t = pb.anim_time;
        pb.playing = false;
        pb.step_mode = false;
        pb.tick(1.5);
        assert_eq!(pb.anim_time, paused_anim_t, "Pause must freeze shared anim_time clock");
    }

    #[test]
    fn prevented_distinguishes_shield_vs_armor_chips_and_lances() {
        use crate::battle::{OutworldBattleSetup, StackedTeam, fight_pure_with_setup};
        let defs = starter_cards();
        let captain = defs.iter().find(|d| d.name == "Captain").unwrap();
        let knight = defs.iter().find(|d| d.name == "Knight").unwrap();
        let berserker = defs.iter().find(|d| d.name == "Berserker").unwrap();

        // 1. Captain Armor reduces Berserker's strike (never falsely labeled SHIELD!).
        let mut you_team: StackedTeam = std::array::from_fn(|_| Vec::new());
        let mut enemy_team: StackedTeam = std::array::from_fn(|_| Vec::new());
        you_team[0].push(captain.unit_spec());
        enemy_team[0].push(berserker.unit_spec());
        let battle_armor = fight_pure_with_setup(
            &you_team,
            &enemy_team,
            OutworldBattleSetup {
                battle_hp: [10, 10],
                ..OutworldBattleSetup::default()
            },
        );
        let report_armor = FightReport {
            depth: 1,
            node_id: 0,
            encounter_name: "Armor Test".to_string(),
            outcome: battle_armor.outcome,
            rounds: battle_armor.rounds,
            hp_before: 10,
            hp_after: battle_armor.battle_hp[0].max(0),
            enemy_hp_after: battle_armor.battle_hp[1].max(0),
            survivors: Vec::new(),
            survivor_cards: Vec::new(),
            destroyed: Vec::new(),
            newly_true: Vec::new(),
            loot_added: Vec::new(),
            loot_overflow: Vec::new(),
            bonus_ink: 0,
            bonus_aura: None,
            auras_burned: 0,
            wiped: false,
            safe_slot_rescued: None,
            battle: battle_armor,
        };
        let mut pb_armor = BattlePlayback::start(
            report_armor,
            10,
            false,
            Default::default(),
            Default::default(),
            Vec::new(),
            0,
            None,
        );
        let mut saw_armor_chip = false;
        let mut saw_false_shield = false;
        for b in 0..pb_armor.beats.len() {
            pb_armor.lances.clear();
            pb_armor.chips.clear();
            pb_armor.land_beat(b);
            if pb_armor.chips.iter().any(|c| c.text.contains("ARMOR")) {
                assert_eq!(
                    pb_armor.chips.len(),
                    1,
                    "Armor hit must emit ONE combined chip (no overlapping second `-N` chip!), got {:?}",
                    pb_armor.chips.iter().map(|c| &c.text).collect::<Vec<_>>()
                );
                saw_armor_chip = true;
            }
            if pb_armor
                .chips
                .iter()
                .any(|c| c.text.contains("SHIELD") || c.text == "BLOCKED")
                || pb_armor.lances.iter().any(|l| l.blocked)
            {
                saw_false_shield = true;
            }
        }
        assert!(saw_armor_chip, "Armor reduction must emit ARMOR chip");
        assert!(
            !saw_false_shield,
            "Armor reduction must NEVER emit SHIELD/BLOCKED feedback"
        );

        // 2. Knight Shield absorbs Berserker's strike with brass blocked lance & BLOCKED chip.
        let mut you_shield: StackedTeam = std::array::from_fn(|_| Vec::new());
        you_shield[0].push(knight.unit_spec());
        let battle_shield = fight_pure_with_setup(
            &you_shield,
            &enemy_team,
            OutworldBattleSetup {
                battle_hp: [10, 10],
                ..OutworldBattleSetup::default()
            },
        );
        let report_shield = FightReport {
            depth: 1,
            node_id: 0,
            encounter_name: "Shield Test".to_string(),
            outcome: battle_shield.outcome,
            rounds: battle_shield.rounds,
            hp_before: 10,
            hp_after: battle_shield.battle_hp[0].max(0),
            enemy_hp_after: battle_shield.battle_hp[1].max(0),
            survivors: Vec::new(),
            survivor_cards: Vec::new(),
            destroyed: Vec::new(),
            newly_true: Vec::new(),
            loot_added: Vec::new(),
            loot_overflow: Vec::new(),
            bonus_ink: 0,
            bonus_aura: None,
            auras_burned: 0,
            wiped: false,
            safe_slot_rescued: None,
            battle: battle_shield,
        };
        let mut pb_shield = BattlePlayback::start(
            report_shield,
            10,
            false,
            Default::default(),
            Default::default(),
            Vec::new(),
            0,
            None,
        );
        let mut saw_shield_block = false;
        for b in 0..pb_shield.beats.len() {
            pb_shield.lances.clear();
            pb_shield.chips.clear();
            pb_shield.land_beat(b);
            if pb_shield.chips.iter().any(|c| c.text == "BLOCKED")
                && pb_shield.lances.iter().any(|l| l.blocked)
            {
                saw_shield_block = true;
            }
        }
        assert!(
            saw_shield_block,
            "Shield absorb must emit brass blocked lance and BLOCKED chip"
        );
    }

    #[test]
    fn per_strike_prevention_isolation_with_two_strikes_in_one_beat() {
        use crate::battle::{Battle, Outcome, UnitRef};
        // Synthetic single beat containing TWO strikes:
        // - Strike 1 hits You lane 0 (covered by Shield -> blocked!)
        // - Strike 2 hits You lane 2 (unshielded -> NOT marked blocked!)
        let attacker_a = UnitRef {
            id: UnitId(1),
            side: Side::Enemy,
            lane: 0,
            name: "Druid".to_string(),
        };
        let target_a = UnitRef {
            id: UnitId(2),
            side: Side::You,
            lane: 0,
            name: "Knight".to_string(),
        };
        let attacker_b = UnitRef {
            id: UnitId(3),
            side: Side::Enemy,
            lane: 2,
            name: "Archer".to_string(),
        };
        let target_b = UnitRef {
            id: UnitId(4),
            side: Side::You,
            lane: 2,
            name: "Squire".to_string(),
        };
        let events = vec![
            BattleEvent::RoundStart {
                round: 1,
                first: Side::Enemy,
            },
            BattleEvent::Strike {
                attacker: attacker_a,
                target: target_a.clone(),
                damage: 2,
            },
            BattleEvent::Prevented {
                scope: AuraScope::Lane {
                    side: Side::You,
                    lane: 0,
                },
                aura: "Shield".to_string(),
                prevented: 2,
            },
            BattleEvent::Damaged {
                unit: target_a,
                amount: 0,
                cause: Cause::Strike,
                hp_before: 3,
                hp_after: 3,
            },
            BattleEvent::Strike {
                attacker: attacker_b,
                target: target_b.clone(),
                damage: 2,
            },
            BattleEvent::Damaged {
                unit: target_b,
                amount: 2,
                cause: Cause::Strike,
                hp_before: 2,
                hp_after: 0,
            },
        ];
        let report = FightReport {
            depth: 1,
            node_id: 0,
            encounter_name: "Two-Strike Test".to_string(),
            outcome: Outcome::Victory,
            rounds: 1,
            hp_before: 10,
            hp_after: 10,
            enemy_hp_after: 0,
            survivors: Vec::new(),
            survivor_cards: Vec::new(),
            destroyed: Vec::new(),
            newly_true: Vec::new(),
            loot_added: Vec::new(),
            loot_overflow: Vec::new(),
            bonus_ink: 0,
            bonus_aura: None,
            auras_burned: 0,
            wiped: false,
            safe_slot_rescued: None,
            battle: Battle {
                events,
                outcome: Outcome::Victory,
                rounds: 1,
                battle_hp: [10, 0],
            },
        };
        let mut pb = BattlePlayback::start(
            report,
            10,
            false,
            Default::default(),
            Default::default(),
            Vec::new(),
            0,
            None,
        );
        // Force a single beat covering both strikes (`events[1..6]`) to verify per-strike isolation.
        pb.beats = vec![Beat {
            range: 1..6,
            kind: BeatKind::Strike,
        }];
        pb.land_beat(0);
        assert_eq!(pb.lances.len(), 2);
        assert!(pb.lances[0].blocked, "first strike onto Shield lane must be blocked");
        assert!(!pb.lances[1].blocked, "second strike onto unshielded lane must NOT be blocked");
    }

    #[test]
    fn find_def_or_token_resolves_true_star_prefixed_names() {
        let defs = starter_cards();
        let true_dw = find_def_or_token(&defs, "★ Dual Wielder")
            .expect("★ True unit name must resolve to its base CardDef for live rendering & zoom");
        assert_eq!(true_dw.name, "Dual Wielder");
        let true_berserker = find_def_or_token(&defs, "★ Berserker")
            .expect("★ Berserker must resolve to Berserker CardDef");
        assert_eq!(true_berserker.name, "Berserker");
        let token = find_def_or_token(&defs, "Skeleton")
            .expect("summoned token name must still resolve");
        assert_eq!(token.name, "Skeleton");
    }

    #[test]
    fn copied_idea_uses_true_and_legendary_source_rules() {
        use crate::battle::{Battle, BattleEvent, Outcome, UnitRef};
        use crate::outworld::{FightReport, Rarity};
        let defs = starter_cards();
        let reaper_ref = UnitRef {
            id: UnitId(10),
            side: Side::Enemy,
            lane: 2,
            name: "★ Reaper".to_string(),
        };
        let knight_ref = UnitRef {
            id: UnitId(11),
            side: Side::Enemy,
            lane: 0,
            name: "★ Knight".to_string(),
        };
        let events = vec![
            BattleEvent::Placed {
                unit: reaper_ref.clone(),
                pwr: 3,
                hp: 7,
            },
            BattleEvent::Placed {
                unit: knight_ref.clone(),
                pwr: 3,
                hp: 5,
            },
        ];
        let report = FightReport {
            depth: 10,
            node_id: 0,
            encounter_name: "Copied Idea Test".to_string(),
            outcome: Outcome::Victory,
            rounds: 1,
            hp_before: 20,
            hp_after: 20,
            enemy_hp_after: 0,
            survivors: Vec::new(),
            survivor_cards: Vec::new(),
            destroyed: Vec::new(),
            newly_true: Vec::new(),
            loot_added: Vec::new(),
            loot_overflow: Vec::new(),
            bonus_ink: 0,
            bonus_aura: None,
            auras_burned: 0,
            wiped: false,
            safe_slot_rescued: None,
            battle: Battle {
                events,
                outcome: Outcome::Victory,
                rounds: 1,
                battle_hp: [20, 0],
            },
        };
        let mut pb = BattlePlayback::start(
            report,
            25,
            false,
            Default::default(),
            Default::default(),
            Vec::new(),
            0,
            None,
        );
        pb.unit_styles.insert(
            UnitId(10),
            CardPrintStyle {
                rarity: Rarity::Epic,
                is_true: true,
                mark: None,
                print_seed: 0,
            },
        );
        pb.unit_styles.insert(
            UnitId(11),
            CardPrintStyle {
                rarity: Rarity::Legendary,
                is_true: true,
                mark: None,
                print_seed: 0,
            },
        );

        let skel = replay::UnitView {
            side: Side::You,
            lane: 2,
            name: "Skeleton".to_string(),
            pwr: 1,
            hp: 1,
            base_pwr: 1,
            alive: true,
            copied_from: Some("★ Reaper".to_string()),
        };
        let skel_idea =
            copied_idea_for(&defs, &pb, UnitId(99), &skel).expect("Skeleton inherits ★ Reaper");
        assert!(skel_idea.inherited);
        assert!(
            skel_idea.text.contains("+1 PWR"),
            "inherited ★ Reaper idea must include True +1 PWR rule, got: {}",
            skel_idea.text
        );

        let mimic = replay::UnitView {
            side: Side::You,
            lane: 0,
            name: "Mimic".to_string(),
            pwr: 2,
            hp: 3,
            base_pwr: 2,
            alive: true,
            copied_from: Some("★ Knight".to_string()),
        };
        let mimic_idea =
            copied_idea_for(&defs, &pb, UnitId(98), &mimic).expect("Mimic copies ★ Knight");
        assert!(!mimic_idea.inherited);
        assert!(
            mimic_idea.text.contains("×3"),
            "copied Legendary ★ Knight idea must include Legendary ×3 bump, got: {}",
            mimic_idea.text
        );
    }

    #[test]
    fn duplicate_name_copy_resolves_exact_died_unit_rarity() {
        use crate::battle::{Battle, BattleEvent, Outcome, UnitRef};
        use crate::outworld::{FightReport, Rarity};
        let defs = starter_cards();
        let epic_knight = UnitRef {
            id: UnitId(1),
            side: Side::You,
            lane: 0,
            name: "★ Knight".to_string(),
        };
        let leg_knight = UnitRef {
            id: UnitId(2),
            side: Side::You,
            lane: 1,
            name: "★ Knight".to_string(),
        };
        let apprentice = UnitRef {
            id: UnitId(3),
            side: Side::You,
            lane: 2,
            name: "Apprentice".to_string(),
        };
        // Epic ★ Knight is placed BEFORE Legendary ★ Knight, then Legendary ★ Knight dies and Apprentice copies it!
        let events = vec![
            BattleEvent::Placed {
                unit: epic_knight.clone(),
                pwr: 3,
                hp: 5,
            },
            BattleEvent::Placed {
                unit: leg_knight.clone(),
                pwr: 3,
                hp: 5,
            },
            BattleEvent::Placed {
                unit: apprentice.clone(),
                pwr: 1,
                hp: 3,
            },
            BattleEvent::RoundStart { round: 1, first: Side::You },
            BattleEvent::Died {
                unit: leg_knight.clone(),
                height: 0,
            },
            BattleEvent::IdeaCopied {
                unit: apprentice.clone(),
                from: "★ Knight".to_string(),
                lines: 1,
            },
        ];
        let report = FightReport {
            depth: 5,
            node_id: 0,
            encounter_name: "Dup Knight Test".to_string(),
            outcome: Outcome::Victory,
            rounds: 1,
            hp_before: 20,
            hp_after: 20,
            enemy_hp_after: 0,
            survivors: Vec::new(),
            survivor_cards: Vec::new(),
            destroyed: Vec::new(),
            newly_true: Vec::new(),
            loot_added: Vec::new(),
            loot_overflow: Vec::new(),
            bonus_ink: 0,
            bonus_aura: None,
            auras_burned: 0,
            wiped: false,
            safe_slot_rescued: None,
            battle: Battle {
                events,
                outcome: Outcome::Victory,
                rounds: 1,
                battle_hp: [20, 0],
            },
        };
        let mut pb = BattlePlayback::start(
            report,
            15,
            false,
            Default::default(),
            Default::default(),
            Vec::new(),
            0,
            None,
        );
        pb.unit_styles.insert(
            UnitId(1),
            CardPrintStyle {
                rarity: Rarity::Epic,
                is_true: true,
                mark: None,
                print_seed: 1,
            },
        );
        pb.unit_styles.insert(
            UnitId(2),
            CardPrintStyle {
                rarity: Rarity::Legendary,
                is_true: true,
                mark: None,
                print_seed: 2,
            },
        );
        pb.skip_to_end();
        let app_view = pb.table.units.get(&UnitId(3)).expect("Apprentice alive");
        let idea = copied_idea_for(&defs, &pb, UnitId(3), app_view)
            .expect("Apprentice copied Legendary ★ Knight");
        assert!(
            idea.text.contains("×3"),
            "must resolve exact dead Legendary ★ Knight (×3), not earlier Epic ★ Knight (×2); got: {}",
            idea.text
        );
    }
}
