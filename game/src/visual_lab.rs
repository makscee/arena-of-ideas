//! Standalone Visual Lab from 2b2a644a. No game session, saves or network.
mod keyboard;
mod lab;

use arena::{
    expression,
    spirit_render::{SHADER, Spirit},
};
use bevy::{prelude::*, sprite_render::Material2dPlugin};
use bevy_egui::{
    EguiContexts, EguiPlugin, EguiPrimaryContextPass,
    egui::{self, Align2, Color32, FontId, pos2},
};
use lab::Lab;

const TINTS: [[f32; 3]; 2] = [[0.025, 0.77, 0.96], [1., 0.21, 0.06]];
const RARITY: [[u8; 3]; 4] = [
    [176, 190, 197],
    [2, 119, 189],
    [171, 71, 188],
    [245, 124, 0],
];

fn main() {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(Lab::start())
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Visual Lab".into(),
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
        .add_systems(EguiPrimaryContextPass, preview)
        .run();
}

#[derive(Component)]
struct Side(usize);

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Spirit>>,
) {
    commands.spawn((Camera2d, Msaa::Off));
    let quad = meshes.add(Rectangle::new(1., 1.));
    for (side, [r, g, b]) in TINTS.into_iter().enumerate() {
        commands.spawn((
            Side(side),
            Mesh2d(quad.clone()),
            MeshMaterial2d(materials.add(Spirit {
                hero: None,
                tint_and_facing: Vec4::new(r, g, b, if side == 0 { 1. } else { -1. }),
                focus: Vec4::ZERO,
                strike: Vec4::W,
                frame_color: Vec4::ONE,
                status_a: Vec4::ZERO,
                status_b: Vec4::ZERO,
                accent: Vec4::ZERO,
                knobs: [Vec4::ZERO; expression::SLOTS / 4],
            })),
        ));
    }
}

fn preview(
    mut contexts: EguiContexts,
    mut lab: ResMut<Lab>,
    mut last: Local<String>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<Spirit>>,
    mut units: Query<(&Side, &mut Transform, &MeshMaterial2d<Spirit>)>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let stage = lab.draw(ctx);
    if *last != lab.program.code {
        let source = include_str!("spirit.wgsl")
            .replace("// LAB_FUNCTIONS", &lab.program.code)
            .replace("// RESERVE_FUNCTIONS", &lab::reserve_forms());
        shaders
            .insert(SHADER.id(), Shader::from_wgsl(source, "spirit.wgsl"))
            .unwrap();
        last.clone_from(&lab.program.code);
    }
    let painter = ctx.layer_painter(egui::LayerId::background());
    let radius = (stage.width() / 7.4).min(stage.height() * 0.165);
    for (&Side(side), mut pose, handle) in &mut units {
        let mat = materials.get_mut(handle).unwrap();
        let visual = lab.side_owner(side);
        let [r, g, b] =
            arena::hero_visual::visual_linear(RARITY[visual.map_or(0, |v| v.rarity as usize)]);
        mat.frame_color = Vec4::new(r, g, b, 1.);
        mat.focus.y = lab.clock;
        for (i, &v) in lab.program.values.iter().enumerate() {
            mat.knobs[i / 4][i % 4] = v;
        }
        let center = pos2(
            stage.center().x - mat.tint_and_facing.w * 2.15 * radius,
            stage.height() * 0.445,
        );
        let offset = center - ctx.content_rect().center();
        pose.translation = Vec3::new(offset.x, -offset.y, 0.);
        pose.scale = Vec3::new(4. * radius, 4. * radius, 1.);
        let (pwr, hp) = visual.map_or((3, 3), |v| (v.pwr, v.hp));
        for (x, n, color) in [
            (-0.9, pwr, Color32::from_rgb(251, 192, 45)),
            (0.9, hp, Color32::WHITE),
        ] {
            painter.text(
                center + egui::vec2(x, 0.9) * radius,
                Align2::CENTER_CENTER,
                n.to_string(),
                arena::ui_fonts::font_bold((radius * 0.5).clamp(7.5, 34.)),
                color,
            );
        }
        let active = lab.side == side;
        painter.text(
            pos2(center.x, (center.y - radius * 1.38).max(14.)),
            Align2::CENTER_CENTER,
            visual.map_or(["Left", "Right"][side], |v| v.name),
            FontId::proportional(if active { 14. } else { 12.5 }),
            if active {
                Color32::from_rgb(112, 226, 207)
            } else {
                Color32::from_rgb(170, 186, 202)
            },
        );
        if !active
            && !ctx.is_pointer_over_area()
            && ctx.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| p.distance(center) <= radius * 1.25)
            })
        {
            lab.side = side;
            lab.open_expression();
        }
    }
    Ok(())
}
