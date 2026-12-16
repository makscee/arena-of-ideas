mod duel;
mod playback;

use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};
use playback::{Action, Duel, HOME};

fn main() {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK))
        .init_resource::<Duel>()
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
        ));
    embedded_asset!(app, "spirit.wgsl");
    app.add_systems(Startup, setup)
        .add_systems(Update, (input, draw, controls).chain())
        .run();
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Spirit {
    #[uniform(0)]
    tint_and_facing: Vec4,
}

impl Material2d for Spirit {
    fn fragment_shader() -> ShaderRef {
        "embedded://arena/spirit.wgsl".into()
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
            MeshMaterial2d(materials.add(Spirit { tint_and_facing })),
        ));
        commands.spawn((
            Stats(side),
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
        Node {
            top: percent(8),
            ..centered.clone()
        },
        children![(Title, label("", 24.0, Color::WHITE))],
    ));
    commands
        .spawn(Node {
            bottom: percent(6),
            column_gap: px(6),
            ..centered
        })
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
    buttons: Query<(&Action, &Interaction), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
) {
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
    mut bodies: Query<(&Body, &mut Transform, &mut Visibility)>,
    mut stats: Query<(&Stats, &mut Node)>,
    mut health: Query<(&Health, &mut Text), Without<Title>>,
    mut title: Single<&mut Text, With<Title>>,
) {
    if !duel.is_changed() && !window.is_changed() {
        return;
    }
    let (w, h) = (window.width(), window.height());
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
        pose.translation = Vec3::new(offset(body.0, distance), h * 0.055, 0.0);
        pose.scale = Vec3::splat(3.0 * radius * scale);
    }
    for (side, mut node) in &mut stats {
        node.left = px(w * 0.5 + offset(side.0, HOME) - 70.0);
        node.top = px(h * 0.445 + radius * 1.3);
    }
    if duel.is_changed() {
        for (side, mut text) in &mut health {
            text.set_if_neq(Text::new(format!("{} HP", duel.visible()[side.0].health)));
        }
        title.set_if_neq(Text::new(duel.title()));
    }
}

fn controls(
    duel: Res<Duel>,
    mut buttons: Query<(&Action, &Interaction, &Children, &mut BackgroundColor)>,
    mut labels: Query<(&mut Text, &mut TextColor)>,
) {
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
