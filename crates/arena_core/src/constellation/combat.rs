//! Isolated constellation battle. Pass completed graphs in front-to-back order.
//! Node IDs are looked up in the graph of Event.source (even for delayed effects
//! or a dead caster). Detail.actor identifies the actual attacker, if any.
//! One seekable beat and one formation per wave, in matching order.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Fighter {
    pub graph: Graph,
    pub power: u16,
    pub hp: u16,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Battle {
    pub id: ReplayId,
    pub seed: u64,
    pub teams: [Vec<Fighter>; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Strike,
    Activate,
    Prevent,
    Grant,
    Hit,
    Heal,
    Steal,
    Death,
    Sacrifice,
    Treant,
    Skeleton,
    Revive,
    Swap,
    Displaced,
    Plague,
    Fatigue,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Detail {
    pub kind: Kind,
    pub actor: Option<SourceId>,
    /// HP actually removed in hit order, excluding overkill. Event.hp_delta
    /// keeps the full post-Shield damage for contact and replay.
    #[serde(default)]
    pub hp_lost: u16,
    /// Applications created by this event (including transferred token branches).
    pub granted: Vec<StatusId>,
    /// Application firing this branch, even when it creates a new application.
    pub application: Option<StatusId>,
    /// A shared death has a single event and can have several causes.
    pub contributors: Vec<EventId>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub turn: u16,
    /// Includes fallen units until gaps close. HP zero denotes a vacancy.
    pub lines: [Vec<SourceId>; 2],
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub replay: Replay,
    pub frames: Vec<Frame>,
    pub details: BTreeMap<EventId, Detail>,
    /// Index into Battle.teams, or None for a draw.
    pub winner: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidFighter(SourceId),
    DuplicateOwner(SourceId),
    LimitExceeded,
}

mod damage;
mod effects;
mod reactions;
#[cfg(test)]
mod tests;

use crate::rng::Rng;
use Direction::*;
use SourceId as Id;

#[derive(Clone)]
struct Body {
    // Relative order for delayed effects of casters no longer in the line.
    birth: usize,
    side: usize,
    hp: u16,
    max: u16,
    power: u16,
    returned: bool,
}

#[derive(Clone)]
enum Delayed {
    Plague(Link),
    Feast(Link),
}

#[derive(Clone)]
struct Mark {
    view: Status,
    turn: u16,
    // Ticks and thefts can continue a grant from an earlier turn.
    delayed: Option<Delayed>,
    // A Plague application carried by a Skeleton only retains strike/death.
    skeleton: bool,
}

#[derive(Clone, Default)]
struct Field {
    bodies: BTreeMap<Id, Body>,
    lines: [Vec<Id>; 2],
    marks: Vec<Mark>,
}

impl Field {
    fn alive(&self, id: Id) -> bool {
        self.bodies[&id].hp > 0
    }
    fn side(&self, id: Id) -> usize {
        self.bodies[&id].side
    }
    fn living(&self, side: usize) -> Vec<Id> {
        self.lines[side]
            .iter()
            .copied()
            .filter(|&id| self.alive(id))
            .collect()
    }
    fn neighbors(&self, target: Id) -> Vec<Id> {
        let line = &self.lines[self.side(target)];
        let i = line.iter().position(|&id| id == target).unwrap();
        line[..i]
            .iter()
            .rev()
            .find(|&&id| self.alive(id))
            .into_iter()
            .chain(line[i + 1..].iter().find(|&&id| self.alive(id)))
            .copied()
            .collect()
    }
}

type Path = BTreeSet<Id>;

#[derive(Clone)]
struct Link {
    owner: Id,
    node: Option<NodeId>,
    cause: Option<EventId>,
    via: Option<StatusId>,
    path: Path,
}

impl Link {
    fn new(owner: Id) -> Self {
        Self {
            owner,
            node: None,
            cause: None,
            via: None,
            path: Path::new(),
        }
    }
    fn after(&self, event: EventId) -> Self {
        Self {
            cause: Some(event),
            ..self.clone()
        }
    }
    fn through(&self, s: &Status) -> Self {
        Self {
            owner: s.source,
            node: Some(s.root),
            via: Some(s.id),
            ..self.clone()
        }
    }
}

#[derive(Clone)]
enum Action {
    Trigger(Vec<(Direction, Id)>),
    Cast,
    Hit(Kind, Option<Id>, u16),
    Raise(Vec<Status>),
}

#[derive(Clone)]
struct Work {
    link: Link,
    target: Id,
    action: Action,
}

#[derive(Default)]
struct Wave {
    // Marks are appended during a wave, then pruned at settlement. Cache
    // positions only for this wave, keeping grants out until the next one.
    active: BTreeMap<(Id, &'static str), std::collections::VecDeque<usize>>,
    events: Vec<Event>,
    next: Vec<Work>,
    // Damage and healing are combined before clamping or testing survival.
    delta: BTreeMap<Id, i64>,
    // Same-wave damage cannot open up more room for healing.
    missing_hp: BTreeMap<Id, u16>,
    // Only these queued outputs require HP loss. Contact is unconditional.
    loss_required: BTreeMap<usize, EventId>,
    wounds: BTreeMap<Id, Vec<Link>>,
    sacrifices: BTreeSet<Id>,
    replacements: BTreeSet<Id>,
    // One move event per changed slot, comparing the two formations.
    movement: [Vec<Link>; 2],
}

#[derive(Default)]
struct BodyOrigin {
    path: Path,
    // Each new life can receive a follow-up fatigue hit once.
    arrival: Option<EventId>,
}

struct Arena {
    field: Field,
    report: Report,
    wave: Wave,
    turn: u16,
    replay_bytes: u64,
    next_unit: u32,
    next_status: u32,
    rng: [Rng; 2],
    sides: [usize; 2],
    // Kept until gap closure, even across intervening reaction waves.
    fallen: BTreeMap<Id, Link>,
    // A blast and its victim can come from different branches of one
    // resolution. Keep both origins per instance, never per caster.
    body_origins: BTreeMap<Id, BodyOrigin>,
    bombs: BTreeMap<StatusId, Path>,
}

const MAX_WAVES: usize = 256;
// Stop a runaway reaction independently of the size of prior turns.
// Long finite fights are bounded by retained history across all turns.
const MAX_RESOLUTION_EVENTS: usize = 100_000;
const REPLAY_BUDGET: u64 = 64 * 1024 * 1024;

/// Run an isolated match. No opening casts. Limits report failure, never a winner.
pub fn simulate(input: Battle) -> Result<Report, Error> {
    let mut arena = Arena::new(input)?;
    for turn in 1..=256 {
        arena.turn = turn;
        if arena.finished() {
            return Ok(arena.report);
        }
        arena.strike()?;
        let ticks = arena.ticks();
        arena.drain("plague", ticks)?;
        if turn > 20 && !arena.finished() {
            let hits = arena
                .field
                .lines
                .iter()
                .flatten()
                .map(|&target| Work {
                    link: Link::new(target),
                    target,
                    action: Action::Hit(Kind::Fatigue, None, (turn - 20).pow(2)),
                })
                .collect();
            arena.drain("fatigue", hits)?;
        }
    }
    if arena.finished() {
        Ok(arena.report)
    } else {
        Err(Error::LimitExceeded)
    }
}

// Identify the same lineup in either seat, even after Record reassigns
// every owner and node ID. A parent is its position in the ordered graph.
fn side_order(teams: &[Vec<Fighter>; 2]) -> [usize; 2] {
    let [a, b] = teams;
    let mut order = a.len().cmp(&b.len());
    for (x, y) in a.iter().zip(b) {
        order = order.then_with(|| (x.power, x.hp).cmp(&(y.power, y.hp)));
        if !order.is_eq() {
            break;
        }
        fn nodes(g: &Graph) -> impl Iterator<Item = impl Ord + '_> {
            g.nodes.iter().map(|n| {
                let parent = n
                    .parent
                    .map(|(id, d)| (g.nodes.iter().position(|p| p.id == id), d as u8));
                (n.key.as_str(), n.amount, parent)
            })
        }
        order = nodes(&x.graph).cmp(nodes(&y.graph));
        if !order.is_eq() {
            break;
        }
    }
    // Exact mirrors have no distinct team identity. Keep their event
    // presentation stable when a fixed-ID battle is viewed from the back.
    if order
        .then_with(|| {
            a.first()
                .map(|u| u.graph.owner)
                .cmp(&b.first().map(|u| u.graph.owner))
        })
        .is_gt()
    {
        [1, 0]
    } else {
        [0, 1]
    }
}

impl Replay {
    fn status_key(&self, status: &Status) -> &str {
        let graph = self
            .graphs
            .iter()
            .find(|g| g.owner == status.source)
            .unwrap();
        &graph
            .nodes
            .iter()
            .find(|n| n.id == status.root)
            .unwrap()
            .key
    }
}

impl Arena {
    fn new(input: Battle) -> Result<Self, Error> {
        let Battle { id, seed, teams } = input;
        let sides = side_order(&teams);
        let mut field = Field::default();
        let mut graphs = vec![];
        for (side, team) in teams.into_iter().enumerate() {
            for Fighter { graph, power, hp } in team {
                let owner = graph.owner;
                if hp == 0 || !valid(&graph) {
                    return Err(Error::InvalidFighter(owner));
                }
                let unit = Body {
                    birth: field.lines[side].len(),
                    side,
                    hp,
                    max: hp,
                    power,
                    returned: false,
                };
                if field.bodies.insert(owner, unit).is_some() {
                    return Err(Error::DuplicateOwner(owner));
                }
                field.lines[side].push(owner);
                graphs.push(graph);
            }
        }
        graphs.sort_by_key(|g| g.owner);
        let next_unit = graphs.last().map_or(0, |g| g.owner.0);
        let replay = Replay {
            id,
            seed,
            graphs,
            beats: vec![],
        };
        Ok(Self {
            field,
            report: Report {
                replay,
                frames: vec![],
                details: BTreeMap::new(),
                winner: None,
            },
            turn: 0,
            replay_bytes: 0,
            wave: Wave::default(),
            next_unit,
            next_status: 0,
            rng: [Rng::new(seed); 2],
            sides,
            fallen: BTreeMap::new(),
            body_origins: BTreeMap::new(),
            bombs: BTreeMap::new(),
        })
    }

    fn strike(&mut self) -> Result<(), Error> {
        let [a, b] = self.field.lines.each_ref().map(|line| line[0]);
        let strikes = [(a, b), (b, a)].map(|(actor, target)| Work {
            link: Link::new(actor),
            target,
            action: Action::Hit(Kind::Strike, Some(actor), self.field.bodies[&actor].power),
        });
        self.drain("strike", strikes.into())
    }

    fn finished(&mut self) -> bool {
        let [a, b] = self.field.lines.each_ref().map(Vec::is_empty);
        self.report.winner = match (a, b) {
            (false, true) => Some(0),
            (true, false) => Some(1),
            _ => None,
        };
        a || b
    }

    fn graph(&self, id: Id) -> Option<&Graph> {
        self.report.replay.graphs.iter().find(|g| g.owner == id)
    }
    fn node(&self, link: &Link) -> &Node {
        self.graph(link.owner)
            .unwrap()
            .nodes
            .iter()
            .find(|n| Some(n.id) == link.node)
            .unwrap()
    }

    fn record(
        &mut self,
        link: &Link,
        kind: Kind,
        actor: Option<Id>,
        target: Id,
        delta: i32,
    ) -> EventId {
        let id = EventId(self.report.details.len() as u32 + 1);
        self.report.details.insert(
            id,
            Detail {
                kind,
                actor,
                hp_lost: (-delta).clamp(0, u16::MAX.into()) as u16,
                granted: vec![],
                application: link.via,
                contributors: vec![],
            },
        );
        self.wave.events.push(Event {
            id,
            cause: link.cause,
            source: link.owner,
            target,
            node: link.node,
            hp_delta: delta.clamp(i16::MIN.into(), i16::MAX.into()) as i16,
            consumed: vec![],
        });
        *self.wave.delta.entry(target).or_default() += i64::from(delta);
        id
    }

    fn snapshot(&mut self, key: &str) -> Result<(), Error> {
        if self.wave.events.is_empty() {
            return Ok(());
        }
        let (statuses, status_bytes) = Statuses::snapshot(
            &self.field.marks,
            |m| &m.view,
            self.report.replay.beats.last().map(|b| &b.statuses),
        );
        // Fixed estimates for a beat + frame, HP and formation, event +
        // indexed detail, and variable-length payloads. Never use native
        // pointer widths, allocation capacities or reference counts here.
        self.replay_bytes += 192
            + status_bytes
            + 8 * self.field.bodies.len() as u64
            + 4 * self
                .field
                .lines
                .iter()
                .map(|line| line.len() as u64)
                .sum::<u64>();
        for event in &self.wave.events {
            let detail = &self.report.details[&event.id];
            self.replay_bytes += 224
                + 16 * event.consumed.len() as u64
                + 4 * (detail.granted.len() + detail.contributors.len()) as u64;
        }
        if self.replay_bytes > REPLAY_BUDGET {
            return Err(Error::LimitExceeded);
        }
        self.report.replay.beats.push(Beat {
            key: key.into(),
            waves: vec![std::mem::take(&mut self.wave.events)],
            hp: self
                .field
                .bodies
                .iter()
                .map(|(&id, b)| (id, b.hp))
                .collect(),
            statuses,
        });
        self.report.frames.push(Frame {
            turn: self.turn,
            lines: self.field.lines.clone(),
        });
        Ok(())
    }

    fn drain(&mut self, mut phase: &str, mut work: Vec<Work>) -> Result<(), Error> {
        // Body and blast origins apply within one resolution. A later
        // strike or fatigue starts fresh. Plague supplies its own tick link.
        let initial_events = self.report.details.len();
        self.body_origins.clear();
        self.bombs.clear();
        let fatigue = match work.first().map(|w| &w.action) {
            Some(Action::Hit(Kind::Fatigue, None, damage)) => Some(*damage),
            _ => None,
        };
        for _ in 0..MAX_WAVES {
            if work.is_empty() && self.fallen.is_empty() {
                // All reactions, including gap closure, have settled. A return
                // replaces any earlier pending arrival of that same body.
                if let Some(damage) = fatigue {
                    for (&target, origin) in &mut self.body_origins {
                        if let Some(event) = origin.arrival.take()
                            && self.field.alive(target)
                        {
                            // A Shield or Plague from an earlier resolution
                            // can summon on a path missing its original caster.
                            let mut link = Link::new(target).after(event);
                            link.path.clone_from(&origin.path);
                            link.path.extend(self.report.details[&event].actor);
                            work.push(Work {
                                link,
                                target,
                                action: Action::Hit(Kind::Fatigue, None, damage),
                            });
                        }
                    }
                    phase = "fatigue";
                }
                if work.is_empty() {
                    return Ok(());
                }
            }
            if work.is_empty() {
                self.close_gaps();
                phase = "close";
            } else {
                // Both sides use exactly the same pre-wave liveness, power and
                // position. The mutable field tracks ordered charge consumption.
                let start = self.field.clone();
                // One seeded choice per wave and rank. Sorting must never
                // draw from either side's targeting stream or break a
                // caster's queued effects apart.
                let wave = self.report.replay.beats.len() as u64;
                work.sort_by_key(|w| {
                    let id = w.link.owner;
                    let caster = &start.bodies[&id];
                    let pos = start.lines[caster.side].iter().position(|&x| x == id);
                    let rank = pos.map_or(u64::MAX, |p| p as u64);
                    let first = Rng::derive(self.report.replay.seed, wave + 1, rank).gen_range(2);
                    (rank, caster.side != self.sides[first], caster.birth)
                });
                for w in work.drain(..) {
                    if self.report.details.len() - initial_events >= MAX_RESOLUTION_EVENTS {
                        return Err(Error::LimitExceeded);
                    }
                    self.resolve(&start, w)?;
                }
                self.settle(&start);
            }
            // Settlement itself can emit many thefts or death events.
            if self.report.details.len() - initial_events > MAX_RESOLUTION_EVENTS {
                return Err(Error::LimitExceeded);
            }
            self.snapshot(phase)?;
            work = std::mem::take(&mut self.wave).next;
            phase = "reaction";
        }
        Err(Error::LimitExceeded)
    }
}

// Geometry and selector validation belong to graph. Check the execution
// contract here so malformed input cannot alias a parent or recurse forever.
fn valid(g: &Graph) -> bool {
    let Some((root, rest)) = g.nodes.split_first() else {
        return false;
    };
    if root.parent.is_some()
        || !matches!(
            root.key.as_str(),
            "strike"
                | "hurt"
                | "wound"
                | "falls"
                | "death"
                | "slain"
                | "join"
                | "arrive"
                | "move"
                | "shatter"
                | "blood"
                | "recovery"
        )
    {
        return false;
    }
    let mut seen = BTreeSet::from([root.id]);
    rest.iter().all(|n| {
        n.amount > 0
            && n.parent.is_some_and(|(p, _)| seen.contains(&p))
            && seen.insert(n.id)
            && matches!(
                n.key.as_str(),
                "shot"
                    | "heal"
                    | "shield"
                    | "thorn"
                    | "expose"
                    | "silence"
                    | "curse"
                    | "bomb"
                    | "betray"
                    | "feast"
                    | "swap"
                    | "bone"
                    | "summon"
                    | "revive"
                    | "plague"
            )
    })
}
