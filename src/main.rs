mod aura_ui;
#[allow(dead_code)] // the engine's wider vocabulary (Empower, Thorns, Buff…) is exercised by its tests
mod battle;
mod board;
mod card_ui;
mod cards;
mod hud;
mod layout;
mod materials;
mod portraits;
mod replay;
mod rich_text;

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    diagnostic::FrameTimeDiagnosticsPlugin,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::WindowResolution,
};

use bevy::input::ButtonInput;
use aura_ui::{setup_aura_ui, update_aura_ui};
use battle::Side;
use board::{
    Board, BoardAction, animate_cards, apply_board_actions, handle_board_input, run_battle,
    setup_board, spawn_summons, update_fps_text,
};
use card_ui::park_rendered_card_cameras;
use hud::{dock_buttons, fit_stage, setup_hud, update_hud};
use materials::{
    CardFrameMaterial, CardSurfaceMaterial, DeskMaterial, PortraitMaterial, ShadowMaterial,
    SocketMaterial,
};

/// Scripted captures for checking the walk without a mouse:
/// - `--screenshot PATH`: the board as it opens.
/// - `--walk N`: fill your lanes from the tray, play N beats (`999` plays to the end).
/// - `--team "A,B,C,D,E"`: with `--walk`, put these cards in lanes 1–5 (blank skips a lane).
/// - `--mid`: with `--walk`, shoot just after the last beat lands, mid-flight.
/// - `--fan N` / `--fan eN`: after the walk, fan your (or the enemy's) lane N stack.
/// - `--reset`: after the walk, press Reset.
/// - `--drag hold|swap`: drag Captain from the tray into lane 1, then carry Reaper over it
///   (`hold` shoots mid-drag; `swap` drops it, sending Captain back to the tray).
/// - `--drag inspect`: click the enemy's Lich to inspect it.
/// - `--settle N`: wait N frames before the shot (default 50), e.g. to edit a portrait
///   shader meanwhile and see it hot-reload.
#[derive(Resource)]
struct AutoRun {
    path: PathBuf,
    walk: Option<u32>,
    reset: bool,
    team: Option<Vec<String>>,
    mid: bool,
    fan: Option<(Side, usize)>,
    drag: Option<String>,
    frame: u32,
    stepped: u32,
    settle: u32,
    taken: bool,
    exit_countdown: u32,
}

fn parse_cli() -> Option<AutoRun> {
    let mut args = std::env::args().skip(1);
    let mut path = None;
    let mut walk = None;
    let mut reset = false;
    let mut team = None;
    let mut mid = false;
    let mut fan = None;
    let mut drag = None;
    let mut settle = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => path = args.next().map(PathBuf::from),
            "--walk" => walk = args.next().and_then(|s| s.parse().ok()),
            "--reset" => reset = true,
            "--team" => {
                team = args
                    .next()
                    .map(|s| s.split(',').map(|n| n.trim().to_string()).collect())
            }
            "--mid" => mid = true,
            "--fan" => {
                fan = args.next().and_then(|s| {
                    let (side, n) = match s.strip_prefix('e') {
                        Some(n) => (Side::Enemy, n),
                        None => (Side::You, s.as_str()),
                    };
                    let lane: usize = n.parse().ok()?;
                    (1..=layout::LANES).contains(&lane).then_some((side, lane - 1))
                })
            }
            "--drag" => drag = args.next(),
            "--settle" => settle = args.next().and_then(|s| s.parse().ok()),
            _ => {}
        }
    }
    path.map(|path| AutoRun {
        path,
        walk,
        reset,
        team,
        mid,
        fan,
        drag,
        frame: 0,
        stepped: 0,
        settle: settle.unwrap_or(if mid { 4 } else { 50 }),
        taken: false,
        exit_countdown: 15,
    })
}

fn main() {
    let mut app = App::new();

    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Arena of Ideas — Tabletop".into(),
            resolution: WindowResolution::new(1600, 900),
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
        MaterialPlugin::<SocketMaterial>::default(),
    ))
    .insert_resource(ClearColor(Color::srgb(0.02, 0.016, 0.014)))
    .add_message::<BoardAction>()
    .add_systems(Startup, (setup_board, setup_hud, setup_aura_ui).chain())
    .add_systems(
        Update,
        (
            fit_stage,
            park_rendered_card_cameras,
            (
                dock_buttons,
                handle_board_input,
                apply_board_actions,
                run_battle,
                spawn_summons,
                animate_cards,
                update_hud,
                update_aura_ui,
            )
                .chain(),
            update_fps_text,
            manual_screenshot,
        ),
    );

    if let Some(auto) = parse_cli() {
        app.insert_resource(auto)
            .add_systems(Update, drive_auto_run.before(handle_board_input));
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

/// Puts the cursor at a design-space point, through the same fit as the stage.
fn cursor_to(window: &mut Window, design: Vec2) {
    let win = Vec2::new(window.width(), window.height());
    let k = layout::fit_scale(win);
    let offset = (win - Vec2::new(layout::DESIGN_W, layout::DESIGN_H) * k) * 0.5;
    window.set_cursor_position(Some(offset + design * k));
}

/// Scripted drag: (start frame, from, to, release at the end?).
fn drag_script(mode: &str) -> Vec<(u32, Vec2, Vec2, bool)> {
    let n = cards::foundation_cards().len();
    let tray = |i| Vec2::new(layout::tray_x(i, n), layout::MID_Y);
    let lane0 = Vec2::new(layout::lane_x(0), layout::YOU_ROW_Y);
    if mode == "inspect" {
        let enemy = Vec2::new(layout::lane_x(1), layout::ENEMY_ROW_Y);
        return vec![(20, enemy, enemy, true)];
    }
    vec![
        (20, tray(1), lane0, true),
        (70, tray(2), lane0 + Vec2::new(10.0, -20.0), mode == "swap"),
    ]
}

#[allow(clippy::too_many_arguments)]
fn drive_auto_run(
    mut commands: Commands,
    mut auto: ResMut<AutoRun>,
    board: Res<Board>,
    mut windows: Query<&mut Window>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut actions: MessageWriter<BoardAction>,
    mut exit: MessageWriter<AppExit>,
) {
    auto.frame += 1;
    if let Some(mode) = auto.drag.clone() {
        const STEPS: u32 = 24;
        let f = auto.frame;
        let Ok(mut window) = windows.single_mut() else {
            return;
        };
        let script = drag_script(&mode);
        let end = script.last().map_or(0, |s| s.0 + STEPS + 2);
        for (start, from, to, release) in script {
            if f == start {
                cursor_to(&mut window, from);
                mouse.press(MouseButton::Left);
            } else if f > start && f <= start + STEPS {
                let t = (f - start) as f32 / STEPS as f32;
                cursor_to(&mut window, from.lerp(to, t));
            } else if f == start + STEPS + 1 && release {
                mouse.release(MouseButton::Left);
            }
        }
        if f <= end {
            return;
        }
    }
    if let Some(beats) = auto.walk {
        match auto.frame {
            10 => {
                actions.write(BoardAction::AutoPlace(auto.team.clone()));
                return;
            }
            30 => {
                actions.write(BoardAction::Fight);
                actions.write(BoardAction::TogglePause);
                return;
            }
            f if f > 30 => {
                let (played, total) = board.beat_count();
                let more = auto.stepped < beats && (played as u32) < total as u32;
                // `--mid` shoots as the last beat lands, before its flight ends.
                let flying = board.beat_in_flight() && !(auto.mid && !more && board.beat_landed());
                if more || flying {
                    if more && !board.beat_in_flight() {
                        actions.write(BoardAction::Step);
                        auto.stepped += 1;
                    }
                    return;
                }
                if auto.reset {
                    auto.reset = false;
                    actions.write(BoardAction::Reset);
                    return;
                }
                if let Some((side, lane)) = auto.fan.take() {
                    actions.write(BoardAction::Fan(side, lane));
                    return;
                }
            }
            _ => return,
        }
    }
    if auto.settle > 0 {
        auto.settle -= 1;
    } else if !auto.taken {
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
