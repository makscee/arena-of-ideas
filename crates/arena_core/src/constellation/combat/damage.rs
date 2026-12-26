use super::*;

impl Arena {
    pub(super) fn hit(
        &mut self,
        start: &Field,
        l: &Link,
        target: Id,
        kind: Kind,
        actor: Option<Id>,
        amount: u16,
    ) {
        let event = self.record(l, kind, actor, target, 0);
        let hit = l.after(event);
        let damage = self.damage(start, &hit, target, actor, amount);
        let e = self
            .wave
            .events
            .iter_mut()
            .rev()
            .find(|e| e.id == event)
            .unwrap();
        e.hp_delta = -(damage.min(i16::MAX as u16) as i16);
        *self.wave.delta.get_mut(&target).unwrap() -= i64::from(damage);
        if damage > 0 {
            self.report.details.get_mut(&event).unwrap().hp_lost = damage;
            self.wave
                .wounds
                .entry(target)
                .or_default()
                .push(hit.clone());
            // Preserve earned order relative to contact branches. Heal can
            // still change which hits take HP until the entire wave lands.
            let first = self.wave.next.len();
            self.retaliate(start, &hit, target, actor);
            if l.node.is_some() {
                match self.node(l).key.as_str() {
                    "curse" => self.branch(&hit, &[(Down, target)]),
                    "plague" => self.branch(&hit, &[(Up, target)]),
                    _ => {}
                }
            }
            for index in first..self.wave.next.len() {
                self.wave.loss_required.insert(index, event);
            }
        }
        if l.node.is_none() {
            return;
        }
        match self.node(l).key.as_str() {
            "shot" => self.contact(&hit, Up, target),
            "betray" => {
                self.branch(&hit, &[(Up, actor.unwrap())]);
                self.contact(&hit, Right, target);
            }
            "bone" | "bomb" | "thorn" => self.contact(&hit, Right, target),
            _ => {}
        }
    }

    fn damage(&mut self, start: &Field, hit: &Link, t: Id, actor: Option<Id>, n: u16) -> u16 {
        if n == 0 {
            return 0;
        }
        let exposed = self.active(start, t, "expose", usize::MAX);
        let amplified = self.amplify(hit, t, exposed, n);
        // Each live Shield stops at least one damage. One additional
        // application distinguishes a spent prefix from a full Shatter.
        let shields = self.active(start, t, "shield", usize::from(amplified) + 1);
        self.absorb(hit, t, actor, shields, amplified)
    }

    fn amplify(&mut self, hit: &Link, t: Id, exposed: Vec<Status>, mut n: u16) -> u16 {
        let mut sources = BTreeSet::new();
        for s in exposed {
            if sources.insert(s.source) {
                n = n.saturating_mul(2);
                self.consume(hit.cause.unwrap(), &s, 1, 0);
                self.branch(&hit.through(&s), &[(Down, t)]);
            }
        }
        n
    }

    fn absorb(
        &mut self,
        hit: &Link,
        t: Id,
        actor: Option<Id>,
        shields: Vec<Status>,
        mut n: u16,
    ) -> u16 {
        let count = shields.len();
        for (i, s) in shields.into_iter().enumerate() {
            if n == 0 {
                break;
            }
            let spent = s.charges.min(n);
            self.consume(hit.cause.unwrap(), &s, spent, spent);
            n -= spent;
            let mut roles = vec![(Down, t)];
            if let Some(attacker) = actor {
                roles.push((Right, attacker));
            }
            self.branch(&hit.through(&s), &roles);
            if i + 1 == count && spent == s.charges {
                self.trigger("shatter", hit, t, actor);
            }
        }
        n
    }

    fn retaliate(&mut self, start: &Field, hit: &Link, t: Id, actor: Option<Id>) {
        for s in self.active(start, t, "thorn", usize::MAX) {
            if hit.path.contains(&t) {
                continue;
            }
            let mut link = hit.through(&s);
            link.path.insert(t);
            self.branch(&link, &[(Down, t)]);
            if let Some(attacker) = actor {
                self.wave.next.push(Work {
                    link,
                    target: attacker,
                    action: Action::Hit(Kind::Hit, Some(t), s.charges),
                });
            }
        }
        if let Some(attacker) = actor {
            for s in self.active(start, t, "summon", usize::MAX) {
                self.branch(&hit.through(&s), &[(Right, attacker)]);
            }
        }
    }

    pub(super) fn observe_wounds(&mut self, t: Id, links: &[Link]) {
        for l in links {
            let d = &self.report.details[&l.cause.unwrap()];
            let (kind, actor) = (d.kind, d.actor);
            if d.hp_lost == 0 || kind == Kind::Sacrifice {
                continue;
            }
            self.trigger("hurt", l, t, actor);
            self.trigger("wound", l, t, actor);
            if kind != Kind::Strike {
                self.trigger("blood", l, t, actor);
            }
        }
    }

    pub(super) fn settle_losses(&mut self, start: &Field) {
        for (target, links) in &self.wave.wounds {
            // Recover starting HP plus this wave's healing from the net
            // change. Each hit can only spend what earlier hits left.
            let mut hp = i64::from(start.bodies[target].hp) + self.wave.delta[target];
            for link in links {
                hp += i64::from(self.report.details[&link.cause.unwrap()].hp_lost);
            }
            for link in links {
                let d = self.report.details.get_mut(&link.cause.unwrap()).unwrap();
                d.hp_lost = i64::from(d.hp_lost).min(hp) as u16;
                hp -= i64::from(d.hp_lost);
                if d.kind == Kind::Sacrifice {
                    hp = 0;
                }
            }
        }
        let mut index = 0;
        self.wave.next.retain(|_| {
            let required = self.wave.loss_required.get(&index);
            index += 1;
            required.is_none_or(|event| self.report.details[event].hp_lost > 0)
        });
    }

    pub(super) fn killing_blow(&self, links: &[Link]) -> (Link, Option<Id>) {
        // Keep every contributor's path even though just one hit took
        // the final HP. Later contact must not change the killer.
        let mut cause = links
            .iter()
            .rev()
            .find(|l| self.report.details[&l.cause.unwrap()].hp_lost > 0)
            .expect("a death must take HP")
            .clone();
        cause
            .path
            .extend(links.iter().flat_map(|l| l.path.iter().copied()));
        let killer = self.report.details[&cause.cause.unwrap()].actor;
        (cause, killer)
    }

    pub(super) fn feast(&mut self, start: &Field, strikes: &[(Id, Id, EventId)]) {
        // Both thefts read post-strike HP before either changes it.
        let mut changes = BTreeMap::<Id, i64>::new();
        for &(thief, prey, event) in strikes {
            if !self.field.alive(thief) {
                continue;
            }
            // Spend only the HP left by the strike. Gains from the opposite
            // strike stay in changes until both fronts have finished.
            let mut remaining = self.field.bodies[&prey].hp;
            for mark in &start.marks {
                let Some(Delayed::Feast(grant)) = &mark.delayed else {
                    continue;
                };
                let s = &mark.view;
                if s.bearer != prey || start.side(s.source) != start.side(thief) {
                    continue;
                }
                // The strike spends the mark. Its wound and continuations
                // still belong to that specific grant's reaction path.
                let link = grant.after(event);
                let taken = remaining.min(s.charges);
                remaining -= taken;
                let e = self.record(&link, Kind::Steal, Some(thief), prey, -i32::from(taken));
                // The mark is spent even if the strike left nothing to steal.
                self.consume(e, s, s.charges, 0);
                if taken == 0 {
                    continue;
                }
                let gain = self.record(
                    &link.after(e),
                    Kind::Steal,
                    Some(thief),
                    thief,
                    taken.into(),
                );
                self.branch(&link.after(gain), &[(Up, prey), (Right, thief)]);
                *changes.entry(thief).or_default() += i64::from(taken);
                *changes.entry(prey).or_default() -= i64::from(taken);
                let body = self.field.bodies.get_mut(&thief).unwrap();
                body.max = body.max.saturating_add(taken);
                self.wave
                    .wounds
                    .entry(prey)
                    .or_default()
                    .push(link.after(e));
            }
        }
        for (id, delta) in changes {
            let b = self.field.bodies.get_mut(&id).unwrap();
            b.hp = (i64::from(b.hp) + delta).clamp(0, b.max.into()) as u16;
        }
    }
}
