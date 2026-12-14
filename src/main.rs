//! Local 4×3 Chains by default. Keep the 3×3 tabletop and Forge in legacy mode.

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

enum Launch {
    Chains {
        seed: u64,
        size: Option<(u32, u32)>,
        walk: Option<PathBuf>,
    },
    Replay(PathBuf),
    Legacy(CliConfig),
}

fn parse_cli(args: &[String]) -> Result<Launch, String> {
    use arena_of_ideas::campaign;
    if let [flag, path] = args
        && flag == "--replay-log"
        && !path.starts_with("--")
    {
        return Ok(Launch::Replay(path.into()));
    }
    let mut args = args.iter().map(String::as_str);
    let mut legacy = false;
    let mut chains = false;
    let mut walk = None;
    let mut rounds = None;
    let mut explicit_seed = None;
    let mut window_size = None;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .filter(|s| !s.starts_with("--"))
                .ok_or_else(|| format!("missing value for {arg}"))
        };
        match arg {
            "--legacy" => legacy = true,
            "--chains" => chains = true,
            "--seed" => explicit_seed = Some(value()?.parse().map_err(|_| "invalid seed")?),
            "--window" => {
                let (w, h) = value()?.split_once('x').ok_or("expected WxH")?;
                window_size = Some((
                    w.parse::<u32>().map_err(|_| "invalid width")?.max(640),
                    h.parse::<u32>().map_err(|_| "invalid height")?.max(360),
                ));
            }
            "--rounds" => {
                rounds = Some(
                    value()?
                        .parse()
                        .ok()
                        .filter(|r| campaign::LENGTHS.contains(r))
                        .ok_or("--rounds expects 8, 10 or 12")?,
                )
            }
            "--chain-walk"
            | "--grid-walk"
            | "--opening-walk"
            | "--action-walk"
            | "--playback-walk"
            | "--blackletter-walk"
            | "--blackletter-showcase"
                if walk.is_none() =>
            {
                walk = Some((arg, PathBuf::from(value()?)));
                if arg == "--chain-walk" {
                    chains = true;
                } else {
                    legacy = true;
                }
            }
            _ => return Err(format!("unknown or incompatible option {arg}")),
        }
    }
    if legacy && chains {
        return Err("cannot combine Chains and legacy modes".into());
    }
    if !legacy {
        if rounds.is_some() {
            return Err("--rounds requires --legacy".into());
        }
        let seed = explicit_seed.unwrap_or_else(|| {
            if walk.is_some() {
                28
            } else {
                campaign::fresh_seed()
            }
        });
        return Ok(Launch::Chains {
            seed,
            size: window_size,
            walk: walk.map(|(_, path)| path),
        });
    }
    let mut config = CliConfig {
        rounds: rounds.unwrap_or(campaign::DEFAULT_ROUNDS),
        seed: explicit_seed,
        grid_walk: None,
        opening_walk: None,
        blackletter_walk: None,
        window_size,
    };
    if let Some((kind, output_dir)) = walk {
        let seed = explicit_seed.unwrap_or(0xA2E4_0051);
        match kind {
            "--opening-walk" => {
                config.opening_walk = Some(OpeningWalkConfig {
                    output_dir,
                    seed: explicit_seed.unwrap_or(DEFAULT_TABLETOP_SEED),
                })
            }
            "--blackletter-walk" | "--blackletter-showcase" => {
                config.blackletter_walk = Some(BlackletterWalkConfig {
                    output_dir,
                    seed,
                    showcase: kind == "--blackletter-showcase",
                })
            }
            _ => {
                config.grid_walk = Some(GridWalkConfig {
                    output_dir,
                    seed,
                    playback_focus: kind != "--grid-walk",
                    action_walk: kind == "--action-walk",
                })
            }
        }
    }
    Ok(Launch::Legacy(config))
}

fn main() {
    use arena_of_ideas::chains;
    let args: Vec<_> = std::env::args().skip(1).collect();
    match parse_cli(&args) {
        Ok(Launch::Chains { seed, size, walk }) => chains::launch(seed, size, walk),
        Ok(Launch::Legacy(config)) => legacy(config),
        Ok(Launch::Replay(path)) => {
            if let Err(e) = chains::replay(&path) {
                eprintln!("{e}");
                std::process::exit(2);
            }
        }
        Err(e) => {
            eprintln!(
                "{e}\nUse [--seed N] [--window WxH] [--chain-walk DIR], --replay-log FILE, or --legacy [--rounds 8|10|12]."
            );
            std::process::exit(2);
        }
    }
}

fn legacy(config: CliConfig) {
    let CliConfig {
        rounds,
        seed,
        grid_walk,
        opening_walk,
        blackletter_walk,
        window_size,
    } = config;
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

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(flags: &str) -> Result<Launch, String> {
        parse_cli(
            &flags
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
    }
    #[test]
    fn local_mode_and_preserved_walks() {
        assert!(matches!(parse(""), Ok(Launch::Chains { .. })));
        assert!(matches!(
            parse("--seed 28"),
            Ok(Launch::Chains { seed: 28, .. })
        ));
        assert!(matches!(
            parse("--chains --chain-walk shots"),
            Ok(Launch::Chains {
                seed: 28,
                walk: Some(_),
                ..
            })
        ));
        assert!(matches!(
            parse("--legacy --rounds 12"),
            Ok(Launch::Legacy(CliConfig { rounds: 12, .. }))
        ));
        assert!(matches!(
            parse("--action-walk shots"),
            Ok(Launch::Legacy(CliConfig {
                grid_walk: Some(_),
                ..
            }))
        ));
        assert!(matches!(parse("--replay-log log"), Ok(Launch::Replay(_))));
        for args in [
            "--rounds 10",
            "--legacy --rounds 9",
            "--chains --legacy",
            "--chain-walk x --grid-walk y",
            "--legacy --chain-walk shots",
            "--chains --opening-walk x",
            "--seed 3 --replay-log log",
            "--seed",
            "--window big",
        ] {
            assert!(parse(args).is_err(), "{args}");
        }
    }
}
