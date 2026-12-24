//! Playable Ability Chains unit, shop, inspection, Crown, and side-by-side fusion interface
//! (`makscee/games#154`, `#159`, `#160`).
//!
//! Built directly on Slice 1's `arena_core::chains` interfaces, sharing Arena's approved
//! 2024/2025 dark/gold visual grammar, composed GPU portraits, 2025 `TagWidget` pills, and
//! `DejaVuSans-Bold` Unicode symbol routing across desktop and phone viewports.
#![allow(dead_code)]
use crate::{
    audio::{AudioEngine, Cue},
    field::Lineup,
    lab::{Lab, gallery::VisibleTile},
    online::{
        self, ChainsOnlineCrown, ChainsOnlineLastFight, ChainsOnlineRunSnapshot,
        ChainsOnlineSyncPayload, ChainsOnlineTower, OnlinePlayer,
    },
    playback::{Duel, StrikeTuning},
    run_ui::{
        clear_controls, font_bold, font_merri, font_type, hero_color, paint_dashed_rect,
        paint_orb, tint_color, track_control, visual_index_opt,
    },
    tag::{self, TagSpec},
    unit_visual::{mix_color, tier_color32, tier_roman, tier_text_color, with_alpha},
};
use arena::{
    chains::{
        fusion::{AbilityLink, BodyChoice, ChainFusionChoice, ChainOrder, ChainUnit},
        roster::{AbilityColor, CastingCondition, ChainHero, ConditionTarget, ConditionTrigger, TeamUpgrade},
        shop::{ChainShop, ChainShopAction},
        tower::{ChainBattleRecord, ChainFight, FLOOR_BOSS_MIN},
    },
    tier_one::Slot,
};
use bevy::prelude::{Resource, Vec2};
use bevy_egui::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextFormat, Ui, pos2,
    scroll_area::ScrollBarVisibility, text::LayoutJob, vec2,
};
use std::{collections::HashMap, time::Duration};

// Approved 2024/2025 Arena palette
const BG_ARENA: Color32 = Color32::from_rgb(0x09, 0x09, 0x09);
const BG_PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x15);
const BG_TITLE: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
const BG_ABILITY: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
const BG_DETAIL: Color32 = Color32::from_rgb(0x08, 0x08, 0x08);
const BG_DIALOG: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);

const LINE: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
const LINE_TITLE: Color32 = Color32::from_rgb(0x34, 0x34, 0x34);
const LINE_ABILITY: Color32 = Color32::from_rgb(0x35, 0x35, 0x35);
const LINE_TEAM: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
const LINE_SOLD: Color32 = Color32::from_rgb(0x43, 0x43, 0x43);
const LINE_SLOT: Color32 = Color32::from_rgb(0x58, 0x58, 0x58);
const LINE_DIALOG: Color32 = Color32::from_rgb(0x5A, 0x5A, 0x5A);

const INK: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE2);
const SUB: Color32 = Color32::from_rgb(0xAA, 0xA6, 0xA4);
const MUTED: Color32 = Color32::from_rgb(0x8E, 0x8C, 0x8A);
const GOLD: Color32 = Color32::from_rgb(0xFF, 0xB4, 0x2C);
const GOLD_HEAD: Color32 = Color32::from_rgb(0xF5, 0xAE, 0x32);
const GOLD_FUSE: Color32 = Color32::from_rgb(0xFF, 0xBC, 0x37);
const GOLD_CROWN: Color32 = Color32::from_rgb(0xFF, 0xC0, 0x46);
const GOOD: Color32 = Color32::from_rgb(0x88, 0xD6, 0x4E);
const DANGER: Color32 = Color32::from_rgb(0xFF, 0x69, 0x78);
const AMBER: Color32 = Color32::from_rgb(0xF7, 0xCA, 0x55);
const TARGET_SKY: Color32 = Color32::from_rgb(0x8A, 0xD6, 0xFF);
const NUM_WHITE: Color32 = Color32::from_rgb(0xFF, 0xF4, 0xDA);
const RESERVE_BORDER: Color32 = Color32::from_rgb(0xA7, 0x25, 0x25);
const RESERVE_TEXT: Color32 = Color32::from_rgb(0xFF, 0x88, 0x88);

const ORB_PWR: Color32 = Color32::from_rgb(0xE6, 0xA5, 0x1A);
const ORB_PWR_TEXT: Color32 = Color32::from_rgb(0xFF, 0xCA, 0x3C);
const ORB_HP: Color32 = Color32::from_rgb(0xE2, 0x2C, 0x11);

const BTN_BG: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);
const BTN_BORDER: Color32 = Color32::from_rgb(0x3B, 0x3B, 0x3B);
const BTN_HOVER_BG: Color32 = Color32::from_rgb(0x28, 0x21, 0x13);
const BTN_ICE_BG: Color32 = Color32::from_rgb(0x2E, 0x34, 0x3B);
const BTN_ICE_BORDER: Color32 = Color32::from_rgb(0x6C, 0x8E, 0xB0);
const BTN_FUSE_BG: Color32 = Color32::from_rgb(0x28, 0x21, 0x13);
const BTN_FUSE_BORDER: Color32 = Color32::from_rgb(0x86, 0x61, 0x1E);
const BTN_STACK_BG: Color32 = Color32::from_rgb(0x1B, 0x29, 0x1B);
const BTN_STACK_BORDER: Color32 = Color32::from_rgb(0x4C, 0x7A, 0x38);
const BTN_DANGER_BG: Color32 = Color32::from_rgb(0x2E, 0x18, 0x1A);

pub type ChainsCrownInfo = ChainsOnlineCrown;
pub type ChainsTowerSummary = ChainsOnlineTower;
pub type ChainsLastFightInfo = ChainsOnlineLastFight;
pub type ChainsRunSnapshot = ChainsOnlineRunSnapshot;
pub type ChainsSyncPayload = ChainsOnlineSyncPayload;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FusionModalState {
    left: usize,
    right: usize,
    keep_body: BodyChoice,
    chain_order: ChainOrder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InspectTarget {
    Offer(usize),
    Team(usize),
    Crown(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickMode {
    StackOffer(usize),
    StackTeam(usize),
    FusePartner(usize),
}

#[derive(Clone, Copy)]
struct DragState {
    from: usize,
    hover_to: usize,
    origin: Pos2,
    active: bool,
}

#[derive(Clone, Copy)]
struct HoverState {
    target: InspectTarget,
    since: f64,
}

#[derive(Resource, Default)]
pub struct ChainsSession {
    active: bool,
    player: Option<OnlinePlayer>,
    tower: Option<ChainsTowerSummary>,
    snapshot: Option<ChainsRunSnapshot>,
    replay_battle: Option<ChainBattleRecord>,
    active_battle_id: Option<String>,
    pick_mode: Option<PickMode>,
    inspect: Option<InspectTarget>,
    crown_open: bool,
    boss_confirm_open: bool,
    fusion_modal: Option<FusionModalState>,
    drag: Option<DragState>,
    hover: Option<HoverState>,
    offers_scroll_key: Option<(u32, usize, u8)>,
    offers_scroll_init: u8,
    team_scroll_key: Option<(u32, usize, u8)>,
    team_scroll_init: u8,
    last_shop_content_h: f32,
    last_shop_viewport_h: f32,
    battle_log_open: Option<bool>,
    busy: bool,
    error: Option<String>,
}

fn emit_action(action: &ChainShopAction) {
    online::emit_chains_shop_action(action);
}

fn emit_battle(kind: ChainFight) {
    online::emit_chains_battle(kind);
}

fn emit_settle() {
    online::emit_settle();
}

fn emit_open_replay(battle_id: &str) {
    online::emit_open_replay(battle_id);
}

fn emit_exit_replay() {
    online::emit_exit_replay();
}

fn emit_new_run() {
    online::emit_new_run();
}

fn emit_open_account() {
    online::emit_open_account();
}

fn rgb32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Concise 1-line standalone action for every Ability Chains ability (human-readable, no cross-ability mentions).
pub(crate) fn ability_action_short(ability: AbilityColor, level: u16) -> String {
    match ability {
        AbilityColor::MagicMissile => format!("Deal {level} damage"),
        AbilityColor::Ricochet => format!("{level} bouncing 1-dmg hits"),
        AbilityColor::Plague => format!("{level} dmg/turn · raises 1/4 Skeleton"),
        AbilityColor::Shield => format!("Block up to {level} damage"),
        AbilityColor::Betray => {
            if level <= 1 {
                "Target strikes its neighbors".into()
            } else {
                format!("Target strikes neighbors {level}×")
            }
        }
        AbilityColor::Swap => format!(
            "Push back {level} slot{}",
            if level == 1 { "" } else { "s" }
        ),
        AbilityColor::Feast => format!("Next ally hit steals {level} HP"),
        AbilityColor::Summon => format!("Summon a 1/{level} Treant"),
        AbilityColor::BoneCannon => format!("Sacrifice unit · {level} dmg per HP"),
        AbilityColor::Rebirth => format!("Return once with {level} HP"),
    }
}

/// Concise chain flow note for fused chains & fusion previews (never references other abilities).
pub(crate) fn ability_handoff_short(ability: AbilityColor) -> &'static str {
    match ability {
        AbilityColor::MagicMissile => "On hit → continues on that target",
        AbilityColor::Ricochet => "On each hit → continues on each target",
        AbilityColor::Plague => "When Skeleton strikes → it casts next link",
        AbilityColor::Shield => "When damage is blocked → next link fires",
        AbilityColor::Betray => "On each neighbor hit → continues on them",
        AbilityColor::Swap => "On swap → continues on swapped units",
        AbilityColor::Feast => "When an ally steals HP → it casts next link",
        AbilityColor::Summon => "The summoned Treant carries the next link",
        AbilityColor::BoneCannon => "Continues on each shard hit",
        AbilityColor::Rebirth => "The revived unit carries the next link",
    }
}

/// Human-readable casting condition parts: `(trigger_clause, optional_target_phrase)`.
/// Omits redundant `Self` targets (e.g. `Death + Self` reads simply `"On death"`).
fn condition_human_parts(cond: CastingCondition) -> (&'static str, Option<&'static str>) {
    let trig = match cond.trigger {
        ConditionTrigger::AfterStrike => match cond.target {
            ConditionTarget::SelfUnit => "After surviving a strike",
            ConditionTarget::Opponent => return ("After striking", Some("opponent")),
            _ => "After strike",
        },
        ConditionTrigger::Death => "On death",
        ConditionTrigger::AllyDeath => "When an ally dies",
        ConditionTrigger::EnemyDeath => "When an enemy dies",
        ConditionTrigger::AllySummon => "When an ally is summoned",
        ConditionTrigger::EnemySummon => "When an enemy is summoned",
        ConditionTrigger::DamageReceived => "When damaged",
        ConditionTrigger::DamageDealt => "When dealing damage",
    };
    let target = match cond.target {
        ConditionTarget::SelfUnit => None,
        ConditionTarget::Opponent => Some("opponent"),
        ConditionTarget::Killer => Some("the killer"),
        ConditionTarget::FallenAlly => Some("fallen ally"),
        ConditionTarget::FallenEnemy => Some("fallen enemy"),
        ConditionTarget::FrontAlly => Some("front ally"),
        ConditionTarget::FrontEnemy => Some("front enemy"),
        ConditionTarget::LastAlly => Some("back ally"),
        ConditionTarget::LastEnemy => Some("back enemy"),
        ConditionTarget::RandomEnemy => Some("random enemy"),
        ConditionTarget::RandomAlly => Some("random ally"),
        ConditionTarget::SummonedUnit => Some("summoned unit"),
        ConditionTarget::Summoner => Some("the summoner"),
        ConditionTarget::Attacker => Some("the attacker"),
        ConditionTarget::Victim => Some("damaged target"),
        ConditionTarget::HighestHpEnemy => Some("highest-HP enemy"),
        ConditionTarget::HighestPowerEnemy => Some("strongest enemy"),
    };
    (trig, target)
}

/// Plain human-readable casting condition string (used where plain text is needed).
pub(crate) fn condition_display(cond: CastingCondition) -> String {
    match condition_human_parts(cond) {
        (trig, None) => trig.to_owned(),
        (trig, Some(target)) => format!("{trig} → {target}"),
    }
}

/// Color-hierarchical casting condition: warm amber trigger, crisp sky target.
fn condition_rich_job(cond: CastingCondition, size: f32, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let (trig, target) = condition_human_parts(cond);
    job.append(trig, 0.0, TextFormat::simple(font_bold(size), AMBER));
    if let Some(t) = target {
        job.append(" → ", 0.0, TextFormat::simple(font_type(size), SUB));
        job.append(t, 0.0, TextFormat::simple(font_bold(size), TARGET_SKY));
    }
    job
}

/// Color-hierarchical ability description: bright text with highlighted numeric values.
fn ability_action_rich_job(
    ability: AbilityColor,
    level: u16,
    size: f32,
    wrap_width: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let num = |j: &mut LayoutJob, s: &str| {
        j.append(s, 0.0, TextFormat::simple(font_bold(size), NUM_WHITE));
    };
    let txt = |j: &mut LayoutJob, s: &str| {
        j.append(s, 0.0, TextFormat::simple(font_type(size), INK));
    };
    let key = |j: &mut LayoutJob, s: &str, col: Color32| {
        j.append(s, 0.0, TextFormat::simple(font_bold(size), col));
    };
    let n = level.to_string();
    match ability {
        AbilityColor::MagicMissile => {
            txt(&mut job, "Deal ");
            num(&mut job, &n);
            txt(&mut job, " damage.");
        }
        AbilityColor::Ricochet => {
            txt(&mut job, "Fire ");
            num(&mut job, &n);
            txt(&mut job, " bouncing ");
            num(&mut job, "1");
            txt(&mut job, "-damage shots.");
        }
        AbilityColor::Plague => {
            txt(&mut job, "Deal ");
            num(&mut job, &n);
            txt(&mut job, " damage each turn. On death, raise a ");
            key(&mut job, "1/4 Skeleton", rgb32(AbilityColor::Plague.srgb()));
            txt(&mut job, ".");
        }
        AbilityColor::Shield => {
            txt(&mut job, "Block up to ");
            num(&mut job, &n);
            txt(&mut job, " incoming damage.");
        }
        AbilityColor::Betray => {
            txt(&mut job, "Force target to strike its neighbors");
            if level > 1 {
                txt(&mut job, " ");
                num(&mut job, &format!("{level}×"));
            }
            txt(&mut job, ".");
        }
        AbilityColor::Swap => {
            txt(&mut job, "Push target back ");
            num(&mut job, &n);
            txt(&mut job, if level == 1 { " slot." } else { " slots." });
        }
        AbilityColor::Feast => {
            txt(&mut job, "Next ally strike steals ");
            num(&mut job, &n);
            txt(&mut job, " HP.");
        }
        AbilityColor::Summon => {
            txt(&mut job, "Summon a ");
            key(
                &mut job,
                &format!("1/{level} Treant"),
                rgb32(AbilityColor::Summon.srgb()),
            );
            txt(&mut job, " at the front.");
        }
        AbilityColor::BoneCannon => {
            txt(&mut job, "Sacrifice this unit to fire ");
            num(&mut job, &n);
            txt(&mut job, "-damage shards per HP.");
        }
        AbilityColor::Rebirth => {
            txt(&mut job, "Return once after death with ");
            num(&mut job, &n);
            txt(&mut job, " HP.");
        }
    }
    job
}

/// Token side-card specification shown beside hovered units that summon a token (`Treant`, `Skeleton`).
#[derive(Clone, Debug)]
struct TokenCardSpec {
    name: &'static str,
    portrait: &'static str,
    power: u16,
    health: u16,
    accent: Color32,
    summary: &'static str,
}

fn summon_tokens_for_unit(
    unit: &ChainUnit,
    upgrades: &FieldedUpgrades,
    is_reserve: bool,
) -> Vec<TokenCardSpec> {
    let mut out = Vec::new();
    let len = unit.chain.len();
    for (idx, link) in unit.chain.iter().enumerate() {
        let has_next = idx + 1 < len;
        let bonus = if is_reserve {
            0
        } else {
            upgrades.bonus_for(link.ability)
        };
        match link.ability {
            AbilityColor::Summon => {
                out.push(TokenCardSpec {
                    name: "Treant",
                    portrait: "Treant",
                    power: 1,
                    health: link.level.saturating_add(bonus).max(1),
                    accent: rgb32(AbilityColor::Summon.srgb()),
                    summary: if has_next {
                        "Summoned at your front. Carries the rest of this chain."
                    } else {
                        "Summoned at the front of your line."
                    },
                });
            }
            AbilityColor::Plague => {
                out.push(TokenCardSpec {
                    name: "Skeleton",
                    portrait: "Skeleton",
                    power: 1,
                    health: 4,
                    accent: rgb32(AbilityColor::Plague.srgb()),
                    summary: if has_next {
                        "Raised on infected death. Its strikes cast the next link."
                    } else {
                        "Raised at your front when an infected enemy dies."
                    },
                });
            }
            _ => {}
        }
    }
    out
}

/// Exact simulated XP carry preview when feeding a matching single of strength `gain` into a fused unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct XpCarryPreview {
    pub ability: AbilityColor,
    pub gain_xp: u32,
    pub before_level: u16,
    pub before_xp: u32,
    pub after_level: u16,
    pub after_xp: u32,
}

impl XpCarryPreview {
    pub fn compact_label(self) -> String {
        if self.after_level > self.before_level {
            if self.after_xp == 0 {
                format!(
                    "+{} XP → {} L{} → L{}",
                    self.gain_xp,
                    self.ability.short_tag(),
                    self.before_level,
                    self.after_level
                )
            } else {
                format!(
                    "+{} XP → {} L{} → L{} ({}/{})",
                    self.gain_xp,
                    self.ability.short_tag(),
                    self.before_level,
                    self.after_level,
                    self.after_xp,
                    self.after_level
                )
            }
        } else {
            format!(
                "+{} XP → {} L{} (XP {}/{}→{}/{})",
                self.gain_xp,
                self.ability.short_tag(),
                self.before_level,
                self.before_xp,
                self.before_level,
                self.after_xp,
                self.after_level
            )
        }
    }

    pub fn detail_label(self) -> String {
        format!(
            "+{} XP to {}: L{} ({}/{}) → L{} ({}/{})",
            self.gain_xp,
            self.ability.name(),
            self.before_level,
            self.before_xp,
            self.before_level,
            self.after_level,
            self.after_xp,
            self.after_level
        )
    }
}

pub(crate) fn preview_xp_carry(
    unit: &ChainUnit,
    ability: AbilityColor,
    gain: u16,
) -> Option<XpCarryPreview> {
    if !unit.is_fused() {
        return None;
    }
    let link = unit.chain.iter().find(|l| l.ability == ability)?;
    let mut after = link.clone();
    after.add_xp(u32::from(gain));
    Some(XpCarryPreview {
        ability,
        gain_xp: u32::from(gain),
        before_level: link.level,
        before_xp: link.xp,
        after_level: after.level,
        after_xp: after.xp,
    })
}

/// Active fielded team-wide upgrades from slots `0..5` (reserves at `>= 5` do not contribute).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FieldedUpgrades {
    pub active: Vec<(String, TeamUpgrade)>,
    pub bonus_by_ability: HashMap<AbilityColor, u16>,
}

impl FieldedUpgrades {
    pub fn bonus_for(&self, ability: AbilityColor) -> u16 {
        self.bonus_by_ability.get(&ability).copied().unwrap_or(0)
    }
}

pub(crate) fn collect_fielded_upgrades(team: &[ChainUnit]) -> FieldedUpgrades {
    let mut out = FieldedUpgrades::default();
    for unit in team.iter().take(5) {
        let donor = unit.display_name();
        for up in &unit.upgrades {
            out.active.push((donor.clone(), up.clone()));
            *out.bonus_by_ability.entry(up.ability).or_insert(0) += up.bonus_strength;
        }
    }
    out
}

/// Structured step in a fusion order preview so players can compare `A → B` vs `B → A` side-by-side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChainStepPreview {
    pub index: usize,
    pub ability: AbilityColor,
    pub level: u16,
    pub xp: u32,
    pub upgrade_bonus: u16,
    pub action_line: String,
    pub handoff_to_next: Option<&'static str>,
}

pub(crate) fn chain_order_steps(
    unit: &ChainUnit,
    upgrades: &FieldedUpgrades,
) -> Vec<ChainStepPreview> {
    let len = unit.chain.len();
    unit.chain
        .iter()
        .enumerate()
        .map(|(i, link)| {
            let bonus = upgrades.bonus_for(link.ability);
            let effective = link.level.saturating_add(bonus);
            ChainStepPreview {
                index: i + 1,
                ability: link.ability,
                level: link.level,
                xp: link.xp,
                upgrade_bonus: bonus,
                action_line: ability_action_short(link.ability, effective),
                handoff_to_next: if i + 1 < len {
                    Some(ability_handoff_short(link.ability))
                } else {
                    None
                },
            }
        })
        .collect()
}

fn link_lxp_short(link: &AbilityLink) -> String {
    format!("L{} ({}/{})", link.level, link.xp, link.level)
}

fn chain_display_arrows(chain_label: &str) -> String {
    chain_label.replace(" -> ", " → ")
}

fn unit_name_job(u: &ChainUnit, font: FontId, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    for (i, base) in u.bases.iter().enumerate() {
        if i > 0 {
            job.append("+", 0.0, TextFormat::simple(font.clone(), SUB));
        }
        let col = tint_color(hero_color(base));
        job.append(base, 0.0, TextFormat::simple(font.clone(), col));
    }
    job
}

fn hero_name_job(hero: &ChainHero, font: FontId, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let col = tint_color(hero_color(&hero.portrait));
    job.append(&hero.name, 0.0, TextFormat::simple(font, col));
    job
}

fn plain_job(text: &str, font: FontId, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(text, 0.0, TextFormat::simple(font, color));
    job
}

fn priced_job(prefix: &str, price: &str, size: f32, prefix_col: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(prefix, 0.0, TextFormat::simple(font_bold(size), prefix_col));
    job.append(price, 0.0, TextFormat::simple(font_bold(size), GOLD));
    job
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnTone {
    Default,
    Active,
    Flat,
    Ice,
    Fuse,
    Stack,
    Danger,
    Crown,
}

fn ui_btn(
    ui: &mut Ui,
    track_key: &str,
    tone: BtnTone,
    enabled: bool,
    width: f32,
    height: f32,
    mut job: LayoutJob,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, height),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let resp = if enabled {
        track_control(track_key, resp)
    } else {
        resp
    };
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let alpha = if enabled { 1.0 } else { 0.42 };
    let (fill, border, radius) = match tone {
        BtnTone::Default => (
            if hovered { BTN_HOVER_BG } else { BTN_BG },
            if hovered { GOLD } else { BTN_BORDER },
            5,
        ),
        BtnTone::Active => (BTN_FUSE_BG, GOLD, 5),
        BtnTone::Flat => (
            if hovered { BTN_HOVER_BG } else { Color32::TRANSPARENT },
            if hovered { GOLD } else { LINE_TEAM },
            14,
        ),
        BtnTone::Ice => (
            if hovered { BTN_HOVER_BG } else { BTN_ICE_BG },
            if hovered { GOLD } else { BTN_ICE_BORDER },
            14,
        ),
        BtnTone::Fuse => (
            if hovered { Color32::from_rgb(0x36, 0x2A, 0x12) } else { BTN_FUSE_BG },
            if hovered { GOLD } else { BTN_FUSE_BORDER },
            5,
        ),
        BtnTone::Stack => (
            if hovered { Color32::from_rgb(0x23, 0x36, 0x20) } else { BTN_STACK_BG },
            if hovered { GOOD } else { BTN_STACK_BORDER },
            5,
        ),
        BtnTone::Danger => (
            if hovered { Color32::from_rgb(0x3A, 0x1D, 0x20) } else { BTN_DANGER_BG },
            if hovered { DANGER } else { Color32::from_rgb(0x6E, 0x31, 0x38) },
            5,
        ),
        BtnTone::Crown => (
            if hovered { BTN_HOVER_BG } else { Color32::TRANSPARENT },
            if hovered { GOLD } else { BTN_FUSE_BORDER },
            14,
        ),
    };

    if fill != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius), with_alpha(fill, alpha));
    }
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0, with_alpha(border, alpha)),
        StrokeKind::Inside,
    );

    for sec in &mut job.sections {
        if hovered && !matches!(tone, BtnTone::Danger | BtnTone::Stack) {
            sec.format.color = GOLD;
        }
        if !enabled {
            sec.format.color = with_alpha(sec.format.color, alpha);
        }
    }
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let press_y = if enabled && resp.is_pointer_button_down_on() {
        1.0
    } else {
        0.0
    };
    let pos = pos2(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5 + press_y,
    );
    ui.painter()
        .with_clip_rect(rect.shrink2(vec2(3.0, 1.0)))
        .galley(pos, galley, INK);
    resp
}

fn tracked_btn(ui: &mut egui::Ui, label: &str, fill: Color32, text_color: Color32) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).font(font_bold(12.5)).color(text_color))
        .fill(fill)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(5))
        .min_size(vec2(64.0, 30.0));
    track_control(label, ui.add(btn))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ChainsLayout {
    pub phone: bool,
    pub narrow_phone: bool,
    pub wide_desktop: bool,
    pub compact_v: bool,
    pub pad: f32,
    pub board_gap: f32,
    pub rail_w: f32,
    pub offers_gap: f32,
    pub team_gap: f32,
    pub section_gap: f32,
    pub btn_h: f32,
    pub btn_gap: f32,
    pub offer_port: f32,
    pub team_port: f32,
    pub btn_font: f32,
    pub body_font: f32,
    pub title_font: f32,
}

impl ChainsLayout {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn for_shop(
        w: f32,
        h: f32,
        offer_btn_rows: usize,
        has_offer_upgrade: bool,
        has_offer_match: bool,
        has_triple_strip: bool,
        has_team_upgrade: bool,
        team_btn_rows: usize,
        has_phone_upgrades: bool,
    ) -> Self {
        let phone = w <= 680.0;
        let narrow_phone = w <= 360.0;
        let compact_v = h < 700.0;
        let wide_desktop = !phone && w >= 1020.0 && h >= 760.0;

        let pad = if phone {
            if narrow_phone { 6.0 } else { 8.0 }
        } else if compact_v {
            8.0
        } else if wide_desktop {
            14.0
        } else {
            10.0
        };
        let section_gap = if phone {
            if h < 720.0 { 4.0 } else { 6.0 }
        } else if compact_v {
            4.0
        } else {
            7.0
        };
        let btn_h = if phone {
            if h < 700.0 { 26.0 } else { 29.0 }
        } else if compact_v {
            24.0
        } else if h < 760.0 {
            26.0
        } else {
            28.0
        };
        let btn_gap = if phone || compact_v { 3.0 } else { 4.0 };
        let body_font = if narrow_phone {
            9.5
        } else if phone || compact_v {
            10.5
        } else {
            11.5
        };
        let title_font = if narrow_phone {
            13.5
        } else if phone || compact_v {
            14.5
        } else if wide_desktop {
            16.5
        } else {
            15.0
        };

        // Estimate every non-portrait vertical pixel so portraits scale to fit without vertical scroll.
        let mut fixed_h = pad * 2.0 + 12.0;
        if phone {
            // Top bar: stats row (20) + divider (6) + action buttons (30) + gap (6)
            fixed_h += 62.0 + if has_phone_upgrades { 18.0 } else { 0.0 };
        }
        // Offers header (28) + gap + offer shell header (28) + ability block (54) + optional upgrade/match + buttons
        let offer_ab_h = if phone || compact_v { 48.0 } else { 54.0 };
        let offer_extra = (if has_offer_upgrade { 18.0 } else { 0.0 })
            + (if has_offer_match { 18.0 } else { 0.0 });
        fixed_h += 28.0 + section_gap + 30.0 + offer_ab_h + offer_extra + 14.0;
        fixed_h += offer_btn_rows as f32 * (btn_h + btn_gap) + 6.0;

        // Divider + Team header (24) + optional triple strip (30)
        fixed_h += section_gap * 2.0 + 26.0 + if has_triple_strip { 32.0 } else { 0.0 };

        // Team slot chrome: index (14) + name (17) + copies/chain (16) + cond (14) + optional upgrade (16) + buttons
        fixed_h += 14.0
            + 17.0
            + 16.0
            + 14.0
            + if has_team_upgrade { 17.0 } else { 0.0 }
            + team_btn_rows as f32 * (btn_h + btn_gap)
            + 18.0;

        let avail_port = (h - fixed_h).max(112.0);
        let max_offer = if phone { 92.0 } else if wide_desktop { 114.0 } else { 102.0 };
        let max_team = if phone { 92.0 } else if wide_desktop { 116.0 } else { 102.0 };
        let (offer_port, team_port) = if avail_port >= max_offer + max_team {
            (max_offer, max_team)
        } else {
            let op = (avail_port * 0.49).clamp(54.0, max_offer);
            let tp = (avail_port - op).clamp(54.0, max_team);
            (op, tp)
        };

        let rail_w = if phone {
            0.0
        } else {
            (w * 0.175).clamp(164.0, 204.0)
        };

        Self {
            phone,
            narrow_phone,
            wide_desktop,
            compact_v,
            pad,
            board_gap: if wide_desktop { 14.0 } else { 10.0 },
            rail_w,
            offers_gap: if phone { 6.0 } else if wide_desktop { 10.0 } else { 7.0 },
            team_gap: if phone { 6.0 } else if wide_desktop { 10.0 } else { 7.0 },
            section_gap,
            btn_h,
            btn_gap,
            offer_port,
            team_port,
            btn_font: if narrow_phone {
                10.5
            } else if phone || compact_v {
                11.0
            } else {
                12.0
            },
            body_font,
            title_font,
        }
    }

    pub(crate) fn offer_card_width(self, avail_w: f32, offer_count: usize) -> f32 {
        let gap = self.offers_gap;
        if self.phone {
            let visible = if avail_w <= 460.0 { 2.0 } else { 3.0 };
            ((avail_w - gap * (visible - 1.0)) / visible).floor().max(146.0)
        } else {
            let fit = ((avail_w - 2.0 - gap * offer_count.saturating_sub(1) as f32)
                / offer_count.max(1) as f32)
                .floor();
            fit.clamp(152.0, 290.0)
        }
    }

    pub(crate) fn team_slot_width(self, avail_w: f32, slots: usize) -> f32 {
        let gap = self.team_gap;
        if self.phone {
            let visible = if avail_w <= 360.0 {
                2.5
            } else if avail_w <= 500.0 {
                3.0
            } else {
                4.0
            };
            ((avail_w - gap * (visible - 1.0)) / visible).floor().max(108.0)
        } else {
            let count = slots.max(5);
            let fit = ((avail_w - gap * count.saturating_sub(1) as f32) / count as f32).floor();
            fit.max(132.0)
        }
    }
}

/// Paint composed animated 2024 GPU portrait + tier ring + 4 corner orbs for a `ChainHero` or `ChainUnit`.
#[allow(clippy::too_many_arguments)]
fn paint_chain_portrait_in_rect(
    ui: &mut Ui,
    tiles: &mut Vec<VisibleTile>,
    screen: Vec2,
    portraits: &[String],
    tier: u8,
    power: u16,
    health: u16,
    top_left_text: &str,
    top_left_ring: Color32,
    top_left_ink: Color32,
    rect: Rect,
    art_alpha: f32,
) {
    let clip = ui.clip_rect().intersect(rect);
    if !clip.is_positive() {
        return;
    }
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let s = rect.width().min(rect.height());
    let center = rect.center();
    let ring_col = tier_color32(tier);

    // Disc + subtle glowing tier ring
    let disc_r = s * 0.442;
    let ring_w = (s * 0.022).max(1.6);
    painter.circle_filled(center, disc_r, BG_ARENA);
    painter.circle_stroke(center, disc_r, Stroke::new(ring_w * 2.6, with_alpha(ring_col, 0.16)));
    painter.circle_stroke(center, disc_r, Stroke::new(ring_w * 1.6, with_alpha(ring_col, 0.30)));
    painter.circle_stroke(center, disc_r, Stroke::new(ring_w, ring_col));

    // Compose GPU shader tile for each portrait layer
    let art_radius = s * 0.412;
    for p in portraits {
        if let Some(hero_index) = visual_index_opt(p) {
            tiles.push(VisibleTile {
                hero_index,
                center: Vec2::new(center.x, center.y),
                radius: art_radius,
                clip,
                occlude: None,
                screen,
                art_only: true,
                overlay: true,
                alpha: art_alpha,
            });
        }
    }

    // Top-left orb: printed level (offers), copy count / ★ triple (unfused team), or chain count (fused)
    let tl_k = match top_left_text.chars().count() {
        1 => 0.15,
        2 => 0.125,
        _ => 0.102,
    };
    paint_orb(
        &painter,
        pos2(rect.left() + s * 0.125, rect.top() + s * 0.115),
        s * 0.122,
        top_left_ring,
        top_left_text,
        font_bold((s * tl_k).clamp(7.5, 19.0)),
        top_left_ink,
        false,
    );

    // Top-right orb: colored Roman Tier I-IV in Merriweather
    let roman = tier_roman(tier);
    let tr_k = match roman.len() {
        1 => 0.14,
        2 => 0.122,
        _ => 0.105,
    };
    paint_orb(
        &painter,
        pos2(rect.left() + s * 0.875, rect.top() + s * 0.115),
        s * 0.118,
        ring_col,
        roman,
        font_merri((s * tr_k).clamp(7.5, 18.0)),
        tier_text_color(tier),
        false,
    );

    // Bottom-left orb: exact PWR (gold, bold, underlined)
    paint_orb(
        &painter,
        pos2(rect.left() + s * 0.135, rect.top() + s * 0.865),
        s * 0.138,
        ORB_PWR,
        &power.to_string(),
        font_bold((s * 0.18).clamp(8.5, 22.0)),
        ORB_PWR_TEXT,
        true,
    );

    // Bottom-right orb: exact HP (red ring, bold white)
    paint_orb(
        &painter,
        pos2(rect.left() + s * 0.865, rect.top() + s * 0.865),
        s * 0.138,
        ORB_HP,
        &health.to_string(),
        font_bold((s * 0.18).clamp(8.5, 22.0)),
        Color32::WHITE,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_chain_portrait(
    ui: &mut Ui,
    tiles: &mut Vec<VisibleTile>,
    screen: Vec2,
    portraits: &[String],
    tier: u8,
    power: u16,
    health: u16,
    top_left_text: &str,
    top_left_ring: Color32,
    top_left_ink: Color32,
    side: f32,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::empty());
    paint_chain_portrait_in_rect(
        ui,
        tiles,
        screen,
        portraits,
        tier,
        power,
        health,
        top_left_text,
        top_left_ring,
        top_left_ink,
        rect,
        1.0,
    );
    rect
}

fn team_top_left_orb(u: &ChainUnit) -> (String, Color32, Color32) {
    if u.is_fused() {
        (format!("{}×", u.chain.len()), GOLD, GOLD)
    } else if u.triple_ready {
        ("★".to_owned(), GOLD, GOLD)
    } else {
        let ab_col = rgb32(u.chain[0].ability.srgb());
        (format!("{}/3", u.copies), ab_col, Color32::WHITE)
    }
}

fn paint_accent_row(ui: &mut Ui, bar_col: Color32, width: f32, add_contents: impl FnOnce(&mut Ui)) {
    let bar_x = ui.cursor().min.x;
    let resp = ui.allocate_ui_with_layout(
        vec2(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin {
                    left: 6,
                    right: 0,
                    top: 0,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    ui.set_width((width - 6.0).max(40.0));
                    add_contents(ui);
                });
        },
    );
    let r = resp.response.rect;
    ui.painter().line_segment(
        [pos2(bar_x + 1.0, r.top() + 1.0), pos2(bar_x + 1.0, r.bottom() - 1.0)],
        Stroke::new(2.0, bar_col),
    );
}

fn paint_stat_pills_row(ui: &mut Ui, tags: &[TagSpec], font_size: f32) {
    let gap = 4.0;
    let mut widths = Vec::with_capacity(tags.len());
    let mut total_w = 0.0;
    let mut max_h = 0.0_f32;
    for (i, t) in tags.iter().enumerate() {
        let sz = tag::measure_tag(ui.painter(), &t.label, &t.value, font_size);
        widths.push(sz.x);
        total_w += sz.x + if i > 0 { gap } else { 0.0 };
        max_h = max_h.max(sz.y);
    }
    let (rect, _) = ui.allocate_exact_size(vec2(total_w, max_h), Sense::hover());
    let mut x = rect.left();
    for (t, w) in tags.iter().zip(widths) {
        tag::paint_tag_at(
            ui.painter(),
            pos2(x, rect.top()),
            &t.label,
            &t.value,
            t.color,
            t.value_color,
            font_size,
            1.0,
        );
        x += w + gap;
    }
}

fn stat_row(ui: &mut Ui, w: f32, label: &str, value: &str, lbl_sz: f32, val_sz: f32, col: Color32) {
    ui.horizontal(|ui| {
        ui.set_width(w);
        ui.label(RichText::new(label).font(font_type(lbl_sz)).color(SUB));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).font(font_bold(val_sz)).color(col));
        });
    });
}

fn h_divider(ui: &mut Ui, w: f32, col: Color32) {
    let y = ui.cursor().min.y;
    let x = ui.min_rect().left();
    ui.painter()
        .line_segment([pos2(x, y), pos2(x + w, y)], Stroke::new(1.0, col));
}

impl ChainsSession {
    pub fn active(&self) -> bool {
        self.active
    }

    pub fn in_shop(&self) -> bool {
        if !self.active {
            return false;
        }
        if self.replay_battle.is_some() {
            return false;
        }
        self.snapshot
            .as_ref()
            .is_some_and(|s| s.pending_battle.is_none() && s.run.is_shopping())
    }

    pub fn is_run_over(&self) -> bool {
        if !self.active || self.replay_battle.is_some() {
            return false;
        }
        self.snapshot
            .as_ref()
            .is_some_and(|s| s.pending_battle.is_none() && s.run.over())
    }

    pub fn hides_battlefield(&self) -> bool {
        self.in_shop() || self.is_run_over()
    }

    pub fn clear_busy(&mut self, msg: Option<String>) {
        self.busy = false;
        self.error = msg;
    }

    pub fn apply_sync(
        &mut self,
        payload: ChainsSyncPayload,
        duel: &mut Duel,
        lineup: &mut Lineup,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
    ) {
        self.active = true;
        self.busy = false;
        self.error = None;
        self.replay_battle = None;
        self.pick_mode = None;
        tuning.loop_replay = false;
        if payload.player.is_some() {
            self.player = payload.player;
        }
        if payload.tower.is_some() {
            self.tower = payload.tower;
        }
        if let Some(snap) = payload.run {
            let pending = snap.pending_battle.clone();
            // Keep inspect open only if its target index is still valid.
            if let Some(target) = self.inspect {
                let valid = match target {
                    InspectTarget::Offer(i) => snap.run.shop.offers.get(i).is_some_and(Option::is_some),
                    InspectTarget::Team(i) => i < snap.run.shop.team.len(),
                    InspectTarget::Crown(i) => self
                        .tower
                        .as_ref()
                        .is_some_and(|t| i < t.crown.team.len()),
                };
                if !valid {
                    self.inspect = None;
                }
            }
            self.snapshot = Some(snap);
            if let Some(battle) = pending {
                if self.active_battle_id.as_deref() != Some(battle.id.as_str()) {
                    self.active_battle_id = Some(battle.id.clone());
                    self.fusion_modal = None;
                    self.inspect = None;
                    self.crown_open = false;
                    self.drag = None;
                    self.hover = None;
                    let teams = [battle.left_team, battle.right_team];
                    lineup.0 = [teams[0].len(), teams[1].len()];
                    audio.stop_all();
                    if let Some(cue) = duel.play_chains_battle(&teams, battle.seed, tuning) {
                        audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
                    }
                }
            } else if self.active_battle_id.is_some() {
                self.active_battle_id = None;
                audio.stop_all();
                duel.reset_preview();
            }
        }
    }

    pub fn open_replay(
        &mut self,
        battle: ChainBattleRecord,
        duel: &mut Duel,
        lineup: &mut Lineup,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
    ) {
        self.active = true;
        self.busy = false;
        self.error = None;
        tuning.loop_replay = false;
        self.fusion_modal = None;
        self.inspect = None;
        self.crown_open = false;
        self.boss_confirm_open = false;
        self.pick_mode = None;
        self.drag = None;
        self.hover = None;
        let teams = [battle.left_team.clone(), battle.right_team.clone()];
        let seed = battle.seed;
        self.replay_battle = Some(battle);
        lineup.0 = [teams[0].len(), teams[1].len()];
        audio.stop_all();
        if let Some(cue) = duel.play_chains_battle(&teams, seed, tuning) {
            audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
        }
    }

    /// Refresh Tower crown/activity metadata without disturbing active replay, modals, or busy state.
    pub fn apply_tower_sync(&mut self, tower: ChainsTowerSummary) {
        if let Some(snap) = self.snapshot.as_mut() {
            snap.tower_height = tower.height;
        }
        self.tower = Some(tower);
    }

    pub fn debug_state(&self) -> serde_json::Value {
        let snap = self.snapshot.as_ref();
        let fusion_preview = self.fusion_modal.and_then(|fm| {
            let team = &snap?.run.shop.team;
            let left = team.get(fm.left)?;
            let right = team.get(fm.right)?;
            ChainUnit::preview_fusion(left, right, fm.keep_body).ok()
        });
        let active_upgrades: Vec<String> = snap
            .map(|s| {
                collect_fielded_upgrades(&s.run.shop.team)
                    .active
                    .into_iter()
                    .map(|(_, u)| u.title)
                    .collect()
            })
            .unwrap_or_default();
        serde_json::json!({
            "active": self.active,
            "in_shop": self.in_shop(),
            "over": snap.map(|s| s.over),
            "activity_count": self.tower.as_ref().map(|t| t.activity.len()).unwrap_or(0),
            "shop_content_h": self.last_shop_content_h,
            "shop_viewport_h": self.last_shop_viewport_h,
            "vertical_overflow": self.last_shop_viewport_h > 0.0
                && self.last_shop_content_h > self.last_shop_viewport_h + 1.5,
            "inspect_open": self.inspect.is_some(),
            "crown_open": self.crown_open,
            "stack_pick_offer": match self.pick_mode {
                Some(PickMode::StackOffer(i)) => Some(i),
                _ => None,
            },
            "active_upgrades": active_upgrades,
            "replay": self.replay_battle.as_ref().map(|b| serde_json::json!({
                "id": b.id,
                "floor": b.floor,
                "outcome": b.outcome,
                "turns": b.turns,
                "causal_count": b.causal_trace.len(),
            })),
            "pending_battle_id": snap.and_then(|s| s.pending_battle.as_ref().map(|b| b.id.clone())),
            "last_fight": snap.and_then(|s| s.last_fight.clone()),
            "floor": snap.map(|s| s.run.shop.floor),
            "gold": snap.map(|s| s.run.shop.gold),
            "lives": snap.map(|s| s.run.lives),
            "has_boss": snap.map(|s| s.has_boss),
            "is_walk_fixture": snap.map(|s| s.run.shop.is_walk_fixture),
            "offers": snap.map(|s| s.run.shop.offers.iter().map(|o| o.as_ref().map(|o| serde_json::json!({
                "name": o.hero.name,
                "ability": o.hero.ability.name(),
                "strength": o.hero.strength,
                "frozen": o.frozen,
            }))).collect::<Vec<_>>()),
            "team": snap.map(|s| s.run.shop.team.iter().map(|u| serde_json::json!({
                "name": u.display_name(),
                "power": u.power,
                "health": u.health,
                "condition": u.condition.label(),
                "chain": u.chain_label(),
                "copies": u.copies,
                "triple_ready": u.triple_ready,
                "upgrades": u.upgrades.iter().map(|up| up.title.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>()),
            "fusion_modal": self.fusion_modal.map(|fm| serde_json::json!({
                "left": fm.left,
                "right": fm.right,
                "keep_body": fm.keep_body,
                "chain_order": fm.chain_order,
                "preview": fusion_preview,
            })),
        })
    }

    /// Render the Ability Chains UI; returns `true` when the battlefield overlay should be hidden (shop phase).
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        lab: &mut Lab,
        duel: &mut Duel,
        lineup: &mut Lineup,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
    ) -> bool {
        clear_controls();
        lab.gallery_state.visible_tiles.clear();

        if !self.hides_battlefield() {
            self.render_battle_hud(ctx, duel, lineup, tuning, audio);
            return false;
        }

        self.render_shop(ctx, &mut lab.gallery_state.visible_tiles, tuning, audio);
        true
    }

    fn render_battle_hud(
        &mut self,
        ctx: &egui::Context,
        duel: &mut Duel,
        lineup: &mut Lineup,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
    ) {
        let is_replay = self.replay_battle.is_some();
        let has_active_run = self.snapshot.is_some();
        let lives = self.snapshot.as_ref().map(|s| s.run.lives).unwrap_or(0);
        let battle = self
            .replay_battle
            .as_ref()
            .or_else(|| self.snapshot.as_ref().and_then(|s| s.pending_battle.as_ref()));
        let meta = battle.map(|b| crate::chains_battle_hud::ChainsBattleHudMeta {
            battle_id: &b.id,
            floor: b.floor,
            fight_kind: b.fight_kind,
            left_name: &b.left_name,
            right_name: &b.right_name,
            is_replay,
            has_active_run,
            lives,
            busy: self.busy,
        });
        let action = crate::chains_battle_hud::render(
            ctx,
            duel,
            lineup,
            tuning,
            audio,
            meta,
            &mut self.battle_log_open,
        );
        match action {
            crate::chains_battle_hud::ChainsBattleHudAction::None => {}
            crate::chains_battle_hud::ChainsBattleHudAction::CopyLink => {
                if let Some(bid) = self
                    .replay_battle
                    .as_ref()
                    .or_else(|| self.snapshot.as_ref().and_then(|s| s.pending_battle.as_ref()))
                    .map(|b| b.id.as_str())
                {
                    online::emit_copy_replay(bid);
                    audio.play(Cue::Click, tuning.weight, tuning.muted, tuning.volume);
                }
            }
            crate::chains_battle_hud::ChainsBattleHudAction::ExitReplay => {
                emit_exit_replay();
            }
            crate::chains_battle_hud::ChainsBattleHudAction::Finish => {
                if !self.busy {
                    self.busy = true;
                    emit_settle();
                }
            }
        }
    }

    fn render_shop(
        &mut self,
        ctx: &egui::Context,
        tiles: &mut Vec<VisibleTile>,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
    ) {
        let Some(snap) = self.snapshot.clone() else {
            return;
        };
        let screen_rect = ctx.content_rect();
        let screen = Vec2::new(screen_rect.width(), screen_rect.height());
        let now = ctx.input(|i| i.time);

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.boss_confirm_open {
                self.boss_confirm_open = false;
            } else if self.fusion_modal.is_some() {
                self.fusion_modal = None;
            } else if self.inspect.is_some() {
                self.inspect = None;
            } else if self.crown_open {
                self.crown_open = false;
            } else if self.pick_mode.is_some() {
                self.pick_mode = None;
            }
        }

        let run = &snap.run;
        let shop = &run.shop;
        let over = run.over();
        let modal_open = self.boss_confirm_open
            || self.fusion_modal.is_some()
            || self.inspect.is_some()
            || self.crown_open;
        if modal_open {
            self.drag = None;
            self.hover = None;
        }
        let interactive = !modal_open && !self.busy;
        let fielded_upgrades = collect_fielded_upgrades(&shop.team);

        // Precompute dynamic row requirements for zero unwanted vertical scroll.
        let has_offer_upgrade = shop
            .offers
            .iter()
            .flatten()
            .any(|o| o.hero.upgrade.is_some());
        let has_offer_match = shop.offers.iter().flatten().any(|o| {
            shop.team.iter().any(|u| u.can_accept_single_stack(&o.hero))
        });
        let offer_btn_rows = if over {
            0
        } else if has_offer_match {
            2
        } else {
            1
        };
        let triple_pairs: Vec<(usize, usize)> = if over {
            Vec::new()
        } else {
            let mut pairs = Vec::new();
            for (i, u) in shop.team.iter().enumerate() {
                if u.triple_ready {
                    for (j, other) in shop.team.iter().enumerate() {
                        if j != i && ChainUnit::can_fuse(u, other) {
                            pairs.push((i, j));
                        }
                    }
                }
            }
            pairs
        };
        let has_triple_strip = !triple_pairs.is_empty() && self.pick_mode.is_none();
        let has_team_upgrade = shop.team.iter().any(|u| !u.upgrades.is_empty());
        let any_team_can_stack = shop.team.iter().enumerate().any(|(i, src)| {
            shop.team
                .iter()
                .enumerate()
                .any(|(j, dst)| i != j && dst.can_accept_team_stack(src))
        });
        let team_btn_rows = if over || shop.team.is_empty() {
            0
        } else if self.pick_mode.is_some() {
            1
        } else if any_team_can_stack {
            2
        } else {
            1
        };

        let layout = ChainsLayout::for_shop(
            screen.x,
            screen.y,
            offer_btn_rows,
            has_offer_upgrade,
            has_offer_match,
            has_triple_strip,
            has_team_upgrade,
            team_btn_rows,
            !fielded_upgrades.active.is_empty(),
        );

        let mut sfx_queue: Vec<Cue> = Vec::new();
        let mut pending_action: Option<ChainShopAction> = None;
        let mut pending_battle: Option<ChainFight> = None;
        let mut pending_replay: Option<String> = None;
        let mut pending_new_run = false;
        let mut hovered_this_frame: Option<(InspectTarget, Rect)> = None;
        let mut team_slot_rects: Vec<(usize, Rect)> = Vec::new();

        self.last_shop_viewport_h = screen.y;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_ARENA))
            .show(ctx, |ui| {
                ui.style_mut().interaction.selectable_labels = false;
                ui.style_mut().visuals.override_text_color = Some(INK);

                let win_w = ui.available_width();
                let content_w = win_w.min(1280.0);
                let side_pad = ((win_w - content_w) * 0.5).max(0.0);

                let scroll_out = ScrollArea::vertical()
                    .id_salt("chains_shop_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            if side_pad > 0.0 {
                                ui.add_space(side_pad);
                            }
                            ui.allocate_ui_with_layout(
                                vec2(content_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    egui::Frame::NONE
                                        .fill(BG_ARENA)
                                        .inner_margin(layout.pad)
                                        .show(ui, |ui| {
                                            let inner_w = (content_w - layout.pad * 2.0).max(200.0);
                                            ui.set_width(inner_w);

                                            if layout.phone {
                                                self.render_phone_top_bar(
                                                    ui,
                                                    layout,
                                                    &snap,
                                                    &fielded_upgrades,
                                                    interactive,
                                                    &mut pending_battle,
                                                    &mut pending_replay,
                                                    &mut pending_new_run,
                                                    &mut sfx_queue,
                                                );
                                                ui.add_space(layout.section_gap);
                                                self.render_board_main(
                                                    ui,
                                                    tiles,
                                                    screen,
                                                    layout,
                                                    inner_w,
                                                    &snap,
                                                    &fielded_upgrades,
                                                    &triple_pairs,
                                                    interactive,
                                                    offer_btn_rows,
                                                    has_offer_upgrade,
                                                    has_offer_match,
                                                    &mut pending_action,
                                                    &mut hovered_this_frame,
                                                    &mut team_slot_rects,
                                                    &mut sfx_queue,
                                                );
                                            } else {
                                                let rail_w = layout.rail_w;
                                                let gap = layout.board_gap;
                                                let main_w = (inner_w - rail_w - gap).max(360.0);
                                                ui.horizontal_top(|ui| {
                                                    ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                                                    ui.allocate_ui_with_layout(
                                                        vec2(main_w, 0.0),
                                                        egui::Layout::top_down(egui::Align::Min),
                                                        |ui| {
                                                            ui.set_width(main_w);
                                                            self.render_board_main(
                                                                ui,
                                                                tiles,
                                                                screen,
                                                                layout,
                                                                main_w,
                                                                &snap,
                                                                &fielded_upgrades,
                                                                &triple_pairs,
                                                                interactive,
                                                                offer_btn_rows,
                                                                has_offer_upgrade,
                                                                has_offer_match,
                                                                &mut pending_action,
                                                                &mut hovered_this_frame,
                                                                &mut team_slot_rects,
                                                                &mut sfx_queue,
                                                            );
                                                        },
                                                    );
                                                    let rail_top = ui.cursor().min;
                                                    let rail_resp = ui.allocate_ui_with_layout(
                                                        vec2(rail_w, 0.0),
                                                        egui::Layout::top_down(egui::Align::Min),
                                                        |ui| {
                                                            ui.set_width(rail_w);
                                                            egui::Frame::NONE
                                                                .inner_margin(egui::Margin {
                                                                    left: 10,
                                                                    right: 0,
                                                                    top: 0,
                                                                    bottom: 0,
                                                                })
                                                                .show(ui, |ui| {
                                                                    ui.set_width((rail_w - 10.0).max(120.0));
                                                                    self.render_desktop_rail(
                                                                        ui,
                                                                        layout,
                                                                        &snap,
                                                                        &fielded_upgrades,
                                                                        interactive,
                                                                        tuning,
                                                                        audio,
                                                                        &mut pending_battle,
                                                                        &mut pending_replay,
                                                                        &mut pending_new_run,
                                                                        &mut sfx_queue,
                                                                    );
                                                                });
                                                        },
                                                    );
                                                    let rail_h = rail_resp
                                                        .response
                                                        .rect
                                                        .height()
                                                        .max(ui.min_rect().bottom() - rail_top.y);
                                                    ui.painter().line_segment(
                                                        [
                                                            pos2(rail_top.x, rail_top.y),
                                                            pos2(rail_top.x, rail_top.y + rail_h),
                                                        ],
                                                        Stroke::new(1.0, LINE),
                                                    );
                                                });
                                            }
                                        });
                                },
                            );
                        });
                    });
                self.last_shop_content_h = scroll_out.content_size.y;
            });

        // Desktop team live drag-and-drop reorder (shifts neighbors live in place + floating preview)
        if let Some(mut drag) = self.drag {
            let pointer_pos = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
            let down = ctx.input(|i| i.pointer.primary_down());
            if let Some(pos) = pointer_pos {
                if !drag.active && pos.distance(drag.origin) >= 6.0 {
                    drag.active = true;
                    self.hover = None;
                }
                if drag.active && drag.from < shop.team.len() {
                    // Pick live destination index by nearest occupied team slot center X
                    // (works smoothly even when dragging slightly above/below or past row edges).
                    if let Some((nearest, _)) = team_slot_rects
                        .iter()
                        .filter(|(slot_pos, _)| *slot_pos < shop.team.len())
                        .min_by(|(_, a), (_, b)| {
                            (a.center().x - pos.x)
                                .abs()
                                .total_cmp(&(b.center().x - pos.x).abs())
                        })
                        .copied()
                    {
                        drag.hover_to = nearest;
                    }

                    // Floating dragged unit preview centered on cursor
                    let dragged_u = &shop.team[drag.from];
                    let ghost_s = (layout.team_port * 0.92).clamp(62.0, 96.0);
                    let ghost_rect = Rect::from_center_size(pos, vec2(ghost_s + 14.0, ghost_s + 26.0));
                    let ghost_resp = egui::Area::new(Id::new("chains_drag_ghost"))
                        .order(Order::Tooltip)
                        .interactable(false)
                        .fixed_pos(ghost_rect.min)
                        .show(ctx, |ui| {
                            egui::Frame::NONE
                                .fill(with_alpha(BG_PANEL, 0.94))
                                .stroke(Stroke::new(1.8, GOLD))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(6.0)
                                .show(ui, |ui| {
                                    ui.set_width(ghost_s + 2.0);
                                    ui.vertical_centered(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                                        let (tl_txt, tl_ring, tl_ink) = team_top_left_orb(dragged_u);
                                        paint_chain_portrait(
                                            ui,
                                            tiles,
                                            screen,
                                            &dragged_u.portraits,
                                            dragged_u.tier,
                                            dragged_u.power,
                                            dragged_u.health,
                                            &tl_txt,
                                            tl_ring,
                                            tl_ink,
                                            ghost_s,
                                        );
                                        let nj = unit_name_job(
                                            dragged_u,
                                            font_bold(10.5),
                                            ghost_s + 2.0,
                                        );
                                        ui.add(egui::Label::new(nj).truncate());
                                    });
                                });
                        });
                    let occl = ghost_resp.response.rect;
                    let ghost_tile_start = tiles.len().saturating_sub(dragged_u.portraits.len());
                    for tile in &mut tiles[..ghost_tile_start] {
                        tile.occlude = Some(occl);
                    }

                    if !down {
                        if drag.hover_to != drag.from
                            && drag.hover_to < shop.team.len()
                            && drag.from < shop.team.len()
                        {
                            pending_action = Some(ChainShopAction::Reorder {
                                from: drag.from,
                                to: drag.hover_to,
                            });
                            sfx_queue.push(if drag.hover_to > drag.from {
                                Cue::MoveLeft
                            } else {
                                Cue::MoveRight
                            });
                        }
                        self.drag = None;
                    } else {
                        self.drag = Some(drag);
                    }
                } else if !down {
                    self.drag = None;
                } else {
                    self.drag = Some(drag);
                }
            } else if !down {
                self.drag = None;
            }
        }

        // Desktop hover peek after 340ms (never on phone or while dragging/picking/modal open)
        let bg_tile_end = tiles.len();
        if !modal_open && !layout.phone && self.pick_mode.is_none() && self.drag.is_none() {
            if let Some((target, anchor)) = hovered_this_frame {
                match self.hover {
                    Some(prev) if prev.target == target => {}
                    _ => self.hover = Some(HoverState { target, since: now }),
                }
                let elapsed = now - self.hover.unwrap().since;
                if elapsed < 0.34 {
                    ctx.request_repaint_after(Duration::from_millis(50));
                } else {
                    let peek_rects = self.render_hover_peek(
                        ctx,
                        tiles,
                        screen,
                        &snap,
                        &fielded_upgrades,
                        target,
                        anchor,
                    );
                    if let Some(union_rect) = peek_rects
                        .into_iter()
                        .reduce(|acc, r| acc.union(r))
                    {
                        for tile in &mut tiles[..bg_tile_end] {
                            tile.occlude = Some(union_rect);
                        }
                    }
                }
            } else {
                self.hover = None;
            }
        } else {
            self.hover = None;
        }

        // Active Modals (Fusion, Inspect, Crown) with proper GPU tile occlusion
        if modal_open {
            egui::Area::new(Id::new("chains_modal_backdrop"))
                .order(Order::Middle)
                .interactable(false)
                .movable(false)
                .fixed_pos(screen_rect.min)
                .show(ctx, |ui| {
                    ui.painter().rect_filled(
                        screen_rect,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(0, 0, 0, 196),
                    );
                });

            let dialog_rect = if self.boss_confirm_open {
                self.render_boss_confirm_modal(ctx, screen, shop.floor, &mut pending_battle, &mut sfx_queue)
            } else if self.fusion_modal.is_some() {
                self.render_fusion_modal(
                    ctx,
                    tiles,
                    screen,
                    shop,
                    &fielded_upgrades,
                    &mut pending_action,
                    &mut sfx_queue,
                )
            } else if let Some(target) = self.inspect {
                self.render_inspect_modal(
                    ctx,
                    tiles,
                    screen,
                    &snap,
                    &fielded_upgrades,
                    target,
                    &mut pending_action,
                    &mut sfx_queue,
                )
            } else if self.crown_open {
                self.render_crown_modal(ctx, tiles, screen, &mut sfx_queue)
            } else {
                None
            };

            if let Some(drect) = dialog_rect {
                for tile in &mut tiles[..bg_tile_end] {
                    tile.alpha = 0.22;
                    tile.occlude = Some(drect);
                }
            } else {
                for tile in &mut tiles[..bg_tile_end] {
                    tile.alpha = 0.22;
                }
            }
        }

        // Dispatch chosen server action
        if let Some(act) = pending_action {
            if !self.busy {
                self.busy = true;
                self.pick_mode = None;
                emit_action(&act);
            }
        } else if let Some(kind) = pending_battle {
            if !self.busy {
                self.busy = true;
                emit_battle(kind);
            }
        } else if let Some(bid) = pending_replay {
            emit_open_replay(&bid);
        } else if pending_new_run && !self.busy {
            self.busy = true;
            emit_new_run();
        }

        for cue in sfx_queue {
            audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_desktop_rail(
        &mut self,
        ui: &mut Ui,
        layout: ChainsLayout,
        snap: &ChainsRunSnapshot,
        upgrades: &FieldedUpgrades,
        interactive: bool,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
        pending_battle: &mut Option<ChainFight>,
        pending_replay: &mut Option<String>,
        pending_new_run: &mut bool,
        sfx: &mut Vec<Cue>,
    ) {
        let w = ui.available_width();
        let run = &snap.run;
        let shop = &run.shop;
        let over = run.over();
        let sp = if layout.compact_v { 4.0 } else { 7.0 };
        let btn_h = if layout.compact_v { 28.0 } else { 32.0 };
        let lbl_sz = if layout.wide_desktop { 12.0 } else { 11.0 };
        let val_sz = if layout.wide_desktop { 14.5 } else { 13.0 };

        ui.horizontal(|ui| {
            ui.label(RichText::new("Ability Chains").font(font_merri(14.5)).color(GOLD));
            if shop.is_walk_fixture {
                ui.label(RichText::new("★ Walk").font(font_bold(10.0)).color(GOOD));
            }
        });
        ui.add_space(sp);

        let lives_col = if run.lives >= 3 {
            GOOD
        } else if run.lives == 2 {
            GOLD
        } else {
            DANGER
        };
        stat_row(ui, w, "Gold", &format!("{} G", shop.gold), lbl_sz, val_sz + 2.0, GOLD);
        ui.add_space(2.0);
        stat_row(ui, w, "Lives", &format!("{}/4", run.lives), lbl_sz, val_sz, lives_col);
        ui.add_space(2.0);
        stat_row(
            ui,
            w,
            "Floor",
            &format!("{}/{}", shop.floor, snap.tower_height),
            lbl_sz,
            val_sz,
            INK,
        );
        if run.recoveries > 0 {
            ui.add_space(2.0);
            stat_row(ui, w, "Recovery", &format!("+{}", run.recoveries), lbl_sz, val_sz, GOOD);
        }
        ui.add_space(sp);
        h_divider(ui, w, LINE);
        ui.add_space(sp);

        // Tier unlock badges (1/3/5/7 — uniform draw, no family slot, no free rerolls)
        ui.label(RichText::new("Unlocked Tiers (uniform)").font(font_type(10.0)).color(SUB));
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
            for tier in 1..=4u8 {
                let open = shop.economy.is_tier_unlocked(tier, shop.floor);
                let unlock_fl = shop.economy.tier_floors[(tier - 1) as usize];
                let col = if open { tier_text_color(tier) } else { MUTED };
                let bg = if open { BG_TITLE } else { BG_ABILITY };
                egui::Frame::NONE
                    .fill(bg)
                    .stroke(Stroke::new(1.0, if open { tier_color32(tier) } else { LINE }))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(5, 2))
                    .show(ui, |ui| {
                        let txt = if open {
                            tier_roman(tier).to_owned()
                        } else {
                            format!("{} F{unlock_fl}", tier_roman(tier))
                        };
                        ui.label(RichText::new(txt).font(font_bold(10.0)).color(col));
                    });
            }
        });

        ui.add_space(sp);
        h_divider(ui, w, LINE);
        ui.add_space(sp);

        // Battle actions
        if over {
            let job = plain_job("New Run", font_bold(12.5), GOLD);
            if ui_btn(ui, "New Run", BtnTone::Fuse, interactive, w, btn_h, job).clicked() {
                *pending_new_run = true;
                sfx.push(Cue::StartRun);
            }
        } else {
            let summit = shop.floor == snap.tower_height;
            let battle_lbl = if summit { "Final Battle" } else { "Start Battle" };
            let ready = interactive && !shop.team.is_empty();
            let job = plain_job(battle_lbl, font_bold(12.5), GOLD);
            if ui_btn(ui, battle_lbl, BtnTone::Fuse, ready, w, btn_h, job).clicked() {
                *pending_battle = Some(if summit {
                    ChainFight::Champion
                } else {
                    ChainFight::Climb
                });
                sfx.push(Cue::Click);
            }
            if snap.has_boss && shop.floor >= FLOOR_BOSS_MIN && !summit {
                ui.add_space(4.0);
                let boss_job = plain_job("Boss Battle", font_bold(12.0), DANGER);
                if ui_btn(ui, "Boss Battle", BtnTone::Danger, ready, w, btn_h, boss_job).clicked() {
                    *pending_battle = Some(ChainFight::Boss);
                    sfx.push(Cue::Click);
                }
                ui.label(
                    RichText::new(format!("Ends run (win = claim Floor {}).", shop.floor))
                        .font(font_type(9.5))
                        .color(DANGER),
                );
            }
        }

        if let Some(ref lf) = snap.last_fight {
            ui.add_space(4.0);
            let gap = 4.0;
            let replay_w = ((w - gap) * 0.58).max(76.0);
            let copy_w = (w - gap - replay_w).max(58.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                let job = plain_job("Replay Fight", font_bold(11.0), GOLD);
                if ui_btn(ui, "Replay Last Fight", BtnTone::Default, interactive, replay_w, btn_h - 2.0, job)
                    .clicked()
                {
                    *pending_replay = Some(lf.battle_id.clone());
                    sfx.push(Cue::Click);
                }
                let copy_job = plain_job("Copy Link", font_bold(10.5), INK);
                if ui_btn(ui, "Copy Link", BtnTone::Default, interactive, copy_w, btn_h - 2.0, copy_job)
                    .clicked()
                {
                    online::emit_copy_replay(&lf.battle_id);
                    sfx.push(Cue::Click);
                }
            });
        }

        ui.add_space(4.0);
        if self.player.is_some() {
            let half_w = ((w - 4.0) * 0.5).max(52.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                let crown_job = plain_job("Crown", font_bold(11.5), GOLD_CROWN);
                if ui_btn(ui, "Crown", BtnTone::Crown, interactive, half_w, btn_h - 4.0, crown_job)
                    .clicked()
                {
                    self.crown_open = true;
                    online::emit_refresh_tower();
                    sfx.push(Cue::Click);
                }
                let acct_job = plain_job("Account", font_bold(11.5), INK);
                if ui_btn(ui, "Account", BtnTone::Default, interactive, half_w, btn_h - 4.0, acct_job)
                    .clicked()
                {
                    emit_open_account();
                    sfx.push(Cue::Click);
                }
            });
        } else {
            let crown_job = plain_job("Crown", font_bold(11.5), GOLD_CROWN);
            if ui_btn(ui, "Crown", BtnTone::Crown, interactive, w, btn_h - 4.0, crown_job).clicked()
            {
                self.crown_open = true;
                online::emit_refresh_tower();
                sfx.push(Cue::Click);
            }
        }

        // Fielded team-wide upgrades callout
        if !upgrades.active.is_empty() {
            ui.add_space(sp);
            h_divider(ui, w, LINE);
            ui.add_space(sp);
            ui.label(
                RichText::new("✦ Fielded Upgrades")
                    .font(font_bold(11.0))
                    .color(GOLD),
            );
            ui.add_space(3.0);
            for (donor, up) in &upgrades.active {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(0x1E, 0x1A, 0x10))
                    .stroke(Stroke::new(1.0, BTN_FUSE_BORDER))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(5.0)
                    .show(ui, |ui| {
                        ui.set_width((w - 12.0).max(90.0));
                        ui.label(
                            RichText::new(format!("✦ {}", up.title))
                                .font(font_bold(10.5))
                                .color(GOLD),
                        );
                        ui.label(
                            RichText::new(format!(
                                "+{} {} (via {donor})",
                                up.bonus_strength,
                                up.ability.name()
                            ))
                            .font(font_type(9.5))
                            .color(INK),
                        );
                    });
                ui.add_space(3.0);
            }
        }

        if let Some(ref err) = self.error {
            ui.add_space(6.0);
            ui.label(RichText::new(err).font(font_type(10.5)).color(DANGER));
        }

        // Compact SFX / Music toggles at bottom of rail
        ui.add_space(sp);
        h_divider(ui, w, LINE);
        ui.add_space(4.0);
        let half = ((w - 4.0) * 0.5).max(50.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
            let sfx_lbl = if tuning.muted { "SFX Off" } else { "SFX On" };
            let sfx_job = plain_job(sfx_lbl, font_type(10.0), if tuning.muted { MUTED } else { INK });
            if ui_btn(ui, sfx_lbl, BtnTone::Flat, interactive, half, 24.0, sfx_job).clicked() {
                tuning.muted = !tuning.muted;
                if tuning.muted {
                    audio.stop_all();
                }
                audio.sync_music(tuning.muted, tuning.music_muted, tuning.volume, tuning.music_volume, false);
            }
            let mus_lbl = if tuning.music_muted { "Music Off" } else { "Music" };
            let mus_job = plain_job(
                mus_lbl,
                font_type(10.0),
                if tuning.music_muted { MUTED } else { INK },
            );
            if ui_btn(ui, mus_lbl, BtnTone::Flat, interactive, half, 24.0, mus_job).clicked() {
                tuning.music_muted = !tuning.music_muted;
                audio.sync_music(tuning.muted, tuning.music_muted, tuning.volume, tuning.music_volume, false);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_phone_top_bar(
        &mut self,
        ui: &mut Ui,
        layout: ChainsLayout,
        snap: &ChainsRunSnapshot,
        upgrades: &FieldedUpgrades,
        interactive: bool,
        pending_battle: &mut Option<ChainFight>,
        pending_replay: &mut Option<String>,
        pending_new_run: &mut bool,
        sfx: &mut Vec<Cue>,
    ) {
        let w = ui.available_width();
        let run = &snap.run;
        let shop = &run.shop;
        let over = run.over();
        let lives_col = if run.lives >= 3 {
            GOOD
        } else if run.lives == 2 {
            GOLD
        } else {
            DANGER
        };

        // Row 1: Compact stats strip
        let mk = |lbl: &str, val: &str, col: Color32, sz: f32| {
            let mut j = LayoutJob::default();
            j.append(lbl, 0.0, TextFormat::simple(font_type(10.0), SUB));
            j.append(val, 0.0, TextFormat::simple(font_bold(sz), col));
            j
        };
        let mut stats = vec![
            mk("Gold ", &format!("{}g", shop.gold), GOLD, 13.0),
            mk("Lives ", &format!("{}/4", run.lives), lives_col, 11.5),
            mk("Fl ", &format!("{}/{}", shop.floor, snap.tower_height), INK, 11.5),
        ];
        if run.recoveries > 0 {
            stats.push(mk("Rec ", &format!("+{}", run.recoveries), GOOD, 11.0));
        }
        let n = stats.len();
        let col_w = w / n as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for (i, job) in stats.into_iter().enumerate() {
                let align = if i == 0 {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else if i + 1 == n {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight)
                };
                ui.allocate_ui_with_layout(vec2(col_w, 20.0), align, |ui| {
                    ui.label(job);
                });
            }
        });
        ui.add_space(3.0);
        h_divider(ui, w, LINE);
        ui.add_space(4.0);

        // Row 2: Action buttons (>= 32px tall for clean touch targets)
        let gap = 4.0;
        let btn_h = 32.0;
        let summit = shop.floor == snap.tower_height;
        let show_boss =
            !over && self.pick_mode.is_none() && !summit && snap.has_boss && shop.floor >= FLOOR_BOSS_MIN;
        let has_replay = snap.last_fight.is_some();
        let has_account = self.player.is_some();

        let mut btn_count = 2usize; // Battle/NewRun/Cancel + Crown
        if show_boss {
            btn_count += 1;
        }
        if has_replay {
            btn_count += 2; // Replay + Copy Link
        }
        if has_account {
            btn_count += 1;
        }
        let tight_bar = layout.narrow_phone && btn_count >= 5;
        let btn_f = if tight_bar { 9.5 } else if layout.narrow_phone { 10.0 } else { 11.0 };
        let each_w = ((w - gap * (btn_count - 1) as f32) / btn_count as f32).max(44.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, 0.0);
            if over {
                let job = plain_job("New Run", font_bold(btn_f), GOLD);
                if ui_btn(ui, "New Run", BtnTone::Fuse, interactive, each_w, btn_h, job).clicked() {
                    *pending_new_run = true;
                }
            } else if self.pick_mode.is_some() {
                let job = plain_job("Cancel", font_bold(btn_f), DANGER);
                if ui_btn(ui, "Cancel", BtnTone::Danger, interactive, each_w, btn_h, job).clicked() {
                    self.pick_mode = None;
                    sfx.push(Cue::Click);
                }
            } else {
                let ready = interactive && !shop.team.is_empty();
                let track_lbl = if summit { "Final Battle" } else { "Start Battle" };
                let vis_lbl = if btn_count >= 5 || (layout.narrow_phone && btn_count >= 4) {
                    if summit { "Final" } else { "Battle" }
                } else {
                    track_lbl
                };
                let job = plain_job(vis_lbl, font_bold(btn_f), GOLD);
                if ui_btn(ui, track_lbl, BtnTone::Fuse, ready, each_w, btn_h, job).clicked() {
                    *pending_battle = Some(if summit {
                        ChainFight::Champion
                    } else {
                        ChainFight::Climb
                    });
                }
                if show_boss {
                    let boss_vis = if btn_count >= 5 || (layout.narrow_phone && btn_count >= 4) {
                        "Boss"
                    } else {
                        "Boss Battle"
                    };
                    let b_job = plain_job(boss_vis, font_bold(btn_f), DANGER);
                    if ui_btn(ui, "Boss Battle", BtnTone::Danger, ready, each_w, btn_h, b_job)
                        .clicked()
                    {
                        self.boss_confirm_open = true;
                        sfx.push(Cue::Click);
                    }
                }
            }
            if let Some(ref lf) = snap.last_fight {
                let r_job = plain_job("Replay", font_bold(btn_f), GOLD);
                if ui_btn(
                    ui,
                    "Replay Last Fight",
                    BtnTone::Default,
                    interactive,
                    each_w,
                    btn_h,
                    r_job,
                )
                .clicked()
                {
                    *pending_replay = Some(lf.battle_id.clone());
                }
                let copy_job = if each_w >= 66.0 {
                    plain_job("Copy Link", font_bold(btn_f), INK)
                } else {
                    plain_job("Copy\nLink", font_bold(8.5), INK)
                };
                if ui_btn(
                    ui,
                    "Copy Link",
                    BtnTone::Default,
                    interactive,
                    each_w,
                    btn_h,
                    copy_job,
                )
                .clicked()
                {
                    online::emit_copy_replay(&lf.battle_id);
                    sfx.push(Cue::Click);
                }
            }
            let c_job = plain_job("Crown", font_bold(btn_f), GOLD_CROWN);
            if ui_btn(ui, "Crown", BtnTone::Crown, interactive, each_w, btn_h, c_job).clicked() {
                self.crown_open = true;
                online::emit_refresh_tower();
                sfx.push(Cue::Click);
            }
            if has_account {
                let a_vis = if btn_count >= 5 || (layout.narrow_phone && btn_count >= 4) {
                    "Acct"
                } else {
                    "Account"
                };
                let a_job = plain_job(a_vis, font_bold(btn_f), INK);
                if ui_btn(ui, "Account", BtnTone::Default, interactive, each_w, btn_h, a_job)
                    .clicked()
                {
                    emit_open_account();
                    sfx.push(Cue::Click);
                }
            }
        });

        if !upgrades.active.is_empty() {
            ui.add_space(2.0);
            let summary = upgrades
                .active
                .iter()
                .map(|(_, u)| format!("✦ {} (+{} {})", u.title, u.bonus_strength, u.ability.short_tag()))
                .collect::<Vec<_>>()
                .join(" · ");
            ui.add(
                egui::Label::new(RichText::new(summary).font(font_bold(9.5)).color(GOLD))
                    .truncate(),
            );
        }
        if let Some(ref err) = self.error {
            ui.label(RichText::new(err).font(font_type(10.0)).color(DANGER));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_board_main(
        &mut self,
        ui: &mut Ui,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        layout: ChainsLayout,
        avail_w: f32,
        snap: &ChainsRunSnapshot,
        upgrades: &FieldedUpgrades,
        triple_pairs: &[(usize, usize)],
        interactive: bool,
        offer_btn_rows: usize,
        has_offer_upgrade: bool,
        has_offer_match: bool,
        pending_action: &mut Option<ChainShopAction>,
        hovered_out: &mut Option<(InspectTarget, Rect)>,
        team_slot_rects: &mut Vec<(usize, Rect)>,
        sfx: &mut Vec<Cue>,
    ) {
        let shop = &snap.run.shop;
        let over = snap.run.over();

        if !over {
            self.render_offers_section(
                ui,
                tiles,
                screen,
                layout,
                avail_w,
                shop,
                upgrades,
                interactive,
                offer_btn_rows,
                has_offer_upgrade,
                has_offer_match,
                pending_action,
                hovered_out,
                sfx,
            );
        }

        self.render_team_section(
            ui,
            tiles,
            screen,
            layout,
            avail_w,
            snap,
            upgrades,
            triple_pairs,
            over,
            interactive,
            pending_action,
            hovered_out,
            team_slot_rects,
            sfx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render_offers_section(
        &mut self,
        ui: &mut Ui,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        layout: ChainsLayout,
        avail_w: f32,
        shop: &ChainShop,
        upgrades: &FieldedUpgrades,
        interactive: bool,
        offer_btn_rows: usize,
        has_offer_upgrade: bool,
        has_offer_match: bool,
        pending_action: &mut Option<ChainShopAction>,
        hovered_out: &mut Option<(InspectTarget, Rect)>,
        sfx: &mut Vec<Cue>,
    ) {
        let offer_count = shop.offers.len().max(1);
        let gap = layout.offers_gap;
        let card_w = layout.offer_card_width(avail_w, offer_count);
        let total_w = card_w * offer_count as f32 + gap * offer_count.saturating_sub(1) as f32;
        let needs_scroll = total_w > avail_w + 1.0;

        // Offers header bar: Shop | Reroll Xg | Uniform draw info
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("Shop").font(font_bold(14.0)).color(INK));
            if layout.phone && needs_scroll {
                ui.label(
                    RichText::new(format!("Swipe ({offer_count} offers) →"))
                        .font(font_type(9.5))
                        .color(SUB),
                );
            }
            ui.add_space(8.0);
            let reroll_price = shop.reroll_price();
            let reroll_key = format!("Reroll {reroll_price}g");
            let reroll_job = priced_job("Reroll ", &format!("{reroll_price}g"), layout.btn_font, INK);
            let can_reroll = interactive && self.pick_mode.is_none() && shop.gold >= reroll_price;
            let reroll_w = if layout.narrow_phone { 94.0 } else { 114.0 };
            if ui_btn(ui, &reroll_key, BtnTone::Default, can_reroll, reroll_w, 26.0, reroll_job)
                .clicked()
            {
                self.offers_scroll_key = None;
                *pending_action = Some(ChainShopAction::Reroll);
                sfx.push(Cue::Reroll);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !layout.phone {
                    ui.label(
                        RichText::new("Uniform · tap card for details")
                            .font(font_type(10.5))
                            .color(SUB),
                    );
                }
            });
        });
        ui.add_space(layout.section_gap);

        // Uniform shell height across all offers in this row so buttons align horizontally
        let port_side = layout.offer_port.min((card_w - 16.0).max(54.0));
        let target_shell_h = 28.0
            + port_side
            + 8.0
            + (if layout.phone || layout.compact_v { 48.0 } else { 54.0 })
            + if has_offer_upgrade {
                if layout.phone { 28.0 } else { 18.0 }
            } else {
                0.0
            }
            + if has_offer_match {
                if layout.phone { 24.0 } else { 18.0 }
            } else {
                0.0
            };

        let bucket = if layout.narrow_phone { 0 } else if layout.phone { 1 } else { 2 };
        let skey = (shop.floor, offer_count, bucket);
        if self.offers_scroll_key != Some(skey) {
            self.offers_scroll_key = Some(skey);
            self.offers_scroll_init = 2;
        }
        let init_right = self.offers_scroll_init > 0;
        if self.offers_scroll_init > 0 {
            self.offers_scroll_init -= 1;
        }

        let mut scroll = ScrollArea::horizontal()
            .id_salt("chains_offers_row")
            .auto_shrink([false, true])
            .scroll_bar_visibility(if needs_scroll {
                ScrollBarVisibility::VisibleWhenNeeded
            } else {
                ScrollBarVisibility::AlwaysHidden
            })
            .scroll_source(if needs_scroll && interactive && self.drag.is_none() {
                egui::scroll_area::ScrollSource::ALL
            } else {
                egui::scroll_area::ScrollSource::NONE
            });
        if needs_scroll && init_right {
            scroll = scroll.horizontal_scroll_offset((total_w - avail_w).max(0.0));
        }

        scroll.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                // Display offer 0 on the right (matching approved Arena layout)
                for offer_idx in (0..shop.offers.len()).rev() {
                    ui.allocate_ui_with_layout(
                        vec2(card_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(card_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, layout.btn_gap);

                            let Some(offer) = &shop.offers[offer_idx] else {
                                let (sold_rect, _) = ui.allocate_exact_size(
                                    vec2(card_w, target_shell_h),
                                    Sense::hover(),
                                );
                                paint_dashed_rect(ui.painter(), sold_rect, 1.0, LINE_SOLD, 6.0, 4.0);
                                ui.painter().text(
                                    sold_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "Sold",
                                    font_type(11.5),
                                    MUTED,
                                );
                                let rows = offer_btn_rows.max(1) as f32;
                                ui.add_space(layout.btn_h * rows + layout.btn_gap * (rows - 1.0));
                                return;
                            };

                            let h = &offer.hero;
                            let ab_col = rgb32(h.ability.srgb());
                            let matching_targets: Vec<usize> = shop
                                .team
                                .iter()
                                .enumerate()
                                .filter(|(_, u)| u.can_accept_single_stack(h))
                                .map(|(idx, _)| idx)
                                .collect();
                            let shell_id = ui.make_persistent_id(("chains_offer", offer_idx));
                            let was_hovered = interactive
                                && ui.ctx().data(|d| d.get_temp::<bool>(shell_id).unwrap_or(false));
                            let border_col = if offer.frozen {
                                BTN_ICE_BORDER
                            } else {
                                mix_color(ab_col, LINE, 0.45)
                            };

                            // Keep stroke width constant (1.0) so hovering NEVER changes card layout size
                            // or triggers a horizontal scrollbar; paint hover highlight inside the rect.
                            let shell = egui::Frame::NONE
                                .fill(BG_PANEL)
                                .stroke(Stroke::new(1.0, if was_hovered { GOLD } else { border_col }))
                                .corner_radius(CornerRadius::same(7))
                                .show(ui, |ui| {
                                    ui.set_width((card_w - 2.0).max(80.0));
                                    ui.set_min_height(target_shell_h);
                                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

                                    // Header: Hero Name + Ability short tag
                                    let title_resp = egui::Frame::NONE
                                        .fill(BG_TITLE)
                                        .corner_radius(CornerRadius {
                                            nw: 6,
                                            ne: 6,
                                            sw: 0,
                                            se: 0,
                                        })
                                        .inner_margin(egui::Margin::symmetric(6, 4))
                                        .show(ui, |ui| {
                                            ui.set_width((card_w - 14.0).max(68.0));
                                            ui.horizontal(|ui| {
                                                let nj = hero_name_job(h, font_merri(layout.title_font), card_w - 52.0);
                                                ui.add(egui::Label::new(nj).truncate());
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(
                                                        RichText::new(h.ability.short_tag())
                                                            .font(font_bold(10.0))
                                                            .color(ab_col),
                                                    );
                                                });
                                            });
                                        })
                                        .response;
                                    ui.painter().line_segment(
                                        [
                                            pos2(title_resp.rect.left(), title_resp.rect.bottom()),
                                            pos2(title_resp.rect.right(), title_resp.rect.bottom()),
                                        ],
                                        Stroke::new(1.0, LINE_TITLE),
                                    );

                                    // Portrait
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        let left_sp = ((card_w - 2.0 - port_side) * 0.5).max(0.0);
                                        ui.add_space(left_sp);
                                        paint_chain_portrait(
                                            ui,
                                            tiles,
                                            screen,
                                            std::slice::from_ref(&h.portrait),
                                            h.tier,
                                            h.power,
                                            h.health,
                                            &h.strength.to_string(),
                                            ab_col,
                                            ab_col,
                                            port_side,
                                        );
                                    });
                                    ui.add_space(4.0);

                                    // Simplified 2-row Ability Block (Condition + Standalone Action)
                                    let ab_frame = egui::Frame::NONE
                                        .fill(BG_ABILITY)
                                        .corner_radius(CornerRadius {
                                            nw: 0,
                                            ne: 0,
                                            sw: 6,
                                            se: 6,
                                        })
                                        .inner_margin(egui::Margin::symmetric(6, 5))
                                        .show(ui, |ui| {
                                            let inner_w = (card_w - 14.0).max(68.0);
                                            ui.set_width(inner_w);
                                            let min_ab_h = (target_shell_h
                                                - title_resp.rect.height()
                                                - port_side
                                                - 18.0)
                                                .max(46.0);
                                            ui.set_min_height(min_ab_h);
                                            ui.spacing_mut().item_spacing = vec2(0.0, 3.0);

                                            // 1. Human-readable Casting Condition (Amber trigger → Sky target)
                                            paint_accent_row(ui, AMBER, inner_w, |ui| {
                                                let cond_job = condition_rich_job(
                                                    h.condition,
                                                    layout.body_font,
                                                    inner_w - 8.0,
                                                );
                                                ui.add(egui::Label::new(cond_job).truncate());
                                            });

                                            // 2. Standalone Ability + Action
                                            let bonus = upgrades.bonus_for(h.ability);
                                            paint_accent_row(ui, ab_col, inner_w, |ui| {
                                                let mut ab_job = LayoutJob::default();
                                                ab_job.append(
                                                    &format!("{} {}", h.ability.name(), h.strength),
                                                    0.0,
                                                    TextFormat::simple(font_bold(layout.body_font), ab_col),
                                                );
                                                if bonus > 0 {
                                                    ab_job.append(
                                                        &format!(" (+{bonus}✦)"),
                                                        0.0,
                                                        TextFormat::simple(font_bold(layout.body_font - 0.5), GOLD),
                                                    );
                                                }
                                                ui.add(egui::Label::new(ab_job).truncate());
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(ability_action_short(
                                                            h.ability,
                                                            h.strength.saturating_add(bonus),
                                                        ))
                                                        .font(font_type((layout.body_font - 1.0).max(9.0)))
                                                        .color(INK),
                                                    )
                                                    .truncate(),
                                                );
                                            });

                                            // Fielded Team Upgrade badge (if donor)
                                            if let Some(ref up) = h.upgrade {
                                                let up_txt = if layout.phone {
                                                    format!("✦ {} · fielded", up.title)
                                                } else {
                                                    format!("✦ {} (while fielded)", up.title)
                                                };
                                                let up_lbl = egui::Label::new(
                                                    RichText::new(up_txt)
                                                        .font(font_bold((layout.body_font - 1.0).max(8.8)))
                                                        .color(GOLD),
                                                );
                                                if layout.phone {
                                                    ui.add(up_lbl.wrap());
                                                } else {
                                                    ui.add(up_lbl.truncate());
                                                }
                                            }

                                            // Exact Stack / +X XP carry preview when matching a team unit
                                            if let Some(&first_idx) = matching_targets.first() {
                                                let hint = if matching_targets.len() > 1 {
                                                    format!("Matches {} team units", matching_targets.len())
                                                } else {
                                                    let dst = &shop.team[first_idx];
                                                    if let Some(xp_prev) = preview_xp_carry(dst, h.ability, h.strength) {
                                                        xp_prev.compact_label()
                                                    } else {
                                                        let next = (dst.copies + 1).min(3);
                                                        if next == 3 {
                                                            format!("→ {} {}/3→3/3 ★", dst.display_name(), dst.copies)
                                                        } else {
                                                            format!("→ {} {}/3→{}/3", dst.display_name(), dst.copies, next)
                                                        }
                                                    }
                                                };
                                                let hint_col = if h.upgrade.is_some() { AMBER } else { GOOD };
                                                let suffix = if h.upgrade.is_some() {
                                                    if layout.phone { " · no ✦ bonus" } else { " (won't transfer ✦)" }
                                                } else {
                                                    ""
                                                };
                                                let hint_lbl = egui::Label::new(
                                                    RichText::new(format!("{hint}{suffix}"))
                                                        .font(font_bold((layout.body_font - 1.2).max(8.5)))
                                                        .color(hint_col),
                                                );
                                                if layout.phone {
                                                    ui.add(hint_lbl.wrap());
                                                } else {
                                                    ui.add(hint_lbl.truncate());
                                                }
                                            }
                                        })
                                        .response;
                                    ui.painter().line_segment(
                                        [
                                            pos2(ab_frame.rect.left(), ab_frame.rect.top()),
                                            pos2(ab_frame.rect.right(), ab_frame.rect.top()),
                                        ],
                                        Stroke::new(1.0, LINE_ABILITY),
                                    );
                                })
                                .response;

                            if was_hovered || offer.frozen {
                                ui.painter().rect_stroke(
                                    shell.rect,
                                    CornerRadius::same(7),
                                    Stroke::new(1.5, if was_hovered { GOLD } else { BTN_ICE_BORDER }),
                                    StrokeKind::Inside,
                                );
                            }
                            let click_resp = ui.interact(
                                shell.rect,
                                shell_id.with("click"),
                                if interactive { Sense::click() } else { Sense::hover() },
                            );
                            let hovered_now = interactive && click_resp.hovered();
                            ui.ctx().data_mut(|d| d.insert_temp(shell_id, hovered_now));
                            if hovered_now {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                *hovered_out = Some((InspectTarget::Offer(offer_idx), shell.rect));
                            }
                            if interactive && click_resp.clicked() && self.pick_mode.is_none() {
                                self.inspect = Some(InspectTarget::Offer(offer_idx));
                                sfx.push(Cue::Click);
                            }

                            // Row 1: Buy + Freeze side-by-side (saves a full row on phone & eliminates gaps)
                            let buy_cost = shop.economy.buy_price(h.tier);
                            let buy_key = format!("Buy {buy_cost}g");
                            let buy_job = priced_job("Buy ", &format!("{buy_cost}g"), layout.btn_font, INK);
                            let can_buy = interactive
                                && self.pick_mode.is_none()
                                && shop.gold >= buy_cost;
                            let freeze_lbl = if offer.frozen { "Unfreeze" } else { "Freeze" };
                            let frz_job = plain_job(
                                freeze_lbl,
                                font_type(layout.btn_font - 0.5),
                                if offer.frozen { Color32::from_rgb(0xA7, 0xD8, 0xFF) } else { SUB },
                            );
                            let btn_gap_x = 4.0;
                            let buy_w = ((card_w - btn_gap_x) * 0.54).floor().max(64.0);
                            let frz_w = (card_w - btn_gap_x - buy_w).max(52.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(btn_gap_x, 0.0);
                                if ui_btn(ui, &buy_key, BtnTone::Default, can_buy, buy_w, layout.btn_h, buy_job)
                                    .clicked()
                                {
                                    *pending_action = Some(ChainShopAction::Buy {
                                        offer: offer_idx,
                                        stack: None,
                                    });
                                    sfx.push(Cue::Coin);
                                }
                                if ui_btn(
                                    ui,
                                    freeze_lbl,
                                    if offer.frozen { BtnTone::Ice } else { BtnTone::Flat },
                                    interactive && self.pick_mode.is_none(),
                                    frz_w,
                                    layout.btn_h,
                                    frz_job,
                                )
                                .clicked()
                                {
                                    *pending_action = Some(ChainShopAction::Freeze { offer: offer_idx });
                                    sfx.push(Cue::Click);
                                }
                            });

                            // Row 2: Stack / +X XP carry button when matching team unit(s) exist
                            if !matching_targets.is_empty() {
                                let stack_cost = shop.economy.stack_price(h.tier);
                                let is_picking_this = self.pick_mode == Some(PickMode::StackOffer(offer_idx));
                                if is_picking_this {
                                    let job = plain_job("Cancel", font_bold(layout.btn_font), DANGER);
                                    if ui_btn(ui, "Cancel", BtnTone::Danger, interactive, card_w, layout.btn_h, job)
                                        .clicked()
                                    {
                                        self.pick_mode = None;
                                        sfx.push(Cue::Click);
                                    }
                                } else {
                                    let first_target = &shop.team[matching_targets[0]];
                                    let all_fused = matching_targets.iter().all(|&t| shop.team[t].is_fused());
                                    let (track_key, btn_prefix) = if matching_targets.len() == 1 && first_target.is_fused()
                                        || all_fused
                                    {
                                        (
                                            format!("+{} XP {}g", h.strength, stack_cost),
                                            format!("+{} XP ", h.strength),
                                        )
                                    } else {
                                        (format!("Stack {stack_cost}g"), "Stack ".to_owned())
                                    };
                                    let job = priced_job(&btn_prefix, &format!("{stack_cost}g"), layout.btn_font, GOOD);
                                    let can_stack = interactive
                                        && self.pick_mode.is_none()
                                        && shop.gold >= stack_cost;
                                    if ui_btn(
                                        ui,
                                        &track_key,
                                        BtnTone::Stack,
                                        can_stack,
                                        card_w,
                                        layout.btn_h,
                                        job,
                                    )
                                    .clicked()
                                    {
                                        if matching_targets.len() == 1 {
                                            *pending_action = Some(ChainShopAction::Buy {
                                                offer: offer_idx,
                                                stack: Some(matching_targets[0]),
                                            });
                                            sfx.push(Cue::Merge);
                                        } else {
                                            self.pick_mode = Some(PickMode::StackOffer(offer_idx));
                                            sfx.push(Cue::Click);
                                        }
                                    }
                                }
                            } else if offer_btn_rows >= 2 {
                                ui.add_space(layout.btn_h);
                            }
                        },
                    );
                }
            });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_team_section(
        &mut self,
        ui: &mut Ui,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        layout: ChainsLayout,
        avail_w: f32,
        snap: &ChainsRunSnapshot,
        upgrades: &FieldedUpgrades,
        triple_pairs: &[(usize, usize)],
        over: bool,
        interactive: bool,
        pending_action: &mut Option<ChainShopAction>,
        hovered_out: &mut Option<(InspectTarget, Rect)>,
        team_slot_rects: &mut Vec<(usize, Rect)>,
        sfx: &mut Vec<Cue>,
    ) {
        let shop = &snap.run.shop;
        let slots = shop.team.len().max(5);
        let gap = layout.team_gap;

        if over {
            let (banner_title, banner_sub, banner_col, banner_bg) = match snap.last_fight.as_ref() {
                Some(lf) if lf.kind == ChainFight::Champion && lf.outcome == arena::run::ResultKind::Win => (
                    format!("★ CROWN CLAIMED ON FLOOR {}!", lf.floor + 1),
                    format!("You defeated {} and raised the shared Tower to Floor {}!", lf.opponent_name, lf.floor + 1),
                    GOLD_CROWN,
                    Color32::from_rgb(0x28, 0x20, 0x10),
                ),
                Some(lf) if lf.kind == ChainFight::Boss && lf.outcome == arena::run::ResultKind::Win => (
                    format!("★ FLOOR {} CLAIMED!", lf.floor),
                    format!("You defeated {} — your team now defends Floor {} on the Tower!", lf.opponent_name, lf.floor),
                    GOOD,
                    Color32::from_rgb(0x13, 0x24, 0x18),
                ),
                Some(lf) if matches!(lf.kind, ChainFight::Boss | ChainFight::Champion) => (
                    format!("Floor {} Boss Run Ended", lf.floor),
                    format!("{} held Floor {}. Start a New Run or inspect/replay your final fight.", lf.opponent_name, lf.floor),
                    DANGER,
                    Color32::from_rgb(0x26, 0x14, 0x16),
                ),
                _ => (
                    format!("Run Ended on Floor {}", shop.floor),
                    "Out of lives. Start a New Run or replay your last battle.".to_owned(),
                    DANGER,
                    Color32::from_rgb(0x26, 0x14, 0x16),
                ),
            };
            egui::Frame::NONE
                .fill(banner_bg)
                .stroke(Stroke::new(1.5, banner_col))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width((avail_w - 24.0).max(180.0));
                    ui.label(RichText::new(banner_title).font(font_bold(14.0)).color(banner_col));
                    ui.label(RichText::new(banner_sub).font(font_type(11.0)).color(INK));
                });
            ui.add_space(6.0);
        }

        ui.add_space(layout.section_gap);
        h_divider(ui, avail_w, LINE_TEAM);
        ui.add_space(layout.section_gap);

        // Team header bar
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("Team").font(font_bold(14.0)).color(INK));
            let hint_sz = if layout.phone { 9.5 } else { 11.0 };
            let hint = match self.pick_mode {
                Some(PickMode::StackOffer(oi)) => {
                    let has_up = shop
                        .offers
                        .get(oi)
                        .and_then(|o| o.as_ref())
                        .is_some_and(|o| o.hero.upgrade.is_some());
                    if has_up {
                        "Pick stack target (upgrade will NOT transfer)"
                    } else {
                        "Pick stack target (keeps target stats)"
                    }
                }
                Some(PickMode::StackTeam(_)) => "Pick target unit to receive copy (upgrade not transferred)",
                Some(PickMode::FusePartner(_)) => "Pick a color-disjoint partner to preview fusion",
                None if over => "Final lineup",
                None if shop.team.is_empty() => "Buy a hero above to start",
                None if layout.phone => "Tap unit to inspect / reorder",
                None => "Drag to reorder · click to inspect",
            };
            if !layout.narrow_phone || self.pick_mode.is_some() || shop.team.is_empty() {
                let col = if self.pick_mode.is_some() { GOLD } else { SUB };
                ui.label(RichText::new(hint).font(font_type(hint_sz)).color(col));
            }
            if self.pick_mode.is_some() {
                let job = plain_job("Cancel", font_bold(10.5), DANGER);
                if ui_btn(ui, "Cancel", BtnTone::Danger, interactive, 60.0, 24.0, job).clicked() {
                    self.pick_mode = None;
                    sfx.push(Cue::Click);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !(layout.phone && self.pick_mode.is_some()) {
                    let right_text = if shop.team.len() > 5 {
                        "First 5 fight · Front →"
                    } else {
                        "Front →"
                    };
                    ui.label(
                        RichText::new(right_text)
                            .font(font_type(hint_sz))
                            .color(if shop.team.len() > 5 { GOLD } else { SUB }),
                    );
                }
            });
        });

        // Dedicated 1-line Triple Ready Fusion Strip (1-click access to every legal partner, zero card bloat)
        if !triple_pairs.is_empty() && self.pick_mode.is_none() {
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(Color32::from_rgb(0x21, 0x1B, 0x10))
                .stroke(Stroke::new(1.0, GOLD))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.set_width((avail_w - 16.0).max(180.0));
                    ScrollArea::horizontal()
                        .id_salt("chains_triple_strip")
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                                ui.label(
                                    RichText::new("★ Triple Ready:")
                                        .font(font_bold(11.0))
                                        .color(GOLD),
                                );
                                for &(left_idx, right_idx) in triple_pairs {
                                    let partner_name = shop.team[right_idx].display_name();
                                    let track_lbl = format!("Fuse with {partner_name}");
                                    let btn_w = (partner_name.len() as f32 * 7.2 + 76.0).clamp(112.0, 210.0);
                                    let job = plain_job(&track_lbl, font_bold(11.0), GOLD_FUSE);
                                    if ui_btn(
                                        ui,
                                        &track_lbl,
                                        BtnTone::Fuse,
                                        interactive,
                                        btn_w,
                                        24.0,
                                        job,
                                    )
                                    .clicked()
                                    {
                                        self.fusion_modal = Some(FusionModalState {
                                            left: left_idx,
                                            right: right_idx,
                                            keep_body: BodyChoice::Left,
                                            chain_order: ChainOrder::LeftThenRight,
                                        });
                                        sfx.push(Cue::Click);
                                    }
                                }
                            });
                        });
                });
        }
        ui.add_space(4.0);

        let slot_w = layout.team_slot_width(avail_w, slots);
        let total_w = slot_w * slots as f32 + gap * slots.saturating_sub(1) as f32;
        let needs_scroll = total_w > avail_w + 1.0;

        let bucket = if layout.narrow_phone { 0 } else if layout.phone { 1 } else { 2 };
        let skey = (shop.floor, shop.team.len(), bucket);
        if self.team_scroll_key != Some(skey) {
            self.team_scroll_key = Some(skey);
            self.team_scroll_init = 2;
        }
        let init_right = self.team_scroll_init > 0;
        if self.team_scroll_init > 0 {
            self.team_scroll_init -= 1;
        }

        let mut scroll = ScrollArea::horizontal()
            .id_salt("chains_team_row")
            .auto_shrink([false, true])
            .scroll_bar_visibility(if needs_scroll {
                ScrollBarVisibility::VisibleWhenNeeded
            } else {
                ScrollBarVisibility::AlwaysHidden
            })
            .scroll_source(if needs_scroll && interactive && self.drag.is_none() {
                egui::scroll_area::ScrollSource::ALL
            } else {
                egui::scroll_area::ScrollSource::NONE
            });
        if needs_scroll && init_right {
            scroll = scroll.horizontal_scroll_offset((total_w - avail_w).max(0.0));
        }

        // Live preview team order while dragging: shift neighbors immediately so the player
        // sees the exact resulting placement before releasing!
        let active_drag = self
            .drag
            .filter(|d| d.active && d.from < shop.team.len());
        let mut display_order: Vec<usize> = (0..shop.team.len()).collect();
        if let Some(drag) = active_drag {
            let dst = drag.hover_to.min(shop.team.len().saturating_sub(1));
            let moved = display_order.remove(drag.from);
            display_order.insert(dst, moved);
        }

        scroll.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                // Right-to-left: Front (visual slot 0) sits on the right
                for visual_pos in (0..slots).rev() {
                    ui.allocate_ui_with_layout(
                        vec2(slot_w, 0.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.set_width(slot_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 2.5);

                            let slot_lbl = if visual_pos == 0 {
                                "Front".to_owned()
                            } else if visual_pos >= 5 {
                                "Reserve".to_owned()
                            } else {
                                format!("#{}", visual_pos + 1)
                            };
                            let slot_lbl_col = if visual_pos == 0 {
                                GOLD
                            } else if visual_pos >= 5 {
                                RESERVE_TEXT
                            } else {
                                MUTED
                            };
                            ui.label(RichText::new(slot_lbl).font(font_bold(9.5)).color(slot_lbl_col));

                            let port_box = slot_w.min(layout.team_port);
                            let Some(&idx) = display_order.get(visual_pos) else {
                                let (empty_rect, _) = ui.allocate_exact_size(
                                    vec2(port_box, port_box),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(empty_rect, CornerRadius::same(4), BG_ABILITY);
                                paint_dashed_rect(ui.painter(), empty_rect, 1.0, LINE_TEAM, 5.0, 4.0);
                                return;
                            };
                            let Some(u) = shop.team.get(idx) else {
                                return;
                            };

                            // Live drop-zone placeholder for the unit currently being dragged
                            if active_drag.is_some_and(|d| d.from == idx) {
                                let (slot_rect, _) = ui.allocate_exact_size(
                                    vec2(port_box, port_box),
                                    Sense::hover(),
                                );
                                team_slot_rects.push((visual_pos, slot_rect));
                                ui.painter().rect_filled(
                                    slot_rect,
                                    CornerRadius::same(4),
                                    Color32::from_rgb(0x22, 0x1D, 0x10),
                                );
                                paint_dashed_rect(ui.painter(), slot_rect, 1.8, GOLD, 5.0, 4.0);
                                ui.painter().text(
                                    slot_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "Drop",
                                    font_bold(11.0),
                                    GOLD,
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(u.display_name())
                                            .font(font_bold(layout.body_font + 0.5))
                                            .color(with_alpha(GOLD, 0.72)),
                                    )
                                    .truncate(),
                                );
                                return;
                            }

                            let reserve = visual_pos >= 5;
                            let slot_id = ui.make_persistent_id(("chains_team_slot", idx));
                            let was_hovered = interactive
                                && active_drag.is_none()
                                && ui.ctx().data(|d| d.get_temp::<bool>(slot_id).unwrap_or(false));
                            let (slot_rect, resp) = ui.allocate_exact_size(
                                vec2(port_box, port_box),
                                if interactive && layout.phone {
                                    Sense::click()
                                } else if interactive {
                                    Sense::click_and_drag()
                                } else {
                                    Sense::hover()
                                },
                            );
                            team_slot_rects.push((visual_pos, slot_rect));

                            ui.painter().rect_filled(slot_rect, CornerRadius::same(4), BG_ABILITY);
                            let border_col = if was_hovered || u.triple_ready {
                                GOLD
                            } else if reserve {
                                RESERVE_BORDER
                            } else {
                                LINE_SLOT
                            };
                            paint_dashed_rect(
                                ui.painter(),
                                slot_rect,
                                if u.triple_ready { 1.6 } else { 1.0 },
                                border_col,
                                5.0,
                                4.0,
                            );

                            let (tl_txt, tl_ring, tl_ink) = team_top_left_orb(u);
                            let port_rect = Rect::from_center_size(
                                slot_rect.center(),
                                vec2(port_box * 0.92, port_box * 0.92),
                            );
                            paint_chain_portrait_in_rect(
                                ui,
                                tiles,
                                screen,
                                &u.portraits,
                                u.tier,
                                u.power,
                                u.health,
                                &tl_txt,
                                tl_ring,
                                tl_ink,
                                port_rect,
                                1.0,
                            );

                            let visible_slot = ui.clip_rect().intersect(slot_rect);
                            let pointer_in = interactive
                                && visible_slot.is_positive()
                                && ui.ctx().input(|inp| {
                                    inp.pointer.hover_pos().is_some_and(|p| visible_slot.contains(p))
                                });
                            let hovered_now = interactive && (resp.hovered() || pointer_in);
                            ui.ctx().data_mut(|d| d.insert_temp(slot_id, hovered_now));
                            if hovered_now {
                                ui.ctx().set_cursor_icon(if self.pick_mode.is_none() && !layout.phone {
                                    if self.drag.is_some() {
                                        CursorIcon::Grabbing
                                    } else {
                                        CursorIcon::Grab
                                    }
                                } else {
                                    CursorIcon::PointingHand
                                });
                                *hovered_out = Some((InspectTarget::Team(idx), slot_rect));
                            }
                            if interactive
                                && !over
                                && self.pick_mode.is_none()
                                && resp.drag_started()
                            {
                                self.drag = Some(DragState {
                                    from: idx,
                                    hover_to: idx,
                                    origin: slot_rect.center(),
                                    active: false,
                                });
                            }
                            if interactive
                                && resp.clicked()
                                && self.pick_mode.is_none()
                                && self.drag.is_none_or(|d| !d.active)
                            {
                                self.inspect = Some(InspectTarget::Team(idx));
                                sfx.push(Cue::Click);
                            }

                            // Unit name (multicolor for fused)
                            let name_job = unit_name_job(u, font_bold(layout.body_font + 0.5), slot_w);
                            ui.add(egui::Label::new(name_job).truncate());

                            // Copy count pips OR Fused L/XP chain summary
                            let mut meta_job = LayoutJob::default();
                            if u.is_fused() {
                                for (li, link) in u.chain.iter().enumerate() {
                                    if li > 0 {
                                        meta_job.append("→", 0.0, TextFormat::simple(font_bold(9.5), SUB));
                                    }
                                    let bonus = if reserve { 0 } else { upgrades.bonus_for(link.ability) };
                                    let txt = if link.xp > 0 {
                                        format!("{} {}({}/{})", link.ability.short_tag(), link.level, link.xp, link.level)
                                    } else if bonus > 0 {
                                        format!("{} {}+{}", link.ability.short_tag(), link.level, bonus)
                                    } else {
                                        format!("{} {}", link.ability.short_tag(), link.level)
                                    };
                                    meta_job.append(
                                        &txt,
                                        0.0,
                                        TextFormat::simple(font_bold(9.5), rgb32(link.ability.srgb())),
                                    );
                                }
                            } else {
                                let link = &u.chain[0];
                                let col = rgb32(link.ability.srgb());
                                let pips = match u.copies {
                                    3 => "★★★",
                                    2 => "●●○",
                                    _ => "●○○",
                                };
                                meta_job.append(
                                    pips,
                                    0.0,
                                    TextFormat::simple(
                                        font_bold(9.5),
                                        if u.triple_ready { GOLD } else { col },
                                    ),
                                );
                                meta_job.append(
                                    &format!(" {} {}", link.ability.short_tag(), link.level),
                                    0.0,
                                    TextFormat::simple(font_bold(9.5), col),
                                );
                            }
                            ui.add(egui::Label::new(meta_job).truncate());

                            // Compact color-coded casting condition line (wrap cleanly on phone)
                            let cond_sz = if layout.phone { 9.5 } else { 9.0 };
                            let cond_lbl = egui::Label::new(condition_rich_job(
                                u.condition,
                                cond_sz,
                                slot_w,
                            ));
                            if layout.phone {
                                ui.add(cond_lbl.wrap());
                            } else {
                                ui.add(cond_lbl.truncate());
                            }

                            // Fielded team-wide upgrade badge
                            if let Some(up) = u.upgrades.first() {
                                let badge = if reserve {
                                    format!("✦ {} (bench)", up.title)
                                } else {
                                    format!("✦ {}", up.title)
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(badge)
                                            .font(font_bold(9.0))
                                            .color(if reserve { MUTED } else { GOLD }),
                                    )
                                    .truncate(),
                                );
                            }

                            if over {
                                return;
                            }

                            // Team card buttons
                            match self.pick_mode {
                                None => {
                                    let sell_lbl = format!("Sell +{}g", shop.economy.sell_refund);
                                    let sell_job = priced_job(
                                        "Sell ",
                                        &format!("+{}g", shop.economy.sell_refund),
                                        layout.btn_font - 0.5,
                                        INK,
                                    );
                                    let can_sell = interactive && shop.team.len() > 1;
                                    if ui_btn(
                                        ui,
                                        &sell_lbl,
                                        BtnTone::Flat,
                                        can_sell,
                                        slot_w,
                                        layout.btn_h - 2.0,
                                        sell_job,
                                    )
                                    .clicked()
                                    {
                                        *pending_action = Some(ChainShopAction::Sell { unit: idx });
                                        sfx.push(Cue::Sell);
                                    }

                                    let stack_targets: Vec<usize> = shop
                                        .team
                                        .iter()
                                        .enumerate()
                                        .filter(|&(j, dst)| j != idx && dst.can_accept_team_stack(u))
                                        .map(|(j, _)| j)
                                        .collect();
                                    if !stack_targets.is_empty() {
                                        let st_job = plain_job("Stack", font_bold(layout.btn_font - 0.5), GOOD);
                                        if ui_btn(
                                            ui,
                                            "Stack",
                                            BtnTone::Stack,
                                            interactive,
                                            slot_w,
                                            layout.btn_h - 2.0,
                                            st_job,
                                        )
                                        .clicked()
                                        {
                                            if stack_targets.len() == 1 {
                                                *pending_action = Some(ChainShopAction::StackTeam {
                                                    from: idx,
                                                    to: stack_targets[0],
                                                });
                                                sfx.push(Cue::Merge);
                                            } else {
                                                self.pick_mode = Some(PickMode::StackTeam(idx));
                                                sfx.push(Cue::Click);
                                            }
                                        }
                                    }
                                }
                                Some(PickMode::StackOffer(offer_idx)) => {
                                    if let Some(Some(offer)) = shop.offers.get(offer_idx)
                                        && u.can_accept_single_stack(&offer.hero)
                                    {
                                        let preview_lbl = if let Some(xp) =
                                            preview_xp_carry(u, offer.hero.ability, offer.hero.strength)
                                        {
                                            if xp.after_xp == 0 {
                                                format!("+{} XP → L{}", xp.gain_xp, xp.after_level)
                                            } else {
                                                format!(
                                                    "+{} XP → L{} ({}/{})",
                                                    xp.gain_xp, xp.after_level, xp.after_xp, xp.after_level
                                                )
                                            }
                                        } else {
                                            format!("→ {}/3", (u.copies + 1).min(3))
                                        };
                                        let job = plain_job(&preview_lbl, font_bold(10.0), GOOD);
                                        if ui_btn(
                                            ui,
                                            &format!("Stack onto {}", u.display_name()),
                                            BtnTone::Stack,
                                            interactive,
                                            slot_w,
                                            layout.btn_h,
                                            job,
                                        )
                                        .clicked()
                                        {
                                            *pending_action = Some(ChainShopAction::Buy {
                                                offer: offer_idx,
                                                stack: Some(idx),
                                            });
                                            sfx.push(Cue::Merge);
                                        }
                                    }
                                }
                                Some(PickMode::StackTeam(from_idx)) => {
                                    if from_idx == idx {
                                        let job = plain_job("Cancel", font_bold(10.5), DANGER);
                                        if ui_btn(ui, "Cancel", BtnTone::Danger, interactive, slot_w, layout.btn_h, job)
                                            .clicked()
                                        {
                                            self.pick_mode = None;
                                        }
                                    } else if let Some(src) = shop.team.get(from_idx)
                                        && u.can_accept_team_stack(src)
                                    {
                                        let lbl = if let Some(col) = src.single_color()
                                            && let Some(xp) = preview_xp_carry(u, col, src.printed_strength)
                                        {
                                            if xp.after_xp == 0 {
                                                format!("+{} XP → L{}", xp.gain_xp, xp.after_level)
                                            } else {
                                                format!(
                                                    "+{} XP → L{} ({}/{})",
                                                    xp.gain_xp, xp.after_level, xp.after_xp, xp.after_level
                                                )
                                            }
                                        } else {
                                            format!("→ {}/3", (u.copies + 1).min(3))
                                        };
                                        let job = plain_job(&lbl, font_bold(10.0), GOOD);
                                        if ui_btn(
                                            ui,
                                            &format!("Stack onto {}", u.display_name()),
                                            BtnTone::Stack,
                                            interactive,
                                            slot_w,
                                            layout.btn_h,
                                            job,
                                        )
                                        .clicked()
                                        {
                                            *pending_action = Some(ChainShopAction::StackTeam {
                                                from: from_idx,
                                                to: idx,
                                            });
                                            sfx.push(Cue::Merge);
                                        }
                                    }
                                }
                                Some(PickMode::FusePartner(first_idx)) => {
                                    if first_idx == idx {
                                        let job = plain_job("Cancel", font_bold(10.5), DANGER);
                                        if ui_btn(ui, "Cancel", BtnTone::Danger, interactive, slot_w, layout.btn_h, job)
                                            .clicked()
                                        {
                                            self.pick_mode = None;
                                        }
                                    } else if let Some(first_u) = shop.team.get(first_idx)
                                        && ChainUnit::can_fuse(first_u, u)
                                    {
                                        let job = plain_job("Choose", font_bold(10.5), GOLD_FUSE);
                                        if ui_btn(
                                            ui,
                                            &format!("Fuse with {}", u.display_name()),
                                            BtnTone::Fuse,
                                            interactive,
                                            slot_w,
                                            layout.btn_h,
                                            job,
                                        )
                                        .clicked()
                                        {
                                            self.pick_mode = None;
                                            self.fusion_modal = Some(FusionModalState {
                                                left: first_idx,
                                                right: idx,
                                                keep_body: BodyChoice::Left,
                                                chain_order: ChainOrder::LeftThenRight,
                                            });
                                            sfx.push(Cue::Click);
                                        }
                                    }
                                }
                            }
                        },
                    );
                }
            });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_hover_peek(
        &self,
        ctx: &egui::Context,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        snap: &ChainsRunSnapshot,
        upgrades: &FieldedUpgrades,
        target: InspectTarget,
        anchor: Rect,
    ) -> Vec<Rect> {
        let shop = &snap.run.shop;
        let screen_rect = ctx.content_rect();
        let Some(unit) = (match target {
            InspectTarget::Offer(i) => shop
                .offers
                .get(i)
                .and_then(|o| o.as_ref())
                .map(|o| ChainUnit::from_hero(&o.hero)),
            InspectTarget::Team(i) => shop.team.get(i).cloned(),
            InspectTarget::Crown(i) => self
                .tower
                .as_ref()
                .and_then(|t| t.crown.team.get(i).cloned()),
        }) else {
            return Vec::new();
        };
        let is_reserve = matches!(target, InspectTarget::Team(i) if i >= 5);
        let tokens = summon_tokens_for_unit(&unit, upgrades, is_reserve);

        let peek_w = 276.0_f32.min(screen_rect.width() - 24.0);
        let side_w = 178.0_f32;
        let gap = 8.0_f32;
        let has_side = !tokens.is_empty();
        let total_w = if has_side {
            peek_w + gap + side_w
        } else {
            peek_w
        };
        let fits_right = anchor.right() + 10.0 + total_w <= screen_rect.right() - 8.0;
        let fits_left = anchor.left() - 10.0 - total_w >= screen_rect.left() + 8.0;
        let (main_x, side_x) = if fits_right {
            (anchor.right() + 10.0, anchor.right() + 10.0 + peek_w + gap)
        } else if fits_left {
            let mx = anchor.left() - 10.0 - peek_w;
            (mx, mx - gap - side_w)
        } else if anchor.right() + 10.0 + peek_w <= screen_rect.right() - 8.0 {
            let mx = anchor.right() + 10.0;
            let sx = (mx - gap - side_w).max(8.0);
            (mx, sx)
        } else {
            let mx = (anchor.left() - 10.0 - peek_w).max(8.0);
            let sx = (mx + peek_w + gap).min(screen_rect.right() - side_w - 8.0);
            (mx, sx)
        };
        let y = anchor
            .top()
            .clamp(8.0, (screen_rect.bottom() - 260.0).max(8.0));

        let mut rects = Vec::new();
        let resp = egui::Area::new(Id::new("chains_hover_peek"))
            .order(Order::Tooltip)
            .interactable(false)
            .fixed_pos(pos2(main_x, y))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(BG_DETAIL)
                    .stroke(Stroke::new(1.2, GOLD))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_width(peek_w - 20.0);
                        paint_unit_detail_body(
                            ui,
                            &unit,
                            upgrades,
                            is_reserve,
                            11.5,
                        );
                    });
            });
        rects.push(resp.response.rect);

        if has_side {
            let side_resp = egui::Area::new(Id::new("chains_hover_token_side"))
                .order(Order::Tooltip)
                .interactable(false)
                .fixed_pos(pos2(side_x, y))
                .show(ctx, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
                        for tok in &tokens {
                            paint_token_side_card(ui, tiles, screen, tok, side_w, 10.5);
                        }
                    });
                });
            rects.push(side_resp.response.rect);
        }
        rects
    }

    #[allow(clippy::too_many_arguments)]
    fn render_inspect_modal(
        &mut self,
        ctx: &egui::Context,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        snap: &ChainsRunSnapshot,
        upgrades: &FieldedUpgrades,
        target: InspectTarget,
        pending_action: &mut Option<ChainShopAction>,
        sfx: &mut Vec<Cue>,
    ) -> Option<Rect> {
        let shop = &snap.run.shop;
        let unit = match target {
            InspectTarget::Offer(i) => ChainUnit::from_hero(&shop.offers.get(i)?.as_ref()?.hero),
            InspectTarget::Team(i) => shop.team.get(i)?.clone(),
            InspectTarget::Crown(i) => self.tower.as_ref()?.crown.team.get(i)?.clone(),
        };
        let is_reserve = matches!(target, InspectTarget::Team(i) if i >= 5);
        let tokens = summon_tokens_for_unit(&unit, upgrades, is_reserve);

        let phone = screen.x <= 680.0;
        let screen_rect = ctx.content_rect();
        let dialog_w = (screen.x - if phone { 16.0 } else { 48.0 }).min(520.0);
        let top_y = if phone { 16.0 } else { 36.0 };
        let mut close_now = false;
        let mut inner_rect = Rect::NOTHING;

        egui::Area::new(Id::new("chains_inspect_modal"))
            .order(Order::Foreground)
            .movable(false)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen_rect.size());
                ui.set_max_size(screen_rect.size());
                ScrollArea::vertical()
                    .id_salt("chains_inspect_scroll")
                    .max_height(screen_rect.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(top_y);
                        let side_pad = ((screen_rect.width() - dialog_w) * 0.5).max(4.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(side_pad);
                            let col = ui.allocate_ui_with_layout(
                                vec2(dialog_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    egui::Frame::NONE
                                        .fill(BG_DIALOG)
                                        .stroke(Stroke::new(1.5, GOLD))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(12.0)
                                        .show(ui, |ui| {
                                            ui.set_width((dialog_w - 24.0).max(240.0));
                                let w = ui.available_width();
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(match target {
                                            InspectTarget::Offer(_) => "Shop Offer",
                                            InspectTarget::Team(0) => "Team Unit · Front",
                                            InspectTarget::Team(i) if i >= 5 => "Team Unit · Reserve",
                                            InspectTarget::Team(i) => {
                                                // Match formatting without leaking temp borrow
                                                if i == 1 { "Team Unit · Slot 2" } else { "Team Unit" }
                                            }
                                            InspectTarget::Crown(_) => "Champion Unit",
                                        })
                                        .font(font_bold(13.5))
                                        .color(GOLD_HEAD),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let job = plain_job("Close", font_bold(11.5), INK);
                                        if ui_btn(ui, "Close", BtnTone::Default, true, 64.0, 28.0, job).clicked() {
                                            close_now = true;
                                        }
                                    });
                                });
                                ui.add_space(8.0);

                                // Portrait + unit detail side-by-side (or stacked on narrow phone)
                                let port_s = if phone { 86.0 } else { 108.0 };
                                let (tl_txt, tl_ring, tl_ink) = match target {
                                    InspectTarget::Offer(_) => {
                                        let ab_col = rgb32(unit.chain[0].ability.srgb());
                                        (unit.chain[0].level.to_string(), ab_col, ab_col)
                                    }
                                    _ => team_top_left_orb(&unit),
                                };
                                ui.horizontal_top(|ui| {
                                    paint_chain_portrait(
                                        ui,
                                        tiles,
                                        screen,
                                        &unit.portraits,
                                        unit.tier,
                                        unit.power,
                                        unit.health,
                                        &tl_txt,
                                        tl_ring,
                                        tl_ink,
                                        port_s,
                                    );
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| {
                                        ui.set_width((w - port_s - 12.0).max(130.0));
                                        paint_unit_detail_body(
                                            ui,
                                            &unit,
                                            upgrades,
                                            is_reserve,
                                            if phone { 11.0 } else { 12.0 },
                                        );
                                    });
                                });

                                if !tokens.is_empty() {
                                    ui.add_space(8.0);
                                    h_divider(ui, w, LINE);
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                                        for tok in &tokens {
                                            paint_token_side_card(
                                                ui,
                                                tiles,
                                                screen,
                                                tok,
                                                w.min(220.0),
                                                if phone { 10.0 } else { 10.5 },
                                            );
                                        }
                                    });
                                }

                                // Position reorder & quick actions for owned team units
                                if let InspectTarget::Team(idx) = target
                                    && !snap.run.over()
                                {
                                    ui.add_space(10.0);
                                    h_divider(ui, w, LINE);
                                    ui.add_space(8.0);
                                    let half = ((w - 6.0) * 0.5).max(90.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                                        let back_job = plain_job("← Back", font_bold(12.0), INK);
                                        if ui_btn(
                                            ui,
                                            "← Back",
                                            BtnTone::Default,
                                            idx + 1 < shop.team.len(),
                                            half,
                                            30.0,
                                            back_job,
                                        )
                                        .clicked()
                                        {
                                            *pending_action = Some(ChainShopAction::Reorder {
                                                from: idx,
                                                to: idx + 1,
                                            });
                                            self.inspect = Some(InspectTarget::Team(idx + 1));
                                            sfx.push(Cue::MoveLeft);
                                        }
                                        let front_job = plain_job("Front →", font_bold(12.0), INK);
                                        if ui_btn(
                                            ui,
                                            "Front →",
                                            BtnTone::Default,
                                            idx > 0,
                                            half,
                                            30.0,
                                            front_job,
                                        )
                                        .clicked()
                                        {
                                            *pending_action = Some(ChainShopAction::Reorder {
                                                from: idx,
                                                to: idx - 1,
                                            });
                                            self.inspect = Some(InspectTarget::Team(idx - 1));
                                            sfx.push(Cue::MoveRight);
                                        }
                                    });
                                }
                                        });
                                },
                            );
                            inner_rect = col.response.rect;
                        });
                        ui.add_space(top_y);
                    });
            });

        if close_now {
            self.inspect = None;
            sfx.push(Cue::Click);
        }
        Some(inner_rect)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_fusion_modal(
        &mut self,
        ctx: &egui::Context,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        shop: &ChainShop,
        upgrades: &FieldedUpgrades,
        pending_action: &mut Option<ChainShopAction>,
        sfx: &mut Vec<Cue>,
    ) -> Option<Rect> {
        let mut modal = self.fusion_modal?;
        let Some(left) = shop.team.get(modal.left) else {
            self.fusion_modal = None;
            return None;
        };
        let Some(right) = shop.team.get(modal.right) else {
            self.fusion_modal = None;
            return None;
        };
        let Ok(preview) = ChainUnit::preview_fusion(left, right, modal.keep_body) else {
            self.fusion_modal = None;
            return None;
        };

        let phone = screen.x <= 680.0;
        let narrow = screen.x <= 460.0;
        let modal_w = (screen.x - if phone { 12.0 } else { 36.0 }).min(860.0);
        let top_y = if phone { 10.0 } else { 22.0 };
        let inner_pad = if phone { 9.0 } else { 14.0 };
        let mut close_modal = false;
        let mut commit_choice: Option<ChainFusionChoice> = None;
        let mut inner_rect = Rect::NOTHING;

        // Build effective upgrades list including both fusion parents so step previews reflect retained upgrades
        let mut modal_upgrades = upgrades.clone();
        for up in &preview.retained_upgrades {
            if !modal_upgrades.active.iter().any(|(_, existing)| existing.id == up.id) {
                modal_upgrades.active.push(("Fused".into(), up.clone()));
                *modal_upgrades.bonus_by_ability.entry(up.ability).or_insert(0) += up.bonus_strength;
            }
        }

        let screen_rect = ctx.content_rect();
        egui::Area::new(Id::new("chains_fusion_modal"))
            .order(Order::Foreground)
            .movable(false)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen_rect.size());
                ui.set_max_size(screen_rect.size());
                ScrollArea::vertical()
                    .id_salt("chains_fusion_scroll")
                    .max_height(screen_rect.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(top_y);
                        let side_pad = ((screen_rect.width() - modal_w) * 0.5).max(4.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(side_pad);
                            let col = ui.allocate_ui_with_layout(
                                vec2(modal_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    egui::Frame::NONE
                                        .fill(BG_DIALOG)
                                        .stroke(Stroke::new(1.5, GOLD))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(inner_pad)
                                        .show(ui, |ui| {
                                            let content_w = (modal_w - inner_pad * 2.0).max(260.0);
                                            ui.set_width(content_w);
                                            let w = ui.available_width();

                                // Header
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "Fuse {} + {}",
                                            left.display_name(),
                                            right.display_name()
                                        ))
                                        .font(font_merri(if phone { 14.0 } else { 16.0 }))
                                        .color(GOLD),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let swap_job = plain_job("⇄ Swap", font_bold(11.0), INK);
                                        if ui_btn(ui, "Swap", BtnTone::Default, true, 70.0, 26.0, swap_job)
                                            .clicked()
                                        {
                                            std::mem::swap(&mut modal.left, &mut modal.right);
                                            modal.keep_body = match modal.keep_body {
                                                BodyChoice::Left => BodyChoice::Right,
                                                BodyChoice::Right => BodyChoice::Left,
                                            };
                                            modal.chain_order = match modal.chain_order {
                                                ChainOrder::LeftThenRight => ChainOrder::RightThenLeft,
                                                ChainOrder::RightThenLeft => ChainOrder::LeftThenRight,
                                            };
                                            sfx.push(Cue::AxisToggle);
                                        }
                                    });
                                });
                                ui.add_space(6.0);

                                // 1. Retained Body + Casting Condition (exact PWR/HP, independent of order & triple)
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(
                                        RichText::new("1. Keep Body & Casting Condition")
                                            .font(font_bold(if phone { 11.5 } else { 13.0 }))
                                            .color(INK),
                                    );
                                    ui.label(
                                        RichText::new("(exact PWR/HP kept — triple does not dictate)")
                                            .font(font_type(if phone { 9.5 } else { 10.5 }))
                                            .color(SUB),
                                    );
                                });
                                ui.add_space(4.0);

                                let body_gap = 6.0;
                                let render_body_card = |ui: &mut Ui,
                                                        tiles: &mut Vec<VisibleTile>,
                                                        u: &ChainUnit,
                                                        choice: BodyChoice,
                                                        card_w: f32,
                                                        selected: bool|
                                 -> bool {
                                    let mut clicked = false;
                                    ui.allocate_ui_with_layout(
                                        vec2(card_w, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(card_w);
                                            egui::Frame::NONE
                                                .fill(if selected { BTN_FUSE_BG } else { BG_ABILITY })
                                                .stroke(Stroke::new(
                                                    if selected { 1.6 } else { 1.0 },
                                                    if selected { GOLD } else { LINE },
                                                ))
                                                .corner_radius(CornerRadius::same(6))
                                                .inner_margin(6.0)
                                                .show(ui, |ui| {
                                                    let inner = (card_w - 14.0).max(110.0);
                                                    ui.set_width(inner);
                                                    let btn_key = format!(
                                                        "Keep {} ({}/{})",
                                                        u.display_name(),
                                                        u.power,
                                                        u.health
                                                    );
                                                    ui.horizontal_top(|ui| {
                                                        let port_s = if narrow { 46.0 } else { 54.0 };
                                                        let (tl_t, tl_r, tl_i) = team_top_left_orb(u);
                                                        paint_chain_portrait(
                                                            ui,
                                                            tiles,
                                                            screen,
                                                            &u.portraits,
                                                            u.tier,
                                                            u.power,
                                                            u.health,
                                                            &tl_t,
                                                            tl_r,
                                                            tl_i,
                                                            port_s,
                                                        );
                                                        ui.add_space(6.0);
                                                        ui.vertical(|ui| {
                                                            let col_w = (inner - port_s - 8.0).max(84.0);
                                                            ui.set_width(col_w);
                                                            let job = plain_job(
                                                                &btn_key,
                                                                font_bold(if narrow { 10.5 } else { 11.5 }),
                                                                if selected { GOLD } else { INK },
                                                            );
                                                            if ui_btn(
                                                                ui,
                                                                &btn_key,
                                                                if selected { BtnTone::Active } else { BtnTone::Default },
                                                                true,
                                                                col_w,
                                                                26.0,
                                                                job,
                                                            )
                                                            .clicked()
                                                            {
                                                                clicked = true;
                                                            }
                                                            ui.add_space(3.0);
                                                            let tags = [
                                                                TagSpec::new("Pwr", u.power.to_string(), ORB_PWR),
                                                                TagSpec::new("Hp", u.health.to_string(), ORB_HP),
                                                            ];
                                                            paint_stat_pills_row(ui, &tags, if narrow { 9.5 } else { 10.5 });
                                                            ui.add_space(2.0);
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(condition_display(u.condition))
                                                                        .font(font_type(if narrow { 9.5 } else { 10.5 }))
                                                                        .color(AMBER),
                                                                )
                                                                .truncate(),
                                                            );
                                                        });
                                                    });
                                                    let _ = choice;
                                                });
                                        },
                                    );
                                    clicked
                                };

                                if narrow {
                                    if render_body_card(ui, tiles, left, BodyChoice::Left, w, modal.keep_body == BodyChoice::Left) {
                                        modal.keep_body = BodyChoice::Left;
                                        sfx.push(Cue::AxisToggle);
                                    }
                                    ui.add_space(4.0);
                                    if render_body_card(ui, tiles, right, BodyChoice::Right, w, modal.keep_body == BodyChoice::Right) {
                                        modal.keep_body = BodyChoice::Right;
                                        sfx.push(Cue::AxisToggle);
                                    }
                                } else {
                                    let half_w = ((w - body_gap) * 0.5).max(160.0);
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(body_gap, 0.0);
                                        if render_body_card(ui, tiles, left, BodyChoice::Left, half_w, modal.keep_body == BodyChoice::Left) {
                                            modal.keep_body = BodyChoice::Left;
                                            sfx.push(Cue::AxisToggle);
                                        }
                                        if render_body_card(ui, tiles, right, BodyChoice::Right, half_w, modal.keep_body == BodyChoice::Right) {
                                            modal.keep_body = BodyChoice::Right;
                                            sfx.push(Cue::AxisToggle);
                                        }
                                    });
                                }

                                ui.add_space(8.0);

                                // 2. BOTH Chain Orders side-by-side with concrete causal consequences
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(
                                        RichText::new("2. Compare Both Chain Orders")
                                            .font(font_bold(if phone { 11.5 } else { 13.0 }))
                                            .color(INK),
                                    );
                                    ui.label(
                                        RichText::new("(order changes when & how the next link fires)")
                                            .font(font_type(if phone { 9.5 } else { 10.5 }))
                                            .color(SUB),
                                    );
                                });
                                ui.add_space(4.0);

                                let render_order_card = |ui: &mut Ui,
                                                         ord: &arena::chains::fusion::OrderPreview,
                                                         card_w: f32,
                                                         selected: bool|
                                 -> bool {
                                    let mut clicked = false;
                                    ui.allocate_ui_with_layout(
                                        vec2(card_w, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(card_w);
                                            egui::Frame::NONE
                                                .fill(if selected {
                                                    Color32::from_rgb(0x23, 0x1D, 0x12)
                                                } else {
                                                    BG_ABILITY
                                                })
                                                .stroke(Stroke::new(
                                                    if selected { 1.8 } else { 1.0 },
                                                    if selected { GOLD } else { LINE },
                                                ))
                                                .corner_radius(CornerRadius::same(6))
                                                .inner_margin(8.0)
                                                .show(ui, |ui| {
                                                    let inner = (card_w - 18.0).max(120.0);
                                                    ui.set_width(inner);
                                                    ui.spacing_mut().item_spacing = vec2(0.0, 4.0);

                                                    // Keep exact ASCII `Order: <chain_label>` for Walk control lookup,
                                                    // while rendering crisp `→` via DejaVuSans-Bold!
                                                    let track_lbl = format!("Order: {}", ord.chain_label);
                                                    let display_lbl = format!(
                                                        "{}{}",
                                                        if selected { "★ " } else { "" },
                                                        chain_display_arrows(&ord.chain_label)
                                                    );
                                                    let btn_job = plain_job(
                                                        &display_lbl,
                                                        font_bold(if narrow { 10.5 } else { 11.5 }),
                                                        if selected { GOLD } else { INK },
                                                    );
                                                    if ui_btn(
                                                        ui,
                                                        &track_lbl,
                                                        if selected { BtnTone::Active } else { BtnTone::Default },
                                                        true,
                                                        inner,
                                                        28.0,
                                                        btn_job,
                                                    )
                                                    .clicked()
                                                    {
                                                        clicked = true;
                                                    }

                                                    // Trigger header
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "Trigger: {}",
                                                            condition_display(ord.unit.condition)
                                                        ))
                                                        .font(font_bold(if narrow { 9.5 } else { 10.5 }))
                                                        .color(AMBER),
                                                    );

                                                    // Concrete causal steps
                                                    let steps = chain_order_steps(&ord.unit, &modal_upgrades);
                                                    for step in &steps {
                                                        let col = rgb32(step.ability.srgb());
                                                        paint_accent_row(ui, col, inner, |ui| {
                                                            let mut head = LayoutJob::default();
                                                            head.wrap.max_width = inner - 8.0;
                                                            head.append(
                                                                &format!(
                                                                    "{}. {} {} ({}/{})",
                                                                    step.index,
                                                                    step.ability.name(),
                                                                    step.level,
                                                                    step.xp,
                                                                    step.level
                                                                ),
                                                                0.0,
                                                                TextFormat::simple(
                                                                    font_bold(if narrow { 10.0 } else { 11.0 }),
                                                                    col,
                                                                ),
                                                            );
                                                            if step.upgrade_bonus > 0 {
                                                                head.append(
                                                                    &format!(" +{}✦", step.upgrade_bonus),
                                                                    0.0,
                                                                    TextFormat::simple(font_bold(10.0), GOLD),
                                                                );
                                                            }
                                                            ui.label(head);
                                                            ui.label(
                                                                RichText::new(&step.action_line)
                                                                    .font(font_type(if narrow { 9.5 } else { 10.5 }))
                                                                    .color(INK),
                                                            );
                                                        });
                                                        if let Some(handoff) = step.handoff_to_next {
                                                            ui.label(
                                                                RichText::new(format!("  ↓ {handoff}"))
                                                                    .font(font_type(if narrow { 9.0 } else { 10.0 }))
                                                                    .color(SUB),
                                                            );
                                                        }
                                                    }
                                                });
                                        },
                                    );
                                    clicked
                                };

                                if screen.x >= 560.0 {
                                    let half_w = ((w - body_gap) * 0.5).max(200.0);
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(body_gap, 0.0);
                                        if render_order_card(
                                            ui,
                                            &preview.left_then_right,
                                            half_w,
                                            modal.chain_order == ChainOrder::LeftThenRight,
                                        ) {
                                            modal.chain_order = ChainOrder::LeftThenRight;
                                            sfx.push(Cue::AxisToggle);
                                        }
                                        if render_order_card(
                                            ui,
                                            &preview.right_then_left,
                                            half_w,
                                            modal.chain_order == ChainOrder::RightThenLeft,
                                        ) {
                                            modal.chain_order = ChainOrder::RightThenLeft;
                                            sfx.push(Cue::AxisToggle);
                                        }
                                    });
                                } else {
                                    if render_order_card(
                                        ui,
                                        &preview.left_then_right,
                                        w,
                                        modal.chain_order == ChainOrder::LeftThenRight,
                                    ) {
                                        modal.chain_order = ChainOrder::LeftThenRight;
                                        sfx.push(Cue::AxisToggle);
                                    }
                                    ui.add_space(5.0);
                                    if render_order_card(
                                        ui,
                                        &preview.right_then_left,
                                        w,
                                        modal.chain_order == ChainOrder::RightThenLeft,
                                    ) {
                                        modal.chain_order = ChainOrder::RightThenLeft;
                                        sfx.push(Cue::AxisToggle);
                                    }
                                }

                                // 3. Retained Result & Fielded Upgrades summary
                                ui.add_space(8.0);
                                let selected_ord = match modal.chain_order {
                                    ChainOrder::LeftThenRight => &preview.left_then_right,
                                    ChainOrder::RightThenLeft => &preview.right_then_left,
                                };
                                egui::Frame::NONE
                                    .fill(BG_DETAIL)
                                    .stroke(Stroke::new(1.0, LINE_DIALOG))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(8.0)
                                    .show(ui, |ui| {
                                        ui.set_width((w - 16.0).max(200.0));
                                        ui.horizontal(|ui| {
                                            let res_port = if narrow { 40.0 } else { 48.0 };
                                            let (tl_t, tl_r, tl_i) = team_top_left_orb(&selected_ord.unit);
                                            paint_chain_portrait(
                                                ui,
                                                tiles,
                                                screen,
                                                &selected_ord.unit.portraits,
                                                selected_ord.unit.tier,
                                                preview.retained_power,
                                                preview.retained_health,
                                                &tl_t,
                                                tl_r,
                                                tl_i,
                                                res_port,
                                            );
                                            ui.add_space(6.0);
                                            ui.vertical(|ui| {
                                                let rw = (w - res_port - 32.0).max(140.0);
                                                ui.set_width(rw);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    ui.label(
                                                        RichText::new("Result:")
                                                            .font(font_bold(11.5))
                                                            .color(GOLD),
                                                    );
                                                    ui.label(unit_name_job(
                                                        &selected_ord.unit,
                                                        font_bold(12.0),
                                                        rw - 60.0,
                                                    ));
                                                    let tags = [
                                                        TagSpec::new("Pwr", preview.retained_power.to_string(), ORB_PWR),
                                                        TagSpec::new("Hp", preview.retained_health.to_string(), ORB_HP),
                                                    ];
                                                    paint_stat_pills_row(ui, &tags, 10.5);
                                                });
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} · {}",
                                                        condition_display(preview.retained_condition),
                                                        chain_display_arrows(&selected_ord.chain_label)
                                                    ))
                                                    .font(font_type(10.5))
                                                    .color(INK),
                                                );
                                            });
                                        });
                                        if !preview.retained_upgrades.is_empty() {
                                            ui.add_space(3.0);
                                            for up in &preview.retained_upgrades {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "✦ Kept Team Upgrade: {} — {} (survives fusion even if other body wins)",
                                                        up.title, up.description
                                                    ))
                                                    .font(font_bold(10.0))
                                                    .color(GOOD),
                                                );
                                            }
                                        }
                                    });

                                // Footer: Cancel / Accept Fusion
                                ui.add_space(8.0);
                                let half_btn = ((w - 8.0) * 0.5).max(100.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                                    let cancel_job = plain_job("Cancel Fusion", font_bold(12.0), DANGER);
                                    if ui_btn(ui, "Cancel Fusion", BtnTone::Danger, true, half_btn, 34.0, cancel_job)
                                        .clicked()
                                    {
                                        close_modal = true;
                                        sfx.push(Cue::Click);
                                    }
                                    let accept_job = plain_job("Accept Fusion", font_bold(12.5), GOOD);
                                    if ui_btn(
                                        ui,
                                        "Accept Fusion",
                                        BtnTone::Stack,
                                        !self.busy,
                                        half_btn,
                                        34.0,
                                        accept_job,
                                    )
                                    .clicked()
                                    {
                                        commit_choice = Some(ChainFusionChoice {
                                            keep_body: modal.keep_body,
                                            chain_order: modal.chain_order,
                                        });
                                        sfx.push(Cue::Merge);
                                    }
                                });
                                        });
                                },
                            );
                            inner_rect = col.response.rect;
                        });
                        ui.add_space(top_y);
                    });
            });

        if let Some(choice) = commit_choice {
            *pending_action = Some(ChainShopAction::Fuse {
                left: modal.left,
                right: modal.right,
                choice,
            });
            self.fusion_modal = None;
        } else if close_modal {
            self.fusion_modal = None;
        } else {
            self.fusion_modal = Some(modal);
        }
        Some(inner_rect)
    }

    fn render_crown_modal(
        &mut self,
        ctx: &egui::Context,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        sfx: &mut Vec<Cue>,
    ) -> Option<Rect> {
        let phone = screen.x <= 680.0;
        let screen_rect = ctx.content_rect();
        let dialog_w = (screen.x - if phone { 16.0 } else { 48.0 }).min(640.0);
        let top_y = if phone { 16.0 } else { 36.0 };
        let mut close = false;
        let mut inner_rect = Rect::NOTHING;

        egui::Area::new(Id::new("chains_crown_modal"))
            .order(Order::Foreground)
            .movable(false)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen_rect.size());
                ui.set_max_size(screen_rect.size());
                ScrollArea::vertical()
                    .id_salt("chains_crown_scroll")
                    .max_height(screen_rect.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(top_y);
                        let side_pad = ((screen_rect.width() - dialog_w) * 0.5).max(4.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(side_pad);
                            let col = ui.allocate_ui_with_layout(
                                vec2(dialog_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    egui::Frame::NONE
                                        .fill(BG_DIALOG)
                                        .stroke(Stroke::new(1.5, GOLD_CROWN))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(12.0)
                                        .show(ui, |ui| {
                                            let w = (dialog_w - 24.0).max(240.0);
                                            ui.set_width(w);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new("★ Tower Champion")
                                                        .font(font_merri(15.0))
                                                        .color(GOLD_CROWN),
                                                );
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    let job = plain_job("Close", font_bold(11.5), INK);
                                                    if ui_btn(ui, "Close", BtnTone::Default, true, 64.0, 28.0, job).clicked() {
                                                        close = true;
                                                    }
                                                });
                                            });
                                            ui.add_space(6.0);

                                            if let Some(ref tower) = self.tower {
                                                let c = &tower.crown;
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} · Floor {} · {} defense{}",
                                                        c.owner_name,
                                                        c.floor,
                                                        c.defenses,
                                                        if c.defenses == 1 { "" } else { "s" }
                                                    ))
                                                    .font(font_bold(12.0))
                                                    .color(INK),
                                                );
                                                ui.add_space(6.0);
                                                if c.team.is_empty() {
                                                    ui.label(
                                                        RichText::new("No champion lineup recorded yet.")
                                                            .font(font_type(11.5))
                                                            .color(SUB),
                                                    );
                                                } else {
                                                    for u in &c.team {
                                                        egui::Frame::NONE
                                                            .fill(BG_ABILITY)
                                                            .stroke(Stroke::new(1.0, LINE))
                                                            .corner_radius(CornerRadius::same(6))
                                                            .inner_margin(6.0)
                                                            .show(ui, |ui| {
                                                                ui.set_width((w - 14.0).max(200.0));
                                                                ui.horizontal_top(|ui| {
                                                                    let (tl_t, tl_r, tl_i) = team_top_left_orb(u);
                                                                    paint_chain_portrait(
                                                                        ui,
                                                                        tiles,
                                                                        screen,
                                                                        &u.portraits,
                                                                        u.tier,
                                                                        u.power,
                                                                        u.health,
                                                                        &tl_t,
                                                                        tl_r,
                                                                        tl_i,
                                                                        56.0,
                                                                    );
                                                                    ui.add_space(8.0);
                                                                    ui.vertical(|ui| {
                                                                        ui.label(unit_name_job(u, font_bold(12.0), w - 88.0));
                                                                        ui.label(
                                                                            RichText::new(condition_display(u.condition))
                                                                                .font(font_type(10.5))
                                                                                .color(AMBER),
                                                                        );
                                                                        ui.label(
                                                                            RichText::new(chain_display_arrows(&u.chain_label()))
                                                                                .font(font_bold(10.5))
                                                                                .color(rgb32(u.chain[0].ability.srgb())),
                                                                        );
                                                                    });
                                                                });
                                                            });
                                                        ui.add_space(4.0);
                                                    }
                                                }
                                                if !tower.activity.is_empty() {
                                                    ui.add_space(8.0);
                                                    h_divider(ui, w, LINE);
                                                    ui.add_space(6.0);
                                                    ui.label(
                                                        RichText::new("Recent Tower Activity")
                                                            .font(font_bold(12.0))
                                                            .color(GOLD),
                                                    );
                                                    ui.add_space(4.0);
                                                    for item in &tower.activity {
                                                        ui.horizontal_wrapped(|ui| {
                                                            let verb = if item.kind == "champion" {
                                                                "claimed Summit"
                                                            } else {
                                                                "claimed Boss"
                                                            };
                                                            let vs = item
                                                                .loser_name
                                                                .as_deref()
                                                                .map(|l| format!(" over {l}"))
                                                                .unwrap_or_default();
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "F{} · {} {}{}",
                                                                    item.floor, item.winner_name, verb, vs
                                                                ))
                                                                .font(font_type(11.0))
                                                                .color(INK),
                                                            );
                                                            if let Some(ref bid) = item.battle_id {
                                                                let w_job = plain_job("Watch", font_bold(11.0), GOLD);
                                                                if ui_btn(ui, "Watch", BtnTone::Default, true, 64.0, 30.0, w_job).clicked() {
                                                                    close = true;
                                                                    emit_open_replay(bid);
                                                                }
                                                            }
                                                        });
                                                    }
                                                }
                                            } else {
                                                ui.label(RichText::new("Loading Tower info…").font(font_type(11.5)).color(SUB));
                                            }
                                        });
                                },
                            );
                            inner_rect = col.response.rect;
                        });
                        ui.add_space(top_y);
                    });
            });

        if close {
            self.crown_open = false;
            sfx.push(Cue::Click);
        }
        Some(inner_rect)
    }

    fn render_boss_confirm_modal(
        &mut self,
        ctx: &egui::Context,
        screen: Vec2,
        floor: u32,
        pending_battle: &mut Option<ChainFight>,
        sfx: &mut Vec<Cue>,
    ) -> Option<Rect> {
        let dialog_w = (screen.x - 28.0).min(360.0);
        let mut inner_rect = Rect::NOTHING;
        let mut cancel = false;
        let mut confirm = false;

        egui::Area::new(Id::new("chains_boss_confirm_modal"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let frame = egui::Frame::NONE
                    .fill(BG_DIALOG)
                    .stroke(Stroke::new(1.5, DANGER))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_width((dialog_w - 32.0).max(220.0));
                        ui.label(
                            RichText::new(format!("Fight Floor {floor} Boss?"))
                                .font(font_merri(16.0))
                                .color(DANGER),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "Win to claim Floor {floor} on the shared Tower.\nBoss Battle ends your run immediately, win or lose."
                            ))
                            .font(font_type(11.5))
                            .color(INK),
                        );
                        ui.add_space(12.0);
                        let gap = 8.0;
                        let half = (((dialog_w - 32.0) - gap) * 0.5).max(96.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                            let c_job = plain_job("Cancel", font_bold(12.0), INK);
                            if ui_btn(ui, "Cancel", BtnTone::Default, true, half, 36.0, c_job)
                                .clicked()
                            {
                                cancel = true;
                            }
                            let f_lbl = format!("Fight F{floor} Boss");
                            let f_job = plain_job(&f_lbl, font_bold(12.0), DANGER);
                            if ui_btn(ui, "Confirm Boss Battle", BtnTone::Danger, true, half, 36.0, f_job)
                                .clicked()
                            {
                                confirm = true;
                            }
                        });
                    });
                inner_rect = frame.response.rect;
            });

        if cancel {
            self.boss_confirm_open = false;
            sfx.push(Cue::Click);
        } else if confirm {
            self.boss_confirm_open = false;
            *pending_battle = Some(ChainFight::Boss);
            sfx.push(Cue::Click);
        }
        Some(inner_rect)
    }
}

/// Compact unit card for a summoned token (`Treant` or `Skeleton`) shown beside hovered units.
fn paint_token_side_card(
    ui: &mut Ui,
    tiles: &mut Vec<VisibleTile>,
    screen: Vec2,
    tok: &TokenCardSpec,
    card_w: f32,
    font_sz: f32,
) {
    let inner = (card_w - 18.0).max(120.0);
    egui::Frame::NONE
        .fill(BG_DETAIL)
        .stroke(Stroke::new(1.2, tok.accent))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(9.0)
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(inner, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(inner);
                    ui.spacing_mut().item_spacing = vec2(0.0, 5.0);

                    ui.horizontal(|ui| {
                        ui.set_width(inner);
                        ui.label(
                            RichText::new(tok.name)
                                .font(font_merri(font_sz + 2.5))
                                .color(tok.accent),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new("Token")
                                    .font(font_bold((font_sz - 1.5).max(8.5)))
                                    .color(SUB),
                            );
                        });
                    });

                    // Live 2024 animated token portrait with PWR / HP orbs (no tier/copy orbs)
                    let port_s = (inner * 0.56).clamp(62.0, 88.0);
                    ui.horizontal(|ui| {
                        let pad = ((inner - port_s) * 0.5).max(0.0);
                        ui.add_space(pad);
                        let (rect, _) = ui.allocate_exact_size(vec2(port_s, port_s), Sense::empty());
                        let clip = ui.clip_rect().intersect(rect);
                        if clip.is_positive() {
                            let painter = ui.painter().with_clip_rect(ui.clip_rect());
                            let center = rect.center();
                            let disc_r = port_s * 0.442;
                            let ring_w = (port_s * 0.022).max(1.5);
                            painter.circle_filled(center, disc_r, BG_ARENA);
                            painter.circle_stroke(
                                center,
                                disc_r,
                                Stroke::new(ring_w * 2.2, with_alpha(tok.accent, 0.22)),
                            );
                            painter.circle_stroke(center, disc_r, Stroke::new(ring_w, tok.accent));
                            if let Some(hero_index) = visual_index_opt(tok.portrait) {
                                tiles.push(VisibleTile {
                                    hero_index,
                                    center: Vec2::new(center.x, center.y),
                                    radius: port_s * 0.412,
                                    clip,
                                    occlude: None,
                                    screen,
                                    art_only: true,
                                    overlay: true,
                                    alpha: 1.0,
                                });
                            }
                            paint_orb(
                                &painter,
                                pos2(rect.left() + port_s * 0.14, rect.top() + port_s * 0.86),
                                port_s * 0.14,
                                ORB_PWR,
                                &tok.power.to_string(),
                                font_bold((port_s * 0.18).clamp(8.5, 16.0)),
                                ORB_PWR_TEXT,
                                true,
                            );
                            paint_orb(
                                &painter,
                                pos2(rect.left() + port_s * 0.86, rect.top() + port_s * 0.86),
                                port_s * 0.14,
                                ORB_HP,
                                &tok.health.to_string(),
                                font_bold((port_s * 0.18).clamp(8.5, 16.0)),
                                Color32::WHITE,
                                false,
                            );
                        }
                    });

                    let tags = [
                        TagSpec::new("Pwr", tok.power.to_string(), ORB_PWR),
                        TagSpec::new("Hp", tok.health.to_string(), ORB_HP),
                    ];
                    paint_stat_pills_row(ui, &tags, (font_sz - 0.5).max(9.0));

                    ui.label(
                        RichText::new(tok.summary)
                            .font(font_type((font_sz - 0.5).max(9.0)))
                            .color(INK),
                    );
                },
            );
        });
}

/// Full Ability Chains unit inspection card for live battle & replay hover (with live stats,
/// active statuses, human-readable abilities, and side summon token card).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_chains_battle_hover_card(
    ctx: &egui::Context,
    tiles: &mut Vec<VisibleTile>,
    screen: Vec2,
    duel: &Duel,
    tuning: &StrikeTuning,
    slot: Slot,
    battle: &crate::run_ui::BattleCardInfo,
    anchor_center: Pos2,
    anchor_radius: f32,
    stage: Vec2,
    header: f32,
    seek_top: f32,
) {
    let compact = stage.x < 560.0;
    let font_sz: f32 = if compact { 10.5 } else { 11.5 };
    let card_w = (stage.x * if compact { 0.72 } else { 0.34 })
        .clamp(232.0, 308.0)
        .min((stage.x - 12.0).max(180.0));

    let side_upgrades_vec = duel.chain_side_upgrades(slot.0, tuning);
    let mut upgrades = FieldedUpgrades::default();
    for (donor, up) in side_upgrades_vec {
        *upgrades.bonus_by_ability.entry(up.ability).or_insert(0) += up.bonus_strength;
        upgrades.active.push((donor, up));
    }

    let unit_opt = duel.chain_unit_at(slot);
    let summon_opt = duel.chain_summon_at(slot);
    let tokens = unit_opt
        .map(|u| summon_tokens_for_unit(u, &upgrades, false))
        .unwrap_or_default();
    let has_side = !compact && !tokens.is_empty();
    let side_w = 176.0_f32;
    let side_gap = 8.0_f32;

    let gap = anchor_radius * 1.25 + 14.0;
    let right_x = anchor_center.x + gap;
    let left_x = anchor_center.x - gap - card_w;
    let px = if right_x + card_w <= stage.x - 6.0 {
        right_x
    } else if left_x >= 6.0 {
        left_x
    } else if anchor_center.x > stage.x * 0.5 {
        6.0
    } else {
        (stage.x - card_w - 6.0).max(6.0)
    };
    let py = (anchor_center.y - 96.0).clamp(header + 6.0, (seek_top - 180.0).max(header + 6.0));
    let bounds = Rect::from_min_max(
        pos2(4.0, header + 4.0),
        pos2(
            (stage.x - 4.0).max(card_w + 8.0),
            (seek_top - 4.0).max(header + 60.0),
        ),
    );

    let main_resp = egui::Area::new(Id::new("chains_battle_hover_card"))
        .order(Order::Tooltip)
        .interactable(false)
        .movable(false)
        .default_width(card_w)
        .fixed_pos(pos2(px, py))
        .constrain_to(bounds)
        .show(ctx, |ui| {
            let border = unit_opt
                .map(|u| tier_color32(u.tier))
                .or_else(|| {
                    summon_opt.map(|s| {
                        rgb32(if s.is_skeleton {
                            AbilityColor::Plague.srgb()
                        } else {
                            AbilityColor::Summon.srgb()
                        })
                    })
                })
                .unwrap_or(LINE_DIALOG);
            egui::Frame::NONE
                .fill(BG_DETAIL)
                .stroke(Stroke::new(1.3, border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    let w = (card_w - 20.0).max(150.0);
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = vec2(0.0, 4.0);

                    ui.label(
                        RichText::new(&battle.slot_label)
                            .font(font_type((font_sz - 1.5).max(9.0)))
                            .color(SUB),
                    );

                    if let Some(u) = unit_opt {
                        ui.label(unit_name_job(u, font_merri(font_sz + 3.0), w));

                        // Live battle stat pills
                        let pwr_val_col = if battle.power > u.power {
                            GOOD
                        } else if battle.power < u.power {
                            DANGER
                        } else {
                            tag::TAG_VALUE_INK
                        };
                        let damaged = battle.health < battle.max_hp;
                        let hp_text = if damaged {
                            format!("{}/{}", battle.health, battle.max_hp)
                        } else {
                            battle.health.to_string()
                        };
                        let hp_val_col = if damaged {
                            DANGER
                        } else if battle.health > u.health {
                            GOOD
                        } else {
                            tag::TAG_VALUE_INK
                        };
                        let mut tags = vec![
                            TagSpec::new("Pwr", battle.power.to_string(), ORB_PWR)
                                .with_value_color(pwr_val_col),
                            TagSpec::new("Hp", hp_text, ORB_HP).with_value_color(hp_val_col),
                            TagSpec::new("Tier", tier_roman(u.tier), tier_color32(u.tier)),
                        ];
                        if u.is_fused() {
                            tags.push(TagSpec::new("Links", u.chain.len().to_string(), GOLD));
                        }
                        paint_stat_pills_row(ui, &tags, (font_sz - 1.0).max(9.0));

                        // Active battle statuses (full names so hover explains 2-letter battle pills)
                        let active_st = tag::active_statuses(battle.status);
                        if !active_st.is_empty() {
                            let st_tags: Vec<TagSpec> = active_st
                                .iter()
                                .map(|st| TagSpec::new(st.name, st.count.to_string(), st.fill_color()))
                                .collect();
                            paint_stat_pills_row(ui, &st_tags, (font_sz - 1.5).max(8.5));
                        }

                        ui.add_space(3.0);
                        paint_unit_ability_sections(ui, u, &upgrades, false, font_sz, w);
                    } else if let Some(sum) = summon_opt {
                        let accent = rgb32(if sum.is_skeleton {
                            AbilityColor::Plague.srgb()
                        } else {
                            AbilityColor::Summon.srgb()
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&sum.name)
                                    .font(font_merri(font_sz + 3.0))
                                    .color(accent),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new("Token")
                                        .font(font_bold((font_sz - 1.0).max(9.0)))
                                        .color(SUB),
                                );
                            });
                        });
                        let damaged = battle.health < battle.max_hp;
                        let hp_text = if damaged {
                            format!("{}/{}", battle.health, battle.max_hp)
                        } else {
                            battle.health.to_string()
                        };
                        let tags = [
                            TagSpec::new("Pwr", battle.power.to_string(), ORB_PWR),
                            TagSpec::new("Hp", hp_text, ORB_HP).with_value_color(if damaged {
                                DANGER
                            } else {
                                tag::TAG_VALUE_INK
                            }),
                        ];
                        paint_stat_pills_row(ui, &tags, (font_sz - 1.0).max(9.0));
                        let active_st = tag::active_statuses(battle.status);
                        if !active_st.is_empty() {
                            let st_tags: Vec<TagSpec> = active_st
                                .iter()
                                .map(|st| TagSpec::new(st.name, st.count.to_string(), st.fill_color()))
                                .collect();
                            paint_stat_pills_row(ui, &st_tags, (font_sz - 1.5).max(8.5));
                        }
                        let tok_desc = if sum.is_skeleton {
                            "Raised from an infected enemy."
                        } else {
                            "Summoned token."
                        };
                        ui.label(
                            RichText::new(tok_desc)
                                .font(font_type((font_sz - 0.5).max(9.5)))
                                .color(INK),
                        );
                    }

                    if let Some(reactions) = battle.reactions.as_deref() {
                        ui.add_space(4.0);
                        h_divider(ui, w, LINE);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("This Wave")
                                .font(font_bold((font_sz - 1.0).max(9.0)))
                                .color(GOLD),
                        );
                        ui.label(
                            RichText::new(reactions)
                                .font(font_type((font_sz - 1.0).max(9.0)))
                                .color(INK),
                        );
                    }
                });
        });

    if has_side {
        let main_rect = main_resp.response.rect;
        let side_x = if main_rect.right() + side_gap + side_w <= stage.x - 6.0 {
            main_rect.right() + side_gap
        } else {
            (main_rect.left() - side_gap - side_w).max(6.0)
        };
        let side_y = main_rect.top().clamp(header + 6.0, (seek_top - 160.0).max(header + 6.0));
        egui::Area::new(Id::new("chains_battle_hover_token_side"))
            .order(Order::Tooltip)
            .interactable(false)
            .movable(false)
            .fixed_pos(pos2(side_x, side_y))
            .constrain_to(bounds)
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
                    for tok in &tokens {
                        paint_token_side_card(ui, tiles, screen, tok, side_w, 10.0);
                    }
                });
            });
    }
}

/// Shared human-readable, color-hierarchical Casting Condition + Ability Chain + Team Upgrade sections.
fn paint_unit_ability_sections(
    ui: &mut Ui,
    unit: &ChainUnit,
    upgrades: &FieldedUpgrades,
    is_reserve: bool,
    font_sz: f32,
    w: f32,
) {
    // Casting Condition (natural human phrasing with amber trigger & sky target)
    paint_accent_row(ui, AMBER, w, |ui| {
        ui.label(condition_rich_job(unit.condition, font_sz, (w - 8.0).max(60.0)));
    });
    ui.add_space(5.0);

    // Ability Chain Links (signature ability color + bright prose with bold numbers)
    let is_multi = unit.chain.len() > 1;
    for (i, link) in unit.chain.iter().enumerate() {
        let col = rgb32(link.ability.srgb());
        let bonus = if is_reserve { 0 } else { upgrades.bonus_for(link.ability) };
        let eff_lvl = link.level.saturating_add(bonus);
        paint_accent_row(ui, col, w, |ui| {
            let mut title = LayoutJob::default();
            title.wrap.max_width = (w - 8.0).max(60.0);
            if unit.is_fused() {
                title.append(
                    &format!("{} {}", link.ability.name(), link_lxp_short(link)),
                    0.0,
                    TextFormat::simple(font_bold(font_sz), col),
                );
            } else {
                title.append(
                    &format!("{} {}", link.ability.name(), link.level),
                    0.0,
                    TextFormat::simple(font_bold(font_sz), col),
                );
            }
            if bonus > 0 {
                title.append(
                    &format!(" (+{bonus}✦)"),
                    0.0,
                    TextFormat::simple(font_bold((font_sz - 0.5).max(9.5)), GOLD),
                );
            }
            ui.label(title);
            ui.label(ability_action_rich_job(
                link.ability,
                eff_lvl,
                (font_sz - 0.5).max(9.5),
                (w - 8.0).max(60.0),
            ));
        });
        if is_multi && i + 1 < unit.chain.len() {
            ui.label(
                RichText::new(format!("  ↓ {}", ability_handoff_short(link.ability)))
                    .font(font_type((font_sz - 1.5).max(9.0)))
                    .color(SUB),
            );
        }
    }

    if !unit.upgrades.is_empty() {
        ui.add_space(6.0);
        for up in &unit.upgrades {
            egui::Frame::NONE
                .fill(Color32::from_rgb(0x1E, 0x1A, 0x10))
                .stroke(Stroke::new(1.0, BTN_FUSE_BORDER))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.set_width((w - 12.0).max(120.0));
                    ui.label(
                        RichText::new(format!("✦ {}", up.title))
                            .font(font_bold(font_sz - 0.5))
                            .color(GOLD),
                    );
                    ui.label(
                        RichText::new(&up.description)
                            .font(font_type((font_sz - 1.0).max(9.5)))
                            .color(INK),
                    );
                    if is_reserve {
                        ui.label(
                            RichText::new("Inactive while in Reserve.")
                                .font(font_type((font_sz - 1.5).max(9.0)))
                                .color(SUB),
                        );
                    }
                });
        }
    }
}

fn paint_unit_detail_body(
    ui: &mut Ui,
    unit: &ChainUnit,
    upgrades: &FieldedUpgrades,
    is_reserve: bool,
    font_sz: f32,
) {
    let w = ui.available_width();
    ui.label(unit_name_job(unit, font_merri(font_sz + 3.0), w));
    ui.add_space(4.0);

    // 2025 TagWidget stat pills
    let mut tags = vec![
        TagSpec::new("Pwr", unit.power.to_string(), ORB_PWR),
        TagSpec::new("Hp", unit.health.to_string(), ORB_HP),
        TagSpec::new("Tier", tier_roman(unit.tier), tier_color32(unit.tier)),
    ];
    if unit.is_fused() {
        tags.push(TagSpec::new("Links", unit.chain.len().to_string(), GOLD));
    } else {
        let lbl = if unit.triple_ready { "Triple" } else { "Copies" };
        let val = if unit.triple_ready {
            "3/3 ★".to_owned()
        } else {
            format!("{}/3", unit.copies)
        };
        tags.push(TagSpec::new(
            lbl,
            val,
            if unit.triple_ready {
                GOLD
            } else {
                rgb32(unit.chain[0].ability.srgb())
            },
        ));
    }
    paint_stat_pills_row(ui, &tags, (font_sz - 1.0).max(9.5));
    ui.add_space(6.0);

    paint_unit_ability_sections(ui, unit, upgrades, is_reserve, font_sz, w);
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena::chains::roster::walk_fixture_roster;

    #[test]
    fn xp_carry_preview_matches_design_worked_example() {
        let roster = walk_fixture_roster();
        let caster = roster.get("Caster").unwrap();
        let famine = roster.get("Famine").unwrap();
        let battle_mage = roster.get("Battle_Mage").unwrap();

        let mut triple = ChainUnit::from_hero(caster);
        triple.apply_single_stack(caster).unwrap();
        triple.apply_single_stack(caster).unwrap();

        let fused = ChainUnit::fuse(
            &triple,
            &ChainUnit::from_hero(famine),
            ChainFusionChoice {
                keep_body: BodyChoice::Left,
                chain_order: ChainOrder::LeftThenRight,
            },
        )
        .unwrap();

        // DESIGN.md worked example: Magic Missile 2/0 + Battle_Mage (strength 5) -> 4/0
        let prev = preview_xp_carry(&fused, battle_mage.ability, battle_mage.strength).unwrap();
        assert_eq!(prev.before_level, 2);
        assert_eq!(prev.before_xp, 0);
        assert_eq!(prev.gain_xp, 5);
        assert_eq!(prev.after_level, 4);
        assert_eq!(prev.after_xp, 0);
        assert!(prev.compact_label().contains("+5 XP"));
        assert!(prev.compact_label().contains("L2 → L4"));
        let partial = preview_xp_carry(&fused, AbilityColor::MagicMissile, 1).unwrap();
        assert!(partial.compact_label().contains("L2 (XP 0/2→1/2)"));

        // Non-matching color returns None; unfused unit returns None
        assert!(preview_xp_carry(&fused, AbilityColor::Shield, 3).is_none());
        assert!(preview_xp_carry(&triple, AbilityColor::MagicMissile, 5).is_none());
    }

    #[test]
    fn fielded_upgrades_exclude_reserves_and_survive_fusion() {
        let roster = walk_fixture_roster();
        let caster = roster.get("Caster").unwrap();
        let doctor = roster.get("Plague_Doctor").unwrap();
        let apostate = roster.get("Apostate").unwrap();

        let mut triple = ChainUnit::from_hero(caster);
        triple.apply_single_stack(caster).unwrap();
        triple.apply_single_stack(caster).unwrap();

        // Fuse keeping Caster's body/condition; Plague_Doctor's upgrade still survives!
        let fused = ChainUnit::fuse(
            &triple,
            &ChainUnit::from_hero(doctor),
            ChainFusionChoice {
                keep_body: BodyChoice::Left,
                chain_order: ChainOrder::LeftThenRight,
            },
        )
        .unwrap();
        assert_eq!(fused.upgrades.len(), 1);
        assert_eq!(fused.upgrades[0].title, "Virulent Strain");

        let fielded = collect_fielded_upgrades(std::slice::from_ref(&fused));
        assert_eq!(fielded.bonus_for(AbilityColor::Plague), 1);

        // Putting the donor in slot 5 (6th slot = Reserve) must NOT grant fielded bonus
        let filler = ChainUnit::from_hero(apostate);
        let benched = collect_fielded_upgrades(&[
            filler.clone(),
            filler.clone(),
            filler.clone(),
            filler.clone(),
            filler,
            fused,
        ]);
        assert_eq!(benched.bonus_for(AbilityColor::Plague), 0);
    }

    #[test]
    fn fusion_order_steps_distinguish_mm_plague_vs_plague_mm() {
        let roster = walk_fixture_roster();
        let caster = roster.get("Caster").unwrap();
        let famine = roster.get("Famine").unwrap();
        let mut triple = ChainUnit::from_hero(caster);
        triple.apply_single_stack(caster).unwrap();
        triple.apply_single_stack(caster).unwrap();

        let preview = ChainUnit::preview_fusion(
            &triple,
            &ChainUnit::from_hero(famine),
            BodyChoice::Left,
        )
        .unwrap();
        let no_up = FieldedUpgrades::default();
        let ltr = chain_order_steps(&preview.left_then_right.unit, &no_up);
        let rtl = chain_order_steps(&preview.right_then_left.unit, &no_up);

        assert_eq!(ltr.len(), 2);
        assert_eq!(ltr[0].ability, AbilityColor::MagicMissile);
        assert!(ltr[0].handoff_to_next.unwrap().contains("hit"));
        assert_eq!(ltr[1].ability, AbilityColor::Plague);
        assert!(ltr[1].handoff_to_next.is_none());

        assert_eq!(rtl.len(), 2);
        assert_eq!(rtl[0].ability, AbilityColor::Plague);
        assert!(rtl[0].handoff_to_next.unwrap().contains("Skeleton"));
        assert_eq!(rtl[1].ability, AbilityColor::MagicMissile);
        assert!(rtl[1].handoff_to_next.is_none());

        // No ability description or handoff may reference another ability by name
        for ab in AbilityColor::ALL {
            let act = ability_action_short(ab, 2);
            let ho = ability_handoff_short(ab);
            let core_ho = ab.continuation_summary();
            for other in AbilityColor::ALL {
                if other == ab {
                    continue;
                }
                assert!(
                    !act.contains(other.name())
                        && !ho.contains(other.name())
                        && !core_ho.contains(other.name()),
                    "{:?} must not reference {:?}: act='{act}' ho='{ho}' core='{core_ho}'",
                    ab,
                    other
                );
            }
        }
    }

    #[test]
    fn layout_budgets_keep_portraits_and_tap_targets_valid_on_desktop_and_phone() {
        for (w, h) in [
            (1280.0, 800.0),
            (1280.0, 720.0),
            (960.0, 600.0),
            (390.0, 844.0),
            (390.0, 720.0),
            (320.0, 660.0),
        ] {
            let l = ChainsLayout::for_shop(w, h, 3, true, true, true, true, 2, true);
            assert!(l.btn_h >= 24.0, "tap target too small at {w}x{h}: {}", l.btn_h);
            assert!(l.offer_port >= 54.0, "offer portrait collapsed at {w}x{h}");
            assert!(l.team_port >= 54.0, "team portrait collapsed at {w}x{h}");
        }
    }

    #[test]
    fn token_visuals_compile_and_playtest_fixes_hold() {
        use crate::run_ui::{visual, visual_index_opt};
        use arena::chains::production_roster;

        // 1. Both 2024 summon token visuals exist and compile cleanly to WGSL
        for name in ["Treant", "Skeleton"] {
            let idx = visual_index_opt(name).expect("token visual registered");
            let v = visual(idx);
            crate::lab::compile_hero_form(v, None)
                .unwrap_or_else(|e| panic!("{name} battle shader failed: {e}"));
            crate::lab::compile_gallery_wgsl(v, None)
                .unwrap_or_else(|e| panic!("{name} gallery shader failed: {e}"));
        }

        // 2. Human-readable conditions omit redundant `-> Self`
        assert_eq!(
            condition_display(CastingCondition::new(
                ConditionTrigger::Death,
                ConditionTarget::SelfUnit
            )),
            "On death"
        );

        // 3. Summon & Plague expose side token specs (with Fruiter bonus applied)
        let roster = production_roster();
        let spore = ChainUnit::from_hero(roster.get("Spore").unwrap());
        let fruiter = ChainUnit::from_hero(roster.get("Fruiter").unwrap());
        let fielded = collect_fielded_upgrades(&[spore.clone(), fruiter]);
        let spore_tokens = summon_tokens_for_unit(&spore, &fielded, false);
        assert_eq!(spore_tokens.len(), 1);
        assert_eq!(spore_tokens[0].name, "Treant");
        assert_eq!(spore_tokens[0].portrait, "Treant");
        assert_eq!(spore_tokens[0].power, 1);
        assert_eq!(spore_tokens[0].health, 3); // Spore 2 + Fruiter +1

        let famine = ChainUnit::from_hero(roster.get("Famine").unwrap());
        let famine_tokens = summon_tokens_for_unit(&famine, &FieldedUpgrades::default(), false);
        assert_eq!(famine_tokens.len(), 1);
        assert_eq!(famine_tokens[0].name, "Skeleton");
        assert_eq!(famine_tokens[0].portrait, "Skeleton");
        assert_eq!(famine_tokens[0].health, 4);

        // 4. Ability Chains battle reports Ability Chains tier (Trickster = Tier 1, not legacy Tier 4)
        //    and smoothly zooms out from center across intro_pause
        let trickster = ChainUnit::from_hero(roster.get("Trickster").unwrap());
        let mut duel = Duel::default();
        let tuning = StrikeTuning::default();
        duel.play_chains_battle(&[vec![spore], vec![trickster]], 7, &tuning);
        assert_eq!(duel.chain_unit_tier_at(Slot(1, 0)), Some(1));
        assert!(duel.camera_zoom(&tuning) > 1.25);
        duel.seek_time(duel.config.wave.intro_pause, &tuning, [1, 1]);
        assert!((duel.camera_zoom(&tuning) - 1.0).abs() < 1e-3);
    }
}
