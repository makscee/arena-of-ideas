use crate::{
    expression::{self, Program, SHAPES, WRAPS, tokens},
    playback::Duel,
};
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{
        self, Color32, RichText, Ui,
        text::{CCursor, CCursorRange, LayoutJob},
    },
};
use std::{collections::BTreeMap, ops::Range};

const MINT: Color32 = Color32::from_rgb(99, 232, 205);
const GOLD: Color32 = Color32::from_rgb(255, 195, 100);
const STARTERS: [(&str, &str); 3] = [
    ("Jelly", "breathe(jelly(0.91, 0.67))"),
    ("Ember", "breathe(ember(0.84, 0.59))"),
    ("Bloom", "breathe(petals(8, 0.46))"),
];

#[derive(Clone, PartialEq)]
struct Document {
    forms: [String; 2],
    library: String,
    samples: BTreeMap<String, String>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            forms: [STARTERS[0].1.into(), STARTERS[1].1.into()],
            samples: BTreeMap::new(),
            library: "breathe(body) = scale(body, 1.0 + 0.04 * sin(2.5 * t))".into(),
        }
    }
}

impl Document {
    fn field(&mut self, field: usize) -> &mut String {
        if field == 2 {
            &mut self.library
        } else {
            &mut self.forms[field]
        }
    }

    // Match the parser's source order. The same definition can have many
    // calls, but its source literal still owns just one uniform.
    fn slot(&self, field: usize, pos: usize) -> usize {
        let count = |s: &str| tokens(s).iter().filter(|t| t.number().is_some()).count();
        if field == 2 {
            return count(&self.library[..pos]);
        }
        count(&self.library)
            + self.forms[..field].iter().map(|s| count(s)).sum::<usize>()
            + count(&self.forms[field][..pos])
    }

    fn calls(&self) -> Vec<(String, String)> {
        self.library
            .lines()
            .filter_map(|line| {
                let (signature, _) = line.split_once('=')?;
                let signature = signature.trim();
                let (name, inputs) = signature.strip_suffix(')')?.split_once('(')?;
                let call = self.samples.get(signature).cloned().unwrap_or_else(|| {
                    let args = inputs
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| match s {
                            "body" | "shape" => "circle()",
                            _ => "0.5",
                        })
                        .collect::<Vec<_>>();
                    format!("{name}({})", args.join(", "))
                });
                Some((signature.to_string(), call))
            })
            .collect()
    }

    fn compile(&self) -> std::result::Result<Program, String> {
        expression::compile(&self.forms, &self.library)
    }
}

struct Drag {
    field: usize,
    origin: f32,
    span: Range<usize>,
    value: f32,
    before: Document,
    slot: Option<usize>,
}

#[derive(Default)]
struct Save {
    source: String,
    name: String,
    inputs: Vec<(Range<usize>, String)>,
}

impl Save {
    fn new(source: &str) -> Self {
        Self {
            source: source.into(),
            name: String::new(),
            inputs: tokens(source)
                .into_iter()
                .filter(|t| t.number().is_some())
                .map(|t| (t.span, String::new()))
                .collect(),
        }
    }

    fn finish(&self) -> (String, String) {
        let mut body = self.source.clone();
        let mut params = vec![];
        let mut values = vec![];
        for (span, name) in self
            .inputs
            .iter()
            .rev()
            .filter(|(_, name)| !name.is_empty())
        {
            body.replace_range(span.clone(), name);
            params.push(name.as_str());
            values.push(&self.source[span.clone()]);
        }
        params.reverse();
        values.reverse();
        (
            format!("{}({}) = {body}", self.name, params.join(", ")),
            format!("{}({})", self.name, values.join(", ")),
        )
    }
}

#[derive(Resource)]
pub struct Lab {
    pub open: bool,
    pub program: Program,
    doc: Document,
    side: usize,
    field: usize,
    selection: Range<usize>,
    drag: Option<Drag>,
    undo: Vec<Document>,
    redo: Vec<Document>,
    save: Option<Save>,
    error: String,
}

impl Default for Lab {
    fn default() -> Self {
        let doc = Document::default();
        Self {
            open: false,
            program: doc.compile().unwrap(),
            doc,
            side: 0,
            field: 0,
            selection: 0..0,
            drag: None,
            undo: vec![],
            redo: vec![],
            save: None,
            error: String::new(),
        }
    }
}

fn highlight(ui: &Ui, text: &dyn egui::TextBuffer, width: f32) -> std::sync::Arc<egui::Galley> {
    let s = text.as_str();
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let mut start = 0;
    for token in tokens(s) {
        let color = if token.number().is_some() {
            GOLD
        } else if expression::identifier(&token.text) {
            MINT
        } else {
            Color32::WHITE
        };
        job.append(
            &s[start..token.span.start],
            0.,
            egui::TextFormat::simple(egui::FontId::monospace(15.), Color32::WHITE),
        );
        job.append(
            &token.text,
            0.,
            egui::TextFormat::simple(egui::FontId::monospace(15.), color),
        );
        start = token.span.end;
    }
    job.append(
        &s[start..],
        0.,
        egui::TextFormat::simple(egui::FontId::monospace(15.), Color32::WHITE),
    );
    ui.fonts_mut(|f| f.layout_job(job))
}

fn signature(name: &str) -> Option<&'static str> {
    Some(match name {
        "wave" => "wave(shape, height, frequency, speed)",
        "rotate" => "rotate(shape, angle)",
        "scale" => "scale(shape, size)",
        "move" => "move(shape, x, y)",
        "union" => "union(first, second)",
        "cut" => "cut(shape, hole)",
        "blend" => "blend(first, second, softness)",
        "sin" => "sin(angle)",
        "cos" => "cos(angle)",
        _ => return None,
    })
}

fn at(s: &str, caret: usize) -> Option<expression::Token> {
    tokens(s).into_iter().find(|t| {
        (t.span.start..=t.span.end).contains(&caret)
            && (t.number().is_some() || expression::identifier(&t.text))
    })
}

impl Lab {
    fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(doc) = from.pop() {
            to.push(std::mem::replace(&mut self.doc, doc));
            self.selection = 0..0;
            self.drag = None;
            self.save = None;
        }
    }

    fn remember(&mut self, prev: Document) {
        if self.undo.len() >= 100 {
            self.undo.remove(0);
        }
        self.undo.push(prev);
        self.redo.clear();
    }

    fn field_ui(&mut self, ui: &mut Ui, index: usize) {
        let s = self.doc.field(index);
        let id = ui.make_persistent_id(("code", index));
        let out = egui::TextEdit::multiline(s)
            .id(id)
            .desired_width(f32::INFINITY)
            .desired_rows(if index == 2 { 4 } else { 2 })
            .margin(egui::Margin::same(9))
            .layouter(&mut highlight)
            .show(ui);
        let byte = |i: usize| s.char_indices().nth(i).map_or(s.len(), |x| x.0);
        if out.response.has_focus()
            && let Some(range) = out.cursor_range
        {
            let r = range.as_sorted_char_range();
            self.field = index;
            self.selection = byte(r.start)..byte(r.end);
        }
        if out.response.hovered()
            && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
        {
            let cursor = out.galley.cursor_from_pos(pos - out.galley_pos);
            if let Some(tok) = at(s, byte(cursor.index))
                && let Some(value) = tok.number()
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                if ui.input(|i| i.pointer.primary_pressed()) {
                    self.drag = Some(Drag {
                        field: index,
                        origin: pos.x,
                        slot: self
                            .error
                            .is_empty()
                            .then(|| self.doc.slot(index, tok.span.start)),
                        span: tok.span,
                        value,
                        before: self.doc.clone(),
                    });
                }
            }
        }
        if let Some(drag) = &mut self.drag
            && drag.field == index
        {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                let dx = pos.x - drag.origin;
                if dx.abs() > 2.0 || self.doc != drag.before {
                    let step = if ui.input(|i| i.modifiers.shift) {
                        0.001
                    } else {
                        0.01
                    };
                    let value = (drag.value + dx * step).clamp(-999., 999.);
                    let word = format!("{value:.3}");
                    if let Some(slot) = drag.slot {
                        self.program.values[slot] = word.parse().unwrap();
                    }
                    let start = drag.span.start;
                    self.doc = drag.before.clone();
                    let s = self.doc.field(index);
                    s.replace_range(drag.span.clone(), &word);
                    let mut state = out.state;
                    let char_index = s[..start + word.len()].chars().count();
                    state
                        .cursor
                        .set_char_range(Some(CCursorRange::one(CCursor::new(char_index))));
                    state.store(ui.ctx(), id);
                    self.selection = start..start;
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                let drag = self.drag.take().unwrap();
                if self.doc != drag.before {
                    self.remember(drag.before);
                }
            }
        }
    }

    fn wrap(&mut self, name: &str, args: &str) {
        let selected = !self.selection.is_empty()
            && self
                .doc
                .field(self.field)
                .get(self.selection.clone())
                .is_some();
        if !selected {
            self.field = self.side;
        }
        let s = self.doc.field(self.field);
        let range = if selected {
            self.selection.clone()
        } else {
            0..s.len()
        };
        let wrapped = format!("{name}({}, {args})", &s[range.clone()]);
        self.selection = 0..0;
        s.replace_range(range, &wrapped);
    }

    fn tools(&mut self, ui: &mut Ui) {
        let s = self.doc.field(self.field);
        let token = at(s, self.selection.start);
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(27.);
            if let Some(tok) = &token
                && tok.number().is_some()
            {
                if ui.button("Use expression").clicked() {
                    let new = format!("({} + 0.1 * sin(2.0 * t))", tok.text);
                    s.replace_range(tok.span.clone(), &new);
                    self.selection = tok.span.start..tok.span.start;
                }
            } else if let Some(tok) = &token
                && let Some(defaults) = expression::defaults(&tok.text)
            {
                ui.monospace(format!("{}({defaults})", tok.text));
                if s[tok.span.end..].starts_with("()") && ui.button("Show inputs").clicked() {
                    s.insert_str(tok.span.end + 1, defaults);
                }
            } else if let Some(tok) = &token
                && let Some(hint) = signature(&tok.text)
            {
                ui.monospace(hint);
            } else {
                ui.label("Click a number to use an expression");
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Wrap");
            for &(name, args) in WRAPS {
                if ui.button(name).clicked() {
                    self.wrap(name, args);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Insert");
            for &(name, _) in SHAPES {
                if ui.button(name).clicked() {
                    self.doc.forms[self.side] = format!("{name}()");
                    self.field = self.side;
                    self.selection = 0..0;
                }
            }
        });
    }

    fn save_ui(&mut self, ui: &mut Ui) {
        if ui.button("Save as function").clicked() {
            self.save = Some(Save::new(&self.doc.forms[self.side]));
        }
        let Some(save) = &mut self.save else {
            return;
        };
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut save.name);
        });
        ui.weak("Name the numbers to expose. Leave constants blank.");
        for (span, param) in &mut save.inputs {
            ui.horizontal(|ui| {
                ui.monospace(&save.source[span.clone()]);
                ui.add(
                    egui::TextEdit::singleline(param)
                        .hint_text("input name")
                        .desired_width(140.),
                );
            });
        }
        let (def, call) = save.finish();
        let mut proposed = self.doc.clone();
        proposed.library.push('\n');
        proposed.library.push_str(&def);
        proposed
            .samples
            .insert(def.split_once('=').unwrap().0.trim().into(), call.clone());
        proposed.forms[self.side] = call;
        let result = proposed.compile();
        if save.source != self.doc.forms[self.side] {
            ui.label("Shape changed. Press Save as function again.");
        } else if ui
            .add_enabled(result.is_ok(), egui::Button::new("Save and use"))
            .clicked()
        {
            self.doc = proposed;
            self.field = self.side;
            self.selection = 0..0;
            self.drag = None;
            self.save = None;
        } else if let Err(msg) = result
            && !save.name.is_empty()
        {
            ui.colored_label(GOLD, msg);
        }
        if ui.button("Cancel").clicked() {
            self.save = None;
        }
    }

    fn panel(&mut self, ui: &mut Ui) {
        let prev = self.doc.clone();
        let mut traveling = false;
        let dragging = self.drag.is_some();
        let uniform_only = self.drag.as_ref().is_some_and(|drag| drag.slot.is_some());
        ui.visuals_mut().override_text_color = Some(Color32::from_gray(223));
        ui.visuals_mut().weak_text_color = Some(Color32::from_gray(176));
        ui.spacing_mut().button_padding = egui::vec2(9., 6.);
        ui.spacing_mut().item_spacing = egui::vec2(6., 7.);
        ui.horizontal(|ui| {
            ui.heading("Visual lab");
            let redo = ui.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::Z,
                )
            });
            let undo = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z));
            for (name, enabled, shortcut, is_redo) in [
                ("Undo", !self.undo.is_empty(), undo, false),
                ("Redo", !self.redo.is_empty(), redo, true),
            ] {
                if ui.add_enabled(enabled, egui::Button::new(name)).clicked()
                    || (enabled && shortcut)
                {
                    self.history(is_redo);
                    traveling = true;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Duel").clicked() {
                    self.open = false;
                }
            });
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in ["Left", "Right"].into_iter().enumerate() {
                    if ui.selectable_label(self.side == i, name).clicked() {
                        self.side = i;
                        self.field = i;
                        self.save = None;
                        self.selection = 0..0;
                    }
                }
                ui.separator();
                for &(name, form) in &STARTERS {
                    if ui.button(name).clicked() {
                        self.doc.forms[self.side] = form.into();
                        self.field = self.side;
                        self.selection = 0..0;
                    }
                }
            });
            ui.label(RichText::new("Drag gold numbers  ·  Shift for fine changes").color(GOLD));
            self.field_ui(ui, self.side);
            self.tools(ui);
            self.save_ui(ui);
            ui.separator();
            ui.strong("Shared functions");
            self.field_ui(ui, 2);
            if !self.error.is_empty() {
                ui.colored_label(GOLD, &self.error);
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Use");
                for (signature, call) in self.doc.calls() {
                    if ui.button(signature).on_hover_text(&call).clicked() {
                        self.doc.forms[self.side] = call;
                        self.field = self.side;
                        self.selection = 0..0;
                    }
                }
            });
            ui.label("Use () for defaults. Select part of a shape to wrap it.");
            ui.label("One definition per line. Edit it to change every call.");
        });
        if self.doc != prev {
            if !traveling && !dragging && self.drag.is_none() {
                self.remember(prev);
            }
            // The input gesture already wrote the slot. Neither the parser
            // nor the GPU compiler needs to run for intermediate values.
            if uniform_only && self.drag.is_some() && !traveling {
                return;
            }
            match self.doc.compile() {
                Ok(program) => {
                    self.program = program;
                    self.error.clear();
                }
                Err(e) => self.error = e,
            }
        }
    }
}

pub fn editor(mut contexts: EguiContexts, mut lab: ResMut<Lab>, mut duel: ResMut<Duel>) -> Result {
    let ctx = contexts.ctx_mut()?;
    if !lab.open {
        egui::Area::new("launch".into())
            .anchor(egui::Align2::RIGHT_TOP, [-12., 12.])
            .show(ctx, |ui| {
                if ui
                    .add_sized(
                        [92., 35.],
                        egui::Button::new(RichText::new("Visual lab").color(MINT)),
                    )
                    .clicked()
                    && !duel.running()
                {
                    duel.reset_preview();
                    lab.open = true;
                }
            });
    } else if ctx.content_rect().width() >= 800. {
        egui::SidePanel::right("lab")
            .exact_width(404.)
            .resizable(false)
            .show(ctx, |ui| lab.panel(ui));
    } else {
        egui::TopBottomPanel::bottom("lab_small")
            .exact_height(ctx.content_rect().height() * 0.55)
            .show(ctx, |ui| lab.panel(ui));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_slots_match_source_even_when_calls_repeat() {
        let doc = Document {
            library: "drift(a) = move(circle(a), -0.5, 0)".into(),
            forms: ["drift(1-0.15)".into(), "drift(0.7)".into()],
            ..Default::default()
        };
        let values = doc.compile().unwrap().values;
        assert_eq!(values, [-0.5, 0., 1., 0.15, 0.7]);
        for (index, field) in [&doc.forms[0], &doc.forms[1], &doc.library]
            .iter()
            .enumerate()
        {
            for tok in tokens(field) {
                if let Some(value) = tok.number() {
                    assert_eq!(values[doc.slot(index, tok.span.start)], value);
                }
            }
        }
    }

    #[test]
    fn save_one_input_then_reuse_the_original_number() {
        let mut save = Save::new("move(oval(0.5, 0.7), -0.2, 0)");
        save.name = "seed".into();
        save.inputs[2].1 = "slide".into();
        let (def, call) = save.finish();
        assert_eq!(def, "seed(slide) = move(oval(0.5, 0.7), slide, 0)");
        assert_eq!(call, "seed(-0.2)");
        let doc = Document {
            forms: [call.clone(), "seed(0.3)".into()],
            samples: BTreeMap::from([("seed(slide)".into(), call.clone())]),
            library: def,
        };
        assert_eq!(doc.calls()[0].1, call);
        assert_eq!(doc.compile().unwrap().values, [0.5, 0.7, 0., -0.2, 0.3]);
    }

    #[test]
    fn wrap_selection_then_whole_form_and_travel_history() {
        let mut lab = Lab::default();
        let initial = lab.doc.clone();
        lab.selection = 8..25;
        lab.wrap("rotate", "t");
        assert_eq!(lab.doc.forms[0], "breathe(rotate(jelly(0.91, 0.67), t))");
        lab.wrap("scale", "0.5");
        assert_eq!(
            lab.doc.forms[0],
            "scale(breathe(rotate(jelly(0.91, 0.67), t)), 0.5)"
        );
        let edited = lab.doc.clone();
        lab.remember(initial.clone());
        lab.history(false);
        assert!(lab.doc == initial);
        lab.history(true);
        assert!(lab.doc == edited);
        lab.doc.compile().unwrap();
    }
}
