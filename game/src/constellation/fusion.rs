//! Fusion input and presentation. A single candidate drives preview and drop.
//! Geometry is stable throughout a gesture, independent of the preview graph.
mod layout;
mod paint;
use crate::{
    DragState, Session,
    battle::BATTLE_UNITS,
    captions, card, graph,
    model::Fixture,
    rules::{self, Draft, OpenSlot, PlacedNode, STUDY_ABILITIES, display_name},
    shop,
    theme::{self, Probe, tokens as t},
};
use arena_core::constellation::{Direction, Graph, graph::Completion};
use bevy_egui::egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use layout::{Grid, Page, word};
use std::collections::BTreeMap;

pub type Pointer = (String, f32, f32, bool);
#[derive(Default)]
pub struct Editor {
    pub probe: serde_json::Value,
    last_tap: Option<(String, f64)>,
    settle: Option<(f64, BTreeMap<String, Pos2>)>,
    lift: Option<f64>,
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
    fn new(s: &Session, r: Rect) -> Self {
        let d = s.run.current_draft().clone();
        let shelf = d.remaining(&STUDY_ABILITIES);
        let (slots, _) = d.open_and_blocked();
        let page = Page::new(r, &d, &slots);
        let grid = Grid::new(page.board, &d, &slots, true);
        let mut targets = Vec::new();
        for n in d.placed_unchecked() {
            targets.push((Target::Board(n.key.clone()), grid.hit(&n)));
        }
        for o in &slots {
            targets.push((Target::Port(o.clone()), grid.slot(o, &slots)));
        }
        for (i, key) in shelf.iter().enumerate() {
            targets.push((Target::Item(key.to_string()), page.shelf_cell(i)));
        }
        let mut tray = page.shelf;
        if !shelf.is_empty() {
            tray.min.x = page.shelf_cell(shelf.len() - 1).right();
        }
        if tray.width() >= t::touch_size() {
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
    fn snap(&self, s: &Session, key: &str, pos: Pos2) -> Option<&Target> {
        if let Some(t) = self.hit(pos, Some(key)) {
            return Some(t);
        }
        self.targets
            .iter()
            .filter_map(|(target, r)| {
                if !matches!(target, Target::Port(_)) {
                    return None;
                }
                let dist = ((pos - r.center()) / self.grid.pitch).length();
                (dist <= t::magnet_distance() && self.change(&s.f, key, target).is_ok())
                    .then_some((dist, target))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, target)| target)
    }
    fn change(&self, f: &Fixture, key: &str, target: &Target) -> Result<Draft, String> {
        let next = match target {
            Target::Port(o) => self.d.move_branch(key, &o.parent_key, o.dir)?,
            Target::Board(other) => self.d.swap(key, other)?,
            Target::Shelf | Target::Item(_) => self
                .d
                .index_of_key(key)
                .map(|i| self.d.remove_branch(i))
                .unwrap_or_else(|| self.d.clone()),
        };
        f.editor(&next)
            .map_err(|why| format!("Cannot place here ({why:?})"))?;
        Ok(next)
    }
    fn commit(&self, s: &mut Session, d: Draft, now: f64, keyboard: bool) {
        if d != self.d {
            s.undo.push(s.run.clone());
            *s.run.current_draft_mut() = d;
            if !s.reduced_motion {
                let positions = self
                    .targets
                    .iter()
                    .filter_map(|(t, r)| match t {
                        Target::Board(k) | Target::Item(k) => Some((k.clone(), r.center())),
                        _ => None,
                    })
                    .collect();
                s.editor.settle = Some((now, positions));
            }
            if keyboard {
                s.pending_focus = Some(
                    s.run
                        .current_draft()
                        .remaining(&STUDY_ABILITIES)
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
    fn tap(&self, s: &mut Session, target: &Target, now: f64, keyboard: bool) {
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
                match self.change(&s.f, key, target) {
                    Ok(d) => self.commit(s, d, now, keyboard),
                    Err(why) => s.message = Some((why, true)),
                }
                return;
            }
        }
        match target {
            Target::Board(k) | Target::Item(k) => {
                s.picked = Some(k.clone());
                s.selected_node = self.d.contains_key(k).then(|| k.clone());
                s.editor.lift = Some(now);
                if keyboard {
                    s.pending_focus = self
                        .targets
                        .iter()
                        .find(|(t, _)| {
                            matches!(t, Target::Port(_)) && self.change(&s.f, k, t).is_ok()
                        })
                        .map(|(t, _)| t.id());
                }
            }
            Target::Port(o) => s.selected_node = Some(o.parent_key.clone()),
            Target::Shelf => s.selected_node = None,
        }
    }
    fn input(&self, ui: &mut Ui, s: &mut Session, p: &mut Probe, events: Vec<Pointer>, now: f64) {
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
        for (phase, x, y, touch) in events {
            let pos = pos2(x, y);
            match phase.as_str() {
                "down" => {
                    let Some(target) = self.hit(pos, held(s)) else {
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
                        s.editor.lift = Some(now);
                    }
                    if phase == "up" {
                        let drag = s.drag.take().unwrap();
                        if drag.active {
                            let key = &drag.key;
                            let dest = self.snap(s, key, pos).unwrap_or(&Target::Shelf);
                            let next = self
                                .change(&s.f, key, dest)
                                .or_else(|_| self.change(&s.f, key, &Target::Shelf))
                                .expect("returning a branch is legal");
                            self.commit(s, next, now, false);
                        } else if let Some(target) = self.hit(drag.start_pos, held(s))
                            && self
                                .hit(pos, held(s))
                                .is_some_and(|other| other.id() == target.id())
                        {
                            self.tap(s, target, now, false);
                        }
                        return;
                    }
                }
                _ => s.drag = None,
            }
        }
    }
}
fn held(s: &Session) -> Option<&str> {
    s.drag
        .as_ref()
        .filter(|d| d.active)
        .map(|d| d.key.as_str())
        .or(s.picked.as_deref())
}

pub fn show_fusion(ui: &mut Ui, s: &mut Session, p: &mut Probe, r: Rect, events: Vec<Pointer>) {
    let now = ui.input(|i| i.time);
    let mut board = Board::new(s, r);
    board.input(ui, s, p, events, now);
    if *s.run.current_draft() != board.d {
        board = Board::new(s, r);
    }
    board.paint(ui, s, p, now);
    board.controls(ui, s, p, now);
}
pub fn display(ui: &Ui, s: &mut Session, p: &mut Probe, r: Rect, g: &Graph) {
    let d = Draft::from_graph(g);
    let grid = Grid::new(r, &d, &[], false);
    paint::draw_graph(ui, s, p, &grid, g, &graph::EditStyle::default());
    layout::labels(
        ui,
        p,
        &grid,
        &d.placed_unchecked(),
        g,
        Vec::new(),
        false,
        None,
    );
}

impl Board {
    fn controls(&self, ui: &mut Ui, s: &mut Session, p: &mut Probe, now: f64) {
        let page = &self.page;
        let pad = t::section_gap();
        if theme::button(ui, p, page.tune, "tune", "Tune", t::paper(), true, false) {
            s.tune = true;
        }
        let show_details =
            page.inspect == page.parents && (held(s).is_some() || s.selected_node.is_some());
        if show_details
            && theme::hit(ui, p, "dismiss-ability", page.inspect, Sense::click()).clicked()
        {
            s.selected_node = None;
            s.picked = None;
            s.message = None;
        }
        let width = (page.parents.width() - pad) * 0.5;
        for (i, (ally, unit)) in [(true, BATTLE_UNITS[1]), (false, shop::DIGGER)]
            .into_iter()
            .enumerate()
        {
            let r = Rect::from_min_size(
                page.parents.min + vec2(i as f32 * (width + pad), 0.),
                vec2(width, page.parents.height()),
            );
            if show_details {
                continue;
            }
            if shop::portrait(ui, s, p, r, unit, Some(ally == s.run.ally)) && ally != s.run.ally {
                s.undo.push(s.run.clone());
                s.run.ally = ally;
                s.clear_fusion_ephemeral();
            }
        }
        let count = self.shelf.len();
        let primary = if count == 0 {
            "Fuse".into()
        } else {
            format!("Fuse · {count} to place")
        };
        let area = page.actions;
        for (i, (id, label, enabled)) in [
            ("confirm", primary.as_str(), count == 0),
            ("undo", "Undo", !s.undo.is_empty()),
            ("clear", "Clear", count < STUDY_ABILITIES.len()),
            ("read-build", "Rules", true),
            ("cancel", "Cancel", true),
        ]
        .into_iter()
        .enumerate()
        {
            let (row, col, cols) = if i == 0 {
                (0, 0, 1)
            } else if page.wide {
                (1 + (i - 1) / 2, (i - 1) % 2, 2)
            } else {
                (1, i - 1, 4)
            };
            let pitch = (area.width() + pad) / cols as f32;
            let r = Rect::from_min_size(
                area.min + vec2(col as f32 * pitch, row as f32 * (t::touch_size() + pad)),
                vec2(pitch - pad, t::touch_size()),
            );
            if theme::button(ui, p, r, id, label, t::paper(), enabled, i == 0) {
                match id {
                    "confirm" => {
                        if s.f.editor(&self.d).and_then(|e| e.confirm()).is_ok() {
                            s.run.confirm();
                            s.clear_fusion_ephemeral();
                            s.undo.clear();
                        }
                    }
                    "cancel" => {
                        s.run.cancel_fusion(&s.f);
                        s.clear_fusion_ephemeral();
                        s.undo.clear();
                    }
                    "clear" => self.commit(s, Draft::empty(&self.d.trigger), now, false),
                    "read-build" => s.read_open = true,
                    _ => {
                        s.run = s.undo.pop().unwrap();
                        s.clear_fusion_ephemeral();
                    }
                }
            }
        }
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
            let page = Page::new(
                Rect::from_min_size(Pos2::ZERO, vec2(w, h)).shrink(t::page_pad()),
                d,
                &slots,
            );
            let grid = Grid::new(page.board, d, &slots, true);
            let mut used = Vec::new();
            for cell in nodes
                .iter()
                .map(|n| grid.hit(n))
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
                    for event in ["grant", "block", "apply"] {
                        assert_eq!(
                            text.iter().filter(|w| **w == event).count(),
                            if event == "block" { 2 } else { 1 },
                            "{w} {code} {event}: {text:?}"
                        );
                    }
                }
            }
        }
    }
}
