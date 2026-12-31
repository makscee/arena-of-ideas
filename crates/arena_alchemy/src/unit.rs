use crate::*;
use serde::{Deserialize, Serialize};
mod trial;
pub type Spot = [i8; 2];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Unit {
    pub id: u32,
    pub looks: Vec<String>,
    pub p: u32,
    pub hp: u32,
    pub trigger: Trigger,
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub battles: u32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Node {
    pub key: u32,
    pub ability: Ability,
    pub level: u32,
    pub parent: i8,
    pub dir: Side,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Place {
    Arrow { from: Option<u32>, dir: Side },
    Before(u32),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reach {
    pub side: Affinity,
    pub who: Target,
    pub same: bool,
    pub says: String,
    pub whom: String,
    pub fresh: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Arrow {
    pub from: Option<u32>,
    pub dir: Side,
    pub at: Spot,
    pub child: Option<u32>,
    pub free: bool,
    #[serde(flatten)]
    pub reach: Reach,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NodeView {
    #[serde(flatten)]
    pub node: Node,
    #[serde(flatten)]
    pub reach: Reach,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnitView {
    pub id: u32,
    pub looks: Vec<String>,
    pub colors: Vec<Colour>,
    pub p: u32,
    pub hp: u32,
    pub trigger: Trigger,
    pub source: Option<Source>,
    pub nodes: Vec<NodeView>,
    pub spots: Vec<Spot>,
    pub arrows: Vec<Arrow>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Link {
    pub from: u32,
    pub node: u32,
    pub to: u32,
    pub trigger: Trigger,
    pub maybe: bool,
}
pub fn make(_c: &Content, id: u32, h: &Hero) -> Unit {
    Unit {
        id,
        looks: vec![h.name.clone()],
        p: h.p,
        hp: h.hp,
        trigger: h.trigger,
        nodes: vec![Node {
            key: id,
            ability: h.ability,
            level: h.level,
            parent: -1,
            dir: h.side,
        }],
        battles: 0,
    }
}
fn step([x, y]: Spot, d: Side) -> Spot {
    match d {
        Side::Up => [x, y - 1],
        Side::Left => [x - 1, y],
        Side::Right => [x + 1, y],
        #[cfg(test)]
        Side::Down => [x, y + 1],
    }
}
fn spot(spots: &[Spot], p: i8) -> Spot {
    if p < 0 { [0, 0] } else { spots[p as usize] }
}
struct Resolved {
    who: Target,
    side: Affinity,
    fresh: bool,
}

impl Unit {
    pub fn sides<'a>(&self, c: &'a Content, p: i8) -> &'a Sides {
        if let Some(sides) = c.replay_sides.get(&(self.id, p)) {
            return sides;
        }
        if p < 0 {
            &c.triggers[&self.trigger].sides
        } else {
            &c.abilities[&self.nodes[p as usize].ability].sides
        }
    }
    fn parent_key(&self, p: i8) -> Option<u32> {
        (p >= 0).then(|| self.nodes[p as usize].key)
    }
    fn index(&self, k: u32) -> Option<usize> {
        self.nodes.iter().position(|n| n.key == k)
    }
    fn layout(&self, c: &Content) -> RulesResult<Vec<Spot>> {
        let mut pos = Vec::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if n.parent < -1 || n.parent >= i as i8 || !self.sides(c, n.parent).contains_key(&n.dir)
            {
                return Err(format!("invalid parent or side at node {i}"));
            }
            let q = step(spot(&pos, n.parent), n.dir);
            if q == [0, 0] || pos.contains(&q) {
                return Err(format!("occupied grid spot at node {i}"));
            }
            pos.push(q)
        }
        Ok(pos)
    }
    /// Local experiments need a drawable, acyclic grid and safe numbers.
    /// They do not need a legal fusion, a matching house or a donor per node.
    pub fn validate_replay(&self, c: &Content) -> RulesResult<()> {
        // Parents and grid coordinates are signed bytes. Leave room for an
        // open arrow one step beyond the last node.
        if self.nodes.len() >= i8::MAX as usize
            || self.looks.is_empty()
            || self.looks.iter().any(|name| c.hero(name).is_none())
            || !c.triggers.contains_key(&self.trigger)
            || self.p > CAP
            || !(1..=CAP).contains(&self.hp)
        {
            return Err("invalid replay unit or constellation size".into());
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if !c.abilities.contains_key(&n.ability)
                || !(1..=CAP).contains(&n.level)
                || self.nodes[..i].iter().any(|other| other.key == n.key)
            {
                return Err(format!("invalid ability, key or level at node {i}"));
            }
        }
        self.layout(c).map(|_| ())
    }
    pub fn validate(&self, c: &Content) -> RulesResult<()> {
        if self.nodes.is_empty()
            || self.nodes.len() > c.max_abilities
            || self.looks.len() != self.nodes.len()
            || self.p > CAP
            || self.battles > CAP
            || !(1..=CAP).contains(&self.hp)
        {
            return Err(format!("invalid stats or node count on unit {}", self.id));
        }
        let Some(trigger) = c.triggers.get(&self.trigger) else {
            return Err(format!("unknown trigger {:?}", self.trigger));
        };
        for (i, n) in self.nodes.iter().enumerate() {
            if !c.abilities.contains_key(&n.ability)
                || !(1..=CAP).contains(&n.level)
                || self.nodes[..i].iter().any(|o| {
                    o.key == n.key
                        || c.abilities[&o.ability].colour == c.abilities[&n.ability].colour
                })
            {
                return Err(format!(
                    "unknown ability, invalid level, duplicate key or colour at node {i}"
                ));
            }
        }
        if c.rules_version == 2
            && let Some(house) = trigger.colour
            && !self
                .nodes
                .iter()
                .any(|n| c.abilities[&n.ability].colour == house)
        {
            return Err(format!("missing {house:?} ability for {:?}", self.trigger));
        }
        self.layout(c).map(|_| ())
    }
    fn resolved(&self, c: &Content, mut p: i8, mut d: Side) -> Resolved {
        let mut other = false;
        loop {
            let t = self.sides(c, p)[&d];
            if c.rules_version == 2 {
                if t != Target::Same || p < 0 {
                    return Resolved {
                        who: t,
                        side: self.trigger.target_side(t),
                        fresh: t == Target::Same
                            && matches!(self.trigger, Trigger::Asummon | Trigger::Esummon),
                    };
                }
                if matches!(
                    self.nodes[p as usize].ability,
                    Ability::Treant | Ability::Reanimate
                ) {
                    // Same follows the new ally, regardless of the incoming arrow.
                    return Resolved {
                        who: t,
                        side: Affinity::Us,
                        fresh: true,
                    };
                }
            }
            // Split picks a second unit from the first target's row. Keep the
            // second target's identity even through subsequent Same arrows.
            if t == Target::Other {
                other = true;
            } else if t != Target::Same {
                let fresh = if p < 0 {
                    matches!(
                        (self.trigger, t),
                        (Trigger::Asummon, Target::ThatAlly)
                            | (Trigger::Esummon, Target::ThatEnemy)
                    )
                } else {
                    t == Target::ThatAlly
                        && matches!(
                            self.nodes[p as usize].ability,
                            Ability::Treant | Ability::Reanimate
                        )
                };
                return Resolved {
                    who: if other { Target::Other } else { t },
                    side: if t.foe() { Affinity::Foe } else { Affinity::Us },
                    fresh: !other && fresh,
                };
            }
            let n = self.nodes[p as usize];
            p = n.parent;
            d = n.dir;
        }
    }
    pub fn reach(&self, c: &Content, p: i8, d: Side) -> Reach {
        let raw = self.sides(c, p)[&d];
        let Resolved { who, side, fresh } = self.resolved(c, p, d);
        Reach {
            side,
            who,
            same: raw == Target::Same,
            says: c.words[raw.word()].clone(),
            whom: c.words[who.word()].clone(),
            fresh,
        }
    }
    fn ports(&self, c: &Content, pos: &[Spot], mut f: impl FnMut(i8, Side, Spot, bool)) {
        for p in -1..self.nodes.len() as i8 {
            for &d in self.sides(c, p).keys() {
                let q = step(spot(pos, p), d);
                f(p, d, q, q != [0, 0] && !pos.contains(&q))
            }
        }
    }
    /// V2 always passes one number to each child, including after both shots.
    pub fn repeated_by_in(&self, c: &Content, i: usize) -> Option<u32> {
        if c.rules_version == 2 {
            None
        } else {
            self.repeated_by(i)
        }
    }

    /// Historical v1 only. The nearest Ricochet or Bone Cannon repeats node `i`.
    /// Expose and Reanimate happen once, however often they are repeated.
    pub fn repeated_by(&self, i: usize) -> Option<u32> {
        if matches!(self.nodes[i].ability, Ability::Expose | Ability::Reanimate) {
            return None;
        }
        let mut p = self.nodes[i].parent;
        while p >= 0 {
            let n = self.nodes[p as usize];
            if matches!(n.ability, Ability::Ricochet | Ability::Bone) {
                return Some(n.key);
            }
            p = n.parent
        }
        None
    }
    pub fn view(&self, c: &Content) -> UnitView {
        let spots = self.layout(c).expect("valid unit");
        let mut arrows = vec![];
        self.ports(c, &spots, |p, dir, at, free| {
            arrows.push(Arrow {
                from: self.parent_key(p),
                dir,
                at,
                free,
                child: self
                    .nodes
                    .iter()
                    .find(|x| x.parent == p && x.dir == dir)
                    .map(|x| x.key),
                reach: self.reach(c, p, dir),
            })
        });
        UnitView {
            id: self.id,
            looks: self.looks.clone(),
            colors: self
                .nodes
                .iter()
                .map(|n| c.abilities[&n.ability].colour)
                .collect(),
            p: self.p,
            hp: self.hp,
            trigger: self.trigger,
            source: c.triggers[&self.trigger].source,
            nodes: self
                .nodes
                .iter()
                .map(|&node| NodeView {
                    node,
                    reach: self.reach(c, node.parent, node.dir),
                })
                .collect(),
            spots,
            arrows,
        }
    }
    pub fn open(&self, c: &Content) -> Vec<Arrow> {
        self.view(c).arrows.into_iter().filter(|a| a.free).collect()
    }
    fn best(&self, c: &Content, a: Ability, want: Option<(i8, Side)>) -> (i8, Side) {
        let pos = self.layout(c).unwrap();
        let mut best = None;
        self.ports(c, &pos, |p, d, _, free| {
            if !free {
                return;
            }
            // A player can wire a conditional branch before changing triggers,
            // but never put a new donor on a known missing Source by default.
            if want.is_none() && self.missing_source(c, p, d) {
                return;
            }
            let likes = c.abilities[&a].likes;
            let mut score = if likes == Affinity::Any || likes == self.resolved(c, p, d).side {
                100
            } else {
                0
            };
            if let Some((near, dir)) = want
                && near == p
            {
                score += if dir == d { 1000 } else { 40 }
            }
            let mut k = p;
            while k >= 0 {
                score += 3;
                k = self.nodes[k as usize].parent
            }
            if best.is_none_or(|(s, _, _)| score > s) {
                best = Some((score, p, d))
            }
        });
        let (_, p, d) = best.expect("topmost node has a free up side");
        (p, d)
    }
    fn wants(&self) -> Vec<(Node, Option<u32>)> {
        self.nodes
            .iter()
            .map(|&n| (n, self.parent_key(n.parent)))
            .collect()
    }
    // Parent keys survive reordering. Settle ancestors of player moves first.
    fn settle(
        mut self,
        c: &Content,
        mut todo: Vec<(Node, Option<u32>)>,
        priority: &[u32],
    ) -> RulesResult<Self> {
        self.nodes.clear();
        let mut first = priority.to_vec();
        for _ in 0..todo.len() {
            for &(n, up) in &todo {
                if first.contains(&n.key)
                    && let Some(k) = up
                    && !first.contains(&k)
                {
                    first.push(k)
                }
            }
        }
        while !todo.is_empty() {
            let i = todo
                .iter()
                .enumerate()
                .filter(|(_, (_, p))| p.is_none_or(|k| self.index(k).is_some()))
                .min_by_key(|(_, (n, _))| (!first.contains(&n.key), !priority.contains(&n.key)))
                .map(|(i, _)| i)
                .ok_or("circular placement")?;
            let (mut n, up) = todo.remove(i);
            let p = up.map_or(-1, |k| self.index(k).unwrap() as i8);
            (n.parent, n.dir) = self.best(c, n.ability, Some((p, n.dir)));
            self.nodes.push(n);
        }
        Ok(self)
    }
    /// The transient building view keeps the unit's portrait while a node is held.
    pub fn without(&self, c: &Content, key: u32) -> RulesResult<Self> {
        let x = self.nodes[self.index(key).ok_or("unknown ability key")?];
        let mut want = self.wants();
        want.retain(|(n, _)| n.key != key);
        let mut first = true;
        for (n, up) in &mut want {
            if *up == Some(key) {
                *up = self.parent_key(x.parent);
                if first {
                    n.dir = x.dir;
                    first = false
                }
            }
        }
        self.clone().settle(c, want, &[])
    }
    pub fn move_ability(&self, c: &Content, key: u32, to: Place) -> RulesResult<Self> {
        let mut n = self.nodes[self.index(key).ok_or("unknown ability key")?];
        let mut bare = self.without(c, key)?;
        match to {
            Place::Before(k) => {
                let mut want = bare.wants();
                let (other, up) = &mut want[bare.index(k).ok_or("missing insertion target")?];
                n.dir = other.dir;
                let parent = *up;
                *up = Some(key);
                want.push((n, parent));
                bare.settle(c, want, &[key])
            }
            Place::Arrow { from, dir } => {
                if !bare.open(c).iter().any(|a| a.from == from && a.dir == dir) {
                    return Err("side unavailable".into());
                }
                n.parent = from.map_or(-1, |k| bare.index(k).unwrap() as i8);
                n.dir = dir;
                bare.nodes.push(n);
                Ok(bare)
            }
        }
    }
    pub fn swap(&self, c: &Content, was: &Unit, moved: &[u32]) -> RulesResult<Self> {
        let mut u = self.clone();
        u.trigger = was.trigger;
        let mut want = self.wants();
        for (n, up) in &mut want {
            if !moved.contains(&n.key) {
                let old = was.nodes[was.index(n.key).ok_or("different fusion")?];
                *up = was.parent_key(old.parent);
                n.dir = old.dir
            }
        }
        u.clone()
            .settle(c, want, moved)
            .or_else(|_| u.settle(c, self.wants(), moved))
    }
}
pub fn can_fuse(c: &Content, a: &Unit, b: &Unit) -> bool {
    a.id != b.id
        && a.nodes.len() + b.nodes.len() <= c.max_abilities
        && a.battles > 0
        && b.battles > 0
        && !a.nodes.iter().any(|x| {
            b.nodes.iter().any(|y| {
                x.key == y.key || c.abilities[&x.ability].colour == c.abilities[&y.ability].colour
            })
        })
}
pub fn fuse(c: &Content, a: &Unit, b: &Unit, t: Trigger) -> RulesResult<Unit> {
    if a.battles == 0 || b.battles == 0 {
        return Err("both units must fight before fusing".into());
    }
    if a.nodes.len() + b.nodes.len() > c.max_abilities {
        return Err(format!("at most {} abilities per unit", c.max_abilities));
    }
    if !can_fuse(c, a, b) || t != a.trigger && t != b.trigger {
        return Err(
            "fusion needs disjoint colours, eligible units and one of their triggers".into(),
        );
    }
    let mut u = a.clone();
    u.trigger = t;
    u = u.settle(c, a.wants(), &[])?;
    u.p = add(a.p, b.p);
    u.hp = add(a.hp, b.hp);
    u.battles = 0;
    u.looks.extend_from_slice(&b.looks);
    for mut x in b.nodes.iter().copied() {
        (x.parent, x.dir) = u.best(c, x.ability, None);
        u.nodes.push(x)
    }
    Ok(u)
}
/// Raises the level of the ability they share, and nothing else.
pub fn stack(a: &Unit, b: &Unit) -> RulesResult<Unit> {
    if a.id == b.id || b.nodes.len() != 1 {
        return Err("drop a different single-ability unit".into());
    }
    let mut u = a.clone();
    let x = b.nodes[0];
    let n = u
        .nodes
        .iter_mut()
        .find(|n| n.ability == x.ability)
        .ok_or("stack needs the same ability")?;
    n.level = add(n.level, x.level);
    Ok(u)
}
pub fn links(c: &Content, team: &[Unit]) -> Vec<Link> {
    if c.rules_version == 2 {
        return trial::links(c, team);
    }
    use Ability::*;
    use Trigger::*;
    let mut out = vec![];
    for (i, a) in team.iter().enumerate() {
        for x in &a.nodes {
            // What data gives, data hears.
            for act in &c.abilities[&x.ability].acts {
                let us = act.me
                    || act.thing == Some(Thing::Body)
                    || a.resolved(c, x.parent, x.dir).side == Affinity::Us;
                for (j, b) in team.iter().enumerate().filter(|(_, b)| b.id != a.id) {
                    let Some(h) = c.triggers[&b.trigger].hear else {
                        // Only the offline mixed-roster experiment advertises a
                        // possible connection between the two representations.
                        if c.law.probe.mixed_events {
                            let damage = matches!(act.verb, Verb::Hit | Verb::Lean | Verb::Late)
                                || act.verb == Verb::Adapt && !us;
                            let wakes = if damage {
                                let in_range = c.triggers[&b.trigger].r#where == Where::Any
                                    || i.abs_diff(j) == 1;
                                !us && (b.trigger == Ehurt
                                    || in_range && matches!(b.trigger, Dealt | Edeath))
                            } else if matches!(act.verb, Verb::Give | Verb::GiveHalf | Verb::Adapt)
                            {
                                match act.thing {
                                    Some(Thing::Shield) => {
                                        b.trigger == if us { Ashield } else { Eshield }
                                    }
                                    Some(Thing::Power) => us && b.trigger == Apower,
                                    Some(Thing::Hp) => us && b.trigger == Ahp,
                                    Some(Thing::Body) => b.trigger == Asummon,
                                    Some(Thing::Plague) => !us && b.trigger == Asummon,
                                    _ => false,
                                }
                            } else {
                                false
                            };
                            if wakes && !out.iter().any(|e: &Link| e.node == x.key && e.to == b.id)
                            {
                                out.push(Link {
                                    from: a.id,
                                    node: x.key,
                                    to: b.id,
                                    trigger: b.trigger,
                                    maybe: true,
                                });
                            }
                        }
                        continue;
                    };
                    let on = match (act.verb, act.thing) {
                        (Verb::Give | Verb::GiveHalf, Some(Thing::Hp)) if h.on == On::Mend => true,
                        (Verb::Give | Verb::GiveHalf, Some(t)) => t.event() == h.on,
                        (Verb::Take, Some(Thing::Body)) => h.on == On::Dies,
                        (Verb::Hit | Verb::Late | Verb::Lean, _) => {
                            matches!(h.on, On::Hurt | On::Block | On::Wound)
                        }
                        (Verb::Advance | Verb::Retreat, _) => h.on == On::Shift,
                        (Verb::Adapt, Some(t)) if us => t.event() == h.on,
                        (Verb::Adapt, _) => matches!(h.on, On::Hurt | On::Block | On::Wound),
                        _ => false,
                    };
                    if on
                        && h.whose != if us { Whose::Theirs } else { Whose::Ours }
                        && (h.who != Who::Near || !act.me || i.abs_diff(j) == 1)
                    {
                        out.push(Link {
                            from: a.id,
                            node: x.key,
                            to: b.id,
                            trigger: b.trigger,
                            maybe: h.who != Who::Any,
                        })
                    }
                }
            }
            if !c.abilities[&x.ability].acts.is_empty() {
                continue;
            }
            let Resolved { who, side, .. } = a.resolved(c, x.parent, x.dir);
            let foe = side == Affinity::Foe;
            for (j, b) in team.iter().enumerate().filter(|(_, b)| b.id != a.id) {
                if c.law.probe.mixed_events
                    && let Some(h) = c.triggers[&b.trigger].hear
                {
                    // This is a planning hint only. Actual listeners are tested
                    // by fighting, even for pairs with no predicted link.
                    let source = match h.on {
                        On::Shield => x.ability == Shield,
                        On::Power => matches!(x.ability, Strength | Blessing | Grow),
                        On::Hp => matches!(x.ability, Vitality | Blessing | Grow),
                        On::Mend => x.ability == Heal,
                        On::Body => {
                            matches!(x.ability, Treant | Reanimate) || x.ability == Plague && foe
                        }
                        On::Marks => x.ability == Expose,
                        On::Plague => x.ability == Plague,
                        On::Hurt | On::Block | On::Wound => {
                            matches!(x.ability, Shot | Split | Ricochet | Bone | Bomb)
                        }
                        _ => false,
                    };
                    let enemy = h.on != On::Body && (foe || x.ability == Bone);
                    let self_only = h.on != On::Body && who == Target::Me && !enemy;
                    if source
                        && h.whose != if enemy { Whose::Ours } else { Whose::Theirs }
                        && !(self_only && h.who == Who::Me)
                        && !(h.who == Who::Near && self_only && i.abs_diff(j) != 1)
                        && !(h.who == Who::Me && h.on == On::Body)
                    {
                        out.push(Link {
                            from: a.id,
                            node: x.key,
                            to: b.id,
                            trigger: b.trigger,
                            maybe: true,
                        });
                    }
                    continue;
                }
                let position = c.triggers[&b.trigger].r#where;
                if (position == Where::Kill
                    || (position == Where::Near
                        && b.trigger != Adeath
                        && !(c.law.pipe && matches!(b.trigger, Ashield | Ahp | Apower))))
                    && i.abs_diff(j) != 1
                {
                    continue;
                }
                // Death listens to the victim's place, not the caster's.
                // A sacrifice can't take the caster or the listener.
                let can_lose_neighbour = team
                    .iter()
                    .enumerate()
                    .any(|(k, _)| k != i && k.abs_diff(j) == 1);
                let wakes = if b.trigger == Anydeath {
                    matches!(
                        x.ability,
                        Shot | Split | Ricochet | Bone | Bomb | Plague | Siphon | Thorns | Rob
                    )
                } else {
                    match x.ability {
                        Bone => {
                            matches!(b.trigger, Dealt | Edeath | Ehurt)
                                || (b.trigger == Adeath
                                    && (position == Where::Any && team.len() > 2
                                        || can_lose_neighbour))
                        }
                        Shot | Split | Ricochet | Plague => match b.trigger {
                            Dealt | Ehurt => foe && x.ability != Plague,
                            Adeath => {
                                !foe && (position == Where::Any
                                    || (who == Target::Me && i.abs_diff(j) == 1)
                                    || ((who != Target::Me || x.ability == Split)
                                        && can_lose_neighbour))
                            }
                            Edeath => foe && (position != Where::Kill || x.ability != Plague),
                            Taken => {
                                x.ability != Plague
                                    && !foe
                                    && (who != Target::Me || x.ability == Split)
                            }
                            Asummon | Drink => foe && x.ability == Plague,
                            Eplague => foe && x.ability == Plague,
                            _ => false,
                        },
                        Bomb => {
                            if foe {
                                b.trigger == Ehurt
                                    || (b.trigger == Edeath && position != Where::Kill)
                            } else {
                                matches!(b.trigger, Taken | Adeath)
                            }
                        }
                        Treant | Reanimate => matches!(b.trigger, Asummon | Drink),
                        Shield => b.trigger == if foe { Eshield } else { Ashield },
                        Heal | Vitality => !foe && b.trigger == Ahp,
                        Strength => !foe && b.trigger == Apower,
                        Blessing | Grow => !foe && matches!(b.trigger, Ahp | Apower),
                        Expose => foe && b.trigger == Emark,
                        Siphon => {
                            b.trigger == Ahp || foe && matches!(b.trigger, Dealt | Ehurt | Edeath)
                        }
                        Rob => {
                            b.trigger == Arob
                                || matches!(b.trigger, Ashield | Apower | Ahp)
                                || foe && matches!(b.trigger, Dealt | Ehurt | Edeath)
                        }
                        Thorns => !foe && matches!(b.trigger, Dealt | Ehurt | Edeath),
                        _ => false,
                    }
                };
                if wakes {
                    out.push(Link {
                        from: a.id,
                        node: x.key,
                        to: b.id,
                        trigger: b.trigger,
                        maybe: matches!(b.trigger, Edeath | Adeath | Taken | Ehurt | Anydeath)
                            || matches!(x.ability, Bomb | Plague | Reanimate | Thorns)
                            || (x.ability == Siphon && b.trigger == Ahp)
                            || (x.ability == Rob && b.trigger != Arob),
                    })
                }
            }
        }
    }
    out
}
