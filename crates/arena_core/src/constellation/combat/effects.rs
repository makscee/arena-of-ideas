use super::*;

impl Arena {
    pub(super) fn resolve(&mut self, start: &Field, w: Work) -> Result<(), Error> {
        let Work {
            link: l,
            target: t,
            action,
        } = w;
        let owner = l.owner;
        match action {
            Action::Trigger(roles) => return self.activate(start, &l, &roles),
            Action::Raise(marks) => return self.spawn(&l, t, &marks),
            Action::Hit(kind, actor, n) => {
                if start.alive(t) {
                    self.hit(start, &l, t, kind, actor, n);
                }
                return Ok(());
            }
            Action::Cast => {}
        }
        let node = self.node(&l).clone();
        let x = node.amount;
        let key = node.key.as_str();
        if key == "revive" {
            let b = self.field.bodies.get_mut(&t).unwrap();
            if b.hp == 0 && !b.returned && self.fallen.remove(&t).is_some() {
                b.returned = true;
                b.max = b.max.max(x);
                let e = self.record(&l, Kind::Revive, Some(owner), t, x.into());
                // A delayed Revive can come from an older summon. Its
                // rescuer need not be on the path of today's killing hit.
                let mut returned = l.after(e);
                returned.path.insert(owner);
                let origin = self.body_origins.entry(t).or_default();
                origin.path.extend(&returned.path);
                origin.arrival = Some(e);
                self.branch(&returned, &[(Left, owner)]);
            }
        } else if key == "summon" {
            self.spawn(&l, t, &[])?;
        } else if start.alive(t) {
            match key {
                "shot" => self.hit(start, &l, t, Kind::Hit, Some(owner), x),
                "heal" => {
                    let b = &start.bodies[&t];
                    let missing = self.wave.missing_hp.entry(t).or_insert(b.max - b.hp);
                    let n = x.min(*missing);
                    *missing -= n;
                    if n > 0 {
                        let e = self.record(&l, Kind::Heal, Some(owner), t, n.into());
                        self.trigger("recovery", &l.after(e), t, Some(owner));
                    }
                }
                "bone" if start.side(owner) == start.side(t) && self.wave.sacrifices.insert(t) => {
                    let hp = start.bodies[&t].hp;
                    let e = self.record(&l, Kind::Sacrifice, Some(owner), t, -i32::from(hp));
                    let sacrifice = l.after(e);
                    self.wave
                        .wounds
                        .entry(t)
                        .or_default()
                        .push(sacrifice.clone());
                    self.branch(&sacrifice, &[(Down, t)]);
                    let side = start.side(t);
                    let mut pool = start.living(1 - side);
                    for _ in 0..pool.len().min(hp as usize) {
                        let victim = pool.remove(self.rng[side].gen_range(pool.len()));
                        self.hit(start, &sacrifice, victim, Kind::Hit, Some(owner), x);
                    }
                }
                "bone" => {}
                "betray" => {
                    for victim in start.neighbors(t) {
                        self.hit(
                            start,
                            &l,
                            victim,
                            Kind::Hit,
                            Some(t),
                            x.saturating_mul(start.bodies[&t].power),
                        );
                    }
                }
                "swap" => self.swap(start, &l, t, x),
                _ => self.grant(&l, t),
            }
        }
        Ok(())
    }

    fn swap(&mut self, start: &Field, l: &Link, target: Id, count: u16) {
        let side = start.side(target);
        let mut line = start.living(side);
        let mut pos = line.iter().position(|&id| id == target).unwrap();
        let step = if pos + 1 == line.len() { -1 } else { 1 };
        for _ in 0..count {
            let Some(j) = pos.checked_add_signed(step).filter(|&j| j < line.len()) else {
                break;
            };
            let other = line[j];
            let slots = &mut self.field.lines[side];
            let a = slots.iter().position(|&v| v == target).unwrap();
            let b = slots.iter().position(|&v| v == other).unwrap();
            slots.swap(a, b);
            line.swap(pos, j);
            pos = j;
            let e = self.record(l, Kind::Swap, Some(target), other, 0);
            let swap = l.after(e);
            self.wave.movement[side].push(swap.clone());
            self.branch(&swap, &[(Up, target), (Right, other)]);
        }
    }

    fn spawn(&mut self, l: &Link, target: Id, infections: &[Status]) -> Result<(), Error> {
        self.next_unit = self.next_unit.checked_add(1).ok_or(Error::LimitExceeded)?;
        let id = Id(self.next_unit);
        let skeleton = !infections.is_empty();
        let (kind, hp, side, pos) = if skeleton {
            (Kind::Skeleton, 4, 1 - self.field.side(target), 0)
        } else {
            let s = self.field.side(target);
            let Some(i) = self.field.lines[s].iter().position(|&v| v == target) else {
                // A delayed source output may point at a long-gone caster.
                return Ok(());
            };
            if !self.field.alive(target) {
                self.wave.replacements.insert(target);
            }
            (Kind::Treant, self.node(l).amount, s, i)
        };
        self.field.bodies.insert(
            id,
            Body {
                birth: self.field.bodies.len(),
                side,
                hp,
                max: hp,
                power: 1,
                returned: false,
            },
        );
        self.field.lines[side].insert(pos, id);
        let event = self.record(l, kind, Some(l.owner), id, 0);
        self.body_origins.insert(
            id,
            BodyOrigin {
                path: l.path.clone(),
                arrival: Some(event),
            },
        );
        let arrival = l.after(event);
        self.wave.movement[side].push(arrival.clone());
        if skeleton {
            for s in infections {
                let via = self.arm(&arrival.through(s), id, true);
                self.report
                    .details
                    .get_mut(&event)
                    .unwrap()
                    .granted
                    .push(via);
            }
        } else {
            let via = self.arm(&arrival, id, false);
            self.report
                .details
                .get_mut(&event)
                .unwrap()
                .granted
                .push(via);
            self.branch(
                &Link {
                    via: Some(via),
                    ..arrival.clone()
                },
                &[(Up, id), (Left, l.owner)],
            );
        }
        for key in ["join", "arrive"] {
            self.trigger(key, &arrival, id, Some(l.owner));
        }
        Ok(())
    }

    fn grant(&mut self, l: &Link, target: Id) {
        let event = self.record(l, Kind::Grant, Some(l.owner), target, 0);
        let via = self.arm(&l.after(event), target, false);
        if self.node(l).key == "bomb" {
            self.bombs.insert(via, l.path.clone());
        }
        let grant = Link {
            via: Some(via),
            ..l.clone()
        };
        self.report
            .details
            .get_mut(&event)
            .unwrap()
            .granted
            .push(via);
        if matches!(
            self.node(l).key.as_str(),
            "shield" | "silence" | "curse" | "expose"
        ) {
            self.branch(&grant.after(event), &[(Up, target)]);
        }
    }

    fn arm(&mut self, l: &Link, bearer: Id, skeleton: bool) -> StatusId {
        let root = self.node(l);
        let mut remaining = vec![];
        for n in &self.graph(l.owner).unwrap().nodes {
            let Some((parent, dir)) = n.parent else {
                continue;
            };
            let delayed = match root.key.as_str() {
                "shield" | "silence" | "curse" | "expose" => dir != Up,
                "summon" => matches!(dir, Right | Down),
                "plague" if skeleton => dir != Up,
                _ => true,
            };
            if (parent == root.id && delayed) || remaining.contains(&parent) {
                remaining.push(n.id);
            }
        }
        let id = StatusId(self.next_status + 1);
        let view = Status {
            id,
            source: l.owner,
            bearer,
            root: root.id,
            charges: root.amount,
            remaining,
        };
        let delayed = match root.key.as_str() {
            "plague" if !skeleton => Some(Delayed::Plague(l.through(&view))),
            "feast" => Some(Delayed::Feast(l.through(&view))),
            _ => None,
        };
        self.next_status = id.0;
        self.field.marks.push(Mark {
            delayed,
            view,
            turn: self.turn,
            skeleton,
        });
        id
    }

    pub(super) fn active(
        &mut self,
        start: &Field,
        id: Id,
        key: &'static str,
        limit: usize,
    ) -> Vec<Status> {
        let eligible = &self.field.marks[..start.marks.len()];
        let matches =
            |s: &Status| s.bearer == id && s.charges > 0 && self.report.replay.status_key(s) == key;
        // A short list is cheaper to scan than to index.
        if eligible.len() < 32 {
            return eligible
                .iter()
                .map(|m| &m.view)
                .filter(|s| matches(s))
                .take(limit)
                .cloned()
                .collect();
        }
        let positions = self.wave.active.entry((id, key)).or_insert_with(|| {
            eligible
                .iter()
                .enumerate()
                .filter_map(|(i, m)| matches(&m.view).then_some(i))
                .collect()
        });
        while positions
            .front()
            .is_some_and(|&i| eligible[i].view.charges == 0)
        {
            positions.pop_front();
        }
        positions
            .iter()
            .map(|&i| &eligible[i].view)
            .filter(|s| s.charges > 0)
            .take(limit)
            .cloned()
            .collect()
    }

    pub(super) fn consume(&mut self, event: EventId, s: &Status, n: u16, absorbed: u16) {
        let marks = &mut self.field.marks;
        let index = marks.binary_search_by_key(&s.id, |m| m.view.id).unwrap();
        marks[index].view.charges -= n;
        let e = self
            .wave
            .events
            .iter_mut()
            .rev()
            .find(|e| e.id == event)
            .unwrap();
        e.consumed.push(Consumption {
            status: s.id,
            charges: n,
            absorbed,
        });
    }

    // Infection is an impact effect. Register it before the death sweep so
    // the same blow can infect and raise. Other children use the next wave.
    pub(super) fn contact(&mut self, l: &Link, d: Direction, t: Id) {
        for child in self.children(l, &[(d, t)]) {
            if self.node(&child.link).key == "plague" {
                self.grant(&child.link, t);
            } else {
                self.wave.next.push(child);
            }
        }
    }

    pub(super) fn ticks(&self) -> Vec<Work> {
        self.field
            .marks
            .iter()
            .filter(|m| m.turn < self.turn)
            .filter_map(|m| {
                let Delayed::Plague(tick) = m.delayed.as_ref()? else {
                    return None;
                };
                Some(Work {
                    link: tick.clone(),
                    target: m.view.bearer,
                    action: Action::Hit(Kind::Plague, None, m.view.charges),
                })
            })
            .collect()
    }
}
