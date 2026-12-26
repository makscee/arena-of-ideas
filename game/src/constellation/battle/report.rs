//! Keep graph, bearer, activation and transferred-mark identities across waves.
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
        if !self.active.contains(&node) {
            self.active.push(node);
        }
        self.units.push(actor);
        if let Some(cast) = self
            .casts
            .iter_mut()
            .find(|c| c.actor == actor && c.source == source)
        {
            if !cast.nodes.contains(&node) {
                cast.nodes.push(node);
            }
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

    fn result(&mut self, id: SourceId, delta: i16) {
        if let Some((_, Badge::Hp(total))) = self.badges.iter_mut().find(|(u, b)| {
            *u == id && matches!(b, Badge::Hp(n) if n.signum()==i64::from(delta.signum()))
        }) {
            *total += i64::from(delta);
        } else {
            self.badges.push((id, Badge::Hp(i64::from(delta))));
        }
    }
}

pub(super) fn recorded_actions(f: &Fixture, flights: &[Vec<playback::Flight>]) -> Vec<Action> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut actions: Vec<Action> = Vec::new();
    let mut applications = BTreeMap::<StatusId, Status>::new();
    let mut parents = BTreeMap::new();
    for (i, beat) in f.beats().iter().enumerate() {
        let mut action = Action {
            live: beat.statuses.clone(),
            shift: beat.key == "close",
            strike: beat.key == "strike",
            ..Default::default()
        };
        let live: BTreeMap<_, _> = beat.statuses.iter().map(|s| (s.id, s)).collect();
        let mut spent = BTreeSet::new();
        let mut launches = flights[i].iter();
        for event in beat.waves.iter().flatten() {
            let detail = &f.report.details[&event.id];
            let target = event.target;
            if event.hp_delta != 0 {
                action.result(target, event.hp_delta);
            }
            for cost in &event.consumed {
                let st = &applications[&cost.status];
                if !live.contains_key(&st.id) && spent.insert(st.id) {
                    action.spent.push(st.clone());
                }
                match f.node(st.root).key.as_str() {
                    "shield" => {
                        action.fire(st.source, st.root, Some(st));
                        action.blocking.push(st.root);
                        action
                            .badges
                            .push((target, Badge::Block(st.root, cost.absorbed)));
                    }
                    "expose" => action.badges.push((target, Badge::Double(st.root))),
                    _ => {
                        if detail.kind != Kind::Steal || event.hp_delta != 0 {
                            action.fire(st.source, st.root, Some(st));
                        }
                        action
                            .badges
                            .push((target, Badge::Block(st.root, cost.charges)));
                    }
                }
            }
            for &id in &detail.granted {
                if let Some(parent) = detail.application {
                    parents.insert(id, parent);
                }
                let st = if let Some(&st) = live.get(&id) {
                    st.clone()
                } else {
                    let node = f.node(event.node.unwrap());
                    let value = Status {
                        id,
                        source: event.source,
                        bearer: target,
                        root: node.id,
                        charges: node.amount,
                        remaining: vec![],
                    };
                    if spent.insert(id) {
                        action.spent.push(value.clone());
                    }
                    value
                };
                action
                    .application_nodes
                    .entry(id)
                    .or_default()
                    .push(st.root);
                action
                    .badges
                    .push((st.bearer, Badge::Gain(st.root, st.charges, id)));
                applications.insert(id, st);
            }
            match detail.kind {
                Kind::Strike => action.units.extend([event.source, target]),
                Kind::Activate => {
                    let cue = if !f.crowd
                        && actions.last().is_some_and(|a| a.strike)
                        && beat.waves[0]
                            .iter()
                            .filter(|e| f.report.details[&e.id].kind == Kind::Activate)
                            .count()
                            == 1
                    {
                        actions.last_mut().unwrap()
                    } else {
                        &mut action
                    };
                    cue.fire(event.source, event.node.unwrap(), None);
                }
                Kind::Displaced | Kind::Death | Kind::Prevent | Kind::Steal | Kind::Fatigue => {
                    action.units.push(target);
                }
                Kind::Grant
                | Kind::Heal
                | Kind::Hit
                | Kind::Sacrifice
                | Kind::Treant
                | Kind::Skeleton
                | Kind::Revive
                | Kind::Swap
                | Kind::Plague => {
                    let flight = launches.next().unwrap();
                    debug_assert_eq!(flight.event, event.id);
                    let id = event.node.unwrap();
                    let carrier = detail
                        .application
                        .and_then(|app| applications.get(&app))
                        .filter(|st| {
                            st.bearer == flight.from
                                && st.source == event.source
                                && (flight.from != event.source || st.root == id)
                        });
                    let mut ancestor = detail.application;
                    while let Some(app) = ancestor {
                        if carrier.is_none_or(|st| st.id != app) {
                            action.application_nodes.entry(app).or_default().push(id);
                        }
                        ancestor = parents.get(&app).copied();
                    }
                    action.fire(event.source, id, carrier);
                    action.units.extend([flight.from, target]);
                    action.label = match f.node(id).key.as_str() {
                        "shield" => "Shield",
                        "thorn" if detail.kind == Kind::Hit => "Thorns",
                        "thorn" => "Grant",
                        "heal" | "expose" => "Block",
                        "shot" => "Hit",
                        key => rules::display_name(key),
                    }
                    .to_owned();
                }
            }
        }
        for st in &action.live {
            if let Some(old) = applications.get_mut(&st.id) {
                old.charges = st.charges;
            }
        }
        action
            .badges
            .sort_by_key(|(_, b)| !matches!(b, Badge::Hp(_)));
        action.label = match beat.key.as_str() {
            "close" => "Close gaps".into(),
            "strike" if !action.blocking.is_empty() => "Absorb".into(),
            "strike" if !f.crowd && !f.live_record => "Wound".into(),
            "strike" => "Strike".into(),
            "fatigue" => "Fatigue".into(),
            "plague" => "Plague".into(),
            _ if f.crowd || f.live_record => format!(
                "{} acting",
                action
                    .casts
                    .iter()
                    .map(|c| c.actor)
                    .collect::<BTreeSet<_>>()
                    .len()
            ),
            _ => action.label,
        };
        actions.push(action);
    }
    for a in &mut actions {
        a.units.sort();
        a.units.dedup();
    }
    actions
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missile_lights_the_shield_branch_that_granted_expose() {
        let f = Fixture::load();
        let actions = recorded_actions(&f, &playback::flights(&f.report));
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
        action.live = vec![older.clone(), newer.clone()].into();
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
        let actions = recorded_actions(&f, &playback::flights(&f.report));
        let impact = &actions[5];
        assert_eq!(
            impact.spent.iter().filter(|s| s.id == exposed.id).count(),
            1
        );
        assert!(
            actions[3]
                .live
                .iter()
                .any(|st| st.charges == 1 && f.node(st.root).key == "shield")
        );
        assert!(actions[3].spent.is_empty());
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
                        *hp.entry(event.target).or_insert(0) += i64::from(event.hp_delta);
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

#[cfg(test)]
mod records {
    use super::*;
    use arena_core::constellation::{roster, run::Record, showcase};
    use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};
    #[test]
    fn playback_and_reloaded_seek() {
        let pool = roster::pool().unwrap();
        let mut s = Session::new("shop", "");
        for name in [
            "shield-counter",
            "crowd",
            "summon",
            "sources",
            "return",
            "dense",
        ] {
            let record = showcase::record(name).unwrap();
            let saved = record.save();
            s.open_record(&record, false, None);
            assert!(s.playing);
            assert!(std::sync::Arc::ptr_eq(&s.f.report, &record.shared_report()));
            let loaded = Record::load(&pool, &saved).unwrap();
            let last = loaded.report().frames.len() - 1;
            s.open_record(&loaded, true, Some(last));
            assert!(!s.playing);
            assert_eq!(s.run.beat, last);
            for (i, b) in s.f.beats().iter().enumerate().rev() {
                let m = s.battle.moment_at(s.battle.beat_focus_time(i));
                assert_eq!(m.beat_index, i);
                assert_eq!(m.hp, b.hp, "{name} {i}");
                assert!(m.statuses.iter().eq(b.statuses.iter()));
            }
            assert_eq!(record.save(), saved);
            if name == "sources" {
                let b = &s.f.beats()[1];
                assert_eq!(b.statuses.len(), 3);
                let keys: Vec<_> = b
                    .statuses
                    .iter()
                    .filter(|st| s.f.node(st.root).key == "shield")
                    .map(|st| s.f.node(st.remaining[0]).key.as_str())
                    .collect();
                assert_eq!(keys, ["heal", "shot"]);
            }
        }
    }
    #[test]
    fn summons_can_be_inspected_in_rank_order() {
        let mut s = Session::new("record-historical", "");
        let t = s.battle.beat_focus_time(175);
        let count = s.battle.ranks_at(t);
        assert!(count > 40);
        let mut seen = std::collections::BTreeSet::new();
        for first in (0..count).step_by(5) {
            assert_eq!(s.battle.first_rank, first);
            for u in &s.f.units {
                let sample = s.battle.sample_unit(u.slot, t);
                if sample.visible {
                    assert!(BattleEngine::in_page(sample.rank));
                    assert!(seen.insert(u.source_id));
                }
            }
            s.battle.turn_page(t);
        }
        assert_eq!(s.battle.first_rank, 0);
        for id in s.f.report.frames[175].lines.iter().flatten() {
            assert!(seen.contains(id));
        }
    }

    #[test]
    fn replay_draws_at_rotated_sizes() {
        for name in [
            "summon",
            "sources",
            "return",
            "historical",
            "effects",
            "dense",
            "crowd",
            "shield-counter",
        ] {
            let mut s = Session::new(&format!("record-{name}"), "");
            let ctx = Context::default();
            let _ = ctx.run(Default::default(), theme::ensure_fonts);
            for i in (0..s.f.beats().len()).rev() {
                if name == "historical" && ![0, 172, 175, 176, 177, 178].contains(&i) {
                    continue;
                }
                if name == "dense" && ![0, 87, 89, 118].contains(&i) {
                    continue;
                }
                s.battle_time = s.battle.beat_focus_time(i);
                for (w, h) in [
                    (320., 568.),
                    (375., 667.),
                    (390., 720.),
                    (568., 320.),
                    (720., 390.),
                    (960., 600.),
                ] {
                    let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                    let mut probe = Probe::default();
                    let _ = ctx.run(
                        RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ctx| {
                            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                                probe = Probe::default();
                                probe.push_panel(screen);
                                show_battle(ui, &mut s, &mut probe, screen);
                            });
                        },
                    );
                    for (k, x, y, r) in &probe.exchange {
                        assert!(
                            screen.shrink(*r).contains(pos2(*x, *y)),
                            "{w} {name} beat {i} clips {k} at {x},{y} r={r}"
                        );
                    }
                    if matches!(name, "summon" | "return") && i == 1 {
                        assert!(
                            probe.text_rects.iter().any(|t| t.0 == "death"),
                            "{name} {w} lost death caption"
                        );
                    }
                    if name == "sources" && i == 1 {
                        let controls: Vec<_> = probe
                            .controls
                            .iter()
                            .filter(|(k, _, _)| k.starts_with("status-"))
                            .collect();
                        assert_eq!(controls.len(), 3, "{w} {controls:?}");
                        assert_ne!(
                            (controls[1].1, controls[1].2),
                            (controls[2].1, controls[2].2),
                            "{w}"
                        );
                    }
                }
            }
        }
    }
}
