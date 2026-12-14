use super::*;
use crate::chains::walk::Input;
use bevy::prelude::KeyCode;

pub(crate) fn steps() -> Vec<(Input, &'static str)> {
    use Action::*;
    use Input::*;
    vec![
        (Check, "shop"),
        (Key(KeyCode::Tab), "focus"),
        (Click(Peek), "champion"),
        (Key(KeyCode::Escape), "closed"),
        (Click(Offer(4)), "well"),
        (Click(Cell(4)), "aim"),
        (Key(KeyCode::ArrowRight), "right"),
        (Key(KeyCode::Enter), "bought"),
        (Click(Offer(0)), "bolt"),
        (Click(Cell(5)), "second"),
        (Click(Confirm), "pair"),
        (Click(Infuse), "infuse"),
        (Click(Cell(4)), "receiver"),
        (Click(Cell(5)), "preview"),
        (Click(Reverse), "reverse"),
        (Key(KeyCode::Escape), "cancel"),
        (Click(Infuse), ""),
        (Click(Cell(4)), ""),
        (Click(Cell(5)), ""),
        (Click(Confirm), "fused"),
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
        "fused" => {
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
            assert_eq!(g.run.record, [1, 0, 0]);
        }
        _ => {}
    }
}
