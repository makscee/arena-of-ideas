//! Outworld Extraction Bevy UI (`makscee/games#35`, Slice 1 `#36`).
//!
//! Clean Wave 2 module seams:
//! - `mod.rs`: shared session state, actions, card texture cache, strict 2-scale constants,
//!   shared top HUD + bottom tray (3-slot `84×84` Aura Belt + 10-slot `0.55×` Hand w/ Safe Slot #1),
//!   and the `--outworld-walk <dir>` scripted capture runner.
//! - `outpost.rs` (Wave 2 Slice 3): Outpost Stash, Ink Press, Champion preview & inspect.
//! - `map_overlay.rs` (Wave 2 Slice 4): Archival parchment 10-depth route chart.
//! - `battle_prep.rs` (Wave 2 Slice 4): 5-lane tabletop Battle Prep & Post-Battle summary.

pub mod battle_prep;
pub mod inspect;
pub mod map_overlay;
pub mod outpost;
pub mod playback;
pub mod rarity_ladder;

pub use rarity_ladder::RarityLadderShotConfig;

use std::collections::HashMap;
use std::path::PathBuf;

use arena_card_render::{
    forge::{FORGE_H, FORGE_W},
    portrait_v2::render_portrait_v2_full,
};
use bevy::{
    app::AppExit,
    asset::RenderAssetUsages,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        view::screenshot::{Screenshot, save_to_disk},
    },
    text::LineBreak,
};

use crate::{
    card_ui::{CardArtEngine, CardFonts, CardPrintStyle, CopiedIdea},
    cards::{AuraId, CardDef, starter_cards},
    layout::{self, DESIGN_H, DESIGN_W, LANES},
    outworld::{
        CardInstance, CardInstanceId, CardMark, ExpeditionPhase, MAX_AURA_BELT, MAX_DEPART_PACK,
        MAX_EXPEDITION_HP, MAX_HAND_SLOTS, NodeId, NodeKind, OutworldState, Rarity,
        SAFE_SLOT_INDEX, StackEdge, depth_tier_budget, encounter_enemy_hp,
    },
};

// ---------------------------------------------------------------------------
// Strict 2-scale card discipline + 84×84 Aura Relic tokens (DESIGN.md / mockup)
// ---------------------------------------------------------------------------

/// `0.84×` card size in `1920×1080` design space (`224×314 × 0.84`).
pub const CARD_BOARD_W: f32 = 188.0;
pub const CARD_BOARD_H: f32 = 264.0;
/// `0.55×` 10-slot Hand card size (`224×314 × 0.55`).
pub const CARD_HAND_W: f32 = 123.0;
pub const CARD_HAND_H: f32 = 173.0;
/// Uniform square Aura Relic token size for both 3-slot Aura Belt and Ink Press.
pub const AURA_TOKEN_SZ: f32 = 84.0;

pub const TOP_HUD_H: f32 = 58.0;
pub const BOTTOM_TRAY_H: f32 = 224.0;

// Calm dark-walnut / obsidian / brass palette matching the Council-approved HTML mockup.
pub const WALNUT_BG: Color = Color::srgb(0.068, 0.052, 0.039);
pub const OBSIDIAN: Color = Color::srgba(0.055, 0.043, 0.034, 0.96);
pub const PANEL_BG: Color = Color::srgba(0.105, 0.082, 0.062, 0.94);
pub const SLOT_BG: Color = Color::srgba(0.045, 0.035, 0.027, 0.88);
pub const BRASS: Color = Color::srgb(0.80, 0.65, 0.37);
pub const BRASS_DIM: Color = Color::srgba(0.80, 0.65, 0.37, 0.42);
pub const PARCHMENT_TEXT: Color = Color::srgb(0.93, 0.89, 0.80);
pub const MUTED_TEXT: Color = Color::srgba(0.86, 0.80, 0.69, 0.68);
pub const DARK_INK: Color = Color::srgb(0.13, 0.09, 0.04);
pub const ARCHIVAL_PARCHMENT: Color = Color::srgb(0.89, 0.84, 0.72);
pub const ARCHIVAL_BORDER: Color = Color::srgb(0.55, 0.43, 0.25);
pub const ARCHIVAL_INK: Color = Color::srgb(0.17, 0.12, 0.07);
pub const EMERALD_ACCENT: Color = Color::srgb(0.28, 0.78, 0.48);
pub const CRIMSON_ACCENT: Color = Color::srgb(0.84, 0.25, 0.22);
pub const COBALT_ACCENT: Color = Color::srgb(0.32, 0.64, 0.94);
pub const VIOLET_ACCENT: Color = Color::srgb(0.68, 0.38, 0.92);
pub const LEGENDARY_ORANGE: Color = Color::srgb(0.96, 0.58, 0.18);

pub fn rarity_color(rarity: Rarity) -> Color {
    match rarity {
        Rarity::Common => Color::srgb(0.76, 0.74, 0.70),
        Rarity::Rare => COBALT_ACCENT,
        Rarity::Epic => VIOLET_ACCENT,
        Rarity::Legendary => LEGENDARY_ORANGE,
    }
}

// ---------------------------------------------------------------------------
// App Mode & Plugin
// ---------------------------------------------------------------------------

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    /// Default player-facing mode: 12-Round Core Autobattler (Queue Clash & Universal Grafting).
    CoreAutobattler,
    /// Retired Outworld physical 3D tabletop (kept accessible via `--tabletop-shots`).
    Tabletop,
    /// Previous 2D Outworld Extraction UI (kept accessible via `--outworld-legacy` / `--outworld-walk`).
    Outworld,
    /// Legacy Pure Mode / Milestone 1 presets (kept accessible via `--pure` & CLI flags).
    PureLegacy,
}

pub fn is_core_autobattler_mode(mode: Res<AppMode>) -> bool {
    *mode == AppMode::CoreAutobattler
}

pub fn is_outworld_mode(mode: Res<AppMode>) -> bool {
    *mode == AppMode::Outworld
}

pub fn is_pure_legacy_mode(mode: Res<AppMode>) -> bool {
    *mode == AppMode::PureLegacy
}

#[derive(Resource, Debug, Clone)]
pub struct OutworldWalkConfig {
    pub output_dir: PathBuf,
    pub seed: u64,
}

pub struct OutworldPlugin;

impl Plugin for OutworldPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<OutworldAction>()
            .init_resource::<OutworldCardTextureCache>()
            .init_resource::<outpost::OutpostUiState>()
            .init_resource::<inspect::OutworldOverlayState>()
            .add_systems(Startup, setup_outworld_ui.run_if(is_outworld_mode))
            .add_systems(
                Update,
                (
                    (
                        fit_outworld_stage,
                        drive_outworld_walk.run_if(resource_exists::<OutworldWalkRunner>),
                        rarity_ladder::drive_rarity_ladder_shot
                            .run_if(resource_exists::<rarity_ladder::RarityLadderRunner>),
                        inspect::handle_global_hover_and_zoom,
                        playback::handle_playback_input,
                        handle_outworld_buttons,
                        outpost::handle_outpost_interactions,
                        battle_prep::handle_battle_prep_interactions,
                        apply_outworld_actions,
                        tick_reset_confirm,
                        playback::tick_battle_playback,
                    )
                        .chain(),
                    (
                        rebuild_outworld_ui,
                        playback::sync_playback_stage_and_hud,
                        playback::animate_battle_playback_fx,
                        battle_prep::rebuild_prep_drag_overlay,
                        outpost::rebuild_outpost_drag_overlay,
                        battle_prep::update_prep_drag_ghost,
                        outpost::update_outpost_drag_ghost,
                        inspect::rebuild_hover_overlay,
                        inspect::rebuild_zoom_overlay,
                        inspect::tick_and_rebuild_toast,
                    )
                        .chain(),
                )
                    .chain()
                    .run_if(is_outworld_mode),
            );
    }
}

// ---------------------------------------------------------------------------
// Session, Actions, Buttons & Texture Cache
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutworldScreen {
    Outpost,
    MapOverlay,
    BattlePrep,
    BattlePlayback,
    RarityLadder,
}

#[derive(Resource)]
pub struct OutworldSession {
    pub state: OutworldState,
    pub defs: Vec<CardDef>,
    pub screen: OutworldScreen,
    pub selected_hand_slot: Option<usize>,
    pub selected_belt_slot: Option<usize>,
    pub selected_map_node: Option<NodeId>,
    pub hovered_lane: Option<usize>,
    pub prep_drag: Option<battle_prep::PrepDrag>,
    pub drag_overlay_dirty: bool,
    pub zoomed_card: Option<inspect::ZoomedCard>,
    pub playback: Option<playback::BattlePlayback>,
    /// 2-step confirmation timer for `"Reset Profile"` on Outpost so players never wipe their Stash by accident.
    pub reset_confirm_ttl: f32,
    pub seed_counter: u64,
    pub dirty: bool,
}

impl OutworldSession {
    pub fn new(seed: u64) -> Self {
        let defs = starter_cards();
        let state = OutworldState::new(seed);
        let first_node = state.preview_map.reachable_from(None).first().copied();
        Self {
            state,
            defs,
            screen: OutworldScreen::Outpost,
            selected_hand_slot: None,
            selected_belt_slot: None,
            selected_map_node: first_node,
            hovered_lane: None,
            prep_drag: None,
            drag_overlay_dirty: false,
            zoomed_card: None,
            playback: None,
            reset_confirm_ttl: 0.0,
            seed_counter: seed,
            dirty: true,
        }
    }

    pub fn def_named(&self, name: &str) -> Option<&CardDef> {
        self.defs.iter().find(|d| d.name == name)
    }

    pub fn sync_screen_from_state(&mut self) {
        if self.playback.is_some() {
            self.screen = OutworldScreen::BattlePlayback;
            self.selected_hand_slot = None;
            self.selected_belt_slot = None;
            self.prep_drag = None;
            self.drag_overlay_dirty = true;
            return;
        }
        match &self.state.expedition {
            None => {
                self.screen = OutworldScreen::Outpost;
                self.selected_hand_slot = None;
                self.selected_belt_slot = None;
                self.prep_drag = None;
                self.drag_overlay_dirty = true;
                self.selected_map_node =
                    self.state.preview_map.reachable_from(None).first().copied();
            }
            Some(exp) => match exp.phase {
                ExpeditionPhase::StarterDraft | ExpeditionPhase::MapChoice => {
                    self.screen = OutworldScreen::MapOverlay;
                    let reachable = exp.reachable_nodes();
                    if self
                        .selected_map_node
                        .is_none_or(|id| !reachable.contains(&id))
                    {
                        self.selected_map_node = reachable.first().copied();
                    }
                }
                ExpeditionPhase::BattlePrep
                | ExpeditionPhase::PostBattle(_)
                | ExpeditionPhase::ShrineResolved { .. } => {
                    self.screen = OutworldScreen::BattlePrep;
                }
            },
        }
    }
}

#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum OutworldAction {
    PackFromStash(CardInstanceId),
    UnpackSlot(usize),
    SalvageStash(CardInstanceId),
    BuyAura(AuraId),
    ClaimRecruitKit,
    FuseStash(CardInstanceId, CardInstanceId),
    Depart,
    NewRun,
    ToggleMapOverlay,
    SelectMapNode(NodeId),
    EnterMapNode(NodeId),
    MarchSelectedNode,
    SelectBeltSlot(usize),
    ClickLane(usize),
    PlaceFromHand {
        hand_slot: usize,
        lane: usize,
        edge: StackEdge,
    },
    MoveBoardCard {
        from_lane: usize,
        stack_idx: usize,
        to_lane: usize,
        edge: StackEdge,
    },
    ReturnBoardCard {
        lane: usize,
        stack_idx: usize,
    },
    ArmBeltAura {
        belt_idx: usize,
        lane: Option<usize>,
    },
    UnarmBeltAura(usize),
    Fight,
    ContinueAfterFight,
}

#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub enum OutworldUiButton {
    #[allow(dead_code)]
    PackCard(CardInstanceId),
    #[allow(dead_code)]
    UnpackSlot(usize),
    #[allow(dead_code)]
    SalvageCard(CardInstanceId),
    BuyAura(AuraId),
    ClaimRecruitKit,
    Depart,
    NewRun,
    ToggleMapOverlay,
    SelectMapNode(NodeId),
    MarchSelectedNode,
    #[allow(dead_code)]
    SelectBeltSlot(usize),
    ClickLane(usize),
    #[allow(dead_code)]
    ReturnBoardCard { lane: usize, stack_idx: usize },
    UnarmBeltAura(usize),
    Fight,
    ContinueAfterFight,
}

#[derive(Component)]
pub struct OutworldStage;

#[derive(Component)]
pub struct OutworldContentRoot;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CardTexKey {
    card_id: String,
    rarity: Rarity,
    is_true: bool,
    mark: Option<CardMark>,
    print_seed: u64,
    pwr: i32,
    hp: i32,
    buffed: bool,
    copied_from: Option<String>,
    copied_text: Option<String>,
}

/// Caches rendered `arena_card_render` card faces for Outworld UI (`ImageNode`).
/// Keyed by `(card_id, rarity, is_true, mark, print_seed, pwr, hp)` so instances with
/// different rarity, Print Mark, True status, or print seed never collide.
#[derive(Resource, Default)]
pub struct OutworldCardTextureCache {
    textures: HashMap<CardTexKey, Handle<Image>>,
    aura_tokens: HashMap<AuraId, Handle<Image>>,
    map_chart: Option<(u64, Handle<Image>)>,
}

impl OutworldCardTextureCache {
    pub fn get_or_render_map(
        &mut self,
        images: &mut Assets<Image>,
        key: u64,
        build: impl FnOnce() -> Image,
    ) -> Handle<Image> {
        if let Some((cached_key, handle)) = &self.map_chart
            && *cached_key == key
        {
            return handle.clone();
        }
        let handle = images.add(build());
        self.map_chart = Some((key, handle.clone()));
        handle
    }

    /// Renders and caches a real square Aura Relic portrait art texture for the `84×84`
    /// tokens used on both the Outpost Ink Press shelf and the 3-slot Aura Belt.
    pub fn get_or_render_aura_token(
        &mut self,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
        aura_id: AuraId,
    ) -> Handle<Image> {
        if let Some(handle) = self.aura_tokens.get(&aura_id) {
            return handle.clone();
        }
        let def = crate::cards::aura(aura_id);
        let key = def.name.to_lowercase();
        let (side, rgba) = if let Some(chain) = art.forge_aura_chain_for(&key) {
            let mut session = art.make_forge_session(&chain);
            let (full, _) = session.render_tilted_rgba(&chain, [0.0, 0.0], 0.0);
            let side = FORGE_W.min(FORGE_H);
            let x0 = (FORGE_W - side) / 2;
            let y0 = (FORGE_H - side) / 2;
            let mut sq = vec![0u8; side * side * 4];
            for y in 0..side {
                let src_row = ((y0 + y) * FORGE_W + x0) * 4;
                let dst_row = y * side * 4;
                sq[dst_row..dst_row + side * 4]
                    .copy_from_slice(&full[src_row..src_row + side * 4]);
            }
            (side as u32, sq)
        } else if let Some(recipe) = art.catalog.auras.get(&key)
            && let Some(cp) = art.palettes.resolve_color(def.color.id())
        {
            let side = 168usize;
            let rgb = render_portrait_v2_full(recipe, side, side, cp, None, 0, [0.0, 0.0], 0.0, 6);
            let mut sq = vec![255u8; side * side * 4];
            for (i, c) in rgb.iter().enumerate() {
                sq[i * 4] = c[0].round().clamp(0.0, 255.0) as u8;
                sq[i * 4 + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                sq[i * 4 + 2] = c[2].round().clamp(0.0, 255.0) as u8;
            }
            (side as u32, sq)
        } else {
            let side = 64usize;
            let [r, g, b] = def.color.accent_srgb();
            let mut sq = vec![255u8; side * side * 4];
            for i in 0..side * side {
                sq[i * 4] = (r * 160.0) as u8;
                sq[i * 4 + 1] = (g * 160.0) as u8;
                sq[i * 4 + 2] = (b * 160.0) as u8;
            }
            (side as u32, sq)
        };

        let image = Image::new(
            Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        let handle = images.add(image);
        self.aura_tokens.insert(aura_id, handle.clone());
        handle
    }

    #[allow(dead_code)] // kept for sibling Outpost UI compatibility
    pub fn get_or_render(
        &mut self,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
        def: &CardDef,
        rarity: Rarity,
        is_true: bool,
        stats: (i32, i32),
    ) -> Handle<Image> {
        self.get_or_render_styled(
            art,
            images,
            def,
            CardPrintStyle {
                rarity,
                is_true,
                mark: None,
                print_seed: 0,
            },
            stats,
        )
    }

    pub fn get_or_render_styled(
        &mut self,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
        def: &CardDef,
        style: CardPrintStyle,
        stats: (i32, i32),
    ) -> Handle<Image> {
        self.get_or_render_live(art, images, def, style, stats, false, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_render_live(
        &mut self,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
        def: &CardDef,
        style: CardPrintStyle,
        stats: (i32, i32),
        buffed: bool,
        copied: Option<&CopiedIdea>,
    ) -> Handle<Image> {
        let (pwr, hp) = stats;
        let key = CardTexKey {
            card_id: def.name.to_string(),
            rarity: style.rarity,
            is_true: style.is_true,
            mark: style.mark,
            print_seed: style.print_seed,
            pwr,
            hp,
            buffed,
            copied_from: copied.map(|c| c.from.clone()),
            copied_text: copied.map(|c| c.text.clone()),
        };
        if let Some(handle) = self.textures.get(&key) {
            return handle.clone();
        }
        let face = art.spawn_face_styled(images, def, pwr, hp, buffed, style, copied);
        let handle = face.image.clone();
        self.textures.insert(key, handle.clone());
        handle
    }

    pub fn get_or_render_instance(
        &mut self,
        art: &CardArtEngine,
        images: &mut Assets<Image>,
        defs: &[CardDef],
        card: &CardInstance,
    ) -> Option<Handle<Image>> {
        let def = defs.iter().find(|d| d.name == card.card_id)?;
        let stats = card.effective_stats(def);
        Some(self.get_or_render_styled(
            art,
            images,
            def,
            CardPrintStyle::from_instance(card),
            stats,
        ))
    }
}

// ---------------------------------------------------------------------------
// Startup, Stage Scaling, Buttons & Action Reducer
// ---------------------------------------------------------------------------

fn setup_outworld_ui(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    walk_cfg: Option<Res<OutworldWalkConfig>>,
    ladder_cfg: Option<Res<RarityLadderShotConfig>>,
) {
    commands.spawn((
        Camera2d,
        Camera {
            clear_color: ClearColorConfig::Custom(WALNUT_BG),
            ..default()
        },
    ));

    let fonts = CardFonts {
        serif_regular: asset_server.load("fonts/PTSerif-Regular.ttf"),
        serif_bold: asset_server.load("fonts/PTSerif-Bold.ttf"),
        symbols: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    commands.insert_resource(fonts);

    let seed = walk_cfg.as_ref().map_or(0xA2E4_0036, |c| c.seed);
    let mut session = OutworldSession::new(seed);
    if let Some(cfg) = ladder_cfg {
        session.screen = OutworldScreen::RarityLadder;
        commands.insert_resource(rarity_ladder::RarityLadderRunner::new(
            cfg.output_path.clone(),
        ));
    } else if let Some(cfg) = walk_cfg {
        let _ = std::fs::create_dir_all(&cfg.output_dir);
        commands.insert_resource(OutworldWalkRunner::new(cfg.output_dir.clone()));
    }
    commands.insert_resource(session);

    commands
        .spawn((
            OutworldStage,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(DESIGN_W),
                height: Val::Px(DESIGN_H),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(WALNUT_BG),
        ))
        .with_children(|root| {
            root.spawn((
                OutworldContentRoot,
                Node {
                    width: Val::Px(DESIGN_W),
                    height: Val::Px(DESIGN_H),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
            ));
            // Dedicated zero-jank overlay roots on unified `GlobalZIndex` above Post-Battle modal (60)
            // so Hand hover (75), Drag (85), Toast (90), and Card Zoom (100) ALWAYS render cleanly on top!
            for (gz, kind) in [(75, 0u8), (85, 1), (90, 2), (100, 3)] {
                let mut layer = root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(DESIGN_W),
                        height: Val::Px(DESIGN_H),
                        ..default()
                    },
                    GlobalZIndex(gz),
                    Pickable::IGNORE,
                ));
                match kind {
                    0 => {
                        layer.insert(inspect::OutworldHoverRoot);
                    }
                    1 => {
                        layer.insert(inspect::OutworldDragRoot);
                    }
                    2 => {
                        layer.insert(inspect::OutworldToastRoot);
                    }
                    _ => {
                        layer.insert(inspect::OutworldZoomRoot);
                    }
                }
            }
        });
}

fn fit_outworld_stage(
    windows: Query<&Window>,
    mut ui_scale: ResMut<UiScale>,
    mut stage: Query<&mut Node, With<OutworldStage>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let win = Vec2::new(window.width(), window.height());
    let k = layout::fit_scale(win);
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

fn handle_outworld_buttons(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&Interaction, &OutworldUiButton), Changed<Interaction>>,
    all_lanes: Query<(&Interaction, &OutworldUiButton)>,
    mut session: ResMut<OutworldSession>,
    mut actions: MessageWriter<OutworldAction>,
) {
    if session.zoomed_card.is_some() {
        return;
    }
    // Escape closes Route Preview cleanly (runs after `handle_global_hover_and_zoom` so Zoom consumes Esc first!).
    if session.screen == OutworldScreen::MapOverlay
        && keys.just_pressed(KeyCode::Escape)
        && !session
            .state
            .expedition
            .as_ref()
            .is_some_and(|e| e.phase == ExpeditionPhase::MapChoice)
    {
        actions.write(OutworldAction::ToggleMapOverlay);
        return;
    }

    // Track hovered lane when a Belt aura is click-selected — updates ONLY `OutworldDragRoot` (zero full rebuild!).
    if session.selected_belt_slot.is_some() {
        let hovered_lane_now = all_lanes.iter().find_map(|(inter, btn)| match btn {
            OutworldUiButton::ClickLane(l) if *inter != Interaction::None => Some(*l),
            _ => None,
        });
        if hovered_lane_now != session.hovered_lane {
            session.hovered_lane = hovered_lane_now;
            session.drag_overlay_dirty = true;
        }
    }

    for (interaction, btn) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let action = match btn {
            OutworldUiButton::PackCard(id) => OutworldAction::PackFromStash(*id),
            OutworldUiButton::UnpackSlot(slot) => OutworldAction::UnpackSlot(*slot),
            OutworldUiButton::SalvageCard(id) => OutworldAction::SalvageStash(*id),
            OutworldUiButton::BuyAura(id) => OutworldAction::BuyAura(*id),
            OutworldUiButton::ClaimRecruitKit => OutworldAction::ClaimRecruitKit,
            OutworldUiButton::Depart => OutworldAction::Depart,
            OutworldUiButton::NewRun => OutworldAction::NewRun,
            OutworldUiButton::ToggleMapOverlay => OutworldAction::ToggleMapOverlay,
            OutworldUiButton::SelectMapNode(id) => OutworldAction::SelectMapNode(*id),
            OutworldUiButton::MarchSelectedNode => OutworldAction::MarchSelectedNode,
            OutworldUiButton::SelectBeltSlot(s) => OutworldAction::SelectBeltSlot(*s),
            OutworldUiButton::ClickLane(l) => OutworldAction::ClickLane(*l),
            OutworldUiButton::ReturnBoardCard { lane, stack_idx } => {
                OutworldAction::ReturnBoardCard {
                    lane: *lane,
                    stack_idx: *stack_idx,
                }
            }
            OutworldUiButton::UnarmBeltAura(idx) => OutworldAction::UnarmBeltAura(*idx),
            OutworldUiButton::Fight => OutworldAction::Fight,
            OutworldUiButton::ContinueAfterFight => OutworldAction::ContinueAfterFight,
        };
        actions.write(action);
    }
}

fn tick_reset_confirm(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<OutworldSession>,
) {
    if session.reset_confirm_ttl > 0.0 {
        session.reset_confirm_ttl -= time.delta_secs();
        if session.reset_confirm_ttl <= 0.0 || keys.just_pressed(KeyCode::Escape) {
            session.reset_confirm_ttl = 0.0;
            session.dirty = true;
        }
    }
}

fn apply_outworld_actions(
    mut session: ResMut<OutworldSession>,
    mut overlay: ResMut<inspect::OutworldOverlayState>,
    mut outpost_ui: ResMut<outpost::OutpostUiState>,
    mut reader: MessageReader<OutworldAction>,
) {
    let defs = session.defs.clone();
    for action in reader.read().cloned().collect::<Vec<_>>() {
        let mut mutated = true;
        match action {
            OutworldAction::PackFromStash(id) => match session.state.pack_from_stash(id) {
                Ok(slot) => overlay.show_toast(format!("Packed into slot #{}.", slot + 1), false),
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::UnpackSlot(slot) => match session.state.unpack_to_stash(slot) {
                Ok(card) => overlay.show_toast(format!("Returned {} to Stash.", card.card_id), false),
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::SalvageStash(id) => match session.state.salvage_stash_card(id) {
                Ok(gain) => overlay.show_toast(format!("Salvaged for +{gain} Ink."), false),
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::BuyAura(id) => match session.state.buy_aura(id) {
                Ok(a) => overlay.show_toast(
                    format!("Pressed {} onto Belt.", crate::cards::aura(a.aura).name),
                    false,
                ),
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::ClaimRecruitKit => match session.state.claim_recruit_kit() {
                Ok(kit) => {
                    overlay.show_toast(format!("Claimed Recruit Kit (+{} Common).", kit.len()), false)
                }
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::FuseStash(a, b) => match session.state.fuse_stash_cards(a, b) {
                Ok(fused) => overlay.show_toast(
                    format!("Fused {} ({})!", fused.card_id, fused.rarity.label()),
                    false,
                ),
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::Depart => match session.state.depart() {
                Ok(_) => {
                    outpost_ui.champion_inspect = false;
                    session.reset_confirm_ttl = 0.0;
                    overlay.clear_toast();
                    overlay.clear_hover();
                    session.sync_screen_from_state();
                }
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::NewRun => {
                if session.reset_confirm_ttl <= 0.0 {
                    session.reset_confirm_ttl = 4.0;
                    overlay.show_toast("Click again to reset Stash, Ink & Route.", true);
                } else {
                    session.reset_confirm_ttl = 0.0;
                    session.seed_counter = session.seed_counter.wrapping_add(0x9E37_79B9);
                    let next_seed = session.seed_counter;
                    session.state = OutworldState::new(next_seed);
                    session.playback = None;
                    session.zoomed_card = None;
                    session.prep_drag = None;
                    session.drag_overlay_dirty = true;
                    outpost_ui.champion_inspect = false;
                    outpost_ui.clear_filters();
                    overlay.zoom_dirty = true;
                    overlay.clear_hover();
                    overlay.show_toast("Reset profile with fresh Stash & route.", false);
                    session.sync_screen_from_state();
                }
            }
            OutworldAction::ToggleMapOverlay => {
                if session.playback.is_some() {
                    continue;
                }
                session.prep_drag = None;
                session.selected_belt_slot = None;
                session.hovered_lane = None;
                outpost_ui.drag = None;
                session.drag_overlay_dirty = true;
                overlay.clear_toast();
                overlay.clear_hover();
                session.reset_confirm_ttl = 0.0;
                session.screen = match session.screen {
                    OutworldScreen::MapOverlay => {
                        if session.state.expedition.is_some() {
                            if matches!(
                                session.state.expedition.as_ref().map(|e| &e.phase),
                                Some(ExpeditionPhase::MapChoice)
                            ) {
                                OutworldScreen::MapOverlay
                            } else {
                                OutworldScreen::BattlePrep
                            }
                        } else {
                            OutworldScreen::Outpost
                        }
                    }
                    OutworldScreen::Outpost
                    | OutworldScreen::BattlePrep
                    | OutworldScreen::BattlePlayback
                    | OutworldScreen::RarityLadder => OutworldScreen::MapOverlay,
                };
            }
            OutworldAction::SelectMapNode(id) => {
                let already_selected = session.selected_map_node == Some(id);
                let can_enter_now = already_selected
                    && session.state.expedition.as_ref().is_some_and(|e| {
                        e.phase == ExpeditionPhase::MapChoice && e.reachable_nodes().contains(&id)
                    });
                if can_enter_now {
                    if let Ok(()) = session.state.choose_node(id) {
                        session.selected_hand_slot = None;
                        session.selected_belt_slot = None;
                        overlay.clear_toast();
                        overlay.clear_hover();
                        session.sync_screen_from_state();
                    }
                } else {
                    session.selected_map_node = Some(id);
                }
            }
            OutworldAction::EnterMapNode(id) => match session.state.choose_node(id) {
                Ok(()) => {
                    session.selected_hand_slot = None;
                    session.selected_belt_slot = None;
                    overlay.clear_toast();
                    overlay.clear_hover();
                    session.sync_screen_from_state();
                }
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::MarchSelectedNode => {
                if let Some(id) = session.selected_map_node {
                    match session.state.choose_node(id) {
                        Ok(()) => {
                            session.selected_hand_slot = None;
                            session.selected_belt_slot = None;
                            overlay.clear_toast();
                            overlay.clear_hover();
                            session.sync_screen_from_state();
                        }
                        Err(e) => overlay.show_toast(e.to_string(), true),
                    }
                }
            }
            OutworldAction::SelectBeltSlot(idx) => {
                session.selected_hand_slot = None;
                let is_team = session
                    .state
                    .expedition
                    .as_ref()
                    .and_then(|e| e.aura_belt.get(idx))
                    .is_some_and(|a| !a.is_lane_aura());
                if is_team {
                    match session.state.arm_belt_aura(idx, None) {
                        Ok(a) => {
                            session.selected_belt_slot = None;
                            session.drag_overlay_dirty = true;
                            overlay.show_toast(
                                format!("Armed {} (Team).", crate::cards::aura(a.aura.aura).name),
                                false,
                            );
                        }
                        Err(e) => overlay.show_toast(e.to_string(), true),
                    }
                } else {
                    session.selected_belt_slot = if session.selected_belt_slot == Some(idx) {
                        None
                    } else {
                        Some(idx)
                    };
                    session.drag_overlay_dirty = true;
                }
            }
            OutworldAction::ClickLane(lane) => {
                if let Some(belt_idx) = session.selected_belt_slot.take() {
                    session.hovered_lane = None;
                    session.drag_overlay_dirty = true;
                    match session.state.arm_belt_aura(belt_idx, Some(lane)) {
                        Ok(a) => overlay.show_toast(
                            format!(
                                "Armed {} on Lane {}.",
                                crate::cards::aura(a.aura.aura).name,
                                lane + 1
                            ),
                            false,
                        ),
                        Err(e) => overlay.show_toast(e.to_string(), true),
                    }
                } else {
                    // No-op click on a lane without an active aura selection: do NOT rebuild UI!
                    mutated = false;
                }
            }
            OutworldAction::PlaceFromHand {
                hand_slot,
                lane,
                edge,
            } => {
                let was_empty = session
                    .state
                    .expedition
                    .as_ref()
                    .is_some_and(|e| e.board[lane].is_empty());
                match session.state.place_from_hand(hand_slot, lane, edge, &defs) {
                    Ok(_) => {
                        session.selected_hand_slot = None;
                        let msg = if was_empty {
                            format!("Placed on Lane {}.", lane + 1)
                        } else {
                            let side_word = match edge {
                                StackEdge::Above => "front",
                                StackEdge::Below => "behind",
                            };
                            format!("Placed on Lane {} ({side_word}).", lane + 1)
                        };
                        overlay.show_toast(msg, false);
                    }
                    Err(e) => overlay.show_toast(e.to_string(), true),
                }
            }
            OutworldAction::MoveBoardCard {
                from_lane,
                stack_idx,
                to_lane,
                edge,
            } => match session
                .state
                .move_board_card(from_lane, stack_idx, to_lane, edge)
            {
                Ok(()) => overlay.show_toast(format!("Moved to Lane {}.", to_lane + 1), false),
                Err(e) => overlay.show_toast(e.to_string(), true),
            },
            OutworldAction::ReturnBoardCard { lane, stack_idx } => {
                match session.state.return_board_card_to_hand(lane, stack_idx) {
                    Ok(slot) => overlay.show_toast(format!("Returned to Hand #{}.", slot + 1), false),
                    Err(e) => overlay.show_toast(e.to_string(), true),
                }
            }
            OutworldAction::ArmBeltAura { belt_idx, lane } => {
                match session.state.arm_belt_aura(belt_idx, lane) {
                    Ok(a) => {
                        session.selected_belt_slot = None;
                        overlay.show_toast(
                            format!("Armed {} (1 fight).", crate::cards::aura(a.aura.aura).name),
                            false,
                        );
                    }
                    Err(e) => overlay.show_toast(e.to_string(), true),
                }
            }
            OutworldAction::UnarmBeltAura(armed_idx) => {
                match session.state.unarm_belt_aura(armed_idx) {
                    Ok(a) => overlay.show_toast(
                        format!("Returned {} to Belt.", crate::cards::aura(a.aura).name),
                        false,
                    ),
                    Err(e) => overlay.show_toast(e.to_string(), true),
                }
            }
            OutworldAction::Fight => {
                session.prep_drag = None;
                session.selected_belt_slot = None;
                session.hovered_lane = None;
                session.drag_overlay_dirty = true;
                // Snapshot pre-battle Board, Hand, Belt, Ink & Enemy BEFORE mutating state so
                // live Battle Playback NEVER spoils loot or mutates the tray mid-fight!
                let pre_ink = session.state.ink;
                let pre_snapshot = session.state.expedition.as_ref().map(|exp| {
                    let node = exp.current_map_node();
                    let enemy_hp = node.map_or(10, |n| encounter_enemy_hp(&n.kind));
                    let is_shadow = node.is_some_and(|n| n.kind.is_hidden());
                    let enc = node.and_then(|n| n.kind.encounter()).cloned();
                    (
                        exp.board.clone(),
                        exp.hand.clone(),
                        exp.aura_belt.clone(),
                        enc,
                        enemy_hp,
                        is_shadow,
                    )
                });
                match session.state.fight_current_node(&defs) {
                    Ok(report) => {
                        if let Some((pre_board, pre_hand, pre_belt, enc, enemy_hp, is_shadow)) =
                            pre_snapshot
                        {
                            let pb = playback::BattlePlayback::start(
                                report,
                                enemy_hp,
                                is_shadow,
                                pre_board,
                                pre_hand,
                                pre_belt,
                                pre_ink,
                                enc,
                            );
                            session.playback = Some(pb);
                            overlay.clear_toast();
                            overlay.clear_hover();
                        }
                        session.sync_screen_from_state();
                    }
                    Err(e) => overlay.show_toast(e.to_string(), true),
                }
            }
            OutworldAction::ContinueAfterFight => {
                session.playback = None;
                overlay.clear_toast();
                overlay.clear_hover();
                let needs_continue = session.state.expedition.as_ref().is_some_and(|e| {
                    matches!(
                        e.phase,
                        ExpeditionPhase::PostBattle(_) | ExpeditionPhase::ShrineResolved { .. }
                    )
                });
                if needs_continue
                    && let Err(e) = session.state.continue_to_map()
                {
                    overlay.show_toast(e.to_string(), true);
                }
                session.sync_screen_from_state();
            }
        }
        if mutated {
            session.dirty = true;
        }
    }
}

// ---------------------------------------------------------------------------
// UI Tree Rebuild (runs only when `session.dirty == true`)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn rebuild_outworld_ui(
    mut commands: Commands,
    mut session: ResMut<OutworldSession>,
    outpost_ui: Res<outpost::OutpostUiState>,
    fonts: Res<CardFonts>,
    art: Res<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<OutworldCardTextureCache>,
    root_q: Query<Entity, With<OutworldContentRoot>>,
    drag_root_q: Query<Entity, With<inspect::OutworldDragRoot>>,
) {
    // Always clear stale drag/aura highlights when we are NOT on Outpost or BattlePrep!
    if session.drag_overlay_dirty
        && !matches!(session.screen, OutworldScreen::Outpost | OutworldScreen::BattlePrep)
    {
        session.drag_overlay_dirty = false;
        if let Ok(drag_root) = drag_root_q.single() {
            commands.entity(drag_root).despawn_related::<Children>();
        }
    }
    if !session.dirty {
        return;
    }
    session.dirty = false;
    if !matches!(session.screen, OutworldScreen::Outpost | OutworldScreen::BattlePrep)
        && let Ok(drag_root) = drag_root_q.single()
    {
        commands.entity(drag_root).despawn_related::<Children>();
    }
    let Ok(root) = root_q.single() else {
        return;
    };
    commands.entity(root).despawn_related::<Children>();

    commands.entity(root).with_children(|parent| {
        if session.screen == OutworldScreen::RarityLadder {
            rarity_ladder::build_rarity_ladder_view(
                parent, &session, &fonts, &art, &mut images, &mut cache,
            );
            return;
        }
        spawn_top_hud(parent, &session, &fonts);

        // Middle viewport between Top HUD (58px) and Bottom Tray (224px) = 798px.
        parent
            .spawn(Node {
                width: Val::Px(DESIGN_W),
                height: Val::Px(DESIGN_H - TOP_HUD_H - BOTTOM_TRAY_H),
                flex_direction: FlexDirection::Row,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|mid| match session.screen {
                OutworldScreen::Outpost => {
                    outpost::build_outpost_body(
                        mid,
                        &session,
                        &outpost_ui,
                        &fonts,
                        &art,
                        &mut images,
                        &mut cache,
                    );
                }
                OutworldScreen::MapOverlay => {
                    map_overlay::build_map_overlay_body(
                        mid, &session, &fonts, &mut images, &mut cache,
                    );
                }
                OutworldScreen::BattlePrep => {
                    battle_prep::build_battle_prep_body(
                        mid, &session, &fonts, &art, &mut images, &mut cache,
                    );
                }
                OutworldScreen::BattlePlayback => {
                    playback::build_battle_playback_body(
                        mid, &session, &fonts, &art, &mut images, &mut cache,
                    );
                }
                OutworldScreen::RarityLadder => {}
            });

        spawn_bottom_tray(
            parent,
            &session,
            &outpost_ui,
            &fonts,
            &art,
            &mut images,
            &mut cache,
        );
    });
}

// ---------------------------------------------------------------------------
// Shared Top HUD & Bottom Tray (3-Slot 84×84 Aura Belt + 10-Slot 0.55× Hand)
// ---------------------------------------------------------------------------

pub fn text_node(
    s: impl Into<String>,
    font: TextFont,
    color: Color,
) -> (Text, TextFont, TextColor, TextLayout) {
    (
        Text::new(s.into()),
        font,
        TextColor(color),
        TextLayout::new_with_linebreak(LineBreak::NoWrap),
    )
}

/// Spawns a single-line UI text node that automatically switches to `fonts.symbols`
/// (`DejaVuSans-Bold`) for `★`, `◈`, `✦`, `◆`, `◇` so PT Serif never emits tofu boxes.
pub fn spawn_rich_text(
    parent: &mut ChildSpawnerCommands,
    s: impl AsRef<str>,
    base_font: TextFont,
    fonts: &CardFonts,
    color: Color,
) {
    let text = s.as_ref();
    let is_sym = |c: char| matches!(c, '★' | '◈' | '✦' | '◆' | '◇');
    if !text.chars().any(is_sym) {
        parent.spawn(text_node(text, base_font, color));
        return;
    }
    let sym_size = base_font.font_size * 0.90;
    let sym_font = fonts.font(&fonts.symbols, sym_size);
    parent
        .spawn((
            Text::new(""),
            base_font.clone(),
            TextColor(color),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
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

fn spawn_top_hud(parent: &mut ChildSpawnerCommands, session: &OutworldSession, fonts: &CardFonts) {
    let in_battle = session.playback.is_some();
    let hud_ink = session
        .playback
        .as_ref()
        .filter(|p| !p.finished)
        .map_or(session.state.ink, |p| p.pre_ink);

    let (title, hp, cur_depth, target_depth, depth_txt, third_pill_txt, right_btn) =
        if let Some(pb) = &session.playback {
            let depth = pb.report.depth;
            (
                format!("Battle · Depth {depth} · {}", pb.report.encounter_name),
                pb.table.battle_hp[0].clamp(0, MAX_EXPEDITION_HP),
                depth,
                None,
                format!("{depth} / 10"),
                format!("ROUND  {}", pb.table.round.max(1)),
                None,
            )
        } else {
            match &session.state.expedition {
                None => (
                    "Outpost · Ashen Reach".to_string(),
                    MAX_EXPEDITION_HP,
                    0u8,
                    None,
                    "OUTPOST".to_string(),
                    format!("TIER BUDGET  {}★ at D1", depth_tier_budget(1)),
                    if session.screen == OutworldScreen::MapOverlay {
                        None
                    } else if session.reset_confirm_ttl > 0.0 {
                        Some(("Confirm Reset?", OutworldUiButton::NewRun, true, true))
                    } else {
                        Some(("Reset Profile", OutworldUiButton::NewRun, false, false))
                    },
                ),
                Some(exp) => {
                    let choosing_next = session.screen == OutworldScreen::MapOverlay
                        && exp.phase == ExpeditionPhase::MapChoice;
                    let next_depth = exp
                        .reachable_nodes()
                        .first()
                        .and_then(|&id| exp.map.node(id))
                        .map(|n| n.depth)
                        .unwrap_or_else(|| (exp.depth + 1).clamp(1, 10));
                    let title = if session.screen == OutworldScreen::MapOverlay {
                        if choosing_next {
                            format!("Route · {} · Choose Depth {next_depth}", exp.map.route_name)
                        } else {
                            format!("Route Preview · {}", exp.map.route_name)
                        }
                    } else if let Some(node) = exp.current_map_node() {
                        let sub = node
                            .kind
                            .encounter()
                            .filter(|_| !node.kind.is_hidden())
                            .map(|e| format!(" · {}", e.name))
                            .unwrap_or_default();
                        format!("Depth {} · {}{sub}", node.depth, node.kind.short_label())
                    } else {
                        format!("Expedition · {}", exp.map.route_name)
                    };
                    let used = exp.board_budget_used(&session.defs);
                    let budget_depth = if choosing_next {
                        next_depth
                    } else {
                        exp.depth.max(1)
                    };
                    let limit = depth_tier_budget(budget_depth);
                    let depth_txt = if choosing_next && exp.depth > 0 {
                        format!("D{} → D{next_depth} / 10", exp.depth)
                    } else if choosing_next {
                        "D1 / 10".to_string()
                    } else {
                        format!("{} / 10", exp.depth.max(1))
                    };
                    // Keep ONE single return CTA in the bottom-right dock during MapOverlay / Route Preview.
                    let btn = if session.screen == OutworldScreen::MapOverlay {
                        None
                    } else {
                        Some(("Map", OutworldUiButton::ToggleMapOverlay, false, false))
                    };
                    (
                        title,
                        exp.hp,
                        exp.depth,
                        choosing_next.then_some(next_depth),
                        depth_txt,
                        format!("TIER BUDGET  {used} / {limit}★"),
                        btn,
                    )
                }
            }
        };

    parent
        .spawn((
            Node {
                width: Val::Px(DESIGN_W),
                height: Val::Px(TOP_HUD_H),
                padding: UiRect::horizontal(Val::Px(24.0)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::bottom(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(OBSIDIAN),
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|bar| {
            bar.spawn(text_node(
                title,
                fonts.font(&fonts.serif_bold, 21.0),
                PARCHMENT_TEXT,
            ));

            // Center HUD cluster: visual 20 HP bar, 10-diamond Depth strip + D3 → D4 / 10, Tier Budget, Ink.
            bar.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|pills| {
                // Visual Expedition HP bar (20 HP carry-over).
                let hp_pct = (hp.clamp(0, MAX_EXPEDITION_HP) as f32 / MAX_EXPEDITION_HP as f32) * 100.0;
                pills
                    .spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(9.0),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(PANEL_BG),
                        BorderColor::all(BRASS_DIM),
                    ))
                    .with_children(|h| {
                        h.spawn(text_node(
                            "EXPEDITION HP",
                            fonts.font(&fonts.serif_bold, 11.5),
                            BRASS,
                        ));
                        h.spawn((
                            Node {
                                width: Val::Px(124.0),
                                height: Val::Px(11.0),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(2.0)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BackgroundColor(SLOT_BG),
                            BorderColor::all(Color::srgba(0.93, 0.89, 0.80, 0.22)),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                playback::LiveHudHpBarFill,
                                Node {
                                    width: Val::Percent(hp_pct),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.74, 0.20, 0.22)),
                            ));
                        });
                        h.spawn((
                            playback::LiveHudHpText,
                            Text::new(format!("{hp} / {MAX_EXPEDITION_HP}")),
                            fonts.font(&fonts.serif_bold, 15.0),
                            TextColor(if hp <= 6 { CRIMSON_ACCENT } else { PARCHMENT_TEXT }),
                            TextLayout::new_with_linebreak(LineBreak::NoWrap),
                        ));
                    });

                // Depth diamond strip (`dticks`) + `D3 → D4 / 10` continuity label.
                pills
                    .spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(8.0),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(PANEL_BG),
                        BorderColor::all(BRASS_DIM),
                    ))
                    .with_children(|dbox| {
                        dbox.spawn(text_node(
                            "DEPTH",
                            fonts.font(&fonts.serif_bold, 11.5),
                            BRASS,
                        ));
                        dbox.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(3.0),
                            ..default()
                        })
                        .with_children(|ticks| {
                            for d in 1..=10u8 {
                                let (glyph, col) = if target_depth == Some(d) {
                                    ("◆", LEGENDARY_ORANGE)
                                } else if cur_depth > 0 && d == cur_depth {
                                    ("◆", PARCHMENT_TEXT)
                                } else if d < cur_depth {
                                    ("◆", BRASS)
                                } else if matches!(d, 3 | 6 | 9) {
                                    ("◇", BRASS)
                                } else if d == 10 {
                                    ("★", PARCHMENT_TEXT)
                                } else {
                                    ("◇", MUTED_TEXT)
                                };
                                ticks.spawn(text_node(glyph, fonts.font(&fonts.symbols, 10.5), col));
                            }
                        });
                        dbox.spawn(text_node(
                            depth_txt,
                            fonts.font(&fonts.serif_bold, 15.0),
                            PARCHMENT_TEXT,
                        ));
                    });

                if in_battle {
                    pills
                        .spawn((
                            Node {
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(PANEL_BG),
                            BorderColor::all(BRASS_DIM),
                        ))
                        .with_children(|p| {
                            p.spawn((
                                playback::LiveHudRoundText,
                                Text::new(third_pill_txt),
                                fonts.font(&fonts.serif_bold, 15.0),
                                TextColor(BRASS),
                                TextLayout::new_with_linebreak(LineBreak::NoWrap),
                            ));
                        });
                } else {
                    spawn_hud_pill(pills, fonts, &third_pill_txt, BRASS);
                }
                spawn_hud_pill(pills, fonts, &format!("INK  {hud_ink}"), COBALT_ACCENT);
            });

            // Right: clean action button only (transient feedback lives in `OutworldToastRoot` at right: 176px!).
            bar.spawn(Node {
                min_width: Val::Px(148.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexEnd,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|right| {
                if let Some((label, btn_kind, active, is_danger)) = right_btn {
                    right
                        .spawn((
                            Button,
                            btn_kind,
                            Node {
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(if is_danger {
                                Color::srgba(0.32, 0.10, 0.10, 0.94)
                            } else if active {
                                Color::srgba(0.72, 0.59, 0.36, 0.22)
                            } else {
                                PANEL_BG
                            }),
                            BorderColor::all(if is_danger {
                                CRIMSON_ACCENT
                            } else if active {
                                BRASS
                            } else {
                                BRASS_DIM
                            }),
                        ))
                        .with_children(|b| {
                            b.spawn(text_node(
                                label,
                                fonts.font(&fonts.serif_bold, 14.0),
                                PARCHMENT_TEXT,
                            ));
                        });
                }
            });
        });
}

fn spawn_hud_pill(
    parent: &mut ChildSpawnerCommands,
    fonts: &CardFonts,
    label: &str,
    color: Color,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|p| {
            spawn_rich_text(p, label, fonts.font(&fonts.serif_bold, 15.0), fonts, color);
        });
}

fn spawn_bottom_tray(
    parent: &mut ChildSpawnerCommands,
    session: &OutworldSession,
    _outpost_ui: &outpost::OutpostUiState,
    fonts: &CardFonts,
    art: &CardArtEngine,
    images: &mut Assets<Image>,
    cache: &mut OutworldCardTextureCache,
) {
    // During active Battle Playback (until `pb.finished`), ALWAYS render pre-fight Hand & Belt snapshots
    // so loot cards NEVER spoil the outcome mid-fight and wipes/champion wins never swap to Outpost Pack!
    let live_playback = session.playback.as_ref().filter(|p| !p.finished);
    let terminal_playback = session
        .playback
        .as_ref()
        .filter(|p| p.finished && session.state.expedition.is_none());
    let in_expedition =
        live_playback.is_some() || terminal_playback.is_some() || session.state.expedition.is_some();
    let in_battle_prep = session.screen == OutworldScreen::BattlePrep
        && session
            .state
            .expedition
            .as_ref()
            .is_some_and(|e| e.phase == ExpeditionPhase::BattlePrep);
    let read_only_hand = matches!(
        session.screen,
        OutworldScreen::MapOverlay | OutworldScreen::BattlePlayback
    ) || session.state.expedition.as_ref().is_some_and(|e| {
        matches!(
            e.phase,
            ExpeditionPhase::ShrineResolved { .. } | ExpeditionPhase::PostBattle(_)
        )
    });
    let terminal_hand_buf: [Option<CardInstance>; MAX_HAND_SLOTS];
    let hand_slice: &[Option<CardInstance>; MAX_HAND_SLOTS] = if let Some(pb) = live_playback {
        &pb.pre_hand
    } else if let Some(pb) = terminal_playback {
        terminal_hand_buf = std::array::from_fn(|i| {
            if pb.report.wiped {
                if i == SAFE_SLOT_INDEX {
                    pb.report.safe_slot_rescued.clone()
                } else {
                    None
                }
            } else {
                pb.pre_hand[i].clone()
            }
        });
        &terminal_hand_buf
    } else {
        match &session.state.expedition {
            Some(exp) => &exp.hand,
            None => &session.state.pack,
        }
    };
    let belt_slice = if let Some(pb) = live_playback {
        pb.pre_belt.as_slice()
    } else if let Some(pb) = terminal_playback {
        if pb.report.wiped {
            &[]
        } else {
            pb.pre_belt.as_slice()
        }
    } else {
        match &session.state.expedition {
            Some(exp) => exp.aura_belt.as_slice(),
            None => session.state.aura_belt.as_slice(),
        }
    };
    let hand_count = hand_slice.iter().filter(|s| s.is_some()).count();

    parent
        .spawn((
            Node {
                width: Val::Px(DESIGN_W),
                height: Val::Px(BOTTOM_TRAY_H),
                padding: UiRect::axes(Val::Px(22.0), Val::Px(6.0)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::top(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(OBSIDIAN),
            BorderColor::all(BRASS_DIM),
        ))
        .with_children(|tray| {
            // Left: 3-slot uniform `84×84` square Aura Relic portrait art Belt.
            tray.spawn(Node {
                width: Val::Px(296.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                align_items: AlignItems::FlexStart,
                ..default()
            })
            .with_children(|belt_col| {
                belt_col
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|bh| {
                        bh.spawn(text_node(
                            format!("AURA BELT  {}/{MAX_AURA_BELT}", belt_slice.len()),
                            fonts.font(&fonts.serif_bold, 14.0),
                            BRASS,
                        ));
                        for i in 0..MAX_AURA_BELT {
                            let on = i < belt_slice.len();
                            bh.spawn((
                                Node {
                                    width: Val::Px(8.0),
                                    height: Val::Px(8.0),
                                    border: UiRect::all(Val::Px(1.2)),
                                    ..default()
                                },
                                BackgroundColor(if on { BRASS } else { Color::NONE }),
                                BorderColor::all(BRASS),
                                UiTransform::from_rotation(Rot2::FRAC_PI_4),
                            ));
                        }
                    });
                belt_col
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(12.0),
                        align_items: AlignItems::FlexStart,
                        ..default()
                    })
                    .with_children(|row| {
                        for idx in 0..MAX_AURA_BELT {
                            let selected = session.selected_belt_slot == Some(idx);
                            if let Some(a) = belt_slice.get(idx) {
                                let (accent, _) = outpost::aura_accent_colors(a.aura);
                                let mut wrap = row.spawn((
                                    outpost::OutpostHoverTarget::BeltAura(a.aura),
                                    Node {
                                        width: Val::Px(AURA_TOKEN_SZ),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: Val::Px(4.0),
                                        ..default()
                                    },
                                ));
                                if in_battle_prep {
                                    wrap.insert(battle_prep::PrepBeltSlotNode(idx));
                                }
                                wrap.with_children(|col| {
                                    outpost::spawn_aura_relic_token(
                                        col,
                                        a.aura,
                                        Some(a.charges),
                                        false,
                                        selected,
                                        art,
                                        fonts,
                                        images,
                                        cache,
                                    );
                                    col.spawn(text_node(
                                        crate::cards::aura(a.aura).name,
                                        fonts.font(&fonts.serif_bold, 13.0),
                                        accent,
                                    ));
                                });
                            } else {
                                row.spawn(Node {
                                    width: Val::Px(AURA_TOKEN_SZ),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    row_gap: Val::Px(4.0),
                                    ..default()
                                })
                                .with_children(|col| {
                                    col.spawn((
                                        Node {
                                            width: Val::Px(AURA_TOKEN_SZ),
                                            height: Val::Px(AURA_TOKEN_SZ),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border: UiRect::all(Val::Px(1.2)),
                                            border_radius: BorderRadius::all(Val::Px(7.0)),
                                            ..default()
                                        },
                                        BackgroundColor(SLOT_BG),
                                        BorderColor::all(BRASS_DIM),
                                    ))
                                    .with_children(|empty| {
                                        empty.spawn(text_node(
                                            "EMPTY",
                                            fonts.font(&fonts.serif_regular, 10.5),
                                            MUTED_TEXT,
                                        ));
                                    });
                                });
                            }
                        }
                    });
                belt_col.spawn(text_node(
                    if in_battle_prep {
                        "DRAG OR CLICK TO ARM · 1 FIGHT"
                    } else {
                        "ARMED AURAS LAST 1 FIGHT"
                    },
                    fonts.font(&fonts.serif_regular, 10.5),
                    MUTED_TEXT,
                ));
            });

            // Center: 10-slot unified Hand at strict 0.55× scale (123×173), unobstructed faces + clean slot footer.
            tray.spawn((
                battle_prep::PrepHandDropZone,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    align_items: AlignItems::FlexStart,
                    ..default()
                },
            ))
            .with_children(|hand_col| {
                let header = if let Some(pb) = terminal_playback {
                    if pb.report.wiped {
                        if pb.report.safe_slot_rescued.is_some() {
                            "Expedition Wiped · Safe Slot #1 rescued to Stash".to_string()
                        } else {
                            "Expedition Wiped · Safe Slot #1 was empty".to_string()
                        }
                    } else if pb.report.loot_overflow.is_empty() {
                        "Expedition Banked · All Board, Hand & Crown Loot saved to Stash"
                            .to_string()
                    } else {
                        format!(
                            "Expedition Banked · Board & Hand saved ({} overflow loot discarded)",
                            pb.report.loot_overflow.len()
                        )
                    }
                } else if in_expedition {
                    format!(
                        "Hand {hand_count} / {MAX_HAND_SLOTS} · {} open for loot · Hover to read · Slot #1 = SAFE",
                        MAX_HAND_SLOTS - hand_count
                    )
                } else {
                    format!(
                        "Pack {hand_count} / {MAX_DEPART_PACK} · slots 9–10 stay open for loot · Hover to read · Slot #1 = SAFE"
                    )
                };
                hand_col.spawn(text_node(
                    header,
                    fonts.font(&fonts.serif_bold, 13.5),
                    PARCHMENT_TEXT,
                ));

                hand_col
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|slots| {
                        for (idx, maybe_card) in hand_slice.iter().enumerate() {
                            let is_safe = idx == SAFE_SLOT_INDEX;
                            let is_loot_reserved = !in_expedition && idx >= MAX_DEPART_PACK;
                            let is_selected = session.selected_hand_slot == Some(idx);
                            let center_x = 406.5 + idx as f32 * 131.0;

                            let border_col = if is_selected {
                                LEGENDARY_ORANGE
                            } else if is_safe {
                                BRASS
                            } else if is_loot_reserved {
                                Color::srgba(0.55, 0.45, 0.30, 0.35)
                            } else {
                                BRASS_DIM
                            };

                            slots
                                .spawn(Node {
                                    width: Val::Px(CARD_HAND_W),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    row_gap: Val::Px(3.0),
                                    ..default()
                                })
                                .with_children(|slot_wrap| {
                                    let mut slot_cmd = slot_wrap.spawn((
                                        outpost::PackSlotMarker(idx),
                                        inspect::HandHoverSlot {
                                            slot_idx: idx,
                                            center_x,
                                        },
                                        Node {
                                            width: Val::Px(CARD_HAND_W),
                                            height: Val::Px(CARD_HAND_H),
                                            flex_direction: FlexDirection::Column,
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            border: UiRect::all(Val::Px(
                                                if is_safe || is_selected { 2.5 } else { 1.2 },
                                            )),
                                            border_radius: BorderRadius::all(Val::Px(6.0)),
                                            ..default()
                                        },
                                        BackgroundColor(SLOT_BG),
                                        BorderColor::all(border_col),
                                    ));
                                    // On MapOverlay and BattlePlayback (non-draggable Hand), left-clicking zooms the card directly!
                                    if read_only_hand
                                        && let Some(card) = maybe_card
                                    {
                                        slot_cmd.insert(inspect::ClickToZoomCard {
                                            subject: inspect::CardInspectSubject::Instance(
                                                card.clone(),
                                            ),
                                            quick_action: None,
                                        });
                                    }
                                    slot_cmd.with_children(|s| {
                                        if let Some(card) = maybe_card {
                                            if let Some(tex) = cache.get_or_render_instance(
                                                art,
                                                images,
                                                &session.defs,
                                                card,
                                            ) {
                                                s.spawn((
                                                    ImageNode {
                                                        image: tex,
                                                        color: if is_selected {
                                                            Color::srgba(0.75, 0.75, 0.78, 0.28)
                                                        } else {
                                                            Color::WHITE
                                                        },
                                                        ..default()
                                                    },
                                                    Node {
                                                        width: Val::Px(CARD_HAND_W - 4.0),
                                                        height: Val::Px(CARD_HAND_H - 4.0),
                                                        border_radius: BorderRadius::all(
                                                            Val::Px(4.0),
                                                        ),
                                                        overflow: Overflow::clip(),
                                                        ..default()
                                                    },
                                                    Pickable::IGNORE,
                                                ));
                                            }
                                            if is_selected {
                                                s.spawn((
                                                    Node {
                                                        position_type: PositionType::Absolute,
                                                        left: Val::Px(0.0),
                                                        right: Val::Px(0.0),
                                                        top: Val::Px(72.0),
                                                        height: Val::Px(24.0),
                                                        align_items: AlignItems::Center,
                                                        justify_content: JustifyContent::Center,
                                                        border: UiRect::vertical(Val::Px(1.0)),
                                                        ..default()
                                                    },
                                                    BackgroundColor(Color::srgba(
                                                        0.04, 0.04, 0.06, 0.92,
                                                    )),
                                                    BorderColor::all(BRASS),
                                                    Pickable::IGNORE,
                                                ))
                                                .with_children(|tag| {
                                                    tag.spawn(text_node(
                                                        "LIFTED",
                                                        fonts.font(&fonts.serif_bold, 11.5),
                                                        BRASS,
                                                    ));
                                                });
                                            }
                                        }
                                    });

                                    // Single clean slot label UNDER the card (padlock neatly beside `1 · SAFE` — zero corner straddling & zero double empty labels!).
                                    slot_wrap
                                        .spawn(Node {
                                            flex_direction: FlexDirection::Row,
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            column_gap: Val::Px(4.0),
                                            height: Val::Px(16.0),
                                            ..default()
                                        })
                                        .with_children(|foot| {
                                            if is_safe {
                                                outpost::spawn_safe_lock_badge(foot);
                                            }
                                            let foot_lbl = if is_safe {
                                                "1 · SAFE".to_string()
                                            } else if is_loot_reserved {
                                                format!("LOOT {}", idx + 1)
                                            } else {
                                                format!("{}", idx + 1)
                                            };
                                            foot.spawn(text_node(
                                                foot_lbl,
                                                fonts.font(&fonts.serif_bold, 10.5),
                                                if is_safe { BRASS } else { MUTED_TEXT },
                                            ));
                                        });
                                });
                        }
                    });
            });

            // Right: Live Playback Dock during Battle, or Primary Action CTA (`Depart`, `March`, `Fight`, `Continue`).
            if session.screen == OutworldScreen::BattlePlayback
                && let Some(pb) = &session.playback
            {
                playback::spawn_playback_dock(tray, pb, fonts);
                return;
            }

            let (cta_above, cta_label, cta_below, cta_btn, cta_disabled) =
                match (&session.state.expedition, session.screen) {
                    (None, OutworldScreen::MapOverlay) => (
                        "Outpost Route Preview".to_string(),
                        "BACK TO OUTPOST".to_string(),
                        "Close Route Preview · Esc".to_string(),
                        OutworldUiButton::ToggleMapOverlay,
                        false,
                    ),
                    (None, _) => (
                        format!(
                            "{hand_count} card{} · {} aura{}",
                            if hand_count == 1 { "" } else { "s" },
                            belt_slice.len(),
                            if belt_slice.len() == 1 { "" } else { "s" }
                        ),
                        "DEPART".to_string(),
                        format!("{} waits at D10", session.state.active_champion.name),
                        OutworldUiButton::Depart,
                        hand_count == 0,
                    ),
                    (Some(exp), OutworldScreen::MapOverlay) => {
                        if exp.phase != ExpeditionPhase::MapChoice {
                            (
                                format!("Depth {} in progress", exp.depth.max(1)),
                                "BACK TO BATTLE".to_string(),
                                "Close Route Preview".to_string(),
                                OutworldUiButton::ToggleMapOverlay,
                                false,
                            )
                        } else {
                            let reachable = exp.reachable_nodes();
                            let sel_reachable = session
                                .selected_map_node
                                .filter(|id| reachable.contains(id))
                                .and_then(|id| exp.map.node(id));
                            if let Some(n) = sel_reachable {
                                if matches!(n.kind, NodeKind::Exit) {
                                    (
                                        format!("D{} · Exit Gate", n.depth),
                                        "EXTRACT".to_string(),
                                        "Bank Board + Hand to Stash".to_string(),
                                        OutworldUiButton::MarchSelectedNode,
                                        false,
                                    )
                                } else {
                                    (
                                        format!("D{} · {}", n.depth, n.kind.short_label()),
                                        "MARCH".to_string(),
                                        format!(
                                            "{}★ budget · or double-click",
                                            depth_tier_budget(n.depth)
                                        ),
                                        OutworldUiButton::MarchSelectedNode,
                                        false,
                                    )
                                }
                            } else {
                                let next_d = reachable
                                    .first()
                                    .and_then(|&id| exp.map.node(id))
                                    .map(|n| n.depth)
                                    .unwrap_or(exp.depth + 1);
                                (
                                    "Inspecting Future Node".to_string(),
                                    "MARCH".to_string(),
                                    format!("Select a glowing D{next_d} node"),
                                    OutworldUiButton::MarchSelectedNode,
                                    true,
                                )
                            }
                        }
                    }
                    (Some(exp), OutworldScreen::BattlePrep) => match &exp.phase {
                        ExpeditionPhase::BattlePrep => {
                            let empty_board = exp.board_card_count() == 0;
                            (
                                if empty_board {
                                    "Place at least 1 card".to_string()
                                } else {
                                    format!(
                                        "{} / {}★ placed",
                                        exp.board_budget_used(&session.defs),
                                        exp.tier_budget()
                                    )
                                },
                                "FIGHT".to_string(),
                                if empty_board {
                                    "Drag from Hand to lane".to_string()
                                } else {
                                    "Space to begin battle".to_string()
                                },
                                OutworldUiButton::Fight,
                                empty_board,
                            )
                        }
                        ExpeditionPhase::PostBattle(_) | ExpeditionPhase::ShrineResolved { .. } => (
                            "Encounter Complete".to_string(),
                            "CONTINUE".to_string(),
                            "Open Route Map".to_string(),
                            OutworldUiButton::ContinueAfterFight,
                            false,
                        ),
                        ExpeditionPhase::StarterDraft | ExpeditionPhase::MapChoice => (
                            "Pick Next Node".to_string(),
                            "OPEN MAP".to_string(),
                            "Choose Fork".to_string(),
                            OutworldUiButton::ToggleMapOverlay,
                            false,
                        ),
                    },
                    (
                        Some(_),
                        OutworldScreen::Outpost
                        | OutworldScreen::BattlePlayback
                        | OutworldScreen::RarityLadder,
                    ) => (
                        "Active Expedition".to_string(),
                        "RESUME".to_string(),
                        "Return to Route".to_string(),
                        OutworldUiButton::ToggleMapOverlay,
                        false,
                    ),
                };

            tray.spawn(Node {
                width: Val::Px(224.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|cta_col| {
                cta_col.spawn(text_node(
                    cta_above,
                    fonts.font(&fonts.serif_bold, 12.5),
                    if cta_disabled { BRASS } else { MUTED_TEXT },
                ));
                let mut btn_cmd = cta_col.spawn((
                    Node {
                        width: Val::Px(220.0),
                        height: Val::Px(84.0),
                        padding: UiRect::horizontal(Val::Px(12.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(if cta_disabled {
                        Color::srgba(0.28, 0.24, 0.18, 0.65)
                    } else {
                        BRASS
                    }),
                    BorderColor::all(if cta_disabled { BRASS_DIM } else { PARCHMENT_TEXT }),
                ));
                if !cta_disabled {
                    btn_cmd.insert((Button, cta_btn));
                }
                let cta_font_size = if cta_label.len() >= 10 { 17.5 } else { 25.0 };
                btn_cmd.with_children(|cta| {
                    cta.spawn(text_node(
                        cta_label,
                        fonts.font(&fonts.serif_bold, cta_font_size),
                        if cta_disabled { MUTED_TEXT } else { DARK_INK },
                    ));
                });
                cta_col.spawn(text_node(
                    cta_below,
                    fonts.font(&fonts.serif_regular, 12.0),
                    MUTED_TEXT,
                ));
            });
        });
}

// ---------------------------------------------------------------------------
// Scripted `--outworld-walk <dir>` Vertical Walk Runner & Screenshot Capture
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WalkStage {
    WaitOutpost,
    CaptureOutpost,
    ShowHandHover,
    CaptureHandHover,
    ShowCardZoom,
    CaptureCardZoom,
    CloseCardZoom,
    OpenChampionInspect,
    CaptureChampionInspect,
    CloseChampionInspect,
    AuditDragFuse,
    AuditCaptureDragFuse,
    AuditRecruitKit,
    AuditCaptureRecruitKit,
    AuditConfirmReset,
    AuditCaptureConfirmReset,
    AuditOutpostMapPreview,
    AuditCaptureOutpostMapPreview,
    AuditStackZoom,
    AuditCaptureStackZoom,
    AuditWipeModal,
    AuditCaptureWipeModal,
    AuditChampionModal,
    AuditCaptureChampionModal,
    DepartToMap,
    CaptureMap,
    EnterDepth1Prep,
    CaptureLiftedPrep,
    FinishDepth1Prep,
    CaptureBattlePrep,
    OpenRoutePreview,
    CaptureRoutePreview,
    CloseRoutePreview,
    RunDepth1Fight,
    LivePlayback1xPerf,
    StepMidFight,
    CaptureMidFight,
    StepShieldOrSummon,
    CaptureShieldOrSummon,
    LivePlayback4xPerf,
    FinishDepth1Fight,
    CapturePostFight,
    ZoomPostFightLoot,
    CapturePostFightLootZoom,
    ClosePostFightLootZoom,
    AdvanceToDepth3Exit,
    CaptureExitGateSelect,
    EnterExitGate,
    CaptureExitBanked,
    ExitCountdown(u32),
}

#[derive(Resource)]
pub(crate) struct OutworldWalkRunner {
    output_dir: PathBuf,
    outpost_audit_only: bool,
    shadow_audit_only: bool,
    stage: WalkStage,
    wait_frames: u32,
    initial_stash_len: usize,
    saw_permanent_death: bool,
    saw_survivor: bool,
    saw_loot: bool,
    saw_aura_burn: bool,
    captured_midrun_map: bool,
    pending_archer_lane: usize,
    pending_exit_node: Option<NodeId>,
    perf_samples: Vec<(&'static str, f64, f64)>,
}

impl OutworldWalkRunner {
    fn new(output_dir: PathBuf) -> Self {
        let outpost_audit_only = std::env::var_os("OUTWORLD_OUTPOST_AUDIT").is_some();
    let shadow_audit_only = std::env::var_os("OUTWORLD_SHADOW_AUDIT").is_some();
        Self {
            output_dir,
            outpost_audit_only,
            shadow_audit_only,
            stage: WalkStage::WaitOutpost,
            wait_frames: 16,
            initial_stash_len: 0,
            saw_permanent_death: false,
            saw_survivor: false,
            saw_loot: false,
            saw_aura_burn: false,
            captured_midrun_map: false,
            pending_archer_lane: 0,
            pending_exit_node: None,
            perf_samples: Vec::new(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn drive_outworld_walk(
    mut commands: Commands,
    mut walk: ResMut<OutworldWalkRunner>,
    mut session: ResMut<OutworldSession>,
    mut outpost_ui: ResMut<outpost::OutpostUiState>,
    mut overlay: ResMut<inspect::OutworldOverlayState>,
    diagnostics: Res<DiagnosticsStore>,
    mut actions: MessageWriter<OutworldAction>,
    mut exit: MessageWriter<AppExit>,
) {
    if walk.wait_frames > 0 {
        walk.wait_frames -= 1;
        return;
    }

    let sample_perf = |diag: &DiagnosticsStore| -> Option<(f64, f64)> {
        let fps = diag
            .get(&FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|d| d.smoothed())?;
        let ms = diag
            .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
            .and_then(|d| d.smoothed())?;
        Some((fps, ms))
    };

    match walk.stage {
        WalkStage::WaitOutpost => {
            assert_eq!(session.screen, OutworldScreen::Outpost);
            assert_eq!(session.state.pack_count(), 8);
            assert_eq!(session.state.aura_belt.len(), 1);
            assert!(session.state.pack[SAFE_SLOT_INDEX].is_some());
            walk.initial_stash_len = session.state.stash.len();
            walk.stage = WalkStage::CaptureOutpost;
            walk.wait_frames = 4;
        }
        WalkStage::CaptureOutpost => {
            if let Some((fps, ms)) = sample_perf(&diagnostics) {
                walk.perf_samples.push(("outpost", fps, ms));
            }
            let p = walk.output_dir.join("outpost.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::ShowHandHover;
            walk.wait_frames = 10;
        }
        WalkStage::ShowHandHover => {
            if let Some(card) = session.state.pack[SAFE_SLOT_INDEX].clone() {
                overlay.hand_preview = Some(inspect::HandCardPreview {
                    slot_idx: SAFE_SLOT_INDEX,
                    card,
                    center_x: 406.5,
                    is_safe: true,
                });
                overlay.hover_dirty = true;
            }
            walk.stage = WalkStage::CaptureHandHover;
            walk.wait_frames = 10;
        }
        WalkStage::CaptureHandHover => {
            let p = walk.output_dir.join("outpost_hand_hover.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::ShowCardZoom;
            walk.wait_frames = 10;
        }
        WalkStage::ShowCardZoom => {
            overlay.clear_hover();
            if let Some(card) = session.state.stash.iter().find(|c| c.mark.is_some()).cloned() {
                let ink_gain = card.rarity.salvage_ink();
                let id = card.id;
                session.zoomed_card = Some(inspect::ZoomedCard {
                    subject: inspect::CardInspectSubject::Instance(card),
                    quick_action: Some(inspect::ZoomQuickAction::PackFromStash(id)),
                    salvage_id: Some((id, ink_gain)),
                });
                overlay.zoom_dirty = true;
            }
            walk.stage = WalkStage::CaptureCardZoom;
            walk.wait_frames = 10;
        }
        WalkStage::CaptureCardZoom => {
            let p = walk.output_dir.join("card_zoom.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::CloseCardZoom;
            walk.wait_frames = 8;
        }
        WalkStage::CloseCardZoom => {
            session.zoomed_card = None;
            overlay.zoom_dirty = true;
            walk.stage = WalkStage::OpenChampionInspect;
            walk.wait_frames = 8;
        }
        WalkStage::OpenChampionInspect => {
            outpost_ui.champion_inspect = true;
            session.dirty = true;
            walk.stage = WalkStage::CaptureChampionInspect;
            walk.wait_frames = 10;
        }
        WalkStage::CaptureChampionInspect => {
            let p = walk.output_dir.join("champion_inspect.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::CloseChampionInspect;
            walk.wait_frames = 10;
        }
        WalkStage::CloseChampionInspect => {
            outpost_ui.champion_inspect = false;
            session.dirty = true;
            walk.stage = if walk.outpost_audit_only {
                WalkStage::AuditDragFuse
            } else {
                WalkStage::DepartToMap
            };
            walk.wait_frames = 8;
        }
        WalkStage::AuditDragFuse => {
            // Stage active Drag-to-Fuse preview (★ Dual Wielder hovered over ★ Beastmaster -> Pack Leader Epic).
            let pair: Option<(CardInstanceId, CardInstanceId, &'static str, Rarity)> = session
                .state
                .stash
                .iter()
                .find_map(|a| {
                    session.state.stash.iter().find_map(|b| {
                        session
                            .state
                            .preview_stash_fusion(a.id, b.id)
                            .map(|(res, rar)| (a.id, b.id, res, rar))
                    })
                });
            if let Some((a_id, b_id, res, rar)) = pair {
                outpost_ui.drag = Some(outpost::OutpostDrag {
                    source: outpost::DragSource::Stash(a_id),
                    press_design: Vec2::new(558.0, 620.0),
                    cursor_design: Vec2::new(620.0, 560.0),
                    dragging: true,
                    hovered_fuse_partner: Some((b_id, res, rar)),
                    hovered_salvage: false,
                    hovered_pack_slot: None,
                    hovered_stash_area: false,
                });
                session.drag_overlay_dirty = true;
            }
            walk.stage = WalkStage::AuditCaptureDragFuse;
            walk.wait_frames = 10;
        }
        WalkStage::AuditCaptureDragFuse => {
            let p = walk.output_dir.join("outpost_drag_fuse.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::AuditRecruitKit;
            walk.wait_frames = 10;
        }
        WalkStage::AuditRecruitKit => {
            outpost_ui.drag = None;
            session.drag_overlay_dirty = true;
            // Salvage down to 3 cards so Recruit Kit `< 4` banner & Ink balance feedback appear.
            while session.state.stash.len() > 3 {
                let id = session.state.stash.last().unwrap().id;
                let _ = session.state.salvage_stash_card(id);
            }
            assert!(session.state.recruit_kit_available());
            outpost_ui.tooltip = Some(outpost::OutpostTooltip::SafeSlot);
            session.dirty = true;
            walk.stage = WalkStage::AuditCaptureRecruitKit;
            walk.wait_frames = 10;
        }
        WalkStage::AuditCaptureRecruitKit => {
            let p = walk.output_dir.join("outpost_recruit_kit.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::AuditConfirmReset;
            walk.wait_frames = 10;
        }
        WalkStage::AuditConfirmReset => {
            // Trigger 1st click of 2-step Reset Profile confirmation so Top HUD shows crimson "Confirm Reset?".
            session.reset_confirm_ttl = 4.0;
            session.dirty = true;
            walk.stage = WalkStage::AuditCaptureConfirmReset;
            walk.wait_frames = 8;
        }
        WalkStage::AuditCaptureConfirmReset => {
            let p = walk.output_dir.join("outpost_confirm_reset.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::AuditOutpostMapPreview;
            walk.wait_frames = 8;
        }
        WalkStage::AuditOutpostMapPreview => {
            session.reset_confirm_ttl = 0.0;
            actions.write(OutworldAction::ToggleMapOverlay);
            walk.stage = WalkStage::AuditCaptureOutpostMapPreview;
            walk.wait_frames = 10;
        }
        WalkStage::AuditCaptureOutpostMapPreview => {
            assert_eq!(session.screen, OutworldScreen::MapOverlay);
            let p = walk.output_dir.join("outpost_map_preview.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::AuditStackZoom;
            walk.wait_frames = 8;
        }
        WalkStage::AuditStackZoom => {
            // Stage a 4-deep stack in Battle Prep and open `+N more` Buried Stack Browser (`< PREV / NEXT >`)!
            let defs = session.defs.clone();
            let mut stack_state = OutworldState::new(0xA2E4_0055);
            let _ = stack_state.depart();
            let nid = stack_state.expedition.as_ref().unwrap().reachable_nodes()[0];
            let _ = stack_state.choose_node(nid);
            if let Some(exp) = stack_state.expedition.as_mut() {
                exp.depth = 6; // high budget so 4 stacked cards fit cleanly
            }
            for slot in [1, 2, 3, 4] {
                let _ = stack_state.place_from_hand(slot, 1, StackEdge::Above, &defs);
            }
            let buried_items: Vec<inspect::ZoomStackEntry> = stack_state
                .expedition
                .as_ref()
                .unwrap()
                .board[1][..3]
                .iter()
                .enumerate()
                .rev()
                .map(|(sidx, c)| {
                    (
                        inspect::CardInspectSubject::Instance(c.clone()),
                        Some(inspect::ZoomQuickAction::ReturnBoardCard {
                            lane: 1,
                            stack_idx: sidx,
                        }),
                    )
                })
                .collect();
            let (first_subj, first_qa) = buried_items[0].clone();
            session.state = stack_state;
            session.screen = OutworldScreen::BattlePrep;
            overlay.zoom_stack = Some((buried_items, 0));
            session.zoomed_card = Some(inspect::ZoomedCard {
                subject: first_subj,
                quick_action: first_qa,
                salvage_id: None,
            });
            overlay.zoom_dirty = true;
            session.dirty = true;
            walk.stage = WalkStage::AuditCaptureStackZoom;
            walk.wait_frames = 10;
        }
        WalkStage::AuditCaptureStackZoom => {
            let p = walk.output_dir.join("battle_prep_stack_zoom.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::AuditWipeModal;
            walk.wait_frames = 8;
        }
        WalkStage::AuditWipeModal => {
            session.zoomed_card = None;
            overlay.zoom_stack = None;
            overlay.zoom_dirty = true;
            // Construct a realistic Wipe Post-Battle modal with named lost Board + Hand cards & Safe Slot #1 rescued!
            session.reset_confirm_ttl = 0.0;
            let defs = session.defs.clone();
            let mut wipe_state = OutworldState::new(0xA2E4_0099);
            let _ = wipe_state.depart();
            let nid = wipe_state
                .expedition
                .as_ref()
                .unwrap()
                .reachable_nodes()[0];
            let _ = wipe_state.choose_node(nid);
            if let Some(exp) = wipe_state.expedition.as_mut() {
                exp.hp = 1;
            }
            let _ = wipe_state.place_from_hand(1, 0, StackEdge::Above, &defs);
            let exp = wipe_state.expedition.as_ref().unwrap();
            let pre_board = exp.board.clone();
            let pre_hand = exp.hand.clone();
            let pre_belt = exp.aura_belt.clone();
            let enc = exp.current_map_node().and_then(|n| n.kind.encounter()).cloned();
            let mut report = wipe_state.fight_current_node(&defs).unwrap();
            // Ensure wipe state even if D1 enemy rolled low damage.
            if !report.wiped {
                report.wiped = true;
                report.hp_after = 0;
                report.outcome = crate::battle::Outcome::Defeat;
                report.destroyed = pre_board
                    .iter()
                    .flatten()
                    .cloned()
                    .chain(pre_hand.iter().skip(1).flatten().cloned())
                    .collect();
                report.safe_slot_rescued = pre_hand[0].clone();
                report.loot_added.clear();
            }
            let mut pb = playback::BattlePlayback::start(
                report,
                10,
                false,
                pre_board,
                pre_hand,
                pre_belt,
                wipe_state.ink,
                enc,
            );
            pb.skip_to_end();
            session.state = wipe_state;
            session.playback = Some(pb);
            session.screen = OutworldScreen::BattlePlayback;
            session.dirty = true;
            walk.stage = WalkStage::AuditCaptureWipeModal;
            walk.wait_frames = 10;
        }
        WalkStage::AuditCaptureWipeModal => {
            let p = walk.output_dir.join("post_fight_wipe.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::AuditChampionModal;
            walk.wait_frames = 10;
        }
        WalkStage::AuditChampionModal => {
            // Run a 100% REAL Crown Champion fight against `active_champion` (Ilya · Ashen Warden)
            // so the Paladin/Reaper/Lich/Vampire/Hexer enemy board, Beat Log, HUD Round, committed
            // `survivor_cards` True progress, and 3 Crown Loot cards are all genuinely simulated!
            let defs = session.defs.clone();
            let mut champ_state = OutworldState::new(0xA2E4_0077);
            let _ = champ_state.depart();
            let champ_id = champ_state
                .expedition
                .as_ref()
                .unwrap()
                .map
                .nodes_at_depth(10)[0]
                .id;
            let enc = champ_state
                .expedition
                .as_ref()
                .unwrap()
                .map
                .node(champ_id)
                .and_then(|n| n.kind.encounter())
                .cloned();
            let mut next_id = 90_000u64;
            let mut mk = |name: &str, rarity: Rarity, fights: u8, is_true: bool| {
                next_id += 1;
                CardInstance {
                    id: next_id,
                    card_id: name.to_string(),
                    rarity,
                    mark: None,
                    fights_survived: fights,
                    is_true,
                    print_seed: next_id,
                    battle_token: None,
                }
            };
            if let Some(exp) = champ_state.expedition.as_mut() {
                exp.current_node = Some(champ_id);
                exp.depth = 10;
                exp.hp = MAX_EXPEDITION_HP;
                exp.phase = ExpeditionPhase::BattlePrep;
                // Legal, 100% obtainable 12★ Depth-10 counter squad (Lich is a forged Fusion so is_true = false;
                // Vampire marked Frugal so 3+3+3+2+1 = 12★) that genuinely defeats Ilya!
                exp.board[0] = vec![mk("Paladin", Rarity::Legendary, 2, false)];
                exp.board[1] = vec![mk("Berserker", Rarity::Legendary, 3, true)];
                exp.board[2] = vec![mk("Lich", Rarity::Legendary, 0, false)];
                let mut vamp = mk("Vampire", Rarity::Legendary, 2, false);
                vamp.mark = Some(CardMark::Frugal);
                exp.board[3] = vec![vamp];
                exp.board[4] = vec![mk("Dual Wielder", Rarity::Legendary, 3, true)];
                for lane in &exp.board {
                    for c in lane {
                        let def = defs.iter().find(|d| d.name == c.card_id).unwrap();
                        assert!(
                            !def.is_combined() || !c.is_true,
                            "Fusion {} cannot have is_true = true",
                            c.card_id
                        );
                    }
                }
                assert!(
                    exp.board_budget_used(&defs) <= exp.tier_budget(),
                    "Champion walkthrough squad ({}★) must stay within Depth-10 budget ({}★)",
                    exp.board_budget_used(&defs),
                    exp.tier_budget()
                );
                // Keep 3 open slots in Hand so all 3 Crown Loot cards fit cleanly.
                for slot in 5..MAX_HAND_SLOTS {
                    exp.hand[slot] = None;
                }
            }
            let (pre_board, pre_hand, pre_belt, pre_ink) = {
                let exp = champ_state.expedition.as_ref().unwrap();
                (
                    exp.board.clone(),
                    exp.hand.clone(),
                    exp.aura_belt.clone(),
                    champ_state.ink,
                )
            };
            let report = champ_state
                .fight_current_node(&defs)
                .expect("real Crown fight must resolve");
            assert_eq!(
                report.outcome,
                crate::battle::Outcome::Victory,
                "Depth-10 counter squad must defeat Champion in real simulation"
            );
            assert!(
                champ_state.expedition.is_none()
                    && champ_state
                        .last_extraction
                        .as_ref()
                        .is_some_and(|e| e.champion_defeated),
                "real Crown victory must bank expedition into Stash"
            );
            let mut pb = playback::BattlePlayback::start(
                report,
                25,
                false,
                pre_board,
                pre_hand,
                pre_belt,
                pre_ink,
                enc,
            );
            pb.skip_to_end();
            session.state = champ_state;
            session.playback = Some(pb);
            session.screen = OutworldScreen::BattlePlayback;
            session.dirty = true;
            walk.stage = WalkStage::AuditCaptureChampionModal;
            walk.wait_frames = 10;
        }
        WalkStage::AuditCaptureChampionModal => {
            let p = walk.output_dir.join("post_fight_champion.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            eprintln!("outpost_audit_ok: captured outpost, champion_inspect, outpost_drag_fuse, outpost_recruit_kit, outpost_confirm_reset, outpost_map_preview, battle_prep_stack_zoom, post_fight_wipe, post_fight_champion");
            walk.stage = WalkStage::ExitCountdown(18);
        }
        WalkStage::DepartToMap => {
            actions.write(OutworldAction::Depart);
            walk.stage = WalkStage::CaptureMap;
            walk.wait_frames = 14;
        }
        WalkStage::CaptureMap => {
            if let Some((fps, ms)) = sample_perf(&diagnostics) {
                walk.perf_samples.push(("map_overlay", fps, ms));
            }
            assert_eq!(session.screen, OutworldScreen::MapOverlay);
            let exp = session.state.expedition.as_ref().expect("departed");
            assert_eq!(exp.hp, MAX_EXPEDITION_HP);
            assert_eq!(exp.map.nodes_at_depth(10).len(), 1);
            if walk.shadow_audit_only {
                let shadow_id = exp
                    .reachable_nodes()
                    .into_iter()
                    .find(|&id| matches!(exp.map.node(id).unwrap().kind, NodeKind::Shadow { .. }))
                    .expect("Depth 1 Shadow node");
                actions.write(OutworldAction::EnterMapNode(shadow_id));
                actions.write(OutworldAction::PlaceFromHand {
                    hand_slot: 1,
                    lane: 1,
                    edge: StackEdge::Above,
                });
                walk.stage = WalkStage::CaptureBattlePrep;
                walk.wait_frames = 14;
                return;
            }
            let p = walk.output_dir.join("map_overlay.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::EnterDepth1Prep;
            walk.wait_frames = 12;
        }
        WalkStage::EnterDepth1Prep => {
            let exp = session.state.expedition.as_ref().expect("expedition");
            let d1_node = exp
                .reachable_nodes()
                .into_iter()
                .find(|&id| matches!(exp.map.node(id).unwrap().kind, NodeKind::Skirmish { .. }))
                .expect("Depth 1 Skirmish node");
            actions.write(OutworldAction::EnterMapNode(d1_node));

            // Pick lanes directly from the visible Depth 1 Skirmish encounter:
            // - Place Dragon Egg (slot 4, 1★, 0/2) opposite an enemy striker -> permanent death (hatches 3/2 Dragon)!
            // - Place Knight (slot 1, 1★, 1/3 Shield x2) + Belt Shield x2 in an active lane -> survivor persistence!
            // - Place Archer (slot 3, 1★, 2/2) in an open lane -> face damage + victory!
            let enc = exp
                .map
                .node(d1_node)
                .and_then(|n| n.kind.encounter())
                .expect("skirmish encounter");
            let occupied_lanes: Vec<usize> = (0..LANES).filter(|&l| !enc.lanes[l].is_empty()).collect();
            let open_lanes: Vec<usize> = (0..LANES).filter(|&l| enc.lanes[l].is_empty()).collect();

            let egg_lane = occupied_lanes.first().copied().unwrap_or(0);
            let knight_lane = occupied_lanes
                .get(1)
                .copied()
                .or_else(|| open_lanes.first().copied())
                .unwrap_or(1);
            let archer_lane = open_lanes
                .iter()
                .copied()
                .find(|&l| l != egg_lane && l != knight_lane)
                .unwrap_or(2);

            actions.write(OutworldAction::PlaceFromHand {
                hand_slot: 4, // Dragon Egg (1★)
                lane: egg_lane,
                edge: StackEdge::Above,
            });
            actions.write(OutworldAction::PlaceFromHand {
                hand_slot: 1, // Rare Knight (1★)
                lane: knight_lane,
                edge: StackEdge::Above,
            });
            actions.write(OutworldAction::ArmBeltAura {
                belt_idx: 0,
                lane: Some(knight_lane),
            });
            // Stage active occupied-lane drag of Archer (slot 3, 1★) over occupied Dragon Egg lane
            // so `battle_prep_lifted.png` verifies the real drag ghost + BOTH Above/Below split pills + budget chip!
            let drag_x = battle_prep::lane_left_x(egg_lane) + CARD_BOARD_W * 0.5;
            session.prep_drag = Some(battle_prep::PrepDrag {
                source: battle_prep::PrepDragSource::Hand(3),
                press_design: Vec2::new(800.0, 960.0),
                cursor_design: Vec2::new(drag_x, TOP_HUD_H + 536.0),
                dragging: true,
                hovered_lane: Some((egg_lane, StackEdge::Above)),
                hovered_hand_tray: false,
                hovered_board_area: true,
            });
            session.drag_overlay_dirty = true;
            walk.pending_archer_lane = archer_lane;
            walk.stage = WalkStage::CaptureLiftedPrep;
            walk.wait_frames = 12;
        }
        WalkStage::CaptureLiftedPrep => {
            assert_eq!(session.screen, OutworldScreen::BattlePrep);
            assert!(session.prep_drag.as_ref().is_some_and(|d| d.dragging));
            let p = walk.output_dir.join("battle_prep_lifted.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::FinishDepth1Prep;
            walk.wait_frames = 10;
        }
        WalkStage::FinishDepth1Prep => {
            session.prep_drag = None;
            session.drag_overlay_dirty = true;
            actions.write(OutworldAction::PlaceFromHand {
                hand_slot: 3, // Archer (1★)
                lane: walk.pending_archer_lane,
                edge: StackEdge::Above,
            });
            walk.stage = WalkStage::CaptureBattlePrep;
            walk.wait_frames = 12;
        }
        WalkStage::CaptureBattlePrep => {
            if let Some((fps, ms)) = sample_perf(&diagnostics) {
                walk.perf_samples.push(("battle_prep", fps, ms));
            }
            assert_eq!(session.screen, OutworldScreen::BattlePrep);
            if walk.shadow_audit_only {
                let p = walk.output_dir.join("battle_prep_shadow.png");
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(p));
                eprintln!("shadow_audit_ok: captured battle_prep_shadow.png");
                walk.stage = WalkStage::ExitCountdown(18);
                return;
            }
            let exp = session.state.expedition.as_ref().expect("battle prep");
            assert_eq!(exp.board_budget_used(&session.defs), 3);
            assert_eq!(exp.armed_auras.len(), 1);
            assert!(exp.safe_slot().is_some(), "Safe Slot #1 remains unplayed");
            let p = walk.output_dir.join("battle_prep.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::OpenRoutePreview;
            walk.wait_frames = 10;
        }
        WalkStage::OpenRoutePreview => {
            actions.write(OutworldAction::ToggleMapOverlay);
            walk.stage = WalkStage::CaptureRoutePreview;
            walk.wait_frames = 10;
        }
        WalkStage::CaptureRoutePreview => {
            assert_eq!(session.screen, OutworldScreen::MapOverlay);
            let p = walk.output_dir.join("map_route_preview.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::CloseRoutePreview;
            walk.wait_frames = 8;
        }
        WalkStage::CloseRoutePreview => {
            actions.write(OutworldAction::ToggleMapOverlay);
            walk.stage = WalkStage::RunDepth1Fight;
            walk.wait_frames = 10;
        }
        WalkStage::RunDepth1Fight => {
            actions.write(OutworldAction::Fight);
            // Let live 1× playback actually run for 28 active frames BEFORE sampling 1× FPS!
            walk.stage = WalkStage::LivePlayback1xPerf;
            walk.wait_frames = 28;
        }
        WalkStage::LivePlayback1xPerf => {
            assert_eq!(session.screen, OutworldScreen::BattlePlayback);
            assert!(session.playback.as_ref().is_some_and(|p| p.playing));
            if let Some((fps, ms)) = sample_perf(&diagnostics) {
                walk.perf_samples.push(("battle_playback_1x_active", fps, ms));
            }
            if let Some(pb) = session.playback.as_mut() {
                pb.reset_to_start();
            }
            walk.stage = WalkStage::StepMidFight;
            walk.wait_frames = 4;
        }
        WalkStage::StepMidFight => {
            // Advance live playback right to the first Strike beat mid-flight so we capture lunge + lance + Beat Log!
            if let Some(pb) = session.playback.as_mut() {
                pb.playing = false;
                for _ in 0..16 {
                    pb.step_once();
                    if pb.in_flight.is_some() {
                        pb.tick(0.28);
                    }
                    if !pb.lances.is_empty() {
                        break;
                    }
                }
                pb.step_mode = false; // hold frame cleanly on pause!
                pb.stage_dirty = true;
                pb.fx_dirty = true;
            }
            walk.stage = WalkStage::CaptureMidFight;
            walk.wait_frames = 6;
        }
        WalkStage::CaptureMidFight => {
            assert_eq!(session.screen, OutworldScreen::BattlePlayback);
            let p = walk.output_dir.join("battle_mid_fight.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::StepShieldOrSummon;
            walk.wait_frames = 6;
        }
        WalkStage::StepShieldOrSummon => {
            // Advance specifically to a REAL Shield BLOCKED beat (brass deflection lance + `BLOCKED` chip)!
            if let Some(pb) = session.playback.as_mut() {
                pb.playing = false;
                for _ in 0..32 {
                    pb.step_once();
                    if pb.in_flight.is_some() {
                        pb.tick(0.28);
                    }
                    let has_shield_block = pb.lances.iter().any(|l| l.blocked)
                        && pb.chips.iter().any(|c| c.text == "BLOCKED");
                    if has_shield_block || pb.finished {
                        break;
                    }
                }
                assert!(
                    pb.lances.iter().any(|l| l.blocked),
                    "expected a real Shield BLOCKED beat in D1 Knight vs Druid fight"
                );
                pb.step_mode = false;
                pb.stage_dirty = true;
                pb.fx_dirty = true;
            }
            walk.stage = WalkStage::CaptureShieldOrSummon;
            walk.wait_frames = 6;
        }
        WalkStage::CaptureShieldOrSummon => {
            let p = walk.output_dir.join("battle_shield_block.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            if let Some(pb) = session.playback.as_mut() {
                pb.speed = 4.0;
                pb.playing = true;
            }
            walk.stage = WalkStage::LivePlayback4xPerf;
            walk.wait_frames = 30;
        }
        WalkStage::LivePlayback4xPerf => {
            if let Some((fps, ms)) = sample_perf(&diagnostics) {
                walk.perf_samples.push(("battle_playback_4x_active", fps, ms));
            }
            walk.stage = WalkStage::FinishDepth1Fight;
            walk.wait_frames = 4;
        }
        WalkStage::FinishDepth1Fight => {
            if let Some(pb) = session.playback.as_mut() {
                pb.skip_to_end();
                session.dirty = true;
            }
            walk.stage = WalkStage::CapturePostFight;
            walk.wait_frames = 10;
        }
        WalkStage::CapturePostFight => {
            let exp = session.state.expedition.as_ref().expect("survived D1");
            if let ExpeditionPhase::PostBattle(report) = &exp.phase {
                assert!(!report.wiped, "walk must survive D1");
                assert!(report.hp_after > 0 && report.hp_after <= MAX_EXPEDITION_HP);
                walk.saw_aura_burn |= report.auras_burned >= 1;
                walk.saw_survivor |= !report.survivors.is_empty();
                walk.saw_permanent_death |= !report.destroyed.is_empty();
                walk.saw_loot |= !report.loot_added.is_empty();
            } else {
                panic!("expected PostBattle after D1 Fight");
            }
            if let Some((fps, ms)) = sample_perf(&diagnostics) {
                walk.perf_samples.push(("post_fight", fps, ms));
            }
            let p = walk.output_dir.join("post_fight.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::ZoomPostFightLoot;
            walk.wait_frames = 8;
        }
        WalkStage::ZoomPostFightLoot => {
            // Open Zoom on the Post-Battle loot card to prove `GlobalZIndex(100)` renders cleanly ABOVE `GlobalZIndex(60)`!
            if let Some(pb) = session.playback.as_ref()
                && let Some(loot) = pb.report.loot_added.first()
            {
                session.zoomed_card = Some(inspect::ZoomedCard {
                    subject: inspect::CardInspectSubject::Instance(loot.clone()),
                    quick_action: None,
                    salvage_id: None,
                });
                overlay.zoom_dirty = true;
            }
            walk.stage = WalkStage::CapturePostFightLootZoom;
            walk.wait_frames = 8;
        }
        WalkStage::CapturePostFightLootZoom => {
            let p = walk.output_dir.join("post_fight_loot_zoom.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::ClosePostFightLootZoom;
            walk.wait_frames = 6;
        }
        WalkStage::ClosePostFightLootZoom => {
            session.zoomed_card = None;
            overlay.zoom_dirty = true;
            walk.stage = WalkStage::AdvanceToDepth3Exit;
            walk.wait_frames = 6;
        }
        WalkStage::AdvanceToDepth3Exit => {
            if session.playback.is_some() {
                actions.write(OutworldAction::ContinueAfterFight);
                walk.wait_frames = 6;
                return;
            }
            let Some(exp) = session.state.expedition.as_ref() else {
                walk.stage = WalkStage::CaptureExitBanked;
                walk.wait_frames = 10;
                return;
            };
            match &exp.phase {
                ExpeditionPhase::PostBattle(report) => {
                    walk.saw_survivor |= !report.survivors.is_empty();
                    walk.saw_permanent_death |= !report.destroyed.is_empty();
                    walk.saw_loot |= !report.loot_added.is_empty();
                    actions.write(OutworldAction::ContinueAfterFight);
                    walk.wait_frames = 6;
                }
                ExpeditionPhase::ShrineResolved { .. } => {
                    actions.write(OutworldAction::ContinueAfterFight);
                    walk.wait_frames = 6;
                }
                ExpeditionPhase::StarterDraft | ExpeditionPhase::MapChoice => {
                    let reachable = exp.reachable_nodes();
                    if !walk.captured_midrun_map && exp.depth >= 1 {
                        walk.captured_midrun_map = true;
                        let p = walk.output_dir.join("map_midrun.png");
                        commands
                            .spawn(Screenshot::primary_window())
                            .observe(save_to_disk(p));
                        walk.wait_frames = 10;
                        return;
                    }
                    // If Depth 3 Exit is reachable, select it first so `map_exit_gate.png` captures the `EXTRACT` CTA!
                    if let Some(exit_id) = reachable
                        .iter()
                        .copied()
                        .find(|&id| matches!(exp.map.node(id).unwrap().kind, NodeKind::Exit))
                    {
                        session.selected_map_node = Some(exit_id);
                        session.dirty = true;
                        walk.pending_exit_node = Some(exit_id);
                        walk.stage = WalkStage::CaptureExitGateSelect;
                        walk.wait_frames = 10;
                        return;
                    }
                    // Otherwise pick Depth 2 Skirmish (or Shrine if we already observed permanent death).
                    let target = if !walk.saw_permanent_death {
                        reachable
                            .iter()
                            .copied()
                            .find(|&id| {
                                matches!(exp.map.node(id).unwrap().kind, NodeKind::Skirmish { .. })
                            })
                            .unwrap_or(reachable[0])
                    } else {
                        reachable
                            .iter()
                            .copied()
                            .find(|&id| {
                                matches!(
                                    exp.map.node(id).unwrap().kind,
                                    NodeKind::Shrine { .. } | NodeKind::Skirmish { .. }
                                )
                            })
                            .unwrap_or(reachable[0])
                    };
                    actions.write(OutworldAction::EnterMapNode(target));
                    walk.wait_frames = 8;
                }
                ExpeditionPhase::BattlePrep => {
                    // Place one affordable card if board has room, then Fight!
                    let used = exp.board_budget_used(&session.defs);
                    let limit = exp.tier_budget();
                    let next_slot = (1..MAX_HAND_SLOTS).find(|&s| {
                        exp.hand[s].as_ref().is_some_and(|c| {
                            session
                                .def_named(&c.card_id)
                                .is_some_and(|d| used + c.effective_tier_cost(d) <= limit)
                        })
                    });
                    if let Some(slot) = next_slot {
                        let lane = (0..LANES)
                            .find(|&l| exp.board[l].is_empty())
                            .unwrap_or(0);
                        actions.write(OutworldAction::PlaceFromHand {
                            hand_slot: slot,
                            lane,
                            edge: StackEdge::Above,
                        });
                    }
                    actions.write(OutworldAction::Fight);
                    walk.wait_frames = 10;
                }
            }
        }
        WalkStage::CaptureExitGateSelect => {
            assert_eq!(session.screen, OutworldScreen::MapOverlay);
            let p = walk.output_dir.join("map_exit_gate.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::EnterExitGate;
            walk.wait_frames = 8;
        }
        WalkStage::EnterExitGate => {
            let exit_id = walk.pending_exit_node.expect("exit node");
            actions.write(OutworldAction::EnterMapNode(exit_id));
            walk.stage = WalkStage::CaptureExitBanked;
            walk.wait_frames = 14;
        }
        WalkStage::CaptureExitBanked => {
            assert!(session.state.expedition.is_none(), "must have extracted to Outpost");
            let summary = session
                .state
                .last_extraction
                .as_ref()
                .expect("ExtractionSummary populated");
            assert_eq!(summary.depth, 3);
            assert!(summary.cards_banked > 0);
            assert_eq!(
                session.state.stash.len(),
                walk.initial_stash_len + summary.cards_banked
            );
            assert!(walk.saw_aura_burn, "walk must burn a Belt Aura");
            assert!(walk.saw_survivor, "walk must show survivor persistence");
            assert!(walk.saw_loot, "walk must drop loot into open Hand slot");
            assert!(
                walk.saw_permanent_death,
                "walk must demonstrate permanent death of a fallen unit"
            );

            let perf_str = walk
                .perf_samples
                .iter()
                .map(|(k, fps, ms)| format!("{k}={fps:.1}fps/{ms:.2}ms"))
                .collect::<Vec<_>>()
                .join(" ");
            eprintln!(
                "outworld_walk_ok: depth={} banked={} stash={} hp={} permanent_death={} survivors={} loot={} aura_burned={} perf=[{}]",
                summary.depth,
                summary.cards_banked,
                session.state.stash.len(),
                summary.hp_remaining,
                walk.saw_permanent_death,
                walk.saw_survivor,
                walk.saw_loot,
                walk.saw_aura_burn,
                perf_str
            );

            let p = walk.output_dir.join("exit_banked.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            walk.stage = WalkStage::ExitCountdown(18);
        }
        WalkStage::ExitCountdown(rem) => {
            if rem > 0 {
                walk.stage = WalkStage::ExitCountdown(rem - 1);
            } else {
                exit.write(AppExit::Success);
            }
        }
    }
}
