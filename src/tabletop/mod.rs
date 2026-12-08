//! Physical 3D Tabletop (`src/tabletop/mod.rs`) — Slice 1 Foundation.
//!
//! One continuous 16:9 3D walnut table (`CardSurfaceMaterial`, `DeskMaterial`, `ShadowMaterial`,
//! `SocketMaterial`, `TableCamera`) where EVERY interactive object (Units, Fusions, and bottom-titled
//! Auras) is a real 3D mesh card:
//! - Bottom center: Hearthstone-style fanned 3D Unit Hand (hover lifts/enlarges/tilts *that actual
//!   card* and parts neighbors — zero duplicate hover copies).
//! - Lower-middle (always visible & live): 5-lane board with upward-peeking buried Units (`Name +
//!   PWR/HP` at top) and downward-peeking tucked Auras (`◈ NAME ×N` at bottom), plus Left Flank
//!   Team Auras and Right Flank Unplayed Aura Stack.
//! - Fluid physical reordering: dragging a card across Hand or Lanes shifts neighboring/target cards
//!   out of the way in real time (gap opening, live lane swap preview, live above/below stack shift).
//! - Top stage (first launch): Pick-1-of-3 Tabletop Starter Draft (3 Units + 1 Aura) — hover to read
//!   and tilt, drag your pick down into your hand/board/aura stack.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use bevy::{
    app::AppExit,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    card_ui::{CardArtEngine, CardFonts},
    cards::{AuraId, AuraKind, CardDef, aura, starter_cards},
    layout::{self, CAM_Z, DESIGN_H, DESIGN_W, LANES, LANE_H, LANE_W, PX_PER_UNIT, to_world_at},
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    outworld::{
        AuraPlacement, CardInstance, CardInstanceId, CardMark, DraftOffer,
        ExpeditionPhase, OutworldState, Rarity, StackEdge,
    },
    outworld_ui::AppMode,
};

// ---------------------------------------------------------------------------
// 3D Geometry & Tabletop Layout Constants (1920×1080 Design Space)
// ---------------------------------------------------------------------------

pub const CARD_W: f32 = LANE_W / PX_PER_UNIT;
pub const CARD_H: f32 = CARD_W * 7.0 / 5.0;

const DESK_Z: f32 = -0.80;
const SOCKET_Z: f32 = -0.792;
const SHADOW_Z: f32 = -0.782;
const REST_Z: f32 = 0.0;
const HOVER_Z: f32 = 1.65;
const DRAG_Z: f32 = 2.60;
const INSPECT_Z: f32 = 4.60;

/// Top stage (Draft offers / future enemy row & fogged map)
const DRAFT_Y: f32 = 250.0;
const DRAFT_SCALE: f32 = 1.02;
const DRAFT_HOVER_SCALE: f32 = 1.14;
const DRAFT_XS: [f32; 3] = [560.0, 960.0, 1360.0];
const ENEMY_SOCKET_Y: f32 = 232.0;
const DESK_MIDLINE_Y: f32 = (ENEMY_SOCKET_Y + YOU_LANE_Y) * 0.5;

/// Lower-middle: Your 5-lane board (always visible & live)
const YOU_LANE_Y: f32 = 595.0;
const LANE_SCALE: f32 = 0.86;
const LANE_XS: [f32; LANES] = [460.0, 710.0, 960.0, 1210.0, 1460.0];

/// Flanks (Left = Active Team Auras, Right = Unplayed Aura Stack)
const TEAM_FLANK_X: f32 = 198.0;
const TEAM_FLANK_Y: f32 = 595.0;
const TEAM_FLANK_SCALE: f32 = 0.80;

const AURA_STACK_X: f32 = 1722.0;
const AURA_STACK_Y: f32 = 600.0;
const AURA_STACK_SCALE: f32 = 0.82;

/// Bottom center: Fanned 3D Unit Hand
const HAND_CENTER_X: f32 = 960.0;
const HAND_BASE_Y: f32 = 985.0;
const HAND_HOVER_Y: f32 = 842.0;
const HAND_SCALE: f32 = 0.86;
const HAND_HOVER_SCALE: f32 = 1.24;
const HAND_MAX_PITCH: f32 = 162.0;
const HAND_SPAN: f32 = 940.0;

/// Stack peeks (Units peek UP exposing top Name+PWR/HP; Auras peek DOWN exposing bottom ◈ NAME ×N)
const UNIT_PEEK_REST: f32 = 36.0;
const UNIT_PEEK_EXPAND: f32 = 66.0;
const AURA_PEEK_REST: f32 = 40.0;
const AURA_PEEK_EXPAND: f32 = 76.0;
const AURA_STACK_PEEK_REST: f32 = 42.0;
const AURA_STACK_PEEK_EXPAND: f32 = 86.0;

const DRAG_THRESHOLD_PX: f32 = 8.0;
const INSPECT_SCALE: f32 = 1.85;

// Palette for minimal whisper-quiet HUD
const BRASS: Color = Color::srgb(0.84, 0.70, 0.42);
const PARCHMENT: Color = Color::srgb(0.94, 0.90, 0.82);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.65);
const CRIMSON: Color = Color::srgb(0.86, 0.28, 0.24);
const PANEL_BG: Color = Color::srgba(0.06, 0.048, 0.038, 0.84);
const BRASS_DIM: Color = Color::srgba(0.80, 0.65, 0.37, 0.35);

// ---------------------------------------------------------------------------
// Plugin & Launch Config
// ---------------------------------------------------------------------------

pub fn is_tabletop_mode(mode: Res<AppMode>) -> bool {
    *mode == AppMode::Tabletop
}

#[derive(Resource, Debug, Clone)]
pub struct TabletopShotsConfig {
    pub output_dir: PathBuf,
    pub seed: u64,
}

pub struct TabletopPlugin;

impl Plugin for TabletopPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_tabletop.run_if(is_tabletop_mode))
            .add_systems(
                Update,
                (
                    fit_tabletop_stage,
                    drive_tabletop_shots.run_if(resource_exists::<TabletopShotsRunner>),
                    handle_tabletop_buttons,
                    handle_tabletop_input,
                    reconcile_tabletop_cards,
                    animate_tabletop_cards,
                    update_tabletop_hud,
                    update_tabletop_fps,
                )
                    .chain()
                    .run_if(is_tabletop_mode),
            );
    }
}

// ---------------------------------------------------------------------------
// Components & Session State
// ---------------------------------------------------------------------------

#[derive(Component)]
pub struct TabletopCamera;

#[derive(Component)]
struct TabletopFpsText;

#[derive(Component)]
struct TabletopPromptTitle;

#[derive(Component)]
struct TabletopPromptSub;

#[derive(Component)]
struct TabletopBudgetText;

#[derive(Component)]
struct TabletopHpText;

#[derive(Component)]
struct TabletopToastText;

#[derive(Component)]
struct TabletopActionButton(TabletopButton);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabletopButton {
    Redraft,
}

#[derive(Component)]
struct TabletopSocket {
    kind: SocketKind,
    mat: Handle<SocketMaterial>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SocketKind {
    YouLane(usize),
    EnemyLane(usize),
    TeamFlank,
    AuraStack,
}

#[derive(Component)]
struct TabletopCardShadow;

#[derive(Debug, Clone, PartialEq, Eq)]
enum CardKind {
    Unit {
        card_id: String,
        rarity: Rarity,
        is_true: bool,
        mark: Option<CardMark>,
    },
    Aura {
        aura_id: AuraId,
        charges: Option<u32>,
    },
}

impl CardKind {
    fn is_unit(&self) -> bool {
        matches!(self, Self::Unit { .. })
    }

    fn is_lane_aura(&self) -> bool {
        matches!(self, Self::Aura { aura_id, .. } if aura(*aura_id).kind == AuraKind::Lane)
    }

    fn is_team_aura(&self) -> bool {
        matches!(self, Self::Aura { aura_id, .. } if aura(*aura_id).kind == AuraKind::Team)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardZone {
    DraftOffer(usize),
    Hand(usize),
    BoardUnit { lane: usize, stack_idx: usize },
    BoardLaneAura { lane: usize, aura_idx: usize },
    TeamAura(usize),
    AuraStack(usize),
    Dismissed,
}

#[derive(Component)]
struct TableCard {
    instance_id: CardInstanceId,
    kind: CardKind,
    zone: CardZone,
    mat: Handle<CardSurfaceMaterial>,
    shadow: Entity,
    shadow_mat: Handle<ShadowMaterial>,
    pos: Vec2,
    z: f32,
    scale: f32,
    rot_z: f32,
    tilt: Vec2,
    vel: Vec2,
    hover_energy: f32,
    dismiss_target: Vec2,
    dismiss_ttl: Option<f32>,
}

#[derive(Resource, Clone)]
struct TabletopMeshes {
    card: Handle<Mesh>,
    shadow: Handle<Mesh>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragDropPreview {
    DraftToHand(usize),
    DraftToLane { lane: usize, edge: StackEdge },
    DraftToAuraStack,
    DraftToTeamFlank,
    HandReorder(usize),
    LaneStack { lane: usize, edge: StackEdge },
    LaneSwap { from_lane: usize, to_lane: usize },
    InLaneReorder { lane: usize, to_edge: StackEdge },
    LaneAura(usize),
    TeamAura,
    ReturnToAuraStack,
}

#[derive(Debug, Clone)]
struct ActiveDrag {
    entity: Entity,
    instance_id: CardInstanceId,
    origin: CardZone,
    is_unit: bool,
    is_lane_aura: bool,
    is_team_aura: bool,
    press_pos: Vec2,
    grab_offset: Vec2,
    cursor: Vec2,
    moved_far: bool,
    preview: Option<DragDropPreview>,
}

#[derive(Resource)]
struct TabletopSession {
    state: OutworldState,
    defs: Vec<CardDef>,
    seed: u64,
    /// Persistent Entity per CardInstanceId so moving between Draft/Hand/Board/Stack animates smoothly.
    entities: HashMap<CardInstanceId, Entity>,
    /// Cached textures so identical card faces are never re-baked unnecessarily.
    unit_textures: HashMap<(String, Rarity, bool, Option<CardMark>, u64), Handle<Image>>,
    aura_textures: HashMap<(AuraId, Option<u32>), Handle<Image>>,
    hovered: Option<Entity>,
    inspected: Option<Entity>,
    drag: Option<ActiveDrag>,
    cursor_design: Vec2,
    toast: Option<(String, f32)>,
    dirty: bool,
}

impl TabletopSession {
    fn new(seed: u64) -> Self {
        let defs = starter_cards();
        let state = OutworldState::new_starter_draft(seed);
        Self {
            state,
            defs,
            seed,
            entities: HashMap::new(),
            unit_textures: HashMap::new(),
            aura_textures: HashMap::new(),
            hovered: None,
            inspected: None,
            drag: None,
            cursor_design: Vec2::new(DESIGN_W * 0.5, DESIGN_H * 0.5),
            toast: None,
            dirty: true,
        }
    }

    fn reset_draft(&mut self) {
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.state = OutworldState::new_starter_draft(self.seed);
        self.hovered = None;
        self.inspected = None;
        self.drag = None;
        self.toast = Some(("Fresh starter draft dealt".into(), 2.0));
        self.dirty = true;
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), 2.4));
    }

    fn def_named(&self, name: &str) -> Option<&CardDef> {
        self.defs.iter().find(|d| d.name == name)
    }

    fn compact_hand(&self) -> Vec<(usize, &CardInstance)> {
        let Some(exp) = self.state.expedition.as_ref() else {
            return Vec::new();
        };
        exp.hand
            .iter()
            .enumerate()
            .filter_map(|(slot, opt)| opt.as_ref().map(|c| (slot, c)))
            .collect()
    }

    fn is_drafting(&self) -> bool {
        self.state
            .expedition
            .as_ref()
            .is_some_and(|e| e.phase == ExpeditionPhase::StarterDraft && e.starter_draft.is_some())
    }
}

// ---------------------------------------------------------------------------
// Startup: 3D Camera, Walnut Desk, Recessed Sockets, Whisper HUD
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn setup_tabletop(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
    shots_cfg: Option<Res<TabletopShotsConfig>>,
) {
    let fonts = CardFonts {
        serif_regular: asset_server.load("fonts/PTSerif-Regular.ttf"),
        serif_bold: asset_server.load("fonts/PTSerif-Bold.ttf"),
        symbols: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    commands.insert_resource(fonts.clone());

    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: layout::fit_fov(Vec2::new(1600.0, 900.0)),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
        TabletopCamera,
    ));

    // Full-table dark walnut desk with warm overhead lamp and brass midline between the rows
    let desk_px_per_unit = PX_PER_UNIT * CAM_Z / (CAM_Z - DESK_Z);
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(40.0, 26.0))),
        MeshMaterial3d(desk_mats.add(DeskMaterial {
            params: Vec4::new(desk_px_per_unit, DESK_MIDLINE_Y, 0.0, 0.0),
        })),
        Transform::from_xyz(0.0, 0.0, DESK_Z),
    ));

    let socket_px = Vec2::new(LANE_W + 34.0, LANE_H + 34.0);
    let socket_depth = (CAM_Z - SOCKET_Z) / CAM_Z;
    let socket_mesh = meshes.add(Rectangle::new(
        socket_px.x / PX_PER_UNIT * socket_depth,
        socket_px.y / PX_PER_UNIT * socket_depth,
    ));

    // Player 5-lane sockets (always visible)
    for (lane, &lx) in LANE_XS.iter().enumerate() {
        let mat = socket_mats.add(SocketMaterial {
            params: Vec4::new(socket_px.x, socket_px.y, 0.0, 0.0),
        });
        let pos = to_world_at(Vec2::new(lx, YOU_LANE_Y), SOCKET_Z);
        commands.spawn((
            Mesh3d(socket_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z).with_scale(Vec3::splat(LANE_SCALE)),
            TabletopSocket {
                kind: SocketKind::YouLane(lane),
                mat,
            },
        ));
    }

    // Subtle opposing 5-lane sockets (hidden during Draft, revealed once drafted)
    for (lane, &lx) in LANE_XS.iter().enumerate() {
        let mat = socket_mats.add(SocketMaterial {
            params: Vec4::new(socket_px.x, socket_px.y, 0.0, 0.0),
        });
        let pos = to_world_at(Vec2::new(lx, ENEMY_SOCKET_Y), SOCKET_Z);
        commands.spawn((
            Mesh3d(socket_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z).with_scale(Vec3::splat(LANE_SCALE)),
            Visibility::Hidden,
            TabletopSocket {
                kind: SocketKind::EnemyLane(lane),
                mat,
            },
        ));
    }

    // Left Flank Team Aura socket
    {
        let mat = socket_mats.add(SocketMaterial {
            params: Vec4::new(socket_px.x, socket_px.y, 0.0, 0.0),
        });
        let pos = to_world_at(Vec2::new(TEAM_FLANK_X, TEAM_FLANK_Y), SOCKET_Z);
        commands.spawn((
            Mesh3d(socket_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z).with_scale(Vec3::splat(TEAM_FLANK_SCALE)),
            TabletopSocket {
                kind: SocketKind::TeamFlank,
                mat,
            },
        ));
    }

    // Right Flank Unplayed Aura Stack socket
    {
        let mat = socket_mats.add(SocketMaterial {
            params: Vec4::new(socket_px.x, socket_px.y, 0.0, 0.0),
        });
        let pos = to_world_at(Vec2::new(AURA_STACK_X, AURA_STACK_Y), SOCKET_Z);
        commands.spawn((
            Mesh3d(socket_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z).with_scale(Vec3::splat(AURA_STACK_SCALE)),
            TabletopSocket {
                kind: SocketKind::AuraStack,
                mat,
            },
        ));
    }

    let card_meshes = TabletopMeshes {
        card: meshes.add(Rectangle::new(CARD_W, CARD_H)),
        shadow: meshes.add(Rectangle::new(CARD_W * 1.30, CARD_H * 1.24)),
    };
    commands.insert_resource(card_meshes);

    let seed = shots_cfg.as_ref().map(|c| c.seed).unwrap_or(0xA2E4_0101);
    commands.insert_resource(TabletopSession::new(seed));

    if let Some(cfg) = shots_cfg {
        commands.insert_resource(TabletopShotsRunner::new(cfg.output_dir.clone()));
    }

    // Minimal whisper-quiet HUD (no panels, no filter bars, no clutter)
    build_whisper_hud(&mut commands, &fonts);
}

fn build_whisper_hud(commands: &mut Commands, fonts: &CardFonts) {
    // Top bar container (transparent, full 1920 design width)
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(DESIGN_W),
            height: Val::Px(DESIGN_H),
            ..default()
        })
        .with_children(|root| {
            // Top-left: Expedition HP & Tier Budget
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(28.0),
                    top: Val::Px(20.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(18.0),
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|bar| {
                bar.spawn((
                    Text::new("HP  20 / 20"),
                    fonts.font(&fonts.serif_bold, 17.0),
                    TextColor(CRIMSON),
                    TabletopHpText,
                ));
                bar.spawn((
                    Text::new("·"),
                    fonts.font(&fonts.serif_bold, 17.0),
                    TextColor(MUTED),
                ));
                bar.spawn((
                    Text::new("Board  0 / 3 Tier"),
                    fonts.font(&fonts.serif_bold, 17.0),
                    TextColor(BRASS),
                    TabletopBudgetText,
                ));
            });

            // Top-center: Quiet context prompt (Draft round or arrangement hint)
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(460.0),
                top: Val::Px(16.0),
                width: Val::Px(1000.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new("Choose a Unit  (1 / 4)"),
                    fonts.font(&fonts.serif_bold, 28.0),
                    TextColor(PARCHMENT),
                    TabletopPromptTitle,
                ));
                hdr.spawn((
                    Text::new("Hover to read & tilt · Drag your pick down into your hand"),
                    fonts.font(&fonts.serif_regular, 15.0),
                    TextColor(MUTED),
                    TabletopPromptSub,
                ));
            });

            // Top-right: Quiet Redraft button (lets Maks test opening draft anytime)
            root.spawn((
                Button,
                TabletopActionButton(TabletopButton::Redraft),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(28.0),
                    top: Val::Px(20.0),
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|btn| {
                btn.spawn((
                    Text::new("Redraft  (R)"),
                    fonts.font(&fonts.serif_bold, 15.0),
                    TextColor(BRASS),
                ));
            });

            // Subtle flank engraved captions (below sockets, never competing with cards)
            root.spawn((
                Text::new("TEAM AURAS"),
                fonts.font(&fonts.serif_bold, 12.0),
                TextColor(Color::srgba(0.84, 0.72, 0.46, 0.42)),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(TEAM_FLANK_X - 46.0),
                    top: Val::Px(TEAM_FLANK_Y - 152.0),
                    ..default()
                },
            ));
            root.spawn((
                Text::new("AURA STACK"),
                fonts.font(&fonts.serif_bold, 12.0),
                TextColor(Color::srgba(0.84, 0.72, 0.46, 0.42)),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(AURA_STACK_X - 46.0),
                    top: Val::Px(AURA_STACK_Y - 156.0),
                    ..default()
                },
            ));

            // Quiet bottom-left toast feedback (fades cleanly)
            root.spawn((
                Text::new(""),
                fonts.font(&fonts.serif_bold, 15.0),
                TextColor(BRASS),
                TabletopToastText,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(28.0),
                    bottom: Val::Px(20.0),
                    ..default()
                },
            ));

            // Tiny corner FPS counter
            root.spawn((
                Text::new("-- FPS"),
                fonts.font(&fonts.serif_bold, 11.0),
                TextColor(Color::srgba(0.86, 0.81, 0.72, 0.35)),
                TabletopFpsText,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(14.0),
                    bottom: Val::Px(10.0),
                    ..default()
                },
            ));
        });
}

// ---------------------------------------------------------------------------
// Stage Fitting & Cursor Mapping
// ---------------------------------------------------------------------------

fn fit_tabletop_stage(
    windows: Query<&Window>,
    mut cameras: Query<&mut Projection, With<TabletopCamera>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let win = Vec2::new(window.width(), window.height());
    let scale = layout::fit_scale(win);
    if (ui_scale.0 - scale).abs() > 1e-4 {
        ui_scale.0 = scale;
    }
    if let Ok(mut proj) = cameras.single_mut()
        && let Projection::Perspective(ref mut persp) = *proj
    {
        let fov = layout::fit_fov(win);
        if (persp.fov - fov).abs() > 1e-4 {
            persp.fov = fov;
        }
    }
}

fn cursor_to_design(window: &Window) -> Option<Vec2> {
    let cursor = window.cursor_position()?;
    let win = Vec2::new(window.width(), window.height());
    let k = layout::fit_scale(win);
    let offset = (win - Vec2::new(DESIGN_W, DESIGN_H) * k) * 0.5;
    Some((cursor - offset) / k)
}

// ---------------------------------------------------------------------------
// Entity Reconciliation (Persistent 3D Card Entities — Zero Rebuild Jank)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn reconcile_tabletop_cards(
    mut commands: Commands,
    mut session: ResMut<TabletopSession>,
    art: Res<CardArtEngine>,
    card_meshes: Res<TabletopMeshes>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut cards: Query<&mut TableCard>,
) {
    if !session.dirty {
        return;
    }
    session.dirty = false;

    let Some(exp) = session.state.expedition.clone() else {
        return;
    };

    // Collect every active card and its target CardZone + spawn origin hint
    struct DesiredCard {
        id: CardInstanceId,
        kind: CardKind,
        zone: CardZone,
        spawn_pos: Vec2,
        spawn_scale: f32,
        is_dual: bool,
        is_true: bool,
    }

    let mut desired: Vec<DesiredCard> = Vec::new();

    if let Some(draft) = &exp.starter_draft {
        for (i, offer) in draft.offers.iter().enumerate().take(3) {
            let sx = DRAFT_XS[i];
            match offer {
                DraftOffer::Unit(c) => {
                    let is_dual = session
                        .def_named(&c.card_id)
                        .is_some_and(CardDef::is_combined);
                    desired.push(DesiredCard {
                        id: c.id,
                        kind: CardKind::Unit {
                            card_id: c.card_id.clone(),
                            rarity: c.rarity,
                            is_true: c.is_true,
                            mark: c.mark,
                        },
                        zone: CardZone::DraftOffer(i),
                        spawn_pos: Vec2::new(sx - 240.0, DRAFT_Y - 180.0),
                        spawn_scale: 0.72,
                        is_dual,
                        is_true: c.is_true,
                    });
                }
                DraftOffer::Aura(a) => {
                    desired.push(DesiredCard {
                        id: a.id,
                        kind: CardKind::Aura {
                            aura_id: a.aura,
                            charges: a.charges,
                        },
                        zone: CardZone::DraftOffer(i),
                        spawn_pos: Vec2::new(sx - 240.0, DRAFT_Y - 180.0),
                        spawn_scale: 0.72,
                        is_dual: false,
                        is_true: false,
                    });
                }
            }
        }
    }

    // Compact Hand (ordered visual slots 0..N)
    let mut visual_hand_idx = 0usize;
    for card in exp.hand.iter().flatten() {
        let is_dual = session
            .def_named(&card.card_id)
            .is_some_and(CardDef::is_combined);
        desired.push(DesiredCard {
            id: card.id,
            kind: CardKind::Unit {
                card_id: card.card_id.clone(),
                rarity: card.rarity,
                is_true: card.is_true,
                mark: card.mark,
            },
            zone: CardZone::Hand(visual_hand_idx),
            spawn_pos: Vec2::new(HAND_CENTER_X, DESIGN_H + 140.0),
            spawn_scale: HAND_SCALE,
            is_dual,
            is_true: card.is_true,
        });
        visual_hand_idx += 1;
    }

    // 5-Lane Player Board Units (bottom -> top)
    for (lane, stack) in exp.board.iter().enumerate() {
        for (stack_idx, card) in stack.iter().enumerate() {
            let is_dual = session
                .def_named(&card.card_id)
                .is_some_and(CardDef::is_combined);
            desired.push(DesiredCard {
                id: card.id,
                kind: CardKind::Unit {
                    card_id: card.card_id.clone(),
                    rarity: card.rarity,
                    is_true: card.is_true,
                    mark: card.mark,
                },
                zone: CardZone::BoardUnit { lane, stack_idx },
                spawn_pos: Vec2::new(LANE_XS[lane], YOU_LANE_Y),
                spawn_scale: LANE_SCALE,
                is_dual,
                is_true: card.is_true,
            });
        }
    }

    // Armed Lane & Team Auras (all real 3D bottom-titled Aura cards!)
    let mut lane_aura_counts = [0usize; LANES];
    let mut team_aura_idx = 0usize;
    for armed in &exp.armed_auras {
        match armed.placement {
            AuraPlacement::Lane(lane) if lane < LANES => {
                let aura_idx = lane_aura_counts[lane];
                lane_aura_counts[lane] += 1;
                desired.push(DesiredCard {
                    id: armed.aura.id,
                    kind: CardKind::Aura {
                        aura_id: armed.aura.aura,
                        charges: armed.aura.charges,
                    },
                    zone: CardZone::BoardLaneAura { lane, aura_idx },
                    spawn_pos: Vec2::new(LANE_XS[lane], YOU_LANE_Y + 40.0),
                    spawn_scale: LANE_SCALE,
                    is_dual: false,
                    is_true: false,
                });
            }
            AuraPlacement::Team => {
                let idx = team_aura_idx;
                team_aura_idx += 1;
                desired.push(DesiredCard {
                    id: armed.aura.id,
                    kind: CardKind::Aura {
                        aura_id: armed.aura.aura,
                        charges: armed.aura.charges,
                    },
                    zone: CardZone::TeamAura(idx),
                    spawn_pos: Vec2::new(TEAM_FLANK_X, TEAM_FLANK_Y),
                    spawn_scale: TEAM_FLANK_SCALE,
                    is_dual: false,
                    is_true: false,
                });
            }
            _ => {}
        }
    }

    // Unplayed Aura Stack on Right Flank
    for (idx, aura_card) in exp.aura_belt.iter().enumerate() {
        desired.push(DesiredCard {
            id: aura_card.id,
            kind: CardKind::Aura {
                aura_id: aura_card.aura,
                charges: aura_card.charges,
            },
            zone: CardZone::AuraStack(idx),
            spawn_pos: Vec2::new(AURA_STACK_X + 180.0, AURA_STACK_Y),
            spawn_scale: AURA_STACK_SCALE,
            is_dual: false,
            is_true: false,
        });
    }

    let live_ids: HashSet<CardInstanceId> = desired.iter().map(|d| d.id).collect();

    // Sweep away any cards no longer in state (e.g. unchosen draft offers) smoothly!
    let stale_ids: Vec<CardInstanceId> = session
        .entities
        .keys()
        .copied()
        .filter(|id| !live_ids.contains(id))
        .collect();
    for id in stale_ids {
        if let Some(ent) = session.entities.remove(&id)
            && let Ok(mut tc) = cards.get_mut(ent)
        {
            tc.zone = CardZone::Dismissed;
            tc.dismiss_target = Vec2::new(DESIGN_W + 260.0, tc.pos.y - 110.0);
            tc.dismiss_ttl = Some(0.36);
            if session.hovered == Some(ent) {
                session.hovered = None;
            }
            if session.inspected == Some(ent) {
                session.inspected = None;
            }
        }
    }

    // Update existing entities in place or spawn newly introduced cards
    for d in desired {
        if let Some(&ent) = session.entities.get(&d.id)
            && let Ok(mut tc) = cards.get_mut(ent)
        {
            tc.zone = d.zone;
            tc.kind = d.kind;
            tc.dismiss_ttl = None;
            continue;
        }

        // Resolve or bake card face texture
        let tex = match &d.kind {
            CardKind::Unit {
                card_id,
                rarity,
                is_true,
                mark,
            } => {
                let key = (card_id.clone(), *rarity, *is_true, *mark, 0u64);
                if let Some(existing) = session.unit_textures.get(&key) {
                    existing.clone()
                } else if let Some(def) = session.def_named(card_id).cloned() {
                    let inst = CardInstance {
                        id: d.id,
                        card_id: card_id.clone(),
                        rarity: *rarity,
                        mark: *mark,
                        fights_survived: if *is_true { 3 } else { 0 },
                        is_true: *is_true,
                        print_seed: 0,
                    };
                    let face = art.spawn_face_for_instance(&mut images, &def, &inst);
                    session.unit_textures.insert(key, face.image.clone());
                    face.image
                } else {
                    continue;
                }
            }
            CardKind::Aura { aura_id, charges } => {
                let key = (*aura_id, *charges);
                if let Some(existing) = session.aura_textures.get(&key) {
                    existing.clone()
                } else {
                    let tex = art.spawn_aura_face(&mut images, aura(*aura_id), *charges);
                    session.aura_textures.insert(key, tex.clone());
                    tex
                }
            }
        };

        let shadow_mat = shadow_mats.add(ShadowMaterial {
            params: Vec4::new(0.18, 0.42, 0.0, 0.0),
        });
        let sw = to_world_at(d.spawn_pos, SHADOW_Z);
        let shadow_ent = commands
            .spawn((
                Mesh3d(card_meshes.shadow.clone()),
                MeshMaterial3d(shadow_mat.clone()),
                Transform::from_xyz(sw.x, sw.y, SHADOW_Z).with_scale(Vec3::splat(d.spawn_scale)),
                TabletopCardShadow,
            ))
            .id();

        let mat = surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, if d.is_dual { 1.0 } else { 0.0 }),
            fx: Vec4::new(0.0, if d.is_true { 1.0 } else { 0.0 }, 0.0, 0.0),
            face_texture: tex,
        });
        let cw = to_world_at(d.spawn_pos, REST_Z);
        let ent = commands
            .spawn((
                Mesh3d(card_meshes.card.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(cw.x, cw.y, REST_Z).with_scale(Vec3::splat(d.spawn_scale)),
                TableCard {
                    instance_id: d.id,
                    kind: d.kind,
                    zone: d.zone,
                    mat,
                    shadow: shadow_ent,
                    shadow_mat,
                    pos: d.spawn_pos,
                    z: REST_Z,
                    scale: d.spawn_scale,
                    rot_z: 0.0,
                    tilt: Vec2::ZERO,
                    vel: Vec2::ZERO,
                    hover_energy: 0.0,
                    dismiss_target: Vec2::ZERO,
                    dismiss_ttl: None,
                },
            ))
            .id();
        session.entities.insert(d.id, ent);
    }
}

// ---------------------------------------------------------------------------
// Input: Hover, Click-to-Inspect 3D Tilt, Fluid Drag & Live Drop Preview
// ---------------------------------------------------------------------------

fn handle_tabletop_buttons(
    mut session: ResMut<TabletopSession>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&Interaction, &TabletopActionButton), Changed<Interaction>>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        session.reset_draft();
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && session.inspected.is_some() {
        session.inspected = None;
        return;
    }
    for (interaction, btn) in &buttons {
        if *interaction == Interaction::Pressed {
            match btn.0 {
                TabletopButton::Redraft => session.reset_draft(),
            }
        }
    }
}

/// Tests whether a design-space cursor point lies inside a rotated card's bounds.
fn point_in_card(cursor: Vec2, card: &TableCard) -> bool {
    let d = cursor - card.pos;
    let c = card.rot_z.cos();
    let s = card.rot_z.sin();
    // Inverse 2D rotation (note Bevy +rot_z rotates CCW in Y-up = CW in design Y-down)
    let local = Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c);
    let hw = LANE_W * card.scale * 0.5;
    let hh = LANE_H * card.scale * 0.5;
    local.x.abs() <= hw && local.y.abs() <= hh
}

/// Computes the visual insertion index `0..=remaining_count` for a card dragged over the fanned hand.
fn compute_hand_insert_index(cursor_x: f32, remaining_count: usize) -> usize {
    if remaining_count == 0 {
        return 0;
    }
    let pitch = if remaining_count > 1 {
        HAND_MAX_PITCH.min(HAND_SPAN / remaining_count as f32)
    } else {
        HAND_MAX_PITCH
    };
    let start_x = HAND_CENTER_X - (remaining_count as f32) * 0.5 * pitch;
    let raw = ((cursor_x - start_x) / pitch).round();
    raw.clamp(0.0, remaining_count as f32) as usize
}

fn nearest_lane_at(cursor: Vec2) -> Option<usize> {
    if cursor.y < 360.0 || cursor.y > 815.0 {
        return None;
    }
    let mut best = None;
    let mut best_dx = 128.0_f32;
    for (lane, &lx) in LANE_XS.iter().enumerate() {
        let dx = (cursor.x - lx).abs();
        if dx < best_dx {
            best_dx = dx;
            best = Some(lane);
        }
    }
    best
}

fn compute_drag_preview(session: &TabletopSession, drag: &ActiveDrag) -> Option<DragDropPreview> {
    let exp = session.state.expedition.as_ref()?;
    let cursor = drag.cursor;

    // 1. Dragging a Starter Draft offer downward
    if matches!(drag.origin, CardZone::DraftOffer(_)) {
        if cursor.y < 435.0 {
            return None;
        }
        if drag.is_unit {
            if let Some(lane) = nearest_lane_at(cursor)
                && cursor.y < 780.0
            {
                let edge = if cursor.y < YOU_LANE_Y - 10.0 {
                    StackEdge::Below
                } else {
                    StackEdge::Above
                };
                return Some(DragDropPreview::DraftToLane { lane, edge });
            }
            let hand_len = session.compact_hand().len();
            let idx = compute_hand_insert_index(cursor.x, hand_len);
            return Some(DragDropPreview::DraftToHand(idx));
        } else {
            // Drafted Aura: drop on lane (if lane aura), Team Flank (if team aura), or Aura Stack!
            if drag.is_lane_aura
                && let Some(lane) = nearest_lane_at(cursor)
                && cursor.y < 780.0
            {
                return Some(DragDropPreview::DraftToLane {
                    lane,
                    edge: StackEdge::Below,
                });
            }
            if drag.is_team_aura && cursor.x < 350.0 {
                return Some(DragDropPreview::DraftToTeamFlank);
            }
            return Some(DragDropPreview::DraftToAuraStack);
        }
    }

    // 2. Dragging a Unit (from Hand or Board)
    if drag.is_unit {
        // Over Hand zone (bottom band)
        if cursor.y >= 785.0 {
            let total_hand = session.compact_hand().len();
            let remaining = if matches!(drag.origin, CardZone::Hand(_)) {
                total_hand.saturating_sub(1)
            } else {
                total_hand
            };
            let idx = compute_hand_insert_index(cursor.x, remaining);
            return Some(DragDropPreview::HandReorder(idx));
        }

        // Over 5-Lane Board
        if let Some(to_lane) = nearest_lane_at(cursor) {
            match drag.origin {
                CardZone::BoardUnit {
                    lane: from_lane,
                    stack_idx,
                } => {
                    if from_lane == to_lane {
                        if exp.board[from_lane].len() > 1 {
                            let is_front = stack_idx + 1 == exp.board[from_lane].len();
                            if is_front && cursor.y < YOU_LANE_Y - 40.0 {
                                return Some(DragDropPreview::InLaneReorder {
                                    lane: from_lane,
                                    to_edge: StackEdge::Below,
                                });
                            } else if !is_front && cursor.y > YOU_LANE_Y + 25.0 {
                                return Some(DragDropPreview::InLaneReorder {
                                    lane: from_lane,
                                    to_edge: StackEdge::Above,
                                });
                            }
                        }
                        return None;
                    }
                    let target_len = exp.board[to_lane].len();
                    let source_len = exp.board[from_lane].len();
                    // Live lane-swap when dragging a single-lane card cleanly across the center of another single-card lane
                    if target_len == 1
                        && source_len == 1
                        && (cursor.y - YOU_LANE_Y).abs() <= 52.0
                    {
                        return Some(DragDropPreview::LaneSwap { from_lane, to_lane });
                    }
                    let edge = if target_len > 0 && cursor.y < YOU_LANE_Y - 14.0 {
                        StackEdge::Below
                    } else {
                        StackEdge::Above
                    };
                    return Some(DragDropPreview::LaneStack {
                        lane: to_lane,
                        edge,
                    });
                }
                CardZone::Hand(_) => {
                    let target_len = exp.board[to_lane].len();
                    let edge = if target_len > 0 && cursor.y < YOU_LANE_Y - 14.0 {
                        StackEdge::Below
                    } else {
                        StackEdge::Above
                    };
                    return Some(DragDropPreview::LaneStack {
                        lane: to_lane,
                        edge,
                    });
                }
                _ => {}
            }
        }
        return None;
    }

    // 3. Dragging an Aura card (from AuraStack, BoardLaneAura, or TeamAura)
    if cursor.x >= 1575.0 && cursor.y >= 400.0 {
        return Some(DragDropPreview::ReturnToAuraStack);
    }
    if drag.is_lane_aura {
        if let Some(lane) = nearest_lane_at(cursor) {
            return Some(DragDropPreview::LaneAura(lane));
        }
    } else if drag.is_team_aura && cursor.x <= 1560.0 && cursor.y >= 340.0 && cursor.y <= 820.0 {
        return Some(DragDropPreview::TeamAura);
    }
    None
}

fn handle_tabletop_input(
    windows: Query<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut session: ResMut<TabletopSession>,
    cards: Query<(Entity, &TableCard)>,
    ui_buttons: Query<&Interaction, With<TabletopActionButton>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = cursor_to_design(window) else {
        return;
    };
    session.cursor_design = cursor;

    // Ignore clicks over HUD buttons
    if ui_buttons
        .iter()
        .any(|i| *i == Interaction::Hovered || *i == Interaction::Pressed)
    {
        session.hovered = None;
        return;
    }

    // If inspecting a zoomed 3D card, click anywhere dismisses it cleanly
    if session.inspected.is_some() {
        if mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right) {
            session.inspected = None;
        }
        return;
    }

    // Active drag update
    if let Some(mut drag) = session.drag.clone() {
        drag.cursor = cursor;
        if cursor.distance(drag.press_pos) >= DRAG_THRESHOLD_PX {
            drag.moved_far = true;
        }
        if drag.moved_far {
            drag.preview = compute_drag_preview(&session, &drag);
        }

        if mouse.just_released(MouseButton::Left) {
            session.drag = None;
            if !drag.moved_far {
                // Crisp quick tap -> smooth 3D center zoom-inspect with cursor tilt!
                session.inspected = Some(drag.entity);
                return;
            }
            if let Some(preview) = drag.preview {
                commit_drag_drop(&mut session, &drag, preview);
            }
        } else {
            session.drag = Some(drag);
        }
        return;
    }

    // Hover picking: choose topmost (highest Z) 3D card under cursor
    let mut best_hit: Option<(Entity, f32)> = None;
    for (ent, card) in &cards {
        if card.zone == CardZone::Dismissed {
            continue;
        }
        if point_in_card(cursor, card) {
            // Slight bias to keep currently hovered card sticky to prevent edge jitter
            let sticky = if session.hovered == Some(ent) { 0.12 } else { 0.0 };
            let score = card.z + sticky;
            if best_hit.is_none_or(|(_, best_z)| score > best_z) {
                best_hit = Some((ent, score));
            }
        }
    }
    session.hovered = best_hit.map(|(e, _)| e);

    // Right-click quick return from board to hand / aura stack
    if mouse.just_pressed(MouseButton::Right)
        && let Some(ent) = session.hovered
        && let Ok((_, card)) = cards.get(ent)
    {
        match card.zone {
            CardZone::BoardUnit { lane, stack_idx } => {
                if session.state.return_board_card_to_hand(lane, stack_idx).is_ok() {
                    session.dirty = true;
                }
            }
            CardZone::BoardLaneAura { .. } | CardZone::TeamAura(_) => {
                if let Some(armed_idx) = find_armed_aura_idx(&session, card.instance_id)
                    && session.state.unarm_belt_aura(armed_idx).is_ok()
                {
                    session.dirty = true;
                }
            }
            _ => {}
        }
        return;
    }

    // Left-click press: begin potential drag or tap-inspect
    if mouse.just_pressed(MouseButton::Left)
        && let Some(ent) = session.hovered
        && let Ok((_, card)) = cards.get(ent)
    {
        session.drag = Some(ActiveDrag {
            entity: ent,
            instance_id: card.instance_id,
            origin: card.zone,
            is_unit: card.kind.is_unit(),
            is_lane_aura: card.kind.is_lane_aura(),
            is_team_aura: card.kind.is_team_aura(),
            press_pos: cursor,
            grab_offset: card.pos - cursor,
            cursor,
            moved_far: false,
            preview: None,
        });
    }
}

fn find_hand_slot(session: &TabletopSession, id: CardInstanceId) -> Option<usize> {
    let exp = session.state.expedition.as_ref()?;
    exp.hand
        .iter()
        .position(|s| s.as_ref().is_some_and(|c| c.id == id))
}

fn find_belt_aura_idx(session: &TabletopSession, id: CardInstanceId) -> Option<usize> {
    let exp = session.state.expedition.as_ref()?;
    exp.aura_belt.iter().position(|a| a.id == id)
}

fn find_armed_aura_idx(session: &TabletopSession, id: CardInstanceId) -> Option<usize> {
    let exp = session.state.expedition.as_ref()?;
    exp.armed_auras.iter().position(|a| a.aura.id == id)
}

fn commit_drag_drop(session: &mut TabletopSession, drag: &ActiveDrag, preview: DragDropPreview) {
    let defs = session.defs.clone();
    match (drag.origin, preview) {
        (CardZone::DraftOffer(offer_idx), DragDropPreview::DraftToHand(target_pos)) => {
            match session.state.pick_starter_draft(offer_idx, None, &defs) {
                Ok(DraftOffer::Unit(card)) => {
                    let _ = session.state.reorder_hand_card(card.id, target_pos);
                    session.dirty = true;
                }
                Ok(_) => session.dirty = true,
                Err(e) => session.set_toast(format!("{e}")),
            }
        }
        (CardZone::DraftOffer(offer_idx), DragDropPreview::DraftToLane { lane, edge }) => {
            match session
                .state
                .pick_starter_draft(offer_idx, Some((lane, edge)), &defs)
            {
                Ok(_) => session.dirty = true,
                Err(e) => session.set_toast(format!("{e}")),
            }
        }
        (CardZone::DraftOffer(offer_idx), DragDropPreview::DraftToAuraStack) => {
            match session.state.pick_starter_draft(offer_idx, None, &defs) {
                Ok(_) => session.dirty = true,
                Err(e) => session.set_toast(format!("{e}")),
            }
        }
        (CardZone::DraftOffer(offer_idx), DragDropPreview::DraftToTeamFlank) => {
            match session
                .state
                .pick_starter_draft(offer_idx, Some((0, StackEdge::Above)), &defs)
            {
                Ok(_) => session.dirty = true,
                Err(e) => session.set_toast(format!("{e}")),
            }
        }
        (CardZone::Hand(_), DragDropPreview::HandReorder(target_pos)) => {
            if session
                .state
                .reorder_hand_card(drag.instance_id, target_pos)
                .is_ok()
            {
                session.dirty = true;
            }
        }
        (CardZone::Hand(_), DragDropPreview::LaneStack { lane, edge }) => {
            if let Some(slot) = find_hand_slot(session, drag.instance_id) {
                match session.state.place_from_hand(slot, lane, edge, &defs) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
        }
        (
            CardZone::BoardUnit { lane, stack_idx },
            DragDropPreview::HandReorder(target_pos),
        ) => {
            if session
                .state
                .return_board_card_at(lane, stack_idx, target_pos)
                .is_ok()
            {
                session.dirty = true;
            }
        }
        (CardZone::BoardUnit { .. }, DragDropPreview::LaneSwap { from_lane, to_lane }) => {
            if session.state.swap_board_lanes(from_lane, to_lane).is_ok() {
                session.dirty = true;
            }
        }
        (
            CardZone::BoardUnit { lane: from_lane, stack_idx },
            DragDropPreview::LaneStack { lane: to_lane, edge },
        ) => {
            if session
                .state
                .move_board_card(from_lane, stack_idx, to_lane, edge)
                .is_ok()
            {
                session.dirty = true;
            }
        }
        (
            CardZone::BoardUnit { lane, stack_idx },
            DragDropPreview::InLaneReorder { lane: target_lane, to_edge },
        ) if lane == target_lane => {
            if session
                .state
                .move_board_card(lane, stack_idx, lane, to_edge)
                .is_ok()
            {
                session.dirty = true;
            }
        }
        (CardZone::AuraStack(_), DragDropPreview::LaneAura(lane)) => {
            if let Some(belt_idx) = find_belt_aura_idx(session, drag.instance_id) {
                match session.state.arm_belt_aura(belt_idx, Some(lane)) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
        }
        (CardZone::AuraStack(_), DragDropPreview::TeamAura) => {
            if let Some(belt_idx) = find_belt_aura_idx(session, drag.instance_id) {
                match session.state.arm_belt_aura(belt_idx, None) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
        }
        (CardZone::BoardLaneAura { .. }, DragDropPreview::LaneAura(lane)) => {
            if let Some(armed_idx) = find_armed_aura_idx(session, drag.instance_id)
                && session.state.move_armed_aura(armed_idx, lane).is_ok()
            {
                session.dirty = true;
            }
        }
        (
            CardZone::BoardLaneAura { .. } | CardZone::TeamAura(_),
            DragDropPreview::ReturnToAuraStack,
        ) => {
            if let Some(armed_idx) = find_armed_aura_idx(session, drag.instance_id) {
                match session.state.unarm_belt_aura(armed_idx) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// 3D Spring Physics, Fanned Hand, Stack Peeling & Live Reorder Displacement
// ---------------------------------------------------------------------------

fn fanned_hand_pose(slot: usize, count: usize) -> (Vec2, f32) {
    if count == 0 {
        return (Vec2::new(HAND_CENTER_X, HAND_BASE_Y), 0.0);
    }
    let pitch = if count > 1 {
        HAND_MAX_PITCH.min(HAND_SPAN / (count as f32 - 1.0))
    } else {
        HAND_MAX_PITCH
    };
    let offset = slot as f32 - (count as f32 - 1.0) * 0.5;
    let x = HAND_CENTER_X + offset * pitch;
    let y = HAND_BASE_Y + offset * offset * 7.5;
    let angle = (-offset * 0.055).clamp(-0.24, 0.24);
    (Vec2::new(x, y), angle)
}

#[allow(clippy::too_many_arguments)]
fn animate_tabletop_cards(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<TabletopSession>,
    mut cards: Query<(Entity, &mut TableCard, &mut Transform), Without<TabletopCardShadow>>,
    mut shadows: Query<&mut Transform, With<TabletopCardShadow>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut sockets: Query<(&TabletopSocket, &mut Visibility)>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
) {
    let dt = time.delta_secs().min(0.05);
    let smooth_pos = 1.0 - (-18.0 * dt).exp();
    let smooth_tilt = 1.0 - (-15.0 * dt).exp();

    let Some(exp) = session.state.expedition.as_ref() else {
        return;
    };

    let hand_count = session.compact_hand().len();
    let aura_stack_len = exp.aura_belt.len();
    let team_aura_len = exp
        .armed_auras
        .iter()
        .filter(|a| a.placement == AuraPlacement::Team)
        .count();
    let mut lane_unit_counts = [0usize; LANES];
    for lane in 0..LANES {
        lane_unit_counts[lane] = exp.board[lane].len();
    }
    let mut lane_aura_counts = [0usize; LANES];
    for armed in &exp.armed_auras {
        if let AuraPlacement::Lane(l) = armed.placement
            && l < LANES
        {
            lane_aura_counts[l] += 1;
        }
    }

    // Determine which zone/stack is currently hovered so the whole stack peels cleanly!
    let hovered_zone = session
        .hovered
        .and_then(|e| cards.get(e).ok().map(|(_, c, _)| c.zone));
    let hovered_hand_idx = match hovered_zone {
        Some(CardZone::Hand(i)) if session.drag.is_none() => Some(i),
        _ => None,
    };
    let hovered_lane_stack = match hovered_zone {
        Some(CardZone::BoardUnit { lane, .. } | CardZone::BoardLaneAura { lane, .. })
            if session.drag.is_none() =>
        {
            Some(lane)
        }
        _ => None,
    };
    let hovered_aura_stack =
        matches!(hovered_zone, Some(CardZone::AuraStack(_))) && session.drag.is_none();
    let hovered_team_stack =
        matches!(hovered_zone, Some(CardZone::TeamAura(_))) && session.drag.is_none();

    let active_drag = session.drag.clone();
    let active_preview = active_drag
        .as_ref()
        .filter(|d| d.moved_far)
        .and_then(|d| d.preview);
    let dragging_ent = active_drag
        .as_ref()
        .filter(|d| d.moved_far)
        .map(|d| d.entity);

    // Update socket visibility & brass drag-target glows
    let is_drafting = session.is_drafting();
    for (sock, mut vis) in &mut sockets {
        let mut glow = 0.0_f32;
        match sock.kind {
            SocketKind::EnemyLane(_) => {
                *vis = if is_drafting {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
            }
            SocketKind::YouLane(lane) => {
                *vis = Visibility::Inherited;
                match active_preview {
                    Some(
                        DragDropPreview::DraftToLane { lane: l, .. }
                        | DragDropPreview::LaneStack { lane: l, .. }
                        | DragDropPreview::LaneAura(l)
                        | DragDropPreview::InLaneReorder { lane: l, .. },
                    ) if l == lane => glow = 1.0,
                    Some(DragDropPreview::LaneSwap { to_lane, .. }) if to_lane == lane => {
                        glow = 1.0
                    }
                    _ => {}
                }
            }
            SocketKind::TeamFlank => {
                *vis = Visibility::Inherited;
                if matches!(
                    active_preview,
                    Some(DragDropPreview::TeamAura | DragDropPreview::DraftToTeamFlank)
                ) {
                    glow = 1.0;
                } else if active_drag
                    .as_ref()
                    .is_some_and(|d| d.moved_far && d.is_team_aura)
                {
                    glow = 0.45;
                }
            }
            SocketKind::AuraStack => {
                *vis = Visibility::Inherited;
                if matches!(
                    active_preview,
                    Some(DragDropPreview::ReturnToAuraStack | DragDropPreview::DraftToAuraStack)
                ) {
                    glow = 1.0;
                }
            }
        }
        if let Some(mat) = socket_mats.get_mut(&sock.mat) {
            mat.params.z += (glow - mat.params.z) * smooth_pos;
        }
    }

    // Collect dismissed entities ready to despawn
    let mut to_despawn: Vec<(Entity, Entity)> = Vec::new();
    let cursor = session.cursor_design;

    for (ent, mut card, mut tf) in &mut cards {
        // 1. Dismissed cards sweep cleanly off-screen before despawn
        if card.zone == CardZone::Dismissed
            && let Some(prev_ttl) = card.dismiss_ttl
        {
            let next_ttl = prev_ttl - dt;
            card.dismiss_ttl = Some(next_ttl);
            let target_pos = card.dismiss_target;
            let step = 1.0 - (-12.0 * dt).exp();
            card.pos = card.pos.lerp(target_pos, step);
            card.scale += (0.55 - card.scale) * step;
            card.rot_z += (-0.35 - card.rot_z) * step;
            card.z += (REST_Z - 0.15 - card.z) * step;
            apply_card_and_shadow_tf(
                &card,
                &mut tf,
                &mut shadows,
                &mut surface_mats,
                &mut shadow_mats,
            );
            if next_ttl <= 0.0 {
                to_despawn.push((ent, card.shadow));
            }
            continue;
        }

        let is_inspected = session.inspected == Some(ent);
        let is_dragging = dragging_ent == Some(ent);
        let is_hovered = session.hovered == Some(ent) && dragging_ent.is_none() && !is_inspected;

        let (mut target_pos, mut target_z, mut target_scale, target_rot) = if is_inspected {
            (
                Vec2::new(DESIGN_W * 0.5, DESIGN_H * 0.48),
                INSPECT_Z,
                INSPECT_SCALE,
                0.0,
            )
        } else if is_dragging {
            let drag = active_drag.as_ref().unwrap();
            let pos = drag.cursor + drag.grab_offset * 0.25;
            (pos, DRAG_Z, 0.96, 0.0)
        } else {
            compute_rest_pose(
                card.zone,
                hand_count,
                &lane_unit_counts,
                &lane_aura_counts,
                aura_stack_len,
                team_aura_len,
                hovered_hand_idx,
                hovered_lane_stack,
                hovered_aura_stack,
                hovered_team_stack,
                is_hovered,
                active_drag.as_ref(),
                active_preview,
            )
        };

        // Draft card hover: lift & enlarge *the actual 3D mesh*
        if is_hovered && matches!(card.zone, CardZone::DraftOffer(_)) {
            target_pos.y -= 16.0;
            target_z = HOVER_Z;
            target_scale = DRAFT_HOVER_SCALE;
        }

        // Smooth spring integration
        let prev_pos = card.pos;
        let pos_rate = if is_dragging {
            1.0 - (-28.0 * dt).exp()
        } else {
            smooth_pos
        };
        card.pos = card.pos.lerp(target_pos, pos_rate);
        card.z += (target_z - card.z) * pos_rate;
        card.scale += (target_scale - card.scale) * pos_rate;
        card.rot_z += (target_rot - card.rot_z) * pos_rate;

        // Velocity & cursor-driven 3D tilt (physical cardboard weight + studio key sheen!)
        let inst_vel = if dt > 1e-4 {
            (card.pos - prev_pos) / dt
        } else {
            Vec2::ZERO
        };
        card.vel = card.vel.lerp(inst_vel, smooth_tilt);

        let desired_tilt = if is_dragging {
            // Velocity-coupled banking when carrying a card across the table
            Vec2::new(
                (card.vel.x / 950.0).clamp(-1.0, 1.0),
                (card.vel.y / 950.0).clamp(-1.0, 1.0),
            )
        } else if is_inspected || is_hovered {
            // Tactile cursor-relative tilt on hover & center inspect zoom!
            let hw = (LANE_W * card.scale * 0.5).max(1.0);
            let hh = (LANE_H * card.scale * 0.5).max(1.0);
            let rel = Vec2::new(
                ((cursor.x - card.pos.x) / hw).clamp(-1.0, 1.0),
                ((cursor.y - card.pos.y) / hh).clamp(-1.0, 1.0),
            );
            let strength = if is_inspected { 0.85 } else { 0.65 };
            rel * strength
        } else {
            Vec2::ZERO
        };
        card.tilt = card.tilt.lerp(desired_tilt, smooth_tilt);

        // Subtle drag sway rotation
        if is_dragging {
            let sway = (-card.vel.x / 2400.0).clamp(-0.18, 0.18);
            card.rot_z += (sway - card.rot_z) * smooth_tilt;
        }

        let desired_energy = if is_hovered || is_dragging || is_inspected {
            1.0
        } else {
            0.0
        };
        card.hover_energy += (desired_energy - card.hover_energy) * smooth_tilt;

        apply_card_and_shadow_tf(
            &card,
            &mut tf,
            &mut shadows,
            &mut surface_mats,
            &mut shadow_mats,
        );
    }

    for (ent, shadow) in to_despawn {
        commands.entity(shadow).despawn();
        commands.entity(ent).despawn();
    }

    // Tick toast fade
    if let Some((_, ttl)) = session.toast.as_mut() {
        *ttl -= dt;
        if *ttl <= 0.0 {
            session.toast = None;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_rest_pose(
    zone: CardZone,
    hand_count: usize,
    lane_unit_counts: &[usize; LANES],
    lane_aura_counts: &[usize; LANES],
    aura_stack_len: usize,
    team_aura_len: usize,
    hovered_hand_idx: Option<usize>,
    hovered_lane_stack: Option<usize>,
    hovered_aura_stack: bool,
    hovered_team_stack: bool,
    is_hovered: bool,
    active_drag: Option<&ActiveDrag>,
    active_preview: Option<DragDropPreview>,
) -> (Vec2, f32, f32, f32) {
    match zone {
        CardZone::DraftOffer(i) => {
            let x = DRAFT_XS[i.min(2)];
            (Vec2::new(x, DRAFT_Y), REST_Z + 0.06 + i as f32 * 0.01, DRAFT_SCALE, 0.0)
        }

        CardZone::Hand(idx) => {
            // Live gap-opening when dragging a unit over the fanned hand!
            let (effective_slot, effective_count) = match (active_drag, active_preview) {
                (Some(d), Some(DragDropPreview::HandReorder(gap))) if d.moved_far => {
                    if let CardZone::Hand(orig) = d.origin {
                        let compact_idx = if idx > orig { idx - 1 } else { idx };
                        let shifted = if compact_idx >= gap {
                            compact_idx + 1
                        } else {
                            compact_idx
                        };
                        (shifted, hand_count)
                    } else {
                        let shifted = if idx >= gap { idx + 1 } else { idx };
                        (shifted, hand_count + 1)
                    }
                }
                (Some(d), Some(DragDropPreview::DraftToHand(gap))) if d.moved_far => {
                    let shifted = if idx >= gap { idx + 1 } else { idx };
                    (shifted, hand_count + 1)
                }
                (Some(d), _) if d.moved_far => {
                    if let CardZone::Hand(orig) = d.origin {
                        let compact_idx = if idx > orig { idx - 1 } else { idx };
                        (compact_idx, hand_count.saturating_sub(1))
                    } else {
                        (idx, hand_count)
                    }
                }
                _ => (idx, hand_count),
            };

            let (mut pos, mut rot) = fanned_hand_pose(effective_slot, effective_count);
            let mut z = REST_Z + 0.30 + effective_slot as f32 * 0.03;
            let mut scale = HAND_SCALE;

            if is_hovered {
                // Hearthstone pop: THIS actual 3D card rises straight up, enlarges, un-rotates!
                pos.y = HAND_HOVER_Y;
                rot = 0.0;
                z = HOVER_Z;
                scale = HAND_HOVER_SCALE;
            } else if let Some(h) = hovered_hand_idx {
                // Neighbors gently spread apart to give the hovered card clean air
                let diff = idx as isize - h as isize;
                if diff != 0 {
                    let dist = diff.unsigned_abs() as f32;
                    let push = 64.0 / (1.0 + 0.55 * (dist - 1.0));
                    pos.x += diff.signum() as f32 * push;
                }
            }
            (pos, z, scale, rot)
        }

        CardZone::BoardUnit { lane, stack_idx } => {
            let stack_len = lane_unit_counts[lane].max(1);
            let depth_behind = (stack_len - 1).saturating_sub(stack_idx);
            let has_multi = stack_len > 1 || lane_aura_counts[lane] > 0;
            let expanded = hovered_lane_stack == Some(lane) && has_multi;
            let peek = if expanded {
                UNIT_PEEK_EXPAND
            } else {
                UNIT_PEEK_REST
            };

            let mut x = LANE_XS[lane];
            let mut y = YOU_LANE_Y - depth_behind as f32 * peek;
            let mut z = REST_Z + 0.16 - depth_behind as f32 * 0.03;
            let mut scale = LANE_SCALE;

            // Live physical displacement during drag!
            match active_preview {
                Some(DragDropPreview::LaneSwap { from_lane, to_lane }) if lane == to_lane => {
                    // Target lane's card literally glides over into your origin lane!
                    x = LANE_XS[from_lane];
                    z += 0.20;
                }
                Some(
                    DragDropPreview::LaneStack { lane: l, edge }
                    | DragDropPreview::DraftToLane { lane: l, edge },
                ) if l == lane => match edge {
                    // Incoming card goes Above (front) -> existing stack slides UP behind it
                    StackEdge::Above => y -= 36.0,
                    // Incoming card goes Below (behind) -> existing front slides DOWN to open back slot
                    StackEdge::Below => y += 34.0,
                },
                Some(DragDropPreview::InLaneReorder {
                    lane: l,
                    to_edge,
                }) if l == lane => match to_edge {
                    StackEdge::Below => y += 34.0,
                    StackEdge::Above => y -= 34.0,
                },
                _ => {}
            }

            // Polished stack-viewing hover: hovering any unit in a stack pops it forward cleanly
            if is_hovered {
                z = HOVER_Z;
                scale = if depth_behind > 0 { 1.02 } else { 0.96 };
                if depth_behind > 0 {
                    y -= 18.0;
                } else {
                    y -= 8.0;
                }
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::BoardLaneAura { lane, aura_idx } => {
            let has_units = lane_unit_counts[lane] > 0;
            let expanded = hovered_lane_stack == Some(lane);
            let peek = if expanded {
                AURA_PEEK_EXPAND
            } else {
                AURA_PEEK_REST
            };

            let x = LANE_XS[lane];
            // If lane has units, Aura tucks underneath peeking DOWNWARD showing its bottom title!
            // If lane is empty, Aura 0 sits squarely in the lane socket; extra auras peek below it.
            let mut y = if has_units {
                YOU_LANE_Y + (aura_idx as f32 + 1.0) * peek
            } else {
                YOU_LANE_Y + aura_idx as f32 * peek
            };
            let mut z = REST_Z - 0.04 - aura_idx as f32 * 0.03;
            let mut scale = LANE_SCALE;

            // Live displacement when dragging another aura or unit onto this lane
            match active_preview {
                Some(DragDropPreview::LaneAura(l)) if l == lane => {
                    y += 38.0;
                }
                Some(
                    DragDropPreview::LaneStack { lane: l, .. }
                    | DragDropPreview::DraftToLane { lane: l, .. },
                ) if l == lane && !has_units => {
                    // Empty lane about to receive its first unit -> Aura slides neatly down to peek!
                    y += AURA_PEEK_REST;
                }
                _ => {}
            }

            if is_hovered {
                // Pop the real 3D Aura card cleanly forward so you read its full art & rule!
                z = HOVER_Z;
                scale = 1.04;
                y += 12.0;
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::TeamAura(idx) => {
            let peek = if hovered_team_stack && team_aura_len > 1 {
                AURA_PEEK_EXPAND
            } else {
                AURA_PEEK_REST
            };
            let mut x = TEAM_FLANK_X;
            let mut y = TEAM_FLANK_Y + idx as f32 * peek;
            let mut z = REST_Z + 0.10 - idx as f32 * 0.03;
            let mut scale = TEAM_FLANK_SCALE;

            if matches!(
                active_preview,
                Some(DragDropPreview::TeamAura | DragDropPreview::DraftToTeamFlank)
            ) {
                y += 38.0;
            }
            if is_hovered {
                x += 34.0;
                z = HOVER_Z;
                scale = 1.08;
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::AuraStack(idx) => {
            let peek = if hovered_aura_stack && aura_stack_len > 1 {
                AURA_STACK_PEEK_EXPAND
            } else {
                AURA_STACK_PEEK_REST
            };
            let mut x = AURA_STACK_X;
            let mut y = AURA_STACK_Y + idx as f32 * peek;
            let mut z = REST_Z + 0.14 - idx as f32 * 0.03;
            let mut scale = AURA_STACK_SCALE;

            if matches!(
                active_preview,
                Some(DragDropPreview::ReturnToAuraStack | DragDropPreview::DraftToAuraStack)
            ) {
                y += 36.0;
            }
            if is_hovered {
                // Smoothly pull the hovered Aura card leftward & scale up so every word is crisp
                x -= 52.0;
                z = HOVER_Z;
                scale = 1.10;
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::Dismissed => (Vec2::new(DESIGN_W + 260.0, 120.0), REST_Z - 0.1, 0.6, -0.3),
    }
}

fn apply_card_and_shadow_tf(
    card: &TableCard,
    tf: &mut Transform,
    shadows: &mut Query<&mut Transform, With<TabletopCardShadow>>,
    surface_mats: &mut Assets<CardSurfaceMaterial>,
    shadow_mats: &mut Assets<ShadowMaterial>,
) {
    let world_xy = to_world_at(card.pos, card.z);
    // Perspective depth compensation so `card.scale` means exact visual scale in design space
    let depth_comp = (CAM_Z - card.z) / CAM_Z;
    tf.translation = Vec3::new(world_xy.x, world_xy.y, card.z);
    tf.scale = Vec3::splat(card.scale * depth_comp);

    // 3D pitch/yaw from cursor & drag velocity + 2D fan roll
    let max_tilt = 0.26_f32;
    let rot_y = card.tilt.x * max_tilt;
    let rot_x = card.tilt.y * max_tilt;
    tf.rotation = Quat::from_euler(EulerRot::YXZ, rot_y, rot_x, card.rot_z);

    if let Some(mat) = surface_mats.get_mut(&card.mat) {
        mat.state.x = card.tilt.x;
        mat.state.y = card.tilt.y;
        mat.state.z = card.hover_energy;
    }

    if let Ok(mut stf) = shadows.get_mut(card.shadow) {
        let lift = (card.z - REST_Z).max(0.0);
        let shadow_off = Vec2::new(10.0 + lift * 16.0, 14.0 + lift * 20.0);
        let sxy = to_world_at(card.pos + shadow_off, SHADOW_Z);
        let s_depth = (CAM_Z - SHADOW_Z) / CAM_Z;
        stf.translation = Vec3::new(sxy.x, sxy.y, SHADOW_Z);
        stf.scale = Vec3::splat(card.scale * (1.0 + lift * 0.04) * s_depth);
        stf.rotation = Quat::from_rotation_z(card.rot_z);
    }
    if let Some(smat) = shadow_mats.get_mut(&card.shadow_mat) {
        let lift = (card.z - REST_Z).max(0.0);
        smat.params.x = (0.16 + lift * 0.08).clamp(0.14, 0.45);
        smat.params.y = (0.44 - lift * 0.06).clamp(0.18, 0.48);
    }
}

// ---------------------------------------------------------------------------
// Whisper HUD Sync
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn update_tabletop_hud(
    session: Res<TabletopSession>,
    mut hp_q: Query<&mut Text, (With<TabletopHpText>, Without<TabletopBudgetText>, Without<TabletopPromptTitle>, Without<TabletopPromptSub>, Without<TabletopToastText>)>,
    mut budget_q: Query<(&mut Text, &mut TextColor), (With<TabletopBudgetText>, Without<TabletopHpText>, Without<TabletopPromptTitle>, Without<TabletopPromptSub>, Without<TabletopToastText>)>,
    mut title_q: Query<&mut Text, (With<TabletopPromptTitle>, Without<TabletopHpText>, Without<TabletopBudgetText>, Without<TabletopPromptSub>, Without<TabletopToastText>)>,
    mut sub_q: Query<&mut Text, (With<TabletopPromptSub>, Without<TabletopHpText>, Without<TabletopBudgetText>, Without<TabletopPromptTitle>, Without<TabletopToastText>)>,
    mut toast_q: Query<&mut Text, (With<TabletopToastText>, Without<TabletopHpText>, Without<TabletopBudgetText>, Without<TabletopPromptTitle>, Without<TabletopPromptSub>)>,
) {
    let Some(exp) = session.state.expedition.as_ref() else {
        return;
    };

    if let Ok(mut t) = hp_q.single_mut() {
        t.0 = format!("HP  {} / {}", exp.hp, exp.max_hp);
    }
    if let Ok((mut t, mut col)) = budget_q.single_mut() {
        let used = exp.board_budget_used(&session.defs);
        let limit = exp.tier_budget();
        t.0 = format!("Board  {used} / {limit} Tier");
        col.0 = if used >= limit { PARCHMENT } else { BRASS };
    }
    if let (Ok(mut title), Ok(mut sub)) = (title_q.single_mut(), sub_q.single_mut()) {
        if let Some(draft) = &exp.starter_draft {
            title.0 = draft.prompt_title();
            sub.0 = if draft.is_aura_round() {
                "Hover to inspect · Drag an Aura into your Aura Stack or onto a lane".to_string()
            } else {
                "Hover to read & tilt · Drag your pick down into your hand or onto a lane"
                    .to_string()
            };
        } else {
            title.0 = "Your Table Is Ready".to_string();
            sub.0 = "Drag units across lanes to reorder or stack · Tuck Auras underneath · Click any card to inspect · R to redraft".to_string();
        }
    }
    if let Ok(mut toast) = toast_q.single_mut() {
        toast.0 = session
            .toast
            .as_ref()
            .map(|(m, _)| m.clone())
            .unwrap_or_default();
    }
}

fn update_tabletop_fps(
    diagnostics: Res<DiagnosticsStore>,
    mut q: Query<&mut Text, With<TabletopFpsText>>,
) {
    if let Some(fps) = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        && let Ok(mut t) = q.single_mut()
    {
        t.0 = format!("{fps:.0} FPS");
    }
}

// ---------------------------------------------------------------------------
// Scripted Visual Verification Runner (`--tabletop-shots <dir>`)
// ---------------------------------------------------------------------------

#[derive(Resource)]
struct TabletopShotsRunner {
    output_dir: PathBuf,
    step: usize,
    wait: u32,
}

impl TabletopShotsRunner {
    fn new(output_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&output_dir);
        Self {
            output_dir,
            step: 0,
            wait: 40,
        }
    }
}

fn move_cursor_design(window: &mut Window, design: Vec2) {
    let win = Vec2::new(window.width(), window.height());
    let k = layout::fit_scale(win);
    let offset = (win - Vec2::new(DESIGN_W, DESIGN_H) * k) * 0.5;
    window.set_cursor_position(Some(offset + design * k));
}

#[allow(clippy::too_many_arguments)]
fn drive_tabletop_shots(
    mut commands: Commands,
    mut runner: ResMut<TabletopShotsRunner>,
    mut session: ResMut<TabletopSession>,
    mut windows: Query<&mut Window>,
    cards: Query<(Entity, &TableCard)>,
    mut exit: MessageWriter<AppExit>,
) {
    if runner.wait > 0 {
        runner.wait -= 1;
        return;
    }

    let Ok(mut window) = windows.single_mut() else {
        return;
    };

    match runner.step {
        // 0: Clean opening Pick-1-of-3 Starter Draft
        0 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("01_draft.png")));
            runner.step = 1;
            runner.wait = 12;
        }
        // 1: Hover center draft card (3D lift + tilt)
        1 => {
            move_cursor_design(&mut window, Vec2::new(DRAFT_XS[1] + 58.0, DRAFT_Y - 34.0));
            runner.step = 2;
            runner.wait = 24;
        }
        2 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("02_draft_hover.png")));
            runner.step = 3;
            runner.wait = 12;
        }
        // 3: Complete all 4 starter draft rounds (3 units + 1 aura) cleanly
        3 => {
            let defs = session.defs.clone();
            for _ in 0..4 {
                let _ = session.state.pick_starter_draft(0, None, &defs);
            }
            let extra_lane = session.state.mint_aura(AuraId::Shield);
            let extra_team = session.state.mint_aura(AuraId::Armor);
            if let Some(exp) = session.state.expedition.as_mut() {
                exp.aura_belt.push(extra_lane);
                exp.aura_belt.push(extra_team);
            }
            session.dirty = true;
            move_cursor_design(&mut window, Vec2::new(100.0, 100.0));
            runner.step = 4;
            runner.wait = 36;
        }
        // 4: Fanned 3D Unit Hand + Right-Flank Aura Stack
        4 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("03_hand_fan.png")));
            runner.step = 5;
            runner.wait = 12;
        }
        // 5: Hover the middle card in the fanned hand!
        5 => {
            move_cursor_design(&mut window, Vec2::new(HAND_CENTER_X + 32.0, HAND_BASE_Y - 36.0));
            runner.step = 6;
            runner.wait = 26;
        }
        // 6: Hovered Hand card (actual 3D mesh pops up straight & enlarged, neighbors parted!)
        6 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("04_hand_hover.png")));
            runner.step = 7;
            runner.wait = 12;
        }
        // 7: Arrange units onto lanes (2 stacked in Lane 2, 1 in Lane 4) + Lane Aura + Team Aura
        7 => {
            let defs = session.defs.clone();
            let _ = session.state.place_from_hand(0, 1, StackEdge::Above, &defs);
            let _ = session.state.place_from_hand(1, 1, StackEdge::Below, &defs);
            // Mint a 1★ Squire into Hand and place in Lane 4 (so total = 3★ within budget)
            let squire = session.state.mint_card("Squire", Rarity::Common, None, false);
            let bonus_a = session.state.mint_card("Archer", Rarity::Rare, None, false);
            let bonus_b = session.state.mint_card("Knight", Rarity::Common, None, false);
            if let Some(exp) = session.state.expedition.as_mut() {
                exp.hand[0] = Some(squire);
                exp.hand[1] = Some(bonus_a);
                exp.hand[3] = Some(bonus_b);
            }
            let _ = session.state.place_from_hand(0, 3, StackEdge::Above, &defs);
            if let Some(lane_idx) = session
                .state
                .expedition
                .as_ref()
                .and_then(|e| e.aura_belt.iter().position(|a| a.is_lane_aura()))
            {
                let _ = session.state.arm_belt_aura(lane_idx, Some(1));
            }
            if let Some(team_idx) = session
                .state
                .expedition
                .as_ref()
                .and_then(|e| e.aura_belt.iter().position(|a| !a.is_lane_aura()))
            {
                let _ = session.state.arm_belt_aura(team_idx, None);
            }
            session.dirty = true;
            move_cursor_design(&mut window, Vec2::new(100.0, 100.0));
            runner.step = 8;
            runner.wait = 36;
        }
        // 8: Stacked lane (Unit peeking UP + bottom-titled Aura peeking DOWN) + Team Flank + Aura Stack
        8 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("05_board_stacked.png")));
            runner.step = 9;
            runner.wait = 12;
        }
        // 9: Simulate active mid-drag of Lane 4 unit hovering over Lane 2 to show live stack displacement + 3D drag tilt!
        9 => {
            if let Some((ent, tc)) = cards
                .iter()
                .find(|(_, c)| matches!(c.zone, CardZone::BoardUnit { lane: 3, .. }))
            {
                let cursor = Vec2::new(LANE_XS[1] + 24.0, YOU_LANE_Y + 34.0);
                session.drag = Some(ActiveDrag {
                    entity: ent,
                    instance_id: tc.instance_id,
                    origin: tc.zone,
                    is_unit: true,
                    is_lane_aura: false,
                    is_team_aura: false,
                    press_pos: Vec2::new(LANE_XS[3], YOU_LANE_Y),
                    grab_offset: Vec2::ZERO,
                    cursor,
                    moved_far: true,
                    preview: Some(DragDropPreview::LaneStack {
                        lane: 1,
                        edge: StackEdge::Above,
                    }),
                });
                move_cursor_design(&mut window, cursor);
            }
            runner.step = 10;
            runner.wait = 12;
        }
        // 10: Mid-drag 3D tilt + live stack displacement capture
        10 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("06_drag_reorder.png")));
            runner.step = 11;
            runner.wait = 12;
        }
        _ => {
            exit.write(AppExit::Success);
        }
    }
}
