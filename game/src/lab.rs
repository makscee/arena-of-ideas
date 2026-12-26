mod catalog;
mod expression_editor;
pub(crate) mod gallery;
mod hero_form;
mod model;
mod render;
mod syntax;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workflow;

use crate::{
    expression::{self, Program},
    field::{Body, Field},
    playback::Duel,
    unit_visual::{self, UnitPose, rarity_linear},
};
use bevy::prelude::{ResMut, Resource, Vec2, default};
use bevy_egui::{
    EguiContexts,
    egui::{self, Align2, Color32, FontId, RichText, Ui, pos2, vec2},
};
use catalog::*;
use model::*;

pub(crate) use expression_editor::{
    VISUALS, Visual, compile_gallery_wgsl, compile_hero_form, visual_index, visual_linear,
};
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
    pub gallery: bool,
    pub clock: f32,
    paused: bool,
    pub program: Program,
    doc: Doc,
    live_roots: [Option<Node>; 2],
    pub side: usize,
    editors: [Option<expression_editor::Editor>; 2],
    pub hero_drafts: BTreeMap<&'static str, String>,
    pub dirty_gallery_heroes: BTreeSet<usize>,
    pub gallery_state: gallery::GalleryState,
}
impl Default for Lab {
    fn default() -> Self {
        let doc = Doc::default();
        Self {
            program: doc.render().unwrap().0,
            doc,
            live_roots: [None, None],
            open: false,
            gallery: false,
            clock: 0.,
            paused: false,
            side: 0,
            editors: [None, None],
            hero_drafts: BTreeMap::new(),
            dirty_gallery_heroes: BTreeSet::new(),
            gallery_state: gallery::GalleryState::default(),
        }
    }
}
impl Lab {
    pub(crate) fn open_expression(&mut self) {
        self.open = true;
        self.gallery = false;
        self.editors[self.side]
            .get_or_insert_with(expression_editor::Editor::new)
            .resume();
    }
    pub(crate) fn open_gallery(&mut self) {
        self.open = true;
        self.gallery = true;
        self.gallery_state.focus_search = true;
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
        self.editors[self.side] = Some(editor);
        self.open = true;
        self.gallery = false;
    }
    pub(crate) fn exit_to_duel(&mut self) {
        self.open = false;
        self.gallery = false;
        self.program = self.doc.render().unwrap().0;
        #[cfg(target_arch = "wasm32")]
        web_selection("");
    }
    pub(crate) fn side_owner(&self, side: usize) -> Option<Visual> {
        self.editors[side].as_ref().and_then(|e| e.owner())
    }
    pub(crate) fn side_rarity_linear(&self, side: usize) -> [f32; 3] {
        rarity_linear(self.side_owner(side).map_or(0, |v| v.rarity))
    }
    pub(crate) fn side_stats(&self, side: usize) -> (i32, i32) {
        self.side_owner(side).map_or((3, 3), |v| (v.pwr, v.hp))
    }
    pub(crate) fn mark_gallery_dirty(&mut self, name: &str) {
        if let Some(idx) = expression_editor::visual_index(name) {
            self.dirty_gallery_heroes.insert(idx);
        }
    }
    pub(crate) fn hero_source(&self, visual: Visual) -> Option<&str> {
        self.hero_drafts.get(visual.name).map(String::as_str)
    }
    fn panel(&mut self, ui: &mut Ui) {
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(230, 235, 243));
        ui.style_mut().interaction.selectable_labels = false;
        ui.spacing_mut().item_spacing = vec2(5., 4.);
        ui.spacing_mut().button_padding = vec2(7., 6.);
        ui.spacing_mut().interact_size.y = 30.;
        let (open_gallery, exit) = ui
            .horizontal(|ui| {
                for (i, name) in ["Left", "Right"].into_iter().enumerate() {
                    if ui.selectable_label(self.side == i, name).clicked() && self.side != i {
                        self.side = i;
                        self.open_expression();
                    }
                }
                let gallery_clicked = ui
                    .button(RichText::new("Gallery").color(MINT))
                    .on_hover_text("Browse all 101 heroes in a visual grid")
                    .clicked();
                let duel_clicked = ui.button("Duel").clicked();
                (gallery_clicked, duel_clicked)
            })
            .inner;
        if open_gallery {
            self.open_gallery();
            return;
        }
        if exit || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F4)) {
            self.exit_to_duel();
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
    if lab.open && lab.gallery {
        gallery::ui(ctx, &mut lab);
        return Ok(());
    }
    lab.gallery_state.visible_tiles.clear();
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
        if !lab.open || lab.gallery {
            ctx.request_repaint();
            return Ok(());
        }
        let mut stage = ctx.content_rect();
        if stage.width() >= WIDE {
            stage.set_right(rect.left())
        } else {
            stage.set_bottom(rect.top())
        }
        // Paint 2024 PWR & HP digits and subtle side/hero captions on the Visual Lab stage.
        let stage_size = Vec2::new(stage.width(), stage.height());
        let field = Field::lab(stage_size);
        let painter = ctx.layer_painter(egui::LayerId::background());
        let click_pos = if !ctx.is_pointer_over_area()
            && ctx.input(|i| i.pointer.primary_clicked())
        {
            ctx.input(|i| i.pointer.interact_pos())
                .map(|p| Vec2::new(p.x, p.y))
        } else {
            None
        };
        let mut switch_side = None;
        for side in 0..2 {
            let body = Body { side, rank: 0 };
            if let Some(pose) = field.lab_pose(body) {
                let (center, radius) = (pose.center, pose.radius);
                let (pwr, hp) = lab.side_stats(side);
                unit_visual::paint_stats(
                    &painter,
                    UnitPose::still(center, radius),
                    pwr,
                    hp,
                    false,
                    1.0,
                    1.0,
                    1.0,
                    None,
                );
                let label = lab
                    .side_owner(side)
                    .map(|v| v.name)
                    .unwrap_or(if side == 0 { "Left" } else { "Right" });
                let active = lab.side == side;
                painter.text(
                    pos2(center.x, (center.y - radius * 1.38).max(14.)),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(if active { 14. } else { 12.5 }),
                    if active { MINT } else { QUIET },
                );
                if let Some(p) = click_pos
                    && center.distance(p) <= radius * 1.25
                    && lab.side != side
                {
                    switch_side = Some(side);
                }
            }
        }
        if let Some(side) = switch_side {
            lab.side = side;
            lab.open_expression();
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
