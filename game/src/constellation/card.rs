//! An inspection sheet with fixed controls. Only the graph or rules can scroll.
use super::{
    Session,
    battle::{BattleMoment, InspectTarget, UnitSlotInfo},
    captions::Label,
    graph::{self, GraphSpec},
    read, rules,
    theme::{self, Probe, tokens as t},
};
use arena::unit_visual::{ORB_HP, ORB_PWR, ORB_PWR_TEXT, paint_orb};
use arena_core::constellation::{Graph, Status};
use bevy_egui::egui::{self, Align2, Color32, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

pub enum Action {
    None,
    Close,
    Inspect(InspectTarget),
}
pub struct Card<'a> {
    pub unit: bool,
    pub info: &'a UnitSlotInfo,
    pub graph: Option<&'a Graph>,
    pub statuses: Vec<&'a Status>,
    pub current: Option<&'a Status>,
    pub moment: &'a BattleMoment,
    pub wide: bool,
}

fn name(key: &str, n: u16) -> String {
    let title = rules::display_name(key);
    if n == 0 || rules::entry_spec(key).is_some_and(|e| e.is_trigger) {
        title.into()
    } else {
        format!("{title} {n}")
    }
}

fn detail(graph: &Graph, key: &str) -> &'static str {
    match key {
        "shield" => {
            let id = graph.nodes.iter().find(|n| n.key == key).unwrap().id;
            let branches = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.parent.is_some_and(|(p, d)| {
                        p == id && d != arena_core::constellation::Direction::Up
                    })
                })
                .count();
            match branches {
                0 => "Blocks 1 damage per charge.",
                1 => "Blocks 1 damage per charge. Each block fires the remaining branch.",
                _ => "Blocks 1 damage per charge. Each block fires both branches.",
            }
        }
        "wound" => "When another ally loses HP. Fully blocked hits do not count.",
        "hurt" => "When this unit loses HP.",
        _ => rules::effect_sentence(key),
    }
}
impl Card<'_> {
    pub fn paint(&self, ui: &mut Ui, p: &mut Probe, s: &mut Session, r: Rect) -> Action {
        theme::panel(
            ui,
            r,
            t::INSPECT_CARD_BG,
            t::INSPECT_CARD_BORDER,
            t::INSPECT_CARD_RADIUS,
        );
        p.push_panel(r);
        let mut action = Action::None;
        let small = r.height() < 360.;
        let inner = r.shrink2(vec2(10., if small { 2. } else { 7. }));
        let head = Rect::from_min_size(inner.min, vec2(inner.width(), t::TOUCH_SIZE));
        let close = Rect::from_min_size(
            head.right_top() - vec2(t::TOUCH_SIZE, 0.),
            Vec2::splat(t::TOUCH_SIZE),
        );
        if theme::hud_button(ui, p, close, "close-inspect", "×", t::BATTLE_INK, true) {
            action = Action::Close;
        }
        let (title, ink) = if self.unit {
            (
                self.info.hero_name.to_string(),
                theme::key_ink(self.info.ability()),
            )
        } else {
            let st = self.current.unwrap();
            let key = &s.f.node(st.root).key;
            (
                if self.moment.spent_statuses.contains(st) {
                    format!("{} · spent", rules::display_name(key))
                } else {
                    name(key, st.charges)
                },
                theme::key_ink(key),
            )
        };
        let title = theme::paint_text(
            ui,
            p,
            head.left_center(),
            Align2::LEFT_CENTER,
            title,
            theme::title_font(if r.width() < 300. { 15. } else { 18. }),
            ink,
        );
        if self.unit {
            let hp = self
                .moment
                .hp
                .iter()
                .find(|(id, _)| *id == self.info.source_id)
                .unwrap()
                .1;
            for (i, n, ring, ink, underline) in [
                (0., self.info.entry().power, ORB_PWR, ORB_PWR_TEXT, true),
                (1., hp, ORB_HP, Color32::WHITE, false),
            ] {
                paint_orb(
                    ui.painter(),
                    title.right_center() + vec2(23. + i * 30., 0.),
                    11.,
                    ring,
                    &n.to_string(),
                    theme::font_bold(14.),
                    ink,
                    underline,
                );
            }
        } else {
            theme::paint_text(
                ui,
                p,
                title.right_center() + vec2(9., 0.),
                Align2::LEFT_CENTER,
                format!("on {}", self.info.label),
                theme::font_regular(11.),
                t::BATTLE_SUB,
            );
        }
        if !self.wide && small && self.unit && self.graph.is_some() && !s.card_rules {
            theme::paint_text(
                ui,
                p,
                close.left_center() - vec2(8., 0.),
                Align2::RIGHT_CENTER,
                "Tap a node",
                theme::font_regular(11.),
                t::BATTLE_SUB,
            );
        }
        let mut top = head.bottom();
        if self.statuses.len() > 1 {
            let w = inner.width() / self.statuses.len() as f32;
            for (i, st) in self.statuses.iter().enumerate() {
                let key = &s.f.node(st.root).key;
                let selected = self.current.is_some_and(|c| c.id == st.id);
                let chip = Rect::from_min_size(
                    pos2(inner.left() + w * i as f32, top),
                    vec2(w - 4., t::TOUCH_SIZE),
                );
                if theme::hud_button(
                    ui,
                    p,
                    chip,
                    &format!("application-{}", st.id.0),
                    &name(key, st.charges),
                    if selected {
                        theme::key_ink(key)
                    } else {
                        t::BATTLE_SUB
                    },
                    true,
                ) {
                    action = Action::Inspect(if self.moment.spent_statuses.contains(st) {
                        InspectTarget::SpentStatus(st.id)
                    } else {
                        InspectTarget::Status(st.id)
                    });
                }
            }
            top += t::TOUCH_SIZE;
        } else if !self.wide && !small && !s.card_rules {
            theme::paint_text(
                ui,
                p,
                pos2(inner.left(), top),
                Align2::LEFT_TOP,
                "Tap a node",
                theme::font_regular(12.),
                t::BATTLE_SUB,
            );
            top += 18.;
        }
        if let Some(g) = self.graph {
            let first = if self.unit && g.owner == self.info.source_id && g.nodes.len() > 1 {
                1
            } else {
                0
            };
            let selected = s.card_key.get_or_insert_with(|| g.nodes[first].key.clone());
            let footer = Rect::from_min_max(
                pos2(inner.left(), inner.bottom() - if small { 73. } else { 93. }),
                inner.max,
            );
            let body = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), footer.top()));
            let toggle =
                Rect::from_min_size(footer.right_top() - vec2(68., 0.), vec2(68., t::TOUCH_SIZE));
            if theme::hud_button(
                ui,
                p,
                toggle,
                "card-rules",
                if s.card_rules { "Graph" } else { "Rules" },
                t::BATTLE_INK,
                true,
            ) {
                s.card_rules = !s.card_rules;
            }
            if s.card_rules {
                let lines = read::describe_lines_with_effects(
                    g,
                    g.nodes[0].parent.is_none()
                        && !matches!(g.nodes[0].key.as_str(), "wound" | "hurt"),
                );
                let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(8.)));
                egui::ScrollArea::vertical()
                    .id_salt("card-text")
                    .show(&mut sub, |ui| {
                        let font = theme::font_regular(t::INSPECT_RULE_FONT);
                        let width = ui.available_width() - 10.;
                        let h = theme::measure_read_lines(ui, width, &lines, &font);
                        let (area, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
                        let mut text = Probe::default();
                        text.push_panel(area);
                        theme::paint_read_lines(
                            ui,
                            &mut text,
                            area.min,
                            width,
                            &lines,
                            font,
                            t::BATTLE_INK,
                        );
                        for item in text.text_rects {
                            let (_, x, y, x1, y1, ..) = item;
                            if body.contains_rect(Rect::from_min_max(pos2(x, y), pos2(x1, y1))) {
                                p.text_rects.push(item);
                            }
                        }
                    });
            } else {
                let mut spec = GraphSpec::full(g);
                spec.active = &self.moment.active;
                spec.quiet_edges = &self.moment.blocking;
                spec.spent = &self.moment.spent;
                spec.armed = &self.moment.armed;
                spec.edge_captions = false;
                spec.show_words = false;
                diagram(ui, p, &mut s.assets, &spec, body, selected, self.wide);
            }
            ui.painter().line_segment(
                [footer.left_top(), footer.right_top()],
                Stroke::new(1., t::INSPECT_CARD_BORDER),
            );
            let node = g
                .nodes
                .iter()
                .find(|n| n.key == *selected)
                .unwrap_or(&g.nodes[first]);
            theme::paint_text(
                ui,
                p,
                footer.left_top() + vec2(0., 19.),
                Align2::LEFT_CENTER,
                name(&node.key, node.amount),
                theme::font_bold(14.),
                theme::key_ink(&node.key),
            );
            let size = if small || inner.width() < 300. {
                11.
            } else {
                12.
            };
            theme::paint_wrapped(
                ui,
                p,
                footer.left_top() + vec2(0., 41.),
                footer.width(),
                detail(g, &node.key),
                theme::font_regular(size),
                t::BATTLE_INK,
            );
        } else {
            theme::paint_text(
                ui,
                p,
                inner.center(),
                Align2::CENTER_CENTER,
                "No active ability or status.",
                theme::font_regular(12.),
                t::BATTLE_SUB,
            );
        }
        p.pop_panel();
        action
    }
}

fn diagram(
    ui: &mut Ui,
    p: &mut Probe,
    assets: &mut theme::AssetCache,
    spec: &GraphSpec<'_>,
    area: Rect,
    selected: &mut String,
    wide: bool,
) {
    let coords = graph::compute_coords(spec.graph);
    let (min, max) = coords
        .values()
        .fold((Vec2::ZERO, Vec2::ZERO), |(lo, hi), &v| {
            (lo.min(v), hi.max(v))
        });
    let span = max - min;
    let margin = if area.width() >= 365. {
        43.
    } else if area.width() >= 300. {
        41.
    } else {
        33.
    };
    let radius = if area.height() < 208. {
        15.
    } else if area.width() >= 380. && area.height() > 290. {
        22.
    } else if area.width() >= 300. {
        19.
    } else {
        15.
    };
    let pitch = ((area.width() - margin * 2.) / span.x.max(1.)).clamp(92., 154.);
    let width = (pitch * span.x + 2. * margin).max(area.width());
    let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area));
    egui::ScrollArea::horizontal()
        .id_salt("card-graph")
        .show(&mut sub, |ui| {
            let (view, _) = ui.allocate_exact_size(vec2(width, area.height()), Sense::hover());
            let mut layout = graph::layout_graph(view, spec);
            let rise = ((view.height()
                - 2. * radius
                - if pitch < 106. {
                    75.
                } else if view.height() < 208. {
                    39.
                } else {
                    44.
                })
                / span.y.max(1.))
            .clamp(50., 144.);
            layout.min_grid = min;
            layout.step = vec2(pitch, rise);
            layout.origin = view.center() - span * layout.step * 0.5;
            layout.radius = radius;
            let loc = |id| {
                let v = coords[&id];
                layout.grid_to_screen(v.x, v.y)
            };
            let mut drawing = spec.clone();
            drawing.name_space = Some((min.y, if pitch < 106. { 34. } else { 22. }));
            graph::paint_graph_with_layout(ui, p, assets, view, &drawing, layout.clone());
            let size = if pitch < 122. || rise < 95. || view.width() < 300. {
                11.
            } else {
                13.
            };
            for node in &spec.graph.nodes {
                let at = loc(node.id);
                let hit = Rect::from_center_size(at, Vec2::splat(t::TOUCH_SIZE.max(radius * 2.)));
                let response =
                    theme::hit(ui, p, &format!("inspect-{}", node.key), hit, Sense::click());
                if response.clicked() || (wide && response.hovered()) || response.gained_focus() {
                    selected.clone_from(&node.key);
                }
                let above = coords[&node.id].y == min.y && span.y > 0.;
                let dy =
                    (radius + if pitch < 106. { 25. } else { 13. }) * if above { -1. } else { 1. };
                theme::paint_text(
                    ui,
                    p,
                    at + vec2(0., dy),
                    Align2::CENTER_CENTER,
                    name(&node.key, node.amount),
                    theme::font_bold(size),
                    theme::key_ink(&node.key),
                );
                if let Some((parent, dir)) = node.parent {
                    let key = &spec
                        .graph
                        .nodes
                        .iter()
                        .find(|n| n.id == parent)
                        .unwrap()
                        .key;
                    Label {
                        key,
                        dir,
                        from: loc(parent),
                        to: at,
                        size,
                        radius,
                        pitch,
                        leftmost: loc(parent).x <= view.left() + 90.,
                    }
                    .paint(ui, p);
                }
            }
            if let Some(n) = spec.graph.nodes.iter().find(|n| n.key == *selected) {
                ui.painter()
                    .circle_stroke(loc(n.id), radius + 7., Stroke::new(2., Color32::WHITE));
            }
        });
}
