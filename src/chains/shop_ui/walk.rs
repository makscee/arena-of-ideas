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
    let drag_at = |from: Area, to: Area, t: f32| Pointer {
        at: from.center().lerp(to.center(), t),
        down: false,
        up: false,
    };
    let sell_banner = table::SELL_BANNER_AREA;
    vec![
        // 1. Clean initial Shop, keyboard focus, Champion peek & corner Guide/Codex/Settings
        (Check, "shop"),
        (Key(KeyCode::Tab), "focus"),
        (Click(Peek), "champion"),
        (Key(KeyCode::Escape), "closed"),
        (Click(Ui(Open(Guide))), "guide"),
        (Click(Close), ""),
        (Click(Ui(Open(Settings))), "settings"),
        (Click(Ui(Connectors)), ""),
        (Click(Ui(Connectors)), ""),
        (Click(Close), ""),
        (Key(KeyCode::KeyC), "codex"),
        (Key(KeyCode::KeyM), ""),
        (Key(KeyCode::KeyA), ""),
        (Key(KeyCode::KeyN), ""),
        (Key(KeyCode::KeyA), "mana"),
        (Key(KeyCode::KeyZ), "no-matches"),
        (Key(KeyCode::Escape), ""),
        // 2. 3D hover tilt + in-place 3D Card Zoom on a shop offer
        (pointer(offer_area(4), false, false), "hover"),
        (Key(KeyCode::KeyZ), "zoom-offer"),
        (Key(KeyCode::Escape), ""),
        // 3. 1-step drag buy (Well -> entry cell 4) with motion burst
        (pointer(offer_area(4), true, false), "pickup"),
        (
            drag_at(offer_area(4), square(false, 4), 0.30),
            "motion:drag-01",
        ),
        (
            drag_at(offer_area(4), square(false, 4), 0.65),
            "motion:drag-02",
        ),
        (
            drag_at(offer_area(4), square(false, 4), 0.92),
            "motion:drag-03",
        ),
        (pointer(square(false, 4), false, false), "drag"),
        (pointer(square(false, 4), false, true), "bought"),
        // 4. 1-step click buy (Bolt -> cell 5) showing legal drop cues & live board chain-flow connectors
        (Click(Offer(0)), "bolt"),
        (Click(Cell(5)), "pair"),
        // 5. Move / Swap on board + Undo
        (pointer(square(false, 5), true, false), ""),
        (pointer(square(false, 4), false, false), "swap"),
        (pointer(square(false, 4), false, true), "swapped"),
        (Click(Undo), ""),
        // 6. Tactile Drag-to-Sell banner (sells immediately on release) + Undo
        (pointer(square(false, 5), true, false), ""),
        (
            drag_at(square(false, 5), sell_banner, 0.55),
            "motion:sell-drag-01",
        ),
        (
            Pointer {
                at: Vec2::new(sell_banner.0 + 180., sell_banner.center().y),
                down: false,
                up: false,
            },
            "drag-sell",
        ),
        (
            Pointer {
                at: Vec2::new(sell_banner.0 + 180., sell_banner.center().y),
                down: false,
                up: true,
            },
            "sold",
        ),
        (Key(KeyCode::KeyU), "undone"),
        // 7. In-place 3D Card Zoom on owned card
        (pointer(square(false, 4), false, false), ""),
        (Key(KeyCode::KeyZ), "zoom-owned"),
        (Click(Close), ""),
        // 8. Visual Before/After Infuse Preview + Champion Peek preservation + Reverse + Confirm + Undo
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
            assert_eq!(shop.offers, shop_offers(28, 1).map(Some));
            assert_eq!(
                shop.offers.map(|o| o.map(|o| o.id)),
                [
                    Id::Bolt,
                    Id::Barrier,
                    Id::Dynamo,
                    Id::Teacher,
                    Id::Well,
                    Id::Scout,
                ]
                .map(Some)
            );
            let s = g.view();
            assert!(s.has(Action::Shop(Control::Open(Panel::Guide))));
            assert!(s.has(Action::Shop(Control::Open(Panel::Codex))));
            assert!(s.has(Action::Shop(Control::Open(Panel::Settings))));
        }
        "mana" => assert_eq!(g.shop_ui.query, "mana"),
        "no-matches" => assert!(
            !g.view()
                .targets
                .iter()
                .any(|(_, a)| matches!(a, Action::Shop(Control::Detail(_))))
        ),
        "zoom-offer" => {
            assert_eq!(g.shop_ui.zoom, Some(ZoomSource::Offer(4)));
            assert!(g.view().zoom_card.is_some());
        }
        "zoom-owned" => {
            assert_eq!(g.shop_ui.zoom, Some(ZoomSource::Board(4)));
            assert!(g.view().zoom_card.is_some());
        }
        "drag" => assert!(g.shop_ui.drag.is_some() && shop.gold == 6),
        "bought" => {
            assert_eq!(g.choice, Choice::Idle);
            assert_eq!(shop.gold, 3);
            assert_eq!(
                shop.board[4],
                Some(Card::new(Id::Well, offer_dirs(28, 1)[4]))
            );
            assert!(!g.view().board_connectors.is_empty());
        }
        "pair" => {
            assert_eq!(g.choice, Choice::Idle);
            assert_eq!(shop.gold, 0);
            assert_eq!(
                shop.board[5],
                Some(Card::new(Id::Bolt, offer_dirs(28, 1)[0]))
            );
        }
        "drag-sell" => {
            assert!(g.shop_ui.drag.is_some());
            assert_eq!(g.shop_ui.hover, Some(Action::Sell));
            assert!(g.view().has(Action::Sell));
        }
        "sold" => {
            assert_eq!(g.choice, Choice::Idle);
            assert!(shop.board[5].is_none() && shop.gold == 1);
        }
        "undone" => {
            assert_eq!(shop.gold, 0);
            assert_eq!(shop.board[5].unwrap().id, Id::Bolt);
        }
        "returned" => assert_eq!(g.choice, Choice::Pair(4, 5)),
        "swapped" => assert_eq!(shop.board[4].unwrap().id, Id::Bolt),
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
            let s = g.view();
            assert!(
                s.cards.iter().any(|c| c.area == table::INFUSE_RESULT_AREA),
                "visual Infuse workbench must display the rendered fused 3D card"
            );
        }
        "cancel" => assert!(g.choice == Choice::Idle && shop.infuse && shop.board[5].is_some()),
        "fused" | "ready" => {
            assert_eq!(shop.gold, 0);
            assert_eq!(
                shop.board[4],
                Some(Card {
                    id: Id::Well,
                    dir: offer_dirs(28, 1)[4],
                    value: 2,
                    donor: Some(Id::Bolt),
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
            assert_eq!(g.run.record.iter().sum::<u8>(), 1);
        }
        _ => {}
    }
}
