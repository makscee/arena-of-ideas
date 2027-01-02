//! The constellation game: a shop and a fight on one table, floor after floor, on the rules of `crates/arena_alchemy`.
//! Plumbing lives here and in `kit.rs`. `game.rs` runs a run, `table.rs` is how the shop feels and `look.rs` how it
//! looks, `score.rs` times a fight and `film.rs` draws it. Names, lines and numbers are the crate's, see `content.rs`.
mod card;
mod content;
mod film;
mod frame;
mod game;
mod kit;
mod look;
mod marks;
mod pen;
#[cfg(any(test, target_arch = "wasm32"))]
mod practice;
mod puzzles;
mod ropes;
mod rules;
mod score;
mod shelf;
mod title;
mod sound;
mod table;
mod yard;

use arena::spirit_render::{Spirit, ensure_fallback_spirit_shader, ensure_tinted_hero_shader};
use arena::{expression, hero_visual::visual_linear};
use bevy::{prelude::*, sprite_render::Material2dPlugin};
use bevy_egui::egui::{CentralPanel, Frame};
use bevy_egui::{EguiContextSettings, EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use kit::{Body, Stage};
use std::collections::HashMap;

/// The page. `alchemy/page.html` has the other side.
#[cfg(target_arch = "wasm32")]
pub mod page {
    #[wasm_bindgen::prelude::wasm_bindgen]
    unsafe extern "C" {
        /// What to begin with, as JSON: a seed, the content and the tower as text, what the browser kept.
        pub fn gameSetup() -> String;
        /// Seconds. The page may hold the clock and hand out exact frames.
        pub fn gameTime() -> f64;
        pub fn gameFrame(warmup_left: u32);
        /// Pointer events since the last frame: x, y, down.
        pub fn gameHand() -> Vec<f32>;
        /// Keys pressed since the last frame, one letter each: `p` go or pause, `r` reroll, `s` speed.
        pub fn gameKeys() -> String;
        pub fn gameCovered() -> bool;
        /// A test has read the state lately. Nobody else pays for it.
        pub fn gameAsked() -> bool;
        pub fn gameState(s: &str);
        pub fn gameSave(s: &str);
        pub fn guestSend(command: &str);
        pub fn guestReceive() -> String;
        pub fn gameTrace(s: &str);
        /// What starts to sound on this frame, as JSON.
        pub fn gameSound(s: &str);
        pub fn gameSettings();
        pub fn gameGallery();
        pub fn gameScreen(name: &str);
        pub fn puzzleCheck(id: &str, credit: bool) -> bool;
        /// The gallery: what it wants to see since the last frame as JSON or nothing, how far it has scrolled, and what it hears back.
        pub fn gameStageWidth() -> f32;
        pub fn gameBoardWidth() -> f32;
        pub fn gameShelf() -> String;
        pub fn gameScroll() -> f32;
        pub fn gameTold(s: &str);
    }
}
#[cfg(not(target_arch = "wasm32"))]
#[allow(non_snake_case)]
pub mod page {
    pub fn gameSetup() -> String {
        String::new()
    }
    pub fn gameTime() -> f64 {
        0.
    }
    pub fn gameFrame(_: u32) {}
    pub fn gameHand() -> Vec<f32> {
        vec![]
    }
    pub fn gameCovered() -> bool { false }
    pub fn gameKeys() -> String {
        String::new()
    }
    pub fn gameAsked() -> bool {
        false
    }
    pub fn gameState(_: &str) {}
    pub fn gameSave(_: &str) {}
    pub fn guestSend(_: &str) {}
    pub fn guestReceive() -> String { String::new() }
    pub fn gameTrace(_: &str) {}
    pub fn gameSound(_: &str) {}
    pub fn gameSettings() {}
    pub fn gameGallery() {}
    pub fn gameScreen(_: &str) {}
    pub fn puzzleCheck(_: &str, _: bool) -> bool { false }
    pub fn gameBoardWidth() -> f32 { 1280. }
    pub fn gameStageWidth() -> f32 {
        0.
    }
    pub fn gameShelf() -> String {
        String::new()
    }
    pub fn gameScroll() -> f32 {
        0.
    }
    pub fn gameTold(_: &str) {}
}

#[derive(Resource)]
struct Play {
    game: game::Game,
    title: Option<title::Title>,
    puzzles: Option<puzzles::Library>,
    bodies: Vec<Body>,
    frames: u32,
    /// Nothing but these portraits, eight to a row: the pictures of the gallery (`alchemy/cast.mjs`).
    cast: Option<Vec<String>>,
    /// Every hero as the shop shows it, instead of a run.
    shelf: Option<shelf::Shelf>,
}
/// Portraits, as many of each hero as were ever needed at once.
#[derive(Resource)]
struct Cast {
    quad: Handle<Mesh>,
    of: HashMap<String, Vec<Entity>>,
}
#[derive(Component)]
struct Portrait;

fn main() {
    let v: serde_json::Value = serde_json::from_str(&page::gameSetup()).unwrap_or_default();
    let trial = matches!(v["trial"].as_u64(), Some(2 | 3));
    content::load(v["content"].as_str(), trial);
    // A gallery experiment uses the packaged opponents as a fixed comparison.
    // Always check their fingerprint against the original roster before tuning.
    let original = v["original"].as_str().map(arena_alchemy::Content::load_trial).transpose().expect("invalid original roster");
    let c = original.as_ref().unwrap_or_else(|| content::rules());
    let game = if !v["guest"].is_null() {
        game::Game::guest(v["guest"].clone())
    } else {
        let tower = match v["tower"].as_str() {
            Some(t) => arena_alchemy::Tower::load(c, t).expect("invalid tower"),
            None if trial => panic!("missing trial tower"),
            None => arena_alchemy::Tower::default(),
        };
        game::Game::new(v["seed"].as_u64().unwrap_or(1) as u32, v["data"].as_str().unwrap_or("").into(), tower, v["save"].as_str())
    };
    let cast = v["cast"].as_array().map(|a| a.iter().filter_map(|n| n.as_str().map(String::from)).collect());
    let show = v["show"].as_bool().unwrap_or(false);
    let title = (v["title"].as_bool().unwrap_or(false) && game.table.tower.floors.len() >= 3
        && game.table.tower.floors.iter().skip(2).all(|f| !f.is_empty())).then(|| title::Title::new(&game.table));
    let puzzles = (v["puzzleMode"] == true).then(|| puzzles::Library::new(v["list"] == true));
    if v["list"] == true { page::gameScreen("list"); }
    else if title.is_some() { page::gameScreen("title"); }
    App::new()
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Play { game, title, puzzles, bodies: vec![], frames: 0, cast, shelf: show.then(shelf::Shelf::new) })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Arena".into(),
                    canvas: Some("#arena".into()),
                    fit_canvas_to_parent: true,
                    // The shelf is a native scrolling document. Winit otherwise cancels wheel events.
                    prevent_default_event_handling: !show,
                    ..default()
                }),
                ..default()
            }),
            Material2dPlugin::<Spirit>::default(),
            EguiPlugin {
                bindless_mode_array_size: None,
                ..default()
            },
        ))
        .add_systems(Startup, setup)
        .add_systems(Update, fit)
        .add_systems(EguiPrimaryContextPass, (draw, place).chain())
        .run();
}
fn setup(
    mut commands: Commands,
    mut shaders: ResMut<Assets<Shader>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    commands.spawn((Camera2d, Msaa::Off));
    ensure_fallback_spirit_shader(&mut shaders);
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    // The game creates portraits on demand. Only the gallery needs the whole roster.
    commands.insert_resource(Cast { quad, of: HashMap::new() });
}
fn portrait(commands: &mut Commands, quad: &Handle<Mesh>, look: &str, shaders: &mut Assets<Shader>, materials: &mut Assets<Spirit>) -> Entity {
    let tint = kit::look_rgb(look);
    let [r, g, b] = visual_linear(tint);
    commands
        .spawn((
            Portrait,
            Mesh2d(quad.clone()),
            MeshMaterial2d(materials.add(Spirit {
                hero: ensure_tinted_hero_shader(shaders, look, Some(tint)),
                tint_and_facing: Vec4::new(r, g, b, 1.),
                focus: Vec4::new(0.0, 1.0, -1.0, 0.0),
                strike: Vec4::new(0.0, 0.0, 0.0, 1.0),
                frame_color: Vec4::ONE,
                status_a: Vec4::ZERO,
                status_b: Vec4::ZERO,
                accent: Vec4::ZERO,
                knobs: [Vec4::ZERO; expression::SLOTS / 4],
            })),
            Transform::default(),
            Visibility::Visible,
        ))
        .id()
}
/// The shelf's minimum scale, touch coordinates and scroll offset are in
/// CSS pixels. Those can differ from Bevy points on a high-DPI canvas.
fn shelf_width(window: &Window) -> f32 {
    let css = page::gameStageWidth();
    if css > 0. { css } else { window.width().max(1.) }
}
/// The board is 1280 by 720 points and grows or shrinks with the window, and every real pixel is drawn.
fn zoom(window: &Window, play: &Play) -> f32 {
    // On a high-DPI canvas the logical width can be well below 256 points.
    // A lower bound on zoom would crop the board while the pointer still
    // addresses all 1280 × 720 points. Only a hidden canvas needs a fallback.
    if window.width() <= 0. || window.height() <= 0. {
        return 1.;
    }
    if play.shelf.is_some() {
        let css = shelf_width(window);
        return shelf::zoom(css) * window.width() / css;
    }
    if window.height() > window.width() && (play.title.is_some() || play.puzzles.as_ref().is_some_and(|p| p.active)) {
        return window.width() / if play.puzzles.as_ref().is_some_and(|p| p.film()) { score::W } else { 888. };
    }
    (window.width() / score::W).min(window.height() / 720.)
}
fn fit(window: Single<&Window>, play: Res<Play>, mut settings: Query<&mut EguiContextSettings>) {
    let z = zoom(&window, &play);
    for mut s in &mut settings {
        if (s.scale_factor - z).abs() > 1e-5 {
            s.scale_factor = z;
        }
    }
}

// Break gallery setup into batches behind the progress bar. Compiling a new
// row during a wheel gesture stalls the browser on slower CPUs.
const WARMUP: u32 = 12;

fn draw(mut contexts: EguiContexts, window: Single<&Window>, mut play: ResMut<Play>) -> Result {
    let ctx = contexts.ctx_mut()?;
    kit::install_fonts(ctx);
    let play = &mut *play;
    play.frames += 1;
    // Keep the first offers still while their shaders and the font atlas warm up.
    let ready = play.frames > WARMUP;
    let t = if ready { page::gameTime() } else { 0. };
    let mut bodies = vec![];
    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
        // The opaque gallery has its own renderer. Keep the shop and queued inputs intact.
        if page::gameCovered() {
            return;
        }
        if let Some(cast) = &play.cast {
            let mut stage = Stage::new(ui, &mut bodies);
            for (i, look) in cast.iter().enumerate() {
                let at = bevy_egui::egui::pos2(72. + 144. * (i % 8) as f32, 72. + 144. * (i / 8) as f32);
                stage.body(Body::new(&[look.clone()], at, 56., t as f32 + i as f32 * 0.7));
            }
            return;
        }
        if let Some(shelf) = &mut play.shelf {
            // The first egui pass can report an unbounded rectangle before winit
            // sizes the canvas. Treating it as a viewport compiles all 90 heroes.
            let width = shelf_width(&window);
            let scale = shelf::zoom(width);
            let mut stage = Stage::new(ui, &mut bodies);
            if (stage.size.x * scale - width).abs() <= 2. {
                shelf.frame(&mut stage, scale, t, &page::gameHand(), &play.game.table.run);
            }
            return;
        }
        // A screen switch can resize the canvas one frame before egui sees
        // the new size. Keep input queued until both use the same coordinates.
        if (play.title.is_some() || play.puzzles.as_ref().is_some_and(|p|p.active))
            && (ui.max_rect().width()-page::gameBoardWidth()).abs()>2. { return; }
        let keys = page::gameKeys();
        let events = page::gameHand();
        let mut stage = Stage::new(ui, &mut bodies);
        if let Some(p) = &mut play.puzzles {
            if p.active {
                if p.frame(&mut stage, t, &events, &keys) {
                    play.title = Some(title::Title::new(&play.game.table));
                    page::gameScreen("title");
                }
                return;
            }
            if keys.contains('l') {
                play.game.suspend();
                p.open();
                return;
            }
        }
        if let Some(title) = &mut play.title {
            match title.frame(&mut stage, t, &events, &keys, &play.game.table, play.puzzles.is_some()) {
                title::Next::Stay => (),
                title::Next::Puzzles => play.puzzles.as_mut().unwrap().open(),
                title::Next::Play => {
                    play.title = None;
                    page::gameScreen("tower");
                }
            }
            return;
        }
        play.game.frame(&mut stage, t, &events, &keys);
    });
    play.bodies = bodies;
    page::gameFrame((WARMUP + 1).saturating_sub(play.frames));
    Ok(())
}

fn place(
    mut commands: Commands,
    play: Res<Play>,
    mut cast: ResMut<Cast>,
    window: Single<&Window>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<Spirit>>,
    mut portraits: Query<(&MeshMaterial2d<Spirit>, &mut Transform, &mut GlobalTransform, &mut Visibility), With<Portrait>>,
) {
    let size = window.size();
    let zoom = zoom(&window, &play);
    let mut used: HashMap<&str, usize> = HashMap::new();
    for b in &play.bodies {
        for (i, l) in b.layers.iter().enumerate() {
            let n = used.entry(l.look.as_str()).or_default();
            *n += 1;
            let quad = cast.quad.clone();
            let all = cast.of.entry(l.look.clone()).or_default();
            if all.len() < *n {
                // It joins on the next frame.
                all.push(portrait(&mut commands, &quad, &l.look, &mut shaders, &mut materials));
                continue;
            }
            let Ok((handle, mut tf, mut world, mut vis)) = portraits.get_mut(all[*n - 1]) else { continue };
            vis.set_if_neq(Visibility::Visible);
            tf.translation = ((Vec2::new(b.at.x, b.at.y) * zoom - size * 0.5) * Vec2::new(1., -1.)).extend(b.depth + 0.002 * i as f32);
            tf.rotation = Quat::from_rotation_z(b.turn + l.turn);
            tf.scale = Vec3::new(4. * b.radius * b.stretch.x * l.size * zoom, 4. * b.radius * b.stretch.y * l.size * zoom, 1.);
            // In this very frame: whether Bevy has already passed transforms on is up to chance.
            *world = GlobalTransform::from(*tf);
            if let Some(m) = materials.get_mut(&handle.0) {
                m.tint_and_facing.w = b.face;
                m.focus = Vec4::new(0., 1. + b.clock, -1., 0.);
                m.frame_color = Vec4::new(b.ring[0], b.ring[1], b.ring[2], b.frame);
                m.status_b = Vec4::new(0., 0., b.glow, b.pain);
                m.accent = Vec4::new(b.accent[0], b.accent[1], b.accent[2], b.buff);
                m.strike = Vec4::new(b.flash, b.dissolve, 0., b.alpha * l.alpha);
            }
        }
    }
    if play.shelf.is_some() && play.frames < WARMUP {
        // New portraits have a one-pixel quad for their first render pass.
        // Leave the last warmup frame for the final pipelines to come through.
        let heroes = &content::rules().heroes;
        let batch = heroes.len().div_ceil((WARMUP - 1) as usize);
        for hero in heroes.iter().skip((play.frames - 1) as usize * batch).take(batch) {
            if !cast.of.contains_key(&hero.name) {
                let entity = portrait(&mut commands, &cast.quad, &hero.name, &mut shaders, &mut materials);
                cast.of.insert(hero.name.clone(), vec![entity]);
            }
        }
    }
    for (look, all) in &cast.of {
        for e in all.iter().skip(used.get(look.as_str()).copied().unwrap_or(0)) {
            if let Ok((_, _, _, mut vis)) = portraits.get_mut(*e) {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}
