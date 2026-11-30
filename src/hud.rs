//! Bevy UI overlay in the 1920×1080 design space: left Team Flank, right-gutter Beat Log
//! and lives, empty-socket labels, the result banner and the bottom control dock.

use bevy::{camera::RenderTarget, prelude::*};

use crate::{
    battle::{Outcome, Side},
    board::{Board, BoardAction, BoardCard, MAX_LIVES, Phase, TableCamera, lane_occupancy},
    card_ui::{CardFaceCamera, CardFonts, card_target},
    layout::{
        self, DESIGN_H, DESIGN_W, ENEMY_ROW_Y, GUTTER, LANE_W, LANES, MID_Y, YOU_ROW_Y, lane_x,
    },
    presets::{PRESETS, PresetKind},
};

const PARCHMENT: Color = Color::srgb(0.93, 0.89, 0.80);
const BRASS: Color = Color::srgb(0.80, 0.67, 0.42);
const BRASS_DIM: Color = Color::srgba(0.80, 0.67, 0.42, 0.45);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.62);
const FAINT: Color = Color::srgba(0.86, 0.80, 0.69, 0.32);
const EMBER: Color = Color::srgb(0.93, 0.48, 0.20);
const LIFE_RED: Color = Color::srgb(0.86, 0.22, 0.20);
const PANEL: Color = Color::srgba(0.075, 0.058, 0.045, 0.92);
const GOLD_BTN: Color = Color::srgb(0.80, 0.62, 0.27);

#[derive(Component)]
pub struct Stage;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum DockButton {
    Fight,
    Pause,
    Step,
    Speed,
    Reset,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct PresetButton(pub usize);

/// Entities the HUD rewrites as the board changes.
#[derive(Resource)]
pub struct HudRefs {
    log_round: Entity,
    log_lane: Entity,
    log_title: Entity,
    log_detail: Entity,
    log_history: Entity,
    lives: [(Entity, Entity); 2],
    socket_labels: [[Entity; LANES]; 2],
    result: Entity,
    result_title: Entity,
    result_sub: Entity,
    dock_labels: Vec<(DockButton, Entity, Entity)>,
    preset_labels: Vec<(usize, Entity, Entity, Entity)>,
    hint: Entity,
}

fn abs_node(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(width),
        height: Val::Px(height),
        ..default()
    }
}

fn text(s: impl Into<String>, font: TextFont, color: Color) -> impl Bundle {
    (Text::new(s), font, TextColor(color))
}


/// A small-caps style header with a brass rule running toward the board.
fn gutter_header(parent: &mut ChildSpawnerCommands, fonts: &CardFonts, label: &str, top: f32, right_side: bool) {
    let (left, dir) = if right_side {
        (DESIGN_W - GUTTER + 26.0, FlexDirection::RowReverse)
    } else {
        (30.0, FlexDirection::Row)
    };
    parent
        .spawn(Node {
            flex_direction: dir,
            align_items: AlignItems::Center,
            column_gap: Val::Px(12.0),
            ..abs_node(left, top, GUTTER - 56.0, 22.0)
        })
        .with_children(|row| {
            row.spawn(text(label, fonts.font(&fonts.serif_bold, 13.0), MUTED));
            row.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(1.0),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
            ));
        });
}

pub fn setup_hud(mut commands: Commands, fonts: Res<CardFonts>) {
    let fonts = fonts.clone();
    let mut socket_labels = [[Entity::PLACEHOLDER; LANES]; 2];
    let mut lives = [(Entity::PLACEHOLDER, Entity::PLACEHOLDER); 2];
    let mut dock_labels = Vec::new();
    let mut preset_labels = Vec::new();
    let (mut log_round, mut log_lane, mut log_title, mut log_detail, mut log_history) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );
    let (mut result, mut result_title, mut result_sub, mut hint) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );

    commands
        .spawn((Stage, abs_node(0.0, 0.0, DESIGN_W, DESIGN_H)))
        .with_children(|stage| {
            // Left Team Flank headers; the banners under them live in `aura_ui`.
            for (label, top) in [
                ("ENEMY · TEAM AURAS", ENEMY_ROW_Y - 157.0),
                ("YOU · TEAM AURAS", YOU_ROW_Y - 157.0),
            ] {
                gutter_header(stage, &fonts, label, top, false);
            }

            // Right gutter: lives per side.
            for (side, label, top) in [
                (Side::Enemy, "ENEMY", ENEMY_ROW_Y - 157.0),
                (Side::You, "YOU", YOU_ROW_Y - 157.0),
            ] {
                gutter_header(stage, &fonts, label, top, true);
                stage
                    .spawn(Node {
                        flex_direction: FlexDirection::RowReverse,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..abs_node(DESIGN_W - GUTTER + 26.0, top + 30.0, GUTTER - 56.0, 26.0)
                    })
                    .with_children(|row| {
                        let gems = row.spawn(text("", fonts.font(&fonts.symbols, 15.0), LIFE_RED)).id();
                        let count = row.spawn(text("", fonts.font(&fonts.serif_regular, 15.0), MUTED)).id();
                        lives[if side == Side::You { 0 } else { 1 }] = (count, gems);
                    });
            }

            // Right gutter: Battle Beat Log, centred on the midline.
            stage
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        overflow: Overflow::clip(),
                        ..abs_node(DESIGN_W - GUTTER + 18.0, MID_Y - 142.0, 262.0, 222.0)
                    },
                    BackgroundColor(PANEL),
                    BorderColor::all(BRASS_DIM),
                    BoxShadow::new(
                        Color::srgba(0.0, 0.0, 0.0, 0.55),
                        Val::Px(0.0),
                        Val::Px(6.0),
                        Val::Px(0.0),
                        Val::Px(18.0),
                    ),
                ))
                .with_children(|log| {
                    log.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    })
                    .with_children(|row| {
                        log_round = row.spawn(text("BEAT LOG", fonts.font(&fonts.serif_bold, 12.0), BRASS)).id();
                        log_lane = row.spawn(text("", fonts.font(&fonts.serif_bold, 12.0), MUTED)).id();
                    });
                    log.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(3.0),
                            padding: UiRect::new(Val::Px(12.0), Val::Px(8.0), Val::Px(8.0), Val::Px(8.0)),
                            border: UiRect::left(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 0.92, 0.75, 0.05)),
                        BorderColor::all(BRASS),
                    ))
                    .with_children(|entry| {
                        log_title = entry
                            .spawn(text("", fonts.font(&fonts.serif_bold, 16.0), PARCHMENT))
                            .id();
                        log_detail = entry
                            .spawn((
                                text("", fonts.font(&fonts.serif_regular, 14.0), EMBER),
                                TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                            ))
                            .id();
                    });
                    log_history = log
                        .spawn((
                            text("", fonts.font(&fonts.serif_regular, 13.0), MUTED),
                            TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                        ))
                        .id();
                });

            // Right gutter (below YOU lives): quick playtest encounter presets.
            stage
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..abs_node(
                            DESIGN_W - GUTTER + 18.0,
                            YOU_ROW_Y - 157.0 + 78.0,
                            262.0,
                            238.0,
                        )
                    },
                    BackgroundColor(PANEL),
                    BorderColor::all(BRASS_DIM),
                    BoxShadow::new(
                        Color::srgba(0.0, 0.0, 0.0, 0.55),
                        Val::Px(0.0),
                        Val::Px(6.0),
                        Val::Px(0.0),
                        Val::Px(18.0),
                    ),
                ))
                .with_children(|panel| {
                    panel
                        .spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            margin: UiRect::bottom(Val::Px(2.0)),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(text(
                                "ENCOUNTER PRESETS",
                                fonts.font(&fonts.serif_bold, 12.0),
                                BRASS,
                            ));
                            row.spawn(text("1–4", fonts.font(&fonts.serif_bold, 11.0), MUTED));
                        });
                    for (idx, preset) in PRESETS.iter().enumerate() {
                        let (mut key_e, mut name_e, mut sub_e) = (
                            Entity::PLACEHOLDER,
                            Entity::PLACEHOLDER,
                            Entity::PLACEHOLDER,
                        );
                        panel
                            .spawn((
                                Button,
                                PresetButton(idx),
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(9.0),
                                    padding: UiRect::axes(Val::Px(9.0), Val::Px(6.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::NONE),
                                BorderColor::all(BRASS_DIM),
                            ))
                            .with_children(|btn| {
                                btn.spawn((
                                    Node {
                                        width: Val::Px(20.0),
                                        height: Val::Px(20.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(3.0)),
                                        ..default()
                                    },
                                    BorderColor::all(BRASS_DIM),
                                ))
                                .with_children(|k| {
                                    key_e = k
                                        .spawn(text(
                                            format!("{}", idx + 1),
                                            fonts.font(&fonts.serif_bold, 11.0),
                                            BRASS,
                                        ))
                                        .id();
                                });
                                btn.spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(1.0),
                                    ..default()
                                })
                                .with_children(|col| {
                                    name_e = col
                                        .spawn(text(
                                            preset.name,
                                            fonts.font(&fonts.serif_bold, 13.5),
                                            PARCHMENT,
                                        ))
                                        .id();
                                    sub_e = col
                                        .spawn(text(
                                            preset.subtitle,
                                            fonts.font(&fonts.serif_regular, 11.0),
                                            MUTED,
                                        ))
                                        .id();
                                });
                            });
                        preset_labels.push((idx, key_e, name_e, sub_e));
                    }
                });

            // Empty-socket labels on every lane.
            for (row, y) in [(1, ENEMY_ROW_Y), (0, YOU_ROW_Y)] {
                for (lane, label) in socket_labels[row].iter_mut().enumerate() {
                    *label = stage
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(8.0),
                            ..abs_node(lane_x(lane) - LANE_W * 0.5, y - 40.0, LANE_W, 80.0)
                        })
                        .with_children(|l| {
                            l.spawn(text("◇", fonts.font(&fonts.symbols, 18.0), BRASS_DIM));
                            l.spawn(text(
                                format!("LANE {} · EMPTY", lane + 1),
                                fonts.font(&fonts.serif_bold, 12.0),
                                FAINT,
                            ));
                        })
                        .id();
                }
            }

            // Result banner across the middle band.
            result = stage
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(4.0),
                        border: UiRect::vertical(Val::Px(1.0)),
                        ..abs_node(GUTTER + 230.0, MID_Y - 54.0, DESIGN_W - 2.0 * GUTTER - 460.0, 108.0)
                    },
                    BackgroundColor(Color::srgba(0.06, 0.045, 0.035, 0.9)),
                    BorderColor::all(BRASS_DIM),
                    Visibility::Hidden,
                ))
                .with_children(|b| {
                    result_title = b.spawn(text("", fonts.font(&fonts.serif_bold, 46.0), BRASS)).id();
                    result_sub = b.spawn(text("", fonts.font(&fonts.serif_regular, 15.0), MUTED)).id();
                })
                .id();

            // Bottom control dock.
            stage
                .spawn(Node {
                    justify_content: JustifyContent::Center,
                    ..abs_node(0.0, DESIGN_H - 70.0, DESIGN_W, 52.0)
                })
                .with_children(|bar| {
                    bar.spawn((
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(8.0),
                            padding: UiRect::all(Val::Px(6.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(7.0)),
                            ..default()
                        },
                        BackgroundColor(PANEL),
                        BorderColor::all(BRASS_DIM),
                        BoxShadow::new(
                            Color::srgba(0.0, 0.0, 0.0, 0.5),
                            Val::Px(0.0),
                            Val::Px(4.0),
                            Val::Px(0.0),
                            Val::Px(14.0),
                        ),
                    ))
                    .with_children(|dock| {
                        for (button, glyph, label) in [
                            (DockButton::Fight, "▶", "Fight"),
                            (DockButton::Pause, "❚❚", "Pause"),
                            (DockButton::Step, "▶❚", "Step"),
                            (DockButton::Speed, "", "1× Speed"),
                            (DockButton::Reset, "↺", "Reset"),
                        ] {
                            let mut glyph_e = Entity::PLACEHOLDER;
                            let mut label_e = Entity::PLACEHOLDER;
                            dock.spawn((
                                Button,
                                button,
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(7.0),
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::NONE),
                                BorderColor::all(BRASS_DIM),
                            ))
                            .with_children(|b| {
                                glyph_e = b.spawn(text(glyph, fonts.font(&fonts.symbols, 11.0), PARCHMENT)).id();
                                label_e = b.spawn(text(label, fonts.font(&fonts.serif_bold, 15.0), PARCHMENT)).id();
                            });
                            dock_labels.push((button, glyph_e, label_e));
                        }
                        dock.spawn((
                            Node {
                                width: Val::Px(1.0),
                                height: Val::Px(22.0),
                                margin: UiRect::horizontal(Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(BRASS_DIM),
                        ));
                        hint = dock
                            .spawn((
                                Node {
                                    width: Val::Px(300.0),
                                    padding: UiRect::right(Val::Px(8.0)),
                                    ..default()
                                },
                                children![text("", fonts.font(&fonts.serif_regular, 14.0), MUTED)],
                            ))
                            .id();
                    });
                });
        });

    commands.insert_resource(HudRefs {
        log_round,
        log_lane,
        log_title,
        log_detail,
        log_history,
        lives,
        socket_labels,
        result,
        result_title,
        result_sub,
        dock_labels,
        preset_labels,
        hint,
    });
}

/// Fits the design space to the window: camera FOV, `UiScale`, the centred stage,
/// and the card-face cameras' compensating scale factor.
pub fn fit_stage(
    windows: Query<&Window>,
    mut ui_scale: ResMut<UiScale>,
    mut projection: Query<&mut Projection, With<TableCamera>>,
    mut stage: Query<&mut Node, With<Stage>>,
    mut face_targets: Query<&mut RenderTarget, With<CardFaceCamera>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let win = Vec2::new(window.width(), window.height());
    let k = layout::fit_scale(win);
    if let Ok(mut proj) = projection.single_mut()
        && let Projection::Perspective(p) = proj.as_mut() {
            let fov = layout::fit_fov(win);
            if (p.fov - fov).abs() > 1e-5 {
                p.fov = fov;
            }
        }
    if (ui_scale.0 - k).abs() > 1e-5 {
        ui_scale.0 = k;
    }
    // Every face, including a summon's spawned mid-fight, renders at the stage's scale.
    for mut target in &mut face_targets {
        if let RenderTarget::Image(img) = target.as_ref()
            && (img.scale_factor - 1.0 / k).abs() > 1e-5
        {
            let handle = img.handle.clone();
            *target = card_target(handle, k);
        }
    }
    if let Ok(mut node) = stage.single_mut() {
        let left = Val::Px((win.x / k - DESIGN_W) * 0.5);
        let top = Val::Px((win.y / k - DESIGN_H) * 0.5);
        if node.left != left || node.top != top {
            node.left = left;
            node.top = top;
        }
    }
}

pub fn dock_buttons(
    board: Res<Board>,
    buttons: Query<(&Interaction, &DockButton), Changed<Interaction>>,
    presets: Query<(&Interaction, &PresetButton), Changed<Interaction>>,
    mut actions: MessageWriter<BoardAction>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed || !button_enabled(&board, *button) {
            continue;
        }
        actions.write(match button {
            DockButton::Fight => BoardAction::Fight,
            DockButton::Pause => BoardAction::TogglePause,
            DockButton::Step => BoardAction::Step,
            DockButton::Speed => BoardAction::ToggleSpeed,
            DockButton::Reset => BoardAction::Reset,
        });
    }
    for (interaction, preset) in &presets {
        if *interaction == Interaction::Pressed {
            actions.write(BoardAction::LoadPreset(preset.0));
        }
    }
}

fn button_enabled(board: &Board, button: DockButton) -> bool {
    match button {
        DockButton::Fight => board.phase == Phase::Prep,
        DockButton::Pause | DockButton::Step => board.phase == Phase::Battle,
        DockButton::Speed => true,
        DockButton::Reset => board.phase != Phase::Prep,
    }
}

/// The dock's one gold button: what Space does next.
fn primary_button(board: &Board) -> DockButton {
    match board.phase {
        Phase::Prep => DockButton::Fight,
        Phase::Battle => DockButton::Pause,
        Phase::Done(_) => DockButton::Reset,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_hud(
    board: Res<Board>,
    refs: Res<HudRefs>,
    cards: Query<(Entity, &BoardCard)>,
    interactions: Query<(&Interaction, &DockButton)>,
    preset_interactions: Query<(&Interaction, &PresetButton)>,
    mut texts: Query<&mut Text>,
    mut colors: Query<&mut TextColor>,
    mut visibility: Query<&mut Visibility>,
    mut backgrounds: Query<(&mut BackgroundColor, &mut BorderColor, &DockButton)>,
    mut preset_bgs: Query<
        (&mut BackgroundColor, &mut BorderColor, &PresetButton),
        Without<DockButton>,
    >,
    children: Query<&Children>,
) {
    let mut set_text = |e: Entity, s: &str| {
        if let Ok(mut t) = texts.get_mut(e)
            && t.0 != s {
                t.0 = s.to_string();
            }
    };

    // Lives
    for (i, (count, gems)) in refs.lives.iter().enumerate() {
        let n = board.lives[i];
        set_text(*count, &format!("{n} / {MAX_LIVES} Lives"));
        let g: String = (0..MAX_LIVES).map(|j| if j < n { '◆' } else { '◇' }).collect();
        set_text(*gems, &g);
    }

    // Beat Log: the beat that just landed, then the three before it.
    let round = if board.table.round == 0 {
        "START OF BATTLE".to_string()
    } else {
        format!("ROUND {}", board.table.round)
    };
    let (title, detail, hurt) = match (board.phase, board.log.last()) {
        (Phase::Prep, _) => {
            let preset = &PRESETS[board.preset];
            set_text(refs.log_round, "BEAT LOG");
            set_text(
                refs.log_lane,
                if preset.kind == PresetKind::Standard {
                    ""
                } else {
                    preset.name
                },
            );
            let title = if preset.kind == PresetKind::Standard {
                "Set your lanes".to_string()
            } else {
                format!("Preset · {}", preset.name)
            };
            (title, preset.prep_note.to_string(), false)
        }
        (_, None) => {
            set_text(refs.log_round, &round);
            set_text(refs.log_lane, "");
            ("The teams take the table".to_string(), String::new(), false)
        }
        (_, Some(last)) => {
            set_text(refs.log_round, &round);
            set_text(refs.log_lane, &last.kicker);
            (last.title.clone(), last.detail.join("\n"), last.hurt)
        }
    };
    set_text(refs.log_title, &title);
    set_text(refs.log_detail, &detail);
    let history: Vec<&str> = board
        .log
        .iter()
        .rev()
        .skip(1)
        .take(3)
        .map(|l| l.summary.as_str())
        .collect();
    set_text(refs.log_history, &history.join("\n"));
    let detail_ink = if hurt { EMBER } else { MUTED };
    if let Ok(mut c) = colors.get_mut(refs.log_detail)
        && c.0 != detail_ink
    {
        c.0 = detail_ink;
    }

    // Empty sockets
    let occ = lane_occupancy(&board, &cards);
    for (row, labels) in refs.socket_labels.iter().enumerate() {
        for (lane, e) in labels.iter().enumerate() {
            let drop_here = row == 0 && board.drop_lane == Some(lane);
            let show = !occ[row][lane] && !drop_here && board.inspected.is_none();
            if let Ok(mut v) = visibility.get_mut(*e) {
                let want = if show { Visibility::Inherited } else { Visibility::Hidden };
                if *v != want {
                    *v = want;
                }
            }
        }
    }

    // Result banner
    if let Ok(mut v) = visibility.get_mut(refs.result) {
        let want = if matches!(board.phase, Phase::Done(_)) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
    if let Phase::Done(outcome) = board.phase {
        let (title, color, sub) = match outcome {
            Outcome::Victory => ("VICTORY", BRASS, "The enemy loses a life · your team returns intact"),
            Outcome::Defeat => ("DEFEAT", LIFE_RED, "You lose a life · your team returns intact"),
            Outcome::Draw => ("DRAW", MUTED, "No one loses a life · your team returns intact"),
        };
        set_text(refs.result_title, title);
        let run_over = board.lives.contains(&0);
        let sub = if run_over {
            "Run over · Reset starts a new run".to_string()
        } else {
            format!("{sub} · Reset to return to prep")
        };
        set_text(refs.result_sub, &sub);
        if let Ok(mut c) = colors.get_mut(refs.result_title) {
            c.0 = color;
        }
    }

    // Dock
    let primary = primary_button(&board);
    for (button, glyph, label) in &refs.dock_labels {
        let enabled = button_enabled(&board, *button);
        let is_primary = *button == primary;
        match button {
            DockButton::Pause => {
                let paused = board.phase == Phase::Battle && !board.playing;
                set_text(*glyph, if paused { "▶" } else { "❚❚" });
                set_text(*label, if paused { "Play" } else { "Pause" });
            }
            DockButton::Speed => {
                set_text(*label, if board.speed > 1.5 { "2× Speed" } else { "1× Speed" });
            }
            _ => {}
        }
        let ink = if is_primary {
            Color::srgb(0.13, 0.09, 0.04)
        } else if enabled {
            PARCHMENT
        } else {
            Color::srgba(0.93, 0.89, 0.80, 0.3)
        };
        for e in [*glyph, *label] {
            if let Ok(mut c) = colors.get_mut(e)
                && c.0 != ink {
                    c.0 = ink;
                }
        }
    }
    for (mut bg, mut border, button) in &mut backgrounds {
        let hovered = interactions
            .iter()
            .any(|(i, b)| b == button && *i != Interaction::None);
        let enabled = button_enabled(&board, *button);
        let want_bg = if *button == primary {
            if hovered { Color::srgb(0.88, 0.70, 0.33) } else { GOLD_BTN }
        } else if hovered && enabled {
            Color::srgba(1.0, 0.9, 0.7, 0.08)
        } else {
            Color::NONE
        };
        if bg.0 != want_bg {
            bg.0 = want_bg;
        }
        let want_border = BorderColor::all(if *button == primary { BRASS } else { BRASS_DIM });
        if *border != want_border {
            *border = want_border;
        }
    }

    // Encounter presets panel
    for &(idx, key_e, name_e, sub_e) in &refs.preset_labels {
        let active = idx == board.preset;
        let name_ink = if active { BRASS } else { PARCHMENT };
        let key_ink = if active { PARCHMENT } else { BRASS };
        let sub_ink = if active { PARCHMENT.with_alpha(0.78) } else { MUTED };
        for (e, ink) in [(key_e, key_ink), (name_e, name_ink), (sub_e, sub_ink)] {
            if let Ok(mut c) = colors.get_mut(e)
                && c.0 != ink
            {
                c.0 = ink;
            }
        }
    }
    for (mut bg, mut border, preset) in &mut preset_bgs {
        let active = preset.0 == board.preset;
        let hovered = preset_interactions
            .iter()
            .any(|(i, p)| p.0 == preset.0 && *i != Interaction::None);
        let want_bg = if active {
            Color::srgba(0.80, 0.62, 0.27, 0.22)
        } else if hovered {
            Color::srgba(1.0, 0.9, 0.7, 0.09)
        } else {
            Color::srgba(0.0, 0.0, 0.0, 0.18)
        };
        if bg.0 != want_bg {
            bg.0 = want_bg;
        }
        let want_border = BorderColor::all(if active || hovered { BRASS } else { BRASS_DIM });
        if *border != want_border {
            *border = want_border;
        }
    }

    // Dock hint (a flashed warning wins over the phase hint)
    let phase_hint = match board.phase {
        Phase::Prep => "Drag cards into your lanes · Space to fight",
        Phase::Battle => "Space pauses · → steps one beat",
        Phase::Done(_) => "R or Reset returns to prep",
    };
    let hint = board.hint.as_ref().map_or(phase_hint, |(h, _)| h.as_str());
    if let Some(&child) = children.get(refs.hint).ok().and_then(|c| c.first()) {
        set_text(child, hint);
        let c = if board.hint.is_some() { EMBER } else { MUTED };
        if let Ok(mut col) = colors.get_mut(child)
            && col.0 != c {
                col.0 = c;
            }
    }
}
