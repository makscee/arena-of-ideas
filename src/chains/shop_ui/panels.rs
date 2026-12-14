use super::*;
use Action::Shop as Ui;
use Control::*;
use Panel::*;

fn matches(g: &Game) -> Vec<Id> {
    let query = g.shop_ui.query.trim();
    roster()
        .iter()
        .filter(|d| {
            d.id.playable()
                && [d.name, d.family, d.rule]
                    .iter()
                    .any(|text| text.to_ascii_lowercase().contains(query))
        })
        .map(|d| d.id)
        .collect()
}

pub(super) fn pages(g: &Game) -> usize {
    match g.shop_ui.panel {
        Some(Codex) => matches(g).len().div_ceil(8),
        _ => 1,
    }
    .max(1)
}

pub(super) fn view(g: &Game, s: &mut Scene) {
    let panel = g.shop_ui.panel.unwrap();
    let page = g.shop_ui.page;
    let title = match panel {
        Guide => "Field guide",
        Codex => "Card Codex",
        Settings => "Shop settings",
    };
    s.text(Area(106., 52., 840., 72.), title, 36., GOLD);
    s.button(
        Area(1610., 56., 200., 60.),
        "Close   ·   Esc",
        Action::Close,
        true,
        false,
    );
    let total = pages(g);
    if total > 1 {
        s.button(
            Area(1040., 56., 156., 60.),
            "Previous",
            Ui(Page(page.saturating_sub(1))),
            page > 0,
            false,
        );
        s.center(
            Area(1206., 56., 130., 60.),
            format!("{} / {total}", page + 1),
            19.,
            TEXT,
        );
        s.button(
            Area(1346., 56., 156., 60.),
            "Next",
            Ui(Page(page + 1)),
            page + 1 < total,
            false,
        );
    }
    s.fill(Area(106., 146., 1704., 2.), LINE);
    match panel {
        Guide => guide(s),
        Settings => {
            s.text(
                Area(106., 190., 1100., 62.),
                "Display choices for this session",
                24.,
                TEXT,
            );
            for (i, (label, off, action)) in [
                (
                    "Show on-board chain-flow connectors",
                    g.shop_ui.hide_connectors,
                    Connectors,
                ),
                (
                    "Subtly dim off-route cards on your board",
                    g.shop_ui.keep_off_route_bright,
                    DimOffRoute,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 320. + i as f32 * 102.;
                s.text(Area(106., y, 800., 60.), label, 22., TEXT);
                s.button(
                    Area(940., y, 160., 60.),
                    if off { "Off" } else { "On" },
                    Ui(action),
                    true,
                    !off,
                );
            }
        }
        Codex => codex(g, s),
    }
}

fn codex(g: &Game, s: &mut Scene) {
    let u = &g.shop_ui;
    let ids = matches(g);
    s.fill(Area(106., 178., 820., 78.), PANEL);
    s.text(
        Area(128., 178., 780., 78.),
        if u.query.is_empty() {
            "Type a name, family or rule"
        } else {
            &u.query
        },
        23.,
        TEXT,
    );
    s.button(
        Area(950., 178., 150., 78.),
        "Clear",
        Ui(Clear),
        !u.query.is_empty(),
        false,
    );
    s.text(
        Area(1152., 178., 640., 78.),
        format!("{} matches   ·   Backspace to edit", ids.len()),
        20.,
        MUTED,
    );
    let page = ids.into_iter().skip(u.page * 8).take(8).collect::<Vec<_>>();
    let Some(id) = u.detail.or_else(|| page.first().copied()) else {
        s.text(
            Area(106., 318., 1000., 80.),
            "No cards found. Try Mana, Solar or Shield.",
            22.,
            TEXT,
        );
        return;
    };
    for (i, &item) in page.iter().enumerate() {
        let d = item.def();
        s.button(
            Area(106., 300. + 86. * i as f32, 590., 70.),
            &format!(
                "{}     ·     {}     ·     Tier {}",
                d.name, d.family, d.tier
            ),
            Ui(Detail(item)),
            true,
            item == id,
        );
    }
    let d = id.def();
    ChainCardFace {
        card: Card::new(id, Direction::Right),
        active: false,
        offer: true,
    }
    .draw(s, Area(792., 330., 198., 278.));
    s.text(Area(1042., 330., 720., 68.), d.name, 30., ink(id));
    s.text(
        Area(1042., 416., 730., 58.),
        format!(
            "{}   ·   Tier {}   ·   {}g   ·   From shop {}",
            d.family,
            d.tier,
            id.price(),
            2 * d.tier - 1
        ),
        20.,
        MUTED,
    );
    s.text(Area(1042., 488., 718., 130.), d.rule, 23., TEXT);
    s.text(
        Area(792., 710., 914., 154.),
        format!(
            "Starts at V{}. V means current Value.\nAura applies to your board. Global applies to both.\nBoth work even when their card is off route.",
            d.value
        ),
        20.,
        MUTED,
    );
}

fn guide(s: &mut Scene) {
    let sections = [
        (
            "01   Build a chain",
            "Start at the glowing gold entry socket. Each shop card arrives with its arrow. Drag an offer or click it and an empty socket to buy immediately. Arrows stay attached when you move or swap cards.",
        ),
        (
            "02   Pay for effects",
            "Well before Bolt makes Mana to spend. Bolt needs at least 1. If a cost cannot be paid, only that line skips. Mana, Charge and Shield carry across chains and reset after battle.",
        ),
        (
            "03   Infuse once per shop",
            "Combine two plain cards for free. Keep the first card's slot and arrow. Average both Values and round down. Preview the fused card and click Reverse to compare both orders.",
        ),
        (
            "04   Plan eight shops",
            "Carry gold and gain 6g each shop. Tiers I and II cost 3g, III and IV cost 4g. Round 3 opens the top blue entry and Tier II; Round 5 opens the bottom green entry and Tier III; Round 7 adds Tier IV.",
        ),
        (
            "05   Win the crown",
            "Each chain scores damage left after Shield. Ordinary rivals stay hidden until Fight. Peek at the fixed Round 8 Champion anytime. Only the final fight decides the crown.",
        ),
        (
            "06   Controls & shortcuts",
            "Drag owned card to banner  ·  Sell +1g     U  ·  Undo\nRight-click or Z  ·  3D Card Zoom\nI  ·  Infuse     R  ·  Reverse     S  ·  Sell\nP  ·  Champion     C  ·  Codex     G  ·  Guide     Esc  ·  Close",
        ),
    ];
    for (i, (name, body)) in sections.into_iter().enumerate() {
        let x = 106. + (i % 2) as f32 * 870.;
        let y = 186. + (i / 2) as f32 * 284.;
        s.fill(Area(x, y, 834., 260.), PANEL);
        s.text(Area(x + 28., y + 16., 776., 54.), name, 23., GOLD);
        s.text(Area(x + 28., y + 78., 772., 152.), body, 20., TEXT);
    }
}
