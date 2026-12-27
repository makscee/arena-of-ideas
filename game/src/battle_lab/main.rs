//! Battle lab: draws a recorded battle as a pure function of time, for video prototypes,
//! and lets a person drive any fight.
//! Plumbing lives here and in `kit.rs`. The look and feel lives in `film.rs`.
mod film;
mod kit;
mod pen;
mod score;

use arena::spirit_render::{Spirit, ensure_fallback_spirit_shader, ensure_tinted_hero_shader};
use arena::{expression, hero_visual::visual_linear};
use bevy::{prelude::*, sprite_render::Material2dPlugin};
use bevy_egui::egui::{CentralPanel, Frame};
use bevy_egui::{EguiContextSettings, EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use kit::{Body, Stage};

/// The page. `lab/page.html` has the other side.
#[cfg(target_arch = "wasm32")]
mod page {
    #[wasm_bindgen::prelude::wasm_bindgen]
    unsafe extern "C" {
        /// The exact second to show, or -1 when a person drives.
        pub fn labTime() -> f64;
        /// Reports the time just drawn and the film's length.
        pub fn labFrame(time: f64, duration: f64);
        /// A fight as JSON when the page has a new one to play.
        pub fn labFight() -> Option<String>;
        /// Names of all fights in the page, one per line.
        pub fn labNames() -> String;
        pub fn labPick(name: &str);
        /// Keys pressed since the last frame, one letter each: `p` pause, `r` restart, `s` speed.
        pub fn labKeys() -> String;
        /// Problems on this frame, when the page asked for the check.
        pub fn labChecks() -> bool;
        pub fn labReport(lines: &str);
    }
}
#[cfg(not(target_arch = "wasm32"))]
#[allow(non_snake_case)]
mod page {
    pub fn labTime() -> f64 {
        -1.
    }
    pub fn labFrame(_: f64, _: f64) {}
    pub fn labFight() -> Option<String> {
        None
    }
    pub fn labNames() -> String {
        String::new()
    }
    pub fn labPick(_: &str) {}
    pub fn labKeys() -> String {
        String::new()
    }
    pub fn labChecks() -> bool {
        false
    }
    pub fn labReport(_: &str) {}
}

#[derive(Resource)]
struct Lab {
    film: film::Film,
    /// None plays the three film battles in a row.
    player: Option<film::Player>,
    bodies: Vec<Body>,
    /// Frames since these portraits exist.
    frames: u32,
}

/// One unit's portrait: battle index and unit id.
#[derive(Component)]
struct Portrait(usize, String);

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(match page::labFight() {
            Some(json) => load(&json, film::Player::default()),
            None => Lab {
                film: film::Film::new(kit::battles()),
                player: None,
                bodies: vec![],
                frames: 0,
            },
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
        .add_systems(Update, (swap, fit))
        .add_systems(EguiPrimaryContextPass, (draw, place).chain())
        .run();
}

fn load(json: &str, old: film::Player) -> Lab {
    let battle = kit::Battle::read(json);
    let mut player = film::Player::default();
    player.names = page::labNames().lines().map(String::from).collect();
    player.name = battle.name.clone();
    player.twice = old.twice;
    Lab {
        film: film::Film::single(battle),
        player: Some(player),
        bodies: vec![],
        frames: 0,
    }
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
    cast(&mut commands, &lab.film, &mut shaders, &mut meshes, &mut materials);
}

/// Another fight takes the stage.
#[allow(clippy::too_many_arguments)]
fn swap(
    mut commands: Commands,
    mut lab: ResMut<Lab>,
    old: Query<Entity, With<Portrait>>,
    mut shaders: ResMut<Assets<Shader>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Spirit>>,
) {
    let Some(json) = page::labFight() else { return };
    *lab = load(&json, lab.player.take().unwrap_or_default());
    for e in &old {
        commands.entity(e).despawn();
    }
    cast(&mut commands, &lab.film, &mut shaders, &mut meshes, &mut materials);
}

fn cast(
    commands: &mut Commands,
    film: &film::Film,
    shaders: &mut Assets<Shader>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<Spirit>,
) {
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    for (b, battle) in film.battles().iter().enumerate() {
        for u in &battle.units {
            let tint = kit::look_rgb(&u.look);
            let [r, g, b_] = visual_linear(tint);
            let face = if u.side == "A" { 1. } else { -1. };
            commands.spawn((
                Portrait(b, u.id.clone()),
                Mesh2d(quad.clone()),
                MeshMaterial2d(materials.add(Spirit {
                    hero: ensure_tinted_hero_shader(shaders, &u.look, Some(tint)),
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

/// The board is 1280 by 720 points and grows or shrinks with the window.
fn zoom(window: &Window) -> f32 {
    (window.width() / score::W).min(window.height() / 720.).max(0.2)
}
fn fit(window: Single<&Window>, mut settings: Query<&mut EguiContextSettings>) {
    let z = zoom(&window);
    for mut s in &mut settings {
        if s.scale_factor != z {
            s.scale_factor = z;
        }
    }
}

fn draw(mut contexts: EguiContexts, mut lab: ResMut<Lab>, time: Res<Time<Real>>) -> Result {
    let ctx = contexts.ctx_mut()?;
    kit::install_fonts(ctx);
    let lab = &mut *lab;
    lab.frames += 1;
    let ready = lab.frames > 12;
    let mut t = page::labTime() as f32;
    let end = lab.film.duration();
    if t < 0. && lab.player.is_none() {
        t = time.elapsed_secs() % end;
    }
    let mut bodies = vec![];
    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
        let input = ui.input(|i| film::Input {
            pointer: i.pointer.latest_pos(),
            click: i.pointer.primary_pressed(),
            // A long frame, such as a hidden tab, is not a jump.
            dt: if ready { time.delta_secs().min(0.1) } else { 0. },
        });
        let mut stage = Stage::new(ui, &mut bodies);
        let Some(p) = &mut lab.player else {
            return lab.film.draw(&mut stage, t);
        };
        for key in page::labKeys().chars() {
            match key {
                'p' => p.toggle(end),
                'r' => p.restart(),
                's' => p.twice = !p.twice,
                _ => {}
            }
        }
        let bad = lab.film.play(&mut stage, p, input, (t >= 0.).then_some(t));
        if t < 0. {
            t = p.at;
        }
        if page::labChecks() {
            page::labReport(&bad.join("\n"));
        }
        if let Some(name) = p.pick.take() {
            page::labPick(&name);
        }
    });
    lab.bodies = bodies;
    // Every portrait shader compiles during the first frames, off to one corner.
    if ready {
        page::labFrame(t as f64, end as f64);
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
    let z = zoom(&window);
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
            ((Vec2::new(b.at.x, b.at.y) * z - size * 0.5) * Vec2::new(1., -1.)).extend(b.depth);
        tf.rotation = Quat::from_rotation_z(b.turn);
        let r = 4. * b.radius * z;
        tf.scale = Vec3::new(r * b.stretch.x, r * b.stretch.y, 1.);
        if let Some(m) = materials.get_mut(&handle.0) {
            m.focus = Vec4::new(0., 1. + b.clock, -1., 0.);
            m.frame_color = Vec4::new(b.ring[0], b.ring[1], b.ring[2], b.frame);
            m.status_b = Vec4::new(0., 0., b.glow, b.pain);
            m.accent = Vec4::new(b.accent[0], b.accent[1], b.accent[2], b.buff);
            m.strike = Vec4::new(b.flash, b.dissolve, 0., b.alpha);
        }
    }
}
