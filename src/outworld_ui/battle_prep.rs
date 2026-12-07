//! Battle Prep & Post-Battle Tabletop (`src/outworld_ui/battle_prep.rs`) — View 2 · Battle Prep.
//!
//! Centered 5-lane walnut tabletop matching `src/layout.rs` (`GUTTER = 318px`, `1284px` board)
//! and Council View 2 (`arena-outworld-mockups.html`):
//! - Strict 2-scale card discipline: `0.84×` (`188×264`) 5-lane board with upward-peeking buried
//!   stacks (`PEEK = 32.0`, never flipping downward per `wiki/arena.md`).
//! - Top enemy row: 100% visible for PvE Skirmish / Elite / Champion (with upward-peeking stacks
//!   & lane aura tabs); strict `?` silhouettes for Hidden PvP Shadow (zero spoilers).
//! - Persistent player board with survivor visuals, `◆◇◇` True-progress diamonds cleanly separated
//!   from auto-sized lane aura tabs (`◈ SHIELD · 1 FIGHT`) in a dedicated footer strip below each
//!   card so badges never overlap.
//! - Lifted-card ghost + drop preview chip (`+N★ → X/Y★ · Z open for loot`) when carrying/selecting
//!   a card from Hand, enforcing Tier Budget (accounting for `FRUGAL`).
//! - Left & right calm flanking gutters for Enemy/Team Auras, You/Belt Spent, Drops, and True cues.

use bevy::prelude::*;

use crate::{
    card_ui::{CardArtEngine, CardFonts},
    cards::{CardDef, aura},
    layout::{GUTTER, LANES},
    outworld::{
        AuraPlacement, CardInstance, CardMark, DropOdds, ExpeditionPhase, MAX_EXPEDITION_HP,
        MAX_HAND_SLOTS, NodeKind, Rarity, TRUE_FIGHTS_REQUIRED,
    },
    outworld_ui::{
        BRASS, BRASS_DIM, CARD_BOARD_H, CARD_BOARD_W, CRIMSON_ACCENT, EMERALD_ACCENT,
        LEGENDARY_ORANGE, MUTED_TEXT, OBSIDIAN, OutworldCardTextureCache, OutworldSession,
        OutworldUiButton, PANEL_BG, PARCHMENT_TEXT, SLOT_BG, VIOLET_ACCENT, rarity_color,
        text_node,
    },
};

/// Upward buried-stack peek offset in design pixels (never flips downward per `wiki/arena.md`).
const STACK_PEEK: f32 = 32.0;

/// Exact X left edges of the 5 lanes inside the `1920×1080` design space (pitch = `265.0`,
/// matching `arena-outworld-mockups.html` & `src/layout.rs` centered between `318px` gutters).
fn lane_left_x(lane: usize) -> f32 {
    336.0 + lane as f32 * 265.0
}

const ENEMY_CARD_TOP: f32 = 38.0;
const MIDLINE_TOP: f32 = 338.0;
const YOU_CARD_TOP: f32 = 412.0;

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

    let used_budget = exp.board_budget_used(&session.defs);
    let budget_limit = exp.tier_budget();
    let hand_count = exp.hand_count();
    let in_prep = exp.phase == ExpeditionPhase::BattlePrep;
    let enemy_defeated = matches!(
        &exp.phase,
        ExpeditionPhase::PostBattle(r) if r.outcome == crate::battle::Outcome::Victory
    );

    // Preview target lane when a Hand card or Belt lane-aura is selected/dragged.
    let carried_card: Option<(&CardInstance, &CardDef, u32)> = if in_prep {
        session.selected_hand_slot.and_then(|slot| {
            let c = exp.hand.get(slot)?.as_ref()?;
            let d = session.def_named(&c.card_id)?;
            let cost = c.effective_tier_cost(d);
            Some((c, d, cost))
        })
    } else {
        None
    };
    let carried_lane_aura = if in_prep {
        session
            .selected_belt_slot
            .and_then(|idx| exp.aura_belt.get(idx))
            .filter(|a| a.is_lane_aura())
    } else {
        None
    };
    let preview_lane = if carried_card.is_some() || carried_lane_aura.is_some() {
        session
            .hovered_lane
            .or_else(|| (0..LANES).find(|&l| exp.board[l].is_empty()))
            .or(Some(0))
    } else {
        None
    };

    // Full-width absolute canvas inside the `1920 × 798` middle viewport.
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        })
        .with_children(|stage| {
            // ---------------------------------------------------------------
            // 1. Top Enemy 5-Lane Row (visible PvE/Elite/Champion, or `?` Shadow)
            // ---------------------------------------------------------------
            for lane in 0..LANES {
                let lx = lane_left_x(lane);

                // Recessed lane socket.
                stage
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lx),
                            top: Val::Px(ENEMY_CARD_TOP),
                            width: Val::Px(CARD_BOARD_W),
                            height: Val::Px(CARD_BOARD_H),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(SLOT_BG),
                        BorderColor::all(if is_hidden_shadow {
                            VIOLET_ACCENT.with_alpha(0.65)
                        } else {
                            BRASS_DIM
                        }),
                    ))
                    .with_children(|sock| {
                        if is_hidden_shadow {
                            sock.spawn(text_node(
                                "?",
                                fonts.font(&fonts.serif_bold, 58.0),
                                VIOLET_ACCENT,
                            ));
                            sock.spawn(text_node(
                                format!("Lane {} · hidden", lane + 1),
                                fonts.font(&fonts.serif_regular, 13.0),
                                MUTED_TEXT,
                            ));
                        } else if encounter.is_none_or(|e| e.lanes[lane].is_empty()) {
                            sock.spawn(text_node(
                                format!("Lane {} · open", lane + 1),
                                fonts.font(&fonts.serif_regular, 14.0),
                                MUTED_TEXT,
                            ));
                        }
                    });

                if !is_hidden_shadow
                    && let Some(enc) = encounter
                {
                    let stack = &enc.lanes[lane];
                    if !stack.is_empty() {
                        // Upward-peeking buried enemy cards (capped at 1 visible peek above top row to stay under HUD).
                        let buried_total = stack.len().saturating_sub(1);
                        let shown_buried = buried_total.min(1);
                        let start_idx = stack.len() - 1 - shown_buried;
                        for (offset_idx, unit) in stack[start_idx..].iter().enumerate() {
                            let is_front = start_idx + offset_idx + 1 == stack.len();
                            let depth_behind = (stack.len() - 1) - (start_idx + offset_idx);
                            let card_top = ENEMY_CARD_TOP - STACK_PEEK * depth_behind as f32;
                            if session.def_named(&unit.card_id).is_some() {
                                let tmp = CardInstance {
                                    id: 0,
                                    card_id: unit.card_id.clone(),
                                    rarity: unit.rarity,
                                    mark: unit.mark,
                                    fights_survived: if unit.is_true {
                                        TRUE_FIGHTS_REQUIRED
                                    } else {
                                        0
                                    },
                                    is_true: unit.is_true,
                                    print_seed: 0,
                                };
                                if let Some(tex) =
                                    cache.get_or_render_instance(art, images, &session.defs, &tmp)
                                {
                                    let mut img = ImageNode::new(tex);
                                    if enemy_defeated {
                                        img.color = Color::srgba(0.56, 0.54, 0.52, 0.52);
                                    } else if !is_front {
                                        img.color = Color::srgb(0.74, 0.74, 0.77);
                                    }
                                    stage.spawn((
                                        img,
                                        Node {
                                            position_type: PositionType::Absolute,
                                            left: Val::Px(lx + 1.5),
                                            top: Val::Px(card_top + 1.5),
                                            width: Val::Px(CARD_BOARD_W - 3.0),
                                            height: Val::Px(CARD_BOARD_H - 3.0),
                                            ..default()
                                        },
                                    ));
                                }
                            }
                        }
                        if buried_total > shown_buried {
                            let extra = buried_total - shown_buried;
                            spawn_more_chip(
                                stage,
                                fonts,
                                lx,
                                ENEMY_CARD_TOP - STACK_PEEK * shown_buried as f32 - 4.0,
                                extra,
                            );
                        }
                    }

                    // Enemy pre-placed lane aura tabs tucked neatly under enemy lane socket.
                    let enemy_lane_auras: Vec<(String, Color)> = enc
                        .auras
                        .iter()
                        .filter(|a| a.placement == AuraPlacement::Lane(lane))
                        .map(|a| {
                            let def = aura(a.aura);
                            let rgb = def.color.accent_srgb();
                            let txt = match a.charges {
                                Some(c) => format!("◈ {} ×{c}", def.name.to_uppercase()),
                                None => format!("◈ {}", def.name.to_uppercase()),
                            };
                            (txt, Color::srgb(rgb[0], rgb[1], rgb[2]))
                        })
                        .collect();
                    if !enemy_lane_auras.is_empty() {
                        stage
                            .spawn(Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(lx),
                                top: Val::Px(ENEMY_CARD_TOP + CARD_BOARD_H + 3.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(5.0),
                                ..default()
                            })
                            .with_children(|row| {
                                for (txt, col) in enemy_lane_auras {
                                    spawn_lane_aura_tab(row, fonts, &txt, col);
                                }
                            });
                    }
                }
            }

            // ---------------------------------------------------------------
            // 2. Brass Midline Divider (with center brass diamond)
            // ---------------------------------------------------------------
            stage.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(GUTTER),
                    top: Val::Px(MIDLINE_TOP),
                    width: Val::Px(1284.0),
                    height: Val::Px(1.5),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
            ));
            stage
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(952.0),
                        top: Val::Px(MIDLINE_TOP - 8.0),
                        width: Val::Px(16.0),
                        height: Val::Px(16.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(OBSIDIAN),
                ))
                .with_children(|d| {
                    d.spawn(text_node("◆", fonts.font(&fonts.symbols, 12.0), BRASS));
                });

            // Optional floating Post-Battle or Shrine Result banner over midline.
            match &exp.phase {
                ExpeditionPhase::PostBattle(report) => {
                    spawn_midline_banner(
                        stage,
                        fonts,
                        EMERALD_ACCENT,
                        format_post_battle_line(report),
                    );
                }
                ExpeditionPhase::ShrineResolved { healed, hp_after } => {
                    spawn_midline_banner(
                        stage,
                        fonts,
                        EMERALD_ACCENT,
                        format!(
                            "SHRINE CAMPFIRE · Restored +{healed} HP ({hp_after}/{MAX_EXPEDITION_HP}) · Click Continue for Map"
                        ),
                    );
                }
                _ => {}
            }

            // ---------------------------------------------------------------
            // 3. Your Persistent 5-Lane Board (0.84×, upward-peeking stacks,
            //    lifted-card ghost + drop preview, cleanly separated aura tabs & ◆◇◇)
            // ---------------------------------------------------------------
            for lane in 0..LANES {
                let lx = lane_left_x(lane);
                let stack = &exp.board[lane];
                let is_preview_lane = preview_lane == Some(lane);
                let is_drop_target = carried_card.is_some() || carried_lane_aura.is_some();

                let socket_border = if is_preview_lane {
                    if let Some((_, _, cost)) = carried_card {
                        if used_budget + cost <= budget_limit {
                            LEGENDARY_ORANGE
                        } else {
                            CRIMSON_ACCENT
                        }
                    } else {
                        LEGENDARY_ORANGE
                    }
                } else if is_drop_target {
                    BRASS
                } else if stack.last().is_some_and(|c| c.fights_survived > 0) {
                    Color::srgb(0.86, 0.72, 0.42)
                } else {
                    BRASS_DIM
                };

                let socket_bg = if is_preview_lane {
                    Color::srgba(0.14, 0.10, 0.05, 0.92)
                } else {
                    SLOT_BG
                };

                // Base clickable lane socket (`OutworldUiButton::ClickLane(lane)`).
                stage
                    .spawn((
                        Button,
                        OutworldUiButton::ClickLane(lane),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lx),
                            top: Val::Px(YOU_CARD_TOP),
                            width: Val::Px(CARD_BOARD_W),
                            height: Val::Px(CARD_BOARD_H),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(if is_preview_lane {
                                2.5
                            } else if is_drop_target {
                                2.0
                            } else {
                                1.5
                            })),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(socket_bg),
                        BorderColor::all(socket_border),
                    ))
                    .with_children(|sock| {
                        if stack.is_empty() && !(is_preview_lane && carried_card.is_some()) {
                            sock.spawn(text_node(
                                format!("Lane {} · empty", lane + 1),
                                fonts.font(&fonts.serif_regular, 14.0),
                                MUTED_TEXT,
                            ));
                        }
                    });

                // Render existing stack with upward-peeking buried cards (`PEEK = 32.0`, up to 2 buried visible).
                if !stack.is_empty() {
                    let buried_total = stack.len().saturating_sub(1);
                    let shown_buried = buried_total.min(2);
                    let start_idx = stack.len() - 1 - shown_buried;
                    for (offset_idx, card) in stack[start_idx..].iter().enumerate() {
                        let is_front = start_idx + offset_idx + 1 == stack.len();
                        let depth_behind = (stack.len() - 1) - (start_idx + offset_idx);
                        let card_top = YOU_CARD_TOP - STACK_PEEK * depth_behind as f32;
                        if let Some(tex) =
                            cache.get_or_render_instance(art, images, &session.defs, card)
                        {
                            let mut img = ImageNode::new(tex);
                            if !is_front {
                                img.color = Color::srgb(0.75, 0.75, 0.78);
                            }
                            stage.spawn((
                                img,
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(lx + 1.5),
                                    top: Val::Px(card_top + 1.5),
                                    width: Val::Px(CARD_BOARD_W - 3.0),
                                    height: Val::Px(CARD_BOARD_H - 3.0),
                                    ..default()
                                },
                            ));
                        }
                    }
                    if buried_total > shown_buried {
                        let extra = buried_total - shown_buried;
                        spawn_more_chip(
                            stage,
                            fonts,
                            lx,
                            YOU_CARD_TOP - STACK_PEEK * shown_buried as f32 - 26.0,
                            extra,
                        );
                    }
                }

                // Lifted-card ghost over the hovered/preview target lane!
                if is_preview_lane
                    && let Some((card, _, cost)) = carried_card
                    && let Some(tex) =
                        cache.get_or_render_instance(art, images, &session.defs, card)
                {
                    let affordable = used_budget + cost <= budget_limit;
                    let ghost_top = YOU_CARD_TOP - 16.0;
                    let mut img = ImageNode::new(tex);
                    img.color = if affordable {
                        Color::srgba(1.0, 0.98, 0.94, 0.94)
                    } else {
                        Color::srgba(0.95, 0.55, 0.55, 0.78)
                    };
                    stage
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(lx + 6.0),
                                top: Val::Px(ghost_top),
                                width: Val::Px(CARD_BOARD_W),
                                height: Val::Px(CARD_BOARD_H),
                                border: UiRect::all(Val::Px(2.5)),
                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BorderColor::all(if affordable {
                                LEGENDARY_ORANGE
                            } else {
                                CRIMSON_ACCENT
                            }),
                        ))
                        .with_children(|g| {
                            g.spawn((
                                img,
                                Node {
                                    width: Val::Px(CARD_BOARD_W - 5.0),
                                    height: Val::Px(CARD_BOARD_H - 5.0),
                                    ..default()
                                },
                            ));
                        });
                }

                // Dedicated Footer Row below Your Lane Socket (`top = YOU_CARD_TOP + CARD_BOARD_H + 5.0`):
                // Left = auto-sized lane aura tabs (`◈ SHIELD · 1 FIGHT`), Right = `◆◇◇` True-progress diamonds.
                // Guaranteed zero overlap!
                let armed_here: Vec<(String, Color)> = exp
                    .armed_auras
                    .iter()
                    .filter(|a| a.placement == AuraPlacement::Lane(lane))
                    .map(|a| {
                        let def = aura(a.aura.aura);
                        let rgb = def.color.accent_srgb();
                        let txt = format!("◈ {} · 1 FIGHT", def.name.to_uppercase());
                        (txt, Color::srgb(rgb[0], rgb[1], rgb[2]))
                    })
                    .collect();

                let footer_top = YOU_CARD_TOP + CARD_BOARD_H + 5.0;
                if is_preview_lane && carried_card.is_some() {
                    if let Some((card, _, cost)) = carried_card {
                        let next_used = used_budget + cost;
                        let affordable = next_used <= budget_limit;
                        let open_after = MAX_HAND_SLOTS - hand_count.saturating_sub(1);
                        let frugal_tag = if card.mark == Some(CardMark::Frugal) {
                            " FRUGAL"
                        } else {
                            ""
                        };
                        let chip_txt = if affordable {
                            format!(
                                "+{cost}★{frugal_tag} → {next_used}/{budget_limit}★ · {open_after} open for loot"
                            )
                        } else {
                            format!(
                                "Over budget: {next_used}/{budget_limit}★ (needs {cost}★)"
                            )
                        };
                        spawn_drop_preview_chip(stage, fonts, lx + CARD_BOARD_W * 0.5, footer_top, &chip_txt, affordable);
                    }
                } else if is_preview_lane && let Some(aura_inst) = carried_lane_aura {
                    let chip_txt = format!(
                        "Arm {} · 1 FIGHT on Lane {}",
                        aura_inst.short_label(),
                        lane + 1
                    );
                    spawn_drop_preview_chip(stage, fonts, lx + CARD_BOARD_W * 0.5, footer_top, &chip_txt, true);
                } else {
                    stage
                        .spawn(Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lx),
                            top: Val::Px(footer_top),
                            width: Val::Px(CARD_BOARD_W),
                            height: Val::Px(30.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|foot| {
                            // Left: auto-sized armed lane aura tab(s) (or empty spacer).
                            foot.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(4.0),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|left| {
                                for (txt, col) in &armed_here {
                                    spawn_lane_aura_tab(left, fonts, txt, *col);
                                }
                            });

                            // Right: `◆◇◇` True-progress diamonds for the front surviving card.
                            if let Some(front) = stack.last() {
                                spawn_true_progress_diamonds(foot, fonts, front);
                            }
                        });

                    // Subtle lane caption beneath footer if empty or showing stack count.
                    if stack.len() > 1 {
                        let buried_names = stack[..stack.len() - 1]
                            .iter()
                            .map(|c| c.card_id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        stage
                            .spawn(Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(lx),
                                top: Val::Px(footer_top + 32.0),
                                width: Val::Px(CARD_BOARD_W),
                                justify_content: JustifyContent::Center,
                                ..default()
                            })
                            .with_children(|cap| {
                                cap.spawn(text_node(
                                    format!("below: {buried_names}"),
                                    fonts.font(&fonts.serif_regular, 11.5),
                                    MUTED_TEXT,
                                ));
                            });
                    }
                }
            }

            // ---------------------------------------------------------------
            // 4. Left Flanking Gutter (Enemy + You / Belt Spent)
            // ---------------------------------------------------------------
            build_left_gutter(stage, session, exp, node, used_budget, budget_limit, fonts);

            // ---------------------------------------------------------------
            // 5. Right Flanking Gutter (Drops, True Progress, Tactical Note)
            // ---------------------------------------------------------------
            build_right_gutter(stage, session, exp, node, is_hidden_shadow, fonts);
        });
}

fn spawn_lane_aura_tab(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    accent: Color,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.07, 0.10, 0.95)),
            BorderColor::all(accent),
        ))
        .with_children(|tab| {
            tab.spawn(text_node(label, fonts.font(&fonts.symbols, 10.5), accent));
        });
}

fn spawn_true_progress_diamonds(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    card: &CardInstance,
) {
    if card.is_true {
        parent
            .spawn((
                Node {
                    padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.18, 0.14, 0.05, 0.92)),
                BorderColor::all(BRASS),
            ))
            .with_children(|b| {
                b.spawn(text_node(
                    "★ TRUE",
                    fonts.font(&fonts.symbols, 10.5),
                    Color::srgb(0.96, 0.82, 0.48),
                ));
            });
    } else {
        let filled = card.fights_survived.min(TRUE_FIGHTS_REQUIRED) as usize;
        let hollow = (TRUE_FIGHTS_REQUIRED as usize).saturating_sub(filled);
        parent
            .spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|row| {
                for _ in 0..filled {
                    row.spawn(text_node("◆", fonts.font(&fonts.symbols, 12.0), BRASS));
                }
                for _ in 0..hollow {
                    row.spawn(text_node("◇", fonts.font(&fonts.symbols, 12.0), BRASS_DIM));
                }
            });
    }
}

fn spawn_drop_preview_chip(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    center_x: f32,
    top_y: f32,
    text: &str,
    affordable: bool,
) {
    let w = 286.0;
    let border = if affordable { BRASS } else { CRIMSON_ACCENT };
    let fg = if affordable {
        Color::srgb(0.95, 0.85, 0.62)
    } else {
        Color::srgb(0.98, 0.62, 0.60)
    };
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(center_x - w * 0.5),
                top: Val::Px(top_y + 2.0),
                width: Val::Px(w),
                height: Val::Px(28.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.04, 0.06, 0.96)),
            BorderColor::all(border),
        ))
        .with_children(|chip| {
            chip.spawn(text_node(text, fonts.font(&fonts.serif_bold, 12.5), fg));
        });
}

fn spawn_more_chip(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    lx: f32,
    top_y: f32,
    extra: usize,
) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(lx + 44.0),
                top: Val::Px(top_y.max(4.0)),
                width: Val::Px(100.0),
                height: Val::Px(22.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(OBSIDIAN),
            BorderColor::all(BRASS),
        ))
        .with_children(|c| {
            c.spawn(text_node(
                format!("+{extra} more"),
                fonts.font(&fonts.serif_bold, 11.5),
                BRASS,
            ));
        });
}

fn spawn_midline_banner(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    border: Color,
    text: String,
) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(GUTTER),
                top: Val::Px(MIDLINE_TOP - 21.0),
                width: Val::Px(1284.0),
                height: Val::Px(42.0),
                padding: UiRect::horizontal(Val::Px(18.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.17, 0.11, 0.97)),
            BorderColor::all(border),
        ))
        .with_children(|b| {
            b.spawn(text_node(
                text,
                fonts.font(&fonts.serif_bold, 14.5),
                PARCHMENT_TEXT,
            ));
        });
}

fn format_post_battle_line(report: &crate::outworld::FightReport) -> String {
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
            "{} lost ({})",
            report.destroyed.len(),
            report
                .destroyed
                .iter()
                .map(|c| c.card_id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!(
        "{:?} · HP {}/{MAX_EXPEDITION_HP} · {} survived · {lost_str} · Loot: {loot_str}",
        report.outcome,
        report.hp_after,
        report.survivors.len()
    )
}

fn build_left_gutter(
    parent: &mut ChildSpawnerCommands,
    _session: &OutworldSession,
    exp: &crate::outworld::ExpeditionState,
    node: Option<&crate::outworld::MapNode>,
    used_budget: u32,
    budget_limit: u32,
    fonts: &CardFonts,
) {
    // Top-left flank: Enemy encounter + team auras.
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(28.0),
            top: Val::Px(ENEMY_CARD_TOP),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(7.0),
            ..default()
        })
        .with_children(|en| {
            en.spawn(text_node("ENEMY", fonts.font(&fonts.serif_bold, 14.0), BRASS));
            let (name, meta, team_auras) = match node.map(|n| &n.kind) {
                Some(NodeKind::Skirmish { encounter, .. }) => {
                    let sub = if encounter.subtitle.contains("all shown") {
                        encounter.subtitle.clone()
                    } else {
                        format!("{} · all shown", encounter.subtitle)
                    };
                    (encounter.name.clone(), sub, encounter_team_auras(encounter))
                }
                Some(NodeKind::Elite { encounter, .. }) => {
                    let sub = if encounter.subtitle.contains("all shown") {
                        encounter.subtitle.clone()
                    } else {
                        format!("{} · Elite · all shown", encounter.subtitle)
                    };
                    (encounter.name.clone(), sub, encounter_team_auras(encounter))
                }
                Some(NodeKind::Champion { encounter, .. }) => {
                    let sub = if encounter.subtitle.contains("all shown") {
                        encounter.subtitle.clone()
                    } else {
                        format!("{} · Champion · all shown", encounter.subtitle)
                    };
                    (encounter.name.clone(), sub, encounter_team_auras(encounter))
                }
                Some(NodeKind::Shadow { .. }) => (
                    "Hidden PvP Shadow".to_string(),
                    "100% blind until Fight · +Ink".to_string(),
                    Vec::new(),
                ),
                Some(NodeKind::Shrine { .. }) => (
                    "Campfire Shrine".to_string(),
                    "+6 Expedition HP".to_string(),
                    Vec::new(),
                ),
                _ => ("Encounter".to_string(), String::new(), Vec::new()),
            };
            en.spawn(text_node(
                name,
                fonts.font(&fonts.serif_bold, 22.0),
                PARCHMENT_TEXT,
            ));
            if !meta.is_empty() {
                en.spawn(text_node(
                    meta,
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
            }
            en.spawn(Node {
                margin: UiRect::top(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|ta| {
                ta.spawn(text_node(
                    "TEAM AURAS",
                    fonts.font(&fonts.serif_bold, 13.0),
                    BRASS,
                ));
                if team_auras.is_empty() {
                    ta.spawn(text_node(
                        "none",
                        fonts.font(&fonts.serif_regular, 14.0),
                        MUTED_TEXT,
                    ));
                } else {
                    for (txt, col) in team_auras {
                        spawn_team_banner(ta, fonts, &txt, col);
                    }
                }
            });
        });

    // Bottom-left flank: Your budget, survivor persistence, armed Belt auras.
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(28.0),
            top: Val::Px(YOU_CARD_TOP - 12.0),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(7.0),
            ..default()
        })
        .with_children(|you| {
            you.spawn(text_node("YOU", fonts.font(&fonts.serif_bold, 14.0), BRASS));
            you.spawn(text_node(
                format!("{used_budget} / {budget_limit}★ placed"),
                fonts.font(&fonts.serif_bold, 22.0),
                PARCHMENT_TEXT,
            ));
            you.spawn(text_node(
                "Survivors stay on board",
                fonts.font(&fonts.serif_regular, 14.0),
                MUTED_TEXT,
            ));
            you.spawn(text_node(
                "between depths. Dead units",
                fonts.font(&fonts.serif_regular, 14.0),
                MUTED_TEXT,
            ));
            you.spawn(text_node(
                "are permanently destroyed.",
                fonts.font(&fonts.serif_regular, 14.0),
                CRIMSON_ACCENT,
            ));

            you.spawn(Node {
                margin: UiRect::top(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|belt| {
                belt.spawn(text_node(
                    "BELT SPENT (1 FIGHT)",
                    fonts.font(&fonts.serif_bold, 13.0),
                    BRASS,
                ));
                if exp.armed_auras.is_empty() {
                    belt.spawn(text_node(
                        "none armed",
                        fonts.font(&fonts.serif_regular, 14.0),
                        MUTED_TEXT,
                    ));
                } else {
                    for armed in &exp.armed_auras {
                        let def = aura(armed.aura.aura);
                        let rgb = def.color.accent_srgb();
                        let col = Color::srgb(rgb[0], rgb[1], rgb[2]);
                        let place = match armed.placement {
                            AuraPlacement::Lane(l) => format!("Lane {}", l + 1),
                            AuraPlacement::Team => "Team".to_string(),
                        };
                        let glyph = if armed.aura.is_lane_aura() { "◈" } else { "✦" };
                        if armed.placement == AuraPlacement::Team {
                            spawn_team_banner(
                                belt,
                                fonts,
                                &format!("{glyph} {} · 1 FIGHT", def.name.to_uppercase()),
                                col,
                            );
                        } else {
                            belt.spawn(text_node(
                                format!("{glyph} {} · {place} (1 fight)", def.name),
                                fonts.font(&fonts.symbols, 13.0),
                                col,
                            ));
                        }
                    }
                }
            });
        });
}

fn build_right_gutter(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    exp: &crate::outworld::ExpeditionState,
    node: Option<&crate::outworld::MapNode>,
    is_hidden_shadow: bool,
    fonts: &CardFonts,
) {
    // Top-right flank: Drop odds + True progress explainer.
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(1624.0),
            top: Val::Px(ENEMY_CARD_TOP),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|right| {
            right.spawn(text_node("DROPS", fonts.font(&fonts.serif_bold, 14.0), BRASS));
            if let Some(odds) = node.and_then(|n| n.kind.drop_odds()) {
                spawn_odds_2x2(right, odds, fonts);
            }
            if let Some(n) = node {
                match &n.kind {
                    NodeKind::Elite { .. } => {
                        right.spawn(text_node(
                            "+1 Guaranteed Aura · +2 True",
                            fonts.font(&fonts.serif_bold, 13.5),
                            BRASS,
                        ));
                    }
                    NodeKind::Shadow { .. } => {
                        right.spawn(text_node(
                            "+4 Bonus Ink on Victory",
                            fonts.font(&fonts.serif_bold, 13.5),
                            BRASS,
                        ));
                    }
                    NodeKind::Champion { .. } => {
                        right.spawn(text_node(
                            "+25 Crown Ink · Auto-Extract",
                            fonts.font(&fonts.serif_bold, 13.5),
                            BRASS,
                        ));
                    }
                    _ => {}
                }
            }

            right
                .spawn(Node {
                    margin: UiRect::top(Val::Px(14.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                })
                .with_children(|tr| {
                    tr.spawn(text_node("TRUE", fonts.font(&fonts.serif_bold, 14.0), BRASS));
                    tr.spawn(text_node(
                        "Survive 3 fights to reveal",
                        fonts.font(&fonts.serif_regular, 14.5),
                        MUTED_TEXT,
                    ));
                    tr.spawn(text_node(
                        "★ True form.  ◆◆◇",
                        fonts.font(&fonts.symbols, 13.5),
                        PARCHMENT_TEXT,
                    ));
                });
        });

    // Bottom-right flank: Tactical cue (open enemy lane callout or active Print Marks on board).
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(1624.0),
            top: Val::Px(YOU_CARD_TOP),
            width: Val::Px(268.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|tac| {
            // Find any unopposed player striker hitting an open enemy lane (when visible).
            let open_strike: Option<(usize, String, i32)> = if !is_hidden_shadow
                && let Some(enc) = node.and_then(|n| n.kind.encounter())
            {
                (0..LANES).find_map(|l| {
                    if !enc.lanes[l].is_empty() {
                        return None;
                    }
                    let front = exp.board[l].last()?;
                    let def = session.def_named(&front.card_id)?;
                    let (pwr, _) = front.effective_stats(def);
                    let bonus = if front.mark == Some(CardMark::Honed) { 1 } else { 0 };
                    (pwr > 0).then(|| (l + 1, front.card_id.clone(), pwr + bonus))
                })
            } else {
                None
            };

            if let ExpeditionPhase::PostBattle(report) = &exp.phase {
                tac.spawn(text_node(
                    "COMBAT RESOLVED",
                    fonts.font(&fonts.serif_bold, 14.0),
                    EMERALD_ACCENT,
                ));
                tac.spawn(text_node(
                    format!(
                        "{:?} · HP {}/{MAX_EXPEDITION_HP}",
                        report.outcome, report.hp_after
                    ),
                    fonts.font(&fonts.serif_bold, 15.0),
                    PARCHMENT_TEXT,
                ));
                tac.spawn(text_node(
                    format!(
                        "{} survived · {} lost",
                        report.survivors.len(),
                        report.destroyed.len()
                    ),
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
                if !report.loot_added.is_empty() {
                    let names = report
                        .loot_added
                        .iter()
                        .map(|c| format!("{} ({})", c.card_id, c.rarity.label()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    tac.spawn(text_node(
                        format!("Loot: {names}"),
                        fonts.font(&fonts.serif_regular, 13.5),
                        BRASS,
                    ));
                }
                if report.bonus_ink > 0 {
                    tac.spawn(text_node(
                        format!("+{} Ink earned", report.bonus_ink),
                        fonts.font(&fonts.serif_bold, 13.5),
                        BRASS,
                    ));
                }
                if let Some(a) = &report.bonus_aura {
                    tac.spawn(text_node(
                        format!("+{} Aura gained", aura(a.aura).name),
                        fonts.font(&fonts.serif_bold, 13.5),
                        EMERALD_ACCENT,
                    ));
                }
            } else if let Some((lane_num, name, dmg)) = open_strike {
                tac.spawn(text_node(
                    format!("LANE {lane_num} OPEN"),
                    fonts.font(&fonts.serif_bold, 14.0),
                    BRASS,
                ));
                tac.spawn(text_node(
                    format!("{name} ({dmg} dmg) strikes"),
                    fonts.font(&fonts.serif_regular, 14.5),
                    PARCHMENT_TEXT,
                ));
                tac.spawn(text_node(
                    "enemy HP directly.",
                    fonts.font(&fonts.serif_regular, 14.5),
                    MUTED_TEXT,
                ));
            } else if is_hidden_shadow {
                tac.spawn(text_node(
                    "BLIND MATCHUP",
                    fonts.font(&fonts.serif_bold, 14.0),
                    VIOLET_ACCENT,
                ));
                tac.spawn(text_node(
                    "Enemy Shadow stays hidden",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
                tac.spawn(text_node(
                    "until you press Fight.",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
            } else {
                tac.spawn(text_node(
                    "CONTROLS",
                    fonts.font(&fonts.serif_bold, 14.0),
                    BRASS,
                ));
                tac.spawn(text_node(
                    "Select or drag Hand card",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
                tac.spawn(text_node(
                    "onto any lane to place.",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
                tac.spawn(text_node(
                    "Click placed lane to unpack.",
                    fonts.font(&fonts.serif_regular, 14.0),
                    MUTED_TEXT,
                ));
            }

            // Show active Print Marks on your deployed board cards.
            let active_marks: Vec<(String, CardMark)> = exp
                .board
                .iter()
                .flatten()
                .filter_map(|c| c.mark.map(|m| (c.card_id.clone(), m)))
                .take(3)
                .collect();
            if !active_marks.is_empty() {
                tac.spawn(Node {
                    margin: UiRect::top(Val::Px(10.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                })
                .with_children(|mk| {
                    mk.spawn(text_node(
                        "PRINT MARKS",
                        fonts.font(&fonts.serif_bold, 13.0),
                        BRASS,
                    ));
                    for (name, mark) in active_marks {
                        mk.spawn((
                            Node {
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(2.0),
                                ..default()
                            },
                            BackgroundColor(PANEL_BG),
                            BorderColor::all(BRASS_DIM),
                        ))
                        .with_children(|box_el| {
                            box_el.spawn(text_node(
                                format!("{name} · {}", mark.label()),
                                fonts.font(&fonts.serif_bold, 12.5),
                                PARCHMENT_TEXT,
                            ));
                            box_el.spawn(text_node(
                                mark.description(),
                                fonts.font(&fonts.serif_regular, 11.5),
                                MUTED_TEXT,
                            ));
                        });
                    }
                });
            }
        });
}

fn encounter_team_auras(enc: &crate::outworld::EncounterBoard) -> Vec<(String, Color)> {
    enc.auras
        .iter()
        .filter(|a| a.placement == AuraPlacement::Team)
        .map(|a| {
            let def = aura(a.aura);
            let rgb = def.color.accent_srgb();
            (
                format!("✦ {}", def.name.to_uppercase()),
                Color::srgb(rgb[0], rgb[1], rgb[2]),
            )
        })
        .collect()
}

fn spawn_team_banner(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    text: &str,
    accent: Color,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                align_self: AlignSelf::FlexStart,
                ..default()
            },
            BackgroundColor(Color::srgba(0.14, 0.11, 0.16, 0.94)),
            BorderColor::all(accent),
        ))
        .with_children(|b| {
            b.spawn(text_node(text, fonts.font(&fonts.symbols, 12.5), accent));
        });
}

fn spawn_odds_2x2(parent: &mut ChildSpawnerCommands, odds: DropOdds, fonts: &CardFonts) {
    let pairs = [
        (
            (Rarity::Common, format_bps(odds.common_bps)),
            (Rarity::Rare, format_bps(odds.rare_bps)),
        ),
        (
            (Rarity::Epic, format_bps(odds.epic_bps)),
            (Rarity::Legendary, format_bps(odds.legendary_bps)),
        ),
    ];
    for ((r1, p1), (r2, p2)) in pairs {
        parent
            .spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|row| {
                for (r, p) in [(r1, p1), (r2, p2)] {
                    row.spawn(Node {
                        width: Val::Px(124.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|cell| {
                        cell.spawn(text_node(
                            "◆",
                            fonts.font(&fonts.symbols, 11.5),
                            rarity_color(r),
                        ));
                        cell.spawn(text_node(
                            p,
                            fonts.font(&fonts.serif_bold, 15.0),
                            PARCHMENT_TEXT,
                        ));
                    });
                }
            });
    }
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
