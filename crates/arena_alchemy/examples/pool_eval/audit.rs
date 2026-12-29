//! All measurement is downstream of choices. Retain the identity of every node,
//! including donors that disappear from Unit::looks when the shop stacks them.
use arena_alchemy::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Names = BTreeSet<String>;

#[derive(Default)]
pub struct History {
    names: BTreeMap<u32, String>,
    seals: BTreeMap<u32, String>,
    donors: BTreeMap<u32, Vec<String>>,
    other: Option<String>,
}

#[derive(Default, Serialize)]
pub struct Access {
    offered: Names,
    affordable: Names,
    stackable: Names,
    eligible: Names,
    bought: Vec<String>,
    stacked: Vec<String>,
    sold: Vec<String>,
    rows: u32,
    dead_rows: u32,
    reroll_gold: u32,
    active: Vec<String>,
    fused: Vec<String>,
    bench: Vec<String>,
    kept: Vec<String>,
}

impl Access {
    pub fn see(&mut self, c: &Content, run: &Run, fresh: bool) {
        let room = run.team.len() < c.team_size || run.bench_room().is_some();
        let mut available = false;
        for o in run.offers.iter().flatten() {
            let name = &o.unit.looks[0];
            self.offered.insert(name.clone());
            let exact = run.gold >= c.stack
                && run
                    .members()
                    .any(|(_, u)| u.nodes.iter().any(|n| n.ability == o.unit.nodes[0].ability));
            if exact {
                self.stackable.insert(name.clone());
            }
            if exact || room && run.gold >= c.cost {
                self.affordable.insert(name.clone());
                available = true;
            }
        }
        if fresh {
            self.rows += 1;
            self.dead_rows += u32::from(run.gold >= c.stack && !available);
        }
        for (_, a) in run.members() {
            if run.members().any(|(_, b)| can_fuse(c, a, b)) {
                self.eligible.extend(a.looks.iter().cloned());
            }
        }
    }

    pub fn before(&mut self, c: &Content, h: &mut History, run: &Run, action: &Action) {
        use Action::*;
        let offer_unit = |i: usize| &run.offers[i].as_ref().unwrap().unit;
        match *action {
            Buy { offer, .. } | BuyAndStack { offer, .. } => {
                let u = offer_unit(offer);
                let name = &u.looks[0];
                self.bought.push(name.clone());
                h.names.insert(u.id, name.clone());
                h.seals.insert(u.id, name.clone());
            }
            Fuse { from, .. } => {
                h.other = Some(h.seals[&run.at(from).unwrap().id].clone());
            }
            SwapTrigger => {
                let id = run.at(run.fusion.as_ref().unwrap().unit).unwrap().id;
                std::mem::swap(h.seals.get_mut(&id).unwrap(), h.other.as_mut().unwrap());
            }
            Sell { unit } => self
                .sold
                .extend(run.at(unit).unwrap().looks.iter().cloned()),
            Reroll => self.reroll_gold += c.reroll,
            StartFight => {
                for u in &run.team {
                    self.active.extend(u.looks.iter().cloned());
                    self.kept.push(h.seals[&u.id].clone());
                    if u.nodes.len() > 1 {
                        self.fused.extend(u.looks.iter().cloned());
                    }
                }
                for u in run.bench.iter().flatten() {
                    self.bench.extend(u.looks.iter().cloned());
                }
            }
            _ => {}
        }
        let (donor, into) = match *action {
            BuyAndStack { offer, into } => (offer_unit(offer), into),
            Stack { from, into } => (run.at(from).unwrap(), into),
            _ => return,
        };
        let node = run
            .at(into)
            .unwrap()
            .nodes
            .iter()
            .find(|n| n.ability == donor.nodes[0].ability)
            .unwrap();
        let name = &donor.looks[0];
        self.stacked.push(name.clone());
        let carried = h.donors.remove(&donor.id).unwrap_or_default();
        let trail = h.donors.entry(node.key).or_default();
        trail.push(name.clone());
        trail.extend(carried);
    }
}

#[derive(Serialize)]
struct Fired {
    hero: String,
    unit: usize,
    key: u32,
    trigger: Trigger,
    ability: Ability,
    parent: Option<Ability>,
    level: u32,
    count: u32,
    us: u32,
    them: u32,
    converted: u64,
    wakes: BTreeMap<Ability, u32>,
    targets: BTreeMap<String, u32>,
    restored: u64,
    stolen: [u64; 3],
}

#[derive(Serialize)]
pub struct Common {
    pub source: usize,
    pub opponent: usize,
    pub seed: u32,
    pub results: [Winner; 2],
}

#[derive(Serialize)]
pub struct Floor {
    pub floor: usize,
    seed: u32,
    result: Winner,
    turns: u32,
    biggest_hit: u32,
    budget: u32,
    spent: usize,
    triggers: [u32; 2],
    dropped: [u32; 2],
    #[serde(flatten)]
    access: Access,
    links: Vec<Fired>,
    pair: bool,
    chain_pair: bool,
    wake_pair: bool,
    contributed: Names,
    donors: Names,
    decisive: Names,
    decisive_donors: Names,
    sacrifices: u32,
    fizzles: u32,
    pub common: Vec<Common>,
}

fn changed(effect: &Change) -> bool {
    match *effect {
        Change::Damage { damage, .. } => damage > 0,
        Change::Shield { shield } => shield > 0,
        Change::Heal { heal } => heal > 0,
        Change::Vitality { vitality } => vitality > 0,
        Change::Strength { strength } => strength > 0,
        Change::Plague { plague } => plague > 0,
        Change::Bomb { bomb } => bomb > 0,
        Change::Expose { expose } => expose > 0,
        Change::Thorns { thorns } => thorns > 0,
        Change::Rob { rob, .. } => rob > 0,
        Change::Summon { summon, .. } => summon > 0,
        _ => false,
    }
}

// Attribute a grouped impact only to the last source and target. Earlier
// contributors and ordinary strikes are intentionally excluded from wakes.
fn impact_wake(f: &Fight, team: &[Unit], event: &Event, listener: &str) -> Option<Ability> {
    let cause = event.cause?;
    let (parent, source, victim) = match &f.events[cause].kind {
        EventKind::Death { unit, killer } => (f.events[cause].cause?, killer.as_ref()?, unit),
        EventKind::Slam { .. } => f.events[cause + 1..event.i].iter().find_map(|e| {
            if let EventKind::Queue {
                unit,
                trigger: Trigger::Dealt,
                source: Some(src),
                that: Some(target),
                ..
            } = &e.kind
                && unit == listener
                && e.cause == Some(cause)
            {
                Some((cause, src, target))
            } else {
                None
            }
        })?,
        _ => return None,
    };
    if source == listener {
        return None;
    }
    let i = source
        .strip_prefix('A')?
        .parse::<usize>()
        .ok()?
        .checked_sub(1)?;
    match &f.events[parent].kind {
        EventKind::Slam { hits, .. } => {
            let hit = hits.iter().find(|h| &h.unit == victim)?;
            let part = hit.parts.iter().rfind(|p| p.src.as_ref() == Some(source))?;
            if let OriginNode::Index(node) = part.node {
                return Some(team.get(i)?.nodes.get(node)?.ability);
            }
            None
        }
        EventKind::Node {
            ability,
            unit,
            sacrifice: Some(dead),
            ..
        } if unit == source && dead == victim => Some(*ability),
        _ => None,
    }
}

impl Floor {
    pub fn observe(floor: usize, access: Access, h: &History, f: &Fight, team: &[Unit]) -> Self {
        let mut out = Self {
            floor,
            seed: f.seed,
            result: f.winner,
            turns: f.turns,
            biggest_hit: f.biggest_hit,
            budget: f.budget,
            spent: f
                .triggers_per_turn
                .iter()
                .filter(|&&n| n >= f.budget)
                .count(),
            triggers: [0; 2],
            dropped: [0; 2],
            access,
            links: vec![],
            pair: false,
            chain_pair: false,
            wake_pair: false,
            contributed: Names::new(),
            donors: Names::new(),
            decisive: Names::new(),
            decisive_donors: Names::new(),
            sacrifices: 0,
            fizzles: 0,
            common: vec![],
        };
        let mut effective = Vec::new();
        let mut wake = None;
        for event in &f.events {
            match &event.kind {
                EventKind::Trigger { unit, .. } => {
                    out.triggers[usize::from(unit.starts_with('B'))] += 1;
                    effective.clear();
                    wake = match event.cause.map(|i| &f.events[i].kind) {
                        Some(EventKind::Node {
                            unit: src,
                            ability,
                            targets,
                            ..
                        }) if src.starts_with('A')
                            && src != unit
                            && targets.iter().any(|x| changed(&x.effect)) =>
                        {
                            Some(*ability)
                        }
                        _ => impact_wake(f, team, event, unit),
                    };
                }
                EventKind::Spent { dropped } => {
                    for id in dropped {
                        out.dropped[usize::from(id.starts_with('B'))] += 1;
                    }
                }
                EventKind::Node {
                    unit,
                    node,
                    parent,
                    ability,
                    level,
                    from,
                    a,
                    targets,
                    sacrifice,
                    fizzle,
                    ..
                } if unit.starts_with('A') => {
                    out.fizzles += u32::from(*fizzle);
                    out.sacrifices += u32::from(sacrifice.is_some());
                    // Damage is pending until the next impact. A victim sacrificed in
                    // the meantime disappears from that impact, even on a logged hit.
                    let landed = |e: &Effect| {
                        if !changed(&e.effect) {
                            return false;
                        }
                        if !matches!(e.effect, Change::Damage { .. }) {
                            return true;
                        }
                        f.events[event.i + 1..]
                            .iter()
                            .take_while(|x| x.turn == event.turn)
                            .find_map(|x| match &x.kind {
                                EventKind::Slam { hits, .. } => Some(hits),
                                _ => None,
                            })
                            .is_some_and(|hits| {
                                hits.iter().any(|hit| {
                                    hit.unit == e.unit
                                        && hit.parts.iter().any(|part| {
                                            part.src.as_ref() == Some(unit)
                                                && part.node == OriginNode::Index(*node)
                                        })
                                })
                            })
                    };
                    if *fizzle || sacrifice.is_none() && !targets.iter().any(landed) {
                        continue;
                    }
                    let pos = unit[1..].parse::<usize>().unwrap() - 1;
                    let u = &team[pos];
                    let key = u.nodes[*node].key;
                    let hero = &h.names[&key];
                    out.contributed.insert(hero.clone());
                    if let Some(donors) = h.donors.get(&key) {
                        out.donors.extend(donors.iter().cloned());
                    }
                    let link = if let Some(i) = out.links.iter().position(|l| l.key == key) {
                        &mut out.links[i]
                    } else {
                        out.links.push(Fired {
                            hero: hero.clone(),
                            unit: pos,
                            key,
                            trigger: u.trigger,
                            ability: *ability,
                            parent: (*parent >= 0).then(|| u.nodes[*parent as usize].ability),
                            level: *level,
                            count: 0,
                            us: 0,
                            them: 0,
                            converted: 0,
                            wakes: BTreeMap::new(),
                            targets: BTreeMap::new(),
                            restored: 0,
                            stolen: [0; 3],
                        });
                        out.links.last_mut().unwrap()
                    };
                    if let Some(source) = wake {
                        *link.wakes.entry(source).or_default() += 1;
                    }
                    out.wake_pair |= wake.is_some();
                    out.chain_pair |= effective.contains(parent);
                    out.pair = out.chain_pair || out.wake_pair;
                    effective.push(*node as i8);
                    link.count += 1;
                    link.converted += u64::from(a.saturating_sub(from.a.saturating_add(*level)));
                    for (j, e) in targets.iter().enumerate() {
                        if !landed(e) {
                            continue;
                        }
                        match e.effect {
                            Change::Heal { heal } => link.restored += heal as u64,
                            Change::Rob { rob, what } => {
                                let slot = match what {
                                    Source::Shield => 0,
                                    Source::Power => 1,
                                    Source::Hp => 2,
                                    Source::Damage | Source::Debuff => continue,
                                };
                                link.stolen[slot] += u64::from(rob);
                            }
                            _ => {}
                        }
                        if targets[..j]
                            .iter()
                            .any(|x| x.unit == e.unit && changed(&x.effect))
                        {
                            continue;
                        }
                        *link.targets.entry(e.unit.clone()).or_default() += 1;
                        if e.unit.starts_with('A') {
                            link.us += 1;
                        } else {
                            link.them += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    // Matched-fight intervention. Bypass each effect on its own, retaining the level
    // and chain. For donors reduce the receiving node only by that purchase's level.
    pub fn credit(&mut self, trial: &mut Content, h: &History, team: &[Unit], enemy: &[Unit]) {
        if self.result != Winner::A {
            return;
        }
        for l in &self.links {
            trial.law.probe.omit_node = Some(l.key);
            let result = fight(trial, team, enemy, self.seed, Log::Result).winner;
            trial.law.probe.omit_node = None;
            if result != Winner::A {
                self.decisive.insert(l.hero.clone());
            }
            if let Some(donors) = h.donors.get(&l.key) {
                for name in donors {
                    let mut reduced = team.to_vec();
                    let n = reduced[l.unit]
                        .nodes
                        .iter_mut()
                        .find(|n| n.key == l.key)
                        .unwrap();
                    n.level -= trial.hero(name).unwrap().level;
                    if fight(trial, &reduced, enemy, self.seed, Log::Result).winner != Winner::A {
                        self.decisive_donors.insert(name.clone());
                    }
                }
            }
        }
    }
}
