use super::{preview::Preview, *};
use Action::Shop as Ui;
use Choice::*;
use Control::*;
use Panel::*;

/// Prominent tactile Drag-to-Sell drop banner shown when dragging an owned card.
pub(super) const SELL_BANNER_AREA: Area = Area(1052., 864., 834., 104.);

/// Area of the large 3D fused card preview inside the Visual Infuse Workbench.
pub(super) const INFUSE_RESULT_AREA: Area = Area(1524., 154., 268., 376.);

/// Compact live yield forecast strip below the 6 Merchant offers.
const FORECAST_AREA: Area = Area(1052., 724., 834., 90.);

fn rail(y: f32) -> Area {
    Area(893., y, 134., 49.)
}

pub fn view(g: &Game, s: &mut Scene) {
    if g.shop_ui.panel.is_some() {
        panels::view(g, s);
        return;
    }
    let r = run(g);
    let shop = &r.shop;
    let hover = if g.shop_ui.drag.is_some() {
        g.shop_ui.hover
    } else {
        g.shop_ui.hover.or(g.focus)
    };
    let base = Preview::baseline(r);
    let p = Preview::new(g, if g.peek { None } else { hover });

    // Left heading: Your Board + quiet W/D/L record
    s.heading(34., 834., "Your Board", TEXT);
    s.serif(
        Area(34., 66., 240., 28.),
        format!("{}W · {}D · {}L", r.record[0], r.record[1], r.record[2]),
        16.,
        MUTED,
    );

    // Draw player's 4×3 board directly with quiet engraved sockets & glowing entry sockets (zero A1-D3 labels!)
    let board_data = if g.peek { &shop.board } else { &p.shop.board };
    let visited = p.visited_mask(r.round);
    draw_shop_board(g, s, false, board_data, r.round, Some(&visited));

    // Visual chain-flow connectors on player board (replaces old 1.1 / 1.2 portrait badges)
    if !g.shop_ui.hide_connectors {
        preview::draw_connectors(s, board_data, r.round, false);
    }

    // Center spine: clean and focused on Round · Gold · Infuse · Undo · Champion · Fight
    s.rail();
    s.divider(903., 157., 114.);
    s.serif(
        Area(884., 19., 152., 42.),
        format!("Round {} / 8", r.round),
        21.,
        TEXT,
    );
    s.serif(Area(884., 59., 152., 32.), "GOLD", 16., MUTED);
    s.serif(Area(884., 85., 152., 60.), shop.gold.to_string(), 39., GOLD);

    // Champion Peek mode
    if g.peek {
        s.heading(1052., 834., "Champion", GOLD);
        s.serif(
            Area(1052., 66., 280., 28.),
            "Final fight  ·  Round 8",
            16.,
            MUTED,
        );
        draw_shop_board(g, s, true, &r.champion, 8, None);
        if !g.shop_ui.hide_connectors {
            preview::draw_connectors(s, &r.champion, 8, true);
        }
        s.button(rail(210.), "Close", Action::Close, true, true);
        s.serif(
            Area(0., 1020., 1920., 40.),
            "Right-click or Z on any card to zoom  ·  Esc to return",
            17.,
            MUTED,
        );
        if let Some(card) = g.shop_ui.peek_zoom {
            let d = card.id.def();
            let caption = if let Some(donor) = card.donor {
                format!("{} + {}  ·  V{}", d.name, donor.def().name, card.value)
            } else {
                format!("{}  ·  {}  ·  V{}", d.name, d.family, card.value)
            };
            s.set_zoom_card(ZoomCard {
                card,
                caption: Some(caption),
                note: Some("Move cursor to tilt  ·  Click, Z, or Esc to close".into()),
                center: None,
                scale: Some(1.92),
            });
        }
        return;
    }

    // Center spine core controls: Infuse · Undo · (contextual Sell/Zoom/Cancel) · Champion · Fight
    s.button(
        rail(184.),
        "Infuse",
        Action::Infuse,
        g.choice == Idle && can_fuse(shop),
        false,
    );
    s.serif(
        Area(886., 237., 148., 28.),
        if shop.infuse { "1 free" } else { "Used" },
        15.,
        if shop.infuse { GREEN } else { MUTED },
    );
    s.button(rail(280.), "Undo", Action::Undo, r.can_undo(), false);

    match g.choice {
        Owned(i) => {
            if g.shop_ui.drag.is_none() {
                s.button(rail(354.), "Sell  +1g", Action::Sell, true, false);
                s.button(
                    rail(416.),
                    "Zoom",
                    Ui(Zoom(ZoomSource::Board(i))),
                    true,
                    false,
                );
                s.button(rail(478.), "Cancel", Action::Cancel, true, false);
            }
        }
        Offer(i) => {
            if g.shop_ui.drag.is_none() {
                s.button(
                    rail(354.),
                    "Zoom",
                    Ui(Zoom(ZoomSource::Offer(i))),
                    true,
                    false,
                );
                s.button(rail(416.), "Cancel", Action::Cancel, true, false);
            }
        }
        Infuse | Receiver(_) | Pair(_, _) => {
            s.button(rail(354.), "Cancel", Action::Cancel, true, false);
        }
        Idle => {}
    }

    s.divider(903., 694., 114.);
    s.button(rail(730.), "Champion", Action::Peek, true, false);
    s.button(
        Area(893., 896., 134., 62.),
        "Fight",
        Action::Fight,
        g.choice == Idle,
        true,
    );

    // Compact top-right corner icon/pill buttons for Guide, Codex, Settings (>= 44px design / >= 36px at 1600x900)
    draw_corner_pills(s);

    // Register interactive board cell targets & visual highlights/FX
    apply_board_interactions(g, s, shop, &visited);

    // Right side: Visual Before/After Infuse Workbench OR Merchant Offers + Live Forecast + Drag-to-Sell Banner
    if matches!(g.choice, Infuse | Receiver(_) | Pair(_, _)) {
        draw_infuse_workbench(g, s, &p, &base);
    } else {
        draw_merchant_side(g, s, &p, &base);
    }

    // Lifted 3D drag ghost on Layer 1
    draw_drag_ghost(g, s, shop);

    // In-place 3D Card Zoom overlay (replaces old Inspect full-page panel)
    if let Some(src) = g.shop_ui.zoom
        && let Some((card, caption, note)) = zoom_card_info(g, src)
    {
        s.targets.clear();
        s.targets.push((Area(860., 920., 200., 60.), Action::Close));
        s.set_zoom_card(ZoomCard {
            card,
            caption: Some(caption),
            note: Some(note),
            center: None,
            scale: Some(1.92),
        });
    }
}

fn draw_corner_pills(s: &mut Scene) {
    for (area, label, panel) in [
        (Area(1624., 18., 74., 44.), "Guide", Guide),
        (Area(1706., 18., 80., 44.), "Codex", Codex),
        (Area(1794., 18., 92., 44.), "Settings", Settings),
    ] {
        s.fill_alpha(area, 0x0e1424, 0.92);
        s.border(area, 1.5, 0x464e66);
        s.serif(area, label, 15.5, TEXT);
        s.targets.push((area, Ui(Open(panel))));
    }
}

fn draw_right_heading(s: &mut Scene, title: &str, col: u32) {
    // Centered cleanly over the 3 offer columns (x = 1052..1674) leaving top-right corner pills clear.
    let x = 1052.;
    let w = 560.;
    s.fill(Area(x, 41., 124., 1.5), 0x775e3d);
    s.fill(Area(x + w - 124., 41., 124., 1.5), 0x775e3d);
    s.diamond(x + 132., 42., 4., GOLD);
    s.diamond(x + w - 132., 42., 4., GOLD);
    s.title(Area(x, 3., w, 70.), title, 47., col);
}

fn draw_shop_board(
    g: &Game,
    s: &mut Scene,
    right: bool,
    b: &Board,
    round: u8,
    visited: Option<&[bool; 12]>,
) {
    for (i, c) in b.iter().enumerate() {
        let a = square(right, i);
        if let Some(card) = c {
            ChainCardFace {
                card: *card,
                active: false,
                offer: false,
            }
            .draw(s, a);
            // Subtly dim off-route non-aura cards on player board so active chain pops visually.
            if !right
                && !g.peek
                && !g.shop_ui.keep_off_route_bright
                && let Some(vis) = visited
                && !vis[i]
                && !card.lines().any(|id| id.aura() || id.global())
            {
                s.set_card_fx(
                    a,
                    CardFx {
                        dim: 0.42,
                        ..CardFx::default()
                    },
                );
            }
        } else {
            draw_empty_socket(s, a, i, round);
        }
    }

    // Distinct glowing entry arrows outside the board matching each chain's connector color
    let x = square(right, 0).0;
    if right {
        s.center(Area(x - 19., 518., 20., 44.), "→", 20., GOLD);
    } else {
        s.center(Area(x - 32., 518., 30., 44.), "→", 28., GOLD);
    }
    for (y, at, arrow, col) in [(69., 3, "↓", BLUE), (982., 5, "↑", GREEN)] {
        let open = round >= at;
        s.center(
            Area(x + 636., y, 198., 30.),
            if open {
                arrow.to_string()
            } else {
                format!("{arrow}  R{at}")
            },
            if open { 22. } else { 15. },
            if open { col } else { MUTED },
        );
    }
}

fn draw_empty_socket(s: &mut Scene, a: Area, i: usize, round: u8) {
    let entry_spec: Option<(u32, u32, u32, &str, bool)> = match i {
        4 => Some((0x241a0e, 0x9c763d, GOLD, "→", true)),
        3 => Some((0x0e1928, 0x4b7aa6, BLUE, "↓", round >= 3)),
        11 => Some((0x0e2119, 0x4b8a68, GREEN, "↑", round >= 5)),
        _ => None,
    };

    let Area(x, y, w, h) = a;
    let p = a.center();

    if let Some((bg, rim, accent, arrow, open)) = entry_spec
        && open
    {
        s.fill_alpha(a, bg, 0.72);
        s.border(a, 1.5, rim);
        s.border(a.inset(6.), 1., accent);
        for dx in [0., w - 2.] {
            for dy in [0., h - 2.] {
                s.fill(Area(x + dx * 0.87, y + dy, w - 0.87 * (w - 2.), 2.5), accent);
                s.fill(Area(x + dx, y + dy * 0.90, 2.5, h - 0.90 * (h - 2.)), accent);
            }
        }
        s.diamond(p.x, p.y, 18., rim);
        s.diamond(p.x, p.y, 14., bg);
        s.center(Area(x, p.y - 20., w, 40.), arrow, 26., accent);
        return;
    }

    // Quiet engraved socket (zero A1-D3 coordinate labels, zero duplicate R3/R5 text inside)
    slot(s, a, "", false);
    s.diamond(p.x, p.y, 6., 0x343a52);
    s.diamond(p.x, p.y, 3.5, 0x0a0d1c);
    if let Some((_, _, accent, _, false)) = entry_spec {
        s.diamond(p.x, p.y, 6.5, accent);
        s.diamond(p.x, p.y, 4.0, 0x0a0d1c);
    }
}

fn apply_board_interactions(g: &Game, s: &mut Scene, shop: &Shop, visited: &[bool; 12]) {
    let dragging = g.shop_ui.drag.is_some();
    for (i, card) in shop.board.iter().enumerate() {
        let a = square(false, i);
        let valid = match g.choice {
            Idle => card.is_some(),
            Owned(j) => j != i,
            Offer(_) => card.is_none(),
            Infuse => plain(shop, i),
            Receiver(j) => plain(shop, i) && j != i,
            Pair(_, _) => false,
        };
        if valid {
            s.targets.push((a, Action::Cell(i)));
        }

        // Visual legal-drop cues on empty board sockets when placing or moving a card
        if valid && card.is_none() && matches!(g.choice, Offer(_) | Owned(_)) {
            let hovered = g.shop_ui.hover == Some(Action::Cell(i));
            let col = if hovered { GOLD } else { 0x5a7f6a };
            s.fill_alpha(a, if hovered { 0x2c2313 } else { 0x101c1a }, if hovered { 0.45 } else { 0.24 });
            s.border(a.inset(2.), if hovered { 2.5 } else { 1.5 }, col);
        }

        // Visual Infuse eligibility glow/dim on board cards
        if matches!(g.choice, Infuse | Receiver(_)) && card.is_some() {
            if valid {
                s.set_card_fx(
                    a,
                    CardFx {
                        glow: 0.78,
                        dim: 0.0,
                        ..CardFx::default()
                    },
                );
            } else if !matches!(g.choice, Receiver(r) if r == i) {
                s.set_card_fx(
                    a,
                    CardFx {
                        dim: 0.68,
                        ..CardFx::default()
                    },
                );
            }
        }

        // Highlight selected / receiver / donor cells cleanly without stamping portrait text
        if matches!(g.choice, Owned(j) | Receiver(j) | Pair(j, _) if i == j) {
            s.border(a.inset(-4.), 3., GOLD);
            if !dragging {
                s.set_card_fx(
                    a,
                    CardFx {
                        z_lift: 0.22,
                        glow: 0.85,
                        dim: 0.0,
                        ..CardFx::default()
                    },
                );
            }
        }
        if let Pair(receiver, donor) = g.choice
            && i == donor
        {
            s.border(a.inset(-4.), 2.5, ROSE);
            // Visual glowing fusion arc from freed donor slot into receiver slot
            let from = square(false, donor).center();
            let to = square(false, receiver).center();
            s.board_connector(from, to, GOLD, 1.0, true, 1);
        }

        // Keep hovered valid swap card bright
        if valid && card.is_some() && g.shop_ui.hover == Some(Action::Cell(i)) && !dragging {
            let mut fx = s.card_fx_for(a);
            if visited[i] {
                fx.dim = 0.0;
            }
            fx.glow = fx.glow.max(0.5);
            s.set_card_fx(a, fx);
        }
    }
}

fn draw_merchant_side(g: &Game, s: &mut Scene, p: &Preview, base: &Preview) {
    let r = run(g);
    let shop = &r.shop;
    let tier = ["I", "II", "III", "IV"][usize::from((r.round - 1) / 2)];
    let price_band = if r.round < 5 { "3g" } else { "3–4g" };

    draw_right_heading(s, "Merchant", TEXT);
    s.serif(
        Area(1052., 66., 560., 28.),
        format!("Tier {tier}  ·  {price_band}"),
        16.,
        GOLD,
    );

    // 6 Merchant offers with clean prices below frames (never covering portraits)
    for (i, offer) in shop.offers.iter().enumerate() {
        let a = offer_area(i);
        if let Some(offer) = offer {
            let can_buy = shop.gold >= offer.id.price();
            ChainCardFace {
                card: Card::new(offer.id, offer.dir),
                active: false,
                offer: true,
            }
            .draw(s, a);
            s.price_below(a, offer.id.price(), can_buy);
            if !can_buy {
                s.set_card_fx(
                    a,
                    CardFx {
                        dim: 0.45,
                        ..CardFx::default()
                    },
                );
            }
            if g.choice == Idle && available(shop, i) {
                s.targets.push((a, Action::Offer(i)));
            }
            if matches!(g.choice, Offer(j) if i == j) {
                s.border(a.inset(-4.), 3., GOLD);
                if g.shop_ui.drag.is_none() {
                    s.set_card_fx(
                        a,
                        CardFx {
                            z_lift: 0.25,
                            glow: 0.85,
                            ..CardFx::default()
                        },
                    );
                }
            }
        } else {
            slot(s, a, "", false);
            let c = a.center();
            s.diamond(c.x, c.y, 5., 0x2d3247);
        }
    }

    // Quiet right margin (x = 1692..1886): compact round unlock chips + invalid drop toast only
    draw_quiet_status_rail(g, s);

    // Compact zero-jargon Live Yield Forecast Strip
    preview::draw_forecast(g, s, p, base, FORECAST_AREA);

    // Tactile Drag-to-Sell Drop Banner when dragging an owned card
    if let Owned(i) = g.choice
        && g.shop_ui.drag.is_some()
    {
        draw_drag_sell_banner(g, s, i);
    }
}

fn draw_quiet_status_rail(g: &Game, s: &mut Scene) {
    let r = run(g);
    let x = 1694.;
    let w = 192.;

    // Compact tier & entry unlock chips (zero essays, zero coordinate jargon)
    let panel_a = Area(x, 104., w, 178.);
    s.panel(panel_a);
    s.serif(Area(x + 12., 114., w - 24., 26.), "ENTRIES", 14., MUTED);

    let entries = [
        ("→", "R1", GOLD, true),
        ("↓", "R3", BLUE, r.round >= 3),
        ("↑", "R5", GREEN, r.round >= 5),
    ];
    for (idx, (arrow, tag, col, open)) in entries.into_iter().enumerate() {
        let y = 148. + idx as f32 * 40.;
        let row_a = Area(x + 12., y, w - 24., 32.);
        s.fill_alpha(row_a, if open { 0x141a2b } else { 0x090c17 }, 0.9);
        s.border(row_a, 1., if open { col } else { 0x282d42 });
        s.center(Area(x + 18., y, 32., 32.), arrow, 19., if open { col } else { MUTED });
        s.serif(
            Area(x + 50., y, w - 68., 32.),
            if open { format!("{tag}  Active") } else { format!("Opens {tag}") },
            15.,
            if open { TEXT } else { MUTED },
        );
    }

    // Concise contextual status pill (invalid drop warning or selection state)
    if g.shop_ui.invalid {
        let toast = Area(x, 304., w, 64.);
        s.fill_alpha(toast, 0x2c1318, 0.94);
        s.border(toast, 1.5, ROSE);
        s.serif(
            toast,
            match g.choice {
                Offer(_) => "Pick an empty slot",
                Owned(_) => "Drop on board or Sell",
                _ => "Invalid drop",
            },
            16.,
            ROSE,
        );
    } else if !r.shop.board.contains(&None) && g.choice == Idle {
        let full = Area(x, 304., w, 64.);
        s.fill_alpha(full, 0x1e1910, 0.92);
        s.border(full, 1.5, GOLD);
        s.serif(full, "Board full\nInfuse or Sell", 15.5, GOLD);
    }

    // Subtle single-line zoom affordance at bottom of quiet rail
    s.serif(
        Area(x, 648., w, 34.),
        "Right-click / Z  ·  Zoom",
        14.5,
        0x7f829a,
    );
}

fn draw_drag_sell_banner(g: &Game, s: &mut Scene, owned_cell: usize) {
    let hovered = g.shop_ui.hover == Some(Action::Sell);
    let bg = if hovered { 0x451b1f } else { 0x241016 };
    let rim = if hovered { GOLD } else { ROSE };
    s.fill_alpha(SELL_BANNER_AREA, bg, 0.96);
    s.border(SELL_BANNER_AREA, if hovered { 3. } else { 2. }, rim);
    s.border(SELL_BANNER_AREA.inset(5.), 1., if hovered { ROSE } else { 0x6b2f38 });

    let teacher_bonus = g.run.shop.board[owned_cell].is_some_and(|c| c.has(Id::Teacher))
        && owned_cell
            .checked_sub(4)
            .and_then(|above| g.run.shop.board[above])
            .is_some();

    if teacher_bonus {
        s.serif(
            Area(
                SELL_BANNER_AREA.0,
                SELL_BANNER_AREA.1 + 14.,
                SELL_BANNER_AREA.2,
                46.,
            ),
            "Drop to Sell   +1g",
            28.,
            if hovered { 0xffe5a8 } else { GOLD },
        );
        s.serif(
            Area(
                SELL_BANNER_AREA.0,
                SELL_BANNER_AREA.1 + 62.,
                SELL_BANNER_AREA.2,
                32.,
            ),
            "Teacher bonus  ·  +1 V to card above",
            17.,
            GREEN,
        );
    } else {
        s.serif(
            SELL_BANNER_AREA,
            "Drop to Sell   +1g",
            29.,
            if hovered { 0xffe5a8 } else { GOLD },
        );
    }
    s.targets.push((SELL_BANNER_AREA, Action::Sell));
}

fn draw_infuse_workbench(g: &Game, s: &mut Scene, p: &Preview, base: &Preview) {
    let r = run(g);
    let shop = &r.shop;

    draw_right_heading(s, "Infuse", GOLD);

    let subtitle = match g.choice {
        Infuse => "Pick a plain card on your board to keep its slot & arrow",
        Receiver(_) => "Pick a second plain card to add its rule",
        Pair(_, _) => "Before & After  ·  Free once per shop",
        _ => "",
    };
    s.serif(Area(1052., 66., 580., 28.), subtitle, 16., MUTED);

    // Outer workbench border ONLY (never fill over Layer 0 3D cards, so Primary/Donor/Fused shine at 100% clarity!)
    let bench = Area(1052., 104., 834., 606.);
    s.border(bench, 1.5, 0x4b4236);
    s.diamond(bench.0, bench.1, 4., GOLD);
    s.diamond(bench.0 + bench.2, bench.1, 4., GOLD);
    s.diamond(bench.0, bench.1 + bench.3, 4., GOLD);
    s.diamond(bench.0 + bench.2, bench.1 + bench.3, 4., GOLD);

    let (rec_idx, don_idx) = match g.choice {
        Infuse => (None, None),
        Receiver(i) => {
            let hovered_donor = match g.shop_ui.hover {
                Some(Action::Cell(j)) if j != i && plain(shop, j) => Some(j),
                _ => None,
            };
            (Some(i), hovered_donor)
        }
        Pair(i, j) => (Some(i), Some(j)),
        _ => (None, None),
    };

    // Left column of workbench: BEFORE (Primary + Donor real 3D cards at 0.85×)
    let primary_area = Area(1126., 144., 168., 236.);
    let donor_area = Area(1126., 424., 168., 236.);

    s.serif(Area(1076., 114., 268., 26.), "PRIMARY  ·  KEEPS ARROW", 14.5, GOLD);
    if let Some(i) = rec_idx
        && let Some(card) = shop.board[i]
    {
        ChainCardFace {
            card,
            active: false,
            offer: false,
        }
        .draw(s, primary_area);
        s.border(primary_area.inset(-3.), 2., GOLD);
    } else {
        slot(s, primary_area, "", true);
        s.serif(primary_area, "Pick\nPrimary", 18., GOLD);
    }

    s.center(Area(1126., 386., 168., 32.), "+", 28., GOLD);

    if let Some(j) = don_idx
        && let Some(card) = shop.board[j]
    {
        ChainCardFace {
            card,
            active: false,
            offer: false,
        }
        .draw(s, donor_area);
        s.border(donor_area.inset(-3.), 2., ROSE);
        s.set_card_fx(
            donor_area,
            CardFx {
                dim: 0.20,
                ..CardFx::default()
            },
        );
    } else {
        slot(s, donor_area, "", false);
        s.serif(donor_area, "Pick\nDonor", 18., MUTED);
    }
    s.serif(Area(1076., 666., 268., 26.), "DONOR  ·  FREES SLOT", 14.5, ROSE);

    // Bridge arrow → from Before to After
    s.center(Area(1344., 374., 104., 54.), "→", 40., GOLD);

    // Right column of workbench: AFTER (Actual 3D Fused Card at 1.35× + net delta)
    if let (Some(receiver), Some(donor)) = (rec_idx, don_idx)
        && let Some((after_shop, _)) = r.preview(Command::Infuse { receiver, donor })
        && let Some(fused) = after_shop.board[receiver]
    {
        let rec_v = shop.board[receiver].map_or(0, |c| c.value);
        let don_v = shop.board[donor].map_or(0, |c| c.value);
        s.serif(
            Area(1448., 114., 420., 30.),
            format!("FUSED RESULT  ·  V{}  (avg of {rec_v} & {don_v})", fused.value),
            16.,
            GOLD,
        );
        ChainCardFace {
            card: fused,
            active: true,
            offer: false,
        }
        .draw(s, INFUSE_RESULT_AREA);
        s.set_card_fx(
            INFUSE_RESULT_AREA,
            CardFx {
                z_lift: 0.36,
                glow: 0.72,
                ..CardFx::default()
            },
        );
        s.serif(
            Area(1448., 542., 420., 30.),
            format!(
                "{} + {}  ·  Both rules at V{}",
                fused.id.def().name,
                fused.donor.unwrap().def().name,
                fused.value
            ),
            16.,
            TEXT,
        );
        s.serif(
            Area(1448., 576., 420., 26.),
            "Right-click card to zoom  ·  Reverse swaps order",
            14.5,
            MUTED,
        );
    } else {
        s.serif(Area(1448., 114., 420., 30.), "FUSED RESULT", 16., MUTED);
        slot(s, INFUSE_RESULT_AREA, "", false);
        s.serif(
            INFUSE_RESULT_AREA,
            "Select two\nplain cards",
            20.,
            MUTED,
        );
    }

    // Compact live forecast & delta strip directly below workbench
    preview::draw_forecast(g, s, p, base, FORECAST_AREA);

    // Reverse & Confirm Infuse buttons cleanly aligned at the bottom
    if let Pair(_, _) = g.choice {
        s.button(
            Area(1052., 882., 340., 68.),
            "Reverse Order",
            Action::Reverse,
            true,
            false,
        );
        s.button(
            Area(1414., 882., 472., 68.),
            "Confirm Infuse",
            Action::Confirm,
            true,
            true,
        );
    }
}

fn draw_drag_ghost(g: &Game, s: &mut Scene, shop: &Shop) {
    let Some(pos) = g.shop_ui.drag else {
        return;
    };
    let (label, valid) = match (g.choice, g.shop_ui.hover) {
        (Offer(_), Some(Action::Cell(_))) => (Some("Place".into()), true),
        (Owned(_), Some(Action::Cell(j))) => (
            Some(if shop.board[j].is_some() {
                "Swap".into()
            } else {
                "Move".into()
            }),
            true,
        ),
        // Giant glowing Drag-to-Sell banner already announces "Drop to Sell +1g" right underneath.
        (Owned(_), Some(Action::Sell)) => (None, true),
        _ => (Some("Invalid drop".into()), false),
    };
    let (card, src_area) = match g.choice {
        Offer(i) => (
            shop.offers[i].map(|o| Card::new(o.id, o.dir)),
            Some(offer_area(i)),
        ),
        Owned(i) => (shop.board[i], Some(square(false, i))),
        _ => (None, None),
    };
    if let Some(card) = card {
        if let Some(area) = src_area {
            s.set_card_fx(
                area,
                CardFx {
                    dim: 0.55,
                    ..CardFx::default()
                },
            );
        }
        if let Some(Action::Cell(j)) = g.shop_ui.hover {
            s.set_card_fx(
                square(false, j),
                CardFx {
                    dim: 0.45,
                    glow: 0.65,
                    ..CardFx::default()
                },
            );
        }
        s.set_drag_ghost(DragGhost {
            card,
            pos,
            label,
            valid,
        });
    }
}
