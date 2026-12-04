//! Bevy UI overlay in the 1920×1080 design space: Pure Mode top run bar, Gold Shop controls,
//! Tier Budget meter, Battle HP bars + Run Lives, 10-card Hand header, Sell drop zone, Beat Log,
//! interactive modals (Discover 1-of-3, Today's Champion inspect, Undiscovered-pair Pitch, Top-3
//! Contenders stub), and the bottom control dock.

use bevy::{ecs::system::SystemParam, prelude::*};

use crate::{
    battle::{Outcome, Side},
    board::{Board, BoardAction, BoardCard, DropTarget, MAX_LIVES, Phase, TableCamera, lane_occupancy},
    card_ui::{CardArtEngine, CardFonts},
    forge_ui::ForgeStudio,
    layout::{
        self, DESIGN_H, DESIGN_W, ENEMY_ROW_Y, GUTTER, HAND_HEADER_H, HAND_HEADER_TOP, LANE_W,
        LANES, MID_Y, PREP_LANE_SCALE, SELL_H, SELL_LEFT, SELL_TOP, SELL_W, SHOP_CHIP_H,
        SHOP_CHIP_TOP, YOU_PREP_Y, YOU_ROW_Y, lane_x,
    },
    presets::{PRESETS, PresetKind},
    pure_mode::{
        self, BUY_COST, CURATED_FUSIONS, MAX_HAND, MAX_ROUNDS, SHOP_SLOTS, STARTING_BATTLE_HP,
        contenders_from_response, fusion_partners_for, next_shop_tier_unlock, tier_cost,
        tier_roman, transport_badge,
    },
    rich_text,
    run::{DiscoverReason, RunStatus},
};

const PARCHMENT: Color = Color::srgb(0.93, 0.89, 0.80);
const BRASS: Color = Color::srgb(0.80, 0.67, 0.42);
const BRASS_DIM: Color = Color::srgba(0.80, 0.67, 0.42, 0.45);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.65);
const FAINT: Color = Color::srgba(0.86, 0.80, 0.69, 0.34);
const EMBER: Color = Color::srgb(0.93, 0.48, 0.20);
const LIFE_RED: Color = Color::srgb(0.86, 0.22, 0.20);
const EMERALD: Color = Color::srgb(0.28, 0.78, 0.48);
const ICE: Color = Color::srgb(0.45, 0.76, 0.96);
const PANEL: Color = Color::srgba(0.075, 0.058, 0.045, 0.94);
const MODAL_BG: Color = Color::srgba(0.06, 0.046, 0.036, 0.98);
const BACKDROP: Color = Color::srgba(0.015, 0.012, 0.010, 0.76);
const GOLD_BTN: Color = Color::srgb(0.80, 0.62, 0.27);
const DARK_INK: Color = Color::srgb(0.13, 0.09, 0.04);

#[derive(Component)]
pub struct Stage;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum DockButton {
    Fight,
    Pause,
    Step,
    Speed,
    Reset,
    Forge,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct PresetButton(pub usize);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum PureButton {
    Reroll,
    Freeze,
    Champion,
    Top3,
    OpenDiscover,
    BuyShop(usize),
    DiscoverChoice(usize),
    SubmitPitch,
    CloseModal,
    NewRun,
    SelectContender(usize),
}

struct DiscoverChoiceUi {
    btn: Entity,
    image: Entity,
    cta: Entity,
}

/// Caches the 3 rendered `arena_card_render` textures currently displayed in the Discover modal.
#[derive(Resource, Default)]
pub struct DiscoverCardCache {
    pub rendered_ids: Vec<String>,
    pub images: Vec<Handle<Image>>,
}

#[derive(SystemParam)]
pub struct DiscoverCardPainter<'w, 's> {
    art: Res<'w, CardArtEngine>,
    images: ResMut<'w, Assets<Image>>,
    cache: ResMut<'w, DiscoverCardCache>,
    img_nodes: Query<'w, 's, &'static mut ImageNode>,
}

struct ContenderRowUi {
    rank: Entity,
    name: Entity,
    summary: Entity,
    score: Entity,
    box_node: Entity,
}

/// Entities the HUD rewrites as the board changes.
#[derive(Resource)]
pub struct HudRefs {
    // Left gutter Team Flank headers (hidden in Pure Mode Prep)
    flank_headers: [Entity; 2],
    // Right gutter headers & lives + Battle HP bars
    enemy_header_text: Entity,
    lives: [(Entity, Entity); 2],
    battle_hp_row: [Entity; 2],
    battle_hp_text: [Entity; 2],
    battle_hp_fill: [Entity; 2],
    // Beat Log
    log_round: Entity,
    log_lane: Entity,
    log_title: Entity,
    log_detail: Entity,
    log_history: Entity,
    // Empty socket labels (node + label text)
    socket_labels: [[Entity; LANES]; 2],
    // Result banner
    result: Entity,
    result_title: Entity,
    result_sub: Entity,
    // Bottom dock
    dock_labels: Vec<(DockButton, Entity, Entity)>,
    // Legacy presets panel (hidden in Pure Mode)
    preset_panel: Entity,
    preset_labels: Vec<(usize, Entity, Entity, Entity)>,
    hint: Entity,
    // Pure Mode top bar, battle gutter pill & shop/hand chrome
    pure_top_bar: Entity,
    pure_battle_pill: Entity,
    pure_battle_pill_text: Entity,
    pure_claim_btn: Entity,
    pure_claim_btn_text: Entity,
    pure_round_text: Entity,
    pure_tier_text: Entity,
    pure_gold_text: Entity,
    pure_budget_text: Entity,
    pure_shop_bar: Entity,
    pure_freeze_badge: Entity,
    pure_freeze_btn_text: Entity,
    pure_shop_chips: [(Entity, Entity); SHOP_SLOTS],
    pure_hand_bar: Entity,
    pure_hand_text: Entity,
    pure_hand_hint_text: Entity,
    pure_left_panel: Entity,
    pure_fusion_list: Entity,
    pure_sell_zone: Entity,
    pure_sell_title: Entity,
    pure_drop_banner: Entity,
    pure_drop_banner_text: Entity,
    // Modals
    discover_modal: Entity,
    discover_title: Entity,
    discover_sub: Entity,
    discover_choices: [DiscoverChoiceUi; 3],
    discover_defer_text: Entity,
    champion_modal: Entity,
    champion_title: Entity,
    champion_sub: Entity,
    champion_lane_texts: [Entity; LANES],
    pitch_modal: Entity,
    pitch_body: Entity,
    pitch_btn_text: Entity,
    top3_modal: Entity,
    top3_title: Entity,
    top3_sub: Entity,
    top3_rows: [ContenderRowUi; 3],
    top3_inspect_panel: Entity,
    top3_inspect_title: Entity,
    top3_inspect_lanes: [Entity; LANES],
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

fn plain(markup: &str) -> String {
    rich_text::parse(markup).into_iter().map(|r| r.text).collect()
}

fn gutter_header(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    top: f32,
    right_side: bool,
) -> (Entity, Entity) {
    let (left, dir) = if right_side {
        (DESIGN_W - GUTTER + 26.0, FlexDirection::RowReverse)
    } else {
        (30.0, FlexDirection::Row)
    };
    let mut text_e = Entity::PLACEHOLDER;
    let root = parent
        .spawn(Node {
            flex_direction: dir,
            align_items: AlignItems::Center,
            column_gap: Val::Px(12.0),
            ..abs_node(left, top, GUTTER - 56.0, 22.0)
        })
        .with_children(|row| {
            text_e = row
                .spawn(text(label, fonts.font(&fonts.serif_bold, 13.0), MUTED))
                .id();
            row.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(1.0),
                    ..default()
                },
                BackgroundColor(BRASS_DIM),
            ));
        })
        .id();
    (root, text_e)
}

fn pure_btn(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    btn: PureButton,
    label: &str,
    gold: bool,
) -> Entity {
    let mut text_e = Entity::PLACEHOLDER;
    parent
        .spawn((
            Button,
            btn,
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(if gold { GOLD_BTN } else { Color::srgba(1.0, 0.92, 0.78, 0.06) }),
            BorderColor::all(if gold { BRASS } else { BRASS_DIM }),
        ))
        .with_children(|b| {
            text_e = b
                .spawn(text(
                    label,
                    fonts.font(&fonts.serif_bold, 13.0),
                    if gold { DARK_INK } else { PARCHMENT },
                ))
                .id();
        });
    text_e
}

pub fn setup_hud(mut commands: Commands, fonts: Res<CardFonts>) {
    let fonts = fonts.clone();
    let mut socket_labels = [[Entity::PLACEHOLDER; LANES]; 2];
    let mut lives = [(Entity::PLACEHOLDER, Entity::PLACEHOLDER); 2];
    let mut battle_hp_row = [Entity::PLACEHOLDER; 2];
    let mut battle_hp_text = [Entity::PLACEHOLDER; 2];
    let mut battle_hp_fill = [Entity::PLACEHOLDER; 2];
    let mut flank_headers = [Entity::PLACEHOLDER; 2];
    let mut enemy_header_text = Entity::PLACEHOLDER;
    let mut dock_labels = Vec::new();
    let mut preset_labels = Vec::new();
    let mut preset_panel = Entity::PLACEHOLDER;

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

    let (
        mut pure_top_bar,
        mut pure_battle_pill,
        mut pure_battle_pill_text,
        mut pure_claim_btn,
        mut pure_claim_btn_text,
        mut pure_round_text,
        mut pure_tier_text,
        mut pure_gold_text,
        mut pure_budget_text,
    ) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );
    let (mut pure_shop_bar, mut pure_freeze_badge, mut pure_freeze_btn_text) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );
    let mut pure_shop_chips = [(Entity::PLACEHOLDER, Entity::PLACEHOLDER); SHOP_SLOTS];
    let (mut pure_hand_bar, mut pure_hand_text, mut pure_hand_hint_text) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );
    let (mut pure_left_panel, mut pure_fusion_list) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
    let (mut pure_sell_zone, mut pure_sell_title) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
    let (mut pure_drop_banner, mut pure_drop_banner_text) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);

    let (mut discover_modal, mut discover_title, mut discover_sub, mut discover_defer_text) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );
    let mut discover_choices: Vec<DiscoverChoiceUi> = Vec::new();
    let (mut champion_modal, mut champion_title, mut champion_sub) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );
    let mut champion_lane_texts = [Entity::PLACEHOLDER; LANES];
    let (mut pitch_modal, mut pitch_body, mut pitch_btn_text) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );
    let (mut top3_modal, mut top3_title, mut top3_sub) = (
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
        Entity::PLACEHOLDER,
    );
    let mut top3_rows: Vec<ContenderRowUi> = Vec::new();
    let (mut top3_inspect_panel, mut top3_inspect_title) =
        (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
    let mut top3_inspect_lanes = [Entity::PLACEHOLDER; LANES];

    commands
        .spawn((Stage, abs_node(0.0, 0.0, DESIGN_W, DESIGN_H)))
        .with_children(|stage| {
            // Left Team Flank headers (shown during Battle / legacy presets).
            let (h_e, _) = gutter_header(stage, &fonts, "ENEMY · TEAM AURAS", ENEMY_ROW_Y - 157.0, false);
            let (h_y, _) = gutter_header(stage, &fonts, "YOU · TEAM AURAS", YOU_ROW_Y - 157.0, false);
            flank_headers = [h_y, h_e];

            // Right gutter: Battle HP bar + Run Lives per side.
            for (side, label, top) in [
                (Side::Enemy, "ENEMY", ENEMY_ROW_Y - 157.0),
                (Side::You, "YOU", YOU_ROW_Y - 157.0),
            ] {
                let s_idx = if side == Side::You { 0 } else { 1 };
                let (_, ht) = gutter_header(stage, &fonts, label, top, true);
                if side == Side::Enemy {
                    enemy_header_text = ht;
                }
                // Battle HP bar (10/10 HP)
                battle_hp_row[s_idx] = stage
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        ..abs_node(DESIGN_W - GUTTER + 22.0, top + 28.0, GUTTER - 48.0, 38.0)
                    })
                    .with_children(|col| {
                        col.spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|r| {
                            r.spawn(text("BATTLE HP", fonts.font(&fonts.serif_bold, 11.0), MUTED));
                            battle_hp_text[s_idx] = r
                                .spawn(text("10 / 10 HP", fonts.font(&fonts.serif_bold, 14.0), PARCHMENT))
                                .id();
                        });
                        col.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(10.0),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.03, 0.02, 0.02, 0.9)),
                            BorderColor::all(BRASS_DIM),
                        ))
                        .with_children(|track| {
                            battle_hp_fill[s_idx] = track
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        height: Val::Percent(100.0),
                                        ..default()
                                    },
                                    BackgroundColor(if side == Side::You { EMERALD } else { LIFE_RED }),
                                ))
                                .id();
                        });
                    })
                    .id();

                // Run Lives row
                stage
                    .spawn(Node {
                        flex_direction: FlexDirection::RowReverse,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..abs_node(DESIGN_W - GUTTER + 26.0, top + 70.0, GUTTER - 56.0, 24.0)
                    })
                    .with_children(|row| {
                        let gems = row
                            .spawn(text("", fonts.font(&fonts.symbols, 14.0), LIFE_RED))
                            .id();
                        let count = row
                            .spawn(text("", fonts.font(&fonts.serif_regular, 14.0), MUTED))
                            .id();
                        lives[s_idx] = (count, gems);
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
                        log_round = row
                            .spawn(text("BEAT LOG", fonts.font(&fonts.serif_bold, 12.0), BRASS))
                            .id();
                        log_lane = row
                            .spawn(text("", fonts.font(&fonts.serif_bold, 12.0), MUTED))
                            .id();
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
                            .spawn(text("", fonts.font(&fonts.serif_bold, 15.0), PARCHMENT))
                            .id();
                        log_detail = entry
                            .spawn((
                                text("", fonts.font(&fonts.serif_regular, 13.0), EMBER),
                                TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                            ))
                            .id();
                    });
                    log_history = log
                        .spawn((
                            text("", fonts.font(&fonts.serif_regular, 12.5), MUTED),
                            TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                        ))
                        .id();
                });

            // Right gutter (bottom): Pure Mode Sell Drop Zone (+1g).
            pure_sell_zone = stage
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(8.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..abs_node(SELL_LEFT, SELL_TOP, SELL_W, SELL_H)
                    },
                    BackgroundColor(Color::srgba(0.09, 0.065, 0.045, 0.90)),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|z| {
                    pure_sell_title = z
                        .spawn(text("SELL CARD · +1g", fonts.font(&fonts.serif_bold, 16.0), BRASS))
                        .id();
                    z.spawn((
                        text(
                            "Drag any Hand or Board card here to sell it for 1 gold.",
                            fonts.font(&fonts.serif_regular, 13.0),
                            MUTED,
                        ),
                        TextLayout::new_with_justify(Justify::Center),
                    ));
                })
                .id();

            // Right gutter (bottom): Legacy Encounter Presets panel (hidden in Pure Mode).
            preset_panel = stage
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..abs_node(DESIGN_W - GUTTER + 18.0, YOU_ROW_Y - 157.0 + 104.0, 262.0, 238.0)
                    },
                    BackgroundColor(PANEL),
                    BorderColor::all(BRASS_DIM),
                    Visibility::Hidden,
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
                })
                .id();

            // Pure Mode Top Run Header Bar (Round, Auto Shop Tier, Gold, Tier Budget, Champion & Top-3)
            pure_top_bar = stage
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: Val::Px(14.0),
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..abs_node(GUTTER, 10.0, DESIGN_W - 2.0 * GUTTER, 52.0)
                    },
                    BackgroundColor(PANEL),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|bar| {
                    bar.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(16.0),
                        ..default()
                    })
                    .with_children(|left| {
                        pure_round_text = left
                            .spawn(text("ROUND 1 / 12", fonts.font(&fonts.serif_bold, 17.0), BRASS))
                            .id();
                        pure_tier_text = left
                            .spawn(text(
                                "SHOP TIER I · T2 at R3",
                                fonts.font(&fonts.serif_regular, 13.0),
                                MUTED,
                            ))
                            .id();
                    });
                    bar.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(18.0),
                        ..default()
                    })
                    .with_children(|mid| {
                        pure_gold_text = mid
                            .spawn(text("GOLD 4g", fonts.font(&fonts.serif_bold, 17.0), GOLD_BTN))
                            .id();
                        pure_budget_text = mid
                            .spawn(text("TIER BUDGET 0★ / 2★", fonts.font(&fonts.serif_bold, 16.0), EMERALD))
                            .id();
                    });
                    bar.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|right| {
                        pure_claim_btn = right
                            .spawn((
                                Button,
                                PureButton::OpenDiscover,
                                Node {
                                    display: Display::None,
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(GOLD_BTN),
                                BorderColor::all(BRASS),
                                Visibility::Hidden,
                            ))
                            .with_children(|b| {
                                pure_claim_btn_text = b
                                    .spawn(text(
                                        "★ Claim Reward",
                                        fonts.font(&fonts.serif_bold, 13.0),
                                        DARK_INK,
                                    ))
                                    .id();
                            })
                            .id();
                        pure_btn(right, &fonts, PureButton::Champion, "Today's Champion (C)", false);
                        pure_btn(right, &fonts, PureButton::Top3, "Top 3 (T)", false);
                    });
                })
                .id();

            // Compact Pure Mode Battle gutter pill (keeps top 0..92px clear for Enemy upward-peeking stacks!)
            pure_battle_pill = stage
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(4.0),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..abs_node(26.0, 14.0, 266.0, 62.0)
                    },
                    BackgroundColor(PANEL),
                    BorderColor::all(BRASS_DIM),
                    Visibility::Hidden,
                ))
                .with_children(|col| {
                    pure_battle_pill_text = col
                        .spawn(text(
                            "ROUND 1 / 12 · 2★ BUDGET",
                            fonts.font(&fonts.serif_bold, 13.5),
                            BRASS,
                        ))
                        .id();
                    col.spawn(Node {
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|r| {
                        pure_btn(r, &fonts, PureButton::Champion, "Champion (C)", false);
                        pure_btn(r, &fonts, PureButton::Top3, "Top 3 (T)", false);
                    });
                })
                .id();

            // Pure Mode Shop Controls Bar (Buy 3g, Reroll 1g, Freeze Free)
            pure_shop_bar = stage
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(4.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..abs_node(GUTTER, 68.0, DESIGN_W - 2.0 * GUTTER, 38.0)
                    },
                    BackgroundColor(Color::srgba(0.06, 0.048, 0.036, 0.88)),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|bar| {
                    bar.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(12.0),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn(text(
                            "GOLD SHOP · CLICK CARD OR BUY (3g) · 3 COPIES = ★ AWAKEN",
                            fonts.font(&fonts.serif_bold, 12.0),
                            PARCHMENT,
                        ));
                        pure_freeze_badge = left
                            .spawn((
                                Node {
                                    padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.12, 0.24, 0.36, 0.9)),
                                BorderColor::all(ICE),
                                Visibility::Hidden,
                            ))
                            .with_child(text("FROZEN", fonts.font(&fonts.serif_bold, 11.0), ICE))
                            .id();
                    });
                    bar.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|right| {
                        pure_btn(right, &fonts, PureButton::Reroll, "Reroll · 1g (E)", false);
                        pure_freeze_btn_text =
                            pure_btn(right, &fonts, PureButton::Freeze, "Freeze · Free (Z)", false);
                    });
                })
                .id();

            // 5 Shop Buy / Partner Chips directly under each Shop card
            for (slot_idx, slot_ref) in pure_shop_chips.iter_mut().enumerate() {
                let mut label_e = Entity::PLACEHOLDER;
                let btn_e = stage
                    .spawn((
                        Button,
                        PureButton::BuyShop(slot_idx),
                        Node {
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..abs_node(lane_x(slot_idx) - 82.0, SHOP_CHIP_TOP, 164.0, SHOP_CHIP_H)
                        },
                        BackgroundColor(PANEL),
                        BorderColor::all(BRASS_DIM),
                    ))
                    .with_children(|b| {
                        label_e = b
                            .spawn(text("BUY · 3g", fonts.font(&fonts.serif_bold, 12.0), BRASS))
                            .id();
                    })
                    .id();
                *slot_ref = (btn_e, label_e);
            }

            // 10-Card Hand header strip
            pure_hand_bar = stage
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(3.0)),
                        border: UiRect::bottom(Val::Px(1.0)),
                        ..abs_node(GUTTER, HAND_HEADER_TOP, DESIGN_W - 2.0 * GUTTER, HAND_HEADER_H)
                    },
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|row| {
                    pure_hand_text = row
                        .spawn(text("HAND 0 / 10", fonts.font(&fonts.serif_bold, 13.0), BRASS))
                        .id();
                    pure_hand_hint_text = row
                        .spawn(text(
                            "Drag freely between Hand & lanes · Top half = ABOVE · Bottom half = BELOW · Drag ★ onto ★ = FUSE",
                            fonts.font(&fonts.serif_regular, 12.0),
                            MUTED,
                        ))
                        .id();
                })
                .id();

            // Left gutter Pure Mode guide & Curated Fusions panel
            pure_left_panel = stage
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..abs_node(26.0, 74.0, 266.0, 520.0)
                    },
                    BackgroundColor(PANEL),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|col| {
                    col.spawn(text(
                        "PURE MODE · 12 ROUNDS",
                        fonts.font(&fonts.serif_bold, 13.0),
                        BRASS,
                    ));
                    col.spawn((
                        text(
                            "• 10 Battle HP / fight · 3 Run Lives\n• Unopposed lanes hit Battle HP directly\n• Unlimited ABOVE / BELOW lane stacks\n• Only Top card strikes & takes hits\n• Cards below stay safe & trigger ideas\n• 3 copies → ★ Awoken (2× stats, base ★, T+1 Discover)\n• ★ + ★ → Curated Fusion (max+1 ★, same-tier Discover)\n• R1–R11: Blind Ghosts · R12: Crown",
                            fonts.font(&fonts.serif_regular, 12.5),
                            MUTED,
                        ),
                        TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                    ));
                    col.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(1.0),
                            margin: UiRect::vertical(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(BRASS_DIM),
                    ));
                    col.spawn(text(
                        "CURATED ★ × ★ FUSIONS",
                        fonts.font(&fonts.serif_bold, 12.5),
                        BRASS,
                    ));
                    pure_fusion_list = col
                        .spawn((
                            text("", fonts.font(&fonts.serif_regular, 12.5), PARCHMENT),
                            TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                        ))
                        .id();
                })
                .id();

            // Drop target banner while dragging a card in Pure Mode Prep (sits cleanly between Prep lanes and Hand)
            pure_drop_banner = stage
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(4.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..abs_node(DESIGN_W * 0.5 - 260.0, 728.0, 520.0, 26.0)
                    },
                    BackgroundColor(MODAL_BG),
                    BorderColor::all(BRASS),
                    ZIndex(20),
                    Visibility::Hidden,
                ))
                .with_children(|b| {
                    pure_drop_banner_text = b
                        .spawn(text("", fonts.font(&fonts.serif_bold, 12.5), BRASS))
                        .id();
                })
                .id();

            // Empty-socket labels on every lane.
            for (row, y) in [(1, ENEMY_ROW_Y), (0, YOU_ROW_Y)] {
                for (lane, label) in socket_labels[row].iter_mut().enumerate() {
                    *label = stage
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(6.0),
                            ..abs_node(lane_x(lane) - LANE_W * 0.5, y - 40.0, LANE_W, 80.0)
                        })
                        .with_children(|l| {
                            l.spawn(text("◇", fonts.font(&fonts.symbols, 16.0), BRASS_DIM));
                            l.spawn(text(
                                format!("LANE {} · EMPTY", lane + 1),
                                fonts.font(&fonts.serif_bold, 11.5),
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
                        ..abs_node(GUTTER + 200.0, MID_Y - 56.0, DESIGN_W - 2.0 * GUTTER - 400.0, 112.0)
                    },
                    BackgroundColor(Color::srgba(0.06, 0.045, 0.035, 0.92)),
                    BorderColor::all(BRASS_DIM),
                    Visibility::Hidden,
                ))
                .with_children(|b| {
                    result_title = b.spawn(text("", fonts.font(&fonts.serif_bold, 42.0), BRASS)).id();
                    result_sub = b.spawn(text("", fonts.font(&fonts.serif_regular, 15.0), MUTED)).id();
                })
                .id();

            // Bottom control dock.
            stage
                .spawn(Node {
                    justify_content: JustifyContent::Center,
                    ..abs_node(0.0, DESIGN_H - 68.0, DESIGN_W, 52.0)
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
                            (DockButton::Reset, "↺", "New Run"),
                            (DockButton::Forge, "✦", "Forge (F)"),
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
                                    width: Val::Px(360.0),
                                    padding: UiRect::right(Val::Px(8.0)),
                                    ..default()
                                },
                                children![text("", fonts.font(&fonts.serif_regular, 13.5), MUTED)],
                            ))
                            .id();
                    });
                });

            // -----------------------------------------------------------------
            // Modal 1: Discover 1-of-3 Reward Pick (full rendered arena_card_render cards)
            // -----------------------------------------------------------------
            discover_modal = stage
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..abs_node(0.0, 0.0, DESIGN_W, DESIGN_H)
                    },
                    BackgroundColor(BACKDROP),
                    ZIndex(30),
                    Visibility::Hidden,
                ))
                .with_children(|back| {
                    back.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(16.0),
                            padding: UiRect::all(Val::Px(26.0)),
                            width: Val::Px(960.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            ..default()
                        },
                        BackgroundColor(MODAL_BG),
                        BorderColor::all(BRASS),
                    ))
                    .with_children(|card| {
                        discover_title = card
                            .spawn(text("DISCOVER 1 OF 3", fonts.font(&fonts.serif_bold, 24.0), BRASS))
                            .id();
                        discover_sub = card
                            .spawn(text("", fonts.font(&fonts.serif_regular, 14.5), MUTED))
                            .id();
                        card.spawn(Node {
                            justify_content: JustifyContent::Center,
                            column_gap: Val::Px(22.0),
                            width: Val::Percent(100.0),
                            ..default()
                        })
                        .with_children(|row| {
                            for idx in 0..3 {
                                let (mut img_e, mut cta_e) =
                                    (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
                                let btn_e = row
                                    .spawn((
                                        Button,
                                        PureButton::DiscoverChoice(idx),
                                        Node {
                                            flex_direction: FlexDirection::Column,
                                            align_items: AlignItems::Center,
                                            row_gap: Val::Px(10.0),
                                            padding: UiRect::all(Val::Px(10.0)),
                                            border: UiRect::all(Val::Px(1.5)),
                                            border_radius: BorderRadius::all(Val::Px(8.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.10, 0.075, 0.055, 0.96)),
                                        BorderColor::all(BRASS_DIM),
                                    ))
                                    .with_children(|c| {
                                        img_e = c
                                            .spawn((
                                                Node {
                                                    width: Val::Px(260.0),
                                                    height: Val::Px(364.0),
                                                    ..default()
                                                },
                                                ImageNode::default(),
                                            ))
                                            .id();
                                        cta_e = c
                                            .spawn(text(
                                                "Click to add to Hand →",
                                                fonts.font(&fonts.serif_bold, 13.5),
                                                GOLD_BTN,
                                            ))
                                            .id();
                                    })
                                    .id();
                                discover_choices.push(DiscoverChoiceUi {
                                    btn: btn_e,
                                    image: img_e,
                                    cta: cta_e,
                                });
                            }
                        });
                        card.spawn(Node {
                            justify_content: JustifyContent::Center,
                            margin: UiRect::top(Val::Px(2.0)),
                            ..default()
                        })
                        .with_children(|foot| {
                            discover_defer_text = pure_btn(
                                foot,
                                &fonts,
                                PureButton::CloseModal,
                                "Defer · Check Board / Make Hand Room (Esc)",
                                false,
                            );
                        });
                    });
                })
                .id();

            // -----------------------------------------------------------------
            // Modal 2: Today's Champion Inspect (Locked 24h, open from Round 1)
            // -----------------------------------------------------------------
            champion_modal = stage
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..abs_node(0.0, 0.0, DESIGN_W, DESIGN_H)
                    },
                    BackgroundColor(BACKDROP),
                    ZIndex(30),
                    Visibility::Hidden,
                ))
                .with_children(|back| {
                    back.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(16.0),
                            padding: UiRect::all(Val::Px(26.0)),
                            width: Val::Px(1180.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            ..default()
                        },
                        BackgroundColor(MODAL_BG),
                        BorderColor::all(BRASS),
                    ))
                    .with_children(|box_n| {
                        box_n
                            .spawn(Node {
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|hdr| {
                                hdr.spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(3.0),
                                    ..default()
                                })
                                .with_children(|col| {
                                    champion_title = col
                                        .spawn(text(
                                            "TODAY'S CHAMPION",
                                            fonts.font(&fonts.serif_bold, 24.0),
                                            BRASS,
                                        ))
                                        .id();
                                    champion_sub = col
                                        .spawn(text(
                                            "Locked 24h snapshot · Round 12 Crown Fight · Inspect from Round 1 to plan counters",
                                            fonts.font(&fonts.serif_regular, 14.0),
                                            MUTED,
                                        ))
                                        .id();
                                });
                                pure_btn(hdr, &fonts, PureButton::CloseModal, "Close (C / Esc)", true);
                            });

                        box_n
                            .spawn(Node {
                                column_gap: Val::Px(12.0),
                                width: Val::Percent(100.0),
                                ..default()
                            })
                            .with_children(|row| {
                                for (lane, slot_ref) in champion_lane_texts.iter_mut().enumerate() {
                                    row.spawn((
                                        Node {
                                            flex_direction: FlexDirection::Column,
                                            row_gap: Val::Px(8.0),
                                            padding: UiRect::all(Val::Px(14.0)),
                                            width: Val::Px(214.0),
                                            min_height: Val::Px(260.0),
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(6.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.10, 0.08, 0.06, 0.95)),
                                        BorderColor::all(BRASS_DIM),
                                    ))
                                    .with_children(|col| {
                                        col.spawn(text(
                                            format!("LANE {}", lane + 1),
                                            fonts.font(&fonts.serif_bold, 13.0),
                                            BRASS,
                                        ));
                                        *slot_ref = col
                                            .spawn((
                                                text("", fonts.font(&fonts.serif_regular, 13.0), PARCHMENT),
                                                TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                                            ))
                                            .id();
                                    });
                                }
                            });
                    });
                })
                .id();

            // -----------------------------------------------------------------
            // Modal 3: Undiscovered Pair — Pitch This Fusion!
            // -----------------------------------------------------------------
            pitch_modal = stage
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..abs_node(0.0, 0.0, DESIGN_W, DESIGN_H)
                    },
                    BackgroundColor(BACKDROP),
                    ZIndex(30),
                    Visibility::Hidden,
                ))
                .with_children(|back| {
                    back.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(14.0),
                            padding: UiRect::all(Val::Px(28.0)),
                            width: Val::Px(620.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            ..default()
                        },
                        BackgroundColor(MODAL_BG),
                        BorderColor::all(EMBER),
                    ))
                    .with_children(|box_n| {
                        box_n.spawn(text(
                            "UNDISCOVERED PAIR — PITCH THIS FUSION!",
                            fonts.font(&fonts.serif_bold, 21.0),
                            EMBER,
                        ));
                        pitch_body = box_n
                            .spawn((
                                text("", fonts.font(&fonts.serif_regular, 15.0), PARCHMENT),
                                TextLayout::new_with_justify(Justify::Center),
                            ))
                            .id();
                        box_n
                            .spawn(Node {
                                column_gap: Val::Px(12.0),
                                margin: UiRect::top(Val::Px(6.0)),
                                ..default()
                            })
                            .with_children(|row| {
                                pitch_btn_text = pure_btn(
                                    row,
                                    &fonts,
                                    PureButton::SubmitPitch,
                                    "Pitch This Fusion (Stub)",
                                    true,
                                );
                                pure_btn(row, &fonts, PureButton::CloseModal, "Close", false);
                            });
                    });
                })
                .id();

            // -----------------------------------------------------------------
            // Modal 4: Live Top-3 Contenders (Auto-opened on Round 12 Victory)
            // -----------------------------------------------------------------
            top3_modal = stage
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..abs_node(0.0, 0.0, DESIGN_W, DESIGN_H)
                    },
                    BackgroundColor(BACKDROP),
                    ZIndex(30),
                    Visibility::Hidden,
                ))
                .with_children(|back| {
                    back.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            row_gap: Val::Px(12.0),
                            padding: UiRect::all(Val::Px(24.0)),
                            width: Val::Px(980.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(10.0)),
                            ..default()
                        },
                        BackgroundColor(MODAL_BG),
                        BorderColor::all(BRASS),
                    ))
                    .with_children(|box_n| {
                        box_n
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(3.0),
                                ..default()
                            })
                            .with_children(|hdr| {
                                top3_title = hdr
                                    .spawn((
                                        text(
                                            "LIVE TOP-3 CONTENDERS",
                                            fonts.font(&fonts.serif_bold, 24.0),
                                            BRASS,
                                        ),
                                        TextLayout::new_with_linebreak(LineBreak::NoWrap),
                                    ))
                                    .id();
                                top3_sub = hdr
                                    .spawn((
                                        text(
                                            "Beat Today's Champion on Round 12 to enter today's Contender Pool & simulate your live rank.",
                                            fonts.font(&fonts.serif_regular, 14.0),
                                            MUTED,
                                        ),
                                        TextLayout::new_with_linebreak(LineBreak::NoWrap),
                                    ))
                                    .id();
                            });
                        for idx in 0..3 {
                            let (mut rank, mut name, mut summary, mut score) = (
                                Entity::PLACEHOLDER,
                                Entity::PLACEHOLDER,
                                Entity::PLACEHOLDER,
                                Entity::PLACEHOLDER,
                            );
                            let box_node = box_n
                                .spawn((
                                    Button,
                                    PureButton::SelectContender(idx),
                                    Node {
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::SpaceBetween,
                                        column_gap: Val::Px(14.0),
                                        padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                                        border: UiRect::all(Val::Px(1.5)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        width: Val::Px(928.0),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.10, 0.08, 0.06, 0.95)),
                                    BorderColor::all(BRASS_DIM),
                                ))
                                .with_children(|row| {
                                    row.spawn(Node {
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(14.0),
                                        ..default()
                                    })
                                    .with_children(|l| {
                                        rank = l
                                            .spawn(text("#1", fonts.font(&fonts.serif_bold, 22.0), BRASS))
                                            .id();
                                        l.spawn(Node {
                                            flex_direction: FlexDirection::Column,
                                            row_gap: Val::Px(2.0),
                                            width: Val::Px(690.0),
                                            overflow: Overflow::clip(),
                                            ..default()
                                        })
                                        .with_children(|c| {
                                            name = c
                                                .spawn((
                                                    text("", fonts.font(&fonts.serif_bold, 16.0), PARCHMENT),
                                                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                                                ))
                                                .id();
                                            summary = c
                                                .spawn((
                                                    text("", fonts.font(&fonts.serif_regular, 12.5), MUTED),
                                                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                                                ))
                                                .id();
                                        });
                                    });
                                    score = row
                                        .spawn((
                                            text("", fonts.font(&fonts.serif_bold, 14.0), EMERALD),
                                            TextLayout::new_with_linebreak(LineBreak::NoWrap),
                                        ))
                                        .id();
                                })
                                .id();
                            top3_rows.push(ContenderRowUi {
                                rank,
                                name,
                                summary,
                                score,
                                box_node,
                            });
                        }

                        // Inspectable 5-lane board for the selected Contender
                        top3_inspect_panel = box_n
                            .spawn((
                                Node {
                                    display: Display::None,
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(8.0),
                                    padding: UiRect::all(Val::Px(12.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    width: Val::Px(928.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.07, 0.055, 0.042, 0.96)),
                                BorderColor::all(BRASS_DIM),
                                Visibility::Hidden,
                            ))
                            .with_children(|insp| {
                                top3_inspect_title = insp
                                    .spawn(text(
                                        "INSPECTING CONTENDER BOARD",
                                        fonts.font(&fonts.serif_bold, 13.0),
                                        BRASS,
                                    ))
                                    .id();
                                insp.spawn(Node {
                                    column_gap: Val::Px(8.0),
                                    width: Val::Px(902.0),
                                    ..default()
                                })
                                .with_children(|lanes_row| {
                                    for (lane, slot_ref) in top3_inspect_lanes.iter_mut().enumerate() {
                                        lanes_row
                                            .spawn((
                                                Node {
                                                    flex_direction: FlexDirection::Column,
                                                    row_gap: Val::Px(4.0),
                                                    padding: UiRect::all(Val::Px(8.0)),
                                                    width: Val::Px(174.0),
                                                    min_height: Val::Px(96.0),
                                                    border: UiRect::all(Val::Px(1.0)),
                                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgba(0.11, 0.088, 0.066, 0.95)),
                                                BorderColor::all(BRASS_DIM),
                                            ))
                                            .with_children(|col| {
                                                col.spawn(text(
                                                    format!("LANE {}", lane + 1),
                                                    fonts.font(&fonts.serif_bold, 11.5),
                                                    BRASS,
                                                ));
                                                *slot_ref = col
                                                    .spawn((
                                                        text("", fonts.font(&fonts.serif_regular, 12.0), PARCHMENT),
                                                        TextLayout::new_with_linebreak(LineBreak::WordBoundary),
                                                    ))
                                                    .id();
                                            });
                                    }
                                });
                            })
                            .id();

                        box_n
                            .spawn(Node {
                                justify_content: JustifyContent::FlexEnd,
                                width: Val::Px(928.0),
                                column_gap: Val::Px(10.0),
                                margin: UiRect::top(Val::Px(4.0)),
                                ..default()
                            })
                            .with_children(|row| {
                                pure_btn(row, &fonts, PureButton::NewRun, "Start New Run", true);
                                pure_btn(row, &fonts, PureButton::CloseModal, "Close (T / Esc)", false);
                            });
                    });
                })
                .id();
        });

    let discover_choices: [DiscoverChoiceUi; 3] = discover_choices.try_into().ok().unwrap();
    let top3_rows: [ContenderRowUi; 3] = top3_rows.try_into().ok().unwrap();

    commands.insert_resource(DiscoverCardCache::default());
    commands.insert_resource(HudRefs {
        flank_headers,
        enemy_header_text,
        lives,
        battle_hp_row,
        battle_hp_text,
        battle_hp_fill,
        log_round,
        log_lane,
        log_title,
        log_detail,
        log_history,
        socket_labels,
        result,
        result_title,
        result_sub,
        dock_labels,
        preset_panel,
        preset_labels,
        hint,
        pure_top_bar,
        pure_battle_pill,
        pure_battle_pill_text,
        pure_claim_btn,
        pure_claim_btn_text,
        pure_round_text,
        pure_tier_text,
        pure_gold_text,
        pure_budget_text,
        pure_shop_bar,
        pure_freeze_badge,
        pure_freeze_btn_text,
        pure_shop_chips,
        pure_hand_bar,
        pure_hand_text,
        pure_hand_hint_text,
        pure_left_panel,
        pure_fusion_list,
        pure_sell_zone,
        pure_sell_title,
        pure_drop_banner,
        pure_drop_banner_text,
        discover_modal,
        discover_title,
        discover_sub,
        discover_choices,
        discover_defer_text,
        champion_modal,
        champion_title,
        champion_sub,
        champion_lane_texts,
        pitch_modal,
        pitch_body,
        pitch_btn_text,
        top3_modal,
        top3_title,
        top3_sub,
        top3_rows,
        top3_inspect_panel,
        top3_inspect_title,
        top3_inspect_lanes,
    });
}

/// Fits the design space to the window: camera FOV, `UiScale`, and the centred stage.
pub fn fit_stage(
    windows: Query<&Window>,
    mut ui_scale: ResMut<UiScale>,
    mut projection: Query<&mut Projection, With<TableCamera>>,
    mut stage: Query<&mut Node, With<Stage>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let win = Vec2::new(window.width(), window.height());
    let k = layout::fit_scale(win);
    if let Ok(mut proj) = projection.single_mut()
        && let Projection::Perspective(p) = proj.as_mut()
    {
        let fov = layout::fit_fov(win);
        if (p.fov - fov).abs() > 1e-5 {
            p.fov = fov;
        }
    }
    if (ui_scale.0 - k).abs() > 1e-5 {
        ui_scale.0 = k;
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
    mut forge: ResMut<ForgeStudio>,
    buttons: Query<(&Interaction, &DockButton), Changed<Interaction>>,
    presets: Query<(&Interaction, &PresetButton), Changed<Interaction>>,
    pure_buttons: Query<(&Interaction, &PureButton), Changed<Interaction>>,
    mut actions: MessageWriter<BoardAction>,
) {
    if forge.open {
        return;
    }
    for (interaction, btn) in &pure_buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *btn {
            PureButton::Reroll => { actions.write(BoardAction::RerollShop); }
            PureButton::Freeze => { actions.write(BoardAction::ToggleFreeze); }
            PureButton::Champion => { actions.write(BoardAction::ToggleChampion); }
            PureButton::Top3 => { actions.write(BoardAction::ToggleTop3); }
            PureButton::OpenDiscover => { actions.write(BoardAction::OpenDiscover); }
            PureButton::BuyShop(slot) => { actions.write(BoardAction::BuyShop(slot)); }
            PureButton::DiscoverChoice(choice) => { actions.write(BoardAction::PickDiscover(choice)); }
            PureButton::SubmitPitch => { actions.write(BoardAction::SubmitPitch); }
            PureButton::CloseModal => { actions.write(BoardAction::CloseModals); }
            PureButton::NewRun => { actions.write(BoardAction::NewRun); }
            PureButton::SelectContender(idx) => { actions.write(BoardAction::InspectContender(idx)); }
        }
    }
    if board.modal_open() {
        return;
    }
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed || !button_enabled(&board, *button) {
            continue;
        }
        match button {
            DockButton::Forge => {
                forge.open = true;
                forge.dirty = true;
            }
            DockButton::Fight => {
                if board.pure_active && matches!(board.phase, Phase::Done(_)) {
                    if board.run.status() != RunStatus::InProgress {
                        actions.write(BoardAction::NewRun);
                    } else {
                        actions.write(BoardAction::NextRound);
                    }
                } else {
                    actions.write(BoardAction::Fight);
                }
            }
            DockButton::Pause => { actions.write(BoardAction::TogglePause); }
            DockButton::Step => { actions.write(BoardAction::Step); }
            DockButton::Speed => { actions.write(BoardAction::ToggleSpeed); }
            DockButton::Reset => {
                if board.pure_active {
                    actions.write(BoardAction::NewRun);
                } else {
                    actions.write(BoardAction::Reset);
                }
            }
        }
    }
    for (interaction, preset) in &presets {
        if *interaction == Interaction::Pressed {
            actions.write(BoardAction::LoadPreset(preset.0));
        }
    }
}

fn button_enabled(board: &Board, button: DockButton) -> bool {
    match button {
        DockButton::Fight => {
            board.phase == Phase::Prep || (board.pure_active && matches!(board.phase, Phase::Done(_)))
        }
        DockButton::Pause | DockButton::Step => board.phase == Phase::Battle,
        DockButton::Speed | DockButton::Forge => true,
        DockButton::Reset => board.pure_active || board.phase != Phase::Prep,
    }
}

fn primary_button(board: &Board) -> DockButton {
    match board.phase {
        Phase::Prep => DockButton::Fight,
        Phase::Battle => DockButton::Pause,
        Phase::Done(_) if board.pure_active => DockButton::Fight,
        Phase::Done(_) => DockButton::Reset,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_hud(
    board: Res<Board>,
    refs: Res<HudRefs>,
    mut discover_painter: DiscoverCardPainter,
    cards: Query<(Entity, &BoardCard)>,
    interactions: Query<(&Interaction, &DockButton)>,
    preset_interactions: Query<(&Interaction, &PresetButton)>,
    mut texts: Query<&mut Text>,
    mut colors: Query<&mut TextColor>,
    mut visibility: Query<&mut Visibility>,
    mut nodes: Query<&mut Node>,
    mut backgrounds: Query<(&mut BackgroundColor, &mut BorderColor, &DockButton)>,
    mut preset_bgs: Query<
        (&mut BackgroundColor, &mut BorderColor, &PresetButton),
        Without<DockButton>,
    >,
    mut plain_bgs: Query<
        (&mut BackgroundColor, &mut BorderColor),
        (Without<DockButton>, Without<PresetButton>),
    >,
    children: Query<&Children>,
) {
    let mut set_text = |e: Entity, s: &str| {
        if let Ok(mut t) = texts.get_mut(e)
            && t.0 != s
        {
            t.0 = s.to_string();
        }
    };
    let mut set_vis = |e: Entity, on: bool| {
        let want = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if let Ok(mut v) = visibility.get_mut(e)
            && *v != want
        {
            *v = want;
        }
    };
    let mut set_color = |e: Entity, col: Color| {
        if let Ok(mut c) = colors.get_mut(e)
            && c.0 != col
        {
            c.0 = col;
        }
    };

    let pure = board.pure_active;
    let pure_prep = board.pure_prep();
    let pure_battle = pure && !pure_prep;
    let modal = board.modal_open();

    // Flank headers hidden in Pure Mode Prep (replaced by left Pure Mode guide).
    for h in refs.flank_headers {
        set_vis(h, !pure_prep);
    }
    // In Pure Mode Battle, hide wide center top bar so Enemy upward-peeking buried headers
    // & `+N more` chip have 100% unobstructed space, and show the compact left-gutter battle pill.
    set_vis(refs.pure_top_bar, pure_prep);
    set_vis(refs.pure_battle_pill, pure_battle);
    set_vis(refs.pure_shop_bar, pure_prep);
    set_vis(refs.pure_hand_bar, pure_prep);
    set_vis(refs.pure_left_panel, pure_prep);
    set_vis(refs.pure_sell_zone, pure_prep);
    set_vis(refs.preset_panel, !pure);

    // Enemy right-gutter header label
    if pure {
        let round = board.run.round();
        let champ_tag = board.pvp.pinned.champion.player_tag.to_uppercase();
        let label = if board.run.is_crown_round() {
            format!("CROWN · {champ_tag}")
        } else if board.in_fight() {
            board
                .pvp
                .current_opponent
                .as_ref()
                .map(|o| o.name.to_uppercase())
                .unwrap_or_else(|| format!("ROUND {round} GHOST"))
        } else {
            format!("BLIND R{round} GHOST")
        };
        set_text(refs.enemy_header_text, &label);
    } else {
        set_text(refs.enemy_header_text, "ENEMY");
    }

    // Battle HP bars (shown in Pure Mode)
    let bhp = board.current_battle_hp();
    for (s_idx, &raw_hp) in bhp.iter().enumerate() {
        set_vis(refs.battle_hp_row[s_idx], pure);
        if pure {
            let hp = raw_hp.clamp(0, STARTING_BATTLE_HP);
            set_text(refs.battle_hp_text[s_idx], &format!("{hp} / {STARTING_BATTLE_HP} HP"));
            if let Ok(mut n) = nodes.get_mut(refs.battle_hp_fill[s_idx]) {
                let pct = Val::Percent((hp as f32 / STARTING_BATTLE_HP as f32) * 100.0);
                if n.width != pct {
                    n.width = pct;
                }
            }
        }
    }

    // Lives (Polish #1: hide "Blind Ghost ?" sub-label during active combat once ghost is revealed!)
    for (i, (count, gems)) in refs.lives.iter().enumerate() {
        if pure && i == 1 {
            if board.run.is_crown_round() {
                set_text(*count, "Crown Fight");
                set_text(*gems, "★");
            } else if board.in_fight() {
                set_text(*count, "");
                set_text(*gems, "");
            } else {
                set_text(*count, "Blind Ghost");
                set_text(*gems, "?");
            }
            continue;
        }
        let n = board.lives[i];
        set_text(*count, &format!("{n} / {MAX_LIVES} Run Lives"));
        let g: String = (0..MAX_LIVES).map(|j| if j < n { '◆' } else { '◇' }).collect();
        set_text(*gems, &g);
    }

    // Pure Mode Top Bar + Battle Gutter Pill + Shop + Hand + Sell highlight
    if pure {
        let r = board.run.round();
        let used = board.board_budget_used();
        let budget = board.run.tier_budget();
        let round_str = if board.run.is_crown_round() {
            format!("ROUND {r} / {MAX_ROUNDS} · CROWN FIGHT")
        } else {
            format!("ROUND {r} / {MAX_ROUNDS}")
        };
        set_text(refs.pure_round_text, &round_str);
        set_text(
            refs.pure_battle_pill_text,
            &format!("R{r}/{MAX_ROUNDS} · {used}★/{budget}★ BUDGET"),
        );

        let unlocked = board.run.unlocked_shop_tier();
        let eff = board.run.effective_shop_tier();
        let tier_str = match next_shop_tier_unlock(r) {
            Some((next_t, next_r)) if eff < unlocked => {
                format!(
                    "SHOP T{} (Pool Cap T{}) · T{} at R{}",
                    tier_roman(unlocked),
                    tier_roman(eff),
                    tier_roman(next_t),
                    next_r
                )
            }
            Some((next_t, next_r)) => {
                format!(
                    "SHOP TIER {} · T{} at R{}",
                    tier_roman(unlocked),
                    tier_roman(next_t),
                    next_r
                )
            }
            None if eff < unlocked => {
                format!("SHOP TIER {} (Pool Cap T{})", tier_roman(unlocked), tier_roman(eff))
            }
            None => format!("SHOP TIER {}", tier_roman(unlocked)),
        };
        set_text(refs.pure_tier_text, &tier_str);
        set_text(refs.pure_gold_text, &format!("GOLD {}g", board.run.gold()));
        set_text(refs.pure_budget_text, &format!("BUDGET {used}★ / {budget}★"));
        set_color(
            refs.pure_budget_text,
            if used >= budget { EMBER } else { EMERALD },
        );

        // Deferred Discover reward claim button in top bar
        let pending_discovers = board.run.pending_discovers().len();
        let show_claim = pure_prep && pending_discovers > 0 && !board.ui.discover_open;
        set_vis(refs.pure_claim_btn, show_claim);
        if let Ok(mut n) = nodes.get_mut(refs.pure_claim_btn) {
            let want = if show_claim { Display::Flex } else { Display::None };
            if n.display != want {
                n.display = want;
            }
        }
        if show_claim {
            set_text(
                refs.pure_claim_btn_text,
                &if pending_discovers > 1 {
                    format!("★ Claim Reward ({pending_discovers})")
                } else {
                    "★ Claim Reward".to_string()
                },
            );
        }

        let shop_frozen = board.run.is_shop_frozen();
        set_vis(refs.pure_freeze_badge, pure_prep && shop_frozen);
        set_text(
            refs.pure_freeze_btn_text,
            if shop_frozen {
                "Unfreeze (Z)"
            } else {
                "Freeze · Free (Z)"
            },
        );
        set_text(
            refs.pure_hand_text,
            &format!("HAND {} / {MAX_HAND}", board.run.hand().len()),
        );

        let owned_awoken = board.owned_awoken_names();
        // Hand partner hints (shows ready-to-fuse or partner-in-hand summary!)
        let mut ready_pairs: Vec<String> = Vec::new();
        let mut hand_partners: Vec<String> = Vec::new();
        for inst in board.run.hand() {
            for &aw in &owned_awoken {
                if let Some(recipe) = board.run.catalog().lookup_fusion(aw, &inst.card_id) {
                    if inst.awoken {
                        let s = format!("★{} × ★{} → {}", aw, inst.card_id, recipe.result);
                        if !ready_pairs.contains(&s) {
                            ready_pairs.push(s);
                        }
                    } else {
                        let s = format!("{} (w/ ★{} → {})", inst.card_id, aw, recipe.result);
                        if !hand_partners.contains(&s) {
                            hand_partners.push(s);
                        }
                    }
                }
            }
        }
        if !ready_pairs.is_empty() {
            set_text(
                refs.pure_hand_hint_text,
                &format!("✦ READY TO FUSE (drag ★ onto ★): {}", ready_pairs.join(" · ")),
            );
            set_color(refs.pure_hand_hint_text, GOLD_BTN);
        } else if !hand_partners.is_empty() {
            set_text(
                refs.pure_hand_hint_text,
                &format!("✦ PARTNER IN HAND: {}", hand_partners.join(" · ")),
            );
            set_color(refs.pure_hand_hint_text, BRASS);
        } else {
            set_text(
                refs.pure_hand_hint_text,
                "Drag freely between Hand & lanes · Top half = ABOVE · Bottom half = BELOW · Drag ★ onto ★ = FUSE",
            );
            set_color(refs.pure_hand_hint_text, MUTED);
        }

        // Shop slot chips (Buy 3g, Sold, or Fusion Partner hint!)
        let shop = board.run.shop();
        for (slot_idx, &(btn_e, label_e)) in refs.pure_shop_chips.iter().enumerate() {
            set_vis(btn_e, pure_prep && !modal && board.inspected.is_none());
            if !pure_prep {
                continue;
            }
            let Some(offer) = shop.get(slot_idx) else {
                continue;
            };
            if offer.sold {
                set_text(label_e, "SOLD");
                set_color(label_e, FAINT);
                if let Ok((mut bg, mut border)) = plain_bgs.get_mut(btn_e) {
                    bg.0 = PANEL;
                    *border = BorderColor::all(BRASS_DIM);
                }
            } else if let Some(def) = board.def_named(&offer.card_id) {
                let partner_res = fusion_partners_for(def.name)
                    .into_iter()
                    .find(|(partner, _)| owned_awoken.contains(partner))
                    .map(|(_, res)| res);
                if let Some(res) = partner_res {
                    set_text(label_e, &format!("✦ {BUY_COST}g → {res}"));
                    set_color(label_e, GOLD_BTN);
                    if let Ok((mut bg, mut border)) = plain_bgs.get_mut(btn_e) {
                        bg.0 = Color::srgba(0.20, 0.15, 0.06, 0.96);
                        *border = BorderColor::all(GOLD_BTN);
                    }
                } else {
                    set_text(label_e, &format!("BUY {BUY_COST}g · {}★", tier_cost(def.tier)));
                    set_color(
                        label_e,
                        if board.run.gold() >= BUY_COST { BRASS } else { MUTED },
                    );
                    if let Ok((mut bg, mut border)) = plain_bgs.get_mut(btn_e) {
                        bg.0 = PANEL;
                        *border = BorderColor::all(BRASS_DIM);
                    }
                }
            }
        }

        // Left panel fusion list
        let mut lines = Vec::new();
        for f in CURATED_FUSIONS {
            let have_a = owned_awoken.contains(&f.parent_a);
            let have_b = owned_awoken.contains(&f.parent_b);
            let mark = if have_a && have_b {
                "★ READY: "
            } else if have_a || have_b {
                "✦ "
            } else {
                "• "
            };
            lines.push(format!(
                "{mark}{} × {} → {} ({}★)",
                f.parent_a,
                f.parent_b,
                f.result,
                f.result_tier
            ));
        }
        set_text(refs.pure_fusion_list, &lines.join("\n"));

        // Sell zone glow when dragging over it
        let over_sell = board.drop_target == Some(DropTarget::Sell);
        if let Ok((mut bg, mut border)) = plain_bgs.get_mut(refs.pure_sell_zone) {
            bg.0 = if over_sell {
                Color::srgba(0.32, 0.14, 0.06, 0.96)
            } else {
                Color::srgba(0.09, 0.065, 0.045, 0.90)
            };
            *border = BorderColor::all(if over_sell { EMBER } else { BRASS_DIM });
        }
        set_color(refs.pure_sell_title, if over_sell { EMBER } else { BRASS });

        // Drag drop target banner (ABOVE / BELOW / Live FUSE preview / UNDISCOVERED / SELL)
        let drop_info: Option<(String, Color)> = if pure_prep {
            match board.drop_target {
                Some(DropTarget::LaneAbove(l)) => Some((
                    format!("▲ LANE {} · DROP ABOVE (FRONT STRIKER)", l + 1),
                    BRASS,
                )),
                Some(DropTarget::LaneBelow(l)) => Some((
                    format!("▼ LANE {} · TUCK BELOW (PROTECTED BEHIND)", l + 1),
                    BRASS,
                )),
                Some(DropTarget::Fuse(other_ent)) => {
                    let dragged_name = board
                        .dragging
                        .as_ref()
                        .and_then(|d| cards.get(d.entity).ok())
                        .map(|(_, c)| board.defs[c.def].name);
                    let other_name = cards.get(other_ent).ok().map(|(_, c)| board.defs[c.def].name);
                    match (dragged_name, other_name) {
                        (Some(a), Some(b)) => {
                            if let Some(recipe) = board.run.catalog().lookup_fusion(a, b) {
                                let res_tier = board
                                    .run
                                    .catalog()
                                    .card(&recipe.result)
                                    .map_or(2, |c| c.tier);
                                Some((
                                    format!(
                                        "✦ FUSE: {a} × {b} → {} (Tier {}) · +Discover!",
                                        recipe.result,
                                        tier_roman(res_tier)
                                    ),
                                    GOLD_BTN,
                                ))
                            } else {
                                Some((
                                    format!(
                                        "✦ UNDISCOVERED PAIR ({a} × {b}) — Release to pitch this fusion!"
                                    ),
                                    EMBER,
                                ))
                            }
                        }
                        _ => Some(("✦ RELEASE TO FUSE AWOKEN PAIR".to_string(), GOLD_BTN)),
                    }
                }
                Some(DropTarget::Sell) => Some(("RELEASE TO SELL CARD (+1g)".to_string(), EMBER)),
                _ => None,
            }
        } else {
            None
        };
        set_vis(refs.pure_drop_banner, drop_info.is_some());
        if let Some((msg, col)) = drop_info {
            set_text(refs.pure_drop_banner_text, &msg);
            set_color(refs.pure_drop_banner_text, col);
            if let Ok((_, mut border)) = plain_bgs.get_mut(refs.pure_drop_banner) {
                *border = BorderColor::all(col);
            }
        }
    }

    // Beat Log
    let round = if board.table.round == 0 {
        "START OF BATTLE".to_string()
    } else {
        format!("COMBAT TURN {}", board.table.round)
    };
    let (title, detail, hurt) = match (board.phase, board.log.last()) {
        (Phase::Prep, _) if pure => {
            set_text(refs.log_round, &format!("ROUND {} PREP", board.run.round()));
            set_text(
                refs.log_lane,
                if board.run.is_crown_round() { "CROWN" } else { "PURE MODE" },
            );
            (
                "Build your 5 lanes".to_string(),
                "Buy from Shop (3g), stack ABOVE/BELOW within Tier Budget, then Fight.".to_string(),
                false,
            )
        }
        (Phase::Prep, _) => {
            let preset = &PRESETS[board.preset];
            set_text(refs.log_round, "BEAT LOG");
            set_text(
                refs.log_lane,
                if preset.kind == PresetKind::Standard { "" } else { preset.name },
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
    set_color(refs.log_detail, if hurt { EMBER } else { MUTED });

    // Empty sockets (repositioned to YOU_PREP_Y during Pure Mode Prep; enemy hidden in Prep)
    let occ = lane_occupancy(&board, &cards);
    for (row, labels) in refs.socket_labels.iter().enumerate() {
        let y = if row == 0 {
            if pure_prep { YOU_PREP_Y } else { YOU_ROW_Y }
        } else {
            ENEMY_ROW_Y
        };
        let scale = if row == 0 && pure_prep { PREP_LANE_SCALE } else { 1.0 };
        for (lane, e) in labels.iter().enumerate() {
            if let Ok(mut n) = nodes.get_mut(*e) {
                let top = Val::Px(y - 40.0);
                let left = Val::Px(lane_x(lane) - LANE_W * scale * 0.5);
                let w = Val::Px(LANE_W * scale);
                if n.top != top || n.left != left || n.width != w {
                    n.top = top;
                    n.left = left;
                    n.width = w;
                }
            }
            let drop_here = row == 0 && board.drop_lane == Some(lane);
            let hide_enemy_prep = row == 1 && pure_prep;
            let show = !hide_enemy_prep && !occ[row][lane] && !drop_here && board.inspected.is_none() && !modal;
            set_vis(*e, show);
        }
    }

    // Result banner
    let show_result = matches!(board.phase, Phase::Done(_)) && !modal;
    set_vis(refs.result, show_result);
    if let Phase::Done(outcome) = board.phase {
        let r = board.run.round();
        let (title, color, sub) = if pure {
            if board.run_over() {
                ("RUN OVER", LIFE_RED, "0 Run Lives left · Press Space or New Run to play again".to_string())
            } else if board.run.status() == RunStatus::CrownVictory {
                ("CROWN VICTORY!", GOLD_BTN, "Today's Champion defeated! Press T for Top-3 Contenders".to_string())
            } else if board.run.is_crown_round() {
                let title = if outcome == Outcome::Defeat { "CROWN DEFEAT" } else { "CROWN DRAW" };
                let color = if outcome == Outcome::Defeat { LIFE_RED } else { MUTED };
                (
                    title,
                    color,
                    format!(
                        "{} / {MAX_LIVES} Run Lives left · Press Space for Crown Rematch (10g, 12★)",
                        board.lives[0]
                    ),
                )
            } else {
                let next_r = (r + 1).min(MAX_ROUNDS);
                match outcome {
                    Outcome::Victory => (
                        "ROUND VICTORY",
                        BRASS,
                        format!(
                            "Enemy Battle HP reached 0 · Next Round → R{next_r} ({}g, {}★ budget)",
                            pure_mode::round_gold(next_r),
                            pure_mode::tier_budget(next_r),
                        ),
                    ),
                    Outcome::Defeat => (
                        "ROUND DEFEAT",
                        LIFE_RED,
                        format!(
                            "You lose 1 Run Life ({} / {MAX_LIVES} left) · Next Round → R{next_r}",
                            board.lives[0],
                        ),
                    ),
                    Outcome::Draw => (
                        "DRAW",
                        MUTED,
                        format!("No Run Life lost · Next Round → R{next_r}"),
                    ),
                }
            }
        } else {
            let (t, c, s) = match outcome {
                Outcome::Victory => ("VICTORY", BRASS, "The enemy loses a life · your team returns intact"),
                Outcome::Defeat => ("DEFEAT", LIFE_RED, "You lose a life · your team returns intact"),
                Outcome::Draw => ("DRAW", MUTED, "No one loses a life · your team returns intact"),
            };
            let run_over = board.lives.contains(&0);
            let sub = if run_over {
                "Run over · Reset starts a new run".to_string()
            } else {
                format!("{s} · Reset to return to prep")
            };
            (t, c, sub)
        };
        set_text(refs.result_title, title);
        set_text(refs.result_sub, &sub);
        set_color(refs.result_title, color);
    }

    // -------------------------------------------------------------------------
    // Interactive Modals
    // -------------------------------------------------------------------------
    // 1. Discover 1 of 3 (full rendered `arena_card_render` cards + full-hand handling!)
    let show_discover = board.discover_modal_visible();
    set_vis(refs.discover_modal, show_discover);
    if show_discover && let Some(prompt) = board.run.current_discover() {
        let bonus_note = if prompt.bonus_gold > 0 {
            format!(" + {}g bonus", prompt.bonus_gold)
        } else {
            String::new()
        };
        let (title, sub) = match &prompt.reason {
            DiscoverReason::Awaken { card_id, from_tier } => (
                format!(
                    "★ AWAKEN REWARD · DISCOVER 1 OF 3 (TIER {}){bonus_note}",
                    tier_roman(prompt.target_tier)
                ),
                format!(
                    "Awakened {} (Tier {} → upgraded, still {}★) · Pool rolled at Tier {}",
                    card_id,
                    tier_roman(*from_tier),
                    from_tier,
                    tier_roman(prompt.rolled_tier),
                ),
            ),
            DiscoverReason::Fusion { card_id, fusion_tier } => (
                format!(
                    "✦ FUSION REWARD · DISCOVER 1 OF 3 (TIER {}){bonus_note}",
                    tier_roman(*fusion_tier)
                ),
                format!(
                    "Fused {} (Tier {}) · Reward rolled at Tier {}{bonus_note}",
                    card_id,
                    tier_roman(*fusion_tier),
                    tier_roman(prompt.rolled_tier),
                ),
            ),
        };
        set_text(refs.discover_title, &title);
        set_text(refs.discover_sub, &sub);

        // Bake full rendered `arena_card_render` faces whenever the current choices change.
        if discover_painter.cache.rendered_ids != prompt.choices {
            discover_painter.cache.rendered_ids = prompt.choices.clone();
            discover_painter.cache.images.clear();
            for card_id in &prompt.choices {
                if let Some(def) = board.def_named(card_id) {
                    let face = discover_painter.art.spawn_face(
                        &mut discover_painter.images,
                        def,
                        def.pwr as i32,
                        def.hp as i32,
                        false,
                        false,
                        None,
                    );
                    discover_painter.cache.images.push(face.image);
                }
            }
        }

        let hand_full = board.run.hand().len() >= MAX_HAND;
        set_text(
            refs.discover_defer_text,
            if hand_full {
                "Hand Full (10/10) · Defer to Place or Sell a Card first (Esc)"
            } else {
                "Defer · Inspect Board First (Esc)"
            },
        );
        for (i, ui) in refs.discover_choices.iter().enumerate() {
            let Some(card_id) = prompt.choices.get(i) else {
                set_vis(ui.btn, false);
                continue;
            };
            set_vis(ui.btn, true);
            if let Some(handle) = discover_painter.cache.images.get(i)
                && let Ok(mut img_node) = discover_painter.img_nodes.get_mut(ui.image)
                && img_node.image != *handle
            {
                img_node.image = handle.clone();
            }
            // Check if picking this card completes a 3-copy Awaken (allowed even at 10/10 Hand!).
            let copies_owned = board
                .run
                .hand()
                .iter()
                .chain(board.run.board().iter().flatten())
                .filter(|c| !c.awoken && c.card_id == *card_id)
                .count();
            if copies_owned >= 2 {
                set_text(ui.cta, "★ Pick → Triggers 3-Copy Awaken!");
                set_color(ui.cta, GOLD_BTN);
            } else if hand_full {
                set_text(ui.cta, "Hand Full (10/10) — Defer first");
                set_color(ui.cta, EMBER);
            } else if prompt.bonus_gold > 0 {
                set_text(ui.cta, &format!("Click to Pick (+{}g) →", prompt.bonus_gold));
                set_color(ui.cta, GOLD_BTN);
            } else {
                set_text(ui.cta, "Click to add to Hand →");
                set_color(ui.cta, GOLD_BTN);
            }
        }
    }

    // 2. Today's Champion Inspect (live pinned 24h Daily Champion from AsyncArenaClient)
    set_vis(refs.champion_modal, pure && board.ui.champion_open);
    if pure && board.ui.champion_open {
        let rec = &board.pvp.pinned.champion;
        let mode_label = transport_badge(board.pvp.transport_mode());
        set_text(
            refs.champion_title,
            &format!("TODAY'S CHAMPION · {}", rec.player_tag.to_uppercase()),
        );
        set_text(
            refs.champion_sub,
            &format!(
                "{} · {} · {}★ Tier Budget · {} · Inspect from Round 1 to plan counters",
                rec.reign_record, rec.day_key, rec.board.tier_budget_sum, mode_label
            ),
        );
        let champ = board.pvp.pinned_champion_ghost(&board.defs);
        for (lane, &text_e) in refs.champion_lane_texts.iter().enumerate() {
            let stack = &champ.lanes[lane];
            if stack.is_empty() {
                set_text(
                    text_e,
                    &format!(
                        "OPEN LANE\n\nUnopposed lane! Any striker you place here hits {}'s 10 Battle HP directly.",
                        rec.player_tag
                    ),
                );
            } else {
                let mut lines = Vec::new();
                for (depth, gu) in stack.iter().rev().enumerate() {
                    let def = &board.defs[gu.def_idx];
                    let (pwr, hp) = def.stats_for(gu.awoken);
                    let pos = if depth == 0 { "▲ FRONT (ABOVE)" } else { "▼ BEHIND (BELOW)" };
                    let star = if gu.awoken { "★ " } else { "" };
                    lines.push(format!(
                        "{pos}\n{star}{} ({}★) · {}/{}\n{}",
                        def.name,
                        tier_cost(def.tier),
                        pwr,
                        hp,
                        plain(def.idea_text_for(gu.awoken)),
                    ));
                }
                set_text(text_e, &lines.join("\n\n"));
            }
        }
    }

    // 3. Undiscovered Pair Pitch Modal
    set_vis(refs.pitch_modal, pure && board.ui.pitch.is_some());
    if let Some(pitch) = board.ui.pitch.as_ref() {
        let body = if pitch.pitched {
            format!(
                "Pitch recorded (stub) for {} × {}!\nCommunity fusion pitches will feed the curated fusion graph.",
                pitch.parent_a, pitch.parent_b
            )
        } else {
            format!(
                "{} × {} is an undiscovered Awoken pair with no curated fusion yet.\nWant to pitch what this dual-color card should do?",
                pitch.parent_a, pitch.parent_b
            )
        };
        set_text(refs.pitch_body, &body);
        set_text(
            refs.pitch_btn_text,
            if pitch.pitched { "Pitch Logged ✓" } else { "Pitch This Fusion (Stub)" },
        );
    }

    // 4. Live Top-3 Contenders Modal (wired to AsyncArenaClient + inspectable contender boards)
    set_vis(refs.top3_modal, pure && board.ui.top3_open);
    if pure && board.ui.top3_open {
        let contenders = &board.pvp.contenders;
        let champ_tag = &board.pvp.pinned.champion.player_tag;
        let mode_label = transport_badge(board.pvp.transport_mode());
        let your_id = board
            .pvp
            .your_contender
            .as_ref()
            .map(|c| c.contender_id.as_str());
        let your_rank = board.pvp.your_contender.as_ref().map(|c| c.rank);

        let title = if your_rank.is_some() {
            format!(
                "CROWN VICTORY! · LIVE TOP-3 CONTENDERS ({})",
                contenders.day_key
            )
        } else if contenders.champion_beaten_today {
            format!("LIVE TOP-3 CONTENDERS ({})", contenders.day_key)
        } else {
            format!("TOP-3 CONTENDERS · LOCKED ({})", contenders.day_key)
        };
        set_text(refs.top3_title, &title);

        let sub = if let Some(r) = your_rank {
            format!(
                "Your live rank: #{r} of {} Contenders · {mode_label} · Click any Contender row to inspect their 5-lane board",
                contenders.total_contenders.max(1)
            )
        } else if contenders.champion_beaten_today {
            format!(
                "{} Contenders ranked today via deterministic round-robin · {mode_label} · Click a row to inspect their board",
                contenders.total_contenders
            )
        } else {
            format!(
                "Today's Champion ({champ_tag}) stands unbeaten · {mode_label} · Defeat them on Round 12 to unlock the live Top 3"
            )
        };
        set_text(refs.top3_sub, &sub);

        let rows = contenders_from_response(
            contenders,
            board.run.catalog(),
            champ_tag,
            your_id,
        );
        let selected_idx = board
            .pvp
            .inspected_contender
            .min(contenders.top3.len().saturating_sub(1));

        for (i, (ui, entry)) in refs.top3_rows.iter().zip(rows.iter()).enumerate() {
            let selected = entry.board.is_some() && i == selected_idx;
            set_text(ui.rank, &format!("#{}", entry.rank));
            set_text(ui.name, &entry.name);
            set_text(ui.summary, &entry.summary);
            set_text(ui.score, &entry.score);
            if let Ok((mut bg, mut border)) = plain_bgs.get_mut(ui.box_node) {
                bg.0 = if entry.is_you {
                    Color::srgba(0.22, 0.17, 0.08, 0.98)
                } else if selected {
                    Color::srgba(0.15, 0.12, 0.08, 0.96)
                } else {
                    Color::srgba(0.10, 0.08, 0.06, 0.95)
                };
                *border = BorderColor::all(if selected {
                    GOLD_BTN
                } else if entry.is_you {
                    BRASS
                } else {
                    BRASS_DIM
                });
            }
        }

        // Inspectable 5-lane board for the currently selected Contender
        let inspected = rows
            .get(selected_idx)
            .and_then(|r| r.board.as_ref().map(|b| (r, b)));
        set_vis(refs.top3_inspect_panel, inspected.is_some());
        if let Ok(mut n) = nodes.get_mut(refs.top3_inspect_panel) {
            let want = if inspected.is_some() {
                Display::Flex
            } else {
                Display::None
            };
            if n.display != want {
                n.display = want;
            }
        }
        if let Some((entry, snap)) = inspected {
            set_text(
                refs.top3_inspect_title,
                &format!(
                    "INSPECTING #{} {} · {}★ TIER BUDGET (FRONT → BEHIND)",
                    entry.rank,
                    entry.name.to_uppercase(),
                    snap.tier_budget_sum
                ),
            );
            for (lane, &lane_text) in refs.top3_inspect_lanes.iter().enumerate() {
                let stack = &snap.lanes[lane];
                if stack.is_empty() {
                    set_text(lane_text, "OPEN LANE");
                } else {
                    let lines: Vec<String> = stack
                        .iter()
                        .rev()
                        .enumerate()
                        .map(|(depth, c)| {
                            let prefix = if depth == 0 { "▲" } else { "▼" };
                            let star = if c.awoken { "★" } else { "" };
                            let tier = board
                                .run
                                .catalog()
                                .card(&c.card_id)
                                .map_or(1, |d| d.budget_cost());
                            format!("{prefix} {star}{} ({tier}★)", c.card_id)
                        })
                        .collect();
                    set_text(lane_text, &lines.join("\n"));
                }
            }
        }
    }

    // Dock buttons
    let primary = primary_button(&board);
    for (button, glyph, label) in &refs.dock_labels {
        let enabled = button_enabled(&board, *button);
        let is_primary = *button == primary;
        match button {
            DockButton::Fight => {
                if pure && matches!(board.phase, Phase::Done(_)) {
                    if board.run.status() != RunStatus::InProgress {
                        set_text(*glyph, "↺");
                        set_text(*label, "Play Again");
                    } else if board.run.is_crown_round() {
                        set_text(*glyph, "★");
                        set_text(*label, "Crown Rematch");
                    } else {
                        set_text(*glyph, "▶");
                        set_text(*label, "Next Round");
                    }
                } else if pure && board.run.is_crown_round() {
                    set_text(*glyph, "★");
                    set_text(*label, "Crown Fight");
                } else {
                    set_text(*glyph, "▶");
                    set_text(*label, "Fight");
                }
            }
            DockButton::Pause => {
                let paused = board.phase == Phase::Battle && !board.playing;
                set_text(*glyph, if paused { "▶" } else { "❚❚" });
                set_text(*label, if paused { "Play" } else { "Pause" });
            }
            DockButton::Speed => {
                set_text(*label, if board.speed > 1.5 { "2× Speed" } else { "1× Speed" });
            }
            DockButton::Reset => {
                set_text(*label, if pure { "New Run" } else { "Reset" });
            }
            _ => {}
        }
        let ink = if is_primary {
            DARK_INK
        } else if enabled {
            PARCHMENT
        } else {
            Color::srgba(0.93, 0.89, 0.80, 0.3)
        };
        for e in [*glyph, *label] {
            set_color(e, ink);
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

    // Legacy presets panel highlight
    if !pure {
        for &(idx, key_e, name_e, sub_e) in &refs.preset_labels {
            let active = idx == board.preset;
            set_color(key_e, if active { PARCHMENT } else { BRASS });
            set_color(name_e, if active { BRASS } else { PARCHMENT });
            set_color(sub_e, if active { PARCHMENT.with_alpha(0.78) } else { MUTED });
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
    }

    // Dock hint
    let phase_hint = match board.phase {
        Phase::Prep if pure => "Shop (3g) · E reroll · Z freeze · C Champion · Space fight",
        Phase::Prep => "Drag cards to lanes · Space fights · F opens Forge",
        Phase::Battle => "Space pauses · → steps one beat",
        Phase::Done(_) if pure && board.run.status() != RunStatus::InProgress => {
            "Space or R starts a New Run"
        }
        Phase::Done(_) if pure => "Space advances to Next Round · R starts New Run",
        Phase::Done(_) => "R or Reset returns to prep",
    };
    let hint = board.hint.as_ref().map_or(phase_hint, |(h, _)| h.as_str());
    if let Some(&child) = children.get(refs.hint).ok().and_then(|c| c.first()) {
        set_text(child, hint);
        set_color(child, if board.hint.is_some() { EMBER } else { MUTED });
    }
}
