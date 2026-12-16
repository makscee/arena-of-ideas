mod duel;
mod expression;
mod field;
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
use field::{Body, CAPACITY, Field, Lineup};
use lab::Lab;
use playback::{Action, Duel};

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("bf8b197e-55e2-4893-9eb3-cc80b7253db6");

fn main() {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK))
        .init_resource::<Duel>()
        .init_resource::<Lab>()
        .init_resource::<Lineup>()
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
        .add_systems(
            EguiPrimaryContextPass,
            (lab::editor, field::overlay).chain(),
        )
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
struct DuelUi;

fn sync_shader(
    lab: Res<Lab>,
    mut reserves: Local<String>,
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
        if reserves.is_empty() {
            *reserves = lab::reserve_forms();
        }
        let source = include_str!("spirit.wgsl")
            .replace("// LAB_FUNCTIONS", &program.code)
            .replace("// RESERVE_FUNCTIONS", &reserves);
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
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Spirit>>,
) {
    commands.spawn((Camera2d, Msaa::Off));
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let tints = [
        [
            [0.025, 0.77, 0.96],
            [0.44, 0.25, 1.],
            [0.04, 0.84, 0.52],
            [0.12, 0.46, 1.],
            [0.54, 0.84, 1.],
        ],
        [
            [1., 0.21, 0.06],
            [1., 0.55, 0.07],
            [1., 0.14, 0.47],
            [1., 0.32, 0.05],
            [0.84, 0.17, 0.48],
        ],
    ];
    for (side, team) in tints.into_iter().enumerate() {
        let facing = if side == 0 { 1. } else { -1. };
        for (rank, [r, g, b]) in team.into_iter().enumerate() {
            // Zero selects the lab draft. Mirror the order of the four reserve
            // recipes so opposite slots have different silhouettes.
            let form = if side == 0 || rank == 0 {
                rank
            } else {
                CAPACITY - rank
            };
            commands.spawn((
                Body { side, rank },
                Mesh2d(quad.clone()),
                MeshMaterial2d(materials.add(Spirit {
                    tint_and_facing: Vec4::new(r, g, b, facing),
                    focus: Vec4::new(0., 0., 0., form as f32),
                    knobs: [Vec4::ZERO; expression::SLOTS / 4],
                })),
            ));
        }
    }
    commands
        .spawn((
            DuelUi,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                justify_content: JustifyContent::Center,
                bottom: percent(6),
                column_gap: px(6),
                ..default()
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
    window: Single<&Window>,
    lab: Res<Lab>,
    lineup: Res<Lineup>,
    mut bodies: Query<(&Body, &mut Transform, &mut Visibility)>,
) {
    let size = window.size();
    let field = if !lab.open {
        Field::new(size, &lineup)
    } else if size.x >= lab::WIDE {
        Field::lab(Vec2::new(size.x - lab::PANEL, size.y))
    } else {
        Field::lab(Vec2::new(size.x, size.y * (1. - lab::BOTTOM)))
    };
    for (&body, mut pose, mut visibility) in &mut bodies {
        let Some((center, radius)) = field.pose(body, &duel) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        pose.translation = ((center - size * 0.5) * Vec2::new(1., -1.)).extend(0.);
        // The shader quad leaves room for art outside the contact circle.
        pose.scale = Vec3::splat(4. * radius);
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
