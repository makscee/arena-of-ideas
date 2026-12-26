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
use bevy_egui::egui::{self, Align2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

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

pub fn name(key: &str, n: u16) -> String {
    let title = rules::display_name(key);
    if n == 0 || rules::entry_spec(key).is_some_and(|e| e.is_trigger) {
        title.into()
    } else {
        format!("{title} {n}")
    }
}

fn detail(graph: Option<&Graph>, key: &str) -> &'static str {
    match key {
        "shield" => {
            let Some(graph) = graph else {
                return "Blocks 1 damage per charge.";
            };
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
        "wound" if graph.is_none() => "When another ally loses HP.",
        "wound" => "When another ally loses HP. Fully blocked hits do not count.",
        "hurt" => "When this unit loses HP.",
        "falls" => "When another ally dies.",
        "recovery" => "When another ally regains HP.",
        "shatter" => "When another ally loses its last Shield point.",
        _ => rules::effect_sentence(key),
    }
}
impl Card<'_> {
    pub fn paint(&self, ui: &mut Ui, p: &mut Probe, s: &mut Session, r: Rect) -> Action {
        theme::panel(
            ui,
            r,
            t::inspect_card_bg(),
            t::inspect_card_border(),
            t::inspect_card_radius(),
        );
        p.push_panel(r);
        let mut action = Action::None;
        let small = r.height() < t::card_short_height();
        let inner = r.shrink2(vec2(
            t::card_pad(),
            if small {
                t::well_inset()
            } else {
                t::card_inset()
            },
        ));
        let head = Rect::from_min_size(inner.min, vec2(inner.width(), t::touch_size()));
        let close = Rect::from_min_size(
            head.right_top() - vec2(t::touch_size(), 0.),
            Vec2::splat(t::touch_size()),
        );
        if theme::hud_button(ui, p, close, "close-inspect", "×", t::battle_ink(), true) {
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
            theme::title_font(if r.width() < t::narrow_card() {
                t::diagram_small()
            } else {
                t::card_title()
            }),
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
                (1., hp, ORB_HP, t::mono_ink(), false),
            ] {
                paint_orb(
                    ui.painter(),
                    title.right_center() + vec2(t::card_orb_x() + i * t::card_orb_pitch(), 0.),
                    t::note_size(),
                    ring,
                    &n.to_string(),
                    theme::font_bold(t::primary_size()),
                    ink,
                    underline,
                );
            }
        } else {
            theme::paint_text(
                ui,
                p,
                title.right_center() + vec2(t::card_charge_gap(), 0.),
                Align2::LEFT_CENTER,
                format!("on {}", self.info.label),
                theme::font_regular(t::note_size()),
                t::battle_sub(),
            );
        }
        if !self.wide && small && self.unit && self.graph.is_some() && !s.card_rules {
            theme::paint_text(
                ui,
                p,
                close.left_center() - vec2(t::section_gap(), 0.),
                Align2::RIGHT_CENTER,
                "Tap a node",
                theme::font_regular(t::note_size()),
                t::battle_sub(),
            );
        }
        let mut top = head.bottom();
        if self.unit {
            let beat = &s.f.beats()[self.moment.beat_index];
            let hits = beat
                .waves
                .iter()
                .flatten()
                .filter(|e| e.target == self.info.source_id && e.hp_delta != 0)
                .map(|e| {
                    let actor = s.f.report.details[&e.id].actor.unwrap_or(e.source);
                    format!("{} {:+}", s.f.unit(actor).hero_name, e.hp_delta)
                })
                .collect::<Vec<_>>();
            if !matches!(s.battle_inspect, Some(InspectTarget::Cast(_)))
                && !hits.is_empty()
                && s.battle.landed(self.moment.beat_index, s.battle_time)
            {
                theme::paint_text(
                    ui,
                    p,
                    pos2(inner.left(), top),
                    Align2::LEFT_TOP,
                    hits.join("  →  "),
                    theme::font_regular(t::note_size()),
                    t::battle_ink(),
                );
                top += t::card_title();
            }
        }
        if self.statuses.len() > 1 {
            let w = inner.width() / self.statuses.len() as f32;
            for (i, st) in self.statuses.iter().enumerate() {
                let key = &s.f.node(st.root).key;
                let selected = self.current.is_some_and(|c| c.id == st.id);
                let chip = Rect::from_min_size(
                    pos2(inner.left() + w * i as f32, top),
                    vec2(w - t::card_tab_gap(), t::touch_size()),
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
                        t::battle_sub()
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
            top += t::touch_size();
        } else if !self.wide && !small && !s.card_rules {
            theme::paint_text(
                ui,
                p,
                pos2(inner.left(), top),
                Align2::LEFT_TOP,
                "Tap a node",
                theme::font_regular(t::hint_size()),
                t::battle_sub(),
            );
            top += t::card_title();
        }
        if let Some(g) = self.graph {
            let first = if self.unit && g.owner == self.info.source_id && g.nodes.len() > 1 {
                1
            } else {
                0
            };
            let selected = s.card_key.get_or_insert_with(|| g.nodes[first].key.clone());
            let footer = Rect::from_min_max(
                pos2(
                    inner.left(),
                    inner.bottom()
                        - if small {
                            t::card_short_footer()
                        } else {
                            t::card_footer()
                        },
                ),
                inner.max,
            );
            let body = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), footer.top()));
            let toggle = Rect::from_min_size(
                footer.right_top() - vec2(t::toolbar_width(), 0.),
                vec2(t::toolbar_width(), t::touch_size()),
            );
            if theme::hud_button(
                ui,
                p,
                toggle,
                "card-rules",
                if s.card_rules { "Graph" } else { "Rules" },
                t::battle_ink(),
                true,
            ) {
                s.card_rules = !s.card_rules;
            }
            if s.card_rules {
                let lines = read::describe_lines_with_effects(
                    g,
                    !rules::entry_spec(&g.nodes[0].key).is_some_and(|e| e.is_trigger),
                );
                scroll_rules(ui, p, body, &lines, t::inspect_rule_font());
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
                Stroke::new(t::thin(), t::inspect_card_border()),
            );
            let node = g
                .nodes
                .iter()
                .find(|n| n.key == *selected)
                .unwrap_or(&g.nodes[first]);
            Ability {
                key: &node.key,
                amount: node.amount,
                graph: Some(g),
            }
            .paint(ui, p, footer, small, None);
        } else {
            theme::paint_text(
                ui,
                p,
                inner.center(),
                Align2::CENTER_CENTER,
                "No active ability or status.",
                theme::font_regular(t::hint_size()),
                t::battle_sub(),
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
    let margin = if area.width() >= t::diagram_medium_width() {
        t::diagram_margin()
    } else if area.width() >= t::narrow_card() {
        t::diagram_medium_margin()
    } else {
        t::diagram_small_margin()
    };
    let radius = if area.height() < t::diagram_short_height() {
        t::diagram_small()
    } else if area.width() >= t::diagram_large_width() && area.height() > t::diagram_large_height()
    {
        t::diagram_large()
    } else if area.width() >= t::narrow_card() {
        t::diagram_medium()
    } else {
        t::diagram_small()
    };
    let pitch = ((area.width() - margin * 2.) / span.x.max(1.))
        .clamp(t::diagram_min_pitch(), t::diagram_max_pitch());
    let width = (pitch * span.x + 2. * margin).max(area.width());
    let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area));
    egui::ScrollArea::horizontal()
        .id_salt("card-graph")
        .show(&mut sub, |ui| {
            let (view, _) = ui.allocate_exact_size(vec2(width, area.height()), Sense::hover());
            let mut layout = graph::layout_graph(view, spec);
            let rise = ((view.height()
                - 2. * radius
                - if pitch < t::diagram_short_pitch() {
                    t::diagram_narrow_pad()
                } else if view.height() < t::diagram_short_height() {
                    t::diagram_short_pad()
                } else {
                    t::diagram_pad()
                })
                / span.y.max(1.))
            .clamp(t::diagram_min_rise(), t::diagram_max_rise());
            layout.min_grid = min;
            layout.step = vec2(pitch, rise);
            layout.origin = view.center() - span * layout.step * 0.5;
            layout.radius = radius;
            let loc = |id| {
                let v = coords[&id];
                layout.grid_to_screen(v.x, v.y)
            };
            let mut drawing = spec.clone();
            drawing.name_space = Some((
                min.y,
                if pitch < t::diagram_short_pitch() {
                    t::diagram_name_pad()
                } else {
                    t::diagram_large()
                },
            ));
            graph::paint_graph_with_layout(ui, p, assets, view, &drawing, layout.clone());
            let size = if pitch < t::diagram_label_pitch()
                || rise < t::diagram_label_rise()
                || view.width() < t::narrow_card()
            {
                t::note_size()
            } else {
                t::body_size()
            };
            for node in &spec.graph.nodes {
                let at = loc(node.id);
                let hit = Rect::from_center_size(at, Vec2::splat(t::touch_size().max(radius * 2.)));
                let response =
                    theme::hit(ui, p, &format!("inspect-{}", node.key), hit, Sense::click());
                if response.clicked() || (wide && response.hovered()) || response.gained_focus() {
                    selected.clone_from(&node.key);
                }
                let above = coords[&node.id].y == min.y && span.y > 0.;
                let dy = (radius
                    + if pitch < t::diagram_short_pitch() {
                        t::diagram_name_gap()
                    } else {
                        t::body_size()
                    })
                    * if above { -1. } else { 1. };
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
                        leftmost: loc(parent).x <= view.left() + t::diagram_left_margin(),
                    }
                    .paint(ui, p);
                }
            }
            if let Some(n) = spec.graph.nodes.iter().find(|n| n.key == *selected) {
                ui.painter().circle_stroke(
                    loc(n.id),
                    radius + t::card_inset(),
                    Stroke::new(t::mark_width(), t::mono_ink()),
                );
            }
        });
}
fn scroll_rules(ui: &mut Ui, p: &mut Probe, body: Rect, lines: &[read::ReadLine], size: f32) {
    let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(t::section_gap())));
    egui::ScrollArea::vertical()
        .id_salt("card-text")
        .show(&mut sub, |ui| {
            let font = theme::font_regular(size);
            let width = ui.available_width() - t::card_pad();
            let h = theme::measure_read_lines(ui, width, lines, &font);
            let (area, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
            let mut text = Probe::default();
            text.push_panel(area);
            theme::paint_read_lines(ui, &mut text, area.min, width, lines, font, t::battle_ink());
            for item in text.text_rects {
                let (_, x, y, x1, y1, ..) = item;
                if body.contains_rect(Rect::from_min_max(pos2(x, y), pos2(x1, y1))) {
                    p.text_rects.push(item);
                }
            }
        });
}

/// A node on the shelf has no graph yet. Only placed nodes get contextual rule text.
pub struct Ability<'a> {
    pub key: &'a str,
    pub amount: u16,
    pub graph: Option<&'a Graph>,
}
impl Ability<'_> {
    pub fn paint(&self, ui: &Ui, p: &mut Probe, r: Rect, small: bool, outputs: Option<&str>) {
        let key = self.key;
        let label = name(key, self.amount);
        let rule = detail(self.graph, key);
        if let Some(list) = outputs {
            theme::panel(
                ui,
                r,
                t::inspect_card_bg(),
                theme::with_alpha(theme::key_color(key), t::preview_alpha()),
                t::corner(),
            );
            let inner = r.shrink2(vec2(t::card_pad(), t::slot_pad()));
            let title = theme::paint_text(
                ui,
                p,
                inner.left_top(),
                Align2::LEFT_TOP,
                label,
                theme::title_font(if small {
                    t::body_size()
                } else {
                    t::unit_title()
                }),
                theme::key_ink(key),
            );
            let size = if small {
                t::note_size()
            } else {
                t::hint_size()
            };
            let line = theme::paint_wrapped(
                ui,
                p,
                if small {
                    title.right_top() + vec2(t::section_gap(), 0.)
                } else {
                    title.left_bottom() + vec2(0., t::section_gap())
                },
                if small {
                    inner.right() - title.right() - t::section_gap()
                } else {
                    inner.width()
                },
                rule,
                theme::font_regular(size),
                t::paper(),
            );
            theme::paint_wrapped(
                ui,
                p,
                pos2(
                    inner.left(),
                    line.bottom().max(title.bottom()) + t::slot_pad(),
                ),
                inner.width(),
                list,
                theme::font_regular(size),
                t::quiet(),
            );
            return;
        }
        theme::paint_text(
            ui,
            p,
            r.left_top() + vec2(0., t::ability_title_y()),
            Align2::LEFT_CENTER,
            label,
            theme::font_bold(t::primary_size()),
            theme::key_ink(key),
        );
        theme::paint_wrapped(
            ui,
            p,
            r.left_top() + vec2(0., t::ability_rule_y()),
            r.width(),
            rule,
            theme::font_regular(if small || r.width() < t::narrow_card() {
                t::note_size()
            } else {
                t::hint_size()
            }),
            t::battle_ink(),
        );
    }
}
pub fn rules_sheet(ui: &mut Ui, s: &mut Session, p: &mut Probe, r: Rect) {
    let g = s.run.graph(&s.f);
    let lines = read::describe_lines_with_effects(&g, false);
    let wide = r.width() > t::editor_wide();
    let sheet = Rect::from_center_size(
        r.center(),
        vec2(r.width().min(t::read_width() * 2.), r.height()),
    );
    theme::panel(
        ui,
        sheet,
        t::inspect_card_bg(),
        t::inspect_card_border(),
        t::inspect_card_radius(),
    );
    let inner = sheet.shrink(t::card_pad());
    let head = Rect::from_min_size(inner.min, vec2(inner.width(), t::touch_size()));
    theme::paint_text(
        ui,
        p,
        head.left_center(),
        Align2::LEFT_CENTER,
        "Rules",
        theme::font_bold(t::heading_size()),
        t::paper(),
    );
    if theme::button(
        ui,
        p,
        Rect::from_min_size(
            head.right_top() - vec2(t::toolbar_width(), 0.),
            vec2(t::toolbar_width(), t::touch_size()),
        ),
        "close-read",
        "Done",
        t::paper(),
        true,
        false,
    ) {
        s.read_open = false;
    }
    let body = Rect::from_min_max(head.left_bottom(), inner.max);
    let mut well = body;
    let mut text = body;
    if wide {
        well.max.x = body.center().x;
        text.min.x = body.center().x;
    } else {
        well.max.y = well.min.y + (body.height() * 0.38).min(t::shop_graph_height());
        text.min.y = well.bottom();
    }
    crate::fusion::display(ui, s, p, well, &g);
    scroll_rules(
        ui,
        p,
        text,
        &lines,
        if wide { t::read_font() } else { t::note_size() },
    );
}
