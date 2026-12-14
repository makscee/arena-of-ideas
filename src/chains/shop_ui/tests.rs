use super::{preview::Preview, *};
use Action::{Shop as Ui, *};
use Control::*;
use Direction::*;
use Id::*;

fn apply(g: &mut Game, actions: &[Action]) {
    for &a in actions {
        let scene = g.view();
        for (area, target) in &scene.targets {
            assert_eq!(scene.hit(area.center()), Some(*target));
            assert!(
                area.0 >= 0.
                    && area.1 >= 0.
                    && area.0 + area.2 <= 1920.
                    && area.1 + area.3 <= 1080.
            );
        }
        assert!(scene.has(a), "{a:?}");
        assert!(g.accept(a));
    }
}

#[test]
fn reverse_off_route_then_move_to_entry() {
    let mut g = Game::new(28);
    apply(
        &mut g,
        &[
            Offer(4),
            Cell(4),
            Offer(0),
            Cell(5),
            Infuse,
            Cell(4),
            Cell(5),
        ],
    );
    let well_dir = offer_dirs(28, 1)[4];
    let expected_stop = match well_dir.step(4) {
        None => "edge".to_string(),
        Some(c) => format!("gap {}", coord(c)),
    };
    let expected_route = format!("A2  ·  {expected_stop}");
    let check = |g: &Game, damage, mana, route: &str| {
        let p = Preview::new(g, None);
        assert_eq!(p.route(1), route);
        let side = p.timeline.end()[0];
        assert_eq!((side.score, side.mana), (damage, mana));
    };
    check(&g, 3, 1, &expected_route);
    apply(&mut g, &[Reverse]);
    check(&g, 0, 0, "A2 empty");
    let bolt_dir = offer_dirs(28, 1)[0];
    let bolt_stop = match bolt_dir.step(4) {
        None => "edge".to_string(),
        Some(c) => format!("gap {}", coord(c)),
    };
    let bolt_route = format!("A2  ·  {bolt_stop}");
    apply(&mut g, &[Confirm, Cell(5), Cell(4)]);
    check(&g, 0, 2, &bolt_route);
    assert_eq!(
        Preview::new(&g, None).skipped(),
        ["#1   A2 Bolt skipped · needs 1 Mana"]
    );
    assert_eq!(
        Preview::new(&g, None).short_skips(),
        ["Bolt needs 1 Mana"]
    );
    apply(&mut g, &[Undo, Undo]);
    assert!(g.run.shop.infuse && plain(&g.run.shop, 4) && plain(&g.run.shop, 5));
}

#[test]
fn shop_end_is_separate_from_buy_and_sale_growth() {
    let mut g = Game::new(28);
    g.run.shop.board[0] = Some(Card::new(Blacksmith, Down));
    g.run.shop.board[4] = Some(Card::new(Spark, Right));
    g.run.shop.offers[0] = Some(super::Offer {
        id: Sculptor,
        dir: Right,
    });
    let initial = g.run.shop.clone();
    for (slot, id) in [(0, Sculptor), (3, Teacher)] {
        apply(&mut g, &[Offer(slot)]);
        let p = Preview::new(&g, Some(Cell(8)));
        assert_eq!(p.shop.board[8].unwrap().id, id);
        assert_eq!(g.run.shop, initial);
        apply(&mut g, &[Cell(8)]);
        assert_eq!(g.run.shop, p.shop);
        if id == Teacher {
            apply(&mut g, &[Cell(8)]);
            let sale = Preview::new(&g, Some(Sell));
            assert!(sale.effect(&g).contains("A2 now V3"));
            apply(&mut g, &[Sell]);
            assert_eq!(g.run.shop, sale.shop);
        } else {
            assert_eq!(p.shop.board[4].unwrap().dir, Down);
        }
        let p = Preview::new(&g, None);
        assert_eq!(g.run.shop.board[4].unwrap().value, 3);
        assert_eq!(p.growth(), ["A2 V3 → 4"]);
        assert_eq!(p.timeline.end()[0].score, 4);
        if id == Teacher {
            apply(&mut g, &[Undo]);
        }
        apply(&mut g, &[Undo]);
        assert_eq!(initial, g.run.shop);
    }
}

#[test]
fn panel_isolation_and_focus_return() {
    let mut g = Game::new(28);
    apply(
        &mut g,
        &[
            Offer(0),
            Cell(4),
            Offer(4),
            Cell(5),
            Infuse,
            Cell(4),
            Cell(5),
        ],
    );
    let pending = g.choice;
    for panel in [Panel::Guide, Panel::Codex, Panel::Settings] {
        g.focus = Some(Confirm);
        apply(&mut g, &[Ui(Open(panel))]);
        for a in [Undo, Peek, Fight, Confirm, Cell(2)] {
            assert!(!g.accept(a));
        }
        assert!(g.accept(Cancel));
        assert_eq!(g.focus, Some(Confirm));
        assert_eq!(g.choice, pending);
    }
    apply(&mut g, &[Cancel, Undo, Undo]);
    assert_eq!(g.run.shop, super::Shop::first(28));
}

#[test]
fn full_board_and_branch_order_are_model_driven() {
    let mut g = Game::new(28);
    g.run.round = 5;
    g.run.shop.board = [Some(Card::new(Spark, Right)); 12];
    g.run.shop.board[4] = Some(Card::new(Fork, Up));
    g.run.shop.board[5] = Some(Card::new(Spark, Left));
    assert!(!g.view().has(Offer(4)) && !g.accept(Offer(4)));
    let p = Preview::new(&g, None);
    assert_eq!(p.visits(1), [4, 0, 5, 1, 2, 3]);
    assert_eq!(p.route(2), "D1  ·  edge");
    assert_eq!(p.route(3), "D3  ·  edge");
    // Verify Fork branches produce directed connectors for both directions
    let edges = p.edges(1);
    assert!(edges.contains(&(4, 0, false)));
    assert!(edges.contains(&(4, 5, false)));
    apply(
        &mut g,
        &[Infuse, Cell(4), Cell(5), Confirm, Offer(4), Cell(5)],
    );
    assert!(!g.view().has(Offer(0)));
    let bolt_dir = g.run.shop.offers[0].unwrap().dir;
    apply(&mut g, &[Cell(4), Sell, Offer(0), Cell(4)]);
    assert_eq!(g.run.shop.board[4].unwrap().dir, bolt_dir);
}

#[test]
fn cancel_or_undo_at_every_stage() {
    let mut g = Game::new(28);
    g.run.shop.gold = 12;
    apply(&mut g, &[Offer(4), Cell(4), Offer(0), Cell(5)]);
    let initial = g.run.shop.clone();
    for choice in [
        Choice::Offer(2),
        Choice::Owned(4),
        Choice::Infuse,
        Choice::Receiver(4),
        Choice::Pair(4, 5),
    ] {
        g.choice = choice;
        apply(&mut g, &[Cancel]);
        assert_eq!(g.run.shop, initial);
        g.choice = choice;
        apply(&mut g, &[Undo]);
        assert_eq!(g.choice, Choice::Idle);
        assert_eq!(g.run.shop.gold, 9);
        apply(&mut g, &[Offer(0), Cell(5)]);
        assert_eq!(g.run.shop, initial);
    }
}

#[test]
fn drag_to_sell_banner_sells_immediately_while_drag_outside_never_spends() {
    let mut g = Game::new(28);
    // Drag offer outside board: never spends
    let scene = g.view();
    let a = pointer(&mut g, &scene, Some(offer_area(4).center()), true, false).unwrap();
    assert!(g.accept(a));
    let scene = g.view();
    let a = pointer(&mut g, &scene, Some(Vec2::ZERO), false, true).unwrap();
    assert!(g.accept(a));
    assert!(g.shop_ui.invalid);
    assert_eq!(g.run.shop, super::Shop::first(28));

    // Buy Well onto entry cell 4
    apply(&mut g, &[Cell(4)]);
    assert_eq!(g.run.shop.gold, 3);

    // Drag owned Well onto the prominent Drag-to-Sell banner -> sells immediately on release!
    let scene = g.view();
    let a = pointer(&mut g, &scene, Some(square(false, 4).center()), true, false).unwrap();
    assert!(g.accept(a));
    // Move far enough to start drag so SELL_BANNER_AREA appears
    let scene = g.view();
    pointer(&mut g, &scene, Some(table::SELL_BANNER_AREA.center()), false, false);
    assert!(g.shop_ui.drag.is_some());
    let drag_scene = g.view();
    assert_eq!(
        drag_scene.hit(table::SELL_BANNER_AREA.center()),
        Some(Sell)
    );
    // Hovering Sell banner previews the sale live
    pointer(
        &mut g,
        &drag_scene,
        Some(table::SELL_BANNER_AREA.center()),
        false,
        false,
    );
    assert_eq!(
        Preview::new(&g, g.shop_ui.hover).command,
        Some(Command::Sell(4))
    );
    let a = pointer(
        &mut g,
        &drag_scene,
        Some(table::SELL_BANNER_AREA.center()),
        false,
        true,
    )
    .unwrap();
    assert_eq!(a, Sell);
    assert!(g.accept(a));
    assert_eq!(g.run.shop.gold, 4);
    assert!(g.run.shop.board[4].is_none());

    // Undo restores the card cleanly
    apply(&mut g, &[Undo]);
    assert_eq!(g.run.shop.gold, 3);
    assert_eq!(g.run.shop.board[4].unwrap().id, Well);
}

#[test]
fn single_frame_drag_uses_press_and_release_positions_in_order() {
    use bevy::{
        input::{ButtonState, mouse::MouseButtonInput},
        prelude::{Entity, MouseButton},
        window::{CursorMoved, WindowEvent},
    };
    let mut g = Game::new(28);
    let mut journal = crate::chains::journal::Journal::new(28);
    let window = Entity::PLACEHOLDER;
    let moved = |position| {
        WindowEvent::CursorMoved(CursorMoved {
            position,
            window,
            delta: None,
        })
    };
    let button = |state| {
        WindowEvent::MouseButtonInput(MouseButtonInput {
            state,
            button: MouseButton::Left,
            window,
        })
    };
    let expected = g.run.shop.offers[4].unwrap();
    for size in [
        Vec2::new(1600., 900.),
        Vec2::new(960., 540.),
        Vec2::new(640., 360.),
        Vec2::new(1440., 900.),
    ] {
        let scale = (size / DESIGN).min_element();
        let pos = |a: Area| (a.center() - DESIGN / 2.) * scale + size / 2.;
        let batch = [
            moved(pos(offer_area(4))),
            button(ButtonState::Pressed),
            moved(pos(square(false, 4))),
            button(ButtonState::Released),
        ];
        let scene = g.view();
        input(&mut g, &mut journal, &scene, size, false, batch.iter());
        assert_eq!(g.choice, Choice::Idle);
        assert_eq!(g.run.shop.gold, 3);
        assert_eq!(
            g.run.shop.board[4],
            Some(Card::new(expected.id, expected.dir))
        );
        assert!(journal.cue.is_none(), "drop must not repeat the flight");
        assert!(journal.apply(&mut g, Undo));
    }
    crate::chains::journal::replay(&journal.path).unwrap();
    std::fs::remove_file(journal.path).unwrap();
}

#[test]
fn right_click_and_z_open_3d_card_zoom_on_offer_owned_and_champion() {
    use bevy::{
        input::{ButtonState, mouse::MouseButtonInput},
        prelude::{Entity, MouseButton},
        window::{CursorMoved, WindowEvent},
    };
    let mut g = Game::new(28);
    let mut journal = crate::chains::journal::Journal::new(28);
    let window = Entity::PLACEHOLDER;
    let size = Vec2::new(1920., 1080.);

    // Right-click on offer 4 opens 3D zoom card
    let batch = [
        WindowEvent::CursorMoved(CursorMoved {
            position: offer_area(4).center(),
            window,
            delta: None,
        }),
        WindowEvent::MouseButtonInput(MouseButtonInput {
            state: ButtonState::Pressed,
            button: MouseButton::Right,
            window,
        }),
    ];
    let scene = g.view();
    input(&mut g, &mut journal, &scene, size, false, batch.iter());
    assert_eq!(g.shop_ui.zoom, Some(ZoomSource::Offer(4)));
    assert_eq!(g.view().zoom_card.unwrap().card.id, Well);

    // Close zoom via Cancel / Esc
    assert!(g.accept(Cancel));
    assert!(g.shop_ui.zoom.is_none());

    // Buy Well onto cell 4 and zoom via Z hotkey
    apply(&mut g, &[Offer(4), Cell(4)]);
    g.shop_ui.hover = Some(Cell(4));
    let scene = g.view();
    let z_action = key(&g, KeyCode::KeyZ, &scene).unwrap();
    assert_eq!(z_action, Ui(Zoom(ZoomSource::Board(4))));
    assert!(g.accept(z_action));
    assert_eq!(g.view().zoom_card.unwrap().card.id, Well);
    assert!(g.accept(Close));

    // Champion Peek: right-click a Champion card opens 3D zoom while keeping single Close target
    assert!(g.accept(Peek));
    let champ_cell = (0..12).find(|&i| g.run.champion[i].is_some()).unwrap();
    let batch = [
        WindowEvent::CursorMoved(CursorMoved {
            position: square(true, champ_cell).center(),
            window,
            delta: None,
        }),
        WindowEvent::MouseButtonInput(MouseButtonInput {
            state: ButtonState::Pressed,
            button: MouseButton::Right,
            window,
        }),
    ];
    let scene = g.view();
    input(&mut g, &mut journal, &scene, size, false, batch.iter());
    assert!(g.shop_ui.peek_zoom.is_some());
    let zoomed_peek = g.view();
    assert_eq!(zoomed_peek.targets.len(), 1);
    assert_eq!(
        zoomed_peek.zoom_card.unwrap().card,
        g.run.champion[champ_cell].unwrap()
    );
    std::fs::remove_file(journal.path).unwrap();
}

#[test]
fn moving_an_owned_card_keeps_its_pre_rolled_arrow() {
    let mut g = Game::new(28);
    let expected_dir = g.run.shop.offers[4].unwrap().dir;
    apply(&mut g, &[Offer(4), Cell(4)]);
    apply(&mut g, &[Cell(4), Cell(11)]);
    assert_eq!(g.run.shop.board[11].unwrap().dir, expected_dir);
}

#[test]
fn comparing_first_offers_never_buys_or_reads_the_champion() {
    let mut g = Game::new(28);
    let before = g.run.shop.clone();
    let idle = g.view();
    g.shop_ui.hover = Some(Offer(0));
    let bolt = g.view();
    assert!(bolt != idle);
    g.run.champion = [None; 12];
    assert!(bolt == g.view());
    g.shop_ui.hover = Some(Offer(4));
    assert!(bolt != g.view());
    assert_eq!(before, g.run.shop);
}

#[test]
fn corner_utility_buttons_meet_minimum_target_size() {
    let g = Game::new(28);
    let scene = g.view();
    // At default 1600x900 window, fit_scale = 1600/1920 = 0.8333 -> >= 36px logical requires >= 43.2 design px.
    let scale = 1600.0 / 1920.0;
    for panel in [Panel::Guide, Panel::Codex, Panel::Settings] {
        let (area, _) = scene
            .targets
            .iter()
            .find(|(_, a)| *a == Ui(Open(panel)))
            .expect("missing corner utility button");
        assert!(
            area.2 * scale >= 36.0 && area.3 * scale >= 36.0,
            "{panel:?} corner button too small: {}x{} logical",
            area.2 * scale,
            area.3 * scale
        );
    }
}
