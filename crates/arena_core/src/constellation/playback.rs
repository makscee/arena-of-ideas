//! Compile the simulation's ordered beat/frame pairs directly into the ordinary
//! Arena sampler. Slot is a lifetime identity. Rank comes only from the frame.
use super::{
    combat::{Kind, Report},
    graph::Unit,
    *,
};
use crate::{
    director::BattleConfig,
    tier_one::{Board, Slot, State},
    timeline::*,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    pub source_id: SourceId,
    pub slot: Slot,
    pub hero_name: &'static str,
}

impl Body {
    pub fn ability(&self) -> &'static str {
        match self.hero_name {
            "Treant" => "summon",
            "Skeleton" => "plague",
            _ => self.entry().ability,
        }
    }
    pub fn entry(&self) -> &'static roster::Entry {
        roster::lab::entry(self.hero_name)
    }
}

/// New tokens get slots in birth order, even when they appear in front.
pub fn bodies(teams: &[Vec<Unit>; 2], report: &Report) -> Vec<Body> {
    let mut bodies = Vec::new();
    let mut counts = teams.each_ref().map(Vec::len);
    for (side, team) in teams.iter().enumerate() {
        for (i, u) in team.iter().enumerate() {
            bodies.push(Body {
                source_id: u.graph.owner,
                slot: Slot(side, i),
                hero_name: roster::lab::entry(&u.body.hero).hero,
            });
        }
    }
    for (beat, frame) in report.replay.beats.iter().zip(&report.frames) {
        for e in beat.waves.iter().flatten() {
            let hero_name = match report.details[&e.id].kind {
                Kind::Treant => "Treant",
                Kind::Skeleton => "Skeleton",
                _ => continue,
            };
            let side = usize::from(frame.lines[1].contains(&e.target));
            bodies.push(Body {
                source_id: e.target,
                slot: Slot(side, counts[side]),
                hero_name,
            });
            counts[side] += 1;
        }
    }
    bodies
}

/// One transfer of an effect. The graphic can originate at a bearer even
/// when the unit that supplied its graph is no longer on the field.
pub struct Flight {
    pub event: EventId,
    pub from: SourceId,
    pub to: SourceId,
    pub color: [u8; 3],
    pub damage: bool,
}

/// Keep origins for delayed reactions after their author has fallen. A
/// continuation on grant still leaves the caster. After a block the bearer
/// answers, and a forced attack starts at the actual attacker.
pub fn flights(report: &Report) -> Vec<Vec<Flight>> {
    let mut applications = BTreeMap::new();
    let mut blocked = BTreeSet::new();
    let mut dead = BTreeSet::new();
    let mut result = Vec::new();
    let nodes: BTreeMap<_, _> = report
        .replay
        .graphs
        .iter()
        .flat_map(|g| {
            g.nodes
                .iter()
                .map(move |n| ((g.owner, n.id), n.key.as_str()))
        })
        .collect();
    for b in &report.replay.beats {
        let mut wave = Vec::new();
        let mut next = BTreeSet::new();
        for e in b.waves.iter().flatten() {
            let d = &report.details[&e.id];
            for &id in &d.granted {
                applications.insert(id, e.target);
            }
            for c in &e.consumed {
                if c.absorbed > 0 {
                    next.insert(c.status);
                }
            }
            match d.kind {
                Kind::Strike
                | Kind::Death
                | Kind::Activate
                | Kind::Displaced
                | Kind::Prevent
                | Kind::Fatigue
                | Kind::Steal => continue,
                Kind::Grant
                | Kind::Hit
                | Kind::Heal
                | Kind::Sacrifice
                | Kind::Treant
                | Kind::Skeleton
                | Kind::Revive
                | Kind::Swap
                | Kind::Plague => {}
            }
            let key = nodes[&(e.source, e.node.unwrap())];
            let bearer = d.application.and_then(|id| applications.get(&id).copied());
            let mut from = if d.kind == Kind::Hit && key == "betray" {
                d.actor.unwrap()
            } else if d.application.is_some_and(|id| blocked.contains(&id))
                || matches!(d.kind, Kind::Plague | Kind::Skeleton)
                || d.kind == Kind::Hit && matches!(key, "thorn" | "bomb" | "curse")
                || dead.contains(&e.source)
            {
                bearer.unwrap_or(e.source)
            } else {
                e.source
            };
            // No phantom projectile from an old vacancy or a not-yet-born token.
            if dead.contains(&from) && bearer.is_some_and(|id| !dead.contains(&id)) {
                from = bearer.unwrap();
            }
            wave.push(Flight {
                event: e.id,
                from,
                to: e.target,
                color: roster::ability_house(key).unwrap().srgb,
                damage: matches!(d.kind, Kind::Hit | Kind::Sacrifice | Kind::Plague),
            });
        }
        for e in b.waves.iter().flatten() {
            match report.details[&e.id].kind {
                Kind::Death => {
                    dead.insert(e.target);
                }
                Kind::Revive => {
                    dead.remove(&e.target);
                }
                _ => {}
            }
        }
        blocked = next;
        result.push(wave);
    }
    result
}

pub fn compile(
    teams: &[Vec<Unit>; 2],
    report: &Report,
    flights: &[Vec<Flight>],
    strike: StrikeSpec,
    cfg: BattleConfig,
) -> BattleTimeline {
    let counts = teams.each_ref().map(Vec::len);
    let mut t = BattleTimeline::compile(&[vec![], vec![]], counts, &[], strike, cfg);
    let slots: BTreeMap<_, _> = bodies(teams, report)
        .iter()
        .map(|u| (u.source_id, u.slot))
        .collect();
    let mut lines = teams
        .each_ref()
        .map(|team| team.iter().map(|u| u.graph.owner).collect::<Vec<_>>());
    let mut board = Board::default();
    for (side, team) in teams.iter().enumerate() {
        board.order[side] = (0..team.len()).collect();
        board.units[side] = team
            .iter()
            .map(|u| {
                State::from_chain_snapshot(
                    u.body.power,
                    u.body.health,
                    u.body.health,
                    Default::default(),
                )
            })
            .collect();
    }
    t.initial_board = board.clone();
    let mut cursor = 0.;
    let mut wave = 0;
    for (i, (beat, frame)) in report.replay.beats.iter().zip(&report.frames).enumerate() {
        let round = usize::from(frame.turn - 1);
        let mut phase = |kind, label: &str, start, end, focus| {
            push_beat(
                &mut t.beats,
                round,
                kind,
                format!("R{} · {label}", frame.turn),
                start,
                end,
                focus,
            )
        };
        let events = || beat.waves.iter().flatten();
        let kind = |e: &Event| report.details[&e.id].kind;
        let strike_beat = beat.key == "strike";
        let close = beat.key == "close";
        let at;
        let start = cursor;
        if strike_beat {
            wave = 0;
            let front = [0, 1].map(|s| slots[&lines[s][0]].1);
            let hp = [0, 1].map(|s| beat.hp.iter().find(|p| p.0 == lines[s][0]).unwrap().1);
            at = start + strike.contact_time();
            let stop = start + strike.hitstop_end();
            cursor = stop + cfg.wave.recoil_before_waves;
            phase(BeatKind::StrikeWindup, "Strike windup", start, at, 0.70);
            phase(BeatKind::StrikeContact, "Strike impact", at, stop, 0.35);
            phase(
                BeatKind::StrikeRecoil,
                "Return to slots",
                stop,
                cursor,
                0.50,
            );
            t.strikes.push(StrikeWindow {
                round,
                front,
                start_t: start,
                contact_t: at,
                hitstop_end: stop,
                recoil_end: cursor,
                plain_duel: false,
                fell_on_strike: hp.map(|v| v == 0),
                survived_on_1_hp: hp.map(|v| v == 1),
                post_end: cursor,
            });
            t.cues.push((start, TimelineCue::Windup));
            t.cues.push((
                at,
                TimelineCue::Impact {
                    survived: hp != [0, 0],
                },
            ));
        } else if close {
            at = start;
            cursor = at + cfg.wave.compaction.max(strike.advance);
            phase(BeatKind::StepUp, "Close gaps", start, cursor, 0.5);
            t.cues.push((at, TimelineCue::StepUp));
        } else {
            wave += 1;
            let launch = start + cfg.wave.cast_lead;
            let remote = flights[i].iter().any(|f| f.from != f.to);
            at = launch
                + if remote {
                    cfg.wave.travel
                } else {
                    (cfg.wave.travel * 0.55).max(0.12)
                };
            cursor = at + cfg.wave.impact_hold;
            phase(BeatKind::WaveCast { wave }, "Cast", start, launch, 0.6);
            phase(BeatKind::WaveFlight { wave }, "Flight", launch, at, 0.55);
            phase(BeatKind::WaveImpact { wave }, "Impact", at, cursor, 0.3);
            let mut casters = BTreeSet::new();
            let mut buffs = BTreeSet::new();
            let mut targets = BTreeMap::<_, Vec<usize>>::new();
            for f in &flights[i] {
                let from = slots[&f.from];
                let to = slots[&f.to];
                let color = f.color;
                if casters.insert(f.from) {
                    t.casts.push(UnitPulse {
                        slot: from,
                        start_t: start,
                        end_t: at,
                        color,
                    });
                }
                if from != to {
                    targets.entry(f.to).or_default().push(t.curves.len());
                    let tail = if f.damage {
                        cfg.curves.missile_tail_wipe
                    } else {
                        cfg.curves.status_tail_wipe
                    };
                    t.curves.push(ScheduledCurve {
                        round,
                        wave: Some(wave),
                        style: if f.damage {
                            CurveStyle::Missile
                        } else {
                            CurveStyle::Status
                        },
                        from,
                        to,
                        color,
                        launch_t: launch,
                        impact_t: at,
                        end_t: at + tail,
                        arch_offset: 0.,
                        width_scale: 1.,
                    });
                }
                if !f.damage && buffs.insert(f.to) {
                    let when = if from == to { launch } else { at };
                    t.buffs.push(UnitPulse {
                        slot: to,
                        start_t: when,
                        end_t: when + cfg.units.buff_duration,
                        color,
                    });
                }
            }
            for indices in targets.values() {
                let mid = (indices.len() - 1) as f32 * 0.5;
                for (j, &idx) in indices.iter().enumerate() {
                    t.curves[idx].arch_offset = (j as f32 - mid) * 0.75;
                }
            }
            if remote {
                t.cues.push((launch, TimelineCue::RemoteAttack));
            }
            if !buffs.is_empty() {
                t.cues.push((at, TimelineCue::Buff));
            }
        }
        let mut wounded = BTreeSet::new();
        let mut punched = BTreeSet::new();
        let mut dead = BTreeSet::new();
        let mut absorb = false;
        for e in events() {
            let slot = slots[&e.target];
            absorb |= e.consumed.iter().any(|c| c.absorbed > 0);
            if e.hp_delta != 0 || kind(e) == Kind::Strike {
                punched.insert(e.target);
            }
            match kind(e) {
                Kind::Death => {
                    dead.insert(e.target);
                }
                Kind::Revive => t.revivals.push(UnitRevival {
                    slot,
                    revive_t: at,
                    revive_end: at + 0.22,
                }),
                Kind::Hit | Kind::Sacrifice | Kind::Plague | Kind::Fatigue => {
                    wounded.insert(e.target);
                }
                Kind::Strike if strike.is_2024() && e.hp_delta < 0 => {
                    wounded.insert(e.target);
                    t.curves.push(ScheduledCurve {
                        round,
                        wave: None,
                        style: CurveStyle::StrikeDamage,
                        from: slots[&e.source],
                        to: slot,
                        color: [255; 3],
                        launch_t: at,
                        impact_t: at,
                        end_t: at + cfg.curves.damage_duration,
                        arch_offset: 0.,
                        width_scale: 1.,
                    });
                }
                _ => {}
            }
        }
        if absorb {
            t.cues.push((
                at + if strike_beat { 0.04 } else { 0. },
                TimelineCue::Absorb,
            ));
        }
        if !wounded.is_empty() {
            if !strike_beat {
                t.cues.push((at, TimelineCue::FaceHit));
            }
            t.cues.push((at, TimelineCue::Pain));
        }
        for id in wounded {
            t.pains.push(UnitPulse {
                slot: slots[&id],
                start_t: at,
                end_t: at + cfg.units.pain_duration,
                color: [255; 3],
            });
        }
        for id in punched {
            t.punches.push(UnitStatPunch {
                slot: slots[&id],
                start_t: at,
                duration: 0.26,
                is_hp: true,
            });
        }
        for &(id, hp) in &beat.hp {
            let Slot(side, n) = slots[&id];
            let line = &mut board.units[side];
            let power = teams[side].get(n).map_or(1, |u| u.body.power);
            if line.len() <= n {
                line.resize(n + 1, Default::default());
            }
            line[n] = State::from_chain_snapshot(power, hp.max(1), hp, Default::default());
        }
        for (side, line) in frame.lines.iter().enumerate() {
            t.max_counts[side] = t.max_counts[side].max(line.len());
            t.total_slots[side] = board.units[side].len();
            board.order[side] = line.iter().map(|id| slots[id].1).collect();
            for (rank, id) in line.iter().enumerate() {
                let slot = slots[id];
                let end = if close {
                    cursor
                } else {
                    at + 0.24_f32.min(cfg.wave.impact_hold)
                };
                match lines[side].iter().position(|v| v == id) {
                    None => t.spawns.push(UnitSpawn {
                        slot,
                        spawn_t: at,
                        spawn_end: end,
                        rank: rank as f32,
                    }),
                    Some(old) if old != rank => t.slides.push(RankSlide {
                        slot,
                        start_t: at,
                        end_t: end,
                        from_rank: old as f32,
                        to_rank: rank as f32,
                        hop: true,
                    }),
                    _ => {}
                }
            }
        }
        lines.clone_from(&frame.lines);
        t.boards.push(BoardTransition {
            t: at,
            round,
            wave: (!strike_beat).then_some(wave),
            board: board.clone(),
        });
        let next = report.replay.beats.get(i + 1);
        if !dead.is_empty() {
            let end = cursor + strike.death;
            for id in &dead {
                let slot = slots[id];
                let rank = lines[slot.0].iter().position(|v| v == id).unwrap_or(0);
                t.deaths.push(UnitDeath {
                    slot,
                    fatal_t: at,
                    dissolve_start: cursor,
                    dissolve_end: end,
                    front_start: None,
                    rank: rank as f32,
                });
            }
            t.cues.push((
                cursor,
                TimelineCue::Death {
                    double: dead.len() > 1,
                },
            ));
            phase(BeatKind::DeathDissolve, "Death", cursor, end, 0.45);
            cursor = end
                + if next.is_some_and(|b| b.key == "reaction") {
                    cfg.wave.after_death_gap
                } else {
                    0.
                };
        }
        if next.is_some_and(|b| b.key == "strike") {
            phase(
                BeatKind::Interval,
                "Interval",
                cursor,
                cursor + ROUND_INTERVAL,
                0.5,
            );
            cursor += ROUND_INTERVAL;
        }
    }
    t.cues.sort_by(|a, b| a.0.total_cmp(&b.0));
    t.total = cursor;
    t.final_board = board;
    t
}

/// Check every landing in reverse, including casualties, the turn after a
/// vacancy closes and summons that did not exist at the previous landing.
pub fn check(record: &run::Record, t: &BattleTimeline) {
    let report = record.report();
    let bodies = bodies(record.teams(), report);
    let beats: Vec<_> = t
        .beats
        .iter()
        .filter(|b| {
            matches!(
                b.kind,
                BeatKind::StrikeContact | BeatKind::StepUp | BeatKind::WaveImpact { .. }
            )
        })
        .collect();
    assert_eq!(beats.len(), report.frames.len());
    assert!(t.beats.windows(2).all(|p| p[0].end <= p[1].start));
    for (i, b) in beats.iter().enumerate().rev() {
        let (beat, frame) = record.at(i).unwrap();
        let board = t.board_at(b.focus);
        for u in &bodies {
            let Slot(side, n) = u.slot;
            let sample = t.sample_unit(side, n, b.focus);
            if let Some(&(_, hp)) = beat.hp.iter().find(|p| p.0 == u.source_id) {
                assert_eq!(sample.state.stats().health, hp, "beat {i}, {u:?}");
                if hp > 0 {
                    assert!(sample.visible, "beat {i}, {u:?}");
                }
            } else {
                assert!(!sample.visible);
            }
        }
        for (side, line) in frame.lines.iter().enumerate() {
            let ids: Vec<_> = board.order[side]
                .iter()
                .map(|&n| {
                    bodies
                        .iter()
                        .find(|u| u.slot == Slot(side, n))
                        .unwrap()
                        .source_id
                })
                .collect();
            assert_eq!(ids, *line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_recordings() {
        for name in [
            "shield-counter",
            "crowd",
            "summon",
            "sources",
            "return",
            "effects",
            "historical",
            "dense",
        ] {
            let record = showcase::record(name).unwrap();
            let report = record.report();
            let t = compile(
                record.teams(),
                report,
                &flights(report),
                StrikeSpec::default(),
                BattleConfig::default(),
            );
            check(&record, &t);
        }
    }
}
