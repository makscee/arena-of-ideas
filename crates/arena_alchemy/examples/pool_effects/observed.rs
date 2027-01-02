//! Additional second-playtest tests. Keep the historical (sometimes broader)
//! signals in events.rs separate, including the empty Rob follow-up diagnostic.
use super::*;
use Ability::*;
use EventKind as E;
use target::{landed, right_side};

// Emit zeroes as well as successes, even on a field with no examples.
macro_rules! signals {
    ($($name:ident),+ $(,)?) => {
        #[derive(Default)]
        struct Signals { $( $name: bool, )+ }
        impl Signals {
            fn entries(self) -> Vec<(&'static str, bool)> {
                vec![$((stringify!($name), self.$name)),+]
            }
        }
    };
}

signals!(
    cleanse_fired,
    cleanse_ally,
    cleanse_plague,
    cleanse_bomb,
    cleanse_expose,
    cleanse_siphoned,
    cleanse_enemy_plague,
    cleanse_enemy_bomb,
    cleanse_enemy_expose,
    cleanse_enemy_siphoned,
    cleanse_multi,
    cleanse_hp_wake,
    eligible_cleanse_plague,
    eligible_cleanse_bomb,
    eligible_cleanse_expose,
    eligible_cleanse_siphoned,
    eligible_enemy_shield,
    eligible_enemy_power,
    eligible_enemy_hp,
    eligible_siphon_rob,
    rob_fired,
    rob_enemy,
    rob_hp,
    rob_power,
    rob_shield,
    rob_multi,
    rob_siphon_enemy_both,
    siphon_rob_enemy_both,
    siphon_fired,
    siphon_enemy,
    siphon_self_vitality,
    siphon_enemy_fork,
    siphon_damage_vitality,
    reanimate_shield,
    revived_sacrifice_hit,
    shield_adjacent_shield,
    shield_adjacent_break,
    shield_adjacent_break_damage,
    enemy_shield_fired,
    enemy_shield_wake,
    enemy_shield_break,
    enemy_shield_break_damage,
    break_ally,
    break_enemy,
    break_enemy_damage,
    feed_enemy_shield_break_damage,
    grow_both_aligned,
    allied_wake_aligned,
    ally_death_wake,
    enemy_death_wake,
    power_listener,
    plague_summon,
    fortress,
    berserk,
    grove,
    plague,
    gunline,
    sacrifice,
    lifeblood,
);

#[derive(Default)]
struct Cast<'a> {
    output: u32,
    revived: Option<&'a str>,
    robbed_hp: Option<&'a str>,
    drained: Option<&'a str>,
    fork: usize,
    damage: bool,
    vitality: bool,
    adjacent_break: bool,
    enemy_break: bool,
    feed_break: bool,
    stripped: bool,
}

fn ours(id: &str) -> bool {
    id.starts_with('A')
}

// Keep the original pool_eval wake attribution for grouped events. The last
// contributing attacker on the specified enemy must be a different player
// unit. An ordinary strike has no ability node and earns no credit.
fn impact_source(f: &Fight, event: &Event, listener: &str) -> Option<Ability> {
    let cause = event.cause?;
    let (slam, src, id) = match &f.events[cause].kind {
        E::Slam { .. } => f.events[cause + 1..event.i].iter().find_map(|e| {
            let E::Queue {
                unit,
                trigger: Trigger::Dealt,
                source: Some(src),
                that: Some(id),
                ..
            } = &e.kind
            else {
                return None;
            };
            (e.cause == Some(cause) && unit == listener).then_some((cause, src, id))
        })?,
        E::Death {
            unit,
            killer: Some(src),
        } => (f.events[cause].cause?, src, unit),
        _ => return None,
    };
    if !ours(src) || src == listener || ours(id) {
        return None;
    }
    let E::Slam { hits, .. } = &f.events[slam].kind else {
        return None;
    };
    let hit = hits.iter().find(|h| h.unit == *id)?;
    let part = hit.parts.iter().rfind(|p| p.src.as_ref() == Some(src))?;
    let OriginNode::Index(i) = part.node else {
        return None;
    };
    let actor = f.units.iter().find(|u| u.id == *src)?;
    Some(actor.nodes[i].ability)
}

// These are broad encounter denominators. A live target once had the
// resource. The player might not own or be able to aim the relevant counter.
fn opportunities(f: &Fight) -> Signals {
    let mut flags = Signals::default();
    let mut innate = BTreeMap::new();
    let mut strengthened = BTreeMap::<&str, u32>::new();
    let mut strike = None;
    for event in &f.events {
        for (id, s) in &event.after {
            if !s.alive {
                continue;
            }
            if ours(id) {
                flags.eligible_cleanse_plague |= s.plague > 0;
                flags.eligible_cleanse_expose |= s.expose > 0;
                flags.eligible_cleanse_bomb |= s.bomb > 0;
                flags.eligible_cleanse_siphoned |= s.siphoned > 0;
            } else {
                let base = innate.entry(id).or_insert(*s);
                flags.eligible_enemy_shield |= s.sh > 0;
                flags.eligible_enemy_hp |= s.hp > base.hp;
                flags.eligible_enemy_power |= s.p > base.p;
                flags.eligible_siphon_rob |= s.hp > base.hp && (s.sh > 0 || s.p > base.p);
            }
        }
        // Rob spends the credited Strength first (a conservative bound).
        // Capture at strike time, before any subsequent Strike activation.
        match &event.kind {
            E::Node {
                unit,
                ability,
                targets,
                ..
            } => {
                for t in targets.iter().filter(|t| ours(&t.unit)) {
                    match (ability, &t.effect) {
                        (Strength, Change::Strength { strength }) if ours(unit) => {
                            *strengthened.entry(&t.unit).or_default() += strength;
                        }
                        (
                            Rob,
                            Change::Rob {
                                what: Source::Power,
                                rob,
                            },
                        ) => {
                            let n = strengthened.entry(&t.unit).or_default();
                            *n = n.saturating_sub(*rob);
                        }
                        _ => {}
                    }
                }
            }
            E::Strike { unit, .. } if ours(unit) => {
                strike = strengthened
                    .get(unit.as_str())
                    .is_some_and(|&n| n > 0)
                    .then_some(unit);
            }
            E::Slam { hits, .. } => {
                if let Some(src) = strike.take() {
                    flags.berserk |= hits.iter().filter(|h| !ours(&h.unit)).any(|h| {
                        h.parts.iter().any(|p| {
                            p.node == OriginNode::Kind(DamageKind::Strike)
                                && p.src.as_ref() == Some(src)
                        })
                    });
                }
            }
            _ => {}
        }
    }
    flags
}

fn own_skeleton(f: &Fight, event: &Event) -> bool {
    let E::Summon { unit, .. } = &event.kind else {
        return false;
    };
    let death = &f.events[event.cause.unwrap()];
    let E::Death { unit: dead, .. } = &death.kind else {
        return false;
    };
    if !ours(unit) || death.after.contains_key(unit) {
        return false;
    }
    // The engine assigns Skeleton Source to the last caster adding Plague.
    f.events[..death.i].iter().rev().find_map(|e| {
        let E::Node {
            unit,
            ability: Plague,
            targets,
            ..
        } = &e.kind
        else {
            return None;
        };
        targets
            .iter()
            .any(|t| t.unit == *dead && matches!(t.effect, Change::Plague { plague: 1.. }))
            .then_some(ours(unit))
    }) == Some(true)
}

// Attribute a counter to the last positive application of that debuff.
// Keep all allied removals separately, including self-inflicted penalties.
fn enemy_debuff(f: &Fight, before: usize, id: &str, debuff: Ability) -> bool {
    f.events[..before].iter().rev().find_map(|e| {
        let E::Node {
            unit,
            ability,
            node,
            targets,
            fizzle: false,
            ..
        } = &e.kind
        else {
            return None;
        };
        (*ability == debuff
            && targets
                .iter()
                .any(|t| t.unit == id && landed(f, e, unit, *node, t)))
        .then_some(!ours(unit))
    }) == Some(true)
}

impl Signals {
    fn cleanse(&mut self, f: &Fight, e: &Event, t: &Effect) -> (&'static str, u32) {
        let was = f.events[e.i - 1].after[&t.unit];
        let now = e.after[&t.unit];
        let applied = |debuff| enemy_debuff(f, e.i, &t.unit, debuff);
        match t.effect {
            Change::Plague { plague } => {
                assert_eq!(was.plague - now.plague, plague);
                self.cleanse_plague = true;
                self.cleanse_enemy_plague |= applied(Plague);
                ("cleanse_plague", plague)
            }
            Change::Bomb { bomb } => {
                assert_eq!(was.bomb - now.bomb, bomb);
                self.cleanse_bomb = true;
                self.cleanse_enemy_bomb |= applied(Bomb);
                ("cleanse_bomb", bomb)
            }
            Change::Expose { expose } => {
                assert_eq!(was.expose - now.expose, expose);
                self.cleanse_expose = true;
                self.cleanse_enemy_expose |= applied(Expose);
                ("cleanse_expose", expose)
            }
            Change::Heal { heal } => {
                assert_eq!(now.hp - was.hp, heal);
                assert_eq!(was.siphoned - now.siphoned, heal as u32);
                self.cleanse_siphoned = true;
                self.cleanse_enemy_siphoned |= applied(Siphon);
                ("cleanse_siphoned", heal as u32)
            }
            _ => unreachable!("unexpected Cleanse effect"),
        }
    }
}

pub fn inspect(
    c: &Content,
    f: &Fight,
    amounts: &mut BTreeMap<&'static str, u64>,
) -> Vec<(&'static str, bool)> {
    let mut flags = opportunities(f);
    let mut add = |name, amount: u32| *amounts.entry(name).or_default() += u64::from(amount);
    let mut grow = BTreeMap::<usize, [bool; 2]>::new();
    let mut revived = BTreeSet::new();
    for event in &f.events {
        flags.plague |= own_skeleton(f, event);
        let E::Trigger { unit, trigger, .. } = &event.kind else {
            continue;
        };
        if !ours(unit) {
            continue;
        }
        let actor = f.units.iter().find(|u| u.id == *unit).unwrap();
        let cause = event.cause.unwrap();
        let supplier = &f.events[cause].kind;
        let mut shielded = None;
        let mut ally_source = None;
        if let E::Node {
            unit: giver,
            ability,
            node,
            targets,
            ..
        } = supplier
        {
            if ours(giver)
                && giver != unit
                && targets.iter().any(|t| {
                    right_side(c, *ability, &t.unit) && landed(f, &f.events[cause], giver, *node, t)
                })
            {
                ally_source = Some(*ability);
            }
            if *ability == Shield && giver != unit {
                shielded = targets.iter().find_map(|t| {
                    (matches!(t.effect, Change::Shield { shield: 1.. })).then_some(t.unit.as_str())
                });
            } else if *ability == Rob
                && !ours(giver)
                && targets.iter().any(|t| {
                    matches!(
                        t.effect,
                        Change::Rob {
                            what: Source::Shield,
                            rob: 1..
                        }
                    ) && ours(giver) != ours(&t.unit)
                })
            {
                shielded = Some(giver.as_str());
            }
        }
        let adjacent = *trigger == Trigger::Ashield
            && ally_source == Some(Shield)
            && shielded.is_some_and(ours);
        let feed = *trigger == Trigger::Eshield
            && matches!(supplier,E::Node {unit:giver, ability:Shield,..} if ours(giver))
            && shielded.is_some_and(|s| !ours(s));
        let external = *trigger == Trigger::Eshield
            && matches!(supplier,E::Node {unit:giver,..} if !ours(giver))
            && shielded.is_some_and(|s| !ours(s));
        flags.enemy_shield_fired |= external;
        let mut changed = false;
        let mut shot = false;
        let mut casts: [Cast; 3] = Default::default();
        for e in f.events[event.i + 1..]
            .iter()
            .take_while(|e| !matches!(e.kind, E::Done { .. }))
        {
            let E::Node {
                node,
                parent,
                ability,
                from,
                level,
                a,
                targets,
                sacrifice,
                fizzle: false,
                ..
            } = &e.kind
            else {
                continue;
            };
            if e.cause != Some(event.i) {
                continue;
            }
            let mut cast = Cast {
                output: *a,
                ..Default::default()
            };
            let mut positive = 0;
            let mut hit = false;
            let mut self_hp = false;
            let mut shield = None;
            let mut took_hp = None;
            let mut stole_other = None;
            let converted = *a > from.a.saturating_add(*level);
            flags.cleanse_fired |= *ability == Cleanse;
            flags.rob_fired |= *ability == Rob;
            flags.siphon_fired |= *ability == Siphon;
            for t in targets
                .iter()
                .filter(|t| right_side(c, *ability, &t.unit) && landed(f, e, unit, *node, t))
            {
                positive += 1;
                let id = t.unit.as_str();
                match (*ability, &t.effect) {
                    (Cleanse, _) => {
                        let (key, removed) = flags.cleanse(f, e, t);
                        add(key, removed);
                    }
                    (Rob, Change::Rob { rob, what }) => {
                        let name = match what {
                            Source::Hp => {
                                cast.robbed_hp = Some(id);
                                flags.rob_hp = true;
                                "rob_hp"
                            }
                            Source::Power => {
                                stole_other = Some(id);
                                flags.rob_power = true;
                                "rob_power"
                            }
                            Source::Shield => {
                                stole_other = Some(id);
                                flags.rob_shield = true;
                                "rob_shield"
                            }
                            Source::Damage | Source::Debuff => unreachable!(),
                        };
                        add(name, *rob);
                    }
                    (
                        Siphon,
                        Change::Rob {
                            rob,
                            what: Source::Hp,
                        },
                    ) => {
                        add("siphon_enemy", *rob);
                        flags.siphon_enemy = true;
                        took_hp = Some(id);
                        cast.drained = converted.then_some(id);
                    }
                    (
                        Break,
                        Change::Rob {
                            rob,
                            what: Source::Shield,
                        },
                    ) => {
                        flags.break_ally |= ours(id);
                        flags.break_enemy |= !ours(id);
                        add(
                            if ours(id) {
                                "break_ally"
                            } else {
                                "break_enemy"
                            },
                            *rob,
                        );
                        cast.stripped = converted && !ours(id);
                        if converted && Some(id) == shielded {
                            cast.feed_break = feed;
                            cast.adjacent_break = adjacent;
                            cast.enemy_break = external;
                            flags.shield_adjacent_break |= adjacent;
                            flags.enemy_shield_break |= external;
                        }
                    }
                    (Vitality, Change::Heal { .. } | Change::Vitality { .. }) => {
                        self_hp |= id == unit
                    }
                    (Reanimate, Change::Summon { revived: true, .. }) => {
                        cast.revived = Some(id);
                        revived.insert(id);
                    }
                    (Shield, Change::Shield { .. }) => {
                        shield = Some(id);
                        flags.shield_adjacent_shield |= adjacent;
                    }
                    (_, Change::Damage { .. }) => hit = true,
                    _ => {}
                }
            }
            changed |= positive > 0;
            shot |= hit && matches!(ability, Shot | Split | Ricochet);
            if *ability == Rob {
                flags.rob_enemy |= positive > 0;
                flags.rob_multi |= positive > 1;
            } else if *ability == Cleanse {
                flags.cleanse_ally |= positive > 0;
                flags.cleanse_multi |= positive > 1;
            } else if *ability == Bone
                && converted
                && hit
                && sacrifice.as_deref().is_some_and(|s| revived.contains(s))
            {
                flags.revived_sacrifice_hit = true;
            }
            if *parent >= 0 {
                let p = &mut casts[*parent as usize];
                let prior = actor.nodes[*parent as usize].ability;
                let arrow = c.abilities[&prior].sides[&actor.nodes[*node].dir];
                assert_eq!(
                    from.a, p.output,
                    "child must inherit this activation’s output"
                );
                if p.drained.is_some() {
                    p.fork += usize::from(positive > 0);
                    p.vitality |= self_hp && arrow == Target::Me;
                    p.damage |= hit;
                    flags.siphon_self_vitality |= p.vitality;
                    flags.siphon_enemy_fork |= p.fork >= 2;
                    flags.siphon_damage_vitality |= p.vitality && p.damage;
                }
                if arrow == Target::Same {
                    flags.reanimate_shield |= shield.is_some() && p.revived == shield;
                    flags.rob_siphon_enemy_both |=
                        converted && took_hp.is_some() && p.robbed_hp == took_hp;
                    flags.siphon_rob_enemy_both |=
                        stole_other.is_some() && p.drained == stole_other;
                }
                flags.break_enemy_damage |= hit && p.stripped;
                flags.feed_enemy_shield_break_damage |= hit && p.feed_break;
                cast.adjacent_break |= p.adjacent_break;
                cast.enemy_break |= p.enemy_break;
                flags.shield_adjacent_break_damage |= hit && cast.adjacent_break;
                flags.enemy_shield_break_damage |= hit && cast.enemy_break;
            }
            casts[*node] = cast;
        }
        if !changed {
            continue;
        }
        let impact = impact_source(f, event, unit);
        flags.allied_wake_aligned |= ally_source.is_some() || impact.is_some();
        flags.enemy_shield_wake |= external;
        flags.fortress |= adjacent && shot;
        flags.ally_death_wake |= *trigger == Trigger::Adeath;
        flags.enemy_death_wake |= *trigger == Trigger::Edeath;
        match (trigger, ally_source, supplier) {
            (Trigger::Ahp, Some(Grow), _) => grow.entry(cause).or_default()[0] = true,
            (Trigger::Apower, Some(Grow), _) => grow.entry(cause).or_default()[1] = true,
            (Trigger::Apower, Some(Strength), _) => flags.power_listener = true,
            (Trigger::Asummon, _, E::Summon { .. }) => {
                flags.plague_summon |= own_skeleton(f, &f.events[cause])
            }
            (Trigger::Ahp, Some(Cleanse), _) => flags.cleanse_hp_wake = true,
            (Trigger::Ahp, Some(Vitality), _) => flags.lifeblood = true,
            (Trigger::Asummon, Some(Treant), _) => flags.grove = true,
            (Trigger::Dealt, _, E::Slam { .. }) if shot => {
                flags.gunline |= matches!(impact, Some(Shot | Split | Ricochet))
            }
            (Trigger::Adeath, _, E::Death { unit: dead, .. }) => {
                if let Some(i) = f.events[cause].cause
                    && let E::Node {
                        ability: Bone,
                        unit: cannon,
                        sacrifice: Some(s),
                        ..
                    } = &f.events[i].kind
                {
                    flags.sacrifice |= ours(cannon) && unit != cannon && s == dead;
                }
            }
            _ => {}
        }
    }
    flags.fortress |= flags.shield_adjacent_shield || flags.shield_adjacent_break_damage;
    flags.sacrifice |= flags.revived_sacrifice_hit;
    flags.grow_both_aligned = grow.values().any(|x| *x == [true, true]);
    flags.entries()
}
