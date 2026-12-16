//! Locate editable calls in source. Ranges always point back to the original
//! number or call, so there is no second set of slider values to keep in sync.
use super::*;

#[derive(Clone, Debug)]
struct Call {
    field: usize,
    name: String,
    span: Range<usize>,
    args: Vec<Range<usize>>,
}

fn calls_in(field: usize, source: &str, start: usize) -> Vec<Call> {
    let words = tokens(source);
    let mut calls = vec![];
    let mut stack = vec![];
    for (i, word) in words.iter().enumerate() {
        match word.text.as_str() {
            "(" => stack.push((i, vec![i + 1])),
            "," => {
                if let Some((_, args)) = stack.last_mut() {
                    args.push(i + 1);
                }
            }
            ")" => {
                let Some((open, mut args)) = stack.pop() else {
                    continue;
                };
                if open == 0 || !expression::identifier(&words[open - 1].text) {
                    continue;
                }
                let name = &words[open - 1];
                args.push(i + 1);
                let args = args
                    .windows(2)
                    .filter(|w| w[0] + 1 < w[1])
                    .map(|w| start + words[w[0]].span.start..start + words[w[1] - 2].span.end)
                    .collect();
                calls.push(Call {
                    field,
                    name: name.text.clone(),
                    args,
                    span: start + name.span.start..start + word.span.end,
                });
            }
            _ => {}
        }
    }
    calls.sort_by_key(|c| c.span.start);
    calls
}

impl Document {
    pub(super) fn definition(&self, name: &str) -> Option<Range<usize>> {
        let mut start = 0;
        for line in self.library.split('\n') {
            if let Some((head, _)) = line.split_once('=')
                && head.split_once('(').is_some_and(|(k, _)| k.trim() == name)
            {
                return Some(start..start + line.len());
            }
            start += line.len() + 1;
        }
        None
    }

    fn parts(&self, side: usize) -> Vec<Call> {
        let mut parts = calls_in(side, &self.forms[side], 0);
        let mut seen = std::collections::BTreeSet::new();
        let mut i = 0;
        while i < parts.len() {
            let name = &parts[i].name;
            if seen.insert(name.clone())
                && let Some(range) = self.definition(name)
            {
                let start = range.start + self.library[range.clone()].find('=').unwrap() + 1;
                parts.extend(calls_in(2, &self.library[start..range.end], start));
            }
            i += 1;
        }
        parts
    }

    pub(super) fn expandable(&self, source: &str) -> Vec<String> {
        let mut names = vec![];
        for call in calls_in(0, source, 0) {
            if self.definition(&call.name).is_some() && !names.contains(&call.name) {
                names.push(call.name);
            }
        }
        names
    }

    fn add_eye(&mut self, side: usize, parts: &[Call]) {
        // Put a second eye on the free side, even after moving the first.
        let occupied = parts.iter().find(|c| c.name == "eye").and_then(|eye| {
            let parent = parts.iter().find(|c| {
                c.field == eye.field && c.name == "move" && c.args.get(2) == Some(&eye.span)
            })?;
            self.field(eye.field)[parent.args[0].clone()]
                .parse::<f32>()
                .ok()
        });
        let x = if occupied.is_some_and(|x| x >= 0.0) {
            "-0.28"
        } else {
            "0.28"
        };
        self.forms[side] = format!("join({}, move({x}, 0.1, eye(0.19)))", self.forms[side]);
    }

    fn remove_eye(&mut self, parts: &[Call], eye: &Call) {
        let field = self.field(eye.field);
        let mut span = eye.span.clone();
        for parent in parts.iter().rev().filter(|c| c.field == eye.field) {
            let Some(index) = parent.args.iter().position(|a| a == &span) else {
                continue;
            };
            match parent.name.as_str() {
                "move" | "scale" | "spin" | "rotate" | "sway" | "wave" | "fbm" => {
                    span = parent.span.clone()
                }
                "join" | "union" | "blend"
                    if parent.args.len() == 2 || (parent.name == "blend" && index < 2) =>
                {
                    let other = field[parent.args[1 - index].clone()].to_string();
                    field.replace_range(parent.span.clone(), &other);
                    return;
                }
                "join" if parent.args.len() > 2 => {
                    let range = if index == 0 {
                        span.start..parent.args[1].start
                    } else {
                        parent.args[index - 1].end..span.end
                    };
                    field.replace_range(range, "");
                    return;
                }
                _ => break,
            }
        }
        field.replace_range(span, "empty()");
    }
}

#[derive(Default)]
pub(super) struct StylePanel {
    open: bool,
    target: usize,
    append: bool,
}

// Peel only the outer styling operators. Changing a color must leave the
// layer's motion, shape and any nested sub-compositions intact.
fn restyle(source: &str, kind: &str, value: &str) -> String {
    let calls = calls_in(0, source, 0);
    let mut span = 0..source.len();
    let mut insert = span.clone();
    let mut replacement = None;
    for call in &calls {
        if call.span != span {
            continue;
        }
        let child = match call.name.as_str() {
            "rgb" => 3,
            "finish" | "spin" => 1,
            // Spin a placed piece around its own center, keeping the gap
            // to its siblings. A spin already outside move still edits there.
            "move" if kind == "spin" => 2,
            _ => break,
        };
        let Some(inner) = call.args.get(child) else {
            break;
        };
        if call.name == "move" {
            insert = inner.clone();
        }
        if call.name == kind {
            replacement = Some((span, inner.clone()));
            break;
        }
        span = inner.clone();
    }
    let (outer, inner) = replacement.unwrap_or((insert.clone(), insert));
    let mut result = source.to_owned();
    let body = &source[inner];
    let wrapper = if value.is_empty() {
        body.into()
    } else {
        format!("{kind}({value}, {body})")
    };
    result.replace_range(outer, &wrapper);
    result
}

// Keep Add's siblings in a single variadic join. A nested group or a
// function call is one piece. Never splice into its private/shared source.
const PLACEMENTS: [&str; 7] = [
    "1.14, 0",
    "-1.14, 0",
    "0, 1.14",
    "0, -1.14",
    "1.04, 1.04",
    "-1.04, 1.04",
    "1.04, -1.04",
];

fn outer_join<'a>(parts: &'a [Call], side: usize, form: &str) -> Option<&'a Call> {
    parts.first().filter(|c| {
        c.field == side
            && c.name == "join"
            && c.span.len() == form.trim().len()
            && c.args.len() >= 2
    })
}

impl Lab {
    fn style_ui(&mut self, ui: &mut Ui, parts: &[Call]) {
        let side = self.side;
        let form = &mut self.doc.forms[side];
        let join = outer_join(parts, side, form);
        let count = join.map_or(1, |c| c.args.len());
        let placement = PLACEMENTS.get(count - 1);
        let mut piece = None;
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled(
                placement.is_some(),
                egui::Checkbox::new(&mut self.style.append, "Add"),
            )
            .on_disabled_hover_text("A join holds up to eight pieces")
            .on_hover_text("Keep the current shape and add another piece");
            for (name, label) in [
                ("circle", "Disc"),
                ("ring", "Ring"),
                ("tile", "Tile"),
                ("diamond", "Diamond"),
            ] {
                if ui.button(label).clicked() {
                    piece = Some(format!("{name}({})", builtin(name).unwrap().defaults));
                }
            }
        });
        if let Some(piece) = piece {
            if self.style.append {
                let Some(position) = placement else { return };
                let added = format!("move({position}, scale(0.4, {piece}))");
                if let Some(join) = join {
                    form.insert_str(join.span.end - 1, &format!(", {added}"));
                } else {
                    *form = format!("join({form}, {added})");
                }
                self.style.target = count + 1;
            } else {
                *form = piece;
                self.style.target = 0;
            }
            self.style.append = false;
            self.expanded.clear();
            self.field = side;
            self.selection = 0..0;
            return;
        }
        let mut targets = vec![("Whole".to_owned(), side, 0..self.doc.forms[side].len())];
        if let Some(join) = parts
            .iter()
            .find(|c| matches!(c.name.as_str(), "join" | "union"))
        {
            for (i, arg) in join.args.iter().enumerate() {
                let name = parts
                    .iter()
                    .find(|c| {
                        c.field == join.field
                            && arg.contains(&c.span.start)
                            && !matches!(
                                c.name.as_str(),
                                "finish" | "rgb" | "spin" | "move" | "scale"
                            )
                    })
                    .map_or("part", |c| c.name.as_str());
                targets.push((format!("{} {name}", i + 1), join.field, arg.clone()));
            }
        }
        if self.style.target >= targets.len() {
            self.style.target = 0;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, (label, _, _)) in targets.iter().enumerate() {
                ui.selectable_value(&mut self.style.target, i, label);
            }
        });
        let (_, field, span) = &targets[self.style.target];
        if *field == 2 {
            ui.colored_label(MINT, "Shared part · edits affect every call");
        }
        let mut edit = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Color");
            for (label, rgb) in [
                ("Side", ""),
                ("Gold", "1, 0.65, 0.04"),
                ("Mint", "0.05, 0.94, 0.63"),
                ("Rose", "1, 0.06, 0.24"),
                ("White", "1, 1, 1"),
            ] {
                if ui.button(label).clicked() {
                    edit = Some(("rgb", rgb));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Finish");
            for (label, light) in [
                ("Flat", "-1"),
                ("Glow", "0"),
                ("Fire", "1"),
                ("Pearl", "2"),
                ("Reset", ""),
            ] {
                if ui.button(label).clicked() {
                    edit = Some(("finish", light));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Motion");
            for (label, rate) in [
                ("Spin", "0.65*t"),
                ("Reverse", "-0.65*t"),
                ("Remove spin", ""),
            ] {
                if ui.button(label).clicked() {
                    edit = Some(("spin", rate));
                }
            }
        });
        if let Some((kind, value)) = edit {
            let source = self.doc.field(*field);
            let changed = restyle(&source[span.clone()], kind, value);
            source.replace_range(span.clone(), &changed);
            self.field = *field;
            self.selection = span.start..span.start;
        }
    }

    pub(super) fn parts_ui(&mut self, ui: &mut Ui) {
        let parts = self.doc.parts(self.side);
        let find = |name| parts.iter().find(|c| c.name == name);
        let eyes: Vec<_> = parts.iter().filter(|c| c.name == "eye").collect();
        let mut remove = None;
        let mut add = false;
        ui.horizontal_wrapped(|ui| {
            if find("fan").is_some() && ui.selectable_label(self.show_parts, "Parts").clicked() {
                self.show_parts = !self.show_parts;
            }
            add = ui.button("+ Eye").clicked();
            for (i, eye) in eyes.iter().enumerate() {
                let scope = if eye.field == 2 {
                    "Shared part · changes all calls"
                } else {
                    "This shape only"
                };
                if ui
                    .button(format!("Remove eye {}", i + 1))
                    .on_hover_text(scope)
                    .clicked()
                {
                    remove = Some(*eye);
                }
            }
            ui.toggle_value(&mut self.style.open, "Shapes & style");
        });
        if add {
            self.doc.add_eye(self.side, &parts);
            self.field = self.side;
            self.selection = 0..0;
            return;
        }
        if let Some(eye) = remove {
            self.doc.remove_eye(&parts, eye);
            self.selection = 0..0;
            return;
        }
        if self.style.open {
            self.style_ui(ui, &parts);
            return;
        }
        let Some(fan) = find("fan").filter(|_| self.show_parts) else {
            return;
        };
        let mut edit = None;
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, "Shared parts");
            if let Some(tip) = parts
                .iter()
                .find(|c| matches!(c.name.as_str(), "tentacle" | "petal") && c.args.len() == 2)
            {
                for (name, label) in [("tentacle", "Threads"), ("petal", "Fins")] {
                    if ui.selectable_label(tip.name == name, label).clicked() {
                        edit = Some((
                            tip.field,
                            tip.span.start..tip.span.start + tip.name.len(),
                            name.to_owned(),
                        ));
                    }
                }
            }
        });
        // Collect the edit before applying it. Earlier literals can change
        // width while dragging, shifting every subsequent source range.
        let count = if fan
            .args
            .first()
            .is_some_and(|a| &self.doc.field(fan.field)[a.clone()] == "copies")
        {
            find("petals").unwrap_or(fan)
        } else {
            fan
        };
        ui.spacing_mut().slider_width = (ui.available_width() * 0.5 - 106.).clamp(48., 104.);
        egui::Grid::new("parts").num_columns(2).show(ui, |ui| {
            for (call, arg, label, range) in [
                (Some(count), 0, "Count", 1.0..=14.0),
                (Some(fan), 2, "Arc", 0.0..=1.0),
                (Some(fan), 1, "Spread", 0.0..=0.55),
                (find("finish"), 0, "Light", 0.0..=2.0),
                (find("sway"), 0, "Sway", 0.0..=0.6),
                (find("sway"), 1, "Speed", 0.0..=10.0),
            ] {
                if let Some(call) = call
                    && let Some(span) = call.args.get(arg)
                    && let Ok(mut value) = self.doc.field(call.field)[span.clone()].parse::<f32>()
                {
                    let integer = label == "Count";
                    let slider = egui::Slider::new(&mut value, range)
                        .step_by(if integer { 1.0 } else { 0.01 })
                        .fixed_decimals(if integer { 0 } else { 2 })
                        .clamping(egui::SliderClamping::Edits)
                        .text(label);
                    if ui.add(slider).changed() {
                        let word = if integer {
                            format!("{value:.0}")
                        } else {
                            format!("{value:.2}")
                        };
                        edit = Some((call.field, span.clone(), word));
                        self.slider_changed = true;
                    }
                } else {
                    ui.weak(format!("{label} · expression"));
                }
                if matches!(label, "Arc" | "Light" | "Speed") {
                    ui.end_row();
                }
            }
        });
        if let Some((field, span, word)) = edit {
            self.doc.field(field).replace_range(span.clone(), &word);
            self.field = field;
            self.selection = span.start..span.start;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Drive the real buttons by label, including the document history boundary.
    fn click(lab: &mut Lab, label: &str) {
        let ctx = egui::Context::default();
        let mut frame = |events| {
            let input = egui::RawInput {
                events,
                ..default()
            };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| lab.panel(ui));
            })
        };
        let pos = frame(vec![])
            .shapes
            .into_iter()
            .find_map(|s| match s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing button {label}"));
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: default(),
        };
        frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(vec![button(false)]);
        lab.doc.compile().unwrap();
    }

    #[test]
    fn adding_pieces_keeps_their_targets_and_positions_separate() {
        let mut lab = Lab::default();
        for name in [
            "Right",
            "Shapes & style",
            "Tile",
            "Add",
            "Diamond",
            "Mint",
            "Add",
            "Ring",
            "1 tile",
            "Rose",
            "Add",
            "Disc",
        ] {
            click(&mut lab, name);
        }
        let form = lab.doc.forms[1].clone();
        let calls = calls_in(1, &form, 0);
        let args = &calls[0].args;
        assert_eq!(args.len(), 4);
        assert!(form[args[0].clone()].starts_with("rgb(1, 0.06, 0.24, tile("));
        assert!(form[args[1].clone()].starts_with("rgb(0.05, 0.94, 0.63, "));
        let positions: std::collections::BTreeSet<_> = calls
            .iter()
            .filter(|c| c.name == "move")
            .map(|c| &form[c.args[0].start..c.args[1].end])
            .collect();
        assert_eq!(positions.len(), 3);
        for name in ["4 circle", "3 ring", "2 diamond", "Glow", "Spin"] {
            click(&mut lab, name);
        }
        let after = &lab.doc.forms[1];
        for (i, range) in calls_in(1, after, 0)[0].args.iter().enumerate() {
            if i == 1 {
                assert!(after[range.clone()].contains("finish("));
                assert!(after[range.clone()].contains("move(1.14, 0, spin("));
            } else {
                assert_eq!(after[range.clone()], form[args[i].clone()]);
            }
        }
        click(&mut lab, "Undo");
        click(&mut lab, "Undo");
        assert_eq!(lab.doc.forms[1], form);
        click(&mut lab, "Undo");
        assert_eq!(calls_in(1, &lab.doc.forms[1], 0)[0].args.len(), 3);
    }

    #[test]
    fn add_keeps_explicit_groups_and_shared_definitions_intact() {
        let mut lab = Lab::default();
        for label in ["Right", "Shapes & style", "1 blades", "Mint"] {
            click(&mut lab, label);
        }
        assert!(
            lab.doc
                .library
                .contains("join(rgb(0.05, 0.94, 0.63, spin(0.19*t, blades(")
        );
        let shared = lab.doc.library.clone();
        click(&mut lab, "Add");
        click(&mut lab, "Ring");
        assert_eq!(lab.doc.library, shared);
        assert!(lab.doc.forms[1].starts_with("join(breathe(marks("));

        lab.doc.forms[1] = "join(join(tile(), diamond()), ring())".into();
        for label in ["Add", "Disc", "1 join", "Rose"] {
            click(&mut lab, label);
        }
        assert!(
            lab.doc.forms[1]
                .starts_with("join(rgb(1, 0.06, 0.24, join(tile(), diamond())), ring(), move(")
        );
    }

    #[test]
    fn remove_effects_independently_on_the_same_piece() {
        let flat = "diamond(0.4, 0.6)";
        let colored = restyle(flat, "rgb", "1, 0, 0");
        let lit = restyle(&colored, "finish", "0");
        let spinning = restyle(&lit, "spin", "0.65*t");
        let still = restyle(&spinning, "spin", "");
        assert_eq!(still, lit);
        assert_eq!(restyle(&still, "finish", ""), colored);
        assert_eq!(restyle(&colored, "rgb", ""), flat);
        assert_eq!(
            restyle(&spinning, "finish", "2").matches("finish(").count(),
            1
        );
    }

    #[test]
    fn remove_either_eye_then_undo_on_a_filled_circle() {
        for first in [0, 1] {
            let mut lab = Lab::default();
            lab.doc.forms[0] = "circle(0.9)".into();
            for _ in 0..2 {
                lab.doc.add_eye(0, &lab.doc.parts(0));
            }
            let both = lab.doc.compile().unwrap();
            for index in [first, 0] {
                let parts = lab.doc.parts(0);
                let eye = parts.iter().filter(|c| c.name == "eye").nth(index).unwrap();
                lab.remember(lab.doc.clone());
                lab.doc.remove_eye(&parts, eye);
                lab.doc.compile().unwrap();
            }
            assert_eq!(lab.doc.forms[0], "circle(0.9)");
            lab.history(false);
            lab.history(false);
            assert_eq!(lab.doc.compile().unwrap(), both);
        }
    }

    #[test]
    fn expand_from_either_call_and_edit_the_same_nested_number() {
        let mut doc = Document::default();
        doc.library
            .push_str("\nmist(width) = breathe(jelly(width, 0.67))");
        doc.forms = ["mist(0.91)".into(), "mist(0.55)".into()];
        for form in &doc.forms {
            let mut source = form.as_str();
            for name in ["mist", "jelly", "arms"] {
                assert!(doc.expandable(source).iter().any(|k| k == name));
                source = doc.library[doc.definition(name).unwrap()]
                    .split_once('=')
                    .unwrap()
                    .1;
            }
        }
        let count = |side| {
            doc.parts(side)
                .into_iter()
                .find(|c| c.name == "fan")
                .unwrap()
                .args[0]
                .clone()
        };
        assert_eq!(count(0), count(1));
        assert_eq!(&doc.library[count(0)], "5");
    }
}
