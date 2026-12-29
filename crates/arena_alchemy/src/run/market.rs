//! Optional distribution experiments on the offline branch. All policies
//! see only the player's field and the row, before any fight. Frozen offers
//! stay in their slots. One draw per non-frozen slot under every policy.
use super::*;

/// A static potential connection. We do not predict whether the listener
/// survives, has the right neighbour, or receives anything during a fight.
fn supplies(c: &Content, from: &Unit, to: &Unit) -> bool {
    let Some(h) = c.triggers[&to.trigger].hear else {
        return false;
    };
    if from.id == to.id {
        return false;
    }
    from.nodes.iter().enumerate().any(|(i, n)| {
        c.abilities[&n.ability].acts.iter().any(|a| {
            let Some(t) = a.thing else {
                return false;
            };
            if !matches!(a.verb, Verb::Give | Verb::GiveHalf | Verb::Adapt) || t.event() != h.on {
                return false;
            }
            let target = if a.me || t == Thing::Body {
                Target::Me
            } else {
                let mut k = i;
                loop {
                    let child = from.nodes[k];
                    if child.parent < 0 {
                        break c.triggers[&from.trigger].sides[&child.dir];
                    }
                    let parent = child.parent as usize;
                    let dest = c.abilities[&from.nodes[parent].ability].sides[&child.dir];
                    if dest != Target::Same {
                        break dest;
                    }
                    k = parent;
                }
            };
            let foe = target.foe();
            if foe && a.verb == Verb::Adapt {
                return false;
            }
            let allowed = match h.whose {
                Whose::Ours => !foe,
                Whose::Theirs => foe,
                Whose::Both => true,
            };
            allowed && (h.who != Who::Me || (!foe && target != Target::Me))
        })
    })
}

impl Run {
    /// Can an existing unit supply this listener? Can this offer supply one
    /// already on the field? Is one of those missing all other supply?
    pub fn resource_fit(&self, c: &Content, offer: &Unit) -> [bool; 3] {
        let mut flags = [false; 3];
        for u in &self.team {
            flags[0] |= supplies(c, u, offer);
            if supplies(c, offer, u) {
                flags[1] = true;
                flags[2] |= !self.team.iter().any(|source| supplies(c, source, u));
            }
        }
        flags
    }

    pub(super) fn roll_experiment(&mut self, c: &Content, pool: &[&Hero], new_floor: bool) {
        use Market::*;
        let kind = c.law.probe.market;
        let mut taken = Vec::new();
        for o in self.offers.iter().flatten().filter(|o| o.frozen) {
            taken.push(c.hero(&o.unit.looks[0]).unwrap());
        }
        let mut first = true;
        let early = new_floor && (3..=6).contains(&self.floor);
        let mut partner: Option<Unit> = None;
        for slot in 0..self.offers.len() {
            if let Some(o) = &mut self.offers[slot]
                && o.frozen
            {
                o.frozen = !new_floor;
                continue;
            }
            // Repeated offers are allowed in every arm except the two
            // explicit variety controls. At most one resource-biased slot.
            let mut candidates = Vec::new();
            let prefer = match kind {
                Unique | Colours => true,
                Pair => early && partner.is_some(),
                Early => early && first,
                Fresh => new_floor && first,
                _ => first,
            };
            if prefer {
                for &h in pool {
                    let keep = match kind {
                        Unique => !taken.iter().any(|o| o.name == h.name),
                        Colours => !taken.iter().any(|o| {
                            c.abilities[&o.ability].colour == c.abilities[&h.ability].colour
                        }),
                        Tier => h.tier == c.tier(self.floor),
                        Pair => {
                            let next = make(c, self.next_id, h);
                            let prior = partner.as_ref().unwrap();
                            prior.looks != next.looks
                                && (supplies(c, prior, &next) || supplies(c, &next, prior))
                        }
                        Listener | Provider | Missing | Either | Fresh | Early => {
                            let [listen, provide, missing] =
                                self.resource_fit(c, &make(c, self.next_id, h));
                            match kind {
                                Listener => listen,
                                Provider => provide,
                                Missing => missing,
                                _ => listen || provide,
                            }
                        }
                        Off | Plain => unreachable!(),
                    };
                    if keep {
                        candidates.push(h);
                    }
                }
            }
            let list = if candidates.is_empty() {
                pool
            } else {
                &candidates
            };
            let h = list[self.rng.index(list.len())];
            taken.push(h);
            partner = (first && kind == Pair && early).then(|| make(c, self.next_id, h));
            self.offers[slot] = Some(Offer {
                unit: make(c, self.next_id, h),
                frozen: false,
            });
            self.next_id += 1;
            first = false;
        }
    }
}

impl Run {
    /// Keep every other draw in place. The residual fraction within one
    /// sampled bucket is uniform up to rounding by a single 32-bit draw.
    /// No replacement can consume a later offer's shop random number.
    pub(super) fn roll_filtered(
        &mut self,
        c: &Content,
        pool: &[&Hero],
        new_floor: bool,
        colour: Colour,
        mode: Shelf,
    ) {
        for slot in &mut self.offers {
            if let Some(o) = slot
                && o.frozen
            {
                o.frozen = !new_floor;
                continue;
            }
            let scaled = u64::from(self.rng.draw()) * (pool.len() as u64);
            let hero = pool[(scaled >> 32) as usize];
            let next = if c.abilities[&hero.ability].colour != colour {
                Some(hero)
            } else if mode == Shelf::Pass {
                None
            } else {
                let allowed = pool.iter().copied().filter(|h| {
                    (mode != Shelf::SameTier || h.tier == hero.tier)
                        && c.abilities[&h.ability].colour != colour
                });
                let n = allowed.clone().count() as u64;
                let rank = (u64::from(scaled as u32) * n) >> 32;
                allowed.into_iter().nth(rank as usize)
            };
            *slot = next.map(|h| Offer {
                unit: make(c, self.next_id, h),
                frozen: false,
            });
            self.next_id += 1;
        }
    }
}
