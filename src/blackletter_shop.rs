//! Modular 16:9 Blackletter Shop UI (`42.1% | 15.8% | 42.1%`, `makscee/games#58`).
//!
//! Preparation and shop layout:
//! - Left (`42.1%`): `Your Board` 3×3 grid (`244×303px` cards at `1920×1080`, `240:298` aspect)
//! - Center (`15.8%`): Vertical brass `aside` spine (brass rules + center diamonds, round and length selector,
//!   Lives hearts, Gold coin + amount, `Fight` CTA, `Champion` preview toggle)
//! - Right (`42.1%`): `The Merchant` `2×2 / 3+2` grid (4 cards R1–R2, 5 cards R3+), `Reroll 1g` +
//!   whole-shop `Freeze shop` buttons, contextual notice + action buttons, drag-only Sell drop zone.
//!   No Reserve Bench placement is rendered in the Shop UI.

use bevy::{prelude::*, text::LineBreak};

use crate::{
    card_ui::CardFonts,
    grid_combat::Side,
    grid_run::{
        BUY_COST, MAX_GOLD_CARRYOVER, OwnedSlot, R8_MAX_ATTEMPTS, R8_RETRY_STIPEND, REROLL_COST,
        RunStatus,
    },
    grid_tabletop::{
        BRASS, BRASS_DIM, BRASS_HI, CRIMSON, CRIMSON_LIFE, DARK_INDIGO_BTN, DARK_INDIGO_PANEL,
        DARK_INDIGO_SUB, DragSource, GridButton, GridTableState, ICE_ACTIVE_BG, ICE_ACTIVE_BORDER,
        ICE_TEXT, INK_HAIR, INK_LINE, INK_MUTED, IVORY, IVORY_SOFT, PALE_TEXT, SELL_BG, SOLAR,
        TablePhase, clear_children, spawn_sym_text, unlocked_tier_label,
    },
    layout::DESIGN_W,
    table::{CARD_ASPECT_H, CARD_ASPECT_W},
};

// ---------------------------------------------------------------------------
// Exact 1920×1080 Shop 42.1% | 15.8% | 42.1% Layout Budget
// ---------------------------------------------------------------------------

pub(crate) const SHOP_OUTER_PAD_X: f32 = 32.0;
#[cfg(test)]
pub(crate) const SHOP_INNER_W: f32 = DESIGN_W - 2.0 * SHOP_OUTER_PAD_X; // 1856px

pub(crate) const SHOP_LEFT_X: f32 = SHOP_OUTER_PAD_X; // 32px
pub(crate) const SHOP_LEFT_W: f32 = 782.0; // 42.13% of 1856
pub(crate) const SHOP_CENTER_X: f32 = SHOP_LEFT_X + SHOP_LEFT_W; // 814px
pub(crate) const SHOP_CENTER_W: f32 = 292.0; // 15.73% of 1856
pub(crate) const SHOP_RIGHT_X: f32 = SHOP_CENTER_X + SHOP_CENTER_W; // 1106px
pub(crate) const SHOP_RIGHT_W: f32 = 782.0; // 42.13% of 1856

pub(crate) const SHOP_HEADER_TOP: f32 = 14.0;
pub(crate) const SHOP_HEADER_H: f32 = 72.0;
pub(crate) const SHOP_GRID_TOP: f32 = 96.0;

/// Generous `244×303px` cards at `1920×1080` matching the Blackletter `240:298` ratio.
pub(crate) const SHOP_CARD_W: f32 = 244.0;
pub(crate) const SHOP_CARD_H: f32 = SHOP_CARD_W * CARD_ASPECT_H / CARD_ASPECT_W; // 302.9667px
pub(crate) const SHOP_BOARD_GAP_X: f32 = 20.0;
pub(crate) const SHOP_BOARD_GAP_Y: f32 = 18.0;

pub(crate) const SHOP_OFFER_GAP_X: f32 = 20.0;
pub(crate) const SHOP_OFFER_ROW_GAP: f32 = 24.0;

pub(crate) const SHOP_COMMANDS_TOP: f32 =
    SHOP_GRID_TOP + 2.0 * SHOP_CARD_H + SHOP_OFFER_ROW_GAP + 24.0; // ~750px
pub(crate) const SHOP_COMMANDS_H: f32 = 68.0;
#[cfg(test)]
pub(crate) const SHOP_NOTICE_TOP: f32 = SHOP_COMMANDS_TOP + SHOP_COMMANDS_H + 18.0; // ~836px
pub(crate) const SHOP_NOTICE_H: f32 = 208.0;

pub(crate) const SHOP_SELL_LEFT: f32 = SHOP_RIGHT_X + 16.0;
pub(crate) const SHOP_SELL_TOP: f32 = SHOP_COMMANDS_TOP;
pub(crate) const SHOP_SELL_W: f32 = SHOP_RIGHT_W - 32.0;
pub(crate) const SHOP_SELL_H: f32 = 104.0;

// ---------------------------------------------------------------------------
// Geometry Helpers
// ---------------------------------------------------------------------------

/// Design-space center `(x, y)` of slot `0..9` on `Side` during Shop / Champion Preview.
pub(crate) fn shop_board_slot_center(side: Side, slot: usize) -> Vec2 {
    let row = slot / 3;
    let col = slot % 3;
    let vis_col = match side {
        Side::You => col,
        Side::Enemy => 2 - col, // Mirrored for Champion preview
    };
    let total_w = 3.0 * SHOP_CARD_W + 2.0 * SHOP_BOARD_GAP_X; // 772px
    let col_x0 = match side {
        Side::You => SHOP_LEFT_X + (SHOP_LEFT_W - total_w) * 0.5,
        Side::Enemy => SHOP_RIGHT_X + (SHOP_RIGHT_W - total_w) * 0.5,
    };
    Vec2::new(
        col_x0 + SHOP_CARD_W * 0.5 + vis_col as f32 * (SHOP_CARD_W + SHOP_BOARD_GAP_X),
        SHOP_GRID_TOP + SHOP_CARD_H * 0.5 + row as f32 * (SHOP_CARD_H + SHOP_BOARD_GAP_Y),
    )
}

/// Design-space center `(x, y)` of merchant offer `idx` (`0..total`, 4 on R1–R2, 5 on R3+).
pub(crate) fn shop_offer_slot_center(idx: usize, total_slots: usize) -> Vec2 {
    let row2_count = total_slots.saturating_sub(3).clamp(1, 2);
    let (row, col, count) = if total_slots == 4 {
        (idx / 2, idx % 2, 2)
    } else if idx < 3 {
        (0, idx, total_slots.clamp(1, 3))
    } else {
        (1, idx - 3, row2_count)
    };
    let row_w = count as f32 * SHOP_CARD_W + (count - 1) as f32 * SHOP_OFFER_GAP_X;
    let x0 = SHOP_RIGHT_X + (SHOP_RIGHT_W - row_w) * 0.5;
    Vec2::new(
        x0 + SHOP_CARD_W * 0.5 + col as f32 * (SHOP_CARD_W + SHOP_OFFER_GAP_X),
        SHOP_GRID_TOP + SHOP_CARD_H * 0.5 + row as f32 * (SHOP_CARD_H + SHOP_OFFER_ROW_GAP),
    )
}

pub(crate) fn in_shop_sell_banner(p: Vec2) -> bool {
    p.x >= SHOP_SELL_LEFT
        && p.x <= SHOP_SELL_LEFT + SHOP_SELL_W
        && p.y >= SHOP_SELL_TOP
        && p.y <= SHOP_SELL_TOP + SHOP_SELL_H
}

// ---------------------------------------------------------------------------
// Shop UI Components
// ---------------------------------------------------------------------------

#[derive(Component)]
pub(crate) struct ShopShellRoot;

#[derive(Component)]
pub(crate) struct ShopSpineBody;

#[derive(Component)]
pub(crate) struct ShopRightTitleText;

#[derive(Component)]
pub(crate) struct ShopMerchantControlsRoot;

#[derive(Component)]
pub(crate) struct ShopCommandsBody;

#[derive(Component)]
pub(crate) struct ShopNoticeBody;

#[derive(Component)]
pub(crate) struct ShopSellBannerNode;

#[derive(Component)]
pub(crate) struct ShopSellBannerText;

// ---------------------------------------------------------------------------
// Ornamental Helpers
// ---------------------------------------------------------------------------

fn spawn_section_heading(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    left: f32,
    width: f32,
    title: &str,
    marker: Option<ShopRightTitleText>,
) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(left),
                top: Val::Px(SHOP_HEADER_TOP),
                width: Val::Px(width),
                height: Val::Px(SHOP_HEADER_H),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(16.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|h| {
            // Left hairline + brass diamond cap
            h.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(1.5),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
                Pickable::IGNORE,
            ));
            spawn_sym_text(h, "◆", fonts, 13.0, BRASS, true, false);

            let mut title_cmd = h.spawn((
                Text::new(title.to_string()),
                fonts.font(&fonts.blackletter, 46.0),
                TextColor(IVORY_SOFT),
                TextLayout::new_with_linebreak(LineBreak::NoWrap),
            ));
            if let Some(m) = marker {
                title_cmd.insert(m);
            }

            spawn_sym_text(h, "◆", fonts, 13.0, BRASS, true, false);
            h.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(1.5),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_vertical_brass_rule(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    flex_grow: f32,
    min_h: f32,
) {
    parent
        .spawn((
            Node {
                width: Val::Px(24.0),
                flex_grow,
                min_height: Val::Px(min_h),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|r| {
            r.spawn((
                Node {
                    width: Val::Px(1.5),
                    flex_grow: 1.0,
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
                Pickable::IGNORE,
            ));
            spawn_sym_text(r, "◇", fonts, 15.0, BRASS, true, false);
            r.spawn((
                Node {
                    width: Val::Px(1.5),
                    flex_grow: 1.0,
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
                Pickable::IGNORE,
            ));
        });
}

fn shop_message(state: &GridTableState, message: &str) -> String {
    // Engine messages use zero-based slots and catalog ids. Keep the actual outcome.
    let mut text = message
        .replace("Shop slot", "Board slot")
        .replace("granted next-battle Ward to slot", "gave Ward to slot")
        .replace(" (fizzled)", "");
    if let Some((effect, detail)) = text.rsplit_once(" (")
        && (detail.starts_with("returned ") || detail.ends_with(" synthetic)."))
    {
        text = format!("{effect}.");
    }
    for i in 0..state.run.grid.len() {
        text = text.replace(&format!("slot {i}"), &format!("slot #{}", i + 1));
    }
    text.split_inclusive(|c: char| !c.is_alphanumeric() && c != '_')
        .map(|part| {
            let id = part.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
            state.run.catalog.card(id).map_or_else(
                || part.to_string(),
                |d| format!("{}{}", d.name, &part[id.len()..]),
            )
        })
        .collect()
}

fn outline(center: Vec2, thickness: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(center.x - SHOP_CARD_W * 0.5 - 5.),
        top: px(center.y - SHOP_CARD_H * 0.5 - 5.),
        width: px(SHOP_CARD_W + 10.),
        height: px(SHOP_CARD_H + 10.),
        border: UiRect::all(px(thickness)),
        border_radius: BorderRadius::all(px(12)),
        ..default()
    }
}

#[derive(Component)]
pub(crate) struct GildBurst;

pub(crate) fn animate_gild(
    state: Res<GridTableState>,
    mut bursts: Query<(&mut BackgroundColor, &mut BorderColor, &mut UiTransform), With<GildBurst>>,
) {
    for (mut bg, mut edge, mut transform) in &mut bursts {
        let time = state.gild_flash.map_or(1., |(_, t)| (t / 0.48).min(1.));
        let pulse = (1. - time).powi(2);
        transform.scale = Vec2::splat(1. + 0.08 * time);
        bg.0 = BRASS_HI.with_alpha(0.65 * pulse);
        *edge = BorderColor::all(IVORY.with_alpha(pulse));
    }
}

pub(crate) fn shop_highlights(ov: &mut ChildSpawnerCommands, state: &GridTableState) {
    if state.champion_inspect {
        return;
    }
    let source = state
        .drag
        .as_ref()
        .filter(|d| d.moved)
        .map(|d| d.source)
        .or(state.selected_shop_slot);
    let matching = match source {
        Some(DragSource::Shop(index)) if state.run.gold >= BUY_COST => state
            .run
            .shop
            .get(index)
            .and_then(Option::as_ref)
            .map(|o| o.card_id.as_str()),
        Some(DragSource::Owned(slot)) => state
            .run
            .get_owned(slot)
            .filter(|c| !c.is_golden())
            .map(|c| c.card_id.as_str()),
        _ => None,
    };
    for (slot, card) in state.run.grid.iter().enumerate() {
        let center = shop_board_slot_center(Side::You, slot);
        let selected = source == Some(DragSource::Owned(OwnedSlot::Grid(slot)));
        if selected {
            ov.spawn((
                outline(center, 5.),
                BorderColor::all(ICE_TEXT),
                GlobalZIndex(14),
                Pickable::IGNORE,
            ));
        }
        if !selected
            && card
                .as_ref()
                .is_some_and(|c| !c.is_golden() && matching == Some(c.card_id.as_str()))
        {
            ov.spawn((
                outline(center, 2.),
                BorderColor::all(BRASS_HI),
                GlobalZIndex(11),
                Pickable::IGNORE,
            ));
        }
        if state.gild_flash.is_some_and(|(i, _)| i == slot) {
            ov.spawn((
                outline(center, 6.),
                BorderColor::all(IVORY),
                BackgroundColor(BRASS_HI.with_alpha(0.5)),
                GildBurst,
                GlobalZIndex(13),
                Pickable::IGNORE,
            ));
        }
    }
    for (index, offer) in state.run.shop.iter().enumerate() {
        if offer.as_ref().is_some_and(|o| o.frozen) {
            let center = shop_offer_slot_center(index, state.run.shop.len());
            ov.spawn((
                outline(center, 3.),
                BorderColor::all(ICE_ACTIVE_BORDER),
                BackgroundColor(ICE_TEXT.with_alpha(0.055)),
                GlobalZIndex(10),
                Pickable::IGNORE,
            ));
        }
    }
}

// ---------------------------------------------------------------------------
// Shop Shell Spawn
// ---------------------------------------------------------------------------

pub(crate) fn spawn_shop_shell(root: &mut ChildSpawnerCommands, fonts: &CardFonts) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(DESIGN_W),
            height: Val::Px(1080.0),
            ..default()
        },
        Pickable::IGNORE,
        ShopShellRoot,
    ))
    .with_children(|shop| {
        // Left Header: Your Board
        spawn_section_heading(shop, fonts, SHOP_LEFT_X, SHOP_LEFT_W, "Your Board", None);

        // Right Header: The Merchant (switches dynamically to Today's Champion on toggle)
        spawn_section_heading(
            shop,
            fonts,
            SHOP_RIGHT_X,
            SHOP_RIGHT_W,
            "The Merchant",
            Some(ShopRightTitleText),
        );

        // Center Spine (`aside`, 15.8%): vertical brass rules, round and length selector, Lives, Gold, Fight, Champion
        shop.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(SHOP_CENTER_X),
                top: Val::Px(32.0),
                width: Val::Px(SHOP_CENTER_W),
                height: Val::Px(1016.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: Val::Px(10.0),
                padding: UiRect::vertical(Val::Px(8.0)),
                ..default()
            },
            Pickable::IGNORE,
            ShopSpineBody,
        ));

        // Right Lower Controls Container (hidden when Champion preview is toggled on)
        shop.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(SHOP_RIGHT_X),
                top: Val::Px(SHOP_COMMANDS_TOP),
                width: Val::Px(SHOP_RIGHT_W),
                height: Val::Px(SHOP_COMMANDS_H + 18.0 + SHOP_NOTICE_H),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(18.0),
                ..default()
            },
            Pickable::IGNORE,
            ShopMerchantControlsRoot,
        ))
        .with_children(|mc| {
            // Reroll 1g + Freeze shop buttons
            mc.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(SHOP_COMMANDS_H),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(22.0),
                    ..default()
                },
                Pickable::IGNORE,
                ShopCommandsBody,
            ));

            // Contextual Notice + Action Buttons (.notice)
            mc.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(SHOP_NOTICE_H),
                    padding: UiRect::new(
                        Val::Px(16.0),
                        Val::Px(16.0),
                        Val::Px(16.0),
                        Val::Px(10.0),
                    ),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::FlexStart,
                    row_gap: Val::Px(12.0),
                    border: UiRect::top(Val::Px(1.5)),
                    ..default()
                },
                BorderColor::all(INK_HAIR),
                Pickable::IGNORE,
                ShopNoticeBody,
            ));
        });

        // Drag-only Sell Drop Zone over Merchant lower controls
        shop.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(SHOP_SELL_LEFT),
                top: Val::Px(SHOP_SELL_TOP),
                width: Val::Px(SHOP_SELL_W),
                height: Val::Px(SHOP_SELL_H),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(2.5)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(SELL_BG),
            BorderColor::all(CRIMSON),
            GlobalZIndex(25),
            ShopSellBannerNode,
        ))
        .with_children(|s| {
            s.spawn((
                Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                ShopSellBannerText,
            ));
        });
    });
}

// ---------------------------------------------------------------------------
// Shop HUD Sync
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_shop_hud(
    commands: &mut Commands,
    state: &GridTableState,
    fonts: &CardFonts,
    shell_node: &mut Node,
    merchant_controls_node: &mut Node,
    sell_banner_node: &mut Node,
    right_title: &mut Text,
    spine: (Entity, Option<&Children>),
    commands_body: (Entity, Option<&Children>),
    notice_body: (Entity, Option<&Children>),
    sell_text: (Entity, Option<&Children>),
) {
    let is_shop = state.phase == TablePhase::Prep;
    shell_node.display = if is_shop {
        Display::Flex
    } else {
        Display::None
    };
    if !is_shop {
        sell_banner_node.display = Display::None;
        return;
    }

    // 1. Right Column Title
    right_title.0 = if state.champion_inspect {
        format!("Round {} Champion", state.run.final_round)
    } else {
        "Merchant  ·  3g each".to_string()
    };

    merchant_controls_node.display = if state.champion_inspect {
        Display::None
    } else {
        Display::Flex
    };

    // 2. Center Spine (`aside`): Brass rules, round and length selector, Lives, Gold, Fight, Champion toggle
    clear_children(commands, spine.1);
    commands.entity(spine.0).with_children(|aside| {
        spawn_vertical_brass_rule(aside, fonts, 1.0, 32.0);

        spawn_sym_text(
            aside,
            &format!("ROUND {} / {}", state.run.round, state.run.final_round),
            fonts,
            20.0,
            PALE_TEXT,
            true,
            false,
        );

        spawn_sym_text(
            aside,
            unlocked_tier_label(state.run.round),
            fonts,
            24.,
            BRASS_HI,
            true,
            false,
        );
        if state.run.round == 1
            && state.run.gold == 6
            && state.run.grid.iter().all(Option::is_none)
            && !state.champion_inspect
        {
            spawn_sym_text(aside, "Run length", fonts, 18., PALE_TEXT, false, false);
            aside
                .spawn(Node {
                    column_gap: px(5.),
                    ..default()
                })
                .with_children(|row| {
                    for n in arena_of_ideas::campaign::LENGTHS {
                        let active = n == state.run.final_round;
                        spawn_action_btn(
                            row,
                            fonts,
                            &n.to_string(),
                            GridButton::Length(n),
                            if active { BRASS_HI } else { INK_LINE },
                            if active { BRASS_HI } else { DARK_INDIGO_BTN },
                            if active { DARK_INDIGO_BTN } else { IVORY },
                        );
                    }
                });
        }
        // Lives hearts
        let hearts = if state.run.lives > 0 {
            vec!["♥"; state.run.lives as usize].join(" ")
        } else {
            "0".to_string()
        };
        spawn_sym_text(aside, &hearts, fonts, 32.0, CRIMSON_LIFE, true, false);
        if state.run.round == state.run.final_round && state.run.r8_attempts > 0 {
            spawn_sym_text(
                aside,
                &format!(
                    "Attempt {}/{} ({}g retry)",
                    state.run.r8_attempts + 1,
                    R8_MAX_ATTEMPTS,
                    R8_RETRY_STIPEND
                ),
                fonts,
                13.0,
                SOLAR,
                true,
                false,
            );
        }

        spawn_vertical_brass_rule(aside, fonts, 0.45, 28.0);

        spawn_sym_text(aside, "GOLD", fonts, 20.0, PALE_TEXT, true, false);

        // Gold coin + amount
        aside
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(10.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|g| {
                g.spawn((
                    Node {
                        width: Val::Px(32.0),
                        height: Val::Px(32.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.55, 0.37, 0.14)),
                    BorderColor::all(BRASS_HI),
                    Pickable::IGNORE,
                ))
                .with_children(|coin| {
                    spawn_sym_text(coin, "●", fonts, 14.0, BRASS_HI, true, false);
                });
                spawn_sym_text(
                    g,
                    &format!("{}", state.run.gold),
                    fonts,
                    48.0,
                    BRASS_HI,
                    true,
                    false,
                );
            });

        if state.run.shop_bonus_gold_earned > 0 {
            spawn_sym_text(
                aside,
                &format!("+{} from cards", state.run.shop_bonus_gold_earned),
                fonts,
                18.,
                BRASS_HI,
                true,
                false,
            );
        }
        let carry = state.run.gold.min(MAX_GOLD_CARRYOVER);
        spawn_sym_text(
            aside,
            &format!("{carry} saved · {} expires", state.run.gold - carry),
            fonts,
            19.,
            PALE_TEXT,
            false,
            false,
        );

        spawn_vertical_brass_rule(aside, fonts, 0.35, 22.0);

        let empty = state.run.grid.iter().all(Option::is_none);
        if state.drag.as_ref().is_some_and(|d| d.moved) {
            spawn_sym_text(aside, "Choose a space", fonts, 24., BRASS_HI, true, false);
        } else if empty {
            spawn_sym_text(aside, "Buy a card  →", fonts, 27., BRASS_HI, true, false);
        } else if !(state.champion_inspect && state.run.round < state.run.final_round) {
            aside
                .spawn((
                    Button,
                    Node {
                        width: Val::Px(216.0),
                        height: px(78),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![
                        ColorStop::auto(Color::srgb_u8(251, 218, 148)),
                        ColorStop::auto(Color::srgb_u8(196, 145, 73)),
                    ])),
                    BorderColor::all(BRASS_HI),
                    GridButton::Fight,
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new("Fight"),
                        fonts.font(&fonts.blackletter, 42.),
                        TextColor(Color::srgb_u8(33, 24, 24)),
                    ));
                });
        }
        // Champion Preview Toggle
        aside
            .spawn((
                Button,
                Node {
                    width: Val::Px(216.0),
                    height: Val::Px(44.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(if state.champion_inspect {
                    Color::srgb(0.16, 0.14, 0.24)
                } else {
                    DARK_INDIGO_BTN
                }),
                BorderColor::all(if state.champion_inspect {
                    BRASS_HI
                } else {
                    INK_LINE
                }),
                GridButton::ToggleChampion,
            ))
            .with_children(|btn| {
                let lbl = if state.champion_inspect {
                    "◀  Back to Shop"
                } else {
                    "Scout Champion"
                };
                spawn_sym_text(
                    btn,
                    lbl,
                    fonts,
                    16.5,
                    if state.champion_inspect {
                        BRASS_HI
                    } else {
                        PALE_TEXT
                    },
                    true,
                    false,
                );
            });

        spawn_action_btn(
            aside,
            fonts,
            "Codex   B",
            GridButton::Codex,
            INK_LINE,
            DARK_INDIGO_BTN,
            BRASS_HI,
        );
        spawn_action_btn(
            aside,
            fonts,
            if state.order {
                "Hide order"
            } else {
                "Reveal order"
            },
            GridButton::Order,
            INK_LINE,
            DARK_INDIGO_BTN,
            IVORY,
        );
        spawn_action_btn(
            aside,
            fonts,
            "Guide & settings   H",
            GridButton::Guide,
            INK_LINE,
            DARK_INDIGO_BTN,
            IVORY,
        );
        if state.undo_sale.is_some() {
            spawn_action_btn(
                aside,
                fonts,
                "Undo trade",
                GridButton::UndoSale,
                BRASS_HI,
                DARK_INDIGO_BTN,
                BRASS_HI,
            );
        }
        spawn_vertical_brass_rule(aside, fonts, 1.0, 28.0);
    });

    // 3. Merchant Commands Row (`Reroll 1g` + `Freeze shop`)
    clear_children(commands, commands_body.1);
    let can_reroll = state.run.gold >= REROLL_COST
        && (state.run.gold > BUY_COST || state.run.grid.iter().any(Option::is_some))
        && state.run.status == RunStatus::InProgress;
    let has_offers = state.run.shop.iter().any(Option::is_some);
    let shop_frozen = state.run.is_shop_frozen();

    commands.entity(commands_body.0).with_children(|row| {
        if state.sell_banner_visible() {
            return;
        }
        // Reroll button
        row.spawn((
            Button,
            Node {
                width: Val::Px(320.0),
                height: Val::Px(SHOP_COMMANDS_H),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(1.8)),
                ..default()
            },
            BackgroundColor(if can_reroll {
                DARK_INDIGO_SUB
            } else {
                Color::srgba(0.04, 0.05, 0.09, 0.55)
            }),
            BorderColor::all(if can_reroll { INK_LINE } else { INK_HAIR }),
            GridButton::Reroll,
        ))
        .with_children(|btn| {
            let fg = if can_reroll { IVORY_SOFT } else { INK_MUTED };
            spawn_sym_text(
                btn,
                if shop_frozen {
                    "Thaw & reroll"
                } else {
                    "↻  Reroll"
                },
                fonts,
                24.0,
                fg,
                true,
                false,
            );
            spawn_sym_text(
                btn,
                &format!("{REROLL_COST}g"),
                fonts,
                21.0,
                if can_reroll { BRASS_HI } else { INK_MUTED },
                true,
                false,
            );
        });

        // An empty shop has no freeze input, including after buying the last offer.
        let mut freeze = row.spawn((
            Node {
                width: Val::Px(320.0),
                height: Val::Px(SHOP_COMMANDS_H),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(1.8)),
                ..default()
            },
            BackgroundColor(if shop_frozen {
                ICE_ACTIVE_BG.with_alpha(0.56)
            } else if has_offers {
                DARK_INDIGO_SUB
            } else {
                Color::srgba(0.04, 0.05, 0.09, 0.55)
            }),
            BorderColor::all(if shop_frozen {
                ICE_ACTIVE_BORDER
            } else if has_offers {
                INK_LINE
            } else {
                INK_HAIR
            }),
        ));
        if has_offers {
            freeze.insert((Button, GridButton::ToggleFreezeShop));
        }
        freeze.with_children(|btn| {
            let lbl = if shop_frozen {
                "❄  Unfreeze"
            } else {
                "❄  Freeze shop"
            };
            let col = if shop_frozen {
                Color::srgb(0.90, 0.98, 1.0)
            } else if has_offers {
                ICE_TEXT
            } else {
                INK_MUTED
            };
            spawn_sym_text(btn, lbl, fonts, 24.0, col, true, false);
        });
    });

    // 4. Contextual Notice + Action Buttons (.notice)
    clear_children(commands, notice_body.1);
    commands.entity(notice_body.0).with_children(|notice| {
        let (headline, subline, selected_owned_sell) = describe_shop_context(state);
        spawn_sym_text(notice, &headline, fonts, 22.0, IVORY, true, true);
        spawn_sym_text(notice, &subline, fonts, 20., PALE_TEXT, false, true);

        notice
            .spawn((
                Node {
                    margin: UiRect::top(Val::Px(6.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(14.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|acts| {
                if state.drag.as_ref().is_some_and(|d| d.moved) {
                    return;
                }
                if state.selected_shop_slot.is_some() {
                    spawn_action_btn(
                        acts,
                        fonts,
                        "Inspect",
                        GridButton::InspectSelected,
                        BRASS,
                        DARK_INDIGO_BTN,
                        IVORY,
                    );
                    if let Some(sell_val) = selected_owned_sell {
                        spawn_action_btn(
                            acts,
                            fonts,
                            &format!("Sell +{sell_val}g"),
                            GridButton::SellSelected,
                            CRIMSON_LIFE,
                            Color::srgb(0.18, 0.07, 0.09),
                            IVORY,
                        );
                    }
                    spawn_action_btn(
                        acts,
                        fonts,
                        "Cancel",
                        GridButton::CancelSelection,
                        INK_LINE,
                        DARK_INDIGO_BTN,
                        PALE_TEXT,
                    );
                } else if let Some(message) = state.run.shop_log.get(state.shop_notice) {
                    let count = state.run.shop_log.len();
                    if count > 1 {
                        spawn_action_btn(
                            acts,
                            fonts,
                            &format!("{} / {count}  →", state.shop_notice + 1),
                            GridButton::NextNotice,
                            BRASS_DIM,
                            DARK_INDIGO_BTN,
                            BRASS_HI,
                        );
                    }
                    acts.spawn(Node {
                        width: px(565),
                        ..default()
                    })
                    .with_children(|text| {
                        spawn_sym_text(
                            text,
                            &shop_message(state, message),
                            fonts,
                            18.,
                            BRASS_HI,
                            false,
                            true,
                        );
                    });
                }
            });
    });

    // 5. Drag-Only Sell Drop Banner
    sell_banner_node.display = if state.sell_banner_visible() {
        Display::Flex
    } else {
        Display::None
    };
    clear_children(commands, sell_text.1);
    let sell_msg = if let Some(drag) = &state.drag {
        let refund = match drag.source {
            DragSource::Owned(slot) => state.run.get_owned(slot).map_or(0, |c| c.sell_value()),
            _ => 0,
        };
        let name = state
            .run
            .catalog
            .card(&drag.card_id)
            .map_or(drag.card_id.as_str(), |d| d.name.as_str());
        format!("DROP TO SELL  {name}  →  +{refund}g")
    } else {
        "DROP TO SELL  ·  1 copy +2g  ·  2 copies +4g  ·  Golden +6g".to_string()
    };
    commands.entity(sell_text.0).with_children(|s| {
        spawn_sym_text(s, &sell_msg, fonts, 22.0, IVORY, true, false);
    });
}

fn spawn_action_btn(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    btn_tag: GridButton,
    border: Color,
    bg: Color,
    fg: Color,
) {
    parent
        .spawn((
            Button,
            Node {
                padding: UiRect::axes(Val::Px(22.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.5)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
            btn_tag,
        ))
        .with_children(|b| {
            spawn_sym_text(b, label, fonts, 19.0, fg, true, false);
        });
}

fn describe_shop_context(state: &GridTableState) -> (String, String, Option<i32>) {
    let selected = state
        .drag
        .as_ref()
        .map(|d| d.source)
        .or(state.selected_shop_slot);
    if let (Some(src), Some((Side::You, i))) = (selected, state.hovered_grid) {
        let dest = OwnedSlot::Grid(i);
        let mut r = state.run.clone();
        let name = |id: &str| {
            state
                .run
                .catalog
                .card(id)
                .map(|d| d.name.clone())
                .unwrap_or_default()
        };
        let mut action = String::new();
        let res = match src {
            DragSource::Shop(index) => {
                if let Some(old) = r.replacement(index, dest) {
                    action = format!(
                        "Sell {} for {}g · Buy for {BUY_COST}g",
                        name(&old.card_id),
                        old.sell_value()
                    );
                }
                r.buy_or_replace(index, dest)
            }
            DragSource::Owned(from) => {
                if let Some(old) = r.get_owned(dest)
                    && from != dest
                    && r.get_owned(from).is_some_and(|x| x.card_id != old.card_id)
                {
                    action = format!("Swap with {}", name(&old.card_id));
                }
                r.move_or_stack(from, dest)
            }
        };
        if let Ok(slot) = res
            && let Some(new) = r.get_owned(slot)
        {
            let mut hint = placement(&r, i);
            if let DragSource::Owned(OwnedSlot::Grid(j)) = src
                && i != j
            {
                let before = placement(&state.run, j);
                if !before.is_empty() && before != hint && !hint.is_empty() {
                    hint = format!("{before} → {hint}");
                }
            }
            if state
                .run
                .get_owned(dest)
                .is_some_and(|old| old.card_id == new.card_id && old.copies < new.copies)
            {
                action = if new.is_golden() {
                    "Forge Golden"
                } else {
                    "Stack · 2/3"
                }
                .into();
            }
            if matches!(src, DragSource::Shop(_)) {
                if !action.is_empty() {
                    action.push_str(" · ")
                }
                action.push_str(&format!("{}g left", r.gold));
            }
            return (format!("{}   {}", name(&new.card_id), hint), action, None);
        }
        if res.is_err() {
            return (
                "Cannot place here".into(),
                "Choose another space.".into(),
                None,
            );
        }
    }
    if let Some(sel) = selected {
        match sel {
            DragSource::Shop(idx) => {
                if let Some(Some(off)) = state.run.shop.get(idx)
                    && let Some(def) = state.run.catalog.card(&off.card_id)
                {
                    let head = format!("{} · 1 copy · Tier {}", def.name, def.tier.roman());
                    let copies: u8 = state
                        .run
                        .grid
                        .iter()
                        .flatten()
                        .filter(|c| c.card_id == off.card_id && !c.is_golden())
                        .map(|c| c.copies)
                        .sum();
                    let note = if state.run.gold < BUY_COST {
                        "Replace an ally to use its sale value.".into()
                    } else if copies >= 2 {
                        format!(
                            "Buy for {BUY_COST}g to forge Golden {}. Choose the destination slot.",
                            def.name
                        )
                    } else if copies == 1 {
                        format!(
                            "Buy for {BUY_COST}g. Choose an empty slot or stack on the highlighted {}.",
                            def.name
                        )
                    } else {
                        "Choose a space. Replacing an ally sells it.".into()
                    };
                    return (head, note, None);
                }
            }
            DragSource::Owned(OwnedSlot::Grid(slot)) => {
                if let Some(owned) = &state.run.grid[slot]
                    && let Some(def) = state.run.catalog.card(&owned.card_id)
                {
                    let lvl = match owned.copies {
                        1 => "1 copy",
                        2 => "2 copies",
                        _ => "Golden",
                    };
                    let head = format!("{} · {} · Tier {}", def.name, lvl, def.tier.roman());
                    let note = "Choose a destination to move, swap or stack.".to_string();
                    return (head, note, Some(owned.sell_value()));
                }
            }
            DragSource::Owned(OwnedSlot::Bench(_)) => {}
        }
    }

    if state.notice_time > 0. && state.status_banner.starts_with("Keep ") {
        return (state.status_banner.clone(), String::new(), None);
    }
    if state.run.grid.iter().all(Option::is_none) && state.run.gold >= BUY_COST {
        return (
            format!(
                "Champion in round {} · Tier IV in round {}",
                state.run.final_round,
                arena_of_ideas::campaign::TIER_IV_ROUND
            ),
            "Pick a card, then choose a space on the left.".into(),
            None,
        );
    }
    let head = if state.notice_time > 0. && !state.status_banner.is_empty() {
        state.status_banner.clone()
    } else {
        if state.run.round == 1 {
            "Reveal left to right, then down. Empty spaces are skipped.".into()
        } else if state.run.round == state.run.final_round {
            "Defeat the Champion".into()
        } else {
            arena_of_ideas::campaign::clue(&state.run).into()
        }
    };
    let sub = if state.run.is_shop_frozen() {
        "Unsold cards stay for the next round. Reroll clears the freeze.".to_string()
    } else if state.run.gold < BUY_COST {
        "Replace an ally, sell or fight.".into()
    } else if state.run.shop.iter().all(Option::is_none) {
        format!("No offers left. Reroll for {REROLL_COST}g or fight.")
    } else {
        if state.run.round <= 2 {
            "Three copies make a Golden card.".into()
        } else if Some(state.run.round) == state.run.tier_four {
            "Tier IV unlocked".into()
        } else {
            String::new()
        }
    };
    (head, sub, None)
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::DESIGN_H;

    #[test]
    fn shop_16_9_proportions_and_cards_fit_cleanly() {
        assert_eq!(SHOP_LEFT_W + SHOP_CENTER_W + SHOP_RIGHT_W, SHOP_INNER_W);
        assert!((SHOP_LEFT_W / SHOP_INNER_W - 0.421).abs() < 0.005);
        assert!((SHOP_CENTER_W / SHOP_INNER_W - 0.158).abs() < 0.005);
        assert!((SHOP_RIGHT_W / SHOP_INNER_W - 0.421).abs() < 0.005);

        // Aspect ratio matches 240:298
        assert!((SHOP_CARD_H / SHOP_CARD_W - 298.0 / 240.0).abs() < 1e-4);

        // All 9 board slots sit inside Left column & 1080p height
        for slot in 0..9 {
            let c = shop_board_slot_center(Side::You, slot);
            assert!(c.x - SHOP_CARD_W * 0.5 >= SHOP_LEFT_X - 0.1);
            assert!(c.x + SHOP_CARD_W * 0.5 <= SHOP_LEFT_X + SHOP_LEFT_W + 0.1);
            assert!(c.y - SHOP_CARD_H * 0.5 >= SHOP_HEADER_TOP + SHOP_HEADER_H);
            assert!(c.y + SHOP_CARD_H * 0.5 <= DESIGN_H - 20.0);
        }

        // All 5 merchant offers fit above commands row
        for idx in 0..5 {
            let c = shop_offer_slot_center(idx, 5);
            assert!(c.x - SHOP_CARD_W * 0.5 >= SHOP_RIGHT_X - 0.1);
            assert!(c.x + SHOP_CARD_W * 0.5 <= SHOP_RIGHT_X + SHOP_RIGHT_W + 0.1);
            assert!(c.y + SHOP_CARD_H * 0.5 <= SHOP_COMMANDS_TOP - 10.0);
        }

        // Commands + Notice fit cleanly inside 1080p
        const { assert!(SHOP_NOTICE_TOP + SHOP_NOTICE_H <= DESIGN_H - 20.0) };
    }
}

fn placement(run: &crate::grid_run::GridRunState, slot: usize) -> String {
    use crate::grid_combat::{is_center, is_corner, neighbors};
    let Some(c) = &run.grid[slot] else {
        return String::new();
    };
    let g = c.is_golden();
    let n = neighbors(slot)
        .into_iter()
        .filter(|&j| run.grid[j].is_none())
        .count() as i32;
    let first = run.grid[..slot].iter().all(Option::is_none);
    use crate::grid_cards::{Condition, Primitive, Scalar};
    let Some(def) = run.catalog.card(&c.card_id) else {
        return String::new();
    };
    fn applies(cond: &Condition, slot: usize, first: bool) -> bool {
        match cond {
            Condition::Always => true,
            Condition::InCenter => is_center(slot),
            Condition::InCorner => is_corner(slot),
            Condition::IsOpeningPair => first,
            Condition::Not(inner) => !applies(inner, slot, first),
            _ => false,
        }
    }
    let amount = |kind| {
        def.clauses(g)
            .iter()
            .find(|cl| cl.primitive == kind && applies(&cl.condition, slot, first))
            .map_or(0, |cl| match cl.scalar {
                Scalar::Const(x) => x,
                Scalar::PerEmptyAdjacent { base, step, cap } => (base + step * n).min(cap),
                _ => 0,
            })
    };
    let damage = amount(Primitive::DealDamage);
    let shield = amount(Primitive::GainShield);
    match c.card_id.as_str() {
        "cinder" if first && g => format!("{damage} damage · 5 Shield · Echo"),
        "cinder" if first => format!("{damage} damage · Echo"),
        "hermit" | "cinder" if shield > 0 => format!("{damage} dmg  +{shield} Shield"),
        "hermit" | "cinder" => format!("{damage} damage"),
        "sun_idol" => format!(
            "+{shield} Shield{}",
            if g && is_center(slot) { " + heal" } else { "" }
        ),
        "pyromancer" => format!(
            "{damage} damage{}",
            if g && is_corner(slot) { " + Ward" } else { "" }
        ),
        "tax_shrine" => format!(
            "Up to +{}g",
            amount(Primitive::GainShopGold).min(crate::grid_run::SHOP_BONUS_GOLD_CAP)
        ),
        "soul_crucible" | "blood_altar" if slot < 6 && run.grid[slot + 3].is_some() => {
            "Consumes below".into()
        }
        "apprentice" if slot >= 3 && run.grid[slot - 3].is_some() => "Copies above".into(),
        "clockmaker" if g => format!("Re-flip {} neighbors", neighbors(slot).len() as i32 - n),
        "clockmaker" if !slot.is_multiple_of(3) && run.grid[slot - 1].is_some() => {
            "Re-flip left".into()
        }
        "time_spiral" => format!(
            "{} earlier neighbors",
            neighbors(slot)
                .into_iter()
                .filter(|&j| j < slot && run.grid[j].is_some())
                .count()
        ),
        "guardian_angel" | "bastion" if !g => {
            format!("Ward {} allies", neighbors(slot).len() as i32 - n)
        }
        "necromancer" if n > 0 => format!("{n} empty neighbors"),
        "unbinder" if !g && slot >= 3 && run.grid[slot - 3].is_some() => "Flip above".into(),
        "witch" | "assassin" | "mimic" | "plague_rat" | "inquisitor" => {
            format!("Opposite #{}", slot + 1)
        }

        _ => String::new(),
    }
}
pub(crate) fn board_guide(
    ov: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    state: &GridTableState,
) {
    let chip = |p: &mut ChildSpawnerCommands, c: Vec2, label: &str, col: Color, w: f32| {
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(c.x - w / 2.),
                top: px(c.y - 19.),
                width: px(w),
                height: px(38.),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(8.)),
                ..default()
            },
            BackgroundColor(DARK_INDIGO_PANEL),
            BorderColor::all(col),
            GlobalZIndex(13),
            Pickable::IGNORE,
        ))
        .with_children(|b| spawn_sym_text(b, label, fonts, 20., col, true, false));
    };
    if state.change_time > 0. && !state.champion_inspect {
        for (slot, msg) in &state.shop_changes {
            let c = shop_board_slot_center(Side::You, *slot);
            chip(ov, c - Vec2::Y * 40., msg, BRASS_HI, 240.);
        }
    }
    let src = state
        .drag
        .as_ref()
        .map(|d| d.source)
        .or(state.selected_shop_slot);
    let order = state.order || state.champion_inspect;
    let mut rank = 0;
    for (i, card) in state.run.grid.iter().enumerate() {
        let c = shop_board_slot_center(Side::You, i);
        if card.is_some() {
            rank += 1;
            if order {
                chip(
                    ov,
                    c + Vec2::new(-95., -69.),
                    &rank.to_string(),
                    BRASS_HI,
                    38.,
                );
            }
            if card.as_ref().is_some_and(|c| c.copies == 2) {
                chip(ov, c + Vec2::new(73., -67.), "2 / 3", BRASS_HI, 72.);
            }
        }
        if let Some(src) = src {
            let dest = OwnedSlot::Grid(i);
            let mut r = state.run.clone();
            let result = match src {
                DragSource::Shop(index) => r.buy_or_replace(index, dest),
                DragSource::Owned(from) => r.move_or_stack(from, dest),
            };
            if result != Ok(dest) {
                continue;
            }
            let Some(new) = &r.grid[i] else { continue };
            let boosted = match new.card_id.as_str() {
                "pyromancer" => crate::grid_combat::is_corner(i),
                "sun_idol" => crate::grid_combat::is_center(i),
                "cinder" => r.grid[..i].iter().all(Option::is_none),
                _ => false,
            };
            let focus = state.hovered_grid == Some((Side::You, i));
            let stack = card
                .as_ref()
                .is_some_and(|old| old.card_id == new.card_id && old.copies < new.copies);
            if focus || boosted || stack || card.is_none() {
                ov.spawn((
                    outline(c, if focus { 5. } else { 2. }),
                    BorderColor::all(if focus {
                        IVORY
                    } else if boosted || stack {
                        BRASS_HI
                    } else {
                        ICE_TEXT.with_alpha(0.38)
                    }),
                    GlobalZIndex(12),
                    Pickable::IGNORE,
                ));
            }
            if focus
                && matches!(
                    new.card_id.as_str(),
                    "tax_shrine"
                        | "hermit"
                        | "bastion"
                        | "necromancer"
                        | "guardian_angel"
                        | "death_choir"
                )
            {
                for j in crate::grid_combat::neighbors(i) {
                    if matches!(new.card_id.as_str(), "bastion" | "guardian_angel")
                        == r.grid[j].is_some()
                    {
                        ov.spawn((
                            outline(shop_board_slot_center(Side::You, j), 3.),
                            BorderColor::all(ICE_TEXT),
                            GlobalZIndex(12),
                            Pickable::IGNORE,
                        ));
                    }
                }
            }
        }
    }
    if state.champion_inspect {
        for (i, _) in state
            .champion_board
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_some())
        {
            let c = shop_board_slot_center(Side::Enemy, i);
            chip(
                ov,
                c + Vec2::new(-95., -69.),
                &(state.champion_board[..=i].iter().flatten().count()).to_string(),
                BRASS_HI,
                38.,
            );
            if state.hovered_grid.is_some_and(|(_, j)| j == i) {
                for side in [Side::You, Side::Enemy] {
                    ov.spawn((
                        outline(shop_board_slot_center(side, i), 5.),
                        BorderColor::all(BRASS_HI),
                        GlobalZIndex(12),
                        Pickable::IGNORE,
                    ));
                }
            }
        }
        return;
    }
    for (i, offer) in state.run.shop.iter().enumerate() {
        let c = shop_offer_slot_center(i, state.run.shop.len());
        let Some(o) = offer else {
            ov.spawn((
                outline(c, 1.),
                BorderColor::all(INK_HAIR),
                GlobalZIndex(10),
                Pickable::IGNORE,
            ));
            continue;
        };
        let owned: u8 = state
            .run
            .grid
            .iter()
            .flatten()
            .filter(|x| x.card_id == o.card_id && !x.is_golden())
            .map(|x| x.copies)
            .sum();
        let afford = state.run.gold >= BUY_COST
            || state
                .run
                .grid
                .iter()
                .flatten()
                .any(|c| c.card_id != o.card_id && state.run.gold + c.sell_value() >= BUY_COST);
        if !afford {
            ov.spawn((
                outline(c, 0.),
                BackgroundColor(Color::srgba(0.01, 0.01, 0.04, 0.53)),
                GlobalZIndex(11),
                Pickable::IGNORE,
            ));
        }
        if owned == 0 {
            continue;
        }
        let price = match owned {
            0 => format!("{BUY_COST}g"),
            1 => "2/3".to_string(),
            _ => "Golden".to_string(),
        };
        chip(
            ov,
            c + Vec2::new(0., -141.),
            &price,
            if afford { BRASS_HI } else { PALE_TEXT },
            if owned == 1 { 70. } else { 106. },
        );
    }
}

#[cfg(test)]
mod previews {
    use super::*;
    use crate::{
        grid_cards::GridCatalog,
        grid_run::{GridRunState, OwnedCard},
    };
    #[test]
    fn preview_follows_current_position_and_upgrades() {
        let mut r = GridRunState::new(GridCatalog::starter(), 17);
        r.grid[4] = Some(OwnedCard::synthetic("hermit", 1));
        assert_eq!(placement(&r, 4), "7 damage");
        r.grid[1] = Some(OwnedCard::synthetic("pyromancer", 1));
        assert_eq!(placement(&r, 4), "6 damage");
        assert_eq!(placement(&r, 1), "4 damage");
        r.grid.swap(1, 0);
        assert_eq!(placement(&r, 0), "6 damage");
        r.grid[4] = Some(OwnedCard::synthetic("sun_idol", 3));
        assert_eq!(placement(&r, 4), "+15 Shield + heal");
    }
}
