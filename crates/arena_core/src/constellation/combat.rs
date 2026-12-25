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
    Strike, Activate, Prevent, Grant, Hit, Heal, Steal, Death, Sacrifice,
    Treant, Skeleton, Revive, Swap, Displaced, Plague, Fatigue,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Detail {
    pub kind: Kind,
    pub actor: Option<SourceId>,
    /// Granted application or application firing this branch.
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
