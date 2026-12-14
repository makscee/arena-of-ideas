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
    NoTarget,
    NotFirst,
    Block(u32),
    Score(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Event {
    pub source: Option<Source>,
    pub side: usize,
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

struct Route {
    queue: VecDeque<(usize, Direction)>,
    queued: [bool; 12],
    visits: usize,
}
impl Route {
    fn new(board: &Board, entry: (usize, Direction)) -> Self {
        let mut r = Self {
            queue: VecDeque::new(),
            queued: [false; 12],
            visits: 0,
        };
        r.add(board, entry);
        r
    }
    fn add(&mut self, board: &Board, (i, d): (usize, Direction)) {
        if board[i].is_some() && !self.queued[i] {
            self.queued[i] = true;
            self.queue.push_back((i, d));
        }
    }
    fn pop(&mut self, board: &Board) -> Option<usize> {
        let (i, incoming) = self.queue.pop_front()?;
        let c = board[i].unwrap();
        // Reserve at enqueue time. Converging branches retain the first direction.
        for d in
            std::iter::once(c.dir).chain(c.lines().any(|id| id == Id::Fork).then_some(incoming))
        {
            if let Some(j) = d.step(i) {
                self.add(board, (j, d))
            }
        }
        self.visits += 1;
        Some(i)
    }
}

fn fire(s: &mut Side, at: Target, first: bool, auras: &[Source], events: &mut Vec<Event>) {
    let c = s.board[at.cell].unwrap();
    let v = c.value;
    let side = at.side;
    for id in c.lines() {
        let source = Some(Source { at, id, value: v });
        let mut emit = |effect| {
            events.push(Event {
                source,
                side,
                target: None,
                effect,
            })
        };
        match id {
            Id::Well => {
                s.mana += v;
                emit(Effect::Mana(v));
            }
            Id::Dynamo => {
                s.charge += v;
                emit(Effect::Charge(v));
            }
            Id::Scout if first => {
                s.damage += v;
                emit(Effect::Damage(v));
                s.mana += 1;
                emit(Effect::Mana(1));
            }
            Id::Scout => emit(Effect::NotFirst),
            Id::Barrier | Id::Bolt => {
                let cost = if id == Id::Barrier {
                    3
                } else {
                    s.mana.div_ceil(2).max(1)
                };
                if cost > s.mana {
                    emit(Effect::MissingMana(cost));
                    continue;
                }
                s.mana -= cost;
                emit(Effect::SpendMana(cost));
                for &aura in auras
                    .iter()
                    .filter(|a| a.at.side == side && a.id == Id::Weaver)
                {
                    let gain = cost * aura.value;
                    s.charge += gain;
                    events.push(Event {
                        source: Some(aura),
                        side,
                        target: Some(at),
                        effect: Effect::Charge(gain),
                    });
                }
                let effect = if id == Id::Bolt {
                    s.damage += cost + v;
                    Effect::Damage(cost + v)
                } else {
                    s.shield += 2 * v;
                    Effect::Shield(2 * v)
                };
                events.push(Event {
                    source,
                    side,
                    target: None,
                    effect,
                });
            }
            _ => {} // Sell, route, aura and simultaneous effects run in their own phases.
        }
    }
}

pub fn duel(boards: [Board; 2], round: u8) -> Timeline {
    let mut state = boards.map(Side::new);
    let mut result = Timeline {
        start: state,
        auras: vec![],
        ticks: vec![],
    };
    for (side, b) in boards.iter().enumerate() {
        for (cell, c) in b.iter().enumerate() {
            if let Some(c) = c {
                for id in c.lines().filter(|id| *id == Id::Weaver) {
                    result.auras.push(Source {
                        at: Target { side, cell },
                        id,
                        value: c.value,
                    });
                }
            }
        }
    }
    for (k, &entry) in ENTRIES.iter().take(entry_count(round)).enumerate() {
        let mut routes = boards.each_ref().map(|b| Route::new(b, entry));
        let mut auras = result.auras.clone();
        for a in &mut auras {
            a.value = state[a.at.side].board[a.at.cell].unwrap().value;
        }
        loop {
            let actors = std::array::from_fn(|p| routes[p].pop(&state[p].board));
            let next = routes.each_ref().map(|r| r.queue.front().map(|x| x.0));
            let before = state;
            let mut events = vec![];
            if actors == [None; 2] {
                for p in 0..2 {
                    let block = state[p].damage.min(state[1 - p].shield);
                    state[1 - p].shield -= block;
                    state[1 - p].blocked += block;
                    let score = state[p].damage - block;
                    state[p].score += score;
                    state[p].damage = 0;
                    for (side, effect) in [(1 - p, Effect::Block(block)), (p, Effect::Score(score))]
                    {
                        events.push(Event {
                            source: None,
                            side,
                            target: None,
                            effect,
                        });
                    }
                }
            } else {
                // Both outgoing amounts and actual targets come from the same pre-tick pair.
                for (p, &cell) in actors.iter().enumerate() {
                    let Some(cell) = cell else { continue };
                    let c = before[p].board[cell].unwrap();
                    for id in c.lines().filter(|id| *id == Id::Curse) {
                        let target = actors[1 - p].map(|cell| Target { side: 1 - p, cell });
                        let effect = if let Some(t) = target {
                            let victim = state[t.side].board[t.cell].as_mut().unwrap();
                            let loss = victim.value.min(c.value);
                            victim.value -= loss;
                            Effect::Curse(loss)
                        } else {
                            Effect::NoTarget
                        };
                        events.push(Event {
                            source: Some(Source {
                                at: Target { side: p, cell },
                                id,
                                value: c.value,
                            }),
                            side: p,
                            target,
                            effect,
                        });
                    }
                }
                for (side, &actor) in actors.iter().enumerate() {
                    if let Some(cell) = actor {
                        fire(
                            &mut state[side],
                            Target { side, cell },
                            routes[side].visits == 1,
                            &auras,
                            &mut events,
                        );
                    }
                }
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
    result
}
