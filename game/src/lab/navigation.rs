use super::*;
use egui::{Pos2, Rect};
use syntax::alias;

#[derive(Default)]
pub struct Hint {
    pub label: String,
    pub items: Vec<String>,
    pub prefix: usize,
}
impl Lab {
    pub fn hint(&self, caret: usize) -> Hint {
        let raw = &self.text().raw;
        let before = &raw[..raw.char_indices().nth(caret).map_or(raw.len(), |(i, _)| i)];
        let word = |s: &str| {
            s.rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or("")
                .to_string()
        };
        let prefix = word(before);
        let mut stack = vec![];
        for (i, c) in before.char_indices() {
            match c {
                '(' => stack.push((word(before[..i].trim_end()), 0usize)),
                ',' => {
                    if let Some((_, n)) = stack.last_mut() {
                        *n += 1
                    }
                }
                ')' => {
                    stack.pop();
                }
                _ => {}
            }
        }
        let mut kind = self
            .edit
            .as_ref()
            .map_or(Shape, |e| self.doc.lib[&e.key].output);
        let mut label = String::new();
        if let Some((name, index)) = stack.last()
            && let Some(s) = self.doc.lib.values().find(|s| s.name == alias(name))
            && let Some(slot) = s.inputs.get(if name == "Join" { 0 } else { *index })
        {
            kind = slot.kind;
            label = format!(
                "{} · {} [{:?}] {}",
                s.name, slot.name, kind, slot.range.unit
            );
        }
        let mut items = self
            .doc
            .lib
            .values()
            .filter(|s| !s.hidden && s.output == kind)
            .map(|s| syntax::symbol(&s.name))
            .filter(|n| n.to_lowercase().starts_with(&prefix.to_lowercase()))
            .map(str::to_string)
            .collect::<Vec<_>>();
        items.sort();
        items.truncate(4);
        Hint {
            label,
            items,
            prefix: prefix.len(),
        }
    }
    pub fn complete(&mut self, word: &str, now: f64) {
        let Some(s) = self.doc.lib.values().find(|s| s.name == alias(word)) else {
            return;
        };
        let key = self
            .doc
            .lib
            .iter()
            .find(|(_, spec)| spec.name == s.name)
            .unwrap()
            .0;
        let call = syntax::print(
            &s.call(key),
            &self.doc.lib,
            self.parameters(&self.doc),
            0,
            100,
        );
        let mut raw = self.text().raw.clone();
        let end = raw
            .char_indices()
            .nth(self.code.caret)
            .map_or(raw.len(), |(i, _)| i);
        let prefix = self.hint(self.code.caret).prefix;
        let new = self.code.caret.saturating_sub(prefix) + call.len();
        raw.replace_range(end - prefix..end, &call);
        self.input_text(raw, now, true);
        self.code.select = Some(new..new)
    }
    pub fn reorder(&mut self, at: usize) {
        let Some((&idx, parent)) = self.path.split_last() else {
            return;
        };
        if self.root().at(parent).op != "Join" || at == idx || at == idx + 1 {
            return;
        }
        let mut doc = self.doc.clone();
        let args = &mut self.root_mut(&mut doc).at_mut(parent).args;
        let dest = at - usize::from(at > idx);
        let mut pieces = (0..args.len())
            .map(|i| {
                let span = &self.text().spans[&child(parent, i)];
                self.text().raw[span.all.clone()].to_owned()
            })
            .collect::<Vec<_>>();
        let part = args.remove(idx);
        args.insert(dest, part);
        let item = pieces.remove(idx);
        pieces.insert(dest, item);
        let mut raw = self.text().raw.clone();
        for (i, piece) in pieces.iter().enumerate().rev() {
            raw.replace_range(self.text().spans[&child(parent, i)].all.clone(), piece);
        }
        if let Ok((text, _)) = syntax::Text::parse(&raw, &doc.lib, self.parameters(&doc)) {
            doc.text[self.side] = text;
            self.commit(doc, child(parent, dest), "Reordered");
        }
    }
    pub fn destinations(&self) -> Vec<(usize, String)> {
        let Some((&idx, parent)) = self.path.split_last() else {
            return vec![];
        };
        let node = self.root().at(parent);
        if node.op != "Join" {
            return vec![];
        }
        let name = |i: usize| {
            let op = &node.args[i].op;
            let name = self.label(&node.args[i]);
            if node.args.iter().filter(|a| &a.op == op).count() > 1 {
                format!(
                    "{} {}",
                    name,
                    node.args[..=i].iter().filter(|a| &a.op == op).count()
                )
            } else {
                name
            }
        };
        (0..=node.args.len())
            .filter(|&i| i != idx && i != idx + 1)
            .map(|i| {
                (
                    i,
                    if i == node.args.len() {
                        format!("After {}", name(i - 1))
                    } else {
                        format!("Before {}", name(i))
                    },
                )
            })
            .collect()
    }
    pub fn grip(&mut self, ui: &mut Ui, area: Rect) {
        if !matches!(self.menus.last(), Some(Menu::Options)) {
            return;
        }
        let choices = self.destinations();
        if choices.is_empty() {
            return;
        }
        let parent = &self.path[..self.path.len() - 1];
        let hit = |i| {
            self.code
                .hits
                .iter()
                .find(|(_, p)| *p == child(parent, i))
                .map(|(r, _)| *r)
        };
        let idx = *self.path.last().unwrap();
        let Some(rect) = hit(idx) else { return };
        let r = Rect::from_center_size(
            Pos2::new(area.left() + 10., rect.center().y),
            vec2(21., 24.),
        );
        let res = ui
            .interact(r, ui.id().with("handle"), egui::Sense::click_and_drag())
            .on_hover_text("Reorder call");
        ui.painter().rect_filled(r, 4., SURFACE);
        for x in [-2., 2.] {
            for y in [-5., 0., 5.] {
                ui.painter()
                    .circle_filled(r.center() + vec2(x, y), 1.3, QUIET);
            }
        }
        if res.clicked() {
            self.menus.push(Menu::Reorder);
            return;
        }
        if !(res.dragged() || res.drag_stopped()) {
            return;
        }
        let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let mut target = None;
        let mut nearest = 14.;
        let mut last = -100.;
        for (i, name) in choices {
            let last_child = i == self.root().at(parent).args.len();
            let Some(token) = hit(i - usize::from(last_child)) else {
                continue;
            };
            let y = if last_child {
                token.bottom()
            } else {
                token.top()
            };
            let y = if y - last < 10. { last + 14. } else { y };
            last = y;
            let d = (pos.y - y).abs();
            let near = d < nearest && area.expand2(vec2(32., 5.)).contains(pos);
            if near {
                target = Some(i);
                nearest = d
            }
            let color = if near { GOLD } else { MINT };
            ui.painter()
                .hline(area.x_range(), y, egui::Stroke::new(1.5, color));
            let label = ui
                .painter()
                .layout_no_wrap(name, egui::FontId::proportional(12.), color);
            let at = Pos2::new(area.right() - label.size().x - 6., y - label.size().y * 0.5);
            ui.painter()
                .rect_filled(Rect::from_min_size(at, label.size()).expand(2.), 3., INK);
            ui.painter().galley(at, label, color);
        }
        if res.drag_stopped() {
            if let Some(i) = target {
                self.reorder(i)
            }
        } else if pos.y < area.top() + 12. || pos.y > area.bottom() - 12. {
            self.code.scroll_to =
                Some((self.code.scroll + if pos.y < area.center().y { -4. } else { 4. }).max(0.));
        }
    }
}

impl Lab {
    pub fn format_source(&mut self, width: usize) {
        if self.text().error.is_some() {
            return;
        }
        self.dismiss();
        let text = self.text();
        let nearest = text.spans.iter().min_by_key(|(_, s)| {
            s.token
                .start
                .abs_diff(self.code.caret)
                .min(s.token.end.abs_diff(self.code.caret))
        });
        let position =
            nearest.map(|(p, s)| (p.clone(), self.code.caret.saturating_sub(s.token.start)));
        fn render(t: &syntax::Text, n: &Node, p: &mut Path, depth: usize, width: usize) -> String {
            let s = &t.spans[p];
            let op = &t.raw[s.token.clone()];
            let mut args = vec![];
            for (i, a) in n.args.iter().enumerate() {
                p.push(i);
                args.push(render(t, a, p, depth + 1, width));
                p.pop();
            }
            let prefix = &t.raw[s.all.start..s.token.start];
            let infix = matches!(op, "+" | "-" | "*" | "/") && args.len() == 2;
            let mut result = if infix {
                let [a, b] = [&args[0], &args[1]];
                let gap = if a.len() + b.len() + 3 + depth * 2 > width {
                    format!("\n{}", "  ".repeat(depth + 1))
                } else {
                    " ".into()
                };
                format!("{a} {op}{gap}{b}")
            } else if op == "-" && args.len() == 1 {
                format!("-{}", args[0])
            } else if n.literal() || n.param().is_some() || matches!(op, "t" | "i") {
                op.to_owned()
            } else {
                syntax::call_text(op, &args, depth, width)
            };
            let extra = if infix {
                let a = &t.spans[&child(p, 0)];
                &t.raw[s.all.start..a.all.start]
            } else {
                prefix
            };
            for _ in extra.matches('(') {
                result = format!("({result})")
            }
            result
        }
        let raw = render(text, self.root(), &mut vec![], 0, width);
        if raw == text.raw {
            return;
        }
        if let Ok((formatted, _)) =
            syntax::Text::parse(&raw, &self.doc.lib, self.parameters(&self.doc))
        {
            let mut d = self.doc.clone();
            if let Some((p, offset)) = position
                && let Some(s) = formatted.spans.get(&p)
            {
                let at = (s.token.start + offset).min(s.token.end);
                self.code.select = Some(at..at);
            }
            d.text[self.side] = formatted;
            self.commit(d, vec![], "Formatted");
        }
    }
    pub fn guide(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        if let Some((_, why)) = &self.text().error {
            if self.code.typing.is_none_or(|t| now - t > 0.22) {
                ui.add(
                    egui::Label::new(RichText::new(why).color(Color32::LIGHT_RED).size(12.))
                        .truncate(),
                );
            }
        } else if !self.error.is_empty() {
            ui.colored_label(GOLD, &self.error);
        } else if !self.code.focused {
            ui.label(
                RichText::new(if self.status.is_empty() {
                    "Tap a name · drag a number · type or paste code"
                } else {
                    &self.status
                })
                .color(QUIET)
                .size(12.),
            );
            ui.horizontal(|ui| {
                ui.colored_label(MINT, "Primitive");
                ui.label(RichText::new("Composed").color(LINK).underline());
                ui.colored_label(GOLD, "Number");
            });
            return;
        }
        let hint = self.hint(self.code.caret);
        ui.small(if hint.label.is_empty() {
            "Shape · F6 for actions"
        } else {
            &hint.label
        });
        if self.code.touch && self.text().error.is_none() {
            // Keep the result beside the signature while a soft keyboard
            // leaves little room for the full inspector.
            if let Some((path, _)) = self
                .text()
                .spans
                .iter()
                .filter(|(_, s)| s.all.contains(&self.code.caret))
                .max_by_key(|(p, _)| p.len())
            {
                let n = self.root().at(path);
                if self.kind(n) == Number {
                    let value = thumbs::evaluate(
                        &self.doc.lib,
                        &self.bound(n),
                        self.clock,
                        self.copy.max(0.),
                    );
                    let value = if value.is_finite() {
                        format!("{value:.4}")
                    } else {
                        "undefined".into()
                    };
                    ui.colored_label(GOLD, format!("= {value} {}", self.slot(path).range.unit));
                } else if let Some(s) = self.doc.lib.get(&n.op) {
                    ui.add(egui::Label::new(s.signature()).truncate());
                }
            }
        }
        if self.text().error.is_some() {
            ui.horizontal(|ui| {
                for word in &hint.items {
                    if ui.small_button(word).clicked() {
                        self.complete(word, now);
                        break;
                    }
                }
            });
        }
    }
}
