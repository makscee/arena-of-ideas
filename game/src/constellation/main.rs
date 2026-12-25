mod model;
mod view;
use arena_core::constellation::*;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use model::*;
use serde::Serialize;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
unsafe extern "C" {
    fn arenaReviewScenario() -> String;
    fn arenaReviewLoad() -> String;
    fn arenaReviewFrame(frame: &str, save: &str);
}

#[derive(Resource)]
struct Session {
    f: Fixture,
    run: Run,
    picked: Option<NodeId>,
    undo: Vec<Run>,
    focus: Option<StatusId>,
    playing: bool,
    elapsed: f32,
    invalid: bool,
}

impl Session {
    fn new(scenario: &str, save: &str) -> Self {
        let f = Fixture::load();
        let run = Run::restore(&f, scenario, save);
        Self {
            f,
            run,
            picked: None,
            undo: vec![],
            focus: None,
            playing: false,
            elapsed: 0.,
            invalid: false,
        }
    }
    fn play(&mut self, replay: bool) {
        self.run.fight(replay);
        self.playing = true;
        self.focus = None;
        self.elapsed = 0.;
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

#[derive(Serialize, Default)]
struct Controls(Vec<(String, f32, f32)>);

fn draw(mut contexts: EguiContexts, mut session: ResMut<Session>, time: Res<Time>) -> Result {
    let ctx = contexts.ctx_mut()?;
    let s = &mut *session;
    let mut controls = Controls::default();
    if s.playing {
        s.elapsed += time.delta_secs();
        if s.elapsed >= 2.9 {
            s.elapsed = 0.;
            s.run.beat += 1;
            s.playing = s.run.beat + 1 < s.f.beats.len();
        }
    }
    if ctx.input(|i| i.key_pressed(bevy_egui::egui::Key::Escape)) {
        s.picked = None;
    }
    view::show(ctx, s, &mut controls);
    #[cfg(target_arch = "wasm32")]
    {
        let frame = serde_json::json!({
            "state": s.run, "controls": controls, "playing": s.playing, "focus": s.focus,
            "graph": s.run.graph(&s.f), "replay": s.run.recording(&s.f)
        });
        arenaReviewFrame(&frame.to_string(), &s.run.save(&s.f));
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn roster_fight(input: &str) -> String {
    serde_json::from_str(input)
        .map_err(|e| e.to_string())
        .and_then(roster::lab::play)
        .unwrap_or_else(|error| serde_json::json!({"error":error}))
        .to_string()
}
