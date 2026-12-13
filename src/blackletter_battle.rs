//! Blackletter Battle HUD, vitals, playback and verdict (`makscee/games#60`).
//!
//! Mirrored tabletop layout
//! - Left (`39%`): `You` Vitals header (HP bar bound to `grid_combat::MAX_HP`, active-only Buffs/Debuffs)
//!   above `You` 3×3 grid (`228×283px` at `1920×1080`, `240:298` aspect)
//! - Center (`22%`): Astrolabe Round dial, current-pair exchange area (pending vs resolved),
//!   circular transport (`Prev` / `Play-Pause` / `Next` — no reveal counter or progress markers above Play),
//!   and tools row (`Speed`, `Skip`, `Battle log`, `Lineup (R)`)
//! - Right (`39%`): `Opponent` / `Champion` Vitals header above horizontally mirrored 3×3 grid
//! - Modal shells: Revealed-Card Inspect (leak-free), Effect Inspect (per-reveal history jump),
//!   Shop Card Inspect, Hold-to-Recall Lineup, Battle Verdict (single-settlement `Continue`), Run End.

use bevy::{prelude::*, text::LineBreak};

use arena_of_ideas::battle_playback::{
    StatusEffectGroup, StatusEffectKind as EffectKind, VitalsView, card_display_name,
    compute_verdict, effect_history, exchange_side, inspect_card_in_battle, inspect_shield_sources,
    side_name,
};

use crate::{
    blackletter_log::{BattleIcons, Icon},
    card_ui::CardFonts,
    grid_combat::{BattleFrame, BattleOutcome, BattleTrace, FrameKind, Side, slot_name},
    grid_run::{R8_MAX_ATTEMPTS, RunStatus},
    grid_tabletop::{
        BRASS, BRASS_DIM, BRASS_HI, COBALT, CRIMSON_LIFE, DARK_INDIGO_BTN, DARK_INDIGO_PANEL,
        DARK_INDIGO_SUB, DetailModalContent, EMERALD, GridBeamVisual, GridButton, GridTableState,
        HP_BAR_BG, HP_BAR_FILL, INK_HAIR, INK_LINE, INK_MUTED, IVORY, IVORY_SOFT, PALE_TEXT,
        POISON_GREEN, SCRIM_BG, SHIELD_BLUE, SOLAR, TablePhase, VIOLET, clear_children,
        color_for_grid_color, roman_round, spawn_sym_text,
    },
    layout::{DESIGN_H, DESIGN_W},
    table::{CARD_ASPECT_H, CARD_ASPECT_W},
};

// ---------------------------------------------------------------------------
// Exact 1920×1080 Battle 39% | 22% | 39% Layout Budget
// ---------------------------------------------------------------------------

pub(crate) const BATTLE_OUTER_PAD_X: f32 = 32.0;
#[cfg(test)]
pub(crate) const BATTLE_INNER_W: f32 = DESIGN_W - 2.0 * BATTLE_OUTER_PAD_X; // 1856px

pub(crate) const BATTLE_LEFT_X: f32 = BATTLE_OUTER_PAD_X; // 32px
pub(crate) const BATTLE_LEFT_W: f32 = 724.0; // 39.01% of 1856
pub(crate) const BATTLE_CENTER_X: f32 = BATTLE_LEFT_X + BATTLE_LEFT_W; // 756px
pub(crate) const BATTLE_CENTER_W: f32 = 408.0; // 21.98% of 1856
pub(crate) const BATTLE_RIGHT_X: f32 = BATTLE_CENTER_X + BATTLE_CENTER_W; // 1164px
pub(crate) const BATTLE_RIGHT_W: f32 = 724.0; // 39.01% of 1856

pub(crate) const BATTLE_VITALS_TOP: f32 = 14.0;
pub(crate) const BATTLE_VITALS_H: f32 = 122.0;
pub(crate) const BATTLE_GRID_TOP: f32 = 154.0;

/// Generous `228×283px` cards at `1920×1080` matching the Blackletter `240:298` ratio.
pub(crate) const BATTLE_CARD_W: f32 = 228.0;
pub(crate) const BATTLE_CARD_H: f32 = BATTLE_CARD_W * CARD_ASPECT_H / CARD_ASPECT_W; // 283.1px
pub(crate) const BATTLE_GRID_GAP_X: f32 = 16.0;
pub(crate) const BATTLE_GRID_GAP_Y: f32 = 16.0;
pub(crate) const BATTLE_SPOTLIGHT_SCALE: f32 = 1.025;

// ---------------------------------------------------------------------------
// Geometry Helpers
// ---------------------------------------------------------------------------

/// Design-space center `(x, y)` of slot `0..9` on `Side` during Battle (Enemy mirrored).
pub(crate) fn battle_grid_slot_center(side: Side, slot: usize) -> Vec2 {
    let row = slot / 3;
    let col = slot % 3;
    let vis_col = match side {
        Side::You => col,
        Side::Enemy => 2 - col,
    };
    let total_w = 3.0 * BATTLE_CARD_W + 2.0 * BATTLE_GRID_GAP_X; // 716px
    let col_x0 = match side {
        Side::You => BATTLE_LEFT_X + (BATTLE_LEFT_W - total_w) * 0.5,
        Side::Enemy => BATTLE_RIGHT_X + (BATTLE_RIGHT_W - total_w) * 0.5,
    };
    Vec2::new(
        col_x0 + BATTLE_CARD_W * 0.5 + vis_col as f32 * (BATTLE_CARD_W + BATTLE_GRID_GAP_X),
        BATTLE_GRID_TOP + BATTLE_CARD_H * 0.5 + row as f32 * (BATTLE_CARD_H + BATTLE_GRID_GAP_Y),
    )
}

/// Spotlighted active card center in Battle, clamped cleanly below Vitals and above bottom edge.
pub(crate) fn battle_spotlight_center(side: Side, slot: usize) -> Vec2 {
    let base = battle_grid_slot_center(side, slot);
    let half_h = BATTLE_CARD_H * BATTLE_SPOTLIGHT_SCALE * 0.5;
    let min_y = BATTLE_GRID_TOP - 4.0 + half_h;
    let max_y = DESIGN_H - 18.0 - half_h;
    Vec2::new(base.x, base.y.clamp(min_y, max_y))
}

/// Center of a player's Vitals HP bar for directional beam targets.
pub(crate) fn battle_vitals_center(side: Side) -> Vec2 {
    match side {
        Side::You => Vec2::new(
            BATTLE_LEFT_X + BATTLE_LEFT_W * 0.5,
            BATTLE_VITALS_TOP + 34.0,
        ),
        Side::Enemy => Vec2::new(
            BATTLE_RIGHT_X + BATTLE_RIGHT_W * 0.5,
            BATTLE_VITALS_TOP + 34.0,
        ),
    }
}

// ---------------------------------------------------------------------------
// Battle UI Components
// ---------------------------------------------------------------------------

#[derive(Component)]
pub(crate) struct BattleShellRoot;

#[derive(Component)]
pub(crate) struct BattleYouVitalsRoot;

#[derive(Component)]
pub(crate) struct BattleEnemyVitalsRoot;

#[derive(Component)]
pub(crate) struct BattleSpineBody;

#[derive(Component)]
pub(crate) struct DetailModalRoot;

#[derive(Component)]
pub(crate) struct DetailModalBody;

#[derive(Component)]
pub(crate) struct RecallOverlay;

#[derive(Component)]
pub(crate) struct RecallBodyRoot;

#[derive(Component)]
pub(crate) struct VerdictModal;

#[derive(Component)]
pub(crate) struct VerdictBodyRoot;

#[derive(Component)]
pub(crate) struct RunEndModal;

#[derive(Component)]
pub(crate) struct RunEndBodyRoot;

// ---------------------------------------------------------------------------
// Battle Shell & Shared Modal Spawning
// ---------------------------------------------------------------------------

pub(crate) fn spawn_battle_shell(root: &mut ChildSpawnerCommands, fonts: &CardFonts) {
    // Battle 39% | 22% | 39% root (hidden during Prep)
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(DESIGN_W),
            height: Val::Px(DESIGN_H),
            display: Display::None,
            ..default()
        },
        Pickable::IGNORE,
        BattleShellRoot,
    ))
    .with_children(|battle| {
        // Left Vitals (You) above Left 3×3 grid
        battle.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(BATTLE_LEFT_X),
                top: Val::Px(BATTLE_VITALS_TOP),
                width: Val::Px(BATTLE_LEFT_W),
                height: Val::Px(BATTLE_VITALS_H),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexStart,
                row_gap: Val::Px(3.0),
                padding: UiRect::top(Val::Px(2.0)),
                ..default()
            },
            Pickable::IGNORE,
            BattleYouVitalsRoot,
        ));

        // Right Vitals (Opponent / Champion) above Right mirrored 3×3 grid
        battle.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(BATTLE_RIGHT_X),
                top: Val::Px(BATTLE_VITALS_TOP),
                width: Val::Px(BATTLE_RIGHT_W),
                height: Val::Px(BATTLE_VITALS_H),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexStart,
                row_gap: Val::Px(3.0),
                padding: UiRect::top(Val::Px(2.0)),
                ..default()
            },
            Pickable::IGNORE,
            BattleEnemyVitalsRoot,
        ));

        // Center Spine (Astrolabe Round dial, pair exchange, circular transport, tools row)
        battle.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(BATTLE_CENTER_X),
                top: Val::Px(24.0),
                width: Val::Px(BATTLE_CENTER_W),
                height: Val::Px(1024.0),
                padding: UiRect::axes(Val::Px(22.0), Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            Pickable::IGNORE,
            BattleSpineBody,
        ));
    });

    // Shared Detail Modal (Shop Card Inspect, Battle Revealed-Card Inspect, Battle Effect Inspect)
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(DESIGN_W),
            height: Val::Px(DESIGN_H),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            display: Display::None,
            ..default()
        },
        BackgroundColor(SCRIM_BG),
        GlobalZIndex(34),
        DetailModalRoot,
    ))
    .with_children(|scrim| {
        scrim
            .spawn((
                Node {
                    width: Val::Px(820.0),
                    max_height: Val::Px(940.0),
                    padding: UiRect::all(Val::Px(28.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(2.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(DARK_INDIGO_PANEL),
                BorderColor::all(BRASS),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        ..default()
                    },
                    DetailModalBody,
                ));
            });
    });

    // Hold-to-Recall Original Lineup Overlay (separate pre-fight snapshot, zero future/opponent leak)
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(BATTLE_LEFT_X),
            top: Val::Px(BATTLE_GRID_TOP),
            width: Val::Px(BATTLE_LEFT_W),
            height: Val::Px(884.0),
            padding: UiRect::all(Val::Px(20.0)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.0),
            border: UiRect::all(Val::Px(2.0)),
            display: Display::None,
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.035, 0.047, 0.098, 0.98)),
        BorderColor::all(BRASS_HI),
        GlobalZIndex(32),
        RecallOverlay,
    ))
    .with_children(|m| {
        m.spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..default()
            },
            RecallBodyRoot,
        ));
    });

    // Battle Verdict Modal Overlay
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(DESIGN_W),
            height: Val::Px(DESIGN_H),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            display: Display::None,
            ..default()
        },
        BackgroundColor(SCRIM_BG),
        GlobalZIndex(38),
        VerdictModal,
    ))
    .with_children(|scrim| {
        scrim
            .spawn((
                Node {
                    width: Val::Px(880.0),
                    padding: UiRect::all(Val::Px(28.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(2.2)),
                    ..default()
                },
                BackgroundColor(DARK_INDIGO_PANEL),
                BorderColor::all(BRASS_HI),
            ))
            .with_children(|m| {
                m.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(12.0),
                        ..default()
                    },
                    VerdictBodyRoot,
                ));
            });
    });

    // Run End Screen Modal Overlay
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(DESIGN_W),
            height: Val::Px(DESIGN_H),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            display: Display::None,
            ..default()
        },
        BackgroundColor(SCRIM_BG),
        GlobalZIndex(40),
        RunEndModal,
    ))
    .with_children(|scrim| {
        scrim
            .spawn((
                Node {
                    width: Val::Px(860.0),
                    padding: UiRect::all(Val::Px(30.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(16.0),
                    border: UiRect::all(Val::Px(2.2)),
                    ..default()
                },
                BackgroundColor(DARK_INDIGO_PANEL),
                BorderColor::all(BRASS_HI),
            ))
            .with_children(|m| {
                m.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(12.0),
                        ..default()
                    },
                    RunEndBodyRoot,
                ));
                m.spawn((
                    Button,
                    Node {
                        margin: UiRect::top(Val::Px(10.0)),
                        padding: UiRect::axes(Val::Px(28.0), Val::Px(12.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.13, 0.08)),
                    BorderColor::all(BRASS_HI),
                    GridButton::NewRun,
                ))
                .with_children(|btn| {
                    spawn_sym_text(btn, "★  NEW 8-ROUND RUN", fonts, 18.0, BRASS_HI, true, false);
                });
            });
    });
}

// ---------------------------------------------------------------------------
// Battle HUD & Modal Sync
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_battle_hud(
    commands: &mut Commands,
    state: &GridTableState,
    fonts: &CardFonts,
    icons: &BattleIcons,
    showcase: Option<&VitalsView>,
    battle_shell: &mut Node,
    detail_modal: &mut Node,
    recall_overlay: &mut Node,
    verdict_modal: &mut Node,
    run_end_modal: &mut Node,
    you_vitals: (Entity, Option<&Children>),
    enemy_vitals: (Entity, Option<&Children>),
    spine: (Entity, Option<&Children>),
    detail_body: (Entity, Option<&Children>),
    recall_body: (Entity, Option<&Children>),
    verdict_body: (Entity, Option<&Children>),
    run_end_body: (Entity, Option<&Children>),
) {
    let is_battle = state.phase == TablePhase::Battle;
    battle_shell.display = if is_battle { Display::Flex } else { Display::None };

    let active_frame = state
        .battle
        .as_ref()
        .and_then(|b| b.frames.get(state.frame_idx));

    if is_battle && let (Some(trace), Some(frame)) = (&state.battle, active_frame) {
        let previous = state
            .frame_idx
            .checked_sub(1)
            .and_then(|i| trace.frames.get(i));
        for (side, (entity, children)) in [(Side::You, you_vitals), (Side::Enemy, enemy_vitals)] {
            clear_children(commands, children);
            let live = VitalsView::from_frame(frame, previous, side);
            let view = showcase.filter(|_| side == Side::You).unwrap_or(&live);
            let label = side_name(side, state.is_champion_battle);
            commands
                .entity(entity)
                .with_children(|p| build_blackletter_vitals(p, fonts, icons, side, label, view));
        }

        // 2. Center Spine (Astrolabe Round dial, current-pair exchange, transport, tools)
        clear_children(commands, spine.1);
        commands.entity(spine.0).with_children(|sp| {
            build_battle_spine(sp, fonts, state, trace, frame);
        });
    }

    // 3. Detail Modal (Shop Card Inspect, Battle Revealed-Card Inspect, Battle Effect Inspect)
    let show_detail = state.detail_modal.is_some();
    detail_modal.display = if show_detail {
        Display::Flex
    } else {
        Display::None
    };
    if let Some(content) = &state.detail_modal {
        clear_children(commands, detail_body.1);
        commands.entity(detail_body.0).with_children(|body| {
            build_detail_modal(body, fonts, icons, state, content, showcase);
        });
    }

    // 4. Hold-to-Recall Original Lineup Overlay
    let show_recall = is_battle && state.recall_held;
    recall_overlay.display = if show_recall {
        Display::Flex
    } else {
        Display::None
    };
    if show_recall {
        clear_children(commands, recall_body.1);
        commands.entity(recall_body.0).with_children(|body| {
            build_recall_drawer(body, fonts, state);
        });
    }

    // 5. Verdict Modal
    let show_verdict = is_battle && state.verdict_open;
    verdict_modal.display = if show_verdict {
        Display::Flex
    } else {
        Display::None
    };
    if show_verdict && let Some(trace) = &state.battle {
        clear_children(commands, verdict_body.1);
        commands.entity(verdict_body.0).with_children(|body| {
            build_verdict_modal(body, fonts, state, trace);
        });
    }

    // 6. Run End Modal
    let show_run_end = state.run.status != RunStatus::InProgress;
    run_end_modal.display = if show_run_end {
        Display::Flex
    } else {
        Display::None
    };
    if show_run_end {
        clear_children(commands, run_end_body.1);
        commands.entity(run_end_body.0).with_children(|body| {
            build_run_end_modal(body, fonts, state);
        });
    }
}

// ---------------------------------------------------------------------------
// Vitals Header (Bound to Real grid_combat::MAX_HP and Active-Only Effects)
// ---------------------------------------------------------------------------

#[derive(Component)]
pub(crate) struct HpMote;
#[derive(Component)]
pub(crate) struct EffectTip;
#[derive(Component)]
pub(crate) struct EffectOverflow;
#[derive(Component)]
pub(crate) struct PairExchange;

/// Keep time outside the rebuilt header so pausing or hovering doesn't replay the hit.
pub(crate) fn animate_battle_hud(
    time: Res<Time>,
    state: Res<GridTableState>,
    mut clock: Local<(Option<usize>, f32)>,
    forge: Res<crate::forge_ui::ForgeStudio>,
    mut beams: Query<&mut Visibility, With<GridBeamVisual>>,
    mut motes: Query<(&mut UiTransform, &mut TextColor), With<HpMote>>,
    mut exchange: Query<&mut Visibility, (With<PairExchange>, Without<GridBeamVisual>)>,
) {
    let cursor = (state.phase == TablePhase::Battle).then_some(state.frame_idx);
    if clock.0 != cursor {
        *clock = (cursor, 0.0);
    }
    clock.1 += time.delta_secs();
    // A diagonal can cross another card's text. Retire the beams after
    // impact even if paused, and never replay them on a hover rebuild.
    let turning = state.showing_backs();
    for mut visibility in &mut beams {
        visibility.set_if_neq(if clock.1 >= 0.6 || forge.open || turning {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for mut visibility in &mut exchange {
        visibility.set_if_neq(if turning {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    let t = (clock.1 / 1.15).min(1.0);
    for (mut transform, mut color) in &mut motes {
        transform.translation = Val2::px(0., -26. * t);
        color.0.set_alpha((2.5 * (1. - t)).min(1.));
    }
}

pub(crate) fn update_effect_tips(
    mut tips: Query<(&ChildOf, &mut Node), With<EffectTip>>,
    buttons: Query<&Interaction, With<Button>>,
) {
    for (parent, mut node) in &mut tips {
        let hovered = matches!(buttons.get(parent.parent()), Ok(Interaction::Hovered));
        let display = if hovered {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
}

fn absolute(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        width: px(w),
        height: px(h),
        ..default()
    }
}

fn diamond(parent: &mut ChildSpawnerCommands, x: f32, y: f32, size: f32, color: Color) {
    parent.spawn((
        Node {
            border: UiRect::all(px(1.)),
            ..absolute(x - size * 0.5, y - size * 0.5, size, size)
        },
        UiTransform::from_rotation(Rot2::degrees(45.)),
        BackgroundColor(color),
        BorderColor::all(IVORY),
        BoxShadow::new(BRASS_HI.with_alpha(0.65), px(0.), px(0.), px(1.), px(9.)),
        Pickable::IGNORE,
    ));
}

pub(crate) fn mark_active_pair(overlay: &mut ChildSpawnerCommands, frame: &BattleFrame) {
    for actor in frame.actors.iter().flatten() {
        let center = battle_spotlight_center(actor.side, actor.slot);
        let w = BATTLE_CARD_W * BATTLE_SPOTLIGHT_SCALE + 6.;
        let h = BATTLE_CARD_H * BATTLE_SPOTLIGHT_SCALE + 6.;
        overlay
            .spawn((
                Node {
                    border: UiRect::all(px(2.)),
                    border_radius: BorderRadius::all(px(5.)),
                    ..absolute(center.x - w * 0.5, center.y - h * 0.5, w, h)
                },
                BorderColor::all(Color::srgb_u8(255, 243, 194)),
                GlobalZIndex(16),
                Pickable::IGNORE,
            ))
            .with_children(|rim| {
                // Concentric translucent strokes keep the glow off the printed face.
                for (gap, opacity) in [(2., 0.45), (4., 0.26), (6., 0.14), (8., 0.07)] {
                    rim.spawn((
                        Node {
                            border: UiRect::all(px(2.)),
                            border_radius: BorderRadius::all(px(5. + gap)),
                            ..absolute(-2. - gap, -2. - gap, w + 2. * gap, h + 2. * gap)
                        },
                        BorderColor::all(Color::srgba(1., 0.76, 0.33, opacity)),
                        Pickable::IGNORE,
                    ));
                }
                for y in [-2., h - 2.] {
                    diamond(rim, w * 0.5 - 2., y, 12., IVORY);
                }
            });
    }
}

fn effect_label(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    icons: &BattleIcons,
    kind: EffectKind,
    label: &str,
    size: f32,
) {
    let icon = Icon::Status(kind);
    parent
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(6.),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            icon.spawn(row, icons, icon.color());
            spawn_sym_text(row, label, fonts, size, icon.color(), true, false);
        });
}

fn build_blackletter_vitals(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    icons: &BattleIcons,
    side: Side,
    label: &str,
    view: &VitalsView,
) {
    parent
        .spawn((
            Node {
                width: percent(100.),
                height: px(50.),
                align_items: AlignItems::Center,
                column_gap: px(18.),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|header| {
            header
                .spawn((
                    Node {
                        width: px(183.),
                        align_items: AlignItems::Center,
                        column_gap: px(14.),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|title| {
                    title.spawn((
                        Text::new(label),
                        fonts.font(&fonts.blackletter, 40.),
                        TextColor(IVORY),
                        TextLayout::new_with_linebreak(LineBreak::NoWrap),
                    ));
                    if side == Side::You {
                        title.spawn((
                            Node {
                                flex_grow: 1.,
                                height: px(1.),
                                ..default()
                            },
                            BackgroundColor(BRASS_DIM),
                        ));
                    }
                });

            const BAR: f32 = 340.;
            header
                .spawn((
                    Node {
                        width: px(BAR),
                        height: px(24.),
                        border: UiRect::all(px(1.5)),
                        padding: UiRect::all(px(3.)),
                        ..default()
                    },
                    BackgroundColor(HP_BAR_BG),
                    BorderColor::all(BRASS),
                    Pickable::IGNORE,
                ))
                .with_children(|bar| {
                    bar.spawn((
                        Node {
                            width: percent(100.),
                            height: percent(100.),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|track| {
                        track.spawn((
                            Node {
                                width: percent(100. * view.fraction()),
                                height: percent(100.),
                                ..default()
                            },
                            BackgroundGradient::from(LinearGradient::to_bottom(vec![
                                Color::srgb_u8(255, 153, 131).into(),
                                HP_BAR_FILL.into(),
                                Color::srgb_u8(174, 36, 46).into(),
                                Color::srgb_u8(251, 106, 81).into(),
                            ])),
                            Pickable::IGNORE,
                        ));
                        for i in 1..6 {
                            track.spawn((
                                Node {
                                    left: percent(i as f32 * 100. / 6.),
                                    height: percent(100.),
                                    ..absolute(0., 0., 1.5, 0.)
                                },
                                BackgroundColor(Color::srgba(0.14, 0.05, 0.10, 0.7)),
                                Pickable::IGNORE,
                            ));
                        }
                    });
                    for x in [-1.5, BAR - 1.5] {
                        diamond(bar, x, 10.5, 10., Color::srgb_u8(113, 74, 47));
                    }
                    if view.hp_delta != 0 {
                        bar.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(BAR + 84.),
                                top: px(55.),
                                ..default()
                            },
                            Text::new(format!("{:+}", view.hp_delta)),
                            fonts.font(&fonts.serif_bold, 27.),
                            TextColor(if view.hp_delta > 0 {
                                EMERALD
                            } else {
                                CRIMSON_LIFE
                            }),
                            TextShadow::default(),
                            HpMote,
                            Pickable::IGNORE,
                        ));
                    }
                });

            header
                .spawn((
                    Node {
                        flex_grow: 1.,
                        justify_content: JustifyContent::FlexEnd,
                        align_items: AlignItems::Center,
                        column_gap: px(6.),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|hp| {
                    Icon::Heart.spawn(hp, icons, CRIMSON_LIFE);
                    spawn_sym_text(hp, &view.hp.to_string(), fonts, 35., IVORY, true, false);
                    spawn_sym_text(
                        hp,
                        &format!("/ {} HP", view.max_hp),
                        fonts,
                        20.,
                        IVORY_SOFT,
                        true,
                        false,
                    );
                });
        });

    for group in [StatusEffectGroup::Buff, StatusEffectGroup::Debuff] {
        let (shown, overflow) = view.compact(group);
        if shown.is_empty() {
            continue;
        }
        parent
            .spawn((
                Node {
                    height: px(36.),
                    align_items: AlignItems::Center,
                    column_gap: px(12.),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|row| {
                let open = GridButton::InspectGroup(side, group);
                row.spawn((
                    Button,
                    Node {
                        min_height: px(36.),
                        align_items: AlignItems::Center,
                        width: px(92.),
                        ..default()
                    },
                    open,
                ))
                .with_children(|b| {
                    spawn_sym_text(b, group.title(), fonts, 20., PALE_TEXT, true, false)
                });
                for entry in shown {
                    let ink = Icon::Status(entry.kind).color();
                    let name = if entry.kind == EffectKind::Reflect {
                        "Reflect "
                    } else {
                        ""
                    };
                    row.spawn((
                        Button,
                        Node {
                            min_height: px(36.),
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(px(9.)),
                            border: UiRect::all(px(1.)),
                            border_radius: BorderRadius::all(px(4.)),
                            ..default()
                        },
                        BorderColor::all(ink.with_alpha(0.45)),
                        BackgroundColor(DARK_INDIGO_PANEL),
                        GridButton::InspectEffect(side, entry.kind),
                    ))
                    .with_children(|chip| {
                        effect_label(
                            chip,
                            fonts,
                            icons,
                            entry.kind,
                            &format!("{name}{}", entry.display_value()),
                            21.,
                        );
                        chip.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: px(35.),
                                left: px(-32.),
                                width: px(340.),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(6.),
                                padding: UiRect::all(px(15.)),
                                border: UiRect::all(px(1.)),
                                display: Display::None,
                                ..default()
                            },
                            BackgroundColor(DARK_INDIGO_PANEL),
                            BorderColor::all(ink),
                            GlobalZIndex(29),
                            Pickable::IGNORE,
                            EffectTip,
                        ))
                        .with_children(|tip| {
                            spawn_sym_text(tip, entry.kind.name(), fonts, 22., ink, true, false);
                            spawn_sym_text(
                                tip,
                                &entry.kind.description(),
                                fonts,
                                18.,
                                IVORY_SOFT,
                                false,
                                true,
                            );
                        });
                    });
                }
                if overflow > 0 {
                    row.spawn((
                        Button,
                        EffectOverflow,
                        Node {
                            min_height: px(36.),
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(px(10.)),
                            ..default()
                        },
                        BackgroundColor(DARK_INDIGO_SUB),
                        open,
                    ))
                    .with_children(|b| {
                        spawn_sym_text(
                            b,
                            &format!("+{overflow}"),
                            fonts,
                            21.,
                            BRASS_HI,
                            true,
                            false,
                        )
                    });
                }
            });
    }
}

/// Concentric brass scales with longer hour marks and four ivory compass points.
fn compass(dial: &mut ChildSpawnerCommands) {
    for r in [80., 87., 100.] {
        dial.spawn((
            Node {
                border: UiRect::all(px(1.)),
                border_radius: BorderRadius::MAX,
                ..absolute(104. - r, 104. - r, 2. * r, 2. * r)
            },
            BorderColor::all(BRASS_DIM),
            Pickable::IGNORE,
        ));
    }
    for i in 0..60 {
        let angle = i as f32 * std::f32::consts::TAU / 60.;
        let (sin, cos) = angle.sin_cos();
        let major = i % 5 == 0;
        let h = if major { 13. } else { 6. };
        let r = 99. - h * 0.5;
        dial.spawn((
            absolute(
                103. + sin * r,
                104. - cos * r - h * 0.5,
                if major { 2. } else { 1. },
                h,
            ),
            UiTransform::from_rotation(Rot2::radians(angle)),
            BackgroundColor(if major { BRASS } else { BRASS_DIM }),
            Pickable::IGNORE,
        ));
        if i % 15 == 0 {
            diamond(dial, 104. + sin * 106., 104. - cos * 106., 10., BRASS_HI);
        }
    }
}

fn build_battle_spine(
    sp: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    state: &GridTableState,
    trace: &BattleTrace,
    frame: &BattleFrame,
) {
    let at_end = state.frame_idx + 1 >= trace.frames.len();

    // 1. Astrolabe Round Dial (centered at top of spine)
    sp.spawn((
        Node {
            width: Val::Px(212.0),
            height: Val::Px(212.0),
            margin: UiRect::top(Val::Px(10.0)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgb(0.06, 0.07, 0.14)),
        BorderColor::all(BRASS),
        Pickable::IGNORE,
    ))
    .with_children(|dial| {
        compass(dial);
        if at_end {
            let (word, accent) = match trace.outcome {
                BattleOutcome::YouWin => ("Victory", EMERALD),
                BattleOutcome::EnemyWin => ("Defeat", CRIMSON_LIFE),
                BattleOutcome::Draw => ("Draw", SOLAR),
            };
            spawn_sym_text(dial, word, fonts, 26.0, accent, true, false);
            spawn_sym_text(
                dial,
                &format!("{} HP", frame.vitals[0].hp),
                fonts,
                38.0,
                IVORY,
                true,
                false,
            );
        } else {
            spawn_sym_text(dial, "ROUND", fonts, 22.0, PALE_TEXT, true, false);
            spawn_sym_text(
                dial,
                roman_round(state.run.round),
                fonts,
                52.0,
                IVORY,
                true,
                false,
            );
        }
    });

    // 2. Current-Pair Exchange Area (You + ✧ divider + Opponent/Champion)
    sp.spawn((
        PairExchange,
        Node {
            width: Val::Percent(100.0),
            flex_grow: 1.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(16.0),
            padding: UiRect::vertical(Val::Px(12.0)),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|ev| {
        build_exchange_side(ev, fonts, state, frame, Side::You);

        // Ornamental ✧ divider
        ev.spawn((
            Node {
                width: Val::Percent(100.0),
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|div| {
            div.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(1.2),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
                Pickable::IGNORE,
            ));
            spawn_sym_text(div, "✧", fonts, 24.0, BRASS, true, false);
            div.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(1.2),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
                Pickable::IGNORE,
            ));
        });

        build_exchange_side(ev, fonts, state, frame, Side::Enemy);

        if at_end {
            ev.spawn((
                Button,
                Node {
                    margin: UiRect::top(Val::Px(10.0)),
                    padding: UiRect::axes(Val::Px(22.0), Val::Px(9.0)),
                    border: UiRect::all(Val::Px(1.8)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.14, 0.11, 0.08)),
                BorderColor::all(BRASS_HI),
                GridButton::ToggleVerdict,
            ))
            .with_children(|btn| {
                spawn_sym_text(btn, "★  View Verdict", fonts, 18.0, BRASS_HI, true, false);
            });
        }
    });

    // 3. Circular Transport Controls (Prev / Play-Pause-Replay / Next)
    // Explicitly NO reveal counter and NO progress markers above Play!
    let at_start = state.frame_idx == 0;
    sp.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(22.0),
            margin: UiRect::bottom(Val::Px(22.0)),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|tr| {
        // Prev button
        tr.spawn((
            Button,
            Node {
                width: Val::Px(58.0),
                height: Val::Px(58.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgb(0.027, 0.035, 0.086)),
            BorderColor::all(if at_start { INK_HAIR } else { INK_LINE }),
            GridButton::StepBack,
        ))
        .with_children(|b| {
            spawn_sym_text(
                b,
                "←",
                fonts,
                22.0,
                if at_start { INK_MUTED } else { PALE_TEXT },
                true,
                false,
            );
        });

        // Play / Pause / Replay centerpiece button
        let go_glyph = if state.autoplay {
            "❚❚"
        } else if at_end {
            "↻"
        } else {
            "▶"
        };
        tr.spawn((
            Button,
            Node {
                width: Val::Px(78.0),
                height: Val::Px(78.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgb(0.098, 0.086, 0.133)), // #191622
            BorderColor::all(Color::srgb(0.839, 0.741, 0.537)), // #d6bd89
            Outline::new(px(1.5), px(4.), BRASS),
            BoxShadow::new(BRASS_DIM, px(0.), px(0.), px(1.), px(18.)),
            GridButton::ToggleAutoplay,
        ))
        .with_children(|b| {
            spawn_sym_text(
                b,
                go_glyph,
                fonts,
                28.0,
                Color::srgb(0.976, 0.867, 0.627), // #f9dda0
                true,
                false,
            );
        });

        // Next button
        tr.spawn((
            Button,
            Node {
                width: Val::Px(58.0),
                height: Val::Px(58.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgb(0.027, 0.035, 0.086)),
            BorderColor::all(if at_end { INK_HAIR } else { INK_LINE }),
            GridButton::StepForward,
        ))
        .with_children(|b| {
            spawn_sym_text(
                b,
                "→",
                fonts,
                22.0,
                if at_end { INK_MUTED } else { PALE_TEXT },
                true,
                false,
            );
        });
    });

    // 4. Tools Row (Speed | Skip | Battle log | Lineup (R))
    sp.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            margin: UiRect::bottom(Val::Px(10.0)),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|tools| {
        let speed_lbl = state.speed.label();
        spawn_tool_btn(tools, fonts, speed_lbl, GridButton::ToggleSpeed, false);
        spawn_tool_btn(tools, fonts, "Skip", GridButton::SkipToVerdict, true);
        spawn_tool_btn(tools, fonts, "Battle log", GridButton::ToggleFullLog, true);
        spawn_tool_btn(tools, fonts, "Lineup (R)", GridButton::HoldRecall, true);
    });
}

fn build_exchange_side(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    state: &GridTableState,
    frame: &BattleFrame,
    side: Side,
) {
    let exchange = exchange_side(&state.run.catalog, frame, side, state.is_champion_battle);
    let preview = frame.kind == FrameKind::Preview;
    let phase = match frame.kind {
        FrameKind::Preview => " · Pending",
        FrameKind::Commit | FrameKind::FinalPoison => " · Resolved",
        FrameKind::Start => "",
    };
    let label = format!(
        "{}{}{phase}",
        side_name(side, state.is_champion_battle),
        exchange.repeat
    );
    let tone = if exchange.waiting {
        INK_MUTED
    } else if preview {
        BRASS_HI
    } else {
        PALE_TEXT
    };
    parent
        .spawn((
            Node {
                width: percent(100.),
                min_height: px(152.),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(6.),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|block| {
            spawn_sym_text(block, &label, fonts, 20., tone, true, false);
            if exchange.waiting {
                spawn_sym_text(block, &exchange.title, fonts, 32., INK_MUTED, false, false);
            } else {
                block.spawn((
                    Text::new(&exchange.title),
                    fonts.font(&fonts.blackletter, 36.),
                    TextColor(IVORY),
                    TextLayout::new_with_justify(Justify::Center),
                ));
            }
            let size = if exchange.detail.chars().count() > 96 {
                17.
            } else {
                21.
            };
            block
                .spawn((
                    Text::new(""),
                    fonts.font(&fonts.serif_regular, size),
                    TextColor(tone),
                    TextLayout::new_with_justify(Justify::Center),
                ))
                .with_children(|text| {
                    for word in exchange.detail.split_inclusive(char::is_whitespace) {
                        let key = word
                            .trim_matches(|c: char| !c.is_alphabetic())
                            .to_ascii_lowercase();
                        let color = match key.as_str() {
                            "damage" | "destroyed" | "lost" => CRIMSON_LIFE,
                            "shield" | "ward" => SHIELD_BLUE,
                            "healed" | "heal" => EMERALD,
                            "poison" => POISON_GREEN,
                            "seal" | "sealed" | "echo" | "trap" => VIOLET,
                            "reflect" | "reflected" => BRASS_HI,
                            _ => IVORY_SOFT,
                        };
                        let ink = if preview || exchange.waiting {
                            tone
                        } else {
                            color
                        };
                        text.spawn((
                            TextSpan::new(word),
                            fonts.font(&fonts.serif_regular, size),
                            TextColor(ink),
                        ));
                    }
                });
            if matches!(frame.kind, FrameKind::Commit | FrameKind::FinalPoison)
                && let Some(prev) = state
                    .frame_idx
                    .checked_sub(1)
                    .and_then(|i| state.battle.as_ref()?.frames.get(i))
            {
                let v = &frame.vitals[side.idx()];
                let p = &prev.vitals[side.idx()];
                let changes = [
                    (
                        v.hp - p.hp,
                        "HP",
                        if v.hp < p.hp { CRIMSON_LIFE } else { EMERALD },
                    ),
                    (v.shield - p.shield, "Shield", SHIELD_BLUE),
                    (v.poison - p.poison, "Poison", POISON_GREEN),
                ];
                block
                    .spawn(Node {
                        column_gap: px(12.),
                        ..default()
                    })
                    .with_children(|row| {
                        for (delta, unit, ink) in changes {
                            if delta != 0 {
                                spawn_sym_text(
                                    row,
                                    &format!("{delta:+} {unit}"),
                                    fonts,
                                    19.,
                                    ink,
                                    true,
                                    false,
                                );
                            }
                        }
                    });
            }
        });
}

fn spawn_tool_btn(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    tag: GridButton,
    left_divider: bool,
) {
    parent
        .spawn((
            Button,
            Node {
                padding: UiRect::axes(Val::Px(11.0), Val::Px(6.0)),
                border: if left_divider {
                    UiRect::left(Val::Px(1.2))
                } else {
                    UiRect::ZERO
                },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(INK_LINE),
            tag,
        ))
        .with_children(|b| {
            spawn_sym_text(b, label, fonts, 17.5, PALE_TEXT, true, false);
        });
}

// ---------------------------------------------------------------------------
// Detail Modal (Shop Card Inspect, Battle Revealed-Card Inspect, Effect Inspect)
// ---------------------------------------------------------------------------

fn build_detail_modal(
    body: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    icons: &BattleIcons,
    state: &GridTableState,
    content: &DetailModalContent,
    showcase: Option<&VitalsView>,
) {
    // Modal Top Bar with Close button
    let heading = match content {
        DetailModalContent::ShopCard(ic) => state
            .run
            .catalog
            .card(&ic.card_id)
            .map_or(ic.card_id.clone(), |d| d.name.clone()),
        DetailModalContent::BattleCard { side, slot } => format!(
            "{} · Slot #{} ({})",
            side_name(*side, state.is_champion_battle),
            slot + 1,
            slot_name(*slot)
        ),
        DetailModalContent::EffectGroup { side, group } => format!(
            "{} · {}",
            side_name(*side, state.is_champion_battle),
            group.title()
        ),
        DetailModalContent::BattleEffect { side, effect, .. } => format!(
            "{} · {}",
            side_name(*side, state.is_champion_battle),
            effect.name()
        ),
    };

    body.spawn((
        Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::bottom(Val::Px(1.2)),
            padding: UiRect::bottom(Val::Px(10.0)),
            ..default()
        },
        BorderColor::all(INK_HAIR),
        Pickable::IGNORE,
    ))
    .with_children(|top| {
        top.spawn((
            Text::new(&heading),
            fonts.font(&fonts.blackletter, 36.),
            TextColor(IVORY),
        ));
        top.spawn((
            Button,
            Node {
                padding: UiRect::axes(Val::Px(16.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(DARK_INDIGO_BTN),
            BorderColor::all(INK_LINE),
            GridButton::CloseDetailModal,
        ))
        .with_children(|btn| {
            spawn_sym_text(btn, "×  Close", fonts, 16.0, IVORY, true, false);
        });
    });

    match content {
        DetailModalContent::ShopCard(ic) => {
            if let Some(def) = state.run.catalog.card(&ic.card_id) {
                let col = color_for_grid_color(def.color);
                let lvl = match ic.copies {
                    1 => "1 copy",
                    2 => "2 copies",
                    _ => "Golden (3 copies)",
                };
                let mut meta = format!(
                    "{} · Tier {} · {} · {}",
                    def.color.id().to_uppercase(),
                    if def.is_token { "T" } else { def.tier.roman() },
                    lvl,
                    ic.source_label
                );
                if ic.warded {
                    meta.push_str(" · WARD");
                }
                spawn_sym_text(body, &meta, fonts, 16.5, col, true, true);

                // Base effect box
                body.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        border: UiRect::all(Val::Px(1.2)),
                        ..default()
                    },
                    BackgroundColor(DARK_INDIGO_SUB),
                    BorderColor::all(INK_LINE),
                ))
                .with_children(|b| {
                    spawn_sym_text(b, "BASE EFFECT (1–2 COPIES)", fonts, 14.0, BRASS, true, false);
                    spawn_sym_text(b, &def.base_copy, fonts, 19.0, IVORY_SOFT, false, true);
                });

                // Golden effect box
                body.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.14, 0.11, 0.05, 0.92)),
                    BorderColor::all(SOLAR),
                ))
                .with_children(|b| {
                    spawn_sym_text(
                        b,
                        "★ GOLDEN EFFECT (3 COPIES)",
                        fonts,
                        14.0,
                        BRASS_HI,
                        true,
                        false,
                    );
                    spawn_sym_text(b, &def.golden_copy, fonts, 19.0, BRASS_HI, false, true);
                });

                let sell_g = (ic.copies.clamp(1, 3) as i32) * 2;
                spawn_sym_text(
                    body,
                    &format!("Sell value: +{sell_g}g"),
                    fonts,
                    15.5,
                    INK_MUTED,
                    false,
                    false,
                );
            }
        }
        DetailModalContent::BattleCard { side, slot } => {
            if let Some(trace) = &state.battle
                && let Some(rec) = inspect_card_in_battle(
                    &state.run.catalog,
                    trace,
                    state.frame_idx,
                    *side,
                    *slot,
                    state.is_champion_battle,
                )
            {
                let def = state.run.catalog.card(&rec.card_id);
                let display_name = card_display_name(&state.run.catalog, &rec.card_id, rec.golden);
                let accent = def.map_or(BRASS_HI, |d| color_for_grid_color(d.color));
                let tier_str = def.map_or("I", |d| if d.is_token { "T" } else { d.tier.roman() });
                let mut tags = rec.status_tags.join(" · ");
                if *side == Side::You
                    && let Some(card) = &trace.frames[state.frame_idx].grids[side.idx()][*slot]
                    && let Some(count) = arena_of_ideas::battle_playback::revealed_copies(
                        &trace.frames[0],
                        &state.original_lineup,
                        card,
                    )
                {
                    tags.push_str(&format!(
                        " · {count} {}",
                        if count == 1 { "copy" } else { "copies" }
                    ));
                }
                spawn_sym_text(
                    body,
                    &format!("{display_name}  ·  Tier {tier_str}  ·  {tags}"),
                    fonts,
                    22.0,
                    if rec.golden { BRASS_HI } else { accent },
                    true,
                    true,
                );

                if let Some(d) = def {
                    body.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::all(Val::Px(14.0)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(6.0),
                            border: UiRect::all(Val::Px(1.2)),
                            ..default()
                        },
                        BackgroundColor(DARK_INDIGO_SUB),
                        BorderColor::all(INK_LINE),
                    ))
                    .with_children(|b| {
                        spawn_sym_text(b, "PRINTED RULE", fonts, 13.5, BRASS, true, false);
                        spawn_sym_text(
                            b,
                            d.printed_copy(rec.golden),
                            fonts,
                            18.5,
                            IVORY_SOFT,
                            false,
                            true,
                        );
                    });
                }

                // Resolved Battle History (strictly up to frame_idx — never future frames!)
                body.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        border: UiRect::all(Val::Px(1.2)),
                        ..default()
                    },
                    BackgroundColor(DARK_INDIGO_SUB),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|b| {
                    spawn_sym_text(
                        b,
                        &format!("BATTLE RECORD THROUGH FRAME #{}", state.frame_idx),
                        fonts,
                        13.5,
                        BRASS,
                        true,
                        false,
                    );
                    if rec.effects_through_cursor.is_empty() {
                        spawn_sym_text(
                            b,
                            "No resolved events recorded for this card yet.",
                            fonts,
                            16.0,
                            INK_MUTED,
                            false,
                            true,
                        );
                    } else {
                        for line in rec.effects_through_cursor.iter().take(6) {
                            spawn_sym_text(b, line, fonts, 16.5, IVORY_SOFT, false, true);
                        }
                    }
                });
            } else {
                spawn_sym_text(
                    body,
                    "Only revealed cards can be inspected.",
                    fonts,
                    18.0,
                    PALE_TEXT,
                    false,
                    true,
                );
            }
        }
        DetailModalContent::EffectGroup { side, group } => {
            if let Some(frame) = state
                .battle
                .as_ref()
                .and_then(|b| b.frames.get(state.frame_idx))
            {
                let live = VitalsView::from_frame(frame, None, *side);
                let view = showcase.filter(|_| *side == Side::You).unwrap_or(&live);
                for entry in view.group(*group) {
                    body.spawn((
                        Button,
                        Node {
                            width: percent(100.),
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::all(px(14.)),
                            row_gap: px(6.),
                            ..default()
                        },
                        BackgroundColor(DARK_INDIGO_SUB),
                        GridButton::InspectEffect(*side, entry.kind),
                    ))
                    .with_children(|row| {
                        effect_label(
                            row,
                            fonts,
                            icons,
                            entry.kind,
                            &format!("{} {}   ▸", entry.kind.name(), entry.display_value()),
                            23.,
                        );
                        spawn_sym_text(
                            row,
                            &entry.kind.description(),
                            fonts,
                            18.,
                            IVORY_SOFT,
                            false,
                            true,
                        );
                    });
                }
            }
        }
        DetailModalContent::BattleEffect {
            side,
            effect,
            history_page,
            source_page,
        } => {
            let Some(trace) = &state.battle else { return };
            let Some(frame) = trace.frames.get(state.frame_idx) else {
                return;
            };
            let current = effect.read(&frame.vitals[side.idx()]);
            let ink = Icon::Status(*effect).color();
            effect_label(
                body,
                fonts,
                icons,
                *effect,
                &format!("{} {}", effect.name(), current.display_value()),
                28.,
            );
            spawn_sym_text(
                body,
                &effect.description(),
                fonts,
                20.,
                IVORY_SOFT,
                false,
                true,
            );

            if *effect == EffectKind::Shield {
                let breakdown = inspect_shield_sources(&state.run.catalog, frame, *side);
                let label = format!(
                    "Shield sources  ·  {} gained  ·  {} used or lost",
                    breakdown.total_gained, breakdown.total_consumed
                );
                const SOURCES: usize = 6;
                page_heading(
                    body,
                    fonts,
                    &label,
                    *source_page,
                    breakdown.sources.len().div_ceil(SOURCES),
                    |n| GridButton::EffectPage(*history_page, n),
                );
                for src in breakdown
                    .sources
                    .iter()
                    .rev()
                    .skip(source_page * SOURCES)
                    .take(SOURCES)
                {
                    spawn_sym_text(body, &src.label, fonts, 18., IVORY_SOFT, false, true);
                }
            }

            let history = effect_history(trace, state.frame_idx, *side, *effect);
            const POINTS: usize = 27;
            page_heading(
                body,
                fonts,
                "History  ·  Select a reveal to jump",
                *history_page,
                history.len().div_ceil(POINTS),
                |n| GridButton::EffectPage(n, *source_page),
            );
            let end = history.len().saturating_sub(history_page * POINTS);
            body.spawn((
                Node {
                    width: percent(100.),
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(10.),
                    row_gap: px(10.),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|strip| {
                for point in &history[end.saturating_sub(POINTS)..end] {
                    let latest = Some(point) == history.last();
                    strip
                        .spawn((
                            Button,
                            Node {
                                width: px(74.),
                                padding: UiRect::vertical(px(8.)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(1.5)),
                                ..default()
                            },
                            BackgroundColor(DARK_INDIGO_SUB),
                            BorderColor::all(if latest { BRASS_HI } else { INK_LINE }),
                            GridButton::JumpToBeat(point.frame_index),
                        ))
                        .with_children(|chip| {
                            spawn_sym_text(chip, &point.label, fonts, 16., PALE_TEXT, false, false);
                            spawn_sym_text(
                                chip,
                                &point.effect.display_value(),
                                fonts,
                                22.,
                                ink,
                                true,
                                false,
                            );
                        });
                }
            });
        }
    }
}

fn page_heading(
    body: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    page: usize,
    total: usize,
    action: impl Fn(usize) -> GridButton,
) {
    body.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: px(16.),
        margin: UiRect::top(px(10.)),
        ..default()
    })
    .with_children(|row| {
        spawn_sym_text(row, label, fonts, 19., BRASS, true, false);
        if page + 1 < total {
            spawn_tool_btn(row, fonts, "← Older", action(page + 1), true);
        }
        if page > 0 {
            spawn_tool_btn(row, fonts, "Newer →", action(page - 1), true);
        }
    });
}

// ---------------------------------------------------------------------------
// Hold-to-Recall Lineup Drawer, Verdict Modal & Run End Modal
// ---------------------------------------------------------------------------

fn build_recall_drawer(
    body: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    state: &GridTableState,
) {
    spawn_sym_text(
        body,
        "YOUR ORIGINAL LINEUP  ·  PRE-FIGHT SNAPSHOT",
        fonts,
        21.0,
        BRASS_HI,
        true,
        false,
    );
    spawn_sym_text(
        body,
        "Release Lineup, R or Tab to return to battle.",
        fonts,
        14.0,
        PALE_TEXT,
        false,
        true,
    );
    for row in 0..3 {
        body.spawn(Node {
            width: Val::Percent(100.0),
            column_gap: Val::Px(12.0),
            ..default()
        })
        .with_children(|r| {
            for col in 0..3 {
                let slot = row * 3 + col;
                let entry = &state.original_lineup[slot];
                let border_col = entry
                    .as_ref()
                    .and_then(|e| state.run.catalog.card(&e.card_id))
                    .map_or(INK_LINE, |d| color_for_grid_color(d.color));
                r.spawn((
                    Node {
                        width: Val::Px(220.0),
                        height: Val::Px(244.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::all(Val::Px(1.8)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(DARK_INDIGO_SUB),
                    BorderColor::all(border_col),
                ))
                .with_children(|cell| {
                    if let Some(orig) = entry
                        && let Some(def) = state.run.catalog.card(&orig.card_id)
                    {
                        let lvl = match orig.copies {
                            1 => "1 copy",
                            2 => "2 copies",
                            _ => "Golden",
                        };
                        spawn_sym_text(
                            cell,
                            &format!("#{} · {} ({lvl})", slot + 1, slot_name(slot)),
                            fonts,
                            12.5,
                            BRASS,
                            true,
                            false,
                        );
                        spawn_sym_text(
                            cell,
                            &def.name,
                            fonts,
                            18.0,
                            if orig.copies >= 3 { BRASS_HI } else { IVORY },
                            true,
                            true,
                        );
                        let copy = if orig.copies >= 3 {
                            &def.golden_copy
                        } else {
                            &def.base_copy
                        };
                        spawn_sym_text(cell, copy, fonts, 13.5, IVORY_SOFT, false, true);
                        let footer = if orig.warded {
                            "Starts Warded".to_string()
                        } else {
                            format!("{} · Tier {}", def.color.id().to_uppercase(), def.tier.roman())
                        };
                        spawn_sym_text(
                            cell,
                            &footer,
                            fonts,
                            12.5,
                            if orig.warded { COBALT } else { INK_MUTED },
                            orig.warded,
                            false,
                        );
                    } else {
                        spawn_sym_text(
                            cell,
                            &format!("#{} · {}", slot + 1, slot_name(slot)),
                            fonts,
                            13.0,
                            INK_MUTED,
                            true,
                            false,
                        );
                        spawn_sym_text(cell, "✧", fonts, 26.0, INK_MUTED, false, false);
                    }
                });
            }
        });
    }
}

fn build_verdict_modal(
    m: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    state: &GridTableState,
    trace: &BattleTrace,
) {
    let verdict = compute_verdict(
        &state.run.catalog,
        trace,
        &state.run,
        state.is_champion_battle,
    );
    let accent = match verdict.outcome {
        BattleOutcome::YouWin => EMERALD,
        BattleOutcome::EnemyWin => CRIMSON_LIFE,
        BattleOutcome::Draw => SOLAR,
    };
    spawn_sym_text(m, &verdict.title, fonts, 34.0, accent, true, false);
    spawn_sym_text(m, &verdict.reason_text, fonts, 20.0, IVORY, true, true);
    spawn_sym_text(m, &verdict.score_line, fonts, 18.0, BRASS_HI, true, true);

    // Run Consequence
    m.spawn((
        Node {
            width: Val::Px(800.0),
            padding: UiRect::all(Val::Px(14.0)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            border: UiRect::all(Val::Px(1.2)),
            ..default()
        },
        BackgroundColor(DARK_INDIGO_SUB),
        BorderColor::all(INK_LINE),
    ))
    .with_children(|box_n| {
        spawn_sym_text(box_n, "RUN CONSEQUENCE", fonts, 13.0, BRASS, true, false);
        spawn_sym_text(
            box_n,
            &verdict.life_consequence,
            fonts,
            16.0,
            IVORY,
            true,
            true,
        );
        spawn_sym_text(
            box_n,
            &verdict.next_action_detail,
            fonts,
            18.0,
            PALE_TEXT,
            false,
            true,
        );
    });

    // Factual Decisive Exchange box with direct Jump button
    if let Some(ex) = &verdict.decisive_exchange {
        m.spawn((
            Node {
                width: Val::Px(800.0),
                padding: UiRect::all(Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                border: UiRect::all(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.12, 0.10, 0.06, 0.94)),
            BorderColor::all(SOLAR),
        ))
        .with_children(|box_n| {
            spawn_sym_text(
                box_n,
                &format!("DECISIVE EXCHANGE  ·  {}", ex.headline),
                fonts,
                14.0,
                SOLAR,
                true,
                true,
            );
            spawn_sym_text(box_n, &ex.summary, fonts, 18., IVORY_SOFT, false, true);
            box_n
                .spawn((
                    Button,
                    Node {
                        align_self: AlignSelf::FlexStart,
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(7.0)),
                        border: UiRect::all(Val::Px(1.2)),
                        ..default()
                    },
                    BackgroundColor(DARK_INDIGO_BTN),
                    BorderColor::all(BRASS_HI),
                    GridButton::JumpToBeat(ex.frame_index),
                ))
                .with_children(|btn| {
                    spawn_sym_text(
                        btn,
                        &format!("Jump to Beat #{} (Pair {}) ▸", ex.frame_index, ex.pair_number),
                        fonts,
                        14.5,
                        BRASS_HI,
                        true,
                        false,
                    );
                });
        });
    }

    // Footer buttons: Inspect Battle vs Continue (single-settlement)
    m.spawn(Node {
        margin: UiRect::top(Val::Px(8.0)),
        column_gap: Val::Px(18.0),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Button,
            Node {
                padding: UiRect::axes(Val::Px(22.0), Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(DARK_INDIGO_BTN),
            BorderColor::all(BRASS),
            GridButton::ToggleVerdict,
        ))
        .with_children(|btn| {
            spawn_sym_text(btn, "Inspect Battle", fonts, 17.0, IVORY, true, false);
        });

        row.spawn((
            Button,
            Node {
                padding: UiRect::axes(Val::Px(28.0), Val::Px(12.0)),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.18, 0.14, 0.06)),
            BorderColor::all(BRASS_HI),
            GridButton::ContinueAfterBattle,
        ))
        .with_children(|btn| {
            spawn_sym_text(
                btn,
                &format!("★  {}", verdict.next_action_label),
                fonts,
                18.0,
                BRASS_HI,
                true,
                false,
            );
        });
    });
}

fn build_run_end_modal(
    m: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    state: &GridTableState,
) {
    let (title, accent, subtitle) = match state.run.status {
        RunStatus::ChampionVictory => (
            "★ CHAMPION VICTORY ★",
            SOLAR,
            format!(
                "Defeated Today's Champion on Round 8 (Attempt {}/{}) with {} Lives remaining.",
                state.run.r8_attempts.max(1),
                R8_MAX_ATTEMPTS,
                state.run.lives
            ),
        ),
        RunStatus::RunDefeat => (
            "RUN DEFEAT",
            CRIMSON_LIFE,
            format!("Eliminated at Round {}/8 (0 Lives remaining).", state.run.round),
        ),
        RunStatus::FailedClear => (
            "FAILED CLEAR · 3/3 ATTEMPTS",
            VIOLET,
            format!(
                "Champion stood after {}/{} Round 8 attempts ({} Lives remaining).",
                state.run.r8_attempts, R8_MAX_ATTEMPTS, state.run.lives
            ),
        ),
        RunStatus::InProgress => ("", BRASS_HI, String::new()),
    };

    let board_names: Vec<String> = state
        .run
        .grid
        .iter()
        .flatten()
        .map(|c| {
            let nm = state
                .run
                .catalog
                .card(&c.card_id)
                .map_or(c.card_id.as_str(), |d| d.name.as_str());
            format!("{nm} {}", c.level_label())
        })
        .collect();
    let board_summary = if board_names.is_empty() {
        "Empty 3×3 Grid".to_string()
    } else {
        board_names.join(" · ")
    };

    spawn_sym_text(m, title, fonts, 32.0, accent, true, false);
    spawn_sym_text(m, &subtitle, fonts, 17.5, IVORY, false, true);
    spawn_sym_text(
        m,
        &format!(
            "FINAL STATS  ·  Round {}/8  ·  Lives {}/3  ·  Gold {}g  ·  R8 Attempts {}/{}",
            state.run.round, state.run.lives, state.run.gold, state.run.r8_attempts, R8_MAX_ATTEMPTS
        ),
        fonts,
        15.5,
        BRASS_HI,
        true,
        false,
    );
    m.spawn((
        Node {
            width: Val::Px(760.0),
            padding: UiRect::all(Val::Px(14.0)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            border: UiRect::all(Val::Px(1.5)),
            ..default()
        },
        BackgroundColor(DARK_INDIGO_SUB),
        BorderColor::all(INK_LINE),
    ))
    .with_children(|box_node| {
        spawn_sym_text(box_node, "FINAL 3×3 BOARD", fonts, 13.0, BRASS, true, false);
        spawn_sym_text(box_node, &board_summary, fonts, 15.5, IVORY_SOFT, false, true);
    });
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid_combat::GRID_SLOTS;

    #[test]
    fn only_a_crowded_capture_creates_overflow_buttons() {
        use crate::grid_cards::GridCatalog;
        use crate::grid_combat::simulate;

        let mut frame = simulate(
            &GridCatalog::starter(),
            &Default::default(),
            &Default::default(),
        )
        .frames
        .remove(0);
        frame.vitals[0].shield = 6;
        let live = VitalsView::from_frame(&frame, None, Side::You);
        let fixture = live.clone().crowded_for_capture();
        for (view, chips, buff_buttons) in [(&live, 1, 1), (&fixture, 4, 2)] {
            let mut world = World::new();
            world.init_resource::<Assets<Image>>();
            let icons = BattleIcons::from_world(&mut world);
            let fonts = CardFonts {
                blackletter: default(),
                serif_regular: default(),
                serif_bold: default(),
                symbols: default(),
            };
            world.commands().spawn_empty().with_children(|row| {
                build_blackletter_vitals(row, &fonts, &icons, Side::You, "You", view);
            });
            world.flush();
            let buttons: Vec<_> = world.query::<&GridButton>().iter(&world).copied().collect();
            assert_eq!(
                buttons
                    .iter()
                    .filter(|b| matches!(b, GridButton::InspectEffect(..)))
                    .count(),
                chips
            );
            assert_eq!(
                buttons
                    .iter()
                    .filter(|b| **b == GridButton::InspectGroup(Side::You, StatusEffectGroup::Buff))
                    .count(),
                buff_buttons
            );
            assert_eq!(world.query::<&EffectTip>().iter(&world).count(), chips);
            assert_eq!(world.query::<&ImageNode>().iter(&world).count(), chips + 1);
            assert_eq!(
                world.query::<&EffectOverflow>().iter(&world).count(),
                buff_buttons - 1
            );
        }
    }

    #[test]
    fn battle_16_9_proportions_and_mirrored_grids_fit_cleanly() {
        assert_eq!(BATTLE_LEFT_W + BATTLE_CENTER_W + BATTLE_RIGHT_W, BATTLE_INNER_W);
        assert!((BATTLE_LEFT_W / BATTLE_INNER_W - 0.39).abs() < 0.005);
        assert!((BATTLE_CENTER_W / BATTLE_INNER_W - 0.22).abs() < 0.005);
        assert!((BATTLE_RIGHT_W / BATTLE_INNER_W - 0.39).abs() < 0.005);

        // Aspect ratio matches 240:298
        assert!((BATTLE_CARD_H / BATTLE_CARD_W - 298.0 / 240.0).abs() < 1e-4);

        // Mirrored Enemy grid: TR (slot 2) is closer to center than TL (slot 0)
        assert!(battle_grid_slot_center(Side::Enemy, 2).x < battle_grid_slot_center(Side::Enemy, 0).x);
        assert!(battle_grid_slot_center(Side::You, 2).x > battle_grid_slot_center(Side::You, 0).x);

        // All 18 cards + spotlights stay below Vitals header and inside 1080p
        let half_h = BATTLE_CARD_H * BATTLE_SPOTLIGHT_SCALE * 0.5;
        for side in [Side::You, Side::Enemy] {
            for slot in 0..GRID_SLOTS {
                let c = battle_grid_slot_center(side, slot);
                assert!(c.y - BATTLE_CARD_H * 0.5 >= BATTLE_VITALS_TOP + BATTLE_VITALS_H);
                assert!(c.y + BATTLE_CARD_H * 0.5 <= DESIGN_H - 20.0);

                let sc = battle_spotlight_center(side, slot);
                assert!(sc.y - half_h >= BATTLE_VITALS_TOP + BATTLE_VITALS_H + 10.0);
                assert!(sc.y + half_h <= DESIGN_H - 16.0);
            }
        }
    }
}
