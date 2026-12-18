mod catalog;
mod gestures;
mod inspect;
mod menu;
mod model;
mod navigation;
mod prototype;
mod render;
mod replace;
mod syntax;
#[cfg(test)]
mod tests;
mod thumbs;
mod tree;
#[cfg(test)]
mod workflow;

use crate::{
    expression::{self, Program},
    playback::Duel,
};
use bevy::prelude::{ResMut, Resource, default};
use bevy_egui::{
    EguiContexts,
    egui::{self, Color32, RichText, Ui, vec2},
};
use catalog::*;
use model::*;
use render::Bindings;
pub(crate) use render::reserve_forms;
use std::collections::{BTreeMap, BTreeSet};

pub const PANEL: f32 = 424.;
pub const WIDE: f32 = 780.;
pub const BOTTOM: f32 = 0.66;
const MINT: Color32 = Color32::from_rgb(112, 226, 207);
const GOLD: Color32 = Color32::from_rgb(255, 209, 127);
const LINK: Color32 = Color32::from_rgb(215, 198, 255);
const QUIET: Color32 = Color32::from_rgb(170, 186, 202);
const INK: Color32 = Color32::from_rgb(19, 23, 29);
const SURFACE: Color32 = Color32::from_rgb(32, 39, 49);

#[derive(Clone)]
struct Source {
    key: String,
    root: Node,
    path: Path,
    from_picker: bool,
}
impl Source {
    fn node(&self) -> &Node {
        self.root.at(&self.path)
    }
}
#[derive(Clone)]
enum Menu {
    Options,
    Reorder,
    Keypad,
    Pick(Action),
    Source(Source),
    Save,
    Rename(String),
}

#[derive(Default)]
struct History {
    past: Vec<Doc>,
    future: Vec<Doc>,
}
impl History {
    fn push(&mut self, old: Doc) {
        if self.past.len() >= 80 {
            self.past.remove(0);
        }
        self.past.push(old);
        self.future.clear();
    }
}

struct Edit {
    before: Doc,
    history: History,
    key: String,
    context: Node,
    path: Path,
    from_picker: bool,
}

#[derive(Resource)]
pub struct Lab {
    pub open: bool,
    pub clock: f32,
    pub copy: f32,
    paused: bool,
    prototype_open: bool,
    prototype: Option<prototype::Editor>,
    code: tree::Code,
    visit: Option<replace::Visit>,
    pub program: Program,
    pub focus: f32,
    bindings: Bindings,
    doc: Doc,
    history: History,
    side: usize,
    path: Path,
    menus: Vec<Menu>,
    kept: Option<Path>,
    folded: BTreeSet<Path>,
    gesture: Option<gestures::Gesture>,
    candidate: Option<(Doc, Path)>,
    edit: Option<Edit>,
    picked: String,
    slot_index: usize,
    search: String,
    category: String,
    recent: Vec<String>,
    buffer: String,
    exposed: Vec<Path>,
    error: String,
    status: String,
    thumbnails: thumbs::Cache,
    scroll_target: Option<Path>,
}
impl Default for Lab {
    fn default() -> Self {
        let doc = Doc::default();
        let (program, bindings) = doc.render().unwrap();
        Self {
            doc,
            program,
            bindings,
            open: false,
            clock: 0.,
            copy: -1.,
            paused: false,
            prototype_open: false,
            prototype: None,
            code: default(),
            visit: None,
            focus: 0.,
            history: default(),
            side: 0,
            path: vec![],
            menus: vec![],
            kept: None,
            folded: default(),
            gesture: None,
            candidate: None,
            edit: None,
            picked: String::new(),
            slot_index: 0,
            search: String::new(),
            category: String::new(),
            recent: vec![],
            buffer: String::new(),
            exposed: vec![],
            error: String::new(),
            status: String::new(),
            thumbnails: default(),
            scroll_target: None,
        }
    }
}
impl Lab {
    fn show(&mut self, rendered: (Program, Bindings)) {
        (self.program, self.bindings) = rendered;
    }
    fn preview(&self, doc: &Doc) -> Result<(Program, Bindings), String> {
        let Some(edit) = &self.edit else {
            return doc.render();
        };
        // Check the real call graph before previewing only this occurrence.
        doc.render()?;
        let mut view = edit.before.clone();
        for (k, s) in &doc.lib {
            view.lib.entry(k.clone()).or_insert_with(|| s.clone());
        }
        let mut root = edit.context.clone();
        let args = &doc.roots[self.side].at(&edit.path).args;
        let draft = doc.lib[&edit.key].body.as_ref().unwrap();
        *root.at_mut(&edit.path) = draft.bind(args);
        view.roots[self.side] = root;
        view.render()
    }
    fn spin_axis(&self) -> bool {
        self.picked == "Spin"
            && matches!(self.menus.last(), Some(Menu::Pick(Action::Wrap)))
            && matches!(self.selected().op.as_str(), "Disc" | "Ring")
    }
    fn clear_menu(&mut self) {
        self.finish_replace(false);
        if self.candidate.take().is_some() {
            self.show(self.preview(&self.doc).unwrap());
        }
        self.menus.clear();
        self.error.clear();
        self.focus = 0.;
        self.copy = -1.;
        self.picked.clear();
    }
    fn dismiss(&mut self) {
        self.clear_menu();
        self.kept = None;
        self.status.clear();
    }
    fn travel(&mut self, redo: bool) {
        self.dismiss();
        self.code.typing = None;
        self.thumbnails = default();
        let h = &mut self.history;
        let (from, to) = if redo {
            (&mut h.future, &mut h.past)
        } else {
            (&mut h.past, &mut h.future)
        };
        if let Some(doc) = from.pop() {
            to.push(std::mem::replace(&mut self.doc, doc));
            self.reset_view();
            self.show(self.preview(&self.doc).unwrap());
            self.status = if redo { "Redone" } else { "Undone" }.into();
        }
    }
    fn reset_view(&mut self) {
        self.path.clear();
        self.code.precision = None;
        self.code.select = None;
        self.code.hits.clear();
        self.code.fine = false;

        self.folded.clear();
        self.scroll_target = None;
    }
    fn commit(&mut self, mut doc: Doc, path: Path, status: &str) -> bool {
        self.sync_text(&mut doc);
        self.code.typing = None;
        self.code.precision = None;
        self.code.fine = false;
        match self.preview(&doc) {
            Err(err) => {
                self.error = err;
                false
            }
            Ok(rendered) => {
                self.candidate = None;
                self.clear_menu();
                if self.doc != doc {
                    self.history.push(std::mem::replace(&mut self.doc, doc));
                }
                self.show(rendered);
                self.status = status.into();
                self.kept = Some(path.clone());
                self.scroll_target = Some(path.clone());
                self.folded
                    .retain(|p| !p.starts_with(&path) && !path.starts_with(p));
                self.path = path;
                true
            }
        }
    }
    fn replace(&mut self, new: Node, status: &str) {
        let mut doc = self.doc.clone();
        *self.root_mut(&mut doc).at_mut(&self.path) = new;
        self.commit(doc, self.path.clone(), status);
    }
    fn expand(&mut self, src: &Source) {
        let mut root = src.root.clone();
        *root.at_mut(&src.path) = self.doc.expand(src.node());
        let mut doc = self.doc.clone();
        *self.root_mut(&mut doc) = root;
        self.commit(doc, src.path.clone(), "Expanded this copy");
    }
    fn save(&mut self) {
        let name = self.buffer.trim().to_owned();
        if !self.doc.available(&name) {
            self.error = "Choose a free name using letters, digits or _.".into();
            return;
        }
        let (spec, call) = self.extract(&name, &self.exposed);
        let mut doc = self.doc.clone();
        let key = call.op.clone();
        doc.lib.insert(key.clone(), spec);
        *self.root_mut(&mut doc).at_mut(&self.path) = call;
        if let Err(e) = doc.validate_recipes() {
            self.error = e;
            return;
        }
        if self.commit(doc, self.path.clone(), "Saved for this session") {
            // Undo changes the call back, but keeps this new library item.
            // Installing the recipe is independent of travelling through edits.
            for old in self.history.past.iter_mut().rev() {
                old.retain_recipe(&self.doc.lib, &key);
            }
            self.recent.insert(0, key);
        }
    }
    fn start_edit(&mut self, src: Source) {
        let before = self.doc.clone();
        let mut preview = before.clone();
        let mut path = src.path;
        let mut context = src.root;
        if src.from_picker && preview.lib[&context.op].output == Number {
            context = Node::call("Disc", vec![context]);
            path.insert(0, 0);
        }
        preview.roots[self.side] = context.clone();
        self.dismiss();
        self.reset_view();
        self.edit = Some(Edit {
            before,
            history: std::mem::take(&mut self.history),
            context,
            key: src.key,
            path,
            from_picker: src.from_picker,
        });
        preview.text[self.side] = syntax::Text::display(
            self.root_in(&preview),
            &preview.lib,
            self.parameters(&preview),
        );
        self.doc = preview;
        match self.preview(&self.doc) {
            Ok(rendered) => self.show(rendered),
            Err(e) => {
                self.cancel_edit();
                self.error = e;
            }
        }
    }
    fn cancel_edit(&mut self) {
        self.dismiss();
        self.reset_view();
        if let Some(edit) = self.edit.take() {
            self.history = edit.history;
            self.doc = edit.before;
            self.show(self.preview(&self.doc).unwrap());
        }
    }
    fn publish(&mut self, new: bool) {
        if self.text().error.is_some() {
            return;
        }
        let edit = self.edit.as_ref().unwrap();
        let mut out = edit.before.clone();
        let mut spec = self.doc.lib[&edit.key].clone();
        spec.revision += 1;
        let mut path = vec![];
        if new {
            for (k, s) in &self.doc.lib {
                out.lib.entry(k.clone()).or_insert_with(|| s.clone());
            }
            let key = out.new_key();
            spec.name = out.fresh(&spec.name);
            spec.group = "Mine";
            if !edit.from_picker {
                path = edit.path.clone();
                let mut root = edit.context.clone();
                let mut call = self.doc.roots[self.side].at(&path).clone();
                call.op = key.clone();
                *root.at_mut(&path) = call;
                out.roots[self.side] = root;
            }
            out.lib.insert(key, spec);
        } else {
            // Preserve original named ancestors when applying a nested edit.
            let extra = &spec.inputs[out.lib[&edit.key].inputs.len()..];
            for slot in extra {
                for root in &mut out.roots {
                    model::supply(root, &edit.key, slot);
                }
            }
            out.lib = self.doc.lib.clone();
            out.lib.insert(edit.key.clone(), spec);
        }
        if let Err(e) = out
            .validate_recipes()
            .and_then(|_| out.render().map(|_| ()))
        {
            self.error = format!("{e}. Keep the original and save a new recipe.");
            return;
        }
        self.cancel_edit();
        self.commit(
            out,
            path,
            if new {
                "Saved as a new recipe"
            } else {
                "Shared changes applied"
            },
        );
    }
    fn select(&mut self, path: Path) {
        self.dismiss();
        self.path = path;
        self.code.typing = None;
        self.menus.push(Menu::Options);
        self.scroll_target = Some(self.path.clone());
        self.emphasize();
    }
    fn emphasize(&mut self) {
        let mut path = self.path.clone();
        if let Some(edit) = &self.edit {
            path = [edit.path.as_slice(), &path].concat();
        }
        self.focus = loop {
            if let Some(id) = self.bindings.shapes.get(&(self.side, path.clone())) {
                break *id as f32;
            }
            if path.pop().is_none() {
                break 0.;
            }
        };
    }
    pub(crate) fn open_expression(&mut self) {
        self.open = true;
        self.dismiss();
        self.reset_view();
        self.prototype_open = true;
        self.prototype
            .get_or_insert_with(prototype::Editor::new)
            .resume();
    }
    fn panel(&mut self, ui: &mut Ui) {
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(230, 235, 243));
        ui.style_mut().interaction.selectable_labels = false;
        ui.spacing_mut().item_spacing = vec2(5., 4.);
        ui.spacing_mut().button_padding = vec2(7., 6.);
        ui.spacing_mut().interact_size.y = 30.;
        if self.prototype_open {
            let exit = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F4));
            if ui.button("‹ Visual Lab").clicked() || exit {
                self.prototype_open = false;
                if exit {
                    self.open = false;
                }
                self.show(self.doc.render().unwrap());
                self.reset_view();
            } else {
                let mut editor = self.prototype.take().unwrap();
                editor.ui(ui, self);
                self.prototype = Some(editor);
            }
            return;
        }
        if self.edit.is_none()
            && (ui.button("Expression prototype").clicked()
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F4)))
        {
            self.open_expression();
            return;
        }
        self.code.block = self.gesture.is_some();
        self.gestures(ui.ctx());
        let narrow = ui.available_width() < 390.;
        let mut reset = false;
        let mut format = false;
        if narrow {
            ui.spacing_mut().button_padding.x = 5.;
        }
        ui.horizontal(|ui|{
            for (i, label) in ["Left", "Right"].into_iter().enumerate() {
                if ui
                    .add_enabled(
                        self.edit.is_none(),
                        egui::Button::selectable(self.side == i, label),
                    )
                    .clicked()
                {
                    self.dismiss();
                    self.reset_view();
                    self.side = i;
                }
            }
            if ui
                .add_enabled(!self.history.past.is_empty() || self.visit.as_ref().is_some_and(|v|v.before!=self.doc), egui::Button::new("Undo"))
                .clicked()
            {
                self.travel(false);
            }
            if ui
                .add_enabled(!self.history.future.is_empty(), egui::Button::new("Redo"))
                .clicked()
            {
                self.travel(true);
            }
            if !narrow{
                format=ui.button("Format").clicked();
                if self.edit.is_none(){reset=ui.button("Reset").clicked();}
            }
            if ui.button("Duel").clicked(){
                self.cancel_edit();
                self.open=false;
                #[cfg(target_arch="wasm32")]
                tree::web_selection("");
                self.paused=false;
            }
            ui.menu_button("…",|ui|{
                if narrow{
                    if ui.button("Format").clicked(){format=true;ui.close()}
                    if self.edit.is_none()&&ui.button("Reset").clicked(){reset=true;ui.close()}
                }
                if !self.folded.is_empty()&&ui.button("Unfold all").clicked(){
                    self.folded.clear();ui.close();
                }
                ui.set_max_width(240.);
                ui.strong("Visual lab");
                ui.label("Tap a name to inspect it. Type directly or paste code. F6 opens actions at the caret.");
                ui.label("Drag a number sideways. Alt or Fine gives smaller steps. Shift-drag selects text. Escape cancels a drag.");
                ui.label("Replace changes the drawing immediately. Back keeps it. Cancel restores the original.");
                ui.label("Drag the grip beside an active Join child to reorder. Tap it for destinations.");
                ui.label("Drag the clock to seek. Tap it to restart.");
            });
        });
        if format {
            self.format_source(if narrow { 31 } else { 40 })
        }
        if reset {
            self.dismiss();
            self.reset_view();
            let mut doc = self.doc.clone();
            let start = Doc::default();
            doc.roots[self.side] = start.roots[self.side].clone();
            for (key, s) in &doc.lib {
                if let Some(initial) = start.lib.get(key) {
                    for extra in s.inputs.iter().skip(initial.inputs.len()) {
                        model::supply(&mut doc.roots[self.side], key, extra);
                    }
                }
            }
            doc.text[self.side] = start.text[self.side].update(
                &start.roots[self.side],
                &doc.roots[self.side],
                &doc.lib,
                &[],
            );
            self.commit(doc, vec![], "Reset this side");
        }
        if self.edit.is_some() {
            self.edit_header(ui);
        }
        ui.separator();
        let height = ui.available_height();
        let menu = !self.menus.is_empty() || self.gesture.is_some();
        let top = if menu {
            (height - 332.).clamp(68., 260.)
        } else {
            (height
                - if self.text().error.is_some() {
                    90.
                } else {
                    63.
                })
            .max(60.)
        };
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), top),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                self.tree(ui, top);
            },
        );
        if menu && !self.menus.is_empty() {
            egui::Frame::new()
                .fill(SURFACE)
                .corner_radius(10)
                .inner_margin(8)
                .show(ui, |ui| {
                    self.sheet(ui);
                });
        } else if self.gesture.as_ref().is_some_and(|g| g.captured) {
            self.show_trace(ui, self.trace())
        } else if !menu {
            self.guide(ui)
        }
    }
}

pub fn editor(
    mut contexts: EguiContexts,
    mut lab: ResMut<Lab>,
    duel: bevy::prelude::Res<Duel>,
    tuning: bevy::prelude::Res<crate::playback::StrikeTuning>,
) -> bevy::prelude::Result {
    let ctx = contexts.ctx_mut()?;
    if lab.open && !lab.paused {
        lab.clock += ctx.input(|i| i.stable_dt);
    } else if !lab.open && (duel.running(&tuning) || duel.paused) {
        lab.clock = duel.position(&tuning).0;
    } else if !lab.open {
        lab.clock += ctx.input(|i| i.stable_dt) * duel.speed;
    }
    if lab.open {
        let frame = egui::Frame::new().fill(INK).inner_margin(8);
        let rect = if ctx.content_rect().width() >= WIDE {
            egui::SidePanel::right("lab")
                .exact_width(PANEL)
                .resizable(false)
                .frame(frame)
                .show(ctx, |ui| lab.panel(ui))
                .response
                .rect
        } else {
            egui::TopBottomPanel::bottom("lab_small")
                .exact_height(ctx.content_rect().height() * BOTTOM)
                .resizable(false)
                .frame(frame)
                .show(ctx, |ui| lab.panel(ui))
                .response
                .rect
        };
        let mut stage = ctx.content_rect();
        if stage.width() >= WIDE {
            stage.set_right(rect.left())
        } else {
            stage.set_bottom(rect.top())
        }
        let clock_rect = lab.time_controls(ctx, stage);
        if lab.spin_axis() {
            let radius = (stage.width() / 7.4).min(stage.height() * 0.165);
            let dir = if lab.side == 0 { 1. } else { -1. };
            let mut center =
                stage.center() - vec2(dir * radius * crate::playback::HOME, stage.height() * 0.055);
            let mut scale = radius * 0.01;
            let mut angle = 0.;
            for i in 0..lab.path.len() {
                let n = lab.root().at(&lab.path[..i]);
                match n.op.as_str() {
                    "Scale" => scale *= n.args[0].value,
                    "Turn" => angle += n.args[0].value.to_radians(),
                    "Move" => {
                        let delta = egui::emath::Rot2::from_angle(angle)
                            * vec2(n.args[0].value, n.args[1].value);
                        center += vec2(dir * delta.x, -delta.y) * scale;
                    }
                    _ => {}
                }
            }
            let painter = ctx
                .layer_painter(egui::LayerId::new(egui::Order::Foreground, "axis".into()))
                .with_clip_rect(stage);
            for unit in [vec2(1., 0.), vec2(0., 1.)] {
                let segment = [center - unit * 10., center + unit * 10.];
                painter.line_segment(segment, egui::Stroke::new(4., INK));
                painter.line_segment(segment, egui::Stroke::new(2., GOLD));
            }
        }
        if lab.gesture.is_none()
            && ctx.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !rect.contains(p) && !clock_rect.contains(p))
            })
        {
            lab.dismiss();
        }
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn web_selection(value: &str) {
    tree::web_selection(value);
}
