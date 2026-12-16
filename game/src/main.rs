mod duel;
mod expression;
mod keyboard;
mod lab;
mod playback;

use bevy::{
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use lab::Lab;
use playback::{Action, Duel, HOME};

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("bf8b197e-55e2-4893-9eb3-cc80b7253db6");

fn main() {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK))
        .init_resource::<Duel>()
        .init_resource::<Lab>()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Arena of Ideas".into(),
                    resolution: (960, 600).into(),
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
        ));

    keyboard::install(&mut app);
    app.add_systems(Startup, setup)
        .add_systems(EguiPrimaryContextPass, lab::editor)
        .add_systems(Update, (input, draw, controls, sync_shader).chain())
        .run();
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Spirit {
    #[uniform(0)]
    tint_and_facing: Vec4,
    #[uniform(2)]
    focus: Vec4,
    #[uniform(1)]
    knobs: [Vec4; expression::SLOTS / 4],
}

impl Material2d for Spirit {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Component)]
struct Body(usize);

#[derive(Component)]
struct Stats(usize);

#[derive(Component)]
struct Health(usize);

#[derive(Component)]
struct Title;

#[derive(Component)]
struct DuelUi;

fn sync_shader(
    lab: Res<Lab>,

    mut last: Local<Option<expression::Program>>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<Spirit>>,
) {
    let program = &lab.program;
    {
        for (_, material) in materials.iter_mut() {
            material.focus.x = lab.focus;
            material.focus.y = lab.clock;
            material.focus.z = lab.copy;
        }
    }
    if last.as_ref().is_none_or(|old| old.code != program.code) {
        let source = include_str!("spirit.wgsl").replace("// LAB_FUNCTIONS", &program.code);
        shaders
            .insert(SHADER.id(), Shader::from_wgsl(source, "spirit.wgsl"))
            .unwrap();
    }
    if last.as_ref().is_none_or(|old| old.values != program.values) {
        for (_, material) in materials.iter_mut() {
            for (i, &v) in program.values.iter().enumerate() {
                material.knobs[i / 4][i % 4] = v;
            }
        }
    }
    if last.as_ref() != Some(program) {
        *last = Some(program.clone());
    }
}

fn label(text: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(color),
        TextLayout::new_with_no_wrap(),
    )
}

fn setup(
    mut commands: Commands,
    duel: Res<Duel>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Spirit>>,
) {
    commands.spawn((Camera2d, Msaa::Off));
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let spirits = [
        Vec4::new(0.025, 0.77, 0.96, 1.0),
        Vec4::new(1.0, 0.21, 0.06, -1.0),
    ];
    for (side, tint_and_facing) in spirits.into_iter().enumerate() {
        commands.spawn((
            Body(side),
            Mesh2d(quad.clone()),
            MeshMaterial2d(materials.add(Spirit {
                tint_and_facing,
                focus: Vec4::ZERO,
                knobs: [Vec4::ZERO; expression::SLOTS / 4],
            })),
        ));
        commands.spawn((
            Stats(side),
            DuelUi,
            Node {
                position_type: PositionType::Absolute,
                width: px(140),
                justify_content: JustifyContent::Center,
                column_gap: px(12),
                ..default()
            },
            children![
                label(
                    &format!("{} PWR", duel.visible()[side].power),
                    16.0,
                    Color::srgb(1.0, 0.83, 0.29)
                ),
                (Health(side), label("", 16.0, Color::srgb(1.0, 0.35, 0.42))),
            ],
        ));
    }
    let centered = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    };
    commands.spawn((
        DuelUi,
        Node {
            top: percent(8),
            ..centered.clone()
        },
        children![(Title, label("", 24.0, Color::WHITE))],
    ));
    commands
        .spawn((
            DuelUi,
            Node {
                bottom: percent(6),
                column_gap: px(6),
                ..centered
            },
        ))
        .with_children(|row| {
            for (action, text) in [
                (Action::Equal, "Equal"),
                (Action::Boost, "+1 HP"),
                (Action::Swap, "Swap"),
                (Action::Play, "Start"),
            ] {
                row.spawn((
                    action,
                    Button,
                    Node {
                        width: percent(23),
                        max_width: px(104),
                        height: px(44),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(px(10)),
                        ..default()
                    },
                    children![label(text, 16.0, Color::WHITE)],
                ));
            }
        });
}

fn input(
    mut duel: ResMut<Duel>,
    time: Res<Time>,
    lab: Res<Lab>,
    buttons: Query<(&Action, &Interaction), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    if lab.open {
        return;
    }
    if duel.running() {
        duel.advance(time.delta_secs());
        return;
    }
    for (action, interaction) in &buttons {
        if *interaction == Interaction::Pressed {
            duel.apply(*action);
        }
    }
    if keys.just_pressed(KeyCode::Space) {
        duel.apply(Action::Play);
    }
}

fn draw(
    duel: Res<Duel>,
    window: Single<Ref<Window>>,
    lab: Res<Lab>,
    mut bodies: Query<(&Body, &mut Transform, &mut Visibility)>,
    mut stats: Query<(&Stats, &mut Node)>,
    mut health: Query<(&Health, &mut Text), Without<Title>>,
    mut title: Single<&mut Text, With<Title>>,
) {
    if !duel.is_changed() && !window.is_changed() && !lab.is_changed() {
        return;
    }
    let (w, h) = match (lab.open, window.width() >= lab::WIDE) {
        (false, _) => (window.width(), window.height()),
        (true, true) => (window.width() - lab::PANEL, window.height()),
        (true, false) => (window.width(), window.height() * (1.0 - lab::BOTTOM)),
    };
    let radius = (w / 7.4).min(h * 0.165);
    let offset =
        |side: usize, distance: f32| radius * distance * if side == 0 { -1.0 } else { 1.0 };
    for (body, mut pose, mut visibility) in &mut bodies {
        let (distance, scale) = duel.pose(body.0);
        *visibility = if scale <= 0.0 {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        pose.translation = Vec3::new(
            offset(body.0, distance) + (w - window.width()) * 0.5,
            (window.height() - h) * 0.5 + h * 0.055,
            0.0,
        );
        // Match the shader's UV span, leaving room for light outside the pieces.
        pose.scale = Vec3::splat(4.0 * radius * scale);
    }
    for (side, mut node) in &mut stats {
        node.left = px(w * 0.5 + offset(side.0, HOME) - 70.0);
        node.top = px(h * 0.445 + radius * 1.57);
    }
    if duel.is_changed() {
        for (side, mut text) in &mut health {
            text.set_if_neq(Text::new(format!("{} HP", duel.visible()[side.0].health)));
        }
        title.set_if_neq(Text::new(duel.title()));
    }
}

fn controls(
    lab: Res<Lab>,
    mut hud: Query<&mut Visibility, With<DuelUi>>,
    duel: Res<Duel>,
    mut buttons: Query<(&Action, &Interaction, &Children, &mut BackgroundColor)>,
    mut labels: Query<(&mut Text, &mut TextColor)>,
) {
    for mut v in &mut hud {
        v.set_if_neq(if lab.open {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    if lab.open {
        return;
    }
    for (&action, interaction, children, mut background) in &mut buttons {
        let (mut text, mut color) = labels.get_mut(children[0]).unwrap();
        let disabled = duel.running() || (action == Action::Swap && !duel.boosted());
        let selected = action
            == if duel.boosted() {
                Action::Boost
            } else {
                Action::Equal
            };
        let play = action == Action::Play;
        if play && duel.played && text.0 != "Replay" {
            **text = "Replay".into();
        }
        color.set_if_neq(TextColor(if disabled {
            Color::srgb(0.44, 0.45, 0.49)
        } else if play {
            Color::BLACK
        } else {
            Color::WHITE
        }));
        background.set_if_neq(BackgroundColor(if disabled {
            Color::srgb(0.08, 0.08, 0.1)
        } else if play {
            Color::srgb(0.9, 0.96, 1.0)
        } else if selected {
            Color::srgb(0.15, 0.33, 0.42)
        } else if *interaction == Interaction::Hovered {
            Color::srgb(0.22, 0.23, 0.27)
        } else {
            Color::srgb(0.12, 0.12, 0.15)
        }));
    }
}
