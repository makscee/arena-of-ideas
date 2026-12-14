//! Arena of Ideas — 3×3 Flip-Reveal Chain Grid Bevy 0.18 Application (`makscee/games#50`).
//!
//! Slice 1 (`makscee/games#51`) boots directly into the 3×3 Chain Grid tabletop (`grid_tabletop`)
//! with Portrait Forge (`forge_ui`) preserved, and exposes `--grid-walk <dir>` for deterministic
//! vertical walk verification.

mod blackletter_battle;
mod blackletter_log;
mod blackletter_shop;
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
use forge_ui::{setup_forge_ui, update_forge_ui};
use grid_tabletop::{
    BlackletterWalkConfig, DEFAULT_TABLETOP_SEED, GridTabletopPlugin, GridWalkConfig,
    OpeningWalkConfig, TabletopSeed,
};
use materials::{CardSurfaceMaterial, DeskMaterial, ShadowMaterial, SocketMaterial};

struct CliConfig {
    rounds: u32,
    seed: Option<u64>,
    grid_walk: Option<GridWalkConfig>,
    opening_walk: Option<OpeningWalkConfig>,
    blackletter_walk: Option<BlackletterWalkConfig>,
    window_size: Option<(u32, u32)>,
}

fn parse_cli() -> CliConfig {
    let mut args = std::env::args().skip(1);
    let mut grid_walk_dir: Option<PathBuf> = None;
    let mut playback_focus = false;
    let mut action_walk = false;
    let mut opening_walk_dir: Option<PathBuf> = None;
    let mut showcase = false;
    let mut blackletter_walk_dir: Option<PathBuf> = None;
    let mut rounds = arena_of_ideas::campaign::DEFAULT_ROUNDS;
    let mut explicit_seed: Option<u64> = None;
    let mut window_size: Option<(u32, u32)> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--grid-walk" => {
                grid_walk_dir = args.next().map(PathBuf::from);
                playback_focus = false;
            }
            "--playback-walk" | "--action-walk" => {
                action_walk = arg == "--action-walk";
                grid_walk_dir = args.next().map(PathBuf::from);
                playback_focus = true;
            }
            "--opening-walk" => {
                opening_walk_dir = args.next().map(PathBuf::from);
            }
            "--blackletter-walk" | "--blackletter-showcase" => {
                showcase = arg == "--blackletter-showcase";
                blackletter_walk_dir = args.next().map(PathBuf::from);
            }
            "--rounds" => {
                rounds = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|r| arena_of_ideas::campaign::LENGTHS.contains(r))
                    .expect("--rounds expects 8, 10 or 12");
            }
            "--seed" => {
                if let Some(s) = args.next().and_then(|v| v.parse::<u64>().ok()) {
                    explicit_seed = Some(s);
                }
            }
            "--window" => {
                if let Some(raw) = args.next()
                    && let Some((w, h)) = raw.split_once('x')
                    && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
                {
                    window_size = Some((w.max(640), h.max(360)));
                }
            }
            _ => {}
        }
    }

    let walk_seed = explicit_seed.unwrap_or(0xA2E4_0051);
    let opening_seed = explicit_seed.unwrap_or(DEFAULT_TABLETOP_SEED);

    CliConfig {
        rounds,
        seed: explicit_seed,
        grid_walk: grid_walk_dir.map(|output_dir| GridWalkConfig {
            output_dir,
            seed: walk_seed,
            playback_focus,
            action_walk,
        }),
        opening_walk: opening_walk_dir.map(|output_dir| OpeningWalkConfig {
            output_dir,
            seed: opening_seed,
        }),
        blackletter_walk: blackletter_walk_dir.map(|output_dir| BlackletterWalkConfig {
            showcase,
            output_dir,
            seed: opening_seed,
        }),
        window_size,
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args
        .iter()
        .any(|a| matches!(a.as_str(), "--chains" | "--chain-walk" | "--replay-log"))
    {
        if let Err(e) = run_chains(&args) {
            eprintln!(
                "{e}\nUse --chains [--seed N] [--window WxH] [--chain-walk DIR] or --replay-log FILE. Legacy walks and --rounds run separately."
            );
            std::process::exit(2);
        }
        return;
    }
    let CliConfig {
        rounds,
        seed,
        grid_walk,
        opening_walk,
        blackletter_walk,
        window_size,
    } = parse_cli();
    let mut app = App::new();

    let (w, h) = window_size.unwrap_or_else(|| {
        if grid_walk.is_some() || opening_walk.is_some() || blackletter_walk.is_some() {
            (1280, 720)
        } else {
            (1600, 900)
        }
    });
    let win_res = WindowResolution::new(w, h);
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Arena of Ideas — Blackletter Tabletop".into(),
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
    .insert_resource(ClearColor(Color::srgb(0.004, 0.004, 0.020)))
    .insert_resource(CardArtEngine::load_default())
    .add_systems(
        Startup,
        setup_forge_ui.after(grid_tabletop::setup_grid_tabletop),
    )
    .add_systems(
        Update,
        (
            update_forge_ui.after(forge_ui::handle_forge_input),
            manual_screenshot,
        ),
    );

    app.insert_resource(TabletopSeed(
        seed.unwrap_or_else(arena_of_ideas::campaign::fresh_seed),
        rounds,
    ));
    if let Some(cfg) = grid_walk {
        app.insert_resource(cfg);
    }
    if let Some(cfg) = opening_walk {
        app.insert_resource(cfg);
    }
    if let Some(cfg) = blackletter_walk {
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

fn run_chains(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    use arena_of_ideas::chains;
    let mut it = args.iter().map(String::as_str);
    let (mut seed, mut size, mut walk) = (None, None, None);
    while let Some(flag) = it.next() {
        match flag {
            "--chains" => {}
            "--seed" => seed = Some(it.next().ok_or("missing seed")?.parse::<u64>()?),
            "--window" => {
                let (w, h) = it
                    .next()
                    .and_then(|s| s.split_once('x'))
                    .ok_or("expected WxH")?;
                size = Some((w.parse::<u32>()?.max(640), h.parse::<u32>()?.max(360)));
            }
            "--chain-walk" => {
                walk = Some(PathBuf::from(it.next().ok_or("missing capture directory")?))
            }
            "--replay-log" if args.len() == 2 => {
                return chains::replay(std::path::Path::new(
                    it.next().ok_or("missing replay file")?,
                ));
            }
            _ => return Err(format!("incompatible option {flag}").into()),
        }
    }
    let seed = seed.unwrap_or_else(|| {
        if walk.is_some() {
            28
        } else {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64
        }
    });
    chains::launch(seed, size, walk);
    Ok(())
}
