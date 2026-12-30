mod catalog;
mod expression_editor;
#[allow(dead_code)] // Shared with the battle renderer, which also compiles fixed forms.
mod hero_form;
mod model;
mod render;
mod syntax;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workflow;

use crate::expression::{self, Program};
use bevy::prelude::{Resource, default};
use bevy_egui::egui::{self, Color32, RichText, Ui, vec2};
use catalog::*;
use model::*;

use hero_form::{VISUALS, Visual, visual_index};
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

#[derive(Resource)]
pub struct Lab {
    pub clock: f32,
    paused: bool,
    pub program: Program,
    doc: Doc,
    live_roots: [Option<Node>; 2],
    pub side: usize,
    editors: [Option<expression_editor::Editor>; 2],
    pub hero_drafts: BTreeMap<&'static str, String>,
}
impl Default for Lab {
    fn default() -> Self {
        let doc = Doc::default();
        Self {
            program: doc.render().unwrap().0,
            doc,
            live_roots: [None, None],
            clock: 0.,
            paused: false,
            side: 0,
            editors: [None, None],
            hero_drafts: BTreeMap::new(),
        }
    }
}
impl Lab {
    pub(crate) fn open_expression(&mut self) {
        self.editors[self.side]
            .get_or_insert_with(expression_editor::Editor::new)
            .resume();
    }
    pub(crate) fn render_live(&self) -> Result<Program, String> {
        let mut doc = self.doc.clone();
        for s in 0..2 {
            if let Some(root) = &self.live_roots[s] {
                doc.roots[s] = root.clone();
            }
        }
        Ok(doc.render()?.0)
    }
    pub(crate) fn open_hero(&mut self, index: usize) {
        let visual = VISUALS[index];
        let draft = self.hero_drafts.get(visual.name).cloned();
        let mut editor = self.editors[self.side]
            .take()
            .unwrap_or_else(expression_editor::Editor::new);
        editor.load_with_draft(visual, draft.as_deref());
        editor.update(self);
        self.editors[self.side] = Some(editor);
    }
    pub(crate) fn side_owner(&self, side: usize) -> Option<Visual> {
        self.editors[side].as_ref().and_then(|e| e.owner())
    }
    fn panel(&mut self, ui: &mut Ui) {
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(230, 235, 243));
        ui.style_mut().interaction.selectable_labels = false;
        ui.spacing_mut().item_spacing = vec2(5., 4.);
        ui.spacing_mut().button_padding = vec2(7., 6.);
        ui.spacing_mut().interact_size.y = 30.;
        ui.horizontal(|ui| {
            for (i, name) in ["Left", "Right"].into_iter().enumerate() {
                if ui.selectable_label(self.side == i, name).clicked() && self.side != i {
                    self.side = i;
                    self.open_expression();
                }
            }
        });
        let mut editor = self.editors[self.side]
            .take()
            .unwrap_or_else(expression_editor::Editor::new);
        editor.ui(ui, self);
        self.editors[self.side] = Some(editor);
    }
    pub fn time_controls(&mut self, ctx: &egui::Context, stage: egui::Rect) -> egui::Rect {
        egui::Area::new("clock".into())
            .movable(false)
            .fixed_pos(stage.left_bottom() + vec2(10., -40.))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.paused { "Play" } else { "Pause" })
                        .clicked()
                    {
                        self.paused = !self.paused
                    }
                    let r = ui.add_sized(
                        [85., 28.],
                        egui::Button::new(format!("{:.2} s", self.clock))
                            .sense(egui::Sense::click_and_drag()),
                    );
                    if r.clicked() {
                        self.clock = 0.
                    }
                    if r.dragged() {
                        self.clock = (self.clock + r.drag_delta().x * 0.015).max(0.);
                        self.paused = true
                    }
                    r.on_hover_text("Drag to seek · tap to restart");
                });
            })
            .response
            .rect
    }
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
unsafe extern "C" {
    fn web_selection(value: &str);
    fn labUnits(names: &str);
    fn labRequest() -> String;
    fn labDraft(name: &str, source: &str);
}

impl Lab {
    pub fn start() -> Self {
        let mut lab = Self::default();
        #[cfg(target_arch = "wasm32")]
        labUnits(
            &VISUALS
                .iter()
                .map(|v| v.name)
                .collect::<Vec<_>>()
                .join("\n"),
        );
        for (side, name) in [(1, "Fighter"), (0, "Rose")] {
            lab.side = side;
            let visual = VISUALS[visual_index(name).unwrap()];
            lab.editors[side] = Some(expression_editor::Editor::start(visual, &mut lab));
        }
        lab
    }

    pub fn draw(&mut self, ctx: &egui::Context) -> egui::Rect {
        #[cfg(target_arch = "wasm32")]
        {
            let request = labRequest();
            if let Some(text) = request.strip_prefix('=') {
                self.editors[self.side]
                    .as_mut()
                    .unwrap()
                    .replace_source(text.into());
            } else if let Some(i) = visual_index(&request) {
                self.open_hero(i);
            }
        }
        if !self.paused {
            self.clock += ctx.input(|i| i.stable_dt);
        }
        let frame = egui::Frame::new().fill(INK).inner_margin(8);
        let mut stage = ctx.content_rect();
        if stage.width() >= WIDE {
            let rect = egui::SidePanel::right("lab")
                .exact_width(PANEL)
                .resizable(false)
                .frame(frame)
                .show(ctx, |ui| self.panel(ui))
                .response
                .rect;
            stage.set_right(rect.left());
        } else {
            let rect = egui::TopBottomPanel::bottom("lab_small")
                .exact_height(stage.height() * BOTTOM)
                .resizable(false)
                .frame(frame)
                .show(ctx, |ui| self.panel(ui))
                .response
                .rect;
            stage.set_bottom(rect.top());
        }
        self.time_controls(ctx, stage);
        #[cfg(target_arch = "wasm32")]
        labDraft(
            self.side_owner(self.side).map_or("", |v| v.name),
            self.editors[self.side].as_ref().unwrap().source(),
        );
        stage
    }
}
