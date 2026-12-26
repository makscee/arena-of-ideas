//! An inspection sheet with fixed controls. Only the graph or rules can scroll.
use super::{
    Session,
    battle::{BattleMoment, InspectTarget, UnitSlotInfo},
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

pub fn together(
    key: &str,
    dirs: impl Iterator<Item = arena_core::constellation::Direction>,
) -> Option<&'static str> {
    (key == "shield"
        && dirs
            .filter(|d| *d != arena_core::constellation::Direction::Up)
            .count()
            == 2)
        .then_some("On block, ↓ and → fire together.")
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
        let ended = self
            .current
            .filter(|st| !self.unit && self.moment.spent_statuses.contains(st))
            .map(|st| spent_effect(&s.f, self.moment.beat_index, st));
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
                format!("on {}", self.info.hero_name),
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
        if self.statuses.len() > 1 || (self.unit && !self.statuses.is_empty()) {
            // Keep the landscape sheet's close target clear without taking
            // any more height from the scrollable diagram.
            let right = if r.width() > r.height() && top < close.bottom() + t::card_tab_gap() {
                close.left()
            } else {
                inner.right()
            };
            let w = (right - inner.left()) / self.statuses.len() as f32;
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
                    &if self.moment.spent_statuses.contains(st) {
                        format!("{} ×", rules::display_name(key))
                    } else {
                        name(key, st.charges)
                    },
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
                let lines = if let Some(text) = ended {
                    vec![read::ReadLine {
                        depth: 0,
                        text: text.into(),
                    }]
                } else {
                    read::describe_lines_with_effects(
                        g,
                        !rules::entry_spec(&g.nodes[0].key).is_some_and(|e| e.is_trigger),
                    )
                };
                scroll_rules(ui, p, body, &lines, t::inspect_rule_font());
            } else {
                let mut spec = GraphSpec::full(g);
                spec.active = &self.moment.active;
                spec.quiet_edges = &self.moment.blocking;
                if ended.is_some() {
                    spec.spent = std::slice::from_ref(&g.nodes[0].id);
                    spec.active = &[];
                } else {
                    spec.armed = &self.moment.armed;
                }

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
            footer_detail(ui, p, footer, small, node, g, ended);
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
    let width = area.width();
    let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area));
    egui::ScrollArea::both()
        .id_salt("card-graph")
        .show(&mut sub, |ui| {
            let height = area.height().max(t::touch_size() * 4.);
            let (view, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let grid = graph::grid::Grid::display(view, spec.graph);
            let radius = grid.radius;
            let scene = graph::tree::paint(
                ui,
                p,
                assets,
                spec,
                &grid,
                &graph::tree::View {
                    interactive: true,
                    ..Default::default()
                },
            );
            for node in &spec.graph.nodes {
                let at = scene.at[&node.key];
                let hit = Rect::from_center_size(at, Vec2::splat(t::touch_size().max(radius * 2.)));
                let response =
                    theme::hit(ui, p, &format!("inspect-{}", node.key), hit, Sense::click());
                if response.clicked() || (wide && response.hovered()) || response.gained_focus() {
                    selected.clone_from(&node.key);
                }
            }
            if let Some(n) = spec.graph.nodes.iter().find(|n| n.key == *selected) {
                let at = scene.at[&n.key];
                let stroke = Stroke::new(t::mark_width(), t::mono_ink());
                if rules::entry_spec(&n.key).is_some_and(|e| e.is_trigger) {
                    graph::paint_diamond(
                        ui,
                        at,
                        grid.diamond + t::card_inset(),
                        egui::Color32::TRANSPARENT,
                        stroke,
                    );
                } else {
                    ui.painter()
                        .circle_stroke(at, radius + t::card_inset(), stroke);
                }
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

fn spent_effect(f: &crate::model::Fixture, beat: usize, st: &Status) -> &'static str {
    // A grant can disappear with its bearer in the same settlement. Only
    // attribute damage to it when the report records a consumption.
    let consumed = f.beats()[beat]
        .waves
        .iter()
        .flatten()
        .flat_map(|event| &event.consumed)
        .any(|cost| cost.status == st.id);
    match (f.node(st.root).key.as_str(), consumed) {
        ("expose", true) => "Doubled the hit. Expose has ended.",
        ("expose", false) => "The bearer fell before Expose doubled a hit.",
        ("shield", false) => "The bearer fell before Shield blocked damage.",
        _ => "This effect has ended.",
    }
}

fn footer_detail(
    ui: &Ui,
    p: &mut Probe,
    r: Rect,
    small: bool,
    node: &arena_core::constellation::Node,
    g: &Graph,
    ended: Option<&str>,
) {
    let key = &node.key;
    let (label, mut rule) = if let Some(text) = ended {
        (
            format!("{} · spent", rules::display_name(key)),
            text.to_owned(),
        )
    } else {
        (
            name(key, node.amount),
            rules::effect_sentence(key, node.amount),
        )
    };
    if let Some(line) = together(
        key,
        g.nodes
            .iter()
            .filter_map(|n| n.parent.filter(|(id, _)| *id == node.id).map(|(_, d)| d)),
    ) {
        rule.push(' ');
        rule += line;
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
pub fn rules_sheet(ui: &mut Ui, s: &mut Session, p: &mut Probe, r: Rect) {
    // Use the editor's exact placement order, even when the draft is
    // equivalent to the recorded build with a different sibling order.
    let editor = s.f.editor(s.run.current_draft()).unwrap();
    let g = editor.graph();
    let lines = s.editor.preview.rules(g);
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
        well.max.y = well.min.y
            + (body.height() * 0.43)
                .max(t::scale_short_min())
                .min(t::shop_graph_height());
        text.min.y = well.bottom();
    }
    crate::fusion::display(ui, s, p, well, g);
    scroll_rules(
        ui,
        p,
        text,
        &lines,
        if wide { t::read_font() } else { t::note_size() },
    );
}

#[test]
fn spent_descriptions_follow_actual_consumption() {
    for (crowd, beat, expected) in [
        (false, 5, "Doubled the hit"),
        (true, 1, "before Shield"),
        (true, 10, "before Expose"),
    ] {
        let f = crate::model::Fixture::scenario(crowd);
        let b = crate::battle::BattleEngine::compile(&f);
        let m = b.moment_at(b.beat_focus_time(beat));
        assert!(spent_effect(&f, beat, &m.spent_statuses[0]).contains(expected));
    }
}
