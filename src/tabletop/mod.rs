//! Physical 3D Tabletop (`src/tabletop/mod.rs`) — Slice 2.
//!
//! One continuous 16:9 3D walnut table (`CardSurfaceMaterial`, `DeskMaterial`, `ShadowMaterial`,
//! `SocketMaterial`, `TabletopCamera`) across the full core gameplay loop:
//!
//! 1. **Booster Opening** (`PacksSealed` → `PackRevealing`): 2 sealed 3D packs (`4 Units + 1 Aura`
//!    each = 10 cards) with real 3D Y-axis card flips.
//! 2. **Bottom-Up Fogged Map** (`MapSelecting`): 3-depth Slay-the-Spire horizon in the top half
//!    above your always-live 5-lane board & 10-card unified hand; hover inspects difficulty & bonus
//!    (no enemy unit spoilers); click commits & deals enemy 3D cards onto the top 5 lanes.
//! 3. **Battle Prep & Physical 3D Flying-Card Battle** (`BattlePrep` → `BattlePlaying`): counter-
//!    arrange Units & Model-2 persistent Auras, press `Fight` (`1× / 2×`), watch real 3D cards fly
//!    across the midline, collide with hit-flash & recoil, update live PWR/HP & Aura `×N` charges,
//!    shatter at `0`, and keep surviving battle-created Tokens & charged Auras on the table.
//! 4. **Post-Battle Pick 1 of 3** (`LootPicking`): 3 real 3D Loot cards on the top half (`Pick`
//!    buttons or drag-to-hand) → returns to the bottom-up fogged map 1 depth higher (or clean
//!    Extraction / Wipe summary in `RunFinished`).

mod battle_anim;
mod map_ui;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use bevy::{
    app::AppExit,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    battle::{AuraScope, Side},
    card_ui::{CardArtEngine, CardFonts, CardPrintStyle, CopiedIdea},
    cards::{AuraId, AuraKind, CardDef, Effect, Token, aura, token_card},
    layout::{self, CAM_Z, DESIGN_H, DESIGN_W, LANES, LANE_H, LANE_W, PX_PER_UNIT, to_world_at},
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    outworld::{
        AuraPlacement, BoosterPack, CardInstance, CardInstanceId, CardMark, DraftOffer, NodeId,
        NodeKind, OutworldState, Rarity, StackEdge, all_playable_defs, aura_default_charges,
        aura_tier_cost, encounter_enemy_hp,
    },
    outworld_ui::AppMode,
};

use battle_anim::{BattlePlayback, enemy_aura_instance_id, enemy_unit_instance_id};
use map_ui::{MapNodeHoverTarget, spawn_bottom_up_map, spawn_run_summary_card};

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
const ENEMY_TEAM_FLANK_Y: f32 = 232.0;
const TEAM_FLANK_SCALE: f32 = 0.80;

/// Post-battle Pick-1-of-3 Loot cards in the top half of the walnut table
const LOOT_XS: [f32; 3] = [640.0, 960.0, 1280.0];
const LOOT_Y: f32 = 192.0;
const LOOT_SCALE: f32 = 0.72;
const LOOT_HOVER_SCALE: f32 = 0.90;

/// Floating HP banner positions (used as FaceStrike collision targets!)
const YOU_HP_POS: Vec2 = Vec2::new(220.0, 50.0);
const ENEMY_HP_POS: Vec2 = Vec2::new(1720.0, 200.0);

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
                    tick_battle_playback,
                    reconcile_tabletop_cards,
                    reconcile_related_zoom_cards,
                    animate_tabletop_cards,
                    sync_battle_popups,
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
    /// Bottom-up fogged 3-depth map in top half + live 5-lane board & unified hand below.
    MapSelecting,
    /// Selected battle node committed: enemy 3D cards revealed on top 5 lanes (or `?` for Shadow) +
    /// live player board below + `Fight` button.
    BattlePrep,
    /// Physical 3D flying-card combat playback right on the same walnut table.
    BattlePlaying,
    /// Victory! 3 real 3D Loot cards (`Pick 1 of 3`) on top half + surviving board & hand below.
    LootPicking,
    /// Extraction / Champion Victory / Wipe summary card + `New Run`.
    RunFinished,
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
struct TabletopDepthInkText;

#[derive(Component)]
struct TabletopTopStatsBar;

#[derive(Component)]
struct TabletopEnemyHpPill;

#[derive(Component)]
struct TabletopEnemyHpText;

#[derive(Component)]
struct TabletopToastText;

#[derive(Component)]
struct ContextButtonsRoot;

#[derive(Component)]
struct BattlePopupsRoot;

#[derive(Component)]
pub(crate) struct TabletopActionButton(pub(crate) TabletopButton);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabletopButton {
    NewPacks,
    OpenPack(usize),
    FlipAll,
    TakeRevealedPack,
    ZoomReturnToHand,
    ZoomClose,
    SelectMapNode(NodeId),
    Fight,
    ToggleSpeed,
    SkipBattle,
    PickLoot(usize),
    SkipLoot,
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
        pwr: i32,
        hp: i32,
        pwr_buffed: bool,
        copied_from: Option<String>,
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
    EnemyUnit { lane: usize, stack_idx: usize },
    EnemyLaneAura { lane: usize, aura_idx: usize },
    EnemyTeamAura(usize),
    LootOffer(usize),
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
    LootToHand { offer_idx: usize, target_pos: usize },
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

type UnitTexKey = (
    String,
    Rarity,
    bool,
    Option<CardMark>,
    i32,
    i32,
    bool,
    Option<String>,
);

#[derive(Resource)]
struct TabletopSession {
    state: OutworldState,
    defs: Vec<CardDef>,
    seed: u64,
    stage: TabletopStage,
    sealed_packs: Vec<BoosterPack>,
    /// Unified visual order for ALL unplayed cards in the bottom fanned hand (Units + Auras!).
    hand_order: Vec<CardInstanceId>,
    /// Persistent Entity per CardInstanceId (packs & synthetic combat/enemy cards use high bases).
    entities: HashMap<CardInstanceId, Entity>,
    card_back_tex: Handle<Image>,
    pack_textures: HashMap<u8, Handle<Image>>,
    unit_textures: HashMap<UnitTexKey, Handle<Image>>,
    aura_textures: HashMap<(AuraId, Option<u32>), Handle<Image>>,
    token_textures: HashMap<(String, i32, i32), Handle<Image>>,
    hovered: Option<Entity>,
    hovered_map_node: Option<NodeId>,
    inspected: Option<Entity>,
    inspected_related_for: Option<Entity>,
    drag: Option<ActiveDrag>,
    cursor_design: Vec2,
    speed_2x: bool,
    playback: Option<BattlePlayback>,
    toast: Option<(String, f32)>,
    dirty: bool,
    buttons_dirty: bool,
}

const PACK_ID_BASE: CardInstanceId = u64::MAX - 64;

impl TabletopSession {
    fn new(seed: u64, card_back_tex: Handle<Image>) -> Self {
        let defs = all_playable_defs();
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
            hovered_map_node: None,
            inspected: None,
            inspected_related_for: None,
            drag: None,
            cursor_design: Vec2::new(DESIGN_W * 0.5, DESIGN_H * 0.5),
            speed_2x: false,
            playback: None,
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
        self.hovered_map_node = None;
        self.inspected = None;
        self.drag = None;
        self.playback = None;
        self.toast = Some(("2 fresh starter packs dealt".into(), 2.0));
        self.dirty = true;
        self.buttons_dirty = true;
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), 2.6));
    }

    fn def_named(&self, name: &str) -> Option<&CardDef> {
        self.defs.iter().find(|d| d.name == name)
    }

    fn effective_stats_for(&self, card: &CardInstance) -> (i32, i32) {
        self.def_named(&card.card_id)
            .map(|d| card.effective_stats(d))
            .unwrap_or((1, 1))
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
        let prev = std::mem::replace(&mut self.stage, TabletopStage::MapSelecting);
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
            self.stage = TabletopStage::MapSelecting;
            self.set_toast("10 cards in hand — pick a Depth 1 battle or arrange your board");
        } else {
            self.stage = TabletopStage::PacksSealed;
        }
        self.hovered = None;
        self.hovered_map_node = None;
        self.inspected = None;
        self.dirty = true;
        self.buttons_dirty = true;
    }

    fn select_map_node(&mut self, node_id: NodeId) {
        if self.stage != TabletopStage::MapSelecting {
            return;
        }
        match self.state.choose_node(node_id) {
            Ok(()) => {
                self.hovered = None;
                self.hovered_map_node = None;
                self.inspected = None;
                self.drag = None;
                if self.state.expedition.is_none() {
                    // Exit Gate completed safe extraction!
                    self.stage = TabletopStage::RunFinished;
                    self.set_toast("Extracted safely! All surviving cards banked.");
                } else {
                    let is_shadow = self
                        .state
                        .expedition
                        .as_ref()
                        .and_then(|e| e.current_map_node())
                        .is_some_and(|n| n.kind.is_hidden());
                    self.stage = TabletopStage::BattlePrep;
                    if is_shadow {
                        self.set_toast("Shadow opponent engaged — arrange your board, then Fight!");
                    } else {
                        self.set_toast("Enemy revealed — counter-arrange your lanes, then Fight!");
                    }
                }
                self.dirty = true;
                self.buttons_dirty = true;
            }
            Err(e) => self.set_toast(format!("{e}")),
        }
    }

    fn start_battle(&mut self) {
        if self.stage != TabletopStage::BattlePrep {
            return;
        }
        let Some(exp) = self.state.expedition.as_ref() else {
            return;
        };
        if exp.board_card_count() == 0 {
            self.set_toast("Place at least 1 Unit on your board before fighting!");
            return;
        }
        let used = exp.tabletop_budget_used(&self.defs);
        let limit = exp.tier_budget();
        if used > limit {
            self.set_toast(format!(
                "Over Tier Budget ({used} / {limit}) — drag a card back to hand first"
            ));
            return;
        }
        let Some(node) = exp.current_map_node().cloned() else {
            return;
        };
        let Some(encounter) = node.kind.encounter().cloned() else {
            return;
        };
        let enemy_max_hp = encounter_enemy_hp(&node.kind);
        let was_shadow = node.kind.is_hidden();

        // Compute deterministic battle & post-battle persistence on a clone so the live table
        // keeps exact pre-fight cards while 3D flying-card combat plays out!
        let mut post_state = self.state.clone();
        match post_state.fight_tabletop_node(&self.defs) {
            Ok(report) => {
                let pb = BattlePlayback::start(
                    &self.state,
                    post_state,
                    report,
                    &encounter,
                    enemy_max_hp,
                    was_shadow,
                    &[],
                    &self.defs,
                );
                self.playback = Some(pb);
                self.stage = TabletopStage::BattlePlaying;
                self.hovered = None;
                self.inspected = None;
                self.drag = None;
                self.dirty = true;
                self.buttons_dirty = true;
            }
            Err(e) => self.set_toast(format!("{e}")),
        }
    }

    fn finish_battle_playback(&mut self) {
        let Some(pb) = self.playback.take() else {
            return;
        };
        let report = pb.report;
        self.state = pb.committed_state;
        self.sync_hand_order();
        self.hovered = None;
        self.hovered_map_node = None;
        self.inspected = None;
        self.drag = None;

        if self.state.expedition.is_none() {
            // Wiped or Champion defeated & extracted!
            self.stage = TabletopStage::RunFinished;
            if report.wiped {
                self.set_toast("Your expedition fell in battle.");
            } else {
                self.set_toast("Champion defeated! Run complete.");
            }
        } else {
            let has_offers = self
                .state
                .expedition
                .as_ref()
                .is_some_and(|e| !e.reward_offers.is_empty());
            if has_offers {
                self.stage = TabletopStage::LootPicking;
                let ink_msg = if report.bonus_ink > 0 {
                    format!(" · +{} Ink", report.bonus_ink)
                } else {
                    String::new()
                };
                self.set_toast(format!("Victory{ink_msg} — Pick 1 of 3 cards!"));
            } else {
                let _ = self.state.skip_tabletop_reward();
                self.stage = TabletopStage::MapSelecting;
            }
        }
        self.dirty = true;
        self.buttons_dirty = true;
    }

    fn pick_loot_offer(&mut self, offer_idx: usize, hand_target_pos: Option<usize>) {
        if self.stage != TabletopStage::LootPicking {
            return;
        }
        match self.state.claim_tabletop_reward(offer_idx) {
            Ok(claimed) => {
                let claimed_id = match &claimed {
                    DraftOffer::Unit(c) => c.id,
                    DraftOffer::Aura(a) => a.id,
                };
                self.sync_hand_order();
                if let Some(pos) = hand_target_pos {
                    self.move_in_hand_order(claimed_id, pos);
                }
                self.stage = TabletopStage::MapSelecting;
                self.hovered = None;
                self.hovered_map_node = None;
                self.inspected = None;
                self.drag = None;
                let next_d = self
                    .state
                    .expedition
                    .as_ref()
                    .and_then(|e| e.current_map_node())
                    .map(|n| n.depth + 1)
                    .unwrap_or(2);
                self.set_toast(format!("Card added to hand — choose your Depth {next_d} path"));
                self.dirty = true;
                self.buttons_dirty = true;
            }
            Err(e) => self.set_toast(format!("{e} — place a card on your board or Skip Loot")),
        }
    }

    fn skip_loot(&mut self) {
        if self.stage != TabletopStage::LootPicking {
            return;
        }
        if self.state.skip_tabletop_reward().is_ok() {
            self.stage = TabletopStage::MapSelecting;
            self.hovered = None;
            self.hovered_map_node = None;
            self.inspected = None;
            self.drag = None;
            self.dirty = true;
            self.buttons_dirty = true;
        }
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

    fn player_sockets_visible(&self) -> bool {
        matches!(
            self.stage,
            TabletopStage::MapSelecting
                | TabletopStage::BattlePrep
                | TabletopStage::BattlePlaying
                | TabletopStage::LootPicking
        )
    }

    fn enemy_sockets_visible(&self) -> bool {
        matches!(
            self.stage,
            TabletopStage::BattlePrep | TabletopStage::BattlePlaying
        )
    }

    fn can_arrange_board(&self) -> bool {
        matches!(
            self.stage,
            TabletopStage::MapSelecting | TabletopStage::BattlePrep
        )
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
                    out.push(RelatedCardRef::Aura(aura, aura_default_charges(aura)));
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
        ("armor", AuraId::Armor, aura_default_charges(AuraId::Armor)),
        ("vengeance", AuraId::Vengeance, aura_default_charges(AuraId::Vengeance)),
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
                bar.spawn((
                    Text::new("·"),
                    fonts.font(&fonts.serif_bold, 17.0),
                    TextColor(MUTED),
                ));
                bar.spawn((
                    Text::new("D1 · 0 Ink"),
                    fonts.font(&fonts.serif_bold, 16.0),
                    TextColor(PARCHMENT),
                    TabletopDepthInkText,
                ));
            });

            // Right-flank Enemy HP pill (visible during BattlePrep & BattlePlaying)
            root.spawn((
                TabletopEnemyHpPill,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(1612.0),
                    top: Val::Px(176.0),
                    width: Val::Px(216.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(Color::srgba(0.86, 0.30, 0.24, 0.65)),
                Visibility::Hidden,
            ))
            .with_children(|pill| {
                pill.spawn((
                    Text::new("Enemy HP  10 / 10"),
                    fonts.font(&fonts.serif_bold, 18.0),
                    TextColor(CRIMSON),
                    TabletopEnemyHpText,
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
                    Text::new("New Run  (R)"),
                    fonts.font(&fonts.serif_bold, 15.0),
                    TextColor(BRASS),
                ));
            });

            // Dynamic contextual buttons & bottom-up map root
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

            // Floating battle callouts (-2, BLOCKED, +1/+1, SHATTERED)
            root.spawn((
                BattlePopupsRoot,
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
// Battle Playback Tick & Floating Popups
// ---------------------------------------------------------------------------

fn tick_battle_playback(time: Res<Time>, mut session: ResMut<TabletopSession>) {
    if session.stage != TabletopStage::BattlePlaying {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let speed_2x = session.speed_2x;
    let mut dirty = false;
    let mut finished = false;
    if let Some(pb) = session.playback.as_mut() {
        dirty = pb.tick(
            dt,
            speed_2x,
            &LANE_XS,
            YOU_LANE_Y,
            ENEMY_SOCKET_Y,
            YOU_HP_POS,
            ENEMY_HP_POS,
        );
        finished = pb.finished;
    }
    if dirty {
        session.dirty = true;
    }
    if finished {
        session.finish_battle_playback();
    }
}

fn sync_battle_popups(
    mut commands: Commands,
    session: Res<TabletopSession>,
    fonts: Res<CardFonts>,
    root_q: Query<Entity, With<BattlePopupsRoot>>,
    children_q: Query<&Children>,
) {
    let Ok(root) = root_q.single() else {
        return;
    };
    if let Ok(children) = children_q.get(root) {
        for c in children.iter() {
            commands.entity(c).despawn();
        }
    }
    let Some(pb) = session.playback.as_ref() else {
        return;
    };
    if pb.popups.is_empty() {
        return;
    }
    commands.entity(root).with_children(|parent| {
        for p in &pb.popups {
            let alpha = (1.0 - (p.age / p.lifetime).powi(2)).clamp(0.0, 1.0);
            let mut col = p.color;
            col.set_alpha(alpha);
            parent
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(p.pos.x - 110.0),
                        top: Val::Px(p.pos.y - 18.0),
                        width: Val::Px(220.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.05, 0.04, 0.03, 0.80 * alpha)),
                ))
                .with_children(|pill| {
                    pill.spawn((
                        Text::new(&p.text),
                        fonts.font(&fonts.serif_bold, 20.0),
                        TextColor(col),
                    ));
                });
        }
    });
}

// ---------------------------------------------------------------------------
// Entity Reconciliation (Persistent 3D Card Entities — Zero Rebuild Jank)
// ---------------------------------------------------------------------------

fn bake_or_get_card_texture(
    session: &mut TabletopSession,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    kind: &CardKind,
) -> Option<Handle<Image>> {
    match kind {
        CardKind::SealedPack { pack_num } => {
            if let Some(t) = session.pack_textures.get(pack_num) {
                Some(t.clone())
            } else {
                let t = art.spawn_booster_pack(images, *pack_num);
                session.pack_textures.insert(*pack_num, t.clone());
                Some(t)
            }
        }
        CardKind::Unit {
            card_id,
            rarity,
            is_true,
            mark,
            pwr,
            hp,
            pwr_buffed,
            copied_from,
        } => {
            let key = (
                card_id.clone(),
                *rarity,
                *is_true,
                *mark,
                *pwr,
                *hp,
                *pwr_buffed,
                copied_from.clone(),
            );
            if let Some(existing) = session.unit_textures.get(&key) {
                return Some(existing.clone());
            }
            let def = session.def_named(card_id)?.clone();
            let copied = copied_from.as_deref().and_then(|src_name| {
                session.def_named(src_name).map(|src_def| CopiedIdea {
                    from: src_name.to_string(),
                    text: src_def.idea_text.to_string(),
                    inherited: true,
                })
            });
            let style = CardPrintStyle {
                rarity: *rarity,
                is_true: *is_true,
                mark: *mark,
                print_seed: 0,
            };
            let face = art.spawn_face_styled(
                images,
                &def,
                *pwr,
                *hp,
                *pwr_buffed,
                style,
                copied.as_ref(),
            );
            session.unit_textures.insert(key, face.image.clone());
            Some(face.image)
        }
        CardKind::Aura { aura_id, charges } => {
            let key = (*aura_id, *charges);
            if let Some(existing) = session.aura_textures.get(&key) {
                Some(existing.clone())
            } else {
                let tex = art.spawn_aura_face(images, aura(*aura_id), *charges);
                session.aura_textures.insert(key, tex.clone());
                Some(tex)
            }
        }
    }
}

fn unit_kind_from_instance(session: &TabletopSession, c: &CardInstance) -> CardKind {
    let (pwr, hp) = session.effective_stats_for(c);
    let copied_from = c
        .battle_token
        .as_ref()
        .and_then(|t| t.inherited_from.clone());
    CardKind::Unit {
        card_id: c.card_id.clone(),
        rarity: c.rarity,
        is_true: c.is_true,
        mark: c.mark,
        pwr,
        hp,
        pwr_buffed: false,
        copied_from,
    }
}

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

    if let Some(exp) = session.state.expedition.clone() {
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
                            kind: unit_kind_from_instance(&session, c),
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
        let aura_by_id: HashMap<CardInstanceId, _> =
            exp.aura_belt.iter().map(|a| (a.id, a)).collect();

        for (visual_idx, &id) in session.hand_order.iter().enumerate() {
            if let Some(card) = unit_by_id.get(&id) {
                let is_dual = session
                    .def_named(&card.card_id)
                    .is_some_and(CardDef::is_combined);
                desired.push(DesiredCard {
                    id,
                    kind: unit_kind_from_instance(&session, card),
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

        // 4. Board & Enemy Cards: during `BattlePlaying`, drive live from `pb.table`!
        if session.stage == TabletopStage::BattlePlaying
            && let Some(pb) = session.playback.as_ref()
        {
            for side in [Side::You, Side::Enemy] {
                #[allow(clippy::needless_range_loop)]
                for lane in 0..LANES {
                    for (stack_idx, &uid) in pb.table.stack(side, lane).iter().enumerate() {
                        let Some(vis) = pb.unit_visuals.get(&uid) else {
                            continue;
                        };
                        let is_dual = session
                            .def_named(&vis.card_id)
                            .is_some_and(CardDef::is_combined);
                        let zone = if side == Side::You {
                            CardZone::BoardUnit { lane, stack_idx }
                        } else {
                            CardZone::EnemyUnit { lane, stack_idx }
                        };
                        let spawn_y = if side == Side::You {
                            YOU_LANE_Y
                        } else {
                            ENEMY_SOCKET_Y
                        };
                        desired.push(DesiredCard {
                            id: vis.instance_id,
                            kind: CardKind::Unit {
                                card_id: vis.card_id.clone(),
                                rarity: vis.rarity,
                                is_true: vis.is_true,
                                mark: vis.mark,
                                pwr: vis.pwr,
                                hp: vis.hp,
                                pwr_buffed: vis.pwr > vis.base_pwr,
                                copied_from: vis.copied_from.clone(),
                            },
                            zone,
                            spawn_pos: Vec2::new(LANE_XS[lane], spawn_y),
                            spawn_scale: LANE_SCALE,
                            face_down: false,
                            is_dual,
                            is_true: vis.is_true,
                        });
                    }
                }
            }

            // Live combat Auras (lane + team, both sides)
            for side in [Side::You, Side::Enemy] {
                #[allow(clippy::needless_range_loop)]
                for lane in 0..LANES {
                    let scope = AuraScope::Lane { side, lane };
                    let mut idx = 0usize;
                    for av in pb.table.auras(scope) {
                        if av.spent {
                            continue;
                        }
                        let Some(aid) = BattlePlayback::aura_id_for_name(&av.name) else {
                            continue;
                        };
                        let Some(&cid) = pb.aura_card_ids.get(&(scope, av.name.clone())) else {
                            continue;
                        };
                        let zone = if side == Side::You {
                            CardZone::BoardLaneAura { lane, aura_idx: idx }
                        } else {
                            CardZone::EnemyLaneAura { lane, aura_idx: idx }
                        };
                        let spawn_y = if side == Side::You {
                            YOU_LANE_Y + AURA_PEEK_REST
                        } else {
                            ENEMY_SOCKET_Y + AURA_PEEK_REST
                        };
                        idx += 1;
                        desired.push(DesiredCard {
                            id: cid,
                            kind: CardKind::Aura {
                                aura_id: aid,
                                charges: av.charges,
                            },
                            zone,
                            spawn_pos: Vec2::new(LANE_XS[lane], spawn_y),
                            spawn_scale: LANE_SCALE,
                            face_down: false,
                            is_dual: false,
                            is_true: false,
                        });
                    }
                }
                let tscope = AuraScope::Team { side };
                let mut tidx = 0usize;
                for av in pb.table.auras(tscope) {
                    if av.spent {
                        continue;
                    }
                    let Some(aid) = BattlePlayback::aura_id_for_name(&av.name) else {
                        continue;
                    };
                    let Some(&cid) = pb.aura_card_ids.get(&(tscope, av.name.clone())) else {
                        continue;
                    };
                    let zone = if side == Side::You {
                        CardZone::TeamAura(tidx)
                    } else {
                        CardZone::EnemyTeamAura(tidx)
                    };
                    let spawn_y = if side == Side::You {
                        TEAM_FLANK_Y
                    } else {
                        ENEMY_TEAM_FLANK_Y
                    };
                    tidx += 1;
                    desired.push(DesiredCard {
                        id: cid,
                        kind: CardKind::Aura {
                            aura_id: aid,
                            charges: av.charges,
                        },
                        zone,
                        spawn_pos: Vec2::new(TEAM_FLANK_X, spawn_y),
                        spawn_scale: TEAM_FLANK_SCALE,
                        face_down: false,
                        is_dual: false,
                        is_true: false,
                    });
                }
            }
        } else {
            // Non-combat stages: Player 5-Lane Board Units (bottom -> top)
            for (lane, stack) in exp.board.iter().enumerate() {
                for (stack_idx, card) in stack.iter().enumerate() {
                    let is_dual = session
                        .def_named(&card.card_id)
                        .is_some_and(CardDef::is_combined);
                    desired.push(DesiredCard {
                        id: card.id,
                        kind: unit_kind_from_instance(&session, card),
                        zone: CardZone::BoardUnit { lane, stack_idx },
                        spawn_pos: Vec2::new(LANE_XS[lane], YOU_LANE_Y),
                        spawn_scale: LANE_SCALE,
                        face_down: false,
                        is_dual,
                        is_true: card.is_true,
                    });
                }
            }

            // Player Armed Lane & Team Auras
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

            // 5. BattlePrep: Revealed Enemy 3D Cards on Top 5 Lanes (face-down `?` for Shadow!)
            if session.stage == TabletopStage::BattlePrep
                && let Some(node) = exp.current_map_node()
                && let Some(encounter) = node.kind.encounter()
            {
                let face_down = node.kind.is_hidden();
                for (lane, stack) in encounter.lanes.iter().enumerate() {
                    for (stack_idx, eu) in stack.iter().enumerate() {
                        let def = session.def_named(&eu.card_id);
                        let is_dual = def.is_some_and(CardDef::is_combined);
                        let (pwr, hp) = def
                            .map(|d| {
                                let tmp = CardInstance {
                                    id: 0,
                                    card_id: eu.card_id.clone(),
                                    rarity: eu.rarity,
                                    mark: eu.mark,
                                    fights_survived: if eu.is_true { 3 } else { 0 },
                                    is_true: eu.is_true,
                                    print_seed: 0,
                                    battle_token: None,
                                };
                                tmp.effective_stats(d)
                            })
                            .unwrap_or((1, 1));
                        desired.push(DesiredCard {
                            id: enemy_unit_instance_id(lane, stack_idx),
                            kind: CardKind::Unit {
                                card_id: eu.card_id.clone(),
                                rarity: eu.rarity,
                                is_true: eu.is_true,
                                mark: eu.mark,
                                pwr,
                                hp,
                                pwr_buffed: false,
                                copied_from: None,
                            },
                            zone: CardZone::EnemyUnit { lane, stack_idx },
                            spawn_pos: Vec2::new(LANE_XS[lane], -140.0),
                            spawn_scale: LANE_SCALE,
                            face_down,
                            is_dual,
                            is_true: eu.is_true,
                        });
                    }
                }
                let mut e_lane_auras = [0usize; LANES];
                let mut e_team_auras = 0usize;
                for (i, ea) in encounter.auras.iter().enumerate() {
                    match ea.placement {
                        AuraPlacement::Lane(lane) if lane < LANES => {
                            let aura_idx = e_lane_auras[lane];
                            e_lane_auras[lane] += 1;
                            desired.push(DesiredCard {
                                id: enemy_aura_instance_id(i),
                                kind: CardKind::Aura {
                                    aura_id: ea.aura,
                                    charges: ea.charges,
                                },
                                zone: CardZone::EnemyLaneAura { lane, aura_idx },
                                spawn_pos: Vec2::new(LANE_XS[lane], -140.0),
                                spawn_scale: LANE_SCALE,
                                face_down,
                                is_dual: false,
                                is_true: false,
                            });
                        }
                        AuraPlacement::Team => {
                            let idx = e_team_auras;
                            e_team_auras += 1;
                            desired.push(DesiredCard {
                                id: enemy_aura_instance_id(i),
                                kind: CardKind::Aura {
                                    aura_id: ea.aura,
                                    charges: ea.charges,
                                },
                                zone: CardZone::EnemyTeamAura(idx),
                                spawn_pos: Vec2::new(TEAM_FLANK_X, -140.0),
                                spawn_scale: TEAM_FLANK_SCALE,
                                face_down,
                                is_dual: false,
                                is_true: false,
                            });
                        }
                        _ => {}
                    }
                }
            }

            // 6. LootPicking: 3 real 3D Loot Cards (`Pick 1 of 3`) on Top Half!
            if session.stage == TabletopStage::LootPicking {
                for (i, offer) in exp.reward_offers.iter().enumerate().take(3) {
                    match offer {
                        DraftOffer::Unit(c) => {
                            let is_dual = session
                                .def_named(&c.card_id)
                                .is_some_and(CardDef::is_combined);
                            desired.push(DesiredCard {
                                id: c.id,
                                kind: unit_kind_from_instance(&session, c),
                                zone: CardZone::LootOffer(i),
                                spawn_pos: Vec2::new(LOOT_XS[i], -140.0),
                                spawn_scale: 0.72,
                                face_down: false,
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
                                zone: CardZone::LootOffer(i),
                                spawn_pos: Vec2::new(LOOT_XS[i], -140.0),
                                spawn_scale: 0.72,
                                face_down: false,
                                is_dual: false,
                                is_true: false,
                            });
                        }
                    }
                }
            }
        }
    }

    let live_ids: HashSet<CardInstanceId> = desired.iter().map(|d| d.id).collect();

    // Sweep dismissed cards (dying units, spent auras, opened booster wrappers, unclaimed loot) off-screen!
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
            let dir = if tc.pos.y < DESK_MIDLINE_Y { -1.0 } else { 1.0 };
            tc.zone = CardZone::Dismissed;
            tc.dismiss_target = Vec2::new(tc.pos.x + dir * 140.0, if dir < 0.0 { -260.0 } else { DESIGN_H + 260.0 });
            tc.dismiss_ttl = Some(0.32);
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
            let kind_changed = tc.kind != d.kind;
            tc.zone = d.zone;
            tc.kind = d.kind;
            tc.face_down = d.face_down;
            tc.dismiss_ttl = None;
            if kind_changed
                && let Some(new_tex) =
                    bake_or_get_card_texture(&mut session, &art, &mut images, &tc.kind)
            {
                tc.front_texture = new_tex.clone();
                if !tc.showing_back
                    && let Some(mat) = surface_mats.get_mut(&tc.mat)
                {
                    mat.face_texture = new_tex;
                }
            }
            continue;
        }

        let Some(front_tex) = bake_or_get_card_texture(&mut session, &art, &mut images, &d.kind)
        else {
            continue;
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
    mut buttons: Query<
        (&Interaction, &TabletopActionButton, &mut BackgroundColor),
        Without<MapNodeHoverTarget>,
    >,
    map_nodes: Query<(&Interaction, &MapNodeHoverTarget, Option<&TabletopActionButton>)>,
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
            TabletopStage::BattlePrep => {
                session.start_battle();
                return;
            }
            TabletopStage::BattlePlaying => {
                session.finish_battle_playback();
                return;
            }
            _ => {}
        }
    }

    // Track bottom-up map node hover (inspects difficulty & bonus on right flank — zero unit spoilers!)
    // and immediate click-to-commit!
    if session.stage == TabletopStage::MapSelecting && session.inspected.is_none() {
        let mut new_hovered: Option<NodeId> = None;
        let mut clicked_node: Option<NodeId> = None;
        for (interaction, target, action_opt) in &map_nodes {
            match *interaction {
                Interaction::Hovered => {
                    new_hovered = Some(target.0);
                }
                Interaction::Pressed => {
                    new_hovered = Some(target.0);
                    if let Some(TabletopActionButton(TabletopButton::SelectMapNode(nid))) =
                        action_opt
                    {
                        clicked_node = Some(*nid);
                    }
                }
                Interaction::None => {}
            }
        }
        if let Some(nid) = clicked_node {
            session.select_map_node(nid);
            return;
        }
        if new_hovered != session.hovered_map_node {
            session.hovered_map_node = new_hovered;
            session.buttons_dirty = true;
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
                return_card_to_hand(&mut session, tc);
            }
        }
        TabletopButton::SelectMapNode(nid) => session.select_map_node(nid),
        TabletopButton::Fight => session.start_battle(),
        TabletopButton::ToggleSpeed => {
            session.speed_2x = !session.speed_2x;
            session.buttons_dirty = true;
        }
        TabletopButton::SkipBattle => session.finish_battle_playback(),
        TabletopButton::PickLoot(idx) => session.pick_loot_offer(idx, None),
        TabletopButton::SkipLoot => session.skip_loot(),
    }
}

fn return_card_to_hand(session: &mut TabletopSession, card: &TableCard) {
    if !session.can_arrange_board() {
        return;
    }
    match card.zone {
        CardZone::BoardUnit { lane, stack_idx } => {
            match session.state.return_tabletop_unit(lane, stack_idx) {
                Ok(_) => session.dirty = true,
                Err(e) => session.set_toast(format!("{e}")),
            }
        }
        CardZone::BoardLaneAura { .. } | CardZone::TeamAura(_) => {
            if let Some(armed_idx) = find_armed_aura_idx(session, card.instance_id) {
                match session.state.unarm_tabletop_aura(armed_idx) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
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
    let cursor = drag.cursor;

    // Loot card drag-to-hand during LootPicking!
    if let CardZone::LootOffer(offer_idx) = drag.origin {
        if session.stage == TabletopStage::LootPicking && cursor.y >= 740.0 {
            let idx = compute_hand_insert_index(cursor.x, session.hand_order.len());
            return Some(DragDropPreview::LootToHand {
                offer_idx,
                target_pos: idx,
            });
        }
        return None;
    }

    if !session.can_arrange_board() {
        return None;
    }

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
        // Revealed enemy cards: click to inspect in 3D zoom (face-down Shadow cards stay hidden!)
        if matches!(
            card.zone,
            CardZone::EnemyUnit { .. }
                | CardZone::EnemyLaneAura { .. }
                | CardZone::EnemyTeamAura(_)
        ) {
            if !card.face_down && session.stage != TabletopStage::BattlePlaying {
                session.inspected = Some(ent);
            }
            return;
        }
        // During BattlePlaying or RunFinished: no dragging cards off the table!
        if matches!(
            session.stage,
            TabletopStage::BattlePlaying | TabletopStage::RunFinished
        ) {
            return;
        }
        // During LootPicking: allow dragging LootOffer cards down to hand, or click-zooming any card!
        if session.stage == TabletopStage::LootPicking
            && !matches!(card.zone, CardZone::LootOffer(_))
        {
            session.inspected = Some(ent);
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
        (CardZone::LootOffer(_), DragDropPreview::LootToHand { offer_idx, target_pos }) => {
            session.pick_loot_offer(offer_idx, Some(target_pos));
        }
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
                match session.state.place_tabletop_unit(slot, lane, edge, &defs) {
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
                match session.state.arm_tabletop_aura(belt_idx, Some(lane), &defs) {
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
                match session.state.arm_tabletop_aura(belt_idx, None, &defs) {
                    Ok(_) => session.dirty = true,
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
        }
        (CardZone::BoardUnit { lane, stack_idx }, DragDropPreview::HandReorder(target_pos)) => {
            match session.state.return_tabletop_unit(lane, stack_idx) {
                Ok(_) => {
                    session.move_in_hand_order(drag.instance_id, target_pos);
                    session.dirty = true;
                }
                Err(e) => session.set_toast(format!("{e}")),
            }
        }
        (CardZone::BoardLaneAura { .. } | CardZone::TeamAura(_), DragDropPreview::HandReorder(target_pos)) => {
            if let Some(armed_idx) = find_armed_aura_idx(session, drag.instance_id) {
                match session.state.unarm_tabletop_aura(armed_idx) {
                    Ok(_) => {
                        session.move_in_hand_order(drag.instance_id, target_pos);
                        session.dirty = true;
                    }
                    Err(e) => session.set_toast(format!("{e}")),
                }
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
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

    let hand_count = session.hand_order.len();
    let mut lane_unit_counts = [0usize; LANES];
    let mut lane_aura_counts = [0usize; LANES];
    let mut team_aura_len = 0usize;
    let mut enemy_unit_counts = [0usize; LANES];
    let mut enemy_aura_counts = [0usize; LANES];

    if session.stage == TabletopStage::BattlePlaying
        && let Some(pb) = session.playback.as_ref()
    {
        for lane in 0..LANES {
            lane_unit_counts[lane] = pb.table.stack(Side::You, lane).len();
            enemy_unit_counts[lane] = pb.table.stack(Side::Enemy, lane).len();
            lane_aura_counts[lane] = pb
                .table
                .auras(AuraScope::Lane {
                    side: Side::You,
                    lane,
                })
                .iter()
                .filter(|a| !a.spent)
                .count();
            enemy_aura_counts[lane] = pb
                .table
                .auras(AuraScope::Lane {
                    side: Side::Enemy,
                    lane,
                })
                .iter()
                .filter(|a| !a.spent)
                .count();
        }
        team_aura_len = pb
            .table
            .auras(AuraScope::Team { side: Side::You })
            .iter()
            .filter(|a| !a.spent)
            .count();
    } else if let Some(exp) = session.state.expedition.as_ref() {
        team_aura_len = exp
            .armed_auras
            .iter()
            .filter(|a| a.placement == AuraPlacement::Team)
            .count();
        for (lane, count) in lane_unit_counts.iter_mut().enumerate().take(LANES) {
            *count = exp.board[lane].len();
        }
        for armed in &exp.armed_auras {
            if let AuraPlacement::Lane(l) = armed.placement
                && l < LANES
            {
                lane_aura_counts[l] += 1;
            }
        }
        if session.stage == TabletopStage::BattlePrep
            && let Some(enc) = exp
                .current_map_node()
                .and_then(|n| n.kind.encounter())
        {
            for (lane, count) in enemy_unit_counts.iter_mut().enumerate().take(LANES) {
                *count = enc.lanes[lane].len();
            }
            for ea in &enc.auras {
                if let AuraPlacement::Lane(l) = ea.placement
                    && l < LANES
                {
                    enemy_aura_counts[l] += 1;
                }
            }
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
    let hovered_enemy_lane_stack = match hovered_zone {
        Some(CardZone::EnemyUnit { lane, .. } | CardZone::EnemyLaneAura { lane, .. })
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

    let show_player_sockets = session.player_sockets_visible();
    let show_enemy_sockets = session.enemy_sockets_visible();
    for (sock, mut vis) in &mut sockets {
        let visible = match sock.kind {
            SocketKind::YouLane(_) => show_player_sockets,
            SocketKind::EnemyLane(_) => show_enemy_sockets,
        };
        *vis = if visible {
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
                &enemy_unit_counts,
                &enemy_aura_counts,
                team_aura_len,
                hovered_hand_idx,
                hovered_lane_stack,
                hovered_enemy_lane_stack,
                hovered_team_stack,
                is_hovered,
                active_drag.as_ref(),
                active_preview,
            )
        };

        // Physical 3D flying-card battle animation: lunge across midline, impact recoil, hit-flash, aura pulse!
        let mut battle_tilt_y = 0.0_f32;
        let mut battle_hit_flash = 0.0_f32;
        let mut battle_hint_glow = 0.0_f32;
        let mut snap_lunge = false;
        if session.stage == TabletopStage::BattlePlaying
            && let Some(pb) = session.playback.as_ref()
        {
            if let Some((delta_pos, extra_z, mul_scale, tilt_y)) =
                pb.strike_lunge_for(card.instance_id, target_pos)
            {
                target_pos += delta_pos;
                target_z += extra_z;
                target_scale *= mul_scale;
                battle_tilt_y = tilt_y;
                snap_lunge = true;
            }
            if let Some(&recoil) = pb.recoil_offsets.get(&card.instance_id) {
                target_pos += recoil;
            }
            if let Some(&hf) = pb.hit_flashes.get(&card.instance_id) {
                battle_hit_flash = hf;
            }
            if let Some(&ap) = pb.aura_pulses.get(&card.instance_id) {
                target_scale *= 1.0 + ap * 0.16;
                target_z += ap * 0.9;
                battle_hint_glow = battle_hint_glow.max(ap);
            }
            if pb.active_trigger_card == Some(card.instance_id) {
                target_z += 0.75;
                target_scale *= 1.05;
                battle_hint_glow = 1.0;
            }
        }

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
        } else if is_hovered && matches!(card.zone, CardZone::LootOffer(_)) {
            target_pos.y -= 14.0;
            target_z = HOVER_Z;
            target_scale = LOOT_HOVER_SCALE;
        }

        let prev_pos = card.pos;
        let pos_rate = if snap_lunge {
            1.0 - (-34.0 * dt).exp()
        } else if is_dragging {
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

        let desired_tilt = if snap_lunge {
            Vec2::new((card.vel.x / 1200.0).clamp(-0.6, 0.6), battle_tilt_y)
        } else if is_dragging {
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

        if let Some(mat) = surface_mats.get_mut(&card.mat) {
            mat.fx.x = battle_hit_flash;
            mat.fx.z = battle_hint_glow;
        }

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
    enemy_unit_counts: &[usize; LANES],
    enemy_aura_counts: &[usize; LANES],
    team_aura_len: usize,
    hovered_hand_idx: Option<usize>,
    hovered_lane_stack: Option<usize>,
    hovered_enemy_lane_stack: Option<usize>,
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
                (Some(d), Some(DragDropPreview::LootToHand { target_pos, .. })) if d.moved_far => {
                    let shifted = if idx >= target_pos { idx + 1 } else { idx };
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

        CardZone::EnemyUnit { lane, stack_idx } => {
            let stack_len = enemy_unit_counts[lane].max(1);
            let depth_behind = (stack_len - 1).saturating_sub(stack_idx);
            let has_multi = stack_len > 1 || enemy_aura_counts[lane] > 0;
            let expanded = hovered_enemy_lane_stack == Some(lane) && has_multi;
            let peek = if expanded { 52.0 } else { 28.0 };

            let x = LANE_XS[lane];
            let mut y = ENEMY_SOCKET_Y - depth_behind as f32 * peek;
            let mut z = REST_Z + 0.16 - depth_behind as f32 * 0.03;
            let mut scale = LANE_SCALE;
            if is_hovered {
                z = HOVER_Z;
                scale = 0.98;
                y += 10.0;
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::EnemyLaneAura { lane, aura_idx } => {
            let expanded = hovered_enemy_lane_stack == Some(lane);
            let peek = if expanded { 64.0 } else { 36.0 };
            let x = LANE_XS[lane];
            let mut y = ENEMY_SOCKET_Y + (aura_idx as f32 + 1.0) * peek;
            let mut z = REST_Z - 0.06 - aura_idx as f32 * 0.03;
            let mut scale = LANE_SCALE;
            if is_hovered {
                z = HOVER_Z;
                scale = 1.04;
                y += 10.0;
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::EnemyTeamAura(idx) => {
            let mut x = TEAM_FLANK_X;
            let y = ENEMY_TEAM_FLANK_Y + idx as f32 * 38.0;
            let mut z = REST_Z + 0.10 - idx as f32 * 0.03;
            let mut scale = TEAM_FLANK_SCALE;
            if is_hovered {
                x += 28.0;
                z = HOVER_Z;
                scale = 1.04;
            }
            (Vec2::new(x, y), z, scale, 0.0)
        }

        CardZone::LootOffer(i) => {
            let x = LOOT_XS[i.min(2)];
            let offset = i as f32 - 1.0;
            let y = LOOT_Y + offset * offset * 6.0;
            let rot = -offset * 0.025;
            (Vec2::new(x, y), REST_Z + 0.14 + i as f32 * 0.02, LOOT_SCALE, rot)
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

#[allow(clippy::too_many_arguments)]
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_context_buttons_and_hud(
    mut commands: Commands,
    mut session: ResMut<TabletopSession>,
    fonts: Res<CardFonts>,
    cards: Query<&TableCard>,
    related_cards: Query<&RelatedZoomCard>,
    btn_root_q: Query<Entity, With<ContextButtonsRoot>>,
    children_q: Query<&Children>,
    mut stats_bar_q: Query<
        &mut Visibility,
        (With<TabletopTopStatsBar>, Without<TabletopEnemyHpPill>),
    >,
    mut enemy_hp_pill_q: Query<
        &mut Visibility,
        (With<TabletopEnemyHpPill>, Without<TabletopTopStatsBar>),
    >,
    mut hud_texts: ParamSet<(
        Query<&mut Text, With<TabletopHpText>>,
        Query<(&mut Text, &mut TextColor), With<TabletopBudgetText>>,
        Query<&mut Text, With<TabletopDepthInkText>>,
        Query<&mut Text, With<TabletopEnemyHpText>>,
        Query<&mut Text, With<TabletopPromptTitle>>,
        Query<&mut Text, With<TabletopPromptSub>>,
        Query<&mut Text, With<TabletopToastText>>,
    )>,
) {
    let show_stats = session.player_sockets_visible();
    if let Ok(mut vis) = stats_bar_q.single_mut() {
        *vis = if show_stats {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    let show_enemy_hp = session.enemy_sockets_visible();
    if let Ok(mut vis) = enemy_hp_pill_q.single_mut() {
        *vis = if show_enemy_hp {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    if let Some(exp) = session.state.expedition.as_ref() {
        let live_hp = session
            .playback
            .as_ref()
            .map(|pb| pb.table.battle_hp[0].max(0))
            .unwrap_or(exp.hp);
        if let Ok(mut t) = hud_texts.p0().single_mut() {
            t.0 = format!("HP  {live_hp} / {}", exp.max_hp);
        }
        if let Ok((mut t, mut col)) = hud_texts.p1().single_mut() {
            let used = exp.tabletop_budget_used(&session.defs);
            let limit = exp.tier_budget();
            t.0 = format!("Board  {used} / {limit} Tier");
            col.0 = if used > limit {
                CRIMSON
            } else if used == limit {
                PARCHMENT
            } else {
                BRASS
            };
        }
        if let Ok(mut t) = hud_texts.p2().single_mut() {
            let shown_depth = exp.depth.max(1);
            t.0 = format!("D{shown_depth} · {} Ink", exp.ink_earned);
        }
        if let Ok(mut t) = hud_texts.p3().single_mut() {
            let (e_hp, e_max) = if let Some(pb) = session.playback.as_ref() {
                (pb.table.battle_hp[1].max(0), pb.enemy_max_hp)
            } else if let Some(node) = exp.current_map_node() {
                let m = encounter_enemy_hp(&node.kind);
                (m, m)
            } else {
                (10, 10)
            };
            t.0 = format!("Enemy HP  {e_hp} / {e_max}");
        }
    }

    let (title_str, sub_str) = match &session.stage {
        TabletopStage::PacksSealed => {
            let rem = session.sealed_packs.len();
            (
                if rem == 2 {
                    "Open Your Starter Packs".to_string()
                } else {
                    "Open Your Second Pack".to_string()
                },
                "Click a sealed pack to tear it open · 4 Units + 1 Aura per pack".to_string(),
            )
        }
        TabletopStage::PackRevealing { pack, flipped, .. } => {
            let revealed = flipped.iter().filter(|&&f| f).count();
            (
                format!("Starter Pack {}  ({revealed} / 5)", pack.pack_num),
                if revealed < 5 {
                    "Click or sweep across cards to flip them · Click any revealed card to inspect"
                        .to_string()
                } else {
                    "Click any card to inspect its referenced Auras or Tokens · Add all 5 to your hand"
                        .to_string()
                },
            )
        }
        TabletopStage::MapSelecting => {
            let next_d = session
                .state
                .expedition
                .as_ref()
                .and_then(|e| e.current_map_node())
                .map(|n| n.depth + 1)
                .unwrap_or(1);
            (
                format!("Choose Your Depth {next_d} Battle"),
                "Hover a node to inspect difficulty & bonus · Click to commit · Your board & hand stay live below"
                    .to_string(),
            )
        }
        TabletopStage::BattlePrep => {
            let node = session
                .state
                .expedition
                .as_ref()
                .and_then(|e| e.current_map_node());
            let title = node
                .and_then(|n| n.kind.encounter())
                .map(|enc| {
                    if node.is_some_and(|n| n.kind.is_hidden()) {
                        "Hidden Shadow Opponent".to_string()
                    } else {
                        enc.name.clone()
                    }
                })
                .unwrap_or_else(|| "Prepare for Battle".to_string());
            let sub = if node.is_some_and(|n| n.kind.is_hidden()) {
                "Shadow cards reveal when Fight starts · Arrange your lanes & Auras, then press Fight"
                    .to_string()
            } else {
                "Click any enemy card to inspect · Counter-arrange your 5 lanes & Auras · Press Fight (Space)"
                    .to_string()
            };
            (title, sub)
        }
        TabletopStage::BattlePlaying => {
            let banner = session
                .playback
                .as_ref()
                .map(|pb| pb.banner_text.clone())
                .unwrap_or_else(|| "Battle in Progress".into());
            (
                banner,
                "Physical 3D combat · Surviving Tokens & Aura charges carry across fights"
                    .to_string(),
            )
        }
        TabletopStage::LootPicking => {
            let bonus_ink = session
                .state
                .expedition
                .as_ref()
                .map(|e| e.reward_bonus_ink)
                .unwrap_or(0);
            let ink_tag = if bonus_ink > 0 {
                format!("  (+{bonus_ink} Ink)")
            } else {
                String::new()
            };
            (
                format!("Victory! Pick 1 of 3{ink_tag}"),
                "Click Pick or drag a loot card into your hand · Click any card to inspect in 3D"
                    .to_string(),
            )
        }
        TabletopStage::RunFinished => (
            "Expedition Complete".to_string(),
            "Press New Run (R) to deal 2 fresh starter packs".to_string(),
        ),
    };

    if let Ok(mut title) = hud_texts.p4().single_mut() {
        title.0 = title_str;
    }
    if let Ok(mut sub) = hud_texts.p5().single_mut() {
        sub.0 = sub_str;
    }
    if let Ok(mut toast) = hud_texts.p6().single_mut() {
        toast.0 = session
            .toast
            .as_ref()
            .map(|(m, _)| m.clone())
            .unwrap_or_default();
    }

    // Rebuild dynamic context buttons & map overlay ONLY when stage/zoom/hover/flip state changes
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

    let can_arrange = session.can_arrange_board();
    commands.entity(root_ent).with_children(|parent| {
        // 1. Zoom overlay action buttons (takes priority while inspecting!)
        if let Some(insp_ent) = session.inspected {
            let has_rel = !related_cards.is_empty();
            let cx = if has_rel { 735.0 } else { DESIGN_W * 0.5 };
            let can_return = can_arrange
                && cards.get(insp_ent).is_ok_and(|tc| {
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

        // 2. Stage-specific interactive controls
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
            TabletopStage::MapSelecting => {
                if let Some(exp) = session.state.expedition.as_ref() {
                    spawn_bottom_up_map(parent, &fonts, exp, session.hovered_map_node);
                }
            }
            TabletopStage::BattlePrep => {
                spawn_pill_button(
                    parent,
                    &fonts,
                    "Fight  (Space)",
                    TabletopButton::Fight,
                    1720.0,
                    392.0,
                    196.0,
                    true,
                );
                let speed_lbl = if session.speed_2x {
                    "Speed:  2x"
                } else {
                    "Speed:  1x"
                };
                spawn_pill_button(
                    parent,
                    &fonts,
                    speed_lbl,
                    TabletopButton::ToggleSpeed,
                    1720.0,
                    448.0,
                    156.0,
                    false,
                );
            }
            TabletopStage::BattlePlaying => {
                spawn_pill_button(
                    parent,
                    &fonts,
                    "Skip  (Space)",
                    TabletopButton::SkipBattle,
                    1720.0,
                    392.0,
                    184.0,
                    false,
                );
                let speed_lbl = if session.speed_2x {
                    "Speed:  2x"
                } else {
                    "Speed:  1x"
                };
                spawn_pill_button(
                    parent,
                    &fonts,
                    speed_lbl,
                    TabletopButton::ToggleSpeed,
                    1720.0,
                    448.0,
                    156.0,
                    false,
                );
            }
            TabletopStage::LootPicking => {
                if let Some(exp) = session.state.expedition.as_ref() {
                    #[allow(clippy::needless_range_loop)]
                    for i in 0..exp.reward_offers.len().min(3) {
                        spawn_pill_button(
                            parent,
                            &fonts,
                            "Pick",
                            TabletopButton::PickLoot(i),
                            LOOT_XS[i],
                            336.0,
                            132.0,
                            true,
                        );
                    }
                    spawn_pill_button(
                        parent,
                        &fonts,
                        "Skip Loot",
                        TabletopButton::SkipLoot,
                        1720.0,
                        220.0,
                        152.0,
                        false,
                    );
                }
            }
            TabletopStage::RunFinished => {
                spawn_run_summary_card(
                    parent,
                    &fonts,
                    session.state.last_extraction.as_ref(),
                    session.state.last_wipe.as_ref(),
                );
                spawn_pill_button(
                    parent,
                    &fonts,
                    "New Run  (R)",
                    TabletopButton::NewPacks,
                    DESIGN_W * 0.5,
                    360.0,
                    210.0,
                    true,
                );
            }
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
        // 0: Fresh launch — 2 sealed 3D Booster Packs on quiet walnut table
        0 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("01_packs_sealed.png")));
            runner.step = 1;
            runner.wait = 12;
        }
        // 1: Open & claim both starter packs -> lands on Bottom-Up Fogged Map with 10-card unified hand!
        1 => {
            for _ in 0..2 {
                session.open_sealed_pack(0);
                for i in 0..5 {
                    session.flip_pack_card(i);
                }
                session.take_revealed_pack();
            }
            // Move real cursor onto the first Depth 1 map node (620, 338) to trigger live Hover Inspect!
            move_cursor_design(&mut window, Vec2::new(620.0, 338.0));
            runner.step = 2;
            runner.wait = 34;
        }
        // 2: Capture Bottom-Up Fogged Map (3 depths fading into fog + right-flank hover inspect + live board & hand!)
        2 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("02_map_bottom_up_hover.png")));
            runner.step = 3;
            runner.wait = 12;
        }
        // 3: Click/commit a visible Depth 1 Skirmish -> enemy 3D cards reveal on top 5 lanes; place player units + Lane Aura!
        3 => {
            let skirmish_id = session.state.expedition.as_ref().and_then(|e| {
                e.reachable_nodes()
                    .into_iter()
                    .find(|&id| {
                        e.map
                            .node(id)
                            .is_some_and(|n| matches!(n.kind, NodeKind::Skirmish { .. }))
                    })
                    .or_else(|| e.reachable_nodes().first().copied())
            });
            if let Some(nid) = skirmish_id {
                session.select_map_node(nid);
            }
            // Deploy up to 2 Tier-I units + 1 Lane Aura onto lanes opposing/adjacent to the enemy!
            let defs = session.defs.clone();
            let mut placed_lanes = 0usize;
            for _ in 0..2 {
                if let Some(slot) = session.state.expedition.as_ref().and_then(|e| {
                    e.hand.iter().position(|s| {
                        s.as_ref().is_some_and(|c| {
                            defs.iter()
                                .find(|d| d.name == c.card_id)
                                .is_some_and(|d| c.effective_tier_cost(d) == 1)
                        })
                    })
                }) {
                    let _ = session
                        .state
                        .place_tabletop_unit(slot, placed_lanes, StackEdge::Above, &defs);
                    placed_lanes += 1;
                }
            }
            if let Some(bi) = session
                .state
                .expedition
                .as_ref()
                .and_then(|e| e.aura_belt.iter().position(|a| a.is_lane_aura()))
            {
                let _ = session.state.arm_tabletop_aura(bi, Some(0), &defs);
            }
            session.dirty = true;
            runner.step = 4;
            runner.wait = 34;
        }
        // 4: Capture BattlePrep (revealed enemy 3D cards on top + player 3D board & tucked Lane Aura below + Fight!)
        4 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("03_battle_prep_revealed.png")));
            runner.step = 5;
            runner.wait = 12;
        }
        // 5: Press Fight -> advance playback right into the first Strike lunge/collision!
        5 => {
            session.start_battle();
            runner.step = 6;
            runner.wait = 24;
        }
        // 6: Wait until an actual 3D flying Strike lunge is mid-air across the midline!
        6 => {
            let ready = session.playback.as_ref().is_none_or(|pb| {
                (pb.active_strike.is_some() && pb.beat_t >= 0.19) || pb.beat_idx >= 5
            });
            if !ready {
                runner.wait = 1;
                return;
            }
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("04_battle_mid_flight.png")));
            runner.step = 7;
            runner.wait = 12;
        }
        // 7: Finish combat playback -> Post-Battle Pick 1 of 3 Loot cards on top half + surviving board below!
        7 => {
            session.finish_battle_playback();
            runner.step = 8;
            runner.wait = 34;
        }
        8 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("05_post_battle_loot.png")));
            runner.step = 9;
            runner.wait = 12;
        }
        // 9: Pick Loot card #1 -> returns to bottom-up fogged map 1 depth higher (Depth 2 selectable, Depth 3 Exit visible!)
        9 => {
            if session.stage == TabletopStage::LootPicking {
                session.pick_loot_offer(0, None);
            }
            move_cursor_design(&mut window, Vec2::new(520.0, 338.0));
            runner.step = 10;
            runner.wait = 34;
        }
        10 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("06_next_depth_map.png")));
            runner.step = 11;
            runner.wait = 12;
        }
        _ => {
            exit.write(AppExit::Success);
        }
    }
}
