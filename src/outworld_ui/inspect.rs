//! Universal Click-to-Zoom Card Inspector, Full-Card Hand Hover Magnifier, and Zero-Jank Overlay Roots.
//!
//! All hover previews, card zooms, drag overlays, and status toasts render inside dedicated overlay
//! roots (`OutworldHoverRoot`, `OutworldDragRoot`, `OutworldZoomRoot`, `OutworldToastRoot`) so
//! hovering a card, dragging a card, or opening Zoom NEVER despawns or rebuilds the underlying screen.

use bevy::{prelude::*, text::LineBreak, ui::UiGlobalTransform};

use crate::{
    card_ui::{CardArtEngine, CardFonts, CardPrintStyle, CopiedIdea, plain_card_rule_for},
    cards::{AuraId, AuraKind, CURATED_FUSIONS, aura},
    layout::{self, DESIGN_H, DESIGN_W},
    outworld::{
        CardInstance, CardInstanceId, CardMark, EncounterUnit, MAX_AURA_BELT, Rarity,
        SAFE_SLOT_INDEX, StackEdge, TRUE_FIGHTS_REQUIRED, aura_ink_price, legendary_idea_note,
    },
    outworld_ui::{
        BOTTOM_TRAY_H, BRASS, BRASS_DIM, CARD_HAND_H, CARD_HAND_W, CRIMSON_ACCENT, DARK_INK,
        EMERALD_ACCENT, LEGENDARY_ORANGE, MUTED_TEXT, OBSIDIAN, OutworldAction,
        OutworldCardTextureCache, OutworldScreen, OutworldSession, PANEL_BG, PARCHMENT_TEXT,
        SLOT_BG,
        outpost::{OutpostHoverTarget, OutpostUiState},
        playback::{PlaybackInspectCard, find_def_or_token},
        rarity_color, spawn_rich_text, text_node,
    },
    rich_text,
};

fn fusion_partner_info(name: &str) -> Option<(&'static str, &'static str)> {
    CURATED_FUSIONS.iter().find_map(|r| {
        if r.parent_a == name {
            Some((r.parent_b, r.result))
        } else if r.parent_b == name {
            Some((r.parent_a, r.result))
        } else {
            None
        }
    })
}

// ---------------------------------------------------------------------------
// Dedicated Zero-Jank Overlay Roots
// ---------------------------------------------------------------------------

#[derive(Component)]
pub struct OutworldHoverRoot;

#[derive(Component)]
pub struct OutworldDragRoot;

#[derive(Component)]
pub struct OutworldZoomRoot;

#[derive(Component)]
pub struct OutworldToastRoot;

/// Marker attached to any clickable non-draggable card (Enemy Prep card, Champion Inspect card,
/// Champion Scout row, Map Scout row, read-only Hand slots on Map/Battle, Post-Battle loot)
/// so a simple left-click opens Card Zoom.
#[derive(Component, Clone)]
pub struct ClickToZoomCard {
    pub subject: CardInspectSubject,
    pub quick_action: Option<ZoomQuickAction>,
}

/// Marker attached to clickable cards inside a modal (e.g. Post-Battle loot) so modal click routing
/// strictly permits them while blocking clicks on underlying board cards behind the scrim.
#[derive(Component, Clone, Copy)]
pub struct ModalZoomCard;

pub type ZoomStackEntry = (CardInspectSubject, Option<ZoomQuickAction>);

/// Marker attached to `+N more` buried-stack chips so clicking opens Card Zoom with `< PREV / NEXT >`
/// browsing across EVERY buried card in that lane stack.
#[derive(Component, Clone)]
pub struct ClickToZoomStack(pub Vec<ZoomStackEntry>);

#[derive(Component)]
pub struct HoverMagnifierCard;

/// Marker attached to each of the 10 bottom Hand/Pack slots (all screens) with its design-space
/// center X so hovering pops up the actual magnified rendered card directly above that slot.
#[derive(Component, Clone, Copy)]
pub struct HandHoverSlot {
    pub slot_idx: usize,
    pub center_x: f32,
}

// ---------------------------------------------------------------------------
// Inspect Data Models & Overlay Resource
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardInspectSubject {
    Instance(CardInstance),
    Encounter {
        unit: EncounterUnit,
        lane: usize,
        context_label: String,
    },
    LiveUnit {
        card_id: String,
        style: CardPrintStyle,
        pwr: i32,
        hp: i32,
        buffed: bool,
        copied_from: Option<String>,
        side_label: String,
        lane: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZoomQuickAction {
    PackFromStash(CardInstanceId),
    UnpackSlot(usize),
    PlaceFromHand { hand_slot: usize, lane: usize },
    ReturnBoardCard { lane: usize, stack_idx: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoomedCard {
    pub subject: CardInspectSubject,
    pub quick_action: Option<ZoomQuickAction>,
    pub salvage_id: Option<(CardInstanceId, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompactTooltip {
    Aura {
        aura_id: AuraId,
        price: Option<u32>,
        affordable: bool,
        belt_full: bool,
        anchor_x: f32,
        anchor_top: f32,
    },
    SafeSlot {
        anchor_x: f32,
    },
    Salvage {
        anchor_x: f32,
        anchor_top: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HandCardPreview {
    pub slot_idx: usize,
    pub card: CardInstance,
    pub center_x: f32,
    pub is_safe: bool,
}

#[derive(Resource, Default, Debug, Clone)]
pub struct OutworldOverlayState {
    pub hand_preview: Option<HandCardPreview>,
    pub compact_tooltip: Option<CompactTooltip>,
    pub hover_dirty: bool,
    pub hover_scale_t: f32,
    pub zoom_dirty: bool,
    /// Optional multi-card stack browser (`(cards, active_index)`) when opened from a `+N more` chip.
    pub zoom_stack: Option<(Vec<ZoomStackEntry>, usize)>,
    pub toast: Option<(String, f32, bool)>,
    pub toast_dirty: bool,
}

fn format_toast_msg(msg: &str) -> String {
    let trimmed = msg.trim();
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(trimmed.len() + 1);
    for c in first.to_uppercase() {
        out.push(c);
    }
    out.push_str(chars.as_str());
    if !out.ends_with('.') && !out.ends_with('!') && !out.ends_with('?') {
        out.push('.');
    }
    out
}

impl OutworldOverlayState {
    pub fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        let raw = msg.into();
        self.toast = Some((format_toast_msg(&raw), 2.6, is_error));
        self.toast_dirty = true;
    }

    pub fn clear_toast(&mut self) {
        if self.toast.take().is_some() {
            self.toast_dirty = true;
        }
    }

    pub fn clear_hover(&mut self) {
        if self.hand_preview.is_some() || self.compact_tooltip.is_some() {
            self.hand_preview = None;
            self.compact_tooltip = None;
            self.hover_dirty = true;
            self.hover_scale_t = 0.0;
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub enum ZoomModalButton {
    Close,
    QuickAction(ZoomQuickAction),
    Salvage(CardInstanceId),
    StackPrev,
    StackNext,
}

// ---------------------------------------------------------------------------
// Cursor Helpers
// ---------------------------------------------------------------------------

/// Pure click-routing guard: action buttons (`CONTINUE TO MAP`, `REPLAY FIGHT`, etc.) always win
/// over card inspection, and while the Post-Battle modal scrim covers the battlefield, only modal
/// loot cards (`ModalZoomCard`) and the bottom Hand tray may open Card Zoom.
pub fn should_allow_zoom_target(
    post_battle_modal_up: bool,
    over_action_button: bool,
    is_modal_card: bool,
    in_bottom_tray: bool,
) -> bool {
    if over_action_button {
        return false;
    }
    !post_battle_modal_up || is_modal_card || in_bottom_tray
}

pub fn cursor_to_design(window: &Window) -> Option<(Vec2, Vec2, f32)> {
    let cursor = window.cursor_position()?;
    let win = Vec2::new(window.width(), window.height());
    let k = layout::fit_scale(win);
    let offset_x = (win.x / k - DESIGN_W) * 0.5;
    let offset_y = (win.y / k - DESIGN_H) * 0.5;
    let design = Vec2::new(cursor.x / k - offset_x, cursor.y / k - offset_y);
    Some((cursor, design, window.scale_factor()))
}

pub fn point_in_node(
    cursor_logical: Vec2,
    scale_factor: f32,
    gt: &UiGlobalTransform,
    comp: &ComputedNode,
) -> bool {
    let size = comp.size();
    if size.x <= 1.0 || size.y <= 1.0 {
        return false;
    }
    let pos_phys = cursor_logical * scale_factor;
    let center = gt.translation;
    let half = size * 0.5;
    (pos_phys.x - center.x).abs() <= half.x && (pos_phys.y - center.y).abs() <= half.y
}

// ---------------------------------------------------------------------------
// Universal Hover + Click-to-Zoom Systems (All Screens, Z-Order Aware, Zero Rebuild)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn handle_global_hover_and_zoom(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    walk: Option<Res<super::OutworldWalkRunner>>,
    mut session: ResMut<OutworldSession>,
    outpost_ui: Res<OutpostUiState>,
    mut overlay: ResMut<OutworldOverlayState>,
    mut actions: MessageWriter<OutworldAction>,
    zoom_btns: Query<(&Interaction, &ZoomModalButton), Changed<Interaction>>,
    action_buttons: Query<
        (&UiGlobalTransform, &ComputedNode),
        (
            With<Button>,
            Without<ClickToZoomCard>,
            Without<ClickToZoomStack>,
            Without<ZoomModalButton>,
        ),
    >,
    hand_slots: Query<(&HandHoverSlot, &UiGlobalTransform, &ComputedNode)>,
    hover_targets: Query<(&OutpostHoverTarget, &UiGlobalTransform, &ComputedNode)>,
    zoom_cards: Query<(
        &ClickToZoomCard,
        &UiGlobalTransform,
        &ComputedNode,
        Option<&ZIndex>,
        Option<&ModalZoomCard>,
    )>,
    zoom_stacks: Query<(&ClickToZoomStack, &UiGlobalTransform, &ComputedNode, Option<&ZIndex>)>,
    playback_cards: Query<(&PlaybackInspectCard, &UiGlobalTransform, &ComputedNode, Option<&ZIndex>)>,
) {
    if walk.is_some() {
        return;
    }
    // 1. Handle Zoom Modal buttons & consume Escape cleanly so underlying screens don't also react!
    if session.zoomed_card.is_some() {
        if keys.just_pressed(KeyCode::Escape) {
            keys.clear_just_pressed(KeyCode::Escape);
            session.zoomed_card = None;
            overlay.zoom_stack = None;
            overlay.zoom_dirty = true;
            return;
        }
        for (inter, btn) in &zoom_btns {
            if *inter != Interaction::Pressed {
                continue;
            }
            match btn {
                ZoomModalButton::Close => {
                    session.zoomed_card = None;
                    overlay.zoom_stack = None;
                    overlay.zoom_dirty = true;
                }
                ZoomModalButton::QuickAction(qa) => {
                    match qa.clone() {
                        ZoomQuickAction::PackFromStash(id) => {
                            actions.write(OutworldAction::PackFromStash(id));
                        }
                        ZoomQuickAction::UnpackSlot(slot) => {
                            actions.write(OutworldAction::UnpackSlot(slot));
                        }
                        ZoomQuickAction::PlaceFromHand { hand_slot, lane } => {
                            actions.write(OutworldAction::PlaceFromHand {
                                hand_slot,
                                lane,
                                edge: StackEdge::Above,
                            });
                        }
                        ZoomQuickAction::ReturnBoardCard { lane, stack_idx } => {
                            actions.write(OutworldAction::ReturnBoardCard { lane, stack_idx });
                        }
                    }
                    session.zoomed_card = None;
                    overlay.zoom_stack = None;
                    overlay.zoom_dirty = true;
                }
                ZoomModalButton::Salvage(id) => {
                    actions.write(OutworldAction::SalvageStash(*id));
                    session.zoomed_card = None;
                    overlay.zoom_stack = None;
                    overlay.zoom_dirty = true;
                }
                ZoomModalButton::StackPrev => {
                    if let Some((items, idx)) = overlay.zoom_stack.as_mut()
                        && !items.is_empty()
                    {
                        *idx = if *idx == 0 { items.len() - 1 } else { *idx - 1 };
                        let (subj, qa) = items[*idx].clone();
                        session.zoomed_card = Some(ZoomedCard {
                            subject: subj,
                            quick_action: qa,
                            salvage_id: None,
                        });
                        overlay.zoom_dirty = true;
                    }
                }
                ZoomModalButton::StackNext => {
                    if let Some((items, idx)) = overlay.zoom_stack.as_mut()
                        && !items.is_empty()
                    {
                        *idx = (*idx + 1) % items.len();
                        let (subj, qa) = items[*idx].clone();
                        session.zoomed_card = Some(ZoomedCard {
                            subject: subj,
                            quick_action: qa,
                            salvage_id: None,
                        });
                        overlay.zoom_dirty = true;
                    }
                }
            }
        }
        overlay.clear_hover();
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some((cursor_logical, cursor_design, sf)) = cursor_to_design(window) else {
        overlay.clear_hover();
        return;
    };

    let is_dragging = outpost_ui.drag.as_ref().is_some_and(|d| d.dragging)
        || session.prep_drag.as_ref().is_some_and(|d| d.dragging);
    if is_dragging {
        overlay.clear_hover();
        return;
    }

    // 2. Left-click on any read-only / enemy / champion / scout / battle / modal-loot / buried-stack card -> open Card Zoom!
    // CRITICAL: yield to real UI action buttons (e.g. CONTINUE TO MAP, REPLAY FIGHT, MAP, FIGHT, UNARM)
    // and never inspect underlying board cards while the Post-Battle modal scrim is covering them!
    let post_battle_modal_up = session.screen == OutworldScreen::BattlePlayback
        && session.playback.as_ref().is_some_and(|p| p.finished);
    let in_bottom_tray = cursor_design.y >= DESIGN_H - BOTTOM_TRAY_H;
    let over_action_button = action_buttons
        .iter()
        .any(|(gt, comp)| point_in_node(cursor_logical, sf, gt, comp));

    if mouse.just_pressed(MouseButton::Left) && !over_action_button {
        // When a belt aura is armed/selected in Battle Prep, clicking a player lane should arm the aura, not zoom.
        let arming_belt_aura = session.screen == OutworldScreen::BattlePrep
            && session.selected_belt_slot.is_some();

        if !post_battle_modal_up
            && !arming_belt_aura
            && let Some((stack_comp, _, _, _)) = zoom_stacks
                .iter()
                .filter(|(_, gt, comp, _)| point_in_node(cursor_logical, sf, gt, comp))
                .max_by_key(|(_, _, comp, z)| (comp.stack_index(), z.map_or(0, |zi| zi.0)))
            && let Some((first_subj, first_qa)) = stack_comp.0.first().cloned()
        {
            overlay.zoom_stack = Some((stack_comp.0.clone(), 0));
            session.zoomed_card = Some(ZoomedCard {
                subject: first_subj,
                quick_action: first_qa,
                salvage_id: None,
            });
            overlay.zoom_dirty = true;
            overlay.clear_hover();
            return;
        }

        if let Some((card, _, _, _, _)) = zoom_cards
            .iter()
            .filter(|(_, gt, comp, _, modal)| {
                should_allow_zoom_target(
                    post_battle_modal_up,
                    over_action_button,
                    modal.is_some(),
                    in_bottom_tray,
                ) && point_in_node(cursor_logical, sf, gt, comp)
            })
            .max_by_key(|(_, _, comp, z, modal)| {
                (
                    modal.is_some(),
                    comp.stack_index(),
                    z.map_or(0, |zi| zi.0),
                )
            })
        {
            overlay.zoom_stack = None;
            session.zoomed_card = Some(ZoomedCard {
                subject: card.subject.clone(),
                quick_action: card.quick_action.clone(),
                salvage_id: None,
            });
            overlay.zoom_dirty = true;
            overlay.clear_hover();
            return;
        }

        if session.screen == OutworldScreen::BattlePlayback
            && !post_battle_modal_up
            && let Some((card, _, _, _)) = playback_cards
                .iter()
                .filter(|(_, gt, comp, _)| point_in_node(cursor_logical, sf, gt, comp))
                .max_by_key(|(_, _, comp, z)| (comp.stack_index(), z.map_or(0, |zi| zi.0)))
        {
            overlay.zoom_stack = None;
            session.zoomed_card = Some(ZoomedCard {
                subject: card.0.clone(),
                quick_action: None,
                salvage_id: None,
            });
            overlay.zoom_dirty = true;
            overlay.clear_hover();
            return;
        }
    }

    // 3. Hand/Pack Hover Magnifier (ALL screens! Uses pre-fight Hand snapshot while combat is live,
    //    and never falls back to an empty Outpost pack during Wipe / Champion terminal modals!).
    let terminal_hand_buf: [Option<CardInstance>; crate::outworld::MAX_HAND_SLOTS];
    let hand_slice: &[Option<CardInstance>] =
        if let Some(pb) = session.playback.as_ref() {
            if !pb.finished {
                &pb.pre_hand
            } else if session.state.expedition.is_none() {
                terminal_hand_buf = std::array::from_fn(|i| {
                    if i == SAFE_SLOT_INDEX && pb.report.wiped {
                        pb.report.safe_slot_rescued.clone()
                    } else if !pb.report.wiped {
                        pb.pre_hand[i].clone()
                    } else {
                        None
                    }
                });
                &terminal_hand_buf
            } else {
                &session.state.expedition.as_ref().unwrap().hand
            }
        } else {
            match &session.state.expedition {
                Some(exp) => &exp.hand,
                None => &session.state.pack,
            }
        };

    let mut next_hand_preview: Option<HandCardPreview> = None;
    for (slot, gt, comp) in &hand_slots {
        if point_in_node(cursor_logical, sf, gt, comp) {
            if let Some(card) = hand_slice.get(slot.slot_idx).and_then(|o| o.as_ref()) {
                next_hand_preview = Some(HandCardPreview {
                    slot_idx: slot.slot_idx,
                    card: card.clone(),
                    center_x: slot.center_x,
                    is_safe: slot.slot_idx == SAFE_SLOT_INDEX,
                });
            }
            break;
        }
    }

    // 4. Compact non-card tooltips ONLY (Aura tokens, empty Safe Slot, Salvage).
    let mut next_tip: Option<CompactTooltip> = None;
    if next_hand_preview.is_none() {
        for (target, gt, comp) in &hover_targets {
            if !point_in_node(cursor_logical, sf, gt, comp) {
                continue;
            }
            next_tip = match target {
                OutpostHoverTarget::InkPressAura(id) => {
                    let price = aura_ink_price(*id);
                    Some(CompactTooltip::Aura {
                        aura_id: *id,
                        price: Some(price),
                        affordable: session.state.ink >= price,
                        belt_full: session.state.aura_belt.len() >= MAX_AURA_BELT,
                        anchor_x: cursor_design.x,
                        anchor_top: cursor_design.y,
                    })
                }
                OutpostHoverTarget::BeltAura(id) => Some(CompactTooltip::Aura {
                    aura_id: *id,
                    price: None,
                    affordable: true,
                    belt_full: false,
                    anchor_x: cursor_design.x,
                    anchor_top: DESIGN_H - BOTTOM_TRAY_H - 8.0,
                }),
                OutpostHoverTarget::SafeSlot => Some(CompactTooltip::SafeSlot {
                    anchor_x: cursor_design.x,
                }),
                OutpostHoverTarget::Salvage => Some(CompactTooltip::Salvage {
                    anchor_x: cursor_design.x,
                    anchor_top: cursor_design.y,
                }),
                OutpostHoverTarget::StashCard(_)
                | OutpostHoverTarget::PackSlot(_)
                | OutpostHoverTarget::ChampionCard { .. } => None,
            };
            if next_tip.is_some() {
                break;
            }
        }
    }

    if overlay.hand_preview != next_hand_preview || overlay.compact_tooltip != next_tip {
        if overlay.hand_preview != next_hand_preview {
            overlay.hover_scale_t = 0.0;
        }
        overlay.hand_preview = next_hand_preview;
        overlay.compact_tooltip = next_tip;
        overlay.hover_dirty = true;
    }
}

// ---------------------------------------------------------------------------
// Rebuild Hover Overlay (Real Magnified Hand Card + Side Meta Pill + Slot Highlight)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn rebuild_hover_overlay(
    mut commands: Commands,
    time: Res<Time>,
    walk: Option<Res<super::OutworldWalkRunner>>,
    session: Res<OutworldSession>,
    mut overlay: ResMut<OutworldOverlayState>,
    fonts: Res<CardFonts>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<OutworldCardTextureCache>,
    hover_root_q: Query<Entity, With<OutworldHoverRoot>>,
    mut magnifier_q: Query<&mut UiTransform, With<HoverMagnifierCard>>,
) {
    // Smooth 0.10s magnification transition without rebuilding the hover overlay tree.
    if !overlay.hover_dirty {
        if overlay.hand_preview.is_some() && overlay.hover_scale_t < 1.0 {
            overlay.hover_scale_t = (overlay.hover_scale_t + time.delta_secs() / 0.10).min(1.0);
            let u = overlay.hover_scale_t;
            let eased = 1.0 - (1.0 - u) * (1.0 - u);
            let s = 0.90 + 0.10 * eased;
            for mut tf in &mut magnifier_q {
                tf.scale = Vec2::splat(s);
            }
        }
        return;
    }
    overlay.hover_dirty = false;
    let initial_scale = if walk.is_some() {
        overlay.hover_scale_t = 1.0;
        1.0
    } else {
        overlay.hover_scale_t = 0.0;
        0.90
    };
    let Ok(root) = hover_root_q.single() else {
        return;
    };
    commands.entity(root).despawn_related::<Children>();

    if session.zoomed_card.is_some() {
        return;
    }

    // A. Full-Card Hand Hover Magnifier (`270×378` actual rendered card + hovered slot highlight + side badges!)
    if let Some(prev) = &overlay.hand_preview {
        let Some(tex) = cache.get_or_render_instance(&art, &mut images, &session.defs, &prev.card)
        else {
            return;
        };
        let card_w = 270.0;
        let card_h = 378.0;
        let card_left = (prev.center_x - card_w * 0.5).clamp(24.0, DESIGN_W - card_w - 24.0);
        let bottom = BOTTOM_TRAY_H + 14.0;

        // Collect ONLY concise non-redundant meta badges (never duplicate card text!).
        let mut meta_lines: Vec<(&'static str, String, Color)> = Vec::new();
        if prev.is_safe {
            meta_lines.push((
                "SAFE SLOT #1",
                "Survives Wipe if unplayed.".to_string(),
                BRASS,
            ));
        }
        if let Some(mark) = prev.card.mark {
            meta_lines.push((
                mark.label(),
                mark.description().to_string(),
                LEGENDARY_ORANGE,
            ));
        }
        if prev.card.is_true {
            if let Some((partner, result)) = fusion_partner_info(&prev.card.card_id) {
                meta_lines.push((
                    "★ TRUE · FUSION",
                    format!("Fuses with ★ {partner} → {result}"),
                    BRASS,
                ));
            }
        } else if prev.card.fights_survived > 0 {
            let filled = "◆".repeat(prev.card.fights_survived.min(TRUE_FIGHTS_REQUIRED) as usize);
            let hollow = "◇".repeat(
                TRUE_FIGHTS_REQUIRED.saturating_sub(prev.card.fights_survived) as usize,
            );
            meta_lines.push((
                "TRUE PROGRESS",
                format!(
                    "{filled}{hollow} ({}/{TRUE_FIGHTS_REQUIRED} fights)",
                    prev.card.fights_survived
                ),
                PARCHMENT_TEXT,
            ));
        }

        commands.entity(root).with_children(|layer| {
            // 1. Crisp brass highlight frame directly around the hovered Hand slot so slot <-> preview link is obvious!
            let slot_left = prev.center_x - CARD_HAND_W * 0.5 - 3.0;
            layer.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(slot_left),
                    bottom: Val::Px(23.0),
                    width: Val::Px(CARD_HAND_W + 6.0),
                    height: Val::Px(CARD_HAND_H + 6.0),
                    border: UiRect::all(Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(LEGENDARY_ORANGE),
                Pickable::IGNORE,
            ));

            // 2. The ACTUAL crisp rendered card (`270×378`) with smooth pop-in scale!
            layer
                .spawn((
                    HoverMagnifierCard,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(card_left),
                        bottom: Val::Px(bottom),
                        width: Val::Px(card_w),
                        height: Val::Px(card_h),
                        border: UiRect::all(Val::Px(2.5)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(OBSIDIAN),
                    BorderColor::all(if prev.is_safe {
                        BRASS
                    } else {
                        rarity_color(prev.card.rarity)
                    }),
                    UiTransform::from_scale(Vec2::splat(initial_scale)),
                    Pickable::IGNORE,
                ))
                .with_children(|frame| {
                    frame.spawn((
                        ImageNode::new(tex),
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                });

            // 3. Optional compact meta card positioned cleanly BESIDE the magnified card (zero Stash hint overlap!).
            if !meta_lines.is_empty() {
                let side_w = 248.0;
                let place_right = card_left + card_w + 10.0 + side_w < DESIGN_W - 20.0;
                let side_left = if place_right {
                    card_left + card_w + 10.0
                } else {
                    (card_left - side_w - 10.0).max(20.0)
                };
                layer
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(side_left),
                            bottom: Val::Px(bottom),
                            width: Val::Px(side_w),
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            row_gap: Val::Px(8.0),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(7.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.058, 0.048, 0.044)),
                        BorderColor::all(BRASS),
                        Pickable::IGNORE,
                    ))
                    .with_children(|pill| {
                        for (hdr, body, col_c) in meta_lines {
                            pill.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(2.0),
                                ..default()
                            })
                            .with_children(|blk| {
                                spawn_rich_text(
                                    blk,
                                    hdr,
                                    fonts.font(&fonts.serif_bold, 11.5),
                                    &fonts,
                                    col_c,
                                );
                                blk.spawn((
                                    Text::new(body),
                                    fonts.font(&fonts.serif_regular, 13.0),
                                    TextColor(PARCHMENT_TEXT),
                                    TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                                    Node {
                                        max_width: Val::Px(side_w - 24.0),
                                        ..default()
                                    },
                                ));
                            });
                        }
                    });
            }
        });
        return;
    }

    // B. Compact non-card tooltips (Aura tokens, empty Safe Slot, Salvage).
    let Some(tip) = &overlay.compact_tooltip else {
        return;
    };

    let (title, meta, body, extra, left, bottom) = match tip {
        CompactTooltip::Aura {
            aura_id,
            price,
            affordable,
            belt_full,
            anchor_x,
            anchor_top,
        } => {
            let def = aura(*aura_id);
            let glyph = match def.kind {
                AuraKind::Lane => "◈",
                AuraKind::Team => "✦",
            };
            let scope = match def.kind {
                AuraKind::Lane => "Lane Aura · ×2 charges · 1 fight",
                AuraKind::Team => "Team Aura · 1 fight",
            };
            let rule = rich_text::parse(def.text)
                .into_iter()
                .map(|r| r.text)
                .collect::<Vec<_>>()
                .join("");
            let ex = match price {
                Some(p) if *belt_full => {
                    Some(format!("{p} Ink · Belt full ({MAX_AURA_BELT}/{MAX_AURA_BELT})."))
                }
                Some(p) if !*affordable => {
                    Some(format!("Costs {p} Ink — salvage Stash cards for Ink."))
                }
                Some(p) => Some(format!("Costs {p} Ink — click to press onto Aura Belt.")),
                None => Some(
                    "Armed auras last 1 fight · drag or click in Battle Prep to arm.".to_string(),
                ),
            };
            let w = 420.0;
            let l = (*anchor_x - w * 0.5).clamp(24.0, DESIGN_W - w - 24.0);
            let b = (DESIGN_H - *anchor_top + 18.0).clamp(BOTTOM_TRAY_H + 14.0, DESIGN_H - 180.0);
            (
                format!("{glyph} {}", def.name.to_uppercase()),
                scope.to_string(),
                rule,
                ex,
                l,
                b,
            )
        }
        CompactTooltip::SafeSlot { anchor_x } => {
            let w = 420.0;
            let l = (*anchor_x - w * 0.5).clamp(24.0, DESIGN_W - w - 24.0);
            (
                "SAFE SLOT #1 (BRASS-LOCKED)".to_string(),
                "WIPE PROTECTION".to_string(),
                "Whichever single card sits unplayed in Slot #1 survives an Instant Wipe at 0 HP."
                    .to_string(),
                Some("Drag any card here to protect it. Deploying it puts it at risk.".to_string()),
                l,
                BOTTOM_TRAY_H + 14.0,
            )
        }
        CompactTooltip::Salvage {
            anchor_x,
            anchor_top,
        } => {
            let w = 420.0;
            let l = (*anchor_x - w * 0.5).clamp(24.0, DESIGN_W - w - 24.0);
            let b = (DESIGN_H - *anchor_top + 18.0).clamp(BOTTOM_TRAY_H + 14.0, DESIGN_H - 180.0);
            (
                "SALVAGE → INK".to_string(),
                "+3 COMMON · +5 RARE · +8 EPIC · +12 LEGENDARY".to_string(),
                "Drag any unwanted Stash card here to convert it into Ink for the Ink Press."
                    .to_string(),
                None,
                l,
                b,
            )
        }
    };

    commands.entity(root).with_children(|layer| {
        layer
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(left),
                    bottom: Val::Px(bottom),
                    width: Val::Px(420.0),
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(12.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(5.0),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.055, 0.048, 0.068)),
                BorderColor::all(BRASS),
                Pickable::IGNORE,
            ))
            .with_children(|box_el| {
                spawn_rich_text(
                    box_el,
                    title,
                    fonts.font(&fonts.serif_bold, 16.0),
                    &fonts,
                    PARCHMENT_TEXT,
                );
                spawn_rich_text(
                    box_el,
                    meta,
                    fonts.font(&fonts.serif_bold, 11.5),
                    &fonts,
                    BRASS,
                );
                box_el.spawn((
                    Text::new(body),
                    fonts.font(&fonts.serif_regular, 14.0),
                    TextColor(PARCHMENT_TEXT),
                    TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                    Node {
                        max_width: Val::Px(388.0),
                        ..default()
                    },
                ));
                if let Some(ex) = extra {
                    box_el.spawn((
                        Text::new(ex),
                        fonts.font(&fonts.serif_regular, 12.5),
                        TextColor(BRASS),
                        TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                        Node {
                            max_width: Val::Px(388.0),
                            ..default()
                        },
                    ));
                }
            });
    });
}

// ---------------------------------------------------------------------------
// Rebuild Universal Card Zoom Modal (`OutworldZoomRoot`)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn rebuild_zoom_overlay(
    mut commands: Commands,
    session: Res<OutworldSession>,
    mut overlay: ResMut<OutworldOverlayState>,
    fonts: Res<CardFonts>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<OutworldCardTextureCache>,
    zoom_root_q: Query<Entity, With<OutworldZoomRoot>>,
) {
    if !overlay.zoom_dirty {
        return;
    }
    overlay.zoom_dirty = false;
    let Ok(root) = zoom_root_q.single() else {
        return;
    };
    commands.entity(root).despawn_related::<Children>();

    let Some(zoomed) = &session.zoomed_card else {
        return;
    };

    let (tex, def_opt, style, context_tag, fights_survived, copied_from) = match &zoomed.subject {
        CardInspectSubject::Instance(card) => {
            let Some(def) = session.def_named(&card.card_id).cloned() else {
                return;
            };
            let stats = card.effective_stats(&def);
            let style = CardPrintStyle::from_instance(card);
            let tex = cache.get_or_render_styled(&art, &mut images, &def, style, stats);
            let eff_cost = card.effective_tier_cost(&def);
            let tier_str = if card.mark == Some(CardMark::Frugal) {
                format!("Tier {} → {eff_cost}★ (FRUGAL)", def.tier.roman())
            } else {
                format!("Tier {} ({eff_cost}★)", def.tier.roman())
            };
            (
                tex,
                Some(def),
                style,
                format!("{} · {tier_str}", card.rarity.label()),
                Some(card.fights_survived),
                None,
            )
        }
        CardInspectSubject::Encounter {
            unit,
            lane,
            context_label,
        } => {
            let Some(def) = find_def_or_token(&session.defs, &unit.card_id) else {
                return;
            };
            let spec = unit.to_unit_spec(&def);
            let style = CardPrintStyle {
                rarity: unit.rarity,
                is_true: unit.is_true,
                mark: unit.mark,
                print_seed: 0,
            };
            let tex =
                cache.get_or_render_styled(&art, &mut images, &def, style, (spec.pwr, spec.hp));
            (
                tex,
                Some(def.clone()),
                style,
                format!(
                    "{context_label} · Lane {} · {} ({}★)",
                    lane + 1,
                    unit.rarity.label(),
                    unit.effective_tier_cost(&def)
                ),
                None,
                None,
            )
        }
        CardInspectSubject::LiveUnit {
            card_id,
            style,
            pwr,
            hp,
            buffed,
            copied_from,
            side_label,
            lane,
        } => {
            let Some(def) = find_def_or_token(&session.defs, card_id) else {
                return;
            };
            let copied = copied_from.as_ref().and_then(|from| {
                find_def_or_token(&session.defs, from).map(|src| CopiedIdea {
                    text: src.idea_text.to_string(),
                    from: from.clone(),
                    inherited: def.idea_text.is_empty(),
                })
            });
            let tex = cache.get_or_render_live(
                &art,
                &mut images,
                &def,
                *style,
                (*pwr, *hp),
                *buffed,
                copied.as_ref(),
            );
            (
                tex,
                Some(def),
                *style,
                format!("{side_label} · Lane {} · Live {pwr}/{hp}", lane + 1),
                None,
                copied_from.clone(),
            )
        }
    };

    let card_w = 380.0;
    let card_h = 532.0;

    commands.entity(root).with_children(|layer| {
        layer
            .spawn((
                Button,
                ZoomModalButton::Close,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(DESIGN_W),
                    height: Val::Px(DESIGN_H),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.015, 0.012, 0.012, 0.85)),
            ))
            .with_children(|backdrop| {
                // Top-aligned showcase row so Card & Contextual Sidebar align crisply along their top edge!
                backdrop
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::FlexStart,
                            column_gap: Val::Px(28.0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|row| {
                        row.spawn((
                            Button,
                            ZoomModalButton::Close,
                            Node {
                                width: Val::Px(card_w),
                                height: Val::Px(card_h),
                                border: UiRect::all(Val::Px(3.0)),
                                border_radius: BorderRadius::all(Val::Px(12.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(OBSIDIAN),
                            BorderColor::all(rarity_color(style.rarity)),
                        ))
                        .with_children(|c| {
                            c.spawn((
                                ImageNode::new(tex),
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                        });

                        row.spawn((
                            Node {
                                width: Val::Px(356.0),
                                padding: UiRect::axes(Val::Px(22.0), Val::Px(20.0)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(12.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.068, 0.056, 0.048)),
                            BorderColor::all(BRASS),
                        ))
                        .with_children(|side| {
                            spawn_rich_text(
                                side,
                                context_tag,
                                fonts.font(&fonts.serif_bold, 14.5),
                                &fonts,
                                BRASS,
                            );

                            if let Some(mark) = style.mark {
                                spawn_sidebar_block(
                                    side,
                                    &fonts,
                                    &format!("PRINT MARK · {}", mark.label()),
                                    mark.description(),
                                    LEGENDARY_ORANGE,
                                );
                            }

                            if style.rarity == Rarity::Legendary
                                && let Some(def) = &def_opt
                            {
                                spawn_sidebar_block(
                                    side,
                                    &fonts,
                                    "LEGENDARY PRINT",
                                    legendary_idea_note(def.name),
                                    LEGENDARY_ORANGE,
                                );
                            }

                            if let Some(def) = &def_opt {
                                if let Some(lin) = def.lineage {
                                    spawn_sidebar_block(
                                        side,
                                        &fonts,
                                        "CURATED FUSION",
                                        &format!("Forged from {lin}."),
                                        BRASS,
                                    );
                                } else if style.is_true {
                                    let fusion_txt = match fusion_partner_info(def.name) {
                                        Some((partner, result)) => format!(
                                            "True form unlocked. Drag onto ★ {partner} in Outpost Stash to Fuse → {result}!"
                                        ),
                                        None => "True form unlocked.".to_string(),
                                    };
                                    spawn_sidebar_block(
                                        side,
                                        &fonts,
                                        "★ TRUE FORM",
                                        &fusion_txt,
                                        BRASS,
                                    );
                                } else if def.awoken.is_some() {
                                    let survived = fights_survived.unwrap_or(0);
                                    let rem = TRUE_FIGHTS_REQUIRED.saturating_sub(survived);
                                    let filled =
                                        "◆".repeat(survived.min(TRUE_FIGHTS_REQUIRED) as usize);
                                    let hollow = "◇".repeat(rem as usize);
                                    let awoken_rule = plain_card_rule_for(def, true, style.rarity);
                                    let body = format!(
                                        "{filled}{hollow} ({survived}/{TRUE_FIGHTS_REQUIRED} fights). Next True form: {awoken_rule}"
                                    );
                                    spawn_sidebar_block(
                                        side,
                                        &fonts,
                                        "REVEAL ★ TRUE",
                                        &body,
                                        PARCHMENT_TEXT,
                                    );
                                }
                            }

                            if let Some(from) = copied_from {
                                spawn_sidebar_block(
                                    side,
                                    &fonts,
                                    "COPIED IDEA",
                                    &format!("Currently carrying {from}'s idea."),
                                    Color::srgb(0.45, 0.72, 0.96),
                                );
                            }

                            // Buried Stack browser controls when opened from a `+N more` chip!
                            if let Some((items, idx)) = &overlay.zoom_stack
                                && items.len() > 1
                            {
                                side.spawn(Node {
                                    width: Val::Px(312.0),
                                    flex_direction: FlexDirection::Row,
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(8.0),
                                    ..default()
                                })
                                .with_children(|nav| {
                                    nav.spawn((
                                        Button,
                                        ZoomModalButton::StackPrev,
                                        Node {
                                            width: Val::Px(86.0),
                                            height: Val::Px(30.0),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(4.0)),
                                            ..default()
                                        },
                                        BackgroundColor(SLOT_BG),
                                        BorderColor::all(BRASS_DIM),
                                    ))
                                    .with_children(|b| {
                                        b.spawn(text_node(
                                            "< PREV",
                                            fonts.font(&fonts.serif_bold, 11.5),
                                            PARCHMENT_TEXT,
                                        ));
                                    });
                                    nav.spawn(text_node(
                                        format!("BURIED {} / {}", idx + 1, items.len()),
                                        fonts.font(&fonts.serif_bold, 12.0),
                                        BRASS,
                                    ));
                                    nav.spawn((
                                        Button,
                                        ZoomModalButton::StackNext,
                                        Node {
                                            width: Val::Px(86.0),
                                            height: Val::Px(30.0),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(4.0)),
                                            ..default()
                                        },
                                        BackgroundColor(SLOT_BG),
                                        BorderColor::all(BRASS_DIM),
                                    ))
                                    .with_children(|b| {
                                        b.spawn(text_node(
                                            "NEXT >",
                                            fonts.font(&fonts.serif_bold, 11.5),
                                            PARCHMENT_TEXT,
                                        ));
                                    });
                                });
                            }

                            side.spawn(Node {
                                width: Val::Px(312.0),
                                margin: UiRect::top(Val::Px(8.0)),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|acts| {
                                if let Some(qa) = &zoomed.quick_action {
                                    let pack_full = matches!(qa, ZoomQuickAction::PackFromStash(_))
                                        && session.state.pack_count() >= crate::outworld::MAX_DEPART_PACK;
                                    if pack_full {
                                        acts.spawn((
                                            Node {
                                                width: Val::Px(312.0),
                                                height: Val::Px(38.0),
                                                align_items: AlignItems::Center,
                                                justify_content: JustifyContent::Center,
                                                border: UiRect::all(Val::Px(1.0)),
                                                border_radius: BorderRadius::all(Val::Px(5.0)),
                                                ..default()
                                            },
                                            BackgroundColor(SLOT_BG),
                                            BorderColor::all(BRASS_DIM),
                                        ))
                                        .with_children(|b| {
                                            b.spawn(text_node(
                                                "PACK FULL (8/8) — Unpack a slot first",
                                                fonts.font(&fonts.serif_bold, 12.0),
                                                MUTED_TEXT,
                                            ));
                                        });
                                    } else {
                                        let lbl = match qa {
                                            ZoomQuickAction::PackFromStash(_) => {
                                                "PACK INTO EXPEDITION".to_string()
                                            }
                                            ZoomQuickAction::UnpackSlot(_) => {
                                                "RETURN TO STASH".to_string()
                                            }
                                            ZoomQuickAction::PlaceFromHand { lane, .. } => {
                                                format!("PLACE ON LANE {}", lane + 1)
                                            }
                                            ZoomQuickAction::ReturnBoardCard { .. } => {
                                                "RETURN TO HAND".to_string()
                                            }
                                        };
                                        acts.spawn((
                                            Button,
                                            ZoomModalButton::QuickAction(qa.clone()),
                                            Node {
                                                width: Val::Px(312.0),
                                                height: Val::Px(40.0),
                                                align_items: AlignItems::Center,
                                                justify_content: JustifyContent::Center,
                                                border: UiRect::all(Val::Px(1.5)),
                                                border_radius: BorderRadius::all(Val::Px(5.0)),
                                                ..default()
                                            },
                                            BackgroundColor(BRASS),
                                            BorderColor::all(PARCHMENT_TEXT),
                                        ))
                                        .with_children(|b| {
                                            b.spawn(text_node(
                                                lbl,
                                                fonts.font(&fonts.serif_bold, 14.0),
                                                DARK_INK,
                                            ));
                                        });
                                    }
                                }

                                if let Some((id, ink_gain)) = zoomed.salvage_id {
                                    acts.spawn((
                                        Button,
                                        ZoomModalButton::Salvage(id),
                                        Node {
                                            width: Val::Px(312.0),
                                            height: Val::Px(36.0),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border: UiRect::all(Val::Px(1.2)),
                                            border_radius: BorderRadius::all(Val::Px(5.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.24, 0.08, 0.08, 0.92)),
                                        BorderColor::all(CRIMSON_ACCENT),
                                    ))
                                    .with_children(|b| {
                                        b.spawn(text_node(
                                            format!("SALVAGE FOR +{ink_gain} INK"),
                                            fonts.font(&fonts.serif_bold, 13.0),
                                            PARCHMENT_TEXT,
                                        ));
                                    });
                                }

                                acts.spawn((
                                    Button,
                                    ZoomModalButton::Close,
                                    Node {
                                        width: Val::Px(312.0),
                                        height: Val::Px(36.0),
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        border: UiRect::all(Val::Px(1.2)),
                                        border_radius: BorderRadius::all(Val::Px(5.0)),
                                        ..default()
                                    },
                                    BackgroundColor(PANEL_BG),
                                    BorderColor::all(BRASS_DIM),
                                ))
                                .with_children(|b| {
                                    b.spawn(text_node(
                                        "CLOSE  (ESC)",
                                        fonts.font(&fonts.serif_bold, 13.0),
                                        MUTED_TEXT,
                                    ));
                                });
                            });
                        });
                    });
            });
    });
}

fn spawn_sidebar_block(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    heading: &str,
    body: &str,
    heading_color: Color,
) {
    parent
        .spawn((
            Node {
                width: Val::Px(312.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(9.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(4.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(SLOT_BG),
            BorderColor::all(Color::srgba(0.92, 0.90, 0.95, 0.12)),
        ))
        .with_children(|blk| {
            spawn_rich_text(
                blk,
                heading,
                fonts.font(&fonts.serif_bold, 12.0),
                fonts,
                heading_color,
            );
            blk.spawn((
                Text::new(body),
                fonts.font(&fonts.serif_regular, 14.0),
                TextColor(PARCHMENT_TEXT),
                TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                Node {
                    max_width: Val::Px(288.0),
                    ..default()
                },
            ));
        });
}

// ---------------------------------------------------------------------------
// Auto-Fading Non-Overlapping Status Toast (Docked Inside Quiet Right-HUD Zone)
// ---------------------------------------------------------------------------

pub fn tick_and_rebuild_toast(
    mut commands: Commands,
    time: Res<Time>,
    mut overlay: ResMut<OutworldOverlayState>,
    fonts: Res<CardFonts>,
    toast_root_q: Query<Entity, With<OutworldToastRoot>>,
) {
    if let Some((_, ref mut ttl, _)) = overlay.toast {
        *ttl -= time.delta_secs();
        if *ttl <= 0.0 {
            overlay.toast = None;
            overlay.toast_dirty = true;
        }
    }

    if !overlay.toast_dirty {
        return;
    }
    overlay.toast_dirty = false;
    let Ok(root) = toast_root_q.single() else {
        return;
    };
    commands.entity(root).despawn_related::<Children>();

    let Some((msg, _, is_error)) = &overlay.toast else {
        return;
    };

    let border = if *is_error {
        CRIMSON_ACCENT
    } else {
        EMERALD_ACCENT
    };
    // Docked cleanly inside the quiet right zone of the 58px Top HUD bar (`top: 12px, right: 176px`)
    // so it NEVER overlaps the Parchment Map border, Stash border, or Enemy Lane 3 socket!
    commands.entity(root).with_children(|layer| {
        layer
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(176.0),
                    top: Val::Px(12.0),
                    max_width: Val::Px(360.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.2)),
                    border_radius: BorderRadius::all(Val::Px(14.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.055, 0.045, 0.042)),
                BorderColor::all(border),
                Pickable::IGNORE,
            ))
            .with_children(|pill| {
                pill.spawn((
                    Text::new(msg),
                    fonts.font(&fonts.serif_bold, 12.5),
                    TextColor(PARCHMENT_TEXT),
                    TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                    Node {
                        max_width: Val::Px(332.0),
                        ..default()
                    },
                ));
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_battle_modal_click_routing_blocks_underlying_board_and_yields_to_buttons() {
        // Clicking CONTINUE TO MAP / REPLAY FIGHT directly over a surviving Knight must NEVER open Zoom!
        assert!(
            !should_allow_zoom_target(true, true, false, false),
            "action buttons must always beat underlying board cards"
        );
        assert!(
            !should_allow_zoom_target(true, true, true, false),
            "action buttons must beat modal cards if overlapping"
        );
        // Clicking empty scrim over a hidden surviving Knight must NOT open Zoom.
        assert!(
            !should_allow_zoom_target(true, false, false, false),
            "underlying board units behind Post-Battle scrim must not be clickable"
        );
        // Clicking a ModalZoomCard (loot card) or bottom Hand card IS allowed.
        assert!(should_allow_zoom_target(true, false, true, false));
        assert!(should_allow_zoom_target(true, false, false, true));
        // During live combat (no modal), board cards are clickable unless over a button.
        assert!(should_allow_zoom_target(false, false, false, false));
        assert!(!should_allow_zoom_target(false, true, false, false));
    }

    #[test]
    fn toast_formatter_title_cases_and_punctuates_errors() {
        assert_eq!(
            format_toast_msg("place at least 1 card on the board before fighting"),
            "Place at least 1 card on the board before fighting."
        );
        assert_eq!(format_toast_msg("Placed on Lane 1."), "Placed on Lane 1.");
    }
}
