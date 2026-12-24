//! Playable Ability Chains shop, fusion preview, and battle causality interface
//! (`makscee/games#154`, `#159`, `#160`).
//!
//! Designed as a clean module on Slice 1's shared `arena_core::chains` interfaces so
//! Slice 5 (`#159`) can iterate on phone/desktop shop polish independently of legacy `run_ui.rs`.
#![allow(dead_code)]
use crate::{
    audio::AudioEngine,
    field::Lineup,
    lab::Lab,
    online::{
        self, ChainsOnlineCrown, ChainsOnlineLastFight, ChainsOnlineRunSnapshot,
        ChainsOnlineSyncPayload, ChainsOnlineTower, OnlinePlayer,
    },
    playback::{Duel, StrikeTuning},
    run_ui::{clear_controls, font_bold, font_merri, font_type, track_control},
};
use arena::{
    chains::{
        fusion::{BodyChoice, ChainFusionChoice, ChainOrder, ChainUnit},
        shop::ChainShopAction,
        tower::{ChainBattleRecord, ChainFight, FLOOR_BOSS_MIN},
    },
};
use bevy::prelude::Resource;
use bevy_egui::egui::{self, Color32, CornerRadius, Id, Order, RichText, ScrollArea, Stroke, vec2};

const BG_ARENA: Color32 = Color32::from_rgb(0x09, 0x09, 0x09);
const BG_PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x15);
const BG_CARD: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);
const BG_DIALOG: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
const LINE: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
const INK: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE2);
const SUB: Color32 = Color32::from_rgb(0xAA, 0xA6, 0xA4);
const GOLD: Color32 = Color32::from_rgb(0xFF, 0xB4, 0x2C);
const GOOD: Color32 = Color32::from_rgb(0x88, 0xD6, 0x4E);
const DANGER: Color32 = Color32::from_rgb(0xFF, 0x69, 0x78);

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

#[derive(Resource, Default)]
pub struct ChainsSession {
    active: bool,
    player: Option<OnlinePlayer>,
    tower: Option<ChainsTowerSummary>,
    snapshot: Option<ChainsRunSnapshot>,
    replay_battle: Option<ChainBattleRecord>,
    active_battle_id: Option<String>,
    fusion_pick_first: Option<usize>,
    fusion_modal: Option<FusionModalState>,
    battle_log_open: Option<bool>,
    crown_open: bool,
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

fn emit_copy_replay(battle_id: &str) {
    online::emit_copy_replay(battle_id);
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

fn tracked_btn(ui: &mut egui::Ui, label: &str, fill: Color32, text_color: Color32) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).font(font_bold(12.5)).color(text_color))
        .fill(fill)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(5))
        .min_size(vec2(64.0, 30.0));
    track_control(label, ui.add(btn))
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
        tuning.loop_replay = false;
        if payload.player.is_some() {
            self.player = payload.player;
        }
        if payload.tower.is_some() {
            self.tower = payload.tower;
        }
        if let Some(snap) = payload.run {
            let pending = snap.pending_battle.clone();
            self.snapshot = Some(snap);
            if let Some(battle) = pending {
                if self.active_battle_id.as_deref() != Some(battle.id.as_str()) {
                    self.active_battle_id = Some(battle.id.clone());
                    self.fusion_modal = None;
                    self.fusion_pick_first = None;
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
        self.fusion_pick_first = None;
        let teams = [battle.left_team.clone(), battle.right_team.clone()];
        let seed = battle.seed;
        self.replay_battle = Some(battle);
        lineup.0 = [teams[0].len(), teams[1].len()];
        audio.stop_all();
        if let Some(cue) = duel.play_chains_battle(&teams, seed, tuning) {
            audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
        }
    }

    pub fn debug_state(&self) -> serde_json::Value {
        let snap = self.snapshot.as_ref();
        let fusion_preview = self.fusion_modal.and_then(|fm| {
            let team = &snap?.run.shop.team;
            let left = team.get(fm.left)?;
            let right = team.get(fm.right)?;
            ChainUnit::preview_fusion(left, right, fm.keep_body).ok()
        });
        serde_json::json!({
            "active": self.active,
            "in_shop": self.in_shop(),
            "over": snap.map(|s| s.over),
            "player_name": self.player.as_ref().map(|p| p.username.clone()),
            "tower_height": self.tower.as_ref().map(|t| t.height).or_else(|| snap.map(|s| s.tower_height)),
            "crown_open": self.crown_open,
            "activity_count": self.tower.as_ref().map(|t| t.activity.len()).unwrap_or(0),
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

        // Active battle or standalone replay: keep WebGL2 battlefield visible and render Causality HUD + controls!
        if !self.hides_battlefield() {
            self.render_battle_hud(ctx, duel, lineup, tuning, audio);
            return false;
        }

        self.render_shop(ctx);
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
        let battle = self
            .replay_battle
            .as_ref()
            .or_else(|| self.snapshot.as_ref().and_then(|s| s.pending_battle.as_ref()));
        let meta = battle.map(|b| crate::chains_battle_hud::ChainsBattleHudMeta {
            floor: b.floor,
            left_name: &b.left_name,
            right_name: &b.right_name,
            is_replay,
            busy: self.busy,
        });
        match crate::chains_battle_hud::render(
            ctx,
            duel,
            lineup,
            tuning,
            audio,
            meta,
            &mut self.battle_log_open,
        ) {
            crate::chains_battle_hud::ChainsBattleHudAction::None => {}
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

    fn render_shop(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let Some(snap) = self.snapshot.clone() else {
            return;
        };
        let run = &snap.run;
        let shop = &run.shop;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_ARENA).inner_margin(12.0))
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    // Header bar
                    egui::Frame::NONE
                        .fill(BG_PANEL)
                        .stroke(Stroke::new(1.0, LINE))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new("Ability Chains")
                                        .font(font_merri(17.0))
                                        .color(GOLD),
                                );
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Floor {}  |  Gold {}g  |  Lives {}  |  Tower Floor {}",
                                        shop.floor, shop.gold, run.lives, snap.tower_height
                                    ))
                                    .font(font_bold(13.0))
                                    .color(INK),
                                );
                                if shop.is_walk_fixture {
                                    ui.label(
                                        RichText::new("[Walk Fixture]")
                                            .font(font_type(11.5))
                                            .color(GOOD),
                                    );
                                }
                                ui.add_space(12.0);
                                if tracked_btn(ui, "Crown", BG_CARD, GOLD).clicked() {
                                    self.crown_open = !self.crown_open;
                                }
                                if self.player.is_some()
                                    && tracked_btn(ui, "Account", BG_CARD, INK).clicked()
                                {
                                    emit_open_account();
                                }
                                if let Some(ref lf) = snap.last_fight {
                                    if tracked_btn(ui, "Replay Last Fight", BG_CARD, GOLD).clicked()
                                    {
                                        emit_open_replay(&lf.battle_id);
                                    }
                                    if tracked_btn(ui, "Copy Link", BG_CARD, SUB).clicked() {
                                        emit_copy_replay(&lf.battle_id);
                                    }
                                }
                                if !shop.team.is_empty() && !run.over() {
                                    let is_summit = shop.floor == snap.tower_height;
                                    let battle_lbl = if is_summit {
                                        "Final Battle"
                                    } else {
                                        "Start Battle"
                                    };
                                    if tracked_btn(
                                        ui,
                                        battle_lbl,
                                        Color32::from_rgb(0x28, 0x21, 0x13),
                                        GOLD,
                                    )
                                    .clicked()
                                        && !self.busy
                                    {
                                        self.busy = true;
                                        emit_battle(if is_summit {
                                            ChainFight::Champion
                                        } else {
                                            ChainFight::Climb
                                        });
                                    }
                                    if snap.has_boss
                                        && shop.floor >= FLOOR_BOSS_MIN
                                        && !is_summit
                                        && tracked_btn(
                                            ui,
                                            "Boss Battle",
                                            Color32::from_rgb(0x32, 0x1A, 0x1A),
                                            DANGER,
                                        )
                                        .clicked()
                                        && !self.busy
                                    {
                                        self.busy = true;
                                        emit_battle(ChainFight::Boss);
                                    }
                                }
                                if run.over() && tracked_btn(ui, "New Run", BG_CARD, GOLD).clicked() && !self.busy {
                                    self.busy = true;
                                    emit_new_run();
                                }
                            });
                            if shop.floor < FLOOR_BOSS_MIN {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(
                                        "Floors 1-2: Climb only against player teams · Boss Battle opens on Floor 3",
                                    )
                                    .font(font_type(11.0))
                                    .color(SUB),
                                );
                            }
                            if let Some(ref err) = self.error {
                                ui.add_space(4.0);
                                ui.label(RichText::new(err).font(font_type(12.0)).color(DANGER));
                            }
                        });

                    ui.add_space(12.0);

                    if run.over() {
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(0x21, 0x1A, 0x12))
                            .stroke(Stroke::new(1.5, GOLD))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    let summary = match snap.last_fight.as_ref() {
                                        Some(lf) => format!(
                                            "Run Complete · Floor {} ({:?} vs {})",
                                            lf.floor, lf.outcome, lf.opponent_name
                                        ),
                                        None => format!("Run Complete · Floor {}", shop.floor),
                                    };
                                    ui.label(RichText::new(summary).font(font_bold(14.0)).color(GOLD));
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(
                                            "Start a New Run above, check the Crown, or replay your last battle.",
                                        )
                                        .font(font_type(12.0))
                                        .color(SUB),
                                    );
                                });
                            });
                        ui.add_space(12.0);
                    }

                    // Offers section
                    if !run.over() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Shop Offers (uniform draws, no free rerolls)")
                                .font(font_bold(14.0))
                                .color(INK),
                        );
                        ui.add_space(12.0);
                        let reroll_lbl = format!("Reroll {}g", shop.reroll_price());
                        if tracked_btn(ui, &reroll_lbl, BG_PANEL, GOLD).clicked() && !self.busy {
                            self.busy = true;
                            emit_action(&ChainShopAction::Reroll);
                        }
                    });
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        for (offer_idx, slot) in shop.offers.iter().enumerate() {
                            egui::Frame::NONE
                                .fill(BG_CARD)
                                .stroke(Stroke::new(1.0, LINE))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                    ui.set_width(290.0);
                                    if let Some(offer) = slot {
                                        let h = &offer.hero;
                                        let ab_col = rgb32(h.ability.srgb());
                                        ui.label(
                                            RichText::new(format!(
                                                "{}  T{}  {}/{}",
                                                h.name, h.tier, h.power, h.health
                                            ))
                                            .font(font_bold(14.0))
                                            .color(INK),
                                        );
                                        ui.label(
                                            RichText::new(h.condition.label())
                                                .font(font_type(11.5))
                                                .color(SUB),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {}",
                                                h.ability.name(),
                                                h.strength
                                            ))
                                            .font(font_bold(12.5))
                                            .color(ab_col),
                                        );
                                        if let Some(ref up) = h.upgrade {
                                            ui.label(
                                                RichText::new(format!("Team Upgrade: {}", up.title))
                                                    .font(font_type(11.0))
                                                    .color(GOLD),
                                            );
                                        }
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            let buy_lbl = format!(
                                                "Buy {}g",
                                                shop.economy.buy_price(h.tier)
                                            );
                                            if shop.gold >= shop.economy.buy_price(h.tier)
                                                && tracked_btn(ui, &buy_lbl, BG_PANEL, INK).clicked()
                                                && !self.busy
                                            {
                                                self.busy = true;
                                                emit_action(&ChainShopAction::Buy {
                                                    offer: offer_idx,
                                                    stack: None,
                                                });
                                            }
                                            // Direct stack button if any team unit can accept this copy!
                                            if let Some(target_idx) = shop
                                                .team
                                                .iter()
                                                .position(|u| u.can_accept_single_stack(h))
                                            {
                                                let stack_cost = shop.economy.stack_price(h.tier);
                                                let stack_lbl = if shop.team[target_idx].is_fused() {
                                                    format!("+{} XP {}g", h.strength, stack_cost)
                                                } else {
                                                    format!("Stack {}g", stack_cost)
                                                };
                                                if shop.gold >= stack_cost
                                                    && tracked_btn(
                                                        ui,
                                                        &stack_lbl,
                                                        Color32::from_rgb(0x1E, 0x2D, 0x1E),
                                                        GOOD,
                                                    )
                                                    .clicked()
                                                    && !self.busy
                                                {
                                                    self.busy = true;
                                                    emit_action(&ChainShopAction::Buy {
                                                        offer: offer_idx,
                                                        stack: Some(target_idx),
                                                    });
                                                }
                                            }
                                            let freeze_lbl = if offer.frozen { "Unfreeze" } else { "Freeze" };
                                            if tracked_btn(ui, freeze_lbl, BG_PANEL, SUB).clicked()
                                                && !self.busy
                                            {
                                                self.busy = true;
                                                emit_action(&ChainShopAction::Freeze {
                                                    offer: offer_idx,
                                                });
                                            }
                                        });
                                    } else {
                                        ui.label(RichText::new("Sold").font(font_type(13.0)).color(SUB));
                                    }
                                    });
                                });
                        }
                    });
                    }

                    ui.add_space(16.0);

                    // Team section
                    ui.label(
                        RichText::new("Your Team (slot 0 is Front)")
                            .font(font_bold(14.0))
                            .color(INK),
                    );
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        for (idx, u) in shop.team.iter().enumerate() {
                            egui::Frame::NONE
                                .fill(BG_CARD)
                                .stroke(Stroke::new(
                                    if u.triple_ready { 2.0 } else { 1.0 },
                                    if u.triple_ready { GOLD } else { LINE },
                                ))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                    ui.set_width(310.0);
                                    let copies_tag = if u.is_fused() {
                                        "FUSED".to_owned()
                                    } else if u.triple_ready {
                                        "3/3 TRIPLE".to_owned()
                                    } else {
                                        format!("{}/3 copies", u.copies)
                                    };
                                    ui.label(
                                        RichText::new(format!(
                                            "#{} {}  {}/{}  [{}]",
                                            idx + 1,
                                            u.display_name(),
                                            u.power,
                                            u.health,
                                            copies_tag
                                        ))
                                        .font(font_bold(13.5))
                                        .color(if u.triple_ready { GOLD } else { INK }),
                                    );
                                    ui.label(
                                        RichText::new(format!("Condition: {}", u.condition.label()))
                                            .font(font_type(11.5))
                                            .color(SUB),
                                    );
                                    ui.label(
                                        RichText::new(format!("Chain: {}", u.chain_label()))
                                            .font(font_bold(12.5))
                                            .color(rgb32(u.chain[0].ability.srgb())),
                                    );
                                    for up in &u.upgrades {
                                        ui.label(
                                            RichText::new(format!("Fielded Upgrade: {}", up.title))
                                                .font(font_type(11.0))
                                                .color(GOLD),
                                        );
                                    }
                                    if !run.over() {
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        // Find any legal fusion partner on team
                                        let compatible: Vec<usize> = shop
                                            .team
                                            .iter()
                                            .enumerate()
                                            .filter(|&(j, other)| j != idx && ChainUnit::can_fuse(u, other))
                                            .map(|(j, _)| j)
                                            .collect();
                                        if !compatible.is_empty() && u.triple_ready {
                                            // Offer direct Fuse button for every compatible partner
                                            for partner_idx in compatible {
                                                let lbl = format!(
                                                    "Fuse with {}",
                                                    shop.team[partner_idx].display_name()
                                                );
                                                if tracked_btn(
                                                    ui,
                                                    &lbl,
                                                    Color32::from_rgb(0x28, 0x21, 0x13),
                                                    GOLD,
                                                )
                                                .clicked()
                                                {
                                                    self.fusion_modal = Some(FusionModalState {
                                                        left: idx,
                                                        right: partner_idx,
                                                        keep_body: BodyChoice::Left,
                                                        chain_order: ChainOrder::LeftThenRight,
                                                    });
                                                }
                                            }
                                        }
                                        if shop.team.len() > 1
                                            && tracked_btn(ui, "Sell +1g", BG_PANEL, DANGER).clicked()
                                            && !self.busy
                                        {
                                            self.busy = true;
                                            emit_action(&ChainShopAction::Sell { unit: idx });
                                        }
                                    });
                                    }
                                    });
                                });
                        }
                    });
                });
            });

        // Fusion Modal (independent body+condition retention AND side-by-side preview of BOTH orders)
        if let Some(mut modal) = self.fusion_modal {
            let mut close_modal = false;
            let mut commit_choice: Option<ChainFusionChoice> = None;

            if let (Some(left), Some(right)) = (shop.team.get(modal.left), shop.team.get(modal.right))
                && let Ok(preview) = ChainUnit::preview_fusion(left, right, modal.keep_body)
            {
                    let modal_w = (screen.width() - 32.0).min(760.0);
                    egui::Area::new(Id::new("chains_fusion_modal"))
                        .order(Order::Foreground)
                        .fixed_pos(egui::pos2((screen.width() - modal_w) * 0.5, 42.0))
                        .show(ctx, |ui| {
                            egui::Frame::NONE
                                .fill(BG_DIALOG)
                                .stroke(Stroke::new(1.5, GOLD))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(14.0)
                                .show(ui, |ui| {
                                    ui.set_width(modal_w - 28.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "Fuse {} + {}",
                                            left.display_name(),
                                            right.display_name()
                                        ))
                                        .font(font_merri(16.0))
                                        .color(GOLD),
                                    );
                                    ui.add_space(8.0);

                                    // 1. Body & Casting Condition retention choice (exact PWR/HP, independent of order)
                                    ui.label(
                                        RichText::new("1. Retain Casting Condition + Exact Body")
                                            .font(font_bold(13.0))
                                            .color(INK),
                                    );
                                    ui.horizontal_wrapped(|ui| {
                                        let left_body_lbl = format!(
                                            "Keep {} ({}/{} · {})",
                                            left.display_name(),
                                            left.power,
                                            left.health,
                                            left.condition.label()
                                        );
                                        let right_body_lbl = format!(
                                            "Keep {} ({}/{} · {})",
                                            right.display_name(),
                                            right.power,
                                            right.health,
                                            right.condition.label()
                                        );
                                        let l_active = modal.keep_body == BodyChoice::Left;
                                        let r_active = modal.keep_body == BodyChoice::Right;
                                        if tracked_btn(
                                            ui,
                                            &left_body_lbl,
                                            if l_active { Color32::from_rgb(0x28, 0x21, 0x13) } else { BG_PANEL },
                                            if l_active { GOLD } else { INK },
                                        )
                                        .clicked()
                                        {
                                            modal.keep_body = BodyChoice::Left;
                                        }
                                        if tracked_btn(
                                            ui,
                                            &right_body_lbl,
                                            if r_active { Color32::from_rgb(0x28, 0x21, 0x13) } else { BG_PANEL },
                                            if r_active { GOLD } else { INK },
                                        )
                                        .clicked()
                                        {
                                            modal.keep_body = BodyChoice::Right;
                                        }
                                    });

                                    ui.add_space(10.0);

                                    // 2. BOTH Chain Orders previewed side-by-side before committing
                                    ui.label(
                                        RichText::new("2. Choose Ability Chain Order (both orders previewed)")
                                            .font(font_bold(13.0))
                                            .color(INK),
                                    );
                                    ui.add_space(4.0);
                                    for ord in [&preview.left_then_right, &preview.right_then_left] {
                                        let selected = modal.chain_order == ord.order;
                                        egui::Frame::NONE
                                            .fill(if selected {
                                                Color32::from_rgb(0x23, 0x1D, 0x12)
                                            } else {
                                                BG_CARD
                                            })
                                            .stroke(Stroke::new(
                                                if selected { 1.5 } else { 1.0 },
                                                if selected { GOLD } else { LINE },
                                            ))
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(8.0)
                                            .show(ui, |ui| {
                                                ui.horizontal_wrapped(|ui| {
                                                    let btn_lbl = format!("Order: {}", ord.chain_label);
                                                    if tracked_btn(
                                                        ui,
                                                        &btn_lbl,
                                                        if selected {
                                                            Color32::from_rgb(0x36, 0x2A, 0x12)
                                                        } else {
                                                            BG_PANEL
                                                        },
                                                        if selected { GOLD } else { INK },
                                                    )
                                                    .clicked()
                                                    {
                                                        modal.chain_order = ord.order;
                                                    }
                                                });
                                                ui.label(
                                                    RichText::new(&ord.explanation)
                                                        .font(font_type(11.5))
                                                        .color(SUB),
                                                );
                                            });
                                        ui.add_space(4.0);
                                    }

                                    if !preview.retained_upgrades.is_empty() {
                                        ui.label(
                                            RichText::new(format!(
                                                "Retained team upgrades: {}",
                                                preview
                                                    .retained_upgrades
                                                    .iter()
                                                    .map(|u| u.title.as_str())
                                                    .collect::<Vec<_>>()
                                                    .join(", ")
                                            ))
                                            .font(font_type(11.5))
                                            .color(GOOD),
                                        );
                                    }

                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        if tracked_btn(ui, "Cancel Fusion", BG_PANEL, DANGER).clicked() {
                                            close_modal = true;
                                        }
                                        if tracked_btn(
                                            ui,
                                            "Accept Fusion",
                                            Color32::from_rgb(0x1E, 0x30, 0x1E),
                                            GOOD,
                                        )
                                        .clicked()
                                            && !self.busy
                                        {
                                            commit_choice = Some(ChainFusionChoice {
                                                keep_body: modal.keep_body,
                                                chain_order: modal.chain_order,
                                            });
                                        }
                                    });
                                });
                        });
            } else {
                close_modal = true;
            }

            if let Some(choice) = commit_choice {
                self.busy = true;
                emit_action(&ChainShopAction::Fuse {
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
        }

        // Crown & Recent Tower Activity modal (growing summit + clickable replays)
        if self.crown_open
            && let Some(tower) = self.tower.clone()
        {
            let mut close_crown = false;
            let modal_w = (screen.width() - 32.0).min(680.0);
            egui::Area::new(Id::new("chains_crown_modal"))
                .order(Order::Foreground)
                .fixed_pos(egui::pos2((screen.width() - modal_w) * 0.5, 42.0))
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(BG_DIALOG)
                        .stroke(Stroke::new(1.5, GOLD))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(14.0)
                        .show(ui, |ui| {
                            ui.set_width(modal_w - 28.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Crown · Floor {} Champion: {}",
                                        tower.crown.floor, tower.crown.owner_name
                                    ))
                                    .font(font_merri(16.0))
                                    .color(GOLD),
                                );
                                ui.add_space(8.0);
                                if tower.crown.is_bot {
                                    ui.label(
                                        RichText::new("[bot]")
                                            .font(font_type(11.5))
                                            .color(SUB),
                                    );
                                }
                                if tower.crown.defenses > 0 {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} defenses",
                                            tower.crown.defenses
                                        ))
                                        .font(font_type(11.5))
                                        .color(GOOD),
                                    );
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                for unit in &tower.crown.team {
                                    egui::Frame::NONE
                                        .fill(BG_CARD)
                                        .stroke(Stroke::new(1.0, LINE))
                                        .corner_radius(CornerRadius::same(5))
                                        .inner_margin(6.0)
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} {}/{}",
                                                        unit.display_name(),
                                                        unit.power,
                                                        unit.health
                                                    ))
                                                    .font(font_bold(12.0))
                                                    .color(INK),
                                                );
                                                ui.label(
                                                    RichText::new(unit.chain_label())
                                                        .font(font_type(11.0))
                                                        .color(SUB),
                                                );
                                            });
                                        });
                                }
                            });
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Recent Tower Activity")
                                    .font(font_bold(13.0))
                                    .color(INK),
                            );
                            ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                                if tower.activity.is_empty() {
                                    ui.label(
                                        RichText::new("No claims recorded yet.")
                                            .font(font_type(11.5))
                                            .color(SUB),
                                    );
                                }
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
                                            .font(font_type(11.5))
                                            .color(INK),
                                        );
                                        if let Some(ref bid) = item.battle_id
                                            && tracked_btn(ui, "Watch", BG_PANEL, GOLD).clicked()
                                        {
                                            close_crown = true;
                                            emit_open_replay(bid);
                                        }
                                    });
                                }
                            });
                            ui.add_space(8.0);
                            if tracked_btn(ui, "Back", BG_PANEL, INK).clicked() {
                                close_crown = true;
                            }
                        });
                });
            if close_crown {
                self.crown_open = false;
            }
        }
    }
}
