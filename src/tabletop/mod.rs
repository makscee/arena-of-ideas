//! Physical 3D Tabletop (`src/tabletop/mod.rs`) — Slice 1.5.
//!
//! Clean 2-stage flow on one continuous 16:9 3D walnut table (`CardSurfaceMaterial`, `DeskMaterial`,
//! `ShadowMaterial`, `SocketMaterial`, `TabletopCamera`):
//!
//! 1. **Booster Opening Stage** (quiet walnut table — zero empty board sockets):
//!    - Fresh start puts **2 sealed 3D Booster Packs** (`4 Units + 1 Aura` each = 10 starter cards)
//!      on the desk with crisp `Open Pack` buttons (click/drag pack or click button to rip open).
//!    - 5 face-down 3D cards deal across the table showing our archival brass card back; click or
//!      sweep across them (or press `Flip All`) to perform a real 3D Y-axis card flip, inspect any
//!      revealed card in 3D zoom (with related Aura/Token cards right beside it!), then click
//!      `Add to Hand` / `Start Expedition`.
//! 2. **Expedition Table** (board always visible & live):
//!    - **One Unified Fanned 3D Hand** (Units + Auras together, no separate Aura Stack box) with
//!      rock-steady bottom-column hover hit-testing (zero edge oscillation).
//!    - **5-Lane Board** with upward-peeking buried Units (`Name + PWR/HP`) and downward-peeking
//!      bottom-titled Lane Auras (`◈ NAME ×N`) ALWAYS tucked into the lower aura lip below the lane
//!      socket (never sitting inside an empty unit slot).
//!    - **Team Auras (`✦`)**: zero empty boxes at rest; dragging a Team Aura anywhere over your
//!      5-lane row lights up all 5 sockets as one team and pins it cleanly to the row's left edge.
//!    - **3D Click-to-Zoom** glides the card to center with interactive 3D tilt, slides **related
//!      3D Aura / Token cards** right beside it (e.g. `Hexer` → `◈ HEX`, `Dragon Egg` → `Dragon 3/2`),
//!      and shows a contextual action button underneath.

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
    cards::{AuraId, AuraKind, CardDef, Effect, Token, aura, starter_cards, token_card},
    layout::{self, CAM_Z, DESIGN_H, DESIGN_W, LANES, LANE_H, LANE_W, PX_PER_UNIT, to_world_at},
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    outworld::{
        AuraPlacement, BoosterPack, CardInstance, CardInstanceId, CardMark, DraftOffer,
        OutworldState, Rarity, StackEdge, aura_tier_cost,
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

/// Booster Opening Stage geometry (quiet table, no board sockets)
const PACK_Y: f32 = 455.0;
const PACK_SCALE: f32 = 1.16;
const PACK_HOVER_SCALE: f32 = 1.24;
const REVEAL_Y: f32 = 438.0;
const REVEAL_SCALE: f32 = 0.96;
const REVEAL_HOVER_SCALE: f32 = 1.12;
const REVEAL_XS: [f32; 5] = [380.0, 670.0, 960.0, 1250.0, 1540.0];

/// Expedition Table geometry (always-visible 5-lane board + unified fanned hand)
const ENEMY_SOCKET_Y: f32 = 232.0;
const YOU_LANE_Y: f32 = 595.0;
const DESK_MIDLINE_Y: f32 = (ENEMY_SOCKET_Y + YOU_LANE_Y) * 0.5;
const LANE_SCALE: f32 = 0.86;
const LANE_XS: [f32; LANES] = [460.0, 710.0, 960.0, 1210.0, 1460.0];

/// Active Team Auras pin cleanly to the left edge of your 5-lane row (no empty box when none active)
const TEAM_FLANK_X: f32 = 198.0;
const TEAM_FLANK_Y: f32 = 595.0;
const TEAM_FLANK_SCALE: f32 = 0.80;

/// Bottom center: ONE Unified Fanned 3D Hand (Units + Auras together!)
const HAND_CENTER_X: f32 = 960.0;
const HAND_BASE_Y: f32 = 985.0;
const HAND_HOVER_Y: f32 = 840.0;
const HAND_SCALE: f32 = 0.84;
const HAND_HOVER_SCALE: f32 = 1.24;
const HAND_MAX_PITCH: f32 = 160.0;
const HAND_SPAN: f32 = 1220.0;

/// Stack peeks (Units peek UP exposing top Name+PWR/HP; Auras peek DOWN exposing bottom ◈ NAME ×N)
const UNIT_PEEK_REST: f32 = 36.0;
const UNIT_PEEK_EXPAND: f32 = 66.0;
const AURA_PEEK_REST: f32 = 42.0;
const AURA_PEEK_EXPAND: f32 = 78.0;

const DRAG_THRESHOLD_PX: f32 = 8.0;
const INSPECT_SCALE: f32 = 1.66;
const RELATED_SCALE: f32 = 1.32;

// Palette for whisper-quiet HUD & context action buttons
const BRASS: Color = Color::srgb(0.86, 0.72, 0.44);
const BRASS_HI: Color = Color::srgb(0.95, 0.83, 0.55);
const PARCHMENT: Color = Color::srgb(0.94, 0.90, 0.82);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.65);
const CRIMSON: Color = Color::srgb(0.86, 0.28, 0.24);
const PANEL_BG: Color = Color::srgba(0.06, 0.048, 0.038, 0.88);
const BTN_BG: Color = Color::srgba(0.11, 0.086, 0.062, 0.94);
const BTN_HOVER_BG: Color = Color::srgba(0.18, 0.14, 0.095, 0.98);
const BRASS_DIM: Color = Color::srgba(0.80, 0.65, 0.37, 0.42);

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
                    reconcile_related_zoom_cards,
                    animate_tabletop_cards,
                    sync_context_buttons_and_hud,
                    update_tabletop_fps,
                )
                    .chain()
                    .run_if(is_tabletop_mode),
            );
    }
}

// ---------------------------------------------------------------------------
// Stage, Components & Session State
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum TabletopStage {
    /// Quiet walnut table showing sealed 3D Booster Pack(s) waiting to be opened.
    PacksSealed,
    /// One opened Booster Pack fanned face-down/up across the center of the table.
    PackRevealing {
        pack: BoosterPack,
        flipped: [bool; 5],
        /// Optional staggered auto-flip countdown for `Flip All`.
        auto_flip_timer: Option<u32>,
    },
    /// Active Expedition Table: 5-lane board + unified fanned 3D hand + fluid reordering.
    ExpeditionTable,
}

#[derive(Component)]
pub struct TabletopCamera;

#[derive(Component)]
struct TabletopFpsText;

#[derive(Component)]
struct TabletopPromptTitle;

#[derive(Component)]
struct TabletopPromptSub;

#[derive(Component)]
struct TabletopHpText;

#[derive(Component)]
struct TabletopBudgetText;

#[derive(Component)]
struct TabletopTopStatsBar;

#[derive(Component)]
struct TabletopToastText;

#[derive(Component)]
struct ContextButtonsRoot;

#[derive(Component)]
struct TabletopActionButton(TabletopButton);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabletopButton {
    NewPacks,
    OpenPack(usize),
    FlipAll,
    TakeRevealedPack,
    ZoomReturnToHand,
    ZoomClose,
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
}

#[derive(Component)]
struct TabletopCardShadow;

#[derive(Component)]
struct RelatedZoomCard {
    slot_idx: usize,
    total_related: usize,
    pos: Vec2,
    z: f32,
    scale: f32,
    tilt: Vec2,
    mat: Handle<CardSurfaceMaterial>,
    shadow: Entity,
    shadow_mat: Handle<ShadowMaterial>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CardKind {
    SealedPack {
        pack_num: u8,
    },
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
    SealedPack { idx: usize, total: usize },
    PackReveal(usize),
    Hand(usize),
    BoardUnit { lane: usize, stack_idx: usize },
    BoardLaneAura { lane: usize, aura_idx: usize },
    TeamAura(usize),
    Dismissed,
}

#[derive(Component)]
struct TableCard {
    instance_id: CardInstanceId,
    kind: CardKind,
    zone: CardZone,
    front_texture: Handle<Image>,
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
    /// `0.0` = fully face-up, `1.0` = fully face-down (showing archival card back).
    flip_progress: f32,
    face_down: bool,
    showing_back: bool,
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
    HandReorder(usize),
    LaneStack { lane: usize, edge: StackEdge },
    LaneSwap { from_lane: usize, to_lane: usize },
    InLaneReorder { lane: usize, to_edge: StackEdge },
    LaneAura(usize),
    TeamAura,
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum RelatedCardRef {
    Aura(AuraId, Option<u32>),
    Token { token: Token, pwr: i32, hp: i32 },
}

#[derive(Resource)]
struct TabletopSession {
    state: OutworldState,
    defs: Vec<CardDef>,
    seed: u64,
    stage: TabletopStage,
    sealed_packs: Vec<BoosterPack>,
    /// Unified visual order for ALL unplayed cards in the bottom fanned hand (Units + Auras!).
    hand_order: Vec<CardInstanceId>,
    /// Persistent Entity per CardInstanceId (packs use synthetic IDs `u64::MAX - pack_num`).
    entities: HashMap<CardInstanceId, Entity>,
    card_back_tex: Handle<Image>,
    pack_textures: HashMap<u8, Handle<Image>>,
    unit_textures: HashMap<(String, Rarity, bool, Option<CardMark>), Handle<Image>>,
    aura_textures: HashMap<(AuraId, Option<u32>), Handle<Image>>,
    token_textures: HashMap<(String, i32, i32), Handle<Image>>,
    hovered: Option<Entity>,
    inspected: Option<Entity>,
    inspected_related_for: Option<Entity>,
    drag: Option<ActiveDrag>,
    cursor_design: Vec2,
    toast: Option<(String, f32)>,
    dirty: bool,
    buttons_dirty: bool,
}

const PACK_ID_BASE: CardInstanceId = u64::MAX - 64;

impl TabletopSession {
    fn new(seed: u64, card_back_tex: Handle<Image>) -> Self {
        let defs = starter_cards();
        let (state, sealed_packs) = OutworldState::new_booster_opening(seed);
        Self {
            state,
            defs,
            seed,
            stage: TabletopStage::PacksSealed,
            sealed_packs,
            hand_order: Vec::new(),
            entities: HashMap::new(),
            card_back_tex,
            pack_textures: HashMap::new(),
            unit_textures: HashMap::new(),
            aura_textures: HashMap::new(),
            token_textures: HashMap::new(),
            hovered: None,
            inspected: None,
            inspected_related_for: None,
            drag: None,
            cursor_design: Vec2::new(DESIGN_W * 0.5, DESIGN_H * 0.5),
            toast: None,
            dirty: true,
            buttons_dirty: true,
        }
    }

    fn reset_packs(&mut self) {
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let (state, sealed_packs) = OutworldState::new_booster_opening(self.seed);
        self.state = state;
        self.sealed_packs = sealed_packs;
        self.stage = TabletopStage::PacksSealed;
        self.hand_order.clear();
        self.hovered = None;
        self.inspected = None;
        self.drag = None;
        self.toast = Some(("2 fresh starter packs dealt".into(), 2.0));
        self.dirty = true;
        self.buttons_dirty = true;
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), 2.4));
    }

    fn def_named(&self, name: &str) -> Option<&CardDef> {
        self.defs.iter().find(|d| d.name == name)
    }

    fn open_sealed_pack(&mut self, idx: usize) {
        if self.stage != TabletopStage::PacksSealed || idx >= self.sealed_packs.len() {
            return;
        }
        let pack = self.sealed_packs.remove(idx);
        self.stage = TabletopStage::PackRevealing {
            pack,
            flipped: [false; 5],
            auto_flip_timer: None,
        };
        self.hovered = None;
        self.inspected = None;
        self.dirty = true;
        self.buttons_dirty = true;
    }

    fn flip_pack_card(&mut self, idx: usize) {
        if let TabletopStage::PackRevealing { flipped, .. } = &mut self.stage
            && idx < flipped.len()
            && !flipped[idx]
        {
            flipped[idx] = true;
            self.buttons_dirty = true;
        }
    }

    fn start_flip_all(&mut self) {
        if let TabletopStage::PackRevealing {
            flipped,
            auto_flip_timer,
            ..
        } = &mut self.stage
        {
            if let Some(first) = flipped.iter().position(|&f| !f) {
                flipped[first] = true;
            }
            *auto_flip_timer = Some(6);
            self.buttons_dirty = true;
        }
    }

    fn take_revealed_pack(&mut self) {
        let prev = std::mem::replace(&mut self.stage, TabletopStage::ExpeditionTable);
        let TabletopStage::PackRevealing { pack, .. } = prev else {
            self.stage = prev;
            return;
        };
        if let Ok(ids) = self.state.claim_booster_pack(pack) {
            for id in ids {
                if !self.hand_order.contains(&id) {
                    self.hand_order.push(id);
                }
            }
        }
        if self.sealed_packs.is_empty() {
            self.stage = TabletopStage::ExpeditionTable;
            self.set_toast("10 cards in hand — arrange your board");
        } else {
            self.stage = TabletopStage::PacksSealed;
        }
        self.hovered = None;
        self.inspected = None;
        self.dirty = true;
        self.buttons_dirty = true;
    }

    /// Synchronizes `hand_order` with all currently unplayed Units (`exp.hand`) and Auras (`exp.aura_belt`).
    fn sync_hand_order(&mut self) {
        let Some(exp) = self.state.expedition.as_ref() else {
            self.hand_order.clear();
            return;
        };
        let mut live: HashSet<CardInstanceId> = HashSet::new();
        for c in exp.hand.iter().flatten() {
            live.insert(c.id);
        }
        for a in &exp.aura_belt {
            live.insert(a.id);
        }
        self.hand_order.retain(|id| live.contains(id));
        for c in exp.hand.iter().flatten() {
            if !self.hand_order.contains(&c.id) {
                self.hand_order.push(c.id);
            }
        }
        for a in &exp.aura_belt {
            if !self.hand_order.contains(&a.id) {
                self.hand_order.push(a.id);
            }
        }
    }

    fn move_in_hand_order(&mut self, id: CardInstanceId, target_pos: usize) {
        self.sync_hand_order();
        if let Some(pos) = self.hand_order.iter().position(|&x| x == id) {
            self.hand_order.remove(pos);
        }
        let idx = target_pos.min(self.hand_order.len());
        self.hand_order.insert(idx, id);
    }

    fn board_sockets_visible(&self) -> bool {
        self.stage == TabletopStage::ExpeditionTable
    }
}

/// Extracts every Aura and summoned Token referenced by a card so 3D Zoom can show them right beside it.
fn related_cards_for(def: &CardDef, is_true: bool) -> Vec<RelatedCardRef> {
    let mut out: Vec<RelatedCardRef> = Vec::new();
    let mut seen_auras: HashSet<AuraId> = HashSet::new();
    let mut seen_tokens: Vec<Token> = Vec::new();

    for ab in def.abilities_for(is_true) {
        match ab.effect {
            Effect::AddLaneAura { aura, charges, .. } => {
                if seen_auras.insert(aura) {
                    out.push(RelatedCardRef::Aura(aura, Some(u32::from(charges))));
                }
            }
            Effect::AddTeamAura { aura, .. } => {
                if seen_auras.insert(aura) {
                    out.push(RelatedCardRef::Aura(aura, None));
                }
            }
            Effect::ThornsUsesMyPwr => {
                if seen_auras.insert(AuraId::Thorns) {
                    out.push(RelatedCardRef::Aura(AuraId::Thorns, Some(2)));
                }
            }
            Effect::Summon { token, pwr, hp, .. } => {
                if !seen_tokens.contains(&token) {
                    seen_tokens.push(token);
                    out.push(RelatedCardRef::Token {
                        token,
                        pwr: i32::from(pwr),
                        hp: i32::from(hp),
                    });
                }
            }
            _ => {}
        }
    }

    // Also inspect copy markup for cards that reference an aura without directly spawning it
    let lower = def.idea_text_for(is_true).to_lowercase();
    for (needle, aid, def_ch) in [
        ("shield", AuraId::Shield, Some(2)),
        ("thorns", AuraId::Thorns, Some(2)),
        ("hex", AuraId::Hex, Some(1)),
        ("armor", AuraId::Armor, None),
        ("vengeance", AuraId::Vengeance, None),
    ] {
        if lower.contains(needle) && seen_auras.insert(aid) {
            out.push(RelatedCardRef::Aura(aid, def_ch));
        }
    }

    out.truncate(2);
    out
}

// ---------------------------------------------------------------------------
// Startup: 3D Camera, Walnut Desk, Recessed Sockets, Whisper HUD
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn setup_tabletop(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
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

    // Full-table dark walnut desk with warm overhead lamp (midline sits cleanly between rows)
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

    // 5 Player lane sockets (hidden during Booster Opening, revealed on Expedition Table!)
    for (lane, &lx) in LANE_XS.iter().enumerate() {
        let mat = socket_mats.add(SocketMaterial {
            params: Vec4::new(socket_px.x, socket_px.y, 0.0, 0.0),
        });
        let pos = to_world_at(Vec2::new(lx, YOU_LANE_Y), SOCKET_Z);
        commands.spawn((
            Mesh3d(socket_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z).with_scale(Vec3::splat(LANE_SCALE)),
            Visibility::Hidden,
            TabletopSocket {
                kind: SocketKind::YouLane(lane),
                mat,
            },
        ));
    }

    // 5 Subtle opposing lane sockets (hidden during Booster Opening)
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

    let card_meshes = TabletopMeshes {
        card: meshes.add(Rectangle::new(CARD_W, CARD_H)),
        shadow: meshes.add(Rectangle::new(CARD_W * 1.30, CARD_H * 1.24)),
    };
    commands.insert_resource(card_meshes);

    let card_back_tex = art.spawn_card_back(&mut images);
    let seed = shots_cfg.as_ref().map(|c| c.seed).unwrap_or(0xA2E4_0105);
    commands.insert_resource(TabletopSession::new(seed, card_back_tex));

    if let Some(cfg) = shots_cfg {
        commands.insert_resource(TabletopShotsRunner::new(cfg.output_dir.clone()));
    }

    build_whisper_hud(&mut commands, &fonts);
}

fn build_whisper_hud(commands: &mut Commands, fonts: &CardFonts) {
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
            // Top-left: Expedition HP & Tier Budget (hidden during Booster Opening!)
            root.spawn((
                TabletopTopStatsBar,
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
                Visibility::Hidden,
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

            // Top-center: Quiet context prompt
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(420.0),
                top: Val::Px(18.0),
                width: Val::Px(1080.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new("Open Your Starter Packs"),
                    fonts.font(&fonts.serif_bold, 30.0),
                    TextColor(PARCHMENT),
                    TabletopPromptTitle,
                ));
                hdr.spawn((
                    Text::new("2 sealed packs · 4 Units + 1 Aura each"),
                    fonts.font(&fonts.serif_regular, 16.0),
                    TextColor(MUTED),
                    TabletopPromptSub,
                ));
            });

            // Top-right: Quiet New Packs button (restarts booster opening anytime)
            root.spawn((
                Button,
                TabletopActionButton(TabletopButton::NewPacks),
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
                    Text::new("New Packs  (R)"),
                    fonts.font(&fonts.serif_bold, 15.0),
                    TextColor(BRASS),
                ));
            });

            // Dynamic contextual buttons root (Open Pack / Flip All / Add to Hand / Zoom actions)
            root.spawn((
                ContextButtonsRoot,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(DESIGN_W),
                    height: Val::Px(DESIGN_H),
                    ..default()
                },
            ));

            // Quiet toast feedback (sits cleanly below top prompt, never overlapping a 10-card hand)
            root.spawn((
                Text::new(""),
                fonts.font(&fonts.serif_bold, 15.0),
                TextColor(BRASS),
                TabletopToastText,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(28.0),
                    top: Val::Px(74.0),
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
    session.sync_hand_order();

    let Some(exp) = session.state.expedition.clone() else {
        return;
    };

    struct DesiredCard {
        id: CardInstanceId,
        kind: CardKind,
        zone: CardZone,
        spawn_pos: Vec2,
        spawn_scale: f32,
        face_down: bool,
        is_dual: bool,
        is_true: bool,
    }

    let mut desired: Vec<DesiredCard> = Vec::new();

    // 1. Sealed Booster Packs (when on PacksSealed stage)
    if session.stage == TabletopStage::PacksSealed {
        let total = session.sealed_packs.len();
        for (idx, pack) in session.sealed_packs.iter().enumerate() {
            let x = sealed_pack_x(idx, total);
            desired.push(DesiredCard {
                id: PACK_ID_BASE + u64::from(pack.pack_num),
                kind: CardKind::SealedPack {
                    pack_num: pack.pack_num,
                },
                zone: CardZone::SealedPack { idx, total },
                spawn_pos: Vec2::new(x, PACK_Y - 220.0),
                spawn_scale: 0.78,
                face_down: false,
                is_dual: false,
                is_true: false,
            });
        }
    }

    // 2. Currently revealing Booster Pack cards (5 face-down -> face-up 3D cards!)
    if let TabletopStage::PackRevealing { pack, flipped, .. } = &session.stage {
        for (i, offer) in pack.cards.iter().enumerate().take(5) {
            let is_flipped = flipped[i];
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
                        zone: CardZone::PackReveal(i),
                        spawn_pos: Vec2::new(DESIGN_W * 0.5, PACK_Y),
                        spawn_scale: 0.72,
                        face_down: !is_flipped,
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
                        zone: CardZone::PackReveal(i),
                        spawn_pos: Vec2::new(DESIGN_W * 0.5, PACK_Y),
                        spawn_scale: 0.72,
                        face_down: !is_flipped,
                        is_dual: false,
                        is_true: false,
                    });
                }
            }
        }
    }

    // 3. Unified Fanned 3D Hand (Units AND Auras together in `hand_order`!)
    let unit_by_id: HashMap<CardInstanceId, &CardInstance> = exp
        .hand
        .iter()
        .flatten()
        .map(|c| (c.id, c))
        .collect();
    let aura_by_id: HashMap<CardInstanceId, _> = exp.aura_belt.iter().map(|a| (a.id, a)).collect();

    for (visual_idx, &id) in session.hand_order.iter().enumerate() {
        if let Some(card) = unit_by_id.get(&id) {
            let is_dual = session
                .def_named(&card.card_id)
                .is_some_and(CardDef::is_combined);
            desired.push(DesiredCard {
                id,
                kind: CardKind::Unit {
                    card_id: card.card_id.clone(),
                    rarity: card.rarity,
                    is_true: card.is_true,
                    mark: card.mark,
                },
                zone: CardZone::Hand(visual_idx),
                spawn_pos: Vec2::new(HAND_CENTER_X, DESIGN_H + 140.0),
                spawn_scale: HAND_SCALE,
                face_down: false,
                is_dual,
                is_true: card.is_true,
            });
        } else if let Some(aura_card) = aura_by_id.get(&id) {
            desired.push(DesiredCard {
                id,
                kind: CardKind::Aura {
                    aura_id: aura_card.aura,
                    charges: aura_card.charges,
                },
                zone: CardZone::Hand(visual_idx),
                spawn_pos: Vec2::new(HAND_CENTER_X, DESIGN_H + 140.0),
                spawn_scale: HAND_SCALE,
                face_down: false,
                is_dual: false,
                is_true: false,
            });
        }
    }

    // 4. 5-Lane Player Board Units (bottom -> top)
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
                face_down: false,
                is_dual,
                is_true: card.is_true,
            });
        }
    }

    // 5. Armed Lane & Team Auras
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
                    spawn_pos: Vec2::new(LANE_XS[lane], YOU_LANE_Y + AURA_PEEK_REST),
                    spawn_scale: LANE_SCALE,
                    face_down: false,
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
                    face_down: false,
                    is_dual: false,
                    is_true: false,
                });
            }
            _ => {}
        }
    }

    let live_ids: HashSet<CardInstanceId> = desired.iter().map(|d| d.id).collect();

    // Sweep dismissed cards (e.g. opened booster wrapper) smoothly off-screen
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
            tc.dismiss_target = Vec2::new(tc.pos.x, -260.0);
            tc.dismiss_ttl = Some(0.28);
            if session.hovered == Some(ent) {
                session.hovered = None;
            }
            if session.inspected == Some(ent) {
                session.inspected = None;
            }
        }
    }

    for d in desired {
        if let Some(&ent) = session.entities.get(&d.id)
            && let Ok(mut tc) = cards.get_mut(ent)
        {
            tc.zone = d.zone;
            tc.kind = d.kind;
            tc.face_down = d.face_down;
            tc.dismiss_ttl = None;
            continue;
        }

        let front_tex = match &d.kind {
            CardKind::SealedPack { pack_num } => {
                if let Some(t) = session.pack_textures.get(pack_num) {
                    t.clone()
                } else {
                    let t = art.spawn_booster_pack(&mut images, *pack_num);
                    session.pack_textures.insert(*pack_num, t.clone());
                    t
                }
            }
            CardKind::Unit {
                card_id,
                rarity,
                is_true,
                mark,
            } => {
                let key = (card_id.clone(), *rarity, *is_true, *mark);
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

        let initial_tex = if d.face_down {
            session.card_back_tex.clone()
        } else {
            front_tex.clone()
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
            face_texture: initial_tex,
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
                    front_texture: front_tex,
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
                    flip_progress: if d.face_down { 1.0 } else { 0.0 },
                    face_down: d.face_down,
                    showing_back: d.face_down,
                    dismiss_target: Vec2::ZERO,
                    dismiss_ttl: None,
                },
            ))
            .id();
        session.entities.insert(d.id, ent);
    }
}

/// Spawns or despawns real 3D related cards (referenced Auras / summoned Tokens) right beside a zoomed card!
#[allow(clippy::too_many_arguments)]
fn reconcile_related_zoom_cards(
    mut commands: Commands,
    mut session: ResMut<TabletopSession>,
    art: Res<CardArtEngine>,
    card_meshes: Res<TabletopMeshes>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    cards: Query<&TableCard>,
    existing_related: Query<(Entity, &RelatedZoomCard)>,
) {
    if session.inspected_related_for == session.inspected {
        return;
    }
    session.inspected_related_for = session.inspected;
    session.buttons_dirty = true;

    for (ent, rel) in &existing_related {
        commands.entity(rel.shadow).despawn();
        commands.entity(ent).despawn();
    }

    let Some(insp_ent) = session.inspected else {
        return;
    };
    let Ok(card) = cards.get(insp_ent) else {
        return;
    };
    let CardKind::Unit {
        card_id, is_true, ..
    } = &card.kind
    else {
        return;
    };
    let Some(def) = session.def_named(card_id).cloned() else {
        return;
    };
    let refs = related_cards_for(&def, *is_true);
    let total = refs.len();
    for (slot_idx, r) in refs.into_iter().enumerate() {
        let tex = match r {
            RelatedCardRef::Aura(aid, charges) => {
                let key = (aid, charges);
                if let Some(t) = session.aura_textures.get(&key) {
                    t.clone()
                } else {
                    let t = art.spawn_aura_face(&mut images, aura(aid), charges);
                    session.aura_textures.insert(key, t.clone());
                    t
                }
            }
            RelatedCardRef::Token { token, pwr, hp } => {
                let tdef = token_card(token);
                let key = (tdef.name.to_string(), pwr, hp);
                if let Some(t) = session.token_textures.get(&key) {
                    t.clone()
                } else {
                    let face = art.spawn_face(&mut images, &tdef, pwr, hp, false, false, None);
                    session.token_textures.insert(key, face.image.clone());
                    face.image
                }
            }
        };

        let spawn_pos = Vec2::new(820.0, 465.0);
        let shadow_mat = shadow_mats.add(ShadowMaterial {
            params: Vec4::new(0.28, 0.32, 0.0, 0.0),
        });
        let sw = to_world_at(spawn_pos, SHADOW_Z);
        let shadow_ent = commands
            .spawn((
                Mesh3d(card_meshes.shadow.clone()),
                MeshMaterial3d(shadow_mat.clone()),
                Transform::from_xyz(sw.x, sw.y, SHADOW_Z).with_scale(Vec3::splat(0.8)),
                TabletopCardShadow,
            ))
            .id();
        let mat = surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.8, 0.0),
            fx: Vec4::ZERO,
            face_texture: tex,
        });
        let cw = to_world_at(spawn_pos, INSPECT_Z - 0.15);
        commands.spawn((
            Mesh3d(card_meshes.card.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(cw.x, cw.y, INSPECT_Z - 0.15).with_scale(Vec3::splat(0.8)),
            RelatedZoomCard {
                slot_idx,
                total_related: total,
                pos: spawn_pos,
                z: INSPECT_Z - 0.2,
                scale: 0.85,
                tilt: Vec2::ZERO,
                mat,
                shadow: shadow_ent,
                shadow_mat,
            },
        ));
    }
}

// ---------------------------------------------------------------------------
// Input: Pack Opening, Card Flipping, Rock-Steady Hand Hover, Fluid Drag
// ---------------------------------------------------------------------------

fn handle_tabletop_buttons(
    mut session: ResMut<TabletopSession>,
    keys: Res<ButtonInput<KeyCode>>,
    mut cards: Query<&mut TableCard>,
    mut buttons: Query<(&Interaction, &TabletopActionButton, &mut BackgroundColor)>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        session.reset_packs();
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && session.inspected.is_some() {
        session.inspected = None;
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        match &session.stage {
            TabletopStage::PacksSealed if !session.sealed_packs.is_empty() => {
                session.open_sealed_pack(0);
                return;
            }
            TabletopStage::PackRevealing { flipped, .. } => {
                if flipped.iter().all(|&f| f) {
                    session.take_revealed_pack();
                } else {
                    session.start_flip_all();
                }
                return;
            }
            _ => {}
        }
    }

    // Tick staggered `Flip All`
    let mut flip_idx = None;
    if let TabletopStage::PackRevealing {
        flipped,
        auto_flip_timer,
        ..
    } = &mut session.stage
        && let Some(t) = auto_flip_timer.as_mut()
    {
        if *t > 0 {
            *t -= 1;
        } else if let Some(next) = flipped.iter().position(|&f| !f) {
            flipped[next] = true;
            flip_idx = Some(next);
            *t = 5;
            session.buttons_dirty = true;
        } else {
            *auto_flip_timer = None;
            session.buttons_dirty = true;
        }
    }
    if let Some(i) = flip_idx {
        for mut tc in &mut cards {
            if tc.zone == CardZone::PackReveal(i) {
                tc.face_down = false;
            }
        }
    }

    let mut pressed: Option<TabletopButton> = None;
    for (interaction, btn, mut bg) in &mut buttons {
        match *interaction {
            Interaction::Hovered => bg.0 = BTN_HOVER_BG,
            Interaction::Pressed => {
                bg.0 = BTN_HOVER_BG;
                pressed = Some(btn.0);
            }
            Interaction::None => bg.0 = BTN_BG,
        }
    }

    let Some(action) = pressed else {
        return;
    };
    match action {
        TabletopButton::NewPacks => session.reset_packs(),
        TabletopButton::OpenPack(idx) => session.open_sealed_pack(idx),
        TabletopButton::FlipAll => {
            session.start_flip_all();
            if let TabletopStage::PackRevealing { flipped, .. } = &session.stage {
                for mut tc in &mut cards {
                    if let CardZone::PackReveal(i) = tc.zone
                        && flipped.get(i).copied().unwrap_or(false)
                    {
                        tc.face_down = false;
                    }
                }
            }
        }
        TabletopButton::TakeRevealedPack => session.take_revealed_pack(),
        TabletopButton::ZoomClose => {
            session.inspected = None;
        }
        TabletopButton::ZoomReturnToHand => {
            if let Some(ent) = session.inspected.take()
                && let Ok(tc) = cards.get(ent)
            {
                return_card_to_hand(&mut session, &tc);
            }
        }
    }
}

fn return_card_to_hand(session: &mut TabletopSession, card: &TableCard) {
    match card.zone {
        CardZone::BoardUnit { lane, stack_idx } => {
            if session.state.return_board_card_to_hand(lane, stack_idx).is_ok() {
                session.dirty = true;
            }
        }
        CardZone::BoardLaneAura { .. } | CardZone::TeamAura(_) => {
            if let Some(armed_idx) = find_armed_aura_idx(session, card.instance_id)
                && session.state.unarm_belt_aura(armed_idx).is_ok()
            {
                session.dirty = true;
            }
        }
        _ => {}
    }
}

fn sealed_pack_x(idx: usize, total: usize) -> f32 {
    if total <= 1 {
        DESIGN_W * 0.5
    } else {
        let span = 390.0;
        DESIGN_W * 0.5 + (idx as f32 - (total as f32 - 1.0) * 0.5) * span
    }
}

fn point_in_card(cursor: Vec2, card: &TableCard) -> bool {
    let d = cursor - card.pos;
    let c = card.rot_z.cos();
    let s = card.rot_z.sin();
    let local = Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c);
    let hw = LANE_W * card.scale * 0.5;
    let hh = LANE_H * card.scale * 0.5;
    local.x.abs() <= hw && local.y.abs() <= hh
}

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
    let y = HAND_BASE_Y + offset * offset * 5.0;
    let angle = (-offset * 0.042).clamp(-0.22, 0.22);
    (Vec2::new(x, y), angle)
}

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
    if cursor.y < 360.0 || cursor.y > 820.0 {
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
    if session.stage != TabletopStage::ExpeditionTable {
        return None;
    }
    let cursor = drag.cursor;

    // 1. Over Unified Fanned Hand (bottom band) -> works for BOTH Units and Auras!
    if cursor.y >= 795.0 {
        let total_hand = session.hand_order.len();
        let remaining = if matches!(drag.origin, CardZone::Hand(_)) {
            total_hand.saturating_sub(1)
        } else {
            total_hand
        };
        let idx = compute_hand_insert_index(cursor.x, remaining);
        return Some(DragDropPreview::HandReorder(idx));
    }

    // 2. Dragging a Unit over the 5-Lane Board
    if drag.is_unit {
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

    // 3. Dragging an Aura card (from Unified Hand, BoardLaneAura, or TeamAura)
    if drag.is_lane_aura {
        if let Some(lane) = nearest_lane_at(cursor) {
            return Some(DragDropPreview::LaneAura(lane));
        }
    } else if drag.is_team_aura && cursor.x >= 110.0 && cursor.x <= 1620.0 && cursor.y >= 370.0 && cursor.y <= 795.0 {
        // Dragging a Team Aura ANYWHERE over your 5-lane row applies it to your team!
        return Some(DragDropPreview::TeamAura);
    }
    None
}

fn handle_tabletop_input(
    windows: Query<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut session: ResMut<TabletopSession>,
    mut cards: Query<(Entity, &mut TableCard)>,
    ui_buttons: Query<&Interaction, With<TabletopActionButton>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = cursor_to_design(window) else {
        return;
    };
    session.cursor_design = cursor;

    // Don't steal hover/clicks from HUD or context action buttons
    if ui_buttons
        .iter()
        .any(|i| *i == Interaction::Hovered || *i == Interaction::Pressed)
    {
        if session.drag.is_none() {
            session.hovered = None;
        }
        return;
    }

    // If inspecting a zoomed 3D card, click outside buttons dismisses it cleanly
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
                // Quick tap on a sealed pack opens it; on a face-down reveal flips it; else 3D zoom!
                if let CardZone::SealedPack { idx, .. } = drag.origin {
                    session.open_sealed_pack(idx);
                    return;
                }
                if let CardZone::PackReveal(i) = drag.origin
                    && let Ok((_, mut tc)) = cards.get_mut(drag.entity)
                    && tc.face_down
                {
                    tc.face_down = false;
                    session.flip_pack_card(i);
                    return;
                }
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

    // Sweep-to-flip while holding Left Mouse across face-down pack cards!
    if matches!(session.stage, TabletopStage::PackRevealing { .. })
        && mouse.pressed(MouseButton::Left)
    {
        for (_, mut tc) in &mut cards {
            if let CardZone::PackReveal(i) = tc.zone
                && tc.face_down
                && point_in_card(cursor, &tc)
            {
                tc.face_down = false;
                session.flip_pack_card(i);
            }
        }
    }

    // Rock-steady Hover Picking:
    // 1) In the lower Hand band (`y >= 845`), pick cleanly by rest-fan X column all the way down to
    //    the screen edge so popping a card UP never loses hit-test and never spazzes out!
    let hand_count = session.hand_order.len();
    let mut picked_hand: Option<Entity> = None;
    if hand_count > 0 && cursor.y >= 835.0 {
        let pitch = if hand_count > 1 {
            HAND_MAX_PITCH.min(HAND_SPAN / (hand_count as f32 - 1.0))
        } else {
            HAND_MAX_PITCH
        };
        let hw = LANE_W * HAND_SCALE * 0.5;
        let half_wedge = (pitch * 0.5).max(hw * 0.65);

        // Keep currently hovered hand card rock-steady inside its popped-up bounds OR rest column!
        if let Some(cur_h) = session.hovered
            && let Ok((_, hc)) = cards.get(cur_h)
            && let CardZone::Hand(h_idx) = hc.zone
        {
            let (rest_pos, _) = fanned_hand_pose(h_idx, hand_count);
            let in_col = (cursor.x - rest_pos.x).abs() <= half_wedge && cursor.y >= 640.0;
            if in_col || point_in_card(cursor, hc) {
                picked_hand = Some(cur_h);
            }
        }
        if picked_hand.is_none() {
            // Find closest rest-slot X inside the hand fan span
            let mut best: Option<(Entity, f32)> = None;
            for (ent, tc) in &cards {
                if let CardZone::Hand(idx) = tc.zone {
                    let (rest_pos, _) = fanned_hand_pose(idx, hand_count);
                    let dx = (cursor.x - rest_pos.x).abs();
                    if dx <= hw && best.is_none_or(|(_, bd)| dx < bd) {
                        best = Some((ent, dx));
                    }
                }
            }
            picked_hand = best.map(|(e, _)| e);
        }
    } else if let Some(cur_h) = session.hovered
        && let Ok((_, hc)) = cards.get(cur_h)
        && matches!(hc.zone, CardZone::Hand(_))
        && point_in_card(cursor, hc)
    {
        // Cursor moved up onto the upper half of the already-popped-up hand card -> keep it hovered!
        picked_hand = Some(cur_h);
    }

    if let Some(h_ent) = picked_hand {
        session.hovered = Some(h_ent);
    } else {
        // Non-hand 3D cards: pick highest-Z card under cursor
        let mut best_hit: Option<(Entity, f32)> = None;
        for (ent, card) in &cards {
            if card.zone == CardZone::Dismissed || matches!(card.zone, CardZone::Hand(_)) {
                continue;
            }
            if point_in_card(cursor, card) {
                let sticky = if session.hovered == Some(ent) { 0.14 } else { 0.0 };
                let score = card.z + sticky;
                if best_hit.is_none_or(|(_, best_z)| score > best_z) {
                    best_hit = Some((ent, score));
                }
            }
        }
        session.hovered = best_hit.map(|(e, _)| e);
    }

    // Right-click quick return from board to unified Hand
    if mouse.just_pressed(MouseButton::Right)
        && let Some(ent) = session.hovered
        && let Ok((_, card)) = cards.get(ent)
    {
        return_card_to_hand(&mut session, card);
        return;
    }

    // Left-click press: begin drag or click action
    if mouse.just_pressed(MouseButton::Left)
        && let Some(ent) = session.hovered
        && let Ok((_, mut card)) = cards.get_mut(ent)
    {
        if let CardZone::SealedPack { idx, .. } = card.zone {
            session.open_sealed_pack(idx);
            return;
        }
        if let CardZone::PackReveal(i) = card.zone {
            if card.face_down {
                card.face_down = false;
                session.flip_pack_card(i);
            } else {
                // Click a revealed booster card -> 3D zoom (+ related Aura/Token card right beside it!)
                session.inspected = Some(ent);
            }
            return;
        }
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

fn check_unified_budget(session: &TabletopSession, add_cost: u32) -> Result<(), String> {
    let Some(exp) = session.state.expedition.as_ref() else {
        return Ok(());
    };
    let used = exp.tabletop_budget_used(&session.defs);
    let limit = exp.tier_budget();
    if used + add_cost > limit {
        return Err(format!(
            "Over Tier Budget: {used} + {add_cost} exceeds {limit} Tier"
        ));
    }
    Ok(())
}

fn commit_drag_drop(session: &mut TabletopSession, drag: &ActiveDrag, preview: DragDropPreview) {
    let defs = session.defs.clone();
    match (drag.origin, preview) {
        (CardZone::Hand(_), DragDropPreview::HandReorder(target_pos)) => {
            session.move_in_hand_order(drag.instance_id, target_pos);
            session.dirty = true;
        }
        (CardZone::Hand(_), DragDropPreview::LaneStack { lane, edge }) => {
            if let Some(slot) = find_hand_slot(session, drag.instance_id) {
                let add_cost = session
                    .state
                    .expedition
                    .as_ref()
                    .and_then(|e| e.hand[slot].as_ref())
                    .and_then(|c| session.def_named(&c.card_id).map(|d| c.effective_tier_cost(d)))
                    .unwrap_or(1);
                if let Err(msg) = check_unified_budget(session, add_cost) {
                    session.set_toast(msg);
                    return;
                }
                match session.state.place_from_hand(slot, lane, edge, &defs) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
        }
        (CardZone::Hand(_), DragDropPreview::LaneAura(lane)) => {
            if let Some(belt_idx) = find_belt_aura_idx(session, drag.instance_id) {
                let aura_id = session.state.expedition.as_ref().unwrap().aura_belt[belt_idx].aura;
                if let Err(msg) = check_unified_budget(session, aura_tier_cost(aura_id)) {
                    session.set_toast(msg);
                    return;
                }
                match session.state.arm_belt_aura(belt_idx, Some(lane)) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
        }
        (CardZone::Hand(_), DragDropPreview::TeamAura) => {
            if let Some(belt_idx) = find_belt_aura_idx(session, drag.instance_id) {
                let aura_id = session.state.expedition.as_ref().unwrap().aura_belt[belt_idx].aura;
                if let Err(msg) = check_unified_budget(session, aura_tier_cost(aura_id)) {
                    session.set_toast(msg);
                    return;
                }
                match session.state.arm_belt_aura(belt_idx, None) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
        }
        (CardZone::BoardUnit { lane, stack_idx }, DragDropPreview::HandReorder(target_pos)) => {
            if session.state.return_board_card_to_hand(lane, stack_idx).is_ok() {
                session.move_in_hand_order(drag.instance_id, target_pos);
                session.dirty = true;
            }
        }
        (CardZone::BoardLaneAura { .. } | CardZone::TeamAura(_), DragDropPreview::HandReorder(target_pos)) => {
            if let Some(armed_idx) = find_armed_aura_idx(session, drag.instance_id)
                && session.state.unarm_belt_aura(armed_idx).is_ok()
            {
                session.move_in_hand_order(drag.instance_id, target_pos);
                session.dirty = true;
            }
        }
        (CardZone::BoardUnit { .. }, DragDropPreview::LaneSwap { from_lane, to_lane }) => {
            if session.state.swap_board_lanes(from_lane, to_lane).is_ok() {
                session.dirty = true;
            }
        }
        (
            CardZone::BoardUnit {
                lane: from_lane,
                stack_idx,
            },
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
            DragDropPreview::InLaneReorder {
                lane: target_lane,
                to_edge,
            },
        ) if lane == target_lane => {
            if session
                .state
                .move_board_card(lane, stack_idx, lane, to_edge)
                .is_ok()
            {
                session.dirty = true;
            }
        }
        (CardZone::BoardLaneAura { .. }, DragDropPreview::LaneAura(lane)) => {
            if let Some(armed_idx) = find_armed_aura_idx(session, drag.instance_id)
                && session.state.move_armed_aura(armed_idx, lane).is_ok()
            {
                session.dirty = true;
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// 3D Spring Physics, Real 3D Card Flip, Related Zoom Cards & Reorder Displacement
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn animate_tabletop_cards(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<TabletopSession>,
    mut cards: Query<
        (Entity, &mut TableCard, &mut Transform),
        (Without<TabletopCardShadow>, Without<RelatedZoomCard>),
    >,
    mut related_cards: Query<
        (&mut RelatedZoomCard, &mut Transform),
        (Without<TabletopCardShadow>, Without<TableCard>),
    >,
    mut shadows: Query<&mut Transform, With<TabletopCardShadow>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut sockets: Query<(&TabletopSocket, &mut Visibility)>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
) {
    let dt = time.delta_secs().min(0.05);
    let smooth_pos = 1.0 - (-18.0 * dt).exp();
    let smooth_tilt = 1.0 - (-15.0 * dt).exp();
    let smooth_flip = 1.0 - (-14.0 * dt).exp();

    let Some(exp) = session.state.expedition.as_ref() else {
        return;
    };

    let hand_count = session.hand_order.len();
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

    let show_sockets = session.board_sockets_visible();
    for (sock, mut vis) in &mut sockets {
        *vis = if show_sockets {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let mut glow = 0.0_f32;
        if let SocketKind::YouLane(lane) = sock.kind {
            match active_preview {
                Some(
                    DragDropPreview::LaneStack { lane: l, .. }
                    | DragDropPreview::LaneAura(l)
                    | DragDropPreview::InLaneReorder { lane: l, .. },
                ) if l == lane => glow = 1.0,
                Some(DragDropPreview::LaneSwap { to_lane, .. }) if to_lane == lane => glow = 1.0,
                // Dragging a Team Aura over your row lights ALL 5 lanes together as one team!
                Some(DragDropPreview::TeamAura) => glow = 0.85,
                _ => {}
            }
        }
        if let Some(mat) = socket_mats.get_mut(&sock.mat) {
            mat.params.z += (glow - mat.params.z) * smooth_pos;
        }
    }

    let has_related = !related_cards.is_empty();
    let cursor = session.cursor_design;
    let card_back = session.card_back_tex.clone();
    let mut to_despawn: Vec<(Entity, Entity)> = Vec::new();

    for (ent, mut card, mut tf) in &mut cards {
        if card.zone == CardZone::Dismissed
            && let Some(prev_ttl) = card.dismiss_ttl
        {
            let next_ttl = prev_ttl - dt;
            card.dismiss_ttl = Some(next_ttl);
            let target_pos = card.dismiss_target;
            let step = 1.0 - (-12.0 * dt).exp();
            card.pos = card.pos.lerp(target_pos, step);
            card.scale += (0.55 - card.scale) * step;
            card.rot_z += (-0.25 - card.rot_z) * step;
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

        // Smooth 3D card flip (swap Card Back <-> Card Front cleanly at edge-on 0.5!)
        let target_flip = if card.face_down { 1.0 } else { 0.0 };
        card.flip_progress += (target_flip - card.flip_progress) * smooth_flip;
        if (card.flip_progress - target_flip).abs() < 0.004 {
            card.flip_progress = target_flip;
        }
        let want_back = card.flip_progress > 0.5;
        if want_back != card.showing_back {
            card.showing_back = want_back;
            if let Some(mat) = surface_mats.get_mut(&card.mat) {
                mat.face_texture = if want_back {
                    card_back.clone()
                } else {
                    card.front_texture.clone()
                };
            }
        }

        let is_inspected = session.inspected == Some(ent);
        let is_dragging = dragging_ent == Some(ent);
        let is_hovered = session.hovered == Some(ent) && dragging_ent.is_none() && !is_inspected;

        let (mut target_pos, mut target_z, mut target_scale, target_rot) = if is_inspected {
            let cx = if has_related { 735.0 } else { DESIGN_W * 0.5 };
            (Vec2::new(cx, 475.0), INSPECT_Z, INSPECT_SCALE, 0.0)
        } else if is_dragging {
            let drag = active_drag.as_ref().unwrap();
            let pos = drag.cursor + drag.grab_offset * 0.22;
            (pos, DRAG_Z, 0.96, 0.0)
        } else {
            compute_rest_pose(
                card.zone,
                hand_count,
                &lane_unit_counts,
                &lane_aura_counts,
                team_aura_len,
                hovered_hand_idx,
                hovered_lane_stack,
                hovered_team_stack,
                is_hovered,
                active_drag.as_ref(),
                active_preview,
            )
        };

        // Celebratory pop during mid-flip
        let flip_arc = (card.flip_progress * std::f32::consts::PI).sin();
        target_z += flip_arc * 0.9;
        target_scale += flip_arc * 0.12;

        if is_hovered && matches!(card.zone, CardZone::SealedPack { .. }) {
            target_pos.y -= 18.0;
            target_z = HOVER_Z;
            target_scale = PACK_HOVER_SCALE;
        } else if is_hovered && matches!(card.zone, CardZone::PackReveal(_)) {
            target_pos.y -= 20.0;
            target_z = HOVER_Z;
            target_scale = REVEAL_HOVER_SCALE;
        }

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

        let inst_vel = if dt > 1e-4 {
            (card.pos - prev_pos) / dt
        } else {
            Vec2::ZERO
        };
        card.vel = card.vel.lerp(inst_vel, smooth_tilt);

        let desired_tilt = if is_dragging {
            Vec2::new(
                (card.vel.x / 950.0).clamp(-1.0, 1.0),
                (card.vel.y / 950.0).clamp(-1.0, 1.0),
            )
        } else if is_inspected || is_hovered {
            let hw = (LANE_W * card.scale * 0.5).max(1.0);
            let hh = (LANE_H * card.scale * 0.5).max(1.0);
            let rel = Vec2::new(
                ((cursor.x - card.pos.x) / hw).clamp(-1.0, 1.0),
                ((cursor.y - card.pos.y) / hh).clamp(-1.0, 1.0),
            );
            let strength = if is_inspected { 0.82 } else { 0.65 };
            rel * strength
        } else {
            Vec2::ZERO
        };
        card.tilt = card.tilt.lerp(desired_tilt, smooth_tilt);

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

    // Animate Related 3D Cards sliding cleanly beside the zoomed card!
    for (mut rel, mut tf) in &mut related_cards {
        let base_x = if rel.total_related == 1 {
            1165.0
        } else {
            1135.0 + rel.slot_idx as f32 * 315.0
        };
        let target_pos = Vec2::new(base_x, 475.0);
        let target_z = INSPECT_Z - 0.12 - rel.slot_idx as f32 * 0.06;
        let target_scale = if rel.total_related == 1 {
            RELATED_SCALE
        } else {
            1.14
        };
        rel.pos = rel.pos.lerp(target_pos, smooth_pos);
        rel.z += (target_z - rel.z) * smooth_pos;
        rel.scale += (target_scale - rel.scale) * smooth_pos;

        let hw = (LANE_W * rel.scale * 0.5).max(1.0);
        let hh = (LANE_H * rel.scale * 0.5).max(1.0);
        let desired_tilt = Vec2::new(
            ((cursor.x - rel.pos.x) / hw).clamp(-1.0, 1.0) * 0.45,
            ((cursor.y - rel.pos.y) / hh).clamp(-1.0, 1.0) * 0.45,
        );
        rel.tilt = rel.tilt.lerp(desired_tilt, smooth_tilt);

        let wxy = to_world_at(rel.pos, rel.z);
        let comp = (CAM_Z - rel.z) / CAM_Z;
        tf.translation = Vec3::new(wxy.x, wxy.y, rel.z);
        tf.scale = Vec3::splat(rel.scale * comp);
        tf.rotation = Quat::from_euler(EulerRot::YXZ, rel.tilt.x * 0.22, rel.tilt.y * 0.22, 0.0);

        if let Some(mat) = surface_mats.get_mut(&rel.mat) {
            mat.state.x = rel.tilt.x;
            mat.state.y = rel.tilt.y;
            mat.state.z = 0.7;
        }
        if let Ok(mut stf) = shadows.get_mut(rel.shadow) {
            let sxy = to_world_at(rel.pos + Vec2::new(34.0, 44.0), SHADOW_Z);
            let sc = (CAM_Z - SHADOW_Z) / CAM_Z;
            stf.translation = Vec3::new(sxy.x, sxy.y, SHADOW_Z);
            stf.scale = Vec3::splat(rel.scale * 1.08 * sc);
        }
        if let Some(smat) = shadow_mats.get_mut(&rel.shadow_mat) {
            smat.params.x = 0.34;
            smat.params.y = 0.26;
        }
    }

    for (ent, shadow) in to_despawn {
        commands.entity(shadow).despawn();
        commands.entity(ent).despawn();
    }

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
    team_aura_len: usize,
    hovered_hand_idx: Option<usize>,
    hovered_lane_stack: Option<usize>,
    hovered_team_stack: bool,
    is_hovered: bool,
    active_drag: Option<&ActiveDrag>,
    active_preview: Option<DragDropPreview>,
) -> (Vec2, f32, f32, f32) {
    match zone {
        CardZone::SealedPack { idx, total } => {
            let x = sealed_pack_x(idx, total);
            (
                Vec2::new(x, PACK_Y),
                REST_Z + 0.10 + idx as f32 * 0.02,
                PACK_SCALE,
                0.0,
            )
        }

        CardZone::PackReveal(i) => {
            let x = REVEAL_XS[i.min(4)];
            let offset = i as f32 - 2.0;
            let y = REVEAL_Y + offset * offset * 6.0;
            let rot = -offset * 0.022;
            (Vec2::new(x, y), REST_Z + 0.10 + i as f32 * 0.02, REVEAL_SCALE, rot)
        }

        CardZone::Hand(idx) => {
            // Live gap opening while dragging any card (Unit or Aura) across the unified Hand!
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
                pos.y = HAND_HOVER_Y;
                rot = 0.0;
                z = HOVER_Z;
                scale = HAND_HOVER_SCALE;
            } else if let Some(h) = hovered_hand_idx {
                let diff = idx as isize - h as isize;
                if diff != 0 {
                    let dist = diff.unsigned_abs() as f32;
                    let push = 62.0 / (1.0 + 0.55 * (dist - 1.0));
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

            match active_preview {
                Some(DragDropPreview::LaneSwap { from_lane, to_lane }) if lane == to_lane => {
                    x = LANE_XS[from_lane];
                    z += 0.20;
                }
                Some(DragDropPreview::LaneStack { lane: l, edge }) if l == lane => match edge {
                    StackEdge::Above => y -= 36.0,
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

            if is_hovered {
                z = HOVER_Z;
                scale = if depth_behind > 0 { 1.02 } else { 0.96 };
                y -= if depth_behind > 0 { 18.0 } else { 8.0 };
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::BoardLaneAura { lane, aura_idx } => {
            // ALWAYS tuck into the lower aura lip below the lane socket (even on empty lanes!)
            // so empty unit sockets remain unmistakably open for Units!
            let expanded = hovered_lane_stack == Some(lane);
            let peek = if expanded {
                AURA_PEEK_EXPAND
            } else {
                AURA_PEEK_REST
            };
            let x = LANE_XS[lane];
            let mut y = YOU_LANE_Y + (aura_idx as f32 + 1.0) * peek;
            let mut z = REST_Z - 0.06 - aura_idx as f32 * 0.03;
            let mut scale = LANE_SCALE;

            if matches!(active_preview, Some(DragDropPreview::LaneAura(l)) if l == lane) {
                y += 38.0;
            }
            if is_hovered {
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

            if matches!(active_preview, Some(DragDropPreview::TeamAura)) {
                y += 38.0;
            }
            if is_hovered {
                x += 34.0;
                z = HOVER_Z;
                scale = 1.08;
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::Dismissed => (Vec2::new(DESIGN_W * 0.5, -260.0), REST_Z - 0.1, 0.6, -0.25),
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
    let depth_comp = (CAM_Z - card.z) / CAM_Z;
    tf.translation = Vec3::new(world_xy.x, world_xy.y, card.z);
    tf.scale = Vec3::splat(card.scale * depth_comp);

    // Real 3D Y-axis card flip (0 -> PI -> mirrored smoothly back to 0 when showing_back swaps)
    let flip_angle = if card.showing_back {
        (1.0 - card.flip_progress) * std::f32::consts::PI
    } else {
        card.flip_progress * std::f32::consts::PI
    };
    let max_tilt = 0.26_f32;
    let rot_y = card.tilt.x * max_tilt + flip_angle;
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
        let flip_w = (flip_angle.cos().abs()).max(0.12);
        stf.translation = Vec3::new(sxy.x, sxy.y, SHADOW_Z);
        stf.scale = Vec3::new(
            card.scale * (1.0 + lift * 0.04) * s_depth * flip_w,
            card.scale * (1.0 + lift * 0.04) * s_depth,
            1.0,
        );
        stf.rotation = Quat::from_rotation_z(card.rot_z);
    }
    if let Some(smat) = shadow_mats.get_mut(&card.shadow_mat) {
        let lift = (card.z - REST_Z).max(0.0);
        smat.params.x = (0.16 + lift * 0.08).clamp(0.14, 0.45);
        smat.params.y = (0.44 - lift * 0.06).clamp(0.18, 0.48);
    }
}

// ---------------------------------------------------------------------------
// Context Action Buttons (Open Pack / Flip All / Add to Hand / Zoom Actions) & HUD
// ---------------------------------------------------------------------------

fn spawn_pill_button(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    action: TabletopButton,
    center_x: f32,
    top_y: f32,
    width: f32,
    primary: bool,
) {
    parent
        .spawn((
            Button,
            TabletopActionButton(action),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(center_x - width * 0.5),
                top: Val::Px(top_y),
                width: Val::Px(width),
                height: Val::Px(42.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(if primary { 1.5 } else { 1.0 })),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(if primary { BTN_HOVER_BG } else { BTN_BG }),
            BorderColor::all(if primary { BRASS_HI } else { BRASS_DIM }),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                fonts.font(&fonts.serif_bold, 17.0),
                TextColor(if primary { BRASS_HI } else { PARCHMENT }),
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn sync_context_buttons_and_hud(
    mut commands: Commands,
    mut session: ResMut<TabletopSession>,
    fonts: Res<CardFonts>,
    cards: Query<&TableCard>,
    related_cards: Query<&RelatedZoomCard>,
    btn_root_q: Query<Entity, With<ContextButtonsRoot>>,
    children_q: Query<&Children>,
    mut stats_bar_q: Query<&mut Visibility, With<TabletopTopStatsBar>>,
    mut hp_q: Query<
        &mut Text,
        (
            With<TabletopHpText>,
            Without<TabletopBudgetText>,
            Without<TabletopPromptTitle>,
            Without<TabletopPromptSub>,
            Without<TabletopToastText>,
        ),
    >,
    mut budget_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<TabletopBudgetText>,
            Without<TabletopHpText>,
            Without<TabletopPromptTitle>,
            Without<TabletopPromptSub>,
            Without<TabletopToastText>,
        ),
    >,
    mut title_q: Query<
        &mut Text,
        (
            With<TabletopPromptTitle>,
            Without<TabletopHpText>,
            Without<TabletopBudgetText>,
            Without<TabletopPromptSub>,
            Without<TabletopToastText>,
        ),
    >,
    mut sub_q: Query<
        &mut Text,
        (
            With<TabletopPromptSub>,
            Without<TabletopHpText>,
            Without<TabletopBudgetText>,
            Without<TabletopPromptTitle>,
            Without<TabletopToastText>,
        ),
    >,
    mut toast_q: Query<
        &mut Text,
        (
            With<TabletopToastText>,
            Without<TabletopHpText>,
            Without<TabletopBudgetText>,
            Without<TabletopPromptTitle>,
            Without<TabletopPromptSub>,
        ),
    >,
) {
    let Some(exp) = session.state.expedition.as_ref() else {
        return;
    };

    if let Ok(mut vis) = stats_bar_q.single_mut() {
        *vis = if session.board_sockets_visible() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut t) = hp_q.single_mut() {
        t.0 = format!("HP  {} / {}", exp.hp, exp.max_hp);
    }
    if let Ok((mut t, mut col)) = budget_q.single_mut() {
        let used = exp.tabletop_budget_used(&session.defs);
        let limit = exp.tier_budget();
        t.0 = format!("Board  {used} / {limit} Tier");
        col.0 = if used >= limit { PARCHMENT } else { BRASS };
    }

    if let (Ok(mut title), Ok(mut sub)) = (title_q.single_mut(), sub_q.single_mut()) {
        match &session.stage {
            TabletopStage::PacksSealed => {
                let rem = session.sealed_packs.len();
                title.0 = if rem == 2 {
                    "Open Your Starter Packs".to_string()
                } else {
                    "Open Your Second Pack".to_string()
                };
                sub.0 = "Click a sealed pack to tear it open · 4 Units + 1 Aura per pack".to_string();
            }
            TabletopStage::PackRevealing { pack, flipped, .. } => {
                let revealed = flipped.iter().filter(|&&f| f).count();
                title.0 = format!("Starter Pack {}  ({revealed} / 5)", pack.pack_num);
                sub.0 = if revealed < 5 {
                    "Click or sweep across cards to flip them · Click any revealed card to inspect"
                        .to_string()
                } else {
                    "Click any card to inspect its referenced Auras or Tokens · Add all 5 to your hand"
                        .to_string()
                };
            }
            TabletopStage::ExpeditionTable => {
                title.0 = "Your Expedition Table".to_string();
                sub.0 = "Drag Units & Auras freely · Team Auras apply over your row · Click any card to inspect · R for new packs".to_string();
            }
        }
    }

    if let Ok(mut toast) = toast_q.single_mut() {
        toast.0 = session
            .toast
            .as_ref()
            .map(|(m, _)| m.clone())
            .unwrap_or_default();
    }

    // Rebuild dynamic context buttons ONLY when stage/zoom/flip state changes
    if !session.buttons_dirty {
        return;
    }
    session.buttons_dirty = false;

    let Ok(root_ent) = btn_root_q.single() else {
        return;
    };
    if let Ok(children) = children_q.get(root_ent) {
        for c in children.iter() {
            commands.entity(c).despawn();
        }
    }

    commands.entity(root_ent).with_children(|parent| {
        // 1. Zoom overlay action buttons (takes priority while inspecting!)
        if let Some(insp_ent) = session.inspected {
            let has_rel = !related_cards.is_empty();
            let cx = if has_rel { 735.0 } else { DESIGN_W * 0.5 };
            let can_return = cards.get(insp_ent).is_ok_and(|tc| {
                matches!(
                    tc.zone,
                    CardZone::BoardUnit { .. }
                        | CardZone::BoardLaneAura { .. }
                        | CardZone::TeamAura(_)
                )
            });

            if has_rel {
                parent.spawn((
                    Text::new("REFERENCED CARD"),
                    fonts.font(&fonts.serif_bold, 13.0),
                    TextColor(BRASS),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(1095.0),
                        top: Val::Px(232.0),
                        ..default()
                    },
                ));
            }

            if can_return {
                spawn_pill_button(
                    parent,
                    &fonts,
                    "Return to Hand",
                    TabletopButton::ZoomReturnToHand,
                    cx - 92.0,
                    782.0,
                    174.0,
                    true,
                );
                spawn_pill_button(
                    parent,
                    &fonts,
                    "Close",
                    TabletopButton::ZoomClose,
                    cx + 92.0,
                    782.0,
                    136.0,
                    false,
                );
            } else {
                spawn_pill_button(
                    parent,
                    &fonts,
                    "Close",
                    TabletopButton::ZoomClose,
                    cx,
                    782.0,
                    150.0,
                    false,
                );
            }
            return;
        }

        // 2. Booster stage buttons
        match &session.stage {
            TabletopStage::PacksSealed => {
                let total = session.sealed_packs.len();
                for (idx, pack) in session.sealed_packs.iter().enumerate() {
                    let x = sealed_pack_x(idx, total);
                    let label = format!("Open Pack {}", pack.pack_num);
                    spawn_pill_button(
                        parent,
                        &fonts,
                        &label,
                        TabletopButton::OpenPack(idx),
                        x,
                        PACK_Y + 236.0,
                        186.0,
                        true,
                    );
                }
            }
            TabletopStage::PackRevealing { flipped, .. } => {
                let all_flipped = flipped.iter().all(|&f| f);
                if all_flipped {
                    let label = if session.sealed_packs.is_empty() {
                        "Take Cards & Begin"
                    } else {
                        "Add to Hand"
                    };
                    spawn_pill_button(
                        parent,
                        &fonts,
                        label,
                        TabletopButton::TakeRevealedPack,
                        DESIGN_W * 0.5,
                        664.0,
                        240.0,
                        true,
                    );
                } else {
                    spawn_pill_button(
                        parent,
                        &fonts,
                        "Flip All  (Space)",
                        TabletopButton::FlipAll,
                        DESIGN_W * 0.5,
                        664.0,
                        204.0,
                        true,
                    );
                }
            }
            TabletopStage::ExpeditionTable => {}
        }
    });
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
    mut cards: Query<(Entity, &mut TableCard)>,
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
        // 0: Fresh launch — 2 sealed 3D Booster Packs on quiet walnut table (zero empty board sockets!)
        0 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("01_packs_sealed.png")));
            runner.step = 1;
            runner.wait = 12;
        }
        // 1: Open Pack 1 -> 5 face-down 3D cards, flip first 3 to show back + flipped fronts!
        1 => {
            session.open_sealed_pack(0);
            runner.step = 2;
            runner.wait = 24;
        }
        2 => {
            for i in [0, 1, 2] {
                session.flip_pack_card(i);
                for (_, mut tc) in &mut cards {
                    if tc.zone == CardZone::PackReveal(i) {
                        tc.face_down = false;
                    }
                }
            }
            runner.step = 3;
            runner.wait = 26;
        }
        // 3: Capture half-flipped booster pack (3 flipped fronts + 2 archival brass card backs!)
        3 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("02_pack_flip.png")));
            runner.step = 4;
            runner.wait = 12;
        }
        // 4: Flip rest, take Pack 1 & Pack 2 -> 10 cards in unified Fanned 3D Hand on Expedition Table!
        4 => {
            for i in 0..5 {
                session.flip_pack_card(i);
            }
            session.take_revealed_pack();
            session.open_sealed_pack(0);
            for i in 0..5 {
                session.flip_pack_card(i);
            }
            session.take_revealed_pack();
            move_cursor_design(&mut window, Vec2::new(100.0, 100.0));
            runner.step = 5;
            runner.wait = 34;
        }
        // 5: 10-card Unified Fanned Hand (8 Units + 2 Auras together!) on clean Expedition Table
        5 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("03_unified_hand_10.png")));
            runner.step = 6;
            runner.wait = 12;
        }
        // 6: Hover a card near the very bottom edge (y = 1040) to prove zero oscillation & crisp pop-up!
        6 => {
            move_cursor_design(&mut window, Vec2::new(HAND_CENTER_X + 60.0, 1040.0));
            runner.step = 7;
            runner.wait = 28;
        }
        7 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("04_hand_hover_steady.png")));
            runner.step = 8;
            runner.wait = 12;
        }
        // 8: Place 1 Unit + 1 Lane Aura on Lane 2, 1 Lane Aura on EMPTY Lane 4 (lower lip!), + Team Aura on row!
        8 => {
            let defs = session.defs.clone();
            // Place a Tier I unit on Lane 1
            if let Some(slot) = session.state.expedition.as_ref().and_then(|e| {
                e.hand.iter().position(|s| {
                    s.as_ref().is_some_and(|c| {
                        defs.iter()
                            .find(|d| d.name == c.card_id)
                            .is_some_and(|d| c.effective_tier_cost(d) == 1)
                    })
                })
            }) {
                let _ = session.state.place_from_hand(slot, 1, StackEdge::Above, &defs);
            }
            // Place the Lane Aura on EMPTY Lane 3 to verify bottom-lip placement (not centered like a unit!)
            if let Some(bi) = session
                .state
                .expedition
                .as_ref()
                .and_then(|e| e.aura_belt.iter().position(|a| a.is_lane_aura()))
            {
                let _ = session.state.arm_belt_aura(bi, Some(3));
            }
            // Place the Team Aura onto your team row
            if let Some(bi) = session
                .state
                .expedition
                .as_ref()
                .and_then(|e| e.aura_belt.iter().position(|a| !a.is_lane_aura()))
            {
                let _ = session.state.arm_belt_aura(bi, None);
            }
            session.dirty = true;
            move_cursor_design(&mut window, Vec2::new(100.0, 100.0));
            runner.step = 9;
            runner.wait = 32;
        }
        9 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("05_board_auras_clean.png")));
            runner.step = 10;
            runner.wait = 12;
        }
        // 10: Zoom a card with a referenced Aura/Token (e.g. Hexer/Knight/Druid/Dragon Egg) to verify Related 3D Card right beside it!
        10 => {
            let target = cards.iter().find_map(|(e, tc)| {
                if let CardKind::Unit { card_id, is_true, .. } = &tc.kind
                    && let Some(def) = session.def_named(card_id)
                    && !related_cards_for(def, *is_true).is_empty()
                {
                    return Some(e);
                }
                None
            });
            session.inspected = target;
            runner.step = 11;
            runner.wait = 30;
        }
        11 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("06_zoom_related.png")));
            runner.step = 12;
            runner.wait = 12;
        }
        _ => {
            exit.write(AppExit::Success);
        }
    }
}
