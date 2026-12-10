//! Core Autobattler 3D Walnut Tabletop, Physical Spring/Tilt Engine & Scripted Walk.
//!
//! Overhauled through 3-provider UI/UX Council (`Neon` + `Opus` + `Sol`):
//! - Enlarged full-canvas cards (`1.06×` Prep, `1.12×/1.02×/0.94×` Combat 5/6/7 slots) driven by one
//!   unified [`layout_metrics`] source of truth
//! - Real 3D physical card handling (`CardMotion`: damped spring translation, preserved grab offset,
//!   velocity-driven 3D pitch/roll banking, Z-sway, hover 3D cursor tilt, lifted dynamic shadows,
//!   smooth Board & Hand neighbor displacement)
//! - Effortless 3D Card Zoom / Inspect (Right-click or `I`/`Z` on any card; Left-click during Combat
//!   auto-pauses; shows real 3D related Token / Resonant Fusion preview cards & Aura glossary)
//! - Unambiguous spatial separation of **Reorder/Swap** (horizontal drag with live neighbor
//!   displacement + brass insertion bar) vs. **Deliberate Grafting** (revealed Upper Graft Pocket
//!   above eligible ungrafted Board hosts) + 1-click **`⇄ Swap Host (0g)`** (`S` / action bar / Inspect)
//! - Causal choreographed combat beats (`combat_anim`) with windup/lunge/hitstop/recoil/return,
//!   curved Bézier ranged projectiles, bold target-anchored floating numbers, pacing controls
//!   (`Pause / Step / 1× / 2× / Skip`), and an inlaid dark-walnut **Archival Battle Chronicle**.

mod combat_anim;
mod layout_metrics;

use std::collections::HashMap;
use std::path::PathBuf;

use bevy::{
    app::AppExit,
    input::mouse::MouseWheel,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    text::LineBreak,
};

use crate::{
    card_ui::{CardArtEngine, CardFonts},
    cards::CardColor,
    core_cards::{CoreAbility, TeamAuraKind, UnitAuraKind, UnitAuras},
    core_combat::{CombatOutcome, CombatSide, CombatUnitSnapshot, MAX_COMBAT_SLOTS},
    core_run::{
        CORE_BOARD_SLOTS, CORE_BUY_COST, CORE_HAND_SLOTS, CORE_MAX_ROUNDS, CORE_REROLL_COST,
        CORE_SELL_GRAFTED_VALUE, CORE_SELL_VALUE, CoreRunState, CoreRunStatus, CoreUnit,
        DiscoverSource, FusionCrest, core_next_tier_unlock,
    },
    layout::{self, CAM_Z, DESIGN_H, DESIGN_W, LANE_W, PX_PER_UNIT, to_world_at},
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    outworld_ui::is_core_autobattler_mode,
};

use combat_anim::{
    BeatKind, ChronicleEntry, ChronicleSegment, ChronicleSummary, ChronicleTone,
    CombatPlaybackState, PopupStyle, projectile_arc_point,
};
use layout_metrics::{
    BOARD_REORDER_Y_MAX, BOARD_REORDER_Y_MIN, CARD_H, CARD_W, CHRONICLE_BOTTOM, CHRONICLE_TOP,
    COMBAT_MIDLINE_Y, DESK_Z, DRAG_Z, ENEMY_COMBAT_Y, HAND_BASE_Y, HAND_CENTER_X, HAND_HOVER_SCALE,
    HAND_HOVER_Y, HAND_SCALE, HOVER_Z, INSPECT_CENTER_SOLO, INSPECT_CENTER_WITH_RELATED,
    INSPECT_RELATED_SCALE, INSPECT_SCALE, INSPECT_Z, PREP_CARD_H, PREP_CARD_W, PREP_MIDLINE_Y,
    PREP_SCALE, PREP_XS, REST_Z, RIGHT_COL_W, RIGHT_COL_X, SELL_ZONE_RECT, SHADOW_Z,
    SHOP_ROW_Y, SOCKET_Z, YOU_COMBAT_Y, YOU_PREP_Y, board_insertion_bar_x, board_insertion_slot,
    card_half_h, card_half_w, combat_aura_chip_y, combat_clash_seam_y, combat_slot_layout,
    graft_pocket_rect, hand_hover_neighbor_shift, hand_slot_layout, hit_test_card, in_sell_zone,
    point_in_rect, shop_slot_layout,
};

// ---------------------------------------------------------------------------
// Palette & Animation Constants
// ---------------------------------------------------------------------------

const DRAG_THRESHOLD_PX: f32 = 9.0;
const FUSION_FLIP_DURATION: f32 = 0.62;
const HOST_SWAP_FLIP_DURATION: f32 = 0.38;

const BRASS: Color = Color::srgb(0.88, 0.74, 0.44);
const BRASS_HI: Color = Color::srgb(0.98, 0.86, 0.56);
const BRASS_DIM: Color = Color::srgba(0.80, 0.65, 0.37, 0.45);
const PARCHMENT: Color = Color::srgb(0.94, 0.90, 0.82);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.68);
const DIM_TEXT: Color = Color::srgba(0.80, 0.74, 0.63, 0.48);
const DISABLED_BG: Color = Color::srgba(0.10, 0.085, 0.075, 0.72);
const DISABLED_TEXT: Color = Color::srgba(0.62, 0.57, 0.50, 0.62);
const CRIMSON: Color = Color::srgb(0.90, 0.32, 0.26);
const EMERALD: Color = Color::srgb(0.32, 0.84, 0.52);
const COBALT: Color = Color::srgb(0.36, 0.70, 0.96);
const PANEL_BG: Color = Color::srgba(0.055, 0.044, 0.035, 0.92);
const CHRONICLE_BG: Color = Color::srgba(0.048, 0.038, 0.030, 0.92);
const OVERLAY_BG: Color = Color::srgb(0.045, 0.036, 0.028);
const BTN_BG: Color = Color::srgba(0.12, 0.092, 0.066, 0.96);
const BTN_PRIMARY_BG: Color = Color::srgba(0.28, 0.20, 0.09, 0.98);
const BTN_FUSE_BG: Color = Color::srgba(0.36, 0.25, 0.08, 0.99);

/// Returns a properly capitalized display name for any card or curated fusion id.
pub(crate) fn fusion_display_name(catalog: &crate::core_cards::CoreCatalog, id: &str) -> String {
    if let Some(def) = catalog.card(id) {
        return def.name.clone();
    }
    id.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ---------------------------------------------------------------------------
// Plugin & CLI Walk Config
// ---------------------------------------------------------------------------

#[derive(Resource, Debug, Clone)]
pub struct CoreWalkConfig {
    pub output_dir: PathBuf,
    pub seed: u64,
}

pub struct CoreTabletopPlugin;

impl Plugin for CoreTabletopPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_core_tabletop.run_if(is_core_autobattler_mode))
            .add_systems(
                Update,
                (
                    fit_core_stage,
                    drive_core_walk.run_if(resource_exists::<CoreWalkRunner>),
                    handle_core_buttons,
                    handle_core_input,
                    tick_core_combat,
                    reconcile_core_cards,
                    reconcile_inspect_cards,
                    animate_core_cards,
                    sync_core_hud_and_overlays,
                )
                    .chain()
                    .run_if(is_core_autobattler_mode),
            );
    }
}

// ---------------------------------------------------------------------------
// Rich Symbol Text Helper (DejaVuSans-Bold for ★ ◆ ◈ ✦ ♥ × ⇄ ⚔ ⏸ ▶ — ZERO tofu!)
// ---------------------------------------------------------------------------

fn is_sym_glyph(c: char) -> bool {
    matches!(
        c,
        '★' | '☆'
            | '◆'
            | '◇'
            | '◈'
            | '✦'
            | '♥'
            | '↳'
            | '▲'
            | '▼'
            | '◀'
            | '▶'
            | '×'
            | '❄'
            | '→'
            | '↔'
            | '⇄'
            | '⚔'
            | '⏸'
            | '⏭'
            | '−'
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
    let base_face = if bold {
        &fonts.serif_bold
    } else {
        &fonts.serif_regular
    };
    let has_sym = text.chars().any(is_sym_glyph);
    if !has_sym {
        parent.spawn((
            Text::new(text.to_string()),
            fonts.font(base_face, size),
            TextColor(color),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
        ));
        return;
    }

    parent
        .spawn((
            Text::new(""),
            fonts.font(base_face, size),
            TextColor(color),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
        ))
        .with_children(|t| {
            let mut buf = String::new();
            let mut cur_sym = false;
            for ch in text.chars() {
                let sym = is_sym_glyph(ch);
                if !buf.is_empty() && sym != cur_sym {
                    let face = if cur_sym { &fonts.symbols } else { base_face };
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
                let face = if cur_sym { &fonts.symbols } else { base_face };
                t.spawn((
                    TextSpan::new(buf),
                    fonts.font(face, size),
                    TextColor(color),
                ));
            }
        });
}

fn color_accent(color: CardColor) -> Color {
    let [r, g, b] = color.accent_srgb();
    Color::srgb(r, g, b)
}

// ---------------------------------------------------------------------------
// State, Drag Intent, Inspect, Physics & ECS Components
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoreStage {
    Prep,
    Combat,
    RunOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum CardZone {
    Shop(usize),
    Board(usize),
    Hand(usize),
    CombatYou(usize),
    CombatEnemy(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Selection {
    Board(usize),
    Hand(usize),
}

#[derive(Debug, Clone)]
struct DragState {
    from: Selection,
    start_px: Vec2,
    grab_offset: Vec2,
    active: bool,
}

/// Unambiguous spatial drag intent: horizontal board motion ALWAYS reorders/inserts/swaps;
/// Grafting ONLY activates when intentionally dropping into a target's revealed Upper Graft Pocket!
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragIntent {
    BoardReorder { to: usize },
    HandDeploy { at: usize },
    HandSwapBoard { board_idx: usize },
    HandReorder { to: usize },
    ReturnToHand,
    Graft { host: usize },
    GraftInvalid { host: usize },
    SellZone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RelatedInspectSpec {
    label: String,
    tex: Handle<Image>,
    is_dual: bool,
    is_golden: bool,
}

#[derive(Debug, Clone)]
struct InspectState {
    title: String,
    subtitle: String,
    main_tex: Handle<Image>,
    is_dual: bool,
    is_golden: bool,
    board_slot_if_grafted: Option<usize>,
    related: Vec<RelatedInspectSpec>,
    aura_glossary: Vec<(String, String, Color)>,
    resume_combat_on_close: bool,
}

#[derive(Component)]
struct CoreCamera;

#[derive(Component)]
struct CoreDeskMesh;

#[derive(Component)]
struct CorePrepSocket(usize);

#[derive(Component)]
struct InspectScrimMesh;

#[derive(Component)]
struct InspectCardMesh {
    is_main: bool,
    total_related: usize,
    pos: Vec2,
    z: f32,
    scale: f32,
    tilt: Vec2,
    shadow_ent: Entity,
}

#[derive(Component)]
struct CoreCardShadow;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum CardEntityKey {
    Shop(usize, String),
    RunUnit(u64),
    CombatUnit(CombatSide, u64),
}

/// Real 3D physical card state: damped spring position, velocity banking, cursor 3D tilt, sheen.
#[derive(Component)]
struct CoreCardMesh {
    key: CardEntityKey,
    zone: CardZone,
    // Target pose updated on reconcile / layout / hover / drag
    target_pos: Vec2,
    target_z: f32,
    target_scale: f32,
    target_rot_z: f32,
    // Live simulated physical pose
    pos: Vec2,
    vel: Vec2,
    z: f32,
    scale: f32,
    rot_z: f32,
    tilt: Vec2,
    hover_energy: f32,
    // Visual flags
    is_dual: bool,
    is_golden: bool,
    fusion_ready: bool,
    hit_flash: f32,
    dying_progress: f32,
    shadow_ent: Entity,
}

#[derive(Debug, Clone)]
struct CardFlipAnim {
    unit_id: u64,
    elapsed: f32,
    duration: f32,
    pre_tex: Handle<Image>,
    post_tex: Handle<Image>,
    swapped: bool,
    is_fusion: bool,
}

#[derive(Component)]
struct CoreHudRoot;

#[derive(Component)]
struct CoreDynamicUiRoot;

#[derive(Component)]
struct CoreActionButton(CoreButton);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoreButton {
    ToggleChampionOverlay,
    ToggleChronicleOverlay,
    ChronicleScrollUp,
    ChronicleScrollDown,
    CloseInspect,
    InspectChampionCard(usize),
    InspectDiscoverCard(usize),
    NewRun,
    Reroll,
    FreezeAll,
    Fight,
    BuyShop(usize),
    ToggleFreezeSlot(usize),
    MoveBoardLeft(usize),
    MoveBoardRight(usize),
    ReturnBoardToHand(usize),
    SwapGraftHost(usize),
    UngraftBoard(usize),
    EvolveFusion(usize),
    SellBoard(usize),
    SellHand(usize),
    PickDiscover(usize),
    ToggleCombatPause,
    StepCombatBeat,
    ToggleCombatSpeed,
    SkipCombat,
    ContinueAfterCombat,
}

#[derive(Resource)]
struct CoreMeshes {
    card: Handle<Mesh>,
    shadow: Handle<Mesh>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CoreFaceKey {
    card_id: String,
    graft_id: Option<String>,
    graft_golden: bool,
    pwr: i32,
    hp: i32,
    golden: bool,
    fusion_crest: Option<(bool, String)>,
    is_token: bool,
    token_note: Option<String>,
}

#[derive(Resource)]
struct CoreSession {
    run: CoreRunState,
    stage: CoreStage,
    champion_overlay_open: bool,
    champ_slide: f32,
    chronicle_overlay_open: bool,
    chronicle_scroll: usize,
    inspect: Option<InspectState>,
    inspect_dirty: bool,
    selected: Option<Selection>,
    hovered: Option<CardZone>,
    drag: Option<DragState>,
    drag_intent: Option<DragIntent>,
    cursor_design: Vec2,
    card_flip: Option<CardFlipAnim>,
    playback: Option<CombatPlaybackState>,
    last_chronicle: Option<ChronicleSummary>,
    speed_2x: bool,
    face_cache: HashMap<CoreFaceKey, Handle<Image>>,
    toast: Option<(String, f32)>,
    cards_dirty: bool,
    ui_dirty: bool,
}

impl CoreSession {
    fn new(seed: u64) -> Self {
        Self {
            run: CoreRunState::new(seed),
            stage: CoreStage::Prep,
            champion_overlay_open: false,
            champ_slide: 0.0,
            chronicle_overlay_open: false,
            chronicle_scroll: 0,
            inspect: None,
            inspect_dirty: false,
            selected: None,
            hovered: None,
            drag: None,
            drag_intent: None,
            cursor_design: Vec2::new(DESIGN_W * 0.5, DESIGN_H * 0.5),
            card_flip: None,
            playback: None,
            last_chronicle: None,
            speed_2x: false,
            face_cache: HashMap::new(),
            toast: None,
            cards_dirty: true,
            ui_dirty: true,
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), 2.2));
        self.ui_dirty = true;
    }

    fn mark_dirty(&mut self) {
        self.cards_dirty = true;
        self.ui_dirty = true;
    }

    fn active_chronicle_entries(&self) -> &[ChronicleEntry] {
        self.playback
            .as_ref()
            .map(|pb| pb.chronicle.as_slice())
            .or_else(|| self.last_chronicle.as_ref().map(|s| s.entries.as_slice()))
            .unwrap_or(&[])
    }

    fn close_inspect(&mut self) {
        if let Some(insp) = self.inspect.take() {
            if insp.resume_combat_on_close
                && let Some(pb) = self.playback.as_mut()
            {
                pb.paused = false;
            }
            self.inspect_dirty = true;
            self.ui_dirty = true;
        }
    }

    /// Triggers an irreversible True Fusion evolution at `board_idx` with 3D Y-axis flip!
    fn trigger_true_fusion(
        &mut self,
        board_idx: usize,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) {
        let pre_tex = self.run.board.get(board_idx).cloned().map(|u| {
            let crest = self.run.fusion_crest(board_idx);
            self.face_for_run_unit(&u, &crest, art, images)
        });
        match self.run.evolve_true_fusion(board_idx) {
            Ok(fid) => {
                let fname = fusion_display_name(&self.run.catalog, &fid);
                if let (Some(pre_tex), Some(new_unit)) =
                    (pre_tex, self.run.board.get(board_idx).cloned())
                {
                    let post_tex =
                        self.face_for_run_unit(&new_unit, &FusionCrest::None, art, images);
                    self.card_flip = Some(CardFlipAnim {
                        unit_id: new_unit.id,
                        elapsed: 0.0,
                        duration: FUSION_FLIP_DURATION,
                        pre_tex,
                        post_tex,
                        swapped: false,
                        is_fusion: true,
                    });
                }
                self.set_toast(format!("★ Evolved True Fusion: {fname}"));
                self.selected = None;
                self.close_inspect();
                self.mark_dirty();
            }
            Err(e) => self.set_toast(format!("{e}")),
        }
    }

    /// Swaps Host `A` ↔ Graft `B` (`0g`) at `board_idx` with a crisp 3D Y-axis flip!
    fn trigger_host_swap(
        &mut self,
        board_idx: usize,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) {
        let pre_tex = self.run.board.get(board_idx).cloned().map(|u| {
            let crest = self.run.fusion_crest(board_idx);
            self.face_for_run_unit(&u, &crest, art, images)
        });
        match self.run.swap_graft_host(board_idx) {
            Ok(new_host_id) => {
                let host_name = self
                    .run
                    .board
                    .get(board_idx)
                    .and_then(|u| self.run.catalog.card(&u.card_id).map(|d| d.name.clone()))
                    .unwrap_or_else(|| "Unit".into());
                if let (Some(pre_tex), Some(new_unit)) =
                    (pre_tex, self.run.board.get(board_idx).cloned())
                {
                    let crest = self.run.fusion_crest(board_idx);
                    let post_tex = self.face_for_run_unit(&new_unit, &crest, art, images);
                    self.card_flip = Some(CardFlipAnim {
                        unit_id: new_host_id,
                        elapsed: 0.0,
                        duration: HOST_SWAP_FLIP_DURATION,
                        pre_tex,
                        post_tex,
                        swapped: false,
                        is_fusion: false,
                    });
                }
                self.set_toast(format!("⇄ Host is now {host_name} (0g)"));
                self.selected = Some(Selection::Board(board_idx));
                if self.inspect.is_some() {
                    self.open_inspect_for_zone(CardZone::Board(board_idx), art, images);
                }
                self.mark_dirty();
            }
            Err(e) => self.set_toast(format!("{e}")),
        }
    }

    fn start_combat(&mut self) {
        if self.stage != CoreStage::Prep {
            return;
        }
        match self.run.fight_round() {
            Ok(summary) => {
                self.champion_overlay_open = false;
                self.chronicle_overlay_open = false;
                self.close_inspect();
                self.selected = None;
                self.drag = None;
                self.drag_intent = None;
                self.toast = None;
                self.playback = Some(CombatPlaybackState::from_report(
                    summary.round,
                    summary.opponent_label,
                    summary.is_champion,
                    summary.report,
                    self.speed_2x,
                ));
                self.stage = CoreStage::Combat;
                self.mark_dirty();
            }
            Err(e) => self.set_toast(format!("{e}")),
        }
    }

    fn finish_combat(&mut self) {
        if let Some(pb) = self.playback.take() {
            self.last_chronicle = Some(pb.summary());
        }
        self.chronicle_overlay_open = false;
        self.close_inspect();
        self.stage = match self.run.status {
            CoreRunStatus::InProgress => CoreStage::Prep,
            CoreRunStatus::ChampionVictory | CoreRunStatus::Eliminated => CoreStage::RunOver,
        };
        self.mark_dirty();
    }

    fn face_for_run_unit(
        &mut self,
        unit: &CoreUnit,
        crest: &FusionCrest,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        let (pwr, hp) = unit.total_stats(&self.run.catalog);
        let fusion_crest = match crest {
            FusionCrest::None => None,
            FusionCrest::Dormant { fusion_id } => {
                Some((false, fusion_display_name(&self.run.catalog, fusion_id)))
            }
            FusionCrest::Ready { fusion_id } => {
                Some((true, fusion_display_name(&self.run.catalog, fusion_id)))
            }
        };
        let key = CoreFaceKey {
            card_id: unit.card_id.clone(),
            graft_id: unit.graft.as_ref().map(|g| g.card_id.clone()),
            graft_golden: unit.graft.as_ref().is_some_and(|g| g.golden),
            pwr,
            hp,
            golden: unit.golden,
            fusion_crest: fusion_crest.clone(),
            is_token: false,
            token_note: None,
        };
        if let Some(h) = self.face_cache.get(&key) {
            return h.clone();
        }
        let host = self
            .run
            .catalog
            .card(&unit.card_id)
            .expect("valid host card_id");
        let graft = unit.graft.as_ref().and_then(|g| {
            self.run
                .catalog
                .card(&g.card_id)
                .map(|def| (def, g.golden))
        });
        let crest_ref = fusion_crest.as_ref().map(|(r, name)| (*r, name.as_str()));
        let handle =
            art.spawn_core_card_face(images, host, graft, pwr, hp, unit.golden, crest_ref);
        self.face_cache.insert(key, handle.clone());
        handle
    }

    fn face_for_catalog_id(
        &mut self,
        card_id: &str,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        let def = self
            .run
            .catalog
            .card(card_id)
            .expect("valid catalog card_id")
            .clone();
        let key = CoreFaceKey {
            card_id: def.id.clone(),
            graft_id: None,
            graft_golden: false,
            pwr: def.base_pwr,
            hp: def.base_hp,
            golden: false,
            fusion_crest: None,
            is_token: false,
            token_note: None,
        };
        if let Some(h) = self.face_cache.get(&key) {
            return h.clone();
        }
        let handle = art.spawn_core_card_face(
            images,
            &def,
            None,
            def.base_pwr,
            def.base_hp,
            false,
            None,
        );
        self.face_cache.insert(key, handle.clone());
        handle
    }

    #[allow(clippy::too_many_arguments)]
    fn face_for_token(
        &mut self,
        recipe_id: &str,
        name: &str,
        color: CardColor,
        pwr: i32,
        hp: i32,
        note: &str,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        let key = CoreFaceKey {
            card_id: recipe_id.to_string(),
            graft_id: None,
            graft_golden: false,
            pwr,
            hp,
            golden: false,
            fusion_crest: None,
            is_token: true,
            token_note: if note.is_empty() {
                None
            } else {
                Some(note.to_string())
            },
        };
        if let Some(h) = self.face_cache.get(&key) {
            return h.clone();
        }
        let handle = art.spawn_core_token_face(images, recipe_id, name, color, pwr, hp, note);
        self.face_cache.insert(key, handle.clone());
        handle
    }

    fn face_for_snapshot(
        &mut self,
        snap: &CombatUnitSnapshot,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        let key = CoreFaceKey {
            card_id: snap.card_id.clone(),
            graft_id: snap.graft_card_id.clone(),
            graft_golden: false,
            pwr: snap.pwr,
            hp: snap.hp.max(0),
            golden: snap.golden,
            fusion_crest: None,
            is_token: snap.is_token,
            token_note: snap.token_note.clone(),
        };
        if let Some(h) = self.face_cache.get(&key) {
            return h.clone();
        }
        let handle = if snap.is_token {
            art.spawn_core_token_face(
                images,
                &snap.card_id,
                &snap.name,
                snap.primary,
                snap.pwr,
                snap.hp.max(0),
                snap.token_note.as_deref().unwrap_or(""),
            )
        } else if let Some(host) = self.run.catalog.card(&snap.card_id) {
            let graft = snap
                .graft_card_id
                .as_deref()
                .and_then(|gid| self.run.catalog.card(gid).map(|d| (d, false)));
            art.spawn_core_card_face(
                images,
                host,
                graft,
                snap.pwr,
                snap.hp.max(0),
                snap.golden,
                None,
            )
        } else {
            art.spawn_core_token_face(
                images,
                "wolf",
                &snap.name,
                snap.primary,
                snap.pwr,
                snap.hp.max(0),
                "",
            )
        };
        self.face_cache.insert(key, handle.clone());
        handle
    }

    fn face_for_combat_spec(
        &mut self,
        spec: &crate::core_combat::CombatUnitSpec,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        let snap = CombatUnitSnapshot {
            uid: 0,
            source_id: spec.source_id,
            card_id: spec.card_id.clone(),
            name: spec.name.clone(),
            graft_card_id: spec.graft_card_id.clone(),
            graft_name: spec.graft_name.clone(),
            primary: spec.primary,
            secondary: spec.secondary,
            golden: spec.golden,
            pwr: spec.pwr,
            hp: spec.hp,
            max_hp: spec.hp,
            auras: spec.auras,
            is_token: spec.is_token,
            token_note: None,
        };
        self.face_for_snapshot(&snap, art, images)
    }

    /// Collects related 3D cards (summoned Tokens, Resonant True Fusion preview) and concise Aura
    /// glossary items for any card id (+ optional graft id).
    fn build_related_and_glossary(
        &mut self,
        card_id: &str,
        graft_id: Option<&str>,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) -> (Vec<RelatedInspectSpec>, Vec<(String, String, Color)>) {
        let mut related = Vec::new();
        let mut glossary = Vec::new();

        // 1. If grafted with a resonant partner, show the real 3D True Fusion result card first!
        if let Some(gid) = graft_id
            && let Some(fusion) = self.run.catalog.fusion_for_pair(card_id, gid).cloned()
        {
            let tex = self.face_for_catalog_id(&fusion.id, art, images);
            related.push(RelatedInspectSpec {
                label: format!("★ True Fusion: {} (1 battle)", fusion.name),
                tex,
                is_dual: true,
                is_golden: false,
            });
        }

        // 2. Check summoned Tokens across Host + Graft
        let mut seen_tokens: Vec<&'static str> = Vec::new();
        let mut seen_auras: Vec<&'static str> = Vec::new();
        let ids: Vec<String> = [Some(card_id), graft_id]
            .into_iter()
            .flatten()
            .map(str::to_string)
            .collect();

        for cid in &ids {
            match cid.as_str() {
                "beastmaster" | "pack_leader" if !seen_tokens.contains(&"wolf") => {
                    seen_tokens.push("wolf");
                    let (pwr, hp, note) = if cid == "pack_leader" {
                        (5, 2, "Strikes twice.")
                    } else {
                        (4, 2, "")
                    };
                    let tex = self.face_for_token(
                        "wolf",
                        "Wolf",
                        CardColor::Emerald,
                        pwr,
                        hp,
                        note,
                        art,
                        images,
                    );
                    related.push(RelatedInspectSpec {
                        label: format!("Summoned Token · Wolf {pwr}/{hp}"),
                        tex,
                        is_dual: false,
                        is_golden: false,
                    });
                }
                "dragon_egg" | "plague_drake" if !seen_tokens.contains(&"dragon") => {
                    seen_tokens.push("dragon");
                    let (pwr, hp, note) = if cid == "plague_drake" {
                        (6, 4, "On entry: Deal 3 damage to all enemies.")
                    } else {
                        (5, 5, "")
                    };
                    let tex = self.face_for_token(
                        "dragon",
                        "Dragon",
                        CardColor::Emerald,
                        pwr,
                        hp,
                        note,
                        art,
                        images,
                    );
                    related.push(RelatedInspectSpec {
                        label: format!("Summoned Token · Dragon {pwr}/{hp}"),
                        tex,
                        is_dual: false,
                        is_golden: false,
                    });
                }
                "necromancer" | "lich" if !seen_tokens.contains(&"skeleton") => {
                    seen_tokens.push("skeleton");
                    let (pwr, hp, note) = if cid == "lich" {
                        (2, 2, "Inherits the slain enemy's ideas.")
                    } else {
                        (4, 1, "")
                    };
                    let tex = self.face_for_token(
                        "skeleton",
                        "Skeleton",
                        CardColor::Violet,
                        pwr,
                        hp,
                        note,
                        art,
                        images,
                    );
                    related.push(RelatedInspectSpec {
                        label: format!("Summoned Token · Skeleton {pwr}/{hp}"),
                        tex,
                        is_dual: false,
                        is_golden: false,
                    });
                }
                _ => {}
            }

            if let Some(def) = self.run.catalog.card(cid) {
                let text = def.idea_text.to_uppercase();
                if text.contains("SHIELD") && !seen_auras.contains(&"shield") {
                    seen_auras.push("shield");
                    glossary.push((
                        "◈ SHIELD".into(),
                        "Blocks the next incoming strike (max 2 charges)".into(),
                        color_accent(CardColor::Solar),
                    ));
                }
                if text.contains("THORNS") && !seen_auras.contains(&"thorns") {
                    seen_auras.push("thorns");
                    glossary.push((
                        "◈ THORNS".into(),
                        "Deals 2 dmg back on any unblocked hit taken (max 3)".into(),
                        color_accent(CardColor::Emerald),
                    ));
                }
                if text.contains("HEX") && !seen_auras.contains(&"hex") {
                    seen_auras.push("hex");
                    glossary.push((
                        "◈ HEX".into(),
                        "Next strike deals −2 damage, min 0 (max 3)".into(),
                        color_accent(CardColor::Cobalt),
                    ));
                }
                if text.contains("ARMOR") && !seen_auras.contains(&"armor") {
                    seen_auras.push("armor");
                    glossary.push((
                        "✦ ARMOR".into(),
                        "Team takes 1 less dmg from Front Clash strikes (min 1)".into(),
                        color_accent(CardColor::Solar),
                    ));
                }
                if text.contains("VENGEANCE") && !seen_auras.contains(&"vengeance") {
                    seen_auras.push("vengeance");
                    glossary.push((
                        "✦ VENGEANCE".into(),
                        "Whenever an ally dies, all allies gain +1 PWR".into(),
                        color_accent(CardColor::Violet),
                    ));
                }
            }
        }

        related.truncate(2);
        (related, glossary)
    }

    fn open_inspect_for_zone(
        &mut self,
        zone: CardZone,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) {
        let mut resume_combat = false;
        if let Some(pb) = self.playback.as_mut()
            && !pb.paused
            && !pb.finished
        {
            pb.paused = true;
            resume_combat = true;
        }

        match zone {
            CardZone::Shop(slot) => {
                let Some(card_id) = self
                    .run
                    .shop
                    .get(slot)
                    .and_then(|o| o.as_ref().map(|s| s.card_id.clone()))
                else {
                    return;
                };
                let name = fusion_display_name(&self.run.catalog, &card_id);
                let main_tex = self.face_for_catalog_id(&card_id, art, images);
                let (related, aura_glossary) =
                    self.build_related_and_glossary(&card_id, None, art, images);
                self.inspect = Some(InspectState {
                    title: name,
                    subtitle: format!("Shop Offer · {CORE_BUY_COST}g to Buy"),
                    main_tex,
                    is_dual: false,
                    is_golden: false,
                    board_slot_if_grafted: None,
                    related,
                    aura_glossary,
                    resume_combat_on_close: resume_combat,
                });
            }
            CardZone::Board(idx) => {
                let Some(unit) = self.run.board.get(idx).cloned() else {
                    return;
                };
                let crest = self.run.fusion_crest(idx);
                let main_tex = self.face_for_run_unit(&unit, &crest, art, images);
                let host_name = fusion_display_name(&self.run.catalog, &unit.card_id);
                let graft_id = unit.graft.as_ref().map(|g| g.card_id.clone());
                let subtitle = if let Some(ref gid) = graft_id {
                    let gname = fusion_display_name(&self.run.catalog, gid);
                    format!(
                        "Slot {} · Grafted ({host_name} ◆ {gname}) · Future shop buffs go to {host_name}",
                        idx + 1
                    )
                } else {
                    format!("Board Slot {} · Right-click or Esc to close", idx + 1)
                };
                let (related, aura_glossary) = self.build_related_and_glossary(
                    &unit.card_id,
                    graft_id.as_deref(),
                    art,
                    images,
                );
                self.inspect = Some(InspectState {
                    title: host_name,
                    subtitle,
                    main_tex,
                    is_dual: unit.is_grafted() || unit.is_true_fusion,
                    is_golden: unit.golden,
                    board_slot_if_grafted: unit.is_grafted().then_some(idx),
                    related,
                    aura_glossary,
                    resume_combat_on_close: resume_combat,
                });
            }
            CardZone::Hand(idx) => {
                let Some(unit) = self.run.hand.get(idx).cloned() else {
                    return;
                };
                let main_tex = self.face_for_run_unit(&unit, &FusionCrest::None, art, images);
                let name = fusion_display_name(&self.run.catalog, &unit.card_id);
                let graft_id = unit.graft.as_ref().map(|g| g.card_id.clone());
                let (related, aura_glossary) = self.build_related_and_glossary(
                    &unit.card_id,
                    graft_id.as_deref(),
                    art,
                    images,
                );
                self.inspect = Some(InspectState {
                    title: name,
                    subtitle: "In Hand · Drag to Board to Deploy or into Upper Pocket to Graft".into(),
                    main_tex,
                    is_dual: unit.is_grafted() || unit.is_true_fusion,
                    is_golden: unit.golden,
                    board_slot_if_grafted: None,
                    related,
                    aura_glossary,
                    resume_combat_on_close: resume_combat,
                });
            }
            CardZone::CombatYou(idx) | CardZone::CombatEnemy(idx) => {
                let snap_opt = self.playback.as_ref().and_then(|pb| match zone {
                    CardZone::CombatYou(_) => pb.you.get(idx).cloned(),
                    CardZone::CombatEnemy(_) => pb.enemy.get(idx).cloned(),
                    _ => None,
                });
                let Some(snap) = snap_opt else {
                    return;
                };
                let main_tex = self.face_for_snapshot(&snap, art, images);
                let side_lbl = if matches!(zone, CardZone::CombatYou(_)) {
                    "Your Combat Unit"
                } else {
                    "Enemy Combat Unit"
                };
                let (related, aura_glossary) = if snap.is_token {
                    (Vec::new(), Vec::new())
                } else {
                    self.build_related_and_glossary(
                        &snap.card_id,
                        snap.graft_card_id.as_deref(),
                        art,
                        images,
                    )
                };
                self.inspect = Some(InspectState {
                    title: snap.name.clone(),
                    subtitle: format!(
                        "{side_lbl} · Slot {} · {}/{} (Combat Paused)",
                        idx + 1,
                        snap.pwr,
                        snap.hp
                    ),
                    main_tex,
                    is_dual: snap.secondary.is_some(),
                    is_golden: snap.golden,
                    board_slot_if_grafted: None,
                    related,
                    aura_glossary,
                    resume_combat_on_close: resume_combat,
                });
            }
        }
        self.inspect_dirty = true;
        self.ui_dirty = true;
    }

    fn open_inspect_for_champion_slot(
        &mut self,
        idx: usize,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) {
        let Some(spec) = self.run.todays_champion().units.get(idx).cloned() else {
            return;
        };
        let main_tex = self.face_for_combat_spec(&spec, art, images);
        let (related, aura_glossary) = self.build_related_and_glossary(
            &spec.card_id,
            spec.graft_card_id.as_deref(),
            art,
            images,
        );
        self.inspect = Some(InspectState {
            title: spec.name.clone(),
            subtitle: format!("Today's Champion · Slot {}", idx + 1),
            main_tex,
            is_dual: spec.secondary.is_some(),
            is_golden: spec.golden,
            board_slot_if_grafted: None,
            related,
            aura_glossary,
            resume_combat_on_close: false,
        });
        self.inspect_dirty = true;
        self.ui_dirty = true;
    }

    fn open_inspect_for_discover_option(
        &mut self,
        idx: usize,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
    ) {
        let Some(cid) = self
            .run
            .pending_discovers
            .front()
            .and_then(|d| d.options.get(idx).cloned())
        else {
            return;
        };
        let name = fusion_display_name(&self.run.catalog, &cid);
        let main_tex = self.face_for_catalog_id(&cid, art, images);
        let (related, aura_glossary) = self.build_related_and_glossary(&cid, None, art, images);
        self.inspect = Some(InspectState {
            title: name,
            subtitle: "Discover Option · Esc or Right-click to return".into(),
            main_tex,
            is_dual: false,
            is_golden: false,
            board_slot_if_grafted: None,
            related,
            aura_glossary,
            resume_combat_on_close: false,
        });
        self.inspect_dirty = true;
        self.ui_dirty = true;
    }

    fn prep_team_auras(&self) -> Vec<TeamAuraKind> {
        let mut out = Vec::new();
        for u in &self.run.board {
            for ab in u.combat_abilities(&self.run.catalog) {
                match ab {
                    CoreAbility::TeamArmor { .. } => {
                        if !out.contains(&TeamAuraKind::Armor) {
                            out.push(TeamAuraKind::Armor);
                        }
                    }
                    CoreAbility::TeamVengeance { .. } => {
                        if !out.contains(&TeamAuraKind::Vengeance) {
                            out.push(TeamAuraKind::Vengeance);
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Startup: 3D Walnut Tabletop, Camera, Recessed Prep Sockets, 3D Inspect Scrim
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn setup_core_tabletop(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    walk_cfg: Option<Res<CoreWalkConfig>>,
) {
    let fonts = CardFonts {
        serif_regular: asset_server.load("fonts/PTSerif-Regular.ttf"),
        serif_bold: asset_server.load("fonts/PTSerif-Bold.ttf"),
        symbols: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    commands.insert_resource(fonts);

    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: layout::fit_fov(Vec2::new(1600.0, 900.0)),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
        CoreCamera,
    ));

    // Full-table dark walnut desk with warm overhead lamp
    let desk_px_per_unit = PX_PER_UNIT * CAM_Z / (CAM_Z - DESK_Z);
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(40.0, 26.0))),
        MeshMaterial3d(desk_mats.add(DeskMaterial {
            params: Vec4::new(desk_px_per_unit, PREP_MIDLINE_Y, 0.0, 0.0),
        })),
        Transform::from_xyz(0.0, 0.0, DESK_Z),
        CoreDeskMesh,
    ));

    // 3D Inspect scrim sitting strictly BEHIND zoomed cards (INSPECT_Z) and IN FRONT OF table cards
    let scrim_mat = std_mats.add(StandardMaterial {
        base_color: Color::srgba(0.015, 0.012, 0.010, 0.93),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(40.0, 26.0))),
        MeshMaterial3d(scrim_mat),
        Transform::from_xyz(0.0, 0.0, INSPECT_Z - 0.55),
        Visibility::Hidden,
        InspectScrimMesh,
    ));

    // 5 enlarged recessed Prep sockets (`Slot 1 = CLASH .. Slot 5`)
    let socket_px = Vec2::new(layout::LANE_W + 26.0, layout::LANE_H + 26.0);
    let socket_depth = (CAM_Z - SOCKET_Z) / CAM_Z;
    let socket_mesh = meshes.add(Rectangle::new(
        socket_px.x / PX_PER_UNIT * socket_depth,
        socket_px.y / PX_PER_UNIT * socket_depth,
    ));

    for (idx, &lx) in PREP_XS.iter().enumerate() {
        let highlight = if idx == 0 { 0.45 } else { 0.0 };
        let mat = socket_mats.add(SocketMaterial {
            params: Vec4::new(socket_px.x, socket_px.y, highlight, 0.0),
        });
        let pos = to_world_at(Vec2::new(lx, YOU_PREP_Y), SOCKET_Z);
        commands.spawn((
            Mesh3d(socket_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z).with_scale(Vec3::splat(PREP_SCALE)),
            CorePrepSocket(idx),
        ));
    }

    commands.insert_resource(CoreMeshes {
        card: meshes.add(Rectangle::new(CARD_W, CARD_H)),
        shadow: meshes.add(Rectangle::new(CARD_W * 1.28, CARD_H * 1.22)),
    });

    let seed = walk_cfg.as_ref().map(|c| c.seed).unwrap_or(0xC0AE_0044);
    commands.insert_resource(CoreSession::new(seed));

    if let Some(cfg) = walk_cfg {
        commands.insert_resource(CoreWalkRunner::new(cfg.output_dir.clone()));
    }

    // Root 1920×1080 UI container
    commands
        .spawn((
            CoreHudRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(DESIGN_W),
                height: Val::Px(DESIGN_H),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                CoreDynamicUiRoot,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(DESIGN_W),
                    height: Val::Px(DESIGN_H),
                    ..default()
                },
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn fit_core_stage(
    windows: Query<&Window>,
    session: Res<CoreSession>,
    time: Res<Time>,
    mut cameras: Query<(&mut Projection, &mut Transform), With<CoreCamera>>,
    mut ui_scale: ResMut<UiScale>,
    mut hud_root: Query<&mut Node, With<CoreHudRoot>>,
    desk_q: Query<&MeshMaterial3d<DeskMaterial>, With<CoreDeskMesh>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let win = Vec2::new(window.width(), window.height());
    let scale = layout::fit_scale(win);
    if (ui_scale.0 - scale).abs() > 1e-4 {
        ui_scale.0 = scale;
    }
    // Micro camera shake during heavy Clash impacts!
    let shake = session
        .playback
        .as_ref()
        .map(|pb| pb.camera_shake)
        .unwrap_or(0.0);
    let (sx, sy) = if shake > 0.05 {
        let t = time.elapsed_secs() * 58.0;
        let amp = shake / PX_PER_UNIT;
        (t.sin() * amp * 0.7, (t * 1.37).cos() * amp)
    } else {
        (0.0, 0.0)
    };
    if let Ok((mut proj, mut cam_tf)) = cameras.single_mut() {
        if let Projection::Perspective(ref mut persp) = *proj {
            let fov = layout::fit_fov(win);
            if (persp.fov - fov).abs() > 1e-4 {
                persp.fov = fov;
            }
        }
        cam_tf.translation = Vec3::new(sx, sy, CAM_Z);
    }

    // Keep walnut desk midline synchronized with Prep vs Combat seam!
    let want_mid = if session.stage == CoreStage::Combat {
        COMBAT_MIDLINE_Y
    } else {
        PREP_MIDLINE_Y
    };
    if let Ok(mat_h) = desk_q.single()
        && let Some(mat) = desk_mats.get_mut(&mat_h.0)
        && (mat.params.y - want_mid).abs() > 0.5
    {
        mat.params.y = want_mid;
    }

    // Center the 1920×1080 UI stage identically to the 3D camera letterbox (e.g. 16:10 Retina MacBooks)
    if let Ok(mut node) = hud_root.single_mut() {
        let left = Val::Px((win.x / scale - DESIGN_W) * 0.5);
        let top = Val::Px((win.y / scale - DESIGN_H) * 0.5);
        if node.left != left || node.top != top {
            node.left = left;
            node.top = top;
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
// Input Handling: Rock-Steady Picking, Reorder vs Upper Graft Pocket, Zoom
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn handle_core_buttons(
    mut session: ResMut<CoreSession>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    q: Query<(&Interaction, &CoreActionButton), Changed<Interaction>>,
) {
    for (interaction, action) in &q {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action.0 {
            CoreButton::ToggleChampionOverlay => {
                session.champion_overlay_open = !session.champion_overlay_open;
                session.chronicle_overlay_open = false;
                session.ui_dirty = true;
            }
            CoreButton::ToggleChronicleOverlay => {
                session.chronicle_overlay_open = !session.chronicle_overlay_open;
                session.chronicle_scroll = 0;
                session.champion_overlay_open = false;
                let open = session.chronicle_overlay_open;
                if let Some(pb) = session.playback.as_mut()
                    && !pb.finished
                {
                    pb.paused = open;
                }
                session.ui_dirty = true;
            }
            CoreButton::ChronicleScrollUp => {
                let entries = session.active_chronicle_entries();
                let max_scroll = max_chronicle_scroll(entries, 736.0, 118, 24.0, 9.0);
                session.chronicle_scroll = session.chronicle_scroll.saturating_add(6).min(max_scroll);
                session.ui_dirty = true;
            }
            CoreButton::ChronicleScrollDown => {
                session.chronicle_scroll = session.chronicle_scroll.saturating_sub(6);
                session.ui_dirty = true;
            }
            CoreButton::CloseInspect => session.close_inspect(),
            CoreButton::InspectChampionCard(idx) => {
                session.open_inspect_for_champion_slot(idx, &art, &mut images);
            }
            CoreButton::InspectDiscoverCard(idx) => {
                session.open_inspect_for_discover_option(idx, &art, &mut images);
            }
            CoreButton::NewRun => {
                let next_seed = session.run.seed.wrapping_add(0x9E37_79B9);
                *session = CoreSession::new(next_seed);
            }
            CoreButton::Reroll => match session.run.reroll() {
                Ok(()) => session.mark_dirty(),
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::FreezeAll => match session.run.toggle_freeze_all() {
                Ok(frozen) => {
                    session.set_toast(if frozen {
                        "Shop frozen (0g)"
                    } else {
                        "Shop unfrozen"
                    });
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::Fight => session.start_combat(),
            CoreButton::BuyShop(slot) => match session.run.buy(slot) {
                Ok(_) => {
                    session.set_toast("Bought unit into Hand (−3g)");
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::ToggleFreezeSlot(slot) => match session.run.toggle_freeze(slot) {
                Ok(_) => session.mark_dirty(),
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::MoveBoardLeft(idx) => {
                if idx > 0 && session.run.move_board_unit(idx, idx - 1).is_ok() {
                    session.selected = Some(Selection::Board(idx - 1));
                    session.mark_dirty();
                }
            }
            CoreButton::MoveBoardRight(idx) => {
                if idx + 1 < session.run.board.len()
                    && session.run.move_board_unit(idx, idx + 1).is_ok()
                {
                    session.selected = Some(Selection::Board(idx + 1));
                    session.mark_dirty();
                }
            }
            CoreButton::ReturnBoardToHand(idx) => match session.run.return_to_hand(idx) {
                Ok(_) => {
                    session.selected = None;
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::SwapGraftHost(idx) => {
                session.trigger_host_swap(idx, &art, &mut images);
            }
            CoreButton::UngraftBoard(idx) => {
                if session.run.hand.len() >= CORE_HAND_SLOTS {
                    session.set_toast("Hand is 8/8 full — free 1 Hand slot to Ungraft (0g)");
                } else {
                    match session.run.ungraft_board(idx) {
                        Ok(_) => {
                            session.set_toast("Ungrafted cleanly (0g) — partner returned to Hand");
                            session.close_inspect();
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
            }
            CoreButton::EvolveFusion(idx) => {
                session.trigger_true_fusion(idx, &art, &mut images);
            }
            CoreButton::SellBoard(idx) => match session.run.sell_board(idx) {
                Ok(val) => {
                    session.selected = None;
                    session.set_toast(format!("Sold unit (+{val}g)"));
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::SellHand(idx) => match session.run.sell_hand(idx) {
                Ok(val) => {
                    session.selected = None;
                    session.set_toast(format!("Sold hand unit (+{val}g)"));
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::PickDiscover(opt) => match session.run.pick_discover(opt) {
                Ok(_) => {
                    session.set_toast("Discover unit added!");
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::ToggleCombatPause => {
                if let Some(pb) = session.playback.as_mut()
                    && !pb.finished
                {
                    pb.paused = !pb.paused;
                    session.ui_dirty = true;
                }
            }
            CoreButton::StepCombatBeat => {
                if let Some(pb) = session.playback.as_mut()
                    && !pb.finished
                {
                    pb.paused = true;
                    pb.step_one_beat();
                    session.mark_dirty();
                }
            }
            CoreButton::ToggleCombatSpeed => {
                session.speed_2x = !session.speed_2x;
                let fast = session.speed_2x;
                if let Some(pb) = session.playback.as_mut() {
                    pb.speed_2x = fast;
                }
                session.ui_dirty = true;
            }
            CoreButton::SkipCombat => {
                if let Some(pb) = session.playback.as_mut() {
                    pb.skip_to_end();
                }
                session.mark_dirty();
            }
            CoreButton::ContinueAfterCombat => session.finish_combat(),
        }
    }
}

/// Rock-steady hover picking across Prep (Shop, Board, Hand with column-locked stability) AND
/// Combat (so hovering or right-clicking any Combat unit opens 3D Inspect!).
fn find_hovered_zone(session: &CoreSession, cursor: Vec2) -> Option<CardZone> {
    if session.champion_overlay_open
        || session.chronicle_overlay_open
        || session.inspect.is_some()
        || !session.run.pending_discovers.is_empty()
    {
        return None;
    }

    if session.stage == CoreStage::Combat {
        let pb = session.playback.as_ref()?;
        let max_len = pb.you.len().max(pb.enemy.len());
        for i in 0..pb.you.len() {
            let (x, sc) = combat_slot_layout(max_len, i);
            if hit_test_card(cursor, Vec2::new(x, YOU_COMBAT_Y), sc) {
                return Some(CardZone::CombatYou(i));
            }
        }
        for i in 0..pb.enemy.len() {
            let (x, sc) = combat_slot_layout(max_len, i);
            if hit_test_card(cursor, Vec2::new(x, ENEMY_COMBAT_Y), sc) {
                return Some(CardZone::CombatEnemy(i));
            }
        }
        return None;
    }

    if session.stage != CoreStage::Prep {
        return None;
    }

    // 1. Hand zone with rock-steady column picking (prevents hover jitter when card pops upward!)
    let h_len = session.run.hand.len();
    if h_len > 0 {
        // Keep currently hovered hand card rock-steady inside its popped-up bounds OR rest column
        if let Some(CardZone::Hand(cur_h)) = session.hovered
            && cur_h < h_len
        {
            let (rest_pos, _, _) = hand_slot_layout(h_len, cur_h);
            let popped_center = Vec2::new(rest_pos.x, HAND_HOVER_Y);
            let pitch = if h_len > 1 {
                (layout_metrics::HAND_SPAN / (h_len as f32 - 1.0)).min(layout_metrics::HAND_MAX_PITCH)
            } else {
                layout_metrics::HAND_MAX_PITCH
            };
            let half_wedge = (pitch * 0.5).max(card_half_w(HAND_SCALE) * 0.65);
            let in_col = (cursor.x - rest_pos.x).abs() <= half_wedge && cursor.y >= 640.0;
            if in_col || hit_test_card(cursor, popped_center, HAND_HOVER_SCALE) {
                return Some(CardZone::Hand(cur_h));
            }
        }
        if cursor.y >= 845.0 {
            let mut best: Option<(usize, f32)> = None;
            let hw = card_half_w(HAND_SCALE);
            for i in 0..h_len {
                let (rest_pos, _, _) = hand_slot_layout(h_len, i);
                let dx = (cursor.x - rest_pos.x).abs();
                if dx <= hw && best.is_none_or(|(_, bd)| dx < bd) {
                    best = Some((i, dx));
                }
            }
            if let Some((idx, _)) = best {
                return Some(CardZone::Hand(idx));
            }
        }
    }

    // 2. Prep Board
    for i in 0..session.run.board.len() {
        let center = Vec2::new(PREP_XS[i.min(4)], YOU_PREP_Y);
        if hit_test_card(cursor, center, PREP_SCALE) {
            return Some(CardZone::Board(i));
        }
    }

    // 3. Prep Shop
    let s_len = session.run.shop.len();
    for i in 0..s_len {
        if session.run.shop[i].is_none() {
            continue;
        }
        let (x, sc) = shop_slot_layout(s_len, i);
        if hit_test_card(cursor, Vec2::new(x, SHOP_ROW_Y), sc) {
            return Some(CardZone::Shop(i));
        }
    }

    None
}

/// Evaluates the live spatial drag intent:
/// - **Sell Zone** on right flank → `SellZone`
/// - **Dedicated Upper Graft Pocket** (`y ≈ 430..505`) above an occupied board card (unless Shift
///   is held) → `Graft { host }` (or `GraftInvalid { host }` if either side is already grafted)
/// - **Horizontal Board Band** (`y ≈ 504..824`):
///   - `Board → Board` → ALWAYS `BoardReorder { to }` (ZERO accidental grafts!)
///   - `Hand → Board`: if board has room → `HandDeploy { at }`; if board is full (`5/5`) and over a
///     card → `HandSwapBoard { board_idx }`!
/// - **Hand Band** (`y >= 835`):
///   - `Board → Hand` → `ReturnToHand`
///   - `Hand → Hand` → `HandReorder { to }`
fn compute_drag_intent(
    session: &CoreSession,
    from: Selection,
    cursor: Vec2,
    force_reorder: bool,
) -> Option<DragIntent> {
    if in_sell_zone(cursor) {
        return Some(DragIntent::SellZone);
    }

    let src_grafted = match from {
        Selection::Board(s) => session.run.board.get(s).is_some_and(CoreUnit::is_grafted),
        Selection::Hand(h) => session.run.hand.get(h).is_some_and(CoreUnit::is_grafted),
    };

    // 1. Check Dedicated Upper Graft Pockets FIRST (strictly above horizontal reorder band!)
    if !force_reorder {
        for i in 0..session.run.board.len() {
            if from == Selection::Board(i) {
                continue;
            }
            if point_in_rect(cursor, graft_pocket_rect(i)) {
                let host = &session.run.board[i];
                if host.is_grafted() || src_grafted {
                    return Some(DragIntent::GraftInvalid { host: i });
                }
                return Some(DragIntent::Graft { host: i });
            }
        }
    }

    // 2. Horizontal Board Band -> intuitive Reorder / Deploy / Full-board Swap!
    if (BOARD_REORDER_Y_MIN..=BOARD_REORDER_Y_MAX).contains(&cursor.y)
        && cursor.x >= PREP_XS[0] - PREP_CARD_W * 0.65
        && cursor.x <= PREP_XS[4] + PREP_CARD_W * 0.65
    {
        match from {
            Selection::Board(src_idx) => {
                let count = session.run.board.len();
                if count > 1 {
                    let target_idx = board_insertion_slot(cursor.x, count - 1).min(count - 1);
                    if target_idx != src_idx {
                        return Some(DragIntent::BoardReorder { to: target_idx });
                    }
                }
                return None;
            }
            Selection::Hand(_) => {
                let count = session.run.board.len();
                if count < CORE_BOARD_SLOTS {
                    let at = board_insertion_slot(cursor.x, count).min(count);
                    return Some(DragIntent::HandDeploy { at });
                }
                // Board is full (5/5): hovering over a board card body swaps Hand <-> Board atomically!
                for i in 0..count {
                    let center = Vec2::new(PREP_XS[i.min(4)], YOU_PREP_Y);
                    if (cursor.x - center.x).abs() <= PREP_CARD_W * 0.55 {
                        return Some(DragIntent::HandSwapBoard { board_idx: i });
                    }
                }
                return None;
            }
        }
    }

    // 3. Lower Hand Band -> Return to Hand or Reorder Hand
    if cursor.y >= 835.0 {
        match from {
            Selection::Board(_) => return Some(DragIntent::ReturnToHand),
            Selection::Hand(src_idx) => {
                let h_len = session.run.hand.len();
                if h_len > 1 {
                    let pitch = (layout_metrics::HAND_SPAN / (h_len as f32 - 1.0))
                        .min(layout_metrics::HAND_MAX_PITCH);
                    let start_x = HAND_CENTER_X - (h_len as f32 - 1.0) * 0.5 * pitch;
                    let target = ((cursor.x - start_x) / pitch).round() as isize;
                    let to = target.clamp(0, (h_len - 1) as isize) as usize;
                    if to != src_idx {
                        return Some(DragIntent::HandReorder { to });
                    }
                }
            }
        }
    }

    None
}

#[allow(clippy::too_many_arguments)]
fn handle_core_input(
    mut session: ResMut<CoreSession>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    walk_runner: Option<Res<CoreWalkRunner>>,
    windows: Query<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    keys: Res<ButtonInput<KeyCode>>,
    live_cards: Query<&CoreCardMesh>,
    time: Res<Time>,
) {
    if let Some((_, ttl)) = session.toast.as_mut() {
        *ttl -= time.delta_secs();
        if *ttl <= 0.0 {
            session.toast = None;
            session.ui_dirty = true;
        }
    }

    // Smooth Champion slide-down drawer interpolation
    let target_slide = if session.champion_overlay_open { 1.0 } else { 0.0 };
    if walk_runner.is_some() {
        session.champ_slide = target_slide;
    } else if (session.champ_slide - target_slide).abs() > 0.005 {
        let rate = 1.0 - (-16.0 * time.delta_secs()).exp();
        session.champ_slide += (target_slide - session.champ_slide) * rate;
        if (session.champ_slide - target_slide).abs() <= 0.01 {
            session.champ_slide = target_slide;
        }
        session.ui_dirty = true;
    }

    if walk_runner.is_some() {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    if let Some(pos) = cursor_to_design(window) {
        session.cursor_design = pos;
    }
    let cursor = session.cursor_design;

    // 1. Escape / Right-click closes Inspect or Chronicle or Champion overlay first
    if session.inspect.is_some() {
        if keys.just_pressed(KeyCode::Escape)
            || keys.just_pressed(KeyCode::KeyI)
            || keys.just_pressed(KeyCode::KeyZ)
            || mouse.just_pressed(MouseButton::Right)
        {
            session.close_inspect();
            return;
        }
        if keys.just_pressed(KeyCode::KeyS)
            && let Some(idx) = session.inspect.as_ref().and_then(|i| i.board_slot_if_grafted)
        {
            session.trigger_host_swap(idx, &art, &mut images);
            return;
        }
        // Left-click on empty scrim far from card closes inspect (buttons are handled by handle_core_buttons)
        if mouse.just_pressed(MouseButton::Left) && cursor.y < 860.0 && (cursor.x < 340.0 || cursor.x > 1640.0) {
            session.close_inspect();
        }
        return;
    }

    if keys.just_pressed(KeyCode::Escape) {
        if session.chronicle_overlay_open {
            session.chronicle_overlay_open = false;
            if let Some(pb) = session.playback.as_mut()
                && !pb.finished
            {
                pb.paused = false;
            }
            session.ui_dirty = true;
            return;
        }
        if session.champion_overlay_open {
            session.champion_overlay_open = false;
            session.ui_dirty = true;
            return;
        }
        if session.selected.is_some() {
            session.selected = None;
            session.ui_dirty = true;
            return;
        }
    }

    // 2. Global hotkeys
    if keys.just_pressed(KeyCode::Tab) {
        session.champion_overlay_open = !session.champion_overlay_open;
        session.chronicle_overlay_open = false;
        session.ui_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyL)
        && (session.stage == CoreStage::Combat || session.last_chronicle.is_some())
    {
        session.chronicle_overlay_open = !session.chronicle_overlay_open;
        session.chronicle_scroll = 0;
        session.champion_overlay_open = false;
        let open = session.chronicle_overlay_open;
        if let Some(pb) = session.playback.as_mut()
            && !pb.finished
        {
            pb.paused = open;
        }
        session.ui_dirty = true;
    }
    if session.chronicle_overlay_open {
        let mut delta = 0.0f32;
        for ev in wheel.read() {
            delta += ev.y;
        }
        if delta.abs() > 0.01 {
            let max_scroll =
                max_chronicle_scroll(session.active_chronicle_entries(), 736.0, 118, 24.0, 9.0);
            if delta > 0.0 {
                session.chronicle_scroll =
                    session.chronicle_scroll.saturating_add(3).min(max_scroll);
            } else {
                session.chronicle_scroll = session.chronicle_scroll.saturating_sub(3);
            }
            session.ui_dirty = true;
        }
    } else {
        wheel.clear();
    }
    if keys.just_pressed(KeyCode::KeyR) {
        let next_seed = session.run.seed.wrapping_add(0x9E37_79B9);
        *session = CoreSession::new(next_seed);
        return;
    }

    // Combat keyboard shortcuts: Space = Pause/Resume, 1/2 = Speed, Enter = Skip/Continue
    if session.stage == CoreStage::Combat {
        if keys.just_pressed(KeyCode::Space)
            && let Some(pb) = session.playback.as_mut()
        {
            if pb.finished {
                session.finish_combat();
            } else {
                pb.paused = !pb.paused;
                session.ui_dirty = true;
            }
            return;
        }
        if keys.just_pressed(KeyCode::Digit1) {
            session.speed_2x = false;
            if let Some(pb) = session.playback.as_mut() {
                pb.speed_2x = false;
            }
            session.ui_dirty = true;
        }
        if keys.just_pressed(KeyCode::Digit2) {
            session.speed_2x = true;
            if let Some(pb) = session.playback.as_mut() {
                pb.speed_2x = true;
            }
            session.ui_dirty = true;
        }
        if keys.just_pressed(KeyCode::Enter) {
            if let Some(pb) = session.playback.as_mut() {
                if pb.finished {
                    session.finish_combat();
                } else {
                    pb.skip_to_end();
                    session.mark_dirty();
                }
            }
            return;
        }
    } else if keys.just_pressed(KeyCode::Space) && session.stage == CoreStage::Prep {
        session.start_combat();
        return;
    }

    // Update hover zone
    let prev_hover = session.hovered;
    session.hovered = find_hovered_zone(&session, cursor);

    // Inspect trigger: Right-click or I / Z on ANY hovered card (Prep or Combat!)
    // Also Left-click on any Combat card opens 3D Inspect (pausing combat)!
    if let Some(hz) = session.hovered
        && (mouse.just_pressed(MouseButton::Right)
            || keys.just_pressed(KeyCode::KeyI)
            || keys.just_pressed(KeyCode::KeyZ)
            || (session.stage == CoreStage::Combat && mouse.just_pressed(MouseButton::Left)))
    {
        session.open_inspect_for_zone(hz, &art, &mut images);
        return;
    }

    // Quick `S` hotkey to Swap Graft Host on hovered or selected grafted board card!
    if session.stage == CoreStage::Prep && keys.just_pressed(KeyCode::KeyS) {
        let target_idx = match session.hovered {
            Some(CardZone::Board(i)) => Some(i),
            _ => match session.selected {
                Some(Selection::Board(i)) => Some(i),
                _ => None,
            },
        };
        if let Some(idx) = target_idx
            && session.run.board.get(idx).is_some_and(CoreUnit::is_grafted)
        {
            session.trigger_host_swap(idx, &art, &mut images);
            return;
        }
    }

    if session.stage != CoreStage::Prep
        || session.champion_overlay_open
        || session.chronicle_overlay_open
        || !session.run.pending_discovers.is_empty()
    {
        if session.drag.is_some() || session.drag_intent.is_some() {
            session.drag = None;
            session.drag_intent = None;
            session.ui_dirty = true;
        }
        return;
    }

    let _ = prev_hover;

    // 3. Mouse Press: start drag (recording exact grab_offset!) or buy Shop card
    if mouse.just_pressed(MouseButton::Left) {
        match session.hovered {
            Some(CardZone::Shop(slot)) => match session.run.buy(slot) {
                Ok(_) => {
                    session.set_toast("Bought unit into Hand (−3g)");
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            Some(CardZone::Hand(idx)) => {
                let h_len = session.run.hand.len();
                let (rest_pos, _, _) = hand_slot_layout(h_len, idx);
                let live_center = live_cards
                    .iter()
                    .find(|c| c.zone == CardZone::Hand(idx))
                    .map(|c| c.pos)
                    .unwrap_or_else(|| Vec2::new(rest_pos.x, HAND_HOVER_Y));
                session.selected = Some(Selection::Hand(idx));
                session.drag = Some(DragState {
                    from: Selection::Hand(idx),
                    start_px: cursor,
                    grab_offset: live_center - cursor,
                    active: false,
                });
                session.ui_dirty = true;
            }
            Some(CardZone::Board(idx)) => {
                let live_center = live_cards
                    .iter()
                    .find(|c| c.zone == CardZone::Board(idx))
                    .map(|c| c.pos)
                    .unwrap_or_else(|| Vec2::new(PREP_XS[idx.min(4)], YOU_PREP_Y));
                session.selected = Some(Selection::Board(idx));
                session.drag = Some(DragState {
                    from: Selection::Board(idx),
                    start_px: cursor,
                    grab_offset: live_center - cursor,
                    active: false,
                });
                session.ui_dirty = true;
            }
            _ => {}
        }
    }

    // 4. Mouse Hold: promote drag past threshold & evaluate unambiguous spatial DragIntent
    let force_reorder =
        keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if mouse.pressed(MouseButton::Left)
        && let Some(drag) = session.drag.as_mut()
    {
        let mut newly_active = false;
        if !drag.active && cursor.distance(drag.start_px) >= DRAG_THRESHOLD_PX {
            drag.active = true;
            newly_active = true;
        }
        if drag.active {
            let from = drag.from;
            let new_intent = compute_drag_intent(&session, from, cursor, force_reorder);
            if newly_active || new_intent != session.drag_intent {
                session.drag_intent = new_intent;
                session.ui_dirty = true;
            }
        }
    }

    // 5. Mouse Release: commit click (e.g. lit Fusion Crest!) OR commit DragIntent
    if mouse.just_released(MouseButton::Left) {
        let drag_opt = session.drag.take();
        let intent_opt = session.drag_intent.take();

        if let Some(drag) = drag_opt {
            if !drag.active {
                // Completed click (not a drag!) on a Board card's lit Fusion Crest triggers True Fusion!
                if let Selection::Board(idx) = drag.from
                    && matches!(session.run.fusion_crest(idx), FusionCrest::Ready { .. })
                {
                    let card_center = Vec2::new(PREP_XS[idx.min(4)], YOU_PREP_Y);
                    let rel_y = (cursor.y - card_center.y) / card_half_h(PREP_SCALE);
                    let on_crest =
                        (0.02..=0.28).contains(&rel_y) || (0.68..=0.96).contains(&rel_y);
                    if on_crest {
                        session.trigger_true_fusion(idx, &art, &mut images);
                    }
                }
                return;
            }

            session.ui_dirty = true;
            match (drag.from, intent_opt) {
                (Selection::Hand(h_idx), Some(DragIntent::SellZone)) => {
                    match session.run.sell_hand(h_idx) {
                        Ok(val) => {
                            session.selected = None;
                            session.set_toast(format!("Sold hand unit (+{val}g)"));
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Board(b_idx), Some(DragIntent::SellZone)) => {
                    match session.run.sell_board(b_idx) {
                        Ok(val) => {
                            session.selected = None;
                            session.set_toast(format!("Sold unit (+{val}g)"));
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Board(src_idx), Some(DragIntent::BoardReorder { to })) => {
                    if session.run.move_board_unit(src_idx, to).is_ok() {
                        session.selected = Some(Selection::Board(to));
                        session.mark_dirty();
                    }
                }
                (Selection::Hand(h_idx), Some(DragIntent::HandDeploy { at })) => {
                    match session.run.deploy_from_hand(h_idx, Some(at)) {
                        Ok(b_idx) => {
                            session.selected = Some(Selection::Board(b_idx));
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Hand(h_idx), Some(DragIntent::HandSwapBoard { board_idx })) => {
                    match session.run.swap_hand_with_board(h_idx, board_idx) {
                        Ok(()) => {
                            session.selected = Some(Selection::Board(board_idx));
                            session.set_toast("⇄ Swapped Hand card onto Board");
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Hand(src_idx), Some(DragIntent::HandReorder { to })) => {
                    if session.run.move_hand_unit(src_idx, to).is_ok() {
                        session.selected = Some(Selection::Hand(to));
                        session.mark_dirty();
                    }
                }
                (Selection::Board(b_idx), Some(DragIntent::ReturnToHand)) => {
                    match session.run.return_to_hand(b_idx) {
                        Ok(h_idx) => {
                            session.selected = Some(Selection::Hand(h_idx));
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Hand(h_idx), Some(DragIntent::Graft { host })) => {
                    match session.run.graft_from_hand(h_idx, host) {
                        Ok(crest) => {
                            let msg = match crest {
                                FusionCrest::Dormant { fusion_id } => format!(
                                    "◆ Grafted (0g) · Fight 1 battle to unlock {}",
                                    fusion_display_name(&session.run.catalog, &fusion_id)
                                ),
                                _ => "◆ Grafted (0g) — Both ideas active on one body".into(),
                            };
                            session.selected = Some(Selection::Board(host));
                            session.set_toast(msg);
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Board(src_idx), Some(DragIntent::Graft { host }))
                    if src_idx != host =>
                {
                    match session.run.graft_board_to_board(src_idx, host) {
                        Ok((new_host, crest)) => {
                            let msg = match crest {
                                FusionCrest::Dormant { fusion_id } => format!(
                                    "◆ Grafted (0g) · Fight 1 battle to unlock {}",
                                    fusion_display_name(&session.run.catalog, &fusion_id)
                                ),
                                _ => "◆ Grafted board units (0g)".into(),
                            };
                            session.selected = Some(Selection::Board(new_host));
                            session.set_toast(msg);
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (_, Some(DragIntent::GraftInvalid { .. })) => {
                    session.set_toast("Already grafted (max 1 graft/unit) — Ungraft first (0g)");
                }
                _ => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Real-Time Combat Choreography Ticker
// ---------------------------------------------------------------------------

fn tick_core_combat(
    mut session: ResMut<CoreSession>,
    walk_runner: Option<Res<CoreWalkRunner>>,
    time: Res<Time>,
) {
    if session.stage != CoreStage::Combat || walk_runner.is_some() {
        return;
    }
    let changed = session
        .playback
        .as_mut()
        .is_some_and(|pb| pb.tick(time.delta_secs()));
    if changed {
        session.mark_dirty();
    }
}

// ---------------------------------------------------------------------------
// Reconcile Persistent 3D Table Cards & 3D Zoom / Inspect Cards
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn reconcile_core_cards(
    mut commands: Commands,
    mut session: ResMut<CoreSession>,
    art: Res<CardArtEngine>,
    card_meshes: Res<CoreMeshes>,
    walk_runner: Option<Res<CoreWalkRunner>>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut existing_cards: Query<
        (Entity, &mut CoreCardMesh, &MeshMaterial3d<CardSurfaceMaterial>),
        (Without<CoreCardShadow>, Without<InspectCardMesh>),
    >,
) {
    if !session.cards_dirty {
        return;
    }
    session.cards_dirty = false;

    struct DesiredCard {
        key: CardEntityKey,
        zone: CardZone,
        tex: Handle<Image>,
        pos: Vec2,
        spawn_pos: Vec2,
        spawn_scale: f32,
        z: f32,
        scale: f32,
        rot_z: f32,
        is_dual: bool,
        is_golden: bool,
        fusion_ready: bool,
        hit_flash: f32,
        dying_progress: f32,
    }

    let mut desired: Vec<DesiredCard> = Vec::new();
    let instant = walk_runner.is_some();

    match session.stage {
        CoreStage::Prep | CoreStage::RunOver => {
            // 1. Enlarged Top-Row Shop (`3` / `4` / `5` cards)
            let shop_offers: Vec<Option<String>> = session
                .run
                .shop
                .iter()
                .map(|o| o.as_ref().map(|x| x.card_id.clone()))
                .collect();
            let shop_len = shop_offers.len();
            for (i, offer) in shop_offers.into_iter().enumerate() {
                let Some(card_id) = offer else {
                    continue;
                };
                let tex = session.face_for_catalog_id(&card_id, &art, &mut images);
                let (x, sc) = shop_slot_layout(shop_len, i);
                let pos = Vec2::new(x, SHOP_ROW_Y);
                desired.push(DesiredCard {
                    key: CardEntityKey::Shop(i, card_id),
                    zone: CardZone::Shop(i),
                    tex,
                    pos,
                    spawn_pos: if instant {
                        pos
                    } else {
                        Vec2::new(RIGHT_COL_X + 120.0, SHOP_ROW_Y - 120.0)
                    },
                    spawn_scale: if instant { sc } else { sc * 0.72 },
                    z: REST_Z,
                    scale: sc,
                    rot_z: 0.0,
                    is_dual: false,
                    is_golden: false,
                    fusion_ready: false,
                    hit_flash: 0.0,
                    dying_progress: 0.0,
                });
            }

            // 2. Enlarged 5-Slot Prep Lineup (`Slot 1 = CLASH .. Slot 5`)
            let board_units = session.run.board.clone();
            for (i, unit) in board_units.iter().enumerate() {
                let crest = session.run.fusion_crest(i);
                let fusion_ready = matches!(crest, FusionCrest::Ready { .. });
                let tex = session.face_for_run_unit(unit, &crest, &art, &mut images);
                let pos = Vec2::new(PREP_XS[i.min(4)], YOU_PREP_Y);
                desired.push(DesiredCard {
                    key: CardEntityKey::RunUnit(unit.id),
                    zone: CardZone::Board(i),
                    tex,
                    pos,
                    spawn_pos: pos,
                    spawn_scale: PREP_SCALE,
                    z: REST_Z,
                    scale: PREP_SCALE,
                    rot_z: 0.0,
                    is_dual: unit.is_grafted() || unit.is_true_fusion,
                    is_golden: unit.golden,
                    fusion_ready,
                    hit_flash: 0.0,
                    dying_progress: 0.0,
                });
            }

            // 3. 8-Slot Fanned Hand
            let hand_units = session.run.hand.clone();
            let hand_len = hand_units.len();
            for (i, unit) in hand_units.iter().enumerate() {
                let tex = session.face_for_run_unit(unit, &FusionCrest::None, &art, &mut images);
                let (pos, rot, sc) = hand_slot_layout(hand_len, i);
                desired.push(DesiredCard {
                    key: CardEntityKey::RunUnit(unit.id),
                    zone: CardZone::Hand(i),
                    tex,
                    pos,
                    spawn_pos: if instant {
                        pos
                    } else {
                        pos + Vec2::new(0.0, 110.0)
                    },
                    spawn_scale: sc,
                    z: REST_Z + 0.04 * i as f32,
                    scale: sc,
                    rot_z: rot,
                    is_dual: unit.is_grafted() || unit.is_true_fusion,
                    is_golden: unit.golden,
                    fusion_ready: false,
                    hit_flash: 0.0,
                    dying_progress: 0.0,
                });
            }
        }
        CoreStage::Combat => {
            if let Some(pb) = session.playback.clone() {
                let max_len = pb.you.len().max(pb.enemy.len());
                for (i, snap) in pb.enemy.iter().enumerate() {
                    let tex = session.face_for_snapshot(snap, &art, &mut images);
                    let (x, sc) = combat_slot_layout(max_len, i);
                    let pos = Vec2::new(x, ENEMY_COMBAT_Y);
                    let hit = pb
                        .hit_flashes
                        .get(&(CombatSide::Enemy, snap.uid))
                        .copied()
                        .unwrap_or(0.0);
                    let dying = pb
                        .dying_progress
                        .get(&(CombatSide::Enemy, snap.uid))
                        .copied()
                        .unwrap_or(if snap.hp <= 0 { 0.4 } else { 0.0 });
                    desired.push(DesiredCard {
                        key: CardEntityKey::CombatUnit(CombatSide::Enemy, snap.uid),
                        zone: CardZone::CombatEnemy(i),
                        tex,
                        pos,
                        spawn_pos: if instant {
                            pos
                        } else {
                            Vec2::new(pos.x, ENEMY_COMBAT_Y - 120.0)
                        },
                        spawn_scale: sc,
                        z: REST_Z,
                        scale: sc,
                        rot_z: 0.0,
                        is_dual: snap.secondary.is_some(),
                        is_golden: snap.golden,
                        fusion_ready: false,
                        hit_flash: hit,
                        dying_progress: dying,
                    });
                }

                for (i, snap) in pb.you.iter().enumerate() {
                    let tex = session.face_for_snapshot(snap, &art, &mut images);
                    let (x, sc) = combat_slot_layout(max_len, i);
                    let pos = Vec2::new(x, YOU_COMBAT_Y);
                    let hit = pb
                        .hit_flashes
                        .get(&(CombatSide::You, snap.uid))
                        .copied()
                        .unwrap_or(0.0);
                    let dying = pb
                        .dying_progress
                        .get(&(CombatSide::You, snap.uid))
                        .copied()
                        .unwrap_or(if snap.hp <= 0 { 0.4 } else { 0.0 });
                    desired.push(DesiredCard {
                        key: CardEntityKey::CombatUnit(CombatSide::You, snap.uid),
                        zone: CardZone::CombatYou(i),
                        tex,
                        pos,
                        spawn_pos: pos,
                        spawn_scale: sc,
                        z: REST_Z,
                        scale: sc,
                        rot_z: 0.0,
                        is_dual: snap.secondary.is_some(),
                        is_golden: snap.golden,
                        fusion_ready: false,
                        hit_flash: hit,
                        dying_progress: dying,
                    });
                }
            }
        }
    }

    let mut existing_by_key: HashMap<CardEntityKey, Entity> = HashMap::new();
    for (ent, card, _) in &existing_cards {
        existing_by_key.insert(card.key.clone(), ent);
    }

    let mut kept_keys: std::collections::HashSet<CardEntityKey> = std::collections::HashSet::new();
    for d in desired {
        kept_keys.insert(d.key.clone());
        if let Some(&ent) = existing_by_key.get(&d.key)
            && let Ok((_, mut card, mat_handle)) = existing_cards.get_mut(ent)
        {
            card.zone = d.zone;
            card.target_pos = d.pos;
            card.target_z = d.z;
            card.target_scale = d.scale;
            card.target_rot_z = d.rot_z;
            card.is_dual = d.is_dual;
            card.is_golden = d.is_golden;
            card.fusion_ready = d.fusion_ready;
            card.dying_progress = d.dying_progress;
            if d.hit_flash > card.hit_flash {
                card.hit_flash = d.hit_flash;
            }
            let flip_holding = session.card_flip.as_ref().is_some_and(|f| {
                !f.swapped && matches!(d.key, CardEntityKey::RunUnit(uid) if uid == f.unit_id)
            });
            if !flip_holding && let Some(mat) = surface_mats.get_mut(&mat_handle.0) {
                mat.face_texture = d.tex;
                mat.state.w = -d.dying_progress;
                mat.fx.y = if d.is_golden { 1.0 } else { 0.0 };
            }
            continue;
        }

        let shadow_pos = to_world_at(d.spawn_pos + Vec2::new(10.0, 14.0), SHADOW_Z);
        let s_depth = (CAM_Z - SHADOW_Z) / CAM_Z;
        let shadow_ent = commands
            .spawn((
                Mesh3d(card_meshes.shadow.clone()),
                MeshMaterial3d(shadow_mats.add(ShadowMaterial {
                    params: Vec4::new(0.16, 0.44, 0.0, 0.0),
                })),
                Transform::from_xyz(shadow_pos.x, shadow_pos.y, SHADOW_Z)
                    .with_scale(Vec3::splat(d.spawn_scale * s_depth))
                    .with_rotation(Quat::from_rotation_z(d.rot_z)),
                CoreCardShadow,
            ))
            .id();

        let initial_tex = session
            .card_flip
            .as_ref()
            .filter(|f| !f.swapped && matches!(d.key, CardEntityKey::RunUnit(uid) if uid == f.unit_id))
            .map(|f| f.pre_tex.clone())
            .unwrap_or(d.tex);

        let mat = surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, -d.dying_progress),
            fx: Vec4::new(
                d.hit_flash,
                if d.is_golden { 1.0 } else { 0.0 },
                if d.fusion_ready { 0.65 } else { 0.0 },
                0.0,
            ),
            face_texture: initial_tex,
        });
        let cw = to_world_at(d.spawn_pos, d.z);
        let depth_comp = (CAM_Z - d.z) / CAM_Z;
        commands.spawn((
            Mesh3d(card_meshes.card.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(cw.x, cw.y, d.z)
                .with_scale(Vec3::splat(d.spawn_scale * depth_comp))
                .with_rotation(Quat::from_rotation_z(d.rot_z)),
            CoreCardMesh {
                key: d.key,
                zone: d.zone,
                target_pos: d.pos,
                target_z: d.z,
                target_scale: d.scale,
                target_rot_z: d.rot_z,
                pos: d.spawn_pos,
                vel: Vec2::ZERO,
                z: d.z,
                scale: d.spawn_scale,
                rot_z: d.rot_z,
                tilt: Vec2::ZERO,
                hover_energy: 0.0,
                is_dual: d.is_dual,
                is_golden: d.is_golden,
                fusion_ready: d.fusion_ready,
                hit_flash: d.hit_flash,
                dying_progress: d.dying_progress,
                shadow_ent,
            },
        ));
    }

    for (ent, card, _) in &existing_cards {
        if !kept_keys.contains(&card.key) {
            commands.entity(card.shadow_ent).despawn();
            commands.entity(ent).despawn();
        }
    }
}

/// Spawns/despawns real 3D Zoomed Card + Related 3D Cards (Tokens / Resonant Fusion preview)
/// whenever [`CoreSession::inspect`] opens or closes!
#[allow(clippy::too_many_arguments)]
fn reconcile_inspect_cards(
    mut commands: Commands,
    mut session: ResMut<CoreSession>,
    card_meshes: Res<CoreMeshes>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    existing: Query<(Entity, &InspectCardMesh)>,
    mut scrim_q: Query<&mut Visibility, With<InspectScrimMesh>>,
) {
    if !session.inspect_dirty {
        return;
    }
    session.inspect_dirty = false;

    for (ent, ic) in &existing {
        commands.entity(ic.shadow_ent).despawn();
        commands.entity(ent).despawn();
    }

    let Some(ref insp) = session.inspect else {
        if let Ok(mut vis) = scrim_q.single_mut() {
            *vis = Visibility::Hidden;
        }
        return;
    };

    if let Ok(mut vis) = scrim_q.single_mut() {
        *vis = Visibility::Inherited;
    }

    let has_related = !insp.related.is_empty();
    let main_pos = if has_related {
        INSPECT_CENTER_WITH_RELATED
    } else {
        INSPECT_CENTER_SOLO
    };

    // Main 3D zoomed card
    let spawn_one = |commands: &mut Commands,
                     surface_mats: &mut Assets<CardSurfaceMaterial>,
                     shadow_mats: &mut Assets<ShadowMaterial>,
                     tex: Handle<Image>,
                     pos: Vec2,
                     z: f32,
                     scale: f32,
                     is_dual: bool,
                     is_golden: bool,
                     is_main: bool,
                     total_related: usize| {
        let sxy = to_world_at(pos + Vec2::new(26.0, 34.0), z - 0.14);
        let s_comp = (CAM_Z - (z - 0.14)) / CAM_Z;
        let shadow_ent = commands
            .spawn((
                Mesh3d(card_meshes.shadow.clone()),
                MeshMaterial3d(shadow_mats.add(ShadowMaterial {
                    params: Vec4::new(0.28, 0.42, 0.0, 0.0),
                })),
                Transform::from_xyz(sxy.x, sxy.y, z - 0.14)
                    .with_scale(Vec3::splat(scale * 1.05 * s_comp)),
                CoreCardShadow,
            ))
            .id();
        let mat = surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.85, if is_dual { 1.0 } else { 0.0 }),
            fx: Vec4::new(0.0, if is_golden { 1.0 } else { 0.0 }, 0.0, 0.0),
            face_texture: tex,
        });
        let wxy = to_world_at(pos, z);
        let comp = (CAM_Z - z) / CAM_Z;
        commands.spawn((
            Mesh3d(card_meshes.card.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(wxy.x, wxy.y, z).with_scale(Vec3::splat(scale * comp)),
            InspectCardMesh {
                is_main,
                total_related,
                pos,
                z,
                scale: scale * 0.85,
                tilt: Vec2::ZERO,
                shadow_ent,
            },
        ));
    };

    spawn_one(
        &mut commands,
        &mut surface_mats,
        &mut shadow_mats,
        insp.main_tex.clone(),
        main_pos,
        INSPECT_Z,
        INSPECT_SCALE,
        insp.is_dual,
        insp.is_golden,
        true,
        insp.related.len(),
    );

    for (idx, rel) in insp.related.iter().enumerate() {
        let rx = if insp.related.len() == 1 {
            1195.0
        } else {
            1130.0 + idx as f32 * 315.0
        };
        let sc = if insp.related.len() == 1 {
            INSPECT_RELATED_SCALE
        } else {
            1.14
        };
        spawn_one(
            &mut commands,
            &mut surface_mats,
            &mut shadow_mats,
            rel.tex.clone(),
            Vec2::new(rx, 505.0),
            INSPECT_Z - 0.08 - idx as f32 * 0.04,
            sc,
            rel.is_dual,
            rel.is_golden,
            false,
            insp.related.len(),
        );
    }
}

// ---------------------------------------------------------------------------
// Real 3D Physical Spring, Velocity Banking, Cursor Tilt & Kinetic Combat Animation
// ---------------------------------------------------------------------------

/// Critically/under-damped spring integration (sub-stepped at <= 1/120s for rock-solid stability).
fn step_spring_vec2(pos: &mut Vec2, vel: &mut Vec2, target: Vec2, omega: f32, zeta: f32, dt: f32) {
    let steps = ((dt / (1.0 / 120.0)).ceil() as u32).clamp(1, 6);
    let h = dt / steps as f32;
    let k = omega * omega;
    let c = 2.0 * zeta * omega;
    for _ in 0..steps {
        let acc = (target - *pos) * k - *vel * c;
        *vel += acc * h;
        *pos += *vel * h;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animate_core_cards(
    mut session: ResMut<CoreSession>,
    walk_runner: Option<Res<CoreWalkRunner>>,
    time: Res<Time>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
    mut cards: Query<
        (
            &mut CoreCardMesh,
            &mut Transform,
            &MeshMaterial3d<CardSurfaceMaterial>,
        ),
        (Without<CoreCardShadow>, Without<InspectCardMesh>),
    >,
    mut inspect_cards: Query<
        (
            &mut InspectCardMesh,
            &mut Transform,
            &MeshMaterial3d<CardSurfaceMaterial>,
        ),
        (Without<CoreCardShadow>, Without<CoreCardMesh>),
    >,
    mut shadows: Query<
        (&mut Transform, &MeshMaterial3d<ShadowMaterial>),
        With<CoreCardShadow>,
    >,
    sockets: Query<(&CorePrepSocket, &MeshMaterial3d<SocketMaterial>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let elapsed = time.elapsed_secs();
    let instant = walk_runner.is_some();
    let smooth_tilt = if instant {
        0.85
    } else {
        1.0 - (-15.0 * dt).exp()
    };
    let smooth_aux = if instant {
        0.85
    } else {
        1.0 - (-18.0 * dt).exp()
    };

    // 1. Update 5 Prep sockets (fade cleanly during combat, highlight resonant graft targets or reorder target!)
    let dragged_info: Option<(Selection, String, bool)> = session
        .drag
        .as_ref()
        .filter(|d| d.active)
        .and_then(|d| {
            let unit = match d.from {
                Selection::Hand(i) => session.run.hand.get(i),
                Selection::Board(i) => session.run.board.get(i),
            }?;
            Some((d.from, unit.card_id.clone(), unit.is_grafted()))
        });
    let target_fade = if session.stage == CoreStage::Combat { 1.0 } else { 0.0 };
    for (sock, mat_handle) in &sockets {
        if let Some(mat) = socket_mats.get_mut(&mat_handle.0) {
            mat.params.w = if instant {
                target_fade
            } else {
                mat.params.w + (target_fade - mat.params.w) * smooth_aux
            };
            let target_hl = if session.stage != CoreStage::Prep {
                0.0
            } else if session.drag_intent == Some(DragIntent::Graft { host: sock.0 })
                || session.drag_intent == Some(DragIntent::BoardReorder { to: sock.0 })
                || session.drag_intent == Some(DragIntent::HandDeploy { at: sock.0 })
                || session.drag_intent == Some(DragIntent::HandSwapBoard { board_idx: sock.0 })
            {
                1.0
            } else if let Some((_, ref d_cid, src_grafted)) = dragged_info
                && !src_grafted
                && let Some(host) = session.run.board.get(sock.0)
                && !host.is_grafted()
                && session.run.catalog.fusion_for_pair(&host.card_id, d_cid).is_some()
            {
                0.72 + 0.18 * (elapsed * 5.5).sin()
            } else if sock.0 == 0 {
                0.42
            } else {
                0.0
            };
            mat.params.z += (target_hl - mat.params.z) * smooth_aux;
        }
    }

    // 2. Advance 3D Y-axis card flip (True Fusion or Host Swap)
    let mut flip_done = false;
    if !instant
        && let Some(flip) = session.card_flip.as_mut()
    {
        flip.elapsed += dt;
        if flip.elapsed >= flip.duration {
            flip_done = true;
        }
    }
    let active_flip = session.card_flip.clone();

    let hovered_hand_idx = match session.hovered {
        Some(CardZone::Hand(i)) if session.drag.is_none() => Some(i),
        _ => None,
    };
    let active_drag = session.drag.clone().filter(|d| d.active);
    let drag_intent = session.drag_intent;
    let board_len = session.run.board.len();
    let hand_len = session.run.hand.len();
    let cursor = session.cursor_design;

    // 3. Simulate real 3D spring + tilt + kinetic combat motion for every table card
    for (mut card, mut tf, mat_handle) in &mut cards {
        let is_dragged = active_drag.as_ref().is_some_and(|d| {
            matches!((d.from, card.zone), (Selection::Hand(a), CardZone::Hand(b)) if a == b)
                || matches!((d.from, card.zone), (Selection::Board(a), CardZone::Board(b)) if a == b)
        });
        let is_hovered =
            session.hovered == Some(card.zone) && active_drag.is_none() && session.inspect.is_none();
        let is_graft_target = matches!(
            (card.zone, drag_intent),
            (CardZone::Board(i), Some(DragIntent::Graft { host })) if i == host
        );
        let is_swap_target = matches!(
            (card.zone, drag_intent),
            (CardZone::Board(i), Some(DragIntent::HandSwapBoard { board_idx })) if i == board_idx
        );

        let mut want_pos = card.target_pos;
        let mut want_z = card.target_z;
        let mut want_scale = card.target_scale;
        let mut want_rot_z = card.target_rot_z;
        let mut kinetic_pitch = 0.0f32;
        let mut live_hit_flash = card.hit_flash;

        // Live Board neighbor spring-displacement during Reorder or HandDeploy!
        if let CardZone::Board(idx) = card.zone
            && !is_dragged
            && let Some(ref d) = active_drag
        {
            match (d.from, drag_intent) {
                (Selection::Board(src), Some(DragIntent::BoardReorder { to })) => {
                    let compact = if idx > src { idx - 1 } else { idx };
                    let shifted = if compact >= to { compact + 1 } else { compact };
                    want_pos.x = PREP_XS[shifted.min(4)];
                }
                (Selection::Hand(_), Some(DragIntent::HandDeploy { at })) if board_len < CORE_BOARD_SLOTS => {
                    let shifted = if idx >= at { idx + 1 } else { idx };
                    want_pos.x = PREP_XS[shifted.min(4)];
                }
                _ => {}
            }
        }

        // Live Hand neighbor fan-gap displacement on hover or HandReorder!
        // During board/graft drags, lower resting Hand cards smoothly below the Drag Intent Strip
        // (`y = 810..846`) so the banner never overlaps a Hand card's title bar.
        if let CardZone::Hand(idx) = card.zone
            && !is_dragged
        {
            if let Some(ref d) = active_drag
                && let (Selection::Hand(src), Some(DragIntent::HandReorder { to })) =
                    (d.from, drag_intent)
            {
                let compact = if idx > src { idx - 1 } else { idx };
                let shifted = if compact >= to { compact + 1 } else { compact };
                let (p, r, s) = hand_slot_layout(hand_len, shifted);
                want_pos = p;
                want_rot_z = r;
                want_scale = s;
            } else {
                want_pos.x += hand_hover_neighbor_shift(idx, hovered_hand_idx);
                if active_drag.is_some() {
                    want_pos.y += 48.0;
                }
            }
        }

        let is_graft_perched = is_dragged && matches!(drag_intent, Some(DragIntent::Graft { .. }));
        if is_dragged {
            let drag = active_drag.as_ref().unwrap();
            // When hovering an Upper Graft Pocket, fan the dragged card behind the lifted Host's
            // upper shoulder (`z < HOVER_Z*0.55`, mirrored left on Slot 4 to clear the Sell Zone)
            // so ~50% of the held card (title, art, stats) stays clearly visible while keeping
            // 100% of the Host unobstructed in front!
            if let Some(DragIntent::Graft { host }) = drag_intent {
                let host_x = PREP_XS[host.min(4)];
                let side_dir = if host == 4 { -1.0 } else { 1.0 };
                want_pos = Vec2::new(host_x + side_dir * 132.0, YOU_PREP_Y - 82.0);
                // Tuck strictly behind BOTH the lifted Host AND adjacent neighbor cards so the
                // held card peeks cleanly from behind without covering a neighbor's stat badges!
                want_z = REST_Z - 0.16;
                want_scale = PREP_SCALE * 0.72;
                want_rot_z = -side_dir * 0.15;
            } else {
                // Preserve exact 1.0× grab point beneath cursor; damped spring provides physical weight!
                want_pos = cursor + drag.grab_offset;
                want_z = DRAG_Z;
                want_scale = PREP_SCALE * 1.04;
                want_rot_z = 0.0;
            }
        } else if is_graft_target {
            want_pos.y -= 8.0;
            want_z = HOVER_Z * 0.55;
            want_scale *= 1.05;
        } else if is_swap_target {
            want_pos.y += 14.0;
            want_z = HOVER_Z * 0.45;
            want_scale *= 0.96;
        } else if is_hovered && matches!(card.zone, CardZone::Hand(_)) {
            want_pos = Vec2::new(card.target_pos.x, HAND_HOVER_Y);
            want_z = HOVER_Z;
            want_scale = HAND_HOVER_SCALE;
            want_rot_z = 0.0;
        } else if is_hovered {
            want_pos.y -= 10.0;
            want_z = HOVER_Z * 0.65;
            want_scale *= 1.05;
        }

        // Apply multi-phase Combat Choreography (Windup -> Accelerating Lunge -> Recoil -> Elastic Return!)
        let mut combat_kinetic = false;
        if session.stage == CoreStage::Combat
            && let Some(ref pb) = session.playback
            && let CardEntityKey::CombatUnit(side, uid) = card.key
        {
            let idx = match card.zone {
                CardZone::CombatYou(i) | CardZone::CombatEnemy(i) => i,
                _ => 0,
            };
            let (off, ez, smul, pitch) =
                pb.kinetic_pose_for(side, uid, idx, card.target_scale);
            if off.length_squared() > 0.01 || ez.abs() > 0.01 || pitch.abs() > 0.001 {
                combat_kinetic = true;
            }
            want_pos += off;
            want_z += ez;
            want_scale *= smul;
            kinetic_pitch = pitch;
            if let Some(&hf) = pb.hit_flashes.get(&(side, uid)) {
                live_hit_flash = live_hit_flash.max(hf);
            }
        }

        // Dying combat unit: subtle sink & tilt while 2x2 Bayer dither-dissolve shader fractures it!
        if card.dying_progress > 0.01 {
            let d = card.dying_progress.clamp(0.0, 1.0);
            want_scale *= 1.0 - 0.10 * d;
            want_rot_z += 0.10 * d;
            want_pos.y += 12.0 * d;
            live_hit_flash = live_hit_flash.max(0.35 * (1.0 - d));
        }

        // 3D Y-axis flip (True Fusion OR Host Swap: 0 -> +90 deg, swap texture edge-on, -90 -> 0 deg!)
        let mut rot_y_flip = 0.0f32;
        let mut flip_glow = 0.0f32;
        if let Some(ref flip) = active_flip
            && matches!(card.key, CardEntityKey::RunUnit(uid) if uid == flip.unit_id)
        {
            let t = (flip.elapsed / flip.duration).clamp(0.0, 1.0);
            let half_pi = std::f32::consts::FRAC_PI_2;
            rot_y_flip = if t < 0.5 {
                let u = t * 2.0;
                let s = u * u * (3.0 - 2.0 * u);
                s * half_pi
            } else {
                let u = (t - 0.5) * 2.0;
                let s = u * u * (3.0 - 2.0 * u);
                -(1.0 - s) * half_pi
            };
            let arc = (t * std::f32::consts::PI).sin();
            want_z += arc * if flip.is_fusion { 1.75 } else { 1.15 };
            want_scale *= 1.0 + arc * if flip.is_fusion { 0.16 } else { 0.10 };
            flip_glow = if flip.is_fusion { arc } else { arc * 0.4 };
            if t >= 0.5
                && let Some(f_mut) = session.card_flip.as_mut()
                && !f_mut.swapped
            {
                f_mut.swapped = true;
                if let Some(mat) = surface_mats.get_mut(&mat_handle.0) {
                    mat.face_texture = flip.post_tex.clone();
                }
            }
        }

        // Integrate translation via real damped spring (instant snap only in deterministic walk mode)
        if instant || combat_kinetic {
            let k = if instant { 0.92 } else { 1.0 - (-34.0 * dt).exp() };
            let prev = card.pos;
            card.pos = card.pos.lerp(want_pos, k);
            if dt > 1e-4 {
                card.vel = card.vel.lerp((card.pos - prev) / dt, smooth_tilt);
            }
        } else {
            let (omega, zeta) = if is_dragged {
                (28.0, 0.90)
            } else {
                (19.0, 0.86)
            };
            let mut pos = card.pos;
            let mut vel = card.vel;
            step_spring_vec2(&mut pos, &mut vel, want_pos, omega, zeta, dt);
            card.pos = pos;
            card.vel = vel;
        }
        card.z += (want_z - card.z) * smooth_aux;
        card.scale += (want_scale - card.scale) * smooth_aux;

        // Real 3D velocity banking + Z-sway when dragging; responsive 3D cursor tilt on hover!
        let desired_tilt = if combat_kinetic {
            Vec2::new((card.vel.x / 1200.0).clamp(-0.5, 0.5), kinetic_pitch / 0.26)
        } else if is_graft_perched {
            Vec2::new(0.18, -0.10)
        } else if is_dragged {
            if instant {
                // Deterministic tactile banking pose for walk drag captures!
                Vec2::new(0.62, -0.32)
            } else {
                Vec2::new(
                    (card.vel.x / 900.0).clamp(-1.0, 1.0),
                    (card.vel.y / 900.0).clamp(-1.0, 1.0),
                )
            }
        } else if is_hovered {
            let hw = card_half_w(card.scale).max(1.0);
            let hh = card_half_h(card.scale).max(1.0);
            Vec2::new(
                ((cursor.x - card.pos.x) / hw).clamp(-1.0, 1.0) * 0.65,
                ((cursor.y - card.pos.y) / hh).clamp(-1.0, 1.0) * 0.65,
            )
        } else {
            Vec2::ZERO
        };
        card.tilt = card.tilt.lerp(desired_tilt, smooth_tilt);

        if is_dragged && !is_graft_perched {
            let sway = if instant {
                -0.10
            } else {
                (-card.vel.x / 2200.0).clamp(-0.18, 0.18)
            };
            card.rot_z += (sway - card.rot_z) * smooth_tilt;
        } else {
            card.rot_z += (want_rot_z - card.rot_z) * smooth_aux;
        }

        let target_energy = if is_hovered || is_dragged || is_graft_target {
            1.0
        } else {
            0.0
        };
        card.hover_energy += (target_energy - card.hover_energy) * smooth_tilt;

        // Apply exact depth-compensated 3D Transform + REAL 3D Euler tilt rotation!
        let world_xy = to_world_at(card.pos, card.z);
        let depth_comp = (CAM_Z - card.z) / CAM_Z;
        tf.translation = Vec3::new(world_xy.x, world_xy.y, card.z);
        tf.scale = Vec3::splat(card.scale * depth_comp);
        let rot_y = card.tilt.x * 0.28 + rot_y_flip;
        let rot_x = card.tilt.y * 0.24;
        tf.rotation = Quat::from_euler(EulerRot::YXZ, rot_y, rot_x, card.rot_z);

        // Update shader uniforms (studio sheen follows the exact same 3D tilt!)
        if !instant && card.hit_flash > 0.0 {
            card.hit_flash = (card.hit_flash - dt * 3.8).max(0.0);
        }
        if let Some(mat) = surface_mats.get_mut(&mat_handle.0) {
            mat.state.x = card.tilt.x;
            mat.state.y = card.tilt.y;
            mat.state.z = card.hover_energy;
            mat.state.w = -card.dying_progress.clamp(0.0, 1.0);
            mat.fx.x = live_hit_flash;
            mat.fx.y = if card.is_golden { 1.0 } else { flip_glow };
            let crest_pulse = if card.fusion_ready {
                if is_hovered {
                    1.0
                } else {
                    0.55 + 0.35 * (elapsed * 4.2).sin()
                }
            } else if is_graft_target {
                1.0
            } else {
                0.0
            };
            mat.fx.z = crest_pulse;
            mat.fx.w = if instant { 0.6 } else { elapsed };
        }

        // Dynamic lifted drop shadow matching elevation & Y-flip
        if let Ok((mut stf, smat_handle)) = shadows.get_mut(card.shadow_ent) {
            let lift = (card.z - REST_Z).max(0.0);
            let offset = Vec2::new(10.0 + lift * 16.0, 14.0 + lift * 20.0);
            let sxy = to_world_at(card.pos + offset, SHADOW_Z);
            let s_depth = (CAM_Z - SHADOW_Z) / CAM_Z;
            let flip_w = rot_y_flip.cos().abs().max(0.14);
            stf.translation = Vec3::new(sxy.x, sxy.y, SHADOW_Z);
            stf.scale = Vec3::new(
                card.scale * (1.0 + lift * 0.04) * s_depth * flip_w,
                card.scale * (1.0 + lift * 0.04) * s_depth,
                1.0,
            );
            stf.rotation = Quat::from_rotation_z(card.rot_z);
            if let Some(smat) = shadow_mats.get_mut(&smat_handle.0) {
                smat.params.x = (0.14 + lift * 0.075).clamp(0.12, 0.44);
                smat.params.y = (0.48 - lift * 0.065).clamp(0.18, 0.52);
            }
        }
    }

    // 4. Animate 3D Zoomed Inspect Card + Related 3D Cards with responsive 3D cursor tilt!
    for (mut ic, mut tf, mat_handle) in &mut inspect_cards {
        let target_sc = if ic.is_main {
            INSPECT_SCALE
        } else if ic.total_related == 1 {
            INSPECT_RELATED_SCALE
        } else {
            1.10
        };
        ic.scale += (target_sc - ic.scale) * smooth_aux;

        let hw = card_half_w(ic.scale).max(1.0);
        let hh = card_half_h(ic.scale).max(1.0);
        let strength = if ic.is_main { 0.82 } else { 0.48 };
        let desired_tilt = if instant {
            if ic.is_main {
                Vec2::new(0.28, -0.18)
            } else {
                Vec2::new(-0.18, -0.12)
            }
        } else {
            Vec2::new(
                ((cursor.x - ic.pos.x) / hw).clamp(-1.0, 1.0) * strength,
                ((cursor.y - ic.pos.y) / hh).clamp(-1.0, 1.0) * strength,
            )
        };
        ic.tilt = ic.tilt.lerp(desired_tilt, smooth_tilt);

        let wxy = to_world_at(ic.pos, ic.z);
        let comp = (CAM_Z - ic.z) / CAM_Z;
        tf.translation = Vec3::new(wxy.x, wxy.y, ic.z);
        tf.scale = Vec3::splat(ic.scale * comp);
        tf.rotation = Quat::from_euler(EulerRot::YXZ, ic.tilt.x * 0.24, ic.tilt.y * 0.22, 0.0);

        if let Some(mat) = surface_mats.get_mut(&mat_handle.0) {
            mat.state.x = ic.tilt.x;
            mat.state.y = ic.tilt.y;
            mat.state.z = 0.9;
            mat.fx.w = if instant { 0.6 } else { elapsed };
        }
        if let Ok((mut stf, _)) = shadows.get_mut(ic.shadow_ent) {
            let sz = ic.z - 0.14;
            let sxy = to_world_at(ic.pos + Vec2::new(26.0, 34.0), sz);
            let s_comp = (CAM_Z - sz) / CAM_Z;
            stf.translation = Vec3::new(sxy.x, sxy.y, sz);
            stf.scale = Vec3::splat(ic.scale * 1.06 * s_comp);
        }
    }

    if flip_done {
        session.card_flip = None;
    }
}

// ---------------------------------------------------------------------------
// Whisper HUD, Upper Graft Pockets, Floating Combat Numbers & Archival Chronicle
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn spawn_action_btn(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    action: CoreButton,
    bg: Color,
    border: Color,
    text_color: Color,
    font_size: f32,
) {
    parent
        .spawn((
            Button,
            CoreActionButton(action),
            Node {
                padding: UiRect::axes(Val::Px(13.0), Val::Px(7.0)),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|b| {
            spawn_sym_text(b, label, fonts, font_size, text_color, true);
        });
}

fn spawn_tucked_auras(
    root: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    auras: &UnitAuras,
    center_x: f32,
    top_y: f32,
    row_width: f32,
    highlight: Option<UnitAuraKind>,
) {
    let entries = auras.entries();
    if entries.is_empty() {
        return;
    }
    let compact = row_width < 200.0;
    let font_sz = if compact { 11.5 } else { 13.0 };
    let pad_x = if compact { 6.0 } else { 9.0 };
    root.spawn((
        GlobalZIndex(6),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(center_x - row_width * 0.5),
            top: Val::Px(top_y),
            width: Val::Px(row_width),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(if compact { 4.0 } else { 6.0 }),
            ..default()
        },
    ))
    .with_children(|row| {
        for (kind, charges) in entries {
            let accent = color_accent(kind.color());
            let pulsed = highlight == Some(kind);
            let bg = if pulsed {
                Color::srgba(0.26, 0.20, 0.10, 0.98)
            } else {
                PANEL_BG
            };
            let border = if pulsed { BRASS_HI } else { accent };
            row.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(pad_x), Val::Px(3.0)),
                    border: UiRect::all(Val::Px(if pulsed { 2.0 } else { 1.5 })),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(bg),
                BorderColor::all(border),
            ))
            .with_children(|chip| {
                spawn_sym_text(
                    chip,
                    &format!("◈ {} ×{charges}", kind.name()),
                    fonts,
                    font_sz,
                    if pulsed { BRASS_HI } else { accent },
                    true,
                );
            });
        }
    });
}

fn spawn_team_flank(
    root: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    auras: &[TeamAuraKind],
    top_y: f32,
    label_prefix: &str,
) {
    if auras.is_empty() {
        return;
    }
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(16.0),
        top: Val::Px(top_y),
        width: Val::Px(122.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(6.0),
        ..default()
    })
    .with_children(|col| {
        for &kind in auras {
            let accent = color_accent(kind.color());
            col.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(9.0), Val::Px(5.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(accent),
            ))
            .with_children(|pill| {
                if !label_prefix.is_empty() {
                    spawn_sym_text(pill, label_prefix, fonts, 10.5, MUTED, true);
                }
                spawn_sym_text(
                    pill,
                    &format!("✦ {}", kind.name()),
                    fonts,
                    13.0,
                    accent,
                    true,
                );
            });
        }
    });
}

fn chronicle_tone_color(tone: ChronicleTone) -> Color {
    match tone {
        ChronicleTone::YourUnit => Color::srgb(0.97, 0.88, 0.66),
        ChronicleTone::FoeUnit => Color::srgb(0.80, 0.86, 0.96),
        ChronicleTone::Clash => BRASS_HI,
        ChronicleTone::Damage => Color::srgb(0.98, 0.42, 0.36),
        ChronicleTone::Aura => BRASS,
        ChronicleTone::Buff => EMERALD,
        ChronicleTone::Summon => Color::srgb(0.54, 0.90, 0.68),
        ChronicleTone::Death => CRIMSON,
        ChronicleTone::Neutral => PARCHMENT,
    }
}

/// Renders a multi-color, symbol-safe wrapped Chronicle line using per-segment `TextSpan`s
/// (crimson damage, gold auras, emerald buffs/summons, brass/rose side names) with ZERO truncation!
fn spawn_chronicle_spans(
    parent: &mut ChildSpawnerCommands,
    segments: &[ChronicleSegment],
    fonts: &CardFonts,
    size: f32,
    bold: bool,
    dimmed: bool,
) {
    let base_face = if bold {
        &fonts.serif_bold
    } else {
        &fonts.serif_regular
    };
    parent
        .spawn((
            Text::new(""),
            fonts.font(base_face, size),
            TextColor(if dimmed { MUTED } else { PARCHMENT }),
            TextLayout::new_with_linebreak(LineBreak::WordBoundary),
        ))
        .with_children(|t| {
            for seg in segments {
                let raw_col = chronicle_tone_color(seg.tone);
                let col = if dimmed {
                    let s = raw_col.to_srgba();
                    Color::srgba(s.red, s.green, s.blue, s.alpha * 0.72)
                } else {
                    raw_col
                };
                let seg_face = if bold
                    || matches!(
                        seg.tone,
                        ChronicleTone::Damage
                            | ChronicleTone::Death
                            | ChronicleTone::Clash
                            | ChronicleTone::YourUnit
                            | ChronicleTone::FoeUnit
                    ) {
                    &fonts.serif_bold
                } else {
                    base_face
                };
                let mut buf = String::new();
                let mut cur_sym = false;
                for ch in seg.text.chars() {
                    let sym = is_sym_glyph(ch);
                    if !buf.is_empty() && sym != cur_sym {
                        let face = if cur_sym { &fonts.symbols } else { seg_face };
                        t.spawn((
                            TextSpan::new(std::mem::take(&mut buf)),
                            fonts.font(face, size),
                            TextColor(col),
                        ));
                    }
                    cur_sym = sym;
                    buf.push(ch);
                }
                if !buf.is_empty() {
                    let face = if cur_sym { &fonts.symbols } else { seg_face };
                    t.spawn((
                        TextSpan::new(buf),
                        fonts.font(face, size),
                        TextColor(col),
                    ));
                }
            }
        });
}

/// Estimates the rendered height of a Chronicle beat entry when wrapped into `chars_per_line`.
fn estimate_entry_height(
    entry: &ChronicleEntry,
    chars_per_line: usize,
    line_h: f32,
    row_gap: f32,
) -> f32 {
    let chars: usize = entry.segments.iter().map(|s| s.text.chars().count()).sum();
    let lines = (chars.max(1).div_ceil(chars_per_line.max(1))).max(1);
    lines as f32 * line_h + row_gap
}

/// Fits the maximal contiguous suffix `[start..end_exclusive)` of Chronicle entries that fits
/// within `max_height_px`, ALWAYS keeping the newest beat (`end_exclusive - 1`) visible and
/// dropping older beats first so the newest action is never pushed below clip!
fn fit_chronicle_window(
    entries: &[ChronicleEntry],
    end_exclusive: usize,
    max_height_px: f32,
    chars_per_line: usize,
    line_h: f32,
    row_gap: f32,
) -> (usize, usize) {
    let end = end_exclusive.min(entries.len());
    if end == 0 {
        return (0, 0);
    }
    let mut start = end - 1;
    let mut used = estimate_entry_height(&entries[start], chars_per_line, line_h, row_gap);
    while start > 0 {
        let next_h = estimate_entry_height(&entries[start - 1], chars_per_line, line_h, row_gap);
        if used + next_h > max_height_px {
            break;
        }
        start -= 1;
        used += next_h;
    }
    (start, end)
}

/// Computes the exact upper bound for `chronicle_scroll` (distance from the newest entry) so
/// scrolling upward stops cleanly once beat 0 is visible at the top of the sheet.
fn max_chronicle_scroll(
    entries: &[ChronicleEntry],
    max_height_px: f32,
    chars_per_line: usize,
    line_h: f32,
    row_gap: f32,
) -> usize {
    if entries.is_empty() {
        return 0;
    }
    // Count how many entries from index 0 fit in one top page
    let mut used = 0.0f32;
    let mut top_page_count = 0usize;
    for e in entries {
        let h = estimate_entry_height(e, chars_per_line, line_h, row_gap);
        if top_page_count > 0 && used + h > max_height_px {
            break;
        }
        used += h;
        top_page_count += 1;
    }
    entries.len().saturating_sub(top_page_count)
}

#[allow(clippy::too_many_arguments)]
fn sync_core_hud_and_overlays(
    mut commands: Commands,
    mut session: ResMut<CoreSession>,
    art: Res<CardArtEngine>,
    fonts: Res<CardFonts>,
    mut images: ResMut<Assets<Image>>,
    root_q: Query<Entity, With<CoreDynamicUiRoot>>,
    children_q: Query<&Children>,
) {
    if !session.ui_dirty {
        return;
    }
    session.ui_dirty = false;

    let Ok(root_ent) = root_q.single() else {
        return;
    };
    if let Ok(kids) = children_q.get(root_ent) {
        for child in kids.iter() {
            commands.entity(child).despawn();
        }
    }

    // If 3D Card Zoom / Inspect is open, render ONLY the minimal Inspect chrome (positioned strictly
    // outside the 3D zoomed cards so zero UI obscures the 3D card faces!)
    if let Some(insp) = session.inspect.clone() {
        let hand_len = session.run.hand.len();
        commands.entity(root_ent).with_children(|root| {
            // Top inspect title + close button
            root.spawn((
                GlobalZIndex(40),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(40.0),
                    top: Val::Px(22.0),
                    right: Val::Px(40.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|hdr| {
                hdr.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(3.0),
                    ..default()
                })
                .with_children(|col| {
                    spawn_sym_text(col, &insp.title, &fonts, 26.0, BRASS_HI, true);
                    spawn_sym_text(col, &insp.subtitle, &fonts, 15.0, MUTED, false);
                });
                spawn_action_btn(
                    hdr,
                    &fonts,
                    "Close Inspect (Esc / Right-Click)",
                    CoreButton::CloseInspect,
                    BTN_BG,
                    BRASS_HI,
                    PARCHMENT,
                    15.0,
                );
            });

            // Related 3D card labels neatly ABOVE each related 3D card
            for (idx, rel) in insp.related.iter().enumerate() {
                let rx = if insp.related.len() == 1 {
                    1195.0
                } else {
                    1130.0 + idx as f32 * 315.0
                };
                root.spawn((
                    GlobalZIndex(40),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(rx - 156.0),
                        top: Val::Px(244.0),
                        width: Val::Px(312.0),
                        justify_content: JustifyContent::Center,
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(OVERLAY_BG),
                    BorderColor::all(BRASS),
                ))
                .with_children(|pill| {
                    spawn_sym_text(pill, &rel.label, &fonts, 13.5, BRASS_HI, true);
                });
            }

            // Bottom inspect bar: Aura Glossary pills + Grafted quick actions (`⇄ Swap Host`, `Ungraft`)
            root.spawn((
                GlobalZIndex(40),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(60.0),
                    bottom: Val::Px(38.0),
                    right: Val::Px(60.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(12.0),
                    ..default()
                },
            ))
            .with_children(|bot| {
                if !insp.aura_glossary.is_empty() {
                    bot.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|row| {
                        for (title, desc, col) in &insp.aura_glossary {
                            row.spawn((
                                Node {
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    flex_direction: FlexDirection::Row,
                                    column_gap: Val::Px(8.0),
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(PANEL_BG),
                                BorderColor::all(*col),
                            ))
                            .with_children(|p| {
                                spawn_sym_text(p, title, &fonts, 14.5, *col, true);
                                spawn_sym_text(p, "—", &fonts, 14.0, MUTED, false);
                                spawn_sym_text(p, desc, &fonts, 14.5, PARCHMENT, false);
                            });
                        }
                    });
                }

                if let Some(b_idx) = insp.board_slot_if_grafted {
                    bot.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(12.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_action_btn(
                            row,
                            &fonts,
                            "⇄ Swap Graft Host (0g · S)",
                            CoreButton::SwapGraftHost(b_idx),
                            BTN_PRIMARY_BG,
                            BRASS_HI,
                            BRASS_HI,
                            15.5,
                        );
                        if hand_len < CORE_HAND_SLOTS {
                            spawn_action_btn(
                                row,
                                &fonts,
                                "Ungraft (0g)",
                                CoreButton::UngraftBoard(b_idx),
                                BTN_BG,
                                EMERALD,
                                EMERALD,
                                15.0,
                            );
                        }
                    });
                }
            });
        });
        return;
    }

    // Pre-bake textures needed for Champion Overlay or Discover Overlay
    let champ = session.run.todays_champion().clone();
    let champ_visible = session.champion_overlay_open || session.champ_slide > 0.02;
    let champ_textures: Vec<Handle<Image>> = if champ_visible {
        champ
            .units
            .iter()
            .map(|spec| session.face_for_combat_spec(spec, &art, &mut images))
            .collect()
    } else {
        Vec::new()
    };

    let pending_discover = session.run.pending_discovers.front().cloned();
    let discover_textures: Vec<(String, Handle<Image>)> = if let Some(ref disc) = pending_discover {
        disc.options
            .iter()
            .map(|cid| {
                let name = session
                    .run
                    .catalog
                    .card(cid)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| cid.clone());
                let tex = session.face_for_catalog_id(cid, &art, &mut images);
                (name, tex)
            })
            .collect()
    } else {
        Vec::new()
    };

    let stage = session.stage;
    let round = session.run.round;
    let tier = session.run.unlocked_tier();
    let gold = session.run.gold;
    let lives = session.run.lives;
    let board_len = session.run.board.len();
    let hand_len = session.run.hand.len();
    let champ_open = session.champion_overlay_open;
    let champ_slide = session.champ_slide;
    let chronicle_open = session.chronicle_overlay_open;
    let chronicle_scroll = session.chronicle_scroll;
    let selected = session.selected;
    let drag_active = session.drag.as_ref().filter(|d| d.active).cloned();
    let drag_intent = session.drag_intent;
    let toast = session.toast.as_ref().map(|(s, _)| s.clone());
    let speed_2x = session.speed_2x;
    let last_chronicle = session.last_chronicle.clone();
    let cursor_design = session.cursor_design;

    // Precompute Upper Graft Pocket status (ONLY when NOT actively reordering/deploying so labels
    // NEVER misalign over displaced neighbors, and highlight only the nearest pocket as a full pill!)
    struct PocketVisual {
        slot: usize,
        host_name: String,
        already_grafted: bool,
        resonant_fusion: Option<String>,
        active_hover: bool,
        expanded: bool,
    }
    let mut graft_pockets: Vec<PocketVisual> = Vec::new();
    let suppress_pockets = matches!(
        drag_intent,
        Some(DragIntent::BoardReorder { .. })
            | Some(DragIntent::HandDeploy { .. })
            | Some(DragIntent::HandSwapBoard { .. })
            | Some(DragIntent::SellZone)
    );
    if stage == CoreStage::Prep
        && !suppress_pockets
        && let Some(ref drag) = drag_active
    {
        let src_unit = match drag.from {
            Selection::Hand(i) => session.run.hand.get(i),
            Selection::Board(i) => session.run.board.get(i),
        };
        if let Some(src) = src_unit {
            let src_grafted = src.is_grafted();
            // Find the single eligible slot closest to cursor so only 1 full pill shows at once
            let nearest_slot = (0..board_len)
                .filter(|&i| drag.from != Selection::Board(i))
                .filter(|&i| !session.run.board[i].is_grafted() && !src_grafted)
                .min_by(|&a, &b| {
                    let da = (PREP_XS[a.min(4)] - cursor_design.x).abs();
                    let db = (PREP_XS[b.min(4)] - cursor_design.x).abs();
                    da.total_cmp(&db)
                });
            for i in 0..board_len {
                if drag.from == Selection::Board(i) {
                    continue;
                }
                let host = &session.run.board[i];
                let host_name = fusion_display_name(&session.run.catalog, &host.card_id);
                let already = host.is_grafted() || src_grafted;
                let resonant = if !already {
                    session
                        .run
                        .catalog
                        .fusion_for_pair(&host.card_id, &src.card_id)
                        .map(|f| f.name.clone())
                } else {
                    None
                };
                let active_hover = matches!(
                    drag_intent,
                    Some(DragIntent::Graft { host: h }) | Some(DragIntent::GraftInvalid { host: h })
                        if h == i
                );
                let expanded = active_hover || nearest_slot == Some(i) || resonant.is_some();
                if !already || active_hover {
                    graft_pockets.push(PocketVisual {
                        slot: i,
                        host_name,
                        already_grafted: already,
                        resonant_fusion: resonant,
                        active_hover,
                        expanded,
                    });
                }
            }
        }
    }

    // Precompute top-center Graft Preview Strip (never overlaps Shop or target card!)
    struct GraftPreviewStrip {
        host_name: String,
        host_color: CardColor,
        graft_name: String,
        graft_color: CardColor,
        sum_pwr: i32,
        sum_hp: i32,
        resonant_fusion: Option<String>,
        already_grafted: bool,
    }
    let graft_strip: Option<GraftPreviewStrip> = if stage == CoreStage::Prep
        && let Some(ref drag) = drag_active
    {
        let src_unit = match drag.from {
            Selection::Hand(i) => session.run.hand.get(i),
            Selection::Board(i) => session.run.board.get(i),
        };
        match (src_unit, drag_intent) {
            (Some(src), Some(DragIntent::Graft { host: h_idx })) if h_idx < board_len => {
                let host = &session.run.board[h_idx];
                if let (Some(hd), Some(gd)) = (
                    session.run.catalog.card(&host.card_id),
                    session.run.catalog.card(&src.card_id),
                ) {
                    let (hp, hh) = host.own_stats(&session.run.catalog);
                    let (gp, gh) = src.own_stats(&session.run.catalog);
                    let res = session
                        .run
                        .catalog
                        .fusion_for_pair(&host.card_id, &src.card_id)
                        .map(|f| f.name.clone());
                    Some(GraftPreviewStrip {
                        host_name: hd.name.clone(),
                        host_color: hd.primary,
                        graft_name: gd.name.clone(),
                        graft_color: gd.primary,
                        sum_pwr: hp + gp,
                        sum_hp: hh + gh,
                        resonant_fusion: res,
                        already_grafted: false,
                    })
                } else {
                    None
                }
            }
            (Some(src), Some(DragIntent::GraftInvalid { host: h_idx })) if h_idx < board_len => {
                let host = &session.run.board[h_idx];
                if let (Some(hd), Some(gd)) = (
                    session.run.catalog.card(&host.card_id),
                    session.run.catalog.card(&src.card_id),
                ) {
                    Some(GraftPreviewStrip {
                        host_name: hd.name.clone(),
                        host_color: hd.primary,
                        graft_name: gd.name.clone(),
                        graft_color: gd.primary,
                        sum_pwr: 0,
                        sum_hp: 0,
                        resonant_fusion: None,
                        already_grafted: true,
                    })
                } else {
                    None
                }
            }
            _ => None,
        }
    } else {
        None
    };

    let drag_sell_value: Option<u32> = if stage == CoreStage::Prep
        && let Some(ref drag) = drag_active
    {
        match drag.from {
            Selection::Hand(_) => Some(CORE_SELL_VALUE),
            Selection::Board(i) => session.run.board.get(i).map(|u| {
                if u.is_grafted() {
                    CORE_SELL_GRAFTED_VALUE
                } else {
                    CORE_SELL_VALUE
                }
            }),
        }
    } else {
        None
    };

    let board_crest_names: Vec<(bool, FusionCrest, Option<String>, i32, String)> = (0..board_len)
        .map(|i| {
            let crest = session.run.fusion_crest(i);
            let label = match &crest {
                FusionCrest::Dormant { fusion_id } | FusionCrest::Ready { fusion_id } => {
                    Some(fusion_display_name(&session.run.catalog, fusion_id))
                }
                FusionCrest::None => None,
            };
            let hold_bonus =
                i32::from(session.run.board[i].graft_battles_together.saturating_sub(1).min(2)) * 2;
            let host_name = fusion_display_name(&session.run.catalog, &session.run.board[i].card_id);
            (
                session.run.board[i].is_grafted(),
                crest,
                label,
                hold_bonus,
                host_name,
            )
        })
        .collect();
    let discover_title: Option<String> = pending_discover.as_ref().map(|disc| match &disc.source {
        DiscoverSource::GoldenTriple { card_id } => format!(
            "★ GOLDEN TRIPLE ({}) — Discover Tier {} (Pick 1 of 3)",
            fusion_display_name(&session.run.catalog, card_id),
            disc.target_tier
        ),
        DiscoverSource::TrueFusion { fusion_id } => format!(
            "★ TRUE FUSION ({}) — Discover Tier {} (Pick 1 of 3)",
            fusion_display_name(&session.run.catalog, fusion_id),
            disc.target_tier
        ),
    });
    let shop_frozen: Vec<Option<bool>> = session
        .run
        .shop
        .iter()
        .map(|o| o.as_ref().map(|s| s.frozen))
        .collect();
    let board_auras: Vec<UnitAuras> = session
        .run
        .board
        .iter()
        .map(CoreUnit::total_shop_auras)
        .collect();
    let prep_team_auras = session.prep_team_auras();
    let playback = session.playback.clone();
    let combat_you_team_auras = playback
        .as_ref()
        .map(|pb| pb.team_auras_for(CombatSide::You, &session.run))
        .unwrap_or_default();
    let combat_enemy_team_auras = playback
        .as_ref()
        .map(|pb| pb.team_auras_for(CombatSide::Enemy, &session.run))
        .unwrap_or_default();

    commands.entity(root_ent).with_children(|root| {
        // -------------------------------------------------------------------
        // 1. Clean Top Whisper HUD Bar (ZERO dev caption line!)
        // -------------------------------------------------------------------
        root.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(24.0),
            top: Val::Px(10.0),
            right: Val::Px(24.0),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|bar| {
            bar.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(14.0),
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(7.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(7.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|stats| {
                let tier_rom = match tier {
                    1 => "I",
                    2 => "II",
                    3 => "III",
                    _ => "IV",
                };
                let hearts: String = "♥ ".repeat(usize::from(lives)).trim_end().to_string();

                spawn_sym_text(
                    stats,
                    &format!("Round {round} / {CORE_MAX_ROUNDS}"),
                    &fonts,
                    16.5,
                    PARCHMENT,
                    true,
                );
                spawn_sym_text(stats, "·", &fonts, 15.0, MUTED, true);
                spawn_sym_text(
                    stats,
                    &format!("Tier {tier_rom}"),
                    &fonts,
                    16.0,
                    COBALT,
                    true,
                );
                if let Some((nt, nr)) = core_next_tier_unlock(round) {
                    let next_rom = match nt {
                        2 => "II",
                        3 => "III",
                        _ => "IV",
                    };
                    spawn_sym_text(
                        stats,
                        &format!("· Tier {next_rom} at R{nr}"),
                        &fonts,
                        13.0,
                        MUTED,
                        false,
                    );
                }
                spawn_sym_text(stats, "·", &fonts, 15.0, MUTED, true);
                spawn_sym_text(stats, &format!("{gold}g"), &fonts, 17.5, BRASS_HI, true);
                spawn_sym_text(stats, "·", &fonts, 15.0, MUTED, true);
                spawn_sym_text(stats, &hearts, &fonts, 16.5, CRIMSON, true);
                spawn_sym_text(stats, "·", &fonts, 15.0, MUTED, true);
                spawn_sym_text(
                    stats,
                    &format!("Board {board_len}/{CORE_BOARD_SLOTS} · Hand {hand_len}/{CORE_HAND_SLOTS}"),
                    &fonts,
                    14.0,
                    MUTED,
                    true,
                );
            });

            bar.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|right| {
                let toggle_label = if champ_open {
                    "▲ Close Champion (Tab)".to_string()
                } else {
                    format!("★ Champion: {}  ▼", champ.title)
                };
                spawn_action_btn(
                    right,
                    &fonts,
                    &toggle_label,
                    CoreButton::ToggleChampionOverlay,
                    if champ_open { BTN_FUSE_BG } else { BTN_PRIMARY_BG },
                    BRASS_HI,
                    BRASS_HI,
                    14.5,
                );
                spawn_action_btn(
                    right,
                    &fonts,
                    "New Run (R)",
                    CoreButton::NewRun,
                    PANEL_BG,
                    BRASS_DIM,
                    PARCHMENT,
                    14.0,
                );
            });
        });

        // Subtle centered ephemeral toast tucked cleanly inside the open center of the Top HUD Bar
        // (ZERO overlap with Shop cards!)
        if !champ_visible
            && let Some(msg) = toast
        {
            root.spawn((
                GlobalZIndex(22),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(690.0),
                    top: Val::Px(13.0),
                    width: Val::Px(740.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ))
            .with_children(|wrap| {
                wrap.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(5.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(PANEL_BG),
                    BorderColor::all(BRASS),
                ))
                .with_children(|t| {
                    spawn_sym_text(t, &msg, &fonts, 14.0, BRASS_HI, true);
                });
            });
        }

        // -------------------------------------------------------------------
        // 2. Prep Mode Controls, Graft Pockets, Reorder Cues & Anchored Actions
        // -------------------------------------------------------------------
        if stage == CoreStage::Prep {
            // Compact Shop Buy / Freeze pills tucked directly under each enlarged Shop card (height ~25px)
            let shop_len = shop_frozen.len();
            let shop_pill_top = SHOP_ROW_Y + card_half_h(PREP_SCALE) + 3.0;
            for (i, frozen_opt) in shop_frozen.iter().enumerate() {
                let Some(&is_frozen) = frozen_opt.as_ref() else {
                    continue;
                };
                let (sx, _) = shop_slot_layout(shop_len, i);
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(sx - 82.0),
                    top: Val::Px(shop_pill_top),
                    width: Val::Px(164.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Button,
                        CoreActionButton(CoreButton::BuyShop(i)),
                        Node {
                            padding: UiRect::axes(Val::Px(11.0), Val::Px(4.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(5.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(BTN_PRIMARY_BG),
                        BorderColor::all(BRASS),
                    ))
                    .with_children(|b| {
                        spawn_sym_text(b, &format!("Buy {CORE_BUY_COST}g"), &fonts, 12.5, BRASS_HI, true);
                    });
                    row.spawn((
                        Button,
                        CoreActionButton(CoreButton::ToggleFreezeSlot(i)),
                        Node {
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(5.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(if is_frozen {
                            Color::srgba(0.14, 0.28, 0.44, 0.96)
                        } else {
                            BTN_BG
                        }),
                        BorderColor::all(if is_frozen { COBALT } else { BRASS_DIM }),
                    ))
                    .with_children(|b| {
                        spawn_sym_text(
                            b,
                            if is_frozen { "❄" } else { "Freeze" },
                            &fonts,
                            12.0,
                            if is_frozen { COBALT } else { MUTED },
                            true,
                        );
                    });
                });
            }

            // Right-flank Shop & Fight controls (cleanly aligned right of Slot 5)
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(RIGHT_COL_X),
                top: Val::Px(148.0),
                width: Val::Px(RIGHT_COL_W),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|col| {
                spawn_action_btn(
                    col,
                    &fonts,
                    &format!("Reroll ({CORE_REROLL_COST}g)"),
                    CoreButton::Reroll,
                    BTN_BG,
                    BRASS_DIM,
                    PARCHMENT,
                    16.0,
                );
                spawn_action_btn(
                    col,
                    &fonts,
                    "Freeze All (0g)",
                    CoreButton::FreezeAll,
                    BTN_BG,
                    COBALT,
                    COBALT,
                    15.0,
                );
                let fight_label = if round >= CORE_MAX_ROUNDS {
                    "★ FIGHT CHAMPION!"
                } else {
                    "★ FIGHT! (Space)"
                };
                col.spawn((
                    Button,
                    CoreActionButton(CoreButton::Fight),
                    Node {
                        margin: UiRect::top(Val::Px(6.0)),
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(15.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(BTN_FUSE_BG),
                    BorderColor::all(BRASS_HI),
                ))
                .with_children(|b| {
                    spawn_sym_text(b, fight_label, &fonts, 19.0, BRASS_HI, true);
                });
                spawn_sym_text(
                    col,
                    "Right-click any card to zoom",
                    &fonts,
                    12.5,
                    DIM_TEXT,
                    false,
                );
            });

            // Minimal Slot 1 `★ CLASH` crest tucked cleanly below the desk brass midline!
            if drag_active.is_none() {
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(PREP_XS[0] - 68.0),
                    top: Val::Px(YOU_PREP_Y - card_half_h(PREP_SCALE) - 21.0),
                    width: Val::Px(136.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|h| {
                    spawn_sym_text(h, "★ CLASH FRONT", &fonts, 12.0, BRASS_HI, true);
                });
            }

            // Tucked ◈ Unit Auras + Fusion Crest button under each Board card
            let aura_top = YOU_PREP_Y + card_half_h(PREP_SCALE) + 4.0;
            for (i, auras) in board_auras.iter().enumerate() {
                let lx = PREP_XS[i.min(4)];
                spawn_tucked_auras(root, &fonts, auras, lx, aura_top, PREP_CARD_W + 8.0, None);
                let (_, ref crest, ref fname_opt, hold_bonus, _) = board_crest_names[i];
                let fname = fname_opt.as_deref().unwrap_or("Fusion");
                let hold_suffix = if hold_bonus > 0 {
                    format!(" (+{hold_bonus}/+{hold_bonus})")
                } else {
                    String::new()
                };
                let crest_top = if auras.has_any() {
                    aura_top + 28.0
                } else {
                    aura_top + 2.0
                };
                match crest {
                    FusionCrest::Ready { .. } => {
                        root.spawn((
                            GlobalZIndex(8),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(lx - 118.0),
                                top: Val::Px(crest_top),
                                width: Val::Px(236.0),
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                        ))
                        .with_children(|wrap| {
                            spawn_action_btn(
                                wrap,
                                &fonts,
                                &format!("★ Evolve {fname}{hold_suffix}"),
                                CoreButton::EvolveFusion(i),
                                BTN_FUSE_BG,
                                BRASS_HI,
                                BRASS_HI,
                                13.5,
                            );
                        });
                    }
                    FusionCrest::Dormant { .. } => {
                        // Hide dormant pill when this card's anchored action bar is open right underneath it
                        if selected != Some(Selection::Board(i)) {
                            root.spawn((
                                GlobalZIndex(7),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(lx - 106.0),
                                    top: Val::Px(crest_top),
                                    width: Val::Px(212.0),
                                    justify_content: JustifyContent::Center,
                                    padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(PANEL_BG),
                                BorderColor::all(BRASS_DIM),
                            ))
                            .with_children(|wrap| {
                                spawn_sym_text(
                                    wrap,
                                    &format!("◇ {fname} · 1 Battle"),
                                    &fonts,
                                    12.5,
                                    MUTED,
                                    true,
                                );
                            });
                        }
                    }
                    FusionCrest::None => {}
                }
            }

            // Left-flank ✦ Team Auras & Last Battle Chronicle pill
            spawn_team_flank(root, &fonts, &prep_team_auras, YOU_PREP_Y - 40.0, "");
            if let Some(ref last) = last_chronicle {
                let verdict = match last.outcome {
                    CombatOutcome::Victory => "Won",
                    CombatOutcome::Defeat => "Lost",
                    CombatOutcome::Draw => "Draw",
                };
                let turn_word = if last.turns == 1 { "turn" } else { "turns" };
                root.spawn((
                    GlobalZIndex(9),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(16.0),
                        bottom: Val::Px(24.0),
                        width: Val::Px(218.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        ..default()
                    },
                ))
                .with_children(|col| {
                    spawn_action_btn(
                        col,
                        &fonts,
                        &format!("Log (L) · {verdict} · {} {turn_word}", last.turns),
                        CoreButton::ToggleChronicleOverlay,
                        PANEL_BG,
                        BRASS_DIM,
                        PARCHMENT,
                        12.0,
                    );
                });
            }

            // Anchored Contextual Action Bar directly below the Selected Board card!
            if drag_active.is_none()
                && let Some(sel) = selected
            {
                match sel {
                    Selection::Board(idx) if idx < board_len => {
                        let (is_grafted, ref crest, ref fname_opt, hold_bonus, _) =
                            board_crest_names[idx];
                        let has_auras = board_auras[idx].has_any();
                        let has_ready_crest = matches!(crest, FusionCrest::Ready { .. });
                        let bar_top = aura_top
                            + if has_auras { 30.0 } else { 4.0 }
                            + if has_ready_crest { 34.0 } else { 0.0 };
                        let anchor_x = PREP_XS[idx.min(4)].clamp(290.0, 1340.0);
                        root.spawn((
                            GlobalZIndex(14),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(anchor_x - 260.0),
                                top: Val::Px(bar_top.min(826.0)),
                                width: Val::Px(520.0),
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::Center,
                                column_gap: Val::Px(8.0),
                                ..default()
                            },
                        ))
                        .with_children(|bar| {
                            if idx > 0 {
                                spawn_action_btn(
                                    bar,
                                    &fonts,
                                    "◀",
                                    CoreButton::MoveBoardLeft(idx),
                                    BTN_BG,
                                    BRASS_DIM,
                                    PARCHMENT,
                                    13.5,
                                );
                            }
                            if is_grafted {
                                spawn_action_btn(
                                    bar,
                                    &fonts,
                                    "⇄ Swap Host",
                                    CoreButton::SwapGraftHost(idx),
                                    BTN_PRIMARY_BG,
                                    BRASS_HI,
                                    BRASS_HI,
                                    13.5,
                                );
                                if hand_len >= CORE_HAND_SLOTS {
                                    bar.spawn((
                                        Node {
                                            padding: UiRect::axes(Val::Px(11.0), Val::Px(7.0)),
                                            border: UiRect::all(Val::Px(1.5)),
                                            border_radius: BorderRadius::all(Val::Px(6.0)),
                                            ..default()
                                        },
                                        BackgroundColor(DISABLED_BG),
                                        BorderColor::all(DISABLED_TEXT),
                                    ))
                                    .with_children(|b| {
                                        spawn_sym_text(
                                            b,
                                            "Ungraft (Hand Full)",
                                            &fonts,
                                            13.0,
                                            DISABLED_TEXT,
                                            true,
                                        );
                                    });
                                } else {
                                    spawn_action_btn(
                                        bar,
                                        &fonts,
                                        "Ungraft 0g",
                                        CoreButton::UngraftBoard(idx),
                                        BTN_BG,
                                        EMERALD,
                                        EMERALD,
                                        13.5,
                                    );
                                }
                                if matches!(crest, FusionCrest::Ready { .. }) {
                                    let fname = fname_opt.as_deref().unwrap_or("Fusion");
                                    let bonus = if hold_bonus > 0 {
                                        format!(" +{hold_bonus}/+{hold_bonus}")
                                    } else {
                                        String::new()
                                    };
                                    spawn_action_btn(
                                        bar,
                                        &fonts,
                                        &format!("★ Evolve {fname}{bonus}"),
                                        CoreButton::EvolveFusion(idx),
                                        BTN_FUSE_BG,
                                        BRASS_HI,
                                        BRASS_HI,
                                        13.5,
                                    );
                                }
                            } else {
                                spawn_action_btn(
                                    bar,
                                    &fonts,
                                    "To Hand",
                                    CoreButton::ReturnBoardToHand(idx),
                                    BTN_BG,
                                    BRASS_DIM,
                                    PARCHMENT,
                                    13.0,
                                );
                            }
                            let sell_val = if is_grafted {
                                CORE_SELL_GRAFTED_VALUE
                            } else {
                                CORE_SELL_VALUE
                            };
                            spawn_action_btn(
                                bar,
                                &fonts,
                                &format!("Sell +{sell_val}g"),
                                CoreButton::SellBoard(idx),
                                BTN_BG,
                                CRIMSON,
                                CRIMSON,
                                13.0,
                            );
                            if idx + 1 < board_len {
                                spawn_action_btn(
                                    bar,
                                    &fonts,
                                    "▶",
                                    CoreButton::MoveBoardRight(idx),
                                    BTN_BG,
                                    BRASS_DIM,
                                    PARCHMENT,
                                    13.5,
                                );
                            }
                        });
                    }
                    Selection::Hand(idx) if idx < hand_len => {
                        let (hpos, _, _) = hand_slot_layout(hand_len, idx);
                        root.spawn((
                            GlobalZIndex(14),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px((hpos.x - 90.0).clamp(220.0, 1520.0)),
                                top: Val::Px(798.0),
                                width: Val::Px(180.0),
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                        ))
                        .with_children(|bar| {
                            spawn_action_btn(
                                bar,
                                &fonts,
                                &format!("Sell +{CORE_SELL_VALUE}g"),
                                CoreButton::SellHand(idx),
                                BTN_BG,
                                CRIMSON,
                                CRIMSON,
                                13.0,
                            );
                        });
                    }
                    _ => {}
                }
            }

            // ---------------------------------------------------------------
            // Unambiguous Drag Intent Cues:
            // (a) Dedicated Upper Graft Pockets above eligible hosts
            // (b) Vertical Brass Reorder / Deploy Insertion Bar
            // (c) Fixed Top-Center Graft Preview Strip (ZERO overlap!)
            // (d) Right-Flank Sell Drop Zone
            // ---------------------------------------------------------------
            for p in &graft_pockets {
                let r = graft_pocket_rect(p.slot);
                if !p.expanded {
                    // Restrained thin brass crown hairline on non-focused eligible hosts (zero visual noise!)
                    root.spawn((
                        GlobalZIndex(36),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(r.0 + 24.0),
                            top: Val::Px(r.3 - 6.0),
                            width: Val::Px((r.2 - r.0) - 48.0),
                            height: Val::Px(4.0),
                            border_radius: BorderRadius::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(BRASS_DIM),
                    ));
                    continue;
                }
                let (bg, border, txt_col, label) = if p.already_grafted {
                    (
                        Color::srgba(0.28, 0.07, 0.06, 0.96),
                        CRIMSON,
                        CRIMSON,
                        "Already Grafted".to_string(),
                    )
                } else if let Some(ref fname) = p.resonant_fusion {
                    (
                        if p.active_hover {
                            Color::srgba(0.42, 0.28, 0.07, 0.98)
                        } else {
                            Color::srgba(0.24, 0.17, 0.06, 0.92)
                        },
                        BRASS_HI,
                        BRASS_HI,
                        if p.active_hover {
                            format!("★ DROP → {fname}")
                        } else {
                            format!("★ GRAFT · {fname}")
                        },
                    )
                } else {
                    (
                        if p.active_hover {
                            Color::srgba(0.26, 0.20, 0.10, 0.97)
                        } else {
                            Color::srgba(0.10, 0.08, 0.06, 0.88)
                        },
                        if p.active_hover { BRASS_HI } else { BRASS },
                        if p.active_hover { BRASS_HI } else { PARCHMENT },
                        if p.active_hover {
                            "◆ DROP TO GRAFT".to_string()
                        } else {
                            format!("◆ GRAFT ONTO {}", p.host_name)
                        },
                    )
                };
                root.spawn((
                    GlobalZIndex(38),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(r.0),
                        top: Val::Px(r.1 + 4.0),
                        width: Val::Px(r.2 - r.0),
                        height: Val::Px(32.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(if p.active_hover { 2.5 } else { 1.5 })),
                        border_radius: BorderRadius::all(Val::Px(7.0)),
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(border),
                ))
                .with_children(|pill| {
                    spawn_sym_text(pill, &label, &fonts, 12.0, txt_col, true);
                });
            }

            // Reorder / Deploy vertical brass insertion bar + Unified Fixed Drag Intent Strip (`y = 812`)
            // so pills NEVER collide with tucked `◈` Aura chips or `★ Evolve` buttons!
            if let Some(intent) = drag_intent {
                match intent {
                    DragIntent::BoardReorder { to } => {
                        let bar_x = board_insertion_bar_x(to, board_len);
                        root.spawn((
                            GlobalZIndex(39),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(bar_x - 2.5),
                                top: Val::Px(YOU_PREP_Y - PREP_CARD_H * 0.44),
                                width: Val::Px(5.0),
                                height: Val::Px(PREP_CARD_H * 0.88),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            },
                            BackgroundColor(BRASS_HI),
                        ));
                        root.spawn((
                            GlobalZIndex(46),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(640.0),
                                top: Val::Px(810.0),
                                width: Val::Px(640.0),
                                padding: UiRect::axes(Val::Px(16.0), Val::Px(7.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(2.0)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(OVERLAY_BG),
                            BorderColor::all(BRASS_HI),
                        ))
                        .with_children(|strip| {
                            spawn_sym_text(
                                strip,
                                &format!("↔ REORDER → Slot {}  (push above a card's crown to Graft)", to + 1),
                                &fonts,
                                14.0,
                                BRASS_HI,
                                true,
                            );
                        });
                    }
                    DragIntent::HandDeploy { at } => {
                        let bar_x = board_insertion_bar_x(at, board_len + 1);
                        root.spawn((
                            GlobalZIndex(39),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(bar_x - 2.5),
                                top: Val::Px(YOU_PREP_Y - PREP_CARD_H * 0.44),
                                width: Val::Px(5.0),
                                height: Val::Px(PREP_CARD_H * 0.88),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            },
                            BackgroundColor(EMERALD),
                        ));
                        root.spawn((
                            GlobalZIndex(46),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(660.0),
                                top: Val::Px(810.0),
                                width: Val::Px(600.0),
                                padding: UiRect::axes(Val::Px(16.0), Val::Px(7.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(2.0)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(OVERLAY_BG),
                            BorderColor::all(EMERALD),
                        ))
                        .with_children(|strip| {
                            spawn_sym_text(
                                strip,
                                &format!("✦ DEPLOY → Slot {}", at + 1),
                                &fonts,
                                14.5,
                                EMERALD,
                                true,
                            );
                        });
                    }
                    DragIntent::HandSwapBoard { board_idx } if board_idx < board_len => {
                        let target_name = &board_crest_names[board_idx].4;
                        root.spawn((
                            GlobalZIndex(46),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(660.0),
                                top: Val::Px(810.0),
                                width: Val::Px(600.0),
                                padding: UiRect::axes(Val::Px(16.0), Val::Px(7.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(2.0)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(OVERLAY_BG),
                            BorderColor::all(COBALT),
                        ))
                        .with_children(|strip| {
                            spawn_sym_text(
                                strip,
                                &format!("⇄ SWAP Hand unit with {target_name} (Board 5/5 Full)"),
                                &fonts,
                                14.5,
                                COBALT,
                                true,
                            );
                        });
                    }
                    DragIntent::ReturnToHand => {
                        root.spawn((
                            GlobalZIndex(46),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(740.0),
                                top: Val::Px(810.0),
                                width: Val::Px(440.0),
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(OVERLAY_BG),
                            BorderColor::all(BRASS),
                        ))
                        .with_children(|strip| {
                            spawn_sym_text(strip, "▼ Return unit to Hand", &fonts, 14.0, PARCHMENT, true);
                        });
                    }
                    _ => {}
                }
            }

            // Fixed Graft Preview Strip cleanly below Board row (`y = 816`, ZERO overlap with Shop or Board!)
            if let Some(ref gs) = graft_strip {
                let border_col = if gs.already_grafted {
                    CRIMSON
                } else if gs.resonant_fusion.is_some() {
                    BRASS_HI
                } else {
                    color_accent(gs.graft_color)
                };
                root.spawn((
                    GlobalZIndex(46),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(460.0),
                        top: Val::Px(812.0),
                        width: Val::Px(980.0),
                        padding: UiRect::axes(Val::Px(18.0), Val::Px(8.0)),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(14.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(9.0)),
                        ..default()
                    },
                    BackgroundColor(OVERLAY_BG),
                    BorderColor::all(border_col),
                ))
                .with_children(|strip| {
                    spawn_sym_text(strip, "◆ GRAFT:", &fonts, 15.0, BRASS_HI, true);
                    spawn_sym_text(
                        strip,
                        &gs.host_name,
                        &fonts,
                        15.5,
                        color_accent(gs.host_color),
                        true,
                    );
                    spawn_sym_text(strip, "◆", &fonts, 14.0, BRASS_HI, true);
                    spawn_sym_text(
                        strip,
                        &gs.graft_name,
                        &fonts,
                        15.5,
                        color_accent(gs.graft_color),
                        true,
                    );
                    if gs.already_grafted {
                        spawn_sym_text(
                            strip,
                            "· Already Grafted (Ungraft first)",
                            &fonts,
                            14.5,
                            CRIMSON,
                            true,
                        );
                    } else {
                        spawn_sym_text(
                            strip,
                            &format!("· Summed {}/{} · 0g", gs.sum_pwr, gs.sum_hp),
                            &fonts,
                            15.0,
                            PARCHMENT,
                            true,
                        );
                        if let Some(ref fname) = gs.resonant_fusion {
                            spawn_sym_text(
                                strip,
                                &format!("· ★ Resonant → {fname} (1 battle)"),
                                &fonts,
                                14.5,
                                BRASS_HI,
                                true,
                            );
                        } else {
                            spawn_sym_text(
                                strip,
                                "· Both Ideas Active",
                                &fonts,
                                14.0,
                                EMERALD,
                                true,
                            );
                        }
                    }
                });
            }

            // Right-flank Drag-to-Sell Drop Zone (right next to Board for short effortless drag!)
            if let Some(sell_val) = drag_sell_value {
                let hot = drag_intent == Some(DragIntent::SellZone);
                root.spawn((
                    GlobalZIndex(40),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(SELL_ZONE_RECT.0),
                        top: Val::Px(SELL_ZONE_RECT.1),
                        width: Val::Px(SELL_ZONE_RECT.2 - SELL_ZONE_RECT.0),
                        height: Val::Px(SELL_ZONE_RECT.3 - SELL_ZONE_RECT.1),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(6.0),
                        border: UiRect::all(Val::Px(if hot { 2.5 } else { 1.5 })),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(if hot {
                        Color::srgba(0.32, 0.10, 0.08, 0.96)
                    } else {
                        PANEL_BG
                    }),
                    BorderColor::all(if hot { BRASS_HI } else { CRIMSON }),
                ))
                .with_children(|zone| {
                    spawn_sym_text(
                        zone,
                        &format!("Drop to Sell (+{sell_val}g)"),
                        &fonts,
                        17.0,
                        if hot { BRASS_HI } else { CRIMSON },
                        true,
                    );
                    spawn_sym_text(
                        zone,
                        if sell_val >= CORE_SELL_GRAFTED_VALUE {
                            "Grafted Refund"
                        } else {
                            "Unit Refund"
                        },
                        &fonts,
                        13.0,
                        MUTED,
                        false,
                    );
                });
            }
        }

        // -------------------------------------------------------------------
        // 3. Combat Mode: Clean Seam, Tucked Auras, Curved Projectiles,
        //    Bold Floating Numbers & Bottom Archival Battle Chronicle!
        // -------------------------------------------------------------------
        if stage == CoreStage::Combat
            && let Some(ref pb) = playback
        {
            let max_len = pb.you.len().max(pb.enemy.len());

            // Tucked ◈ Unit Auras: Enemy ABOVE card, You BELOW card (never touches clash seam!)
            for (i, snap) in pb.enemy.iter().enumerate() {
                let (x, sc) = combat_slot_layout(max_len, i);
                let (off, _, _, _) = pb.kinetic_pose_for(CombatSide::Enemy, snap.uid, i, sc);
                let chip_y = combat_aura_chip_y(CombatSide::Enemy, ENEMY_COMBAT_Y + off.y, sc);
                let hl = pb
                    .aura_pulses
                    .get(&(CombatSide::Enemy, snap.uid))
                    .map(|(a, _)| *a);
                spawn_tucked_auras(
                    root,
                    &fonts,
                    &snap.auras,
                    x + off.x,
                    chip_y,
                    (LANE_W * sc + 16.0).min(244.0),
                    hl,
                );
            }
            for (i, snap) in pb.you.iter().enumerate() {
                let (x, sc) = combat_slot_layout(max_len, i);
                let (off, _, _, _) = pb.kinetic_pose_for(CombatSide::You, snap.uid, i, sc);
                let chip_y = combat_aura_chip_y(CombatSide::You, YOU_COMBAT_Y + off.y, sc);
                let hl = pb
                    .aura_pulses
                    .get(&(CombatSide::You, snap.uid))
                    .map(|(a, _)| *a);
                spawn_tucked_auras(
                    root,
                    &fonts,
                    &snap.auras,
                    x + off.x,
                    chip_y,
                    (LANE_W * sc + 16.0).min(244.0),
                    hl,
                );
            }

            // Crisp Slot-1 `★ CLASH` impact chip ONLY (no 1060px duplicate midline bar!)
            if let Some(ref badge_txt) = pb.clash_badge
                && !pb.you.is_empty()
                && !pb.enemy.is_empty()
            {
                let (x0, sc) = combat_slot_layout(max_len, 0);
                let (eoff, _, _, _) = pb.kinetic_pose_for(CombatSide::Enemy, pb.enemy[0].uid, 0, sc);
                let (yoff, _, _, _) = pb.kinetic_pose_for(CombatSide::You, pb.you[0].uid, 0, sc);
                let seam_y = combat_clash_seam_y(ENEMY_COMBAT_Y + eoff.y, YOU_COMBAT_Y + yoff.y, sc);
                root.spawn((
                    GlobalZIndex(16),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(x0 - 114.0),
                        top: Val::Px(seam_y - 16.0),
                        width: Val::Px(228.0),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(7.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.24, 0.08, 0.05, 0.97)),
                    BorderColor::all(BRASS_HI),
                ))
                .with_children(|b| {
                    spawn_sym_text(b, badge_txt, &fonts, 14.0, BRASS_HI, true);
                });
            }

            // Animated Curved Bézier Projectile Dart starting from facing card edges (NEVER covers card text!)
            if let Some(ref proj) = pb.active_projectile
                && proj.active
                && let (Some((spos, ssc)), Some((tpos, tsc))) = (
                    pb.live_unit_pos(proj.source_side, proj.source_uid),
                    pb.live_unit_pos(proj.target_side, proj.target_uid),
                )
            {
                let s_dir = match proj.source_side {
                    CombatSide::You => -1.0,
                    CombatSide::Enemy => 1.0,
                };
                let t_dir = match proj.target_side {
                    CombatSide::You => -1.0,
                    CombatSide::Enemy => 1.0,
                };
                let edge_src = spos + Vec2::new(0.0, s_dir * card_half_h(ssc) * 0.96);
                let edge_dst = tpos + Vec2::new(0.0, t_dir * card_half_h(tsc) * 0.96);
                let p_head = projectile_arc_point(edge_src, edge_dst, proj.progress);
                // 6-bead tapered comet wake along ~40% of the curved Bézier arc + dark-rimmed bolt head
                for tail_i in (1..=6).rev() {
                    let frac = (proj.progress - tail_i as f32 * 0.068).max(0.0);
                    if frac <= 0.001 && proj.progress < 0.06 {
                        continue;
                    }
                    let p = projectile_arc_point(edge_src, edge_dst, frac);
                    let size = (19.0 - tail_i as f32 * 2.2).max(5.5);
                    let alpha = (0.72 - tail_i as f32 * 0.095).max(0.16);
                    let t_warm = (tail_i as f32 - 1.0) / 5.0;
                    let col = Color::srgba(
                        0.98,
                        0.78 - 0.36 * t_warm,
                        0.32 - 0.14 * t_warm,
                        alpha,
                    );
                    root.spawn((
                        GlobalZIndex(18),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(p.x - size * 0.5),
                            top: Val::Px(p.y - size * 0.5),
                            width: Val::Px(size),
                            height: Val::Px(size),
                            border_radius: BorderRadius::all(Val::Px(size * 0.5)),
                            ..default()
                        },
                        BackgroundColor(col),
                    ));
                }
                root.spawn((
                    GlobalZIndex(19),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(p_head.x - 14.0),
                        top: Val::Px(p_head.y - 14.0),
                        width: Val::Px(28.0),
                        height: Val::Px(28.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.5)),
                        border_radius: BorderRadius::all(Val::Px(14.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.20, 0.06, 0.03, 0.96)),
                    BorderColor::all(BRASS_HI),
                ))
                .with_children(|core| {
                    spawn_sym_text(core, "✦", &fonts, 16.0, BRASS_HI, true);
                });
            }

            // Bold, High-Contrast Floating Combat Numbers (tracking live animated card position!)
            for pop in &pb.popups {
                let alpha = pop.current_alpha();
                if alpha <= 0.02 {
                    continue;
                }
                let live_anchor = pop
                    .anchor_uid
                    .and_then(|(s, uid)| {
                        pb.live_unit_pos(s, uid)
                            .map(|(lp, sc)| Vec2::new(lp.x, lp.y - card_half_h(sc) * 0.42))
                    })
                    .unwrap_or(pop.pos);
                let rise = 56.0 * combat_anim::ease_out_cubic(pop.progress());
                let p = live_anchor + pop.stagger_offset + Vec2::new(0.0, -rise);
                let sc = pop.current_scale();
                let (bg, border, fg, base_sz) = match pop.style {
                    PopupStyle::Damage => (
                        Color::srgba(0.14, 0.04, 0.03, 0.94 * alpha),
                        Color::srgba(0.94, 0.32, 0.26, alpha),
                        Color::srgba(1.0, 0.42, 0.34, alpha),
                        if pop.big { 36.0 } else { 30.0 },
                    ),
                    PopupStyle::LethalDamage => (
                        Color::srgba(0.24, 0.04, 0.04, 0.98 * alpha),
                        Color::srgba(0.98, 0.86, 0.56, alpha),
                        Color::srgba(1.0, 0.36, 0.28, alpha),
                        38.0,
                    ),
                    PopupStyle::ShieldBlock => (
                        Color::srgba(0.16, 0.12, 0.05, 0.95 * alpha),
                        Color::srgba(0.98, 0.86, 0.56, alpha),
                        Color::srgba(0.98, 0.86, 0.56, alpha),
                        22.0,
                    ),
                    PopupStyle::Buff => (
                        Color::srgba(0.05, 0.16, 0.09, 0.95 * alpha),
                        Color::srgba(0.36, 0.88, 0.56, alpha),
                        Color::srgba(0.46, 0.96, 0.64, alpha),
                        24.0,
                    ),
                    PopupStyle::Summon => (
                        Color::srgba(0.06, 0.16, 0.10, 0.95 * alpha),
                        Color::srgba(0.36, 0.86, 0.56, alpha),
                        Color::srgba(0.68, 0.96, 0.76, alpha),
                        20.0,
                    ),
                    PopupStyle::Info => (
                        Color::srgba(0.06, 0.10, 0.18, 0.95 * alpha),
                        Color::srgba(0.38, 0.72, 0.96, alpha),
                        Color::srgba(0.68, 0.86, 1.0, alpha),
                        20.0,
                    ),
                };
                let font_sz = (base_sz * sc).clamp(16.0, 46.0);
                let pill_w = (pop.text.chars().count() as f32 * font_sz * 0.62 + 28.0).max(86.0);
                root.spawn((
                    GlobalZIndex(20),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(p.x - pill_w * 0.5),
                        top: Val::Px(p.y - font_sz * 0.65),
                        width: Val::Px(pill_w),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(border),
                ))
                .with_children(|badge| {
                    spawn_sym_text(badge, &pop.text, &fonts, font_sz, fg, true);
                });
            }

            // Left-flank ✦ Team Auras (compact so zero overlap even at 7 slots!)
            spawn_team_flank(root, &fonts, &combat_enemy_team_auras, ENEMY_COMBAT_Y - 36.0, "ENEMY");
            spawn_team_flank(root, &fonts, &combat_you_team_auras, YOU_COMBAT_Y - 36.0, "YOU");

            // ---------------------------------------------------------------
            // Bottom Archival Battle Chronicle Inlay (`y = 886..1068`)
            // Translucent obsidian groove with single thin 1px BRASS_DIM top hairline
            // ---------------------------------------------------------------
            root.spawn((
                GlobalZIndex(14),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(24.0),
                    top: Val::Px(CHRONICLE_TOP),
                    width: Val::Px(DESIGN_W - 48.0),
                    height: Val::Px(CHRONICLE_BOTTOM - CHRONICLE_TOP),
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Stretch,
                    border: UiRect::top(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(CHRONICLE_BG),
                BorderColor::all(BRASS_DIM),
            ))
            .with_children(|strip| {
                // Left column: Archival Battle Log rows (latest 4 turns, active beat bright!)
                strip
                    .spawn(Node {
                        width: Val::Px(1390.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        overflow: Overflow::clip(),
                        ..default()
                    })
                    .with_children(|log_col| {
                        // Subtle header line inside ledger
                        log_col
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(12.0),
                                ..default()
                            })
                            .with_children(|lh| {
                                let title = if pb.is_champion {
                                    format!("★ CHAMPION CHRONICLE · {}", pb.opponent_label)
                                } else {
                                    format!("BATTLE CHRONICLE · {}", pb.opponent_label)
                                };
                                spawn_sym_text(lh, &title, &fonts, 13.5, BRASS_HI, true);
                                spawn_sym_text(
                                    lh,
                                    &format!(
                                        "Turn {} · You {}/{MAX_COMBAT_SLOTS} · Enemy {}/{MAX_COMBAT_SLOTS}",
                                        pb.current_turn.max(1),
                                        pb.you.len(),
                                        pb.enemy.len()
                                    ),
                                    &fonts,
                                    13.0,
                                    MUTED,
                                    false,
                                );
                                if pb.paused && !pb.finished {
                                    spawn_sym_text(lh, "· PAUSED", &fonts, 13.0, COBALT, true);
                                }
                            });

                        let (start_i, end_i) =
                            fit_chronicle_window(&pb.chronicle, pb.chronicle.len(), 134.0, 122, 22.0, 5.0);
                        if start_i >= end_i {
                            spawn_sym_text(
                                log_col,
                                "Formations locked — Start of Battle resolving…",
                                &fonts,
                                15.0,
                                MUTED,
                                false,
                            );
                        } else {
                            let last_i = end_i - 1;
                            let mut prev_turn: Option<u32> = None;
                            for (idx, entry) in pb.chronicle[start_i..end_i].iter().enumerate() {
                                let abs_i = start_i + idx;
                                let is_latest = abs_i == last_i;
                                let turn_lbl = if prev_turn == Some(entry.turn) {
                                    String::new()
                                } else if entry.turn == 0 {
                                    "START".to_string()
                                } else {
                                    format!("T{}", entry.turn)
                                };
                                prev_turn = Some(entry.turn);
                                log_col
                                    .spawn(Node {
                                        width: Val::Px(1380.0),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::FlexStart,
                                        column_gap: Val::Px(10.0),
                                        ..default()
                                    })
                                    .with_children(|r| {
                                        r.spawn(Node {
                                            width: Val::Px(54.0),
                                            flex_shrink: 0.0,
                                            ..default()
                                        })
                                        .with_children(|tbox| {
                                            spawn_sym_text(
                                                tbox,
                                                &turn_lbl,
                                                &fonts,
                                                13.5,
                                                if is_latest { BRASS_HI } else { DIM_TEXT },
                                                true,
                                            );
                                        });
                                        r.spawn(Node {
                                            width: Val::Px(1310.0),
                                            ..default()
                                        })
                                        .with_children(|body| {
                                            spawn_chronicle_spans(
                                                body,
                                                &entry.segments,
                                                &fonts,
                                                14.5,
                                                is_latest,
                                                !is_latest,
                                            );
                                        });
                                    });
                            }
                        }
                    });

                // Right column: Clean Combat Pacing Controls (`⏸/▶`, `Step`, `1×/2×`, `Log`, `Skip/Continue`)
                strip
                    .spawn(Node {
                        width: Val::Px(424.0),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::FlexEnd,
                        row_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|ctrl| {
                        ctrl.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|row1| {
                            if !pb.finished {
                                spawn_action_btn(
                                    row1,
                                    &fonts,
                                    if pb.paused { "▶ Play" } else { "|| Pause" },
                                    CoreButton::ToggleCombatPause,
                                    BTN_BG,
                                    if pb.paused { COBALT } else { BRASS_DIM },
                                    if pb.paused { COBALT } else { PARCHMENT },
                                    13.5,
                                );
                                spawn_action_btn(
                                    row1,
                                    &fonts,
                                    "Step",
                                    CoreButton::StepCombatBeat,
                                    BTN_BG,
                                    BRASS_DIM,
                                    PARCHMENT,
                                    13.5,
                                );
                                spawn_action_btn(
                                    row1,
                                    &fonts,
                                    if speed_2x { "2× Fast" } else { "1× Norm" },
                                    CoreButton::ToggleCombatSpeed,
                                    if speed_2x { BTN_PRIMARY_BG } else { BTN_BG },
                                    if speed_2x { BRASS_HI } else { BRASS_DIM },
                                    if speed_2x { BRASS_HI } else { PARCHMENT },
                                    13.5,
                                );
                            }
                            spawn_action_btn(
                                row1,
                                &fonts,
                                "Log (L)",
                                CoreButton::ToggleChronicleOverlay,
                                BTN_BG,
                                BRASS_DIM,
                                PARCHMENT,
                                13.5,
                            );
                        });

                        ctrl.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|row2| {
                            if pb.finished {
                                spawn_action_btn(
                                    row2,
                                    &fonts,
                                    "Continue → (Enter)",
                                    CoreButton::ContinueAfterCombat,
                                    BTN_FUSE_BG,
                                    BRASS_HI,
                                    BRASS_HI,
                                    16.5,
                                );
                            } else {
                                spawn_action_btn(
                                    row2,
                                    &fonts,
                                    "▶▶ Skip Battle",
                                    CoreButton::SkipCombat,
                                    BTN_BG,
                                    BRASS,
                                    PARCHMENT,
                                    14.5,
                                );
                            }
                        });
                    });
            });
        }

        // -------------------------------------------------------------------
        // 4. Full Scrollable Battle Chronicle History Overlay (`L` key / MouseWheel)
        // -------------------------------------------------------------------
        if chronicle_open {
            let entries: Vec<ChronicleEntry> = playback
                .as_ref()
                .map(|pb| pb.chronicle.clone())
                .or_else(|| last_chronicle.as_ref().map(|s| s.entries.clone()))
                .unwrap_or_default();
            let title = playback
                .as_ref()
                .map(|pb| format!("BATTLE CHRONICLE — {} ({} beats)", pb.opponent_label, entries.len()))
                .or_else(|| {
                    last_chronicle.as_ref().map(|s| {
                        format!(
                            "LAST BATTLE CHRONICLE — Round {} vs {} ({} beats)",
                            s.round,
                            s.opponent_label,
                            entries.len()
                        )
                    })
                })
                .unwrap_or_else(|| "BATTLE CHRONICLE".into());

            let max_scroll = max_chronicle_scroll(&entries, 736.0, 118, 24.0, 9.0);
            let scroll = chronicle_scroll.min(max_scroll);
            let end_idx = entries.len().saturating_sub(scroll);
            let (start_idx, end_idx) =
                fit_chronicle_window(&entries, end_idx, 736.0, 118, 24.0, 9.0);
            let range_hint = if entries.is_empty() {
                String::new()
            } else {
                format!(" · Beats {}–{} of {}", start_idx + 1, end_idx, entries.len())
            };
            let title = format!("{title}{range_hint}");

            root.spawn((
                GlobalZIndex(28),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(280.0),
                    top: Val::Px(90.0),
                    width: Val::Px(1360.0),
                    height: Val::Px(856.0),
                    padding: UiRect::all(Val::Px(24.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(OVERLAY_BG),
                BorderColor::all(BRASS_HI),
            ))
            .with_children(|sheet| {
                sheet
                    .spawn(Node {
                        width: Val::Px(1312.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|hdr| {
                        spawn_sym_text(hdr, &title, &fonts, 20.0, BRASS_HI, true);
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|btns| {
                            if start_idx > 0 {
                                spawn_action_btn(
                                    btns,
                                    &fonts,
                                    "▲ Older",
                                    CoreButton::ChronicleScrollUp,
                                    BTN_BG,
                                    BRASS_DIM,
                                    PARCHMENT,
                                    13.5,
                                );
                            }
                            if scroll > 0 {
                                spawn_action_btn(
                                    btns,
                                    &fonts,
                                    "▼ Newer",
                                    CoreButton::ChronicleScrollDown,
                                    BTN_BG,
                                    BRASS_DIM,
                                    PARCHMENT,
                                    13.5,
                                );
                            }
                            spawn_action_btn(
                                btns,
                                &fonts,
                                "Close (L / Esc)",
                                CoreButton::ToggleChronicleOverlay,
                                BTN_BG,
                                BRASS,
                                PARCHMENT,
                                14.0,
                            );
                        });
                    });

                for entry in &entries[start_idx..end_idx] {
                    let t_lbl = if entry.turn == 0 {
                        "START".to_string()
                    } else {
                        format!("T{}", entry.turn)
                    };
                    sheet
                        .spawn(Node {
                            width: Val::Px(1308.0),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::FlexStart,
                            column_gap: Val::Px(12.0),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(Node {
                                width: Val::Px(58.0),
                                flex_shrink: 0.0,
                                ..default()
                            })
                            .with_children(|t| {
                                spawn_sym_text(t, &t_lbl, &fonts, 13.5, BRASS, true);
                            });
                            row.spawn(Node {
                                width: Val::Px(1232.0),
                                ..default()
                            })
                            .with_children(|body| {
                                spawn_chronicle_spans(
                                    body,
                                    &entry.segments,
                                    &fonts,
                                    14.5,
                                    false,
                                    false,
                                );
                            });
                        });
                }
            });
        }

        // -------------------------------------------------------------------
        // 5. Opaque Today's Champion Top Slide-Down Overlay (single toggle, clickable Zoom!)
        // -------------------------------------------------------------------
        if champ_visible {
            let drawer_top = -500.0 + (62.0 + 500.0) * champ_slide;
            root.spawn((
                GlobalZIndex(24),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(80.0),
                    top: Val::Px(drawer_top),
                    width: Val::Px(1760.0),
                    padding: UiRect::all(Val::Px(22.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(OVERLAY_BG),
                BorderColor::all(BRASS_HI),
            ))
            .with_children(|drawer| {
                drawer
                    .spawn(Node {
                        width: Val::Px(1716.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            row_gap: Val::Px(3.0),
                            ..default()
                        })
                        .with_children(|titles| {
                            spawn_sym_text(
                                titles,
                                &format!("★ TODAY'S CHAMPION — {} (Round 12)", champ.title),
                                &fonts,
                                22.0,
                                BRASS_HI,
                                true,
                            );
                            spawn_sym_text(
                                titles,
                                &format!("{} · Click any Champion card to zoom in", champ.tagline),
                                &fonts,
                                14.5,
                                MUTED,
                                false,
                            );
                        });
                    });

                drawer
                    .spawn(Node {
                        width: Val::Px(1716.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceEvenly,
                        align_items: AlignItems::FlexStart,
                        column_gap: Val::Px(18.0),
                        ..default()
                    })
                    .with_children(|row| {
                        for (i, tex) in champ_textures.iter().enumerate() {
                            let spec = &champ.units[i];
                            row.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|card_col| {
                                let slot_lbl = if i == 0 {
                                    "Slot 1 · ★ CLASH".to_string()
                                } else {
                                    format!("Slot {}", i + 1)
                                };
                                spawn_sym_text(
                                    card_col,
                                    &slot_lbl,
                                    &fonts,
                                    13.0,
                                    if i == 0 { BRASS_HI } else { MUTED },
                                    true,
                                );
                                card_col
                                    .spawn((
                                        Button,
                                        CoreActionButton(CoreButton::InspectChampionCard(i)),
                                        ImageNode::new(tex.clone()),
                                        Node {
                                            width: Val::Px(252.0),
                                            height: Val::Px(353.0),
                                            ..default()
                                        },
                                    ));
                                let tag = if let Some(ref gn) = spec.graft_name {
                                    format!("{} ◆ {}", spec.name, gn)
                                } else {
                                    spec.name.clone()
                                };
                                spawn_sym_text(card_col, &tag, &fonts, 14.0, PARCHMENT, true);
                            });
                        }
                    });
            });
        }

        // -------------------------------------------------------------------
        // 6. Discover Pick-1-of-3 Modal Overlay (Golden Triple / True Fusion)
        // -------------------------------------------------------------------
        if let Some(ref title) = discover_title {
            root.spawn((
                GlobalZIndex(30),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(280.0),
                    top: Val::Px(124.0),
                    width: Val::Px(1360.0),
                    padding: UiRect::all(Val::Px(26.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(18.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(14.0)),
                    ..default()
                },
                BackgroundColor(OVERLAY_BG),
                BorderColor::all(BRASS_HI),
            ))
            .with_children(|modal| {
                spawn_sym_text(modal, title, &fonts, 23.0, BRASS_HI, true);

                modal
                    .spawn(Node {
                        width: Val::Px(1280.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceEvenly,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(28.0),
                        ..default()
                    })
                    .with_children(|row| {
                        for (idx, (name, tex)) in discover_textures.iter().enumerate() {
                            row.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(10.0),
                                ..default()
                            })
                            .with_children(|col| {
                                col.spawn((
                                    Button,
                                    CoreActionButton(CoreButton::InspectDiscoverCard(idx)),
                                    ImageNode::new(tex.clone()),
                                    Node {
                                        width: Val::Px(276.0),
                                        height: Val::Px(386.0),
                                        ..default()
                                    },
                                ));
                                spawn_action_btn(
                                    col,
                                    &fonts,
                                    &format!("Pick {name}"),
                                    CoreButton::PickDiscover(idx),
                                    BTN_FUSE_BG,
                                    BRASS_HI,
                                    BRASS_HI,
                                    16.5,
                                );
                            });
                        }
                    });
            });
        }

        // -------------------------------------------------------------------
        // 7. Run Over Banner
        // -------------------------------------------------------------------
        if stage == CoreStage::RunOver {
            root.spawn((
                GlobalZIndex(25),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(540.0),
                    top: Val::Px(310.0),
                    width: Val::Px(840.0),
                    padding: UiRect::all(Val::Px(28.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(OVERLAY_BG),
                BorderColor::all(BRASS_HI),
            ))
            .with_children(|card| {
                let heading = if session.run.status == CoreRunStatus::ChampionVictory {
                    "★ CHAMPION DEFEATED — RUN VICTORY!"
                } else {
                    "RUN ENDED — 0 LIVES REMAINING"
                };
                let summary = format!(
                    "Round {round} / {CORE_MAX_ROUNDS}  ·  {}W – {}D – {}L  ·  Champion: {}",
                    session.run.wins, session.run.draws, session.run.losses, champ.title
                );
                spawn_sym_text(card, heading, &fonts, 26.0, BRASS_HI, true);
                spawn_sym_text(card, &summary, &fonts, 16.0, PARCHMENT, false);
                spawn_action_btn(
                    card,
                    &fonts,
                    "Start New 12-Round Run (R)",
                    CoreButton::NewRun,
                    BTN_FUSE_BG,
                    BRASS_HI,
                    BRASS_HI,
                    17.0,
                );
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Expanded Deterministic Walk (`--core-walk <dir>`) Covering Every Council State
// ---------------------------------------------------------------------------

#[derive(Resource)]
struct CoreWalkRunner {
    output_dir: PathBuf,
    step: usize,
    wait: u32,
    frame_dts_ms: Vec<f32>,
    warmup_frames: u32,
    held_discover: Option<crate::core_run::PendingDiscover>,
}

impl CoreWalkRunner {
    fn new(output_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&output_dir);
        Self {
            output_dir,
            step: 0,
            wait: 36,
            frame_dts_ms: Vec::with_capacity(512),
            warmup_frames: 12,
            held_discover: None,
        }
    }

    fn write_telemetry(&self) {
        let mut sorted = self.frame_dts_ms.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let total_frames = sorted.len();
        let steady: Vec<f32> = sorted.iter().copied().filter(|&ms| ms <= 50.0).collect();
        let steady_n = steady.len().max(1);
        let steady_avg_ms: f32 = steady.iter().sum::<f32>() / steady_n as f32;
        let steady_fps = if steady_avg_ms > 0.0 {
            1000.0 / steady_avg_ms
        } else {
            0.0
        };
        let p50_ms = sorted.get(total_frames / 2).copied().unwrap_or(0.0);
        let p95_steady_ms = steady
            .get(((steady.len() as f32 * 0.95) as usize).min(steady.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0);
        let min_ms = sorted.first().copied().unwrap_or(0.0);

        let json = format!(
            "{{\n  \"total_frames\": {total_frames},\n  \"steady_frames\": {},\n  \"steady_avg_ms\": {steady_avg_ms:.2},\n  \"steady_avg_fps\": {steady_fps:.1},\n  \"p50_ms\": {p50_ms:.2},\n  \"p95_steady_ms\": {p95_steady_ms:.2},\n  \"min_ms\": {min_ms:.2}\n}}\n",
            steady.len()
        );
        let _ = std::fs::write(self.output_dir.join("telemetry.json"), &json);
        info!(
            "CORE_WALK_TELEMETRY frames={total_frames} steady={} steady_avg_fps={steady_fps:.1} steady_avg_ms={steady_avg_ms:.2} p50_ms={p50_ms:.2} p95_steady_ms={p95_steady_ms:.2}",
            steady.len()
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn drive_core_walk(
    mut commands: Commands,
    mut runner: ResMut<CoreWalkRunner>,
    mut session: ResMut<CoreSession>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    if runner.warmup_frames > 0 {
        runner.warmup_frames -= 1;
    } else {
        let dt_ms = time.delta_secs() * 1000.0;
        if dt_ms > 0.0 && dt_ms < 5000.0 {
            runner.frame_dts_ms.push(dt_ms);
        }
    }

    if runner.wait > 0 {
        runner.wait -= 1;
        return;
    }

    match runner.step {
        // 01: Enlarged Prep Shop + 5-slot Board + 8/8 Fanned Hand (clean HUD, zero dev caption)
        0 => {
            session.run.jump_to_round(6);
            session.run.board.clear();
            session.run.hand.clear();

            let mut knight = session.run.alloc_unit("knight", false);
            knight.shop_auras.add(UnitAuraKind::Shield, 2);
            let mut squire = session.run.alloc_unit("squire", false);
            squire.shop_auras.add(UnitAuraKind::Thorns, 1);
            let captain = session.run.alloc_unit("captain", false);
            let druid = session.run.alloc_unit("druid", false);
            let bm = session.run.alloc_unit("beastmaster", false);

            session.run.board.push(knight);
            session.run.board.push(squire);
            session.run.board.push(captain);
            session.run.board.push(druid);
            session.run.board.push(bm);

            for cid in [
                "archer",
                "dual_wielder",
                "hexer",
                "bannerman",
                "dragon_egg",
                "cultist",
                "reaper",
                "mimic",
            ] {
                let u = session.run.alloc_unit(cid, false);
                session.run.hand.push(u);
            }
            session.toast = None;
            session.mark_dirty();
            runner.step = 1;
            runner.wait = 24;
        }
        1 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("01_prep_shop.png")));
            runner.step = 2;
            runner.wait = 10;
        }

        // 02: Opaque Today's Champion Slide-Down Overlay
        2 => {
            session.champion_overlay_open = true;
            session.ui_dirty = true;
            runner.step = 3;
            runner.wait = 18;
        }
        3 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("02_champion_overlay.png")));
            runner.step = 4;
            runner.wait = 10;
        }

        // 03: Unified Grafted Card selected with anchored `⇄ Swap Host` / `Ungraft 0g` bar right underneath
        4 => {
            session.champion_overlay_open = false;
            session.run.jump_to_round(1);
            session.run.board.clear();
            session.run.hand.clear();

            let mut knight = session.run.alloc_unit("knight", false);
            knight.shop_auras.add(UnitAuraKind::Shield, 2);
            let squire = session.run.alloc_unit("squire", false);
            let druid = session.run.alloc_unit("druid", false);
            let archer = session.run.alloc_unit("archer", false);
            let dw = session.run.alloc_unit("dual_wielder", false);
            let hexer = session.run.alloc_unit("hexer", false);

            session.run.board.push(knight);
            session.run.board.push(squire);
            session.run.board.push(druid);
            session.run.hand.push(archer);
            session.run.hand.push(dw);
            session.run.hand.push(hexer);

            session.run.graft_from_hand(0, 0).expect("walk graft Knight+Archer");
            session.run.resolve_end_of_shop();
            session.selected = Some(Selection::Board(0));
            session.toast = None;
            session.mark_dirty();
            runner.step = 5;
            runner.wait = 24;
        }
        5 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("03_grafted_card.png")));
            runner.step = 6;
            runner.wait = 10;
        }

        // 03b: 3D Card Zoom / Inspect showing zoomed Grafted Knight ◆ Archer + 3D Resonant Vanguard + Glossary!
        6 => {
            session.open_inspect_for_zone(CardZone::Board(0), &art, &mut images);
            runner.step = 7;
            runner.wait = 20;
        }
        7 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("03b_card_zoom_inspect.png")));
            runner.step = 8;
            runner.wait = 10;
        }

        // 03c: Host Swap (`A ↔ B`, 0g) -> Archer becomes Host, Knight becomes Graft!
        8 => {
            session.close_inspect();
            session.trigger_host_swap(0, &art, &mut images);
            session.card_flip = None; // Settle cleanly on swapped Host face
            session.selected = Some(Selection::Board(0));
            session.mark_dirty();
            runner.step = 9;
            runner.wait = 20;
        }
        9 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("03c_host_swap.png")));
            runner.step = 10;
            runner.wait = 10;
        }

        // 04: Swap back to Knight Host, then Free Ungraft (0g)
        10 => {
            session.run.swap_graft_host(0).expect("swap back to Knight");
            session.run.ungraft_board(0).expect("walk free ungraft");
            session.selected = Some(Selection::Board(0));
            session.toast = None;
            session.mark_dirty();
            runner.step = 11;
            runner.wait = 20;
        }
        11 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("04_ungraft_split.png")));
            runner.step = 12;
            runner.wait = 10;
        }

        // 05: Golden Triple + Tier+1 Discover Pick-1-of-3
        12 => {
            session.selected = None;
            session.run.jump_to_round(3);
            session.run.board.clear();
            session.run.hand.clear();

            let k = session.run.alloc_unit("knight", false);
            let dw1 = session.run.alloc_unit("dual_wielder", false);
            let dw2 = session.run.alloc_unit("dual_wielder", false);
            let sq = session.run.alloc_unit("squire", false);
            session.run.board.push(k);
            session.run.board.push(dw1);
            session.run.board.push(sq);
            session.run.hand.push(dw2);
            session.run.shop[0] = Some(crate::core_run::ShopOffer {
                card_id: "dual_wielder".into(),
                frozen: false,
            });
            session.run.gold = 10;
            session.run.buy(0).expect("buy 3rd Dual Wielder for Golden Triple");
            session.toast = None;
            session.mark_dirty();
            runner.step = 13;
            runner.wait = 20;
        }
        13 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("05_golden_triple_discover.png"),
                ));
            runner.step = 14;
            runner.wait = 10;
        }

        // 06: Combat Motion Frame — Curved Bézier Ranged Projectile + Bottom Archival Chronicle!
        14 => {
            session.run.pick_discover(0).expect("pick discover");
            session.run.jump_to_round(5);
            session.run.board.clear();
            session.run.hand.clear();

            let mut knight = session.run.alloc_unit("knight", false);
            knight.shop_auras.add(UnitAuraKind::Shield, 2);
            knight.bonus_pwr += 2;
            knight.bonus_hp += 4;
            let archer = session.run.alloc_unit("archer", false);
            let captain = session.run.alloc_unit("captain", false);
            let mut dw = session.run.alloc_unit("dual_wielder", false);
            dw.golden = true;
            let back_archer = session.run.alloc_unit("archer", false);
            let bm = session.run.alloc_unit("beastmaster", false);

            session.run.board.push(knight);
            session.run.board.push(captain);
            session.run.board.push(dw);
            session.run.board.push(back_archer);
            session.run.board.push(bm);
            session.run.hand.push(archer);
            session.run.graft_from_hand(0, 0).expect("graft Knight+Archer");

            session.start_combat();
            if let Some(pb) = session.playback.as_mut() {
                while pb.beat_idx < pb.beats.len() {
                    if let BeatKind::Projectile {
                        source_side,
                        source_uid,
                        ..
                    } = pb.beats[pb.beat_idx].kind
                        && source_side == CombatSide::You
                        && pb.unit_index(source_side, source_uid).unwrap_or(0) >= 2
                    {
                        pb.set_beat_pose_for_walk(0.42);
                        pb.paused = true;
                        break;
                    }
                    pb.step_one_beat();
                }
            }
            session.mark_dirty();
            runner.step = 15;
            runner.wait = 24;
        }
        15 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("06_backline_projectile.png")));
            runner.step = 16;
            runner.wait = 10;
        }

        // 07a: Combat Motion Frame — Slot-1 Windup (6 combat slots, pulled back + pitched in 3D!)
        16 => {
            if let Some(pb) = session.playback.as_mut() {
                pb.step_one_beat();
                while pb.beat_idx < pb.beats.len() {
                    if matches!(pb.beats[pb.beat_idx].kind, BeatKind::FrontClash { .. })
                        && (pb.you.len() >= 6 || pb.enemy.len() >= 6)
                    {
                        pb.set_beat_pose_for_walk(0.18);
                        pb.paused = true;
                        break;
                    }
                    pb.step_one_beat();
                }
            }
            session.mark_dirty();
            runner.step = 17;
            runner.wait = 20;
        }
        17 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("07a_clash_windup.png")));
            runner.step = 18;
            runner.wait = 10;
        }

        // 07b: Combat Motion Frame — Clash Impact + Bold Floating `-N` Damage Numbers + Chronicle!
        18 => {
            if let Some(pb) = session.playback.as_mut() {
                pb.set_beat_pose_for_walk(0.39);
                pb.paused = true;
            }
            session.mark_dirty();
            runner.step = 19;
            runner.wait = 20;
        }
        19 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("07b_clash_impact_numbers.png"),
                ));
            runner.step = 20;
            runner.wait = 10;
        }

        // 08a: Horizontal Board Drag -> Unambiguous Reorder (neighbors spring aside, brass bar, ZERO graft!)
        20 => {
            session.finish_combat();
            let hexer = session.run.alloc_unit("hexer", false);
            let dw_hand = session.run.alloc_unit("dual_wielder", false);
            session.run.hand.clear();
            session.run.hand.push(hexer);
            session.run.hand.push(dw_hand);

            session.cursor_design = Vec2::new(PREP_XS[1] - 32.0, YOU_PREP_Y + 12.0);
            session.drag = Some(DragState {
                from: Selection::Board(3),
                start_px: Vec2::new(PREP_XS[3], YOU_PREP_Y),
                grab_offset: Vec2::ZERO,
                active: true,
            });
            session.drag_intent = Some(DragIntent::BoardReorder { to: 1 });
            session.toast = None;
            session.mark_dirty();
            runner.step = 21;
            runner.wait = 24;
        }
        21 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("08a_drag_reorder_preview.png"),
                ));
            runner.step = 22;
            runner.wait = 10;
        }

        // 08b: Deliberate Upper Graft Pocket -> Glowing `★ DROP → Pack Leader` + fixed top preview + 3D tilted card!
        22 => {
            let pocket = graft_pocket_rect(4);
            session.cursor_design = Vec2::new((pocket.0 + pocket.2) * 0.5, (pocket.1 + pocket.3) * 0.5);
            session.drag = Some(DragState {
                from: Selection::Hand(1),
                start_px: Vec2::new(HAND_CENTER_X, HAND_BASE_Y),
                grab_offset: Vec2::ZERO,
                active: true,
            });
            session.drag_intent = Some(DragIntent::Graft { host: 4 });
            session.toast = None;
            session.mark_dirty();
            runner.step = 23;
            runner.wait = 24;
        }
        23 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("08b_drag_graft_pocket.png"),
                ));
            runner.step = 24;
            runner.wait = 10;
        }

        // 09: 3D Y-Axis True Fusion Flip revealing bespoke Vanguard
        24 => {
            session.drag = None;
            session.drag_intent = None;
            session.trigger_true_fusion(0, &art, &mut images);
            runner.held_discover = session.run.pending_discovers.pop_front();
            if let Some(flip) = session.card_flip.as_mut() {
                flip.elapsed = flip.duration * 0.74;
            }
            session.toast = None;
            session.mark_dirty();
            runner.step = 25;
            runner.wait = 18;
        }
        25 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("09_fusion_flip.png")));
            runner.step = 26;
            runner.wait = 10;
        }

        // 10: True Fusion Discover Pick-1-of-3
        26 => {
            session.card_flip = None;
            if let Some(disc) = runner.held_discover.take() {
                session.run.pending_discovers.push_front(disc);
            }
            session.mark_dirty();
            runner.step = 27;
            runner.wait = 18;
        }
        27 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("10_fusion_discover.png")));
            runner.step = 28;
            runner.wait = 10;
        }

        // 11: Round 12 Today's Champion 6/7-Slot Clash Impact + Floating Numbers + Chronicle!
        28 => {
            session.run.pick_discover(0).expect("pick fusion discover");
            session.run.jump_to_round(CORE_MAX_ROUNDS);
            for (i, u) in session.run.board.iter_mut().enumerate() {
                u.bonus_pwr += 68 - (i as i32 * 4);
                u.bonus_hp += 52 - (i as i32 * 3);
            }
            session.start_combat();
            if let Some(pb) = session.playback.as_mut() {
                while pb.beat_idx < pb.beats.len() {
                    if matches!(pb.beats[pb.beat_idx].kind, BeatKind::FrontClash { .. }) {
                        pb.set_beat_pose_for_walk(0.39);
                        pb.paused = true;
                        break;
                    }
                    pb.step_one_beat();
                }
            }
            session.mark_dirty();
            runner.step = 29;
            runner.wait = 24;
        }
        29 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("11_round12_champion.png"),
                ));
            runner.step = 30;
            runner.wait = 10;
        }

        // 12: Run Resolution Victory Banner
        30 => {
            if let Some(pb) = session.playback.as_mut() {
                pb.skip_to_end();
            }
            session.finish_combat();
            assert_eq!(session.stage, CoreStage::RunOver);
            session.mark_dirty();
            runner.step = 31;
            runner.wait = 18;
        }
        31 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("12_run_resolution.png"),
                ));
            runner.step = 32;
            runner.wait = 12;
        }
        _ => {
            runner.write_telemetry();
            exit.write(AppExit::Success);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_cards::CoreCatalog;

    #[test]
    fn fusion_display_name_capitalizes_curated_and_fallback_ids() {
        let cat = CoreCatalog::starter();
        assert_eq!(fusion_display_name(&cat, "vanguard"), "Vanguard");
        assert_eq!(fusion_display_name(&cat, "battle_mage"), "Battle Mage");
        assert_eq!(fusion_display_name(&cat, "pack_leader"), "Pack Leader");
        assert_eq!(
            fusion_display_name(&cat, "custom_blade_master"),
            "Custom Blade Master"
        );
    }

    #[test]
    fn horizontal_board_drag_reorders_while_upper_pocket_grafts() {
        let mut session = CoreSession::new(0x1234);
        session.run.board.clear();
        let a = session.run.alloc_unit("knight", false);
        let b = session.run.alloc_unit("archer", false);
        let c = session.run.alloc_unit("squire", false);
        session.run.board.push(a);
        session.run.board.push(b);
        session.run.board.push(c);

        // Dragging Slot 0 horizontally over Slot 1's body OR title bar MUST reorder, NEVER graft!
        let over_body = Vec2::new(PREP_XS[1], YOU_PREP_Y);
        let over_title = Vec2::new(PREP_XS[1], YOU_PREP_Y - card_half_h(PREP_SCALE) + 20.0);
        assert_eq!(
            compute_drag_intent(&session, Selection::Board(0), over_body, false),
            Some(DragIntent::BoardReorder { to: 1 })
        );
        assert_eq!(
            compute_drag_intent(&session, Selection::Board(0), over_title, false),
            Some(DragIntent::BoardReorder { to: 1 }),
            "dragging horizontally across a card's title bar must reorder, never graft"
        );

        // Dragging intentionally upward into Slot 1's Upper Graft Pocket MUST graft!
        let pocket = graft_pocket_rect(1);
        let in_pocket = Vec2::new((pocket.0 + pocket.2) * 0.5, (pocket.1 + pocket.3) * 0.5);
        assert_eq!(
            compute_drag_intent(&session, Selection::Board(0), in_pocket, false),
            Some(DragIntent::Graft { host: 1 })
        );

        // Holding Shift overrides even the upper pocket to never graft
        assert_ne!(
            compute_drag_intent(&session, Selection::Board(0), in_pocket, true),
            Some(DragIntent::Graft { host: 1 })
        );
    }

    #[test]
    fn chronicle_window_fits_by_height_and_clamps_scroll() {
        let entries: Vec<ChronicleEntry> = (0..12)
            .map(|i| ChronicleEntry {
                turn: (i / 2) as u32 + 1,
                segments: vec![ChronicleSegment {
                    text: format!(
                        "Turn beat #{i}: Your Knight vs Enemy Bannerman · Enemy Bannerman −4 · Your Knight +◈ Shield ×1"
                    ),
                    tone: ChronicleTone::Clash,
                }],
            })
            .collect();

        // Bottom Chronicle height (134px) must ALWAYS keep newest beat visible and drop older ones!
        let (s, e) = fit_chronicle_window(&entries, entries.len(), 134.0, 122, 22.0, 5.0);
        assert_eq!(e, 12);
        assert!(s > 0 && s < e, "must trim older beats to fit without clipping newest");
        let total_h: f32 = entries[s..e]
            .iter()
            .map(|en| estimate_entry_height(en, 122, 22.0, 5.0))
            .sum();
        assert!(total_h <= 134.0, "fitted window must not exceed height budget ({total_h})");

        // Max scroll clamps at top of history (never leaves an empty sheet)
        let max_s = max_chronicle_scroll(&entries, 180.0, 122, 22.0, 5.0);
        assert!(max_s < entries.len());
        let (top_s, top_e) =
            fit_chronicle_window(&entries, entries.len().saturating_sub(max_s), 180.0, 122, 22.0, 5.0);
        assert_eq!(top_s, 0, "scrolling to max_scroll must reveal beat 0");
        assert!(top_e > 0);
    }

    #[test]
    fn golden_foil_and_grafted_fusion_crest_render_distinctly_with_zero_tofu() {
        use arena_card_render::badges::{H, W};
        let art = CardArtEngine::load_default();
        let cat = CoreCatalog::starter();
        let knight = cat.card("knight").unwrap();
        let archer = cat.card("archer").unwrap();
        let mut images = Assets::<Image>::default();

        let base_h = art.spawn_core_card_face(&mut images, knight, None, 2, 3, false, None);
        let golden_h = art.spawn_core_card_face(&mut images, knight, None, 4, 6, true, None);
        let grafted_dormant_h = art.spawn_core_card_face(
            &mut images,
            knight,
            Some((archer, false)),
            4,
            5,
            false,
            Some((false, "Vanguard")),
        );
        let grafted_lit_h = art.spawn_core_card_face(
            &mut images,
            knight,
            Some((archer, false)),
            4,
            5,
            false,
            Some((true, "Vanguard")),
        );

        let base_px = images.get(&base_h).unwrap().data.as_ref().unwrap();
        let golden_px = images.get(&golden_h).unwrap().data.as_ref().unwrap();
        let dormant_px = images.get(&grafted_dormant_h).unwrap().data.as_ref().unwrap();
        let lit_px = images.get(&grafted_lit_h).unwrap().data.as_ref().unwrap();

        assert_eq!(base_px.len(), W * H * 4);
        assert_eq!(golden_px.len(), W * H * 4);
        assert_eq!(dormant_px.len(), W * H * 4);
        assert_eq!(lit_px.len(), W * H * 4);

        let mut border_diff = 0usize;
        for x in 60..580usize {
            let o = (24 * W + x) * 4;
            if base_px[o..o + 3] != golden_px[o..o + 3] {
                border_diff += 1;
            }
        }
        assert!(border_diff > 200);

        let mut crest_diff = 0usize;
        for y in 460..550usize {
            for x in 265..375usize {
                let o = (y * W + x) * 4;
                if dormant_px[o..o + 3] != lit_px[o..o + 3] {
                    crest_diff += 1;
                }
            }
        }
        assert!(crest_diff > 150);
    }
}
