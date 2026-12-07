//! Parchment Map Overlay (`src/outworld_ui/map_overlay.rs`) — Wave 2 Slice 4 seam.
//!
//! Renders the archival parchment 10-depth route chart (`3★ → 12★`) unfolding over the walnut
//! tabletop while the top HUD and bottom 10-slot Hand + 3-slot Aura Belt stay visible.

use bevy::prelude::*;

use crate::{
    card_ui::CardFonts,
    outworld::{MAX_DEPTH, NodeKind, depth_tier_budget},
    outworld_ui::{
        ARCHIVAL_BORDER, ARCHIVAL_INK, ARCHIVAL_PARCHMENT, BRASS, BRASS_DIM, COBALT_ACCENT,
        CRIMSON_ACCENT, EMERALD_ACCENT, LEGENDARY_ORANGE, OutworldSession, OutworldUiButton,
        PANEL_BG, PARCHMENT_TEXT, VIOLET_ACCENT, text_node,
    },
};

pub fn build_map_overlay_body(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
) {
    let map = session
        .state
        .expedition
        .as_ref()
        .map(|e| &e.map)
        .unwrap_or(&session.state.preview_map);
    let reachable = session
        .state
        .expedition
        .as_ref()
        .map(|e| e.reachable_nodes())
        .unwrap_or_default();
    let current_node = session.state.expedition.as_ref().and_then(|e| e.current_node);

    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(36.0), Val::Px(18.0)),
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(22.0),
            align_items: AlignItems::Stretch,
            ..default()
        })
        .with_children(|wrap| {
            // Left archival parchment 10-depth chart (1380px).
            wrap.spawn((
                Node {
                    width: Val::Px(1380.0),
                    height: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(20.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.5)),
                    ..default()
                },
                BackgroundColor(ARCHIVAL_PARCHMENT),
                BorderColor::all(ARCHIVAL_BORDER),
            ))
            .with_children(|parch| {
                parch.spawn(text_node(
                    format!(
                        "ARCHIVAL ROUTE CHART · {} · 10 DEPTHS (3★ → 12★) · EXITS AT D3 / D6 / D9",
                        map.route_name.to_uppercase()
                    ),
                    fonts.font(&fonts.serif_bold, 17.0),
                    ARCHIVAL_INK,
                ));

                // 10 columns left → right (Depth 1 → Depth 10 Champion).
                parch
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(660.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|cols| {
                        for depth in 1..=MAX_DEPTH {
                            let nodes = map.nodes_at_depth(depth);
                            cols.spawn(Node {
                                width: Val::Px(126.0),
                                height: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                padding: UiRect::vertical(Val::Px(10.0)),
                                ..default()
                            })
                            .with_children(|col| {
                                col.spawn(text_node(
                                    format!("D{depth} · {}★", depth_tier_budget(depth)),
                                    fonts.font(&fonts.serif_bold, 14.0),
                                    ARCHIVAL_INK,
                                ));

                                col.spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(22.0),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                })
                                .with_children(|stack| {
                                    for node in nodes {
                                        let is_reach = reachable.contains(&node.id);
                                        let is_cur = current_node == Some(node.id);
                                        let is_sel = session.selected_map_node == Some(node.id);

                                        let (bg, fg, tag) = match &node.kind {
                                            NodeKind::Skirmish { color, .. } => (
                                                Color::srgb(0.82, 0.75, 0.61),
                                                ARCHIVAL_INK,
                                                format!("Skirmish\n{}", color.id()),
                                            ),
                                            NodeKind::Elite { .. } => (
                                                Color::srgb(0.32, 0.16, 0.14),
                                                PARCHMENT_TEXT,
                                                "ELITE\n+Aura +2★".to_string(),
                                            ),
                                            NodeKind::Shadow { .. } => (
                                                Color::srgb(0.18, 0.14, 0.24),
                                                PARCHMENT_TEXT,
                                                "SHADOW ?\nHidden".to_string(),
                                            ),
                                            NodeKind::Shrine { heal_hp } => (
                                                Color::srgb(0.15, 0.34, 0.22),
                                                PARCHMENT_TEXT,
                                                format!("Shrine\n+{heal_hp} HP"),
                                            ),
                                            NodeKind::Exit => (
                                                Color::srgb(0.76, 0.60, 0.26),
                                                ARCHIVAL_INK,
                                                "EXIT GATE\nBank All".to_string(),
                                            ),
                                            NodeKind::Champion { .. } => (
                                                Color::srgb(0.45, 0.18, 0.10),
                                                PARCHMENT_TEXT,
                                                "CHAMPION\nDepth 10".to_string(),
                                            ),
                                        };

                                        let border = if is_sel {
                                            LEGENDARY_ORANGE
                                        } else if is_cur {
                                            EMERALD_ACCENT
                                        } else if is_reach {
                                            CRIMSON_ACCENT
                                        } else if node.visited {
                                            COBALT_ACCENT
                                        } else {
                                            ARCHIVAL_BORDER
                                        };

                                        let mut btn = stack.spawn((
                                            Button,
                                            OutworldUiButton::SelectMapNode(node.id),
                                            Node {
                                                width: Val::Px(118.0),
                                                height: Val::Px(82.0),
                                                padding: UiRect::all(Val::Px(6.0)),
                                                flex_direction: FlexDirection::Column,
                                                align_items: AlignItems::Center,
                                                justify_content: JustifyContent::Center,
                                                border: UiRect::all(Val::Px(
                                                    if is_sel || is_reach || is_cur { 3.0 } else { 1.5 },
                                                )),
                                                ..default()
                                            },
                                            BackgroundColor(bg),
                                            BorderColor::all(border),
                                        ));
                                        btn.with_children(|nbox| {
                                            for line in tag.lines() {
                                                nbox.spawn(text_node(
                                                    line,
                                                    fonts.font(&fonts.serif_bold, 12.0),
                                                    fg,
                                                ));
                                            }
                                            if node.visited {
                                                nbox.spawn(text_node(
                                                    "CLEARED",
                                                    fonts.font(&fonts.serif_bold, 10.0),
                                                    EMERALD_ACCENT,
                                                ));
                                            } else if is_reach {
                                                nbox.spawn(text_node(
                                                    "REACHABLE",
                                                    fonts.font(&fonts.serif_bold, 10.0),
                                                    LEGENDARY_ORANGE,
                                                ));
                                            }
                                        });
                                    }
                                });

                                col.spawn(text_node(
                                    if matches!(depth, 3 | 6 | 9) {
                                        "Exit available"
                                    } else if depth == 10 {
                                        "Final Boss"
                                    } else {
                                        "·"
                                    },
                                    fonts.font(&fonts.serif_regular, 11.0),
                                    ARCHIVAL_BORDER,
                                ));
                            });
                        }
                    });
            });

            // Right Scout Panel (440px): shows details of the selected map node.
            wrap.spawn((
                Node {
                    width: Val::Px(440.0),
                    height: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(18.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS),
            ))
            .with_children(|scout| {
                scout.spawn(text_node(
                    "NODE SCOUT REPORT",
                    fonts.font(&fonts.serif_bold, 15.0),
                    BRASS,
                ));

                if let Some(node) = session.selected_map_node.and_then(|id| map.node(id)) {
                    scout.spawn(text_node(
                        format!(
                            "Depth {} · {} ({}★ budget)",
                            node.depth,
                            node.kind.short_label(),
                            depth_tier_budget(node.depth)
                        ),
                        fonts.font(&fonts.serif_bold, 20.0),
                        PARCHMENT_TEXT,
                    ));
                    match &node.kind {
                        NodeKind::Skirmish { encounter, .. }
                        | NodeKind::Elite { encounter, .. }
                        | NodeKind::Champion { encounter, .. } => {
                            scout.spawn(text_node(
                                encounter.name.clone(),
                                fonts.font(&fonts.serif_bold, 17.0),
                                BRASS,
                            ));
                            scout.spawn(text_node(
                                encounter.subtitle.clone(),
                                fonts.font(&fonts.serif_regular, 13.0),
                                PARCHMENT_TEXT,
                            ));
                            for (l, stack) in encounter.lanes.iter().enumerate() {
                                let line = if stack.is_empty() {
                                    format!("L{}: open lane", l + 1)
                                } else {
                                    let names = stack
                                        .iter()
                                        .rev()
                                        .map(|u| {
                                            let star = if u.is_true { "★ " } else { "" };
                                            format!("{star}{}", u.card_id)
                                        })
                                        .collect::<Vec<_>>()
                                        .join(" + ");
                                    format!("L{}: {names}", l + 1)
                                };
                                scout.spawn(text_node(
                                    line,
                                    fonts.font(&fonts.serif_regular, 14.0),
                                    PARCHMENT_TEXT,
                                ));
                            }
                        }
                        NodeKind::Shadow { .. } => {
                            scout.spawn(text_node(
                                "Hidden PvP Shadow (100% blind before Fight)",
                                fonts.font(&fonts.serif_bold, 15.0),
                                VIOLET_ACCENT,
                            ));
                            scout.spawn(text_node(
                                "L1 ?  ·  L2 ?  ·  L3 ?  ·  L4 ?  ·  L5 ?",
                                fonts.font(&fonts.serif_bold, 16.0),
                                PARCHMENT_TEXT,
                            ));
                            scout.spawn(text_node(
                                "Drops: 66% C · 26% R · 7.7% E · 0.3% L + Ink",
                                fonts.font(&fonts.serif_regular, 14.0),
                                BRASS,
                            ));
                        }
                        NodeKind::Shrine { heal_hp } => {
                            scout.spawn(text_node(
                                format!("Rest by the campfire: restore +{heal_hp} Expedition HP (max 20)."),
                                fonts.font(&fonts.serif_regular, 14.0),
                                EMERALD_ACCENT,
                            ));
                        }
                        NodeKind::Exit => {
                            scout.spawn(text_node(
                                "Safe Extraction Gate: bank every Board + Hand card & Ink into Stash.",
                                fonts.font(&fonts.serif_regular, 14.0),
                                EMERALD_ACCENT,
                            ));
                        }
                    }

                    if let Some(odds) = node.kind.drop_odds() {
                        scout.spawn(text_node(
                            format!(
                                "Drop Odds: {:.1}% C · {:.1}% R · {:.2}% E · {:.2}% L",
                                odds.common_bps as f32 / 100.0,
                                odds.rare_bps as f32 / 100.0,
                                odds.epic_bps as f32 / 100.0,
                                odds.legendary_bps as f32 / 100.0
                            ),
                            fonts.font(&fonts.serif_bold, 13.0),
                            BRASS,
                        ));
                    }
                } else {
                    scout.spawn(text_node(
                        "Select a highlighted node to scout or march.",
                        fonts.font(&fonts.serif_regular, 14.0),
                        PARCHMENT_TEXT,
                    ));
                }

                scout.spawn((
                    Node {
                        margin: UiRect::top(Val::Px(14.0)),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.05, 0.04, 0.85)),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|note| {
                    note.spawn(text_node(
                        "Surviving board units persist across depths.",
                        fonts.font(&fonts.serif_regular, 12.0),
                        PARCHMENT_TEXT,
                    ));
                    note.spawn(text_node(
                        "0 HP = Instant Wipe (only Safe Slot #1 survives).",
                        fonts.font(&fonts.serif_regular, 12.0),
                        PARCHMENT_TEXT,
                    ));
                });
            });
        });
}
