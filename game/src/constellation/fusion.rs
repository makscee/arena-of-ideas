//! Fusion input and presentation. A single candidate drives preview and drop.
//! Geometry is stable throughout a gesture, independent of the preview graph.
mod layout;
mod paint;
pub mod review;
mod workspace;
#[cfg(test)]
use crate::rules::STUDY_ABILITIES;
use crate::{
    DragState, Session, captions, card, graph,
    rules::{self, Draft, OpenSlot, PlacedNode, display_name},
    shop,
    theme::{self, Probe, tokens as t},
};
use arena_core::constellation::{Graph, graph::Completion};
use bevy_egui::egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use graph::{grid::Grid, tree};
use layout::Page;
use std::collections::BTreeMap;
pub use workspace::{Outcome, Workspace};

pub type Pointer = (String, f32, f32, bool);
#[derive(Default)]
pub struct Editor {
    pub preview: crate::read::Preview,
    left: usize,
    pub probe: serde_json::Value,
    last_tap: Option<(String, f64)>,
    settle: Option<(f64, BTreeMap<String, Pos2>)>,
    camera: Option<(Draft, Grid)>,
    playback: Option<(f64, bool)>,
    last_positions: BTreeMap<String, Pos2>,
}

#[derive(Clone, Debug)]
enum Target {
    Board(String),
    Item(String),
    Port(OpenSlot),
    Shelf,
}
impl Target {
    fn id(&self) -> String {
        match self {
            Self::Board(k) => format!("node-{k}"),
            Self::Item(k) => format!("item-{k}"),
            Self::Port(o) => format!("slot-{}-{}", o.parent_key, rules::dir_code(o.dir)),
            Self::Shelf => "return".into(),
        }
    }
    fn key(&self) -> Option<&str> {
        match self {
            Self::Board(k) | Self::Item(k) => Some(k),
            Self::Port(o) => Some(&o.parent_key),
            _ => None,
        }
    }
}
struct Board {
    page: Page,
    grid: Grid,
    d: Draft,
    slots: Vec<OpenSlot>,
    targets: Vec<(Target, Rect)>,
    shelf: Vec<&'static str>,
}
impl Board {
    fn new(s: &mut Workspace, r: Rect) -> Self {
        let d = Draft::from_graph(s.fusion.graph());
        let shelf = d.remaining(&s.keys());
        let (mut slots, _) = d.open_and_blocked();
        let page = Page::with_shelf(r, s.pieces.len());
        let grid = match &s.editor.camera {
            Some((prior, grid)) if *prior == d && grid.area == page.board => grid.clone(),
            prior => {
                let mut grid =
                    Grid::editor_with_inventory(page.board, page.size, &d, &slots, &shelf);
                if let Some((old, previous)) = prior
                    && old.trigger == d.trigger
                    && !d.edges.is_empty()
                {
                    previous.retain_camera(&mut grid);
                }
                s.editor.camera = Some((d.clone(), grid.clone()));
                grid
            }
        };
        // Picking a branch cannot target itself or one of its descendants.
        // Keep the other ports in the same order for painting and hit testing.
        if let Some(i) = s.picked.as_deref().and_then(|k| d.index_of_key(k)) {
            let rest = d.remove_branch(i);
            slots.retain(|o| rest.contains_key(&o.parent_key));
        }
        let mut targets = Vec::new();
        for n in d.placed_unchecked() {
            targets.push((
                Target::Board(n.key.clone()),
                Rect::from_center_size(grid.at(n.x, n.y), Vec2::splat(t::touch_size())),
            ));
        }
        for o in &slots {
            targets.push((Target::Port(o.clone()), grid.slot(o, &slots)));
        }
        for (i, key) in shelf.iter().enumerate() {
            targets.push((Target::Item(key.to_string()), page.shelf_cell(i)));
        }
        if let Some(tray) = page.return_area(shelf.len()) {
            targets.push((Target::Shelf, tray));
        }
        Self {
            page,
            grid,
            d,
            slots,
            targets,
            shelf,
        }
    }
    fn visible(&self, t: &Target, held: Option<&str>) -> bool {
        match t {
            Target::Port(_) => !self.shelf.is_empty() || held.is_some(),
            Target::Shelf => held.is_some_and(|k| self.d.contains_key(k)),
            _ => true,
        }
    }
    fn hit(&self, pos: Pos2, held: Option<&str>) -> Option<&Target> {
        self.targets
            .iter()
            .find(|(t, r)| self.visible(t, held) && r.contains(pos))
            .map(|(t, _)| t)
    }
    fn snap(&self, drag: &DragState) -> Option<Target> {
        let key = &drag.key;
        let pos = tip(drag);
        let rest = self.detached(key);
        let slots = rest.open_and_blocked().0;
        let distance = |at: Pos2| ((pos - at) / self.grid.pitch).length();
        let spots = slots.iter().filter_map(|o| {
            let rect = self.grid.slot(o, &slots);
            let mut dist = distance(rect.center());
            // Touch normally aims with the lifted piece. A finger centred on
            // a named port can also address it directly. Compare both before
            // choosing a parent, including the two halves of a shared cell.
            if drag.is_touch && rect.contains(drag.current_pos) {
                dist = dist.min(((drag.current_pos - rect.center()) / self.grid.pitch).length());
            }
            let target = Target::Port(o.clone());
            (dist < t::magnet_distance()).then_some((dist, target))
        });
        let swaps = self.targets.iter().filter_map(|(target, r)| {
            let dist = distance(r.center());
            (matches!(target,Target::Board(k) if k!=key) && dist < t::tree_swap())
                .then(|| (dist, target.clone()))
        });
        spots
            .chain(swaps)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, target)| target)
    }
    fn detached(&self, key: &str) -> Draft {
        self.d
            .index_of_key(key)
            .map(|i| self.d.remove_branch(i))
            .unwrap_or_else(|| self.d.clone())
    }
    fn change(&self, key: &str, target: &Target) -> Result<Draft, String> {
        let next = match target {
            Target::Port(o) => self.d.move_branch(key, &o.parent_key, o.dir)?,
            Target::Board(other) => self.d.swap(key, other)?,
            Target::Shelf | Target::Item(_) => self
                .d
                .index_of_key(key)
                .map(|i| self.d.remove_branch(i))
                .unwrap_or_else(|| self.d.clone()),
        };
        Ok(next)
    }
    fn commit(&self, s: &mut Workspace, d: Draft, now: f64, keyboard: bool) {
        if d != self.d {
            s.undo.push(s.fusion.clone());
            s.replace(&d);
            if !s.reduced_motion {
                s.editor.settle = Some((now, s.editor.last_positions.clone()));
                s.editor.playback = (self.d.edges.len() < s.pieces.len()
                    && d.edges.len() == s.pieces.len())
                .then_some((now + t::tree_delay() as f64, false));
            }
            if keyboard {
                s.pending_focus = Some(
                    d.remaining(&s.keys())
                        .first()
                        .map(|k| format!("item-{k}"))
                        .unwrap_or_else(|| "confirm".into()),
                );
            }
        }
        s.editor.last_tap = None;
        s.picked = None;
        s.selected_node = None;
        s.message = None;
    }
    fn tap(&self, s: &mut Workspace, target: &Target, now: f64, keyboard: bool) {
        let id = target.id();
        let twice = !keyboard
            && s.editor
                .last_tap
                .as_ref()
                .is_some_and(|(prev, then)| *prev == id && now - then < t::tap_interval() as f64);
        s.editor.last_tap = Some((id, now));
        s.message = None;
        if let Target::Board(k) = target {
            if self.d.trigger == *k {
                s.selected_node = (s.selected_node.as_ref() != Some(k)).then(|| k.clone());
                s.picked = None;
                return;
            }
            if twice {
                self.commit(
                    s,
                    self.d.remove_branch(self.d.index_of_key(k).unwrap()),
                    now,
                    keyboard,
                );
                return;
            }
        }
        if let Some(key) = s.picked.as_deref() {
            if target.key() == Some(key) && !matches!(target, Target::Port(_)) {
                s.picked = None;
                s.selected_node = None;
                return;
            }
            if !matches!(target, Target::Item(_)) || self.d.contains_key(key) {
                match self.change(key, target) {
                    Ok(d) => self.commit(s, d, now, keyboard),
                    Err(why) => s.message = Some(why),
                }
                return;
            }
        }
        match target {
            Target::Board(k) | Target::Item(k) => {
                s.picked = Some(k.clone());
                s.selected_node = self.d.contains_key(k).then(|| k.clone());
                s.editor.playback = None;
                if keyboard {
                    s.pending_focus = self
                        .targets
                        .iter()
                        .find(|(t, _)| matches!(t, Target::Port(_)) && self.change(k, t).is_ok())
                        .map(|(t, _)| t.id());
                }
            }
            Target::Port(o) => s.selected_node = Some(o.parent_key.clone()),
            Target::Shelf => s.selected_node = None,
        }
    }
    fn input(
        &mut self,
        ui: &mut Ui,
        s: &mut Workspace,
        p: &mut Probe,
        events: Vec<Pointer>,
        now: f64,
    ) {
        let mut activated = None;
        let enter = ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));
        for (target, r) in &self.targets {
            if !self.visible(target, held(s)) {
                continue;
            }
            let response = theme::hit(ui, p, &target.id(), *r, Sense::click_and_drag());
            if response.has_focus() && ui.input(|i| !i.pointer.any_down()) {
                theme::focus_ring(ui, *r, t::corner(), &response);
            }
            if enter && response.clicked() {
                activated = Some(target);
            }
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        if let Some(t) = activated {
            self.tap(s, t, now, true);
            return;
        }
        if ui.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace))
            && s.picked.is_some()
        {
            self.tap(s, &Target::Shelf, now, true);
            return;
        }
        self.pointers(s, events, now);
    }
    fn pointers(&mut self, s: &mut Workspace, events: Vec<Pointer>, now: f64) {
        for (phase, x, y, touch) in events {
            let pos = pos2(x, y);
            match phase.as_str() {
                "down" => {
                    s.message = None;
                    let Some(target) = self.hit(pos, held(s)) else {
                        s.picked = None;
                        s.selected_node = None;
                        continue;
                    };
                    let key = match target {
                        Target::Board(k) | Target::Item(k) if k != &self.d.trigger => k.clone(),
                        _ => String::new(),
                    };
                    s.drag = Some(DragState {
                        from_board_idx: self.d.index_of_key(&key),
                        key,
                        start_pos: pos,
                        current_pos: pos,
                        active: false,
                        is_touch: touch,
                    });
                }
                "move" | "up" => {
                    let Some(drag) = s.drag.as_mut() else {
                        continue;
                    };
                    drag.current_pos = pos;
                    if !drag.active
                        && !drag.key.is_empty()
                        && drag.start_pos.distance(pos) > t::drag_threshold()
                    {
                        drag.active = true;
                        s.editor.playback = None;
                    }
                    if phase == "up" {
                        let drag = s.drag.take().unwrap();
                        if drag.active {
                            if at_home(&drag) {
                                continue;
                            }
                            let key = &drag.key;
                            let dest = self.snap(&drag).unwrap_or(Target::Shelf);
                            match self.change(key, &dest) {
                                Ok(next) => self.commit(s, next, now, false),
                                Err(why) => s.message = Some(why),
                            }
                        } else if let Some(target) = self.hit(drag.start_pos, held(s))
                            && self
                                .hit(pos, held(s))
                                .is_some_and(|other| other.id() == target.id())
                        {
                            self.tap(s, target, now, false);
                        }
                        // A second gesture may already be queued for this frame.
                        if !self.d.matches_graph(s.fusion.graph()) {
                            *self = Self::new(s, self.page.screen);
                        }
                    }
                }
                _ => s.drag = None,
            }
        }
    }
}
// Measure from the press itself. The lifted touch icon can be a whole row away.
fn at_home(d: &DragState) -> bool {
    d.start_pos.distance(d.current_pos) <= t::drag_home()
}
fn tip(d: &DragState) -> Pos2 {
    d.current_pos - vec2(0., if d.is_touch { t::touch_lift() } else { 0. })
}
fn held(s: &Workspace) -> Option<&str> {
    s.drag
        .as_ref()
        .filter(|d| d.active && !at_home(d))
        .map(|d| d.key.as_str())
        .or(s.picked.as_deref())
}

pub fn show_fusion(ui: &mut Ui, s: &mut Session, p: &mut Probe, r: Rect, events: Vec<Pointer>) {
    if s.workspace
        .as_ref()
        .is_none_or(|w| !s.run.current_draft().matches_graph(w.fusion.graph()))
    {
        s.workspace = Some(Workspace::guided(s));
    }
    let w = s.workspace.as_mut().unwrap();
    let result = w.show(
        ui,
        p,
        &mut s.assets,
        r.expand(t::page_pad()),
        events,
        s.reduced_motion,
    );
    for (hero, at, radius, alpha) in w.portraits() {
        let id = w.parents.iter().find(|(_, e)| e.hero == hero).unwrap().0;
        s.portraits.push((id, at, radius, alpha));
    }
    s.run.ally = w.fusion.graph().owner == w.parents[0].0;
    *s.run.current_draft_mut() = Draft::from_graph(w.fusion.graph());
    if let Some(result) = result {
        match result {
            Outcome::Confirmed(_) => s.run.confirm(),
            Outcome::Cancelled => s.run.cancel_fusion(&s.f),
        }
        s.clear_fusion_ephemeral();
    }
}
pub fn display(ui: &Ui, s: &mut Session, p: &mut Probe, r: Rect, g: &Graph) {
    graph::paint_graph(ui, p, &mut s.assets, r, &graph::GraphSpec::full(g));
}
impl Board {
    fn controls(&self, ui: &mut Ui, s: &mut Workspace, p: &mut Probe, now: f64) -> Option<Outcome> {
        let page = &self.page;
        page.heading(ui, p, s);
        for i in 0..2 {
            if page.starter(ui, p, s, i) {
                s.undo.push(s.fusion.clone());
                s.fusion.switch();
                s.reset_input();
                return None;
            }
        }
        let left = s.editor.left;
        let primary = if left == 0 {
            "Fuse".into()
        } else {
            format!("{left} left to place")
        };
        for (id, label, enabled) in [
            (
                "confirm",
                primary.as_str(),
                self.shelf.is_empty() && s.drag.is_none(),
            ),
            ("undo", "Undo", !s.undo.is_empty()),
            ("clear", "Clear", !self.d.edges.is_empty()),
            ("read-build", "Rules", true),
            ("cancel", "Cancel", true),
        ] {
            if page.button(ui, p, id, label, enabled) {
                match id {
                    "confirm" => {
                        return s.fusion.confirm().ok().map(|u| Outcome::Confirmed(u.graph));
                    }
                    "cancel" => return Some(Outcome::Cancelled),
                    "clear" => self.commit(s, Draft::empty(&self.d.trigger), now, false),
                    "read-build" => s.read_open = true,
                    _ => {
                        s.fusion = s.undo.pop().unwrap();
                        s.reset_input();
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    // Explore each reachable arrangement once, regardless of placement order.
    fn layouts(d: &Draft, seen: &mut BTreeSet<Vec<(String, i32, i32)>>) {
        let nodes = d.placed_unchecked();
        let mut signature = nodes
            .iter()
            .map(|n| (n.key.clone(), n.x, n.y))
            .collect::<Vec<_>>();
        signature.sort();
        if !seen.insert(signature) {
            return;
        }
        let (slots, _) = d.open_and_blocked();
        for (w, h) in [
            (320., 568.),
            (375., 667.),
            (390., 720.),
            (960., 600.),
            (1280., 760.),
        ] {
            let page = Page::new(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
            let grid = Grid::editor(page.board, page.size, d, &slots);
            let mut used = Vec::new();
            for cell in nodes
                .iter()
                .map(|n| Rect::from_center_size(grid.at(n.x, n.y), Vec2::splat(t::touch_size())))
                .chain(slots.iter().map(|slot| grid.slot(slot, &slots)))
            {
                assert!(
                    cell.size().min_elem() >= t::touch_size() - 0.01
                        && page.board.expand(0.01).contains_rect(cell),
                    "{w} {d:?} {cell:?} {:?}",
                    page.board
                );
                assert!(
                    !used
                        .iter()
                        .any(|other| cell.shrink(0.01).intersects(*other)),
                    "{w} {d:?} {cell:?} {used:?}"
                );
                used.push(cell);
            }
        }
        for slot in slots {
            for key in d.remaining(&STUDY_ABILITIES) {
                if let Ok(next) = d.attach_single(slot.parent, slot.dir, key) {
                    layouts(&next, seen);
                }
            }
        }
    }

    #[test]
    fn return_area_follows_a_full_or_partly_filled_shelf_row() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(320., 568.));
        for (total, occupied) in [(6, 5), (7, 6), (11, 10)] {
            let page = Page::with_shelf(screen, total);
            let area = page.return_area(occupied).unwrap();
            assert!(area.contains(page.shelf_cell(occupied).center()));
            assert!(page.shelf.contains_rect(area));
            for i in 0..occupied {
                assert!(!area.intersect(page.shelf_cell(i)).is_positive());
            }
        }
        assert!(Page::new(screen).return_area(5).is_none());
    }

    #[test]
    fn editor_targets_fit() {
        for key in ["hurt", "wound"] {
            layouts(&Draft::empty(key), &mut BTreeSet::new());
        }
    }
}
#[cfg(test)]
mod rendering {
    use super::*;
    use bevy_egui::egui::{CentralPanel, Context, Frame, RawInput};

    #[test]
    fn guided_and_wide_builds_show_every_name_and_arrow() {
        for (w, h) in [
            (320., 568.),
            (375., 667.),
            (390., 720.),
            (960., 600.),
            (1280., 760.),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let mut s = Session::new("fusion", "");
            s.run.ally = true;
            let ctx = Context::default();
            let input = RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run(input.clone(), theme::ensure_fonts);
            for code in [
                "wound R0shield U1thorn D1heal",
                "wound R0shield U1thorn D1heal R1expose",
                "wound R0shield U1thorn D1heal R1expose U4shot",
                "wound R0shield R1thorn R2shot L0expose D4heal",
            ] {
                let d = Draft::parse_code(code).unwrap();
                *s.run.current_draft_mut() = d.clone();
                let mut probe = Probe::default();
                let _ = ctx.run(input.clone(), |ctx| {
                    theme::ensure_fonts(ctx);
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        probe = Probe::default();
                        probe.push_panel(screen);
                        show_fusion(ui, &mut s, &mut probe, screen.shrink(t::page_pad()), vec![]);
                    });
                });
                let text = probe
                    .text_rects
                    .iter()
                    .map(|t| t.0.as_str())
                    .collect::<Vec<_>>();
                for (_, _, key) in &d.edges {
                    let title = card::name(key, s.f.amount_for_key(key, true, false));
                    assert!(
                        text.contains(&title.as_str()),
                        "{w} {code} missing {title}: {text:?}"
                    );
                }
                if d.matches_graph(&s.f.build) {
                    for event in ["once", "block"] {
                        assert_eq!(
                            text.iter().filter(|w| w.ends_with(event)).count(),
                            2,
                            "{w} {code} {event}: {text:?}"
                        );
                    }
                }
            }
        }
    }
}
