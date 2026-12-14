use super::{preview::Preview, *};
use Action::Shop as Ui;
use Choice::*;
use Control::*;
use Panel::*;

fn rail(y: f32) -> Area {
    Area(893., y, 134., 49.)
}

pub(super) fn key_hint(g: &Game) -> &'static str {
    if g.shop_ui.practice.is_some() {
        "PRACTICE    ·    Exit copy discards every change. Your run stays untouched."
    } else if matches!(g.choice, Owned(_)) {
        "Tab   Focus      ·      Enter   Select      ·      Arrows stay attached when you move.      ·      Esc   Cancel      ·      G   Guide & keys"
    } else {
        "Tab   Focus      ·      Enter   Select      ·      ↑ → ↓ ←   Aim      ·      Esc   Cancel      ·      G   Guide & keys"
    }
}

pub fn view(g: &Game, s: &mut Scene) {
    if g.shop_ui.panel.is_some() {
        panels::view(g, s);
        return;
    }
    let r = run(g);
    let shop = &r.shop;
    let practice = g.shop_ui.practice.is_some();
    let hover = if g.shop_ui.drag.is_some() {
        g.shop_ui.hover
    } else {
        g.focus.or(g.shop_ui.hover)
    };
    let p = Preview::new(g, if g.peek { None } else { hover });
    s.heading(
        34.,
        834.,
        if practice { "Practice" } else { "Your Board" },
        if practice { GREEN } else { TEXT },
    );
    s.serif(
        Area(34., 66., 620., 30.),
        format!(
            "Seed {}     ·     {}W   {}D   {}L",
            r.seed, r.record[0], r.record[1], r.record[2]
        ),
        17.,
        MUTED,
    );
    board(
        s,
        false,
        if g.peek { &shop.board } else { &p.shop.board },
        None,
        r.round,
    );
    s.rail();
    s.divider(903., 157., 114.);
    s.divider(903., 468., 114.);
    s.serif(
        Area(884., 19., 152., 42.),
        format!("Round {} / 8", r.round),
        21.,
        TEXT,
    );
    s.serif(Area(884., 59., 152., 32.), "GOLD", 16., MUTED);
    s.serif(Area(884., 85., 152., 60.), shop.gold.to_string(), 39., GOLD);
    if g.peek {
        s.heading(1052., 834., "Champion", GOLD);
        s.serif(
            Area(1052., 66., 620., 30.),
            "Final fight   ·   Round 8",
            17.,
            MUTED,
        );
        board(s, true, &r.champion, None, 8);
        s.button(rail(210.), "Close", Action::Close, true, true);
        s.center(
            Area(0., 1004., 1920., 66.),
            "This board stays fixed until the final fight.     Esc   ·   Return to shop",
            19.,
            TEXT,
        );
        return;
    }
    if !g.shop_ui.hide_markers {
        preview::markers(s, &p, r.round);
    }
    s.button(rail(180.), "Champion", Action::Peek, true, false);
    s.button(
        rail(252.),
        "Infuse",
        Action::Infuse,
        g.choice == Idle && can_fuse(shop),
        false,
    );
    s.center(
        Area(886., 303., 148., 36.),
        if shop.infuse { "1 free use" } else { "Used" },
        17.,
        if shop.infuse { GREEN } else { MUTED },
    );
    s.button(rail(351.), "Undo", Action::Undo, r.can_undo(), false);
    if let Owned(_) = g.choice {
        s.button(rail(412.), "Sell   +1g", Action::Sell, true, false);
    }
    for (i, (panel, name)) in [
        (Guide, "Guide"),
        (Codex, "Codex"),
        (Inspect, "Inspect"),
        (Settings, "Settings"),
    ]
    .into_iter()
    .enumerate()
    {
        s.button(
            rail(482. + i as f32 * 60.),
            name,
            Ui(Open(panel)),
            true,
            false,
        );
    }
    if practice {
        s.button(rail(722.), "Exit copy", Ui(Leave), true, true);
    } else {
        s.button(
            rail(722.),
            "Practice",
            Ui(Practice),
            g.choice == Idle,
            false,
        );
    }
    if g.choice != Idle {
        s.button(rail(799.), "Cancel", Action::Cancel, true, false);
    }
    s.button(
        rail(904.),
        "Fight",
        Action::Fight,
        g.choice == Idle && !practice,
        true,
    );
    s.heading(1052., 834., "Merchant", TEXT);
    s.serif(
        Area(1052., 65., 834., 30.),
        format!(
            "Tier {} unlocked    ·    {} gold per card",
            ["I", "II", "III", "IV"][usize::from((r.round - 1) / 2)],
            if r.round < 5 { "3" } else { "3–4" }
        ),
        18.,
        GOLD,
    );
    for (i, card) in shop.board.iter().enumerate() {
        let a = square(false, i);
        let valid = match g.choice {
            Idle => card.is_some(),
            Owned(j) => j != i,
            Offer(_) => card.is_none(),
            Infuse => plain(shop, i),
            Receiver(j) => plain(shop, i) && j != i,
            _ => false,
        };
        if valid {
            s.targets.push((a, Action::Cell(i)));
        }
        if matches!(g.choice,Owned(j)|Receiver(j)|Pair(j,_)|Buy(_,j,_) if i==j) {
            s.border(a.inset(-4.), 3., GOLD);
        }
        if matches!(g.choice,Pair(_,j) if i==j) {
            s.border(a.inset(-4.), 3., ROSE);
            s.center(Area(a.0, a.1 + 174., 198., 36.), "FREED", 18., ROSE);
        }
    }
    for (i, id) in shop.offers.iter().enumerate() {
        let a = offer_area(i);
        if let Some(id) = id {
            ChainCardFace {
                card: Card::new(*id, Direction::Right),
                active: false,
                offer: true,
            }
            .draw(s, a);
            s.price(a, id.price(), shop.gold >= id.price());
            if g.choice == Idle && available(shop, i) {
                s.targets.push((a, Action::Offer(i)));
            }
            if matches!(g.choice,Offer(j)|Buy(j,_,_) if i==j) {
                s.border(a.inset(-4.), 3., GOLD);
            }
        } else {
            slot(s, a, "Bought", false);
        }
    }
    s.divider(1690., 100., 196.);
    s.divider(1690., 681., 196.);
    guidance(g, s);
    preview::draw(g, s, &p);
    s.button(
        Area(1690., 700., 196., 52.),
        "Route details",
        Ui(Open(Routes)),
        true,
        false,
    );
    if pending(g.choice).is_some() {
        s.button(
            Area(1690., 908., 196., 70.),
            "Confirm",
            Action::Confirm,
            true,
            true,
        );
    }
    s.fill(Area(34., 1009., 1852., 1.), LINE);
    s.center(
        Area(0., 1016., 1920., 52.),
        key_hint(g),
        17.,
        if practice { GREEN } else { MUTED },
    );
    // Last in the scene paints above every card without stealing its target.
    if let Some(pos) = g.shop_ui.drag {
        let a = Area(
            (pos.x + 16.).clamp(0., 1700.),
            (pos.y - 60.).clamp(0., 1034.),
            218.,
            44.,
        );
        let label = match (g.choice, g.shop_ui.hover) {
            (Offer(_), Some(Action::Cell(j))) => format!("Place at {}", coord(j)),
            (Owned(_), Some(Action::Cell(j))) => format!(
                "{} to {}",
                if shop.board[j].is_some() {
                    "Swap"
                } else {
                    "Move"
                },
                coord(j)
            ),
            (Owned(_), Some(Action::Sell)) => "Release, then click Sell".into(),
            _ => "Invalid drop".into(),
        };
        let card = match g.choice {
            Offer(i) => shop.offers[i].map(|id| Card::new(id, Direction::Right)),
            Owned(i) => shop.board[i],
            _ => None,
        };
        if let Some(card) = card {
            let ghost = Area(a.0, a.1, 218., 84.);
            let y = ghost.1.min(990.);
            s.panel(Area(a.0, y, 218., 84.));
            s.border(Area(a.0, y, 218., 84.), 2., ink(card.id));
            s.title(Area(a.0, y + 3., 218., 42.), card.id.def().name, 26., TEXT);
            s.serif(Area(a.0, y + 41., 218., 35.), label, 17., GOLD);
        }
    }
}

fn guidance(g: &Game, s: &mut Scene) {
    let r = run(g);
    let shop = &r.shop;
    let area = |y, h| Area(1690., y, 196., h);
    if let Pair(i, j) = g.choice {
        s.text(area(104., 44.), "Infuse order", 22., GOLD);
        s.text(
            area(155., 70.),
            "Both lines use the average V, rounded down.",
            17.,
            TEXT,
        );
        for (index, (receiver, donor)) in [(i, j), (j, i)].into_iter().enumerate() {
            let (after, t) = r.preview(Command::Infuse { receiver, donor }).unwrap();
            let c = after.board[receiver].unwrap();
            let end = t.end()[0];
            let y = 246. + index as f32 * 164.;
            let color = if index == 0 { GOLD } else { MUTED };
            s.fill(area(y, 154.), PANEL);
            s.border(area(y, 154.), 2., color);
            s.center(
                area(y + 6., 48.),
                format!(
                    "1  {} {}\n2  {}",
                    c.id.def().name,
                    c.dir.arrow(),
                    c.donor.unwrap().def().name
                ),
                17.,
                color,
            );
            s.center(
                area(y + 57., 43.),
                format!("{} V{}  ·  free {}", coord(receiver), c.value, coord(donor)),
                16.,
                TEXT,
            );
            s.center(
                area(y + 98., 50.),
                format!("{} damage\n{} Mana", end.score, end.mana),
                17.,
                GREEN,
            );
        }
        s.button(area(594., 56.), "Reverse", Action::Reverse, true, false);
        s.center(
            area(767., 115.),
            "Confirm the top order. Infuse uses no gold and triggers no Buy or Sell.",
            17.,
            TEXT,
        );
        return;
    }
    let (title, hint) = match g.choice {
        Offer(_) if g.shop_ui.invalid => {
            ("Invalid drop", "Pick an empty square. Nothing was spent.")
        }
        Owned(_) if g.shop_ui.invalid => (
            "Invalid drop",
            "Drop onto a square to move. Click Sell for gold. Nothing changed.",
        ),
        Idle if !shop.board.contains(&None) => (
            "Board full",
            if can_fuse(shop) {
                "Infuse two plain cards or sell one to open a square."
            } else {
                "Select a card to sell it. You can still swap cards."
            },
        ),
        Idle if shop.board.iter().all(Option::is_none) && !(0..6).any(|i| available(shop, i)) => (
            "No purchases",
            "Undo to recover a card. An empty board scores zero.",
        ),
        Idle if shop.board.iter().all(Option::is_none) => (
            "Start at A2",
            "Click or drag a card to A2. Aim at the next square and confirm.",
        ),
        Idle if can_fuse(shop) => (
            "Try Infuse",
            "Two plain cards can share a square. Compare both orders before committing.",
        ),
        Idle if !shop
            .offers
            .iter()
            .flatten()
            .any(|id| id.price() <= shop.gold) =>
        {
            (
                "Build ready",
                if r.round < 8 {
                    "Move cards freely or sell for 1g. Unspent gold carries over."
                } else {
                    "Last shop. Move or sell before the Crown fight."
                },
            )
        }
        Idle => (
            "Extend a path",
            "Aim at your next card. A gap, edge or repeat stops that branch.",
        ),
        Offer(_) => (
            "Place a card",
            "Select a vacancy. A preview costs nothing. Confirm after aiming.",
        ),
        Buy(..) => (
            "Aim the arrow",
            "The arrow stays with the card. Choose the next step, then confirm.",
        ),
        Owned(_) => (
            "Move or sell",
            "Choose another square to move or swap. Sell removes this card for 1g.",
        ),
        Infuse => (
            "Keep which?",
            "Choose a plain card to keep its name, square and arrow.",
        ),
        Receiver(_) => (
            "Add a line",
            "Choose another plain card. Its square will become empty.",
        ),
        Pair(..) => unreachable!(),
    };
    s.serif(
        area(106., 60.),
        title,
        21.,
        if g.shop_ui.invalid { ROSE } else { GOLD },
    );
    if !g.shop_ui.hide_hints || g.choice != Idle {
        s.text(area(163., 198.), hint, 19., TEXT);
    }
    if let Buy(_, _, d) = g.choice {
        for (dir, dx, dy) in [
            (Direction::Up, 1., 0.),
            (Direction::Left, 0., 1.),
            (Direction::Right, 2., 1.),
            (Direction::Down, 1., 2.),
        ] {
            s.button(
                Area(1694. + dx * 66., 440. + dy * 62., 56., 54.),
                dir.arrow(),
                Action::Aim(dir),
                true,
                d == dir,
            );
        }
    } else {
        let unlock = match r.round {
            1 | 2 => "Round 3\nD1 opens ↓\nTier II · 3g",
            3 | 4 => "D1 open ↓\nRound 5 adds D3 ↑ and Tier III · 4g",
            5 | 6 => "D3 open ↑\nRound 7 adds Tier IV · 4g",
            7 => "Tier IV open\nOne in the opening offers",
            _ => "Final fight\nBeat the Champion to win the crown.",
        };
        s.divider(1690., 382., 196.);
        s.text(area(400., 120.), unlock, 18., BLUE);
        if !g.shop_ui.hide_markers {
            s.text(
                area(542., 112.),
                "Route marks\n1.2 = chain 1\nstep 2",
                17.,
                MUTED,
            );
        }
    }
    if matches!(g.choice, Buy(..)) {
        s.text(
            area(767., 115.),
            "Check the forecast before you spend gold.",
            18.,
            MUTED,
        );
    } else if g.shop_ui.practice.is_none() && !g.shop_ui.hide_hints {
        s.text(
            area(790., 130.),
            "Try a move in Practice. Exit to discard it.",
            18.,
            MUTED,
        );
    }
}
