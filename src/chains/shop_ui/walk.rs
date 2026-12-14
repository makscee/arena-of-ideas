use super::*;
use crate::chains::walk::Input;
use bevy::prelude::KeyCode;

pub(crate) fn steps() -> Vec<(Input, &'static str)> {
    use Action::{Shop as Ui, *};
    use Control::*;
    use Input::*;
    use Panel::*;
    let pointer = |area: Area, down, up| Pointer {
        at: area.center(),
        down,
        up,
    };
    vec![
        (Check, "shop"),
        (Key(KeyCode::Tab), "focus"),
        (Click(Peek), "champion"),
        (Key(KeyCode::Escape), "closed"),
        (Key(KeyCode::KeyG), "guide"),
        (Click(Close), ""),
        (Click(Ui(Open(Settings))), "settings"),
        (Click(Ui(Markers)), ""),
        (Click(Ui(Markers)), ""),
        (Click(Close), ""),
        (Key(KeyCode::KeyC), "codex"),
        (Key(KeyCode::KeyM), ""),
        (Key(KeyCode::KeyA), ""),
        (Key(KeyCode::KeyN), ""),
        (Key(KeyCode::KeyA), "mana"),
        (Key(KeyCode::KeyZ), "no-matches"),
        (Key(KeyCode::Escape), ""),
        (Click(Ui(Practice)), "practice"),
        (pointer(offer_area(0), false, false), "hover"),
        (pointer(offer_area(0), true, false), "pickup"),
        (pointer(square(false, 4), false, false), "drag"),
        (pointer(square(false, 4), false, true), "drop"),
        (Key(KeyCode::Enter), "skipped"),
        (Click(Ui(Open(Routes))), "details"),
        (Click(Close), ""),
        (pointer(offer_area(4), true, false), ""),
        (pointer(square(false, 4), false, true), "occupied"),
        (Key(KeyCode::Escape), "recovered"),
        (pointer(square(false, 4), true, false), ""),
        (pointer(square(false, 5), false, false), "move"),
        (pointer(square(false, 5), false, true), "moved"),
        (Key(KeyCode::KeyU), "undone"),
        (Click(Ui(Leave)), "restored"),
        (Click(Offer(4)), "well"),
        (Click(Cell(4)), "aim"),
        (Key(KeyCode::ArrowRight), "right"),
        (Key(KeyCode::Enter), "bought"),
        (Click(Offer(0)), "bolt"),
        (Click(Cell(5)), "second"),
        (Click(Confirm), "pair"),
        (Click(Cell(5)), "owned"),
        (pointer(square(false, 4), false, false), "swap"),
        (Click(Cell(4)), "swapped"),
        (Click(Undo), ""),
        (Click(Cell(4)), ""),
        (Click(Sell), "sold"),
        (Click(Undo), ""),
        (Click(Infuse), "infuse"),
        (Click(Cell(4)), "receiver"),
        (Click(Cell(5)), "preview"),
        (Click(Peek), "peek-pending"),
        (Click(Close), "returned"),
        (Click(Reverse), "reverse"),
        (Key(KeyCode::Escape), "cancel"),
        (Click(Infuse), ""),
        (Click(Cell(4)), ""),
        (Click(Cell(5)), ""),
        (Click(Confirm), "fused"),
        (Click(Ui(Open(Inspect))), "inspect"),
        (Click(Close), ""),
        (Click(Undo), "unfused"),
        (Click(Infuse), ""),
        (Click(Cell(4)), ""),
        (Click(Cell(5)), ""),
        (Click(Confirm), "ready"),
    ]
}
pub(crate) fn check(g: &Game, name: &str) {
    let shop = &g.run.shop;
    match name {
        "shop" => {
            assert_eq!(shop.gold, 6);
            assert_eq!(
                shop.offers,
                [
                    Id::Bolt,
                    Id::Barrier,
                    Id::Dynamo,
                    Id::Teacher,
                    Id::Well,
                    Id::Scout
                ]
                .map(Some)
            );
        }
        "mana" => assert_eq!(g.shop_ui.query, "mana"),
        "no-matches" => assert!(
            !g.view()
                .targets
                .iter()
                .any(|(_, a)| matches!(a, Action::Shop(Control::Detail(_))))
        ),
        "practice" | "occupied" | "drag" | "drop" | "skipped" | "moved" | "undone" => {
            assert_eq!(shop, &Shop::first(28));
            let copy = &g.shop_ui.practice.as_ref().unwrap().shop;
            match name {
                "occupied" => assert!(g.shop_ui.invalid && copy.gold == 3),
                "drag" => assert!(g.shop_ui.drag.is_some() && copy.gold == 6),
                "drop" => assert_eq!(g.choice, Choice::Buy(0, 4, Direction::Right)),
                "skipped" => assert_eq!(
                    preview::Preview::new(g, None).skipped(),
                    ["#1   A2 Bolt skipped · needs 1 Mana"]
                ),
                "moved" => assert!(copy.board[5].is_some() && copy.board[4].is_none()),
                "undone" => assert!(copy.board[4].is_some() && copy.board[5].is_none()),
                _ => {}
            }
        }
        "restored" => assert!(g.shop_ui.practice.is_none() && shop == &Shop::first(28)),
        "returned" => assert_eq!(g.choice, Choice::Pair(4, 5)),
        "swapped" => assert_eq!(shop.board[4].unwrap().id, Id::Bolt),
        "sold" => assert!(shop.board[4].is_none() && shop.gold == 1),
        "unfused" => assert!(shop.infuse && plain(shop, 4) && plain(shop, 5)),
        "focus" => assert!(g.focus.is_some()),
        "champion" => {
            assert!(g.peek);
            assert_eq!(g.view().targets.len(), 1);
        }
        "closed" => assert!(!g.peek && g.focus.is_some()),
        "preview" | "reverse" => {
            let Choice::Pair(receiver, donor) = g.choice else {
                panic!("no pending fusion")
            };
            let (p, t) = g.run.preview(Command::Infuse { receiver, donor }).unwrap();
            assert_eq!(p.board[receiver].unwrap().value, 2);
            assert!(p.board[donor].is_none());
            assert_eq!(t.end()[0].score, if name == "preview" { 3 } else { 0 });
            assert!(shop.infuse);
        }
        "cancel" => assert!(g.choice == Choice::Idle && shop.infuse && shop.board[5].is_some()),
        "fused" | "ready" => {
            assert_eq!(shop.gold, 0);
            assert_eq!(
                shop.board[4],
                Some(Card {
                    id: Id::Well,
                    dir: Direction::Right,
                    value: 2,
                    donor: Some(Id::Bolt)
                })
            );
            assert!(shop.board[5].is_none());
        }
        "shop2" => {
            assert!(g.run.battle.is_none());
            assert_eq!(g.run.round, 2);
            assert_eq!(g.run.shop.gold, 6);
            assert_eq!(g.run.shop.board.iter().flatten().count(), 1);
            assert_eq!(g.run.shop.board[4].unwrap().donor, Some(Id::Bolt));
            assert_eq!(g.run.record, [0, 0, 1]);
        }
        _ => {}
    }
}
