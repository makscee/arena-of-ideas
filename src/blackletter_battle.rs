//! Mirrored battle HUD, playback, inspection, guide and results.

use bevy::{prelude::*, text::LineBreak};

use arena_of_ideas::battle_playback::{
    StatusEffectGroup, StatusEffectKind as EffectKind, VitalsView, card_display_name,
    compute_verdict, effect_history, inspect_card_in_battle, inspect_shield_sources, side_name,
};

use crate::{
    blackletter_log::{BattleIcons, Icon},
    card_ui::CardFonts,
    grid_combat::{BattleFrame, BattleOutcome, BattleTrace, FrameKind, Side, slot_name},
    grid_run::{R8_MAX_ATTEMPTS, RunStatus},
    grid_tabletop::{
        BRASS, BRASS_DIM, BRASS_HI, CRIMSON_LIFE, DARK_INDIGO_BTN, DARK_INDIGO_PANEL,
        DARK_INDIGO_SUB, DetailModalContent, EMERALD, GridButton, GridTableState, HP_BAR_BG,
        HP_BAR_FILL, INK_HAIR, INK_LINE, INK_MUTED, IVORY, IVORY_SOFT, PALE_TEXT, POISON_GREEN,
        SCRIM_BG, SHIELD_BLUE, SOLAR, TablePhase, VIOLET, action::Motion, clear_children,
        color_for_grid_color, spawn_sym_text,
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
        BackgroundColor(Color::srgb(0.012, 0.013, 0.043)),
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
                    spawn_sym_text(btn, "★  NEW RUN", fonts, 18.0, BRASS_HI, true, false);
                });
            });
    });
}

// ---------------------------------------------------------------------------
// Battle HUD & Modal Sync
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_battle_hud(
    lineup: &[Option<Handle<Image>>; 9],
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
    battle_shell.display = if is_battle {
        Display::Flex
    } else {
        Display::None
    };

    let active_frame = state.picture();
    if is_battle && let (Some(trace), Some(frame)) = (&state.battle, active_frame) {
        let previous = state
            .sequence
            .as_ref()
            .filter(|q| {
                q.hit
                    && matches!(
                        q.current().kind,
                        crate::grid_combat::ResolvedEventKind::DamageDealt { .. }
                            | crate::grid_combat::ResolvedEventKind::PoisonTicked { .. }
                    )
            })
            .map(|_| &trace.frames[state.frame_idx]);
        for (side, (entity, children)) in [(Side::You, you_vitals), (Side::Enemy, enemy_vitals)] {
            clear_children(commands, children);
            let live = VitalsView::from_frame(frame, previous, side);
            let view = showcase.filter(|_| side == Side::You).unwrap_or(&live);
            let label = side_name(side, state.is_champion_battle);
            commands
                .entity(entity)
                .with_children(|p| build_blackletter_vitals(p, fonts, icons, side, label, view));
        }

        // The verdict replaces the exchange and its playback controls.
        clear_children(commands, spine.1);
        if !state.verdict_open {
            commands.entity(spine.0).with_children(|sp| {
                build_battle_spine(sp, fonts, state, trace, frame);
            });
        }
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
            spawn_sym_text(body, "Starting lineup", fonts, 27., BRASS_HI, true, false);
            board_prints(body, lineup, 204.);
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
    let show_run_end = !is_battle && state.run.status != RunStatus::InProgress;
    run_end_modal.display = if show_run_end {
        Display::Flex
    } else {
        Display::None
    };
    if show_run_end {
        clear_children(commands, run_end_body.1);
        commands.entity(run_end_body.0).with_children(|body| {
            build_run_end_modal(body, fonts, state);
            board_prints(body, lineup, 150.);
            if state.run.last_battle.is_some() {
                spawn_tool_btn(
                    body,
                    fonts,
                    "Replay final battle",
                    GridButton::FinalReview,
                    false,
                );
            }
        });
    }
}

// ---------------------------------------------------------------------------
// Vitals Header (Bound to Real grid_combat::MAX_HP and Active-Only Effects)
// ---------------------------------------------------------------------------

#[derive(Component)]
pub(crate) struct EffectTip;
#[derive(Component)]
pub(crate) struct EffectOverflow;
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
                        if view.hp_delta < 0 {
                            let old = 100. * (view.hp - view.hp_delta) as f32 / view.max_hp as f32;
                            track.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    width: percent(old),
                                    height: percent(100.),
                                    ..default()
                                },
                                BackgroundColor(BRASS_HI),
                                Motion::Trail(old, 100. * view.fraction()),
                                Pickable::IGNORE,
                            ));
                        }
                        for (kind, y, color) in [
                            (EffectKind::Shield, 22., SHIELD_BLUE),
                            (EffectKind::Poison, 0., POISON_GREEN),
                        ] {
                            if let Some(effect) = view.effects.iter().find(|e| e.kind == kind) {
                                let poison = kind == EffectKind::Poison;
                                let val = if poison {
                                    effect.value.min(view.hp)
                                } else {
                                    effect.value.min(view.max_hp)
                                };
                                track.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        top: px(y),
                                        left: percent(if poison {
                                            100. * (view.hp - val) as f32 / view.max_hp as f32
                                        } else {
                                            0.
                                        }),
                                        width: percent(100. * val as f32 / view.max_hp as f32),
                                        height: px(if poison { 5. } else { 9. }),
                                        ..default()
                                    },
                                    BackgroundColor(color),
                                    ZIndex(2),
                                    Pickable::IGNORE,
                                ));
                            }
                        }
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
fn build_battle_spine(
    sp: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    state: &GridTableState,
    trace: &BattleTrace,
    frame: &BattleFrame,
) {
    let at_end = state.frame_idx + 1 >= trace.frames.len();

    let round = if state.practice {
        "Practice".into()
    } else {
        format!("Round {} / {}", state.run.round, state.run.final_round)
    };
    spawn_sym_text(sp, &round, fonts, 26., BRASS_HI, true, false);
    if frame.pair_number > 0 {
        let label = if frame.kind == FrameKind::FinalPoison {
            "Final poison".into()
        } else {
            format!("Reveal {}", frame.pair_number)
        };
        spawn_sym_text(sp, &label, fonts, 34., IVORY, true, false);
        for cause in frame.beat_causes.iter().flatten() {
            let source = card_display_name(
                &state.run.catalog,
                &cause.source_card_id,
                cause.source_golden,
            );
            let mode = if cause.origin == crate::grid_combat::BeatOrigin::Echo {
                "Echo"
            } else {
                "Re-flip"
            };
            spawn_sym_text(
                sp,
                &format!("{source} · {mode}"),
                fonts,
                21.,
                SOLAR,
                true,
                true,
            );
        }
    }
    sp.spawn(Node {
        flex_grow: 1.,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: px(15.),
        width: percent(100.),
        ..default()
    })
    .with_children(|p| {
        if let Some(q) = &state.sequence {
            let e = q.current();
            let (action, color) = q.label();
            let source = e
                .source
                .card_id
                .as_deref()
                .and_then(|id| state.run.catalog.card(id))
                .map(|d| d.name.as_str())
                .unwrap_or(
                    if matches!(
                        e.kind,
                        ReflectTriggered { .. }
                            | DamageDealt {
                                reflected: true,
                                ..
                            }
                    ) {
                        "Reflect"
                    } else {
                        "Poison"
                    },
                );
            spawn_sym_text(
                p,
                side_name(e.source.side, state.is_champion_battle),
                fonts,
                23.,
                PALE_TEXT,
                false,
                false,
            );
            p.spawn((
                Text::new(if e.source.golden {
                    format!("Golden {source}")
                } else {
                    source.to_owned()
                }),
                fonts.font(&fonts.blackletter, 39.),
                TextColor(IVORY),
            ));
            use crate::grid_combat::ResolvedEventKind::*;
            let caption = if q.overflow {
                "Through shield"
            } else {
                match e.kind {
                    DamageDealt {
                        reflected: true, ..
                    } => "Reflection",
                    DamageDealt {
                        from_trap: true, ..
                    } => "Trap strike",
                    DamageDealt {
                        shield_absorbed: n, ..
                    } if n > 0 => "Absorbed",
                    DamageDealt { .. } => "Strike",
                    PoisonTicked { .. } => "Poison damage",
                    _ if q.hit => "",
                    _ => &action,
                }
            };
            spawn_sym_text(p, caption, fonts, 29., color, true, true);
        } else if frame.kind == FrameKind::Start {
            spawn_sym_text(p, "Highest HP wins", fonts, 30., IVORY, true, true);
            spawn_sym_text(
                p,
                if state.practice {
                    "Corner Pyromancer deals 6. Center Sun Idol gives 9 Shield."
                } else {
                    "Cards reveal in order. A loss costs one life."
                },
                fonts,
                22.,
                PALE_TEXT,
                false,
                true,
            );
        } else if at_end {
            spawn_sym_text(
                p,
                match trace.outcome {
                    BattleOutcome::YouWin => "Victory",
                    BattleOutcome::EnemyWin => "Defeat",
                    _ => "Draw",
                },
                fonts,
                42.,
                BRASS_HI,
                true,
                false,
            );
        } else if frame.kind == FrameKind::Preview && !state.turning() {
            for a in frame.actors.iter().flatten() {
                spawn_sym_text(
                    p,
                    side_name(a.side, state.is_champion_battle),
                    fonts,
                    20.,
                    PALE_TEXT,
                    false,
                    false,
                );
                spawn_sym_text(
                    p,
                    &card_display_name(&state.run.catalog, &a.card_id, a.golden),
                    fonts,
                    25.,
                    IVORY,
                    true,
                    true,
                );
            }
        }
        if state.reached_frame_idx + 1 == trace.frames.len() {
            spawn_tool_btn(
                p,
                fonts,
                "Continue  →",
                GridButton::ContinueAfterBattle,
                false,
            );
            if let Some(h) = compute_verdict(
                &state.run.catalog,
                trace,
                &state.run,
                state.is_champion_battle,
            )
            .decisive_exchange
            {
                spawn_tool_btn(
                    p,
                    fonts,
                    "Battle highlight",
                    GridButton::JumpToBeat(h.frame_index),
                    false,
                );
            }
        }
    });
    sp.spawn(Node {
        width: percent(100.),
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        column_gap: px(4.),
        row_gap: px(5.),
        margin: UiRect::bottom(px(18.)),
        ..default()
    })
    .with_children(|p| {
        for (i, f) in trace
            .frames
            .iter()
            .enumerate()
            .take(state.reached_frame_idx + 1)
            .filter(|(_, f)| f.kind != FrameKind::Preview)
        {
            let on = i == state.frame_idx
                || (i + 1 == state.frame_idx && frame.kind == FrameKind::Preview);
            p.spawn((
                Button,
                GridButton::JumpToBeat(i),
                Node {
                    width: px(35.),
                    height: px(35.),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(if on { BRASS_HI } else { DARK_INDIGO_BTN }),
            ))
            .with_children(|b| {
                spawn_sym_text(
                    b,
                    &if i == 0 {
                        "↻".into()
                    } else if f.kind == FrameKind::FinalPoison {
                        "P".into()
                    } else {
                        f.pair_number.to_string()
                    },
                    fonts,
                    19.,
                    if on { DARK_INDIGO_PANEL } else { IVORY },
                    true,
                    false,
                )
            });
        }
    });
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
        if !state.autoplay {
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
        }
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

        if !state.autoplay {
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
        }
    });

    // 4. Tools Row (Speed | Skip | Battle log | Lineup (R))
    sp.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_wrap: FlexWrap::Wrap,
            margin: UiRect::bottom(Val::Px(10.0)),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|tools| {
        let speed_lbl = state.speed.label();
        spawn_tool_btn(tools, fonts, speed_lbl, GridButton::ToggleSpeed, false);
        spawn_tool_btn(tools, fonts, "Skip", GridButton::SkipToVerdict, true);
        if !state.autoplay {
            spawn_tool_btn(tools, fonts, "Battle log", GridButton::ToggleFullLog, true);
            spawn_tool_btn(tools, fonts, "Lineup · hold", GridButton::HoldRecall, true);
            spawn_tool_btn(tools, fonts, "Guide & settings", GridButton::Guide, false);
        }
    });
}

fn spawn_tool_btn(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    tag: GridButton,
    _left_divider: bool,
) {
    parent
        .spawn((
            Button,
            Node {
                padding: UiRect::axes(px(10.), px(10.)),
                margin: UiRect::all(px(3.)),
                border: UiRect::all(px(1.5)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(DARK_INDIGO_BTN),
            BorderColor::all(BRASS),
            tag,
        ))
        .with_children(|b| {
            spawn_sym_text(b, label, fonts, 21., IVORY, true, false);
        });
}

// ---------------------------------------------------------------------------
// Detail Modal (Shop Card Inspect, Battle Revealed-Card Inspect, Effect Inspect)
// ---------------------------------------------------------------------------

pub(crate) const GLOSSARY: &[(&str, &str)] = &[
    (
        "Neighbors",
        "Spaces sharing an edge. Diagonals do not count.",
    ),
    ("Opposite", "The mirrored space on the other board."),
    ("Shield", "Absorbs damage before HP. Poison bypasses it."),
    (
        "Poison",
        "Damages HP, then normally halves. It ticks again at the end.",
    ),
    (
        "Ward",
        "Blocks one hostile card effect unless it pierces Ward.",
    ),
    ("Seal", "Stops the card from revealing."),
    ("Reflect", "Returns damage from the next hit of 6 or more."),
    ("Echo", "Repeats a card’s base effect."),
    ("Re-flip", "Turns a card face-down to reveal again."),
    ("Trap", "Reacts to a hostile effect while face-down."),
    ("Shop", "Triggers when the next shop opens."),
];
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
        DetailModalContent::Guide(_) => "How to play".into(),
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
        DetailModalContent::Guide(page) => {
            body.spawn(Node {
                column_gap: px(14.),
                ..default()
            })
            .with_children(|tabs| {
                for (i, name) in ["First run", "Glossary", "Controls"].iter().enumerate() {
                    let label = if i == *page {
                        format!("◆ {name}")
                    } else {
                        name.to_string()
                    };
                    spawn_tool_btn(tabs, fonts, &label, GridButton::GuidePage(i), false);
                }
            });
            let paragraphs: &[(&str, &str)] = match page {
                0 => &[
                    (
                        "Defeat the Champion",
                        "You have three lives. Lose a battle and you lose one life. The Champion allows up to three attempts and one draw replay.",
                    ),
                    (
                        "Build your board",
                        "Drop on another card to sell and replace it. Three copies make Golden. Save up to 3 gold. Tier IV opens in round 7.",
                    ),
                    (
                        "Follow the order",
                        "Reveal left to right, then down. Skip empty and sealed spaces. The enemy board mirrors yours.",
                    ),
                    (
                        "Keep your HP",
                        "Each battle starts at 25 HP. Reach zero and you can be knocked out. Otherwise higher HP wins after final poison. Ties cost no life.",
                    ),
                ],
                1 => GLOSSARY,
                _ => &[
                    (
                        "Preparation",
                        "Right-click to inspect. R rerolls. Shift + F freezes. C previews the Champion. B opens the Codex. Enter fights.",
                    ),
                    (
                        "Battle",
                        "Space pauses or resumes. → steps one effect. ← returns to the previous snapshot. S changes speed. K skips to the result.",
                    ),
                    (
                        "Review",
                        "Hold R or Tab for your starting lineup. Click a face-up card to inspect. L opens history. Choose a number to jump or a row for details.",
                    ),
                    (
                        "Codex",
                        "Use / to search names or rules. G swaps Base and Golden. Arrows browse. Esc goes back.",
                    ),
                ],
            };
            for &(heading, copy) in paragraphs {
                if *page == 1 {
                    spawn_sym_text(
                        body,
                        &format!("{heading}   ·   {copy}"),
                        fonts,
                        20.,
                        IVORY,
                        false,
                        true,
                    );
                } else {
                    spawn_sym_text(body, heading, fonts, 24., BRASS_HI, true, false);
                    spawn_sym_text(body, copy, fonts, 21., IVORY, false, true);
                }
            }
            if *page == 0 && state.phase == TablePhase::Prep {
                spawn_tool_btn(
                    body,
                    fonts,
                    "Try a practice battle",
                    GridButton::Practice,
                    false,
                );
            }
            body.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|r| {
                for (label, tag) in [
                    (
                        if state.reduced_motion {
                            "Motion off"
                        } else {
                            "Motion on"
                        },
                        GridButton::Motion,
                    ),
                    (
                        if state.sound { "Sound on" } else { "Sound off" },
                        GridButton::Sound,
                    ),
                    (
                        if state.large_type {
                            "Large text"
                        } else {
                            "Normal text"
                        },
                        GridButton::TypeSize,
                    ),
                    (state.speed.label(), GridButton::ToggleSpeed),
                ] {
                    spawn_tool_btn(r, fonts, label, tag, false);
                }
            });
        }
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
                    spawn_sym_text(
                        b,
                        "BASE EFFECT (1–2 COPIES)",
                        fonts,
                        14.0,
                        BRASS,
                        true,
                        false,
                    );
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

                if ic.owned {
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
                let rules = format!("{} {}", def.base_copy, def.golden_copy).to_lowercase();
                for &(term, meaning) in GLOSSARY
                    .iter()
                    .filter(|(term, _)| rules.contains(&term.to_lowercase()))
                    .take(2)
                {
                    spawn_sym_text(
                        body,
                        &format!("{term}   ·   {meaning}"),
                        fonts,
                        18.,
                        IVORY_SOFT,
                        false,
                        true,
                    );
                }
            }
        }
        DetailModalContent::BattleCard { side, slot } => {
            let mut view = state.battle.clone();
            let cursor = state.frame_idx + usize::from(state.sequence.is_some());
            if let (Some(q), Some(t)) = (&state.sequence, &mut view) {
                t.frames[cursor] = q.frame.clone();
            }
            if let Some(trace) = &view
                && let Some(rec) = inspect_card_in_battle(
                    &state.run.catalog,
                    trace,
                    cursor,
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
                    && let Some(card) = &trace.frames[cursor].grids[side.idx()][*slot]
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

                let mut totals = [0; 4];
                use crate::grid_combat::ResolvedEventKind::*;
                for e in trace.frames[..=cursor]
                    .iter()
                    .flat_map(|f| &f.events)
                    .filter(|e| e.source.uid == Some(rec.uid))
                {
                    match e.kind {
                        DamageDealt { hp_lost, .. } => totals[0] += hp_lost,
                        ShieldGained { amount } => totals[1] += amount,
                        Healed { effective, .. } => totals[2] += effective,
                        PoisonApplied { effective, .. } => totals[3] += effective,
                        _ => {}
                    }
                }
                for (n, unit) in totals.into_iter().zip([
                    "HP damage",
                    "Shield gained",
                    "HP healed",
                    "Poison applied",
                ]) {
                    if n > 0 {
                        spawn_sym_text(
                            body,
                            &format!("{n} {unit}"),
                            fonts,
                            27.,
                            IVORY,
                            true,
                            false,
                        );
                    }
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
                    spawn_sym_text(b, "This battle", fonts, 13.5, BRASS, true, false);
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
                        for line in rec.effects_through_cursor.iter().rev().take(5) {
                            spawn_sym_text(b, line, fonts, 20., IVORY_SOFT, false, true);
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
            if let Some(frame) = state.picture() {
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
            let Some(frame) = state.picture() else {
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

            if *effect == EffectKind::Shield && state.sequence.is_none() {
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

fn board_prints(body: &mut ChildSpawnerCommands, images: &[Option<Handle<Image>>; 9], w: f32) {
    for row in images.chunks_exact(3) {
        body.spawn(Node {
            width: percent(100.),
            justify_content: JustifyContent::Center,
            column_gap: px(10.),
            ..default()
        })
        .with_children(|r| {
            for image in row {
                let mut cell = r.spawn((
                    Node {
                        width: px(w),
                        height: px(w * CARD_ASPECT_H / CARD_ASPECT_W),
                        border: UiRect::all(px(1.)),
                        ..default()
                    },
                    BorderColor::all(INK_LINE),
                    Pickable::IGNORE,
                ));
                if let Some(h) = image {
                    cell.insert(ImageNode::new(h.clone()));
                }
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
    if state.practice || state.run.status != RunStatus::InProgress {
        spawn_sym_text(
            m,
            if state.practice {
                "Practice complete"
            } else {
                "Replay complete"
            },
            fonts,
            39.,
            BRASS_HI,
            true,
            false,
        );
        spawn_sym_text(
            m,
            &format!(
                "{} HP    vs    {} HP",
                trace.final_vitals[0].hp, trace.final_vitals[1].hp
            ),
            fonts,
            28.,
            IVORY,
            true,
            false,
        );
        spawn_tool_btn(
            m,
            fonts,
            if state.practice {
                "Back to shop"
            } else {
                "Run summary"
            },
            GridButton::ContinueAfterBattle,
            false,
        );
        return;
    }
    let mut next = state.run.clone();
    next.finish_battle_to_next_shop(trace.outcome);
    let hp = &trace.final_vitals;
    spawn_sym_text(m, &verdict.title, fonts, 52., accent, true, false);
    spawn_sym_text(
        m,
        &format!("{} HP    vs    {} HP", hp[0].hp, hp[1].hp),
        fonts,
        32.,
        IVORY,
        true,
        false,
    );
    let lives = format!(
        "{}{}  {}",
        "♥ ".repeat(next.lives as usize),
        "♡ ".repeat(3 - next.lives as usize),
        if next.lives < state.run.lives {
            "−1 life"
        } else {
            ""
        }
    );
    spawn_sym_text(m, &lives, fonts, 27., CRIMSON_LIFE, true, false);
    let action = if next.status != RunStatus::InProgress {
        "Run summary".to_string()
    } else {
        spawn_sym_text(
            m,
            &format!("{} gold next shop", next.gold),
            fonts,
            24.,
            BRASS_HI,
            true,
            false,
        );
        if state.run.round == state.run.final_round {
            format!("Retry Champion · {}/3", next.r8_attempts + 1)
        } else {
            format!("Continue to Round {}", next.round)
        }
    };

    if let Some(h) = verdict.decisive_exchange {
        use crate::grid_combat::ResolvedEventKind::*;
        let frame = &trace.frames[h.frame_index];
        let label = frame
            .events
            .iter()
            .filter_map(|ev| {
                let loss = match ev.kind {
                    DamageDealt { hp_lost, .. } | PoisonTicked { hp_lost, .. } => hp_lost,
                    _ => 0,
                };
                let name = if matches!(ev.kind, PoisonTicked { .. }) {
                    "Poison"
                } else {
                    &state.run.catalog.card(ev.source.card_id.as_deref()?)?.name
                };
                (loss > 0).then(|| (loss, format!("▶  {name}  ·  {loss} HP damage")))
            })
            .max_by_key(|x| x.0)
            .map(|x| x.1)
            .unwrap_or_else(|| format!("▶  Watch reveal {}", h.pair_number));
        spawn_tool_btn(
            m,
            fonts,
            &label,
            GridButton::Highlight(h.frame_index),
            false,
        );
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
            spawn_sym_text(btn, "Review battle", fonts, 23.0, IVORY, true, false);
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
            spawn_sym_text(btn, &action, fonts, 24., BRASS_HI, true, false);
        });
    });
}

fn build_run_end_modal(m: &mut ChildSpawnerCommands, fonts: &CardFonts, state: &GridTableState) {
    let (title, accent) = match state.run.status {
        RunStatus::ChampionVictory => ("★   Champion defeated   ★", SOLAR),
        RunStatus::RunDefeat => ("Out of lives", CRIMSON_LIFE),
        RunStatus::FailedClear if state.run.r8_draws > 1 => ("Draw replay used", VIOLET),
        RunStatus::FailedClear => ("No attempts left", VIOLET),
        RunStatus::InProgress => return,
    };
    spawn_sym_text(m, title, fonts, 41., accent, true, false);
    let mut stats = format!(
        "Round {} / {}    ·    {} lives",
        state.run.round, state.run.final_round, state.run.lives
    );
    if state.run.round == state.run.final_round {
        stats.push_str(&format!(
            "    ·    Attempt {} / {}",
            state.run.r8_attempts, R8_MAX_ATTEMPTS
        ));
    }
    spawn_sym_text(m, &stats, fonts, 24., IVORY, true, false);
    spawn_tool_btn(
        m,
        fonts,
        &format!("Replay seed {}", state.run.seed),
        GridButton::ReplaySeed,
        false,
    );
    if let Some(trace) = &state.run.last_battle {
        let mut totals = std::collections::BTreeMap::new();
        for event in trace.frames.iter().flat_map(|f| &f.events) {
            if event.source.side == Side::You
                && let Some(id) = &event.source.card_id
                && let crate::grid_combat::ResolvedEventKind::DamageDealt { hp_lost, .. } =
                    event.kind
            {
                *totals.entry(id).or_insert(0) += hp_lost;
            }
        }
        if let Some((id, hp)) = totals.into_iter().max_by_key(|(_, hp)| *hp)
            && hp > 0
            && let Some(d) = state.run.catalog.card(id)
        {
            spawn_sym_text(
                m,
                &format!("{} · {hp} HP damage in the final battle", d.name),
                fonts,
                21.,
                BRASS_HI,
                true,
                false,
            );
        }
    }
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
        assert_eq!(
            BATTLE_LEFT_W + BATTLE_CENTER_W + BATTLE_RIGHT_W,
            BATTLE_INNER_W
        );
        assert!((BATTLE_LEFT_W / BATTLE_INNER_W - 0.39).abs() < 0.005);
        assert!((BATTLE_CENTER_W / BATTLE_INNER_W - 0.22).abs() < 0.005);
        assert!((BATTLE_RIGHT_W / BATTLE_INNER_W - 0.39).abs() < 0.005);

        // Aspect ratio matches 240:298
        assert!((BATTLE_CARD_H / BATTLE_CARD_W - 298.0 / 240.0).abs() < 1e-4);

        // Mirrored Enemy grid: TR (slot 2) is closer to center than TL (slot 0)
        assert!(
            battle_grid_slot_center(Side::Enemy, 2).x < battle_grid_slot_center(Side::Enemy, 0).x
        );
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
