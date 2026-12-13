//! Extra live renders for --blackletter-showcase. Only the final two views
//! override the player's compact effects, without changing any frame or run.
use super::*;
use crate::blackletter_battle::EffectOverflow;
use crate::forge_ui::ForgeStudio;

#[derive(Resource, Default)]
pub(super) struct Runner {
    step: usize,
    wait: u8,
    captures: usize,
    last: Option<PathBuf>,
    done: u32,
    original_size: UVec2,
    rewind: usize,
}

fn click(state: &mut GridTableState, source: DragSource) {
    state.press_shop_card(source, Vec2::ZERO, false);
    state.release_shop_card(Vec2::ZERO);
}

// The starter roster deliberately fits in three lines. Spell out the same
// rule here only, after simulation, for the four-line typesetting case.
const LONG_RULE: &str = "While face-down, block a hostile action and deal 7 damage. Reveal: gain 5 Shield and deal 2 damage.";

fn prepare(state: &mut GridTableState, cache: &mut GridTextureCache) {
    state.run.round = 6;
    state.run.grid = default();
    for (slot, id, copies) in [
        (0, "inquisitor", 3),
        (1, "clockmaker", 1),
        (2, "mirror_trap", 1),
        (3, "war_horn", 1),
        (4, "sun_idol", 2),
        (6, "vampire", 1),
        (8, "venom_vial", 1),
    ] {
        state.run.grid[slot] = Some(OwnedCard::synthetic(id, copies));
    }
    state.enemy_board = default();
    for (slot, id) in [
        (0, "sun_idol"),
        (1, "vampire"),
        (2, "thorn_wall"),
        (5, "pyromancer"),
        (7, "venom_vial"),
    ] {
        state.enemy_board[slot] = Some(GridSlotInput::base(id));
    }
    state.enemy_board[3] = Some(GridSlotInput::golden("mirror_trap"));
    state.enemy_board[8] = Some(GridSlotInput::golden("clockmaker").with_ward());
    state.shop_action(GridButton::Fight);
    assert!(state.autoplay);
    let trap = state
        .run
        .catalog
        .cards
        .iter_mut()
        .find(|c| c.id == "mirror_trap")
        .unwrap();
    trap.base_copy = LONG_RULE.into();
    // The opening shop may have cached the shorter print under this ID.
    cache.faces.clear();
}

fn check_backs(state: &GridTableState) {
    let trace = state.battle.as_ref().unwrap();
    let frame = &trace.frames[state.frame_idx];
    for side in [Side::You, Side::Enemy] {
        for (slot, card) in frame.grids[side.idx()].iter().enumerate() {
            if card
                .as_ref()
                .is_some_and(|c| c.face == CardFaceState::FaceDown)
            {
                assert!(
                    inspect_card_in_battle(
                        &state.run.catalog,
                        trace,
                        state.frame_idx,
                        side,
                        slot,
                        false
                    )
                    .is_none()
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut commands: Commands,
    cfg: Res<BlackletterWalkConfig>,
    mut runner: ResMut<Runner>,
    mut state: ResMut<GridTableState>,
    mut cache: ResMut<GridTextureCache>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    forge: Res<ForgeStudio>,
    mut window: Single<&mut Window>,
    mut exit: MessageWriter<AppExit>,
    mut buttons: Query<(
        &GridButton,
        &mut Interaction,
        &ComputedNode,
        Has<EffectOverflow>,
    )>,
    cards: Query<&GridCardVisual>,
    materials: Res<Assets<CardSurfaceMaterial>>,
) {
    let runner = &mut *runner;
    if try_finish_walk(&mut runner.done, &runner.last, &mut exit) {
        return;
    }
    if runner.wait > 0 {
        runner.wait -= 1;
        return;
    }
    if (runner.step != 18 && !state.flips.is_empty()) || state.deal_time.is_some() {
        return;
    }
    let mut shot = |name: &str| {
        let path = cfg
            .output_dir
            .join(format!("{:02}_{name}.png", runner.captures + 1));
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path.clone()));
        runner.captures += 1;
        runner.last = Some(path);
    };
    let grid = |i| DragSource::Owned(OwnedSlot::Grid(i));
    use KeyCode::*;
    let tap = |keys: &mut ButtonInput<KeyCode>, k| {
        keys.press(k);
        keys.release(k);
    };
    match runner.step {
        0 => tap(&mut keys, F9),
        1 => {
            assert!(forge.open && !state.run.is_shop_frozen());
            shot("forge");
        }
        2 => {
            tap(&mut keys, KeyZ);
            tap(&mut keys, KeyR);
        }
        3 => {
            assert!(forge.card_zoom);
            assert_eq!(state.run.gold, 6, "Forge must consume shop input");
            shot("forge_zoom");
        }
        4 => tap(&mut keys, F9),
        5 => {
            assert!(!forge.open && !state.run.is_shop_frozen());
            keys.press(ShiftLeft);
            tap(&mut keys, KeyF);
        }
        6 => {
            keys.release(ShiftLeft);
            assert!(state.run.is_shop_frozen() && !forge.open);
            state.shop_action(GridButton::ToggleFreezeShop);
            // Use two different real opening offers, including their actual prices.
            let first = &state.run.shop[0].as_ref().unwrap().card_id;
            let other = state
                .run
                .shop
                .iter()
                .position(|o| o.as_ref().is_some_and(|c| c.card_id != *first))
                .unwrap();
            for source in [
                DragSource::Shop(0),
                grid(0),
                DragSource::Shop(other),
                grid(1),
            ] {
                click(&mut state, source)
            }
            assert_eq!(state.run.gold, 0);
            let before = state.run.grid.clone();
            for source in [grid(0), grid(4), grid(4), grid(1), grid(4)] {
                click(&mut state, source)
            }
            assert!(state.run.grid[0].is_none());
            assert_eq!(state.run.grid[1], before[0]);
            assert_eq!(state.run.grid[4], before[1]);
        }
        7 => shot("buy_move_swap"),
        8 => tap(&mut keys, KeyI),
        9 => {
            assert!(matches!(
                state.detail_modal,
                Some(DetailModalContent::ShopCard(_))
            ));
            shot("shop_inspect");
        }
        10 => tap(&mut keys, Escape),
        11 => {
            state.shop_action(GridButton::SellSelected);
            assert!(state.run.grid[4].is_none());
            assert_eq!(state.run.gold, 2);
        }
        12 => shot("sold"),
        13 => tap(&mut keys, KeyR),
        14 => {
            assert_eq!(state.run.gold, 1);
            shot("reroll");
        }
        15 => {
            prepare(&mut state, &mut cache);
            tap(&mut keys, Space);
        }
        16 => {
            assert!(!state.autoplay && state.frame_idx == 0);
            check_backs(&state);
            shot("backs");
        }
        17 => {
            tap(&mut keys, KeyS);
            tap(&mut keys, ArrowRight);
        }
        18 => {
            assert_eq!(state.flips.len(), 2);
            for flip in &state.flips {
                assert!(!flip.swapped);
                let card = cards
                    .iter()
                    .find(|c| c.side == Some(flip.side) && c.slot == Some(flip.slot))
                    .unwrap();
                assert_eq!(
                    materials.get(&card.mat_handle).unwrap().fx.y,
                    0.,
                    "no Golden sheen on a back"
                );
            }
            shot("turning");
        }
        19 => {
            assert_eq!(state.speed, PlaybackSpeed::Fast);
            assert_eq!(state.frame_idx, 1);
            shot("pending");
        }
        20 => tap(&mut keys, ArrowLeft),
        21 => {
            assert_eq!(state.frame_idx, 0);
            assert_eq!(state.reached_frame_idx, 1);
            tap(&mut keys, ArrowRight);
        }
        22 => tap(&mut keys, ArrowRight),
        23 => {
            if state.sequence.is_some() {
                tap(&mut keys, ArrowRight);
                runner.wait = 3;
                return;
            }
            check_backs(&state);
            let f = &state.battle.as_ref().unwrap().frames[state.frame_idx];
            assert_eq!(f.kind, FrameKind::Commit);
            let hidden = || {
                f.grids[1]
                    .iter()
                    .flatten()
                    .filter(|c| c.face == CardFaceState::FaceDown)
            };
            assert!(hidden().any(|c| c.sealed) && hidden().any(|c| c.warded));
            shot("seal_ward");
        }
        24 => keys.press(KeyR),
        25 => {
            assert!(state.recall_held);
            shot("recall");
        }
        26 => {
            keys.release(KeyR);
            let rewind = state
                .battle
                .as_ref()
                .unwrap()
                .frames
                .iter()
                .find(|f| f.kind == FrameKind::Commit && f.origin == BeatOrigin::Rewind)
                .unwrap();
            assert!(rewind.actors[0].is_some() && rewind.actors[1].is_none());
            runner.rewind = rewind.index;
            state.set_frame(runner.rewind);
        }
        27 => {
            assert!(!state.recall_held);
            shot("reflip");
        }
        28 => tap(&mut keys, KeyL),
        29 => {
            assert!(state.full_log_open);
            shot("reflip_log");
        }
        30 => {
            let first = state
                .log_rows()
                .into_iter()
                .filter(|row| row.frame_index > 0)
                .map(|row| row.frame_index)
                .min()
                .unwrap();
            let (_, mut interaction, node, _) = buttons
                .iter_mut()
                .find(|(b, _, _, _)| **b == GridButton::JumpToBeat(first))
                .expect("first reveal is visible in the log");
            assert!(node.size().min_element() > 0.);
            *interaction = Interaction::Pressed;
        }
        31 => {
            assert!(!state.full_log_open && !state.autoplay && !state.battle_settled);
            assert_eq!(state.reached_frame_idx, runner.rewind);
            assert!(state.frame_idx > 0 && state.frame_idx < runner.rewind);
            check_backs(&state);
            let trace = state.battle.as_ref().unwrap();
            let idx = trace
                .frames
                .iter()
                .find(|f| {
                    f.kind == FrameKind::Commit
                        && f.actors[0]
                            .as_ref()
                            .is_some_and(|a| a.card_id == "mirror_trap")
                })
                .unwrap()
                .index;
            state.set_frame(idx);
        }
        32 => {
            let frame = &state.battle.as_ref().unwrap().frames[state.frame_idx];
            assert!(
                frame.actors[1]
                    .as_ref()
                    .is_some_and(|a| a.golden && a.card_id == "mirror_trap")
            );
            shot("golden_rule");
        }
        33 => {
            runner.original_size = window.physical_size();
            let (w, h) = if runner.original_size.x > 1280 {
                (1280, 720)
            } else {
                (1920, 1080)
            };
            window.resolution.set_physical_resolution(w, h);
        }
        34 => {
            assert_ne!(window.physical_size(), runner.original_size);
            let size = runner.original_size;
            window.resolution.set_physical_resolution(size.x, size.y);
        }
        35 => {
            assert_eq!(window.physical_size(), runner.original_size);
            shot("after_resize");
        }
        36 => {
            let frame = &state.battle.as_ref().unwrap().frames[state.frame_idx];
            let fixture = VitalsView::from_frame(frame, None, Side::You).crowded_for_capture();
            assert_eq!(fixture.compact(StatusEffectGroup::Buff).1, 2);
            commands.insert_resource(ShowcaseVitals(fixture));
            state.dirty = true;
        }
        37 => shot("crowded"),
        38 => {
            let (_, mut interaction, node, _) = buttons
                .iter_mut()
                .find(|(button, _, _, pill)| {
                    *pill
                        && **button == GridButton::InspectGroup(Side::You, StatusEffectGroup::Buff)
                })
                .expect("visible +N button");
            assert!(node.size().min_element() >= 24.);
            *interaction = Interaction::Pressed;
        }
        39 => {
            assert!(matches!(
                state.detail_modal,
                Some(DetailModalContent::EffectGroup { .. })
            ));
            shot("expanded");
            runner.done = 8;
            eprintln!("blackletter_showcase_ok: captures={}", runner.captures);
        }
        _ => unreachable!(),
    }
    runner.wait = if runner.step == 17 { 3 } else { 10 };
    runner.step += 1;
}

#[test]
fn showcase_mirror_trap_exercises_four_unclipped_lines() {
    let art = CardArtEngine::load_default();
    let catalog = GridCatalog::starter();
    let mut card = catalog.card("mirror_trap").unwrap().clone();
    card.base_copy = LONG_RULE.into();
    let chrome = art.bake_preview_chrome(&card);
    assert_eq!(chrome.lines.len(), 4);
    assert_eq!(chrome.lines.join(" "), card.base_copy);
    assert!(!chrome.text_overflow);
    assert!(chrome.body_font_size >= 50.);
    // Last line clears the gilded corner decoration and lower edge.
    assert!(504. + (3. * 0.95 + 1.) * chrome.body_font_size < 760.);
}
