//! Adapt report snapshots to native choreography without replaying combat rules.
//! All effects of a beat share the same flight and impact. Displacements belong
//! to the timeline's StepUp, even when they inherit a damaging node as cause.
use super::*;

#[derive(Clone)]
pub(super) struct Cast {
    pub actor: SourceId,
    pub source: SourceId,
    pub application: Option<StatusId>,
    pub nodes: Vec<NodeId>,
}

impl Action {
    fn fire(&mut self, source: SourceId, node: NodeId, carrier: Option<&Status>) -> SourceId {
        let actor = carrier.map_or(source, |st| st.bearer);
        if let Some(st) = carrier {
            self.application_nodes.entry(st.id).or_default().push(node);
        }
        self.active.push(node);
        self.units.push(actor);
        if let Some(cast) = self
            .casts
            .iter_mut()
            .find(|c| c.actor == actor && c.source == source)
        {
            cast.nodes.push(node);
        } else {
            self.casts.push(Cast {
                actor,
                source,
                application: carrier.map(|st| st.id),
                nodes: vec![node],
            });
        }
        actor
    }

    fn track_consumption(&mut self, st: &Status) {
        if !self.live.iter().chain(&self.spent).any(|s| s.id == st.id) {
            self.spent.push(st.clone());
        }
    }

    fn result(&mut self, id: SourceId, delta: i16) {
        if let Some((_, Badge::Hp(total))) = self
            .badges
            .iter_mut()
            .find(|(u, b)| *u == id && matches!(b, Badge::Hp(_)))
        {
            *total += delta;
        } else {
            self.badges.push((id, Badge::Hp(delta)));
        }
    }
}

fn snapshot(f: &Fixture, hp: &[(SourceId, u16)], statuses: &[Status]) -> Board {
    let mut units = [Vec::new(), Vec::new()];
    for u in &f.units {
        let mut effects = CoreStatus::default();
        for st in statuses.iter().filter(|st| st.bearer == u.source_id) {
            match f.node(st.root).key.as_str() {
                "shield" => effects.shield += st.charges,
                "thorn" => effects.thorns += st.charges,
                "expose" => effects.expose += st.charges,
                _ => unreachable!("unknown recorded status"),
            }
        }
        let health = hp
            .iter()
            .find(|(id, _)| *id == u.source_id)
            .map_or(u.entry().health, |v| v.1);
        units[u.slot.0].push(State::from_chain_snapshot(
            u.entry().power,
            u.entry().health,
            health,
            effects,
        ));
    }
    Board {
        order: [0, 1].map(|i| (0..units[i].len()).collect()),
        units,
        summons_created: 0,
        summons_created_by_side: [0, 0],
    }
}

pub(super) fn recorded_rounds(f: &Fixture) -> (Teams, Vec<Round>, Vec<Action>) {
    let teams: Teams = [0, 1].map(|side| {
        f.units
            .iter()
            .filter(|u| u.slot.0 == side)
            .map(|u| duel::Unit::plain(u.slot.1, u.entry().power, u.entry().health))
            .collect()
    });
    let mut board = snapshot(f, &[], &[]);
    let mut actions: Vec<Action> = Vec::new();
    let mut rounds: Vec<Round> = Vec::new();
    // A grant can disappear in the same settlement that kills its bearer.
    // Keep application identity even across that death and its last reaction.
    let mut applications = std::collections::BTreeMap::new();
    // A grant can create another grant (Shield -> Expose -> Missile).
    // Remember the actual ancestry, since another Shield can share every node.
    let mut parents = std::collections::BTreeMap::new();
    for (i, beat) in f.beats().iter().enumerate() {
        let mut reactions = Vec::new();
        let mut action = Action {
            live: beat.statuses.iter().cloned().collect(),
            ..Default::default()
        };
        for event in beat.waves.iter().flatten() {
            let detail = &f.report.details[&event.id];
            let target = event.target;
            if event.hp_delta != 0 {
                action.result(target, event.hp_delta);
            }
            for cost in &event.consumed {
                let st: &Status = &applications[&cost.status];
                if cost.absorbed > 0 {
                    action.fire(st.source, st.root, Some(st));
                    action.blocking.push(st.root);
                    action
                        .badges
                        .push((target, Badge::Block(st.root, cost.absorbed)));
                } else {
                    action.badges.push((target, Badge::Double(st.root)));
                    action.track_consumption(st);
                }
            }
            for &id in &detail.granted {
                if let Some(parent) = detail.application {
                    parents.insert(id, parent);
                }
                let node = f.node(event.node.unwrap());
                action
                    .application_nodes
                    .entry(id)
                    .or_default()
                    .push(node.id);
                if !action.live.iter().any(|st| st.id == id) {
                    action.spent.push(Status {
                        id,
                        source: event.source,
                        bearer: target,
                        root: node.id,
                        charges: node.amount,
                        remaining: vec![],
                    });
                }
                action
                    .badges
                    .push((target, Badge::Gain(node.id, node.amount, id)));
            }
            match detail.kind {
                Kind::Strike => {
                    action.strike = true;
                    action.units.extend([event.source, target]);
                }
                Kind::Displaced => {
                    action.shift = true;
                    action.label = "Close gaps";
                }
                Kind::Activate => {
                    // Keep the guided contact cue. In a crowd the trigger itself
                    // can be the only event a unit gets, with no living recipient.
                    let cue = if !f.crowd {
                        actions.last_mut().unwrap()
                    } else {
                        &mut action
                    };
                    cue.fire(event.source, event.node.unwrap(), None);
                }
                Kind::Death => {} // Native timeline schedules the dissolve.
                Kind::Grant | Kind::Heal | Kind::Hit => {
                    let id = event.node.unwrap();
                    let node = f.node(id);
                    let carrier = detail
                        .application
                        .map(|id| &applications[&id])
                        .filter(|st| {
                            // On-grant and on-apply continue at the caster. A block
                            // response or retaliation leaves the bearer instead.
                            actions.last().is_some_and(|a| {
                                a.blocking.contains(&st.root)
                                    && a.highlights(st.id).contains(&st.root)
                            }) || detail.actor == Some(st.bearer) && detail.kind == Kind::Hit
                        });
                    // fire() marks the carrier itself. Also light this node
                    // in any surviving fragments that still show its branch.
                    let mut ancestor = detail.application;
                    while let Some(app) = ancestor {
                        if carrier.is_none_or(|st| st.id != app) {
                            action.application_nodes.entry(app).or_default().push(id);
                        }
                        ancestor = parents.get(&app).copied();
                    }
                    let owner = action.fire(event.source, id, carrier);
                    action.units.push(target);
                    let (label, effect) = match node.key.as_str() {
                        "shield" => ("Shield", Effect::Shield(node.amount)),
                        "thorn" if detail.kind == Kind::Hit => {
                            ("Thorns", Effect::ThornsRetaliation(node.amount))
                        }
                        "thorn" => ("Grant", Effect::Thorns(node.amount)),
                        "heal" => ("Block", Effect::Mend(node.amount)),
                        "expose" => ("Block", Effect::Expose(node.amount)),
                        "shot" => ("Hit", Effect::MagicMissile(node.amount)),
                        _ => unreachable!("unknown recorded ability"),
                    };
                    action.label = label;
                    reactions.push(Reaction {
                        owner: f.unit(owner).slot,
                        target: f.unit(target).slot,
                        effect,
                    });
                }
                other => unreachable!("unexpected event in review fight: {other:?}"),
            }
        }
        for st in &action.live {
            applications.insert(st.id, st.clone());
        }
        action
            .badges
            .sort_by_key(|(_, b)| !matches!(b, Badge::Hp(_)));
        if action.strike {
            action.label = if !action.blocking.is_empty() {
                "Absorb"
            } else if f.crowd {
                "Strike"
            } else {
                "Wound"
            };
        } else if !action.shift && f.crowd {
            action.label = match action.casts.len() {
                1 => "1 acting",
                2 => "2 acting",
                3 => "3 acting",
                _ => "4 acting",
            };
        }
        let after = snapshot(f, &beat.hp, &action.live);
        if action.strike {
            let front = [0, 1].map(|side| f.unit(f.report.frames[i].lines[side][0]).slot.1);
            let pair = |b: &Board| [0, 1].map(|side| b[side][front[side]].stats());
            let before_pair = pair(&board);
            let after_pair = pair(&after);
            rounds.push(Round {
                front,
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
        } else if !action.shift {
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
        actions.push(action);
    }
    for a in &mut actions {
        a.units.sort();
        a.units.dedup();
    }
    (teams, rounds, actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missile_lights_the_shield_branch_that_granted_expose() {
        let f = Fixture::load();
        let (_, _, actions) = recorded_rounds(&f);
        let impact = &actions[5];
        let shield = impact
            .live
            .iter()
            .find(|st| f.node(st.root).key == "shield")
            .unwrap();
        let missile = *shield
            .remaining
            .iter()
            .find(|&&id| f.node(id).key == "shot")
            .unwrap();
        assert_eq!(impact.highlights(shield.id), &[missile]);
        for st in &impact.live {
            if st.id != shield.id {
                assert!(!impact.highlights(st.id).contains(&missile));
            }
        }
    }

    #[test]
    fn only_the_absorbing_application_lights_up() {
        let f = Fixture::load();
        let older = f
            .beats()
            .iter()
            .flat_map(|b| &b.statuses)
            .find(|st| f.node(st.root).key == "shield")
            .unwrap();
        let mut newer = older.clone();
        newer.id = StatusId(older.id.0 + 1);
        let mut action = Action::default();
        action.live.extend([older.clone(), newer.clone()]);
        action.fire(older.source, older.root, Some(older));
        assert_eq!(action.highlights(older.id), &[older.root]);
        assert!(action.highlights(newer.id).is_empty());
        action.fire(newer.source, newer.root, Some(&newer));
        assert_eq!(action.highlights(newer.id), &[newer.root]);
        assert_eq!(action.highlights(older.id), &[older.root]);
    }

    #[test]
    fn a_partial_spend_keeps_its_live_application() {
        let f = Fixture::load();
        let exposed = f.beats()[4]
            .statuses
            .iter()
            .find(|s| f.node(s.root).key == "expose")
            .unwrap();
        let mut action = Action::default();
        let mut remaining = exposed.clone();
        remaining.charges -= 1;
        action.live.push(remaining);
        action.track_consumption(exposed);
        assert!(action.spent.is_empty());
        action.live.clear();
        action.track_consumption(exposed);
        action.track_consumption(exposed);
        assert_eq!(action.spent.len(), 1);
    }

    #[test]
    fn simultaneous_flights_and_landings_match_the_report() {
        for crowd in [false, true] {
            let f = Fixture::scenario(crowd);
            let engine = BattleEngine::compile(&f);
            let mut flights = engine.timeline.curves.iter();
            for (action, beat) in engine.actions.iter().zip(f.beats()) {
                let mut hp = std::collections::BTreeMap::new();
                let mut grants = vec![];
                for event in beat.waves.iter().flatten() {
                    let detail = &f.report.details[&event.id];
                    if event.hp_delta != 0 {
                        *hp.entry(event.target).or_insert(0) += event.hp_delta;
                    }
                    for &id in &detail.granted {
                        let node = f.node(event.node.unwrap());
                        grants.push((event.target, Badge::Gain(node.id, node.amount, id)));
                    }
                    if !matches!(detail.kind, Kind::Hit | Kind::Heal | Kind::Grant) {
                        continue;
                    }
                    let node = event.node.unwrap();
                    let cast = action
                        .casts
                        .iter()
                        .find(|c| c.nodes.contains(&node))
                        .unwrap();
                    if cast.actor == event.target {
                        continue;
                    }
                    let curve = flights.next().unwrap();
                    assert_eq!(curve.from, f.unit(cast.actor).slot);
                    assert_eq!(curve.to, f.unit(event.target).slot);
                    assert_eq!(curve.color, theme::house_rgb(&f.node(node).key));
                    assert_eq!(action.launch, engine.clock.presentation(curve.launch_t));
                    assert_eq!(action.land, engine.clock.presentation(curve.impact_t));
                    for other in flights
                        .clone()
                        .filter(|c| c.impact_t == curve.impact_t && c.to == curve.to)
                    {
                        assert_ne!(curve.arch_offset, other.arch_offset);
                    }
                }
                let mut totals = vec![];
                let mut gains = vec![];
                for &(target, badge) in &action.badges {
                    match badge {
                        Badge::Hp(n) => totals.push((target, n)),
                        Badge::Gain(..) => gains.push((target, badge)),
                        _ => {}
                    }
                }
                totals.sort();
                assert!(totals.into_iter().eq(hp));
                assert_eq!(gains, grants);
            }
            assert!(flights.next().is_none());
        }
    }

    #[test]
    fn crowd_trace_and_formation() {
        let f = Fixture::scenario(true);
        assert_eq!((f.report.replay.seed, f.report.winner), (177, Some(0)));
        let mut next = 1;
        let trace: Vec<_> = f
            .beats()
            .iter()
            .zip(&f.report.frames)
            .map(|(beat, frame)| {
                assert_eq!(beat.waves.len(), 1);
                let entries = beat.waves[0]
                    .iter()
                    .map(|e| {
                        assert_eq!(e.id.0, next);
                        next += 1;
                        let d = &f.report.details[&e.id];
                        format!(
                            "{:?} {}.{}>{} {:+}",
                            d.kind,
                            e.source.0,
                            e.node.map_or(0, |n| n.0),
                            e.target.0,
                            e.hp_delta
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{} {entries}", frame.turn)
            })
            .collect();
        assert_eq!(
            trace,
            [
                "1 Strike 11.0>1 -2, Strike 1.0>11 -3, Death 1.0>11 +0",
                "1 Activate 3.6>3 +0, Activate 14.28>14 +0, Hit 14.29>1 -3, Activate 51.102>51 +0, Grant 51.103>1 +0, Activate 15.30>15 +0, Hit 15.31>1 -3, Death 14.29>1 +0",
                "1 Activate 2.4>2 +0, Hit 2.5>14 -4, Activate 3.6>3 +0, Hit 3.7>14 -2, Activate 51.102>51 +0, Death 2.5>14 +0",
                "1 Displaced 1.0>12 +0, Displaced 1.0>13 +0, Displaced 1.0>15 +0, Displaced 14.29>2 +0, Displaced 14.29>3 +0, Displaced 14.29>51 +0, Displaced 14.29>5 +0",
                "2 Strike 12.0>2 -1, Strike 2.0>12 -3",
                "2 Activate 12.24>12 +0, Grant 12.25>2 +0, Activate 3.6>3 +0, Hit 3.7>12 -2, Activate 51.102>51 +0, Grant 51.103>2 +0, Death 3.7>12 +0",
                "2 Grant 51.105>2 +0, Activate 15.30>15 +0, Hit 15.31>3 -3, Death 15.31>3 +0",
                "2 Activate 2.4>2 +0, Hit 2.5>15 -4, Activate 51.102>51 +0, Death 2.5>15 +0",
                "2 Displaced 3.7>13 +0, Displaced 15.31>51 +0, Displaced 15.31>5 +0",
                "3 Strike 13.0>2 -1, Strike 2.0>13 -3, Death 13.0>2 +0",
                "3 Grant 51.109>13 +0, Hit 51.105>13 -3, Activate 51.102>51 +0, Death 51.105>13 +0",
                "3 Displaced 13.0>51 +0, Displaced 13.0>5 +0",
            ]
        );
        let engine = BattleEngine::compile(&f);
        assert_eq!(
            engine
                .actions
                .iter()
                .map(|a| a.casts.len())
                .collect::<Vec<_>>(),
            [0, 4, 3, 0, 0, 3, 2, 2, 0, 1, 2, 0]
        );
        for (i, (a, b)) in engine.actions.iter().zip(f.beats()).enumerate() {
            let m = engine.moment_at(a.focus);
            assert_eq!(m.hp, b.hp, "beat {i}");
            assert!(m.statuses.iter().eq(b.statuses.iter()));
        }
    }
}
