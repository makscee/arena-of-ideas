//! Minimal 3×3 Flip-Reveal Chain Grid Bevy Tabletop & `--grid-walk <dir>` Vertical Walk
//! (`makscee/games#50` §6, Slice 1 `makscee/games#51`).
//!
//! Renders the 1920×1080 side-by-side 3×3 tabletop via the temporary [`GridCardView`] shim,
//! supporting interactive Prep/Battle play and deterministic `--grid-walk` PNG verification.

use std::collections::HashMap;
use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    text::LineBreak,
};

use crate::{
    card_ui::{CardArtEngine, CardFonts, GridCardView},
    grid_cards::{GridCatalog, GridColor},
    grid_combat::{
        BattleTrace, CardFaceState, FrameKind, GRID_SLOTS, GridBoardInput, GridSlotInput, Side,
        simulate, slot_name,
    },
    grid_run::{BENCH_SLOTS, GridRunState, OwnedSlot, ShopOffer},
    layout::{CAM_Z, DESIGN_H, DESIGN_W, PX_PER_UNIT, fit_fov, fit_scale, to_world_at},
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    table::{CARD_H, CARD_W, CardMeshes, DESK_Z, GridStage, REST_Z, SHADOW_Z, SOCKET_Z, TableCamera},
};

// ---------------------------------------------------------------------------
// Exact 1920×1080 Layout Budget (§6)
// ---------------------------------------------------------------------------

const HEADER_LEFT: f32 = 30.0;
const HEADER_TOP: f32 = 10.0;
const HEADER_W: f32 = 1860.0;
const HEADER_H: f32 = 52.0;

const STAGE_TOP: f32 = 68.0;
const STAGE_H: f32 = 950.0;

const LEFT_COL_X: f32 = 30.0;
const LEFT_COL_W: f32 = 700.0;
const CENTER_COL_X: f32 = 745.0;
const CENTER_COL_W: f32 = 430.0;
const RIGHT_COL_X: f32 = 1190.0;
const RIGHT_COL_W: f32 = 700.0;

const GRID_CARD_W: f32 = 198.0;
const GRID_CARD_H: f32 = 278.0;
const GRID_GAP: f32 = 14.0;
const SHOP_CARD_W: f32 = 184.0;
const SHOP_CARD_H: f32 = 258.0;
const BENCH_CARD_W: f32 = 166.0;
const BENCH_CARD_H: f32 = 232.0;

const SCRUBBER_TOP: f32 = 1022.0;
const SCRUBBER_H: f32 = 50.0;

// Palette
const BRASS: Color = Color::srgb(0.88, 0.74, 0.44);
const BRASS_HI: Color = Color::srgb(0.98, 0.86, 0.56);
const BRASS_DIM: Color = Color::srgba(0.80, 0.65, 0.37, 0.42);
const PARCHMENT: Color = Color::srgb(0.94, 0.90, 0.82);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.72);
const PANEL_BG: Color = Color::srgba(0.055, 0.044, 0.036, 0.92);
const SUBPANEL_BG: Color = Color::srgba(0.085, 0.068, 0.055, 0.92);
const SELL_BG: Color = Color::srgba(0.36, 0.10, 0.08, 0.95);
const CRIMSON: Color = Color::srgb(0.92, 0.34, 0.28);
const EMERALD: Color = Color::srgb(0.32, 0.86, 0.54);
const COBALT: Color = Color::srgb(0.36, 0.72, 0.98);
const SOLAR: Color = Color::srgb(0.95, 0.78, 0.32);

// ---------------------------------------------------------------------------
// Public Plugin & Walk Config
// ---------------------------------------------------------------------------

#[derive(Resource, Debug, Clone)]
pub struct GridWalkConfig {
    pub output_dir: PathBuf,
    pub seed: u64,
}

pub struct GridTabletopPlugin;

impl Plugin for GridTabletopPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_grid_tabletop).add_systems(
            Update,
            (
                fit_grid_stage,
                drive_grid_walk.run_if(resource_exists::<GridWalkRunner>),
                handle_grid_buttons,
                handle_grid_keyboard,
                reconcile_grid_cards,
                sync_grid_hud,
            )
                .chain(),
        );
    }
}

// ---------------------------------------------------------------------------
// Resources & Components
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TablePhase {
    Prep,
    Battle,
}

#[derive(Resource)]
struct GridTableState {
    run: GridRunState,
    phase: TablePhase,
    enemy_board: GridBoardInput,
    battle: Option<BattleTrace>,
    frame_idx: usize,
    sell_banner_active: bool,
    status_banner: String,
    inspected: Option<GridCardView>,
    dirty: bool,
}

#[derive(Resource, Default)]
struct GridTextureCache {
    faces: HashMap<GridCardView, Handle<Image>>,
    backs: HashMap<(GridColor, bool, bool), Handle<Image>>,
}

impl GridTextureCache {
    fn face(
        &mut self,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
        view: &GridCardView,
    ) -> Handle<Image> {
        if let Some(h) = self.faces.get(view) {
            return h.clone();
        }
        let h = art.spawn_grid_card_face(images, view);
        self.faces.insert(view.clone(), h.clone());
        h
    }

    fn back(
        &mut self,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
        color: GridColor,
        warded: bool,
        sealed: bool,
    ) -> Handle<Image> {
        let key = (color, warded, sealed);
        if let Some(h) = self.backs.get(&key) {
            return h.clone();
        }
        let h = art.spawn_grid_card_back(images, color, warded, sealed);
        self.backs.insert(key, h.clone());
        h
    }
}

#[derive(Component)]
struct GridCardVisual;

#[derive(Component)]
struct GridSocketVisual;

#[derive(Component)]
struct HeaderText;

#[derive(Component)]
struct EnemyVitalsText;

#[derive(Component)]
struct YouVitalsText;

#[derive(Component)]
struct BeatCalloutText;

#[derive(Component)]
struct QueueStripText;

#[derive(Component)]
struct LogText;

#[derive(Component)]
struct InspectorText;

#[derive(Component)]
struct RightPanelTitle;

#[derive(Component)]
struct SellBannerNode;

#[derive(Component)]
struct ScrubberBar;

#[derive(Component)]
enum GridButton {
    BuyFirst,
    Reroll,
    ToggleSellBanner,
    Fight,
    StepBack,
    StepForward,
    BackToPrep,
}

#[derive(Resource)]
struct GridWalkRunner {
    output_dir: PathBuf,
    step: usize,
    wait_frames: u32,
    done_exit_frames: u32,
}

// ---------------------------------------------------------------------------
// Geometry Helpers
// ---------------------------------------------------------------------------

/// Design-space center `(x, y)` of slot `0..9` on `Side` (horizontally mirrored for Enemy).
fn grid_slot_center(side: Side, slot: usize) -> Vec2 {
    let row = slot / 3;
    let col = slot % 3;
    let vis_col = match side {
        Side::You => col,
        Side::Enemy => 2 - col, // Mirrored: TR near center, TL far right
    };
    let total_w = 3.0 * GRID_CARD_W + 2.0 * GRID_GAP;
    let total_h = 3.0 * GRID_CARD_H + 2.0 * GRID_GAP;
    let col_x0 = match side {
        Side::You => LEFT_COL_X + (LEFT_COL_W - total_w) * 0.5,
        Side::Enemy => RIGHT_COL_X + (RIGHT_COL_W - total_w) * 0.5,
    };
    let row_y0 = STAGE_TOP + 34.0 + (STAGE_H - 34.0 - total_h) * 0.5;
    Vec2::new(
        col_x0 + GRID_CARD_W * 0.5 + vis_col as f32 * (GRID_CARD_W + GRID_GAP),
        row_y0 + GRID_CARD_H * 0.5 + row as f32 * (GRID_CARD_H + GRID_GAP),
    )
}

/// Design-space center `(x, y)` of shop offer `0..5` in `3+2` layout on the Right column.
fn shop_slot_center(idx: usize) -> Vec2 {
    let (row, col, count) = if idx < 3 {
        (0, idx, 3)
    } else {
        (1, idx - 3, 2)
    };
    let gap = 16.0;
    let row_w = count as f32 * SHOP_CARD_W + (count - 1) as f32 * gap;
    let x0 = RIGHT_COL_X + (RIGHT_COL_W - row_w) * 0.5;
    let y0 = STAGE_TOP + 76.0;
    Vec2::new(
        x0 + SHOP_CARD_W * 0.5 + col as f32 * (SHOP_CARD_W + gap),
        y0 + SHOP_CARD_H * 0.5 + row as f32 * (SHOP_CARD_H + 14.0),
    )
}

/// Design-space center `(x, y)` of Reserve Bench slot `0..2` below Shop.
fn bench_slot_center(idx: usize) -> Vec2 {
    let gap = 22.0;
    let row_w = BENCH_SLOTS as f32 * BENCH_CARD_W + (BENCH_SLOTS - 1) as f32 * gap;
    let x0 = RIGHT_COL_X + (RIGHT_COL_W - row_w) * 0.5;
    let y = STAGE_TOP + 770.0;
    Vec2::new(
        x0 + BENCH_CARD_W * 0.5 + idx as f32 * (BENCH_CARD_W + gap),
        y,
    )
}

fn default_enemy_board() -> GridBoardInput {
    let mut b: GridBoardInput = Default::default();
    b[0] = Some(GridSlotInput::base("vampire"));
    b[1] = Some(GridSlotInput::base("venom_vial"));
    b[2] = Some(GridSlotInput::base("mirror_trap"));
    b[4] = Some(GridSlotInput::base("sun_idol"));
    b[6] = Some(GridSlotInput::base("cinder"));
    b[8] = Some(GridSlotInput::base("pyromancer"));
    b
}

// ---------------------------------------------------------------------------
// Text Helper (zero tofu symbols via DejaVuSans-Bold)
// ---------------------------------------------------------------------------

fn is_sym_glyph(c: char) -> bool {
    matches!(
        c,
        '★' | '☆' | '◆' | '◇' | '◈' | '✦' | '♥' | '▲' | '▼' | '◀' | '▶' | '×' | '→' | '⚔'
    )
}

fn spawn_sym_text(
    parent: &mut ChildSpawnerCommands,
    text: &str,
    fonts: &CardFonts,
    size: f32,
    color: Color,
    bold: bool,
) {
    let base = if bold {
        &fonts.serif_bold
    } else {
        &fonts.serif_regular
    };
    if !text.chars().any(is_sym_glyph) {
        parent.spawn((
            Text::new(text.to_string()),
            fonts.font(base, size),
            TextColor(color),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
        ));
        return;
    }
    parent
        .spawn((
            Text::new(""),
            fonts.font(base, size),
            TextColor(color),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
        ))
        .with_children(|t| {
            let mut buf = String::new();
            let mut cur_sym = false;
            for ch in text.chars() {
                let sym = is_sym_glyph(ch);
                if !buf.is_empty() && sym != cur_sym {
                    let face = if cur_sym { &fonts.symbols } else { base };
                    t.spawn((
                        TextSpan::new(std::mem::take(&mut buf)),
                        fonts.font(face, size),
                        TextColor(color),
                    ));
                }
                cur_sym = sym;
                buf.push(ch);
            }
            if !buf.is_empty() {
                let face = if cur_sym { &fonts.symbols } else { base };
                t.spawn((
                    TextSpan::new(buf),
                    fonts.font(face, size),
                    TextColor(color),
                ));
            }
        });
}

// ---------------------------------------------------------------------------
// Startup Setup
// ---------------------------------------------------------------------------

pub(crate) fn setup_grid_tabletop(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    walk_cfg: Option<Res<GridWalkConfig>>,
) {
    let fonts = CardFonts {
        serif_regular: asset_server.load("fonts/PTSerif-Regular.ttf"),
        serif_bold: asset_server.load("fonts/PTSerif-Bold.ttf"),
        symbols: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    commands.insert_resource(fonts.clone());

    let card_meshes = CardMeshes {
        card: meshes.add(Rectangle::new(CARD_W, CARD_H)),
        shadow: meshes.add(Rectangle::new(CARD_W * 1.12, CARD_H * 1.12)),
    };
    commands.insert_resource(card_meshes);
    commands.insert_resource(GridTextureCache::default());

    // 3D Camera aligned to 1920×1080 design plane
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: fit_fov(Vec2::new(DESIGN_W, DESIGN_H)),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
        TableCamera,
    ));

    // Dark walnut desk backdrop
    let desk_scale = (CAM_Z - DESK_Z) / CAM_Z;
    let desk_w = (DESIGN_W / PX_PER_UNIT) * desk_scale * 1.5;
    let desk_h = (DESIGN_H / PX_PER_UNIT) * desk_scale * 1.5;
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(desk_w, desk_h))),
        MeshMaterial3d(desk_mats.add(DeskMaterial {
            params: Vec4::new(PX_PER_UNIT / desk_scale, 0.0, 0.0, 0.0),
        })),
        Transform::from_xyz(0.0, 0.0, DESK_Z),
    ));

    let seed = walk_cfg.as_ref().map_or(0xA2E4_0051, |c| c.seed);
    let run = GridRunState::new(GridCatalog::starter(), seed);
    let first_view = run.catalog.card("sun_idol").map(|d| GridCardView::from_def(d, 1, false, false));

    commands.insert_resource(GridTableState {
        run,
        phase: TablePhase::Prep,
        enemy_board: default_enemy_board(),
        battle: None,
        frame_idx: 0,
        sell_banner_active: false,
        status_banner: "3×3 Flip-Reveal Chain Grid — Slice 1 Vertical Walk".to_string(),
        inspected: first_view,
        dirty: true,
    });

    if let Some(cfg) = walk_cfg {
        let _ = std::fs::create_dir_all(&cfg.output_dir);
        commands.insert_resource(GridWalkRunner {
            output_dir: cfg.output_dir.clone(),
            step: 0,
            wait_frames: 16,
            done_exit_frames: 0,
        });
    }

    // 2D 1920×1080 HUD overlay aligned with camera letterboxing
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(DESIGN_W),
                height: Val::Px(DESIGN_H),
                ..default()
            },
            Pickable::IGNORE,
            GridStage,
        ))
        .with_children(|root| {
            // Top Header (1860×52)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(HEADER_LEFT),
                    top: Val::Px(HEADER_TOP),
                    width: Val::Px(HEADER_W),
                    height: Val::Px(HEADER_H),
                    padding: UiRect::horizontal(Val::Px(18.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|h| {
                h.spawn((
                    Text::new("ARENA OF IDEAS · 3×3 CHAIN GRID"),
                    fonts.font(&fonts.serif_bold, 20.0),
                    TextColor(BRASS_HI),
                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                    HeaderText,
                ));
                spawn_sym_text(
                    h,
                    "ZERO PWR/HP  ·  FACE-DOWN REVEAL  ·  SLICE 1 WALK",
                    &fonts,
                    14.0,
                    MUTED,
                    false,
                );
            });

            // Left Column header label (Your 3×3 Grid)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(LEFT_COL_X),
                    top: Val::Px(STAGE_TOP),
                    width: Val::Px(LEFT_COL_W),
                    height: Val::Px(28.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|l| {
                spawn_sym_text(l, "YOUR 3×3 GRID  (SWEEP 1 → 9)", &fonts, 16.0, BRASS, true);
            });

            // Right Column header label (Shop / Enemy Mirrored 3×3)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(RIGHT_COL_X),
                    top: Val::Px(STAGE_TOP),
                    width: Val::Px(RIGHT_COL_W),
                    height: Val::Px(28.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|r| {
                r.spawn((
                    Text::new("SHOP (3g) & RESERVE BENCH"),
                    fonts.font(&fonts.serif_bold, 16.0),
                    TextColor(BRASS),
                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                    RightPanelTitle,
                ));
            });

            // Drag-only Sell Drop Banner sliding over top of Shop (+2g / +4g / +6g)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(RIGHT_COL_X + 36.0),
                    top: Val::Px(STAGE_TOP + 34.0),
                    width: Val::Px(RIGHT_COL_W - 72.0),
                    height: Val::Px(74.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.5)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(SELL_BG),
                BorderColor::all(CRIMSON),
                GlobalZIndex(20),
                SellBannerNode,
            ))
            .with_children(|s| {
                spawn_sym_text(
                    s,
                    "DROP TO SELL   ·   ◆ Lv.1 +2g   ·   ◆◆ Lv.2 +4g   ·   ★ GOLDEN +6g",
                    &fonts,
                    18.0,
                    PARCHMENT,
                    true,
                );
            });

            // Center Column (430×950 exact §6 vertical stack)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(CENTER_COL_X),
                    top: Val::Px(STAGE_TOP),
                    width: Val::Px(CENTER_COL_W),
                    height: Val::Px(STAGE_H),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                // 1. Enemy Vitals (84px)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(84.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(CRIMSON),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("ENEMY · 25 HP · 0 SH · 0 PSN"),
                        fonts.font(&fonts.serif_bold, 17.0),
                        TextColor(PARCHMENT),
                        EnemyVitalsText,
                    ));
                });

                // 2. You Vitals (84px)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(84.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(SOLAR),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("YOU · 25 HP · 0 SH · 0 PSN"),
                        fonts.font(&fonts.serif_bold, 17.0),
                        TextColor(PARCHMENT),
                        YouVitalsText,
                    ));
                });

                // 3. Active Beat Callout (86px)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(86.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(SUBPANEL_BG),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("PREP PHASE — BUY, STACK, OR FIGHT"),
                        fonts.font(&fonts.serif_bold, 15.0),
                        TextColor(BRASS_HI),
                        BeatCalloutText,
                    ));
                });

                // 4. Pending Queue Strip (54px)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(54.0),
                        padding: UiRect::horizontal(Val::Px(10.0)),
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("QUEUE: empty"),
                        fonts.font(&fonts.serif_regular, 14.0),
                        TextColor(MUTED),
                        QueueStripText,
                    ));
                });

                // 5. Controls (84px)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(84.0),
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(6.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    let buttons = [
                        ("Buy 3g", GridButton::BuyFirst, BRASS_DIM),
                        ("Reroll 1g", GridButton::Reroll, BRASS_DIM),
                        ("Sell", GridButton::ToggleSellBanner, CRIMSON),
                        ("FIGHT", GridButton::Fight, SOLAR),
                        ("< Step", GridButton::StepBack, COBALT),
                        ("Step >", GridButton::StepForward, COBALT),
                        ("Prep", GridButton::BackToPrep, EMERALD),
                    ];
                    for (label, tag, border_col) in buttons {
                        row.spawn((
                            Button,
                            Node {
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.5)),
                                ..default()
                            },
                            BackgroundColor(SUBPANEL_BG),
                            BorderColor::all(border_col),
                            tag,
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                Text::new(label),
                                fonts.font(&fonts.serif_bold, 13.5),
                                TextColor(PARCHMENT),
                                TextLayout::new_with_linebreak(LineBreak::NoWrap),
                            ));
                        });
                    }
                });

                // 6. Last 3 Beats Log (108px)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(108.0),
                        padding: UiRect::all(Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("Log ready."),
                        fonts.font(&fonts.serif_regular, 13.0),
                        TextColor(MUTED),
                        LogText,
                    ));
                });

                // 7. Dedicated Card Inspector (410px)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(410.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        flex_direction: FlexDirection::Column,
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("CARD INSPECTOR"),
                        fonts.font(&fonts.serif_bold, 16.0),
                        TextColor(BRASS_HI),
                    ));
                    b.spawn((
                        Text::new("Select or step a card to inspect its Base & Golden clauses."),
                        fonts.font(&fonts.serif_regular, 15.0),
                        TextColor(PARCHMENT),
                        InspectorText,
                    ));
                });
            });

            // Bottom Full-Width Rewind Scrubber (1860×50)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(HEADER_LEFT),
                    top: Val::Px(SCRUBBER_TOP),
                    width: Val::Px(HEADER_W),
                    height: Val::Px(SCRUBBER_H),
                    padding: UiRect::horizontal(Val::Px(14.0)),
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS_DIM),
                ScrubberBar,
            ));
        });
}

// ---------------------------------------------------------------------------
// Letterbox Stage Fit (Retina-safe per wiki/arena.md)
// ---------------------------------------------------------------------------

fn fit_grid_stage(
    windows: Query<&Window>,
    mut ui_scale: ResMut<UiScale>,
    mut cams: Query<&mut Projection, With<TableCamera>>,
    mut stages: Query<&mut Node, With<GridStage>>,
) {
    let Ok(win) = windows.single() else { return };
    let size = Vec2::new(win.width(), win.height());
    let scale = fit_scale(size);
    ui_scale.0 = scale;
    let fov = fit_fov(size);
    for mut proj in &mut cams {
        if let Projection::Perspective(ref mut p) = *proj {
            p.fov = fov;
        }
    }
    let left = (size.x / scale - DESIGN_W) * 0.5;
    let top = (size.y / scale - DESIGN_H) * 0.5;
    for mut node in &mut stages {
        node.left = Val::Px(left);
        node.top = Val::Px(top);
    }
}

// ---------------------------------------------------------------------------
// Input Handlers (Interactive Play)
// ---------------------------------------------------------------------------

fn handle_grid_buttons(
    mut state: ResMut<GridTableState>,
    interactions: Query<(&Interaction, &GridButton), Changed<Interaction>>,
) {
    for (inter, btn) in &interactions {
        if *inter != Interaction::Pressed {
            continue;
        }
        match btn {
            GridButton::BuyFirst => {
                if state.phase == TablePhase::Prep
                    && let Some(shop_idx) = state.run.shop.iter().position(Option::is_some)
                    && let Some(empty_grid) = state.run.grid.iter().position(Option::is_none)
                    && state.run.buy_to_slot(shop_idx, OwnedSlot::Grid(empty_grid)).is_ok()
                {
                    state.status_banner = format!("Bought offer {shop_idx} into slot {}", empty_grid + 1);
                    state.dirty = true;
                }
            }
            GridButton::Reroll => {
                if state.phase == TablePhase::Prep && state.run.reroll_shop().is_ok() {
                    state.status_banner = "Rerolled shop (-1g)".to_string();
                    state.dirty = true;
                }
            }
            GridButton::ToggleSellBanner => {
                if state.phase == TablePhase::Prep {
                    state.sell_banner_active = !state.sell_banner_active;
                    state.dirty = true;
                }
            }
            GridButton::Fight => {
                if state.phase == TablePhase::Prep {
                    let enemy = state.enemy_board.clone();
                    let trace = state.run.fight(&enemy);
                    state.battle = Some(trace);
                    state.frame_idx = 0;
                    state.phase = TablePhase::Battle;
                    state.sell_banner_active = false;
                    state.inspected = None;
                    state.status_banner = "Battle started: all cards face-down!".to_string();
                    state.dirty = true;
                }
            }
            GridButton::StepBack => {
                if state.phase == TablePhase::Battle && state.frame_idx > 0 {
                    state.frame_idx -= 1;
                    state.dirty = true;
                }
            }
            GridButton::StepForward => {
                if state.phase == TablePhase::Battle
                    && let Some(b) = &state.battle
                    && state.frame_idx + 1 < b.frames.len()
                {
                    state.frame_idx += 1;
                    state.dirty = true;
                }
            }
            GridButton::BackToPrep => {
                if state.phase == TablePhase::Battle {
                    if let Some(b) = state.battle.take() {
                        state.run.finish_battle_to_next_shop(b.outcome);
                    }
                    state.phase = TablePhase::Prep;
                    state.frame_idx = 0;
                    state.status_banner = "Returned to Prep (battle-is-a-copy restored intact)".to_string();
                    state.dirty = true;
                }
            }
        }
    }
}

fn handle_grid_keyboard(mut state: ResMut<GridTableState>, keys: Res<ButtonInput<KeyCode>>) {
    if state.phase == TablePhase::Battle {
        if (keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::ArrowRight))
            && let Some(b) = &state.battle
            && state.frame_idx + 1 < b.frames.len()
        {
            state.frame_idx += 1;
            state.dirty = true;
        }
        if keys.just_pressed(KeyCode::ArrowLeft) && state.frame_idx > 0 {
            state.frame_idx -= 1;
            state.dirty = true;
        }
    }
}

// ---------------------------------------------------------------------------
// Automated `--grid-walk <dir>` Driver (Slice 1 Vertical Walk)
// ---------------------------------------------------------------------------

fn drive_grid_walk(
    mut commands: Commands,
    mut runner: ResMut<GridWalkRunner>,
    mut state: ResMut<GridTableState>,
    mut exit: MessageWriter<AppExit>,
) {
    if runner.done_exit_frames > 0 {
        runner.done_exit_frames -= 1;
        if runner.done_exit_frames == 0 {
            exit.write(AppExit::Success);
        }
        return;
    }
    if runner.wait_frames > 0 {
        runner.wait_frames -= 1;
        return;
    }

    match runner.step {
        // Step 0: Stage Buy (3g each) and place all 6 walk cards on Your 3×3 Grid
        0 => {
            state.run.gold = 30;
            state.run.shop = vec![
                Some(ShopOffer { card_id: "pyromancer".into(), frozen: false }),
                Some(ShopOffer { card_id: "cinder".into(), frozen: false }),
                Some(ShopOffer { card_id: "mirror_trap".into(), frozen: false }),
                Some(ShopOffer { card_id: "vampire".into(), frozen: false }),
                Some(ShopOffer { card_id: "sun_idol".into(), frozen: false }),
            ];
            state.run.buy_to_slot(0, OwnedSlot::Grid(0)).expect("buy pyromancer TL");
            state.run.buy_to_slot(1, OwnedSlot::Grid(1)).expect("buy cinder TM");
            state.run.buy_to_slot(2, OwnedSlot::Grid(2)).expect("buy mirror_trap TR");
            state.run.buy_to_slot(3, OwnedSlot::Grid(3)).expect("buy vampire ML");
            state.run.buy_to_slot(4, OwnedSlot::Grid(4)).expect("buy sun_idol CENTER");
            // Refill shop with 6th walk card (venom_vial) + copies for stacking
            state.run.shop = vec![
                Some(ShopOffer { card_id: "venom_vial".into(), frozen: false }),
                Some(ShopOffer { card_id: "pyromancer".into(), frozen: false }),
                Some(ShopOffer { card_id: "pyromancer".into(), frozen: false }),
                Some(ShopOffer { card_id: "sun_idol".into(), frozen: false }),
            ];
            state.run.buy_to_slot(0, OwnedSlot::Grid(5)).expect("buy venom_vial MR");
            state.inspected = state
                .run
                .catalog
                .card("cinder")
                .map(|d| GridCardView::from_def(d, 1, false, false));
            state.status_banner = "Walk 1/6: Prep Buy (6 walk cards incl. Cinder sigil)".to_string();
            state.dirty = true;
            runner.step = 1;
            runner.wait_frames = 12;
        }
        1 => {
            let p = runner.output_dir.join("01_prep_buy.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 2;
            runner.wait_frames = 14;
        }
        // Step 2: Manual Stack Lv.1 -> Lv.2, then 3rd copy instant collapse -> ★ GOLDEN
        2 => {
            // Buy 2nd Pyromancer onto Grid(0) -> Lv.2 (pure investment, 0 extra combat stats)
            state.run.buy_to_slot(1, OwnedSlot::Grid(0)).expect("stack Lv.2 pyromancer");
            assert_eq!(state.run.grid[0].as_ref().unwrap().copies, 2);
            assert!(!state.run.grid[0].as_ref().unwrap().is_golden());
            // Buy 3rd Pyromancer onto Bench(0) -> instant 3-copy collapse to Golden!
            let dest = state.run.buy_to_slot(2, OwnedSlot::Bench(0)).expect("collapse Golden");
            assert!(state.run.get_owned(dest).unwrap().is_golden());
            state.run.move_or_stack(dest, OwnedSlot::Grid(0)).expect("move Golden to TL");
            assert!(state.run.grid[0].as_ref().unwrap().is_golden());
            // Also buy a 2nd Sun Idol onto Grid(4) to show ◆◆ Lv.2 alongside ★ GOLDEN simultaneously!
            state.run.buy_to_slot(3, OwnedSlot::Grid(4)).expect("stack Lv.2 sun_idol");
            assert_eq!(state.run.grid[4].as_ref().unwrap().copies, 2);
            state.inspected = state
                .run
                .catalog
                .card("pyromancer")
                .map(|d| GridCardView::from_def(d, 3, false, false));
            state.status_banner = "Walk 2/6: Stack Lv.2 (Sun Idol ◆◆) & Instant Golden Collapse (Pyromancer ★)".to_string();
            state.dirty = true;
            runner.step = 3;
            runner.wait_frames = 12;
        }
        3 => {
            let p = runner.output_dir.join("02_stack_lv2_golden.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 4;
            runner.wait_frames = 14;
        }
        // Step 4: Sell Banner active + sell Mirror Trap (+2g)
        4 => {
            state.sell_banner_active = true;
            let gold_before = state.run.gold;
            let refund = state.run.sell(OwnedSlot::Grid(2)).expect("sell mirror_trap");
            assert_eq!(refund, 2);
            assert_eq!(state.run.gold, gold_before + 2);
            state.status_banner = "Walk 3/6: Sell Drop Banner (+2g/4g/6g) — Sold Mirror Trap (+2g)".to_string();
            state.dirty = true;
            runner.step = 5;
            runner.wait_frames = 12;
        }
        5 => {
            let p = runner.output_dir.join("03_sell_banner.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 6;
            runner.wait_frames = 14;
        }
        // Step 6: Enter Battle from hidden colored backs (Frame 0) + determinism check
        6 => {
            state.sell_banner_active = false;
            let grid_before_battle = state.run.grid.clone();
            let you_in = state.run.to_battle_input();
            let enemy = state.enemy_board.clone();
            let trace_a = simulate(&state.run.catalog, &you_in, &enemy);
            let trace_b = simulate(&state.run.catalog, &you_in, &enemy);
            assert_eq!(trace_a, trace_b, "grid-walk determinism check failed!");
            let trace = state.run.fight(&enemy);
            assert_eq!(trace, trace_a);
            assert_eq!(state.run.grid, grid_before_battle, "battle-is-a-copy restore check failed!");

            // Verify Frame 0 starts every card face-down
            for side in 0..2 {
                for c in trace.frames[0].grids[side].iter().flatten() {
                    assert_eq!(c.face, CardFaceState::FaceDown, "Frame 0 must be 100% face-down");
                }
            }
            state.battle = Some(trace);
            state.frame_idx = 0;
            state.phase = TablePhase::Battle;
            state.inspected = None;
            state.status_banner = "Walk 4/6: Battle Start — All Cards Face-Down (Colored Backs Only)".to_string();
            state.dirty = true;
            runner.step = 7;
            runner.wait_frames = 12;
        }
        7 => {
            let p = runner.output_dir.join("04_battle_facedown.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 8;
            runner.wait_frames = 14;
        }
        // Step 8: Step to Frame 1 (Preview — You flips & spotlights without changing committed HP)
        8 => {
            let total = state.battle.as_ref().map_or(1, |b| b.frames.len());
            state.frame_idx = 1.min(total - 1);
            if let Some(b) = &state.battle {
                assert_eq!(b.frames[state.frame_idx].kind, FrameKind::Preview);
            }
            state.status_banner = "Walk 5/6: Pair 1 Preview Frame (You flips, Enemy hidden, HP uncommitted)".to_string();
            state.dirty = true;
            runner.step = 9;
            runner.wait_frames = 12;
        }
        9 => {
            let p = runner.output_dir.join("05_battle_preview_flip.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 10;
            runner.wait_frames = 14;
        }
        // Step 10: Step forward through Commit frames (Pair 1 Commit + Pair 2 Commit)
        10 => {
            let total = state.battle.as_ref().map_or(1, |b| b.frames.len());
            state.frame_idx = 4.min(total - 1);
            state.status_banner = format!(
                "Walk 6/6: Stepped Reveal & Atomic Commit (Frame {}/{})",
                state.frame_idx,
                total - 1
            );
            state.dirty = true;
            runner.step = 11;
            runner.wait_frames = 12;
        }
        11 => {
            let p = runner.output_dir.join("06_battle_commit_reveal.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            eprintln!(
                "grid_walk_ok: dir={} frames={} outcome={:?}",
                runner.output_dir.display(),
                state.battle.as_ref().map_or(0, |b| b.frames.len()),
                state.battle.as_ref().map(|b| b.outcome)
            );
            runner.step = 12;
            runner.done_exit_frames = 20;
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// 3D Card & Socket Reconciliation
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn reconcile_grid_cards(
    mut commands: Commands,
    mut state: ResMut<GridTableState>,
    art: Res<CardArtEngine>,
    card_meshes: Res<CardMeshes>,
    mut cache: ResMut<GridTextureCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
    existing_cards: Query<Entity, With<GridCardVisual>>,
    existing_sockets: Query<Entity, With<GridSocketVisual>>,
) {
    if !state.dirty {
        return;
    }
    state.dirty = false;

    for e in &existing_cards {
        commands.entity(e).despawn();
    }
    for e in &existing_sockets {
        commands.entity(e).despawn();
    }

    let mut sockets_to_spawn: Vec<(Vec2, f32, f32, f32)> = Vec::new();
    let mut cards_to_spawn: Vec<(Vec2, f32, f32, Handle<Image>, f32, f32)> = Vec::new();

    // Always draw Your 3×3 sockets
    for slot in 0..GRID_SLOTS {
        sockets_to_spawn.push((grid_slot_center(Side::You, slot), GRID_CARD_W, GRID_CARD_H, 0.0));
    }

    match state.phase {
        TablePhase::Prep => {
            // Your 3×3 Grid cards (face-up during Prep)
            for slot in 0..GRID_SLOTS {
                if let Some(owned) = &state.run.grid[slot]
                    && let Some(def) = state.run.catalog.card(&owned.card_id)
                {
                    let view = GridCardView::from_def(def, owned.copies, owned.next_battle_ward, false);
                    let tex = cache.face(&art, &mut images, &view);
                    cards_to_spawn.push((grid_slot_center(Side::You, slot), GRID_CARD_W, REST_Z, tex, 0.0, 0.0));
                }
            }
            // Right column: Shop offers (3+2) + 2-slot Reserve Bench
            for (idx, offer) in state.run.shop.iter().enumerate().take(5) {
                let c = shop_slot_center(idx);
                sockets_to_spawn.push((c, SHOP_CARD_W, SHOP_CARD_H, 0.0));
                if let Some(off) = offer
                    && let Some(def) = state.run.catalog.card(&off.card_id)
                {
                    let view = GridCardView::from_def(def, 1, false, false);
                    let tex = cache.face(&art, &mut images, &view);
                    cards_to_spawn.push((c, SHOP_CARD_W, REST_Z, tex, 0.0, 0.0));
                }
            }
            for idx in 0..BENCH_SLOTS {
                let c = bench_slot_center(idx);
                sockets_to_spawn.push((c, BENCH_CARD_W, BENCH_CARD_H, 0.0));
                if let Some(owned) = &state.run.bench[idx]
                    && let Some(def) = state.run.catalog.card(&owned.card_id)
                {
                    let view = GridCardView::from_def(def, owned.copies, owned.next_battle_ward, false);
                    let tex = cache.face(&art, &mut images, &view);
                    cards_to_spawn.push((c, BENCH_CARD_W, REST_Z, tex, 0.0, 0.0));
                }
            }
        }
        TablePhase::Battle => {
            for slot in 0..GRID_SLOTS {
                sockets_to_spawn.push((grid_slot_center(Side::Enemy, slot), GRID_CARD_W, GRID_CARD_H, 0.0));
            }
            if let Some(trace) = &state.battle
                && let Some(frame) = trace.frames.get(state.frame_idx)
            {
                for side in [Side::You, Side::Enemy] {
                    let s_idx = side.idx();
                    for slot in 0..GRID_SLOTS {
                        if let Some(card) = &frame.grids[s_idx][slot]
                            && let Some(def) = state.run.catalog.card(&card.card_id)
                        {
                            let is_active = frame.active_side == Some(side)
                                && frame.active_slot == Some(slot);
                            let tex = match card.face {
                                CardFaceState::FaceDown => {
                                    // True face-down mystery: colored back ONLY!
                                    cache.back(&art, &mut images, def.color, card.warded, card.sealed)
                                }
                                CardFaceState::Revealed => {
                                    let copies = if card.golden { 3 } else { 1 };
                                    let view = GridCardView::from_def(def, copies, card.warded, card.sealed);
                                    cache.face(&art, &mut images, &view)
                                }
                            };
                            let (w, z, flash, hover) = if is_active {
                                (GRID_CARD_W * 1.18, 0.55, 0.22, 0.85)
                            } else {
                                (GRID_CARD_W, REST_Z, 0.0, 0.0)
                            };
                            cards_to_spawn.push((grid_slot_center(side, slot), w, z, tex, flash, hover));
                        }
                    }
                }
            }
        }
    }

    for (center, w_px, h_px, highlight) in sockets_to_spawn {
        let pos = to_world_at(center, SOCKET_Z);
        let mesh = meshes.add(Rectangle::new(w_px / PX_PER_UNIT, h_px / PX_PER_UNIT));
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(socket_mats.add(SocketMaterial {
                params: Vec4::new(w_px, h_px, highlight, 0.0),
            })),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z),
            GridSocketVisual,
        ));
    }

    for (center, w_px, z, tex, flash, hover) in cards_to_spawn {
        let scale = (w_px / PX_PER_UNIT) / CARD_W;
        let pos = to_world_at(center, z);
        let sh_pos = to_world_at(center + Vec2::new(6.0, 10.0), SHADOW_Z);

        commands.spawn((
            Mesh3d(card_meshes.shadow.clone()),
            MeshMaterial3d(shadow_mats.add(ShadowMaterial {
                params: Vec4::new(0.24, 0.52, 0.0, 0.0),
            })),
            Transform::from_xyz(sh_pos.x, sh_pos.y, SHADOW_Z).with_scale(Vec3::splat(scale)),
            GridCardVisual,
        ));

        commands.spawn((
            Mesh3d(card_meshes.card.clone()),
            MeshMaterial3d(surface_mats.add(CardSurfaceMaterial {
                state: Vec4::new(0.0, 0.0, hover, 0.0),
                fx: Vec4::new(flash, 0.0, 0.0, 0.0),
                face_texture: tex,
            })),
            Transform::from_xyz(pos.x, pos.y, z).with_scale(Vec3::splat(scale)),
            GridCardVisual,
        ));
    }
}

// ---------------------------------------------------------------------------
// 2D HUD Sync
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_grid_hud(
    mut commands: Commands,
    state: Res<GridTableState>,
    fonts: Res<CardFonts>,
    mut header_q: Query<&mut Text, (With<HeaderText>, Without<EnemyVitalsText>, Without<YouVitalsText>, Without<BeatCalloutText>, Without<QueueStripText>, Without<LogText>, Without<InspectorText>, Without<RightPanelTitle>)>,
    mut enemy_v_q: Query<&mut Text, (With<EnemyVitalsText>, Without<HeaderText>, Without<YouVitalsText>, Without<BeatCalloutText>, Without<QueueStripText>, Without<LogText>, Without<InspectorText>, Without<RightPanelTitle>)>,
    mut you_v_q: Query<&mut Text, (With<YouVitalsText>, Without<HeaderText>, Without<EnemyVitalsText>, Without<BeatCalloutText>, Without<QueueStripText>, Without<LogText>, Without<InspectorText>, Without<RightPanelTitle>)>,
    mut beat_q: Query<&mut Text, (With<BeatCalloutText>, Without<HeaderText>, Without<EnemyVitalsText>, Without<YouVitalsText>, Without<QueueStripText>, Without<LogText>, Without<InspectorText>, Without<RightPanelTitle>)>,
    mut queue_q: Query<&mut Text, (With<QueueStripText>, Without<HeaderText>, Without<EnemyVitalsText>, Without<YouVitalsText>, Without<BeatCalloutText>, Without<LogText>, Without<InspectorText>, Without<RightPanelTitle>)>,
    mut log_q: Query<&mut Text, (With<LogText>, Without<HeaderText>, Without<EnemyVitalsText>, Without<YouVitalsText>, Without<BeatCalloutText>, Without<QueueStripText>, Without<InspectorText>, Without<RightPanelTitle>)>,
    mut insp_q: Query<&mut Text, (With<InspectorText>, Without<HeaderText>, Without<EnemyVitalsText>, Without<YouVitalsText>, Without<BeatCalloutText>, Without<QueueStripText>, Without<LogText>, Without<RightPanelTitle>)>,
    mut right_title_q: Query<&mut Text, (With<RightPanelTitle>, Without<HeaderText>, Without<EnemyVitalsText>, Without<YouVitalsText>, Without<BeatCalloutText>, Without<QueueStripText>, Without<LogText>, Without<InspectorText>)>,
    mut sell_q: Query<&mut Node, With<SellBannerNode>>,
    scrubber_q: Query<Entity, With<ScrubberBar>>,
    scrubber_children: Query<&Children, With<ScrubberBar>>,
) {
    if !state.is_changed() {
        return;
    }

    if let Ok(mut t) = header_q.single_mut() {
        t.0 = format!(
            "ROUND {}/8  ·  GOLD {}g  ·  LIVES {}  ·  {}",
            state.run.round, state.run.gold, state.run.lives, state.status_banner
        );
    }

    if let Ok(mut sell_node) = sell_q.single_mut() {
        sell_node.display = if state.phase == TablePhase::Prep && state.sell_banner_active {
            Display::Flex
        } else {
            Display::None
        };
    }

    if let Ok(mut rt) = right_title_q.single_mut() {
        rt.0 = match state.phase {
            TablePhase::Prep => "SHOP (3g) & 2-SLOT RESERVE BENCH".to_string(),
            TablePhase::Battle => "ENEMY 3×3 GRID (HORIZONTALLY MIRRORED)".to_string(),
        };
    }

    let active_frame = state
        .battle
        .as_ref()
        .and_then(|b| b.frames.get(state.frame_idx));

    if let Some(frame) = active_frame {
        let yv = &frame.vitals[0];
        let ev = &frame.vitals[1];
        if let Ok(mut t) = enemy_v_q.single_mut() {
            t.0 = format!(
                "ENEMY   HP {}/25   SH {}   PSN {}/8   DMG {}",
                ev.hp, ev.shield, ev.poison, ev.total_hp_damage_dealt
            );
        }
        if let Ok(mut t) = you_v_q.single_mut() {
            t.0 = format!(
                "YOU     HP {}/25   SH {}   PSN {}/8   DMG {}",
                yv.hp, yv.shield, yv.poison, yv.total_hp_damage_dealt
            );
        }
        if let Ok(mut t) = beat_q.single_mut() {
            let chips = if frame.preview_chips.is_empty() {
                String::new()
            } else {
                format!(" [{}]", frame.preview_chips.join(" · "))
            };
            let who = match (frame.active_side, frame.active_slot, &frame.active_card_id) {
                (Some(s), Some(sl), Some(id)) => format!("{s:?} {id} @ {}", slot_name(sl)),
                _ => format!("{:?}", frame.kind),
            };
            t.0 = format!(
                "BEAT {}/{} ({:?}) — {}{}",
                frame.index,
                state.battle.as_ref().map_or(0, |b| b.frames.len().saturating_sub(1)),
                frame.kind,
                who,
                chips
            );
        }
        if let Ok(mut t) = queue_q.single_mut() {
            t.0 = format!(
                "ECHO QUEUE: Y={:?} E={:?}  |  REWIND: Y={:?} E={:?}",
                frame.pending_echo_slots[0],
                frame.pending_echo_slots[1],
                frame.pending_rewind_slots[0],
                frame.pending_rewind_slots[1],
            );
        }
        if let Ok(mut t) = log_q.single_mut() {
            t.0 = frame
                .log
                .iter()
                .rev()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
        }
    } else {
        if let Ok(mut t) = enemy_v_q.single_mut() {
            t.0 = "ENEMY   HP 25/25   SH 0   PSN 0/8   (HIDDEN)".to_string();
        }
        if let Ok(mut t) = you_v_q.single_mut() {
            t.0 = "YOU     HP 25/25   SH 0   PSN 0/8".to_string();
        }
        if let Ok(mut t) = beat_q.single_mut() {
            t.0 = "PREP PHASE — BUY (3g), STACK (Lv.2 -> GOLDEN), SELL, OR FIGHT".to_string();
        }
        if let Ok(mut t) = queue_q.single_mut() {
            t.0 = "QUEUE: ready for battle sweep (Top-Left 1 -> 9)".to_string();
        }
        if let Ok(mut t) = log_q.single_mut() {
            t.0 = state.status_banner.clone();
        }
    }

    if let Ok(mut t) = insp_q.single_mut() {
        if let Some(frame) = active_frame
            && let (Some(side), Some(slot)) = (frame.active_side, frame.active_slot)
            && let Some(card) = &frame.grids[side.idx()][slot]
            && card.face == CardFaceState::Revealed
            && let Some(def) = state.run.catalog.card(&card.card_id)
        {
            t.0 = format!(
                "\n{} ({}, Tier {})\n\nBase:\n{}\n\nGolden:\n{}",
                def.name,
                def.color.id().to_uppercase(),
                def.tier.roman(),
                def.base_copy,
                def.golden_copy
            );
        } else if let Some(v) = &state.inspected
            && let Some(def) = state.run.catalog.card(&v.id)
        {
            t.0 = format!(
                "\n{} ({}, Tier {}, {})\n\nBase:\n{}\n\nGolden:\n{}",
                def.name,
                def.color.id().to_uppercase(),
                def.tier.roman(),
                if v.golden { "GOLDEN" } else if v.copies == 2 { "Lv.2 (2/3)" } else { "Lv.1" },
                def.base_copy,
                def.golden_copy
            );
        } else if state.phase == TablePhase::Battle {
            t.0 = "\nAll cards start face-down behind colored backs.\n\nStep forward to reveal Pair 1.".to_string();
        }
    }

    // Refresh scrubber ticks
    if let Ok(bar_entity) = scrubber_q.single() {
        if let Ok(children) = scrubber_children.single() {
            for child in children.iter() {
                commands.entity(child).despawn();
            }
        }
        let total = state.battle.as_ref().map_or(0, |b| b.frames.len());
        let cur = state.frame_idx;
        commands.entity(bar_entity).with_children(|bar| {
            bar.spawn((
                Text::new("SCRUBBER:"),
                fonts.font(&fonts.serif_bold, 13.0),
                TextColor(BRASS),
                TextLayout::new_with_linebreak(LineBreak::NoWrap),
            ));
            if total == 0 {
                bar.spawn((
                    Text::new("Start a Fight to inspect & scrub BattleFrames."),
                    fonts.font(&fonts.serif_regular, 13.0),
                    TextColor(MUTED),
                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                ));
            } else if let Some(trace) = &state.battle {
                for f in trace.frames.iter().take(48) {
                    let col = if f.index == cur {
                        BRASS_HI
                    } else {
                        match f.kind {
                            FrameKind::Start => MUTED,
                            FrameKind::Preview => SOLAR,
                            FrameKind::Commit => COBALT,
                            FrameKind::FinalPoison => EMERALD,
                        }
                    };
                    bar.spawn((
                        Node {
                            width: Val::Px(if f.index == cur { 24.0 } else { 16.0 }),
                            height: Val::Px(if f.index == cur { 28.0 } else { 20.0 }),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(col),
                        BorderColor::all(Color::srgb(0.08, 0.06, 0.05)),
                    ));
                }
            }
        });
    }
}
