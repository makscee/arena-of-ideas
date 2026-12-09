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
const FUSION_FLIP_DURATION: f32 = 0.65;
const SELL_ZONE_RECT: (f32, f32, f32, f32) = (1650.0, 910.0, 1894.0, 1050.0);

const BRASS: Color = Color::srgb(0.88, 0.74, 0.44);
const BRASS_HI: Color = Color::srgb(0.98, 0.86, 0.56);
const BRASS_DIM: Color = Color::srgba(0.80, 0.65, 0.37, 0.45);
const PARCHMENT: Color = Color::srgb(0.94, 0.90, 0.82);
const MUTED: Color = Color::srgba(0.86, 0.80, 0.69, 0.68);
const DISABLED_BG: Color = Color::srgba(0.10, 0.085, 0.075, 0.72);
const DISABLED_TEXT: Color = Color::srgba(0.62, 0.57, 0.50, 0.62);
const CRIMSON: Color = Color::srgb(0.88, 0.30, 0.25);
const EMERALD: Color = Color::srgb(0.30, 0.80, 0.50);
const COBALT: Color = Color::srgb(0.34, 0.68, 0.96);
const PANEL_BG: Color = Color::srgba(0.06, 0.048, 0.038, 0.92);
const OVERLAY_BG: Color = Color::srgba(0.05, 0.04, 0.032, 0.96);
const BTN_BG: Color = Color::srgba(0.12, 0.092, 0.066, 0.95);
const BTN_PRIMARY_BG: Color = Color::srgba(0.28, 0.20, 0.09, 0.98);
const BTN_FUSE_BG: Color = Color::srgba(0.36, 0.25, 0.08, 0.99);

/// Returns a properly capitalized display name for any card or curated fusion id
/// (e.g. `"vanguard"` → `"Vanguard"`, `"battle_mage"` → `"Battle Mage"`).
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
        '★' | '☆' | '◆' | '◇' | '◈' | '✦' | '♥' | '↳' | '▲' | '▼' | '◀' | '▶' | '×' | '❄' | '→'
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

/// Exact screen-space half-height (in 1920×1080 design px) of a 3D card mesh at scale `scale`
/// and depth `z`, accounting for camera perspective magnification (`CAM_Z / (CAM_Z - z)`).
fn card_screen_half_h(scale: f32, z: f32) -> f32 {
    let mag = CAM_Z / (CAM_Z - z).max(1.0);
    (CARD_H * PX_PER_UNIT * 0.5) * scale * mag
}

/// Minimum vertical clearance (design px) preserved between the bottom edge of a lunging Enemy
/// Slot-1 card and the top edge of a lunging You Slot-1 card so the `★ CLASH` badge never touches
/// either card's idea box or Name/PWR/HP header.
const CLASH_BADGE_CLEARANCE_PX: f32 = 52.0;

/// Exact 1920×1080 center position, Z elevation, and scale of a combat card (shared by both 3D
/// mesh placement and tucked `◈` Aura chip anchoring so chips stay glued to lunging Slot-1 cards).
fn combat_card_pose(
    pb: &CombatPlaybackState,
    side: CombatSide,
    idx: usize,
) -> (Vec2, f32, f32) {
    let max_len = pb.you.len().max(pb.enemy.len());
    let (x, sc) = combat_slot_layout(max_len, idx);
    let clash_half_h = card_screen_half_h(sc, CLASH_Z);
    let sym_lunge = (((YOU_ROW_Y - TOP_ROW_Y) - 2.0 * clash_half_h - CLASH_BADGE_CLEARANCE_PX)
        * 0.5)
        .clamp(14.0, 52.0);
    match side {
        CombatSide::Enemy => {
            let lunge = if idx == 0 && pb.clash_lunge > 0.0 {
                match pb.extra_strike_side {
                    Some(CombatSide::You) => -14.0 * pb.clash_lunge,
                    Some(CombatSide::Enemy) => (sym_lunge + 8.0) * pb.clash_lunge,
                    None => sym_lunge * pb.clash_lunge,
                }
            } else {
                0.0
            };
            let z = if idx == 0 && pb.clash_lunge > 0.0 {
                CLASH_Z
            } else {
                REST_Z
            };
            (Vec2::new(x, TOP_ROW_Y + lunge), z, sc)
        }
        CombatSide::You => {
            let lunge = if idx == 0 && pb.clash_lunge > 0.0 {
                match pb.extra_strike_side {
                    Some(CombatSide::Enemy) => 14.0 * pb.clash_lunge,
                    Some(CombatSide::You) => -(sym_lunge + 8.0) * pb.clash_lunge,
                    None => -sym_lunge * pb.clash_lunge,
                }
            } else {
                0.0
            };
            let z = if idx == 0 && pb.clash_lunge > 0.0 {
                CLASH_Z + 0.08
            } else {
                REST_Z
            };
            (Vec2::new(x, YOU_ROW_Y + lunge), z, sc)
        }
    }
}

/// Computes the vertical Y anchor (design px) for a combat card's tucked `◈` Aura chip row.
/// Player cards always tuck snugly underneath their actual rendered bottom edge (accounting for
/// 3D perspective magnification on lunging Slot-1 cards); Enemy Slot-1 lunging downward tucks above
/// its top edge to stay clear of the clash seam.
fn combat_aura_chip_y(
    side: CombatSide,
    idx: usize,
    card_y: f32,
    card_z: f32,
    scale: f32,
    clash_lunge: f32,
) -> f32 {
    let half_h = card_screen_half_h(scale, card_z);
    if side == CombatSide::Enemy && idx == 0 && clash_lunge > 0.1 {
        (card_y - half_h - 32.0).max(66.0)
    } else {
        card_y + half_h + 7.0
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
enum CombatVisualBeat {
    Projectile {
        source_side: CombatSide,
        source_uid: u64,
        target_side: CombatSide,
        target_uid: u64,
        label: String,
        damage: i32,
    },
    SummonPop {
        side: CombatSide,
        uid: u64,
        name: String,
    },
    BuffPulse {
        side: CombatSide,
        uid: u64,
        text: String,
    },
    AuraPulse {
        side: CombatSide,
        uid: u64,
        aura: UnitAuraKind,
    },
    ClashImpact {
        you_dmg: i32,
        enemy_dmg: i32,
        extra_side: Option<CombatSide>,
        spilled: bool,
    },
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
    hit_flash_uids: Vec<u64>,
    active_beat: Option<CombatVisualBeat>,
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
            hit_flash_uids: Vec::new(),
            active_beat: None,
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
            self.hit_flash_uids.clear();
            self.active_beat = None;
            return false;
        }
        let ev = self.report.events[self.event_idx].clone();
        self.event_idx += 1;
        self.clash_lunge = 0.0;
        self.extra_strike_side = None;
        self.hit_flash_uids.clear();
        self.active_beat = None;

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
                    self.active_beat = Some(CombatVisualBeat::AuraPulse {
                        side,
                        uid: target_uid,
                        aura,
                    });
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
                    self.active_beat = Some(CombatVisualBeat::AuraPulse {
                        side,
                        uid: target_uid,
                        aura,
                    });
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
                    self.active_beat = Some(CombatVisualBeat::BuffPulse {
                        side,
                        uid: target_uid,
                        text: format!("+{pwr_delta}/+{hp_delta}"),
                    });
                }
            }
            CombatEvent::FrontClash {
                turn,
                you_uid,
                enemy_uid,
                you_raw_dmg,
                enemy_raw_dmg,
            } => {
                self.current_turn = turn;
                self.clash_lunge = 1.0;
                self.hit_flash_uids.push(you_uid);
                self.hit_flash_uids.push(enemy_uid);
                self.active_beat = Some(CombatVisualBeat::ClashImpact {
                    you_dmg: you_raw_dmg,
                    enemy_dmg: enemy_raw_dmg,
                    extra_side: None,
                    spilled: false,
                });
                self.callout = format!(
                    "Turn {turn} · Vertical Slot-1 Clash ({you_raw_dmg} vs {enemy_raw_dmg})"
                );
            }
            CombatEvent::ExtraStrike {
                turn,
                side,
                target_uid,
                strike_number,
                raw_dmg,
                spilled,
                ..
            } => {
                self.current_turn = turn;
                self.clash_lunge = 0.88;
                self.extra_strike_side = Some(side);
                self.hit_flash_uids.push(target_uid);
                let (you_dmg, enemy_dmg) = match side {
                    CombatSide::You => (raw_dmg, 0),
                    CombatSide::Enemy => (0, raw_dmg),
                };
                self.active_beat = Some(CombatVisualBeat::ClashImpact {
                    you_dmg,
                    enemy_dmg,
                    extra_side: Some(side),
                    spilled,
                });
                let spill_tag = if spilled { " · SPILL!" } else { "" };
                self.callout =
                    format!("★ Strike #{strike_number} ({raw_dmg} dmg{spill_tag})");
            }
            CombatEvent::AbilityShot {
                side: source_side,
                source_uid,
                target_side,
                target_uid,
                label,
                damage,
            } => {
                self.hit_flash_uids.push(target_uid);
                self.callout = format!("{label}: {damage} dmg");
                self.active_beat = Some(CombatVisualBeat::Projectile {
                    source_side,
                    source_uid,
                    target_side,
                    target_uid,
                    label,
                    damage,
                });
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
                    let uname = u.name.clone();
                    self.callout = format!("{uname} took -{amount} dmg");
                    self.hit_flash_uids.push(target_uid);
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
                    self.active_beat = Some(CombatVisualBeat::BuffPulse {
                        side,
                        uid: target_uid,
                        text: format!("+{amount} HP"),
                    });
                }
            }
            CombatEvent::UnitSummoned {
                side,
                slot,
                unit,
                board_len,
            } => {
                let name = unit.name.clone();
                let uid = unit.uid;
                let board = self.board_mut(side);
                let idx = slot.min(board.len());
                board.insert(idx, unit);
                self.callout =
                    format!("Summoned {name} ({board_len}/{MAX_COMBAT_SLOTS} Combat Slots)");
                self.active_beat = Some(CombatVisualBeat::SummonPop { side, uid, name });
            }
            CombatEvent::UnitDied { side, uid, name, .. } => {
                let board = self.board_mut(side);
                if let Some(u) = board.iter_mut().find(|u| u.uid == uid) {
                    u.hp = 0;
                }
                self.hit_flash_uids.push(uid);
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

    fn unit_index(&self, side: CombatSide, uid: u64) -> Option<usize> {
        let board = match side {
            CombatSide::You => &self.you,
            CombatSide::Enemy => &self.enemy,
        };
        board.iter().position(|u| u.uid == uid)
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

/// Tagged on the 5 recessed Prep sockets so they smoothly fade out during Queue Clash combat
/// (avoiding misalignment under 6–7 compacted combat cards) and light up on drag targets.
#[derive(Component)]
struct CorePrepSocket(usize);

/// Stable identity key for persistent 3D card meshes so combat slides, 5→7 compaction,
/// summon pops, and 3D Y-axis True Fusion flips animate smoothly instead of respawning.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum CardEntityKey {
    Shop(usize, String),
    RunUnit(u64),
    CombatUnit(CombatSide, u64),
}

#[derive(Component)]
struct CoreCardMesh {
    key: CardEntityKey,
    zone: CardZone,
    target_pos: Vec2,
    target_z: f32,
    target_scale: f32,
    target_rot_z: f32,
    is_dual: bool,
    is_golden: bool,
    fusion_ready: bool,
    hit_flash: f32,
    dying: bool,
    shadow_ent: Entity,
}

#[derive(Component)]
struct CoreCardShadow;

/// Active 3D Y-axis flip animation when evolving a Ready grafted pair into a bespoke True Fusion.
#[derive(Debug, Clone)]
struct FusionFlipAnim {
    unit_id: u64,
    elapsed: f32,
    duration: f32,
    pre_tex: Handle<Image>,
    post_tex: Handle<Image>,
    swapped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    BoardGraft(usize),
    BoardAlreadyGrafted(usize),
    BoardDeploy,
    SellZone,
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
    selected: Option<Selection>,
    hovered: Option<CardZone>,
    drag: Option<DragState>,
    drag_target: Option<DragTarget>,
    cursor_design: Vec2,
    fusion_flip: Option<FusionFlipAnim>,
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
            champ_slide: 0.0,
            selected: None,
            hovered: None,
            drag: None,
            drag_target: None,
            cursor_design: Vec2::new(DESIGN_W * 0.5, DESIGN_H * 0.5),
            fusion_flip: None,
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

    /// Triggers an irreversible True Fusion evolution at `board_idx` and queues the 3D Y-axis flip!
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
                    self.fusion_flip = Some(FusionFlipAnim {
                        unit_id: new_unit.id,
                        elapsed: 0.0,
                        duration: FUSION_FLIP_DURATION,
                        pre_tex,
                        post_tex,
                        swapped: false,
                    });
                }
                self.set_toast(format!("★ Evolved True Fusion: {fname}!"));
                self.selected = None;
                self.mark_dirty();
            }
            Err(e) => self.set_toast(format!("{e}")),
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

fn fit_core_stage(
    windows: Query<&Window>,
    mut cameras: Query<&mut Projection, With<CoreCamera>>,
    mut ui_scale: ResMut<UiScale>,
    mut hud_root: Query<&mut Node, With<CoreHudRoot>>,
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
    // Center the 1920×1080 UI stage identically to the 3D camera letterbox (e.g. on 16:10 / Retina MacBooks)
    // so every 2D overlay (Buy/Freeze, tucked ◈ Auras, ★ CLASH badge, Slot labels) stays pixel-locked to 3D cards.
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
// Input Handling (Click, Drag-to-Deploy, Drag-to-Graft, Keyboard Shortcuts)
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
            CoreButton::UngraftBoard(idx) => {
                if session.run.hand.len() >= CORE_HAND_SLOTS {
                    session.set_toast("Hand is 8/8 full — free 1 Hand slot to Ungraft (0g)");
                } else {
                    match session.run.ungraft_board(idx) {
                        Ok(_) => {
                            session.set_toast("Ungrafted cleanly (0g) — partner returned to Hand");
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

fn in_sell_zone(pos: Vec2) -> bool {
    pos.x >= SELL_ZONE_RECT.0
        && pos.x <= SELL_ZONE_RECT.2
        && pos.y >= SELL_ZONE_RECT.1
        && pos.y <= SELL_ZONE_RECT.3
}

/// Evaluates the live drop target while dragging a Hand or Board card so the tabletop can render
/// the real-time Drag-to-Graft Preview (`GlobalZIndex(45)`) and Sell Drop Zone highlight.
fn compute_drag_target(session: &CoreSession, from: Selection, cursor: Vec2) -> Option<DragTarget> {
    if in_sell_zone(cursor) {
        return Some(DragTarget::SellZone);
    }
    for i in 0..session.run.board.len() {
        if from == Selection::Board(i) {
            continue;
        }
        let center = Vec2::new(PREP_XS[i.min(4)], YOU_ROW_Y);
        if hit_test_card(cursor, center, LANE_SCALE) {
            let host = &session.run.board[i];
            let src_grafted = match from {
                Selection::Board(s) => session.run.board.get(s).is_some_and(CoreUnit::is_grafted),
                Selection::Hand(h) => session.run.hand.get(h).is_some_and(CoreUnit::is_grafted),
            };
            if host.is_grafted() || src_grafted {
                return Some(DragTarget::BoardAlreadyGrafted(i));
            }
            return Some(DragTarget::BoardGraft(i));
        }
    }
    if matches!(from, Selection::Hand(_)) && (cursor.y - YOU_ROW_Y).abs() < 165.0 {
        return Some(DragTarget::BoardDeploy);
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

    // Smooth Champion slide-down drawer interpolation (instant in `--core-walk`)
    let target_slide = if session.champion_overlay_open { 1.0 } else { 0.0 };
    if walk_runner.is_some() {
        session.champ_slide = target_slide;
    } else if (session.champ_slide - target_slide).abs() > 0.005 {
        let rate = (time.delta_secs() * 14.0).clamp(0.05, 1.0);
        session.champ_slide += (target_slide - session.champ_slide) * rate;
        if (session.champ_slide - target_slide).abs() <= 0.01 {
            session.champ_slide = target_slide;
        }
        session.ui_dirty = true;
    }

    // Skip mouse input overwrites during deterministic `--core-walk`
    if walk_runner.is_some() {
        return;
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
        if session.drag.is_some() || session.drag_target.is_some() {
            session.drag = None;
            session.drag_target = None;
            session.ui_dirty = true;
        }
        return;
    }

    // Mouse Press: start drag, click lit Fusion Crest divider directly, or buy Shop card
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
                // Clicking directly on the lit Fusion Crest divider or footer band of a Ready
                // board card triggers the irreversible 3D Y-axis True Fusion flip!
                let card_center = Vec2::new(PREP_XS[idx.min(4)], YOU_ROW_Y);
                let rel_y = (cursor.y - card_center.y) / (LANE_H * 0.5 * LANE_SCALE);
                let on_crest_band = (0.04..=0.26).contains(&rel_y) || (0.68..=0.92).contains(&rel_y);
                if on_crest_band && matches!(session.run.fusion_crest(idx), FusionCrest::Ready { .. }) {
                    session.trigger_true_fusion(idx, &art, &mut images);
                    return;
                }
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

    // Mouse Hold: promote drag past threshold & update live Drag-to-Graft preview target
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
            let new_target = compute_drag_target(&session, from, cursor);
            if newly_active || new_target != session.drag_target {
                session.drag_target = new_target;
                session.ui_dirty = true;
            }
        }
    }

    // Mouse Release: drop to Deploy, Graft (0g), or Sell
    if mouse.just_released(MouseButton::Left) {
        let was_active = session.drag.as_ref().is_some_and(|d| d.active);
        let drag_opt = session.drag.take();
        let target_opt = session.drag_target.take();
        if was_active {
            session.ui_dirty = true;
        }
        if let Some(drag) = drag_opt
            && drag.active
        {
            match (drag.from, target_opt) {
                (Selection::Hand(h_idx), Some(DragTarget::SellZone)) => {
                    match session.run.sell_hand(h_idx) {
                        Ok(val) => {
                            session.selected = None;
                            session.set_toast(format!("Sold hand unit (+{val}g)"));
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Board(b_idx), Some(DragTarget::SellZone)) => {
                    match session.run.sell_board(b_idx) {
                        Ok(val) => {
                            session.selected = None;
                            session.set_toast(format!("Sold unit (+{val}g)"));
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Hand(h_idx), Some(DragTarget::BoardGraft(host_idx))) => {
                    match session.run.graft_from_hand(h_idx, host_idx) {
                        Ok(crest) => {
                            let msg = match crest {
                                FusionCrest::Dormant { fusion_id } => format!(
                                    "Grafted (0g)! Resonant pair: fight 1 battle to unlock {}",
                                    fusion_display_name(&session.run.catalog, &fusion_id)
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
                (Selection::Hand(h_idx), Some(DragTarget::BoardDeploy)) => {
                    match session.run.deploy_from_hand(h_idx, None) {
                        Ok(b_idx) => {
                            session.selected = Some(Selection::Board(b_idx));
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                (Selection::Board(src_idx), Some(DragTarget::BoardGraft(host_idx)))
                    if src_idx != host_idx =>
                {
                    match session.run.graft_board_to_board(src_idx, host_idx) {
                        Ok((new_host, crest)) => {
                            let msg = match crest {
                                FusionCrest::Dormant { fusion_id } => format!(
                                    "Grafted board unit (0g)! Fight 1 battle to unlock {}",
                                    fusion_display_name(&session.run.catalog, &fusion_id)
                                ),
                                _ => "Grafted board unit (0g)!".into(),
                            };
                            session.selected = Some(Selection::Board(new_host));
                            session.set_toast(msg);
                            session.mark_dirty();
                        }
                        Err(e) => session.set_toast(format!("{e}")),
                    }
                }
                _ => {}
            }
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
    walk_runner: Option<Res<CoreWalkRunner>>,
    mut images: ResMut<Assets<Image>>,
    mut surface_mats: ResMut<Assets<CardSurfaceMaterial>>,
    mut shadow_mats: ResMut<Assets<ShadowMaterial>>,
    mut existing_cards: Query<(Entity, &mut CoreCardMesh, &MeshMaterial3d<CardSurfaceMaterial>)>,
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
        dying: bool,
    }

    let mut desired: Vec<DesiredCard> = Vec::new();
    let instant = walk_runner.is_some();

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
                let pos = Vec2::new(x, TOP_ROW_Y);
                desired.push(DesiredCard {
                    key: CardEntityKey::Shop(i, card_id),
                    zone: CardZone::Shop(i),
                    tex,
                    pos,
                    spawn_pos: if instant { pos } else { Vec2::new(x, TOP_ROW_Y - 120.0) },
                    spawn_scale: sc,
                    z: REST_Z,
                    scale: sc,
                    rot_z: 0.0,
                    is_dual: false,
                    is_golden: false,
                    fusion_ready: false,
                    hit_flash: 0.0,
                    dying: false,
                });
            }

            // 2. 5-Slot Prep Lineup (`Slot 1 = Front/Leftmost .. Slot 5 = Back/Rightmost`)
            let board_units = session.run.board.clone();
            for (i, unit) in board_units.iter().enumerate() {
                let crest = session.run.fusion_crest(i);
                let fusion_ready = matches!(crest, FusionCrest::Ready { .. });
                let tex = session.face_for_run_unit(unit, &crest, &art, &mut images);
                let pos = Vec2::new(PREP_XS[i.min(4)], YOU_ROW_Y);
                desired.push(DesiredCard {
                    key: CardEntityKey::RunUnit(unit.id),
                    zone: CardZone::Board(i),
                    tex,
                    pos,
                    spawn_pos: pos,
                    spawn_scale: LANE_SCALE,
                    z: REST_Z,
                    scale: LANE_SCALE,
                    rot_z: 0.0,
                    is_dual: unit.is_grafted() || unit.is_true_fusion,
                    is_golden: unit.golden,
                    fusion_ready,
                    hit_flash: 0.0,
                    dying: false,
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
                    spawn_pos: if instant { pos } else { pos + Vec2::new(0.0, 90.0) },
                    spawn_scale: sc,
                    z: REST_Z + 0.04 * i as f32,
                    scale: sc,
                    rot_z: rot,
                    is_dual: unit.is_grafted() || unit.is_true_fusion,
                    is_golden: unit.golden,
                    fusion_ready: false,
                    hit_flash: 0.0,
                    dying: false,
                });
            }
        }
        CoreStage::Combat => {
            if let Some(pb) = session.playback.clone() {
                for (i, snap) in pb.enemy.iter().enumerate() {
                    let tex = session.face_for_snapshot(snap, &art, &mut images);
                    let (pos, z, sc) = combat_card_pose(&pb, CombatSide::Enemy, i);
                    let is_summon_pop = matches!(
                        pb.active_beat,
                        Some(CombatVisualBeat::SummonPop { side: CombatSide::Enemy, uid, .. }) if uid == snap.uid
                    );
                    let hit = if pb.hit_flash_uids.contains(&snap.uid) { 0.55 } else { 0.0 };
                    desired.push(DesiredCard {
                        key: CardEntityKey::CombatUnit(CombatSide::Enemy, snap.uid),
                        zone: CardZone::CombatEnemy(i),
                        tex,
                        pos,
                        spawn_pos: if instant || is_summon_pop {
                            pos
                        } else {
                            Vec2::new(pos.x, TOP_ROW_Y - 140.0)
                        },
                        spawn_scale: if !instant && is_summon_pop { 0.25 } else { sc },
                        z,
                        scale: sc,
                        rot_z: 0.0,
                        is_dual: snap.secondary.is_some(),
                        is_golden: snap.golden,
                        fusion_ready: false,
                        hit_flash: hit,
                        dying: snap.hp <= 0,
                    });
                }

                for (i, snap) in pb.you.iter().enumerate() {
                    let tex = session.face_for_snapshot(snap, &art, &mut images);
                    let (pos, z, sc) = combat_card_pose(&pb, CombatSide::You, i);
                    let is_summon_pop = matches!(
                        pb.active_beat,
                        Some(CombatVisualBeat::SummonPop { side: CombatSide::You, uid, .. }) if uid == snap.uid
                    );
                    let hit = if pb.hit_flash_uids.contains(&snap.uid) { 0.55 } else { 0.0 };
                    desired.push(DesiredCard {
                        key: CardEntityKey::CombatUnit(CombatSide::You, snap.uid),
                        zone: CardZone::CombatYou(i),
                        tex,
                        pos,
                        spawn_pos: pos,
                        spawn_scale: if !instant && is_summon_pop { 0.25 } else { sc },
                        z,
                        scale: sc,
                        rot_z: 0.0,
                        is_dual: snap.secondary.is_some(),
                        is_golden: snap.golden,
                        fusion_ready: false,
                        hit_flash: hit,
                        dying: snap.hp <= 0,
                    });
                }
            }
        }
    }

    // Diff persistent entities by CardEntityKey so BoardSlide, 5->7 compaction, summon pops,
    // and 3D Y-axis True Fusion flips animate smoothly instead of snapping!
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
            card.dying = d.dying;
            if d.hit_flash > card.hit_flash {
                card.hit_flash = d.hit_flash;
            }
            // Don't prematurely overwrite texture during the first half of a 3D Y-axis flip!
            let flip_holding = session.fusion_flip.as_ref().is_some_and(|f| {
                !f.swapped && matches!(d.key, CardEntityKey::RunUnit(uid) if uid == f.unit_id)
            });
            if !flip_holding && let Some(mat) = surface_mats.get_mut(&mat_handle.0) {
                mat.face_texture = d.tex;
                mat.state.w = if d.is_dual { 1.0 } else { 0.0 };
                mat.fx.y = if d.is_golden { 1.0 } else { 0.0 };
            }
            continue;
        }

        // Spawn new persistent 3D card mesh + crisp walnut drop shadow
        let shadow_pos = to_world_at(d.spawn_pos + Vec2::new(8.0, 12.0), SHADOW_Z);
        let shadow_ent = commands
            .spawn((
                Mesh3d(card_meshes.shadow.clone()),
                MeshMaterial3d(shadow_mats.add(ShadowMaterial {
                    params: Vec4::new(0.10, 0.56, 0.0, 0.0),
                })),
                Transform::from_xyz(shadow_pos.x, shadow_pos.y, SHADOW_Z)
                    .with_scale(Vec3::splat(d.spawn_scale))
                    .with_rotation(Quat::from_rotation_z(d.rot_z)),
                CoreCardShadow,
            ))
            .id();

        // Hold pre-fusion texture until midpoint (90°) of a 3D Y-axis True Fusion flip!
        let initial_tex = session
            .fusion_flip
            .as_ref()
            .filter(|f| !f.swapped && matches!(d.key, CardEntityKey::RunUnit(uid) if uid == f.unit_id))
            .map(|f| f.pre_tex.clone())
            .unwrap_or(d.tex);

        let mat = surface_mats.add(CardSurfaceMaterial {
            state: Vec4::new(0.0, 0.0, 0.0, if d.is_dual { 1.0 } else { 0.0 }),
            fx: Vec4::new(
                d.hit_flash,
                if d.is_golden { 1.0 } else { 0.0 },
                if d.fusion_ready { 0.65 } else { 0.0 },
                0.0,
            ),
            face_texture: initial_tex,
        });
        let cw = to_world_at(d.spawn_pos, d.z);
        commands.spawn((
            Mesh3d(card_meshes.card.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(cw.x, cw.y, d.z)
                .with_scale(Vec3::splat(d.spawn_scale))
                .with_rotation(Quat::from_rotation_z(d.rot_z)),
            CoreCardMesh {
                key: d.key,
                zone: d.zone,
                target_pos: d.pos,
                target_z: d.z,
                target_scale: d.scale,
                target_rot_z: d.rot_z,
                is_dual: d.is_dual,
                is_golden: d.is_golden,
                fusion_ready: d.fusion_ready,
                hit_flash: d.hit_flash,
                dying: d.dying,
                shadow_ent,
            },
        ));
    }

    // Despawn removed cards & their shadows
    for (ent, card, _) in &existing_cards {
        if !kept_keys.contains(&card.key) {
            commands.entity(card.shadow_ent).despawn();
            commands.entity(ent).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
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
        Without<CoreCardShadow>,
    >,
    mut shadows: Query<
        (&mut Transform, &MeshMaterial3d<ShadowMaterial>),
        With<CoreCardShadow>,
    >,
    sockets: Query<(&CorePrepSocket, &MeshMaterial3d<SocketMaterial>)>,
) {
    let dt = time.delta_secs();
    let elapsed = time.elapsed_secs();
    let instant = walk_runner.is_some();

    // 1. Update 5 Prep sockets: hide/fade cleanly during Queue Clash combat so 6-7 compacted
    // combat cards never misalign over static 5-slot prep frames; highlight valid/resonant graft targets!
    let dragged_card_id: Option<String> = session
        .drag
        .as_ref()
        .filter(|d| d.active)
        .and_then(|d| match d.from {
            Selection::Hand(i) => session.run.hand.get(i).map(|u| u.card_id.clone()),
            Selection::Board(i) => session.run.board.get(i).map(|u| u.card_id.clone()),
        });
    let target_fade = if session.stage == CoreStage::Combat { 1.0 } else { 0.0 };
    for (sock, mat_handle) in &sockets {
        if let Some(mat) = socket_mats.get_mut(&mat_handle.0) {
            if instant {
                mat.params.w = target_fade;
            } else {
                let rate = (dt * 14.0).clamp(0.08, 1.0);
                mat.params.w += (target_fade - mat.params.w) * rate;
            }
            let target_hl = if session.stage != CoreStage::Prep {
                0.0
            } else if session.drag_target == Some(DragTarget::BoardGraft(sock.0)) {
                1.0
            } else if let Some(ref d_cid) = dragged_card_id {
                // Softly highlight curated resonant partner slots on the board while dragging!
                if let Some(host) = session.run.board.get(sock.0)
                    && !host.is_grafted()
                    && session
                        .run
                        .catalog
                        .fusion_for_pair(&host.card_id, d_cid)
                        .is_some()
                {
                    0.72 + 0.18 * (elapsed * 6.0).sin()
                } else if sock.0 == 0 {
                    0.35
                } else {
                    0.0
                }
            } else if sock.0 == 0 {
                0.45
            } else {
                0.0
            };
            mat.params.z += (target_hl - mat.params.z) * 0.25;
        }
    }

    // 2. Advance clickable 3D Y-axis True Fusion flip animation (held at exact pose during `--core-walk`
    // capture frames so mid-flip 3D perspective & foil glow can be verified deterministically!)
    let mut flip_done = false;
    if !instant
        && let Some(flip) = session.fusion_flip.as_mut()
    {
        flip.elapsed += dt;
        if flip.elapsed >= flip.duration {
            flip_done = true;
        }
    }
    let active_flip = session.fusion_flip.clone();

    // 3. Animate 3D card meshes, Golden foil sheen, Lit Fusion Crest glow & drop shadows
    let lerp_k = if instant { 0.55 } else { 0.34 };
    for (mut card, mut tf, mat_handle) in &mut cards {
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
        let is_graft_target = matches!(
            (card.zone, session.drag_target),
            (CardZone::Board(i), Some(DragTarget::BoardGraft(t))) if i == t
        );

        let (mut pos, mut z, mut sc, mut rot_z) = if is_dragged {
            (session.cursor_design, DRAG_Z, LANE_SCALE * 1.05, 0.0)
        } else if is_graft_target {
            (
                card.target_pos + Vec2::new(0.0, -8.0),
                HOVER_Z * 0.55,
                card.target_scale * 1.07,
                0.0,
            )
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
            (
                card.target_pos,
                card.target_z,
                card.target_scale,
                card.target_rot_z,
            )
        };

        // Dying combat unit shatter tilt & shrink before BoardSlide clears it
        if card.dying {
            sc *= 0.86;
            rot_z += 0.14;
            pos.y += 10.0;
        }

        // 3D Y-axis flip rotation (`0° → +90°` pre-fusion, texture swap at edge-on `t = 0.5`,
        // then `-90° → 0°` bespoke True Fusion) so the card front face stays camera-facing and
        // never disappears behind backface culling!
        let mut rot_y = 0.0f32;
        let mut flip_glow = 0.0f32;
        if let Some(ref flip) = active_flip
            && matches!(card.key, CardEntityKey::RunUnit(uid) if uid == flip.unit_id)
        {
            let t = (flip.elapsed / flip.duration).clamp(0.0, 1.0);
            let half_pi = std::f32::consts::FRAC_PI_2;
            rot_y = if t < 0.5 {
                let u = t * 2.0;
                let s = u * u * (3.0 - 2.0 * u);
                s * half_pi
            } else {
                let u = (t - 0.5) * 2.0;
                let s = u * u * (3.0 - 2.0 * u);
                -(1.0 - s) * half_pi
            };
            let arc = (t * std::f32::consts::PI).sin();
            z += arc * 1.65;
            sc *= 1.0 + arc * 0.16;
            flip_glow = arc;
            if t >= 0.5
                && let Some(f_mut) = session.fusion_flip.as_mut()
                && !f_mut.swapped
            {
                f_mut.swapped = true;
                if let Some(mat) = surface_mats.get_mut(&mat_handle.0) {
                    mat.face_texture = flip.post_tex.clone();
                }
            }
        }

        let world = to_world_at(pos, z).extend(z);
        tf.translation = tf.translation.lerp(world, lerp_k);
        tf.scale = tf.scale.lerp(Vec3::splat(sc), lerp_k);
        let desired_rot = Quat::from_rotation_y(rot_y) * Quat::from_rotation_z(rot_z);
        if rot_y.abs() > 1e-3 {
            tf.rotation = desired_rot;
        } else {
            tf.rotation = tf.rotation.slerp(desired_rot, lerp_k);
        }

        // Update shader uniforms: tilt sheen, Golden foil shimmer phase, Lit Fusion Crest glow, hit-flash
        if !instant && card.hit_flash > 0.0 {
            card.hit_flash = (card.hit_flash - dt * 2.4).max(0.0);
        }
        if let Some(mat) = surface_mats.get_mut(&mat_handle.0) {
            let tilt_x = if is_dragged {
                ((session.cursor_design.x - card.target_pos.x) / 260.0).clamp(-0.85, 0.85)
            } else if is_hovered {
                ((session.cursor_design.x - pos.x) / 140.0).clamp(-0.65, 0.65)
            } else {
                0.0
            };
            let tilt_y = if is_hovered {
                ((session.cursor_design.y - pos.y) / 180.0).clamp(-0.55, 0.55)
            } else {
                0.0
            };
            mat.state.x = tilt_x;
            mat.state.y = tilt_y;
            mat.state.z = if is_hovered || is_dragged { 1.0 } else { 0.0 };
            mat.fx.x = if card.dying { 0.65 } else { card.hit_flash };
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

        // Dynamic lifted drop shadow matching card elevation & rotation
        if let Ok((mut stf, smat_handle)) = shadows.get_mut(card.shadow_ent) {
            let lift = (z - REST_Z).max(0.0);
            let offset = Vec2::new(8.0 + lift * 9.0, 12.0 + lift * 12.0);
            let sw = to_world_at(pos + offset, SHADOW_Z).extend(SHADOW_Z);
            stf.translation = stf.translation.lerp(sw, lerp_k);
            stf.scale = stf.scale.lerp(Vec3::splat(sc * (1.0 + lift * 0.04)), lerp_k);
            stf.rotation = stf.rotation.slerp(Quat::from_rotation_z(rot_z), lerp_k);
            if let Some(smat) = shadow_mats.get_mut(&smat_handle.0) {
                smat.params.x = (0.09 + lift * 0.045).clamp(0.08, 0.22);
                smat.params.y = (0.58 - lift * 0.08).clamp(0.32, 0.62);
            }
        }
    }

    if flip_done {
        session.fusion_flip = None;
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
    top_y: f32,
    row_width: f32,
    highlight: Option<UnitAuraKind>,
) {
    let entries = auras.entries();
    if entries.is_empty() {
        return;
    }
    let compact = row_width < 185.0;
    let font_sz = if compact { 11.0 } else { 12.5 };
    let pad_x = if compact { 5.0 } else { 8.0 };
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
                Color::srgba(0.24, 0.19, 0.10, 0.98)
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
    let selected = session.selected;
    let drag_active = session.drag.as_ref().filter(|d| d.active).cloned();
    let drag_target = session.drag_target;
    let toast = session.toast.as_ref().map(|(s, _)| s.clone());

    // Precompute Live Drag-to-Graft preview info before borrowing `root` closure
    struct GraftPreviewData {
        host_slot: usize,
        host_name: String,
        host_color: CardColor,
        graft_name: String,
        graft_color: CardColor,
        sum_pwr: i32,
        sum_hp: i32,
        resonant_fusion: Option<String>,
        already_grafted: bool,
    }
    let graft_preview: Option<GraftPreviewData> = if stage == CoreStage::Prep
        && let Some(ref drag) = drag_active
    {
        let src_unit = match drag.from {
            Selection::Hand(i) => session.run.hand.get(i),
            Selection::Board(i) => session.run.board.get(i),
        };
        match (src_unit, drag_target) {
            (Some(src), Some(DragTarget::BoardGraft(host_idx)))
                if host_idx < session.run.board.len() =>
            {
                let host = &session.run.board[host_idx];
                let hdef = session.run.catalog.card(&host.card_id);
                let gdef = session.run.catalog.card(&src.card_id);
                if let (Some(hd), Some(gd)) = (hdef, gdef) {
                    let (hpwr, hhp) = host.own_stats(&session.run.catalog);
                    let (gpwr, ghp) = src.own_stats(&session.run.catalog);
                    let resonant_fusion = session
                        .run
                        .catalog
                        .fusion_for_pair(&host.card_id, &src.card_id)
                        .map(|f| f.name.clone());
                    Some(GraftPreviewData {
                        host_slot: host_idx,
                        host_name: hd.name.clone(),
                        host_color: hd.primary,
                        graft_name: gd.name.clone(),
                        graft_color: gd.primary,
                        sum_pwr: hpwr + gpwr,
                        sum_hp: hhp + ghp,
                        resonant_fusion,
                        already_grafted: false,
                    })
                } else {
                    None
                }
            }
            (Some(src), Some(DragTarget::BoardAlreadyGrafted(host_idx)))
                if host_idx < session.run.board.len() =>
            {
                let host = &session.run.board[host_idx];
                let hdef = session.run.catalog.card(&host.card_id);
                let gdef = session.run.catalog.card(&src.card_id);
                if let (Some(hd), Some(gd)) = (hdef, gdef) {
                    let (hpwr, hhp) = host.total_stats(&session.run.catalog);
                    Some(GraftPreviewData {
                        host_slot: host_idx,
                        host_name: hd.name.clone(),
                        host_color: hd.primary,
                        graft_name: gd.name.clone(),
                        graft_color: gd.primary,
                        sum_pwr: hpwr,
                        sum_hp: hhp,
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

    let board_crest_names: Vec<(bool, FusionCrest, Option<String>, i32)> = (0..board_len)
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
            (session.run.board[i].is_grafted(), crest, label, hold_bonus)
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

        // Toast line below HUD (hidden while Champion slide-down drawer covers the top band)
        if !champ_visible
            && let Some(msg) = toast
        {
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
                spawn_tucked_auras(root, &fonts, auras, lx, YOU_ROW_Y + 143.0, 208.0, None);
                let (_, ref crest, ref fname_opt, hold_bonus) = board_crest_names[i];
                let fname = fname_opt.as_deref().unwrap_or("Fusion");
                let hold_suffix = if hold_bonus > 0 {
                    format!(" (+{hold_bonus}/+{hold_bonus})")
                } else {
                    String::new()
                };
                let crest_top = if auras.has_any() {
                    YOU_ROW_Y + 178.0
                } else {
                    YOU_ROW_Y + 146.0
                };
                match crest {
                    FusionCrest::Ready { .. } => {
                        root.spawn((
                            GlobalZIndex(8),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(lx - 116.0),
                                top: Val::Px(crest_top),
                                width: Val::Px(232.0),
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
                                13.0,
                            );
                        });
                    }
                    FusionCrest::Dormant { .. } => {
                        root.spawn((
                            GlobalZIndex(7),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(lx - 104.0),
                                top: Val::Px(crest_top),
                                width: Val::Px(208.0),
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
                                &format!("◇ {fname} · Fight 1 Battle"),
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
                    GlobalZIndex(10),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(480.0),
                        top: Val::Px(796.0),
                        width: Val::Px(960.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(10.0),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                        ..default()
                    },
                ))
                .with_children(|bar| match sel {
                    Selection::Board(idx) if idx < board_len => {
                        let (is_grafted, ref crest, ref fname_opt, hold_bonus) = board_crest_names[idx];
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
                            if hand_len >= CORE_HAND_SLOTS {
                                // Clear disabled cue when Hand is 8/8 full!
                                bar.spawn((
                                    Node {
                                        padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                                        border: UiRect::all(Val::Px(1.5)),
                                        border_radius: BorderRadius::all(Val::Px(6.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(DISABLED_BG),
                                    BorderColor::all(DISABLED_TEXT),
                                ))
                                .with_children(|b| {
                                    spawn_sym_text(
                                        b,
                                        "Ungraft (0g · Hand 8/8 Full)",
                                        &fonts,
                                        13.5,
                                        DISABLED_TEXT,
                                        true,
                                    );
                                });
                            } else {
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
                            }
                            if matches!(crest, FusionCrest::Ready { .. }) {
                                let fname = fname_opt.as_deref().unwrap_or("Fusion");
                                let hold_suffix = if hold_bonus > 0 {
                                    format!(" (+{hold_bonus}/+{hold_bonus})")
                                } else {
                                    String::new()
                                };
                                spawn_action_btn(
                                    bar,
                                    &fonts,
                                    &format!("★ Evolve {fname}{hold_suffix}"),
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

            // Live Drag-to-Graft Preview Chip (`GlobalZIndex(45)` strictly ABOVE the floating drag ghost!)
            if let Some(ref gp) = graft_preview {
                let anchor_x = PREP_XS[gp.host_slot.min(4)];
                let preview_w = 340.0;
                let left = (anchor_x - preview_w * 0.5).clamp(24.0, DESIGN_W - preview_w - 24.0);
                let top = (YOU_ROW_Y - 230.0).max(74.0);
                let border_col = if gp.already_grafted {
                    CRIMSON
                } else if gp.resonant_fusion.is_some() {
                    BRASS_HI
                } else {
                    color_accent(gp.graft_color)
                };
                root.spawn((
                    GlobalZIndex(45),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(left),
                        top: Val::Px(top),
                        width: Val::Px(preview_w),
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(6.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(9.0)),
                        ..default()
                    },
                    BackgroundColor(OVERLAY_BG),
                    BorderColor::all(border_col),
                ))
                .with_children(|chip| {
                    // Dual-color seam header: `Host A ◆ Graft B`
                    chip.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|hdr| {
                        spawn_sym_text(
                            hdr,
                            &gp.host_name,
                            &fonts,
                            15.0,
                            color_accent(gp.host_color),
                            true,
                        );
                        spawn_sym_text(hdr, "◆", &fonts, 14.0, BRASS_HI, true);
                        spawn_sym_text(
                            hdr,
                            &gp.graft_name,
                            &fonts,
                            15.0,
                            color_accent(gp.graft_color),
                            true,
                        );
                    });

                    if gp.already_grafted {
                        spawn_sym_text(
                            chip,
                            "Already Grafted (max 1 graft per unit)",
                            &fonts,
                            13.0,
                            CRIMSON,
                            true,
                        );
                    } else {
                        // Summed stats row (`A + B`)
                        chip.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            column_gap: Val::Px(12.0),
                            ..default()
                        })
                        .with_children(|stats| {
                            spawn_sym_text(
                                stats,
                                &format!("Summed Stats: {} / {}", gp.sum_pwr, gp.sum_hp),
                                &fonts,
                                14.5,
                                PARCHMENT,
                                true,
                            );
                            spawn_sym_text(stats, "· 0g", &fonts, 13.5, EMERALD, true);
                        });

                        // Curated Resonance or Universal Graft badge
                        if let Some(ref fname) = gp.resonant_fusion {
                            spawn_sym_text(
                                chip,
                                &format!("★ Resonant Pair · Fight 1 Battle → {fname}"),
                                &fonts,
                                13.0,
                                BRASS_HI,
                                true,
                            );
                        } else {
                            spawn_sym_text(
                                chip,
                                "◆ Universal Graft · Both Ideas Active",
                                &fonts,
                                12.5,
                                MUTED,
                                true,
                            );
                        }
                    }
                });
            }

            // Bottom-right Drag-to-Sell Drop Zone (visible whenever dragging a Hand or Board card)
            if let Some(sell_val) = drag_sell_value {
                let hot = drag_target == Some(DragTarget::SellZone);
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
                        row_gap: Val::Px(4.0),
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
                        16.0,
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
                        12.5,
                        MUTED,
                        false,
                    );
                });
            }
        }

        // -------------------------------------------------------------------
        // 3. Combat Mode HUD, Tucked ◈ Auras, Visual Beats, ✦ Team Flank & Clash Banner
        // -------------------------------------------------------------------
        if stage == CoreStage::Combat
            && let Some(ref pb) = playback
        {
            // Center-right midline clash status banner (clear of vertical Slot-1 clash on the left!)
            root.spawn((
                GlobalZIndex(10),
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

            // Tightly anchored Tucked ◈ Auras following exact combat card poses (including Slot-1 lunge!)
            let aura_pulse = match pb.active_beat {
                Some(CombatVisualBeat::AuraPulse { side, uid, aura }) => Some((side, uid, aura)),
                _ => None,
            };
            for (i, snap) in pb.enemy.iter().enumerate() {
                let (pos, z, sc) = combat_card_pose(pb, CombatSide::Enemy, i);
                let chip_y = combat_aura_chip_y(CombatSide::Enemy, i, pos.y, z, sc, pb.clash_lunge);
                let hl = aura_pulse
                    .filter(|&(s, u, _)| s == CombatSide::Enemy && u == snap.uid)
                    .map(|(_, _, a)| a);
                spawn_tucked_auras(
                    root,
                    &fonts,
                    &snap.auras,
                    pos.x,
                    chip_y,
                    (LANE_W * sc + 16.0).min(212.0),
                    hl,
                );
            }
            for (i, snap) in pb.you.iter().enumerate() {
                let (pos, z, sc) = combat_card_pose(pb, CombatSide::You, i);
                let chip_y = combat_aura_chip_y(CombatSide::You, i, pos.y, z, sc, pb.clash_lunge);
                let hl = aura_pulse
                    .filter(|&(s, u, _)| s == CombatSide::You && u == snap.uid)
                    .map(|(_, _, a)| a);
                spawn_tucked_auras(
                    root,
                    &fonts,
                    &snap.auras,
                    pos.x,
                    chip_y,
                    (LANE_W * sc + 16.0).min(212.0),
                    hl,
                );
            }

            // Crisp Start-of-Turn Backline Visual Beats & Vertical Slot-1 Clash Impact Badge
            if let Some(ref beat) = pb.active_beat {
                match beat {
                    CombatVisualBeat::ClashImpact {
                        you_dmg,
                        enemy_dmg,
                        extra_side,
                        spilled,
                    } => {
                        if !pb.you.is_empty() && !pb.enemy.is_empty() {
                            let (epos, ez, esc) = combat_card_pose(pb, CombatSide::Enemy, 0);
                            let (ypos, yz, ysc) = combat_card_pose(pb, CombatSide::You, 0);
                            let enemy_bottom = epos.y + card_screen_half_h(esc, ez);
                            let you_top = ypos.y - card_screen_half_h(ysc, yz);
                            let seam_y = (enemy_bottom + you_top) * 0.5;
                            let badge_txt = match extra_side {
                                Some(CombatSide::You) if *spilled => {
                                    format!("▲ ★ EXTRA STRIKE -{you_dmg} · SPILL!")
                                }
                                Some(CombatSide::You) => format!("▲ ★ EXTRA STRIKE -{you_dmg}"),
                                Some(CombatSide::Enemy) if *spilled => {
                                    format!("▼ ★ EXTRA STRIKE -{enemy_dmg} · SPILL!")
                                }
                                Some(CombatSide::Enemy) => format!("▼ ★ EXTRA STRIKE -{enemy_dmg}"),
                                None => format!("★ CLASH  {you_dmg}  vs  {enemy_dmg}"),
                            };
                            root.spawn((
                                GlobalZIndex(14),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(epos.x - 108.0),
                                    top: Val::Px(seam_y - 15.0),
                                    width: Val::Px(216.0),
                                    padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(Val::Px(2.0)),
                                    border_radius: BorderRadius::all(Val::Px(7.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.24, 0.09, 0.05, 0.96)),
                                BorderColor::all(BRASS_HI),
                            ))
                            .with_children(|b| {
                                spawn_sym_text(b, &badge_txt, &fonts, 13.0, BRASS_HI, true);
                            });
                        }
                    }
                    CombatVisualBeat::Projectile {
                        source_side,
                        source_uid,
                        target_side,
                        target_uid,
                        label,
                        damage,
                    } => {
                        if let (Some(si), Some(ti)) = (
                            pb.unit_index(*source_side, *source_uid),
                            pb.unit_index(*target_side, *target_uid),
                        ) {
                            let (spos, _, _) = combat_card_pose(pb, *source_side, si);
                            let (tpos, _, _) = combat_card_pose(pb, *target_side, ti);
                            // Dotted crimson-gold trajectory beads from backline shooter to target
                            for step in 1..=5 {
                                let frac = step as f32 / 6.0;
                                let p = spos.lerp(tpos, frac);
                                root.spawn((
                                    GlobalZIndex(13),
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(p.x - 5.0),
                                        top: Val::Px(p.y - 5.0),
                                        width: Val::Px(10.0),
                                        height: Val::Px(10.0),
                                        border_radius: BorderRadius::all(Val::Px(5.0)),
                                        ..default()
                                    },
                                    BackgroundColor(if step == 5 { BRASS_HI } else { CRIMSON }),
                                ));
                            }
                            root.spawn((
                                GlobalZIndex(14),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(tpos.x - 86.0),
                                    top: Val::Px(tpos.y - 18.0),
                                    width: Val::Px(172.0),
                                    padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                                    justify_content: JustifyContent::Center,
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.28, 0.08, 0.07, 0.96)),
                                BorderColor::all(CRIMSON),
                            ))
                            .with_children(|b| {
                                spawn_sym_text(
                                    b,
                                    &format!("★ {label} -{damage}"),
                                    &fonts,
                                    13.0,
                                    BRASS_HI,
                                    true,
                                );
                            });
                        }
                    }
                    CombatVisualBeat::SummonPop { side, uid, name } => {
                        if let Some(idx) = pb.unit_index(*side, *uid) {
                            let (pos, _, sc) = combat_card_pose(pb, *side, idx);
                            root.spawn((
                                GlobalZIndex(14),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(pos.x - 80.0),
                                    top: Val::Px(pos.y - LANE_H * 0.5 * sc - 26.0),
                                    width: Val::Px(160.0),
                                    padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                                    justify_content: JustifyContent::Center,
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.08, 0.22, 0.14, 0.96)),
                                BorderColor::all(EMERALD),
                            ))
                            .with_children(|b| {
                                spawn_sym_text(
                                    b,
                                    &format!("✦ Summoned {name}!"),
                                    &fonts,
                                    12.5,
                                    EMERALD,
                                    true,
                                );
                            });
                        }
                    }
                    CombatVisualBeat::BuffPulse { side, uid, text } => {
                        if let Some(idx) = pb.unit_index(*side, *uid) {
                            let (pos, _, sc) = combat_card_pose(pb, *side, idx);
                            root.spawn((
                                GlobalZIndex(14),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(pos.x - 60.0),
                                    top: Val::Px(pos.y - LANE_H * 0.5 * sc - 26.0),
                                    width: Val::Px(120.0),
                                    padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                                    justify_content: JustifyContent::Center,
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.10, 0.24, 0.14, 0.96)),
                                BorderColor::all(EMERALD),
                            ))
                            .with_children(|b| {
                                spawn_sym_text(b, &format!("▲ {text}"), &fonts, 13.5, EMERALD, true);
                            });
                        }
                    }
                    CombatVisualBeat::AuraPulse { .. } => {}
                }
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
        if champ_visible {
            let drawer_top = -460.0 + (66.0 + 460.0) * champ_slide;
            root.spawn((
                GlobalZIndex(20),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(140.0),
                    top: Val::Px(drawer_top),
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
        if let Some(ref title) = discover_title {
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
                spawn_sym_text(modal, title, &fonts, 23.0, BRASS_HI, true);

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
// Scripted Deterministic Walk (`--core-walk <dir>`)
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
        // Steady-state frames exclude one-off PNG readback/bake spikes (> 50ms) so Metal render
        // cadence (~60 FPS / 16.67 ms vsync) is clearly separated from screenshot disk I/O.
        let steady: Vec<f32> = sorted.iter().copied().filter(|&ms| ms <= 50.0).collect();
        let steady_n = steady.len().max(1);
        let steady_avg_ms: f32 = steady.iter().sum::<f32>() / steady_n as f32;
        let steady_fps = if steady_avg_ms > 0.0 {
            1000.0 / steady_avg_ms
        } else {
            0.0
        };
        let p50_ms = sorted
            .get(total_frames / 2)
            .copied()
            .unwrap_or(0.0);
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
        // State 1: Shop / Prep — 5-card Tier III Shop, full 5-slot lineup with tucked ◈ Unit Auras
        // & ✦ ARMOR team flank, full 8-slot fanned Hand, Gold/Round/Lives HUD.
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
            session.set_toast(
                "Round 6 Prep · 5-Card Shop · 5-Slot Lineup · 8/8 Fanned Hand · Tucked ◈ Auras",
            );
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

        // State 2: Today's Champion Slide-Down Overlay visibly hovering over the intact live Shop.
        2 => {
            session.champion_overlay_open = true;
            session.ui_dirty = true;
            runner.step = 3;
            runner.wait = 20;
        }
        3 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("02_champion_overlay.png")));
            runner.step = 4;
            runner.wait = 10;
        }

        // State 3a: Unified Dual-Border Grafted Card (`Knight ◆ I ◆ Archer` with Host portrait,
        // FusionSeam, summed stats, tinted grafted clause, tucked ◈ SHIELD ×2, Dormant ◇ Vanguard crest).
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
            // Run End-of-Shop so Squire gives +3 PWR & Druid gives ◈ Thorns ×1 permanently onto Host!
            session.run.resolve_end_of_shop();
            session.selected = Some(Selection::Board(0));
            session.set_toast(
                "Unified Grafted Card: Knight ◆ I ◆ Archer (0g) · Both Ideas Active · ◇ Vanguard",
            );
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

        // State 4: Explicit `0g` Ungraft — clean split back to Host on board (retaining Squire's
        // permanent +3 PWR shop buff & ◈ Shield ×2) + Graft (`Archer`) returned cleanly to Hand!
        6 => {
            let gold_before = session.run.gold;
            session.run.ungraft_board(0).expect("walk free ungraft");
            assert_eq!(session.run.gold, gold_before, "Ungraft must cost 0g");
            assert!(
                !session.run.board[0].is_grafted(),
                "Host Knight must be cleanly ungrafted on Board"
            );
            assert!(
                session.run.board[0].bonus_pwr >= 3,
                "Permanent Squire shop buff (+3 PWR) must remain on Host Knight after Ungraft"
            );
            assert!(
                session.run.hand.iter().any(|u| u.card_id == "archer"),
                "Graft Archer must return cleanly to Hand"
            );
            session.selected = Some(Selection::Board(0));
            session.set_toast(
                "Ungrafted cleanly (0g) · Host Knight kept +3 PWR & ◈ Shield ×2 · Archer returned to Hand",
            );
            session.mark_dirty();
            runner.step = 7;
            runner.wait = 24;
        }
        7 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("04_ungraft_split.png")));
            runner.step = 8;
            runner.wait = 10;
        }

        // State 5: Golden ★ Triple + Tier+1 Discover Pick-1-of-3 Overlay!
        8 => {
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
            assert!(
                session.run.board[1].golden,
                "3rd copy must merge into radiant 24k Golden ★ Dual Wielder on Board"
            );
            assert!(
                !session.run.pending_discovers.is_empty(),
                "Golden Triple must queue Tier+1 Discover"
            );
            session.set_toast(
                "★ Golden Triple (Dual Wielder: Strikes 3 times) + Free Tier II Discover!",
            );
            session.mark_dirty();
            runner.step = 9;
            runner.wait = 24;
        }
        9 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("05_golden_triple_discover.png"),
                ));
            runner.step = 10;
            runner.wait = 10;
        }

        // State 7a & 7b: Stage full 5-unit board (Knight×Archer charging for Vanguard, Captain,
        // Golden Dual Wielder, Bannerman, Beastmaster) -> Round 5 Queue Clash with 6+ combat slots!
        10 => {
            session.run.pick_discover(0).expect("pick Golden Triple discover");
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
            let bannerman = session.run.alloc_unit("bannerman", false);
            let bm = session.run.alloc_unit("beastmaster", false);

            session.run.board.push(knight);
            session.run.board.push(captain);
            session.run.board.push(dw);
            session.run.board.push(bannerman);
            session.run.board.push(bm);
            session.run.hand.push(archer);
            session
                .run
                .graft_from_hand(0, 0)
                .expect("graft Archer onto Knight before battle");

            session.start_combat();
            // Advance to a Start-of-Turn Backline Beat (Archer projectile or Beastmaster 6-slot Wolf summon)
            if let Some(pb) = session.playback.as_mut() {
                for _ in 0..50 {
                    if !pb.step_one_event() {
                        break;
                    }
                    if matches!(
                        pb.active_beat,
                        Some(CombatVisualBeat::Projectile { .. })
                            | Some(CombatVisualBeat::SummonPop { .. })
                    ) {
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
                .observe(save_to_disk(runner.output_dir.join("06_backline_beats.png")));
            runner.step = 12;
            runner.wait = 10;
        }

        // Advance same fight to 6+ combat slots + active Vertical Slot-1 Clash lunge!
        12 => {
            if let Some(pb) = session.playback.as_mut() {
                let mut saw_six_slots = pb.you.len() >= 6 || pb.enemy.len() >= 6;
                for _ in 0..80 {
                    if !pb.step_one_event() {
                        break;
                    }
                    if pb.you.len() >= 6 || pb.enemy.len() >= 6 {
                        saw_six_slots = true;
                    }
                    if saw_six_slots && pb.clash_lunge > 0.0 {
                        break;
                    }
                }
            }
            session.mark_dirty();
            runner.step = 13;
            runner.wait = 24;
        }
        13 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("07_vertical_clash.png")));
            runner.step = 14;
            runner.wait = 10;
        }

        // State 3b: Finish battle -> Knight×Archer Fusion Crest is NOW LIT (`★ Evolve Vanguard`),
        // Golden ★ Dual Wielder on Board, plus live Drag-to-Graft preview (`Dual Wielder ◆ Beastmaster -> Pack Leader`)!
        14 => {
            session.finish_combat();
            assert!(
                matches!(session.run.fusion_crest(0), FusionCrest::Ready { .. }),
                "Knight × Archer must be FusionCrest::Ready after 1 battle together"
            );
            let hexer = session.run.alloc_unit("hexer", false);
            let dw_hand = session.run.alloc_unit("dual_wielder", false);
            session.run.hand.clear();
            session.run.hand.push(hexer);
            session.run.hand.push(dw_hand);

            let target_pos = Vec2::new(PREP_XS[4], YOU_ROW_Y);
            session.cursor_design = target_pos + Vec2::new(26.0, 24.0);
            session.drag = Some(DragState {
                from: Selection::Hand(1),
                start_px: Vec2::new(HAND_CENTER_X, HAND_BASE_Y),
                active: true,
            });
            session.drag_target = Some(DragTarget::BoardGraft(4));
            session.set_toast(
                "★ Lit Fusion Crest (Vanguard) · Golden ★ Foil · Live Drag-to-Graft Preview!",
            );
            session.mark_dirty();
            runner.step = 15;
            runner.wait = 24;
        }
        15 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("08_drag_graft_preview.png"),
                ));
            runner.step = 16;
            runner.wait = 10;
        }

        // State 6a: Trigger Lit Fusion Crest -> capture mid-flip 3D Y-axis rotation revealing bespoke Vanguard!
        16 => {
            session.drag = None;
            session.drag_target = None;
            session.trigger_true_fusion(0, &art, &mut images);
            // Temporarily hold the Discover modal so Slot 1's 3D Y-axis flip is 100% visible on the table!
            runner.held_discover = session.run.pending_discovers.pop_front();
            if let Some(flip) = session.fusion_flip.as_mut() {
                flip.elapsed = flip.duration * 0.74;
            }
            session.set_toast(
                "★ 3D Y-Axis True Fusion Flip → Bespoke Vanguard (Fresh Graft Slot Open!)",
            );
            session.mark_dirty();
            runner.step = 17;
            runner.wait = 20;
        }
        17 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("09_fusion_flip.png")));
            runner.step = 18;
            runner.wait = 10;
        }

        // State 6b: Complete flip & restore True Fusion Discover Pick-1-of-3 modal!
        18 => {
            session.fusion_flip = None;
            if let Some(disc) = runner.held_discover.take() {
                session.run.pending_discovers.push_front(disc);
            }
            session.set_toast("★ True Fusion Vanguard evolved + Tier II Discover Pick-1-of-3!");
            session.mark_dirty();
            runner.step = 19;
            runner.wait = 20;
        }
        19 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(runner.output_dir.join("10_fusion_discover.png")));
            runner.step = 20;
            runner.wait = 10;
        }

        // State 8a: Pick Discover, scale Round 12 champion-ready board, fight Round 12 Today's Champion!
        20 => {
            session.run.pick_discover(0).expect("walk fusion discover pick");
            session.run.jump_to_round(CORE_MAX_ROUNDS);
            // Realistic late-game Round-12 shop scaling so our evolved Vanguard squad defeats Today's Champion!
            for (i, u) in session.run.board.iter_mut().enumerate() {
                u.bonus_pwr += 68 - (i as i32 * 4);
                u.bonus_hp += 52 - (i as i32 * 3);
            }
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
            runner.step = 21;
            runner.wait = 24;
        }
        21 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("11_round12_champion.png"),
                ));
            runner.step = 22;
            runner.wait = 10;
        }

        // State 8b: Finish Round 12 Champion fight -> Run Resolution Victory Banner!
        22 => {
            if let Some(pb) = session.playback.as_mut() {
                while !pb.finished {
                    pb.step_one_event();
                }
            }
            session.finish_combat();
            assert_eq!(
                session.stage,
                CoreStage::RunOver,
                "Round 12 Champion battle must transition to RunOver resolution"
            );
            session.mark_dirty();
            runner.step = 23;
            runner.wait = 20;
        }
        23 => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(
                    runner.output_dir.join("12_run_resolution.png"),
                ));
            runner.step = 24;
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

    fn dummy_snap(uid: u64, name: &str) -> CombatUnitSnapshot {
        CombatUnitSnapshot {
            uid,
            source_id: uid,
            card_id: "knight".into(),
            name: name.into(),
            graft_card_id: None,
            graft_name: None,
            primary: CardColor::Solar,
            secondary: None,
            golden: false,
            pwr: 4,
            hp: 6,
            max_hp: 6,
            auras: UnitAuras::ZERO,
            is_token: false,
            token_note: None,
        }
    }

    #[test]
    fn fusion_display_name_capitalizes_curated_and_fallback_ids() {
        let cat = CoreCatalog::starter();
        assert_eq!(fusion_display_name(&cat, "vanguard"), "Vanguard");
        assert_eq!(fusion_display_name(&cat, "battle_mage"), "Battle Mage");
        assert_eq!(fusion_display_name(&cat, "pack_leader"), "Pack Leader");
        assert_eq!(fusion_display_name(&cat, "custom_blade_master"), "Custom Blade Master");
    }

    #[test]
    fn vertical_clash_badge_stays_clear_of_both_slot1_cards_at_5_6_and_7_slots() {
        for slot_count in [5usize, 6, 7] {
            let you: Vec<CombatUnitSnapshot> = (0..slot_count)
                .map(|i| dummy_snap(i as u64 + 1, "Vanguard"))
                .collect();
            let enemy: Vec<CombatUnitSnapshot> = (0..slot_count)
                .map(|i| dummy_snap(i as u64 + 100, "Doombringer"))
                .collect();
            let pb = CombatPlaybackState {
                opponent_label: "Test".into(),
                is_champion: true,
                report: CombatReport {
                    outcome: CombatOutcome::Victory,
                    turns: 1,
                    events: Vec::new(),
                    max_slots_reached: [slot_count, slot_count],
                    survivors: [Vec::new(), Vec::new()],
                    next_shop_bonus_gold: [0, 0],
                    permanent_hp_gains: Vec::new(),
                },
                event_idx: 0,
                beat_timer: 0.0,
                current_turn: 1,
                you,
                enemy,
                clash_lunge: 1.0,
                extra_strike_side: None,
                hit_flash_uids: Vec::new(),
                active_beat: None,
                callout: String::new(),
                finished: false,
            };

            let (epos, ez, esc) = combat_card_pose(&pb, CombatSide::Enemy, 0);
            let (ypos, yz, ysc) = combat_card_pose(&pb, CombatSide::You, 0);
            let enemy_bottom = epos.y + card_screen_half_h(esc, ez);
            let you_top = ypos.y - card_screen_half_h(ysc, yz);
            let gap = you_top - enemy_bottom;
            assert!(
                gap >= 44.0,
                "slot_count={slot_count}: vertical gap ({gap:.1}px) between lunging Slot-1 cards must leave room for the 30px ★ CLASH badge without touching either card header/body"
            );
        }
    }

    #[test]
    fn combat_aura_chip_anchoring_avoids_clash_seam_and_tracks_player_lunge() {
        let sc = 0.77;
        let enemy_y = TOP_ROW_Y + 34.0;
        let you_y = YOU_ROW_Y - 34.0;
        let enemy_chip_y = combat_aura_chip_y(CombatSide::Enemy, 0, enemy_y, CLASH_Z, sc, 1.0);
        let you_chip_y = combat_aura_chip_y(CombatSide::You, 0, you_y, CLASH_Z + 0.08, sc, 1.0);

        // Enemy Slot-1 lunging down puts its aura chips ABOVE the card, never on the clash seam
        assert!(
            enemy_chip_y < enemy_y - card_screen_half_h(sc, CLASH_Z),
            "Enemy Slot-1 lunging aura chip ({enemy_chip_y}) must stay above perspective card top"
        );
        // Player Slot-1 lunging up keeps its aura chips tucked directly underneath its rendered bottom edge
        let you_bottom = you_y + card_screen_half_h(sc, CLASH_Z + 0.08);
        assert!(
            (you_chip_y - you_bottom).abs() <= 10.0,
            "Player Slot-1 aura chip ({you_chip_y}) must stay tucked snugly under lunging bottom ({you_bottom})"
        );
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

        // Golden ★ card must visibly differ from base card across the outer bezel rail
        let mut border_diff = 0usize;
        for x in 60..580usize {
            let o = (24 * W + x) * 4;
            if base_px[o..o + 3] != golden_px[o..o + 3] {
                border_diff += 1;
            }
        }
        assert!(
            border_diff > 200,
            "Golden foil bezel must visibly differ from base card border (diff={border_diff})"
        );

        // Lit Fusion Crest must visibly differ from Dormant crest around the Tier divider & footer
        let mut crest_diff = 0usize;
        for y in 460..550usize {
            for x in 265..375usize {
                let o = (y * W + x) * 4;
                if dormant_px[o..o + 3] != lit_px[o..o + 3] {
                    crest_diff += 1;
                }
            }
        }
        assert!(
            crest_diff > 150,
            "Lit Fusion Crest divider halo must visibly differ from Dormant crest (diff={crest_diff})"
        );
    }
}
