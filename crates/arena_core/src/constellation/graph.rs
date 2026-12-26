//! Constellation placement and text for the playtest. Geometry is independent
//! of combat and roster eligibility. Node IDs survive every rearrangement.
use super::{Direction, Graph, Node, NodeId, Status};

mod fusion;
mod vocabulary;
pub use fusion::*;
use vocabulary::part;
pub use vocabulary::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    UnknownKey,
    MissingTrigger,
    ExtraTrigger,
    DuplicateId,
    DuplicateAbility,
    UnknownParent,
    MissingOutput,
    Occupied(NodeId),
    WrongRecipient,
    InvalidStatus,
    InvalidDonor,
    MissingTriple,
    Overflow,
    NotInInventory,
    NotPlaced,
    Impossible,
    Incomplete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Ally,
    Foe,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Placed {
    pub id: NodeId,
    pub position: (i16, i16),
    pub side: Side,
    pub incoming: Option<Output>,
    pub outputs: &'static [Output],
}

impl Output {
    pub fn side(self, parent: Side) -> Side {
        match self.relation {
            Relation::Same => parent,
            Relation::Opposite if parent == Side::Foe => Side::Ally,
            Relation::Opposite => Side::Foe,
            Relation::Ally => Side::Ally,
            Relation::Foe => Side::Foe,
        }
    }

    pub fn accepts(self, parent: Side, input: Input) -> bool {
        match input {
            Input::Trigger => false,
            Input::Dead => self.life == Life::Dead,
            Input::Either => true,
            Input::Live => self.life != Life::Dead,
            Input::Friendly => self.life != Life::Dead && self.side(parent) == Side::Ally,
        }
    }
}

impl Placed {
    pub fn adjacent(&self, direction: Direction) -> (i16, i16) {
        let (x, y) = self.position;
        match direction {
            Direction::Up => (x, y - 1),
            Direction::Right => (x + 1, y),
            Direction::Down => (x, y + 1),
            Direction::Left => (x - 1, y),
        }
    }

    fn attach(
        &self,
        port: Output,
        id: NodeId,
        child: &Part,
        board: &[Placed],
    ) -> Result<Self, Error> {
        if !port.accepts(self.side, child.input) {
            return Err(Error::WrongRecipient);
        }
        let position = self.adjacent(port.direction);
        if let Some(other) = board.iter().find(|n| n.position == position) {
            return Err(Error::Occupied(other.id));
        }
        Ok(Self {
            id,
            position,
            incoming: Some(port),
            side: port.side(self.side),
            outputs: child.outputs,
        })
    }
}

/// Validate a full graph or a partial draft, including a bare trigger.
/// Parent-first input rules out cycles and disconnected branches.
pub fn layout(graph: &Graph) -> Result<Vec<Placed>, Error> {
    let root = graph.nodes.first().ok_or(Error::MissingTrigger)?;
    let start = part(&root.key).ok_or(Error::UnknownKey)?;
    if root.parent.is_some() || start.input != Input::Trigger {
        return Err(Error::MissingTrigger);
    }
    let mut board = vec![Placed {
        id: root.id,
        position: (0, 0),
        side: Side::Ally,
        incoming: None,
        outputs: start.outputs,
    }];
    for (i, node) in graph.nodes.iter().enumerate().skip(1) {
        let child = part(&node.key).ok_or(Error::UnknownKey)?;
        if child.input == Input::Trigger {
            return Err(Error::ExtraTrigger);
        }
        if board.iter().any(|p| p.id == node.id) {
            return Err(Error::DuplicateId);
        }
        if graph.nodes[..i].iter().any(|n| n.key == node.key) {
            return Err(Error::DuplicateAbility);
        }
        let (parent, direction) = node.parent.ok_or(Error::MissingOutput)?;
        let base = board
            .iter()
            .find(|p| p.id == parent)
            .ok_or(Error::UnknownParent)?;
        let port = base
            .outputs
            .iter()
            .find(|p| p.direction == direction)
            .ok_or(Error::MissingOutput)?;
        board.push(base.attach(*port, node.id, &child, &board)?);
    }
    Ok(board)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completion {
    Complete,
    Incomplete,
    Impossible,
}

/// Check all possible extensions without disturbing placed circles. Each
/// remaining node contributes its key and ID only (ignore old parent links).
pub fn completion(graph: &Graph, inventory: &[Node]) -> Result<Completion, Error> {
    let mut board = layout(graph)?;
    let mut remaining = Vec::new();
    for (i, item) in inventory.iter().enumerate() {
        let child = part(&item.key).ok_or(Error::UnknownKey)?;
        if child.input == Input::Trigger {
            return Err(Error::ExtraTrigger);
        }
        for other in graph.nodes.iter().chain(&inventory[..i]) {
            if item.id == other.id {
                return Err(Error::DuplicateId);
            }
            if item.key == other.key {
                return Err(Error::DuplicateAbility);
            }
        }
        remaining.push((item.id, child));
    }
    Ok(if remaining.is_empty() {
        Completion::Complete
    } else if extend(&mut board, &mut remaining, 0) {
        Completion::Incomplete
    } else {
        Completion::Impossible
    })
}

// Visit ports in increasing (node index, port index) order. New nodes append
// their own ports. This still tries every tree, without trying every ordering
// of independent placements. A later circle can supply an earlier one's target.
fn extend(board: &mut Vec<Placed>, remaining: &mut Vec<(NodeId, Part)>, start: usize) -> bool {
    if remaining.is_empty() {
        return true;
    }
    // A Revive needs either a free corpse now or a future producer.
    if remaining.iter().any(|(_, p)| p.input == Input::Dead)
        && !remaining
            .iter()
            .any(|(_, p)| p.outputs.iter().any(|o| o.life == Life::Dead))
        && !(start..board.len() * 4).any(|slot| {
            let parent = &board[slot / 4];
            parent.outputs.get(slot % 4).is_some_and(|o| {
                o.life == Life::Dead
                    && !board
                        .iter()
                        .any(|n| n.position == parent.adjacent(o.direction))
            })
        })
    {
        return false;
    }
    for slot in start..board.len() * 4 {
        let parent = board[slot / 4];
        let Some(port) = parent.outputs.get(slot % 4) else {
            continue;
        };
        for i in 0..remaining.len() {
            let (id, child) = &remaining[i];
            if let Ok(placed) = parent.attach(*port, *id, child, board) {
                let item = remaining.remove(i);
                board.push(placed);
                if extend(board, remaining, slot + 1) {
                    return true;
                }
                board.pop();
                remaining.insert(i, item);
            }
        }
    }
    false
}

/// Text order expresses ancestry and shared events, never combat precedence.
pub fn describe(graph: &Graph) -> Result<String, Error> {
    layout(graph)?;
    let root = &graph.nodes[0];
    let mut text = part(&root.key).unwrap().name.to_owned();
    read_children(&graph.nodes, root, 2, &mut text);
    Ok(text)
}

/// Read an application using the source graph's directions. Only the supplied
/// connected remainder is visible. Charges belong to this status, not its owner.
pub fn describe_status(graph: &Graph, status: &Status) -> Result<String, Error> {
    layout(graph)?;
    let root = graph
        .nodes
        .iter()
        .skip(1)
        .find(|n| n.id == status.root)
        .ok_or(Error::InvalidStatus)?;
    let mut nodes = vec![root.clone()];
    for node in &graph.nodes {
        if status.remaining.contains(&node.id) {
            if !node
                .parent
                .is_some_and(|(id, _)| nodes.iter().any(|n| n.id == id))
            {
                return Err(Error::InvalidStatus);
            }
            nodes.push(node.clone());
        }
    }
    if status.source != graph.owner || nodes.len() != status.remaining.len() + 1 {
        return Err(Error::InvalidStatus);
    }
    let mut text = format!("{} {}", part(&root.key).unwrap().name, status.charges);
    read_children(&nodes, root, 2, &mut text);
    Ok(text)
}

fn read_children(nodes: &[Node], parent: &Node, depth: usize, text: &mut String) {
    use std::fmt::Write;
    let ports = outputs(&parent.key).unwrap();
    for (i, first) in ports.iter().enumerate() {
        let moment = first.moment;
        if ports[..i].iter().any(|o| o.moment == moment) {
            continue;
        }
        let mut indent = depth;
        for port in ports.iter().filter(|o| o.moment == moment) {
            let Some(node) = nodes
                .iter()
                .find(|n| n.parent == Some((parent.id, port.direction)))
            else {
                continue;
            };
            if moment != Moment::Triggered && indent == depth {
                write!(text, "\n{:depth$}{}", "", moment.label()).unwrap();
                indent += 2;
            }
            let arrow = match port.direction {
                Direction::Up => '↑',
                Direction::Right => '→',
                Direction::Down => '↓',
                Direction::Left => '←',
            };
            let child = part(&node.key).unwrap();
            let action = child
                .action
                .replace('@', port.role.label())
                .replace("{X}", &node.amount.to_string());
            write!(text, "\n{:indent$}{arrow} {} · {action}", "", child.name).unwrap();
            read_children(nodes, node, indent + 2, text);
        }
    }
}

#[cfg(test)]
mod tests;
