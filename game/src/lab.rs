mod parts;
use crate::{
    expression::{self, Program, builtin, tokens},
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
const STARTERS: [(&str, &str); 4] = [
    ("Jelly", "breathe(jelly(0.91, 0.67))"),
    ("Ember", "breathe(ember(0.84, 0.59))"),
    ("Bloom", "breathe(petals(8, 0.46))"),
    ("Marks", "breathe(marks(7, 0.82))"),
];

// Starter parts live in the same editable source as a saved function.
const LIBRARY: &str = "\
breathe(body) = scale(1.0 + 0.04 * sin(2.5 * t), body)
jelly(width, reach) = join(finish(0.0, blend(bell(width), arms(reach), 0.09), t), move(0.21, 0.13, eye(0.29)))
marks(copies, gap) = join(spin(0.19*t, blades(copies, gap)), spin(0.19*t, sparks(copies, gap)), spin(-0.26*t, pins(copies, gap)))
blades(copies, gap) = radial(copies, move(gap, 0, spin(0.61, tile(0.32, 0.095))))
sparks(copies, gap) = rgb(1.0, 0.81, 0.28, spin(pi/max(copies,1), radial(copies, move(gap+0.29, 0, diamond(0.13, 0.08)))))
pins(copies, gap) = rgb(1, 0.94, 0.85, radial(copies, move(gap-0.42, 0, circle(0.048))))
bell(width) = cut(move(0, 0.12, oval(width + 0.06*sin(2.8*t), 0.76 - 0.07*sin(2.8*t))), wave(move(0, -1.25, oval(2.8, 1.0)), 0.04, 12, 2.8))
arms(reach) = fan(5, 0.31, 0.0, sway(0.16, 3.0, move(0, -0.12, spin(-1.57, tentacle(reach + 0.51 + 0.1*sin(2.8*t+i), 0.14)))))
ember(radius, flame) = finish(1.0, spin(0.08*sin(4*t), blend(move(0.25, 0, oval(radius*0.68, radius*0.81)), plume(flame), 0.14)), t)
plume(flame) = spin(-1.57, fan(5, 0.22, 0.12, sway(0.13, 6.2, spin(-1.57, petal(flame + 0.53 + 0.24*sin(5.5*t+2*i), 0.15)))))
petals(copies, span) = finish(2.0, join(ring(0.34, 0.06), spin(0.34*t, fan(copies, 0.28, 1.0, bud(span)))), t)
bud(span) = sway(0.12, 1.2, spin(-1.57, petal(span + 0.42 + 0.17*cos(1.4*t+i), 0.17)))";

#[derive(Clone, PartialEq)]
struct Document {
    forms: [String; 2],
    library: String,
    samples: BTreeMap<String, String>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            forms: [STARTERS[0].1.into(), STARTERS[3].1.into()],
            samples: BTreeMap::new(),
            library: LIBRARY.into(),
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
                    if let Some(spec) = builtin(name) {
                        return format!("{name}({})", spec.defaults);
                    }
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
    editor: egui::Id,
    origin: f32,
    token: expression::Token,
    copies: bool,
    before: Document,
    slot: Option<usize>,
    moved: bool,
}

fn scrub(original: &str, copies: bool, dx: f32, fine: bool) -> String {
    let v = original.parse::<f64>().unwrap();
    let decimals = original.split_once('.').map_or(0, |(_, tail)| tail.len());
    let coarse = copies && decimals == 0;
    let step = if coarse {
        1.0 / 9.0
    } else {
        (v.abs() * 0.009).max(0.002)
    };
    let next = v + f64::from(dx) * step * if fine { 0.15 } else { 1.0 };
    if coarse {
        return next.round().clamp(1., 24.).to_string();
    }
    let precision = (decimals.max(if v.abs() < 0.15 { 3 } else { 2 }) + usize::from(fine)).min(5);
    format!("{:.*}", precision, next.clamp(-10000., 10000.))
}

// Use the innermost named call, ignoring any grouping parentheses.
fn hint(s: &str, pos: usize, library: &str) -> (String, String) {
    let mut stack = vec![];
    let mut last = String::new();
    for word in tokens(s).into_iter().take_while(|t| t.span.start < pos) {
        match word.text.as_str() {
            "(" => stack.push((last, 0usize)),
            ")" => {
                stack.pop();
            }
            "," => {
                if let Some((_, index)) = stack.last_mut() {
                    *index += 1;
                }
            }
            _ => {}
        }
        last = word.text;
    }
    let Some((name, index)) = stack
        .into_iter()
        .rev()
        .find(|(k, _)| expression::identifier(k))
    else {
        return (String::new(), "value".into());
    };
    let params = builtin(&name)
        .map(|spec| spec.params)
        .or_else(|| {
            library.lines().find_map(|line| {
                let (k, args) = line
                    .split_once('=')?
                    .0
                    .trim()
                    .strip_suffix(')')?
                    .split_once('(')?;
                (k.trim() == name).then_some(args)
            })
        })
        .unwrap_or("");
    let param = params
        .split(',')
        .nth(index)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("value");
    (format!("{name}({params})"), param.into())
}

fn empty_call(s: &str, caret: usize) -> Option<(Range<usize>, String)> {
    tokens(s)
        .windows(3)
        .filter_map(|w| {
            if w[1].text != "(" || w[2].text != ")" {
                return None;
            }
            let spec = builtin(&w[0].text)?;
            Some((
                w[0].span.start..w[2].span.end,
                format!("{}({})", w[0].text, spec.defaults),
            ))
        })
        .min_by_key(|(span, _)| !(span.start..=span.end).contains(&caret))
}

struct Input {
    span: Range<usize>,
    name: String,
    exposed: bool,
}

struct Save {
    source: String,
    name: String,
    inputs: Vec<Input>,
}

impl Save {
    fn new(source: &str, library: &str) -> Self {
        let mut used = std::collections::BTreeSet::from(["t".to_owned(), "i".to_owned()]);
        let inputs = tokens(source)
            .into_iter()
            .filter(|t| t.number().is_some())
            .map(|tok| {
                let (_, base) = hint(source, tok.span.start, library);
                let mut name = base.clone();
                let mut i = 2;
                while !used.insert(name.clone()) {
                    name = format!("{base}{i}");
                    i += 1;
                }
                Input {
                    span: tok.span,
                    name,
                    exposed: true,
                }
            })
            .collect();
        Self {
            source: source.into(),
            name: String::new(),
            inputs,
        }
    }

    fn finish(&self) -> (String, String) {
        let mut body = self.source.clone();
        let mut params = vec![];
        let mut values = vec![];
        for input in self.inputs.iter().filter(|i| i.exposed) {
            params.push(input.name.as_str());
            values.push(&self.source[input.span.clone()]);
        }
        for input in self.inputs.iter().rev().filter(|i| i.exposed) {
            body.replace_range(input.span.clone(), &input.name);
        }
        let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = self.name.trim();
        (
            format!("{name}({}) = {body}", params.join(", ")),
            format!("{name}({})", values.join(", ")),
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
    typed: Option<usize>,
    last_typing: Option<(usize, f64)>,
    expanded: Vec<String>,
    show_parts: bool,
    style: parts::StylePanel,
    all_source: bool,
    slider_changed: bool,
    sliding: bool,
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
            typed: None,
            last_typing: None,
            expanded: vec!["breathe".into()],
            show_parts: true,
            style: default(),
            all_source: false,
            slider_changed: false,
            sliding: false,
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
            self.last_typing = None;
            to.push(std::mem::replace(&mut self.doc, doc));
            self.selection = 0..0;
            self.drag = None;
            self.save = None;
        }
    }

    fn remember(&mut self, prev: Document) {
        self.last_typing = None;
        if self.undo.last() == Some(&prev) {
            self.redo.clear();
            return;
        }
        if self.undo.len() >= 90 {
            self.undo.remove(0);
        }
        self.undo.push(prev);
        self.redo.clear();
    }

    fn remember_typing(&mut self, prev: Document, field: usize, now: f64) {
        if !self
            .last_typing
            .is_some_and(|(last, time)| field == last && now - time <= 0.55)
        {
            self.remember(prev);
        }
        self.last_typing = Some((field, now));
    }

    fn field_ui(&mut self, ui: &mut Ui, index: usize, range: Range<usize>, key: &str) {
        let start_byte = range.start;
        let mut text = self.doc.field(index)[range.clone()].to_owned();
        let id = ui.make_persistent_id(("code", index, key));
        let out = egui::TextEdit::multiline(&mut text)
            .id(id)
            .desired_width(f32::INFINITY)
            .desired_rows(if index == 2 { 2 } else { 1 })
            .margin(egui::Margin::same(9))
            .layouter(&mut highlight)
            .show(ui);
        if out.response.changed() {
            if index == 2 && key != "source" {
                text = text.replace(['\r', '\n'], " ");
            }
            self.doc.field(index).replace_range(range, &text);
        }
        let s = &text;
        let byte = |i: usize| s.char_indices().nth(i).map_or(s.len(), |x| x.0);
        if out.response.has_focus()
            && let Some(range) = out.cursor_range
        {
            let r = range.as_sorted_char_range();
            self.field = index;
            self.selection = start_byte + byte(r.start)..start_byte + byte(r.end);
        }
        if out.response.changed() {
            self.typed = Some(index);
        }
        if out.response.hovered()
            && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
        {
            let cursor = out.galley.cursor_from_pos(pos - out.galley_pos);
            if let Some(mut token) = at(s, byte(cursor.index))
                && token.number().is_some()
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                if ui.input(|i| i.pointer.primary_pressed()) {
                    token.span = start_byte + token.span.start..start_byte + token.span.end;
                    let source = if index == 2 {
                        &self.doc.library
                    } else {
                        &self.doc.forms[index]
                    };
                    let copies = hint(source, token.span.start, &self.doc.library).1 == "copies";
                    self.drag = Some(Drag {
                        editor: id,
                        origin: pos.x,
                        slot: self
                            .error
                            .is_empty()
                            .then(|| self.doc.slot(index, token.span.start)),
                        token,
                        copies,
                        moved: false,
                        before: self.doc.clone(),
                    });
                }
            }
        }
        if let Some(drag) = &mut self.drag
            && drag.editor == id
        {
            let down = ui.input(|i| i.pointer.primary_down());
            let dx = ui
                .input(|i| i.pointer.interact_pos())
                .map_or(0., |pos| pos.x - drag.origin);
            drag.moved |= dx.abs() >= 3.;
            let start = drag.token.span.start;
            self.field = index;
            let mut state = out.state;
            if drag.moved {
                let word = scrub(
                    &drag.token.text,
                    drag.copies,
                    dx,
                    ui.input(|i| i.modifiers.shift),
                );
                if let Some(slot) = drag.slot {
                    self.program.values[slot] = word.parse().unwrap();
                }
                self.doc = drag.before.clone();
                let s = self.doc.field(index);
                s.replace_range(drag.token.span.clone(), &word);
                let end = start + word.len();
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(
                        s[start_byte..end].chars().count(),
                    ))));
                self.selection = start..end;
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            } else if !down {
                self.selection = drag.token.span.clone();
                let s = self.doc.field(index);
                let cursor = |pos| CCursor::new(s[start_byte..pos].chars().count());
                state.cursor.set_char_range(Some(CCursorRange::two(
                    cursor(start),
                    cursor(self.selection.end),
                )));
                out.response.request_focus();
            }
            state.store(ui.ctx(), id);
            if !down {
                let drag = self.drag.take().unwrap();
                if self.doc != drag.before {
                    self.remember(drag.before);
                }
            }
        }
    }

    fn expand_ui(&mut self, ui: &mut Ui) {
        let mut source = self.doc.forms[self.side].clone();
        for level in 0..=self.expanded.len() {
            let mut names = self.doc.expandable(&source);
            names.retain(|name| !self.expanded[..level].contains(name));
            let current = self.expanded.get(level).cloned();
            if names.is_empty() {
                self.expanded.truncate(level);
                break;
            }
            ui.push_id(level, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for name in &names {
                        let open = current.as_ref() == Some(name);
                        let action = if open { "Collapse" } else { "Expand" };
                        if ui
                            .selectable_label(open, format!("{action} {name}"))
                            .clicked()
                        {
                            self.expanded.truncate(level);
                            if !open {
                                self.expanded.push(name.clone());
                            }
                            self.selection = 0..0;
                            self.field = self.side;
                            self.last_typing = None;
                        }
                    }
                });
            });
            let Some(name) = self.expanded.get(level).cloned() else {
                break;
            };
            if !names.contains(&name) {
                self.expanded.truncate(level);
                break;
            }
            let range = self.doc.definition(&name).unwrap();
            let (signature, body) = self.doc.library[range.clone()].split_once('=').unwrap();
            ui.colored_label(MINT, format!("Shared  ·  {}", signature.trim()));
            self.field_ui(ui, 2, range.end - body.trim_start().len()..range.end, &name);
            let Some(range) = self.doc.definition(&name) else {
                break;
            };
            source = self.doc.library[range]
                .split_once('=')
                .unwrap()
                .1
                .to_owned();
        }
    }

    fn wrap(&mut self, name: &str) {
        let s = &mut self.doc.forms[self.side];
        let selected = self.field == self.side
            && s.get(self.selection.clone()).is_some_and(|text| {
                tokens(text)
                    .windows(2)
                    .any(|w| expression::identifier(&w[0].text) && w[1].text == "(")
            });
        let range = if selected {
            self.selection.clone()
        } else {
            0..s.len()
        };
        let part = &s[range.clone()];
        let wrapped = match name {
            "spin" => format!("spin(0.36 * t, {part})"),
            "radial" => format!("radial(6, {part})"),
            "fbm" => format!("fbm({part}, 0.09, 3.8)"),
            _ => unreachable!(),
        };
        let pos = range.start
            + if name == "fbm" {
                wrapped.rfind("0.09").unwrap()
            } else {
                name.len() + 1
            };
        self.field = self.side;
        self.selection = pos..pos;
        s.replace_range(range, &wrapped);
    }

    fn tools(&mut self, ui: &mut Ui) {
        let library = self.doc.library.clone();
        let s = self.doc.field(self.field);
        let pos = s.floor_char_boundary(self.selection.start.min(s.len()));
        let num = at(s, pos).filter(|t| t.number().is_some());
        let hint_pos = at(s, pos)
            .filter(|t| expression::identifier(&t.text) && s[t.span.end..].starts_with('('))
            .map_or(pos, |t| t.span.end + 1);
        let (signature, param) = hint(s, hint_pos, &library);
        let empty = if self.field == 2 {
            let start = s[..pos].rfind('\n').map_or(0, |i| i + 1);
            let line = s[start..].split('\n').next().unwrap();
            let body = line.split_once('=').map_or(0, |(head, _)| head.len() + 1);
            let base = start + body;
            empty_call(&line[body..], pos.saturating_sub(base))
                .map(|(r, c)| (base + r.start..base + r.end, c))
        } else {
            empty_call(s, pos)
        };
        let mut wrap = None;
        ui.horizontal_wrapped(|ui| {
            if !self.error.is_empty() {
                ui.colored_label(GOLD, format!("Preview held · {}", self.error));
            } else if let Some(n) = &num {
                ui.monospace(signature);
                ui.colored_label(GOLD, format!("{param} = {}", n.text));
            } else if !signature.is_empty() {
                ui.monospace(signature);
            } else {
                ui.weak("Click a number to type or animate it.");
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(num.is_some(), egui::Button::new("+ Sine"))
                .clicked()
                && let Some(tok) = num
            {
                let amount = (tok.number().unwrap().abs() * 0.42).max(0.008);
                let prefix = format!(
                    "({} + {:.*} * sin(",
                    tok.text,
                    if amount < 0.1 { 3 } else { 2 },
                    amount
                );
                let pos = tok.span.start + prefix.len();
                s.replace_range(tok.span, &format!("{prefix}2.0 * t))"));
                self.selection = pos..pos;
            }
            if ui
                .add_enabled(empty.is_some(), egui::Button::new("Show inputs"))
                .clicked()
                && let Some((span, call)) = empty
            {
                let pos = span.start + call.find('(').unwrap() + 1;
                self.selection = pos..pos;
                s.replace_range(span, &call);
            }
            for (name, k) in [("+ Spin", "spin"), ("+ Radial", "radial"), ("+ FBM", "fbm")] {
                if ui.button(name).clicked() {
                    wrap = Some(k);
                }
            }
        });
        if let Some(name) = wrap {
            self.wrap(name);
        }
        ui.horizontal_wrapped(|ui| {
            for name in ["circle", "tentacle", "petal", "ring", "eye", "orb"] {
                let spec = builtin(name).unwrap();
                if ui
                    .button(format!("{name}()"))
                    .on_hover_text(format!("{name}({})", spec.params))
                    .clicked()
                {
                    self.doc.forms[self.side] = format!("{name}({})", spec.defaults);
                    self.field = self.side;
                    let first = name.len() + 1;
                    self.selection = first..first;
                }
            }
        });
    }

    fn save_ui(&mut self, ui: &mut Ui) {
        let start = ui
            .add_enabled(self.error.is_empty(), egui::Button::new("Save as function"))
            .clicked();
        if start {
            self.show_parts = false;
            self.style = default();
            self.all_source = false;
            self.save = Some(Save::new(&self.doc.forms[self.side], &self.doc.library));
        }
        let Some(save) = &mut self.save else {
            return;
        };
        let mut commit = false;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            let name = ui.add(
                egui::TextEdit::singleline(&mut save.name)
                    .id(egui::Id::new("function-name"))
                    .desired_width(140.)
                    .hint_text("Function name"),
            );
            if start {
                name.request_focus();
            }
            commit = ui.button("Save").clicked()
                || (name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            cancel =
                ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
        });
        ui.weak("Expose checked inputs. Others stay in the definition.");
        ui.horizontal_wrapped(|ui| {
            for input in &mut save.inputs {
                ui.checkbox(
                    &mut input.exposed,
                    format!("{}  {}", input.name, &save.source[input.span.clone()]),
                );
            }
        });
        if cancel {
            self.save = None;
            return;
        }
        if save.source != self.doc.forms[self.side] {
            ui.label("Shape changed. Press Save as function again.");
            return;
        }
        if !expression::identifier(save.name.trim()) {
            if !save.name.is_empty() || commit {
                ui.colored_label(GOLD, "Enter an unused function name.");
            }
            return;
        }
        let (def, call) = save.finish();
        let mut proposed = self.doc.clone();
        proposed.library.push('\n');
        proposed.library.push_str(&def);
        proposed
            .samples
            .insert(def.split_once('=').unwrap().0.trim().into(), call.clone());
        proposed.forms[self.side] = call;
        if let Err(msg) = proposed.compile() {
            ui.colored_label(GOLD, msg);
        } else if commit {
            self.doc = proposed;
            self.expanded = vec![save.name.trim().to_owned()];
            self.field = self.side;
            let pos = save.name.trim().len() + 1;
            self.selection = pos..pos;
            self.save = None;
        }
    }

    fn panel(&mut self, ui: &mut Ui) {
        self.typed = None;
        self.slider_changed = false;
        if !ui.input(|i| i.pointer.primary_down()) {
            self.sliding = false;
        }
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
            let editing_name = ui.memory(|m| m.has_focus(egui::Id::new("function-name")));
            let redo = !editing_name
                && ui.input_mut(|i| {
                    i.consume_key(
                        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                        egui::Key::Z,
                    )
                });
            let undo = !editing_name
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z));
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
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Left", "Right"].into_iter().enumerate() {
                if ui.selectable_label(self.side == i, name).clicked() {
                    self.side = i;
                    self.style = default();
                    self.expanded.clear();
                    self.field = i;
                    self.save = None;
                    self.selection = 0..0;
                }
            }
            ui.separator();
            for &(name, form) in &STARTERS {
                if ui.button(name).clicked() {
                    self.show_parts = true;
                    self.style = default();
                    self.doc.forms[self.side] = form.into();
                    self.all_source = false;
                    self.expanded.clear();
                    self.field = self.side;
                    self.selection = 0..0;
                }
            }
        });
        egui::ScrollArea::vertical()
            .id_salt(self.side)
            .show(ui, |ui| {
                ui.label(RichText::new("Drag gold numbers  ·  Shift for fine changes").color(GOLD));
                ui.add_enabled_ui(self.error.is_empty(), |ui| self.parts_ui(ui));
                ui.separator();
                self.field_ui(ui, self.side, 0..self.doc.forms[self.side].len(), "form");
                if !self.all_source {
                    self.expand_ui(ui);
                }
                self.tools(ui);
                self.save_ui(ui);
                ui.separator();
                ui.strong("Shared functions");

                ui.horizontal_wrapped(|ui| {
                    ui.label("Use");
                    for (signature, call) in self.doc.calls().into_iter().rev() {
                        if ui.button(signature).on_hover_text(&call).clicked() {
                            self.doc.forms[self.side] = call;
                            self.all_source = false;
                            self.expanded.clear();
                            self.field = self.side;
                            let pos = tokens(&self.doc.forms[self.side])
                                .into_iter()
                                .find(|t| t.number().is_some())
                                .map_or(0, |t| t.span.start);
                            self.selection = pos..pos;
                        }
                    }
                });
                if ui.selectable_label(self.all_source, "All source").clicked() {
                    self.all_source = !self.all_source;
                    self.selection = 0..0;
                }
                if self.all_source {
                    self.field_ui(ui, 2, 0..self.doc.library.len(), "source");
                }
                ui.label("Type ring() and choose Show inputs to reveal defaults.");
                ui.label("Select a call to wrap it, or wrap the whole creature.");
                ui.label("One definition per line. Edit it to change every call.");
            });
        if self.doc != prev {
            if !traveling && !dragging && self.drag.is_none() {
                let now = ui.input(|i| i.time);
                if self.slider_changed {
                    if !self.sliding {
                        self.remember(prev);
                    }
                    self.sliding = true;
                } else if let Some(field) = self.typed {
                    self.remember_typing(prev, field, now);
                } else {
                    self.remember(prev);
                }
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
    fn neutral_geometry_has_no_global_motion_or_effects() {
        let shader = include_str!("spirit.wgsl");
        let fragment = shader.split("@fragment").nth(1).unwrap();
        assert!(!fragment.contains("let fade"));
        assert!(!fragment.contains("local - vec2"));
        for source in [
            "circle(0.9)",
            "ring()",
            "tile()",
            "diamond()",
            "radial(4, tile())",
        ] {
            let code = expression::compile(&[source.into(), source.into()], "")
                .unwrap()
                .code;
            assert!(!code.contains("surface("));
            assert!(!code.contains("sin("));
        }
    }

    #[test]
    fn opening_marks_keep_a_flat_layer_next_to_a_colored_effect() {
        let mut doc = Document::default();
        assert!(doc.forms[1].contains("marks("));
        let code = doc.compile().unwrap().code;
        let marks = code.split_once("fn right_form").unwrap().1;
        assert!(marks.contains("paint("));
        assert!(!marks.contains("surface("));
        doc.forms[1] =
            "join(move(-0.6,0,tile()),move(0.6,0,finish(0,rgb(1,0,0,circle(0.3)))))".into();
        let mixed = doc.compile().unwrap().code;
        let right = mixed.split_once("fn right_form").unwrap().1;
        assert_eq!(right.matches("surface(").count(), 1);
        assert!(right.contains("combine("));
        doc.forms[1] = doc.forms[1].replace("0.3", "0.45");
        assert_eq!(mixed, doc.compile().unwrap().code);
    }

    #[test]
    fn one_starter_can_change_structure_motion_and_surface_in_place() {
        let doc = Document::default();
        for part in ["fan(5", "sway(", "finish("] {
            assert!(doc.library.contains(part), "no editable {part}");
        }
        let mut varied = doc.clone();
        varied.library = varied.library.replace("fan(5", "fan(9");
        let a = doc.compile().unwrap();
        let b = varied.compile().unwrap();
        assert_ne!(a.values, b.values);
        assert_eq!(a.code, b.code);
    }

    #[test]
    fn plain_circle_has_no_automatic_eye_and_two_eyes_survive_a_union() {
        let shader = include_str!("spirit.wgsl");
        let fragment = shader.split("@fragment").nth(1).unwrap();
        assert!(
            !fragment.contains("let blink"),
            "blink belongs to eye() only"
        );
        let mut doc = Document {
            forms: [
                "circle(0.9)".into(),
                "join(circle(0.9), move(-0.4, 0.1, eye(0.14)), move(0.3, 0, eye(0.15)))".into(),
            ],
            ..Default::default()
        };
        let program = doc.compile().unwrap();
        let (plain, pair) = program.code.split_once("fn right_form").unwrap();
        assert!(!plain.contains("iris("));
        assert_eq!(pair.matches("iris(").count(), 2);
        assert!(
            pair.contains("combine("),
            "preserve iris detail inside the body"
        );
        doc.forms[1] = doc.forms[1].replace("-0.4", "-0.1").replace("0.15", "0.3");
        assert_eq!(doc.compile().unwrap().code, program.code);
    }

    #[test]
    fn starter_calls_open_as_editable_compositions() {
        let doc = Document::default();
        for name in ["jelly", "bell", "arms", "ember", "petals"] {
            assert!(
                doc.calls()
                    .iter()
                    .any(|(sig, _)| sig.starts_with(&format!("{name}("))),
                "missing shared {name}"
            );
            assert!(!include_str!("spirit.wgsl").contains(&format!("fn {name}(")));
        }
        let code = doc.compile().unwrap().code;
        let (jelly, ember) = code.split_once("fn right_form").unwrap();
        assert!(jelly.contains("iris("));
        assert!(!ember.contains("iris("));
        let bloom = Document {
            forms: [STARTERS[2].1.into(), STARTERS[2].1.into()],
            ..doc
        };
        assert!(!bloom.compile().unwrap().code.contains("iris("));
    }

    #[test]
    fn saved_nested_calls_share_arm_edits_and_recover_from_invalid_source() {
        let mut lab = Lab::default();
        let mut save = Save::new(&lab.doc.forms[0], &lab.doc.library);
        save.name = "mist".into();
        save.inputs[1].exposed = false;
        let (def, call) = save.finish();
        lab.doc.library.push_str(&format!("\n{def}"));
        lab.doc.forms = [call, "mist(0.6)".into()];
        let before = lab.doc.clone();
        let initial = before.compile().unwrap();
        assert!(before.library.contains("arms("));
        lab.doc.library = before.library.replace("arms(", "arms((");
        assert!(lab.doc.compile().is_err());
        lab.doc = before.clone();
        let count = before.library.find("fan(5").unwrap() + 4;
        let slot = before.slot(2, count);
        lab.doc.library.replace_range(count..count + 1, "7");
        let changed = lab.doc.compile().unwrap();
        assert_eq!(initial.code, changed.code);
        assert_eq!(changed.values[slot], 7.);
        let knob = format!("knobs[{}][{}]", slot / 4, slot % 4);
        for side in changed.code.split("fn right_form") {
            assert!(side.contains(&knob));
        }
        assert!(changed.values.ends_with(&[0.91, 0.6]));
        lab.remember(before);
        lab.history(false);
        assert_eq!(lab.doc.compile().unwrap(), initial);
    }

    #[test]
    fn drag_slots_match_source_even_when_calls_repeat() {
        let doc = Document {
            library: "drift(a) = move(-0.5, 0, circle(a))".into(),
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
        let mut save = Save::new("move(-0.2, 0, oval(0.5, 0.7))", "");
        save.name = "seed".into();
        for input in &mut save.inputs[1..] {
            input.exposed = false;
        }
        let (def, call) = save.finish();
        assert_eq!(def, "seed(x) = move(x, 0, oval(0.5, 0.7))");
        assert_eq!(call, "seed(-0.2)");
        let doc = Document {
            forms: [call.clone(), "seed(0.3)".into()],
            samples: BTreeMap::from([("seed(x)".into(), call.clone())]),
            library: def,
        };
        assert_eq!(doc.calls()[0].1, call);
        assert_eq!(doc.compile().unwrap().values, [0., 0.5, 0.7, -0.2, 0.3]);
    }

    #[test]
    fn wrap_selection_then_whole_form_and_travel_history() {
        let mut lab = Lab::default();
        let initial = lab.doc.clone();
        lab.selection = 8..25;
        lab.wrap("spin");
        assert_eq!(
            lab.doc.forms[0],
            "breathe(spin(0.36 * t, jelly(0.91, 0.67)))"
        );
        lab.wrap("radial");
        assert_eq!(
            lab.doc.forms[0],
            "radial(6, breathe(spin(0.36 * t, jelly(0.91, 0.67))))"
        );
        let edited = lab.doc.clone();
        lab.remember(initial.clone());
        lab.history(false);
        assert!(lab.doc == initial);
        lab.history(true);
        assert!(lab.doc == edited);
        lab.doc.compile().unwrap();
    }

    #[test]
    fn drag_sensitivity_and_precision_follow_the_initial_literal() {
        assert_eq!(scrub("6", true, 27., false), "9");
        assert_eq!(scrub("8", true, 500., false), "24");
        assert_eq!(scrub("8", true, -500., false), "1");
        assert_eq!(scrub("8", true, 60., true), "9");
        assert_eq!(scrub("0.058", false, 10., false), "0.078");
        assert_eq!(scrub("0.058", false, 10., true), "0.0610");
        assert_eq!(scrub("2.0", false, 50., false), "2.90");
        assert_eq!(scrub("-0.4", false, 50., false), "-0.22");
    }

    #[test]
    fn name_inputs_from_nested_calls_and_keep_exposure_independent() {
        let mut save = Save::new(
            "join(move(0, -0.5, ring(0.3)), mist(0.7), ring(0.1))",
            "mist(radius) = orb(radius)",
        );
        assert_eq!(
            save.inputs
                .iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>(),
            ["x", "y", "radius", "radius2", "radius3"]
        );
        assert!(save.inputs.iter().all(|i| i.exposed));
        save.inputs[1].exposed = false;
        save.name = "cloud".into();
        let (def, call) = save.finish();
        assert_eq!(call, "cloud(0, 0.3, 0.7, 0.1)");
        assert!(def.contains("move(x, -0.5, ring(radius))"));
        let source = "join(ring(), orb( ))";
        assert_eq!(empty_call(source, 15).unwrap().1, "orb(0.25)");
        assert_eq!(empty_call(source, 0).unwrap().1, "ring(0.55, 0.026)");
    }

    #[test]
    fn numeric_selection_wraps_the_whole_form_and_typing_groups_by_field() {
        let mut lab = Lab {
            selection: 14..18,
            ..Default::default()
        };
        lab.wrap("spin");
        assert_eq!(
            lab.doc.forms[0],
            "spin(0.36 * t, breathe(jelly(0.91, 0.67)))"
        );
        for (now, field, len) in [(0., 0, 1), (0.5, 0, 1), (1.06, 0, 2), (1.1, 2, 3)] {
            let prev = lab.doc.clone();
            lab.doc.field(field).push(' ');
            lab.remember_typing(prev, field, now);
            assert_eq!(lab.undo.len(), len);
        }
    }
}

#[cfg(test)]
mod workflow;
