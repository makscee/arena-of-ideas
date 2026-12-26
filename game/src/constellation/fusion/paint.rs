use super::*;

pub(super) fn draw_graph(
    ui: &Ui,
    s: &mut Session,
    p: &mut Probe,
    grid: &Grid,
    g: &Graph,
    edit: &graph::EditStyle,
) {
    let mut spec = graph::GraphSpec::full(g);
    spec.show_words = false;
    spec.edge_captions = false;
    spec.edit = Some(edit);
    let mut layout = graph::layout_graph(grid.area, &spec);
    layout.origin = grid.origin;
    layout.min_grid = Vec2::ZERO;
    layout.radius = grid.radius;
    layout.step = grid.pitch;
    graph::paint_graph_with_layout(ui, p, &mut s.assets, grid.area, &spec, layout);
}
fn icon(ui: &Ui, s: &mut Session, p: &mut Probe, key: &str, at: Pos2, r: f32, alpha: f32) {
    graph::paint_node(
        ui,
        p,
        &mut s.assets,
        key,
        at,
        r,
        graph::NodeStyle {
            compact: false,
            filled: false,
            live: false,
            spent: false,
            use_colour: true,
            color: theme::key_color(key),
            idle: t::bg(),
            alpha,
            global_alpha: alpha,
        },
    );
}
fn blocked_arc(ui: &Ui, at: Pos2, r: f32, dir: Direction) {
    let (x, y) = rules::dir_delta(dir);
    let v = vec2(x as f32, y as f32);
    let center = v.angle();
    let stroke = Stroke::new(t::arc_width(), t::danger());
    let points = (-8..=8)
        .map(|i| at + Vec2::angled(center + t::arc_span() * i as f32 / 8.) * r)
        .collect();
    ui.painter()
        .add(bevy_egui::egui::Shape::line(points, stroke));
    ui.painter().line_segment(
        [at + v * (r - t::arc_bar()), at + v * (r + t::arc_bar())],
        Stroke::new(t::mark_width(), t::danger()),
    );
}
fn heading(ui: &Ui, p: &mut Probe, at: Pos2, title: &str, hint: &str) {
    let label = theme::paint_text(
        ui,
        p,
        at,
        Align2::LEFT_CENTER,
        title,
        theme::font_bold(t::heading_size()),
        t::paper(),
    );
    theme::paint_text(
        ui,
        p,
        label.right_center() + vec2(t::section_gap(), 0.),
        Align2::LEFT_CENTER,
        hint,
        theme::font_regular(t::hint_size()),
        t::quiet(),
    );
}
fn animated(s: &Session, key: &str, to: Pos2, now: f64) -> Pos2 {
    if let Some((then, from)) = &s.editor.settle
        && let Some(start) = from.get(key)
    {
        let f = ((now - then) as f32 / t::settle_time()).clamp(0., 1.);
        return start.lerp(to, 1. - (1. - f).powi(3));
    }
    to
}

impl Board {
    pub(super) fn paint(&self, ui: &mut Ui, s: &mut Session, p: &mut Probe, now: f64) {
        let page = &self.page;
        let grid = &self.grid;
        let wide = page.wide;
        let drag = s.drag.clone().filter(|d| d.active);
        let picked = held(s).map(str::to_owned);
        let key = picked.as_deref();
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let hover = pointer
            .and_then(|pos| self.hit(pos, key))
            .filter(|_| page.inspect != page.parents || held(s).is_some());
        let target = drag
            .as_ref()
            .and_then(|d| self.snap(s, &d.key, d.current_pos))
            .or_else(|| {
                if drag.is_none() && key.is_some() && wide {
                    hover
                } else {
                    None
                }
            });
        let swap = matches!(target,Some(Target::Board(other))if Some(other.as_str())!=key);
        let proposal = key.and_then(|k| match target {
            Some(t @ Target::Port(_)) => Some(self.change(&s.f, k, t)),
            Some(t @ Target::Board(_)) if swap => Some(self.change(&s.f, k, t)),
            _ => None,
        });
        let invalid = proposal.as_ref().and_then(|r| r.as_ref().err());
        let preview = proposal.as_ref().and_then(|r| r.as_ref().ok());
        let shelving = drag.as_ref().is_some_and(|d| {
            d.from_board_idx.is_some()
                && preview.is_none()
                && !matches!(target,Some(Target::Board(k))if *k==d.key)
        });
        let shown = preview.unwrap_or(&self.d);
        let shown_editor = s.f.editor(shown).unwrap();
        let graph = shown_editor.graph();
        let nodes = shown.placed_unchecked();
        let base = self.d.placed_unchecked();
        let (_, blocked) = shown.open_and_blocked();
        let falling = self.d.falling(shown);
        let base_editor = preview.map(|_| s.f.editor(&self.d).unwrap());
        let editor = base_editor.as_ref().unwrap_or(&shown_editor);
        let impossible = editor.completion() == Completion::Impossible;
        let doomed = self
            .shelf
            .iter()
            .copied()
            .filter(|k| {
                impossible
                    && !self.slots.iter().any(|o| {
                        editor
                            .preview(
                                s.f.node_id_for_key(k),
                                s.f.node_id_for_key(&o.parent_key),
                                o.dir,
                            )
                            .is_ok()
                    })
            })
            .collect::<Vec<_>>();
        let arcs = blocked
            .iter()
            .map(|b| (&b.parent_key, rules::dir_code(b.dir), &b.blocker_key))
            .collect::<Vec<_>>();
        s.editor.probe = serde_json::json!({
            "preview":preview, "arcs":arcs, "doomed":doomed,
            "impossible":impossible, "drag":drag.is_some(),
            "shelving":shelving, "swap":swap&&preview.is_some(),
            "falling":falling, "target":target.map(Target::id),
            "board":[grid.area.left(),grid.area.top(),grid.area.right(),grid.area.bottom()]
        });
        if s.editor
            .settle
            .as_ref()
            .is_some_and(|(then, _)| now - then < t::settle_time() as f64)
        {
            ui.ctx().request_repaint();
        } else {
            s.editor.settle = None;
        }
        let hint = if wide {
            "Drag to place, swap or shelve"
        } else if page.head.width() > t::tune_width() {
            "Drag or tap to place or swap"
        } else {
            "Drag or tap to place"
        };
        heading(ui, p, page.head.left_center(), "Fuse", hint);
        if wide {
            let x = page.parents.left() - t::rail_gap();
            ui.painter().line_segment(
                [pos2(x, page.head.top()), pos2(x, page.actions.bottom())],
                Stroke::new(t::thin(), t::rule_line()),
            );
            heading(
                ui,
                p,
                pos2(page.parents.left(), page.head.center().y),
                "Trigger",
                "",
            );
        }
        let mut taken = Vec::new();
        let light = if s.reduced_motion || t::light_up_time() <= 0. {
            1.
        } else {
            s.editor.lift.map_or(1., |start| {
                ((now - start) as f32 / t::light_up_time()).clamp(0., 1.)
            })
        };
        if key.is_some() && light < 1. {
            ui.ctx().request_repaint();
        }
        for (t, r) in &self.targets {
            let Target::Port(o) = t else { continue };
            if !self.visible(t, key) {
                continue;
            }
            let selected = target.is_some_and(|a| a.id() == t.id());
            let legal = key.is_none_or(|k| self.change(&s.f, k, t).is_ok());
            let alpha = if key.is_none() {
                t::slot_faintness()
            } else {
                t::slot_faintness() + (1. - t::slot_faintness()) * light
            };
            let col = if !legal {
                t::danger()
            } else if selected {
                t::choice()
            } else {
                theme::with_alpha(t::secondary(), alpha)
            };
            taken.push(*r);
            if nodes.iter().any(|n| n.x == o.x && n.y == o.y) {
                if selected {
                    theme::dashed(ui, *r, col);
                }
                continue;
            }
            theme::dashed(ui, r.shrink(t::thin()), col);
            let word = word(&o.parent_key, o.dir);
            let text = if r.width() <= t::slot_mobile() && word.len() > 6 {
                word.replace(' ', "\n")
            } else {
                word.to_string()
            };
            let size = if wide && r.width() > t::touch_size() {
                t::slot_word()
            } else if text.len() > 6 {
                t::small_size().min((r.width() - t::well_inset()) / 5.)
            } else {
                t::small_size()
            };
            p.push_panel(*r);
            theme::paint_text(
                ui,
                p,
                r.center(),
                Align2::CENTER_CENTER,
                text,
                theme::font_regular(size),
                col,
            );
            p.pop_panel();
        }
        let mut edit = graph::EditStyle::default();
        let mut ghosts = Vec::new();
        if let Some(d) = &drag
            && let Some(i) = d.from_board_idx
        {
            let rest = self.d.remove_branch(i);
            edit.dim = self
                .d
                .falling(&rest)
                .iter()
                .filter(|k| preview.is_none() || falling.contains(k))
                .map(|k| k.to_string())
                .collect();
        }
        for n in &base {
            let at = grid.node(n);
            if !nodes.iter().any(|other| grid.node(other) == at) {
                ghosts.push(n);
                taken.push(grid.hit(n));
            }
            if falling.contains(&n.key.as_str()) {
                let mark = at
                    - vec2(
                        0.,
                        grid.radius.max(t::touch_size() * 0.5)
                            + t::node_label_gap()
                            + t::well_inset(),
                    );
                let rect = theme::paint_text(
                    ui,
                    p,
                    mark,
                    Align2::CENTER_CENTER,
                    "↓",
                    theme::font_bold(t::swap_size()),
                    t::danger(),
                );
                taken.push(rect);
            }
        }
        for n in ghosts {
            icon(
                ui,
                s,
                p,
                &n.key,
                grid.node(n),
                grid.radius,
                t::ghost_alpha(),
            );
        }
        if preview.is_some() {
            edit.highlight = picked.clone();
        }
        if s.editor.settle.is_some() {
            for n in &nodes {
                edit.positions
                    .insert(n.key.clone(), animated(s, &n.key, grid.node(n), now));
            }
        }
        draw_graph(ui, s, p, grid, graph, &edit);
        for b in &blocked {
            blocked_arc(
                ui,
                grid.node(&nodes[b.parent]),
                grid.radius + t::arc_gap(),
                b.dir,
            );
        }
        if let Some(k) = key
            && let Some(n) = nodes.iter().find(|n| n.key == k)
        {
            let at = grid.node(n);
            ui.painter().circle_stroke(
                at,
                grid.radius + t::arc_gap(),
                Stroke::new(t::thin(), t::choice()),
            );
            if swap && preview.is_some() {
                let extent = grid.radius.max(t::touch_size() * 0.5) + t::hint_size();
                let mark = at
                    + vec2(
                        if at.x + extent + t::hint_size() > grid.area.right() {
                            -1.
                        } else {
                            1.
                        },
                        if at.y - extent - t::hint_size() < grid.area.top() {
                            1.
                        } else {
                            -1.
                        },
                    ) * extent;
                ui.painter().circle_filled(mark, t::hint_size(), t::bg());
                taken.push(theme::paint_text(
                    ui,
                    p,
                    mark,
                    Align2::CENTER_CENTER,
                    "⇄",
                    theme::font_bold(t::swap_size()),
                    t::choice(),
                ));
            }
        }
        layout::labels(
            ui,
            p,
            grid,
            &nodes,
            graph,
            taken,
            true,
            edit.highlight.as_deref(),
        );
        self.tray(ui, s, p, now, &doomed, shelving);
        let inspect = key
            .or_else(|| hover.and_then(Target::key))
            .or(s.selected_node.as_deref());
        let candidate = if let Some(Target::Board(k)) = target.filter(|_| swap && preview.is_some())
        {
            Some(format!("Swap with {}", display_name(k)))
        } else if let Some(Target::Port(o)) = target {
            let (when, who) = captions::words(&o.parent_key, o.dir);
            Some(format!("{when} → {who}"))
        } else {
            None
        };
        let mut note = invalid
            .cloned()
            .or_else(|| s.message.as_ref().map(|m| m.0.clone()))
            .or(candidate);
        if let Some(k) = inspect {
            let mut outputs = Vec::new();
            if doomed.contains(&k) {
                outputs.push("no place left".to_string());
            }
            for port in rules::outputs_of(k) {
                let dir = port.dir;
                let (when, who) = captions::words(k, dir);
                if let Some(b) = blocked.iter().find(|b| b.parent_key == k && b.dir == dir) {
                    outputs.insert(
                        0,
                        format!(
                            "{} {} is blocked by {}",
                            word(k, dir),
                            rules::dir_arrow(dir),
                            display_name(&b.blocker_key)
                        ),
                    );
                } else {
                    let label = if wide { when } else { word(k, dir) };
                    outputs.push(if label == who {
                        format!("{} {label}", rules::dir_arrow(dir))
                    } else {
                        format!("{} {label} · {who}", rules::dir_arrow(dir))
                    });
                }
            }
            if !wide {
                outputs = rules::outputs_of(k)
                    .iter()
                    .map(|port| format!("{} {}", rules::dir_arrow(port.dir), word(k, port.dir)))
                    .collect::<Vec<_>>();
                if let Some(b) = blocked.iter().find(|b| b.parent_key == k) {
                    outputs = vec![format!(
                        "{} {} is blocked by {}",
                        word(k, b.dir),
                        rules::dir_arrow(b.dir),
                        display_name(&b.blocker_key)
                    )];
                }
                if doomed.contains(&k) {
                    outputs = vec!["no place left".into()];
                }
            }
            if let Some(msg) = note.take() {
                if wide {
                    outputs.insert(0, msg);
                } else {
                    outputs = vec![msg];
                }
            }
            let text = outputs.join(if wide { "\n" } else { "  " });
            let mut r = page.inspect;
            if wide {
                r.max.y = r.bottom().min(
                    r.top()
                        + t::info_height()
                        + t::heading_size() * (outputs.len().saturating_sub(2) as f32),
                );
            }
            p.push_panel(r);
            card::Ability {
                key: k,
                amount: s.f.amount_for_key(k, true, false),
                graph: None,
            }
            .paint(ui, p, r, !wide, Some(&text));
            p.pop_panel();
        }
        if let Some(d) = drag {
            let radius = grid.radius * t::pointer_scale();
            let bounds = ui.max_rect().shrink(radius);
            let mut pos = bounds
                .clamp(d.current_pos - vec2(0., if d.is_touch { t::touch_lift() } else { 0. }));
            if preview.is_some()
                && let Some(n) = nodes.iter().find(|n| n.key == d.key)
            {
                let center = grid.node(n);
                let separation = grid.radius + radius + t::slot_pad();
                // Keep the lifted copy clear of the actual drop and its label.
                // Prefer the finger offset on touch, the lower right on mouse.
                let preferred = if d.is_touch {
                    pos
                } else {
                    center + vec2(1., 1.).normalized() * separation
                };
                let clear = |at: Pos2| {
                    page.board.shrink(radius).contains(at)
                        && p.node_circles
                            .iter()
                            .all(|(_, x, y, r)| at.distance(pos2(*x, *y)) >= r + radius)
                        && p.text_rects.iter().all(|(_, x, y, x1, y1, ..)| {
                            let r = Rect::from_min_max(pos2(*x, *y), pos2(*x1, *y1));
                            at.distance(r.clamp(at)) > radius
                        })
                };
                if !clear(pos) {
                    let candidates = (0..16).map(|i| {
                        center + Vec2::angled(std::f32::consts::TAU * i as f32 / 16.) * separation
                    });
                    pos = candidates
                        .filter(|at| clear(*at))
                        .min_by(|a, b| a.distance(preferred).total_cmp(&b.distance(preferred)))
                        .unwrap_or_else(|| bounds.clamp(preferred));
                }
            }
            icon(ui, s, &mut Probe::default(), &d.key, pos, radius, 1.);
            ui.ctx()
                .set_cursor_icon(bevy_egui::egui::CursorIcon::Grabbing);
        }
    }
    fn tray(
        &self,
        ui: &Ui,
        s: &mut Session,
        p: &mut Probe,
        now: f64,
        doomed: &[&str],
        shelving: bool,
    ) {
        let page = &self.page;
        let r = page.shelf;
        ui.painter().line_segment(
            [r.left_top(), r.right_top()],
            Stroke::new(
                t::thin(),
                if shelving {
                    t::choice()
                } else {
                    t::rule_line()
                },
            ),
        );
        let hint = if shelving {
            "Release to shelve"
        } else if held(s).is_some_and(|k| self.d.contains_key(k)) {
            "Tap here or drop outside"
        } else {
            "Drop anywhere off the board"
        };
        // The empty part of the shelf doubles as a tap target.
        if self.visible(&Target::Shelf, held(s)) {
            let target = self
                .targets
                .iter()
                .find(|(t, _)| matches!(t, Target::Shelf))
                .unwrap()
                .1;
            p.push_panel(target);
            theme::dashed(ui, target.shrink(t::well_inset()), t::choice());
            theme::paint_text(
                ui,
                p,
                target.center(),
                Align2::CENTER_CENTER,
                if shelving { "Shelve ↓" } else { "Shelve" },
                theme::font_bold(t::hint_size()),
                t::choice(),
            );
            p.pop_panel();
        }
        if !self.visible(&Target::Shelf, held(s)) {
            heading(
                ui,
                p,
                r.left_top() + vec2(0., t::shelf_label() * 0.5),
                "Shelf",
                hint,
            );
        }
        for (i, &k) in self.shelf.iter().enumerate() {
            let cell = page.shelf_cell(i);
            let dim = s.drag.as_ref().is_some_and(|d| d.active && d.key == k);
            let alpha = if dim { t::ghost_alpha() } else { 1. };
            let active = held(s) == Some(k);
            let col = if active { t::choice() } else { t::slot_line() };
            theme::dashed(
                ui,
                cell,
                theme::with_alpha(col, if active { 1. } else { t::slot_faintness() }),
            );
            let at = animated(s, k, cell.center(), now);
            let radius = (cell.width() * 0.32).min(if page.wide {
                t::portrait_radius()
            } else {
                t::small_node_size() * 0.5
            });
            icon(ui, s, p, k, at, radius, alpha);
            if doomed.contains(&k) {
                blocked_arc(ui, cell.center(), radius + t::arc_gap(), Direction::Up);
            }
            let label = card::name(k, s.f.amount_for_key(k, true, false));
            theme::paint_text(
                ui,
                p,
                cell.center_bottom() + vec2(0., t::well_inset()),
                Align2::CENTER_TOP,
                label,
                theme::title_font(if page.wide {
                    t::name_size()
                } else {
                    t::small_size()
                }),
                theme::with_alpha(theme::key_ink(k), alpha),
            );
        }
    }
}
