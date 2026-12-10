//! Causal Combat Beat Choreography, Eased Motion Curves, Floating Numbers & Archival Chronicle.
//!
//! Groups raw engine [`CombatEvent`] traces into cohesive visual beats (`Clash`, `ExtraStrike`,
//! `Projectile`, `Summon`, `Buff`, `Aura`, `Death`, `BoardSlide`, `Fatigue`, `TurnStart`, `End`)
//! with multi-phase easing (anticipation windup → accelerating lunge → hitstop + micro-shake +
//! impact recoil → elastic return), curved Bézier ranged projectiles, target-anchored floating
//! damage/buff popups, and a persistent turn-grouped Archival Chronicle log.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    core_cards::{CoreAbility, TeamAuraKind, UnitAuraKind},
    core_combat::{
        CombatEvent, CombatOutcome, CombatReport, CombatSide, CombatUnitSnapshot,
    },
    core_run::CoreRunState,
};

use super::layout_metrics::{
    CLASH_Z, ENEMY_COMBAT_Y, YOU_COMBAT_Y, card_half_h, combat_slot_layout, max_clash_lunge_px,
};

// ---------------------------------------------------------------------------
// Easing Curves
// ---------------------------------------------------------------------------

#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

#[inline]
pub fn ease_in_quad(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u
}

#[inline]
pub fn ease_out_back(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * u * u * u + c1 * u * u
}

#[inline]
pub fn ease_in_out_sine(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    0.5 * (1.0 - (std::f32::consts::PI * u).cos())
}

// ---------------------------------------------------------------------------
// Floating Combat Numbers & Projectile Trail State
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupStyle {
    Damage,
    LethalDamage,
    ShieldBlock,
    Buff,
    Summon,
    Info,
}

#[derive(Debug, Clone)]
pub struct FloatingPopup {
    pub text: String,
    pub anchor_uid: Option<(CombatSide, u64)>,
    pub pos: Vec2,
    pub stagger_offset: Vec2,
    pub style: PopupStyle,
    pub age: f32,
    pub lifetime: f32,
    pub big: bool,
}

impl FloatingPopup {
    pub fn progress(&self) -> f32 {
        (self.age / self.lifetime.max(0.01)).clamp(0.0, 1.0)
    }

    pub fn current_scale(&self) -> f32 {
        if self.age < 0.14 {
            let u = (self.age / 0.14).clamp(0.0, 1.0);
            0.55 + 0.45 * ease_out_back(u)
        } else {
            1.0
        }
    }

    pub fn current_alpha(&self) -> f32 {
        let p = self.progress();
        if p < 0.62 {
            1.0
        } else {
            (1.0 - (p - 0.62) / 0.38).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProjectileVisual {
    pub source_side: CombatSide,
    pub source_uid: u64,
    pub target_side: CombatSide,
    pub target_uid: u64,
    pub progress: f32, // 0..1 across flight phase
    pub active: bool,
}

// ---------------------------------------------------------------------------
// Persistent Archival Battle Chronicle (Turn-Grouped Scannable Log)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChronicleTone {
    YourUnit,
    FoeUnit,
    Clash,
    Damage,
    Aura,
    Buff,
    Summon,
    Death,
    Neutral,
}

#[derive(Debug, Clone)]
pub struct ChronicleSegment {
    pub text: String,
    pub tone: ChronicleTone,
}

#[derive(Debug, Clone)]
pub struct ChronicleEntry {
    pub turn: u32,
    pub segments: Vec<ChronicleSegment>,
}

#[derive(Debug, Clone)]
pub struct ChronicleSummary {
    pub round: u32,
    pub opponent_label: String,
    pub outcome: CombatOutcome,
    pub turns: u32,
    pub entries: Vec<ChronicleEntry>,
}

// ---------------------------------------------------------------------------
// Causal Combat Beats (Grouped from Raw Engine Events)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum BeatKind {
    TurnStart,
    FrontClash {
        you_uid: u64,
        enemy_uid: u64,
        you_raw: i32,
        enemy_raw: i32,
    },
    ExtraStrike {
        side: CombatSide,
        attacker_uid: u64,
        raw_dmg: i32,
        spilled: bool,
    },
    Projectile {
        source_side: CombatSide,
        source_uid: u64,
        target_side: CombatSide,
        target_uid: u64,
    },
    Summon,
    Buff,
    Aura,
    Slide,
    Fatigue,
    BattleEnd,
    Misc,
}

#[derive(Debug, Clone)]
pub struct CombatBeat {
    pub kind: BeatKind,
    pub events: Vec<CombatEvent>,
    pub duration: f32,
    pub impact_t: f32, // normalized 0..1 moment when state mutates & popups spawn
}

/// Groups raw [`CombatEvent`] items into causal beats so coupled reactions (e.g. a Front Clash +
/// its Shield block + simultaneous Damage + UnitDied) animate as ONE readable kinetic beat rather
/// than five sluggish 0.55s stalls.
pub fn build_combat_beats(events: &[CombatEvent]) -> Vec<CombatBeat> {
    let mut beats = Vec::new();
    let mut i = 0usize;
    // Skip leading BattleStart (handled at playback init)
    if matches!(events.first(), Some(CombatEvent::BattleStart { .. })) {
        i = 1;
    }

    while i < events.len() {
        let ev = &events[i];
        match ev {
            CombatEvent::FrontClash {
                you_uid,
                enemy_uid,
                you_raw_dmg,
                enemy_raw_dmg,
                ..
            } => {
                let mut grouped = vec![ev.clone()];
                i += 1;
                // Absorb immediate clash consequences (AuraTriggered, TeamAuraTriggered, Damage, Heal, PermanentHpGained, UnitDied)
                while i < events.len()
                    && matches!(
                        events[i],
                        CombatEvent::AuraTriggered { .. }
                            | CombatEvent::TeamAuraTriggered { .. }
                            | CombatEvent::Damage { .. }
                            | CombatEvent::Heal { .. }
                            | CombatEvent::PermanentHpGained { .. }
                            | CombatEvent::UnitDied { .. }
                    )
                {
                    grouped.push(events[i].clone());
                    i += 1;
                }
                beats.push(CombatBeat {
                    kind: BeatKind::FrontClash {
                        you_uid: *you_uid,
                        enemy_uid: *enemy_uid,
                        you_raw: *you_raw_dmg,
                        enemy_raw: *enemy_raw_dmg,
                    },
                    events: grouped,
                    duration: 0.72,
                    impact_t: 0.36,
                });
            }
            CombatEvent::ExtraStrike {
                side,
                attacker_uid,
                raw_dmg,
                spilled,
                ..
            } => {
                let mut grouped = vec![ev.clone()];
                i += 1;
                while i < events.len()
                    && matches!(
                        events[i],
                        CombatEvent::AuraTriggered { .. }
                            | CombatEvent::TeamAuraTriggered { .. }
                            | CombatEvent::Damage { .. }
                            | CombatEvent::Heal { .. }
                            | CombatEvent::PermanentHpGained { .. }
                            | CombatEvent::UnitDied { .. }
                    )
                {
                    grouped.push(events[i].clone());
                    i += 1;
                }
                beats.push(CombatBeat {
                    kind: BeatKind::ExtraStrike {
                        side: *side,
                        attacker_uid: *attacker_uid,
                        raw_dmg: *raw_dmg,
                        spilled: *spilled,
                    },
                    events: grouped,
                    duration: 0.54,
                    impact_t: 0.36,
                });
            }
            CombatEvent::AbilityShot {
                side,
                source_uid,
                target_side,
                target_uid,
                ..
            } => {
                let mut grouped = vec![ev.clone()];
                i += 1;
                while i < events.len()
                    && matches!(
                        events[i],
                        CombatEvent::AuraTriggered { .. }
                            | CombatEvent::Damage { .. }
                            | CombatEvent::Heal { .. }
                            | CombatEvent::UnitDied { .. }
                    )
                {
                    grouped.push(events[i].clone());
                    i += 1;
                }
                beats.push(CombatBeat {
                    kind: BeatKind::Projectile {
                        source_side: *side,
                        source_uid: *source_uid,
                        target_side: *target_side,
                        target_uid: *target_uid,
                    },
                    events: grouped,
                    duration: 0.56,
                    impact_t: 0.60,
                });
            }
            CombatEvent::BoardSlide { .. } => {
                // Coalesce back-to-back BoardSlides (e.g. both sides sliding after mutual trade)
                let mut grouped = vec![ev.clone()];
                i += 1;
                while i < events.len() && matches!(events[i], CombatEvent::BoardSlide { .. }) {
                    grouped.push(events[i].clone());
                    i += 1;
                }
                beats.push(CombatBeat {
                    kind: BeatKind::Slide,
                    events: grouped,
                    duration: 0.32,
                    impact_t: 0.12,
                });
            }
            CombatEvent::TurnStart { .. } => {
                beats.push(CombatBeat {
                    kind: BeatKind::TurnStart,
                    events: vec![ev.clone()],
                    duration: 0.24,
                    impact_t: 0.10,
                });
                i += 1;
            }
            CombatEvent::UnitSummoned { .. } => {
                let mut grouped = vec![ev.clone()];
                i += 1;
                // Absorb immediate summon entry AoE/damage if any
                while i < events.len() && matches!(events[i], CombatEvent::Damage { .. }) {
                    grouped.push(events[i].clone());
                    i += 1;
                }
                beats.push(CombatBeat {
                    kind: BeatKind::Summon,
                    events: grouped,
                    duration: 0.42,
                    impact_t: 0.14,
                });
            }
            CombatEvent::StatBuff { .. } => {
                let mut grouped = vec![ev.clone()];
                i += 1;
                // Group simultaneous AoE buffs (e.g. Cultist / Vengeance / Plague Drake) into one snappy beat!
                while i < events.len() && matches!(events[i], CombatEvent::StatBuff { .. }) {
                    grouped.push(events[i].clone());
                    i += 1;
                }
                beats.push(CombatBeat {
                    kind: BeatKind::Buff,
                    events: grouped,
                    duration: 0.36,
                    impact_t: 0.18,
                });
            }
            CombatEvent::AuraAdded {
                side, target_uid, ..
            } => {
                let mut grouped = vec![ev.clone()];
                let side = *side;
                let uid = *target_uid;
                i += 1;
                // Coalesce consecutive start-of-battle aura setups on same unit
                while i < events.len()
                    && matches!(
                        events[i],
                        CombatEvent::AuraAdded { side: s2, target_uid: u2, .. }
                        if s2 == side && u2 == uid
                    )
                {
                    grouped.push(events[i].clone());
                    i += 1;
                }
                beats.push(CombatBeat {
                    kind: BeatKind::Aura,
                    events: grouped,
                    duration: 0.34,
                    impact_t: 0.16,
                });
            }
            CombatEvent::Fatigue { .. } => {
                let mut grouped = vec![ev.clone()];
                i += 1;
                while i < events.len()
                    && matches!(
                        events[i],
                        CombatEvent::AuraTriggered { .. }
                            | CombatEvent::Damage { .. }
                            | CombatEvent::UnitDied { .. }
                    )
                {
                    grouped.push(events[i].clone());
                    i += 1;
                }
                beats.push(CombatBeat {
                    kind: BeatKind::Fatigue,
                    events: grouped,
                    duration: 0.48,
                    impact_t: 0.25,
                });
            }
            CombatEvent::BattleEnd { .. } => {
                beats.push(CombatBeat {
                    kind: BeatKind::BattleEnd,
                    events: vec![ev.clone()],
                    duration: 0.45,
                    impact_t: 0.15,
                });
                i += 1;
            }
            _ => {
                beats.push(CombatBeat {
                    kind: BeatKind::Misc,
                    events: vec![ev.clone()],
                    duration: 0.30,
                    impact_t: 0.15,
                });
                i += 1;
            }
        }
    }

    beats
}

fn format_stat_delta(pwr: i32, hp: i32) -> String {
    match (pwr != 0, hp != 0) {
        (true, true) => format!("+{pwr}/+{hp}"),
        (true, false) => format!("+{pwr} PWR"),
        (false, true) => format!("+{hp} HP"),
        (false, false) => "+0".into(),
    }
}

// ---------------------------------------------------------------------------
// Live Combat Playback Controller
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CombatPlaybackState {
    pub round: u32,
    pub opponent_label: String,
    pub is_champion: bool,
    pub report: CombatReport,
    pub beats: Vec<CombatBeat>,
    pub beat_idx: usize,
    pub beat_t: f32,
    pub beat_applied: bool,
    pub hitstop_rem: f32,
    pub camera_shake: f32,
    pub paused: bool,
    pub speed_2x: bool,
    pub current_turn: u32,
    pub you: Vec<CombatUnitSnapshot>,
    pub enemy: Vec<CombatUnitSnapshot>,
    pub hit_flashes: HashMap<(CombatSide, u64), f32>,
    pub recoil_offsets: HashMap<(CombatSide, u64), Vec2>,
    pub buff_pulses: HashMap<(CombatSide, u64), f32>,
    pub aura_pulses: HashMap<(CombatSide, u64), (UnitAuraKind, f32)>,
    pub summon_pops: HashMap<(CombatSide, u64), f32>,
    pub dying_progress: HashMap<(CombatSide, u64), f32>,
    pub popups: Vec<FloatingPopup>,
    pub active_projectile: Option<ProjectileVisual>,
    pub clash_badge: Option<String>,
    pub chronicle: Vec<ChronicleEntry>,
    pub total_kills: u32,
    pub finished: bool,
}

impl CombatPlaybackState {
    pub fn from_report(
        round: u32,
        opponent_label: String,
        is_champion: bool,
        report: CombatReport,
        speed_2x: bool,
    ) -> Self {
        let (you, enemy) = match report.events.first() {
            Some(CombatEvent::BattleStart { you, enemy }) => (you.clone(), enemy.clone()),
            _ => (Vec::new(), Vec::new()),
        };
        let beats = build_combat_beats(&report.events);
        Self {
            round,
            opponent_label,
            is_champion,
            report,
            beats,
            beat_idx: 0,
            beat_t: 0.0,
            beat_applied: false,
            hitstop_rem: 0.0,
            camera_shake: 0.0,
            paused: false,
            speed_2x,
            current_turn: 0,
            you,
            enemy,
            hit_flashes: HashMap::new(),
            recoil_offsets: HashMap::new(),
            buff_pulses: HashMap::new(),
            aura_pulses: HashMap::new(),
            summon_pops: HashMap::new(),
            dying_progress: HashMap::new(),
            popups: Vec::new(),
            active_projectile: None,
            clash_badge: None,
            chronicle: Vec::new(),
            total_kills: 0,
            finished: false,
        }
    }

    pub fn summary(&self) -> ChronicleSummary {
        ChronicleSummary {
            round: self.round,
            opponent_label: self.opponent_label.clone(),
            outcome: self.report.outcome,
            turns: self.report.turns,
            entries: self.chronicle.clone(),
        }
    }

    pub fn unit_index(&self, side: CombatSide, uid: u64) -> Option<usize> {
        let board = match side {
            CombatSide::You => &self.you,
            CombatSide::Enemy => &self.enemy,
        };
        board.iter().position(|u| u.uid == uid)
    }

    pub fn unit_base_name(&self, side: CombatSide, uid: u64) -> String {
        let board = match side {
            CombatSide::You => &self.you,
            CombatSide::Enemy => &self.enemy,
        };
        board
            .iter()
            .find(|u| u.uid == uid)
            .map(|u| u.name.clone())
            .unwrap_or_else(|| "Unit".into())
    }

    pub fn unit_name(&self, side: CombatSide, uid: u64) -> String {
        let base = self.unit_base_name(side, uid);
        match side {
            CombatSide::You => format!("Your {base}"),
            CombatSide::Enemy => format!("Enemy {base}"),
        }
    }

    #[inline]
    fn unit_tone(side: CombatSide) -> ChronicleTone {
        match side {
            CombatSide::You => ChronicleTone::YourUnit,
            CombatSide::Enemy => ChronicleTone::FoeUnit,
        }
    }

    pub fn unit_rest_pos(&self, side: CombatSide, uid: u64) -> Option<(Vec2, f32)> {
        let idx = self.unit_index(side, uid)?;
        let max_len = self.you.len().max(self.enemy.len());
        let (x, sc) = combat_slot_layout(max_len, idx);
        let y = match side {
            CombatSide::Enemy => ENEMY_COMBAT_Y,
            CombatSide::You => YOU_COMBAT_Y,
        };
        Some((Vec2::new(x, y), sc))
    }

    /// Live animated screen position (rest pose + active kinetic lunge/recoil offset) so floating
    /// combat numbers and projectiles stay tightly locked to moving cards!
    pub fn live_unit_pos(&self, side: CombatSide, uid: u64) -> Option<(Vec2, f32)> {
        let idx = self.unit_index(side, uid)?;
        let (rest, sc) = self.unit_rest_pos(side, uid)?;
        let (off, _, _, _) = self.kinetic_pose_for(side, uid, idx, sc);
        Some((rest + off, sc))
    }

    fn board_mut(&mut self, side: CombatSide) -> &mut Vec<CombatUnitSnapshot> {
        match side {
            CombatSide::You => &mut self.you,
            CombatSide::Enemy => &mut self.enemy,
        }
    }

    /// Spawns a target-anchored floating combat popup with anti-overlap stagger.
    pub fn spawn_popup(
        &mut self,
        text: impl Into<String>,
        side: CombatSide,
        uid: u64,
        style: PopupStyle,
        big: bool,
    ) {
        let Some((pos, sc)) = self.unit_rest_pos(side, uid) else {
            return;
        };
        let anchor = Vec2::new(pos.x, pos.y - card_half_h(sc) * 0.42);
        let nearby = self
            .popups
            .iter()
            .filter(|p| p.anchor_uid == Some((side, uid)) && p.age < 0.42)
            .count();
        let stagger_x = match nearby % 3 {
            0 => 0.0,
            1 => 30.0,
            _ => -30.0,
        };
        let stagger_y = -(nearby as f32) * 32.0;
        let lifetime = if self.speed_2x { 0.72 } else { 0.96 };
        self.popups.push(FloatingPopup {
            text: text.into(),
            anchor_uid: Some((side, uid)),
            pos: anchor,
            stagger_offset: Vec2::new(stagger_x, stagger_y),
            style,
            age: 0.0,
            lifetime,
            big,
        });
    }

    /// Computes eased kinetic pose `(pos_offset, extra_z, scale_mul, pitch_rad)` for a combat card
    /// during active Clash / ExtraStrike / Projectile / Buff / Summon beats.
    pub fn kinetic_pose_for(
        &self,
        side: CombatSide,
        uid: u64,
        idx: usize,
        scale: f32,
    ) -> (Vec2, f32, f32, f32) {
        let mut offset = Vec2::ZERO;
        let mut extra_z = 0.0f32;
        let mut scale_mul = 1.0f32;
        let mut pitch = 0.0f32;

        // Add decaying recoil impulse
        if let Some(&rec) = self.recoil_offsets.get(&(side, uid)) {
            offset += rec;
        }
        // Add buff pulse scale pop
        if let Some(&bp) = self.buff_pulses.get(&(side, uid)) {
            let pop = (bp * std::f32::consts::PI).sin();
            scale_mul *= 1.0 + pop * 0.09;
            extra_z += pop * 0.65;
        }
        // Add summon landing overshoot
        if let Some(&sp) = self.summon_pops.get(&(side, uid)) {
            let u = (1.0 - sp).clamp(0.0, 1.0);
            let s = 0.68 + 0.32 * ease_out_back(u);
            scale_mul *= s;
            extra_z += (1.0 - ease_out_cubic(u)) * 2.2;
            offset.y -= (1.0 - ease_out_cubic(u)) * 28.0;
        }

        let Some(beat) = self.beats.get(self.beat_idx) else {
            return (offset, extra_z, scale_mul, pitch);
        };
        let norm_t = (self.beat_t / beat.duration.max(0.01)).clamp(0.0, 1.0);
        let dir_y = match side {
            CombatSide::You => -1.0,
            CombatSide::Enemy => 1.0,
        };

        match &beat.kind {
            BeatKind::FrontClash {
                you_uid,
                enemy_uid,
                ..
            } if idx == 0
                && ((side == CombatSide::You && uid == *you_uid)
                    || (side == CombatSide::Enemy && uid == *enemy_uid)) =>
            {
                let max_lunge = max_clash_lunge_px(scale, 34.0);
                if norm_t < 0.22 {
                    // Anticipation windup: pull back, lift up, pitch back
                    let u = ease_out_cubic(norm_t / 0.22);
                    offset.y += -dir_y * 20.0 * u;
                    extra_z += CLASH_Z * u;
                    scale_mul *= 1.0 + 0.05 * u;
                    pitch += dir_y * 0.22 * u;
                } else if norm_t < 0.38 {
                    // Fast accelerating lunge into collision seam
                    let u = ease_in_quad((norm_t - 0.22) / 0.16);
                    let y0 = -dir_y * 20.0;
                    let y1 = dir_y * max_lunge;
                    offset.y += y0 + (y1 - y0) * u;
                    extra_z += CLASH_Z + 0.55 * (u * std::f32::consts::PI).sin();
                    scale_mul *= 1.05 + 0.03 * u;
                    pitch += dir_y * (0.22 - 0.50 * u);
                } else if norm_t < 0.50 {
                    // Impact hold / compression
                    let u = (norm_t - 0.38) / 0.12;
                    offset.y += dir_y * (max_lunge * (1.0 - 0.18 * u));
                    extra_z += CLASH_Z * (1.0 - 0.2 * u);
                    scale_mul *= 1.06 - 0.04 * u;
                    pitch += -dir_y * 0.24 * (1.0 - u);
                } else {
                    // Elastic spring return to socket
                    let u = ease_out_cubic((norm_t - 0.50) / 0.50);
                    offset.y += dir_y * max_lunge * 0.82 * (1.0 - u);
                    extra_z += CLASH_Z * 0.8 * (1.0 - u);
                    scale_mul *= 1.0 + 0.02 * (1.0 - u);
                }
            }
            BeatKind::ExtraStrike {
                side: atk_side,
                attacker_uid,
                ..
            } if *atk_side == side && uid == *attacker_uid => {
                let max_lunge = max_clash_lunge_px(scale, 30.0) + 12.0;
                if norm_t < 0.22 {
                    let u = ease_out_cubic(norm_t / 0.22);
                    offset.y += -dir_y * 18.0 * u;
                    extra_z += CLASH_Z * 1.15 * u;
                    scale_mul *= 1.0 + 0.06 * u;
                    pitch += dir_y * 0.24 * u;
                } else if norm_t < 0.38 {
                    let u = ease_in_quad((norm_t - 0.22) / 0.16);
                    offset.y += (-dir_y * 18.0) + (dir_y * (max_lunge + 18.0)) * u;
                    extra_z += CLASH_Z * 1.3;
                    scale_mul *= 1.08;
                    pitch += -dir_y * 0.30 * u;
                } else {
                    let u = ease_out_cubic((norm_t - 0.38) / 0.62);
                    offset.y += dir_y * max_lunge * (1.0 - u);
                    extra_z += CLASH_Z * 1.1 * (1.0 - u);
                    scale_mul *= 1.0 + 0.05 * (1.0 - u);
                }
            }
            BeatKind::Projectile {
                source_side,
                source_uid,
                ..
            } if *source_side == side && uid == *source_uid => {
                // Shooter anticipation lift & recoil pulse
                if norm_t < 0.35 {
                    let u = (norm_t / 0.35 * std::f32::consts::PI).sin();
                    extra_z += 0.95 * u;
                    scale_mul *= 1.0 + 0.06 * u;
                    pitch += dir_y * 0.16 * u;
                }
            }
            _ => {}
        }

        (offset, extra_z, scale_mul, pitch)
    }

    /// Advances real-time combat choreography by `dt`. Returns `true` if cards/HUD need refresh.
    pub fn tick(&mut self, dt: f32) -> bool {
        let mut dirty = false;
        let dt = dt.min(0.05);

        // Always decay camera shake smoothly
        if self.camera_shake > 0.001 {
            self.camera_shake = (self.camera_shake - dt * 12.0).max(0.0);
        }

        if self.paused || self.finished {
            return false;
        }

        // Hitstop freezes motion briefly on crisp impact frames while letting flash stay bright!
        if self.hitstop_rem > 0.0 {
            self.hitstop_rem = (self.hitstop_rem - dt).max(0.0);
            return false;
        }

        let speed = if self.speed_2x { 2.0 } else { 1.0 };
        let scaled_dt = dt * speed;

        // Smooth decay of visual FX & popups
        self.hit_flashes.retain(|_, v| {
            *v = (*v - dt * 4.2).max(0.0);
            *v > 0.005
        });
        self.recoil_offsets.retain(|_, off| {
            let decay = 1.0 - (-16.0 * dt).exp();
            *off = off.lerp(Vec2::ZERO, decay);
            off.length_squared() > 0.3
        });
        self.buff_pulses.retain(|_, v| {
            *v = (*v - dt * 2.8).max(0.0);
            *v > 0.005
        });
        self.aura_pulses.retain(|_, (_, v)| {
            *v = (*v - dt * 2.6).max(0.0);
            *v > 0.005
        });
        self.summon_pops.retain(|_, v| {
            *v = (*v - dt * 2.8).max(0.0);
            *v > 0.005
        });
        for v in self.dying_progress.values_mut() {
            *v = (*v + scaled_dt * 3.0).min(1.0);
        }
        if !self.popups.is_empty() {
            for p in &mut self.popups {
                p.age += dt;
            }
            self.popups.retain(|p| p.age < p.lifetime);
            dirty = true;
        }

        if self.beat_idx >= self.beats.len() {
            self.finished = true;
            self.active_projectile = None;
            self.clash_badge = None;
            return true;
        }

        let beat = self.beats[self.beat_idx].clone();
        self.beat_t += scaled_dt;
        let norm_t = (self.beat_t / beat.duration.max(0.01)).clamp(0.0, 1.0);

        // Update animated curved projectile progress during Projectile flight window (0.14..0.62)
        if let BeatKind::Projectile {
            source_side,
            source_uid,
            target_side,
            target_uid,
        } = beat.kind
        {
            if (0.12..=0.66).contains(&norm_t) {
                let prog = ease_in_out_sine(((norm_t - 0.12) / 0.50).clamp(0.0, 1.0));
                self.active_projectile = Some(ProjectileVisual {
                    source_side,
                    source_uid,
                    target_side,
                    target_uid,
                    progress: prog,
                    active: true,
                });
                dirty = true;
            } else if self.active_projectile.is_some() {
                self.active_projectile = None;
                dirty = true;
            }
        } else if self.active_projectile.is_some() {
            self.active_projectile = None;
            dirty = true;
        }

        // Apply state mutations + impact FX at the beat's exact impact moment!
        if !self.beat_applied && norm_t >= beat.impact_t {
            self.beat_applied = true;
            self.apply_beat(&beat);
            dirty = true;
        }

        if self.beat_t >= beat.duration {
            self.beat_idx += 1;
            self.beat_t = 0.0;
            self.beat_applied = false;
            self.clash_badge = None;
            self.active_projectile = None;
            dirty = true;
        }

        dirty
    }

    /// Deterministically steps forward by one complete causal beat (used by Step button & `--core-walk`),
    /// expiring prior transient popups/projectiles/summon-pops so no stale visuals pile up!
    pub fn step_one_beat(&mut self) -> bool {
        self.active_projectile = None;
        self.clash_badge = None;
        self.summon_pops.clear();
        self.buff_pulses.clear();
        self.aura_pulses.clear();
        self.hit_flashes.clear();
        self.recoil_offsets.clear();
        self.popups.clear();

        if self.beat_idx >= self.beats.len() {
            self.finished = true;
            return false;
        }
        let beat = self.beats[self.beat_idx].clone();
        if !self.beat_applied {
            self.beat_applied = true;
            self.apply_beat(&beat);
        }
        self.beat_idx += 1;
        self.beat_t = 0.0;
        self.beat_applied = false;
        if self.beat_idx >= self.beats.len() {
            self.finished = true;
        }
        true
    }

    /// Jumps to a specific normalized pose inside the current beat for deterministic `--core-walk`
    /// motion-frame captures (e.g. windup at `0.18`, impact+numbers at `0.39`, mid-projectile at `0.46`).
    pub fn set_beat_pose_for_walk(&mut self, norm_t: f32) {
        self.active_projectile = None;
        self.summon_pops.clear();
        self.buff_pulses.clear();
        self.aura_pulses.clear();
        self.popups.clear();

        let Some(beat) = self.beats.get(self.beat_idx).cloned() else {
            return;
        };
        let norm_t = norm_t.clamp(0.0, 1.0);
        self.beat_t = beat.duration * norm_t;
        // Age popups & show mid-dissolve fracture on any unit that died during this impact beat!
        if norm_t >= beat.impact_t && !self.beat_applied {
            self.beat_applied = true;
            self.apply_beat(&beat);
            for p in &mut self.popups {
                p.age = 0.14;
            }
            for d in self.dying_progress.values_mut() {
                *d = 0.44;
            }
        }
        if let BeatKind::Projectile {
            source_side,
            source_uid,
            target_side,
            target_uid,
        } = beat.kind
            && (0.12..=0.66).contains(&norm_t)
        {
            let prog = ease_in_out_sine(((norm_t - 0.12) / 0.50).clamp(0.0, 1.0));
            self.active_projectile = Some(ProjectileVisual {
                source_side,
                source_uid,
                target_side,
                target_uid,
                progress: prog,
                active: true,
            });
        }
    }

    pub fn skip_to_end(&mut self) {
        while !self.finished && self.beat_idx < self.beats.len() {
            self.step_one_beat();
        }
        self.finished = true;
        self.popups.clear();
        self.active_projectile = None;
        self.clash_badge = None;
        self.camera_shake = 0.0;
        self.hitstop_rem = 0.0;
    }

    fn apply_beat(&mut self, beat: &CombatBeat) {
        let hitstop_dur = if self.speed_2x { 0.038 } else { 0.068 };

        match &beat.kind {
            BeatKind::FrontClash {
                you_raw,
                enemy_raw,
                ..
            } => {
                self.clash_badge = Some(format!("★ CLASH  {you_raw} vs {enemy_raw}"));
                self.hitstop_rem = hitstop_dur;
                self.camera_shake = 4.5;
            }
            BeatKind::ExtraStrike {
                side,
                raw_dmg,
                spilled,
                ..
            } => {
                let arrow = match side {
                    CombatSide::You => "▲",
                    CombatSide::Enemy => "▼",
                };
                let spill = if *spilled { " · SPILL!" } else { "" };
                self.clash_badge = Some(format!("{arrow} ★ EXTRA STRIKE −{raw_dmg}{spill}"));
                self.hitstop_rem = hitstop_dur * 0.85;
                self.camera_shake = 3.5;
            }
            BeatKind::Projectile { .. } => {
                self.hitstop_rem = hitstop_dur * 0.6;
                self.camera_shake = 2.5;
            }
            BeatKind::Fatigue => {
                self.camera_shake = 3.5;
            }
            _ => {}
        }

        // Build rich multi-color per-beat Chronicle segments (NEVER truncating or dropping events!)
        let mut segments: Vec<ChronicleSegment> = Vec::new();
        let push_sep = |segs: &mut Vec<ChronicleSegment>| {
            if !segs.is_empty() {
                segs.push(ChronicleSegment {
                    text: " · ".into(),
                    tone: ChronicleTone::Neutral,
                });
            }
        };

        for ev in &beat.events {
            match ev {
                CombatEvent::BattleStart { you, enemy } => {
                    self.you = you.clone();
                    self.enemy = enemy.clone();
                }
                CombatEvent::TurnStart { turn } => {
                    self.current_turn = *turn;
                }
                CombatEvent::FrontClash {
                    turn,
                    you_uid,
                    enemy_uid,
                    ..
                } => {
                    self.current_turn = *turn;
                    let yn = self.unit_name(CombatSide::You, *you_uid);
                    let en = self.unit_name(CombatSide::Enemy, *enemy_uid);
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: yn,
                        tone: ChronicleTone::YourUnit,
                    });
                    segments.push(ChronicleSegment {
                        text: " vs ".into(),
                        tone: ChronicleTone::Clash,
                    });
                    segments.push(ChronicleSegment {
                        text: en,
                        tone: ChronicleTone::FoeUnit,
                    });
                }
                CombatEvent::ExtraStrike {
                    turn,
                    side,
                    attacker_uid,
                    target_uid,
                    strike_number,
                    spilled,
                    ..
                } => {
                    self.current_turn = *turn;
                    let an = self.unit_name(*side, *attacker_uid);
                    let tn = self.unit_name(side.opponent(), *target_uid);
                    let sp = if *spilled { " spill" } else { "" };
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: an,
                        tone: Self::unit_tone(*side),
                    });
                    segments.push(ChronicleSegment {
                        text: format!(" ★#{strike_number} → "),
                        tone: ChronicleTone::Clash,
                    });
                    segments.push(ChronicleSegment {
                        text: format!("{tn}{sp}"),
                        tone: Self::unit_tone(side.opponent()),
                    });
                }
                CombatEvent::AbilityShot {
                    side,
                    source_uid,
                    target_side,
                    target_uid,
                    label,
                    ..
                } => {
                    let base = self.unit_base_name(*side, *source_uid);
                    let sn = self.unit_name(*side, *source_uid);
                    let tn = self.unit_name(*target_side, *target_uid);
                    // Omit redundant "(Bannerman Shot)" tag when it merely repeats the shooter's name!
                    let redundant = label.to_lowercase().contains(&base.to_lowercase())
                        || label.ends_with(" Shot");
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: sn,
                        tone: Self::unit_tone(*side),
                    });
                    if redundant {
                        segments.push(ChronicleSegment {
                            text: " → ".into(),
                            tone: ChronicleTone::Neutral,
                        });
                    } else {
                        segments.push(ChronicleSegment {
                            text: format!(" ({label}) → "),
                            tone: ChronicleTone::Neutral,
                        });
                    }
                    segments.push(ChronicleSegment {
                        text: tn,
                        tone: Self::unit_tone(*target_side),
                    });
                }
                CombatEvent::AuraAdded {
                    side,
                    target_uid,
                    aura,
                    total_charges,
                    ..
                } => {
                    let uname = {
                        let board = self.board_mut(*side);
                        if let Some(u) = board.iter_mut().find(|u| u.uid == *target_uid) {
                            match aura {
                                UnitAuraKind::Shield => u.auras.shield = *total_charges,
                                UnitAuraKind::Thorns => u.auras.thorns = *total_charges,
                                UnitAuraKind::Hex => u.auras.hex = *total_charges,
                            }
                            Some(self.unit_name(*side, *target_uid))
                        } else {
                            None
                        }
                    };
                    if let Some(uname) = uname {
                        self.aura_pulses.insert((*side, *target_uid), (*aura, 1.0));
                        self.spawn_popup(
                            format!("◈ {} ×{total_charges}", aura.name()),
                            *side,
                            *target_uid,
                            PopupStyle::ShieldBlock,
                            false,
                        );
                        push_sep(&mut segments);
                        segments.push(ChronicleSegment {
                            text: format!("{uname} "),
                            tone: Self::unit_tone(*side),
                        });
                        segments.push(ChronicleSegment {
                            text: format!("+◈ {} ×{total_charges}", aura.name()),
                            tone: ChronicleTone::Aura,
                        });
                    }
                }
                CombatEvent::AuraTriggered {
                    side,
                    target_uid,
                    aura,
                    remaining_charges,
                } => {
                    let uname = {
                        let board = self.board_mut(*side);
                        if let Some(u) = board.iter_mut().find(|u| u.uid == *target_uid) {
                            match aura {
                                UnitAuraKind::Shield => u.auras.shield = *remaining_charges,
                                UnitAuraKind::Thorns => u.auras.thorns = *remaining_charges,
                                UnitAuraKind::Hex => u.auras.hex = *remaining_charges,
                            }
                            Some(self.unit_name(*side, *target_uid))
                        } else {
                            None
                        }
                    };
                    if let Some(uname) = uname {
                        self.aura_pulses.insert((*side, *target_uid), (*aura, 1.0));
                        let tag = match aura {
                            UnitAuraKind::Shield => "◈ BLOCKED",
                            UnitAuraKind::Thorns => "◈ THORNS",
                            UnitAuraKind::Hex => "◈ HEX −2",
                        };
                        self.spawn_popup(tag, *side, *target_uid, PopupStyle::ShieldBlock, false);
                        push_sep(&mut segments);
                        segments.push(ChronicleSegment {
                            text: format!("{tag} ({uname})"),
                            tone: ChronicleTone::Aura,
                        });
                    }
                }
                CombatEvent::TeamAuraTriggered { side, aura, amount } => {
                    let who = if *side == CombatSide::You {
                        "Your"
                    } else {
                        "Enemy"
                    };
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: format!("{who} ✦ {} ({amount})", aura.name()),
                        tone: ChronicleTone::Aura,
                    });
                }
                CombatEvent::Damage {
                    target_side,
                    target_uid,
                    amount,
                    remaining_hp,
                    ..
                } => {
                    let uname = {
                        let board = self.board_mut(*target_side);
                        if let Some(u) = board.iter_mut().find(|u| u.uid == *target_uid) {
                            u.hp = *remaining_hp;
                            Some(self.unit_name(*target_side, *target_uid))
                        } else {
                            None
                        }
                    };
                    if let Some(uname) = uname {
                        self.hit_flashes.insert((*target_side, *target_uid), 1.0);
                        let recoil_y = match target_side {
                            CombatSide::Enemy => -22.0,
                            CombatSide::You => 22.0,
                        };
                        self.recoil_offsets
                            .insert((*target_side, *target_uid), Vec2::new(0.0, recoil_y));
                        if *amount > 0 {
                            let lethal = *remaining_hp <= 0;
                            let txt = if lethal {
                                format!("−{amount} ★")
                            } else {
                                format!("−{amount}")
                            };
                            self.spawn_popup(
                                txt,
                                *target_side,
                                *target_uid,
                                if lethal {
                                    PopupStyle::LethalDamage
                                } else {
                                    PopupStyle::Damage
                                },
                                *amount >= 8 || lethal,
                            );
                            push_sep(&mut segments);
                            segments.push(ChronicleSegment {
                                text: format!("{uname} −{amount}"),
                                tone: if lethal {
                                    ChronicleTone::Death
                                } else {
                                    ChronicleTone::Damage
                                },
                            });
                        }
                    }
                }
                CombatEvent::Heal {
                    side,
                    target_uid,
                    amount,
                    new_hp,
                } => {
                    let uname = {
                        let board = self.board_mut(*side);
                        if let Some(u) = board.iter_mut().find(|u| u.uid == *target_uid) {
                            u.hp = *new_hp;
                            if *new_hp > u.max_hp {
                                u.max_hp = *new_hp;
                            }
                            Some(self.unit_name(*side, *target_uid))
                        } else {
                            None
                        }
                    };
                    if let Some(uname) = uname {
                        self.buff_pulses.insert((*side, *target_uid), 1.0);
                        self.spawn_popup(
                            format!("+{amount} HP"),
                            *side,
                            *target_uid,
                            PopupStyle::Buff,
                            false,
                        );
                        push_sep(&mut segments);
                        segments.push(ChronicleSegment {
                            text: format!("{uname} +{amount} HP"),
                            tone: ChronicleTone::Buff,
                        });
                    }
                }
                CombatEvent::StatBuff {
                    side,
                    target_uid,
                    pwr_delta,
                    hp_delta,
                    new_pwr,
                    new_hp,
                } => {
                    let uname = {
                        let board = self.board_mut(*side);
                        if let Some(u) = board.iter_mut().find(|u| u.uid == *target_uid) {
                            u.pwr = *new_pwr;
                            u.hp = *new_hp;
                            if *new_hp > u.max_hp {
                                u.max_hp = *new_hp;
                            }
                            Some(self.unit_name(*side, *target_uid))
                        } else {
                            None
                        }
                    };
                    if let Some(uname) = uname {
                        self.buff_pulses.insert((*side, *target_uid), 1.0);
                        let delta = format_stat_delta(*pwr_delta, *hp_delta);
                        self.spawn_popup(&delta, *side, *target_uid, PopupStyle::Buff, false);
                        push_sep(&mut segments);
                        segments.push(ChronicleSegment {
                            text: format!("{uname} {delta}"),
                            tone: ChronicleTone::Buff,
                        });
                    }
                }
                CombatEvent::UnitSummoned {
                    side, slot, unit, ..
                } => {
                    let name = unit.name.clone();
                    let uid = unit.uid;
                    let pwr = unit.pwr;
                    let hp = unit.hp;
                    let board = self.board_mut(*side);
                    let idx = (*slot).min(board.len());
                    board.insert(idx, unit.clone());
                    self.summon_pops.insert((*side, uid), 1.0);
                    self.spawn_popup(
                        format!("✦ {name} {pwr}/{hp}"),
                        *side,
                        uid,
                        PopupStyle::Summon,
                        false,
                    );
                    let who = if *side == CombatSide::You {
                        "Your"
                    } else {
                        "Enemy"
                    };
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: format!("{who} +{name} {pwr}/{hp}"),
                        tone: ChronicleTone::Summon,
                    });
                }
                CombatEvent::UnitDied {
                    side, uid, name, ..
                } => {
                    let board = self.board_mut(*side);
                    if let Some(u) = board.iter_mut().find(|u| u.uid == *uid) {
                        u.hp = 0;
                    }
                    self.hit_flashes.insert((*side, *uid), 0.9);
                    self.dying_progress.insert((*side, *uid), 0.16);
                    self.total_kills += 1;
                    let who = if *side == CombatSide::You {
                        "Your"
                    } else {
                        "Enemy"
                    };
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: format!("{who} {name} fell"),
                        tone: ChronicleTone::Death,
                    });
                }
                CombatEvent::BoardSlide { side, order } => {
                    let board = self.board_mut(*side);
                    let mut reordered = Vec::with_capacity(order.len());
                    for uid in order {
                        if let Some(pos) = board.iter().position(|u| u.uid == *uid) {
                            reordered.push(board.remove(pos));
                        }
                    }
                    *board = reordered;
                    self.dying_progress
                        .retain(|(s, uid), _| *s != *side || order.contains(uid));
                }
                CombatEvent::Fatigue { turn, damage } => {
                    self.current_turn = *turn;
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: format!("Fatigue −{damage} all"),
                        tone: ChronicleTone::Damage,
                    });
                }
                CombatEvent::BattleEnd { outcome, turns } => {
                    let verdict = match outcome {
                        CombatOutcome::Victory => "★ VICTORY",
                        CombatOutcome::Defeat => "DEFEAT (−1 Life)",
                        CombatOutcome::Draw => "DRAW (0 Lives Lost)",
                    };
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: format!("{verdict} in {turns} turns"),
                        tone: ChronicleTone::Clash,
                    });
                }
                CombatEvent::IdeasCopied {
                    side,
                    copier_uid,
                    from_name,
                    ..
                } => {
                    self.buff_pulses.insert((*side, *copier_uid), 1.0);
                    self.spawn_popup(
                        format!("Copied {from_name}"),
                        *side,
                        *copier_uid,
                        PopupStyle::Info,
                        false,
                    );
                    let who = self.unit_name(*side, *copier_uid);
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: format!("{who} copied {from_name}"),
                        tone: ChronicleTone::Neutral,
                    });
                }
                CombatEvent::NextShopGoldBonus { amount, .. } => {
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: format!("+{amount}g next shop"),
                        tone: ChronicleTone::Clash,
                    });
                }
                CombatEvent::PermanentHpGained { amount, .. } => {
                    push_sep(&mut segments);
                    segments.push(ChronicleSegment {
                        text: format!("Vampire +{amount} perm HP"),
                        tone: ChronicleTone::Buff,
                    });
                }
            }
        }

        if !segments.is_empty() {
            self.chronicle.push(ChronicleEntry {
                turn: self.current_turn,
                segments,
            });
        }
    }

    pub fn team_auras_for(&self, side: CombatSide, run: &CoreRunState) -> Vec<TeamAuraKind> {
        let board = match side {
            CombatSide::You => &self.you,
            CombatSide::Enemy => &self.enemy,
        };
        let mut out = Vec::new();
        for u in board {
            if u.hp <= 0 {
                continue;
            }
            for cid in [Some(u.card_id.as_str()), u.graft_card_id.as_deref()]
                .into_iter()
                .flatten()
            {
                if let Some(def) = run.catalog.card(cid) {
                    for ab in &def.combat_abilities {
                        match ab {
                            CoreAbility::TeamArmor { .. } => {
                                if !out.contains(&TeamAuraKind::Armor) {
                                    out.push(TeamAuraKind::Armor);
                                }
                            }
                            CoreAbility::TeamVengeance { .. } => {
                                if !out.contains(&TeamAuraKind::Vengeance) {
                                    out.push(TeamAuraKind::Vengeance);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        out
    }
}

/// Evaluates a quadratic Bézier curve at `t` with a crisp perpendicular arc lift so backline
/// ranged projectiles visibly arc across the table instead of forming static red dots.
pub fn projectile_arc_point(src: Vec2, dst: Vec2, t: f32) -> Vec2 {
    let mid = (src + dst) * 0.5;
    let delta = dst - src;
    let dist = delta.length();
    // Keep cross-board backline shots streaking cleanly through the open midline corridor
    // (`y ≈ 405..443`) without climbing onto adjacent cards' idea boxes!
    let bow = if delta.x.abs() > 80.0 {
        (dist * 0.035).clamp(12.0, 24.0)
    } else {
        (dist * 0.22).clamp(20.0, 44.0)
    };
    let perp = if dist > 1.0 {
        let mut n = Vec2::new(-delta.y, delta.x) / dist;
        if delta.x.abs() > 80.0 && n.y < 0.0 {
            n = -n;
        }
        n * bow
    } else {
        Vec2::new(bow, 0.0)
    };
    let ctrl = mid + perp;
    let inv = 1.0 - t;
    src * (inv * inv) + ctrl * (2.0 * inv * t) + dst * (t * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_combat::{CombatUnitSpec, fight_queue_clash};
    use crate::core_run::CoreRunState;

    #[test]
    fn combat_beats_group_clash_and_spawn_actual_damage_popups_and_chronicle() {
        let mut run = CoreRunState::new(0xBEEF);
        let knight = run.alloc_unit("knight", false);
        let archer = run.alloc_unit("archer", false);
        let enemy = run.alloc_unit("dual_wielder", false);
        let you_specs: Vec<CombatUnitSpec> = vec![
            knight.to_combat_spec(&run.catalog),
            archer.to_combat_spec(&run.catalog),
        ];
        let enemy_specs: Vec<CombatUnitSpec> = vec![enemy.to_combat_spec(&run.catalog)];
        let report = fight_queue_clash(&you_specs, &enemy_specs);
        let mut pb = CombatPlaybackState::from_report(1, "Test Ghost".into(), false, report, false);

        assert!(
            pb.beats.len() < pb.report.events.len(),
            "causal beat grouping must coalesce coupled clash/damage events (beats={} events={})",
            pb.beats.len(),
            pb.report.events.len()
        );

        let mut saw_popup = false;
        while !pb.finished {
            pb.step_one_beat();
            if !pb.popups.is_empty() {
                saw_popup = true;
            }
        }
        assert!(saw_popup, "damage/aura beats must spawn target-anchored floating popups");
        assert!(
            !pb.chronicle.is_empty(),
            "completed fight must produce archival Chronicle entries"
        );
    }
}
