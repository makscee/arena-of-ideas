//! Battle lab: a film of the shop and its fight as a pure function of time, or the same shop for a real mouse.
//! Plumbing lives here and in `kit.rs`. The look of the shop is in `look.rs`, its feel in `table.rs`.
mod film;
mod hand;
mod kit;
mod look;
mod marks;
mod pen;
mod ropes;
mod rules;
mod score;
mod shop;
mod table;
mod ways;

use arena::spirit_render::{Spirit, ensure_fallback_spirit_shader, ensure_tinted_hero_shader};
use arena::{expression, hero_visual::visual_linear};
use bevy::{prelude::*, sprite_render::Material2dPlugin};
use bevy_egui::egui::{CentralPanel, Frame};
use bevy_egui::{EguiContextSettings, EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use kit::{Body, Stage};
use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
unsafe extern "C" {
    /// Seconds to draw. The page either plays a clock or is stepped by the recorder.
    fn labTime() -> f64;
    /// Reports the time just drawn and the film's length.
    fn labFrame(time: f64, duration: f64);
    /// JSON: play, seed, level and a team to start with.
    fn labSetup() -> String;
    /// Pointer events since the last frame: x, y, down.
    fn labHand() -> Vec<f32>;
    /// Which way to read directions: 1, 2 or 3.
    fn labWay() -> u8;
}
#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub fn labFrame(_: f64, _: f64) {}
    pub fn labSetup() -> String {
        "{}".into()
    }
    pub fn labWay() -> u8 {
        1
    }
    pub fn labHand() -> Vec<f32> {
        vec![]
    }
}
#[cfg(not(target_arch = "wasm32"))]
use page::*;

enum Mode {
    Film(shop::Film),
    Play(Box<shop::Play>),
    /// Counts up through random battles. `#fuzz=100` in the address starts there.
    Fuzz(i64),
}
#[derive(Resource)]
struct Lab {
    mode: Mode,
    bodies: Vec<Body>,
    frames: u32,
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
    let setup_: serde_json::Value = serde_json::from_str(&labSetup()).unwrap_or_default();
    let mode = if let Some(n) = setup_["fuzz"].as_i64() {
        Mode::Fuzz(n)
    } else if setup_["play"] == true {
        let team: Vec<rules::ShopUnit> = serde_json::from_value(setup_["team"].clone()).unwrap_or_default();
        Mode::Play(Box::new(shop::Play::new(setup_["seed"].as_i64().unwrap_or(1), setup_["level"].as_i64().unwrap_or(0), &team)))
    } else {
        Mode::Film(shop::Film::new())
    };
    App::new()
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Lab { mode, bodies: vec![], frames: 0 })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Battle lab".into(),
                    canvas: Some("#arena".into()),
                    fit_canvas_to_parent: true,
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
    lab: Res<Lab>,
    mut shaders: ResMut<Assets<Shader>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Spirit>>,
) {
    if let Mode::Film(f) = &lab.mode {
        f.log();
    }
    commands.spawn((Camera2d, Msaa::Off));
    ensure_fallback_spirit_shader(&mut shaders);
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    // Every hero's shader compiles during the first frames, off to one corner.
    let of = kit::HEROES.iter().map(|h| (h.to_string(), vec![portrait(&mut commands, &quad, h, &mut shaders, &mut materials)])).collect();
    commands.insert_resource(Cast { quad, of });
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
/// The table is always 1280 by 720, however big the page is, and every real pixel is drawn.
fn fit(window: Single<&Window>, mut ui: Query<&mut EguiContextSettings>) {
    let k = window.width() / 1280.;
    for mut s in &mut ui {
        if (s.scale_factor - k).abs() > 1e-5 {
            s.scale_factor = k;
        }
    }
}

fn draw(mut contexts: EguiContexts, mut lab: ResMut<Lab>, time: Res<Time>) -> Result {
    let ctx = contexts.ctx_mut()?;
    kit::install_fonts(ctx);
    #[cfg(target_arch = "wasm32")]
    let t = labTime();
    #[cfg(not(target_arch = "wasm32"))]
    let t = time.elapsed_secs_f64();
    let _ = &time;
    lab.frames += 1;
    let mut bodies = vec![];
    let warm = lab.frames > 12;
    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
        let mut stage = Stage::new(ui, &mut bodies);
        match &mut lab.mode {
            Mode::Film(f) => f.draw(&mut stage, t as f32),
            Mode::Play(p) => {
                let hand = labHand();
                // Until every shader is there, nothing moves: the first offers would fall through a standstill.
                p.frame(&mut stage, if warm { t } else { 0. }, &hand, labWay())
            }
            Mode::Fuzz(n) => {
                *n += 1;
                shop::fuzz(&mut stage, *n)
            }
        }
    });
    lab.bodies = bodies;
    if warm {
        let end = if let Mode::Film(f) = &lab.mode { f.duration() as f64 } else { 0. };
        labFrame(t, end);
    }
    Ok(())
}

fn place(
    mut commands: Commands,
    lab: Res<Lab>,
    mut cast: ResMut<Cast>,
    window: Single<&Window>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<Spirit>>,
    mut portraits: Query<(&MeshMaterial2d<Spirit>, &mut Transform, &mut GlobalTransform, &mut Visibility), With<Portrait>>,
) {
    let size = window.size();
    let zoom = size.x / 1280.;
    let mut used: HashMap<&str, usize> = HashMap::new();
    for b in &lab.bodies {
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
    for (look, all) in &cast.of {
        for e in all.iter().skip(used.get(look.as_str()).copied().unwrap_or(0)) {
            let Ok((_, mut tf, _, mut vis)) = portraits.get_mut(*e) else { continue };
            if lab.frames <= 12 {
                tf.translation = (size * Vec2::new(-0.49, -0.49)).extend(0.);
            } else {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}
