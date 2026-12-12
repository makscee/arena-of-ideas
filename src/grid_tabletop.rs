//! Complete 1920×1080 Side-by-Side 3×3 Flip-Reveal Chain Grid Bevy Tabletop
//! (`makscee/games#50` §6, Slice 3 `makscee/games#53`).
//!
//! Features:
//! - Exact 1920×1080 3-column layout budget (`700 + 15 + 430 + 15 + 700 = 1860`, Center sum = `950px`)
//! - Top Header (`1860×52px`): Round, Unlocked Tier, Gold + carryover hint, Lives, Champion Inspect toggle
//! - Left Column (`700×950px`): Your 3×3 Grid (`198×278px`, `14px` gaps), faint brass `1..9` empty socket
//!   indices, controller-relative directional hover arrows (`▲ Above / ▼ Below / ◀ Left / ▶ Right`)
//! - Center Column (`430×950px` exact): Enemy & You Vitals (`84px` each, HP bar, Shield, Poison/8,
//!   `REFLECT ½` / `REFLECT FULL` badges), Active Beat Callout (`86px`), Pending Queue (`54px`),
//!   Controls (`84px`: Fight / Step / Autoplay / Speed / Reroll / Prep), clickable Last 3 Beats (`108px`
//!   → Full Battle Log modal), and Dedicated Card Inspector (`410px`)
//! - Right Column (`700×950px`): Horizontally mirrored Enemy / Champion 3×3 Grid in Battle/Champion view;
//!   `3+2` Shop (`184×258px`, Buy `3g`, Reroll `1g`, per-slot Freeze `free`) + `2`-slot Reserve Bench
//!   (`166×232px`, exact `788px` total height) in Prep, with drag-only Sell Drop Banner (`+2g/+4g/+6g`)
//! - Full-Width Bottom Rewind Scrubber (`1860×52px`): color-coded clickable ticks per `BattleFrame`
//! - True single-sided 3D flip (`0° → +90°`, swap at `t = 0.5`, `-90° → 0°`), `1.25×` (`248×348px`)
//!   Z-elevated Spotlight, glowing 3D directional target beams, and atomic preview-then-commit beats.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use bevy::{
    app::AppExit,
    ecs::system::SystemParam,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    text::LineBreak,
};

use arena_of_ideas::async_pvp::{
    ChampionRecord, DEFAULT_POOL_VERSION, DEFAULT_TABLETOP_DAY_KEY, TabletopOpponent,
    tabletop_opponent_for_round, tabletop_pinned_champion,
};

use crate::{
    card_ui::{CardArtEngine, CardFonts, GridCardRenderKey},
    grid_cards::{GridCardDef, GridCatalog, GridColor, PlayerTarget, Primitive, SlotTarget, Target},
    grid_combat::{
        BattleFrame, BattleOutcome, BattleTrace, BeatOrigin, CardFaceState, FrameKind, GRID_SLOTS,
        GridBoardInput, GridSlotInput, ReflectKind, Side, simulate, slot_name,
    },
    grid_run::{
        BENCH_SLOTS, GridRunState, MAX_GOLD_CARRYOVER, MAX_ROUNDS, OwnedSlot, R8_MAX_ATTEMPTS,
        R8_RETRY_STIPEND, RunStatus, ShopOffer,
    },
    layout::{CAM_Z, DESIGN_H, DESIGN_W, PX_PER_UNIT, fit_fov, fit_scale, to_world_at},
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    table::{
        CARD_H, CARD_W, CardMeshes, DESK_Z, GridStage, REST_Z, SHADOW_Z, SOCKET_Z, TableCamera,
        cursor_on_plane_z,
    },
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

// Center column exact 950px vertical budget (910px panels + 40px gaps = 950px)
const VITALS_H: f32 = 84.0;
const BEAT_CALLOUT_H: f32 = 86.0;
const QUEUE_STRIP_H: f32 = 54.0;
const CONTROLS_H: f32 = 84.0;
const LOG_H: f32 = 108.0;
const INSPECTOR_H: f32 = 410.0;
const CENTER_GAPS: [f32; 6] = [7.0, 7.0, 7.0, 7.0, 6.0, 6.0]; // sum = 40.0

const GRID_CARD_W: f32 = 198.0;
const GRID_CARD_H: f32 = 278.0;
const GRID_GAP: f32 = 14.0;
const SPOTLIGHT_SCALE: f32 = 1.25; // 198×1.25 = 247.5 (~248), 278×1.25 = 347.5 (~348)
const SPOTLIGHT_Z: f32 = 1.45;
const BEAM_Z: f32 = 1.82;
const DRAG_GHOST_Z: f32 = 2.05;

const SHOP_CARD_W: f32 = 184.0;
const SHOP_CARD_H: f32 = 258.0;
const SHOP_ROW_GAP: f32 = 16.0;
const SHOP_TO_BENCH_GAP: f32 = 24.0;
const BENCH_CARD_W: f32 = 166.0;
const BENCH_CARD_H: f32 = 232.0;
// Shop + Bench exact total height: 258 + 16 + 258 + 24 + 232 = 788px!
const SHOP_BENCH_TOP: f32 = STAGE_TOP + 76.0;

const SELL_BANNER_LEFT: f32 = RIGHT_COL_X + 26.0;
const SELL_BANNER_TOP: f32 = STAGE_TOP + 34.0;
const SELL_BANNER_W: f32 = RIGHT_COL_W - 52.0;
const SELL_BANNER_H: f32 = 74.0;

const SCRUBBER_TOP: f32 = 1022.0;
const SCRUBBER_H: f32 = 52.0;

// Palette
const BRASS: Color = Color::srgb(0.88, 0.74, 0.44);
const BRASS_HI: Color = Color::srgb(0.98, 0.86, 0.56);
const BRASS_DIM: Color = Color::srgba(0.80, 0.65, 0.37, 0.42);
const PARCHMENT: Color = Color::srgb(0.94, 0.90, 0.82);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.72);
const PANEL_BG: Color = Color::srgba(0.055, 0.044, 0.036, 0.94);
const SUBPANEL_BG: Color = Color::srgba(0.088, 0.070, 0.056, 0.94);
const SELL_BG: Color = Color::srgba(0.38, 0.10, 0.08, 0.96);
const CRIMSON: Color = Color::srgb(0.92, 0.34, 0.28);
const EMERALD: Color = Color::srgb(0.32, 0.86, 0.54);
const COBALT: Color = Color::srgb(0.36, 0.72, 0.98);
const SOLAR: Color = Color::srgb(0.95, 0.78, 0.32);
const VIOLET: Color = Color::srgb(0.72, 0.46, 0.95);
const TRAP_MAGENTA: Color = Color::srgb(0.96, 0.28, 0.48);

// ---------------------------------------------------------------------------
// Public Plugin & Walk Config
// ---------------------------------------------------------------------------

pub const DEFAULT_TABLETOP_SEED: u64 = 0xA2E4_0053;

#[derive(Resource, Debug, Clone, Copy)]
pub struct TabletopSeed(pub u64);

#[derive(Resource, Debug, Clone)]
pub struct GridWalkConfig {
    pub output_dir: PathBuf,
    pub seed: u64,
}

#[derive(Resource, Debug, Clone)]
pub struct OpeningWalkConfig {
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
                drive_opening_walk.run_if(resource_exists::<OpeningWalkRunner>),
                handle_grid_buttons,
                handle_grid_keyboard,
                handle_pointer_interaction,
                tick_autoplay_and_flips,
                reconcile_grid_scene,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragSource {
    Shop(usize),
    Owned(OwnedSlot),
}

#[derive(Debug, Clone)]
struct DragState {
    source: DragSource,
    card_id: String,
    copies: u8,
    warded: bool,
    design_pos: Vec2,
    over_sell: bool,
}

#[derive(Debug, Clone)]
struct ActiveFlipAnim {
    side: Side,
    slot: usize,
    elapsed: f32,
    duration: f32,
    to_tex: Handle<Image>,
    swapped: bool,
}

#[derive(Debug, Clone)]
struct InspectedCard {
    card_id: String,
    copies: u8,
    warded: bool,
    sealed: bool,
    source_label: String,
}

#[derive(Resource)]
struct GridTableState {
    run: GridRunState,
    phase: TablePhase,
    champion_inspect: bool,
    champion_record: ChampionRecord,
    champion_board: GridBoardInput,
    enemy_opponent: TabletopOpponent,
    enemy_board: GridBoardInput,
    battle: Option<BattleTrace>,
    frame_idx: usize,
    prev_frame_idx: Option<usize>,
    autoplay: bool,
    speed_fast: bool,
    autoplay_timer: f32,
    full_log_open: bool,
    sell_banner_forced: bool,
    status_banner: String,
    inspected: Option<InspectedCard>,
    hovered_grid: Option<(Side, usize)>,
    drag: Option<DragState>,
    flips: Vec<ActiveFlipAnim>,
    dirty: bool,
}

impl GridTableState {
    fn new_run_parts(seed: u64) -> (GridRunState, ChampionRecord, TabletopOpponent) {
        let run = GridRunState::new(GridCatalog::starter(), seed);
        let champion = tabletop_pinned_champion(
            &run.catalog,
            DEFAULT_POOL_VERSION,
            DEFAULT_TABLETOP_DAY_KEY,
        );
        let opponent = tabletop_opponent_for_round(
            &run.catalog,
            DEFAULT_POOL_VERSION,
            run.round,
            run.rng_state,
            &champion,
        );
        (run, champion, opponent)
    }

    fn assign_round_opponent(&mut self) {
        let opp = tabletop_opponent_for_round(
            &self.run.catalog,
            DEFAULT_POOL_VERSION,
            self.run.round,
            self.run.rng_state,
            &self.champion_record,
        );
        self.enemy_board = opp.board.clone();
        self.enemy_opponent = opp;
    }

    fn reset_run_for_seed(&mut self, seed: u64) {
        let (run, champion, opponent) = Self::new_run_parts(seed);
        self.run = run;
        self.champion_board = champion.board.slots.clone();
        self.champion_record = champion;
        self.enemy_board = opponent.board.clone();
        self.enemy_opponent = opponent;
        self.phase = TablePhase::Prep;
        self.champion_inspect = false;
        self.battle = None;
        self.frame_idx = 0;
        self.prev_frame_idx = None;
        self.autoplay = false;
        self.full_log_open = false;
        self.drag = None;
        self.flips.clear();
        self.dirty = true;
    }

    fn sell_banner_visible(&self) -> bool {
        self.phase == TablePhase::Prep
            && !self.champion_inspect
            && (self.sell_banner_forced
                || matches!(
                    self.drag.as_ref().map(|d| d.source),
                    Some(DragSource::Owned(_))
                ))
    }

    fn set_frame(&mut self, next: usize) {
        let Some(trace) = &self.battle else { return };
        if trace.frames.is_empty() {
            return;
        }
        let clamped = next.min(trace.frames.len() - 1);
        if clamped != self.frame_idx {
            self.prev_frame_idx = Some(self.frame_idx);
            self.frame_idx = clamped;
            self.dirty = true;
        }
    }
}

#[derive(Resource, Default)]
struct GridTextureCache {
    faces: HashMap<GridCardRenderKey, Handle<Image>>,
    backs: HashMap<(GridColor, bool, bool), Handle<Image>>,
}

impl GridTextureCache {
    fn face(
        &mut self,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
        def: &GridCardDef,
        copies: u8,
        warded: bool,
        sealed: bool,
    ) -> Handle<Image> {
        let key = GridCardRenderKey::new(&def.id, copies, warded, sealed);
        if let Some(h) = self.faces.get(&key) {
            return h.clone();
        }
        let h = art.spawn_grid_card_face(images, def, copies, warded, sealed);
        self.faces.insert(key, h.clone());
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
struct GridCardVisual {
    side: Option<Side>,
    slot: Option<usize>,
    mat_handle: Handle<CardSurfaceMaterial>,
}

#[derive(Component)]
struct GridSocketVisual;

#[derive(Component)]
struct GridBeamVisual;

#[derive(Component)]
struct DragGhostVisual;

#[derive(Component)]
struct HeaderInfoRoot;

#[derive(Component)]
struct ChampionBtnText;

#[derive(Component)]
struct EnemyVitalsRoot;

#[derive(Component)]
struct YouVitalsRoot;

#[derive(Component)]
struct BeatCalloutRoot;

#[derive(Component)]
struct QueueStripText;

#[derive(Component)]
struct LogText;

#[derive(Component)]
struct FullLogModal;

#[derive(Component)]
struct FullLogContent;

#[derive(Component)]
struct RunEndModal;

#[derive(Component)]
struct RunEndBodyRoot;

#[derive(Component)]
struct InspectorRoot;

#[derive(Component)]
struct RightPanelTitle;

#[derive(Component)]
struct SellBannerNode;

#[derive(Component)]
struct SellBannerTextRoot;

#[derive(Component)]
struct ScrubberBar;

#[derive(Component)]
struct DynamicOverlayRoot;

#[derive(Component)]
struct AutoplayBtnText;

#[derive(Component)]
struct SpeedBtnText;

#[derive(Component, Clone, Copy)]
enum GridButton {
    ToggleChampion,
    Reroll,
    FreezeOffer(usize),
    Fight,
    StepBack,
    StepForward,
    ToggleAutoplay,
    ToggleSpeed,
    BackToPrep,
    ToggleFullLog,
    ScrubTo(usize),
    NewRun,
}

#[derive(Resource)]
struct GridWalkRunner {
    output_dir: PathBuf,
    step: usize,
    wait_frames: u32,
    done_exit_frames: u32,
}

#[derive(Resource)]
struct OpeningWalkRunner {
    output_dir: PathBuf,
    step: usize,
    wait_frames: u32,
    done_exit_frames: u32,
    run1_outcome: Option<BattleOutcome>,
    run1_has_tax: bool,
}

// ---------------------------------------------------------------------------
// Exact Geometry & Flip Math Helpers
// ---------------------------------------------------------------------------

/// Design-space center `(x, y)` of slot `0..9` on `Side` (horizontally mirrored for Enemy).
pub(crate) fn grid_slot_center(side: Side, slot: usize) -> Vec2 {
    let row = slot / 3;
    let col = slot % 3;
    let vis_col = match side {
        Side::You => col,
        Side::Enemy => 2 - col, // Horizontally mirrored: TR near center, TL far right
    };
    let total_w = 3.0 * GRID_CARD_W + 2.0 * GRID_GAP; // 622px
    let total_h = 3.0 * GRID_CARD_H + 2.0 * GRID_GAP; // 862px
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

/// Design-space center for an active `1.25×` spotlighted card, clamped cleanly below the
/// column header (`STAGE_TOP + 38px`) and above the bottom Rewind Scrubber (`SCRUBBER_TOP - 8px`).
pub(crate) fn spotlight_card_center(side: Side, slot: usize) -> Vec2 {
    let base = grid_slot_center(side, slot);
    let half_h = GRID_CARD_H * SPOTLIGHT_SCALE * 0.5;
    let min_y = STAGE_TOP + 38.0 + half_h;
    let max_y = SCRUBBER_TOP - 8.0 - half_h;
    Vec2::new(base.x, base.y.clamp(min_y, max_y))
}

/// Design-space center `(x, y)` of shop offer `0..5` in `3+2` layout on the Right column.
pub(crate) fn shop_slot_center(idx: usize) -> Vec2 {
    let (row, col, count) = if idx < 3 {
        (0, idx, 3)
    } else {
        (1, idx - 3, 2)
    };
    let gap = 16.0;
    let row_w = count as f32 * SHOP_CARD_W + (count - 1) as f32 * gap;
    let x0 = RIGHT_COL_X + (RIGHT_COL_W - row_w) * 0.5;
    Vec2::new(
        x0 + SHOP_CARD_W * 0.5 + col as f32 * (SHOP_CARD_W + gap),
        SHOP_BENCH_TOP + SHOP_CARD_H * 0.5 + row as f32 * (SHOP_CARD_H + SHOP_ROW_GAP),
    )
}

/// Design-space center `(x, y)` of Reserve Bench slot `0..2` below Shop (total Shop+Bench = 788px).
pub(crate) fn bench_slot_center(idx: usize) -> Vec2 {
    let gap = 24.0;
    let row_w = BENCH_SLOTS as f32 * BENCH_CARD_W + (BENCH_SLOTS - 1) as f32 * gap;
    let x0 = RIGHT_COL_X + (RIGHT_COL_W - row_w) * 0.5;
    let y = SHOP_BENCH_TOP + 2.0 * SHOP_CARD_H + SHOP_ROW_GAP + SHOP_TO_BENCH_GAP + BENCH_CARD_H * 0.5;
    Vec2::new(
        x0 + BENCH_CARD_W * 0.5 + idx as f32 * (BENCH_CARD_W + gap),
        y,
    )
}

fn enemy_vitals_center() -> Vec2 {
    Vec2::new(CENTER_COL_X + CENTER_COL_W * 0.5, STAGE_TOP + VITALS_H * 0.5)
}

fn you_vitals_center() -> Vec2 {
    Vec2::new(
        CENTER_COL_X + CENTER_COL_W * 0.5,
        STAGE_TOP + VITALS_H + CENTER_GAPS[0] + VITALS_H * 0.5,
    )
}

/// Computes single-sided 3D card flip Y-rotation (`0° → +90°`, swap at `t = 0.5`, `-90° → 0°`)
/// so the front-facing quad never enters the backface-culled `90°..270°` range.
pub(crate) fn flip_y_angle_and_second_half(t_norm: f32) -> (f32, bool) {
    let t = t_norm.clamp(0.0, 1.0);
    if t < 0.5 {
        (t * 2.0 * FRAC_PI_2, false)
    } else {
        (-(1.0 - t) * 2.0 * FRAC_PI_2, true)
    }
}

fn unlocked_tier_label(round: u32) -> &'static str {
    match round {
        1..=2 => "TIER I",
        3..=5 => "TIER I–II",
        _ => "TIER I–III",
    }
}

/// Artificial 6-card showcase opponent fixture used ONLY inside `--grid-walk` step 8
/// to demonstrate Ward halo + Sealed chains + Reflect badges on a Round 3 staged board.
/// Normal runs (initial R1, R2–8, and New Run) never use this fixture.
fn walk_fixture_enemy_board() -> GridBoardInput {
    let mut b: GridBoardInput = Default::default();
    b[0] = Some(GridSlotInput::base("vampire").with_ward());
    b[1] = Some(GridSlotInput::base("venom_vial"));
    b[2] = Some(GridSlotInput::base("mirror_trap"));
    b[4] = Some(GridSlotInput::base("sun_idol"));
    b[6] = Some(GridSlotInput::base("cinder"));
    b[8] = Some(GridSlotInput::base("pyromancer"));
    b
}

fn color_for_grid_color(c: GridColor) -> Color {
    let [r, g, b] = c.accent_srgb();
    Color::srgb(r, g, b)
}

fn hit_rect(p: Vec2, center: Vec2, w: f32, h: f32) -> bool {
    (p.x - center.x).abs() <= w * 0.5 && (p.y - center.y).abs() <= h * 0.5
}

fn in_sell_banner(p: Vec2) -> bool {
    p.x >= SELL_BANNER_LEFT
        && p.x <= SELL_BANNER_LEFT + SELL_BANNER_W
        && p.y >= SELL_BANNER_TOP
        && p.y <= SELL_BANNER_TOP + SELL_BANNER_H
}

fn world_to_design(world: Vec2) -> Vec2 {
    Vec2::new(
        world.x * PX_PER_UNIT + DESIGN_W * 0.5,
        DESIGN_H * 0.5 - world.y * PX_PER_UNIT,
    )
}

/// Controller-relative neighbor slots `(label, neighbor_slot)` for hover directional arrows.
fn controller_directions(slot: usize) -> Vec<(&'static str, usize)> {
    let row = slot / 3;
    let col = slot % 3;
    let mut out = Vec::with_capacity(4);
    if row > 0 {
        out.push(("▲ ABOVE", slot - 3));
    }
    if col > 0 {
        out.push(("◀ LEFT", slot - 1));
    }
    if col < 2 {
        out.push(("▶ RIGHT", slot + 1));
    }
    if row < 2 {
        out.push(("▼ BELOW", slot + 3));
    }
    out
}

/// Determines glowing directional target beams `(target_design_pos, beam_color)` for the active beat.
fn compute_spotlight_beams(
    catalog: &GridCatalog,
    frame: &BattleFrame,
) -> Vec<(Vec2, Color)> {
    let (Some(side), Some(slot), Some(card_id)) = (
        frame.active_side,
        frame.active_slot,
        frame.active_card_id.as_deref(),
    ) else {
        return Vec::new();
    };
    let Some(def) = catalog.card(card_id) else {
        return Vec::new();
    };
    let is_golden = frame.grids[side.idx()][slot]
        .as_ref()
        .is_some_and(|c| c.golden);
    let clauses = def.clauses(is_golden);
    let mut targets: Vec<(Vec2, Color)> = Vec::new();
    let foe = side.other();
    let foe_vitals = if foe == Side::Enemy {
        enemy_vitals_center()
    } else {
        you_vitals_center()
    };
    let self_vitals = if side == Side::You {
        you_vitals_center()
    } else {
        enemy_vitals_center()
    };
    let card_col = color_for_grid_color(def.color);

    for cl in clauses {
        match cl.target {
            Target::Player(PlayerTarget::Foe) => {
                let bcol = match cl.primitive {
                    Primitive::ApplyPoison | Primitive::DoublePoisonCapped => EMERALD,
                    Primitive::StripShield | Primitive::StealShield => COBALT,
                    _ => CRIMSON,
                };
                if !targets.iter().any(|(p, _)| p.distance(foe_vitals) < 1.0) {
                    targets.push((foe_vitals, bcol));
                }
            }
            Target::Player(PlayerTarget::Controller) => {
                if !targets.iter().any(|(p, _)| p.distance(self_vitals) < 1.0) {
                    targets.push((self_vitals, EMERALD));
                }
            }
            Target::Slot(SlotTarget::Opposite)
            | Target::Slot(SlotTarget::OppositeColumn)
            | Target::Slot(SlotTarget::OppositePlusFirstAdjacent) => {
                let p = grid_slot_center(foe, slot);
                if !targets.iter().any(|(e, _)| e.distance(p) < 1.0) {
                    targets.push((p, card_col));
                }
            }
            Target::Slot(SlotTarget::Above) if slot >= 3 => {
                targets.push((grid_slot_center(side, slot - 3), SOLAR));
            }
            Target::Slot(SlotTarget::Below) if slot + 3 < GRID_SLOTS => {
                targets.push((grid_slot_center(side, slot + 3), SOLAR));
            }
            Target::Slot(SlotTarget::Left) if !slot.is_multiple_of(3) => {
                targets.push((grid_slot_center(side, slot - 1), SOLAR));
            }
            Target::Slot(SlotTarget::AdjacentAllies | SlotTarget::EmptyAdjacent) => {
                for (_, n) in controller_directions(slot) {
                    targets.push((grid_slot_center(side, n), SOLAR));
                }
            }
            _ => {}
        }
    }

    if targets.is_empty() {
        targets.push((grid_slot_center(foe, slot), card_col));
    }
    targets
}

// ---------------------------------------------------------------------------
// Text Helper (zero tofu symbols via DejaVuSans-Bold)
// ---------------------------------------------------------------------------

fn is_sym_glyph(c: char) -> bool {
    matches!(
        c,
        '★' | '☆' | '◆' | '◇' | '◈' | '✦' | '♥' | '▲' | '▼' | '◀' | '▶' | '×' | '→' | '▸'
    )
}

fn spawn_sym_text(
    parent: &mut ChildSpawnerCommands,
    text: &str,
    fonts: &CardFonts,
    size: f32,
    color: Color,
    bold: bool,
    wrap: bool,
) {
    let base = if bold {
        &fonts.serif_bold
    } else {
        &fonts.serif_regular
    };
    let lb = if wrap {
        LineBreak::WordBoundary
    } else {
        LineBreak::NoWrap
    };
    if !text.chars().any(is_sym_glyph) {
        parent.spawn((
            Text::new(text.to_string()),
            fonts.font(base, size),
            TextColor(color),
            TextLayout::new_with_linebreak(lb),
        ));
        return;
    }
    parent
        .spawn((
            Text::new(""),
            fonts.font(base, size),
            TextColor(color),
            TextLayout::new_with_linebreak(lb),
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
    seed_cfg: Option<Res<TabletopSeed>>,
    walk_cfg: Option<Res<GridWalkConfig>>,
    opening_cfg: Option<Res<OpeningWalkConfig>>,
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

    // Clean dark walnut desk backdrop (params.y = -1.0 disables legacy horizontal midline!)
    let desk_scale = (CAM_Z - DESK_Z) / CAM_Z;
    let desk_w = (DESIGN_W / PX_PER_UNIT) * desk_scale * 1.5;
    let desk_h = (DESIGN_H / PX_PER_UNIT) * desk_scale * 1.5;
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(desk_w, desk_h))),
        MeshMaterial3d(desk_mats.add(DeskMaterial {
            params: Vec4::new(PX_PER_UNIT / desk_scale, -1.0, 0.0, 0.0),
        })),
        Transform::from_xyz(0.0, 0.0, DESK_Z),
    ));

    let seed = walk_cfg
        .as_ref()
        .map(|c| c.seed)
        .or_else(|| opening_cfg.as_ref().map(|c| c.seed))
        .or_else(|| seed_cfg.as_ref().map(|c| c.0))
        .unwrap_or(DEFAULT_TABLETOP_SEED);
    let (run, champion_record, enemy_opponent) = GridTableState::new_run_parts(seed);
    let champion_board = champion_record.board.slots.clone();
    let enemy_board = enemy_opponent.board.clone();
    let first_inspected = Some(InspectedCard {
        card_id: "sun_idol".to_string(),
        copies: 1,
        warded: false,
        sealed: false,
        source_label: "Starter Catalog".to_string(),
    });

    commands.insert_resource(GridTableState {
        run,
        phase: TablePhase::Prep,
        champion_inspect: false,
        champion_record,
        champion_board,
        enemy_opponent,
        enemy_board,
        battle: None,
        frame_idx: 0,
        prev_frame_idx: None,
        autoplay: false,
        speed_fast: false,
        autoplay_timer: 0.0,
        full_log_open: false,
        sell_banner_forced: false,
        status_banner: "Drag cards to place/stack/sell · Click any card to inspect".to_string(),
        inspected: first_inspected,
        hovered_grid: None,
        drag: None,
        flips: Vec::new(),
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
    } else if let Some(cfg) = opening_cfg {
        let _ = std::fs::create_dir_all(&cfg.output_dir);
        commands.insert_resource(OpeningWalkRunner {
            output_dir: cfg.output_dir.clone(),
            step: 0,
            wait_frames: 16,
            done_exit_frames: 0,
            run1_outcome: None,
            run1_has_tax: false,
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
            // Dynamic overlay layer for empty socket 1..9 indices, hover directional arrows,
            // Shop Freeze pills, and Battle Preview chips (stays under modals & sell banner)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(DESIGN_W),
                    height: Val::Px(DESIGN_H),
                    ..default()
                },
                Pickable::IGNORE,
                DynamicOverlayRoot,
            ));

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
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(18.0),
                        ..default()
                    },
                    HeaderInfoRoot,
                ));

                h.spawn((
                    Button,
                    Node {
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(SUBPANEL_BG),
                    BorderColor::all(BRASS),
                    GridButton::ToggleChampion,
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new("★ CHAMPION INSPECT"),
                        fonts.font(&fonts.serif_bold, 14.5),
                        TextColor(BRASS_HI),
                        TextLayout::new_with_linebreak(LineBreak::NoWrap),
                        ChampionBtnText,
                    ));
                });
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
                spawn_sym_text(
                    l,
                    "YOUR 3×3 GRID  ·  SWEEP 1 → 9",
                    &fonts,
                    15.5,
                    BRASS,
                    true,
                    false,
                );
            });

            // Right Column header label (Shop / Champion / Enemy Mirrored 3×3)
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
                    Text::new("SHOP (3g · Reroll 1g · Freeze free)  &  2-SLOT BENCH"),
                    fonts.font(&fonts.serif_bold, 15.5),
                    TextColor(BRASS),
                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                    RightPanelTitle,
                ));
            });

            // Drag-only Sell Drop Banner sliding cleanly over top of Shop (+2g / +4g / +6g)
            // GlobalZIndex(25) ensures clean layering above floating drag ghosts!
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(SELL_BANNER_LEFT),
                    top: Val::Px(SELL_BANNER_TOP),
                    width: Val::Px(SELL_BANNER_W),
                    height: Val::Px(SELL_BANNER_H),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.5)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(SELL_BG),
                BorderColor::all(CRIMSON),
                GlobalZIndex(25),
                SellBannerNode,
            ))
            .with_children(|s| {
                s.spawn((
                    Node {
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    SellBannerTextRoot,
                ));
            });

            // Center Column (430×950 EXACT §6 vertical budget: 910px panels + 40px gaps = 950px)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(CENTER_COL_X),
                    top: Val::Px(STAGE_TOP),
                    width: Val::Px(CENTER_COL_W),
                    height: Val::Px(STAGE_H),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                // 1. Enemy Vitals (84px + 7px gap)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(VITALS_H),
                        margin: UiRect::bottom(Val::Px(CENTER_GAPS[0])),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(CRIMSON),
                    EnemyVitalsRoot,
                ));

                // 2. You Vitals (84px + 7px gap)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(VITALS_H),
                        margin: UiRect::bottom(Val::Px(CENTER_GAPS[1])),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(SOLAR),
                    YouVitalsRoot,
                ));

                // 3. Active Beat Callout (86px + 7px gap)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(BEAT_CALLOUT_H),
                        margin: UiRect::bottom(Val::Px(CENTER_GAPS[2])),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(4.0),
                        border: UiRect::all(Val::Px(1.2)),
                        ..default()
                    },
                    BackgroundColor(SUBPANEL_BG),
                    BorderColor::all(BRASS),
                    BeatCalloutRoot,
                ));

                // 4. Pending Queue Strip (54px + 7px gap)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(QUEUE_STRIP_H),
                        margin: UiRect::bottom(Val::Px(CENTER_GAPS[3])),
                        padding: UiRect::horizontal(Val::Px(12.0)),
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("QUEUE: empty · Sweep 1 → 9"),
                        fonts.font(&fonts.serif_regular, 13.5),
                        TextColor(MUTED),
                        QueueStripText,
                    ));
                });

                // 5. Controls (84px + 6px gap)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(CONTROLS_H),
                        margin: UiRect::bottom(Val::Px(CENTER_GAPS[4])),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|ctrl| {
                    // Row 1: Combat & Playback controls
                    ctrl.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            column_gap: Val::Px(5.0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|r1| {
                        let row1 = [
                            ("FIGHT", GridButton::Fight, SOLAR, true),
                            ("◀ Step", GridButton::StepBack, COBALT, false),
                            ("Step ▶", GridButton::StepForward, COBALT, false),
                        ];
                        for (label, tag, border_col, primary) in row1 {
                            r1.spawn((
                                Button,
                                Node {
                                    padding: UiRect::axes(Val::Px(11.0), Val::Px(7.0)),
                                    border: UiRect::all(Val::Px(1.5)),
                                    ..default()
                                },
                                BackgroundColor(if primary {
                                    Color::srgba(0.32, 0.23, 0.08, 0.96)
                                } else {
                                    SUBPANEL_BG
                                }),
                                BorderColor::all(border_col),
                                tag,
                            ))
                            .with_children(|btn| {
                                spawn_sym_text(
                                    btn,
                                    label,
                                    &fonts,
                                    13.5,
                                    if primary { BRASS_HI } else { PARCHMENT },
                                    true,
                                    false,
                                );
                            });
                        }

                        // Autoplay toggle button
                        r1.spawn((
                            Button,
                            Node {
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.5)),
                                ..default()
                            },
                            BackgroundColor(SUBPANEL_BG),
                            BorderColor::all(EMERALD),
                            GridButton::ToggleAutoplay,
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                Text::new("Auto"),
                                fonts.font(&fonts.serif_bold, 13.5),
                                TextColor(PARCHMENT),
                                TextLayout::new_with_linebreak(LineBreak::NoWrap),
                                AutoplayBtnText,
                            ));
                        });

                        // Speed toggle button
                        r1.spawn((
                            Button,
                            Node {
                                padding: UiRect::axes(Val::Px(9.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.5)),
                                ..default()
                            },
                            BackgroundColor(SUBPANEL_BG),
                            BorderColor::all(BRASS_DIM),
                            GridButton::ToggleSpeed,
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                Text::new("1×"),
                                fonts.font(&fonts.serif_bold, 13.5),
                                TextColor(BRASS),
                                TextLayout::new_with_linebreak(LineBreak::NoWrap),
                                SpeedBtnText,
                            ));
                        });
                    });

                    // Row 2: Prep actions + Manual Step keyboard legend
                    ctrl.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            column_gap: Val::Px(6.0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|r2| {
                        for (label, tag, border_col) in [
                            ("Reroll 1g", GridButton::Reroll, BRASS),
                            ("Prep", GridButton::BackToPrep, EMERALD),
                        ] {
                            r2.spawn((
                                Button,
                                Node {
                                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                                    border: UiRect::all(Val::Px(1.2)),
                                    ..default()
                                },
                                BackgroundColor(SUBPANEL_BG),
                                BorderColor::all(border_col),
                                tag,
                            ))
                            .with_children(|btn| {
                                btn.spawn((
                                    Text::new(label),
                                    fonts.font(&fonts.serif_bold, 13.0),
                                    TextColor(PARCHMENT),
                                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                                ));
                            });
                        }
                        spawn_sym_text(
                            r2,
                            "Keys: Space / → step · ← rewind",
                            &fonts,
                            12.5,
                            MUTED,
                            false,
                            false,
                        );
                    });
                });

                // 6. Last 3 Beats Log (108px + 6px gap) — clickable for Full Battle Log modal!
                c.spawn((
                    Button,
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(LOG_H),
                        margin: UiRect::bottom(Val::Px(CENTER_GAPS[5])),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::all(Val::Px(1.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS_DIM),
                    GridButton::ToggleFullLog,
                ))
                .with_children(|b| {
                    b.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|hdr| {
                        hdr.spawn((
                            Text::new("LAST 3 BEATS"),
                            fonts.font(&fonts.serif_bold, 12.0),
                            TextColor(BRASS),
                            TextLayout::new_with_linebreak(LineBreak::NoWrap),
                        ));
                        spawn_sym_text(hdr, "CLICK FOR FULL LOG ▸", &fonts, 11.0, MUTED, false, false);
                    });
                    b.spawn((
                        Text::new("Log ready."),
                        fonts.font(&fonts.serif_regular, 13.0),
                        TextColor(PARCHMENT),
                        LogText,
                    ));
                });

                // 7. Dedicated Card Inspector (410px, 0px bottom margin)
                c.spawn((
                    Node {
                        width: Val::Px(CENTER_COL_W),
                        height: Val::Px(INSPECTOR_H),
                        padding: UiRect::all(Val::Px(14.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        border: UiRect::all(Val::Px(1.5)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS),
                    InspectorRoot,
                ));
            });

            // Full-Width Bottom Rewind Scrubber (1860×52)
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
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS_DIM),
                ScrubberBar,
            ));

            // Full Battle Log Modal Overlay (opened by clicking Last 3 Beats)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(510.0),
                    top: Val::Px(120.0),
                    width: Val::Px(900.0),
                    height: Val::Px(820.0),
                    padding: UiRect::all(Val::Px(20.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    display: Display::None,
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.032, 0.026, 0.98)),
                BorderColor::all(BRASS),
                GlobalZIndex(35),
                FullLogModal,
            ))
            .with_children(|m| {
                m.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|top| {
                    top.spawn((
                        Text::new("FULL BATTLE CHRONICLE"),
                        fonts.font(&fonts.serif_bold, 20.0),
                        TextColor(BRASS_HI),
                        TextLayout::new_with_linebreak(LineBreak::NoWrap),
                    ));
                    top.spawn((
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            ..default()
                        },
                        BackgroundColor(SUBPANEL_BG),
                        BorderColor::all(CRIMSON),
                        GridButton::ToggleFullLog,
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            Text::new("Close (Esc)"),
                            fonts.font(&fonts.serif_bold, 13.5),
                            TextColor(PARCHMENT),
                            TextLayout::new_with_linebreak(LineBreak::NoWrap),
                        ));
                    });
                });
                m.spawn((
                    Text::new("No battle events yet."),
                    fonts.font(&fonts.serif_regular, 14.5),
                    TextColor(PARCHMENT),
                    FullLogContent,
                ));
            });

            // Run End Screen Modal Overlay (full-screen dim scrim + opaque brass-framed plaque)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(DESIGN_W),
                    height: Val::Px(DESIGN_H),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.01, 0.008, 0.006, 0.72)),
                GlobalZIndex(40),
                RunEndModal,
            ))
            .with_children(|scrim| {
                scrim
                    .spawn((
                        Node {
                            width: Val::Px(840.0),
                            padding: UiRect::all(Val::Px(30.0)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(16.0),
                            border: UiRect::all(Val::Px(2.5)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.055, 0.044, 0.034)),
                        BorderColor::all(BRASS_HI),
                    ))
                    .with_children(|m| {
                        m.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(12.0),
                                ..default()
                            },
                            Pickable::IGNORE,
                            RunEndBodyRoot,
                        ));
                        m.spawn((
                            Button,
                            Node {
                                margin: UiRect::top(Val::Px(8.0)),
                                padding: UiRect::axes(Val::Px(28.0), Val::Px(12.0)),
                                border: UiRect::all(Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.24, 0.18, 0.06, 0.98)),
                            BorderColor::all(SOLAR),
                            GridButton::NewRun,
                        ))
                        .with_children(|btn| {
                            spawn_sym_text(btn, "★ START NEW RUN", &fonts, 17.5, BRASS_HI, true, false);
                        });
                    });
            });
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
// Button, Keyboard & Pointer Drag/Hover Handlers
// ---------------------------------------------------------------------------

fn handle_grid_buttons(
    mut state: ResMut<GridTableState>,
    interactions: Query<(&Interaction, &GridButton), Changed<Interaction>>,
) {
    for (inter, btn) in &interactions {
        if *inter != Interaction::Pressed {
            continue;
        }
        match *btn {
            GridButton::ToggleChampion => {
                if state.phase == TablePhase::Prep {
                    state.champion_inspect = !state.champion_inspect;
                    state.sell_banner_forced = false;
                    state.drag = None;
                    if state.champion_inspect {
                        state.inspected = state
                            .champion_board
                            .iter()
                            .flatten()
                            .next()
                            .map(|c| InspectedCard {
                                card_id: c.card_id.clone(),
                                copies: if c.golden { 3 } else { 1 },
                                warded: c.warded,
                                sealed: false,
                                source_label: "Today's Champion (R8)".to_string(),
                            });
                        state.status_banner =
                            "Inspecting Today's Champion (mirrored 3×3) — plan mirror-slot counters"
                                .to_string();
                    } else {
                        state.status_banner = "Returned to Shop & Bench".to_string();
                    }
                    state.dirty = true;
                }
            }
            GridButton::Reroll => {
                if state.phase == TablePhase::Prep
                    && !state.champion_inspect
                    && state.run.reroll_shop().is_ok()
                {
                    state.status_banner = "Rerolled shop (-1g)".to_string();
                    state.dirty = true;
                }
            }
            GridButton::FreezeOffer(idx) => {
                if state.phase == TablePhase::Prep
                    && !state.champion_inspect
                    && let Some(Some(offer)) = state.run.shop.get_mut(idx)
                {
                    offer.frozen = !offer.frozen;
                    state.status_banner = if offer.frozen {
                        format!("Frozen shop slot {} (free)", idx + 1)
                    } else {
                        format!("Unfroze shop slot {}", idx + 1)
                    };
                    state.dirty = true;
                }
            }
            GridButton::Fight => {
                if state.phase == TablePhase::Prep {
                    let enemy = state.enemy_board.clone();
                    let trace = state.run.fight(&enemy);
                    state.battle = Some(trace);
                    state.frame_idx = 0;
                    state.prev_frame_idx = None;
                    state.phase = TablePhase::Battle;
                    state.champion_inspect = false;
                    state.sell_banner_forced = false;
                    state.autoplay = false;
                    state.autoplay_timer = 0.0;
                    state.drag = None;
                    state.inspected = None;
                    state.flips.clear();
                    state.status_banner =
                        "Battle started — all cards face-down behind colored backs".to_string();
                    state.dirty = true;
                }
            }
            GridButton::StepBack => {
                if state.phase == TablePhase::Battle && state.frame_idx > 0 {
                    state.autoplay = false;
                    let target = state.frame_idx - 1;
                    state.set_frame(target);
                }
            }
            GridButton::StepForward => {
                if state.phase == TablePhase::Battle {
                    state.autoplay = false;
                    let target = state.frame_idx + 1;
                    state.set_frame(target);
                }
            }
            GridButton::ToggleAutoplay => {
                if state.phase == TablePhase::Battle {
                    state.autoplay = !state.autoplay;
                    state.autoplay_timer = 0.0;
                    state.dirty = true;
                }
            }
            GridButton::ToggleSpeed => {
                state.speed_fast = !state.speed_fast;
                state.dirty = true;
            }
            GridButton::BackToPrep => {
                if state.phase == TablePhase::Battle {
                    if let Some(b) = state.battle.take() {
                        state.run.finish_battle_to_next_shop(b.outcome);
                    }
                    state.phase = TablePhase::Prep;
                    state.frame_idx = 0;
                    state.prev_frame_idx = None;
                    state.autoplay = false;
                    state.flips.clear();
                    state.full_log_open = false;
                    if state.run.status == RunStatus::InProgress {
                        state.assign_round_opponent();
                        if state.run.round == MAX_ROUNDS {
                            state.status_banner = if state.run.r8_attempts > 0 {
                                format!(
                                    "R8 Counter-Tune Shop · Attempt {}/{} ({}g retry stipend)",
                                    state.run.r8_attempts + 1,
                                    R8_MAX_ATTEMPTS,
                                    R8_RETRY_STIPEND
                                )
                            } else {
                                "Round 8: Today's Visible Champion awaits!".to_string()
                            };
                        } else {
                            state.status_banner =
                                "Returned to Prep (battle-is-a-copy restored intact)".to_string();
                        }
                    } else {
                        state.status_banner = match state.run.status {
                            RunStatus::ChampionVictory => "Champion Defeated — Run Complete!".into(),
                            RunStatus::RunDefeat => "0 Lives Remaining — Run Defeat".into(),
                            RunStatus::FailedClear => "3/3 Round 8 Attempts Used — Failed Clear".into(),
                            RunStatus::InProgress => String::new(),
                        };
                    }
                    state.dirty = true;
                }
            }
            GridButton::ToggleFullLog => {
                state.full_log_open = !state.full_log_open;
                state.dirty = true;
            }
            GridButton::ScrubTo(idx) => {
                if state.phase == TablePhase::Battle {
                    state.autoplay = false;
                    state.set_frame(idx);
                }
            }
            GridButton::NewRun => {
                let next_seed = state.run.rng_state.wrapping_add(1);
                state.reset_run_for_seed(next_seed);
                state.status_banner =
                    "New 8-Round Run started — Drag Shop/Grid cards to Buy, Stack, or Sell".into();
            }
        }
    }
}

fn handle_grid_keyboard(mut state: ResMut<GridTableState>, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::Escape) && state.full_log_open {
        state.full_log_open = false;
        state.dirty = true;
        return;
    }
    if state.phase == TablePhase::Battle {
        if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::ArrowRight) {
            state.autoplay = false;
            let next = state.frame_idx + 1;
            state.set_frame(next);
        }
        if keys.just_pressed(KeyCode::ArrowLeft) && state.frame_idx > 0 {
            state.autoplay = false;
            let prev = state.frame_idx - 1;
            state.set_frame(prev);
        }
    }
}

fn handle_pointer_interaction(
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut state: ResMut<GridTableState>,
) {
    let Ok(win) = windows.single() else { return };
    let Ok((cam, cam_gt)) = cams.single() else { return };
    let Some(world) = cursor_on_plane_z(cam, cam_gt, win, REST_Z) else {
        return;
    };
    let cursor = world_to_design(world);

    // Update hover slot for controller-relative directional arrows
    let mut new_hover: Option<(Side, usize)> = None;
    for slot in 0..GRID_SLOTS {
        if hit_rect(cursor, grid_slot_center(Side::You, slot), GRID_CARD_W, GRID_CARD_H) {
            new_hover = Some((Side::You, slot));
            break;
        }
    }
    if new_hover.is_none() && (state.phase == TablePhase::Battle || state.champion_inspect) {
        for slot in 0..GRID_SLOTS {
            if hit_rect(cursor, grid_slot_center(Side::Enemy, slot), GRID_CARD_W, GRID_CARD_H) {
                new_hover = Some((Side::Enemy, slot));
                break;
            }
        }
    }
    if new_hover != state.hovered_grid {
        state.hovered_grid = new_hover;
        state.dirty = true;
    }

    // Update active drag position
    if let Some(drag) = state.drag.as_mut() {
        drag.design_pos = cursor;
        drag.over_sell =
            matches!(drag.source, DragSource::Owned(_)) && in_sell_banner(cursor);
    }

    // Mouse press: inspect any card or start dragging in Prep
    if mouse.just_pressed(MouseButton::Left) {
        match state.phase {
            TablePhase::Prep => {
                // 1. Your 3×3 Grid
                for slot in 0..GRID_SLOTS {
                    if hit_rect(cursor, grid_slot_center(Side::You, slot), GRID_CARD_W, GRID_CARD_H)
                        && let Some(owned) = state.run.grid[slot].clone()
                    {
                        state.inspected = Some(InspectedCard {
                            card_id: owned.card_id.clone(),
                            copies: owned.copies,
                            warded: owned.next_battle_ward,
                            sealed: false,
                            source_label: format!("Your Grid · {} (#{})", slot_name(slot), slot + 1),
                        });
                        if !state.champion_inspect {
                            state.drag = Some(DragState {
                                source: DragSource::Owned(OwnedSlot::Grid(slot)),
                                card_id: owned.card_id,
                                copies: owned.copies,
                                warded: owned.next_battle_ward,
                                design_pos: cursor,
                                over_sell: false,
                            });
                        }
                        state.dirty = true;
                        return;
                    }
                }
                if state.champion_inspect {
                    // Inspect Champion card on mirrored right grid
                    for slot in 0..GRID_SLOTS {
                        if hit_rect(cursor, grid_slot_center(Side::Enemy, slot), GRID_CARD_W, GRID_CARD_H)
                            && let Some(champ) = state.champion_board[slot].clone()
                        {
                            state.inspected = Some(InspectedCard {
                                card_id: champ.card_id,
                                copies: if champ.golden { 3 } else { 1 },
                                warded: champ.warded,
                                sealed: false,
                                source_label: format!(
                                    "Today's Champion · {} (#{})",
                                    slot_name(slot),
                                    slot + 1
                                ),
                            });
                            state.dirty = true;
                            return;
                        }
                    }
                } else {
                    // 2. Shop offers (3+2)
                    for (idx, offer) in state.run.shop.iter().enumerate().take(5) {
                        if hit_rect(cursor, shop_slot_center(idx), SHOP_CARD_W, SHOP_CARD_H - 22.0)
                            && let Some(off) = offer.clone()
                        {
                            state.inspected = Some(InspectedCard {
                                card_id: off.card_id.clone(),
                                copies: 1,
                                warded: false,
                                sealed: false,
                                source_label: format!("Shop Offer #{} (3g)", idx + 1),
                            });
                            state.drag = Some(DragState {
                                source: DragSource::Shop(idx),
                                card_id: off.card_id,
                                copies: 1,
                                warded: false,
                                design_pos: cursor,
                                over_sell: false,
                            });
                            state.dirty = true;
                            return;
                        }
                    }
                    // 3. Reserve Bench (2 slots)
                    for idx in 0..BENCH_SLOTS {
                        if hit_rect(cursor, bench_slot_center(idx), BENCH_CARD_W, BENCH_CARD_H)
                            && let Some(owned) = state.run.bench[idx].clone()
                        {
                            state.inspected = Some(InspectedCard {
                                card_id: owned.card_id.clone(),
                                copies: owned.copies,
                                warded: owned.next_battle_ward,
                                sealed: false,
                                source_label: format!("Reserve Bench #{}", idx + 1),
                            });
                            state.drag = Some(DragState {
                                source: DragSource::Owned(OwnedSlot::Bench(idx)),
                                card_id: owned.card_id,
                                copies: owned.copies,
                                warded: owned.next_battle_ward,
                                design_pos: cursor,
                                over_sell: false,
                            });
                            state.dirty = true;
                            return;
                        }
                    }
                }
            }
            TablePhase::Battle => {
                // Click any REVEALED card on either grid to inspect (never reveals face-down cards!)
                let inspected = state
                    .battle
                    .as_ref()
                    .and_then(|b| b.frames.get(state.frame_idx))
                    .and_then(|frame| {
                        for side in [Side::You, Side::Enemy] {
                            for slot in 0..GRID_SLOTS {
                                if hit_rect(
                                    cursor,
                                    grid_slot_center(side, slot),
                                    GRID_CARD_W,
                                    GRID_CARD_H,
                                ) && let Some(card) = &frame.grids[side.idx()][slot]
                                    && card.face == CardFaceState::Revealed
                                {
                                    return Some(InspectedCard {
                                        card_id: card.card_id.clone(),
                                        copies: if card.golden { 3 } else { 1 },
                                        warded: card.warded,
                                        sealed: card.sealed,
                                        source_label: format!(
                                            "{:?} · {} (#{})",
                                            side,
                                            slot_name(slot),
                                            slot + 1
                                        ),
                                    });
                                }
                            }
                        }
                        None
                    });
                if let Some(insp) = inspected {
                    state.inspected = Some(insp);
                    state.dirty = true;
                }
            }
        }
    }

    // Mouse release: resolve Drag-and-Drop (Buy, Move/Stack, or Sell onto Sell Drop Banner)
    if mouse.just_released(MouseButton::Left)
        && let Some(drag) = state.drag.take()
    {
        if matches!(drag.source, DragSource::Owned(_)) && in_sell_banner(cursor) {
            if let DragSource::Owned(slot) = drag.source
                && let Ok(refund) = state.run.sell(slot)
            {
                state.status_banner = format!("Sold {} for +{refund}g", drag.card_id);
            }
        } else {
            let mut drop_target: Option<OwnedSlot> = None;
            for slot in 0..GRID_SLOTS {
                if hit_rect(cursor, grid_slot_center(Side::You, slot), GRID_CARD_W, GRID_CARD_H) {
                    drop_target = Some(OwnedSlot::Grid(slot));
                    break;
                }
            }
            if drop_target.is_none() {
                for idx in 0..BENCH_SLOTS {
                    if hit_rect(cursor, bench_slot_center(idx), BENCH_CARD_W, BENCH_CARD_H) {
                        drop_target = Some(OwnedSlot::Bench(idx));
                        break;
                    }
                }
            }
            if let Some(target) = drop_target {
                match drag.source {
                    DragSource::Shop(shop_idx) => {
                        if let Ok(dest) = state.run.buy_to_slot(shop_idx, target) {
                            state.status_banner = format!("Bought {} → {:?}", drag.card_id, dest);
                        }
                    }
                    DragSource::Owned(from) => {
                        if let Ok(dest) = state.run.move_or_stack(from, target) {
                            state.status_banner = format!("Placed {} → {:?}", drag.card_id, dest);
                        }
                    }
                }
            }
        }
        state.dirty = true;
    }
}

// ---------------------------------------------------------------------------
// Autoplay & Smooth Single-Sided 3D Flip Animation (`0°→+90°` swap `-90°→0°`)
// ---------------------------------------------------------------------------

fn tick_autoplay_and_flips(
    time: Res<Time>,
    mut state: ResMut<GridTableState>,
    mut cards: Query<(&GridCardVisual, &mut Transform)>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut ghost_q: Query<&mut Transform, (With<DragGhostVisual>, Without<GridCardVisual>)>,
) {
    let dt = time.delta_secs();

    // Update floating 3D drag ghost position cleanly every frame
    if let Some(drag) = &state.drag {
        let wp = to_world_at(drag.design_pos, DRAG_GHOST_Z);
        for mut tf in &mut ghost_q {
            tf.translation = Vec3::new(wp.x, wp.y, DRAG_GHOST_Z);
        }
    }

    // Advance Autoplay timer in Battle
    if state.phase == TablePhase::Battle && state.autoplay {
        let step_period = if state.speed_fast { 0.45 } else { 0.95 };
        state.autoplay_timer += dt;
        if state.autoplay_timer >= step_period {
            state.autoplay_timer = 0.0;
            let total = state.battle.as_ref().map_or(0, |b| b.frames.len());
            if state.frame_idx + 1 < total {
                let next = state.frame_idx + 1;
                state.set_frame(next);
            } else {
                state.autoplay = false;
                state.dirty = true;
            }
        }
    }

    // Advance active single-sided 3D card flips (0°→+90°, swap at t=0.5, -90°→0°)
    if state.flips.is_empty() {
        return;
    }
    for anim in &mut state.flips {
        anim.elapsed = (anim.elapsed + dt).min(anim.duration);
        let t = (anim.elapsed / anim.duration).clamp(0.0, 1.0);
        let (angle_y, second_half) = flip_y_angle_and_second_half(t);

        for (vis, mut tf) in &mut cards {
            if vis.side == Some(anim.side) && vis.slot == Some(anim.slot) {
                tf.rotation = Quat::from_rotation_y(angle_y);
                if second_half
                    && !anim.swapped
                    && let Some(mat) = surface_mats.get_mut(&vis.mat_handle)
                {
                    mat.face_texture = anim.to_tex.clone();
                    anim.swapped = true;
                }
            }
        }
    }
    state.flips.retain(|a| a.elapsed < a.duration);
}

// ---------------------------------------------------------------------------
// Extended `--grid-walk <dir>` Driver (8 Complete 1080p Verification Captures)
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
        // 1/8: Prep Shop + Bench (zero PWR/HP, Cinder sigil fallback, brass 1..9 empty sockets,
        // directional hover arrows on Center slot 4, Freeze badge, carryover hint)
        0 => {
            state.run.gold = 30;
            state.run.round = 3; // Unlock 5 Shop slots (3+2 layout) & Tier I–II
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
            state.run.shop = vec![
                Some(ShopOffer { card_id: "venom_vial".into(), frozen: false }),
                Some(ShopOffer { card_id: "pyromancer".into(), frozen: true }),
                Some(ShopOffer { card_id: "pyromancer".into(), frozen: false }),
                Some(ShopOffer { card_id: "sun_idol".into(), frozen: false }),
                Some(ShopOffer { card_id: "witch".into(), frozen: false }),
            ];
            state.run.buy_to_slot(0, OwnedSlot::Bench(0)).expect("buy venom_vial to Bench 0");
            state.hovered_grid = Some((Side::You, 4)); // Show ▲ Above / ▼ Below / ◀ Left / ▶ Right!
            state.inspected = Some(InspectedCard {
                card_id: "cinder".into(),
                copies: 1,
                warded: false,
                sealed: false,
                source_label: "Your Grid · TM (#2) · Sigil Art".into(),
            });
            state.status_banner = "Walk 1/8: Prep Shop (3+2) + Bench + Sigil Art + Hover Arrows".into();
            state.dirty = true;
            runner.step = 1;
            runner.wait_frames = 14;
        }
        1 => {
            let p = runner.output_dir.join("01_prep_shop_bench.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 2;
            runner.wait_frames = 14;
        }
        // 2/8: Stack Lv.1 -> Lv.2 (Sun Idol ◆◆) & Instant 3-copy Golden Collapse (Pyromancer ★ GOLDEN)
        2 => {
            state.hovered_grid = None;
            state.run.buy_to_slot(1, OwnedSlot::Grid(0)).expect("stack Lv.2 pyromancer");
            assert_eq!(state.run.grid[0].as_ref().unwrap().copies, 2);
            let dest = state.run.buy_to_slot(2, OwnedSlot::Bench(1)).expect("collapse Golden");
            assert!(state.run.get_owned(dest).unwrap().is_golden());
            state.run.move_or_stack(dest, OwnedSlot::Grid(0)).expect("move Golden to TL");
            assert!(state.run.grid[0].as_ref().unwrap().is_golden());
            state.run.buy_to_slot(3, OwnedSlot::Grid(4)).expect("stack Lv.2 sun_idol");
            assert_eq!(state.run.grid[4].as_ref().unwrap().copies, 2);
            // Move Venom Vial from Bench to MR (slot 5)
            state.run.move_or_stack(OwnedSlot::Bench(0), OwnedSlot::Grid(5)).expect("move venom_vial");
            state.inspected = Some(InspectedCard {
                card_id: "pyromancer".into(),
                copies: 3,
                warded: false,
                sealed: false,
                source_label: "Your Grid · TL (#1) · ★ GOLDEN".into(),
            });
            state.status_banner = "Walk 2/8: Lv.2 (Sun Idol ◆◆) & Golden Foil Collapse (Pyromancer ★)".into();
            state.dirty = true;
            runner.step = 3;
            runner.wait_frames = 14;
        }
        3 => {
            let p = runner.output_dir.join("02_stack_lv2_golden.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 4;
            runner.wait_frames = 14;
        }
        // 3/8: Drag-Only Sell Drop Banner active over Shop (+2g/+4g/+6g) + floating drag ghost
        4 => {
            state.sell_banner_forced = true;
            state.drag = Some(DragState {
                source: DragSource::Owned(OwnedSlot::Grid(2)),
                card_id: "mirror_trap".into(),
                copies: 1,
                warded: false,
                design_pos: Vec2::new(SELL_BANNER_LEFT + SELL_BANNER_W * 0.5, SELL_BANNER_TOP + 150.0),
                over_sell: true,
            });
            state.status_banner = "Walk 3/8: Drag-Only Sell Drop Banner (+2g / +4g / +6g)".into();
            state.dirty = true;
            runner.step = 5;
            runner.wait_frames = 14;
        }
        5 => {
            let p = runner.output_dir.join("03_sell_banner.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 6;
            runner.wait_frames = 12;
        }
        // 4/8: Complete sell (+2g verified), then open Today's Champion Inspect view
        6 => {
            state.drag = None;
            state.sell_banner_forced = false;
            let gold_before = state.run.gold;
            let refund = state.run.sell(OwnedSlot::Grid(2)).expect("sell mirror_trap");
            assert_eq!(refund, 2);
            assert_eq!(state.run.gold, gold_before + 2);

            state.champion_inspect = true;
            state.inspected = Some(InspectedCard {
                card_id: "aegis_pulse".into(),
                copies: 1,
                warded: false,
                sealed: false,
                source_label: "Today's Champion · BM (#8) · Sigil Art".into(),
            });
            state.status_banner = "Walk 4/8: Today's Champion Inspect (Mirrored 3×3 Grid)".into();
            state.dirty = true;
            runner.step = 7;
            runner.wait_frames = 14;
        }
        7 => {
            let p = runner.output_dir.join("04_champion_inspect.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 8;
            runner.wait_frames = 10;
        }
        // 5/8: Battle Start — All cards face-down behind colored backs (demonstrating Ward halo & Sealed chains!)
        8 => {
            state.champion_inspect = false;
            // Give Your slot 4 (Sun Idol) next-battle Ward so Ward halo renders on Your face-down back too
            if let Some(c) = state.run.grid[4].as_mut() {
                c.next_battle_ward = true;
            }
            let grid_before = state.run.grid.clone();
            let you_in = state.run.to_battle_input();
            let enemy = walk_fixture_enemy_board();
            let trace_a = simulate(&state.run.catalog, &you_in, &enemy);
            let trace_b = simulate(&state.run.catalog, &you_in, &enemy);
            assert_eq!(trace_a, trace_b, "grid-walk battle determinism check failed!");
            let mut trace = state.run.fight(&enemy);
            assert_eq!(trace, trace_a);
            assert_eq!(state.run.grid, grid_before, "battle-is-a-copy restore check failed!");
            for side in 0..2 {
                for c in trace.frames[0].grids[side].iter().flatten() {
                    assert_eq!(c.face, CardFaceState::FaceDown, "Frame 0 must be 100% face-down");
                }
            }
            // Annotate one enemy back as Sealed in Frame 0 purely to visually verify Sealed chains
            // on a face-down colored back alongside Ward halo (without mutating Run/Shop state).
            let mut walk_trace = trace.clone();
            if let Some(c) = walk_trace.frames[0].grids[1][2].as_mut() {
                c.sealed = true;
            }
            // Also ensure a Reflect badge is exercised on Frame 4 for visual verification in capture 7
            let commit_idx = 4.min(walk_trace.frames.len() - 1);
            walk_trace.frames[commit_idx].vitals[0].reflect = Some(ReflectKind::Half);
            walk_trace.frames[commit_idx].vitals[1].reflect = Some(ReflectKind::Full);
            trace = walk_trace;

            state.battle = Some(trace);
            state.frame_idx = 0;
            state.prev_frame_idx = None;
            state.phase = TablePhase::Battle;
            state.inspected = None;
            state.status_banner = "Walk 5/8: Battle Face-Down Colored Backs (Ward Halo + Sealed Chains)".into();
            state.dirty = true;
            runner.step = 9;
            runner.wait_frames = 14;
        }
        9 => {
            let p = runner.output_dir.join("05_battle_facedown_ward_sealed.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 10;
            runner.wait_frames = 12;
        }
        // 6/8: 3D Flip Spotlight on Pair 1 Preview frame (1.25× lifted card, directional beam,
        // pending preview chips, uncommitted HP bars, Center Card Inspector showing revealed card)
        10 => {
            state.set_frame(1);
            if let Some(b) = &state.battle {
                assert_eq!(b.frames[state.frame_idx].kind, FrameKind::Preview);
            }
            state.status_banner = "Walk 6/8: 3D Flip Spotlight — Preview Beat (1.25×, Beam, HP Uncommitted)".into();
            state.dirty = true;
            runner.step = 11;
            runner.wait_frames = 22; // Let 3D flip complete cleanly into spotlight!
        }
        11 => {
            let p = runner.output_dir.join("06_battle_preview_spotlight.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 12;
            runner.wait_frames = 12;
        }
        // 7/8: Atomic Commit beat with Reflect ½ / Reflect Full badges, directional beam, updated HP/SH/PSN
        12 => {
            let total = state.battle.as_ref().map_or(1, |b| b.frames.len());
            let target = 4.min(total - 1);
            state.set_frame(target);
            state.status_banner = format!("Walk 7/8: Atomic Commit Beat (Frame {}/{}) + Reflect Badges", target, total - 1);
            state.dirty = true;
            runner.step = 13;
            runner.wait_frames = 22;
        }
        13 => {
            let p = runner.output_dir.join("07_battle_commit_reflect.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 14;
            runner.wait_frames = 12;
        }
        // 8/10: Rewind Scrubber mid-battle scrub back to Frame 2 — verify exact state restoration
        // without rerunning RNG or mutating Shop/Run state!
        14 => {
            let run_gold_before = state.run.gold;
            let run_rng_before = state.run.rng_state;
            let run_shop_before = state.run.shop.clone();
            state.set_frame(2);
            assert_eq!(state.run.gold, run_gold_before, "scrubbing must not mutate gold");
            assert_eq!(state.run.rng_state, run_rng_before, "scrubbing must not rerun RNG");
            assert_eq!(state.run.shop, run_shop_before, "scrubbing must not mutate Shop");
            state.status_banner = "Walk 8/10: Rewind Scrubber Mid-Battle (Scrubbed 4 → 2, Zero RNG/Shop Mutation)".into();
            state.dirty = true;
            runner.step = 15;
            runner.wait_frames = 18;
        }
        15 => {
            let p = runner.output_dir.join("08_battle_rewind_scrubber.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 16;
            runner.wait_frames = 12;
        }
        // 9/10: Round 8 Counter-Tune Shop (Attempt 2/3 after Attempt 1 loss, 6g retry stipend + loss bonus)
        16 => {
            state.run.round = MAX_ROUNDS;
            state.run.lives = 3;
            state.run.gold = 3; // full 3g carryover
            state.run.r8_attempts = 0;
            state.run.r8_draws = 0;
            state.run.status = RunStatus::InProgress;
            state.run.finish_battle_to_next_shop(BattleOutcome::EnemyWin);
            assert_eq!(state.run.r8_attempts, 1);
            assert_eq!(state.run.lives, 2);
            assert_eq!(state.run.status, RunStatus::InProgress);
            state.phase = TablePhase::Prep;
            state.champion_inspect = false;
            state.enemy_board = state.champion_board.clone();
            state.battle = None;
            state.frame_idx = 0;
            state.prev_frame_idx = None;
            state.flips.clear();
            state.inspected = Some(InspectedCard {
                card_id: "inquisitor".into(),
                copies: 1,
                warded: false,
                sealed: false,
                source_label: "R8 Counter-Tune · Tech vs Champion".into(),
            });
            state.status_banner =
                "Walk 9/10: R8 Counter-Tune Shop (Attempt 2/3 · 6g Retry + 1g Loss + Carryover)".into();
            state.dirty = true;
            runner.step = 17;
            runner.wait_frames = 14;
        }
        17 => {
            let p = runner.output_dir.join("09_r8_counter_tune_shop.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            runner.step = 18;
            runner.wait_frames = 12;
        }
        // 10/10: Run End Screen (Champion Victory on Attempt 2/3)
        18 => {
            state.run.finish_battle_to_next_shop(BattleOutcome::YouWin);
            assert_eq!(state.run.status, RunStatus::ChampionVictory);
            state.status_banner = "Walk 10/10: Run End Screen — Champion Victory (Attempt 2/3)".into();
            state.dirty = true;
            runner.step = 19;
            runner.wait_frames = 14;
        }
        19 => {
            let p = runner.output_dir.join("10_run_end_screen.png");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(p));
            eprintln!(
                "grid_walk_ok: dir={} captures=10 final_status={:?} r8_attempts={}",
                runner.output_dir.display(),
                state.run.status,
                state.run.r8_attempts
            );
            runner.step = 20;
            runner.done_exit_frames = 20;
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Deterministic `--opening-walk <dir>` Driver (Real R1 Shop -> Result -> R2 Shop -> New Run -> R1 Result)
// ---------------------------------------------------------------------------

fn find_legal_r1_pair_with_outcome(
    run: &GridRunState,
    enemy: &GridBoardInput,
    want: BattleOutcome,
) -> Option<(usize, usize, usize, usize)> {
    for i in 0..run.shop.len() {
        if run.shop[i].is_none() {
            continue;
        }
        for j in (i + 1)..run.shop.len() {
            if run.shop[j].is_none() {
                continue;
            }
            for slot_a in 0..GRID_SLOTS {
                for slot_b in 0..GRID_SLOTS {
                    if slot_a == slot_b {
                        continue;
                    }
                    let mut probe = run.clone();
                    if probe.buy_to_slot(i, OwnedSlot::Grid(slot_a)).is_ok()
                        && probe.buy_to_slot(j, OwnedSlot::Grid(slot_b)).is_ok()
                    {
                        let trace = simulate(&probe.catalog, &probe.to_battle_input(), enemy);
                        if trace.outcome == want {
                            return Some((i, j, slot_a, slot_b));
                        }
                    }
                }
            }
        }
    }
    None
}

fn drive_opening_walk(
    mut commands: Commands,
    mut runner: ResMut<OpeningWalkRunner>,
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
        // 1/5: Real initial R1 opening shop (4 Tier I offers, 6g, 3 lives, blind 2-card R1 ghost)
        0 => {
            assert_eq!(state.run.round, 1);
            assert_eq!(state.run.gold, 6);
            assert_eq!(state.run.lives, 3);
            assert!(!state.enemy_opponent.is_champion);
            assert_eq!(
                state.enemy_board.iter().flatten().count(),
                2,
                "initial R1 enemy must be a 2-card blind ghost"
            );
            let offers: Vec<String> = state
                .run
                .shop
                .iter()
                .flatten()
                .map(|o| o.card_id.clone())
                .collect();
            let opp_cards: Vec<String> = state
                .enemy_board
                .iter()
                .enumerate()
                .filter_map(|(s, c)| c.as_ref().map(|x| format!("{}@{}", x.card_id, s + 1)))
                .collect();
            eprintln!(
                "opening_walk_run1_shop: round={} gold={} lives={} champion={} offers=[{}] blind_ghost={} cards=[{}]",
                state.run.round,
                state.run.gold,
                state.run.lives,
                state.champion_record.champion_id,
                offers.join(","),
                state.enemy_opponent.ghost_id.as_deref().unwrap_or("none"),
                opp_cards.join(","),
            );
            let p = runner.output_dir.join("01_run1_r1_shop.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 1;
            runner.wait_frames = 12;
        }
        // 2/5: Buy legal R1 pair from actual offers (prefer loss to verify life & +1g catch-up gold) & fight
        1 => {
            let (i, j, sa, sb) =
                find_legal_r1_pair_with_outcome(&state.run, &state.enemy_board, BattleOutcome::EnemyWin)
                    .or_else(|| {
                        find_legal_r1_pair_with_outcome(
                            &state.run,
                            &state.enemy_board,
                            BattleOutcome::YouWin,
                        )
                    })
                    .unwrap_or((0, 1, 0, 1));
            let c1 = state.run.shop[i].as_ref().unwrap().card_id.clone();
            let c2 = state.run.shop[j].as_ref().unwrap().card_id.clone();
            runner.run1_has_tax = c1 == "tax_shrine" || c2 == "tax_shrine";
            state.run.buy_to_slot(i, OwnedSlot::Grid(sa)).unwrap();
            state.run.buy_to_slot(j, OwnedSlot::Grid(sb)).unwrap();
            let enemy = state.enemy_board.clone();
            let trace = state.run.fight(&enemy);
            let last_idx = trace.frames.len().saturating_sub(1);
            runner.run1_outcome = Some(trace.outcome);
            eprintln!(
                "opening_walk_run1_battle: buys=[{}@{},{}@{}] outcome={:?} you_hp={} enemy_hp={} frames={}",
                c1,
                sa + 1,
                c2,
                sb + 1,
                trace.outcome,
                trace.final_vitals[0].hp,
                trace.final_vitals[1].hp,
                trace.frames.len(),
            );
            state.battle = Some(trace);
            state.phase = TablePhase::Battle;
            state.frame_idx = last_idx;
            state.prev_frame_idx = None;
            state.champion_inspect = false;
            state.dirty = true;
            runner.step = 2;
            runner.wait_frames = 14;
        }
        2 => {
            let p = runner.output_dir.join("02_run1_r1_result.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 3;
            runner.wait_frames = 12;
        }
        // 3/5: Finish battle to R2 Shop — verify real life & catch-up gold update + R2 blind ghost
        3 => {
            if let Some(b) = state.battle.take() {
                state.run.finish_battle_to_next_shop(b.outcome);
            }
            state.phase = TablePhase::Prep;
            state.frame_idx = 0;
            state.prev_frame_idx = None;
            state.flips.clear();
            state.assign_round_opponent();
            assert_eq!(state.run.round, 2);
            if runner.run1_outcome == Some(BattleOutcome::EnemyWin) {
                assert_eq!(state.run.lives, 2, "R1 loss must decrement lives 3 -> 2");
                if !runner.run1_has_tax {
                    assert_eq!(
                        state.run.gold, 8,
                        "R1 loss with 0 carryover must grant 7g R2 base + 1g catch-up = 8g"
                    );
                }
            }
            assert_eq!(
                state.enemy_board.iter().flatten().count(),
                3,
                "R2 blind ghost must have 3 Tier I cards"
            );
            eprintln!(
                "opening_walk_run1_r2_shop: round={} gold={} lives={} r2_ghost={} r2_cards={}",
                state.run.round,
                state.run.gold,
                state.run.lives,
                state.enemy_opponent.ghost_id.as_deref().unwrap_or("none"),
                state.enemy_board.iter().flatten().count(),
            );
            state.dirty = true;
            runner.step = 4;
            runner.wait_frames = 14;
        }
        4 => {
            let p = runner.output_dir.join("03_run1_r2_shop.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 5;
            runner.wait_frames = 12;
        }
        // 4/5: Trigger New Run — verify fresh R1 blind ghost, reset lives/gold, pinned champion
        5 => {
            let next_seed = state.run.rng_state.wrapping_add(1);
            state.reset_run_for_seed(next_seed);
            assert_eq!(state.run.round, 1);
            assert_eq!(state.run.gold, 6);
            assert_eq!(state.run.lives, 3);
            assert!(!state.enemy_opponent.is_champion);
            assert_eq!(
                state.enemy_board.iter().flatten().count(),
                2,
                "New Run R1 enemy must be a 2-card blind ghost"
            );
            let offers: Vec<String> = state
                .run
                .shop
                .iter()
                .flatten()
                .map(|o| o.card_id.clone())
                .collect();
            let opp_cards: Vec<String> = state
                .enemy_board
                .iter()
                .enumerate()
                .filter_map(|(s, c)| c.as_ref().map(|x| format!("{}@{}", x.card_id, s + 1)))
                .collect();
            eprintln!(
                "opening_walk_run2_new_run: seed={next_seed} round={} gold={} lives={} champion={} offers=[{}] blind_ghost={} cards=[{}]",
                state.run.round,
                state.run.gold,
                state.run.lives,
                state.champion_record.champion_id,
                offers.join(","),
                state.enemy_opponent.ghost_id.as_deref().unwrap_or("none"),
                opp_cards.join(","),
            );
            runner.step = 6;
            runner.wait_frames = 14;
        }
        6 => {
            let p = runner.output_dir.join("04_run2_new_run_r1_shop.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 7;
            runner.wait_frames = 12;
        }
        // 5/5: Buy legal R1 pair in Run 2 (prefer winning placement) & fight
        7 => {
            let (i, j, sa, sb) =
                find_legal_r1_pair_with_outcome(&state.run, &state.enemy_board, BattleOutcome::YouWin)
                    .or_else(|| {
                        find_legal_r1_pair_with_outcome(
                            &state.run,
                            &state.enemy_board,
                            BattleOutcome::EnemyWin,
                        )
                    })
                    .unwrap_or((0, 1, 0, 1));
            let c1 = state.run.shop[i].as_ref().unwrap().card_id.clone();
            let c2 = state.run.shop[j].as_ref().unwrap().card_id.clone();
            state.run.buy_to_slot(i, OwnedSlot::Grid(sa)).unwrap();
            state.run.buy_to_slot(j, OwnedSlot::Grid(sb)).unwrap();
            let enemy = state.enemy_board.clone();
            let trace = state.run.fight(&enemy);
            let last_idx = trace.frames.len().saturating_sub(1);
            eprintln!(
                "opening_walk_run2_battle: buys=[{}@{},{}@{}] outcome={:?} you_hp={} enemy_hp={} frames={}",
                c1,
                sa + 1,
                c2,
                sb + 1,
                trace.outcome,
                trace.final_vitals[0].hp,
                trace.final_vitals[1].hp,
                trace.frames.len(),
            );
            state.battle = Some(trace);
            state.phase = TablePhase::Battle;
            state.frame_idx = last_idx;
            state.prev_frame_idx = None;
            state.dirty = true;
            runner.step = 8;
            runner.wait_frames = 14;
        }
        8 => {
            let p = runner.output_dir.join("05_run2_r1_result.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            eprintln!("opening_walk_ok: dir={} captures=5", runner.output_dir.display());
            runner.step = 9;
            runner.done_exit_frames = 20;
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// 3D Cards, Sockets, Directional Target Beams & Drag Ghost Reconciliation
// ---------------------------------------------------------------------------

#[derive(SystemParam)]
struct SceneAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    images: ResMut<'w, Assets<Image>>,
    surface_mats: ResMut<'w, Assets<CardSurfaceMaterial>>,
    shadow_mats: ResMut<'w, Assets<ShadowMaterial>>,
    socket_mats: ResMut<'w, Assets<SocketMaterial>>,
    std_mats: ResMut<'w, Assets<StandardMaterial>>,
}

#[allow(clippy::too_many_arguments)]
fn reconcile_grid_scene(
    mut commands: Commands,
    mut state: ResMut<GridTableState>,
    art: Res<CardArtEngine>,
    card_meshes: Res<CardMeshes>,
    mut cache: ResMut<GridTextureCache>,
    mut assets: SceneAssets,
    existing_cards: Query<Entity, With<GridCardVisual>>,
    existing_sockets: Query<Entity, With<GridSocketVisual>>,
    existing_beams: Query<Entity, With<GridBeamVisual>>,
    existing_ghosts: Query<Entity, With<DragGhostVisual>>,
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
    for e in &existing_beams {
        commands.entity(e).despawn();
    }
    for e in &existing_ghosts {
        commands.entity(e).despawn();
    }

    struct CardSpawn {
        side: Option<Side>,
        slot: Option<usize>,
        center: Vec2,
        w_px: f32,
        z: f32,
        tex: Handle<Image>,
        flash: f32,
        golden_fx: f32,
        spotlight_glow: f32,
        hover: f32,
    }

    let mut sockets_to_spawn: Vec<(Vec2, f32, f32, f32)> = Vec::new();
    let mut cards_to_spawn: Vec<CardSpawn> = Vec::new();
    let mut new_flips: Vec<ActiveFlipAnim> = Vec::new();

    // Always draw Your 3×3 sockets
    for slot in 0..GRID_SLOTS {
        let hl = if state.hovered_grid == Some((Side::You, slot)) {
            0.85
        } else if slot == 4 {
            0.28 // Subtle brass accent on Center slot
        } else {
            0.0
        };
        sockets_to_spawn.push((grid_slot_center(Side::You, slot), GRID_CARD_W, GRID_CARD_H, hl));
    }

    match state.phase {
        TablePhase::Prep => {
            // Your 3×3 Grid cards (face-up during Prep)
            for slot in 0..GRID_SLOTS {
                if let Some(owned) = &state.run.grid[slot]
                    && let Some(def) = state.run.catalog.card(&owned.card_id)
                {
                    let tex = cache.face(
                        &art,
                        &mut assets.images,
                        def,
                        owned.copies,
                        owned.next_battle_ward,
                        false,
                    );
                    let hovered = state.hovered_grid == Some((Side::You, slot));
                    cards_to_spawn.push(CardSpawn {
                        side: Some(Side::You),
                        slot: Some(slot),
                        center: grid_slot_center(Side::You, slot),
                        w_px: GRID_CARD_W,
                        z: if hovered { 0.25 } else { REST_Z },
                        tex,
                        flash: 0.0,
                        golden_fx: if owned.is_golden() { 1.0 } else { 0.0 },
                        spotlight_glow: 0.0,
                        hover: if hovered { 0.7 } else { 0.0 },
                    });
                }
            }

            if state.champion_inspect {
                // Today's Visible Champion on horizontally mirrored Right 3×3 Grid
                for slot in 0..GRID_SLOTS {
                    let hl = if state.hovered_grid == Some((Side::Enemy, slot)) {
                        0.85
                    } else if slot == 4 {
                        0.28
                    } else {
                        0.0
                    };
                    sockets_to_spawn.push((
                        grid_slot_center(Side::Enemy, slot),
                        GRID_CARD_W,
                        GRID_CARD_H,
                        hl,
                    ));
                    if let Some(champ) = &state.champion_board[slot]
                        && let Some(def) = state.run.catalog.card(&champ.card_id)
                    {
                        let copies = if champ.golden { 3 } else { 1 };
                        let tex = cache.face(
                            &art,
                            &mut assets.images,
                            def,
                            copies,
                            champ.warded,
                            false,
                        );
                        cards_to_spawn.push(CardSpawn {
                            side: Some(Side::Enemy),
                            slot: Some(slot),
                            center: grid_slot_center(Side::Enemy, slot),
                            w_px: GRID_CARD_W,
                            z: REST_Z,
                            tex,
                            flash: 0.0,
                            golden_fx: if champ.golden { 1.0 } else { 0.0 },
                            spotlight_glow: 0.0,
                            hover: 0.0,
                        });
                    }
                }
            } else {
                // 3+2 Shop (4 slots R1–2, 5 slots R3–8) + 2-slot Reserve Bench
                let shop_slots = state.run.shop.len().min(5);
                for idx in 0..shop_slots {
                    let c = shop_slot_center(idx);
                    let frozen = state.run.shop[idx].as_ref().is_some_and(|o| o.frozen);
                    sockets_to_spawn.push((c, SHOP_CARD_W, SHOP_CARD_H, if frozen { 0.65 } else { 0.0 }));
                    if let Some(off) = &state.run.shop[idx]
                        && let Some(def) = state.run.catalog.card(&off.card_id)
                    {
                        let tex = cache.face(&art, &mut assets.images, def, 1, false, false);
                        cards_to_spawn.push(CardSpawn {
                            side: None,
                            slot: None,
                            center: c,
                            w_px: SHOP_CARD_W,
                            z: REST_Z,
                            tex,
                            flash: 0.0,
                            golden_fx: 0.0,
                            spotlight_glow: if off.frozen { 0.55 } else { 0.0 },
                            hover: 0.0,
                        });
                    }
                }
                for idx in 0..BENCH_SLOTS {
                    let c = bench_slot_center(idx);
                    sockets_to_spawn.push((c, BENCH_CARD_W, BENCH_CARD_H, 0.0));
                    if let Some(owned) = &state.run.bench[idx]
                        && let Some(def) = state.run.catalog.card(&owned.card_id)
                    {
                        let tex = cache.face(
                            &art,
                            &mut assets.images,
                            def,
                            owned.copies,
                            owned.next_battle_ward,
                            false,
                        );
                        cards_to_spawn.push(CardSpawn {
                            side: None,
                            slot: None,
                            center: c,
                            w_px: BENCH_CARD_W,
                            z: REST_Z,
                            tex,
                            flash: 0.0,
                            golden_fx: if owned.is_golden() { 1.0 } else { 0.0 },
                            spotlight_glow: 0.0,
                            hover: 0.0,
                        });
                    }
                }
            }
        }
        TablePhase::Battle => {
            for slot in 0..GRID_SLOTS {
                let hl = if state.hovered_grid == Some((Side::Enemy, slot)) {
                    0.85
                } else if slot == 4 {
                    0.28
                } else {
                    0.0
                };
                sockets_to_spawn.push((
                    grid_slot_center(Side::Enemy, slot),
                    GRID_CARD_W,
                    GRID_CARD_H,
                    hl,
                ));
            }
            if let Some(trace) = &state.battle
                && let Some(frame) = trace.frames.get(state.frame_idx)
            {
                let prev_frame = state
                    .prev_frame_idx
                    .and_then(|pi| trace.frames.get(pi));
                for side in [Side::You, Side::Enemy] {
                    let s_idx = side.idx();
                    for slot in 0..GRID_SLOTS {
                        if let Some(card) = &frame.grids[s_idx][slot]
                            && let Some(def) = state.run.catalog.card(&card.card_id)
                        {
                            let is_active = frame.active_side == Some(side)
                                && frame.active_slot == Some(slot);
                            let back_tex = cache.back(
                                &art,
                                &mut assets.images,
                                def.color,
                                card.warded,
                                card.sealed,
                            );
                            let face_tex = if card.face == CardFaceState::Revealed {
                                let copies = if card.golden { 3 } else { 1 };
                                Some(cache.face(
                                    &art,
                                    &mut assets.images,
                                    def,
                                    copies,
                                    card.warded,
                                    card.sealed,
                                ))
                            } else {
                                None
                            };

                            // Detect FaceDown -> Revealed transition for true single-sided 3D flip!
                            let flipped_now = prev_frame
                                .and_then(|pf| pf.grids[s_idx][slot].as_ref())
                                .is_some_and(|pc| {
                                    pc.face == CardFaceState::FaceDown
                                        && card.face == CardFaceState::Revealed
                                });

                            let initial_tex = if flipped_now {
                                if let Some(ft) = face_tex.clone() {
                                    new_flips.push(ActiveFlipAnim {
                                        side,
                                        slot,
                                        elapsed: 0.0,
                                        duration: 0.24,
                                        to_tex: ft,
                                        swapped: false,
                                    });
                                }
                                back_tex
                            } else {
                                face_tex.unwrap_or(back_tex)
                            };

                            let (w, z, flash, glow, hover) = if is_active {
                                (
                                    GRID_CARD_W * SPOTLIGHT_SCALE,
                                    SPOTLIGHT_Z,
                                    0.16,
                                    0.95,
                                    0.90,
                                )
                            } else {
                                (GRID_CARD_W, REST_Z, 0.0, 0.0, 0.0)
                            };
                            let golden_fx =
                                if card.face == CardFaceState::Revealed && card.golden {
                                    1.0
                                } else {
                                    0.0
                                };
                            cards_to_spawn.push(CardSpawn {
                                side: Some(side),
                                slot: Some(slot),
                                center: if is_active {
                                    spotlight_card_center(side, slot)
                                } else {
                                    grid_slot_center(side, slot)
                                },
                                w_px: w,
                                z,
                                tex: initial_tex,
                                flash,
                                golden_fx,
                                spotlight_glow: glow,
                                hover,
                            });
                        }
                    }
                }

                // Spawn glowing 3D directional target beams from active spotlighted card
                if let (Some(side), Some(slot)) = (frame.active_side, frame.active_slot) {
                    let src = spotlight_card_center(side, slot);
                    let src_w = to_world_at(src, BEAM_Z);
                    for (dst, beam_col) in compute_spotlight_beams(&state.run.catalog, frame) {
                        let dst_w = to_world_at(dst, BEAM_Z);
                        let delta = dst_w - src_w;
                        let len = delta.length();
                        if len < 0.05 {
                            continue;
                        }
                        let mid = (src_w + dst_w) * 0.5;
                        let ang = delta.y.atan2(delta.x);
                        let mat = assets.std_mats.add(StandardMaterial {
                            base_color: beam_col.with_alpha(0.88),
                            emissive: beam_col.to_linear() * 2.2,
                            unlit: true,
                            alpha_mode: AlphaMode::Blend,
                            ..default()
                        });
                        // Outer soft glow beam
                        let halo_mat = assets.std_mats.add(StandardMaterial {
                            base_color: beam_col.with_alpha(0.28),
                            emissive: beam_col.to_linear() * 1.4,
                            unlit: true,
                            alpha_mode: AlphaMode::Blend,
                            ..default()
                        });
                        commands.spawn((
                            Mesh3d(assets.meshes.add(Rectangle::new(len, 0.16))),
                            MeshMaterial3d(halo_mat),
                            Transform::from_xyz(mid.x, mid.y, BEAM_Z - 0.01)
                                .with_rotation(Quat::from_rotation_z(ang)),
                            GridBeamVisual,
                        ));
                        commands.spawn((
                            Mesh3d(assets.meshes.add(Rectangle::new(len, 0.055))),
                            MeshMaterial3d(mat.clone()),
                            Transform::from_xyz(mid.x, mid.y, BEAM_Z)
                                .with_rotation(Quat::from_rotation_z(ang)),
                            GridBeamVisual,
                        ));
                        // Crisp diamond target reticle at destination
                        commands.spawn((
                            Mesh3d(assets.meshes.add(Rectangle::new(0.26, 0.26))),
                            MeshMaterial3d(mat),
                            Transform::from_xyz(dst_w.x, dst_w.y, BEAM_Z + 0.01)
                                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
                            GridBeamVisual,
                        ));
                    }
                }
            }
        }
    }

    state.flips = new_flips;
    state.prev_frame_idx = Some(state.frame_idx);

    // Spawn adaptive recessed walnut/brass sockets (+12px border pad so L-brackets never clip)
    for (center, w_px, h_px, highlight) in sockets_to_spawn {
        let pos = to_world_at(center, SOCKET_Z);
        let sw = w_px + 12.0;
        let sh = h_px + 12.0;
        let mesh = assets
            .meshes
            .add(Rectangle::new(sw / PX_PER_UNIT, sh / PX_PER_UNIT));
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(assets.socket_mats.add(SocketMaterial {
                params: Vec4::new(sw, sh, highlight, 0.0),
            })),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z),
            GridSocketVisual,
        ));
    }

    // Spawn 3D cards + dynamic shadows (perspective-compensated so `1.25×` spotlight renders at
    // exact 248×348px design dimensions without perspective over-magnification).
    for c in cards_to_spawn {
        let base_scale = (c.w_px / PX_PER_UNIT) / CARD_W;
        let card_scale = base_scale * ((CAM_Z - c.z) / CAM_Z);
        let shadow_scale = base_scale * ((CAM_Z - SHADOW_Z) / CAM_Z);
        let pos = to_world_at(c.center, c.z);
        let lift = (c.z - REST_Z).max(0.0);
        let sh_off = Vec2::new(6.0 + lift * 10.0, 10.0 + lift * 14.0);
        let sh_pos = to_world_at(c.center + sh_off, SHADOW_Z);

        commands.spawn((
            Mesh3d(card_meshes.shadow.clone()),
            MeshMaterial3d(assets.shadow_mats.add(ShadowMaterial {
                params: Vec4::new(0.22, (0.52 + lift * 0.08).min(0.68), 0.0, 0.0),
            })),
            Transform::from_xyz(sh_pos.x, sh_pos.y, SHADOW_Z).with_scale(Vec3::splat(shadow_scale)),
            GridCardVisual {
                side: None,
                slot: None,
                mat_handle: Handle::default(),
            },
        ));

        let mat_handle = assets.surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, c.hover, 0.0),
            fx: Vec4::new(c.flash, c.golden_fx, c.spotlight_glow, 0.0),
            face_texture: c.tex,
        });
        commands.spawn((
            Mesh3d(card_meshes.card.clone()),
            MeshMaterial3d(mat_handle.clone()),
            Transform::from_xyz(pos.x, pos.y, c.z).with_scale(Vec3::splat(card_scale)),
            GridCardVisual {
                side: c.side,
                slot: c.slot,
                mat_handle,
            },
        ));
    }

    // Spawn lifted 3D Drag Ghost if dragging (sits beneath Sell Drop Banner's 2D GlobalZIndex(25))
    if let Some(drag) = &state.drag
        && let Some(def) = state.run.catalog.card(&drag.card_id)
    {
        let tex = cache.face(
            &art,
            &mut assets.images,
            def,
            drag.copies,
            drag.warded,
            false,
        );
        let scale = ((GRID_CARD_W * 0.92) / PX_PER_UNIT) / CARD_W;
        let pos = to_world_at(drag.design_pos, DRAG_GHOST_Z);
        let mat_handle = assets.surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.18, -0.10, 1.0, 0.0),
            fx: Vec4::new(
                if drag.over_sell { 0.35 } else { 0.0 },
                if drag.copies >= 3 { 1.0 } else { 0.0 },
                0.75,
                0.0,
            ),
            face_texture: tex,
        });
        commands.spawn((
            Mesh3d(card_meshes.card.clone()),
            MeshMaterial3d(mat_handle),
            Transform::from_xyz(pos.x, pos.y, DRAG_GHOST_Z)
                .with_scale(Vec3::splat(scale))
                .with_rotation(Quat::from_rotation_z(-0.05)),
            DragGhostVisual,
        ));
    }
}

// ---------------------------------------------------------------------------
// 2D HUD Sync (Header, Vitals, Beat Callout, Inspector, Scrubber & Overlays)
// ---------------------------------------------------------------------------

#[derive(SystemParam)]
struct HudRoots<'w, 's> {
    header_info: Query<'w, 's, (Entity, Option<&'static Children>), With<HeaderInfoRoot>>,
    enemy_vitals: Query<'w, 's, (Entity, Option<&'static Children>), With<EnemyVitalsRoot>>,
    you_vitals: Query<'w, 's, (Entity, Option<&'static Children>), With<YouVitalsRoot>>,
    beat_callout: Query<'w, 's, (Entity, Option<&'static Children>), With<BeatCalloutRoot>>,
    inspector: Query<'w, 's, (Entity, Option<&'static Children>), With<InspectorRoot>>,
    scrubber: Query<'w, 's, (Entity, Option<&'static Children>), With<ScrubberBar>>,
    sell_text: Query<'w, 's, (Entity, Option<&'static Children>), With<SellBannerTextRoot>>,
    dyn_overlay: Query<'w, 's, (Entity, Option<&'static Children>), With<DynamicOverlayRoot>>,
    run_end_body: Query<'w, 's, (Entity, Option<&'static Children>), With<RunEndBodyRoot>>,
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
struct HudTexts<'w, 's> {
    champ_btn: Query<'w, 's, &'static mut Text, (With<ChampionBtnText>, Without<QueueStripText>, Without<LogText>, Without<RightPanelTitle>, Without<FullLogContent>, Without<AutoplayBtnText>, Without<SpeedBtnText>)>,
    queue: Query<'w, 's, &'static mut Text, (With<QueueStripText>, Without<ChampionBtnText>, Without<LogText>, Without<RightPanelTitle>, Without<FullLogContent>, Without<AutoplayBtnText>, Without<SpeedBtnText>)>,
    log: Query<'w, 's, &'static mut Text, (With<LogText>, Without<ChampionBtnText>, Without<QueueStripText>, Without<RightPanelTitle>, Without<FullLogContent>, Without<AutoplayBtnText>, Without<SpeedBtnText>)>,
    right_title: Query<'w, 's, &'static mut Text, (With<RightPanelTitle>, Without<ChampionBtnText>, Without<QueueStripText>, Without<LogText>, Without<FullLogContent>, Without<AutoplayBtnText>, Without<SpeedBtnText>)>,
    full_log: Query<'w, 's, &'static mut Text, (With<FullLogContent>, Without<ChampionBtnText>, Without<QueueStripText>, Without<LogText>, Without<RightPanelTitle>, Without<AutoplayBtnText>, Without<SpeedBtnText>)>,
    auto_btn: Query<'w, 's, &'static mut Text, (With<AutoplayBtnText>, Without<ChampionBtnText>, Without<QueueStripText>, Without<LogText>, Without<RightPanelTitle>, Without<FullLogContent>, Without<SpeedBtnText>)>,
    speed_btn: Query<'w, 's, &'static mut Text, (With<SpeedBtnText>, Without<ChampionBtnText>, Without<QueueStripText>, Without<LogText>, Without<RightPanelTitle>, Without<FullLogContent>, Without<AutoplayBtnText>)>,
}

fn clear_children(commands: &mut Commands, children: Option<&Children>) {
    if let Some(ch) = children {
        for c in ch.iter() {
            commands.entity(c).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_vitals_panel(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    hp: i32,
    shield: i32,
    poison: i32,
    dmg_dealt: i32,
    reflect: Option<ReflectKind>,
    pending_echoes: u8,
    bar_color: Color,
    is_hidden_prep: bool,
) {
    // Row 1: Name + HP/25 + DMG dealt
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|r| {
            r.spawn((
                Text::new(label),
                fonts.font(&fonts.serif_bold, 15.5),
                TextColor(BRASS_HI),
                TextLayout::new_with_linebreak(LineBreak::NoWrap),
            ));
            let right_txt = if is_hidden_prep {
                "HP 25/25  ·  BLIND GHOST".to_string()
            } else {
                format!("HP {hp}/25  ·  DMG {dmg_dealt}")
            };
            r.spawn((
                Text::new(right_txt),
                fonts.font(&fonts.serif_bold, 15.0),
                TextColor(PARCHMENT),
                TextLayout::new_with_linebreak(LineBreak::NoWrap),
            ));
        });

    // Row 2: Proportional HP Bar (10px tall)
    let pct = ((hp.clamp(0, 25) as f32) / 25.0) * 100.0;
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(10.0),
                border: UiRect::all(Val::Px(1.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgb(0.09, 0.07, 0.06)),
            BorderColor::all(Color::srgba(0.55, 0.45, 0.30, 0.55)),
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    width: Val::Percent(pct),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(bar_color),
            ));
        });

    // Row 3: Status chips (Shield, Poison/8, REFLECT ½ / REFLECT FULL, Echo)
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|chips| {
            let spawn_chip = |p: &mut ChildSpawnerCommands, txt: &str, col: Color, bg: Color| {
                p.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(7.0), Val::Px(2.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(col),
                ))
                .with_children(|c| {
                    spawn_sym_text(c, txt, fonts, 12.0, col, true, false);
                });
            };

            spawn_chip(
                chips,
                &format!("SH {shield}"),
                COBALT,
                Color::srgba(0.10, 0.16, 0.24, 0.9),
            );
            spawn_chip(
                chips,
                &format!("PSN {poison}/8"),
                EMERALD,
                Color::srgba(0.08, 0.20, 0.12, 0.9),
            );
            if let Some(rk) = reflect {
                let txt = match rk {
                    ReflectKind::Half => "REFLECT ½",
                    ReflectKind::Full => "REFLECT FULL",
                };
                spawn_chip(
                    chips,
                    txt,
                    SOLAR,
                    Color::srgba(0.28, 0.20, 0.06, 0.95),
                );
            }
            if pending_echoes > 0 {
                spawn_chip(
                    chips,
                    &format!("ECHO ×{pending_echoes}"),
                    CRIMSON,
                    Color::srgba(0.28, 0.10, 0.08, 0.95),
                );
            }
        });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn sync_grid_hud(
    mut commands: Commands,
    state: Res<GridTableState>,
    fonts: Res<CardFonts>,
    roots: HudRoots,
    mut texts: HudTexts,
    mut sell_q: Query<&mut Node, (With<SellBannerNode>, Without<FullLogModal>, Without<RunEndModal>)>,
    mut modal_q: Query<&mut Node, (With<FullLogModal>, Without<SellBannerNode>, Without<RunEndModal>)>,
    mut end_q: Query<&mut Node, (With<RunEndModal>, Without<SellBannerNode>, Without<FullLogModal>)>,
) {
    if !state.is_changed() {
        return;
    }

    // 1. Top Header info (Round, Unlocked Tier, Gold + carryover hint, Lives)
    if let Ok((e, ch)) = roots.header_info.single() {
        clear_children(&mut commands, ch);
        let carry = state.run.gold.min(MAX_GOLD_CARRYOVER);
        let hearts = "♥".repeat(state.run.lives.max(0) as usize);
        commands.entity(e).with_children(|h| {
            spawn_sym_text(
                h,
                &format!("ROUND {}/8", state.run.round),
                &fonts,
                18.0,
                BRASS_HI,
                true,
                false,
            );
            spawn_sym_text(
                h,
                &format!("·  {}", unlocked_tier_label(state.run.round)),
                &fonts,
                15.0,
                VIOLET,
                true,
                false,
            );
            spawn_sym_text(
                h,
                &format!("·  GOLD {}g (+{}g carries, max 3g)", state.run.gold, carry),
                &fonts,
                15.5,
                SOLAR,
                true,
                false,
            );
            spawn_sym_text(
                h,
                &format!("·  {hearts} LIVES {}/3", state.run.lives),
                &fonts,
                15.5,
                CRIMSON,
                true,
                false,
            );
            if state.run.round == MAX_ROUNDS
                && state.run.r8_attempts > 0
                && state.run.status == RunStatus::InProgress
            {
                spawn_sym_text(
                    h,
                    &format!(
                        "·  ★ COUNTER-TUNE ATTEMPT {}/{}",
                        state.run.r8_attempts + 1,
                        R8_MAX_ATTEMPTS
                    ),
                    &fonts,
                    15.0,
                    SOLAR,
                    true,
                    false,
                );
            }
            spawn_sym_text(
                h,
                &format!("·  {}", state.status_banner),
                &fonts,
                13.5,
                MUTED,
                false,
                false,
            );
        });
    }

    if let Ok(mut ct) = texts.champ_btn.single_mut() {
        ct.0 = if state.champion_inspect {
            "◀ BACK TO SHOP".to_string()
        } else {
            "★ CHAMPION INSPECT".to_string()
        };
    }

    if let Ok(mut at) = texts.auto_btn.single_mut() {
        at.0 = if state.autoplay {
            "Pause".to_string()
        } else {
            "Auto".to_string()
        };
    }

    if let Ok(mut st) = texts.speed_btn.single_mut() {
        st.0 = if state.speed_fast {
            "2×".to_string()
        } else {
            "1×".to_string()
        };
    }

    // 2. Drag-Only Sell Drop Banner
    if let Ok(mut sell_node) = sell_q.single_mut() {
        sell_node.display = if state.sell_banner_visible() {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Ok((e, ch)) = roots.sell_text.single() {
        clear_children(&mut commands, ch);
        let msg = if let Some(drag) = &state.drag {
            let refund = (drag.copies.clamp(1, 3) as i32) * 2;
            let name = state
                .run
                .catalog
                .card(&drag.card_id)
                .map_or(drag.card_id.as_str(), |d| d.name.as_str());
            let lvl = match drag.copies {
                1 => "◆ Lv.1",
                2 => "◆◆ Lv.2",
                _ => "★ GOLDEN",
            };
            format!("DROP TO SELL  {name} ({lvl}) → +{refund}g   [◆ +2g · ◆◆ +4g · ★ +6g]")
        } else {
            "DROP TO SELL   ·   ◆ Lv.1 +2g   ·   ◆◆ Lv.2 +4g   ·   ★ GOLDEN +6g".to_string()
        };
        commands.entity(e).with_children(|s| {
            spawn_sym_text(s, &msg, &fonts, 17.5, PARCHMENT, true, false);
        });
    }

    // 3. Full Battle Log Modal & Run End Screen Modal visibility & contents
    if let Ok(mut mn) = modal_q.single_mut() {
        mn.display = if state.full_log_open {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Ok(mut end_node) = end_q.single_mut() {
        end_node.display = if state.run.status != RunStatus::InProgress {
            Display::Flex
        } else {
            Display::None
        };
    }
    if state.run.status != RunStatus::InProgress
        && let Ok((e, ch)) = roots.run_end_body.single()
    {
        clear_children(&mut commands, ch);
        let (title, accent, subtitle) = match state.run.status {
            RunStatus::ChampionVictory => (
                "★ CHAMPION VICTORY ★",
                SOLAR,
                format!(
                    "Defeated Today's Champion on Round 8 (Attempt {}/{}) with {} Lives remaining.",
                    state.run.r8_attempts.max(1),
                    R8_MAX_ATTEMPTS,
                    state.run.lives
                ),
            ),
            RunStatus::RunDefeat => (
                "RUN DEFEAT",
                CRIMSON,
                format!(
                    "Eliminated at Round {}/8 (0 Lives remaining).",
                    state.run.round
                ),
            ),
            RunStatus::FailedClear => (
                "FAILED CLEAR · 3/3 ATTEMPTS",
                VIOLET,
                format!(
                    "Champion stood after {}/{} Round 8 attempts ({} Lives remaining).",
                    state.run.r8_attempts, R8_MAX_ATTEMPTS, state.run.lives
                ),
            ),
            RunStatus::InProgress => ("", BRASS_HI, String::new()),
        };
        let mut board_names: Vec<String> = Vec::new();
        for c in state.run.grid.iter().flatten() {
            let nm = state
                .run
                .catalog
                .card(&c.card_id)
                .map_or(c.card_id.as_str(), |d| d.name.as_str());
            board_names.push(format!("{nm} {}", c.level_label()));
        }
        let board_summary = if board_names.is_empty() {
            "Empty 3×3 Grid".to_string()
        } else {
            board_names.join(" · ")
        };
        commands.entity(e).with_children(|m| {
            spawn_sym_text(m, title, &fonts, 30.0, accent, true, false);
            spawn_sym_text(m, &subtitle, &fonts, 16.5, PARCHMENT, false, false);
            spawn_sym_text(
                m,
                &format!(
                    "FINAL STATS   ·   Round {}/8   ·   Lives {}/3   ·   Gold {}g   ·   R8 Attempts {}/{}",
                    state.run.round,
                    state.run.lives,
                    state.run.gold,
                    state.run.r8_attempts,
                    R8_MAX_ATTEMPTS
                ),
                &fonts,
                14.5,
                BRASS_HI,
                true,
                false,
            );
            m.spawn((
                Node {
                    width: Val::Px(740.0),
                    padding: UiRect::all(Val::Px(14.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(SUBPANEL_BG),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|box_node| {
                spawn_sym_text(box_node, "FINAL 3×3 CHAIN GRID", &fonts, 12.5, BRASS, true, false);
                spawn_sym_text(box_node, &board_summary, &fonts, 14.5, PARCHMENT, false, true);
            });
        });
    }
    if let Ok(mut rt) = texts.right_title.single_mut() {
        rt.0 = match (state.phase, state.champion_inspect) {
            (TablePhase::Prep, true) => {
                "★ TODAY'S CHAMPION (MIRRORED 3×3 · TR NEAR CENTER)".to_string()
            }
            (TablePhase::Prep, false)
                if state.run.round == MAX_ROUNDS
                    && state.run.r8_attempts > 0
                    && state.run.status == RunStatus::InProgress =>
            {
                format!(
                    "★ R8 COUNTER-TUNE SHOP (Attempt {}/{} · {}g Retry + Carryover)  &  BENCH",
                    state.run.r8_attempts + 1,
                    R8_MAX_ATTEMPTS,
                    R8_RETRY_STIPEND
                )
            }
            (TablePhase::Prep, false) => {
                "SHOP (3g · Reroll 1g · Freeze free)  &  2-SLOT BENCH".to_string()
            }
            (TablePhase::Battle, _) => "ENEMY 3×3 GRID (MIRRORED · TR NEAR CENTER)".to_string(),
        };
    }

    let active_frame = state
        .battle
        .as_ref()
        .and_then(|b| b.frames.get(state.frame_idx));

    // 4. Enemy & You Vitals panels (84px each, HP bars + Reflect ½ / Reflect Full badges)
    if let Ok((e, ch)) = roots.enemy_vitals.single() {
        clear_children(&mut commands, ch);
        commands.entity(e).with_children(|p| {
            if let Some(frame) = active_frame {
                let ev = &frame.vitals[1];
                build_vitals_panel(
                    p,
                    &fonts,
                    "ENEMY",
                    ev.hp,
                    ev.shield,
                    ev.poison,
                    ev.total_hp_damage_dealt,
                    ev.reflect,
                    ev.pending_echoes,
                    CRIMSON,
                    false,
                );
            } else {
                let show_champ = state.champion_inspect || state.run.round == MAX_ROUNDS;
                build_vitals_panel(
                    p,
                    &fonts,
                    if show_champ { "CHAMPION (R8)" } else { "ENEMY" },
                    25,
                    0,
                    0,
                    0,
                    None,
                    0,
                    CRIMSON,
                    !show_champ,
                );
            }
        });
    }

    if let Ok((e, ch)) = roots.you_vitals.single() {
        clear_children(&mut commands, ch);
        commands.entity(e).with_children(|p| {
            if let Some(frame) = active_frame {
                let yv = &frame.vitals[0];
                build_vitals_panel(
                    p,
                    &fonts,
                    "YOU",
                    yv.hp,
                    yv.shield,
                    yv.poison,
                    yv.total_hp_damage_dealt,
                    yv.reflect,
                    yv.pending_echoes,
                    EMERALD,
                    false,
                );
            } else {
                build_vitals_panel(p, &fonts, "YOU", 25, 0, 0, 0, None, 0, EMERALD, false);
            }
        });
    }

    // 5. Active Beat Callout (86px) + Queue Strip (54px) + Last 3 Beats (108px)
    if let Ok((e, ch)) = roots.beat_callout.single() {
        clear_children(&mut commands, ch);
        commands.entity(e).with_children(|p| {
            if let Some(frame) = active_frame {
                let total = state
                    .battle
                    .as_ref()
                    .map_or(0, |b| b.frames.len().saturating_sub(1));
                let card_name = frame
                    .active_card_id
                    .as_deref()
                    .and_then(|id| state.run.catalog.card(id))
                    .map(|d| d.name.as_str());
                let headline = match (frame.active_side, frame.active_slot, card_name) {
                    (Some(s), Some(sl), Some(nm)) => format!(
                        "BEAT {}/{total} · {:?} ({:?}) — {:?} {nm} @ {}",
                        frame.index,
                        frame.origin,
                        frame.kind,
                        s,
                        slot_name(sl)
                    ),
                    _ => format!("BEAT {}/{total} · {:?}", frame.index, frame.kind),
                };
                spawn_sym_text(p, &headline, &fonts, 14.0, BRASS_HI, true, true);
                if !frame.preview_chips.is_empty() {
                    let chip_line = format!(
                        "PREVIEW (HP uncommitted): {}",
                        frame.preview_chips.join(" · ")
                    );
                    spawn_sym_text(p, &chip_line, &fonts, 13.0, SOLAR, true, true);
                } else if let Some(last_log) = frame.log.last() {
                    spawn_sym_text(p, last_log, &fonts, 13.0, PARCHMENT, false, true);
                }
            } else if state.champion_inspect {
                spawn_sym_text(
                    p,
                    "CHAMPION INSPECT — Click any Champion card to study its Golden payoff.",
                    &fonts,
                    14.0,
                    BRASS_HI,
                    true,
                    true,
                );
            } else if state.run.round == MAX_ROUNDS && state.run.r8_attempts > 0 {
                spawn_sym_text(
                    p,
                    &format!(
                        "R8 COUNTER-TUNE (Attempt {}/{}) — {}g retry stipend + Start-of-Shop pass. Inspect Champion & pivot!",
                        state.run.r8_attempts + 1,
                        R8_MAX_ATTEMPTS,
                        R8_RETRY_STIPEND
                    ),
                    &fonts,
                    13.5,
                    SOLAR,
                    true,
                    true,
                );
            } else {
                spawn_sym_text(
                    p,
                    "PREP PHASE — Drag Shop/Grid cards to Buy (3g), Stack (◆◆ → ★), or Sell.",
                    &fonts,
                    14.0,
                    BRASS_HI,
                    true,
                    true,
                );
            }
        });
    }

    if let Some(frame) = active_frame {
        if let Ok(mut t) = texts.queue.single_mut() {
            let fmt_slots = |v: &[usize]| -> String {
                if v.is_empty() {
                    "—".to_string()
                } else {
                    v.iter().map(|&s| slot_name(s)).collect::<Vec<_>>().join(",")
                }
            };
            t.0 = format!(
                "ECHO: Y[{}] E[{}]  |  REWIND: Y[{}] E[{}]",
                fmt_slots(&frame.pending_echo_slots[0]),
                fmt_slots(&frame.pending_echo_slots[1]),
                fmt_slots(&frame.pending_rewind_slots[0]),
                fmt_slots(&frame.pending_rewind_slots[1]),
            );
        }
        if let Ok(mut t) = texts.log.single_mut() {
            let lines: Vec<String> = frame.log.iter().rev().take(3).rev().cloned().collect();
            t.0 = if lines.is_empty() {
                "All cards face-down. Step forward to begin Pair 1.".to_string()
            } else {
                lines.join("\n")
            };
        }
        if let Ok(mut fl) = texts.full_log.single_mut() {
            fl.0 = if frame.log.is_empty() {
                "No battle events yet.".to_string()
            } else {
                frame
                    .log
                    .iter()
                    .enumerate()
                    .map(|(i, l)| format!("{:02}. {l}", i + 1))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
        }
    } else {
        if let Ok(mut t) = texts.queue.single_mut() {
            t.0 = "QUEUE: ready for battle sweep (Top-Left 1 → 9)".to_string();
        }
        if let Ok(mut t) = texts.log.single_mut() {
            t.0 = state.status_banner.clone();
        }
    }

    // 6. Dedicated Card Inspector (410px)
    if let Ok((e, ch)) = roots.inspector.single() {
        clear_children(&mut commands, ch);
        let active_revealed = active_frame.and_then(|frame| {
            let (side, slot) = (frame.active_side?, frame.active_slot?);
            let card = frame.grids[side.idx()][slot].as_ref()?;
            if card.face != CardFaceState::Revealed {
                return None;
            }
            Some(InspectedCard {
                card_id: card.card_id.clone(),
                copies: if card.golden { 3 } else { 1 },
                warded: card.warded,
                sealed: card.sealed,
                source_label: format!("Active Beat · {:?} @ {}", side, slot_name(slot)),
            })
        });
        let display_insp = active_revealed.or_else(|| state.inspected.clone());

        commands.entity(e).with_children(|insp| {
            insp.spawn((
                Text::new("CARD INSPECTOR"),
                fonts.font(&fonts.serif_bold, 13.0),
                TextColor(BRASS),
                TextLayout::new_with_linebreak(LineBreak::NoWrap),
            ));

            if let Some(ic) = display_insp
                && let Some(def) = state.run.catalog.card(&ic.card_id)
            {
                let col = color_for_grid_color(def.color);
                let lvl_txt = match ic.copies {
                    1 => "◆ Lv.1",
                    2 => "◆◆ Lv.2 (2/3)",
                    _ => "★ GOLDEN",
                };
                spawn_sym_text(
                    insp,
                    &format!("{}   {}", def.name, lvl_txt),
                    &fonts,
                    20.0,
                    if ic.copies >= 3 { BRASS_HI } else { PARCHMENT },
                    true,
                    true,
                );
                let art_kind = if def.portrait_recipe.is_some() {
                    "Portrait Forge"
                } else {
                    "Geometric Sigil"
                };
                let mut meta = format!(
                    "{} · Tier {} · {} · {}",
                    def.color.id().to_uppercase(),
                    if def.is_token { "T" } else { def.tier.roman() },
                    art_kind,
                    ic.source_label
                );
                if ic.warded {
                    meta.push_str(" · WARD");
                }
                if ic.sealed {
                    meta.push_str(" · SEALED");
                }
                spawn_sym_text(insp, &meta, &fonts, 13.0, col, true, true);

                // Base Copy block
                insp.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(SUBPANEL_BG),
                    BorderColor::all(BRASS_DIM),
                ))
                .with_children(|box_n| {
                    spawn_sym_text(box_n, "◆ BASE EFFECT", &fonts, 12.5, BRASS, true, false);
                    spawn_sym_text(box_n, &def.base_copy, &fonts, 15.0, PARCHMENT, false, true);
                });

                // Golden Preview block
                insp.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.16, 0.12, 0.05, 0.92)),
                    BorderColor::all(SOLAR),
                ))
                .with_children(|box_n| {
                    spawn_sym_text(
                        box_n,
                        "★ GOLDEN PAYOFF (3 COPIES)",
                        &fonts,
                        12.5,
                        BRASS_HI,
                        true,
                        false,
                    );
                    spawn_sym_text(
                        box_n,
                        &def.golden_copy,
                        &fonts,
                        15.0,
                        BRASS_HI,
                        false,
                        true,
                    );
                });

                let mut tags = Vec::new();
                if def.is_shop_card {
                    tags.push("Start-of-Shop trigger");
                }
                if def.tags.no_copy {
                    tags.push("no_copy");
                }
                if def.tags.no_resurrect {
                    tags.push("no_resurrect");
                }
                let sell_g = (ic.copies.clamp(1, 3) as i32) * 2;
                let footer = if tags.is_empty() {
                    format!("Sell refund: +{sell_g}g · Zero PWR/HP")
                } else {
                    format!("{} · Sell: +{sell_g}g", tags.join(" · "))
                };
                spawn_sym_text(insp, &footer, &fonts, 12.5, MUTED, false, true);
            } else {
                spawn_sym_text(
                    insp,
                    "All cards start face-down behind colored backs.\n\nStep forward (Space / →) or click any revealed card to inspect its Base & Golden effects.",
                    &fonts,
                    15.0,
                    MUTED,
                    false,
                    true,
                );
            }
        });
    }

    // 7. Full-Width Bottom Rewind Scrubber (1860×52, color-coded clickable ticks!)
    if let Ok((bar_e, ch)) = roots.scrubber.single() {
        clear_children(&mut commands, ch);
        let cur = state.frame_idx;
        commands.entity(bar_e).with_children(|bar| {
            let total = state.battle.as_ref().map_or(0, |b| b.frames.len());
            spawn_sym_text(
                bar,
                &if total > 0 {
                    format!("REWIND SCRUBBER ({}/{})", cur, total - 1)
                } else {
                    "REWIND SCRUBBER".to_string()
                },
                &fonts,
                13.5,
                BRASS_HI,
                true,
                false,
            );

            if let Some(trace) = &state.battle {
                let tick_w = ((1380.0 / trace.frames.len().max(1) as f32) - 4.0).clamp(12.0, 26.0);
                for f in trace.frames.iter().take(64) {
                    let is_trap = f
                        .log
                        .last()
                        .is_some_and(|l| l.contains("Mirror Trap") || l.contains("sprung"));
                    let col = if f.index == cur {
                        BRASS_HI
                    } else if is_trap {
                        TRAP_MAGENTA
                    } else {
                        match (f.kind, f.origin) {
                            (FrameKind::Start, _) => Color::srgb(0.45, 0.40, 0.34),
                            (FrameKind::FinalPoison, _) => EMERALD,
                            (_, BeatOrigin::Echo) => CRIMSON,
                            (_, BeatOrigin::Rewind) => VIOLET,
                            (_, BeatOrigin::CapDrain) => EMERALD,
                            (FrameKind::Preview, _) => SOLAR,
                            (FrameKind::Commit, _) => COBALT,
                        }
                    };
                    bar.spawn((
                        Button,
                        Node {
                            width: Val::Px(if f.index == cur { tick_w + 6.0 } else { tick_w }),
                            height: Val::Px(if f.index == cur { 32.0 } else { 22.0 }),
                            border: UiRect::all(Val::Px(if f.index == cur { 2.0 } else { 1.0 })),
                            ..default()
                        },
                        BackgroundColor(col),
                        BorderColor::all(if f.index == cur {
                            PARCHMENT
                        } else {
                            Color::srgb(0.08, 0.06, 0.05)
                        }),
                        GridButton::ScrubTo(f.index),
                    ));
                }
            } else {
                spawn_sym_text(
                    bar,
                    "Start a Fight to scrub any BattleFrame (Sweep · Echo · Rewind · Trap · Poison) without mutating Shop or RNG.",
                    &fonts,
                    13.0,
                    MUTED,
                    false,
                    false,
                );
            }
        });
    }

    // 8. Dynamic Overlays: Empty Socket brass 1..9 indices, Controller Directional Hover Arrows,
    // Shop Freeze toggles, and Battle Preview Chips
    if let Ok((ov_e, ch)) = roots.dyn_overlay.single() {
        clear_children(&mut commands, ch);
        commands.entity(ov_e).with_children(|ov| {
            // (a) Faint brass 1..9 sweep indices on empty sockets (Your Grid + Enemy/Champion Grid)
            for slot in 0..GRID_SLOTS {
                let you_empty = match state.phase {
                    TablePhase::Prep => state.run.grid[slot].is_none(),
                    TablePhase::Battle => active_frame
                        .and_then(|f| f.grids[0][slot].as_ref())
                        .is_none(),
                };
                if you_empty {
                    let c = grid_slot_center(Side::You, slot);
                    spawn_empty_socket_index(ov, &fonts, c, slot);
                }

                let show_right_grid = state.phase == TablePhase::Battle || state.champion_inspect;
                if show_right_grid {
                    let enemy_empty = if state.phase == TablePhase::Battle {
                        active_frame
                            .and_then(|f| f.grids[1][slot].as_ref())
                            .is_none()
                    } else {
                        state.champion_board[slot].is_none()
                    };
                    if enemy_empty {
                        let c = grid_slot_center(Side::Enemy, slot);
                        spawn_empty_socket_index(ov, &fonts, c, slot);
                    }
                }
            }

            // (b) Directional Hover Arrows (Above / Below / Left / Right from controller's perspective)
            if let Some((side, slot)) = state.hovered_grid {
                let src = grid_slot_center(side, slot);
                for (dir_label, n_slot) in controller_directions(slot) {
                    let dst = grid_slot_center(side, n_slot);
                    let mid = src.lerp(dst, 0.52);
                    ov.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(mid.x - 46.0),
                            top: Val::Px(mid.y - 14.0),
                            width: Val::Px(92.0),
                            height: Val::Px(28.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.14, 0.10, 0.05, 0.94)),
                        BorderColor::all(BRASS_HI),
                        GlobalZIndex(16),
                        Pickable::IGNORE,
                    ))
                    .with_children(|pill| {
                        spawn_sym_text(pill, dir_label, &fonts, 12.5, BRASS_HI, true, false);
                    });
                }
            }

            // (c) Per-slot Freeze (`free`) buttons tucked cleanly on the bottom rim of each Shop offer
            if state.phase == TablePhase::Prep && !state.champion_inspect {
                for (idx, offer) in state.run.shop.iter().enumerate().take(5) {
                    if let Some(off) = offer {
                        let c = shop_slot_center(idx);
                        ov.spawn((
                            Button,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(c.x - 48.0),
                                top: Val::Px(c.y + SHOP_CARD_H * 0.5 - 24.0),
                                width: Val::Px(96.0),
                                height: Val::Px(22.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.2)),
                                ..default()
                            },
                            BackgroundColor(if off.frozen {
                                Color::srgba(0.12, 0.24, 0.38, 0.96)
                            } else {
                                Color::srgba(0.08, 0.06, 0.05, 0.90)
                            }),
                            BorderColor::all(if off.frozen { COBALT } else { BRASS_DIM }),
                            GlobalZIndex(10),
                            GridButton::FreezeOffer(idx),
                        ))
                        .with_children(|btn| {
                            spawn_sym_text(
                                btn,
                                if off.frozen { "◈ FROZEN" } else { "FREEZE" },
                                &fonts,
                                11.0,
                                if off.frozen { COBALT } else { MUTED },
                                true,
                                false,
                            );
                        });
                    }
                }
                // Reserve Bench caption tucked cleanly in the 24px gap between Shop Row 2 and Bench
                let bench_label_y =
                    SHOP_BENCH_TOP + 2.0 * SHOP_CARD_H + SHOP_ROW_GAP + 3.0;
                ov.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(RIGHT_COL_X),
                        top: Val::Px(bench_label_y),
                        width: Val::Px(RIGHT_COL_W),
                        height: Val::Px(18.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|lbl| {
                    spawn_sym_text(
                        lbl,
                        "RESERVE BENCH (2 SLOTS · NO COMBAT/SHOP TRIGGERS)",
                        &fonts,
                        12.0,
                        MUTED,
                        true,
                        false,
                    );
                });
            }

            // (d) Floating Pending Preview Chip tucked cleanly at bottom rim of active spotlighted card
            if let Some(frame) = active_frame
                && frame.kind == FrameKind::Preview
                && !frame.preview_chips.is_empty()
                && let (Some(side), Some(slot)) = (frame.active_side, frame.active_slot)
            {
                let c = spotlight_card_center(side, slot);
                let chip_y = (c.y + GRID_CARD_H * SPOTLIGHT_SCALE * 0.5 + 4.0)
                    .min(SCRUBBER_TOP - 38.0);
                ov.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px((c.x - 122.0).clamp(HEADER_LEFT, DESIGN_W - 310.0)),
                        top: Val::Px(chip_y),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.24, 0.16, 0.04, 0.96)),
                    BorderColor::all(BRASS_HI),
                    GlobalZIndex(22),
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    spawn_sym_text(
                        p,
                        &format!("PENDING: {}", frame.preview_chips.join(" · ")),
                        &fonts,
                        14.0,
                        BRASS_HI,
                        true,
                        false,
                    );
                });
            }
        });
    }
}

fn spawn_empty_socket_index(
    ov: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    center: Vec2,
    slot: usize,
) {
    let is_center = slot == 4;
    let num_col = if is_center {
        Color::srgba(0.92, 0.78, 0.44, 0.62)
    } else {
        Color::srgba(0.84, 0.70, 0.42, 0.36)
    };
    let sub_col = if is_center {
        Color::srgba(0.92, 0.78, 0.44, 0.70)
    } else {
        Color::srgba(0.80, 0.66, 0.38, 0.40)
    };
    ov.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(center.x - 56.0),
            top: Val::Px(center.y - 40.0),
            width: Val::Px(112.0),
            height: Val::Px(80.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(2.0),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|n| {
        n.spawn((
            Text::new(format!("{}", slot + 1)),
            fonts.font(&fonts.serif_bold, 44.0),
            TextColor(num_col),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
        ));
        n.spawn((
            Text::new(slot_name(slot)),
            fonts.font(&fonts.serif_bold, 12.5),
            TextColor(sub_col),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
        ));
    });
}

// ---------------------------------------------------------------------------
// Unit Tests (Layout Budget, Flip Math & Rewind Scrubber Invariance)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_1920x1080_layout_budget_matches_spec() {
        // 3 columns: 700 + 15 + 430 + 15 + 700 = 1860
        assert_eq!(LEFT_COL_W + 15.0 + CENTER_COL_W + 15.0 + RIGHT_COL_W, HEADER_W);
        assert_eq!(CENTER_COL_X, LEFT_COL_X + LEFT_COL_W + 15.0);
        assert_eq!(RIGHT_COL_X, CENTER_COL_X + CENTER_COL_W + 15.0);

        // Center column exact 950px vertical sum: 84 + 84 + 86 + 54 + 84 + 108 + 410 + 40 = 950
        let panels = VITALS_H + VITALS_H + BEAT_CALLOUT_H + QUEUE_STRIP_H + CONTROLS_H + LOG_H + INSPECTOR_H;
        let gaps: f32 = CENTER_GAPS.iter().sum();
        assert_eq!(panels, 910.0);
        assert_eq!(gaps, 40.0);
        assert_eq!(panels + gaps, STAGE_H);

        // Your 3×3 Grid: 3×198 + 2×14 = 622, 3×278 + 2×14 = 862
        assert_eq!(3.0 * GRID_CARD_W + 2.0 * GRID_GAP, 622.0);
        assert_eq!(3.0 * GRID_CARD_H + 2.0 * GRID_GAP, 862.0);

        // Shop + Bench exact total height = 788px
        let shop_bench_h = 2.0 * SHOP_CARD_H + SHOP_ROW_GAP + SHOP_TO_BENCH_GAP + BENCH_CARD_H;
        assert_eq!(shop_bench_h, 788.0);

        // Header + Stage + Scrubber fit inside 1080p cleanly
        assert_eq!(HEADER_H, 52.0);
        assert_eq!(SCRUBBER_H, 52.0);
        const { assert!(SCRUBBER_TOP + SCRUBBER_H <= DESIGN_H) };

        // Horizontally mirrored Enemy grid: TR (slot 2) is closer to center than TL (slot 0)
        assert!(grid_slot_center(Side::Enemy, 2).x < grid_slot_center(Side::Enemy, 0).x);
        // Your grid: TR (slot 2) is closer to center than TL (slot 0)
        assert!(grid_slot_center(Side::You, 2).x > grid_slot_center(Side::You, 0).x);

        // Top-row and bottom-row 1.25× spotlight centers must clear column titles & bottom scrubber
        let half_h = GRID_CARD_H * SPOTLIGHT_SCALE * 0.5;
        for side in [Side::You, Side::Enemy] {
            for slot in 0..GRID_SLOTS {
                let c = spotlight_card_center(side, slot);
                assert!(
                    c.y - half_h >= STAGE_TOP + 37.5,
                    "slot {slot} spotlight top edge clipped column title: {}",
                    c.y - half_h
                );
                assert!(
                    c.y + half_h <= SCRUBBER_TOP - 7.5,
                    "slot {slot} spotlight bottom edge clipped scrubber: {}",
                    c.y + half_h
                );
            }
        }
    }

    #[test]
    fn single_sided_3d_flip_stays_within_front_facing_hemisphere() {
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            let (ang, swapped) = flip_y_angle_and_second_half(t);
            assert!(
                ang.abs() <= FRAC_PI_2 + 1e-5,
                "angle {ang} at t={t} crossed into backface-culled >90° zone"
            );
            assert_eq!(swapped, t >= 0.5);
        }
        assert!((flip_y_angle_and_second_half(0.0).0).abs() < 1e-5);
        assert!((flip_y_angle_and_second_half(1.0).0).abs() < 1e-5);
    }

    #[test]
    fn rewind_scrubber_restores_exact_state_without_mutating_run_or_rng() {
        let (mut run, champion_record, enemy_opponent) =
            GridTableState::new_run_parts(0x53);
        run.gold = 20;
        run.shop = vec![
            Some(ShopOffer { card_id: "pyromancer".into(), frozen: false }),
            Some(ShopOffer { card_id: "sun_idol".into(), frozen: false }),
        ];
        run.buy_to_slot(0, OwnedSlot::Grid(0)).unwrap();
        run.buy_to_slot(1, OwnedSlot::Grid(4)).unwrap();
        let enemy = enemy_opponent.board.clone();
        let trace = run.fight(&enemy);

        let gold_snap = run.gold;
        let rng_snap = run.rng_state;
        let shop_snap = run.shop.clone();
        let grid_snap = run.grid.clone();

        let mut ts = GridTableState {
            run,
            phase: TablePhase::Battle,
            champion_inspect: false,
            champion_board: champion_record.board.slots.clone(),
            champion_record,
            enemy_opponent,
            enemy_board: enemy,
            battle: Some(trace.clone()),
            frame_idx: 0,
            prev_frame_idx: None,
            autoplay: false,
            speed_fast: false,
            autoplay_timer: 0.0,
            full_log_open: false,
            sell_banner_forced: false,
            status_banner: String::new(),
            inspected: None,
            hovered_grid: None,
            drag: None,
            flips: Vec::new(),
            dirty: false,
        };

        let last = trace.frames.len() - 1;
        ts.set_frame(last);
        assert_eq!(ts.frame_idx, last);
        ts.set_frame(1);
        assert_eq!(ts.frame_idx, 1);
        assert_eq!(ts.battle.as_ref().unwrap().frames[ts.frame_idx], trace.frames[1]);
        assert_eq!(ts.run.gold, gold_snap);
        assert_eq!(ts.run.rng_state, rng_snap);
        assert_eq!(ts.run.shop, shop_snap);
        assert_eq!(ts.run.grid, grid_snap);
    }

    #[test]
    fn first_shop_and_new_run_use_blind_r1_ghosts_and_update_life_and_catchup_gold() {
        let (run, champion_record, enemy_opponent) =
            GridTableState::new_run_parts(DEFAULT_TABLETOP_SEED);
        let mut ts = GridTableState {
            run,
            phase: TablePhase::Prep,
            champion_inspect: false,
            champion_board: champion_record.board.slots.clone(),
            champion_record,
            enemy_board: enemy_opponent.board.clone(),
            enemy_opponent,
            battle: None,
            frame_idx: 0,
            prev_frame_idx: None,
            autoplay: false,
            speed_fast: false,
            autoplay_timer: 0.0,
            full_log_open: false,
            sell_banner_forced: false,
            status_banner: String::new(),
            inspected: None,
            hovered_grid: None,
            drag: None,
            flips: Vec::new(),
            dirty: false,
        };

        // 1. Initial first shop: 2-card Tier I blind ghost + pinned Archon Mira champion
        assert_eq!(ts.run.round, 1);
        assert_eq!(ts.run.gold, 6);
        assert_eq!(ts.run.lives, 3);
        assert!(!ts.enemy_opponent.is_champion);
        assert_eq!(ts.enemy_board.iter().flatten().count(), 2);
        assert_eq!(ts.champion_record.player_tag, "Archon Mira");
        assert_eq!(ts.champion_board, ts.champion_record.board.slots);

        // Same opening offers have BOTH a reachable win and a reachable loss against the fixed R1 ghost.
        let win_pair =
            find_legal_r1_pair_with_outcome(&ts.run, &ts.enemy_board, BattleOutcome::YouWin)
                .expect("default seed must have reachable R1 win");
        let loss_pair =
            find_legal_r1_pair_with_outcome(&ts.run, &ts.enemy_board, BattleOutcome::EnemyWin)
                .expect("default seed must have reachable R1 loss");
        assert_ne!(win_pair, loss_pair);

        // Play the losing placement on the first shop -> real EnemyWin -> R2 lives=2, +1g catch-up
        let c1 = ts.run.shop[loss_pair.0].as_ref().unwrap().card_id.clone();
        let c2 = ts.run.shop[loss_pair.1].as_ref().unwrap().card_id.clone();
        let has_tax = c1 == "tax_shrine" || c2 == "tax_shrine";
        ts.run
            .buy_to_slot(loss_pair.0, OwnedSlot::Grid(loss_pair.2))
            .unwrap();
        ts.run
            .buy_to_slot(loss_pair.1, OwnedSlot::Grid(loss_pair.3))
            .unwrap();
        let trace = ts.run.fight(&ts.enemy_board.clone());
        assert_eq!(trace.outcome, BattleOutcome::EnemyWin);
        ts.run.finish_battle_to_next_shop(trace.outcome);
        ts.assign_round_opponent();

        assert_eq!(ts.run.round, 2);
        assert_eq!(ts.run.lives, 2);
        if !has_tax {
            assert_eq!(ts.run.gold, 8, "R2 base 7g + 1g loss catch-up");
        }
        assert!(!ts.enemy_opponent.is_champion);
        assert_eq!(ts.enemy_board.iter().flatten().count(), 3);

        // 2. Separately exercise New Run from mid-run state
        let next_seed = ts.run.rng_state.wrapping_add(1);
        ts.reset_run_for_seed(next_seed);
        assert_eq!(ts.run.round, 1);
        assert_eq!(ts.run.gold, 6);
        assert_eq!(ts.run.lives, 3);
        assert!(ts.run.grid.iter().all(Option::is_none));
        assert!(!ts.enemy_opponent.is_champion);
        assert_eq!(
            ts.enemy_board.iter().flatten().count(),
            2,
            "New Run must use the 2-card blind R1 ghost path, never a 6-card fixture"
        );
        assert_eq!(ts.champion_board, ts.champion_record.board.slots);

        // Real fight in New Run produces a valid result and advances to R2 cleanly.
        let new_run_pair =
            find_legal_r1_pair_with_outcome(&ts.run, &ts.enemy_board, BattleOutcome::YouWin)
                .or_else(|| {
                    find_legal_r1_pair_with_outcome(
                        &ts.run,
                        &ts.enemy_board,
                        BattleOutcome::EnemyWin,
                    )
                })
                .expect("New Run R1 opening must produce a decisive legal matchup");
        ts.run
            .buy_to_slot(new_run_pair.0, OwnedSlot::Grid(new_run_pair.2))
            .unwrap();
        ts.run
            .buy_to_slot(new_run_pair.1, OwnedSlot::Grid(new_run_pair.3))
            .unwrap();
        let r2_trace = ts.run.fight(&ts.enemy_board.clone());
        ts.run.finish_battle_to_next_shop(r2_trace.outcome);
        ts.assign_round_opponent();
        assert_eq!(ts.run.round, 2);
        assert_eq!(ts.enemy_board.iter().flatten().count(), 3);
    }
}
