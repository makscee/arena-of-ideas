use super::*;

impl Arena {
    pub(super) fn children(&self, parent: &Link, roles: &[(Direction, Id)]) -> Vec<Work> {
        let Some(graph) = self.graph(parent.owner) else {
            return vec![];
        };
        graph
            .nodes
            .iter()
            .filter_map(|n| {
                let (p, d) = n.parent?;
                if Some(p) != parent.node {
                    return None;
                }
                let target = roles.iter().find(|r| r.0 == d)?.1;
                Some(Work {
                    link: Link {
                        node: Some(n.id),
                        ..parent.clone()
                    },
                    target,
                    action: Action::Cast,
                })
            })
            .collect()
    }

    pub(super) fn branch(&mut self, parent: &Link, roles: &[(Direction, Id)]) {
        self.wave.next.extend(self.children(parent, roles));
    }

    // Trigger eligibility is per causal path. A continuation follows its
    // existing application and doesn't activate the source's root again.
    pub(super) fn trigger(&mut self, key: &str, cause: &Link, subject: Id, other: Option<Id>) {
        let side = self.field.side(subject);
        for graph in &self.report.replay.graphs {
            let owner = graph.owner;
            let root = &graph.nodes[0];
            if root.key != key || cause.path.contains(&owner) {
                continue;
            }
            let eligible = match key {
                "death" | "move" | "strike" | "hurt" => owner == subject,
                "slain" | "arrive" | "blood" => self.field.side(owner) != side,
                _ => owner != subject && self.field.side(owner) == side,
            };
            if !eligible || (key != "death" && !self.field.alive(owner)) {
                continue;
            }
            let mut roles = vec![(Up, owner)];
            match key {
                "death" | "falls" | "slain" => {
                    roles.push((Down, subject));
                    if let Some(killer) = other {
                        roles.push((Right, killer));
                    }
                }
                "strike" | "move" | "hurt" => {
                    if let Some(id) = other {
                        roles.push((Right, id));
                    }
                }
                _ => {
                    roles.push((Right, subject));
                    if let Some(id) = other {
                        roles.push((Left, id));
                    }
                }
            }
            let mut path = cause.path.clone();
            path.insert(owner);
            let link = Link {
                owner,
                node: Some(root.id),
                cause: cause.cause,
                via: None,
                path,
            };
            self.wave.next.push(Work {
                link,
                target: owner,
                action: Action::Trigger(roles),
            });
        }
    }

    pub(super) fn activate(
        &mut self,
        start: &Field,
        link: &Link,
        roles: &[(Direction, Id)],
    ) -> Result<(), Error> {
        let id = link.owner;
        if let Some(s) = self.active(start, id, "silence", 1).first() {
            let event = self.record(link, Kind::Prevent, Some(id), id, 0);
            self.consume(event, s, 1, 0);
            self.branch(&link.after(event).through(s), &[(Down, id)]);
            return Ok(());
        }
        let event = self.record(link, Kind::Activate, Some(id), id, 0);
        let activated = link.after(event);
        for s in self.active(start, id, "curse", usize::MAX) {
            self.consume(event, &s, s.charges, 0);
            if !start.alive(id) {
                // Death is a real trigger, but its caster has no HP left to lose.
                continue;
            }
            self.hit(
                start,
                &activated.through(&s),
                id,
                Kind::Hit,
                Some(s.source),
                s.charges,
            );
        }
        for child in self.children(&activated, roles) {
            self.resolve(start, child)?;
        }
        Ok(())
    }

    pub(super) fn settle(&mut self, start: &Field) {
        for (&id, &delta) in &self.wave.delta {
            let body = self.field.bodies.get_mut(&id).unwrap();
            body.hp = (i64::from(body.hp) + delta).clamp(0, body.max.into()) as u16;
            if self.wave.sacrifices.contains(&id) {
                body.hp = 0;
            }
        }
        let strikes: Vec<_> = self
            .wave
            .events
            .iter()
            .filter(|e| self.report.details[&e.id].kind == Kind::Strike)
            .map(|e| (e.source, e.target, e.id))
            .collect();
        self.feast(start, &strikes);
        self.settle_losses(start);
        // Events earned during resolution (e.g. Shatter) must also see
        // survival after the whole wave, before new death triggers are added.
        self.wave
            .next
            .retain(|w| !matches!(w.action, Action::Trigger(_)) || self.field.alive(w.target));
        for (actor, target, event) in strikes {
            let strike = Link::new(actor).after(event);
            if self.field.alive(actor) {
                self.trigger("strike", &strike, actor, Some(target));
            }
            for m in &start.marks {
                if m.skeleton && m.view.bearer == actor {
                    self.contact(&strike.through(&m.view), Right, target);
                }
            }
        }
        // Preserve the order of the first landed hit on each body. Owner
        // IDs are local to the recording, so map iteration is not an order.
        let mut wounds: Vec<_> = std::mem::take(&mut self.wave.wounds).into_iter().collect();
        wounds.sort_by_key(|(_, links)| links[0].cause);
        for (target, links) in &mut wounds {
            let target = *target;
            // A wound can depend on both a hit and the summon or return
            // that made this particular body available to hit.
            if let Some(origin) = self.body_origins.get(&target) {
                for link in links.iter_mut() {
                    link.path.extend(&origin.path);
                }
            }
            self.observe_wounds(target, links);
            if !self.field.alive(target) {
                self.death(start, target, links);
            }
        }
        // A Treant taking a vacant slot never pushes the reserves away
        // and back. Keep the original as well if a rescuer returned it.
        for &id in &self.wave.replacements {
            if !self.field.alive(id) {
                self.fallen.remove(&id);
                let side = self.field.side(id);
                self.field.lines[side].retain(|&v| v != id);
            }
        }
        for side in self.sides {
            let causes = std::mem::take(&mut self.wave.movement[side]);
            self.displaced(side, &start.lines[side], &causes);
        }
        // Keep Silence and Curse until Death gets its single activation.
        self.field.marks = std::mem::take(&mut self.field.marks)
            .into_iter()
            .filter(|m| {
                m.view.charges > 0
                    && (self.field.alive(m.view.bearer)
                        || self.wave.next.iter().any(|w| {
                            w.target == m.view.bearer && matches!(w.action, Action::Trigger(_))
                        }) && matches!(
                            self.report.replay.status_key(&m.view),
                            "silence" | "curse"
                        ))
            })
            .collect();
    }

    fn death(&mut self, start: &Field, id: Id, links: &[Link]) {
        let (cause, killer) = self.killing_blow(links);
        let event = self.record(&cause, Kind::Death, killer, id, 0);
        self.report.details.get_mut(&event).unwrap().contributors =
            links.iter().filter_map(|l| l.cause).collect();
        let death = cause.after(event);
        self.fallen.insert(id, death.clone());
        for key in ["death", "falls", "slain"] {
            self.trigger(key, &death, id, killer);
        }
        let mut infections = vec![];
        for m in self
            .field
            .marks
            .clone()
            .into_iter()
            .filter(|m| m.view.bearer == id && m.view.charges > 0)
        {
            let s = m.view;
            let mut l = death.through(&s);
            match self.report.replay.status_key(&s) {
                "plague" if !m.skeleton => infections.push(s),
                "summon" | "plague" => self.branch(&l, &[(Down, id)]),
                "bomb" => {
                    if let Some(origin) = self.bombs.get(&s.id) {
                        l.path.extend(origin);
                    }
                    l.path.insert(id);
                    self.branch(&l, &[(Down, id)]);
                    for target in start.neighbors(id) {
                        self.wave.next.push(Work {
                            link: l.clone(),
                            target,
                            action: Action::Hit(Kind::Hit, Some(id), s.charges),
                        });
                    }
                }
                _ => {}
            }
        }
        if let Some(s) = infections.first() {
            self.wave.next.push(Work {
                link: death.through(s),
                target: id,
                action: Action::Raise(infections),
            });
        }
    }

    fn displaced(&mut self, side: usize, before: &[Id], causes: &[Link]) {
        if causes.is_empty() {
            return;
        }
        let mut moves = vec![];
        for (i, &id) in self.field.lines[side].iter().enumerate() {
            if before.get(i) == Some(&id) || !before.contains(&id) || !self.field.alive(id) {
                continue;
            }
            let previous = before.get(i).copied().filter(|&p| self.field.alive(p));
            moves.push((id, previous));
        }
        // All movers answering this change belong to one causal group.
        // Mark them together only after collecting everyone's eligibility.
        let mut link = causes[0].clone();
        link.path
            .extend(causes.iter().flat_map(|l| l.path.iter().copied()));
        let first = self.wave.next.len();
        for (id, previous) in moves {
            let e = self.record(&link, Kind::Displaced, previous, id, 0);
            self.trigger("move", &link.after(e), id, previous);
        }
        let group: Vec<_> = self.wave.next[first..]
            .iter()
            .map(|w| w.link.owner)
            .collect();
        for w in &mut self.wave.next[first..] {
            w.link.path.extend(&group);
        }
    }

    pub(super) fn close_gaps(&mut self) {
        for side in self.sides {
            let before = self.field.lines[side].clone();
            let causes: Vec<_> = before
                .iter()
                .filter_map(|id| self.fallen.remove(id))
                .collect();
            self.field.lines[side] = self.field.living(side);
            self.displaced(side, &before, &causes);
        }
    }
}
