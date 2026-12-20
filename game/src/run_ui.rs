//! Local version of aaa319acf:src/plugins/shop.rs. The sandbox owns a
//! separate Duel so edits, replays and scrubbing can't change a submitted team.
use crate::{
    audio::AudioEngine,
    field::Lineup,
    lab::{self, Lab, gallery::VisibleTile},
    playback::{Duel, StrikeTuning},
    sandbox::{ability, ability_with_mappings},
    unit_visual::{UnitPose, paint_stats},
};
use arena::{
    fusion::{FusedUnit, FusionChoice},
    run::{Fight, ResultKind, Run, Tower},
    shop::{PLAYTEST, Shop, matches},
    tier_one::hero,
};
use bevy::prelude::{Resource, Vec2};
use bevy_egui::egui::{self, Align2, Button, Color32, RichText, ScrollArea, Ui, vec2};

const GOLD: Color32 = Color32::from_rgb(255, 209, 127);
const MINT: Color32 = Color32::from_rgb(112, 226, 207);
const GHOST: lab::Visual = lab::Visual {
    name: "Ghost",
    house: "Default",
    source: include_str!("../assets/visuals/ghost.expr"),
    srgb: [111; 3],
    hp: 1,
    pwr: 0,
    rarity: 0,
};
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

#[derive(Default, Clone, Copy, PartialEq)]
enum Selection {
    #[default]
    None,
    StackOffer(usize),
    StackTeam(usize),
    Fuse(usize),
    Fusion(usize, usize, [i8; 3]),
    Crown,
}
#[derive(Default, Resource)]
pub struct Session {
    tower: Tower,
    run: Option<Run>,
    saved: Option<(Duel, [usize; 2], bool)>,
    selection: Selection,
    last: Option<(Fight, ResultKind, u32)>,
    serial: u64,
}
impl Session {
    pub fn active(&self) -> bool {
        self.saved.is_some()
    }
    pub fn in_shop(&self) -> bool {
        self.active() && self.run.as_ref().is_some_and(|r| r.fight().is_none())
    }
    pub fn enter(&mut self, duel: &mut Duel, lineup: &mut Lineup, tuning: &mut StrikeTuning) {
        self.saved = Some((std::mem::take(duel), lineup.0, tuning.loop_replay));
        tuning.loop_replay = false;
        lineup.0 = [1, 1];
        if self.run.is_none() {
            self.restart()
        }
    }
    fn restart(&mut self) {
        self.serial += 1;
        self.run = Some(Run::new(self.serial, PLAYTEST));
        self.selection = Selection::None;
        self.last = None;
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
        let r = self.run.as_mut().unwrap();
        let floor = r.shop.floor;
        if let Some(kind) = r.fight() {
            if let Some(result) = d.result() {
                match end_panel(ctx, floor, kind, result, &d.title(t)) {
                    Some(EndAction::Finish) => {
                        r.settle(&mut self.tower, result);
                        self.last = Some((kind, result, floor));
                        audio.stop_all();
                        d.reset_preview();
                        return true;
                    }
                    Some(EndAction::Replay) => {
                        // Rewind the existing fight without submitting another team.
                        audio.stop_for_replay();
                        d.seek(0., t, lineup.0);
                        d.paused = false;
                        audio.play(crate::audio::Cue::Windup, t.weight, t.muted, t.volume);
                    }
                    None => {}
                }
                return false;
            }
            egui::Area::new("run_battle".into())
                .anchor(Align2::CENTER_TOP, [0., 10.])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!("Floor {floor} · {kind:?}"));
                        if ui
                            .button(if d.paused { "Resume" } else { "Pause" })
                            .clicked()
                        {
                            d.paused = !d.paused;
                            audio.stop_all()
                        }
                        if ui.button(format!("{}×", d.speed)).clicked() {
                            d.speed = if d.speed == 1. { 2. } else { 1. }
                        }
                        if ui
                            .button(if t.muted { "Sound off" } else { "Sound on" })
                            .clicked()
                        {
                            t.muted = !t.muted;
                            audio.stop_all()
                        }
                    });
                });
            return false;
        }
        let mut action = ShopAction::default();
        let tiles = &mut lab.gallery_state.visible_tiles;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(10.))
            .show(ctx, |ui| {
                ui.spacing_mut().interact_size.y = 28.;
                ui.style_mut().visuals.override_text_color = Some(Color32::from_gray(219));
                ScrollArea::vertical()
                    .id_salt("run")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.selection == Selection::Crown {
                            ui.horizontal(|ui| {
                                ui.heading(format!("Crown · Floor {}", self.tower.height()));
                                if ui.button("Back").clicked() {
                                    self.selection = Selection::None
                                }
                            });
                            let team = self.tower.crown();
                            row(ui, "champion", team.len(), |i, ui| {
                                card(ui, tiles, team[i].hero.as_ref().unwrap(), true);
                            });
                            return;
                        }
                        if let Selection::Fusion(a, b, picks) = self.selection {
                            let before = r.shop.team.len();
                            fusion_dialog(ui, tiles, &mut r.shop, &mut self.selection, a, b, picks);
                            if r.shop.team.len() < before {
                                audio.play(crate::audio::Cue::Merge, t.weight, t.muted, t.volume);
                            }
                            return;
                        }
                        let over = r.over();
                        let wide = ui.available_width() >= 780.;
                        if wide {
                            let rect = ui.available_rect_before_wrap();
                            let split = rect.right() - 182.;
                            let mut right = rect;
                            right.min.x = split + 12.;
                            let mut rail = ui.new_child(egui::UiBuilder::new().max_rect(right));
                            action.sidebar(
                                &mut rail,
                                false,
                                &mut self.selection,
                                r,
                                self.tower.height(),
                                self.last,
                            );
                            ui.set_max_width(split - rect.left());
                        } else {
                            action.sidebar(
                                ui,
                                true,
                                &mut self.selection,
                                r,
                                self.tower.height(),
                                self.last,
                            );
                            ui.separator();
                        }
                        if !over {
                            offers(ui, tiles, &mut r.shop, &mut self.selection);
                        }
                        team(ui, tiles, &mut r.shop, &mut self.selection, over);
                    });
            });
        if action.exit {
            let (old, counts, looping) = self.saved.take().unwrap();
            *d = old;
            lineup.0 = counts;
            t.loop_replay = looping;
            self.selection = Selection::None;
            tiles.clear();
        } else if action.restart {
            self.restart()
        } else if let Some(boss) = action.submit
            && let Some((teams, seed)) = r.submit(&mut self.tower, boss)
        {
            tiles.clear();
            lineup.0 = teams.each_ref().map(Vec::len);
            d.teams = teams;
            d.seed = seed;
            if let Some(cue) = d.replay_with_tuning(lineup.0, t) {
                audio.play(cue, t.weight, t.muted, t.volume)
            }
        }
        true
    }
}

enum EndAction {
    Replay,
    Finish,
}

// aaa319acf:src/plugins/battle.rs shows Replay and Finish in a centered
// popup after playback ends. Keep the exit independent of the playback bar.
fn end_panel(
    ctx: &egui::Context,
    floor: u32,
    kind: Fight,
    result: ResultKind,
    verdict: &str,
) -> Option<EndAction> {
    let (heading, color) = match result {
        ResultKind::Win => ("Victory", MINT),
        ResultKind::Loss => ("Defeat", Color32::LIGHT_RED),
        ResultKind::Draw => ("Draw", GOLD),
        ResultKind::Stalled => ("Battle stopped", GOLD),
    };
    let mut action = None;
    egui::Modal::new("run_battle_end".into())
        .backdrop_color(Color32::from_black_alpha(180))
        .frame(egui::Frame::popup(&ctx.style()).inner_margin(16.))
        .show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 48.).min(300.));
            ui.vertical_centered(|ui| {
                ui.label(format!("Floor {floor} · {kind:?}"));
                ui.heading(RichText::new(heading).color(color).strong());
                ui.label(verdict);
            });
            ui.add_space(13.);
            ui.columns(2, |cols| {
                let size = vec2(cols[0].available_width(), 44.);
                if cols[0].add_sized(size, Button::new("Replay")).clicked() {
                    action = Some(EndAction::Replay);
                }
                let finish =
                    Button::new(RichText::new("Finish").strong().color(Color32::BLACK)).fill(MINT);
                if cols[1].add_sized(size, finish).clicked() {
                    action = Some(EndAction::Finish);
                }
            });
        });
    if action.is_none()
        && ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape))
    {
        action = Some(EndAction::Finish);
    }
    action
}

fn row(ui: &mut Ui, id: &str, n: usize, mut render: impl FnMut(usize, &mut Ui)) {
    let gap = 8.;
    let available = ui.available_width();
    let w = ((available + gap) / n as f32 - gap).clamp(112., 210.);
    let inset = ((available - (w + gap) * n as f32 + gap) * 0.5).max(0.);
    ScrollArea::horizontal()
        .id_salt(id)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.add_space(inset);
                for i in 0..n {
                    ui.allocate_ui_with_layout(
                        vec2(w, 0.),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.set_width(w);
                            render(i, ui);
                        },
                    );
                }
            });
        });
}

fn card(ui: &mut Ui, tiles: &mut Vec<VisibleTile>, u: &FusedUnit, owned: bool) -> egui::Response {
    let base = u.primary_base();
    let w = ui.available_width();
    let h = (w * 0.68).min(108.);
    let (rect, response) = ui.allocate_exact_size(vec2(w, h), egui::Sense::click_and_drag());
    let screen = ui.ctx().content_rect().size();
    let center = Vec2::new(rect.center().x, rect.center().y - 3.);
    let radius = h * 0.36;
    if ui.is_rect_visible(rect) {
        tiles.push(VisibleTile {
            hero_index: visual_index(base),
            center,
            radius,
            clip: ui.clip_rect().intersect(rect),
            screen: Vec2::new(screen.x, screen.y),
        });
        paint_stats(
            ui.painter(),
            UnitPose::still(center, radius),
            u.pwr.into(),
            u.hp.into(),
            false,
            1.,
            1.,
            1.,
            None,
        );
    }
    ui.add(egui::Label::new(RichText::new(u.name()).strong()).truncate())
        .on_hover_text(u.name());
    if base != "Ghost" {
        let h = hero(base);
        ui.small(if owned {
            format!("Lv {} · XP {}/{}", u.lvl, u.xp, u.lvl)
        } else {
            format!("T{} · {}", h.tier, h.house)
        });
    }
    ui.add(egui::Label::new(ability(u)).wrap());
    response.on_hover_text(ability_with_mappings(u))
}

fn offers(ui: &mut Ui, tiles: &mut Vec<VisibleTile>, shop: &mut Shop, selection: &mut Selection) {
    let cost = shop.reroll_price();
    let price = if shop.opening() {
        "0 G (∞)".into()
    } else if cost == 0 {
        format!("0 G ({})", shop.free)
    } else {
        "1 G".into()
    };
    ui.vertical_centered(|ui| {
        if ui
            .add_enabled(
                *selection == Selection::None && shop.gold >= cost,
                Button::new(format!("Reroll  −{price}")).min_size(vec2(165., 32.)),
            )
            .clicked()
        {
            shop.reroll();
        }
    });
    row(ui, "offers", shop.offers.len(), |i, ui| {
        let Some(o) = &shop.offers[i] else {
            ui.weak("Sold");
            return;
        };
        card(ui, tiles, &o.hero.to_fused(), false);
        if *selection == Selection::StackOffer(i) {
            if ui.button("Cancel").clicked() {
                *selection = Selection::None
            }
        } else if *selection == Selection::None {
            let cost = shop.economy.price(o.hero.tier);
            let stack = shop.team.iter().any(|u| matches(u, o.hero));
            let frozen = o.frozen;
            if ui
                .add_enabled(shop.gold >= cost, Button::new(format!("Buy  −{cost} G")))
                .clicked()
            {
                shop.buy(i, None);
                return;
            }
            if ui
                .button(if frozen { "Unfreeze" } else { "Freeze" })
                .clicked()
            {
                shop.freeze(i)
            }
            if stack
                && ui
                    .add_enabled(
                        shop.gold >= cost - 1,
                        Button::new(format!("Stack  −{} G", cost - 1)),
                    )
                    .clicked()
            {
                *selection = Selection::StackOffer(i)
            }
        }
        if i == 0 && !shop.team.is_empty() {
            ui.small("Family slot")
                .on_hover_text("New offers here come from your team's houses.");
        }
    });
    ui.add_space(12.);
    ui.separator();
}
fn team(
    ui: &mut Ui,
    tiles: &mut Vec<VisibleTile>,
    shop: &mut Shop,
    selection: &mut Selection,
    over: bool,
) {
    ui.horizontal(|ui| {
        ui.heading("Team");
        ui.label(match selection {
            Selection::StackOffer(_) | Selection::StackTeam(_) => "Choose a stack target",
            Selection::Fuse(_) => "Choose a fusion partner",
            _ if over => "Final lineup",
            _ => "Front first · Drag to reorder",
        });
    });
    let mut swap = None;
    let mut remove = None;
    let mut stack = None;
    row(ui, "team", shop.team.len().max(5), |i, ui| {
        let Some(u) = shop.team.get(i) else {
            ui.weak(format!("— {} —", i + 1));
            return;
        };
        let response = card(ui, tiles, u, true);
        if over {
            return;
        }
        if *selection == Selection::None {
            response.dnd_set_drag_payload(i);
            if let Some(from) = response.dnd_release_payload::<usize>() {
                swap = Some((*from, i))
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(i > 0, Button::new("◀")).clicked() {
                    swap = Some((i, i - 1))
                }
                if ui
                    .add_enabled(i + 1 < shop.team.len(), Button::new("▶"))
                    .clicked()
                {
                    swap = Some((i, i + 1))
                }
            });
            if ui
                .button(format!("Sell  +{} G", shop.sell_price(i)))
                .clicked()
            {
                remove = Some(i)
            }
            if (0..shop.team.len()).any(|j| shop.can_stack(i, j)) && ui.button("Stack").clicked() {
                *selection = Selection::StackTeam(i)
            }
            if shop
                .team
                .iter()
                .enumerate()
                .any(|(j, b)| j != i && FusedUnit::can_fuse(u, b))
                && ui.button("Fuse").clicked()
            {
                *selection = Selection::Fuse(i)
            }
        } else {
            match *selection {
                Selection::StackOffer(j) if matches(u, shop.offers[j].as_ref().unwrap().hero) => {
                    if ui.button("Stack").clicked() {
                        stack = Some((true, j, i))
                    }
                }
                Selection::StackTeam(j) if shop.can_stack(j, i) => {
                    if ui.button("Stack").clicked() {
                        stack = Some((false, j, i))
                    }
                }
                Selection::Fuse(j) if j != i && FusedUnit::can_fuse(&shop.team[j], u) => {
                    if ui.button("Choose").clicked() {
                        *selection = Selection::Fusion(j, i, [-1, 1, 0])
                    }
                }
                Selection::Fuse(j) | Selection::StackTeam(j) if j == i => {
                    if ui.button("Cancel").clicked() {
                        *selection = Selection::None
                    }
                }
                _ => (),
            }
        }
    });
    if let Some((from, to)) = swap {
        shop.reorder(from, to)
    }
    if let Some(i) = remove {
        shop.sell(i)
    }
    if let Some((offer, j, i)) = stack {
        if offer {
            shop.buy(j, Some(i));
        } else {
            shop.stack(j, i);
        }
        *selection = Selection::None;
    }
}

fn fusion_dialog(
    ui: &mut Ui,
    tiles: &mut Vec<VisibleTile>,
    shop: &mut Shop,
    selection: &mut Selection,
    a: usize,
    b: usize,
    picks: [i8; 3],
) {
    ui.horizontal(|ui| {
        ui.heading("Fusion");
        if ui.button("Swap").clicked() {
            *selection = Selection::Fusion(b, a, [-1, 1, 0])
        }
        if ui.button("Cancel").clicked() {
            *selection = Selection::None
        }
    });
    let choice = FusionChoice::from_i8(picks[0], picks[1], picks[2]).unwrap();
    let left = &shop.team[a];
    let right = &shop.team[b];
    let result = FusedUnit::fuse_checked(left, right, choice).unwrap();
    row(ui, "fusion", 3, |i, ui| {
        ui.strong(["Left", "Result", "Right"][i]);
        card(ui, tiles, [left, &result, right][i], true);
        let source = i as i8 - 1;
        for (axis, name) in ["Trigger", "Target", "Effect"].iter().enumerate() {
            if ui.selectable_label(picks[axis] == source, *name).clicked() {
                let mut next = picks;
                next.swap(axis, picks.iter().position(|&p| p == source).unwrap());
                *selection = Selection::Fusion(a, b, next);
            }
        }
    });
    ui.separator();
    ui.label(ability_with_mappings(&result));
    if ui.button("Confirm fusion").clicked() {
        shop.fuse(a, b, choice).unwrap();
        *selection = Selection::None;
    }
}

#[derive(Default)]
struct ShopAction {
    submit: Option<bool>,
    exit: bool,
    restart: bool,
}
impl ShopAction {
    fn sidebar(
        &mut self,
        ui: &mut Ui,
        compact: bool,
        selection: &mut Selection,
        r: &Run,
        height: u32,
        last: Option<(Fight, ResultKind, u32)>,
    ) {
        let floor = r.shop.floor;
        let over = r.over();
        let stats = |ui: &mut Ui| {
            ui.colored_label(
                GOLD,
                RichText::new(format!("{} G", r.shop.gold))
                    .strong()
                    .size(19.),
            );
            ui.strong(format!("Lives {}/4", r.lives));
            ui.strong(format!("Floor {floor}/{}", height));
            ui.label(format!("Streak {}", r.streak));
        };
        if compact {
            ui.horizontal_wrapped(stats);
        } else {
            stats(ui);
            ui.add_space(12.);
        }
        if let Some((kind, outcome, f)) = last {
            ui.label(format!("Floor {f} · {kind:?} · {outcome:?}"));
        }
        if over {
            let won = last.is_some_and(|(_, o, _)| o == ResultKind::Win);
            ui.heading(if won { "Victory" } else { "Game over" });
            if won {
                ui.label(format!(
                    "Defending floor {}",
                    if last.unwrap().0 == Fight::Champion {
                        floor + 1
                    } else {
                        floor
                    }
                ));
            }
        } else {
            if r.recoveries > 0 {
                ui.label(format!("Life recoveries · {}", r.recoveries));
            }
            let mut counts = [0; 5];
            for (h, w) in r.shop.eligible(false) {
                counts[h.tier as usize - 1] += w;
            }
            let total = counts.iter().sum::<u32>() as f32;
            let odds = counts
                .iter()
                .enumerate()
                .map(|(i, &n)| format!("T{} {:.0}%", i + 1, 100. * n as f32 / total))
                .collect::<Vec<_>>();
            ui.small(odds.join(if compact { "   " } else { "\n" }))
                .on_hover_text(
                    "Unrestricted offers. The first slot draws from houses on your team.",
                );
            if r.shop.team.len() > 5 {
                ui.colored_label(GOLD, "Only the first five fight.");
            }
        }
        let mut buttons = |ui: &mut Ui| {
            if over {
                self.restart = ui.button("New Run").clicked();
            } else if *selection == Selection::None {
                let summit = floor == height;
                let ready = !r.shop.team.is_empty();
                if ui
                    .add_enabled(
                        ready,
                        Button::new(
                            RichText::new(if summit {
                                "Final Battle"
                            } else {
                                "Start Battle"
                            })
                            .color(MINT),
                        ),
                    )
                    .clicked()
                {
                    self.submit = Some(false)
                }
                if !summit
                    && ui
                        .add_enabled(ready, Button::new("Boss Battle"))
                        .on_hover_text("One fight ends the run. Win to claim this floor.")
                        .clicked()
                {
                    self.submit = Some(true)
                }
            } else if ui.button("Cancel").clicked() {
                *selection = Selection::None
            }
            if ui.button("Crown").clicked() {
                *selection = Selection::Crown
            }
            self.exit = ui.button("Sandbox").clicked();
        };
        if compact {
            ui.horizontal_wrapped(buttons);
        } else {
            ui.add_space(14.);
            ui.vertical_centered_justified(&mut buttons);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Shape};
    #[test]
    fn run_walk() {
        walk(false)
    }

    #[test]
    fn fusion_walk() {
        walk(true)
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
            session.tower = Tower::new(vec![vec![arena::duel::Unit::plain(0, 20, 20)]; 2]);
            let run = session.run.as_mut().unwrap();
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
            assert_eq!(run.shop.floor, if boss { 1 } else { 2 });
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
        if fusion {
            let shop = &mut session.run.as_mut().unwrap().shop;
            for name in ["Syren", "Cursed"] {
                let mut u = hero(name).to_fused();
                u.add_xp(1);
                shop.team.push(u);
            }
        }
        let mut step = |events: Vec<Event>, phone: bool| {
            let size = if phone {
                vec2(390., 844.)
            } else {
                vec2(960., 680.)
            };
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            lab.gallery_state.visible_tiles.clear();
            duel.advance(1000., &tuning, lineup.0);
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    session.ui(
                        ctx,
                        &mut lab,
                        &mut duel,
                        &mut lineup,
                        &mut tuning,
                        &mut audio,
                    );
                },
            );
            out.shapes
                .into_iter()
                .filter_map(|s| {
                    if let Shape::Text(t) = s.shape {
                        Some((
                            t.galley.text().to_owned(),
                            t.visual_bounding_rect().center(),
                        ))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        let mut click = |label: &str, phone: bool| {
            step(vec![], phone);
            let visible = step(vec![], phone);
            let pos = visible
                .iter()
                .find(|(t, _)| t == label || (label == "Buy" && t.starts_with(label)))
                .unwrap_or_else(|| panic!("missing {label} in {visible:?}"))
                .1;
            assert!(pos.x > 0. && pos.x < if phone { 390. } else { 960. });
            for pressed in [true, false] {
                step(
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    phone,
                );
            }
            step(vec![], phone);
            step(vec![], phone)
        };
        if fusion {
            click("Fuse", false);
            click("Choose", false);
            click("Swap", true);
            click("Target", true);
            click("Cancel", true);
            click("Fuse", true);
            let draft = click("Choose", true);
            assert!(draft.iter().any(|(t, _)| t.contains("->")));
            let accepted = click("Confirm fusion", true);
            assert!(accepted.iter().any(|(t, _)| t == "Syren+Cursed"));
            let shop = &session.run.as_ref().unwrap().shop;
            assert_eq!(shop.team.len(), 1);
            assert_eq!(shop.gold, 5);
            return;
        }
        let opening = click("Freeze", false);
        let centers: Vec<_> = opening
            .iter()
            .filter(|(t, _)| t.starts_with("Buy"))
            .map(|(_, pos)| pos.x)
            .collect();
        assert_eq!(centers.len(), 3);
        assert!(centers.windows(2).all(|x| x[1] - x[0] > 180.));
        assert!(centers[2] < 700.);
        assert!(opening.iter().any(|(t, _)| t == "Unfreeze"));
        assert!(!opening.iter().any(|(t, _)| t.contains("Ghost")));
        let crown = click("Crown", true);
        assert_eq!(crown.iter().filter(|(t, _)| t == "Ghost").count(), 3);
        click("Back", true);
        let bought = click("Buy", true);
        assert!(bought.iter().any(|(t, _)| t == "2 G"));
        let battle = click("Start Battle", false);
        let finish = battle
            .iter()
            .find(|(t, _)| t == "Finish")
            .expect("visible battle exit")
            .1;
        assert!((finish.y - 340.).abs() < 90.);
        let replayed = click("Replay", false);
        assert!(replayed.iter().any(|(t, _)| t == "Finish"));
        let shop = click("Finish", true);
        assert!(shop.iter().any(|(t, _)| t == "Floor 2/3"));
        assert!(shop.iter().any(|(t, _)| t == "7 G"));
        click("Buy", false);
        click("Start Battle", false);
        let shop = click("Finish", false);
        assert!(shop.iter().any(|(t, _)| t == "Floor 3/3"));
        click("Buy", false);
        click("Final Battle", false);
        let over = click("Finish", false);
        assert!(over.iter().any(|(t, _)| t == "New Run"));
        let next = click("New Run", false);
        assert!(next.iter().any(|(t, _)| t == "Floor 1/4"));
        assert!(session.run.as_ref().unwrap().shop.team.is_empty());
        assert!(lab::compile_hero_form(GHOST, None).is_ok());
    }
}
