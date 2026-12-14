//! Presentation-clock battle choreography & Chain Settlement clash staging.
//! Reads `Game::elapsed` relative to `battle_ui::duration` without ever mutating
//! the sealed `Timeline`, so Skip, Back, Jump, Review, and journal replay stay
//! 100% deterministic.

use super::*;
use bevy::prelude::{Vec2, default};

pub(super) const EMBER: u32 = 0xff624e;
pub(super) const VIOLET: u32 = 0xcf7ef5;
pub(super) const AMBER: u32 = 0xffa64d;
pub(super) const CYAN: u32 = 0x6cd4ff;
pub(super) const GOLD_BRIGHT: u32 = 0xffe078;

/// Normalized presentation progress for the active tick or settlement clash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BeatPhase {
    /// Progress `0.0..=1.0` within the current beat.
    pub norm: f32,
    /// True when playback is paused/stepped/inspected (shows crisp resolved showcase).
    pub static_showcase: bool,
}

impl BeatPhase {
    pub(super) fn from_game(g: &Game, t: &Timeline) -> Self {
        if g.playback.paused {
            Self {
                norm: 0.80,
                static_showcase: true,
            }
        } else if g.elapsed <= 0.001 {
            Self {
                norm: 0.0,
                static_showcase: false,
            }
        } else {
            let dur = duration(t, &g.playback).max(0.05);
            Self {
                norm: (g.elapsed / dur).clamp(0.0, 1.0),
                static_showcase: false,
            }
        }
    }
}

/// Visual highlight/pulse intensities for HUD resource & score plaques.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct HudPulse {
    pub damage: [f32; 2],
    pub shield: [f32; 2],
    pub shield_shatter: [bool; 2],
    pub mana: [f32; 2],
    pub charge: [f32; 2],
    pub score: [f32; 2],
    /// Settlement stage badge for center spine clarity (`None` on non-settlement ticks).
    pub settlement_phase: Option<SettlementStage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SettlementStage {
    ShieldClash,
    ScoreStrike,
    Resolved,
}

/// Staged presentation state produced from the sealed tick + presentation clock.
pub(super) struct StagedView {
    pub display: Snapshot,
    pub chain_dmg: [u32; 2],
    pub pulse: HudPulse,
}

// ---------------------------------------------------------------------------
// Shared design-space anchors (1920×1080) aligning beams, deltas & HUD pills
// ---------------------------------------------------------------------------

pub(super) fn header_pill(side: usize, slot_idx: usize) -> Area {
    let base_x = if side == 0 { 34. } else { 1052. };
    Area(base_x + 172. + slot_idx as f32 * 168., 6., 158., 44.)
}

pub(super) fn damage_anchor(side: usize) -> Vec2 {
    let p = header_pill(side, 0);
    Vec2::new(p.center().x, p.1 + p.3)
}

pub(super) fn shield_anchor(side: usize) -> Vec2 {
    let p = header_pill(side, 1);
    Vec2::new(p.center().x, p.1 + p.3)
}

pub(super) fn mana_anchor(side: usize) -> Vec2 {
    let p = header_pill(side, 2);
    Vec2::new(p.center().x, p.1 + p.3)
}

pub(super) fn charge_anchor(side: usize) -> Vec2 {
    let p = header_pill(side, 3);
    Vec2::new(p.center().x, p.1 + p.3)
}

pub(super) fn score_anchor(side: usize) -> Vec2 {
    Vec2::new(if side == 0 { 900. } else { 1020. }, 150.)
}

/// Anchors pool deltas cleanly below the `y = 0..98` header + caption bar,
/// stacking downward by slot index so `layout_deltas` never pushes a chip over header pills.
fn delta_below_slot(pill: Area, stack_slot: usize, static_showcase: bool) -> Vec2 {
    let base_y = if static_showcase { 126. } else { 156. };
    Vec2::new(pill.center().x, base_y + stack_slot as f32 * 38.)
}

fn card_delta_anchor(side: usize, cell: usize) -> Vec2 {
    let a = square(side == 1, cell);
    Vec2::new(a.center().x, a.1 + a.3 - 38.)
}

fn adjacent(a: usize, b: usize) -> bool {
    let (ax, ay) = ((a % 4) as i32, (a / 4) as i32);
    let (bx, by) = ((b % 4) as i32, (b / 4) as i32);
    (ax - bx).abs() + (ay - by).abs() == 1
}

/// Computes staged HUD snapshots and emits 3D CardFx, board chain connectors,
/// typed directional beams, and non-overlapping floating deltas onto `s`.
pub(super) fn stage(g: &Game, t: &Timeline, s: &mut Scene) -> StagedView {
    let p = &g.playback;
    let cursor = p.cursor;
    let seen = &t.ticks[..cursor];
    let phase = BeatPhase::from_game(g, t);

    let Some(tick) = seen.last() else {
        // Opening state (cursor == 0): softly illuminate entry card and global/side auras.
        let entry = ENTRIES[0].0;
        for side in 0..2 {
            if t.start[side].board[entry].is_some() {
                s.set_card_fx(
                    square(side == 1, entry),
                    CardFx {
                        z_lift: 0.24,
                        glow: 0.85,
                        scale: 1.02,
                        ..default()
                    },
                );
            }
        }
        for src in &t.auras {
            let a = square(src.at.side == 1, src.at.cell);
            let mut fx = s.card_fx_for(a);
            fx.glow = fx.glow.max(0.55);
            s.set_card_fx(a, fx);
        }
        return StagedView {
            display: t.start,
            chain_dmg: [0, 0],
            pulse: HudPulse::default(),
        };
    };

    // Draw board chain-flow connectors for the current chain on both boards.
    emit_chain_connectors(s, seen, tick);

    if tick.settlement() {
        stage_settlement(tick, phase, s)
    } else {
        stage_active_tick(tick, phase, s)
    }
}

fn emit_chain_connectors(s: &mut Scene, seen: &[Tick], tick: &Tick) {
    let start = seen
        .iter()
        .rposition(|step| step.chain != tick.chain)
        .map_or(0, |i| i + 1);
    let chain_steps = &seen[start..];
    let chain_idx = tick.chain.min(3) as u8;

    for side in 0..2 {
        let mut prev: Option<usize> = None;
        for step in chain_steps {
            if let Some(cell) = step.actors[side] {
                if let Some(from_cell) = prev {
                    let from = square(side == 1, from_cell).center();
                    let to = square(side == 1, cell).center();
                    let is_latest = tick.actors[side] == Some(cell);
                    s.board_connector(
                        from,
                        to,
                        if is_latest { GOLD } else { 0x9b7e4b },
                        if is_latest { 0.85 } else { 0.25 },
                        !adjacent(from_cell, cell),
                        chain_idx,
                    );
                }
                prev = Some(cell);
            }
        }
        if !tick.settlement()
            && let (Some(curr), Some(next)) = (tick.actors[side], tick.next[side])
        {
            let from = square(side == 1, curr).center();
            let to = square(side == 1, next).center();
            s.board_connector(
                from,
                to,
                [BLUE, ROSE][side],
                1.0,
                !adjacent(curr, next),
                chain_idx,
            );
        }
    }
}

fn stage_active_tick(tick: &Tick, phase: BeatPhase, s: &mut Scene) -> StagedView {
    let t = phase.norm;
    let landed = phase.static_showcase || t >= 0.54;
    let display = if landed { tick.after } else { tick.before };
    let chain_dmg = display.map(|side| side.damage);
    let mut pulse = HudPulse::default();

    // Sub-beat 1: Actor lift, warm brass glow, and directional lunge.
    let actor_env = if phase.static_showcase {
        0.85
    } else if t < 0.20 {
        (t / 0.20).clamp(0.0, 1.0)
    } else if t < 0.76 {
        1.0
    } else {
        (1.0 - (t - 0.76) / 0.24).clamp(0.0, 1.0)
    };

    // Sub-beat 2: Typed directional beams.
    let beam_prog = if phase.static_showcase {
        0.78
    } else {
        ((t - 0.16) / 0.46).clamp(0.0, 1.0)
    };

    // Sub-beat 3: Hit flash & micro-shake envelope on impacted targets.
    let impact_env = if phase.static_showcase {
        0.42
    } else if t < 0.50 {
        0.0
    } else {
        (1.0 - (t - 0.50) / 0.38).clamp(0.0, 1.0)
    };

    // Sub-beat 4: Floating resource/status deltas.
    let delta_prog = if phase.static_showcase {
        Some(0.0)
    } else if t < 0.50 {
        return finish_pre_impact_active(tick, display, chain_dmg, actor_env, beam_prog, s);
    } else {
        Some(((t - 0.50) / 0.48).clamp(0.0, 1.0))
    };

    apply_actor_poses(tick, actor_env, s);
    emit_active_beams(tick, beam_prog, s);
    emit_active_impacts_and_deltas(
        tick,
        impact_env,
        delta_prog,
        phase.static_showcase,
        &mut pulse,
        s,
    );

    StagedView {
        display,
        chain_dmg,
        pulse,
    }
}

fn finish_pre_impact_active(
    tick: &Tick,
    display: Snapshot,
    chain_dmg: [u32; 2],
    actor_env: f32,
    beam_prog: f32,
    s: &mut Scene,
) -> StagedView {
    apply_actor_poses(tick, actor_env, s);
    emit_active_beams(tick, beam_prog, s);
    StagedView {
        display,
        chain_dmg,
        pulse: HudPulse::default(),
    }
}

fn apply_actor_poses(tick: &Tick, env: f32, s: &mut Scene) {
    for side in 0..2 {
        let actor_cell = tick.actors[side];
        for cell in 0..12 {
            if tick.after[side].board[cell].is_none() {
                continue;
            }
            let a = square(side == 1, cell);
            if actor_cell == Some(cell) {
                let mut lunge = Vec2::new(if side == 0 { 10. } else { -10. }, -6.) * env;
                if let Some(next_cell) = tick.next[side] {
                    let dir =
                        (square(side == 1, next_cell).center() - a.center()).normalize_or_zero();
                    lunge = (lunge + dir * 6.0 * env) * 0.65;
                }
                s.set_card_fx(
                    a,
                    CardFx {
                        z_lift: 0.64 * env,
                        lunge,
                        hit_flash: 0.0,
                        shake: 0.0,
                        dim: 0.0,
                        scale: 1.0 + 0.045 * env,
                        glow: 0.95 * env,
                    },
                );
            } else {
                // Keep inactive cards readable while letting active actors pop clearly.
                s.set_card_fx(
                    a,
                    CardFx {
                        dim: 0.16 * env,
                        ..default()
                    },
                );
            }
        }
    }
}

fn emit_active_beams(tick: &Tick, progress: f32, s: &mut Scene) {
    if progress <= 0.01 {
        return;
    }
    // 1. Golden chain handoff beam along board links.
    for side in 0..2 {
        if let (Some(curr), Some(next)) = (tick.actors[side], tick.next[side]) {
            s.beam(Beam {
                from: square(side == 1, curr).center(),
                to: square(side == 1, next).center(),
                kind: BeamKind::Handoff,
                progress,
                color: Some(GOLD),
                label: None,
            });
        }
    }

    // 2. Typed directional beams for every effect in the tick.
    for e in &tick.events {
        let Some(src) = e.source else { continue };
        let from = square(src.at.side == 1, src.at.cell).center();
        let tint = ink(src.id);
        match e.effect {
            Effect::Damage(n) if n > 0 => {
                s.beam(Beam {
                    from,
                    to: damage_anchor(e.side),
                    kind: BeamKind::Damage,
                    progress,
                    color: Some(EMBER),
                    label: None,
                });
            }
            Effect::Shield(n) if n > 0 => {
                s.beam(Beam {
                    from,
                    to: shield_anchor(e.side),
                    kind: BeamKind::Buff,
                    progress,
                    color: Some(GREEN),
                    label: None,
                });
            }
            Effect::Mana(n) if n > 0 => {
                s.beam(Beam {
                    from,
                    to: mana_anchor(e.side),
                    kind: BeamKind::Buff,
                    progress,
                    color: Some(BLUE),
                    label: None,
                });
            }
            Effect::Charge(n) if n > 0 => {
                s.beam(Beam {
                    from,
                    to: charge_anchor(e.side),
                    kind: BeamKind::Buff,
                    progress,
                    color: Some(GOLD),
                    label: None,
                });
            }
            Effect::Curse(n) => {
                if let Some(target) = e.target {
                    s.beam(Beam {
                        from,
                        to: square(target.side == 1, target.cell).center(),
                        kind: BeamKind::Curse,
                        progress,
                        color: Some(VIOLET),
                        label: Some(format!("−{n} V")),
                    });
                }
            }
            Effect::BreakShield(n) if n > 0 => {
                let opp = 1 - e.side;
                s.beam(Beam {
                    from,
                    to: shield_anchor(opp),
                    kind: BeamKind::BreakShield,
                    progress,
                    color: Some(AMBER),
                    label: Some(format!("−{n} Shield")),
                });
            }
            Effect::StealMana(n) if n > 0 => {
                let opp = 1 - e.side;
                s.beam(Beam {
                    from: mana_anchor(opp),
                    to: from,
                    kind: BeamKind::Steal,
                    progress,
                    color: Some(BLUE),
                    label: Some(format!("Steal {n}")),
                });
            }
            Effect::Grow(n) | Effect::Temporary(n) | Effect::SetValue(n) | Effect::CopyValue(n)
                if n > 0 =>
            {
                if let Some(target) = e.target
                    && target != src.at
                {
                    s.beam(Beam {
                        from,
                        to: square(target.side == 1, target.cell).center(),
                        kind: BeamKind::Buff,
                        progress,
                        color: Some(tint),
                        label: None,
                    });
                }
            }
            Effect::Double => {
                if let Some(target) = e.target
                    && target != src.at
                {
                    s.beam(Beam {
                        from,
                        to: square(target.side == 1, target.cell).center(),
                        kind: BeamKind::Buff,
                        progress,
                        color: Some(GOLD),
                        label: Some("2× V".into()),
                    });
                }
            }
            _ => {}
        }
    }
}

fn emit_active_impacts_and_deltas(
    tick: &Tick,
    impact: f32,
    delta_prog: Option<f32>,
    static_showcase: bool,
    pulse: &mut HudPulse,
    s: &mut Scene,
) {
    let mut pill_slots = [[0usize; 4]; 2];
    let mut push_pill_delta =
        |s: &mut Scene, side: usize, slot_idx: usize, text: String, col: u32| {
            let k = pill_slots[side][slot_idx];
            pill_slots[side][slot_idx] += 1;
            s.delta(
                delta_below_slot(header_pill(side, slot_idx), k, static_showcase),
                text,
                col,
                delta_prog,
            );
        };

    let bump_card = |s: &mut Scene, target: Target, flash: f32, shake: f32, glow: f32| {
        let a = square(target.side == 1, target.cell);
        let mut fx = s.card_fx_for(a);
        fx.hit_flash = fx.hit_flash.max(flash);
        fx.shake = fx.shake.max(shake);
        fx.glow = fx.glow.max(glow);
        fx.dim = 0.0;
        s.set_card_fx(a, fx);
    };

    for e in &tick.events {
        let side = e.side;
        match e.effect {
            Effect::Damage(n) if n > 0 => {
                pulse.damage[side] = pulse.damage[side].max(impact);
                push_pill_delta(s, side, 0, format!("+{n} Dmg"), EMBER);
            }
            Effect::Shield(n) if n > 0 => {
                pulse.shield[side] = pulse.shield[side].max(impact);
                push_pill_delta(s, side, 1, format!("+{n} Shield"), GREEN);
            }
            Effect::Mana(n) if n > 0 => {
                pulse.mana[side] = pulse.mana[side].max(impact);
                push_pill_delta(s, side, 2, format!("+{n} Mana"), BLUE);
            }
            Effect::Charge(n) if n > 0 => {
                pulse.charge[side] = pulse.charge[side].max(impact);
                push_pill_delta(s, side, 3, format!("+{n} Charge"), GOLD);
            }
            Effect::SpendMana(n) if n > 0 => {
                pulse.mana[side] = pulse.mana[side].max(impact * 0.65);
                push_pill_delta(s, side, 2, format!("−{n} Mana"), 0x9ab4d6);
            }
            Effect::SpendCharge(n) if n > 0 => {
                pulse.charge[side] = pulse.charge[side].max(impact * 0.65);
                push_pill_delta(s, side, 3, format!("−{n} Charge"), 0xd9b879);
            }
            Effect::SpendShield(n) if n > 0 => {
                pulse.shield[side] = pulse.shield[side].max(impact * 0.65);
                push_pill_delta(s, side, 1, format!("−{n} Shield"), 0x91c7a4);
            }
            Effect::BreakShield(n) if n > 0 => {
                let opp = 1 - side;
                pulse.shield[opp] = pulse.shield[opp].max(impact);
                if tick.before[opp].shield > 0 && tick.after[opp].shield == 0 {
                    pulse.shield_shatter[opp] = true;
                }
                push_pill_delta(s, opp, 1, format!("−{n} Shield"), AMBER);
            }
            Effect::StealMana(n) if n > 0 => {
                let opp = 1 - side;
                pulse.mana[opp] = pulse.mana[opp].max(impact);
                pulse.mana[side] = pulse.mana[side].max(impact);
                push_pill_delta(s, opp, 2, format!("−{n} Mana"), ROSE);
                push_pill_delta(s, side, 2, format!("+{n} Mana"), BLUE);
            }
            Effect::Curse(n) => {
                if let Some(target) = e.target {
                    bump_card(s, target, 0.85 * impact, 6.5 * impact, 0.5 * impact);
                    s.delta(
                        card_delta_anchor(target.side, target.cell),
                        format!("−{n} V"),
                        VIOLET,
                        delta_prog,
                    );
                }
            }
            Effect::Grow(n) if n > 0 => {
                if let Some(target) = e.target {
                    bump_card(s, target, 0.32 * impact, 0.0, 0.85 * impact);
                    s.delta(
                        card_delta_anchor(target.side, target.cell),
                        format!("+{n} V"),
                        GREEN,
                        delta_prog,
                    );
                }
            }
            Effect::Temporary(n) if n > 0 => {
                if let Some(target) = e.target {
                    bump_card(s, target, 0.28 * impact, 0.0, 0.80 * impact);
                    s.delta(
                        card_delta_anchor(target.side, target.cell),
                        format!("+{n} V"),
                        GOLD,
                        delta_prog,
                    );
                }
            }
            Effect::Expire(n) if n > 0 => {
                if let Some(target) = e.target {
                    s.delta(
                        card_delta_anchor(target.side, target.cell),
                        format!("−{n} V"),
                        MUTED,
                        delta_prog,
                    );
                }
            }
            Effect::Double => {
                if let Some(target) = e.target {
                    bump_card(s, target, 0.42 * impact, 0.0, 0.95 * impact);
                    s.delta(
                        card_delta_anchor(target.side, target.cell),
                        "2× V",
                        GOLD,
                        delta_prog,
                    );
                }
            }
            Effect::SetValue(n) => {
                if let Some(target) = e.target {
                    bump_card(s, target, 0.30 * impact, 0.0, 0.70 * impact);
                    s.delta(
                        card_delta_anchor(target.side, target.cell),
                        format!("V = {n}"),
                        GOLD,
                        delta_prog,
                    );
                }
            }
            Effect::CopyValue(n) => {
                if let Some(src) = e.source {
                    bump_card(s, src.at, 0.25 * impact, 0.0, 0.70 * impact);
                    s.delta(
                        card_delta_anchor(src.at.side, src.at.cell),
                        format!("V = {n}"),
                        BLUE,
                        delta_prog,
                    );
                }
            }
            Effect::MissingMana(n) => {
                if let Some(src) = e.source {
                    bump_card(s, src.at, 0.20 * impact, 3.0 * impact, 0.0);
                    s.delta(
                        card_delta_anchor(src.at.side, src.at.cell),
                        format!("Needs {n} Mana"),
                        ROSE,
                        delta_prog,
                    );
                }
            }
            Effect::MissingCharge(n) => {
                if let Some(src) = e.source {
                    bump_card(s, src.at, 0.20 * impact, 3.0 * impact, 0.0);
                    s.delta(
                        card_delta_anchor(src.at.side, src.at.cell),
                        format!("Needs {n} Charge"),
                        ROSE,
                        delta_prog,
                    );
                }
            }
            Effect::NotFirst => {
                if let Some(src) = e.source {
                    s.delta(
                        card_delta_anchor(src.at.side, src.at.cell),
                        "Not First",
                        MUTED,
                        delta_prog,
                    );
                }
            }
            Effect::NotLast => {
                if let Some(src) = e.source {
                    s.delta(
                        card_delta_anchor(src.at.side, src.at.cell),
                        "Not Last",
                        MUTED,
                        delta_prog,
                    );
                }
            }
            Effect::NoTarget => {
                if let Some(src) = e.source {
                    s.delta(
                        card_delta_anchor(src.at.side, src.at.cell),
                        "No Target",
                        MUTED,
                        delta_prog,
                    );
                }
            }
            _ => {}
        }
    }
}

fn stage_settlement(tick: &Tick, phase: BeatPhase, s: &mut Scene) -> StagedView {
    let t = phase.norm;
    let shield_landed = phase.static_showcase || t >= 0.36;
    let score_landed = phase.static_showcase || t >= 0.78;

    let mut display = tick.before;
    let mut chain_dmg = tick.before.map(|side| side.damage);

    if shield_landed {
        for side in 0..2 {
            display[side].board = tick.after[side].board;
            display[side].shield = tick.after[side].shield;
            display[side].blocked = tick.after[side].blocked;
            display[side].charge = tick.after[side].charge;
            if !phase.static_showcase && !score_landed {
                // Show remaining unblocked Chain Damage poised to launch into Total Score.
                let opp = 1 - side;
                let blocked = tick.after[opp].blocked - tick.before[opp].blocked;
                chain_dmg[side] = tick.before[side].damage.saturating_sub(blocked);
            }
        }
    }
    if score_landed {
        for (side, slot) in display.iter_mut().enumerate() {
            slot.score = tick.after[side].score;
        }
        // Keep the chain's raw attack total readable once settled (matches `log::raw`).
        chain_dmg = tick.before.map(|side| side.damage);
    }

    let mut pulse = HudPulse {
        settlement_phase: Some(if phase.static_showcase {
            SettlementStage::Resolved
        } else if t < 0.48 {
            SettlementStage::ShieldClash
        } else {
            SettlementStage::ScoreStrike
        }),
        ..default()
    };

    // Phase 1: Shield Block / Shatter (0.04..0.44 in live, 0.78 in static showcase).
    let p1_prog = if phase.static_showcase {
        0.78
    } else if t <= 0.56 {
        ((t - 0.04) / 0.36).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let p1_impact = if phase.static_showcase {
        0.72
    } else if !(0.34..=0.62).contains(&t) {
        0.0
    } else {
        (1.0 - (t - 0.34) / 0.28).clamp(0.0, 1.0)
    };
    let p1_delta_prog = if phase.static_showcase {
        Some(0.0)
    } else if t >= 0.34 {
        Some(((t - 0.34) / 0.42).clamp(0.0, 1.0))
    } else {
        None
    };

    // Phase 2: Unblocked Damage -> Total Score (0.48..0.88 in live, 0.84 in static showcase).
    let p2_prog = if phase.static_showcase {
        0.84
    } else if t >= 0.46 {
        ((t - 0.46) / 0.36).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let p2_impact = if phase.static_showcase {
        0.82
    } else if t < 0.74 {
        0.0
    } else {
        (1.0 - (t - 0.74) / 0.26).clamp(0.0, 1.0)
    };
    let p2_delta_prog = if phase.static_showcase {
        Some(0.0)
    } else if t >= 0.74 {
        Some(((t - 0.74) / 0.26).clamp(0.0, 1.0))
    } else {
        None
    };

    for atk in 0..2 {
        let def = 1 - atk;
        let blocked = tick.after[def].blocked - tick.before[def].blocked;
        let scored = tick.after[atk].score - tick.before[atk].score;
        let shattered = tick.before[def].shield > 0 && tick.after[def].shield == 0;

        // Sweep across the open top-lane sky (`y = 210 -> 160`) so 3D arch never clips the top header!
        let clash_origin = Vec2::new(damage_anchor(atk).x, 224.);
        let shield_target = Vec2::new(shield_anchor(def).x, 168.);
        let score_target = score_anchor(atk);

        if blocked > 0 {
            if p1_prog > 0.01 {
                pulse.damage[atk] = pulse.damage[atk].max(0.65);
                s.beam(Beam {
                    from: clash_origin,
                    to: shield_target,
                    kind: BeamKind::SettlementShield,
                    progress: p1_prog,
                    color: Some(if shattered { AMBER } else { CYAN }),
                    label: None,
                });
            }
            if shield_landed {
                pulse.shield[def] = pulse.shield[def].max(p1_impact);
                pulse.shield_shatter[def] = shattered;
                let shield_base_y = if phase.static_showcase { 196. } else { 224. };
                s.delta(
                    Vec2::new(header_pill(def, 1).center().x, shield_base_y),
                    format!("Blocked {blocked}"),
                    GREEN,
                    p1_delta_prog,
                );
                s.delta(
                    Vec2::new(header_pill(def, 1).center().x, shield_base_y + 38.),
                    if shattered {
                        "Shield Shattered".into()
                    } else {
                        format!("−{blocked} Shield")
                    },
                    if shattered { AMBER } else { CYAN },
                    p1_delta_prog,
                );
            }
        }

        if scored > 0 {
            if p2_prog > 0.01 {
                pulse.damage[atk] = pulse.damage[atk].max(0.75);
                s.beam(Beam {
                    from: clash_origin,
                    to: score_target,
                    kind: BeamKind::SettlementScore,
                    progress: p2_prog,
                    color: Some(GOLD_BRIGHT),
                    label: None,
                });
            }
            if score_landed {
                pulse.score[atk] = pulse.score[atk].max(p2_impact);
                let chip_x = if atk == 0 { 816. } else { 1104. };
                let chip_y = if phase.static_showcase { 154. } else { 184. };
                s.delta(
                    Vec2::new(chip_x, chip_y),
                    format!("+{scored} Score"),
                    GOLD_BRIGHT,
                    p2_delta_prog,
                );
            }
        }
    }

    // Surface SunMirror Charge triggers & temporary V expiry cleanly during settlement.
    if shield_landed {
        for e in &tick.events {
            match e.effect {
                Effect::Charge(n) if n > 0 => {
                    pulse.charge[e.side] = pulse.charge[e.side].max(p1_impact);
                    if let Some(src) = e.source
                        && p1_prog > 0.01
                    {
                        s.beam(Beam {
                            from: square(src.at.side == 1, src.at.cell).center(),
                            to: charge_anchor(e.side),
                            kind: BeamKind::Buff,
                            progress: p1_prog,
                            color: Some(GOLD),
                            label: None,
                        });
                    }
                    s.delta(
                        delta_below_slot(header_pill(e.side, 3), 0, phase.static_showcase),
                        format!("+{n} Charge"),
                        GOLD,
                        p1_delta_prog,
                    );
                }
                Effect::Expire(n) if n > 0 => {
                    if let Some(target) = e.target {
                        s.delta(
                            card_delta_anchor(target.side, target.cell),
                            format!("−{n} temp V"),
                            MUTED,
                            p1_delta_prog,
                        );
                    }
                }
                _ => {}
            }
        }
    }

    StagedView {
        display,
        chain_dmg,
        pulse,
    }
}
