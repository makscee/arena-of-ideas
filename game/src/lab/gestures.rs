use super::*;
use egui::{Event, Key, Pos2};

pub struct Gesture {
    at: Pos2,
    path: Path,
    range: Range,
    start: f32,
    before: Doc,
    pub(super) captured: bool,
    slot: Option<usize>,
}
impl Lab {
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
        self.gesture = Some(Gesture {
            at,
            start: self.root().at(&path).value,
            range: self.slot(&path).range,
            slot: self.number_slot(&path),
            before: self.doc.clone(),
            path,
            captured: false,
        });
    }
    pub fn set_number(&mut self, path: &[usize], n: f32, slot: Option<usize>) {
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
        } else {
            let mut doc = self.doc.clone();
            self.root_mut(&mut doc).at_mut(path).value = n;
            if let Ok(rendered) = self.preview(&doc) {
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
            self.kept = Some(self.path.clone());
            self.status = "Value changed".into();
        }
    }
    pub fn gestures(&mut self, ctx: &egui::Context) {
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        let Some(mut g) = self.gesture.take() else {
            if esc {
                if !self.menus.is_empty() {
                    self.clear_menu()
                } else {
                    self.cancel_edit()
                }
            } else if !ctx.wants_keyboard_input()
                && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z))
            {
                self.travel(ctx.input(|i| i.modifiers.shift));
            }
            return;
        };
        let (pos, down, released, shift, cancel) = ctx.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.modifiers.shift,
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
            self.set_number(&g.path, g.start, g.slot);
            self.clear_menu();
            return;
        }
        let pos = pos.unwrap();
        let delta = pos - g.at;
        if !g.captured {
            // Events can be coalesced into one game frame, including an
            // entire out-and-back drag. Latch direction at the first crossing.
            let crossing = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        Event::PointerMoved(p) => Some(*p - g.at),
                        _ => None,
                    })
                    .chain([delta])
                    .find(|d| d.length() >= 4.)
            });
            if let Some(d) = crossing {
                if d.y.abs() > d.x.abs() {
                    return;
                }
                g.captured = true;
                self.path = g.path.clone();
                self.emphasize();
            }
        }
        if g.captured {
            let revert = delta.y.abs() >= 64.;
            let n = if revert {
                g.start
            } else {
                g.range
                    .step(g.start, delta.x / if shift { 60. } else { 10. })
            };
            self.set_number(&g.path, n, g.slot);
            if released {
                if n != g.start {
                    self.history.push(g.before);
                    self.kept = Some(g.path)
                }
                self.focus = 0.;
                return;
            }
            let painter =
                ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, "scrub".into()));
            let label = if revert {
                "Cancel".to_string()
            } else {
                format!("{n} {}", g.range.unit)
            };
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
            self.select(g.path);
            return;
        }
        self.gesture = Some(g);
    }
}
