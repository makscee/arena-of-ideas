//! Shield-counter fixture and versioned checkpoint state.
use super::rules::{Draft, STUDY_ABILITIES};
use arena_core::constellation::*;
use serde::{Deserialize, Serialize};

pub const CHECKPOINT_VERSION: u8 = 2;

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

    pub fn node_id_for_key(&self, key: &str) -> NodeId {
        if let Some(n) = self.build.nodes.iter().find(|n| n.key == key) {
            return n.id;
        }
        if let Some(n) = self.other_parent.nodes.iter().find(|n| n.key == key) {
            return n.id;
        }
        NodeId(99)
    }

    pub fn amount_for_key(&self, key: &str, bought: bool, fourth_copy: bool) -> u16 {
        if key == "strike" || key == "wound" {
            return 0;
        }
        let base = self
            .build
            .nodes
            .iter()
            .find(|n| n.key == key)
            .map_or(1, |n| n.amount);
        if key == "shot" {
            if !bought {
                self.offer.amount_before
            } else if fourth_copy {
                base + 1
            } else {
                base
            }
        } else {
            base
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Screen {
    #[default]
    Shop,
    Fusion,
    Ready,
    Battle,
    Next,
    Scale,
}

/// Versioned URL checkpoint. Both parent trigger drafts are preserved independently.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub screen: Screen,
    pub bought: bool,
    pub ally: bool,
    pub draft_strike: Draft,
    pub draft_wound: Draft,
    pub beat: usize,
    pub replaying: bool,
    pub advanced: bool,
    pub fourth_copy: bool,
    pub scale_wide: bool,
    pub scale_words: bool,
    pub scale_colour: bool,
}

impl Run {
    pub fn fresh(f: &Fixture) -> Self {
        Self {
            screen: Screen::Shop,
            bought: false,
            ally: false,
            draft_strike: Draft::from_graph(&f.donor(true)),
            draft_wound: Draft::from_graph(&f.support()),
            beat: 0,
            replaying: false,
            advanced: false,
            fourth_copy: false,
            scale_wide: false,
            scale_words: true,
            scale_colour: true,
        }
    }

    pub fn start(f: &Fixture, scenario: &str) -> Self {
        let mut r = Self::fresh(f);
        match scenario {
            "fusion" => {
                r.buy();
                r.edit(f);
            }
            "scale" => {
                r.screen = Screen::Scale;
            }
            "wound" | "grant" | "block" | "impact" => {
                r.buy();
                r.edit(f);
                r.ally = true;
                r.draft_wound = Draft::from_graph(&f.build);
                r.confirm();
                r.fight(false);
                r.beat = f.beats.iter().position(|b| b.key == scenario).unwrap_or(0);
            }
            _ => {}
        }
        r
    }

    pub fn restore(f: &Fixture, scenario: &str, save: &str) -> Self {
        let fresh = Self::start(f, scenario);
        let Ok((version, seed, id, r)) = serde_json::from_str::<(u8, u64, ReplayId, Self)>(save)
        else {
            return fresh;
        };
        if (version, seed, id) != (CHECKPOINT_VERSION, f.seed, f.replay) || r.beat >= f.beats.len()
        {
            return fresh;
        }
        if r.draft_strike.trigger != "strike"
            || r.draft_wound.trigger != "wound"
            || r.draft_strike.placed().is_err()
            || r.draft_wound.placed().is_err()
        {
            return fresh;
        }
        match r.screen {
            Screen::Shop if !r.advanced => r,
            Screen::Fusion if r.bought && !r.advanced => r,
            Screen::Ready if r.bought && r.complete() => r,
            Screen::Battle | Screen::Next
                if r.bought
                    && r.complete()
                    && r.matches_recorded(f)
                    && (r.screen != Screen::Next || r.advanced) =>
            {
                r
            }
            Screen::Scale => r,
            _ => fresh,
        }
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn save(&self, f: &Fixture) -> String {
        serde_json::to_string(&(CHECKPOINT_VERSION, f.seed, f.replay, self)).unwrap()
    }

    pub fn current_draft(&self) -> &Draft {
        if self.ally {
            &self.draft_wound
        } else {
            &self.draft_strike
        }
    }

    pub fn current_draft_mut(&mut self) -> &mut Draft {
        if self.ally {
            &mut self.draft_wound
        } else {
            &mut self.draft_strike
        }
    }

    pub fn buy(&mut self) {
        if self.screen == Screen::Shop {
            self.bought = true;
        }
    }

    pub fn edit(&mut self, f: &Fixture) {
        if self.screen == Screen::Shop && self.bought {
            self.screen = Screen::Fusion;
            self.ally = false;
            self.draft_strike = Draft::from_graph(&f.donor(true));
            self.draft_wound = Draft::from_graph(&f.support());
        }
    }

    pub fn cancel_fusion(&mut self, f: &Fixture) {
        if self.screen == Screen::Fusion {
            self.screen = Screen::Shop;
            self.ally = false;
            self.draft_strike = Draft::from_graph(&f.donor(true));
            self.draft_wound = Draft::from_graph(&f.support());
        }
    }

    pub fn edit_again(&mut self) {
        if self.screen == Screen::Ready {
            self.screen = Screen::Fusion;
        }
    }

    /// Swap a valid but unrecorded build for the one whose fight was recorded.
    pub fn use_recorded_build(&mut self, f: &Fixture) {
        if self.screen == Screen::Ready {
            self.ally = true;
            self.draft_wound = Draft::from_graph(&f.build);
        }
    }

    pub fn complete(&self) -> bool {
        self.current_draft().remaining(&STUDY_ABILITIES).is_empty()
    }

    pub fn matches_recorded(&self, f: &Fixture) -> bool {
        self.current_draft().matches_graph(&f.build)
    }

    pub fn confirm(&mut self) {
        if self.screen == Screen::Fusion && self.bought && self.complete() {
            self.screen = Screen::Ready;
        }
    }

    pub fn graph(&self, f: &Fixture) -> Graph {
        if self.screen == Screen::Shop {
            return f.donor(self.bought);
        }
        let draft = self.current_draft();
        if draft.matches_graph(&f.build) {
            let mut g = f.build.clone();
            if self.screen == Screen::Next && self.fourth_copy {
                for n in &mut g.nodes {
                    if n.id == f.offer.node {
                        n.amount += 1;
                    }
                }
            }
            return g;
        }
        let owner = if self.ally {
            f.build.owner
        } else {
            f.other_parent.owner
        };
        let fourth = self.screen == Screen::Next && self.fourth_copy;
        draft.to_graph(
            owner,
            |k| f.node_id_for_key(k),
            |k| f.amount_for_key(k, self.bought, fourth),
        )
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
    use crate::rules::STUDY_ABILITIES;

    #[test]
    fn switching_triggers_preserves_both_drafts() {
        let f = Fixture::load();
        let mut r = Run::start(&f, "fusion");
        assert!(!r.ally);
        assert_eq!(r.current_draft().trigger, "strike");
        r.current_draft_mut().edges = r
            .current_draft()
            .try_place(0, Direction::Up, "heal", &STUDY_ABILITIES)
            .unwrap()
            .edges;
        assert!(r.current_draft().contains_key("heal"));

        // Switch to Ally Hurt, place Expose, switch back -> Heal is still on After Strike.
        r.ally = true;
        assert_eq!(r.current_draft().trigger, "wound");
        assert!(!r.current_draft().contains_key("expose"));
        r.current_draft_mut().edges = r
            .current_draft()
            .try_place(1, Direction::Right, "expose", &STUDY_ABILITIES)
            .unwrap()
            .edges;
        r.ally = false;
        assert!(r.current_draft().contains_key("heal"));
        r.ally = true;
        assert!(r.current_draft().contains_key("expose"));
    }

    #[test]
    fn alternate_legal_build_can_confirm_but_cannot_fight_recorded_battle() {
        let f = Fixture::load();
        let mut r = Run::start(&f, "fusion");
        r.ally = true;
        r.draft_wound = Draft::parse_code("wound R0shield U1thorn D1heal R1expose D4shot").unwrap();
        assert!(r.complete());
        assert!(!r.matches_recorded(&f));
        r.confirm();
        assert_eq!(r.screen, Screen::Ready);
        r.edit_again();
        assert_eq!(r.screen, Screen::Fusion);
        assert_eq!(r.draft_wound.edges.len(), 5);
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
    fn restore_keeps_the_same_graph_and_recording_and_rejects_old_version() {
        let f = Fixture::load();
        let mut r = Run::start(&f, "block");
        let trace = r.recording(&f).unwrap();
        assert_eq!(trace.graphs, std::slice::from_ref(&f.build));
        assert_eq!(r.beat, 2);
        r.beat += 1;
        r.advance(&f);
        let saved = r.save(&f);
        let mut restored = Run::restore(&f, "shop", &saved);
        assert_eq!(restored.screen, Screen::Next);
        restored.fight(true);
        assert_eq!(restored.recording(&f).unwrap(), trace);
        assert_eq!(Run::restore(&f, "shop", "bad").screen, Screen::Shop);
        // Old v1 checkpoint starts fresh.
        let old = saved.replacen("[2,", "[1,", 1);
        assert_eq!(Run::restore(&f, "shop", &old).screen, Screen::Shop);
    }
}
