mod audio;
mod duel;
mod expression;
mod field;
mod keyboard;
mod lab;
mod playback;
mod sandbox;

use audio::AudioEngine;
use bevy::{
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use field::{Body, CAPACITY, Field, Lineup};
use lab::Lab;
use playback::{Duel, StrikeTuning};
use sandbox::Sandbox;

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("bf8b197e-55e2-4893-9eb3-cc80b7253db6");

fn main() {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK))
        .init_resource::<Duel>()
        .init_resource::<Sandbox>()
        .init_resource::<StrikeTuning>()
        .init_resource::<AudioEngine>()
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
        .add_systems(Update, (input, draw, sync_shader).chain())
        .run();
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Spirit {
    #[uniform(0)]
    tint_and_facing: Vec4,
    #[uniform(2)]
    focus: Vec4,
    #[uniform(3)]
    strike: Vec4,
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

impl Body {
    // Mesh identity, including its tint and recipe, stays fixed. Only the
    // slot relative to the current front changes during edits and playback.
    fn slot(self, duel: &Duel, lineup: &Lineup, lab: bool) -> Option<Self> {
        if lab {
            return Some(self);
        }
        let start = duel.front(self.side);
        let rank = duel.teams[self.side][start..lineup.0[self.side]]
            .iter()
            .position(|u| u.art == self.rank)?;
        Some(Self { rank, ..self })
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_shader(
    lab: Res<Lab>,
    duel: Res<Duel>,
    tuning: Res<StrikeTuning>,
    lineup: Res<Lineup>,
    mut reserves: Local<String>,
    mut last: Local<Option<expression::Program>>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<Spirit>>,
    bodies: Query<(&Body, &MeshMaterial2d<Spirit>)>,
) {
    let program = &lab.program;
    for (body, handle) in &bodies {
        if let Some(material) = materials.get_mut(&handle.0) {
            material.focus.x = lab.focus;
            material.focus.y = lab.clock;
            material.focus.z = lab.copy;
            material.strike = if lab.open
                || !body
                    .slot(&duel, &lineup, false)
                    .is_some_and(|b| b.rank == 0)
            {
                Vec4::new(0., 0., 0., 1.)
            } else {
                let fp = duel.front_pose(body.side, &tuning);
                Vec4::new(fp.flash, fp.dissolve, fp.survive_pulse, fp.alpha)
            };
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
                    strike: Vec4::new(0., 0., 0., 1.),
                    knobs: [Vec4::ZERO; expression::SLOTS / 4],
                })),
            ));
        }
    }
}

fn input(
    mut duel: ResMut<Duel>,
    tuning: Res<StrikeTuning>,
    mut audio: ResMut<AudioEngine>,
    lineup: Res<Lineup>,
    time: Res<Time>,
    lab: Res<Lab>,
) {
    if lab.open {
        return;
    }
    let cues = duel.advance(time.delta_secs(), &tuning, lineup.0);
    for cue in cues {
        if cue == audio::Cue::Windup {
            audio.stop_for_replay();
        }
        audio.play(cue, tuning.weight, tuning.muted, tuning.volume);
    }
}

fn draw(
    duel: Res<Duel>,
    tuning: Res<StrikeTuning>,
    window: Single<&Window>,
    lab: Res<Lab>,
    lineup: Res<Lineup>,
    sandbox: Res<Sandbox>,
    mut camera: Single<&mut Transform, (With<Camera2d>, Without<Body>)>,
    mut bodies: Query<(&Body, &mut Transform, &mut Visibility)>,
) {
    let size = window.size();
    let field = if !lab.open {
        Field::new(
            Field::stage_size(size, tuning.open || sandbox.edit),
            &lineup,
        )
    } else if size.x >= lab::WIDE {
        Field::lab(Vec2::new(size.x - lab::PANEL, size.y))
    } else {
        Field::lab(Vec2::new(size.x, size.y * (1. - lab::BOTTOM)))
    };
    let shake_y = if lab.open {
        0.0
    } else {
        duel.impact_fx(&tuning).shake_y
    };
    camera.translation.y = shake_y;
    let w = tuning.weight.clamp(0.3, 2.2);
    for (&body, mut pose, mut visibility) in &mut bodies {
        let Some(body) = body.slot(&duel, &lineup, lab.open) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let Some((center, radius)) = field.pose(body, &duel, &tuning) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        let mut visual_center = center;
        let mut stretch = Vec2::ONE;
        let mut rotation = 0.0;
        if !lab.open {
            if body.rank == 0 {
                let fp = duel.front_pose(body.side, &tuning);
                stretch = fp.stretch;
                rotation = fp.rotation;
                visual_center.y += fp.jitter_y * field.radius();
            } else {
                let rp = duel.reserve_pose(body.side, &tuning);
                visual_center.y -= rp.hop * field.radius() * (0.10 + 0.04 * w.min(1.8));
            }
        }
        pose.translation = ((visual_center - size * 0.5) * Vec2::new(1., -1.)).extend(0.);
        pose.rotation = Quat::from_rotation_z(rotation);
        // The shader quad leaves room for art outside the contact circle.
        pose.scale = Vec3::new(4. * radius * stretch.x, 4. * radius * stretch.y, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promotion_never_reveals_unused_art() {
        let t = StrikeTuning::default();
        for left in 1..=CAPACITY {
            for right in 1..=CAPACITY {
                let lineup = Lineup([left, right]);
                let mut d = Duel::default();
                d.teams[0].swap(0, 4);
                d.replay_now(lineup.0);
                for step in 0..=100 {
                    d.seek(step as f32 / 100., &t, lineup.0);
                    for side in 0..2 {
                        for rank in 0..CAPACITY {
                            let art = d.teams[side][rank].art;
                            let mesh = Body { side, rank: art };
                            let slot = mesh.slot(&d, &lineup, false);
                            assert_eq!(
                                slot.map(|b| b.rank),
                                (d.front(side)..lineup.0[side]).position(|i| i == rank)
                            );
                        }
                    }
                }
            }
        }
    }
}
