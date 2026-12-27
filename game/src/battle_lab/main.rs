//! Battle lab: draws a recorded battle as a pure function of time, for video prototypes.
//! Plumbing lives here and in `kit.rs`. The look and feel lives in `film.rs`.
mod film;
mod kit;
mod pen;
mod score;

use arena::spirit_render::{Spirit, ensure_fallback_spirit_shader, ensure_tinted_hero_shader};
use arena::{expression, hero_visual::visual_linear};
use bevy::{prelude::*, sprite_render::Material2dPlugin};
use bevy_egui::egui::{CentralPanel, Frame};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use kit::{Body, Stage};

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
unsafe extern "C" {
    /// Seconds to draw. The page either plays a clock or is stepped by the recorder.
    fn labTime() -> f64;
    /// Reports the time just drawn and the film's length.
    fn labFrame(time: f64, duration: f64);
}

#[derive(Resource)]
struct Lab {
    film: film::Film,
    bodies: Vec<Body>,
    frames: u32,
}

/// One unit's portrait: battle index and unit id.
#[derive(Component)]
struct Portrait(usize, String);

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Lab {
            film: film::Film::new(kit::battles()),
            bodies: vec![],
            frames: 0,
        })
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
    lab.film.log();
    commands.spawn((Camera2d, Msaa::Off));
    ensure_fallback_spirit_shader(&mut shaders);
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    for (b, battle) in lab.film.battles().iter().enumerate() {
        for u in &battle.units {
            let tint = kit::look_rgb(&u.look);
            let [r, g, b_] = visual_linear(tint);
            let face = if u.side == "A" { 1. } else { -1. };
            commands.spawn((
                Portrait(b, u.id.clone()),
                Mesh2d(quad.clone()),
                MeshMaterial2d(materials.add(Spirit {
                    hero: ensure_tinted_hero_shader(&mut shaders, &u.look, Some(tint)),
                    tint_and_facing: Vec4::new(r, g, b_, face),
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
            ));
        }
    }
}

fn draw(mut contexts: EguiContexts, mut lab: ResMut<Lab>, time: Res<Time>) -> Result {
    let ctx = contexts.ctx_mut()?;
    kit::install_fonts(ctx);
    #[cfg(target_arch = "wasm32")]
    let t = labTime() as f32;
    #[cfg(not(target_arch = "wasm32"))]
    let t = time.elapsed_secs() % lab.film.duration();
    let _ = &time;
    lab.frames += 1;
    let mut bodies = vec![];
    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
        let mut stage = Stage::new(ui, &mut bodies);
        lab.film.draw(&mut stage, t);
    });
    lab.bodies = bodies;
    // Every portrait shader compiles during the first frames, off to one corner.
    #[cfg(target_arch = "wasm32")]
    if lab.frames > 12 {
        labFrame(t as f64, lab.film.duration() as f64);
    }
    Ok(())
}

fn place(
    lab: Res<Lab>,
    window: Single<&Window>,
    mut materials: ResMut<Assets<Spirit>>,
    mut portraits: Query<(
        &Portrait,
        &MeshMaterial2d<Spirit>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let size = window.size();
    for (who, handle, mut tf, mut vis) in &mut portraits {
        let Some(b) = lab
            .bodies
            .iter()
            .find(|b| b.battle == who.0 && b.unit == who.1)
        else {
            if lab.frames <= 12 {
                tf.translation = (size * Vec2::new(-0.49, -0.49)).extend(0.);
            } else {
                vis.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        vis.set_if_neq(Visibility::Visible);
        tf.translation =
            ((Vec2::new(b.at.x, b.at.y) - size * 0.5) * Vec2::new(1., -1.)).extend(b.depth);
        tf.rotation = Quat::from_rotation_z(b.turn);
        tf.scale = Vec3::new(4. * b.radius * b.stretch.x, 4. * b.radius * b.stretch.y, 1.);
        if let Some(m) = materials.get_mut(&handle.0) {
            m.focus = Vec4::new(0., 1. + b.clock, -1., 0.);
            m.frame_color = Vec4::new(b.ring[0], b.ring[1], b.ring[2], b.frame);
            m.status_b = Vec4::new(0., 0., b.glow, b.pain);
            m.accent = Vec4::new(b.accent[0], b.accent[1], b.accent[2], b.buff);
            m.strike = Vec4::new(b.flash, b.dissolve, 0., b.alpha);
        }
    }
}
