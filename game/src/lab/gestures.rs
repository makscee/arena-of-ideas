use super::*;
use egui::{Event, Key, Pos2};

pub struct Gesture {
    at: Pos2,
    path: Path,
    range: Range,
    start: f32,
    dx: f32,
    steps: f32,
    fine: bool,
    before: Doc,
    pub(super) captured: bool,
    scrolling: bool,
    slot: Option<usize>,
}
impl Lab {
    pub fn number_range(&self, p: &[usize]) -> Range {
        let mut r = self.slot(p).range;
        if r.max != 24.
            && let Some(s) = self.text().spans.get(p)
        {
            let t = &self.text().raw[s.token.clone()];
            if let Some((_, frac)) = t.split_once('.') {
                r.step = 10f32.powi(-(frac.len().min(7) as i32));
            }
            if let Some((ref at, step)) = self.code.precision
                && at == p
            {
                r.step = step;
            }
        }
        r
    }
    pub fn tune(&mut self, path: &[usize]) {
        if self.code.precision.as_ref().is_none_or(|(p, _)| p != path) {
            self.code.precision = None;
            self.code.fine = false;
            self.code.precision = Some((path.to_owned(), self.number_range(path).step));
        }
    }
    fn number_slot(&self, path: &[usize]) -> Option<usize> {
        let mut visible = self
            .edit
            .as_ref()
            .map(|e| e.path.clone())
            .unwrap_or_default();
        visible.extend(path);
        self.bindings.numbers.get(&(self.side, visible)).copied()
    }
    pub fn down(&mut self, path: Path, at: Pos2) {
        self.clear_menu();
        self.path = path.clone();
        self.kept = None;
        self.tune(&path);
        self.gesture = Some(Gesture {
            at,
            dx: 0.,
            steps: 0.,
            fine: false,
            start: self.root().at(&path).value,
            range: self.number_range(&path),
            slot: self.number_slot(&path),
            before: self.doc.clone(),
            path,
            captured: false,
            scrolling: false,
        });
    }
    pub fn set_number(&mut self, path: &[usize], n: f32, slot: Option<usize>) {
        let original = self.root().clone();
        if let Some(i) = slot {
            if let Some(e) = &self.edit {
                self.doc
                    .lib
                    .get_mut(&e.key)
                    .unwrap()
                    .body
                    .as_mut()
                    .unwrap()
                    .at_mut(path)
                    .value = n;
            } else {
                self.doc.roots[self.side].at_mut(path).value = n;
            }
            self.program.values[i] = n;
            self.doc.text[self.side] = self.text().update(
                &original,
                self.root(),
                &self.doc.lib,
                self.parameters(&self.doc),
            );
        } else {
            let mut doc = self.doc.clone();
            self.root_mut(&mut doc).at_mut(path).value = n;
            if let Ok(rendered) = self.preview(&doc) {
                self.sync_text(&mut doc);
                self.doc = doc;
                self.show(rendered);
            }
        }
    }
    pub fn step(&mut self, n: f32) {
        if n != self.selected().value {
            let before = self.doc.clone();
            let slot = self.number_slot(&self.path);
            self.set_number(&self.path.clone(), n, slot);
            self.history.push(before);
            self.select_literal(&self.path.clone());
            self.kept = Some(self.path.clone());
            self.status = "Value changed".into();
        }
    }
    pub fn gestures(&mut self, ctx: &egui::Context) {
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        let Some(mut g) = self.gesture.take() else {
            if esc {
                self.finish_replace(true);
                if !self.menus.is_empty() {
                    self.clear_menu();
                    self.code.request_focus = true;
                    let c = self.code.caret;
                    self.code.select = Some(c..c);
                } else {
                    self.cancel_edit()
                }
            } else if ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::Z)
            }) {
                self.travel(true)
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Z)) {
                self.travel(false);
            }
            return;
        };
        let (pos, down, released, alt, cancel) = ctx.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.modifiers.alt,
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::WindowFocused(false)
                            | Event::Touch {
                                phase: egui::TouchPhase::Cancel,
                                ..
                            }
                    )
                }),
            )
        });
        if esc || cancel || pos.is_none() || (!down && !released) {
            self.doc = g.before;
            self.show(self.preview(&self.doc).unwrap());
            self.clear_menu();
            return;
        }
        let pos = pos.unwrap();
        let delta = pos - g.at;
        // A mouse press on a literal owns the drag even if the first
        // motion is mostly vertical. Touch can instead latch scrolling.
        // Look at each sample, including an out-and-back in one frame.
        if !g.captured && !g.scrolling {
            let touch = self.code.touch;
            ctx.input(|i| {
                for d in i
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        Event::PointerMoved(p) => Some(*p - g.at),
                        _ => None,
                    })
                    .chain([delta])
                {
                    if touch && d.y.abs() >= 4. && d.y.abs() > d.x.abs() {
                        g.scrolling = true;
                        break;
                    }
                    if d.x.abs() >= 4. {
                        g.captured = true;
                        break;
                    }
                }
            });
        }
        if g.scrolling {
            if let Some((_, start)) = self.code.scroll_drag {
                self.code.scroll_to = Some((start - delta.y).max(0.));
            }
            if !released {
                self.gesture = Some(g);
            }
            return;
        }
        if g.captured {
            let fine = (alt || self.code.fine) && g.range.max != 24.;
            let speed = if g.range.max == 24. { 10. } else { 7. };
            if g.fine != fine {
                g.start = self.root().at(&g.path).value;
                g.steps = 0.;
                g.fine = fine;
            }
            g.steps += (delta.x - g.dx) / speed;
            g.dx = delta.x;
            let mut r = g.range;
            if fine {
                r.step *= 0.1
            }
            let n = r.step(g.start, g.steps);
            let original = self.root_in(&g.before).at(&g.path).value;
            if n == original {
                self.doc = g.before.clone();
                self.show(self.preview(&self.doc).unwrap());
            } else if self.root().at(&g.path).value != n {
                self.set_number(&g.path, n, g.slot)
            }
            if released {
                if n != original {
                    self.history.push(g.before);
                    self.select_literal(&g.path);
                    self.kept = Some(g.path)
                }
                self.focus = 0.;
                return;
            }
            let painter =
                ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, "scrub".into()));
            let label = format!("{n} {}", g.range.unit);
            let center = egui::pos2(
                pos.x.clamp(48., ctx.content_rect().width().max(96.) - 48.),
                (pos.y - 37.).max(20.),
            );
            painter.rect_filled(
                egui::Rect::from_center_size(center, vec2(95., 33.)),
                8.,
                Color32::from_rgb(50, 58, 71),
            );
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::monospace(15.),
                GOLD,
            );
        } else if released {
            if delta.length() >= 4. {
                return;
            }
            self.select_literal(&g.path);
            self.select(g.path);
            return;
        }
        self.gesture = Some(g);
    }
}
