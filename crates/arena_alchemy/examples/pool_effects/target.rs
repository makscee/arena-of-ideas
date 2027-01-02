//! Interpret actual recipients of v2/v3 combat effects for both diagnostics.
use EventKind as E;
use arena_alchemy::*;

pub fn right_side(c: &Content, ability: Ability, id: &str) -> bool {
    match c.abilities[&ability].likes {
        Affinity::Us => id.starts_with('A'),
        Affinity::Foe => id.starts_with('B'),
        Affinity::Any => true,
    }
}

// Combat records actual deltas, except that hits are pending until the next impact.
// A sacrifice can remove the recipient before then. All pending hits on a given
// recipient land together, so repeated uses of one node in that batch agree.
pub fn landed(f: &Fight, event: &Event, actor: &str, node: usize, target: &Effect) -> bool {
    match target.effect {
        Change::Damage { a, c, damage, .. } => {
            damage > 0
                && f.events[event.i + 1..]
                    .iter()
                    .take_while(|e| e.turn == event.turn)
                    .find_map(|e| match &e.kind {
                        E::Slam { hits, .. } => Some(hits),
                        _ => None,
                    })
                    .is_some_and(|hits| {
                        hits.iter().any(|h| {
                            h.unit == target.unit
                                && h.parts.iter().any(|p| {
                                    p.src.as_deref() == Some(actor)
                                        && p.node == OriginNode::Index(node)
                                        && (p.a, p.c) == (a, c)
                                })
                        })
                    })
        }
        Change::Heal { heal } => heal > 0,
        Change::Shield { shield } => shield > 0,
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
