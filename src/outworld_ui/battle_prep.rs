//! Battle Prep & Post-Battle Tabletop (`src/outworld_ui/battle_prep.rs`) — Wave 2 Slice 4 seam.
//!
//! Renders the 5-lane walnut tabletop at strict `0.84×` scale (`188×264`):
//! - Enemy row (visible for Skirmish/Elite/Champion, `?` silhouettes for Hidden PvP Shadow)
//! - Player 5-lane persistent board (survivors, True-progress `◆◇◇` dots, armed `1 FIGHT` aura tabs)
//! - Right-hand Enemy / You / Drops sidebar + Post-Battle / Shrine result banner.

use bevy::prelude::*;

use crate::{
    card_ui::{CardArtEngine, CardFonts},
    layout::LANES,
    outworld::{
        AuraPlacement, ExpeditionPhase, MAX_EXPEDITION_HP, NodeKind, TRUE_FIGHTS_REQUIRED,
    },
    outworld_ui::{
        BRASS, BRASS_DIM, CARD_BOARD_H, CARD_BOARD_W, COBALT_ACCENT, CRIMSON_ACCENT,
        EMERALD_ACCENT, LEGENDARY_ORANGE, MUTED_TEXT, OBSIDIAN, OutworldCardTextureCache,
        OutworldSession, OutworldUiButton, PANEL_BG, PARCHMENT_TEXT, SLOT_BG, VIOLET_ACCENT,
        rarity_color, text_node,
    },
};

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

    // Left / Main 5-lane tabletop (1440px).
    parent
        .spawn(Node {
            width: Val::Px(1440.0),
            height: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(46.0), Val::Px(22.0)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|table| {
            // Optional Post-Battle or Shrine Result banner at top of tabletop.
            match &exp.phase {
                ExpeditionPhase::PostBattle(report) => {
                    table
                        .spawn((
                            Node {
                                width: Val::Px(1220.0),
                                padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.09, 0.22, 0.14, 0.96)),
                            BorderColor::all(EMERALD_ACCENT),
                        ))
                        .with_children(|b| {
                            let loot_str = if report.loot_added.is_empty() {
                                "no loot".to_string()
                            } else {
                                report
                                    .loot_added
                                    .iter()
                                    .map(|c| format!("{} ({})", c.card_id, c.rarity.label()))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            };
                            let lost_str = if report.destroyed.is_empty() {
                                "0 lost".to_string()
                            } else {
                                format!(
                                    "{} destroyed ({})",
                                    report.destroyed.len(),
                                    report
                                        .destroyed
                                        .iter()
                                        .map(|c| c.card_id.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            };
                            b.spawn(text_node(
                                format!(
                                    "{:?} · HP {}/{MAX_EXPEDITION_HP} · {} survived · {lost_str} · Loot: {loot_str}",
                                    report.outcome,
                                    report.hp_after,
                                    report.survivors.len()
                                ),
                                fonts.font(&fonts.serif_bold, 15.0),
                                PARCHMENT_TEXT,
                            ));
                        });
                }
                ExpeditionPhase::ShrineResolved { healed, hp_after } => {
                    table
                        .spawn((
                            Node {
                                width: Val::Px(1220.0),
                                padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                                border: UiRect::all(Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.09, 0.22, 0.14, 0.96)),
                            BorderColor::all(EMERALD_ACCENT),
                        ))
                        .with_children(|b| {
                            b.spawn(text_node(
                                format!(
                                    "SHRINE CAMPFIRE · Restored +{healed} HP (now {hp_after}/{MAX_EXPEDITION_HP}). Click Continue for Map."
                                ),
                                fonts.font(&fonts.serif_bold, 16.0),
                                PARCHMENT_TEXT,
                            ));
                        });
                }
                _ => {}
            }

            // Enemy Row: 5 lanes at strict 0.84× scale (188×264).
            table
                .spawn(Node {
                    width: Val::Px(1220.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    for lane in 0..LANES {
                        row.spawn((
                            Node {
                                width: Val::Px(CARD_BOARD_W),
                                height: Val::Px(CARD_BOARD_H),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(SLOT_BG),
                            BorderColor::all(if is_hidden_shadow {
                                VIOLET_ACCENT
                            } else {
                                BRASS_DIM
                            }),
                        ))
                        .with_children(|sock| {
                            if is_hidden_shadow {
                                sock.spawn(text_node(
                                    "?",
                                    fonts.font(&fonts.serif_bold, 54.0),
                                    VIOLET_ACCENT,
                                ));
                                sock.spawn(text_node(
                                    format!("Hidden Lane {}", lane + 1),
                                    fonts.font(&fonts.serif_regular, 13.0),
                                    MUTED_TEXT,
                                ));
                            } else if let Some(enc) = encounter
                                && let Some(front) = enc.lanes[lane].last()
                            {
                                if let Some(def) = session.def_named(&front.card_id) {
                                    let tmp = crate::outworld::CardInstance {
                                        id: 0,
                                        card_id: front.card_id.clone(),
                                        rarity: front.rarity,
                                        mark: front.mark,
                                        fights_survived: if front.is_true {
                                            TRUE_FIGHTS_REQUIRED
                                        } else {
                                            0
                                        },
                                        is_true: front.is_true,
                                        print_seed: 0,
                                    };
                                    let (pwr, hp) = tmp.effective_stats(def);
                                    let tex = cache.get_or_render(
                                        art,
                                        images,
                                        def,
                                        front.rarity,
                                        front.is_true,
                                        (pwr, hp),
                                    );
                                    sock.spawn((
                                        ImageNode::new(tex),
                                        Node {
                                            width: Val::Px(CARD_BOARD_W - 3.0),
                                            height: Val::Px(CARD_BOARD_H - 3.0),
                                            ..default()
                                        },
                                    ));
                                }
                                if enc.lanes[lane].len() > 1 {
                                    sock.spawn((
                                        Node {
                                            position_type: PositionType::Absolute,
                                            top: Val::Px(4.0),
                                            right: Val::Px(4.0),
                                            padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                                            ..default()
                                        },
                                        BackgroundColor(OBSIDIAN),
                                    ))
                                    .with_children(|pill| {
                                        pill.spawn(text_node(
                                            format!("+{} below", enc.lanes[lane].len() - 1),
                                            fonts.font(&fonts.serif_bold, 11.0),
                                            BRASS,
                                        ));
                                    });
                                }
                            } else {
                                sock.spawn(text_node(
                                    format!("Lane {} · open", lane + 1),
                                    fonts.font(&fonts.serif_regular, 14.0),
                                    MUTED_TEXT,
                                ));
                            }
                        });
                    }
                });

            // Brass midline divider.
            table.spawn((
                Node {
                    width: Val::Px(1220.0),
                    height: Val::Px(2.0),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
            ));

            // Your Persistent 5-Lane Board at strict 0.84× scale (188×264).
            table
                .spawn(Node {
                    width: Val::Px(1220.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    for lane in 0..LANES {
                        let stack = &exp.board[lane];
                        let armed_here: Vec<String> = exp
                            .armed_auras
                            .iter()
                            .filter(|a| a.placement == AuraPlacement::Lane(lane))
                            .map(|a| format!("{} · 1 FIGHT", a.aura.short_label()))
                            .collect();
                        let highlight = session.selected_hand_slot.is_some()
                            || session.selected_belt_slot.is_some();

                        row.spawn(Node {
                            width: Val::Px(CARD_BOARD_W),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(5.0),
                            ..default()
                        })
                        .with_children(|lane_col| {
                            // Armed lane aura tab(s) cleanly separated above/below card.
                            for label in &armed_here {
                                lane_col
                                    .spawn((
                                        Node {
                                            padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                                            border: UiRect::all(Val::Px(1.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.18, 0.14, 0.06, 0.94)),
                                        BorderColor::all(BRASS),
                                    ))
                                    .with_children(|t| {
                                        t.spawn(text_node(
                                            label.clone(),
                                            fonts.font(&fonts.symbols, 11.0),
                                            BRASS,
                                        ));
                                    });
                            }

                            lane_col
                                .spawn((
                                    Button,
                                    OutworldUiButton::ClickLane(lane),
                                    Node {
                                        width: Val::Px(CARD_BOARD_W),
                                        height: Val::Px(CARD_BOARD_H),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        border: UiRect::all(Val::Px(if highlight {
                                            2.5
                                        } else {
                                            1.5
                                        })),
                                        overflow: Overflow::clip(),
                                        ..default()
                                    },
                                    BackgroundColor(SLOT_BG),
                                    BorderColor::all(if highlight {
                                        LEGENDARY_ORANGE
                                    } else {
                                        BRASS
                                    }),
                                ))
                                .with_children(|sock| {
                                    if let Some(front) = stack.last() {
                                        if let Some(tex) = cache.get_or_render_instance(
                                            art,
                                            images,
                                            &session.defs,
                                            front,
                                        ) {
                                            sock.spawn((
                                                ImageNode::new(tex),
                                                Node {
                                                    width: Val::Px(CARD_BOARD_W - 3.0),
                                                    height: Val::Px(CARD_BOARD_H - 3.0),
                                                    ..default()
                                                },
                                            ));
                                        }
                                        // True-progress diamonds (`◆◇◇`) chip at bottom.
                                        let ticks = front.fights_survived.min(TRUE_FIGHTS_REQUIRED);
                                        let pips = if front.is_true {
                                            "★ TRUE".to_string()
                                        } else {
                                            format!(
                                                "{}{} ({}/{})",
                                                "◆".repeat(ticks as usize),
                                                "◇".repeat((TRUE_FIGHTS_REQUIRED - ticks) as usize),
                                                ticks,
                                                TRUE_FIGHTS_REQUIRED
                                            )
                                        };
                                        sock.spawn((
                                            Node {
                                                position_type: PositionType::Absolute,
                                                bottom: Val::Px(3.0),
                                                left: Val::Px(3.0),
                                                right: Val::Px(3.0),
                                                padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                                                justify_content: JustifyContent::Center,
                                                ..default()
                                            },
                                            BackgroundColor(Color::srgba(0.05, 0.04, 0.03, 0.90)),
                                        ))
                                        .with_children(|strip| {
                                            strip.spawn(text_node(
                                                pips,
                                                fonts.font(&fonts.symbols, 12.0),
                                                rarity_color(front.rarity),
                                            ));
                                        });
                                    } else {
                                        sock.spawn(text_node(
                                            format!("Lane {} · empty", lane + 1),
                                            fonts.font(&fonts.serif_regular, 14.0),
                                            MUTED_TEXT,
                                        ));
                                    }
                                });
                        });
                    }
                });
        });

    // Right sidebar (480px): Enemy info, Your board summary, Armed Belt Auras, Drop Odds.
    parent
        .spawn((
            Node {
                width: Val::Px(480.0),
                height: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(22.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                border: UiRect::left(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(OBSIDIAN),
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|side| {
            side.spawn((
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(14.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|en| {
                en.spawn(text_node(
                    "ENCOUNTER",
                    fonts.font(&fonts.serif_bold, 13.0),
                    BRASS,
                ));
                if let Some(n) = node {
                    let heading = match &n.kind {
                        NodeKind::Skirmish { encounter, .. }
                        | NodeKind::Elite { encounter, .. }
                        | NodeKind::Champion { encounter, .. } => encounter.name.clone(),
                        NodeKind::Shadow { .. } => "Hidden PvP Shadow".to_string(),
                        NodeKind::Shrine { .. } => "Campfire Shrine".to_string(),
                        NodeKind::Exit => "Exit Gate".to_string(),
                    };
                    en.spawn(text_node(
                        heading,
                        fonts.font(&fonts.serif_bold, 19.0),
                        PARCHMENT_TEXT,
                    ));
                    if let Some(odds) = n.kind.drop_odds() {
                        en.spawn(text_node(
                            format!(
                                "Drops: {:.0}% C · {:.1}% R · {:.2}% E · {:.2}% L",
                                odds.common_bps as f32 / 100.0,
                                odds.rare_bps as f32 / 100.0,
                                odds.epic_bps as f32 / 100.0,
                                odds.legendary_bps as f32 / 100.0
                            ),
                            fonts.font(&fonts.serif_regular, 13.0),
                            COBALT_ACCENT,
                        ));
                    }
                }
            });

            side.spawn((
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(14.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|you| {
                you.spawn(text_node(
                    "EXPEDITION STATUS",
                    fonts.font(&fonts.serif_bold, 13.0),
                    BRASS,
                ));
                you.spawn(text_node(
                    format!(
                        "Carry-over HP: {} / {MAX_EXPEDITION_HP}",
                        exp.hp
                    ),
                    fonts.font(&fonts.serif_bold, 16.0),
                    if exp.hp <= 6 {
                        CRIMSON_ACCENT
                    } else {
                        EMERALD_ACCENT
                    },
                ));
                you.spawn(text_node(
                    format!(
                        "Board Budget: {} / {}★ ({} units)",
                        exp.board_budget_used(&session.defs),
                        exp.tier_budget(),
                        exp.board_card_count()
                    ),
                    fonts.font(&fonts.serif_regular, 14.0),
                    PARCHMENT_TEXT,
                ));
                you.spawn(text_node(
                    format!("Armed Belt Auras: {} (burn on Fight)", exp.armed_auras.len()),
                    fonts.font(&fonts.serif_regular, 14.0),
                    BRASS,
                ));
                you.spawn(text_node(
                    "Surviving units stay on board & tick ★ True.",
                    fonts.font(&fonts.serif_regular, 13.0),
                    MUTED_TEXT,
                ));
                you.spawn(text_node(
                    "Fallen units are permanently destroyed.",
                    fonts.font(&fonts.serif_regular, 13.0),
                    CRIMSON_ACCENT,
                ));
            });
        });
}
