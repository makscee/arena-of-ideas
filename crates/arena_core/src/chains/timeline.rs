//! Compiles an Ability Chains [`ChainBattleLog`] into the existing Bevy GPU [`BattleTimeline`]
//! while preserving explicit causal traces and readable causal text badges (`makscee/games#154`, `#160`).
use crate::{
    chains::{
        combat::{CausalEventRecord, ChainBattleLog, ChainBoardSnapshot, ChainWave},
        fusion::ChainUnit,
        roster::AbilityColor,
    },
    director::BattleConfig,
    duel::{Creature, Teams, Unit},
    fusion::FusedUnit,
    tier_one::{Board, Effect, Reaction, Round, State, Status, SummonedUnit, Wave},
    timeline::{BattleTimeline, ScheduledText, StrikeSpec, TextKind},
};
use serde::{Deserialize, Serialize};

/// Summary of compiled Ability Chains playback used by `arenaInspect` and automated Walk tests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainTimelineReport {
    pub total_seconds: f32,
    pub beat_labels: Vec<String>,
    pub causal_events: Vec<CausalEventRecord>,
    pub skeleton_summoned: bool,
    pub outcome: crate::run::ResultKind,
}

fn chain_unit_to_duel_unit(art: usize, u: &ChainUnit) -> Unit {
    let mut fused = FusedUnit::custom(
        u.primary_portrait(),
        Creature {
            power: u.power,
            health: u.health,
        },
        vec![],
        vec![],
        vec![],
    );
    fused.bases = u.portraits.clone();
    if fused.bases.is_empty() {
        fused.bases.push("Caster".into());
    }
    Unit::from_fused(art, fused)
}

fn snapshot_to_board(snap: &ChainBoardSnapshot) -> Board {
    let units = [0, 1].map(|side| {
        snap.units[side]
            .iter()
            .map(|u| {
                let status = Status {
                    shield: u.shield,
                    plague: u.plague,
                    ..Status::default()
                };
                State::from_chain_snapshot(u.base_power, u.base_health, u.health, status)
            })
            .collect::<Vec<_>>()
    });
    Board {
        units,
        order: snap.order.clone(),
        summons_created: 0,
        summons_created_by_side: [0, 0],
    }
}

fn ability_to_visual_effect(ability: AbilityColor, strength: u16, is_skeleton_raise: bool) -> Effect {
    if is_skeleton_raise {
        return Effect::SummonSkeleton;
    }
    match ability {
        AbilityColor::MagicMissile => Effect::MagicMissile(strength),
        AbilityColor::Ricochet => Effect::MagicMissile(strength.max(1)),
        AbilityColor::Plague => Effect::Plague(strength),
        AbilityColor::Shield => Effect::Shield(strength),
        AbilityColor::Betray => Effect::Betray,
        AbilityColor::Swap => Effect::Charge(strength),
        AbilityColor::Feast => Effect::Siphon(strength),
        AbilityColor::Summon => Effect::Summon {
            power: 1,
            health: strength.max(1),
        },
        AbilityColor::BoneCannon => Effect::MagicMissile(strength),
        AbilityColor::Rebirth => Effect::Vitality(strength),
    }
}

fn chain_wave_to_tier_one(w: &ChainWave) -> Wave {
    let reactions = w
        .events
        .iter()
        .map(|ev| Reaction {
            owner: ev.source,
            target: ev.target,
            effect: ability_to_visual_effect(ev.ability, ev.strength, ev.raised_skeleton.is_some()),
        })
        .collect();
    let summoned = w
        .summons
        .iter()
        .map(|s| {
            let mut fused = FusedUnit::custom(
                &s.name,
                Creature {
                    power: s.power,
                    health: s.health,
                },
                vec![],
                vec![],
                vec![],
            );
            fused.bases = vec![s.name.clone()];
            SummonedUnit {
                slot: s.slot,
                unit: Unit::from_fused(s.slot.1, fused),
                summoner: s.summoner,
                at_target: s.slot,
            }
        })
        .collect();
    Wave {
        reactions,
        after: snapshot_to_board(&w.after),
        shared_kill: false,
        summoned,
        transformed: vec![],
        fatigue_level: w.fatigue_level,
        turn_end_tick: w.turn_end_tick,
    }
}

/// Convert an Ability Chains battle log into native `(Teams, Vec<tier_one::Round>)`
/// so Bevy's GPU battle renderer plays the exact combat result with full fidelity.
pub fn chain_log_to_render_data(
    teams: &[Vec<ChainUnit>; 2],
    log: &ChainBattleLog,
) -> (Teams, Vec<Round>) {
    let render_teams: Teams = [0, 1].map(|side| {
        teams[side]
            .iter()
            .enumerate()
            .map(|(art, u)| chain_unit_to_duel_unit(art, u))
            .collect()
    });
    let rounds = log
        .rounds
        .iter()
        .map(|r| Round {
            front: r.front,
            outcome: r.outcome.to_duel_outcome(),
            before: snapshot_to_board(&r.before),
            struck: snapshot_to_board(&r.struck),
            waves: r.waves.iter().map(chain_wave_to_tier_one).collect(),
            stalled: r.stalled,
        })
        .collect();
    (render_teams, rounds)
}

/// Compile a [`ChainBattleLog`] into a seekable [`BattleTimeline`] annotated with causal labels.
pub fn compile_chain_timeline(
    teams: &[Vec<ChainUnit>; 2],
    log: &ChainBattleLog,
    strike: StrikeSpec,
    cfg: BattleConfig,
) -> (Teams, Vec<Round>, BattleTimeline, ChainTimelineReport) {
    let (render_teams, rounds) = chain_log_to_render_data(teams, log);
    let counts = [render_teams[0].len(), render_teams[1].len()];
    let mut timeline = BattleTimeline::compile(&render_teams, counts, &rounds, strike, cfg);

    // Annotate wave beats & add readable causal badges so playback visibly explains WHY each link fired.
    for round in &log.rounds {
        for wave in &round.waves {
            if let Some(first_ev) = wave.events.first()
                && let Some(beat) = timeline.beats.iter_mut().find(|b| {
                    b.round == round.round_index
                        && matches!(
                            b.kind,
                            crate::timeline::BeatKind::WaveCast { wave: wi }
                                | crate::timeline::BeatKind::WaveImpact { wave: wi }
                                if wi == wave.wave_index
                        )
                })
            {
                beat.label = first_ev.cause_summary.clone();
            }
            // Add concise causal floating text badges anchored on the active beat.
            if let Some(beat) = timeline.beats.iter().find(|b| {
                b.round == round.round_index
                    && matches!(
                        b.kind,
                        crate::timeline::BeatKind::WaveImpact { wave: wi }
                            | crate::timeline::BeatKind::WaveCast { wave: wi }
                            if wi == wave.wave_index
                    )
            }) {
                let start = beat.start;
                for (lane, ev) in wave.events.iter().enumerate() {
                    timeline.texts.push(ScheduledText {
                        slot: ev.target,
                        spawn_t: start + lane as f32 * 0.08,
                        kind: TextKind::UseAbility {
                            name: ev.cause_summary.clone(),
                            color: ev.ability.srgb(),
                        },
                    });
                }
            }
        }
    }

    let skeleton_summoned = log
        .causal_trace
        .iter()
        .any(|e| e.raised_skeleton.is_some());
    let report = ChainTimelineReport {
        total_seconds: timeline.total,
        beat_labels: timeline.beats.iter().map(|b| b.label.clone()).collect(),
        causal_events: log.causal_trace.clone(),
        skeleton_summoned,
        outcome: log.outcome,
    };

    (render_teams, rounds, timeline, report)
}
