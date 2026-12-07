//! Outpost Screen & Champion Inspect (`src/outworld_ui/outpost.rs`) — Wave 2 Slice 3 (`makscee/games#38`).
//!
//! Implements Council Views `1 · Outpost` and `1b · Champion Inspect` on the calm
//! dark-walnut / obsidian / brass grammar with zero decorative desk clutter:
//! - Strict 2-scale card discipline (`0.84×` Stash & Champion Inspect, `0.55×` 10-slot Pack,
//!   uniform `84×84` square Aura Relic portrait art tokens on Ink Press & Aura Belt).
//! - Color, WoW Rarity, and `★ True` filter pills + pagination over the Stash grid.
//! - Direct Drag-to-Fuse in Stash (no dedicated Fusion Altar panel): dragging a `★ True` card
//!   highlights compatible `★ True` fusion partners and hovering shows the Fusion preview chip
//!   (`result name + inherited Rarity`); dropping crafts the Fusion directly into Stash.
//! - Drag-to-Salvage → Ink drop zone (`+3–12 Ink` by rarity) and `< 4` Stash free plain Common
//!   Recruit Kit recovery.
//! - Ink Press shelf with all 5 consumable auras, real `84×84` Aura portrait art, unaffordable
//!   dimming, hover tooltip, and click-to-press onto the 3-slot Aura Belt.
//! - 100% visible Depth 10 Outpost Champion scout panel (`Inspect Board`, `Preview Map`) and
//!   full-scale View `1b · Champion Inspect` (5 lanes at `0.84×`, upward-peeking stacks at
//!   `PEEK = 32.0`, lane aura tabs tucked under front cards, Team Auras, and Back-to-Stash).

use bevy::{prelude::*, text::LineBreak, ui::UiGlobalTransform};

use crate::{
    board::{PEEK, SHOWN_BURIED},
    card_ui::{CardArtEngine, CardFonts},
    cards::{AuraId, AuraKind, CardColor, CardDef, aura},
    layout::{self, DESIGN_H, DESIGN_W, LANES},
    outworld::{
        AuraPlacement, CardInstance, CardInstanceId, CardMark, EncounterUnit, MAX_AURA_BELT,
        MAX_DEPART_PACK, MAX_STASH_DISPLAY, OutworldState, RECRUIT_KIT_THRESHOLD, Rarity,
        SAFE_SLOT_INDEX, aura_ink_price, legendary_idea_note,
    },
    outworld_ui::{
        AURA_TOKEN_SZ, BRASS, BRASS_DIM, CARD_BOARD_H, CARD_BOARD_W, CARD_HAND_H, CARD_HAND_W,
        CRIMSON_ACCENT, DARK_INK, EMERALD_ACCENT, LEGENDARY_ORANGE, MUTED_TEXT, OBSIDIAN,
        OutworldAction, OutworldCardTextureCache, OutworldScreen, OutworldSession,
        OutworldUiButton, PANEL_BG, PARCHMENT_TEXT, SLOT_BG, rarity_color, spawn_rich_text,
        text_node,
    },
    rich_text,
};

// ---------------------------------------------------------------------------
// Palette & Layout Constants (Council View 1 & View 1b exact proportions)
// ---------------------------------------------------------------------------

pub const STASH_PAGE_SIZE: usize = 10; // 5 cols × 2 rows at 0.84× (`188×264`)
const DRAG_THRESHOLD_PX: f32 = 8.0;

const PLATE_BG: Color = Color::srgba(0.072, 0.064, 0.094, 0.94);
const PLATE_LINE: Color = Color::srgba(0.92, 0.90, 0.95, 0.14);
const WELL_BG: Color = Color::srgba(0.025, 0.021, 0.032, 0.95);
const BRASS_HI: Color = Color::srgb(0.90, 0.80, 0.59);
const INK_BLUE: Color = Color::srgb(0.49, 0.56, 0.85);
const PARCHMENT_SEAL_BG: Color = Color::srgb(0.925, 0.894, 0.820);
const PARCHMENT_SEAL_INK: Color = Color::srgb(0.431, 0.165, 0.118);

pub fn card_color_dot(c: CardColor) -> Color {
    match c {
        CardColor::Gold => Color::srgb(0.831, 0.753, 0.541),
        CardColor::Crimson => Color::srgb(0.722, 0.278, 0.224),
        CardColor::Cobalt => Color::srgb(0.643, 0.776, 0.831),
        CardColor::Emerald => Color::srgb(0.576, 0.729, 0.616),
        CardColor::Violet => Color::srgb(0.659, 0.588, 0.710),
    }
}

pub fn aura_accent_colors(id: AuraId) -> (Color, Color) {
    match id {
        AuraId::Shield => (
            Color::srgb(0.871, 0.753, 0.486),
            Color::srgb(0.831, 0.753, 0.541),
        ),
        AuraId::Thorns => (
            Color::srgb(0.522, 0.831, 0.627),
            Color::srgb(0.576, 0.729, 0.616),
        ),
        AuraId::Hex => (
            Color::srgb(0.549, 0.800, 0.878),
            Color::srgb(0.643, 0.776, 0.831),
        ),
        AuraId::Armor => (
            Color::srgb(0.871, 0.753, 0.486),
            Color::srgb(0.831, 0.753, 0.541),
        ),
        AuraId::Vengeance => (
            Color::srgb(0.788, 0.659, 0.902),
            Color::srgb(0.659, 0.588, 0.710),
        ),
    }
}

pub fn plain_card_rule(def: &CardDef, is_true: bool) -> String {
    rich_text::parse(def.idea_text_for(is_true))
        .into_iter()
        .map(|r| match r.style.glyph() {
            Some(g) => format!("{g} {}", r.text),
            None => r.text,
        })
        .collect::<Vec<_>>()
        .join("")
}

// ---------------------------------------------------------------------------
// Outpost UI State, Drag-and-Drop, Filters & Hover Tooltips
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragSource {
    Stash(CardInstanceId),
    Pack(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutpostDrag {
    pub source: DragSource,
    pub press_design: Vec2,
    pub cursor_design: Vec2,
    pub dragging: bool,
    pub hovered_fuse_partner: Option<(CardInstanceId, &'static str, Rarity)>,
    pub hovered_salvage: bool,
    pub hovered_pack_slot: Option<usize>,
    pub hovered_stash_area: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutpostTooltip {
    Card {
        title: String,
        meta: String,
        rule: String,
        extra: Option<String>,
    },
    Aura {
        aura_id: AuraId,
        price: Option<u32>,
        affordable: bool,
        belt_full: bool,
    },
    SafeSlot,
    Salvage,
}

#[derive(Resource, Default, Debug, Clone)]
pub struct OutpostUiState {
    pub champion_inspect: bool,
    pub color_filter: Option<CardColor>,
    pub rarity_filter: Option<Rarity>,
    pub true_only: bool,
    pub page: usize,
    pub drag: Option<OutpostDrag>,
    pub tooltip: Option<OutpostTooltip>,
}

impl OutpostUiState {
    pub fn has_active_filters(&self) -> bool {
        self.color_filter.is_some() || self.rarity_filter.is_some() || self.true_only
    }

    pub fn clear_filters(&mut self) {
        self.color_filter = None;
        self.rarity_filter = None;
        self.true_only = false;
        self.page = 0;
    }

    pub fn filtered_stash<'a>(
        &self,
        stash: &'a [CardInstance],
        defs: &[CardDef],
    ) -> Vec<&'a CardInstance> {
        stash
            .iter()
            .filter(|c| {
                if self.true_only && !c.is_true {
                    return false;
                }
                if let Some(r) = self.rarity_filter
                    && c.rarity != r
                {
                    return false;
                }
                if let Some(cf) = self.color_filter {
                    let Some(def) = defs.iter().find(|d| d.name == c.card_id) else {
                        return false;
                    };
                    if def.primary != cf && def.secondary != Some(cf) {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    pub fn page_count(&self, filtered_len: usize) -> usize {
        filtered_len.div_ceil(STASH_PAGE_SIZE).max(1)
    }

    pub fn clamped_page(&self, filtered_len: usize) -> usize {
        self.page.min(self.page_count(filtered_len) - 1)
    }

    pub fn dragged_stash_id(&self) -> Option<CardInstanceId> {
        match &self.drag {
            Some(d) if d.dragging => match d.source {
                DragSource::Stash(id) => Some(id),
                DragSource::Pack(_) => None,
            },
            _ => None,
        }
    }

    pub fn dragged_pack_slot(&self) -> Option<usize> {
        match &self.drag {
            Some(d) if d.dragging => match d.source {
                DragSource::Pack(slot) => Some(slot),
                DragSource::Stash(_) => None,
            },
            _ => None,
        }
    }
}

/// Moves a Stash card directly into a specific Outpost Pack slot (`0..MAX_DEPART_PACK`).
/// If the target Pack slot is already occupied, swaps its card back to Stash cleanly.
pub fn pack_stash_card_into_slot(
    state: &mut OutworldState,
    card_id: CardInstanceId,
    slot: usize,
) -> Result<String, String> {
    if state.expedition.is_some() {
        return Err("Already on an expedition.".to_string());
    }
    if slot >= MAX_DEPART_PACK {
        return Err("Slots 9–10 stay open for expedition loot.".to_string());
    }
    let pos = state
        .stash
        .iter()
        .position(|c| c.id == card_id)
        .ok_or_else(|| "Card not found in Stash.".to_string())?;
    let card = state.stash.remove(pos);
    let card_name = card.card_id.clone();
    if let Some(previous) = state.pack[slot].replace(card) {
        let prev_name = previous.card_id.clone();
        state.stash.insert(pos.min(state.stash.len()), previous);
        Ok(format!(
            "Moved {card_name} into Pack slot #{} (returned {prev_name} to Stash).",
            slot + 1
        ))
    } else {
        Ok(format!("Packed {card_name} into slot #{}.", slot + 1))
    }
}

// ---------------------------------------------------------------------------
// Marker Components for Outpost Buttons, Drag Targets & Hover Inspection
// ---------------------------------------------------------------------------

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutpostUiButton {
    ToggleColorFilter(CardColor),
    ToggleRarityFilter(Rarity),
    ToggleTrueFilter,
    ClearFilters,
    PrevPage,
    NextPage,
    OpenChampionInspect,
    CloseChampionInspect,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutpostStashCardNode(pub CardInstanceId);

/// Marker attached by `mod.rs` onto each of the 10 bottom Pack/Hand slots so `outpost.rs`
/// can handle drag-to-pack, drag-to-swap-pack (including Safe Slot #1), and Safe Slot tooltips.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackSlotMarker(pub usize);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutpostDropZone {
    Salvage,
    StashPanel,
}

#[derive(Component, Debug, Clone)]
pub enum OutpostHoverTarget {
    StashCard(CardInstanceId),
    PackSlot(usize),
    ChampionCard {
        unit: EncounterUnit,
        lane: usize,
    },
    InkPressAura(AuraId),
    BeltAura(AuraId),
    SafeSlot,
    Salvage,
}

#[derive(Component)]
pub struct OutpostDragGhost;

// ---------------------------------------------------------------------------
// Shared Reusable Visual Helpers (Aura Relic Portrait Tokens, Rarity Pips, Seals)
// ---------------------------------------------------------------------------

/// Renders a uniform `84×84` square Aura Relic portrait art token (matching Council View 1)
/// used identically on BOTH the Ink Press shelf and the 3-slot Aura Belt.
#[allow(clippy::too_many_arguments)]
pub fn spawn_aura_relic_token(
    parent: &mut ChildSpawnerCommands,
    aura_id: AuraId,
    charges_override: Option<Option<u32>>,
    dimmed: bool,
    selected: bool,
    art: &CardArtEngine,
    fonts: &CardFonts,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let def = aura(aura_id);
    let (_accent, trim) = aura_accent_colors(aura_id);
    let tex = cache.get_or_render_aura_token(art, images, aura_id);
    let badge_txt = match charges_override {
        Some(Some(c)) => format!("×{c}"),
        Some(None) => "TEAM".to_string(),
        None => match def.kind {
            AuraKind::Lane => "×2".to_string(),
            AuraKind::Team => "TEAM".to_string(),
        },
    };
    let border_col = if selected {
        LEGENDARY_ORANGE
    } else if dimmed {
        Color::srgba(0.45, 0.42, 0.48, 0.45)
    } else {
        trim
    };
    let img_tint = if dimmed {
        Color::srgba(0.50, 0.50, 0.54, 0.55)
    } else {
        Color::WHITE
    };

    parent
        .spawn((
            Node {
                width: Val::Px(AURA_TOKEN_SZ),
                height: Val::Px(AURA_TOKEN_SZ),
                border: UiRect::all(Val::Px(if selected { 2.5 } else { 1.5 })),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.04, 0.04, 0.05)),
            BorderColor::all(border_col),
        ))
        .with_children(|tok| {
            tok.spawn((
                ImageNode {
                    image: tex,
                    color: img_tint,
                    ..default()
                },
                Node {
                    width: Val::Px(AURA_TOKEN_SZ),
                    height: Val::Px(AURA_TOKEN_SZ),
                    ..default()
                },
            ));
            // Bottom-right dark badge (`×2` or `TEAM`).
            tok.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(4.0),
                    bottom: Val::Px(4.0),
                    padding: UiRect::axes(Val::Px(5.0), Val::Px(2.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.04, 0.05, 0.92)),
                BorderColor::all(border_col),
            ))
            .with_children(|b| {
                b.spawn(text_node(
                    badge_txt,
                    fonts.font(&fonts.serif_bold, 11.0),
                    if dimmed { MUTED_TEXT } else { PARCHMENT_TEXT },
                ));
            });
        });
}

/// Renders the crisp geometric brass padlock badge on Safe Slot #1 (zero emoji/tofu risk).
pub fn spawn_safe_lock_badge(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((
            OutpostHoverTarget::SafeSlot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-10.0),
                top: Val::Px(-10.0),
                width: Val::Px(24.0),
                height: Val::Px(24.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.2)),
                border_radius: BorderRadius::all(Val::Percent(50.0)),
                ..default()
            },
            BackgroundColor(BRASS_HI),
            BorderColor::all(DARK_INK),
            ZIndex(12),
        ))
        .with_children(|badge| {
            // Padlock shackle (top rounded arch).
            badge.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(3.0),
                    width: Val::Px(8.0),
                    height: Val::Px(7.0),
                    border: UiRect {
                        left: Val::Px(1.8),
                        right: Val::Px(1.8),
                        top: Val::Px(1.8),
                        bottom: Val::Px(0.0),
                    },
                    border_radius: BorderRadius::top(Val::Px(4.0)),
                    ..default()
                },
                BorderColor::all(DARK_INK),
            ));
            // Padlock body (bottom solid rect).
            badge.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(4.0),
                    width: Val::Px(10.0),
                    height: Val::Px(7.0),
                    border_radius: BorderRadius::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(DARK_INK),
            ));
        });
}

/// Renders subtle flanking WoW rarity diamond pips on the Tier divider bar + optional Print Mark seal
/// on a rendered `0.84×` or `0.55×` card (`Pickable::IGNORE` so pointer hit-tests pass through).
pub fn spawn_card_craft_overlays(
    parent: &mut ChildSpawnerCommands,
    card_w: f32,
    card_h: f32,
    rarity: Rarity,
    is_fusion: bool,
    mark: Option<CardMark>,
    fonts: &CardFonts,
) {
    let rc = rarity_color(rarity);
    let pip_y = card_h * (5.065 / 8.97);
    let sm_sz = (card_w * 0.042).max(5.5);
    let lg_sz = (card_w * 0.060).max(7.5);

    let spawn_pip = |p: &mut ChildSpawnerCommands, x_frac: f32, sz: f32| {
        let cx = card_w * x_frac;
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(cx - sz * 0.5),
                top: Val::Px(pip_y - sz * 0.5),
                width: Val::Px(sz),
                height: Val::Px(sz),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(rc),
            BorderColor::all(Color::srgb(0.04, 0.03, 0.05)),
            UiTransform::from_rotation(Rot2::FRAC_PI_4),
            Pickable::IGNORE,
        ));
    };

    if is_fusion {
        spawn_pip(parent, 2.52 / 6.4, lg_sz);
        spawn_pip(parent, 3.88 / 6.4, lg_sz);
    } else {
        spawn_pip(parent, 1.96 / 6.4, sm_sz);
        spawn_pip(parent, 2.38 / 6.4, lg_sz);
        spawn_pip(parent, 4.02 / 6.4, lg_sz);
        spawn_pip(parent, 4.44 / 6.4, sm_sz);
    }

    if let Some(m) = mark {
        let font_sz = if card_w > 150.0 { 9.5 } else { 7.5 };
        let pad_x = if card_w > 150.0 { 5.0 } else { 3.5 };
        parent
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(if card_w > 150.0 { 10.0 } else { 5.0 }),
                    bottom: Val::Px(if card_w > 150.0 { 11.0 } else { 20.0 }),
                    padding: UiRect::axes(Val::Px(pad_x), Val::Px(2.0)),
                    border: UiRect::all(Val::Px(1.2)),
                    border_radius: BorderRadius::all(Val::Px(2.5)),
                    ..default()
                },
                BackgroundColor(PARCHMENT_SEAL_BG),
                BorderColor::all(PARCHMENT_SEAL_INK),
                UiTransform::from_rotation(Rot2::radians(-0.08)),
                Pickable::IGNORE,
            ))
            .with_children(|s| {
                s.spawn(text_node(
                    m.label(),
                    fonts.font(&fonts.serif_bold, font_sz),
                    PARCHMENT_SEAL_INK,
                ));
            });
    }
}

/// Renders a crisp small geometric rarity diamond (`sz × sz`, rotated 45°).
fn spawn_diamond(parent: &mut ChildSpawnerCommands, sz: f32, color: Color) {
    parent.spawn((
        Node {
            width: Val::Px(sz),
            height: Val::Px(sz),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(color),
        BorderColor::all(Color::srgb(0.05, 0.04, 0.06)),
        UiTransform::from_rotation(Rot2::FRAC_PI_4),
    ));
}

// ---------------------------------------------------------------------------
// Outpost Body Entrypoint (View 1 · Outpost vs View 1b · Champion Inspect)
// ---------------------------------------------------------------------------

pub fn build_outpost_body(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    outpost_ui: &OutpostUiState,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    if outpost_ui.champion_inspect {
        build_champion_inspect_view(parent, session, fonts, art, images, cache);
    } else {
        build_stash_and_scout_view(parent, session, outpost_ui, fonts, art, images, cache);
    }
}

// ---------------------------------------------------------------------------
// View 1 · Outpost (Stash Grid + Champion Scout + Ink Press)
// ---------------------------------------------------------------------------

fn build_stash_and_scout_view(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    outpost_ui: &OutpostUiState,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let dragged_stash_id = outpost_ui.dragged_stash_id();
    let dragged_stash_card = dragged_stash_id
        .and_then(|id| session.state.stash.iter().find(|c| c.id == id));
    let hovered_salvage = outpost_ui
        .drag
        .as_ref()
        .is_some_and(|d| d.dragging && d.hovered_salvage);
    let hovered_fuse = outpost_ui
        .drag
        .as_ref()
        .filter(|d| d.dragging)
        .and_then(|d| d.hovered_fuse_partner);
    let hovering_stash_unpack = outpost_ui
        .drag
        .as_ref()
        .is_some_and(|d| d.dragging && matches!(d.source, DragSource::Pack(_)) && d.hovered_stash_area);

    parent
        .spawn(Node {
            width: Val::Px(DESIGN_W),
            height: Val::Percent(100.0),
            padding: UiRect {
                left: Val::Px(24.0),
                right: Val::Px(24.0),
                top: Val::Px(24.0),
                bottom: Val::Px(20.0),
            },
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(24.0),
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .with_children(|cols| {
            // ===============================================================
            // LEFT PANEL (`1068px`): Stash Header + Filters + Salvage + Grid
            // ===============================================================
            let stash_border = if hovering_stash_unpack {
                BRASS_HI
            } else {
                PLATE_LINE
            };
            cols.spawn((
                OutpostDropZone::StashPanel,
                Node {
                    width: Val::Px(1068.0),
                    height: Val::Px(740.0),
                    padding: UiRect {
                        left: Val::Px(24.0),
                        right: Val::Px(24.0),
                        top: Val::Px(18.0),
                        bottom: Val::Px(18.0),
                    },
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(if hovering_stash_unpack { 2.0 } else { 1.0 })),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(PLATE_BG),
                BorderColor::all(stash_border),
            ))
            .with_children(|stash_panel| {
                let filtered = outpost_ui.filtered_stash(&session.state.stash, &session.defs);
                let total_pages = outpost_ui.page_count(filtered.len());
                let page = outpost_ui.clamped_page(filtered.len());

                // Header bar: Title, count, color dots, rarity pips, ★ True, pager, Salvage drop zone.
                stash_panel
                    .spawn(Node {
                        width: Val::Px(1020.0),
                        height: Val::Px(38.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(text_node(
                            "Stash",
                            fonts.font(&fonts.serif_bold, 24.0),
                            PARCHMENT_TEXT,
                        ));
                        let count_label = if outpost_ui.has_active_filters() {
                            format!("{}/{} shown", filtered.len(), session.state.stash.len())
                        } else {
                            format!(
                                "{}/{MAX_STASH_DISPLAY} · Recruit Kit if <{RECRUIT_KIT_THRESHOLD}",
                                session.state.stash.len()
                            )
                        };
                        hdr.spawn(text_node(
                            count_label,
                            fonts.font(&fonts.serif_regular, 13.0),
                            MUTED_TEXT,
                        ));

                        // Divider.
                        hdr.spawn((
                            Node {
                                width: Val::Px(1.0),
                                height: Val::Px(22.0),
                                ..default()
                            },
                            BackgroundColor(PLATE_LINE),
                        ));

                        // 5 Color filter pills (24×24 touch/pointer targets).
                        let all_colors = [
                            CardColor::Gold,
                            CardColor::Crimson,
                            CardColor::Cobalt,
                            CardColor::Emerald,
                            CardColor::Violet,
                        ];
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|group| {
                            for color in all_colors {
                                let active = outpost_ui.color_filter == Some(color);
                                group
                                    .spawn((
                                        Button,
                                        OutpostUiButton::ToggleColorFilter(color),
                                        Node {
                                            width: Val::Px(24.0),
                                            height: Val::Px(24.0),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border: UiRect::all(Val::Px(if active {
                                                1.5
                                            } else {
                                                0.0
                                            })),
                                            border_radius: BorderRadius::all(Val::Percent(50.0)),
                                            ..default()
                                        },
                                        BackgroundColor(if active {
                                            Color::srgba(0.90, 0.80, 0.59, 0.22)
                                        } else {
                                            Color::NONE
                                        }),
                                        BorderColor::all(BRASS_HI),
                                    ))
                                    .with_children(|b| {
                                        let dim_alpha = if outpost_ui.color_filter.is_some() && !active {
                                            0.35
                                        } else {
                                            1.0
                                        };
                                        b.spawn((
                                            Node {
                                                width: Val::Px(13.0),
                                                height: Val::Px(13.0),
                                                border: UiRect::all(Val::Px(1.5)),
                                                border_radius: BorderRadius::all(Val::Percent(50.0)),
                                                ..default()
                                            },
                                            BackgroundColor(card_color_dot(color).with_alpha(dim_alpha)),
                                            BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.65)),
                                        ));
                                    });
                            }
                        });

                        // Divider.
                        hdr.spawn((
                            Node {
                                width: Val::Px(1.0),
                                height: Val::Px(22.0),
                                ..default()
                            },
                            BackgroundColor(PLATE_LINE),
                        ));

                        // 4 Rarity diamond filter pills (24×24 targets).
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|group| {
                            for rarity in Rarity::ALL {
                                let active = outpost_ui.rarity_filter == Some(rarity);
                                let dim_alpha = if outpost_ui.rarity_filter.is_some() && !active {
                                    0.32
                                } else {
                                    1.0
                                };
                                group
                                    .spawn((
                                        Button,
                                        OutpostUiButton::ToggleRarityFilter(rarity),
                                        Node {
                                            width: Val::Px(24.0),
                                            height: Val::Px(24.0),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border: UiRect::all(Val::Px(if active {
                                                1.5
                                            } else {
                                                0.0
                                            })),
                                            border_radius: BorderRadius::all(Val::Px(4.0)),
                                            ..default()
                                        },
                                        BackgroundColor(if active {
                                            Color::srgba(0.90, 0.80, 0.59, 0.20)
                                        } else {
                                            Color::NONE
                                        }),
                                        BorderColor::all(BRASS_HI),
                                    ))
                                    .with_children(|b| {
                                        spawn_diamond(
                                            b,
                                            10.0,
                                            rarity_color(rarity).with_alpha(dim_alpha),
                                        );
                                    });
                            }
                        });

                        // ★ True filter chip.
                        hdr.spawn((
                            Button,
                            OutpostUiButton::ToggleTrueFilter,
                            Node {
                                height: Val::Px(28.0),
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(4.0),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            },
                            BackgroundColor(if outpost_ui.true_only {
                                Color::srgba(0.80, 0.65, 0.37, 0.28)
                            } else {
                                Color::NONE
                            }),
                            BorderColor::all(if outpost_ui.true_only {
                                BRASS_HI
                            } else {
                                BRASS_DIM
                            }),
                        ))
                        .with_children(|chip| {
                            chip.spawn(text_node(
                                "★",
                                fonts.font(&fonts.symbols, 12.0),
                                BRASS_HI,
                            ));
                            chip.spawn(text_node(
                                "True",
                                fonts.font(&fonts.serif_bold, 13.0),
                                BRASS_HI,
                            ));
                        });

                        // Spacer pushes pager + Salvage to the right edge.
                        hdr.spawn(Node {
                            flex_grow: 1.0,
                            ..default()
                        });

                        // Pagination controls (`‹ 1 / N ›`).
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|pg| {
                            pg.spawn((
                                Button,
                                OutpostUiButton::PrevPage,
                                Node {
                                    width: Val::Px(24.0),
                                    height: Val::Px(26.0),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                            ))
                            .with_children(|b| {
                                b.spawn(text_node(
                                    "<",
                                    fonts.font(&fonts.serif_bold, 14.0),
                                    if page > 0 { BRASS_HI } else { MUTED_TEXT },
                                ));
                            });
                            pg.spawn(text_node(
                                format!("{} / {}", page + 1, total_pages),
                                fonts.font(&fonts.serif_bold, 13.5),
                                MUTED_TEXT,
                            ));
                            pg.spawn((
                                Button,
                                OutpostUiButton::NextPage,
                                Node {
                                    width: Val::Px(24.0),
                                    height: Val::Px(26.0),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                            ))
                            .with_children(|b| {
                                b.spawn(text_node(
                                    ">",
                                    fonts.font(&fonts.serif_bold, 14.0),
                                    if page + 1 < total_pages {
                                        BRASS_HI
                                    } else {
                                        MUTED_TEXT
                                    },
                                ));
                            });
                        });

                        // Salvage drop zone → Ink.
                        let salvage_text = match dragged_stash_card {
                            Some(c) if hovered_salvage => {
                                format!("DROP -> +{} INK", c.rarity.salvage_ink())
                            }
                            Some(c) => format!("Salvage · +{} Ink", c.rarity.salvage_ink()),
                            None => "Salvage · +3-12 Ink".to_string(),
                        };
                        let salvage_bg = if hovered_salvage {
                            Color::srgba(0.14, 0.30, 0.20, 0.96)
                        } else if dragged_stash_card.is_some() {
                            Color::srgba(0.12, 0.14, 0.22, 0.96)
                        } else {
                            WELL_BG
                        };
                        let salvage_border = if hovered_salvage {
                            EMERALD_ACCENT
                        } else if dragged_stash_card.is_some() {
                            BRASS_HI
                        } else {
                            PLATE_LINE
                        };
                        hdr.spawn((
                            OutpostDropZone::Salvage,
                            OutpostHoverTarget::Salvage,
                            Node {
                                height: Val::Px(34.0),
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                border: UiRect::all(Val::Px(if hovered_salvage { 2.0 } else { 1.0 })),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(salvage_bg),
                            BorderColor::all(salvage_border),
                        ))
                        .with_children(|sal| {
                            sal.spawn(text_node(
                                "◈",
                                fonts.font(&fonts.symbols, 13.0),
                                if hovered_salvage {
                                    EMERALD_ACCENT
                                } else {
                                    INK_BLUE
                                },
                            ));
                            sal.spawn(text_node(
                                salvage_text,
                                fonts.font(&fonts.serif_bold, 13.0),
                                if hovered_salvage {
                                    PARCHMENT_TEXT
                                } else if dragged_stash_card.is_some() {
                                    BRASS_HI
                                } else {
                                    MUTED_TEXT
                                },
                            ));
                        });
                    });

                // Optional Recruit Kit `< 4` recovery bar or Extraction/Wipe summary strip.
                if session.state.recruit_kit_available() {
                    stash_panel
                        .spawn((
                            Node {
                                width: Val::Px(1020.0),
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.10, 0.22, 0.15, 0.92)),
                            BorderColor::all(EMERALD_ACCENT),
                        ))
                        .with_children(|bar| {
                            bar.spawn(text_node(
                                format!(
                                    "Stash below {RECRUIT_KIT_THRESHOLD} cards ({} owned) — free Common Recruit Kit ready so a wipe never soft-locks.",
                                    session.state.stash.len()
                                ),
                                fonts.font(&fonts.serif_regular, 14.0),
                                PARCHMENT_TEXT,
                            ));
                            bar.spawn((
                                Button,
                                OutworldUiButton::ClaimRecruitKit,
                                Node {
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(EMERALD_ACCENT),
                                BorderColor::all(PARCHMENT_TEXT),
                            ))
                            .with_children(|btn| {
                                btn.spawn(text_node(
                                    "Claim Recruit Kit (+4 Common)",
                                    fonts.font(&fonts.serif_bold, 13.5),
                                    DARK_INK,
                                ));
                            });
                        });
                } else if let Some(summary) = &session.state.last_extraction {
                    stash_panel
                        .spawn((
                            Node {
                                width: Val::Px(1020.0),
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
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
                                fonts.font(&fonts.serif_bold, 14.0),
                                PARCHMENT_TEXT,
                            ));
                        });
                } else if let Some(wipe) = &session.state.last_wipe {
                    stash_panel
                        .spawn((
                            Node {
                                width: Val::Px(1020.0),
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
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
                                fonts.font(&fonts.serif_bold, 14.0),
                                PARCHMENT_TEXT,
                            ));
                        });
                }

                // Stash Grid: 5 cols × 2 rows at strict 0.84× (`188×264`).
                let start = page * STASH_PAGE_SIZE;
                let page_cards: Vec<&CardInstance> = filtered
                    .iter()
                    .skip(start)
                    .take(STASH_PAGE_SIZE)
                    .copied()
                    .collect();

                if page_cards.is_empty() {
                    stash_panel
                        .spawn(Node {
                            width: Val::Px(1020.0),
                            height: Val::Px(540.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(12.0),
                            ..default()
                        })
                        .with_children(|empty| {
                            let msg = if outpost_ui.has_active_filters() {
                                "No Stash cards match the active filters."
                            } else {
                                "Your Stash is empty. Claim a free Recruit Kit above or unpack from Pack."
                            };
                            empty.spawn(text_node(
                                msg,
                                fonts.font(&fonts.serif_regular, 17.0),
                                MUTED_TEXT,
                            ));
                            if outpost_ui.has_active_filters() {
                                empty
                                    .spawn((
                                        Button,
                                        OutpostUiButton::ClearFilters,
                                        Node {
                                            padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(4.0)),
                                            ..default()
                                        },
                                        BackgroundColor(PANEL_BG),
                                        BorderColor::all(BRASS),
                                    ))
                                    .with_children(|b| {
                                        b.spawn(text_node(
                                            "Clear Filters",
                                            fonts.font(&fonts.serif_bold, 14.0),
                                            BRASS_HI,
                                        ));
                                    });
                            }
                        });
                } else {
                    stash_panel
                        .spawn(Node {
                            width: Val::Px(1020.0),
                            flex_direction: FlexDirection::Row,
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(20.0),
                            row_gap: Val::Px(24.0),
                            align_items: AlignItems::FlexStart,
                            ..default()
                        })
                        .with_children(|grid| {
                            for card in page_cards {
                                let is_being_dragged = dragged_stash_id == Some(card.id);
                                let fuse_preview = dragged_stash_id.and_then(|drag_id| {
                                    session.state.preview_stash_fusion(drag_id, card.id)
                                });
                                let is_fuse_partner = fuse_preview.is_some();
                                let is_hovered_partner = hovered_fuse
                                    .is_some_and(|(pid, _, _)| pid == card.id);
                                let is_fusion = session
                                    .def_named(&card.card_id)
                                    .is_some_and(|d| d.is_combined());

                                let border_col = if is_hovered_partner {
                                    BRASS_HI
                                } else if is_fuse_partner {
                                    Color::srgb(0.914, 0.769, 0.482)
                                } else if is_being_dragged {
                                    BRASS_DIM
                                } else {
                                    Color::srgba(0.92, 0.90, 0.95, 0.16)
                                };
                                let border_w = if is_hovered_partner {
                                    3.0
                                } else if is_fuse_partner {
                                    2.5
                                } else {
                                    1.2
                                };

                                grid.spawn((
                                    OutpostStashCardNode(card.id),
                                    OutpostHoverTarget::StashCard(card.id),
                                    Node {
                                        width: Val::Px(CARD_BOARD_W),
                                        height: Val::Px(CARD_BOARD_H),
                                        border: UiRect::all(Val::Px(border_w)),
                                        border_radius: BorderRadius::all(Val::Px(8.0)),
                                        ..default()
                                    },
                                    BackgroundColor(if is_fuse_partner {
                                        Color::srgba(0.24, 0.17, 0.06, 0.95)
                                    } else {
                                        SLOT_BG
                                    }),
                                    BorderColor::all(border_col),
                                ))
                                .with_children(|cbox| {
                                    if let Some(tex) = cache.get_or_render_instance(
                                        art,
                                        images,
                                        &session.defs,
                                        card,
                                    ) {
                                        cbox.spawn((
                                            ImageNode {
                                                image: tex,
                                                color: if is_being_dragged {
                                                    Color::srgba(0.75, 0.75, 0.78, 0.26)
                                                } else {
                                                    Color::WHITE
                                                },
                                                ..default()
                                            },
                                            Node {
                                                width: Val::Px(CARD_BOARD_W - border_w * 2.0),
                                                height: Val::Px(CARD_BOARD_H - border_w * 2.0),
                                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                                ..default()
                                            },
                                            Pickable::IGNORE,
                                        ));
                                    }

                                    spawn_card_craft_overlays(
                                        cbox,
                                        CARD_BOARD_W,
                                        CARD_BOARD_H,
                                        card.rarity,
                                        is_fusion,
                                        card.mark,
                                        fonts,
                                    );

                                    // Compatible True fusion partner indicator or active Fusion Preview chip!
                                    if let Some((result_name, result_rarity)) = fuse_preview {
                                        if is_hovered_partner {
                                            // Prominent golden Fusion Preview Chip above partner card!
                                            cbox.spawn((
                                                Node {
                                                    position_type: PositionType::Absolute,
                                                    top: Val::Px(-34.0),
                                                    left: Val::Px(-38.0),
                                                    width: Val::Px(264.0),
                                                    height: Val::Px(28.0),
                                                    flex_direction: FlexDirection::Row,
                                                    align_items: AlignItems::Center,
                                                    justify_content: JustifyContent::Center,
                                                    column_gap: Val::Px(6.0),
                                                    border: UiRect::all(Val::Px(1.5)),
                                                    border_radius: BorderRadius::all(Val::Px(14.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgb(0.91, 0.80, 0.56)),
                                                BorderColor::all(DARK_INK),
                                                GlobalZIndex(70),
                                                Pickable::IGNORE,
                                            ))
                                            .with_children(|chip| {
                                                spawn_diamond(chip, 9.0, rarity_color(result_rarity));
                                                chip.spawn(text_node(
                                                    format!(
                                                        "Fuse -> {result_name} ({})",
                                                        result_rarity.label()
                                                    ),
                                                    fonts.font(&fonts.serif_bold, 12.5),
                                                    DARK_INK,
                                                ));
                                            });
                                        } else {
                                            // Subtle partner badge when dragging a matching True card.
                                            cbox.spawn((
                                                Node {
                                                    position_type: PositionType::Absolute,
                                                    top: Val::Px(-26.0),
                                                    left: Val::Px(14.0),
                                                    width: Val::Px(160.0),
                                                    height: Val::Px(22.0),
                                                    flex_direction: FlexDirection::Row,
                                                    align_items: AlignItems::Center,
                                                    justify_content: JustifyContent::Center,
                                                    column_gap: Val::Px(5.0),
                                                    border: UiRect::all(Val::Px(1.0)),
                                                    border_radius: BorderRadius::all(Val::Px(11.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgba(0.11, 0.09, 0.05, 0.96)),
                                                BorderColor::all(BRASS_HI),
                                                ZIndex(20),
                                                Pickable::IGNORE,
                                            ))
                                            .with_children(|chip| {
                                                spawn_diamond(chip, 7.0, rarity_color(result_rarity));
                                                chip.spawn(text_node(
                                                    format!("-> {result_name}"),
                                                    fonts.font(&fonts.serif_bold, 11.5),
                                                    BRASS_HI,
                                                ));
                                            });
                                        }
                                    }
                                });
                            }
                        });
                }

                // Subtle bottom guidance footer inside Stash panel.
                stash_panel.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                stash_panel.spawn(text_node(
                    "Click to Pack · Drag True onto True partner to Fuse · Drag onto Salvage for Ink · Drag Pack slot to Safe Slot #1",
                    fonts.font(&fonts.serif_regular, 12.5),
                    MUTED_TEXT,
                ));
            });

            // ===============================================================
            // RIGHT COLUMN (`780px`): Outpost Champion Scout + Ink Press
            // ===============================================================
            cols.spawn(Node {
                width: Val::Px(780.0),
                height: Val::Px(740.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(18.0),
                ..default()
            })
            .with_children(|right| {
                build_champion_scout_panel(right, session, fonts);
                build_ink_press_panel(right, session, fonts, art, images, cache);
            });
        });
}

fn build_champion_scout_panel(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
) {
    let champ = &session.state.active_champion;
    let defs_map: std::collections::HashMap<&str, &CardDef> =
        session.defs.iter().map(|d| (d.name, d)).collect();
    let total_budget = champ.board.budget_used(&defs_map);

    parent
        .spawn((
            Node {
                width: Val::Px(780.0),
                padding: UiRect {
                    left: Val::Px(26.0),
                    right: Val::Px(26.0),
                    top: Val::Px(20.0),
                    bottom: Val::Px(20.0),
                },
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PLATE_BG),
            BorderColor::all(PLATE_LINE),
        ))
        .with_children(|scout| {
            // Top bar: label on left, Preview Map + Inspect Board buttons on right.
            scout
                .spawn(Node {
                    width: Val::Px(728.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|top| {
                    top.spawn(text_node(
                        "OUTPOST CHAMPION · DEPTH 10",
                        fonts.font(&fonts.serif_bold, 14.0),
                        BRASS_HI,
                    ));
                    top.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|btns| {
                        btns.spawn((
                            Button,
                            OutworldUiButton::ToggleMapOverlay,
                            Node {
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.72, 0.60, 0.38, 0.08)),
                            BorderColor::all(BRASS_DIM),
                        ))
                        .with_children(|b| {
                            b.spawn(text_node(
                                "PREVIEW MAP",
                                fonts.font(&fonts.serif_bold, 12.5),
                                PARCHMENT_TEXT,
                            ));
                        });
                        btns.spawn((
                            Button,
                            OutpostUiButton::OpenChampionInspect,
                            Node {
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.2)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.72, 0.60, 0.38, 0.16)),
                            BorderColor::all(BRASS),
                        ))
                        .with_children(|b| {
                            b.spawn(text_node(
                                "INSPECT BOARD",
                                fonts.font(&fonts.serif_bold, 12.5),
                                BRASS_HI,
                            ));
                        });
                    });
                });

            // Champion name + meta line.
            scout.spawn(text_node(
                champ.name.clone(),
                fonts.font(&fonts.serif_bold, 30.0),
                PARCHMENT_TEXT,
            ));
            spawn_rich_text(
                scout,
                format!(
                    "{total_budget}★ · 100% visible — inspect for stack, stats & auras"
                ),
                fonts.font(&fonts.serif_regular, 15.0),
                fonts,
                MUTED_TEXT,
            );

            // 5 Lane summary strips (`L1`..`L5`).
            scout
                .spawn((
                    Node {
                        width: Val::Px(728.0),
                        margin: UiRect::top(Val::Px(6.0)),
                        flex_direction: FlexDirection::Column,
                        border: UiRect::top(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(PLATE_LINE),
                ))
                .with_children(|strips| {
                    for (lane_idx, stack) in champ.board.lanes.iter().enumerate() {
                        strips
                            .spawn((
                                Node {
                                    width: Val::Px(728.0),
                                    height: Val::Px(36.0),
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    border: UiRect::bottom(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderColor::all(PLATE_LINE),
                            ))
                            .with_children(|row| {
                                // Lane index (`L1`..`L5`).
                                row.spawn(Node {
                                    width: Val::Px(36.0),
                                    ..default()
                                })
                                .with_children(|ln| {
                                    ln.spawn(text_node(
                                        format!("L{}", lane_idx + 1),
                                        fonts.font(&fonts.serif_bold, 13.5),
                                        MUTED_TEXT,
                                    ));
                                });

                                if let Some(front) = stack.last() {
                                    let def = defs_map.get(front.card_id.as_str()).copied();

                                    // Color dots (1 dot or 2 dots for dual-color fusion).
                                    row.spawn(Node {
                                        width: Val::Px(36.0),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(4.0),
                                        ..default()
                                    })
                                    .with_children(|dots| {
                                        if let Some(d) = def {
                                            dots.spawn((
                                                Node {
                                                    width: Val::Px(11.0),
                                                    height: Val::Px(11.0),
                                                    border_radius: BorderRadius::all(
                                                        Val::Percent(50.0),
                                                    ),
                                                    ..default()
                                                },
                                                BackgroundColor(card_color_dot(d.primary)),
                                            ));
                                            if let Some(sec) = d.secondary {
                                                dots.spawn((
                                                    Node {
                                                        width: Val::Px(11.0),
                                                        height: Val::Px(11.0),
                                                        border_radius: BorderRadius::all(
                                                            Val::Percent(50.0),
                                                        ),
                                                        ..default()
                                                    },
                                                    BackgroundColor(card_color_dot(sec)),
                                                ));
                                            }
                                        }
                                    });

                                    // Card name + True star + Tier + Buried stack + Print Mark.
                                    row.spawn(Node {
                                        flex_grow: 1.0,
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(6.0),
                                        ..default()
                                    })
                                    .with_children(|nm| {
                                        if front.is_true {
                                            nm.spawn(text_node(
                                                "★",
                                                fonts.font(&fonts.symbols, 14.0),
                                                BRASS_HI,
                                            ));
                                        }
                                        nm.spawn(text_node(
                                            front.card_id.clone(),
                                            fonts.font(&fonts.serif_bold, 17.0),
                                            PARCHMENT_TEXT,
                                        ));
                                        if let Some(d) = def {
                                            nm.spawn(text_node(
                                                d.tier.roman(),
                                                fonts.font(&fonts.serif_regular, 13.0),
                                                MUTED_TEXT,
                                            ));
                                        }
                                        if stack.len() > 1 {
                                            let buried: Vec<&str> = stack[..stack.len() - 1]
                                                .iter()
                                                .rev()
                                                .map(|u| u.card_id.as_str())
                                                .collect();
                                            nm.spawn(text_node(
                                                format!("+{}", buried.join(" +")),
                                                fonts.font(&fonts.serif_bold, 13.0),
                                                BRASS_HI,
                                            ));
                                        }
                                        if let Some(mark) = front.mark {
                                            let tag = if mark == CardMark::Frugal
                                                && let Some(d) = def
                                            {
                                                format!(
                                                    "· {}★ {}",
                                                    front.effective_tier_cost(d),
                                                    mark.label()
                                                )
                                            } else {
                                                format!("· {}", mark.label())
                                            };
                                            spawn_rich_text(
                                                nm,
                                                tag,
                                                fonts.font(&fonts.serif_bold, 12.5),
                                                fonts,
                                                BRASS_HI,
                                            );
                                        }
                                    });

                                    // Right-aligned Rarity diamond gem.
                                    spawn_diamond(row, 11.0, rarity_color(front.rarity));
                                } else {
                                    row.spawn(Node {
                                        width: Val::Px(36.0),
                                        ..default()
                                    });
                                    row.spawn(text_node(
                                        "open lane",
                                        fonts.font(&fonts.serif_regular, 14.5),
                                        MUTED_TEXT,
                                    ));
                                }
                            });
                    }
                });

            // Footer: Crown Loot rarity odds.
            scout
                .spawn(Node {
                    width: Val::Px(728.0),
                    margin: UiRect::top(Val::Px(8.0)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|foot| {
                    foot.spawn(text_node(
                        "CROWN LOOT",
                        fonts.font(&fonts.serif_bold, 13.5),
                        BRASS_HI,
                    ));
                    foot.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|odds| {
                        let entries = [
                            (Rarity::Common, "10%"),
                            (Rarity::Rare, "35%"),
                            (Rarity::Epic, "52%"),
                            (Rarity::Legendary, "3.0%"),
                        ];
                        for (r, pct) in entries {
                            odds.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|item| {
                                spawn_diamond(item, 8.5, rarity_color(r));
                                item.spawn(text_node(
                                    pct,
                                    fonts.font(&fonts.serif_bold, 14.0),
                                    MUTED_TEXT,
                                ));
                            });
                        }
                        odds.spawn(text_node(
                            "+ large Ink",
                            fonts.font(&fonts.serif_bold, 14.0),
                            BRASS_HI,
                        ));
                    });
                });
        });
}

fn build_ink_press_panel(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let belt_full = session.state.aura_belt.len() >= MAX_AURA_BELT;

    parent
        .spawn((
            Node {
                width: Val::Px(780.0),
                flex_grow: 1.0,
                padding: UiRect {
                    left: Val::Px(26.0),
                    right: Val::Px(26.0),
                    top: Val::Px(18.0),
                    bottom: Val::Px(18.0),
                },
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(16.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PLATE_BG),
            BorderColor::all(PLATE_LINE),
        ))
        .with_children(|press| {
            // Header row: Ink Press title, subtitle, and live Ink balance.
            press
                .spawn(Node {
                    width: Val::Px(728.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(text_node(
                        "Ink Press",
                        fonts.font(&fonts.serif_bold, 24.0),
                        PARCHMENT_TEXT,
                    ));
                    hdr.spawn(text_node(
                        if belt_full {
                            "CONSUMABLE AURAS · BELT FULL (3/3)"
                        } else {
                            "CONSUMABLE AURAS · 1 FIGHT · CLICK TO PRESS"
                        },
                        fonts.font(&fonts.serif_regular, 13.0),
                        MUTED_TEXT,
                    ));
                    hdr.spawn(Node {
                        flex_grow: 1.0,
                        ..default()
                    });
                    hdr.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|bal| {
                        bal.spawn(text_node(
                            "◈",
                            fonts.font(&fonts.symbols, 16.0),
                            INK_BLUE,
                        ));
                        bal.spawn(text_node(
                            format!("{} Ink", session.state.ink),
                            fonts.font(&fonts.serif_bold, 20.0),
                            PARCHMENT_TEXT,
                        ));
                    });
                });

            // 5 uniform `84×84` square Aura Relic portrait art tokens evenly spaced.
            press
                .spawn(Node {
                    width: Val::Px(728.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::FlexStart,
                    justify_content: JustifyContent::SpaceBetween,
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
                        let dimmed = !affordable || belt_full;
                        let (accent, _trim) = aura_accent_colors(id);

                        row.spawn((
                            Button,
                            OutworldUiButton::BuyAura(id),
                            OutpostHoverTarget::InkPressAura(id),
                            Node {
                                width: Val::Px(116.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(5.0),
                                ..default()
                            },
                        ))
                        .with_children(|col| {
                            spawn_aura_relic_token(
                                col, id, None, dimmed, false, art, fonts, images, cache,
                            );
                            col.spawn(text_node(
                                def.name,
                                fonts.font(&fonts.serif_bold, 15.0),
                                if dimmed {
                                    accent.with_alpha(0.55)
                                } else {
                                    accent
                                },
                            ));
                            col.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(5.0),
                                ..default()
                            })
                            .with_children(|cost| {
                                cost.spawn(text_node(
                                    "◈",
                                    fonts.font(&fonts.symbols, 12.0),
                                    if affordable {
                                        INK_BLUE
                                    } else {
                                        MUTED_TEXT
                                    },
                                ));
                                cost.spawn(text_node(
                                    format!("{price}"),
                                    fonts.font(&fonts.serif_bold, 15.0),
                                    if affordable {
                                        PARCHMENT_TEXT
                                    } else {
                                        MUTED_TEXT
                                    },
                                ));
                            });
                        });
                    }
                });
        });
}

// ---------------------------------------------------------------------------
// View 1b · Champion Inspect (Full-Scale 5-Lane 0.84× Board + Upward Peeks)
// ---------------------------------------------------------------------------

fn build_champion_inspect_view(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    let champ = &session.state.active_champion;
    let defs_map: std::collections::HashMap<&str, &CardDef> =
        session.defs.iter().map(|d| (d.name, d)).collect();
    let total_budget = champ.board.budget_used(&defs_map);

    // Front-card top inside the 798px middle area (`58 + 256 = 314px`, matching mockup `320px`,
    // leaving 100px above for upward-peeking buried headers at PEEK = 32.0 + `+N more` chip).
    let front_top: f32 = 256.0;

    parent
        .spawn(Node {
            width: Val::Px(DESIGN_W),
            height: Val::Percent(100.0),
            ..default()
        })
        .with_children(|stage| {
            // Back to Stash button (left-aligned with Lane 1 gutter, exact mockup `left: 318px`).
            stage
                .spawn((
                    Button,
                    OutpostUiButton::CloseChampionInspect,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(318.0),
                        top: Val::Px(34.0),
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(9.0)),
                        border: UiRect::all(Val::Px(1.2)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.72, 0.60, 0.38, 0.12)),
                    BorderColor::all(BRASS),
                    ZIndex(10),
                ))
                .with_children(|b| {
                    b.spawn(text_node(
                        "< BACK TO STASH",
                        fonts.font(&fonts.serif_bold, 13.5),
                        BRASS_HI,
                    ));
                });

            // Centered Champion title block.
            stage
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(318.0),
                    top: Val::Px(24.0),
                    width: Val::Px(1284.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(text_node(
                        "OUTPOST CHAMPION · DEPTH 10",
                        fonts.font(&fonts.serif_bold, 14.5),
                        BRASS_HI,
                    ));
                    hdr.spawn(text_node(
                        champ.name.clone(),
                        fonts.font(&fonts.serif_bold, 34.0),
                        PARCHMENT_TEXT,
                    ));
                    spawn_rich_text(
                        hdr,
                        format!(
                            "{total_budget}★ · every card visible · plan your counter before you pack"
                        ),
                        fonts.font(&fonts.serif_regular, 16.0),
                        fonts,
                        MUTED_TEXT,
                    );
                });

            // 5-Lane full-scale `0.84×` board (`layout::lane_x(0..5)`).
            for lane in 0..LANES {
                let left = layout::lane_x(lane) - CARD_BOARD_W * 0.5;
                let stack = &champ.board.lanes[lane];

                // Recessed lane socket.
                stage
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(left),
                            top: Val::Px(front_top),
                            width: Val::Px(CARD_BOARD_W),
                            height: Val::Px(CARD_BOARD_H),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.2)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(WELL_BG),
                        BorderColor::all(BRASS_DIM),
                    ))
                    .with_children(|sk| {
                        if stack.is_empty() {
                            sk.spawn(text_node(
                                format!("LANE {} · OPEN", lane + 1),
                                fonts.font(&fonts.serif_bold, 13.5),
                                MUTED_TEXT,
                            ));
                        }
                    });

                // Render stack bottom → top with upward-peeking buried headers (`PEEK = 32.0`).
                if !stack.is_empty() {
                    let front_idx = stack.len() - 1;
                    let first_shown = front_idx.saturating_sub(SHOWN_BURIED);

                    if first_shown > 0 {
                        let shown_buried = front_idx - first_shown;
                        let chip_top = front_top - PEEK * shown_buried as f32 - 28.0;
                        stage
                            .spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(left + 38.0),
                                    top: Val::Px(chip_top),
                                    width: Val::Px(112.0),
                                    height: Val::Px(22.0),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(11.0)),
                                    ..default()
                                },
                                BackgroundColor(OBSIDIAN),
                                BorderColor::all(BRASS),
                                ZIndex(4),
                            ))
                            .with_children(|c| {
                                c.spawn(text_node(
                                    format!("+{first_shown} more"),
                                    fonts.font(&fonts.serif_bold, 12.0),
                                    BRASS_HI,
                                ));
                            });
                    }

                    // Render lane aura tab(s) tucked directly under the front card (behind front card edge).
                    let lane_auras: Vec<_> = champ
                        .board
                        .auras
                        .iter()
                        .filter(|a| a.placement == AuraPlacement::Lane(lane))
                        .collect();
                    if !lane_auras.is_empty() {
                        stage
                            .spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(left),
                                    top: Val::Px(front_top + CARD_BOARD_H - 4.0),
                                    width: Val::Px(CARD_BOARD_W),
                                    flex_direction: FlexDirection::Row,
                                    justify_content: JustifyContent::Center,
                                    column_gap: Val::Px(6.0),
                                    ..default()
                                },
                                ZIndex(2),
                            ))
                            .with_children(|tabs| {
                                for ea in lane_auras {
                                    let adef = aura(ea.aura);
                                    let (accent, trim) = aura_accent_colors(ea.aura);
                                    tabs.spawn((
                                        Node {
                                            height: Val::Px(30.0),
                                            padding: UiRect {
                                                left: Val::Px(10.0),
                                                right: Val::Px(10.0),
                                                top: Val::Px(6.0),
                                                bottom: Val::Px(3.0),
                                            },
                                            flex_direction: FlexDirection::Row,
                                            align_items: AlignItems::Center,
                                            column_gap: Val::Px(4.0),
                                            border: UiRect::all(Val::Px(1.2)),
                                            border_radius: BorderRadius::bottom(Val::Px(7.0)),
                                            ..default()
                                        },
                                        BackgroundColor(PLATE_BG),
                                        BorderColor::all(trim),
                                    ))
                                    .with_children(|t| {
                                        t.spawn(text_node(
                                            "◈",
                                            fonts.font(&fonts.symbols, 12.0),
                                            accent,
                                        ));
                                        t.spawn(text_node(
                                            adef.name.to_uppercase(),
                                            fonts.font(&fonts.serif_bold, 12.0),
                                            accent,
                                        ));
                                        if let Some(ch) = ea.charges {
                                            t.spawn(text_node(
                                                format!("×{ch}"),
                                                fonts.font(&fonts.serif_bold, 12.0),
                                                PARCHMENT_TEXT,
                                            ));
                                        }
                                    });
                                }
                            });
                    }

                    // Render visible cards from deepest buried up to front card (`front` drawn last, on top).
                    for (draw_order, idx) in (first_shown..=front_idx).enumerate() {
                        let unit = &stack[idx];
                        let depth_from_front = front_idx - idx;
                        let is_buried = depth_from_front > 0;
                        let card_top = front_top - PEEK * depth_from_front as f32;

                        if let Some(def) = defs_map.get(unit.card_id.as_str()).copied() {
                            let spec = unit.to_unit_spec(def);
                            let tex = cache.get_or_render(
                                art,
                                images,
                                def,
                                unit.rarity,
                                unit.is_true,
                                (spec.pwr, spec.hp),
                            );
                            stage
                                .spawn((
                                    OutpostHoverTarget::ChampionCard {
                                        unit: unit.clone(),
                                        lane,
                                    },
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(left),
                                        top: Val::Px(card_top),
                                        width: Val::Px(CARD_BOARD_W),
                                        height: Val::Px(CARD_BOARD_H),
                                        border: UiRect::all(Val::Px(1.5)),
                                        border_radius: BorderRadius::all(Val::Px(8.0)),
                                        overflow: Overflow::clip(),
                                        ..default()
                                    },
                                    BackgroundColor(SLOT_BG),
                                    BorderColor::all(if is_buried {
                                        BRASS_DIM
                                    } else {
                                        rarity_color(unit.rarity)
                                    }),
                                    ZIndex(3 + draw_order as i32),
                                ))
                                .with_children(|c| {
                                    c.spawn((
                                        ImageNode {
                                            image: tex,
                                            color: if is_buried {
                                                Color::srgb(0.78, 0.78, 0.80)
                                            } else {
                                                Color::WHITE
                                            },
                                            ..default()
                                        },
                                        Node {
                                            width: Val::Px(CARD_BOARD_W - 3.0),
                                            height: Val::Px(CARD_BOARD_H - 3.0),
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ));
                                    if !is_buried {
                                        spawn_card_craft_overlays(
                                            c,
                                            CARD_BOARD_W,
                                            CARD_BOARD_H,
                                            unit.rarity,
                                            def.is_combined(),
                                            unit.mark,
                                            fonts,
                                        );
                                    }
                                });
                        }
                    }
                }

                // Lane label below card & aura tab row.
                stage
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(left),
                        top: Val::Px(front_top + CARD_BOARD_H + 38.0),
                        width: Val::Px(CARD_BOARD_W),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|l| {
                        l.spawn(text_node(
                            format!("LANE {}", lane + 1),
                            fonts.font(&fonts.serif_bold, 14.0),
                            MUTED_TEXT,
                        ));
                    });
            }

            // Left Flank (`left: 36px, top: 256px, width: 250px`): Team Auras, Stacks, 12★ Budget.
            stage
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(36.0),
                    top: Val::Px(front_top),
                    width: Val::Px(250.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|left| {
                    left.spawn(text_node(
                        "TEAM AURAS",
                        fonts.font(&fonts.serif_bold, 14.5),
                        BRASS_HI,
                    ));
                    let team_auras: Vec<_> = champ
                        .board
                        .auras
                        .iter()
                        .filter(|a| a.placement == AuraPlacement::Team)
                        .collect();
                    if team_auras.is_empty() {
                        left.spawn(text_node(
                            "none",
                            fonts.font(&fonts.serif_regular, 16.0),
                            MUTED_TEXT,
                        ));
                    } else {
                        for ta in team_auras {
                            let adef = aura(ta.aura);
                            left.spawn((
                                Node {
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(6.0),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(3.0)),
                                    ..default()
                                },
                                BackgroundColor(PARCHMENT_SEAL_BG),
                                BorderColor::all(BRASS),
                            ))
                            .with_children(|ban| {
                                ban.spawn(text_node(
                                    "✦",
                                    fonts.font(&fonts.symbols, 14.0),
                                    Color::srgb(0.26, 0.18, 0.30),
                                ));
                                ban.spawn(text_node(
                                    adef.name.to_uppercase(),
                                    fonts.font(&fonts.serif_bold, 15.0),
                                    Color::srgb(0.22, 0.15, 0.25),
                                ));
                            });
                        }
                    }

                    // Dynamic Lane Stack callout.
                    let stack_notes: Vec<String> = champ
                        .board
                        .lanes
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.len() > 1)
                        .map(|(l, s)| {
                            let front = &s[s.len() - 1];
                            let buried: Vec<String> = s[..s.len() - 1]
                                .iter()
                                .map(|u| {
                                    let cost = defs_map
                                        .get(u.card_id.as_str())
                                        .map_or(1, |d| u.effective_tier_cost(d));
                                    format!("{} ({cost}★)", u.card_id)
                                })
                                .collect();
                            format!(
                                "Lane {}: {} buried behind {}.",
                                l + 1,
                                buried.join(", "),
                                front.card_id
                            )
                        })
                        .collect();
                    if !stack_notes.is_empty() {
                        left.spawn((
                            Node {
                                margin: UiRect::top(Val::Px(14.0)),
                                ..default()
                            },
                        ))
                        .with_children(|h| {
                            h.spawn(text_node(
                                "LANE STACKS",
                                fonts.font(&fonts.serif_bold, 14.5),
                                BRASS_HI,
                            ));
                        });
                        for note in stack_notes {
                            spawn_wrapped_flank_note(left, 246.0, note, fonts, MUTED_TEXT);
                        }
                    }

                    // Dynamic Budget breakdown.
                    left.spawn(Node {
                        margin: UiRect::top(Val::Px(14.0)),
                        ..default()
                    })
                    .with_children(|h| {
                        spawn_rich_text(
                            h,
                            format!("{total_budget}★ BUDGET"),
                            fonts.font(&fonts.serif_bold, 14.5),
                            fonts,
                            BRASS_HI,
                        );
                    });
                    let lane_costs: Vec<String> = champ
                        .board
                        .lanes
                        .iter()
                        .filter(|s| !s.is_empty())
                        .map(|s| {
                            let sum: u32 = s
                                .iter()
                                .filter_map(|u| {
                                    defs_map
                                        .get(u.card_id.as_str())
                                        .map(|d| u.effective_tier_cost(d))
                                })
                                .sum();
                            sum.to_string()
                        })
                        .collect();
                    let frugal_note = champ
                        .board
                        .lanes
                        .iter()
                        .flatten()
                        .find(|u| u.mark == Some(CardMark::Frugal))
                        .and_then(|u| {
                            let d = defs_map.get(u.card_id.as_str())?;
                            let star = if u.is_true { "★ " } else { "" };
                            Some(format!(
                                "{star}{} FRUGAL costs {}★ ({} = {total_budget}★).",
                                u.card_id,
                                u.effective_tier_cost(d),
                                lane_costs.join(" + ")
                            ))
                        })
                        .unwrap_or_else(|| {
                            format!(
                                "Lane breakdown: {} = {total_budget}★.",
                                lane_costs.join(" + ")
                            )
                        });
                    spawn_wrapped_flank_note(left, 246.0, frugal_note, fonts, MUTED_TEXT);
                });

            // Right Flank (`left: 1632px, top: 256px, width: 252px`): Crown Rewards + Signature Card.
            stage
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(1632.0),
                    top: Val::Px(front_top),
                    width: Val::Px(252.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|right| {
                    right.spawn(text_node(
                        "REWARDS",
                        fonts.font(&fonts.serif_bold, 14.5),
                        BRASS_HI,
                    ));
                    // 2×2 Crown Loot odds grid.
                    let rows = [
                        [(Rarity::Common, "10%"), (Rarity::Rare, "35%")],
                        [(Rarity::Epic, "52%"), (Rarity::Legendary, "3.0%")],
                    ];
                    for pair in rows {
                        right
                            .spawn(Node {
                                width: Val::Px(240.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(24.0),
                                ..default()
                            })
                            .with_children(|r| {
                                for (rarity, pct) in pair {
                                    r.spawn(Node {
                                        width: Val::Px(96.0),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(7.0),
                                        ..default()
                                    })
                                    .with_children(|cell| {
                                        spawn_diamond(cell, 9.0, rarity_color(rarity));
                                        cell.spawn(text_node(
                                            pct,
                                            fonts.font(&fonts.serif_bold, 16.0),
                                            PARCHMENT_TEXT,
                                        ));
                                    });
                                }
                            });
                    }
                    right.spawn(text_node(
                        "+ large Ink payout",
                        fonts.font(&fonts.serif_bold, 15.5),
                        BRASS_HI,
                    ));

                    // Signature / highest-rarity unit highlight.
                    if let Some(sig) = champ
                        .board
                        .lanes
                        .iter()
                        .flatten()
                        .max_by_key(|u| (u.rarity, u.is_true))
                        && let Some(def) = defs_map.get(sig.card_id.as_str()).copied()
                    {
                        right
                            .spawn(Node {
                                margin: UiRect::top(Val::Px(16.0)),
                                ..default()
                            })
                            .with_children(|h| {
                                h.spawn(text_node(
                                    format!(
                                        "{} · {}",
                                        sig.card_id.to_uppercase(),
                                        sig.rarity.label().to_uppercase()
                                    ),
                                    fonts.font(&fonts.serif_bold, 14.5),
                                    rarity_color(sig.rarity),
                                ));
                            });
                        let mut note = String::new();
                        if let Some(lin) = def.lineage {
                            note.push_str(lin);
                            note.push_str(": ");
                        }
                        note.push_str(&plain_card_rule(def, sig.is_true));
                        if sig.rarity == Rarity::Legendary {
                            note.push_str(&format!(
                                " [Legendary: {}]",
                                legendary_idea_note(def.name)
                            ));
                        }
                        spawn_wrapped_flank_note(right, 248.0, note, fonts, MUTED_TEXT);
                    }
                });
        });
}

/// Safe Taffy wrapped note: always pinned to an explicit pixel width inside `FlexStart`,
/// preventing Bevy 0.18 `AlignItems::Stretch` vertical phantom inflation (`wiki/arena.md`).
/// Splits `★`, `◈`, `✦` into `fonts.symbols` spans so PT Serif never emits tofu boxes.
fn spawn_wrapped_flank_note(
    parent: &mut ChildSpawnerCommands,
    width_px: f32,
    text: String,
    fonts: &CardFonts,
    color: Color,
) {
    let base_font = fonts.font(&fonts.serif_regular, 15.5);
    let sym_font = fonts.font(&fonts.symbols, 14.0);
    let is_sym = |c: char| matches!(c, '★' | '◈' | '✦' | '◆' | '◇');

    parent
        .spawn(Node {
            width: Val::Px(width_px),
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .with_children(|wrap| {
            if !text.chars().any(is_sym) {
                wrap.spawn((
                    Text::new(text),
                    base_font,
                    TextColor(color),
                    TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                    Node {
                        max_width: Val::Px(width_px),
                        ..default()
                    },
                ));
            } else {
                wrap.spawn((
                    Text::new(""),
                    base_font.clone(),
                    TextColor(color),
                    TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                    Node {
                        max_width: Val::Px(width_px),
                        ..default()
                    },
                ))
                .with_children(|root| {
                    let mut run = String::new();
                    let mut run_is_sym = false;
                    for ch in text.chars() {
                        let ch_sym = is_sym(ch);
                        if !run.is_empty() && ch_sym != run_is_sym {
                            root.spawn((
                                TextSpan::new(std::mem::take(&mut run)),
                                if run_is_sym {
                                    sym_font.clone()
                                } else {
                                    base_font.clone()
                                },
                                TextColor(color),
                            ));
                        }
                        run_is_sym = ch_sym;
                        run.push(ch);
                    }
                    if !run.is_empty() {
                        root.spawn((
                            TextSpan::new(run),
                            if run_is_sym { sym_font } else { base_font },
                            TextColor(color),
                        ));
                    }
                });
            }
        });
}

// ---------------------------------------------------------------------------
// Floating Drag Ghost & Hover Detail Tooltip Overlay
// ---------------------------------------------------------------------------

pub fn spawn_outpost_overlay(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    outpost_ui: &OutpostUiState,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    if session.screen != OutworldScreen::Outpost {
        return;
    }

    // 1. Floating lifted card ghost while dragging!
    if let Some(drag) = &outpost_ui.drag
        && drag.dragging
    {
        let (card_opt, card_w, card_h) = match drag.source {
            DragSource::Stash(id) => (
                session.state.stash.iter().find(|c| c.id == id),
                CARD_BOARD_W,
                CARD_BOARD_H,
            ),
            DragSource::Pack(slot) => (
                session.state.pack.get(slot).and_then(|s| s.as_ref()),
                CARD_HAND_W,
                CARD_HAND_H,
            ),
        };
        if let Some(card) = card_opt
            && let Some(tex) = cache.get_or_render_instance(art, images, &session.defs, card)
        {
            let is_fusion = session
                .def_named(&card.card_id)
                .is_some_and(|d| d.is_combined());
            parent
                .spawn((
                    OutpostDragGhost,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(drag.cursor_design.x - card_w * 0.5),
                        top: Val::Px(drag.cursor_design.y - card_h * 0.5),
                        width: Val::Px(card_w),
                        height: Val::Px(card_h),
                        border: UiRect::all(Val::Px(2.5)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(SLOT_BG),
                    BorderColor::all(BRASS_HI),
                    UiTransform::from_rotation(Rot2::radians(0.045)),
                    GlobalZIndex(60),
                    Pickable::IGNORE,
                ))
                .with_children(|ghost| {
                    ghost.spawn((
                        ImageNode::new(tex),
                        Node {
                            width: Val::Px(card_w - 5.0),
                            height: Val::Px(card_h - 5.0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ));
                    spawn_card_craft_overlays(
                        ghost,
                        card_w,
                        card_h,
                        card.rarity,
                        is_fusion,
                        card.mark,
                        fonts,
                    );
                });
        }
        return;
    }

    // 2. Hover inspect detail tooltip (Card, Ink Press Aura, Aura Belt, Safe Slot #1, Salvage).
    let Some(tip) = &outpost_ui.tooltip else {
        return;
    };

    let (title, meta, body, extra) = match tip {
        OutpostTooltip::Card {
            title,
            meta,
            rule,
            extra,
        } => (title.clone(), meta.clone(), rule.clone(), extra.clone()),
        OutpostTooltip::Aura {
            aura_id,
            price,
            affordable,
            belt_full,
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
            let title = format!("{glyph} {}", def.name.to_uppercase());
            let rule = rich_text::parse(def.text)
                .into_iter()
                .map(|r| r.text)
                .collect::<Vec<_>>()
                .join("");
            let extra = match price {
                Some(p) if *belt_full => Some(format!(
                    "{p} Ink · Aura Belt full ({MAX_AURA_BELT}/{MAX_AURA_BELT})."
                )),
                Some(p) if !*affordable => Some(format!(
                    "Costs {p} Ink — salvage Stash cards for more Ink."
                )),
                Some(p) => Some(format!(
                    "Costs {p} Ink — click to press directly onto Aura Belt."
                )),
                None => Some("Burns on Fight · armed during Battle Prep.".to_string()),
            };
            (title, scope.to_string(), rule, extra)
        }
        OutpostTooltip::SafeSlot => (
            "SAFE SLOT #1 (BRASS-LOCKED)".to_string(),
            "INSTANT WIPE PROTECTION".to_string(),
            "Whichever single card sits unplayed in Slot #1 survives an Instant Wipe at 0 HP."
                .to_string(),
            Some("Deploying it onto the board puts it at risk. Drag any card here to protect it."
                .to_string()),
        ),
        OutpostTooltip::Salvage => (
            "SALVAGE -> INK".to_string(),
            "+3 COMMON · +5 RARE · +8 EPIC · +12 LEGENDARY".to_string(),
            "Drag any unwanted Stash card onto Salvage to convert it into Ink for the Ink Press."
                .to_string(),
            None,
        ),
    };

    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(640.0),
                bottom: Val::Px(236.0),
                width: Val::Px(640.0),
                padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(5.0),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.055, 0.048, 0.072, 0.97)),
            BorderColor::all(BRASS),
            ZIndex(55),
            Pickable::IGNORE,
        ))
        .with_children(|box_el| {
            box_el
                .spawn(Node {
                    width: Val::Px(604.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|top| {
                    spawn_rich_text(
                        top,
                        title,
                        fonts.font(&fonts.serif_bold, 18.0),
                        fonts,
                        PARCHMENT_TEXT,
                    );
                    spawn_rich_text(
                        top,
                        meta,
                        fonts.font(&fonts.serif_bold, 12.5),
                        fonts,
                        BRASS_HI,
                    );
                });
            spawn_wrapped_flank_note(box_el, 604.0, body, fonts, PARCHMENT_TEXT);
            if let Some(ex) = extra {
                spawn_wrapped_flank_note(box_el, 604.0, ex, fonts, BRASS_HI);
            }
        });
}

// ---------------------------------------------------------------------------
// Interactive Systems: Filter/Nav Buttons, Drag-to-Fuse/Salvage/Pack & Tooltips
// ---------------------------------------------------------------------------

fn cursor_to_design(window: &Window) -> Option<(Vec2, Vec2, f32)> {
    let cursor = window.cursor_position()?;
    let win = Vec2::new(window.width(), window.height());
    let k = layout::fit_scale(win);
    let offset_x = (win.x / k - DESIGN_W) * 0.5;
    let offset_y = (win.y / k - DESIGN_H) * 0.5;
    let design = Vec2::new(cursor.x / k - offset_x, cursor.y / k - offset_y);
    Some((cursor, design, window.scale_factor()))
}

fn point_in_node(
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

fn build_card_tooltip(card: &CardInstance, def: &CardDef) -> OutpostTooltip {
    let (pwr, hp) = card.effective_stats(def);
    let eff_cost = card.effective_tier_cost(def);
    let star = if card.is_true { "★ " } else { "" };
    let mut extra_parts = Vec::new();
    if card.is_true {
        extra_parts.push("★ True — drag onto a compatible ★ True partner in Stash to Fuse.".to_string());
    }
    if let Some(m) = card.mark {
        extra_parts.push(format!("[{}: {}]", m.label(), m.description()));
    }
    if card.rarity == Rarity::Legendary {
        extra_parts.push(format!("[Legendary: {}]", legendary_idea_note(def.name)));
    }
    OutpostTooltip::Card {
        title: format!("{star}{}", def.name),
        meta: format!(
            "{} · Tier {} ({eff_cost}★) · {pwr}/{hp}",
            card.rarity.label(),
            def.tier.roman()
        ),
        rule: plain_card_rule(def, card.is_true),
        extra: (!extra_parts.is_empty()).then(|| extra_parts.join(" ")),
    }
}

fn build_encounter_unit_tooltip(unit: &EncounterUnit, def: &CardDef, lane: usize) -> OutpostTooltip {
    let spec = unit.to_unit_spec(def);
    let eff_cost = unit.effective_tier_cost(def);
    let star = if unit.is_true { "★ " } else { "" };
    let mut extra_parts = Vec::new();
    if let Some(lin) = def.lineage {
        extra_parts.push(format!("Fusion ({lin})"));
    }
    if let Some(m) = unit.mark {
        extra_parts.push(format!("[{}: {}]", m.label(), m.description()));
    }
    if unit.rarity == Rarity::Legendary {
        extra_parts.push(format!("[Legendary: {}]", legendary_idea_note(def.name)));
    }
    OutpostTooltip::Card {
        title: format!("{star}{} (Lane {})", def.name, lane + 1),
        meta: format!(
            "{} · Tier {} ({eff_cost}★) · {}/{}",
            unit.rarity.label(),
            def.tier.roman(),
            spec.pwr,
            spec.hp
        ),
        rule: plain_card_rule(def, unit.is_true),
        extra: (!extra_parts.is_empty()).then(|| extra_parts.join(" ")),
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn handle_outpost_interactions(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    mut session: ResMut<OutworldSession>,
    mut outpost_ui: ResMut<OutpostUiState>,
    mut actions: MessageWriter<OutworldAction>,
    outpost_btns: Query<(&Interaction, &OutpostUiButton), Changed<Interaction>>,
    stash_nodes: Query<(&OutpostStashCardNode, &UiGlobalTransform, &ComputedNode)>,
    pack_nodes: Query<(&PackSlotMarker, &UiGlobalTransform, &ComputedNode)>,
    drop_zones: Query<(&OutpostDropZone, &UiGlobalTransform, &ComputedNode)>,
    hover_targets: Query<(&OutpostHoverTarget, &UiGlobalTransform, &ComputedNode)>,
) {
    if session.screen != OutworldScreen::Outpost || session.state.expedition.is_some() {
        if outpost_ui.drag.is_some() || outpost_ui.tooltip.is_some() {
            outpost_ui.drag = None;
            outpost_ui.tooltip = None;
        }
        return;
    }

    // Escape cancels drag or exits View 1b · Champion Inspect.
    if keys.just_pressed(KeyCode::Escape) {
        if outpost_ui.drag.take().is_some() {
            session.dirty = true;
        } else if outpost_ui.champion_inspect {
            outpost_ui.champion_inspect = false;
            session.dirty = true;
        }
    }

    // 1. Outpost-specific buttons (filters, pagination, Champion Inspect toggle).
    for (interaction, btn) in &outpost_btns {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *btn {
            OutpostUiButton::ToggleColorFilter(c) => {
                outpost_ui.color_filter = if outpost_ui.color_filter == Some(c) {
                    None
                } else {
                    Some(c)
                };
                outpost_ui.page = 0;
            }
            OutpostUiButton::ToggleRarityFilter(r) => {
                outpost_ui.rarity_filter = if outpost_ui.rarity_filter == Some(r) {
                    None
                } else {
                    Some(r)
                };
                outpost_ui.page = 0;
            }
            OutpostUiButton::ToggleTrueFilter => {
                outpost_ui.true_only = !outpost_ui.true_only;
                outpost_ui.page = 0;
            }
            OutpostUiButton::ClearFilters => {
                outpost_ui.clear_filters();
            }
            OutpostUiButton::PrevPage => {
                outpost_ui.page = outpost_ui.page.saturating_sub(1);
            }
            OutpostUiButton::NextPage => {
                let len = outpost_ui
                    .filtered_stash(&session.state.stash, &session.defs)
                    .len();
                let max_p = outpost_ui.page_count(len) - 1;
                if outpost_ui.page < max_p {
                    outpost_ui.page += 1;
                }
            }
            OutpostUiButton::OpenChampionInspect => {
                outpost_ui.drag = None;
                outpost_ui.tooltip = None;
                outpost_ui.champion_inspect = true;
            }
            OutpostUiButton::CloseChampionInspect => {
                outpost_ui.tooltip = None;
                outpost_ui.champion_inspect = false;
            }
        }
        session.dirty = true;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some((cursor_logical, cursor_design, sf)) = cursor_to_design(window) else {
        return;
    };

    // 2. Pointer press -> start potential click/drag on Stash card or Outpost Pack slot.
    if mouse.just_pressed(MouseButton::Left) && !outpost_ui.champion_inspect {
        let mut started: Option<DragSource> = None;
        for (node, gt, comp) in &stash_nodes {
            if point_in_node(cursor_logical, sf, gt, comp) {
                started = Some(DragSource::Stash(node.0));
                break;
            }
        }
        if started.is_none() {
            for (marker, gt, comp) in &pack_nodes {
                if marker.0 < MAX_DEPART_PACK
                    && session.state.pack[marker.0].is_some()
                    && point_in_node(cursor_logical, sf, gt, comp)
                {
                    started = Some(DragSource::Pack(marker.0));
                    break;
                }
            }
        }
        if let Some(source) = started {
            outpost_ui.tooltip = None;
            outpost_ui.drag = Some(OutpostDrag {
                source,
                press_design: cursor_design,
                cursor_design,
                dragging: false,
                hovered_fuse_partner: None,
                hovered_salvage: false,
                hovered_pack_slot: None,
                hovered_stash_area: false,
            });
        }
    }

    // 3. Pointer held -> update drag threshold and drop-target hit testing.
    if mouse.pressed(MouseButton::Left)
        && let Some(mut drag) = outpost_ui.drag.clone()
    {
        drag.cursor_design = cursor_design;
        let mut needs_rebuild = false;
        if !drag.dragging && cursor_design.distance(drag.press_design) > DRAG_THRESHOLD_PX {
            drag.dragging = true;
            needs_rebuild = true;
        }
        if drag.dragging {
            let mut new_fuse = None;
            let mut new_salvage = false;
            let mut new_pack = None;
            let mut new_stash = false;

            match drag.source {
                DragSource::Stash(drag_id) => {
                    for (zone, gt, comp) in &drop_zones {
                        if *zone == OutpostDropZone::Salvage
                            && point_in_node(cursor_logical, sf, gt, comp)
                        {
                            new_salvage = true;
                            break;
                        }
                    }
                    if !new_salvage {
                        for (node, gt, comp) in &stash_nodes {
                            if node.0 != drag_id
                                && point_in_node(cursor_logical, sf, gt, comp)
                                && let Some((name, rarity)) =
                                    session.state.preview_stash_fusion(drag_id, node.0)
                            {
                                new_fuse = Some((node.0, name, rarity));
                                break;
                            }
                        }
                    }
                    if !new_salvage && new_fuse.is_none() {
                        for (marker, gt, comp) in &pack_nodes {
                            if marker.0 < MAX_DEPART_PACK
                                && point_in_node(cursor_logical, sf, gt, comp)
                            {
                                new_pack = Some(marker.0);
                                break;
                            }
                        }
                    }
                }
                DragSource::Pack(from_slot) => {
                    for (marker, gt, comp) in &pack_nodes {
                        if marker.0 < MAX_DEPART_PACK
                            && marker.0 != from_slot
                            && point_in_node(cursor_logical, sf, gt, comp)
                        {
                            new_pack = Some(marker.0);
                            break;
                        }
                    }
                    if new_pack.is_none() {
                        for (zone, gt, comp) in &drop_zones {
                            if *zone == OutpostDropZone::StashPanel
                                && point_in_node(cursor_logical, sf, gt, comp)
                            {
                                new_stash = true;
                                break;
                            }
                        }
                    }
                }
            }

            if drag.hovered_fuse_partner != new_fuse
                || drag.hovered_salvage != new_salvage
                || drag.hovered_pack_slot != new_pack
                || drag.hovered_stash_area != new_stash
            {
                drag.hovered_fuse_partner = new_fuse;
                drag.hovered_salvage = new_salvage;
                drag.hovered_pack_slot = new_pack;
                drag.hovered_stash_area = new_stash;
                needs_rebuild = true;
            }
        }
        outpost_ui.drag = Some(drag);
        if needs_rebuild {
            session.dirty = true;
        }
    }

    // 4. Pointer release -> execute drop (Fuse / Salvage / Pack / Swap) or simple click.
    if mouse.just_released(MouseButton::Left)
        && let Some(drag) = outpost_ui.drag.take()
    {
        if !drag.dragging {
            match drag.source {
                DragSource::Stash(id) => {
                    actions.write(OutworldAction::PackFromStash(id));
                }
                DragSource::Pack(slot) => {
                    actions.write(OutworldAction::UnpackSlot(slot));
                }
            }
        } else {
            match drag.source {
                DragSource::Stash(drag_id) => {
                    if let Some((partner_id, _, _)) = drag.hovered_fuse_partner {
                        actions.write(OutworldAction::FuseStash(drag_id, partner_id));
                    } else if drag.hovered_salvage {
                        actions.write(OutworldAction::SalvageStash(drag_id));
                    } else if let Some(slot) = drag.hovered_pack_slot {
                        match pack_stash_card_into_slot(&mut session.state, drag_id, slot) {
                            Ok(msg) => session.status_line = msg,
                            Err(msg) => session.status_line = msg,
                        }
                    }
                }
                DragSource::Pack(from_slot) => {
                    if let Some(to_slot) = drag.hovered_pack_slot {
                        match session.state.swap_pack_slots(from_slot, to_slot) {
                            Ok(()) => {
                                session.status_line = format!(
                                    "Swapped Pack slot #{} <-> slot #{}.",
                                    from_slot + 1,
                                    to_slot + 1
                                );
                            }
                            Err(e) => session.status_line = e.to_string(),
                        }
                    } else if drag.hovered_stash_area {
                        actions.write(OutworldAction::UnpackSlot(from_slot));
                    }
                }
            }
            session.dirty = true;
        }
    }

    // 5. Hover tooltip inspection (when not actively dragging).
    if outpost_ui.drag.as_ref().is_some_and(|d| d.dragging) {
        if outpost_ui.tooltip.is_some() {
            outpost_ui.tooltip = None;
            session.dirty = true;
        }
        return;
    }

    let mut next_tooltip: Option<OutpostTooltip> = None;
    for (target, gt, comp) in &hover_targets {
        if !point_in_node(cursor_logical, sf, gt, comp) {
            continue;
        }
        next_tooltip = match target {
            OutpostHoverTarget::StashCard(id) => session
                .state
                .stash
                .iter()
                .find(|c| c.id == *id)
                .and_then(|c| session.def_named(&c.card_id).map(|d| build_card_tooltip(c, d))),
            OutpostHoverTarget::PackSlot(slot) => {
                if *slot == SAFE_SLOT_INDEX && session.state.pack[*slot].is_none() {
                    Some(OutpostTooltip::SafeSlot)
                } else {
                    session
                        .state
                        .pack
                        .get(*slot)
                        .and_then(|o| o.as_ref())
                        .and_then(|c| {
                            session.def_named(&c.card_id).map(|d| {
                                let mut tip = build_card_tooltip(c, d);
                                if *slot == SAFE_SLOT_INDEX
                                    && let OutpostTooltip::Card { extra, .. } = &mut tip
                                {
                                    let safe_note =
                                        "Safe Slot #1: survives Instant Wipe if unplayed.";
                                    match extra {
                                        Some(s) => {
                                            s.push(' ');
                                            s.push_str(safe_note);
                                        }
                                        None => *extra = Some(safe_note.to_string()),
                                    }
                                }
                                tip
                            })
                        })
                }
            }
            OutpostHoverTarget::ChampionCard { unit, lane } => session
                .def_named(&unit.card_id)
                .map(|d| build_encounter_unit_tooltip(unit, d, *lane)),
            OutpostHoverTarget::InkPressAura(id) => {
                let price = aura_ink_price(*id);
                Some(OutpostTooltip::Aura {
                    aura_id: *id,
                    price: Some(price),
                    affordable: session.state.ink >= price,
                    belt_full: session.state.aura_belt.len() >= MAX_AURA_BELT,
                })
            }
            OutpostHoverTarget::BeltAura(id) => Some(OutpostTooltip::Aura {
                aura_id: *id,
                price: None,
                affordable: true,
                belt_full: false,
            }),
            OutpostHoverTarget::SafeSlot => Some(OutpostTooltip::SafeSlot),
            OutpostHoverTarget::Salvage => Some(OutpostTooltip::Salvage),
        };
        if next_tooltip.is_some() {
            break;
        }
    }

    if outpost_ui.tooltip != next_tooltip {
        outpost_ui.tooltip = next_tooltip;
        session.dirty = true;
    }
}

/// Smoothly moves the floating dragged card ghost under the cursor every frame without
/// rebuilding the UI tree.
pub fn update_outpost_drag_ghost(
    outpost_ui: Res<OutpostUiState>,
    mut ghost_q: Query<&mut Node, With<OutpostDragGhost>>,
) {
    let Some(drag) = &outpost_ui.drag else {
        return;
    };
    if !drag.dragging {
        return;
    }
    let (card_w, card_h) = match drag.source {
        DragSource::Stash(_) => (CARD_BOARD_W, CARD_BOARD_H),
        DragSource::Pack(_) => (CARD_HAND_W, CARD_HAND_H),
    };
    if let Ok(mut node) = ghost_q.single_mut() {
        node.left = Val::Px(drag.cursor_design.x - card_w * 0.5);
        node.top = Val::Px(drag.cursor_design.y - card_h * 0.5);
    }
}

// ---------------------------------------------------------------------------
// Unit Tests (Filters, Drag-to-Fuse Preview, Salvage, Pack Slot Swap, Recruit Kit)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::starter_cards;

    #[test]
    fn stash_filters_and_pagination_behave_deterministically() {
        let defs = starter_cards();
        let state = OutworldState::new(0xA2E4_0038);
        let mut ui = OutpostUiState::default();

        assert_eq!(ui.filtered_stash(&state.stash, &defs).len(), state.stash.len());
        assert_eq!(ui.page_count(10), 1);
        assert_eq!(ui.page_count(11), 2);

        // ★ True filter isolates the starter True fusion pair (Dual Wielder + Beastmaster).
        ui.true_only = true;
        let true_cards = ui.filtered_stash(&state.stash, &defs);
        assert_eq!(true_cards.len(), 2);
        assert!(true_cards.iter().all(|c| c.is_true));

        // Preview fusion between the two starter True cards -> Pack Leader (Rare+Rare -> Epic!).
        let preview = state.preview_stash_fusion(true_cards[0].id, true_cards[1].id);
        assert_eq!(preview, Some(("Pack Leader", Rarity::Epic)));

        // Color filter narrows further (Crimson -> Dual Wielder only).
        ui.color_filter = Some(CardColor::Crimson);
        let crimson_true = ui.filtered_stash(&state.stash, &defs);
        assert_eq!(crimson_true.len(), 1);
        assert_eq!(crimson_true[0].card_id, "Dual Wielder");

        // Rarity filter.
        ui.clear_filters();
        ui.rarity_filter = Some(Rarity::Rare);
        let rares = ui.filtered_stash(&state.stash, &defs);
        assert!(!rares.is_empty());
        assert!(rares.iter().all(|c| c.rarity == Rarity::Rare));
    }

    #[test]
    fn pack_stash_card_into_specific_slot_supports_safe_slot_and_rejects_loot_slots() {
        let mut state = OutworldState::new(0xA2E4_0038);
        let target_id = state.stash[0].id;
        let target_name = state.stash[0].card_id.clone();
        let old_safe_name = state.pack[SAFE_SLOT_INDEX].as_ref().unwrap().card_id.clone();

        // Moving into occupied Safe Slot #1 swaps the old Safe Slot card back into Stash.
        let msg = pack_stash_card_into_slot(&mut state, target_id, SAFE_SLOT_INDEX).unwrap();
        assert!(msg.contains("slot #1"));
        assert_eq!(state.pack[SAFE_SLOT_INDEX].as_ref().unwrap().card_id, target_name);
        assert!(state.stash.iter().any(|c| c.card_id == old_safe_name));

        // Slots 9–10 stay reserved for expedition loot.
        let another_id = state.stash[0].id;
        assert!(pack_stash_card_into_slot(&mut state, another_id, 8).is_err());
        assert!(pack_stash_card_into_slot(&mut state, another_id, 9).is_err());
    }

    #[test]
    fn starter_champion_has_12_star_budget_stack_and_auras_for_view_1b() {
        let defs = starter_cards();
        let defs_map: std::collections::HashMap<&str, &CardDef> =
            defs.iter().map(|d| (d.name, d)).collect();
        let state = OutworldState::new(0xA2E4_0038);
        let champ = &state.active_champion;

        assert_eq!(champ.name, "Ilya · Ashen Warden");
        assert_eq!(champ.board.budget_used(&defs_map), 12);
        // Lane 1 has a 2-card stack (Squire buried behind Paladin) for upward PEEK=32 verification.
        assert_eq!(champ.board.lanes[0].len(), 2);
        assert!(champ.board.auras.iter().any(|a| a.placement == AuraPlacement::Lane(0)));
        assert!(champ.board.auras.iter().any(|a| a.placement == AuraPlacement::Team));
    }
}
