//! Attribute only the purchased node keys. A trigger's cause identifies the
//! producer, whereas a node's cause identifies this one activation of its tree.
use super::*;
use Ability::*;
use EventKind as E;
use Goal::*;

#[derive(Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Evidence {
    pub eligible: bool,
    pub fired: bool,
    pub events: Vec<usize>,
    pub restored: u32,
}

struct Cast<'a> {
    e: &'a Event,
    unit: &'a str,
    activation: usize,
    cause: usize,
    n: usize,
    parent: i8,
    entered: u32,
    base: u32,
    passed: u32,
    targets: &'a [Effect],
    sacrifice: Option<&'a str>,
}

impl Cast<'_> {
    fn child(&self, parent: &Self) -> bool {
        self.activation == parent.activation
            && self.parent == parent.n as i8
            && self.entered == parent.passed
    }

    fn took(&self, side: char, pool: Source) -> Option<&str> {
        self.targets
            .iter()
            .find(|t| {
                t.unit.starts_with(side)
                    && matches!(t.effect, Change::Rob{rob:1..,what} if what == pool)
            })
            .map(|t| t.unit.as_str())
    }

    fn buff(&self) -> bool {
        self.targets.iter().any(|t| {
            t.unit.starts_with('A')
                && matches!(
                    t.effect,
                    Change::Shield { shield: 1.. }
                        | Change::Strength { strength: 1.. }
                        | Change::Vitality { vitality: 1.. }
                        | Change::Heal { heal: 1.. }
                        | Change::Thorns { thorns: 1.. }
                        | Change::Summon { summon: 1.., .. }
                )
        })
    }

    fn body(&self, revived: bool) -> Option<&str> {
        self.targets
            .iter()
            .find(|t| {
                t.unit.starts_with('A')
                    && matches!(t.effect,Change::Summon{summon:1..,revived:r} if r == revived)
            })
            .map(|t| t.unit.as_str())
    }

    // Pending damage can disappear if the target is sacrificed.
    fn landed(&self, f: &Fight) -> Option<usize> {
        let slam = f.events[self.e.i + 1..]
            .iter()
            .take_while(|e| e.turn == self.e.turn)
            .find(|e| matches!(e.kind, E::Slam { .. }))?;
        let E::Slam { hits, .. } = &slam.kind else {
            unreachable!()
        };
        self.targets.iter().any(|t| t.unit.starts_with('B') &&
            matches!(t.effect, Change::Damage{a,c,damage:1..,..} if
                hits.iter().any(|h| h.unit == t.unit && h.parts.iter().any(|p|
                    p.src.as_deref() == Some(self.unit) && p.node == OriginNode::Index(self.n) && (p.a,p.c) == (a,c)))))
            .then_some(slam.i)
    }
}

fn debuff(g: Goal, s: State) -> u32 {
    match g {
        CleansePlague => s.plague,
        CleanseBomb => s.bomb,
        CleanseExpose => s.expose,
        CleanseSiphon => s.siphoned,
        _ => 0,
    }
}

// This broad opportunity is a stock observed alive at least once, not a
// claim that this shopper could retarget to it in time.
fn opportunity(g: Goal, f: &Fight) -> bool {
    if !g.conditional() {
        return true;
    }
    let mut innate = BTreeMap::new();
    for e in &f.events {
        for (id, s) in &e.after {
            if !s.alive {
                continue;
            }
            if id.starts_with('A') {
                if debuff(g, *s) > 0 {
                    return true;
                }
                continue;
            }
            let initial = innate.entry(id).or_insert(*s);
            let power = s.p > initial.p;
            let hp = s.hp > initial.hp;
            if match g {
                EnemyShield | BreakDamage | RobShield => s.sh > 0,
                RobPower => power,
                RobHp | SiphonSelf | SiphonFork | RobSiphon => hp,
                SiphonRob => hp && (s.sh > 0 || power),
                _ => false,
            } {
                return true;
            }
        }
    }
    false
}

fn enemy_node(e: &Event) -> bool {
    matches!(&e.kind,E::Node{unit,fizzle:false,..} if unit.starts_with('B'))
}

fn removed(g: Goal, f: &Fight, a: &Cast, ev: &mut Evidence) -> bool {
    for t in a.targets.iter().filter(|t| t.unit.starts_with('A')) {
        let id = &t.unit;
        let old = f.events[a.e.i - 1].after[id];
        let now = a.e.after[id];
        let delta = debuff(g, old).saturating_sub(debuff(g, now));
        if delta == 0 {
            continue;
        }
        let Some(source) = f.events[1..a.e.i].iter().rev().find(|e| {
            e.after.get(id).is_some_and(|s| {
                debuff(g, *s)
                    > debuff(
                        g,
                        f.events[e.i - 1].after.get(id).copied().unwrap_or_default(),
                    )
            })
        }) else {
            continue;
        };
        if !enemy_node(source) {
            continue;
        }
        if g == CleanseSiphon {
            let gain = (now.hp - old.hp).max(0) as u32;
            assert_eq!(gain, delta);
            assert!(
                a.targets.iter().any(|t| t.unit == *id
                    && matches!(t.effect, Change::Heal{heal} if heal == gain as i32))
            );
            ev.restored = gain;
        }
        ev.events = vec![source.i, a.e.i];
        return true;
    }
    false
}

pub fn inspect(g: Goal, keys: [u32; 3], f: &Fight) -> Evidence {
    let mut ev = Evidence {
        eligible: opportunity(g, f),
        ..Default::default()
    };
    let mut casts: [Vec<Cast>; 3] = Default::default();
    for e in &f.events {
        let E::Node {
            unit,
            node,
            parent,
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
        if !unit.starts_with('A') {
            continue;
        }
        let actor = f.units.iter().find(|x| x.id == *unit).unwrap();
        let key = actor.nodes[*node].key;
        let Some(role) = keys.iter().position(|&k| k == key) else {
            continue;
        };
        let activation = e.cause.unwrap();
        casts[role].push(Cast {
            e,
            unit,
            activation,
            cause: f.events[activation].cause.unwrap(),
            n: *node,
            parent: *parent,
            entered: from.a,
            base: from.a + level,
            passed: *a,
            targets,
            sacrifice: sacrifice.as_deref(),
        });
    }
    ev.fired = casts[..g.count()].iter().all(|v| !v.is_empty());
    if !ev.fired {
        return ev;
    }
    for a in &casts[0] {
        let cause = &f.events[a.cause];
        let hp = a.took('B', Source::Hp);
        if match g {
            EnemyDeath => {
                matches!(&cause.kind,E::Death{unit,..} if unit.starts_with('B')) && a.buff()
            }
            EnemyShield => {
                enemy_node(cause) && a.took('B', Source::Shield).is_some() && a.passed > a.base
            }
            RobHp => hp.is_some(),
            RobShield => a.took('B', Source::Shield).is_some(),
            RobPower => a.took('B', Source::Power).is_some(),
            CleansePlague | CleanseBomb | CleanseExpose | CleanseSiphon => {
                if removed(g, f, a, &mut ev) {
                    return ev;
                }
                false
            }
            _ => false,
        } {
            ev.events = vec![a.cause, a.e.i];
            return ev;
        }
        for b in &casts[1] {
            let mut proof = vec![a.e.i, b.e.i];
            let linked = b.cause == a.e.i;
            let via = &f.events[b.cause];
            let ok = match g {
                TreantThorns => {
                    linked
                        && b.targets.iter().any(|t| {
                            Some(t.unit.as_str()) == a.body(false)
                                && matches!(t.effect, Change::Thorns { thorns: 1.. })
                        })
                }
                ShieldAdjacent | PowerListener | HpListener => linked && a.buff() && b.buff(),
                GrowBoth => {
                    linked
                        && a.buff()
                        && b.buff()
                        && casts[2].iter().any(|d| {
                            if d.cause != a.e.i || !d.buff() {
                                return false;
                            }
                            proof.push(d.e.i);
                            true
                        })
                }
                ShieldHarvest | FeedShield => {
                    let side = if g == FeedShield { 'B' } else { 'A' };
                    linked
                        && b.passed > b.base
                        && a.targets.iter().any(|t| {
                            Some(t.unit.as_str()) == b.took(side, Source::Shield)
                                && matches!(t.effect, Change::Shield { shield: 1.. })
                        })
                        && casts[2].iter().any(|d| {
                            if !d.child(b) {
                                return false;
                            }
                            let Some(slam) = d.landed(f) else {
                                return false;
                            };
                            proof.extend([d.e.i, slam]);
                            true
                        })
                }
                BreakDamage => {
                    if !b.child(a) || a.passed <= a.base || a.took('B', Source::Shield).is_none() {
                        continue;
                    }
                    let Some(slam) = b.landed(f) else { continue };
                    proof.push(slam);
                    true
                }
                ReturnShield => {
                    b.child(a)
                        && b.targets.iter().any(|t| {
                            Some(t.unit.as_str()) == a.body(true)
                                && matches!(t.effect, Change::Shield { shield: 1.. })
                        })
                }
                ReturnSacrifice => {
                    if b.e.i <= a.e.i
                        || b.sacrifice.is_none()
                        || b.sacrifice != a.body(true)
                        || b.passed <= b.base
                    {
                        continue;
                    }
                    let Some(slam) = b.landed(f) else { continue };
                    proof.push(slam);
                    true
                }
                SiphonSelf | SiphonFork => {
                    hp.is_some()
                        && a.passed > a.base
                        && b.child(a)
                        && b.buff()
                        && b.targets.iter().all(|t| t.unit == a.unit)
                        && (g == SiphonSelf
                            || casts[2].iter().any(|d| {
                                if !d.child(a) {
                                    return false;
                                }
                                let Some(slam) = d.landed(f) else {
                                    return false;
                                };
                                proof.extend([d.e.i, slam]);
                                true
                            }))
                }
                RobSiphon => {
                    hp.is_some() && b.child(a) && hp == b.took('B', Source::Hp) && b.passed > b.base
                }
                SiphonRob => {
                    hp.is_some()
                        && a.passed > a.base
                        && b.child(a)
                        && (hp == b.took('B', Source::Power) || hp == b.took('B', Source::Shield))
                }
                PlagueSummon => {
                    let E::Summon { .. } = &via.kind else {
                        continue;
                    };
                    let death = &f.events[via.cause.unwrap()];
                    let E::Death { unit, .. } = &death.kind else {
                        continue;
                    };
                    if !unit.starts_with('B') || death.i <= a.e.i || !b.buff() {
                        continue;
                    }
                    // Require this exact caster to be the last effective infection.
                    let last = f.events[..death.i].iter().rev().find(|e| {
                        matches!(&e.kind,
                        E::Node{ability:Plague,targets,..} if targets.iter().any(|t|
                            t.unit == *unit && matches!(t.effect,Change::Plague{plague:1..})))
                    });
                    proof.extend([death.i, via.i]);
                    last.is_some_and(|e| e.i == a.e.i)
                }
                Gunline => {
                    if a.landed(f) != Some(via.i) {
                        continue;
                    }
                    let row = &f.events[via.i - 1].after;
                    if !row[a.unit].alive || row[a.unit].rank.abs_diff(row[b.unit].rank) != 1 {
                        continue;
                    }
                    let Some(slam) = b.landed(f) else { continue };
                    proof.extend([via.i, slam]);
                    true
                }
                _ => false,
            };
            if ok {
                ev.events = proof;
                return ev;
            }
        }
    }
    ev
}
