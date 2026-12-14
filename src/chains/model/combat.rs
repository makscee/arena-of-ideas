use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Side {
    pub board: Board,
    pub mana: u32,
    pub charge: u32,
    pub shield: u32,
    pub damage: u32,
    pub blocked: u32,
    pub score: u32,
}
impl Side {
    fn new(board: Board) -> Self {
        Self {
            board,
            mana: 0,
            charge: 0,
            shield: 0,
            damage: 0,
            blocked: 0,
            score: 0,
        }
    }
}
pub type Snapshot = [Side; 2];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Target {
    pub side: usize,
    pub cell: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    pub at: Target,
    pub id: Id,
    pub value: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Effect {
    Mana(u32),
    Charge(u32),
    Shield(u32),
    Damage(u32),
    SpendMana(u32),
    Curse(u32),
    MissingMana(u32),
    MissingCharge(u32),
    SpendCharge(u32),
    SpendShield(u32),
    StealMana(u32),
    BreakShield(u32),
    Grow(u32),
    Temporary(u32),
    Expire(u32),
    SetValue(u32),
    CopyValue(u32),
    Double,
    NotLast,
    NoTarget,
    NotFirst,
    Block(u32),
    Score(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Event {
    pub source: Option<Source>,
    /// Log owner. Global effects belong to the side receiving the bonus.
    pub side: usize,
    /// Card affected or copied, or the actor that triggered an aura.
    /// Pool interactions are independent of whether the other side fired.
    pub target: Option<Target>,
    pub effect: Effect,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Tick {
    pub chain: usize,
    pub actors: [Option<usize>; 2],
    pub next: [Option<usize>; 2],
    pub before: Snapshot,
    pub after: Snapshot,
    pub events: Vec<Event>,
}
impl Tick {
    pub fn settlement(&self) -> bool {
        self.actors == [None; 2]
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Timeline {
    /// Original pre-fight boards, before Squire and Abundance.
    pub initial: Snapshot,
    pub opening: Vec<Event>,
    pub start: Snapshot,
    pub auras: Vec<Source>,
    pub ticks: Vec<Tick>,
}
impl Timeline {
    pub fn end(&self) -> Snapshot {
        self.ticks.last().map_or(self.start, |t| t.after)
    }
    pub fn at(&self, cursor: usize) -> Snapshot {
        if cursor == 0 {
            self.start
        } else {
            self.ticks[cursor - 1].after
        }
    }
}

use Effect as E;
use Id::*;

impl Source {
    fn event(self, effect: Effect, target: Option<Target>) -> Event {
        Event {
            source: Some(self),
            side: if self.id.global() {
                target.map_or(self.at.side, |t| t.side)
            } else {
                self.at.side
            },
            target,
            effect,
        }
    }
}

impl Event {
    /// Actual pool affected, even when the other side has run out of actors.
    pub fn pool_target(&self) -> Option<usize> {
        match self.effect {
            E::StealMana(_) | E::BreakShield(_) => Some(1 - self.side),
            E::Mana(_)
            | E::Charge(_)
            | E::Shield(_)
            | E::SpendMana(_)
            | E::SpendCharge(_)
            | E::SpendShield(_)
            | E::Damage(_)
            | E::Score(_)
            | E::Block(_) => Some(self.side),
            _ => None,
        }
    }
}

impl Id {
    pub fn global(self) -> bool {
        matches!(self, Axis | Overheat | Abundance | Eclipse)
    }
    pub fn aura(self) -> bool {
        matches!(self, Weaver | Echo | Pact | Tribute | SunMirror)
    }
}

fn open(boards: [Board; 2]) -> Option<Timeline> {
    let initial = boards.map(Side::new);
    let mut start = initial;
    let mut opening = vec![];
    let mut auras = vec![];
    for (side, b) in boards.iter().enumerate() {
        for (cell, &card) in b.iter().enumerate() {
            let Some(card) = card else { continue };
            let at = Target { side, cell };
            let mut value = card.value;
            if card.has(Squire) {
                let src = Source {
                    at,
                    id: Squire,
                    value,
                };
                if let Some(above) = cell.checked_sub(4).and_then(|i| b[i]) {
                    value = above.value;
                    start[side].board[cell].as_mut()?.value = value;
                    opening.push(src.event(
                        E::CopyValue(value),
                        Some(Target {
                            side,
                            cell: cell - 4,
                        }),
                    ));
                } else {
                    opening.push(src.event(E::NoTarget, None));
                }
            }
            for id in card.lines().filter(|id| id.aura() || id.global()) {
                auras.push(Source { at, id, value });
            }
        }
    }
    // Read every Abundance before modifying any of its sources.
    for &src in auras.iter().filter(|s| s.id == Abundance) {
        for (side, s) in start.iter_mut().enumerate() {
            for (cell, c) in s.board.iter_mut().enumerate() {
                if let Some(c) = c {
                    c.value = c.value.checked_add(src.value)?;
                    opening.push(src.event(E::Grow(src.value), Some(Target { side, cell })));
                }
            }
        }
    }
    Some(Timeline {
        initial,
        opening,
        start,
        auras,
        ticks: vec![],
    })
}

#[derive(Default)]
struct Route {
    queue: VecDeque<(usize, Direction)>,
    queued: [bool; 12],
    visits: usize,
    temp: [u32; 12],
    doubles: [u8; 12],
}
impl Route {
    fn add(&mut self, b: &Board, i: usize, d: Direction) {
        if b[i].is_some() && !self.queued[i] {
            self.queued[i] = true;
            self.queue.push_back((i, d));
        }
    }
    fn value(&self, b: &Board, i: usize) -> Option<u32> {
        b[i]?
            .value
            .checked_mul(1u32.checked_shl(self.doubles[i].into())?)
    }
    /// Reserve on enqueue so that converging branches keep the first incoming direction.
    fn pop(&mut self, b: &Board, axis: bool) -> Option<Option<usize>> {
        let Some((i, incoming)) = self.queue.pop_front() else {
            return Some(None);
        };
        let c = b[i]?;
        let straight = c.has(Fork) || (axis && self.visits == 0);
        for d in std::iter::once(c.dir).chain(straight.then_some(incoming)) {
            let mut pos = i;
            while let Some(j) = d.step(pos) {
                if b[j].is_some() || !c.has(Bridge) {
                    self.add(b, j, d);
                    break;
                }
                pos = j;
            }
        }
        if c.has(Roots) {
            let v = self.value(b, i)?;
            for d in Direction::ALL {
                if let Some(j) = d.step(i)
                    && b[j].is_some_and(|t| t.value < v)
                {
                    self.add(b, j, d);
                }
            }
        }
        self.visits += 1;
        if self.visits > b.len() {
            return None;
        }
        Some(Some(i))
    }
}
fn neighbors(i: usize) -> impl Iterator<Item = usize> {
    Direction::ALL.into_iter().filter_map(move |d| d.step(i))
}

fn add(pool: &mut u32, amount: u32) -> Option<()> {
    *pool = pool.checked_add(amount)?;
    Some(())
}
fn fixed(auras: &[Source], side: usize, id: Id) -> Option<Source> {
    auras
        .iter()
        .copied()
        .find(|a| a.id == id && (id.global() || a.at.side == side))
}
fn gain(
    s: &mut Side,
    auras: &[Source],
    events: &mut Vec<Event>,
    src: Source,
    amount: u32,
    target: Option<Target>,
) -> Option<()> {
    add(&mut s.charge, amount)?;
    events.push(src.event(E::Charge(amount), target));
    if let Some(heat) = fixed(auras, src.at.side, Overheat) {
        add(&mut s.charge, amount)?;
        events.push(heat.event(E::Charge(amount), Some(src.at)));
    }
    Some(())
}

struct Activation<'a> {
    s: &'a mut Side,
    route: &'a mut Route,
    auras: &'a [Source],
    events: &'a mut Vec<Event>,
    at: Target,
    next: Option<usize>,
}
impl Activation<'_> {
    fn target(&self, cell: usize) -> Target {
        Target { cell, ..self.at }
    }
    fn hit(&mut self, src: Source, n: u32) -> Option<()> {
        add(&mut self.s.damage, n)?;
        self.events.push(src.event(E::Damage(n), None));
        Some(())
    }
    fn shield(&mut self, src: Source, n: u32) -> Option<()> {
        add(&mut self.s.shield, n)?;
        self.events.push(src.event(E::Shield(n), None));
        if let Some(pact) = fixed(self.auras, self.at.side, Pact) {
            add(&mut self.s.mana, n)?;
            self.events.push(pact.event(E::Mana(n), Some(self.at)));
        }
        Some(())
    }
    fn mana(&mut self, src: Source, n: u32) -> Option<bool> {
        if self.s.mana < n {
            self.events.push(src.event(E::MissingMana(n), None));
            return Some(false);
        }
        self.s.mana -= n;
        self.events.push(src.event(E::SpendMana(n), None));
        for &weaver in self
            .auras
            .iter()
            .filter(|a| a.id == Weaver && a.at.side == self.at.side)
        {
            gain(
                self.s,
                self.auras,
                self.events,
                weaver,
                n.checked_mul(weaver.value)?,
                Some(self.at),
            )?;
        }
        Some(true)
    }
    fn burn(&mut self, src: Source, n: u32) -> Option<bool> {
        if self.s.charge < n {
            self.events.push(src.event(E::MissingCharge(n), None));
            return Some(false);
        }
        self.s.charge -= n;
        self.events.push(src.event(E::SpendCharge(n), None));
        if let Some(echo) = fixed(self.auras, self.at.side, Echo) {
            // A refund is not a gain, so Overheat never doubles it.
            add(&mut self.s.charge, n / 2)?;
            self.events
                .push(echo.event(E::Charge(n / 2), Some(self.at)));
        }
        Some(true)
    }
    fn buff(&mut self, src: Source, j: usize) -> Option<()> {
        add(&mut self.s.board[j].as_mut()?.value, src.value)?;
        add(&mut self.route.temp[j], src.value)?;
        self.events
            .push(src.event(E::Temporary(src.value), Some(self.target(j))));
        Some(())
    }
    fn fire(&mut self, hostile: &mut Vec<Source>) -> Option<()> {
        let at = self.at;
        let i = at.cell;
        let c = self.s.board[i]?;
        let v = self.route.value(&self.s.board, i)?;
        let prior = (self.route.visits - 1) as u32;
        for id in c.lines() {
            let src = Source { at, id, value: v };
            match id {
                Spark => self.hit(src, v)?,
                Dynamo => gain(self.s, self.auras, self.events, src, v, None)?,
                Discharge => {
                    let x = self.s.charge;
                    self.burn(src, x)?;
                    self.hit(src, x)?;
                }
                Guardian => self.shield(src, v)?,
                Wildfire => self.hit(src, v.checked_mul(prior.div_ceil(2))?)?,
                Well => {
                    add(&mut self.s.mana, v)?;
                    self.events.push(src.event(E::Mana(v), None));
                }
                Bolt => {
                    let x = self.s.mana.div_ceil(2).max(1);
                    if self.mana(src, x)? {
                        self.hit(src, x.checked_add(v)?)?;
                    }
                }
                Monument | Oak | Hollow => {
                    let n = neighbors(i)
                        .filter(|&j| self.s.board[j].is_some() == (id == Monument))
                        .count() as u32;
                    if id == Hollow {
                        self.hit(src, v.checked_mul(1 + n)?)?;
                    } else {
                        self.shield(src, v.checked_mul(n)?)?;
                    }
                }
                Ember => {
                    self.hit(src, v)?;
                    add(&mut self.s.board[i].as_mut()?.value, 1)?;
                    self.events.push(src.event(E::Grow(1), Some(at)));
                }
                Vine | Overdrive => {
                    let Some(j) = self.next else {
                        self.events.push(src.event(E::NoTarget, None));
                        continue;
                    };
                    if id == Vine {
                        self.buff(src, j)?;
                    } else if self.mana(src, 2)? {
                        self.route.doubles[j] += 1;
                        self.events.push(src.event(E::Double, Some(self.target(j))));
                    }
                }
                Banner => {
                    let mut found = false;
                    for j in neighbors(i) {
                        if self.s.board[j].is_some() {
                            self.buff(src, j)?;
                            found = true;
                        }
                    }
                    if !found {
                        self.events.push(src.event(E::NoTarget, None));
                    }
                }
                Barrier => {
                    if self.mana(src, 3)? {
                        self.shield(src, v.checked_mul(2)?)?;
                    }
                }
                Nova => {
                    if self.burn(src, v)? {
                        self.hit(src, v.checked_mul(2)?)?;
                    }
                }
                Scout if prior == 0 => {
                    self.hit(src, v)?;
                    add(&mut self.s.mana, 1)?;
                    self.events.push(src.event(E::Mana(1), None));
                }
                Scout => self.events.push(src.event(E::NotFirst, None)),
                Flint => {
                    self.hit(src, 1)?;
                    gain(self.s, self.auras, self.events, src, v, None)?;
                }
                Reckless => {
                    let x = std::mem::take(&mut self.s.shield);
                    self.events.push(src.event(E::SpendShield(x), None));
                    self.hit(src, x.checked_add(v)?)?;
                }
                Thief | Breaker => {
                    self.hit(src, v)?;
                    hostile.push(src);
                }
                Equalizer => {
                    for j in (i % 4..12).step_by(4) {
                        if let Some(t) = &mut self.s.board[j] {
                            t.value = v;
                            self.route.temp[j] = 0;
                            self.events
                                .push(src.event(E::SetValue(v), Some(self.target(j))));
                        }
                    }
                }
                Capacitor => gain(
                    self.s,
                    self.auras,
                    self.events,
                    src,
                    v.min(self.s.charge),
                    None,
                )?,
                Finale if self.next.is_none() => self.hit(src, v.checked_mul(2)?)?,
                Finale => self.events.push(src.event(E::NotLast, None)),
                Shunt => {
                    let x = v.min(self.s.charge);
                    self.burn(src, x)?;
                    self.shield(src, x.checked_mul(2)?)?;
                }
                Storm => {
                    let x = self.s.mana;
                    self.mana(src, x)?;
                    self.hit(src, x.checked_mul(2)?)?;
                }
                // Shop, routing, simultaneous curses and passive sources have dedicated phases.
                Blacksmith | Seed | Orchard | Sculptor | Curse | Teacher | SunMirror | Fork
                | Bridge | Squire | Investor | Parasite | Weaver | Alchemist | Overheat | Pact
                | Echo | Roots | Tribute | Abundance | Eclipse | Axis => {}
            }
        }
        for &a in self.auras.iter().filter(|a| a.id == Eclipse) {
            add(&mut self.s.board[i].as_mut()?.value, a.value)?;
            self.events.push(a.event(E::Grow(a.value), Some(at)));
        }
        if let Some(a) = fixed(self.auras, at.side, Tribute) {
            gain(self.s, self.auras, self.events, a, 1, Some(at))?;
        }
        Some(())
    }
}

// Both steals draw from the post-local pools. Credit only after *all*
// withdrawals, including two copies on the same actor, have resolved.
fn hostile_effects(
    state: &mut Snapshot,
    hostile: Vec<Source>,
    events: &mut Vec<Event>,
) -> Option<()> {
    let mut stolen = [0; 2];
    for src in hostile {
        let p = src.at.side;
        let victim = &mut state[1 - p];
        let effect = if src.id == Thief {
            let n = src.value.min(victim.mana);
            victim.mana -= n;
            add(&mut stolen[p], n)?;
            E::StealMana(n)
        } else {
            let n = src.value.min(victim.shield);
            victim.shield -= n;
            E::BreakShield(n)
        };
        // These target the opposing pool even when there is no opposing actor.
        events.push(src.event(effect, None));
    }
    for (s, n) in state.iter_mut().zip(stolen) {
        add(&mut s.mana, n)?;
    }
    Some(())
}

fn settle(
    state: &mut Snapshot,
    routes: &[Route; 2],
    auras: &[Source],
    events: &mut Vec<Event>,
) -> Option<()> {
    for p in 0..2 {
        for (i, n) in routes[p].temp.into_iter().enumerate() {
            if n == 0 {
                continue;
            }
            let card = state[p].board[i].as_mut()?;
            let loss = card.value.min(n);
            card.value -= loss;
            events.push(Event {
                source: None,
                side: p,
                target: Some(Target { side: p, cell: i }),
                effect: E::Expire(loss),
            });
        }
        let other = 1 - p;
        let damage = std::mem::take(&mut state[p].damage);
        let block = damage.min(state[other].shield);
        state[other].shield -= block;
        add(&mut state[other].blocked, block)?;
        add(&mut state[p].score, damage - block)?;
        for (side, effect) in [(other, E::Block(block)), (p, E::Score(damage - block))] {
            events.push(Event {
                source: None,
                side,
                target: None,
                effect,
            });
        }
        if block > 0
            && let Some(src) = fixed(auras, other, SunMirror)
        {
            gain(&mut state[other], auras, events, src, block, None)?;
        }
    }
    Some(())
}

pub fn duel(boards: [Board; 2], round: u8) -> Timeline {
    try_duel(boards, round).expect("invalid round or combat counter overflow")
}

pub fn try_duel(boards: [Board; 2], round: u8) -> Option<Timeline> {
    if !(1..=8).contains(&round) {
        return None;
    }
    let mut result = open(boards)?;
    let mut state = result.start;
    let axis = fixed(&result.auras, 0, Axis).is_some();
    for (k, &(entry, dir)) in ENTRIES.iter().take(entry_count(round)).enumerate() {
        let mut routes = [Route::default(), Route::default()];
        for p in 0..2 {
            routes[p].add(&state[p].board, entry, dir);
        }
        let mut auras = result.auras.clone();
        for a in &mut auras {
            a.value = state[a.at.side].board[a.at.cell]?.value;
        }
        loop {
            let before = state;
            let mut events = vec![];
            let actors = [
                routes[0].pop(&state[0].board, axis)?,
                routes[1].pop(&state[1].board, axis)?,
            ];
            let next = routes.each_ref().map(|r| r.queue.front().map(|x| x.0));
            if actors == [None; 2] {
                settle(&mut state, &routes, &auras, &mut events)?;
            } else {
                // Both routes and outgoing curses read the same pre-tick boards.
                for (p, &cell) in actors.iter().enumerate() {
                    let Some(cell) = cell else { continue };
                    let card = before[p].board[cell]?;
                    for id in card.lines().filter(|id| *id == Curse) {
                        let value = routes[p].value(&before[p].board, cell)?;
                        let src = Source {
                            at: Target { side: p, cell },
                            id,
                            value,
                        };
                        let target = actors[1 - p].map(|cell| Target { side: 1 - p, cell });
                        let effect = if let Some(t) = target {
                            let victim = state[t.side].board[t.cell].as_mut()?;
                            let loss = victim.value.min(value);
                            victim.value -= loss;
                            E::Curse(loss)
                        } else {
                            E::NoTarget
                        };
                        events.push(src.event(effect, target));
                    }
                }
                let mut hostile = vec![];
                for (side, &actor) in actors.iter().enumerate() {
                    if let Some(cell) = actor {
                        Activation {
                            s: &mut state[side],
                            route: &mut routes[side],
                            auras: &auras,
                            events: &mut events,
                            at: Target { side, cell },
                            next: next[side],
                        }
                        .fire(&mut hostile)?;
                    }
                }
                hostile_effects(&mut state, hostile, &mut events)?;
            }
            result.ticks.push(Tick {
                chain: k + 1,
                actors,
                next,
                before,
                after: state,
                events,
            });
            if actors == [None; 2] {
                break;
            }
        }
    }
    Some(result)
}
