//! Native Ability Chains battle choreography compiler, showcase presets, and invariant checker
//! (`makscee/games#154`, `#160`).
//!
//! Compiles an Ability Chains [`ChainBattleLog`] directly into Bevy's GPU [`BattleTimeline`]
//! with causal clarity across all ten abilities:
//! - Magic Missile & Ricochet (staggered multi-hit, lethal & fully-shielded/absorbed contact)
//! - Plague (lethal-contact infection, turn-end ticks, dying enemy -> friendly Skeleton handoff,
//!   and delayed Skeleton-strike continuation)
//! - Shield (absorption badges & delayed absorption handoff from bearer -> attacker)
//! - Betray (forced adjacent-ally strike projectiles)
//! - Swap (position-exchange handoff arcs + smooth rank-swap slides)
//! - Feast (prey mark status + crimson siphon steal on ally strike)
//! - Summon (front arrival pop-in + displaced-ally slide + carrier handoff)
//! - Bone Cannon (carrier sacrifice burst + fanned distinct-enemy shards)
//! - Rebirth (armed status + single return revival that cleanly overrides prior death state)
use crate::{
    chains::{
        combat::{
            CausalEventRecord, ChainBattleLog, ChainBoardSnapshot, ChainWave, ContinuationKind,
            simulate_chains,
        },
        fusion::{BodyChoice, ChainFusionChoice, ChainOrder, ChainUnit},
        roster::{AbilityColor, walk_fixture_roster},
    },
    director::{
        BattleConfig, COLOR_BONE_CANNON, COLOR_FATIGUE, COLOR_FEAST, COLOR_PLAGUE, COLOR_REBIRTH,
        COLOR_SWAP,
    },
    duel::{Creature, Teams, Unit},
    fusion::FusedUnit,
    run::ResultKind,
    tier_one::{Board, Effect, Reaction, Round, Slot, State, Status, SummonedUnit, Wave},
    timeline::{
        BattleTimeline, BeatKind, BoardTransition, CurveStyle, IdentityTransition, ROUND_INTERVAL,
        RankSlide, ScheduledCurve, ScheduledText, StrikeSpec, StrikeWindow, TextKind, TimelineCue,
        UnitDeath, UnitPulse, UnitRevival, UnitSpawn, UnitStatPunch, ensure_slot_vecs,
        living_ranks, push_beat,
    },
};
use serde::{Deserialize, Serialize};

/// Summary of compiled Ability Chains playback used by `arenaInspect` and automated Walk tests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainTimelineReport {
    pub total_seconds: f32,
    pub beat_labels: Vec<String>,
    pub causal_events: Vec<CausalEventRecord>,
    pub skeleton_summoned: bool,
    pub outcome: ResultKind,
}

/// Canonical Ability Chains showcase presets covering all 10 prototype abilities
/// for `battle_inspect --check` and desktop/phone `battle_filmstrip.mjs` verification.
#[derive(Clone, Copy, Debug)]
pub struct ChainShowcasePreset {
    pub slug: &'static str,
    pub name: &'static str,
    pub seed: u32,
}

pub const CHAIN_PRESETS: [ChainShowcasePreset; 5] = [
    ChainShowcasePreset {
        slug: "walk-lethal-plague",
        name: "Walk · MM4 -> Plague Skeleton",
        seed: 42,
    },
    ChainShowcasePreset {
        slug: "reverse-plague-mm",
        name: "Reverse · Plague -> MM4 Skeleton Strike",
        seed: 7,
    },
    ChainShowcasePreset {
        slug: "shield-absorb-chain",
        name: "Shield · Absorbed Contact & Retaliation",
        seed: 11,
    },
    ChainShowcasePreset {
        slug: "bone-cannon-rebirth",
        name: "Bone Cannon -> Rebirth & Shards",
        seed: 3,
    },
    ChainShowcasePreset {
        slug: "swap-feast-betray",
        name: "Swap · Feast · Betray · Ricochet · Summon",
        seed: 19,
    },
];

fn make_triple(hero: &crate::chains::roster::ChainHero) -> ChainUnit {
    let mut u = ChainUnit::from_hero(hero);
    let _ = u.apply_single_stack(hero);
    let _ = u.apply_single_stack(hero);
    u
}

/// Build the deterministic `(teams, seed)` pair for a canonical Ability Chains showcase preset.
pub fn build_chain_preset(slug: &str) -> Option<([Vec<ChainUnit>; 2], u32)> {
    let roster = walk_fixture_roster();
    let h = |name: &str| roster.get(name).unwrap_or_else(|| panic!("missing fixture hero {name}"));
    match slug {
        "walk-lethal-plague" => {
            let apostate = ChainUnit::from_hero(h("Apostate"));
            let caster_t = make_triple(h("Caster"));
            let famine = ChainUnit::from_hero(h("Famine"));
            let fused = ChainUnit::fuse(
                &caster_t,
                &famine,
                ChainFusionChoice {
                    keep_body: BodyChoice::Left,
                    chain_order: ChainOrder::LeftThenRight,
                },
            )
            .expect("walk fusion");
            let hyp = ChainUnit::from_hero(h("Hypnotist"));
            Some(([vec![apostate, fused], vec![hyp]], 42))
        }
        "reverse-plague-mm" => {
            let apostate = ChainUnit::from_hero(h("Apostate"));
            let caster_t = make_triple(h("Caster"));
            let famine = ChainUnit::from_hero(h("Famine"));
            let reversed = ChainUnit::fuse(
                &caster_t,
                &famine,
                ChainFusionChoice {
                    keep_body: BodyChoice::Left,
                    chain_order: ChainOrder::RightThenLeft,
                },
            )
            .expect("reverse fusion");
            let hyp = ChainUnit::from_hero(h("Hypnotist"));
            let vixen = ChainUnit::from_hero(h("Vixen"));
            Some(([vec![apostate, reversed], vec![hyp, vixen]], 7))
        }
        "shield-absorb-chain" => {
            // Give the fixture one extra HP so Spore dies after Crusader has raised Shield.
            let mut spore = ChainUnit::from_hero(h("Spore"));
            spore.health = 5;
            let caster_t = make_triple(h("Caster"));
            let famine = ChainUnit::from_hero(h("Famine"));
            let fused_mm_plague = ChainUnit::fuse(
                &caster_t,
                &famine,
                ChainFusionChoice {
                    keep_body: BodyChoice::Left,
                    chain_order: ChainOrder::LeftThenRight,
                },
            )
            .expect("mm->plague");
            let crusader_t = make_triple(h("Crusader"));
            let caster_b = ChainUnit::from_hero(h("Caster"));
            let fused_shield_mm = ChainUnit::fuse(
                &crusader_t,
                &caster_b,
                ChainFusionChoice {
                    keep_body: BodyChoice::Left,
                    chain_order: ChainOrder::LeftThenRight,
                },
            )
            .expect("shield->mm");
            Some(([vec![spore, fused_mm_plague], vec![fused_shield_mm]], 11))
        }
        "bone-cannon-rebirth" => {
            let victim_t = make_triple(h("Victim"));
            let protector = ChainUnit::from_hero(h("Protector"));
            let mut bc_rebirth = ChainUnit::fuse(
                &victim_t,
                &protector,
                ChainFusionChoice {
                    keep_body: BodyChoice::Left,
                    chain_order: ChainOrder::LeftThenRight,
                },
            )
            .expect("bc->rebirth");
            bc_rebirth.health = 5;
            let enemies = vec![
                ChainUnit::from_hero(h("Hypnotist")),
                ChainUnit::from_hero(h("Hypnotist")),
                ChainUnit::from_hero(h("Hypnotist")),
            ];
            Some(([vec![bc_rebirth], enemies], 3))
        }
        "swap-feast-betray" => {
            // Left: Rot(Swap 1 -> Ricochet 2), Addict(Feast 2 -> MagicMissile 2), Spore(Summon 2), Protector(Rebirth 2)
            // Right: Apostate, Deceptor(Betray 1), Vixen(Ricochet 2), Hypnotist
            let rot_t = make_triple(h("Rot"));
            let vixen = ChainUnit::from_hero(h("Vixen"));
            let swap_ricochet = ChainUnit::fuse(
                &rot_t,
                &vixen,
                ChainFusionChoice {
                    keep_body: BodyChoice::Left,
                    chain_order: ChainOrder::LeftThenRight,
                },
            )
            .expect("swap->ricochet");

            let addict_t = make_triple(h("Addict"));
            let caster = ChainUnit::from_hero(h("Caster"));
            let feast_mm = ChainUnit::fuse(
                &addict_t,
                &caster,
                ChainFusionChoice {
                    keep_body: BodyChoice::Left,
                    chain_order: ChainOrder::LeftThenRight,
                },
            )
            .expect("feast->mm");

            let left = vec![
                ChainUnit::from_hero(h("Spore")),
                swap_ricochet,
                feast_mm,
                ChainUnit::from_hero(h("Protector")),
            ];
            let right = vec![
                ChainUnit::from_hero(h("Apostate")),
                ChainUnit::from_hero(h("Deceptor")),
                ChainUnit::from_hero(h("Vixen")),
                ChainUnit::from_hero(h("Hypnotist")),
            ];
            Some(([left, right], 19))
        }
        _ => None,
    }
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
                    feast: u.feast_mark,
                    rebirth: u.rebirth_hp,
                    ..Status::default()
                };
                State::from_chain_snapshot(u.power, u.base_health, u.health, status)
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
            fused.bases = vec![s.portrait.clone()];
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

/// Compute visual ranks across all non-dissolved units (living OR holding dying breath)
/// so Swaps and Summons smoothly slide existing units without ever sliding over dissolving corpses!
fn visible_ranks(board: &Board, dissolved: &[Vec<bool>; 2]) -> [Vec<Option<usize>>; 2] {
    [0, 1].map(|side| {
        let mut out = vec![None; board[side].len()];
        let mut rank = 0usize;
        for &id in &board.order[side] {
            let is_dissolved = dissolved[side].get(id).copied().unwrap_or(false);
            let alive = board[side].get(id).is_some_and(|u| u.stats().health > 0);
            if alive || !is_dissolved {
                out[id] = Some(rank);
                rank += 1;
            }
        }
        out
    })
}

fn event_badge(ev: &CausalEventRecord) -> Option<String> {
    if ev.raised_skeleton.is_some() {
        return Some("SKELETON".into());
    }
    if ev.lethal_contact {
        return Some("LETHAL".into());
    }
    if ev.absorbed_contact {
        return Some("SHIELDED".into());
    }
    if ev.delayed {
        return Some("DELAYED".into());
    }
    match ev.continuation {
        Some(ContinuationKind::SwapExchange) => Some("SWAP".into()),
        Some(ContinuationKind::FeastStolen { .. }) => Some("FEAST".into()),
        Some(ContinuationKind::BoneCannonSacrifice { .. }) => Some("SACRIFICE".into()),
        Some(ContinuationKind::RebirthReturned { .. }) => Some("REVIVED".into()),
        _ => None,
    }
}

fn concise_cause(ev: &CausalEventRecord) -> String {
    let raw = ev.cause_summary.trim();
    if raw.chars().count() <= 44 {
        raw.to_owned()
    } else {
        let mut s: String = raw.chars().take(41).collect();
        s.push_str("...");
        s
    }
}

fn wave_summary_label(round_index: usize, wave: &ChainWave, phase: &str) -> String {
    if let Some(level) = wave.fatigue_level {
        let dmg = level.saturating_mul(level);
        return format!("R{} · Fatigue {} (-{})", round_index + 1, level, dmg);
    }
    if wave.turn_end_tick {
        return format!("R{} · Plague tick", round_index + 1);
    }
    let Some(first) = wave.events.first() else {
        return format!("R{} · Wave {} {phase}", round_index + 1, wave.wave_index + 1);
    };
    let mut parts: Vec<String> = Vec::new();
    for ev in &wave.events {
        let tag = if ev.raised_skeleton.is_some() {
            "Skeleton 1/4".to_owned()
        } else if matches!(ev.continuation, Some(ContinuationKind::BoneCannonSacrifice { .. })) {
            format!("Bone Cannon {} sacrifice", ev.strength)
        } else if matches!(ev.continuation, Some(ContinuationKind::BoneCannonShardHit { .. })) {
            "Shards".to_owned()
        } else if matches!(ev.continuation, Some(ContinuationKind::RebirthReturned { .. })) && !ev.delayed {
            format!("Rebirth {}", ev.strength)
        } else {
            format!("{} {}", ev.ability.name(), ev.strength)
        };
        if parts.last().is_none_or(|p| p != &tag) {
            parts.push(tag);
        }
        if parts.len() >= 3 {
            break;
        }
    }
    let chain_str = parts.join(" -> ");
    match phase {
        "cast" => {
            let prefix = first
                .cause_summary
                .split(" -> ")
                .next()
                .unwrap_or("Trigger");
            format!("R{} · {prefix} -> {chain_str}", round_index + 1)
        }
        "impact" => {
            let mut suffix = "";
            if wave.events.iter().any(|e| e.raised_skeleton.is_some()) {
                suffix = " [Skeleton]";
            } else if wave.events.iter().any(|e| e.lethal_contact) {
                suffix = " [Lethal]";
            } else if wave.events.iter().any(|e| e.absorbed_contact) {
                suffix = " [Shielded]";
            }
            format!("R{} · {chain_str}{suffix}", round_index + 1)
        }
        _ => format!("R{} · {chain_str}", round_index + 1),
    }
}

fn fan_out_curves(wave_curves: &mut [ScheduledCurve]) {
    let mut pair_groups: Vec<((Slot, Slot), Vec<usize>)> = Vec::new();
    for (idx, sc) in wave_curves.iter().enumerate() {
        let key = if sc.from <= sc.to {
            (sc.from, sc.to)
        } else {
            (sc.to, sc.from)
        };
        if let Some((_, indices)) = pair_groups.iter_mut().find(|(k, _)| *k == key) {
            indices.push(idx);
        } else {
            pair_groups.push((key, vec![idx]));
        }
    }
    for (_, indices) in pair_groups {
        let k = indices.len();
        if k > 1 {
            let width_scale = (1.0 - 0.08 * (k.min(4) - 1) as f32).max(0.72);
            for (lane, idx) in indices.into_iter().enumerate() {
                let spread = lane as f32 - 0.5 * (k - 1) as f32;
                wave_curves[idx].arch_offset = spread * 0.68;
                wave_curves[idx].width_scale = width_scale;
            }
        }
    }
}

fn wave_holds_dying_unit(wave: &ChainWave, slot: Slot) -> bool {
    if wave.fatigue_level.is_some() || wave.turn_end_tick {
        return false;
    }
    let acts_in_wave = wave
        .events
        .iter()
        .any(|ev| ev.owner == slot || ev.source == slot);
    let revived_in_wave = wave
        .after
        .get(slot)
        .is_some_and(|u| u.alive);
    acts_in_wave || revived_in_wave
}

/// Compile a [`ChainBattleLog`] natively into a seekable [`BattleTimeline`] with full
/// causal clarity across all 10 abilities, smooth Swaps, Rebirth revivals, absorbed-hit
/// indicators, Feast steals, and 1-to-1 clickable causal event timestamps.
pub fn compile_chain_timeline(
    teams: &[Vec<ChainUnit>; 2],
    log: &ChainBattleLog,
    strike: StrikeSpec,
    cfg: BattleConfig,
) -> (Teams, Vec<Round>, BattleTimeline, ChainTimelineReport) {
    let (render_teams, rounds) = chain_log_to_render_data(teams, log);
    let counts = [render_teams[0].len(), render_teams[1].len()];

    let mut beats = Vec::new();
    let mut curves = Vec::new();
    let mut texts = Vec::new();
    let mut cues = Vec::new();
    let mut causal_event_times = Vec::new();
    let mut strikes = Vec::new();
    let mut spawns: Vec<UnitSpawn> = Vec::new();
    let mut revivals: Vec<UnitRevival> = Vec::new();
    let mut deaths: Vec<UnitDeath> = Vec::new();
    let mut slides: Vec<RankSlide> = Vec::new();
    let mut pains = Vec::new();
    let mut buffs = Vec::new();
    let mut casts = Vec::new();
    let mut punches = Vec::new();
    let mut boards = Vec::new();
    let mut identities: Vec<IdentityTransition> = Vec::new();

    let initial_heroes: [Vec<Option<FusedUnit>>; 2] = std::array::from_fn(|s| {
        render_teams[s]
            .iter()
            .take(counts[s])
            .map(|u| u.hero.clone())
            .collect()
    });
    let mut max_counts = counts;
    let mut total_slots = counts;

    let initial_board = log
        .rounds
        .first()
        .map_or_else(Board::default, |r| snapshot_to_board(&r.before));
    let mut final_board = log
        .final_board()
        .map_or_else(|| initial_board.clone(), snapshot_to_board);
    let stalled = log.rounds.last().is_some_and(|r| r.stalled);

    let mut current_ranks = living_ranks(&initial_board);
    let mut dissolved: [Vec<bool>; 2] = [
        vec![false; initial_board[0].len()],
        vec![false; initial_board[1].len()],
    ];
    let mut fatal_at: [Vec<Option<f32>>; 2] = [
        vec![None; initial_board[0].len()],
        vec![None; initial_board[1].len()],
    ];

    let mut cursor = 0.0_f32;
    let intro_pause = cfg.wave.intro_pause.max(0.0);
    if intro_pause > 0.001 && !log.rounds.is_empty() {
        boards.push(BoardTransition {
            t: 0.0,
            round: 0,
            wave: None,
            board: initial_board.clone(),
        });
        push_beat(
            &mut beats,
            0,
            BeatKind::Interval,
            "Battle Start".to_owned(),
            0.0,
            intro_pause,
            0.0,
        );
        cursor = intro_pause;
    }

    for (r_idx, round) in log.rounds.iter().enumerate() {
        let before_board = snapshot_to_board(&round.before);
        let mut struck_board = snapshot_to_board(&round.struck);

        ensure_slot_vecs(&mut dissolved, &before_board, false);
        ensure_slot_vecs(&mut fatal_at, &before_board, None);
        ensure_slot_vecs(&mut current_ranks, &before_board, None);

        let start_t = cursor;
        boards.push(BoardTransition {
            t: start_t,
            round: r_idx,
            wave: None,
            board: before_board.clone(),
        });
        cues.push((start_t, TimelineCue::Windup));

        let contact_t = start_t + strike.contact_time();
        let hitstop_end = start_t + strike.hitstop_end();

        push_beat(
            &mut beats,
            r_idx,
            BeatKind::StrikeWindup,
            format!("R{} · Strike windup", r_idx + 1),
            start_t,
            contact_t,
            0.70,
        );
        if strike.hitstop > 0.001 {
            push_beat(
                &mut beats,
                r_idx,
                BeatKind::StrikeContact,
                format!("R{} · Strike impact", r_idx + 1),
                contact_t,
                hitstop_end,
                0.35,
            );
        }

        // Detect Feast prey steals on the front-pair strike!
        let mut feast_steals: Vec<(Slot, Slot, u16)> = Vec::new();
        for side in 0..2 {
            let striker = Slot(side, round.front[side]);
            let prey = Slot(1 - side, round.front[1 - side]);
            let feast_amt = round.before.get(prey).map_or(0, |u| u.feast_mark);
            if feast_amt > 0 && !round.outcome.fell[side] {
                feast_steals.push((prey, striker, feast_amt));
            }
        }
        // When there are no waves after a Feast strike, reflect the Feast heal directly on struck_board
        // so the striker's HP and prey's cleared Feast mark stay consistent with the next round.
        if round.waves.is_empty() && !feast_steals.is_empty() {
            for &(prey, striker, feast_amt) in &feast_steals {
                if let Some(p_snap) = round.struck.get(prey) {
                    let mut st = struck_board[prey.0][prey.1].status;
                    st.feast = 0;
                    struck_board[prey.0][prey.1] = State::from_chain_snapshot(
                        p_snap.power,
                        p_snap.base_health,
                        p_snap.health,
                        st,
                    );
                }
                if let Some(s_snap) = round.struck.get(striker) {
                    let st = struck_board[striker.0][striker.1].status;
                    let new_hp = s_snap.health.saturating_add(feast_amt);
                    struck_board[striker.0][striker.1] = State::from_chain_snapshot(
                        s_snap.power,
                        s_snap.base_health.saturating_add(feast_amt),
                        new_hp,
                        st,
                    );
                }
            }
            if r_idx + 1 == log.rounds.len() {
                final_board = struck_board.clone();
            }
        }

        boards.push(BoardTransition {
            t: contact_t,
            round: r_idx,
            wave: None,
            board: struck_board.clone(),
        });

        let fell_on_strike = round.outcome.fell;
        let survived_on_1_hp = [0, 1].map(|s| {
            !fell_on_strike[s] && struck_board[s][round.front[s]].stats().health == 1
        });

        cues.push((
            contact_t,
            TimelineCue::Impact {
                survived: fell_on_strike.contains(&false),
            },
        ));
        if strike.is_2024() && round.outcome.damage != [0, 0] {
            cues.push((contact_t, TimelineCue::Pain));
        }
        if round.outcome.absorbed != [0, 0] {
            cues.push((contact_t + 0.04, TimelineCue::Absorb));
        }

        for side in 0..2 {
            let target = Slot(side, round.front[side]);
            let attacker = Slot(1 - side, round.front[1 - side]);
            let dmg = round.outcome.damage[side];
            let abs = round.outcome.absorbed[side];
            if abs > 0 && dmg == 0 {
                texts.push(ScheduledText {
                    slot: target,
                    spawn_t: contact_t,
                    kind: TextKind::Absorbed {
                        amount: abs,
                        direct: 0,
                    },
                });
                buffs.push(UnitPulse {
                    slot: target,
                    start_t: contact_t,
                    end_t: contact_t + cfg.units.buff_duration * 0.75,
                    color: AbilityColor::Shield.srgb(),
                });
            } else {
                texts.push(ScheduledText {
                    slot: target,
                    spawn_t: contact_t,
                    kind: TextKind::Damage { amount: dmg },
                });
                if abs > 0 {
                    texts.push(ScheduledText {
                        slot: target,
                        spawn_t: contact_t + 0.04,
                        kind: TextKind::Absorbed {
                            amount: abs,
                            direct: dmg,
                        },
                    });
                }
            }
            punches.push(UnitStatPunch {
                slot: target,
                start_t: contact_t,
                duration: 0.26,
                is_hp: true,
            });
            if dmg > 0 && strike.is_2024() {
                curves.push(ScheduledCurve {
                    round: r_idx,
                    wave: None,
                    style: CurveStyle::StrikeDamage,
                    from: attacker,
                    to: target,
                    color: [255, 255, 255],
                    launch_t: contact_t,
                    impact_t: contact_t,
                    end_t: contact_t + cfg.curves.damage_duration,
                    arch_offset: 0.0,
                    width_scale: 1.0,
                });
                pains.push(UnitPulse {
                    slot: target,
                    start_t: contact_t,
                    end_t: contact_t + cfg.units.pain_duration,
                    color: [255, 255, 255],
                });
            }
            if fell_on_strike[side] {
                fatal_at[side][round.front[side]] = Some(contact_t);
            }
        }

        // Emit Feast prey steal crimson siphon arc & +HP heal feedback!
        if !feast_steals.is_empty() {
            let feast_launch = contact_t + 0.02;
            let feast_impact = (hitstop_end.max(contact_t + 0.14)).min(contact_t + 0.22);
            for &(prey, striker, feast_amt) in &feast_steals {
                curves.push(ScheduledCurve {
                    round: r_idx,
                    wave: None,
                    style: CurveStyle::ChainHandoff,
                    from: prey,
                    to: striker,
                    color: COLOR_FEAST,
                    launch_t: feast_launch,
                    impact_t: feast_impact,
                    end_t: feast_impact + cfg.curves.handoff_tail_wipe,
                    arch_offset: 0.0,
                    width_scale: 1.0,
                });
                texts.push(ScheduledText {
                    slot: striker,
                    spawn_t: feast_impact,
                    kind: TextKind::Heal { amount: feast_amt },
                });
                texts.push(ScheduledText {
                    slot: striker,
                    spawn_t: feast_impact + 0.04,
                    kind: TextKind::ChainLink {
                        cause: format!("Feast prey steal +{feast_amt} HP"),
                        badge: Some("FEAST".into()),
                        color: COLOR_FEAST,
                    },
                });
                buffs.push(UnitPulse {
                    slot: striker,
                    start_t: feast_impact,
                    end_t: feast_impact + cfg.units.buff_duration,
                    color: COLOR_FEAST,
                });
                punches.push(UnitStatPunch {
                    slot: striker,
                    start_t: feast_impact,
                    duration: 0.28,
                    is_hp: true,
                });
            }
            cues.push((feast_impact, TimelineCue::Buff));
        }

        if round.waves.is_empty() {
            let post_len = strike.post_length(fell_on_strike, round.outcome.stepped_up);
            let post_end = hitstop_end + post_len;

            strikes.push(StrikeWindow {
                round: r_idx,
                front: round.front,
                start_t,
                contact_t,
                hitstop_end,
                recoil_end: hitstop_end + strike.recoil,
                plain_duel: true,
                fell_on_strike,
                survived_on_1_hp,
                post_end,
            });

            let any_fell = fell_on_strike.contains(&true);
            if any_fell {
                cues.push((
                    hitstop_end,
                    TimelineCue::Death {
                        double: fell_on_strike == [true, true],
                    },
                ));
                for side in 0..2 {
                    if fell_on_strike[side] {
                        let s = Slot(side, round.front[side]);
                        dissolved[side][s.1] = true;
                        deaths.push(UnitDeath {
                            slot: s,
                            fatal_t: contact_t,
                            dissolve_start: hitstop_end,
                            dissolve_end: hitstop_end + strike.death,
                            front_start: Some(1.0),
                            rank: 0.0,
                        });
                    }
                }
                let death_beat_end = if round.outcome.stepped_up.contains(&true) {
                    hitstop_end + 0.75 * strike.death
                } else {
                    (hitstop_end + strike.death).min(post_end)
                };
                push_beat(
                    &mut beats,
                    r_idx,
                    BeatKind::DeathDissolve,
                    format!("R{} · Death", r_idx + 1),
                    hitstop_end,
                    death_beat_end,
                    0.45,
                );
            } else {
                push_beat(
                    &mut beats,
                    r_idx,
                    BeatKind::StrikeRecoil,
                    format!("R{} · Recoil", r_idx + 1),
                    hitstop_end,
                    post_end,
                    0.50,
                );
            }

            if fell_on_strike[0] != fell_on_strike[1] {
                cues.push((hitstop_end + 0.62 * strike.recoil, TimelineCue::Survive));
            }

            if round.outcome.stepped_up.contains(&true) {
                let step_start = hitstop_end + 0.75 * strike.death;
                let step_end = step_start + strike.advance;
                cues.push((step_start, TimelineCue::StepUp));
                let next_ranks = living_ranks(&struck_board);
                for side in 0..2 {
                    for (slot, &next_r) in next_ranks[side].iter().enumerate() {
                        if let (Some(from_r), Some(to_r)) =
                            (current_ranks[side].get(slot).copied().flatten(), next_r)
                            && from_r != to_r
                        {
                            slides.push(RankSlide {
                                slot: Slot(side, slot),
                                start_t: step_start,
                                end_t: step_end,
                                from_rank: from_r as f32,
                                to_rank: to_r as f32,
                                hop: true,
                            });
                        }
                    }
                }
                current_ranks = next_ranks;
                push_beat(
                    &mut beats,
                    r_idx,
                    BeatKind::StepUp,
                    format!("R{} · Step up", r_idx + 1),
                    step_start,
                    step_end,
                    0.50,
                );
            }
            cursor = post_end;
        } else {
            // Multi-wave Ability Chains round!
            let recoil_dur = cfg.wave.recoil_before_waves;
            let recoil_end = hitstop_end + recoil_dur;

            strikes.push(StrikeWindow {
                round: r_idx,
                front: round.front,
                start_t,
                contact_t,
                hitstop_end,
                recoil_end,
                plain_duel: false,
                fell_on_strike,
                survived_on_1_hp,
                post_end: recoil_end,
            });

            push_beat(
                &mut beats,
                r_idx,
                BeatKind::StrikeRecoil,
                format!("R{} · Return to slots", r_idx + 1),
                hitstop_end,
                recoil_end,
                0.50,
            );
            cursor = recoil_end;

            // Dissolve front units that fell on strike AND do not act/revive in Wave 0.
            let immediate_strike_deaths: Vec<Slot> = (0..2)
                .filter_map(|side| {
                    let s = Slot(side, round.front[side]);
                    (fell_on_strike[side]
                        && !dissolved[side][s.1]
                        && !wave_holds_dying_unit(&round.waves[0], s))
                    .then_some(s)
                })
                .collect();

            if !immediate_strike_deaths.is_empty() {
                let d_start = cursor;
                let d_end = d_start + strike.death;
                cues.push((
                    d_start,
                    TimelineCue::Death {
                        double: immediate_strike_deaths.len() >= 2,
                    },
                ));
                for s in &immediate_strike_deaths {
                    dissolved[s.0][s.1] = true;
                    deaths.push(UnitDeath {
                        slot: *s,
                        fatal_t: fatal_at[s.0][s.1].unwrap_or(contact_t),
                        dissolve_start: d_start,
                        dissolve_end: d_end,
                        front_start: None,
                        rank: current_ranks[s.0][s.1].unwrap_or(0) as f32,
                    });
                }
                push_beat(
                    &mut beats,
                    r_idx,
                    BeatKind::DeathDissolve,
                    format!("R{} · Strike death", r_idx + 1),
                    d_start,
                    d_end,
                    0.45,
                );
                cursor = d_end + cfg.wave.after_death_gap;
            }

            let mut prev_snap = round.struck.clone();
            let mut prev_board = struck_board.clone();

            for (w_idx, wave) in round.waves.iter().enumerate() {
                let wave_board = snapshot_to_board(&wave.after);
                ensure_slot_vecs(&mut dissolved, &wave_board, false);
                ensure_slot_vecs(&mut fatal_at, &wave_board, None);
                ensure_slot_vecs(&mut current_ranks, &wave_board, None);
                for side in 0..2 {
                    total_slots[side] = total_slots[side].max(wave_board[side].len());
                    let living_n = wave_board.living(side).count();
                    max_counts[side] = max_counts[side].max(living_n);
                }

                let (impact_t, wave_end, spawn_t_override) = if let Some(level) = wave.fatigue_level
                {
                    let lead = (cfg.wave.cast_lead * 0.65).max(0.08);
                    let impact_t = cursor + lead;
                    let has_skel = wave.events.iter().any(|e| e.raised_skeleton.is_some());
                    let raise_t = impact_t + cfg.wave.chain_link_step.max(0.16);
                    let wave_end = if has_skel {
                        (raise_t + 0.28).max(impact_t + cfg.wave.impact_hold)
                    } else {
                        impact_t + cfg.wave.impact_hold
                    };
                    let dmg = level.saturating_mul(level);
                    let focus_frac =
                        ((impact_t + cfg.wave.impact_hold * 0.35) - cursor) / (wave_end - cursor);

                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::Fatigue { level },
                        format!("R{} · Fatigue {} (-{})", r_idx + 1, level, dmg),
                        cursor,
                        wave_end,
                        focus_frac,
                    );
                    boards.push(BoardTransition {
                        t: impact_t,
                        round: r_idx,
                        wave: Some(w_idx),
                        board: wave_board.clone(),
                    });

                    let mut any_absorb = false;
                    let mut any_face_hit = false;
                    for side in 0..2 {
                        for id in 0..prev_board[side].len() {
                            if prev_board[side][id].stats().health == 0 {
                                continue;
                            }
                            let slot = Slot(side, id);
                            let prev_hp = prev_board[side][id].stats().health;
                            let after_hp = wave_board[side][id].stats().health;
                            let actual_dmg = prev_hp.saturating_sub(after_hp);
                            if prev_board[side][id].status.shield
                                > wave_board[side][id].status.shield
                            {
                                any_absorb = true;
                            }
                            texts.push(ScheduledText {
                                slot,
                                spawn_t: impact_t,
                                kind: TextKind::Fatigue {
                                    level,
                                    amount: actual_dmg,
                                },
                            });
                            punches.push(UnitStatPunch {
                                slot,
                                start_t: impact_t,
                                duration: 0.28,
                                is_hp: true,
                            });
                            if actual_dmg > 0 {
                                any_face_hit = true;
                                pains.push(UnitPulse {
                                    slot,
                                    start_t: impact_t,
                                    end_t: impact_t + cfg.units.pain_duration,
                                    color: COLOR_FATIGUE,
                                });
                            }
                        }
                    }

                    let mut wave_curves = Vec::new();
                    for ev in &wave.events {
                        let ev_t = if ev.raised_skeleton.is_some() {
                            raise_t
                        } else {
                            impact_t
                        };
                        causal_event_times.push(ev_t);
                        if let Some(skel_slot) = ev.raised_skeleton {
                            wave_curves.push(ScheduledCurve {
                                round: r_idx,
                                wave: Some(w_idx),
                                style: CurveStyle::ChainHandoff,
                                from: ev.source,
                                to: skel_slot,
                                color: COLOR_PLAGUE,
                                launch_t: impact_t,
                                impact_t: raise_t,
                                end_t: raise_t + cfg.curves.handoff_tail_wipe,
                                arch_offset: 0.0,
                                width_scale: 1.0,
                            });
                            texts.push(ScheduledText {
                                slot: skel_slot,
                                spawn_t: raise_t + 0.04,
                                kind: TextKind::ChainLink {
                                    cause: concise_cause(ev),
                                    badge: Some("SKELETON".into()),
                                    color: COLOR_PLAGUE,
                                },
                            });
                        } else if matches!(ev.continuation, Some(ContinuationKind::RebirthReturned { .. })) {
                            revivals.push(UnitRevival {
                                slot: ev.target,
                                revive_t: impact_t,
                                revive_end: impact_t + 0.26,
                            });
                            fatal_at[ev.target.0][ev.target.1] = None;
                            dissolved[ev.target.0][ev.target.1] = false;
                            buffs.push(UnitPulse {
                                slot: ev.target,
                                start_t: impact_t,
                                end_t: impact_t + cfg.units.buff_duration,
                                color: COLOR_REBIRTH,
                            });
                            texts.push(ScheduledText {
                                slot: ev.target,
                                spawn_t: impact_t,
                                kind: TextKind::ChainLink {
                                    cause: concise_cause(ev),
                                    badge: Some("REVIVED".into()),
                                    color: COLOR_REBIRTH,
                                },
                            });
                        }
                    }
                    fan_out_curves(&mut wave_curves);
                    curves.extend(wave_curves);

                    if any_absorb {
                        cues.push((impact_t, TimelineCue::Absorb));
                    }
                    if any_face_hit {
                        cues.push((impact_t, TimelineCue::FaceHit));
                        cues.push((impact_t, TimelineCue::Pain));
                    }

                    (impact_t, wave_end, has_skel.then_some(raise_t))
                } else if wave.turn_end_tick {
                    let lead = (cfg.wave.cast_lead * 0.65).max(0.08);
                    let impact_t = cursor + lead;
                    let has_skel = wave.events.iter().any(|e| e.raised_skeleton.is_some());
                    let raise_t = impact_t + cfg.wave.chain_link_step.max(0.16);
                    let wave_end = if has_skel {
                        (raise_t + 0.28).max(impact_t + cfg.wave.impact_hold)
                    } else {
                        impact_t + cfg.wave.impact_hold
                    };
                    let focus_frac =
                        ((impact_t + cfg.wave.impact_hold * 0.35) - cursor) / (wave_end - cursor);

                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::StatusTick,
                        wave_summary_label(r_idx, wave, "impact"),
                        cursor,
                        wave_end,
                        focus_frac,
                    );
                    boards.push(BoardTransition {
                        t: impact_t,
                        round: r_idx,
                        wave: Some(w_idx),
                        board: wave_board.clone(),
                    });

                    let mut any_absorb = false;
                    let mut any_face_hit = false;
                    let mut wave_curves = Vec::new();
                    for ev in &wave.events {
                        if let Some(skel_slot) = ev.raised_skeleton {
                            causal_event_times.push(raise_t);
                            wave_curves.push(ScheduledCurve {
                                round: r_idx,
                                wave: Some(w_idx),
                                style: CurveStyle::ChainHandoff,
                                from: ev.source,
                                to: skel_slot,
                                color: COLOR_PLAGUE,
                                launch_t: impact_t,
                                impact_t: raise_t,
                                end_t: raise_t + cfg.curves.handoff_tail_wipe,
                                arch_offset: 0.0,
                                width_scale: 1.0,
                            });
                            texts.push(ScheduledText {
                                slot: skel_slot,
                                spawn_t: raise_t + 0.04,
                                kind: TextKind::ChainLink {
                                    cause: concise_cause(ev),
                                    badge: Some("SKELETON".into()),
                                    color: COLOR_PLAGUE,
                                },
                            });
                            continue;
                        }
                        causal_event_times.push(impact_t);
                        if matches!(ev.continuation, Some(ContinuationKind::RebirthReturned { .. })) {
                            revivals.push(UnitRevival {
                                slot: ev.target,
                                revive_t: impact_t,
                                revive_end: impact_t + 0.26,
                            });
                            fatal_at[ev.target.0][ev.target.1] = None;
                            dissolved[ev.target.0][ev.target.1] = false;
                            buffs.push(UnitPulse {
                                slot: ev.target,
                                start_t: impact_t,
                                end_t: impact_t + cfg.units.buff_duration,
                                color: COLOR_REBIRTH,
                            });
                            texts.push(ScheduledText {
                                slot: ev.target,
                                spawn_t: impact_t,
                                kind: TextKind::ChainLink {
                                    cause: concise_cause(ev),
                                    badge: Some("REVIVED".into()),
                                    color: COLOR_REBIRTH,
                                },
                            });
                            continue;
                        }
                        let prev_hp = prev_board[ev.target.0][ev.target.1].stats().health;
                        let after_hp = wave_board[ev.target.0][ev.target.1].stats().health;
                        let actual_dmg = prev_hp.saturating_sub(after_hp);
                        let prev_sh = prev_board[ev.target.0][ev.target.1].status.shield;
                        let after_sh = wave_board[ev.target.0][ev.target.1].status.shield;
                        let abs = prev_sh.saturating_sub(after_sh);
                        if abs > 0 {
                            any_absorb = true;
                        }
                        if ev.absorbed_contact || (abs > 0 && actual_dmg == 0) {
                            texts.push(ScheduledText {
                                slot: ev.target,
                                spawn_t: impact_t,
                                kind: TextKind::Absorbed {
                                    amount: abs.max(ev.strength),
                                    direct: 0,
                                },
                            });
                        } else {
                            texts.push(ScheduledText {
                                slot: ev.target,
                                spawn_t: impact_t,
                                kind: TextKind::Damage { amount: actual_dmg },
                            });
                        }
                        texts.push(ScheduledText {
                            slot: ev.target,
                            spawn_t: impact_t + 0.04,
                            kind: TextKind::ChainLink {
                                cause: concise_cause(ev),
                                badge: event_badge(ev),
                                color: COLOR_PLAGUE,
                            },
                        });
                        punches.push(UnitStatPunch {
                            slot: ev.target,
                            start_t: impact_t,
                            duration: 0.28,
                            is_hp: true,
                        });
                        if actual_dmg > 0 {
                            any_face_hit = true;
                            pains.push(UnitPulse {
                                slot: ev.target,
                                start_t: impact_t,
                                end_t: impact_t + cfg.units.pain_duration,
                                color: COLOR_PLAGUE,
                            });
                        }
                    }
                    fan_out_curves(&mut wave_curves);
                    curves.extend(wave_curves);
                    if any_absorb {
                        cues.push((impact_t, TimelineCue::Absorb));
                    }
                    if any_face_hit {
                        cues.push((impact_t, TimelineCue::FaceHit));
                        cues.push((impact_t, TimelineCue::Pain));
                    }
                    (impact_t, wave_end, has_skel.then_some(raise_t))
                } else {
                    // Standard Ability Chains reaction wave!
                    let has_primary_proj = wave.events.iter().any(|ev| {
                        ev.raised_skeleton.is_none()
                            && ev.link_index == 0
                            && ev.source != ev.target
                    });
                    let has_followup = wave
                        .events
                        .iter()
                        .any(|ev| ev.raised_skeleton.is_none() && ev.link_index > 0);
                    let has_skel = wave.events.iter().any(|ev| ev.raised_skeleton.is_some());
                    let has_non_skel_summon = wave.summons.iter().any(|s| !s.is_skeleton);

                    let cast_start = cursor;
                    let flight_start = cast_start + cfg.wave.cast_lead;
                    let travel_dur = if has_primary_proj {
                        cfg.wave.travel
                    } else {
                        (cfg.wave.travel * 0.55).max(0.12)
                    };
                    let impact_t = flight_start + travel_dur;
                    let step = cfg.wave.chain_link_step.max(0.14);
                    let followup_t = impact_t + step;
                    let raise_launch_t = if has_followup { followup_t } else { impact_t };
                    let raise_t = raise_launch_t + step.max(0.16);
                    let content_end = if has_skel {
                        raise_t + 0.26
                    } else if has_followup {
                        followup_t + 0.24
                    } else if has_non_skel_summon {
                        impact_t + 0.24
                    } else {
                        impact_t
                    };
                    let wave_end = (impact_t + cfg.wave.impact_hold).max(content_end + 0.10);

                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::WaveCast { wave: w_idx },
                        wave_summary_label(r_idx, wave, "cast"),
                        cast_start,
                        flight_start,
                        0.60,
                    );
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::WaveFlight { wave: w_idx },
                        wave_summary_label(r_idx, wave, "flight"),
                        flight_start,
                        impact_t,
                        0.55,
                    );
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::WaveImpact { wave: w_idx },
                        wave_summary_label(r_idx, wave, "impact"),
                        impact_t,
                        wave_end,
                        if has_skel {
                            ((raise_t - impact_t) / (wave_end - impact_t).max(0.01)).clamp(0.35, 0.72)
                        } else if has_followup {
                            ((followup_t - impact_t) / (wave_end - impact_t).max(0.01)).clamp(0.30, 0.65)
                        } else {
                            0.30
                        },
                    );

                    boards.push(BoardTransition {
                        t: impact_t,
                        round: r_idx,
                        wave: Some(w_idx),
                        board: wave_board.clone(),
                    });

                    let mut any_remote_attack = false;
                    let mut any_face_hit = false;
                    let mut any_absorb = false;
                    let mut any_pain = false;
                    let mut any_buff = false;
                    let mut any_debuff = false;
                    let mut any_summon = !wave.summons.is_empty();
                    let mut wave_curves: Vec<ScheduledCurve> = Vec::new();
                    let mut announced_owners: Vec<Slot> = Vec::new();
                    let mut ricochet_idx = 0usize;
                    let mut shard_idx = 0usize;

                    for ev in &wave.events {
                        let color = ev.ability.srgb();

                        // 1. Skeleton raise event (from Plague-marked death in this wave)
                        if let Some(skel_slot) = ev.raised_skeleton {
                            causal_event_times.push(raise_t);
                            any_summon = true;
                            if ev.source != skel_slot {
                                wave_curves.push(ScheduledCurve {
                                    round: r_idx,
                                    wave: Some(w_idx),
                                    style: CurveStyle::ChainHandoff,
                                    from: ev.source,
                                    to: skel_slot,
                                    color: COLOR_PLAGUE,
                                    launch_t: raise_launch_t,
                                    impact_t: raise_t,
                                    end_t: raise_t + cfg.curves.handoff_tail_wipe,
                                    arch_offset: 0.0,
                                    width_scale: 1.0,
                                });
                            }
                            texts.push(ScheduledText {
                                slot: skel_slot,
                                spawn_t: raise_t + 0.04,
                                kind: TextKind::ChainLink {
                                    cause: concise_cause(ev),
                                    badge: Some("SKELETON".into()),
                                    color: COLOR_PLAGUE,
                                },
                            });
                            continue;
                        }

                        let is_followup = ev.link_index > 0;
                        let ev_launch_t = if is_followup { impact_t } else { flight_start };
                        let ev_impact_t = if is_followup { followup_t } else { impact_t };
                        causal_event_times.push(ev_impact_t);

                        // Announce triggering root on the owner during WaveCast (once per owner per wave).
                        if !is_followup && !announced_owners.contains(&ev.owner) {
                            announced_owners.push(ev.owner);
                            let cast_label = ev
                                .cause_summary
                                .split(" -> ")
                                .take(2)
                                .collect::<Vec<_>>()
                                .join(" -> ");
                            texts.push(ScheduledText {
                                slot: ev.owner,
                                spawn_t: cast_start,
                                kind: TextKind::ChainLink {
                                    cause: cast_label,
                                    badge: None,
                                    color,
                                },
                            });
                            casts.push(UnitPulse {
                                slot: ev.owner,
                                start_t: cast_start,
                                end_t: impact_t,
                                color,
                            });
                        }

                        match ev.ability {
                            AbilityColor::MagicMissile => {
                                any_remote_attack = true;
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: CurveStyle::Missile,
                                        from: ev.source,
                                        to: ev.target,
                                        color,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.missile_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 1.0,
                                    });
                                }
                                let (direct, absorbed) = match ev.continuation {
                                    Some(ContinuationKind::Hit {
                                        damage_dealt,
                                        absorbed,
                                        ..
                                    }) => (damage_dealt, absorbed),
                                    _ => (ev.strength, 0),
                                };
                                emit_hit_feedback(
                                    ev,
                                    ev_impact_t,
                                    direct,
                                    absorbed,
                                    color,
                                    &cfg,
                                    &mut texts,
                                    &mut pains,
                                    &mut buffs,
                                    &mut punches,
                                    &mut any_face_hit,
                                    &mut any_absorb,
                                );
                            }
                            AbilityColor::Ricochet => {
                                any_remote_attack = true;
                                let stagger = (ricochet_idx as f32 * 0.04)
                                    .min((ev_impact_t - ev_launch_t) * 0.40);
                                ricochet_idx += 1;
                                let launch = ev_launch_t + stagger;
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: CurveStyle::Missile,
                                        from: ev.source,
                                        to: ev.target,
                                        color,
                                        launch_t: launch,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.missile_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 0.92,
                                    });
                                }
                                let (direct, absorbed) = match ev.continuation {
                                    Some(ContinuationKind::Hit {
                                        damage_dealt,
                                        absorbed,
                                        ..
                                    }) => (damage_dealt, absorbed),
                                    _ => (ev.strength, 0),
                                };
                                emit_hit_feedback(
                                    ev,
                                    ev_impact_t,
                                    direct,
                                    absorbed,
                                    color,
                                    &cfg,
                                    &mut texts,
                                    &mut pains,
                                    &mut buffs,
                                    &mut punches,
                                    &mut any_face_hit,
                                    &mut any_absorb,
                                );
                            }
                            AbilityColor::Plague => {
                                any_debuff = true;
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: if is_followup {
                                            CurveStyle::ChainHandoff
                                        } else {
                                            CurveStyle::Status
                                        },
                                        from: ev.source,
                                        to: ev.target,
                                        color: COLOR_PLAGUE,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.status_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 1.0,
                                    });
                                }
                                let after_plague = wave_board[ev.target.0][ev.target.1].status.plague;
                                texts.push(ScheduledText {
                                    slot: ev.target,
                                    spawn_t: ev_impact_t,
                                    kind: TextKind::StatusDelta {
                                        name: "Plague",
                                        delta: ev.strength as i32,
                                        total: after_plague,
                                        count: 1,
                                        color: COLOR_PLAGUE,
                                    },
                                });
                                texts.push(ScheduledText {
                                    slot: ev.target,
                                    spawn_t: ev_impact_t + 0.04,
                                    kind: TextKind::ChainLink {
                                        cause: concise_cause(ev),
                                        badge: event_badge(ev),
                                        color: COLOR_PLAGUE,
                                    },
                                });
                                buffs.push(UnitPulse {
                                    slot: ev.target,
                                    start_t: ev_impact_t,
                                    end_t: ev_impact_t + cfg.units.buff_duration * 0.90,
                                    color: COLOR_PLAGUE,
                                });
                            }
                            AbilityColor::Shield => {
                                any_buff = true;
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: if is_followup {
                                            CurveStyle::ChainHandoff
                                        } else {
                                            CurveStyle::Status
                                        },
                                        from: ev.source,
                                        to: ev.target,
                                        color,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.status_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 1.0,
                                    });
                                }
                                let after_sh = wave_board[ev.target.0][ev.target.1].status.shield;
                                texts.push(ScheduledText {
                                    slot: ev.target,
                                    spawn_t: ev_impact_t,
                                    kind: TextKind::StatusDelta {
                                        name: "Shield",
                                        delta: ev.strength as i32,
                                        total: after_sh,
                                        count: 1,
                                        color,
                                    },
                                });
                                if ev.delayed || is_followup {
                                    texts.push(ScheduledText {
                                        slot: ev.target,
                                        spawn_t: ev_impact_t + 0.04,
                                        kind: TextKind::ChainLink {
                                            cause: concise_cause(ev),
                                            badge: event_badge(ev),
                                            color,
                                        },
                                    });
                                }
                                buffs.push(UnitPulse {
                                    slot: ev.target,
                                    start_t: ev_impact_t,
                                    end_t: ev_impact_t + cfg.units.buff_duration,
                                    color,
                                });
                            }
                            AbilityColor::Betray => {
                                any_remote_attack = true;
                                any_debuff = true;
                                if ev.owner != ev.source {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: CurveStyle::Status,
                                        from: ev.owner,
                                        to: ev.source,
                                        color,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.status_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 0.90,
                                    });
                                }
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: CurveStyle::Missile,
                                        from: ev.source,
                                        to: ev.target,
                                        color,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.missile_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 1.0,
                                    });
                                }
                                let (direct, absorbed) = match ev.continuation {
                                    Some(ContinuationKind::BetrayHit {
                                        damage_dealt,
                                        absorbed,
                                        ..
                                    }) => (damage_dealt, absorbed),
                                    _ => (ev.strength, 0),
                                };
                                emit_hit_feedback(
                                    ev,
                                    ev_impact_t,
                                    direct,
                                    absorbed,
                                    color,
                                    &cfg,
                                    &mut texts,
                                    &mut pains,
                                    &mut buffs,
                                    &mut punches,
                                    &mut any_face_hit,
                                    &mut any_absorb,
                                );
                            }
                            AbilityColor::Swap => {
                                any_buff = true;
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: CurveStyle::ChainHandoff,
                                        from: ev.source,
                                        to: ev.target,
                                        color: COLOR_SWAP,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.handoff_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 1.0,
                                    });
                                }
                                texts.push(ScheduledText {
                                    slot: ev.target,
                                    spawn_t: ev_impact_t,
                                    kind: TextKind::ChainLink {
                                        cause: concise_cause(ev),
                                        badge: Some("SWAP".into()),
                                        color: COLOR_SWAP,
                                    },
                                });
                                for slot in [ev.source, ev.target] {
                                    buffs.push(UnitPulse {
                                        slot,
                                        start_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.units.buff_duration * 0.85,
                                        color: COLOR_SWAP,
                                    });
                                }
                            }
                            AbilityColor::Feast => {
                                any_debuff = true;
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: if is_followup {
                                            CurveStyle::ChainHandoff
                                        } else {
                                            CurveStyle::Status
                                        },
                                        from: ev.source,
                                        to: ev.target,
                                        color: COLOR_FEAST,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.status_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 1.0,
                                    });
                                }
                                let after_feast = wave_board[ev.target.0][ev.target.1].status.feast;
                                texts.push(ScheduledText {
                                    slot: ev.target,
                                    spawn_t: ev_impact_t,
                                    kind: TextKind::StatusDelta {
                                        name: "Feast",
                                        delta: ev.strength as i32,
                                        total: after_feast,
                                        count: 1,
                                        color: COLOR_FEAST,
                                    },
                                });
                                texts.push(ScheduledText {
                                    slot: ev.target,
                                    spawn_t: ev_impact_t + 0.04,
                                    kind: TextKind::ChainLink {
                                        cause: concise_cause(ev),
                                        badge: event_badge(ev),
                                        color: COLOR_FEAST,
                                    },
                                });
                                buffs.push(UnitPulse {
                                    slot: ev.target,
                                    start_t: ev_impact_t,
                                    end_t: ev_impact_t + cfg.units.buff_duration * 0.90,
                                    color: COLOR_FEAST,
                                });
                            }
                            AbilityColor::Summon => {
                                any_summon = true;
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: CurveStyle::ChainHandoff,
                                        from: ev.source,
                                        to: ev.target,
                                        color,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.handoff_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 1.0,
                                    });
                                }
                                texts.push(ScheduledText {
                                    slot: ev.target,
                                    spawn_t: ev_impact_t + 0.04,
                                    kind: TextKind::ChainLink {
                                        cause: concise_cause(ev),
                                        badge: None,
                                        color,
                                    },
                                });
                            }
                            AbilityColor::BoneCannon => match ev.continuation {
                                Some(ContinuationKind::BoneCannonSacrifice { sacrificed_hp }) => {
                                    any_pain = true;
                                    texts.push(ScheduledText {
                                        slot: ev.target,
                                        spawn_t: ev_impact_t,
                                        kind: TextKind::ChainLink {
                                            cause: format!(
                                                "Bone Cannon {} ({} HP)",
                                                ev.strength, sacrificed_hp
                                            ),
                                            badge: Some("SACRIFICE".into()),
                                            color: COLOR_BONE_CANNON,
                                        },
                                    });
                                    pains.push(UnitPulse {
                                        slot: ev.target,
                                        start_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.units.pain_duration,
                                        color: COLOR_BONE_CANNON,
                                    });
                                    punches.push(UnitStatPunch {
                                        slot: ev.target,
                                        start_t: ev_impact_t,
                                        duration: 0.28,
                                        is_hp: true,
                                    });
                                }
                                Some(ContinuationKind::BoneCannonShardHit {
                                    damage_dealt,
                                    absorbed,
                                    ..
                                }) => {
                                    any_remote_attack = true;
                                    let stagger = (shard_idx as f32 * 0.035)
                                        .min((ev_impact_t - ev_launch_t) * 0.35);
                                    shard_idx += 1;
                                    if ev.source != ev.target {
                                        wave_curves.push(ScheduledCurve {
                                            round: r_idx,
                                            wave: Some(w_idx),
                                            style: CurveStyle::Missile,
                                            from: ev.source,
                                            to: ev.target,
                                            color: COLOR_BONE_CANNON,
                                            launch_t: ev_launch_t + stagger,
                                            impact_t: ev_impact_t,
                                            end_t: ev_impact_t + cfg.curves.missile_tail_wipe,
                                            arch_offset: 0.0,
                                            width_scale: 0.90,
                                        });
                                    }
                                    emit_hit_feedback(
                                        ev,
                                        ev_impact_t,
                                        damage_dealt,
                                        absorbed,
                                        COLOR_BONE_CANNON,
                                        &cfg,
                                        &mut texts,
                                        &mut pains,
                                        &mut buffs,
                                        &mut punches,
                                        &mut any_face_hit,
                                        &mut any_absorb,
                                    );
                                }
                                _ => {}
                            },
                            AbilityColor::Rebirth => {
                                any_buff = true;
                                if ev.source != ev.target {
                                    wave_curves.push(ScheduledCurve {
                                        round: r_idx,
                                        wave: Some(w_idx),
                                        style: CurveStyle::ChainHandoff,
                                        from: ev.source,
                                        to: ev.target,
                                        color: COLOR_REBIRTH,
                                        launch_t: ev_launch_t,
                                        impact_t: ev_impact_t,
                                        end_t: ev_impact_t + cfg.curves.handoff_tail_wipe,
                                        arch_offset: 0.0,
                                        width_scale: 1.0,
                                    });
                                }
                                let is_return = matches!(
                                    ev.continuation,
                                    Some(ContinuationKind::RebirthReturned { .. })
                                ) && !ev.delayed;
                                if is_return {
                                    let hp = match ev.continuation {
                                        Some(ContinuationKind::RebirthReturned { hp }) => hp,
                                        _ => ev.strength.max(1),
                                    };
                                    revivals.push(UnitRevival {
                                        slot: ev.target,
                                        revive_t: ev_impact_t,
                                        revive_end: ev_impact_t + 0.26,
                                    });
                                    fatal_at[ev.target.0][ev.target.1] = None;
                                    dissolved[ev.target.0][ev.target.1] = false;
                                    texts.push(ScheduledText {
                                        slot: ev.target,
                                        spawn_t: ev_impact_t,
                                        kind: TextKind::Heal { amount: hp },
                                    });
                                    texts.push(ScheduledText {
                                        slot: ev.target,
                                        spawn_t: ev_impact_t + 0.04,
                                        kind: TextKind::ChainLink {
                                            cause: format!("Rebirth returned ({hp} HP)"),
                                            badge: Some("REVIVED".into()),
                                            color: COLOR_REBIRTH,
                                        },
                                    });
                                    punches.push(UnitStatPunch {
                                        slot: ev.target,
                                        start_t: ev_impact_t,
                                        duration: 0.30,
                                        is_hp: true,
                                    });
                                } else {
                                    let after_rb =
                                        wave_board[ev.target.0][ev.target.1].status.rebirth;
                                    texts.push(ScheduledText {
                                        slot: ev.target,
                                        spawn_t: ev_impact_t,
                                        kind: TextKind::StatusDelta {
                                            name: "Rebirth",
                                            delta: ev.strength as i32,
                                            total: after_rb,
                                            count: 1,
                                            color: COLOR_REBIRTH,
                                        },
                                    });
                                    texts.push(ScheduledText {
                                        slot: ev.target,
                                        spawn_t: ev_impact_t + 0.04,
                                        kind: TextKind::ChainLink {
                                            cause: concise_cause(ev),
                                            badge: Some("DELAYED".into()),
                                            color: COLOR_REBIRTH,
                                        },
                                    });
                                }
                                buffs.push(UnitPulse {
                                    slot: ev.target,
                                    start_t: ev_impact_t,
                                    end_t: ev_impact_t + cfg.units.buff_duration,
                                    color: COLOR_REBIRTH,
                                });
                            }
                        }
                    }

                    fan_out_curves(&mut wave_curves);
                    curves.extend(wave_curves);

                    if any_remote_attack {
                        cues.push((flight_start, TimelineCue::RemoteAttack));
                    }
                    if any_absorb {
                        cues.push((impact_t, TimelineCue::Absorb));
                    }
                    if any_face_hit {
                        cues.push((impact_t, TimelineCue::FaceHit));
                    }
                    if any_pain {
                        cues.push((impact_t, TimelineCue::Pain));
                    }
                    if any_buff {
                        cues.push((impact_t, TimelineCue::Buff));
                    }
                    if any_debuff {
                        cues.push((impact_t, TimelineCue::StatusAdd));
                    }
                    if any_summon {
                        cues.push((if has_skel { raise_t } else { impact_t }, TimelineCue::Merge));
                    }

                    (impact_t, wave_end, has_skel.then_some(raise_t))
                };

                // Schedule summon pop-ins (Skeletons at raise_t, Summon tokens at impact_t)
                // AND smooth RankSlides for BOTH summons push-back AND Swap exchanges!
                let next_vis_ranks = visible_ranks(&wave_board, &dissolved);
                let has_swap = wave
                    .events
                    .iter()
                    .any(|e| matches!(e.continuation, Some(ContinuationKind::SwapExchange)));

                if !wave.summons.is_empty() {
                    for sum in &wave.summons {
                        let s_t = if sum.is_skeleton {
                            spawn_t_override.unwrap_or(impact_t)
                        } else {
                            impact_t
                        };
                        let s_end = (s_t + 0.22).min(wave_end);
                        let rank = next_vis_ranks[sum.slot.0]
                            .get(sum.slot.1)
                            .copied()
                            .flatten()
                            .unwrap_or(0) as f32;
                        spawns.push(UnitSpawn {
                            slot: sum.slot,
                            spawn_t: s_t,
                            spawn_end: s_end,
                            rank,
                        });
                        let mut fused = FusedUnit::custom(
                            &sum.name,
                            Creature {
                                power: sum.power,
                                health: sum.health,
                            },
                            vec![],
                            vec![],
                            vec![],
                        );
                        fused.bases = vec![sum.portrait.clone()];
                        identities.push(IdentityTransition {
                            t: s_t,
                            slot: sum.slot,
                            hero: Some(fused),
                        });
                        let sum_color = if sum.is_skeleton {
                            COLOR_PLAGUE
                        } else {
                            AbilityColor::Summon.srgb()
                        };
                        texts.push(ScheduledText {
                            slot: sum.slot,
                            spawn_t: s_t,
                            kind: TextKind::Summon {
                                name: sum.name.clone(),
                                power: sum.power,
                                health: sum.health,
                                color: sum_color,
                            },
                        });
                        buffs.push(UnitPulse {
                            slot: sum.slot,
                            start_t: s_t,
                            end_t: s_t + cfg.units.buff_duration,
                            color: sum_color,
                        });
                    }
                }

                // Smoothly slide any non-dissolved unit whose rank changed from Summons or Swaps!
                if !wave.summons.is_empty() || has_swap {
                    let slide_start = if wave.summons.iter().all(|s| s.is_skeleton)
                        && !wave.summons.is_empty()
                        && !has_swap
                    {
                        spawn_t_override.unwrap_or(impact_t)
                    } else {
                        impact_t
                    };
                    let slide_end = (slide_start + 0.22).min(wave_end);
                    for side in 0..2 {
                        for (slot_id, &next_r) in next_vis_ranks[side].iter().enumerate() {
                            let was_summoned = wave
                                .summons
                                .iter()
                                .any(|s| s.slot == Slot(side, slot_id));
                            if was_summoned {
                                current_ranks[side][slot_id] = next_r;
                                continue;
                            }
                            if let (Some(from_r), Some(to_r)) = (
                                current_ranks[side].get(slot_id).copied().flatten(),
                                next_r,
                            ) && from_r != to_r
                            {
                                slides.push(RankSlide {
                                    slot: Slot(side, slot_id),
                                    start_t: slide_start,
                                    end_t: slide_end,
                                    from_rank: from_r as f32,
                                    to_rank: to_r as f32,
                                    hop: has_swap,
                                });
                                current_ranks[side][slot_id] = Some(to_r);
                            }
                        }
                    }
                }

                // Mark any units newly killed in this wave (excluding any revived in this wave).
                for side in 0..2 {
                    for (slot, unit) in wave_board[side].iter().enumerate() {
                        let was_alive = prev_board[side]
                            .get(slot)
                            .is_some_and(|u| u.stats().health > 0);
                        let now_dead = unit.stats().health == 0;
                        if was_alive && now_dead {
                            fatal_at[side][slot] = Some(impact_t);
                        } else if !now_dead && fatal_at[side][slot].is_some() {
                            // Revived! Ensure it won't dissolve later unless killed again.
                            fatal_at[side][slot] = None;
                            dissolved[side][slot] = false;
                        }
                    }
                }

                cursor = wave_end;

                // Dissolve every currently dead unit that hasn't dissolved yet AND is not
                // held by a Death reaction / Rebirth revival in the next wave!
                let next_wave = round.waves.get(w_idx + 1);
                let mut wave_dissolves = Vec::new();
                for side in 0..2 {
                    for slot in 0..wave_board[side].len() {
                        let s = Slot(side, slot);
                        if wave_board[side][slot].stats().health == 0
                            && !dissolved[side][slot]
                            && fatal_at[side][slot].is_some()
                            && next_wave.is_none_or(|nw| !wave_holds_dying_unit(nw, s))
                        {
                            wave_dissolves.push(s);
                        }
                    }
                }

                if !wave_dissolves.is_empty() {
                    let d_start = cursor;
                    let d_end = d_start + strike.death;
                    cues.push((
                        d_start,
                        TimelineCue::Death {
                            double: wave_dissolves.len() >= 2,
                        },
                    ));
                    for s in &wave_dissolves {
                        dissolved[s.0][s.1] = true;
                        deaths.push(UnitDeath {
                            slot: *s,
                            fatal_t: fatal_at[s.0][s.1].unwrap_or(impact_t),
                            dissolve_start: d_start,
                            dissolve_end: d_end,
                            front_start: None,
                            rank: current_ranks[s.0][s.1].unwrap_or(0) as f32,
                        });
                    }
                    push_beat(
                        &mut beats,
                        r_idx,
                        BeatKind::DeathDissolve,
                        if wave.fatigue_level.is_some() {
                            format!("R{} · Fatigue death", r_idx + 1)
                        } else {
                            format!("R{} · Wave {} death", r_idx + 1, w_idx + 1)
                        },
                        d_start,
                        d_end,
                        0.45,
                    );
                    cursor = d_end;
                    if next_wave.is_some() {
                        cursor += cfg.wave.after_death_gap;
                    }
                }

                prev_snap = wave.after.clone();
                prev_board = wave_board;
            }

            // Close gaps smoothly AFTER all corpses in this round have dissolved!
            let _ = &prev_snap;
            let next_ranks = living_ranks(&prev_board);
            let mut any_slide = false;
            let step_dur = cfg.wave.compaction.max(strike.advance);
            let step_start = cursor;
            let step_end = step_start + step_dur;

            for side in 0..2 {
                for (slot, &next_r) in next_ranks[side].iter().enumerate() {
                    if let (Some(from_r), Some(to_r)) =
                        (current_ranks[side].get(slot).copied().flatten(), next_r)
                        && from_r != to_r
                    {
                        any_slide = true;
                        slides.push(RankSlide {
                            slot: Slot(side, slot),
                            start_t: step_start,
                            end_t: step_end,
                            from_rank: from_r as f32,
                            to_rank: to_r as f32,
                            hop: true,
                        });
                    }
                }
            }
            if any_slide {
                cues.push((step_start, TimelineCue::StepUp));
                push_beat(
                    &mut beats,
                    r_idx,
                    BeatKind::StepUp,
                    format!("R{} · Close gaps", r_idx + 1),
                    step_start,
                    step_end,
                    0.50,
                );
                current_ranks = next_ranks;
                cursor = step_end;
            }
        }

        if r_idx + 1 < log.rounds.len() {
            let next_t = cursor + ROUND_INTERVAL;
            push_beat(
                &mut beats,
                r_idx,
                BeatKind::Interval,
                format!("R{} -> R{}", r_idx + 1, r_idx + 2),
                cursor,
                next_t,
                0.50,
            );
            cursor = next_t;
        }
    }

    cues.sort_by(|a, b| a.0.total_cmp(&b.0));

    let timeline = BattleTimeline {
        counts,
        max_counts,
        total_slots,
        total: cursor,
        strike,
        cfg,
        beats,
        curves,
        texts,
        cues,
        causal_event_times,
        strikes,
        spawns,
        revivals,
        deaths,
        slides,
        pains,
        buffs,
        casts,
        punches,
        boards,
        identities,
        initial_heroes,
        initial_board,
        stalled,
        final_board,
    };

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

#[allow(clippy::too_many_arguments)]
fn emit_hit_feedback(
    ev: &CausalEventRecord,
    impact_t: f32,
    direct: u16,
    absorbed: u16,
    color: [u8; 3],
    cfg: &BattleConfig,
    texts: &mut Vec<ScheduledText>,
    pains: &mut Vec<UnitPulse>,
    buffs: &mut Vec<UnitPulse>,
    punches: &mut Vec<UnitStatPunch>,
    any_face_hit: &mut bool,
    any_absorb: &mut bool,
) {
    if absorbed > 0 {
        *any_absorb = true;
    }
    if ev.absorbed_contact || (absorbed > 0 && direct == 0) {
        texts.push(ScheduledText {
            slot: ev.target,
            spawn_t: impact_t,
            kind: TextKind::Absorbed {
                amount: absorbed,
                direct: 0,
            },
        });
        buffs.push(UnitPulse {
            slot: ev.target,
            start_t: impact_t,
            end_t: impact_t + cfg.units.buff_duration * 0.75,
            color: AbilityColor::Shield.srgb(),
        });
    } else {
        texts.push(ScheduledText {
            slot: ev.target,
            spawn_t: impact_t,
            kind: TextKind::Damage { amount: direct },
        });
        if absorbed > 0 {
            texts.push(ScheduledText {
                slot: ev.target,
                spawn_t: impact_t + 0.03,
                kind: TextKind::Absorbed {
                    amount: absorbed,
                    direct,
                },
            });
        }
    }
    if ev.lethal_contact || ev.absorbed_contact || ev.link_index > 0 {
        texts.push(ScheduledText {
            slot: ev.target,
            spawn_t: impact_t + 0.05,
            kind: TextKind::ChainLink {
                cause: concise_cause(ev),
                badge: event_badge(ev),
                color,
            },
        });
    }
    punches.push(UnitStatPunch {
        slot: ev.target,
        start_t: impact_t,
        duration: 0.28,
        is_hp: true,
    });
    if direct > 0 {
        *any_face_hit = true;
        pains.push(UnitPulse {
            slot: ev.target,
            start_t: impact_t,
            end_t: impact_t + cfg.units.pain_duration,
            color: [255, 255, 255],
        });
    }
}

/// Comprehensive Ability Chains choreography invariant checker (used by `battle_inspect --check` & tests).
pub fn check_chains_invariants(
    timeline: &BattleTimeline,
    rounds: &[Round],
    log: &ChainBattleLog,
) -> Vec<String> {
    let mut errors = timeline.check_invariants(rounds);

    // 1. Causal timestamps align 1-to-1 with `log.causal_trace`.
    if timeline.causal_event_times.len() != log.causal_trace.len() {
        errors.push(format!(
            "causal_event_times len {} != causal_trace len {}",
            timeline.causal_event_times.len(),
            log.causal_trace.len()
        ));
    }
    for (idx, &t) in timeline.causal_event_times.iter().enumerate() {
        if !(0.0..=timeline.total + 1e-4).contains(&t) {
            errors.push(format!(
                "causal_event_times[{idx}] = {t:.3} outside 0..={:.3}",
                timeline.total
            ));
        }
    }

    // 2. Final board stats/statuses match simulation 100%.
    if let Some(sim_final) = log.final_board() {
        let tl_final = timeline.board_at(timeline.total);
        for side in 0..2 {
            if tl_final[side].len() != sim_final.units[side].len() {
                errors.push(format!(
                    "Side {side} final unit count mismatch: timeline {} vs sim {}",
                    tl_final[side].len(),
                    sim_final.units[side].len()
                ));
                continue;
            }
            for (id, sim_u) in sim_final.units[side].iter().enumerate() {
                let tl_u = tl_final[side][id];
                if tl_u.stats().health != sim_u.health {
                    errors.push(format!(
                        "Final HP mismatch on {}{}: timeline {} vs sim {}",
                        ["L", "R"][side],
                        id + 1,
                        tl_u.stats().health,
                        sim_u.health
                    ));
                }
                if tl_u.status.shield != sim_u.shield
                    || tl_u.status.plague != sim_u.plague
                    || tl_u.status.feast != sim_u.feast_mark
                    || tl_u.status.rebirth != sim_u.rebirth_hp
                {
                    errors.push(format!(
                        "Final status mismatch on {}{}",
                        ["L", "R"][side],
                        id + 1
                    ));
                }
            }
            if tl_final.order[side] != sim_final.order[side] {
                errors.push(format!(
                    "Side {side} final order mismatch: timeline {:?} vs sim {:?}",
                    tl_final.order[side], sim_final.order[side]
                ));
            }
        }
    }

    // 3. Outcome matches timeline verdict.
    let verdict = timeline.verdict();
    let verdict_ok = match log.outcome {
        ResultKind::Win => verdict.starts_with("Left"),
        ResultKind::Loss => verdict.starts_with("Right"),
        ResultKind::Draw => verdict.contains("Draw"),
        ResultKind::Stalled => verdict.contains("no winner"),
    };
    if !verdict_ok {
        errors.push(format!(
            "Outcome {:?} disagrees with timeline verdict '{verdict}'",
            log.outcome
        ));
    }

    // 4. Every non-delayed Rebirth return leaves the returned unit visible & alive right after revival.
    for (idx, ev) in log.causal_trace.iter().enumerate() {
        if matches!(ev.continuation, Some(ContinuationKind::RebirthReturned { .. })) && !ev.delayed
            && let Some(&ev_t) = timeline.causal_event_times.get(idx)
        {
            let sample = timeline.sample_unit(ev.target.0, ev.target.1, ev_t + 0.02);
            if !sample.visible || !sample.alive {
                errors.push(format!(
                    "Rebirth returned unit {:?} not visible/alive at {:.3}s (visible={}, alive={})",
                    ev.target, ev_t, sample.visible, sample.alive
                ));
            }
        }
    }

    // 5. Every Swap exchange event produces a real RankSlide.
    let has_swap = log
        .causal_trace
        .iter()
        .any(|e| matches!(e.continuation, Some(ContinuationKind::SwapExchange)));
    if has_swap && timeline.slides.is_empty() {
        errors.push("SwapExchange occurred in combat log but timeline has zero RankSlides".into());
    }

    errors
}

/// Convenience helper: simulate + compile + verify one canonical Ability Chains preset.
pub fn simulate_and_check_preset(
    slug: &str,
    strike: StrikeSpec,
    cfg: BattleConfig,
) -> Result<(ChainBattleLog, BattleTimeline, ChainTimelineReport), Vec<String>> {
    let Some((teams, seed)) = build_chain_preset(slug) else {
        return Err(vec![format!("unknown Ability Chains preset '{slug}'")]);
    };
    let log = simulate_chains(&teams, seed);
    let (_render_teams, rounds, tl, report) = compile_chain_timeline(&teams, &log, strike, cfg);
    let errs = check_chains_invariants(&tl, &rounds, &log);
    if errs.is_empty() {
        Ok((log, tl, report))
    } else {
        Err(errs)
    }
}
