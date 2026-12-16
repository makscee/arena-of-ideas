use super::*;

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
impl Lab {
    pub fn tree(&mut self, ui: &mut Ui, height: f32) {
        let root = self.root().clone();
        let limit = if ui.available_width() < 370. { 4 } else { 6 };
        if self.path.len() > self.zoom.len() + limit {
            self.zoom = self.path[..self.path.len() - 1].to_vec();
        }
        let mut next_zoom = None;
        let mut select = None;
        let mut down = None;
        let scroll = self.scroll_target.take();
        let mut source = egui::scroll_area::ScrollSource::ALL;
        if self.gesture.as_ref().is_some_and(|g| g.captured) {
            source.drag = false
        }
        egui::ScrollArea::vertical()
            .id_salt(("expression", self.side))
            .scroll_source(source)
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !self.zoom.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for i in 0..self.zoom.len() {
                            if i > 0 && i + 2 < self.zoom.len() {
                                continue;
                            }
                            let p = &self.zoom[..i];
                            if ui
                                .small_button(format!("‹ {}", self.label(root.at(p))))
                                .clicked()
                            {
                                next_zoom = Some(p.to_vec());
                            }
                        }
                    });
                }
                if root.literal() {
                    let r = token(ui, &self.label(&root), GOLD, false);
                    if r.contains_pointer()
                        && let Some(pos) = ui.input(|i| {
                            i.pointer
                                .press_origin()
                                .filter(|_| i.pointer.primary_pressed())
                        })
                    {
                        down = Some((vec![], pos));
                    } else if r.clicked() {
                        select = Some(vec![])
                    }
                }
                let mut rows = vec![];
                root.at(&self.zoom)
                    .walk(&mut self.zoom.clone(), &mut |p, n| {
                        if !n.literal()
                            && p.len() <= self.zoom.len() + limit
                            && !(self.zoom.len()..p.len()).any(|i| self.folded.contains(&p[..i]))
                        {
                            rows.push(p.clone())
                        }
                    });
                for path in rows {
                    let n = root.at(&path);
                    let depth = path.len() - self.zoom.len();
                    let branch = n.args.iter().any(|a| !a.literal());
                    let clipped = depth == limit && branch;
                    let folded = self.folded.contains(&path);
                    let mut wants_scroll = scroll.as_ref() == Some(&path);
                    let response = ui.horizontal(|ui| {
                        ui.add_space(depth as f32 * 15.);
                        if branch {
                            let (box_rect, r) =
                                ui.allocate_exact_size(vec2(22., 32.), egui::Sense::click());
                            let c = box_rect.center();
                            let strokes = if clipped || folded {
                                [vec2(-2., -5.), vec2(3., 0.), vec2(-2., 5.)]
                            } else {
                                [vec2(-5., -2.), vec2(0., 3.), vec2(5., -2.)]
                            };
                            ui.painter().line(
                                strokes.map(|v| c + v).to_vec(),
                                egui::Stroke::new(1.5, QUIET),
                            );
                            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                if clipped {
                                    next_zoom = Some(path.clone());
                                } else if folded {
                                    self.folded.remove(&path);
                                } else {
                                    self.folded.insert(path.clone());
                                }
                            }
                        } else {
                            ui.add_space(22.)
                        }
                        ui.horizontal_wrapped(|ui| {
                            let linked = self.doc.lib.get(&n.op).is_some_and(|s| s.body.is_some());
                            let label = self.label(n);
                            let active = (!self.menus.is_empty() || self.gesture.is_some())
                                && self.path == path;
                            if token(ui, &label, if linked { LINK } else { MINT }, active).clicked()
                            {
                                select = Some(path.clone());
                            }
                            if folded {
                                ui.weak("…");
                                return;
                            }
                            for (i, arg) in n.args.iter().enumerate() {
                                if !arg.literal() {
                                    continue;
                                }
                                let p = child(&path, i);
                                let slot = self.slot(&p);
                                if scroll.as_ref() == Some(&p) {
                                    wants_scroll = true;
                                }
                                let active = !self.menus.is_empty() && self.path == p;
                                let r = ui
                                    .horizontal(|ui| {
                                        ui.label(RichText::new(slot.name).size(12.).color(QUIET));
                                        token(ui, &self.label(arg), GOLD, active)
                                            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                                    })
                                    .inner;
                                if r.contains_pointer()
                                    && let Some(pos) = ui.input(|i| {
                                        i.pointer
                                            .press_origin()
                                            .filter(|_| i.pointer.primary_pressed())
                                    })
                                {
                                    down = Some((p, pos))
                                } else if r.clicked()
                                    && self.gesture.is_none()
                                    && !ui.input(|i| {
                                        i.pointer.primary_released()
                                            && i.pointer.press_origin().is_some()
                                    })
                                {
                                    select = Some(p);
                                }
                            }
                        });
                    });
                    let rect = response.response.rect;
                    if self.kept.as_ref().is_some_and(|p| {
                        *p == path
                            || (p.starts_with(&path)
                                && p.len() == path.len() + 1
                                && root.at(p).literal())
                    }) {
                        let x = rect.left() + depth as f32 * 15. + 2.;
                        ui.painter()
                            .vline(x, rect.y_range(), egui::Stroke::new(2., MINT));
                    } else if depth > 0 {
                        ui.painter().vline(
                            rect.left() + depth as f32 * 15. + 1.,
                            rect.y_range(),
                            egui::Stroke::new(1., Color32::from_gray(61)),
                        );
                    }
                    if wants_scroll {
                        response.response.scroll_to_me(Some(egui::Align::Center));
                    }
                }
            });
        if let Some(p) = next_zoom {
            self.dismiss();
            self.path = p.clone();
            self.zoom = p;
        }
        if let Some(path) = select {
            self.select(path)
        }
        if let Some((p, pos)) = down {
            self.down(p, pos);
            if ui.input(|i| i.pointer.primary_released()) {
                self.gestures(ui.ctx());
            }
        }
    }
}
