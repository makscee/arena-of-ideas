//! Shop 01 and Next Shop 02 screens.
//! Full-size captioned graphs are used at every size (including 320px),
//! with one primary accent per screen and no empty filler boxes.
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
        let left_w = (bounds.width() * 0.36).clamp(290.0, 360.0);
        let left = Rect::from_min_size(bounds.min, vec2(left_w, bounds.height()));
        let right = Rect::from_min_max(pos2(left.right() + gap, bounds.top()), bounds.max);

        paint_offer_column(ui, s, probe, left, cost, copies, bought);
        paint_prepared_units(ui, s, probe, right, bought, true);
    } else {
        let tiny = bounds.width() < 340.0 || bounds.height() < 540.0;
        let pad = if tiny { 4.0 } else { 6.0 };
        let cta_h = if tiny { 44.0 } else { 46.0 };
        let offer_h = if tiny { 74.0 } else { 86.0 };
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
                theme::BATTLE_MINT,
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
            &format!("Stack third copy · {cost} gold"),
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
    let offer_r = Rect::from_min_size(area.min, vec2(area.width(), 146.0));
    paint_offer_card(ui, s, probe, offer_r, cost, copies, bought);

    // Keep the guide text directly below the offer card without an empty filler box.
    let guide = if bought {
        "Triple unlocked. Fuse Hurt and Ally Hurt into one constellation, keeping one trigger and placing all five abilities."
    } else {
        "Buy the third Passer to upgrade Missile from 2 to 3 and unlock fusion for your two prepared units."
    };
    probe.push_panel(area);
    let text_r = theme::paint_wrapped(
        ui,
        probe,
        pos2(area.left() + 4.0, offer_r.bottom() + 14.0),
        area.width() - 8.0,
        guide,
        theme::font_regular(13.5),
        theme::MUTED,
    );
    probe.pop_panel();

    let cta_y = (text_r.bottom() + 18.0).min(area.bottom() - 50.0);
    let cta_r = Rect::from_min_size(pos2(area.left(), cta_y), vec2(area.width(), 50.0));
    if bought {
        if theme::button(
            ui,
            probe,
            cta_r,
            "fuse",
            "Fuse prepared units",
            theme::BATTLE_MINT,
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
        &format!("Stack third copy · {cost} gold"),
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
    theme::panel(ui, r, theme::PANEL, theme::BORDER, 10.0);
    probe.push_panel(r);
    let cx = r.center().x;
    let ultra = r.height() < 82.0;
    let tight = r.height() < 120.0;
    theme::paint_text(
        ui,
        probe,
        pos2(
            r.left() + 12.0,
            r.top()
                + if ultra {
                    13.0
                } else if tight {
                    12.0
                } else {
                    18.0
                },
        ),
        Align2::LEFT_CENTER,
        "Shop · 01",
        theme::font_bold(if ultra { 12.0 } else { 13.0 }),
        theme::GOLD,
    );
    theme::paint_text(
        ui,
        probe,
        pos2(
            r.right() - 12.0,
            r.top()
                + if ultra {
                    13.0
                } else if tight {
                    12.0
                } else {
                    18.0
                },
        ),
        Align2::RIGHT_CENTER,
        format!("{} gold", if bought { 0 } else { cost }),
        theme::font_bold(if ultra { 12.0 } else { 13.0 }),
        if bought { theme::MUTED } else { theme::GOLD },
    );
    theme::paint_text(
        ui,
        probe,
        pos2(
            cx,
            r.top()
                + if ultra {
                    35.0
                } else if tight {
                    34.0
                } else {
                    52.0
                },
        ),
        Align2::CENTER_CENTER,
        if bought {
            "Fusion unlocked"
        } else {
            "Third copy · Passer"
        },
        theme::font_bold(if ultra {
            14.5
        } else if tight {
            15.5
        } else {
            17.5
        }),
        if bought {
            theme::BATTLE_MINT
        } else {
            theme::TEXT
        },
    );
    let total = copies + u8::from(bought);
    let missile_amt = s.f.donor(bought).nodes[2].amount;
    if ultra {
        let sub = if bought {
            format!("{total}/3 copies · Missile {missile_amt} · ready")
        } else {
            format!("{total}/3 copies · Missile {missile_amt} → 3")
        };
        theme::paint_text(
            ui,
            probe,
            pos2(cx, r.top() + 57.0),
            Align2::CENTER_CENTER,
            sub,
            theme::font_regular(11.5),
            theme::MUTED,
        );
    } else {
        theme::paint_text(
            ui,
            probe,
            pos2(cx, r.top() + if tight { 54.0 } else { 82.0 }),
            Align2::CENTER_CENTER,
            format!("{total}/3 copies · Lv {total} · Missile {missile_amt}"),
            theme::font_regular(12.5),
            theme::TEXT,
        );
        theme::paint_text(
            ui,
            probe,
            pos2(cx, r.top() + if tight { 73.0 } else { 110.0 }),
            Align2::CENTER_CENTER,
            if bought {
                "One ready triple"
            } else {
                "Stack to upgrade Missile to 3"
            },
            theme::font_regular(12.0),
            theme::MUTED,
        );
    }
    probe.pop_panel();
}

fn paint_prepared_units(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    area: Rect,
    bought: bool,
    wide: bool,
) {
    // Drop "Prepared units" heading at 320px so the 3-row Ally Hurt card has room for all arrows.
    let tiny = !wide && area.width() < 340.0;
    let cards_area = if tiny {
        area
    } else {
        probe.push_panel(area);
        theme::paint_text(
            ui,
            probe,
            pos2(area.left() + 2.0, area.top() + 9.0),
            Align2::LEFT_CENTER,
            "Prepared units",
            theme::font_bold(13.0),
            theme::MUTED,
        );
        probe.pop_panel();
        Rect::from_min_max(pos2(area.left(), area.top() + 22.0), area.max)
    };
    let pair = [
        (s.f.donor(bought), "Digger · 1/5"),
        (s.f.support(), "Protector · 2/3"),
    ];

    let show_headers = wide;
    if wide {
        let gap = 10.0;
        let card_w = (cards_area.width() - gap) * 0.5;
        for (i, (g, sub)) in pair.iter().enumerate() {
            let card = Rect::from_min_size(
                pos2(
                    cards_area.left() + i as f32 * (card_w + gap),
                    cards_area.top(),
                ),
                vec2(card_w, cards_area.height()),
            );
            paint_prepared_card(ui, s, probe, card, g, sub, show_headers);
        }
    } else {
        // Uneven split: 2-row Hurt gets ~39%, 3-row Ally Hurt gets ~61% so every arrow
        // and caption on both cards renders cleanly even at 320x568. Both cards match header state.
        let gap = if tiny { 4.0 } else { 6.0 };
        let ratio = if tiny { 0.40 } else { 0.39 };
        let h0 = ((cards_area.height() - gap) * ratio).round();
        let c0 = Rect::from_min_size(cards_area.min, vec2(cards_area.width(), h0));
        let c1 = Rect::from_min_max(pos2(cards_area.left(), c0.bottom() + gap), cards_area.max);
        paint_prepared_card(ui, s, probe, c0, &pair[0].0, pair[0].1, show_headers);
        paint_prepared_card(ui, s, probe, c1, &pair[1].0, pair[1].1, show_headers);
    }
}

fn paint_prepared_card(
    ui: &mut Ui,
    s: &mut Session,
    probe: &mut Probe,
    card: Rect,
    g: &arena_core::constellation::Graph,
    sub: &str,
    show_header: bool,
) {
    theme::panel(ui, card, theme::FIELD_BG, theme::BORDER, 10.0);
    probe.push_panel(card);
    if !show_header {
        theme::paint_text(
            ui,
            probe,
            card.left_top() + vec2(8., 7.),
            Align2::LEFT_TOP,
            sub,
            theme::font_regular(11.),
            theme::MUTED,
        );
    }
    if show_header {
        theme::paint_text(
            ui,
            probe,
            pos2(card.left() + 10.0, card.top() + 14.0),
            Align2::LEFT_CENTER,
            rules::display_name(&g.nodes[0].key),
            theme::font_bold(13.0),
            theme::GOLD,
        );
        theme::paint_text(
            ui,
            probe,
            pos2(card.right() - 10.0, card.top() + 14.0),
            Align2::RIGHT_CENTER,
            sub,
            theme::font_regular(11.5),
            theme::MUTED,
        );
    }
    let top_off = if show_header { 26.0 } else { 4.0 };
    let graph_area = Rect::from_min_max(
        pos2(card.left() + 6.0, card.top() + top_off),
        pos2(card.right() - 6.0, card.bottom() - 4.0),
    );
    let spec = GraphSpec::full(g);
    graph::paint_graph(ui, probe, &mut s.assets, graph_area, &spec);
    probe.pop_panel();
}

pub fn show_next(ui: &mut Ui, s: &mut Session, probe: &mut Probe, bounds: Rect) {
    let g = s.run.graph(&s.f);
    let wide = bounds.width() >= 720.0;

    if wide {
        let gap = 14.0;
        let left_w = bounds.width() * 0.60;
        let left = Rect::from_min_size(bounds.min, vec2(left_w, bounds.height()));
        let right = Rect::from_min_max(pos2(left.right() + gap, bounds.top()), bounds.max);

        theme::panel(ui, left, theme::FIELD_BG, theme::BORDER, 10.0);
        probe.push_panel(left);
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
            "Ally Hurt · Protector · 2/3",
            theme::font_regular(13.0),
            theme::TEXT,
        );
        let graph_area = Rect::from_min_max(
            pos2(left.left() + 10.0, left.top() + 42.0),
            pos2(left.right() - 10.0, left.bottom() - 10.0),
        );
        let spec = GraphSpec::full(&g);
        graph::paint_graph(ui, probe, &mut s.assets, graph_area, &spec);
        probe.pop_panel();

        let stack_card = Rect::from_min_size(right.min, vec2(right.width(), 156.0));
        theme::panel(ui, stack_card, theme::PANEL, theme::BORDER, 10.0);
        probe.push_panel(stack_card);
        theme::paint_text(
            ui,
            probe,
            pos2(stack_card.left() + 14.0, stack_card.top() + 24.0),
            Align2::LEFT_CENTER,
            if s.run.fourth_copy {
                "Fourth copy stacked · 0 gold"
            } else {
                "Fourth copy · Passer"
            },
            theme::font_bold(15.0),
            if s.run.fourth_copy {
                theme::BATTLE_MINT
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
                "Missile stacked to 4"
            } else {
                "Stack Missile to 4 · 2 gold"
            },
            if s.run.fourth_copy {
                theme::TEXT
            } else {
                theme::BATTLE_MINT
            },
            !s.run.fourth_copy,
            !s.run.fourth_copy,
        ) {
            s.run.fourth_copy = true;
        }
        probe.pop_panel();

        let replay_card = Rect::from_min_size(
            pos2(right.left(), stack_card.bottom() + 14.0),
            vec2(right.width(), 144.0),
        );
        theme::panel(ui, replay_card, theme::PANEL, theme::BORDER, 10.0);
        probe.push_panel(replay_card);
        theme::paint_text(
            ui,
            probe,
            pos2(replay_card.left() + 14.0, replay_card.top() + 22.0),
            Align2::LEFT_CENTER,
            "Last fight · Seed 177",
            theme::font_bold(15.0),
            theme::GOLD,
        );
        theme::paint_wrapped(
            ui,
            probe,
            pos2(replay_card.left() + 14.0, replay_card.top() + 44.0),
            replay_card.width() - 28.0,
            "Missile 3 hit Redirector for 6.",
            theme::font_regular(13.0),
            theme::TEXT,
        );
        let replay_btn = Rect::from_min_size(
            pos2(replay_card.left() + 14.0, replay_card.bottom() - 56.0),
            vec2(replay_card.width() - 28.0, 46.0),
        );
        // One accent per screen: Replay takes primary accent once fourth copy is stacked.
        if theme::button(
            ui,
            probe,
            replay_btn,
            "replay",
            "Replay last fight",
            if s.run.fourth_copy {
                theme::GOLD
            } else {
                theme::TEXT
            },
            true,
            s.run.fourth_copy,
        ) {
            s.play(true);
        }
        probe.pop_panel();
    } else {
        probe.push_panel(bounds);
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, bounds.top() + 14.0),
            Align2::CENTER_CENTER,
            "Next shop · 02",
            theme::font_bold(16.0),
            theme::GOLD,
        );
        theme::paint_text(
            ui,
            probe,
            pos2(bounds.center().x, bounds.top() + 34.0),
            Align2::CENTER_CENTER,
            "Ally Hurt · Protector · 2/3",
            theme::font_regular(12.0),
            theme::TEXT,
        );
        let replay_r = Rect::from_min_size(
            pos2(bounds.left(), bounds.bottom() - 46.0),
            vec2(bounds.width(), 46.0),
        );
        let summary_y = replay_r.top() - 16.0;
        let stack_r = Rect::from_min_size(
            pos2(bounds.left(), summary_y - 16.0 - 44.0),
            vec2(bounds.width(), 44.0),
        );
        let graph_panel = Rect::from_min_max(
            pos2(bounds.left(), bounds.top() + 48.0),
            pos2(bounds.right(), stack_r.top() - 8.0),
        );
        theme::panel(ui, graph_panel, theme::FIELD_BG, theme::BORDER, 10.0);
        probe.push_panel(graph_panel);
        let spec = GraphSpec::full(&g);
        graph::paint_graph(ui, probe, &mut s.assets, graph_panel.shrink(6.0), &spec);
        probe.pop_panel();

        if theme::button(
            ui,
            probe,
            stack_r,
            "stack-next",
            if s.run.fourth_copy {
                "Fourth copy stacked · 0 gold"
            } else {
                "Stack Missile to 4 · 2 gold"
            },
            if s.run.fourth_copy {
                theme::TEXT
            } else {
                theme::BATTLE_MINT
            },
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
            "Last fight · Missile dealt 6",
            theme::font_regular(12.0),
            theme::MUTED,
        );
        if theme::button(
            ui,
            probe,
            replay_r,
            "replay",
            "Replay last fight",
            if s.run.fourth_copy {
                theme::GOLD
            } else {
                theme::TEXT
            },
            true,
            s.run.fourth_copy,
        ) {
            s.play(true);
        }
        probe.pop_panel();
    }
}
