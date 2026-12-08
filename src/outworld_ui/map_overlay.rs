//! Parchment Map Overlay (`src/outworld_ui/map_overlay.rs`) — View 3 · Parchment Map.
//!
//! Renders the hand-inked archival parchment 10-depth route chart (`3★ → 12★`) unfolding over the
//! walnut tabletop while Expedition 20 HP, Depth/Tier Budget HUD (`D3 → D4 / 10`), Ink balance,
//! 10-slot Hand + brass Safe Slot #1, and 3-slot `84×84` Aura Belt stay visible.
//!
//! Features:
//! - Cached CPU-rasterized archival parchment canvas (`1360×758`) with subtle paper grain, trifold
//!   creases, aged sepia vignette, active depth column highlight, cubic Bézier route paths
//!   (walked / active fork / selected fork / past / future), distinct vector node medallions
//!   (Skirmish crossed swords + color dot, Elite double-ring crown + color dot, dark-washed `?`
//!   Shadow, Shrine campfire flame, rounded-square Exit Gate, double-octagon Depth 10 Champion),
//!   and bottom 6-item legend bar.
//! - Clean parchment halo pills behind every map label so route paths never cut through text.
//! - Right-hand Scout Panel showing full visible rosters (cards, stats, rarity gems, lane/team
//!   auras, drop odds) for Skirmish / Elite / Champion, strict `?` silhouettes for Hidden PvP
//!   Shadows (never spoiling enemy units before Fight), Shrine/Exit previews, and live comparison
//!   of alternative reachable fork branches.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
    card_ui::CardFonts,
    cards::{CardColor, CardDef, aura},
    outworld::{
        AuraPlacement, DropOdds, EncounterBoard, MAX_DEPTH, MAX_EXPEDITION_HP, MapGraph, MapNode,
        NodeId, NodeKind, Rarity, depth_tier_budget,
    },
    outworld_ui::{
        ARCHIVAL_BORDER, ARCHIVAL_INK, ARCHIVAL_PARCHMENT, BRASS, BRASS_DIM, EMERALD_ACCENT,
        MUTED_TEXT, OutworldCardTextureCache, OutworldSession, OutworldUiButton, PANEL_BG,
        PARCHMENT_TEXT, SLOT_BG, VIOLET_ACCENT,
        inspect::{CardInspectSubject, ClickToZoomCard},
        rarity_color, text_node,
    },
};

const CHART_W: u32 = 1360;
const CHART_H: u32 = 758;
const CHART_W_F: f32 = CHART_W as f32;
const CHART_H_F: f32 = CHART_H as f32;

const COL_X0: f32 = 98.0;
const COL_STEP: f32 = 129.3333;

const LEGEND_Y: f32 = 714.0;
const LEGEND_XS: [f32; 6] = [76.0, 290.0, 504.0, 724.0, 938.0, 1146.0];

fn depth_x(depth: u8) -> f32 {
    COL_X0 + (depth.saturating_sub(1) as f32) * COL_STEP
}

fn node_pos(node: &MapNode) -> (f32, f32) {
    let x = depth_x(node.depth);
    let y = match node.col {
        0 => 246.0,
        1 => 394.0,
        _ => 542.0,
    };
    (x, y)
}

fn map_cache_key(
    map: &MapGraph,
    current_node: Option<NodeId>,
    selected_node: Option<NodeId>,
    reachable: &[NodeId],
    target_depth: u8,
) -> u64 {
    let mut h = DefaultHasher::new();
    map.seed.hash(&mut h);
    current_node.hash(&mut h);
    selected_node.hash(&mut h);
    target_depth.hash(&mut h);
    for r in reachable {
        r.hash(&mut h);
    }
    for n in &map.nodes {
        n.id.hash(&mut h);
        n.visited.hash(&mut h);
    }
    h.finish()
}

pub fn build_map_overlay_body(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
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
        .unwrap_or_else(|| map.reachable_from(None));
    let current_node = session.state.expedition.as_ref().and_then(|e| e.current_node);
    let current_depth = session
        .state
        .expedition
        .as_ref()
        .map(|e| e.depth)
        .unwrap_or(0);
    let target_depth = reachable
        .first()
        .and_then(|&id| map.node(id))
        .map(|n| n.depth)
        .unwrap_or_else(|| (current_depth + 1).clamp(1, MAX_DEPTH));

    let cache_key = map_cache_key(
        map,
        current_node,
        session.selected_map_node,
        &reachable,
        target_depth,
    );
    let chart_tex = cache.get_or_render_map(images, cache_key, || {
        rasterize_parchment_chart(
            map,
            current_node,
            current_depth,
            session.selected_map_node,
            &reachable,
            target_depth,
        )
    });

    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(36.0), Val::Px(20.0)),
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(20.0),
            align_items: AlignItems::Stretch,
            ..default()
        })
        .with_children(|wrap| {
            // Left: Hand-inked Archival Parchment 10-depth Route Chart (1360×758).
            wrap.spawn((
                Node {
                    width: Val::Px(CHART_W_F),
                    height: Val::Px(CHART_H_F),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(ARCHIVAL_PARCHMENT),
                BorderColor::all(ARCHIVAL_BORDER),
            ))
            .with_children(|parch| {
                // Full rasterized parchment chart image (paper grain, creases, Bézier paths, medallions, legend icons).
                parch.spawn((
                    ImageNode::new(chart_tex),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(CHART_W_F),
                        height: Val::Px(CHART_H_F),
                        ..default()
                    },
                ));

                // Title & subtitle along top archival rule.
                parch
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(44.0),
                        top: Val::Px(20.0),
                        width: Val::Px(CHART_W_F - 88.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Baseline,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(text_node(
                            format!("The {}", map.route_name),
                            fonts.font(&fonts.serif_bold, 30.0),
                            ARCHIVAL_INK,
                        ));
                        hdr.spawn(text_node(
                            "Exits at D3 · D6 · D9 bank all Board & Hand cards",
                            fonts.font(&fonts.serif_regular, 16.0),
                            Color::srgb(0.36, 0.29, 0.21),
                        ));
                    });

                // 10 Depth column headers (D1..D10 + 3★..12★).
                for depth in 1..=MAX_DEPTH {
                    let cx = depth_x(depth);
                    let is_exit = matches!(depth, 3 | 6 | 9);
                    let is_reached = current_depth == depth && current_depth > 0;
                    let is_target = depth == target_depth;
                    let d_color = if is_target {
                        Color::srgb(0.14, 0.09, 0.05)
                    } else if is_exit {
                        Color::srgb(0.49, 0.35, 0.11)
                    } else if is_reached {
                        Color::srgb(0.18, 0.12, 0.07)
                    } else {
                        Color::srgb(0.30, 0.23, 0.16)
                    };
                    let b_color = if is_target {
                        Color::srgb(0.15, 0.10, 0.06)
                    } else {
                        Color::srgb(0.42, 0.34, 0.25)
                    };

                    parch
                        .spawn(Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(cx - 42.0),
                            top: Val::Px(92.0),
                            width: Val::Px(84.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(2.0),
                            ..default()
                        })
                        .with_children(|col_hdr| {
                            col_hdr.spawn(text_node(
                                format!("D{depth}"),
                                fonts.font(&fonts.serif_bold, 18.0),
                                d_color,
                            ));
                            col_hdr.spawn(text_node(
                                format!("{}★", depth_tier_budget(depth)),
                                fonts.font(
                                    if is_target {
                                        &fonts.serif_bold
                                    } else {
                                        &fonts.serif_regular
                                    },
                                    14.0,
                                ),
                                b_color,
                            ));
                            if is_reached {
                                col_hdr.spawn((
                                    Node {
                                        width: Val::Px(26.0),
                                        height: Val::Px(2.0),
                                        margin: UiRect::top(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.45, 0.30, 0.10)),
                                ));
                            }
                        });
                }

                // Interactive hit-targets, Shadow "?" glyphs, and parchment-haloed labels for every node.
                for node in &map.nodes {
                    let (cx, cy) = node_pos(node);
                    let is_reach = reachable.contains(&node.id);
                    let is_cur = current_node == Some(node.id);
                    let is_sel = session.selected_map_node == Some(node.id);
                    let is_past = node.depth <= current_depth && !node.visited && !is_cur;
                    let is_champ = matches!(node.kind, NodeKind::Champion { .. });

                    let hit = if is_champ { 76.0 } else { 58.0 };
                    let mut btn = parch.spawn((
                        Button,
                        OutworldUiButton::SelectMapNode(node.id),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(cx - hit * 0.5),
                            top: Val::Px(cy - hit * 0.5),
                            width: Val::Px(hit),
                            height: Val::Px(hit),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                    ));
                    // Shadow "?" glyph inside the dark-washed circle.
                    if matches!(node.kind, NodeKind::Shadow { .. }) {
                        let q_alpha = if is_past { 0.48 } else { 0.96 };
                        btn.with_children(|b| {
                            b.spawn(text_node(
                                "?",
                                fonts.font(&fonts.serif_bold, 25.0),
                                Color::srgba(0.93, 0.89, 0.80, q_alpha),
                            ));
                        });
                    }

                    // "you" compass label with parchment halo above the current node.
                    if is_cur {
                        spawn_halo_label(parch, fonts, cx, cy - 52.0, "you", true, false);
                    }

                    // Bottom node label with clean parchment halo so route lines never cut through text.
                    let label: Option<String> = match &node.kind {
                        NodeKind::Champion { .. } => Some(map.champion.name.clone()),
                        NodeKind::Exit => Some("Exit".to_string()),
                        NodeKind::Shrine { heal_hp } => Some(format!("+{heal_hp} HP")),
                        NodeKind::Elite { .. } if is_reach || is_sel => Some("Elite".to_string()),
                        NodeKind::Skirmish { .. } if is_reach || is_sel => {
                            Some("Skirmish".to_string())
                        }
                        NodeKind::Shadow { .. } if is_reach || is_sel => Some("Shadow".to_string()),
                        _ => None,
                    };

                    if let Some(lbl) = label {
                        let ly = if is_champ {
                            cy + 40.0
                        } else if matches!(node.kind, NodeKind::Elite { .. }) {
                            cy + 31.0
                        } else {
                            cy + 28.0
                        };
                        let label_cx = if is_champ { cx - 18.0 } else { cx };
                        spawn_halo_label(
                            parch,
                            fonts,
                            label_cx,
                            ly,
                            &lbl,
                            is_sel || is_champ,
                            is_past,
                        );
                    }
                }

                // Bottom 6-item Legend text labels beside the rasterized legend icons.
                let legend_labels = [
                    "Skirmish · seen",
                    "Elite · +2 True",
                    "Shadow · hidden",
                    "Shrine · +6 HP",
                    "Exit · bank all",
                    "Champion",
                ];
                for (idx, lbl) in legend_labels.iter().enumerate() {
                    let ix = LEGEND_XS[idx];
                    // Shadow legend "?" glyph centered on its mini-circle.
                    if idx == 2 {
                        parch.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(ix - 6.0),
                                top: Val::Px(LEGEND_Y - 10.0),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                        ))
                        .with_children(|q| {
                            q.spawn(text_node(
                                "?",
                                fonts.font(&fonts.serif_bold, 15.0),
                                PARCHMENT_TEXT,
                            ));
                        });
                    }
                    parch.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(ix + 22.0),
                            top: Val::Px(LEGEND_Y - 11.0),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                    ))
                    .with_children(|t| {
                        t.spawn(text_node(
                            *lbl,
                            fonts.font(&fonts.serif_bold, 15.0),
                            Color::srgb(0.24, 0.18, 0.12),
                        ));
                    });
                }
            });

            // Right: Scout & Fork Comparison Panel (468×758).
            build_scout_panel(wrap, session, map, &reachable, fonts);
        });
}

fn spawn_halo_label(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    center_x: f32,
    top_y: f32,
    text: &str,
    bold: bool,
    dimmed: bool,
) {
    let est_w = (text.chars().count() as f32 * if bold { 8.8 } else { 7.8 } + 16.0).clamp(44.0, 196.0);
    let left = (center_x - est_w * 0.5).clamp(16.0, CHART_W_F - est_w - 16.0);
    let fg = if dimmed {
        Color::srgba(0.26, 0.19, 0.12, 0.55)
    } else if bold {
        Color::srgb(0.14, 0.09, 0.05)
    } else {
        Color::srgb(0.24, 0.17, 0.11)
    };
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(left),
                top: Val::Px(top_y),
                width: Val::Px(est_w),
                padding: UiRect::axes(Val::Px(5.0), Val::Px(1.5)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.91, 0.87, 0.77, 0.92)),
        ))
        .with_children(|pill| {
            pill.spawn(text_node(
                text,
                fonts.font(
                    if bold {
                        &fonts.serif_bold
                    } else {
                        &fonts.serif_regular
                    },
                    if bold { 15.0 } else { 14.0 },
                ),
                fg,
            ));
        });
}

// ---------------------------------------------------------------------------
// Right Scout & Fork Comparison Panel
// ---------------------------------------------------------------------------

fn build_scout_panel(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    map: &MapGraph,
    reachable: &[NodeId],
    fonts: &CardFonts,
) {
    let primary_id = session
        .selected_map_node
        .or_else(|| reachable.first().copied());
    let alt_ids: Vec<NodeId> = reachable
        .iter()
        .copied()
        .filter(|&id| Some(id) != primary_id)
        .take(2)
        .collect();

    parent
        .spawn((
            Node {
                width: Val::Px(468.0),
                height: Val::Px(CHART_H_F),
                padding: UiRect::axes(Val::Px(18.0), Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|scout| {
            if let Some(node) = primary_id.and_then(|id| map.node(id)) {
                let is_reach = reachable.contains(&node.id);
                spawn_node_scout_section(scout, session, node, true, is_reach, fonts);
            } else {
                scout.spawn(text_node(
                    "NODE SCOUT REPORT",
                    fonts.font(&fonts.serif_bold, 15.0),
                    BRASS,
                ));
                scout.spawn(text_node(
                    "Click any node on the chart to scout its roster.",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
            }

            // Show alternative reachable fork branches below for instant side-by-side comparison.
            for alt_id in alt_ids {
                if let Some(alt_node) = map.node(alt_id) {
                    scout.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(1.0),
                            margin: UiRect::vertical(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(BRASS_DIM),
                    ));
                    // Plain container (NOT a wrapping Button!) so clicking any enemy row or buried chip
                    // opens Card Zoom directly, while clicking the header bar selects this encounter!
                    scout
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(5.0),
                                padding: UiRect::all(Val::Px(4.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                        ))
                        .with_children(|sec| {
                            spawn_node_scout_section(sec, session, alt_node, false, true, fonts);
                        });
                }
            }

            scout.spawn(Node {
                flex_grow: 1.0,
                ..default()
            });
            let in_map_choice = session
                .state
                .expedition
                .as_ref()
                .is_some_and(|e| e.phase == crate::outworld::ExpeditionPhase::MapChoice);
            scout.spawn(text_node(
                if in_map_choice {
                    "Click any enemy row or Hand card to Zoom · Double-click glowing node to enter"
                } else {
                    "Route Preview · Click any enemy row or Hand card to Zoom · Esc to return"
                },
                fonts.font(&fonts.serif_regular, 11.5),
                MUTED_TEXT,
            ));
        });
}

fn spawn_node_scout_section(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    node: &MapNode,
    is_selected: bool,
    is_reachable: bool,
    fonts: &CardFonts,
) {
    let hidden = node.kind.is_hidden();
    let tag_txt = if is_selected {
        format!(
            "D{} · {} · {}",
            node.depth,
            node.kind.short_label(),
            if is_reachable { "Selected" } else { "Scout" }
        )
    } else {
        format!("D{} · {}", node.depth, node.kind.short_label())
    };
    let badge_txt = match &node.kind {
        NodeKind::Shadow { .. } => "HIDDEN",
        NodeKind::Shrine { .. } => "HEAL",
        NodeKind::Exit => "EXTRACT",
        _ => "SEEN",
    };
    let badge_col = if hidden {
        MUTED_TEXT
    } else {
        EMERALD_ACCENT
    };

    // Header row: Depth/Kind + SEEN/HIDDEN badge.
    // On alternate reachable fork sections, ONLY this header bar is the `SelectMapNode` button so
    // clicking any enemy roster row below opens Card Zoom cleanly on the first click!
    let mut hdr_cmd = parent.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        padding: UiRect::vertical(Val::Px(2.0)),
        border_radius: BorderRadius::all(Val::Px(3.0)),
        ..default()
    });
    if !is_selected && is_reachable {
        hdr_cmd.insert((Button, OutworldUiButton::SelectMapNode(node.id)));
    }
    hdr_cmd.with_children(|top| {
            top.spawn(text_node(
                tag_txt.to_uppercase(),
                fonts.font(&fonts.serif_bold, if is_selected { 13.5 } else { 12.5 }),
                if is_selected { BRASS } else { PARCHMENT_TEXT },
            ));
            top.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(7.0), Val::Px(2.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(badge_col),
            ))
            .with_children(|b| {
                b.spawn(text_node(
                    badge_txt,
                    fonts.font(&fonts.serif_bold, 10.5),
                    badge_col,
                ));
            });
        });

    match &node.kind {
        NodeKind::Skirmish { encounter, .. }
        | NodeKind::Elite { encounter, .. }
        | NodeKind::Champion { encounter, .. } => {
            if is_selected {
                parent.spawn(text_node(
                    encounter.name.clone(),
                    fonts.font(&fonts.serif_bold, 22.0),
                    PARCHMENT_TEXT,
                ));
            }
            let extra_sub = match &node.kind {
                NodeKind::Elite { .. } => format!("{} · +1 Aura · +2 True", encounter.subtitle),
                NodeKind::Champion { .. } => format!("{} · Final Boss · Crown Loot", encounter.subtitle),
                _ => encounter.subtitle.clone(),
            };
            parent.spawn(text_node(
                if is_selected {
                    extra_sub
                } else {
                    format!("{} · {extra_sub}", encounter.name)
                },
                fonts.font(&fonts.serif_regular, 12.5),
                MUTED_TEXT,
            ));
            spawn_encounter_roster_rows(parent, encounter, &session.defs, is_selected, fonts);
            if let Some(odds) = node.kind.drop_odds() {
                let extra = match &node.kind {
                    NodeKind::Champion { .. } => Some("+ large Ink"),
                    NodeKind::Elite { .. } => Some("+ Aura"),
                    _ => None,
                };
                spawn_drop_odds_row(parent, odds, extra, fonts);
            }
        }
        NodeKind::Shadow { .. } => {
            if is_selected {
                parent.spawn(text_node(
                    "Hidden PvP Shadow",
                    fonts.font(&fonts.serif_bold, 21.0),
                    PARCHMENT_TEXT,
                ));
                parent.spawn(text_node(
                    "100% blind before Fight · elevated rarity + bonus Ink",
                    fonts.font(&fonts.serif_regular, 12.5),
                    MUTED_TEXT,
                ));
            }
            // Strict 5-lane "?" silhouette row — never reveals any Shadow units!
            parent
                .spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    margin: UiRect::vertical(Val::Px(3.0)),
                    ..default()
                })
                .with_children(|qrow| {
                    for lane in 1..=5 {
                        qrow.spawn((
                            Node {
                                flex_grow: 1.0,
                                height: Val::Px(if is_selected { 32.0 } else { 25.0 }),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(SLOT_BG),
                            BorderColor::all(VIOLET_ACCENT.with_alpha(0.55)),
                        ))
                        .with_children(|cell| {
                            cell.spawn(text_node(
                                format!("{lane} ?"),
                                fonts.font(&fonts.serif_bold, 13.5),
                                PARCHMENT_TEXT,
                            ));
                        });
                    }
                });
            if let Some(odds) = node.kind.drop_odds() {
                spawn_drop_odds_row(parent, odds, Some("+ Ink"), fonts);
            }
        }
        NodeKind::Shrine { heal_hp } => {
            let hp_now = session
                .state
                .expedition
                .as_ref()
                .map(|e| e.hp)
                .unwrap_or(MAX_EXPEDITION_HP);
            let hp_after = (hp_now + heal_hp).min(MAX_EXPEDITION_HP);
            parent.spawn(text_node(
                format!("Campfire Shrine · +{heal_hp} HP"),
                fonts.font(&fonts.serif_bold, if is_selected { 20.0 } else { 15.0 }),
                EMERALD_ACCENT,
            ));
            let shrine_note = if hp_now >= MAX_EXPEDITION_HP {
                format!("Expedition HP {hp_now}/{MAX_EXPEDITION_HP} (already full — no heal needed)")
            } else {
                format!("Rest safely: Expedition HP {hp_now} → {hp_after} / {MAX_EXPEDITION_HP}")
            };
            parent.spawn(text_node(
                shrine_note,
                fonts.font(&fonts.serif_regular, 13.0),
                if hp_now >= MAX_EXPEDITION_HP {
                    MUTED_TEXT
                } else {
                    PARCHMENT_TEXT
                },
            ));
        }
        NodeKind::Exit => {
            let (board_n, hand_n, ink_n) = session
                .state
                .expedition
                .as_ref()
                .map(|e| (e.board_card_count(), e.hand_count(), e.ink_earned))
                .unwrap_or((0, session.state.pack_count(), 0));
            parent.spawn(text_node(
                format!("Depth {} Exit Gate", node.depth),
                fonts.font(&fonts.serif_bold, if is_selected { 20.0 } else { 15.0 }),
                BRASS,
            ));
            let ink_suffix = if ink_n > 0 {
                format!(" (+{ink_n} Ink)")
            } else {
                String::new()
            };
            parent.spawn(text_node(
                format!(
                    "Safely banks {board_n} Board + {hand_n} Hand cards{ink_suffix} into Stash."
                ),
                fonts.font(&fonts.serif_regular, 13.0),
                PARCHMENT_TEXT,
            ));
        }
    }
}

fn spawn_encounter_roster_rows(
    parent: &mut ChildSpawnerCommands,
    encounter: &EncounterBoard,
    defs: &[CardDef],
    full_height: bool,
    fonts: &CardFonts,
) {
    let row_h = if full_height { 27.0 } else { 22.0 };
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                border: UiRect::top(Val::Px(1.0)),
                margin: UiRect::vertical(Val::Px(2.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.93, 0.89, 0.80, 0.14)),
        ))
        .with_children(|list| {
            for (lane, stack) in encounter.lanes.iter().enumerate() {
                let lane_aura_txt: Option<String> = encounter
                    .auras
                    .iter()
                    .find(|a| a.placement == AuraPlacement::Lane(lane))
                    .map(|a| {
                        let def = aura(a.aura);
                        match a.charges {
                            Some(c) => format!("◈ {} ×{c}", def.name.to_uppercase()),
                            None => format!("◈ {}", def.name.to_uppercase()),
                        }
                    });

                let mut row_cmd = list.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(row_h),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::bottom(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.93, 0.89, 0.80, 0.10)),
                ));
                if let Some(front) = stack.last() {
                    row_cmd.insert(ClickToZoomCard {
                        subject: CardInspectSubject::Encounter {
                            unit: front.clone(),
                            lane,
                            context_label: encounter.name.clone(),
                        },
                        quick_action: None,
                    });
                }
                row_cmd.with_children(|row| {
                    // Left: L# + color dots + card name + tier + stack + lane aura.
                    row.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0),
                        overflow: Overflow::clip(),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn(Node {
                            width: Val::Px(22.0),
                            ..default()
                        })
                        .with_children(|l| {
                            l.spawn(text_node(
                                format!("L{}", lane + 1),
                                fonts.font(&fonts.serif_bold, 12.0),
                                MUTED_TEXT,
                            ));
                        });

                        if let Some(front) = stack.last() {
                            let def = defs.iter().find(|d| d.name == front.card_id);
                            if let Some(d) = def {
                                let c1 = d.primary.accent_srgb();
                                left.spawn((
                                    Node {
                                        width: Val::Px(9.0),
                                        height: Val::Px(9.0),
                                        border_radius: BorderRadius::all(Val::Px(5.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(c1[0], c1[1], c1[2])),
                                ));
                                if let Some(sec) = d.secondary {
                                    let c2 = sec.accent_srgb();
                                    left.spawn((
                                        Node {
                                            width: Val::Px(9.0),
                                            height: Val::Px(9.0),
                                            border_radius: BorderRadius::all(Val::Px(5.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgb(c2[0], c2[1], c2[2])),
                                    ));
                                }
                            }
                            let star = if front.is_true { "★ " } else { "" };
                            let roman = def.map(|d| d.tier.roman()).unwrap_or("");
                            left.spawn(text_node(
                                format!("{star}{} {roman}", front.card_id),
                                fonts.font(&fonts.serif_bold, 13.0),
                                if front.is_true {
                                    Color::srgb(0.95, 0.80, 0.45)
                                } else {
                                    PARCHMENT_TEXT
                                },
                            ));
                            if stack.len() > 1 {
                                let buried_unit = &stack[stack.len() - 2];
                                left.spawn((
                                    ClickToZoomCard {
                                        subject: CardInspectSubject::Encounter {
                                            unit: buried_unit.clone(),
                                            lane,
                                            context_label: format!("{} (Behind)", encounter.name),
                                        },
                                        quick_action: None,
                                    },
                                    ZIndex(4),
                                    Node {
                                        padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(3.0)),
                                        ..default()
                                    },
                                    BackgroundColor(SLOT_BG),
                                    BorderColor::all(BRASS_DIM),
                                ))
                                .with_children(|b| {
                                    b.spawn(text_node(
                                        format!("+{}", buried_unit.card_id),
                                        fonts.font(&fonts.serif_bold, 11.0),
                                        BRASS,
                                    ));
                                });
                            }
                            if let Some(atxt) = &lane_aura_txt {
                                left.spawn(text_node(
                                    atxt.clone(),
                                    fonts.font(&fonts.symbols, 10.5),
                                    BRASS,
                                ));
                            }
                        } else {
                            left.spawn(text_node(
                                if let Some(atxt) = &lane_aura_txt {
                                    format!("open lane · {atxt}")
                                } else {
                                    "open lane".to_string()
                                },
                                fonts.font(&fonts.serif_regular, 12.0),
                                MUTED_TEXT,
                            ));
                        }
                    });

                    // Right: compact PWR / HP chips + Rarity diamond.
                    if let Some(front) = stack.last() {
                        let stats = defs.iter().find(|d| d.name == front.card_id).map(|d| {
                            let spec = front.to_unit_spec(d);
                            (spec.pwr, spec.hp)
                        });
                        row.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(5.0),
                            ..default()
                        })
                        .with_children(|right| {
                            if let Some((pwr, hp)) = stats {
                                right
                                    .spawn((
                                        Node {
                                            width: Val::Px(20.0),
                                            height: Val::Px(18.0),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border_radius: BorderRadius::all(Val::Px(3.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgb(0.76, 0.50, 0.16)),
                                    ))
                                    .with_children(|b| {
                                        b.spawn(text_node(
                                            pwr.to_string(),
                                            fonts.font(&fonts.serif_bold, 11.5),
                                            PARCHMENT_TEXT,
                                        ));
                                    });
                                right
                                    .spawn((
                                        Node {
                                            width: Val::Px(20.0),
                                            height: Val::Px(18.0),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border_radius: BorderRadius::all(Val::Px(3.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgb(0.64, 0.17, 0.19)),
                                    ))
                                    .with_children(|b| {
                                        b.spawn(text_node(
                                            hp.to_string(),
                                            fonts.font(&fonts.serif_bold, 11.5),
                                            PARCHMENT_TEXT,
                                        ));
                                    });
                            }
                            right.spawn(text_node(
                                "◆",
                                fonts.font(&fonts.symbols, 12.0),
                                rarity_color(front.rarity),
                            ));
                        });
                    }
                });
            }
        });

    let team_auras: Vec<String> = encounter
        .auras
        .iter()
        .filter(|a| a.placement == AuraPlacement::Team)
        .map(|a| format!("✦ {}", aura(a.aura).name.to_uppercase()))
        .collect();
    if !team_auras.is_empty() {
        parent.spawn(text_node(
            format!("Team Auras: {}", team_auras.join(" · ")),
            fonts.font(&fonts.symbols, 11.5),
            VIOLET_ACCENT,
        ));
    }
}

fn spawn_drop_odds_row(
    parent: &mut ChildSpawnerCommands,
    odds: DropOdds,
    extra: Option<&str>,
    fonts: &CardFonts,
) {
    let entries = [
        (Rarity::Common, format_bps(odds.common_bps)),
        (Rarity::Rare, format_bps(odds.rare_bps)),
        (Rarity::Epic, format_bps(odds.epic_bps)),
        (Rarity::Legendary, format_bps(odds.legendary_bps)),
    ];
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(10.0),
            margin: UiRect::top(Val::Px(2.0)),
            ..default()
        })
        .with_children(|row| {
            for (r, pct) in entries {
                row.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(3.0),
                    ..default()
                })
                .with_children(|item| {
                    item.spawn(text_node(
                        "◆",
                        fonts.font(&fonts.symbols, 10.5),
                        rarity_color(r),
                    ));
                    item.spawn(text_node(
                        pct,
                        fonts.font(&fonts.serif_bold, 12.0),
                        PARCHMENT_TEXT,
                    ));
                });
            }
            if let Some(ex) = extra {
                row.spawn(text_node(ex, fonts.font(&fonts.serif_bold, 12.0), BRASS));
            }
        });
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

// ---------------------------------------------------------------------------
// CPU Hand-Inked Archival Parchment Rasterizer (1360×758 RGBA8)
// ---------------------------------------------------------------------------

struct Canvas {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            rgba: vec![0; w * h * 4],
        }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, col: [f32; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || alpha <= 0.002 {
            return;
        }
        let a = alpha.clamp(0.0, 1.0);
        let idx = (y as usize * self.w + x as usize) * 4;
        let inv = 1.0 - a;
        self.rgba[idx] = ((self.rgba[idx] as f32 * inv) + col[0] * 255.0 * a).clamp(0.0, 255.0) as u8;
        self.rgba[idx + 1] =
            ((self.rgba[idx + 1] as f32 * inv) + col[1] * 255.0 * a).clamp(0.0, 255.0) as u8;
        self.rgba[idx + 2] =
            ((self.rgba[idx + 2] as f32 * inv) + col[2] * 255.0 * a).clamp(0.0, 255.0) as u8;
        self.rgba[idx + 3] = 255;
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, col: [f32; 3], alpha: f32) {
        let min_x = (cx - r - 2.0).floor() as i32;
        let max_x = (cx + r + 2.0).ceil() as i32;
        let min_y = (cy - r - 2.0).floor() as i32;
        let max_y = (cy + r + 2.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let d = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy)) - r;
                if d < 1.0 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_px(x, y, col, alpha * cov);
                }
            }
        }
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, width: f32, col: [f32; 3], alpha: f32) {
        let half = width * 0.5;
        let min_x = (cx - r - half - 2.0).floor() as i32;
        let max_x = (cx + r + half + 2.0).ceil() as i32;
        let min_y = (cy - r - half - 2.0).floor() as i32;
        let max_y = (cy + r + half + 2.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let d = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - r).abs() - half;
                if d < 1.0 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_px(x, y, col, alpha * cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_round_rect(
        &mut self,
        x0: f32,
        y0: f32,
        w: f32,
        h: f32,
        rad: f32,
        col: [f32; 3],
        alpha: f32,
    ) {
        let cx = x0 + w * 0.5;
        let cy = y0 + h * 0.5;
        let hx = w * 0.5 - rad;
        let hy = h * 0.5 - rad;
        let min_x = (x0 - 2.0).floor() as i32;
        let max_x = (x0 + w + 2.0).ceil() as i32;
        let min_y = (y0 - 2.0).floor() as i32;
        let max_y = (y0 + h + 2.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let qx = (x as f32 + 0.5 - cx).abs() - hx;
                let qy = (y as f32 + 0.5 - cy).abs() - hy;
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad;
                if d < 1.0 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_px(x, y, col, alpha * cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_round_rect(
        &mut self,
        x0: f32,
        y0: f32,
        w: f32,
        h: f32,
        rad: f32,
        width: f32,
        col: [f32; 3],
        alpha: f32,
    ) {
        let cx = x0 + w * 0.5;
        let cy = y0 + h * 0.5;
        let hx = w * 0.5 - rad;
        let hy = h * 0.5 - rad;
        let half = width * 0.5;
        let min_x = (x0 - half - 2.0).floor() as i32;
        let max_x = (x0 + w + half + 2.0).ceil() as i32;
        let min_y = (y0 - half - 2.0).floor() as i32;
        let max_y = (y0 + h + half + 2.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let qx = (x as f32 + 0.5 - cx).abs() - hx;
                let qy = (y as f32 + 0.5 - cy).abs() - hy;
                let sd = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad;
                let d = sd.abs() - half;
                if d < 1.0 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_px(x, y, col, alpha * cov);
                }
            }
        }
    }

    fn fill_octagon(&mut self, cx: f32, cy: f32, r: f32, col: [f32; 3], alpha: f32) {
        let min_x = (cx - r - 2.0).floor() as i32;
        let max_x = (cx + r + 2.0).ceil() as i32;
        let min_y = (cy - r - 2.0).floor() as i32;
        let max_y = (cy + r + 2.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let px = (x as f32 + 0.5 - cx).abs();
                let py = (y as f32 + 0.5 - cy).abs();
                let d = px.max(py).max((px + py) * std::f32::consts::FRAC_1_SQRT_2) - r;
                if d < 1.0 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_px(x, y, col, alpha * cov);
                }
            }
        }
    }

    fn stroke_octagon(&mut self, cx: f32, cy: f32, r: f32, width: f32, col: [f32; 3], alpha: f32) {
        let half = width * 0.5;
        let min_x = (cx - r - half - 2.0).floor() as i32;
        let max_x = (cx + r + half + 2.0).ceil() as i32;
        let min_y = (cy - r - half - 2.0).floor() as i32;
        let max_y = (cy + r + half + 2.0).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let px = (x as f32 + 0.5 - cx).abs();
                let py = (y as f32 + 0.5 - cy).abs();
                let sd = px.max(py).max((px + py) * std::f32::consts::FRAC_1_SQRT_2) - r;
                let d = sd.abs() - half;
                if d < 1.0 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_px(x, y, col, alpha * cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_segment(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        width: f32,
        col: [f32; 3],
        alpha: f32,
    ) {
        let half = width * 0.5;
        let min_x = x0.min(x1).floor() as i32 - half.ceil() as i32 - 2;
        let max_x = x0.max(x1).ceil() as i32 + half.ceil() as i32 + 2;
        let min_y = y0.min(y1).floor() as i32 - half.ceil() as i32 - 2;
        let max_y = y0.max(y1).ceil() as i32 + half.ceil() as i32 + 2;
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len2 = dx * dx + dy * dy;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let px = x as f32 + 0.5 - x0;
                let py = y as f32 + 0.5 - y0;
                let t = if len2 > 1e-5 {
                    ((px * dx + py * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let d = (px - dx * t).hypot(py - dy * t) - half;
                if d < 1.0 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_px(x, y, col, alpha * cov);
                }
            }
        }
    }

    fn fill_polygon(&mut self, pts: &[(f32, f32)], col: [f32; 3], alpha: f32) {
        if pts.len() < 3 {
            return;
        }
        let min_x = pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min).floor() as i32 - 1;
        let max_x = pts.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max).ceil() as i32 + 1;
        let min_y = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min).floor() as i32 - 1;
        let max_y = pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max).ceil() as i32 + 1;
        for y in min_y..=max_y {
            let fy = y as f32 + 0.5;
            for x in min_x..=max_x {
                let fx = x as f32 + 0.5;
                let mut inside = false;
                let mut j = pts.len() - 1;
                for i in 0..pts.len() {
                    let (xi, yi) = pts[i];
                    let (xj, yj) = pts[j];
                    if ((yi > fy) != (yj > fy))
                        && (fx < (xj - xi) * (fy - yi) / (yj - yi + 1e-6) + xi)
                    {
                        inside = !inside;
                    }
                    j = i;
                }
                if inside {
                    self.blend_px(x, y, col, alpha);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_bezier(
        &mut self,
        p0: (f32, f32),
        p1: (f32, f32),
        p2: (f32, f32),
        p3: (f32, f32),
        width: f32,
        dash: Option<(f32, f32)>,
        col: [f32; 3],
        alpha: f32,
        seed: u32,
    ) {
        let steps = 44usize;
        let mut prev = p0;
        let mut dist = 0.0f32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            let mut x = u * u * u * p0.0
                + 3.0 * u * u * t * p1.0
                + 3.0 * u * t * t * p2.0
                + t * t * t * p3.0;
            let mut y = u * u * u * p0.1
                + 3.0 * u * u * t * p1.1
                + 3.0 * u * t * t * p2.1
                + t * t * t * p3.1;
            // Subtle hand-inked organic displacement in the middle of the path.
            let env = (t * std::f32::consts::PI).sin();
            let wob = ((t * 9.0 + seed as f32 * 0.7).sin() * 1.1) * env;
            x += wob * 0.4;
            y += wob;
            let seg_len = (x - prev.0).hypot(y - prev.1);
            let draw = match dash {
                None => true,
                Some((on, off)) => (dist % (on + off)) < on,
            };
            if draw {
                self.stroke_segment(prev.0, prev.1, x, y, width, col, alpha);
            }
            dist += seg_len;
            prev = (x, y);
        }
    }
}

fn hash2(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65535.0
}

fn rasterize_parchment_chart(
    map: &MapGraph,
    current_node: Option<NodeId>,
    current_depth: u8,
    selected_node: Option<NodeId>,
    reachable: &[NodeId],
    target_depth: u8,
) -> Image {
    let mut cv = Canvas::new(CHART_W as usize, CHART_H as usize);

    // 1. Warm archival parchment base gradient + subtle paper grain + trifold creases + aged vignette.
    for y in 0..cv.h {
        let fy = y as f32 / cv.h as f32;
        for x in 0..cv.w {
            let fx = x as f32 / cv.w as f32;
            let mut r = 0.914 - 0.045 * fy;
            let mut g = 0.890 - 0.052 * fy;
            let mut b = 0.827 - 0.068 * fy;

            // Subtle aged vignette toward outer edges.
            let vx = (fx - 0.5) * 2.0;
            let vy = (fy - 0.46) * 2.0;
            let vig = ((vx * vx + vy * vy).sqrt() - 0.55).clamp(0.0, 1.0);
            r -= vig * 0.10;
            g -= vig * 0.11;
            b -= vig * 0.12;

            // Fine parchment fiber grain.
            let grain = (hash2((x / 2) as u32, (y / 2) as u32) - 0.5) * 0.028;
            r += grain;
            g += grain * 0.92;
            b += grain * 0.80;

            // Trifold archival creases (33.3%, 66.6% vertical; 50% horizontal).
            for fold_x in [0.333f32, 0.666f32] {
                let d = fx - fold_x;
                if d.abs() < 0.008 {
                    let shade = if d < 0.0 {
                        -0.045 * (1.0 + d / 0.008)
                    } else {
                        0.032 * (1.0 - d / 0.008)
                    };
                    r += shade;
                    g += shade * 0.92;
                    b += shade * 0.78;
                }
            }
            let dy_fold = fy - 0.50;
            if dy_fold.abs() < 0.009 {
                let shade = if dy_fold < 0.0 {
                    -0.030 * (1.0 + dy_fold / 0.009)
                } else {
                    0.024 * (1.0 - dy_fold / 0.009)
                };
                r += shade;
                g += shade * 0.92;
                b += shade * 0.80;
            }

            let idx = (y * cv.w + x) * 4;
            cv.rgba[idx] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            cv.rgba[idx + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            cv.rgba[idx + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            cv.rgba[idx + 3] = 255;
        }
    }

    let ink_rule = [0.28, 0.20, 0.12];
    // 2. Top & bottom archival hairline ink rules.
    cv.stroke_segment(44.0, 78.0, CHART_W_F - 44.0, 78.0, 1.3, ink_rule, 0.42);
    cv.stroke_segment(44.0, 668.0, CHART_W_F - 44.0, 668.0, 1.3, ink_rule, 0.42);

    // 3. Active target depth column highlight band (`nowcol`).
    let now_x = depth_x(target_depth);
    cv.fill_round_rect(
        now_x - 48.0,
        88.0,
        96.0,
        566.0,
        8.0,
        [0.72, 0.55, 0.27],
        0.13,
    );
    cv.stroke_round_rect(
        now_x - 48.0,
        88.0,
        96.0,
        566.0,
        8.0,
        1.2,
        [0.59, 0.42, 0.17],
        0.48,
    );

    // 4. Cubic Bézier route edges connecting all 10 depths.
    for from in &map.nodes {
        let (x0, y0) = node_pos(from);
        for &to_id in &from.next {
            let Some(to) = map.node(to_id) else {
                continue;
            };
            let (x1, y1) = node_pos(to);
            let mid_x = (x0 + x1) * 0.5;
            let p0 = (x0, y0);
            let p1 = (mid_x, y0);
            let p2 = (mid_x, y1);
            let p3 = (x1, y1);

            let is_walked = from.visited && to.visited;
            let is_active_fork =
                current_node == Some(from.id) && reachable.contains(&to.id);
            let is_selected_fork = is_active_fork && selected_node == Some(to.id);
            let is_past = from.depth < current_depth && !is_walked;

            let (width, dash, col, alpha) = if is_selected_fork {
                (3.8, None, [0.52, 0.33, 0.06], 0.98)
            } else if is_active_fork {
                (2.9, Some((8.0, 5.5)), [0.60, 0.42, 0.13], 0.95)
            } else if is_walked {
                (3.4, None, [0.24, 0.17, 0.12], 0.92)
            } else if is_past {
                (1.7, Some((2.5, 6.5)), [0.39, 0.31, 0.23], 0.25)
            } else {
                (1.8, Some((2.5, 6.5)), [0.39, 0.31, 0.23], 0.50)
            };

            cv.stroke_bezier(
                p0,
                p1,
                p2,
                p3,
                width,
                dash,
                col,
                alpha,
                (from.id * 31 + to.id) as u32,
            );
        }
    }

    // 5. Hand-inked Node Medallions + Vector Iconography.
    for node in &map.nodes {
        let (cx, cy) = node_pos(node);
        let is_reach = reachable.contains(&node.id);
        let is_cur = current_node == Some(node.id);
        let is_sel = selected_node == Some(node.id);
        let is_past = node.depth <= current_depth && !node.visited && !is_cur;
        let alpha = if is_past { 0.40 } else { 1.0 };

        let fill = if is_sel {
            [0.95, 0.89, 0.72]
        } else if node.visited {
            [0.84, 0.80, 0.71]
        } else {
            [0.92, 0.89, 0.83]
        };
        let stroke = if is_sel {
            [0.48, 0.31, 0.06]
        } else if is_reach || is_cur {
            [0.54, 0.36, 0.09]
        } else {
            [0.26, 0.19, 0.13]
        };
        let stroke_w = if is_sel {
            3.6
        } else if is_reach {
            3.0
        } else {
            2.1
        };

        if is_cur {
            cv.stroke_circle(cx, cy, 32.0, 3.0, [0.54, 0.36, 0.09], 0.95);
        }

        draw_node_medallion(&mut cv, cx, cy, 1.0, &node.kind, fill, stroke, stroke_w, alpha);
    }

    // 6. Bottom 6-Item Legend Icons (same vector glyphs at 0.55× scale).
    let leg_fill = [0.92, 0.89, 0.83];
    let leg_ink = [0.26, 0.19, 0.13];
    let leg_icons = [
        LegendIcon::Skirmish,
        LegendIcon::Elite,
        LegendIcon::Shadow,
        LegendIcon::Shrine,
        LegendIcon::Exit,
        LegendIcon::Champion,
    ];
    for (idx, icon) in leg_icons.iter().enumerate() {
        let sc = if idx == 5 { 0.42 } else { 0.56 };
        draw_node_medallion_legend(&mut cv, LEGEND_XS[idx], LEGEND_Y, sc, *icon, leg_fill, leg_ink);
    }

    Image::new(
        Extent3d {
            width: CHART_W,
            height: CHART_H,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        cv.rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_node_medallion(
    cv: &mut Canvas,
    cx: f32,
    cy: f32,
    s: f32,
    kind: &NodeKind,
    fill: [f32; 3],
    stroke: [f32; 3],
    stroke_w: f32,
    alpha: f32,
) {
    let ink = [0.26, 0.19, 0.13];
    match kind {
        NodeKind::Skirmish { color, .. } => {
            cv.fill_circle(cx, cy, 23.0 * s, fill, alpha);
            cv.stroke_circle(cx, cy, 23.0 * s, stroke_w * s, stroke, alpha);
            draw_crossed_swords(cv, cx, cy, s, ink, alpha);
            draw_color_dot(cv, cx + 16.5 * s, cy - 16.5 * s, 5.8 * s, *color, alpha);
        }
        NodeKind::Elite { color, .. } => {
            cv.fill_circle(cx, cy, 26.0 * s, fill, alpha);
            cv.stroke_circle(cx, cy, 26.0 * s, stroke_w * s, stroke, alpha);
            cv.stroke_circle(cx, cy, 20.5 * s, 1.4 * s, ink, alpha * 0.9);
            draw_crown(cv, cx, cy, s, ink, alpha);
            draw_color_dot(cv, cx + 18.0 * s, cy - 18.0 * s, 6.0 * s, *color, alpha);
        }
        NodeKind::Shadow { .. } => {
            let dark_wash = [0.24, 0.19, 0.15];
            cv.fill_circle(cx, cy, 23.0 * s, dark_wash, alpha);
            cv.stroke_circle(cx, cy, 23.0 * s, stroke_w * s, stroke, alpha);
        }
        NodeKind::Shrine { .. } => {
            cv.fill_circle(cx, cy, 23.0 * s, fill, alpha);
            cv.stroke_circle(cx, cy, 23.0 * s, stroke_w * s, stroke, alpha);
            draw_flame(cv, cx, cy, s, ink, fill, alpha);
        }
        NodeKind::Exit => {
            let sz = 44.0 * s;
            cv.fill_round_rect(cx - sz * 0.5, cy - sz * 0.5, sz, sz, 6.0 * s, fill, alpha);
            cv.stroke_round_rect(
                cx - sz * 0.5,
                cy - sz * 0.5,
                sz,
                sz,
                6.0 * s,
                stroke_w * s,
                stroke,
                alpha,
            );
            draw_gate(cv, cx, cy, s, ink, alpha);
        }
        NodeKind::Champion { .. } => {
            cv.fill_octagon(cx, cy, 35.0 * s, fill, alpha);
            cv.stroke_octagon(cx, cy, 35.0 * s, stroke_w * s, stroke, alpha);
            cv.stroke_octagon(cx, cy, 28.5 * s, 1.5 * s, ink, alpha * 0.9);
            draw_star(cv, cx, cy, 14.5 * s, ink, alpha);
        }
    }
}

#[derive(Clone, Copy)]
enum LegendIcon {
    Skirmish,
    Elite,
    Shadow,
    Shrine,
    Exit,
    Champion,
}

fn draw_node_medallion_legend(
    cv: &mut Canvas,
    cx: f32,
    cy: f32,
    s: f32,
    icon: LegendIcon,
    fill: [f32; 3],
    ink: [f32; 3],
) {
    match icon {
        LegendIcon::Skirmish => {
            cv.fill_circle(cx, cy, 23.0 * s, fill, 1.0);
            cv.stroke_circle(cx, cy, 23.0 * s, 1.8, ink, 1.0);
            draw_crossed_swords(cv, cx, cy, s, ink, 1.0);
        }
        LegendIcon::Elite => {
            cv.fill_circle(cx, cy, 25.0 * s, fill, 1.0);
            cv.stroke_circle(cx, cy, 25.0 * s, 1.8, ink, 1.0);
            cv.stroke_circle(cx, cy, 19.5 * s, 1.1, ink, 0.9);
            draw_crown(cv, cx, cy, s, ink, 1.0);
        }
        LegendIcon::Shadow => {
            cv.fill_circle(cx, cy, 23.0 * s, [0.24, 0.19, 0.15], 1.0);
            cv.stroke_circle(cx, cy, 23.0 * s, 1.8, ink, 1.0);
        }
        LegendIcon::Shrine => {
            cv.fill_circle(cx, cy, 23.0 * s, fill, 1.0);
            cv.stroke_circle(cx, cy, 23.0 * s, 1.8, ink, 1.0);
            draw_flame(cv, cx, cy, s, ink, fill, 1.0);
        }
        LegendIcon::Exit => {
            let sz = 44.0 * s;
            cv.fill_round_rect(cx - sz * 0.5, cy - sz * 0.5, sz, sz, 4.0, fill, 1.0);
            cv.stroke_round_rect(cx - sz * 0.5, cy - sz * 0.5, sz, sz, 4.0, 1.8, ink, 1.0);
            draw_gate(cv, cx, cy, s, ink, 1.0);
        }
        LegendIcon::Champion => {
            cv.fill_octagon(cx, cy, 35.0 * s, fill, 1.0);
            cv.stroke_octagon(cx, cy, 35.0 * s, 1.8, ink, 1.0);
            cv.stroke_octagon(cx, cy, 28.0 * s, 1.1, ink, 0.9);
            draw_star(cv, cx, cy, 14.5 * s, ink, 1.0);
        }
    }
}

fn draw_color_dot(cv: &mut Canvas, cx: f32, cy: f32, r: f32, color: CardColor, alpha: f32) {
    let col = color.accent_srgb();
    cv.fill_circle(cx, cy, r, col, alpha);
    cv.stroke_circle(cx, cy, r, 1.5, [0.22, 0.16, 0.11], alpha);
}

fn draw_crossed_swords(cv: &mut Canvas, cx: f32, cy: f32, s: f32, col: [f32; 3], alpha: f32) {
    let w = (2.4 * s).max(1.4);
    cv.stroke_segment(cx - 8.5 * s, cy - 8.5 * s, cx + 8.5 * s, cy + 8.5 * s, w, col, alpha);
    cv.stroke_segment(cx + 8.5 * s, cy - 8.5 * s, cx - 8.5 * s, cy + 8.5 * s, w, col, alpha);
    // Crossguards near hilts.
    cv.stroke_segment(cx - 10.0 * s, cy - 3.0 * s, cx - 3.0 * s, cy - 10.0 * s, w, col, alpha);
    cv.stroke_segment(cx + 3.0 * s, cy - 10.0 * s, cx + 10.0 * s, cy - 3.0 * s, w, col, alpha);
}

fn draw_crown(cv: &mut Canvas, cx: f32, cy: f32, s: f32, col: [f32; 3], alpha: f32) {
    let pts = [
        (cx - 9.5 * s, cy + 5.5 * s),
        (cx - 9.5 * s, cy - 5.5 * s),
        (cx - 4.5 * s, cy - 0.5 * s),
        (cx, cy - 8.5 * s),
        (cx + 4.5 * s, cy - 0.5 * s),
        (cx + 9.5 * s, cy - 5.5 * s),
        (cx + 9.5 * s, cy + 5.5 * s),
    ];
    cv.fill_polygon(&pts, col, alpha);
}

fn draw_flame(
    cv: &mut Canvas,
    cx: f32,
    cy: f32,
    s: f32,
    ink: [f32; 3],
    inner: [f32; 3],
    alpha: f32,
) {
    let outer = [
        (cx, cy - 11.5 * s),
        (cx + 5.5 * s, cy - 4.0 * s),
        (cx + 6.5 * s, cy + 3.5 * s),
        (cx, cy + 10.5 * s),
        (cx - 6.5 * s, cy + 3.5 * s),
        (cx - 5.5 * s, cy - 4.0 * s),
    ];
    let core = [
        (cx, cy - 2.0 * s),
        (cx + 2.8 * s, cy + 2.5 * s),
        (cx, cy + 7.0 * s),
        (cx - 2.8 * s, cy + 2.5 * s),
    ];
    cv.fill_polygon(&outer, ink, alpha);
    cv.fill_polygon(&core, inner, alpha);
}

fn draw_gate(cv: &mut Canvas, cx: f32, cy: f32, s: f32, col: [f32; 3], alpha: f32) {
    let w = (2.3 * s).max(1.4);
    // Arch pillars & threshold.
    cv.stroke_segment(cx - 9.0 * s, cy + 11.0 * s, cx - 9.0 * s, cy - 1.0 * s, w, col, alpha);
    cv.stroke_segment(cx + 9.0 * s, cy + 11.0 * s, cx + 9.0 * s, cy - 1.0 * s, w, col, alpha);
    cv.stroke_segment(cx - 13.0 * s, cy + 11.0 * s, cx + 13.0 * s, cy + 11.0 * s, w, col, alpha);
    cv.stroke_segment(cx, cy - 10.0 * s, cx, cy + 11.0 * s, w * 0.85, col, alpha);
    // Arch crown (half-circle top).
    let segs = 12usize;
    let mut prev = (cx - 9.0 * s, cy - 1.0 * s);
    for i in 1..=segs {
        let ang = std::f32::consts::PI * (1.0 - i as f32 / segs as f32);
        let cur = (cx + ang.cos() * 9.0 * s, cy - 1.0 * s - ang.sin() * 9.0 * s);
        cv.stroke_segment(prev.0, prev.1, cur.0, cur.1, w, col, alpha);
        prev = cur;
    }
}

fn draw_star(cv: &mut Canvas, cx: f32, cy: f32, r_out: f32, col: [f32; 3], alpha: f32) {
    let r_in = r_out * 0.42;
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let r = if i % 2 == 0 { r_out } else { r_in };
        pts.push((cx + ang.cos() * r, cy + ang.sin() * r));
    }
    cv.fill_polygon(&pts, col, alpha);
}
