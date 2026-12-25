//! Shield-counter adapter only. It accepts exactly the study's edges so a different
//! graph can never play a misleading recorded battle.
use arena_core::constellation::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct Offer {
    pub node: NodeId,
    pub copies: u8,
    pub cost: u8,
    pub amount_before: u16,
}

#[derive(Deserialize)]
pub struct Fixture {
    pub version: u8,
    pub seed: u64,
    pub replay: ReplayId,
    pub offer: Offer,
    pub other_parent: Graph,
    pub build: Graph,
    pub beats: Vec<Beat>,
}

impl Fixture {
    pub fn load() -> Self {
        let f: Self = serde_json::from_str(include_str!(
            "../../fixtures/constellation/shield-counter.json"
        ))
        .unwrap();
        assert_eq!(f.version, 1);
        f
    }

    pub fn donor(&self, bought: bool) -> Graph {
        let mut g = self.other_parent.clone();
        let node = g
            .nodes
            .iter_mut()
            .find(|n| n.id == self.offer.node)
            .unwrap();
        node.amount = if bought {
            self.node(node.id).amount
        } else {
            self.offer.amount_before
        };
        g
    }

    pub fn support(&self) -> Graph {
        let mut g = self.build.clone();
        g.nodes
            .retain(|n| !self.other_parent.nodes.iter().any(|d| d.id == n.id));
        g
    }

    pub fn node(&self, id: NodeId) -> &Node {
        self.build.nodes.iter().find(|n| n.id == id).unwrap()
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Screen {
    #[default]
    Shop,
    Fusion,
    Ready,
    Battle,
    Next,
}

/// Small versioned checkpoint. The immutable scenario supplies the recorded beats.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Run {
    pub screen: Screen,
    pub bought: bool,
    pub ally: bool,
    pub placed: Vec<NodeId>,
    pub beat: usize,
    pub replaying: bool,
    pub advanced: bool,
    pub fourth_copy: bool,
}

impl Run {
    pub fn start(f: &Fixture, scenario: &str) -> Self {
        let mut r = Self::default();
        if matches!(scenario, "fusion" | "block") {
            r.buy();
            r.edit(f);
        }
        if scenario == "block" {
            r.ally = true;
            r.placed = f.build.nodes.iter().skip(1).map(|n| n.id).collect();
            r.confirm(f);
            r.fight(false);
            r.beat = f.beats.iter().position(|b| b.key == "block").unwrap();
        }
        r
    }

    pub fn restore(f: &Fixture, scenario: &str, save: &str) -> Self {
        let fresh = Self::start(f, scenario);
        let Ok((version, seed, id, r)) = serde_json::from_str::<(u8, u64, ReplayId, Self)>(save)
        else {
            return fresh;
        };
        if (version, seed, id) != (f.version, f.seed, f.replay) || r.beat >= f.beats.len() {
            return fresh;
        }
        let mut check = Self::default();
        for &n in &r.placed {
            if !check.can_place(f, n) {
                return fresh;
            }
            check.placed.push(n);
        }
        match r.screen {
            Screen::Shop if r.placed.is_empty() && !r.advanced => r,
            Screen::Fusion if r.bought && !r.advanced => r,
            Screen::Ready | Screen::Battle | Screen::Next
                if r.bought && r.complete(f) && (r.screen != Screen::Next || r.advanced) =>
            {
                r
            }
            _ => fresh,
        }
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn save(&self, f: &Fixture) -> String {
        serde_json::to_string(&(f.version, f.seed, f.replay, self)).unwrap()
    }

    pub fn buy(&mut self) {
        if self.screen == Screen::Shop {
            self.bought = true;
        }
    }

    pub fn edit(&mut self, f: &Fixture) {
        if self.screen == Screen::Shop && self.bought {
            self.screen = Screen::Fusion;
            self.placed = f.support().nodes.iter().skip(1).map(|n| n.id).collect();
        }
    }

    pub fn can_place(&self, f: &Fixture, id: NodeId) -> bool {
        !self.placed.contains(&id)
            && f.build
                .nodes
                .iter()
                .find(|n| n.id == id)
                .and_then(|n| n.parent)
                .is_some_and(|(p, _)| p == f.build.nodes[0].id || self.placed.contains(&p))
    }

    pub fn place(&mut self, f: &Fixture, id: NodeId, slot: NodeId) -> bool {
        if self.screen != Screen::Fusion || !self.ally || slot != id || !self.can_place(f, id) {
            return false;
        }
        self.placed.push(id);
        true
    }

    pub fn remove(&mut self, f: &Fixture, id: NodeId) {
        let mut removed = vec![id];
        for n in &f.build.nodes {
            if n.parent.is_some_and(|(p, _)| removed.contains(&p)) {
                removed.push(n.id);
            }
        }
        self.placed.retain(|n| !removed.contains(n));
    }

    pub fn complete(&self, f: &Fixture) -> bool {
        self.ally
            && self.placed.len() + 1 == f.build.nodes.len()
            && f.build
                .nodes
                .iter()
                .skip(1)
                .all(|n| self.placed.contains(&n.id))
    }

    pub fn confirm(&mut self, f: &Fixture) {
        if self.screen == Screen::Fusion && self.bought && self.complete(f) {
            self.screen = Screen::Ready;
        }
    }

    pub fn graph(&self, f: &Fixture) -> Graph {
        if !self.ally {
            return f.donor(self.bought);
        }
        let mut g = f.build.clone();
        g.nodes
            .retain(|n| n.parent.is_none() || self.placed.contains(&n.id));
        if self.screen == Screen::Next && self.fourth_copy {
            for n in &mut g.nodes {
                if n.id == f.offer.node {
                    n.amount += 1;
                }
            }
        }
        g
    }

    pub fn fight(&mut self, replay: bool) {
        self.screen = Screen::Battle;
        self.beat = 0;
        self.replaying = replay;
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn recording(&self, f: &Fixture) -> Option<Replay> {
        matches!(self.screen, Screen::Battle | Screen::Next).then(|| Replay {
            id: f.replay,
            seed: f.seed,
            // Later shop purchases cannot rewrite the recorded fight.
            graphs: vec![f.build.clone()],
            beats: f.beats.clone(),
        })
    }

    pub fn advance(&mut self, f: &Fixture) {
        if self.screen == Screen::Battle && self.beat + 1 == f.beats.len() {
            self.screen = Screen::Next;
            self.advanced = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_complete_draft_spends_the_triple() {
        let f = Fixture::load();
        let mut r = Run::default();
        r.edit(&f);
        assert_eq!(r.screen, Screen::Shop);
        r.buy();
        r.edit(&f);
        assert_eq!(r.graph(&f).nodes[2].amount, 2);
        r.ally = true;
        assert!(!r.place(&f, NodeId(5), NodeId(4)));
        assert!(r.place(&f, NodeId(4), NodeId(4)));
        assert!(!r.place(&f, NodeId(4), NodeId(4)));
        r.confirm(&f);
        assert_eq!(r.screen, Screen::Fusion);
        assert!(r.place(&f, NodeId(5), NodeId(5)));
        r.remove(&f, NodeId(4));
        assert_eq!(r.graph(&f), f.support());
        assert!(!r.complete(&f));
    }

    #[test]
    fn each_spend_resolves_to_its_own_application() {
        let f = Fixture::load();
        for (index, root, absorbed) in [(2, NodeId(1), 1), (3, NodeId(4), 0)] {
            let beat = &f.beats[index];
            let hit = &beat.waves[0][0];
            let [spend] = hit.consumed.as_slice() else {
                panic!("expected one application")
            };
            let old = f.beats[index - 1]
                .statuses
                .iter()
                .find(|s| s.id == spend.status)
                .unwrap();
            assert_eq!(
                (old.root, old.bearer, spend.absorbed),
                (root, hit.target, absorbed)
            );
            let left = beat
                .statuses
                .iter()
                .find(|s| s.id == old.id)
                .map_or(0, |s| s.charges);
            assert_eq!(old.charges - left, spend.charges);
            assert_eq!(spend.charges, 1);
        }
    }

    #[test]
    fn restore_keeps_the_same_graph_and_recording() {
        let f = Fixture::load();
        let mut r = Run::start(&f, "block");
        let trace = r.recording(&f).unwrap();
        assert_eq!(trace.graphs, [f.build.clone()]);
        let block = &trace.beats[r.beat];
        assert_eq!(
            block.statuses[0].remaining,
            [NodeId(3), NodeId(4), NodeId(5)]
        );
        assert_eq!(block.statuses[0].charges, 1);
        assert_ne!(block.statuses[0].id, block.statuses[1].id);
        assert_eq!(block.waves[1].len(), 2);
        assert_eq!(block.waves[1][0].cause, block.waves[1][1].cause);
        r.advance(&f);
        assert_eq!(r.screen, Screen::Battle);
        r.beat += 1;
        r.advance(&f);
        let mut restored = Run::restore(&f, "shop", &r.save(&f));
        assert_eq!(restored.screen, Screen::Next);
        restored.fight(true);
        assert_eq!(restored.recording(&f).unwrap(), trace);
        assert_eq!(Run::restore(&f, "shop", "bad").screen, Screen::Shop);
    }
}
