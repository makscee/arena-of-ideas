//! The offer, the prepared pair and the confirmed team share the editor's unit cards.
use crate::{
    Session,
    battle::{BATTLE_UNITS, UnitSlotInfo},
    fusion,
    model::Screen,
    theme::{self, Probe, tokens as t},
};
use arena::unit_visual::{ORB_HP, ORB_PWR, ORB_PWR_TEXT, paint_orb};
use arena_core::{constellation::SourceId, tier_one::Slot};
use bevy_egui::egui::{Align2, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

pub const DIGGER: UnitSlotInfo = UnitSlotInfo {
    source_id: SourceId(4),
    slot: Slot(0, 2),
    hero_name: "Digger",
};
pub fn info(id: SourceId) -> UnitSlotInfo {
    if id == DIGGER.source_id {
        DIGGER
    } else {
        *crate::battle::unit_info_for_source(id).unwrap()
    }
}

// A short landscape shop has room for two portrait rows, but not two
// labelled trees. Keep amounts next to the compact, tappable diagrams.
fn short_shop(area: Rect) -> bool {
    area.width() >= 480. && area.height() < 400.
}

fn summary(
    ui: &mut Ui,
    s: &mut Session,
    p: &mut Probe,
    area: Rect,
    g: &arena_core::constellation::Graph,
) {
    let labels = Rect::from_min_max(pos2(area.right() - t::unit_width(), area.top()), area.max);
    let well = Rect::from_min_max(area.min, labels.left_bottom());
    let mut spec = crate::graph::GraphSpec::compact(g);
    spec.max_compact_scale = 1.65;
    crate::graph::paint_graph(ui, p, &mut s.assets, well, &spec);

    let count = g.nodes.len() as f32;
    let step = (labels.height() / count).min(t::small_header());
    p.push_panel(labels);
    for (i, node) in g.nodes.iter().enumerate() {
        let y = labels.center().y + (i as f32 - (count - 1.) * 0.5) * step;
        theme::paint_text(
            ui,
            p,
            pos2(labels.left(), y),
            Align2::LEFT_CENTER,
            crate::card::name(&node.key, node.amount),
            theme::font_bold(t::hint_size()),
            theme::key_ink(&node.key),
        );
    }
    p.pop_panel();
}

pub fn header(ui: &mut Ui, s: &mut Session, p: &mut Probe, body: Rect, screen: Screen) -> Rect {
    let (title, hint) = match screen {
        Screen::Ready => ("Team", "Front ally first"),
        Screen::Scale => ("Scale", ""),
        Screen::Next => ("Shop", "Next round"),
        _ => ("Shop", ""),
    };
    let top = Rect::from_min_size(body.min, vec2(body.width(), t::section_height()));
    let content = Rect::from_min_max(pos2(body.left(), top.bottom() + t::section_gap()), body.max);
    let short = screen != Screen::Scale && short_shop(content);
    if short && s.shop_inspect.is_some() {
        // Use the entire viewport for the card so its footer clears the bottom node.
        return body.expand(t::page_pad());
    }
    let label = theme::paint_text(
        ui,
        p,
        top.left_center(),
        Align2::LEFT_CENTER,
        title,
        theme::font_bold(t::heading_size()),
        t::paper(),
    );
    if short || body.width() > t::editor_wide() {
        theme::paint_text(
            ui,
            p,
            label.right_center() + vec2(t::section_gap(), 0.),
            Align2::LEFT_CENTER,
            if short { "Tap to inspect" } else { hint },
            theme::font_regular(t::body_size()),
            t::quiet(),
        );
    }
    for (i, (id, name)) in [("reset", "Reset"), ("credits", "Credits"), ("tune", "Tune")]
        .into_iter()
        .enumerate()
    {
        let w = t::toolbar_width();
        let r = Rect::from_min_size(
            top.right_top() - vec2(w + (w + t::section_gap()) * i as f32, 0.),
            vec2(w, t::touch_size()),
        );
        if theme::button(ui, p, r, id, name, t::paper(), true, false) {
            match id {
                "tune" => s.tune = true,
                "credits" => s.credits_open = true,
                _ => {
                    s.shop_inspect = None;
                    s.run = crate::model::Run::fresh(&s.f);
                    s.clear_fusion_ephemeral();
                }
            }
        }
    }
    content
}

pub fn stats(ui: &Ui, unit: UnitSlotInfo, at: Pos2, radius: f32) {
    for (sign, n, ring, ink, power) in [
        (-1., unit.entry().power, ORB_PWR, ORB_PWR_TEXT, true),
        (1., unit.entry().health, ORB_HP, t::mono_ink(), false),
    ] {
        let orb = t::small_size().min(radius * t::unit_orb_scale());
        paint_orb(
            ui.painter(),
            at + vec2(sign, 1.) * radius * t::unit_orb_offset(),
            orb,
            ring,
            &n.to_string(),
            theme::font_bold(t::hint_size()),
            ink,
            power,
        );
    }
}
pub fn portrait(
    ui: &mut Ui,
    s: &mut Session,
    p: &mut Probe,
    r: Rect,
    unit: UnitSlotInfo,
    choice: Option<bool>,
) -> bool {
    let key = if unit == DIGGER { "hurt" } else { "wound" };
    let selected = choice == Some(true);
    let alpha = if choice == Some(false) {
        t::preview_alpha()
    } else {
        1.
    };
    let narrow = r.height() < t::parent_height();
    let response = choice.map(|_| theme::hit(ui, p, key, r, Sense::click()));
    let col = theme::key_ink(unit.ability());
    let border = if selected {
        t::choice()
    } else if choice.is_none() {
        theme::with_alpha(col, t::hover_border_alpha())
    } else {
        t::rule_line()
    };
    ui.painter().rect_stroke(
        r,
        t::corner(),
        Stroke::new(if selected { t::mark_width() } else { t::thin() }, border),
        StrokeKind::Inside,
    );
    if let Some(resp) = &response {
        theme::focus_ring(ui, r, t::corner(), resp);
    }
    p.push_panel(r);
    let pad = t::section_gap();
    let radius = if narrow {
        t::portrait_small().min(r.height() * t::unit_short_scale())
    } else {
        t::portrait_radius().min(r.width() * t::unit_max_scale())
    };
    let at = if narrow {
        r.left_center() + vec2(radius + pad, 0.)
    } else {
        r.center() - vec2(0., if choice.is_some() { pad } else { 0. })
    };
    s.portraits.push((unit.source_id, at, radius, alpha));
    stats(ui, unit, at, radius);
    let x = if narrow {
        (at.x + radius + r.right()) * 0.5
    } else {
        r.center().x
    };
    let y = if narrow {
        r.center().y - t::heading_size()
    } else {
        r.top() + t::heading_size()
    };
    let sz = if narrow {
        t::hint_size()
    } else {
        t::unit_title().min(r.width() / 6.)
    };
    theme::paint_text(
        ui,
        p,
        pos2(x, y),
        Align2::CENTER_CENTER,
        unit.hero_name,
        theme::title_font(sz),
        theme::with_alpha(col, alpha),
    );
    let y = if narrow {
        r.center().y
    } else {
        r.bottom() - t::intro_height()
    };
    if choice.is_some() {
        theme::paint_text(
            ui,
            p,
            pos2(x, y),
            Align2::CENTER_CENTER,
            crate::rules::display_name(key),
            theme::font_bold(t::hint_size()),
            if selected { t::choice() } else { t::quiet() },
        );
        theme::paint_text(
            ui,
            p,
            pos2(x, y + t::heading_size()),
            Align2::CENTER_CENTER,
            if selected { "kept" } else { "tap to keep" },
            theme::font_regular(t::note_size()),
            if selected { t::choice() } else { t::quiet() },
        );
    }
    p.pop_panel();
    response.is_some_and(|resp| resp.clicked())
}
fn inspect_target(
    ui: &mut Ui,
    s: &mut Session,
    p: &mut Probe,
    area: Rect,
    id: SourceId,
    kind: &str,
) {
    let resp = theme::hit(
        ui,
        p,
        &format!("shop-{kind}-{}", id.0),
        area,
        Sense::click(),
    );
    theme::focus_ring(ui, area, t::corner(), &resp);
    if resp.clicked() {
        s.shop_inspect = Some(id);
        s.inspection = Default::default();
    }
}

pub fn show(ui: &mut Ui, s: &mut Session, p: &mut Probe, area: Rect) {
    if let Some(id) = s.shop_inspect {
        let unit = info(id).entry();
        let graph = if id == BATTLE_UNITS[0].source_id {
            s.f.graph(id).clone()
        } else if s.run.screen == Screen::Shop && id == BATTLE_UNITS[1].source_id {
            s.f.support()
        } else {
            s.run.graph(&s.f)
        };
        let card = crate::card::Card {
            title: unit.hero,
            ink: theme::key_ink(unit.ability),
            stats: Some((unit.power, unit.health)),
            subtitle: unit.house(),
            graph: Some(crate::graph::GraphSpec::full(&graph)),
            statuses: &[],
            current: None,
            ended: None,
            wide: area.width() > t::editor_wide(),
        };
        if matches!(
            card.paint(ui, p, &mut s.assets, &mut s.inspection, area),
            crate::card::Action::Close
        ) {
            s.shop_inspect = None;
        }
        return;
    }
    let ready = s.run.screen == Screen::Ready;
    let next = s.run.screen == Screen::Next;
    let built = ready || next;
    let wide = area.width() > t::editor_wide();
    let pad = t::section_gap();
    let w = area.width().min(if wide {
        t::side_max_width() * 3.
    } else {
        t::editor_wide()
    });
    let area = Rect::from_center_size(area.center(), vec2(w, area.height()));
    let action = Rect::from_min_size(
        area.left_bottom() - vec2(0., t::section_height()),
        vec2(w, t::section_height()),
    );
    let offer = if built && ready {
        if s.run.matches_recorded(&s.f) {
            "Grants on Ally Hurt".into()
        } else {
            "Only the guided build has a recorded fight.".into()
        }
    } else {
        let from = s.f.amount_for_key("shot", s.run.bought, s.run.fourth_copy);
        if !next && s.run.bought || next && s.run.fourth_copy {
            format!("Passer · Missile {from} · stacked")
        } else {
            format!(
                "Passer · Missile {from} → {} · {} gold",
                from + 1,
                s.f.offer.cost
            )
        }
    };
    let head = Rect::from_min_size(area.min, vec2(w, t::small_header()));
    theme::paint_text(
        ui,
        p,
        head.center(),
        Align2::CENTER_CENTER,
        offer,
        theme::font_regular(t::hint_size()),
        t::paper(),
    );
    let body = Rect::from_min_max(
        head.left_bottom() + vec2(0., pad),
        action.right_top() - vec2(0., pad),
    );
    let hero = if built && !s.run.ally {
        DIGGER
    } else {
        BATTLE_UNITS[1]
    };
    if short_shop(area) {
        let units = if built {
            [BATTLE_UNITS[0], hero]
        } else {
            [BATTLE_UNITS[1], DIGGER]
        };
        let row = (body.height() - pad) * 0.5;
        let edge = body.left() + t::unit_width() + 2. * pad;
        for (i, unit) in units.into_iter().enumerate() {
            let r = Rect::from_min_size(body.min + vec2(0., i as f32 * (row + pad)), vec2(w, row));
            let tile = Rect::from_min_max(r.min, pos2(edge, r.bottom()));
            portrait(ui, s, p, tile, unit, None);
            if !built {
                let g = if unit == DIGGER {
                    s.f.donor(s.run.bought)
                } else {
                    s.f.support()
                };
                let well = Rect::from_min_max(tile.right_top(), r.max);
                summary(ui, s, p, well, &g);
            }
            inspect_target(
                ui,
                s,
                p,
                if built { tile } else { r },
                unit.source_id,
                "unit",
            );
        }
        if built {
            let well = Rect::from_min_max(pos2(edge + pad, body.top()), body.max);
            summary(ui, s, p, well, &s.run.graph(&s.f));
            inspect_target(ui, s, p, well, hero.source_id, "graph");
        }
    } else if built {
        let row = if wide {
            t::parent_height()
        } else {
            t::parent_phone()
        };
        for (i, unit) in [BATTLE_UNITS[0], hero].into_iter().enumerate() {
            let span = (w - pad) * 0.5;
            let r = Rect::from_min_size(
                body.min + vec2((span + pad) * i as f32, 0.),
                vec2(span, row),
            );
            portrait(ui, s, p, r, unit, None);
            inspect_target(ui, s, p, r, unit.source_id, "unit");
        }
        let well = Rect::from_min_max(body.min + vec2(0., row + pad), body.max);
        fusion::display(ui, s, p, well, &s.run.graph(&s.f));
        inspect_target(ui, s, p, well, hero.source_id, "graph");
    } else {
        for (i, (unit, g)) in [
            (BATTLE_UNITS[1], s.f.support()),
            (DIGGER, s.f.donor(s.run.bought)),
        ]
        .into_iter()
        .enumerate()
        {
            let span = if wide {
                vec2((body.width() - pad) * 0.5, body.height())
            } else {
                vec2(body.width(), (body.height() - pad) * 0.5)
            };
            let r = Rect::from_min_size(
                body.min
                    + if wide {
                        vec2((span.x + pad) * i as f32, 0.)
                    } else {
                        vec2(0., (span.y + pad) * i as f32)
                    },
                span,
            );
            let portrait_r = if wide {
                Rect::from_min_size(r.min, vec2(span.x, t::parent_height()))
            } else {
                Rect::from_center_size(
                    pos2(r.left() + t::unit_width() * 0.32, r.center().y),
                    vec2(t::unit_width() * t::shop_unit_scale(), t::parent_height()),
                )
            };
            portrait(ui, s, p, portrait_r, unit, None);
            let area = if wide {
                Rect::from_min_max(portrait_r.left_bottom(), r.max)
            } else {
                Rect::from_min_max(pos2(portrait_r.right() + pad, r.top()), r.max)
            };
            fusion::display(ui, s, p, area, &g);
            inspect_target(ui, s, p, r, unit.source_id, "unit");
        }
    }
    let (id, label, secondary) = match s.run.screen {
        Screen::Ready if s.run.matches_recorded(&s.f) => ("fight", "Fight", None),
        Screen::Ready => (
            "use-recorded",
            "Guided build",
            Some(("edit-again", "Edit again")),
        ),
        Screen::Next if s.run.fourth_copy => ("replay", "Replay", None),
        Screen::Next => ("stack-next", "Stack copy", Some(("replay", "Replay"))),
        _ if s.run.bought => ("fuse", "Fuse", None),
        _ => ("buy", "Stack third copy", None),
    };
    let mut primary = action;
    if let Some((id, label)) = secondary {
        let mut r = action;
        r.max.x = action.center().x - pad * 0.5;
        primary.min.x = action.center().x + pad * 0.5;
        if theme::button(ui, p, r, id, label, t::paper(), true, false) {
            if id == "replay" {
                s.play(true)
            } else {
                s.run.edit_again()
            }
        }
    }
    if theme::button(ui, p, primary, id, label, t::choice(), true, true) {
        match id {
            "fight" => s.play(false),
            "replay" => s.play(true),
            "stack-next" => s.run.fourth_copy = true,
            "use-recorded" => s.run.use_recorded_build(&s.f),
            "fuse" => {
                s.run.edit(&s.f);
                s.clear_fusion_ephemeral();
            }
            _ => s.run.buy(),
        }
    }
}
