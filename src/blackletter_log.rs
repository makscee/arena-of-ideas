//! Modular Blackletter Battle Log Overlay (`.book`, `makscee/games#58`).
//!
//! Disjoint ownership for Wave 3 (`Slice 4` Battle Log polish):
//! - Opens over the board (`You | Reveal | Opponent`), newest-first, bounded strictly by
//!   `reached_frame_idx` so unseen future events NEVER leak
//! - Each row aligns You & Opponent per reveal with card names, repeat/echo tags,
//!   resolved summaries, signed HP/status deltas, remaining HP, and click-to-jump-back
//! - Supports `↑` / `↓` paging and `Esc` / `×` close.

use bevy::prelude::*;

use arena_of_ideas::battle_playback::{format_event, side_name};

use crate::{
    card_ui::CardFonts,
    grid_cards::GridCatalog,
    grid_combat::{BattleFrame, BattleTrace, BeatOrigin, FrameKind, Side},
    grid_tabletop::{
        BRASS, BRASS_DIM, BRASS_HI, CRIMSON_LIFE, DARK_INDIGO_BTN, DARK_INDIGO_PANEL,
        DARK_INDIGO_SUB, EMERALD, GridButton, GridTableState, INK_HAIR, INK_LINE, INK_MUTED, IVORY,
        IVORY_SOFT, PALE_TEXT, POISON_GREEN, SCRIM_BG, SHIELD_BLUE, SOLAR, clear_children,
        spawn_sym_text,
    },
    layout::{DESIGN_H, DESIGN_W},
};

pub(crate) const LOG_ROWS_PER_PAGE: usize = 6;

// ---------------------------------------------------------------------------
// Components
// ---------------------------------------------------------------------------

#[derive(Component)]
pub(crate) struct BattleLogModalRoot;

#[derive(Component)]
pub(crate) struct BattleLogBodyRoot;

// ---------------------------------------------------------------------------
// Data Model (Leak-Free Bounded by `reached_frame_idx`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct BattleLogRowData {
    pub frame_index: usize,
    pub folio_label: String,
    pub is_current: bool,
    pub you: SideLogCell,
    pub opponent: SideLogCell,
}

#[derive(Debug, Clone)]
pub(crate) struct SideLogCell {
    pub title: String,
    pub is_golden: bool,
    pub is_idle: bool,
    pub repeat_badge: Option<&'static str>,
    pub summary: String,
    pub hp_after: i32,
    pub hp_delta: i32,
    pub shield_delta: i32,
    pub poison_delta: i32,
}

/// Builds newest-first Battle Log rows bounded strictly by `0..=reached_frame`.
/// Never reads or exposes any frame after `reached_frame`.
pub(crate) fn build_battle_log_rows(
    catalog: &GridCatalog,
    trace: &BattleTrace,
    current_frame: usize,
    reached_frame: usize,
    is_champion: bool,
) -> Vec<BattleLogRowData> {
    if trace.frames.is_empty() {
        return Vec::new();
    }
    let max_idx = reached_frame.min(trace.frames.len() - 1);
    let mut rows: Vec<BattleLogRowData> = Vec::new();
    let mut last_committed: Option<&BattleFrame> = None;

    for f in &trace.frames[0..=max_idx] {
        let include = match f.kind {
            FrameKind::Start | FrameKind::Commit | FrameKind::FinalPoison => true,
            FrameKind::Preview => f.index == current_frame && f.index == max_idx,
        };
        if !include {
            continue;
        }

        let folio_label = match f.kind {
            FrameKind::Start => "Start".to_string(),
            FrameKind::FinalPoison => "End".to_string(),
            FrameKind::Preview | FrameKind::Commit => format!("{}", f.pair_number.max(1)),
        };

        let you = build_side_cell(catalog, f, last_committed, Side::You, is_champion);
        let opponent = build_side_cell(catalog, f, last_committed, Side::Enemy, is_champion);

        rows.push(BattleLogRowData {
            frame_index: f.index,
            folio_label,
            is_current: f.index == current_frame,
            you,
            opponent,
        });

        if matches!(
            f.kind,
            FrameKind::Start | FrameKind::Commit | FrameKind::FinalPoison
        ) {
            last_committed = Some(f);
        }
    }

    // Newest first!
    rows.reverse();
    rows
}

fn build_side_cell(
    catalog: &GridCatalog,
    frame: &BattleFrame,
    prev: Option<&BattleFrame>,
    side: Side,
    is_champion: bool,
) -> SideLogCell {
    let s = side.idx();
    let v = &frame.vitals[s];
    let (hp_delta, shield_delta, poison_delta) = prev.map_or((0, 0, 0), |pf| {
        let pv = &pf.vitals[s];
        (v.hp - pv.hp, v.shield - pv.shield, v.poison - pv.poison)
    });

    if frame.kind == FrameKind::Start {
        return SideLogCell {
            title: "All cards face down".to_string(),
            is_golden: false,
            is_idle: true,
            repeat_badge: None,
            summary: String::new(),
            hp_after: v.hp,
            hp_delta: 0,
            shield_delta: 0,
            poison_delta: 0,
        };
    }

    if frame.kind == FrameKind::FinalPoison {
        let summary = if hp_delta < 0 {
            format!("Final Poison tick ({hp_delta} HP)")
        } else {
            "No Poison damage".to_string()
        };
        return SideLogCell {
            title: "Final Poison".to_string(),
            is_golden: false,
            is_idle: hp_delta == 0,
            repeat_badge: None,
            summary,
            hp_after: v.hp,
            hp_delta,
            shield_delta,
            poison_delta,
        };
    }

    let repeat_badge = match frame.origin {
        BeatOrigin::Rewind => Some("↻ Re-flip"),
        BeatOrigin::Echo => Some("↻ Echo"),
        _ => None,
    };

    if let Some(actor) = &frame.actors[s] {
        let name = catalog
            .card(&actor.card_id)
            .map_or(actor.card_id.as_str(), |d| d.name.as_str())
            .to_string();
        let is_golden = frame.grids[s][actor.slot]
            .as_ref()
            .is_some_and(|c| c.golden);
        let summary = if frame.kind == FrameKind::Preview {
            if frame.pending_intents[s].is_empty() {
                "Pending reveal...".to_string()
            } else {
                format!("Pending: {}", frame.pending_intents[s].join(" · "))
            }
        } else {
            let lines: Vec<String> = frame
                .events
                .iter()
                .filter(|e| e.source.uid == Some(actor.uid))
                .take(2)
                .map(|e| format_event(catalog, e, is_champion))
                .collect();
            if lines.is_empty() {
                "Resolved".to_string()
            } else {
                lines.join(" · ")
            }
        };
        SideLogCell {
            title: name,
            is_golden,
            is_idle: false,
            repeat_badge,
            summary,
            hp_after: v.hp,
            hp_delta,
            shield_delta,
            poison_delta,
        }
    } else {
        SideLogCell {
            title: "No reveal".to_string(),
            is_golden: false,
            is_idle: true,
            repeat_badge: None,
            summary: String::new(),
            hp_after: v.hp,
            hp_delta,
            shield_delta,
            poison_delta,
        }
    }
}

// ---------------------------------------------------------------------------
// Modal Shell Spawn
// ---------------------------------------------------------------------------

pub(crate) fn spawn_battle_log_modal(root: &mut ChildSpawnerCommands) {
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
        GlobalZIndex(35),
        BattleLogModalRoot,
    ))
    .with_children(|scrim| {
        scrim
            .spawn((
                Node {
                    width: Val::Px(1560.0),
                    height: Val::Px(890.0),
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(18.0)),
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(Val::Px(2.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(DARK_INDIGO_PANEL),
                BorderColor::all(BRASS),
            ))
            .with_children(|book| {
                book.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    BattleLogBodyRoot,
                ));
            });
    });
}

// ---------------------------------------------------------------------------
// Modal Sync
// ---------------------------------------------------------------------------

pub(crate) fn sync_battle_log_modal(
    commands: &mut Commands,
    state: &GridTableState,
    fonts: &CardFonts,
    modal_node: &mut Node,
    body: (Entity, Option<&Children>),
) {
    let open = state.full_log_open && state.battle.is_some();
    modal_node.display = if open { Display::Flex } else { Display::None };
    if !open {
        return;
    }
    let Some(trace) = &state.battle else {
        return;
    };

    clear_children(commands, body.1);
    let rows = build_battle_log_rows(
        &state.run.catalog,
        trace,
        state.frame_idx,
        state.reached_frame_idx,
        state.is_champion_battle,
    );
    let total_rows = rows.len();
    let max_offset = total_rows.saturating_sub(LOG_ROWS_PER_PAGE);
    let offset = state.log_scroll_offset.min(max_offset);
    let visible = &rows[offset..(offset + LOG_ROWS_PER_PAGE).min(total_rows)];
    let opp_header = side_name(Side::Enemy, state.is_champion_battle);

    commands.entity(body.0).with_children(|book| {
        // Header: ✧ Battle Log ✧ + Close button
        book.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(64.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|top| {
            // Left spacer to keep title centered
            top.spawn((
                Node {
                    width: Val::Px(120.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));

            spawn_sym_text(top, "✧   Battle Log   ✧", fonts, 38.0, BRASS_HI, true, false);

            top.spawn((
                Button,
                Node {
                    width: Val::Px(120.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(DARK_INDIGO_BTN),
                BorderColor::all(INK_LINE),
                GridButton::ToggleFullLog,
            ))
            .with_children(|btn| {
                spawn_sym_text(btn, "×  Close", fonts, 16.0, IVORY, true, false);
            });
        });

        // Column Headings: You | Reveal | Opponent
        book.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(46.0),
                align_items: AlignItems::Center,
                border: UiRect::vertical(Val::Px(1.2)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.09, 0.16, 0.55)),
            BorderColor::all(BRASS_DIM),
            Pickable::IGNORE,
        ))
        .with_children(|hd| {
            hd.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: Val::Px(0.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                spawn_sym_text(c, "YOU", fonts, 20.0, IVORY, true, false);
            });

            hd.spawn((
                Node {
                    width: Val::Px(120.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                spawn_sym_text(c, "REVEAL", fonts, 15.0, BRASS, true, false);
            });

            hd.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: Val::Px(0.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                spawn_sym_text(c, &opp_header.to_uppercase(), fonts, 20.0, IVORY, true, false);
            });
        });

        // Rows container (6 rows visible cleanly, newest first)
        book.spawn((
            Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexStart,
                overflow: Overflow::clip(),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|list| {
            for row in visible {
                let row_bg = if row.is_current {
                    Color::srgba(0.18, 0.15, 0.10, 0.72)
                } else {
                    Color::srgba(0.04, 0.05, 0.10, 0.40)
                };
                list.spawn((
                    Button,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(112.0),
                        align_items: AlignItems::Center,
                        border: UiRect::bottom(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(row_bg),
                    BorderColor::all(INK_HAIR),
                    GridButton::JumpToBeat(row.frame_index),
                ))
                .with_children(|r| {
                    spawn_log_side_cell(r, fonts, &row.you);

                    // Center Folio Medallion
                    r.spawn((
                        Node {
                            width: Val::Px(120.0),
                            height: Val::Percent(100.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|folio| {
                        folio
                            .spawn((
                                Node {
                                    min_width: Val::Px(48.0),
                                    height: Val::Px(48.0),
                                    padding: UiRect::horizontal(Val::Px(8.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(Val::Px(if row.is_current { 2.0 } else { 1.2 })),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                },
                                BackgroundColor(if row.is_current {
                                    Color::srgb(0.16, 0.13, 0.11)
                                } else {
                                    DARK_INDIGO_SUB
                                }),
                                BorderColor::all(if row.is_current { BRASS_HI } else { BRASS_DIM }),
                                Pickable::IGNORE,
                            ))
                            .with_children(|badge| {
                                spawn_sym_text(
                                    badge,
                                    &row.folio_label,
                                    fonts,
                                    if row.folio_label == "Start" { 14.5 } else { 20.0 },
                                    if row.is_current { BRASS_HI } else { PALE_TEXT },
                                    true,
                                    false,
                                );
                            });
                    });

                    spawn_log_side_cell(r, fonts, &row.opponent);
                });
            }
        });

        // Footer: ↑ Newer | Hint | ↓ Older
        book.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(56.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(28.0),
                border: UiRect::top(Val::Px(1.2)),
                ..default()
            },
            BorderColor::all(BRASS_DIM),
            Pickable::IGNORE,
        ))
        .with_children(|foot| {
            let can_newer = offset > 0;
            let can_older = offset < max_offset;
            foot.spawn((
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.2)),
                    ..default()
                },
                BackgroundColor(DARK_INDIGO_BTN),
                BorderColor::all(if can_newer { BRASS } else { INK_HAIR }),
                GridButton::LogPageNewer,
            ))
            .with_children(|b| {
                spawn_sym_text(
                    b,
                    "↑  Newer",
                    fonts,
                    16.5,
                    if can_newer { BRASS_HI } else { INK_MUTED },
                    true,
                    false,
                );
            });

            spawn_sym_text(
                foot,
                &format!(
                    "Choose a reveal to return to that moment  ·  Showing {}-{} of {} reached",
                    if total_rows == 0 { 0 } else { offset + 1 },
                    (offset + visible.len()).min(total_rows),
                    total_rows
                ),
                fonts,
                16.0,
                PALE_TEXT,
                false,
                false,
            );

            foot.spawn((
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.2)),
                    ..default()
                },
                BackgroundColor(DARK_INDIGO_BTN),
                BorderColor::all(if can_older { BRASS } else { INK_HAIR }),
                GridButton::LogPageOlder,
            ))
            .with_children(|b| {
                spawn_sym_text(
                    b,
                    "↓  Older",
                    fonts,
                    16.5,
                    if can_older { BRASS_HI } else { INK_MUTED },
                    true,
                    false,
                );
            });
        });
    });
}

fn spawn_log_side_cell(parent: &mut ChildSpawnerCommands, fonts: &CardFonts, cell: &SideLogCell) {
    parent
        .spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                height: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                overflow: Overflow::clip(),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|side| {
            // Left: Card Name + Repeat Badge + Summary + Signed Deltas
            side.spawn((
                Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    overflow: Overflow::clip(),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|rec| {
                // Who row
                rec.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|who| {
                    let title_col = if cell.is_golden {
                        BRASS_HI
                    } else if cell.is_idle {
                        INK_MUTED
                    } else {
                        IVORY
                    };
                    spawn_sym_text(
                        who,
                        &cell.title,
                        fonts,
                        if cell.is_idle { 18.0 } else { 21.0 },
                        title_col,
                        !cell.is_idle,
                        false,
                    );
                    if let Some(badge) = cell.repeat_badge {
                        spawn_sym_text(who, badge, fonts, 14.5, SOLAR, true, false);
                    }
                });

                if !cell.summary.is_empty() {
                    spawn_sym_text(rec, &cell.summary, fonts, 15.0, IVORY_SOFT, false, true);
                }

                // Signed HP/Shield/Poison deltas
                let has_deltas =
                    cell.hp_delta != 0 || cell.shield_delta != 0 || cell.poison_delta != 0;
                if has_deltas {
                    rec.spawn((
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(12.0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|ch| {
                        if cell.hp_delta != 0 {
                            let (txt, col) = if cell.hp_delta > 0 {
                                (format!("♥ +{}", cell.hp_delta), EMERALD)
                            } else {
                                (format!("♥ −{}", cell.hp_delta.abs()), CRIMSON_LIFE)
                            };
                            spawn_sym_text(ch, &txt, fonts, 15.5, col, true, false);
                        }
                        if cell.shield_delta != 0 {
                            let sign = if cell.shield_delta > 0 { "+" } else { "−" };
                            spawn_sym_text(
                                ch,
                                &format!("◈ {sign}{}", cell.shield_delta.abs()),
                                fonts,
                                15.5,
                                SHIELD_BLUE,
                                true,
                                false,
                            );
                        }
                        if cell.poison_delta != 0 {
                            let sign = if cell.poison_delta > 0 { "+" } else { "−" };
                            spawn_sym_text(
                                ch,
                                &format!("◆ {sign}{}", cell.poison_delta.abs()),
                                fonts,
                                15.5,
                                POISON_GREEN,
                                true,
                                false,
                            );
                        }
                    });
                }
            });

            // Right: Remaining HP
            side.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(5.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|rem| {
                spawn_sym_text(rem, "♥", fonts, 19.0, CRIMSON_LIFE, true, false);
                spawn_sym_text(
                    rem,
                    &format!("{}", cell.hp_after),
                    fonts,
                    22.0,
                    IVORY,
                    true,
                    false,
                );
            });
        });
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid_combat::{GridBoardInput, GridSlotInput, simulate};

    #[test]
    fn battle_log_is_newest_first_and_never_leaks_future_frames() {
        let catalog = GridCatalog::starter();
        let mut you: GridBoardInput = Default::default();
        let mut enemy: GridBoardInput = Default::default();
        you[0] = Some(GridSlotInput::base("pyromancer"));
        you[1] = Some(GridSlotInput::base("sun_idol"));
        enemy[0] = Some(GridSlotInput::base("venom_vial"));
        enemy[1] = Some(GridSlotInput::base("vampire"));

        let trace = simulate(&catalog, &you, &enemy);
        assert!(trace.frames.len() >= 4);

        let reached = 2;
        let rows = build_battle_log_rows(&catalog, &trace, reached, reached, false);
        assert!(!rows.is_empty());
        // Strict bound: no row exceeds reached_frame
        assert!(rows.iter().all(|r| r.frame_index <= reached));
        // Newest-first ordering
        for w in rows.windows(2) {
            assert!(w[0].frame_index > w[1].frame_index);
        }
        // Start row is last
        assert_eq!(rows.last().unwrap().folio_label, "Start");
    }
}
