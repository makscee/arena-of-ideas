mod catalog;
mod expression_editor;
mod model;
mod render;
mod syntax;
#[cfg(test)]
mod tests;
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
    pub open: bool,
    pub clock: f32,
    paused: bool,
    pub program: Program,
    doc: Doc,
    side: usize,
    editors: [Option<expression_editor::Editor>; 2],
}
impl Default for Lab {
    fn default() -> Self {
        let doc = Doc::default();
        Self {
            program: doc.render().unwrap().0,
            doc,
            open: false,
            clock: 0.,
            paused: false,
            side: 0,
            editors: [None, None],
        }
    }
}
impl Lab {
    pub(crate) fn open_expression(&mut self) {
        self.open = true;
        self.editors[self.side]
            .get_or_insert_with(expression_editor::Editor::new)
            .resume();
    }
    fn panel(&mut self, ui: &mut Ui) {
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(230, 235, 243));
        ui.style_mut().interaction.selectable_labels = false;
        ui.spacing_mut().item_spacing = vec2(5., 4.);
        ui.spacing_mut().button_padding = vec2(7., 6.);
        ui.spacing_mut().interact_size.y = 30.;
        let exit = ui
            .horizontal(|ui| {
                for (i, name) in ["Left", "Right"].into_iter().enumerate() {
                    if ui.selectable_label(self.side == i, name).clicked() && self.side != i {
                        self.side = i;
                        self.open_expression();
                    }
                }
                ui.button("Duel").clicked()
            })
            .inner;
        if exit || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F4)) {
            self.open = false;
            self.program = self.doc.render().unwrap().0;
            #[cfg(target_arch = "wasm32")]
            web_selection("");
            return;
        }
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
        lab.time_controls(ctx, stage);
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = arenaSelection)]
    pub fn web_selection(value: &str);
}
