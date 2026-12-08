//! Battle Prep & Shrine Tabletop (`src/outworld_ui/battle_prep.rs`) — View 2 · Battle Prep.
//!
//! Centered 5-lane walnut tabletop matching `src/layout.rs` (`GUTTER = 318px`, `1284px` board):
//! - Strict 2-scale card discipline: `0.84×` (`188×264`) 5-lane board with upward-peeking buried
//!   stacks (`PEEK = 32.0`, never flipping downward per `wiki/arena.md`).
//! - Top enemy row: 100% visible for PvE Skirmish / Elite / Champion (every card clickable to Zoom,
//!   upward-peeking stacks & lane aura tabs) + clear Enemy Battle HP bar; strict `?` silhouettes for
//!   Hidden PvP Shadow (zero spoilers).
//! - True zero-rebuild tactile drag-and-drop: drag highlights, BOTH `▲ ABOVE (Front)` and
//!   `▼ BELOW (Behind)` occupied-lane split targets, budget preview chip, and the cursor-following
//!   ghost all render inside `OutworldDragRoot` — never rebuilding the screen while dragging!
//! - Hit-testing runs on release too; clicking any card zooms it (with `PLACE ON LANE N` for Hand
//!   cards and `RETURN TO HAND` for Board cards); right-clicking a Board card quickly unpacks it.

use bevy::{prelude::*, text::LineBreak, ui::UiGlobalTransform};

use crate::{
    card_ui::{CardArtEngine, CardFonts},
    cards::aura,
    layout::{GUTTER, LANES},
    outworld::{
        AuraPlacement, CardInstance, CardMark, DropOdds, ExpeditionPhase, MAX_EXPEDITION_HP,
        MAX_HAND_SLOTS, NodeKind, Rarity, StackEdge, TRUE_FIGHTS_REQUIRED, encounter_enemy_hp,
    },
    outworld_ui::{
        AURA_TOKEN_SZ, BRASS, BRASS_DIM, CARD_BOARD_H, CARD_BOARD_W, CARD_HAND_H, CARD_HAND_W,
        CRIMSON_ACCENT, DARK_INK, EMERALD_ACCENT, LEGENDARY_ORANGE, MUTED_TEXT, OBSIDIAN,
        OutworldAction, OutworldCardTextureCache, OutworldScreen, OutworldSession,
        OutworldUiButton, PANEL_BG, PARCHMENT_TEXT, SLOT_BG, TOP_HUD_H, VIOLET_ACCENT,
        inspect::{
            CardInspectSubject, ClickToZoomCard, ClickToZoomStack, OutworldDragRoot,
            OutworldOverlayState, ZoomQuickAction, ZoomedCard, cursor_to_design, point_in_node,
        },
        outpost::{PackSlotMarker, spawn_aura_relic_token},
        rarity_color, text_node,
    },
};

/// Upward buried-stack peek offset in design pixels (never flips downward per `wiki/arena.md`).
const STACK_PEEK: f32 = 32.0;
const DRAG_THRESHOLD_PX: f32 = 8.0;

pub fn lane_left_x(lane: usize) -> f32 {
    336.0 + lane as f32 * 265.0
}

const ENEMY_CARD_TOP: f32 = 38.0;
const MIDLINE_TOP: f32 = 338.0;
const YOU_CARD_TOP: f32 = 412.0;

// ---------------------------------------------------------------------------
// Battle Prep Drag State & Marker Components
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrepDragSource {
    Hand(usize),
    Board { lane: usize, stack_idx: usize },
    BeltAura(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrepDrag {
    pub source: PrepDragSource,
    pub press_design: Vec2,
    pub cursor_design: Vec2,
    pub dragging: bool,
    pub hovered_lane: Option<(usize, StackEdge)>,
    pub hovered_hand_tray: bool,
    pub hovered_board_area: bool,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct PrepBoardCardNode {
    pub lane: usize,
    pub stack_idx: usize,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct PrepBeltSlotNode(pub usize);

#[derive(Component)]
pub struct PrepHandDropZone;

#[derive(Component)]
pub struct PrepDragGhost;

// ---------------------------------------------------------------------------
// Battle Prep Stage Builder (Mounted Once; Drag Overlays Render in `OutworldDragRoot`)
// ---------------------------------------------------------------------------

pub fn build_battle_prep_body(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let Some(exp) = session.state.expedition.as_ref() else {
        return;
    };
    let node = exp.current_map_node();
    let is_hidden_shadow = node.is_some_and(|n| n.kind.is_hidden());
    let encounter = node.and_then(|n| n.kind.encounter());

    let used_budget = exp.board_budget_used(&session.defs);
    let budget_limit = exp.tier_budget();
    let in_prep = exp.phase == ExpeditionPhase::BattlePrep;
    let aura_selected = in_prep && session.selected_belt_slot.is_some();

    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        })
        .with_children(|stage| {
            // 1. Top Enemy 5-Lane Row (visible PvE/Elite/Champion, or `?` Shadow)
            for lane in 0..LANES {
                let lx = lane_left_x(lane);

                stage
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lx),
                            top: Val::Px(ENEMY_CARD_TOP),
                            width: Val::Px(CARD_BOARD_W),
                            height: Val::Px(CARD_BOARD_H),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(SLOT_BG),
                        BorderColor::all(if is_hidden_shadow {
                            VIOLET_ACCENT.with_alpha(0.65)
                        } else {
                            BRASS_DIM
                        }),
                    ))
                    .with_children(|sock| {
                        if is_hidden_shadow {
                            sock.spawn(text_node(
                                "?",
                                fonts.font(&fonts.serif_bold, 58.0),
                                VIOLET_ACCENT,
                            ));
                            sock.spawn(text_node(
                                format!("Lane {} · hidden", lane + 1),
                                fonts.font(&fonts.serif_regular, 13.0),
                                MUTED_TEXT,
                            ));
                        } else if encounter.is_none_or(|e| e.lanes[lane].is_empty()) {
                            sock.spawn(text_node(
                                format!("Lane {} · open", lane + 1),
                                fonts.font(&fonts.serif_regular, 14.0),
                                MUTED_TEXT,
                            ));
                        }
                    });

                if !is_hidden_shadow
                    && let Some(enc) = encounter
                {
                    let stack = &enc.lanes[lane];
                    if !stack.is_empty() {
                        let buried_total = stack.len().saturating_sub(1);
                        let shown_buried = buried_total.min(1);
                        let start_idx = stack.len() - 1 - shown_buried;
                        for (offset_idx, unit) in stack[start_idx..].iter().enumerate() {
                            let is_front = start_idx + offset_idx + 1 == stack.len();
                            let depth_behind = (stack.len() - 1) - (start_idx + offset_idx);
                            let card_top = ENEMY_CARD_TOP - STACK_PEEK * depth_behind as f32;
                            if session.def_named(&unit.card_id).is_some() {
                                let tmp = CardInstance {
                                    id: 0,
                                    card_id: unit.card_id.clone(),
                                    rarity: unit.rarity,
                                    mark: unit.mark,
                                    fights_survived: if unit.is_true {
                                        TRUE_FIGHTS_REQUIRED
                                    } else {
                                        0
                                    },
                                    is_true: unit.is_true,
                                    print_seed: 0,
                                    battle_token: None,
                                };
                                if let Some(tex) =
                                    cache.get_or_render_instance(art, images, &session.defs, &tmp)
                                {
                                    let mut img = ImageNode::new(tex);
                                    if !is_front {
                                        img.color = Color::srgb(0.74, 0.74, 0.77);
                                    }
                                    stage.spawn((
                                        ClickToZoomCard {
                                            subject: CardInspectSubject::Encounter {
                                                unit: unit.clone(),
                                                lane,
                                                context_label: enc.name.clone(),
                                            },
                                            quick_action: None,
                                        },
                                        img,
                                        Node {
                                            position_type: PositionType::Absolute,
                                            left: Val::Px(lx + 1.5),
                                            top: Val::Px(card_top + 1.5),
                                            width: Val::Px(CARD_BOARD_W - 3.0),
                                            height: Val::Px(CARD_BOARD_H - 3.0),
                                            ..default()
                                        },
                                        ZIndex(3 + offset_idx as i32),
                                    ));
                                }
                            }
                        }
                        if buried_total > shown_buried {
                            let extra = buried_total - shown_buried;
                            let buried_items: Vec<(CardInspectSubject, Option<ZoomQuickAction>)> =
                                stack[..stack.len().saturating_sub(1)]
                                    .iter()
                                    .rev()
                                    .map(|u| {
                                        (
                                            CardInspectSubject::Encounter {
                                                unit: u.clone(),
                                                lane,
                                                context_label: format!("{} (Buried)", enc.name),
                                            },
                                            None,
                                        )
                                    })
                                    .collect();
                            spawn_more_chip(
                                stage,
                                fonts,
                                lx + CARD_BOARD_W - 88.0,
                                (ENEMY_CARD_TOP - STACK_PEEK * shown_buried as f32 - 22.0).max(2.0),
                                extra,
                                buried_items,
                            );
                        }
                    }

                    let enemy_lane_auras: Vec<(String, Color)> = enc
                        .auras
                        .iter()
                        .filter(|a| a.placement == AuraPlacement::Lane(lane))
                        .map(|a| {
                            let def = aura(a.aura);
                            let rgb = def.color.accent_srgb();
                            let txt = match a.charges {
                                Some(c) => format!("◈ {} ×{c}", def.name.to_uppercase()),
                                None => format!("◈ {}", def.name.to_uppercase()),
                            };
                            (txt, Color::srgb(rgb[0], rgb[1], rgb[2]))
                        })
                        .collect();
                    if !enemy_lane_auras.is_empty() {
                        stage
                            .spawn(Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(lx),
                                top: Val::Px(ENEMY_CARD_TOP + CARD_BOARD_H + 3.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(5.0),
                                ..default()
                            })
                            .with_children(|row| {
                                for (txt, col) in enemy_lane_auras {
                                    spawn_lane_aura_tab(row, fonts, &txt, col, None);
                                }
                            });
                    }
                }
            }

            // 2. Brass Midline Divider (with center brass diamond)
            stage.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(GUTTER),
                    top: Val::Px(MIDLINE_TOP),
                    width: Val::Px(1284.0),
                    height: Val::Px(1.5),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
            ));
            stage
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(952.0),
                        top: Val::Px(MIDLINE_TOP - 8.0),
                        width: Val::Px(16.0),
                        height: Val::Px(16.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(OBSIDIAN),
                ))
                .with_children(|d| {
                    d.spawn(text_node("◆", fonts.font(&fonts.symbols, 12.0), BRASS));
                });

            if let ExpeditionPhase::ShrineResolved { healed, hp_after } = &exp.phase {
                spawn_midline_banner(
                    stage,
                    fonts,
                    EMERALD_ACCENT,
                    format!(
                        "SHRINE CAMPFIRE · Restored +{healed} HP ({hp_after}/{MAX_EXPEDITION_HP}) · Click Continue for Map"
                    ),
                );
            }

            // 3. Your Persistent 5-Lane Board (0.84×, upward-peeking stacks, cleanly separated aura tabs & ◆◇◇)
            for lane in 0..LANES {
                let lx = lane_left_x(lane);
                let stack = &exp.board[lane];

                let socket_border = if aura_selected {
                    BRASS
                } else if stack.last().is_some_and(|c| c.fights_survived > 0) {
                    Color::srgb(0.86, 0.72, 0.42)
                } else {
                    BRASS_DIM
                };

                stage
                    .spawn((
                        Button,
                        OutworldUiButton::ClickLane(lane),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lx),
                            top: Val::Px(YOU_CARD_TOP),
                            width: Val::Px(CARD_BOARD_W),
                            height: Val::Px(CARD_BOARD_H),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(if aura_selected { 2.0 } else { 1.5 })),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(SLOT_BG),
                        BorderColor::all(socket_border),
                    ))
                    .with_children(|sock| {
                        if stack.is_empty() {
                            sock.spawn(text_node(
                                format!("Lane {} · empty", lane + 1),
                                fonts.font(&fonts.serif_regular, 14.0),
                                MUTED_TEXT,
                            ));
                        }
                    });

                if !stack.is_empty() {
                    let buried_total = stack.len().saturating_sub(1);
                    let shown_buried = buried_total.min(2);
                    let start_idx = stack.len() - 1 - shown_buried;
                    for (offset_idx, card) in stack[start_idx..].iter().enumerate() {
                        let stack_idx = start_idx + offset_idx;
                        let is_front = stack_idx + 1 == stack.len();
                        let depth_behind = (stack.len() - 1) - stack_idx;
                        let card_top = YOU_CARD_TOP - STACK_PEEK * depth_behind as f32;
                        if let Some(tex) =
                            cache.get_or_render_instance(art, images, &session.defs, card)
                        {
                            let mut img = ImageNode::new(tex);
                            if !is_front {
                                img.color = Color::srgb(0.75, 0.75, 0.78);
                            }
                            stage.spawn((
                                PrepBoardCardNode { lane, stack_idx },
                                img,
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(lx + 1.5),
                                    top: Val::Px(card_top + 1.5),
                                    width: Val::Px(CARD_BOARD_W - 3.0),
                                    height: Val::Px(CARD_BOARD_H - 3.0),
                                    ..default()
                                },
                                ZIndex(3 + offset_idx as i32),
                            ));
                        }
                    }
                    if buried_total > shown_buried {
                        let extra = buried_total - shown_buried;
                        let buried_items: Vec<(CardInspectSubject, Option<ZoomQuickAction>)> =
                            stack[..stack.len().saturating_sub(1)]
                                .iter()
                                .enumerate()
                                .rev()
                                .map(|(sidx, c)| {
                                    (
                                        CardInspectSubject::Instance(c.clone()),
                                        in_prep.then_some(ZoomQuickAction::ReturnBoardCard {
                                            lane,
                                            stack_idx: sidx,
                                        }),
                                    )
                                })
                                .collect();
                        spawn_more_chip(
                            stage,
                            fonts,
                            lx + 44.0,
                            YOU_CARD_TOP - STACK_PEEK * shown_buried as f32 - 26.0,
                            extra,
                            buried_items,
                        );
                    }
                }

                // Dedicated Footer Row below Your Lane Socket: clean armed aura pill + `◆◇◇` True diamonds.
                let armed_here: Vec<(usize, String, Color)> = exp
                    .armed_auras
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.placement == AuraPlacement::Lane(lane))
                    .map(|(armed_idx, a)| {
                        let def = aura(a.aura.aura);
                        let rgb = def.color.accent_srgb();
                        let ch = a.aura.charges.map_or(String::new(), |c| format!(" ×{c}"));
                        let txt = format!("◈ {}{ch} · undo", def.name.to_uppercase());
                        (armed_idx, txt, Color::srgb(rgb[0], rgb[1], rgb[2]))
                    })
                    .collect();

                let footer_top = YOU_CARD_TOP + CARD_BOARD_H + 5.0;
                stage
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(lx),
                        top: Val::Px(footer_top),
                        width: Val::Px(CARD_BOARD_W),
                        height: Val::Px(30.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|foot| {
                        foot.spawn(Node {
                            max_width: Val::Px(CARD_BOARD_W - 44.0),
                            flex_direction: FlexDirection::Row,
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(4.0),
                            row_gap: Val::Px(3.0),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|left| {
                            for (armed_idx, txt, col) in &armed_here {
                                spawn_lane_aura_tab(
                                    left,
                                    fonts,
                                    txt,
                                    *col,
                                    in_prep.then_some(*armed_idx),
                                );
                            }
                        });

                        if let Some(front) = stack.last()
                            && !session
                                .def_named(&front.card_id)
                                .is_some_and(|d| d.is_combined())
                        {
                            spawn_true_progress_diamonds(foot, fonts, front);
                        }
                    });

                if stack.len() > 1 {
                    let buried = &stack[..stack.len() - 1];
                    let shown: Vec<&str> = buried.iter().take(2).map(|c| c.card_id.as_str()).collect();
                    let extra = buried.len().saturating_sub(shown.len());
                    let caption = if extra > 0 {
                        format!("below: {} +{extra}", shown.join(", "))
                    } else {
                        format!("below: {}", shown.join(", "))
                    };
                    stage
                        .spawn(Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lx),
                            top: Val::Px(footer_top + 32.0),
                            width: Val::Px(CARD_BOARD_W),
                            justify_content: JustifyContent::Center,
                            ..default()
                        })
                        .with_children(|cap| {
                            cap.spawn((
                                Text::new(caption),
                                fonts.font(&fonts.serif_regular, 11.5),
                                TextColor(MUTED_TEXT),
                                TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                                Node {
                                    max_width: Val::Px(CARD_BOARD_W),
                                    ..default()
                                },
                            ));
                        });
                }
            }

            // 4. Left Flanking Gutter (Enemy + Enemy HP Bar + You / Armed Auras)
            build_left_gutter(stage, session, exp, node, used_budget, budget_limit, fonts);

            // 5. Right Flanking Gutter (Drops, True Progress, Tactical Note)
            build_right_gutter(stage, session, exp, node, is_hidden_shadow, fonts);
        });
}

// ---------------------------------------------------------------------------
// Zero-Rebuild Tactile Battle Prep Drag-and-Drop + Click-to-Zoom
// ---------------------------------------------------------------------------

/// Unified design-space hit-testing for Battle Prep lane drops.
/// Covers the EXACT same vertical span as the visual targets: the `▲ PLACE ABOVE (Front)` pill
/// above an occupied stack, all visible upward-peeking buried headers, the front card body, AND
/// the `▼ PLACE BELOW (Behind)` pill at the bottom of the lane.
pub fn hit_test_prep_lane_design(
    cursor_design: Vec2,
    stack_lens: &[usize; LANES],
) -> Option<(usize, StackEdge)> {
    let lane_top = TOP_HUD_H + YOU_CARD_TOP;
    let base_bot = lane_top + CARD_BOARD_H;
    for (lane, &stack_len) in stack_lens.iter().enumerate() {
        let lx = lane_left_x(lane);
        if cursor_design.x < lx || cursor_design.x > lx + CARD_BOARD_W {
            continue;
        }
        let peek_extra = STACK_PEEK * stack_len.saturating_sub(1).min(2) as f32;
        let pill_top_extra = if stack_len > 0 { 40.0 } else { 0.0 };
        let pill_bot_extra = if stack_len > 0 { 38.0 } else { 0.0 };
        let hit_top = lane_top - peek_extra - pill_top_extra;
        let hit_bot = base_bot + pill_bot_extra;
        if cursor_design.y >= hit_top && cursor_design.y <= hit_bot {
            let mid_y = ((lane_top - peek_extra) + base_bot) * 0.5;
            let edge = if cursor_design.y < mid_y {
                StackEdge::Above
            } else {
                StackEdge::Below
            };
            return Some((lane, edge));
        }
    }
    None
}

fn hit_test_prep_lane(
    cursor_design: Vec2,
    exp: &crate::outworld::ExpeditionState,
) -> Option<(usize, StackEdge)> {
    let lens: [usize; LANES] = std::array::from_fn(|l| exp.board[l].len());
    hit_test_prep_lane_design(cursor_design, &lens)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn handle_battle_prep_interactions(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    walk: Option<Res<super::OutworldWalkRunner>>,
    mut session: ResMut<OutworldSession>,
    mut overlay: ResMut<OutworldOverlayState>,
    mut actions: MessageWriter<OutworldAction>,
    hand_nodes: Query<(&PackSlotMarker, &UiGlobalTransform, &ComputedNode)>,
    board_cards: Query<(&PrepBoardCardNode, &UiGlobalTransform, &ComputedNode)>,
    belt_nodes: Query<(&PrepBeltSlotNode, &UiGlobalTransform, &ComputedNode)>,
    hand_tray_q: Query<(&UiGlobalTransform, &ComputedNode), With<PrepHandDropZone>>,
) {
    if walk.is_some() {
        return;
    }
    let in_prep = session.screen == OutworldScreen::BattlePrep
        && session
            .state
            .expedition
            .as_ref()
            .is_some_and(|e| e.phase == ExpeditionPhase::BattlePrep);
    if !in_prep {
        if session.prep_drag.take().is_some() {
            session.drag_overlay_dirty = true;
        }
        return;
    }

    if session.zoomed_card.is_some() {
        if session.prep_drag.take().is_some() {
            session.drag_overlay_dirty = true;
        }
        return;
    }

    // Space starts Fight when at least 1 unit is placed (clearing any active drag/aura highlights cleanly!).
    if keys.just_pressed(KeyCode::Space)
        && session
            .state
            .expedition
            .as_ref()
            .is_some_and(|e| e.board_card_count() > 0)
    {
        session.prep_drag = None;
        session.selected_belt_slot = None;
        session.hovered_lane = None;
        session.drag_overlay_dirty = true;
        actions.write(OutworldAction::Fight);
        return;
    }

    // Escape cancels active drag or aura selection.
    if keys.just_pressed(KeyCode::Escape) {
        if session.prep_drag.take().is_some() {
            session.drag_overlay_dirty = true;
        } else if session.selected_hand_slot.take().is_some()
            || session.selected_belt_slot.take().is_some()
        {
            session.dirty = true;
        }
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some((cursor_logical, cursor_design, sf)) = cursor_to_design(window) else {
        // Cancel drag cleanly if pointer leaves window.
        if session.prep_drag.take().is_some() {
            session.drag_overlay_dirty = true;
        }
        return;
    };

    // 1. Right-click on Your Board card -> quick return to Hand!
    if mouse.just_pressed(MouseButton::Right) {
        let hit = board_cards
            .iter()
            .filter(|(_, gt, comp)| point_in_node(cursor_logical, sf, gt, comp))
            .max_by_key(|(c, _, _)| c.stack_idx)
            .map(|(c, _, _)| (c.lane, c.stack_idx));
        if let Some((lane, stack_idx)) = hit {
            actions.write(OutworldAction::ReturnBoardCard { lane, stack_idx });
            return;
        }
    }

    // 2. Left-press -> if a Belt Aura is selected and user clicks a player lane, arm it immediately!
    // Otherwise start potential Drag or Click-to-Zoom on Hand card, Board card, or Belt Aura.
    if mouse.just_pressed(MouseButton::Left) {
        if session.selected_belt_slot.is_some()
            && let Some(exp) = session.state.expedition.as_ref()
            && let Some((lane, _)) = hit_test_prep_lane(cursor_design, exp)
        {
            actions.write(OutworldAction::ClickLane(lane));
            return;
        }
        let mut source: Option<PrepDragSource> = None;

        for (marker, gt, comp) in &hand_nodes {
            if point_in_node(cursor_logical, sf, gt, comp)
                && session
                    .state
                    .expedition
                    .as_ref()
                    .and_then(|e| e.hand.get(marker.0))
                    .is_some_and(|o| o.is_some())
            {
                source = Some(PrepDragSource::Hand(marker.0));
                break;
            }
        }

        if source.is_none()
            && let Some((card, _, _)) = board_cards
                .iter()
                .filter(|(_, gt, comp)| point_in_node(cursor_logical, sf, gt, comp))
                .max_by_key(|(c, _, _)| c.stack_idx)
        {
            source = Some(PrepDragSource::Board {
                lane: card.lane,
                stack_idx: card.stack_idx,
            });
        }

        if source.is_none() {
            for (slot, gt, comp) in &belt_nodes {
                if point_in_node(cursor_logical, sf, gt, comp) {
                    source = Some(PrepDragSource::BeltAura(slot.0));
                    break;
                }
            }
        }

        if let Some(src) = source {
            session.prep_drag = Some(PrepDrag {
                source: src,
                press_design: cursor_design,
                cursor_design,
                dragging: false,
                hovered_lane: None,
                hovered_hand_tray: false,
                hovered_board_area: false,
            });
        }
    }

    // 3. Left-held -> update drag overlay ONLY (`drag_overlay_dirty`, NEVER `session.dirty`!).
    if mouse.pressed(MouseButton::Left)
        && session.state.expedition.is_some()
        && let Some(mut drag) = session.prep_drag.clone()
    {
        drag.cursor_design = cursor_design;
        let mut overlay_needs_rebuild = false;
        if !drag.dragging && cursor_design.distance(drag.press_design) > DRAG_THRESHOLD_PX {
            drag.dragging = true;
            session.selected_hand_slot = None;
            session.selected_belt_slot = None;
            overlay_needs_rebuild = true;
            overlay.clear_hover();
        }
        if drag.dragging
            && let Some(exp) = session.state.expedition.as_ref()
        {
            let new_lane = hit_test_prep_lane(cursor_design, exp);
            let new_hand_tray = hand_tray_q
                .iter()
                .any(|(gt, comp)| point_in_node(cursor_logical, sf, gt, comp));
            let new_board_area =
                cursor_design.y > TOP_HUD_H + 20.0 && cursor_design.y < TOP_HUD_H + 740.0;

            if drag.hovered_lane != new_lane
                || drag.hovered_hand_tray != new_hand_tray
                || drag.hovered_board_area != new_board_area
            {
                drag.hovered_lane = new_lane;
                drag.hovered_hand_tray = new_hand_tray;
                drag.hovered_board_area = new_board_area;
                overlay_needs_rebuild = true;
            }
        }
        session.prep_drag = Some(drag);
        if overlay_needs_rebuild {
            session.drag_overlay_dirty = true;
        }
    }

    // 4. Left-release -> re-run hit-test at exact release position to commit drop, or Click-to-Zoom!
    if mouse.just_released(MouseButton::Left)
        && let Some(drag) = session.prep_drag.take()
    {
        session.drag_overlay_dirty = true;
        if !drag.dragging {
            match drag.source {
                PrepDragSource::Hand(slot) => {
                    if let Some(exp) = session.state.expedition.as_ref()
                        && let Some(card) = exp.hand.get(slot).and_then(|o| o.clone())
                    {
                        // Offer quick `PLACE ON LANE N` inside Zoom if affordable!
                        let quick_place = session.def_named(&card.card_id).and_then(|def| {
                            let used = exp.board_budget_used(&session.defs);
                            let limit = exp.tier_budget();
                            if used + card.effective_tier_cost(def) <= limit {
                                let lane = (0..LANES)
                                    .find(|&l| exp.board[l].is_empty())
                                    .unwrap_or(0);
                                Some(ZoomQuickAction::PlaceFromHand {
                                    hand_slot: slot,
                                    lane,
                                })
                            } else {
                                None
                            }
                        });
                        session.zoomed_card = Some(ZoomedCard {
                            subject: CardInspectSubject::Instance(card),
                            quick_action: quick_place,
                            salvage_id: None,
                        });
                        overlay.zoom_dirty = true;
                        overlay.clear_hover();
                    }
                }
                PrepDragSource::Board { lane, stack_idx } => {
                    if let Some(card) = session
                        .state
                        .expedition
                        .as_ref()
                        .and_then(|e| e.board[lane].get(stack_idx))
                        .cloned()
                    {
                        session.zoomed_card = Some(ZoomedCard {
                            subject: CardInspectSubject::Instance(card),
                            quick_action: Some(ZoomQuickAction::ReturnBoardCard {
                                lane,
                                stack_idx,
                            }),
                            salvage_id: None,
                        });
                        overlay.zoom_dirty = true;
                        overlay.clear_hover();
                    }
                }
                PrepDragSource::BeltAura(idx) => {
                    actions.write(OutworldAction::SelectBeltSlot(idx));
                }
            }
        } else if let Some(exp) = session.state.expedition.as_ref() {
            // Re-run hit test at exact release coordinates!
            let release_lane = hit_test_prep_lane(cursor_design, exp);
            let release_hand = hand_tray_q
                .iter()
                .any(|(gt, comp)| point_in_node(cursor_logical, sf, gt, comp));
            let release_board =
                cursor_design.y > TOP_HUD_H + 20.0 && cursor_design.y < TOP_HUD_H + 740.0;

            match drag.source {
                PrepDragSource::Hand(slot) => {
                    if let Some((lane, edge)) = release_lane {
                        actions.write(OutworldAction::PlaceFromHand {
                            hand_slot: slot,
                            lane,
                            edge,
                        });
                    }
                }
                PrepDragSource::Board { lane, stack_idx } => {
                    if release_hand {
                        actions.write(OutworldAction::ReturnBoardCard { lane, stack_idx });
                    } else if let Some((to_lane, edge)) = release_lane
                        && (to_lane != lane || exp.board[lane].len() > 1)
                    {
                        actions.write(OutworldAction::MoveBoardCard {
                            from_lane: lane,
                            stack_idx,
                            to_lane,
                            edge,
                        });
                    }
                }
                PrepDragSource::BeltAura(belt_idx) => {
                    let is_lane = exp
                        .aura_belt
                        .get(belt_idx)
                        .is_some_and(|a| a.is_lane_aura());
                    if is_lane {
                        if let Some((lane, _)) = release_lane {
                            actions.write(OutworldAction::ArmBeltAura {
                                belt_idx,
                                lane: Some(lane),
                            });
                        }
                    } else if release_board {
                        actions.write(OutworldAction::ArmBeltAura {
                            belt_idx,
                            lane: None,
                        });
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Zero-Rebuild Drag Overlay Renderer (`OutworldDragRoot`: Highlights, Split, Ghost!)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn rebuild_prep_drag_overlay(
    mut commands: Commands,
    mut session: ResMut<OutworldSession>,
    fonts: Res<CardFonts>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<OutworldCardTextureCache>,
    drag_root_q: Query<Entity, With<OutworldDragRoot>>,
) {
    if session.screen != OutworldScreen::BattlePrep || !session.drag_overlay_dirty {
        return;
    }
    session.drag_overlay_dirty = false;
    let Ok(root) = drag_root_q.single() else {
        return;
    };
    commands.entity(root).despawn_related::<Children>();

    let Some(exp) = session.state.expedition.as_ref() else {
        return;
    };

    // When a Belt Aura is selected (click-to-arm) with no active drag, draw lane hover highlights
    // right here inside `OutworldDragRoot` so moving across lanes NEVER rebuilds the screen!
    let Some(drag) = session.prep_drag.as_ref().filter(|d| d.dragging) else {
        if let Some(belt_idx) = session.selected_belt_slot
            && let Some(a) = exp.aura_belt.get(belt_idx)
            && a.is_lane_aura()
        {
            commands.entity(root).with_children(|layer| {
                for lane in 0..LANES {
                    let lx = lane_left_x(lane);
                    let lane_top = TOP_HUD_H + YOU_CARD_TOP;
                    let is_hov = session.hovered_lane == Some(lane);
                    layer.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lx),
                            top: Val::Px(lane_top),
                            width: Val::Px(CARD_BOARD_W),
                            height: Val::Px(CARD_BOARD_H),
                            border: UiRect::all(Val::Px(if is_hov { 3.0 } else { 1.8 })),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(if is_hov {
                            Color::srgba(0.92, 0.72, 0.34, 0.10)
                        } else {
                            Color::NONE
                        }),
                        BorderColor::all(if is_hov {
                            LEGENDARY_ORANGE
                        } else {
                            BRASS.with_alpha(0.65)
                        }),
                        Pickable::IGNORE,
                    ));
                    if is_hov {
                        spawn_drop_preview_chip(
                            layer,
                            &fonts,
                            lx + CARD_BOARD_W * 0.5,
                            lane_top + CARD_BOARD_H + 6.0,
                            &format!("Click to arm {} on Lane {}", a.short_label(), lane + 1),
                            true,
                        );
                    }
                }
            });
        }
        return;
    };
    let used_budget = exp.board_budget_used(&session.defs);
    let budget_limit = exp.tier_budget();
    let hand_count = exp.hand_count();

    let (card_info, is_lane_aura): (Option<(&CardInstance, u32, bool)>, bool) = match drag.source {
        PrepDragSource::Hand(slot) => (
            exp.hand.get(slot).and_then(|o| o.as_ref()).and_then(|c| {
                let d = session.def_named(&c.card_id)?;
                Some((c, c.effective_tier_cost(d), true))
            }),
            false,
        ),
        PrepDragSource::Board { lane, stack_idx } => {
            (exp.board[lane].get(stack_idx).map(|c| (c, 0, false)), false)
        }
        PrepDragSource::BeltAura(idx) => (
            None,
            exp.aura_belt.get(idx).is_some_and(|a| a.is_lane_aura()),
        ),
    };

    let affordable = card_info.is_none_or(|(_, cost, from_hand)| !from_hand || used_budget + cost <= budget_limit);

    commands.entity(root).with_children(|layer| {
        // 0. Dim the dragged card's source slot directly in the drag overlay (zero content rebuild!).
        match drag.source {
            PrepDragSource::Hand(slot) => {
                let cx = 406.5 + slot as f32 * 131.0;
                layer.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(cx - CARD_HAND_W * 0.5),
                        bottom: Val::Px(26.0),
                        width: Val::Px(CARD_HAND_W),
                        height: Val::Px(CARD_HAND_H),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.03, 0.03, 0.72)),
                    BorderColor::all(BRASS_DIM),
                    Pickable::IGNORE,
                ));
            }
            PrepDragSource::Board { lane, stack_idx } => {
                let stack_len = exp.board[lane].len();
                let is_front = stack_idx + 1 >= stack_len;
                let depth_behind = stack_len.saturating_sub(1).saturating_sub(stack_idx).min(2);
                let top = TOP_HUD_H + YOU_CARD_TOP - STACK_PEEK * depth_behind as f32 + 1.5;
                // Dim ONLY the exposed 32px header of a buried card so it never shades the front card over it!
                let dim_h = if is_front {
                    CARD_BOARD_H - 3.0
                } else {
                    STACK_PEEK
                };
                layer.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(lane_left_x(lane) + 1.5),
                        top: Val::Px(top),
                        width: Val::Px(CARD_BOARD_W - 3.0),
                        height: Val::Px(dim_h),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.03, 0.03, 0.72)),
                    BorderColor::all(BRASS_DIM),
                    Pickable::IGNORE,
                ));
            }
            PrepDragSource::BeltAura(_) => {}
        }

        // 1. Highlight every valid lane socket border, plus BOTH Above/Below split pills on hovered occupied lane!
        for lane in 0..LANES {
            let lx = lane_left_x(lane);
            let lane_top = TOP_HUD_H + YOU_CARD_TOP;
            let stack_len = exp.board[lane].len();
            let peek_extra = STACK_PEEK * stack_len.saturating_sub(1).min(2) as f32;
            let hovered_edge = drag.hovered_lane.and_then(|(l, e)| (l == lane).then_some(e));
            let occupied = stack_len > 0;

            if card_info.is_some() || is_lane_aura {
                let border_col = if hovered_edge.is_some() {
                    if affordable {
                        LEGENDARY_ORANGE
                    } else {
                        CRIMSON_ACCENT
                    }
                } else {
                    BRASS.with_alpha(0.65)
                };
                layer.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(lx),
                        top: Val::Px(lane_top),
                        width: Val::Px(CARD_BOARD_W),
                        height: Val::Px(CARD_BOARD_H),
                        border: UiRect::all(Val::Px(if hovered_edge.is_some() { 3.0 } else { 2.0 })),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(if hovered_edge.is_some() {
                        Color::srgba(0.92, 0.72, 0.34, 0.08)
                    } else {
                        Color::NONE
                    }),
                    BorderColor::all(border_col),
                    Pickable::IGNORE,
                ));
            }

            // Show BOTH placement targets OUTSIDE the lane card (above & below) so the cursor-anchored
            // ghost card never jumps sideways AND its name strip stays 100% readable!
            if let (Some(active_edge), Some((card, cost, from_hand))) = (hovered_edge, card_info) {
                if occupied && affordable {
                    spawn_split_half_pill(
                        layer,
                        &fonts,
                        lx,
                        lane_top - peek_extra - 36.0,
                        CARD_BOARD_W,
                        "▲ PLACE ABOVE (Front)",
                        active_edge == StackEdge::Above,
                    );
                    spawn_split_half_pill(
                        layer,
                        &fonts,
                        lx,
                        lane_top + CARD_BOARD_H + 4.0,
                        CARD_BOARD_W,
                        "▼ PLACE BELOW (Behind)",
                        active_edge == StackEdge::Below,
                    );
                }

                // Floating budget / placement preview pill cleanly under the hovered lane (below the Below pill when occupied).
                let next_used = used_budget + cost;
                let open_after = MAX_HAND_SLOTS
                    - hand_count.saturating_sub(if from_hand { 1 } else { 0 });
                let frugal_tag = if card.mark == Some(CardMark::Frugal) && from_hand {
                    " FRUGAL"
                } else {
                    ""
                };
                let chip_txt = if !from_hand {
                    format!(
                        "Move to Lane {} ({})",
                        lane + 1,
                        match active_edge {
                            StackEdge::Above => "Front",
                            StackEdge::Below => "Behind",
                        }
                    )
                } else if affordable {
                    format!(
                        "+{cost}★{frugal_tag} → {next_used}/{budget_limit}★ · {open_after} open for loot"
                    )
                } else {
                    format!("Over budget: {next_used}/{budget_limit}★ (needs {cost}★)")
                };
                let chip_top = if occupied && affordable {
                    lane_top + CARD_BOARD_H + 40.0
                } else {
                    lane_top + CARD_BOARD_H + 6.0
                };
                spawn_drop_preview_chip(
                    layer,
                    &fonts,
                    lx + CARD_BOARD_W * 0.5,
                    chip_top,
                    &chip_txt,
                    affordable,
                );
            } else if hovered_edge.is_some()
                && is_lane_aura
                && let PrepDragSource::BeltAura(idx) = drag.source
                && let Some(aura_inst) = exp.aura_belt.get(idx)
            {
                let chip_txt = format!(
                    "Arm {} · 1 FIGHT on Lane {}",
                    aura_inst.short_label(),
                    lane + 1
                );
                spawn_drop_preview_chip(
                    layer,
                    &fonts,
                    lx + CARD_BOARD_W * 0.5,
                    lane_top + CARD_BOARD_H + 6.0,
                    &chip_txt,
                    true,
                );
            }
        }

        // 2. Return-to-Hand highlight if dragging a Board card over the bottom Hand tray!
        if matches!(drag.source, PrepDragSource::Board { .. }) && drag.hovered_hand_tray {
            layer
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(340.0),
                        bottom: Val::Px(14.0),
                        width: Val::Px(1312.0),
                        height: Val::Px(198.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(2.5)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.14, 0.11, 0.06, 0.55)),
                    BorderColor::all(LEGENDARY_ORANGE),
                    Pickable::IGNORE,
                ))
                .with_children(|b| {
                    b.spawn(text_node(
                        "DROP HERE TO RETURN TO HAND",
                        fonts.font(&fonts.serif_bold, 18.0),
                        LEGENDARY_ORANGE,
                    ));
                });
        }

        // 3. Cursor-following card/aura ghost anchored smoothly directly under the cursor (zero sideways jump!).
        match drag.source {
            PrepDragSource::Hand(slot) => {
                if let Some(card) = exp.hand.get(slot).and_then(|o| o.as_ref())
                    && let Some(tex) =
                        cache.get_or_render_instance(&art, &mut images, &session.defs, card)
                {
                    spawn_floating_card_ghost(layer, tex, drag.cursor_design, affordable);
                }
            }
            PrepDragSource::Board { lane, stack_idx } => {
                if let Some(card) = exp.board[lane].get(stack_idx)
                    && let Some(tex) =
                        cache.get_or_render_instance(&art, &mut images, &session.defs, card)
                {
                    spawn_floating_card_ghost(layer, tex, drag.cursor_design, true);
                }
            }
            PrepDragSource::BeltAura(idx) => {
                if let Some(a) = exp.aura_belt.get(idx) {
                    layer
                        .spawn((
                            PrepDragGhost,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(drag.cursor_design.x - AURA_TOKEN_SZ * 0.5),
                                top: Val::Px(drag.cursor_design.y - AURA_TOKEN_SZ * 0.5),
                                ..default()
                            },
                            UiTransform::from_rotation(Rot2::radians(0.05)),
                            Pickable::IGNORE,
                        ))
                        .with_children(|wrap| {
                            spawn_aura_relic_token(
                                wrap,
                                a.aura,
                                Some(a.charges),
                                false,
                                true,
                                &art,
                                &fonts,
                                &mut images,
                                &mut cache,
                            );
                        });
                }
            }
        }
    });
}

fn spawn_split_half_pill(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    left: f32,
    top: f32,
    width: f32,
    label: &str,
    active: bool,
) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(left),
                top: Val::Px(top),
                width: Val::Px(width),
                height: Val::Px(32.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(if active { 2.0 } else { 1.0 })),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(if active {
                Color::srgb(0.92, 0.78, 0.44)
            } else {
                Color::srgb(0.06, 0.05, 0.05)
            }),
            BorderColor::all(if active { DARK_INK } else { BRASS_DIM }),
            ZIndex(35),
            Pickable::IGNORE,
        ))
        .with_children(|b| {
            b.spawn(text_node(
                label,
                fonts.font(&fonts.serif_bold, 12.0),
                if active { DARK_INK } else { PARCHMENT_TEXT },
            ));
        });
}

fn spawn_floating_card_ghost(
    parent: &mut ChildSpawnerCommands,
    tex: Handle<Image>,
    pos: Vec2,
    affordable: bool,
) {
    let w = CARD_BOARD_W * 0.92;
    let h = CARD_BOARD_H * 0.92;
    parent
        .spawn((
            PrepDragGhost,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(pos.x - w * 0.5),
                top: Val::Px(pos.y - h * 0.5),
                width: Val::Px(w),
                height: Val::Px(h),
                border: UiRect::all(Val::Px(2.5)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(SLOT_BG),
            BorderColor::all(if affordable {
                LEGENDARY_ORANGE
            } else {
                CRIMSON_ACCENT
            }),
            UiTransform::from_rotation(Rot2::radians(0.045)),
            ZIndex(30),
            Pickable::IGNORE,
        ))
        .with_children(|g| {
            g.spawn((
                ImageNode {
                    image: tex,
                    color: if affordable {
                        Color::srgba(1.0, 1.0, 1.0, 0.94)
                    } else {
                        Color::srgba(0.96, 0.56, 0.56, 0.85)
                    },
                    ..default()
                },
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
}

/// Smoothly updates the floating Battle Prep drag ghost every frame with zero tree rebuilds
/// and zero sideways jump across lane boundaries.
pub fn update_prep_drag_ghost(
    session: Res<OutworldSession>,
    mut ghost_q: Query<&mut Node, With<PrepDragGhost>>,
) {
    let Some(drag) = session.prep_drag.as_ref().filter(|d| d.dragging) else {
        return;
    };
    let (w, h) = match drag.source {
        PrepDragSource::BeltAura(_) => (AURA_TOKEN_SZ, AURA_TOKEN_SZ),
        _ => (CARD_BOARD_W * 0.92, CARD_BOARD_H * 0.92),
    };
    if let Ok(mut node) = ghost_q.single_mut() {
        node.left = Val::Px(drag.cursor_design.x - w * 0.5);
        node.top = Val::Px(drag.cursor_design.y - h * 0.5);
    }
}

// ---------------------------------------------------------------------------
// Flanking Gutters & Helper Widgets
// ---------------------------------------------------------------------------

fn spawn_lane_aura_tab(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    accent: Color,
    unarm_idx: Option<usize>,
) {
    let mut cmd = parent.spawn((
        Node {
            padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.08, 0.07, 0.10, 0.95)),
        BorderColor::all(accent),
    ));
    if let Some(idx) = unarm_idx {
        cmd.insert((Button, OutworldUiButton::UnarmBeltAura(idx)));
    }
    cmd.with_children(|tab| {
        tab.spawn(text_node(label, fonts.font(&fonts.symbols, 10.5), accent));
    });
}

fn spawn_true_progress_diamonds(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    card: &CardInstance,
) {
    if card.is_true {
        parent
            .spawn((
                Node {
                    padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.18, 0.14, 0.05, 0.92)),
                BorderColor::all(BRASS),
            ))
            .with_children(|b| {
                b.spawn(text_node(
                    "★ TRUE",
                    fonts.font(&fonts.symbols, 10.5),
                    Color::srgb(0.96, 0.82, 0.48),
                ));
            });
    } else {
        let filled = card.fights_survived.min(TRUE_FIGHTS_REQUIRED) as usize;
        let hollow = (TRUE_FIGHTS_REQUIRED as usize).saturating_sub(filled);
        parent
            .spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|row| {
                for _ in 0..filled {
                    row.spawn(text_node("◆", fonts.font(&fonts.symbols, 12.0), BRASS));
                }
                for _ in 0..hollow {
                    row.spawn(text_node("◇", fonts.font(&fonts.symbols, 12.0), BRASS_DIM));
                }
            });
    }
}

fn spawn_drop_preview_chip(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    center_x: f32,
    top_y: f32,
    text: &str,
    affordable: bool,
) {
    let w = 296.0;
    let border = if affordable { BRASS } else { CRIMSON_ACCENT };
    let fg = if affordable {
        Color::srgb(0.95, 0.85, 0.62)
    } else {
        Color::srgb(0.98, 0.62, 0.60)
    };
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(center_x - w * 0.5),
                top: Val::Px(top_y + 2.0),
                width: Val::Px(w),
                height: Val::Px(28.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.05, 0.04, 0.06)),
            BorderColor::all(border),
            ZIndex(35),
            Pickable::IGNORE,
        ))
        .with_children(|chip| {
            chip.spawn(text_node(text, fonts.font(&fonts.serif_bold, 12.5), fg));
        });
}

fn spawn_more_chip(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    left_x: f32,
    top_y: f32,
    extra: usize,
    buried_items: Vec<(CardInspectSubject, Option<ZoomQuickAction>)>,
) {
    let mut cmd = parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(left_x),
            top: Val::Px(top_y.max(2.0)),
            width: Val::Px(84.0),
            height: Val::Px(20.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(OBSIDIAN),
        BorderColor::all(BRASS),
        ZIndex(18),
    ));
    if !buried_items.is_empty() {
        cmd.insert(ClickToZoomStack(buried_items));
    }
    cmd.with_children(|c| {
        c.spawn(text_node(
            format!("+{extra} more"),
            fonts.font(&fonts.serif_bold, 11.0),
            BRASS,
        ));
    });
}

fn spawn_midline_banner(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    border: Color,
    text: String,
) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(GUTTER),
                top: Val::Px(MIDLINE_TOP - 21.0),
                width: Val::Px(1284.0),
                height: Val::Px(42.0),
                padding: UiRect::horizontal(Val::Px(18.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.07, 0.16, 0.11)),
            BorderColor::all(border),
        ))
        .with_children(|b| {
            b.spawn(text_node(
                text,
                fonts.font(&fonts.serif_bold, 14.5),
                PARCHMENT_TEXT,
            ));
        });
}

fn build_left_gutter(
    parent: &mut ChildSpawnerCommands,
    _session: &OutworldSession,
    exp: &crate::outworld::ExpeditionState,
    node: Option<&crate::outworld::MapNode>,
    used_budget: u32,
    budget_limit: u32,
    fonts: &CardFonts,
) {
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(28.0),
            top: Val::Px(ENEMY_CARD_TOP),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(7.0),
            ..default()
        })
        .with_children(|en| {
            en.spawn(text_node("ENEMY", fonts.font(&fonts.serif_bold, 13.5), BRASS));
            let (name, meta, team_auras) = match node.map(|n| &n.kind) {
                Some(NodeKind::Skirmish { encounter, .. }) => {
                    let sub = if encounter.subtitle.contains("all shown") {
                        encounter.subtitle.clone()
                    } else {
                        format!("{} · all shown", encounter.subtitle)
                    };
                    (encounter.name.clone(), sub, encounter_team_auras(encounter))
                }
                Some(NodeKind::Elite { encounter, .. }) => {
                    let sub = if encounter.subtitle.contains("all shown") {
                        encounter.subtitle.clone()
                    } else {
                        format!("{} · Elite · all shown", encounter.subtitle)
                    };
                    (encounter.name.clone(), sub, encounter_team_auras(encounter))
                }
                Some(NodeKind::Champion { encounter, .. }) => {
                    let sub = if encounter.subtitle.contains("all shown") {
                        encounter.subtitle.clone()
                    } else {
                        format!("{} · Champion · all shown", encounter.subtitle)
                    };
                    (encounter.name.clone(), sub, encounter_team_auras(encounter))
                }
                Some(NodeKind::Shadow { .. }) => (
                    "Hidden PvP Shadow".to_string(),
                    "100% blind until Fight · +Ink".to_string(),
                    Vec::new(),
                ),
                Some(NodeKind::Shrine { .. }) => (
                    "Campfire Shrine".to_string(),
                    "+6 Expedition HP".to_string(),
                    Vec::new(),
                ),
                _ => ("Encounter".to_string(), String::new(), Vec::new()),
            };
            en.spawn(text_node(
                name,
                fonts.font(&fonts.serif_bold, 21.0),
                PARCHMENT_TEXT,
            ));
            if !meta.is_empty() {
                en.spawn(text_node(
                    meta,
                    fonts.font(&fonts.serif_regular, 13.5),
                    MUTED_TEXT,
                ));
            }

            if let Some(n) = node
                && !matches!(n.kind, NodeKind::Shrine { .. } | NodeKind::Exit)
            {
                let enemy_hp = encounter_enemy_hp(&n.kind);
                en.spawn((
                    Node {
                        width: Val::Px(256.0),
                        margin: UiRect::top(Val::Px(4.0)),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|hpbox| {
                    hpbox
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(text_node(
                                "ENEMY BATTLE HP",
                                fonts.font(&fonts.serif_bold, 11.0),
                                BRASS,
                            ));
                            row.spawn(text_node(
                                format!("{enemy_hp} / {enemy_hp}"),
                                fonts.font(&fonts.serif_bold, 14.5),
                                PARCHMENT_TEXT,
                            ));
                        });
                    hpbox
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(9.0),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(2.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(SLOT_BG),
                            BorderColor::all(Color::srgba(0.93, 0.89, 0.80, 0.20)),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.82, 0.27, 0.24)),
                            ));
                        });
                });
            }

            en.spawn(Node {
                margin: UiRect::top(Val::Px(6.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|ta| {
                ta.spawn(text_node(
                    "TEAM AURAS",
                    fonts.font(&fonts.serif_bold, 12.5),
                    BRASS,
                ));
                if team_auras.is_empty() {
                    ta.spawn(text_node(
                        "none",
                        fonts.font(&fonts.serif_regular, 13.5),
                        MUTED_TEXT,
                    ));
                } else {
                    for (txt, col) in team_auras {
                        spawn_team_banner(ta, fonts, &txt, col, None);
                    }
                }
            });
        });

    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(28.0),
            top: Val::Px(YOU_CARD_TOP - 12.0),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(7.0),
            ..default()
        })
        .with_children(|you| {
            you.spawn(text_node("YOU", fonts.font(&fonts.serif_bold, 14.0), BRASS));
            you.spawn(text_node(
                format!("{used_budget} / {budget_limit}★ placed"),
                fonts.font(&fonts.serif_bold, 22.0),
                PARCHMENT_TEXT,
            ));
            you.spawn(text_node(
                "Survivors stay on board",
                fonts.font(&fonts.serif_regular, 14.0),
                MUTED_TEXT,
            ));
            you.spawn(text_node(
                "between depths. Dead units",
                fonts.font(&fonts.serif_regular, 14.0),
                MUTED_TEXT,
            ));
            you.spawn(text_node(
                "are permanently destroyed.",
                fonts.font(&fonts.serif_regular, 14.0),
                CRIMSON_ACCENT,
            ));

            // Only list armed TEAM auras here (lane auras already live cleanly under their lane card with `· undo`).
            let team_armed: Vec<(usize, &crate::outworld::ArmedAura)> = exp
                .armed_auras
                .iter()
                .enumerate()
                .filter(|(_, a)| a.placement == AuraPlacement::Team)
                .collect();
            you.spawn(Node {
                margin: UiRect::top(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|belt| {
                belt.spawn(text_node(
                    "YOUR TEAM AURAS",
                    fonts.font(&fonts.serif_bold, 12.0),
                    BRASS,
                ));
                if team_armed.is_empty() {
                    belt.spawn(text_node(
                        if exp.armed_auras.is_empty() {
                            "none · drag from Belt"
                        } else {
                            "lane aura armed under card"
                        },
                        fonts.font(&fonts.serif_regular, 13.0),
                        MUTED_TEXT,
                    ));
                } else {
                    for (armed_idx, armed) in team_armed {
                        let def = aura(armed.aura.aura);
                        let rgb = def.color.accent_srgb();
                        let col = Color::srgb(rgb[0], rgb[1], rgb[2]);
                        let label = format!("✦ {} · undo", def.name.to_uppercase());
                        spawn_team_banner(belt, fonts, &label, col, Some(armed_idx));
                    }
                }
            });
        });
}

fn build_right_gutter(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    exp: &crate::outworld::ExpeditionState,
    node: Option<&crate::outworld::MapNode>,
    is_hidden_shadow: bool,
    fonts: &CardFonts,
) {
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(1624.0),
            top: Val::Px(ENEMY_CARD_TOP),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|right| {
            right.spawn(text_node("DROPS", fonts.font(&fonts.serif_bold, 14.0), BRASS));
            if let Some(odds) = node.and_then(|n| n.kind.drop_odds()) {
                spawn_odds_2x2(right, odds, fonts);
            }
            if let Some(n) = node {
                match &n.kind {
                    NodeKind::Elite { .. } => {
                        right.spawn(text_node(
                            "+1 Guaranteed Aura · +2 True",
                            fonts.font(&fonts.serif_bold, 13.5),
                            BRASS,
                        ));
                    }
                    NodeKind::Shadow { .. } => {
                        right.spawn(text_node(
                            "+4 Bonus Ink on Victory",
                            fonts.font(&fonts.serif_bold, 13.5),
                            BRASS,
                        ));
                    }
                    NodeKind::Champion { .. } => {
                        right.spawn(text_node(
                            "+25 Crown Ink · Auto-Extract",
                            fonts.font(&fonts.serif_bold, 13.5),
                            BRASS,
                        ));
                    }
                    _ => {}
                }
            }

            right
                .spawn(Node {
                    margin: UiRect::top(Val::Px(14.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                })
                .with_children(|tr| {
                    tr.spawn(text_node("TRUE", fonts.font(&fonts.serif_bold, 14.0), BRASS));
                    tr.spawn(text_node(
                        "Survive 3 fights to reveal",
                        fonts.font(&fonts.serif_regular, 14.5),
                        MUTED_TEXT,
                    ));
                    tr.spawn(text_node(
                        "★ True form.  ◆◆◇",
                        fonts.font(&fonts.symbols, 13.5),
                        PARCHMENT_TEXT,
                    ));
                });
        });

    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(1624.0),
            top: Val::Px(YOU_CARD_TOP),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|tac| {
            let open_strike: Option<(usize, String, i32)> = if !is_hidden_shadow
                && let Some(enc) = node.and_then(|n| n.kind.encounter())
            {
                (0..LANES).find_map(|l| {
                    if !enc.lanes[l].is_empty() {
                        return None;
                    }
                    let front = exp.board[l].last()?;
                    let def = session.def_named(&front.card_id)?;
                    let (pwr, _) = front.effective_stats(def);
                    let bonus = if front.mark == Some(CardMark::Honed) { 1 } else { 0 };
                    (pwr > 0).then(|| (l + 1, front.card_id.clone(), pwr + bonus))
                })
            } else {
                None
            };

            if let Some((lane_num, name, dmg)) = open_strike {
                tac.spawn(text_node(
                    format!("ENEMY LANE {lane_num} OPEN"),
                    fonts.font(&fonts.serif_bold, 14.0),
                    BRASS,
                ));
                tac.spawn(text_node(
                    format!("{name} ({dmg} dmg) strikes"),
                    fonts.font(&fonts.serif_regular, 14.5),
                    PARCHMENT_TEXT,
                ));
                tac.spawn(text_node(
                    "enemy HP directly.",
                    fonts.font(&fonts.serif_regular, 14.5),
                    MUTED_TEXT,
                ));
            } else if is_hidden_shadow {
                tac.spawn(text_node(
                    "BLIND MATCHUP",
                    fonts.font(&fonts.serif_bold, 14.0),
                    VIOLET_ACCENT,
                ));
                tac.spawn(text_node(
                    "Enemy Shadow stays hidden",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
                tac.spawn(text_node(
                    "until combat begins.",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
            }

            tac.spawn(Node {
                margin: UiRect::top(Val::Px(6.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|ctl| {
                ctl.spawn(text_node(
                    "CONTROLS",
                    fonts.font(&fonts.serif_bold, 13.0),
                    BRASS,
                ));
                ctl.spawn(text_node(
                    "Drag cards onto lanes (Above/Below).",
                    fonts.font(&fonts.serif_regular, 13.0),
                    MUTED_TEXT,
                ));
                ctl.spawn(text_node(
                    "Click any card to Zoom · Hover Hand.",
                    fonts.font(&fonts.serif_regular, 13.0),
                    MUTED_TEXT,
                ));
                ctl.spawn(text_node(
                    "Right-click board card to unpack.",
                    fonts.font(&fonts.serif_regular, 13.0),
                    MUTED_TEXT,
                ));
            });

            let active_marks: Vec<(String, CardMark)> = exp
                .board
                .iter()
                .flatten()
                .filter_map(|c| c.mark.map(|m| (c.card_id.clone(), m)))
                .take(3)
                .collect();
            if !active_marks.is_empty() {
                tac.spawn(Node {
                    margin: UiRect::top(Val::Px(8.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                })
                .with_children(|mk| {
                    mk.spawn(text_node(
                        "PRINT MARKS",
                        fonts.font(&fonts.serif_bold, 13.0),
                        BRASS,
                    ));
                    for (name, mark) in active_marks {
                        mk.spawn((
                            Node {
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(2.0),
                                ..default()
                            },
                            BackgroundColor(PANEL_BG),
                            BorderColor::all(BRASS_DIM),
                        ))
                        .with_children(|box_el| {
                            box_el.spawn(text_node(
                                format!("{name} · {}", mark.label()),
                                fonts.font(&fonts.serif_bold, 12.5),
                                PARCHMENT_TEXT,
                            ));
                            box_el.spawn(text_node(
                                mark.description(),
                                fonts.font(&fonts.serif_regular, 11.5),
                                MUTED_TEXT,
                            ));
                        });
                    }
                });
            }
        });
}

fn encounter_team_auras(enc: &crate::outworld::EncounterBoard) -> Vec<(String, Color)> {
    enc.auras
        .iter()
        .filter(|a| a.placement == AuraPlacement::Team)
        .map(|a| {
            let def = aura(a.aura);
            let rgb = def.color.accent_srgb();
            (
                format!("✦ {}", def.name.to_uppercase()),
                Color::srgb(rgb[0], rgb[1], rgb[2]),
            )
        })
        .collect()
}

fn spawn_team_banner(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    text: &str,
    accent: Color,
    unarm_idx: Option<usize>,
) {
    let mut cmd = parent.spawn((
        Node {
            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
            border: UiRect::all(Val::Px(1.2)),
            border_radius: BorderRadius::all(Val::Px(3.0)),
            align_self: AlignSelf::FlexStart,
            ..default()
        },
        BackgroundColor(Color::srgba(0.14, 0.11, 0.16, 0.94)),
        BorderColor::all(accent),
    ));
    if let Some(idx) = unarm_idx {
        cmd.insert((Button, OutworldUiButton::UnarmBeltAura(idx)));
    }
    cmd.with_children(|b| {
        b.spawn(text_node(text, fonts.font(&fonts.symbols, 12.0), accent));
    });
}

fn spawn_odds_2x2(parent: &mut ChildSpawnerCommands, odds: DropOdds, fonts: &CardFonts) {
    let pairs = [
        (
            (Rarity::Common, format_bps(odds.common_bps)),
            (Rarity::Rare, format_bps(odds.rare_bps)),
        ),
        (
            (Rarity::Epic, format_bps(odds.epic_bps)),
            (Rarity::Legendary, format_bps(odds.legendary_bps)),
        ),
    ];
    for ((r1, p1), (r2, p2)) in pairs {
        parent
            .spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|row| {
                for (r, p) in [(r1, p1), (r2, p2)] {
                    row.spawn(Node {
                        width: Val::Px(124.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|cell| {
                        cell.spawn(text_node(
                            "◆",
                            fonts.font(&fonts.symbols, 11.5),
                            rarity_color(r),
                        ));
                        cell.spawn(text_node(
                            p,
                            fonts.font(&fonts.serif_bold, 15.0),
                            PARCHMENT_TEXT,
                        ));
                    });
                }
            });
    }
}

fn format_bps(bps: u32) -> String {
    if bps.is_multiple_of(100) {
        format!("{}%", bps / 100)
    } else if bps.is_multiple_of(10) {
        format!("{:.1}%", bps as f32 / 100.0)
    } else {
        format!("{:.2}%", bps as f32 / 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prep_lane_drop_accepts_above_pill_peeking_headers_and_below_pill() {
        let mut lens = [0usize; LANES];
        lens[1] = 1; // Single card in Lane 2
        lens[3] = 3; // 3-card stack in Lane 4 (2 peeking buried headers)

        let lane_top = TOP_HUD_H + YOU_CARD_TOP;
        let lane2_cx = lane_left_x(1) + CARD_BOARD_W * 0.5;
        let lane4_cx = lane_left_x(3) + CARD_BOARD_W * 0.5;

        // 1. Center of `▲ PLACE ABOVE (Front)` pill above Lane 2 (top = lane_top - 36, height = 32 -> center y = lane_top - 20)
        assert_eq!(
            hit_test_prep_lane_design(Vec2::new(lane2_cx, lane_top - 20.0), &lens),
            Some((1, StackEdge::Above)),
            "releasing on the visible PLACE ABOVE pill must commit StackEdge::Above"
        );

        // 2. Center of `▼ PLACE BELOW (Behind)` pill right below Lane 2 (`lane_top + CARD_BOARD_H + 20`)
        assert_eq!(
            hit_test_prep_lane_design(Vec2::new(lane2_cx, lane_top + CARD_BOARD_H + 20.0), &lens),
            Some((1, StackEdge::Below)),
            "releasing on the visible PLACE BELOW pill must commit StackEdge::Below"
        );

        // 3. Peeking buried header AND Above pill on 3-deep stack in Lane 4
        let peek_extra = STACK_PEEK * 2.0;
        assert_eq!(
            hit_test_prep_lane_design(Vec2::new(lane4_cx, lane_top - peek_extra + 10.0), &lens),
            Some((3, StackEdge::Above)),
            "releasing on a peeking buried header must commit StackEdge::Above"
        );
        assert_eq!(
            hit_test_prep_lane_design(Vec2::new(lane4_cx, lane_top - peek_extra - 20.0), &lens),
            Some((3, StackEdge::Above)),
            "releasing on the PLACE ABOVE pill above a deep stack must commit StackEdge::Above"
        );

        // 4. Clearly outside any lane returns None
        assert_eq!(
            hit_test_prep_lane_design(Vec2::new(120.0, lane_top + 80.0), &lens),
            None
        );
    }
}
