//! Isolated playtest units. A donor follows its ability ID, regardless of
//! placement or which body survived. The roster owns portraits and upgrades.
use super::{Completion, Direction, Error, Graph, Node, NodeId, completion, layout};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    pub hero: String,
    pub power: u16,
    pub health: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Donor {
    pub hero: String,
    pub node: NodeId,
    /// Independent of the ability level stored in Node.amount.
    pub copies: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub graph: Graph,
    pub body: Body,
    pub donors: Vec<Donor>,
}

impl Unit {
    /// Check a roster entry or restored playtest save before use.
    pub fn validate(&self) -> Result<(), Error> {
        layout(&self.graph)?;
        let abilities = &self.graph.nodes[1..];
        if abilities.is_empty()
            || self.donors.len() != abilities.len()
            || self.donor(&self.body.hero).is_none()
        {
            return Err(Error::InvalidDonor);
        }
        for (i, donor) in self.donors.iter().enumerate() {
            if donor.copies == 0
                || donor.hero.is_empty()
                || !abilities.iter().any(|n| n.id == donor.node)
                || self.donors[..i]
                    .iter()
                    .any(|d| d.node == donor.node || d.hero == donor.hero)
            {
                return Err(Error::InvalidDonor);
            }
        }
        // Each donor can earn one triple. N donors have already spent N-1.
        if self.donors.iter().filter(|d| d.copies < 3).count() > 1 {
            return Err(Error::MissingTriple);
        }
        Ok(())
    }

    /// The only unspent triple exists when all N donors have earned theirs.
    /// No extra readiness bit can get out of sync on reload or copy four.
    pub fn triple_ready(&self) -> bool {
        !self.donors.is_empty() && self.donors.iter().all(|d| d.copies >= 3)
    }

    pub fn donor(&self, hero: &str) -> Option<&Donor> {
        self.donors.iter().find(|d| d.hero == hero)
    }

    /// Upgrade one exact hero. Check both increments before writing either.
    pub fn stack(&mut self, hero: &str) -> Result<(), Error> {
        self.validate()?;
        let donor = self
            .donors
            .iter_mut()
            .find(|d| d.hero == hero)
            .ok_or(Error::InvalidDonor)?;
        let node = self
            .graph
            .nodes
            .iter_mut()
            .find(|n| n.id == donor.node)
            .unwrap();
        let copies = donor.copies.checked_add(1).ok_or(Error::Overflow)?;
        let amount = node.amount.checked_add(1).ok_or(Error::Overflow)?;
        donor.copies = copies;
        node.amount = amount;
        Ok(())
    }
}

/// Independent draft per trigger. Clone before editing for undo. Discard to
/// cancel. Only replace the two original units with a successful confirmation.
#[derive(Clone, Debug)]
pub struct Fusion {
    drafts: [Graph; 2],
    bodies: [Body; 2],
    donors: Vec<Donor>,
    abilities: Vec<Node>,
}

impl Fusion {
    pub fn new(first: &Unit, second: &Unit) -> Result<Self, Error> {
        first.validate()?;
        second.validate()?;
        if !first.triple_ready() && !second.triple_ready() {
            return Err(Error::MissingTriple);
        }
        let (a, b) = (&first.graph, &second.graph);
        if a.owner == b.owner || a.nodes.iter().any(|l| b.nodes.iter().any(|r| r.id == l.id)) {
            return Err(Error::DuplicateId);
        }
        if first.donors.iter().any(|d| second.donor(&d.hero).is_some()) {
            return Err(Error::InvalidDonor);
        }
        if a.nodes[1..]
            .iter()
            .any(|l| b.nodes[1..].iter().any(|r| r.key == l.key))
        {
            return Err(Error::DuplicateAbility);
        }
        let mut abilities = [&a.nodes[1..], &b.nodes[1..]].concat();
        for n in &mut abilities {
            n.parent = None;
        }
        Ok(Self {
            drafts: [a.clone(), b.clone()],
            bodies: [first.body.clone(), second.body.clone()],
            donors: [&first.donors[..], &second.donors[..]].concat(),
            abilities,
        })
    }

    pub fn switch(&mut self) {
        self.drafts.swap(0, 1);
        self.bodies.swap(0, 1);
    }

    pub fn graph(&self) -> &Graph {
        &self.drafts[0]
    }

    pub fn body(&self) -> &Body {
        &self.bodies[0]
    }

    pub fn inventory(&self) -> Vec<Node> {
        self.abilities
            .iter()
            .filter(|n| !self.graph().nodes.iter().any(|p| p.id == n.id))
            .cloned()
            .collect()
    }

    pub fn completion(&self) -> Completion {
        completion(self.graph(), &self.inventory()).expect("validated draft and disjoint inventory")
    }

    fn candidate(
        &self,
        node: NodeId,
        parent: NodeId,
        direction: Direction,
    ) -> Result<(Graph, Completion), Error> {
        let mut inventory = self.inventory();
        let index = inventory
            .iter()
            .position(|n| n.id == node)
            .ok_or(Error::NotInInventory)?;
        let mut item = inventory.remove(index);
        item.parent = Some((parent, direction));
        let mut graph = self.graph().clone();
        graph.nodes.push(item);
        let state = completion(&graph, &inventory)?;
        Ok((graph, state))
    }

    /// An incompatible drop reports a local error. A legal drop that strands
    /// another circle reports Impossible, so the UI can explain the difference.
    pub fn preview(
        &self,
        node: NodeId,
        parent: NodeId,
        direction: Direction,
    ) -> Result<Completion, Error> {
        Ok(self.candidate(node, parent, direction)?.1)
    }

    /// Commit a locally legal drop to this draft, even if it strands another
    /// circle. Use the returned completion to warn the player. Only a complete
    /// draft can pass `confirm`. Local placement errors leave the draft intact.
    pub fn place(
        &mut self,
        node: NodeId,
        parent: NodeId,
        direction: Direction,
    ) -> Result<Completion, Error> {
        let (graph, state) = self.candidate(node, parent, direction)?;
        self.drafts[0] = graph;
        Ok(state)
    }

    pub fn clear(&mut self) {
        self.drafts[0].nodes.truncate(1);
    }

    /// A returned branch includes every descendant, even interleaved siblings.
    pub fn remove(&mut self, node: NodeId) -> Result<(), Error> {
        if !self.graph().nodes[1..].iter().any(|n| n.id == node) {
            return Err(Error::NotPlaced);
        }
        let mut removed = vec![node];
        self.drafts[0].nodes.retain(|n| {
            if n.parent.is_some_and(|(id, _)| removed.contains(&id)) {
                removed.push(n.id);
            }
            !removed.contains(&n.id)
        });
        Ok(())
    }

    pub fn confirm(&self) -> Result<Unit, Error> {
        match self.completion() {
            Completion::Impossible => Err(Error::Impossible),
            Completion::Incomplete => Err(Error::Incomplete),
            Completion::Complete => Ok(Unit {
                graph: self.graph().clone(),
                body: self.body().clone(),
                donors: self.donors.clone(),
            }),
        }
    }
}
