pub(super) mod walk;
use super::{
    app::{Action, Choice, Game},
    model::*,
    render::*,
};

fn pending(choice: Choice) -> Option<Command> {
    match choice {
        Choice::Buy(slot, at, dir) => Some(Command::Buy { slot, at, dir }),
        Choice::Pair(receiver, donor) => Some(Command::Infuse { receiver, donor }),
        _ => None,
    }
}
pub fn accept(g: &mut Game, a: Action) -> bool {
    use Choice::*;
    let s = &g.run.shop;
    let mut cmd = None;
    let choice = match (g.choice, a) {
        (_, Action::Cancel) if g.choice != Idle => Idle,
        (_, Action::Undo) => {
            cmd = Some(Command::Undo);
            Idle
        }
        (Idle, Action::Fight) => {
            cmd = Some(Command::Fight);
            Idle
        }
        (Idle, Action::Infuse) if can_fuse(s) => Infuse,
        (Idle, Action::Offer(i)) if available(s, i) => Offer(i),
        (Offer(i), Action::Cell(j)) if s.board.get(j) == Some(&None) => Buy(i, j, Direction::Right),
        (Buy(i, j, _), Action::Aim(d)) => Buy(i, j, d),
        (Idle, Action::Cell(i)) if s.board.get(i).is_some_and(Option::is_some) => Owned(i),
        (Owned(i), Action::Cell(j)) => {
            cmd = Some(Command::Move(i, j));
            Idle
        }
        (Owned(i), Action::Sell) => {
            cmd = Some(Command::Sell(i));
            Idle
        }
        (Infuse, Action::Cell(i)) if plain(s, i) => Receiver(i),
        (Receiver(i), Action::Cell(j)) if i != j && plain(s, j) => Pair(i, j),
        (Pair(i, j), Action::Reverse) => Pair(j, i),
        (c, Action::Confirm) if pending(c).is_some() => {
            cmd = pending(c);
            Idle
        }
        _ => return false,
    };
    if let Some(cmd) = cmd
        && !g.run.accept(cmd)
    {
        return false;
    }
    g.choice = choice;
    true
}
fn plain(s: &Shop, i: usize) -> bool {
    s.board
        .get(i)
        .is_some_and(|c| c.is_some_and(|c| c.donor.is_none()))
}
fn can_fuse(s: &Shop) -> bool {
    s.infuse && (0..12).filter(|i| plain(s, *i)).count() >= 2
}
fn available(s: &Shop, i: usize) -> bool {
    s.offers
        .get(i)
        .is_some_and(|id| id.is_some_and(|id| id.playable() && id.price() <= s.gold))
        && s.board.contains(&None)
}
pub fn offer_area(i: usize) -> Area {
    square(true, i % 3 + 4 * (i / 3))
}
pub fn view(g: &Game, s: &mut Scene) {
    use Choice::*;
    let run = &g.run;
    let shop = &run.shop;
    s.text(Area(34., 14., 342., 60.), "YOUR BOARD", 26., TEXT);
    s.text(
        Area(368., 14., 500., 60.),
        format!("Seed {}   ·   Practice", run.seed),
        17.,
        MUTED,
    );
    board(s, false, &shop.board, None, run.round);
    s.fill(Area(884., 0., 152., 1000.), PANEL);
    s.center(
        Area(884., 32., 152., 42.),
        format!("SHOP  {}", run.round),
        21.,
        MUTED,
    );
    s.center(
        Area(884., 96., 152., 64.),
        format!("{}g", shop.gold),
        42.,
        GOLD,
    );
    let rail = |y| Area(893., y, 134., 52.);
    if g.peek {
        s.text(
            Area(1052., 14., 750., 60.),
            "CHAMPION   /   Practice preview",
            25.,
            GOLD,
        );
        board(s, true, &run.champion, None, 8);
        s.button(rail(210.), "Close", Action::Close, true, true);
        s.center(
            Area(0., 1004., 1920., 66.),
            "Scout enters first. Well supplies Mana for Bolt.     Esc   ·   Return to shop",
            19.,
            TEXT,
        );
        return;
    }
    s.button(rail(210.), "Champion", Action::Peek, true, false);
    s.button(
        rail(294.),
        "Infuse",
        Action::Infuse,
        g.choice == Idle && can_fuse(shop),
        false,
    );
    s.button(rail(358.), "Undo", Action::Undo, run.can_undo(), false);
    if let Owned(_) = g.choice {
        s.button(rail(428.), "Sell   +1g", Action::Sell, true, false);
    }
    if g.choice != Idle {
        s.button(rail(760.), "Cancel", Action::Cancel, true, false);
    }
    s.button(rail(886.), "Fight", Action::Fight, g.choice == Idle, true);
    s.text(Area(1052., 14., 650., 60.), "MARKET", 26., TEXT);
    s.text(
        Area(1690., 14., 210., 60.),
        format!(
            "Tier {}   ·   {}g",
            ["I", "II", "III", "IV"][usize::from((run.round - 1) / 2)],
            if run.round < 5 { "3" } else { "3–4" }
        ),
        19.,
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
            s.targets.push((a, Action::Cell(i)))
        }
        if matches!(g.choice,Owned(j)|Receiver(j)|Pair(j,_) if i==j) {
            s.border(a.inset(-4.), 3., GOLD);
        }
        if matches!(g.choice,Pair(_,j) if i==j) {
            s.border(a.inset(-4.), 3., ROSE);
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
            if g.choice == Idle && available(shop, i) {
                s.targets.push((a, Action::Offer(i)))
            }
            if matches!(g.choice,Offer(j)|Buy(j,_,_) if i==j) {
                s.border(a.inset(-4.), 3., GOLD)
            }
            let price = if id.playable() {
                format!("{}g", id.price())
            } else {
                "Preview".into()
            };
            let tag = Area(a.0 + 123., a.1 + 48., 68., 26.);
            s.fill(tag, INK);
            s.center(tag, price, 15., if id.playable() { GOLD } else { MUTED });
        } else {
            slot(s, a, "Bought", false);
        }
    }
    let (title, hint) = match g.choice {
        Idle if can_fuse(shop) => (
            "Infuse or fight",
            "Infuse combines two cards for free. Choose which effect goes first.",
        ),
        Idle if shop.gold < 3 => (
            "Ready to fight",
            "Fight locks your board. Your practice rival has no cards.",
        ),
        Idle => (
            "Choose a card",
            "Start at A2. Follow the arrows until a gap, edge or repeat.",
        ),
        Offer(_) => (
            "Place your card",
            "Pick an empty square on your board. You pay only after confirming.",
        ),
        Buy(_, _, _) => (
            "Choose an arrow",
            "Choose where the chain goes next. Use the arrow keys or the controls below.",
        ),
        Owned(_) => (
            "Move or sell",
            "Choose another square to move or swap. Selling gives you 1g.",
        ),
        Infuse => (
            "Choose a receiver",
            "Pick the card that keeps its name, square and arrow.",
        ),
        Receiver(_) => (
            "Choose a donor",
            "Its effect goes second. Its square will become empty.",
        ),
        Pair(_, _) => (
            "Check the order",
            "Reverse swaps the receiver and donor. Confirm to spend your free Infuse.",
        ),
    };
    s.text(Area(1690., 112., 196., 80.), title, 23., GOLD);
    s.text(Area(1690., 198., 195., 172.), hint, 18., TEXT);
    s.text(Area(1690., 424., 194., 36.), "INFUSE", 16., MUTED);
    s.text(
        Area(1690., 466., 194., 38.),
        if shop.infuse { "1 free use" } else { "Used" },
        20.,
        if shop.infuse { GREEN } else { MUTED },
    );
    if let Some(cmd) = pending(g.choice) {
        let (preview, t) = run.preview(cmd).unwrap();
        let end = t.end()[0];
        let (at, label) = match g.choice {
            Buy(_, j, d) => {
                for (dir, dx, dy) in [
                    (Direction::Up, 1., 0.),
                    (Direction::Left, 0., 1.),
                    (Direction::Right, 2., 1.),
                    (Direction::Down, 1., 2.),
                ] {
                    s.button(
                        Area(1692. + dx * 62., 533. + dy * 54., 56., 46.),
                        dir.arrow(),
                        Action::Aim(dir),
                        true,
                        d == dir,
                    );
                }
                (
                    j,
                    format!("Buy at {}   ·   −{}g", coord(j), shop.gold - preview.gold),
                )
            }
            Pair(i, j) => {
                s.button(
                    Area(1690., 575., 196., 54.),
                    "Reverse",
                    Action::Reverse,
                    true,
                    false,
                );
                (i, format!("Keep {}   ·   Free {}", coord(i), coord(j)))
            }
            _ => unreachable!(),
        };
        let card = preview.board[at].unwrap();
        s.border(square(false, at).inset(-4.), 3., GOLD);
        ChainCardFace {
            card,
            active: false,
            offer: false,
        }
        .draw(s, square(true, 8));
        s.text(Area(1280., 727., 390., 60.), label, 25., TEXT);
        s.text(
            Area(1280., 782., 390., 54.),
            format!("V{}   {}    ·    Empty rival", card.value, card.dir.arrow()),
            19.,
            MUTED,
        );
        s.text(
            Area(1280., 831., 390., 48.),
            format!("{} damage    ·    {} Mana", end.score, end.mana),
            22.,
            GREEN,
        );
        if !t.ticks.iter().any(|tick| tick.actors[0] == Some(at)) {
            let mut isolated = [None; 12];
            isolated[4] = Some(card);
            let first = duel([isolated, [None; 12]], 1).end()[0];
            s.text(
                Area(1280., 884., 404., 40.),
                format!("{} is off route.", coord(at)),
                18.,
                ROSE,
            );
            s.text(
                Area(1280., 927., 408., 38.),
                format!("If first: {} damage, {} Mana", first.score, first.mana),
                18.,
                TEXT,
            );
        }
        s.button(
            Area(1690., 872., 196., 60.),
            "Confirm",
            Action::Confirm,
            true,
            true,
        );
    } else {
        s.fill(Area(1052., 724., 834., 218.), PANEL);
        s.text(
            Area(1080., 744., 750., 50.),
            "A2   →   CHAIN ENTRY",
            20.,
            GOLD,
        );
        s.text(Area(1080.,798.,754.,102.),"Your first card fires here. Each arrow leads to the next card.\nMana, Charge and Shield last for one battle.",20.,TEXT);
    }
    s.fill(Area(34., 1009., 1852., 1.), LINE);
    s.center(
        Area(0., 1016., 1920., 52.),
        "Tab   Focus      ·      Enter   Select      ·      ↑ → ↓ ←   Aim      ·      Esc   Cancel",
        17.,
        MUTED,
    );
}
