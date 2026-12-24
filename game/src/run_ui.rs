//! Approved hybrid 2024/2025 Normal shop, inspection, Crown and fusion UI for
//! local Run mode. Owns its own Run/Tower state while keeping Sandbox separate.
use crate::{
    audio::AudioEngine,
    field::Lineup,
    lab::{self, Lab, gallery::VisibleTile},
    online::{self, OnlineBattle, OnlineContext},
    playback::{Duel, StrikeTuning},
    unit_visual::{fused_tier, mix_color, tier_color32, tier_roman, tier_text_color, with_alpha},
};
#[cfg(target_arch = "wasm32")]
use crate::online::OnlineSyncPayload;
use arena::{
    fusion::{FusedUnit, FusionChoice},
    run::{Fight, ResultKind, Run, Tower},
    shop::{PLAYTEST, Shop, ShopAction as NetShopAction, matches},
    tier_one::{Effect, HeroPool},
};
use bevy::prelude::{Resource, Vec2};
use bevy_egui::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Id, LayerId, Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextFormat,
    Ui, pos2, text::LayoutJob, vec2,
};
use std::{cell::Cell, collections::HashSet, sync::Arc, time::Duration};

// Exact approved palette from Arena-shop.html
const BG_ARENA: Color32 = Color32::from_rgb(0x09, 0x09, 0x09);
const BG_PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x15);
const BG_TITLE: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
const BG_ABILITY: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
const BG_DETAIL: Color32 = Color32::from_rgb(0x08, 0x08, 0x08);
const BG_DIALOG: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
const BG_ORB: Color32 = Color32::from_rgb(0x0C, 0x0A, 0x08);

const LINE_OUTER: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const LINE_TITLE: Color32 = Color32::from_rgb(0x34, 0x34, 0x34);
const LINE_ABILITY: Color32 = Color32::from_rgb(0x35, 0x35, 0x35);
const LINE_TEAM: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
const LINE_SOLD: Color32 = Color32::from_rgb(0x43, 0x43, 0x43);
const LINE_DEFS: Color32 = Color32::from_rgb(0x48, 0x48, 0x48);
const LINE_SLOT: Color32 = Color32::from_rgb(0x58, 0x58, 0x58);
const LINE_DIALOG: Color32 = Color32::from_rgb(0x5A, 0x5A, 0x5A);

const INK: Color32 = Color32::from_rgb(0xDA, 0xDA, 0xD9);
const SUB: Color32 = Color32::from_rgb(0xAA, 0xA6, 0xA4);
const MUTED: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
const FINE: Color32 = Color32::from_rgb(0x92, 0x92, 0x92);
const GOLD: Color32 = Color32::from_rgb(0xFF, 0xB4, 0x2C);
const GOLD_HEAD: Color32 = Color32::from_rgb(0xF5, 0xAE, 0x32);
const GOLD_FUSE: Color32 = Color32::from_rgb(0xFF, 0xBC, 0x37);
const GOLD_CROWN: Color32 = Color32::from_rgb(0xFF, 0xC0, 0x46);
const GOLD_ARROW: Color32 = Color32::from_rgb(0xE2, 0x98, 0x11);
const GOLD_OVER: Color32 = Color32::from_rgb(0xFF, 0xC4, 0x54);
const MINT: Color32 = Color32::from_rgb(112, 226, 207);
const GOOD: Color32 = Color32::from_rgb(0x9E, 0xDB, 0x55);
const DANGER: Color32 = Color32::from_rgb(0xFF, 0x69, 0x78);
const RESERVE_BORDER: Color32 = Color32::from_rgb(0xA7, 0x25, 0x25);
const RESERVE_TEXT: Color32 = Color32::from_rgb(0xFF, 0x88, 0x88);

const BAR_TRG: Color32 = Color32::from_rgb(0xF7, 0xCA, 0x55);
const BAR_TAR: Color32 = Color32::from_rgb(0xDC, 0x68, 0x14);
const BAR_EFF: Color32 = Color32::from_rgb(0xDE, 0x1C, 0x1C);

const ORB_LVL: Color32 = Color32::from_rgb(0xCD, 0x62, 0x18);
const ORB_PWR: Color32 = Color32::from_rgb(0xE6, 0xA5, 0x1A);
const ORB_PWR_TEXT: Color32 = Color32::from_rgb(0xFF, 0xCA, 0x3C);
const ORB_HP: Color32 = Color32::from_rgb(0xE2, 0x2C, 0x11);

const STAT_LVL: Color32 = Color32::from_rgb(0xE7, 0x7F, 0xED);
const STAT_XP: Color32 = Color32::from_rgb(0xCF, 0x85, 0xC7);

const BTN_BG: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
const BTN_BORDER: Color32 = Color32::from_rgb(0x37, 0x37, 0x37);
const BTN_HOVER_BG: Color32 = Color32::from_rgb(0x28, 0x21, 0x13);
const BTN_ICE_BG: Color32 = Color32::from_rgb(0x39, 0x39, 0x39);
const BTN_ICE_BORDER: Color32 = Color32::from_rgb(0x70, 0x70, 0x70);
const BTN_FUSE_BORDER: Color32 = Color32::from_rgb(0x71, 0x52, 0x19);

const GHOST: lab::Visual = lab::Visual {
    name: "Ghost",
    house: "Default",
    source: include_str!("../assets/visuals/ghost.expr"),
    srgb: [111; 3],
    hp: 1,
    pwr: 0,
    rarity: 0,
};
const FONT_MERRI_BYTES: &[u8] = include_bytes!("../assets/fonts/Merriweather_24pt-Medium.ttf");
const FONT_TYPE_BYTES: &[u8] = include_bytes!("../assets/fonts/SometypeMono-Regular.ttf");
const FONT_TYPE_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/SometypeMono-Bold.ttf");
const FONT_SYMBOLS_BYTES: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans-Bold.ttf");

pub fn visual_index_opt(name: &str) -> Option<usize> {
    if name == "Ghost" {
        Some(lab::VISUALS.len())
    } else {
        lab::visual_index(name)
    }
}

pub fn visual_index(name: &str) -> usize {
    visual_index_opt(name).expect("hero visual in catalog")
}
pub fn visual(i: usize) -> lab::Visual {
    if i == lab::VISUALS.len() {
        GHOST
    } else {
        lab::VISUALS[i]
    }
}

thread_local! {
    static SHOP_FONTS_READY: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn font_merri(size: f32) -> FontId {
    if SHOP_FONTS_READY.with(Cell::get) {
        FontId::new(size, FontFamily::Name("merri".into()))
    } else {
        FontId::proportional(size)
    }
}

pub(crate) fn font_type(size: f32) -> FontId {
    if SHOP_FONTS_READY.with(Cell::get) {
        FontId::new(size, FontFamily::Name("type".into()))
    } else {
        FontId::monospace(size)
    }
}

pub(crate) fn font_bold(size: f32) -> FontId {
    if SHOP_FONTS_READY.with(Cell::get) {
        FontId::new(size, FontFamily::Name("type_bold".into()))
    } else {
        FontId::monospace(size)
    }
}

pub(crate) fn sync_shop_fonts(ctx: &egui::Context) {
    let target = FontFamily::Name("type_bold".into());
    let ready = ctx.fonts_mut(|f| f.families().contains(&target));
    SHOP_FONTS_READY.with(|cell| cell.set(ready));
    if ready {
        return;
    }
    let key = Id::new("arena_shop_fonts_requested");
    if ctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        ctx.request_repaint();
        return;
    }
    let mut defs = FontDefinitions::default();
    let fallback: Vec<String> = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    defs.font_data.insert(
        "arena_merri".into(),
        Arc::new(FontData::from_static(FONT_MERRI_BYTES)),
    );
    defs.font_data.insert(
        "arena_type".into(),
        Arc::new(FontData::from_static(FONT_TYPE_BYTES)),
    );
    defs.font_data.insert(
        "arena_type_bold".into(),
        Arc::new(FontData::from_static(FONT_TYPE_BOLD_BYTES)),
    );
    defs.font_data.insert(
        "arena_symbols".into(),
        Arc::new(FontData::from_static(FONT_SYMBOLS_BYTES)),
    );

    let mut merri = vec!["arena_merri".to_owned(), "arena_symbols".to_owned()];
    merri.extend(fallback.iter().cloned());
    let mut regular = vec!["arena_type".to_owned(), "arena_symbols".to_owned()];
    regular.extend(fallback.iter().cloned());
    let mut bold = vec!["arena_type_bold".to_owned(), "arena_symbols".to_owned()];
    bold.extend(fallback.iter().cloned());

    defs.families.insert(FontFamily::Name("merri".into()), merri);
    defs.families.insert(FontFamily::Name("type".into()), regular);
    defs.families.insert(FontFamily::Name("type_bold".into()), bold);
    if let Some(prop) = defs.families.get_mut(&FontFamily::Proportional) {
        prop.insert(1.min(prop.len()), "arena_symbols".to_owned());
    }
    if let Some(mono) = defs.families.get_mut(&FontFamily::Monospace) {
        mono.insert(1.min(mono.len()), "arena_symbols".to_owned());
    }

    ctx.set_fonts(defs);
    ctx.data_mut(|d| d.insert_temp(key, true));
    ctx.request_repaint();
}

pub(crate) fn hero_color(name: &str) -> Color32 {
    if let Some(idx) = visual_index_opt(name) {
        let [r, g, b] = visual(idx).srgb;
        return Color32::from_rgb(r, g, b);
    }
    let srgb = match name {
        "Treant" => arena::director::COLOR_THORNS,
        "Skeleton" => arena::director::COLOR_PLAGUE,
        "Doomguard" => arena::director::COLOR_DOOM,
        "Guardian Angel" => arena::director::COLOR_SHIELD,
        _ => [0x9A, 0xA8, 0xBC],
    };
    Color32::from_rgb(srgb[0], srgb[1], srgb[2])
}

pub(crate) fn tint_color(c: Color32) -> Color32 {
    mix_color(c, Color32::WHITE, 0.17)
}

fn effect_tint_color(c: Color32) -> Color32 {
    mix_color(c, Color32::WHITE, 0.23)
}

fn border_tint_color(c: Color32) -> Color32 {
    mix_color(c, Color32::from_rgb(0x33, 0x33, 0x33), 0.20)
}

/// 2024 multicolor fused name segments (`aaa319acf:src/plugins/unit.rs` & `Arena-shop.html`).
pub fn fused_name_segments(u: &FusedUnit) -> Vec<(String, Color32)> {
    if u.bases.len() == 1 {
        let name = &u.bases[0];
        return vec![(name.clone(), tint_color(hero_color(name)))];
    }
    u.bases
        .iter()
        .enumerate()
        .map(|(i, base)| {
            let mid = base.len() / 2;
            let slice = if i == 0 { &base[..mid] } else { &base[mid..] };
            let capped: String = slice.chars().take(3).collect();
            (capped, tint_color(hero_color(base)))
        })
        .collect()
}

#[cfg(any(test, target_arch = "wasm32"))]
pub fn fused_name_plain(u: &FusedUnit) -> String {
    fused_name_segments(u)
        .into_iter()
        .map(|(s, _)| s)
        .collect()
}

fn fused_name_job(u: &FusedUnit, font: FontId, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    for (part, color) in fused_name_segments(u) {
        job.append(&part, 0.0, TextFormat::simple(font.clone(), color));
    }
    job
}

fn base_tier_and_house(base: &str) -> (Option<u8>, &'static str, Color32) {
    if let Some(h) = HeroPool::default_pool().get(base) {
        (Some(h.tier), h.house.as_str(), hero_color(base))
    } else if let Some(idx) = visual_index_opt(base) {
        let v = visual(idx);
        (None, v.house, Color32::from_rgb(v.srgb[0], v.srgb[1], v.srgb[2]))
    } else {
        let house = match base {
            "Treant" => "Druids · Token",
            "Skeleton" => "Death Knights · Token",
            "Doomguard" => "Warlocks · Token",
            "Guardian Angel" => "Paladins · Token",
            "Plain" => "Creature",
            _ => "Token",
        };
        (None, house, hero_color(base))
    }
}

fn houses_job(u: &FusedUnit, size: f32, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    for (idx, base) in u.bases.iter().enumerate() {
        if idx > 0 {
            job.append(" + ", 0.0, TextFormat::simple(font_type(size), SUB));
        }
        let (tier, house, col) = base_tier_and_house(base);
        if let Some(t) = tier {
            job.append(
                tier_roman(t),
                0.0,
                TextFormat::simple(font_bold(size), tier_text_color(t)),
            );
            job.append(" ", 0.0, TextFormat::simple(font_type(size), SUB));
        }
        job.append(
            house,
            0.0,
            TextFormat::simple(font_type(size), tint_color(col)),
        );
    }
    job
}

fn effect_label_parts(effect: Effect) -> (&'static str, Option<String>) {
    match effect {
        Effect::SummonTreant(_) => ("Summon Treant", None),
        Effect::SummonTreantCapped { max, .. } => ("Summon Treant", Some(format!("max {max}"))),
        Effect::SummonGuardianAngel(_) => ("Summon Guardian Angel", None),
        Effect::Summon { power, health } => ("Summon", Some(format!("{power}/{health}"))),
        Effect::Mend(0) => ("Mend", None),
        Effect::Mend(bonus) => ("Mend", Some(format!("+{bonus}"))),
        Effect::BlessingPerLivingEnemy(1) => ("Blessing", Some("/enemy".into())),
        Effect::BlessingPerLivingEnemy(n) => ("Blessing", Some(format!("{n}/enemy"))),
        Effect::LevelDamage(0) => ("Level Damage", None),
        Effect::LevelDamage(bonus) => ("Level Damage", Some(format!("+{bonus}"))),
        Effect::PowerDamage => ("Power Damage", None),
        Effect::FullCopy => ("Full Copy", None),
        Effect::Ritual => ("Ritual", None),
        Effect::Betray => ("Betray", None),
        Effect::SummonSkeleton => ("Summon Skeleton", None),
        Effect::DoomTick | Effect::DoomExpire => ("Doom", None),
        other => {
            let (name, val) = other.parts();
            (name, Some(val.to_string()))
        }
    }
}

fn effect_definition(effect: Effect) -> String {
    match effect {
        Effect::Strength(_) => "Gain 1 power per charge.".into(),
        Effect::Vitality(_) => "Gain 1 HP per charge.".into(),
        Effect::Weakness(_) => "Lose 1 power per charge.".into(),
        Effect::Expose(_) => "Take 1 extra damage per hit per charge.".into(),
        Effect::Amnesia(_) => "Remove one charge from every positive and negative status.".into(),
        Effect::Decay(_) => "Lose 1 HP per charge.".into(),
        Effect::MagicMissile(n) => format!("Deal {n} damage."),
        Effect::Shield(_) => "Absorb 1 damage per charge.".into(),
        Effect::Blessing(_) => "Gain 1 power and 1 HP per charge.".into(),
        Effect::BlessingPerLivingEnemy(n) => {
            format!("Apply {n} Blessing per living enemy at resolution.")
        }
        Effect::Growth(_) => "Gain 1 power and 1 HP per charge (separate from Blessing).".into(),
        Effect::Thorns(_) => "When wounded, deal 1 damage per charge to the attacker.".into(),
        Effect::Petrify(_) => {
            "The next hit that wounds the target also removes half its remaining HP, rounded down."
                .into()
        }
        Effect::Mend(0) => "Restore wounds equal to power, up to max HP.".into(),
        Effect::Mend(b) => format!("Restore wounds equal to power + {b}, up to max HP."),
        Effect::Siphon(_) => "Drain HP from the target and add it to self.".into(),
        Effect::Charge(_) => "Add charges to every active status on the target.".into(),
        Effect::Rob(_) => "Steal charges of every positive status onto self.".into(),
        Effect::Plague(_) => {
            "At end of turn, old charges deal damage; dying with Plague summons a 1/4 Skeleton at the opposite front."
                .into()
        }
        Effect::RemovePlague(n) => {
            format!("Remove up to {n} Plague charges (oldest eligible charges first).")
        }
        Effect::Doom(n) => {
            format!("Add {n} Doom charges; ticks down at end of turn and at 1 kills the bearer to summon a 10/10 Doomguard at caster's front.")
        }
        Effect::FullCopy => {
            "Copy the target's current stats, wounds, level, active statuses and ability for this battle."
                .into()
        }
        Effect::Ritual => {
            "Sacrifice self and the target directly to summon a 10/10 Doomguard in the target's slot."
                .into()
        }
        Effect::Betray => "The target deals its power as damage to its living adjacent allies.".into(),
        Effect::LevelDamage(0) => "Deal damage equal to this unit's level.".into(),
        Effect::LevelDamage(b) => format!("Deal damage equal to this unit's level + {b}."),
        Effect::PowerDamage => "Deal damage equal to this unit's power.".into(),
        Effect::SummonGuardianAngel(s) => {
            format!("Summon a 10/1 Guardian Angel with Shield {s} at the selected slot.")
        }
        Effect::SummonTreant(t) => {
            format!("Summon a 0/3 Treant with Thorns {t} at the selected slot.")
        }
        Effect::SummonTreantCapped { thorns, max } => {
            format!("Summon a 0/3 Treant with Thorns {thorns} (max {max} per battle per copy).")
        }
        Effect::Summon { power, health } => {
            format!("Summon a {power}/{health} token at the selected slot.")
        }
        Effect::ThornsRetaliation(_) => "Retaliation damage from active Thorns.".into(),
        Effect::PlagueTick(_) => "End-of-turn damage from active Plague charges.".into(),
        Effect::SummonSkeleton => "Summon a 1/4 Skeleton at the opposite front.".into(),
        Effect::DoomTick => "End-of-turn Doom countdown tick.".into(),
        Effect::DoomExpire => "Doom expires, killing the bearer and summoning a 10/10 Doomguard.".into(),
        Effect::Fatigue(_) => "End-of-turn arena fatigue damage.".into(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum InspectTarget {
    Offer(usize),
    Team(usize),
    Crown(usize),
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Selection {
    #[default]
    None,
    StackOffer(usize),
    StackTeam(usize),
    Fuse(usize),
    Fusion(usize, usize, [i8; 3]),
    Inspect(InspectTarget),
    Crown,
}

#[derive(Clone, Copy)]
struct DragState {
    from: usize,
    origin: Pos2,
    active: bool,
}

#[derive(Clone, Copy)]
struct HoverState {
    target: InspectTarget,
    since: f64,
}

#[derive(Resource)]
pub struct Session {
    tower: Tower,
    seeded_tower: bool,
    run: Option<Run>,
    saved: Option<(Duel, [usize; 2], bool)>,
    selection: Selection,
    last: Option<(Fight, ResultKind, u32)>,
    serial: u64,
    drag: Option<DragState>,
    hover: Option<HoverState>,
    offers_scroll_key: Option<(u64, u32, usize, u8)>,
    offers_scroll_init: u8,
    team_scroll_key: Option<(u64, u32, usize, u8)>,
    team_scroll_init: u8,
    last_shop_content_h: f32,
    last_shop_viewport_h: f32,
    online: Option<OnlineContext>,
}

impl Default for Session {
    fn default() -> Self {
        let tower = Tower::seeded();
        let seeded_tower = tower.height() > tower.initial_len();
        Self {
            tower,
            seeded_tower,
            run: None,
            saved: None,
            selection: Selection::None,
            last: None,
            serial: 0,
            drag: None,
            hover: None,
            offers_scroll_key: None,
            offers_scroll_init: 0,
            team_scroll_key: None,
            team_scroll_init: 0,
            last_shop_content_h: 0.0,
            last_shop_viewport_h: 0.0,
            online: None,
        }
    }
}

impl Session {
    pub fn active(&self) -> bool {
        self.saved.is_some()
    }

    pub fn in_shop(&self) -> bool {
        if !self.active() {
            return false;
        }
        if let Some(ref online) = self.online
            && (online.replay_battle.is_some() || online.pending_battle.is_some())
        {
            return false;
        }
        self.run.as_ref().is_some_and(|r| r.fight().is_none())
    }

    pub fn active_fight(&self) -> Option<Fight> {
        if !self.active() {
            return None;
        }
        if let Some(ref online) = self.online {
            if let Some(ref b) = online.replay_battle {
                return Some(b.fight_kind);
            }
            if let Some(ref b) = online.pending_battle {
                return Some(b.fight_kind);
            }
        }
        self.run.as_ref()?.fight()
    }

    fn is_online(&self) -> bool {
        self.online.is_some()
    }

    fn crown_units(&self) -> &[arena::duel::Unit] {
        if let Some(ref online) = self.online
            && let Some(ref tower) = online.tower
        {
            return &tower.crown.team;
        }
        self.tower.crown()
    }

    fn tower_height(&self) -> u32 {
        if let Some(ref online) = self.online
            && let Some(ref tower) = online.tower
        {
            return tower.height;
        }
        self.tower.height()
    }

    fn current_has_boss(&self) -> bool {
        if let Some(ref online) = self.online {
            return online.has_boss;
        }
        self.run
            .as_ref()
            .is_some_and(|r| self.tower.has_boss(r.shop.floor))
    }

    #[cfg(target_arch = "wasm32")]
    pub fn clear_online_busy(&mut self) {
        if let Some(ref mut online) = self.online {
            online.busy = false;
            online.pending_inspect_team = None;
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn apply_online_sync(
        &mut self,
        payload: OnlineSyncPayload,
        duel: &mut Duel,
        lineup: &mut Lineup,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
    ) {
        if !self.active() {
            self.enter(duel, lineup, tuning);
        }
        let ctx = self.online.get_or_insert_with(OnlineContext::default);
        let prev_pending_id = ctx.pending_battle.as_ref().map(|b| b.id.clone());
        let was_replay = ctx.replay_battle.is_some();
        let pending_inspect = ctx.pending_inspect_team.take();
        ctx.busy = false;
        ctx.replay_battle = None;
        ctx.dev_mode = payload.dev_mode;
        if payload.player.is_some() {
            ctx.player = payload.player;
        }
        if payload.tower.is_some() {
            ctx.tower = payload.tower;
        }
        if let Some(snap) = payload.run {
            let team_len = snap.run.shop.team.len();
            if let Some(idx) = pending_inspect
                && matches!(self.selection, Selection::Inspect(InspectTarget::Team(_)))
                && idx < team_len
            {
                self.selection = Selection::Inspect(InspectTarget::Team(idx));
            }
            ctx.has_boss = snap.has_boss;
            if let Some(ref lf) = snap.last_fight {
                self.last = Some((lf.kind, lf.outcome, lf.floor));
                ctx.last_battle_id = Some(lf.battle_id.clone());
                ctx.last_opponent = Some(lf.opponent_name.clone());
            } else {
                self.last = None;
                ctx.last_battle_id = None;
                ctx.last_opponent = None;
            }
            let new_pending = snap.pending_battle.clone();
            ctx.pending_battle = snap.pending_battle;
            self.run = Some(snap.run);

            if let Some(battle) = new_pending {
                if prev_pending_id.as_deref() != Some(battle.id.as_str()) || was_replay {
                    self.selection = Selection::None;
                    self.drag = None;
                    self.hover = None;
                    let teams = [battle.left_team, battle.right_team];
                    lineup.0 = teams.each_ref().map(Vec::len);
                    duel.teams = teams;
                    duel.seed = battle.seed;
                    audio.stop_all();
                    audio.play(
                        crate::audio::Cue::BattleStart,
                        tuning.weight,
                        tuning.muted,
                        tuning.volume,
                    );
                    if let Some(cue) = duel.replay_with_tuning(lineup.0, tuning) {
                        audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
                    }
                }
            } else if prev_pending_id.is_some() || was_replay {
                self.selection = Selection::None;
                self.drag = None;
                self.hover = None;
                audio.stop_all();
                duel.reset_preview();
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn open_online_replay(
        &mut self,
        battle: OnlineBattle,
        duel: &mut Duel,
        lineup: &mut Lineup,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
    ) {
        if !self.active() {
            self.enter(duel, lineup, tuning);
        }
        let ctx = self.online.get_or_insert_with(OnlineContext::default);
        ctx.busy = false;
        let teams = [battle.left_team.clone(), battle.right_team.clone()];
        let seed = battle.seed;
        ctx.replay_battle = Some(battle);
        self.selection = Selection::None;
        self.drag = None;
        self.hover = None;
        lineup.0 = teams.each_ref().map(Vec::len);
        duel.teams = teams;
        duel.seed = seed;
        audio.stop_all();
        audio.play(
            crate::audio::Cue::BattleStart,
            tuning.weight,
            tuning.muted,
            tuning.volume,
        );
        if let Some(cue) = duel.replay_with_tuning(lineup.0, tuning) {
            audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
        }
    }

    pub fn enter(&mut self, duel: &mut Duel, lineup: &mut Lineup, tuning: &mut StrikeTuning) {
        self.saved = Some((std::mem::take(duel), lineup.0, tuning.loop_replay));
        tuning.loop_replay = false;
        lineup.0 = [1, 1];
        if self.run.is_none() {
            self.restart()
        }
    }

    fn switch_tower(&mut self, seeded: bool) {
        self.tower = if seeded {
            Tower::seeded()
        } else {
            Tower::default()
        };
        self.seeded_tower = seeded && self.tower.height() > self.tower.initial_len();
        self.restart();
    }

    fn restart(&mut self) {
        self.serial += 1;
        self.run = Some(Run::new(self.serial, PLAYTEST));
        self.selection = Selection::None;
        self.last = None;
        self.drag = None;
        self.hover = None;
        self.offers_scroll_key = None;
        self.offers_scroll_init = 0;
        self.team_scroll_key = None;
        self.team_scroll_init = 0;
    }

    /// Deterministic verification states for automated visual capture (WASM inspect & tests).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn load_test_scenario(&mut self, name: &str) {
        use arena::tier_one::hero;
        self.serial += 1;
        let mut run = Run::new(self.serial, PLAYTEST);
        self.selection = Selection::None;
        self.last = None;
        self.drag = None;
        self.hover = None;
        self.offers_scroll_key = None;
        self.offers_scroll_init = 0;
        self.team_scroll_key = None;
        self.team_scroll_init = 0;

        let make_unit = |hero_name: &str, lvl: u32, xp: u32| {
            let mut u = hero(hero_name).to_fused();
            while u.lvl < lvl {
                u.add_xp(u.lvl);
            }
            u.xp = xp;
            u
        };
        let make_offer = |hero_name: &str, frozen: bool| {
            Some(arena::shop::Offer {
                hero: hero(hero_name),
                frozen,
            })
        };
        let make_tower = |floors: usize| {
            let ghost = FusedUnit::custom(
                "Ghost",
                arena::duel::Creature {
                    power: 0,
                    health: 1,
                },
                vec![],
                vec![],
                vec![],
            );
            let initial: Vec<Vec<arena::duel::Unit>> = (1..=3.min(floors))
                .map(|n| {
                    (0..n)
                        .map(|art| arena::duel::Unit::from_fused(art, ghost.clone()))
                        .collect()
                })
                .collect();
            let mut tower_floors: Vec<arena::run::Floor> = initial
                .iter()
                .map(|_| arena::run::Floor {
                    boss: None,
                    challengers: vec![],
                })
                .collect();
            let boss_stub = vec![arena::duel::Unit::from_hero(0, hero("Fighter"))];
            for _ in initial.len()..floors {
                tower_floors.push(arena::run::Floor {
                    boss: Some(boss_stub.clone()),
                    challengers: vec![boss_stub.clone()],
                });
            }
            Tower::from_floors(initial, tower_floors)
        };
        self.tower = Tower::default();
        self.seeded_tower = false;

        match name {
            "opening" => {
                // True Floor 1 opening shop (5G, 3 offers, empty team, ∞ free rerolls)
            }
            "mid_run" => {
                self.tower = make_tower(8);
                run.shop.floor = 4;
                run.shop.gold = 5;
                run.shop.free = 2;
                run.lives = 3;
                run.streak = 2;
                self.last = Some((Fight::Climb, ResultKind::Win, 3));
                run.shop.team = vec![
                    make_unit("Fighter", 2, 0),
                    make_unit("Prepper", 2, 0),
                    make_unit("Cursed", 1, 0),
                    make_unit("Spore", 1, 0),
                ];
                run.shop.offers = vec![
                    make_offer("Spore", false),
                    make_offer("Hypnotist", false),
                    make_offer("Pleader", true),
                    make_offer("Prepper", false),
                ];
            }
            "six_offers" => {
                self.tower = make_tower(12);
                run.shop.floor = 10;
                run.shop.gold = 9;
                run.shop.free = 1;
                run.lives = 3;
                run.recoveries = 1;
                run.streak = 4;
                self.last = Some((Fight::Climb, ResultKind::Win, 9));
                let a = make_unit("Fighter", 2, 0);
                let b = make_unit("Spore", 2, 0);
                let mut fused = FusedUnit::fuse_checked(
                    &a,
                    &b,
                    FusionChoice::from_i8(-1, 1, 0).unwrap(),
                )
                .unwrap();
                fused.add_xp(1);
                run.shop.team = vec![
                    fused,
                    make_unit("Pleader", 2, 0),
                    make_unit("Hypnotist", 2, 0),
                    make_unit("Caster", 1, 0),
                    make_unit("Apostate", 1, 0),
                ];
                run.shop.offers = vec![
                    make_offer("Spore", false),
                    make_offer("Custodian", false),
                    make_offer("Vixen", true),
                    make_offer("Folla", false),
                    make_offer("Hand", false),
                    make_offer("Caster", false),
                ];
            }
            "overflow" => {
                self.tower = make_tower(10);
                run.shop.floor = 7;
                run.shop.gold = 6;
                run.shop.free = 0;
                run.lives = 2;
                run.recoveries = 1;
                run.streak = 1;
                run.shop.team = vec![
                    make_unit("Fighter", 2, 0),
                    make_unit("Pleader", 2, 0),
                    make_unit("Spore", 1, 0),
                    make_unit("Cursed", 1, 0),
                    make_unit("Apostate", 1, 0),
                    make_unit("Caster", 1, 0),
                    make_unit("Syren", 1, 0),
                ];
                run.shop.offers = vec![
                    make_offer("Fighter", false),
                    None,
                    make_offer("Hand", true),
                    make_offer("Victim", false),
                    make_offer("Prepper", false),
                ];
            }
            "mixed_fusion" => {
                self.tower = make_tower(10);
                run.shop.floor = 9;
                run.shop.gold = 7;
                run.shop.free = 1;
                run.lives = 3;
                let a = make_unit("Fighter", 2, 0);
                let b = make_unit("Folla", 2, 0);
                run.shop.team = vec![a, b, make_unit("Spore", 2, 0)];
                self.selection = Selection::Fusion(0, 1, [-1, 1, 0]);
            }
            "long_repeated" => {
                self.tower = make_tower(12);
                run.shop.floor = 10;
                run.shop.gold = 8;
                run.shop.free = 0;
                let a = make_unit("Syren", 2, 0);
                let b = make_unit("Cursed", 2, 0);
                let mut f1 = FusedUnit::fuse_checked(
                    &a,
                    &b,
                    FusionChoice::from_i8(0, -1, 1).unwrap(),
                )
                .unwrap();
                f1.add_xp(5);
                let c = make_unit("Spore", 2, 0);
                let d = make_unit("Vixen", 2, 0);
                let mut f2 = FusedUnit::fuse_checked(
                    &c,
                    &d,
                    FusionChoice::from_i8(-1, 1, 0).unwrap(),
                )
                .unwrap();
                f2.add_xp(5);
                run.shop.team = vec![f1, f2];
                self.selection = Selection::Fusion(0, 1, [-1, 1, 0]);
            }
            "inspect_fused" => {
                self.tower = make_tower(10);
                run.shop.floor = 9;
                run.shop.gold = 7;
                run.shop.free = 1;
                let a = make_unit("Fighter", 2, 0);
                let b = make_unit("Spore", 2, 0);
                let mut fused = FusedUnit::fuse_checked(
                    &a,
                    &b,
                    FusionChoice::from_i8(-1, 1, 0).unwrap(),
                )
                .unwrap();
                fused.add_xp(2);
                run.shop.team = vec![fused, make_unit("Pleader", 2, 0), make_unit("Cursed", 1, 0)];
                run.shop.offers = vec![
                    make_offer("Spore", false),
                    make_offer("Hypnotist", false),
                    make_offer("Pleader", true),
                    make_offer("Prepper", false),
                ];
                self.selection = Selection::Inspect(InspectTarget::Team(0));
            }
            "crown" => {
                run.shop.floor = self.tower.height();
                run.shop.gold = 5;
                run.shop.team = vec![make_unit("Fighter", 2, 0), make_unit("Spore", 1, 0)];
                self.selection = Selection::Crown;
            }
            _ => {}
        }
        self.run = Some(run);
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn debug_state(&self) -> serde_json::Value {
        let r = self.run.as_ref();
        serde_json::json!({
            "active": self.active(),
            "in_shop": self.in_shop(),
            "over": r.is_some_and(Run::over),
            "fight": r.and_then(Run::fight).map(|kind| format!("{kind:?}")),
            "floor": r.map(|r| r.shop.floor),
            "gold": r.map(|r| r.shop.gold),
            "free": r.map(|r| r.shop.free),
            "lives": r.map(|r| r.lives),
            "recoveries": r.map(|r| r.recoveries),
            "streak": r.map(|r| r.streak),
            "tower_height": self.tower.height(),
            "seeded_tower": self.seeded_tower,
            "has_boss": r.map(|r| self.tower.has_boss(r.shop.floor)),
            "selection": format!("{:?}", self.selection),
            "offers": r.map(|r| r.shop.offers.iter().map(|o| o.as_ref().map(|o| (o.hero.name.as_str(), o.frozen))).collect::<Vec<_>>()),
            "team": r.map(|r| r.shop.team.iter().map(|u| serde_json::json!({
                "name": fused_name_plain(u),
                "bases": u.bases,
                "pwr": u.pwr,
                "hp": u.hp,
                "lvl": u.lvl,
                "xp": u.xp,
                "tier": fused_tier(u),
            })).collect::<Vec<_>>()),
            "shop_content_h": self.last_shop_content_h,
            "shop_viewport_h": self.last_shop_viewport_h,
        })
    }

    /// Return true when the battlefield overlay should be hidden.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        lab: &mut Lab,
        d: &mut Duel,
        lineup: &mut Lineup,
        t: &mut StrikeTuning,
        audio: &mut AudioEngine,
    ) -> bool {
        #[cfg(target_arch = "wasm32")]
        CONTROLS.with_borrow_mut(Vec::clear);
        sync_shop_fonts(ctx);

        // Standalone shareable battle replay viewer (/b/<id> or Crown activity Watch)
        if let Some(replay) = self
            .online
            .as_ref()
            .and_then(|o| o.replay_battle.clone())
        {
            lab.gallery_state.visible_tiles.clear();
            let has_run = self.run.is_some()
                && self
                    .online
                    .as_ref()
                    .and_then(|o| o.player.as_ref())
                    .is_some();
            if let Some(result) = d.result() {
                match replay_end_panel(ctx, &replay, result, &d.title(t), has_run) {
                    Some(ReplayEndAction::Replay) => {
                        audio.stop_for_replay();
                        d.seek(0., t, lineup.0);
                        d.paused = false;
                        audio.play(crate::audio::Cue::BattleStart, t.weight, t.muted, t.volume);
                        audio.play(crate::audio::Cue::Windup, t.weight, t.muted, t.volume);
                    }
                    Some(ReplayEndAction::Share) => {
                        online::emit_copy_replay(&replay.id);
                        audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                    }
                    Some(ReplayEndAction::Exit) => {
                        if let Some(ref mut o) = self.online {
                            o.replay_battle = None;
                        }
                        audio.stop_all();
                        audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        d.reset_preview();
                        online::emit_exit_replay();
                        return true;
                    }
                    None => {}
                }
                return false;
            }
            let key = |k| ctx.input(|i| i.modifiers.is_none() && i.key_pressed(k));
            let kind_lbl = match replay.fight_kind {
                Fight::Climb => "Climb",
                Fight::Boss => "Boss",
                Fight::Champion => "Final",
            };
            egui::Area::new("replay_battle".into())
                .anchor(Align2::CENTER_TOP, [0., 10.])
                .show(ctx, |ui| {
                    ui.spacing_mut().interact_size.y = 34.;
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(format!(
                            "Replay · F{} {} · {} vs {}",
                            replay.floor, kind_lbl, replay.left_name, replay.right_name
                        ));
                        let pause = if d.paused { "Resume" } else { "Pause" };
                        if track_control(pause, ui.button(pause)).clicked() || key(egui::Key::P) {
                            d.paused = !d.paused;
                            audio.stop_all();
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        }
                        if ui.button(format!("{}×", d.speed)).clicked() {
                            let speeds = crate::sandbox::SPEEDS;
                            let i = speeds.iter().position(|v| *v == d.speed).unwrap_or(0);
                            d.speed = speeds[(i + 1) % speeds.len()];
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        }
                        if ui.button("Copy link").clicked() {
                            online::emit_copy_replay(&replay.id);
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        }
                        let exit_lbl = if has_run { "Back to Run" } else { "Play Arena" };
                        if ui.button(exit_lbl).clicked() || key(egui::Key::Escape) {
                            if let Some(ref mut o) = self.online {
                                o.replay_battle = None;
                            }
                            audio.stop_all();
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                            d.reset_preview();
                            online::emit_exit_replay();
                        }
                    });
                    if d.paused {
                        ui.horizontal(|ui| {
                            if ui.button("Previous beat").clicked() || key(egui::Key::OpenBracket) {
                                d.step_beat(false, t, lineup.0);
                                audio.play(crate::audio::Cue::MoveLeft, t.weight, t.muted, t.volume);
                            }
                            if track_control("Next beat", ui.button("Next beat")).clicked()
                                || key(egui::Key::CloseBracket)
                            {
                                d.step_beat(true, t, lineup.0);
                                audio.play(crate::audio::Cue::MoveRight, t.weight, t.muted, t.volume);
                            }
                        });
                        if let Some(beat) = d.current_beat(t) {
                            ui.label(beat.label);
                        }
                    }
                });
            return false;
        }

        let is_online = self.is_online();
        let online_busy = self.online.as_ref().is_some_and(|o| o.busy);
        let pending_battle = self
            .online
            .as_ref()
            .and_then(|o| o.pending_battle.clone());
        let crown_len = self.crown_units().len();

        let r = self.run.as_mut().unwrap();
        let floor = r.shop.floor;
        if let Some(kind) = r.fight() {
            lab.gallery_state.visible_tiles.clear();
            if let Some(result) = d.result() {
                let battle_id = pending_battle.as_ref().map(|b| b.id.as_str());
                let opp_name = pending_battle.as_ref().map(|b| b.right_name.as_str());
                match end_panel(ctx, r, kind, result, &d.title(t), battle_id, opp_name, online_busy) {
                    Some(EndAction::Finish) => {
                        if is_online {
                            if let Some(ref mut o) = self.online {
                                o.busy = true;
                            }
                            online::emit_settle();
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                            return false;
                        }
                        r.settle(&mut self.tower, result);
                        self.last = Some((kind, result, floor));
                        self.selection = Selection::None;
                        self.drag = None;
                        self.hover = None;
                        audio.stop_all();
                        audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        d.reset_preview();
                        return true;
                    }
                    Some(EndAction::Replay) => {
                        audio.stop_for_replay();
                        d.seek(0., t, lineup.0);
                        d.paused = false;
                        audio.play(crate::audio::Cue::BattleStart, t.weight, t.muted, t.volume);
                        audio.play(crate::audio::Cue::Windup, t.weight, t.muted, t.volume);
                    }
                    Some(EndAction::Share) => {
                        if let Some(bid) = battle_id {
                            online::emit_copy_replay(bid);
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        }
                    }
                    None => {}
                }
                return false;
            }
            let key = |k| ctx.input(|i| i.modifiers.is_none() && i.key_pressed(k));
            let counts = d.display_counts(lineup.0, t);
            let field = crate::field::Field::new(
                Vec2::new(ctx.content_rect().width(), ctx.content_rect().height()),
                &Lineup(counts),
            );
            let side = if field.is_stacked() { "top" } else { "left" };
            let battle_header = if let Some(ref b) = pending_battle {
                let tag = match b.fight_kind {
                    Fight::Climb => "",
                    Fight::Boss => " Boss",
                    Fight::Champion => " Final",
                };
                format!("F{floor}{tag} · {} vs {} ({side})", b.left_name, b.right_name)
            } else {
                format!("F{floor} · You on {side}")
            };
            egui::Area::new("run_battle".into())
                .anchor(Align2::CENTER_TOP, [0., 10.])
                .show(ctx, |ui| {
                    ui.spacing_mut().interact_size.y = 34.;
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&battle_header);
                        let pause = if d.paused { "Resume" } else { "Pause" };
                        if track_control(pause, ui.button(pause))
                            .on_hover_text("P · Pause or resume")
                            .clicked() || key(egui::Key::P)
                        {
                            d.paused = !d.paused;
                            audio.stop_all();
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        }
                        if ui.button(format!("{}×", d.speed)).clicked() {
                            let speeds = crate::sandbox::SPEEDS;
                            let i = speeds.iter().position(|v| *v == d.speed).unwrap_or(0);
                            d.speed = speeds[(i + 1) % speeds.len()];
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        }
                        if ui
                            .button(if t.muted { "Sound off" } else { "Sound on" })
                            .clicked() || key(egui::Key::M)
                        {
                            t.muted = !t.muted;
                            if t.muted {
                                audio.stop_all();
                            } else {
                                audio.play(crate::audio::Cue::Click, t.weight, false, t.volume);
                            }
                            audio.sync_music(t.muted, t.music_muted, t.volume, t.music_volume, false);
                        }
                        if ui
                            .add_enabled(
                                !t.muted,
                                egui::Button::new(if t.music_muted || t.muted {
                                    "Music off"
                                } else {
                                    "Music on"
                                }),
                            )
                            .clicked()
                        {
                            t.music_muted = !t.music_muted;
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                            audio.sync_music(t.muted, t.music_muted, t.volume, t.music_volume, false);
                        }
                    });
                    if d.paused {
                        ui.horizontal(|ui| {
                            if ui.button("Previous beat").clicked() || key(egui::Key::OpenBracket) {
                                d.step_beat(false, t, lineup.0);
                                audio.play(crate::audio::Cue::MoveLeft, t.weight, t.muted, t.volume);
                            }
                            if track_control("Next beat", ui.button("Next beat")).clicked()
                                || key(egui::Key::CloseBracket)
                            {
                                d.step_beat(true, t, lineup.0);
                                audio.play(crate::audio::Cue::MoveRight, t.weight, t.muted, t.volume);
                            }
                        });
                        if let Some(beat) = d.current_beat(t) {
                            ui.label(beat.label);
                        }
                    } else if d.teams[1].first().and_then(|u| u.hero.as_ref())
                        .is_some_and(|h| h.primary_base() == "Ghost")
                    {
                        ui.label("Surviving Ghosts gain +1 power and +1 HP each turn.");
                    }
                });
            return false;
        }

        // Escape closes any active modal or selection.
        let mut sfx_queue: Vec<crate::audio::Cue> = Vec::new();
        if self.selection != Selection::None
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.selection = match self.selection {
                Selection::Inspect(InspectTarget::Crown(_)) => Selection::Crown,
                _ => Selection::None,
            };
            self.hover = None;
            sfx_queue.push(crate::audio::Cue::Click);
        }

        // Validate selection indices against live state (e.g. if a unit was sold/fused).
        match self.selection {
            Selection::StackOffer(i) if r.shop.offers.get(i).and_then(|o| o.as_ref()).is_none() => {
                self.selection = Selection::None;
            }
            Selection::StackTeam(i) | Selection::Fuse(i) if i >= r.shop.team.len() => {
                self.selection = Selection::None;
            }
            Selection::Fusion(a, b, _)
                if a >= r.shop.team.len() || b >= r.shop.team.len() || a == b =>
            {
                self.selection = Selection::None;
            }
            Selection::Inspect(InspectTarget::Offer(i))
                if r.shop.offers.get(i).and_then(|o| o.as_ref()).is_none() =>
            {
                self.selection = Selection::None;
            }
            Selection::Inspect(InspectTarget::Team(i)) if i >= r.shop.team.len() => {
                self.selection = Selection::None;
            }
            Selection::Inspect(InspectTarget::Crown(i)) if i >= crown_len => {
                self.selection = Selection::Crown;
            }
            _ => {}
        }

        let modal_open = matches!(
            self.selection,
            Selection::Inspect(_) | Selection::Fusion(_, _, _) | Selection::Crown
        );
        if modal_open {
            self.drag = None;
            self.hover = None;
        }

        let tiles = &mut lab.gallery_state.visible_tiles;
        tiles.clear();

        // Render the shop panel.
        let screen_rect = ctx.content_rect();
        let screen = Vec2::new(screen_rect.width(), screen_rect.height());
        let now = ctx.input(|i| i.time);
        let mut action = ShopAction::default();
        let mut hovered_this_frame: Option<(InspectTarget, Rect)> = None;
        let mut team_slot_rects: Vec<(usize, Rect)> = Vec::new();
        let mut arena_rect = screen_rect;

        // Precompute exact vertical button/ability rows so desktop shop fits without
        // a vertical scrollbar even when height is lower and Fuse/Stack buttons appear.
        let shop_over = r.over();
        let offer_btn_rows: usize = if shop_over {
            0
        } else if r
            .shop
            .offers
            .iter()
            .flatten()
            .any(|o| r.shop.team.iter().any(|u| matches(u, o.hero)))
        {
            3
        } else {
            2
        };
        let team_btn_rows: usize = if shop_over || r.shop.team.is_empty() {
            0
        } else if self.selection != Selection::None {
            1
        } else {
            r.shop
                .team
                .iter()
                .enumerate()
                .map(|(i, u)| {
                    let fuse_row = usize::from(
                        r.shop
                            .team
                            .iter()
                            .enumerate()
                            .any(|(j, b)| j != i && FusedUnit::can_fuse(u, b)),
                    );
                    let stack_row = usize::from(
                        (0..r.shop.team.len()).any(|j| r.shop.can_stack(i, j)),
                    );
                    1 + fuse_row + stack_row
                })
                .max()
                .unwrap_or(1)
        };
        let max_ab_lines: usize = if shop_over {
            0
        } else {
            r.shop
                .offers
                .iter()
                .flatten()
                .map(|o| {
                    let u = o.hero.to_fused();
                    let extra = u
                        .effects
                        .iter()
                        .filter(|e| {
                            matches!(
                                e,
                                Effect::SummonGuardianAngel(_)
                                    | Effect::SummonTreant(_)
                                    | Effect::SummonTreantCapped { .. }
                            )
                        })
                        .count();
                    3 + extra
                })
                .max()
                .unwrap_or(3)
        };
        let has_empty_team_hint = r.shop.team.is_empty() && !shop_over;
        let muted_now = t.muted;
        let music_muted_now = t.music_muted;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_ARENA))
            .show(ctx, |ui| {
                ui.style_mut().interaction.selectable_labels = false;
                ui.style_mut().visuals.override_text_color = Some(INK);

                let win_w = ui.available_width();
                let layout = LayoutMetrics::for_shop(
                    win_w,
                    screen.y,
                    offer_btn_rows,
                    team_btn_rows,
                    max_ab_lines,
                    has_empty_team_hint,
                );
                let content_w = win_w.min(1280.0);
                let side_pad = ((win_w - content_w) * 0.5).max(0.0);
                self.last_shop_viewport_h = screen.y;

                let scroll_out = ScrollArea::vertical()
                    .id_salt("run_shop_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            if side_pad > 0.0 {
                                ui.add_space(side_pad);
                            }
                            let resp = ui.allocate_ui_with_layout(
                                vec2(content_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    egui::Frame::NONE
                                        .fill(BG_ARENA)
                                        .inner_margin(layout.pad)
                                        .show(ui, |ui| {
                                            ui.set_width((content_w - layout.pad * 2.0).max(200.0));
                                            let over = self.run.as_ref().unwrap().over();
                                            let interactive = !modal_open && !online_busy;
                                            let avail_w = ui.available_width();
                                            let height = self.tower_height();
                                            let has_boss = self.current_has_boss();
                                            let seeded_tower = self.seeded_tower;
                                            let online_rail = self.online.as_ref().map(|o| {
                                                let uname = o
                                                    .player
                                                    .as_ref()
                                                    .map(|p| p.username.as_str())
                                                    .unwrap_or("Guest");
                                                let tg = o
                                                    .player
                                                    .as_ref()
                                                    .is_some_and(|p| p.telegram_linked);
                                                (
                                                    uname.to_owned(),
                                                    tg,
                                                    o.dev_mode,
                                                    o.busy,
                                                    o.last_battle_id.clone(),
                                                    o.last_opponent.clone(),
                                                )
                                            });

                                            if layout.phone {
                                                {
                                                    let r = self.run.as_ref().unwrap();
                                                    action.phone_top_bar(
                                                        ui,
                                                        layout,
                                                        &mut self.selection,
                                                        r,
                                                        height,
                                                        has_boss,
                                                        self.last,
                                                        interactive,
                                                        online_rail.as_ref().map(|(u, tg, dev, busy, _, _)| {
                                                            (u.as_str(), *tg, *dev, *busy)
                                                        }),
                                                        &mut sfx_queue,
                                                    );
                                                }
                                                ui.add_space(10.0);
                                                self.render_main_area(
                                                    ui,
                                                    tiles,
                                                    screen,
                                                    layout,
                                                    avail_w,
                                                    over,
                                                    interactive,
                                                    offer_btn_rows,
                                                    &mut hovered_this_frame,
                                                    &mut team_slot_rects,
                                                    &mut sfx_queue,
                                                );
                                            } else {
                                                let rail_w = (avail_w * 0.18).clamp(138.0, 194.0);
                                                let gap = layout.board_gap;
                                                let main_w = (avail_w - rail_w - gap).max(320.0);
                                                ui.horizontal_top(|ui| {
                                                    ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                                                    ui.allocate_ui_with_layout(
                                                        vec2(main_w, 0.0),
                                                        egui::Layout::top_down(egui::Align::Min),
                                                        |ui| {
                                                            ui.set_width(main_w);
                                                            self.render_main_area(
                                                                ui,
                                                                tiles,
                                                                screen,
                                                                layout,
                                                                main_w,
                                                                over,
                                                                interactive,
                                                                offer_btn_rows,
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
                                                            let left_pad = layout.rail_pad;
                                                            egui::Frame::NONE
                                                                .inner_margin(egui::Margin {
                                                                    left: left_pad as i8,
                                                                    right: 0,
                                                                    top: 0,
                                                                    bottom: 0,
                                                                })
                                                                .show(ui, |ui| {
                                                                    ui.set_width(
                                                                        (rail_w - left_pad)
                                                                            .max(100.0),
                                                                    );
                                                                    let r = self.run.as_ref().unwrap();
                                                                    action.desktop_rail(
                                                                        ui,
                                                                        layout,
                                                                        &mut self.selection,
                                                                        r,
                                                                        height,
                                                                        has_boss,
                                                                        seeded_tower,
                                                                        self.last,
                                                                        interactive,
                                                                        muted_now,
                                                                        music_muted_now,
                                                                        online_rail.as_ref().map(|(u, tg, dev, busy, bid, opp)| {
                                                                            OnlineRailInfo {
                                                                                username: u.as_str(),
                                                                                tg_linked: *tg,
                                                                                dev_mode: *dev,
                                                                                busy: *busy,
                                                                                last_battle_id: bid.as_deref(),
                                                                                last_opponent: opp.as_deref(),
                                                                            }
                                                                        }),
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
                                                        Stroke::new(1.0, LINE_OUTER),
                                                    );
                                                });
                                            }
                                        });
                                },
                            );
                            arena_rect = resp.response.rect.intersect(screen_rect);
                        });
                    });
                self.last_shop_content_h = scroll_out.content_size.y;
            });

        // Handle active team slot insertion drag + arrow overlay.
        let r = self.run.as_mut().unwrap();
        if let Some(mut drag) = self.drag {
            let pointer_pos = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
            let down = ctx.input(|i| i.pointer.primary_down());
            if let Some(pos) = pointer_pos {
                if !drag.active && pos.distance(drag.origin) >= 6.0 {
                    drag.active = true;
                    self.hover = None;
                }
                if drag.active {
                    let over_slot = team_slot_rects
                        .iter()
                        .find(|(_, rect)| rect.contains(pos))
                        .map(|&(idx, rect)| (idx, rect));
                    let fg = ctx.layer_painter(LayerId::new(
                        Order::Foreground,
                        Id::new("shop_drag_arrow"),
                    ));
                    if let Some((_, rect)) = over_slot {
                        fg.rect_stroke(
                            rect,
                            CornerRadius::same(2),
                            Stroke::new(2.0, GOLD_OVER),
                            StrokeKind::Outside,
                        );
                        paint_dashed_rect(&fg, rect.shrink(2.0), 1.5, Color32::WHITE, 5.0, 4.0);
                    }
                    paint_drag_arrow(&fg, drag.origin, pos);
                    if !down {
                        if let Some((to, _)) = over_slot
                            && to != drag.from
                            && to < r.shop.team.len()
                            && drag.from < r.shop.team.len()
                        {
                            if is_online {
                                if let Some(ref mut o) = self.online {
                                    o.busy = true;
                                }
                                online::emit_shop_action(&NetShopAction::Reorder {
                                    from: drag.from,
                                    to,
                                });
                            } else {
                                r.shop.reorder(drag.from, to);
                            }
                            sfx_queue.push(if to > drag.from {
                                crate::audio::Cue::MoveLeft
                            } else {
                                crate::audio::Cue::MoveRight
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

        // Update hover peek timer (desktop hover preview after 380ms).
        let bg_tile_end = tiles.len();
        let phone = screen_rect.width() <= 680.0;
        if !modal_open && !phone && self.selection == Selection::None && self.drag.is_none() {
            if let Some((target, anchor)) = hovered_this_frame {
                match self.hover {
                    Some(prev) if prev.target == target => {
                        self.hover = Some(HoverState {
                            target,
                            since: prev.since,
                        });
                    }
                    _ => {
                        self.hover = Some(HoverState { target, since: now });
                    }
                }
                let elapsed = now - self.hover.unwrap().since;
                if elapsed < 0.38 {
                    ctx.request_repaint_after(Duration::from_millis(50));
                } else if let Some(unit) = self.resolve_target(target) {
                    let peek_w = (arena_rect.width() * 0.92).min(338.0);
                    let place_right = anchor.right() + peek_w + 12.0 <= arena_rect.right();
                    let px = if place_right {
                        anchor.right() + 6.0
                    } else {
                        (anchor.left() - peek_w - 6.0).max(arena_rect.left() + 4.0)
                    };
                    let py = anchor.top().max(arena_rect.top() + 5.0);
                    let resp = egui::Area::new(Id::new("shop_hover_peek"))
                        .order(Order::Tooltip)
                        .interactable(false)
                        .movable(false)
                        .default_width(peek_w)
                        .fixed_pos(pos2(px, py))
                        .constrain_to(screen_rect.shrink(4.0))
                        .show(ctx, |ui| {
                            ui.set_max_width(peek_w);
                            egui::Frame::NONE
                                .fill(BG_DETAIL)
                                .stroke(Stroke::new(1.0, LINE_DIALOG))
                                .corner_radius(CornerRadius::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(peek_w);
                                    ui.set_max_width(peek_w);
                                    paint_detail_card(
                                        ui,
                                        &unit,
                                        DetailMetrics::standard(false),
                                        true,
                                        None,
                                    );
                                });
                        });
                    let peek_rect = resp.response.rect;
                    for tile in &mut tiles[..bg_tile_end] {
                        tile.occlude = Some(peek_rect);
                    }
                }
            } else {
                self.hover = None;
            }
        } else {
            self.hover = None;
        }

        // Render modal overlays (Inspect, Fusion, Crown) over dimmed shop.
        if modal_open {
            egui::Area::new(Id::new("shop_modal_veil"))
                .order(Order::Middle)
                .interactable(false)
                .movable(false)
                .fixed_pos(screen_rect.min)
                .show(ctx, |ui| {
                    ui.painter().rect_filled(
                        screen_rect,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(0, 0, 0, 188),
                    );
                });

            let prev_selection = self.selection;
            let dialog_rect = match self.selection {
                Selection::Inspect(target) => {
                    self.render_inspect_modal(ctx, tiles, screen, target, &mut sfx_queue)
                }
                Selection::Fusion(a, b, picks) => {
                    let before = self.run.as_ref().unwrap().shop.team.len();
                    let rect = self.render_fusion_modal(ctx, a, b, picks, &mut sfx_queue);
                    if self.run.as_ref().unwrap().shop.team.len() < before {
                        sfx_queue.push(crate::audio::Cue::Merge);
                    }
                    rect
                }
                Selection::Crown => self.render_crown_modal(ctx, tiles, screen, &mut sfx_queue),
                _ => None,
            };

            if let Some(drect) = dialog_rect {
                for tile in &mut tiles[..bg_tile_end] {
                    tile.alpha = 0.24;
                    tile.occlude = Some(drect);
                }
            } else {
                for tile in &mut tiles[..bg_tile_end] {
                    tile.alpha = 0.24;
                }
            }
            let clicked_outside = self.selection == prev_selection
                && ctx.input(|i| {
                    i.pointer.primary_clicked()
                        && i.pointer
                            .interact_pos()
                            .is_some_and(|p| dialog_rect.is_none_or(|r| !r.contains(p)))
                });
            if clicked_outside {
                self.selection = match self.selection {
                    Selection::Inspect(InspectTarget::Crown(_)) => Selection::Crown,
                    _ => Selection::None,
                };
                sfx_queue.push(crate::audio::Cue::Click);
            }
        }

        if action.toggle_sound {
            t.muted = !t.muted;
            if t.muted {
                audio.stop_all();
            } else {
                sfx_queue.push(crate::audio::Cue::Click);
            }
            audio.sync_music(t.muted, t.music_muted, t.volume, t.music_volume, false);
        }
        if action.toggle_music {
            t.music_muted = !t.music_muted;
            sfx_queue.push(crate::audio::Cue::Click);
            audio.sync_music(t.muted, t.music_muted, t.volume, t.music_volume, false);
        }

        if action.open_account {
            online::emit_open_account();
            sfx_queue.push(crate::audio::Cue::Click);
        } else if let Some(ref bid) = action.copy_replay {
            online::emit_copy_replay(bid);
            sfx_queue.push(crate::audio::Cue::Click);
        } else if action.exit {
            #[cfg(target_arch = "wasm32")]
            CONTROLS.with_borrow_mut(Vec::clear);
            let (old, counts, looping) = self.saved.take().unwrap();
            *d = old;
            lineup.0 = counts;
            t.loop_replay = looping;
            self.selection = Selection::None;
            self.drag = None;
            self.hover = None;
            tiles.clear();
            sfx_queue.push(crate::audio::Cue::Click);
        } else if action.toggle_tower {
            self.switch_tower(!self.seeded_tower);
            sfx_queue.push(crate::audio::Cue::StartRun);
        } else if action.restart {
            if is_online {
                if let Some(ref mut o) = self.online {
                    o.busy = true;
                }
                online::emit_new_run();
            } else {
                self.restart();
            }
            sfx_queue.push(crate::audio::Cue::StartRun);
        } else if let Some(boss) = action.submit {
            if is_online {
                let floor_now = self.run.as_ref().unwrap().shop.floor;
                let height_now = self.tower_height();
                let kind = if floor_now == height_now {
                    Fight::Champion
                } else if boss {
                    Fight::Boss
                } else {
                    Fight::Climb
                };
                if let Some(ref mut o) = self.online {
                    o.busy = true;
                }
                online::emit_battle(kind);
                sfx_queue.push(crate::audio::Cue::Click);
            } else if let Some((teams, seed)) =
                self.run.as_mut().unwrap().submit(&mut self.tower, boss)
            {
                tiles.clear();
                self.drag = None;
                self.hover = None;
                lineup.0 = teams.each_ref().map(Vec::len);
                d.teams = teams;
                d.seed = seed;
                sfx_queue.push(crate::audio::Cue::BattleStart);
                if let Some(cue) = d.replay_with_tuning(lineup.0, t) {
                    sfx_queue.push(cue);
                }
            }
        }
        for cue in sfx_queue {
            audio.play(cue, t.weight, t.muted, t.volume);
        }
        true
    }

    fn resolve_target(&self, target: InspectTarget) -> Option<FusedUnit> {
        let r = self.run.as_ref()?;
        match target {
            InspectTarget::Offer(i) => r.shop.offers.get(i)?.as_ref().map(|o| o.hero.to_fused()),
            InspectTarget::Team(i) => r.shop.team.get(i).cloned(),
            InspectTarget::Crown(i) => self.crown_units().get(i).and_then(|u| {
                u.hero.clone().map(|mut h| {
                    h.pwr = u.stats.power;
                    h.hp = u.stats.health;
                    h
                })
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_main_area(
        &mut self,
        ui: &mut Ui,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        layout: LayoutMetrics,
        avail_w: f32,
        over: bool,
        interactive: bool,
        offer_btn_rows: usize,
        hovered_out: &mut Option<(InspectTarget, Rect)>,
        team_slot_rects: &mut Vec<(usize, Rect)>,
        sfx: &mut Vec<crate::audio::Cue>,
    ) {
        if !over {
            self.render_offers_section(
                ui,
                tiles,
                screen,
                layout,
                avail_w,
                interactive,
                offer_btn_rows,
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
            over,
            interactive,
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
        layout: LayoutMetrics,
        avail_w: f32,
        interactive: bool,
        offer_btn_rows: usize,
        hovered_out: &mut Option<(InspectTarget, Rect)>,
        sfx: &mut Vec<crate::audio::Cue>,
    ) {
        let r = self.run.as_mut().unwrap();
        let shop = &mut r.shop;
        let offer_count = shop.offers.len().max(1);
        let gap = layout.offers_gap;
        let card_w = layout.offer_card_width(avail_w, offer_count);
        let total_w = card_w * offer_count as f32 + gap * offer_count.saturating_sub(1) as f32;
        let needs_scroll = total_w > avail_w + 1.0;

        // Header bar: Shop (left) | Reroll (center) | Family Slot (right)
        let left_w = (avail_w * if layout.phone { 0.22 } else { 0.29 }).max(62.0);
        let right_w = (avail_w * if layout.phone { 0.28 } else { 0.29 }).max(74.0);
        let center_w = (avail_w - left_w - right_w - 10.0).max(110.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 0.0);
            ui.allocate_ui_with_layout(
                vec2(left_w, 34.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(left_w);
                    ui.label(RichText::new("Shop").font(font_bold(15.0)).color(INK));
                    if layout.phone && needs_scroll {
                        ui.label(
                            RichText::new("Swipe →")
                                .font(font_type(10.0))
                                .color(Color32::from_rgb(0xA8, 0xA8, 0xA8)),
                        );
                    }
                },
            );
            ui.allocate_ui_with_layout(
                vec2(center_w, 34.0),
                egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                |ui| {
                    ui.set_width(center_w);
                    let cost = shop.reroll_price();
                    let mut job = LayoutJob::default();
                    let f = font_bold(if layout.phone { 12.0 } else { 13.5 });
                    job.append("Reroll ", 0.0, TextFormat::simple(f.clone(), INK));
                    let suffix = if shop.opening() {
                        "(∞ free)".to_owned()
                    } else if shop.free > 0 {
                        format!("({} free)", shop.free)
                    } else {
                        format!("{cost}g")
                    };
                    job.append(&suffix, 0.0, TextFormat::simple(f, GOLD));
                    let enabled = interactive && self.selection == Selection::None
                        && shop.can_reroll();
                    if shop_btn(ui, BtnStyle::Default, enabled, center_w, 34.0, job).clicked() {
                        if self.online.is_some() {
                            if let Some(ref mut o) = self.online {
                                o.busy = true;
                            }
                            online::emit_shop_action(&NetShopAction::Reroll);
                        } else {
                            shop.reroll();
                        }
                        sfx.push(crate::audio::Cue::Reroll);
                    }
                },
            );
            ui.allocate_ui_with_layout(
                vec2(right_w, 34.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.set_width(right_w);
                    if !shop.team.is_empty() {
                        let fs = if layout.narrow_phone {
                            9.5
                        } else if layout.phone {
                            10.5
                        } else {
                            12.0
                        };
                        ui.label(RichText::new("Family Slot").font(font_type(fs)).color(SUB))
                            .on_hover_text("New offers here come from your team's houses.");
                    }
                },
            );
        });
        ui.add_space(layout.section_gap);

        // Uniform shell height across all offers in this row so buttons align cleanly.
        let target_shell_h = estimate_offer_shell_height(shop, card_w, layout);

        let scroll_bucket = if layout.narrow_phone {
            0
        } else if layout.phone {
            1
        } else {
            2
        };
        let scroll_key = (self.serial, shop.floor, offer_count, scroll_bucket);
        if self.offers_scroll_key != Some(scroll_key) {
            self.offers_scroll_key = Some(scroll_key);
            self.offers_scroll_init = 2;
        }
        let init_right = self.offers_scroll_init > 0;
        if self.offers_scroll_init > 0 {
            self.offers_scroll_init -= 1;
        }

        let mut buy_idx: Option<usize> = None;
        let mut freeze_idx: Option<usize> = None;
        let mut stack_offer_idx: Option<usize> = None;
        let mut inspect_offer_idx: Option<usize> = None;

        let mut scroll = ScrollArea::horizontal()
            .id_salt("shop_offers_row")
            .auto_shrink([false, true])
            .scroll_source(if interactive && self.drag.is_none() {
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
                // Right-to-left order: Family Slot (index 0) sits on the RIGHT.
                for i in (0..shop.offers.len()).rev() {
                    ui.allocate_ui_with_layout(
                        vec2(card_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(card_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, layout.btn_gap);

                            let Some(offer) = &shop.offers[i] else {
                                let (sold_rect, _) = ui.allocate_exact_size(
                                    vec2(card_w, target_shell_h),
                                    Sense::hover(),
                                );
                                paint_dashed_rect(
                                    ui.painter(),
                                    sold_rect,
                                    1.0,
                                    LINE_SOLD,
                                    6.0,
                                    4.0,
                                );
                                ui.painter().text(
                                    sold_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "Sold",
                                    font_type(12.0),
                                    Color32::from_rgb(0x77, 0x77, 0x77),
                                );
                                // Reserve the active button rows so row height stays steady.
                                let rows = offer_btn_rows.max(2) as f32;
                                ui.add_space(layout.btn_h * rows + layout.btn_gap * (rows - 1.0));
                                return;
                            };

                            let fused = offer.hero.to_fused();
                            let h_col = hero_color(&offer.hero.name);
                            let base_border = border_tint_color(h_col);

                            // Card shell (.shell)
                            let shell_id = ui.make_persistent_id(("offer_shell", i));
                            let was_hovered = interactive
                                && ui.ctx().data(|d| {
                                    d.get_temp::<bool>(shell_id).unwrap_or(false)
                                });
                            let border_col = if was_hovered { GOLD } else { base_border };

                            let shell_frame = egui::Frame::NONE
                                .fill(BG_PANEL)
                                .stroke(Stroke::new(1.0, border_col))
                                .corner_radius(CornerRadius::same(8))
                                .show(ui, |ui| {
                                    ui.set_width((card_w - 2.0).max(60.0));
                                    ui.set_min_height(target_shell_h);
                                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

                                    // .title header
                                    let title_pad_v = if layout.wide_desktop { 6.0 } else { 5.0 };
                                    let title_resp = egui::Frame::NONE
                                        .fill(BG_TITLE)
                                        .corner_radius(CornerRadius {
                                            nw: 7,
                                            ne: 7,
                                            sw: 0,
                                            se: 0,
                                        })
                                        .inner_margin(egui::Margin::symmetric(4, title_pad_v as i8))
                                        .show(ui, |ui| {
                                            ui.set_width((card_w - 10.0).max(52.0));
                                            ui.vertical_centered(|ui| {
                                                let title_sz = layout.card_title_size(card_w);
                                                let name_job = fused_name_job(
                                                    &fused,
                                                    font_merri(title_sz),
                                                    card_w - 12.0,
                                                );
                                                ui.add(egui::Label::new(name_job).truncate());
                                                ui.add_space(1.0);
                                                ui.label(
                                                    RichText::new(&offer.hero.house)
                                                        .font(font_type(layout.house_size))
                                                        .color(Color32::from_rgb(0xBA, 0xBA, 0xBA)),
                                                );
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

                                    // .portrait
                                    let port_margin = if layout.wide_desktop { 8.0 } else { 7.0 };
                                    ui.add_space(port_margin);
                                    let port_side = ((card_w - 2.0) * 0.74).clamp(64.0, layout.portrait_limit);
                                    ui.horizontal(|ui| {
                                        let left_sp = ((card_w - 2.0 - port_side) * 0.5).max(0.0);
                                        ui.add_space(left_sp);
                                        paint_portrait(
                                            ui,
                                            tiles,
                                            screen,
                                            &fused,
                                            port_side,
                                            1.0,
                                        );
                                    });
                                    ui.add_space(port_margin);

                                    // .ability block fills bottom of shell
                                    let rem_h = (target_shell_h
                                        - title_resp.rect.height()
                                        - port_side
                                        - port_margin * 2.0)
                                        .max(54.0);
                                    let ab_rect = paint_ability_block(
                                        ui,
                                        &fused,
                                        card_w - 2.0,
                                        rem_h,
                                        layout.offer_ability_size(card_w),
                                        BG_ABILITY,
                                        true,
                                        false,
                                        CornerRadius {
                                            nw: 0,
                                            ne: 0,
                                            sw: 7,
                                            se: 7,
                                        },
                                    );
                                    let _ = ab_rect;
                                });

                            let shell_rect = shell_frame.response.rect;
                            let resp = ui.interact(
                                shell_rect,
                                shell_id.with("click"),
                                if interactive {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            let visible_shell = ui.clip_rect().intersect(shell_rect);
                            let pointer_in = interactive
                                && visible_shell.is_positive()
                                && ui.ctx().input(|inp| {
                                    inp.pointer
                                        .hover_pos()
                                        .is_some_and(|p| visible_shell.contains(p))
                                });
                            let hovered_now = interactive && (resp.hovered() || pointer_in);
                            ui.ctx().data_mut(|d| d.insert_temp(shell_id, hovered_now));
                            if hovered_now {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                *hovered_out = Some((InspectTarget::Offer(i), shell_rect));
                            }
                            if interactive && resp.clicked() && self.selection == Selection::None {
                                inspect_offer_idx = Some(i);
                            }

                            // Action buttons below offer shell
                            let btn_h = layout.btn_h;
                            let btn_font = layout.btn_font;
                            if self.selection == Selection::StackOffer(i) {
                                let cancel_job =
                                    plain_job("Cancel", font_type(btn_font), DANGER);
                                if shop_btn(
                                    ui,
                                    BtnStyle::Danger,
                                    interactive,
                                    card_w,
                                    btn_h,
                                    cancel_job,
                                )
                                .clicked()
                                {
                                    self.selection = Selection::None;
                                    sfx.push(crate::audio::Cue::Click);
                                }
                                let rem_rows = offer_btn_rows.saturating_sub(1) as f32;
                                if rem_rows > 0.0 {
                                    ui.add_space(btn_h * rem_rows + layout.btn_gap * rem_rows);
                                }
                            } else {
                                let cost = shop.economy.price(offer.hero.tier);
                                let no_sel = interactive && self.selection == Selection::None;

                                // Buy
                                let buy_job = priced_job("Buy ", &format!("{cost}g"), btn_font);
                                if shop_btn(
                                    ui,
                                    BtnStyle::Default,
                                    no_sel && shop.gold >= cost,
                                    card_w,
                                    btn_h,
                                    buy_job,
                                )
                                .clicked()
                                {
                                    buy_idx = Some(i);
                                }

                                // Freeze / Unfreeze
                                let (frz_label, frz_style, frz_col) = if offer.frozen {
                                    ("Unfreeze", BtnStyle::Ice, Color32::WHITE)
                                } else {
                                    ("Freeze", BtnStyle::Flat, Color32::from_rgb(0xAA, 0xAA, 0xAA))
                                };
                                let frz_job = plain_job(frz_label, font_type(btn_font), frz_col);
                                if shop_btn(ui, frz_style, no_sel, card_w, btn_h, frz_job).clicked()
                                {
                                    freeze_idx = Some(i);
                                }

                                // Stack (optional 3rd row, only reserved when an offer matches team)
                                let has_match = shop.team.iter().any(|u| matches(u, offer.hero));
                                if has_match {
                                    let stack_cost = cost.saturating_sub(1);
                                    let st_job =
                                        priced_job("Stack ", &format!("{stack_cost}g"), btn_font);
                                    if shop_btn(
                                        ui,
                                        BtnStyle::Default,
                                        no_sel && shop.gold >= stack_cost,
                                        card_w,
                                        btn_h,
                                        st_job,
                                    )
                                    .clicked()
                                    {
                                        stack_offer_idx = Some(i);
                                    }
                                } else if offer_btn_rows >= 3 {
                                    ui.add_space(btn_h);
                                }
                            }
                        },
                    );
                }
            });
        });

        let is_online = self.online.is_some();
        if let Some(i) = buy_idx {
            if is_online {
                if let Some(ref mut o) = self.online {
                    o.busy = true;
                }
                online::emit_shop_action(&NetShopAction::Buy {
                    offer: i,
                    stack: None,
                });
                sfx.push(crate::audio::Cue::Coin);
            } else if shop.buy(i, None) {
                sfx.push(crate::audio::Cue::Coin);
            }
        } else if let Some(i) = freeze_idx {
            let was_frozen = shop.offers.get(i).and_then(|o| o.as_ref()).is_some_and(|o| o.frozen);
            if is_online {
                if let Some(ref mut o) = self.online {
                    o.busy = true;
                }
                online::emit_shop_action(&NetShopAction::Freeze { offer: i });
                sfx.push(if !was_frozen {
                    crate::audio::Cue::Freeze
                } else {
                    crate::audio::Cue::Unfreeze
                });
            } else {
                shop.freeze(i);
                let now_frozen = shop.offers.get(i).and_then(|o| o.as_ref()).is_some_and(|o| o.frozen);
                if now_frozen != was_frozen {
                    sfx.push(if now_frozen {
                        crate::audio::Cue::Freeze
                    } else {
                        crate::audio::Cue::Unfreeze
                    });
                }
            }
        } else if let Some(i) = stack_offer_idx {
            if let Some(Some(offer)) = shop.offers.get(i) {
                let recipients: Vec<usize> = shop
                    .team
                    .iter()
                    .enumerate()
                    .filter_map(|(j, u)| matches(u, offer.hero).then_some(j))
                    .collect();
                if recipients.len() == 1 {
                    let target = recipients[0];
                    let lvl_before = shop.team[target].lvl;
                    if is_online {
                        if let Some(ref mut o) = self.online {
                            o.busy = true;
                        }
                        online::emit_shop_action(&NetShopAction::Buy {
                            offer: i,
                            stack: Some(target),
                        });
                        sfx.push(crate::audio::Cue::Merge);
                    } else if shop.buy(i, Some(target)) {
                        let leveled = shop.team.get(target).is_some_and(|u| u.lvl > lvl_before);
                        sfx.push(if leveled {
                            crate::audio::Cue::LevelUp
                        } else {
                            crate::audio::Cue::Merge
                        });
                    }
                } else if recipients.len() > 1 {
                    self.selection = Selection::StackOffer(i);
                    sfx.push(crate::audio::Cue::Click);
                }
            }
        } else if let Some(i) = inspect_offer_idx {
            self.selection = Selection::Inspect(InspectTarget::Offer(i));
            sfx.push(crate::audio::Cue::Click);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_team_section(
        &mut self,
        ui: &mut Ui,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        layout: LayoutMetrics,
        avail_w: f32,
        over: bool,
        interactive: bool,
        hovered_out: &mut Option<(InspectTarget, Rect)>,
        team_slot_rects: &mut Vec<(usize, Rect)>,
        sfx: &mut Vec<crate::audio::Cue>,
    ) {
        let r = self.run.as_mut().unwrap();
        let shop = &mut r.shop;
        let slots = shop.team.len().max(5);
        let gap = layout.team_gap;

        // Top border divider
        ui.add_space(layout.section_gap);
        let div_y = ui.cursor().min.y;
        ui.painter().line_segment(
            [pos2(ui.min_rect().left(), div_y), pos2(ui.min_rect().left() + avail_w, div_y)],
            Stroke::new(1.0, LINE_TEAM),
        );
        ui.add_space(layout.section_gap);

        if shop.team.is_empty() && !over {
            ui.label(RichText::new("Yellow = power · Red = HP · Front heroes hit together")
                .font(font_type(if layout.phone { 10. } else { 12. })).color(INK));
            ui.add_space(4.);
        }

        // Team header bar: Team | hint / selection prompt + Cancel | Front →
        let choosing = matches!(
            self.selection,
            Selection::StackOffer(_) | Selection::StackTeam(_) | Selection::Fuse(_)
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(if layout.phone { 6.0 } else { 12.0 }, 0.0);
            ui.label(RichText::new("Team").font(font_bold(15.0)).color(INK));
            let hint_sz = if layout.phone { 10.5 } else { 12.0 };
            let hint = match self.selection {
                Selection::StackOffer(_) | Selection::StackTeam(_) => "Choose a stack target",
                Selection::Fuse(_) => "Choose a fusion partner",
                _ if over => "Final lineup",
                _ if shop.team.is_empty() => "Pick a hero to start",
                _ if shop.team.len() == 1 && shop.gold >= 2 => "Stack a match for +1 XP",
                _ if shop.team.len() == 1 => "Start Battle to climb",
                _ if layout.phone => "Tap to inspect",
                _ => "Drag to reorder",
            };
            if !layout.narrow_phone || choosing || shop.team.is_empty() {
                ui.label(RichText::new(hint).font(font_type(hint_sz)).color(SUB));
            }
            if choosing {
                let job = plain_job("Cancel", font_type(11.5), DANGER);
                if shop_btn(ui, BtnStyle::Danger, interactive, 64.0, 26.0, job).clicked() {
                    self.selection = Selection::None;
                    sfx.push(crate::audio::Cue::Click);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !(layout.phone && choosing) {
                    let right_text = if shop.team.len() > 5 {
                        "First five fight · Front →"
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
        ui.add_space(6.0);

        let slot_w = layout.team_slot_width(avail_w, slots);
        let total_w = slot_w * slots as f32 + gap * slots.saturating_sub(1) as f32;
        let needs_scroll = total_w > avail_w + 1.0;

        let scroll_bucket = if layout.narrow_phone {
            0
        } else if layout.phone {
            1
        } else {
            2
        };
        let scroll_key = (self.serial, shop.floor, shop.team.len(), scroll_bucket);
        if self.team_scroll_key != Some(scroll_key) {
            self.team_scroll_key = Some(scroll_key);
            self.team_scroll_init = 2;
        }
        let init_right = self.team_scroll_init > 0;
        if self.team_scroll_init > 0 {
            self.team_scroll_init -= 1;
        }

        let mut sell_idx: Option<usize> = None;
        let mut stack_action: Option<(bool, usize, usize)> = None;
        let mut inspect_team_idx: Option<usize> = None;

        let mut scroll = ScrollArea::horizontal()
            .id_salt("shop_team_row")
            .auto_shrink([false, true])
            .scroll_source(if interactive && self.drag.is_none() {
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
                // Right-to-left order: Front (logical slot 0) sits on the RIGHT.
                for i in (0..slots).rev() {
                    ui.allocate_ui_with_layout(
                        vec2(slot_w, 0.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.set_width(slot_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, layout.team_item_gap);

                            // Index numeral above top-right of slot (matches .slot .index)
                            let (idx_rect, _) =
                                ui.allocate_exact_size(vec2(slot_w, 14.0), Sense::hover());
                            ui.painter().text(
                                pos2(idx_rect.right() - 3.0, idx_rect.center().y),
                                Align2::RIGHT_CENTER,
                                i.to_string(),
                                font_type(10.0),
                                Color32::from_rgb(0x96, 0x96, 0x96),
                            );

                            let square_side = slot_w.min(layout.team_limit);

                            let Some(u) = shop.team.get(i) else {
                                let (empty_rect, _) = ui.allocate_exact_size(
                                    vec2(square_side, square_side),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    empty_rect,
                                    CornerRadius::ZERO,
                                    BG_ABILITY,
                                );
                                paint_dashed_rect(
                                    ui.painter(),
                                    empty_rect,
                                    1.0,
                                    LINE_TEAM,
                                    5.0,
                                    4.0,
                                );
                                return;
                            };

                            let reserve = i >= 5;
                            let slot_id = ui.make_persistent_id(("team_slot", i));
                            let was_hovered = interactive
                                && ui.ctx().data(|d| {
                                    d.get_temp::<bool>(slot_id).unwrap_or(false)
                                });
                            let (slot_rect, resp) = ui.allocate_exact_size(
                                vec2(square_side, square_side),
                                if interactive && layout.phone {
                                    // Leave horizontal swipes to the row. Touch reorder lives in Inspect.
                                    Sense::click()
                                } else if interactive {
                                    Sense::click_and_drag()
                                } else {
                                    Sense::hover()
                                },
                            );
                            team_slot_rects.push((i, slot_rect));

                            ui.painter().rect_filled(slot_rect, CornerRadius::ZERO, BG_ABILITY);
                            let border_col = if was_hovered {
                                GOLD
                            } else if reserve {
                                RESERVE_BORDER
                            } else {
                                LINE_SLOT
                            };
                            paint_dashed_rect(ui.painter(), slot_rect, 1.0, border_col, 5.0, 4.0);

                            let port_side = (square_side * 0.91).min(150.0);
                            let port_rect = Rect::from_center_size(
                                slot_rect.center(),
                                vec2(port_side, port_side),
                            );
                            paint_portrait_in_rect(
                                ui,
                                tiles,
                                screen,
                                u,
                                port_rect,
                                1.0,
                            );

                            let visible_slot = ui.clip_rect().intersect(slot_rect);
                            let pointer_in = interactive
                                && visible_slot.is_positive()
                                && ui.ctx().input(|inp| {
                                    inp.pointer
                                        .hover_pos()
                                        .is_some_and(|p| visible_slot.contains(p))
                                });
                            let hovered_now = interactive && (resp.hovered() || pointer_in);
                            ui.ctx().data_mut(|d| d.insert_temp(slot_id, hovered_now));
                            if hovered_now {
                                if self.selection == Selection::None && !over {
                                    ui.ctx().set_cursor_icon(if self.drag.is_some() {
                                        CursorIcon::Grabbing
                                    } else {
                                        CursorIcon::Grab
                                    });
                                } else {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                *hovered_out = Some((InspectTarget::Team(i), slot_rect));
                            }
                            if interactive
                                && !over
                                && self.selection == Selection::None
                                && resp.drag_started()
                            {
                                self.drag = Some(DragState {
                                    from: i,
                                    origin: slot_rect.center(),
                                    active: false,
                                });
                            }
                            if interactive
                                && resp.clicked()
                                && self.selection == Selection::None
                                && self.drag.is_none_or(|d| !d.active)
                            {
                                inspect_team_idx = Some(i);
                            }

                            // Colored name below slot
                            let name_sz = layout.unit_name_size(slot_w);
                            let name_job = fused_name_job(u, font_bold(name_sz), slot_w);
                            ui.add(egui::Label::new(name_job).truncate());

                            // XP / Reserve subtitle
                            let sub_sz = if layout.narrow_phone {
                                9.5
                            } else if layout.phone {
                                10.5
                            } else if layout.wide_desktop {
                                12.5
                            } else {
                                11.0
                            };
                            let (sub_text, sub_col) = if reserve {
                                ("Reserve".to_owned(), RESERVE_TEXT)
                            } else {
                                (format!("XP {}/{}", u.xp, u.lvl), SUB)
                            };
                            ui.label(RichText::new(sub_text).font(font_type(sub_sz)).color(sub_col));

                            if over {
                                return;
                            }

                            let btn_h = layout.btn_h;
                            let btn_font = layout.team_btn_font;
                            if self.selection == Selection::None {
                                // Sell +Xg (flat pill)
                                let sell_g = shop.sell_price(i);
                                let sell_job =
                                    priced_job("Sell ", &format!("+{sell_g}g"), btn_font);
                                if shop_btn(
                                    ui,
                                    BtnStyle::Flat,
                                    interactive && shop.can_sell(i),
                                    slot_w,
                                    btn_h,
                                    sell_job,
                                )
                                .on_hover_text("Keep one hero unless you can afford a replacement.")
                                .clicked()
                                {
                                    sell_idx = Some(i);
                                }

                                // Fuse (gold style, if a partner can fuse)
                                let has_fuse = shop
                                    .team
                                    .iter()
                                    .enumerate()
                                    .any(|(j, b)| j != i && FusedUnit::can_fuse(u, b));
                                if has_fuse {
                                    let fuse_job = plain_job("Fuse", font_type(btn_font), GOLD_FUSE);
                                    if shop_btn(
                                        ui,
                                        BtnStyle::Fuse,
                                        interactive,
                                        slot_w,
                                        btn_h,
                                        fuse_job,
                                    )
                                    .clicked()
                                    {
                                        self.selection = Selection::Fuse(i);
                                        sfx.push(crate::audio::Cue::Click);
                                    }
                                }

                                // Stack (if this unit can stack onto another team unit)
                                if (0..shop.team.len()).any(|j| shop.can_stack(i, j)) {
                                    let st_job = plain_job("Stack", font_type(btn_font), INK);
                                    if shop_btn(
                                        ui,
                                        BtnStyle::Default,
                                        interactive,
                                        slot_w,
                                        btn_h,
                                        st_job,
                                    )
                                    .clicked()
                                    {
                                        self.selection = Selection::StackTeam(i);
                                        sfx.push(crate::audio::Cue::Click);
                                    }
                                }
                            } else {
                                match self.selection {
                                    Selection::StackOffer(j)
                                        if shop
                                            .offers
                                            .get(j)
                                            .and_then(|o| o.as_ref())
                                            .is_some_and(|o| matches(u, o.hero)) =>
                                    {
                                        let job =
                                            plain_job("Stack", font_type(btn_font), GOLD_FUSE);
                                        if shop_btn(
                                            ui,
                                            BtnStyle::Fuse,
                                            interactive,
                                            slot_w,
                                            btn_h,
                                            job,
                                        )
                                        .clicked()
                                        {
                                            stack_action = Some((true, j, i));
                                        }
                                    }
                                    Selection::StackTeam(j) if shop.can_stack(j, i) => {
                                        let job =
                                            plain_job("Stack", font_type(btn_font), GOLD_FUSE);
                                        if shop_btn(
                                            ui,
                                            BtnStyle::Fuse,
                                            interactive,
                                            slot_w,
                                            btn_h,
                                            job,
                                        )
                                        .clicked()
                                        {
                                            stack_action = Some((false, j, i));
                                        }
                                    }
                                    Selection::Fuse(j)
                                        if j != i && FusedUnit::can_fuse(&shop.team[j], u) =>
                                    {
                                        let job =
                                            plain_job("Choose", font_type(btn_font), GOLD_FUSE);
                                        if shop_btn(
                                            ui,
                                            BtnStyle::Fuse,
                                            interactive,
                                            slot_w,
                                            btn_h,
                                            job,
                                        )
                                        .clicked()
                                        {
                                            self.selection = Selection::Fusion(j, i, [-1, 1, 0]);
                                            sfx.push(crate::audio::Cue::Click);
                                        }
                                    }
                                    Selection::Fuse(j) | Selection::StackTeam(j) if j == i => {
                                        let job =
                                            plain_job("Cancel", font_type(btn_font), DANGER);
                                        if shop_btn(
                                            ui,
                                            BtnStyle::Danger,
                                            interactive,
                                            slot_w,
                                            btn_h,
                                            job,
                                        )
                                        .clicked()
                                        {
                                            self.selection = Selection::None;
                                            sfx.push(crate::audio::Cue::Click);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        },
                    );
                }
            });
        });

        let is_online = self.online.is_some();
        if let Some(i) = sell_idx {
            if is_online {
                if let Some(ref mut o) = self.online {
                    o.busy = true;
                }
                online::emit_shop_action(&NetShopAction::Sell { unit: i });
                sfx.push(crate::audio::Cue::Sell);
            } else {
                let before = shop.team.len();
                shop.sell(i);
                if shop.team.len() < before {
                    sfx.push(crate::audio::Cue::Sell);
                }
            }
        }
        if let Some((from_offer, j, i)) = stack_action {
            if is_online {
                if let Some(ref mut o) = self.online {
                    o.busy = true;
                }
                if from_offer {
                    online::emit_shop_action(&NetShopAction::Buy {
                        offer: j,
                        stack: Some(i),
                    });
                } else {
                    online::emit_shop_action(&NetShopAction::StackTeam { from: j, to: i });
                }
                sfx.push(crate::audio::Cue::Merge);
            } else {
                let lvl_before = shop.team.get(i).map_or(0, |u| u.lvl);
                let ok = if from_offer {
                    shop.buy(j, Some(i))
                } else {
                    shop.stack(j, i)
                };
                if ok {
                    let target_idx = if !from_offer && j < i { i - 1 } else { i };
                    let leveled = shop.team.get(target_idx).is_some_and(|u| u.lvl > lvl_before);
                    sfx.push(if leveled {
                        crate::audio::Cue::LevelUp
                    } else {
                        crate::audio::Cue::Merge
                    });
                }
            }
            self.selection = Selection::None;
        }
        if let Some(i) = inspect_team_idx {
            self.selection = Selection::Inspect(InspectTarget::Team(i));
            sfx.push(crate::audio::Cue::Click);
        }
    }

    fn render_inspect_modal(
        &mut self,
        ctx: &egui::Context,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        target: InspectTarget,
        sfx: &mut Vec<crate::audio::Cue>,
    ) -> Option<Rect> {
        let unit = self.resolve_target(target)?;
        let screen_rect = ctx.content_rect();
        let phone = screen_rect.width() <= 680.0;
        let dialog_w = (screen_rect.width() - if phone { 16.0 } else { 32.0 }).min(368.0);
        let top_pad = if phone { 12.0 } else { 36.0 };

        let mut close_clicked = false;
        let mut reorder_to: Option<usize> = None;

        let over = self.run.as_ref().is_some_and(|r| r.over());
        let team_len = self.run.as_ref().map_or(0, |r| r.shop.team.len());

        let resp = egui::Area::new(Id::new("shop_inspect_modal"))
            .order(Order::Foreground)
            .movable(false)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen_rect.size());
                ui.set_max_size(screen_rect.size());
                let mut inner_rect = Rect::NOTHING;
                ScrollArea::vertical()
                    .id_salt("inspect_modal_scroll")
                    .max_height(screen_rect.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(top_pad);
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
                                        .stroke(Stroke::new(1.0, LINE_DIALOG))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(12.0)
                                        .show(ui, |ui| {
                                            ui.set_width((dialog_w - 24.0).max(200.0));
                                    let inner_w = ui.available_width();
                                    // Header bar: "Shop · Tier II" / "Team · Slot 0 · Tier I" + Close
                                    ui.horizontal(|ui| {
                                        let mut title = LayoutJob::default();
                                        let prefix = match target {
                                            InspectTarget::Offer(_) => "Shop",
                                            InspectTarget::Team(i) => {
                                                title.append(
                                                    &format!("Team · Slot {i}"),
                                                    0.0,
                                                    TextFormat::simple(font_bold(15.0), GOLD_HEAD),
                                                );
                                                ""
                                            }
                                            InspectTarget::Crown(i) => {
                                                title.append(
                                                    &format!("Crown · Slot {i}"),
                                                    0.0,
                                                    TextFormat::simple(font_bold(15.0), GOLD_HEAD),
                                                );
                                                ""
                                            }
                                        };
                                        if !prefix.is_empty() {
                                            title.append(
                                                prefix,
                                                0.0,
                                                TextFormat::simple(font_bold(15.0), GOLD_HEAD),
                                            );
                                        }
                                        if let Some(tier) = fused_tier(&unit) {
                                            title.append(
                                                " · ",
                                                0.0,
                                                TextFormat::simple(font_bold(15.0), GOLD_HEAD),
                                            );
                                            title.append(
                                                &format!("Tier {}", tier_roman(tier)),
                                                0.0,
                                                TextFormat::simple(
                                                    font_bold(15.0),
                                                    tier_text_color(tier),
                                                ),
                                            );
                                        }
                                        ui.label(title);
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let lbl =
                                                    if matches!(target, InspectTarget::Crown(_)) {
                                                        "Back"
                                                    } else {
                                                        "Close"
                                                    };
                                                let job = plain_job(lbl, font_type(12.5), INK);
                                                if shop_btn(
                                                    ui,
                                                    BtnStyle::Default,
                                                    true,
                                                    64.0,
                                                    30.0,
                                                    job,
                                                )
                                                .clicked()
                                                {
                                                    close_clicked = true;
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(6.0);

                                    // Centered animated portrait (100x100)
                                    let port_side = 100.0;
                                    ui.horizontal(|ui| {
                                        ui.add_space(((inner_w - port_side) * 0.5).max(0.0));
                                        paint_portrait(ui, tiles, screen, &unit, port_side, 1.0);
                                    });
                                    ui.add_space(10.0);

                                    // Full detail card
                                    paint_detail_card(
                                        ui,
                                        &unit,
                                        DetailMetrics::standard(false),
                                        true,
                                        None,
                                    );

                                    // Non-drag touch reorder controls for owned team units
                                    if let InspectTarget::Team(i) = target
                                        && !over
                                        && team_len > 1
                                    {
                                        let reorder_ready = !self.online.as_ref().is_some_and(|o| o.busy);
                                        ui.add_space(12.0);
                                        let btn_w = ((inner_w - 7.0) * 0.5).max(80.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(7.0, 0.0);
                                            let back_job =
                                                plain_job("← Back", font_type(13.0), INK);
                                            if shop_btn(
                                                ui,
                                                BtnStyle::Default,
                                                reorder_ready && i + 1 < team_len,
                                                btn_w,
                                                34.0,
                                                back_job,
                                            )
                                            .clicked()
                                            {
                                                reorder_to = Some(i + 1);
                                            }
                                            let front_job =
                                                plain_job("Front →", font_type(13.0), INK);
                                            if shop_btn(
                                                ui,
                                                BtnStyle::Default,
                                                reorder_ready && i > 0,
                                                btn_w,
                                                34.0,
                                                front_job,
                                            )
                                            .clicked()
                                            {
                                                reorder_to = Some(i - 1);
                                            }
                                        });
                                    }
                                });
                                },
                            );
                            inner_rect = col.response.rect;
                        });
                        ui.add_space(top_pad);
                    });
                inner_rect
            });

        if let Some(new_idx) = reorder_to
            && let InspectTarget::Team(old_idx) = target
        {
            if let Some(ref mut o) = self.online {
                o.busy = true;
                o.pending_inspect_team = Some(new_idx);
                online::emit_shop_action(&NetShopAction::Reorder {
                    from: old_idx,
                    to: new_idx,
                });
            } else {
                self.run.as_mut().unwrap().shop.reorder(old_idx, new_idx);
                self.selection = Selection::Inspect(InspectTarget::Team(new_idx));
            }
            sfx.push(if new_idx > old_idx {
                crate::audio::Cue::MoveLeft
            } else {
                crate::audio::Cue::MoveRight
            });
        } else if close_clicked {
            self.selection = match target {
                InspectTarget::Crown(_) => Selection::Crown,
                _ => Selection::None,
            };
            sfx.push(crate::audio::Cue::Click);
        }

        Some(resp.inner)
    }

    fn render_fusion_modal(
        &mut self,
        ctx: &egui::Context,
        a: usize,
        b: usize,
        picks: [i8; 3],
        sfx: &mut Vec<crate::audio::Cue>,
    ) -> Option<Rect> {
        let screen_rect = ctx.content_rect();
        let phone = screen_rect.width() <= 680.0;
        let narrow = screen_rect.width() <= 380.0;
        let pad_x = if phone { 8.0 } else { 32.0 };
        let dialog_w = (screen_rect.width() - pad_x).min(1000.0);
        let top_pad = if phone { 10.0 } else { 28.0 };
        let inner_pad = if phone { 7.0 } else { 12.0 };

        let choice = FusionChoice::from_i8(picks[0], picks[1], picks[2]).ok()?;
        let left = self.run.as_ref()?.shop.team.get(a)?.clone();
        let right = self.run.as_ref()?.shop.team.get(b)?.clone();
        let result = FusedUnit::fuse_checked(&left, &right, choice).ok()?;

        let mut next_selection: Option<Selection> = None;
        let mut do_accept = false;

        let resp = egui::Area::new(Id::new("shop_fusion_modal"))
            .order(Order::Foreground)
            .movable(false)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen_rect.size());
                ui.set_max_size(screen_rect.size());
                let mut inner_rect = Rect::NOTHING;
                ScrollArea::vertical()
                    .id_salt("fusion_modal_scroll")
                    .max_height(screen_rect.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(top_pad);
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
                                        .stroke(Stroke::new(1.0, LINE_DIALOG))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(inner_pad)
                                        .show(ui, |ui| {
                                            ui.set_width((dialog_w - inner_pad * 2.0).max(260.0));
                                    let inner_w = ui.available_width();
                                    // Header: Fusion + Swap
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("Fusion")
                                                .font(font_bold(15.0))
                                                .color(GOLD_HEAD),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let swap_job = plain_job(
                                                    "Swap",
                                                    font_type(if phone { 12.0 } else { 13.0 }),
                                                    INK,
                                                );
                                                if shop_btn(
                                                    ui,
                                                    BtnStyle::Default,
                                                    true,
                                                    62.0,
                                                    30.0,
                                                    swap_job,
                                                )
                                                .clicked()
                                                {
                                                    next_selection =
                                                        Some(Selection::Fusion(b, a, [-1, 1, 0]));
                                                    sfx.push(crate::audio::Cue::AxisToggle);
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(6.0);

                                    // 3-column Left / Result / Right detail cards
                                    let col_gap = if phone { 4.0 } else { 8.0 };
                                    let col_w = ((inner_w - col_gap * 2.0) / 3.0).max(80.0);
                                    let cards = [&left, &result, &right];
                                    let headings = ["Left", "Result", "Right"];
                                    let metrics = DetailMetrics::fusion(
                                        screen_rect.width(),
                                        phone,
                                        narrow,
                                        col_w,
                                    );

                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(col_gap, 0.0);
                                        for i in 0..3 {
                                            ui.allocate_ui_with_layout(
                                                vec2(col_w, 0.0),
                                                egui::Layout::top_down(egui::Align::Center),
                                                |ui| {
                                                    ui.set_width(col_w);
                                                    ui.label(
                                                        RichText::new(headings[i])
                                                            .font(font_bold(if phone {
                                                                12.0
                                                            } else {
                                                                14.0
                                                            }))
                                                            .color(INK),
                                                    );
                                                    ui.add_space(5.0);
                                                    paint_detail_card(ui, cards[i], metrics, false, None);
                                                },
                                            );
                                        }
                                    });
                                    ui.add_space(8.0);

                                    // 3 aligned Trigger / Target / Effect choice rows across all 3 columns
                                    let axis_names = ["Trigger", "Target", "Effect"];
                                    let btn_h = if phone { 32.0 } else { 30.0 };
                                    let btn_font = if phone { 11.5 } else { 12.5 };
                                    for (axis, &axis_name) in axis_names.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(col_gap, 0.0);
                                            for col in 0..3 {
                                                let source = col as i8 - 1;
                                                let active = picks[axis] == source;
                                                let style = if active {
                                                    BtnStyle::Active
                                                } else {
                                                    BtnStyle::Default
                                                };
                                                let col_txt = if active { GOLD } else { INK };
                                                let job = plain_job(
                                                    axis_name,
                                                    font_type(btn_font),
                                                    col_txt,
                                                );
                                                if shop_btn(ui, style, true, col_w, btn_h, job)
                                                    .clicked()
                                                    && !active
                                                {
                                                    let mut next = picks;
                                                    if let Some(other) =
                                                        picks.iter().position(|&p| p == source)
                                                    {
                                                        next.swap(axis, other);
                                                    }
                                                    next_selection =
                                                        Some(Selection::Fusion(a, b, next));
                                                    sfx.push(crate::audio::Cue::AxisToggle);
                                                }
                                            }
                                        });
                                        ui.add_space(5.0);
                                    }

                                    // Live trigger -> target preview mappings
                                    ui.add_space(5.0);
                                    let div_y = ui.cursor().min.y;
                                    ui.painter().line_segment(
                                        [
                                            pos2(ui.min_rect().left(), div_y),
                                            pos2(ui.min_rect().left() + inner_w, div_y),
                                        ],
                                        Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x40)),
                                    );
                                    ui.add_space(8.0);
                                    paint_mappings(
                                        ui,
                                        &result,
                                        if phone { 11.0 } else { 12.5 },
                                        inner_w,
                                    );

                                    // Bottom Cancel / Accept row
                                    ui.add_space(12.0);
                                    let half_w = ((inner_w - 6.0) * 0.5).max(100.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                                        let cancel_job =
                                            plain_job("Cancel", font_type(13.0), DANGER);
                                        if shop_btn(
                                            ui,
                                            BtnStyle::Danger,
                                            true,
                                            half_w,
                                            36.0,
                                            cancel_job,
                                        )
                                        .clicked()
                                        {
                                            next_selection = Some(Selection::None);
                                            sfx.push(crate::audio::Cue::Click);
                                        }
                                        let accept_job =
                                            plain_job("Accept", font_bold(13.0), GOLD_FUSE);
                                        if shop_btn(
                                            ui,
                                            BtnStyle::Fuse,
                                            true,
                                            half_w,
                                            36.0,
                                            accept_job,
                                        )
                                        .clicked()
                                        {
                                            do_accept = true;
                                        }
                                    });
                                });
                                },
                            );
                            inner_rect = col.response.rect;
                        });
                        ui.add_space(top_pad);
                    });
                inner_rect
            });

        if do_accept {
            if self.online.is_some() {
                if let Some(ref mut o) = self.online {
                    o.busy = true;
                }
                online::emit_shop_action(&NetShopAction::Fuse {
                    left: a,
                    right: b,
                    choice: picks,
                });
                sfx.push(crate::audio::Cue::Merge);
                self.selection = Selection::None;
            } else if self.run.as_mut().unwrap().shop.fuse(a, b, choice).is_ok() {
                self.selection = Selection::None;
            }
        } else if let Some(sel) = next_selection {
            self.selection = sel;
        }

        Some(resp.inner)
    }

    fn render_crown_modal(
        &mut self,
        ctx: &egui::Context,
        tiles: &mut Vec<VisibleTile>,
        screen: Vec2,
        sfx: &mut Vec<crate::audio::Cue>,
    ) -> Option<Rect> {
        let screen_rect = ctx.content_rect();
        let phone = screen_rect.width() <= 680.0;
        let dialog_w = (screen_rect.width() - if phone { 16.0 } else { 32.0 }).min(560.0);
        let top_pad = if phone { 16.0 } else { 44.0 };
        let height = self.tower_height();
        let champion: Vec<FusedUnit> = self
            .crown_units()
            .iter()
            .filter_map(|u| {
                u.hero.clone().map(|mut h| {
                    h.pwr = u.stats.power;
                    h.hp = u.stats.health;
                    h
                })
            })
            .collect();
        let is_online = self.online.is_some();
        let dev_mode = self.online.as_ref().is_none_or(|o| o.dev_mode);
        let crown_meta = self.online.as_ref().and_then(|o| o.tower.as_ref()).map(|t| {
            (
                t.crown.owner_name.clone(),
                t.crown.is_bot,
                t.crown.defenses,
                t.activity.clone(),
            )
        });

        let mut close_clicked = false;
        let mut toggle_tower_clicked = false;
        let mut inspect_idx: Option<usize> = None;
        let mut watch_battle_id: Option<String> = None;
        let seeded_tower = self.seeded_tower;

        let resp = egui::Area::new(Id::new("shop_crown_modal"))
            .order(Order::Foreground)
            .movable(false)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen_rect.size());
                ui.set_max_size(screen_rect.size());
                let mut inner_rect = Rect::NOTHING;
                ScrollArea::vertical()
                    .id_salt("crown_modal_scroll")
                    .max_height(screen_rect.height())
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(top_pad);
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
                                        .stroke(Stroke::new(1.0, LINE_DIALOG))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(12.0)
                                        .show(ui, |ui| {
                                            ui.set_width((dialog_w - 24.0).max(220.0));
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("Crown · Floor {height}"))
                                                .font(font_bold(15.0))
                                                .color(GOLD_HEAD),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let job = plain_job("Back", font_type(12.5), INK);
                                                if shop_btn(
                                                    ui,
                                                    BtnStyle::Default,
                                                    true,
                                                    60.0,
                                                    30.0,
                                                    job,
                                                )
                                                .clicked()
                                                {
                                                    close_clicked = true;
                                                }
                                                if !is_online || dev_mode {
                                                    ui.add_space(6.0);
                                                    let toggle_lbl = if seeded_tower {
                                                        "Empty Tower"
                                                    } else {
                                                        "Seeded Tower"
                                                    };
                                                    let toggle_tip = if seeded_tower {
                                                        "Start a fresh 3-Ghost tower with no seeded bots"
                                                    } else {
                                                        "Load the seeded Floor 20 bot tower"
                                                    };
                                                    let t_job = plain_job(
                                                        toggle_lbl,
                                                        font_type(11.5),
                                                        Color32::from_rgb(0xBB, 0xBB, 0xBB),
                                                    );
                                                    if shop_btn(
                                                        ui,
                                                        BtnStyle::Flat,
                                                        true,
                                                        104.0,
                                                        30.0,
                                                        t_job,
                                                    )
                                                    .on_hover_text(toggle_tip)
                                                    .clicked()
                                                    {
                                                        toggle_tower_clicked = true;
                                                    }
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(6.0);
                                    let subtitle = if let Some((ref owner, is_bot, defenses, _)) = crown_meta {
                                        let bot_tag = if is_bot { " [bot]" } else { "" };
                                        let def_tag = if defenses > 0 {
                                            format!(
                                                " · {defenses} {}",
                                                if defenses == 1 { "defense" } else { "defenses" }
                                            )
                                        } else {
                                            String::new()
                                        };
                                        format!(
                                            "Defended by {owner}{bot_tag}{def_tag} · {} {} (tap to inspect)",
                                            champion.len(),
                                            if champion.len() == 1 { "unit" } else { "units" }
                                        )
                                    } else {
                                        format!(
                                            "Champion · {} {} · Front -> (tap a unit to inspect)",
                                            champion.len(),
                                            if champion.len() == 1 { "unit" } else { "units" }
                                        )
                                    };
                                    ui.label(
                                        RichText::new(subtitle)
                                            .font(font_type(12.0))
                                            .color(SUB),
                                    );
                                    ui.add_space(10.0);

                                    let n = champion.len().max(1);
                                    let gap = 8.0;
                                    let inner_w = ui.available_width();
                                    let item_w = ((inner_w - gap * (n - 1) as f32) / n as f32)
                                        .clamp(68.0, 96.0);
                                    let total_w = item_w * n as f32 + gap * (n - 1) as f32;
                                    let inset = ((inner_w - total_w) * 0.5).max(0.0);

                                    ScrollArea::horizontal()
                                        .id_salt("crown_team_row")
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            ui.horizontal_top(|ui| {
                                                ui.spacing_mut().item_spacing = vec2(gap, 0.0);
                                                if inset > 0.0 {
                                                    ui.add_space(inset);
                                                }
                                                // Front on right (matching Team orientation)
                                                for i in (0..champion.len()).rev() {
                                                    let u = &champion[i];
                                                    let col_resp = ui.allocate_ui_with_layout(
                                                        vec2(item_w, 0.0),
                                                        egui::Layout::top_down(egui::Align::Center),
                                                        |ui| {
                                                            ui.set_width(item_w);
                                                            let port_side =
                                                                (item_w - 4.0).min(76.0);
                                                            let rect = paint_portrait(
                                                                ui, tiles, screen, u, port_side,
                                                                1.0,
                                                            );
                                                            ui.add_space(4.0);
                                                            let job = fused_name_job(
                                                                u,
                                                                font_bold(12.0),
                                                                item_w,
                                                            );
                                                            ui.add(egui::Label::new(job).truncate());
                                                            rect
                                                        },
                                                    );
                                                    let click = ui.interact(
                                                        col_resp.response.rect,
                                                        Id::new(("crown_unit", i)),
                                                        Sense::click(),
                                                    );
                                                    if click.hovered() {
                                                        ui.ctx().set_cursor_icon(
                                                            CursorIcon::PointingHand,
                                                        );
                                                    }
                                                    if click.clicked() {
                                                        inspect_idx = Some(i);
                                                    }
                                                }
                                            });
                                        });

                                    if let Some((_, _, _, ref activity)) = crown_meta
                                        && !activity.is_empty()
                                    {
                                        ui.add_space(12.0);
                                        rail_divider(ui, ui.available_width());
                                        ui.add_space(10.0);
                                        ui.label(
                                            RichText::new("Recent Tower Activity")
                                                .font(font_bold(12.5))
                                                .color(INK),
                                        );
                                        ui.add_space(6.0);
                                        for item in activity.iter().take(12) {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                let kind_tag = if item.kind == "champion" {
                                                    format!("F{} Crown", item.floor)
                                                } else {
                                                    format!("F{} Boss", item.floor)
                                                };
                                                let tag_col = if item.kind == "champion" {
                                                    GOLD_CROWN
                                                } else {
                                                    MINT
                                                };
                                                ui.label(
                                                    RichText::new(kind_tag)
                                                        .font(font_bold(11.5))
                                                        .color(tag_col),
                                                );
                                                let text = match item.loser_name.as_deref() {
                                                    Some(loser) => {
                                                        format!("{} beat {}", item.winner_name, loser)
                                                    }
                                                    None => {
                                                        format!("{} holds summit", item.winner_name)
                                                    }
                                                };
                                                ui.label(
                                                    RichText::new(text)
                                                        .font(font_type(11.5))
                                                        .color(SUB),
                                                );
                                                if let Some(ref bid) = item.battle_id {
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            let w_job = plain_job(
                                                                "Watch",
                                                                font_bold(11.0),
                                                                GOLD,
                                                            );
                                                            if shop_btn(
                                                                ui,
                                                                BtnStyle::Fuse,
                                                                true,
                                                                56.0,
                                                                22.0,
                                                                w_job,
                                                            )
                                                            .clicked()
                                                            {
                                                                watch_battle_id =
                                                                    Some(bid.clone());
                                                            }
                                                        },
                                                    );
                                                }
                                            });
                                            ui.add_space(4.0);
                                        }
                                    }
                                });
                                },
                            );
                            inner_rect = col.response.rect;
                        });
                        ui.add_space(top_pad);
                    });
                inner_rect
            });

        if let Some(bid) = watch_battle_id {
            self.selection = Selection::None;
            online::emit_open_replay(&bid);
            sfx.push(crate::audio::Cue::Click);
        } else if toggle_tower_clicked {
            self.switch_tower(!self.seeded_tower);
            sfx.push(crate::audio::Cue::StartRun);
        } else if close_clicked {
            self.selection = Selection::None;
            sfx.push(crate::audio::Cue::Click);
        } else if let Some(i) = inspect_idx {
            self.selection = Selection::Inspect(InspectTarget::Crown(i));
            sfx.push(crate::audio::Cue::Click);
        }

        Some(resp.inner)
    }
}

#[derive(Clone, Copy)]
struct LayoutMetrics {
    portrait_limit: f32,
    team_limit: f32,
    wide_desktop: bool,
    rail_compact: bool,
    phone: bool,
    narrow_phone: bool,
    pad: f32,
    board_gap: f32,
    rail_pad: f32,
    offers_gap: f32,
    team_gap: f32,
    section_gap: f32,
    btn_h: f32,
    btn_gap: f32,
    team_item_gap: f32,
    btn_font: f32,
    team_btn_font: f32,
    house_size: f32,
}

impl LayoutMetrics {
    fn for_shop(
        w: f32,
        h: f32,
        offer_btn_rows: usize,
        team_btn_rows: usize,
        max_ab_lines: usize,
        has_empty_team_hint: bool,
    ) -> Self {
        let phone = w <= 680.0;
        let narrow_phone = w <= 380.0;
        if phone {
            return Self {
                portrait_limit: (h - 630.).clamp(86., 126.),
                team_limit: 148.,
                wide_desktop: false,
                rail_compact: false,
                phone: true,
                narrow_phone,
                pad: 10.0,
                board_gap: 14.0,
                rail_pad: 13.0,
                offers_gap: 8.0,
                team_gap: 7.0,
                section_gap: 8.0,
                btn_h: 33.0,
                btn_gap: 5.0,
                team_item_gap: 4.0,
                btn_font: if narrow_phone { 11.0 } else { 12.0 },
                team_btn_font: if narrow_phone { 10.5 } else { 11.0 },
                house_size: 11.0,
            };
        }

        // Desktop: budget the exact vertical chrome (including Fuse / Stack buttons)
        // so the full shop fits cleanly without triggering a vertical scrollbar on shorter screens.
        let tight = h < 660.0;
        let medium = h < 800.0;
        let wide_desktop = w >= 950.0 && !medium;
        let pad = if wide_desktop {
            20.0
        } else if tight {
            8.0
        } else if h < 720.0 {
            10.0
        } else {
            14.0
        };
        let section_gap = if wide_desktop {
            10.0
        } else if tight {
            5.0
        } else {
            7.0
        };
        let btn_h = if tight {
            24.0
        } else if h < 720.0 {
            26.0
        } else if medium {
            28.0
        } else {
            30.0
        };
        let btn_gap = if tight { 3.0 } else if medium { 4.0 } else { 5.0 };
        let team_item_gap = if tight { 2.0 } else if medium { 3.0 } else { 4.0 };
        let ab_font = if wide_desktop { 13.5 } else { 12.0 };
        let title_h = if wide_desktop { 48.0 } else { 42.0 };
        let port_margin = if wide_desktop { 8.0 } else { 6.0 };

        let mut fixed_h = pad * 2.0 + 10.0;
        if offer_btn_rows > 0 {
            let lines = max_ab_lines.max(3) as f32;
            let ab_h = 16.0 + lines * (ab_font * 1.40) + 8.0;
            // Shop header (34) + gap + shell non-portrait + offer buttons
            fixed_h += 34.0 + section_gap + title_h + port_margin * 2.0 + ab_h + 4.0;
            fixed_h += offer_btn_rows as f32 * (btn_h + btn_gap) + 4.0;
        }
        // Divider + Team header + optional empty-team hint
        fixed_h += section_gap * 2.0 + 30.0 + if has_empty_team_hint { 20.0 } else { 0.0 };
        // Team slot chrome: index (14) + name (~19) + xp (~15) + gaps + active team buttons
        fixed_h += 14.0
            + 19.0
            + 15.0
            + team_item_gap * (3.0 + team_btn_rows as f32)
            + team_btn_rows as f32 * btn_h
            + 6.0;

        let portrait_budget = (h - fixed_h).max(128.0);
        let (portrait_limit, team_limit) = if portrait_budget >= 126.0 + 148.0 {
            (126.0, 148.0)
        } else {
            let p = (portrait_budget * 0.46).clamp(64.0, 126.0);
            let t = (portrait_budget - p).clamp(64.0, 148.0);
            (p, t)
        };

        Self {
            portrait_limit,
            team_limit,
            wide_desktop,
            rail_compact: h < 740.0,
            phone: false,
            narrow_phone: false,
            pad,
            board_gap: 14.0,
            rail_pad: if wide_desktop { 18.0 } else { 13.0 },
            offers_gap: if wide_desktop { 12.0 } else { 8.0 },
            team_gap: if wide_desktop { 14.0 } else { 10.0 },
            section_gap,
            btn_h,
            btn_gap,
            team_item_gap,
            btn_font: if tight {
                11.5
            } else if wide_desktop {
                13.0
            } else {
                12.5
            },
            team_btn_font: if tight {
                11.0
            } else if wide_desktop {
                13.0
            } else {
                12.0
            },
            house_size: if wide_desktop { 12.0 } else { 11.0 },
        }
    }

    fn offer_card_width(self, avail_w: f32, offer_count: usize) -> f32 {
        let gap = self.offers_gap;
        if self.phone {
            let visible = if avail_w <= 500.0 { 2.0 } else { 3.0 };
            ((avail_w - gap * (visible - 1.0)) / visible).floor().max(132.0)
        } else {
            let fit = ((avail_w - gap * offer_count.saturating_sub(1) as f32)
                / offer_count.max(1) as f32)
                .floor();
            // Fit all 3-6 offers cleanly on wide desktop; scroll only if cards would crush below 140px.
            fit.max(140.0)
        }
    }

    fn team_slot_width(self, avail_w: f32, slots: usize) -> f32 {
        let gap = self.team_gap;
        if self.phone {
            let visible = if avail_w <= 500.0 { 4.0 } else { 5.0 };
            ((avail_w - gap * (visible - 1.0)) / visible).floor().max(74.0)
        } else {
            let fit = ((avail_w - gap * slots.saturating_sub(1) as f32) / slots.max(5) as f32)
                .floor();
            fit.max(106.0)
        }
    }

    fn card_title_size(self, card_w: f32) -> f32 {
        if self.wide_desktop && card_w >= 175.0 {
            21.0
        } else if card_w < 150.0 {
            16.5
        } else {
            18.5
        }
    }

    fn offer_ability_size(self, card_w: f32) -> f32 {
        if self.wide_desktop && card_w >= 180.0 {
            13.5
        } else if card_w < 152.0 {
            11.0
        } else {
            12.0
        }
    }

    fn unit_name_size(self, slot_w: f32) -> f32 {
        if self.wide_desktop && slot_w >= 130.0 {
            15.0
        } else if self.narrow_phone || slot_w < 84.0 {
            10.5
        } else if self.phone {
            11.5
        } else {
            13.0
        }
    }
}

fn estimate_offer_shell_height(shop: &Shop, card_w: f32, layout: LayoutMetrics) -> f32 {
    let title_h = if layout.wide_desktop { 48.0 } else { 42.0 };
    let port_margin = if layout.wide_desktop { 8.0 } else { 7.0 };
    let port_side = ((card_w - 2.0) * 0.74).clamp(64.0, layout.portrait_limit);
    let ab_font = layout.offer_ability_size(card_w);
    let max_lines = shop
        .offers
        .iter()
        .flatten()
        .map(|o| {
            let u = o.hero.to_fused();
            let extra = u
                .effects
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        Effect::SummonGuardianAngel(_)
                            | Effect::SummonTreant(_)
                            | Effect::SummonTreantCapped { .. }
                    )
                })
                .count();
            3 + extra
        })
        .max()
        .unwrap_or(3);
    let ab_h = 16.0 + max_lines as f32 * (ab_font * 1.40) + 8.0;
    title_h + port_margin * 2.0 + port_side + ab_h
}

#[derive(Clone, Copy)]
struct DetailMetrics {
    name_size: f32,
    stats_size: f32,
    sub_size: f32,
    ability_size: f32,
    defs_size: f32,
    cap_min_h: f32,
    stack_ability_labels: bool,
    compact_stats_grid: bool,
    pad_x: f32,
}

impl DetailMetrics {
    fn standard(compact: bool) -> Self {
        Self {
            name_size: if compact { 17.0 } else { 20.0 },
            stats_size: 12.0,
            sub_size: 11.5,
            ability_size: 12.5,
            defs_size: 11.5,
            cap_min_h: 0.0,
            stack_ability_labels: false,
            compact_stats_grid: false,
            pad_x: 10.0,
        }
    }

    fn fusion(screen_w: f32, phone: bool, narrow: bool, col_w: f32) -> Self {
        if narrow {
            Self {
                name_size: 12.0,
                stats_size: 9.5,
                sub_size: 9.5,
                ability_size: 10.5,
                defs_size: 9.5,
                cap_min_h: 140.0,
                stack_ability_labels: true,
                compact_stats_grid: true,
                pad_x: 4.0,
            }
        } else if phone {
            Self {
                name_size: 13.0,
                stats_size: 10.0,
                sub_size: 10.0,
                ability_size: 11.0,
                defs_size: 10.0,
                cap_min_h: 134.0,
                stack_ability_labels: true,
                compact_stats_grid: col_w < 130.0,
                pad_x: 5.0,
            }
        } else if screen_w >= 950.0 {
            Self {
                name_size: 19.5,
                stats_size: 12.0,
                sub_size: 12.0,
                ability_size: 13.5,
                defs_size: 12.5,
                cap_min_h: 124.0,
                stack_ability_labels: false,
                compact_stats_grid: false,
                pad_x: 9.0,
            }
        } else {
            Self {
                name_size: 16.5,
                stats_size: 11.0,
                sub_size: 11.0,
                ability_size: 12.0,
                defs_size: 11.0,
                cap_min_h: 128.0,
                stack_ability_labels: col_w < 210.0,
                compact_stats_grid: col_w < 165.0,
                pad_x: 7.0,
            }
        }
    }
}

pub(crate) struct BattleCardInfo {
    pub slot_label: String,
    pub power: u16,
    pub health: u16,
    pub max_hp: u16,
    pub status: arena::tier_one::Status,
    pub show_level: bool,
    pub reactions: Option<String>,
}

/// Render the full 2024/2025 unit inspection card on battle hover, positioned cleanly
/// beside the hovered unit without covering it or overflowing the stage.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_battle_hover_card(
    ctx: &egui::Context,
    unit: &FusedUnit,
    battle: &BattleCardInfo,
    anchor_center: Pos2,
    anchor_radius: f32,
    stage: Vec2,
    header: f32,
    seek_top: f32,
) {
    let compact = stage.x < 560.0;
    let card_w = (stage.x * if compact { 0.72 } else { 0.36 })
        .clamp(228.0, 324.0)
        .min((stage.x - 12.0).max(180.0));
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
        pos2((stage.x - 4.0).max(card_w + 8.0), (seek_top - 4.0).max(header + 60.0)),
    );

    egui::Area::new(Id::new("battle_hover_card"))
        .order(Order::Tooltip)
        .interactable(false)
        .movable(false)
        .default_width(card_w)
        .fixed_pos(pos2(px, py))
        .constrain_to(bounds)
        .show(ctx, |ui| {
            ui.set_max_width(card_w);
            egui::Frame::NONE
                .fill(BG_DETAIL)
                .stroke(Stroke::new(1.0, LINE_DIALOG))
                .corner_radius(CornerRadius::same(10))
                .show(ui, |ui| {
                    ui.set_width(card_w);
                    ui.set_max_width(card_w);
                    paint_detail_card(
                        ui,
                        unit,
                        DetailMetrics::standard(compact),
                        true,
                        Some(battle),
                    );
                });
        });
}

fn paint_detail_card(
    ui: &mut Ui,
    u: &FusedUnit,
    m: DetailMetrics,
    show_mappings: bool,
    battle: Option<&BattleCardInfo>,
) {
    let w = ui.available_width();
    let ring_col = fused_tier(u)
        .map(tier_color32)
        .unwrap_or_else(|| tier_color32(1));
    let active_st = battle.map(|b| crate::tag::active_statuses(b.status));

    egui::Frame::NONE
        .fill(BG_DETAIL)
        .corner_radius(CornerRadius {
            nw: 0,
            ne: 0,
            sw: 10,
            se: 10,
        })
        .show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

            // Top .cap box with single or multi-parent house colored border
            let cap_resp = egui::Frame::NONE
                .fill(BG_DETAIL)
                .inner_margin(egui::Margin {
                    left: m.pad_x as i8,
                    right: m.pad_x as i8,
                    top: if m.stack_ability_labels { 7 } else { 10 },
                    bottom: 13,
                })
                .show(ui, |ui| {
                    let cap_w = (w - m.pad_x * 2.0).max(60.0);
                    ui.set_width(cap_w);
                    if m.cap_min_h > 0.0 {
                        ui.set_min_height((m.cap_min_h - 20.0).max(60.0));
                    }
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 5.0);
                        if let Some(b) = battle {
                            ui.label(
                                RichText::new(&b.slot_label)
                                    .font(font_type((m.sub_size - 1.0).max(9.5)))
                                    .color(SUB),
                            );
                        }
                        let name_job = fused_name_job(u, font_bold(m.name_size), ui.available_width());
                        ui.label(name_job);

                        // 2025 TagWidget stat pills (`[Pwr | N] [Hp | N] [Lvl | N] [Xp | x/y]`)
                        let pwr_col = crate::tag::tag_fill_from_c32(GOLD);
                        let hp_col = crate::tag::tag_fill_from_c32(ORB_HP);
                        let lvl_col = crate::tag::tag_fill_from_c32(STAT_LVL);
                        let xp_col = crate::tag::tag_fill_from_c32(STAT_XP);
                        let mut stat_tags = Vec::new();
                        if let Some(b) = battle {
                            let pwr_val_col = if b.power > u.pwr {
                                GOOD
                            } else if b.power < u.pwr {
                                DANGER
                            } else {
                                crate::tag::TAG_VALUE_INK
                            };
                            let damaged = b.health < b.max_hp;
                            let hp_text = if damaged {
                                format!("{}/{}", b.health, b.max_hp)
                            } else {
                                b.health.to_string()
                            };
                            let hp_val_col = if damaged {
                                DANGER
                            } else if b.health > u.hp {
                                GOOD
                            } else {
                                crate::tag::TAG_VALUE_INK
                            };
                            stat_tags.push(
                                crate::tag::TagSpec::new("Pwr", b.power.to_string(), pwr_col)
                                    .with_value_color(pwr_val_col),
                            );
                            stat_tags.push(
                                crate::tag::TagSpec::new("Hp", hp_text, hp_col)
                                    .with_value_color(hp_val_col),
                            );
                            if b.show_level || u.lvl > 1 {
                                stat_tags.push(crate::tag::TagSpec::new(
                                    "Lvl",
                                    u.lvl.to_string(),
                                    lvl_col,
                                ));
                            }
                        } else {
                            stat_tags.push(crate::tag::TagSpec::new(
                                "Pwr",
                                u.pwr.to_string(),
                                pwr_col,
                            ));
                            stat_tags.push(crate::tag::TagSpec::new("Hp", u.hp.to_string(), hp_col));
                            stat_tags.push(crate::tag::TagSpec::new(
                                "Lvl",
                                u.lvl.to_string(),
                                lvl_col,
                            ));
                            stat_tags.push(crate::tag::TagSpec::new(
                                "Xp",
                                format!("{}/{}", u.xp, u.lvl),
                                xp_col,
                            ));
                        }
                        let tag_font = (m.stats_size - 0.5).clamp(8.5, 11.5);
                        if m.compact_stats_grid && stat_tags.len() == 4 {
                            crate::tag::ui_tag_rows_centered(ui, &stat_tags[..2], tag_font, cap_w);
                            crate::tag::ui_tag_rows_centered(ui, &stat_tags[2..], tag_font, cap_w);
                        } else {
                            crate::tag::ui_tag_rows_centered(ui, &stat_tags, tag_font, cap_w);
                        }

                        // Active battle statuses as 2025 TagWidget pills (full names so hover explains 2-letter tags!)
                        if let Some(statuses) = active_st.as_ref().filter(|s| !s.is_empty()) {
                            let status_tags: Vec<crate::tag::TagSpec> = statuses
                                .iter()
                                .map(|st| {
                                    crate::tag::TagSpec::new(
                                        st.name,
                                        st.count.to_string(),
                                        st.fill_color(),
                                    )
                                })
                                .collect();
                            crate::tag::ui_tag_rows_centered(
                                ui,
                                &status_tags,
                                (tag_font - 0.5).max(9.0),
                                cap_w,
                            );
                        }

                        // Fusibility status (shop / inspect / fusion only; omitted in live battle)
                        if battle.is_none() && u.primary_base() != "Ghost" {
                            if u.fusible() {
                                ui.label(
                                    RichText::new("Fusible")
                                        .font(font_bold(m.sub_size))
                                        .color(GOLD),
                                );
                            } else {
                                ui.label(
                                    RichText::new(format!("Fusible from lvl {}", u.bases.len() + 1))
                                        .font(font_type(m.sub_size))
                                        .color(SUB),
                                );
                            }
                        }

                        // Houses with each parent's Roman tier numeral
                        ui.label(houses_job(u, m.sub_size, ui.available_width()));
                    });
                })
                .response;

            // Paint cap border (gradient across parent house colors when fused!)
            let cap_rect = cap_resp.rect;
            paint_cap_border(ui.painter(), cap_rect, u);

            // Tier indicator dot centered on bottom border of cap (.cap:after)
            let dot_center = pos2(cap_rect.center().x, cap_rect.bottom());
            ui.painter().circle(
                dot_center,
                7.5,
                ring_col,
                Stroke::new(2.0, Color32::from_rgb(0x30, 0x30, 0x30)),
            );

            // .ability rows (omit empty ability section for plain creatures / stat-only tokens)
            if !u.triggers.is_empty() || !u.targets.is_empty() || !u.effects.is_empty() {
                ui.add_space(7.0);
                paint_ability_block(
                    ui,
                    u,
                    w,
                    0.0,
                    m.ability_size,
                    BG_DETAIL,
                    false,
                    m.stack_ability_labels,
                    CornerRadius::ZERO,
                );
            } else {
                ui.add_space(9.0);
            }

            // .defs block (deduplicated effect definitions + any active battle statuses on this unit)
            let mut defs = collect_definitions(u);
            if let Some(statuses) = active_st.as_ref() {
                for st in statuses {
                    if !defs.iter().any(|(name, _, _)| *name == st.name) {
                        defs.push((st.name, st.fill_color(), st.description.to_owned()));
                    }
                }
            }
            if !defs.is_empty() {
                egui::Frame::NONE
                    .fill(BG_DETAIL)
                    .inner_margin(egui::Margin {
                        left: m.pad_x as i8,
                        right: m.pad_x as i8,
                        top: 0,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.set_width((w - m.pad_x * 2.0).max(56.0));
                        let line_y = ui.cursor().min.y;
                        ui.painter().line_segment(
                            [
                                pos2(ui.min_rect().left(), line_y),
                                pos2(ui.min_rect().left() + ui.available_width(), line_y),
                            ],
                            Stroke::new(1.0, LINE_DEFS),
                        );
                        ui.add_space(7.0);
                        ui.spacing_mut().item_spacing = vec2(0.0, 5.0);
                        for (name, color, desc) in defs {
                            let mut job = LayoutJob::default();
                            job.wrap.max_width = ui.available_width();
                            job.append(
                                name,
                                0.0,
                                TextFormat::simple(font_bold(m.defs_size), color),
                            );
                            job.append(" ", 0.0, TextFormat::simple(font_type(m.defs_size), SUB));
                            job.append(&desc, 0.0, TextFormat::simple(font_type(m.defs_size), SUB));
                            ui.label(job);
                        }
                    });
            }

            // In Inspect / Hover peek / Battle hover, also show trigger -> target resolution for fused units.
            if show_mappings && u.is_fused() {
                egui::Frame::NONE
                    .fill(BG_DETAIL)
                    .inner_margin(egui::Margin {
                        left: m.pad_x as i8,
                        right: m.pad_x as i8,
                        top: 0,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.set_width((w - m.pad_x * 2.0).max(56.0));
                        let line_y = ui.cursor().min.y;
                        ui.painter().line_segment(
                            [
                                pos2(ui.min_rect().left(), line_y),
                                pos2(ui.min_rect().left() + ui.available_width(), line_y),
                            ],
                            Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x40)),
                        );
                        ui.add_space(6.0);
                        paint_mappings(ui, u, m.defs_size, ui.available_width());
                    });
            }

            // Paused wave reaction details when inspecting a unit mid-wave in battle.
            if let Some(reactions) = battle.and_then(|b| b.reactions.as_deref()) {
                egui::Frame::NONE
                    .fill(BG_DETAIL)
                    .inner_margin(egui::Margin {
                        left: m.pad_x as i8,
                        right: m.pad_x as i8,
                        top: 0,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.set_width((w - m.pad_x * 2.0).max(56.0));
                        let line_y = ui.cursor().min.y;
                        ui.painter().line_segment(
                            [
                                pos2(ui.min_rect().left(), line_y),
                                pos2(ui.min_rect().left() + ui.available_width(), line_y),
                            ],
                            Stroke::new(1.0, Color32::from_rgb(0x40, 0x40, 0x40)),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(reactions)
                                .font(font_type(m.defs_size))
                                .color(MINT),
                        );
                    });
            }
        });
}

fn paint_cap_border(painter: &egui::Painter, rect: Rect, u: &FusedUnit) {
    let colors: Vec<Color32> = u.bases.iter().map(|b| hero_color(b)).collect();
    if colors.len() <= 1 {
        let col = colors.first().copied().unwrap_or(LINE_DIALOG);
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, col), StrokeKind::Inside);
        return;
    }
    let first = colors[0];
    let last = *colors.last().unwrap();
    let steps = 24usize;
    let dx = rect.width() / steps as f32;
    for s in 0..steps {
        let t = (s as f32 + 0.5) / steps as f32;
        let scaled = t * (colors.len() - 1) as f32;
        let idx = (scaled.floor() as usize).min(colors.len() - 2);
        let frac = scaled - idx as f32;
        let col = mix_color(colors[idx], colors[idx + 1], frac);
        let x0 = rect.left() + s as f32 * dx;
        let x1 = x0 + dx + 0.5;
        painter.line_segment([pos2(x0, rect.top() + 0.5), pos2(x1, rect.top() + 0.5)], Stroke::new(1.0, col));
        painter.line_segment(
            [pos2(x0, rect.bottom() - 0.5), pos2(x1, rect.bottom() - 0.5)],
            Stroke::new(1.0, col),
        );
    }
    painter.line_segment(
        [pos2(rect.left() + 0.5, rect.top()), pos2(rect.left() + 0.5, rect.bottom())],
        Stroke::new(1.0, first),
    );
    painter.line_segment(
        [pos2(rect.right() - 0.5, rect.top()), pos2(rect.right() - 0.5, rect.bottom())],
        Stroke::new(1.0, last),
    );
}

fn collect_definitions(u: &FusedUnit) -> Vec<(&'static str, Color32, String)> {
    if u.primary_base() == "Ghost" {
        return vec![(
            "Ghost",
            tint_color(hero_color("Ghost")),
            "At the end of each turn, every living Ghost gains +1 power and +1 HP.".into(),
        )];
    }
    let mut seen: HashSet<&'static str> = HashSet::new();
    let mut out = Vec::new();
    if u.triggers.contains(&arena::tier_one::Trigger::AfterStrike) {
        out.push(("After Strike", INK, "Only fires if this hero survives the strike.".into()));
    }
    for (idx, &eff) in u.effects.iter().enumerate() {
        let (name, _) = effect_label_parts(eff);
        if seen.insert(name) {
            let base = u
                .effect_indices
                .get(idx)
                .and_then(|&bi| u.bases.get(bi as usize))
                .map_or(u.primary_base(), String::as_str);
            out.push((name, tint_color(hero_color(base)), effect_definition(eff)));
        }
    }
    out
}

fn paint_mappings(ui: &mut Ui, u: &FusedUnit, size: f32, max_w: f32) {
    ui.spacing_mut().item_spacing = vec2(0.0, 3.0);
    for m in u.preview_mappings() {
        let mut job = LayoutJob::default();
        job.wrap.max_width = max_w;
        job.append(
            &format!("{} + {} → ", m.trigger_name, m.target_name),
            0.0,
            TextFormat::simple(font_type(size), Color32::from_rgb(0xCC, 0xCC, 0xCC)),
        );
        job.append(
            m.recipient,
            0.0,
            TextFormat::simple(font_bold(size), INK),
        );
        if !m.has_live_effect {
            job.append(" (no-op)", 0.0, TextFormat::simple(font_bold(size), DANGER));
        }
        ui.label(job);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_ability_block(
    ui: &mut Ui,
    u: &FusedUnit,
    width: f32,
    min_h: f32,
    font_size: f32,
    bg: Color32,
    top_border: bool,
    stack_labels: bool,
    corner: CornerRadius,
) -> Rect {
    let pad_x = if stack_labels { 4.0 } else { 7.0 };
    let pad_y = 8.0;
    let resp = egui::Frame::NONE
        .fill(bg)
        .corner_radius(corner)
        .inner_margin(egui::Margin::symmetric(pad_x as i8, pad_y as i8))
        .show(ui, |ui| {
            let inner_w = (width - pad_x * 2.0).max(52.0);
            ui.set_width(inner_w);
            if min_h > pad_y * 2.0 {
                ui.set_min_height(min_h - pad_y * 2.0);
            }
            ui.spacing_mut().item_spacing = vec2(0.0, 5.0);

            if u.primary_base() == "Ghost" {
                paint_ability_part(
                    ui,
                    "trg:",
                    BAR_TRG,
                    &[plain_job("Turn End", font_type(font_size), INK)],
                    font_size,
                    inner_w,
                    stack_labels,
                );
                paint_ability_part(
                    ui,
                    "tar:",
                    BAR_TAR,
                    &[plain_job("Self", font_type(font_size), INK)],
                    font_size,
                    inner_w,
                    stack_labels,
                );
                paint_ability_part(
                    ui,
                    "eff:",
                    BAR_EFF,
                    &[plain_job("+1/+1", font_bold(font_size), INK)],
                    font_size,
                    inner_w,
                    stack_labels,
                );
                return;
            }

            let val_w = if stack_labels {
                (inner_w - 6.0).max(40.0)
            } else {
                (inner_w - font_size * 2.5 - 12.0).max(40.0)
            };

            let trg_jobs: Vec<LayoutJob> = u
                .triggers
                .iter()
                .map(|t| {
                    let mut job = plain_job(t.name(), font_type(font_size), INK);
                    job.wrap.max_width = val_w;
                    job
                })
                .collect();
            let tar_jobs: Vec<LayoutJob> = u
                .targets
                .iter()
                .map(|t| {
                    let mut job = plain_job(t.name(), font_type(font_size), INK);
                    job.wrap.max_width = val_w;
                    job
                })
                .collect();
            let eff_jobs: Vec<LayoutJob> = u
                .effects
                .iter()
                .enumerate()
                .map(|(idx, &eff)| {
                    let base = u
                        .effect_indices
                        .get(idx)
                        .and_then(|&bi| u.bases.get(bi as usize))
                        .map_or(u.primary_base(), String::as_str);
                    let col = effect_tint_color(hero_color(base));
                    let (name, val) = effect_label_parts(eff);
                    let mut job = LayoutJob::default();
                    job.wrap.max_width = val_w;
                    job.append(name, 0.0, TextFormat::simple(font_bold(font_size), col));
                    if let Some(v) = val {
                        job.append(
                            &format!(" {v}"),
                            0.0,
                            TextFormat::simple(font_type(font_size), INK),
                        );
                    }
                    job
                })
                .collect();

            paint_ability_part(ui, "trg:", BAR_TRG, &trg_jobs, font_size, inner_w, stack_labels);
            paint_ability_part(ui, "tar:", BAR_TAR, &tar_jobs, font_size, inner_w, stack_labels);
            paint_ability_part(ui, "eff:", BAR_EFF, &eff_jobs, font_size, inner_w, stack_labels);
        })
        .response;

    if top_border {
        ui.painter().line_segment(
            [
                pos2(resp.rect.left(), resp.rect.top()),
                pos2(resp.rect.right(), resp.rect.top()),
            ],
            Stroke::new(1.0, LINE_ABILITY),
        );
    }
    resp.rect
}

fn paint_ability_part(
    ui: &mut Ui,
    label: &str,
    bar_color: Color32,
    values: &[LayoutJob],
    font_size: f32,
    inner_w: f32,
    stack_labels: bool,
) {
    let label_font = font_type((font_size * 0.94).max(9.5));
    let draw_values = |ui: &mut Ui, val_w: f32| {
        let bar_x = ui.cursor().min.x;
        let resp = ui.allocate_ui_with_layout(
            vec2(val_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 2.5);
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 6,
                        right: 0,
                        top: 0,
                        bottom: 0,
                    })
                    .show(ui, |ui| {
                        ui.set_width((val_w - 6.0).max(32.0));
                        for job in values {
                            ui.label(job.clone());
                        }
                    });
            },
        );
        let r = resp.response.rect;
        ui.painter().line_segment(
            [pos2(bar_x + 1.0, r.top() + 1.0), pos2(bar_x + 1.0, r.bottom() - 1.0)],
            Stroke::new(1.5, bar_color),
        );
    };

    if stack_labels {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
            ui.label(RichText::new(label).font(label_font).color(MUTED));
            draw_values(ui, inner_w);
        });
    } else {
        let lbl_w = (font_size * 2.55).max(26.0);
        let val_w = (inner_w - lbl_w - 4.0).max(40.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
            ui.allocate_ui_with_layout(
                vec2(lbl_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.label(RichText::new(label).font(label_font).color(MUTED));
                },
            );
            draw_values(ui, val_w);
        });
    }
}

fn paint_portrait(
    ui: &mut Ui,
    tiles: &mut Vec<VisibleTile>,
    screen: Vec2,
    u: &FusedUnit,
    side: f32,
    art_alpha: f32,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::empty());
    paint_portrait_in_rect(ui, tiles, screen, u, rect, art_alpha);
    rect
}

fn paint_portrait_in_rect(
    ui: &mut Ui,
    tiles: &mut Vec<VisibleTile>,
    screen: Vec2,
    u: &FusedUnit,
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
    let tier = fused_tier(u);
    let ring_col = tier.map(tier_color32).unwrap_or_else(|| tier_color32(1));

    // .disc (inset 5.8%, glowing tier ring + #090909 background)
    let disc_r = s * 0.442;
    let ring_w = (s * 0.021).max(1.7);
    painter.circle_filled(center, disc_r, BG_ARENA);
    painter.circle_stroke(center, disc_r, Stroke::new(ring_w * 2.8, with_alpha(ring_col, 0.16)));
    painter.circle_stroke(center, disc_r, Stroke::new(ring_w * 1.7, with_alpha(ring_col, 0.32)));
    painter.circle_stroke(center, disc_r, Stroke::new(ring_w, ring_col));

    // Compose animated GPU shader tile per base hero in order (rendered on Layer 1 over disc,
    // with shader cutouts protecting the 4 corner orbs).
    let art_radius = s * 0.414;
    for base in &u.bases {
        tiles.push(VisibleTile {
            hero_index: visual_index(base),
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

    // 4 corner orbs matching Arena-shop.html & shader orb cutout coordinates exactly
    // Top-left: Level (Arabic)
    paint_orb(
        &painter,
        pos2(rect.left() + s * 0.115, rect.top() + s * 0.105),
        s * 0.105,
        ORB_LVL,
        &u.lvl.to_string(),
        font_bold((s * 0.14).clamp(8.5, 22.0)),
        Color32::WHITE,
        false,
    );

    // Top-right: Tier (colored Roman numeral I-V in Merriweather)
    if let Some(t) = tier {
        let roman = tier_roman(t);
        let font_k = match roman.len() {
            1 => 0.14,
            2 => 0.124,
            _ => 0.108,
        };
        paint_orb(
            &painter,
            pos2(rect.left() + s * 0.875, rect.top() + s * 0.115),
            s * 0.115,
            ring_col,
            roman,
            font_merri((s * font_k).clamp(8.0, 21.0)),
            tier_text_color(t),
            false,
        );
    }

    // Bottom-left: PWR (gold, bold, underlined)
    paint_orb(
        &painter,
        pos2(rect.left() + s * 0.135, rect.top() + s * 0.865),
        s * 0.135,
        ORB_PWR,
        &u.pwr.to_string(),
        font_bold((s * 0.18).clamp(9.5, 26.0)),
        ORB_PWR_TEXT,
        true,
    );

    // Bottom-right: HP (red ring, bold white)
    paint_orb(
        &painter,
        pos2(rect.left() + s * 0.865, rect.top() + s * 0.865),
        s * 0.135,
        ORB_HP,
        &u.hp.to_string(),
        font_bold((s * 0.18).clamp(9.5, 26.0)),
        Color32::WHITE,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_orb(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    ring_col: Color32,
    text: &str,
    font: FontId,
    text_col: Color32,
    underline: bool,
) {
    let border_w = (radius * 0.17).max(1.3);
    painter.circle_stroke(
        center,
        radius + border_w * 0.4,
        Stroke::new(border_w * 2.2, with_alpha(ring_col, 0.24)),
    );
    painter.circle_filled(center, radius, BG_ORB);
    painter.circle_stroke(
        center,
        radius - border_w * 0.6,
        Stroke::new(border_w * 1.4, with_alpha(ring_col, 0.26)),
    );
    painter.circle_stroke(center, radius, Stroke::new(border_w, ring_col));
    let galley = painter.layout_no_wrap(text.to_owned(), font, text_col);
    let text_pos = center - galley.size() * 0.5;
    painter.galley(text_pos, galley.clone(), text_col);
    if underline {
        let y = text_pos.y + galley.size().y - 0.5;
        let hw = galley.size().x * 0.48;
        painter.line_segment(
            [pos2(center.x - hw, y), pos2(center.x + hw, y)],
            Stroke::new(1.0, text_col),
        );
    }
}

pub(crate) fn paint_dashed_rect(
    painter: &egui::Painter,
    rect: Rect,
    width: f32,
    color: Color32,
    dash: f32,
    gap: f32,
) {
    let stroke = Stroke::new(width, color);
    let edges = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (a, b) in edges {
        let d = b - a;
        let len = d.length();
        if len <= 0.1 {
            continue;
        }
        let dir = d / len;
        let mut t = 0.0;
        while t < len {
            let end = (t + dash).min(len);
            painter.line_segment([a + dir * t, a + dir * end], stroke);
            t += dash + gap;
        }
    }
}

pub(crate) fn paint_drag_arrow(painter: &egui::Painter, from: Pos2, to: Pos2) {
    let delta = to - from;
    let len = delta.length();
    if len < 4.0 {
        return;
    }
    let dir = delta / len;
    let perp = vec2(-dir.y, dir.x);
    let stroke = Stroke::new(2.5, GOLD_ARROW);
    painter.line_segment([from, to], stroke);
    let head = 10.0;
    let wing = 6.0;
    let base = to - dir * head;
    painter.line_segment([base + perp * wing, to], stroke);
    painter.line_segment([base - perp * wing, to], stroke);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnStyle {
    Default,
    Active,
    Flat,
    Ice,
    Fuse,
    Danger,
    Crown,
}

fn plain_job(text: &str, font: FontId, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(text, 0.0, TextFormat::simple(font, color));
    job
}

fn priced_job(prefix: &str, price: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(prefix, 0.0, TextFormat::simple(font_type(size), INK));
    job.append(price, 0.0, TextFormat::simple(font_bold(size), GOLD));
    job
}

// The web walkthrough reads the last painted button centres. It still has
// to deliver real mouse/touch events, including through clipping and modals.
#[cfg(target_arch = "wasm32")]
thread_local! {
    static CONTROLS: std::cell::RefCell<Vec<(String, f32, f32)>> = const {
        std::cell::RefCell::new(Vec::new())
    };
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn arena_run_controls() -> String {
    CONTROLS.with_borrow(|items| serde_json::to_string(items).unwrap())
}

pub(crate) fn clear_controls() {
    #[cfg(target_arch = "wasm32")]
    CONTROLS.with_borrow_mut(Vec::clear);
}

pub(crate) fn track_control(label: &str, response: egui::Response) -> egui::Response {
    #[cfg(target_arch = "wasm32")]
    {
        let p = response.rect.center();
        if response.interact_rect.contains(p) {
            CONTROLS.with_borrow_mut(|items| items.push((label.to_owned(), p.x, p.y)));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = label;
    response
}

fn shop_btn(
    ui: &mut Ui,
    style: BtnStyle,
    enabled: bool,
    width: f32,
    height: f32,
    mut job: LayoutJob,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, height),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let resp = if enabled { track_control(&job.text, resp) } else { resp };
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let alpha = if enabled { 1.0 } else { 0.42 };
    let (fill, border, radius) = match style {
        BtnStyle::Default => (
            if hovered { BTN_HOVER_BG } else { BTN_BG },
            if hovered { GOLD } else { BTN_BORDER },
            6,
        ),
        BtnStyle::Active => (BTN_HOVER_BG, GOLD, 6),
        BtnStyle::Flat => (
            if hovered { BTN_HOVER_BG } else { Color32::TRANSPARENT },
            if hovered { GOLD } else { LINE_TEAM },
            16,
        ),
        BtnStyle::Ice => (
            if hovered { BTN_HOVER_BG } else { BTN_ICE_BG },
            if hovered { GOLD } else { BTN_ICE_BORDER },
            16,
        ),
        BtnStyle::Fuse => (
            if hovered { BTN_HOVER_BG } else { BTN_BG },
            if hovered { GOLD } else { BTN_FUSE_BORDER },
            6,
        ),
        BtnStyle::Danger => (
            if hovered { BTN_HOVER_BG } else { BTN_BG },
            if hovered { GOLD } else { BTN_BORDER },
            6,
        ),
        BtnStyle::Crown => (
            if hovered { BTN_HOVER_BG } else { Color32::TRANSPARENT },
            if hovered { GOLD } else { LINE_TEAM },
            16,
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
        if hovered && !matches!(style, BtnStyle::Danger) {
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

struct OnlineRailInfo<'a> {
    username: &'a str,
    tg_linked: bool,
    dev_mode: bool,
    busy: bool,
    last_battle_id: Option<&'a str>,
    last_opponent: Option<&'a str>,
}

#[derive(Default)]
struct ShopAction {
    submit: Option<bool>,
    exit: bool,
    restart: bool,
    toggle_tower: bool,
    toggle_sound: bool,
    toggle_music: bool,
    open_account: bool,
    copy_replay: Option<String>,
}

impl ShopAction {
    #[allow(clippy::too_many_arguments)]
    fn desktop_rail(
        &mut self,
        ui: &mut Ui,
        layout: LayoutMetrics,
        selection: &mut Selection,
        r: &Run,
        height: u32,
        has_boss: bool,
        seeded_tower: bool,
        last: Option<(Fight, ResultKind, u32)>,
        interactive: bool,
        muted: bool,
        music_muted: bool,
        online: Option<OnlineRailInfo<'_>>,
        sfx: &mut Vec<crate::audio::Cue>,
    ) {
        let w = ui.available_width();
        let floor = r.shop.floor;
        let over = r.over();
        let rc = layout.rail_compact;
        let sp_sm = if rc { 3.0 } else { 6.0 };
        let sp_md = if rc { 6.0 } else { 10.0 };
        let sp_lg = if rc { 8.0 } else { 12.0 };
        let primary_h = if rc { 31.0 } else { 36.0 };
        let flat_h = if rc { 26.0 } else { 30.0 };
        let stat_lbl_sz = if layout.wide_desktop { 13.0 } else { 12.0 };
        let stat_val_sz = if layout.wide_desktop { 15.5 } else { 14.0 };

        ui.label(RichText::new("Info").font(font_bold(15.0)).color(INK));
        ui.add_space(sp_md);

        // Info stats block
        let lives_col = if r.lives >= 3 {
            GOOD
        } else if r.lives == 2 {
            GOLD
        } else {
            DANGER
        };
        stat_row(
            ui,
            w,
            "Gold",
            &format!("{} G", r.shop.gold),
            stat_lbl_sz,
            if rc { 16.0 } else { 18.0 },
            GOLD,
        );
        ui.add_space(sp_sm);
        stat_row(
            ui,
            w,
            "Lives",
            &format!("{}/4", r.lives),
            stat_lbl_sz,
            stat_val_sz,
            lives_col,
        );
        ui.add_space(sp_sm);
        stat_row(
            ui,
            w,
            "Floor",
            &format!("{floor}/{height}"),
            stat_lbl_sz,
            stat_val_sz,
            Color32::from_rgb(0xE3, 0xE3, 0xE3),
        );
        ui.add_space(sp_sm);
        stat_row(
            ui,
            w,
            "Streak",
            &r.streak.to_string(),
            stat_lbl_sz,
            stat_val_sz,
            Color32::from_rgb(0xE3, 0xE3, 0xE3),
        );
        if r.recoveries > 0 {
            ui.add_space(sp_sm);
            stat_row(
                ui,
                w,
                "Recoveries",
                &format!("+{}", r.recoveries),
                stat_lbl_sz,
                stat_val_sz,
                GOOD,
            );
        }
        ui.add_space(sp_md);
        rail_divider(ui, w);

        // Game Over / Victory status OR Shop Odds
        if over {
            ui.add_space(sp_md);
            let won = last.is_some_and(|(_, o, _)| o == ResultKind::Win);
            ui.label(
                RichText::new(if won { "Victory" } else { "Game over" })
                    .font(font_bold(16.0))
                    .color(if won { GOOD } else { DANGER }),
            );
            if won && let Some((kind, _, _)) = last {
                ui.add_space(3.0);
                ui.label(
                    RichText::new(format!(
                        "Defending floor {}",
                        if kind == Fight::Champion {
                            floor + 1
                        } else {
                            floor
                        }
                    ))
                    .font(font_type(12.0))
                    .color(SUB),
                );
            }
            ui.add_space(sp_md);
            rail_divider(ui, w);
        } else {
            ui.add_space(sp_md - 1.0);
            ui.label(RichText::new("Shop odds").font(font_type(11.5)).color(SUB))
                .on_hover_text(
                    "Unrestricted offers. The first slot draws from houses on your team.",
                );
            ui.add_space(sp_sm);
            let mut counts = [0u32; 5];
            for (h, weight) in r.shop.eligible(false) {
                counts[h.tier as usize - 1] += weight;
            }
            let total: u32 = counts.iter().sum();
            let odds_sz = if layout.wide_desktop { 13.0 } else { 12.0 };
            for (idx, &count) in counts.iter().enumerate() {
                let tier = idx as u8 + 1;
                let unlocked = count > 0 && total > 0;
                ui.horizontal(|ui| {
                    ui.set_width(w);
                    ui.label(
                        RichText::new(format!("Tier {}", tier_roman(tier)))
                            .font(font_bold(odds_sz))
                            .color(tier_text_color(tier)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if unlocked {
                            let pct = (100.0 * count as f32 / total as f32).round() as u32;
                            ui.label(
                                RichText::new(format!("{pct}%"))
                                    .font(font_bold(odds_sz))
                                    .color(INK),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!("F{}", r.shop.economy.starts[idx]))
                                    .font(font_type(odds_sz))
                                    .color(MUTED),
                            );
                        }
                    });
                });
                ui.add_space(if rc { 1.5 } else { 3.0 });
            }
            ui.add_space(sp_md - 1.0);
            rail_divider(ui, w);
        }

        // Battle & navigation buttons
        ui.add_space(sp_lg);
        let btn_font = if layout.wide_desktop { 13.5 } else { 12.5 };
        let choosing = matches!(
            *selection,
            Selection::StackOffer(_) | Selection::StackTeam(_) | Selection::Fuse(_)
        );
        if over {
            let job = plain_job("New Run", font_bold(btn_font), GOLD);
            if shop_btn(ui, BtnStyle::Fuse, interactive, w, primary_h, job).clicked() {
                self.restart = true;
            }
        } else if !choosing {
            let summit = floor == height;
            let ready = interactive && !r.shop.team.is_empty();
            let battle_lbl = if summit {
                "Final Battle"
            } else {
                "Start Battle"
            };
            let b_job = plain_job(battle_lbl, font_bold(btn_font), INK);
            if shop_btn(ui, BtnStyle::Default, ready, w, primary_h, b_job).clicked() {
                self.submit = Some(false);
            }
            if !summit && has_boss {
                ui.add_space(sp_sm + 2.0);
                let boss_job = plain_job("Boss Battle", font_bold(btn_font), DANGER);
                if shop_btn(ui, BtnStyle::Danger, ready, w, primary_h, boss_job)
                    .on_hover_text("One fight ends the run. Win to claim this floor.")
                    .clicked()
                {
                    self.submit = Some(true);
                }
            }
        } else {
            let cancel_job = plain_job("Cancel", font_bold(btn_font), DANGER);
            if shop_btn(ui, BtnStyle::Danger, interactive, w, primary_h, cancel_job).clicked() {
                *selection = Selection::None;
                sfx.push(crate::audio::Cue::Click);
            }
        }

        ui.add_space(sp_lg);
        let crown_job = plain_job("Crown", font_bold(btn_font), GOLD_CROWN);
        if shop_btn(ui, BtnStyle::Crown, interactive, w, primary_h, crown_job).clicked() {
            *selection = Selection::Crown;
            sfx.push(crate::audio::Cue::Click);
        }
        if let Some(ref info) = online {
            let (uname, tg_linked, dev_mode, busy) =
                (info.username, info.tg_linked, info.dev_mode, info.busy);
            ui.add_space(sp_sm + 1.0);
            let mut acct_job = LayoutJob::default();
            acct_job.append(
                uname,
                0.0,
                TextFormat::simple(font_bold(btn_font - 1.0), INK),
            );
            if tg_linked {
                acct_job.append(
                    " [TG]",
                    0.0,
                    TextFormat::simple(font_bold(btn_font - 2.0), Color32::from_rgb(0x79, 0xD2, 0xFF)),
                );
            }
            let acct_tip = if tg_linked {
                "Account & Telegram sync"
            } else {
                "Account · Link Telegram to sync across devices"
            };
            if shop_btn(ui, BtnStyle::Flat, !busy, w, flat_h, acct_job)
                .on_hover_text(acct_tip)
                .clicked()
            {
                self.open_account = true;
            }
            if dev_mode {
                ui.add_space(sp_sm);
                let sb_job = plain_job(
                    "Sandbox",
                    font_type(btn_font - 0.5),
                    Color32::from_rgb(0xAA, 0xAA, 0xAA),
                );
                if shop_btn(ui, BtnStyle::Flat, interactive, w, flat_h, sb_job).clicked() {
                    self.exit = true;
                }
            }
        } else {
            ui.add_space(sp_sm + 1.0);
            let sb_job = plain_job(
                "Sandbox",
                font_type(btn_font - 0.5),
                Color32::from_rgb(0xAA, 0xAA, 0xAA),
            );
            if shop_btn(ui, BtnStyle::Flat, interactive, w, flat_h, sb_job).clicked() {
                self.exit = true;
            }
            ui.add_space(sp_sm);
            let tower_lbl = if seeded_tower {
                "Empty Tower"
            } else {
                "Seeded Tower"
            };
            let tower_tip = if seeded_tower {
                "Switch to an empty 3-Ghost tower and start a fresh run."
            } else {
                "Load the seeded Floor 20 bot tower and start a fresh run."
            };
            let tower_job = plain_job(
                tower_lbl,
                font_type(btn_font - 1.0),
                Color32::from_rgb(0x99, 0x99, 0x99),
            );
            if shop_btn(ui, BtnStyle::Flat, interactive, w, flat_h - 2.0, tower_job)
                .on_hover_text(tower_tip)
                .clicked()
            {
                self.toggle_tower = true;
            }
        }
        ui.add_space(sp_sm);
        let half_w = ((w - 5.0) * 0.5).max(48.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 0.0);
            let snd_lbl = if muted { "Muted" } else { "Sound" };
            let snd_col = if muted { MUTED } else { Color32::from_rgb(0xBB, 0xBB, 0xBB) };
            let snd_job = plain_job(snd_lbl, font_type(btn_font - 1.5), snd_col);
            if shop_btn(ui, BtnStyle::Flat, interactive, half_w, flat_h - 3.0, snd_job)
                .on_hover_text("Toggle all audio")
                .clicked()
            {
                self.toggle_sound = true;
            }
            let mus_off = muted || music_muted;
            let mus_lbl = if mus_off { "Music off" } else { "Music" };
            let mus_col = if mus_off { MUTED } else { Color32::from_rgb(0xBB, 0xBB, 0xBB) };
            let mus_job = plain_job(mus_lbl, font_type(btn_font - 1.5), mus_col);
            if shop_btn(
                ui,
                BtnStyle::Flat,
                interactive && !muted,
                half_w,
                flat_h - 3.0,
                mus_job,
            )
            .on_hover_text("Toggle background music")
            .clicked()
            {
                self.toggle_music = true;
            }
        });

        if !over && floor < height && has_boss && !choosing {
            ui.label(RichText::new("Boss Battle ends your run, win or lose.")
                .font(font_type(11.)).color(DANGER));
        }

        // Fine footer metadata
        ui.add_space(if rc { 8.0 } else { 14.0 });
        let fine_sz = if layout.wide_desktop { 12.5 } else { 11.0 };
        if let Some(ref info) = online {
            let (busy, last_bid, last_opp) =
                (info.busy, info.last_battle_id, info.last_opponent);
            let mode_lbl = if busy { "Syncing..." } else { "Online Tower" };
            ui.label(RichText::new(mode_lbl).font(font_type(fine_sz)).color(if busy { GOLD } else { FINE }));
            if let Some((kind, outcome, f)) = last {
                let opp = last_opp.map(|o| format!(" vs {o}")).unwrap_or_default();
                let summary = match kind {
                    Fight::Climb => format!("F{f}{opp} · {outcome:?}"),
                    _ => format!("F{f} {kind:?}{opp} · {outcome:?}"),
                };
                ui.label(RichText::new(summary).font(font_type(fine_sz)).color(FINE));
                if let Some(bid) = last_bid {
                    ui.add_space(4.0);
                    let rep_job = plain_job("Copy last replay", font_type(fine_sz), SUB);
                    if shop_btn(ui, BtnStyle::Flat, true, w, 24.0, rep_job).clicked() {
                        self.copy_replay = Some(bid.to_owned());
                    }
                }
            }
        } else {
            ui.label(RichText::new("Normal").font(font_type(fine_sz)).color(FINE));
            if let Some((kind, outcome, f)) = last {
                let summary = match kind {
                    Fight::Climb => format!("Floor {f} · {outcome:?}"),
                    _ => format!("Floor {f} · {kind:?} · {outcome:?}"),
                };
                ui.label(RichText::new(summary).font(font_type(fine_sz)).color(FINE));
            }
        }
        if r.shop.team.len() > 5 {
            ui.add_space(3.0);
            ui.label(
                RichText::new("Only the first five fight.")
                    .font(font_type(fine_sz))
                    .color(GOLD),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn phone_top_bar(
        &mut self,
        ui: &mut Ui,
        layout: LayoutMetrics,
        selection: &mut Selection,
        r: &Run,
        height: u32,
        has_boss: bool,
        last: Option<(Fight, ResultKind, u32)>,
        interactive: bool,
        online: Option<(&str, bool, bool, bool)>,
        sfx: &mut Vec<crate::audio::Cue>,
    ) {
        let w = ui.available_width();
        let floor = r.shop.floor;
        let over = r.over();
        let lives_col = if r.lives >= 3 {
            GOOD
        } else if r.lives == 2 {
            GOLD
        } else {
            DANGER
        };

        // Row 1: Compact horizontal stats strip
        let mut items: Vec<LayoutJob> = Vec::with_capacity(5);
        let mk = |lbl: &str, val: &str, col: Color32, val_sz: f32| {
            let mut j = LayoutJob::default();
            j.append(lbl, 0.0, TextFormat::simple(font_type(11.0), Color32::from_rgb(0xAA, 0xAA, 0xAA)));
            j.append(val, 0.0, TextFormat::simple(font_bold(val_sz), col));
            j
        };
        items.push(mk("Gold ", &format!("{} G", r.shop.gold), GOLD, 15.0));
        items.push(mk("Lives ", &format!("{}/4", r.lives), lives_col, 12.0));
        items.push(mk(
            "Floor ",
            &format!("{floor}/{height}"),
            Color32::from_rgb(0xE3, 0xE3, 0xE3),
            12.0,
        ));
        if !layout.narrow_phone {
            items.push(mk(
                "Streak ",
                &r.streak.to_string(),
                Color32::from_rgb(0xE3, 0xE3, 0xE3),
                12.0,
            ));
        }
        if r.recoveries > 0 {
            items.push(mk("Rec ", &format!("+{}", r.recoveries), GOOD, 12.0));
        }
        let item_count = items.len();
        let col_w = w / item_count as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for (idx, job) in items.into_iter().enumerate() {
                let align = if idx == 0 {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else if idx + 1 == item_count {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight)
                };
                ui.allocate_ui_with_layout(vec2(col_w, 22.0), align, |ui| {
                    ui.label(job);
                });
            }
        });
        ui.add_space(4.0);
        rail_divider(ui, w);
        ui.add_space(6.0);

        if over {
            let won = last.is_some_and(|(_, o, _)| o == ResultKind::Win);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if won { "Victory" } else { "Game over" })
                        .font(font_bold(14.0))
                        .color(if won { GOOD } else { DANGER }),
                );
                if won && let Some((kind, _, _)) = last {
                    ui.label(
                        RichText::new(format!(
                            "· Defending floor {}",
                            if kind == Fight::Champion {
                                floor + 1
                            } else {
                                floor
                            }
                        ))
                        .font(font_type(11.5))
                        .color(SUB),
                    );
                }
            });
            ui.add_space(5.0);
        }

        // Row 2: Compact action buttons
        let gap = 5.0;
        let btn_font = if layout.narrow_phone { 10.5 } else { 11.5 };
        let btn_h = 32.0;
        let summit = floor == height;
        let choosing = matches!(
            *selection,
            Selection::StackOffer(_) | Selection::StackTeam(_) | Selection::Fuse(_)
        );
        let show_boss = !over && !choosing && !summit && has_boss;
        let count = if show_boss { 4 } else { 3 };
        let sb_w = if layout.narrow_phone { 62.0 } else { 70.0 };
        let main_count = count - 1;
        let each_w = ((w - sb_w - gap * (count - 1) as f32) / main_count as f32).max(66.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, 0.0);
            if over {
                let job = plain_job("New Run", font_bold(btn_font), GOLD);
                if shop_btn(ui, BtnStyle::Fuse, interactive, each_w, btn_h, job).clicked() {
                    self.restart = true;
                }
            } else if !choosing {
                let ready = interactive && !r.shop.team.is_empty();
                let lbl = if summit { "Final Battle" } else { "Start Battle" };
                let b_job = plain_job(lbl, font_bold(btn_font), INK);
                if shop_btn(ui, BtnStyle::Default, ready, each_w, btn_h, b_job).clicked() {
                    self.submit = Some(false);
                }
                if show_boss {
                    let boss_job = plain_job("Boss Battle", font_bold(btn_font), DANGER);
                    if shop_btn(ui, BtnStyle::Danger, ready, each_w, btn_h, boss_job).clicked() {
                        self.submit = Some(true);
                    }
                }
            } else {
                let cancel_job = plain_job("Cancel", font_bold(btn_font), DANGER);
                if shop_btn(ui, BtnStyle::Danger, interactive, each_w, btn_h, cancel_job).clicked()
                {
                    *selection = Selection::None;
                    sfx.push(crate::audio::Cue::Click);
                }
            }
            let crown_job = plain_job("Crown", font_bold(btn_font), GOLD_CROWN);
            if shop_btn(ui, BtnStyle::Crown, interactive, each_w, btn_h, crown_job).clicked() {
                *selection = Selection::Crown;
                sfx.push(crate::audio::Cue::Click);
            }
            if let Some((uname, tg_linked, _dev_mode, busy)) = online {
                let lbl = if uname.chars().count() <= 6 {
                    if tg_linked {
                        format!("{uname}*")
                    } else {
                        uname.to_owned()
                    }
                } else if tg_linked {
                    "Acct*".to_owned()
                } else {
                    "Account".to_owned()
                };
                let acct_job = plain_job(&lbl, font_type(btn_font), INK);
                if shop_btn(ui, BtnStyle::Flat, !busy, sb_w, btn_h, acct_job).clicked() {
                    self.open_account = true;
                }
            } else {
                let sb_job = plain_job(
                    "Sandbox",
                    font_type(btn_font),
                    Color32::from_rgb(0xAA, 0xAA, 0xAA),
                );
                if shop_btn(ui, BtnStyle::Flat, interactive, sb_w, btn_h, sb_job).clicked() {
                    self.exit = true;
                }
            }
        });
        if show_boss {
            ui.label(RichText::new("Boss Battle ends your run, win or lose.")
                .font(font_type(11.)).color(DANGER));
        }
    }
}

fn stat_row(
    ui: &mut Ui,
    w: f32,
    label: &str,
    value: &str,
    lbl_sz: f32,
    val_sz: f32,
    val_col: Color32,
) {
    ui.horizontal(|ui| {
        ui.set_width(w);
        ui.label(
            RichText::new(label)
                .font(font_type(lbl_sz))
                .color(Color32::from_rgb(0xAA, 0xAA, 0xAA)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).font(font_bold(val_sz)).color(val_col));
        });
    });
}

fn rail_divider(ui: &mut Ui, w: f32) {
    let y = ui.cursor().min.y;
    let x = ui.min_rect().left();
    ui.painter()
        .line_segment([pos2(x, y), pos2(x + w, y)], Stroke::new(1.0, LINE_OUTER));
}

enum EndAction {
    Replay,
    Finish,
    Share,
}

enum ReplayEndAction {
    Replay,
    Share,
    Exit,
}

fn replay_end_panel(
    ctx: &egui::Context,
    replay: &OnlineBattle,
    result: ResultKind,
    verdict: &str,
    has_run: bool,
) -> Option<ReplayEndAction> {
    let (heading, color) = match result {
        ResultKind::Win => (format!("{} won", replay.left_name), MINT),
        ResultKind::Loss => (format!("{} won", replay.right_name), Color32::LIGHT_RED),
        ResultKind::Draw => ("Draw".into(), GOLD),
        ResultKind::Stalled => ("Battle stopped".into(), GOLD),
    };
    let kind_lbl = match replay.fight_kind {
        Fight::Climb => "Climb",
        Fight::Boss => "Boss Battle",
        Fight::Champion => "Final Battle",
    };
    let mut action = None;
    egui::Modal::new("online_replay_end".into())
        .backdrop_color(Color32::from_black_alpha(180))
        .frame(egui::Frame::popup(&ctx.style()).inner_margin(16.))
        .show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 48.).min(330.));
            ui.vertical_centered(|ui| {
                ui.label(format!(
                    "Replay · Floor {} · {kind_lbl}",
                    replay.floor
                ));
                ui.label(format!("{} vs {}", replay.left_name, replay.right_name));
                ui.heading(RichText::new(heading).color(color).strong());
                ui.label(
                    verdict
                        .replace("Left", &replay.left_name)
                        .replace("Right", &replay.right_name),
                );
            });
            ui.add_space(13.);
            ui.columns(2, |cols| {
                let size = vec2(cols[0].available_width(), 40.);
                if cols[0].add_sized(size, egui::Button::new("Replay")).clicked() {
                    action = Some(ReplayEndAction::Replay);
                }
                if cols[1].add_sized(size, egui::Button::new("Copy link")).clicked() {
                    action = Some(ReplayEndAction::Share);
                }
            });
            ui.add_space(8.);
            let exit_lbl = if has_run { "Back to Run" } else { "Play Arena" };
            let exit_btn = egui::Button::new(RichText::new(exit_lbl).strong().color(Color32::BLACK))
                .fill(GOLD);
            if ui
                .add_sized(vec2(ui.available_width(), 40.), exit_btn)
                .clicked()
            {
                action = Some(ReplayEndAction::Exit);
            }
        });
    if action.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        action = Some(ReplayEndAction::Exit);
    }
    action
}

// aaa319acf:src/plugins/battle.rs shows Replay and Finish in a centered
// popup after playback ends. Keep the exit independent of the playback bar.
#[allow(clippy::too_many_arguments)]
fn end_panel(
    ctx: &egui::Context,
    run: &Run,
    kind: Fight,
    result: ResultKind,
    verdict: &str,
    battle_id: Option<&str>,
    opponent_name: Option<&str>,
    busy: bool,
) -> Option<EndAction> {
    let floor = run.shop.floor;
    let (heading, color) = match result {
        ResultKind::Win => ("Victory", MINT),
        ResultKind::Loss => ("Defeat", Color32::LIGHT_RED),
        ResultKind::Draw => ("Draw", GOLD),
        ResultKind::Stalled => ("Battle stopped", GOLD),
    };
    let mut action = None;
    let right_label = opponent_name.unwrap_or("Opponent");
    egui::Modal::new("run_battle_end".into())
        .backdrop_color(Color32::from_black_alpha(180))
        .frame(egui::Frame::popup(&ctx.style()).inner_margin(16.))
        .show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 48.).min(310.));
            ui.vertical_centered(|ui| {
                if let Some(opp) = opponent_name {
                    ui.label(format!("Floor {floor} · {kind:?} vs {opp}"));
                } else {
                    ui.label(format!("Floor {floor} · {kind:?}"));
                }
                ui.heading(RichText::new(heading).color(color).strong());
                ui.label(verdict.replace("Left", "Your team").replace("Right", right_label));
                let next = match (kind, result) {
                    (Fight::Climb, ResultKind::Win) => format!("Next shop · Floor {}", floor + 1),
                    (Fight::Climb, _) if run.lives == 1 => "Last life lost · Run over".to_owned(),
                    (Fight::Climb, _) => format!("Lose 1 life · Next shop on floor {}", floor + 1),
                    (Fight::Champion, ResultKind::Win) => format!("Your team defends floor {}", floor + 1),
                    (Fight::Boss, ResultKind::Win) => format!("Your team defends floor {floor}"),
                    _ => "Run over".to_owned(),
                };
                ui.label(next);
            });
            ui.add_space(13.);
            ui.columns(2, |cols| {
                let size = vec2(cols[0].available_width(), 44.);
                let replay = cols[0].add_sized(size, egui::Button::new("Replay"));
                if track_control("Replay", replay).clicked() {
                    action = Some(EndAction::Replay);
                }
                let finish_lbl = if busy { "Saving..." } else { "Finish" };
                let finish = egui::Button::new(
                    RichText::new(finish_lbl).strong().color(Color32::BLACK),
                )
                .fill(MINT);
                let finish_resp = cols[1]
                    .add_enabled_ui(!busy, |ui| ui.add_sized(size, finish))
                    .inner;
                if track_control("Finish", finish_resp).clicked() {
                    action = Some(EndAction::Finish);
                }
            });
            if battle_id.is_some() {
                ui.add_space(8.);
                if ui
                    .add_sized(vec2(ui.available_width(), 34.), egui::Button::new("Share replay link"))
                    .clicked()
                {
                    action = Some(EndAction::Share);
                }
            }
        });
    if action.is_none()
        && !busy
        && ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape))
    {
        action = Some(EndAction::Finish);
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena::tier_one::hero;
    use egui::{Event, Modifiers, PointerButton, Shape};

    fn collect_texts(out: &egui::FullOutput) -> Vec<(String, Pos2)> {
        out.shapes
            .iter()
            .filter_map(|s| {
                if let Shape::Text(t) = &s.shape {
                    Some((
                        t.galley.text().to_owned(),
                        t.visual_bounding_rect().center(),
                    ))
                } else {
                    None
                }
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn run_frame(
        ctx: &egui::Context,
        session: &mut Session,
        lab: &mut Lab,
        duel: &mut Duel,
        lineup: &mut Lineup,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
        size: egui::Vec2,
        events: Vec<Event>,
    ) -> Vec<(String, Pos2)> {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        lab.gallery_state.visible_tiles.clear();
        duel.advance(1000., tuning, lineup.0);
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                session.ui(ctx, lab, duel, lineup, tuning, audio);
            },
        );
        collect_texts(&out)
    }

    #[allow(clippy::too_many_arguments)]
    fn click_label(
        ctx: &egui::Context,
        session: &mut Session,
        lab: &mut Lab,
        duel: &mut Duel,
        lineup: &mut Lineup,
        tuning: &mut StrikeTuning,
        audio: &mut AudioEngine,
        size: egui::Vec2,
        label: &str,
    ) -> Vec<(String, Pos2)> {
        run_frame(ctx, session, lab, duel, lineup, tuning, audio, size, vec![]);
        let visible = run_frame(ctx, session, lab, duel, lineup, tuning, audio, size, vec![]);
        let pos = visible
            .iter()
            .rfind(|(t, p)| {
                (t == label || (label == "Buy" && t.starts_with("Buy ")))
                    && p.x > 0.0
                    && p.x < size.x
                    && p.y > 0.0
                    && p.y < size.y
            })
            .unwrap_or_else(|| panic!("missing visible {label:?} in {visible:?}"))
            .1;
        for pressed in [true, false] {
            run_frame(
                ctx,
                session,
                lab,
                duel,
                lineup,
                tuning,
                audio,
                size,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        run_frame(ctx, session, lab, duel, lineup, tuning, audio, size, vec![]);
        run_frame(ctx, session, lab, duel, lineup, tuning, audio, size, vec![])
    }

    #[test]
    fn fused_names_and_tier_display_follow_2024_and_approved_rules() {
        let mut a = hero("Fighter").to_fused();
        let mut b = hero("Prepper").to_fused();
        a.add_xp(1);
        b.add_xp(1);
        let fp = FusedUnit::fuse_checked(&a, &b, FusionChoice::from_i8(-1, 1, 0).unwrap()).unwrap();
        assert_eq!(fused_name_plain(&fp), "Figppe");
        assert_eq!(fused_tier(&fp), Some(1));

        let mut s = hero("Spore").to_fused();
        s.add_xp(1);
        let fs = FusedUnit::fuse_checked(&a, &s, FusionChoice::from_i8(-1, 1, 0).unwrap()).unwrap();
        assert_eq!(fused_name_plain(&fs), "Figore");
        assert_eq!(fused_tier(&fs), Some(2));

        let mut c = hero("Folla").to_fused();
        c.add_xp(1);
        let fc = FusedUnit::fuse_checked(&a, &c, FusionChoice::from_i8(-1, 1, 0).unwrap()).unwrap();
        assert_eq!(fused_tier(&fc), Some(5));
        assert_eq!(tier_roman(1), "I");
        assert_eq!(tier_roman(5), "V");
        assert_eq!(tier_color32(2), Color32::from_rgb(0x64, 0xDD, 0x17));
        assert_eq!(base_tier_and_house("Fighter").1, "Warriors");
    }

    #[test]
    fn all_scenarios_and_touch_reorder_work_across_viewports() {
        let ctx = egui::Context::default();
        let mut session = Session::default();
        let mut lab = Lab::default();
        let mut audio = AudioEngine::default();
        let mut duel = Duel::default();
        let mut lineup = Lineup::default();
        let mut tuning = StrikeTuning {
            muted: true,
            ..Default::default()
        };
        session.enter(&mut duel, &mut lineup, &mut tuning);

        for scenario in [
            "opening",
            "mid_run",
            "six_offers",
            "overflow",
            "mixed_fusion",
            "long_repeated",
            "inspect_fused",
            "crown",
        ] {
            session.load_test_scenario(scenario);
            let dbg = session.debug_state();
            assert_eq!(dbg["in_shop"], true);
            for size in [vec2(1280.0, 820.0), vec2(390.0, 844.0), vec2(360.0, 780.0)] {
                let texts = run_frame(
                    &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                    size, vec![],
                );
                assert!(!texts.is_empty(), "scenario {scenario} empty at {size:?}");
            }
        }

        // Touch reorder inside Inspect modal (Slot 0 -> Slot 1 via "← Back", then back to Slot 0 via "Front →")
        session.load_test_scenario("inspect_fused");
        let phone = vec2(390.0, 844.0);
        let first_before = fused_name_plain(&session.run.as_ref().unwrap().shop.team[0]);
        let after_back = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, phone,
            "← Back",
        );
        assert_eq!(
            fused_name_plain(&session.run.as_ref().unwrap().shop.team[1]),
            first_before,
            "selection={:?}, after_back_len={}",
            session.selection,
            after_back.len()
        );
        assert_eq!(session.selection, Selection::Inspect(InspectTarget::Team(1)));
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, phone,
            "Front →",
        );
        assert_eq!(
            fused_name_plain(&session.run.as_ref().unwrap().shop.team[0]),
            first_before
        );
        assert_eq!(session.selection, Selection::Inspect(InspectTarget::Team(0)));
    }

    #[test]
    fn hover_peek_drag_reorder_and_freeze_through_reroll_work() {
        let ctx = egui::Context::default();
        let mut session = Session::default();
        let mut lab = Lab::default();
        let mut audio = AudioEngine::default();
        let mut duel = Duel::default();
        let mut lineup = Lineup::default();
        let mut tuning = StrikeTuning {
            muted: true,
            ..Default::default()
        };
        session.enter(&mut duel, &mut lineup, &mut tuning);
        session.load_test_scenario("mid_run");
        let desktop = vec2(1280.0, 820.0);

        let run_at = |session: &mut Session,
                      lab: &mut Lab,
                      duel: &mut Duel,
                      lineup: &mut Lineup,
                      tuning: &mut StrikeTuning,
                      audio: &mut AudioEngine,
                      time: f64,
                      events: Vec<Event>| {
            let screen = Rect::from_min_size(Pos2::ZERO, desktop);
            lab.gallery_state.visible_tiles.clear();
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    session.ui(ctx, lab, duel, lineup, tuning, audio);
                },
            );
            collect_texts(&out)
        };

        // Prime fonts and layout
        run_at(&mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 0.1, vec![]);
        let frame = run_at(&mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 0.2, vec![]);

        // Hover over Offer 0 ("Spore" at top-right of shop offers)
        let spore_pos = frame
            .iter()
            .find(|(t, p)| t == "Spore" && p.y < 200.0)
            .expect("Spore offer title")
            .1;
        let before_delay = run_at(
            &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 1.0,
            vec![Event::PointerMoved(spore_pos)],
        );
        assert!(
            !before_delay.iter().any(|(t, _)| t.contains("Treant with Thorns")),
            "peek should wait 380ms before appearing"
        );
        let _ = run_at(
            &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 1.5,
            vec![Event::PointerMoved(spore_pos)],
        );
        let after_delay = run_at(
            &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 1.55,
            vec![Event::PointerMoved(spore_pos)],
        );
        assert!(
            after_delay.iter().any(|(t, _)| t.contains("Treant with Thorns")),
            "hover peek missing! hover={:?} spore_pos={spore_pos:?} after_delay_tail={:?}",
            session.hover.map(|h| (h.target, h.since)),
            &after_delay[after_delay.len().saturating_sub(15)..]
        );
        assert!(
            lab.gallery_state.visible_tiles.iter().any(|t| t.occlude.is_some()),
            "hover peek should occlude background GPU portraits behind it"
        );

        // Move pointer away and verify drag-to-reorder from Team slot 0 (Fighter) to slot 2 (Cursed)
        let team_frame = run_at(
            &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 2.0,
            vec![Event::PointerMoved(pos2(5.0, 5.0))],
        );
        let fighter_y = team_frame
            .iter()
            .find(|(t, p)| t == "Fighter" && p.y > 500.0)
            .expect("Fighter team name")
            .1;
        let cursed_y = team_frame
            .iter()
            .find(|(t, p)| t == "Cursed" && p.y > 500.0)
            .expect("Cursed team name")
            .1;
        let from_slot = pos2(fighter_y.x, fighter_y.y - 75.0);
        let to_slot = pos2(cursed_y.x, cursed_y.y - 75.0);

        run_at(
            &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 2.1,
            vec![
                Event::PointerMoved(from_slot),
                Event::PointerButton {
                    pos: from_slot,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        run_at(
            &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 2.2,
            vec![Event::PointerMoved(to_slot)],
        );
        run_at(
            &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, 2.3,
            vec![
                Event::PointerMoved(to_slot),
                Event::PointerButton {
                    pos: to_slot,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let names: Vec<String> = session
            .run
            .as_ref()
            .unwrap()
            .shop
            .team
            .iter()
            .map(fused_name_plain)
            .collect();
        assert_eq!(names, vec!["Prepper", "Cursed", "Fighter", "Spore"]);

        // Freeze through reroll: Pleader (offer 2) is frozen in mid_run; clicking Reroll keeps Pleader frozen.
        let frozen_before = session.run.as_ref().unwrap().shop.offers[2]
            .as_ref()
            .unwrap()
            .hero
            .name
            .clone();
        assert!(session.run.as_ref().unwrap().shop.offers[2].as_ref().unwrap().frozen);
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Reroll (2 free)",
        );
        let shop = &session.run.as_ref().unwrap().shop;
        assert_eq!(shop.free, 1);
        assert!(shop.offers[2].as_ref().unwrap().frozen);
        assert_eq!(shop.offers[2].as_ref().unwrap().hero.name, frozen_before);
    }

    #[test]
    fn single_offer_stack_shortcut_and_multi_recipient_choice() {
        let ctx = egui::Context::default();
        let mut session = Session::default();
        let mut lab = Lab::default();
        let mut audio = AudioEngine::default();
        let mut duel = Duel::default();
        let mut lineup = Lineup::default();
        let mut tuning = StrikeTuning {
            muted: true,
            ..Default::default()
        };
        session.enter(&mut duel, &mut lineup, &mut tuning);
        let size = vec2(1180.0, 760.0);

        // Single Fighter on team + Fighter in offer -> Stack 2g stacks immediately without selection
        {
            let shop = &mut session.run.as_mut().unwrap().shop;
            shop.gold = 5;
            shop.team = vec![hero("Fighter").to_fused()];
            shop.offers = vec![
                Some(arena::shop::Offer {
                    hero: hero("Fighter"),
                    frozen: false,
                }),
                Some(arena::shop::Offer {
                    hero: hero("Cursed"),
                    frozen: false,
                }),
                Some(arena::shop::Offer {
                    hero: hero("Syren"),
                    frozen: false,
                }),
            ];
        }
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, size,
            "Stack 2g",
        );
        let shop = &session.run.as_ref().unwrap().shop;
        assert_eq!(session.selection, Selection::None);
        assert_eq!(shop.team[0].lvl, 2);
        assert_eq!(shop.gold, 3);

        // Two Fighters on team + Fighter in offer -> Stack 2g enters StackOffer selection
        {
            let shop = &mut session.run.as_mut().unwrap().shop;
            shop.gold = 5;
            shop.team = vec![hero("Fighter").to_fused(), hero("Fighter").to_fused()];
            shop.offers[0] = Some(arena::shop::Offer {
                hero: hero("Fighter"),
                frozen: false,
            });
        }
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, size,
            "Stack 2g",
        );
        assert_eq!(session.selection, Selection::StackOffer(0));
    }

    #[test]
    fn boss_battle_hidden_on_ghosts_and_shown_on_real_floors() {
        let ctx = egui::Context::default();
        let mut session = Session::default();
        let mut lab = Lab::default();
        let mut audio = AudioEngine::default();
        let mut duel = Duel::default();
        let mut lineup = Lineup::default();
        let mut tuning = StrikeTuning {
            muted: true,
            ..Default::default()
        };
        session.enter(&mut duel, &mut lineup, &mut tuning);
        assert!(session.tower.height() >= 20);
        session
            .run
            .as_mut()
            .unwrap()
            .shop
            .team
            .push(hero("Fighter").to_fused());

        for size in [vec2(1180.0, 760.0), vec2(390.0, 844.0)] {
            for floor in 1..=3 {
                session.run.as_mut().unwrap().shop.floor = floor;
                let labels = run_frame(
                    &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                    size, vec![],
                );
                assert!(
                    !labels.iter().any(|(t, _)| t == "Boss Battle"),
                    "Boss Battle must not appear on ghost floor {floor} at {size:?}"
                );
            }
            session.run.as_mut().unwrap().shop.floor = 4;
            let labels = run_frame(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                size, vec![],
            );
            assert!(
                labels.iter().any(|(t, _)| t == "Boss Battle"),
                "Boss Battle must appear on real Floor 4 at {size:?}"
            );
        }
    }

    #[test]
    fn run_walk() {
        walk(false);
    }

    #[test]
    fn fusion_walk() {
        walk(true);
    }

    #[test]
    fn finish_keys_only_settle_completed_fights() {
        for (key, boss) in [(egui::Key::Enter, false), (egui::Key::Escape, true)] {
            let ctx = egui::Context::default();
            let mut session = Session::default();
            let mut lab = Lab::default();
            let mut audio = AudioEngine::default();
            let mut duel = Duel::default();
            let mut lineup = Lineup::default();
            let mut tuning = StrikeTuning::default();
            session.enter(&mut duel, &mut lineup, &mut tuning);
            let strong = vec![arena::duel::Unit::plain(0, 20, 20)];
            session.tower = Tower::from_floors(
                vec![strong.clone()],
                vec![
                    arena::run::Floor {
                        boss: None,
                        challengers: vec![],
                    },
                    arena::run::Floor {
                        boss: Some(strong.clone()),
                        challengers: vec![strong.clone()],
                    },
                    arena::run::Floor {
                        boss: Some(strong),
                        challengers: vec![],
                    },
                ],
            );
            let run = session.run.as_mut().unwrap();
            run.shop.floor = 2;
            run.shop.team.push(hero("Fighter").to_fused());
            (duel.teams, duel.seed) = run.submit(&mut session.tower, boss).unwrap();
            duel.replay_with_tuning(lineup.0, &tuning);

            for settled in [false, true] {
                if settled {
                    duel.advance(1000., &tuning, lineup.0);
                    assert_eq!(duel.result(), Some(ResultKind::Loss));
                }
                let input = egui::RawInput {
                    events: [true, false]
                        .map(|pressed| Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                        })
                        .into(),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    session.ui(
                        ctx,
                        &mut lab,
                        &mut duel,
                        &mut lineup,
                        &mut tuning,
                        &mut audio,
                    );
                });
                assert_eq!(session.in_shop(), settled);
            }
            let run = session.run.as_ref().unwrap();
            assert_eq!(run.over(), boss);
            assert_eq!(run.shop.floor, if boss { 2 } else { 3 });
            if !boss {
                assert_eq!(run.lives, 3);
            }
        }
    }

    fn walk(fusion: bool) {
        let ctx = egui::Context::default();
        let mut session = Session::default();
        let mut lab = Lab::default();
        let mut audio = AudioEngine::default();
        let mut duel = Duel::default();
        let mut lineup = Lineup::default();
        let mut tuning = StrikeTuning {
            muted: true,
            ..Default::default()
        };
        session.enter(&mut duel, &mut lineup, &mut tuning);
        let desktop = vec2(1180.0, 760.0);
        let phone = vec2(390.0, 844.0);

        if fusion {
            let shop = &mut session.run.as_mut().unwrap().shop;
            for name in ["Syren", "Cursed"] {
                let mut u = hero(name).to_fused();
                u.add_xp(1);
                shop.team.push(u);
            }
            click_label(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                desktop, "Fuse",
            );
            click_label(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                desktop, "Choose",
            );
            click_label(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                phone, "Swap",
            );
            click_label(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                phone, "Target",
            );
            click_label(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                phone, "Cancel",
            );
            click_label(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                phone, "Fuse",
            );
            let draft = click_label(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                phone, "Choose",
            );
            assert!(draft.iter().any(|(t, _)| t.contains('→')));
            let accepted = click_label(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                phone, "Accept",
            );
            assert!(
                accepted.iter().any(|(t, _)| t == "Sysed" || t == "Curren"),
                "sel={:?} team={:?} accepted={accepted:?}",
                session.selection,
                session.run.as_ref().unwrap().shop.team.iter().map(fused_name_plain).collect::<Vec<_>>()
            );
            // Phone shows 2 visible offers + 2 composed shader tiles for the fused unit (= 4).
            assert_eq!(lab.gallery_state.visible_tiles.len(), 2 + 2);
            run_frame(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                desktop, vec![],
            );
            // Desktop shows all 3 offers + 2 composed shader tiles for the fused unit (= 5).
            assert_eq!(lab.gallery_state.visible_tiles.len(), 3 + 2);
            let shop = &session.run.as_ref().unwrap().shop;
            assert_eq!(shop.team.len(), 1);
            assert_eq!(shop.gold, 5);
            return;
        }

        // Default session boots into the Floor 20 seeded bot tower; Boss Battle
        // is never offered on starter Ghost floors (1..=3).
        assert!(session.tower.height() >= 20);
        let seeded_opening = run_frame(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, vec![],
        );
        assert!(!seeded_opening.iter().any(|(t, _)| t == "Boss Battle"));
        assert!(seeded_opening.iter().any(|(t, _)| t == "Empty Tower"));

        // Switching to Empty Tower resets to the 3-Ghost starter tower.
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Empty Tower",
        );
        assert_eq!(session.tower.height(), 3);

        let opening = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Freeze",
        );
        let buy_centers: Vec<_> = opening
            .iter()
            .filter(|(t, _)| t.starts_with("Buy "))
            .map(|(_, pos)| pos.x)
            .collect();
        assert_eq!(buy_centers.len(), 3);
        assert!(opening.iter().any(|(t, _)| t == "Unfreeze"));
        assert!(!opening.iter().any(|(t, _)| t.contains("Ghost")));
        assert!(!opening.iter().any(|(t, _)| t == "Boss Battle"));
        assert!(opening.iter().any(|(t, _)| t == "Tier I"));
        assert!(opening.iter().any(|(t, _)| t == "Sandbox"));
        assert!(opening.iter().any(|(t, _)| t == "Seeded Tower"));

        // Crown reveals the 3 starter Ghosts on floor 3, and Back returns cleanly.
        let crown = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, phone,
            "Crown",
        );
        assert_eq!(crown.iter().filter(|(t, _)| t == "Ghost").count(), 3);
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, phone,
            "Back",
        );

        // Buy on phone, verify Family Slot + Front -> and gold drop from 5 G to 2 G.
        let bought = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, phone,
            "Buy",
        );
        assert!(bought.iter().any(|(t, _)| t.contains("2 G")));
        assert!(bought.iter().any(|(t, _)| t == "Family Slot"));

        // Start Battle -> Replay -> Finish -> Floor 2/3 & 7 G.
        let battle = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Start Battle",
        );
        let finish = battle
            .iter()
            .find(|(t, _)| t == "Finish")
            .expect("visible battle exit")
            .1;
        assert!((finish.y - 380.0).abs() < 120.0);
        let replayed = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Replay",
        );
        assert!(replayed.iter().any(|(t, _)| t == "Finish"));
        let shop = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio, phone,
            "Finish",
        );
        assert!(shop.iter().any(|(t, _)| t.contains("2/3")));
        assert!(shop.iter().any(|(t, _)| t.contains("7 G")));

        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Buy",
        );
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Start Battle",
        );
        let shop = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Finish",
        );
        assert!(shop.iter().any(|(t, _)| t.contains("3/3")));

        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Buy",
        );
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Final Battle",
        );
        let over = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Finish",
        );
        assert!(over.iter().any(|(t, _)| t == "New Run"));
        let next = click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "New Run",
        );
        let expected_floor = format!("1/{}", session.tower.height());
        assert!(next.iter().any(|(t, _)| t.contains(&expected_floor)));
        assert!(session.run.as_ref().unwrap().shop.team.is_empty());
        assert!(lab::compile_hero_form(GHOST, None).is_ok());
    }

    #[test]
    fn desktop_shop_fits_without_vertical_scroll_when_fuse_and_stack_appear() {
        let ctx = egui::Context::default();
        let mut session = Session::default();
        let mut lab = Lab::default();
        let mut audio = AudioEngine::default();
        let mut duel = Duel::default();
        let mut lineup = Lineup::default();
        let mut tuning = StrikeTuning {
            muted: true,
            ..Default::default()
        };
        session.enter(&mut duel, &mut lineup, &mut tuning);

        // Realistic worst-case desktop shop: Floor 4 (Boss Battle on rail),
        // 4-line Summon offer (Spore) + matching offer Stack, and Team with Sell + Fuse + Stack!
        {
            let run = session.run.as_mut().unwrap();
            run.shop.floor = 4;
            run.shop.gold = 9;
            run.recoveries = 1;
            let mut f1 = hero("Fighter").to_fused();
            f1.add_xp(1);
            let mut s1 = hero("Syren").to_fused();
            s1.add_xp(1);
            run.shop.team = vec![f1, s1, hero("Fighter").to_fused(), hero("Cursed").to_fused()];
            run.shop.offers = vec![
                Some(arena::shop::Offer {
                    hero: hero("Fighter"),
                    frozen: false,
                }),
                Some(arena::shop::Offer {
                    hero: hero("Spore"),
                    frozen: false,
                }),
                Some(arena::shop::Offer {
                    hero: hero("Prepper"),
                    frozen: false,
                }),
                Some(arena::shop::Offer {
                    hero: hero("Syren"),
                    frozen: false,
                }),
            ];
        }

        for size in [
            vec2(1280.0, 760.0),
            vec2(1280.0, 700.0),
            vec2(1180.0, 660.0),
            vec2(1024.0, 620.0),
            vec2(960.0, 600.0),
        ] {
            // Run two frames so egui layout stabilizes.
            let _ = run_frame(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                size, vec![],
            );
            let labels = run_frame(
                &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
                size, vec![],
            );
            assert!(
                labels.iter().any(|(t, _)| t == "Fuse"),
                "Fuse button should be visible at {size:?}"
            );
            assert!(
                session.last_shop_content_h <= size.y + 1.0,
                "Desktop shop overflowed vertically at {size:?}: content_h={} > viewport_h={}",
                session.last_shop_content_h,
                size.y
            );
        }
    }

    #[test]
    fn shop_actions_emit_audio_feedback() {
        let ctx = egui::Context::default();
        let mut session = Session::default();
        let mut lab = Lab::default();
        let mut audio = AudioEngine::default();
        audio.unlock();
        let mut duel = Duel::default();
        let mut lineup = Lineup::default();
        let mut tuning = StrikeTuning {
            muted: false,
            volume: 0.75,
            ..Default::default()
        };
        session.enter(&mut duel, &mut lineup, &mut tuning);
        let desktop = vec2(1280.0, 760.0);

        {
            let shop = &mut session.run.as_mut().unwrap().shop;
            shop.gold = 20;
            shop.offers = vec![
                Some(arena::shop::Offer {
                    hero: hero("Fighter"),
                    frozen: false,
                }),
                Some(arena::shop::Offer {
                    hero: hero("Fighter"),
                    frozen: false,
                }),
                Some(arena::shop::Offer {
                    hero: hero("Syren"),
                    frozen: false,
                }),
            ];
        }

        let before = audio.cues_played();
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Freeze",
        );
        assert!(audio.cues_played() > before, "Freeze must emit SFX");

        let before = audio.cues_played();
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Unfreeze",
        );
        assert!(audio.cues_played() > before, "Unfreeze must emit SFX");

        let before = audio.cues_played();
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Buy 3g",
        );
        assert!(audio.cues_played() > before, "Buy must emit SFX");

        let before = audio.cues_played();
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Stack 2g",
        );
        assert!(audio.cues_played() > before, "Stack/LevelUp must emit SFX");

        let before = audio.cues_played();
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Reroll (2 free)",
        );
        assert!(audio.cues_played() > before, "Reroll must emit SFX");

        let before = audio.cues_played();
        click_label(
            &ctx, &mut session, &mut lab, &mut duel, &mut lineup, &mut tuning, &mut audio,
            desktop, "Sell +1g",
        );
        assert!(audio.cues_played() > before, "Sell must emit SFX");
    }
}
