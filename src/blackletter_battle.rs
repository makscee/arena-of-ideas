//! Modular 16:9 Blackletter Battle HUD, Vitals & Modal Shells (`39% | 22% | 39%`, `makscee/games#58`).
//!
//! Disjoint ownership for Wave 2 (`Slice 3` Battle HUD, VitalsView, Choreography & Verdict):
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
    card_display_name, compute_verdict, format_event, inspect_card_in_battle,
    inspect_shield_sources, side_name,
};

use crate::{
    card_ui::CardFonts,
    grid_combat::{
        BattleFrame, BattleOutcome, BattleTrace, BeatOrigin, FrameKind, MAX_HP, ReflectKind, Side,
        slot_name,
    },
    grid_run::{R8_MAX_ATTEMPTS, RunStatus},
    grid_tabletop::{
        BRASS, BRASS_DIM, BRASS_HI, COBALT, CRIMSON, CRIMSON_LIFE, DARK_INDIGO_BTN,
        DARK_INDIGO_PANEL, DARK_INDIGO_SUB, DetailModalContent, EMERALD, EffectKind, GridButton,
        GridTableState, HP_BAR_BG, HP_BAR_FILL, INK_HAIR, INK_LINE, INK_MUTED, IVORY, IVORY_SOFT,
        PALE_TEXT, POISON_GREEN, SCRIM_BG, SHIELD_BLUE, SOLAR, TablePhase, VIOLET, clear_children,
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
pub(crate) const BATTLE_SPOTLIGHT_SCALE: f32 = 1.15;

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
                row_gap: Val::Px(10.0),
                padding: UiRect::top(Val::Px(8.0)),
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
                row_gap: Val::Px(10.0),
                padding: UiRect::top(Val::Px(8.0)),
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

    if is_battle
        && let (Some(trace), Some(frame)) = (&state.battle, active_frame)
    {
        let prev_vitals = if matches!(frame.kind, FrameKind::Commit | FrameKind::FinalPoison) {
            trace.frames[0..state.frame_idx]
                .iter()
                .rev()
                .find(|f| matches!(f.kind, FrameKind::Start | FrameKind::Commit))
                .map(|f| &f.vitals)
        } else {
            None
        };

        // 1. Left (You) & Right (Opponent/Champion) Vitals Headers
        clear_children(commands, you_vitals.1);
        let you_hp_d = prev_vitals.map_or(0, |pv| frame.vitals[0].hp - pv[0].hp);
        commands.entity(you_vitals.0).with_children(|p| {
            build_blackletter_vitals(p, fonts, Side::You, "You", &frame.vitals[0], you_hp_d);
        });

        clear_children(commands, enemy_vitals.1);
        let opp_label = if state.is_champion_battle {
            "Champion"
        } else {
            "Opponent"
        };
        let opp_hp_d = prev_vitals.map_or(0, |pv| frame.vitals[1].hp - pv[1].hp);
        commands.entity(enemy_vitals.0).with_children(|p| {
            build_blackletter_vitals(p, fonts, Side::Enemy, opp_label, &frame.vitals[1], opp_hp_d);
        });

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
            build_detail_modal(body, fonts, state, content);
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

fn build_blackletter_vitals(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    side: Side,
    label: &str,
    vitals: &crate::grid_combat::PlayerVitals,
    hp_delta: i32,
) {
    // Row 1: Side Name | Equally Scaled HP Bar | ♥ HP / MAX_HP
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(46.0),
                align_items: AlignItems::Center,
                column_gap: Val::Px(16.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|hdr| {
            // Side title + brass accent rule
            hdr.spawn((
                Node {
                    width: Val::Px(156.0),
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|title| {
                title.spawn((
                    Text::new(label.to_string()),
                    fonts.font(&fonts.serif_bold, 30.0),
                    TextColor(IVORY),
                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                ));
                if side == Side::You {
                    title.spawn((
                        Node {
                            flex_grow: 1.0,
                            height: Val::Px(1.5),
                            ..default()
                        },
                        BackgroundColor(BRASS_DIM),
                        Pickable::IGNORE,
                    ));
                }
            });

            // Equally scaled HP bar (bound dynamically to grid_combat::MAX_HP)
            let pct = ((vitals.hp.clamp(0, MAX_HP) as f32) / (MAX_HP.max(1) as f32) * 100.0)
                .clamp(0.0, 100.0);
            hdr.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(24.0),
                    padding: UiRect::all(Val::Px(3.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(HP_BAR_BG),
                BorderColor::all(Color::srgb(0.596, 0.514, 0.392)), // #988364
                Pickable::IGNORE,
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        width: Val::Percent(pct),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(HP_BAR_FILL),
                    Pickable::IGNORE,
                ));
            });

            // HP Readout + optional signed delta badge
            hdr.spawn((
                Node {
                    min_width: Val::Px(154.0),
                    justify_content: JustifyContent::FlexEnd,
                    align_items: AlignItems::Baseline,
                    column_gap: Val::Px(6.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|hp| {
                spawn_sym_text(hp, "♥", fonts, 24.0, CRIMSON, true, false);
                spawn_sym_text(
                    hp,
                    &format!("{}", vitals.hp),
                    fonts,
                    29.0,
                    IVORY,
                    true,
                    false,
                );
                spawn_sym_text(
                    hp,
                    &format!("/ {MAX_HP} HP"),
                    fonts,
                    16.5,
                    Color::srgb(0.890, 0.788, 0.733), // #e3c9bb
                    false,
                    false,
                );
                if hp_delta != 0 {
                    let (txt, col) = if hp_delta > 0 {
                        (format!("+{hp_delta}"), EMERALD)
                    } else {
                        (format!("−{}", hp_delta.abs()), CRIMSON_LIFE)
                    };
                    spawn_sym_text(hp, &txt, fonts, 18.0, col, true, false);
                }
            });
        });

    // Row 2: Active-Only Buffs & Debuffs (never renders zero/sample counters)
    let has_buffs = vitals.shield > 0 || vitals.reflect.is_some() || vitals.pending_echoes > 0;
    let has_debuffs = vitals.poison > 0;

    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(42.0),
                align_items: AlignItems::Center,
                column_gap: Val::Px(18.0),
                border: UiRect::top(Val::Px(1.0)),
                padding: UiRect::top(Val::Px(6.0)),
                ..default()
            },
            BorderColor::all(INK_HAIR),
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            if has_buffs {
                row.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|grp| {
                    spawn_sym_text(
                        grp,
                        "BUFFS",
                        fonts,
                        15.0,
                        Color::srgb(0.600, 0.792, 0.769), // #99cac4
                        true,
                        false,
                    );
                    if vitals.shield > 0 {
                        spawn_effect_pill(
                            grp,
                            fonts,
                            side,
                            EffectKind::Shield,
                            &format!("◈ {}", vitals.shield),
                            SHIELD_BLUE,
                        );
                    }
                    if let Some(refl) = vitals.reflect {
                        let lbl = match refl {
                            ReflectKind::Half => "✦ ½",
                            ReflectKind::Full => "✦ Full",
                        };
                        spawn_effect_pill(grp, fonts, side, EffectKind::Reflect, lbl, BRASS_HI);
                    }
                    if vitals.pending_echoes > 0 {
                        spawn_effect_pill(
                            grp,
                            fonts,
                            side,
                            EffectKind::Echo,
                            &format!("↻ {}", vitals.pending_echoes),
                            Color::srgb(0.576, 0.667, 1.0),
                        );
                    }
                });
            }

            if has_buffs && has_debuffs {
                row.spawn((
                    Node {
                        width: Val::Px(1.5),
                        height: Val::Px(22.0),
                        ..default()
                    },
                    BackgroundColor(INK_HAIR),
                    Pickable::IGNORE,
                ));
            }

            if has_debuffs {
                row.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|grp| {
                    spawn_sym_text(
                        grp,
                        "DEBUFFS",
                        fonts,
                        15.0,
                        Color::srgb(0.875, 0.667, 0.655), // #dfaaa7
                        true,
                        false,
                    );
                    spawn_effect_pill(
                        grp,
                        fonts,
                        side,
                        EffectKind::Poison,
                        &format!("◆ {}", vitals.poison),
                        POISON_GREEN,
                    );
                });
            }
        });
}

fn spawn_effect_pill(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    side: Side,
    kind: EffectKind,
    label: &str,
    color: Color,
) {
    parent
        .spawn((
            Button,
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.2)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.07, 0.14, 0.85)),
            BorderColor::all(color.with_alpha(0.55)),
            GridButton::InspectEffect(side, kind),
        ))
        .with_children(|b| {
            spawn_sym_text(b, label, fonts, 18.0, color, true, false);
        });
}

// ---------------------------------------------------------------------------
// Center Spine (Astrolabe Round Dial, Pair Exchange, Transport, Tools)
// ---------------------------------------------------------------------------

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
            width: Val::Px(190.0),
            height: Val::Px(190.0),
            margin: UiRect::top(Val::Px(10.0)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(2.5)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgba(0.06, 0.07, 0.14, 0.94)),
        BorderColor::all(BRASS),
        Pickable::IGNORE,
    ))
    .with_children(|dial| {
        if at_end {
            let (word, accent) = match trace.outcome {
                BattleOutcome::YouWin => ("VICTORY", EMERALD),
                BattleOutcome::EnemyWin => ("DEFEAT", CRIMSON_LIFE),
                BattleOutcome::Draw => ("DRAW", SOLAR),
            };
            spawn_sym_text(dial, word, fonts, 20.0, accent, true, false);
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
            spawn_sym_text(dial, "ROUND", fonts, 20.0, PALE_TEXT, true, false);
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
                "◀",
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
                border: UiRect::all(Val::Px(2.5)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(Color::srgb(0.098, 0.086, 0.133)), // #191622
            BorderColor::all(Color::srgb(0.839, 0.741, 0.537)), // #d6bd89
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
                "▶",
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
        let speed_lbl = if state.speed_fast { "2×" } else { "1×" };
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
    let s_idx = side.idx();
    let base_label = side_name(side, state.is_champion_battle);
    let repeat_tag = match frame.origin {
        BeatOrigin::Rewind => " · ↻ Re-flip",
        BeatOrigin::Echo => " · ↻ Echo",
        _ => "",
    };

    let (title, detail, detail_col) = match frame.kind {
        FrameKind::Start => (
            format!("{MAX_HP} HP"),
            "All cards face down".to_string(),
            PALE_TEXT,
        ),
        FrameKind::FinalPoison => {
            let psn = frame.vitals[s_idx].poison;
            let txt = if psn > 0 {
                format!("End-of-battle Poison ({psn})")
            } else {
                "No Poison remaining".to_string()
            };
            ("Final Poison".to_string(), txt, POISON_GREEN)
        }
        FrameKind::Preview => {
            if let Some(actor) = &frame.actors[s_idx] {
                let name = state
                    .run
                    .catalog
                    .card(&actor.card_id)
                    .map_or(actor.card_id.as_str(), |d| d.name.as_str());
                let intent = if frame.pending_intents[s_idx].is_empty() {
                    "Pending reveal...".to_string()
                } else {
                    format!("Pending: {}", frame.pending_intents[s_idx].join(" · "))
                };
                (name.to_string(), intent, SOLAR)
            } else {
                ("—".to_string(), "No reveal this beat".to_string(), INK_MUTED)
            }
        }
        FrameKind::Commit => {
            if let Some(actor) = &frame.actors[s_idx] {
                let name = state
                    .run
                    .catalog
                    .card(&actor.card_id)
                    .map_or(actor.card_id.as_str(), |d| d.name.as_str());
                let lines: Vec<String> = frame
                    .events
                    .iter()
                    .filter(|e| e.source.uid == Some(actor.uid))
                    .take(2)
                    .map(|e| format_event(&state.run.catalog, e, state.is_champion_battle))
                    .collect();
                let desc = if lines.is_empty() {
                    "Resolved cleanly".to_string()
                } else {
                    lines.join("\n")
                };
                (name.to_string(), desc, IVORY_SOFT)
            } else {
                ("—".to_string(), "No reveal this beat".to_string(), INK_MUTED)
            }
        }
    };

    let header_txt = if frame.actors[s_idx].is_some() && !repeat_tag.is_empty() {
        format!("{base_label}{repeat_tag}")
    } else {
        base_label.to_string()
    };

    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(114.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|blk| {
            spawn_sym_text(blk, &header_txt, fonts, 18.0, PALE_TEXT, true, false);
            spawn_sym_text(blk, &title, fonts, 28.0, IVORY, true, true);
            spawn_sym_text(blk, &detail, fonts, 17.5, detail_col, frame.kind == FrameKind::Preview, true);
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
                padding: UiRect::axes(Val::Px(13.0), Val::Px(6.0)),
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
    state: &GridTableState,
    content: &DetailModalContent,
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
        DetailModalContent::BattleEffect { side, effect } => format!(
            "{} · {}",
            side_name(*side, state.is_champion_battle),
            effect_title(*effect)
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
        spawn_sym_text(top, &heading, fonts, 30.0, BRASS_HI, true, false);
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
                let tags = rec.status_tags.join(" · ");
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
                    "This card is still face-down — hidden identity cannot be inspected.",
                    fonts,
                    18.0,
                    PALE_TEXT,
                    false,
                    true,
                );
            }
        }
        DetailModalContent::BattleEffect { side, effect } => {
            if let Some(trace) = &state.battle
                && let Some(frame) = trace.frames.get(state.frame_idx)
            {
                let v = &frame.vitals[side.idx()];
                let (cur_txt, col, desc) = effect_summary(*effect, v);
                spawn_sym_text(body, &cur_txt, fonts, 24.0, col, true, false);
                spawn_sym_text(body, desc, fonts, 17.0, PALE_TEXT, false, true);

                // For Shield, also render exact Shield source breakdown
                if *effect == EffectKind::Shield {
                    let bd = inspect_shield_sources(&state.run.catalog, frame, *side);
                    if !bd.sources.is_empty() {
                        body.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::all(Val::Px(12.0)),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(5.0),
                                border: UiRect::all(Val::Px(1.2)),
                                ..default()
                            },
                            BackgroundColor(DARK_INDIGO_SUB),
                            BorderColor::all(SHIELD_BLUE.with_alpha(0.45)),
                        ))
                        .with_children(|b| {
                            spawn_sym_text(
                                b,
                                &format!(
                                    "SHIELD SOURCES (gained {}, absorbed {})",
                                    bd.total_gained, bd.total_consumed
                                ),
                                fonts,
                                13.5,
                                SHIELD_BLUE,
                                true,
                                false,
                            );
                            for src in bd.sources.iter().take(5) {
                                spawn_sym_text(b, &src.label, fonts, 16.0, IVORY_SOFT, false, true);
                            }
                        });
                    }
                }

                // Per-reveal history chips strictly through current frame_idx (never leaks future!)
                spawn_sym_text(
                    body,
                    "HISTORY THROUGH CURRENT REVEAL (CLICK TO JUMP):",
                    fonts,
                    13.5,
                    BRASS,
                    true,
                    false,
                );
                body.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(10.0),
                        row_gap: Val::Px(10.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|chips| {
                    for f in trace.frames.iter().take(state.frame_idx + 1) {
                        if !matches!(
                            f.kind,
                            FrameKind::Start | FrameKind::Commit | FrameKind::FinalPoison
                        ) {
                            continue;
                        }
                        let val_txt = effect_short_val(*effect, &f.vitals[side.idx()]);
                        let tag_lbl = if f.kind == FrameKind::Start {
                            "Start".to_string()
                        } else {
                            format!("#{}", f.pair_number)
                        };
                        let is_cur = f.index == state.frame_idx;
                        chips
                            .spawn((
                                Button,
                                Node {
                                    min_width: Val::Px(64.0),
                                    padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    row_gap: Val::Px(2.0),
                                    border: UiRect::all(Val::Px(if is_cur { 1.8 } else { 1.2 })),
                                    ..default()
                                },
                                BackgroundColor(DARK_INDIGO_SUB),
                                BorderColor::all(if is_cur { BRASS_HI } else { INK_LINE }),
                                GridButton::JumpToBeat(f.index),
                            ))
                            .with_children(|c| {
                                spawn_sym_text(c, &tag_lbl, fonts, 12.5, INK_MUTED, false, false);
                                spawn_sym_text(c, &val_txt, fonts, 18.0, col, true, false);
                            });
                    }
                });
            }
        }
    }
}

fn effect_title(kind: EffectKind) -> &'static str {
    match kind {
        EffectKind::Shield => "Shield",
        EffectKind::Poison => "Poison",
        EffectKind::Reflect => "Reflect",
        EffectKind::Echo => "Pending Echoes",
    }
}

fn effect_summary(
    kind: EffectKind,
    v: &crate::grid_combat::PlayerVitals,
) -> (String, Color, &'static str) {
    match kind {
        EffectKind::Shield => (
            format!("◈ {} Shield", v.shield),
            SHIELD_BLUE,
            "Absorbs incoming direct damage before HP is lost.",
        ),
        EffectKind::Poison => (
            format!("◆ {} Poison", v.poison),
            POISON_GREEN,
            "Deals damage directly to HP when Poison ticks.",
        ),
        EffectKind::Reflect => (
            match v.reflect {
                Some(ReflectKind::Full) => "✦ Full Reflect".to_string(),
                Some(ReflectKind::Half) => "✦ Half Reflect (½)".to_string(),
                None => "Reflect Inactive".to_string(),
            },
            BRASS_HI,
            "Reflects incoming large hits back at the attacker.",
        ),
        EffectKind::Echo => (
            format!("↻ {} Pending Echo", v.pending_echoes),
            Color::srgb(0.576, 0.667, 1.0),
            "Repeats the next Reveal at base power.",
        ),
    }
}

fn effect_short_val(kind: EffectKind, v: &crate::grid_combat::PlayerVitals) -> String {
    match kind {
        EffectKind::Shield => format!("{}", v.shield),
        EffectKind::Poison => format!("{}", v.poison),
        EffectKind::Reflect => match v.reflect {
            Some(ReflectKind::Full) => "Full".to_string(),
            Some(ReflectKind::Half) => "½".to_string(),
            None => "0".to_string(),
        },
        EffectKind::Echo => format!("{}", v.pending_echoes),
    }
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
        "Release R / Tab to return to the live battle grid. Shows only your starting cards — never swapped opponent cards or future outcomes.",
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
    spawn_sym_text(m, &verdict.reason_text, fonts, 18.0, IVORY, true, true);
    spawn_sym_text(m, &verdict.score_line, fonts, 16.0, BRASS_HI, true, true);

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
        spawn_sym_text(box_n, &verdict.life_consequence, fonts, 16.0, IVORY, true, true);
        spawn_sym_text(box_n, &verdict.next_action_detail, fonts, 15.0, PALE_TEXT, false, true);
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
            spawn_sym_text(box_n, &ex.summary, fonts, 15.5, IVORY_SOFT, false, true);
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
