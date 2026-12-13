//! Complete 1920×1080 Modular Blackletter Tabletop (`makscee/games#57`, Slice 1 `#58`).
//!
//! Coordinates:
//! - Dark ink-blue radial sky with film grain & twinkling starfield (`assets/shaders/desk.wgsl`)
//! - Dark-indigo corner-bracket `✧` sockets (`assets/shaders/socket.wgsl`)
//! - Blackletter `240:298` 3D card quads (`src/table.rs`) with single-sided 3D flip (`0°→+90°` swap `-90°→0°`)
//! - Disjoint UI modules:
//!   - [`crate::blackletter_shop`] (`42.1% | 15.8% | 42.1%` Shop & Champion preview, whole-shop Freeze)
//!   - [`crate::blackletter_battle`] (`39% | 22% | 39%` Battle, data-driven Vitals, Astrolabe spine, Modals)
//!   - [`crate::blackletter_log`] (`.book` Battle Log overlay bounded by `reached_frame_idx`)
//! - Deterministic CLI walk drivers: `--blackletter-walk`, `--blackletter-showcase`, `--grid-walk`, `--playback-walk`, `--opening-walk`.

pub(crate) mod action;
mod codex;
mod showcase;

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

use arena_of_ideas::{
    async_pvp::{ChampionRecord, TabletopOpponent},
    battle_playback::{
        OriginalLineupCard, StatusEffectGroup, StatusEffectKind as EffectKind, VitalsView,
        inspect_card_in_battle, revealed_copies, settle_once, snapshot_player_lineup,
    },
};

use crate::{
    blackletter_battle::{
        BATTLE_CARD_H, BATTLE_CARD_W, BATTLE_GRID_TOP, BATTLE_SPOTLIGHT_SCALE,
        BattleEnemyVitalsRoot, BattleShellRoot, BattleSpineBody, BattleYouVitalsRoot,
        DetailModalBody, DetailModalRoot, RecallBodyRoot, RecallOverlay, RunEndBodyRoot,
        RunEndModal, VerdictBodyRoot, VerdictModal, battle_grid_slot_center,
        battle_spotlight_center, battle_vitals_center, spawn_battle_shell, sync_battle_hud,
    },
    blackletter_log::{
        BattleIcons, BattleLogBodyRoot, BattleLogModalRoot, LOG_ROWS_PER_PAGE, LogArt,
        build_battle_log_rows, focus_log, spawn_battle_log_modal, sync_battle_log_modal,
    },
    blackletter_shop::{
        SHOP_CARD_H, SHOP_CARD_W, SHOP_SELL_LEFT, SHOP_SELL_TOP, SHOP_SELL_W, ShopCommandsBody,
        ShopMerchantControlsRoot, ShopNoticeBody, ShopRightTitleText, ShopSellBannerNode,
        ShopSellBannerText, ShopShellRoot, ShopSpineBody, in_shop_sell_banner,
        shop_board_slot_center, shop_offer_slot_center, spawn_shop_shell, sync_shop_hud,
    },
    card_ui::{CardArtEngine, CardFonts, GridCardRenderKey},
    grid_cards::{GridCardDef, GridCatalog, GridColor},
    grid_combat::{
        BattleFrame, BattleOutcome, BattleTrace, BeatOrigin, CardFaceState, EventTarget, FrameKind,
        GRID_SLOTS, GridBoardInput, GridSlotInput, ReflectKind, Side, simulate, slot_name,
    },
    grid_run::{BUY_COST, GridRunState, OwnedCard, OwnedSlot, RunStatus, ShopOffer},
    layout::{CAM_Z, DESIGN_H, DESIGN_W, PX_PER_UNIT, fit_fov, fit_scale, to_world_at},
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    table::{
        CARD_H, CARD_W, CardMeshes, DESK_Z, GridStage, REST_Z, SHADOW_Z, SOCKET_Z, TableCamera,
        cursor_on_plane_z,
    },
};

// ---------------------------------------------------------------------------
// Shared Blackletter Palette & Constants
// ---------------------------------------------------------------------------

const SPOTLIGHT_Z: f32 = 1.45;

const DRAG_GHOST_Z: f32 = 2.05;

pub(crate) const INK_MUTED: Color = Color::srgb(0.584, 0.620, 0.769); // #959ec4
pub(crate) const INK_LINE: Color = Color::srgb(0.298, 0.333, 0.463); // #4c5576
pub(crate) const INK_HAIR: Color = Color::srgba(0.514, 0.529, 0.639, 0.32); // #8387a352
pub(crate) const IVORY: Color = Color::srgb(0.965, 0.898, 0.769); // #f6e5c4
pub(crate) const IVORY_SOFT: Color = Color::srgb(0.910, 0.898, 0.871); // #e8e5de
pub(crate) const PALE_TEXT: Color = Color::srgb(0.765, 0.792, 0.878); // #c3cae0
pub(crate) const BRASS: Color = Color::srgb(0.776, 0.663, 0.463); // #c6a976
pub(crate) const BRASS_HI: Color = Color::srgb(0.957, 0.827, 0.506); // #f4d381
pub(crate) const BRASS_DIM: Color = Color::srgba(0.557, 0.486, 0.337, 0.60);
pub(crate) const DARK_INDIGO_PANEL: Color = Color::srgba(0.035, 0.047, 0.098, 0.97); // #090c19
pub(crate) const DARK_INDIGO_SUB: Color = Color::srgba(0.055, 0.071, 0.141, 0.96); // #0e1224
pub(crate) const DARK_INDIGO_BTN: Color = Color::srgba(0.047, 0.059, 0.114, 0.96);
pub(crate) const SCRIM_BG: Color = Color::srgba(0.008, 0.012, 0.043, 0.86); // #02030bdb
pub(crate) const SELL_BG: Color = Color::srgba(0.32, 0.09, 0.10, 0.96);
pub(crate) const CRIMSON: Color = Color::srgb(0.92, 0.34, 0.28);
pub(crate) const CRIMSON_LIFE: Color = Color::srgb(0.906, 0.482, 0.482); // #e77b7b
pub(crate) const HP_BAR_BG: Color = Color::srgb(0.090, 0.059, 0.098); // #170f19
pub(crate) const HP_BAR_FILL: Color = Color::srgb(0.835, 0.267, 0.275); // #d54446
pub(crate) const EMERALD: Color = Color::srgb(0.32, 0.86, 0.54);
pub(crate) const COBALT: Color = Color::srgb(0.36, 0.72, 0.98);
pub(crate) const SOLAR: Color = Color::srgb(0.95, 0.78, 0.32);
pub(crate) const VIOLET: Color = Color::srgb(0.72, 0.46, 0.95);
pub(crate) const TRAP_MAGENTA: Color = Color::srgb(0.96, 0.28, 0.48);
pub(crate) const ICE_TEXT: Color = Color::srgb(0.675, 0.847, 0.973); // #acd8f8
pub(crate) const ICE_ACTIVE_BG: Color = Color::srgb(0.122, 0.314, 0.455); // #1f5074
pub(crate) const ICE_ACTIVE_BORDER: Color = Color::srgb(0.635, 0.890, 1.0); // #a2e3ff
pub(crate) const SHIELD_BLUE: Color = Color::srgb(0.467, 0.800, 1.0); // #77ccff
pub(crate) const POISON_GREEN: Color = Color::srgb(0.694, 0.914, 0.471); // #b1e978

// ---------------------------------------------------------------------------
// Public Plugin & Walk Configs
// ---------------------------------------------------------------------------

pub const DEFAULT_TABLETOP_SEED: u64 = 0xA2E4_0053;

#[derive(Resource, Debug, Clone, Copy)]
pub struct TabletopSeed(pub u64, pub u32);

#[derive(Resource, Debug, Clone)]
pub struct GridWalkConfig {
    pub output_dir: PathBuf,
    pub seed: u64,
    pub playback_focus: bool,
    pub action_walk: bool,
}

#[derive(Resource, Debug, Clone)]
pub struct OpeningWalkConfig {
    pub output_dir: PathBuf,
    pub seed: u64,
}

#[derive(Resource, Debug, Clone)]
pub struct BlackletterWalkConfig {
    pub showcase: bool,
    pub output_dir: PathBuf,
    pub seed: u64,
}

pub struct GridTabletopPlugin;

impl Plugin for GridTabletopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<codex::Book>();
        app.add_systems(Startup, setup_grid_tabletop).add_systems(
            Update,
            (
                fit_grid_stage,
                drive_grid_walk.run_if(resource_exists::<GridWalkRunner>),
                drive_opening_walk.run_if(resource_exists::<OpeningWalkRunner>),
                showcase::drive.run_if(resource_exists::<showcase::Runner>),
                drive_blackletter_walk.run_if(resource_exists::<BlackletterWalkRunner>),
                (
                    handle_grid_buttons,
                    handle_grid_keyboard,
                    handle_pointer_interaction,
                    tick_autoplay_and_flips,
                )
                    .chain()
                    .run_if(|forge: Res<crate::forge_ui::ForgeStudio>| !forge.open)
                    .run_if(codex::playing),
                codex::input,
                crate::forge_ui::handle_forge_input.run_if(codex::playing),
                focus_log,
                crate::blackletter_shop::animate_gild,
                sync_grid_hud,
                reconcile_grid_scene,
                codex::draw,
                codex::animate,
                action::card_motion,
                action::animate,
                action::sound,
                action::type_size,
                crate::blackletter_battle::update_effect_tips,
            )
                .chain(),
        );
    }
}

// ---------------------------------------------------------------------------
// Shared Tabletop State & Components
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TablePhase {
    Prep,
    Battle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DragSource {
    Shop(usize),
    Owned(OwnedSlot),
}

#[derive(Debug, Clone)]
pub(crate) struct DragState {
    pub source: DragSource,
    pub card_id: String,
    pub copies: u8,
    pub warded: bool,
    pub start_pos: Vec2,
    pub design_pos: Vec2,
    pub moved: bool,
    pub over_sell: bool,
}

#[derive(Debug, Clone)]
struct ActiveFlipAnim {
    side: Side,
    slot: usize,
    elapsed: f32,
    duration: f32,
    to_tex: Handle<Image>,
    golden: bool,
    swapped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InspectedCard {
    pub card_id: String,
    pub copies: u8,
    pub warded: bool,
    pub sealed: bool,
    pub owned: bool,
    pub source_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaybackSpeed {
    Normal,
    Fast,
    Slow,
}

impl PlaybackSpeed {
    fn next(self) -> Self {
        match self {
            Self::Normal => Self::Fast,
            Self::Fast => Self::Slow,
            Self::Slow => Self::Normal,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "1×",
            Self::Fast => "2×",
            Self::Slow => "0.5×",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DetailModalContent {
    Guide(usize),
    ShopCard(InspectedCard),
    BattleCard {
        side: Side,
        slot: usize,
    },
    BattleEffect {
        side: Side,
        effect: EffectKind,
        history_page: usize,
        source_page: usize,
    },
    EffectGroup {
        side: Side,
        group: StatusEffectGroup,
    },
}

#[derive(Resource)]
pub(crate) struct GridTableState {
    pub run: GridRunState,
    pub phase: TablePhase,
    pub champion_inspect: bool,
    pub champion_record: ChampionRecord,
    pub champion_board: GridBoardInput,
    pub enemy_opponent: TabletopOpponent,
    pub enemy_board: GridBoardInput,
    pub battle: Option<BattleTrace>,
    pub battle_settled: bool,
    pub is_champion_battle: bool,
    pub verdict_open: bool,
    pub recall_held: bool,
    pub recall_btn_held: bool,
    pub recall_forced: bool,
    pub original_lineup: [Option<OriginalLineupCard>; GRID_SLOTS],
    pub frame_idx: usize,
    pub reached_frame_idx: usize,
    pub prev_frame_idx: Option<usize>,
    pub autoplay: bool,
    pub speed: PlaybackSpeed,
    pub autoplay_timer: f32,
    pub pause_after: Option<usize>,
    pub sequence: Option<action::Sequence>,
    pub reduced_motion: bool,
    pub order: bool,
    pub sound: bool,
    pub large_type: bool,
    pub undo_sale: Option<GridRunState>,
    pub notice_time: f32,
    pub full_log_open: bool,
    pub log_scroll_offset: usize,
    pub log_detail: Option<(usize, usize)>,
    pub practice: bool,
    pub shop_changes: Vec<(usize, String)>,
    pub change_time: f32,
    pub detail_modal: Option<DetailModalContent>,
    pub selected_shop_slot: Option<DragSource>,
    pub sell_banner_forced: bool,
    pub status_banner: String,
    pub shop_notice: usize,
    pub gild_flash: Option<(usize, f32)>,
    deal_time: Option<f32>,
    pub hovered_grid: Option<(Side, usize)>,
    pub drag: Option<DragState>,
    flips: Vec<ActiveFlipAnim>,
    pub dirty: bool,
}

impl GridTableState {
    pub fn turning(&self) -> bool {
        !self.flips.is_empty()
    }
    fn new_run_parts(seed: u64, rounds: u32) -> (GridRunState, ChampionRecord, TabletopOpponent) {
        let run = arena_of_ideas::campaign::campaign(seed, rounds);
        let champion = arena_of_ideas::campaign::champion(&run);
        let opponent = arena_of_ideas::campaign::opponent(&run, &champion);
        (run, champion, opponent)
    }

    fn assign_round_opponent(&mut self) {
        let opp = arena_of_ideas::campaign::opponent(&self.run, &self.champion_record);
        self.enemy_board = opp.board.clone();
        self.enemy_opponent = opp;
    }

    fn reset_run_for_seed(&mut self, seed: u64) {
        self.status_banner.clear();
        self.hovered_grid = None;
        self.pause_after = None;
        self.undo_sale = None;
        self.notice_time = 0.;
        self.change_time = 0.;
        self.practice = false;
        self.sequence = None;
        self.autoplay_timer = 0.;
        let (run, champion, opponent) = Self::new_run_parts(seed, self.run.final_round);
        self.run = run;
        self.champion_board = champion.board.slots.clone();
        self.champion_record = champion;
        self.enemy_board = opponent.board.clone();
        self.enemy_opponent = opponent;
        self.phase = TablePhase::Prep;
        self.shop_notice = 0;
        self.gild_flash = None;
        self.deal_time = None;
        self.champion_inspect = false;
        self.battle = None;
        self.battle_settled = false;
        self.is_champion_battle = false;
        self.verdict_open = false;
        self.recall_held = false;
        self.recall_btn_held = false;
        self.recall_forced = false;
        self.original_lineup = Default::default();
        self.frame_idx = 0;
        self.reached_frame_idx = 0;
        self.prev_frame_idx = None;
        self.autoplay = false;
        self.autoplay_timer = 0.0;
        self.full_log_open = false;
        self.log_scroll_offset = 0;
        self.detail_modal = None;
        self.selected_shop_slot = None;
        self.drag = None;
        self.flips.clear();
        self.dirty = true;
    }

    pub(crate) fn sell_banner_visible(&self) -> bool {
        self.phase == TablePhase::Prep
            && !self.champion_inspect
            && (self.sell_banner_forced
                || self
                    .drag
                    .as_ref()
                    .is_some_and(|d| d.moved && matches!(d.source, DragSource::Owned(_))))
    }

    fn set_frame(&mut self, next: usize) {
        self.sequence = None;
        self.autoplay_timer = 0.;
        self.dirty = true;
        let Some(trace) = &self.battle else { return };
        if trace.frames.is_empty() {
            return;
        }
        let clamped = next.min(trace.frames.len() - 1);
        if clamped != self.frame_idx {
            self.prev_frame_idx = Some(self.frame_idx);
            self.frame_idx = clamped;
            if self.pause_after == Some(clamped) {
                self.autoplay = false;
                self.pause_after = None;
            }
            self.reached_frame_idx = self.reached_frame_idx.max(clamped);
            self.detail_modal = None;
            self.dirty = true;
        }
    }

    fn shop_card(&self, source: DragSource) -> Option<InspectedCard> {
        Some(match source {
            DragSource::Shop(index) => InspectedCard {
                card_id: self.run.shop.get(index)?.as_ref()?.card_id.clone(),
                copies: 1,
                warded: false,
                sealed: false,
                owned: false,
                source_label: format!("The Merchant #{} ({BUY_COST}g)", index + 1),
            },
            DragSource::Owned(OwnedSlot::Grid(index)) => {
                let card = self.run.grid.get(index)?.as_ref()?;
                InspectedCard {
                    card_id: card.card_id.clone(),
                    copies: card.copies,
                    warded: card.next_battle_ward,
                    sealed: false,
                    owned: true,
                    source_label: format!("Your Board · {} (#{})", slot_name(index), index + 1),
                }
            }
            DragSource::Owned(OwnedSlot::Bench(_)) => return None,
        })
    }

    fn undo_trade(&mut self) {
        if let Some(old) = self.undo_sale.take() {
            self.run = old;
            self.selected_shop_slot = None;
            self.gild_flash = None;
            self.status_banner.clear();
            self.dirty = true;
        }
    }

    fn shop_action(&mut self, action: GridButton) {
        if self.phase != TablePhase::Prep
            || self.run.status != RunStatus::InProgress
            || self.drag.is_some()
            || self.detail_modal.is_some()
        {
            return;
        }

        self.notice_time = 2.;
        self.change_time = 0.;
        match action {
            GridButton::ToggleChampion => {
                self.champion_inspect = !self.champion_inspect;
                self.selected_shop_slot = None;
                self.sell_banner_forced = false;
                self.status_banner.clear();
            }
            GridButton::Fight if self.run.grid.iter().all(Option::is_none) => {
                self.status_banner = "Choose a card and place it on your board first.".into()
            }
            GridButton::Fight if self.champion_inspect && self.run.round < self.run.final_round => {
                self.shop_action(GridButton::ToggleChampion)
            }
            GridButton::Fight => {
                self.undo_sale = None;
                self.start_battle()
            }
            _ if self.champion_inspect => return,
            GridButton::NextNotice if !self.run.shop_log.is_empty() => {
                self.shop_notice = (self.shop_notice + 1) % self.run.shop_log.len();
            }
            GridButton::Reroll
                if self.run.gold <= BUY_COST && self.run.grid.iter().all(Option::is_none) =>
            {
                self.status_banner = "Keep 3 gold for your first card.".into()
            }
            GridButton::Reroll => {
                self.selected_shop_slot = None;
                self.status_banner = match self.run.reroll_shop() {
                    Ok(()) => {
                        self.undo_sale = None;
                        self.deal_time = Some(0.);
                        format!(
                            "Fresh cards from The Merchant (−{}g).",
                            crate::grid_run::REROLL_COST
                        )
                    }
                    Err(e) => format!("{e}."),
                };
            }
            GridButton::ToggleFreezeShop => {
                let Ok(frozen) = self.run.toggle_freeze_shop() else {
                    return;
                };
                self.selected_shop_slot = None;
                self.undo_sale = None;
                self.status_banner = if frozen {
                    "Shop frozen."
                } else {
                    "Shop thawed."
                }
                .into();
            }
            GridButton::InspectSelected => {
                if let Some(ic) = self.selected_shop_slot.and_then(|s| self.shop_card(s)) {
                    self.detail_modal = Some(DetailModalContent::ShopCard(ic));
                }
            }
            GridButton::SellSelected => {
                let old = self.run.clone();
                if let Some(DragSource::Owned(slot)) = self.selected_shop_slot
                    && self.run.grid.iter().flatten().count() == 1
                    && self
                        .run
                        .get_owned(slot)
                        .is_some_and(|c| c.sell_value() + self.run.gold < BUY_COST)
                {
                    self.status_banner = "Keep your last card until you can replace it.".into();
                    self.selected_shop_slot = None;
                    self.dirty = true;
                    return;
                }
                if let Some(DragSource::Owned(slot)) = self.selected_shop_slot
                    && let Ok(refund) = self.run.sell(slot)
                {
                    self.selected_shop_slot = None;
                    self.gild_flash = None;
                    self.undo_sale = Some(old);
                    self.status_banner = format!("Sold  +{refund}g");
                }
            }
            GridButton::CancelSelection => self.selected_shop_slot = None,
            _ => return,
        }
        self.dirty = true;
    }

    fn press_shop_card(&mut self, source: DragSource, cursor: Vec2, inspect: bool) {
        self.change_time = 0.;
        let Some(card) = self.shop_card(source) else {
            if !inspect
                && !self.champion_inspect
                && let (Some(selected), DragSource::Owned(target)) =
                    (self.selected_shop_slot, source)
            {
                apply_shop_move_or_buy(self, selected, target);
            }
            return;
        };
        if inspect || self.champion_inspect {
            self.detail_modal = Some(DetailModalContent::ShopCard(card));
        } else {
            self.drag = Some(DragState {
                source,
                card_id: card.card_id,
                copies: card.copies,
                warded: card.warded,
                start_pos: cursor,
                design_pos: cursor,
                moved: false,
                over_sell: false,
            });
        }
        self.dirty = true;
    }

    fn release_shop_card(&mut self, cursor: Vec2) {
        let Some(drag) = self.drag.take() else { return };
        if drag.moved {
            if matches!(drag.source, DragSource::Owned(_)) && in_shop_sell_banner(cursor) {
                self.selected_shop_slot = Some(drag.source);
                self.shop_action(GridButton::SellSelected);
            } else if let Some(slot) = (0..GRID_SLOTS).find(|&slot| {
                hit_rect(
                    cursor,
                    shop_board_slot_center(Side::You, slot),
                    SHOP_CARD_W,
                    SHOP_CARD_H,
                )
            }) {
                apply_shop_move_or_buy(self, drag.source, OwnedSlot::Grid(slot));
            }
        } else {
            match (self.selected_shop_slot, drag.source) {
                (Some(prev), clicked) if prev == clicked => {
                    self.shop_action(GridButton::InspectSelected)
                }
                (Some(prev), DragSource::Owned(target)) => {
                    apply_shop_move_or_buy(self, prev, target)
                }
                (_, clicked) => self.selected_shop_slot = Some(clicked),
            }
        }
        self.dirty = true;
    }

    fn watch_highlight(&mut self, i: usize) {
        self.jump_to_beat(i.saturating_sub(1));
        self.pause_after = Some(i);
        self.autoplay = true;
    }

    fn jump_to_beat(&mut self, index: usize) {
        self.pause_after = None;
        if self.phase != TablePhase::Battle || index > self.reached_frame_idx {
            return;
        }
        self.autoplay = false;
        self.autoplay_timer = 0.0;
        self.verdict_open = false;
        self.full_log_open = false;
        self.detail_modal = None;
        self.set_frame(index);
        // Restore the snapshot directly, without replaying a flip from the old cursor.
        self.prev_frame_idx = None;
        self.flips.clear();
        self.dirty = true;
    }

    fn log_rows(&self) -> Vec<crate::blackletter_log::BattleLogRowData> {
        self.battle.as_ref().map_or_else(Vec::new, |trace| {
            build_battle_log_rows(
                &self.run.catalog,
                trace,
                self.frame_idx,
                self.reached_frame_idx,
                self.is_champion_battle,
            )
        })
    }

    fn toggle_log(&mut self) {
        self.log_detail = None;
        self.full_log_open = !self.full_log_open;
        if self.full_log_open {
            self.autoplay = false;
            self.detail_modal = None;
            let rows = self.log_rows();
            self.log_scroll_offset = rows
                .iter()
                .position(|r| r.is_current)
                .unwrap_or_default()
                .min(rows.len().saturating_sub(LOG_ROWS_PER_PAGE));
        }
        self.dirty = true;
    }

    fn scroll_log(&mut self, rows: isize) {
        let max = self.log_rows().len().saturating_sub(LOG_ROWS_PER_PAGE);
        let offset = self.log_scroll_offset.saturating_add_signed(rows).min(max);
        if offset != self.log_scroll_offset {
            self.log_scroll_offset = offset;
            self.dirty = true;
        }
    }

    fn practice_battle(&mut self) {
        if self.phase != TablePhase::Prep || self.run.status != RunStatus::InProgress {
            return;
        }
        let mut sample = self.run.clone();
        sample.grid = default();
        sample.grid[0] = Some(OwnedCard::synthetic("pyromancer", 1));
        sample.grid[4] = Some(OwnedCard::synthetic("sun_idol", 1));
        let mut opponent: GridBoardInput = default();
        opponent[0] = Some(GridSlotInput::base("sun_idol"));
        opponent[1] = Some(GridSlotInput::base("cinder"));
        let trace = sample.fight(&opponent);
        self.original_lineup = snapshot_player_lineup(&sample);
        self.begin_trace(trace);
        self.practice = true;
        self.is_champion_battle = false;
    }

    fn review_final(&mut self) {
        if self.run.status == RunStatus::InProgress {
            return;
        }
        if let Some(trace) = self.run.last_battle.clone() {
            let last = trace.frames.len() - 1;
            self.begin_trace(trace);
            self.reached_frame_idx = last;
            self.battle_settled = true;
        }
    }

    fn start_battle(&mut self) {
        self.sequence = None;
        self.autoplay_timer = 0.;
        let enemy = self.enemy_board.clone();
        self.original_lineup = snapshot_player_lineup(&self.run);
        self.is_champion_battle = self.run.round == self.run.final_round;
        let trace = self.run.fight(&enemy);
        self.begin_trace(trace);
    }
    fn begin_trace(&mut self, trace: BattleTrace) {
        self.pause_after = None;
        self.practice = false;
        self.log_detail = None;
        self.change_time = 0.;
        self.sequence = None;
        self.battle = Some(trace);
        self.battle_settled = false;
        self.verdict_open = false;
        self.recall_held = false;
        self.recall_btn_held = false;
        self.recall_forced = false;
        self.frame_idx = 0;
        self.reached_frame_idx = 0;
        self.prev_frame_idx = None;
        self.phase = TablePhase::Battle;
        self.gild_flash = None;
        self.deal_time = None;
        self.champion_inspect = false;
        self.sell_banner_forced = false;
        self.selected_shop_slot = None;
        self.detail_modal = None;
        self.autoplay = true;
        self.autoplay_timer = 0.0;
        self.drag = None;
        self.flips.clear();
        self.full_log_open = false;
        self.log_scroll_offset = 0;
        self.status_banner =
            "Opening look — playback begins automatically. Hold R for your starting lineup."
                .to_string();
        self.dirty = true;
    }

    fn step_action(&mut self) {
        self.autoplay = false;
        self.verdict_open = false;
        if self.sequence.is_none() {
            if self
                .battle
                .as_ref()
                .is_none_or(|b| self.frame_idx + 1 >= b.frames.len())
            {
                self.verdict_open = true;
                self.dirty = true;
                return;
            }
            self.play_next();
        }
        if self.sequence.as_ref().is_some_and(|q| q.hit) {
            self.tick_action(2.);
        }
        if let Some(q) = &self.sequence {
            self.tick_action((action::IMPACT - q.elapsed).max(0.) + 0.001);
        }
        self.dirty = true;
    }
    fn step_back(&mut self) {
        if self.phase != TablePhase::Battle {
            return;
        }
        self.autoplay = false;
        let target = if self.sequence.is_some() {
            self.frame_idx
        } else {
            self.frame_idx.saturating_sub(1)
        };
        self.jump_to_beat(target);
    }
    fn toggle_playback(&mut self) {
        if !self.autoplay
            && self.sequence.is_none()
            && self
                .battle
                .as_ref()
                .is_some_and(|b| self.frame_idx + 1 == b.frames.len())
        {
            self.set_frame(0);
        }
        self.autoplay = !self.autoplay;
        self.verdict_open = false;
        self.dirty = true;
    }

    fn inspect_effect(&mut self, side: Side, effect: EffectKind) {
        if let Some(frame) = self.picture()
            && effect.read(&frame.vitals[side.idx()]).value > 0
        {
            self.autoplay = false;
            self.detail_modal = Some(DetailModalContent::BattleEffect {
                side,
                effect,
                history_page: 0,
                source_page: 0,
            });
            self.dirty = true;
        }
    }

    fn skip_to_verdict(&mut self) {
        self.pause_after = None;
        self.sequence = None;
        self.autoplay_timer = 0.;
        self.dirty = true;
        let Some(trace) = &self.battle else { return };
        let last = trace.frames.len().saturating_sub(1);
        self.autoplay = false;
        self.autoplay_timer = 0.0;
        self.full_log_open = false;
        self.detail_modal = None;
        self.recall_held = false;
        self.recall_btn_held = false;
        self.recall_forced = false;
        if self.frame_idx != last {
            self.prev_frame_idx = Some(self.frame_idx);
            self.frame_idx = last;
            self.reached_frame_idx = self.reached_frame_idx.max(last);
        }
        self.verdict_open = true;
        self.dirty = true;
    }

    /// Settles the current battle result into `self.run` AT MOST ONCE and returns to Prep/Run End.
    fn settle_current_battle(&mut self) -> bool {
        if self.phase == TablePhase::Battle
            && self.verdict_open
            && (self.practice || self.run.status != RunStatus::InProgress)
        {
            self.practice = false;
            self.phase = TablePhase::Prep;
            self.verdict_open = false;
            self.battle = None;
            self.sequence = None;
            self.flips.clear();
            self.autoplay = false;
            self.dirty = true;
            return true;
        }
        let before = self.run.grid.clone();
        if self.phase != TablePhase::Battle
            || !self.verdict_open
            || !settle_once(&mut self.run, &mut self.battle, &mut self.battle_settled)
        {
            return false;
        }
        self.verdict_open = false;
        self.detail_modal = None;
        self.recall_held = false;
        self.recall_btn_held = false;
        self.recall_forced = false;
        self.phase = TablePhase::Prep;
        self.shop_notice = 0;
        self.gild_flash = None;
        self.deal_time = None;
        self.frame_idx = 0;
        self.reached_frame_idx = 0;
        self.prev_frame_idx = None;
        self.autoplay = false;
        self.autoplay_timer = 0.0;
        self.flips.clear();
        self.full_log_open = false;
        self.log_scroll_offset = 0;
        self.selected_shop_slot = None;
        if self.run.status == RunStatus::InProgress {
            self.assign_round_opponent();
            self.shop_changes.clear();
            for (i, (a, b)) in before.iter().zip(&self.run.grid).enumerate() {
                let name = |c: &OwnedCard| {
                    self.run
                        .catalog
                        .card(&c.card_id)
                        .map_or("Card", |d| d.name.as_str())
                };
                let msg = match (a, b) {
                    (Some(a), None) => format!("{} removed", name(a)),
                    (Some(a), Some(b)) if a.card_id != b.card_id => {
                        format!("{} → {}", name(a), name(b))
                    }
                    (Some(a), Some(b)) if a.copies != b.copies => {
                        format!("{} → {} copies", a.copies, b.copies)
                    }
                    (_, Some(b)) if b.next_battle_ward => "+ Ward".into(),
                    _ => continue,
                };
                self.shop_changes.push((i, msg));
            }
            self.change_time = 2.8;
        }
        self.status_banner.clear();
        self.notice_time = 0.;
        self.dirty = true;
        true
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
#[require(GridStage)]
struct GridCardVisual {
    side: Option<Side>,
    slot: Option<usize>,
    mat_handle: Handle<CardSurfaceMaterial>,
}

#[derive(Component)]
#[require(GridStage)]
struct GridSocketVisual;

#[derive(Component)]
#[require(GridStage)]
struct DragGhostVisual;

#[derive(Component)]
struct DynamicOverlayRoot;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GridButton {
    Practice,
    FinalReview,
    GuidePage(usize),
    LogDetail(Option<(usize, usize)>),
    Guide,
    Order,
    Motion,
    Sound,
    TypeSize,
    UndoSale,
    Codex,
    ToggleChampion,
    Reroll,
    ToggleFreezeShop,
    Fight,
    InspectSelected,
    SellSelected,
    CancelSelection,
    NextNotice,
    CloseDetailModal,
    StepBack,
    StepForward,
    ToggleAutoplay,
    ToggleSpeed,
    SkipToVerdict,
    ToggleVerdict,
    ContinueAfterBattle,
    JumpToBeat(usize),
    InspectEffect(Side, EffectKind),
    InspectGroup(Side, StatusEffectGroup),
    EffectPage(usize, usize),
    HoldRecall,
    ToggleFullLog,
    LogPageNewer,
    LogPageOlder,
    NewRun,
    Length(u32),
    ReplaySeed,
    Highlight(usize),
}

#[derive(Resource)]
struct GridWalkRunner {
    output_dir: PathBuf,
    playback_focus: bool,
    action_walk: bool,
    shots: usize,
    step: usize,
    wait_frames: u32,
    done_exit_frames: u32,
    final_capture: Option<PathBuf>,
}

#[derive(Resource)]
struct OpeningWalkRunner {
    output_dir: PathBuf,
    step: usize,
    wait_frames: u32,
    done_exit_frames: u32,
    final_capture: Option<PathBuf>,
    run1_outcome: Option<BattleOutcome>,
    run1_has_tax: bool,
}

#[derive(Resource)]
struct ShowcaseVitals(VitalsView);

#[derive(Resource)]
struct BlackletterWalkRunner {
    output_dir: PathBuf,
    step: usize,
    wait_frames: u32,
    done_exit_frames: u32,
    final_capture: Option<PathBuf>,
    inspected_card: Option<(Side, usize)>,
    inspected_effect: Option<(Side, EffectKind)>,
    rewound_target: usize,
}

fn try_finish_walk(
    done_exit_frames: &mut u32,
    final_capture: &Option<PathBuf>,
    exit: &mut MessageWriter<AppExit>,
) -> bool {
    if *done_exit_frames == 0 {
        return false;
    }
    let saved = final_capture
        .as_ref()
        .is_none_or(|p| std::fs::metadata(p).is_ok_and(|m| m.len() > 0));
    if !saved {
        return true;
    }
    *done_exit_frames -= 1;
    if *done_exit_frames == 0 {
        exit.write(AppExit::Success);
        std::process::exit(0);
    }
    true
}

// ---------------------------------------------------------------------------
// Shared Helpers
// ---------------------------------------------------------------------------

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

pub(crate) fn unlocked_tier_label(round: u32) -> &'static str {
    match round {
        1..=2 => "TIER I",
        3..=5 => "TIER II",
        6 => "TIER III",
        _ => "TIER IV",
    }
}

pub(crate) fn color_for_grid_color(c: GridColor) -> Color {
    let [r, g, b] = c.accent_srgb();
    Color::srgb(r, g, b)
}

pub(crate) fn clear_children(commands: &mut Commands, children: Option<&Children>) {
    if let Some(ch) = children {
        for c in ch.iter() {
            commands.entity(c).despawn();
        }
    }
}

fn is_sym_glyph(c: char) -> bool {
    matches!(
        c,
        '★' | '☆'
            | '◆'
            | '◇'
            | '◈'
            | '✦'
            | '✧'
            | '♥'
            | '▲'
            | '▼'
            | '◀'
            | '▶'
            | '→'
            | '←'
            | '↑'
            | '↓'
            | '▸'
            | '❄'
            | '↻'
            | '❚'
            | '●'
            | '○'
    )
}

pub(crate) fn spawn_sym_text(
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
                t.spawn((TextSpan::new(buf), fonts.font(face, size), TextColor(color)));
            }
        });
}

fn hit_rect(p: Vec2, center: Vec2, w: f32, h: f32) -> bool {
    (p.x - center.x).abs() <= w * 0.5 && (p.y - center.y).abs() <= h * 0.5
}

fn world_to_design(world: Vec2) -> Vec2 {
    Vec2::new(
        world.x * PX_PER_UNIT + DESIGN_W * 0.5,
        DESIGN_H * 0.5 - world.y * PX_PER_UNIT,
    )
}

fn controller_directions(slot: usize) -> Vec<(&'static str, usize)> {
    let row = slot / 3;
    let col = slot % 3;
    let mut out = Vec::with_capacity(4);
    if row > 0 {
        out.push(("▲", slot - 3));
    }
    if col > 0 {
        out.push(("◀", slot - 1));
    }
    if col < 2 {
        out.push(("▶", slot + 1));
    }
    if row < 2 {
        out.push(("▼", slot + 3));
    }
    out
}

// Slot centers lie on the name strip. Keep the beam and impact marker on the art.
fn portrait_center(center: Vec2) -> Vec2 {
    center - Vec2::Y * BATTLE_CARD_H * 0.24
}

fn beam_origin_pos(frame: &BattleFrame, side: Side, slot: Option<usize>) -> Vec2 {
    if let Some(sl) = slot {
        let is_spotlight = frame.actors[side.idx()]
            .as_ref()
            .is_some_and(|a| a.slot == sl);
        if is_spotlight {
            portrait_center(battle_spotlight_center(side, sl))
        } else {
            portrait_center(battle_grid_slot_center(side, sl))
        }
    } else {
        battle_vitals_center(side)
    }
}

fn beam_target_pos(target: &EventTarget) -> Vec2 {
    match target {
        EventTarget::Player(side) => battle_vitals_center(*side),
        EventTarget::Slot { side, slot, .. } => {
            portrait_center(battle_grid_slot_center(*side, *slot))
        }
    }
}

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

fn playback_reproducer_champion_board() -> GridBoardInput {
    let mut b: GridBoardInput = Default::default();
    b[0] = Some(GridSlotInput::golden("pyromancer").with_ward());
    b[1] = Some(GridSlotInput::base("bastion"));
    b[2] = Some(GridSlotInput::golden("mirror_trap"));
    b[3] = Some(GridSlotInput::base("war_horn"));
    b[4] = Some(GridSlotInput::golden("sun_idol"));
    b[5] = Some(GridSlotInput::base("thorn_wall"));
    b[6] = Some(GridSlotInput::base("necromancer"));
    b[7] = Some(GridSlotInput::base("witch"));
    b[8] = Some(GridSlotInput::golden("aegis_pulse"));
    b
}

// ---------------------------------------------------------------------------
// Startup Setup
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn setup_grid_tabletop(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    seed_cfg: Option<Res<TabletopSeed>>,
    walk_cfg: Option<Res<GridWalkConfig>>,
    opening_cfg: Option<Res<OpeningWalkConfig>>,
    blackletter_cfg: Option<Res<BlackletterWalkConfig>>,
) {
    let fonts = CardFonts {
        blackletter: asset_server.load("fonts/UnifrakturCook-Bold.ttf"),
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

    // Approved Blackletter ink-blue radial starry sky backdrop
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

    let seed = blackletter_cfg
        .as_ref()
        .map(|c| c.seed)
        .or_else(|| walk_cfg.as_ref().map(|c| c.seed))
        .or_else(|| opening_cfg.as_ref().map(|c| c.seed))
        .or_else(|| seed_cfg.as_ref().map(|c| c.0))
        .unwrap_or(DEFAULT_TABLETOP_SEED);
    let (run, champion_record, enemy_opponent) = GridTableState::new_run_parts(
        seed,
        seed_cfg
            .as_ref()
            .map_or(arena_of_ideas::campaign::DEFAULT_ROUNDS, |c| c.1),
    );
    let champion_board = champion_record.board.slots.clone();
    let enemy_board = enemy_opponent.board.clone();

    commands.insert_resource(GridTableState {
        run,
        phase: TablePhase::Prep,
        champion_inspect: false,
        champion_record,
        champion_board,
        enemy_opponent,
        enemy_board,
        battle: None,
        battle_settled: false,
        is_champion_battle: false,
        verdict_open: false,
        recall_held: false,
        recall_btn_held: false,
        recall_forced: false,
        original_lineup: Default::default(),
        frame_idx: 0,
        reached_frame_idx: 0,
        prev_frame_idx: None,
        autoplay: false,
        speed: PlaybackSpeed::Normal,
        autoplay_timer: 0.0,
        pause_after: None,
        sequence: None,
        reduced_motion: false,
        order: false,
        sound: true,
        large_type: false,
        undo_sale: None,
        notice_time: 0.,
        full_log_open: false,
        log_scroll_offset: 0,
        log_detail: None,
        practice: false,
        shop_changes: vec![],
        change_time: 0.,
        detail_modal: None,
        selected_shop_slot: None,
        sell_banner_forced: false,
        status_banner: "Buy for 3 gold or arrange Your Board.".to_string(),
        shop_notice: 0,
        gild_flash: None,
        deal_time: None,
        hovered_grid: None,
        drag: None,
        flips: Vec::new(),
        dirty: true,
    });

    if let Some(cfg) = blackletter_cfg {
        let _ = std::fs::create_dir_all(&cfg.output_dir);
        if cfg.showcase {
            commands.init_resource::<showcase::Runner>();
            // Sample the turning backs at the same instant regardless of GPU load.
            commands.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1. / 60.),
            ));
        } else {
            commands.insert_resource(BlackletterWalkRunner {
                output_dir: cfg.output_dir.clone(),
                step: 0,
                wait_frames: 16,
                done_exit_frames: 0,
                final_capture: None,
                inspected_card: None,
                inspected_effect: None,
                rewound_target: 0,
            });
        }
    } else if let Some(cfg) = walk_cfg {
        let _ = std::fs::create_dir_all(&cfg.output_dir);
        commands.insert_resource(GridWalkRunner {
            output_dir: cfg.output_dir.clone(),
            playback_focus: cfg.playback_focus,
            action_walk: cfg.action_walk,
            shots: 0,
            step: 0,
            wait_frames: 16,
            done_exit_frames: 0,
            final_capture: None,
        });
    } else if let Some(cfg) = opening_cfg {
        let _ = std::fs::create_dir_all(&cfg.output_dir);
        commands.insert_resource(OpeningWalkRunner {
            output_dir: cfg.output_dir.clone(),
            step: 0,
            wait_frames: 16,
            done_exit_frames: 0,
            final_capture: None,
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
            // Dynamic overlay layer (frozen card badges, hover arrows, next/pending battle pills)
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

            spawn_shop_shell(root, &fonts);
            spawn_battle_shell(root, &fonts);
            spawn_battle_log_modal(root);
        });
}

// ---------------------------------------------------------------------------
// Stage Letterbox Fit (16:9 Alignment Across 1920×1080, 1280×720, 16:10 Retina)
// ---------------------------------------------------------------------------

fn fit_grid_stage(
    windows: Query<&Window>,
    mut ui_scale: ResMut<UiScale>,
    mut cams: Query<&mut Projection, With<TableCamera>>,
    mut stage_nodes: Query<&mut Node, With<GridStage>>,
) {
    let Ok(win) = windows.single() else { return };
    let size = Vec2::new(win.width(), win.height());
    if size.x < 1.0 || size.y < 1.0 {
        return;
    }
    let k = fit_scale(size);
    if (ui_scale.0 - k).abs() > 1e-4 {
        ui_scale.0 = k;
    }
    let fov = fit_fov(size);
    for mut proj in &mut cams {
        if let Projection::Perspective(ref mut p) = *proj
            && (p.fov - fov).abs() > 1e-4
        {
            p.fov = fov;
        }
    }
    let left_off = ((size.x / k) - DESIGN_W) * 0.5;
    let top_off = ((size.y / k) - DESIGN_H) * 0.5;
    for mut node in &mut stage_nodes {
        node.left = Val::Px(left_off);
        node.top = Val::Px(top_off);
    }
}

// ---------------------------------------------------------------------------
// Button, Keyboard & Pointer Interaction
// ---------------------------------------------------------------------------

fn handle_grid_buttons(
    mut state: ResMut<GridTableState>,
    interactions: Query<(&Interaction, &GridButton), Changed<Interaction>>,
    mouse: Res<ButtonInput<MouseButton>>,
) {
    // A HUD rebuild replaces the pressed button. Keep the drawer open until release.
    if state.recall_btn_held && !mouse.pressed(MouseButton::Left) {
        state.recall_btn_held = false;
    }

    for (inter, btn) in &interactions {
        if *inter != Interaction::Pressed {
            continue;
        }
        if state.recall_held && !matches!(btn, GridButton::HoldRecall) {
            continue;
        }
        if state.full_log_open
            && !matches!(
                btn,
                GridButton::ToggleFullLog
                    | GridButton::LogDetail(_)
                    | GridButton::JumpToBeat(_)
                    | GridButton::LogPageNewer
                    | GridButton::LogPageOlder
            )
        {
            continue;
        }
        if state.detail_modal.is_some()
            && !matches!(
                btn,
                GridButton::CloseDetailModal
                    | GridButton::GuidePage(_)
                    | GridButton::Practice
                    | GridButton::ToggleSpeed
                    | GridButton::Motion
                    | GridButton::Sound
                    | GridButton::TypeSize
                    | GridButton::JumpToBeat(_)
                    | GridButton::EffectPage(..)
                    | GridButton::InspectEffect(..)
            )
        {
            continue;
        }
        if state.verdict_open
            && !matches!(
                btn,
                GridButton::ToggleVerdict
                    | GridButton::Highlight(_)
                    | GridButton::ContinueAfterBattle
            )
        {
            continue;
        }
        if state.phase == TablePhase::Prep
            && state.run.status != RunStatus::InProgress
            && !matches!(
                btn,
                GridButton::NewRun
                    | GridButton::ReplaySeed
                    | GridButton::Length(_)
                    | GridButton::FinalReview
            )
        {
            continue;
        }
        match *btn {
            GridButton::Practice => state.practice_battle(),
            GridButton::FinalReview => state.review_final(),
            GridButton::LogDetail(choice) => {
                if state.full_log_open {
                    state.log_detail = choice;
                    state.dirty = true;
                }
            }
            GridButton::GuidePage(i) => {
                state.detail_modal = Some(DetailModalContent::Guide(i));
                state.dirty = true;
            }
            GridButton::Guide => {
                state.detail_modal = Some(DetailModalContent::Guide(0));
                state.dirty = true;
            }
            GridButton::Motion => {
                state.reduced_motion = !state.reduced_motion;
                state.dirty = true;
            }
            GridButton::Sound => {
                state.sound = !state.sound;
                state.dirty = true;
            }
            GridButton::TypeSize => {
                state.large_type = !state.large_type;
                state.dirty = true;
            }
            GridButton::Order => {
                state.order = !state.order;
                state.dirty = true;
            }
            GridButton::UndoSale => state.undo_trade(),
            GridButton::Codex => {}
            GridButton::ToggleChampion
            | GridButton::Reroll
            | GridButton::ToggleFreezeShop
            | GridButton::Fight
            | GridButton::InspectSelected
            | GridButton::SellSelected
            | GridButton::CancelSelection
            | GridButton::NextNotice => state.shop_action(*btn),
            GridButton::CloseDetailModal => {
                state.detail_modal = None;
                state.dirty = true;
            }
            GridButton::StepBack => state.step_back(),
            GridButton::StepForward => {
                if state.phase == TablePhase::Battle {
                    state.step_action();
                }
            }
            GridButton::ToggleAutoplay => {
                if state.phase == TablePhase::Battle {
                    state.toggle_playback();
                }
            }
            GridButton::ToggleSpeed => {
                state.speed = state.speed.next();
                state.dirty = true;
            }
            GridButton::SkipToVerdict => {
                if state.phase == TablePhase::Battle {
                    state.skip_to_verdict();
                }
            }
            GridButton::ToggleVerdict => {
                if state.phase == TablePhase::Battle {
                    if state.verdict_open {
                        state.verdict_open = false;
                        state.dirty = true;
                    } else {
                        state.skip_to_verdict();
                    }
                }
            }
            GridButton::ContinueAfterBattle => {
                if state.phase == TablePhase::Battle {
                    if state
                        .battle
                        .as_ref()
                        .is_some_and(|b| state.reached_frame_idx + 1 == b.frames.len())
                    {
                        state.skip_to_verdict();
                    }
                    state.settle_current_battle();
                }
            }
            GridButton::JumpToBeat(idx) => state.jump_to_beat(idx),
            GridButton::InspectEffect(side, effect) => {
                if !state.verdict_open && !state.full_log_open {
                    state.inspect_effect(side, effect);
                }
            }
            GridButton::InspectGroup(side, group) => {
                if state.phase == TablePhase::Battle && !state.verdict_open && !state.full_log_open
                {
                    state.autoplay = false;
                    state.detail_modal = Some(DetailModalContent::EffectGroup { side, group });
                    state.dirty = true;
                }
            }
            GridButton::EffectPage(history, sources) => {
                if let Some(DetailModalContent::BattleEffect {
                    history_page,
                    source_page,
                    ..
                }) = &mut state.detail_modal
                {
                    *history_page = history;
                    *source_page = sources;
                    state.dirty = true;
                }
            }
            GridButton::HoldRecall => state.recall_btn_held = true,
            GridButton::ToggleFullLog => state.toggle_log(),
            GridButton::LogPageNewer => state.scroll_log(-(LOG_ROWS_PER_PAGE as isize)),
            GridButton::LogPageOlder => state.scroll_log(LOG_ROWS_PER_PAGE as isize),
            GridButton::Length(rounds) => {
                if state.phase == TablePhase::Prep
                    && state.run.round == 1
                    && state.run.grid.iter().all(Option::is_none)
                    && state.run.gold == 6
                {
                    state.run.final_round = rounds;
                    state.champion_record = arena_of_ideas::campaign::champion(&state.run);
                    state.champion_board = state.champion_record.board.slots.clone();
                    state.dirty = true;
                } else if state.run.status != RunStatus::InProgress {
                    state.run.final_round = rounds;
                    state.reset_run_for_seed(arena_of_ideas::campaign::fresh_seed());
                }
            }
            GridButton::ReplaySeed => {
                let seed = state.run.seed;
                state.reset_run_for_seed(seed);
            }
            GridButton::Highlight(i) => state.watch_highlight(i),
            GridButton::NewRun => {
                state.reset_run_for_seed(arena_of_ideas::campaign::fresh_seed());
                state.status_banner.clear();
            }
        }
    }
}

fn handle_grid_keyboard(
    mut state: ResMut<GridTableState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
) {
    let scroll = wheel.read().map(|event| event.y).sum::<f32>();
    if keys.just_pressed(KeyCode::Escape) {
        if state.detail_modal.is_some() {
            state.detail_modal = None;
            state.dirty = true;
            return;
        }
        if state.full_log_open {
            if state.log_detail.take().is_some() {
                state.dirty = true;
                return;
            }
            state.full_log_open = false;
            state.dirty = true;
            return;
        }
        if state.verdict_open {
            state.verdict_open = false;
            state.dirty = true;
            return;
        }
        if state.drag.take().is_some() {
            state.dirty = true;
            return;
        }
        if state.champion_inspect {
            state.shop_action(GridButton::ToggleChampion);
            return;
        }
        if state.selected_shop_slot.is_some() {
            state.selected_shop_slot = None;
            state.dirty = true;
            return;
        }
    }

    if state.detail_modal.is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::KeyH)
        && !state.recall_held
        && !state.verdict_open
        && !state.full_log_open
        && state.run.status == RunStatus::InProgress
        && state.drag.is_none()
    {
        state.detail_modal = Some(DetailModalContent::Guide(0));
        state.dirty = true;
        return;
    }
    if state.phase == TablePhase::Prep {
        if state.run.status != RunStatus::InProgress {
            return;
        }
        if keys.just_pressed(KeyCode::KeyF)
            && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
        {
            state.shop_action(GridButton::ToggleFreezeShop);
        }
        for (key, action) in [
            (KeyCode::KeyR, GridButton::Reroll),
            (KeyCode::KeyI, GridButton::InspectSelected),
            (KeyCode::KeyC, GridButton::ToggleChampion),
            (KeyCode::Enter, GridButton::Fight),
        ] {
            if keys.just_pressed(key) {
                state.shop_action(action);
                break;
            }
        }
    }

    if state.phase == TablePhase::Battle {
        let key_recall = keys.pressed(KeyCode::KeyR) || keys.pressed(KeyCode::Tab);
        let want_recall = (key_recall || state.recall_btn_held || state.recall_forced)
            && !state.verdict_open
            && !state.full_log_open
            && state.detail_modal.is_none();
        if want_recall != state.recall_held {
            state.recall_held = want_recall;
            state.dirty = true;
        }

        if state.verdict_open {
            if keys.just_pressed(KeyCode::Enter) {
                state.settle_current_battle();
            }
            return;
        }

        if keys.just_pressed(KeyCode::KeyL) {
            state.toggle_log();
            return;
        }
        if state.full_log_open {
            if keys.just_pressed(KeyCode::ArrowUp) {
                state.scroll_log(-(LOG_ROWS_PER_PAGE as isize));
            } else if keys.just_pressed(KeyCode::ArrowDown) {
                state.scroll_log(LOG_ROWS_PER_PAGE as isize);
            } else if scroll != 0.0 {
                state.scroll_log(-scroll.signum() as isize);
            }
            return;
        }
        if state.detail_modal.is_some() {
            return;
        }

        if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::KeyP) {
            state.toggle_playback();
        }
        if keys.just_pressed(KeyCode::ArrowRight) {
            state.step_action();
        }
        if keys.just_pressed(KeyCode::ArrowLeft) {
            state.step_back();
        }
        if keys.just_pressed(KeyCode::KeyS) {
            state.speed = state.speed.next();
            state.dirty = true;
        }
        if keys.just_pressed(KeyCode::KeyK) || keys.just_pressed(KeyCode::End) {
            state.skip_to_verdict();
        }
    }
}

fn handle_pointer_interaction(
    buttons: Query<&Interaction, With<GridButton>>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<TableCamera>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut state: ResMut<GridTableState>,
) {
    let Ok(win) = windows.single() else { return };
    let Ok((cam, cam_gt)) = cams.single() else {
        return;
    };
    let Some(world) = cursor_on_plane_z(cam, cam_gt, win, REST_Z) else {
        if mouse.just_released(MouseButton::Left) && state.drag.take().is_some() {
            state.dirty = true;
        }
        return;
    };
    let cursor = world_to_design(world);
    if state.full_log_open
        || state.verdict_open
        || state.recall_held
        || state.detail_modal.is_some()
        || (state.phase == TablePhase::Prep && state.run.status != RunStatus::InProgress)
    {
        return;
    }

    // A history jump or Close can dismiss an overlay earlier in this same update.
    // Do not also inspect the card that was underneath the pressed button.
    if mouse.just_pressed(MouseButton::Left) && buttons.iter().any(|i| *i == Interaction::Pressed) {
        return;
    }

    // Update hover slot for subtle lift / directional cues
    let (card_w, card_h) = match state.phase {
        TablePhase::Prep => (SHOP_CARD_W, SHOP_CARD_H),
        TablePhase::Battle => (BATTLE_CARD_W, BATTLE_CARD_H),
    };
    let slot_center = |side: Side, slot: usize| match state.phase {
        TablePhase::Prep => shop_board_slot_center(side, slot),
        TablePhase::Battle => battle_grid_slot_center(side, slot),
    };

    let mut new_hover: Option<(Side, usize)> = None;
    for slot in 0..GRID_SLOTS {
        if hit_rect(cursor, slot_center(Side::You, slot), card_w, card_h) {
            new_hover = Some((Side::You, slot));
            break;
        }
    }
    if new_hover.is_none() && (state.phase == TablePhase::Battle || state.champion_inspect) {
        for slot in 0..GRID_SLOTS {
            if hit_rect(cursor, slot_center(Side::Enemy, slot), card_w, card_h) {
                new_hover = Some((Side::Enemy, slot));
                break;
            }
        }
    }
    if new_hover != state.hovered_grid {
        state.hovered_grid = new_hover;
        state.dirty = true;
    }

    // Track active drag movement
    let mut drag_dirty = false;
    if let Some(drag) = state.drag.as_mut() {
        drag.design_pos = cursor;
        if !drag.moved && cursor.distance(drag.start_pos) > 10.0 {
            drag.moved = true;
            drag_dirty = true;
        }
        let over_sell = drag.moved
            && matches!(drag.source, DragSource::Owned(_))
            && in_shop_sell_banner(cursor);
        if over_sell != drag.over_sell {
            drag.over_sell = over_sell;
            drag_dirty = true;
        }
    }
    if drag_dirty {
        state.dirty = true;
    }

    let inspect = mouse.just_pressed(MouseButton::Right);
    if mouse.just_pressed(MouseButton::Left) || (inspect && state.drag.is_none()) {
        match state.phase {
            TablePhase::Prep => match new_hover {
                Some((Side::You, slot)) => {
                    state.press_shop_card(
                        DragSource::Owned(OwnedSlot::Grid(slot)),
                        cursor,
                        inspect,
                    );
                }
                Some((Side::Enemy, slot)) => {
                    if let Some(champ) = state.champion_board[slot].clone() {
                        state.detail_modal = Some(DetailModalContent::ShopCard(InspectedCard {
                            card_id: champ.card_id,
                            copies: if champ.golden { 3 } else { 1 },
                            warded: champ.warded,
                            sealed: false,
                            owned: false,
                            source_label: format!("Champion · {} (#{})", slot_name(slot), slot + 1),
                        }));
                        state.dirty = true;
                    }
                }
                None if !state.champion_inspect => {
                    let count = state.run.shop.len();
                    if let Some(idx) = (0..count).find(|&i| {
                        hit_rect(
                            cursor,
                            shop_offer_slot_center(i, count),
                            SHOP_CARD_W,
                            SHOP_CARD_H,
                        )
                    }) {
                        state.press_shop_card(DragSource::Shop(idx), cursor, inspect);
                    }
                }
                _ => {}
            },
            TablePhase::Battle => {
                // Click any REVEALED card on either grid to open Revealed-Card Inspect modal
                // (never reveals face-down cards!)
                let picked =
                    state.picture().and_then(|frame| {
                        for side in [Side::You, Side::Enemy] {
                            for slot in 0..GRID_SLOTS {
                                if state.flips.iter().any(|flip| {
                                    flip.side == side && flip.slot == slot && !flip.swapped
                                }) {
                                    continue;
                                }
                                if hit_rect(
                                    cursor,
                                    battle_grid_slot_center(side, slot),
                                    BATTLE_CARD_W,
                                    BATTLE_CARD_H,
                                ) && frame.grids[side.idx()][slot]
                                    .as_ref()
                                    .is_some_and(|c| c.face == CardFaceState::Revealed)
                                {
                                    return Some((side, slot));
                                }
                            }
                        }
                        None
                    });
                if let Some((side, slot)) = picked {
                    state.autoplay = false;
                    state.detail_modal = Some(DetailModalContent::BattleCard { side, slot });
                    state.dirty = true;
                }
            }
        }
    }

    if mouse.just_released(MouseButton::Left) {
        state.release_shop_card(cursor);
    }
}

fn apply_shop_move_or_buy(state: &mut GridTableState, src: DragSource, target: OwnedSlot) {
    state.notice_time = 1.6;
    let was_golden = matches!(src, DragSource::Owned(from) if state.run.get_owned(from).is_some_and(OwnedCard::is_golden));
    let replacement = match src {
        DragSource::Shop(i) => state.run.replacement(i, target).map(|_| state.run.clone()),
        _ => None,
    };
    let result = match src {
        DragSource::Shop(index) => state.run.buy_or_replace(index, target),
        DragSource::Owned(from) => state.run.move_or_stack(from, target),
    };
    state.selected_shop_slot = None;
    state.gild_flash = None;
    state.status_banner = match result {
        Ok(dest) => {
            state.undo_sale = replacement;
            let card = state.run.get_owned(dest).expect("successful placement");
            let name = state
                .run
                .catalog
                .card(&card.card_id)
                .map_or("card", |d| d.name.as_str());
            if state.undo_sale.is_some() {
                format!("Replaced with {name}  ·  {}g left", state.run.gold)
            } else if !was_golden && card.is_golden() {
                if let OwnedSlot::Grid(slot) = dest {
                    state.gild_flash = Some((slot, 0.));
                }
                format!("Golden {name} forged!")
            } else if matches!(src, DragSource::Shop(_)) {
                format!("Bought {name} (−{BUY_COST}g).")
            } else {
                format!("Moved {name}.")
            }
        }
        Err(e) => format!("{e}."),
    };
    state.dirty = true;
}

// ---------------------------------------------------------------------------
// Autoplay, Sky Twinkle & Smooth Single-Sided 3D Flip Animation
// ---------------------------------------------------------------------------

fn deal_rotation(index: usize, elapsed: f32) -> Quat {
    let t = ((elapsed - 0.045 * index as f32) / 0.28).clamp(0., 1.);
    Quat::from_rotation_y(-FRAC_PI_2 * (1. - t).powi(2))
}

fn tick_autoplay_and_flips(
    time: Res<Time>,
    mut state: ResMut<GridTableState>,
    mut cards: Query<(&GridCardVisual, &mut Transform)>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    mut ghost_q: Query<&mut Transform, (With<DragGhostVisual>, Without<GridCardVisual>)>,
) {
    let dt = time.delta_secs();
    if state.change_time > 0. && state.phase == TablePhase::Prep {
        state.change_time -= dt;
        if state.change_time <= 0. {
            state.dirty = true;
        }
    }
    if state.notice_time > 0. && state.phase == TablePhase::Prep {
        state.notice_time -= dt;
        if state.notice_time <= 0. {
            state.status_banner.clear();
            state.dirty = true;
        }
    }
    // Subtle twinkling starfield time uniform
    let elapsed = time.elapsed_secs();
    for (_, mat) in desk_mats.iter_mut() {
        mat.params.z = elapsed;
    }

    // Update floating 3D drag ghost position cleanly every frame
    if let Some(drag) = &state.drag
        && drag.moved
    {
        let wp = to_world_at(drag.design_pos, DRAG_GHOST_Z);
        for mut tf in &mut ghost_q {
            tf.translation = Vec3::new(wp.x, wp.y, DRAG_GHOST_Z);
        }
    }

    // Advance Autoplay timer in Battle with adaptive beat pacing
    if state.phase == TablePhase::Battle
        && state.autoplay
        && !state.full_log_open
        && !state.verdict_open
        && !state.recall_held
        && state.detail_modal.is_none()
    {
        let dt = dt
            * match state.speed {
                PlaybackSpeed::Slow => 0.5,
                PlaybackSpeed::Normal => 1.,
                PlaybackSpeed::Fast => 2.,
            };
        if state.sequence.is_some() {
            state.tick_action(dt);
        } else if let Some(trace) = &state.battle {
            let end = state.frame_idx + 1 >= trace.frames.len();
            let delay = match trace.frames[state.frame_idx].kind {
                FrameKind::Start => 0.18,
                FrameKind::Preview => 0.72,
                _ if end => 1.2,
                _ => 0.25,
            };
            state.autoplay_timer += dt;
            if state.autoplay_timer >= delay {
                if end {
                    state.autoplay = false;
                    state.verdict_open = true;
                    state.dirty = true;
                } else {
                    state.play_next();
                }
            }
        }
    }

    // A reroll deals each new offer edge-on, staggered across the merchant.
    if state.reduced_motion {
        state.deal_time = None;
    }
    if let Some(elapsed) = &mut state.deal_time {
        *elapsed += dt;
        for (vis, mut tf) in &mut cards {
            if vis.side.is_none()
                && let Some(index) = vis.slot
            {
                tf.rotation = deal_rotation(index, *elapsed);
            }
        }
        if *elapsed >= 0.5 {
            state.deal_time = None;
        }
    }
    if let Some((_, elapsed)) = &mut state.gild_flash {
        *elapsed += dt;
        if *elapsed >= 0.48 {
            state.gild_flash = None;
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
                    mat.fx.y = if anim.golden { 1. } else { 0. };
                    anim.swapped = true;
                }
            }
        }
    }
    state.flips.retain(|a| a.elapsed < a.duration);
    if state.flips.is_empty() {
        state.dirty = true;
    }
}

// ---------------------------------------------------------------------------
// End-to-End `--blackletter-walk <dir>` Driver (Tabletop and Codex)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn drive_blackletter_walk(
    mut commands: Commands,
    mut runner: ResMut<BlackletterWalkRunner>,
    book: Res<codex::Book>,
    faces: codex::WalkFaces,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut window: Single<&mut Window>,
    mut state: ResMut<GridTableState>,
    mut exit: MessageWriter<AppExit>,
) {
    let final_cap = runner.final_capture.clone();
    if try_finish_walk(&mut runner.done_exit_frames, &final_cap, &mut exit) {
        return;
    }
    if runner.wait_frames > 0 {
        runner.wait_frames -= 1;
        return;
    }

    match runner.step {
        // 1/9: Initial Prep Shop at The Merchant
        0 => {
            assert_eq!(state.phase, TablePhase::Prep);
            assert_eq!(state.run.round, 1);
            assert_eq!(state.run.gold, 6);
            assert_eq!(state.run.lives, 3);
            let p = runner.output_dir.join("01_shop_initial.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 1;
            runner.wait_frames = 12;
        }
        // 2/9: Buy & merge (2-copy stack & 3-copy Golden collapse), freeze & reroll whole shop
        1 => {
            state.run.round = 3; // 5-card 3+2 Merchant + Tier I–II
            state.run.gold = 25;
            state.run.shop = vec![
                Some(ShopOffer {
                    card_id: "pyromancer".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "pyromancer".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "pyromancer".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "sun_idol".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "sun_idol".into(),
                    frozen: false,
                }),
            ];
            // Buy 2 copies -> stack Lv.2, then 3rd copy -> Golden collapse!
            apply_shop_move_or_buy(&mut state, DragSource::Shop(0), OwnedSlot::Grid(0));
            apply_shop_move_or_buy(&mut state, DragSource::Shop(1), OwnedSlot::Grid(0));
            assert_eq!(state.run.grid[0].as_ref().unwrap().copies, 2);
            apply_shop_move_or_buy(&mut state, DragSource::Shop(2), OwnedSlot::Grid(0));
            assert!(state.run.grid[0].as_ref().unwrap().is_golden());

            // Buy & stack 2-copy Sun Idol in Center (slot 4)
            state
                .run
                .buy_to_slot(3, OwnedSlot::Grid(4))
                .expect("buy sun_idol 1");
            state
                .run
                .buy_to_slot(4, OwnedSlot::Grid(4))
                .expect("stack sun_idol 2");
            assert_eq!(state.run.grid[4].as_ref().unwrap().copies, 2);

            // Reroll fresh merchant offers, verify whole-shop freeze -> reroll unfreezes -> freeze again
            assert!(state.run.reroll_shop().is_ok());
            assert!(!state.run.is_shop_frozen());
            assert!(state.run.toggle_freeze_shop().unwrap());
            assert!(state.run.is_shop_frozen());
            // Reroll must automatically clear the whole-shop freeze
            state.shop_action(GridButton::Reroll);
            assert!(!state.run.is_shop_frozen());
            // Freeze whole shop again so the capture visibly demonstrates frozen shop + 2-copy + Golden!
            state.shop_action(GridButton::ToggleFreezeShop);
            assert!(state.run.is_shop_frozen());

            // Also place a Venom Vial on slot 1 so battle exercises both Shield & Poison effects cleanly
            state.run.grid[1] = Some(OwnedCard::new("venom_vial"));
            state.assign_round_opponent();
            state.status_banner = "Golden Pyromancer forged · Two copies of Sun Idol.".into();
            state.dirty = true;
            runner.step = 2;
            runner.wait_frames = 14;
        }
        2 => {
            if state.deal_time.is_some() || state.gild_flash.is_some() {
                return;
            }
            let p = runner.output_dir.join("02_shop_merge_freeze.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 3;
            runner.wait_frames = 10;
        }
        // 3/9: Fight -> verify Frame 0 face-down backs -> mirrored pair Commit resolve
        3 => {
            state.shop_action(GridButton::Fight);
            assert_eq!(state.phase, TablePhase::Battle);
            assert_eq!(state.frame_idx, 0);
            state.autoplay = false;
            {
                let trace = state.battle.as_ref().expect("battle trace");
                for side in 0..2 {
                    for c in trace.frames[0].grids[side].iter().flatten() {
                        assert_eq!(
                            c.face,
                            CardFaceState::FaceDown,
                            "Frame 0 must keep all cards face down"
                        );
                    }
                }
                // Verify face-down card inspect leaks nothing
                for slot in 0..GRID_SLOTS {
                    if trace.frames[0].grids[1][slot].is_some() {
                        assert!(
                            inspect_card_in_battle(
                                &state.run.catalog,
                                trace,
                                0,
                                Side::Enemy,
                                slot,
                                state.is_champion_battle,
                            )
                            .is_none(),
                            "Face-down enemy card must never be inspectable"
                        );
                    }
                }
            }

            // Pick a Commit frame where at least one card is revealed AND a real effect (Shield or Poison) is active
            let (commit_idx, rev_card, act_eff) = {
                let trace = state.battle.as_ref().expect("battle trace");
                let mut chosen = None;
                for f in &trace.frames {
                    if f.kind != FrameKind::Commit {
                        continue;
                    }
                    let eff = [Side::You, Side::Enemy].into_iter().find_map(|side| {
                        VitalsView::from_frame(f, None, side)
                            .effects
                            .first()
                            .map(|e| (side, e.kind))
                    });
                    let rev = (0..GRID_SLOTS)
                        .find(|&sl| {
                            inspect_card_in_battle(
                                &state.run.catalog,
                                trace,
                                f.index,
                                Side::You,
                                sl,
                                state.is_champion_battle,
                            )
                            .is_some()
                        })
                        .map(|sl| (Side::You, sl));
                    if let (Some(c), Some(e)) = (rev, eff) {
                        chosen = Some((f.index, c, e));
                        break;
                    }
                }
                chosen.expect("walk needs an active effect and a revealed card")
            };
            runner.inspected_card = Some(rev_card);
            runner.inspected_effect = Some(act_eff);
            state.set_frame(commit_idx);
            runner.step = 4;
            runner.wait_frames = 22;
        }
        4 => {
            let p = runner.output_dir.join("03_battle_pair_resolve.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 5;
            runner.wait_frames = 10;
        }
        // 4/9: Inspect a revealed card
        5 => {
            let (side, slot) = runner.inspected_card.unwrap_or((Side::You, 0));
            state.detail_modal = Some(DetailModalContent::BattleCard { side, slot });
            state.dirty = true;
            runner.step = 6;
            runner.wait_frames = 12;
        }
        6 => {
            let p = runner.output_dir.join("04_inspect_card.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 7;
            runner.wait_frames = 10;
        }
        // 5/9: Inspect an active effect
        7 => {
            let (side, effect) = runner
                .inspected_effect
                .expect("walk selected an active effect");
            state.inspect_effect(side, effect);
            state.dirty = true;
            runner.step = 8;
            runner.wait_frames = 12;
        }
        8 => {
            let p = runner.output_dir.join("05_inspect_effect.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 9;
            runner.wait_frames = 10;
        }
        // 6/9: Advance further, open Battle Log over the board (bounded by reached_frame_idx)
        9 => {
            state.detail_modal = None;
            let (later_idx, earlier_idx) = {
                let trace = state.battle.as_ref().expect("battle trace");
                let commits: Vec<usize> = trace
                    .frames
                    .iter()
                    .filter(|f| f.kind == FrameKind::Commit)
                    .map(|f| f.index)
                    .collect();
                let later = *commits.last().unwrap_or(&state.frame_idx);
                let earlier = *commits.first().unwrap_or(&0);
                (later, earlier)
            };
            runner.rewound_target = earlier_idx;
            state.set_frame(later_idx);
            // Verify Battle Log strictly respects reached_frame_idx
            {
                let trace = state.battle.as_ref().expect("battle trace");
                let rows = build_battle_log_rows(
                    &state.run.catalog,
                    trace,
                    state.frame_idx,
                    state.reached_frame_idx,
                    state.is_champion_battle,
                );
                assert!(!rows.is_empty());
                assert!(
                    rows.iter()
                        .all(|r| r.frame_index <= state.reached_frame_idx)
                );
            }
            state.toggle_log();
            runner.step = 10;
            runner.wait_frames = 12;
        }
        10 => {
            let p = runner.output_dir.join("06_battle_log.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 11;
            runner.wait_frames = 10;
        }
        // 7/9: Jump back from Battle Log to an earlier reveal without mutating run/RNG
        11 => {
            let gold_before = state.run.gold;
            let rng_before = state.run.rng_state;
            let shop_before = state.run.shop.clone();
            let reached = state.reached_frame_idx;
            state.scroll_log(isize::MAX);
            let target = state
                .log_rows()
                .into_iter()
                .skip(state.log_scroll_offset)
                .take(LOG_ROWS_PER_PAGE)
                .find(|row| row.frame_index == runner.rewound_target)
                .expect("older page contains the first commit")
                .frame_index;
            state.jump_to_beat(target);
            assert_eq!(state.reached_frame_idx, reached);
            assert!(!state.autoplay && !state.full_log_open && !state.battle_settled);
            assert_eq!(state.frame_idx, runner.rewound_target);
            assert_eq!(state.run.gold, gold_before);
            assert_eq!(state.run.rng_state, rng_before);
            assert_eq!(state.run.shop, shop_before);
            runner.step = 12;
            runner.wait_frames = 16;
        }
        12 => {
            let p = runner.output_dir.join("07_battle_rewound.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 13;
            runner.wait_frames = 10;
        }
        // 8/9: Skip through Verdict (unsettled until Continue!)
        13 => {
            let round_before = state.run.round;
            let lives_before = state.run.lives;
            state.skip_to_verdict();
            assert!(state.verdict_open);
            assert!(!state.battle_settled);
            assert_eq!(state.run.round, round_before);
            assert_eq!(state.run.lives, lives_before);
            runner.step = 14;
            runner.wait_frames = 14;
        }
        14 => {
            let p = runner.output_dir.join("08_verdict.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 40;
            runner.wait_frames = 10;
        }
        40 => {
            let h = arena_of_ideas::battle_playback::find_decisive_exchange(
                &state.run.catalog,
                state.battle.as_ref().unwrap(),
                state.is_champion_battle,
            )
            .unwrap();
            state.watch_highlight(h.frame_index);
            runner.step = 41;
        }
        41 => {
            if state.autoplay {
                return;
            }
            let h = arena_of_ideas::battle_playback::find_decisive_exchange(
                &state.run.catalog,
                state.battle.as_ref().unwrap(),
                state.is_champion_battle,
            )
            .unwrap();
            assert_eq!(state.frame_idx, h.frame_index);
            assert!(!state.verdict_open && !state.battle_settled);
            runner.step = 42;
            runner.wait_frames = 10;
        }
        42 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("highlight.png")));
            runner.step = 43;
            runner.wait_frames = 10;
        }
        43 => {
            state.skip_to_verdict();
            runner.step = 15;
        }
        // 9/9: Continue once into next Shop (verify single settlement!)
        15 => {
            let round_before = state.run.round;
            assert!(state.settle_current_battle(), "first Continue must settle");
            assert!(
                !state.settle_current_battle(),
                "second Continue must be a no-op"
            );
            assert_eq!(state.phase, TablePhase::Prep);
            assert_eq!(state.run.round, round_before + 1);
            let offer = state.run.shop.iter().position(Option::is_some).unwrap();
            let center = shop_offer_slot_center(offer, state.run.shop.len());
            codex::point(&mut window, center + Vec2::new(92., -98.));
            runner.step = 16;
            runner.wait_frames = 30;
        }
        16 => {
            faces.check_hover(false);
            let p = runner.output_dir.join("09_next_shop.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 17;
            runner.wait_frames = 8;
        }
        17..=25 => {
            if runner.step == 19 {
                faces.check_hover(true);
            }
            codex::walk(
                &mut runner,
                &mut commands,
                &book,
                &mut keys,
                &mut mouse,
                &mut window,
            );
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Preserved `--grid-walk`, `--playback-walk` & `--opening-walk` Drivers
// ---------------------------------------------------------------------------

fn drive_grid_walk(
    mut window: Single<&mut Window>,
    mut commands: Commands,
    mut runner: ResMut<GridWalkRunner>,
    mut state: ResMut<GridTableState>,
    mut exit: MessageWriter<AppExit>,
) {
    let final_cap = runner.final_capture.clone();
    if try_finish_walk(&mut runner.done_exit_frames, &final_cap, &mut exit) {
        return;
    }
    if runner.wait_frames > 0 {
        runner.wait_frames -= 1;
        return;
    }

    if runner.playback_focus {
        drive_playback_walk(&mut commands, &mut runner, &mut state, &mut window);
        return;
    }

    match runner.step {
        0 => {
            state.run.gold = 30;
            state.run.round = 3;
            state.run.shop = vec![
                Some(ShopOffer {
                    card_id: "pyromancer".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "cinder".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "mirror_trap".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "vampire".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "sun_idol".into(),
                    frozen: false,
                }),
            ];
            state
                .run
                .buy_to_slot(0, OwnedSlot::Grid(0))
                .expect("buy pyromancer TL");
            state
                .run
                .buy_to_slot(1, OwnedSlot::Grid(1))
                .expect("buy cinder TM");
            state
                .run
                .buy_to_slot(2, OwnedSlot::Grid(2))
                .expect("buy mirror_trap TR");
            state
                .run
                .buy_to_slot(3, OwnedSlot::Grid(3))
                .expect("buy vampire ML");
            state
                .run
                .buy_to_slot(4, OwnedSlot::Grid(4))
                .expect("buy sun_idol CENTER");
            state.run.shop = vec![
                Some(ShopOffer {
                    card_id: "venom_vial".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "pyromancer".into(),
                    frozen: true,
                }),
                Some(ShopOffer {
                    card_id: "pyromancer".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "sun_idol".into(),
                    frozen: false,
                }),
                Some(ShopOffer {
                    card_id: "witch".into(),
                    frozen: false,
                }),
            ];
            state
                .run
                .buy_to_slot(0, OwnedSlot::Bench(0))
                .expect("buy venom_vial to Bench 0");
            state.hovered_grid = Some((Side::You, 4));
            state.status_banner = "Walk 1/8: Prep Shop (3+2) + Sigil Art + Hover Arrows".into();
            state.dirty = true;
            runner.step = 1;
            runner.wait_frames = 14;
        }
        1 => {
            let p = runner.output_dir.join("01_prep_shop_bench.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 2;
            runner.wait_frames = 14;
        }
        2 => {
            state.hovered_grid = None;
            state
                .run
                .buy_to_slot(1, OwnedSlot::Grid(0))
                .expect("stack Lv.2 pyromancer");
            assert_eq!(state.run.grid[0].as_ref().unwrap().copies, 2);
            let dest = state
                .run
                .buy_to_slot(2, OwnedSlot::Bench(1))
                .expect("collapse Golden");
            assert!(state.run.get_owned(dest).unwrap().is_golden());
            state
                .run
                .move_or_stack(dest, OwnedSlot::Grid(0))
                .expect("move Golden to TL");
            assert!(state.run.grid[0].as_ref().unwrap().is_golden());
            state
                .run
                .buy_to_slot(3, OwnedSlot::Grid(4))
                .expect("stack Lv.2 sun_idol");
            assert_eq!(state.run.grid[4].as_ref().unwrap().copies, 2);
            state
                .run
                .move_or_stack(OwnedSlot::Bench(0), OwnedSlot::Grid(5))
                .expect("move venom_vial");
            state.status_banner = "Walk 2/8: Lv.2 (Sun Idol) & Golden Collapse (Pyromancer)".into();
            state.dirty = true;
            runner.step = 3;
            runner.wait_frames = 14;
        }
        3 => {
            let p = runner.output_dir.join("02_stack_lv2_golden.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 4;
            runner.wait_frames = 14;
        }
        4 => {
            state.sell_banner_forced = true;
            state.drag = Some(DragState {
                source: DragSource::Owned(OwnedSlot::Grid(2)),
                card_id: "mirror_trap".into(),
                copies: 1,
                warded: false,
                start_pos: Vec2::new(400.0, 400.0),
                design_pos: Vec2::new(SHOP_SELL_LEFT + SHOP_SELL_W * 0.5, SHOP_SELL_TOP + 52.0),
                moved: true,
                over_sell: true,
            });
            state.status_banner = "Walk 3/8: Drag-Only Sell Drop Banner".into();
            state.dirty = true;
            runner.step = 5;
            runner.wait_frames = 14;
        }
        5 => {
            let p = runner.output_dir.join("03_sell_banner.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 6;
            runner.wait_frames = 12;
        }
        6 => {
            state.drag = None;
            state.sell_banner_forced = false;
            let gold_before = state.run.gold;
            let refund = state
                .run
                .sell(OwnedSlot::Grid(2))
                .expect("sell mirror_trap");
            assert_eq!(refund, 2);
            assert_eq!(state.run.gold, gold_before + 2);
            state.champion_inspect = true;
            state.status_banner = "Walk 4/8: Champion Inspect".into();
            state.dirty = true;
            runner.step = 7;
            runner.wait_frames = 14;
        }
        7 => {
            let p = runner.output_dir.join("04_champion_inspect.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 8;
            runner.wait_frames = 10;
        }
        8 => {
            state.champion_inspect = false;
            if let Some(c) = state.run.grid[4].as_mut() {
                c.next_battle_ward = true;
            }
            let grid_before = state.run.grid.clone();
            let you_in = state.run.to_battle_input();
            let enemy = walk_fixture_enemy_board();
            let trace_a = simulate(&state.run.catalog, &you_in, &enemy);
            let trace_b = simulate(&state.run.catalog, &you_in, &enemy);
            assert_eq!(
                trace_a, trace_b,
                "grid-walk battle determinism check failed!"
            );
            let mut trace = state.run.fight(&enemy);
            assert_eq!(trace, trace_a);
            assert_eq!(
                state.run.grid, grid_before,
                "battle-is-a-copy restore check failed!"
            );
            for side in 0..2 {
                for c in trace.frames[0].grids[side].iter().flatten() {
                    assert_eq!(
                        c.face,
                        CardFaceState::FaceDown,
                        "Frame 0 must be 100% face-down"
                    );
                }
            }
            let mut walk_trace = trace.clone();
            if let Some(c) = walk_trace.frames[0].grids[1][2].as_mut() {
                c.sealed = true;
            }
            let commit_idx = 4.min(walk_trace.frames.len() - 1);
            walk_trace.frames[commit_idx].vitals[0].reflect = Some(ReflectKind::Half);
            walk_trace.frames[commit_idx].vitals[1].reflect = Some(ReflectKind::Full);
            trace = walk_trace;

            state.battle = Some(trace);
            state.battle_settled = false;
            state.verdict_open = false;
            state.recall_held = false;
            state.original_lineup = snapshot_player_lineup(&state.run);
            state.frame_idx = 0;
            state.reached_frame_idx = 0;
            state.prev_frame_idx = None;
            state.phase = TablePhase::Battle;
            state.autoplay = false;
            state.dirty = true;
            runner.step = 9;
            runner.wait_frames = 14;
        }
        9 => {
            let p = runner.output_dir.join("05_battle_facedown_ward_sealed.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 10;
            runner.wait_frames = 12;
        }
        10 => {
            state.set_frame(1);
            if let Some(b) = &state.battle {
                assert_eq!(b.frames[state.frame_idx].kind, FrameKind::Preview);
            }
            runner.step = 11;
            runner.wait_frames = 22;
        }
        11 => {
            let p = runner.output_dir.join("06_battle_preview_spotlight.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 12;
            runner.wait_frames = 12;
        }
        12 => {
            let total = state.battle.as_ref().map_or(1, |b| b.frames.len());
            let target = 4.min(total - 1);
            state.set_frame(target);
            runner.step = 13;
            runner.wait_frames = 22;
        }
        13 => {
            let p = runner.output_dir.join("07_battle_commit_reflect.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 14;
            runner.wait_frames = 12;
        }
        14 => {
            let run_gold_before = state.run.gold;
            let run_rng_before = state.run.rng_state;
            let run_shop_before = state.run.shop.clone();
            state.set_frame(2);
            assert_eq!(state.run.gold, run_gold_before);
            assert_eq!(state.run.rng_state, run_rng_before);
            assert_eq!(state.run.shop, run_shop_before);
            runner.step = 15;
            runner.wait_frames = 18;
        }
        15 => {
            let p = runner.output_dir.join("08_battle_rewind_scrubber.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 16;
            runner.wait_frames = 12;
        }
        16 => {
            state.run.round = state.run.final_round;
            state.run.lives = 3;
            state.run.gold = 3;
            state.run.r8_attempts = 0;
            state.run.r8_draws = 0;
            state.run.status = RunStatus::InProgress;
            state
                .run
                .finish_battle_to_next_shop(BattleOutcome::EnemyWin);
            assert_eq!(state.run.r8_attempts, 1);
            assert_eq!(state.run.lives, 2);
            assert_eq!(state.run.status, RunStatus::InProgress);
            state.phase = TablePhase::Prep;
            state.champion_inspect = false;
            state.enemy_board = state.champion_board.clone();
            state.battle = None;
            state.frame_idx = 0;
            state.reached_frame_idx = 0;
            state.prev_frame_idx = None;
            state.flips.clear();
            state.dirty = true;
            runner.step = 17;
            runner.wait_frames = 14;
        }
        17 => {
            let p = runner.output_dir.join("09_r8_counter_tune_shop.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 18;
            runner.wait_frames = 12;
        }
        18 => {
            state.run.finish_battle_to_next_shop(BattleOutcome::YouWin);
            assert_eq!(state.run.status, RunStatus::ChampionVictory);
            state.dirty = true;
            runner.step = 19;
            runner.wait_frames = 14;
        }
        19 => {
            let p = runner.output_dir.join("10_run_end_screen.png");
            runner.final_capture = Some(p.clone());
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            eprintln!(
                "grid_walk_ok: dir={} captures=10 final_status={:?} r8_attempts={}",
                runner.output_dir.display(),
                state.run.status,
                state.run.r8_attempts
            );
            runner.step = 20;
            runner.done_exit_frames = 6;
        }
        _ => {}
    }
}

fn drive_playback_walk(
    commands: &mut Commands,
    runner: &mut GridWalkRunner,
    state: &mut GridTableState,
    window: &mut Window,
) {
    match runner.step {
        90 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("guide.png")));
            runner.step = 91;
            runner.wait_frames = 12;
        }
        91 => {
            state.detail_modal = Some(DetailModalContent::Guide(1));
            state.dirty = true;
            runner.step = 93;
            runner.wait_frames = 12;
        }
        93 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("glossary.png")));
            runner.step = 94;
            runner.wait_frames = 10;
        }
        94 => {
            state.detail_modal = Some(DetailModalContent::Guide(2));
            state.dirty = true;
            runner.step = 95;
            runner.wait_frames = 12;
        }
        95 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("controls.png")));
            runner.step = 96;
            runner.wait_frames = 10;
        }
        96 => {
            state.detail_modal = None;
            state.selected_shop_slot = Some(DragSource::Owned(OwnedSlot::Grid(6)));
            codex::point(window, shop_board_slot_center(Side::You, 4));
            state.dirty = true;
            runner.step = 92;
            runner.wait_frames = 12;
        }
        92 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("placement.png")));
            runner.step = 97;
            runner.wait_frames = 10;
        }
        97 => {
            let index = state
                .run
                .shop
                .iter()
                .position(|o| {
                    o.as_ref().is_some_and(|o| {
                        state.run.catalog.card(&o.card_id).unwrap().tier
                            == crate::grid_cards::GridTier::IV
                    })
                })
                .unwrap();
            state.selected_shop_slot = Some(DragSource::Shop(index));
            state.dirty = true;
            runner.step = 98;
            runner.wait_frames = 12;
        }
        98 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("replace.png")));
            runner.step = 101;
            runner.wait_frames = 10;
        }
        101 => {
            apply_shop_move_or_buy(state, state.selected_shop_slot.unwrap(), OwnedSlot::Grid(4));
            assert!(state.undo_sale.is_some());
            runner.step = 102;
            runner.wait_frames = 12;
        }
        102 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("undo.png")));
            runner.step = 103;
            runner.wait_frames = 10;
        }
        103 => {
            state.undo_trade();
            assert_eq!(state.run.grid[4].as_ref().unwrap().card_id, "witch");
            runner.step = 2;
            runner.wait_frames = 10;
        }
        100 => {
            if state.verdict_open {
                let path = runner.output_dir.join("verdict.png");
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path.clone()));
                runner.final_capture = Some(path);
                runner.done_exit_frames = 10;
                eprintln!("action_walk_ok: shots={}", runner.shots);
            } else if let Some(q) = &state.sequence
                && q.frame.pair_number == 3
            {
                let name = format!("exchange_{:03}.png", runner.shots);
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(runner.output_dir.join(name)));
                runner.shots += 1;
                runner.wait_frames = 4;
            }
        }
        0 => {
            state.run.round = state.run.final_round;
            state.run.roll_shop();
            state.run.lives = 3;
            state.run.gold = 3;
            let entries: [(usize, &str, u8, bool); 9] = [
                (0, "assassin", 1, false),
                (1, "tax_shrine", 3, false),
                (2, "inquisitor", 3, false),
                (3, "soul_crucible", 2, false),
                (4, "witch", 1, false),
                (5, "war_horn", 1, false),
                (6, "pyromancer", 1, false),
                (7, "pyromancer", 1, false),
                (8, "mimic", 3, true),
            ];
            for (slot, cid, copies, warded) in entries {
                state.run.grid[slot] = Some(OwnedCard {
                    card_id: cid.into(),
                    copies,
                    bag_copies: copies,
                    next_battle_ward: warded,
                });
            }
            state.enemy_board = playback_reproducer_champion_board();
            state.champion_board = state.enemy_board.clone();
            state.status_banner = "Ready to fight the Champion".into();
            state.dirty = true;
            runner.step = 1;
            runner.wait_frames = 14;
        }
        1 => {
            if runner.action_walk {
                state.detail_modal = Some(DetailModalContent::Guide(0));
                state.dirty = true;
                runner.step = 90;
                runner.wait_frames = 14;
                return;
            }
            let p = runner.output_dir.join("01_shop_prep.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 2;
            runner.wait_frames = 8;
        }
        2 => {
            state.start_battle();
            assert!(state.autoplay, "Fight must start playback automatically");
            if runner.action_walk {
                runner.step = 100;
                return;
            }
            assert_eq!(state.frame_idx, 0);
            state.autoplay = false;
            runner.step = 3;
            runner.wait_frames = 14;
        }
        3 => {
            let p = runner.output_dir.join("02_opening_look.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 4;
            runner.wait_frames = 8;
        }
        4 => {
            let idx = state
                .battle
                .as_ref()
                .and_then(|b| {
                    b.frames
                        .iter()
                        .position(|f| f.pair_number == 3 && f.kind == FrameKind::Preview)
                })
                .expect("Pair 3 Preview");
            state.set_frame(idx);
            runner.step = 5;
            runner.wait_frames = 22;
        }
        5 => {
            let p = runner.output_dir.join("03_pair3_anticipation_preview.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 6;
            runner.wait_frames = 8;
        }
        6 => {
            let idx = state
                .battle
                .as_ref()
                .and_then(|b| {
                    b.frames
                        .iter()
                        .position(|f| f.pair_number == 3 && f.kind == FrameKind::Commit)
                })
                .expect("Pair 3 Commit");
            state.set_frame(idx);
            runner.step = 7;
            runner.wait_frames = 20;
        }
        7 => {
            let p = runner.output_dir.join("04_pair3_trap_resolution.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 8;
            runner.wait_frames = 8;
        }
        8 => {
            state.recall_forced = true;
            state.recall_held = true;
            state.dirty = true;
            runner.step = 9;
            runner.wait_frames = 12;
        }
        9 => {
            let p = runner.output_dir.join("05_hold_recall_lineup.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 10;
            runner.wait_frames = 8;
        }
        10 => {
            state.recall_forced = false;
            state.recall_held = false;
            let idx = state
                .battle
                .as_ref()
                .and_then(|b| b.frames.iter().position(|f| f.vitals[1].shield == 31))
                .expect("Champion reaches 31 Shield");
            state.set_frame(idx);
            state.inspect_effect(Side::Enemy, EffectKind::Shield);
            state.dirty = true;
            runner.step = 11;
            runner.wait_frames = 16;
        }
        11 => {
            let p = runner.output_dir.join("06_shield_sources_31.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 12;
            runner.wait_frames = 8;
        }
        12 => {
            state.detail_modal = None;
            state.full_log_open = true;
            state.dirty = true;
            runner.step = 13;
            runner.wait_frames = 12;
        }
        13 => {
            let p = runner.output_dir.join("07_full_chronicle_cursor.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 14;
            runner.wait_frames = 8;
        }
        14 => {
            let lives_before = state.run.lives;
            state.skip_to_verdict();
            assert!(state.verdict_open, "Skip must open Verdict");
            assert!(!state.battle_settled, "Skip must not settle battle yet");
            assert_eq!(
                state.run.lives, lives_before,
                "Lives unchanged before Continue"
            );
            runner.step = 15;
            runner.wait_frames = 14;
        }
        15 => {
            let p = runner.output_dir.join("08_verdict_after_skip.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 16;
            runner.wait_frames = 8;
        }
        16 => {
            assert!(state.settle_current_battle(), "First Continue must settle");
            assert!(
                !state.settle_current_battle(),
                "Second Continue must be a no-op"
            );
            assert_eq!(state.phase, TablePhase::Prep);
            assert_eq!(state.run.lives, 2);
            assert_eq!(state.run.r8_attempts, 1);
            runner.step = 17;
            runner.wait_frames = 14;
        }
        17 => {
            let p = runner.output_dir.join("09_after_continue_shop.png");
            runner.final_capture = Some(p.clone());
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            eprintln!(
                "playback_walk_ok: dir={} captures=9 lives={} r8_attempts={}",
                runner.output_dir.display(),
                state.run.lives,
                state.run.r8_attempts
            );
            runner.step = 18;
            runner.done_exit_frames = 6;
        }
        _ => {}
    }
}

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
    let final_cap = runner.final_capture.clone();
    if try_finish_walk(&mut runner.done_exit_frames, &final_cap, &mut exit) {
        return;
    }
    if runner.wait_frames > 0 {
        runner.wait_frames -= 1;
        return;
    }

    match runner.step {
        0 => {
            assert_eq!(state.run.round, 1);
            assert_eq!(state.run.gold, 6);
            assert_eq!(state.run.lives, 3);
            assert!(!state.enemy_opponent.is_champion);
            assert_eq!(state.enemy_board.iter().flatten().count(), 2);
            let p = runner.output_dir.join("01_run1_r1_shop.png");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            runner.step = 1;
            runner.wait_frames = 12;
        }
        1 => {
            let (i, j, sa, sb) = find_legal_r1_pair_with_outcome(
                &state.run,
                &state.enemy_board,
                BattleOutcome::EnemyWin,
            )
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
            state.battle = Some(trace);
            state.phase = TablePhase::Battle;
            state.frame_idx = last_idx;
            state.reached_frame_idx = last_idx;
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
        3 => {
            if let Some(b) = state.battle.take() {
                state.run.finish_battle_to_next_shop(b.outcome);
            }
            state.phase = TablePhase::Prep;
            state.frame_idx = 0;
            state.reached_frame_idx = 0;
            state.prev_frame_idx = None;
            state.flips.clear();
            state.assign_round_opponent();
            assert_eq!(state.run.round, 2);
            if runner.run1_outcome == Some(BattleOutcome::EnemyWin) {
                assert_eq!(state.run.lives, 2);
                if !runner.run1_has_tax {
                    assert_eq!(state.run.gold, 8);
                }
            }
            assert_eq!(state.enemy_board.iter().flatten().count(), 3);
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
        5 => {
            let next_seed = state.run.rng_state.wrapping_add(1);
            state.reset_run_for_seed(next_seed);
            assert_eq!(state.run.round, 1);
            assert_eq!(state.run.gold, 6);
            assert_eq!(state.run.lives, 3);
            assert!(!state.enemy_opponent.is_champion);
            assert_eq!(state.enemy_board.iter().flatten().count(), 2);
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
        7 => {
            let (i, j, sa, sb) = find_legal_r1_pair_with_outcome(
                &state.run,
                &state.enemy_board,
                BattleOutcome::YouWin,
            )
            .or_else(|| {
                find_legal_r1_pair_with_outcome(
                    &state.run,
                    &state.enemy_board,
                    BattleOutcome::EnemyWin,
                )
            })
            .unwrap_or((0, 1, 0, 1));
            state.run.buy_to_slot(i, OwnedSlot::Grid(sa)).unwrap();
            state.run.buy_to_slot(j, OwnedSlot::Grid(sb)).unwrap();
            let enemy = state.enemy_board.clone();
            let trace = state.run.fight(&enemy);
            let last_idx = trace.frames.len().saturating_sub(1);
            state.battle = Some(trace);
            state.phase = TablePhase::Battle;
            state.frame_idx = last_idx;
            state.reached_frame_idx = last_idx;
            state.prev_frame_idx = None;
            state.dirty = true;
            runner.step = 8;
            runner.wait_frames = 14;
        }
        8 => {
            let p = runner.output_dir.join("05_run2_r1_result.png");
            runner.final_capture = Some(p.clone());
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(p));
            eprintln!(
                "opening_walk_ok: dir={} captures=5",
                runner.output_dir.display()
            );
            runner.step = 9;
            runner.done_exit_frames = 6;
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

    match state.phase {
        TablePhase::Prep => {
            let has_selection_or_drag =
                state.selected_shop_slot.is_some() || state.drag.as_ref().is_some_and(|d| d.moved);

            // Left 3×3: Your Board (244×303px)
            for slot in 0..GRID_SLOTS {
                let c = shop_board_slot_center(Side::You, slot);
                let is_empty = state.run.grid[slot].is_none();
                let is_selected =
                    state.selected_shop_slot == Some(DragSource::Owned(OwnedSlot::Grid(slot)));
                let hl = if state.hovered_grid == Some((Side::You, slot)) {
                    0.88
                } else if is_selected {
                    0.95
                } else if has_selection_or_drag && is_empty {
                    0.65
                } else {
                    0.0
                };
                sockets_to_spawn.push((c, SHOP_CARD_W, SHOP_CARD_H, hl));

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
                        center: c,
                        w_px: SHOP_CARD_W,
                        z: if is_selected || hovered { 0.25 } else { REST_Z },
                        tex,
                        flash: 0.0,
                        golden_fx: if owned.is_golden() { 1.0 } else { 0.0 },
                        spotlight_glow: if is_selected { 0.85 } else { 0.0 },
                        hover: if hovered || is_selected { 0.75 } else { 0.0 },
                    });
                }
            }

            if state.champion_inspect {
                // Mirrored Right 3×3: Champion
                for slot in 0..GRID_SLOTS {
                    let c = shop_board_slot_center(Side::Enemy, slot);
                    let hl = if state.hovered_grid == Some((Side::Enemy, slot)) {
                        0.85
                    } else {
                        0.0
                    };
                    sockets_to_spawn.push((c, SHOP_CARD_W, SHOP_CARD_H, hl));
                    if let Some(champ) = &state.champion_board[slot]
                        && let Some(def) = state.run.catalog.card(&champ.card_id)
                    {
                        let copies = if champ.golden { 3 } else { 1 };
                        let tex =
                            cache.face(&art, &mut assets.images, def, copies, champ.warded, false);
                        cards_to_spawn.push(CardSpawn {
                            side: Some(Side::Enemy),
                            slot: Some(slot),
                            center: c,
                            w_px: SHOP_CARD_W,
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
                // Right: The Merchant (3+2 layout: 4 offers R1–R2, 5 offers R3+, no bench UI)
                let shop_slots = state.run.shop.len().min(5);
                for idx in 0..shop_slots {
                    let c = shop_offer_slot_center(idx, shop_slots);
                    let is_selected = state.selected_shop_slot == Some(DragSource::Shop(idx));
                    let frozen = state.run.shop[idx].as_ref().is_some_and(|o| o.frozen);
                    sockets_to_spawn.push((
                        c,
                        SHOP_CARD_W,
                        SHOP_CARD_H,
                        if is_selected {
                            0.95
                        } else if frozen {
                            0.55
                        } else {
                            0.0
                        },
                    ));
                    if let Some(off) = &state.run.shop[idx]
                        && let Some(def) = state.run.catalog.card(&off.card_id)
                    {
                        let tex = cache.face(&art, &mut assets.images, def, 1, false, false);
                        cards_to_spawn.push(CardSpawn {
                            side: None,
                            slot: Some(idx),
                            center: c,
                            w_px: SHOP_CARD_W,
                            z: if is_selected { 0.25 } else { REST_Z },
                            tex,
                            flash: 0.0,
                            golden_fx: 0.0,
                            spotlight_glow: if is_selected { 0.9 } else { 0.0 },
                            hover: if is_selected { 0.8 } else { 0.0 },
                        });
                    }
                }
            }
        }
        TablePhase::Battle => {
            let active_frame = state.picture();

            for side in [Side::You, Side::Enemy] {
                let s_idx = side.idx();
                for slot in 0..GRID_SLOTS {
                    let is_next = active_frame
                        .and_then(|f| f.next_active_slots[s_idx])
                        .is_some_and(|h| h.slot == slot);
                    let hl = if state.hovered_grid == Some((side, slot)) {
                        0.82
                    } else if is_next {
                        0.68
                    } else {
                        0.0
                    };
                    sockets_to_spawn.push((
                        battle_grid_slot_center(side, slot),
                        BATTLE_CARD_W,
                        BATTLE_CARD_H,
                        hl,
                    ));
                }
            }

            if let Some(trace) = &state.battle
                && let Some(frame) = active_frame
            {
                let prev_frame = state.prev_frame_idx.and_then(|pi| trace.frames.get(pi));

                for side in [Side::You, Side::Enemy] {
                    let s_idx = side.idx();
                    for slot in 0..GRID_SLOTS {
                        if let Some(card) = &frame.grids[s_idx][slot]
                            && let Some(def) = state.run.catalog.card(&card.card_id)
                        {
                            let is_active = state.sequence.as_ref().map_or_else(
                                || frame.actors[s_idx].as_ref().is_some_and(|a| a.slot == slot),
                                |q| {
                                    q.current().source.side == side
                                        && q.current().source.slot == Some(slot)
                                },
                            );
                            let back_tex = cache.back(
                                &art,
                                &mut assets.images,
                                def.color,
                                card.warded,
                                card.sealed,
                            );
                            let face_tex = if let Some(copies) =
                                revealed_copies(&trace.frames[0], &state.original_lineup, card)
                            {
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

                            let flipped_now = prev_frame
                                .and_then(|pf| pf.grids[s_idx][slot].as_ref())
                                .is_some_and(|pc| {
                                    pc.face == CardFaceState::FaceDown
                                        && pc.uid == card.uid
                                        && card.face == CardFaceState::Revealed
                                });

                            let flipping = flipped_now
                                && is_active
                                && !state.verdict_open
                                && !state.reduced_motion
                                && state.sequence.is_none();
                            let initial_tex = if flipping {
                                if let Some(ft) = face_tex.clone() {
                                    new_flips.push(ActiveFlipAnim {
                                        side,
                                        slot,
                                        elapsed: 0.0,
                                        duration: 0.35,
                                        to_tex: ft,
                                        golden: card.golden,
                                        swapped: false,
                                    });
                                }
                                back_tex
                            } else {
                                face_tex.unwrap_or(back_tex)
                            };

                            let (w, z, flash, glow, hover) = if is_active {
                                if frame.kind == FrameKind::Preview {
                                    (
                                        BATTLE_CARD_W * BATTLE_SPOTLIGHT_SCALE,
                                        SPOTLIGHT_Z,
                                        0.05,
                                        0.72,
                                        0.80,
                                    )
                                } else {
                                    (
                                        BATTLE_CARD_W * BATTLE_SPOTLIGHT_SCALE,
                                        SPOTLIGHT_Z,
                                        0.16,
                                        0.96,
                                        0.92,
                                    )
                                }
                            } else {
                                let scale = if card.face == CardFaceState::Revealed {
                                    0.965
                                } else {
                                    1.0
                                };
                                (BATTLE_CARD_W * scale, REST_Z, 0.0, 0.0, 0.0)
                            };
                            let golden_fx =
                                if !flipping && card.face == CardFaceState::Revealed && card.golden
                                {
                                    1.0
                                } else {
                                    0.0
                                };
                            cards_to_spawn.push(CardSpawn {
                                side: Some(side),
                                slot: Some(slot),
                                center: if is_active {
                                    battle_spotlight_center(side, slot)
                                } else {
                                    battle_grid_slot_center(side, slot)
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
            }
        }
    }

    state.flips = new_flips;
    state.prev_frame_idx = Some(state.frame_idx);

    // Spawn dark-indigo corner-bracket ✧ sockets (+12px border pad so L-brackets never clip)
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

    // Spawn 3D cards + dynamic shadows (perspective-compensated for exact design dimensions)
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
                params: Vec4::new(0.22, (0.50 + lift * 0.08).min(0.68), 0.0, 0.0),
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
            codex::Tilt::new(c.center, c.w_px),
            Transform::from_xyz(pos.x, pos.y, c.z)
                .with_scale(Vec3::splat(card_scale))
                .with_rotation(
                    if c.side.is_none()
                        && let (Some(index), Some(time)) = (c.slot, state.deal_time)
                    {
                        deal_rotation(index, time)
                    } else {
                        Quat::IDENTITY
                    },
                ),
            GridCardVisual {
                side: c.side,
                slot: c.slot,
                mat_handle,
            },
        ));
    }

    // Floating 3D Drag Ghost when dragging
    if let Some(drag) = &state.drag
        && drag.moved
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
        let scale = SHOP_CARD_W / PX_PER_UNIT / CARD_W * (CAM_Z - DRAG_GHOST_Z) / CAM_Z;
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
                .with_rotation(Quat::from_rotation_z(-0.04)),
            DragGhostVisual,
            codex::Tilt::new(drag.design_pos, SHOP_CARD_W),
        ));
    }
}

// ---------------------------------------------------------------------------
// 2D HUD Sync (Dispatched Cleanly to Modular Shop, Battle & Log Modules)
// ---------------------------------------------------------------------------

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
struct ShellNodes<'w, 's> {
    shop_shell: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<ShopShellRoot>,
            Without<ShopMerchantControlsRoot>,
            Without<ShopSellBannerNode>,
            Without<BattleShellRoot>,
            Without<DetailModalRoot>,
            Without<RecallOverlay>,
            Without<VerdictModal>,
            Without<RunEndModal>,
            Without<BattleLogModalRoot>,
        ),
    >,
    merchant_controls: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<ShopMerchantControlsRoot>,
            Without<ShopShellRoot>,
            Without<ShopSellBannerNode>,
            Without<BattleShellRoot>,
            Without<DetailModalRoot>,
            Without<RecallOverlay>,
            Without<VerdictModal>,
            Without<RunEndModal>,
            Without<BattleLogModalRoot>,
        ),
    >,
    sell_banner: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<ShopSellBannerNode>,
            Without<ShopShellRoot>,
            Without<ShopMerchantControlsRoot>,
            Without<BattleShellRoot>,
            Without<DetailModalRoot>,
            Without<RecallOverlay>,
            Without<VerdictModal>,
            Without<RunEndModal>,
            Without<BattleLogModalRoot>,
        ),
    >,
    battle_shell: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<BattleShellRoot>,
            Without<ShopShellRoot>,
            Without<ShopMerchantControlsRoot>,
            Without<ShopSellBannerNode>,
            Without<DetailModalRoot>,
            Without<RecallOverlay>,
            Without<VerdictModal>,
            Without<RunEndModal>,
            Without<BattleLogModalRoot>,
        ),
    >,
    detail_modal: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<DetailModalRoot>,
            Without<ShopShellRoot>,
            Without<ShopMerchantControlsRoot>,
            Without<ShopSellBannerNode>,
            Without<BattleShellRoot>,
            Without<RecallOverlay>,
            Without<VerdictModal>,
            Without<RunEndModal>,
            Without<BattleLogModalRoot>,
        ),
    >,
    recall_overlay: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<RecallOverlay>,
            Without<ShopShellRoot>,
            Without<ShopMerchantControlsRoot>,
            Without<ShopSellBannerNode>,
            Without<BattleShellRoot>,
            Without<DetailModalRoot>,
            Without<VerdictModal>,
            Without<RunEndModal>,
            Without<BattleLogModalRoot>,
        ),
    >,
    verdict_modal: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<VerdictModal>,
            Without<ShopShellRoot>,
            Without<ShopMerchantControlsRoot>,
            Without<ShopSellBannerNode>,
            Without<BattleShellRoot>,
            Without<DetailModalRoot>,
            Without<RecallOverlay>,
            Without<RunEndModal>,
            Without<BattleLogModalRoot>,
        ),
    >,
    run_end_modal: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<RunEndModal>,
            Without<ShopShellRoot>,
            Without<ShopMerchantControlsRoot>,
            Without<ShopSellBannerNode>,
            Without<BattleShellRoot>,
            Without<DetailModalRoot>,
            Without<RecallOverlay>,
            Without<VerdictModal>,
            Without<BattleLogModalRoot>,
        ),
    >,
    battle_log_modal: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<BattleLogModalRoot>,
            Without<ShopShellRoot>,
            Without<ShopMerchantControlsRoot>,
            Without<ShopSellBannerNode>,
            Without<BattleShellRoot>,
            Without<DetailModalRoot>,
            Without<RecallOverlay>,
            Without<VerdictModal>,
            Without<RunEndModal>,
        ),
    >,
}

#[derive(SystemParam)]
struct HudBodyRoots<'w, 's> {
    shop_spine: Query<'w, 's, (Entity, Option<&'static Children>), With<ShopSpineBody>>,
    shop_commands: Query<'w, 's, (Entity, Option<&'static Children>), With<ShopCommandsBody>>,
    shop_notice: Query<'w, 's, (Entity, Option<&'static Children>), With<ShopNoticeBody>>,
    shop_sell_text: Query<'w, 's, (Entity, Option<&'static Children>), With<ShopSellBannerText>>,
    shop_right_title: Query<'w, 's, &'static mut Text, With<ShopRightTitleText>>,
    battle_you_vitals:
        Query<'w, 's, (Entity, Option<&'static Children>), With<BattleYouVitalsRoot>>,
    battle_enemy_vitals:
        Query<'w, 's, (Entity, Option<&'static Children>), With<BattleEnemyVitalsRoot>>,
    battle_spine: Query<'w, 's, (Entity, Option<&'static Children>), With<BattleSpineBody>>,
    detail_body: Query<'w, 's, (Entity, Option<&'static Children>), With<DetailModalBody>>,
    recall_body: Query<'w, 's, (Entity, Option<&'static Children>), With<RecallBodyRoot>>,
    verdict_body: Query<'w, 's, (Entity, Option<&'static Children>), With<VerdictBodyRoot>>,
    run_end_body: Query<'w, 's, (Entity, Option<&'static Children>), With<RunEndBodyRoot>>,
    battle_log_body: Query<'w, 's, (Entity, Option<&'static Children>), With<BattleLogBodyRoot>>,
    dyn_overlay: Query<'w, 's, (Entity, Option<&'static Children>), With<DynamicOverlayRoot>>,
}

#[allow(clippy::too_many_arguments)]
fn sync_grid_hud(
    mut commands: Commands,
    state: Res<GridTableState>,
    fonts: Res<CardFonts>,
    mut shells: ShellNodes,
    mut bodies: HudBodyRoots,
    mut art: ResMut<CardArtEngine>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<GridTextureCache>,
    icons: Local<BattleIcons>,
    showcase: Option<Res<ShowcaseVitals>>,
) {
    // Rebuild only on user actions or a new frame, never on an autoplay timer tick.
    if !state.dirty {
        return;
    }

    // 1. Modular Blackletter Shop HUD
    if let (
        Ok(mut shop_shell),
        Ok(mut merchant_controls),
        Ok(mut sell_banner),
        Ok(mut right_title),
        Ok(spine),
        Ok(commands_body),
        Ok(notice_body),
        Ok(sell_text),
    ) = (
        shells.shop_shell.single_mut(),
        shells.merchant_controls.single_mut(),
        shells.sell_banner.single_mut(),
        bodies.shop_right_title.single_mut(),
        bodies.shop_spine.single(),
        bodies.shop_commands.single(),
        bodies.shop_notice.single(),
        bodies.shop_sell_text.single(),
    ) {
        sync_shop_hud(
            &mut commands,
            &state,
            &fonts,
            &mut shop_shell,
            &mut merchant_controls,
            &mut sell_banner,
            &mut right_title,
            spine,
            commands_body,
            notice_body,
            sell_text,
        );
    }

    // 2. Modular Blackletter Battle HUD + Modals
    if let (
        Ok(mut battle_shell),
        Ok(mut detail_modal),
        Ok(mut recall_overlay),
        Ok(mut verdict_modal),
        Ok(mut run_end_modal),
        Ok(you_vitals),
        Ok(enemy_vitals),
        Ok(battle_spine),
        Ok(detail_body),
        Ok(recall_body),
        Ok(verdict_body),
        Ok(run_end_body),
    ) = (
        shells.battle_shell.single_mut(),
        shells.detail_modal.single_mut(),
        shells.recall_overlay.single_mut(),
        shells.verdict_modal.single_mut(),
        shells.run_end_modal.single_mut(),
        bodies.battle_you_vitals.single(),
        bodies.battle_enemy_vitals.single(),
        bodies.battle_spine.single(),
        bodies.detail_body.single(),
        bodies.recall_body.single(),
        bodies.verdict_body.single(),
        bodies.run_end_body.single(),
    ) {
        let lineup = if state.recall_held || state.run.status != RunStatus::InProgress {
            let cards = if state.recall_held {
                state.original_lineup.clone()
            } else {
                snapshot_player_lineup(&state.run)
            };
            cards.map(|card| {
                card.and_then(|c| {
                    state
                        .run
                        .catalog
                        .card(&c.card_id)
                        .map(|d| cache.face(&art, &mut images, d, c.copies, c.warded, false))
                })
            })
        } else {
            default()
        };
        sync_battle_hud(
            &lineup,
            &mut commands,
            &state,
            &fonts,
            &icons,
            showcase.as_deref().map(|fixture| &fixture.0),
            &mut battle_shell,
            &mut detail_modal,
            &mut recall_overlay,
            &mut verdict_modal,
            &mut run_end_modal,
            you_vitals,
            enemy_vitals,
            battle_spine,
            detail_body,
            recall_body,
            verdict_body,
            run_end_body,
        );
    }

    // 3. Modular Blackletter Battle Log Overlay
    if let (Ok(mut log_modal), Ok(log_body)) = (
        shells.battle_log_modal.single_mut(),
        bodies.battle_log_body.single(),
    ) {
        sync_battle_log_modal(
            &mut commands,
            &state,
            &fonts,
            &mut log_modal,
            log_body,
            LogArt {
                engine: &mut art,
                images: &mut images,
                icons: &icons,
            },
        );
    }

    // 4. Lightweight Dynamic Overlays (frozen snowflake badges, hover arrows, battle NEXT/PENDING chips)
    if let Ok((ov_e, ch)) = bodies.dyn_overlay.single() {
        clear_children(&mut commands, ch);
        commands.entity(ov_e).with_children(|ov| {
            match state.phase {
                TablePhase::Prep => {
                    crate::blackletter_shop::shop_highlights(ov, &state);
                    crate::blackletter_shop::board_guide(ov, &fonts, &state);
                    // Frozen ❄ badge on frozen Merchant offers
                    if !state.champion_inspect {
                        let shop_slots = state.run.shop.len().min(5);
                        for idx in 0..shop_slots {
                            if state.run.shop[idx].as_ref().is_some_and(|o| o.frozen) {
                                let c = shop_offer_slot_center(idx, shop_slots);
                                ov.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(c.x - SHOP_CARD_W * 0.5 + 10.0),
                                        top: Val::Px(c.y - SHOP_CARD_H * 0.5 + 52.0),
                                        width: Val::Px(34.0),
                                        height: Val::Px(34.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(Val::Px(1.5)),
                                        border_radius: BorderRadius::MAX,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.03, 0.11, 0.21, 0.92)),
                                    BorderColor::all(ICE_ACTIVE_BORDER),
                                    GlobalZIndex(12),
                                    Pickable::IGNORE,
                                ))
                                .with_children(|b| {
                                    spawn_sym_text(
                                        b,
                                        "❄",
                                        &fonts,
                                        18.0,
                                        ICE_ACTIVE_BORDER,
                                        true,
                                        false,
                                    );
                                });
                            }
                        }
                    }

                    // Compact directional hover cues on Your Board
                    if let Some((Side::You, slot)) = state.hovered_grid
                        && state.run.grid[slot].is_some()
                    {
                        let src = shop_board_slot_center(Side::You, slot);
                        for (arrow, n_slot) in controller_directions(slot) {
                            let dst = shop_board_slot_center(Side::You, n_slot);
                            let mid = src.lerp(dst, 0.50);
                            ov.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(mid.x - 14.0),
                                    top: Val::Px(mid.y - 14.0),
                                    width: Val::Px(28.0),
                                    height: Val::Px(28.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(Val::Px(1.2)),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                },
                                BackgroundColor(DARK_INDIGO_PANEL),
                                BorderColor::all(BRASS_HI),
                                GlobalZIndex(14),
                                Pickable::IGNORE,
                            ))
                            .with_children(|pill| {
                                spawn_sym_text(pill, arrow, &fonts, 13.0, BRASS_HI, true, false);
                            });
                        }
                    }
                }
                TablePhase::Battle => {
                    if let Some(q) = &state.sequence {
                        action::overlay(ov, &fonts, &state, q);
                    } else if let Some(frame) = state.picture() {
                        // Next active position markers (position only — NEVER leaks identity)
                        for side in [Side::You, Side::Enemy] {
                            if let Some(hint) = frame.next_active_slots[side.idx()] {
                                let c = battle_grid_slot_center(side, hint.slot);
                                let (label, col) = match hint.origin {
                                    BeatOrigin::Sweep => ("NEXT", BRASS_HI),
                                    BeatOrigin::Echo => ("NEXT · ECHO", CRIMSON_LIFE),
                                    BeatOrigin::Rewind => ("NEXT · RE-FLIP", VIOLET),
                                    BeatOrigin::CapDrain => ("NEXT", EMERALD),
                                };
                                ov.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(c.x - 56.0),
                                        top: Val::Px(
                                            (c.y - BATTLE_CARD_H * 0.5 + 8.0).max(BATTLE_GRID_TOP),
                                        ),
                                        width: Val::Px(112.0),
                                        height: Val::Px(22.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(Val::Px(1.4)),
                                        ..default()
                                    },
                                    BackgroundColor(DARK_INDIGO_PANEL),
                                    BorderColor::all(col),
                                    GlobalZIndex(18),
                                    Pickable::IGNORE,
                                ))
                                .with_children(|pill| {
                                    spawn_sym_text(pill, label, &fonts, 11.5, col, true, false);
                                });
                            }
                        }

                        crate::blackletter_battle::mark_active_pair(ov, frame);
                    }
                }
            }
        });
    }
}

// ---------------------------------------------------------------------------
// Unit Tests (Flip Math, Rewind Invariance, Single Settlement & Blind Opening)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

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
    fn rewind_restores_exact_state_without_mutating_run_or_rng() {
        let (mut run, champion_record, enemy_opponent) = GridTableState::new_run_parts(0x53, 8);
        run.gold = 20;
        run.shop = vec![
            Some(ShopOffer {
                card_id: "pyromancer".into(),
                frozen: false,
            }),
            Some(ShopOffer {
                card_id: "sun_idol".into(),
                frozen: false,
            }),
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
            battle_settled: false,
            is_champion_battle: false,
            verdict_open: false,
            recall_held: false,
            recall_btn_held: false,
            recall_forced: false,
            original_lineup: Default::default(),
            frame_idx: 0,
            reached_frame_idx: 0,
            prev_frame_idx: None,
            autoplay: false,
            speed: PlaybackSpeed::Normal,
            autoplay_timer: 0.0,
            pause_after: None,
            sequence: None,
            reduced_motion: false,
            order: false,
            sound: true,
            large_type: false,
            undo_sale: None,
            notice_time: 0.,
            full_log_open: false,
            log_scroll_offset: 0,
            log_detail: None,
            practice: false,
            shop_changes: vec![],
            change_time: 0.,
            detail_modal: None,
            selected_shop_slot: None,
            sell_banner_forced: false,
            status_banner: String::new(),
            shop_notice: 0,
            gild_flash: None,
            deal_time: None,
            hovered_grid: None,
            drag: None,
            flips: Vec::new(),
            dirty: false,
        };

        let last = trace.frames.len() - 1;
        ts.set_frame(last);
        assert_eq!(ts.frame_idx, last);
        assert_eq!(ts.reached_frame_idx, last);
        ts.toggle_log();
        ts.jump_to_beat(last + 1);
        assert!(ts.full_log_open);
        ts.jump_to_beat(1);
        assert!(!ts.full_log_open && !ts.autoplay && !ts.battle_settled);
        assert_eq!(ts.frame_idx, 1);
        assert_eq!(ts.reached_frame_idx, last);
        assert_eq!(
            ts.battle.as_ref().unwrap().frames[ts.frame_idx],
            trace.frames[1]
        );
        assert_eq!(ts.run.gold, gold_snap);
        assert_eq!(ts.run.rng_state, rng_snap);
        assert_eq!(ts.run.shop, shop_snap);
        assert_eq!(ts.run.grid, grid_snap);

        // Verify skip lands on verdict without settling, and Continue settles exactly once
        let lives_before = ts.run.lives;
        let round_before = ts.run.round;
        assert!(!ts.settle_current_battle(), "only Verdict can settle");
        ts.skip_to_verdict();
        ts.toggle_playback();
        assert_eq!(ts.frame_idx, 0);
        assert!(ts.autoplay && !ts.verdict_open);
        ts.skip_to_verdict();
        assert!(ts.verdict_open);
        assert!(!ts.battle_settled);
        assert_eq!(ts.frame_idx, last);
        assert_eq!(ts.run.lives, lives_before);
        assert_eq!(ts.run.round, round_before);
        assert!(ts.settle_current_battle());
        assert!(
            !ts.settle_current_battle(),
            "double settlement must be impossible"
        );
        assert_eq!(ts.phase, TablePhase::Prep);
    }

    #[test]
    fn undo_replacement_restores_offer_gold_board_and_bag() {
        let mut state = shop_fixture();
        let target = OwnedSlot::Grid(0);
        state.run.buy_to_slot(0, target).unwrap();
        let before = state.run.clone();
        apply_shop_move_or_buy(&mut state, DragSource::Shop(1), target);
        assert_ne!(before.grid, state.run.grid);
        state.undo_trade();
        assert_eq!(before.grid, state.run.grid);
        assert_eq!(before.shop, state.run.shop);
        assert_eq!(before.gold, state.run.gold);
        assert_eq!(before.bag, state.run.bag);
        assert_eq!(before.rng_state, state.run.rng_state);
    }
    fn shop_fixture() -> GridTableState {
        let (run, champion_record, enemy_opponent) =
            GridTableState::new_run_parts(DEFAULT_TABLETOP_SEED, 8);
        GridTableState {
            run,
            phase: TablePhase::Prep,
            champion_inspect: false,
            champion_board: champion_record.board.slots.clone(),
            champion_record,
            enemy_board: enemy_opponent.board.clone(),
            enemy_opponent,
            battle: None,
            battle_settled: false,
            is_champion_battle: false,
            verdict_open: false,
            recall_held: false,
            recall_btn_held: false,
            recall_forced: false,
            original_lineup: Default::default(),
            frame_idx: 0,
            reached_frame_idx: 0,
            prev_frame_idx: None,
            autoplay: false,
            speed: PlaybackSpeed::Normal,
            autoplay_timer: 0.0,
            pause_after: None,
            sequence: None,
            reduced_motion: false,
            order: false,
            sound: true,
            large_type: false,
            undo_sale: None,
            notice_time: 0.,
            full_log_open: false,
            log_scroll_offset: 0,
            log_detail: None,
            practice: false,
            shop_changes: vec![],
            change_time: 0.,
            detail_modal: None,
            selected_shop_slot: None,
            sell_banner_forced: false,
            status_banner: String::new(),
            shop_notice: 0,
            gild_flash: None,
            deal_time: None,
            hovered_grid: None,
            drag: None,
            flips: Vec::new(),
            dirty: false,
        }
    }

    #[test]
    fn shield_and_hp_land_separately_and_practice_never_spends_a_life() {
        let mut state = shop_fixture();
        let before = state.run.clone();
        state.practice_battle();
        let original = state.battle.clone().unwrap();
        state.step_action();
        assert_eq!(state.picture().unwrap().kind, FrameKind::Preview);
        state.play_next();
        let before_hit = state.picture().unwrap().vitals.clone();
        state.tick_action(action::IMPACT - 0.01);
        assert_eq!(state.picture().unwrap().vitals, before_hit);
        state.tick_action(0.02);
        assert_eq!(state.picture().unwrap().vitals[1].shield, 5);
        state.step_action();
        assert_eq!(state.picture().unwrap().vitals[1].shield, 0);
        assert_eq!(state.picture().unwrap().vitals[1].hp, 25);
        state.step_action();
        assert!(state.sequence.as_ref().unwrap().overflow);
        assert_eq!(state.picture().unwrap().vitals[1].hp, 24);
        assert_eq!(state.battle.as_ref().unwrap(), &original);
        state.jump_to_beat(0);
        assert!(state.sequence.is_none());
        assert_eq!(state.picture().unwrap(), &original.frames[0]);
        state.skip_to_verdict();
        assert!(state.settle_current_battle());
        assert_eq!(state.phase, TablePhase::Prep);
        assert_eq!(state.run.rng_state, before.rng_state);
        assert_eq!(state.run.grid, before.grid);
        assert_eq!(state.run.gold, before.gold);
        assert_eq!(state.run.lives, before.lives);
        assert!(state.run.last_battle.is_none());
    }

    #[test]
    fn no_empty_board_dead_end_and_no_empty_fight() {
        let mut state = shop_fixture();
        for _ in 0..6 {
            state.shop_action(GridButton::Reroll);
        }
        assert_eq!(state.run.gold, BUY_COST);
        state.shop_action(GridButton::Fight);
        assert_eq!(state.phase, TablePhase::Prep);
        state.run.buy_to_slot(0, OwnedSlot::Grid(0)).unwrap();
        state.selected_shop_slot = Some(DragSource::Owned(OwnedSlot::Grid(0)));
        state.shop_action(GridButton::SellSelected);
        assert!(state.run.grid[0].is_some());
    }

    #[test]
    fn review_after_elimination_cannot_settle_twice() {
        let mut state = shop_fixture();
        state.run.lives = 1;
        state.enemy_board = default();
        state.enemy_board[0] = Some(GridSlotInput::golden("pyromancer"));
        state.start_battle();
        state.skip_to_verdict();
        assert!(state.settle_current_battle());
        assert_eq!(state.run.status, RunStatus::RunDefeat);
        state.review_final();
        assert_eq!(state.phase, TablePhase::Battle);
        state.skip_to_verdict();
        assert!(state.settle_current_battle());
        assert_eq!(state.run.lives, 0);
        assert_eq!(state.run.status, RunStatus::RunDefeat);
        assert_eq!(state.phase, TablePhase::Prep);
    }

    #[test]
    fn click_and_drag_share_stacks_gild_inspect_and_refunds() {
        let mut ts = shop_fixture();
        ts.run.gold = 21;
        ts.run.shop = (0..3)
            .map(|_| {
                Some(ShopOffer {
                    card_id: "pyromancer".into(),
                    frozen: false,
                })
            })
            .collect();
        let slot = |i| DragSource::Owned(OwnedSlot::Grid(i));
        let at = |i| shop_board_slot_center(Side::You, i);
        let click = |ts: &mut GridTableState, source| {
            ts.press_shop_card(source, Vec2::ZERO, false);
            ts.release_shop_card(Vec2::ZERO);
        };
        let drag = |ts: &mut GridTableState, source, dest| {
            ts.press_shop_card(source, Vec2::ZERO, false);
            ts.drag.as_mut().unwrap().moved = true;
            ts.release_shop_card(dest);
        };
        ts.shop_action(GridButton::ToggleFreezeShop);
        ts.press_shop_card(DragSource::Shop(0), Vec2::ZERO, true);
        assert!(matches!(
            ts.detail_modal,
            Some(DetailModalContent::ShopCard(_))
        ));
        assert!(ts.drag.is_none());
        ts.detail_modal = None;
        click(&mut ts, DragSource::Shop(0));
        click(&mut ts, slot(0));
        assert!(ts.run.is_shop_frozen());
        drag(&mut ts, DragSource::Shop(1), at(0));
        assert_eq!(ts.run.grid[0].as_ref().unwrap().copies, 2);
        click(&mut ts, DragSource::Shop(2));
        click(&mut ts, slot(0));
        assert_eq!(ts.gild_flash, Some((0, 0.)));
        assert_eq!(ts.run.gold, 12);
        assert!(!ts.run.is_shop_frozen());
        ts.shop_action(GridButton::ToggleFreezeShop);
        assert!(!ts.run.is_shop_frozen());
        ts.run.grid[1] = Some(OwnedCard::new("sun_idol"));
        drag(&mut ts, slot(0), at(1));
        assert_eq!(ts.run.grid[0].as_ref().unwrap().card_id, "sun_idol");
        assert!(ts.gild_flash.is_none());
        click(&mut ts, slot(1));
        click(&mut ts, slot(2));
        assert!(ts.run.grid[2].as_ref().unwrap().is_golden());
        drag(
            &mut ts,
            slot(2),
            Vec2::new(SHOP_SELL_LEFT + 10., SHOP_SELL_TOP + 10.),
        );
        assert_eq!(ts.run.gold, 18);
        click(&mut ts, slot(0));
        ts.shop_action(GridButton::SellSelected);
        assert_eq!(ts.run.gold, 20);
        ts.run.grid[0] = Some(OwnedCard::synthetic("sun_idol", 2));
        click(&mut ts, slot(0));
        ts.shop_action(GridButton::SellSelected);
        assert_eq!(ts.run.gold, 24);
        assert!(ts.run.grid.iter().all(Option::is_none));
        assert!(ts.run.bench.iter().all(Option::is_none));
    }

    #[test]
    fn shop_reroll_thaws_and_clears_selection_but_inspect_blocks_rerolls() {
        let mut ts = shop_fixture();
        ts.shop_action(GridButton::ToggleFreezeShop);
        assert!(ts.run.is_shop_frozen());
        ts.selected_shop_slot = Some(DragSource::Shop(0));
        ts.shop_action(GridButton::InspectSelected);
        ts.shop_action(GridButton::Reroll);
        assert!(ts.run.is_shop_frozen());
        ts.detail_modal = None;
        ts.shop_action(GridButton::Reroll);
        assert_eq!(ts.run.gold, 6 - crate::grid_run::REROLL_COST);
        assert!(!ts.run.is_shop_frozen());
        assert!(ts.selected_shop_slot.is_none() && ts.deal_time.is_some());
        assert!(ts.run.shop.iter().flatten().all(|o| !o.frozen));
    }

    #[test]
    fn log_pages_clamp_and_reopen_around_the_paused_cursor() {
        let mut ts = shop_fixture();
        ts.run.grid = std::array::from_fn(|_| Some(OwnedCard::new("sun_idol")));
        ts.start_battle();
        let last = ts.battle.as_ref().unwrap().frames.len() - 1;
        ts.set_frame(last);
        ts.toggle_log();
        assert!(!ts.autoplay);
        assert_eq!(ts.log_scroll_offset, 0);
        ts.scroll_log(100);
        let max = ts.log_rows().len() - LOG_ROWS_PER_PAGE;
        assert!(max > 0);
        assert_eq!(ts.log_scroll_offset, max);
        ts.scroll_log(-1);
        assert_eq!(ts.log_scroll_offset, max - 1);
        ts.scroll_log(-100);
        assert_eq!(ts.log_scroll_offset, 0);
        ts.jump_to_beat(0);
        ts.toggle_log();
        assert_eq!(ts.log_scroll_offset, max);
        ts.jump_to_beat(last);
        assert_eq!(ts.frame_idx, last);
        assert!(!ts.verdict_open && !ts.battle_settled);
    }

    #[test]
    fn first_shop_and_new_run_use_blind_r1_ghosts_and_update_life_and_catchup_gold() {
        let mut ts = shop_fixture();

        assert_eq!(ts.run.round, 1);
        assert_eq!(ts.run.gold, 6);
        assert_eq!(ts.run.lives, 3);
        assert!(!ts.enemy_opponent.is_champion);
        assert_eq!(ts.enemy_board.iter().flatten().count(), 2);
        assert_eq!(ts.champion_record.player_tag, "Tabletop Champion");
        assert_eq!(ts.champion_board.iter().flatten().count(), 9);
        assert_eq!(
            ts.champion_board,
            arena_of_ideas::async_pvp::default_tabletop_champion_board()
        );

        let win_pair =
            find_legal_r1_pair_with_outcome(&ts.run, &ts.enemy_board, BattleOutcome::YouWin)
                .expect("default seed must have reachable R1 win");
        let loss_pair =
            find_legal_r1_pair_with_outcome(&ts.run, &ts.enemy_board, BattleOutcome::EnemyWin)
                .expect("default seed must have reachable R1 loss");
        assert_ne!(win_pair, loss_pair);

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
            assert_eq!(ts.run.gold, 8);
        }
        assert!(!ts.enemy_opponent.is_champion);
        assert_eq!(ts.enemy_board.iter().flatten().count(), 3);

        let next_seed = ts.run.rng_state.wrapping_add(1);
        ts.reset_run_for_seed(next_seed);
        assert_eq!(ts.run.round, 1);
        assert_eq!(ts.run.gold, 6);
        assert_eq!(ts.run.lives, 3);
        assert!(ts.run.grid.iter().all(Option::is_none));
        assert!(!ts.enemy_opponent.is_champion);
        assert_eq!(ts.enemy_board.iter().flatten().count(), 2);
    }
}
