//! Outpost Screen (`src/outworld_ui/outpost.rs`) — Wave 2 Slice 3 seam.
//!
//! Displays Stash grid at strict `0.84×` scale (with Pack & Salvage controls and Recruit Kit `<4`
//! recovery), the 100% visible Depth 10 Outpost Champion panel, and the `84×84` Ink Press Aura shelf.

use bevy::prelude::*;

use crate::{
    card_ui::{CardArtEngine, CardFonts},
    cards::{AuraId, aura},
    outworld::{
        MAX_STASH_DISPLAY, RECRUIT_KIT_THRESHOLD, aura_ink_price,
    },
    outworld_ui::{
        AURA_TOKEN_SZ, BRASS, BRASS_DIM, CARD_BOARD_H, CARD_BOARD_W, CRIMSON_ACCENT, DARK_INK,
        EMERALD_ACCENT, MUTED_TEXT, OBSIDIAN, OutworldCardTextureCache, OutworldSession,
        OutworldUiButton, PANEL_BG, PARCHMENT_TEXT, SLOT_BG, rarity_color, text_node,
    },
};

pub fn build_outpost_body(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    // Left column (1320px): Stash grid (0.84× cards) + Extraction/Wipe banner + Recruit Kit button.
    parent
        .spawn(Node {
            width: Val::Px(1320.0),
            height: Val::Percent(100.0),
            padding: UiRect::all(Val::Px(24.0)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(14.0),
            ..default()
        })
        .with_children(|left| {
            // Header row: Stash count + Recruit Kit button when < 4 cards.
            left.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(text_node(
                    format!(
                        "Stash {}/{MAX_STASH_DISPLAY} · Click card to Pack · Recruit Kit if <{RECRUIT_KIT_THRESHOLD}",
                        session.state.stash.len()
                    ),
                    fonts.font(&fonts.serif_bold, 18.0),
                    PARCHMENT_TEXT,
                ));

                if session.state.recruit_kit_available() {
                    hdr.spawn((
                        Button,
                        OutworldUiButton::ClaimRecruitKit,
                        Node {
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            ..default()
                        },
                        BackgroundColor(EMERALD_ACCENT),
                        BorderColor::all(PARCHMENT_TEXT),
                    ))
                    .with_children(|btn| {
                        btn.spawn(text_node(
                            "Claim Free Common Recruit Kit (+4)",
                            fonts.font(&fonts.serif_bold, 14.0),
                            DARK_INK,
                        ));
                    });
                }
            });

            // Last extraction or wipe summary strip, if any.
            if let Some(summary) = &session.state.last_extraction {
                left.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.10, 0.24, 0.16, 0.90)),
                    BorderColor::all(EMERALD_ACCENT),
                ))
                .with_children(|b| {
                    b.spawn(text_node(
                        format!(
                            "EXTRACTED AT DEPTH {} · Banked {} cards & +{} Ink into Stash ({} HP left)",
                            summary.depth,
                            summary.cards_banked,
                            summary.ink_banked,
                            summary.hp_remaining
                        ),
                        fonts.font(&fonts.serif_bold, 15.0),
                        PARCHMENT_TEXT,
                    ));
                });
            } else if let Some(wipe) = &session.state.last_wipe {
                left.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.26, 0.08, 0.08, 0.92)),
                    BorderColor::all(CRIMSON_ACCENT),
                ))
                .with_children(|b| {
                    let rescued = wipe
                        .safe_slot_rescued
                        .as_ref()
                        .map_or("none".to_string(), |c| c.card_id.clone());
                    b.spawn(text_node(
                        format!(
                            "WIPED AT DEPTH {} ({}) · Lost {} cards · Safe Slot #1 rescued: {rescued}",
                            wipe.depth, wipe.encounter_name, wipe.cards_lost
                        ),
                        fonts.font(&fonts.serif_bold, 15.0),
                        PARCHMENT_TEXT,
                    ));
                });
            }

            // Stash grid at strict 0.84× scale (188×264), showing up to 12 cards cleanly in 2 rows × 6 cols.
            left.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(18.0),
                row_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|grid| {
                for card in session.state.stash.iter().take(12) {
                    grid.spawn(Node {
                        width: Val::Px(CARD_BOARD_W),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|tile| {
                        tile.spawn((
                            Button,
                            OutworldUiButton::PackCard(card.id),
                            Node {
                                width: Val::Px(CARD_BOARD_W),
                                height: Val::Px(CARD_BOARD_H),
                                border: UiRect::all(Val::Px(1.5)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(SLOT_BG),
                            BorderColor::all(rarity_color(card.rarity)),
                        ))
                        .with_children(|cbox| {
                            if let Some(tex) =
                                cache.get_or_render_instance(art, images, &session.defs, card)
                            {
                                cbox.spawn((
                                    ImageNode::new(tex),
                                    Node {
                                        width: Val::Px(CARD_BOARD_W - 3.0),
                                        height: Val::Px(CARD_BOARD_H - 3.0),
                                        ..default()
                                    },
                                ));
                            }
                            let mut badge = card.rarity.label().to_string();
                            if card.is_true {
                                badge.push_str(" · ★ TRUE");
                            }
                            if let Some(m) = card.mark {
                                badge.push_str(" · ");
                                badge.push_str(m.label());
                            }
                            cbox.spawn((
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
                                    badge,
                                    fonts.font(&fonts.serif_bold, 12.0),
                                    rarity_color(card.rarity),
                                ));
                            });
                        });

                        // Salvage chip below card.
                        tile.spawn((
                            Button,
                            OutworldUiButton::SalvageCard(card.id),
                            Node {
                                width: Val::Px(CARD_BOARD_W),
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(PANEL_BG),
                            BorderColor::all(BRASS_DIM),
                        ))
                        .with_children(|sal| {
                            sal.spawn(text_node(
                                format!("Salvage +{} Ink", card.rarity.salvage_ink()),
                                fonts.font(&fonts.serif_regular, 12.0),
                                MUTED_TEXT,
                            ));
                        });
                    });
                }
            });
        });

    // Right sidebar (600px): 100% visible Depth 10 Outpost Champion + Ink Press (84×84 tokens).
    parent
        .spawn((
            Node {
                width: Val::Px(600.0),
                height: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(22.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(18.0),
                border: UiRect::left(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(OBSIDIAN),
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|right| {
            // Visible Depth 10 Outpost Champion card.
            let champ = &session.state.active_champion;
            right
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(16.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS),
                ))
                .with_children(|box_el| {
                    box_el.spawn(text_node(
                        "OUTPOST CHAMPION · DEPTH 10 (100% VISIBLE)",
                        fonts.font(&fonts.serif_bold, 13.0),
                        BRASS,
                    ));
                    box_el.spawn(text_node(
                        champ.name.clone(),
                        fonts.font(&fonts.serif_bold, 22.0),
                        PARCHMENT_TEXT,
                    ));
                    box_el.spawn(text_node(
                        champ.title.clone(),
                        fonts.font(&fonts.serif_regular, 14.0),
                        MUTED_TEXT,
                    ));

                    for (l, stack) in champ.board.lanes.iter().enumerate() {
                        let summary = if stack.is_empty() {
                            "open lane".to_string()
                        } else {
                            stack
                                .iter()
                                .rev()
                                .map(|u| {
                                    let star = if u.is_true { "★ " } else { "" };
                                    let mark = u
                                        .mark
                                        .map(|m| format!(" [{}]", m.label()))
                                        .unwrap_or_default();
                                    format!("{star}{} ({}){mark}", u.card_id, u.rarity.label())
                                })
                                .collect::<Vec<_>>()
                                .join(" + ")
                        };
                        box_el.spawn(text_node(
                            format!("L{}: {summary}", l + 1),
                            fonts.font(&fonts.serif_regular, 14.0),
                            PARCHMENT_TEXT,
                        ));
                    }
                    box_el.spawn(text_node(
                        "Crown Loot: 10% C · 35% R · 52% E · 3.0% L + 25 Ink",
                        fonts.font(&fonts.serif_bold, 13.0),
                        BRASS,
                    ));
                });

            // Ink Press: uniform 84×84 square Aura Relic tokens.
            right
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(16.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|press| {
                    press.spawn(text_node(
                        format!(
                            "INK PRESS · Consumable Auras (1 fight) · {} Ink",
                            session.state.ink
                        ),
                        fonts.font(&fonts.serif_bold, 14.0),
                        BRASS,
                    ));
                    press
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(14.0),
                            row_gap: Val::Px(12.0),
                            ..default()
                        })
                        .with_children(|row| {
                            let all = [
                                AuraId::Shield,
                                AuraId::Thorns,
                                AuraId::Hex,
                                AuraId::Armor,
                                AuraId::Vengeance,
                            ];
                            for id in all {
                                let def = aura(id);
                                let price = aura_ink_price(id);
                                let affordable = session.state.ink >= price;
                                let glyph = if matches!(def.kind, crate::cards::AuraKind::Lane) {
                                    "◈"
                                } else {
                                    "✦"
                                };
                                row.spawn((
                                    Button,
                                    OutworldUiButton::BuyAura(id),
                                    Node {
                                        width: Val::Px(AURA_TOKEN_SZ),
                                        height: Val::Px(AURA_TOKEN_SZ),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        border: UiRect::all(Val::Px(1.5)),
                                        ..default()
                                    },
                                    BackgroundColor(SLOT_BG),
                                    BorderColor::all(if affordable { BRASS } else { BRASS_DIM }),
                                ))
                                .with_children(|tok| {
                                    tok.spawn(text_node(
                                        glyph,
                                        fonts.font(&fonts.symbols, 18.0),
                                        BRASS,
                                    ));
                                    tok.spawn(text_node(
                                        def.name,
                                        fonts.font(&fonts.serif_bold, 12.0),
                                        PARCHMENT_TEXT,
                                    ));
                                    tok.spawn(text_node(
                                        format!("{price} Ink"),
                                        fonts.font(&fonts.serif_bold, 12.0),
                                        if affordable {
                                            EMERALD_ACCENT
                                        } else {
                                            MUTED_TEXT
                                        },
                                    ));
                                });
                            }
                        });
                });
        });
}
