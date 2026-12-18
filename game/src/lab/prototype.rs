//! Experimental surface. Only a successful lowering changes the live preview.
use super::*;
use egui::{
    Key, TextEdit,
    text::{CCursor, CCursorRange},
};
type Span = std::ops::Range<usize>;

const EXAMPLE: &str =
    "Combine(Repeat(Translate(Circle, vec2(2.0 * sin(Time + Index * 0.5), Index)), 3), Rect)";
const SHAPES: &[(&str, &str)] = &[
    ("Circle", "Circle"),
    ("Rect", "Rect"),
    ("Translate", "Translate(Circle, vec2(0.0, 0.0))"),
    ("Repeat", "Repeat(Circle, 3)"),
    ("Combine", "Combine(Circle, Rect)"),
];
const NUMBERS: &[(&str, &str)] = &[
    ("Time", "Time"),
    ("Index", "Index"),
    ("sin", "sin(0.0)"),
    ("cos", "cos(0.0)"),
];
const MATH: &[(&str, &str)] = &[
    ("sin", "sin($)"),
    ("cos", "cos($)"),
    ("Multiply", "2.0 * ($)"),
    ("Add", "($) + 1.0"),
];
const WRAP: &[(&str, &str)] = &[
    ("Translate", "Translate($, vec2(0.0, 0.0))"),
    ("Repeat", "Repeat($, 3)"),
    ("Combine", "Combine($, Rect)"),
];

fn vocabulary() -> Library {
    let mut lib = library();
    lib.retain(|k, _| {
        matches!(
            k.as_str(),
            "Time"
                | "Index"
                | "Sine"
                | "Cosine"
                | "Join"
                | "Plus"
                | "Minus"
                | "Times"
                | "Divide"
                | "Negate"
        )
    });
    lib.get_mut("Join").unwrap().name = "Combine".into();
    for (key, name, fields) in [
        ("Circle", "Circle", ""),
        ("Rect", "Rect", ""),
        ("@vector", "vec2", "x y"),
        ("Translate", "Translate", "shape offset"),
        ("Repeat", "Repeat", "shape count"),
    ] {
        let inputs = fields
            .split_whitespace()
            .map(|s| {
                Input::new(
                    s,
                    if matches!(s, "shape" | "offset") {
                        Shape
                    } else {
                        Number
                    },
                    Node::number(0.),
                )
            })
            .collect();
        lib.insert(
            key.into(),
            Spec {
                name: name.into(),
                inputs,
                group: "Prototype",
                output: Shape,
                help: "",
                body: None,
                revision: 0,
                hidden: false,
            },
        );
    }
    lib
}
fn lower(n: &Node, inside: bool) -> Result<Node, String> {
    let num = Node::number;
    let call = Node::call;
    if n.literal() {
        return Ok(n.clone());
    }
    let a = &n.args;
    let units = |v: Node| call("Times", vec![num(28.), v]);
    Ok(match n.op.as_str() {
        "Circle" => call("Disc", vec![num(13.)]),
        "Rect" => call("Tile", vec![num(34.), num(20.)]),
        "Translate" => {
            if a[1].op != "@vector" {
                return Err("Translate needs a vec2 offset".into());
            }
            let v = &a[1].args;
            call(
                "Move",
                vec![
                    units(lower(&v[0], inside)?),
                    units(lower(&v[1], inside)?),
                    lower(&a[0], inside)?,
                ],
            )
        }
        "Repeat" => call(
            "Fan",
            vec![lower(&a[1], inside)?, num(0.), num(0.), lower(&a[0], true)?],
        ),
        "@vector" => return Err("Use vec2 as a Translate offset".into()),
        "Index" if !inside => return Err("Index needs an enclosing Repeat".into()),
        op => call(
            op,
            a.iter()
                .map(|x| lower(x, inside))
                .collect::<Result<_, _>>()?,
        ),
    })
}
fn format_call(text: &syntax::Text, path: &Path, depth: usize) -> String {
    let span = &text.spans[path];
    let raw = &text.raw[span.all.clone()];
    let name = &text.raw[span.token.clone()];
    if !matches!(name, "Combine" | "Repeat" | "Translate" | "vec2") {
        return raw.into();
    }
    let children: Vec<_> = (0..)
        .map(|i| child(path, i))
        .take_while(|p| text.spans.contains_key(p))
        .collect();
    let parts: Vec<_> = children
        .iter()
        .map(|p| format_call(text, p, depth + 1))
        .collect();
    let flat = format!("{}({})", name, parts.join(", "));
    if flat.len() + depth * 2 <= 42 && !flat.contains('\n') {
        return flat;
    }
    let pad = "  ".repeat(depth);
    format!(
        "{name}(\n{pad}  {}\n{pad})",
        parts.join(&format!(",\n{pad}  "))
    )
}
fn score(name: &str, q: &str) -> usize {
    let name = name.to_ascii_lowercase();
    let q = q.to_ascii_lowercase();
    let mut chars = name.chars();
    if name == q {
        6
    } else if name.starts_with(&q) {
        5
    } else if name.contains(&q) {
        3
    } else if q.chars().all(|c| chars.any(|x| x == c)) {
        if name.as_bytes().first() == q.as_bytes().first() {
            return 4;
        }
        2
    } else if q.chars().all(|c| name.contains(c)) {
        1
    } else {
        0
    }
}
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Actions,
    Replace,
    Wrap,
    Add,
    Complete,
}
struct Picker {
    mode: Mode,
    range: Span,
    query: String,
    index: usize,
    number: bool,
    indexed: bool,
}
impl Picker {
    fn choices(&self) -> Vec<(&'static str, &'static str)> {
        let mut list = match (self.mode, self.number) {
            (Mode::Wrap, true) => MATH.to_vec(),
            (Mode::Wrap, false) => WRAP.to_vec(),
            (Mode::Complete, true) => NUMBERS.to_vec(),
            (Mode::Complete, false) => [SHAPES, &[("vec2", "vec2(0.0, 0.0)")]].concat(),
            (_, true) => NUMBERS.to_vec(),
            _ => SHAPES.to_vec(),
        };
        list.retain(|(n, _)| *n != "Index" || self.indexed);
        list.sort_by_key(|(n, _)| std::cmp::Reverse(score(n, &self.query)));
        list
    }
}
pub(super) struct Editor {
    raw: String,
    lib: Library,
    parsed: Option<(syntax::Text, Node)>,
    dirty: bool,
    error: String,
    picker: Option<Picker>,
    selection: Option<Span>,
    folds: BTreeSet<Path>,
    hints: bool,
    auto: bool,
    drag: Option<(Span, f32, bool)>,
    past: Vec<String>,
    future: Vec<String>,
    caret: usize,
    #[cfg(test)]
    pub(super) points: Vec<egui::Pos2>,
}
impl Editor {
    pub fn new() -> Self {
        Self {
            raw: String::new(),
            lib: vocabulary(),
            parsed: None,
            dirty: true,
            error: String::new(),
            picker: None,
            selection: None,
            folds: default(),
            hints: false,
            auto: true,
            drag: None,
            past: vec![],
            future: vec![],
            caret: 0,
            #[cfg(test)]
            points: vec![],
        }
    }
    fn update(&mut self, lab: &mut Lab) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.parsed = None;
        let result = syntax::Text::parse(&self.raw, &self.lib, &[])
            .map_err(|(_, s)| s)
            .and_then(|(text, n)| {
                let mut doc = lab.doc.clone();
                doc.roots[lab.side] = lower(&n, false)?;
                let output = doc.render()?;
                self.parsed = Some((text, n));
                lab.show(output);
                Ok(())
            });
        self.error = result.err().unwrap_or_default();
    }
    fn layout(ui: &Ui, raw: &str, width: f32) -> std::sync::Arc<egui::Galley> {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width;
        let mut rest = raw;
        while let Some(c) = rest.chars().next() {
            let len = if c.is_alphabetic() {
                rest.find(|v: char| !v.is_alphanumeric())
                    .unwrap_or(rest.len())
            } else {
                c.len_utf8()
            };
            let (token, tail) = rest.split_at(len);
            let hint = tail.starts_with(':');
            let color = if hint {
                QUIET
            } else if c.is_ascii_digit() || c == '.' {
                GOLD
            } else if matches!(token, "Time" | "Index") {
                LINK
            } else if c.is_alphabetic() {
                MINT
            } else {
                Color32::LIGHT_GRAY
            };
            job.append(
                token,
                0.,
                egui::text::TextFormat {
                    font_id: egui::FontId::monospace(if hint { 12. } else { 15. }),
                    line_height: Some(23.),
                    color,
                    ..default()
                },
            );
            rest = tail;
        }
        ui.fonts_mut(|f| f.layout_job(job))
    }
    fn record(&mut self) {
        if self.past.len() >= 100 {
            self.past.remove(0);
        }
        self.past.push(self.raw.clone());
        self.future.clear();
    }
    fn change(&mut self, range: Span, s: &str) {
        self.record();
        self.raw.replace_range(range, s);
        if self.auto
            && let Ok((text, _)) = syntax::Text::parse(&self.raw, &self.lib, &[])
        {
            self.raw = format_call(&text, &vec![], 0)
        }
        self.dirty = true;
        self.folds.clear();
        self.picker = None;
        self.selection = None;
    }
    fn apply(&mut self, p: &Picker, template: &str) {
        let old = &self.raw[p.range.clone()];
        let value = match p.mode {
            Mode::Wrap => template.replace('$', old),
            Mode::Add if old.starts_with("Combine(") && old.ends_with(')') => {
                format!("{}, {template})", &old[..old.len() - 1])
            }
            Mode::Add => format!("Combine({old}, {template})"),
            _ => template.into(),
        };
        self.change(p.range.clone(), &value);
        if p.mode == Mode::Complete && template.contains('(') {
            if let Ok((text, _)) = syntax::Text::parse(&self.raw, &self.lib, &[]) {
                let first = text
                    .spans
                    .values()
                    .filter(|s| {
                        s.token.start >= p.range.start
                            && self.raw[s.token.clone()].parse::<f32>().is_ok()
                    })
                    .min_by_key(|s| s.token.start);
                if let Some(s) = first {
                    self.selection = Some(s.token.clone())
                }
            }
        }
    }
    fn completion(&mut self) {
        let before = &self.raw[..self.caret];
        let word = before
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap();
        self.picker = None;
        if !word.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return;
        }
        let mut stack = vec![];
        for (i, c) in before.char_indices() {
            match c {
                '(' => stack.push((
                    before[..i]
                        .trim_end()
                        .rsplit(|c: char| !c.is_ascii_alphanumeric())
                        .next()
                        .unwrap_or(""),
                    0usize,
                )),
                ')' => {
                    stack.pop();
                }
                ',' => {
                    if let Some(x) = stack.last_mut() {
                        x.1 += 1
                    }
                }
                _ => {}
            }
        }
        self.picker = Some(Picker {
            mode: Mode::Complete,
            range: self.caret - word.len()..self.caret,
            query: word.into(),
            index: 0,
            number: stack
                .iter()
                .rev()
                .find(|(name, _)| !name.is_empty())
                .is_some_and(|(name, i)| {
                    matches!(*name, "vec2" | "sin" | "cos") || (*name == "Repeat" && *i == 1)
                }),
            indexed: stack.contains(&("Repeat", 0)),
        });
    }
    fn ui_picker(&mut self, ui: &mut Ui) {
        let Some(mut p) = self.picker.take() else {
            return;
        };
        if p.mode == Mode::Actions {
            ui.horizontal_wrapped(|ui| {
                for (label, mode) in [
                    ("Replace", Mode::Replace),
                    ("Wrap", Mode::Wrap),
                    ("Add", Mode::Add),
                ] {
                    if !(p.number && mode == Mode::Add) && ui.button(label).clicked() {
                        p.mode = mode;
                    }
                }
            });
        } else {
            if p.mode != Mode::Complete {
                let field = ui.add(TextEdit::singleline(&mut p.query).hint_text("Find a function"));
                field.request_focus();
                if field.changed() {
                    p.index = 0
                }
            }
            let choices = p.choices();
            let count = choices
                .iter()
                .take_while(|(name, _)| score(name, &p.query) > 0)
                .count();
            let key = |key| ui.input(|i| i.key_pressed(key));
            if key(Key::ArrowDown) {
                p.index += 1
            }
            if key(Key::ArrowUp) {
                p.index = p.index.saturating_sub(1)
            }
            p.index = p.index.min(count.saturating_sub(1));
            let mut pick = None;
            if count > 0 && key(Key::Enter) {
                pick = Some(choices[p.index].1)
            }
            egui::ScrollArea::vertical()
                .id_salt("choices-prototype")
                .max_height(ui.available_height().max(64.))
                .show(ui, |ui| {
                    for (i, (name, template)) in choices.iter().enumerate() {
                        let response = ui.add_enabled(
                            i < count,
                            egui::Button::selectable(p.index == i && i < count, *name)
                                .min_size(vec2(ui.available_width(), 26.)),
                        );
                        if response.clicked() {
                            pick = Some(*template)
                        }
                        if p.index == i
                            && ui.input(|k| {
                                k.key_pressed(Key::ArrowDown) || k.key_pressed(Key::ArrowUp)
                            })
                        {
                            response.scroll_to_me(None)
                        }
                    }
                });
            if let Some(template) = pick {
                self.apply(&p, template);
                return;
            }
        }
        self.picker = Some(p);
    }
    pub fn ui(&mut self, ui: &mut Ui, lab: &mut Lab) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Example").clicked() {
                self.change(0..self.raw.len(), EXAMPLE)
            }
            if ui.button("Clear").clicked() {
                self.change(0..self.raw.len(), "")
            }
            for redo in [false, true] {
                let (src, dst, label) = if redo {
                    (&mut self.future, &mut self.past, "Redo")
                } else {
                    (&mut self.past, &mut self.future, "Undo")
                };
                if ui
                    .add_enabled(!src.is_empty(), egui::Button::new(label))
                    .clicked()
                {
                    dst.push(std::mem::replace(&mut self.raw, src.pop().unwrap()));
                    self.dirty = true;
                    self.picker = None;
                    self.folds.clear();
                    self.selection = None;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.hints, "Hints");
            ui.checkbox(&mut self.auto, "Auto format");
            ui.label(if lab.side == 0 { "Left" } else { "Right" });
        });
        self.update(lab);
        let id = ui.id().with("prototype-text");
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.picker = None;
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        if self
            .picker
            .as_ref()
            .is_some_and(|p| p.mode == Mode::Actions)
            && ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }
                    )
                })
            })
        {
            self.picker = None;
        }
        if ctx.memory(|m| m.has_focus(id))
            && let Some((text, _)) = &self.parsed
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab))
        {
            self.selection = text
                .spans
                .values()
                .filter(|s| self.raw[s.token.clone()].parse::<f32>().is_ok())
                .min_by_key(|s| (s.token.start < self.caret, s.token.start))
                .map(|s| s.token.clone());
            self.picker = None;
        }
        if let Some(r) = self.selection.take() {
            let mut state = TextEdit::load_state(&ctx, id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(r.start),
                CCursor::new(r.end),
            )));
            state.store(&ctx, id);
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let typing = ctx.memory(|m| m.has_focus(id))
            && self.drag.is_none()
            && !ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released());
        let (mut shown, map) = self.display(typing);
        let before = shown.clone();
        let mut intercepted = vec![];
        if ctx.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowRight)) {
            self.picker = None;
        }
        if self
            .picker
            .as_ref()
            .is_some_and(|p| p.mode == Mode::Complete)
        {
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    if matches!(
                        e,
                        egui::Event::Key {
                            key: Key::Enter | Key::ArrowUp | Key::ArrowDown,
                            pressed: true,
                            ..
                        }
                    ) {
                        intercepted.push(e.clone());
                        false
                    } else {
                        true
                    }
                })
            });
        }
        let height =
            (ui.available_height() - if self.picker.is_some() { 170. } else { 60. }).max(64.);
        let area = egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| {
                TextEdit::multiline(&mut shown)
                    .id(id)
                    .font(egui::FontId::monospace(15.))
                    .desired_width(ui.available_width())
                    .desired_rows(3)
                    .layouter(&mut |ui, t, width| Self::layout(ui, t.as_str(), width))
                    .hint_text("Type or choose a primitive")
                    .show(ui)
            });
        ctx.input_mut(|i| i.events.extend(intercepted));
        let out = area.inner;
        #[cfg(test)]
        {
            self.points = (0..before.chars().count())
                .map(|i| {
                    let at = |j| out.galley.pos_from_cursor(CCursor::new(j));
                    at(i).union(at(i + 1)).center() + out.galley_pos.to_vec2()
                })
                .collect();
        }
        if let Some(r) = out.cursor_range {
            self.caret = r.primary.index;
        }
        if shown != before && before == self.raw {
            self.record();
            self.raw = shown;
            self.dirty = true;
            self.folds.clear();
            let pos = out.cursor_range.map_or(0, |r| r.primary.index);
            self.caret = self
                .raw
                .char_indices()
                .nth(pos)
                .map_or(self.raw.len(), |(i, _)| i);
            self.completion();
        } else if out.response.clicked() || out.response.dragged() || out.response.hovered() {
            let pointer = ctx.pointer_hover_pos().unwrap_or_default();
            let idx = out.galley.cursor_from_pos(pointer - out.galley_pos).index;
            let offset = map.get(idx).copied().unwrap_or(self.raw.len());
            let mut hit = false;
            if let Some((text, root)) = &self.parsed {
                for (path, s) in &text.spans {
                    let folded = self.folds.contains(path);
                    if !(s.token.start..=s.token.end + 1).contains(&offset) {
                        continue;
                    }
                    let at = |b| {
                        out.galley
                            .pos_from_cursor(CCursor::new(map.partition_point(|v| *v < b)))
                            .translate(out.galley_pos.to_vec2())
                    };
                    let rect = at(s.token.start).union(at(s.token.end)).expand(1.);
                    let can_fold = s.token.start == s.all.start
                        && text.raw[s.token.end..s.all.end].starts_with('(');
                    let bracket = at(s.token.end).union(at(s.token.end + 1));
                    if can_fold && !folded && bracket.contains(pointer) {
                        ui.painter()
                            .rect_filled(bracket, 2., GOLD.gamma_multiply(0.35));
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        out.response.clone().on_hover_text("Collapse call");
                        if out.response.clicked() {
                            self.folds.insert(path.clone());
                            self.picker = None;
                            self.selection = None;
                            ctx.memory_mut(|m| m.surrender_focus(id));
                        }
                        hit = true;
                        break;
                    }
                    if !rect.contains(pointer) && !(folded && offset == s.token.end) {
                        continue;
                    }
                    hit = true;
                    let n = root.at(path);
                    let number = n.literal() || self.lib[&n.op].output == Number;
                    let repeat = (0..path.len())
                        .rev()
                        .find(|&i| root.at(&path[..i]).op == "Repeat" && path[i] == 0);
                    let indexed = repeat.is_some();
                    ui.painter()
                        .rect_filled(rect, 2., MINT.gamma_multiply(0.23));
                    ctx.set_cursor_icon(if n.literal() {
                        egui::CursorIcon::ResizeHorizontal
                    } else {
                        egui::CursorIcon::PointingHand
                    });
                    if number {
                        let value = |index| thumbs::evaluate(&self.lib, n, lab.clock, index);
                        let mut uses_index = false;
                        n.walk(&mut vec![], &mut |_, v| uses_index |= v.op == "Index");
                        let label = if let Some(i) = repeat
                            && uses_index
                        {
                            let count = thumbs::evaluate(
                                &self.lib,
                                &root.at(&path[..i]).args[1],
                                lab.clock,
                                0.,
                            )
                            .round()
                            .clamp(1., 24.) as usize;
                            (0..count)
                                .map(|k| format!("Index {k}   {:.3}", value(k as f32)))
                                .collect::<Vec<_>>()
                                .join("\n")
                        } else {
                            format!("{:.3}", value(0.))
                        };
                        out.response.clone().on_hover_text(label);
                    }
                    if out.response.clicked() {
                        if folded {
                            self.folds.remove(path);
                            ctx.memory_mut(|m| m.surrender_focus(id));
                            self.picker = None;
                        } else {
                            self.selection = Some(s.all.clone());
                            if n.op == "@vector" {
                                self.picker = None;
                                break;
                            }
                            self.picker = Some(Picker {
                                mode: Mode::Actions,
                                range: s.all.clone(),
                                query: String::new(),
                                index: 0,
                                number,
                                indexed,
                            });
                        }
                    }
                    if n.literal()
                        && self.drag.is_none()
                        && ctx.input(|i| i.pointer.primary_pressed())
                    {
                        let count = path.last() == Some(&1)
                            && root.at(&path[..path.len() - 1]).op == "Repeat";
                        self.drag = Some((s.token.clone(), n.value, count));
                    }
                    break;
                }
            }
            if !hit && out.response.clicked() {
                self.picker = None;
                if before != self.raw {
                    self.selection = Some(offset..offset)
                }
            }
        }
        if let Some((r, start, count)) = self.drag.clone() {
            if out.response.dragged() {
                let m = ctx.input(|i| i.modifiers);
                let factor = if m.shift {
                    0.1
                } else if m.command {
                    10.
                } else {
                    1.
                };
                let delta = out.response.total_drag_delta().unwrap_or_default().x * factor;
                let v = if count {
                    (start + delta / 6.).round().clamp(1., 24.)
                } else {
                    (start + delta * 0.02).clamp(-999., 999.)
                };
                let value = format!("{}", (v * 1000.).round() / 1000.);
                if self.raw.get(r.clone()).is_some_and(|s| s != value) {
                    if out.response.drag_started() {
                        self.record()
                    }
                    self.raw.replace_range(r.clone(), &value);
                    self.dirty = true;
                    self.picker = None;
                    self.drag = Some((r.start..r.start + value.len(), start, count));
                }
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.drag = None
            }
        }
        self.update(lab);
        if self.raw.is_empty() && self.picker.is_none() {
            ui.label("Primitives");
            ui.horizontal(|ui| {
                for (label, value) in [("○ Circle", "Circle"), ("□ Rect", "Rect")] {
                    if ui.button(label).clicked() {
                        self.change(0..0, value);
                        break;
                    }
                }
            });
        }
        if let Some(p) = &self.picker
            && p.mode == Mode::Actions
            && let Some((t, _)) = &self.parsed
            && let Some((path, _)) = t.spans.iter().find(|(_, s)| {
                s.all == p.range && s.token.start == s.all.start && s.token.end < s.all.end
            })
            && ui.button("Collapse (…)").clicked()
        {
            self.folds.insert(path.clone());
            self.picker = None;
            self.selection = None;
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        if self.picker.is_none() && !self.raw.is_empty() && !self.error.is_empty() {
            ui.colored_label(GOLD, &self.error);
        }
        self.ui_picker(ui);
        self.update(lab);
    }
    // Display-only hints and folds are removed when the caret enters source text.
    fn display(&self, typing: bool) -> (String, Vec<usize>) {
        let Some((text, root)) = &self.parsed else {
            return (self.raw.clone(), vec![]);
        };
        if typing || (!self.hints && self.folds.is_empty()) {
            return (self.raw.clone(), (0..=self.raw.len()).collect());
        }
        let mut edits = vec![];
        for (p, s) in &text.spans {
            if self.folds.contains(p) {
                edits.push((s.token.end, s.all.end, "(…)".to_owned()))
            }
            if self.hints
                && let Some((&i, parent)) = p.split_last()
            {
                let op = &root.at(parent).op;
                if matches!(op.as_str(), "Translate" | "@vector" | "Repeat") {
                    edits.push((
                        s.all.start,
                        s.all.start,
                        format!("{}: ", self.lib[op].inputs[i].name),
                    ));
                }
            }
        }
        edits.sort();
        let mut map = vec![];
        let mut shown = String::new();
        let mut pos = 0;
        for (start, end, value) in edits {
            if start < pos {
                continue;
            }
            shown.push_str(&self.raw[pos..start]);
            map.extend(pos..start);
            shown.push_str(&value);
            map.extend(value.chars().map(|_| start));
            pos = end;
        }
        shown.push_str(&self.raw[pos..]);
        map.extend(pos..=self.raw.len());
        (shown, map)
    }
}
impl Editor {
    pub fn resume(&mut self) {
        self.dirty = true;
        self.drag = None;
        self.picker = None;
        self.selection = None;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn walkthrough() {
        let mut lab = Lab::default();
        let original = lab.doc.clone();
        let mut e = Editor::new();
        e.change(0..0, "Circle");
        for (token, mode, name, number) in [
            ("Circle", Mode::Wrap, "Translate", false),
            ("0.0", Mode::Wrap, "sin", true),
            ("0.0", Mode::Replace, "Time", true),
            ("sin", Mode::Wrap, "Multiply", true),
            ("Translate", Mode::Wrap, "Repeat", false),
            ("0.0", Mode::Replace, "Index", true),
            ("Repeat", Mode::Add, "Rect", false),
        ] {
            e.update(&mut lab);
            let (t, _) = e
                .parsed
                .as_ref()
                .unwrap_or_else(|| panic!("{} {}", e.raw, e.error));
            let range = t
                .spans
                .values()
                .find(|s| &e.raw[s.token.clone()] == token)
                .unwrap()
                .all
                .clone();
            let p = Picker {
                mode,
                range,
                query: name.into(),
                number,
                indexed: true,
                index: 0,
            };
            e.apply(&p, p.choices()[0].1);
        }
        e.update(&mut lab);
        assert!(e.error.is_empty(), "{} {}", e.raw, e.error);
        assert!(e.raw.contains("Index"));
        assert!(e.raw.contains("Rect"));
        assert!(lab.doc == original);
        let last = lab.program.clone();
        e.raw.pop();
        e.dirty = true;
        e.update(&mut lab);
        assert_eq!(lab.program, last);
    }
    #[test]
    fn folds_and_hints_are_only_presentation() {
        let mut lab = Lab::default();
        let mut e = Editor::new();
        e.change(0..0, EXAMPLE);
        e.update(&mut lab);
        assert!(e.error.is_empty(), "{}", e.error);
        let source = e.raw.clone();
        e.hints = true;
        let (text, map) = e.display(false);
        assert!(text.contains("x: "));
        assert_eq!(map[text.find("sin").unwrap()], source.find("sin").unwrap());
        e.folds.insert(vec![0]);
        assert!(e.display(false).0.contains("Repeat(…)"));
        assert_eq!(e.display(true).0, source);
    }
    #[test]
    fn fuzzy_completion_respects_scope() {
        let mut e = Editor::new();
        for (s, index) in [
            ("id", false),
            ("Repeat(Translate(Circle, vec2(0, id", true),
            ("Repeat(Circle, id", false),
        ] {
            e.raw = s.into();
            e.caret = s.len();
            e.completion();
            assert_eq!(
                e.picker
                    .as_ref()
                    .unwrap()
                    .choices()
                    .iter()
                    .any(|(n, _)| *n == "Index"),
                index
            );
        }
        assert!(score("Translate", "tnsl") > score("Translate", "zz"));
    }
}
#[cfg(test)]
impl Editor {
    pub(super) fn source(&self) -> &str {
        &self.raw
    }
}
