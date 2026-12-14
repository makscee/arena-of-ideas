use super::{preview::Preview, *};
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
fn inspect(g: &Game) -> Vec<(String, Card, bool)> {
    let r = run(g);
    let mut list = Vec::new();
    for (i, offer) in r.shop.offers.iter().enumerate() {
        if let Some(offer) = offer {
            list.push((
                format!("Offer {}   ·   {}g", i + 1, offer.id.price()),
                Card::new(offer.id, offer.dir),
                true,
            ));
        }
    }
    for (label, b) in [("Your board", &r.shop.board), ("Champion", &r.champion)] {
        for (i, c) in b.iter().enumerate() {
            if let Some(card) = c {
                list.push((format!("{label}   ·   {}", coord(i)), *card, false));
            }
        }
    }
    list
}
fn notes(p: &Preview) -> Vec<String> {
    let mut rows: Vec<_> = p
        .growth()
        .into_iter()
        .map(|x| format!("Blacksmith at shop end   ·   {x}"))
        .collect();
    rows.extend(p.skipped());
    rows
}
pub(super) fn pages(g: &Game) -> usize {
    match g.shop_ui.panel {
        Some(Codex) => matches(g).len().div_ceil(8),
        Some(Inspect) => inspect(g).len().div_ceil(6),
        Some(Routes) => notes(&Preview::new(g, None)).len().div_ceil(8),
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
        Inspect => "Inspect cards",
        Settings => "Shop settings",
        Routes => "Route details",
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
            for (i, (label, hidden, action)) in [
                (
                    "Number each card by chain and step",
                    g.shop_ui.hide_markers,
                    Markers,
                ),
                ("Show tips between actions", g.shop_ui.hide_hints, Hints),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 320. + i as f32 * 102.;
                s.text(Area(106., y, 800., 60.), label, 22., TEXT);
                s.button(
                    Area(940., y, 160., 60.),
                    if hidden { "Off" } else { "On" },
                    Ui(action),
                    true,
                    !hidden,
                );
            }
        }
        Codex => codex(g, s),
        Inspect => {
            s.text(Area(106.,172.,1600.,62.),"Current cards before pending changes   ·   V is the number at top left. Both fused effects use it.",20.,MUTED);
            for (i, (title, card, offer)) in
                inspect(g).into_iter().skip(page * 6).take(6).enumerate()
            {
                let x = 106. + (i % 3) as f32 * 578.;
                let y = 270. + (i / 3) as f32 * 364.;
                ChainCardFace {
                    card,
                    offer,
                    active: false,
                }
                .draw(s, Area(x, y, 198., 278.));
                s.text(Area(x + 220., y, 330., 46.), title, 19., GOLD);
                for (line, id) in card.lines().enumerate() {
                    s.text(
                        Area(x + 220., y + 50. + line as f32 * 112., 310., 104.),
                        format!("{}   ·   V{}\n{}", id.def().name, card.value, id.def().rule),
                        18.,
                        TEXT,
                    );
                }
            }
        }
        Routes => {
            let p = Preview::new(g, None);
            s.text(
                Area(106., 186., 1600., 52.),
                format!(
                    "{}    /    After shop end, against an empty rival",
                    p.effect(g)
                ),
                22.,
                GREEN,
            );
            for k in 1..=entry_count(run(g).round) {
                s.text(
                    Area(106., 268. + (k - 1) as f32 * 64., 1650., 58.),
                    format!("Chain {k}     {}", p.route(k)),
                    23.,
                    TEXT,
                );
            }
            s.text(Area(106.,466.,1660.,62.),"Numbers follow activation order across branches. The final stop follows the last printed arrow.",19.,MUTED);
            let rows = notes(&p);
            if rows.is_empty() {
                s.text(
                    Area(106., 572., 1460., 52.),
                    "No skipped lines or shop-end changes.",
                    21.,
                    TEXT,
                );
            }
            for (i, line) in rows.into_iter().skip(page * 8).take(8).enumerate() {
                s.text(
                    Area(106., 566. + i as f32 * 52., 1600., 46.),
                    line,
                    20.,
                    TEXT,
                );
            }
        }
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
    s.text(Area(792.,710.,914.,154.),format!("Starts at V{}. V means current Value.\nAura applies to your board. Global applies to both.\nBoth work even when their card is off route.",d.value),20.,MUTED);
}
fn guide(s: &mut Scene) {
    let sections = [
        (
            "01   Build a chain",
            "Start at A2. Each shop card arrives with its arrow. Drag an offer or click it and an empty square to buy immediately. Arrows stay attached when you move. Follow them until an edge, gap or repeat. A new chain can visit again.",
        ),
        (
            "02   Pay for effects",
            "Well before Bolt makes Mana to spend. Bolt needs at least 1. If a cost cannot be paid, only that line skips. Mana, Charge and Shield carry across chains and reset after battle.",
        ),
        (
            "03   Infuse once per shop",
            "Combine two plain cards for free. Keep the first square and arrow. Average both Values and round down. At equal timing, read the receiver first. No Buy or Sell triggers.",
        ),
        (
            "04   Plan eight shops",
            "Carry gold and gain 6g each shop. Tiers I and II cost 3g, III and IV cost 4g. Shop 3 adds D1 and tier II, shop 5 adds D3 and III, shop 7 adds IV. Sell for 1g. Undo before Fight.",
        ),
        (
            "05   Win the crown",
            "Each chain scores damage left after Shield. Ordinary rivals stay hidden until Fight. The fixed Champion awaits in round 8. Only that fight decides the crown. A tie is a draw.",
        ),
        (
            "06   Keys and practice",
            "Tab / Shift Tab  ·  focus     Enter  ·  choose\nEsc  ·  cancel or close\nI  Infuse     R  reverse     S  sell     U  undo\nP  Champion     C  Codex     G  guide\nPractice copies the shop. Exit discards it.",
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
