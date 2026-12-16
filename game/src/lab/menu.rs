use super::*;
use tree::token;

fn primary(ui: &mut Ui, name: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(name).color(INK).strong()).fill(MINT))
        .clicked()
}
impl Lab {
    pub fn edit_header(&mut self, ui: &mut Ui) {
        let valid = self.text().error.is_none();
        let e = self.edit.as_ref().unwrap();
        let (count, names) = e.before.uses(&e.key);
        let noun = if count == 1 { "use" } else { "uses" };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(LINK, format!("Draft · {}", self.doc.lib[&e.key].name));
            let uses = names.join(", ");
            ui.add(egui::Label::new(RichText::new(&uses).small().color(QUIET)).truncate())
                .on_hover_text(uses);
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Cancel").clicked() {
                self.cancel_edit();
            } else if ui
                .add_enabled_ui(valid, |ui| primary(ui, &format!("Apply to {count} {noun}")))
                .inner
            {
                self.publish(false)
            } else if ui
                .add_enabled(valid, egui::Button::new("Save as new here"))
                .clicked()
            {
                self.publish(true)
            }
        });
    }
    fn back(&mut self) {
        if matches!(self.menus.last(), Some(Menu::Pick(Action::Replace))) {
            self.finish_replace(false);
        }
        if self.candidate.take().is_some() {
            self.show(self.preview(&self.doc).unwrap())
        }
        self.menus.pop();
        self.picked.clear();
        self.error.clear();
        self.emphasize();
    }
    pub fn sheet(&mut self, ui: &mut Ui) {
        let menu = self.menus.last().unwrap().clone();
        let n = self.selected();
        let title = match &menu {
            Menu::Options if n.literal() => format!("{} · {}", self.slot(&self.path).name, n.value),
            Menu::Options => self.label(n),
            Menu::Source(s) => format!("Source · {}", self.doc.lib[&s.key].name),
            Menu::Pick(a) => format!("{} {}", a.title(), self.label(self.original())),
            Menu::Save => "Save as function".into(),
            Menu::Keypad => "Set value".into(),
            Menu::Reorder => "Reorder call".into(),
            Menu::Rename(_) => "Rename".into(),
        };
        let mut stop = false;
        if !matches!(menu, Menu::Options) {
            ui.horizontal(|ui| {
                if self.menus.len() > 1 && ui.button("Back").clicked() {
                    self.back();
                    stop = true;
                }
                if matches!(menu, Menu::Pick(Action::Replace)) && ui.button("Cancel").clicked() {
                    self.finish_replace(true);
                    self.back();
                    stop = true;
                }
                ui.add(egui::Label::new(RichText::new(title).strong()).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        self.clear_menu();
                        stop = true;
                    }
                });
            });
        }
        if stop {
            return;
        }
        if !self.error.is_empty() {
            ui.label(RichText::new(&self.error).color(GOLD).small());
        }
        let id = (
            self.menus.len(),
            self.path.clone(),
            std::mem::discriminant(&menu),
        );
        match menu {
            Menu::Pick(a) => self.picker(ui, a),
            Menu::Save => self.save_menu(ui),
            Menu::Rename(key) => {
                ui.text_edit_singleline(&mut self.buffer);
                if primary(ui, "Rename") {
                    let mut doc = self.doc.clone();
                    let name = self.buffer.trim();
                    if !doc.available(name) {
                        self.error = "Choose a free name.".into();
                        return;
                    }
                    doc.lib.get_mut(&key).unwrap().name = name.into();
                    self.commit(doc, self.path.clone(), "Renamed across all calls");
                }
            }
            _ => {
                egui::ScrollArea::vertical()
                    .id_salt(id)
                    .auto_shrink([false, true])
                    .show(ui, |ui| match menu {
                        Menu::Options => self.options(ui),
                        Menu::Reorder => {
                            for (i, name) in self.destinations() {
                                if ui.button(name).clicked() {
                                    self.reorder(i);
                                    break;
                                }
                            }
                        }
                        Menu::Keypad => self.keypad(ui),
                        Menu::Source(src) => self.source(ui, src),
                        _ => unreachable!(),
                    });
            }
        }
    }
    fn options(&mut self, ui: &mut Ui) {
        let n = self.selected().clone();
        let kind = self.kind(&n);
        let spec = self.doc.lib.get(&n.op).cloned();
        let wrapper = self.wrapper(&n);
        let link = spec.as_ref().is_some_and(|s| s.body.is_some());
        let trace = self.trace();
        let lit = n.literal();
        let slot = self.slot(&self.path);
        let caption = if lit {
            format!("Number  [{}]", slot.name)
        } else if let Some(s) = &spec {
            s.signature()
        } else {
            self.label(&n)
        };
        ui.horizontal(|ui| {
            let color = if lit {
                GOLD
            } else if link {
                LINK
            } else {
                MINT
            };
            let mut title = RichText::new(caption).color(color).monospace().strong();
            if link {
                title = title.underline()
            }
            let result = if trace.result.is_empty() {
                String::new()
            } else {
                format!("= {}", trace.result)
            };
            let width = (ui.available_width() - if kind == Number { 119. } else { 82. }).max(60.);
            let r = ui.add_sized([width, 30.], egui::Label::new(title).truncate());
            if let Some(s) = &spec {
                r.on_hover_text(s.signature());
            }
            if kind == Number {
                ui.colored_label(GOLD, result);
            } else if spec.is_some() {
                let (r, _) = ui.allocate_exact_size(vec2(34., 30.), egui::Sense::hover());
                thumbs::isolated(ui, r, &self.bound(&n), &self.doc.lib);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.dismiss()
                }
            });
        });
        if self.menus.is_empty() {
            return;
        }
        let help = spec.as_ref().map_or(
            if lit {
                "Drag sideways · Type to replace"
            } else {
                "Parameter of this recipe"
            },
            |s| s.help,
        );
        let typ = if link {
            "Composed · "
        } else if spec.is_some() {
            "Primitive · "
        } else {
            ""
        };
        ui.add_sized(
            [ui.available_width(), 31.],
            egui::Label::new(RichText::new(format!("{typ}{help}")).size(12.).color(QUIET)).wrap(),
        );
        if lit {
            let range = self.number_range(&self.path);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [33., 28.],
                    egui::Label::new(RichText::new("Value").size(11.).color(QUIET)),
                );
                for (symbol, steps) in [("−", -1.), ("+", 1.)] {
                    if ui
                        .add_sized([39., 30.], egui::Button::new(symbol))
                        .clicked()
                    {
                        let mut r = range;
                        if self.code.fine && r.max != 24. {
                            r.step *= 0.1
                        }
                        self.step(r.step(n.value, steps))
                    }
                }
                if range.max != 24. && ui.selectable_label(self.code.fine, "Fine").clicked() {
                    self.code.fine = !self.code.fine;
                    self.select_literal(&self.path.clone())
                }
                if ui.button("Set value").clicked() {
                    self.buffer.clear();
                    self.menus.push(Menu::Keypad)
                }
            });
        }
        let remove = self.remove();
        let mut clicked = "";
        let mut row = |ui: &mut Ui, group: &str, items: [(&'static str, bool); 3]| {
            let width = ((ui.available_width() - 49.) / 3.).floor();
            ui.horizontal(|ui| {
                ui.add_sized(
                    [33., 30.],
                    egui::Label::new(RichText::new(group).size(11.).color(QUIET)),
                );
                for (label, show) in items {
                    let size = vec2(width, 30.);
                    if show {
                        let color = match group {
                            "Reuse" => LINK,
                            "Part" => MINT,
                            _ => Color32::WHITE,
                        };
                        if ui
                            .add_sized(
                                size,
                                egui::Button::new(RichText::new(label).size(12.).color(color)),
                            )
                            .clicked()
                        {
                            clicked = label
                        }
                    } else {
                        ui.allocate_space(size);
                    }
                }
            });
        };
        row(
            ui,
            "Edit",
            [("Wrap", true), ("Replace", true), ("Add", true)],
        );
        row(
            ui,
            "Reuse",
            [
                ("Source", spec.is_some()),
                ("Expand", link),
                ("Save as…", true),
            ],
        );
        row(
            ui,
            "Part",
            [
                ("Unwrap", wrapper.is_some()),
                ("Remove", remove.is_some()),
                ("Type", true),
            ],
        );
        if wrapper.is_some() || self.edit.is_some() || lit {
            row(
                ui,
                "More",
                [
                    ("Swap wrapper", wrapper.is_some()),
                    ("Expose input", self.edit.is_some() && n.param().is_none()),
                    ("+ Sine", lit && slot.range.max != 24.),
                ],
            );
        }
        self.show_trace(ui, trace);
        let src = Source {
            root: self.root().clone(),
            path: self.path.clone(),
            key: n.op.clone(),
            from_picker: false,
        };
        match clicked {
            "Source" => self.menus.push(Menu::Source(src)),
            "Expand" => self.expand(&src),
            "Wrap" | "Replace" | "Add" | "Swap wrapper" => {
                let a = match clicked {
                    "Wrap" => Action::Wrap,
                    "Replace" => Action::Replace,
                    "Add" => Action::Add,
                    _ => Action::Swap,
                };
                self.search.clear();
                self.category.clear();
                self.slot_index = 0;
                if a == Action::Replace {
                    self.begin_replace()
                }
                self.menus.push(Menu::Pick(a));
            }
            "Remove" => {
                if let Some((doc, path)) = remove {
                    self.commit(doc, path, "Removed");
                }
            }
            "Unwrap" => self.replace(n.args[wrapper.unwrap()].clone(), "Wrapper removed"),
            "+ Sine" => self.replace(
                Node::call("Plus", vec![n, recipe("Sine(Times(3,Time()))")]),
                "Added sine",
            ),
            "Type" => {
                self.code.request_focus = true;
                if lit {
                    self.select_literal(&self.path.clone())
                } else {
                    let c = self.code.caret;
                    self.code.select = Some(c..c)
                }
                self.dismiss()
            }
            "Expose input" => {
                let edit = self.edit.as_ref().unwrap();
                let mut doc = self.doc.clone();
                let mut slot = slot;
                slot.name = unique(&doc.lib[&edit.key].inputs, &slot.name);
                slot.sample = n.bind(&self.doc.roots[self.side].at(&edit.path).args);
                doc.expose(&edit.key, &self.path, slot);
                self.commit(doc, self.path.clone(), "Optional input added");
            }
            "Save as…" => {
                let label = self.label(&n);
                self.buffer = self.doc.fresh(n.origin.as_deref().unwrap_or(if lit {
                    "Value"
                } else {
                    &label
                }));
                self.exposed.clear();
                self.menus.push(Menu::Save);
            }
            _ => {}
        }
    }

    fn keypad(&mut self, ui: &mut Ui) {
        let r = self.number_range(&self.path);
        ui.label(format!(
            "{} to {} {}  ·  Step {}",
            r.min, r.max, r.unit, r.step
        ));
        let hint = self.label(self.selected());
        let entered = ui
            .add(
                egui::TextEdit::singleline(&mut self.buffer)
                    .hint_text(hint)
                    .desired_width(ui.available_width()),
            )
            .lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter));
        egui::Grid::new("digits")
            .num_columns(4)
            .spacing(vec2(5., 4.))
            .show(ui, |ui| {
                for (i, key) in [
                    "7", "8", "9", "Del", "4", "5", "6", "−", "1", "2", "3", ".", "0", "Clear",
                ]
                .iter()
                .enumerate()
                {
                    if ui.add_sized([55., 32.], egui::Button::new(*key)).clicked() {
                        self.error.clear();
                        match *key {
                            "Del" => {
                                self.buffer.pop();
                            }
                            "Clear" => self.buffer.clear(),
                            "−" => {
                                if self.buffer.starts_with('-') {
                                    self.buffer.remove(0);
                                } else {
                                    self.buffer.insert(0, '-')
                                }
                            }
                            k => self.buffer.push_str(k),
                        }
                    }
                    if i % 4 == 3 {
                        ui.end_row()
                    }
                }
            });
        if primary(ui, "Apply") || entered {
            if let Ok(value) = self.buffer.parse::<f32>()
                && r.valid(value)
            {
                self.step(value);
                self.clear_menu();
            } else {
                self.error = if r.max == 24. {
                    "Count must be a whole number from 1 to 24.".into()
                } else {
                    format!("Enter a number from {} to {}.", r.min, r.max)
                };
            }
        }
    }
    fn save_menu(&mut self, ui: &mut Ui) {
        ui.add(egui::TextEdit::singleline(&mut self.buffer).desired_width(ui.available_width()));
        ui.label(
            RichText::new("Tap values or whole children to expose inputs.")
                .color(QUIET)
                .small(),
        );
        let target = self.selected().clone();
        egui::ScrollArea::vertical()
            .id_salt("save")
            .max_height((ui.available_height() - 58.).max(40.))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                target.walk(&mut vec![], &mut |p, n| {
                    if self.exposed.iter().any(|a| a != p && p.starts_with(a)) {
                        return;
                    }
                    let mut full = self.path.clone();
                    full.extend(p);
                    let label = if n.literal() {
                        format!("{} {}", self.slot(&full).name, n.value)
                    } else {
                        self.label(n)
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(p.len().min(7) as f32 * 12.);
                        if p.is_empty() && !n.literal() {
                            ui.colored_label(MINT, label);
                            return;
                        }
                        if matches!(n.op.as_str(), "Time" | "Index") {
                            ui.label(format!("{label} · required"));
                            return;
                        }
                        let active = self.exposed.contains(p);
                        if token(ui, &label, if n.literal() { GOLD } else { MINT }, active)
                            .clicked()
                        {
                            self.exposed.retain(|a| !a.starts_with(p));
                            if !active {
                                self.exposed.push(p.clone())
                            }
                        }
                    });
                });
            });
        let (spec, _) = self.extract(&self.buffer, &self.exposed);
        ui.add(egui::Label::new(RichText::new(spec.signature()).color(LINK)).truncate());
        if primary(ui, "Save & collapse") {
            self.save();
        }
    }
    fn source(&mut self, ui: &mut Ui, src: Source) {
        let spec = self.doc.lib[&src.key].clone();
        ui.colored_label(LINK, spec.signature());
        ui.label(spec.help);
        if spec.body.is_some() {
            let mut expand = false;
            let mut edit = false;
            ui.horizontal_wrapped(|ui| {
                if !src.from_picker {
                    expand = primary(ui, "Expand");
                }
                if self.edit.is_none() {
                    edit = ui.button("Edit definition").clicked();
                }
                ui.label(RichText::new("Read only").small().color(QUIET));
            });
            if expand {
                self.expand(&src);
                return;
            }
            if edit {
                self.start_edit(src);
                return;
            }
        }
        let Some(body) = &spec.body else {
            for slot in &spec.inputs {
                let r = slot.range;
                let message = if slot.kind == Shape {
                    "shape".into()
                } else {
                    format!("{}…{} {} · step {}", r.min, r.max, r.unit, r.step)
                };
                ui.label(format!("{} · {message}", slot.name));
            }
            ui.monospace(format!(
                "Example  {}({})",
                spec.name,
                spec.inputs
                    .iter()
                    .map(|s| self.doc.name(&s.sample))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            return;
        };
        let mut follow = None;
        body.walk(&mut vec![], &mut |p, n| {
            ui.horizontal(|ui| {
                ui.add_space(p.len().min(7) as f32 * 12.);
                if let Some(i) = n.param() {
                    ui.colored_label(GOLD, &spec.inputs[i].name);
                } else if n.literal() {
                    ui.colored_label(GOLD, n.value.to_string());
                } else if token(
                    ui,
                    &self.doc.name(n),
                    if self.doc.lib[&n.op].body.is_some() {
                        LINK
                    } else {
                        MINT
                    },
                    false,
                )
                .clicked()
                {
                    let mut root = src.root.clone();
                    *root.at_mut(&src.path) = self.doc.expand(src.node());
                    let mut path = src.path.clone();
                    path.extend(p);
                    follow = Some(Source {
                        key: n.op.clone(),
                        root,
                        path,
                        from_picker: src.from_picker,
                    });
                }
            });
        });
        if let Some(next) = follow {
            self.menus.push(Menu::Source(next));
            return;
        }
        ui.separator();
        if self.edit.is_some() {
            return;
        }
        let (count, uses) = self.doc.uses(&src.key);
        ui.label(format!("Live uses · {count}  {}", uses.join(", ")));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Rename").clicked() {
                self.buffer = spec.name.clone();
                self.menus.push(Menu::Rename(src.key.clone()));
            }
            if ui.button("Duplicate").clicked() {
                let mut doc = self.doc.clone();
                let mut copy = spec.clone();
                copy.name = doc.fresh(&spec.name);
                copy.group = "Mine";
                let key = doc.new_key();
                self.recent.insert(0, key.clone());
                doc.lib.insert(key, copy);
                self.commit(doc, self.path.clone(), "Duplicated in Mine");
            } else if uses.is_empty() && ui.button("Delete").clicked() {
                let mut doc = self.doc.clone();
                doc.lib.get_mut(&src.key).unwrap().hidden = true;
                self.commit(
                    doc,
                    self.path.clone(),
                    "Hidden from library · Undo to restore",
                );
            }
        });
    }
}

impl Lab {
    fn pick(&mut self, action: Action, key: &str, index: usize) {
        if action == Action::Replace {
            self.trial(key);
            return;
        }
        self.picked = key.into();
        self.slot_index = index;
        self.error.clear();
        let (mut doc, path) = self.offer(action, key, index);
        self.sync_text(&mut doc);
        match self.preview(&doc) {
            Ok(rendered) => {
                self.show(rendered);
                self.focus = 0.;
                self.candidate = Some((doc, path));
            }
            Err(e) => {
                self.error = e;
                self.candidate = None;
                self.show(self.preview(&self.doc).unwrap());
            }
        }
    }
    fn picker(&mut self, ui: &mut Ui, a: Action) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search by name")
                    .desired_width((ui.available_width() - 86.).max(60.)),
            );
            if ui.button("Clear").clicked() {
                self.search.clear();
                self.category.clear()
            }
        });
        ui.horizontal_wrapped(|ui| {
            for tab in ["All", "Mine", "Shapes", "Motion", "Materials", "Math"] {
                let key = if tab == "All" { "" } else { tab };
                if !key.is_empty()
                    && key != "Mine"
                    && (self.kind(self.selected()) == Number) != (key == "Math")
                {
                    continue;
                }
                if ui.selectable_label(self.category == key, tab).clicked() {
                    self.category = key.into();
                }
            }
        });
        let mut keys: Vec<_> = self
            .doc
            .lib
            .keys()
            .filter(|k| {
                let s = &self.doc.lib[*k];
                !(self.choices(a, k).is_empty()
                    || a == Action::Replace && k.as_str() == self.original().op)
                    && (self.category.is_empty()
                        || self.category == s.group
                        || (self.category == "Shapes" && s.group == "Recipes")
                        || (self.category == "Mine" && s.body.is_some()))
                    && s.name.to_lowercase().contains(&self.search.to_lowercase())
            })
            .cloned()
            .collect();
        let mut used = BTreeSet::new();
        for root in &self.doc.roots {
            root.walk(&mut vec![], &mut |_, n| {
                used.insert(n.op.clone());
            })
        }
        let favorites = match a {
            Action::Wrap | Action::Swap => {
                "Spin Move Repeat Turn Mint Gold Coral White Color Rose Glow Flat Scale Wave Times Plus"
            }
            Action::Replace => {
                "Orbit Jelly Ember Bloom Marks Disc Tile Diamond Ring Eye Fin Thread"
            }
            Action::Add => "Ring Disc Tile Diamond Eye Orbit Sparks Halo Plus Times Wave",
        };
        keys.sort_by_key(|k| {
            let spec = &self.doc.lib[k];
            let priority = if self.category == "Mine" && used.contains(k) {
                0
            } else if let Some(i) = self.recent.iter().position(|v| v == k) {
                1 + i
            } else if let Some(i) = favorites.split_whitespace().position(|f| f == k) {
                20 + i
            } else {
                50
            };
            (priority, spec.name.to_lowercase())
        });
        if a == Action::Replace {
            keys.sort_by_cached_key(|k| self.matching(&self.doc.lib[k]).rank);
        }
        let mut picked = None;
        let slots = if self.picked.is_empty() {
            vec![]
        } else {
            self.choices(a, &self.picked)
        };
        let axis = self.spin_axis();
        let extra = if slots.len() > 1 || axis { 36. } else { 0. };
        let height = (ui.available_height() - 44. - extra).max(46.);
        egui::ScrollArea::vertical()
            .id_salt(("choices", a.title(), &self.category, &self.search))
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if keys.is_empty() {
                    ui.label("No compatible choices here.");
                }
                if self.category == "Mine" {
                    ui.label(
                        RichText::new("Used here · Recent · By name")
                            .small()
                            .color(QUIET),
                    );
                }
                if a == Action::Replace {
                    ui.spacing_mut().button_padding = vec2(6., 4.);
                    let mut groups: [Vec<_>; 4] = default();
                    for k in keys {
                        groups[self.matching(&self.doc.lib[&k]).rank.0].push(k)
                    }
                    for (group, items) in ["Same inputs", "All fit", "Some kept", "Other"]
                        .into_iter()
                        .zip(groups)
                    {
                        if items.is_empty() {
                            continue;
                        }
                        ui.horizontal_top(|ui| {
                            ui.add_sized(
                                [58., 27.],
                                egui::Label::new(RichText::new(group).size(10.).color(QUIET)),
                            );
                            ui.horizontal_wrapped(|ui| {
                                for key in items {
                                    let spec = &self.doc.lib[&key];
                                    let name = RichText::new(syntax::symbol(&spec.name))
                                        .monospace()
                                        .size(12.);
                                    let title = if spec.body.is_some() {
                                        name.underline().color(LINK)
                                    } else {
                                        name.color(MINT)
                                    };
                                    if ui
                                        .selectable_label(key == self.picked, title)
                                        .on_hover_text(spec.signature())
                                        .clicked()
                                    {
                                        picked = Some(key)
                                    }
                                }
                            });
                        });
                    }
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    for key in keys {
                        let spec = &self.doc.lib[&key];
                        let color = if spec.body.is_some() { LINK } else { MINT };
                        let label = syntax::symbol(&spec.name);
                        let font = egui::FontId::proportional(14.);
                        let width = ui
                            .painter()
                            .layout_no_wrap(label.into(), font.clone(), color)
                            .size()
                            .x;
                        let (rect, r) = ui.allocate_exact_size(
                            vec2((width + 48.).max(92.).min(ui.max_rect().width()), 40.),
                            egui::Sense::click(),
                        );
                        if ui.is_rect_visible(rect) {
                            ui.painter().rect_filled(
                                rect,
                                6.,
                                if key == self.picked {
                                    Color32::from_rgb(33, 94, 83)
                                } else if r.hovered() {
                                    Color32::from_rgb(65, 76, 88)
                                } else {
                                    Color32::from_rgb(45, 54, 67)
                                },
                            );
                            let swatch = egui::Rect::from_center_size(
                                rect.left_center() + vec2(19., 0.),
                                vec2(30., 30.),
                            );
                            self.thumbnails.draw(ui, swatch, &key, &self.doc.lib);
                            if spec.body.is_some() {
                                ui.painter_at(rect).hline(
                                    rect.left() + 39.0..=rect.left() + 39. + width,
                                    rect.center().y + 9.,
                                    egui::Stroke::new(1., LINK),
                                );
                            }
                            ui.painter_at(rect).text(
                                rect.left_center() + vec2(39., 0.),
                                egui::Align2::LEFT_CENTER,
                                label,
                                font,
                                color,
                            );
                        }
                        if r.on_hover_text(spec.signature()).clicked() {
                            picked = Some(key)
                        }
                    }
                });
            });
        if let Some(k) = picked {
            self.pick(a, &k, self.choices(a, &k)[0]);
            return;
        }
        if self.picked.is_empty() {
            ui.small(if a == Action::Replace {
                "Back keeps the change. Cancel restores the original."
            } else {
                "Choose a preview. Use commits it."
            });
            return;
        }
        let key = self.picked.clone();
        let spec = self.doc.lib[&key].clone();
        if slots.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.label("Feed into");
                for slot in slots {
                    if ui
                        .selectable_label(self.slot_index == slot, &spec.inputs[slot].name)
                        .clicked()
                    {
                        self.pick(a, &key, slot)
                    }
                }
            });
        }
        if axis {
            ui.label("Spin around + leaves this circle unchanged.");
        }
        ui.horizontal(|ui| {
            if self.candidate.is_some() && primary(ui, "Use") {
                let (doc, path) = self.candidate.take().unwrap();
                self.recent.retain(|v| v != &key);
                self.recent.insert(0, key);
                self.recent.truncate(12);
                self.commit(doc, path, "Applied");
            } else if ui.button("Source").clicked() {
                self.menus.push(Menu::Source(Source {
                    root: spec.call(&key),
                    key,
                    path: vec![],
                    from_picker: true,
                }));
            } else {
                ui.add(
                    egui::Label::new(
                        RichText::new(self.visit.as_ref().map_or_else(
                            || spec.signature(),
                            |v| format!("{} · {}", spec.signature(), v.summary),
                        ))
                        .color(QUIET)
                        .small(),
                    )
                    .truncate(),
                );
            }
        });
    }
}
