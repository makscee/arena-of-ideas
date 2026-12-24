//! Battle controls and portable setups. An opaque-origin preview has no storage.
use crate::{
    audio::AudioEngine,
    duel::{CAPACITY, Teams, opening},
    field::Field,
    lab::Lab,
    playback::{ADVANCE_EASES, Action, Duel, LUNGE_EASES, RECOIL_EASES, StrikeTuning},
};
use arena::{
    director::{BattlePreset, PRESETS},
    fusion::{FusedUnit, FusionChoice, FusionOption, FusionPick},
    tier_one,
    timeline::BeatKind,
};
use bevy::prelude::{Resource, Vec2};
use bevy_egui::egui::{self, Align2, Button, Color32, RichText, Ui, pos2, vec2};

const MINT: Color32 = Color32::from_rgb(112, 226, 207);
const DIM: Color32 = Color32::from_rgb(158, 174, 192);
const POWER: Color32 = Color32::from_rgb(255, 216, 65);
const HEALTH: Color32 = Color32::from_rgb(255, 81, 93);
pub(crate) const SPEEDS: [f32; 4] = [1., 2., 0.25, 0.5];

// Keep the full seek hit area clear, including the space above the line.
// Short windows use a single row of smaller buttons under the timeline.
pub struct Controls {
    pub tools_y: f32,
    pub wrap_presets: bool,
    pub seek_top: f32,
}

impl Controls {
    const MARGIN: f32 = 10.;
    const BUTTON: f32 = 32.;
    const PLAY: f32 = 36.;
    const GAP: f32 = 4.;
    const SEEK: f32 = 24.;

    pub fn new(stage: Vec2) -> Self {
        let tools_y = if stage.x < 602. {
            Self::MARGIN + Self::BUTTON + 5.
        } else {
            Self::MARGIN
        };
        let wrap_presets = stage.x < 434. && stage.y >= 450.;
        let extra = if wrap_presets {
            Self::BUTTON + Self::GAP
        } else {
            0.
        };
        let seek_top = stage.y - Self::MARGIN - Self::PLAY - Self::GAP - Self::SEEK - extra;
        Self {
            tools_y,
            wrap_presets,
            seek_top,
        }
    }

    pub fn clearance(&self, center: f32) -> f32 {
        (center - self.header_bottom()).min(self.seek_top - center)
    }

    pub fn header_bottom(&self) -> f32 {
        self.tools_y + Self::BUTTON
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Setup {
    #[serde(default)]
    seed: u32,
    teams: Teams,
    counts: [usize; 2],
    tuning: StrikeTuning,
    speed: f32,
}

impl Setup {
    fn capture(d: &Duel, t: &StrikeTuning, counts: [usize; 2]) -> Self {
        Self {
            teams: d.teams.clone(),
            seed: d.seed,
            counts,
            tuning: StrikeTuning { open: false, ..*t },
            speed: d.speed,
        }
    }

    fn decode(text: &str) -> Option<Self> {
        let setup: Self = serde_json::from_str(text).ok()?;
        let t = setup.tuning;
        for team in &setup.teams {
            if team.len() != CAPACITY {
                return None;
            }
            let mut ids: Vec<usize> = team.iter().map(|unit| unit.art).collect();
            ids.sort_unstable();
            if ids != [0, 1, 2, 3, 4]
                || team.iter().any(|u| {
                    !(1..=9).contains(&u.stats.power) || !(1..=9).contains(&u.stats.health)
                })
            {
                return None;
            }
        }
        (setup.counts.iter().all(|n| (1..=CAPACITY).contains(n))
            && SPEEDS.contains(&setup.speed)
            && (0.30..=2.20).contains(&t.weight)
            && (0.0..=0.60).contains(&t.anticipation)
            && (0.05..=0.50).contains(&t.lunge)
            && (0.0..=0.30).contains(&t.hitstop)
            && (0.10..=0.80).contains(&t.recoil)
            && (0.12..=0.90).contains(&t.death)
            && (0.10..=0.80).contains(&t.advance)
            && (0.0..=1.0).contains(&t.volume)
            && LUNGE_EASES.contains(&t.lunge_ease)
            && RECOIL_EASES.contains(&t.recoil_ease)
            && ADVANCE_EASES.contains(&t.advance_ease))
        .then_some(setup)
    }

    fn restore(&self, d: &mut Duel, t: &mut StrikeTuning, counts: &mut [usize; 2]) {
        d.reset_preview();
        d.teams = self.teams.clone();
        d.seed = self.seed;
        d.speed = self.speed;
        *t = self.tuning;
        *counts = self.counts;
    }
}

const AMBER: Color32 = Color32::from_rgb(235, 178, 96);

#[derive(Clone, Debug)]
pub struct FuseDraft {
    pub open: bool,
    pub parent_a: String,
    pub parent_b: String,
    pub choice_index: usize,
    pub target_side: usize,
    pub target_slot: usize,
    pub status: String,
}

impl Default for FuseDraft {
    fn default() -> Self {
        Self {
            open: false,
            parent_a: "Syren".into(),
            parent_b: "Cursed".into(),
            choice_index: 2,
            target_side: 0,
            target_slot: 0,
            status: String::new(),
        }
    }
}

impl FuseDraft {
    pub fn options(&self) -> Option<[FusionOption; 6]> {
        let pool = tier_one::HeroPool::default_pool();
        let ua = pool.instantiate(&self.parent_a)?;
        let ub = pool.instantiate(&self.parent_b)?;
        Some(FusedUnit::fusion_options(&ua, &ub))
    }

    pub fn place_selected(
        &mut self,
        d: &mut Duel,
        counts: &mut [usize; 2],
    ) -> Option<FusedUnit> {
        let options = self.options()?;
        let opt = &options[self.choice_index.min(options.len() - 1)];
        let side = self.target_side.min(1);
        let slot = self.target_slot.min(CAPACITY - 1);
        if slot >= counts[side] {
            counts[side] = slot + 1;
        }
        let unit = &mut d.teams[side][slot];
        unit.stats = opt.unit.stats();
        unit.hero = Some(opt.unit.clone());
        d.reset_preview();
        self.status = format!(
            "Placed {} into {}{}",
            opt.unit.name(),
            ["L", "R"][side],
            slot + 1
        );
        Some(opt.unit.clone())
    }
}

#[derive(Resource, Default)]
pub struct Sandbox {
    pub enter_run: bool,
    pub edit: bool,
    pub fuse: FuseDraft,
    hidden: bool,
    slots: [Option<Setup>; 3],
    slot: usize,
    code: String,
    message: String,
}

fn button(ui: &mut Ui, label: &str, width: f32, selected: bool) -> bool {
    ui.add_sized(
        [width, Controls::BUTTON],
        Button::new(RichText::new(label).size(14.)).selected(selected),
    )
    .clicked()
}

fn stepper(ui: &mut Ui, value: &mut u16, color: Color32) {
    if ui
        .add_enabled(*value > 1, Button::new("−").min_size(vec2(22., 25.)))
        .clicked()
    {
        *value -= 1;
    }
    ui.label(
        RichText::new(value.to_string())
            .size(15.)
            .strong()
            .color(color),
    );
    if ui
        .add_enabled(*value < 9, Button::new("+").min_size(vec2(22., 25.)))
        .clicked()
    {
        *value += 1;
    }
}

pub fn ability(hero: &FusedUnit) -> String {
    if hero.primary_base() == "Ghost" {
        return "Turn End · Self · +1/+1".into();
    }
    hero.ability_summary()
}

pub fn ability_with_mappings(hero: &FusedUnit) -> String {
    let mut out = hero.ability_summary();
    if hero.is_fused() {
        for m in hero.preview_mappings() {
            out.push('\n');
            if m.has_live_effect {
                out.push_str(&format!(
                    "{} + {} -> {}",
                    m.trigger_name, m.target_name, m.recipient
                ));
            } else {
                out.push_str(&format!(
                    "{} + {} -> {} (no-op)",
                    m.trigger_name, m.target_name, m.recipient
                ));
            }
        }
    }
    out
}

fn combined_axis_tag(choice: FusionChoice) -> &'static str {
    if choice.trigger == FusionPick::Combine {
        "Combine Triggers"
    } else if choice.target == FusionPick::Combine {
        "Combine Targets"
    } else {
        "Combine Effects"
    }
}

fn tier_filter_bar(ui: &mut Ui, id_salt: &str) -> Option<u8> {
    let mem_id = ui.make_persistent_id((id_salt, "tier_filter"));
    let mut filter: Option<u8> = ui.ctx().data_mut(|d| d.get_temp(mem_id).unwrap_or(None));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for (label, value) in [
            ("All", None),
            ("T1", Some(1)),
            ("T2", Some(2)),
            ("T3", Some(3)),
            ("T4", Some(4)),
            ("T5", Some(5)),
        ] {
            let selected = filter == value;
            if ui
                .add_sized(
                    [31., 22.],
                    Button::new(RichText::new(label).size(11.)).selected(selected),
                )
                .clicked()
            {
                filter = value;
            }
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(mem_id, filter));
    filter
}

fn fuse_parent_picker(ui: &mut Ui, id_salt: &str, selected_name: &mut String, width: f32) {
    let pool = tier_one::HeroPool::default_pool();
    let label = pool.get(selected_name).map_or_else(
        || selected_name.clone(),
        |h| format!("T{} {} {}/{}", h.tier, h.name, h.stats.power, h.stats.health),
    );
    let resp = ui.add_sized(
        [width, 28.],
        Button::new(RichText::new(label).size(12.)).truncate(),
    );
    egui::Popup::menu(&resp)
        .id(ui.make_persistent_id(id_salt))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(248.)
        .show(|ui| {
            let tier_filter = tier_filter_bar(ui, id_salt);
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt((id_salt, "scroll"))
                .max_height(280.)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        for hero in tier_one::roster() {
                            if tier_filter.is_some_and(|t| hero.tier != t) {
                                continue;
                            }
                            let fused = hero.to_fused();
                            let text = format!(
                                "T{} {}   {}/{}\n{}",
                                hero.tier,
                                hero.name,
                                hero.stats.power,
                                hero.stats.health,
                                ability(&fused)
                            );
                            if ui
                                .selectable_label(
                                    *selected_name == hero.name,
                                    RichText::new(text).size(11.),
                                )
                                .clicked()
                            {
                                *selected_name = hero.name.clone();
                                ui.close();
                            }
                        }
                    });
                });
        });
}

pub fn load_preset(index: usize, duel: &mut Duel, counts: &mut [usize; 2]) -> bool {
    let Some(preset) = PRESETS.get(index).copied() else {
        return false;
    };
    duel.reset_preview();
    duel.teams = preset.teams();
    duel.seed = preset.seed;
    *counts = preset.counts();
    true
}

fn preset_active(preset: BattlePreset, duel: &Duel, counts: [usize; 2]) -> bool {
    preset.counts() == counts && preset.seed == duel.seed && preset.teams() == duel.teams
}

pub fn opening_battle() -> (Duel, crate::field::Lineup) {
    let mut duel = Duel::default();
    let mut lineup = crate::field::Lineup::default();
    load_preset(0, &mut duel, &mut lineup.0);
    (duel, lineup)
}

fn adjacent(current: Option<usize>, next: bool) -> usize {
    let n = PRESETS.len();
    if next {
        (current.unwrap_or(n - 1) + 1) % n
    } else {
        (current.unwrap_or(0) + n - 1) % n
    }
}

fn battle_picker(ui: &mut Ui, current: Option<usize>, width: f32) -> Option<usize> {
    let mut selected = None;
    let arrow = 32.;
    if button(ui, "<", arrow, false) {
        selected = Some(adjacent(current, false));
    }
    let label = current.map_or("Custom", |i| PRESETS[i].name);
    let response = ui.add_sized(
        [width - 2. * (arrow + Controls::GAP), Controls::BUTTON],
        Button::new(
            RichText::new(label)
                .color(MINT)
                .size(if width < 160. { 11. } else { 14. }),
        )
        .truncate(),
    );
    if width >= 160. {
        let c = response.rect.right_center() - vec2(12., 0.);
        ui.painter().add(egui::Shape::line(
            vec![c + vec2(-3., -1.5), c + vec2(0., 1.5), c + vec2(3., -1.5)],
            egui::Stroke::new(1.3, MINT),
        ));
    }
    egui::Popup::menu(&response).width(206.).show(|ui| {
        ui.vertical(|ui| {
            ui.strong("Play a battle");
            for (i, battle) in PRESETS.iter().enumerate() {
                let [left, right] = battle.counts();
                let title = format!("{}    {}    {left}v{right}", i + 1, battle.name);
                let teams = battle.sides.map(|side| {
                    side.iter()
                        .map(|u| u.display_name())
                        .collect::<Vec<_>>()
                        .join(", ")
                });
                if ui
                    .selectable_label(current == Some(i), title)
                    .on_hover_text(teams.join("\n"))
                    .clicked()
                {
                    selected = Some(i);
                    ui.close();
                }
            }
        });
    });
    response.on_hover_text("Choose teams · keys 1-0 or left and right arrows");
    if button(ui, ">", arrow, false) {
        selected = Some(adjacent(current, true));
    }
    selected
}

fn picker(ui: &mut Ui, id_salt: &str, unit: &mut crate::duel::Unit, form: usize) {
    let label = unit
        .hero
        .as_ref()
        .map_or_else(
            || ["Lab", "Bloom", "Shards", "Ember", "Rays"][form].to_string(),
            FusedUnit::name,
        );
    let response = ui.add_sized(
        [60., 26.],
        Button::new(RichText::new(label).size(11.)).truncate(),
    );
    egui::Popup::menu(&response)
        .id(ui.make_persistent_id(id_salt))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(248.)
        .show(|ui| {
            let tier_filter = tier_filter_bar(ui, id_salt);
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt((id_salt, "scroll"))
                .max_height(280.)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        if tier_filter.is_none()
                            && ui
                                .selectable_label(unit.hero.is_none(), "Plain · no ability")
                                .clicked()
                        {
                            unit.hero = None;
                            ui.close();
                        }
                        for hero in tier_one::roster() {
                            if tier_filter.is_some_and(|t| hero.tier != t) {
                                continue;
                            }
                            let fused = hero.to_fused();
                            let text = format!(
                                "T{} {}   {}/{}\n{}",
                                hero.tier,
                                hero.name,
                                hero.stats.power,
                                hero.stats.health,
                                ability(&fused)
                            );
                            let selected = unit
                                .hero
                                .as_ref()
                                .is_some_and(|u| u.is_single_base() && u.primary_base() == hero.name);
                            if ui
                                .selectable_label(selected, RichText::new(text).size(11.))
                                .clicked()
                            {
                                unit.hero = Some(fused);
                                unit.stats = hero.stats;
                                ui.close();
                            }
                        }
                    });
                });
        });
    response.on_hover_text(
        unit.hero
            .as_ref()
            .map_or_else(|| "Choose hero".into(), ability_with_mappings),
    );
}

impl Sandbox {
    pub fn controls(
        &mut self,
        ctx: &egui::Context,
        d: &mut Duel,
        t: &mut StrikeTuning,
        counts: &mut [usize; 2],
        audio: &mut AudioEngine,
        lab: &mut Lab,
    ) {
        let screen = ctx.content_rect();
        let size = Vec2::new(screen.width(), screen.height());
        let keys = |key| !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(key));
        if keys(egui::Key::F4) {
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F4));
            audio.stop_all();
            d.reset_preview();
            self.edit = false;
            t.open = false;
            lab.open_expression();
            return;
        }
        if keys(egui::Key::G) {
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::G));
            audio.stop_all();
            d.reset_preview();
            self.edit = false;
            t.open = false;
            lab.open_gallery();
            return;
        }
        if keys(egui::Key::H) {
            self.hidden = !self.hidden;
        }
        if keys(egui::Key::M) {
            t.muted = !t.muted;
            if t.muted {
                audio.stop_all();
            }
        }
        if keys(egui::Key::I) {
            d.inspect_overlay = !d.inspect_overlay;
        }
        if keys(egui::Key::P) && d.active(t) {
            d.paused = !d.paused;
            if d.paused {
                audio.stop_all();
            }
        }
        if keys(egui::Key::Comma) {
            audio.stop_all();
            d.step_frame(-1, t, *counts);
        }
        if keys(egui::Key::Period) {
            audio.stop_all();
            d.step_frame(1, t, *counts);
        }
        if keys(egui::Key::OpenBracket) {
            audio.stop_all();
            d.step_beat(false, t, *counts);
        }
        if keys(egui::Key::CloseBracket) {
            audio.stop_all();
            d.step_beat(true, t, *counts);
        }
        let mut replay = keys(egui::Key::Space);
        let current = PRESETS.iter().position(|b| preset_active(*b, d, *counts));
        let mut play_battle = None;
        if !self.edit
            && !t.open
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| i.modifiers.is_none())
        {
            use egui::Key::*;
            play_battle = if keys(ArrowRight) {
                Some(adjacent(current, true))
            } else if keys(ArrowLeft) {
                Some(adjacent(current, false))
            } else {
                [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0]
                    .into_iter()
                    .position(keys)
            };
        }
        if self.hidden {
            self.edit = false;
            t.open = false;
            egui::Area::new("recover".into())
                .anchor(Align2::RIGHT_TOP, [-10., 10.])
                .show(ctx, |ui| {
                    if button(ui, "Show", 60., false) {
                        self.hidden = false;
                    }
                });
        } else {
            let stage = Field::stage_size(size, t.open || self.edit);
            let controls = Controls::new(stage);
            egui::Area::new("teams".into())
                .anchor(Align2::LEFT_TOP, [Controls::MARGIN; 2])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.;
                        for pair in [[1, 1], [1, 2], [2, 4], [5, 5]] {
                            let label = format!("{}v{}", pair[0], pair[1]);
                            if button(ui, &label, 42., *counts == pair) {
                                *counts = pair;
                                d.reset_preview();
                                audio.stop_all();
                            }
                        }
                        if button(ui, "Edit", 54., self.edit) {
                            self.edit = !self.edit;
                            t.open = false;
                            if self.edit {
                                d.reset_preview();
                                audio.stop_all();
                            }
                        }
                        self.enter_run |= button(ui, "Run", 50., false);
                    });
                });
            egui::Area::new("tools".into())
                .anchor(
                    Align2::RIGHT_TOP,
                    [stage.x - size.x - 10., controls.tools_y],
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.;
                        if button(ui, "Hide", 48., false) {
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                            self.hidden = true;
                            self.edit = false;
                            t.open = false;
                        }
                        let tip = if audio.unlocked() {
                            "Toggle sound (M)"
                        } else {
                            "Sound unlocks on first input"
                        };
                        if ui
                            .add_sized(
                                [62., Controls::BUTTON],
                                Button::new(if t.muted { "Muted" } else { "Sound" }),
                            )
                            .on_hover_text(tip)
                            .clicked()
                        {
                            t.muted = !t.muted;
                            if t.muted {
                                audio.stop_all();
                            } else {
                                audio.play(crate::audio::Cue::Click, t.weight, false, t.volume);
                            }
                            audio.sync_music(t.muted, t.music_muted, t.volume, t.music_volume, false);
                        }
                        if button(ui, "Tune", 54., t.open) {
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                            t.open = !t.open;
                            self.edit = false;
                        }
                        if ui
                            .add_sized(
                                [92., Controls::BUTTON],
                                Button::new(RichText::new("Visual lab").color(MINT)),
                            )
                            .clicked()
                        {
                            audio.stop_all();
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                            d.reset_preview();
                            self.edit = false;
                            t.open = false;
                            lab.open_expression();
                        }
                    });
                });
            let wrap = controls.wrap_presets;
            let small = !wrap && stage.x < 434.;
            let width = (stage.x - 24.).min(488.);
            let preset_width = if wrap {
                (width - 2. * Controls::GAP) / 3.
            } else if small {
                43.
            } else {
                60.
            };
            egui::Area::new("transport".into())
                .anchor(
                    Align2::CENTER_BOTTOM,
                    [
                        (stage.x - size.x) * 0.5,
                        stage.y - size.y - Controls::MARGIN,
                    ],
                )
                .show(ctx, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(Controls::GAP, Controls::GAP);
                    if small {
                        ui.spacing_mut().button_padding.x = 2.;
                    }
                    ui.horizontal(|ui| {
                        let (time, total) = d.position(t);
                        let fraction = if total > 0. { time / total } else { 0. };
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(width - 80., Controls::SEEK),
                            egui::Sense::click_and_drag(),
                        );
                        let y = rect.center().y;
                        let dot = pos2(rect.left() + rect.width() * fraction, y);
                        ui.painter().line_segment(
                            [rect.left_center(), rect.right_center()],
                            (3., Color32::from_gray(64)),
                        );
                        // Beat segment markers on the seek bar for instant choreography legibility.
                        if total > 0. {
                            for beat in d.beats(t) {
                                let x0 = rect.left() + rect.width() * (beat.start / total).clamp(0., 1.);
                                let x1 = rect.left() + rect.width() * (beat.end / total).clamp(0., 1.);
                                let col = match beat.kind {
                                    BeatKind::StrikeWindup
                                    | BeatKind::StrikeContact
                                    | BeatKind::StrikeRecoil => Color32::from_rgba_unmultiplied(255, 209, 127, 130),
                                    BeatKind::WaveCast { .. }
                                    | BeatKind::WaveFlight { .. }
                                    | BeatKind::WaveImpact { .. } => Color32::from_rgba_unmultiplied(96, 186, 255, 140),
                                    BeatKind::StatusTick => Color32::from_rgba_unmultiplied(139, 195, 74, 165),
                                    BeatKind::Fatigue { .. } => Color32::from_rgba_unmultiplied(229, 57, 53, 190),
                                    BeatKind::DeathDissolve => Color32::from_rgba_unmultiplied(255, 108, 88, 175),
                                    BeatKind::StepUp => Color32::from_rgba_unmultiplied(112, 226, 207, 130),
                                    BeatKind::Interval => Color32::from_rgba_unmultiplied(80, 86, 96, 90),
                                };
                                ui.painter().line_segment(
                                    [pos2(x0, y - 5.5), pos2(x1.max(x0 + 1.5), y - 5.5)],
                                    (2.0, col),
                                );
                            }
                        }
                        ui.painter()
                            .line_segment([rect.left_center(), dot], (3., MINT));
                        ui.painter().circle_filled(
                            dot,
                            if response.hovered() { 7. } else { 5. },
                            MINT,
                        );
                        if (response.clicked() || response.dragged())
                            && let Some(p) = response.interact_pointer_pos()
                        {
                            audio.stop_all();
                            d.seek((p.x - rect.left()) / rect.width(), t, *counts);
                        }
                        ui.label(
                            RichText::new(if total == 0. {
                                "Seek".into()
                            } else {
                                format!("{time:.1} / {total:.1}s")
                            })
                            .size(11.)
                            .color(DIM),
                        );
                    });
                    let mut choice = None;
                    let has_heroes = d.teams.iter().flatten().any(|unit| unit.hero.is_some());
                    let mut presets = |ui: &mut Ui| {
                        if has_heroes {
                            let space = 3. * preset_width + 2. * Controls::GAP;
                            if let Some(i) = battle_picker(ui, current, space) {
                                play_battle = Some(i);
                            }
                            return;
                        }
                        for (label, action) in [
                            ("Equal", Action::Equal),
                            ("+1 HP", Action::Boost),
                            ("Swap", Action::Swap),
                        ] {
                            if button(ui, label, preset_width, false) {
                                choice = Some(action);
                            }
                        }
                    };
                    if wrap {
                        ui.horizontal(&mut presets);
                    }
                    ui.horizontal(|ui| {
                        if !wrap {
                            presets(ui);
                        }
                        let remaining = if wrap {
                            width
                        } else {
                            width - 3. * (preset_width + Controls::GAP)
                        };
                        let available = remaining - 2. * Controls::GAP;
                        let speed_width = (available * 0.26).max(43.);
                        let play_width = (available - speed_width) * 0.52;
                        let pause_width = available - play_width - speed_width;
                        let label = if d.played { "Replay" } else { "Start" };
                        replay |= ui
                            .add_sized(
                                [play_width, Controls::PLAY],
                                Button::new(RichText::new(label).strong().color(Color32::BLACK))
                                    .fill(MINT),
                            )
                            .clicked();
                        let pause = if d.paused { "Resume" } else { "Pause" };
                        if ui
                            .add_enabled(
                                d.active(t),
                                Button::new(pause).min_size(vec2(pause_width, Controls::PLAY)),
                            )
                            .clicked()
                        {
                            d.paused = !d.paused;
                            if d.paused {
                                audio.stop_all();
                            }
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        }
                        if button(ui, &format!("{}×", d.speed), speed_width, false) {
                            let index = SPEEDS.iter().position(|v| *v == d.speed).unwrap();
                            d.speed = SPEEDS[(index + 1) % SPEEDS.len()];
                            audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                        }
                    });
                    if let Some(action) = choice {
                        d.reset_preview();
                        d.apply(action, *counts, t);
                        audio.stop_all();
                        audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                    }
                });
        }
        if let Some(i) = play_battle {
            audio.stop_all();
            load_preset(i, d, counts);
            replay = true;
        }
        if replay {
            audio.unlock();
            audio.stop_for_replay();
            if let Some(cue) = d.apply(Action::Play, *counts, t) {
                audio.play(cue, t.weight, t.muted, t.volume);
            }
        }
    }

    pub fn editor(
        &mut self,
        ui: &mut Ui,
        d: &mut Duel,
        t: &mut StrikeTuning,
        counts: &mut [usize; 2],
        audio: &mut AudioEngine,
    ) {
        ui.spacing_mut().item_spacing = vec2(4., 5.);
        ui.horizontal(|ui| {
            ui.strong(RichText::new("Battle setup").color(MINT).size(16.));
            if ui.button("Reset teams").clicked() {
                load_preset(0, d, counts);
                audio.stop_all();
                audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
            }
            if ui.button("Done").clicked() {
                audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                self.edit = false;
                self.fuse.open = false;
            }
            let fuse_btn = Button::new(RichText::new("Fuse").color(if self.fuse.open {
                MINT
            } else {
                Color32::from_rgb(228, 234, 242)
            }))
            .selected(self.fuse.open);
            if ui
                .add(fuse_btn)
                .on_hover_text("Combine two heroes using the 6 legal 2024 fusion options")
                .clicked()
            {
                audio.play(crate::audio::Cue::Click, t.weight, t.muted, t.volume);
                self.fuse.open = !self.fuse.open;
                self.fuse.status.clear();
            }
        });
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.fuse.open {
                    self.fuse_editor(ui, d, t, counts, audio);
                    return;
                }
                let previous = (d.teams.clone(), *counts, d.seed);
                ui.horizontal(|ui| {
                    if ui
                        .button("Plain duel")
                        .on_hover_text("Original 1 HP test without abilities")
                        .clicked()
                    {
                        d.teams = opening();
                        *counts = [1, 1];
                        d.seed = 0;
                    }
                    ui.colored_label(POWER, "Power");
                    ui.colored_label(HEALTH, "Health");
                    ui.label("Move");
                    if ui
                        .button("Reroll")
                        .on_hover_text("Change random picks for this setup")
                        .clicked()
                    {
                        d.seed = d.seed.wrapping_add(0x9e3779b9);
                    }
                });
                for (side, count) in counts.iter_mut().enumerate() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.add_sized([48., 28.], egui::Label::new(["Left", "Right"][side]));
                        for n in 1..=CAPACITY {
                            if button(ui, &n.to_string(), 32., *count == n) {
                                *count = n;
                            }
                        }
                    });
                    let team = &mut d.teams[side];
                    for rank in 0..*count {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.;
                            let unit = &mut team[rank];
                            let form = if side == 1 && unit.art > 0 {
                                CAPACITY - unit.art
                            } else {
                                unit.art
                            };
                            let picker_id = format!("hero_picker_{side}_{rank}");
                            picker(ui, &picker_id, unit, form);
                            stepper(ui, &mut unit.stats.power, POWER);
                            ui.add_space(4.);
                            stepper(ui, &mut unit.stats.health, HEALTH);
                            if ui
                                .add_enabled(rank > 0, Button::new("Up").min_size(vec2(26., 26.)))
                                .clicked()
                            {
                                team.swap(rank, rank - 1);
                            }
                            if ui
                                .add_enabled(
                                    rank + 1 < *count,
                                    Button::new("Down").min_size(vec2(36., 26.)),
                                )
                                .clicked()
                            {
                                team.swap(rank, rank + 1);
                            }
                        });
                    }
                }
                if previous.0 != d.teams || previous.1 != *counts || previous.2 != d.seed {
                    d.reset_preview();
                    audio.stop_all();
                    self.message.clear();
                }
                ui.separator();
                ui.colored_label(MINT, "Saved battles · this session");
                ui.horizontal(|ui| {
                    for i in 0..self.slots.len() {
                        let label = if self.slots[i].is_some() {
                            format!("{} •", i + 1)
                        } else {
                            (i + 1).to_string()
                        };
                        if button(ui, &label, 36., self.slot == i) {
                            self.slot = i;
                            self.message.clear();
                        }
                    }
                    if button(ui, "Save", 54., false) {
                        let setup = Setup::capture(d, t, *counts);
                        self.code = serde_json::to_string(&setup).unwrap();
                        self.slots[self.slot] = Some(setup);
                        self.message = format!("Saved in slot {}", self.slot + 1);
                    }
                    if ui
                        .add_enabled(
                            self.slots[self.slot].is_some(),
                            Button::new("Load").min_size(vec2(54., 32.)),
                        )
                        .clicked()
                    {
                        let setup = self.slots[self.slot].as_ref().unwrap();
                        setup.restore(d, t, counts);
                        self.code = serde_json::to_string(setup).unwrap();
                        audio.stop_all();
                        self.message = format!("Loaded slot {}", self.slot + 1);
                    }
                });
                ui.label("Save, then copy this code to keep it.");
                ui.horizontal(|ui| {
                    let output = egui::TextEdit::singleline(&mut self.code)
                        .desired_width(174.)
                        .hint_text("Paste setup code")
                        .show(ui);
                    #[cfg(target_arch = "wasm32")]
                    if output.response.has_focus() {
                        let selection = output
                            .cursor_range
                            .map(|c| c.as_sorted_char_range())
                            .unwrap_or_default();
                        crate::lab::web_selection(
                            &self
                                .code
                                .chars()
                                .skip(selection.start)
                                .take(selection.len())
                                .collect::<String>(),
                        );
                    }
                    #[cfg(target_arch = "wasm32")]
                    if output.response.lost_focus() {
                        crate::lab::web_selection("");
                    }
                    if output.response.changed() {
                        self.message.clear();
                    }
                    if ui.button("Import").clicked() {
                        if let Some(setup) = Setup::decode(&self.code) {
                            setup.restore(d, t, counts);
                            audio.stop_all();
                            self.message = "Imported battle".into();
                        } else {
                            self.message = "Invalid setup code".into();
                        }
                    }
                });
                ui.colored_label(DIM, &self.message);
            });
    }

    fn fuse_editor(
        &mut self,
        ui: &mut Ui,
        d: &mut Duel,
        t: &mut StrikeTuning,
        counts: &mut [usize; 2],
        audio: &mut AudioEngine,
    ) {
        let pool = tier_one::HeroPool::default_pool();
        let avail_w = ui.available_width().max(240.);
        let picker_w = ((avail_w - 42.) * 0.5).clamp(96., 155.);

        ui.horizontal(|ui| {
            fuse_parent_picker(ui, "fuse_parent_a", &mut self.fuse.parent_a, picker_w);
            if ui
                .add_sized([28., 28.], Button::new("↔"))
                .on_hover_text("Swap Parent A and Parent B")
                .clicked()
            {
                std::mem::swap(&mut self.fuse.parent_a, &mut self.fuse.parent_b);
            }
            fuse_parent_picker(ui, "fuse_parent_b", &mut self.fuse.parent_b, picker_w);
        });

        for (tag, name) in [("A", &self.fuse.parent_a), ("B", &self.fuse.parent_b)] {
            if let Some(hero) = pool.get(name) {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{tag}: {} {}/{} · {} · {} · {}",
                            hero.name,
                            hero.stats.power,
                            hero.stats.health,
                            hero.trigger.name(),
                            hero.target.name(),
                            hero.effect
                        ))
                        .size(10.5)
                        .color(DIM),
                    )
                    .wrap(),
                );
            }
        }

        let Some(options) = self.fuse.options() else {
            ui.colored_label(HEALTH, "Select two valid heroes to fuse.");
            return;
        };

        let sample = &options[0].unit;
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(
                RichText::new(format!(
                    "6 fusion options · {} ({}/{})",
                    sample.name(),
                    sample.pwr,
                    sample.hp
                ))
                .size(12.5)
                .color(MINT),
            );
        });

        for (idx, opt) in options.iter().enumerate() {
            let selected = self.fuse.choice_index == idx;
            let fill = if selected {
                Color32::from_rgb(30, 44, 54)
            } else {
                Color32::from_rgb(24, 29, 37)
            };
            let stroke = if selected {
                egui::Stroke::new(1.5, MINT)
            } else {
                egui::Stroke::new(1.0, Color32::from_rgb(48, 56, 68))
            };
            let frame_resp = egui::Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(4.0)
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.set_width((avail_w - 14.).max(220.));
                    ui.horizontal(|ui| {
                        let title = format!(
                            "{}. {}",
                            idx + 1,
                            combined_axis_tag(opt.choice)
                        );
                        if ui
                            .selectable_label(
                                selected,
                                RichText::new(title).size(12.).strong().color(if selected {
                                    MINT
                                } else {
                                    Color32::from_rgb(232, 238, 246)
                                }),
                            )
                            .clicked()
                        {
                            self.fuse.choice_index = idx;
                        }
                    });
                    ui.label(
                        RichText::new(opt.unit.ability_summary())
                            .size(11.5)
                            .color(Color32::from_rgb(218, 226, 236)),
                    );
                    for m in &opt.mappings {
                        let (line, color) = if m.has_live_effect {
                            (
                                format!(
                                    "  {} + {} -> {}",
                                    m.trigger_name, m.target_name, m.recipient
                                ),
                                Color32::from_rgb(148, 224, 210),
                            )
                        } else {
                            (
                                format!(
                                    "  {} + {} -> {} (no-op)",
                                    m.trigger_name, m.target_name, m.recipient
                                ),
                                AMBER,
                            )
                        };
                        ui.add(egui::Label::new(RichText::new(line).size(11.).color(color)).wrap());
                    }
                });
            if frame_resp.response.interact(egui::Sense::click()).clicked() {
                self.fuse.choice_index = idx;
            }
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Team").size(12.).color(DIM));
            for (side, label) in [(0, "Left"), (1, "Right")] {
                if ui
                    .add_sized(
                        [54., 26.],
                        Button::new(label).selected(self.fuse.target_side == side),
                    )
                    .clicked()
                {
                    self.fuse.target_side = side;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Slot").size(12.).color(DIM));
            for slot in 0..CAPACITY {
                let label = format!("{}{}", ["L", "R"][self.fuse.target_side], slot + 1);
                if ui
                    .add_sized(
                        [38., 26.],
                        Button::new(label).selected(self.fuse.target_slot == slot),
                    )
                    .clicked()
                {
                    self.fuse.target_slot = slot;
                }
            }
        });
        let cur_name = d.teams[self.fuse.target_side][self.fuse.target_slot].display_name();
        let active_tag = if self.fuse.target_slot < counts[self.fuse.target_side] {
            format!("Replaces {}{}: {cur_name}", ["L", "R"][self.fuse.target_side], self.fuse.target_slot + 1)
        } else {
            format!(
                "Expands {} to {} (slot {})",
                ["Left", "Right"][self.fuse.target_side],
                self.fuse.target_slot + 1,
                self.fuse.target_slot + 1
            )
        };
        ui.label(RichText::new(active_tag).size(11.).color(DIM));

        ui.horizontal(|ui| {
            if ui
                .add_sized(
                    [116., 30.],
                    Button::new(
                        RichText::new("Fuse & place")
                            .strong()
                            .color(Color32::BLACK),
                    )
                    .fill(MINT),
                )
                .clicked()
            {
                audio.unlock();
                audio.stop_all();
                if self.fuse.place_selected(d, counts).is_some() {
                    audio.play(crate::audio::Cue::Merge, t.weight, t.muted, t.volume);
                }
            }
            if ui
                .add_sized([78., 30.], Button::new("Fight now"))
                .clicked()
            {
                audio.unlock();
                audio.stop_for_replay();
                self.edit = false;
                self.fuse.open = false;
                if let Some(cue) = d.apply(Action::Play, *counts, t) {
                    audio.play(cue, t.weight, t.muted, t.volume);
                }
            }
            if ui.add_sized([54., 30.], Button::new("Teams")).clicked() {
                self.fuse.open = false;
            }
        });
        if !self.fuse.status.is_empty() {
            ui.colored_label(MINT, &self.fuse.status);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn setup_round_trip_restores_team_order_tuning_and_options_at_rest() {
        let mut d = Duel::default();
        d.teams[0].swap(0, 3);
        d.teams[1][1].stats.power = 9;
        d.speed = 0.25;
        let mut t = StrikeTuning {
            weight: 2.1,
            muted: true,
            loop_replay: false,
            volume: 0.4,
            ..StrikeTuning::default()
        };
        let mut counts = [5, 2];
        d.replay_now(counts);
        d.advance(3., &t, counts);
        let setup = Setup::capture(&d, &t, counts);
        let code = serde_json::to_string(&setup).unwrap();
        let restored = Setup::decode(&code).unwrap();
        t = StrikeTuning::default();
        counts = [1, 1];
        d.teams = opening();
        restored.restore(&mut d, &mut t, &mut counts);
        assert_eq!(Setup::capture(&d, &t, counts), setup);
        assert!(!d.active(&t));
        assert_eq!(d.front(0), 0);
        assert_eq!(d.visible(&t)[0], opening()[0][3].stats);
        let invalid =
            |bad: &Setup| assert!(Setup::decode(&serde_json::to_string(bad).unwrap()).is_none());
        let mut bad = setup.clone();
        bad.teams[0][0].stats.power = 0;
        invalid(&bad);
        invalid(&Setup {
            counts: [0, 1],
            ..setup.clone()
        });
        invalid(&Setup { speed: 0., ..setup });
        assert!(Setup::decode("bad").is_none());
    }

    #[test]
    fn old_codes_and_seeded_hero_teams_round_trip_without_ability_overrides() {
        let t = StrikeTuning::default();
        let mut d = Duel::default();
        let plain = Setup::capture(&d, &t, [1, 1]);
        let mut legacy = serde_json::to_value(&plain).unwrap();
        legacy.as_object_mut().unwrap().remove("seed");
        assert_eq!(Setup::decode(&legacy.to_string()), Some(plain));
        d.teams = PRESETS[0].teams();
        d.seed = 512;
        d.teams[0][0].stats.health = 9;
        let setup = Setup::capture(&d, &t, [5, 5]);
        let code = serde_json::to_string(&setup).unwrap();
        assert_eq!(Setup::decode(&code), Some(setup));
        assert!(Setup::decode(&code.replace("Cursed", "Unknown")).is_none());
        for hero in tier_one::roster() {
            if hero.tier == 1 {
                assert!(
                    d.teams
                        .iter()
                        .flatten()
                        .any(|u| u.hero.as_ref().is_some_and(|h| h.primary_base() == hero.name))
                );
            }
            assert!(crate::lab::visual_index(hero.visual_name()).is_some());
        }
        // Fused-unit preset also round-trips cleanly without accepting arbitrary ability overrides.
        d.teams = PRESETS[6].teams();
        let fused_setup = Setup::capture(&d, &t, PRESETS[6].counts());
        let fused_code = serde_json::to_string(&fused_setup).unwrap();
        assert_eq!(Setup::decode(&fused_code), Some(fused_setup));
        assert!(Setup::decode(&fused_code.replace("Syren", "Unknown")).is_none());
    }

    #[test]
    fn missile_cast_and_flight_precede_damage_and_retaliation() {
        let t = StrikeTuning::default();
        let mut d = Duel::default();
        let mut counts = [1, 1];
        load_preset(3, &mut d, &mut counts);
        d.replay_with_tuning(counts, &t);
        let beats = d.beats(&t);
        let w0_cast = beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveCast { wave: 0 })
            .unwrap();
        let w0_flight = beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveFlight { wave: 0 })
            .unwrap();
        let w0_impact = beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveImpact { wave: 0 })
            .unwrap();

        // Advance into Wave 0 cast: Hypnotist STILL has 2 HP!
        d.advance(w0_cast.focus, &t, counts);
        assert_eq!(d.visible(&t)[1].health, 2, "cast precedes HP drop");
        assert_eq!(d.state(0, 1, &t).unwrap().stats().health, 1);

        // Advance into Wave 0 flight: projectile launches (RemoteAttack) and flies before HP drop!
        let (now, _) = d.position(&t);
        let flight_cues = d.advance(w0_flight.focus - now, &t, counts);
        assert_eq!(flight_cues, [crate::audio::Cue::RemoteAttack]);
        assert_eq!(d.visible(&t)[1].health, 2, "flight precedes HP drop");
        assert!(!d.active_curves(&t).is_empty(), "curves must fly before impact");

        // Advance across impact: FaceHit (missile), Buff (Vitality), and Status (Weakness) fire together!
        let (before_hit, total) = d.position(&t);
        let cues = d.advance(w0_impact.focus - before_hit, &t, counts);
        assert_eq!(
            cues,
            [
                crate::audio::Cue::FaceHit,
                crate::audio::Cue::Buff,
                crate::audio::Cue::Status,
            ]
        );
        assert_eq!(d.visible(&t)[1].health, 0);
        assert_eq!(d.state(0, 1, &t).unwrap().stats().health, 1, "return missile waits");

        // Seeking back restores 2 HP silently.
        d.seek(before_hit / total, &t, counts);
        assert_eq!(d.visible(&t)[1].health, 2);
    }

    #[test]
    fn original_approach_round_trips_and_missile_waves_seek_silently() {
        use crate::{audio::Cue, playback::StrikePreset};
        let t = StrikeTuning::from_preset(StrikePreset::Original);
        let mut d = Duel::default();
        let mut counts = [1, 1];
        load_preset(3, &mut d, &mut counts);
        let setup = Setup::capture(&d, &t, counts);
        assert!(Setup::decode(&serde_json::to_string(&setup).unwrap()).is_some());
        d.replay_with_tuning(counts, &t);
        assert_eq!(t.contact_time(), 0.2);
        assert!(d.advance(0.1, &t, counts).is_empty());
        for side in 0..2 {
            let sample = d.unit_sample(side, 0, counts, &t);
            assert!(
                (sample.front_distance.unwrap() - (1. + (crate::playback::HOME - 1.) / 16.)).abs()
                    < 1e-5
            );
            assert_eq!(sample.rotation, 0.);
        }
        let beats = d.beats(&t);
        let w0_impact = beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveImpact { wave: 0 })
            .unwrap();
        let first = d.advance(w0_impact.focus - 0.1, &t, counts);
        assert_eq!(
            first,
            [
                Cue::Impact { survived: true },
                Cue::Pain,
                Cue::RemoteAttack,
                Cue::FaceHit,
                Cue::Buff,
                Cue::Status
            ]
        );
        let caster = d.reaction_detail(tier_one::Slot(0, 1), &t).unwrap();
        assert!(caster.contains("Magic Missile 2 on R1 Hypnotist"));
        assert!(!caster.contains("Weakness"));
        assert!(d.reaction_detail(tier_one::Slot(1, 1), &t).is_none());

        let (at, total) = d.position(&t);
        let w1_impact = beats
            .iter()
            .find(|b| b.round == 0 && b.kind == BeatKind::WaveImpact { wave: 1 })
            .unwrap();
        let mid_cues = d.advance(w1_impact.focus - at, &t, counts);
        assert!(mid_cues.contains(&Cue::Death { double: true }));
        assert!(mid_cues.contains(&Cue::RemoteAttack));
        assert!(mid_cues.contains(&Cue::FaceHit));
        assert!(mid_cues.contains(&Cue::Buff));

        d.seek(at / total, &t, counts);
        assert_eq!(d.active_wave(&t).unwrap().0, 0);
        d.paused = false;
        assert!(d.advance(0.01, &t, counts).is_empty());
    }

    #[test]
    fn replay_and_seek_agree_on_waves_compaction_and_verdict() {
        let counts = [5, 5];
        let mut d = Duel::default();
        d.teams = PRESETS[0].teams();
        let t = StrikeTuning {
            loop_replay: false,
            ..Default::default()
        };
        d.replay_with_tuning(counts, &t);
        let total = d.position(&t).1;
        let cues = d.advance(t.contact_time() + 0.01, &t, counts);
        assert_eq!(cues, [crate::audio::Cue::Impact { survived: true }]);
        assert_eq!(d.visible(&t).map(|u| u.health), [0, 2]);
        assert!(d.reaction_detail(tier_one::Slot(1, 0), &t).is_none());
        let mut seeker = Duel::default();
        seeker.teams = d.teams.clone();
        for i in 0..=120 {
            let at = i as f32 / 120.;
            d.replay_with_tuning(counts, &t);
            d.advance(total * at, &t, counts);
            seeker.seek(at, &t, counts);
            assert_eq!(d.visible(&t), seeker.visible(&t));
            assert_eq!(
                d.reaction_detail(tier_one::Slot(1, 0), &t),
                seeker.reaction_detail(tier_one::Slot(1, 0), &t)
            );
            for side in 0..2 {
                for slot in 0..5 {
                    assert_eq!(d.state(side, slot, &t), seeker.state(side, slot, &t));
                }
            }
        }
        assert!(!d.running(&t));
        assert!(!d.title(&t).is_empty());
    }

    #[test]
    fn opening_and_every_preset_use_only_real_heroes_even_when_expanded() {
        let (mut d, mut lineup) = opening_battle();
        assert_eq!(lineup.0, [5, 5]);
        assert!(preset_active(PRESETS[0], &d, lineup.0));
        assert!(!d.played);
        for (i, _battle) in PRESETS.iter().enumerate() {
            load_preset(i, &mut d, &mut lineup.0);
            assert_eq!(
                PRESETS.iter().position(|b| preset_active(*b, &d, lineup.0)),
                Some(i)
            );
            assert!(
                d.teams
                    .iter()
                    .flatten()
                    .all(|u| u.hero.as_ref().is_some_and(|h| h.stats() == u.stats))
            );
            let rounds = tier_one::simulate(&d.teams, lineup.0, d.seed);
            assert!(!rounds.last().unwrap().stalled);
            assert_eq!(adjacent(Some(adjacent(Some(i), true)), false), i);
            d.replay_now(lineup.0);
            d.seek(0.5, &StrikeTuning::default(), lineup.0);
        }
        assert_eq!(adjacent(Some(PRESETS.len() - 1), true), 0);
        assert_eq!(adjacent(Some(0), false), PRESETS.len() - 1);
    }

    #[test]
    fn named_battles_demonstrate_their_interactions() {
        use tier_one::Effect::*;
        let [
            all,
            duel,
            shields,
            missiles,
            back_line,
            amnesia,
            fusion,
            summons,
            multi_target,
            tier2_fusions,
            timed_statuses,
            copy_ritual,
        ] = PRESETS.map(|b| tier_one::simulate(&b.teams(), b.counts(), b.seed));
        assert_eq!(all[0].waves.len(), 2);
        assert_eq!(duel[0].after()[0][0].status.strength, 1);
        assert_eq!(duel[0].after()[0][0].status.expose, 1);
        assert_eq!(shields[0].after()[0][1].status.shield, 1);
        assert_eq!(shields[1].outcome.damage[0], 1);
        assert_eq!(missiles[0].waves.len(), 3);
        assert!(
            missiles[0].waves[1]
                .reactions
                .iter()
                .any(|r| r.effect == MagicMissile(2))
        );
        assert_eq!(back_line[0].after()[1][1].stats().health, 0);
        assert_eq!(back_line[0].after()[1][0].status.shield, 1);
        assert!(amnesia.iter().any(|r| r.struck[1][1].status.strength == 1
            && r.after()[1][1].status.strength == 1
            && r.waves[0].reactions.iter().any(|r| r.effect == Amnesia(1))));
        // Fusion preset: Syren+Cursed applies Weakness 2 twice (FrontEnemy + Caster) while
        // Fighter+Prepper gains both Strength 1 and Vitality 1 on AfterStrike!
        assert_eq!(fusion[0].waves[0].after[1][0].status.weakness, 6);
        assert_eq!(fusion[0].waves[0].after[1][0].status.strength, 1);
        assert_eq!(fusion[0].waves[0].after[1][0].status.vitality, 1);
        // Summons preset: Victim dies and summons Guardian Angel, triggering AllySummon/EnemySummon waves.
        assert!(
            summons
                .iter()
                .flat_map(|r| &r.waves)
                .any(|w| !w.summoned.is_empty()),
            "summons preset must create combat summons"
        );
        // Multi-target preset: exercises Thorns, TwoRandomEnemies, AllEnemies/AllAllies/AllUnits, StatusReceived.
        assert!(
            multi_target
                .iter()
                .flat_map(|r| &r.waves)
                .flat_map(|w| &w.reactions)
                .any(|rx| matches!(rx.effect, Thorns(_) | Mend(_) | Blessing(_))),
            "multi-target preset must fire Tier 2+ multi-target/status reactions"
        );
        // Tier 2+ fused chains preset: fires fused Tier 2+ reactions and terminates cleanly.
        assert!(!tier2_fusions.last().unwrap().stalled);
        assert!(
            tier2_fusions
                .iter()
                .flat_map(|r| &r.waves)
                .flat_map(|w| &w.reactions)
                .any(|rx| matches!(rx.effect, Growth(_) | Charge(_) | Petrify(_) | SummonGuardianAngel(_))),
            "tier2-fusions preset must fire Tier 2+ fused effects"
        );
        // Plague & Doom preset: fires timed statuses and summons without stalling.
        assert!(!timed_statuses.last().unwrap().stalled);
        assert!(
            timed_statuses
                .iter()
                .flat_map(|r| &r.waves)
                .flat_map(|w| &w.reactions)
                .any(|rx| matches!(rx.effect, Plague(_) | Doom(_) | SummonTreant(_) | SummonTreantCapped { .. })),
            "timed-statuses preset must fire Plague/Doom/Treant effects"
        );
        // Copy & Ritual preset: exercises FullCopy, Ritual, Betray, and ability reactions cleanly.
        assert!(!copy_ritual.last().unwrap().stalled);
        assert!(
            copy_ritual
                .iter()
                .flat_map(|r| &r.waves)
                .flat_map(|w| &w.reactions)
                .any(|rx| matches!(rx.effect, FullCopy | Ritual | Betray)),
            "copy-ritual preset must fire FullCopy/Ritual/Betray"
        );
    }

    #[test]
    fn fuse_draft_previews_all_six_options_and_places_into_either_team() {
        let mut draft = FuseDraft {
            open: true,
            parent_a: "Sensor".into(),
            parent_b: "Cursed".into(),
            choice_index: 0,
            target_side: 1,
            target_slot: 3,
            status: String::new(),
        };
        let options = draft.options().expect("valid parents produce 6 options");
        assert_eq!(options.len(), 6);
        // Option 0: Combine Triggers (After Strike + Death) · Sensor's Target (Trigger Target) · Cursed's Effect (Weakness 2)
        // After Strike + Trigger Target => Opponent just struck (live)
        // Death + Trigger Target => Self (fallen, no-op for non-summon Weakness!)
        let opt0 = &options[0];
        assert_eq!(opt0.mappings.len(), 2);
        assert!(opt0.mappings[0].has_live_effect);
        assert_eq!(opt0.mappings[0].recipient, "Opponent just struck");
        assert!(!opt0.mappings[1].has_live_effect);
        assert!(opt0.mappings[1].recipient_is_fallen);

        let (mut d, mut lineup) = opening_battle();
        lineup.0 = [1, 1];
        let placed = draft
            .place_selected(&mut d, &mut lineup.0)
            .expect("places fused unit");
        assert_eq!(lineup.0, [1, 4], "placing into R4 expands Right count to 4");
        assert_eq!(d.teams[1][3].hero.as_ref(), Some(&placed));
        assert_eq!(d.teams[1][3].stats, placed.stats());
        assert!(draft.status.contains("Sensor+Cursed"));
        assert!(draft.status.contains("R4"));

        // Placed fused unit round-trips through Setup and simulates/scrubs cleanly.
        let t = StrikeTuning::default();
        let setup = Setup::capture(&d, &t, lineup.0);
        let code = serde_json::to_string(&setup).unwrap();
        assert_eq!(Setup::decode(&code), Some(setup));
        d.replay_with_tuning(lineup.0, &t);
        d.seek(0.5, &t, lineup.0);
        assert!(d.position(&t).1 > 0.0);
    }
}
