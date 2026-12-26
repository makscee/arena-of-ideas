mod battle;
mod captions;
mod card;
mod checkpoint;
mod fusion;
mod graph;
mod model;
mod ordinary;
mod pace;
mod read;
mod rules;
mod scale;
mod shop;
mod theme;

use arena::{
    battle_curves::{BattleCurveMaterial, CurveSlot, setup_curve_pool, sync_ribbons},
    expression,
    hero_visual::visual_linear,
    spirit_render::{Spirit, ensure_fallback_spirit_shader, ensure_tinted_hero_shader},
};
use arena_core::{constellation::SourceId, director::srgb_to_linear, tier_one::Slot};
use bevy::{prelude::*, sprite_render::Material2dPlugin};
use bevy_egui::egui::{CentralPanel, Frame, Key, Pos2, Rect};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use model::{Fixture, Run, Screen};
use theme::{AssetCache, Probe, tokens};

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
unsafe extern "C" {
    fn arenaReviewScenario() -> String;
    fn arenaReviewReducedMotion() -> bool;
    fn arenaReviewPointers() -> String;
    fn arenaReviewLoad() -> String;
    fn arenaReviewFrame(frame: &str, save: &str);
    fn arenaReviewCheckpoint(save: &str);
}

#[derive(Clone, Debug)]
pub struct DragState {
    pub key: String,
    pub from_board_idx: Option<usize>,
    pub start_pos: Pos2,
    pub current_pos: Pos2,
    pub active: bool,
    pub is_touch: bool,
}

#[derive(Resource, Default)]
pub struct ReviewCounters {
    pub app_frames: u64,
    pub pointer_releases: u64,
    pub key_presses: u64,
}

#[derive(Component)]
struct MainCamera;

#[derive(Component, Clone, Copy)]
struct BattleSpirit {
    slot: Slot,
    source_id: SourceId,
    hero_name: &'static str,
}

#[derive(Resource)]
pub struct Session {
    pub ordinary: Option<ordinary::Host>,
    pub inspection: card::Inspection,
    pub shop_inspect: Option<SourceId>,
    pub scale_inspect: bool,
    pub scale_houses: bool,
    pub tuning: serde_json::Value,
    pub workspace: Option<fusion::Workspace>,
    pub fusion_review: Option<fusion::review::Review>,
    pub portraits: Vec<(SourceId, Pos2, f32, f32)>,
    pub tune: bool,
    pub muted: bool,
    pub volume: f32,
    pub f: Fixture,
    pub run: Run,
    pub battle: battle::BattleEngine,
    pub battle_exit: bool,
    pub record_case: bool,
    pub battle_time: f32,
    pub battle_speed: f32,
    pub battle_inspect: Option<battle::InspectTarget>,
    pub battle_inspect_pinned: bool,
    pub battle_was_playing_before_inspect: bool,
    pub battle_inspect_rect: Option<Rect>,
    pub credits_open: bool,
    pub scale_sizes_tab: bool,
    pub reduced_motion: bool,
    pub playing: bool,
    pub assets: AssetCache,
}

impl Session {
    pub fn new(scenario: &str, save: &str) -> Self {
        let tuning = tokens::defaults();
        tokens::install(&tuning);
        let f = if scenario == "crowd" {
            Fixture::scenario(true)
        } else {
            Fixture::load()
        };
        let fusion_review = fusion::review::Review::new(scenario, &f);
        let ordinary = scenario
            .strip_prefix("run-")
            .and_then(|seed| seed.parse().ok())
            .map(|seed| ordinary::Host::open(seed, save));
        let (position, save) = checkpoint::split(save);
        let run = if ordinary.is_some() || fusion_review.is_some() {
            Run::fresh(&f)
        } else {
            Run::restore(&f, scenario, save)
        };
        let battle = battle::BattleEngine::compile(&f);
        let unplayed_crowd = f.crowd && run.save(&f) != save;
        let battle_time = if run.screen == Screen::Battle && !unplayed_crowd {
            battle.beat_focus_time(run.beat)
        } else {
            0.0
        };
        #[cfg(target_arch = "wasm32")]
        let reduced_motion = arenaReviewReducedMotion();
        #[cfg(not(target_arch = "wasm32"))]
        let reduced_motion = false;
        let mut session = Self {
            battle_exit: false,
            record_case: false,
            ordinary,
            f,
            run,
            battle,
            inspection: Default::default(),
            shop_inspect: None,
            scale_inspect: false,
            scale_houses: scenario == "houses",
            volume: tuning["audio"]["volume"].as_f64().unwrap() as f32,
            tuning,
            workspace: None,
            fusion_review,
            portraits: Vec::new(),
            tune: false,
            muted: false,

            battle_time,
            battle_speed: 1.0,
            battle_inspect: None,
            battle_inspect_pinned: false,
            battle_was_playing_before_inspect: false,
            battle_inspect_rect: None,
            credits_open: false,
            scale_sizes_tab: false,
            reduced_motion,
            playing: false,
            assets: AssetCache::default(),
        };
        if let Some(case) = scenario.strip_prefix("record-")
            && let Some(record) = arena_core::constellation::showcase::record(case)
        {
            let beat =
                serde_json::from_str::<(u8, u64, arena_core::constellation::ReplayId, Run)>(save)
                    .ok()
                    .filter(|(version, seed, id, _)| {
                        *version == model::CHECKPOINT_VERSION
                            && *seed == record.report().replay.seed
                            && *id == record.report().replay.id
                    })
                    .map(|(_, _, _, r)| r.beat);
            session.open_record(&record, true, beat);
            session.record_case = true;
            session.playing = false;
        }
        // An invalid or foreign checkpoint falls back to the scenario start.
        // Never apply its time to the fallback fight.
        if let Some(at) = position
            && session.run.screen == Screen::Battle
            && session.run.save(&session.f) == save
        {
            session.pause_at(at);
        }
        session
    }

    /// The host owns Run, persistence and settlement. Neither opening nor
    /// replaying a record applies a shop action.
    pub fn open_record(
        &mut self,
        record: &arena_core::constellation::run::Record,
        replay: bool,
        resume: Option<usize>,
    ) {
        use arena_core::constellation::playback;
        self.clear_fusion_ephemeral();
        self.battle_exit = false;
        self.record_case = false;
        self.f.report = record.shared_report();
        self.f.teams = record.teams().clone();
        self.f.units = playback::bodies(&self.f.teams, &self.f.report);
        self.f.live_record = true;
        self.f.crowd = self
            .f
            .report
            .frames
            .iter()
            .any(|frame| frame.lines.iter().any(|line| line.len() > 2));
        self.battle = battle::BattleEngine::with_settings(&self.f, self.battle.settings.clone());
        self.play(replay);
        if let Some(i) = resume {
            self.run.beat = i.min(self.f.beats().len() - 1);
            self.battle_time = self.battle.beat_focus_time(self.run.beat);
            self.playing = false;
        }
    }

    pub fn clear_fusion_ephemeral(&mut self) {
        self.scale_inspect = false;
        self.inspection = Default::default();
        self.workspace = None;
    }

    pub fn play(&mut self, replay: bool) {
        self.run.fight(replay);
        self.battle_time = 0.0;
        self.battle_inspect = None;
        self.battle_inspect_pinned = false;
        self.battle_was_playing_before_inspect = false;
        self.battle_inspect_rect = None;
        self.playing = true;
    }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    let (scenario, save) = (arenaReviewScenario(), arenaReviewLoad());
    #[cfg(not(target_arch = "wasm32"))]
    let (scenario, save) = (std::env::args().nth(1).unwrap_or_default(), String::new());
    if scenario.starts_with("roster-") {
        return;
    }
    App::new()
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Session::new(&scenario, &save))
        .init_resource::<ReviewCounters>()
        .init_resource::<arena::audio::AudioEngine>()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Arena of Ideas · Constellations".into(),
                    canvas: Some("#arena".into()),
                    fit_canvas_to_parent: true,
                    ..default()
                }),
                ..default()
            }),
            Material2dPlugin::<Spirit>::default(),
            Material2dPlugin::<BattleCurveMaterial>::default(),
            EguiPlugin {
                bindless_mode_array_size: None,
                ..default()
            },
        ))
        .add_systems(Startup, (setup_battle_scene, setup_curve_pool))
        .add_systems(
            EguiPrimaryContextPass,
            (
                draw,
                refresh_lineup,
                (sync_battle_spirits, sync_battle_curves),
            )
                .chain(),
        )
        .run();
}

/// Shop portraits and field spirits use the same material, including mirrored opponents.
fn portrait(
    shaders: &mut Assets<Shader>,
    entry: &arena_core::constellation::roster::Entry,
    side: usize,
) -> (Option<u16>, Vec4) {
    let tint = entry.tint();
    let hero = ensure_tinted_hero_shader(shaders, entry.hero, Some(tint));
    let [r, g, b] = visual_linear(tint);
    (hero, Vec4::new(r, g, b, if side == 0 { 1. } else { -1. }))
}

fn setup_battle_scene(mut commands: Commands, mut shaders: ResMut<Assets<Shader>>) {
    commands.spawn((MainCamera, Camera2d, Msaa::Off));
    ensure_fallback_spirit_shader(&mut shaders);
}

fn refresh_lineup(
    session: Res<Session>,
    mut commands: Commands,
    mut shaders: ResMut<Assets<Shader>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut spirit_materials: ResMut<Assets<Spirit>>,
    mut previous: Local<(bool, Vec<battle::UnitSlotInfo>)>,
    spirits: Query<Entity, With<BattleSpirit>>,
) {
    let shop_cells = session.ordinary.is_some() && session.run.screen != Screen::Battle;
    if previous.0 == shop_cells && previous.1 == session.f.units {
        return;
    }
    previous.0 = shop_cells;
    previous.1.clone_from(&session.f.units);
    for entity in &spirits {
        commands.entity(entity).despawn();
    }
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let guided = session
        .f
        .units
        .iter()
        .copied()
        .chain((!session.f.crowd && !session.f.live_record).then_some(shop::DIGGER));
    // The host keeps its shop when it hands a record to the battle field.
    let cells = (0..ordinary::CELLS).map(|i| battle::UnitSlotInfo {
        slot: Slot(0, i),
        source_id: SourceId(i as u32),
        hero_name: "",
    });
    let units = if shop_cells {
        cells.collect()
    } else if let Some(review) = &session.fusion_review {
        review.spirits()
    } else {
        guided.collect()
    };
    for info in units {
        let (hero_idx, tint_and_facing) = match info.hero_name {
            "" => (None, Vec4::ONE),
            "Treant" | "Skeleton" => {
                let tint = theme::house_rgb(info.ability());
                let [r, g, b] = visual_linear(tint);
                (
                    ensure_tinted_hero_shader(&mut shaders, info.hero_name, Some(tint)),
                    Vec4::new(r, g, b, if info.slot.0 == 0 { 1. } else { -1. }),
                )
            }
            _ => portrait(&mut shaders, info.entry(), info.slot.0),
        };
        let ring = if shop_cells {
            [1.; 3]
        } else {
            battle::unit_ring_linear(info.slot)
        };
        commands.spawn((
            BattleSpirit {
                slot: info.slot,
                source_id: info.source_id,
                hero_name: info.hero_name,
            },
            Mesh2d(quad.clone()),
            MeshMaterial2d(spirit_materials.add(Spirit {
                hero: hero_idx,
                tint_and_facing,
                focus: Vec4::new(0.0, 1.0, -1.0, 0.0),
                strike: Vec4::new(0.0, 0.0, 0.0, 1.0),
                frame_color: Vec4::new(ring[0], ring[1], ring[2], 1.0),
                status_a: Vec4::ZERO,
                status_b: Vec4::ZERO,
                accent: Vec4::ZERO,
                knobs: [Vec4::ZERO; expression::SLOTS / 4],
            })),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_battle_spirits(
    mut clear: ResMut<ClearColor>,
    time: Res<Time>,
    session: Res<Session>,
    window: Single<&Window>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<Spirit>>,
    mut camera: Single<&mut Transform, (With<MainCamera>, Without<BattleSpirit>)>,
    mut spirits: Query<(
        &BattleSpirit,
        &MeshMaterial2d<Spirit>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let show = session.run.screen == Screen::Battle && !session.credits_open && !session.tune;
    let bg = tokens::bg();
    clear.0 = if session.run.screen == Screen::Battle {
        Color::BLACK
    } else {
        Color::srgb_u8(bg.r(), bg.g(), bg.b())
    };
    if !show {
        camera.translation.y = 0.;
        for (unit, handle, mut tf, mut vis) in &mut spirits {
            let Some((_, p, r, a)) = session.portraits.iter().find(|e| e.0 == unit.source_id)
            else {
                vis.set_if_neq(Visibility::Hidden);
                continue;
            };
            vis.set_if_neq(Visibility::Visible);
            tf.translation =
                ((Vec2::new(p.x, p.y) - window.size() * 0.5) * Vec2::new(1., -1.)).extend(0.);
            tf.rotation = Quat::IDENTITY;
            tf.scale = Vec3::new(4. * r, 4. * r, 1.);
            if let Some(mat) = materials.get_mut(&handle.0) {
                if let Some(host) = &session.ordinary
                    && session.run.screen != Screen::Battle
                {
                    let entry = host.cells[unit.slot.1];
                    (mat.hero, mat.tint_and_facing) = portrait(&mut shaders, entry, 0);
                } else if mat.hero.is_none() {
                    mat.hero = ensure_tinted_hero_shader(
                        &mut shaders,
                        unit.hero_name,
                        Some(if session.fusion_review.is_some() {
                            arena_core::constellation::roster::lab::entry(unit.hero_name).tint()
                        } else {
                            shop::info(unit.source_id).entry().tint()
                        }),
                    );
                }
                mat.focus = Vec4::new(
                    0.,
                    if session.reduced_motion {
                        1.
                    } else {
                        time.elapsed_secs()
                    },
                    -1.,
                    0.,
                );
                // Shop tiles draw their own ring and stat orbs, including donor gradients.
                mat.frame_color = if session.ordinary.is_some() {
                    Vec4::ZERO
                } else {
                    Vec4::ONE
                };
                mat.status_a = Vec4::ZERO;
                mat.status_b = Vec4::ZERO;
                mat.accent = Vec4::ZERO;
                mat.strike = Vec4::new(0., 0., 0., *a);
            }
        }
        return;
    }
    let size = window.size();
    let field = session.battle.field(size);
    camera.translation.y = session
        .battle
        .impact_shake_y(session.battle_time, session.reduced_motion);

    let moment = session.battle.moment_at(session.battle_time);
    let spirit_clock = if session.reduced_motion {
        1.0
    } else {
        1.0 + session.battle_time
    };

    for (unit, mat_handle, mut tf, mut vis) in &mut spirits {
        if !session.f.crowd && !session.f.live_record && unit.source_id == shop::DIGGER.source_id {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let sample =
            session
                .battle
                .pose_sample(unit.slot, session.battle_time, session.reduced_motion);
        let Some(pose) = field.pose_for_sample(unit.slot.0, &sample, session.battle.spec.weight)
        else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };

        vis.set_if_neq(Visibility::Visible);
        tf.translation = ((pose.center - size * 0.5) * Vec2::new(1.0, -1.0)).extend(0.0);
        tf.rotation = Quat::from_rotation_z(pose.rotation);
        tf.scale = Vec3::new(
            4.0 * pose.radius * pose.stretch.x,
            4.0 * pose.radius * pose.stretch.y,
            1.0,
        );

        if let Some(mat) = materials.get_mut(&mat_handle.0) {
            if mat.hero.is_none() {
                mat.hero = ensure_tinted_hero_shader(
                    &mut shaders,
                    unit.hero_name,
                    Some(theme::house_rgb(session.f.unit(unit.source_id).ability())),
                );
            }
            let dim = moment.unit_dim_alpha(unit.source_id);

            let ring = battle::unit_ring_linear(unit.slot);
            let rgb = srgb_to_linear(sample.accent_color);

            mat.focus.x = 0.0;
            mat.focus.y = spirit_clock;
            mat.focus.z = -1.0;
            // Frame enabled (`w = 1.0`), concentric shader status rings disabled (`status_a = 0`)
            // because statuses are rendered by our under-unit constellation graphs.
            mat.frame_color = Vec4::new(ring[0], ring[1], ring[2], 1.0);
            mat.status_a = Vec4::ZERO;
            mat.status_b = Vec4::new(0.0, 0.0, sample.cast_glow, sample.pain_flash);
            mat.accent = Vec4::new(rgb[0], rgb[1], rgb[2], sample.buff_ring);
            mat.strike = Vec4::new(
                sample.flash,
                sample.dissolve,
                sample.survive_pulse,
                sample.alpha * dim,
            );
        }
    }
}

fn sync_battle_curves(
    session: Res<Session>,
    window: Single<&Window>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BattleCurveMaterial>>,
    mut query: Query<(
        &CurveSlot,
        &Mesh2d,
        &MeshMaterial2d<BattleCurveMaterial>,
        &mut Visibility,
    )>,
) {
    let show = session.run.screen == Screen::Battle && !session.credits_open && !session.tune;
    if !show {
        for (_, _, _, mut vis) in &mut query {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }

    let active = if session.reduced_motion {
        Vec::new()
    } else {
        session.battle.active_curves(session.battle_time)
    };
    let size = window.size();
    let field = session.battle.field(size);

    sync_ribbons(
        size,
        &field,
        &active,
        |slot| {
            let sample = session.battle.sample_unit(slot, session.battle_time);
            field.anchor_for_sample(slot.0, &sample)
        },
        &mut meshes,
        &mut materials,
        &mut query,
    );
}

fn draw(
    mut contexts: EguiContexts,
    mut session: ResMut<Session>,
    mut counters: ResMut<ReviewCounters>,
    time: Res<Time>,
    mut audio: ResMut<arena::audio::AudioEngine>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    theme::ensure_fonts(ctx);
    counters.app_frames += 1;
    let (saw_release, saw_key) = ctx.input(|i| {
        let rel = i.pointer.any_released()
            || i.events.iter().any(|e| {
                matches!(
                    e,
                    bevy_egui::egui::Event::PointerButton { pressed: false, .. }
                        | bevy_egui::egui::Event::Touch {
                            phase: bevy_egui::egui::TouchPhase::End,
                            ..
                        }
                )
            });
        let key = i
            .events
            .iter()
            .any(|e| matches!(e, bevy_egui::egui::Event::Key { pressed: true, .. }));
        (rel, key)
    });
    if saw_release {
        counters.pointer_releases += 1;
    }
    if saw_key {
        counters.key_presses += 1;
    }
    if saw_release || saw_key {
        ctx.request_repaint();
    }
    let s = &mut *session;
    s.portraits.clear();
    #[cfg(target_arch = "wasm32")]
    let events: Vec<fusion::Pointer> =
        serde_json::from_str(&arenaReviewPointers()).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    let events = Vec::new();
    let mut probe = Probe::default();

    if saw_release || saw_key {
        audio.unlock();
    }
    if ctx.input(|i| i.key_pressed(Key::M)) {
        s.muted = !s.muted;
        if s.muted {
            audio.stop_all();
        }
    }
    if s.ordinary.is_some() && s.run.screen != Screen::Battle && !s.enter_ordinary_battle(ctx) {
        ordinary::show(ctx, s, &mut probe, &counters, events);
        return Ok(());
    }
    if s.run.screen == Screen::Battle && s.playing && !s.tune && !s.credits_open {
        let step = time.delta_secs().min(tokens::max_frame_seconds())
            * s.battle.settings.speed
            * s.battle_speed;
        let previous = s.battle_time;
        s.battle_time = (s.battle_time + step).min(s.battle.total_duration);
        let from = if previous == 0. {
            -f32::EPSILON
        } else {
            s.battle.clock.game(previous)
        };
        for cue in s
            .battle
            .timeline
            .cues_in(from, s.battle.clock.game(s.battle_time))
        {
            let cue = arena::audio::map_cue(cue);
            if cue == arena::audio::Cue::Windup {
                audio.stop_for_replay();
            }
            audio.play(cue, s.battle.spec.weight, s.muted, s.volume);
        }
        let m = s.battle.moment_at(s.battle_time);
        s.run.beat = m.beat_index;
        if s.battle_time >= s.battle.total_duration {
            s.playing = false;
        }
        ctx.request_repaint();
    }

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        if s.tune {
            s.tune = false;
        } else if s.credits_open {
            s.credits_open = false;
        } else if s.shop_inspect.is_some() {
            s.shop_inspect = None;
        } else if s.scale_inspect {
            s.scale_inspect = false;
        } else if s.battle_inspect.is_some() {
            battle::close_inspect(s);
        }
    }

    let mut viewport = [0.0f32, 0.0f32];
    let frame = Frame::NONE;
    CentralPanel::default().frame(frame).show(ctx, |ui| {
        let screen = ui.max_rect();
        viewport = [screen.width(), screen.height()];
        probe.push_panel(screen);

        if let Some(review) = &mut s.fusion_review {
            review.show(
                ui,
                &mut probe,
                &mut s.assets,
                events,
                s.reduced_motion,
                &s.f,
            );
            for (hero, at, radius, alpha) in review.workspace.portraits() {
                let id = review
                    .spirits()
                    .iter()
                    .find(|u| u.hero_name == hero)
                    .unwrap()
                    .source_id;
                s.portraits.push((id, at, radius, alpha));
            }
            probe.pop_panel();
            return;
        }
        if s.credits_open {
            theme::show_credits_modal(ui, &mut probe, screen, &mut s.credits_open);
            probe.pop_panel();
            return;
        }

        let body = screen.shrink(tokens::page_pad());
        if s.tune {
            pace::tune(ui, s, &mut probe, screen);
            if s.muted {
                audio.stop_all();
            }
        } else {
            match s.run.screen {
                Screen::Battle => battle::show_battle(ui, s, &mut probe, screen),
                Screen::Fusion => fusion::show_fusion(ui, s, &mut probe, body, events),
                screen => {
                    let body = shop::header(ui, s, &mut probe, body, screen);
                    if screen == Screen::Scale {
                        scale::show_scale(ui, s, &mut probe, body);
                    } else {
                        shop::show(ui, s, &mut probe, body);
                    }
                }
            }
        }

        probe.pop_panel();
    });

    if let Some(host) = &mut s.ordinary {
        if s.battle_exit {
            audio.stop_all();
            host.exit_battle();
            #[cfg(target_arch = "wasm32")]
            arenaReviewCheckpoint(host.checkpoint());
            s.run.screen = Screen::Shop;
            s.battle_exit = false;
            ctx.request_repaint();
            return Ok(());
        }
        host.checkpoint_battle(s.run.beat, s.battle_time, s.playing);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let placed_keys: Vec<&str> = s
            .run
            .current_draft()
            .edges
            .iter()
            .map(|(_, _, k)| k.as_str())
            .collect();
        let battle_view = (s.run.screen == Screen::Battle).then(|| battle::probe_snapshot(s));
        let w = s
            .fusion_review
            .as_ref()
            .map(|r| &r.workspace)
            .or(s.workspace.as_ref());
        let frame = serde_json::json!({
            "state": s.run,
            "fusion": s.fusion_review.as_ref().map(|r| r.probe()),
            "app_frames": counters.app_frames,
            "pointer_releases": counters.pointer_releases,
            "key_presses": counters.key_presses,
            "controls": probe.controls,
            "control_rects": probe.control_rects,
            "text_rects": probe.text_rects,
            "node_circles": probe.node_circles,
            "graphs": probe.graphs,
            "resting_graphs": probe.resting_graphs,
            "scale_wells": probe.scale_wells,
            "scale_size_strip": probe.scale_size_strip,
            "focused": probe.focused,
            "viewport": viewport,
            "playing": s.playing,
            "battle_time": (s.battle_time * 1000.0).round() / 1000.0,
            "battle_view": battle_view,
            "card_key": s.inspection.key,
            "card_rules": s.inspection.rules,
            "card": s.battle_inspect_rect.map(|r| [r.left(), r.top(), r.right(), r.bottom()]),
            "numbers": probe.numbers,
            "orbs": probe.orbs,
            "exchange": probe.exchange,
            "muted": s.muted,
            "tune": s.tune,
            "picked": w.and_then(|w| w.picked.as_ref()),
            "selected_node": w.and_then(|w| w.selected_node.as_ref()),
            "placed": placed_keys,
            "editor": w.map(|w| &w.editor.probe),
            "undo":w.map_or(0, |w| w.undo.len()),
            "message": w.and_then(|w| w.message.as_ref()),
            "can_fight": s.run.matches_recorded(&s.f),
            "graph": if s.f.live_record {s.f.report.replay.graphs[0].clone()} else {s.run.graph(&s.f)},
            "replay": s.run.recording(&s.f),
        });
        let frame = frame.to_string();
        if let Some(host) = &s.ordinary {
            arenaReviewFrame(&frame, host.checkpoint());
        } else {
            arenaReviewFrame(&frame, &s.guided_checkpoint());
        }
    }
    let _ = viewport;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn roster_fight(input: &str) -> String {
    serde_json::from_str(input)
        .map_err(|e| e.to_string())
        .and_then(arena_core::constellation::roster::lab::play)
        .unwrap_or_else(|error| serde_json::json!({"error":error}))
        .to_string()
}

#[cfg(test)]
mod renderer_tests;
