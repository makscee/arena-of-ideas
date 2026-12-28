//! Battle lab: the shop and its fights under a person's hand, any recorded fight the same way,
//! or the battle film as a pure function of time.
//! Plumbing lives here and in `kit.rs`. The fight is drawn in `film.rs`, the shop in `look.rs`, and how the shop
//! feels is in `table.rs`. Every word a player reads is in `lab/content.json`.
mod card;
mod content;
mod film;
mod kit;
mod look;
mod marks;
mod pen;
mod ropes;
mod rules;
mod score;
mod shop;
mod table;

use arena::spirit_render::{Spirit, ensure_fallback_spirit_shader, ensure_tinted_hero_shader};
use arena::{expression, hero_visual::visual_linear};
use bevy::{prelude::*, sprite_render::Material2dPlugin};
use bevy_egui::egui::{CentralPanel, Frame};
use bevy_egui::{EguiContextSettings, EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use kit::{Body, Stage};
use std::collections::HashMap;

/// The page. `lab/page.html` has the other side.
#[cfg(target_arch = "wasm32")]
mod page {
    #[wasm_bindgen::prelude::wasm_bindgen]
    unsafe extern "C" {
        /// What to open, as JSON: `mode` is shop, fight, film or fuzz. The shop also gets seed, level and a team.
        pub fn labSetup() -> String;
        /// The shop's clock. In a film or a fight the exact second to show, or -1 when a person drives.
        pub fn labTime() -> f64;
        /// Reports the time just drawn and the film's length.
        pub fn labFrame(time: f64, duration: f64);
        /// Pointer events of the shop since the last frame: x, y, down.
        pub fn labHand() -> Vec<f32>;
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
    pub fn labSetup() -> String {
        r#"{"mode":"film"}"#.into()
    }
    pub fn labTime() -> f64 {
        -1.
    }
    pub fn labFrame(_: f64, _: f64) {}
    pub fn labHand() -> Vec<f32> {
        vec![]
    }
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

enum Mode {
    /// The three film battles in a row.
    Film(film::Film),
    /// One recorded fight for a person.
    Fight(film::Film, film::Player),
    Shop(Box<shop::Play>),
    /// Counts up through random battles.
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
    let v: serde_json::Value = serde_json::from_str(&page::labSetup()).unwrap_or_default();
    let mode = match v["mode"].as_str() {
        Some("shop") => {
            let team: Vec<rules::ShopUnit> = serde_json::from_value(v["team"].clone()).unwrap_or_default();
            Mode::Shop(Box::new(shop::Play::new(v["seed"].as_i64().unwrap_or(1), v["level"].as_i64().unwrap_or(0), &team)))
        }
        Some("fuzz") => Mode::Fuzz(v["from"].as_i64().unwrap_or(0)),
        _ => match page::labFight() {
            Some(json) => fight(&json, false),
            None => Mode::Film(film::Film::new(kit::battles())),
        },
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
        .add_systems(Update, (swap, fit))
        .add_systems(EguiPrimaryContextPass, (draw, place).chain())
        .run();
}
fn fight(json: &str, twice: bool) -> Mode {
    let battle = kit::Battle::read(json);
    let player = film::Player::picked(&battle.name, page::labNames().lines().map(String::from).collect(), twice);
    Mode::Fight(film::Film::single(battle), player)
}

fn setup(
    mut commands: Commands,
    lab: Res<Lab>,
    mut shaders: ResMut<Assets<Shader>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Spirit>>,
) {
    if let Mode::Film(f) | Mode::Fight(f, _) = &lab.mode {
        f.log();
    }
    commands.spawn((Camera2d, Msaa::Off));
    ensure_fallback_spirit_shader(&mut shaders);
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    // Every hero's shader compiles during the first frames, off to one corner.
    let of = content::heroes().map(|h| (h.clone(), vec![portrait(&mut commands, &quad, h, &mut shaders, &mut materials)])).collect();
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
/// Another recorded fight takes the stage.
fn swap(mut lab: ResMut<Lab>) {
    let twice = match &lab.mode {
        Mode::Fight(_, p) => p.twice,
        _ => return,
    };
    if let Some(json) = page::labFight() {
        lab.mode = fight(&json, twice);
    }
}

/// The board is 1280 by 720 points and grows or shrinks with the window, and every real pixel is drawn.
fn zoom(window: &Window) -> f32 {
    (window.width() / score::W).min(window.height() / 720.).max(0.2)
}
fn fit(window: Single<&Window>, mut settings: Query<&mut EguiContextSettings>) {
    let z = zoom(&window);
    for mut s in &mut settings {
        if (s.scale_factor - z).abs() > 1e-5 {
            s.scale_factor = z;
        }
    }
}

fn draw(mut contexts: EguiContexts, mut lab: ResMut<Lab>, time: Res<Time<Real>>) -> Result {
    let ctx = contexts.ctx_mut()?;
    kit::install_fonts(ctx);
    let lab = &mut *lab;
    lab.frames += 1;
    // Until every shader is there, nothing moves: the first offers would fall through a standstill.
    let ready = lab.frames > 12;
    let mut t = page::labTime();
    let mut end = 0.;
    let mut bodies = vec![];
    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
        let input = ui.input(|i| film::Input {
            pointer: i.pointer.latest_pos(),
            click: i.pointer.primary_pressed(),
            // A long frame, such as a hidden tab, is not a jump.
            dt: if ready { time.delta_secs().min(0.1) } else { 0. },
        });
        let mut stage = Stage::new(ui, &mut bodies);
        match &mut lab.mode {
            Mode::Film(f) => {
                end = f.duration() as f64;
                if t < 0. {
                    t = time.elapsed_secs_f64() % end;
                }
                f.draw(&mut stage, t as f32);
            }
            Mode::Fight(f, p) => {
                end = f.duration() as f64;
                p.keys(&page::labKeys(), end as f32);
                let bad = f.play(&mut stage, p, input, (t >= 0.).then_some(t as f32));
                if t < 0. {
                    t = p.at as f64;
                }
                if page::labChecks() {
                    page::labReport(&bad.join("\n"));
                }
                if let Some(name) = p.pick.take() {
                    page::labPick(&name);
                }
            }
            Mode::Shop(p) => p.frame(&mut stage, if ready { t } else { 0. }, &page::labHand(), &page::labKeys()),
            Mode::Fuzz(n) => {
                *n += 1;
                shop::fuzz(&mut stage, *n);
            }
        }
    });
    lab.bodies = bodies;
    if ready {
        page::labFrame(t, end);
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
    let zoom = zoom(&window);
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
