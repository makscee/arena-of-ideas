use super::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = arenaSelection)]
    pub(super) fn web_selection(value: &str);
}

pub(super) fn token(ui: &mut Ui, label: &str, color: Color32, selected: bool) -> egui::Response {
    let rich = RichText::new(label)
        .monospace()
        .size(14.)
        .color(color)
        .strong();
    ui.add(
        egui::Button::new(rich)
            .min_size(vec2(35., 34.))
            .fill(if selected {
                Color32::from_rgb(39, 81, 79)
            } else {
                Color32::from_rgb(30, 35, 43)
            }),
    )
}

use egui::{
    Key, Pos2, Rect, TextEdit,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
};
use syntax::Text;
#[derive(Default)]
pub struct Code {
    pub request_focus: bool,
    pub block: bool,
    pub hits: Vec<(Rect, Path)>,
    pub typing: Option<f64>,
    pub caret: usize,
    pub focused: bool,
    pub viewport: Option<Rect>,
    pub scroll_drag: Option<(Pos2, f32)>,
    pub select: Option<std::ops::Range<usize>>,
    pub fine: bool,
    pub precision: Option<(Path, f32)>,
    pub touch: bool,
    pub scroll: f32,
    pub scroll_to: Option<f32>,
}
impl Lab {
    pub fn parameters<'a>(&self, d: &'a Doc) -> &'a [Input] {
        self.edit.as_ref().map_or(&[], |e| &d.lib[&e.key].inputs)
    }
    pub fn text(&self) -> &Text {
        &self.doc.text[self.side]
    }
    pub fn sync_text(&self, doc: &mut Doc) {
        for side in 0..2 {
            if doc.text[side] != self.doc.text[side] {
                continue;
            }
            if self.edit.is_some() {
                if side == self.side {
                    doc.text[side] = self.text().update(
                        self.root(),
                        self.root_in(doc),
                        &doc.lib,
                        self.parameters(doc),
                    );
                }
            } else {
                doc.text[side] = self.doc.text[side].update(
                    &self.doc.roots[side],
                    &doc.roots[side],
                    &doc.lib,
                    &[],
                );
            }
        }
    }
    pub fn input_text(&mut self, raw: String, now: f64, standalone: bool) {
        self.dismiss();
        self.reset_view();
        let was_invalid = self.text().error.is_some();
        let mut d = self.doc.clone();
        let result = Text::parse(&raw, &d.lib, self.parameters(&d)).and_then(|(text, mut root)| {
            let expected = self.edit.as_ref().map_or(Shape, |e| d.lib[&e.key].output);
            let kind = self.kind(&root);
            if kind != expected {
                return Err((0, format!("Expected a {expected:?} here")));
            }
            fn retain(old: &Node, new: &mut Node) {
                if old.op == new.op {
                    new.origin.clone_from(&old.origin);
                    new.pipe = old.pipe;
                    for (a, b) in old.args.iter().zip(&mut new.args) {
                        retain(a, b)
                    }
                }
            }
            retain(self.root(), &mut root);
            *self.root_mut(&mut d) = root;
            d.text[self.side] = text;
            self.preview(&d).map_err(|e| (0, e))
        });
        let repaired = was_invalid && result.is_ok();
        match result {
            Ok(r) => self.show(r),
            Err(error) => {
                d = self.doc.clone();
                d.text[self.side] = Text {
                    raw,
                    error: Some(error),
                    ..default()
                };
            }
        }
        let old = std::mem::replace(&mut self.doc, d);
        if standalone || repaired || self.code.typing.is_none_or(|t| now - t > 0.72) {
            self.history.push(old)
        }
        self.code.typing = (!standalone && !repaired).then_some(now);
    }
    pub fn select_literal(&mut self, p: &[usize]) {
        self.code.select = self.text().spans.get(p).map(|s| s.token.clone());
        self.code.typing = None;
    }
    fn hit(&self, p: Pos2, touch: bool) -> Option<Path> {
        self.code
            .hits
            .iter()
            .filter(|(r, _)| r.distance_to_pos(p) <= if touch { 14. } else { 0.5 })
            .min_by(|(a, _), (b, _)| a.distance_to_pos(p).total_cmp(&b.distance_to_pos(p)))
            .map(|(_, p)| p.clone())
    }
    fn layout(&self, ui: &Ui, raw: &str, width: f32) -> std::sync::Arc<egui::Galley> {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;
        let mut tokens = vec![];
        let text = self.text();
        let active = if self.menus.is_empty() {
            self.kept.as_ref()
        } else {
            Some(&self.path)
        };
        let mark = active
            .and_then(|p| text.spans.get(p))
            .map(|s| s.all.clone());
        let mut bracket = vec![];
        if raw == text.raw {
            for (p, s) in &text.spans {
                let n = self.root().at(p);
                let link = self.doc.lib.get(&n.op).is_some_and(|s| s.body.is_some());
                let color = if n.literal() || n.param().is_some() {
                    GOLD
                } else if link {
                    LINK
                } else {
                    MINT
                };
                // Keep a live fault visible even when the affected copy vanishes
                // and the user is inspecting a different part of the drawing.
                let undefined = n.op == "Divide"
                    && !thumbs::evaluate(
                        &self.doc.lib,
                        &self.bound(n),
                        self.clock,
                        self.copy.max(0.),
                    )
                    .is_finite();
                tokens.push((s.token.clone(), color, link, undefined));
            }
            let mut opens = vec![];
            for (i, c) in raw.char_indices() {
                if c == '(' {
                    opens.push(i)
                }
                if c == ')'
                    && let Some(a) = opens.pop()
                    && bracket.is_empty()
                    && (a..=i + 1).contains(&self.code.caret)
                {
                    bracket = vec![a, i]
                }
            }
        }
        tokens.sort_by_key(|s| s.0.start);
        let folds = self
            .folded
            .iter()
            .filter_map(|p| text.spans.get(p))
            .map(|s| s.token.end..s.all.end)
            .collect::<Vec<_>>();
        let mut pos = 0;
        for (i, c) in raw.char_indices() {
            // Keep a character for each original cursor offset. Only the
            // layout collapses. Copy, paste and Undo use the real buffer.
            if raw == text.raw
                && let Some(span) = folds.iter().find(|r| r.contains(&i))
            {
                let first = i == span.start;
                let fmt = TextFormat {
                    font_id: egui::FontId::monospace(if first { 14. } else { 0.1 }),
                    color: QUIET,
                    ..default()
                };
                job.append(if first { "…" } else { "\u{200b}" }, 0., fmt);
                continue;
            }
            while pos < tokens.len() && i >= tokens[pos].0.end {
                pos += 1
            }
            let token = tokens.get(pos).filter(|s| s.0.contains(&i));
            let (mut color, link) = token.map_or((Color32::from_gray(188), false), |t| (t.1, t.2));
            if bracket.contains(&i) {
                color = Color32::WHITE
            }
            let bg = if bracket.contains(&i) {
                Color32::from_rgb(63, 86, 118)
            } else if mark.as_ref().is_some_and(|r| r.contains(&i)) {
                Color32::from_rgb(44, 57, 79)
            } else {
                Color32::TRANSPARENT
            };
            let mut fmt = TextFormat {
                font_id: egui::FontId::monospace(14.),
                line_height: Some(26.),
                color,
                background: bg,
                ..default()
            };
            if link {
                fmt.underline = egui::Stroke::new(1., LINK)
            }
            if token.is_some_and(|t| t.3) || text.error.as_ref().is_some_and(|(at, _)| *at == i) {
                fmt.underline = egui::Stroke::new(2., Color32::LIGHT_RED)
            }
            if let Some(last) = job.sections.last_mut()
                && last.format == fmt
            {
                job.text.push(c);
                last.byte_range.end += c.len_utf8();
            } else {
                job.append(&raw[i..i + c.len_utf8()], 0., fmt)
            }
        }
        ui.fonts_mut(|f| f.layout_job(job))
    }
    pub fn tree(&mut self, ui: &mut Ui, height: f32) {
        let id = ui.make_persistent_id(("code", self.side, self.edit.is_some()));
        let ctx = ui.ctx().clone();
        let (press, touch, now) = ui.input(|i| {
            (
                i.events.iter().find_map(|e| {
                    if let egui::Event::PointerButton {
                        pressed: true,
                        button: egui::PointerButton::Primary,
                        pos,
                        modifiers,
                    } = e
                    {
                        Some((*pos, modifiers.shift))
                    } else {
                        None
                    }
                }),
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Touch {
                            phase: egui::TouchPhase::Start,
                            ..
                        }
                    )
                }),
                i.time,
            )
        });
        // has_touch_screen stays true after a single touch, including
        // subsequent mouse presses on hybrid devices.
        if press.is_some() {
            self.code.touch = touch;
        }
        let touch = self.code.touch;
        if let Some((at, _)) = press
            && touch
            && self.code.viewport.is_some_and(|r| r.contains(at))
        {
            self.code.scroll_drag = Some((at, self.code.scroll))
        }
        if touch
            && let Some((at, y)) = self.code.scroll_drag
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            if !ui.input(|i| i.pointer.primary_down()) {
                self.code.scroll_drag = None
            } else if (pos.y - at.y).abs() > 4.
                && (pos.y - at.y).abs() > (pos.x - at.x).abs()
                && self.gesture.is_none()
            {
                self.code.scroll_to = Some((y + at.y - pos.y).max(0.))
            }
        }
        if let Some((at, false)) = press
            && let Some(p) = self.hit(at, touch)
            && self.text().error.is_none()
            && self.text().spans.contains_key(&p)
        {
            self.code.typing = None;
            if self.root().at(&p).literal() {
                if touch && self.path == p && matches!(self.menus.last(), Some(Menu::Options)) {
                    self.code.request_focus = true;
                }
                self.code.block = true;
                self.down(p, at);
                if ui.input(|i| i.pointer.primary_released()) {
                    self.gestures(&ctx)
                }
            }
        }
        let blocked = self.gesture.is_some() || self.code.block;
        if touch && blocked {
            ctx.memory_mut(|m| m.surrender_focus(id))
        }
        if !blocked && let Some(range) = self.code.select.take() {
            let mut state = TextEdit::load_state(&ctx, id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(range.start),
                CCursor::new(range.end),
            )));
            state.store(&ctx, id);
            if std::mem::take(&mut self.code.request_focus) || !touch {
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
        let focused = ctx.memory(|m| m.has_focus(id));
        if focused {
            let hint = self.hint(self.code.caret);
            if self.text().error.is_some()
                && hint.prefix > 0
                && !hint.items.is_empty()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab))
            {
                self.complete(&hint.items[0], now);
            } else {
                let caret = self
                    .text()
                    .raw
                    .char_indices()
                    .nth(self.code.caret)
                    .map_or(self.text().raw.len(), |(i, _)| i);
                let line = self.text().raw[..caret].rsplit('\n').next().unwrap();
                let indent =
                    line.len() - line.trim_start().len() + if line.ends_with('(') { 2 } else { 0 };
                ctx.input_mut(|i| {
                    for e in &mut i.events {
                        if let egui::Event::Key {
                            key: Key::Enter,
                            pressed: true,
                            ..
                        } = e
                        {
                            *e = egui::Event::Text(format!("\n{}", " ".repeat(indent.min(80))))
                        }
                    }
                });
            }
        }
        let mut raw = self.text().raw.clone();
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(height)
            .auto_shrink([false, false]);
        if let Some(y) = self.code.scroll_to.take() {
            scroll = scroll.vertical_scroll_offset(y)
        }
        let area = scroll.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.add_space(22.);
                let mut layouter =
                    |ui: &Ui, t: &dyn egui::TextBuffer, w: f32| self.layout(ui, t.as_str(), w);
                TextEdit::multiline(&mut raw)
                    .font(egui::FontId::monospace(14.))
                    .id(id)
                    .desired_width(ui.available_width())
                    .desired_rows(1)
                    .min_size(vec2(ui.available_width(), height - 5.))
                    .frame(false)
                    .margin(0)
                    .interactive(!blocked)
                    .lock_focus(true)
                    .layouter(&mut layouter)
                    .show(ui)
            })
            .inner
        });
        self.code.viewport = Some(area.inner_rect);
        self.code.scroll = area.state.offset.y;
        let out = area.inner;
        self.code.focused = out.response.has_focus();
        self.code.hits.clear();
        if let Some(c) = out.cursor_range {
            self.code.caret = c.primary.index
        }
        #[cfg(target_arch = "wasm32")]
        {
            let selected = out
                .cursor_range
                .filter(|c| !c.is_empty())
                .map(|c| {
                    let range = c.as_sorted_char_range();
                    raw.chars()
                        .skip(range.start)
                        .take(range.len())
                        .collect::<String>()
                })
                .unwrap_or_default();
            web_selection(&selected);
        }
        if out.response.changed() {
            self.input_text(
                raw,
                now,
                ui.input(|i| {
                    i.events
                        .iter()
                        .any(|e| matches!(e, egui::Event::Paste(_) | egui::Event::Cut))
                }),
            );
            return;
        }
        let mut hits = vec![];
        let mut fold = None;
        let mut bottom = f32::NEG_INFINITY;
        for (p, s) in &self.doc.text[self.side].spans {
            if self.folded.iter().any(|a| a != p && p.starts_with(a)) {
                continue;
            }
            let rect = |i| {
                out.galley
                    .pos_from_cursor(CCursor::new(i))
                    .translate(out.galley_pos.to_vec2())
            };
            let token = rect(s.token.start).union(rect(s.token.end));
            if self.scroll_target.as_ref() == Some(p) && !area.inner_rect.contains_rect(token) {
                self.code.scroll_to =
                    Some((self.code.scroll + token.center().y - area.inner_rect.center().y).max(0.))
            }
            let clipped = token.intersect(area.inner_rect);
            if clipped.is_positive() {
                hits.push((clipped, p.clone()));
                let grip = self.path == *p
                    && matches!(self.menus.last(), Some(Menu::Options))
                    && !self.destinations().is_empty();
                if token.center().y > bottom + 14.
                    && !grip
                    && self.text().raw[s.all.clone()].contains('\n')
                    && self.root().at(p).op != "Join"
                {
                    let folded = self.folded.contains(p);
                    let center = Pos2::new(area.inner_rect.left() + 10., token.center().y);
                    bottom = center.y;
                    let r =
                        Rect::from_center_size(center, vec2(20., 22.)).intersect(area.inner_rect);
                    if ui
                        .interact(r, id.with(p), egui::Sense::click())
                        .on_hover_text(if folded { "Unfold" } else { "Fold" })
                        .clicked()
                    {
                        fold = Some(p.clone())
                    }
                    let line = if folded {
                        [vec2(-2., -4.), vec2(2., 0.), vec2(-2., 4.)]
                    } else {
                        [vec2(-4., -2.), vec2(0., 2.), vec2(4., -2.)]
                    };
                    ui.painter_at(area.inner_rect).line(
                        line.map(|v| center + v).to_vec(),
                        egui::Stroke::new(1.5, QUIET),
                    );
                }
            }
        }
        if let Some(p) = fold {
            self.dismiss();
            if !self.folded.remove(&p) {
                self.folded.insert(p);
            }
        }
        self.scroll_target = None;
        self.code.hits = hits;
        if blocked {
            return;
        }
        self.grip(ui, area.inner_rect);
        if out.response.dragged() {
            self.dismiss();
        }
        if out.response.has_focus()
            && ui.input(|i| {
                [
                    Key::ArrowUp,
                    Key::ArrowDown,
                    Key::ArrowLeft,
                    Key::ArrowRight,
                    Key::Home,
                    Key::End,
                ]
                .iter()
                .any(|k| i.key_pressed(*k))
            })
        {
            self.code.typing = None;
            self.dismiss();
        }
        if out.response.clicked() && !ui.input(|i| i.modifiers.shift) {
            if let Some(p) = out
                .response
                .interact_pointer_pos()
                .and_then(|p| self.hit(p, touch))
            {
                if !self.root().at(&p).literal() {
                    let second = self.path == p && !self.menus.is_empty();
                    self.select(p);
                    if touch && !second {
                        out.response.surrender_focus();
                        ui.output_mut(|o| {
                            o.ime = None;
                            o.mutable_text_under_cursor = false;
                        })
                    }
                }
            } else {
                self.dismiss()
            }
        }
        if ui.input(|i| {
            i.key_pressed(Key::F6) || (i.modifiers.command && i.key_pressed(Key::Period))
        }) && let Some((p, _)) = self
            .text()
            .spans
            .iter()
            .filter(|(_, s)| s.all.contains(&self.code.caret))
            .max_by_key(|(p, _)| p.len())
        {
            let path = p.clone();
            self.folded.retain(|a| !path.starts_with(a));
            self.select(path)
        }
    }
}
