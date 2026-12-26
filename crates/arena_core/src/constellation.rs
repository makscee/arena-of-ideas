//! Shared, serializable views for the constellation playtest. No fixture or UI dependencies.
//! IDs are assigned once, never inferred from vector order, coordinates or display names.
//! A replay scopes all IDs below it. A source is a unit instance, even after it moves.
pub mod graph;
mod statuses;
use serde::{Deserialize, Serialize};
pub use statuses::Statuses;

macro_rules! id {
    ($name:ident) => {
        #[derive(
            Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, Serialize, Deserialize,
        )]
        pub struct $name(pub u32);
    };
}
id!(NodeId);
id!(SourceId);
id!(StatusId);
id!(EventId);
id!(ReplayId);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    /// Study vocabulary key, independent of localization and artwork.
    pub key: String,
    pub parent: Option<(NodeId, Direction)>,
    pub amount: u16,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub owner: SourceId,
    /// One root (the surviving trigger), then children in parent-first order.
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub id: StatusId,
    pub source: SourceId,
    pub bearer: SourceId,
    pub root: NodeId,
    pub charges: u16,
    /// Descendants still armed on this application, excluding the status root.
    pub remaining: Vec<NodeId>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Consumption {
    pub status: StatusId,
    pub charges: u16,
    /// Damage stopped by this application. Expose consumes a charge but absorbs zero.
    pub absorbed: u16,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub cause: Option<EventId>,
    pub source: SourceId,
    pub target: SourceId,
    pub node: Option<NodeId>,
    pub hp_delta: i16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumed: Vec<Consumption>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    pub key: String,
    /// Groups simultaneous events independently of presentation order.
    pub waves: Vec<Vec<Event>>,
    pub hp: Vec<(SourceId, u16)>,
    pub statuses: Statuses,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Replay {
    pub id: ReplayId,
    pub seed: u64,
    pub graphs: Vec<Graph>,
    pub beats: Vec<Beat>,
}

pub mod combat;
pub mod roster;
pub mod run;
pub mod playback;
pub mod showcase;
