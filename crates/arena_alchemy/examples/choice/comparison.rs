//! Shared offline comparisons for the shop and independently drafted teams.
use arena_alchemy::*;

pub(super) fn quiet_slot(c: &Content) -> Trigger {
    Trigger::ALL
        .iter()
        .rev()
        .copied()
        .find(|t| *t >= Trigger::X0 && !c.triggers.contains_key(t))
        .expect("one free diagnostic trigger slot required")
}

pub(super) fn muted(c: &Content, quiet: Trigger, trigger: Trigger) -> Content {
    let mut v = c.clone();
    let mut d = v.triggers[&trigger].clone();
    d.hear = None;
    v.triggers.insert(quiet, d);
    v
}

pub(super) fn panel(len: usize, n: usize, seed: u32) -> Vec<(usize, u32)> {
    let mut rng = Rng(seed);
    let mut pick = (0..len).collect::<Vec<_>>();
    (0..n.min(len))
        .map(|i| {
            let j = i + rng.index(len - i);
            pick.swap(i, j);
            (pick[i], rng.draw() & !1)
        })
        .collect()
}

pub(super) fn habits(f: &Fight) -> [bool; 3] {
    let (mut joins, mut shields, mut front) = (false, false, false);
    for e in &f.events {
        match &e.kind {
            EventKind::Summon { unit, .. } => joins |= unit.starts_with('B'),
            EventKind::Node { targets, .. } => {
                for t in targets.iter().filter(|t| t.unit.starts_with('B')) {
                    joins |= matches!(t.effect, Change::Summon { .. });
                    shields |= matches!(t.effect,Change::Shield{shield} if shield>0);
                }
            }
            EventKind::Slam { kind, hits } if kind != "plague" => {
                front |= hits.iter().any(|h| {
                    h.total > 0
                        && h.unit.starts_with('B')
                        && e.after
                            .get(&h.unit)
                            .is_some_and(|s| s.rank == 0 && s.hp > 0)
                });
            }
            _ => (),
        }
    }
    [joins, shields, front]
}

pub(super) fn author<'a>(c: &Content, u: &'a Unit, a: Ability) -> &'a str {
    // A unit has at most one node of a given colour. A later stack does
    // not supply a new node or portrait.
    u.looks
        .iter()
        .find(|h| c.hero(h).unwrap().ability == a)
        .unwrap()
}

pub(super) fn listener<'a>(c: &Content, u: &'a Unit) -> Option<&'a str> {
    let mut people = u
        .looks
        .iter()
        .filter(|h| c.hero(h).unwrap().trigger == u.trigger);
    let first = people.next()?;
    people.next().is_none().then_some(first)
}
