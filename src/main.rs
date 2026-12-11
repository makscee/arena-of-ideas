//! Arena of Ideas — 3×3 Flip-Reveal Chain Grid Bevy 0.18 Application (`makscee/games#50`).
//!
//! Slice 1 (`makscee/games#51`) boots directly into the 3×3 Chain Grid tabletop (`grid_tabletop`)
//! with Portrait Forge (`forge_ui`) preserved, and exposes `--grid-walk <dir>` for deterministic
//! vertical walk verification.

mod card_ui;
#[allow(dead_code)]
mod forge_ui;
pub(crate) use arena_of_ideas::grid_cards;
pub(crate) use arena_of_ideas::grid_combat;
pub(crate) use arena_of_ideas::grid_run;
mod grid_tabletop;
#[allow(dead_code)]
mod layout;
mod materials;
#[allow(dead_code)]
mod portraits;
#[allow(dead_code)]
mod table;

use std::path::PathBuf;

use bevy::{
    diagnostic::FrameTimeDiagnosticsPlugin,
    input::ButtonInput,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::WindowResolution,
};

use card_ui::CardArtEngine;
use forge_ui::{handle_forge_input, setup_forge_ui, update_forge_ui};
use grid_tabletop::{GridTabletopPlugin, GridWalkConfig};
use materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial};

struct CliConfig {
    grid_walk: Option<GridWalkConfig>,
}

fn parse_cli() -> CliConfig {
    let mut args = std::env::args().skip(1);
    let mut grid_walk_dir: Option<PathBuf> = None;
    let mut seed: u64 = 0xA2E4_0051;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--grid-walk" => {
                grid_walk_dir = args.next().map(PathBuf::from);
            }
            "--seed" => {
                if let Some(s) = args.next().and_then(|v| v.parse::<u64>().ok()) {
                    seed = s;
                }
            }
            _ => {}
        }
    }

    CliConfig {
        grid_walk: grid_walk_dir.map(|output_dir| GridWalkConfig { output_dir, seed }),
    }
}

fn main() {
    let CliConfig { grid_walk } = parse_cli();
    let mut app = App::new();

    let win_res = if grid_walk.is_some() {
        WindowResolution::new(1280, 720)
    } else {
        WindowResolution::new(1600, 900)
    };
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Arena of Ideas — 3×3 Chain Grid".into(),
            resolution: win_res,
            ..default()
        }),
        ..default()
    }))
    .add_plugins((
        FrameTimeDiagnosticsPlugin::default(),
        MaterialPlugin::<CardSurfaceMaterial>::default(),
        MaterialPlugin::<DeskMaterial>::default(),
        MaterialPlugin::<ShadowMaterial>::default(),
        MaterialPlugin::<SocketMaterial>::default(),
        GridTabletopPlugin,
    ))
    .insert_resource(ClearColor(Color::srgb(0.02, 0.016, 0.014)))
    .insert_resource(CardArtEngine::load_default())
    .add_systems(Startup, setup_forge_ui.after(grid_tabletop::setup_grid_tabletop))
    .add_systems(Update, (handle_forge_input, update_forge_ui, manual_screenshot));

    if let Some(cfg) = grid_walk {
        app.insert_resource(cfg);
    }

    app.run();
}

fn manual_screenshot(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::F12) {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("tabletop_capture.png"));
    }
}
