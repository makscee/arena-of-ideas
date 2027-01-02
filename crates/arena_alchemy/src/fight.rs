use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
mod pool;
mod protection;
use protection::Protection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    Full,
    Result,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Winner {
    A,
    B,
    #[serde(rename = "draw")]
    Draw,
    #[cfg(test)]
    #[serde(rename = "unfinished")]
    Unfinished,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    pub name: String,
    pub seed: u32,
    pub budget: u32,
    pub units: Vec<BattleUnit>,
    pub events: Vec<Event>,
    pub winner: Winner,
    pub turns: u32,
    pub triggers_per_turn: Vec<u32>,
    pub spent: bool,
    pub biggest_hit: u32,
    pub survivors: [usize; 2],
    pub stats: Vec<Stats>,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub side: usize,
    pub index: usize,
    pub triggers: u32,
    pub damage: u32,
    #[serde(skip)]
    pub completed_nodes: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleUnit {
    pub id: String,
    pub side: String,
    pub look: String,
    pub looks: Vec<String>,
    pub trigger: Option<Trigger>,
    pub nodes: Vec<Node>,
    pub spots: Vec<Spot>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub alive: bool,
    pub rank: i8,
    pub p: u32,
    pub hp: i32,
    pub max: u32,
    pub sh: u32,
    pub expose: u32,
    pub plague: u32,
    pub bomb: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub thorns: u32,
    /// Removable HP penalty. Both hp and max already include this deduction.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub siphoned: u32,
}
fn is_zero(n: &u32) -> bool {
    *n == 0
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub i: usize,
    pub turn: u32,
    pub round: u32,
    pub budget: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<usize>,
    pub after: BTreeMap<String, State>,
    pub queue: Vec<String>,
    #[serde(flatten)]
    pub kind: EventKind,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum EventKind {
    Begin,
    Turn {
        n: u32,
    },
    End {
        winner: Winner,
    },
    Strike {
        unit: String,
        target: String,
        a: u32,
    },
    Queue {
        unit: String,
        trigger: Trigger,
        a: u32,
        c: u32,
        /// V2 Same Target at the trigger. V1 keeps its original "that" reference.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        that: Option<String>,
        /// V2 instigator, fixed through all forks of this activation.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    Trigger {
        unit: String,
        trigger: Trigger,
        a: u32,
        c: u32,
    },
    Node {
        unit: String,
        node: usize,
        parent: i8,
        ability: Ability,
        level: u32,
        from: Number,
        a: u32,
        c: u32,
        targets: Vec<Effect>,
        #[serde(skip_serializing_if = "Option::is_none")]
        sacrifice: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        fizzle: bool,
    },
    Done {
        unit: String,
    },
    Spent {
        dropped: Vec<String>,
    },
    Slam {
        kind: String,
        hits: Vec<Hit>,
    },
    Death {
        unit: String,
        killer: Option<String>,
    },
    Bomb {
        unit: String,
        n: u32,
        targets: Vec<String>,
    },
    Summon {
        unit: String,
        n: u32,
    },
    Fatigue {
        percent: u32,
        hits: Vec<Hit>,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hit {
    pub unit: String,
    pub total: u32,
    pub soak: u32,
    /// After ordinary Shield. Due once at the end of the following turn.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub delayed: u32,
    pub lost: u32,
    pub parts: Vec<Part>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub src: Option<String>,
    /// Original recipient if a different ally took this hit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intended: Option<String>,
    pub node: OriginNode,
    pub a: u32,
    pub c: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OriginNode {
    Index(usize),
    Kind(DamageKind),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DamageKind {
    Strike,
    Bomb,
    Plague,
    Fatigue,
    Thorns,
    Debt,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effect {
    pub unit: String,
    #[serde(flatten)]
    pub effect: Change,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Change {
    Cover { cover: String },
    Defer { defer: u32 },
    Damage {
        a: u32,
        c: u32,
        damage: u32,
        exposed: bool,
    },
    Shield {
        shield: u32,
    },
    Heal {
        heal: i32,
    },
    Vitality {
        vitality: u32,
    },
    Strength {
        strength: u32,
    },
    Plague {
        plague: u32,
    },
    Bomb {
        bomb: u32,
    },
    Expose {
        expose: u32,
    },
    Thorns {
        thorns: u32,
    },
    Shift {
        rank: usize,
    },
    Rob {
        rob: u32,
        what: Source,
    },
    Summon {
        summon: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        revived: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Number {
    pub a: u32,
    pub c: u32,
}
impl Number {
    fn one(a: u32) -> Self {
        Self { a, c: 1 }
    }
    fn cap(a: u32, c: u32) -> Self {
        let a = a.min(CAP);
        Self {
            a,
            c: c.clamp(1, CAP / a.max(1)),
        }
    }
    fn total(self) -> u32 {
        mul(self.a, self.c)
    }
}

use EventKind as E;
use OriginNode::Kind;
use Trigger as T;
type Id = usize;
#[derive(Clone, Copy, Default)]
struct Row {
    ids: [Id; 7],
    len: usize,
}
impl Row {
    fn iter(&self) -> impl DoubleEndedIterator<Item = Id> + '_ {
        self.ids[..self.len].iter().copied()
    }
    fn near(&self, a: Id, b: Id) -> bool {
        self.ids[..self.len]
            .windows(2)
            .any(|pair| pair == [a, b] || pair == [b, a])
    }
    fn add(&mut self, id: Id) {
        let i = self.ids[..self.len].partition_point(|&x| x < id);
        self.insert(i, id)
    }
    fn insert(&mut self, i: usize, id: Id) {
        self.ids.copy_within(i..self.len, i + 1);
        self.ids[i] = id;
        self.len += 1
    }
    fn remove(&mut self, id: Id) {
        let i = self.iter().position(|x| x == id).unwrap();
        self.ids.copy_within(i + 1..self.len, i);
        self.len -= 1
    }
    fn pick(self, rng: &mut Rng, except: Option<Id>) -> Option<Id> {
        let skip = except.and_then(|id| self.iter().position(|x| x == id));
        let len = self.len - usize::from(skip.is_some());
        if len == 0 {
            return None;
        }
        let i = rng.index(len);
        Some(self.ids[i + usize::from(skip.is_some_and(|s| s <= i))])
    }
}
struct Actor<'a> {
    unit: Option<&'a Unit>,
    side: usize,
    s: State,
    /// Rob can only take additions. Summons, too, have innate stats.
    innate: (u32, u32),
    /// The last caster to add Plague is the source of its Skeleton.
    plague_by: Option<Id>,
    revived: bool,
    joined: usize,
    used: u32,
    heard: u32,
    bank: u32,
    denied: u32,
    hear: Option<Hear>,
}
#[derive(Clone, Copy)]
struct Task {
    id: Id,
    a: u32,
    cause: usize,
    reference: Option<Id>,
    source: Option<Id>,
}
#[derive(Clone, Copy)]
struct Pending {
    src: Option<Id>,
    target: Id,
    node: OriginNode,
    n: Number,
}
#[derive(Clone, Copy, Default)]
struct Impact {
    target: Id,
    total: u32,
    soak: u32,
    delayed: u32,
    last: usize,
    death: usize,
}
struct Battle<'a, const FULL: bool, const OLD: bool> {
    content: &'a Content,
    rng: Rng,
    order: [usize; 2],
    all: Vec<Actor<'a>>,
    rows: [Row; 2],
    fallen: [Vec<Id>; 2],
    summons: usize,
    joins: usize,
    queue: VecDeque<Task>,
    pending: Vec<Pending>,
    protection: Option<Box<Protection>>,
    scratch: Vec<Pending>,
    round: u32,
    left: u32,
    side_left: [u32; 2],
    fired: u32,
    previous_side: Option<usize>,
    all_deaths: bool,
    /// Which events anybody here could hear, a bit each.
    ears: u32,
    out: Fight,
}
/// Event construction (including every string and snapshot) disappears in Result.
macro_rules! event {
    ($b:ident,$cause:expr,$event:expr) => {
        if FULL { $b.record($cause, $event) } else { 0 }
    };
}
pub fn fight(c: &Content, a: &[Unit], b: &[Unit], seed: u32, log: Log) -> Fight {
    match log {
        Log::Full => Battle::<true, false>::play(c, [a, b], seed),
        Log::Result => Battle::<false, false>::play(c, [a, b], seed),
    }
}
impl<'a, const FULL: bool, const OLD: bool> Battle<'a, FULL, OLD> {
    fn pool(&self) -> bool {
        !OLD && self.content.rules_version >= 2
    }

    fn play(c: &'a Content, teams: [&'a [Unit]; 2], seed: u32) -> Fight {
        let first = if OLD { 0 } else { (seed & 1) as usize };
        let mut b = Self {
            content: c,
            // The low bit breaks ties. Paired seeds replay the same picks with seats reversed.
            rng: Rng(if OLD { seed } else { seed & !1 }),
            order: [first, 1 - first],
            all: Vec::with_capacity(16),
            rows: [Row::default(); 2],
            fallen: Default::default(),
            summons: 0,
            joins: 0,
            queue: VecDeque::with_capacity(12),
            pending: Vec::with_capacity(16),
            protection: None,
            scratch: Vec::with_capacity(16),
            round: 0,
            left: c.budget,
            side_left: [0; 2],
            fired: 0,
            previous_side: None,
            ears: 0,
            all_deaths: false,
            out: Fight {
                name: if FULL { "shop".into() } else { String::new() },
                seed,
                budget: c.budget,
                units: vec![],
                events: vec![],
                winner: Winner::Draw,
                turns: 0,
                triggers_per_turn: Vec::with_capacity(8),
                spent: false,
                biggest_hit: 0,
                survivors: [0; 2],
                stats: Vec::with_capacity(16),
            },
        };
        for (s, team) in teams.iter().enumerate() {
            assert!(team.len() <= c.max_side && team.len() <= 7);
            for (i, u) in team.iter().enumerate() {
                b.all_deaths |= u.trigger == T::Anydeath;
                b.enter(s, i, Some(u), u.hp, "")
            }
        }
        b.ears = b.all.iter().filter_map(|x| x.hear).fold(0, |m, h| m | 1 << h.on as u32);
        event!(b, None, E::Begin);
        while !b.over() {
            if OLD && b.out.turns == 12 {
                break;
            }
            b.turn();
            b.out.triggers_per_turn.push(b.fired);
            b.out.spent |= b.left == 0;
        }
        b.out.survivors = b.rows.map(|r| r.len);
        let winner = match b.out.survivors {
            [0, 0] => Winner::Draw,
            [_, 0] => Winner::A,
            [0, _] => Winner::B,
            #[cfg(test)]
            _ if OLD => Winner::Unfinished,
            _ => unreachable!(),
        };
        b.out.winner = winner;
        event!(b, None, E::End { winner });
        b.out
    }
    fn enter(&mut self, side: usize, index: usize, unit: Option<&'a Unit>, hp: u32, look: &str) {
        let id = self.all.len();
        let front = unit.is_none() && !OLD && self.content.summon_at == SummonAt::Front;
        self.rows[side].insert(if front { 0 } else { self.rows[side].len }, id);
        if unit.is_none() {
            self.joins += 1;
        }
        let power = unit.map_or(if OLD { 1 } else { hp.div_ceil(2) }, |u| u.p);
        self.all.push(Actor {
            innate: (power, hp),
            plague_by: None,
            unit,
            side,
            revived: false,
            joined: if unit.is_none() { self.joins } else { 0 },
            used: 0,
            heard: 0,
            bank: 0,
            denied: 0,
            hear: unit.filter(|u| !u.nodes.is_empty()).and_then(|u| self.content.triggers[&u.trigger].hear),
            s: State {
                alive: true,
                p: power,
                hp: hp as i32,
                max: hp,
                ..State::default()
            },
        });
        self.out.stats.push(Stats {
            side,
            index,
            ..Stats::default()
        });
        if FULL {
            let s = ["A", "B"][side];
            let name = unit.map_or_else(
                || format!("{s}t{}", self.summons),
                |_| format!("{s}{}", index + 1),
            );
            let looks = unit.map_or_else(|| vec![look.to_string()], |u| u.looks.clone());
            self.out.units.push(BattleUnit {
                id: name,
                side: s.into(),
                look: looks[0].clone(),
                looks,
                trigger: self.trigger(id),
                nodes: unit.map(|u| u.nodes.clone()).unwrap_or_default(),
                spots: unit.map(|u| u.view(self.content).spots).unwrap_or_default(),
            });
        }
    }
    fn over(&self) -> bool {
        self.rows.iter().any(|r| r.len == 0)
    }
    fn id(&self, i: Id) -> String {
        self.out.units[i].id.clone()
    }
    fn record(&mut self, cause: Option<usize>, kind: E) -> usize {
        let i = self.out.events.len();
        let after = self
            .all
            .iter()
            .enumerate()
            .map(|(k, w)| {
                let mut s = w.s;
                s.rank = self.rows[w.side]
                    .iter()
                    .position(|x| x == k)
                    .map_or(-1, |p| p as i8);
                (self.id(k), s)
            })
            .collect();
        let queue = self.queue.iter().map(|q| self.id(q.id)).collect();
        self.out.events.push(Event {
            i,
            turn: self.out.turns,
            round: self.round,
            budget: self.left,
            cause,
            after,
            queue,
            kind,
        });
        i
    }
    fn trigger(&self, id: Id) -> Option<T> {
        // Stat-only practice pieces have no trigger and spend no activations.
        self.all[id].unit.filter(|u| !u.nodes.is_empty()).map(|u| u.trigger)
    }
    fn push(&mut self, id: Id, a: u32, cause: usize, reference: Option<Id>) {
        self.push_event(id, a, cause, reference, None)
    }
    fn push_event(
        &mut self,
        id: Id,
        a: u32,
        cause: usize,
        reference: Option<Id>,
        source: Option<Id>,
    ) {
        let source = if self.pool() { source } else { None };
        let a = if OLD || self.pool() {
            a
        } else {
            let [num, den] = self.content.triggers[&self.trigger(id).unwrap()].mult;
            (u64::from(a) * u64::from(num))
                .div_ceil(u64::from(den))
                .min(u64::from(CAP)) as u32
        };
        // Keep both original endpoints in the log. If one was already dead
        // when this event occurred, a queued revival cannot make it eligible.
        let available = |id: &Id| !self.pool() || self.all[*id].s.alive;
        self.queue.push_back(Task {
            id,
            a,
            cause,
            reference: reference.filter(available),
            source: source.filter(available),
        });
        event!(
            self,
            Some(cause),
            E::Queue {
                unit: self.id(id),
                trigger: self.trigger(id).unwrap(),
                a,
                c: 1,
                that: reference.filter(|_| !OLD).map(|r| self.id(r)),
                source: source.map(|r| self.id(r))
            }
        );
    }
    fn hears(&self, id: Id, t: T, except: Option<Id>, r: Id) -> bool {
        Some(id) != except
            && self.trigger(id) == Some(t)
            && (self.content.triggers[&t].r#where != Where::Near
                || self.rows[self.all[r].side].near(r, id))
    }
    /// What was added to `r` leaves it, and everybody who hears that gets the whole of it. Nobody hears it: it stays.
    fn gift(&mut self, r: Id, src: Option<Id>, cause: usize, ours: Option<T>, theirs: Option<T>) {
        let s = self.all[r].side;
        if !self.all[r].s.alive {
            return;
        }
        let mut who = [0; 14];
        let mut n = 0;
        for (row, t, except) in [(self.rows[s], ours, src), (self.rows[1 - s], theirs, src.filter(|&x| self.all[x].side != s))] {
            let Some(t) = t else { continue };
            for id in row.iter() {
                if self.hears(id, t, except, r) {
                    who[n] = id;
                    n += 1
                }
            }
        }
        if n == 0 {
            return;
        }
        let own = self.all[r].unit.map(|u| (u.p, u.hp));
        let x = &mut self.all[r].s;
        let v = match ours.or(theirs).unwrap() {
            T::Ashield => std::mem::take(&mut x.sh),
            T::Emark => std::mem::take(&mut x.expose),
            T::Eplague => std::mem::take(&mut x.plague),
            // It is new here: all its power came with it.
            T::Asummon => std::mem::take(&mut x.p),
            T::Drink => {
                let half = x.hp.max(0) as u32 / 2;
                x.hp -= half as i32;
                half
            }
            T::Ahp => {
                let over = x.max.saturating_sub(own.map_or(x.max, |o| o.1));
                x.max -= over;
                x.hp = x.hp.min(x.max as i32);
                over
            }
            _ => {
                let over = x.p.saturating_sub(own.map_or(0, |o| o.0));
                x.p -= over;
                over
            }
        };
        if v > 0 {
            for &id in &who[..n] {
                self.push(id, v, cause, Some(r))
            }
        }
    }
    fn wake(&mut self, side: usize, t: T, a: u32, except: Option<Id>, cause: usize, r: Option<Id>) {
        if a == 0 {
            return;
        }
        if self.pool() {
            // Adjacency belongs to the recipient at the instant of the gain.
            // The giver, even on the opposite team, cannot hear its own gift.
            let recipient = r.expect("a resource or summon has a recipient");
            let row = self.rows[side];
            for id in row.iter() {
                if self.hears(id, t, except, recipient) {
                    self.push_event(id, a, cause, r, except)
                }
            }
            // Both rows observe the same gain. Preserve the giver and the
            // recipient even for healing cast across the field.
            if t == T::Ahp && self.content.triggers.contains_key(&T::Ehp) {
                self.wake(1 - side, T::Ehp, a, except, cause, r);
            }
            return;
        }
        if self.content.law.pipe
            && let Some(r) = r
        {
            match t {
                T::Ashield => return self.gift(r, except, cause, Some(t), Some(T::Eshield)),
                T::Asummon => {
                    self.gift(r, except, cause, Some(t), Some(T::Esummon));
                    return self.gift(r, except, cause, Some(T::Drink), Some(T::Drink));
                }
                T::Ahp | T::Apower => return self.gift(r, except, cause, Some(t), None),
                T::Eshield | T::Esummon => return,
                _ => (),
            }
        }
        let row = self.rows[side];
        for id in row.iter() {
            if side == 0
                && let Some((listener, allowed)) = self.content.law.probe.limit_sources
                && id == listener
                && !except.is_some_and(|src| src < 7 && (allowed & (1 << src)) != 0)
            {
                continue;
            }
            if Some(id) != except
                && self.trigger(id) == Some(t)
                && (OLD
                    || self.content.triggers[&t].r#where == Where::Any
                    || except.is_some_and(|src| row.near(src, id)))
            {
                self.push(id, a, cause, r)
            }
        }
    }
    fn hit(&mut self, src: Option<Id>, node: OriginNode, target: Id, mut n: Number) -> Change {
        if self.pool() && n.a == 0 {
            // A zero-power strike cannot become the last contributing hit.
            return Change::Damage {
                a: 0,
                c: 1,
                damage: 0,
                exposed: false,
            };
        }
        let plain = self.content.law.plain;
        let t = &mut self.all[target].s;
        let exposed = t.expose > 0;
        if exposed && plain {
            n = Number::cap(add(n.a, std::mem::take(&mut t.expose)), n.c);
        }
        let exposed = exposed && !plain;
        if exposed {
            t.expose -= 1;
            n = if OLD {
                Number { a: n.a * 2, c: n.c }
            } else {
                // Clipping the count after doubling can make an exposed hit
                // smaller. Saturate the whole hit when it no longer fits.
                if n.total() > CAP / 2 {
                    Number::one(CAP)
                } else {
                    Number { a: n.a * 2, c: n.c }
                }
            }
        }
        self.pending.push(Pending {
            src,
            target,
            node,
            n,
        });
        Change::Damage {
            a: n.a,
            c: n.c,
            damage: n.total(),
            exposed,
        }
    }
    // Aggregate overflow repeats in constant time, even at a count of 1e9.
    fn grow(&mut self, side: usize, power: u32, hp: u32, count: u32) -> Option<(Id, u32, u32)> {
        let id = self.rows[side]
            .iter()
            .filter(|&v| self.all[v].joined > 0)
            .max_by_key(|&v| self.all[v].joined)?;
        let s = &mut self.all[id].s;
        let dp = mul(power, count).min(CAP - s.p);
        let dh = mul(hp, count).min(s.bonus_room());
        s.p += dp;
        s.max += dh;
        s.hp += dh as i32;
        Some((id, dp, dh))
    }
    fn grew(&mut self, (id, p, h): (Id, u32, u32), src: Option<Id>, cause: usize) {
        let s = self.all[id].side;
        self.wake(s, T::Ahp, h, src, cause, Some(id));
        self.wake(s, T::Apower, p, src, cause, Some(id));
        if self.content.law.probe.mixed_events {
            self.broadcast(On::Hp, id, src, h, cause);
            self.broadcast(On::Power, id, src, p, cause);
        }
    }
    fn summon(&mut self, s: usize, hp: u32, kind: &str) -> Option<Id> {
        if self.rows[s].len >= self.content.max_side {
            return None;
        }
        self.summons += 1;
        let id = self.all.len();
        self.enter(
            s,
            self.summons,
            None,
            hp,
            if FULL && !OLD {
                &self.content.words[kind]
            } else {
                kind
            },
        );
        Some(id)
    }
    fn summoned(&mut self, id: Id, hp: u32, src: Option<Id>, cause: usize) {
        let s = self.all[id].side;
        self.wake(s, T::Asummon, hp, src, cause, Some(id));
        let enemy_source = if self.pool() { src } else { None };
        self.wake(1 - s, T::Esummon, hp, enemy_source, cause, Some(id));
        if self.content.law.probe.mixed_events {
            self.broadcast(On::Body, id, src, hp, cause);
        }
        if self.ears >> On::Lead as u32 & 1 != 0 && self.rows[s].iter().next() == Some(id) {
            let rows = self.rows;
            self.happens(On::Lead, id, src, src, self.all[id].s.p, cause, &rows);
        }
    }
    fn die(&mut self, id: Id, killer: Option<Id>, cause: usize) -> usize {
        if let Some(p) = &mut self.protection {
            p.remove(id);
        }
        let w = &mut self.all[id];
        let s = w.side;
        w.s.alive = false;
        w.s.sh = 0;
        self.rows[s].remove(id);
        if OLD || !w.revived {
            self.fallen[s].push(id);
        }
        let at = event!(
            self,
            Some(cause),
            E::Death {
                unit: self.id(id),
                killer: killer.map(|x| self.id(x))
            }
        );
        let n = std::mem::take(&mut self.all[id].s.bomb);
        if n > 0 {
            let row = self.rows[s];
            for v in row.iter() {
                self.hit(None, Kind(DamageKind::Bomb), v, Number::one(n));
            }
            event!(
                self,
                Some(at),
                E::Bomb {
                    unit: self.id(id),
                    n,
                    targets: row.iter().map(|x| self.id(x)).collect()
                }
            );
        }
        at
    }
    fn mourn(
        &mut self,
        id: Id,
        killer: Option<Id>,
        last: u32,
        at: usize,
        before: &[Row; 2],
        caused_by_ability: Option<Id>,
    ) {
        let s = self.all[id].side;
        let state = self.all[id].s;
        // Only survivors listen, but the victim and killer still occupy
        // their original places for every death in this slam.
        let survivors = self.rows;
        for w in survivors[s].iter() {
            if self.trigger(w) == Some(T::Adeath)
                && (OLD
                    || (Some(w) != caused_by_ability
                        && (self.content.triggers[&T::Adeath].r#where == Where::Any
                            || before[s].near(w, id))))
            {
                if self.pool() {
                    self.push_event(w, state.max, at, None, killer);
                } else {
                    self.push(w, state.max, at, killer);
                }
            }
        }
        let exclude = if self.content.law.probe.external {
            caused_by_ability
        } else {
            None
        };
        // Scavenger's 2024 AnyDeath is an event only, not a transfer
        // of the victim's HP. Only its survivors are eligible.
        if self.all_deaths {
            let summoned = self.all[id].unit.is_none();
            let ignore = match self.content.law.probe.component {
                Some(Component::IgnoreSummonedDeaths) => summoned,
                Some(Component::DeathSources(bits)) => {
                    bits & (1 << (s + 2 * usize::from(summoned))) == 0
                }
                _ => false,
            };
            for side in self.order {
                if side == 0 && ignore {
                    continue;
                }
                for w in survivors[side].iter() {
                    if self.trigger(w) == Some(T::Anydeath) {
                        if !self.pool() {
                            self.push(w, 0, at, None);
                        } else if Some(w) != caused_by_ability {
                            self.push_event(w, state.max, at, None, killer);
                        }
                    }
                }
            }
        }
        self.happens(On::Dies, id, killer, exclude, state.max, at, before);
        if self.ears & ((1 << On::Inherit as u32) | (1 << On::Lead as u32)) != 0
            && before[s].iter().next() == Some(id)
            && let Some(next) = survivors[s].iter().next()
        {
            self.happens(On::Inherit, next, killer, None, state.max, at, &survivors);
            let source = if self.content.law.probe.pass {
                killer.or(caused_by_ability)
            } else {
                exclude
            };
            self.happens(
                On::Lead,
                next,
                killer,
                source,
                self.all[next].s.p,
                at,
                &survivors,
            );
        }
        for w in survivors[1 - s].iter() {
            if self.trigger(w) != Some(T::Edeath) {
                continue;
            }
            if self.pool() {
                if Some(w) != caused_by_ability {
                    self.push_event(w, state.max, at, None, killer);
                }
                continue;
            }
            if last == 0 {
                continue;
            }
            if OLD
                || match self.content.triggers[&T::Edeath].r#where {
                    Where::Any => true,
                    Where::Front => before[s].iter().next() == Some(id),
                    Where::Kill => killer.is_some_and(|k| k == w || before[1 - s].near(k, w)),
                    Where::Near => unreachable!(),
                }
            {
                self.push(w, last, at, None)
            }
        }
        if !OLD
            && state.plague > 0
            && !self.content.law.still
            && let Some(v) = self.summon(1 - s, state.plague, "skeleton")
        {
            let i = event!(
                self,
                Some(at),
                E::Summon {
                    unit: self.id(v),
                    n: state.plague
                }
            );
            self.summoned(v, state.plague, self.all[id].plague_by, i);
        } else if !OLD
            && state.plague > 0
            && !self.content.law.still
            && let Some(g) = self.grow(1 - s, state.plague.div_ceil(2), state.plague, 1)
        {
            let i = event!(
                self,
                Some(at),
                E::Summon {
                    unit: self.id(g.0),
                    n: state.plague
                }
            );
            self.grew(g, self.all[id].plague_by, i);
        }
    }
    fn turn(&mut self) {
        if let Some(p) = &mut self.protection {
            p.clear();
        }
        self.out.turns += 1;
        self.round = 0;
        self.left = self.content.budget;
        self.side_left = [self.left / 2; 2];
        self.fired = 0;
        self.previous_side = None;
        let turn_event = event!(self, None, E::Turn { n: self.out.turns });
        if self.ears >> On::Denied as u32 & 1 != 0 && self.out.turns > 1 {
            let rows = self.rows;
            for side in self.order {
                for id in rows[side].iter() {
                    let missed = std::mem::take(&mut self.all[id].denied);
                    self.happens(On::Denied, id, None, None, missed, turn_event, &rows);
                }
            }
        }
        if self.content.unit_triggers_per_turn != 0
            || matches!(
                self.content.reaction,
                Reaction::First | Reaction::Half | Reaction::Rising
            )
        {
            for actor in &mut self.all {
                actor.used = 0;
            }
        }
        if self.out.turns == 1 {
            for k in 0..self.rows[0].len.max(self.rows[1].len) {
                for s in self.order {
                    if k < self.rows[s].len {
                        let w = self.rows[s].ids[k];
                        if self.trigger(w) == Some(T::Start) {
                            self.push(w, 0, 0, None)
                        }
                    }
                }
            }
        }
        // Start actors run before the strikes. Their hits still wait for the
        // first slam, and their reactions retain FIFO priority over Strike.
        if !OLD && self.out.turns == 1 {
            let starts = self.queue.len();
            for _ in 0..starts {
                if self.left == 0 {
                    break;
                }
                let q = self.queue.pop_front().unwrap();
                self.act(q)
            }
        }
        let f = self.rows.map(|r| r.ids[0]);
        let bonus = mul(
            self.content.law.probe.frenzy,
            self.out
                .turns
                .saturating_sub(self.content.fatigue_turn.saturating_sub(1)),
        );
        let strengths = f.map(|id| add(self.all[id].s.p, bonus));
        let mut cause = [0; 2];
        for s in self.order {
            cause[s] = event!(
                self,
                None,
                E::Strike {
                    unit: self.id(f[s]),
                    target: self.id(f[1 - s]),
                    a: strengths[s]
                }
            )
        }
        for s in self.order {
            let w = f[s];
            let a = strengths[s];
            self.hit(Some(w), Kind(DamageKind::Strike), f[1 - s], Number::one(a));
            if self.trigger(w) == Some(T::Strike) {
                self.push_event(w, a, cause[s], Some(f[1 - s]), Some(w))
            }
        }
        let rows = self.rows;
        for s in self.order {
            let a = strengths[s];
            self.happens(On::Strikes, f[s], Some(f[1 - s]), None, a, cause[s], &rows);
        }
        self.settle();
        if self.over() {
            return;
        }
        if OLD {
            for i in 0..self.all.len() {
                if self.all[i].s.alive {
                    self.plague(i)
                }
            }
        } else {
            for s in self.order {
                let row = self.rows[s];
                for i in row.iter() {
                    self.plague(i)
                }
            }
        }
        if let Some(p) = &mut self.protection {
            p.collect(&mut self.pending, self.out.turns);
        }
        if !self.pending.is_empty() {
            self.slam("plague", 0);
            self.settle()
        }
        if !OLD && !self.over() && self.out.turns >= self.content.fatigue_turn {
            let percent = mul(
                self.out.turns - self.content.fatigue_turn + 1,
                self.content.fatigue_percent,
            )
            .min(100);
            for s in self.order {
                for target in self.rows[s].iter() {
                    let loss = if self.content.law.probe.flat {
                        (1u32 << (self.out.turns - self.content.fatigue_turn).min(30)).min(CAP)
                    } else {
                        (self.all[target].s.max as u64 * percent as u64).div_ceil(100) as u32
                    };
                    self.pending.push(Pending {
                        src: None,
                        target,
                        node: Kind(DamageKind::Fatigue),
                        n: Number::one(loss),
                    });
                }
            }
            self.slam("fatigue", percent);
            self.settle()
        }
    }
    fn plague(&mut self, target: Id) {
        let a = self.all[target].s.plague;
        if a != 0 {
            self.pending.push(Pending {
                src: None,
                target,
                node: Kind(DamageKind::Plague),
                n: Number::one(a),
            })
        }
    }
    fn act(&mut self, mut q: Task) {
        let mut silent = false;
        if !OLD
            && self.left == 1
            && let Some(Component::LastSlot { turn, actor, pay }) = self.content.law.probe.component
            && self.out.turns == turn
            && usize::from(actor) == q.id
            && self.all[q.id].side == 0
            && self.all[q.id].s.alive
            && self.trigger(q.id) != Some(T::Start)
            && self
                .queue
                .iter()
                .find(|t| self.all[t.id].s.alive)
                .is_some_and(|t| t.id != q.id)
        {
            // The alternative actor must already be waiting before the
            // original action. A repeated request by this unit is ineligible.
            assert_eq!(self.content.budget, 10);
            assert_eq!(self.content.reaction, Reaction::Normal);
            assert_eq!(self.content.unit_triggers_per_turn, 0);
            assert!(!self.content.law.probe.alternate);
            if !pay {
                return;
            }
            silent = true;
        }
        let actor = &mut self.all[q.id];
        let limit = self.content.unit_triggers_per_turn;
        if !actor.s.alive || (!OLD && limit > 0 && actor.used >= limit) {
            return;
        }
        let mut cost = 1;
        if !OLD {
            match self.content.reaction {
                Reaction::Rising => {
                    cost += actor.used;
                    if cost > self.left {
                        return;
                    }
                }
                Reaction::Split => {
                    let left = &mut self.side_left[actor.side];
                    if *left == 0 {
                        return;
                    }
                    *left -= 1;
                }
                Reaction::Half if actor.used > 0 => q.a = q.a.div_ceil(2),
                _ => (),
            }
        }
        actor.used += 1;
        self.previous_side = Some(actor.side);
        self.left -= cost;
        self.fired += 1;
        let stat = &mut self.out.stats[q.id];
        stat.triggers = add(stat.triggers, 1);
        let at = event!(
            self,
            Some(q.cause),
            E::Trigger {
                unit: self.id(q.id),
                trigger: self.trigger(q.id).unwrap(),
                a: q.a,
                c: 1
            }
        );
        if !silent {
            self.chain(q, at, -1, Number::one(q.a), None, None);
        }
        event!(
            self,
            None,
            E::Done {
                unit: self.id(q.id)
            }
        );
    }
    fn settle(&mut self) {
        while !self.queue.is_empty() || !self.pending.is_empty() {
            self.round += 1;
            while self.left > 0 && !self.queue.is_empty() {
                let q = if self.content.law.probe.alternate
                    && let Some(side) = self.previous_side
                {
                    let i = self
                        .queue
                        .iter()
                        .position(|t| self.all[t.id].side != side)
                        .unwrap_or(0);
                    self.queue.remove(i).unwrap()
                } else {
                    self.queue.pop_front().unwrap()
                };
                self.act(q);
            }
            if !self.queue.is_empty() {
                if self.ears >> On::Denied as u32 & 1 != 0 {
                    for task in &self.queue {
                        self.all[task.id].denied += 1;
                    }
                }
                let dropped = if FULL {
                    self.queue.iter().map(|q| self.id(q.id)).collect()
                } else {
                    vec![]
                };
                self.queue.clear();
                event!(self, None, E::Spent { dropped });
            }
            if !self.pending.is_empty() {
                self.slam("chain", 0)
            }
        }
    }
    fn resolve(
        &mut self,
        q: Task,
        p: i8,
        r: Target,
        same: Option<Id>,
        other: Option<Id>,
    ) -> Option<Id> {
        let side = self.all[q.id].side;
        let pals = self.rows[side];
        let foes = self.rows[1 - side];
        if self.pool() {
            // A missing reference cancels this branch, including its children.
            // Recheck liveness for every arrow: a sibling may have sacrificed it.
            return match r {
                Target::Me => Some(q.id),
                Target::Source => q.source,
                Target::Same if p < 0 => q.reference,
                Target::Same => same,
                Target::Ally => pals.pick(&mut self.rng, Some(q.id)),
                Target::Enemy => foes.pick(&mut self.rng, None),
                Target::Front => foes.iter().next(),
                _ => None,
            }
            .filter(|&v| self.all[v].s.alive);
        }
        let probe = self.content.law.probe;
        let live = q.reference.filter(|&x| {
            self.all[x].s.alive && (!probe.safe || (self.all[x].side != side) == r.foe())
        });
        // Only generic child arrows. Up, named targets, the original trigger
        // and any direct reference remain exact. Use the live rows after a move.
        if p >= 0 && (probe.step || probe.across)
            && matches!(r, Target::Ally | Target::Enemy)
            && let Some(parent) = same
            && let Some(k) = self.rows[self.all[parent].side].iter().position(|v| v == parent)
        {
            let row = if r == Target::Ally { pals } else { foes };
            let switch = self.all[parent].side != if r.foe() { 1 - side } else { side };
            let rank = if switch && probe.across {
                Some(k)
            } else if !switch && probe.step {
                Some(k + 1)
            } else {
                None
            };
            if let Some(rank) = rank
                && let Some(v) = row.iter().nth(rank.min(row.len.saturating_sub(1)))
                && v != q.id
            {
                return Some(v);
            }
        }
        match r {
            Target::Me => Some(q.id),
            Target::Hurt => pals
                .iter()
                .filter(|&v| v != q.id)
                .min_by_key(|&v| {
                    let s = self.all[v].s;
                    s.hp - s.max as i32
                })
                .or(Some(q.id)),
            Target::Same => same,
            Target::ThatAlly if p >= 0 && !OLD => same,
            Target::ThatEnemy if p >= 0 && !OLD => same,
            Target::Other if !OLD => other,
            Target::ThatAlly if p < 0 && live.is_some() => live,
            Target::Ally | Target::ThatAlly => {
                let mut others = pals.iter().filter(|&v| v != q.id);
                match probe.ally {
                    Aim::Front => others.next(),
                    Aim::Back => others.next_back(),
                    Aim::Near | Aim::Behind => {
                        let k = pals.iter().position(|v| v == q.id).unwrap();
                        let next = pals.iter().nth(k + 1);
                        let prev = k.checked_sub(1).map(|p| pals.ids[p]);
                        if probe.ally == Aim::Near {
                            prev.or(next)
                        } else {
                            next.or(prev)
                        }
                    }
                    Aim::Weak => others.min_by_key(|&v| self.all[v].s.hp),
                    _ => pals.pick(&mut self.rng, Some(q.id)),
                }
                .or(Some(q.id))
            }
            Target::ThatEnemy if p < 0 && live.is_some() => live,
            Target::Front => foes.iter().next(),
            Target::ThatEnemy if self.trigger(q.id) == Some(T::Strike) && p < 0 => {
                foes.iter().next()
            }
            _ => match probe.foe {
                Aim::Front => foes.iter().next(),
                Aim::Back => foes.iter().next_back(),
                Aim::Weak => foes.iter().min_by_key(|&v| self.all[v].s.hp),
                Aim::Opposite => {
                    let k = pals.iter().position(|v| v == q.id).unwrap();
                    foes.iter().nth(k).or_else(|| foes.iter().next())
                }
                _ => foes.pick(&mut self.rng, None),
            },
        }
    }
    fn chain(
        &mut self,
        q: Task,
        at: usize,
        parent: i8,
        from: Number,
        same: Option<Id>,
        other: Option<Id>,
    ) {
        use Ability::*;
        let w = q.id;
        let pool = self.pool();
        let side = self.all[w].side;
        let u = self.all[w].unit.unwrap();
        for (i, &node) in u.nodes.iter().enumerate() {
            if node.parent != parent {
                continue;
            }
            let r = u.sides(self.content, parent)[&node.dir];
            let target = self.resolve(q, parent, r, same, other);
            let a = if OLD {
                from.a + node.level
            } else {
                add(from.a, node.level)
            };
            let ability = node.ability;
            let component = if side == 0 {
                self.content.law.probe.component
            } else {
                None
            };
            let probe = &self.content.law.probe;
            if (side == 0
                && (probe.omit_node == Some(node.key)
                    || probe.mute_colour.is_some_and(|colour| {
                        self.content.abilities[&node.ability].colour == colour
                    })))
                || probe.omit_origin.is_some_and(|(who, trigger)| {
                    // One ability per colour. A stack supplies no portrait.
                    side == who
                        && u.looks.iter().any(|name| {
                            self.content
                                .hero(name)
                                .is_some_and(|h| h.trigger == trigger && h.ability == node.ability)
                        })
                })
            {
                if i + 1 < u.nodes.len() {
                    self.chain(q, at, i as i8, Number::cap(a, from.c), target, None);
                }
                continue;
            }
            let mut n = match ability {
                _ if pool => Number::one(a),
                Ricochet => Number::cap(1, mul(a, from.c)),
                Split => Number::cap(a.div_ceil(2), from.c),
                _ => Number::cap(a, from.c),
            };
            if !self.content.abilities[&ability].acts.is_empty() {
                let (n, t) = self.perform(q, at, i, parent, from, a, target);
                if i + 1 < u.nodes.len()
                    && (if self.content.law.probe.require {
                        n.a > 0
                    } else {
                        t.is_some() || n.a > 0
                    })
                {
                    self.chain(q, at, i as i8, n, t.or(target), None)
                }
                continue;
            }
            let mut targets = Vec::new();
            let mut sacrifice = None;
            let mut second = None;
            let mut fresh = Row::default();
            let mut growth = None;
            let mut robbed = None;
            let mut stolen = [0; 3];
            let mut gain = n.total();
            let mut mended = 0;
            macro_rules! log_node {
                ($f:expr) => {
                    event!(
                        self,
                        Some(at),
                        E::Node {
                            unit: self.id(w),
                            node: i,
                            parent,
                            ability,
                            level: node.level,
                            from,
                            a: if $f { 0 } else { n.a },
                            c: if $f { 0 } else { n.c },
                            targets,
                            sacrifice: sacrifice.map(|v| self.id(v)),
                            fizzle: $f
                        }
                    )
                };
            }
            macro_rules! fizzle {
                () => {{
                    log_node!(true);
                    continue;
                }};
            }
            macro_rules! effect {
                ($v:expr,$change:expr) => {{
                    let effect = $change;
                    if FULL {
                        targets.push(Effect {
                            unit: self.id($v),
                            effect,
                        })
                    }
                }};
            }
            let Some(mut t) = target.filter(|&x| self.all[x].s.alive || (!pool && ability == Bone))
            else {
                fizzle!()
            };
            match ability {
                Ricochet if pool => {
                    // t remains the first target for Same. Draw without
                    // replacement, bounded by the seven units in this row.
                    let mut row = self.rows[self.all[t].side];
                    let mut v = t;
                    let mut amount = a;
                    loop {
                        amount = amount.div_ceil(2);
                        effect!(
                            v,
                            self.hit(Some(w), OriginNode::Index(i), v, Number::one(amount))
                        );
                        if amount <= 1 || row.len == 1 {
                            break;
                        }
                        row.remove(v);
                        v = row.pick(&mut self.rng, None).unwrap();
                    }
                }
                Shot | Ricochet | Split => {
                    if ability == Split {
                        second = self.rows[self.all[t].side].pick(&mut self.rng, Some(t))
                    }
                    let hit = if pool && ability == Split {
                        Number::one(a.div_ceil(2))
                    } else {
                        n
                    };
                    effect!(t, self.hit(Some(w), OriginNode::Index(i), t, hit));
                    if let Some(v) = second {
                        effect!(v, self.hit(Some(w), OriginNode::Index(i), v, hit))
                    }
                }
                Blessing | Grow => {
                    // V1 gives +n/+n. Pool Grow splits the stat gains only.
                    // Publish HP then power without scaling the chain.
                    let (p, h) = if pool {
                        (a / 2, a.div_ceil(2))
                    } else {
                        let [num, den] = self.content.abilities[&ability].worth;
                        let amount = (u64::from(n.a) * u64::from(num))
                            .div_ceil(u64::from(den))
                            .min(u64::from(CAP)) as u32;
                        let each = mul(amount, n.c);
                        (each, each)
                    };
                    let s = &mut self.all[t].s;
                    let p = if component == Some(Component::GrowthHp) {
                        0
                    } else {
                        p.min(CAP - s.p)
                    };
                    let h = if component == Some(Component::GrowthPower) {
                        0
                    } else {
                        h.min(s.bonus_room())
                    };
                    s.p += p;
                    s.max += h;
                    s.hp += h as i32;
                    growth = Some((t, p, h));
                }
                Vitality if pool => {
                    let (heal, over) = self.all[t].s.vitality(a);
                    gain = heal + over;
                    if heal > 0 {
                        effect!(t, Change::Heal { heal: heal as i32 });
                    }
                    if over > 0 || heal == 0 {
                        effect!(t, Change::Vitality { vitality: over });
                    }
                }
                Cleanse if pool => {
                    // On Cleanse these are amounts removed. Heal is the HP
                    // actually restored by undoing Siphon, wounds unchanged.
                    let [plague, bomb, expose, hp] = self.all[t].s.cleanse(a);
                    if plague > 0 {
                        effect!(t, Change::Plague { plague });
                    }
                    if bomb > 0 {
                        effect!(t, Change::Bomb { bomb });
                    }
                    if expose > 0 {
                        effect!(t, Change::Expose { expose });
                    }
                    if hp > 0 || (plague == 0 && bomb == 0 && expose == 0) {
                        effect!(t, Change::Heal { heal: hp as i32 });
                    }
                    gain = hp;
                }
                Break | Siphon if pool => {
                    // The amount taken is added to the chain, not the caster.
                    let (rob, what) = if ability == Break {
                        (std::mem::take(&mut self.all[t].s.sh), Source::Shield)
                    } else {
                        gain = self.all[t].siphon();
                        (gain, Source::Hp)
                    };
                    n = Number::one(add(a, rob));
                    effect!(t, Change::Rob { rob, what });
                }
                Siphon => {
                    effect!(t, self.hit(Some(w), OriginNode::Index(i), t, n));
                    if component == Some(Component::SiphonAsHit) {
                        gain = 0;
                    }
                    let s = &mut self.all[w].s;
                    let back = (s.max as i32 - s.hp).min(gain as i32).max(0);
                    s.hp += back;
                    gain = (gain - back as u32).min(CAP - s.max.min(CAP));
                    s.max += gain;
                    s.hp += gain as i32;
                    mended = back.max(0) as u32;
                    effect!(w, Change::Heal { heal: back });
                    if gain > 0 {
                        effect!(w, Change::Vitality { vitality: gain });
                    }
                }
                Rob if pool => {
                    stolen = self.rob(t, w, a);
                    let bonuses = [Source::Shield, Source::Power, Source::Hp];
                    for (rob, what) in stolen.into_iter().zip(bonuses) {
                        if rob > 0 {
                            effect!(t, Change::Rob { rob, what });
                        }
                    }
                }
                Rob => {
                    let own = self.all[t].innate;
                    let x = &mut self.all[t].s;
                    let more = [x.sh, x.p.saturating_sub(own.0), x.max.saturating_sub(own.1)];
                    let best = (0..3).rev().max_by_key(|&k| more[k]).unwrap();
                    gain = if component == Some(Component::RobAsHit) { 0 } else { gain.min(more[best]) };
                    if gain == 0 {
                        effect!(t, self.hit(Some(w), OriginNode::Index(i), t, n));
                    } else {
                        let what = [Source::Shield, Source::Power, Source::Hp][best];
                        match best {
                            0 => x.sh -= gain,
                            1 => x.p -= gain,
                            _ => {
                                x.max -= gain;
                                x.hp = x.hp.min(x.max as i32)
                            }
                        }
                        effect!(t, Change::Rob { rob: gain, what });
                        let me = &mut self.all[w].s;
                        match best {
                            0 => me.sh = add(me.sh, gain),
                            1 => me.p = add(me.p, gain),
                            _ => {
                                me.max = add(me.max, gain);
                                me.hp = add(me.hp as u32, gain) as i32
                            }
                        }
                        robbed = Some([T::Ashield, T::Apower, T::Ahp][best]);
                    }
                }
                Bone if pool => {
                    // Initial entries tie at zero, front to back. max_by_key
                    // chooses the last tie. Each summon or return is newer.
                    let Some(v) = self.rows[side]
                        .iter()
                        .filter(|&v| v != w)
                        .max_by_key(|&v| self.all[v].joined)
                    else {
                        fizzle!()
                    };
                    sacrifice = Some(v);
                    n = Number::one(add(a, self.all[v].s.hp as u32));
                    effect!(t, self.hit(Some(w), OriginNode::Index(i), t, n));
                }
                Bone => {
                    let v = self.rows[side]
                        .iter()
                        .filter(|&v| v != w)
                        .min_by_key(|&v| self.all[v].s.hp);
                    let foe = self.rows[1 - side].pick(&mut self.rng, None);
                    let (Some(v), Some(f)) = (v, foe) else {
                        fizzle!()
                    };
                    sacrifice = Some(v);
                    t = f;
                    let hp = self.all[v].s.hp as u32;
                    n = if self.content.law.add {
                        Number::cap(add(n.a, hp), n.c)
                    } else {
                        Number::cap(n.a, mul(n.c, hp))
                    };
                    effect!(t, self.hit(Some(w), OriginNode::Index(i), t, n));
                }
                Treant => {
                    for _ in 0..n.c.min(if OLD { 5 } else { 7 }) {
                        let Some(v) = self.summon(side, n.a, "treant") else {
                            break;
                        };
                        fresh.add(v);
                        t = v;
                        effect!(
                            v,
                            Change::Summon {
                                summon: n.a,
                                revived: false
                            }
                        )
                    }
                    if !OLD && n.c > fresh.len as u32 {
                        growth = self.grow(side, n.a.div_ceil(2), n.a, n.c - fresh.len as u32);
                    }
                    if fresh.len == 0 && growth.is_none() {
                        fizzle!()
                    }
                }
                Reanimate => {
                    if !OLD && self.rows[side].len == self.content.max_side {
                        let Some(&v) = self.fallen[side].last() else {
                            fizzle!()
                        };
                        growth = self.grow(side, self.all[v].s.p, n.a, 1);
                        if growth.is_none() {
                            fizzle!()
                        }
                        self.fallen[side].pop();
                    } else {
                        let Some(v) = self.fallen[side].pop() else {
                            fizzle!()
                        };
                        if self.rows[side].len == self.content.max_side {
                            fizzle!()
                        }
                        if OLD {
                            self.rows[side].add(v)
                        } else {
                            self.rows[side].insert(self.rows[side].len, v);
                            self.joins += 1;
                            self.all[v].joined = self.joins;
                            self.all[v].revived = true;
                        }
                        let s = &mut self.all[v].s;
                        s.alive = true;
                        s.hp = n.a as i32;
                        if pool {
                            s.max += std::mem::take(&mut s.siphoned);
                        }
                        if !OLD {
                            s.max = s.max.max(n.a)
                        }
                        s.expose = 0;
                        s.plague = 0;
                        s.bomb = 0;
                        t = v;
                        fresh.add(t);
                        effect!(
                            t,
                            Change::Summon {
                                summon: n.a,
                                revived: true
                            }
                        )
                    }
                }
                _ => {
                    let s = &mut self.all[t].s;
                    if ability == Strength && !OLD && !pool {
                        gain = n.a.div_ceil(2) * n.c
                    }
                    let increase = |x: &mut u32| {
                        let old = *x;
                        *x = if OLD { old + gain } else { add(old, gain) };
                        *x - old
                    };
                    let change = match ability {
                        Plague => {
                            gain = increase(&mut s.plague);
                            Change::Plague { plague: gain }
                        }
                        Bomb => {
                            gain = increase(&mut s.bomb);
                            Change::Bomb { bomb: gain }
                        }
                        Expose => {
                            let before = s.expose;
                            s.expose = add(
                                before,
                                match () {
                                    _ if OLD => 1,
                                    _ if self.content.law.marks => gain,
                                    _ => node.level,
                                },
                            );
                            gain = s.expose - before;
                            Change::Expose { expose: gain }
                        }
                        Shield => {
                            gain = increase(&mut s.sh);
                            Change::Shield { shield: gain }
                        }
                        Heal => {
                            let g = (s.max as i32 - s.hp).min(gain as i32);
                            s.hp += g;
                            if self.content.law.pipe {
                                // What does not fit stays as overheal, and only that can be heard.
                                gain = (gain - g.max(0) as u32).min(CAP - s.max.min(CAP));
                                s.max += gain;
                                s.hp += gain as i32;
                            } else {
                                gain = g.max(0) as u32;
                            }
                            Change::Heal { heal: g + if self.content.law.pipe { gain as i32 } else { 0 } }
                        }
                        Vitality => {
                            gain = increase(&mut s.max);
                            s.hp += gain as i32;
                            Change::Vitality { vitality: gain }
                        }
                        Thorns => {
                            gain = increase(&mut s.thorns);
                            Change::Thorns { thorns: gain }
                        }
                        Strength => {
                            gain = increase(&mut s.p);
                            Change::Strength { strength: gain }
                        }
                        _ => unreachable!(),
                    };
                    effect!(t, change)
                }
            }
            if let Some((v, p, h)) = growth {
                t = v;
                effect!(v, Change::Vitality { vitality: h });
                effect!(v, Change::Strength { strength: p });
            }
            if self.content.law.probe.count_nodes {
                self.out.stats[w].completed_nodes += 1;
            }
            let cause = log_node!(false);
            if let Some(v) = sacrifice {
                let before = self.rows;
                let death = self.die(v, None, cause);
                self.mourn(v, None, self.all[v].s.hp as u32, death, &before, Some(w))
            }
            for v in fresh.iter() {
                self.summoned(v, n.a, Some(w), cause)
            }
            if let Some((id, p, h)) = growth {
                // In the offline comparison, change only what other units hear.
                // Keep both gains in the state and log, including for children.
                let message = match (ability, component) {
                    (Grow, _) if probe.suppress_grow_events => (id, 0, 0),
                    (Grow, Some(Component::GrowSignals { hp, power })) => {
                        (id, if power { p } else { 0 }, if hp { h } else { 0 })
                    }
                    _ => (id, p, h),
                };
                self.grew(message, Some(w), cause)
            }
            let s = self.all[t].side;
            match ability {
                Shield => {
                    self.wake(s, T::Ashield, gain, Some(w), cause, Some(t));
                    self.wake(1 - s, T::Eshield, gain, pool.then_some(w), cause, Some(t))
                }
                Heal | Vitality | Cleanse => self.wake(s, T::Ahp, gain, Some(w), cause, Some(t)),
                Strength => self.wake(s, T::Apower, gain, Some(w), cause, Some(t)),
                Siphon if !pool => self.wake(side, T::Ahp, gain, Some(w), cause, Some(w)),
                Rob if pool => {
                    let [sh, p, hp] = stolen;
                    self.wake(side, T::Ashield, sh, Some(w), cause, Some(w));
                    self.wake(1 - side, T::Eshield, sh, Some(w), cause, Some(w));
                    self.wake(side, T::Apower, p, Some(w), cause, Some(w));
                    self.wake(side, T::Ahp, hp, Some(w), cause, Some(w));
                }
                Rob => {
                    if let Some(k) = robbed {
                        self.wake(side, k, gain, Some(w), cause, Some(w))
                    }
                    // Distractor listens for using Rob, including the hit
                    // when the victim has no added resource.
                    let listeners = self.rows[side];
                    for id in listeners.iter() {
                        if self.trigger(id) == Some(T::Arob)
                            && (component != Some(Component::OnlyTheftWakes) || robbed.is_some())
                        {
                            self.push(id, 0, cause, None);
                        }
                    }
                }
                Expose if !pool => self.gift(t, Some(w), cause, None, Some(T::Emark)),
                Plague if !pool => self.gift(t, Some(w), cause, None, Some(T::Eplague)),
                Plague if gain > 0 => self.all[t].plague_by = Some(w),
                _ => (),
            }
            // Publish the applied increment after the node. Cleanse, ticks and
            // spent marks never enter here. Siphon contributes only the HP taken.
            if pool && matches!(ability, Plague | Bomb | Expose | Siphon)
                && gain > 0 && self.content.triggers.contains_key(&T::Adebuff)
            {
                self.wake(s, T::Adebuff, gain, Some(w), cause, Some(t));
                self.wake(1 - s, T::Edebuff, gain, Some(w), cause, Some(t));
            }
            // The original effects above see their normal queue and values.
            // A mixed-pool trial also publishes exactly the amount that landed
            // to data-defined listeners, after the built-in ones.
            if self.content.law.probe.mixed_events && self.ears != 0 {
                let resource = match ability {
                    Shield => Some((On::Shield, t)),
                    Heal => Some((On::Mend, t)),
                    Vitality => Some((On::Hp, t)),
                    Strength => Some((On::Power, t)),
                    Expose => Some((On::Marks, t)),
                    Plague => Some((On::Plague, t)),
                    Thorns => Some((On::Thorns, t)),
                    Siphon => {
                        self.broadcast(On::Mend, w, Some(w), mended, cause);
                        Some((On::Hp, w))
                    }
                    Rob => robbed.map(|k| (match k {
                        T::Ashield => On::Shield,
                        T::Apower => On::Power,
                        _ => On::Hp,
                    }, w)),
                    _ => None,
                };
                if let Some((on, id)) = resource {
                    self.broadcast(on, id, Some(w), gain, cause);
                }
            }
            if i + 1 < u.nodes.len() {
                let n = if self.content.law.add && ability == Ricochet { Number::one(a) } else { n };
                self.chain(q, at, i as i8, n, Some(t), second)
            }
        }
    }
    fn damage_reactions(
        &mut self,
        pending: &[Pending],
        hits: &[Impact],
        cause: usize,
        before: &[Row; 2],
    ) {
        for s in self.order {
            let row = self.rows[s];
            for w in row.iter() {
                let Some(t @ (T::Dealt | T::Ehurt)) = self.trigger(w) else {
                    continue;
                };
                if self.all[w].s.hp <= 0
                    || (!OLD
                        && t == T::Dealt
                        && self.content.reaction == Reaction::First
                        && self.all[w].used > 0)
                {
                    continue;
                }
                let position = self.content.triggers[&t].r#where;
                let mut total = 0;
                let mut last = None;
                let mut source = None;
                for p in pending {
                    if p.src == Some(w) || self.all[p.target].side == s {
                        continue;
                    }
                    let qualifies = if t == T::Dealt {
                        p.src.is_some_and(|src| {
                            self.all[src].side == s
                                && (OLD
                                    || ((position == Where::Any || before[s].near(src, w))
                                        && (self.content.reaction != Reaction::Strikes
                                            || p.node == Kind(DamageKind::Strike))))
                        })
                    } else {
                        // The front unit has to live through it, as Damage Taken does.
                        position == Where::Any
                            || (before[1 - s].iter().next() == Some(p.target)
                                && self.all[p.target].s.alive)
                    };
                    if qualifies && hits.iter().any(|h| h.target == p.target) {
                        total = add(total, p.n.total());
                        last = Some(p.target);
                        source = p.src;
                    }
                }
                if total != 0 {
                    self.push_event(w, total, cause, last, source)
                }
            }
        }
    }
    fn slam(&mut self, kind: &str, percent: u32) {
        let mut pending = std::mem::take(&mut self.pending);
        self.pending = std::mem::take(&mut self.scratch);
        let mut intended = Vec::new();
        if kind == "chain"
            && let Some(p) = &mut self.protection
        {
            p.redirect::<FULL>(&mut pending, self.content.law.probe.cover_once, &mut intended);
        }
        let mut buf = [Impact::default(); 14];
        let mut len = 0;
        for (i, p) in pending.iter().enumerate() {
            if !self.all[p.target].s.alive {
                continue;
            }
            let j = buf[..len]
                .iter()
                .position(|h| h.target == p.target)
                .unwrap_or_else(|| {
                    len += 1;
                    len - 1
                });
            let h = &mut buf[j];
            h.target = p.target;
            h.last = i;
            h.total = add(h.total, p.n.total());
            if percent == 0 {
                self.out.biggest_hit = self.out.biggest_hit.max(p.n.total());
            }
            if let Some(src) = p.src {
                let stat = &mut self.out.stats[src];
                stat.damage = add(stat.damage, p.n.total())
            }
        }
        let impacts = &mut buf[..len];
        if len > 0 {
            let mut hits = vec![];
            for h in impacts.iter_mut() {
                let s = &mut self.all[h.target].s;
                if percent == 0 && (OLD || kind != "plague") {
                    h.soak = s.sh.min(h.total);
                    s.sh -= h.soak
                }
                let mut lost = h.total - h.soak;
                if kind == "chain"
                    && let Some(p) = &mut self.protection
                {
                    h.delayed = p.postpone(h.target, self.out.turns, lost);
                    lost -= h.delayed;
                }
                s.hp -= lost as i32;
                if FULL {
                    hits.push(Hit {
                        unit: self.id(h.target),
                        total: h.total,
                        soak: h.soak,
                        delayed: h.delayed,
                        lost,
                        parts: pending
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| p.target == h.target)
                            .map(|(i, p)| Part {
                                src: p.src.map(|id| self.id(id)),
                                intended: intended.iter().find(|x| x.0 == i).map(|x| self.id(x.1)),
                                node: p.node,
                                a: p.n.a,
                                c: p.n.c,
                            })
                            .collect(),
                    })
                }
            }
            let cause = event!(
                self,
                None,
                if percent == 0 {
                    E::Slam {
                        kind: kind.into(),
                        hits,
                    }
                } else {
                    E::Fatigue { percent: if self.content.law.probe.flat { 0 } else { percent }, hits }
                }
            );
            let before = self.rows;
            if OLD {
                self.damage_reactions(&pending, impacts, cause, &before)
            }
            for h in impacts.iter_mut() {
                let t = h.target;
                let last = pending[h.last];
                if self.all[t].s.hp <= 0 {
                    h.death = self.die(t, last.src, cause);
                    if OLD {
                        self.mourn(t, last.src, last.n.total(), h.death, &before, None)
                    }
                } else if OLD && h.total > h.soak && self.trigger(t) == Some(T::Taken) {
                    self.push(t, h.total - h.soak, cause, last.src)
                }
            }
            if !OLD {
                if percent == 0 && kind != "plague" {
                    for h in impacts.iter() {
                        if self.all[h.target].s.alive
                            && h.total > 0
                            && self.trigger(h.target) == Some(T::Taken)
                        {
                            let attacker = pending[h.last].src;
                            if !self.pool() {
                                self.push(h.target, h.total, cause, attacker);
                            } else if attacker != Some(h.target) {
                                self.push_event(h.target, h.total, cause, Some(h.target), attacker);
                            }
                        }
                    }
                    self.damage_reactions(&pending, impacts, cause, &before);
                    for h in impacts.iter() {
                        if self.all[h.target].s.alive && h.total > 0 {
                            let attacker = pending[h.last].src;
                            let sole = if self.content.law.probe.external
                                && pending
                                    .iter()
                                    .filter(|p| p.target == h.target)
                                    .all(|p| p.src == attacker)
                            {
                                attacker
                            } else {
                                None
                            };
                            self.happens(
                                On::Hurt,
                                h.target,
                                attacker,
                                sole,
                                h.total,
                                cause,
                                &before,
                            );
                            self.happens(
                                On::Block,
                                h.target,
                                attacker,
                                sole,
                                h.soak,
                                cause,
                                &before,
                            );
                            self.happens(
                                On::Wound,
                                h.target,
                                attacker,
                                sole,
                                h.total - h.soak - h.delayed,
                                cause,
                                &before,
                            );
                        }
                    }
                    // Whoever hits a unit with Thorns is hit back, once a slam. Thorns do not answer Thorns.
                    for h in impacts.iter() {
                        let n = self.all[h.target].s.thorns;
                        if n == 0 || (self.all[h.target].side == 0
                            && self.content.law.probe.component == Some(Component::NoRetaliation))
                        {
                            continue;
                        }
                        // Only living enemies can receive retaliation. There
                        // are at most seven, even after a long summon chain.
                        let mut hit = Row::default();
                        for p in pending.iter().filter(|p| p.target == h.target) {
                            if let Some(src) = p.src
                                && p.node != Kind(DamageKind::Thorns)
                                && self.all[src].side != self.all[h.target].side
                                && self.all[src].s.alive
                                && !hit.ids[..hit.len].contains(&src)
                            {
                                hit.insert(hit.len, src);
                                self.hit(Some(h.target), Kind(DamageKind::Thorns), src, Number::one(n));
                            }
                        }
                    }
                }
                for h in impacts.iter() {
                    if !self.all[h.target].s.alive {
                        let last = pending[h.last];
                        // A basic strike may wake its striker. A killing
                        // ability cannot wake its owner through a death.
                        let owner = if self.pool() && last.node != Kind(DamageKind::Strike) {
                            last.src
                        } else {
                            None
                        };
                        self.mourn(h.target, last.src, last.n.total(), h.death, &before, owner)
                    }
                }
            }
        }
        if kind == "chain" && let Some(p) = &mut self.protection {
            p.clear();
        }
        pending.clear();
        self.scratch = pending
    }
}

/// Content made of data: a trigger hears a thing land and takes it, an ability gives, takes or hits.
impl<'a, const FULL: bool, const OLD: bool> Battle<'a, FULL, OLD> {
    /// How much of a thing could leave this unit. Its own power and HP are safe, a newcomer has none of its own.
    fn loose(&self, r: Id, thing: Thing, new: bool) -> u32 {
        let own = self.all[r].unit.map(|u| (u.p, u.hp));
        let s = &self.all[r].s;
        match thing {
            Thing::Shield => s.sh,
            Thing::Marks => s.expose,
            Thing::Plague => s.plague,
            Thing::Thorns => s.thorns,
            Thing::Power if new => s.p,
            Thing::Power => s.p.saturating_sub(own.map_or(0, |o| o.0)),
            Thing::Hp if new => s.hp.max(0) as u32 / 2,
            Thing::Hp => s.max.saturating_sub(own.map_or(s.max, |o| o.1)),
            Thing::Body => 0,
        }
    }
    fn lose(&mut self, r: Id, thing: Thing, n: u32, new: bool) {
        let s = &mut self.all[r].s;
        match thing {
            Thing::Shield => s.sh -= n,
            Thing::Marks => s.expose -= n,
            Thing::Plague => s.plague -= n,
            Thing::Thorns => s.thorns -= n,
            Thing::Power => s.p -= n,
            Thing::Hp if new => s.hp -= n as i32,
            Thing::Hp => {
                s.max -= n;
                s.hp = s.hp.min(s.max as i32)
            }
            Thing::Body => (),
        }
    }
    fn broadcast(&mut self, on: On, id: Id, src: Option<Id>, n: u32, cause: usize) {
        if n > 0 && self.all[id].s.alive && self.ears >> on as u32 & 1 != 0 {
            let rows = self.rows;
            self.happens(on, id, src, src, n, cause, &rows);
        }
    }

    /// Something happened to `r`. Whoever hears it gets a number, all at the same moment.
    #[allow(clippy::too_many_arguments)]
    fn happens(
        &mut self,
        on: On,
        r: Id,
        other: Option<Id>,
        src: Option<Id>,
        n: u32,
        cause: usize,
        rows: &[Row; 2],
    ) {
        if n == 0 || self.ears >> on as u32 & 1 == 0 {
            return;
        }
        let probe = self.content.law.probe;
        if n < probe.minimum {
            return;
        }
        let s = self.all[r].side;
        let place = |row: &Row, id: Id| row.iter().position(|x| x == id);
        let mut who: Vec<(Id, Hear)> = vec![];
        for side in [s, 1 - s] {
            for id in self.rows[side].iter() {
                let Some(h) = self.all[id].hear else { continue };
                if h.on != on
                    || h.whose
                        == if side == s {
                            Whose::Theirs
                        } else {
                            Whose::Ours
                        }
                    || (Some(id) == src && !self.content.law.alone)
                {
                    continue;
                }
                let hears = match h.who {
                    Who::Any => id != r || h.whose != Whose::Ours,
                    Who::Me => id == r,
                    Who::Near => rows[side].near(id, r),
                    Who::Front => place(&rows[s], r) == Some(0) && id != r,
                    Who::Opposite => side != s && place(&rows[side], id) == place(&rows[s], r),
                };
                if hears {
                    let w = &mut self.all[id];
                    w.heard += 1;
                    if w.heard >= h.every {
                        w.heard = 0;
                        who.push((id, h))
                    } else if probe.bank && h.take.is_none() {
                        w.bank = add(w.bank, n);
                    }
                }
            }
        }
        if who.is_empty() {
            return;
        }
        let new = on == On::Body;
        let pipe = self.content.law.pipe && (!probe.room || self.queue.len() < self.left as usize);
        let mut found = Vec::with_capacity(who.len());
        for &(id, h) in &who {
            found.push(match h.take {
                Some(t) if self.all[r].s.alive => {
                    let pool = self.loose(r, t, new);
                    if probe.deposit || (probe.receipt && t.event() == on) {
                        pool.min(n)
                    } else {
                        pool
                    }
                }
                Some(_) => 0,
                None if probe.bank => add(n, std::mem::take(&mut self.all[id].bank)),
                None => n,
            });
        }
        if pipe {
            for thing in Thing::ALL {
                // Whoever takes the biggest part decides what is left.
                let gone = who
                    .iter()
                    .zip(&found)
                    .filter(|((_, h), _)| h.take == Some(*thing))
                    .map(|((id, h), &v)| {
                        let [a, b] = self.content.triggers[&self.trigger(*id).unwrap()].mult;
                        let part = if probe.drain {
                            v
                        } else {
                            (u64::from(v) * u64::from(a))
                                .div_ceil(u64::from(b))
                                .min(u64::from(v)) as u32
                        };
                        let leave = if probe.defend && matches!(thing, Thing::Shield | Thing::Hp) {
                            4
                        } else {
                            self.content.law.leave.min(8)
                        };
                        if h.whose == Whose::Ours {
                            part - (u64::from(part) * u64::from(leave) / 8) as u32
                        } else {
                            part
                        }
                    })
                    .max()
                    .unwrap_or(0);
                if gone > 0 {
                    self.lose(r, *thing, gone, new)
                }
            }
        }
        for ((id, h), v) in who.into_iter().zip(found) {
            if v > 0 {
                let that = if matches!(
                    h.on,
                    On::Hurt | On::Dies | On::Strikes | On::Wound | On::Block | On::Inherit
                ) && self.all[r].side == self.all[id].side
                {
                    other
                } else {
                    Some(r)
                };
                self.push(id, v, cause, that)
            }
        }
    }
    /// An ability made of data. Returns the number it passes on and whom it touched.
    #[allow(clippy::too_many_arguments)]
    fn perform(
        &mut self,
        q: Task,
        at: usize,
        i: usize,
        parent: i8,
        from: Number,
        a: u32,
        target: Option<Id>,
    ) -> (Number, Option<Id>) {
        let w = q.id;
        let node = self.all[w].unit.unwrap().nodes[i];
        let d = &self.content.abilities[&node.ability];
        let [num, den] = d.worth;
        let mut run = a;
        let mut touched = target.filter(|&t| self.all[t].s.alive);
        let mut targets = vec![];
        let mut lands: Vec<(Id, On, u32)> = vec![];
        let mixed = self.content.law.probe.mixed_events;
        let mut dead = None;
        let mut did = false;
        for act in &d.acts {
            let scaled = match act.verb {
                Verb::Lean => add(run, self.left),
                Verb::Late => add(run, self.content.budget - self.left),
                _ => run,
            };
            let n = ((u64::from(scaled) * u64::from(num)).div_ceil(u64::from(den)))
                .min(u64::from(CAP)) as u32;
            let n = if act.verb == Verb::GiveHalf {
                n.div_ceil(2)
            } else {
                n
            };
            let whom = if act.me { Some(w) } else { touched };
            let verb = if act.verb == Verb::Adapt
                && whom.is_some_and(|t| self.all[t].side != self.all[w].side)
            {
                Verb::Hit
            } else {
                act.verb
            };
            let mut note = |unit: Id, effect: Change, b: &Self| {
                if FULL {
                    targets.push(Effect {
                        unit: b.id(unit),
                        effect,
                    })
                }
            };
            match (verb, act.thing) {
                (Verb::Cover, _) => {
                    let Some(t) = touched.filter(|&t| {
                        t != w && self.all[t].s.alive && self.all[t].side == self.all[w].side
                    }) else { continue };
                    let (from, to) = if act.me { (t, w) } else { (w, t) };
                    self.protection.get_or_insert_with(Default::default).cover(from, to);
                    if FULL {
                        note(from, Change::Cover { cover: self.id(to) }, self);
                    }
                    did = true;
                }
                (Verb::Defer, _) => {
                    let Some(t) = whom.filter(|&t| {
                        self.all[t].s.alive && self.all[t].side == self.all[w].side
                    }) else { continue };
                    let defer = if self.content.law.probe.defer_all { CAP } else { n };
                    self.protection.get_or_insert_with(Default::default).delay(t, defer);
                    note(t, Change::Defer { defer }, self);
                    did |= defer > 0;
                }
                (Verb::Give | Verb::GiveHalf, Some(Thing::Body)) => {
                    let side = self.all[w].side;
                    if mixed {
                        // Same bounded repeat and overflow rule as Summon Treant.
                        let mut created = 0;
                        for _ in 0..from.c.min(7) {
                            let Some(v) = self.summon(side, n, "treant") else { break };
                            note(v, Change::Summon { summon: n, revived: false }, self);
                            lands.push((v, On::Body, n));
                            touched = Some(v);
                            created += 1;
                            did = true;
                        }
                        if created < from.c
                            && let Some((v, p, h)) = self.grow(side, n.div_ceil(2), n, from.c - created)
                        {
                            note(v, Change::Vitality { vitality: h }, self);
                            note(v, Change::Strength { strength: p }, self);
                            lands.push((v, On::Hp, h));
                            lands.push((v, On::Power, p));
                            touched = Some(v);
                            did = true;
                        }
                        continue;
                    }
                    if let Some(v) = self.summon(side, n, "treant") {
                        note(
                            v,
                            Change::Summon {
                                summon: n,
                                revived: false,
                            },
                            self,
                        );
                        lands.push((v, On::Body, n));
                        if self.content.summon_at == SummonAt::Front
                            && self.ears >> On::Lead as u32 & 1 != 0
                        {
                            lands.push((v, On::Lead, self.all[v].s.p));
                        }
                        touched = Some(v);
                        did = true;
                    } else if let Some((v, p, h)) = self.grow(side, n.div_ceil(2), n, 1) {
                        note(v, Change::Vitality { vitality: h }, self);
                        lands.push((v, On::Power, p));
                        touched = Some(v);
                        did = true;
                    }
                }
                (Verb::Take, Some(Thing::Body)) => {
                    let v = self.rows[self.all[w].side]
                        .iter()
                        .filter(|&v| v != w)
                        .min_by_key(|&v| self.all[v].s.hp);
                    if let (Some(v), None) = (v, dead) {
                        run = add(run, self.all[v].s.hp.max(0) as u32);
                        dead = Some(v);
                        did = true;
                    }
                }
                (Verb::Take, thing) => {
                    let Some(t) = whom.filter(|&t| self.all[t].s.alive) else {
                        continue;
                    };
                    let thing = thing.unwrap_or_else(|| {
                        [Thing::Power, Thing::Hp, Thing::Thorns, Thing::Shield]
                            .into_iter()
                            .max_by_key(|&x| self.loose(t, x, false))
                            .unwrap()
                    });
                    let got = n.min(self.loose(t, thing, false));
                    if got > 0 {
                        self.lose(t, thing, got, false);
                        run = add(run, got);
                        note(
                            t,
                            Change::Rob {
                                rob: got,
                                what: Source::Power,
                            },
                            self,
                        );
                        did = true;
                    }
                }
                (Verb::Advance | Verb::Retreat, _) => {
                    let Some(t) = whom.filter(|&t| self.all[t].s.alive) else {
                        continue;
                    };
                    let row = &mut self.rows[self.all[t].side];
                    let Some(old) = row.iter().position(|v| v == t) else {
                        continue;
                    };
                    let new = if act.verb == Verb::Advance {
                        old.saturating_sub(1)
                    } else {
                        (old + 1).min(row.len - 1)
                    };
                    if old != new {
                        row.ids.swap(old, new);
                        let front = row.ids[0];
                        note(t, Change::Shift { rank: new }, self);
                        lands.push((t, On::Shift, self.all[t].s.p));
                        if old == 0 || new == 0 {
                            lands.push((front, On::Lead, self.all[front].s.p));
                        }
                        did = true;
                    }
                }
                (Verb::Hit | Verb::Lean | Verb::Late, _) => {
                    let Some(t) = whom else { continue };
                    let hit = self.hit(Some(w), OriginNode::Index(i), t, Number::cap(n, from.c));
                    note(t, hit, self);
                    did = true;
                }
                (Verb::Give | Verb::GiveHalf | Verb::Adapt, thing) => {
                    let Some(t) = whom.filter(|&t| self.all[t].s.alive) else {
                        continue;
                    };
                    let s = &mut self.all[t].s;
                    // In the mixed pool, respect the upstream repeat just like
                    // the numerical gifts in chain(). Damage already uses c.
                    let n = if mixed { mul(n, from.c) } else { n };
                    let more = |x: &mut u32| {
                        let old = *x;
                        *x = add(old, n);
                        *x - old
                    };
                    let (on, change, landed) = match thing.unwrap_or(Thing::Shield) {
                        Thing::Shield => {
                            (On::Shield, Change::Shield { shield: n }, more(&mut s.sh))
                        }
                        Thing::Power => {
                            (On::Power, Change::Strength { strength: n }, more(&mut s.p))
                        }
                        Thing::Marks => {
                            (On::Marks, Change::Expose { expose: n }, more(&mut s.expose))
                        }
                        Thing::Plague => (
                            On::Plague,
                            Change::Plague { plague: n },
                            more(&mut s.plague),
                        ),
                        Thing::Thorns => (
                            On::Thorns,
                            Change::Thorns { thorns: n },
                            more(&mut s.thorns),
                        ),
                        _ => {
                            let back = (s.max as i32 - s.hp).clamp(0, n as i32);
                            s.hp += back;
                            if back > 0 {
                                lands.push((t, On::Mend, back as u32));
                            }
                            let over = (n - back as u32).min(CAP - s.max.min(CAP));
                            s.max += over;
                            s.hp += over as i32;
                            (On::Hp, Change::Heal { heal: n as i32 }, over)
                        }
                    };
                    note(t, change, self);
                    lands.push((t, on, landed));
                    did = true;
                }
            }
        }
        if did && self.content.law.probe.count_nodes {
            self.out.stats[w].completed_nodes += 1;
        }
        if !did && self.content.law.probe.require {
            run = 0;
        } else if self.content.law.probe.output {
            run = (u64::from(run) * u64::from(num))
                .div_ceil(u64::from(den))
                .min(u64::from(CAP)) as u32;
        }
        let cause = event!(
            self,
            Some(at),
            E::Node {
                unit: self.id(w),
                node: i,
                parent,
                ability: node.ability,
                level: node.level,
                from,
                a: if did { run } else { 0 },
                c: if did { from.c } else { 0 },
                targets,
                sacrifice: dead.map(|v: Id| self.id(v)),
                fizzle: !did
            }
        );
        let before = self.rows;
        if let Some(v) = dead {
            let death = self.die(v, None, cause);
            self.mourn(
                v,
                None,
                self.all[v].s.hp.max(0) as u32,
                death,
                &before,
                Some(w),
            )
        }
        let mut mend = 0;
        for (r, on, n) in lands {
            if self.all[r].s.alive {
                if mixed {
                    let s = self.all[r].side;
                    match on {
                        On::Body => {
                            // summoned() also publishes Body and Lead exactly once.
                            self.summoned(r, n, Some(w), cause);
                            continue;
                        }
                        On::Shield => {
                            self.wake(s, T::Ashield, n, Some(w), cause, Some(r));
                            self.wake(1 - s, T::Eshield, n, None, cause, Some(r))
                        }
                        On::Power => self.wake(s, T::Apower, n, Some(w), cause, Some(r)),
                        // Each Mend is immediately followed by the same gift's
                        // Hp (possibly zero). A native listener hears one gift.
                        On::Mend => mend = n,
                        On::Hp => {
                            self.wake(s, T::Ahp, add(n, mend), Some(w), cause, Some(r));
                            mend = 0;
                        }
                        _ => (),
                    }
                }
                let rows = self.rows;
                self.happens(on, r, Some(w), Some(w), n, cause, &rows)
            }
        }
        (Number::cap(run, from.c), touched)
    }
}

#[cfg(test)]
mod differential {
    use super::*;
    use serde_json::Value;
    fn parse(s: &Value) -> Unit {
        let fields = s.as_array().unwrap();
        Unit {
            id: 1,
            looks: vec!["hero".into()],
            battles: 0,
            p: fields[1].as_u64().unwrap() as u32,
            hp: fields[2].as_u64().unwrap() as u32,
            trigger: serde_json::from_value(fields[3].clone()).unwrap(),
            nodes: fields[4..]
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let (ability, level, parent, dir) = serde_json::from_value(f.clone()).unwrap();
                    Node {
                        key: i as u32,
                        ability,
                        level,
                        parent,
                        dir,
                    }
                })
                .collect(),
        }
    }
    #[test]
    fn prototype_events() {
        let mut lines = include_str!("../tests/prototype.jsonl").lines();
        let mut c = Content::default();
        let (triggers, abilities): (BTreeMap<Trigger, Sides>, BTreeMap<Ability, Sides>) =
            serde_json::from_str(lines.next().unwrap()).unwrap();
        for (t, s) in triggers {
            c.triggers.get_mut(&t).unwrap().sides = s
        }
        for (a, s) in abilities {
            c.abilities.get_mut(&a).unwrap().sides = s
        }
        let mut count = 0;
        for line in lines {
            let (seed, teams, len, x, y): (u32, [Vec<Value>; 2], usize, u32, u32) =
                serde_json::from_str(line).unwrap();
            let teams = teams.map(|team| team.iter().map(parse).collect::<Vec<_>>());
            let out = Battle::<true, true>::play(&c, [&teams[0], &teams[1]], seed);
            let mut events = serde_json::to_value(&out.events).unwrap();
            events.sort_all_objects();
            let bytes = serde_json::to_vec(&events).unwrap();
            let (a, b) = bytes.iter().fold((2166136261u32, 5381u32), |(a, b), &v| {
                (
                    (a ^ v as u32).wrapping_mul(16777619),
                    b.wrapping_mul(33) ^ v as u32,
                )
            });
            if (len, x, y) != (out.events.len(), a, b) {
                if let Some(path) = std::env::var_os("ALCHEMY_DIFF") {
                    std::fs::write(path, bytes).unwrap()
                }
                panic!(
                    "prototype mismatch seed {seed}: expected {len} events, got {}",
                    out.events.len()
                )
            }
            count += 1;
        }
        assert_eq!(count, 2048)
    }
}
