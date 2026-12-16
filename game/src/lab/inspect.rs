use super::*;
use thumbs::evaluate;

#[derive(Default)]
pub struct Trace {
    pub label: String,
    pub result: String,
    points: Vec<f32>,
    count: usize,
}
fn decimal(n: f32, places: usize) -> String {
    if !n.is_finite() {
        return "undefined".into();
    }
    let s = format!("{n:.places$}");
    if !s.contains('.') {
        return s;
    }
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
fn fast(lib: &Library, n: &Node, t: f32, index: f32) -> bool {
    if let Some(body) = lib.get(&n.op).and_then(|s| s.body.as_ref()) {
        return fast(lib, &body.bind(&n.args), t, index);
    }
    if matches!(n.op.as_str(), "Sine" | "Cosine" | "Wave") {
        let a = |t| evaluate(lib, n.args.first().unwrap(), t, index);
        if n.op == "Wave" && evaluate(lib, &n.args[2], t, index).abs() > 25. {
            return true;
        }
        if (a(t + 0.001) - a(t)).abs() > 0.025 {
            return true;
        }
    }
    n.args.iter().any(|a| fast(lib, a, t, index))
}
impl Lab {
    pub(super) fn bound(&self, n: &Node) -> Node {
        if let Some(e) = &self.edit {
            n.bind(&self.doc.roots[self.side].at(&e.path).args)
        } else {
            n.clone()
        }
    }
    pub fn trace(&self) -> Trace {
        let mut path = self.path.as_slice();
        let mut tr = Trace::default();
        if self.kind(self.selected()) != Number {
            return tr;
        }
        let lib = &self.doc.lib;
        let index = self.copy.max(0.);
        let at = |n: &Node, t| evaluate(lib, n, t, index);
        tr.result = decimal(at(&self.bound(self.selected()), self.clock), 4);
        while let Some((_, parent)) = path.split_last() {
            if self.kind(self.root().at(parent)) == Shape {
                break;
            }
            path = parent
        }
        let n = self.bound(self.root().at(path));
        let slot = self.slot(path);
        let owner = path
            .split_last()
            .map_or_else(|| "Result".into(), |(_, p)| self.label(self.root().at(p)));
        let v = at(&n, self.clock);
        tr.label = format!(
            "{} · {} {} {}",
            owner,
            slot.name,
            decimal(v, 4),
            slot.range.unit
        );
        fn indexed(lib: &Library, n: &Node) -> bool {
            n.op == "Index"
                || n.args.iter().any(|a| indexed(lib, a))
                || lib
                    .get(&n.op)
                    .and_then(|s| s.body.as_ref())
                    .is_some_and(|b| indexed(lib, b))
        }
        if indexed(lib, &n) {
            for i in (0..path.len()).rev() {
                let parent = self.root().at(&path[..i]);
                if matches!(parent.op.as_str(), "Repeat" | "Fan") && path[i] > 0 {
                    tr.count = at(&self.bound(&parent.args[0]), self.clock)
                        .round()
                        .clamp(1., 24.) as usize;
                    break;
                }
            }
        }
        if fast(lib, &n, self.clock, index) {
            tr.label.push_str(" · Fast motion");
            return tr;
        }
        let values = (0..=160)
            .map(|i| at(&n, self.clock + i as f32 / 80.))
            .collect::<Vec<_>>();
        if values.iter().any(|y| !y.is_finite()) {
            tr.label.push_str(" · undefined interval");
            return tr;
        }
        let lo = values.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if hi > lo {
            let mut digits = 2;
            while digits < 8 && decimal(lo, digits) == decimal(hi, digits) {
                digits += 1
            }
            tr.label.push_str(&format!(
                " · ≈ {}…{} in 2s",
                decimal(lo, digits),
                decimal(hi, digits)
            ));
            tr.points = values.iter().map(|y| (*y - lo) / (hi - lo)).collect();
        }
        tr
    }
    pub fn show_trace(&mut self, ui: &mut Ui, tr: Trace) {
        if tr.label.is_empty() {
            return;
        }
        ui.label(RichText::new(tr.label).color(GOLD).size(12.));
        ui.horizontal(|ui| {
            if !tr.points.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(102., 26.), egui::Sense::hover());
                let points = tr
                    .points
                    .iter()
                    .enumerate()
                    .map(|(i, y)| r.left_bottom() + vec2(i as f32 * 0.625, -24. * y))
                    .collect();
                ui.painter().line(points, egui::Stroke::new(1.3, MINT));
            }
            if tr.count > 0 {
                let i = self.copy.max(0.) as usize % tr.count;
                self.copy = i as f32;
                if ui.small_button("‹").clicked() {
                    self.copy = ((i + tr.count - 1) % tr.count) as f32
                }
                ui.label(format!("i = {i}"));
                if ui.small_button("›").clicked() {
                    self.copy = ((i + 1) % tr.count) as f32
                }
            }
        });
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
