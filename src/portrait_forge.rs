//! Standalone portrait editor for the card catalogue.

mod card_ui;
mod forge_ui;
mod layout;
mod materials;
#[cfg(test)]
mod portraits;
mod table;

use arena_of_ideas::grid_cards;
use bevy::{prelude::*, window::WindowResolution};
use card_ui::{CardArtEngine, CardFonts};
use layout::{CAM_Z, DESIGN_H, DESIGN_W, fit_fov, fit_scale};
use materials::{CardSurfaceMaterial, ShadowMaterial};
use table::{CARD_H, CARD_W, CardMeshes, TableCamera};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Arena · Portrait Forge".into(),
                resolution: WindowResolution::new(1280, 720),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            MaterialPlugin::<CardSurfaceMaterial>::default(),
            MaterialPlugin::<ShadowMaterial>::default(),
        ))
        .insert_resource(ClearColor(Color::srgb(0.004, 0.004, 0.020)))
        .insert_resource(CardArtEngine::load_default())
        .add_systems(Startup, (setup, forge_ui::setup_forge_ui).chain())
        .add_systems(
            Update,
            (
                fit_camera,
                forge_ui::handle_forge_input,
                forge_ui::update_forge_ui,
            )
                .chain(),
        )
        .run();
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>) {
    let fonts = CardFonts {
        blackletter: asset_server.load("fonts/UnifrakturCook-Bold.ttf"),
        serif_regular: asset_server.load("fonts/PTSerif-Regular.ttf"),
        serif_bold: asset_server.load("fonts/PTSerif-Bold.ttf"),
        symbols: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    commands.insert_resource(fonts);

    let card_meshes = CardMeshes {
        card: meshes.add(Rectangle::new(CARD_W, CARD_H)),
        shadow: meshes.add(Rectangle::new(CARD_W * 1.12, CARD_H * 1.12)),
    };
    commands.insert_resource(card_meshes);

    // 3D Camera aligned to 1920×1080 design plane
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: fit_fov(Vec2::new(DESIGN_W, DESIGN_H)),
            ..default()
        }),
        Transform::from_xyz(0.0, 0.0, CAM_Z).looking_at(Vec3::ZERO, Vec3::Y),
        TableCamera,
    ));
}

fn fit_camera(
    window: Single<&Window>,
    mut ui_scale: ResMut<UiScale>,
    mut projection: Single<&mut Projection, With<TableCamera>>,
) {
    let size = window.size();
    if size.min_element() < 1.0 {
        return;
    }
    let scale = fit_scale(size);
    if (ui_scale.0 - scale).abs() > 1e-4 {
        ui_scale.0 = scale;
    }
    let fov = fit_fov(size);
    if let Projection::Perspective(lens) = &mut **projection
        && (lens.fov - fov).abs() > 1e-4
    {
        lens.fov = fov;
    }
}
