//! Shield-counter fixture and versioned checkpoint state.
use super::rules::{Draft, STUDY_ABILITIES};
use arena_core::constellation::*;
use serde::{Deserialize, Serialize};

use arena_core::constellation::{
    combat::{self, Kind, Report},
    graph::{Fusion, Unit},
    roster::lab::entry,
};
pub const CHECKPOINT_VERSION: u8 = 3;

pub struct Offer {
    pub node: NodeId,
    pub copies: u8,
    pub cost: u8,
    pub amount_before: u16,
}

pub struct Fixture {
    pub fusion: Fusion,
    pub offer: Offer,
    pub other_parent: Graph,
    pub build: Graph,
    pub report: Report,
    pub units: Vec<crate::battle::UnitSlotInfo>,
    pub crowd: bool,
}

fn stack(name: &str, slot: u16, copies: usize) -> Unit {
    let mut u = entry(name).unit(slot);
    for _ in 1..copies {
        u.stack(name).unwrap();
    }
    u
}

fn fuse(host: &Unit, donor: &Unit, edges: &[(&str, &str, Direction)]) -> Unit {
    let mut draft = Fusion::new(host, donor).unwrap();
    for &(child, parent, dir) in edges {
        let node = donor.donor(child).unwrap().node;
        let parent = host
            .donor(parent)
            .or_else(|| donor.donor(parent))
            .unwrap()
            .node;
        draft.place(node, parent, dir).unwrap();
    }
    let unit = draft.confirm().unwrap();
    unit.validate().unwrap();
    unit
}

impl Fixture {
    pub fn load() -> Self {
        Self::scenario(false)
    }
    pub fn scenario(crowd: bool) -> Self {
        use Direction::*;
        let [protector, rose, nurse, digger, passer] = if crowd {
            [51, 52, 53, 54, 55]
        } else {
            [1, 5, 6, 4, 7]
        };
        let host = fuse(
            &stack("Protector", protector, 3),
            &stack("Rose", rose, 3),
            &[("Rose", "Protector", Up)],
        );
        let host = fuse(
            &host,
            &stack("Nurse", nurse, 1),
            &[("Nurse", "Protector", Down)],
        );
        let mut donor = fuse(
            &stack("Digger", digger, 3),
            &stack("Passer", passer, 2),
            &[("Passer", "Digger", Up)],
        );
        let passer = donor.donor("Passer").unwrap();
        let offer = Offer {
            node: passer.node,
            copies: passer.copies as u8,
            amount_before: donor
                .graph
                .nodes
                .iter()
                .find(|n| n.id == passer.node)
                .unwrap()
                .amount,
            cost: 2,
        };
        debug_assert!(!host.triple_ready() && !donor.triple_ready());
        donor.stack("Passer").unwrap();
        debug_assert!(donor.triple_ready());
        let result = fuse(
            &host,
            &donor,
            &[("Digger", "Protector", Right), ("Passer", "Digger", Up)],
        );
        let build = result.graph.clone();
        let teams = if crowd {
            [
                vec![
                    stack("Balista", 1, 1),
                    stack("Caster", 2, 3),
                    stack("Wizard", 3, 2),
                    result,
                    stack("Physician", 5, 2),
                ],
                vec![
                    stack("Nurse", 11, 1),
                    stack("Digger", 12, 2),
                    stack("Gardener", 13, 1),
                    stack("Wizard", 14, 3),
                    stack("Caster", 15, 2),
                ],
            ]
        } else {
            [
                vec![entry("Morbid").unit(2), result],
                vec![entry("Redirector").unit(3)],
            ]
        };
        let mut units = Vec::new();
        for (side, team) in teams.iter().enumerate() {
            for (index, u) in team.iter().enumerate() {
                let hero = entry(&u.body.hero).hero;
                let id = u.graph.owner;
                units.push(crate::battle::UnitSlotInfo {
                    source_id: id,
                    slot: arena_core::tier_one::Slot(side, index),
                    hero_name: hero,
                    label: if crowd {
                        hero
                    } else {
                        crate::battle::unit_info_for_source(id).unwrap().label
                    },
                });
            }
        }
        let report = combat::simulate(combat::Battle {
            id: ReplayId(if crowd { 17702 } else { 17701 }),
            seed: 177,
            teams: teams.map(|team| {
                team.into_iter()
                    .map(|u| combat::Fighter {
                        graph: u.graph,
                        power: u.body.power,
                        hp: u.body.health,
                    })
                    .collect()
            }),
        })
        .expect("valid roster fight");
        Self {
            fusion: Fusion::new(&host, &donor).unwrap(),
            offer,
            other_parent: donor.graph,
            build,
            report,
            units,
            crowd,
        }
    }

    pub fn unit(&self, id: SourceId) -> crate::battle::UnitSlotInfo {
        *self
            .units
            .iter()
            .find(|u| u.source_id == id)
            .expect("roster unit")
    }
    pub fn graph(&self, id: SourceId) -> &Graph {
        self.report
            .replay
            .graphs
            .iter()
            .find(|g| g.owner == id)
            .expect("source graph")
    }

    pub fn beats(&self) -> &[Beat] {
        &self.report.replay.beats
    }

    /// Keep the original deep links, and expose each intermediate landing.
    fn start_beat(&self, scenario: &str) -> usize {
        self.beats()
            .iter()
            .position(|beat| {
                beat.waves.iter().flatten().any(|e| match scenario {
                    "wound" => self.report.details[&e.id].kind == Kind::Strike,
                    "absorb" => e.consumed.iter().any(|c| c.absorbed > 0),
                    other => e.node.is_some_and(|id| {
                        self.node(id).key
                            == match other {
                                "grant" => "thorn",
                                "block" => "heal",
                                "impact" => "shot",
                                _ => other,
                            }
                    }),
                })
            })
            .expect("known battle start")
    }

    /// Rebuild the editor state using the original units and stable roster IDs.
    /// This also validates restored checkpoints before they reach the UI.
    pub fn editor(&self, draft: &Draft) -> Result<Fusion, graph::Error> {
        let mut editor = self.fusion.clone();
        if draft.trigger == "hurt" {
            editor.switch();
        }
        if draft.trigger != editor.graph().nodes[0].key {
            return Err(graph::Error::MissingTrigger);
        }
        editor.clear();
        for (parent, dir, key) in &draft.edges {
            let at = editor
                .graph()
                .nodes
                .get(*parent)
                .ok_or(graph::Error::UnknownParent)?
                .id;
            editor.place(self.node_id_for_key(key), at, *dir)?;
        }
        Ok(editor)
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
        // Both roster fights use disjoint donor slots, hence disjoint node IDs.
        self.report
            .replay
            .graphs
            .iter()
            .flat_map(|g| &g.nodes)
            .find(|n| n.id == id)
            .unwrap()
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
        if key == "hurt" || key == "wound" {
            return 1;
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
    pub draft_hurt: Draft,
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
            draft_hurt: Draft::from_graph(&f.donor(true)),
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
            "crowd" | "wound" | "shield" | "grant" | "absorb" | "block" | "impact" => {
                r.buy();
                r.edit(f);
                r.ally = true;
                r.draft_wound = Draft::from_graph(&f.build);
                r.confirm();
                r.fight(false);
                if !f.crowd {
                    r.beat = f.start_beat(scenario);
                }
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
        if (version, seed, id) != (CHECKPOINT_VERSION, f.report.replay.seed, f.report.replay.id)
            || r.beat >= f.beats().len()
            || (f.crowd && r.screen != Screen::Battle)
        {
            return fresh;
        }
        if r.draft_hurt.trigger != "hurt"
            || r.draft_wound.trigger != "wound"
            || f.editor(&r.draft_hurt).is_err()
            || f.editor(&r.draft_wound).is_err()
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
        serde_json::to_string(&(
            CHECKPOINT_VERSION,
            f.report.replay.seed,
            f.report.replay.id,
            self,
        ))
        .unwrap()
    }

    pub fn current_draft(&self) -> &Draft {
        if self.ally {
            &self.draft_wound
        } else {
            &self.draft_hurt
        }
    }

    pub fn current_draft_mut(&mut self) -> &mut Draft {
        if self.ally {
            &mut self.draft_wound
        } else {
            &mut self.draft_hurt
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
            self.draft_hurt = Draft::from_graph(&f.donor(true));
            self.draft_wound = Draft::from_graph(&f.support());
        }
    }

    pub fn cancel_fusion(&mut self, f: &Fixture) {
        if self.screen == Screen::Fusion {
            self.screen = Screen::Shop;
            self.ally = false;
            self.draft_hurt = Draft::from_graph(&f.donor(true));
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
        matches!(self.screen, Screen::Battle | Screen::Next).then(|| f.report.replay.clone())
    }

    pub fn advance(&mut self, f: &Fixture) {
        if self.screen == Screen::Battle && self.beat + 1 == f.beats().len() {
            self.screen = Screen::Next;
            self.advanced = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_fusion_and_simulated_fight() {
        use Kind::*;
        use graph::Error;
        let f = Fixture::load();
        let protector = stack("Protector", 1, 2);
        let rose = stack("Rose", 5, 1);
        let nurse = stack("Nurse", 6, 1);
        for (a, b) in [(&protector, &rose), (&protector, &nurse), (&rose, &nurse)] {
            assert_eq!(Fusion::new(a, b).unwrap_err(), Error::MissingTriple);
        }
        assert_eq!(
            Fusion::new(&stack("Digger", 4, 1), &stack("Passer", 7, 2)).unwrap_err(),
            Error::MissingTriple
        );
        for (graph, code, amounts) in [
            (f.support(), "wound R0shield U1thorn D1heal", vec![3, 3, 1]),
            (f.donor(false), "hurt R0expose U1shot", vec![3, 2]),
            (f.donor(true), "hurt R0expose U1shot", vec![3, 3]),
            (
                f.build.clone(),
                "wound R0shield U1thorn D1heal R1expose U4shot",
                vec![3, 3, 1, 3, 3],
            ),
        ] {
            assert!(Draft::parse_code(code).unwrap().matches_graph(&graph));
            assert_eq!(
                graph.nodes[1..]
                    .iter()
                    .map(|n| n.amount)
                    .collect::<Vec<_>>(),
                amounts
            );
        }
        let blocked = &f.beats()[3].waves[0][0].consumed[0];
        assert_eq!((blocked.charges, blocked.absorbed), (2, 2));
        let exposed = &f.beats()[5].waves[0][0].consumed[0];
        assert_eq!((exposed.charges, exposed.absorbed), (1, 0));
        assert_eq!(f.report.winner, Some(0));
        assert_eq!(f.report.replay.seed, 177);
        let events: Vec<Vec<_>> = f
            .beats()
            .iter()
            .map(|b| {
                b.waves
                    .iter()
                    .flatten()
                    .map(|e| {
                        (
                            f.report.details[&e.id].kind,
                            e.target.0,
                            e.node.map(|id| f.node(id).key.as_str()),
                            e.hp_delta,
                        )
                    })
                    .collect()
            })
            .collect();
        assert_eq!(
            events,
            [
                vec![(Strike, 2, None, -2), (Strike, 3, None, -2)],
                vec![
                    (Activate, 1, Some("wound"), 0),
                    (Grant, 2, Some("shield"), 0)
                ],
                vec![(Grant, 2, Some("thorn"), 0)],
                vec![(Strike, 2, None, 0), (Strike, 3, None, -2)],
                vec![(Heal, 2, Some("heal"), 1), (Grant, 3, Some("expose"), 0)],
                vec![(Hit, 3, Some("shot"), -6), (Death, 3, Some("shot"), 0)],
            ]
        );
        for (b, (front, foe)) in
            f.beats()
                .iter()
                .zip([(2, 3), (2, 3), (2, 3), (2, 1), (3, 1), (3, 0)])
        {
            assert_eq!(
                b.hp,
                [(SourceId(1), 3), (SourceId(2), front), (SourceId(3), foe)]
            );
        }
        assert_eq!(
            f.beats()[4]
                .statuses
                .iter()
                .map(|s| s.charges)
                .collect::<Vec<_>>(),
            [1, 3, 3]
        );
    }

    #[test]
    fn switching_triggers_preserves_both_drafts() {
        let f = Fixture::load();
        let mut r = Run::start(&f, "fusion");
        assert!(!r.ally);
        assert_eq!(r.current_draft().trigger, "hurt");
        r.current_draft_mut().edges = r
            .current_draft()
            .attach_single(0, Direction::Up, "heal")
            .unwrap()
            .edges;
        assert!(r.current_draft().contains_key("heal"));

        // Switch to Ally Hurt, place Expose, switch back -> Heal is still on Hurt.
        r.ally = true;
        assert_eq!(r.current_draft().trigger, "wound");
        assert!(!r.current_draft().contains_key("expose"));
        r.current_draft_mut().edges = r
            .current_draft()
            .attach_single(1, Direction::Right, "expose")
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
        for (index, root, absorbed) in [
            (3, f.node_id_for_key("shield"), 2),
            (5, f.node_id_for_key("expose"), 0),
        ] {
            let beat = &f.beats()[index];
            let hit = &beat.waves[0][0];
            let [spend] = hit.consumed.as_slice() else {
                panic!("expected one application")
            };
            let old = f.beats()[index - 1]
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
            if absorbed > 0 {
                assert_eq!(old.charges - left, spend.charges);
            } else {
                assert_eq!(spend.charges, 1);
                assert_eq!(left, 0);
            }
        }
    }

    #[test]
    fn restore_keeps_the_same_graph_and_recording_and_rejects_old_version() {
        let f = Fixture::load();
        let mut r = Run::start(&f, "block");
        let trace = r.recording(&f).unwrap();
        assert!(trace.graphs.contains(&f.build));
        assert_eq!(r.beat, 4);
        r.beat += 1;
        r.advance(&f);
        let saved = r.save(&f);
        let mut restored = Run::restore(&f, "shop", &saved);
        assert_eq!(restored.screen, Screen::Next);
        restored.fight(true);
        assert_eq!(restored.recording(&f).unwrap(), trace);
        assert_eq!(Run::restore(&f, "shop", "bad").screen, Screen::Shop);
        // Old v1 checkpoint starts fresh.
        let old = saved.replacen("[3,", "[1,", 1);
        assert_eq!(Run::restore(&f, "shop", &old).screen, Screen::Shop);
    }
}
