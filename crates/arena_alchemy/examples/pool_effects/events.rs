use super::*;
use EventKind as E;

#[derive(Default, Serialize)]
pub struct Budget {
    turns: u64,
    spent: u64,
    both_acted: u64,
    player_locks_enemy: u64,
    enemy_locks_player: u64,
}

#[derive(Clone, Default)]
struct Turn {
    acted: [bool; 2],
    dropped_live: [bool; 2],
}

impl Budget {
    fn add(&mut self, turn: &Turn, spent: bool) {
        self.turns += 1;
        self.spent += u64::from(spent);
        self.both_acted += u64::from(turn.acted == [true, true]);
        self.player_locks_enemy +=
            u64::from(spent && turn.acted == [true, false] && turn.dropped_live[1]);
        self.enemy_locks_player +=
            u64::from(spent && turn.acted == [false, true] && turn.dropped_live[0]);
    }
}

// V2 records actual deltas, except that hits are pending until the next impact.
// A sacrifice can remove the recipient before then. All pending hits on a given
// recipient land together, so repeated uses of one node in that batch agree.
fn landed(f: &Fight, event: &Event, actor: &str, node: usize, target: &Effect) -> bool {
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

#[derive(Default)]
struct Signals {
    treant_thorns: bool,
    shield_adjacent: bool,
    break_damage: bool,
    revived_sacrifice: bool,
    siphon_fork: bool,
    cleanse_hp: bool,
    cleanse_ally_hp: bool,
    rob_siphon: bool,
    rob_siphon_both: bool,
    siphon_rob: bool,
    feed_enemy_shield: bool,
    feed_enemy_shield_wake: bool,
    strike_shield: bool,
}

struct Cast {
    node: usize,
    ability: Ability,
    value: u32,
    took_other_hp: bool,
    carries_break: bool,
    converted: bool,
    effective_children: usize,
}

pub fn inspect(
    c: &Content,
    f: &Fight,
    floor: usize,
    out: &mut Policy,
) -> Vec<(&'static str, bool)> {
    use Ability::*;
    let mut flags = Signals::default();
    let mut turns = vec![Turn::default(); f.turns as usize];
    let mut revived = BTreeSet::new();
    let mut grow = BTreeMap::<usize, [bool; 2]>::new();
    let mut casts = Vec::<Cast>::new();
    let side = |id: &str| usize::from(id.starts_with('B'));
    for event in &f.events {
        let E::Trigger { unit, trigger, .. } = &event.kind else {
            if let E::Spent { dropped } = &event.kind {
                for id in dropped {
                    if event.after[id].alive {
                        turns[event.turn as usize - 1].dropped_live[side(id)] = true;
                    }
                }
            }
            continue;
        };
        turns[event.turn as usize - 1].acted[side(unit)] = true;
        if side(unit) != 0 {
            continue;
        }
        let actor = f.units.iter().find(|u| u.id == *unit).unwrap();
        let cause = event.cause.unwrap();
        let mut changed = false;
        let mut thorns = None;
        casts.clear();
        // A node points to its Trigger, not its parent node. Unit-local node
        // indices must never be joined across repeated activations.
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
            let mut effective = sacrifice.is_some();
            let mut enemy_hit = false;
            let mut took_other_hp = false;
            for t in targets.iter().filter(|t| landed(f, e, unit, *node, t)) {
                effective = true;
                let ally = side(&t.unit) == 0;
                match (*ability, &t.effect) {
                    (Reanimate, Change::Summon { revived: true, .. }) => {
                        revived.insert(&t.unit);
                    }
                    (Thorns, Change::Thorns { .. }) => thorns = Some(&t.unit),
                    (Shield, Change::Shield { .. }) => {
                        flags.feed_enemy_shield |= !ally;
                        flags.strike_shield |= ally && *trigger == Trigger::Strike;
                    }
                    (Cleanse, Change::Heal { .. }) => {
                        flags.cleanse_hp = true;
                        flags.cleanse_ally_hp |= ally;
                    }
                    (_, Change::Damage { .. }) => enemy_hit |= !ally,
                    (
                        _,
                        Change::Rob {
                            what: Source::Hp, ..
                        },
                    ) => took_other_hp = t.unit != *unit,
                    _ => {}
                }
            }
            changed |= effective;
            if *ability == Bone && sacrifice.as_ref().is_some_and(|v| revived.contains(v)) {
                flags.revived_sacrifice = true;
            }
            let converted = *a > from.a.saturating_add(*level);
            let mut carries_break = *ability == Break && converted;
            if let Some(p) = casts
                .iter_mut()
                .find(|p| p.node as i8 == *parent && p.value == from.a)
            {
                carries_break |= p.carries_break;
                flags.break_damage |= carries_break && enemy_hit;
                p.effective_children += usize::from(effective);
                flags.siphon_fork |=
                    p.ability == Siphon && p.converted && p.effective_children >= 2;
                // Rob has no target entry when nothing remains. The non-fizzled
                // child and the Same arrow still prove the second attempt.
                if p.took_other_hp
                    && c.abilities[&p.ability].sides[&actor.nodes[*node].dir] == Target::Same
                {
                    if (p.ability, *ability) == (Rob, Siphon) {
                        flags.rob_siphon = true;
                        flags.rob_siphon_both |= took_other_hp;
                    }
                    flags.siphon_rob |= (p.ability, *ability) == (Siphon, Rob);
                }
            }
            casts.push(Cast {
                node: *node,
                ability: *ability,
                value: *a,
                took_other_hp,
                carries_break,
                converted,
                effective_children: 0,
            });
        }

        let E::Node {
            unit: giver,
            ability,
            targets,
            ..
        } = &f.events[cause].kind
        else {
            continue;
        };
        if !changed || side(giver) != 0 || giver == unit {
            continue;
        }
        match (*ability, *trigger) {
            (Treant, Trigger::Asummon) => {
                flags.treant_thorns |= targets.iter().any(|t| {
                    Some(&t.unit) == thorns
                        && matches!(
                            t.effect,
                            Change::Summon {
                                revived: false,
                                summon: 1..
                            }
                        )
                });
            }
            (Shield, Trigger::Ashield) => flags.shield_adjacent = true,
            (Shield, Trigger::Eshield) => flags.feed_enemy_shield_wake = true,
            (Grow, Trigger::Ahp) => grow.entry(cause).or_default()[0] = true,
            (Grow, Trigger::Apower) => grow.entry(cause).or_default()[1] = true,
            _ => {}
        }
    }
    let mut budget = Budget::default();
    for (i, (turn, &n)) in turns.iter().zip(&f.triggers_per_turn).enumerate() {
        let spent = n >= f.budget;
        budget.add(turn, spent);
        out.all.add(turn, spent);
        if i == 0 {
            out.opening.add(turn, spent);
        }
        if floor >= 5 {
            out.late.add(turn, spent);
        }
    }
    vec![
        ("treant_thorns", flags.treant_thorns),
        ("shield_adjacent", flags.shield_adjacent),
        ("break_damage", flags.break_damage),
        ("grow_hp_power", grow.values().any(|v| *v == [true, true])),
        ("revived_sacrifice", flags.revived_sacrifice),
        ("siphon_fork", flags.siphon_fork),
        ("cleanse_hp", flags.cleanse_hp),
        ("cleanse_ally_hp", flags.cleanse_ally_hp),
        ("rob_siphon", flags.rob_siphon),
        ("rob_siphon_both", flags.rob_siphon_both),
        ("siphon_rob", flags.siphon_rob),
        ("feed_enemy_shield", flags.feed_enemy_shield),
        ("feed_enemy_shield_wake", flags.feed_enemy_shield_wake),
        ("strike_shield", flags.strike_shield),
        ("player_locks_enemy", budget.player_locks_enemy > 0),
        ("enemy_locks_player", budget.enemy_locks_player > 0),
        ("late_budget", floor >= 5 && budget.spent > 0),
    ]
}
