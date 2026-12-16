//! Small schematic swatches. The full trial always runs the real shader.
//! Cache local geometry only for visible buttons, never a GPU pipeline per recipe.
use super::*;
use egui::{Pos2, Shape as Paint, Stroke, emath::Rot2};
use std::f32::consts::TAU;

type Swatch = (Vec<(String, u64)>, Vec<Paint>);
#[derive(Default)]
pub struct Cache(BTreeMap<String, Swatch>);

fn dependencies(lib: &Library, key: &str, out: &mut BTreeMap<String, u64>) {
    let Some(s) = lib.get(key) else { return };
    if out.insert(key.into(), s.revision).is_some() {
        return;
    }
    for node in s.inputs.iter().map(|i| &i.sample).chain(&s.body) {
        node.walk(&mut vec![], &mut |_, n| dependencies(lib, &n.op, out));
    }
}

fn scalar(lib: &Library, n: &Node, t: f32) -> f32 {
    let v = evaluate(lib, n, t, 0.);
    if v.is_finite() { v } else { 0. }
}
pub fn evaluate(lib: &Library, n: &Node, t: f32, index: f32) -> f32 {
    if n.literal() {
        return n.value;
    }
    if let Some(body) = &lib[&n.op].body {
        return evaluate(lib, &body.bind(&n.args), t, index);
    }
    let a = |i: usize| evaluate(lib, &n.args[i], t, index);
    match n.op.as_str() {
        "Plus" => a(0) + a(1),
        "Negate" => -a(0),
        "Index" => index,
        "Divide" => {
            if a(1).abs() <= 0.000001 {
                f32::NAN
            } else {
                a(0) / a(1)
            }
        }
        "Minus" => a(0) - a(1),
        "Times" => a(0) * a(1),
        "Wave" => a(0) + a(1) * (t * a(2)).sin(),
        "Time" => t,
        "Sine" => a(0).sin(),
        "Cosine" => a(0).cos(),
        _ => 0.,
    }
}
#[derive(Clone, Copy)]
struct Pen {
    p: Pos2,
    r: f32,
    s: f32,
    c: Color32,
}
impl Pen {
    fn trace(self, lib: &Library, n: &Node, out: &mut Vec<Paint>, budget: &mut usize) {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let spec = &lib[&n.op];
        if let Some(body) = &spec.body {
            return self.trace(lib, &body.bind(&n.args), out, budget);
        }
        let a = |i: usize| scalar(lib, &n.args[i], 0.8);
        let point = |x: f32, y: f32| self.p + Rot2::from_angle(-self.r) * vec2(x, -y) * self.s;
        let mut next = self;
        match n.op.as_str() {
            "Join" | "Cut" | "Blend" => {
                for (i, node) in n.args.iter().enumerate() {
                    if n.op == "Cut" && i == 1 {
                        next.c = INK;
                    }
                    if i < 2 || n.op == "Join" {
                        next.trace(lib, node, out, budget)
                    }
                }
                return;
            }
            "Repeat" | "Fan" => {
                let count = a(0).round().clamp(1., 24.) as usize;
                for i in 0..count {
                    if n.op == "Repeat" {
                        next.r = self.r + TAU * (i as f32) / (count as f32);
                    } else {
                        next.p = point((i as f32 - (count - 1) as f32 / 2.) * a(1), 0.)
                    }
                    next.trace(lib, n.args.last().unwrap(), out, budget);
                }
                return;
            }
            "Move" => next.p = point(a(0), a(1)),
            "Scale" => next.s *= a(0),
            "Spin" | "Turn" => next.r += a(0).to_radians(),
            "Gold" => next.c = GOLD,
            "Mint" => next.c = MINT,
            "Rose" => next.c = Color32::from_rgb(255, 70, 134),
            "Coral" => next.c = Color32::from_rgb(255, 128, 98),
            "Color" => next.c = Color32::from_rgb(90, 230, 217),
            "White" => next.c = Color32::WHITE,
            "Glow" | "Pearl" | "Fire" | "Finish" => {
                out.push(Paint::circle_filled(self.p, 8., MINT.gamma_multiply(0.25)));
                next.c = MINT
            }
            "Disc" | "Ring" | "Eye" => {
                let radius = (a(0) * self.s).clamp(1., 15.);
                out.push(if n.op == "Ring" {
                    Paint::circle_stroke(self.p, radius, Stroke::new(1.4, self.c))
                } else {
                    Paint::circle_filled(self.p, radius, self.c)
                });
                if n.op == "Eye" {
                    out.push(Paint::circle_filled(self.p, radius * 0.55, INK));
                }
                return;
            }
            "Tile" | "Diamond" | "Oval" | "Thread" | "Fin" => {
                let (x, y) = (a(0) * 0.5, a(1) * 0.5);
                let pts = match n.op.as_str() {
                    "Tile" => vec![point(-x, -y), point(x, -y), point(x, y), point(-x, y)],
                    "Oval" => (0..16)
                        .map(|i| {
                            let v = TAU * i as f32 / 16.;
                            point(x * v.cos(), y * v.sin())
                        })
                        .collect(),
                    "Diamond" => vec![point(-x, 0.), point(0., y), point(x, 0.), point(0., -y)],
                    _ => vec![point(0., -y), point(0., y), point(2. * x, 0.)],
                };
                out.push(Paint::convex_polygon(pts, self.c, Stroke::NONE));
                return;
            }
            _ => {}
        }
        if let Some(i) = spec.slots(Shape).first() {
            next.trace(lib, &n.args[*i], out, budget);
        }
    }
}

/// Draw the selected branch with its actual inputs, independently of
/// the catalogue cache (which only describes each function's defaults).
pub fn isolated(ui: &Ui, rect: egui::Rect, node: &Node, lib: &Library) {
    let mut shapes = vec![];
    Pen {
        p: rect.center(),
        r: 0.,
        s: 0.11,
        c: Color32::from_rgb(148, 205, 252),
    }
    .trace(lib, node, &mut shapes, &mut 100);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4., INK);
    painter.extend(shapes);
}

impl Cache {
    pub fn draw(&mut self, ui: &Ui, rect: egui::Rect, key: &str, lib: &Library) {
        let mut versions = BTreeMap::new();
        dependencies(lib, key, &mut versions);
        let versions: Vec<_> = versions.into_iter().collect();
        let entry = self.0.entry(key.into()).or_default();
        if entry.0 != versions {
            let spec = &lib[key];
            let mut node = spec.call(key);
            let mut out = vec![];
            if spec.output == Number {
                let values: Vec<_> = (0..23)
                    .map(|i| {
                        let t = i as f32 * 0.25;
                        if let Some(x) = node.args.first_mut() {
                            *x = Node::number(t);
                        }
                        scalar(lib, &node, t).clamp(-1000., 1000.)
                    })
                    .collect();
                let lo = values.iter().copied().fold(f32::INFINITY, f32::min);
                let hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                let points = values
                    .iter()
                    .enumerate()
                    .map(|(i, y)| {
                        egui::pos2(i as f32 - 11., 7. - 14. * (y - lo) / (hi - lo).max(0.01))
                    })
                    .collect();
                out.push(Paint::line(points, Stroke::new(1.5, GOLD)));
            } else {
                if matches!(spec.group, "Materials" | "Motion") && key != "Repeat" && key != "Fan" {
                    let i = spec.slots(Shape)[0];
                    node.args[i] = recipe("Move(12,0,Tile(128,54))");
                }
                Pen {
                    p: Pos2::ZERO,
                    r: 0.,
                    s: 0.11,
                    c: Color32::from_rgb(148, 205, 252),
                }
                .trace(lib, &node, &mut out, &mut 100);
            }
            *entry = (versions, out);
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4., INK);
        for mut shape in entry.1.clone() {
            shape.translate(rect.center().to_vec2());
            painter.add(shape);
        }
    }
}
