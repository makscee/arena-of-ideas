//! Shop links for the trial observers. A link describes what can happen
//! with this formation. Combat tests the actual recipient in its live row.
use super::*;
use Ability::*;
use Trigger::*;

impl Unit {
    /// Battle Start has no Source, so the entire subtree would always be skipped.
    pub(super) fn missing_source(&self, c: &Content, mut p: i8, mut dir: Side) -> bool {
        if c.rules_version >= 2 && self.trigger == Start {
            while p >= 0 {
                if self.sides(c, p)[&dir] == Target::Source {
                    return true;
                }
                let n = self.nodes[p as usize];
                (p, dir) = (n.parent, n.dir);
            }
        }
        false
    }
}

fn near_recipient(a: &Unit, node: &Node, to: &Resolved, i: usize, j: usize, len: usize) -> bool {
    if to.fresh {
        // A newly summoned body enters outside the current row. A summon
        // trigger can also hear a returning ally at the other end.
        let mut p = node.parent;
        while p >= 0 {
            let parent = &a.nodes[p as usize];
            match parent.ability {
                Treant => return j == 0,
                Reanimate => return j + 1 == len,
                _ => p = parent.parent,
            }
        }
        return j == 0 || j + 1 == len;
    }
    (0..len).any(|k| {
        k.abs_diff(j) == 1
            && match (to.who, a.trigger) {
                (Target::Me, _) | (Target::Source, Strike) => k == i,
                (Target::Ally, _) => k != i,
                (Target::Same, Ashield | Apower) | (Target::Source, Dealt) => k.abs_diff(i) == 1,
                (Target::Source, Start) => false,
                _ => true,
            }
    })
}

pub(super) fn links(c: &Content, team: &[Unit]) -> Vec<Link> {
    let any_ally_death = c.triggers[&Adeath].r#where == Where::Any;
    let mut out = vec![];
    for (i, a) in team.iter().enumerate() {
        for x in &a.nodes {
            if a.missing_source(c, x.parent, x.dir) {
                continue;
            }
            let to = a.resolved(c, x.parent, x.dir);
            if x.ability == Rob
                && (to.who == Target::Me || to.who == Target::Source && a.trigger == Strike)
            {
                continue;
            }
            // Before new entries, the rearmost other ally is youngest.
            let sacrifice = if x.ability == Bone {
                (0..team.len()).rev().find(|&k| k != i)
            } else {
                None
            };
            let foe = to.side == Affinity::Foe;
            for (j, b) in team.iter().enumerate().filter(|(_, b)| b.id != a.id) {
                if sacrifice == Some(j) {
                    continue;
                }
                let near = i.abs_diff(j) == 1;
                let recipient = || near_recipient(a, x, &to, i, j, team.len());
                let maybe = match (x.ability, b.trigger) {
                    (Treant, Asummon) => false,
                    (Reanimate, Asummon) => true,
                    (Shield, Eshield) if foe => false,
                    (Shield, Ashield) | (Strength | Grow, Apower) if !foe && recipient() => {
                        to.who != Target::Me
                    }
                    (Plague | Expose | Bomb | Siphon, Adebuff) if !foe => x.ability == Siphon,
                    (Plague | Expose | Bomb | Siphon, Edebuff) if foe => x.ability == Siphon,
                    (Vitality | Grow, Ahp) if !foe => false,
                    (Cleanse, Ahp) if !foe => true,
                    (Vitality | Grow, Ehp) if foe => false,
                    (Cleanse, Ehp) if foe => true,
                    // Rob grants the caster what it stole. Siphon and Break
                    // only feed the chain: neither damages nor grants stats.
                    (Rob, Ahp) => true,
                    (Rob, Ashield | Apower) if near => true,
                    (Shot | Split | Ricochet, Dealt) if foe && near => false,
                    (Bone, Dealt) if foe && near => true,
                    (Shot | Split | Ricochet | Bone | Bomb | Plague, Edeath) if foe => true,
                    (Plague, Asummon) if foe => true,
                    (Thorns, Dealt) if !foe && recipient() => true,
                    (Thorns, Edeath) if !foe => true,
                    (Bone, Adeath)
                        if sacrifice.is_some_and(|k| any_ally_death || k.abs_diff(j) == 1) =>
                    {
                        true
                    }
                    (Shot | Split | Ricochet | Bone | Bomb | Plague, Adeath)
                        if !foe
                            && (any_ally_death
                                || recipient()
                                || matches!(x.ability, Split | Ricochet | Bomb)) =>
                    {
                        true
                    }
                    (Shot | Split | Ricochet | Bone | Bomb, Taken)
                        if !foe
                            && (to.who != Target::Me
                                || matches!(x.ability, Split | Ricochet | Bomb)) =>
                    {
                        true
                    }
                    _ => continue,
                };
                out.push(Link {
                    from: a.id,
                    node: x.key,
                    to: b.id,
                    trigger: b.trigger,
                    maybe,
                });
            }
        }
    }
    out
}
