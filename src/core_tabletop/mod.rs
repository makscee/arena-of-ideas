//! Core Autobattler 3D Walnut Tabletop & Scripted Walk (`makscee/games#43`, Slice 1 `#44`).
//!
//! Default player-facing entry replacing Outworld Extraction:
//! - Live 3D top-row Shop (`3` T1 / `4` T2 / `5` T3–T4) on the 16:9 dark walnut table
//! - Top-edge Today's Champion slide-down overlay toggle (never replaces the Shop)
//! - 5-slot Prep lineup (`Slot 1 = CLASH` leftmost → `Slot 5` rightmost)
//! - 8-slot fanned 3D Hand
//! - Universal Drag-to-Graft (`0g`, Hand → Board or Board → Board) + Free Ungraft (`0g`)
//! - Golden Triples + Discover Pick-1-of-3 overlay
//! - Level-2 True Fusion crest (dormant → lit after 1 battle together → clickable evolution)
//! - Vertical Slot-1 Queue Clash playback expanding smoothly to 6–7 combat slots on summons
//! - Deterministic `--core-walk <dir>` capture runner verifying every mechanic end-to-end.

use std::collections::HashMap;
use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    text::LineBreak,
};

use crate::{
    card_ui::{CardArtEngine, CardFonts},
    cards::CardColor,
    core_cards::{CoreAbility, TeamAuraKind, UnitAuraKind, UnitAuras},
    core_combat::{
        CombatEvent, CombatOutcome, CombatReport, CombatSide, CombatUnitSnapshot,
        MAX_COMBAT_SLOTS,
    },
    core_run::{
        CORE_BOARD_SLOTS, CORE_BUY_COST, CORE_HAND_SLOTS, CORE_MAX_ROUNDS, CORE_REROLL_COST,
        CORE_SELL_GRAFTED_VALUE, CORE_SELL_VALUE, CoreRunState, CoreRunStatus, CoreUnit,
        DiscoverSource, FusionCrest, core_next_tier_unlock,
    },
    layout::{self, CAM_Z, DESIGN_H, DESIGN_W, LANE_H, LANE_W, PX_PER_UNIT, to_world_at},
    materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial},
    outworld_ui::is_core_autobattler_mode,
};

// ---------------------------------------------------------------------------
// 3D Geometry & Palette Constants (1920×1080 Design Space)
// ---------------------------------------------------------------------------

const CARD_W: f32 = LANE_W / PX_PER_UNIT;
const CARD_H: f32 = CARD_W * 7.0 / 5.0;

const DESK_Z: f32 = -0.80;
const SOCKET_Z: f32 = -0.792;
const SHADOW_Z: f32 = -0.782;
const REST_Z: f32 = 0.0;
const HOVER_Z: f32 = 1.45;
const DRAG_Z: f32 = 2.40;
const CLASH_Z: f32 = 1.10;

const TOP_ROW_Y: f32 = 238.0;
const YOU_ROW_Y: f32 = 614.0;
const DESK_MIDLINE_Y: f32 = (TOP_ROW_Y + YOU_ROW_Y) * 0.5;
const LANE_SCALE: f32 = 0.86;
const PREP_XS: [f32; 5] = [440.0, 690.0, 940.0, 1190.0, 1440.0];

const HAND_CENTER_X: f32 = 960.0;
const HAND_BASE_Y: f32 = 972.0;
const HAND_HOVER_Y: f32 = 852.0;
const HAND_SCALE: f32 = 0.80;
const HAND_HOVER_SCALE: f32 = 1.12;
const HAND_SPAN: f32 = 1180.0;

const DRAG_THRESHOLD_PX: f32 = 10.0;

const BRASS: Color = Color::srgb(0.88, 0.74, 0.44);
const BRASS_HI: Color = Color::srgb(0.98, 0.86, 0.56);
const BRASS_DIM: Color = Color::srgba(0.80, 0.65, 0.37, 0.45);
const PARCHMENT: Color = Color::srgb(0.94, 0.90, 0.82);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.68);
const CRIMSON: Color = Color::srgb(0.88, 0.30, 0.25);
const EMERALD: Color = Color::srgb(0.30, 0.80, 0.50);
const COBALT: Color = Color::srgb(0.34, 0.68, 0.96);
const PANEL_BG: Color = Color::srgba(0.06, 0.048, 0.038, 0.92);
const OVERLAY_BG: Color = Color::srgba(0.05, 0.04, 0.032, 0.96);
const BTN_BG: Color = Color::srgba(0.12, 0.092, 0.066, 0.95);
const BTN_PRIMARY_BG: Color = Color::srgba(0.28, 0.20, 0.09, 0.98);
const BTN_FUSE_BG: Color = Color::srgba(0.36, 0.25, 0.08, 0.99);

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
                    animate_core_cards,
                    sync_core_hud_and_overlays,
                )
                    .chain()
                    .run_if(is_core_autobattler_mode),
            );
    }
}

// ---------------------------------------------------------------------------
// Rich Symbol Text Helper (DejaVuSans-Bold for ★ ◆ ◈ ✦ ♥ × — ZERO tofu!)
// ---------------------------------------------------------------------------

fn is_sym_glyph(c: char) -> bool {
    matches!(
        c,
        '★' | '☆' | '◆' | '◇' | '◈' | '✦' | '♥' | '↳' | '▲' | '▼' | '◀' | '▶' | '×' | '❄'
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
// Dynamic Slot Layout (5 Prep slots → smooth 6–7 Combat slot compaction)
// ---------------------------------------------------------------------------

fn row_slot_layout(count: usize, idx: usize) -> (f32, f32) {
    match count {
        0..=5 => {
            if count == 3 {
                let xs = [660.0, 940.0, 1220.0];
                (xs[idx.min(2)], LANE_SCALE)
            } else if count == 4 {
                let xs = [540.0, 806.0, 1072.0, 1338.0];
                (xs[idx.min(3)], LANE_SCALE)
            } else {
                (PREP_XS[idx.min(4)], LANE_SCALE)
            }
        }
        6 => {
            let start = 335.0;
            let step = 224.0;
            (start + idx as f32 * step, 0.77)
        }
        _ => {
            let start = 285.0;
            let step = 202.0;
            (start + idx as f32 * step, 0.70)
        }
    }
}

/// Combat row layout anchored so Slot 1 (`idx == 0`) ALWAYS aligns vertically between You and Enemy!
fn combat_slot_layout(max_row_count: usize, idx: usize) -> (f32, f32) {
    match max_row_count {
        0..=5 => (PREP_XS[idx.min(4)], LANE_SCALE),
        6 => (335.0 + idx as f32 * 224.0, 0.77),
        _ => (285.0 + idx as f32 * 202.0, 0.70),
    }
}
fn hand_slot_layout(count: usize, idx: usize) -> (Vec2, f32, f32) {
    if count == 0 {
        return (Vec2::new(HAND_CENTER_X, HAND_BASE_Y), 0.0, HAND_SCALE);
    }
    let pitch = if count <= 1 {
        0.0
    } else {
        (HAND_SPAN / (count as f32)).min(156.0)
    };
    let center = (count as f32 - 1.0) * 0.5;
    let rel = idx as f32 - center;
    let x = HAND_CENTER_X + rel * pitch;
    let arc_y = HAND_BASE_Y + rel * rel * 3.8;
    let rot = -rel * 0.032;
    (Vec2::new(x, arc_y), rot, HAND_SCALE)
}

// ---------------------------------------------------------------------------
// State, Playback & ECS Components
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
    active: bool,
}

#[derive(Debug, Clone)]
struct CombatPlaybackState {
    opponent_label: String,
    is_champion: bool,
    report: CombatReport,
    event_idx: usize,
    beat_timer: f32,
    current_turn: u32,
    you: Vec<CombatUnitSnapshot>,
    enemy: Vec<CombatUnitSnapshot>,
    clash_lunge: f32,
    extra_strike_side: Option<CombatSide>,
    callout: String,
    finished: bool,
}

impl CombatPlaybackState {
    fn from_report(round: u32, opponent_label: String, is_champion: bool, report: CombatReport) -> Self {
        let (you, enemy) = match report.events.first() {
            Some(CombatEvent::BattleStart { you, enemy }) => (you.clone(), enemy.clone()),
            _ => (Vec::new(), Vec::new()),
        };
        Self {
            opponent_label,
            is_champion,
            report,
            event_idx: 1,
            beat_timer: 0.35,
            current_turn: 0,
            you,
            enemy,
            clash_lunge: 0.0,
            extra_strike_side: None,
            callout: format!("Round {round} — Queue Clash!"),
            finished: false,
        }
    }

    /// Advances playback by one logical combat event; returns true if visuals changed.
    fn step_one_event(&mut self) -> bool {
        if self.event_idx >= self.report.events.len() {
            self.finished = true;
            self.clash_lunge = 0.0;
            self.extra_strike_side = None;
            return false;
        }
        let ev = self.report.events[self.event_idx].clone();
        self.event_idx += 1;
        self.clash_lunge = 0.0;
        self.extra_strike_side = None;

        match ev {
            CombatEvent::BattleStart { you, enemy } => {
                self.you = you;
                self.enemy = enemy;
            }
            CombatEvent::TurnStart { turn } => {
                self.current_turn = turn;
                self.callout = format!("Turn {turn} — Start of Turn");
            }
            CombatEvent::AuraAdded {
                side,
                target_uid,
                aura,
                total_charges,
                ..
            } => {
                let board = self.board_mut(side);
                if let Some(u) = board.iter_mut().find(|u| u.uid == target_uid) {
                    match aura {
                        UnitAuraKind::Shield => u.auras.shield = total_charges,
                        UnitAuraKind::Thorns => u.auras.thorns = total_charges,
                        UnitAuraKind::Hex => u.auras.hex = total_charges,
                    }
                    self.callout = format!("{} gained ◈ {} ×{total_charges}", u.name, aura.name());
                }
            }
            CombatEvent::AuraTriggered {
                side,
                target_uid,
                aura,
                remaining_charges,
            } => {
                let board = self.board_mut(side);
                if let Some(u) = board.iter_mut().find(|u| u.uid == target_uid) {
                    match aura {
                        UnitAuraKind::Shield => u.auras.shield = remaining_charges,
                        UnitAuraKind::Thorns => u.auras.thorns = remaining_charges,
                        UnitAuraKind::Hex => u.auras.hex = remaining_charges,
                    }
                    self.callout = format!("◈ {} triggered on {}", aura.name(), u.name);
                }
            }
            CombatEvent::TeamAuraTriggered { side, aura, amount } => {
                let who = if side == CombatSide::You { "You" } else { "Enemy" };
                self.callout = format!("{who} ✦ {} ({amount})", aura.name());
            }
            CombatEvent::StatBuff {
                side,
                target_uid,
                pwr_delta,
                hp_delta,
                new_pwr,
                new_hp,
            } => {
                let board = self.board_mut(side);
                if let Some(u) = board.iter_mut().find(|u| u.uid == target_uid) {
                    u.pwr = new_pwr;
                    u.hp = new_hp;
                    if new_hp > u.max_hp {
                        u.max_hp = new_hp;
                    }
                    self.callout = format!("{} +{pwr_delta}/+{hp_delta}", u.name);
                }
            }
            CombatEvent::FrontClash {
                turn,
                you_raw_dmg,
                enemy_raw_dmg,
                ..
            } => {
                self.current_turn = turn;
                self.clash_lunge = 1.0;
                self.callout = format!(
                    "Turn {turn} · Vertical Slot-1 Clash ({you_raw_dmg} vs {enemy_raw_dmg})"
                );
            }
            CombatEvent::ExtraStrike {
                turn,
                side,
                strike_number,
                raw_dmg,
                spilled,
                ..
            } => {
                self.current_turn = turn;
                self.clash_lunge = 0.85;
                self.extra_strike_side = Some(side);
                let spill_tag = if spilled { " · SPILL!" } else { "" };
                self.callout =
                    format!("★ Strike #{strike_number} ({raw_dmg} dmg{spill_tag})");
            }
            CombatEvent::AbilityShot { label, damage, .. } => {
                self.callout = format!("{label}: {damage} dmg");
            }
            CombatEvent::Damage {
                target_side,
                target_uid,
                amount,
                remaining_hp,
                ..
            } => {
                let board = self.board_mut(target_side);
                if let Some(u) = board.iter_mut().find(|u| u.uid == target_uid) {
                    u.hp = remaining_hp;
                    self.callout = format!("{} took -{amount} dmg", u.name);
                }
            }
            CombatEvent::Heal {
                side,
                target_uid,
                amount,
                new_hp,
            } => {
                let board = self.board_mut(side);
                if let Some(u) = board.iter_mut().find(|u| u.uid == target_uid) {
                    u.hp = new_hp;
                    if new_hp > u.max_hp {
                        u.max_hp = new_hp;
                    }
                    self.callout = format!("{} stole +{amount} HP", u.name);
                }
            }
            CombatEvent::UnitSummoned {
                side,
                slot,
                unit,
                board_len,
            } => {
                let name = unit.name.clone();
                let board = self.board_mut(side);
                let idx = slot.min(board.len());
                board.insert(idx, unit);
                self.callout =
                    format!("Summoned {name} ({board_len}/{MAX_COMBAT_SLOTS} Combat Slots)");
            }
            CombatEvent::UnitDied { side, uid, name, .. } => {
                let board = self.board_mut(side);
                if let Some(u) = board.iter_mut().find(|u| u.uid == uid) {
                    u.hp = 0;
                }
                self.callout = format!("{name} fell!");
            }
            CombatEvent::BoardSlide { side, order } => {
                let board = self.board_mut(side);
                let mut reordered = Vec::with_capacity(order.len());
                for uid in order {
                    if let Some(pos) = board.iter().position(|u| u.uid == uid) {
                        reordered.push(board.remove(pos));
                    }
                }
                *board = reordered;
            }
            CombatEvent::Fatigue { turn, damage } => {
                self.callout = format!("Turn {turn} Fatigue: -{damage} HP to all units!");
            }
            CombatEvent::BattleEnd { outcome, turns } => {
                self.finished = true;
                let verdict = match outcome {
                    CombatOutcome::Victory => "VICTORY!",
                    CombatOutcome::Defeat => "DEFEAT (-1 Life)",
                    CombatOutcome::Draw => "DRAW (0 Lives Lost)",
                };
                self.callout = format!("{verdict} in {turns} turns");
            }
            CombatEvent::IdeasCopied { from_name, .. } => {
                self.callout = format!("Copied ideas from {from_name}");
            }
            CombatEvent::NextShopGoldBonus { amount, .. } => {
                self.callout = format!("+{amount}g next shop!");
            }
            CombatEvent::PermanentHpGained { amount, .. } => {
                self.callout = format!("Vampire permanently gained +{amount} HP");
            }
        }
        true
    }

    fn board_mut(&mut self, side: CombatSide) -> &mut Vec<CombatUnitSnapshot> {
        match side {
            CombatSide::You => &mut self.you,
            CombatSide::Enemy => &mut self.enemy,
        }
    }

    fn team_auras_for(&self, side: CombatSide, run: &CoreRunState) -> Vec<TeamAuraKind> {
        let board = match side {
            CombatSide::You => &self.you,
            CombatSide::Enemy => &self.enemy,
        };
        let mut out = Vec::new();
        for u in board {
            if u.hp <= 0 {
                continue;
            }
            for cid in [Some(u.card_id.as_str()), u.graft_card_id.as_deref()]
                .into_iter()
                .flatten()
            {
                if let Some(def) = run.catalog.card(cid) {
                    for ab in &def.combat_abilities {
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
            }
        }
        out
    }
}

#[derive(Component)]
struct CoreCamera;

#[derive(Component)]
struct CoreCardMesh {
    zone: CardZone,
    target_pos: Vec2,
    target_z: f32,
    target_scale: f32,
    target_rot_z: f32,
    shadow_ent: Entity,
}

#[derive(Component)]
struct CoreCardShadow;

#[derive(Component)]
struct CoreHudRoot;

#[derive(Component)]
struct CoreDynamicUiRoot;

#[derive(Component)]
struct CoreActionButton(CoreButton);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoreButton {
    ToggleChampionOverlay,
    NewRun,
    Reroll,
    FreezeAll,
    Fight,
    BuyShop(usize),
    ToggleFreezeSlot(usize),
    MoveBoardLeft(usize),
    MoveBoardRight(usize),
    ReturnBoardToHand(usize),
    UngraftBoard(usize),
    EvolveFusion(usize),
    SellBoard(usize),
    SellHand(usize),
    PickDiscover(usize),
    SkipCombat,
    ContinueAfterCombat,
}

#[derive(Resource)]
struct CoreMeshes {
    card: Handle<Mesh>,
    shadow: Handle<Mesh>,
}

/// Texture cache key so cards only re-bake when their rendered identity/stats change.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CoreFaceKey {
    card_id: String,
    graft_id: Option<String>,
    graft_golden: bool,
    pwr: i32,
    hp: i32,
    golden: bool,
    fusion_ready: Option<bool>,
    is_token: bool,
    token_note: Option<String>,
}

#[derive(Resource)]
struct CoreSession {
    run: CoreRunState,
    stage: CoreStage,
    champion_overlay_open: bool,
    selected: Option<Selection>,
    hovered: Option<CardZone>,
    drag: Option<DragState>,
    cursor_design: Vec2,
    playback: Option<CombatPlaybackState>,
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
            selected: None,
            hovered: None,
            drag: None,
            cursor_design: Vec2::new(DESIGN_W * 0.5, DESIGN_H * 0.5),
            playback: None,
            face_cache: HashMap::new(),
            toast: Some((
                "Buy from Shop (3g) · Drag Hand → Board to Deploy or Graft (0g) · Tab: Champion"
                    .into(),
                4.0,
            )),
            cards_dirty: true,
            ui_dirty: true,
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), 3.2));
        self.ui_dirty = true;
    }

    fn mark_dirty(&mut self) {
        self.cards_dirty = true;
        self.ui_dirty = true;
    }

    fn start_combat(&mut self) {
        if self.stage != CoreStage::Prep {
            return;
        }
        match self.run.fight_round() {
            Ok(summary) => {
                self.champion_overlay_open = false;
                self.selected = None;
                self.drag = None;
                self.toast = None;
                self.playback = Some(CombatPlaybackState::from_report(
                    summary.round,
                    summary.opponent_label,
                    summary.is_champion,
                    summary.report,
                ));
                self.stage = CoreStage::Combat;
                self.mark_dirty();
            }
            Err(e) => self.set_toast(format!("{e}")),
        }
    }

    fn finish_combat(&mut self) {
        self.playback = None;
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
        let fusion_ready = match crest {
            FusionCrest::None => None,
            FusionCrest::Dormant { .. } => Some(false),
            FusionCrest::Ready { .. } => Some(true),
        };
        let key = CoreFaceKey {
            card_id: unit.card_id.clone(),
            graft_id: unit.graft.as_ref().map(|g| g.card_id.clone()),
            graft_golden: unit.graft.as_ref().is_some_and(|g| g.golden),
            pwr,
            hp,
            golden: unit.golden,
            fusion_ready,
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
        let handle =
            art.spawn_core_card_face(images, host, graft, pwr, hp, unit.golden, fusion_ready);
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
            fusion_ready: None,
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
            fusion_ready: None,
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
// Startup: 3D Walnut Tabletop, Camera, Recessed Prep Sockets, HUD Root
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn setup_core_tabletop(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut desk_mats: ResMut<Assets<DeskMaterial>>,
    mut socket_mats: ResMut<Assets<SocketMaterial>>,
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
            params: Vec4::new(desk_px_per_unit, DESK_MIDLINE_Y, 0.0, 0.0),
        })),
        Transform::from_xyz(0.0, 0.0, DESK_Z),
    ));

    // 5 recessed Prep sockets (`Slot 1 = Front/Leftmost .. Slot 5 = Back/Rightmost`)
    let socket_px = Vec2::new(LANE_W + 30.0, LANE_H + 30.0);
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
        let pos = to_world_at(Vec2::new(lx, YOU_ROW_Y), SOCKET_Z);
        commands.spawn((
            Mesh3d(socket_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(pos.x, pos.y, SOCKET_Z).with_scale(Vec3::splat(LANE_SCALE)),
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

fn fit_core_stage(
    windows: Query<&Window>,
    mut cameras: Query<&mut Projection, With<CoreCamera>>,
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
// Input Handling (Click, Drag-to-Deploy, Drag-to-Graft, Keyboard Shortcuts)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn handle_core_buttons(
    mut session: ResMut<CoreSession>,
    q: Query<(&Interaction, &CoreActionButton), Changed<Interaction>>,
) {
    for (interaction, action) in &q {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action.0 {
            CoreButton::ToggleChampionOverlay => {
                session.champion_overlay_open = !session.champion_overlay_open;
                session.ui_dirty = true;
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
                        "Shop frozen (free)"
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
                    session.set_toast("Bought unit into Hand (-3g)");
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
            CoreButton::UngraftBoard(idx) => match session.run.ungraft_board(idx) {
                Ok(_) => {
                    session.set_toast("Ungrafted cleanly (0g) — partner returned to Hand");
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            CoreButton::EvolveFusion(idx) => match session.run.evolve_true_fusion(idx) {
                Ok(fid) => {
                    session.set_toast(format!("★ Evolved True Fusion: {}!", fid.to_uppercase()));
                    session.selected = None;
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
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
            CoreButton::SkipCombat => {
                if let Some(pb) = session.playback.as_mut() {
                    while !pb.finished {
                        pb.step_one_event();
                    }
                }
                session.mark_dirty();
            }
            CoreButton::ContinueAfterCombat => session.finish_combat(),
        }
    }
}

fn hit_test_card(pos: Vec2, center: Vec2, scale: f32) -> bool {
    let hw = LANE_W * 0.5 * scale;
    let hh = LANE_H * 0.5 * scale;
    (pos.x - center.x).abs() <= hw && (pos.y - center.y).abs() <= hh
}

fn find_hovered_zone(session: &CoreSession, cursor: Vec2) -> Option<CardZone> {
    if session.stage != CoreStage::Prep
        || session.champion_overlay_open
        || !session.run.pending_discovers.is_empty()
    {
        return None;
    }
    // Check Hand first (topmost Z)
    let h_len = session.run.hand.len();
    for i in (0..h_len).rev() {
        let (center, _, sc) = hand_slot_layout(h_len, i);
        if hit_test_card(cursor, center, sc) {
            return Some(CardZone::Hand(i));
        }
    }
    // Check Prep Board
    for i in 0..session.run.board.len() {
        let center = Vec2::new(PREP_XS[i.min(4)], YOU_ROW_Y);
        if hit_test_card(cursor, center, LANE_SCALE) {
            return Some(CardZone::Board(i));
        }
    }
    // Check Shop
    let s_len = session.run.shop.len();
    for i in 0..s_len {
        if session.run.shop[i].is_none() {
            continue;
        }
        let (x, sc) = row_slot_layout(s_len, i);
        if hit_test_card(cursor, Vec2::new(x, TOP_ROW_Y), sc) {
            return Some(CardZone::Shop(i));
        }
    }
    None
}

fn handle_core_input(
    mut session: ResMut<CoreSession>,
    windows: Query<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    if let Some((_, ttl)) = session.toast.as_mut() {
        *ttl -= time.delta_secs();
        if *ttl <= 0.0 {
            session.toast = None;
            session.ui_dirty = true;
        }
    }

    if keys.just_pressed(KeyCode::Tab) {
        session.champion_overlay_open = !session.champion_overlay_open;
        session.ui_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        let next_seed = session.run.seed.wrapping_add(0x9E37_79B9);
        *session = CoreSession::new(next_seed);
        return;
    }
    if keys.just_pressed(KeyCode::Space) && session.stage == CoreStage::Prep {
        session.start_combat();
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    if let Some(pos) = cursor_to_design(window) {
        session.cursor_design = pos;
    }
    let cursor = session.cursor_design;
    session.hovered = find_hovered_zone(&session, cursor);

    if session.stage != CoreStage::Prep
        || session.champion_overlay_open
        || !session.run.pending_discovers.is_empty()
    {
        session.drag = None;
        return;
    }

    // Mouse Press: start drag or buy Shop card
    if mouse.just_pressed(MouseButton::Left) {
        match session.hovered {
            Some(CardZone::Shop(slot)) => match session.run.buy(slot) {
                Ok(_) => {
                    session.set_toast("Bought unit into Hand (-3g)");
                    session.mark_dirty();
                }
                Err(e) => session.set_toast(format!("{e}")),
            },
            Some(CardZone::Hand(idx)) => {
                session.selected = Some(Selection::Hand(idx));
                session.drag = Some(DragState {
                    from: Selection::Hand(idx),
                    start_px: cursor,
                    active: false,
                });
                session.ui_dirty = true;
            }
            Some(CardZone::Board(idx)) => {
                session.selected = Some(Selection::Board(idx));
                session.drag = Some(DragState {
                    from: Selection::Board(idx),
                    start_px: cursor,
                    active: false,
                });
                session.ui_dirty = true;
            }
            _ => {}
        }
    }

    // Mouse Hold: promote drag past threshold
    if mouse.pressed(MouseButton::Left)
        && let Some(drag) = session.drag.as_mut()
        && !drag.active
        && cursor.distance(drag.start_px) >= DRAG_THRESHOLD_PX
    {
        drag.active = true;
    }

    // Mouse Release: drop to Deploy, Graft (0g), or Reorder
    if mouse.just_released(MouseButton::Left)
        && let Some(drag) = session.drag.take()
        && drag.active
    {
        // Check if dropped onto an existing Board unit -> Universal Graft!
        let mut dropped_board_idx = None;
        for i in 0..session.run.board.len() {
            let center = Vec2::new(PREP_XS[i.min(4)], YOU_ROW_Y);
            if hit_test_card(cursor, center, LANE_SCALE) {
                dropped_board_idx = Some(i);
                break;
            }
        }
        let in_board_band = (cursor.y - YOU_ROW_Y).abs() < 165.0;

        match (drag.from, dropped_board_idx) {
            (Selection::Hand(h_idx), Some(host_idx)) => {
                match session.run.graft_from_hand(h_idx, host_idx) {
                    Ok(crest) => {
                        let msg = match crest {
                            FusionCrest::Dormant { fusion_id } => format!(
                                "Grafted (0g)! Curated pair: fight 1 battle to unlock {}",
                                fusion_id.to_uppercase()
                            ),
                            _ => "Grafted (0g)! Both ideas now run on one body".into(),
                        };
                        session.selected = Some(Selection::Board(host_idx));
                        session.set_toast(msg);
                        session.mark_dirty();
                    }
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
            (Selection::Hand(h_idx), None) if in_board_band => {
                match session.run.deploy_from_hand(h_idx, None) {
                    Ok(b_idx) => {
                        session.selected = Some(Selection::Board(b_idx));
                        session.mark_dirty();
                    }
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
            (Selection::Board(src_idx), Some(host_idx)) if src_idx != host_idx => {
                match session.run.graft_board_to_board(src_idx, host_idx) {
                    Ok((new_host, _)) => {
                        session.selected = Some(Selection::Board(new_host));
                        session.set_toast("Grafted board unit (0g)!");
                        session.mark_dirty();
                    }
                    Err(e) => session.set_toast(format!("{e}")),
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Combat Playback Ticker
// ---------------------------------------------------------------------------

fn tick_core_combat(
    mut session: ResMut<CoreSession>,
    walk_runner: Option<Res<CoreWalkRunner>>,
    time: Res<Time>,
) {
    if session.stage != CoreStage::Combat {
        return;
    }
    // During scripted `--core-walk`, the walk runner steps combat deterministically to the exact frame!
    if walk_runner.is_some() {
        return;
    }
    let mut changed = false;
    if let Some(pb) = session.playback.as_mut()
        && !pb.finished
    {
        pb.beat_timer -= time.delta_secs();
        if pb.beat_timer <= 0.0 {
            pb.beat_timer = 0.55;
            changed = pb.step_one_event();
        }
    }
    if changed {
        session.mark_dirty();
    }
}

// ---------------------------------------------------------------------------
// Reconcile & Animate 3D Cards on the Walnut Table
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn reconcile_core_cards(
    mut commands: Commands,
    mut session: ResMut<CoreSession>,
    art: Res<CardArtEngine>,
    card_meshes: Res<CoreMeshes>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    existing_cards: Query<(Entity, &CoreCardMesh)>,
    existing_shadows: Query<Entity, With<CoreCardShadow>>,
) {
    if !session.cards_dirty {
        return;
    }
    session.cards_dirty = false;

    for (ent, _) in &existing_cards {
        commands.entity(ent).despawn();
    }
    for ent in &existing_shadows {
        commands.entity(ent).despawn();
    }

    struct DesiredCard {
        zone: CardZone,
        tex: Handle<Image>,
        pos: Vec2,
        z: f32,
        scale: f32,
        rot_z: f32,
        is_dual: bool,
        is_golden: bool,
    }

    let mut desired: Vec<DesiredCard> = Vec::new();

    match session.stage {
        CoreStage::Prep | CoreStage::RunOver => {
            // 1. Live 3D Top-Row Shop (3 / 4 / 5 cards)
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
                let (x, sc) = row_slot_layout(shop_len, i);
                desired.push(DesiredCard {
                    zone: CardZone::Shop(i),
                    tex,
                    pos: Vec2::new(x, TOP_ROW_Y),
                    z: REST_Z,
                    scale: sc,
                    rot_z: 0.0,
                    is_dual: false,
                    is_golden: false,
                });
            }

            // 2. 5-Slot Prep Lineup (`Slot 1 = Front/Leftmost .. Slot 5 = Back/Rightmost`)
            let board_units = session.run.board.clone();
            for (i, unit) in board_units.iter().enumerate() {
                let crest = session.run.fusion_crest(i);
                let tex = session.face_for_run_unit(unit, &crest, &art, &mut images);
                desired.push(DesiredCard {
                    zone: CardZone::Board(i),
                    tex,
                    pos: Vec2::new(PREP_XS[i.min(4)], YOU_ROW_Y),
                    z: REST_Z,
                    scale: LANE_SCALE,
                    rot_z: 0.0,
                    is_dual: unit.is_grafted() || unit.is_true_fusion,
                    is_golden: unit.golden,
                });
            }

            // 3. 8-Slot Fanned Hand
            let hand_units = session.run.hand.clone();
            let hand_len = hand_units.len();
            for (i, unit) in hand_units.iter().enumerate() {
                let tex = session.face_for_run_unit(unit, &FusionCrest::None, &art, &mut images);
                let (pos, rot, sc) = hand_slot_layout(hand_len, i);
                desired.push(DesiredCard {
                    zone: CardZone::Hand(i),
                    tex,
                    pos,
                    z: REST_Z + 0.04 * i as f32,
                    scale: sc,
                    rot_z: rot,
                    is_dual: unit.is_grafted() || unit.is_true_fusion,
                    is_golden: unit.golden,
                });
            }
        }
        CoreStage::Combat => {
            if let Some(pb) = session.playback.clone() {
                let max_len = pb.you.len().max(pb.enemy.len());
                for (i, snap) in pb.enemy.iter().enumerate() {
                    let tex = session.face_for_snapshot(snap, &art, &mut images);
                    let (x, sc) = combat_slot_layout(max_len, i);
                    let lunge = if i == 0 && pb.clash_lunge > 0.0 {
                        match pb.extra_strike_side {
                            Some(CombatSide::You) => -12.0 * pb.clash_lunge,
                            _ => 80.0 * pb.clash_lunge,
                        }
                    } else {
                        0.0
                    };
                    let z = if i == 0 && pb.clash_lunge > 0.0 {
                        CLASH_Z
                    } else {
                        REST_Z
                    };
                    desired.push(DesiredCard {
                        zone: CardZone::CombatEnemy(i),
                        tex,
                        pos: Vec2::new(x, TOP_ROW_Y + lunge),
                        z,
                        scale: sc,
                        rot_z: 0.0,
                        is_dual: snap.secondary.is_some(),
                        is_golden: snap.golden,
                    });
                }

                for (i, snap) in pb.you.iter().enumerate() {
                    let tex = session.face_for_snapshot(snap, &art, &mut images);
                    let (x, sc) = combat_slot_layout(max_len, i);
                    let lunge = if i == 0 && pb.clash_lunge > 0.0 {
                        match pb.extra_strike_side {
                            Some(CombatSide::Enemy) => 12.0 * pb.clash_lunge,
                            _ => -88.0 * pb.clash_lunge,
                        }
                    } else {
                        0.0
                    };
                    let z = if i == 0 && pb.clash_lunge > 0.0 {
                        CLASH_Z + 0.08
                    } else {
                        REST_Z
                    };
                    desired.push(DesiredCard {
                        zone: CardZone::CombatYou(i),
                        tex,
                        pos: Vec2::new(x, YOU_ROW_Y + lunge),
                        z,
                        scale: sc,
                        rot_z: 0.0,
                        is_dual: snap.secondary.is_some(),
                        is_golden: snap.golden,
                    });
                }
            }
        }
    }

    for d in desired {
        let shadow_pos = to_world_at(d.pos + Vec2::new(10.0, 14.0), SHADOW_Z);
        let shadow_ent = commands
            .spawn((
                Mesh3d(card_meshes.shadow.clone()),
                MeshMaterial3d(shadow_mats.add(ShadowMaterial {
                    params: Vec4::new(0.45, 0.0, 0.0, 0.0),
                })),
                Transform::from_xyz(shadow_pos.x, shadow_pos.y, SHADOW_Z)
                    .with_scale(Vec3::splat(d.scale))
                    .with_rotation(Quat::from_rotation_z(d.rot_z)),
                CoreCardShadow,
            ))
            .id();

        let mat = surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, if d.is_dual { 1.0 } else { 0.0 }),
            fx: Vec4::new(0.0, if d.is_golden { 1.0 } else { 0.0 }, 0.0, 0.0),
            face_texture: d.tex,
        });
        let cw = to_world_at(d.pos, d.z);
        commands.spawn((
            Mesh3d(card_meshes.card.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(cw.x, cw.y, d.z)
                .with_scale(Vec3::splat(d.scale))
                .with_rotation(Quat::from_rotation_z(d.rot_z)),
            CoreCardMesh {
                zone: d.zone,
                target_pos: d.pos,
                target_z: d.z,
                target_scale: d.scale,
                target_rot_z: d.rot_z,
                shadow_ent,
            },
        ));
    }
}

fn animate_core_cards(
    session: Res<CoreSession>,
    mut cards: Query<(&CoreCardMesh, &mut Transform), Without<CoreCardShadow>>,
    mut shadows: Query<&mut Transform, With<CoreCardShadow>>,
) {
    for (card, mut tf) in &mut cards {
        let is_dragged = session.drag.as_ref().is_some_and(|d| {
            d.active
                && (matches!(
                    (d.from, card.zone),
                    (Selection::Hand(a), CardZone::Hand(b)) if a == b
                ) || matches!(
                    (d.from, card.zone),
                    (Selection::Board(a), CardZone::Board(b)) if a == b
                ))
        });
        let is_hovered = session.hovered == Some(card.zone);

        let (pos, z, sc, rot_z) = if is_dragged {
            (session.cursor_design, DRAG_Z, LANE_SCALE * 1.04, 0.0)
        } else if is_hovered && matches!(card.zone, CardZone::Hand(_)) {
            (
                Vec2::new(card.target_pos.x, HAND_HOVER_Y),
                HOVER_Z,
                HAND_HOVER_SCALE,
                0.0,
            )
        } else if is_hovered {
            (
                card.target_pos + Vec2::new(0.0, -10.0),
                HOVER_Z * 0.65,
                card.target_scale * 1.06,
                card.target_rot_z,
            )
        } else {
            (card.target_pos, card.target_z, card.target_scale, card.target_rot_z)
        };

        let world = to_world_at(pos, z).extend(z);
        tf.translation = tf.translation.lerp(world, 0.38);
        tf.scale = tf.scale.lerp(Vec3::splat(sc), 0.38);
        tf.rotation = tf.rotation.slerp(Quat::from_rotation_z(rot_z), 0.38);

        if let Ok(mut stf) = shadows.get_mut(card.shadow_ent) {
            let sw = to_world_at(pos + Vec2::new(10.0, 14.0), SHADOW_Z).extend(SHADOW_Z);
            stf.translation = stf.translation.lerp(sw, 0.38);
            stf.scale = stf.scale.lerp(Vec3::splat(sc), 0.38);
            stf.rotation = stf.rotation.slerp(Quat::from_rotation_z(rot_z), 0.38);
        }
    }
}

// ---------------------------------------------------------------------------
// Whisper HUD, Tucked ◈ Auras, ✦ Team Flank, Champion Slide-Down & Discover UI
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
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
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
    bottom_y: f32,
) {
    let entries = auras.entries();
    if entries.is_empty() {
        return;
    }
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: Val::Px(center_x - 104.0),
        top: Val::Px(bottom_y),
        width: Val::Px(208.0),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(6.0),
        ..default()
    })
    .with_children(|row| {
        for (kind, charges) in entries {
            let accent = color_accent(kind.color());
            row.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(accent),
            ))
            .with_children(|chip| {
                spawn_sym_text(
                    chip,
                    &format!("◈ {} ×{charges}", kind.name()),
                    fonts,
                    12.5,
                    accent,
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
        left: Val::Px(26.0),
        top: Val::Px(top_y),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(|col| {
        for &kind in auras {
            let accent = color_accent(kind.color());
            col.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(accent),
            ))
            .with_children(|pill| {
                spawn_sym_text(
                    pill,
                    &format!("{label_prefix}✦ {}", kind.name()),
                    fonts,
                    14.0,
                    accent,
                    true,
                );
            });
        }
    });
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

    // Pre-bake any textures needed for Champion Overlay or Discover Overlay before spawning UI
    let champ = session.run.todays_champion().clone();
    let champ_textures: Vec<Handle<Image>> = if session.champion_overlay_open {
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
    let selected = session.selected;
    let toast = session.toast.as_ref().map(|(s, _)| s.clone());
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
    let board_crests: Vec<(bool, FusionCrest)> = (0..board_len)
        .map(|i| (session.run.board[i].is_grafted(), session.run.fusion_crest(i)))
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
        // 1. Top Whisper HUD Bar
        // -------------------------------------------------------------------
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(24.0),
                top: Val::Px(14.0),
                right: Val::Px(24.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|bar| {
            // Left stats pill
            bar.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(16.0),
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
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
                let next_hint = core_next_tier_unlock(round)
                    .map(|(t, r)| format!(" (T{t} @ R{r})"))
                    .unwrap_or_else(|| " (MAX)".into());
                let hearts: String = "♥ ".repeat(usize::from(lives)).trim_end().to_string();

                spawn_sym_text(
                    stats,
                    &format!("Round {round} / {CORE_MAX_ROUNDS}"),
                    &fonts,
                    17.0,
                    PARCHMENT,
                    true,
                );
                spawn_sym_text(stats, "·", &fonts, 16.0, MUTED, true);
                spawn_sym_text(
                    stats,
                    &format!("Tier {tier_rom}{next_hint}"),
                    &fonts,
                    15.5,
                    COBALT,
                    true,
                );
                spawn_sym_text(stats, "·", &fonts, 16.0, MUTED, true);
                spawn_sym_text(stats, &format!("Gold {gold}g"), &fonts, 17.0, BRASS_HI, true);
                spawn_sym_text(stats, "·", &fonts, 16.0, MUTED, true);
                spawn_sym_text(
                    stats,
                    &format!("Lives: {hearts}"),
                    &fonts,
                    16.5,
                    CRIMSON,
                    true,
                );
                spawn_sym_text(stats, "·", &fonts, 16.0, MUTED, true);
                spawn_sym_text(
                    stats,
                    &format!("Board {board_len}/{CORE_BOARD_SLOTS} · Hand {hand_len}/{CORE_HAND_SLOTS}"),
                    &fonts,
                    14.5,
                    MUTED,
                    true,
                );
            });

            // Right controls: Today's Champion slide-down toggle + New Run
            bar.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|right| {
                let toggle_label = if champ_open {
                    format!("▲ Hide Champion: {}", champ.title)
                } else {
                    format!("★ Today's Champion: {}  ▼", champ.title)
                };
                spawn_action_btn(
                    right,
                    &fonts,
                    &toggle_label,
                    CoreButton::ToggleChampionOverlay,
                    if champ_open { BTN_FUSE_BG } else { BTN_PRIMARY_BG },
                    BRASS_HI,
                    BRASS_HI,
                    15.0,
                );
                spawn_action_btn(
                    right,
                    &fonts,
                    "New Run (R)",
                    CoreButton::NewRun,
                    PANEL_BG,
                    BRASS_DIM,
                    PARCHMENT,
                    14.5,
                );
            });
        });

        // Toast line below HUD
        if let Some(msg) = toast {
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(28.0),
                top: Val::Px(64.0),
                ..default()
            })
            .with_children(|t| {
                spawn_sym_text(t, &msg, &fonts, 14.5, BRASS, true);
            });
        }

        // -------------------------------------------------------------------
        // 2. Prep Mode Controls, Slot Labels, Tucked ◈ Auras & Context Bar
        // -------------------------------------------------------------------
        if stage == CoreStage::Prep {
            // Shop Row header & per-slot Buy / Freeze badges
            let shop_len = shop_frozen.len();
            for (i, frozen_opt) in shop_frozen.iter().enumerate() {
                let Some(&is_frozen) = frozen_opt.as_ref() else {
                    continue;
                };
                let (sx, _) = row_slot_layout(shop_len, i);
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(sx - 78.0),
                    top: Val::Px(TOP_ROW_Y + 142.0),
                    width: Val::Px(156.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    spawn_action_btn(
                        row,
                        &fonts,
                        &format!("Buy {CORE_BUY_COST}g"),
                        CoreButton::BuyShop(i),
                        BTN_PRIMARY_BG,
                        BRASS,
                        BRASS_HI,
                        13.0,
                    );
                    spawn_action_btn(
                        row,
                        &fonts,
                        if is_frozen { "❄" } else { "Freeze" },
                        CoreButton::ToggleFreezeSlot(i),
                        if is_frozen {
                            Color::srgba(0.14, 0.28, 0.44, 0.96)
                        } else {
                            BTN_BG
                        },
                        if is_frozen { COBALT } else { BRASS_DIM },
                        if is_frozen { COBALT } else { MUTED },
                        12.5,
                    );
                });
            }

            // Right-flank Shop & Fight controls
            root.spawn(Node {
                position_type: PositionType::Absolute,
                right: Val::Px(28.0),
                top: Val::Px(204.0),
                width: Val::Px(198.0),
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
                    15.5,
                );
                spawn_action_btn(
                    col,
                    &fonts,
                    "Freeze All (0g)",
                    CoreButton::FreezeAll,
                    BTN_BG,
                    COBALT,
                    COBALT,
                    14.5,
                );
                let fight_label = if round >= CORE_MAX_ROUNDS {
                    "★ FIGHT CHAMPION!"
                } else {
                    "★ FIGHT! (Space)"
                };
                spawn_action_btn(
                    col,
                    &fonts,
                    fight_label,
                    CoreButton::Fight,
                    BTN_FUSE_BG,
                    BRASS_HI,
                    BRASS_HI,
                    17.5,
                );
            });

            // 5 Prep Slot badges (`Slot 1 · CLASH` → `Slot 5`)
            for (i, &lx) in PREP_XS.iter().enumerate() {
                let lbl = if i == 0 {
                    "Slot 1 · ★ CLASH".to_string()
                } else {
                    format!("Slot {}", i + 1)
                };
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(lx - 78.0),
                    top: Val::Px(YOU_ROW_Y - 166.0),
                    width: Val::Px(156.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|h| {
                    spawn_sym_text(
                        h,
                        &lbl,
                        &fonts,
                        13.5,
                        if i == 0 { BRASS_HI } else { MUTED },
                        true,
                    );
                });
            }

            // Tucked ◈ Unit Auras + Fusion Crest / Clickable Evolution button under each Prep unit
            for (i, auras) in board_auras.iter().enumerate() {
                let lx = PREP_XS[i.min(4)];
                spawn_tucked_auras(root, &fonts, auras, lx, YOU_ROW_Y + 142.0);
                let (_, ref crest) = board_crests[i];
                match crest {
                    FusionCrest::Ready { fusion_id } => {
                        root.spawn(Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lx - 96.0),
                            top: Val::Px(YOU_ROW_Y + 172.0),
                            width: Val::Px(192.0),
                            justify_content: JustifyContent::Center,
                            ..default()
                        })
                        .with_children(|wrap| {
                            spawn_action_btn(
                                wrap,
                                &fonts,
                                &format!("★ Evolve {}", fusion_id.replace('_', " ").to_uppercase()),
                                CoreButton::EvolveFusion(i),
                                BTN_FUSE_BG,
                                BRASS_HI,
                                BRASS_HI,
                                13.0,
                            );
                        });
                    }
                    FusionCrest::Dormant { fusion_id } => {
                        root.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(lx - 96.0),
                                top: Val::Px(YOU_ROW_Y + 174.0),
                                width: Val::Px(192.0),
                                justify_content: JustifyContent::Center,
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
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
                                &format!("◇ {} · Fight 1 Battle", fusion_id.replace('_', " ")),
                                &fonts,
                                12.0,
                                MUTED,
                                true,
                            );
                        });
                    }
                    FusionCrest::None => {}
                }
            }

            // Left-flank ✦ Team Auras
            spawn_team_flank(root, &fonts, &prep_team_auras, YOU_ROW_Y - 40.0, "");

            // Contextual action bar for Selected Board or Hand unit
            if let Some(sel) = selected {
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(520.0),
                        top: Val::Px(796.0),
                        width: Val::Px(880.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(10.0),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                        ..default()
                    },
                ))
                .with_children(|bar| match sel {
                    Selection::Board(idx) if idx < board_len => {
                        let (is_grafted, ref crest) = board_crests[idx];
                        if idx > 0 {
                            spawn_action_btn(
                                bar,
                                &fonts,
                                "◀ Left",
                                CoreButton::MoveBoardLeft(idx),
                                BTN_BG,
                                BRASS_DIM,
                                PARCHMENT,
                                13.5,
                            );
                        }
                        if idx + 1 < board_len {
                            spawn_action_btn(
                                bar,
                                &fonts,
                                "Right ▶",
                                CoreButton::MoveBoardRight(idx),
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
                                "Ungraft (0g)",
                                CoreButton::UngraftBoard(idx),
                                BTN_PRIMARY_BG,
                                EMERALD,
                                EMERALD,
                                14.0,
                            );
                            if let FusionCrest::Ready { fusion_id } = crest {
                                spawn_action_btn(
                                    bar,
                                    &fonts,
                                    &format!("★ Evolve {}", fusion_id.to_uppercase()),
                                    CoreButton::EvolveFusion(idx),
                                    BTN_FUSE_BG,
                                    BRASS_HI,
                                    BRASS_HI,
                                    14.0,
                                );
                            }
                        } else {
                            spawn_action_btn(
                                bar,
                                &fonts,
                                "Return to Hand",
                                CoreButton::ReturnBoardToHand(idx),
                                BTN_BG,
                                BRASS_DIM,
                                PARCHMENT,
                                13.5,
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
                            &format!("Sell (+{sell_val}g)"),
                            CoreButton::SellBoard(idx),
                            BTN_BG,
                            CRIMSON,
                            CRIMSON,
                            13.5,
                        );
                    }
                    Selection::Hand(idx) if idx < hand_len => {
                        spawn_action_btn(
                            bar,
                            &fonts,
                            &format!("Sell Hand (+{CORE_SELL_VALUE}g)"),
                            CoreButton::SellHand(idx),
                            BTN_BG,
                            CRIMSON,
                            CRIMSON,
                            13.5,
                        );
                    }
                    _ => {}
                });
            }
        }

        // -------------------------------------------------------------------
        // 3. Combat Mode HUD, Tucked ◈ Auras, ✦ Team Flank & Clash Banner
        // -------------------------------------------------------------------
        if stage == CoreStage::Combat
            && let Some(ref pb) = playback
        {
            // Center-right midline clash status banner (clear of vertical Slot-1 clash on the left!)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(560.0),
                    top: Val::Px(DESK_MIDLINE_Y - 22.0),
                    width: Val::Px(1060.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(if pb.is_champion { BRASS_HI } else { BRASS }),
            ))
            .with_children(|b| {
                let tag = if pb.is_champion {
                    format!("★ ROUND 12 CHAMPION: {} · ", pb.opponent_label)
                } else {
                    format!("{} · ", pb.opponent_label)
                };
                spawn_sym_text(
                    b,
                    &format!(
                        "{tag}{}  (You {}/{MAX_COMBAT_SLOTS} · Enemy {}/{MAX_COMBAT_SLOTS})",
                        pb.callout,
                        pb.you.len(),
                        pb.enemy.len()
                    ),
                    &fonts,
                    16.0,
                    BRASS_HI,
                    true,
                );
            });

            // Tucked ◈ Auras under Enemy & You combat cards
            let max_len = pb.you.len().max(pb.enemy.len());
            for (i, snap) in pb.enemy.iter().enumerate() {
                let (x, _) = combat_slot_layout(max_len, i);
                spawn_tucked_auras(root, &fonts, &snap.auras, x, TOP_ROW_Y + 132.0);
            }
            for (i, snap) in pb.you.iter().enumerate() {
                let (x, _) = combat_slot_layout(max_len, i);
                spawn_tucked_auras(root, &fonts, &snap.auras, x, YOU_ROW_Y + 138.0);
            }

            // Left-flank ✦ Team Auras for Enemy & You
            spawn_team_flank(root, &fonts, &combat_enemy_team_auras, TOP_ROW_Y - 30.0, "Enemy ");
            spawn_team_flank(root, &fonts, &combat_you_team_auras, YOU_ROW_Y - 30.0, "You ");

            // Combat action button (Skip / Next Round)
            root.spawn(Node {
                position_type: PositionType::Absolute,
                right: Val::Px(28.0),
                bottom: Val::Px(32.0),
                ..default()
            })
            .with_children(|col| {
                if pb.finished {
                    spawn_action_btn(
                        col,
                        &fonts,
                        "Continue →",
                        CoreButton::ContinueAfterCombat,
                        BTN_FUSE_BG,
                        BRASS_HI,
                        BRASS_HI,
                        17.0,
                    );
                } else {
                    spawn_action_btn(
                        col,
                        &fonts,
                        "Skip Battle",
                        CoreButton::SkipCombat,
                        BTN_BG,
                        BRASS_DIM,
                        PARCHMENT,
                        15.0,
                    );
                }
            });
        }

        // -------------------------------------------------------------------
        // 4. Today's Champion Top Slide-Down Overlay (never replaces Shop!)
        // -------------------------------------------------------------------
        if champ_open {
            root.spawn((
                GlobalZIndex(20),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(140.0),
                    top: Val::Px(66.0),
                    width: Val::Px(1640.0),
                    padding: UiRect::all(Val::Px(20.0)),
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
                // Header row
                drawer
                    .spawn(Node {
                        width: Val::Px(1600.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            row_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|titles| {
                            spawn_sym_text(
                                titles,
                                &format!("★ TODAY'S CHAMPION — {} (Round 12 Final Boss)", champ.title),
                                &fonts,
                                22.0,
                                BRASS_HI,
                                true,
                            );
                            spawn_sym_text(
                                titles,
                                &format!(
                                    "{} · Inspectable from Round 1 — Shop stays live underneath",
                                    champ.tagline
                                ),
                                &fonts,
                                14.5,
                                MUTED,
                                false,
                            );
                        });
                        spawn_action_btn(
                            hdr,
                            &fonts,
                            "Close Overlay (Tab)",
                            CoreButton::ToggleChampionOverlay,
                            BTN_BG,
                            BRASS,
                            PARCHMENT,
                            14.5,
                        );
                    });

                // 5 Champion Cards row
                drawer
                    .spawn(Node {
                        width: Val::Px(1600.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceEvenly,
                        align_items: AlignItems::FlexStart,
                        column_gap: Val::Px(16.0),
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
                                spawn_sym_text(
                                    card_col,
                                    &format!("Slot {}", i + 1),
                                    &fonts,
                                    13.0,
                                    if i == 0 { BRASS_HI } else { MUTED },
                                    true,
                                );
                                card_col.spawn((
                                    ImageNode::new(tex.clone()),
                                    Node {
                                        width: Val::Px(214.0),
                                        height: Val::Px(300.0),
                                        ..default()
                                    },
                                ));
                                let tag = if let Some(ref gn) = spec.graft_name {
                                    format!("{} ◆ {}", spec.name, gn)
                                } else {
                                    spec.name.clone()
                                };
                                spawn_sym_text(card_col, &tag, &fonts, 13.5, PARCHMENT, true);
                            });
                        }
                    });
            });
        }

        // -------------------------------------------------------------------
        // 5. Discover Pick-1-of-3 Modal Overlay (Golden Triple / True Fusion)
        // -------------------------------------------------------------------
        if let Some(ref disc) = pending_discover {
            root.spawn((
                GlobalZIndex(30),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(340.0),
                    top: Val::Px(148.0),
                    width: Val::Px(1240.0),
                    padding: UiRect::all(Val::Px(24.0)),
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
                let title = match &disc.source {
                    DiscoverSource::GoldenTriple { card_id } => format!(
                        "★ GOLDEN TRIPLE ({}) — Discover Tier {} (Pick 1 of 3)",
                        card_id.to_uppercase(),
                        disc.target_tier
                    ),
                    DiscoverSource::TrueFusion { fusion_id } => format!(
                        "★ TRUE FUSION ({}) — Discover Tier {} (Pick 1 of 3)",
                        fusion_id.replace('_', " ").to_uppercase(),
                        disc.target_tier
                    ),
                };
                spawn_sym_text(modal, &title, &fonts, 23.0, BRASS_HI, true);

                modal
                    .spawn(Node {
                        width: Val::Px(1180.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceEvenly,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(24.0),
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
                                    ImageNode::new(tex.clone()),
                                    Node {
                                        width: Val::Px(250.0),
                                        height: Val::Px(350.0),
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
                                    16.0,
                                );
                            });
                        }
                    });
            });
        }

        // -------------------------------------------------------------------
        // 6. Run Over Banner
        // -------------------------------------------------------------------
        if stage == CoreStage::RunOver {
            root.spawn((
                GlobalZIndex(25),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(560.0),
                    top: Val::Px(320.0),
                    width: Val::Px(800.0),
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
                spawn_sym_text(card, heading, &fonts, 26.0, BRASS_HI, true);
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
// Scripted Deterministic Walk (`--core-walk <dir>`)
// ---------------------------------------------------------------------------

#[derive(Resource)]
struct CoreWalkRunner {
    output_dir: PathBuf,
    step: usize,
    wait: u32,
}

impl CoreWalkRunner {
    fn new(output_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&output_dir);
        Self {
            output_dir,
            step: 0,
            wait: 36,
        }
    }
}

fn drive_core_walk(
    mut commands: Commands,
    mut runner: ResMut<CoreWalkRunner>,
    mut session: ResMut<CoreSession>,
    mut exit: MessageWriter<AppExit>,
) {
    if runner.wait > 0 {
        runner.wait -= 1;
        return;
    }

    match runner.step {
        // Step 0: Fresh Round 1 Prep/Shop — buy slot 0 into Hand, deploy to Slot 1, then shoot!
        0 => {
            let _ = session.run.buy(0);
            if !session.run.hand.is_empty() {
                let _ = session.run.deploy_from_hand(0, None);
            }
            session.mark_dirty();
            runner.step = 1;
            runner.wait = 24;
        }
        1 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("prep_shop.png")));
            runner.step = 2;
            runner.wait = 10;
        }
        // Step 2: Open Today's Champion slide-down overlay over live Shop -> shoot!
        2 => {
            session.champion_overlay_open = true;
            session.ui_dirty = true;
            runner.step = 3;
            runner.wait = 22;
        }
        3 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("champion_overlay.png")));
            runner.step = 4;
            runner.wait = 10;
        }
        // Step 4: Close Champion overlay, stage curated resonant pair (Knight + Archer -> Vanguard),
        // graft Archer onto Knight, test Free Ungraft (0g) & re-graft, add Squire & Druid for shop auras!
        4 => {
            session.champion_overlay_open = false;
            session.run.board.clear();
            session.run.hand.clear();
            let mut knight = session.run.alloc_unit("knight", false);
            knight.shop_auras.add(UnitAuraKind::Shield, 2);
            let archer = session.run.alloc_unit("archer", false);
            let squire = session.run.alloc_unit("squire", false);
            let druid = session.run.alloc_unit("druid", false);
            let dw = session.run.alloc_unit("dual_wielder", false);
            let hexer = session.run.alloc_unit("hexer", false);

            session.run.board.push(knight);
            session.run.board.push(squire);
            session.run.board.push(druid);
            session.run.hand.push(archer);
            session.run.hand.push(dw);
            session.run.hand.push(hexer);

            // Graft Archer onto Knight -> Free Ungraft -> Re-graft cleanly!
            session.run.graft_from_hand(0, 0).expect("walk graft");
            session.run.ungraft_board(0).expect("walk free ungraft");
            let archer_idx = session
                .run
                .hand
                .iter()
                .position(|u| u.card_id == "archer")
                .expect("archer returned to hand");
            session
                .run
                .graft_from_hand(archer_idx, 0)
                .expect("walk re-graft");
            session.selected = Some(Selection::Board(0));
            session.set_toast("Grafted Knight ◆ I ◆ Archer (0g) · Ungraft & Re-graft verified!");
            session.mark_dirty();
            runner.step = 5;
            runner.wait = 24;
        }
        5 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("grafted_card.png")));
            runner.step = 6;
            runner.wait = 10;
        }
        // Step 6: Stage full 5-unit board with Beastmaster (5 -> 6+ combat slot expansion!),
        // Captain (✦ ARMOR), Knight×Archer (curated pair charging for True Fusion!), Dual Wielder,
        // and Squire, jump to Round 5, start Queue Clash & step to a 6+ slot Vertical Slot-1 Clash!
        6 => {
            session.run.jump_to_round(5);
            let mut knight_archer = session.run.board.remove(0);
            knight_archer.bonus_pwr += 2;
            knight_archer.bonus_hp += 4;
            session.run.board.clear();
            session.run.hand.clear();

            let captain = session.run.alloc_unit("captain", false);
            let dw = session.run.alloc_unit("dual_wielder", false);
            let bannerman = session.run.alloc_unit("bannerman", false);
            let bm = session.run.alloc_unit("beastmaster", false);

            session.run.board.push(knight_archer);
            session.run.board.push(captain);
            session.run.board.push(dw);
            session.run.board.push(bannerman);
            session.run.board.push(bm);

            session.start_combat();
            // Step combat until You board has expanded to >= 6 combat slots AND a FrontClash lunge is active!
            if let Some(pb) = session.playback.as_mut() {
                let mut saw_six_slots = false;
                for _ in 0..80 {
                    if !pb.step_one_event() {
                        break;
                    }
                    if pb.you.len() >= 6 {
                        saw_six_slots = true;
                    }
                    if saw_six_slots && pb.clash_lunge > 0.0 {
                        break;
                    }
                }
            }
            session.mark_dirty();
            runner.step = 7;
            runner.wait = 24;
        }
        7 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("vertical_clash.png")));
            runner.step = 8;
            runner.wait = 10;
        }
        // Step 8: Finish battle -> Knight×Archer Fusion Crest is NOW LIT! Evolve into True Fusion
        // `Vanguard` (+ trigger Golden Triple + Discover Pick-1-of-3 modal!) -> shoot!
        8 => {
            session.finish_combat();
            assert!(
                matches!(session.run.fusion_crest(0), FusionCrest::Ready { .. }),
                "Knight × Archer must be FusionCrest::Ready after 1 battle together"
            );
            session
                .run
                .evolve_true_fusion(0)
                .expect("walk true fusion evolution");
            session.set_toast("★ True Fusion Vanguard evolved + Discover Pick-1-of-3!");
            session.mark_dirty();
            runner.step = 9;
            runner.wait = 24;
        }
        9 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("fusion_discover.png")));
            runner.step = 10;
            runner.wait = 10;
        }
        // Step 10: Pick Discover reward, also exercise a Golden Triple cleanly, advance to Round 12
        // Today's Visible Champion fight & step into the vertical clash -> shoot!
        10 => {
            session.run.pick_discover(0).expect("walk discover pick");
            // Verify Golden Triple end-to-end inside the walk too
            let d1 = session.run.alloc_unit("dual_wielder", false);
            let d2 = session.run.alloc_unit("dual_wielder", false);
            let d3 = session.run.alloc_unit("dual_wielder", false);
            session.run.hand.clear();
            session.run.hand.push(d1);
            session.run.hand.push(d2);
            session.run.shop[0] = Some(crate::core_run::ShopOffer {
                card_id: d3.card_id.clone(),
                frozen: false,
            });
            session.run.gold = 10;
            session.run.buy(0).expect("buy 3rd Dual Wielder for Golden Triple");
            assert!(
                !session.run.pending_discovers.is_empty(),
                "Golden Triple must queue Tier+1 Discover"
            );
            session
                .run
                .pick_discover(0)
                .expect("pick Golden Triple Discover");

            // Jump to Round 12 Champion fight with evolved Vanguard + strong team!
            session.run.jump_to_round(CORE_MAX_ROUNDS);
            session.start_combat();
            if let Some(pb) = session.playback.as_mut() {
                for _ in 0..40 {
                    if !pb.step_one_event() {
                        break;
                    }
                    if pb.clash_lunge > 0.0 {
                        break;
                    }
                }
            }
            session.mark_dirty();
            runner.step = 11;
            runner.wait = 24;
        }
        11 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("round12_champion.png")));
            runner.step = 12;
            runner.wait = 12;
        }
        _ => {
            exit.write(AppExit::Success);
        }
    }
}
