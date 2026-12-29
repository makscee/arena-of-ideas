use super::*;

#[derive(Default, Serialize)]
pub struct Building {
    pub fused_units: usize,
    distinct_trigger: usize,
    legal_trigger: usize,
    wire_options: usize,
    units_with_wire: usize,
    positions_tried: usize,
    wire: Margin,
    trigger: Margin,
    position: Margin,
    screened: Margin,
    swing10: usize,
    swing10_pct: Margin,
    aligned_edits: usize,
    aligned_swing10: usize,
    aligned_swing10_pct: Margin,
    aligned_verified_swing10: usize,
    aligned_verified_swing10_pct: Margin,
    aligned_rejected_wrong_side: usize,
    aligned_rejected_inactive: usize,
    pub sensible: sensible::Summary,
    context_pairs: usize,
    context_ties: usize,
    context_flips: usize,
    context_flips10: usize,
    context_flip_pct: Margin,
}

// Sensitivity check for a trivial way to get large differences (for example
// aiming a shot at an ally). Affinity describes ordinary targets, so even
// aligned branches may fail, hit friends or have no target in a given fight.
pub(super) fn aligned(c: &Content, unit: &Unit) -> bool {
    unit.nodes.iter().all(|n| {
        let likes = c.abilities[&n.ability].likes;
        likes == Affinity::Any || unit.reach(c, n.parent, n.dir).side == likes
    })
}

#[derive(Default)]
pub struct History {
    owner: BTreeMap<u32, String>,
    seals: BTreeMap<u32, (Unit, usize)>,
    deployed: BTreeSet<Vec<u32>>,
}

struct Edit {
    action: Action,
    unit: Unit,
    screen: i32,
    check: i32,
    seal_index: Option<usize>,
}

fn moved(team: &mut Vec<Unit>, from: usize, to: usize) {
    let v = team.remove(from);
    team.insert(to, v);
}

fn positions(
    c: &Content,
    team: &mut Vec<Unit>,
    panels: &[Panel; 2],
    base: [i32; 2],
    at: At,
    a: &mut Audit,
) {
    let [screen, check] = panels;
    let mut best = None;
    for from in 0..team.len() {
        for to in 0..team.len() {
            if from == to || from == to + 1 {
                continue;
            } // adjacent inverse is the same board
            moved(team, from, to);
            let d = screen.score(c, team) - base[0];
            a.building.positions_tried += 1;
            if best.is_none_or(|(_, _, old): (_, _, i32)| d.abs() > old.abs()) {
                best = Some((from, to, d));
            }
            moved(team, to, from);
        }
    }
    if let Some((from, to, _)) = best {
        moved(team, from, to);
        let pp = check.pp(check.score(c, team) - base[1]);
        moved(team, to, from);
        a.building.position.add(at.start, pp);
        if pp.abs() >= 10. {
            a.example(
                "position",
                at,
                || json!({"action":Action::Reorder{from,to}, "delta_pp":pp}),
            );
        }
    }
}

// One peer per unfused body per fight. Keep the donated levels.
fn peer(c: &Content, u: &Unit) -> Option<Unit> {
    let h = c.hero(&u.looks[0])?;
    let p = c
        .heroes
        .iter()
        .filter(|x| {
            x.tier == h.tier && (x.trigger, x.ability, x.side) != (h.trigger, h.ability, h.side)
        })
        .min_by_key(|x| {
            (
                x.p.abs_diff(h.p) + x.hp.abs_diff(h.hp),
                x.level.abs_diff(h.level),
                &x.name,
            )
        })?;
    let mut other = make(c, u.id, p);
    other.p = u.p;
    other.hp = u.hp;
    other.battles = u.battles;
    other.nodes[0].level = (other.nodes[0].level + (u.nodes[0].level - h.level)).min(CAP);
    Some(other)
}

impl History {
    pub fn before(&mut self, c: &Content, r: &Run, action: &Action, index: usize) {
        match *action {
            Action::Buy { offer, .. } => {
                if let Some(o) = r.offers.get(offer).and_then(Option::as_ref) {
                    self.owner.insert(o.unit.id, o.unit.looks[0].clone());
                }
            }
            Action::Seal => {
                if let Some(f) = &r.fusion {
                    let u = r.at(f.unit).unwrap();
                    let alt = if u.trigger != f.other.trigger {
                        u.swap(c, &f.other, &f.moved)
                            .expect("legal historical trigger swap")
                    } else {
                        u.clone()
                    };
                    self.seals.insert(u.id, (alt, index));
                }
            }
            _ => {}
        }
    }

    pub fn inspect(
        &mut self,
        c: &Content,
        trial: &mut Content,
        r: &Run,
        panels: &[Panel; 2],
        at: At,
        a: &mut Audit,
    ) {
        let [screen, check] = panels;
        let mut team = r.team.clone();
        let base = [screen.score(c, &team), check.score(c, &team)];
        positions(c, &mut team, panels, base, at, a);

        // Only these actions change one wire while retaining every trigger.
        let actions = r.legal_actions(c);
        for (i, u) in r.team.iter().enumerate() {
            for (j, n) in u.nodes.iter().enumerate() {
                trial.law.probe.omit_node = Some(n.key);
                let pp = check.pp(base[1] - check.score(trial, &team));
                trial.law.probe.omit_node = None;
                let hero = &self.owner[&n.key];
                let h = a.heroes.get_mut(hero).unwrap();
                h.muted.add(at.start, pp);
                a.muted.entry(n.ability).or_default().add(at.start, pp);
                // A bypass can keep a child alive when the actual branch
                // would fizzle. Leaves are immune to this particular effect.
                if !u.nodes.iter().any(|child| child.parent == j as i8) {
                    h.muted_leaf.add(at.start, pp);
                    a.muted_leaf.entry(n.ability).or_default().add(at.start, pp);
                }
                if pp.abs() >= 10. {
                    a.example("muted",at,|| json!({"hero":hero,"unit":i,"key":n.key,"ability":n.ability,"delta_pp":pp}));
                }
            }
            if u.nodes.len() == 1 {
                if let Some(other) = peer(c, u) {
                    team[i] = other;
                    let pp = check.pp(base[1] - check.score(c, &team));
                    a.heroes
                        .get_mut(&u.looks[0])
                        .unwrap()
                        .peer
                        .add(at.start, pp);
                    if pp.abs() >= 10. {
                        a.example("peer",at,|| json!({"unit":i,"hero":u.looks[0],"peer":team[i].looks[0],"delta_pp":pp}));
                    }
                    team[i] = u.clone();
                }
                continue;
            }

            let mut keys: Vec<_> = u.nodes.iter().map(|n| n.key).collect();
            keys.sort_unstable();
            if !self.deployed.insert(keys) {
                continue;
            }
            a.building.fused_units += 1;
            let mut wires = vec![];
            for action in &actions {
                if let Action::MoveAbility { unit, key, to } = *action
                    && unit == i
                {
                    let v = u.move_ability(c, key, to).unwrap();
                    if &v == u || wires.iter().any(|e: &Edit| e.unit == v) {
                        continue;
                    }
                    team[i] = v.clone();
                    wires.push(Edit {
                        action: action.clone(),
                        unit: v,
                        screen: screen.score(c, &team) - base[0],
                        check: 0,
                        seal_index: None,
                    });
                }
            }
            a.building.wire_options += wires.len();
            a.building.units_with_wire += usize::from(!wires.is_empty());
            let mut trigger_edit = None;
            // A seal is irrevocable. The alternative is historical, not a
            // trigger the player can pick now or from a discarded ancestor.
            let (swapped, seal) = &self.seals[&u.id];
            let other = swapped.trigger;
            if other != u.trigger {
                a.building.distinct_trigger += 1;
                let mut v = u.clone();
                v.trigger = other;
                if v.validate(c).is_ok() {
                    a.building.legal_trigger += 1;
                    team[i] = v.clone();
                    trigger_edit = Some(Edit {
                        action: Action::SwapTrigger,
                        unit: v,
                        screen: screen.score(c, &team) - base[0],
                        check: 0,
                        seal_index: Some(*seal),
                    });
                }
            }
            team[i] = u.clone();
            sensible::audit(c, &mut team, i, (swapped, *seal), panels, base, at, a);
            let mut aligned_swing = false;
            let mut verified = false;
            if aligned(c, u)
                && let Some(e) = wires
                    .iter()
                    .chain(&trigger_edit)
                    .filter(|e| aligned(c, &e.unit))
                    .max_by_key(|e| e.screen.abs())
            {
                a.building.aligned_edits += 1;
                team[i] = e.unit.clone();
                let delta = check.score(c, &team) - base[1];
                aligned_swing = check.pp(delta).abs() >= 10. && delta.signum() == e.screen.signum();
                if aligned_swing {
                    // Preserve the frozen count. Independently validate the
                    // same winner, without selecting another if it fails.
                    team[i] = u.clone();
                    let (pp, wrong, inactive) = sensible::pair(c, &mut team, i, &e.unit, check);
                    assert_eq!(pp, check.pp(delta));
                    a.building.aligned_rejected_wrong_side += usize::from(wrong);
                    a.building.aligned_rejected_inactive += usize::from(inactive);
                    verified = !wrong && !inactive;
                }
            }
            a.building.aligned_verified_swing10 += usize::from(verified);
            a.building
                .aligned_verified_swing10_pct
                .add(at.start, if verified { 100. } else { 0. });
            a.building.aligned_swing10 += usize::from(aligned_swing);
            a.building
                .aligned_swing10_pct
                .add(at.start, if aligned_swing { 100. } else { 0. });

            let mut nominated: Vec<_> = wires
                .into_iter()
                .max_by_key(|e| e.screen.abs())
                .into_iter()
                .chain(trigger_edit)
                .collect();
            for e in &mut nominated {
                team[i] = e.unit.clone();
                e.check = check.score(c, &team) - base[1];
                let trigger = e.seal_index.is_some();
                let pp = check.pp(e.check);
                if trigger {
                    a.building.trigger.add(at.start, pp);
                } else {
                    a.building.wire.add(at.start, pp);
                }
                if pp.abs() >= 10. {
                    a.example(if trigger {"trigger"} else {"wire"},at,|| json!({
                        "unit":i, "heroes":u.looks, "action":e.action, "seal_index":e.seal_index,
                        "trigger":u.trigger, "alternative_trigger":e.unit.trigger, "delta_pp":pp
                    }));
                }
            }
            team[i] = u.clone();
            let mut swing = false;
            if let Some(e) = nominated.iter().max_by_key(|e| e.screen.abs()) {
                let pp = check.pp(e.check);
                a.building.screened.add(at.start, pp);
                swing = pp.abs() >= 10. && e.screen.signum() == e.check.signum();
                if team.len() >= 2 {
                    let j = if i > 0 { i - 1 } else { i + 1 };
                    team.swap(i, j);
                    let baseline = check.score(c, &team);
                    team[j] = e.unit.clone();
                    let alt = check.pp(check.score(c, &team) - baseline);
                    team[j] = u.clone();
                    team.swap(i, j);
                    let flip = pp * alt < 0.;
                    let strong = flip && pp.abs().min(alt.abs()) >= 10.;
                    a.building.context_pairs += 1;
                    a.building.context_ties += usize::from(pp * alt == 0.);
                    a.building.context_flips += usize::from(flip);
                    a.building.context_flips10 += usize::from(strong);
                    a.building
                        .context_flip_pct
                        .add(at.start, if flip { 100. } else { 0. });
                    if flip {
                        a.example(if strong {"context_flip"} else {"small_context_flip"},at,|| json!({
                            "unit":i,"heroes":u.looks,"action":e.action,"seal_index":e.seal_index,
                            "alternative_trigger":e.unit.trigger, "drag":Action::Reorder{from:i,to:j},
                            "delta_pp":pp, "after_drag_pp":alt
                        }));
                    }
                }
            }
            a.building.swing10 += usize::from(swing);
            a.building
                .swing10_pct
                .add(at.start, if swing { 100. } else { 0. });
        }
        debug_assert_eq!(team, r.team);
    }
}
