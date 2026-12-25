mod battle;
mod fusion;
mod graph;
mod model;
mod read;
mod rules;
mod scale;
mod shop;
mod theme;

use arena_core::constellation::StatusId;
use bevy::prelude::*;
use bevy_egui::egui::{Align2, CentralPanel, Frame, Key, Pos2, Rect, pos2, vec2};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use model::{Fixture, Run, Screen};
use theme::{AssetCache, Probe};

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

#[derive(Resource)]
pub struct Session {
    pub f: Fixture,
    pub run: Run,
    pub picked: Option<String>,
    pub selected_node: Option<String>,
    pub drag: Option<DragState>,
    pub undo: Vec<Run>,
    pub focus: Option<StatusId>,
    pub inspect_spent_expose: bool,
    pub inspect_sheet: bool,
    pub read_open: bool,
    pub credits_open: bool,
    pub scale_sizes_tab: bool,
    pub reduced_motion: bool,
    pub playing: bool,
    pub elapsed: f32,
    pub message: Option<(String, bool)>,
    pub pending_focus: Option<String>,
    pub assets: AssetCache,
}

impl Session {
    pub fn new(scenario: &str, save: &str) -> Self {
        let f = Fixture::load();
        let run = Run::restore(&f, scenario, save);
        #[cfg(target_arch = "wasm32")]
        let reduced_motion = arenaReviewReducedMotion();
        #[cfg(not(target_arch = "wasm32"))]
        let reduced_motion = false;
        let mut s = Self {
            f,
            run,
            picked: None,
            selected_node: None,
            drag: None,
            undo: Vec::new(),
            focus: None,
            inspect_spent_expose: false,
            inspect_sheet: false,
            read_open: false,
            credits_open: false,
            scale_sizes_tab: false,
            reduced_motion,
            playing: false,
            elapsed: battle::SETTLED_ELAPSED,
            message: None,
            pending_focus: None,
            assets: AssetCache::default(),
        };
        if s.run.screen == Screen::Battle {
            s.apply_default_beat_focus();
        }
        s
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
        self.playing = true;
        self.elapsed = 0.0;
        self.inspect_sheet = false;
        self.apply_default_beat_focus();
    }

    pub fn select_beat(&mut self, idx: usize) {
        self.run.beat = idx;
        self.playing = false;
        self.elapsed = battle::SETTLED_ELAPSED;
        self.apply_default_beat_focus();
    }

    pub fn apply_default_beat_focus(&mut self) {
        let prev = self.run.beat.checked_sub(1).map(|i| &self.f.beats[i]);
        let beat = &self.f.beats[self.run.beat];
        let spent =
            battle::spent_statuses_for(prev, beat.waves.iter().flatten(), &beat.statuses.to_vec());
        if !spent.is_empty() {
            self.focus = None;
            self.inspect_spent_expose = true;
        } else if let Some(primary) = beat.statuses.iter().next() {
            self.focus = Some(primary.id);
            self.inspect_spent_expose = false;
        } else {
            self.focus = None;
            self.inspect_spent_expose = false;
        }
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
        .insert_resource(Session::new(&scenario, &save))
        .init_resource::<ReviewCounters>()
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
            EguiPlugin {
                bindless_mode_array_size: None,
                ..default()
            },
        ))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Camera2d);
        })
        .add_systems(EguiPrimaryContextPass, draw)
        .run();
}

fn draw(
    mut contexts: EguiContexts,
    mut session: ResMut<Session>,
    mut counters: ResMut<ReviewCounters>,
    time: Res<Time>,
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

    if s.playing {
        s.elapsed += time.delta_secs();
        if s.elapsed >= battle::BEAT_SECONDS {
            s.elapsed = 0.0;
            if s.run.beat + 1 < s.f.beats.len() {
                s.run.beat += 1;
                s.apply_default_beat_focus();
                s.playing = s.run.beat + 1 < s.f.beats.len();
            } else {
                s.playing = false;
            }
        }
        ctx.request_repaint();
    }

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        if s.credits_open {
            s.credits_open = false;
        } else if s.read_open {
            s.read_open = false;
        } else if s.inspect_sheet {
            s.inspect_sheet = false;
        } else if s.drag.is_some() {
            s.drag = None;
            s.picked = None;
        } else {
            s.picked = None;
            s.selected_node = None;
        }
    }

    let mut viewport = [0.0f32, 0.0f32];
    CentralPanel::default()
        .frame(Frame::NONE.fill(theme::BG))
        .show(ctx, |ui| {
            let screen = ui.max_rect();
            viewport = [screen.width(), screen.height()];
            probe.push_panel(screen);

            if s.credits_open {
                theme::show_credits_modal(ui, &mut probe, screen, &mut s.credits_open);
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

            // Header bar: both Credits and Reset use the same quiet style.
            let title = match s.run.screen {
                Screen::Shop | Screen::Next => "SHOP",
                Screen::Ready => "TEAM",
                Screen::Fusion => "FUSION",
                Screen::Battle if s.run.replaying => "REPLAY",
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
                    format!("Study · {}", s.f.seed),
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
                Screen::Battle => battle::show_battle(ui, s, &mut probe, body_r),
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
            "scale_wells": probe.scale_wells,
            "scale_size_strip": probe.scale_size_strip,
            "focused": probe.focused,
            "viewport": viewport,
            "playing": s.playing,
            "elapsed": s.elapsed,
            "battle_view": battle_view,
            "focus": s.focus,
            "inspect_spent_expose": s.inspect_spent_expose,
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
