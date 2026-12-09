//! Physical 3D flying-card battle playback state & beat driver (`src/tabletop/battle_anim.rs`).
//!
//! Wraps the pure-Rust `replay::Table` and `replay::beats` so the exact 3D cards sitting on the
//! walnut table lift off, wind up, fly across the midline to collide with defenders (or slam the
//! opposing HP banner on open lanes), pulse/update 3D Aura cards, shatter dying units, slide
//! buried units forward, and spawn summoned Token 3D cards.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    battle::{AuraScope, BattleEvent, Outcome, Side, UnitId},
    cards::{AuraId, CardDef, aura_named},
    layout::LANES,
    outworld::{
        AuraPlacement, CardInstanceId, CardMark, EncounterBoard, FightReport, OutworldState,
        Rarity,
    },
    replay::{self, Beat, BeatKind, Table},
};

pub const ENEMY_CARD_ID_BASE: CardInstanceId = u64::MAX - 10_000;
pub const ENEMY_AURA_ID_BASE: CardInstanceId = u64::MAX - 8_000;
pub const BATTLE_SUMMON_ID_BASE: CardInstanceId = u64::MAX - 6_000;
pub const BATTLE_AURA_ID_BASE: CardInstanceId = u64::MAX - 4_000;

/// Metadata for a live unit during combat playback so its 3D card texture can re-bake live PWR/HP.
#[derive(Debug, Clone)]
pub struct BattleUnitVisual {
    pub instance_id: CardInstanceId,
    pub card_id: String,
    pub rarity: Rarity,
    pub is_true: bool,
    pub mark: Option<CardMark>,
    pub pwr: i32,
    pub hp: i32,
    pub base_pwr: i32,
    pub copied_from: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ActiveStrikeAnim {
    pub attacker_card_id: CardInstanceId,
    pub attacker_side: Side,
    pub target_pos: Vec2,
    pub is_face: bool,
}

#[derive(Debug, Clone)]
pub struct FloatingPopup {
    pub text: String,
    pub pos: Vec2,
    pub color: Color,
    pub age: f32,
    pub lifetime: f32,
}

#[derive(Debug, Clone)]
pub struct BattlePlayback {
    pub report: FightReport,
    pub beats: Vec<Beat>,
    pub table: Table,
    pub enemy_max_hp: i32,
    /// Brief dramatic face-up flip for Hidden Shadow enemy cards before Beat 0 starts.
    pub shadow_reveal_t: f32,
    pub beat_idx: usize,
    pub beat_t: f32,
    pub beat_applied: bool,
    pub settle_t: f32,
    pub finished: bool,
    pub unit_visuals: HashMap<UnitId, BattleUnitVisual>,
    pub aura_card_ids: HashMap<(AuraScope, String), CardInstanceId>,
    pub next_synth_aura_seq: u64,
    pub active_strike: Option<ActiveStrikeAnim>,
    pub active_trigger_card: Option<CardInstanceId>,
    pub hit_flashes: HashMap<CardInstanceId, f32>,
    pub aura_pulses: HashMap<CardInstanceId, f32>,
    pub recoil_offsets: HashMap<CardInstanceId, Vec2>,
    pub popups: Vec<FloatingPopup>,
    pub banner_text: String,
    /// Post-battle `OutworldState` already computed by `fight_tabletop_node`; committed to the
    /// live session once playback finishes (or is skipped) so cards stay intact during playback.
    pub committed_state: OutworldState,
}

impl BattlePlayback {
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        pre_fight_state: &OutworldState,
        post_fight_state: OutworldState,
        report: FightReport,
        encounter: &EncounterBoard,
        enemy_max_hp: i32,
        was_shadow: bool,
        enemy_unit_ids: &[[Vec<CardInstanceId>; 1]; 0],
        _defs: &[CardDef],
    ) -> Self {
        let _ = enemy_unit_ids;
        let mut table = Table::new(&report.battle.events);
        table.battle_hp = [report.hp_before, enemy_max_hp];

        let mut unit_visuals: HashMap<UnitId, BattleUnitVisual> = HashMap::new();
        let mut aura_card_ids: HashMap<(AuraScope, String), CardInstanceId> = HashMap::new();

        // Map placed Side::You UnitIds -> exact pre-fight Board CardInstanceIds & metadata!
        let mut you_lane_cursor = [0usize; LANES];
        let mut enemy_lane_cursor = [0usize; LANES];
        let mut enemy_seq = 0u64;

        let exp = pre_fight_state.expedition.as_ref();

        for ev in &report.battle.events[..replay::setup_len(&report.battle.events)] {
            if let BattleEvent::Placed { unit, pwr, hp } = ev {
                match unit.side {
                    Side::You => {
                        let idx = you_lane_cursor[unit.lane];
                        you_lane_cursor[unit.lane] += 1;
                        if let Some(card) = exp.and_then(|e| e.board[unit.lane].get(idx)) {
                            unit_visuals.insert(
                                unit.id,
                                BattleUnitVisual {
                                    instance_id: card.id,
                                    card_id: card.card_id.clone(),
                                    rarity: card.rarity,
                                    is_true: card.is_true,
                                    mark: card.mark,
                                    pwr: *pwr,
                                    hp: *hp,
                                    base_pwr: *pwr,
                                    copied_from: card
                                        .battle_token
                                        .as_ref()
                                        .and_then(|t| t.inherited_from.clone()),
                                },
                            );
                        }
                    }
                    Side::Enemy => {
                        let idx = enemy_lane_cursor[unit.lane];
                        enemy_lane_cursor[unit.lane] += 1;
                        let synth_id = enemy_unit_instance_id(unit.lane, idx);
                        enemy_seq += 1;
                        let eu = encounter.lanes[unit.lane].get(idx);
                        unit_visuals.insert(
                            unit.id,
                            BattleUnitVisual {
                                instance_id: synth_id,
                                card_id: eu
                                    .map(|u| u.card_id.clone())
                                    .unwrap_or_else(|| unit.name.clone()),
                                rarity: eu.map(|u| u.rarity).unwrap_or(Rarity::Common),
                                is_true: eu.is_some_and(|u| u.is_true),
                                mark: eu.and_then(|u| u.mark),
                                pwr: *pwr,
                                hp: *hp,
                                base_pwr: *pwr,
                                copied_from: None,
                            },
                        );
                    }
                }
            }
        }
        let _ = enemy_seq;

        // Pre-map initial player ArmedAuras and initial enemy EncounterAuras onto their exact card IDs!
        let mut initial_aura_events = 0usize;
        if let Some(e) = exp {
            for armed in &e.armed_auras {
                let scope = match armed.placement {
                    AuraPlacement::Lane(l) => {
                        let side = if armed.aura.aura == AuraId::Hex {
                            Side::Enemy
                        } else {
                            Side::You
                        };
                        AuraScope::Lane { side, lane: l }
                    }
                    AuraPlacement::Team => AuraScope::Team { side: Side::You },
                };
                let name = crate::cards::aura(armed.aura.aura).name.to_string();
                aura_card_ids.insert((scope, name), armed.aura.id);
                initial_aura_events += 1;
            }
        }
        for (i, ea) in encounter.auras.iter().enumerate() {
            let scope = match ea.placement {
                AuraPlacement::Lane(l) => AuraScope::Lane {
                    side: Side::Enemy,
                    lane: l,
                },
                AuraPlacement::Team => AuraScope::Team { side: Side::Enemy },
            };
            let name = crate::cards::aura(ea.aura).name.to_string();
            aura_card_ids.insert((scope, name), enemy_aura_instance_id(i));
            initial_aura_events += 1;
        }

        // Apply the initial AuraAdded events right after Placed so `table` starts with pre-placed Auras!
        let setup_start = replay::setup_len(&report.battle.events);
        let mut beats = replay::beats(&report.battle.events);
        // Apply leading setup AuraAdded events that were installed before Round 1 / StartOfBattle triggers
        let mut applied_initial = 0usize;
        while applied_initial < initial_aura_events
            && let Some(ev) = report.battle.events.get(setup_start + applied_initial)
            && matches!(ev, BattleEvent::AuraAdded { .. })
        {
            table.apply(ev);
            applied_initial += 1;
        }
        // Trim those initial pre-placed AuraAdded events from beat 0 if beat 0 absorbed them
        if applied_initial > 0
            && let Some(first) = beats.first_mut()
            && first.range.start < setup_start + applied_initial
        {
            first.range.start = setup_start + applied_initial;
            if first.range.is_empty() {
                beats.remove(0);
            }
        }

        Self {
            banner_text: if was_shadow {
                "Revealing Shadow Opponent...".into()
            } else {
                format!("{} · Round 1", report.encounter_name)
            },
            report,
            beats,
            table,
            enemy_max_hp,
            shadow_reveal_t: if was_shadow { 0.48 } else { 0.0 },
            beat_idx: 0,
            beat_t: 0.0,
            beat_applied: false,
            settle_t: 0.0,
            finished: false,
            unit_visuals,
            aura_card_ids,
            next_synth_aura_seq: 0,
            active_strike: None,
            active_trigger_card: None,
            hit_flashes: HashMap::new(),
            aura_pulses: HashMap::new(),
            recoil_offsets: HashMap::new(),
            popups: Vec::new(),
            committed_state: post_fight_state,
        }
    }

    pub fn beat_duration(kind: BeatKind) -> f32 {
        match kind {
            BeatKind::Strike => 0.56,
            BeatKind::Idea => 0.34,
            BeatKind::Round => 0.24,
            BeatKind::Fatigue => 0.32,
            BeatKind::End => 0.52,
        }
    }

    pub fn spawn_popup(&mut self, text: impl Into<String>, pos: Vec2, color: Color) {
        // Slight stagger if another popup was just spawned near the same spot
        let same_spot = self
            .popups
            .iter()
            .filter(|p| p.age < 0.25 && p.pos.distance(pos) < 42.0)
            .count();
        self.popups.push(FloatingPopup {
            text: text.into(),
            pos: pos + Vec2::new(0.0, -(same_spot as f32) * 28.0),
            color,
            age: 0.0,
            lifetime: 0.90,
        });
    }

    /// Advances playback by `dt`, returning `true` when `table` mutated (cards/textures need refresh).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        dt: f32,
        speed_2x: bool,
        lane_xs: &[f32; LANES],
        you_y: f32,
        enemy_y: f32,
        you_hp_pos: Vec2,
        enemy_hp_pos: Vec2,
    ) -> bool {
        let mut dirty = false;
        let scaled_dt = dt * if speed_2x { 2.0 } else { 1.0 };

        // Decay hit flashes, aura pulses, recoils, and floating popups smoothly in real time
        self.hit_flashes.retain(|_, v| {
            *v = (*v - dt * 3.8).max(0.0);
            *v > 0.001
        });
        self.aura_pulses.retain(|_, v| {
            *v = (*v - dt * 2.8).max(0.0);
            *v > 0.001
        });
        self.recoil_offsets.retain(|_, off| {
            *off = off.lerp(Vec2::ZERO, (14.0 * dt).min(1.0));
            off.length_squared() > 0.25
        });
        for p in &mut self.popups {
            p.age += dt;
            p.pos.y -= 36.0 * dt;
        }
        self.popups.retain(|p| p.age < p.lifetime);

        // 1. Shadow reveal flip pause before Beat 0
        if self.shadow_reveal_t > 0.0 {
            self.shadow_reveal_t = (self.shadow_reveal_t - scaled_dt).max(0.0);
            if self.shadow_reveal_t <= 0.0 {
                self.banner_text = format!("{} · Round 1", self.report.encounter_name);
            }
            return false;
        }

        // 2. Post-battle settle pause after final beat
        if self.beat_idx >= self.beats.len() {
            self.active_strike = None;
            self.active_trigger_card = None;
            self.settle_t += scaled_dt;
            if self.settle_t >= 0.55 {
                self.finished = true;
            }
            return false;
        }

        let beat = self.beats[self.beat_idx].clone();
        let dur = Self::beat_duration(beat.kind);

        // Initialize beat visual metadata on frame 0 of this beat
        if self.beat_t == 0.0 {
            self.active_strike = None;
            self.active_trigger_card = None;
            if let Some(first_ev) = self.report.battle.events.get(beat.range.start) {
                match first_ev {
                    BattleEvent::Strike {
                        attacker, target, ..
                    } => {
                        if let Some(att_vis) = self.unit_visuals.get(&attacker.id) {
                            let ty = if target.side == Side::Enemy {
                                enemy_y
                            } else {
                                you_y
                            };
                            self.active_strike = Some(ActiveStrikeAnim {
                                attacker_card_id: att_vis.instance_id,
                                attacker_side: attacker.side,
                                target_pos: Vec2::new(lane_xs[target.lane], ty),
                                is_face: false,
                            });
                        }
                    }
                    BattleEvent::FaceStrike {
                        attacker, defender, ..
                    } => {
                        if let Some(att_vis) = self.unit_visuals.get(&attacker.id) {
                            let target_pos = if *defender == Side::Enemy {
                                enemy_hp_pos
                            } else {
                                you_hp_pos
                            };
                            self.active_strike = Some(ActiveStrikeAnim {
                                attacker_card_id: att_vis.instance_id,
                                attacker_side: attacker.side,
                                target_pos,
                                is_face: true,
                            });
                        }
                    }
                    BattleEvent::Triggered { unit, .. } => {
                        if let Some(vis) = self.unit_visuals.get(&unit.id) {
                            self.active_trigger_card = Some(vis.instance_id);
                        }
                    }
                    BattleEvent::RoundStart { round, first } => {
                        let who = if *first == Side::You {
                            "You strike first"
                        } else {
                            "Enemy strikes first"
                        };
                        self.banner_text = format!("Round {round} · {who}");
                    }
                    BattleEvent::Fatigue { round, level } => {
                        self.banner_text = format!("Round {round} · Fatigue -{level}");
                    }
                    BattleEvent::BattleEnd { outcome, .. } => {
                        self.banner_text = match outcome {
                            Outcome::Victory => "Victory!".into(),
                            Outcome::Defeat => "Defeat".into(),
                            Outcome::Draw => "Draw — Survived".into(),
                        };
                    }
                    _ => {}
                }
            }
        }

        self.beat_t += scaled_dt;
        let norm_t = (self.beat_t / dur).clamp(0.0, 1.0);

        // Impact moment: strikes apply at collision peak (0.42), non-strikes apply near start (0.18)
        let apply_at = if beat.kind == BeatKind::Strike {
            0.42
        } else {
            0.18
        };

        if !self.beat_applied && norm_t >= apply_at {
            self.beat_applied = true;
            dirty = true;
            let events_slice: Vec<BattleEvent> =
                self.report.battle.events[beat.range.clone()].to_vec();
            for ev in &events_slice {
                self.table.apply(ev);
                self.on_event_fx(ev, lane_xs, you_y, enemy_y, you_hp_pos, enemy_hp_pos);
            }
        }

        if self.beat_t >= dur {
            self.beat_idx += 1;
            self.beat_t = 0.0;
            self.beat_applied = false;
            self.active_strike = None;
            self.active_trigger_card = None;
        }

        dirty
    }

    fn on_event_fx(
        &mut self,
        ev: &BattleEvent,
        lane_xs: &[f32; LANES],
        you_y: f32,
        enemy_y: f32,
        you_hp_pos: Vec2,
        enemy_hp_pos: Vec2,
    ) {
        let unit_pos = |side: Side, lane: usize| -> Vec2 {
            Vec2::new(
                lane_xs[lane.min(LANES - 1)],
                if side == Side::You { you_y } else { enemy_y },
            )
        };

        match ev {
            BattleEvent::Damaged {
                unit,
                amount,
                hp_after,
                ..
            } => {
                if let Some(vis) = self.unit_visuals.get_mut(&unit.id) {
                    vis.hp = *hp_after;
                    let cid = vis.instance_id;
                    self.hit_flashes.insert(cid, 1.0);
                    let recoil_y = if unit.side == Side::Enemy { -26.0 } else { 26.0 };
                    self.recoil_offsets.insert(cid, Vec2::new(0.0, recoil_y));
                }
                if *amount > 0 {
                    self.spawn_popup(
                        format!("-{amount}"),
                        unit_pos(unit.side, unit.lane) + Vec2::new(0.0, -34.0),
                        Color::srgb(0.98, 0.34, 0.26),
                    );
                }
            }
            BattleEvent::SturdySurvived { unit, .. } => {
                if let Some(vis) = self.unit_visuals.get_mut(&unit.id) {
                    vis.hp = 1;
                    self.hit_flashes.insert(vis.instance_id, 0.8);
                }
                self.spawn_popup(
                    "STURDY 1 HP",
                    unit_pos(unit.side, unit.lane) + Vec2::new(0.0, -44.0),
                    Color::srgb(0.96, 0.82, 0.40),
                );
            }
            BattleEvent::Prevented {
                scope,
                aura,
                prevented,
            } => {
                let pos = match *scope {
                    AuraScope::Lane { side, lane } => unit_pos(side, lane) + Vec2::new(0.0, -18.0),
                    AuraScope::Team { side } => {
                        Vec2::new(lane_xs[2], if side == Side::You { you_y } else { enemy_y })
                    }
                };
                let label = if aura == "Shield" {
                    "BLOCKED".to_string()
                } else {
                    format!("-{prevented} ARMOR")
                };
                self.spawn_popup(label, pos, Color::srgb(0.92, 0.80, 0.45));
            }
            BattleEvent::FaceStrike {
                defender, damage, ..
            } => {
                let pos = if *defender == Side::Enemy {
                    enemy_hp_pos + Vec2::new(0.0, 22.0)
                } else {
                    you_hp_pos + Vec2::new(0.0, 22.0)
                };
                if *damage > 0 {
                    self.spawn_popup(
                        format!("-{damage} HP"),
                        pos,
                        Color::srgb(0.98, 0.32, 0.24),
                    );
                }
            }
            BattleEvent::PlayerDamaged { side, amount, .. }
            | BattleEvent::FatigueFace { side, amount, .. } => {
                let pos = if *side == Side::Enemy {
                    enemy_hp_pos + Vec2::new(0.0, 22.0)
                } else {
                    you_hp_pos + Vec2::new(0.0, 22.0)
                };
                if *amount > 0 {
                    self.spawn_popup(
                        format!("-{amount} HP"),
                        pos,
                        Color::srgb(0.98, 0.38, 0.28),
                    );
                }
            }
            BattleEvent::PlayerHealed { side, amount, .. } => {
                let pos = if *side == Side::Enemy {
                    enemy_hp_pos + Vec2::new(0.0, 22.0)
                } else {
                    you_hp_pos + Vec2::new(0.0, 22.0)
                };
                if *amount > 0 {
                    self.spawn_popup(
                        format!("+{amount} HP"),
                        pos,
                        Color::srgb(0.45, 0.92, 0.56),
                    );
                }
            }
            BattleEvent::Buffed {
                unit,
                pwr,
                hp,
                pwr_after,
                hp_after,
            } => {
                if let Some(vis) = self.unit_visuals.get_mut(&unit.id) {
                    vis.pwr = *pwr_after;
                    vis.hp = *hp_after;
                }
                let text = match (*pwr != 0, *hp != 0) {
                    (true, true) => format!("+{pwr}/+{hp}"),
                    (true, false) => format!("+{pwr} PWR"),
                    (false, true) => format!("+{hp} HP"),
                    _ => String::new(),
                };
                if !text.is_empty() {
                    self.spawn_popup(
                        text,
                        unit_pos(unit.side, unit.lane) + Vec2::new(0.0, -34.0),
                        Color::srgb(0.55, 0.94, 0.58),
                    );
                }
            }
            BattleEvent::Summoned {
                unit,
                pwr,
                hp,
                inherited_from,
                ..
            } => {
                let synth_id = BATTLE_SUMMON_ID_BASE + u64::from(unit.id.0);
                self.unit_visuals.insert(
                    unit.id,
                    BattleUnitVisual {
                        instance_id: synth_id,
                        card_id: unit.name.clone(),
                        rarity: Rarity::Common,
                        is_true: false,
                        mark: None,
                        pwr: *pwr,
                        hp: *hp,
                        base_pwr: *pwr,
                        copied_from: inherited_from.clone(),
                    },
                );
                self.spawn_popup(
                    format!("+ {} {pwr}/{hp}", unit.name),
                    unit_pos(unit.side, unit.lane) + Vec2::new(0.0, -40.0),
                    Color::srgb(0.68, 0.92, 0.72),
                );
            }
            BattleEvent::IdeaCopied { unit, from, .. } => {
                if let Some(vis) = self.unit_visuals.get_mut(&unit.id) {
                    vis.copied_from = Some(from.clone());
                }
                self.spawn_popup(
                    format!("Copied {from}"),
                    unit_pos(unit.side, unit.lane) + Vec2::new(0.0, -42.0),
                    Color::srgb(0.68, 0.80, 0.98),
                );
            }
            BattleEvent::AuraAdded {
                scope,
                aura: name,
                charges_after,
                ..
            } => {
                let key = (*scope, name.clone());
                let cid = *self.aura_card_ids.entry(key).or_insert_with(|| {
                    let id = BATTLE_AURA_ID_BASE + self.next_synth_aura_seq;
                    self.next_synth_aura_seq += 1;
                    id
                });
                self.aura_pulses.insert(cid, 1.0);
                let pos = match *scope {
                    AuraScope::Lane { side, lane } => unit_pos(side, lane) + Vec2::new(0.0, 24.0),
                    AuraScope::Team { side } => {
                        Vec2::new(220.0, if side == Side::You { you_y } else { enemy_y })
                    }
                };
                let ch = charges_after
                    .map(|c| format!(" ×{c}"))
                    .unwrap_or_default();
                self.spawn_popup(
                    format!("{name}{ch}"),
                    pos,
                    Color::srgb(0.94, 0.82, 0.46),
                );
            }
            BattleEvent::AuraUsed {
                scope,
                aura: name,
                ..
            } => {
                if let Some(&cid) = self.aura_card_ids.get(&(*scope, name.clone())) {
                    self.aura_pulses.insert(cid, 1.0);
                }
            }
            BattleEvent::AuraSpent { scope, aura: name } => {
                if let Some(&cid) = self.aura_card_ids.get(&(*scope, name.clone())) {
                    self.aura_pulses.insert(cid, 1.0);
                }
                let pos = match *scope {
                    AuraScope::Lane { side, lane } => unit_pos(side, lane) + Vec2::new(0.0, 48.0),
                    AuraScope::Team { side } => {
                        Vec2::new(220.0, if side == Side::You { you_y } else { enemy_y })
                    }
                };
                self.spawn_popup(
                    format!("{name} shattered"),
                    pos,
                    Color::srgb(0.90, 0.56, 0.34),
                );
            }
            _ => {}
        }
    }

    /// Computes dynamic flying lunge offset `(delta_pos, extra_z, extra_scale, tilt_y)` for the
    /// active attacking card during a Strike / FaceStrike beat!
    pub fn strike_lunge_for(
        &self,
        card_id: CardInstanceId,
        rest_pos: Vec2,
    ) -> Option<(Vec2, f32, f32, f32)> {
        let strike = self.active_strike.as_ref()?;
        if strike.attacker_card_id != card_id {
            return None;
        }
        let dur = Self::beat_duration(BeatKind::Strike);
        let t = (self.beat_t / dur).clamp(0.0, 1.0);
        let dir_y = if strike.attacker_side == Side::You {
            -1.0
        } else {
            1.0
        };
        let to_target = strike.target_pos - rest_pos;
        let stop_frac = if strike.is_face { 0.84 } else { 0.72 };

        if t < 0.24 {
            // Wind-up: pull back & lift up aggressively
            let u = ease_out_cubic(t / 0.24);
            let pull = Vec2::new(0.0, -dir_y * 34.0 * u);
            Some((pull, 2.1 * u, 1.0 + 0.08 * u, dir_y * 0.55 * u))
        } else if t < 0.44 {
            // Fast lunge across the brass midline straight into defender!
            let u = ease_in_quad((t - 0.24) / 0.20);
            let start = Vec2::new(0.0, -dir_y * 34.0);
            let impact = to_target * stop_frac;
            let pos = start.lerp(impact, u);
            let z = 2.1 + 0.9 * (u * std::f32::consts::PI).sin();
            Some((pos, z, 1.08 + 0.04 * u, -dir_y * 0.45 * u))
        } else {
            // Crisp elastic return to lane socket
            let u = ease_out_cubic((t - 0.44) / 0.56);
            let impact = to_target * stop_frac;
            let pos = impact.lerp(Vec2::ZERO, u);
            let z = 2.1 * (1.0 - u);
            Some((pos, z, 1.0 + 0.08 * (1.0 - u), 0.0))
        }
    }

    pub fn aura_id_for_name(name: &str) -> Option<AuraId> {
        aura_named(name).map(|d| d.id)
    }
}

pub fn enemy_unit_instance_id(lane: usize, stack_idx: usize) -> CardInstanceId {
    ENEMY_CARD_ID_BASE + (lane as u64) * 32 + (stack_idx as u64)
}

pub fn enemy_aura_instance_id(idx: usize) -> CardInstanceId {
    ENEMY_AURA_ID_BASE + (idx as u64)
}

fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

fn ease_in_quad(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u
}
