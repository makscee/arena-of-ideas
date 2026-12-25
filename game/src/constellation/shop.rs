//! Shop 01 and Next Shop 02 screens.
use super::Session;
use super::graph::{self, GraphSpec};
use super::rules;
use super::theme::{self, Probe};
use bevy_egui::egui::{Align2, Rect, Ui, pos2, vec2};

pub fn show_shop(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    let cost = s.f.offer.cost;
    let copies = s.f.offer.copies;
    let bought = s.run.bought;
    let wide = bounds.width() >= 720.0;

    if wide {
        let gap = 14.0;
        let left_w = (bounds.width() * 0.42).clamp(320.0, 410.0);
        let left = Rect::from_min_size(bounds.min, vec2(left_w, bounds.height()));
        let right = Rect::from_min_max(pos2(left.right() + gap, bounds.top()), bounds.max);

        paint_offer_column(ui, s, probe, left, cost, copies, bought);
        paint_prepared_units(ui, s, probe, right, bought, true);
    } else {
        let pad = 8.0;
        let cta_h = 48.0;
        let offer_h = if bounds.height() < 540.0 {
            104.0
        } else {
            118.0
        };
        let offer_r = Rect::from_min_size(bounds.min, vec2(bounds.width(), offer_h));
        paint_offer_card(ui, s, probe, offer_r, cost, copies, bought);

        let cta_r = Rect::from_min_size(
            pos2(bounds.left(), bounds.bottom() - cta_h),
            vec2(bounds.width(), cta_h),
        );
        let units_r = Rect::from_min_max(
            pos2(bounds.left(), offer_r.bottom() + pad),
            pos2(bounds.right(), cta_r.top() - pad),
        );
        paint_prepared_units(ui, s, probe, units_r, bought, false);

        if bought {
            if theme::button(
                ui,
                probe,
                cta_r,
                "fuse",
                "Fuse prepared units",
                theme::HEAL,
                true,
                true,
            ) {
                s.run.edit(&s.f);
                s.clear_fusion_ephemeral();
            }
        } else if theme::button(
            ui,
            probe,
            cta_r,
            "buy",
            &format!("Stack third copy · {cost}g"),
            theme::GOLD,
            true,
            true,
        ) {
            s.run.buy();
        }
    }
}

fn paint_offer_column(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    cost: u8,
    copies: u8,
    bought: bool,
) {
    let offer_r = Rect::from_min_size(area.min, vec2(area.width(), 158.0));
    paint_offer_card(ui, s, probe, offer_r, cost, copies, bought);

    let note_r = Rect::from_min_max(
        pos2(area.left(), offer_r.bottom() + 12.0),
        pos2(area.right(), area.bottom() - 62.0),
    );
    theme::panel(ui, note_r, theme::FIELD_BG, theme::BORDER, 10.0);
    let guide = if bought {
        "Triple unlocked. Fuse After Strike and Ally Hurt into one constellation, keeping one trigger and placing all five abilities."
    } else {
        "Buy the third Missile copy to upgrade Missile from 1 to 2 and unlock fusion for your two prepared units."
    };
    theme::paint_wrapped(
        ui,
        probe,
        note_r.min + vec2(14.0, 14.0),
        note_r.width() - 28.0,
        guide,
        theme::font_regular(13.5),
        theme::MUTED,
    );

    let cta_r = Rect::from_min_size(
        pos2(area.left(), area.bottom() - 50.0),
        vec2(area.width(), 50.0),
    );
    if bought {
        if theme::button(
            ui,
            probe,
            cta_r,
            "fuse",
            "Fuse prepared units",
            theme::HEAL,
            true,
            true,
        ) {
            s.run.edit(&s.f);
            s.clear_fusion_ephemeral();
        }
    } else if theme::button(
        ui,
        probe,
        cta_r,
        "buy",
        &format!("Stack third copy · {cost}g"),
        theme::GOLD,
        true,
        true,
    ) {
        s.run.buy();
    }
}

fn paint_offer_card(
    ui: &mut Ui,
    s: &Session,
    probe: &mut Probe,
    r: Rect,
    cost: u8,
    copies: u8,
    bought: bool,
) {
    theme::panel(
        ui,
        r,
        theme::PANEL,
        if bought { theme::HEAL } else { theme::GOLD },
        10.0,
    );
    let cx = r.center().x;
    let tight = r.height() < 134.0;
    theme::paint_text(
        ui,
        probe,
        pos2(r.left() + 12.0, r.top() + if tight { 16.0 } else { 20.0 }),
        Align2::LEFT_CENTER,
        "Shop · 01",
        theme::font_bold(13.5),
        theme::GOLD,
    );
    theme::paint_text(
        ui,
        probe,
        pos2(r.right() - 12.0, r.top() + if tight { 16.0 } else { 20.0 }),
        Align2::RIGHT_CENTER,
        format!("{} gold", if bought { 0 } else { cost }),
        theme::font_bold(13.5),
        if bought { theme::MUTED } else { theme::GOLD },
    );
    theme::paint_text(
        ui,
        probe,
        pos2(cx, r.top() + if tight { 44.0 } else { 56.0 }),
        Align2::CENTER_CENTER,
        if bought {
            "Fusion unlocked"
        } else {
            "Third copy · Missile"
        },
        theme::font_bold(if tight { 16.0 } else { 18.0 }),
        if bought { theme::HEAL } else { theme::TEXT },
    );
    let total = copies + u8::from(bought);
    let missile_amt = s.f.donor(bought).nodes[2].amount;
    theme::paint_text(
        ui,
        probe,
        pos2(cx, r.top() + if tight { 70.0 } else { 88.0 }),
        Align2::CENTER_CENTER,
        format!("{total}/3 copies · Lv {total} · Missile {missile_amt}"),
        theme::font_regular(13.0),
        theme::TEXT,
    );
    theme::paint_text(
        ui,
        probe,
        pos2(cx, r.top() + if tight { 94.0 } else { 116.0 }),
        Align2::CENTER_CENTER,
        if bought {
            "One ready triple"
        } else {
            "Stack to upgrade Missile to 2"
        },
        theme::font_regular(12.5),
        theme::MUTED,
    );
}

fn paint_prepared_units(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    bought: bool,
    wide: bool,
) {
    theme::paint_text(
        ui,
        probe,
        pos2(area.left() + 2.0, area.top() + 10.0),
        Align2::LEFT_CENTER,
        "Prepared units",
        theme::font_bold(13.5),
        theme::MUTED,
    );
    let cards_area = Rect::from_min_max(pos2(area.left(), area.top() + 24.0), area.max);
    let gap = 8.0;
    let card_w = (cards_area.width() - gap) * 0.5;
    let pair = [
        (s.f.donor(bought), "Expose + Missile"),
        (s.f.support(), "Shield + Thorns + Heal"),
    ];
    for (i, (g, sub)) in pair.iter().enumerate() {
        let card = Rect::from_min_size(
            pos2(
                cards_area.left() + i as f32 * (card_w + gap),
                cards_area.top(),
            ),
            vec2(card_w, cards_area.height()),
        );
        theme::panel(ui, card, theme::FIELD_BG, theme::BORDER, 10.0);
        theme::paint_text(
            ui,
            probe,
            pos2(card.center().x, card.top() + 20.0),
            Align2::CENTER_CENTER,
            rules::display_name(&g.nodes[0].key),
            theme::font_bold(14.0),
            theme::GOLD,
        );
        let graph_area = Rect::from_min_max(
            pos2(card.left() + 6.0, card.top() + 34.0),
            pos2(card.right() - 6.0, card.bottom() - 28.0),
        );
        let mut spec = if wide
            && graph_area.width() >= graph::full_min_width(g)
            && graph_area.height() >= 240.0
        {
            GraphSpec::full(g)
        } else {
            GraphSpec::compact(g)
        };
        spec.edge_captions = false;
        graph::paint_graph(ui, probe, &mut s.assets, graph_area, &spec);
        theme::paint_text(
            ui,
            probe,
            pos2(card.center().x, card.bottom() - 14.0),
            Align2::CENTER_CENTER,
            *sub,
            theme::font_regular(if card.width() < 165.0 { 10.5 } else { 12.0 }),
            theme::MUTED,
        );
    }
}

pub fn show_next(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    let g = s.run.graph(&s.f);
    let wide = bounds.width() >= 720.0;

    if wide {
        let gap = 14.0;
        let left_w = bounds.width() * 0.58;
        let left = Rect::from_min_size(bounds.min, vec2(left_w, bounds.height()));
        let right = Rect::from_min_max(pos2(left.right() + gap, bounds.top()), bounds.max);

        theme::panel(ui, left, theme::FIELD_BG, theme::BORDER, 10.0);
        theme::paint_text(
            ui,
            probe,
            pos2(left.left() + 14.0, left.top() + 22.0),
            Align2::LEFT_CENTER,
            "Next shop · 02",
            theme::font_bold(17.0),
            theme::GOLD,
        );
        theme::paint_text(
            ui,
            probe,
            pos2(left.right() - 14.0, left.top() + 22.0),
            Align2::RIGHT_CENTER,
            "Ally Hurt · Support · 4 / 1",
            theme::font_regular(13.5),
            theme::TEXT,
        );
        let graph_area = Rect::from_min_max(
            pos2(left.left() + 10.0, left.top() + 42.0),
            pos2(left.right() - 10.0, left.bottom() - 10.0),
        );
        let spec = GraphSpec::full(&g);
        graph::paint_graph(ui, probe, &mut s.assets, graph_area, &spec);

        let stack_card = Rect::from_min_size(right.min, vec2(right.width(), 156.0));
        theme::panel(
            ui,
            stack_card,
            theme::PANEL,
            if s.run.fourth_copy {
                theme::HEAL
            } else {
                theme::GOLD
            },
            10.0,
        );
        theme::paint_text(
            ui,
            probe,
            pos2(stack_card.left() + 14.0, stack_card.top() + 24.0),
            Align2::LEFT_CENTER,
            if s.run.fourth_copy {
                "Fourth copy stacked · 0 gold"
            } else {
                "Fourth copy · Missile"
            },
            theme::font_bold(15.0),
            if s.run.fourth_copy {
                theme::HEAL
            } else {
                theme::TEXT
            },
        );
        theme::paint_wrapped(
            ui,
            probe,
            pos2(stack_card.left() + 14.0, stack_card.top() + 44.0),
            stack_card.width() - 28.0,
            "Upgrading Missile in Shop 02 never rewrites the recorded replay from Battle 01.",
            theme::font_regular(13.0),
            theme::MUTED,
        );
        let stack_btn = Rect::from_min_size(
            pos2(stack_card.left() + 14.0, stack_card.bottom() - 56.0),
            vec2(stack_card.width() - 28.0, 44.0),
        );
        if theme::button(
            ui,
            probe,
            stack_btn,
            "stack-next",
            if s.run.fourth_copy {
                "Missile stacked to 3"
            } else {
                "Stack Missile to 3 · 2g"
            },
            theme::HEAL,
            !s.run.fourth_copy,
            !s.run.fourth_copy,
        ) {
            s.run.fourth_copy = true;
        }

        let replay_card =
            Rect::from_min_max(pos2(right.left(), stack_card.bottom() + 12.0), right.max);
        theme::panel(ui, replay_card, theme::PANEL, theme::BORDER, 10.0);
        theme::paint_text(
            ui,
            probe,
            pos2(replay_card.left() + 14.0, replay_card.top() + 24.0),
            Align2::LEFT_CENTER,
            "Last fight · Seed 177",
            theme::font_bold(15.0),
            theme::GOLD,
        );
        theme::paint_wrapped(
            ui,
            probe,
            pos2(replay_card.left() + 14.0, replay_card.top() + 48.0),
            replay_card.width() - 28.0,
            "Missile 2 spent Expose 1 for 4 damage. Attacker left at 2 HP.",
            theme::font_regular(13.5),
            theme::TEXT,
        );
        let replay_btn = Rect::from_min_size(
            pos2(replay_card.left() + 14.0, replay_card.bottom() - 62.0),
            vec2(replay_card.width() - 28.0, 48.0),
        );
        if theme::button(
            ui,
            probe,
            replay_btn,
            "replay",
            "Replay last fight",
            theme::GOLD,
            true,
            true,
        ) {
            s.play(true);
        }
    } else {
        let tight = bounds.height() < 540.0;
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, bounds.top() + 14.0),
            Align2::CENTER_CENTER,
            "Next shop · 02",
            theme::font_bold(17.0),
            theme::GOLD,
        );
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, bounds.top() + 36.0),
            Align2::CENTER_CENTER,
            "Ally Hurt · Support · 4 / 1",
            theme::font_regular(13.0),
            theme::TEXT,
        );
        let replay_r = Rect::from_min_size(
            pos2(bounds.left(), bounds.bottom() - 48.0),
            vec2(bounds.width(), 48.0),
        );
        let summary_y = replay_r.top() - 18.0;
        let stack_r = Rect::from_min_size(
            pos2(bounds.left(), summary_y - 16.0 - 44.0),
            vec2(bounds.width(), 44.0),
        );
        let graph_panel = Rect::from_min_max(
            pos2(bounds.left(), bounds.top() + 52.0),
            pos2(bounds.right(), stack_r.top() - 10.0),
        );
        theme::panel(ui, graph_panel, theme::FIELD_BG, theme::BORDER, 10.0);
        let inner = graph_panel.shrink(8.0);
        let use_full =
            !tight && inner.width() >= graph::full_min_width(&g) && inner.height() >= 220.0;
        let mut spec = if use_full {
            GraphSpec::full(&g)
        } else {
            GraphSpec::compact(&g)
        };
        spec.edge_captions = false;
        graph::paint_graph(ui, probe, &mut s.assets, inner, &spec);

        if theme::button(
            ui,
            probe,
            stack_r,
            "stack-next",
            if s.run.fourth_copy {
                "Fourth copy stacked · 0g"
            } else {
                "Stack Missile to 3 · 2g"
            },
            theme::HEAL,
            !s.run.fourth_copy,
            !s.run.fourth_copy,
        ) {
            s.run.fourth_copy = true;
        }
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, summary_y),
            Align2::CENTER_CENTER,
            "Last fight · Missile dealt 4 · 2 HP left",
            theme::font_regular(12.5),
            theme::MUTED,
        );
        if theme::button(
            ui,
            probe,
            replay_r,
            "replay",
            "Replay last fight",
            theme::GOLD,
            true,
            true,
        ) {
            s.play(true);
        }
    }
}
