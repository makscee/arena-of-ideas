//! An editor owns a disposable copy of Shop::draft. Only the host can spend a triple.
use super::*;
use arena_core::constellation::{
    Node, SourceId,
    graph::Fusion,
    roster::{Entry, lab::entry},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Confirmed(Graph),
    Cancelled,
}

pub struct Workspace {
    pub(crate) fusion: Fusion,
    pub(crate) parents: [(SourceId, &'static Entry); 2],
    pub(crate) pieces: Vec<Node>,
    pub(crate) undo: Vec<Fusion>,
    pub(crate) guided: bool,
    pub(crate) editor: Editor,
    pub(crate) picked: Option<String>,
    pub(crate) selected_node: Option<String>,
    pub(crate) drag: Option<DragState>,
    pub(crate) message: Option<String>,
    pub(crate) pending_focus: Option<String>,
    pub(crate) read_open: bool,
    pub(crate) reduced_motion: bool,
    pub(crate) portraits: Vec<(&'static str, Pos2, f32, f32)>,
}

impl Workspace {
    pub fn new(mut fusion: Fusion) -> Self {
        let parents = std::array::from_fn(|_| {
            let parent = (fusion.graph().owner, entry(&fusion.body().hero));
            fusion.switch();
            parent
        });
        let mut all = fusion.clone();
        all.clear();
        Self {
            pieces: all.inventory(),
            fusion,
            parents,
            guided: false,
            editor: Editor::default(),
            undo: vec![],
            picked: None,
            selected_node: None,
            drag: None,
            message: None,
            pending_focus: None,
            read_open: false,
            reduced_motion: false,
            portraits: vec![],
        }
    }

    pub fn portraits(&self) -> impl Iterator<Item = (&'static str, Pos2, f32, f32)> + '_ {
        self.portraits.iter().copied()
    }

    pub(crate) fn reset_input(&mut self) {
        self.editor = Editor::default();
        self.picked = None;
        self.selected_node = None;
        self.drag = None;
        self.message = None;
        self.pending_focus = None;
        self.read_open = false;
    }

    pub(crate) fn keys(&self) -> Vec<&'static str> {
        self.pieces
            .iter()
            .map(|n| rules::entry_spec(&n.key).unwrap().key.as_str())
            .collect()
    }

    // Ability keys are unique within a valid Fusion. The trigger key alone is
    // ambiguous, so always resolve it from the currently selected body.
    pub(crate) fn node(&self, key: &str) -> &Node {
        std::iter::once(&self.fusion.graph().nodes[0])
            .chain(&self.pieces)
            .find(|n| n.key == key)
            .expect("piece in this fusion")
    }

    pub(crate) fn graph(&self, draft: &Draft) -> Graph {
        draft.to_graph(
            self.fusion.graph().owner,
            |k| self.node(k).id,
            |k| self.node(k).amount,
        )
    }

    pub(crate) fn replace(&mut self, draft: &Draft) {
        let mut next = self.fusion.clone();
        next.clear();
        for (parent, dir, key) in &draft.edges {
            next.place(self.node(key).id, next.graph().nodes[*parent].id, *dir)
                .expect("validated local layout");
        }
        self.fusion = next;
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        p: &mut Probe,
        assets: &mut theme::AssetCache,
        screen: Rect,
        events: Vec<Pointer>,
        reduced_motion: bool,
    ) -> Option<Outcome> {
        self.portraits.clear();
        self.reduced_motion = reduced_motion;
        p.pending_focus = self.pending_focus.take();
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            if self.read_open {
                self.read_open = false;
            } else if self.drag.take().is_none() {
                self.picked = None;
                self.selected_node = None;
                self.message = None;
            }
        }
        if self.read_open {
            let g = self.fusion.graph();
            let lines = if self.guided {
                self.editor.preview.rules(g)
            } else {
                crate::read::describe_lines_with_effects(g, false)
            };
            self.read_open = !card::rules_sheet(
                ui,
                assets,
                p,
                screen.shrink(t::page_pad()),
                g,
                &lines,
                self.guided,
            );
            return None;
        }
        let now = ui.input(|i| i.time);
        let mut board = Board::new(self, screen);
        let picked = self.picked.clone();
        board.input(ui, self, p, events, now);
        if self.picked != picked || !board.d.matches_graph(self.fusion.graph()) {
            board = Board::new(self, screen);
        }
        board.paint(ui, self, assets, p, now);
        if self.pending_focus.is_some() {
            ui.ctx().request_repaint();
        }
        board.controls(ui, self, p, now)
    }

    pub(crate) fn guided(s: &Session) -> Self {
        let mut w = Self::new(s.f.fusion.clone());
        w.guided = true;
        w.replace(&s.run.draft_wound);
        w.fusion.switch();
        w.replace(&s.run.draft_hurt);
        if s.run.ally {
            w.fusion.switch();
        }
        w
    }
}
