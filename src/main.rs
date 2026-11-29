mod card_ui;
mod cards;
mod materials;
mod table;

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    diagnostic::FrameTimeDiagnosticsPlugin,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::WindowResolution,
};

use card_ui::park_rendered_card_cameras;
use materials::{
    CardFrameMaterial, CardSurfaceMaterial, DeskMaterial, PortraitMaterial, ShadowMaterial,
};
use table::{
    TableInteraction, animate_cards, handle_table_input, setup_table, update_fps_text,
};

#[derive(Resource)]
struct AutoScreenshot {
    path: PathBuf,
    inspect_index: Option<usize>,
    countdown: u32,
    taken: bool,
    exit_countdown: u32,
}

fn parse_cli() -> Option<AutoScreenshot> {
    let mut args = std::env::args().skip(1);
    let mut path: Option<PathBuf> = None;
    let mut inspect_index: Option<usize> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => {
                if let Some(p) = args.next() {
                    path = Some(PathBuf::from(p));
                }
            }
            "--inspect" => {
                if let Some(n) = args.next().and_then(|s| s.parse::<usize>().ok()) {
                    inspect_index = Some(n);
                }
            }
            _ => {}
        }
    }
    path.map(|p| AutoScreenshot {
        path: p,
        inspect_index,
        countdown: 50,
        taken: false,
        exit_countdown: 15,
    })
}

fn main() {
    let mut app = App::new();

    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Arena of Ideas — Card Table".into(),
            resolution: WindowResolution::new(1440, 920),
            ..default()
        }),
        ..default()
    }))
    .add_plugins((
        FrameTimeDiagnosticsPlugin::default(),
        UiMaterialPlugin::<CardFrameMaterial>::default(),
        MaterialPlugin::<CardSurfaceMaterial>::default(),
        MaterialPlugin::<PortraitMaterial>::default(),
        MaterialPlugin::<DeskMaterial>::default(),
        MaterialPlugin::<ShadowMaterial>::default(),
    ))
    .insert_resource(ClearColor(Color::srgb(0.03, 0.028, 0.03)))
    .init_resource::<TableInteraction>()
    .add_systems(Startup, setup_table)
    .add_systems(
        Update,
        (
            park_rendered_card_cameras,
            (handle_table_input, animate_cards).chain(),
            update_fps_text,
            manual_screenshot,
        ),
    );

    if let Some(auto) = parse_cli() {
        app.insert_resource(auto)
            .add_systems(Update, drive_auto_screenshot);
    }

    app.run();
}

fn manual_screenshot(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::F12) {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("card_table_capture.png"));
    }
}

fn drive_auto_screenshot(
    mut commands: Commands,
    mut auto: ResMut<AutoScreenshot>,
    mut interaction: ResMut<TableInteraction>,
    cards: Query<(Entity, &table::CardEntity)>,
    mut exit: MessageWriter<AppExit>,
) {
    if !auto.taken {
        if let Some(target_idx) = auto.inspect_index {
            if interaction.inspected.is_none() {
                for (e, c) in &cards {
                    if c.index == target_idx {
                        interaction.inspected = Some(e);
                        break;
                    }
                }
            }
        }
        if auto.countdown > 0 {
            auto.countdown -= 1;
            return;
        }
        auto.taken = true;
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(auto.path.clone()));
    } else if auto.exit_countdown > 0 {
        auto.exit_countdown -= 1;
    } else {
        exit.write(AppExit::Success);
    }
}
