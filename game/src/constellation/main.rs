mod battle;
mod captions;
mod card;
mod fusion;
mod graph;
mod model;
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
use bevy_egui::egui::{Align2, CentralPanel, Frame, Key, Pos2, Rect, pos2, vec2};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use model::{Fixture, Run, Screen};
use theme::{AssetCache, Probe, tokens};

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
unsafe extern "C" {
    fn arenaReviewScenario() -> String;
    fn arenaReviewReducedMotion() -> bool;
    fn arenaReviewLoad() -> String;
    fn arenaReviewFrame(frame: &str, save: &str);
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
    pub card_key: Option<String>,
    pub card_rules: bool,
    pub tune: bool,
    pub muted: bool,
    pub volume: f32,
    pub f: Fixture,
    pub run: Run,
    pub battle: battle::BattleEngine,
    pub battle_time: f32,
    pub battle_speed: f32,
    pub battle_inspect: Option<battle::InspectTarget>,
    pub battle_inspect_pinned: bool,
    pub battle_was_playing_before_inspect: bool,
    pub battle_inspect_rect: Option<Rect>,
    pub picked: Option<String>,
    pub selected_node: Option<String>,
    pub drag: Option<DragState>,
    pub undo: Vec<Run>,
    pub read_open: bool,
    pub credits_open: bool,
    pub scale_sizes_tab: bool,
    pub reduced_motion: bool,
    pub playing: bool,
    pub message: Option<(String, bool)>,
    pub pending_focus: Option<String>,
    pub assets: AssetCache,
}

impl Session {
    pub fn new(scenario: &str, save: &str) -> Self {
        let f = Fixture::load();
        let run = Run::restore(&f, scenario, save);
        let battle = battle::BattleEngine::compile(&f);
        let battle_time = if run.screen == Screen::Battle {
            battle.beat_focus_time(run.beat)
        } else {
            0.0
        };
        #[cfg(target_arch = "wasm32")]
        let reduced_motion = arenaReviewReducedMotion();
        #[cfg(not(target_arch = "wasm32"))]
        let reduced_motion = false;
        Self {
            f,
            run,
            battle,
            card_key: None,
            card_rules: false,
            tune: false,
            muted: false,
            volume: 0.75,
            battle_time,
            battle_speed: 1.0,
            battle_inspect: None,
            battle_inspect_pinned: false,
            battle_was_playing_before_inspect: false,
            battle_inspect_rect: None,
            picked: None,
            selected_node: None,
            drag: None,
            undo: Vec::new(),
            read_open: false,
            credits_open: false,
            scale_sizes_tab: false,
            reduced_motion,
            playing: false,
            message: None,
            pending_focus: None,
            assets: AssetCache::default(),
        }
    }

    pub fn clear_fusion_ephemeral(&mut self) {
        self.picked = None;
        self.selected_node = None;
        self.drag = None;
        self.message = None;
        self.read_open = false;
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
            (draw, (sync_battle_spirits, sync_battle_curves)).chain(),
        )
        .run();
}

fn setup_battle_scene(
    mut commands: Commands,
    mut shaders: ResMut<Assets<Shader>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut spirit_materials: ResMut<Assets<Spirit>>,
) {
    commands.spawn((MainCamera, Camera2d, Msaa::Off));

    ensure_fallback_spirit_shader(&mut shaders);

    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    for info in battle::BATTLE_UNITS {
        let hero_idx = ensure_tinted_hero_shader(
            &mut shaders,
            info.hero_name,
            Some(battle::unit_visual_srgb(info.slot)),
        );
        let [r, g, b] = visual_linear(battle::unit_visual_srgb(info.slot));
        let facing = if info.slot.0 == 0 { 1.0 } else { -1.0 };
        let ring = battle::unit_ring_linear(info.slot);
        commands.spawn((
            BattleSpirit {
                slot: info.slot,
                source_id: info.source_id,
                hero_name: info.hero_name,
            },
            Mesh2d(quad.clone()),
            MeshMaterial2d(spirit_materials.add(Spirit {
                hero: hero_idx,
                tint_and_facing: Vec4::new(r, g, b, facing),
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
    if !show {
        camera.translation.y = 0.0;
        for (_, _, _, mut vis) in &mut spirits {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }

    let size = window.size();
    let field = battle::battle_field(size);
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
                    Some(battle::unit_visual_srgb(unit.slot)),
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
    let field = battle::battle_field(size);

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
    let mut probe = Probe::default();
    probe.pending_focus = s.pending_focus.take();

    if saw_release || saw_key {
        audio.unlock();
    }
    if ctx.input(|i| i.key_pressed(Key::M)) {
        s.muted = !s.muted;
        if s.muted {
            audio.stop_all();
        }
    }
    if s.run.screen == Screen::Battle && s.playing && !s.tune && !s.credits_open {
        let step = time.delta_secs().min(tokens::MAX_FRAME_SECONDS)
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
        } else if s.read_open {
            s.read_open = false;
        } else if s.battle_inspect.is_some() {
            battle::close_inspect(s);
        } else if s.drag.is_some() {
            s.drag = None;
            s.picked = None;
        } else {
            s.picked = None;
            s.selected_node = None;
        }
    }

    let mut viewport = [0.0f32, 0.0f32];
    let frame = if s.run.screen == Screen::Battle && !s.credits_open {
        // Transparent over ClearColor(Color::BLACK) so live GPU spirits & curves show directly.
        Frame::NONE
    } else {
        Frame::NONE.fill(theme::BG)
    };

    CentralPanel::default().frame(frame).show(ctx, |ui| {
        let screen = ui.max_rect();
        viewport = [screen.width(), screen.height()];
        probe.push_panel(screen);

        if s.credits_open {
            theme::show_credits_modal(ui, &mut probe, screen, &mut s.credits_open);
            probe.pop_panel();
            return;
        }

        if s.run.screen == Screen::Battle {
            if s.tune {
                pace::tune(ui, s, &mut probe, screen);
                if s.muted {
                    audio.stop_all();
                }
            } else {
                battle::show_battle(ui, s, &mut probe, screen);
            }
            if s.pending_focus.is_some() {
                ctx.request_repaint();
            }
            probe.pop_panel();
            return;
        }

        let pad = if screen.width() < 360.0 { 6.0 } else { 12.0 };
        let outer = screen.shrink(pad);
        let header_h = 44.0;
        let header_r = Rect::from_min_size(outer.min, vec2(outer.width(), header_h));
        let body_r = Rect::from_min_max(
            pos2(
                outer.left(),
                header_r.bottom() + if screen.width() < 360.0 { 4.0 } else { 6.0 },
            ),
            outer.max,
        );

        let title = match s.run.screen {
            Screen::Shop | Screen::Next => "SHOP",
            Screen::Ready => "TEAM",
            Screen::Fusion => "FUSION",
            Screen::Battle => "BATTLE",
            Screen::Scale => "SCALE",
        };
        probe.push_panel(header_r);
        theme::paint_text(
            ui,
            &mut probe,
            pos2(header_r.left() + 4.0, header_r.center().y),
            Align2::LEFT_CENTER,
            title,
            theme::font_bold(if screen.width() < 360.0 { 16.0 } else { 18.0 }),
            theme::GOLD,
        );

        let reset_w = 68.0;
        let credits_w = 78.0;
        let btn_h = 44.0;
        let btn_y = header_r.center().y - btn_h * 0.5;
        let reset_r = Rect::from_min_size(
            pos2(header_r.right() - reset_w, btn_y),
            vec2(reset_w, btn_h),
        );
        let credits_r = Rect::from_min_size(
            pos2(reset_r.left() - 6.0 - credits_w, btn_y),
            vec2(credits_w, btn_h),
        );
        if screen.width() >= 360.0 {
            let mid_x = (header_r.left() + 86.0 + credits_r.left()) * 0.5;
            theme::paint_text(
                ui,
                &mut probe,
                pos2(mid_x, header_r.center().y),
                Align2::CENTER_CENTER,
                format!("Study · {}", s.f.report.replay.seed),
                theme::font_regular(13.0),
                theme::MUTED,
            );
        }

        if theme::button(
            ui,
            &mut probe,
            credits_r,
            "credits",
            "Credits",
            theme::TEXT,
            true,
            false,
        ) {
            s.credits_open = true;
        }
        if theme::button(
            ui,
            &mut probe,
            reset_r,
            "reset",
            "Reset",
            theme::TEXT,
            true,
            false,
        ) {
            *s = Session::new("shop", "");
            probe.pop_panel();
            probe.pop_panel();
            return;
        }
        probe.pop_panel();

        match s.run.screen {
            Screen::Shop => shop::show_shop(ui, s, &mut probe, body_r),
            Screen::Fusion => fusion::show_fusion(ui, s, &mut probe, body_r),
            Screen::Ready => fusion::show_ready(ui, s, &mut probe, body_r),
            Screen::Battle => {}
            Screen::Next => shop::show_next(ui, s, &mut probe, body_r),
            Screen::Scale => scale::show_scale(ui, s, &mut probe, body_r),
        }
        if s.pending_focus.is_some() {
            ctx.request_repaint();
        }
        probe.pop_panel();
    });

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
        let frame = serde_json::json!({
            "state": s.run,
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
            "card_key": s.card_key,
            "card_rules": s.card_rules,
            "card": s.battle_inspect_rect.map(|r| [r.left(), r.top(), r.right(), r.bottom()]),
            "numbers": probe.numbers,
            "orbs": probe.orbs,
            "exchange": probe.exchange,
            "muted": s.muted,
            "tune": s.tune,
            "picked": s.picked,
            "selected_node": s.selected_node,
            "placed": placed_keys,
            "message": s.message.as_ref().map(|(m, _)| m),
            "can_fight": s.run.matches_recorded(&s.f),
            "graph": s.run.graph(&s.f),
            "replay": s.run.recording(&s.f),
        });
        arenaReviewFrame(&frame.to_string(), &s.run.save(&s.f));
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
