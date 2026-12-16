use super::*;
use tree::token;

fn primary(ui: &mut Ui, name: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(name).color(INK).strong()).fill(MINT))
        .clicked()
}
fn action(ui: &mut Ui, name: &str, help: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), egui::Sense::click());
    if r.hovered() {
        ui.painter()
            .rect_filled(rect, 6., Color32::from_rgb(50, 65, 75));
    }
    let painter = ui.painter();
    painter.text(
        rect.left_center() + vec2(8., 0.),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(15.),
        Color32::WHITE,
    );
    if rect.width() > 265. {
        painter.text(
            rect.right_center() - vec2(7., 0.),
            egui::Align2::RIGHT_CENTER,
            help,
            egui::FontId::proportional(12.),
            QUIET,
        );
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

impl Lab {
    pub fn edit_header(&mut self, ui: &mut Ui) {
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
            } else if primary(ui, &format!("Apply to {count} {noun}")) {
                self.publish(false)
            } else if ui.button("Save as new here").clicked() {
                self.publish(true)
            }
        });
    }
    fn back(&mut self) {
        if matches!(self.menus.last(),Some(Menu::Pick(Action::Replace))){self.finish_replace(false);}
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
            Menu::Rename(_) => "Rename".into(),
        };
        let mut stop = false;
        ui.horizontal(|ui| {
            if self.menus.len() > 1 && ui.button("Back").clicked() {
                self.back();
                stop = true;
            }
            if matches!(menu,Menu::Pick(Action::Replace))&&ui.button("Cancel").clicked(){
                self.finish_replace(true);self.back();stop=true;
            }
            ui.add(egui::Label::new(RichText::new(title).strong()).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.clear_menu();
                    stop = true;
                }
            });
        });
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
                        Menu::Keypad => self.keypad(ui),
                        Menu::Source(src) => self.source(ui, src),
                        _ => unreachable!(),
                    });
            }
        }
    }
    fn options(&mut self, ui: &mut Ui) {
        let n = self.selected().clone();
        let src = Source {
            key: n.op.clone(),
            root: self.root().clone(),
            path: self.path.clone(),
            from_picker: false,
        };
        if n.literal() {
            let slot = self.slot(&self.path);
            ui.horizontal_wrapped(|ui| {
                for (symbol, step) in [("−", -1.), ("+", 1.)] {
                    if ui
                        .add_sized([43., 36.], egui::Button::new(symbol))
                        .clicked()
                    {
                        self.step(slot.range.step(n.value, step));
                    }
                }
                if ui.button("Set value").clicked() {
                    self.buffer.clear();
                    self.menus.push(Menu::Keypad);
                }
                ui.label(RichText::new(slot.range.unit).small().color(QUIET));
            });
            ui.separator();
        } else if n.param().is_none() {
            if self.doc.lib[&n.op].body.is_some() && action(ui, "Expand", "Edit this copy") {
                self.expand(&src);
                return;
            }
            if action(ui, "Source", "Read definition") {
                self.menus.push(Menu::Source(src));
                return;
            }
            ui.separator();
        }
        let wrapper = self.wrapper(&n);
        for (a, help) in [
            (Action::Wrap, "Feed into a function"),
            (Action::Swap, "Keep the inside"),
            (
                Action::Add,
                if self.kind(&n) == Shape {
                    "Draw both"
                } else {
                    "Add a value"
                },
            ),
            (Action::Replace, "Browse library"),
        ] {
            if a == Action::Swap && wrapper.is_none() {
                continue;
            }
            if action(ui, a.title(), help) {
                self.search.clear();
                self.category.clear();
                self.slot_index = 0;
                if a==Action::Replace{self.begin_replace()}
                self.menus.push(Menu::Pick(a));
                return;
            }
        }
        if let Some(i) = wrapper
            && action(ui, "Unwrap", "Keep the input")
        {
            self.replace(n.args[i].clone(), "Wrapper removed");
            return;
        }
        if let Some(edit) = &self.edit
            && n.param().is_none()
            && action(ui, "Expose input", "Existing calls keep defaults")
        {
            let mut doc = self.doc.clone();
            let mut slot = self.slot(&self.path);
            slot.name = unique(&doc.lib[&edit.key].inputs, &slot.name);
            slot.sample = n.bind(&self.doc.roots[self.side].at(&edit.path).args);
            doc.expose(&edit.key, &self.path, slot);
            self.commit(doc, self.path.clone(), "Optional input added");
            return;
        }
        if action(ui, "Save as…", "Name this part") {
            let label = self.label(&n);
            self.buffer = self
                .doc
                .fresh(
                    n.origin
                        .as_deref()
                        .unwrap_or(if n.literal() { "Value" } else { &label }),
                );
            self.exposed.clear();
            self.menus.push(Menu::Save);
            return;
        }
        if let Some((doc, path)) = self.remove()
            && action(ui, "Remove", "Leave the other parts")
        {
            self.commit(doc, path, "Removed");
        }
    }
    fn keypad(&mut self, ui: &mut Ui) {
        let slot = self.slot(&self.path);
        let r = slot.range;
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
        if action==Action::Replace{self.trial(key);return}
        self.picked = key.into();
        self.slot_index = index;
        self.error.clear();
        let (doc, path) = self.offer(action, key, index);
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
                !(a==Action::Replace && k.as_str()==self.original().op) && !self.choices(a, k).is_empty()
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
                "Spin Move Repeat Turn Glow Mint Gold Flat Scale Wave Times Plus"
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
        if a==Action::Replace{
            keys.sort_by_cached_key(|k|self.matching(&self.doc.lib[k]).rank);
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
                ui.horizontal_wrapped(|ui| {
                    for key in keys {
                        let spec = &self.doc.lib[&key];
                        let color = if spec.body.is_some() {
                            LINK
                        } else {
                            Color32::WHITE
                        };
                        let label=syntax::symbol(&spec.name);let font = egui::FontId::proportional(14.);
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
            ui.small(if a==Action::Replace{"Back keeps the change. Cancel restores the original."}else{"Choose a preview. Use commits it."});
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
                    egui::Label::new(RichText::new(self.visit.as_ref().map_or_else(||spec.signature(),|v|format!("{} · {}",spec.signature(),v.summary))).color(QUIET).small())
                        .truncate(),
                );
            }
        });
    }
}
